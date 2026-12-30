//! The one full-screen window: Mission Control, Alt+Tab, the shortcut list.
//! Search, App Grid, clipboard, capture and the wallpaper picker live next door.

use crate::widgets::Touch as _;
use crate::shared::{self, Ov};
use crate::motion::{self, enter, nth, Feel, Spring};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr, UV};
use crate::wm::{self, Action, Win};
use crate::{fx, hotkeys, icons, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Painter, Rect, Sense, Stroke, TextureHandle, Vec2};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};

static FRAMES: AtomicU32 = AtomicU32::new(0);
/// This overlay has been brought on screen.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// An overlay was asked for and paints the pictures it needs before it can show itself.
/// Alt+Tab waits on purpose, so it does not count.
pub static HURRY: AtomicBool = AtomicBool::new(false);
pub fn hurries() -> bool {
    HURRY.load(Ordering::SeqCst)
}

/// How far the overlay has come in, and the time of its last step.
static WAY: Mutex<(Spring, f64)> = Mutex::new((Spring { x: 0.0, v: 0.0 }, 0.0));

/// Alt+Tab, search and clipboard answer a key at once. What leaves makes way
/// quickly, only the windows in Mission Control travel back at their own pace.
pub fn feel(o: Ov, leaving: bool) -> Feel {
    match o {
        Ov::Switcher => Feel::Key, // half clear it lets the windows behind show through its pictures
        // a key has been answered: what was chosen stands behind it
        Ov::Search | Ov::Run | Ov::Clip | Ov::Tray if leaving => Feel::Key,
        _ if leaving && !matches!(o, Ov::Mission { .. }) => Feel::Quick,
        Ov::Search | Ov::Run | Ov::Clip => Feel::Quick,
        _ => Feel::Normal,
    }
}
/// One step of the way in (`goal` 1) or out (0).
fn walk(ctx: &egui::Context, o: Ov, goal: f32) -> f32 {
    let mut w = WAY.lock().unwrap();
    let (s, last) = &mut *w;
    let dt = motion::step(last, ctx.input(|i| i.time));
    s.go(goal, feel(o, goal == 0.0), dt);
    motion::set_enter(s.x);
    if !s.still(goal) {
        ctx.request_repaint();
    }
    s.x
}

/// Called when an overlay is about to open, before its first frame.
pub fn prepare(o: Ov) {
    fx::unfold();
    // the same one, still on its way out, turns round where it is
    let back = shared::get().leaving.is_some_and(|l| std::mem::discriminant(&l.0) == std::mem::discriminant(&o));
    if !back {
        *WAY.lock().unwrap() = Default::default();
        match o {
            Ov::Apps => crate::apps::reset(),
            Ov::Tray => crate::tray::reset(),
            Ov::Search | Ov::Run => crate::finder::look_around(),
            Ov::Mission { .. } => crate::wallpaper::forget(), // a slideshow changes it without a word
            _ => {}
        }
    }
    FRAMES.store(0, Ordering::SeqCst);
    SHOWN.store(false, Ordering::SeqCst);
    HURRY.store(o != Ov::Switcher, Ordering::SeqCst);
    *MISSION.lock().unwrap() = Mission::default();
    *SNAPS.lock().unwrap() = None;
}

/// Nothing is open: the pictures of the windows leave the graphics card.
pub fn rest() {
    *MISSION.lock().unwrap() = Mission::default();
    *SNAPS.lock().unwrap() = None;
}

/// The Dock is used beside the list of running apps. A press there can take the focus for
/// a moment; were that another app, the list would close and the same click open it again.
fn ours(w: isize) -> bool {
    [&fx::OVERLAY, &fx::DOCK].iter().any(|h| h.load(Ordering::Relaxed) == w)
}

/// Everything the overlay window shows.
pub fn paint(ctx: &egui::Context, live: bool) {
    crate::wallpaper::ready(ctx); // from the very first picture, so Mission Control finds it ready
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let pa = ui.painter().clone();
        let (ov, age) = {
            let s = shared::get();
            (s.ov, s.ov_at.elapsed().as_secs_f32())
        };
        fx::ONLY_SHOWS.store(ov.is_none(), Ordering::SeqCst);
        if fx::paint(ctx, &pa) {
            return;
        }
        let Some(ov) = ov else {
            HURRY.store(false, Ordering::SeqCst); // closed before it was seen
            return leave(ctx, ui);
        };
        let mut age = if live { age } else { 9.0 };
        if live {
            let n = FRAMES.fetch_add(1, Ordering::SeqCst);
            if n < 3 {
                ctx.request_repaint();
            }
            if n >= 1 && !SHOWN.load(Ordering::SeqCst) {
                // the first picture is ready: come on screen and take the keyboard
                let wait = if ov == Ov::Switcher && !fx::placed() { crate::switch::SHOW_AFTER.saturating_sub(std::time::Duration::from_secs_f32(age)) } else { Default::default() };
                if wait.is_zero() {
                    come(ov);
                    age = 0.0;
                    if matches!(ov, Ov::Mission { .. }) {
                        // Taking the focus costs a picture. This one still equals the
                        // desktop, so the wait is not seen; the clock runs from here.
                        WAY.lock().unwrap().1 = ctx.input(|i| i.time);
                    }
                } else {
                    ctx.request_repaint_after(wait);
                }
            }
            if n > 30 && ov != Ov::Switcher && ov != Ov::Capture && ctx.input(|i| i.viewport().focused == Some(false)) && !ours(p::foreground()) && !crate::native::in_front() {
                shared::dismiss(false); // another app took the focus
                return;
            }
        }
        if !live || !motion::small() {
            motion::set_enter(if live { 1.0 } else { motion::filmed() });
        } else if SHOWN.load(Ordering::SeqCst) {
            walk(ctx, ov, 1.0);
        } else {
            motion::set_enter(WAY.lock().unwrap().0.x);
        }
        page(ctx, ui, ov, age);
    });
}

