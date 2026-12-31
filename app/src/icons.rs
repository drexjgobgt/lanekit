//! App icons and the list of installed apps, both read from Windows itself.
//! Windows is asked in the background; drawing never waits for it. Its answers are kept
//! in a file, so the next start has every picture at once.

use egui::{Color32, ColorImage, TextureHandle};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{GUID, HSTRING};
use windows::Win32::Foundation::{HWND, PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO};

struct Slot {
    tex: Option<TextureHandle>,
    /// when Windows brought it; None: it was there from the first frame
    came: Option<Instant>,
    /// we asked long enough: this app has no picture
    none: bool,
    /// last drawn
    used: Instant,
    /// Windows had no real picture: how often we asked, and when to ask again
    tries: usize,
    again: Option<Instant>,
}
/// Every picture in use.
static CACHE: Mutex<Option<HashMap<String, Slot>>> = Mutex::new(None);
/// Seconds between two attempts. Right after the start, or while an app updates itself,
/// Windows may not have the picture yet.
const AGAIN: [u64; 5] = [1, 3, 10, 40, 180];
/// The newest window of each program: what the taskbar shows when the file has no picture.
static WINDOWS: Mutex<Option<HashMap<String, isize>>> = Mutex::new(None);
static TX: OnceLock<Mutex<mpsc::Sender<(egui::Context, String)>>> = OnceLock::new();

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// Ask Windows for icons in here. Some of the parts that draw them (those of the .msc tools
/// for one) only answer a thread of this kind. It must not stay one while it waits: its
/// hidden window would hold up every message that goes to all programs.
fn asking<T>(f: impl FnOnce() -> T) -> T {
    unsafe {
        let ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = f();
        if ok {
            CoUninitialize();
        }
        r
    }
}

/// What there is to draw for an app.
#[derive(Default)]
pub struct Pic {
    pub tex: Option<TextureHandle>,
    /// how far the picture has faded in; what lies under it still shows below 1
    pub shown: f32,
    /// it has no picture, so a letter may stand for it
    pub none: bool,
}
/// Seconds a picture takes to fade in when it was not there at once.
const FADE: f32 = 0.12;

/// The icon for a program path or a `shell:AppsFolder\…` id, when it is ready.
pub fn get(ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
    look(ctx, key).tex
}
pub fn look(ctx: &egui::Context, key: &str) -> Pic {
    if key.is_empty() || key.starts_with("demo:") {
        return Pic { none: true, ..Default::default() };
    }
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    let now = Instant::now();
    let s = m.entry(key.to_string()).or_insert_with(|| match (!of_a_window(key)).then(|| with(|p| p.take(key))).flatten() {
        Some((i, true)) => Slot { none: i.is_none(), tex: i.map(|i| texture(ctx, key, i)), came: None, used: now, tries: 0, again: None },
        // it had no picture of its own last time: show that, and ask again later
        Some((i, false)) => Slot { none: i.is_none(), tex: i.map(|i| texture(ctx, key, i)), came: None, used: now, tries: 3, again: Some(now + Duration::from_secs(AGAIN[3])) },
        None => Slot { tex: None, came: None, none: false, used: now, tries: 0, again: Some(now) },
    });
    s.used = now;
    let shown = if s.tex.is_none() { 0.0 } else { s.came.map_or(1.0, |t| ((now - t).as_secs_f32() / FADE).min(1.0)) };
    if s.tex.is_some() && shown < 1.0 {
        ctx.request_repaint();
    }
    let pic = Pic { tex: s.tex.clone(), shown, none: s.none };
    match s.again {
        Some(t) if t <= now => s.again = None, // on its way
        Some(t) => {
            ctx.request_repaint_after(t - now);
            return pic;
        }
        None => return pic,
    }
    drop(g);
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(egui::Context, String)>();
        let rx = std::sync::Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let rx = rx.clone();
            std::thread::Builder::new().name("icons".into()).spawn(move || {
                let mut other = None;
                loop {
                    let Ok((ctx, key)) = rx.lock().unwrap().recv() else { break };
                    fetch(&ctx, &key, ask_other(&key, &mut other));
                }
            }).unwrap();
        }
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send((ctx.clone(), key.to_string()));
    pic
}
fn texture(ctx: &egui::Context, key: &str, i: ColorImage) -> TextureHandle {
    ctx.load_texture(format!("icon:{key}"), i, crate::theme::SMOOTH)
}

/// What another process says about one app: its picture (packed, empty: none), whether it is
/// sure, and the stamp of its file.
type Said = (Vec<u8>, bool, u64);

