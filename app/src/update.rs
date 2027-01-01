//! New versions: ask GitHub once a day, say so in the Notch, fetch the setup,
//! check it and hand over to a small helper that runs it and starts LaneKit again.

use crate::config::Config;
use crate::theme::tr;
use crate::{platform as p, pulse, shared, wm};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOOK: &str = "https://api.github.com/repos/drexjgobgt/lanekit/releases/latest";
const RELEASES: &str = "https://github.com/drexjgobgt/lanekit/releases";
const SETUP: &str = "LaneKit-Setup.exe";
const MAX: u64 = 200 << 20;
const DAY: i64 = 24 * 3600;
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Release {
    version: String,
    tag: String,
    url: String,
    size: u64,
    /// 64 hex digits, or empty when GitHub gave none
    sha: String,
}

impl Release {
    /// A rebuilt release of the version that runs now.
    fn again(&self) -> bool {
        same(&self.version, VERSION)
    }
    /// What it is remembered by: a rebuilt release is a new one.
    fn key(&self) -> String {
        if self.again() { format!("{} {}", self.version, self.sha) } else { self.version.clone() }
    }
    fn title(&self) -> String {
        format!("LaneKit {} {}", self.version, if self.again() { tr("punya perbaikan", "has a fix") } else { tr("sudah tersedia", "is ready") })
    }
}