fn page(ctx: &egui::Context, ui: &mut egui::Ui, ov: Ov, age: f32) {
    match ov {
        Ov::Mission { grid } => mission(ctx, ui, grid),
        Ov::Switcher => switcher(ctx, ui),
        Ov::Cheat => cheat(ctx, ui),
        Ov::Search | Ov::Run => crate::finder::search(ctx, ui, age, ov == Ov::Run),
        Ov::Apps => crate::apps::paint(ctx, ui, age),
        Ov::Tray => crate::tray::paint(ctx, ui, age),
        Ov::Clip => crate::finder::clips(ctx, ui),
        Ov::Wall => crate::wallpaper::picker(ctx, ui, age),
        Ov::Capture | Ov::Draw | Ov::Zoom => crate::capture::paint(ctx, ui, ov),
    }
}

/// Bring the overlay on screen. It may be closed at this very moment by another
/// thread; then it goes back at once, together with the focus it took.
fn come(ov: Ov) {
    HURRY.store(false, Ordering::SeqCst);
    let me = fx::OVERLAY.load(Ordering::Relaxed);
    {
        let mut s = shared::get();
        if s.ov != Some(ov) {
            return; // closed before it was ever seen
        }
        s.ov_at = std::time::Instant::now();
    }
    *REST.lock().unwrap() = Some(p::cursor_pos());
    *HELD.lock().unwrap() = None;
    SHOWN.store(true, Ordering::SeqCst);
    fx::ONLY_SHOWS.store(false, Ordering::SeqCst);
    fx::place(true);
    crate::switch::note(format!("{} on screen", if ov == Ov::Switcher { "list" } else { "overlay" }));
    if ov == Ov::Switcher {
        return settle(me);
    }
    // Windows gives the focus only when the app that had it has let go, which took 35 ms
    // here. Asked for by this thread, the way in would stand still for two pictures.
    std::thread::spawn(move || {
        if shared::get().ov.is_some() {
            p::activate(me);
        }
        if ov == Ov::Tray {
            // the Dock stays in use beside its list, so it has to hear the mouse itself;
            // after the focus, which puts the overlay on top again
            p::raise(fx::DOCK.load(Ordering::Relaxed));
        }
        settle(me);
    });
}
/// The overlay may have been closed while it came on screen.
fn settle(me: isize) {
    let (open, fading, front) = {
        let s = shared::get();
        (s.ov.is_some(), s.leaving.is_some(), s.front)
    };
    if !open {
        if !fading {
            fx::place(false);
        }
        if p::foreground() == me && p::is_window(front) {
            p::activate(front);
        }
    }
}

/// The overlay was closed: play its way out, then park the window.
fn leave(ctx: &egui::Context, ui: &mut egui::Ui) {
    let (ov, age) = {
        let mut s = shared::get();
        let Some((ov, t, age)) = s.leaving else {
            drop(s);
            *SNAPS.lock().unwrap() = None;
            if fx::placed() && !fx::active() {
                fx::place(false); // nothing to show: never lie over the desktop
            }
            return;
        };
        drop(s);
        // without motion the Alt+Tab list still stays for a moment, or it would only flash
        let gone = if motion::small() { walk(ctx, ov, 0.0) < 0.006 } else { t.elapsed().as_secs_f32() > 0.15 };
        if gone {
            s = shared::get();
            // it may have been opened again just now
            if s.ov.is_none() {
                s.leaving = None;
            }
            drop(s);
            if ov == Ov::Wall {
                crate::wallpaper::drop_thumbs();
            }
            // Parked by the next picture. This empty one has to be seen first, or
            // Windows shows the rest of this overlay when the next one comes.
            ctx.request_repaint();
            return;
        }
        (ov, age)
    };
    // it no longer listens: a late click must not start anything twice
    ctx.input_mut(|i| {
        i.pointer = Default::default();
        i.events.clear();
        i.keys_down.clear();
    });
    page(ctx, ui, ov, age);
    ctx.request_repaint();
}

/// The icon of an app: an empty tile while it is not known yet, a letter only if there is none.
pub fn win_icon(ctx: &egui::Context, pa: &Painter, r: Rect, key: &str, name: &str, a: f32) {
    let generic = shared::get().cfg.generic_icons;
    if let Some(art) = (generic || key.starts_with('@')).then(|| crate::dock::generic(key)).flatten() {
        return theme::art(pa, r, art, a);
    }
    let i = icons::look(ctx, key);
    if i.shown < 1.0 {
        let a = a * (1.0 - i.shown);
        if i.none {
            // a quiet colour of its own, always the same for the same name
            const HUES: [(u32, u32); 6] = [(0x5B7FBF, 0x2E4570), (0x4F9C8C, 0x255A50), (0x9A77C2, 0x55397A), (0xB87A5E, 0x6E402B), (0xA8688A, 0x633650), (0x7D8AA3, 0x414C63)];
            let (t, b) = HUES[name.bytes().fold(7usize, |h, c| h.wrapping_mul(31).wrapping_add(c as usize)) % HUES.len()];
            pa.image(theme::tile(ctx, t, b).id(), r, UV, Color32::WHITE.gamma_multiply(a));
            pa.text(r.center(), Align2::CENTER_CENTER, name.chars().next().unwrap_or('?').to_uppercase(), semi(r.width() * 0.42), Color32::WHITE.gamma_multiply(a));
        } else {
            pa.rect_filled(r.shrink(r.width() * 0.03), r.width() * 0.24, alpha(pal().sub, 0.16 * a));
        }
    }
    if let Some(t) = i.tex {
        pa.image(t.id(), r, UV, Color32::WHITE.gamma_multiply(a * i.shown));
    }
}

/// Would `win_icon` draw the real picture now? Asking starts loading it.
pub fn icon_ready(ctx: &egui::Context, key: &str) -> bool {
    let generic = shared::get().cfg.generic_icons || key.starts_with('@');
    generic && crate::dock::generic(key).is_some() || icons::get(ctx, key).is_some()
}

// ---------------------------------------------------------- mission control