/// The other process that asks Windows. The parts of Explorer that draw icons stay with whoever
/// asked, 27 MB and 200 handles, for good. So this one asks, and ends when it has had nothing
/// to do for a while. A part that crashes no longer takes LaneKit with it either.
struct Asker {
    child: std::process::Child,
    to: std::process::ChildStdin,
    from: std::process::ChildStdout,
}
impl Asker {
    fn new() -> Option<Self> {
        use std::process::{Command, Stdio};
        let e = std::env::current_exe().ok()?;
        let mut child = Command::new(e).arg("--ask").creation_flags(0x0800_0000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let (to, from) = (child.stdin.take()?, child.stdout.take()?);
        Some(Self { child, to, from })
    }
    fn ask(&mut self, line: &str) -> Option<Said> {
        use std::io::{Read, Write};
        self.to.write_all(line.as_bytes()).ok()?;
        let mut h = [0u8; 13];
        self.from.read_exact(&mut h).ok()?;
        let mut png = vec![0; u32::from_le_bytes(h[9..13].try_into().ok()?) as usize];
        self.from.read_exact(&mut png).ok()?;
        Some((png, h[0] != 0, u64::from_le_bytes(h[1..9].try_into().ok()?)))
    }
}
impl Drop for Asker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
/// One question: the app, its newest window, and what the app list has of the same Store app.
fn question(key: &str) -> String {
    let hwnd = WINDOWS.lock().unwrap().as_ref().and_then(|m| m.get(&place(key))).copied().unwrap_or(0);
    let mut l = format!("{key}\t{hwnd}");
    if let Some(f) = crate::tray::family(key) {
        let start = format!("shell:appsfolder\\{f}!");
        for a in crate::shared::get().apps.iter().filter(|a| a.target.to_lowercase().starts_with(&start)) {
            l += &format!("\t{}", a.target);
        }
    }
    l.replace(['\n', '\r'], " ") + "\n"
}
fn ask_other(key: &str, other: &mut Option<Asker>) -> Said {
    let q = question(key);
    // it may have ended just now, so a second one gets the same question
    for _ in 0..2 {
        if other.is_none() {
            *other = Asker::new();
        }
        if let Some(a) = other.as_mut().and_then(|o| o.ask(&q)) {
            return a;
        }
        *other = None;
    }
    (vec![], false, 0)
}
fn say(key: &str) -> Said {
    let ((img, sure), stamp) = asking(|| (picture(key), stamp(key)));
    (img.as_ref().map(pack).unwrap_or_default(), sure, stamp)
}
/// Body of `lanekit --ask`: a line in, a picture out, until the shell is gone or silent.
pub fn asked() {
    use std::io::{BufRead, Write};
    const QUIET: Duration = Duration::from_secs(8);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = tx.send(l);
        }
    });
    let mut out = std::io::stdout().lock();
    crate::shared::init(Default::default());
    while let Ok(l) = rx.recv_timeout(QUIET) {
        let mut p = l.split('\t');
        let (key, hwnd) = (p.next().unwrap_or(""), p.next().and_then(|h| h.parse().ok()).unwrap_or(0));
        *WINDOWS.lock().unwrap() = (hwnd != 0).then(|| HashMap::from([(place(key), hwnd)]));
        crate::shared::get().apps = std::sync::Arc::new(p.map(|t| App { name: String::new(), target: t.into(), kind: "App" }).collect());
        let (png, sure, stamp) = say(key);
        let b = [&[sure as u8][..], &stamp.to_le_bytes(), &(png.len() as u32).to_le_bytes(), &png].concat();
        if out.write_all(&b).and_then(|_| out.flush()).is_err() {
            break;
        }
    }
}

/// Keep the answer and show it where it is wanted.
fn fetch(ctx: &egui::Context, key: &str, (png, sure, stamp): Said) {
    let img = unpack(&png);
    let kept = (!of_a_window(key)).then(|| Kept { stamp, sure, used: today(), png });
    let mut g = CACHE.lock().unwrap();
    let slot = g.as_mut().and_then(|m| m.get_mut(key));
    let wanted = slot.is_some();
    let mut end = true;
    if let Some(s) = slot {
        // a poor answer counts only when the quick second and third try brought nothing better
        end = sure || s.none || s.tex.is_some() || s.tries >= 2;
        match img {
            Some(i) if end => {
                if s.tex.is_none() {
                    s.came = Some(Instant::now());
                }
                s.tex = Some(texture(ctx, key, i));
            }
            _ => s.none = end && s.tex.is_none(),
        }
        if !sure && s.again.is_none() {
            s.again = AGAIN.get(s.tries).map(|n| Instant::now() + Duration::from_secs(*n));
            s.tries += 1;
        }
    }
    drop(g);
    if let Some(k) = kept.filter(|_| end) {
        with(|p| p.put(key, k));
    }
    if wanted {
        for v in crate::surfaces() {
            ctx.request_repaint_of(v);
        }
    }
}

// ---------------------------------------------------------------- what is kept

/// The answer of Windows for one app.
struct Kept {
    /// of the app's file when Windows was asked
    stamp: u64,
    /// its own picture, not the plain sheet of Windows
    sure: bool,
    /// day of the last use
    used: u32,
    /// empty: it has none
    png: Vec<u8>,
}
#[derive(Default)]
struct Store {
    all: HashMap<String, Kept>,
    /// not yet in the file
    dirty: bool,
}
static STORE: Mutex<Option<Store>> = Mutex::new(None);
/// The first bytes of the file. A new number when the pictures are made differently.
const MAGIC: &[u8; 8] = b"LKICONS1";
/// Bytes of all pictures together, in memory and in the file.
const LIMIT: usize = 6 << 20;

/// Its picture is that of one window, only good while the window is there: not to be kept.
fn of_a_window(key: &str) -> bool {
    key.starts_with("window:") || host(key) && WINDOWS.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(key))
}
/// Use the store; the first use reads the file.
fn with<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    f(STORE.lock().unwrap().get_or_insert_with(|| std::fs::read(file()).ok().and_then(|b| Store::read(&b)).unwrap_or_default()))
}
fn file() -> std::path::PathBuf {
    std::env::var_os("LANEKIT_HOME").or_else(|| std::env::var_os("LOCALAPPDATA")).map_or_else(|| ".".into(), std::path::PathBuf::from).join("LaneKit").join("icons.bin")
}
fn today() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86400) as u32)
}
/// The same number for the same bytes, also after the next start (FNV-1a).
fn sum(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, c| (h ^ *c as u64).wrapping_mul(0x0100_0000_01b3))
}
/// The program behind an entry of the apps folder; none for a Store app.
pub fn program_of(key: &str) -> Option<String> {
    com();
    property(key, "System.Link.TargetParsingPath").filter(|f| !f.is_empty())
}
/// Changes when the app does: where its file is, how large and how old. The folder of a
/// Store app has the version in its name.
fn stamp(key: &str) -> u64 {
    let key = place(key);
    let file = if key.starts_with("shell:") {
        property(&key, "System.Link.TargetParsingPath").or_else(|| property(&key, "System.AppUserModel.PackageInstallPath")).unwrap_or_default()
    } else {
        crate::platform::expand_env(&key)
    };
    let m = std::fs::metadata(&file).ok().map(|m| (m.len(), m.modified().ok()));
    sum(format!("{file}|{m:?}").as_bytes())
}
/// The colours stay multiplied with their cover, so nothing is lost on the way back.
fn pack(i: &ColorImage) -> Vec<u8> {
    use image::{codecs::png::*, ImageEncoder};
    let raw: Vec<u8> = i.pixels.iter().flat_map(|p| p.to_array()).collect();
    let mut out = vec![];
    let e = PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::Adaptive);
    let _ = e.write_image(&raw, i.size[0] as u32, i.size[1] as u32, image::ExtendedColorType::Rgba8);
    out.shrink_to_fit();
    out
}
fn unpack(b: &[u8]) -> Option<ColorImage> {
    let i = image::load_from_memory_with_format(b, image::ImageFormat::Png).ok()?.into_rgba8();
    let size = [i.width() as usize, i.height() as usize];
    Some(ColorImage { size, pixels: i.pixels().map(|p| Color32::from_rgba_premultiplied(p.0[0], p.0[1], p.0[2], p.0[3])).collect() })
}