/// update.json in the config folder.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// when GitHub was last asked, in seconds
    looked: i64,
    /// the last answer had nothing newer
    newest: bool,
    release: Option<Release>,
    /// the release the Notch has already announced (see `Release::key`)
    told: String,
    /// the version that ran last
    ran: String,
    /// the last update LaneKit began by itself
    tried: (String, i64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fail {
    Offline,
    Busy,
    Odd,
    Disk,
    Mismatch,
    Setup,
}
impl Fail {
    fn text(self) -> &'static str {
        match self {
            Fail::Offline => tr("GitHub tidak terjangkau. Cek koneksi internet", "GitHub cannot be reached. Check the connection"),
            Fail::Busy => tr("GitHub minta menunggu. Coba lagi satu jam lagi", "GitHub asks to wait. Try again in an hour"),
            Fail::Odd => tr("Jawaban GitHub tidak terbaca. Coba lagi nanti", "GitHub's answer made no sense. Try again later"),
            Fail::Disk => tr("Unduhan tidak bisa disimpan di disk", "The download could not be saved"),
            Fail::Mismatch => tr("Unduhan rusak, jadi tidak dipasang", "The download was damaged, so it was not installed"),
            Fail::Setup => tr("Setup tidak selesai. Versi lama tetap jalan", "The setup did not finish. The old version stays"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    Looking,
    Loading(u32),
    Installing,
    Failed(Fail),
}

static STAGE: Mutex<Stage> = Mutex::new(Stage::Idle);
static SAVED: Mutex<Option<Saved>> = Mutex::new(None);
static SAID: Mutex<Option<Instant>> = Mutex::new(None);

// ------------------------------------------------------------------- rules

/// "v0.10.0" as numbers. Anything else, such as "1.0-beta", is no version.
fn numbers(s: &str) -> Option<Vec<u32>> {
    let mut n = s.strip_prefix('v').unwrap_or(s).split('.').map(|x| x.parse().ok().filter(|_| x.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<Vec<u32>>>()?;
    n.resize(n.len().max(4), 0); // 0.9 is 0.9.0
    Some(n)
}
fn newer(a: &str, than: &str) -> bool {
    matches!((numbers(a), numbers(than)), (Some(a), Some(b)) if a > b)
}

fn same(a: &str, b: &str) -> bool {
    numbers(a).is_some() && numbers(a) == numbers(b)
}
fn is_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
/// Is this release for a copy of version `own` that came from the setup `from`?
/// A release can be rebuilt under its old number; then only the setup's checksum differs.
/// A copy that does not know its setup (from a zip, or built by hand) waits for a higher number.
fn wanted(tag: &str, sha: &str, own: &str, from: &str) -> bool {
    newer(tag, own) || same(tag, own) && is_sha(sha) && is_sha(from) && !sha.eq_ignore_ascii_case(from)
}
/// The checksum of the setup this copy came from; the setup writes it beside the program.
fn origin() -> &'static str {
    static SHA: OnceLock<String> = OnceLock::new();
    SHA.get_or_init(|| std::env::current_exe().ok().and_then(|e| std::fs::read_to_string(e.with_file_name("setup.sha256")).ok()).map(|s| s.trim().to_lowercase()).unwrap_or_default())
}

/// http://127.0.0.1:<port>/..., and not http://127.0.0.1:80@elsewhere/
fn local(url: &str) -> bool {
    url.strip_prefix("http://127.0.0.1:").and_then(|r| r.split('/').next()).is_some_and(|port| port.parse::<u16>().is_ok())
}
fn allowed(url: &str, testing: bool) -> bool {
    let ours = url.strip_prefix(RELEASES).is_some_and(|r| r.starts_with("/download/")) && !url.contains("..") && !url.contains(['%', '\\', '?', '#']);
    ours || testing && local(url)
}
fn sound(r: &Release, testing: bool) -> bool {
    allowed(&r.url, testing) && (1..=MAX).contains(&r.size) && r.sha.len() == 64
}

/// What GitHub said: a release for this copy (see `wanted`), or None.
fn read_answer(body: &[u8], own: &str, from: &str) -> Result<Option<Release>, Fail> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|_| Fail::Odd)?;
    let tag = v["tag_name"].as_str().ok_or(Fail::Odd)?;
    let a = v["assets"].as_array().and_then(|l| l.iter().find(|a| a["name"] == SETUP)).unwrap_or(&serde_json::Value::Null);
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| is_sha(d)).unwrap_or("");
    if v["draft"] == true || v["prerelease"] == true || !wanted(tag, sha, own, from) {
        return Ok(None);
    }
    Ok(Some(Release {
        version: tag.strip_prefix('v').unwrap_or(tag).into(),
        tag: tag.into(),
        url: a["browser_download_url"].as_str().unwrap_or("").into(),
        size: a["size"].as_u64().unwrap_or(0),
        sha: sha.to_lowercase(),
    }))
}

/// A day has passed, or the clock was set back.
fn due(now: i64, last: i64) -> bool {
    last > now || now - last >= DAY
}
fn alone(untouched: u32, busy: bool) -> bool {
    untouched >= 300 && !busy
}
/// May the update start by itself? Once a day for each version.
fn by_itself(version: &str, tried: &(String, i64), now: i64, alone: bool) -> bool {
    alone && (tried.0 != version || due(now, tried.1))
}

// ------------------------------------------------------------------- state

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
fn file() -> PathBuf {
    Config::dir().join("update.json")
}
fn load() -> Saved {
    if shared::is_demo() {
        return Saved { newest: true, ..Default::default() };
    }
    let mut s: Saved = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if s.release.as_ref().is_some_and(|r| !wanted(&r.version, &r.sha, VERSION, origin())) {
        (s.release, s.newest) = (None, true); // it is this one now
    }
    s
}
fn saved() -> Saved {
    SAVED.lock().unwrap().get_or_insert_with(load).clone()
}
fn keep<R>(f: impl FnOnce(&mut Saved) -> R) -> R {
    let mut g = SAVED.lock().unwrap();
    let s = g.get_or_insert_with(load);
    let r = f(s);
    let _ = std::fs::create_dir_all(Config::dir());
    let tmp = file().with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(s).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(tmp, file());
    }
    r
}

fn set(s: Stage) {
    *STAGE.lock().unwrap() = s;
    pulse::repaint(crate::SETTINGS_ID);
}
/// Start a job unless one is running; gives back what was there before.
fn begin(s: Stage) -> Option<Stage> {
    let mut g = STAGE.lock().unwrap();
    let before = *g;
    if matches!(before, Stage::Looking | Stage::Loading(_) | Stage::Installing) {
        return None;
    }
    *g = s;
    drop(g);
    pulse::repaint(crate::SETTINGS_ID);
    Some(before)
}