/// Fit window pictures into `area` without overlap, as large as possible.
pub fn expose(sizes: &[Vec2], area: Rect, gap: f32) -> Vec<Rect> {
    let n = sizes.len();
    if n == 0 {
        return vec![];
    }
    let mut best: (f32, Vec<Rect>) = (0.0, vec![]);
    for rows in 1..=n.min(5) {
        let per = n.div_ceil(rows);
        let lines: Vec<&[Vec2]> = sizes.chunks(per).collect();
        let row_h = (area.height() - gap * (lines.len() - 1) as f32) / lines.len() as f32;
        // one scale for all windows, so they keep their relative size
        let mut k = 0.86f32;
        for l in &lines {
            let w: f32 = l.iter().map(|s| s.x).sum();
            k = k.min((area.width() - gap * (l.len() - 1) as f32) / w).min(row_h / l.iter().map(|s| s.y).fold(1.0, f32::max));
        }
        if k > best.0 {
            let mut v = vec![];
            for (i, l) in lines.iter().enumerate() {
                let w: f32 = l.iter().map(|s| s.x * k).sum::<f32>() + gap * (l.len() - 1) as f32;
                let mut x = area.center().x - w / 2.0;
                let cy = area.top() + (row_h + gap) * i as f32 + row_h / 2.0;
                for s in l.iter() {
                    v.push(Rect::from_center_size(pos2(x + s.x * k / 2.0, cy), *s * k));
                    x += s.x * k + gap;
                }
            }
            best = (k, v);
        }
    }
    best.1
}

#[derive(Default)]
struct Mission {
    /// the desktop being looked at
    view: Option<usize>,
    drag: Option<(isize, Vec2)>,
    tex: HashMap<isize, TextureHandle>,
}
static MISSION: std::sync::LazyLock<Mutex<Mission>> = std::sync::LazyLock::new(Default::default);

fn wallpaper(ctx: &egui::Context, pa: &Painter, r: Rect, radius: f32, a: f32) {
    if let Some(t) = crate::wallpaper::current(ctx) {
        theme::image(pa, r, t.id(), radius, Color32::WHITE.gamma_multiply(a), theme::cover_uv(t.size_vec2(), r));
    }
}

