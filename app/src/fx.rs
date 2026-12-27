//! Full-screen motion: the desktop slide, the genie, and wallpaper changes.
//! The worker thread prepares pictures and waits; the overlay window paints.
//! Every effect is a spring on its way to a goal, and the goal may change.

use crate::config::Config;
use crate::motion::{self, Feel, Spring};
use crate::platform::{self as p, Rect};
use crate::theme::{ease_io, UV};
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
}
/// One picture; for the slide also where its desktop stands.
struct Page {
    at: f32,
    desk: usize,
    img: Option<Arc<ColorImage>>,
    tex: Option<TextureHandle>,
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
}
impl Fx {
    fn there(&self) -> bool {
        self.start.is_some() && self.way.still(self.goal)
    }
}
static FX: Mutex<Option<Fx>> = Mutex::new(None);
/// Frame times of the last animation in ms, for the performance log.
pub static TIMES: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// Where each window sits in the Dock (screen pixels).
pub static SLOTS: Mutex<Option<HashMap<isize, Rect>>> = Mutex::new(None);

pub struct Shot {
    pub img: Arc<ColorImage>,
    pub frame: Rect,
}
static SHOTS: Mutex<Option<HashMap<isize, Shot>>> = Mutex::new(None);

/// Last picture of a window (it may be hidden or minimised now).
pub fn shot(w: isize) -> Option<(Arc<ColorImage>, Rect)> {
    SHOTS.lock().unwrap().as_ref()?.get(&w).map(|s| (s.img.clone(), s.frame))
}
fn keep(w: isize, img: ColorImage, frame: Rect) -> Arc<ColorImage> {
    let a = Arc::new(img);
    let mut g = SHOTS.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    m.retain(|h, _| p::is_window(*h));
    m.insert(w, Shot { img: shrink(&a, 1000), frame });
    a
}
/// A made-up window picture.
pub fn demo_shot(w: isize, img: ColorImage, frame: Rect) {
    SHOTS.lock().unwrap().get_or_insert_with(HashMap::new).insert(w, Shot { img: Arc::new(img), frame });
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
    let m = p::primary_monitor().0;
    // one pixel taller: a window that covers the screen exactly loses its transparency on some drivers
    let r = if on { Rect { b: m.b + 1, ..m } } else { Rect { l: -30000, t: -30000, r: -30000 + m.w(), b: -30000 + m.h() + 1 } };
    p::move_top(h, r);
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
    FX.lock().unwrap().as_ref().is_some_and(|f| !matches!(f.kind, Kind::Pop(_)) || f.start.is_some() || placed())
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
    Page { at, desk, img: Some(img), tex: None }
}
fn begin(kind: Kind, img: Arc<ColorImage>, desk: usize, at: f32, feel: Feel) {
    let pages = vec![page(if kind == Kind::Slide { at } else { 0.0 }, desk, img)];
    *FX.lock().unwrap() = Some(Fx { kind, pages, way: Spring::at(at), from: at, goal: at, feel, start: None, last: 0.0, frames: 0 });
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
    p::dwm_flush();
}
/// Set out for `goal`, from wherever the effect is and at the speed it has.
fn head_for(goal: f32, add: Option<Page>) {
    if let Some(f) = FX.lock().unwrap().as_mut() {
        f.pages.extend(add);
        f.frames = 0;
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

fn slot_of(w: isize) -> Rect {
    SLOTS.lock().unwrap().as_ref().and_then(|m| m.get(&w).copied()).unwrap_or_else(|| {
        let m = p::primary_monitor().0;
        let x = (m.l + m.r) / 2;
        Rect { l: x - 20, t: m.b - 50, r: x + 20, b: m.b - 10 }
    })
}

/// The genie, both ways. `turn` says that the same window was asked to go the
/// other way; it then flows back from where it is. Returns true when the window
/// ended up open.
fn genie(w: isize, open: bool, img: Arc<ColorImage>, frame: Rect, c: &Config, mut turn: impl FnMut(bool) -> bool) -> bool {
    begin(Kind::Genie { from: frame, to: slot_of(w), fluid: c.app_animation == "fluid" }, img, 0, open as u8 as f32, Feel::Big);
    show(false);
    p::no_transitions(w, true);
    if !open {
        p::minimize(w);
    }
    let mut open = open;
    loop {
        head_for(!open as u8 as f32, None);
        if arrive(|| turn(open).then_some(())).is_none() {
            break;
        }
        open = !open;
    }
    if open {
        p::activate(w);
        p::dwm_flush();
        p::dwm_flush();
    }
    end();
    p::no_transitions(w, false);
    open
}
fn can_flow(w: isize, c: &Config) -> bool {
    c.app_animation != "instant" && motion::big() && OVERLAY.load(Ordering::Relaxed) != 0 && p::monitor_of(w).0 == p::primary_monitor().0
}

pub fn minimize(w: isize, c: &Config, turn: impl FnMut(bool) -> bool) {
    let frame = p::frame_rect(w);
    let img = p::snapshot(w).map(|i| keep(w, i, frame));
    match img.filter(|_| can_flow(w, c)) {
        Some(i) => { genie(w, false, i, frame, c, turn); }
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
        let free = || !crate::shared::overlay_open();
        while on() && free() {
            if shot.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
                let Some(i) = p::snapshot(w) else { break };
                begin(Kind::Pop(p::frame_rect(w)), Arc::new(i), 0, 0.0, Feel::Quick);
                shot = Some(Instant::now());
            }
            if p::key_down(1) {
                // The app must already hold the mouse, or the picture would swallow the click.
                let t = Instant::now();
                while !p::holds_mouse(w) && t.elapsed() < Duration::from_millis(30) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                wait(60, |f| f.frames >= 2);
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
        if shot.is_some() {
            *FX.lock().unwrap() = None;
            crate::pulse::repaint(crate::OVERLAY_ID);
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Bring a window out of the Dock again. False when it was sent back on the way.
pub fn restore(w: isize, c: &Config, turn: impl FnMut(bool) -> bool) -> bool {
    match shot(w).filter(|_| c.app_animation != "instant" && motion::big() && OVERLAY.load(Ordering::Relaxed) != 0) {
        Some((img, frame)) => genie(w, true, img, frame, c, turn),
        None => true,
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

pub fn genie_point(from: Rect, to: Rect, t: f32, u: f32, v: f32, fluid: bool) -> (f32, f32) {
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let (fl, fr, ft, fb) = (from.l as f32, from.r as f32, from.t as f32, from.b as f32);
    let (tl, tr, tt, tb) = (to.l as f32, to.r as f32, to.t as f32, to.b as f32);
    if fluid {
        let k = t;
        return (lerp(lerp(fl, fr, u), lerp(tl, tr, u), k), lerp(lerp(ft, fb, v), lerp(tt, tb, v), k));
    }
    let pinch = ease_io((t / 0.45).min(1.0));
    let drop = ease_io(((t - 0.18) / 0.82).max(0.0));
    let y = lerp(lerp(ft, fb, v), lerp(tt, tb, v), drop);
    let s = ((y - ft) / (tt - ft).abs().max(1.0)).clamp(0.0, 1.0);
    let k = (s * s * (3.0 - 2.0 * s) * pinch).max(drop.powi(4));
    (lerp(lerp(fl, tl, k), lerp(fr, tr, k), u), y)
}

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
        f.way.land(f.goal, f.from, f.feel, dt);
        TIMES.lock().unwrap().push(s.elapsed().as_secs_f32() * 1000.0);
    }
    let t = f.way.x;
    f.frames += 1;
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
                let fade = w.gamma_multiply(if t > 0.85 { (1.0 - t) / 0.15 } else { 1.0 });
                for i in 0..=rows {
                    let v = i as f32 / rows as f32;
                    for u in [0.0, 1.0] {
                        let (x, y) = genie_point(*from, *to, t, u, v, *fluid);
                        m.vertices.push(egui::epaint::Vertex { pos: pos2((x - o.l as f32) / ppp, (y - o.t as f32) / ppp), uv: pos2(u, v), color: fade });
                    }
                    if i > 0 {
                        let n = i * 2;
                        m.add_triangle(n - 2, n - 1, n);
                        m.add_triangle(n - 1, n, n + 1);
                    }
                }
                painter.add(m);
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
    let moving = f.start.is_some() && !f.there() || f.frames < 4;
    drop(g);
    if moving {
        ctx.request_repaint();
    }
    true
}
