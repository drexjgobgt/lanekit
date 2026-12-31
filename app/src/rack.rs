//! The shelf: what was dragged to the top edge waits here until it is dragged out again.
//! A file stays where it is, the shelf only remembers it. What exists nowhere else (a picture
//! out of a browser, a file in the temp folder) is kept in %APPDATA%\LaneKit\shelf.

use crate::config::Config;
use crate::motion::{self, Feel, Spring};
use crate::ole::{self, Got, Out};
use crate::shared;
use crate::theme::{self, alpha, ic, mix, reg, semi, tr};
use crate::widgets::Touch as _;
use crate::{fx, platform as p, wm};
use egui::{pos2, vec2, Align2, Color32, ColorImage, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

// ------------------------------------------------------------ what waits

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum What {
    File(PathBuf),
    Text(String),
    Link { url: String, title: String },
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Thing {
    pub id: u64,
    pub what: What,
    /// it stays when it is dragged out
    #[serde(default)]
    pub pinned: bool,
}
impl Thing {
    pub fn title(&self) -> String {
        match &self.what {
            What::File(f) => f.file_name().unwrap_or(f.as_os_str()).to_string_lossy().into_owned(),
            What::Text(t) => ole::first_words(t),
            What::Link { url, title } => if title.is_empty() { host(url).to_string() } else { title.clone() },
        }
    }
}
/// The part of an address people know it by.
pub fn host(url: &str) -> &str {
    let s = url.split_once("://").map_or(url, |s| s.1);
    let s = s.split(['/', '?', '#']).next().unwrap_or(s);
    s.strip_prefix("www.").unwrap_or(s)
}
/// More than this and it is no longer a shelf.
const MOST: usize = 60;
/// Files of this size and smaller are copied when their own place is only temporary.
const SMALL: u64 = 256 << 20;

#[derive(Default)]
struct Rack {
    things: Vec<Thing>,
    /// what was taken away last, where it stood, and when
    back: Option<(Vec<(usize, Thing)>, Instant)>,
    landed: Option<Instant>,
    /// where the last ones were let go, on the screen
    from: Option<(i32, i32)>,
    /// what is being dragged out
    out: Vec<u64>,
    /// chosen with the keys
    sel: Option<usize>,
}
static RACK: Mutex<Option<Rack>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut Rack) -> R) -> R {
    f(RACK.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| Rack { things: if shared::is_demo() { vec![] } else { read(&list()) }, ..Default::default() }))
}
fn list() -> PathBuf {
    Config::dir().join("shelf.json")
}
fn store() -> PathBuf {
    Config::dir().join("shelf")
}
fn read(path: &Path) -> Vec<Thing> {
    let Ok(s) = std::fs::read_to_string(path) else { return vec![] };
    serde_json::from_str(&s).unwrap_or_else(|_| {
        let _ = std::fs::rename(path, path.with_extension("json.bad"));
        vec![]
    })
}
fn write(path: &Path, l: &[Thing]) {
    let tmp = path.with_extension("json.tmp");
    if serde_json::to_string_pretty(l).is_ok_and(|s| std::fs::write(&tmp, s).is_ok()) {
        let _ = std::fs::rename(tmp, path);
    }
}
fn save() {
    if shared::is_demo() {
        return;
    }
    std::thread::spawn(|| {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let l = with(|r| r.things.clone());
        let _ = std::fs::create_dir_all(Config::dir());
        write(&list(), &l);
    });
    crate::pulse::repaint(crate::NOTCH_ID);
}
pub fn count() -> usize {
    with(|r| r.things.len())
}
/// Throw away kept files nobody asks for any more. Only after a day: an app may still be
/// reading what was dropped into it.
pub fn tidy() {
    clean(&store(), &with(|r| r.things.clone()), SystemTime::now());
}
fn clean(dir: &Path, keep: &[Thing], now: SystemTime) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    for d in l.flatten() {
        let name = d.file_name().to_string_lossy().into_owned();
        let ours = name.len() > 9 && name.bytes().all(|b| b.is_ascii_digit()); // folders of ours have numbers for names
        let used = keep.iter().any(|t| matches!(&t.what, What::File(f) if f.starts_with(d.path())));
        let old = d.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|a| a > Duration::from_secs(86_400)));
        if ours && !used && old {
            let _ = std::fs::remove_dir_all(d.path());
        }
    }
}
/// A number that was never given before.
fn fresh() -> u64 {
    static LAST: Mutex<u64> = Mutex::new(0);
    let mut l = LAST.lock().unwrap();
    *l = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(1 << 40, |d| d.as_millis() as u64).max(*l + 1);
    *l
}
fn size(f: &Path) -> u64 {
    if !f.is_dir() {
        return f.metadata().map_or(0, |m| m.len());
    }
    std::fs::read_dir(f).map_or(0, |l| l.flatten().map(|d| size(&d.path())).sum())
}
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    std::fs::read_dir(from)?.flatten().try_for_each(|d| copy(&d.path(), &to.join(d.file_name())))
}
/// Will the place of this file be emptied as soon as the drag is over?
fn passing(f: &Path, temp: &Path, own: &Path) -> bool {
    let whole = |f: &Path| f.canonicalize().unwrap_or_else(|_| f.to_path_buf());
    let f = whole(f);
    f.starts_with(whole(temp)) && !f.starts_with(whole(own))
}
/// Turn what came in into things. Bytes and passing files go into `store`.
fn keep(g: Got, store: &Path, temp: &Path) -> Vec<Thing> {
    let thing = |id, what| Thing { id, what, pinned: false };
    let place = |name: &str| -> Option<(u64, PathBuf)> {
        let id = fresh();
        let dir = store.join(id.to_string());
        std::fs::create_dir_all(&dir).ok()?;
        Some((id, dir.join(ole::file_name(name))))
    };
    match g {
        Got::Text(t) => vec![thing(fresh(), What::Text(t))],
        Got::Link(url, title) => vec![thing(fresh(), What::Link { url, title })],
        Got::Made(l) => l.into_iter().filter_map(|(name, bytes)| {
            let (id, to) = place(&name)?;
            std::fs::write(&to, bytes).ok()?;
            Some(thing(id, What::File(to)))
        }).collect(),
        Got::Files(l) => l.into_iter().map(|f| {
            if passing(&f, temp, store) && size(&f) <= SMALL {
                if let Some((id, to)) = place(&f.file_name().unwrap_or_default().to_string_lossy()) {
                    if copy(&f, &to).is_ok() {
                        return thing(id, What::File(to));
                    }
                }
            }
            thing(fresh(), What::File(f))
        }).collect(),
    }
}
/// Something was let go over the shelf.
pub fn arrive(g: Got, at: (i32, i32)) {
    // here and now: a passing file is gone once the other app hears that we have it
    add(keep(g, &store(), &std::env::temp_dir()), Some(at));
}
fn add(new: Vec<Thing>, at: Option<(i32, i32)>) {
    let full = with(|r| {
        // what is there already comes to the front instead of twice
        let new: Vec<Thing> = new.into_iter().map(|n| r.things.iter().position(|t| t.what == n.what).map_or(n, |i| r.things.remove(i))).collect();
        let room = MOST - r.things.len().min(MOST);
        let full = new.len() > room;
        r.things.splice(0..0, new.into_iter().take(room));
        (r.landed, r.from, r.sel, r.back) = (Some(Instant::now()), at, None, None);
        full
    });
    if full {
        wm::push_ui(wm::UiEvent::Badge(tr("Rak penuh, 60 barang", "The shelf is full, 60 things").into()));
    }
    save();
}
/// Take these away. They can be brought back for a moment.
fn remove(ids: &[u64]) {
    with(|r| {
        let gone: Vec<(usize, Thing)> = r.things.iter().enumerate().filter(|t| ids.contains(&t.1.id)).map(|(i, t)| (i, t.clone())).collect();
        // from now on the day begins after which their files go
        for t in &gone {
            if let What::File(f) = &t.1.what {
                if let Some(d) = f.parent().filter(|d| d.starts_with(store())) {
                    touch(d);
                }
            }
        }
        r.things.retain(|t| !ids.contains(&t.id));
        r.sel = r.sel.filter(|_| !r.things.is_empty()).map(|s| s.min(r.things.len() - 1));
        r.back = (!gone.is_empty()).then(|| (gone, Instant::now()));
    });
    save();
}
/// Give a folder the time of now.
fn touch(d: &Path) {
    let f = d.join("t");
    let _ = std::fs::write(&f, "");
    let _ = std::fs::remove_file(f);
}
fn undo() {
    with(|r| {
        for (i, t) in r.back.take().map(|b| b.0).unwrap_or_default() {
            r.things.insert(i.min(r.things.len()), t);
        }
    });
    save();
}
fn pin(id: u64) {
    with(|r| r.things.iter_mut().filter(|t| t.id == id).for_each(|t| t.pinned = !t.pinned));
    save();
}
/// One thing travels as what it is. Several travel as files, so words and links become some.
fn parcel(l: &[Thing], store: &Path) -> Out {
    if let [t] = l {
        return match &t.what {
            What::File(f) => Out { files: vec![f.clone()], ..Default::default() },
            What::Text(s) => Out { text: Some(s.clone()), ..Default::default() },
            What::Link { url, title } => Out { link: Some((url.clone(), title.clone())), ..Default::default() },
        };
    }
    let made = |t: &Thing, end: &str, text: &str| -> Option<PathBuf> {
        let dir = store.join(t.id.to_string());
        std::fs::create_dir_all(&dir).ok()?;
        let f = dir.join(ole::file_name(&format!("{}.{end}", t.title().replace('.', " "))));
        std::fs::write(&f, text).ok()?;
        Some(f)
    };
    let mut files: Vec<PathBuf> = vec![];
    for t in l {
        files.extend(match &t.what {
            What::File(f) => Some(f.clone()),
            What::Text(s) => made(t, "txt", s),
            What::Link { url, .. } => made(t, "url", &ole::shortcut(url)),
        });
    }
    Out { files, ..Default::default() }
}