impl Store {
    /// The kept answer: a picture or the word that there is none, and whether it is sure.
    fn take(&mut self, key: &str) -> Option<(Option<ColorImage>, bool)> {
        let k = self.all.get_mut(key)?;
        k.used = today();
        if k.png.is_empty() {
            return Some((None, k.sure));
        }
        Some((Some(unpack(&k.png)?), k.sure))
    }
    fn put(&mut self, key: &str, k: Kept) {
        // while an app updates itself Windows may have no picture; the last good one stays
        if !k.sure && self.all.get(key).is_some_and(|o| o.sure) {
            return;
        }
        self.all.insert(key.into(), k);
        self.dirty = true;
        while self.all.values().map(|k| k.png.len()).sum::<usize>() > LIMIT {
            let Some(old) = self.all.iter().filter(|x| x.0 != key).min_by_key(|x| x.1.used).map(|x| x.0.clone()) else { break };
            self.all.remove(&old);
        }
    }
    /// Has Windows to be asked (again)?
    fn old(&self, key: &str, stamp: u64) -> bool {
        self.all.get(key).is_none_or(|k| !k.sure || k.stamp != stamp)
    }
    /// The file: magic, checksum of the rest, then every entry.
    fn bytes(&self) -> Vec<u8> {
        let mut b = vec![];
        for (key, k) in &self.all {
            b.extend((key.len() as u32).to_le_bytes());
            b.extend(key.as_bytes());
            b.extend(k.stamp.to_le_bytes());
            b.extend(k.used.to_le_bytes());
            b.push(k.sure as u8);
            b.extend((k.png.len() as u32).to_le_bytes());
            b.extend(&k.png);
        }
        [&MAGIC[..], &sum(&b).to_le_bytes(), &b].concat()
    }
    fn read(b: &[u8]) -> Option<Self> {
        fn cut<'a>(b: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (a, rest) = b.split_at_checked(n)?;
            *b = rest;
            Some(a)
        }
        fn num(b: &mut &[u8]) -> Option<u32> {
            Some(u32::from_le_bytes(cut(b, 4)?.try_into().ok()?))
        }
        fn long(b: &mut &[u8]) -> Option<u64> {
            Some(u64::from_le_bytes(cut(b, 8)?.try_into().ok()?))
        }
        let mut b = b.strip_prefix(MAGIC)?;
        if long(&mut b)? != sum(b) {
            return None;
        }
        let mut all = HashMap::new();
        while !b.is_empty() {
            let n = num(&mut b)? as usize;
            let key = std::str::from_utf8(cut(&mut b, n)?).ok()?.to_string();
            let (stamp, used, sure) = (long(&mut b)?, num(&mut b)?, cut(&mut b, 1)?[0] != 0);
            let n = num(&mut b)? as usize;
            all.insert(key, Kept { stamp, sure, used, png: cut(&mut b, n)?.to_vec() });
        }
        Some(Self { all, dirty: false })
    }
}
/// Write to `path` what is new, by way of a second file: a crash leaves the old one whole.
fn save(path: &std::path::Path) {
    let Some(b) = with(|s| std::mem::take(&mut s.dirty).then(|| s.bytes())) else { return };
    let tmp = path.with_extension("tmp");
    let _ = path.parent().map(std::fs::create_dir_all);
    if std::fs::write(&tmp, b).is_ok() {
        let _ = std::fs::rename(tmp, path);
    }
}

/// Get the pictures of all apps before anybody wants to see them. Another process asks
/// Windows: the parts of Explorer it needs would stay in our memory (40 MB) for good.
pub fn start() {
    std::thread::Builder::new().name("icon store".into()).spawn(|| {
        std::thread::sleep(Duration::from_secs(20)); // the start itself comes first
        loop {
            const QUIET: u32 = 0x0800_0000 | 0x4000; // no window, below normal priority
            let helper = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--icons").creation_flags(QUIET).status());
            if helper.is_ok_and(|s| s.success()) {
                if let Some(new) = std::fs::read(file()).ok().and_then(|b| Store::read(&b)) {
                    with(|s| {
                        let dirty = s.dirty;
                        new.all.into_iter().for_each(|(key, k)| s.put(&key, k));
                        s.dirty = dirty;
                    });
                }
            }
            // what was asked for in between is written once a minute; the helper runs every six hours
            for _ in 0..360 {
                save(&file());
                std::thread::sleep(Duration::from_secs(60));
            }
        }
    }).unwrap();
}
/// Body of `lanekit --icons`: one app at a time, only those that are missing or have
/// changed. It ends with the shell, so that nothing holds the program's file.
pub fn helper() {
    let alone = || !crate::update::shell_runs();
    let apps = std::thread::spawn(installed).join().unwrap_or_default(); // its own thread: it needs another kind of COM
    crate::shared::init(Default::default());
    crate::shared::get().apps = std::sync::Arc::new(apps.clone());
    for (i, a) in apps.iter().enumerate() {
        if i % 40 == 39 {
            save(&file()); // the first round takes minutes; an early end loses little
        }
        let key = &a.target;
        let stamp = asking(|| stamp(key));
        let ask = with(|s| s.old(key, stamp));
        if ask {
            let (img, sure) = asking(|| picture(key));
            with(|s| s.put(key, Kept { stamp, sure, used: today(), png: img.as_ref().map(pack).unwrap_or_default() }));
        }
        // one picture is 25 to 85 ms of work
        for _ in 0..if ask { 10 } else { 1 } {
            if alone() {
                return save(&file());
            }
            std::thread::sleep(Duration::from_millis(if ask { 100 } else { 20 }));
        }
    }
    save(&file());
}