/// For Settings and for `--cmd state`.
pub struct View {
    /// unknown | newest | ready | looking | loading | installing | error
    pub state: &'static str,
    pub version: String,
    /// "LaneKit 0.9.0 is ready"
    pub title: String,
    pub percent: Option<u32>,
    pub error: Option<&'static str>,
}
pub fn view() -> View {
    let (stage, s) = (*STAGE.lock().unwrap(), saved());
    let state = match stage {
        Stage::Looking => "looking",
        Stage::Loading(_) => "loading",
        Stage::Installing => "installing",
        Stage::Failed(_) => "error",
        Stage::Idle if s.release.is_some() => "ready",
        Stage::Idle if s.newest => "newest",
        Stage::Idle => "unknown",
    };
    View {
        state,
        title: s.release.as_ref().map(|r| r.title()).unwrap_or_default(),
        version: s.release.map_or(VERSION.into(), |r| r.version),
        percent: if let Stage::Loading(n) = stage { Some(n) } else { None },
        error: if let Stage::Failed(f) = stage { Some(f.text()) } else { None },
    }
}

/// The release notes: of the new version if there is one.
pub fn page() -> String {
    saved().release.map_or(format!("{RELEASES}/latest"), |r| format!("{RELEASES}/tag/{}", r.tag))
}

/// This copy came from the setup, and its folder can be written without admin rights.
pub fn installed() -> bool {
    static YES: OnceLock<bool> = OnceLock::new();
    shared::is_demo() || *YES.get_or_init(|| {
        let Some(dir) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) else { return false };
        let probe = dir.join("update.tmp");
        let ok = dir.join("unins000.exe").exists() && std::fs::write(&probe, "").is_ok();
        let _ = std::fs::remove_file(probe);
        ok
    })
}
/// Can the update be installed from here? If not, the button opens the release page.
pub fn can_install() -> bool {
    installed() && saved().release.is_some_and(|r| sound(&r, test_url().is_some()))
}

// --------------------------------------------------------------------- jobs

pub fn start() {
    let _ = std::thread::Builder::new().name("update".into()).spawn(run);
}

fn run() {
    let begun = Instant::now();
    installed();
    let mut hello = keep(|s| {
        let new = newer(VERSION, &s.ran);
        s.ran = VERSION.into();
        new
    });
    let mut swept = false;
    loop {
        std::thread::sleep(Duration::from_secs(5));
        if !hello {
            tell();
        } else if can_say() {
            hello = false;
            say(format!("{} {VERSION}", tr("LaneKit sekarang", "LaneKit is now")), tr("Klik untuk melihat yang baru", "Click to see what is new"));
        }
        if begun.elapsed() < Duration::from_secs(40) {
            continue;
        }
        if !swept {
            swept = true;
            // the helper that started us has ended by now
            if let Some(before) = begin(Stage::Looking) {
                sweep();
                set(before);
            }
        }
        let (check, auto) = {
            let s = shared::get();
            (s.cfg.update_check, s.cfg.update_auto)
        };
        if (check || auto) && due(now(), saved().looked) && (p::online() || test_url().is_some()) {
            look(false);
        }
        if auto && can_install() {
            let s = saved();
            let version = s.release.map(|r| r.key()).unwrap_or_default();
            if by_itself(&version, &s.tried, now(), alone(p::untouched(), busy())) {
                keep(|s| s.tried = (version, now()));
                install(true);
            }
        }
    }
}

/// The button in Settings, and `--cmd update`.
pub fn press() {
    std::thread::spawn(|| match view().state {
        "ready" if can_install() => install(false),
        "ready" => { p::launch_with(&page(), ""); }
        "looking" | "loading" | "installing" => {}
        _ => look(true),
    });
}