// ------------------------------------------------------------ open and closed

/// The shelf is open.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Open {
    /// something that was dragged here opened it; otherwise a click or a key
    pub drag: bool,
    /// it has the keyboard
    pub keys: bool,
    /// since when nobody has needed it
    pub idle: Option<Instant>,
}
/// What the moment looks like.
#[derive(Clone, Copy)]
pub struct Now {
    pub at: Instant,
    /// something is dragged, and whether it comes from here
    pub carry: bool,
    pub ours: bool,
    /// the pointer is near the top edge; it is on the shelf
    pub near: bool,
    pub inside: bool,
    /// something was let go here a moment ago
    pub landed: bool,
}
pub fn next(o: Option<Open>, n: Now) -> Option<Open> {
    let calls = n.carry && !n.ours && n.near;
    let Some(mut o) = o else { return calls.then_some(Open { drag: true, ..Default::default() }) };
    // one that was opened by hand stays until it is closed by hand, or something is carried away from it
    if n.inside || calls || !o.drag && !n.ours {
        return Some(Open { idle: None, ..o });
    }
    let wait = if n.ours { 220 } else if n.carry { 350 } else if n.landed { 1500 } else { 260 };
    let since = *o.idle.get_or_insert(n.at);
    (n.at.duration_since(since) < Duration::from_millis(wait)).then_some(Open { idle: Some(since), ..o })
}
pub fn landed() -> bool {
    with(|r| r.landed.is_some_and(|t| t.elapsed() < Duration::from_millis(1600)))
}
/// May something be let go at this place of the screen?
pub fn takes((x, y): (i32, i32)) -> bool {
    let s = shared::get();
    let r = s.notch.live;
    s.rack.is_some() && x >= r.l - 24 && x < r.r + 24 && y < r.b + 24
}
/// The key, and the sign in the Notch.
pub fn toggle(keys: bool) {
    let open = {
        let mut s = shared::get();
        if !s.cfg.rack || !s.cfg.notch_enabled {
            return;
        }
        s.rack = if s.rack.is_some() { None } else { Some(Open { keys, ..Default::default() }) };
        if s.rack.is_some() {
            s.panel = false;
        }
        crate::hotkeys::watch_panel(s.panel || s.rack.is_some());
        s.rack.is_some()
    };
    with(|r| r.sel = (keys && !r.things.is_empty()).then_some(0));
    if keys {
        if open { crate::pulse::take_keys() } else { crate::pulse::give_keys() }
    }
    crate::pulse::repaint(crate::NOTCH_ID);
}
fn close() {
    let had = shared::get().rack.take();
    if had.is_some_and(|o| o.keys) {
        std::thread::spawn(crate::pulse::give_keys);
    }
    crate::pulse::repaint(crate::NOTCH_ID);
}