fn mission(ctx: &egui::Context, ui: &mut egui::Ui, grid: bool) {
    let mut m = MISSION.lock().unwrap();
    let (wins, (cur, count), cfg) = {
        let s = shared::get();
        (s.wins.clone(), s.desktops, s.cfg.clone())
    };
    let scr = ctx.screen_rect();
    let pa = ui.painter().clone();
    let a = enter();
    let view = m.view.unwrap_or(cur).min(count - 1);
    let pal = pal();
    // without the wallpaper the real desktop stays in view, and the picture fades in over it
    let there = crate::wallpaper::current(ctx).is_some() as u8 as f32;
    let lit = motion::value(ctx, Id::new("wall-in"), there, Feel::Normal, !SHOWN.load(Ordering::SeqCst));
    // round the shrinking desktop it is black from the start, or a second desktop would show there
    pa.rect_filled(scr, 0.0, Color32::BLACK.gamma_multiply(if grid { a } else { (a * 25.0).min(1.0) } * lit));
    let k = scr.width() / p::primary_monitor().0.w().max(1) as f32; // screen pixels to points
    for w in &wins {
        if let std::collections::hash_map::Entry::Vacant(e) = m.tex.entry(w.hwnd) {
            if let Some((i, _)) = fx::shot(w.hwnd) {
                e.insert(ctx.load_texture("shot", i, egui::TextureOptions::LINEAR));
            }
        }
    }
    let real = |w: &Win| {
        let f = if w.minimized { fx::shot_frame(w.hwnd).unwrap_or(w.frame) } else { w.frame };
        Rect::from_min_size(pos2(f.l as f32 * k, f.t as f32 * k), vec2(f.w().max(240) as f32, f.h().max(150) as f32) * k)
    };
    let of = |d: usize| wins.iter().filter(move |w| w.desktop == d);

    let (mut go, mut close, mut focus) = (None, false, None);
    let mut to = view;
    ctx.input(|i| {
        let back = i.modifiers.shift;
        if i.key_pressed(Key::Tab) {
            to = if back { (view + count - 1) % count } else { (view + 1) % count };
        }
        if i.key_pressed(Key::ArrowRight) { to = (view + 1).min(count - 1) }
        if i.key_pressed(Key::ArrowLeft) { to = view.saturating_sub(1) }
        for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() {
            if n < count && i.key_pressed(k) { go = Some(n) }
        }
        if i.key_pressed(Key::Enter) { go = Some(view) }
        if i.key_pressed(Key::Escape) { close = true }
    });
    if ctx.input(|i| i.key_pressed(Key::G)) {
        let mut s = shared::get();
        s.ov = Some(Ov::Mission { grid: !grid });
        ctx.request_repaint();
    }
    m.view = Some(to);
    let pointer = ctx.pointer_latest_pos().unwrap_or_default();
    let mut drop_on: Option<usize> = None;
    let mut hit = false;

    // a desktop in small: wallpaper with its windows on it
    let mini = |pa: &Painter, r: Rect, d: usize, on: bool, m: &Mission, a: f32| {
        wallpaper(ctx, pa, r, 9.0, a * lit);
        let q = r.width() / scr.width();
        let clip = pa.with_clip_rect(r);
        for w in of(d).filter(|w| !w.minimized).collect::<Vec<_>>().into_iter().rev() {
            let f = real(w);
            let f = Rect::from_min_size(r.min + f.min.to_vec2() * q, f.size() * q);
            match m.tex.get(&w.hwnd) {
                Some(t) => theme::image(&clip, f, t.id(), 3.0, Color32::WHITE.gamma_multiply(a), UV),
                None => { clip.rect_filled(f, 3.0, Color32::from_gray(48).gamma_multiply(a)); }
            }
        }
        if on {
            pa.rect_stroke(r.expand(3.0), CornerRadius::same(13), Stroke::new(2.0_f32, alpha(pal.accent.lerp_to_gamma(Color32::WHITE, 0.25), a)), egui::StrokeKind::Inside);
        }
    };

    if grid {
        // every desktop at once
        let cols = (count as f32).sqrt().ceil() as usize;
        let rows = count.div_ceil(cols);
        let gap = 34.0;
        let area = scr.shrink2(vec2(70.0, 56.0));
        let h = ((area.height() - (gap + 10.0) * (rows - 1) as f32) / rows as f32).min((area.width() - gap * (cols - 1) as f32) / cols as f32 * scr.height() / scr.width());
        let w = h * scr.width() / scr.height();
        for d in 0..count {
            let (c, r) = (d % cols, d / cols);
            let x = scr.center().x + (c as f32 - (cols - 1) as f32 / 2.0) * (w + gap);
            let y = scr.center().y + (r as f32 - (rows - 1) as f32 / 2.0) * (h + gap + 10.0) - 8.0;
            let cell = Rect::from_center_size(pos2(x, y), vec2(w, h));
            mini(&pa, cell, d, d == to, &m, a);
            pa.text(cell.center_bottom() + vec2(0.0, 16.0), Align2::CENTER_CENTER, format!("Desktop {}", d + 1), semi(12.0), alpha(Color32::WHITE, a));
            if cell.expand(8.0).contains(pointer) {
                drop_on = Some(d);
            }
            if ui.touch(cell, Id::new(("cell", d)), Sense::click()).clicked() {
                hit = true;
                go = Some(d);
            }
            let q = cell.width() / scr.width();
            for w in of(d).filter(|w| !w.minimized) {
                let f = real(w);
                let f = Rect::from_min_size(cell.min + f.min.to_vec2() * q, f.size() * q).intersect(cell);
                let res = ui.touch(f, Id::new(("gw", w.hwnd)), Sense::click_and_drag());
                if res.drag_started() {
                    m.drag = Some((w.hwnd, f.size()));
                }
                if res.clicked() {
                    hit = true;
                    focus = Some(w.hwnd);
                }
            }
        }
        if !hit && m.drag.is_none() && ui.input(|i| i.pointer.primary_clicked()) {
            close = true;
        }
    } else {
        // ---- strip of desktops
        let (tw, th) = (152.0, 152.0 * scr.height() / scr.width());
        let gap = 18.0;
        let total = count as f32 * (tw + gap) - gap + if count < 9 { 58.0 } else { 0.0 };
        let mut x = scr.center().x - total / 2.0;
        let y = 22.0 - (1.0 - a) * 60.0;
        for d in 0..count {
            let r = Rect::from_min_size(pos2(x, y), vec2(tw, th));
            mini(&pa, r, d, d == to, &m, a);
            pa.text(pos2(r.center().x, r.bottom() + 15.0), Align2::CENTER_CENTER, format!("Desktop {}", d + 1), if d == to { semi(12.0) } else { reg(12.0) }, alpha(Color32::WHITE, if d == to { a } else { a * 0.66 }));
            if r.expand(10.0).contains(pointer) {
                drop_on = Some(d);
            }
            let res = ui.touch(r, Id::new(("strip", d)), Sense::click());
            if res.clicked() {
                hit = true;
                go = Some(d);
            }
            if count > 1 && r.expand(8.0).contains(pointer) && m.drag.is_none() {
                let b = Rect::from_center_size(r.left_top() + vec2(2.0, 2.0), Vec2::splat(20.0));
                pa.circle_filled(b.center(), 10.0, Color32::from_gray(70));
                theme::icon(&pa, b.center(), ic::CLOSE, 8.0, Color32::WHITE);
                if ui.touch(b, Id::new(("rm", d)), Sense::click()).clicked() {
                    hit = true;
                    wm::send(Action::WsRemove(d));
                    m.view = None;
                    refresh_soon(ctx);
                }
            }
            x += tw + gap;
        }
        if count < 9 {
            let r = Rect::from_min_size(pos2(x, y + th / 2.0 - 20.0), Vec2::splat(40.0));
            let res = ui.touch(r, Id::new("add-desk"), Sense::click());
            pa.circle_filled(r.center(), 20.0, alpha(if res.hovered() { Color32::from_gray(66) } else { Color32::from_gray(38) }, a));
            theme::icon(&pa, r.center(), ic::ADD, 14.0, alpha(Color32::WHITE, a));
            if res.clicked() {
                hit = true;
                wm::send(Action::WsCreate);
                refresh_soon(ctx);
            }
        }
        // ---- the stage
        let top = y + th + 34.0;
        let sh = scr.height() - top - 26.0;
        let sw = (sh * scr.width() / scr.height()).min(scr.width() - 60.0);
        let rest = Rect::from_min_size(pos2(scr.center().x - sw / 2.0, top), vec2(sw, sh));
        let stage = Rect::from_min_max(scr.min.lerp(rest.min, a), scr.max.lerp(rest.max, a));
        wallpaper(ctx, &pa, stage, 20.0 * a, lit);
        pa.rect_filled(stage, 20.0 * a, Color32::from_black_alpha((48.0 * a * lit) as u8));
        let here: Vec<&Win> = if cfg.mission_all_desktops { wins.iter().collect() } else { of(to).collect() };
        if here.is_empty() {
            pa.text(stage.center(), Align2::CENTER_CENTER, tr("Belum ada jendela di desktop ini", "No windows on this desktop"), semi(16.0), alpha(Color32::WHITE, a * 0.8));
        }
        // back to front, so windows that still overlap keep their order
        let cells = expose(&here.iter().map(|w| real(w).size()).collect::<Vec<_>>(), stage.shrink2(vec2(48.0, 52.0)), 34.0);
        for (w, cell) in here.iter().zip(cells).collect::<Vec<_>>().into_iter().rev() {
            let from = real(w);
            // a window that was on the screen comes from its place; the others grow in
            let seen = w.desktop == cur && to == cur && !w.minimized;
            let r = if seen { Rect::from_min_max(from.min.lerp(cell.min, a), from.max.lerp(cell.max, a)) } else { Rect::from_center_size(cell.center(), cell.size() * (0.86 + 0.14 * a)) };
            let dragging = m.drag.is_some_and(|d| d.0 == w.hwnd);
            let res = ui.touch(r, Id::new(("win", w.hwnd)), Sense::click_and_drag());
            let v = if dragging { 0.25 } else { 1.0 } * if seen { 1.0 } else { a };
            theme::shadow(&pa, r, 10, (110.0 * a * v) as u8);
            match m.tex.get(&w.hwnd) {
                Some(t) => theme::image(&pa, r, t.id(), 10.0, Color32::WHITE.gamma_multiply(v), UV),
                None => { pa.rect_filled(r, 10.0, Color32::from_gray(38).gamma_multiply(v)); }
            }
            if res.hovered() && !dragging {
                pa.rect_stroke(r.expand(3.0), CornerRadius::same(13), Stroke::new(2.5_f32, pal.accent.lerp_to_gamma(Color32::WHITE, 0.25)), egui::StrokeKind::Inside);
                let b = Rect::from_center_size(r.right_top() + vec2(-2.0, 2.0), Vec2::splat(26.0));
                pa.circle_filled(b.center(), 13.0, theme::RED);
                theme::icon(&pa, b.center(), ic::CLOSE, 10.0, Color32::WHITE);
            }
            // icon and name belong to windows that stand side by side: while they overlap on
            // the way, a name would lie on somebody else's window
            let a = ((a - 0.55) / 0.45).clamp(0.0, 1.0);
            let i = Rect::from_center_size(r.center_bottom() + vec2(0.0, 2.0), Vec2::splat(42.0));
            win_icon(ctx, &pa, i, &w.icon, &w.title, a * v);
            let name: String = w.title.chars().take(34).collect();
            let name = if w.minimized { format!("{name} · {}", tr("minimize", "minimized")) } else if cfg.mission_all_desktops && w.desktop != to { format!("{name} · Desktop {}", w.desktop + 1) } else { name };
            let g = pa.layout_no_wrap(name, semi(12.0), alpha(Color32::WHITE, a * v));
            let l = Rect::from_center_size(r.center_bottom() + vec2(0.0, 35.0), g.size() + vec2(16.0, 6.0));
            pa.rect_filled(l, 10.0, Color32::from_black_alpha((150.0 * a * v) as u8));
            pa.galley(l.center() - g.size() / 2.0, g, Color32::WHITE);
            let on_x = ui.touch(Rect::from_center_size(r.right_top() + vec2(-2.0, 2.0), Vec2::splat(26.0)), Id::new(("x", w.hwnd)), Sense::click());
            if on_x.clicked() {
                hit = true;
                wm::send(Action::Close(w.hwnd));
                refresh_soon(ctx);
            } else if res.drag_started() {
                m.drag = Some((w.hwnd, r.size()));
            } else if res.clicked() {
                hit = true;
                focus = Some(w.hwnd);
            }
        }
        if ui.input(|i| i.pointer.primary_clicked()) && !hit && m.drag.is_none() {
            if stage.contains(pointer) { go = Some(to) } else { close = true }
        }
    }
    if let Some((h, size)) = m.drag {
        let s = size * (230.0 / size.x).min(1.0);
        let r = Rect::from_center_size(pointer, s);
        if let Some(d) = drop_on {
            ctx.set_cursor_icon(egui::CursorIcon::Copy);
            let _ = d;
        }
        theme::shadow(&pa, r, 10, 140);
        if let Some(t) = m.tex.get(&h) {
            theme::image(&pa, r, t.id(), 6.0, Color32::from_white_alpha(230), UV);
        }
        if ui.input(|i| i.pointer.any_released()) {
            m.drag = None;
            if let Some(d) = drop_on {
                wm::send(Action::MoveWin(h, d));
                refresh_soon(ctx);
            }
        }
        ctx.request_repaint();
    }
    drop(m);
    if let Some(h) = focus {
        // the picture may only shrink back when we stay on this desktop
        if wins.iter().any(|w| w.hwnd == h && w.desktop == cur) { shared::dismiss(false) } else { shared::dismiss_now(false) }
        wm::send(Action::Focus(h));
    } else if let Some(d) = go {
        if d == cur { shared::dismiss(true) } else { shared::dismiss_now(false) }
        wm::send(Action::WsGoto(d));
    } else if close {
        shared::dismiss(true);
    }
}

