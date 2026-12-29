//! Full-screen motion: the desktop slide, the genie, and wallpaper changes.
//! The worker thread prepares pictures and waits; the overlay window paints.
//! Every effect is a spring on its way to a goal, and the goal may change.

use crate::config::Config;
use crate::motion::{self, Feel, Spring};
use crate::platform::{self as p, Rect};
use crate::theme::UV;
use egui::{pos2, Color32, ColorImage, Mesh, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub static OVERLAY: AtomicIsize = AtomicIsize::new(0);
pub static DOCK: AtomicIsize = AtomicIsize::new(0);
pub static NOTCH: AtomicIsize = AtomicIsize::new(0);
static PLACED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, PartialEq)]
enum Kind {
    /// desktops side by side; the way is counted in screens
    Slide,
    /// 0 = the window, 1 = in the Dock
    Genie { from: Rect, to: Rect, fluid: bool },
    /// a closed window shrinks away
    Pop(Rect),
    /// 0 grow, 1 fade, 2 slices
    Wall(u8),
    /// a window on its way to another place and size: left, top, right, bottom in screen
    /// pixels. `scale`: an app that ignores display scaling has a smaller picture.
    Move { side: [Spring; 4], goal: [f32; 4], scale: f32 },
}
/// One picture; for the slide also where its desktop stands.
struct Page {
    at: f32,
    desk: usize,
    img: Option<Arc<ColorImage>>,
    tex: Option<TextureHandle>,
    /// the plainest column and row, as shares of the picture (only for `Kind::Move`)
    plain: [f32; 2],
}
struct Fx {
    kind: Kind,
    pages: Vec<Page>,
    way: Spring,
    from: f32,
    goal: f32,
    feel: Feel,
    start: Option<Instant>,
    last: f64,
    frames: u32,
    /// ready off screen, only needed if a click on a title bar button follows
    waiting: bool,
    /// the real window is there: the picture dissolves
    fade: Option<Instant>,
}
impl Fx {
    fn there(&self) -> bool {
        self.start.is_some()
            && match &self.kind {
                Kind::Move { side, goal, .. } => side.iter().zip(goal).all(|(s, g)| s.still(*g)),
                _ => self.way.still(self.goal),
            }
    }
}
impl Fx {
    /// a window's new picture is still coming up
    fn kind_moves(&self) -> bool {
        matches!(self.kind, Kind::Move { .. }) && self.pages.get(1).is_some_and(|p| p.at < 1.0)
    }
}
static FX: Mutex<Option<Fx>> = Mutex::new(None);
/// Frame times of the last animation in ms, for the performance log.
pub static TIMES: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// Where each window sits in the Dock (screen pixels).
pub static SLOTS: Mutex<Option<HashMap<isize, Rect>>> = Mutex::new(None);

struct Shot {
    img: Kept,
    frame: Rect,
}
/// 1 to 2.5 MB for every window. After a rest the points only lie in a file.
enum Kept {
    Here(Arc<ColorImage>),
    File(crate::park::Points),
}
static SHOTS: Mutex<Option<HashMap<isize, Shot>>> = Mutex::new(None);

/// Last picture of a window (it may be hidden or minimised now).
pub fn shot(w: isize) -> Option<(Arc<ColorImage>, Rect)> {
    let mut g = SHOTS.lock().unwrap();
    let s = g.as_mut()?.get_mut(&w)?;
    if let Kept::File(f) = &s.img {
        s.img = Kept::Here(Arc::new(f.read()?));
    }
    match &s.img { Kept::Here(i) => Some((i.clone(), s.frame)), _ => None }
}
/// Where it was when that picture was taken.
pub fn shot_frame(w: isize) -> Option<Rect> {
    SHOTS.lock().unwrap().as_ref()?.get(&w).map(|s| s.frame)
}
/// Nothing has moved for a while: the pictures go to their files, those of closed windows go.
pub fn rest() {
    let list: Vec<(isize, Arc<ColorImage>)> = {
        let mut g = SHOTS.lock().unwrap();
        let Some(m) = g.as_mut() else { return };
        m.retain(|h, _| p::is_window(*h));
        m.iter().filter_map(|(w, s)| match &s.img { Kept::Here(i) => Some((*w, i.clone())), _ => None }).collect()
    };
    for (w, i) in list {
        let Some(f) = crate::park::Points::of(&i) else { return };
        // unless a newer one has come
        if let Some(s) = SHOTS.lock().unwrap().as_mut().and_then(|m| m.get_mut(&w)).filter(|s| matches!(&s.img, Kept::Here(a) if Arc::ptr_eq(a, &i))) {
            s.img = Kept::File(f);
        }
    }
}
fn keep(w: isize, img: ColorImage, frame: Rect) -> Arc<ColorImage> {
    let a = Arc::new(img);
    let big = a.clone();
    // nobody waits for the small one, and making it takes longer than one refresh
    std::thread::spawn(move || {
        let small = shrink(&big, 1000);
        let mut g = SHOTS.lock().unwrap();
        let m = g.get_or_insert_with(HashMap::new);
        m.retain(|h, _| p::is_window(*h));
        m.insert(w, Shot { img: Kept::Here(small), frame });
    });
    a
}
/// Full-size pictures of minimised windows, so that they come back sharp. A raw one
/// takes 8 MB; it becomes a JPEG of well under 1 MB as soon as the motion is over.
enum Pic {
    Raw(Arc<ColorImage>),
    Jpg(Vec<u8>),
}
struct Sharp {
    pic: Pic,
    frame: Rect,
    at: Instant,
}
static SHARP: Mutex<Option<HashMap<isize, Sharp>>> = Mutex::new(None);
fn keep_sharp(w: isize, img: &Arc<ColorImage>, frame: Rect) {
    SHARP.lock().unwrap().get_or_insert_with(HashMap::new).insert(w, Sharp { pic: Pic::Raw(img.clone()), frame, at: Instant::now() });
    let img = img.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(900));
        let j = jpg(&img);
        if let Some(s) = SHARP.lock().unwrap().as_mut().and_then(|m| m.get_mut(&w)) {
            if matches!(&s.pic, Pic::Raw(a) if Arc::ptr_eq(a, &img)) {
                s.pic = Pic::Jpg(j);
            }
        }
    });
}
fn jpg(i: &ColorImage) -> Vec<u8> {
    let raw: Vec<u8> = i.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let mut out = vec![];
    let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93).encode(&raw, i.size[0] as u32, i.size[1] as u32, image::ExtendedColorType::Rgb8);
    out
}
fn sharp(w: isize) -> Option<(Arc<ColorImage>, Rect)> {
    let g = SHARP.lock().unwrap();
    let s = g.as_ref()?.get(&w)?;
    let j = match &s.pic {
        Pic::Raw(a) => return Some((a.clone(), s.frame)),
        Pic::Jpg(j) => j.clone(),
    };
    let frame = s.frame;
    drop(g);
    Some((Arc::new(crate::capture::unpng(&j)?), frame))
}
/// Drop the pictures of windows that are open again or gone.
pub fn tidy() {
    if let Some(m) = SHARP.lock().unwrap().as_mut() {
        m.retain(|w, s| s.at.elapsed() < Duration::from_millis(1500) || p::is_window(*w) && p::is_minimized(*w));
    }
}