// ------------------------------------------------------------ pictures

/// What Windows knows about a file: its picture and whether that shows the content, its size,
/// or that it is no longer there.
#[derive(Clone, Default)]
struct Look {
    pic: Option<(egui::TextureHandle, std::sync::Arc<ColorImage>, bool)>,
    missing: bool,
    note: String,
}
static LOOKS: Mutex<Option<HashMap<u64, Look>>> = Mutex::new(None);
/// Asked for, and not to be asked again until the shelf was closed.
static ASKED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn bytes(n: u64) -> String {
    let (v, u) = match n { 0..=1023 => return format!("{n} B"), 1024..=1048575 => (n as f64 / 1024.0, "KB"), 1048576..=1073741823 => (n as f64 / 1048576.0, "MB"), _ => (n as f64 / 1073741824.0, "GB") };
    let s = if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") };
    format!("{} {u}", if tr("a", "b") == "a" { s.replace('.', ",") } else { s })
}
fn note(t: &What) -> (bool, String) {
    match t {
        What::Text(s) => (false, format!("{} {}", s.chars().count(), tr("huruf", "characters"))),
        What::Link { url, .. } => (false, host(url).into()),
        What::File(f) => match f.metadata() {
            Err(_) => (true, tr("sudah tidak ada di tempatnya", "is no longer where it was").into()),
            Ok(m) if m.is_dir() => (false, format!("{} {}", std::fs::read_dir(f).map_or(0, |l| l.count()), tr("isi", "items"))),
            Ok(m) => (false, bytes(m.len())),
        },
    }
}
fn look(ctx: &egui::Context, t: &Thing) -> Look {
    let mut a = ASKED.lock().unwrap();
    if !a.contains(&t.id) {
        a.push(t.id);
        let (ctx, t) = (ctx.clone(), t.clone());
        // a file on a sleeping disk or a lost network may take its time
        std::thread::spawn(move || {
            let (missing, note) = note(&t.what);
            let pic = match &t.what {
                What::File(f) if !missing => crate::icons::thumb(f, 224),
                _ => None,
            };
            let pic = pic.map(|(i, photo)| { let i = std::sync::Arc::new(i); (ctx.load_texture("shelf", i.clone(), theme::SMOOTH), i, photo) });
            // closed in the meantime: then nobody wants it
            if ASKED.lock().unwrap().contains(&t.id) {
                LOOKS.lock().unwrap().get_or_insert_with(HashMap::new).insert(t.id, Look { pic, missing, note });
            }
            crate::pulse::repaint(crate::NOTCH_ID);
        });
    }
    drop(a);
    LOOKS.lock().unwrap().as_ref().and_then(|l| l.get(&t.id).cloned()).unwrap_or_default()
}
/// The shelf is closed: it asks Windows again next time.
pub fn forget() {
    let mut a = ASKED.lock().unwrap();
    if !a.is_empty() {
        a.clear();
        *LOOKS.lock().unwrap() = None;
        *PLACES.lock().unwrap() = None;
        SPOTS.lock().unwrap().clear();
    }
}
/// It opens: files may have changed or gone since it was looked at.
pub fn look_again() {
    ASKED.lock().unwrap().clear();
    crate::pulse::repaint(crate::NOTCH_ID);
}

/// How far a point is inside a rectangle with round corners, in pixels.
fn inside(x: f32, y: f32, r: Rect, round: f32) -> f32 {
    let q = (pos2(x, y) - r.center()).abs() - r.size() / 2.0 + Vec2::splat(round);
    round - vec2(q.x.max(0.0), q.y.max(0.0)).length() - q.x.max(q.y).min(0.0)
}
fn blend(i: &mut ColorImage, r: Rect, round: f32, col: impl Fn(f32, f32) -> Color32) {
    let [w, h] = i.size;
    for y in (r.top().max(0.0) as usize)..(r.bottom().ceil() as usize).min(h) {
        for x in (r.left().max(0.0) as usize)..(r.right().ceil() as usize).min(w) {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = (inside(fx, fy, r, round) + 0.5).clamp(0.0, 1.0);
            let c = col((fx - r.left()) / r.width(), (fy - r.top()) / r.height()).gamma_multiply(a);
            let o = &mut i.pixels[y * w + x];
            let k = 1.0 - c.a() as f32 / 255.0;
            let f = |n: u8, b: u8| (n as f32 + b as f32 * k).round().min(255.0) as u8;
            *o = Color32::from_rgba_premultiplied(f(c.r(), o.r()), f(c.g(), o.g()), f(c.b(), o.b()), f(c.a(), o.a()));
        }
    }
}
/// What hangs on the pointer while things are dragged out: up to three cards on a pile.
fn pile(l: &[Thing], k: f32) -> ColorImage {
    let n = l.len().min(3);
    let side = 84.0 * k;
    let step = 9.0 * k;
    let all = (side + step * (n - 1) as f32 + 4.0) as usize;
    let mut i = ColorImage::new([all, all], Color32::TRANSPARENT);
    let looks = LOOKS.lock().unwrap().clone().unwrap_or_default();
    for (j, t) in l.iter().take(n).enumerate().rev() {
        let r = Rect::from_min_size(pos2(2.0 + step * j as f32, 2.0 + step * (n - 1 - j) as f32), Vec2::splat(side));
        let pic = looks.get(&t.id).and_then(|l| l.pic.clone()).map(|q| (q.1, q.2));
        blend(&mut i, r.expand(1.0), 13.0 * k, |_, _| Color32::from_black_alpha(90));
        blend(&mut i, r, 12.0 * k, |_, _| theme::hex(0xF6F5FB));
        let paper = |i: &mut ColorImage, at: Rect, tint: u32| for (y, w) in [(0.0, 0.92), (0.24, 1.0), (0.48, 0.84), (0.72, 0.55)] {
            blend(i, Rect::from_min_size(at.min + vec2(0.0, at.height() * y), vec2(at.width() * w, at.height() * 0.11)), 2.0 * k, |_, _| theme::hex(tint));
        };
        match pic {
            Some((q, photo)) => {
                let [w, h] = q.size.map(|n| n as f32);
                let to = if photo { r } else { r.shrink(side * 0.16) };
                let m = if photo { w.min(h) } else { w.max(h) };
                blend(&mut i, to, if photo { 12.0 * k } else { 0.0 }, |u, v| {
                    let (x, y) = ((w - m) / 2.0 + u * m, (h - m) / 2.0 + v * m);
                    if x < 0.0 || y < 0.0 || x >= w || y >= h { return Color32::TRANSPARENT }
                    q.pixels[y as usize * w as usize + x as usize]
                });
            }
            None => paper(&mut i, r.shrink(side * 0.2), if matches!(t.what, What::Link { .. }) { 0x5E86E8 } else { 0x8E8AA6 }),
        }
    }
    i
}
/// Begin to drag these out. Called while the button is down.
fn carry(l: Vec<Thing>, k: f32) {
    if l.iter().any(|t| matches!(&t.what, What::File(f) if !f.exists())) {
        // it went away while the shelf was open
        return look_again();
    }
    let look = pile(&l, k);
    with(|r| r.out = l.iter().map(|t| t.id).collect());
    std::thread::spawn(move || {
        let took = ole::hand_out(&parcel(&l, &store()), Some(look), fx::NOTCH.load(Ordering::Relaxed));
        with(|r| r.out.clear());
        if took {
            let ids: Vec<u64> = l.iter().filter(|t| !t.pinned).map(|t| t.id).collect();
            remove(&ids);
        }
        crate::pulse::repaint(crate::NOTCH_ID);
    });
}