/// Look again after the worker has moved or closed something.
fn refresh_soon(ctx: &egui::Context) {
    let (c, v) = (ctx.clone(), ctx.viewport_id());
    std::thread::spawn(move || {
        for ms in [60, 250, 600] {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            let w = wm::refresh();
            let d = wm::desktops();
            {
                let mut s = shared::get();
                s.wins = w;
                s.desktops = d;
            }
            c.request_repaint_of(v);
        }
    });
}

// ------------------------------------------------------------------ alt+tab

/// Around the picture in a card, the line below it for the title, between cards, around them all.
const PAD: f32 = 8.0;
const LINE: f32 = 22.0;
const GAP: f32 = 8.0;
const EDGE: f32 = 14.0;

/// Where the cards of the Alt+Tab list go: the panel, and one card per window in
/// the same order. All pictures are equally high. Fewer rows win over larger cards,
/// until the cards would become much smaller.
pub fn cards(shapes: &[Vec2], scr: Rect) -> (Rect, Vec<Rect>) {
    let n = shapes.len().max(1);
    // very wide and very narrow windows get a card one can still read
    let wide: Vec<f32> = shapes.iter().map(|s| (s.x / s.y.max(1.0)).clamp(0.9, 1.9)).collect();
    let room = scr.size() - Vec2::splat(48.0 + 2.0 * EDGE);
    let row = |rows: usize, r: usize| r * wide.len() / rows..(r + 1) * wide.len() / rows;
    let high = |rows: usize| {
        let h = (room.y - GAP * (rows - 1) as f32) / rows as f32 - 2.0 * PAD - LINE;
        (0..rows).map(|r| &wide[row(rows, r)]).map(|l| (room.x + GAP - l.len() as f32 * (2.0 * PAD + GAP)) / l.iter().sum::<f32>()).fold(h.min(scr.height() * 0.18), f32::min)
    };
    let best = (1..=n).map(high).fold(0.0, f32::max);
    // below 60 points every bit of size counts
    let rows = (1..=n).find(|r| high(*r) >= (best * 0.72).max(best.min(60.0))).unwrap_or(1);
    let h = high(rows);
    let step = h + 2.0 * PAD + LINE + GAP;
    let long = |r: usize| wide[row(rows, r)].iter().map(|w| w * h + 2.0 * PAD + GAP).sum::<f32>() - GAP;
    let size = vec2((0..rows).map(long).fold(0.0, f32::max), step * rows as f32 - GAP) + Vec2::splat(2.0 * EDGE);
    // a little above the middle while there is room
    let y = (scr.top() + scr.height() * 0.44).max(scr.top() + 24.0 + size.y / 2.0);
    let panel = Rect::from_center_size(pos2(scr.center().x, y), size);
    let mut v = vec![];
    for r in 0..rows {
        let mut x = scr.center().x - long(r) / 2.0;
        for w in &wide[row(rows, r)] {
            v.push(Rect::from_min_size(pos2(x, panel.top() + EDGE + step * r as f32), vec2(w * h + 2.0 * PAD, step - GAP)));
            x += w * h + 2.0 * PAD + GAP;
        }
    }
    (panel, v)
}

