//! What the Dock shows above an icon: the windows of that app, live, to go to or to
//! close. The moving pictures are drawn by Windows itself (DWM thumbnails), so LaneKit
//! copies nothing and a film in a preview costs it nothing.

use crate::widgets::Touch as _;
use crate::config::Config;
use crate::motion::{Feel, Spring};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr};
use crate::wm::{self, Action, Win};
use crate::{fx, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

const PAD: f32 = 8.0;
const HEAD: f32 = 22.0;
/// The largest picture.
const PIC: Vec2 = vec2(200.0, 112.0);
/// Room above the icons.
pub const HIGH: f32 = PIC.y + HEAD + 2.0 * PAD;
/// Room beside them, for a Dock at the side.
pub const WIDE: f32 = PIC.x + 2.0 * PAD;
/// The pointer rests this long on an icon before the pictures come.
const REST: f64 = 0.32;
/// It may leave for so long on its way to them.
const GRACE: f64 = 0.16;

/// The live picture of a window, drawn by Windows into the Dock's window.
struct Live(isize);
impl Live {
    fn new(src: isize) -> Option<Self> {
        p::thumbnail(fx::DOCK.load(Ordering::Relaxed), src).map(Live)
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        p::thumbnail_end(self.0);
    }
}

#[derive(Default)]
pub struct Peek {
    /// the icon under the pointer, and since when
    over: Option<(u64, f64)>,
    /// the icon whose windows are shown
    seat: Option<u64>,
    /// when the pointer was last on the icon or the pictures
    held: f64,
    /// a click has sent it away; it comes back once the pointer has left the icon
    sent: Option<u64>,
    /// the pointer in the picture before
    last: Option<Pos2>,
    /// when it last went towards the pictures
    headed: f64,
    open: Spring,
    at: Spring,
    long: Spring,
    wins: Vec<Win>,
    live: HashMap<isize, Live>,
    old: HashMap<isize, TextureHandle>,
    /// something is held over this window, since then
    aim: Option<(isize, f64)>,
    /// and that was long enough
    pub chosen: Option<isize>,
    /// where it is, with the way to its icon
    pub zone: Option<Rect>,
    /// every window with its place
    pub cells: Vec<(isize, Rect)>,
}
/// It is made anew with the Dock's memory and never copied with something in it.
impl Clone for Peek {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// A step `d` of the pointer goes towards the pictures and not along the Dock.
fn heads(d: Vec2, dock: &str) -> bool {
    let (up, along) = match dock { "left" => (d.x, d.y), "right" => (-d.x, d.y), _ => (-d.y, d.x) };
    up > 0.5 && up > along.abs() * 0.3
}
/// The size of a picture with the shape of the window, `k` times the usual.
fn size(w: &Win, k: f32) -> Vec2 {
    let (a, b) = (w.frame.w().max(1) as f32, w.frame.h().max(1) as f32);
    let s = (PIC.x / a).min(PIC.y / b) * k;
    vec2((a * s).max(76.0 * k), (b * s).max(40.0 * k))
}
/// The cells for `wins` from 0 on, along the Dock, and their length. They get smaller when there is no room.
fn cells(wins: &[Win], side: bool, room: f32) -> (Vec<(f32, Vec2)>, f32) {
    let lay = |k: f32| {
        let mut x = PAD;
        let l: Vec<(f32, Vec2)> = wins.iter().map(|w| {
            let s = size(w, k);
            let at = x;
            x += PAD + if side { s.y + HEAD } else { s.x };
            (at, s)
        }).collect();
        (l, x)
    };
    let mut k = 1.0;
    while lay(k).1 > room && k > 0.3 {
        k -= 0.05;
    }
    lay(k)
}

impl Peek {
    pub fn shown(&self) -> bool {
        self.open.x > 0.01
    }
    pub fn moves(&self) -> bool {
        self.shown() && !(self.open.still(1.0) && self.at.v == 0.0 && self.long.v == 0.0)
    }
    /// The icon whose windows are shown.
    pub fn seat(&self) -> Option<u64> {
        self.seat
    }
    pub fn leave(&mut self) {
        self.sent = self.seat.or(self.over.map(|o| o.0));
        self.seat = None;
    }
    /// `over`: the icon under the pointer with its windows and its middle along the Dock.
    /// Returns true while it is to be seen.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, cfg: &Config, over: Option<(u64, &[Win])>, middle: impl Fn(u64) -> Option<(f32, Vec<Win>)>, ptr: Option<Pos2>, bar: Rect, gap: f32, now: f64, dt: f32, demo: bool, carry: bool) {
        let c = pal();
        let scr = ctx.screen_rect();
        let side = cfg.dock_position != "bottom";
        // `ptr` is asked from Windows: egui hears nothing while the Dock lets clicks through
        let was = self.seat.zip(self.zone);
        let inside = self.zone.is_some_and(|z| ptr.is_some_and(|q| z.contains(q)));
        // ---- which icon
        match over {
            Some((id, _)) if self.over.is_none_or(|o| o.0 != id) => self.over = Some((id, now)),
            None => self.over = None,
            _ => {}
        }
        if self.sent.is_some() && self.over.map(|o| o.0) != self.sent {
            self.sent = None;
        }
        let ready = over.filter(|o| !o.1.is_empty() && self.sent != Some(o.0));
        // on the way to a picture at the side the pointer crosses the icons beside its own
        if self.last.zip(ptr).is_some_and(|(a, b)| heads(b - a, &cfg.dock_position)) {
            self.headed = now;
        }
        self.last = ptr;
        // a hand is not even: a picture or two without a step still belong to the way
        if self.seat.is_some() && over.is_some_and(|o| self.seat != Some(o.0)) && now - self.headed < 0.09 {
            self.held = now;
            ctx.request_repaint();
        } else if let Some((id, _)) = ready {
            let since = self.over.map_or(now, |o| o.1);
            // the first time it waits, then it goes along at once
            if self.seat.is_some() || now - since >= REST || demo {
                if self.seat.is_none() {
                    self.at = Spring::default();
                }
                self.seat = Some(id);
                self.held = now;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(REST - (now - since)));
            }
        } else if inside && self.seat.is_some() {
            self.held = now;
        } else if self.seat.is_some() {
            if now - self.held > GRACE || over.is_some() {
                self.seat = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
        }
        // ---- what is in it
        let found = self.seat.and_then(&middle).filter(|f| !f.1.is_empty());
        if self.seat.is_some() && found.is_none() {
            self.seat = None;
        }
        let goal = self.seat.is_some() as u8 as f32;
        if demo { self.open = Spring::at(goal) } else { self.open.go(goal, Feel::Quick, dt) }
        if !self.shown() {
            self.live.clear();
            self.old.clear();
            self.wins.clear();
            self.zone = None;
            self.cells.clear();
            return;
        }
        let room = if side { scr.height() } else { scr.width() } - 12.0;
        if let Some((mid, wins)) = found {
            self.wins = wins;
            let long = cells(&self.wins, side, room).1;
            let at = mid.clamp(long / 2.0 + 6.0, (room + 6.0 - long / 2.0).max(long / 2.0 + 6.0));
            if self.at == Spring::default() || demo {
                (self.at, self.long) = (Spring::at(at), Spring::at(long));
            } else {
                self.at.go(at, Feel::Quick, dt);
                self.long.go(long, Feel::Quick, dt);
                for (s, g) in [(&mut self.at, at), (&mut self.long, long)] {
                    if (s.x - g).abs() < 0.2 && s.v.abs() < 4.0 {
                        *s = Spring::at(g);
                    }
                }
            }
        }
        let (list, long) = cells(&self.wins, side, room);
        let deep = list.iter().map(|x| if side { x.1.x } else { x.1.y + HEAD }).fold(0.0, f32::max) + 2.0 * PAD;
        let o = self.open.x.clamp(0.0, 1.0);
        let off = gap - 7.0 * (1.0 - o);
        let from = self.at.x - self.long.x / 2.0;
        let r = match cfg.dock_position.as_str() {
            "left" => Rect::from_min_size(pos2(bar.right() + off, scr.top() + from), vec2(deep, self.long.x)),
            "right" => Rect::from_min_size(pos2(bar.left() - off - deep, scr.top() + from), vec2(deep, self.long.x)),
            _ => Rect::from_min_size(pos2(scr.left() + from, bar.top() - off - deep), vec2(self.long.x, deep)),
        };
        // the pointer may cross the gap between the icon and the pictures
        self.zone = self.seat.map(|_| match cfg.dock_position.as_str() {
            "left" => Rect::from_min_max(pos2(bar.right(), r.top()), r.max),
            "right" => Rect::from_min_max(r.min, pos2(bar.left(), r.bottom())),
            _ => Rect::from_min_max(r.min, pos2(r.right(), bar.top())),
        }.expand(3.0));
        // one was closed and the row got shorter under the pointer: it stays until the pointer goes
        if let (Some((seat, old)), Some(new), Some(q)) = (was, self.zone, ptr) {
            if self.seat == Some(seat) && old.contains(q) && !new.contains(q) {
                self.zone = Some(old);
            }
        }
        let mut pa = ui.painter().clone();
        pa.set_opacity(o);
        pa.rect(r, 14.0, c.shell, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
        if cfg.daylight_shell {
            crate::glow::above(&pa, r, 14.0, crate::glow::Lie::of(crate::day::rim()));
        }
        let pa = pa.with_clip_rect(r);
        let ppp = ctx.pixels_per_point();
        // while its length changes everything stays in the middle
        let slip = (self.long.x - long) / 2.0;
        let mut gone = false;
        let wins = self.wins.clone();
        self.cells.clear();
        let mut aim = None;
        for (w, (at, s)) in wins.iter().zip(&list) {
            let cell = if side { Rect::from_min_size(r.min + vec2(PAD, at + slip), vec2(deep - 2.0 * PAD, s.y + HEAD)) } else { Rect::from_min_size(r.min + vec2(at + slip, PAD), vec2(s.x, deep - 2.0 * PAD)) };
            let res = ui.touch(cell.expand(PAD / 2.0), Id::new(("peek", w.hwnd)), Sense::click());
            // egui hears nothing of a pointer that carries something
            let held = carry && ptr.is_some_and(|q| cell.expand(PAD / 2.0).contains(q));
            let over = !demo && !carry && res.contains_pointer() || held || demo && w.hwnd == wins[0].hwnd;
            self.cells.push((w.hwnd, cell));
            if over {
                pa.rect_filled(cell.expand(4.0), 10.0, c.raised);
            }
            let x = Rect::from_center_size(pos2(cell.right() - 9.0, cell.top() + 8.5), Vec2::splat(18.0));
            theme::text(&pa, pos2(cell.left() + 3.0, cell.top() + 8.5), Align2::LEFT_CENTER, &w.title, semi(11.0), c.text, cell.width() - if over { 26.0 } else { 6.0 });
            let q = Rect::from_center_size(pos2(cell.center().x, cell.top() + HEAD + (cell.height() - HEAD) / 2.0), *s);
            self.picture(ctx, &pa, w, q, o, ppp, demo);
            if held {
                let since = self.aim.filter(|a| a.0 == w.hwnd).map_or(now, |a| a.1);
                aim = Some((w.hwnd, since));
                let t = ((now - since) / crate::drops::HOLD).min(1.0) as f32;
                pa.rect_filled(Rect::from_min_size(pos2(cell.left(), cell.bottom() + 1.0), vec2(cell.width() * t, 2.0)), 1.0, c.accent);
                if t >= 1.0 {
                    self.chosen = Some(w.hwnd);
                    gone = true;
                }
                ctx.request_repaint();
                continue;
            }
            if over {
                let res = ui.touch(x.expand(2.0), Id::new(("peek-close", w.hwnd)), Sense::click());
                let on = res.hovered() || demo;
                pa.circle_filled(x.center(), 8.5, if on { theme::RED } else { c.off });
                theme::icon(&pa, x.center(), ic::CLOSE, 8.0, Color32::WHITE);
                if res.on_hover_text(tr("Tutup jendela ini", "Close this window")).clicked() {
                    wm::send(Action::Close(w.hwnd));
                    continue;
                }
            }
            if res.clicked() {
                wm::send(Action::Focus(w.hwnd));
                gone = true;
            } else if res.middle_clicked() {
                wm::send(Action::Close(w.hwnd));
            }
        }
        self.aim = aim;
        self.live.retain(|h, _| wins.iter().any(|w| w.hwnd == *h));
        if gone {
            self.leave();
        }
    }
    fn picture(&mut self, ctx: &egui::Context, pa: &egui::Painter, w: &Win, q: Rect, o: f32, ppp: f32, demo: bool) {
        let c = pal();
        // a hidden or minimised window has nothing live to show: then its last picture
        let real = !demo && !w.minimized && p::is_visible(w.hwnd);
        if real && !self.live.contains_key(&w.hwnd) {
            self.live.extend(Live::new(w.hwnd).map(|l| (w.hwnd, l)));
        }
        if !real {
            self.live.remove(&w.hwnd);
        }
        if let Some(l) = self.live.get(&w.hwnd) {
            pa.rect_filled(q, 6.0, c.shell_card);
            let px = |r: Rect| p::Rect { l: (r.left() * ppp).round() as i32, t: (r.top() * ppp).round() as i32, r: (r.right() * ppp).round() as i32, b: (r.bottom() * ppp).round() as i32 };
            p::thumbnail_at(l.0, px(q), (o * 255.0) as u8);
            return;
        }
        if !self.old.contains_key(&w.hwnd) {
            if let Some((i, _)) = fx::shot(w.hwnd) {
                self.old.insert(w.hwnd, ctx.load_texture("peek", fx::shrink(&i, 500), theme::SMOOTH));
            }
        }
        match self.old.get(&w.hwnd) {
            Some(t) => { pa.add(egui::epaint::RectShape::filled(q, CornerRadius::same(6), Color32::WHITE.gamma_multiply(if w.minimized { 0.72 } else { 1.0 })).with_texture(t.id(), theme::cover_uv(t.size_vec2(), q))); }
            None => {
                pa.rect_filled(q, 6.0, c.shell_card);
                crate::overlay::win_icon(ctx, pa, Rect::from_center_size(q.center(), Vec2::splat(34.0_f32.min(q.height() * 0.6))), &w.icon, &w.title, 1.0);
            }
        }
        if w.minimized {
            let g = pa.layout_no_wrap(tr("Diperkecil", "Minimised").into(), reg(10.0), c.text);
            let b = Rect::from_center_size(pos2(q.center().x, q.bottom() - 13.0), g.size() + vec2(12.0, 5.0));
            pa.rect_filled(b, 6.0, alpha(c.shell, 0.86));
            pa.galley(b.min + vec2(6.0, 2.5), g, c.text);
        }
    }
}
/// Is the pointer on the way from the icon at `k` to the pictures?
pub fn holds(zone: Option<Rect>, q: Option<Pos2>) -> bool {
    zone.zip(q).is_some_and(|(z, q)| z.contains(q))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(h: isize, w: i32, t: i32) -> Win {
        Win { hwnd: h, title: "a".into(), exe: "a.exe".into(), icon: "a".into(), desktop: 0, minimized: false, frame: p::Rect { l: 0, t: 0, r: w, b: t } }
    }

    #[test]
    fn only_a_way_along_the_dock_changes_the_icon() {
        for (d, dock, is) in [((9.0, -7.0), "bottom", true), ((9.0, 0.0), "bottom", false), ((9.0, -1.0), "bottom", false), ((0.0, 0.0), "bottom", false), ((2.0, 8.0), "bottom", false), ((7.0, 9.0), "left", true), ((-7.0, 9.0), "left", false), ((-7.0, 9.0), "right", true), ((0.0, 9.0), "right", false)] {
            assert_eq!(heads(d.into(), dock), is, "{d:?} {dock}");
        }
    }
    #[test]
    fn pictures_keep_their_shape_and_all_fit() {
        for n in [1, 2, 5, 9, 16] {
            let wins: Vec<Win> = (0..n).map(|i| win(i + 1, [1920, 700, 1200][i as usize % 3], [1080, 900, 400][i as usize % 3])).collect();
            for (side, room) in [(false, 1536.0), (true, 864.0)] {
                let (l, long) = cells(&wins, side, room);
                assert!(l.len() == wins.len() && (long <= room || n > 9), "{n} {side}: {long}");
                assert!(l.windows(2).all(|p| p[1].0 >= p[0].0 + if side { p[0].1.y + HEAD } else { p[0].1.x }), "none lies on another");
                assert!(l.iter().all(|x| x.1.x <= PIC.x + 0.1 && x.1.y <= PIC.y + 0.1));
            }
        }
        let s = size(&win(1, 1920, 1080), 1.0);
        assert!((s.x / s.y - 16.0 / 9.0).abs() < 0.02);
    }
}