// ------------------------------------------------------------ on the screen

const TILE: Vec2 = vec2(104.0, 112.0);
const PIC: f32 = 82.0;
const GAP: f32 = 10.0;
const PAD: f32 = 16.0;
const HEAD: f32 = 50.0;
const ACROSS: usize = 6;

/// Where a tile is on its way to, by its number.
struct Place {
    x: Spring,
    y: Spring,
    a: Spring,
}
static PLACES: Mutex<Option<(HashMap<u64, Place>, f64)>> = Mutex::new(None);
/// What can be pressed and where, in pixels of the screen, for the tests.
static SPOTS: Mutex<Vec<(String, p::Rect)>> = Mutex::new(Vec::new());

fn grid(n: usize) -> (usize, usize) {
    (n.clamp(1, ACROSS), n.div_ceil(ACROSS).max(1))
}
/// How big the shelf is, with a free place for what is held over it.
pub fn room(carry: bool) -> Vec2 {
    let n = count();
    if n == 0 {
        return vec2(424.0, 128.0);
    }
    let (cols, rows) = grid(n + carry as usize);
    let rows = rows.min(2) as f32;
    let wide = cols as f32 * (TILE.x + GAP) - GAP + PAD * 2.0;
    vec2(wide.max(368.0), HEAD + rows * (TILE.y + GAP) - GAP + PAD)
}
/// Is something from outside on its way in?
pub fn coming() -> bool {
    crate::drops::carrying() && !ole::ours()
}

