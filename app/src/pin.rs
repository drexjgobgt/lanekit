//! Windows that stay in front. Each one carries a small tab on its top edge. Under the
//! pointer the tab opens and holds the opacity of the window and the way back.

use crate::config::Config;
use crate::glass::{self, Skin};
use crate::motion::{self, Feel};
use crate::theme::{self, alpha, ic, mix, reg, semi, tr};
use crate::widgets::Touch;
use crate::wm::{push_ui, UiEvent};
use crate::{guard, platform as p, shared};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The window that holds the tab, in points. It never changes its size.
pub const WINDOW: Vec2 = vec2(300.0, 46.0);
const OPEN: Vec2 = vec2(278.0, 38.0);
/// From the right end of the tab to the end of its window.
const SIDE: f32 = 8.0;
const LEAST: u32 = 30;
const STEPS: [u32; 5] = [100, 85, 70, 50, LEAST];

#[derive(Clone)]
struct Pin {
    hwnd: isize,
    /// handles are used again; this one belongs to that program
    pid: u32,
    /// it stayed in front before LaneKit was asked
    was_top: bool,
    /// opacity in percent: wanted, and what the window has
    want: u32,
    has: u32,
    /// Windows lets us change it
    can: bool,
    /// the window of the tab
    tab: isize,
    /// that window may be made: there is a place for it on the screen
    born: bool,
    /// no room above: the tab hangs down from the edge
    thin: bool,
    /// the tab in points of its own window, closed and open, as last painted
    hot: [Rect; 2],
    /// upper left corner of the tab's window, None: there is nothing to see now
    at: Option<(i32, i32)>,
    hover: bool,
    since: Instant,
    seen: Instant,
    leaving: bool,
    pass: Option<bool>,
    slider: Rect,
    cross: Rect,
}

static PINS: Mutex<Vec<Pin>> = Mutex::new(Vec::new());
/// Hooks ask this first, for every window that moves anywhere.
static COUNT: AtomicUsize = AtomicUsize::new(0);
static SCALE: AtomicU32 = AtomicU32::new(0);

fn pins() -> MutexGuard<'static, Vec<Pin>> {
    PINS.lock().unwrap_or_else(|e| e.into_inner())
}
fn with<R>(hwnd: isize, f: impl FnOnce(&mut Pin) -> R) -> Option<R> {
    pins().iter_mut().find(|q| q.hwnd == hwnd).map(f)
}
pub fn all() -> Vec<isize> {
    if COUNT.load(Ordering::Relaxed) == 0 { Vec::new() } else { pins().iter().map(|q| q.hwnd).collect() }
}
/// Those whose tab has a window. It is made when it can be seen: a window whose first picture
/// is shown off the screen stays white for good.
pub fn tabs() -> Vec<isize> {
    if COUNT.load(Ordering::Relaxed) == 0 { Vec::new() } else { pins().iter().filter(|q| q.born).map(|q| q.hwnd).collect() }
}
/// Is this window kept in front by LaneKit?
pub fn has(hwnd: isize) -> bool {
    COUNT.load(Ordering::Relaxed) > 0 && pins().iter().any(|q| q.hwnd == hwnd && !q.leaving)
}
pub fn name(hwnd: isize) -> String {
    format!("pin{hwnd}")
}
pub fn title(hwnd: isize) -> String {
    format!("LaneKit Pin {hwnd}")
}
fn scale() -> f32 {
    match f32::from_bits(SCALE.load(Ordering::Relaxed)) {
        0.0 => p::primary_scale(),
        k => k,
    }
}
fn repaint(hwnd: isize) {
    crate::pulse::repaint(&name(hwnd));
}

// ---------------------------------------------------------------- pin, unpin, opacity