/// None: this window gives no picture.
type Snaps = Arc<Mutex<HashMap<isize, Option<TextureHandle>>>>;
/// Pictures of the windows in the Alt+Tab list. They go when the list goes.
static SNAPS: Mutex<Option<Snaps>> = Mutex::new(None);

/// Photograph the windows beside the drawing thread; each picture is shown once it is ready.
fn photograph(ctx: &egui::Context, list: &[Win]) -> Snaps {
    let snaps = Snaps::default();
    let open: Vec<isize> = list.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
    if shared::is_demo() {
        let made = open.iter().filter_map(|h| Some((*h, Some(ctx.load_texture("snap", fx::shot(*h)?.0, theme::SMOOTH)))));
        snaps.lock().unwrap().extend(made);
        return snaps;
    }
    let most = p::primary_monitor().0.w().max(3) as usize / 3; // sharp enough for the widest card
    for part in 0..open.len().min(4) {
        let (ctx, vp, snaps): (_, _, Weak<_>) = (ctx.clone(), ctx.viewport_id(), Arc::downgrade(&snaps));
        let mine: Vec<isize> = open.iter().copied().skip(part).step_by(4).collect();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(10)); // a key that is already up again costs nothing
            for h in mine {
                if snaps.strong_count() == 0 || shared::get().ov != Some(Ov::Switcher) {
                    return;
                }
                // all black: the window does not let itself be photographed
                let i = p::answers(h).then(|| p::snapshot(h)).flatten().filter(|i| i.pixels.iter().any(|c| *c != Color32::BLACK));
                let t = i.map(|i| ctx.load_texture("snap", fx::shrink(&Arc::new(i), most), theme::SMOOTH));
                let Some(s) = snaps.upgrade() else { return };
                s.lock().unwrap().insert(h, t);
                crate::repaint_live(&ctx, vp);
            }
        });
    }
    snaps
}

/// The mouse in the Alt+Tab list: moving onto a card marks it, a click goes there,
/// a click beside the list closes it. A pointer that only rests there changes nothing.
fn pick(ctx: &egui::Context, panel: Rect, cells: &[Rect]) {
    if !SHOWN.load(Ordering::SeqCst) || shared::get().ov != Some(Ov::Switcher) {
        return;
    }
    let (at, press, release) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.primary_pressed(), i.pointer.primary_released()));
    let Some(at) = at else { return };
    let (x, y) = p::cursor_pos();
    let rest = REST.lock().unwrap().unwrap_or((x, y));
    let on = cells.iter().position(|c| c.contains(at));
    if press {
        *REST.lock().unwrap() = Some((i32::MIN / 2, 0)); // from now on it is in use
        *HELD.lock().unwrap() = Some(on);
    }
    if press || (x - rest.0).abs() + (y - rest.1).abs() > 4 {
        *REST.lock().unwrap() = Some((i32::MIN / 2, 0));
        if let Some(i) = on {
            let mut s = shared::get();
            if s.sel != i {
                s.sel = i;
                drop(s);
                ctx.request_repaint();
            }
        }
    }
    if release {
        let held = HELD.lock().unwrap().take();
        let act = match held {
            Some(Some(i)) if on == Some(i) => crate::wm::Action::SwitchCommit,
            Some(None) if !panel.contains(at) => crate::wm::Action::SwitchCancel,
            _ => return,
        };
        crate::switch::note(format!("mouse in the list -> {act:?}"));
        crate::wm::push_ui(crate::wm::UiEvent::Act(act));
    }
}
/// Where the pointer was when the list came on screen.
static REST: Mutex<Option<(i32, i32)>> = Mutex::new(None);
/// The left button went down on this card (Some(None): beside them all).
static HELD: Mutex<Option<Option<usize>>> = Mutex::new(None);