/// A made-up window picture.
pub fn demo_shot(w: isize, img: ColorImage, frame: Rect) {
    SHOTS.lock().unwrap().get_or_insert_with(HashMap::new).insert(w, Shot { img: Kept::Here(Arc::new(img)), frame });
}
pub fn shrink(a: &Arc<ColorImage>, max: usize) -> Arc<ColorImage> {
    let k = a.size[0].div_ceil(max);
    if k <= 1 {
        return a.clone();
    }
    let (w, h) = (a.size[0] / k, a.size[1] / k);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for j in 0..k {
                for c in &a.pixels[(y * k + j) * a.size[0] + x * k..][..k] {
                    r += c.r() as u32;
                    g += c.g() as u32;
                    b += c.b() as u32;
                }
            }
            let n = (k * k) as u32;
            px.push(Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8));
        }
    }
    Arc::new(ColorImage { size: [w, h], pixels: px })
}
/// Photograph every visible window in `list`, four at a time.
pub fn shoot(list: &[isize]) {
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || {
                for &w in list.iter().skip(part).step_by(4) {
                    // an app that hangs would hold up everything; its last picture will do
                    if p::is_visible(w) && p::answers(w) {
                        if let Some(i) = p::snapshot(w) {
                            keep(w, i, p::frame_rect(w));
                        }
                    }
                }
            });
        }
    });
}

/// Move the overlay window onto the screen, or park it far away. It is never
/// closed, because creating a window costs far more than moving one.
pub fn place(on: bool) {
    let h = OVERLAY.load(Ordering::Relaxed);
    if h == 0 {
        return;
    }
    PLACED.store(on, Ordering::SeqCst);
    SMALL.store(false, Ordering::SeqCst);
    if on {
        crate::overlay::HURRY.store(false, Ordering::SeqCst);
    }
    let m = p::primary_monitor().0;
    // one pixel taller: a window that covers the screen exactly loses its transparency on some drivers
    let r = if on { Rect { b: m.b + 1, ..m } } else { Rect { l: -30000, t: -30000, r: -30000 + m.w(), b: -30000 + m.h() + 1 } };
    p::move_top(h, r);
}
/// Far away it need not be as large as the screen: that is 24 MB of graphics memory.
static SMALL: AtomicBool = AtomicBool::new(false);
pub fn shrink_parked() {
    let h = OVERLAY.load(Ordering::Relaxed);
    if h != 0 && !placed() && FX.lock().unwrap().is_none() && !SMALL.swap(true, Ordering::SeqCst) {
        p::move_top(h, Rect { l: -30000, t: -30000, r: -29936, b: -29936 });
    }
}
/// Before its first picture it gets its size back.
pub fn unfold() {
    if SMALL.swap(false, Ordering::SeqCst) {
        place(false);
    }
}
/// True while the overlay only shows something: an effect, or a panel on its way
/// out. A press on it is then meant for what lies under it (see `platform::see_past`).
pub static ONLY_SHOWS: AtomicBool = AtomicBool::new(true);
/// Called by the overlay window itself when such a press comes.
pub fn step_aside() {
    place(false);
}
pub fn placed() -> bool {
    PLACED.load(Ordering::SeqCst)
}
pub fn active() -> bool {
    FX.lock().unwrap().is_some()
}
/// An effect is on screen or about to be. A picture that only waits for a click
/// on a window's X does not count: it steps aside for an overlay.
pub fn playing() -> bool {
    FX.lock().unwrap().as_ref().is_some_and(|f| !f.waiting && !matches!(f.kind, Kind::Pop(_)) || f.start.is_some() || placed())
}
/// No effect, or only a picture that waits for a click: it may be replaced.
fn unused() -> bool {
    FX.lock().unwrap().as_ref().is_none_or(|f| f.waiting && f.start.is_none())
}

fn exclude(on: bool, c: &Config) {
    for h in [&OVERLAY, &DOCK, &NOTCH] {
        let h = h.load(Ordering::Relaxed);
        if h != 0 {
            p::capture_exclude(h, on || !c.show_in_capture);
        }
    }
}