/// Alt+T. Runs on the thread of the window manager.
pub fn toggle(hwnd: isize) {
    if has(hwnd) {
        remove(hwnd);
        push_ui(UiEvent::Sign(ic::PIN, tr("Tidak lagi di depan", "No longer on top").into(), false));
    } else if add(hwnd) {
        push_ui(UiEvent::Sign(ic::PIN_ON, tr("Selalu di depan", "Always on top").into(), false));
    }
}
fn add(hwnd: isize) -> bool {
    let was_top = p::is_topmost(hwnd);
    p::set_topmost(hwnd, true);
    let t = Instant::now();
    while !p::is_topmost(hwnd) {
        if t.elapsed() > Duration::from_millis(400) {
            push_ui(UiEvent::Sign(ic::LOCK, tr("Windows menolak jendela ini", "Windows refuses this window").into(), true));
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let now = Instant::now();
    let new = Pin { hwnd, pid: p::window_pid(hwnd), was_top, want: 100, has: 100, can: p::fadable(hwnd), tab: 0, born: false, thin: false, hot: [Rect::NOTHING; 2], at: None, hover: false, since: now, seen: now, leaving: false, pass: None, slider: Rect::NOTHING, cross: Rect::NOTHING };
    {
        let mut l = pins();
        match l.iter_mut().find(|q| q.hwnd == hwnd) {
            // pinned again while its tab was still on the way out
            Some(q) => *q = Pin { tab: q.tab, born: q.born, hot: q.hot, at: q.at, ..new },
            None => l.push(new),
        }
        COUNT.store(l.len(), Ordering::Relaxed);
    }
    note();
    crate::border::pinned(hwnd);
    follow(hwnd);
    repaint(hwnd);
    true
}
/// Give the window back: not in front, and solid. The tab goes by itself.
pub fn remove(hwnd: isize) {
    if with(hwnd, |q| { (q.leaving, q.want, q.hover) = (true, 100, false); q.seen = Instant::now() }).is_none() {
        return;
    }
    fade(hwnd);
    p::set_topmost(hwnd, false);
    note();
    crate::border::pinned(hwnd);
    repaint(hwnd);
}
/// The window's opacity in percent. Pins the window if nobody has.
pub fn set(hwnd: isize, percent: u32) {
    let v = if percent >= 98 { 100 } else { percent.max(LEAST) };
    if with(hwnd, |q| if q.can { q.want = v }).is_some() {
        fade(hwnd);
        repaint(hwnd);
    }
}
/// The key goes down one step at a time and begins again after the last.
pub fn step(hwnd: isize) {
    if !has(hwnd) && !add(hwnd) {
        return;
    }
    let Some((can, now)) = with(hwnd, |q| (q.can, q.want)) else { return };
    if !can {
        return push_ui(UiEvent::Sign(ic::PIN_ON, tr("Opasitas jendela ini tidak bisa diubah", "This window cannot be faded").into(), true));
    }
    let to = next(now);
    set(hwnd, to);
    push_ui(UiEvent::Sign(ic::PIN_ON, format!("{} {to}%", tr("Opasitas", "Opacity")), false));
}
fn next(now: u32) -> u32 {
    STEPS.into_iter().find(|s| *s < now).unwrap_or(100)
}
/// Give the window the newest wanted opacity. One at a time, so that an older one never comes last.
fn fade(hwnd: isize) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some((want, has)) = with(hwnd, |q| (q.want, q.has)) else { return };
    if want == has {
        return;
    }
    if has == 100 {
        note_as(hwnd, true); // the way back first
    }
    let done = p::fade(hwnd, want);
    with(hwnd, |q| if done { q.has = want } else { (q.can, q.want, q.has) = (false, 100, 100) });
    note();
}
/// What has to be undone if LaneKit ends here.
fn note() {
    note_as(0, false);
}
fn note_as(hwnd: isize, faded: bool) {
    let l: Vec<_> = pins().iter().filter(|q| !q.leaving || q.has < 100).map(|q| guard::Pinned { hwnd: q.hwnd, pid: q.pid, was_top: q.was_top, faded: q.has < 100 || faded && q.hwnd == hwnd }).collect();
    guard::update(|r| r.pins = l);
}
/// LaneKit ends: every window as it was found.
pub fn release() {
    let l = std::mem::take(&mut *pins());
    COUNT.store(0, Ordering::Relaxed);
    for q in l {
        guard::Pinned { hwnd: q.hwnd, pid: q.pid, was_top: q.was_top, faded: q.has < 100 }.undo();
    }
    guard::update(|r| r.pins.clear());
}

// ---------------------------------------------------------------- where the tab is

/// Upper left corner of the tab's window and whether it hangs from the edge. `f` is the
/// pinned window, `m` its screen, `notch` the bar in the middle of the top edge.
fn seat(f: p::Rect, m: p::Rect, notch: p::Rect, k: f32) -> ((i32, i32), bool) {
    let u = |v: f32| (v * k).round() as i32;
    let thin = f.t - m.t < u(OPEN.y);
    // away from the buttons at the right end of the title bar
    let mut end = f.r.min(m.r) - if thin { u(150.0) } else { u(16.0) };
    let wide = u(OPEN.x);
    if thin && f.t < notch.b && end > notch.l - u(8.0) && end - wide < notch.r + u(8.0) {
        end = notch.l - u(8.0);
    }
    let end = end.max(m.l + wide + u(4.0));
    ((end + u(SIDE) - u(WINDOW.x), if thin { f.t.max(m.t) } else { f.t - u(WINDOW.y) }), thin)
}
/// Windows says that something happened to a window. Called for every one of them.
pub fn moved(hwnd: isize) {
    if COUNT.load(Ordering::Relaxed) > 0 && pins().iter().any(|q| q.hwnd == hwnd) {
        follow(hwnd);
    }
}
/// Put the tab where its window is, right above it in the pile.
fn follow(hwnd: isize) {
    if with(hwnd, |_| ()).is_none() {
        return;
    }
    let to = if !p::is_window(hwnd) || !p::is_visible(hwnd) || p::is_minimized(hwnd) || p::is_cloaked(hwnd) {
        None
    } else {
        let (f, m) = (p::frame_rect(hwnd), p::monitor_of(hwnd).0);
        // a film or a game that fills the screen is left alone
        let film = !p::is_maximized(hwnd) && f.l <= m.l && f.t <= m.t && f.r >= m.r && f.b >= m.b;
        let r = *NOTCH.lock().unwrap();
        let here = f.r > m.l && f.l < m.r && f.t < m.b;
        (!film && here && f.w() > 0).then(|| seat(f, m, r, scale()))
    };
    let turned = with(hwnd, |q| {
        let old = (q.at.is_some(), q.thin);
        q.at = to.map(|t| t.0);
        q.thin = to.map_or(q.thin, |t| t.1);
        let new = to.is_some() && !q.born;
        q.born |= new;
        (old != (q.at.is_some(), q.thin), new, q.tab)
    });
    let Some((turned, new, tab)) = turned else { return };
    if new {
        crate::pulse::repaint_root();
    }
    if tab == 0 {
        return;
    }
    // with nothing to follow it empties itself where it is: pictures that are shown off the
    // screen get lost, and those after them too
    if let Some((at, _)) = to {
        p::ride(tab, hwnd, at);
    }
    if turned {
        repaint(hwnd);
    }
}
/// Where the Notch rests; the lock of the shared state is too slow for a window that moves.
static NOTCH: Mutex<p::Rect> = Mutex::new(p::Rect { l: 0, t: 0, r: 0, b: 0 });

/// From the pulse: who is under the pointer, and which windows are gone.
pub fn watch((x, y): (i32, i32), notch: p::Rect, free: bool) {
    if COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    *NOTCH.lock().unwrap() = notch;
    let k = scale();
    let held = p::key_down(1);
    let under = p::root_at(x, y);
    let mut turned = vec![];
    for q in pins().iter_mut().filter(|q| !q.leaving) {
        let Some(at) = q.at else {
            if std::mem::take(&mut q.hover) {
                turned.push(q.hwnd);
            }
            continue;
        };
        let here = pos2((x - at.0) as f32, (y - at.1) as f32) / k;
        // another window that stays in front may lie over the tab
        let mine = under == q.tab || under == q.hwnd || !p::is_topmost(under);
        let over = free && mine && q.hot[q.hover as usize].expand(if q.hover { 6.0 } else { 2.0 }).contains(here);
        if over || q.hover && held {
            q.seen = Instant::now();
        }
        if !over && !q.hover {
            q.since = Instant::now();
        }
        // on the way to a button of a maximized window the pointer only crosses the tab
        let wait = Duration::from_millis(if q.thin { 160 } else { 60 });
        let hover = if q.hover { q.seen.elapsed() < Duration::from_millis(260) } else { over && !held && q.since.elapsed() >= wait };
        if hover != q.hover {
            q.hover = hover;
            turned.push(q.hwnd);
        }
    }
    turned.into_iter().for_each(repaint);
}
/// Now and then: windows that closed, or that no longer stay in front by their own will.
pub fn check() {
    for hwnd in all() {
        let Some((pid, since, leaving)) = with(hwnd, |q| (q.pid, q.seen, q.leaving)) else { continue };
        if !p::is_window(hwnd) || p::window_pid(hwnd) != pid {
            forget(hwnd);
            note();
        } else if !leaving && since.elapsed() > Duration::from_secs(1) && !p::is_topmost(hwnd) {
            remove(hwnd);
        } else {
            follow(hwnd);
        }
    }
}
fn forget(hwnd: isize) {
    let mut l = pins();
    l.retain(|q| q.hwnd != hwnd);
    COUNT.store(l.len(), Ordering::Relaxed);
    drop(l);
    crate::gone(&name(hwnd));
    crate::pulse::repaint_root();
}

pub fn state() -> serde_json::Value {
    let k = scale();
    let l = pins();
    let r = |q: &Pin, r: Rect| q.at.map(|a| [r.left() * k + a.0 as f32, r.top() * k + a.1 as f32, r.right() * k + a.0 as f32, r.bottom() * k + a.1 as f32].map(|v| v.round() as i32));
    l.iter().map(|q| serde_json::json!({"hwnd": q.hwnd, "tab": q.tab, "opacity": q.has, "can": q.can, "thin": q.thin, "hover": q.hover, "leaving": q.leaving, "live": r(q, q.hot[q.hover as usize]), "slider": r(q, q.slider), "cross": r(q, q.cross)})).collect()
}

// ---------------------------------------------------------------- the picture

/// What the tab shows.
struct Look {
    thin: bool,
    can: bool,
    opacity: u32,
    /// 0 small, 1 open
    open: f32,
    /// 0 behind the edge of its window, 1 all there
    there: f32,
}
struct Parts {
    small: Rect,
    open: Rect,
    slider: Rect,
    cross: Rect,
}
/// `edge` is the end of the tab's line on the top edge of the pinned window.
fn parts(pa: &Painter, edge: Pos2, l: &Look) -> Parts {
    let word = if l.opacity < 100 { crate::notch::wide(pa, &format!("{}%", l.opacity), &semi(11.0)) + 6.0 } else { 0.0 };
    let small = if l.thin { vec2(44.0, 6.0) } else { vec2(32.0 + word, 21.0) };
    let at = |s: Vec2| if l.thin { Rect::from_min_size(edge - vec2(s.x, 0.0), s) } else { Rect::from_min_size(edge - s, s) };
    let open = at(OPEN);
    let y = open.center().y;
    Parts { small: at(small), open, slider: Rect::from_min_max(pos2(open.left() + 40.0, y - 3.0), pos2(open.right() - 84.0, y + 3.0)), cross: Rect::from_center_size(pos2(open.right() - 21.0, y), Vec2::splat(26.0)) }
}
fn draw(pa: &Painter, edge: Pos2, l: &Look, s: &Skin, over: [f32; 2]) -> Parts {
    let q = parts(pa, edge, l);
    let o = l.open;
    let mut r = q.small.lerp_towards(&q.open, o);
    // it grows out of the edge, and goes back into it
    if l.thin { r.max.y = r.top() + r.height() * l.there } else { r.min.y = r.bottom() - r.height() * l.there }
    if r.height() < 0.5 {
        return q;
    }
    let round = |v: f32| v.min(r.height() * if l.thin { 1.0 } else { 0.5 }).round() as u8;
    let c = round(egui::lerp(if l.thin { 6.0..=14.0 } else { 9.0..=14.0 }, o));
    let corner = if l.thin { CornerRadius { nw: 0, ne: 0, sw: c, se: c } } else { CornerRadius { nw: c, ne: c, sw: 0, se: 0 } };
    let base = mix(s.base, if s.c.dark { Color32::BLACK } else { Color32::WHITE }, 0.12);
    pa.rect_filled(r, corner, mix(s.lav, base, o));
    pa.rect_stroke(r, corner, Stroke::new(1.0_f32, mix(alpha(Color32::WHITE, 0.25), alpha(s.lav, 0.55), o)), egui::StrokeKind::Inside);
    let pa = &pa.with_clip_rect(r.intersect(pa.clip_rect()));
    let (shut, on) = ((1.0 - o * 2.6).clamp(0.0, 1.0) * l.there, ((o - 0.35) / 0.65).clamp(0.0, 1.0) * l.there);
    let y = r.center().y;
    if !l.thin && shut > 0.0 {
        let x = r.right() - q.small.width();
        theme::icon(pa, pos2(x + 16.0, y), ic::PIN_ON, 12.0, alpha(s.on, shut));
        if l.opacity < 100 {
            pa.text(pos2(r.right() - 9.0, y), Align2::RIGHT_CENTER, format!("{}%", l.opacity), semi(11.0), alpha(s.on, shut));
        }
    }
    if on > 0.0 {
        let y = q.open.center().y;
        theme::icon(pa, pos2(q.open.left() + 22.0, y), ic::PIN_ON, 14.0, alpha(s.lav, on));
        if l.can {
            let line = q.slider;
            let t = (l.opacity.max(LEAST) - LEAST) as f32 / (100 - LEAST) as f32;
            let k = 7.0 + over[0];
            let x = line.left() + k + (line.width() - 2.0 * k) * t;
            pa.rect_filled(line, 3.0, alpha(s.track, on));
            crate::control::run(pa, Rect::from_min_max(line.min, pos2(x, line.bottom())), [s.bar[0], mix(s.bar[0], s.bar[1], 0.35 + 0.65 * t)].map(|c| alpha(c, on)));
            pa.circle_filled(pos2(x, y), k, alpha(Color32::WHITE, on));
            if !s.c.dark {
                pa.circle_stroke(pos2(x, y), k, Stroke::new(1.0_f32, alpha(Color32::from_black_alpha(60), on)));
            }
            pa.text(pos2(q.open.right() - 42.0, y), Align2::RIGHT_CENTER, format!("{}%", l.opacity), semi(12.0), alpha(s.c.text, on));
        } else {
            theme::text(pa, pos2(q.open.left() + 40.0, y), Align2::LEFT_CENTER, tr("Selalu di depan", "Always on top"), reg(12.0), alpha(s.c.text, on), 190.0);
        }
        pa.circle_filled(q.cross.center(), 13.0, alpha(s.over, on * over[1]));
        theme::icon(pa, q.cross.center(), ic::CLOSE, 10.0, alpha(mix(s.c.sub, s.c.text, over[1]), on));
    }
    q
}

/// One tab, in its own window.
pub fn paint(ctx: &egui::Context, hwnd: isize) {
    let cfg = shared::get().cfg.clone();
    let k = ctx.pixels_per_point();
    let resized = SCALE.swap(k.to_bits(), Ordering::Relaxed) != k.to_bits();
    if with(hwnd, |q| q.tab) == Some(0) {
        let slot = AtomicIsize::new(0);
        crate::adopt(&title(hwnd), &slot, true, &cfg);
        let tab = slot.load(Ordering::SeqCst);
        // a window that is moved before winit has given it its size stays small, white and empty
        if tab == 0 || (p::window_rect(tab).w() as f32 - WINDOW.x * k).abs() > 2.0 {
            return ctx.request_repaint();
        }
        motion::value(ctx, Id::new(name(hwnd)).with("there"), 0.0, Feel::Quick, true); // it grows in
        p::only_follows(tab);
        with(hwnd, |q| q.tab = tab);
        follow(hwnd);
        if with(hwnd, |q| q.at.is_none()) == Some(true) {
            let m = p::monitor_of(hwnd).0; // the window left in this very moment; nothing is painted yet
            p::ride(tab, hwnd, (m.l, m.t));
            ctx.request_repaint();
        }
        p::ride_now(); // before the first picture
    } else if resized {
        follow(hwnd);
    }
    let Some(q) = with(hwnd, |q| q.clone()) else { return };
    let s = glass::skin(&cfg);
    let id = Id::new(name(hwnd));
    let still = !motion::small();
    let ease = |n: &str, on: bool, f: Feel| motion::value(ctx, id.with(n), if on { 100.0 } else { 0.0 }, f, still) / 100.0;
    let there = ease("there", !q.leaving && q.at.is_some(), Feel::Quick);
    // Hearing clicks or not is a change of the window that costs Windows a picture, so it comes
    // before the tab moves and after it has come to rest.
    let open = ease("open", q.hover && q.pass == Some(false), Feel::Quick);
    let mut opacity = q.want;
    let mut gone = false;
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let scr = ui.max_rect();
        let edge = if q.thin { scr.right_top() } else { scr.right_bottom() } - vec2(SIDE, 0.0);
        let look = |opacity| Look { thin: q.thin, can: q.can, opacity, open, there };
        let at = parts(ui.painter(), edge, &look(opacity));
        let mut over = [0.0; 2];
        if q.hover {
            if q.can {
                let r = ui.touch(at.slider.expand2(vec2(8.0, 14.0)), id.with("slider"), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if let Some(h) = r.interact_pointer_pos() {
                    let t = ((h.x - at.slider.left() - 8.0) / (at.slider.width() - 16.0)).clamp(0.0, 1.0);
                    opacity = LEAST + (t * (100 - LEAST) as f32).round() as u32;
                } else if ui.rect_contains_pointer(at.open) {
                    let d: f32 = ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
                    if d != 0.0 {
                        opacity = (opacity as f32 + d.signum() * 5.0).clamp(LEAST as f32, 100.0) as u32;
                    }
                }
                over[0] = ease("over", r.hovered() || r.dragged(), Feel::Quick);
            }
            let r = ui.touch(at.cross, id.with("cross"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            over[1] = ease("cross-over", r.hovered(), Feel::Quick);
            gone = r.clicked();
        }
        let at = draw(ui.painter(), edge, &look(opacity), &s, over);
        with(hwnd, |q| (q.hot, q.slider, q.cross) = ([at.small, at.open], at.slider, at.cross));
    });
    if gone {
        std::thread::spawn(move || {
            remove(hwnd);
            push_ui(UiEvent::Sign(ic::PIN, tr("Tidak lagi di depan", "No longer on top").into(), false));
        });
    } else if opacity != q.want {
        std::thread::spawn(move || set(hwnd, opacity));
    }
    let pass = !q.hover && open <= 0.0;
    if q.pass != Some(pass) {
        with(hwnd, |n| n.pass = Some(pass));
        p::click_through(q.tab, pass);
        ctx.request_repaint();
    }
    if q.hover && ctx.input(|i| i.pointer.latest_pos()).is_none() && p::tell_pointer(q.tab) {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    if q.leaving && there <= 0.0 {
        std::thread::spawn(move || {
            // unless it was pinned again in the meantime
            if with(hwnd, |q| q.leaving) == Some(true) {
                forget(hwnd);
            }
        });
    }
}

/// Pictures for checks: a window with its tab, twice, closed and open.
pub const VIEWS: [&str; 4] = ["pin", "pinopen", "pinthin", "pinsolid"];
pub fn demo(ctx: &egui::Context, view: &str, cfg: &Config) {
    let s = glass::skin(cfg);
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let (scr, pa) = (ui.max_rect(), ui.painter());
        let thin = view == "pinthin";
        for i in 0..2 {
            let w = vec2(scr.width() * 0.42, scr.height() * 0.7);
            let f = Rect::from_min_size(pos2(scr.left() + scr.width() * (0.05 + 0.48 * i as f32), scr.top() + if thin { 0.0 } else { scr.height() * 0.25 }), w);
            let l = Look { thin, can: view != "pinsolid", opacity: if view == "pin" && i == 0 { 100 } else { 70 }, open: if i == 1 && view != "pin" { 1.0 } else { 0.0 }, there: 1.0 };
            let a = if l.can { l.opacity as f32 / 100.0 } else { 1.0 };
            let (bg, bar, ink) = if s.c.dark { (theme::hex(0x1E1F26), theme::hex(0x2A2B34), theme::hex(0x565969)) } else { (Color32::WHITE, theme::hex(0xEDEFF5), theme::hex(0xBFC4D2)) };
            pa.rect(f, 8.0, alpha(bg, a), Stroke::new(1.0_f32, s.lav), egui::StrokeKind::Inside);
            pa.rect_filled(Rect::from_min_size(f.min, vec2(w.x, 32.0)).shrink(1.0), CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, alpha(bar, a));
            for (j, g) in [ic::MIN, ic::CLOSE].iter().enumerate() {
                theme::icon(pa, pos2(f.right() - 60.0 + 38.0 * j as f32, f.top() + 16.0), g, 9.0, alpha(ink, a));
            }
            for j in 0..5 {
                pa.rect_filled(Rect::from_min_size(f.min + vec2(22.0, 56.0 + 24.0 * j as f32), vec2(w.x * [0.7, 0.55, 0.62, 0.4, 0.5][j], 7.0)), 3.5, alpha(ink, a));
            }
            draw(pa, pos2(f.right() - if thin { 110.0 } else { 16.0 }, f.top()), &l, &s, [0.0, 0.0]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(l: i32, t: i32, r: i32, b: i32) -> p::Rect {
        p::Rect { l, t, r, b }
    }

    #[test]
    fn the_tab_never_lies_on_the_buttons_or_the_notch() {
        let (m, notch) = (r(0, 0, 1920, 1080), r(780, 0, 1140, 44));
        for k in [1.0f32, 1.25, 1.5] {
            for f in [r(300, 200, 1200, 900), r(0, 0, 1920, 1040), r(0, 0, 960, 1040), r(100, 10, 1100, 700), r(1500, 400, 2300, 900), r(-600, 300, 200, 800), r(200, 0, 1000, 800)] {
                let ((x, y), thin) = seat(f, m, notch, k);
                let (end, start) = (x as f32 + (WINDOW.x - SIDE) * k, x as f32 + (WINDOW.x - SIDE - OPEN.x) * k);
                assert!(start >= -2.0 && end <= 1922.0, "{f:?} {k}: {start} {end}");
                if thin {
                    assert_eq!(y, f.t.max(0));
                    assert!(end <= f.r as f32 - 138.0 * k, "over the buttons {f:?} {k}");
                    assert!(end <= 780.0 || start >= 1140.0, "under the notch {f:?} {k}: {start} {end}");
                } else {
                    assert_eq!(y + (WINDOW.y * k).round() as i32, f.t, "stands on the edge");
                    assert!(f.t as f32 >= OPEN.y * k - 1.0);
                }
            }
        }
    }

    #[test]
    fn the_key_goes_round() {
        let mut v = 100;
        let l: Vec<u32> = (0..6).map(|_| { v = next(v); v }).collect();
        assert_eq!(l, [85, 70, 50, 30, 100, 85]);
        assert_eq!(next(64), 50);
    }
}