/// Something is on screen, or running, that a restart would spoil.
fn busy() -> bool {
    let s = shared::get();
    s.ov.is_some() || s.panel || s.timer.is_some() || s.focus.is_some() || s.awake || s.paused || pulse::fullscreen(&s, p::monitor_of(s.foreground).0)
}
/// Would a message in the Notch be seen, and is it welcome?
fn can_say() -> bool {
    let s = shared::get();
    s.cfg.notch_enabled && !s.cfg.notif_quiet && s.ov.is_none() && !s.panel && s.hud.is_none() && !pulse::fullscreen(&s, p::primary_monitor().0)
}
fn say(title: String, body: &str) {
    *SAID.lock().unwrap() = Some(Instant::now());
    // A click starts this exe a second time, and that one asks us to open Settings.
    let target = std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let at = chrono::Local::now().format("%H:%M").to_string();
    wm::push_ui(wm::UiEvent::Note(crate::notify::Note { id: u32::MAX, app: "LaneKit".into(), target, title, body: body.into(), at, many: 1 }));
}
/// Settings was asked for right after a message of ours: it is about the update.
pub fn just_said() -> bool {
    SAID.lock().unwrap().take().is_some_and(|t| t.elapsed() < Duration::from_secs(60))
}
/// Announce a new version, once.
fn tell() {
    let Some(r) = saved().release.filter(|r| r.key() != saved().told) else { return };
    if shared::get().cfg.update_check && can_say() && keep(|s| std::mem::replace(&mut s.told, r.key()) != r.key()) {
        say(r.title(), tr("Klik untuk memperbarui", "Click to update"));
    }
}

fn look(by_hand: bool) {
    let Some(before) = begin(Stage::Looking) else { return };
    keep(|s| s.looked = now());
    let mut body = vec![];
    let answer = get(&test_url().unwrap_or(LOOK.into()), &mut |b| {
        body.extend_from_slice(b);
        if body.len() > 4 << 20 { Err(Fail::Odd) } else { Ok(()) }
    });
    match answer.and_then(|_| read_answer(&body, VERSION, origin())) {
        Ok(r) => {
            keep(|s| (s.newest, s.release) = (r.is_none(), r));
            set(Stage::Idle);
            tell();
        }
        Err(f) => set(if by_hand { Stage::Failed(f) } else { before }),
    }
}

fn install(alone_only: bool) {
    let Some(r) = saved().release.filter(|_| can_install()) else { return };
    if begin(Stage::Loading(0)).is_none() {
        return;
    }
    let end = match fetch(&r) {
        // somebody came back during the download; the file waits for the next quiet moment
        Ok(_) if alone_only && !alone(p::untouched(), busy()) => {
            keep(|s| s.tried = Default::default());
            return set(Stage::Idle);
        }
        Ok(setup) => {
            set(Stage::Installing);
            // normally the setup ends this process while it waits here
            hand_over(&setup, &r.sha).err().unwrap_or(Fail::Setup)
        }
        Err(f) => f,
    };
    shared::log('w', format!("LaneKit {}: {}", r.version, end.text()));
    set(Stage::Failed(end));
}

// ---------------------------------------------------------------- download

fn folder() -> Option<PathBuf> {
    Some(Path::new(&std::env::var_os("LOCALAPPDATA")?).join("LaneKit").join("update"))
}
fn sweep() {
    for f in folder().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(f.path());
    }
}

fn fetch(r: &Release) -> Result<PathBuf, Fail> {
    let dir = folder().ok_or(Fail::Disk)?;
    let (setup, part) = (dir.join(SETUP), dir.join(format!("{SETUP}.part")));
    if matches(&setup, r) {
        return Ok(setup);
    }
    sweep();
    std::fs::create_dir_all(&dir).map_err(|_| Fail::Disk)?;
    let mut f = std::fs::File::create(&part).map_err(|_| Fail::Disk)?;
    let (mut got, mut shown) = (0u64, 0);
    let done = get(&r.url, &mut |b| {
        got += b.len() as u64;
        if got > r.size {
            return Err(Fail::Mismatch);
        }
        f.write_all(b).map_err(|_| Fail::Disk)?;
        let n = (got * 100 / r.size) as u32;
        if n != shown {
            shown = n;
            set(Stage::Loading(n));
        }
        Ok(())
    });
    drop(f);
    let done = done.and_then(|_| if matches(&part, r) { std::fs::rename(&part, &setup).map_err(|_| Fail::Disk) } else { Err(Fail::Mismatch) });
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done.map(|_| setup)
}