fn page(at: f32, desk: usize, img: Arc<ColorImage>) -> Page {
    Page { at, desk, img: Some(img), tex: None, plain: [0.0; 2] }
}
/// The column and the row with the least in them, past the middle of a picture. A frame
/// that is larger than its picture repeats these, so no icon turns into a stripe.
fn plain(i: &ColorImage) -> [f32; 2] {
    let [w, h] = i.size;
    let busy = |a: Color32, b: Color32| a.r().abs_diff(b.r()) as u32 + a.g().abs_diff(b.g()) as u32 + a.b().abs_diff(b.b()) as u32;
    let best = |n: usize, m: usize, px: &dyn Fn(usize, usize) -> Color32| {
        let cost = |k: usize| (0..m.saturating_sub(3)).step_by(3).map(|j| busy(px(k, j), px(k, j + 3))).sum::<u32>();
        (n * 45 / 100..n * 85 / 100).rev().step_by(2).min_by_key(|&k| cost(k)).map_or(0.5, |k| (k as f32 + 0.5) / n as f32)
    };
    [best(w, h, &|x, y| i.pixels[y * w + x]), best(h, w, &|y, x| i.pixels[y * w + x])]
}
fn window_page(img: ColorImage) -> Page {
    Page { plain: plain(&img), ..page(0.0, 0, Arc::new(img)) }
}
fn begin(kind: Kind, img: Arc<ColorImage>, desk: usize, at: f32, feel: Feel) {
    unfold();
    let pages = vec![page(if kind == Kind::Slide { at } else { 0.0 }, desk, img)];
    // nothing of ours is on screen: its first pictures need not wait for the refresh
    crate::overlay::HURRY.store(!placed(), Ordering::SeqCst);
    *FX.lock().unwrap() = Some(Fx { kind, pages, way: Spring::at(at), from: at, goal: at, feel, start: None, last: 0.0, frames: 0, waiting: false, fade: None });
    crate::pulse::repaint(crate::OVERLAY_ID);
}
fn wait(ms: u64, f: impl Fn(&Fx) -> bool) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        if FX.lock().unwrap().as_ref().is_none_or(&f) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// First picture is on the parked window; bring it on screen.
fn show(raise: bool) {
    bring(raise);
    p::dwm_flush();
}
fn bring(raise: bool) {
    wait(400, |f| f.frames >= 2);
    place(true);
    if raise {
        for h in [&DOCK, &NOTCH] {
            let h = h.load(Ordering::Relaxed);
            if h != 0 {
                p::raise(h);
            }
        }
    }
}
/// Set out for `goal`, from wherever the effect is and at the speed it has.
fn head_for(goal: f32, add: Option<Page>) {
    if let Some(f) = FX.lock().unwrap().as_mut() {
        if add.is_some() {
            f.frames = 0; // the first picture has been painted, a new one has not
        }
        f.pages.extend(add);
    }
    crate::pulse::repaint(crate::OVERLAY_ID);
    wait(300, |f| f.pages.iter().all(|p| p.img.is_none()) && f.frames >= if f.start.is_some() { 1 } else { 2 }); // textures uploaded
    if let Some(f) = FX.lock().unwrap().as_mut() {
        f.from = f.way.x;
        f.goal = goal;
        if f.start.is_none() {
            TIMES.lock().unwrap().clear();
            f.start = Some(Instant::now());
        }
    }
    crate::pulse::repaint(crate::OVERLAY_ID);
}
/// Until the effect has arrived. `turn` is asked all the time whether something
/// new came in; then this returns at once.
fn arrive<T>(mut turn: impl FnMut() -> Option<T>) -> Option<T> {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(2500) {
        if FX.lock().unwrap().as_ref().is_none_or(Fx::there) {
            std::thread::sleep(Duration::from_millis(18)); // the last picture is seen
            return None;
        }
        if let Some(x) = turn() {
            return Some(x);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}
fn play(goal: f32, b: Option<Arc<ColorImage>>) {
    head_for(goal, b.map(|b| page(0.0, 0, b)));
    arrive(|| None::<()>);
}
fn end() {
    if crate::shared::overlay_open() {
        *FX.lock().unwrap() = None;
    } else {
        place(false);
        *FX.lock().unwrap() = None;
    }
    crate::pulse::repaint(crate::OVERLAY_ID);
    crate::pulse::wake(); // an overlay may be waiting for its turn
}

/// Slide from desktop `cur` to `to`. `swap` shows a desktop; `next` tells, while
/// the slide runs, where to go instead: the strip then just moves on, or back.
pub fn slide(cur: usize, to: usize, c: &Config, mut swap: impl FnMut(usize), mut next: impl FnMut() -> Option<usize>) {
    let m = p::primary_monitor().0;
    exclude(true, c);
    p::dwm_flush();
    begin(Kind::Slide, Arc::new(p::capture_screen(m)), cur, 0.0, Feel::Big);
    show(true);
    let (mut from, mut at, mut to) = (cur, 0.0, to);
    loop {
        at += if to > from { 1.0 } else { -1.0 };
        swap(to);
        // its picture may still be there from a moment ago
        let known = FX.lock().unwrap().as_ref().is_some_and(|f| f.pages.iter().any(|p| p.at == at && p.desk == to));
        let new = (!known).then(|| {
            p::dwm_flush();
            p::dwm_flush();
            if let Some(f) = FX.lock().unwrap().as_mut() {
                f.pages.retain(|p| p.at != at);
            }
            page(at, to, Arc::new(p::capture_screen(m)))
        });
        head_for(at, new);
        from = to;
        match arrive(&mut next) {
            Some(n) => to = n,
            None => break,
        }
    }
    end();
    exclude(false, c);
}

/// Where the genie goes: the window's icon in the Dock. While the Dock is away there is
/// no icon to land in, and the picture runs whole over the edge of the screen below it.
fn slot_of(w: isize) -> Rect {
    let r = icon_of(w);
    let there = {
        let s = crate::shared::get();
        s.dock.show || matches!(s.cfg.dock_position.as_str(), "left" | "right")
    };
    if there { r } else { let m = p::primary_monitor().0; Rect { t: m.b + 2, b: m.b + 2 + r.h(), ..r } }
}
fn icon_of(w: isize) -> Rect {
    SLOTS.lock().unwrap().as_ref().and_then(|m| m.get(&w).copied()).unwrap_or_else(|| {
        let m = p::primary_monitor().0;
        let x = (m.l + m.r) / 2;
        Rect { l: x - 20, t: m.b - 50, r: x + 20, b: m.b - 10 }
    })
}

/// The genie, both ways. `turn` says that the same window was asked to go the
/// other way; it then flows back from where it is. Returns true when the window
/// ended up open.
fn genie(w: isize, open: bool, img: Arc<ColorImage>, frame: Rect, c: &Config, turn: impl FnMut(bool) -> bool) -> bool {
    begin(Kind::Genie { from: frame, to: slot_of(w), fluid: c.app_animation == "fluid" }, img.clone(), 0, if open { 0.985 } else { 0.0 }, Feel::Big);
    show(false);
    p::no_transitions(w, true);
    if !open {
        p::minimize(w);
        // the picture must not bend while the real window still stands behind it
        let t = Instant::now();
        while !p::is_minimized(w) && t.elapsed() < Duration::from_millis(100) {
            std::thread::sleep(Duration::from_millis(1));
        }
        for _ in 0..2 {
            p::next_frame(); // that it went is seen from the second refresh on
        }
    }
    flow(w, open, Some(img), turn)
}
/// The genie's picture is on screen: let it run.
fn flow(w: isize, mut open: bool, img: Option<Arc<ColorImage>>, mut turn: impl FnMut(bool) -> bool) -> bool {
    loop {
        head_for(!open as u8 as f32, None);
        if arrive(|| turn(open).then_some(())).is_none() {
            break;
        }
        open = !open;
    }
    if open {
        p::activate(w);
        uncover(w, img.as_deref());
    }
    end();
    p::no_transitions(w, false);
    open
}
/// How much of two pictures is the same, looked at in 32 x 18 places.
fn alike(a: &ColorImage, b: &ColorImage) -> f32 {
    if a.size != b.size {
        return 0.0;
    }
    let [w, h] = a.size;
    let same = (0..32 * 18).filter(|i| {
        let k = (i / 32 * 2 + 1) * h / 36 * w + (i % 32 * 2 + 1) * w / 64;
        let (x, y) = (a.pixels[k], b.pixels[k]);
        x.r().abs_diff(y.r()).max(x.g().abs_diff(y.g())).max(x.b().abs_diff(y.b())) < 24
    });
    same.count() as f32 / (32.0 * 18.0)
}
/// A window that comes back needs a moment to draw itself at its full size. The
/// picture stays until it has, then dissolves, so none of that is seen.
fn uncover(w: isize, img: Option<&ColorImage>) {
    let t = Instant::now();
    let mut last = None::<ColorImage>;
    p::dwm_flush();
    p::dwm_flush();
    while let Some(img) = img {
        if t.elapsed() > Duration::from_millis(400) || !p::answers(w) {
            break;
        }
        let now = p::snapshot(w);
        if let Some(n) = &now {
            // something new in it (a video, a clock) must not hold it up for long
            let calm = t.elapsed() > Duration::from_millis(160) && n.size == img.size && last.as_ref().is_some_and(|l| alike(n, l) > 0.97);
            if calm || alike(n, img) > 0.9 {
                break;
            }
        }
        last = now;
        std::thread::sleep(Duration::from_millis(8));
    }
    p::dwm_flush();
    if let Some(f) = FX.lock().unwrap().as_mut() {
        f.fade = Some(Instant::now());
    }
    crate::pulse::repaint(crate::OVERLAY_ID);
    std::thread::sleep(Duration::from_millis(FADE_MS + 18));
}
const FADE_MS: u64 = 90;
fn can_flow(w: isize, c: &Config) -> bool {
    c.app_animation != "instant" && motion::big() && OVERLAY.load(Ordering::Relaxed) != 0 && p::monitor_of(w).0 == p::primary_monitor().0
}

pub fn minimize(w: isize, c: &Config, turn: impl FnMut(bool) -> bool) {
    let frame = p::frame_rect(w);
    let img = p::snapshot(w).map(|i| keep(w, i, frame));
    match img.filter(|_| can_flow(w, c)) {
        Some(i) => {
            keep_sharp(w, &i, frame);
            genie(w, false, i, frame, c, turn);
        }
        None => p::minimize(w),
    }
}

/// Ask a window to close. If it goes at once its picture shrinks and fades;
/// if it stays (it may be asking to save) nothing is played.
pub fn close(w: isize, c: &Config) {
    let on_primary = p::monitor_of(w).0 == p::primary_monitor().0;
    let can = c.app_animation != "instant" && on_primary && p::is_visible(w) && !p::is_minimized(w) && motion::big() && OVERLAY.load(Ordering::Relaxed) != 0 && !crate::shared::overlay_open();
    let Some(img) = can.then(|| p::snapshot(w)).flatten() else { return p::close(w) };
    begin(Kind::Pop(p::frame_rect(w)), Arc::new(img), 0, 0.0, Feel::Quick);
    show(false);
    p::no_transitions(w, true);
    p::close(w);
    let t = Instant::now();
    while p::is_window(w) && p::is_visible(w) && t.elapsed() < Duration::from_millis(220) {
        std::thread::sleep(Duration::from_millis(4));
    }
    if !p::is_window(w) || !p::is_visible(w) {
        play(1.0, None);
    } else {
        p::no_transitions(w, false);
    }
    end();
}

/// How long the pointer has been still. A mouse that was left on a button must not
/// keep pictures coming; the next move starts anew.
struct Rest((i32, i32), Instant);
impl Rest {
    fn new() -> Self {
        Rest(p::cursor_pos(), Instant::now())
    }
    fn long(&mut self) -> bool {
        let at = p::cursor_pos();
        if at != self.0 {
            *self = Rest(at, Instant::now());
        }
        self.1.elapsed() > Duration::from_secs(3) && !p::key_down(1)
    }
}

/// The pointer is near a window's own X. While it stays there a picture of the
/// window waits off screen. When the button goes down the picture covers the
/// window exactly; if the window then closes, the picture shrinks away. Nothing
/// runs inside the other app, and an app that stays open is uncovered again.
pub fn watch_x(w: isize, c: &Config) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let ov = OVERLAY.load(Ordering::Relaxed);
    if c.app_animation == "instant" || !motion::big() || ov == 0 || active() || placed() || crate::shared::overlay_open() || p::monitor_of(w).0 != p::primary_monitor().0 || p::key_down(1) || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let on = || {
            let (x, y) = p::cursor_pos();
            p::root_at(x, y) == w && p::on_close_button(w, x, y)
        };
        let gone = || !p::is_window(w) || !p::is_visible(w);
        let mut shot = None::<Instant>;
        let free = || !crate::shared::overlay_open() && unused();
        let mut rest = Rest::new();
        while on() && free() && !rest.long() {
            if shot.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
                let Some(i) = p::snapshot(w) else { break };
                if !unused() {
                    shot = None;
                    break; // something else plays now
                }
                begin(Kind::Pop(p::frame_rect(w)), Arc::new(i), 0, 0.0, Feel::Quick);
                if let Some(f) = FX.lock().unwrap().as_mut() {
                    f.waiting = true;
                }
                shot = Some(Instant::now());
            }
            if p::key_down(1) {
                // The app must already hold the mouse, or the picture would swallow the click.
                let t = Instant::now();
                while !p::holds_mouse(w) && t.elapsed() < Duration::from_millis(30) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                wait(60, |f| f.frames >= 2);
                if !unused() {
                    shot = None;
                    break;
                }
                if let Some(f) = FX.lock().unwrap().as_mut() {
                    f.waiting = false;
                }
                if !gone() && p::holds_mouse(w) {
                    p::no_transitions(w, true);
                    place(true);
                    while p::key_down(1) && !gone() {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    let t = Instant::now();
                    while !gone() && t.elapsed() < Duration::from_millis(250) {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    if gone() {
                        play(1.0, None);
                    } else {
                        p::no_transitions(w, false);
                    }
                }
                end();
                shot = None;
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        if shot.is_some() && unused() {
            *FX.lock().unwrap() = None;
            crate::pulse::repaint(crate::OVERLAY_ID);
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// The same for a window's own minimise button, so that it looks like a click in
/// the Dock. `sure`: the window says that the pointer is on that button. Many apps
/// draw their own and say nothing; then the picture only comes once the window has
/// really gone, because the click may be meant for something else.
pub fn watch_min(w: isize, sure: bool, c: &Config) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !can_flow(w, c) || active() || placed() || crate::shared::overlay_open() || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let fluid = c.app_animation == "fluid";
    std::thread::spawn(move || {
        let down = p::key_down(1); // the click was faster than we were
        let on = || {
            let (x, y) = p::cursor_pos();
            p::root_at(x, y) == w && p::on_minimize_button(w, x, y) == Some(sure)
        };
        let gone = || !p::is_window(w) || p::is_minimized(w);
        let take = || {
            if gone() || !p::answers(w) {
                return None;
            }
            let frame = p::frame_rect(w);
            let img = Arc::new(p::snapshot(w)?);
            if gone() || !unused() {
                return None;
            }
            begin(Kind::Genie { from: frame, to: slot_of(w), fluid }, img.clone(), 0, 0.0, Feel::Big);
            if let Some(f) = FX.lock().unwrap().as_mut() {
                f.waiting = true;
            }
            Some((Instant::now(), img, frame))
        };
        let mut shot = None;
        let mut rest = Rest::new();
        while (down || on()) && !crate::shared::overlay_open() && unused() && !rest.long() {
            let old = |s: &(Instant, Arc<ColorImage>, Rect), ms| s.0.elapsed() > Duration::from_millis(ms);
            if shot.as_ref().is_none_or(|s| sure && old(s, 400)) {
                shot = take();
                if shot.is_none() {
                    break;
                }
            }
            if down || p::key_down(1) {
                p::no_transitions(w, true);
                if sure && !down {
                    // the app must hold the mouse before the picture covers its button
                    let t = Instant::now();
                    while !p::holds_mouse(w) && t.elapsed() < Duration::from_millis(30) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    wait(60, |f| f.frames >= 2);
                    if !gone() && p::holds_mouse(w) {
                        place(true);
                    }
                } else if shot.as_ref().is_some_and(|s| old(s, 150)) {
                    shot = take().or(shot);
                }
                while p::key_down(1) && !gone() {
                    std::thread::sleep(Duration::from_millis(2));
                }
                let t = Instant::now();
                while !gone() && t.elapsed() < Duration::from_millis(250) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                if let Some((_, img, frame)) = shot.take().filter(|_| p::is_window(w) && p::is_minimized(w) && unused()) {
                    if !placed() {
                        wait(60, |f| f.frames >= 2);
                        place(true);
                    }
                    keep_sharp(w, &img, frame);
                    crate::wm::send(crate::wm::Action::Sink(w)); // the worker plays it, so a click can turn it round
                    SHOTS.lock().unwrap().get_or_insert_with(HashMap::new).insert(w, Shot { img: Kept::Here(shrink(&img, 1000)), frame });
                    BUSY.store(false, Ordering::SeqCst);
                    return;
                }
                p::no_transitions(w, false);
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        if unused() && active() {
            end();
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}
/// The window has gone by its own button; its picture is in place.
pub fn sink(w: isize, turn: impl FnMut(bool) -> bool) {
    let ours = FX.lock().unwrap().as_mut().is_some_and(|f| std::mem::take(&mut f.waiting) && matches!(f.kind, Kind::Genie { .. }));
    if ours {
        flow(w, false, sharp(w).map(|s| s.0), turn);
    } else {
        p::no_transitions(w, false);
    }
}

/// Bring a window out of the Dock again. False when it was sent back on the way.
pub fn restore(w: isize, c: &Config, turn: impl FnMut(bool) -> bool) -> bool {
    match sharp(w).filter(|_| c.app_animation != "instant" && motion::big() && OVERLAY.load(Ordering::Relaxed) != 0) {
        Some((img, frame)) => genie(w, true, img, frame, c, turn),
        None => true,
    }
}

/// Take a window to another place and size. An app may need several refreshes to draw
/// itself at a new size, so it does that once, out of sight below the screen, while its
/// picture moves; the new picture takes over on the way. `next` gives another goal when
/// one came in. False: not possible here, nothing has happened.
pub fn travel(w: isize, mut to: Rect, mut next: impl FnMut(Rect) -> Option<Rect>) -> bool {
    let from = p::frame_rect(w);
    let same = |a: Rect, b: Rect| (a.w() - b.w()).abs() < 3 && (a.h() - b.h()).abs() < 3;
    // with a second monitor there may be no place out of sight
    let can = motion::big() && OVERLAY.load(Ordering::Relaxed) != 0 && p::monitors().len() == 1;
    if !can || same(from, to) || crate::shared::overlay_open() || !p::is_visible(w) || p::is_minimized(w) {
        return false;
    }
    let Some(img) = p::snapshot(w) else { return false };
    let scale = from.w() as f32 / img.size[0].max(1) as f32;
    let still = plain(&img);
    begin(Kind::Move { side: crate::glide::four(from).map(Spring::at), goal: crate::glide::four(from), scale }, Arc::new(img), 0, 0.0, Feel::Normal);
    if let Some(p) = FX.lock().unwrap().as_mut().and_then(|f| f.pages.first_mut()) {
        p.plain = still;
    }
    bring(true); // the window may go at once: the screen shows both changes or only the first
    let far = p::primary_monitor().0.h() + 100;
    let below = |r: Rect| Rect { t: r.t + far, b: r.b + far, ..r };
    let last_place = |r: Rect| crate::guard::update(|g| g.parked = vec![(w, [r.l, r.t, r.r, r.b])]);
    last_place(to);
    p::no_transitions(w, true);
    p::place_frame(w, below(from));
    let head = |r: Rect| {
        if let Some(Fx { kind: Kind::Move { side, goal, .. }, start, .. }) = FX.lock().unwrap().as_mut() {
            *goal = crate::glide::four(r);
            if start.is_none() {
                // one refresh has gone into bringing the picture
                side.iter_mut().zip(goal).for_each(|(s, g)| s.go(*g, Feel::Normal, 0.017));
                *start = Some(Instant::now());
            }
        }
        crate::pulse::repaint(crate::OVERLAY_ID);
    };
    loop {
        head(to);
        p::place_frame(w, below(to));
        let got = p::frame_rect(w);
        if !same(got, to) {
            // it has a smallest or a fixed size
            to = Rect { r: to.l + got.w(), b: to.t + got.h(), ..to };
            head(to);
        }
        let asked = Instant::now();
        let (mut last, mut due, mut fresh) = (None::<ColorImage>, Instant::now(), false);
        let mut look = |late: u64| {
            if fresh || Instant::now() < due {
                return fresh;
            }
            if let Some(n) = p::snapshot(w) {
                let calm = last.as_ref().is_some_and(|l| alike(l, &n) > 0.97);
                if calm || asked.elapsed() > Duration::from_millis(late) {
                    if let Some(f) = FX.lock().unwrap().as_mut() {
                        if f.pages.len() > 1 {
                            f.pages.remove(0);
                        }
                        f.pages.push(window_page(n));
                    }
                    crate::pulse::repaint(crate::OVERLAY_ID);
                    fresh = true;
                    return true;
                }
                last = Some(n);
            }
            due = Instant::now() + Duration::from_millis(12);
            false
        };
        // a press goes to what lies below: then the window is wanted at once
        let new = arrive(|| if !placed() { Some(None) } else if let Some(r) = next(to) { Some(Some(r)) } else { look(160); None });
        match new {
            Some(Some(r)) => {
                to = r;
                last_place(to);
                continue;
            }
            Some(None) => {}
            None => {
                let t = Instant::now();
                while placed() && !look(160) && t.elapsed() < Duration::from_millis(300) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                wait(150, |f| f.pages.get(1).is_none_or(|p| p.at >= 1.0));
            }
        }
        break;
    }
    p::place_frame(w, to);
    crate::guard::update(|g| g.parked.clear());
    if placed() {
        p::dwm_flush();
        p::dwm_flush();
        if let Some(f) = FX.lock().unwrap().as_mut() {
            f.fade = Some(Instant::now());
        }
        crate::pulse::repaint(crate::OVERLAY_ID);
        std::thread::sleep(Duration::from_millis(FADE_MS + 18));
    }
    end();
    p::no_transitions(w, false);
    true
}

/// A window's picture in a frame of another size, as if the window itself had it. Nothing
/// is stretched: the upper left stays as it is, the buttons keep to the right and the last
/// line to the bottom. What a larger frame has too much repeats the picture's plainest part.
fn paint_window(painter: &egui::Painter, tex: &TextureHandle, plain: [f32; 2], r: egui::Rect, size: egui::Vec2, tint: Color32) {
    let ppp = painter.pixels_per_point();
    // (from, to) on screen, and the share of the picture at both ends of the whole frame
    let axis = |lo: f32, hi: f32, all: f32, end: f32, same: f32| {
        let at = |v: f32| (v * ppp).round() / ppp;
        let (room, cut) = (hi - lo, at(hi - end));
        let own = at(lo + all - end).min(cut);
        [(lo - 1.0, own, 0.0, room / all), (own, cut, same, same), (cut, hi + 1.0, 1.0 - room / all, 1.0)]
    };
    let cols = axis(r.left(), r.right(), size.x, (150.0f32).min(size.x * 0.3), plain[0]);
    let rows = axis(r.top(), r.bottom(), size.y, (34.0f32).min(size.y * 0.2), plain[1]);
    for (x0, x1, u0, u1) in cols {
        for (y0, y1, v0, v1) in rows {
            if x1 > x0 && y1 > y0 {
                let part = egui::Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
                let uv = egui::Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
                painter.with_clip_rect(part).add(egui::epaint::RectShape::filled(r, 6.0, tint).with_texture(tex.id(), uv));
            }
        }
    }
}

/// Cover the screen with a transition from the current picture to `apply`'s result.
pub fn wallpaper(mode: u8, c: &Config, apply: impl FnOnce()) {
    if OVERLAY.load(Ordering::Relaxed) == 0 || !motion::big() {
        return apply();
    }
    let m = p::primary_monitor().0;
    exclude(true, c);
    p::dwm_flush();
    begin(Kind::Wall(mode), Arc::new(p::capture_screen(m)), 0, 0.0, Feel::Big);
    show(true);
    apply();
    // Explorer fades the new wallpaper in by itself; wait until it stands still
    std::thread::sleep(Duration::from_millis(1100));
    play(1.0, Some(Arc::new(p::capture_screen(m))));
    end();
    exclude(false, c);
}

/// Where a point of the window's picture is, and how far its row has come. The lower
/// edge sets out first and reaches the Dock, so the picture hangs on its icon by a
/// neck; then the rows above run down through it, the title bar last.
pub fn genie_point(from: Rect, to: Rect, t: f32, u: f32, v: f32, fluid: bool) -> (f32, f32, f32) {
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let (fl, fr, ft, fb) = (from.l as f32, from.r as f32, from.t as f32, from.b as f32);
    let (tl, tr, tt, tb) = (to.l as f32, to.r as f32, to.t as f32, to.b as f32);
    if fluid {
        let k = t;
        return (lerp(lerp(fl, fr, u), lerp(tl, tr, u), k), lerp(lerp(ft, fb, v), lerp(tt, tb, v), k), k);
    }
    // the spring already starts and stops softly: more easing here means waiting, then rushing
    let pinch = 1.0 - (1.0 - (t / 0.5).min(1.0)).powi(2);
    let late = LAG * (1.0 - v);
    let row = ((t - late) / (1.0 - LAG)).clamp(0.0, 1.0);
    let drop = row.powf(1.5 - 0.5 * v);
    let y = lerp(lerp(ft, fb, v), lerp(tt, tb, v), drop);
    let s = ((y - ft) / (tt - ft).abs().max(1.0)).clamp(0.0, 1.0);
    let k = (s * s * (3.0 - 2.0 * s) * pinch).max(drop.powi(4));
    (lerp(lerp(fl, tl, k), lerp(fr, tr, k), u), y, row)
}
/// How much later than the lower edge the upper one sets out.
const LAG: f32 = 0.22;

/// Paint the running effect. Returns false when there is none.
pub fn paint(ctx: &egui::Context, painter: &egui::Painter) -> bool {
    let mut g = FX.lock().unwrap();
    let Some(f) = g.as_mut() else { return false };
    let ppp = ctx.pixels_per_point();
    let scr = ctx.screen_rect();
    let opt = TextureOptions::LINEAR;
    for p in &mut f.pages {
        if let Some(i) = p.img.take() {
            p.tex = Some(ctx.load_texture("fx", i, opt));
        }
    }
    if let Some(s) = f.start {
        let dt = motion::step(&mut f.last, ctx.input(|i| i.time));
        // a window at 99 % of its size is a little blurred: no long wait there
        match &mut f.kind {
            Kind::Move { side, goal, .. } => {
                for (s, g) in side.iter_mut().zip(goal) {
                    s.go(*g, f.feel, dt);
                    if (s.x - *g).abs() < 0.5 && s.v.abs() < 60.0 {
                        *s = Spring::at(*g);
                    }
                }
                if let Some(p) = f.pages.get_mut(1) {
                    p.at = (p.at + dt / 0.1).min(1.0);
                }
            }
            Kind::Genie { .. } => f.way.land_past(f.goal, f.from, 0.02, f.feel, dt),
            _ => f.way.land(f.goal, f.from, f.feel, dt),
        }
        TIMES.lock().unwrap().push(s.elapsed().as_secs_f32() * 1000.0);
    }
    let t = f.way.x;
    f.frames += 1;
    if f.frames >= 2 {
        crate::overlay::HURRY.store(false, Ordering::SeqCst); // ready; from here on the screen sets the pace
    }
    let w = Color32::WHITE;
    let tex = |i: usize| f.pages.get(i).and_then(|p| p.tex.as_ref());
    if let Some(ta) = tex(0) {
        match &f.kind {
            Kind::Slide => {
                let m = p::primary_monitor().0;
                let r = egui::Rect::from_min_size(scr.min, egui::vec2(m.w() as f32, m.h() as f32) / ppp);
                for q in &f.pages {
                    let x = ((q.at - t) * m.w() as f32).round() / ppp;
                    if let Some(k) = q.tex.as_ref().filter(|_| x.abs() < r.width()) {
                        painter.image(k.id(), r.translate(egui::vec2(x, 0.0)), UV, w);
                    }
                }
            }
            Kind::Genie { from, to, fluid } => {
                let t = t.clamp(0.0, 1.0);
                let o = p::primary_monitor().0;
                let mut m = Mesh::with_texture(ta.id());
                let rows = if *fluid { 1 } else { 40 };
                let left = f.fade.map_or(1.0, |s| 1.0 - (s.elapsed().as_secs_f32() * 1000.0 / FADE_MS as f32).min(1.0));
                for i in 0..=rows {
                    let v = i as f32 / rows as f32;
                    // two columns, and beside each one a clear one: bent sides without steps.
                    // Bent, the picture leaves out the dark line Windows draws round a window.
                    for (u, out, seen) in [(0.0, -1.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 1.0), (1.0, 1.0, 0.0)] {
                        let (x, y, way) = genie_point(*from, *to, t, u, v, *fluid);
                        // each row goes out as it enters the icon
                        let into = if to.t >= o.b { 1.0 } else { ((1.0 - way) / 0.12).clamp(0.0, 1.0) };
                        let fade = w.gamma_multiply(seen * left * into);
                        let (x, inner) = if t > 0.0 { (x + out, 1.5 / from.w().max(8) as f32) } else { (x, 0.0) };
                        m.vertices.push(egui::epaint::Vertex { pos: pos2((x - o.l as f32) / ppp, (y - o.t as f32) / ppp), uv: pos2(u + inner * (1.0 - 2.0 * u), v), color: fade });
                    }
                    if i > 0 {
                        for n in i * 4..i * 4 + 3 {
                            m.add_triangle(n - 4, n - 3, n);
                            m.add_triangle(n - 3, n, n + 1);
                        }
                    }
                }
                painter.add(m);
            }
            Kind::Move { side, scale, .. } => {
                let o = p::primary_monitor().0;
                let left = f.fade.map_or(1.0, |s| 1.0 - (s.elapsed().as_secs_f32() * 1000.0 / FADE_MS as f32).min(1.0));
                let [l, t, r, b] = side.map(|s| s.x);
                let r = egui::Rect::from_min_max(pos2(l - o.l as f32, t - o.t as f32) / ppp, pos2(r - o.l as f32, b - o.t as f32) / ppp);
                painter.add(egui::epaint::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha((90.0 * left) as u8) }.as_shape(r, 8));
                for (i, q) in f.pages.iter().enumerate() {
                    if let Some(k) = &q.tex {
                        let seen = if i == 0 { 1.0 } else { q.at };
                        paint_window(painter, k, q.plain, r, k.size_vec2() * *scale / ppp, w.gamma_multiply(seen * left));
                    }
                }
            }
            Kind::Pop(r) => {
                let o = p::primary_monitor().0;
                let r = egui::Rect::from_min_max(pos2((r.l - o.l) as f32, (r.t - o.t) as f32) / ppp, pos2((r.r - o.l) as f32, (r.b - o.t) as f32) / ppp);
                painter.image(ta.id(), egui::Rect::from_center_size(r.center(), r.size() * (1.0 - 0.06 * t)), UV, w.gamma_multiply(1.0 - t));
            }
            Kind::Wall(mode) => {
                painter.image(ta.id(), scr, UV, w);
                if let Some(tb) = tex(1) {
                    let e = t;
                    match mode {
                        1 => { painter.image(tb.id(), scr, UV, w.gamma_multiply(e)); }
                        2 => {
                            let n = 8;
                            for i in 0..n {
                                let k = (t * 1.6 - i as f32 / n as f32 * 0.6).clamp(0.0, 1.0);
                                let (x0, x1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                                let off = (1.0 - k) * scr.height() * if i % 2 == 0 { 1.0 } else { -1.0 };
                                let r = egui::Rect::from_min_max(pos2(scr.width() * x0, off), pos2(scr.width() * x1, off + scr.height()));
                                painter.image(tb.id(), r, egui::Rect::from_min_max(pos2(x0, 0.0), pos2(x1, 1.0)), w);
                            }
                        }
                        _ => {
                            let c = scr.center();
                            let r = e * scr.size().length() / 2.0;
                            let mut m = Mesh::with_texture(tb.id());
                            let uv = |q: egui::Pos2| pos2(q.x / scr.width(), q.y / scr.height());
                            m.vertices.push(egui::epaint::Vertex { pos: c, uv: uv(c), color: w });
                            for i in 0..=96u32 {
                                let a = i as f32 / 96.0 * std::f32::consts::TAU;
                                let q = c + egui::vec2(a.cos(), a.sin()) * r;
                                m.vertices.push(egui::epaint::Vertex { pos: q, uv: uv(q), color: w });
                                if i > 0 {
                                    m.add_triangle(0, i, i + 1);
                                }
                            }
                            painter.add(m);
                        }
                    }
                }
            }
        }
    }
    let moving = f.start.is_some() && !f.there() || f.frames < 4 || f.kind_moves() || f.fade.is_some_and(|s| s.elapsed().as_millis() < 200);
    drop(g);
    if moving {
        ctx.request_repaint();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_window_picture_comes_back_at_full_size_and_alike() {
        let px = |x: usize, y: usize| if (x / 3 + y / 5) % 2 == 0 { Color32::from_rgb((x % 256) as u8, 90, 40) } else { Color32::from_rgb(230, 235, (y % 256) as u8) };
        let (w, h) = (1920, 1032);
        let a = ColorImage { size: [w, h], pixels: (0..w * h).map(|i| px(i % w, i / w)).collect() };
        let b = crate::capture::unpng(&jpg(&a)).unwrap();
        assert_eq!(a.size, b.size);
        assert!(alike(&a, &b) > 0.95, "{}", alike(&a, &b));
        assert_eq!(alike(&a, &ColorImage::new([w, h], Color32::WHITE)) > 0.9, false);
        assert_eq!(alike(&a, &ColorImage::new([800, 600], Color32::WHITE)), 0.0);
    }
}