fn switcher(ctx: &egui::Context, ui: &mut egui::Ui) {
    let (list, sel) = {
        let s = shared::get();
        (s.switch.clone(), s.sel)
    };
    let snaps = SNAPS.lock().unwrap().get_or_insert_with(|| photograph(ctx, &list)).clone();
    let snaps = snaps.lock().unwrap().clone();
    let pa = ui.painter().clone();
    let a = enter();
    let c = pal();
    let fresh = !SHOWN.load(Ordering::SeqCst);
    // a minimised window has no size worth showing
    let shapes: Vec<Vec2> = list.iter().map(|w| if w.minimized { vec2(1.2, 1.0) } else { vec2(w.frame.w().max(1) as f32, w.frame.h().max(1) as f32) }).collect();
    let (panel, cells) = cards(&shapes, ctx.screen_rect());
    let k = 0.96 + 0.04 * a;
    pick(ctx, panel, &cells);
    let grow = |r: Rect| Rect::from_center_size(panel.center() + (r.center() - panel.center()) * k, r.size() * k);
    let r = grow(panel);
    theme::shadow(&pa, r, 18, (150.0 * a) as u8);
    pa.rect(r, CornerRadius::same(18), alpha(c.shell, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
    for q in &cells {
        pa.rect_filled(grow(*q), CornerRadius::same(10), alpha(c.shell_card, a));
    }
    for (i, ((w, cell), shape)) in list.iter().zip(&cells).zip(&shapes).enumerate() {
        // the chosen window is clear at once, by its light and its name; the last one goes out
        let lit = motion::value(ctx, Id::new(("lit", w.hwnd)), (i == sel) as u8 as f32, Feel::Key, fresh);
        let light = 0.7 + 0.3 * lit;
        if lit > 0.0 {
            pa.rect(grow(*cell), CornerRadius::same(10), alpha(c.raised, a * lit), Stroke::new(2.5_f32, alpha(c.accent, a * lit)), egui::StrokeKind::Inside);
        }
        let q = grow(*cell);
        let space = Rect::from_min_max(q.min + Vec2::splat(PAD), q.max - vec2(PAD, PAD + LINE));
        let high = space.height();
        let (t, none) = (snaps.get(&w.hwnd).and_then(Option::as_ref), w.minimized || matches!(snaps.get(&w.hwnd), Some(None)));
        let seen = motion::value(ctx, Id::new(("snap", w.hwnd)), t.is_some() as u8 as f32, Feel::Key, fresh);
        let icon = motion::value(ctx, Id::new(("snap-none", w.hwnd)), none as u8 as f32, Feel::Quick, fresh);
        if icon > 0.0 {
            let a = a * icon * if w.minimized { 0.5 } else { 1.0 };
            win_icon(ctx, &pa, Rect::from_center_size(space.center(), Vec2::splat((high * 0.5).min(72.0))), &w.icon, &w.title, a);
        }
        if let Some(t) = t {
            let r = Rect::from_center_size(space.center(), *shape * (space.width() / shape.x).min(high / shape.y));
            theme::image(&pa, r, t.id(), 6.0, alpha(theme::mix(c.shell_card, Color32::WHITE, light), a * seen), UV);
            let s = (high * 0.2).clamp(14.0, 34.0);
            win_icon(ctx, &pa, Rect::from_min_size(space.left_bottom() + vec2(4.0, -4.0 - s), Vec2::splat(s)), &w.icon, &w.title, a * seen);
        }
        theme::text(&pa, pos2(q.center().x, q.bottom() - (PAD + LINE) / 2.0), Align2::CENTER_CENTER, &w.title, semi(12.0), alpha(if i == sel { c.text } else { c.sub }, a), space.width());
    }

}

// --------------------------------------------------------------- cheat sheet

fn cheat(ctx: &egui::Context, ui: &mut egui::Ui) {
    let cfg = shared::get().cfg.clone();
    let scr = ctx.screen_rect();
    let pa = ui.painter().clone();
    let a = enter();
    let c = pal();
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((150.0 * a) as u8));
    let r = Rect::from_center_size(scr.center() + vec2(0.0, (1.0 - a) * 18.0), vec2(1214.0f32.min(scr.width() - 40.0), 722.0f32.min(scr.height() - 40.0)));
    let row = |id: &str| hotkeys::DEFAULTS.iter().find(|d| d.id == id).map(|d| (hotkeys::key_of(&cfg, id), tr(d.name_id, d.name_en).to_string()));
    let group = |g: &str| -> Vec<(String, String)> { hotkeys::DEFAULTS.iter().filter(|d| d.group == g).filter_map(|d| row(d.id)).filter(|k| !k.0.is_empty() && k.0 != "disabled").collect() };
    let fixed = |on: bool, k: &str, id: &str, en: &str| on.then(|| (k.to_string(), tr(id, en).to_string()));
    let mut system = group("system");
    system.extend([
        fixed(true, "Alt+Tab", "Pindah jendela", "Switch windows"),
        fixed(cfg.intercept_win_r, "Win+R", "Jalankan perintah", "Run a command"),
        fixed(cfg.intercept_win_a, "Win+A", "Control Center", "Control Center"),
        fixed(cfg.intercept_win_i, "Win+I", "Pengaturan LaneKit", "LaneKit settings"),
        fixed(cfg.intercept_capture, "Win+Shift+S", "Tangkap layar & teks", "Capture screen & text"),
        fixed(cfg.plugin_clipboard, "Win+V", "Riwayat clipboard", "Clipboard history"),
        fixed(cfg.plugin_zoom, "Ctrl+1", "Coret di layar", "Draw on screen"),
        fixed(cfg.plugin_zoom, "Ctrl+2", "Perbesar layar", "Zoom the screen"),
        fixed(cfg.solo_win == "dock", "Win", "Tampilkan Dock", "Show the Dock"),
        fixed(cfg.solo_win == "app_grid", "Win", "Semua aplikasi", "All apps"),
        fixed(cfg.block_taskbar_keys, "Win+B", "Yang sedang berjalan", "What is running"),
    ].into_iter().flatten());
    let mut desk = group("desktop");
    desk.push(("Alt+1…9".into(), tr("Ke desktop 1 sampai 9", "Go to desktop 1 to 9").into()));
    desk.push(("Alt+Shift+1…9".into(), tr("Kirim jendela ke desktop", "Send window to desktop").into()));
    let mut win = group("window");
    if cfg.alt_drag {
        win.push((tr("Alt+Klik", "Alt+Click").into(), tr("Geser jendela", "Move a window").into()));
        win.push((tr("Alt+Klik kanan", "Alt+Right click").into(), tr("Ubah ukuran", "Resize a window").into()));
    }
    let launch: Vec<(String, String)> = cfg.launchers.iter().map(|l| (l.key.clone(), l.name.clone())).collect();
    let n = system.len() + desk.len() + win.len() + launch.len();
    // no taller than its longest column needs
    let need = [44.0 + system.len() as f32 * 31.0 + 6.0, 110.0 + (desk.len() + launch.len()) as f32 * 31.0, 50.0 + win.len() as f32 * 31.0].into_iter().fold(0.0f32, f32::max) + 104.0;
    let r = Rect::from_center_size(r.center(), vec2(r.width(), r.height().min(need)));
    theme::shadow(&pa, r, 18, (150.0 * a) as u8);
    pa.rect(r, CornerRadius::same(18), alpha(c.shell, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
    pa.text(r.left_top() + vec2(28.0, 30.0), Align2::LEFT_CENTER, tr("Pintasan aktif", "Active shortcuts"), semi(20.0), alpha(c.text, a));
    pa.text(r.left_top() + vec2(28.0, 51.0), Align2::LEFT_CENTER, format!("{n} {}", tr("pintasan. Ubah di Pengaturan, bagian Kontrol & Pintasan.", "shortcuts. Change them in Settings, Controls & Shortcuts.")), reg(12.0), alpha(c.sub, a));
    theme::keycap(&pa, r.right_top() + vec2(-26.0, 36.0), "Esc", c.dark);
    let w = (r.width() - 56.0 - 32.0) / 3.0;
    let cols: [Vec<(&str, u32, Vec<(String, String)>)>; 3] = [
        vec![(tr("SISTEM", "SYSTEM"), 0x1296D3, system)],
        vec![(tr("DESKTOP", "DESKTOPS"), 0x8B5CF6, desk), (tr("BUKA APLIKASI", "OPEN APPS"), 0xF59E0B, launch)],
        vec![(tr("JENDELA", "WINDOWS"), 0x10B981, win)],
    ];
    for (ci, col) in cols.into_iter().enumerate() {
        let a = nth(a, ci * 2);
        let x = r.left() + 28.0 + ci as f32 * (w + 16.0);
        let mut y = r.top() + 76.0 + (1.0 - a) * 12.0;
        let most = r.height() - 100.0;
        for (t, color, rows) in col {
            let rh = ((most - 44.0) / rows.len().max(1) as f32).min(31.0);
            let card = Rect::from_min_size(pos2(x, y), vec2(w, 44.0 + rows.len() as f32 * rh + 6.0));
            pa.rect(card, CornerRadius::same(14), alpha(c.card, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
            pa.circle_filled(card.left_top() + vec2(20.0, 23.0), 4.0, alpha(theme::hex(color), a));
            pa.text(card.left_top() + vec2(32.0, 23.0), Align2::LEFT_CENTER, t, semi(11.0), alpha(c.sub, a));
            for (i, (k, name)) in rows.iter().enumerate() {
                let yy = card.top() + 44.0 + (i as f32 + 0.5) * rh - 4.0;
                let kw = theme::chord(&pa, pos2(card.right() - 14.0, yy), k, c.dark);
                theme::text(&pa, pos2(card.left() + 16.0, yy), Align2::LEFT_CENTER, name, reg(12.0), alpha(c.text, a), w - kw - 36.0);
            }
            y = card.bottom() + 16.0;
        }
    }
    let click = ui.touch(scr, Id::new("cheat-bg"), Sense::click());
    if click.clicked() || ctx.input(|i| i.key_pressed(Key::Escape)) {
        shared::dismiss(true);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expose_never_overlaps_or_leaves_the_stage() {
        let area = Rect::from_min_size(pos2(50.0, 80.0), vec2(1200.0, 620.0));
        for n in 1..=14 {
            let sizes: Vec<Vec2> = (0..n).map(|i| vec2(500.0 + (i * 137 % 900) as f32, 300.0 + (i * 71 % 500) as f32)).collect();
            let v = expose(&sizes, area, 34.0);
            assert_eq!(v.len(), n);
            for (i, a) in v.iter().enumerate() {
                assert!(area.expand(0.5).contains_rect(*a), "{n} windows: {a:?} leaves the stage");
                for b in &v[..i] {
                    assert!(!a.shrink(0.5).intersects(*b), "{n} windows overlap");
                }
            }
        }
    }

    #[test]
    fn cards_fit_every_screen_in_order() {
        let odd = [vec2(1920.0, 1032.0), vec2(300.0, 1000.0), vec2(3800.0, 200.0), vec2(1.0, 1.0), vec2(900.0, 700.0), vec2(160.0, 28.0)];
        for px in [vec2(1280.0, 720.0), vec2(1920.0, 1080.0), vec2(3440.0, 1440.0), vec2(1080.0, 1920.0), vec2(3840.0, 2160.0)] {
            for zoom in [1.0, 1.25, 1.5, 2.0] {
                let scr = Rect::from_min_size(pos2(0.0, 0.0), px / zoom);
                for (n, same) in (1..=30).flat_map(|n| [(n, false), (n, true)]) {
                    let shapes: Vec<Vec2> = (0..n).map(|i| odd[if same { 0 } else { i * 5 % 6 }]).collect();
                    let (panel, v) = cards(&shapes, scr);
                    let say = format!("{n} windows on {px:?} at {zoom}");
                    assert_eq!(v.len(), n, "{say}");
                    assert!(scr.shrink(23.0).contains_rect(panel), "{say}: {panel:?}");
                    for (i, c) in v.iter().enumerate() {
                        assert!(panel.shrink(EDGE - 0.5).contains_rect(*c), "{say}: {c:?} leaves {panel:?}");
                        assert!(c.height() - 2.0 * PAD - LINE >= 24.0, "{say}: too small, {c:?}");
                        assert!(v[..i].iter().all(|b| !c.shrink(0.5).intersects(*b)), "{say}: overlap");
                        // like reading: to the right, or on a lower row
                        assert!(i == 0 || c.top() > v[i - 1].bottom() || c.top() == v[i - 1].top() && c.left() > v[i - 1].right(), "{say}: order");
                        let mut row = v.iter().filter(|b| b.top() == c.top());
                        let l = row.next().unwrap();
                        let r = row.last().unwrap_or(l);
                        assert!((l.left() + r.right() - 2.0 * scr.center().x).abs() < 0.1, "{say}: not centred");
                    }
                }
            }
        }
    }

    #[test]
    fn up_to_six_windows_share_one_row() {
        for scr in [vec2(1536.0, 864.0), vec2(3840.0, 2160.0), vec2(1280.0, 720.0)] {
            let rows = |n: usize| {
                let mut tops: Vec<f32> = cards(&vec![vec2(1920.0, 1032.0); n], Rect::from_min_size(pos2(0.0, 0.0), scr)).1.iter().map(|c| c.top()).collect();
                tops.dedup();
                tops.len()
            };
            assert_eq!((1..=6).map(rows).collect::<Vec<_>>(), [1; 6], "{scr:?}");
            assert_eq!(rows(12), 2, "{scr:?}");
            assert!(rows(30) > 2, "{scr:?}");
        }
    }
}