/// A new window of the program `key`. Its own picture may help where the file has none.
pub fn window(key: &str, hwnd: isize) {
    if key.is_empty() {
        return;
    }
    WINDOWS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key.to_string(), hwnd);
    if let Some(s) = CACHE.lock().unwrap().as_mut().and_then(|m| m.get_mut(key)) {
        if s.tries > 0 || host(key) {
            (s.tries, s.again) = (0, Some(Instant::now()));
        }
    }
}

/// Pixels of a finished picture. The largest an icon is drawn is 108.
const SIDE: usize = 128;

/// Let go of the pictures the app list has shown, except those in `keep`: 190 apps
/// are 60 MB. They wait a while first, the list is often opened twice.
pub fn trim(keep: &[String]) {
    let mut g = CACHE.lock().unwrap();
    if let Some(m) = g.as_mut().filter(|m| m.len() > keep.len()) {
        m.retain(|k, v| v.used.elapsed().as_secs() < 12 || keep.contains(k));
    }
}

/// An app's picture in LaneKit's size, and whether it is really its own.
fn picture(key: &str) -> (Option<ColorImage>, bool) {
    if let Some(h) = key.strip_prefix("window:") {
        let i = h.parse().ok().and_then(of_window);
        let sure = i.is_some();
        return (i, sure);
    }
    let key = &place(key);
    let hwnd = WINDOWS.lock().unwrap().as_ref().and_then(|m| m.get(key)).copied();
    // the window knows better than a file that runs many different programs
    if let Some(i) = hwnd.filter(|_| host(key)).and_then(of_window) {
        return (Some(i), true);
    }
    if let Some(i) = of_file(key) {
        return (Some(i), true);
    }
    let own = elsewhere(key).iter().find_map(|k| of_file(k)).or_else(|| hwnd.and_then(of_window));
    let sure = own.is_some();
    // the plain sheet of Windows is still better than nothing
    (own.or_else(|| load(key, 256).map(even)), sure)
}
/// The picture of a file or an entry of the app list, unless it is one of the blank ones.
fn of_file(key: &str) -> Option<ColorImage> {
    let i = load(key, 256).filter(|i| !blank(i))?;
    // An old program only has small pictures. Windows then draws a thin frame with
    // the small one in the middle; take the small one and set it on a plate.
    if framed(&i) { load(key, 48).map(plated) } else { Some(even(i)) }
}
/// Nothing in it, or what Windows draws for a file without a picture: the empty window
/// of a program, the white sheet of an unknown file.
fn blank(i: &ColorImage) -> bool {
    static PLAIN: OnceLock<Vec<ColorImage>> = OnceLock::new();
    let plain = PLAIN.get_or_init(|| {
        let none = std::env::temp_dir().join("lanekit.no-such-kind");
        let _ = std::fs::write(&none, "");
        let v = ["%SystemRoot%\\System32\\svchost.exe", &none.to_string_lossy()].iter().filter_map(|k| load(k, 256)).collect();
        let _ = std::fs::remove_file(none);
        v
    });
    !i.pixels.iter().any(|c| c.a() > 24) || plain.iter().any(|p| p.size == i.size && p.pixels == i.pixels)
}
/// Programs that run other people's apps: the file's picture says nothing about the app.
fn host(key: &str) -> bool {
    let f = key.rsplit('\\').next().unwrap_or(key).to_lowercase();
    ["java.exe", "javaw.exe", "python.exe", "pythonw.exe", "electron.exe", "nw.exe", "mshta.exe", "autohotkey.exe", "autohotkey64.exe", "autohotkeyu64.exe", "applicationframehost.exe"].contains(&f.as_str())
}
/// Tools are listed by their bare name; Windows wants to know where they are.
fn place(key: &str) -> String {
    // two pages of the old Control Panel: their files only show a gear
    match key {
        "ncpa.cpl" => return "shell:::{7007ACC7-3202-11D1-AAD2-00805FC1270E}".into(),
        "appwiz.cpl" => return "shell:::{7B81BE6A-CE2B-4676-A29E-EB907A5126C5}".into(),
        _ => {}
    }
    if !key.contains(['\\', '/', ':']) {
        for dir in ["%SystemRoot%\\System32\\", "%SystemRoot%\\"] {
            let full = crate::platform::expand_env(&format!("{dir}{key}"));
            if std::path::Path::new(&full).exists() {
                return full;
            }
        }
    }
    key.to_string()
}
/// Other places that may have the picture of `key`.
fn elsewhere(key: &str) -> Vec<String> {
    let mut v = vec![];
    let file = if key.starts_with("shell:") { property(key, "System.Link.TargetParsingPath").unwrap_or_default() } else { key.to_string() };
    if !file.contains('\\') {
        return v;
    }
    // a Store app: the picture belongs to its entry in the app list
    if let Some(f) = crate::tray::family(&file) {
        let start = format!("shell:appsfolder\\{f}!");
        v.extend(crate::shared::get().apps.iter().filter(|a| a.target.to_lowercase().starts_with(&start)).map(|a| a.target.clone()));
    }
    if file != key {
        v.push(file.clone());
    }
    v.extend(newer(std::path::Path::new(&file)));
    // a picture that lies beside the program
    let p = std::path::Path::new(&file);
    if let (Some(dir), Some(name)) = (p.parent(), p.file_stem()) {
        for d in [dir.to_path_buf(), dir.join("bin"), dir.join("resources")] {
            v.push(d.join(name).with_extension("ico").to_string_lossy().into_owned());
        }
    }
    v.retain(|f| f.starts_with("shell:") || std::path::Path::new(f).exists());
    v
}
/// An app that updates itself has a folder per version ("app-1.2", "version-ab12"), and its
/// shortcut may still lead to one that is gone. The newest folder beside it has the program.
fn newer(file: &std::path::Path) -> Option<String> {
    let (name, dir) = (file.file_name()?, file.parent()?);
    if file.exists() || !dir.file_name()?.to_string_lossy().contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let all = std::fs::read_dir(dir.parent()?).ok()?;
    all.flatten().map(|d| d.path().join(name)).filter(|f| f.exists()).max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok()).map(|f| f.to_string_lossy().into_owned())
}
fn property(key: &str, name: &str) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(key), None).ok()?;
        let mut k = PROPERTYKEY::default();
        PropertiesSystem::PSGetPropertyKeyFromName(&HSTRING::from(name), &mut k).ok()?;
        let p = i.GetString(&k).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}