pub struct View<'a> {
    pub ctx: &'a egui::Context,
    pub pa: Painter,
    pub skin: &'a crate::glass::Skin,
    /// the whole shelf when it is open
    pub r: Rect,
    pub live: bool,
    pub carry: bool,
    /// points to pixels of the screen
    pub px: &'a dyn Fn(Rect) -> p::Rect,
}
impl View<'_> {
    fn ease(&self, id: impl std::hash::Hash, on: bool) -> f32 {
        motion::value(self.ctx, Id::new(("shelf-ease", id)), on as u8 as f32, Feel::Quick, false)
    }
    /// A small button with a sign; what it says appears beside it.
    fn sign(&self, ui: &egui::Ui, q: Rect, name: &str, glyph: &str, c: [Color32; 2], spots: &mut Vec<(String, p::Rect)>) -> bool {
        let res = ui.touch(q, Id::new(("shelf", name)), if self.live { Sense::click() } else { Sense::hover() });
        spots.push((name.into(), (self.px)(q)));
        let t = self.ease(name, res.hovered());
        self.pa.rect_filled(q, 8.0, alpha(self.skin.over, t));
        theme::icon(&self.pa, q.center(), glyph, 12.0, mix(c[0], c[1], t));
        res.clicked()
    }

    pub fn paint(&self, ui: &egui::Ui) {
        let (s, c, pa, r) = (self.skin, self.skin.c, &self.pa, self.r);
        let (things, back, out, sel, from) = with(|r| (r.things.clone(), r.back.as_ref().is_some_and(|b| b.1.elapsed() < Duration::from_secs(7)), r.out.clone(), r.sel, r.from));
        let mut spots = vec![];
        let over = ole::over();
        let hot = self.ease("over", over);
        if things.is_empty() {
            let q = r.shrink2(vec2(14.0, 14.0));
            pa.rect_filled(q, 14.0, mix(s.card, alpha(s.lav, 0.2), hot));
            dashes(pa, q, 14.0, Stroke::new(1.5_f32, if self.carry { s.lav } else { s.edge.gamma_multiply(2.0) }));
            let lift = vec2(0.0, 3.0 * hot);
            let (big, small) = if self.carry { (tr("Lepas untuk disimpan sebentar", "Let go to keep it here for now"), String::new()) } else { (tr("Rak masih kosong", "The shelf is empty"), tr("Seret file, teks, gambar, atau tautan ke sini", "Drag files, text, pictures or links here").to_string()) };
            let m = q.center();
            theme::icon(pa, m - vec2(0.0, 19.0) + lift, if self.carry { ic::DROP } else { ic::BOX }, 22.0, s.lav);
            theme::text(pa, m + vec2(0.0, 14.0), Align2::CENTER_CENTER, big, semi(14.0), c.text, q.width() - 20.0);
            if !small.is_empty() {
                theme::text(pa, m + vec2(0.0, 33.0), Align2::CENTER_CENTER, &small, reg(12.0), c.sub, q.width() - 20.0);
            }
            if back && !self.carry {
                self.undo(ui, pos2(r.right() - PAD - 12.0, r.top() + 34.0), &mut spots);
            }
            *SPOTS.lock().unwrap() = spots;
            if self.live {
                let mut todo = vec![];
                self.keys(&things, 1, None, &mut todo);
                todo.into_iter().for_each(|f| f());
            }
            return;
        }
        // ---- the tiles
        let free = self.carry as usize;
        let (cols, rows) = grid(things.len() + free);
        let body = Rect::from_min_max(pos2(r.left() + PAD, r.top() + HEAD), pos2(r.right() - PAD, r.bottom() - PAD));
        // what is left over by rounding is nothing to scroll
        let most = Some(rows as f32 * (TILE.y + GAP) - GAP - body.height()).filter(|m| *m > 1.0).unwrap_or(0.0);
        let id = Id::new("shelf-scroll");
        let mut at: f32 = self.ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if self.live && ui.rect_contains_pointer(body) {
            at -= self.ctx.input(|i| i.smooth_scroll_delta.y);
        }
        if let Some(i) = sel.filter(|_| most > 0.0) {
            let top = (i / cols) as f32 * (TILE.y + GAP);
            at = at.max(top + TILE.y - body.height()).min(top);
        }
        let at = at.clamp(0.0, most);
        self.ctx.data_mut(|d| d.insert_temp(id, at));
        // a row that does not fill the shelf stands in its middle
        let wide = cols as f32 * (TILE.x + GAP) - GAP;
        let left = body.center().x - wide / 2.0;
        let seat = |i: usize| pos2(left + (i % cols) as f32 * (TILE.x + GAP), body.top() + (i / cols) as f32 * (TILE.y + GAP) - at);
        if most > 0.0 {
            let h = body.height() * body.height() / (body.height() + most);
            pa.rect_filled(Rect::from_min_size(pos2(r.right() - 8.0, body.top() + (body.height() - h) * at / most), vec2(3.0, h)), 1.5, alpha(c.text, 0.25));
        }
        let clip = pa.with_clip_rect(body.expand2(vec2(PAD, 5.0)).intersect(pa.clip_rect()));
        if self.carry {
            let q = Rect::from_min_size(seat(0), TILE);
            clip.rect_filled(q, 14.0, mix(s.card, alpha(s.lav, 0.22), hot));
            dashes(&clip, q, 14.0, Stroke::new(1.5_f32, s.lav));
            theme::icon(&clip, q.center() - vec2(0.0, 10.0 - 3.0 * hot), ic::DROP, 20.0, s.lav);
            theme::text(&clip, q.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, tr("Lepas di sini", "Let go here"), semi(11.0), c.text, TILE.x - 10.0);
        }
        let mut g = PLACES.lock().unwrap();
        let now = self.ctx.input(|i| i.time);
        let (places, last) = g.get_or_insert_with(|| (HashMap::new(), now));
        let dt = motion::step(last, now);
        places.retain(|k, _| things.iter().any(|t| t.id == *k));
        let quiet = places.is_empty();
        let came = from.map(|(x, y)| { let q = (self.px)(Rect::from_min_size(Pos2::ZERO, Vec2::ZERO)); let k = self.ctx.pixels_per_point(); pos2((x - q.l) as f32 / k, (y - q.t) as f32 / k) });
        let mut say: Option<(String, String)> = None;
        let mut moving = false;
        let mut todo: Vec<Box<dyn FnOnce()>> = vec![];
        for (i, t) in things.iter().enumerate() {
            let goal = seat(i + free);
            let e = places.entry(t.id).or_insert_with(|| {
                // it comes from the hand that let it go
                let from = came.filter(|_| !quiet || landed()).map_or(goal, |q| q - TILE / 2.0);
                Place { x: Spring::at(from.x), y: Spring::at(from.y), a: Spring::at(if self.live && landed() { 0.0 } else { 1.0 }) }
            });
            for (s, g, eps) in [(&mut e.x, goal.x, 0.05), (&mut e.y, goal.y, 0.05), (&mut e.a, 1.0, 0.002)] {
                s.go(g, Feel::Normal, dt);
                if (s.x - g).abs() < eps && s.v.abs() < eps * 40.0 {
                    *s = Spring::at(g);
                }
                moving |= !s.still(g);
            }
            let q = Rect::from_min_size(pos2(e.x.x, e.y.x), TILE);
            if !q.intersects(body) {
                continue;
            }
            let l = look(self.ctx, t);
            let gone = l.missing;
            let res = ui.touch(q.intersect(body.expand(2.0)), Id::new(("shelf-tile", t.id)), if self.live { Sense::click_and_drag() } else { Sense::hover() });
            spots.push((format!("tile{i}"), (self.px)(q)));
            let on = (res.contains_pointer() || sel == Some(i)) && !self.carry && out.is_empty();
            let h = self.ease((t.id, "on"), on);
            let mut pa = clip.clone();
            pa.set_opacity(clip.opacity() * e.a.x.clamp(0.0, 1.0) * if out.contains(&t.id) { 0.35 } else { 1.0 });
            let q = q.translate(vec2(0.0, -2.0 * h));
            pa.rect(q, 14.0, mix(s.card, s.over, h), Stroke::new(1.0_f32, mix(s.edge, s.lav, h)), StrokeKind::Inside);
            let top = Rect::from_min_size(q.min, vec2(TILE.x, PIC));
            let dim = if gone { 0.35 } else { 1.0 };
            match (&t.what, &l.pic) {
                (What::File(_), Some((tex, i, true))) => {
                    let w = top.shrink(1.0);
                    let uv = theme::cover_uv(vec2(i.size[0] as f32, i.size[1] as f32), w);
                    pa.add(egui::epaint::RectShape::filled(w, CornerRadius { nw: 13, ne: 13, sw: 0, se: 0 }, Color32::WHITE.gamma_multiply(dim)).with_texture(tex.id(), uv));
                }
                (What::File(_), Some((tex, ..))) => theme::image(&pa, Rect::from_center_size(top.center() + vec2(0.0, 3.0), Vec2::splat(46.0)), tex.id(), 0.0, Color32::WHITE.gamma_multiply(dim), theme::UV),
                (What::File(_), None) => theme::icon(&pa, top.center() + vec2(0.0, 3.0), if gone { ic::WARN } else { ic::FILE }, 26.0, if gone { s.amber } else { c.sub }),
                (What::Text(w), _) => {
                    let mut job = egui::text::LayoutJob::simple(w.trim().chars().take(160).collect(), reg(11.0), c.text, TILE.x - 20.0);
                    job.wrap.max_rows = 4;
                    let g = pa.layout_job(job);
                    pa.with_clip_rect(top.intersect(pa.clip_rect())).galley(top.min + vec2(10.0, 11.0), g, c.text);
                }
                (What::Link { url, .. }, _) => {
                    theme::icon(&pa, top.center() - vec2(0.0, 7.0), ic::GLOBE, 25.0, s.cyan);
                    theme::text(&pa, top.center() + vec2(0.0, 23.0), Align2::CENTER_CENTER, host(url), reg(11.0), c.sub, TILE.x - 16.0);
                }
            }
            // ---- below it the name; under the pointer, what can be done with it
            let foot = Rect::from_min_max(pos2(q.left(), top.bottom()), q.max);
            let mut p1 = pa.clone();
            p1.set_opacity(pa.opacity() * (1.0 - h * 1.6).max(0.0));
            let name = match &t.what { _ if gone => tr("Hilang", "Missing").into(), What::Text(_) => tr("Teks", "Text").into(), _ => t.title() };
            let ink = if gone { s.amber } else { c.text };
            let mark = if t.pinned { 14.0 } else { 0.0 };
            let g = theme::text(&p1, foot.center() + vec2(mark / 2.0, -1.0), Align2::CENTER_CENTER, &name, semi(11.0), ink, TILE.x - 14.0 - mark);
            if t.pinned {
                theme::icon(&p1, foot.center() + vec2(-g.min(TILE.x - 14.0 - mark) / 2.0 - 1.0, -1.0), ic::PIN_ON, 10.0, s.lav);
            }
            if h > 0.02 && !gone {
                let halves = [(ic::PIN, "pin", s.lav), (ic::CLOSE, "x", theme::RED)];
                for (j, (glyph, name, tint)) in halves.into_iter().enumerate() {
                    let b = Rect::from_min_size(foot.min + vec2(4.0 + j as f32 * (TILE.x / 2.0 - 2.0), 1.0), vec2(TILE.x / 2.0 - 6.0, foot.height() - 5.0));
                    let v = View { ctx: self.ctx, pa: { let mut p = pa.clone(); p.set_opacity(pa.opacity() * h); p }, skin: s, r, live: self.live && on, carry: false, px: self.px };
                    let on = j == 0 && t.pinned;
                    if v.sign(ui, b, &format!("{name}{i}"), if on { ic::PIN_ON } else { glyph }, [if on { s.lav } else { c.sub }, if j == 0 { tint } else { mix(tint, c.text, 0.25) }], &mut spots) {
                        let id = t.id;
                        todo.push(if j == 0 { Box::new(move || pin(id)) } else { Box::new(move || remove(&[id])) });
                    }
                }
            } else if gone && res.clicked() {
                let id = t.id;
                todo.push(Box::new(move || remove(&[id])));
            }
            if on && self.live {
                self.ctx.set_cursor_icon(egui::CursorIcon::Grab);
                say = Some((t.title(), if gone { tr("sudah tidak ada, klik untuk membuang", "is gone, click to remove").into() } else { l.note.clone() }));
            }
            if gone {
                continue;
            }
            if res.drag_started_by(egui::PointerButton::Primary) {
                let (t, k) = (t.clone(), self.ctx.pixels_per_point());
                todo.push(Box::new(move || carry(vec![t], k)));
            } else if res.clicked() {
                let t = t.clone();
                todo.push(Box::new(move || use_it(&t)));
            }
        }
        drop(g);
        if moving {
            self.ctx.request_repaint();
        }
        // ---- the head: how many, or what lies under the pointer
        let y = r.top() + 27.0;
        let x = r.left() + PAD + 2.0;
        let many = things.len() > 1;
        let far = if many { 142.0 } else { 0.0 };
        let word = crate::notch::wide(pa, tr("Rak", "Shelf"), &semi(14.0));
        if let Some((a, b)) = &say {
            let room = r.width() - PAD * 2.0 - far - 8.0;
            let w = theme::text(pa, pos2(x, y), Align2::LEFT_CENTER, a, semi(14.0), c.text, room * 0.66);
            theme::text(pa, pos2(x + w.min(room * 0.66) + 9.0, y + 0.5), Align2::LEFT_CENTER, b, reg(12.0), c.sub, room - w.min(room * 0.66) - 9.0);
        } else {
            pa.text(pos2(x, y), Align2::LEFT_CENTER, tr("Rak", "Shelf"), semi(14.0), c.text);
            let n = if tr("a", "b") == "b" && !many { "1 thing".into() } else { format!("{} {}", things.len(), tr("barang", "things")) };
            pa.text(pos2(x + word + 9.0, y + 0.5), Align2::LEFT_CENTER, &n, reg(12.0), c.sub);
            let end = x + word + 9.0 + crate::notch::wide(pa, &n, &reg(12.0)) + 18.0;
            if back {
                self.undo(ui, pos2(end + 4.0, y), &mut spots);
            } else if self.sign(ui, Rect::from_center_size(pos2(end + 4.0, y), Vec2::splat(28.0)), "clear", ic::DELETE, [c.sub, c.text], &mut spots) {
                // what is pinned stays
                let ids: Vec<u64> = things.iter().filter(|t| !t.pinned).map(|t| t.id).collect();
                todo.push(Box::new(move || remove(&ids)));
            }
        }
        if many {
            let said = tr("Seret semua", "Drag all");
            let q = Rect::from_min_max(pos2(r.right() - PAD - crate::notch::wide(pa, said, &semi(12.0)) - 46.0, y - 16.0), pos2(r.right() - PAD, y + 16.0));
            let res = ui.touch(q, Id::new("shelf-all"), if self.live { Sense::click_and_drag() } else { Sense::hover() });
            spots.push(("all".into(), (self.px)(q)));
            let t = self.ease("all", res.hovered());
            pa.rect(q, 16.0, mix(alpha(s.lav, 0.16), alpha(s.lav, 0.32), t), Stroke::new(1.0_f32, alpha(s.lav, 0.35 + 0.4 * t)), StrokeKind::Inside);
            // six dots: something to hold on to
            for k in 0..6 {
                pa.circle_filled(pos2(q.left() + 17.0 + (k % 2) as f32 * 5.0, y - 5.0 + (k / 2) as f32 * 5.0), 1.3, s.lav);
            }
            theme::text(pa, pos2(q.left() + 31.0, y), Align2::LEFT_CENTER, said, semi(12.0), c.text, 200.0);
            if res.hovered() && self.live {
                self.ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
            let looks = LOOKS.lock().unwrap();
            let there: Vec<Thing> = things.iter().filter(|t| !looks.as_ref().and_then(|l| l.get(&t.id)).is_some_and(|l| l.missing)).cloned().collect();
            drop(looks);
            if res.drag_started_by(egui::PointerButton::Primary) && !there.is_empty() {
                let k = self.ctx.pixels_per_point();
                todo.push(Box::new(move || carry(there, k)));
            } else if res.clicked() {
                todo.push(Box::new(move || to_clipboard(there)));
            }
        }
        if self.live {
            self.keys(&things, cols, sel, &mut todo);
        }
        *SPOTS.lock().unwrap() = spots;
        todo.into_iter().for_each(|f| f());
        if back {
            self.ctx.request_repaint_after(Duration::from_secs(1));
        }
    }
    fn undo(&self, ui: &egui::Ui, at: Pos2, spots: &mut Vec<(String, p::Rect)>) {
        // to the left of `at` when there is no room to the right
        let w = crate::notch::wide(&self.pa, tr("Kembalikan", "Bring back"), &semi(12.0)) + 40.0;
        let x = at.x.min(self.r.right() - PAD - w) - 14.0;
        let q = Rect::from_min_size(pos2(x + 4.0, at.y - 14.0), vec2(w, 28.0));
        let res = ui.touch(q, Id::new("shelf-undo"), if self.live { Sense::click() } else { Sense::hover() });
        spots.push(("undo".into(), (self.px)(q)));
        let t = self.ease("undo", res.hovered());
        self.pa.rect_filled(q, 14.0, mix(self.skin.card, self.skin.over, t));
        theme::icon(&self.pa, pos2(q.left() + 15.0, at.y), ic::UNDO, 11.0, self.skin.lav);
        self.pa.text(pos2(q.left() + 28.0, at.y), Align2::LEFT_CENTER, tr("Kembalikan", "Bring back"), semi(12.0), self.skin.c.text);
        if res.clicked() {
            undo();
        }
    }
    fn keys(&self, things: &[Thing], cols: usize, sel: Option<usize>, todo: &mut Vec<Box<dyn FnOnce()>>) {
        use egui::Key::*;
        let hit = |k| self.ctx.input(|i| i.key_pressed(k));
        let n = things.len() as i32;
        let step = hit(ArrowRight) as i32 - hit(ArrowLeft) as i32 + (hit(ArrowDown) as i32 - hit(ArrowUp) as i32) * cols as i32;
        if step != 0 && n > 0 {
            let to = sel.map_or(0, |s| (s as i32 + step).clamp(0, n - 1));
            with(|r| r.sel = Some(to as usize));
            self.ctx.request_repaint();
        }
        if self.ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Z)) {
            todo.push(Box::new(undo));
        }
        let Some(t) = sel.and_then(|s| things.get(s)).cloned() else { return };
        if hit(Enter) {
            todo.push(Box::new(move || to_clipboard(vec![t])));
        } else if hit(Space) {
            todo.push(Box::new(move || use_it(&t)));
        } else if hit(Delete) {
            todo.push(Box::new(move || remove(&[t.id])));
        } else if hit(P) {
            todo.push(Box::new(move || pin(t.id)));
        }
    }
}
/// Esc closes the shelf, also an empty one.
pub fn escape(ctx: &egui::Context) {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close();
    }
}
/// A click: files and links open, words go to the clipboard.
fn use_it(t: &Thing) {
    match &t.what {
        What::File(f) => p::launch_soon(f.to_string_lossy()),
        What::Link { url, .. } => p::launch_soon(url.as_str()),
        What::Text(_) => return to_clipboard(vec![t.clone()]),
    }
    close();
}
fn to_clipboard(l: Vec<Thing>) {
    let n = l.len();
    std::thread::spawn(move || ole::copy(parcel(&l, &store())));
    wm::push_ui(wm::UiEvent::Badge(if n > 1 { format!("{n} {}", tr("barang disalin, tinggal tempel", "things copied, ready to paste")) } else { tr("Disalin, tinggal tempel", "Copied, ready to paste").into() }));
    close();
}
/// A line of dashes around a rectangle with round corners.
fn dashes(pa: &Painter, q: Rect, round: f32, s: Stroke) {
    let q = q.shrink(0.75);
    let mut l = vec![];
    for (c, from) in [(pos2(q.right() - round, q.top() + round), -90.0_f32), (pos2(q.right() - round, q.bottom() - round), 0.0), (pos2(q.left() + round, q.bottom() - round), 90.0), (pos2(q.left() + round, q.top() + round), 180.0)] {
        l.extend((0..=8).map(|i| { let a = (from + i as f32 * 11.25).to_radians(); c + vec2(a.cos(), a.sin()) * round }));
    }
    l.push(l[0]);
    pa.extend(egui::Shape::dashed_line(&l, s, 6.0, 5.0));
}