fn matches(path: &Path, r: &Release) -> bool {
    std::fs::File::open(path).is_ok_and(|mut f| f.metadata().is_ok_and(|m| m.len() == r.size) && sha256(&mut f).is_some_and(|h| h == r.sha))
}

fn sha256(from: &mut impl Read) -> Option<String> {
    use windows_sys::Win32::Security::Cryptography::*;
    let (mut h, mut out, mut buf) = (std::ptr::null_mut(), [0u8; 32], vec![0u8; 1 << 16]);
    unsafe {
        if BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) != 0 {
            return None;
        }
        let mut ok = true;
        while ok {
            match from.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => ok = BCryptHashData(h, buf.as_ptr(), n as u32, 0) == 0,
                Err(_) => ok = false,
            }
        }
        ok = ok && BCryptFinishHash(h, out.as_mut_ptr(), 32, 0) == 0;
        BCryptDestroyHash(h);
        ok.then(|| out.iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// Another address to look at, for tests on this PC only.
fn test_url() -> Option<String> {
    std::env::var("LANEKIT_UPDATE_URL").ok().filter(|u| local(u))
}

/// GET over WinHTTP. Nothing but the address and the name "LaneKit" is sent.
fn get(url: &str, sink: &mut dyn FnMut(&[u8]) -> Result<(), Fail>) -> Result<(), Fail> {
    use windows_sys::Win32::Networking::WinHttp::*;
    struct Handle(*mut std::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let some = |h: *mut std::ffi::c_void| if h.is_null() { Err(Fail::Offline) } else { Ok(Handle(h)) };
    let null = std::ptr::null();
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://").ok_or(Fail::Odd)?),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| Fail::Odd)?),
        None => (host, if secure { 443 } else { 80 }),
    };
    unsafe {
        let session = some(WinHttpOpen(p::wide("LaneKit").as_ptr(), if secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY }, null, null, 0))?;
        WinHttpSetTimeouts(session.0, 15_000, 15_000, 15_000, 30_000);
        let server = some(WinHttpConnect(session.0, p::wide(host).as_ptr(), port, 0))?;
        let ask = some(WinHttpOpenRequest(server.0, p::wide("GET").as_ptr(), p::wide(&format!("/{path}")).as_ptr(), null, null, std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }))?;
        if WinHttpSendRequest(ask.0, null, 0, std::ptr::null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(ask.0, std::ptr::null_mut()) == 0 {
            return Err(Fail::Offline);
        }
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(ask.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null, &mut code as *mut _ as *mut _, &mut len, std::ptr::null_mut());
        match code {
            200 => {}
            403 | 429 => return Err(Fail::Busy),
            _ => return Err(Fail::Odd),
        }
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let mut n = 0u32;
            if WinHttpReadData(ask.0, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n) == 0 {
                return Err(Fail::Offline);
            }
            if n == 0 {
                return Ok(());
            }
            sink(&buf[..n as usize])?;
        }
    }
}

/// A small answer from the web. False when there is none, or when it is longer than `most`.
pub fn read_url(url: &str, most: usize, into: &mut Vec<u8>) -> bool {
    get(url, &mut |b| {
        into.extend_from_slice(b);
        if into.len() > most { Err(Fail::Odd) } else { Ok(()) }
    }).is_ok()
}

// ----------------------------------------------------------------- install

/// Start a copy of this exe that outlives us, and wait for it. Coming back at all
/// means that the setup did not get as far as closing LaneKit.
fn hand_over(setup: &Path, sha: &str) -> Result<(), Fail> {
    let exe = std::env::current_exe().map_err(|_| Fail::Disk)?;
    let dir = folder().ok_or(Fail::Disk)?;
    let copy = dir.join("lanekit-update.exe");
    std::fs::copy(&exe, &copy).map_err(|_| Fail::Disk)?;
    let mut c = Command::new(copy).arg("--install").arg(setup).arg(exe).arg(sha).current_dir(dir).creation_flags(NO_WINDOW).spawn().map_err(|_| Fail::Setup)?;
    let _ = c.wait();
    Ok(())
}