/// The picture a window carries, the one the taskbar shows.
fn of_window(hwnd: isize) -> Option<ColorImage> {
    let icon = crate::platform::window_icon(hwnd)?;
    unsafe {
        let mut n = ICONINFO::default();
        GetIconInfo(HICON(icon as *mut _), &mut n).ok()?;
        let (c, m) = (bitmap(n.hbmColor), bitmap(n.hbmMask));
        let _ = (DeleteObject(n.hbmColor.into()), DeleteObject(n.hbmMask.into()));
        let mut c = c?;
        let solid = c.pixels.iter().all(|p| p.a() == 255);
        for (i, p) in c.pixels.iter_mut().enumerate() {
            let [r, g, b, a] = p.to_array();
            // old icons say with a second picture what is see-through
            let out = solid && m.as_ref().is_some_and(|m| m.size == [n.xHotspot as usize * 2, n.yHotspot as usize * 2] && m.pixels.get(i).is_some_and(|q| q.r() > 127));
            *p = if out { Color32::TRANSPARENT } else { Color32::from_rgba_unmultiplied(r, g, b, a) };
        }
        if blank(&c) {
            return None;
        }
        Some(if c.size[0] <= 48 { plated(c) } else { even(c) })
    }
}
/// A line around the edge and nothing right behind it.
fn framed(i: &ColorImage) -> bool {
    let [w, h] = i.size;
    if w < 200 || h < 200 {
        return false;
    }
    let row = |y: usize| (0..w).filter(|x| i.pixels[y * w + x].a() > 24).count();
    let first = (0..h / 4).find(|y| row(*y) > w / 2);
    first.is_some_and(|y| (8..h / 5).all(|d| row(y + d) <= 14))
}
fn plated(i: ColorImage) -> ColorImage {
    const N: usize = SIDE;
    const IN: usize = SIDE * 92 / 160;
    let small = even(i);
    let src = image::RgbaImage::from_fn(N as u32, N as u32, |x, y| image::Rgba(small.pixels[y as usize * N + x as usize].to_array()));
    let s = image::imageops::resize(&src, IN as u32, IN as u32, image::imageops::FilterType::Triangle);
    let mut out = ColorImage::new([N, N], Color32::TRANSPARENT);
    let o = (N - IN) / 2;
    for y in 0..N {
        for x in 0..N {
            let d = crate::theme::squircle((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32) * N as f32;
            let shade = 250 - (y * 22 / N) as u8;
            let mut c = Color32::from_rgb(shade, shade, shade.saturating_add(3));
            if (o..o + IN).contains(&x) && (o..o + IN).contains(&y) {
                let p = s.get_pixel((x - o) as u32, (y - o) as u32).0;
                let k = 255 - p[3] as u32;
                let f = |a: u8, b: u8| (a as u32 + b as u32 * k / 255).min(255) as u8;
                c = Color32::from_rgb(f(p[0], c.r()), f(p[1], c.g()), f(p[2], c.b()));
            }
            out.pixels[y * N + x] = c.gamma_multiply((d + 0.5).clamp(0.0, 1.0));
        }
    }
    out
}

pub fn load(key: &str, size: i32) -> Option<ColorImage> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(crate::platform::expand_env(key)), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let img = bitmap(bmp);
        let _ = DeleteObject(bmp.into());
        img
    }
}

/// What a file looks like: a picture of what is in it (true), or else the icon of its kind.
/// Not from the memory of a program that is going to be asked again: files change.
pub fn thumb(path: &std::path::Path, size: i32) -> Option<(ColorImage, bool)> {
    asking(|| unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let get = |how| {
            let bmp = f.GetImage(SIZE { cx: size, cy: size }, how).ok()?;
            let img = bitmap(bmp);
            let _ = DeleteObject(bmp.into());
            img
        };
        get(SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).map(|i| (i, true)).or_else(|| get(SIIGBF_ICONONLY).map(|i| (i, false)))
    })
}