// ------------------------------------------------------------ for checks

pub fn state() -> serde_json::Value {
    let spots: HashMap<String, [i32; 4]> = SPOTS.lock().unwrap().iter().map(|(n, r)| (n.clone(), [r.l, r.t, r.r, r.b])).collect();
    let looks = LOOKS.lock().unwrap().clone().unwrap_or_default();
    with(|r| serde_json::json!({
        "spots": spots, "over": ole::over(), "ours": ole::ours(), "sel": r.sel,
        "things": r.things.iter().map(|t| serde_json::json!({"id": t.id, "title": t.title(), "what": t.what, "pinned": t.pinned, "missing": looks.get(&t.id).is_some_and(|l| l.missing), "photo": looks.get(&t.id).is_some_and(|l| l.pic.as_ref().is_some_and(|q| q.2))})).collect::<Vec<_>>(),
    }))
}
/// Made-up things for the pictures of checks.
pub fn demo(view: &str) {
    let dir = std::env::temp_dir().join("LaneKit demo");
    let _ = std::fs::create_dir_all(dir.join(tr("Desain", "Design")));
    let f = |n: &str, b: &[u8]| { let f = dir.join(n); let _ = std::fs::write(&f, b); What::File(f) };
    let t = |s: &str| What::Text(s.into());
    let mut l = vec![
        f(tr("Laporan akhir.txt", "Final report.txt"), b"x"),
        std::env::var("LANEKIT_COVER").ok().map(|c| What::File(c.into())).unwrap_or_else(|| f("sunset.bmp", b"")),
        t(tr("Rapat jam 3, bawa hasil cetak dan flashdisk ke ruang 2", "Meeting at 3, bring the prints and the USB stick to room 2")),
        What::Link { url: "https://github.com/drexjgobgt/lanekit".into(), title: "LaneKit".into() },
        What::File(dir.join(tr("Desain", "Design"))),
    ];
    match view {
        "shelfdrop" | "shelfempty" => l.clear(),
        "shelfmany" => l.extend((1..12).map(|i| if i % 3 == 0 { What::File(dir.join(format!("gone {i}.pdf"))) } else { f(&format!("berkas {i}.docx"), b"x") })),
        _ => {}
    }
    with(|r| {
        r.things = l.into_iter().enumerate().map(|(i, what)| Thing { id: i as u64 + 1, what, pinned: i == 3 }).collect();
        r.sel = (view == "shelfon").then_some(1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lanekit-rack-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn it_opens_for_what_is_carried_and_closes_when_nobody_needs_it() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let n = |ms, carry, near, inside| Now { at: at(ms), carry, ours: false, near, inside, landed: false };
        // the pointer alone opens nothing, neither does something that is carried elsewhere
        assert_eq!(next(None, n(0, false, true, false)), None);
        assert_eq!(next(None, n(0, true, false, false)), None);
        let o = next(None, n(0, true, true, false));
        assert!(o.unwrap().drag);
        // it left for a moment and came back
        let o = next(o, n(100, true, false, false));
        let o = next(o, n(400, true, true, true));
        assert_eq!(o.unwrap().idle, None);
        let o = next(o, n(500, true, false, false));
        assert!(next(o, n(840, true, false, false)).is_some() && next(o, n(860, true, false, false)).is_none());
        // let go here: it can be seen for a while, and stays under the pointer
        let l = Now { landed: true, ..n(1000, false, false, false) };
        let o2 = next(o.map(|o| Open { idle: None, ..o }), l);
        assert!(next(o2, Now { at: at(2400), ..l }).is_some() && next(o2, Now { at: at(2600), ..l }).is_none());
        assert!(next(o2, n(9000, false, false, true)).is_some());
        // opened by hand it stays, until something is carried out of it
        let hand = Some(Open::default());
        assert_eq!(next(hand, n(60_000, false, false, false)), hand);
        let out = Now { ours: true, ..n(0, true, true, false) };
        let o = next(hand, out);
        assert!(o.is_some() && next(o, Now { at: at(300), ..out }).is_none());
        assert_eq!(next(None, out), None, "what comes from the shelf does not call it");
    }

    #[test]
    fn a_passing_file_is_kept_and_an_ordinary_one_is_left_alone() {
        let d = dir("keep");
        let (temp, own, home) = (d.join("temp"), d.join("shelf"), d.join("home"));
        for x in [&temp, &own, &home] { std::fs::create_dir_all(x).unwrap() }
        std::fs::create_dir_all(temp.join("folder/deep")).unwrap();
        std::fs::write(temp.join("folder/deep/a.txt"), "deep").unwrap();
        std::fs::write(temp.join("zip.txt"), "from a zip").unwrap();
        std::fs::write(home.join("mine.txt"), "mine").unwrap();
        let l = keep(Got::Files(vec![temp.join("zip.txt"), home.join("mine.txt"), temp.join("folder")]), &own, &temp);
        let f: Vec<PathBuf> = l.iter().map(|t| match &t.what { What::File(f) => f.clone(), _ => panic!() }).collect();
        assert!(f[0].starts_with(&own) && f[0].ends_with("zip.txt") && f[1] == home.join("mine.txt"));
        std::fs::remove_dir_all(&temp).unwrap();
        assert_eq!(std::fs::read_to_string(&f[0]).unwrap(), "from a zip");
        assert_eq!(std::fs::read_to_string(f[2].join("deep/a.txt")).unwrap(), "deep");
        assert!(l[0].id != l[1].id && l[1].id != l[2].id);
        // bytes with a name that wants out of the folder
        let m = keep(Got::Made(vec![(r"..\..\x.png".into(), vec![1, 2])]), &own, &temp);
        assert!(matches!(&m[0].what, What::File(f) if f.starts_with(&own) && f.ends_with("x.png") && !f.to_string_lossy().contains("..")));
        // after a day only what nobody keeps goes, and never what is not ours
        std::fs::create_dir_all(own.join("photos")).unwrap();
        let later = SystemTime::now() + Duration::from_secs(90_000);
        clean(&own, &l, SystemTime::now());
        assert!(own.join(m[0].id.to_string()).exists());
        clean(&own, &l, later);
        assert!(!own.join(m[0].id.to_string()).exists() && f[0].exists() && own.join("photos").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_list_comes_back_and_a_broken_one_is_kept() {
        let d = dir("list");
        let f = d.join("shelf.json");
        let l = vec![Thing { id: 7, what: What::File(r"D:\日本\a.txt".into()), pinned: true }, Thing { id: 8, what: What::Link { url: "https://a.example".into(), title: String::new() }, pinned: false }, Thing { id: 9, what: What::Text("baris\nlagi".into()), pinned: false }];
        write(&f, &l);
        assert_eq!(read(&f), l);
        std::fs::write(&f, "{half").unwrap();
        assert!(read(&f).is_empty() && d.join("shelf.json.bad").exists());
        // several at once: words and links travel as files beside the others
        let o = parcel(&l, &d.join("shelf"));
        assert_eq!(o.files.len(), 3);
        assert_eq!(std::fs::read_to_string(&o.files[1]).unwrap(), "[InternetShortcut]\r\nURL=https://a.example\r\n");
        assert!(o.files[1].ends_with("a example.url") && o.files[2].ends_with("baris.txt"));
        assert_eq!(parcel(&l[2..], &d).text.unwrap(), "baris\nlagi");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_pile_has_a_picture_for_every_kind() {
        let t = |id, what| Thing { id, what, pinned: false };
        let i = pile(&[t(1, What::Text("a".into())), t(2, What::Link { url: "https://a.example".into(), title: String::new() })], 1.25);
        assert_eq!(i.size[0], i.size[1]);
        assert!(i.pixels.iter().filter(|c| c.a() == 255).count() > 8000 && i.pixels[0].a() == 0);
        assert_eq!((host("https://www.github.com/x?y"), host("http://a.example")), ("github.com", "a.example"));
    }
}