/// Body of `lanekit-update --install <setup> <installed exe> <sha256>`.
pub fn helper(args: &[String]) {
    let [setup, exe, sha] = args else { return };
    run_setup(setup, sha);
    // A LaneKit that is still there needs no second one. It may be about to leave, though.
    for _ in 0..40 {
        if !shell_runs() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if shell_runs() {
        return;
    }
    std::thread::sleep(Duration::from_millis(500)); // the old guardian leaves first
    let home = Path::new(exe).parent().unwrap_or(Path::new("."));
    for _ in 0..20 {
        if Command::new(exe).current_dir(home).spawn().is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn run_setup(setup: &str, sha: &str) -> Option<()> {
    // read only for everybody while it is open, so what was checked is what runs
    let mut f = std::fs::OpenOptions::new().read(true).share_mode(1).open(setup).ok()?;
    if sha256(&mut f)? != sha {
        return None;
    }
    let mut c = Command::new(setup);
    c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER"]);
    if !p::autostart() {
        c.arg("/MERGETASKS=!startup"); // switched off in Settings since the last setup
    }
    let mut c = c.spawn().ok()?;
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(300) && matches!(c.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(200));
    }
    Some(())
}

pub fn shell_runs() -> bool {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::OpenMutexW};
    unsafe {
        let h = OpenMutexW(0x0010_0000 /* SYNCHRONIZE */, 0, p::wide(crate::MUTEX).as_ptr());
        !h.is_null() && CloseHandle(h) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn versions_are_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("v0.8.2", "0.8.1"));
        assert!(newer("1.0", "0.99.99"));
        assert!(!newer("0.8.1", "0.8.1"));
        assert!(!newer("0.9", "0.9.0"));
        assert!(!newer("0.8.0", "0.8.1"));
        for odd in ["", "v", "0.9.0-beta", "0..9", "+1.0", "latest", "99999999999.0"] {
            assert!(!newer(odd, "0.8.1"), "{odd}");
        }
        assert!(!newer("0.8.1", "")); // the very first start has nothing to announce
    }

    fn answer(tag: &str, more: serde_json::Value) -> Vec<u8> {
        let mut v = serde_json::json!({"tag_name": tag, "draft": false, "prerelease": false, "assets": [
            {"name": "SHA256SUMS.txt", "browser_download_url": "x", "size": 1},
            {"name": SETUP, "browser_download_url": format!("{RELEASES}/download/{tag}/{SETUP}"), "size": 3, "digest": format!("sha256:{}", SHA.to_uppercase())}]});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v.to_string().into_bytes()
    }

    #[test]
    fn answers() {
        let none = serde_json::json!({});
        let r = read_answer(&answer("v0.9.0", none.clone()), "0.8.1", "").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.tag.as_str(), r.size, r.sha.as_str()), ("0.9.0", "v0.9.0", 3, SHA));
        assert!(sound(&r, false));
        assert_eq!(read_answer(&answer("v0.8.1", none.clone()), "0.8.1", ""), Ok(None));
        // rebuilt under the same number: only for a copy that came from another setup
        assert_eq!(read_answer(&answer("v0.8.1", none.clone()), "0.8.1", SHA), Ok(None));
        let other = "0".repeat(64);
        assert!(read_answer(&answer("v0.8.1", none.clone()), "0.8.1", &other).unwrap().is_some_and(|r| r.sha == SHA));
        assert_eq!(read_answer(&answer("v0.8.0", none), "0.8.1", &other), Ok(None));
        assert_eq!(read_answer(&answer("v0.8.1", serde_json::json!({"assets": []})), "0.8.1", &other), Ok(None));
        assert_eq!(read_answer(&answer("v0.9.0", serde_json::json!({"draft": true})), "0.8.1", ""), Ok(None));
        assert_eq!(read_answer(&answer("v0.9.0", serde_json::json!({"prerelease": true})), "0.8.1", ""), Ok(None));
        assert_eq!(read_answer(b"<html>", "0.8.1", ""), Err(Fail::Odd));
        assert_eq!(read_answer(b"{}", "0.8.1", ""), Err(Fail::Odd));
        // without a setup, a checksum or a sensible size there is only the page to offer
        let r = read_answer(&answer("v0.9.0", serde_json::json!({"assets": []})), "0.8.1", "").unwrap().unwrap();
        assert!(!sound(&r, false));
        let good = Release { url: format!("{RELEASES}/download/v0.9.0/{SETUP}"), size: 3, sha: SHA.into(), ..Default::default() };
        assert!(sound(&good, false));
        assert!(!sound(&Release { sha: String::new(), ..good.clone() }, false));
        assert!(!sound(&Release { size: MAX + 1, ..good }, false));
    }

    #[test]
    fn addresses() {
        assert!(allowed("https://github.com/drexjgobgt/lanekit/releases/download/v0.9.0/LaneKit-Setup.exe", false));
        for bad in ["https://github.com/drexjgobgt/lanekit/releases/download/../../../../other/x.exe", "https://github.com/other/lanekit/releases/download/v1/LaneKit-Setup.exe", "http://github.com/drexjgobgt/lanekit/releases/download/v1/LaneKit-Setup.exe", "https://github.com.evil.example/drexjgobgt/lanekit/releases/download/x", ""] {
            assert!(!allowed(bad, true), "{bad}");
        }
        let here = "http://127.0.0.1:8123/LaneKit-Setup.exe";
        assert!(allowed(here, true) && !allowed(here, false));
        assert!(!local("http://127.0.0.1:80@evil.example/x"));
        assert!(!local("http://127.0.0.1.evil.example/x"));
        assert!(!local("https://api.github.com/"));
    }

    #[test]
    fn when_to_look_and_to_install() {
        assert!(due(DAY * 3, 0));
        assert!(!due(DAY * 3, DAY * 2 + 1));
        assert!(due(DAY * 3, DAY * 2));
        assert!(due(10, 5000)); // the clock was set back
        assert!(alone(300, false) && !alone(299, false) && !alone(9000, true));
        let tried = ("0.9.0".to_string(), DAY);
        assert!(!by_itself("0.9.0", &tried, DAY + 60, true));
        assert!(by_itself("0.9.0", &tried, DAY * 2, true));
        assert!(by_itself("0.9.1", &tried, DAY + 60, true));
        assert!(!by_itself("0.9.1", &tried, DAY + 60, false));
    }

    #[test]
    fn checksum() {
        assert_eq!(sha256(&mut &b"abc"[..]).as_deref(), Some(SHA));
    }

    #[test]
    fn asks_without_saying_who() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            ["200 OK", "403 Forbidden", "404 Not Found"].map(|code| {
                let (mut s, _) = l.accept().unwrap();
                let (mut head, mut b) = (vec![], [0u8; 1024]);
                while !head.ends_with(b"\r\n\r\n") {
                    let n = s.read(&mut b).unwrap();
                    assert!(n > 0);
                    head.extend_from_slice(&b[..n]);
                }
                write!(s, "HTTP/1.1 {code}\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc").unwrap();
                String::from_utf8(head).unwrap()
            })
        });
        let mut body = vec![];
        let mut ask = || get(&format!("http://127.0.0.1:{at}/latest"), &mut |b| { body.extend_from_slice(b); Ok(()) });
        assert_eq!([ask(), ask(), ask()], [Ok(()), Err(Fail::Busy), Err(Fail::Odd)]);
        assert_eq!(body, b"abc");
        let head = server.join().unwrap()[0].clone();
        assert!(head.starts_with("GET /latest HTTP/1.1\r\n"));
        let mut names: Vec<&str> = head.lines().skip(1).filter_map(|l| l.split_once(':')).map(|l| l.0).collect();
        names.sort();
        assert_eq!(names, ["Connection", "Host", "User-Agent"], "{head}");
        assert!(head.contains("User-Agent: LaneKit\r\n"));
    }
}