/// Give every icon the same visual size. Empty borders go, the picture itself
/// stays. A full square plate gets the corner of LaneKit's own icons.
fn even(img: ColorImage) -> ColorImage {
    const N: usize = SIDE;
    let [w, h] = img.size;
    let solid = |x: usize, y: usize| img.pixels[y * w + x].a();
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if solid(x, y) > 24 {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    if r <= l || b <= t {
        return img;
    }
    let (cw, ch) = (r - l, b - t);
    let full = (t..b).map(|y| (l..r).filter(|x| solid(*x, y) > 200).count()).sum::<usize>() as f32 / (cw * ch) as f32;
    let plate = full > 0.93 && (cw as f32 / ch as f32 - 1.0).abs() < 0.07;
    let k = N as f32 * if plate { 0.97 } else { 0.94 } / cw.max(ch) as f32;
    let (nw, nh) = (((cw as f32 * k).round() as u32).clamp(1, N as u32), ((ch as f32 * k).round() as u32).clamp(1, N as u32));
    let src = image::RgbaImage::from_fn(cw as u32, ch as u32, |x, y| image::Rgba(img.pixels[(y as usize + t) * w + x as usize + l].to_array()));
    let s = image::imageops::resize(&src, nw, nh, image::imageops::FilterType::CatmullRom);
    let (ox, oy) = ((N - nw as usize) / 2, (N - nh as usize) / 2);
    let mut out = ColorImage::new([N, N], Color32::TRANSPARENT);
    for (x, y, p) in s.enumerate_pixels() {
        let [r, g, b, a] = p.0;
        // sharpening may push a colour past its cover
        let mut c = Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a);
        let (px, py) = (ox + x as usize, oy + y as usize);
        if plate {
            let d = crate::theme::squircle((px as f32 + 0.5) / N as f32, (py as f32 + 0.5) / N as f32) * N as f32;
            c = c.gamma_multiply((d + 0.5).clamp(0.0, 1.0));
        }
        out.pixels[py * N + px] = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drawn(size: usize, from: usize, to: usize, round: bool) -> ColorImage {
        let mut i = ColorImage::new([size, size], Color32::TRANSPARENT);
        let (m, r) = ((from + to) as f32 / 2.0, (to - from) as f32 / 2.0);
        for y in from..to {
            for x in from..to {
                if !round || (x as f32 + 0.5 - m).hypot(y as f32 + 0.5 - m) <= r {
                    i.pixels[y * size + x] = Color32::RED;
                }
            }
        }
        i
    }
    fn width(i: &ColorImage) -> usize {
        let w = i.size[0];
        i.pixels[w * (w / 2)..w * (w / 2 + 1)].iter().filter(|c| c.a() > 127).count()
    }
    fn kept(stamp: u64, sure: bool, used: u32, png: Vec<u8>) -> Kept {
        Kept { stamp, sure, used, png }
    }
    #[test]
    fn kept_pictures_come_back_the_same() {
        let mut i = even(drawn(256, 0, 256, true));
        i.pixels[64 * SIDE + 64] = Color32::from_rgba_premultiplied(9, 1, 0, 77);
        let mut s = Store::default();
        s.put("shell:AppsFolder\\Ä!App", kept(7, true, 1, pack(&i)));
        s.put("none", kept(8, false, 1, vec![]));
        assert!(s.dirty);
        let mut s = Store::read(&s.bytes()).unwrap();
        assert!(!s.dirty && s.take("other").is_none());
        let (p, sure) = s.take("shell:AppsFolder\\Ä!App").unwrap();
        assert!(sure && p.unwrap() == i);
        assert!(matches!(s.take("none"), Some((None, false))));
        assert_eq!(s.all["none"].used, today());
    }
    #[test]
    fn a_changed_app_is_asked_again() {
        let f = std::env::temp_dir().join("lanekit-stamp.exe");
        let key = f.to_string_lossy().into_owned();
        std::fs::write(&f, "one").unwrap();
        let mut s = Store::default();
        assert!(s.old(&key, stamp(&key)));
        s.put(&key, kept(stamp(&key), true, 1, vec![1]));
        assert!(!s.old(&key, stamp(&key)));
        std::fs::write(&f, "three").unwrap();
        assert!(s.old(&key, stamp(&key)));
        // a poor answer never takes the place of a good one, a good one does
        s.put(&key, kept(stamp(&key), false, 1, vec![2]));
        assert_eq!(s.all[&key].png, [1]);
        s.put(&key, kept(stamp(&key), true, 1, vec![3]));
        assert!(s.all[&key].png == [3] && !s.old(&key, stamp(&key)));
        let _ = std::fs::remove_file(f);
        assert!(s.old(&key, stamp(&key)));
    }
    #[test]
    fn a_damaged_file_is_ignored() {
        let mut s = Store::default();
        s.put("a", kept(1, true, 1, vec![5; 300]));
        let b = s.bytes();
        assert!(Store::read(&b).is_some());
        for n in 0..b.len() {
            assert!(Store::read(&b[..n]).is_none(), "cut at {n}");
            let mut c = b.clone();
            c[n] ^= 4;
            assert!(Store::read(&c).is_none(), "changed at {n}");
        }
        // lengths that lie, under a right checksum
        let lie = u32::MAX.to_le_bytes();
        assert!(Store::read(&[&MAGIC[..], &sum(&lie).to_le_bytes(), &lie].concat()).is_none());
        // a picture that cannot be read is asked for again
        assert!(s.take("a").is_none());
    }
    #[test]
    fn the_store_stays_small() {
        let mut s = Store::default();
        for i in 0..10 {
            s.put(&i.to_string(), kept(1, true, 100 - i, vec![0; LIMIT / 8]));
        }
        assert!(s.all.values().map(|k| k.png.len()).sum::<usize>() <= LIMIT);
        assert!(s.all.contains_key("0") && s.all.contains_key("9") && !s.all.contains_key("7"), "the longest unused goes");
    }
    /// cargo test --release store_cost -- --ignored --nocapture: size and speed with the apps of this PC; writes only to the temp folder
    #[test]
    #[ignore]
    fn store_cost() {
        com();
        crate::shared::init(crate::config::Config::default());
        shared_apps();
        *STORE.lock().unwrap() = Some(Store::default());
        let (ctx, apps) = (egui::Context::default(), crate::shared::get().apps.clone());
        let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
        let ask = |a: &App| std::thread::scope(|s| s.spawn(|| asking(|| stamp(&a.target))).join().unwrap());
        let t = Instant::now();
        std::thread::scope(|s| { s.spawn(|| apps.iter().for_each(|a| fetch(&ctx, &a.target, say(&a.target)))); });
        println!("ask Windows: {} apps in {:.0} ms", apps.len(), ms(t));
        let t = Instant::now();
        let old: Vec<_> = apps.iter().filter(|a| { let n = ask(a); with(|s| s.old(&a.target, n)) }).map(|a| &a.name).collect();
        println!("look for changes: {:.0} ms, would ask again {old:?}", ms(t));
        println!("no file known: {:?}", apps.iter().filter(|a| ask(a) == sum(b"|None")).map(|a| &a.name).collect::<Vec<_>>());
        let path = std::env::temp_dir().join("lanekit-icons.bin");
        let t = Instant::now();
        save(&path);
        println!("save: {:.1} ms, {} KB", ms(t), path.metadata().unwrap().len() / 1024);
        let t = Instant::now();
        *STORE.lock().unwrap() = Store::read(&std::fs::read(&path).unwrap());
        println!("read: {:.1} ms, {} entries", ms(t), with(|s| s.all.len()));
        for n in [7, 40, 56] {
            *CACHE.lock().unwrap() = None;
            let t = Instant::now();
            let got = apps.iter().take(n).filter(|a| look(&ctx, &a.target).tex.is_some()).count();
            println!("first frame: {got} of {n} pictures in {:.1} ms", ms(t));
        }
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn icons_get_one_size() {
        let a = even(drawn(256, 0, 256, true));
        let b = even(drawn(256, 40, 216, true));
        let c = even(drawn(48, 8, 40, true));
        assert!(width(&a).abs_diff(width(&b)) <= 1 && width(&a).abs_diff(width(&c)) <= 2, "{} {} {}", width(&a), width(&b), width(&c));
    }
    #[test]
    fn a_small_picture_in_a_frame_is_noticed() {
        let mut f = drawn(256, 104, 152, false);
        for k in 0..256 {
            for p in [k, 255 * 256 + k, k * 256, k * 256 + 255] {
                f.pixels[p] = Color32::GRAY;
            }
        }
        assert!(framed(&f));
        assert!(!framed(&drawn(256, 0, 256, false)) && !framed(&drawn(256, 40, 216, true)) && !framed(&drawn(256, 0, 256, true)));
        let p = plated(drawn(48, 0, 48, false));
        assert_eq!((p.pixels[0].a(), p.pixels[64 * SIDE + 64]), (0, Color32::RED));
    }
    /// cargo test frames -- --ignored --nocapture: what Windows gives for old icons
    #[test]
    #[ignore]
    fn frames() {
        for a in installed().iter().filter(|a| ["About Java", "XAMPP Control Panel", "Database Compare"].contains(&a.name.as_str())) {
            let i = load(&a.target, 256).unwrap();
            let [w, h] = i.size;
            println!("{} {w}x{h} framed {}", a.name, framed(&i));
            for y in [0, 1, 2, 3, 4, 5, 8, 20, 40] { println!("  row {y}: {} over 24, {} over 0", (0..w).filter(|x| i.pixels[y * w + x].a() > 24).count(), (0..w).filter(|x| i.pixels[y * w + x].a() > 0).count()); }
        }
    }
    /// cargo test --release all_icons -- --ignored --nocapture: the picture of every app on this PC, on one sheet
    #[test]
    #[ignore]
    fn all_icons() {
        com();
        crate::shared::init(crate::config::Config::default());
        shared_apps();
        let mut keys: Vec<(String, String)> = installed().into_iter().map(|a| (a.target, a.name)).collect();
        for path in crate::platform::tray_programs().iter().map(|s| crate::tray::full_path(&s.path)).chain(crate::platform::processes(|_| true).into_iter().map(|p| p.1)) {
            if !keys.iter().any(|k| k.0.eq_ignore_ascii_case(&path)) {
                let name = path.rsplit('\\').next().unwrap_or("").to_string();
                keys.push((path, format!("* {name}")));
            }
        }
        let hash = |i: &ColorImage| i.pixels.iter().fold(7u64, |h, c| h.wrapping_mul(31).wrapping_add(u32::from_le_bytes(c.to_array()) as u64));
        let mut seen: HashMap<u64, Vec<usize>> = HashMap::new();
        let (cols, cell) = (20, SIDE / 2);
        let start = Instant::now();
        let mut sheet = image::RgbaImage::from_pixel((cols * cell) as u32, (keys.len().div_ceil(cols) * cell) as u32, image::Rgba([90, 100, 115, 255]));
        for (n, (key, name)) in keys.iter().enumerate() {
            let (Some(p), sure) = std::thread::scope(|s| s.spawn(|| asking(|| picture(key))).join().unwrap()) else { println!("NONE {n} {name} | {key}"); continue };
            if !sure { println!("BLANK {n} {name} | {key}") }
            let some = p.pixels.iter().filter(|c| c.a() > 24).count();
            if some < SIDE * SIDE / 40 { println!("EMPTY {n} {name} | {key}") }
            seen.entry(hash(&p)).or_default().push(n);
            for y in 0..p.size[1] / 2 { for x in 0..p.size[0] / 2 {
                let c = p.pixels[y * 2 * p.size[0] + x * 2];
                let q = sheet.get_pixel_mut((n % cols * cell + x) as u32, (n / cols * cell + y) as u32);
                for k in 0..3 { q.0[k] = (c.to_array()[k] as u32 + q.0[k] as u32 * (255 - c.a() as u32) / 255).min(255) as u8 }
            } }
        }
        for v in seen.values().filter(|v| v.len() > 2) { println!("SAME {}", v.iter().map(|n| format!("{n} {}", keys[*n].1)).collect::<Vec<_>>().join(", ")) }
        println!("{} pictures in {} ms", keys.len(), start.elapsed().as_millis());
        sheet.save(std::env::temp_dir().join("lanekit-ikon.png")).unwrap();
    }
    /// cargo test --release window_pictures -- --ignored --nocapture: what the open windows carry themselves
    #[test]
    #[ignore]
    fn window_pictures() {
        for h in crate::platform::all_top_windows().into_iter().filter(|h| crate::platform::is_app_window(*h, false)) {
            let i = asking(|| of_window(h));
            println!("WIN {} | {:?} {} | id {:?}", crate::platform::exe_path(h).rsplit('\\').next().unwrap_or(""), i.as_ref().map(|i| i.size), i.is_some_and(|i| i.pixels[SIDE * SIDE / 2 + SIDE / 2].a() > 0), window_app_id(h));
        }
        for a in installed().iter().filter(|a| a.target.contains("_crx_")) { println!("WEB {} {}", a.name, a.target) }
    }
    fn shared_apps() {
        crate::shared::get().apps = std::sync::Arc::new(installed());
    }
    #[test]
    fn tools_and_moved_versions_are_found() {
        com();
        assert!(place("devmgmt.msc").to_lowercase().ends_with("\\system32\\devmgmt.msc"));
        assert_eq!(place("shell:startup"), "shell:startup");
        let d = std::env::temp_dir().join("lanekit-versions");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("app-2.0")).unwrap();
        std::fs::write(d.join("app-2.0/a.exe"), "").unwrap();
        assert!(newer(&d.join("app-1.0/a.exe")).unwrap().ends_with("app-2.0\\a.exe"));
        assert_eq!((newer(&d.join("app-2.0/a.exe")), newer(&d.join("app-1.0/b.exe")), newer(&d.join("old/a.exe"))), (None, None, None));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn the_blank_pictures_of_windows_are_known() {
        com();
        assert!(blank(&load("%SystemRoot%\\System32\\svchost.exe", 256).unwrap()));
        assert!(!blank(&load("%SystemRoot%\\explorer.exe", 256).unwrap()));
        assert!(blank(&ColorImage::new([8, 8], Color32::TRANSPARENT)));
    }
    #[test]
    fn square_plates_get_round_corners_and_round_ones_keep_theirs() {
        let p = even(drawn(256, 0, 256, false));
        assert_eq!(p.pixels[3 * SIDE + 3].a(), 0);
        assert_eq!(p.pixels[64 * SIDE + 64], Color32::RED);
        assert!(width(&p) >= 122);
        let empty = even(ColorImage::new([64, 64], Color32::TRANSPARENT));
        assert_eq!(empty.size, [64, 64]);
    }
}

unsafe fn bitmap(b: HBITMAP) -> Option<ColorImage> {
    let mut bm = BITMAP::default();
    GetObjectW(b.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, b, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    let opaque = buf.chunks_exact(4).all(|c| c[3] == 0);
    let pixels = buf.chunks_exact(4).map(|c| Color32::from_rgba_premultiplied(c[2], c[1], c[0], if opaque { 255 } else { c[3] })).collect();
    Some(ColorImage { size: [w as usize, h as usize], pixels })
}

/// The Start Menu id of a window (needed for Store apps, which all share one exe).
/// `window_app_id`, asked at most every 2 s for a window: the Dock wants to know in every picture.
pub fn app_id(hwnd: isize) -> Option<String> {
    type Known = std::collections::HashMap<isize, (std::time::Instant, Option<String>)>;
    static KNOWN: std::sync::Mutex<Option<Known>> = std::sync::Mutex::new(None);
    let old = KNOWN.lock().unwrap().get_or_insert_with(Default::default).get(&hwnd).cloned();
    if let Some((_, id)) = old.filter(|o| o.0.elapsed().as_secs() < 2) {
        return id;
    }
    let id = window_app_id(hwnd);
    let mut g = KNOWN.lock().unwrap();
    let m = g.get_or_insert_with(Default::default);
    m.retain(|_, o| o.0.elapsed().as_secs() < 60);
    m.insert(hwnd, (std::time::Instant::now(), id.clone()));
    id
}
pub fn window_app_id(hwnd: isize) -> Option<String> {
    const KEY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(HWND(hwnd as *mut _)).ok()?;
        let v = s.GetValue(&KEY).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        t.filter(|t| !t.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    /// what to launch, also the icon key
    pub target: String,
    /// "App" | "Store" | "Tool"
    pub kind: &'static str,
}

/// Every app in the Windows app list, plus a few system tools.
pub fn installed() -> Vec<App> {
    com();
    let mut out = vec![];
    unsafe {
        let run = || -> windows::core::Result<Vec<App>> {
            let mut v = vec![];
            let folder: IShellItem = SHCreateItemFromParsingName(windows::core::w!("shell:AppsFolder"), None)?;
            let e: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut one = [None];
                let mut n = 0;
                if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(it) = one[0].take() else { break };
                let get = |k| -> Option<String> {
                    let p = it.GetDisplayName(k).ok()?;
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                };
                if let (Some(name), Some(id)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_PARENTRELATIVEPARSING)) {
                    let low = name.to_lowercase();
                    // manuals and web pages are in the Start Menu too, but they are no apps
                    let end = id.to_lowercase();
                    let paper = [".txt", ".chm", ".htm", ".html", ".url", ".pdf", ".rtf", ".hlp", ".md", ".doc", ".ini"].iter().any(|e| end.ends_with(e));
                    if paper || low.contains("uninstall") || low.contains("readme") || id.starts_with("http") {
                        continue;
                    }
                    let kind = if id.contains('!') { "Store" } else { "App" };
                    v.push(App { name, target: format!("shell:AppsFolder\\{id}"), kind });
                }
            }
            Ok(v)
        };
        out.extend(run().unwrap_or_default());
    }
    for (n, t) in [("Task Manager", "taskmgr.exe"), ("Device Manager", "devmgmt.msc"), ("Disk Management", "diskmgmt.msc"), ("Services", "services.msc"), ("Event Viewer", "eventvwr.msc"), ("Network Connections", "ncpa.cpl"), ("Programs and Features", "appwiz.cpl"), ("Registry Editor", "regedit.exe"), ("Startup Folder", "shell:startup")] {
        if !out.iter().any(|a: &App| a.name.eq_ignore_ascii_case(n)) {
            out.push(App { name: n.into(), target: t.into(), kind: "Tool" });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

