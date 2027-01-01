//! Widgets on the desktop: small glass cards over the icons and under every app. Each one is a
//! window of its own that is drawn only when something on it changes, and not at all while an app covers it.

use crate::config::Config;
use crate::glass::{self, Skin};
use crate::motion::{self, Feel};
use crate::theme::{self, alpha, ic, mix, tr};
use crate::widgets::Touch as _;
use crate::{deeds, lyrics, platform as p, shared, sys};
use chrono::{Datelike, NaiveDate};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Vec2};
use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

pub const ALL: [&str; 5] = ["clock", "song", "habits", "days", "photo"];
/// Room for the shadow around a card, in points.
pub const PAD: f32 = 12.0;
const ROUND: f32 = 18.0;
const GAP: f32 = 16.0;
/// From the edges of the screen: at the sides and the bottom, and at the top, below the Notch.
const SIDE: f32 = 38.0;
const TOP: f32 = 58.0;

pub fn label(id: &str) -> (&'static str, &'static str) {
    match id {
        "clock" => (tr("Jam", "Clock"), tr("Jam, tanggal, dan jalan matahari", "Time, date and the way of the sun")),
        "song" => (tr("Lagu", "Song"), tr("Yang sedang diputar, dengan liriknya", "What is playing, with its words")),
        "habits" => (tr("Kebiasaan", "Habits"), tr("Centang tiap hari, lihat satu minggu", "Tick them off, see the week")),
        "days" => (tr("Hitung mundur", "Countdown"), tr("Berapa hari lagi", "How many days to go")),
        _ => (tr("Foto", "Photo"), tr("Gambarmu sendiri", "A picture of your own")),
    }
}
pub fn on(cfg: &Config, id: &str) -> bool {
    cfg.widgets.iter().any(|w| w == id)
}
pub fn turn_on(cfg: &mut Config, id: &str) {
    if ALL.contains(&id) && !on(cfg, id) {
        cfg.widgets.push(id.into());
    }
}
pub fn turn_off(cfg: &mut Config, id: &str) {
    cfg.widgets.retain(|w| w != id);
    cfg.widget_places.remove(id);
}
/// Size of a card in points.
pub fn size(cfg: &Config, id: &str, habits: usize) -> Vec2 {
    match id {
        "clock" => vec2(307.0, 189.0),
        "song" => vec2(307.0, if cfg.lyrics { 205.0 } else { 149.0 }),
        "habits" => vec2(307.0, 57.0 + 31.0 * habits.max(1) as f32),
        "days" => vec2(146.0, 170.0),
        _ => vec2(307.0, 210.0),
    }
}

// ---------------------------------------------------------------- places

/// Upper left corner of every card, in points from the corner of the screen. What the user has
/// moved stays there; the others stand in columns beside the icons of the desktop (`icons` wide).
fn arrange(cards: &[(&'static str, Vec2, Option<[i32; 2]>)], screen: Vec2, icons: f32) -> Vec<(&'static str, Rect)> {
    let inside = |r: Rect| r.translate(vec2((screen.x - 8.0 - r.right()).min(0.0), (screen.y - 8.0 - r.bottom()).min(0.0)));
    let least = |r: Rect| r.translate(vec2((8.0 - r.left()).max(0.0), (8.0 - r.top()).max(0.0)));
    let mut out: Vec<(&'static str, Rect)> = cards.iter().filter_map(|c| c.2.map(|a| (c.0, least(inside(Rect::from_min_size(pos2(a[0] as f32, a[1] as f32), c.1)))))).collect();
    let wide = 307.0;
    // (left edge, or the right edge when it is negative) of both columns
    let (main, other) = if icons <= 0.0 {
        (SIDE, -SIDE)
    } else if icons < screen.x * 0.3 {
        (-SIDE, icons + 24.0)
    } else {
        (-SIDE, -(SIDE + wide + GAP))
    };
    for (col, ids) in [(main, ["clock", "song", "habits"].as_slice()), (other, ["photo", "days"].as_slice())] {
        let mut y = TOP;
        let mut x = col;
        for c in cards.iter().filter(|c| c.2.is_none() && ids.contains(&c.0)) {
            let mut tries = 0;
            loop {
                if y + c.1.y > screen.y - 24.0 && y > TOP {
                    (x, y) = (if x >= 0.0 { x + wide + GAP } else { x - wide - GAP }, TOP); // the next column
                }
                let r = Rect::from_min_size(pos2(if x >= 0.0 { x } else { screen.x + x - c.1.x }, y), c.1);
                tries += 1;
                match out.iter().find(|o| o.1.expand(GAP - 1.0).intersects(r)) {
                    Some(o) if tries < 24 => y = o.1.bottom() + GAP,
                    _ => {
                        // no column left: wherever there is a gap, from the right
                        let fits = |q: Rect| q.left() >= icons + 8.0 && q.right() <= screen.x - 8.0 && q.bottom() <= screen.y - 8.0 && !out.iter().any(|o| o.1.expand(GAP - 1.0).intersects(q));
                        let gap = || (0..(screen.x / 8.0) as i32).flat_map(|i| (0..(screen.y / 8.0) as i32).map(move |j| (i, j))).map(|(i, j)| Rect::from_min_size(pos2(screen.x - 8.0 - c.1.x - i as f32 * 8.0, 8.0 + j as f32 * 8.0), c.1)).find(|q| fits(*q));
                        let r = if fits(r) { r } else { gap().unwrap_or_else(|| least(inside(r))) };
                        out.push((c.0, r));
                        y = r.bottom() + GAP;
                        break;
                    }
                }
            }
        }
    }
    out
}
/// Width of the icons on the desktop in pixels; -1: nobody has looked yet.
static ICONS: AtomicI32 = AtomicI32::new(-1);
/// The cards that are shown, for the window that opens them. `screen` in points.
pub fn places(cfg: &Config, screen: Vec2, k: f32) -> Vec<(&'static str, Rect)> {
    let mut l = live();
    let shown = |id: &str| on(cfg, id);
    for i in l.iter().filter(|i| !shown(i.id)) {
        crate::gone(&name(i.id));
    }
    l.retain(|i| shown(i.id));
    if cfg.widgets.is_empty() {
        return vec![];
    }
    let icons = ICONS.load(Ordering::Relaxed);
    if icons < 0 {
        drop(l);
        look_at_icons();
        return vec![];
    }
    drop(l);
    let n = deeds::all().habits().len();
    let cards: Vec<_> = ALL.into_iter().filter(|id| shown(id)).map(|id| (id, size(cfg, id, n), cfg.widget_places.get(id).copied())).collect();
    let out = arrange(&cards, screen, icons as f32 / k);
    let m = p::primary_monitor().0;
    let mut l = live();
    for (id, r) in &out {
        let r = r.expand(PAD);
        let want = p::Rect { l: m.l + (r.left() * k).round() as i32, t: m.t + (r.top() * k).round() as i32, r: m.l + (r.right() * k).round() as i32, b: m.t + (r.bottom() * k).round() as i32 };
        match l.iter_mut().find(|i| i.id == *id) {
            Some(i) if i.grab.is_some() => {}
            Some(i) => (i.want, i.card) = (want, r.shrink(PAD)),
            None => l.push(Item { id, hwnd: 0, want, card: r.shrink(PAD), covered: false, grab: None, paints: 0 }),
        }
    }
    out
}
fn look_at_icons() {
    std::thread::spawn(|| {
        let w = p::icons_wide();
        if ICONS.swap(w, Ordering::Relaxed) != w {
            crate::pulse::repaint_root();
        }
    });
}

// ---------------------------------------------------------------- the windows

struct Item {
    id: &'static str,
    hwnd: isize,
    /// where its window belongs, in pixels, and its card, in points
    want: p::Rect,
    card: Rect,
    covered: bool,
    /// the point of the window the pointer holds, in pixels
    grab: Option<(i32, i32)>,
    paints: u32,
}
static LIVE: Mutex<Vec<Item>> = Mutex::new(Vec::new());
fn live() -> MutexGuard<'static, Vec<Item>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}
fn with<R>(id: &str, f: impl FnOnce(&mut Item) -> R) -> Option<R> {
    live().iter_mut().find(|i| i.id == id).map(f)
}
pub fn name(id: &str) -> String {
    format!("widget-{id}")
}
pub fn title(id: &str) -> String {
    format!("LaneKit Widget {id}")
}
/// Something on this card has changed. Nothing is drawn while nobody can see it.
pub fn repaint(id: &str) {
    if with(id, |i| !i.covered) == Some(true) {
        crate::pulse::repaint(&name(id));
    }
}
pub fn repaint_all() {
    ALL.iter().for_each(|i| repaint(i));
}
/// The settings changed.
pub fn configure(cfg: &Config) {
    if cfg.widgets.is_empty() {
        return;
    }
    look_at_icons();
    let l: Vec<isize> = live().iter().map(|i| i.hwnd).filter(|h| *h != 0).collect();
    l.into_iter().for_each(|h| p::capture_exclude(h, !cfg.show_in_capture));
    repaint_all();
}
/// After every look at the windows: keep the cards on the desktop, and notice which can be seen.
pub fn keep(s: &[crate::wm::Win], desktop: usize) {
    let l: Vec<(&'static str, isize, p::Rect, bool)> = live().iter().filter(|i| i.hwnd != 0).map(|i| (i.id, i.hwnd, i.want, i.grab.is_some())).collect();
    for (id, hwnd, want, held) in l {
        p::on_desktop(hwnd);
        if !held && !p::window_rect(hwnd).near(&want, 2) {
            p::move_raw(hwnd, want);
        }
        let inner = p::Rect { l: want.l + 14, t: want.t + 14, r: want.r - 14, b: want.b - 14 };
        let covered = s.iter().any(|w| w.desktop == desktop && !w.minimized && w.frame.l <= inner.l && w.frame.t <= inner.t && w.frame.r >= inner.r && w.frame.b >= inner.b) && !held;
        if with(id, |i| std::mem::replace(&mut i.covered, covered)) == Some(true) && !covered {
            repaint(id);
        }
    }
}
pub fn state() -> serde_json::Value {
    live().iter().map(|i| {
        let r = p::window_rect(i.hwnd);
        serde_json::json!({"id": i.id, "hwnd": i.hwnd, "rect": [r.l, r.t, r.r, r.b], "want": [i.want.l, i.want.t, i.want.r, i.want.b], "covered": i.covered, "paints": i.paints})
    }).collect()
}

/// The nearest line of another card or of the margins, for one side of a card that is moved.
fn snap(r: Rect, others: &[Rect], screen: Vec2) -> Pos2 {
    const NEAR: f32 = 9.0;
    let pull = |v: f32, lines: Vec<f32>| lines.into_iter().map(|l| l - v).filter(|d| d.abs() <= NEAR).min_by(|a, b| a.abs().total_cmp(&b.abs())).map_or(v, |d| v + d);
    let (mut xs, mut ys) = (vec![SIDE, screen.x - SIDE - r.width(), (screen.x - r.width()) / 2.0], vec![TOP, screen.y - SIDE - r.height()]);
    for o in others {
        xs.extend([o.left(), o.right() - r.width(), o.right() + GAP, o.left() - GAP - r.width()]);
        ys.extend([o.top(), o.bottom() - r.height(), o.bottom() + GAP, o.top() - GAP - r.height()]);
    }
    let at = pos2(pull(r.left(), xs), pull(r.top(), ys));
    pos2(at.x.min(screen.x - 8.0 - r.width()).max(8.0), at.y.min(screen.y - 8.0 - r.height()).max(8.0)).round()
}
/// A card follows the pointer; where it is let go it stays, and so do the others.
fn drag(ctx: &egui::Context, id: &'static str, res: &egui::Response) {
    let k = ctx.pixels_per_point();
    if res.drag_started_by(egui::PointerButton::Primary) {
        if let Some(o) = ctx.input(|i| i.pointer.press_origin()) {
            with(id, |i| i.grab = Some(((o.x * k) as i32, (o.y * k) as i32)));
        }
    }
    let m = p::primary_monitor().0;
    let screen = vec2(m.w() as f32, m.h() as f32) / k;
    let (c, mut l) = (p::cursor_pos(), live());
    let Some((grab, hwnd, card)) = l.iter().find(|i| i.id == id).and_then(|i| Some((i.grab?, i.hwnd, i.card))) else { return };
    let others: Vec<Rect> = l.iter().filter(|i| i.id != id).map(|i| i.card).collect();
    let to = Rect::from_min_size(pos2((c.0 - grab.0 - m.l) as f32, (c.1 - grab.1 - m.t) as f32) / k + Vec2::splat(PAD), card.size());
    let at = snap(to, &others, screen);
    let i = l.iter_mut().find(|i| i.id == id).unwrap();
    i.card = Rect::from_min_size(at, card.size());
    let q = ((at - Vec2::splat(PAD)).to_vec2() * k).round();
    let (x, y) = (m.l + q.x as i32, m.t + q.y as i32);
    let want = p::Rect { l: x, t: y, r: x + i.want.w(), b: y + i.want.h() };
    let moved = want != i.want;
    i.want = want;
    let over = !res.dragged();
    if over {
        i.grab = None;
        let all: Vec<(String, [i32; 2])> = l.iter().map(|i| (i.id.to_string(), [i.card.left() as i32, i.card.top() as i32])).collect();
        std::thread::spawn(move || {
            let mut c = shared::get().cfg.clone();
            c.widget_places.extend(all);
            shared::apply(&c);
        });
    }
    drop(l);
    if moved {
        p::move_raw(hwnd, want);
    }
    if !over {
        ctx.request_repaint();
    }
}

/// One card, in its own window.
pub fn paint(ctx: &egui::Context, id: &'static str) {
    let cfg = shared::get().cfg.clone();
    let Some((hwnd, want)) = with(id, |i| (i.hwnd, i.want)) else { return };
    if hwnd == 0 {
        let slot = AtomicIsize::new(0);
        crate::adopt(&title(id), &slot, true, &cfg);
        let w = slot.load(Ordering::SeqCst);
        // a window that is used before winit has given it its size stays white and empty
        if w == 0 || (p::window_rect(w).w() - want.w()).abs() > 3 {
            return ctx.request_repaint();
        }
        with(id, |i| i.hwnd = w);
        p::on_desktop(w);
    }
    let (card, covered) = with(id, |i| { i.paints += 1; (i.card, i.covered) }).unwrap_or((Rect::ZERO, false));
    let m = p::primary_monitor().0;
    let k = ctx.pixels_per_point();
    let whole = vec2(m.w() as f32, m.h() as f32) / k;
    let mut again = None;
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let r = ctx.screen_rect().shrink(PAD);
        let res = ui.touch(r, Id::new("widget"), Sense::click_and_drag());
        drag(ctx, id, &res);
        if res.secondary_clicked() {
            crate::settings::GOTO.store(crate::settings::LOOKS as i32, Ordering::SeqCst);
            crate::wm::send(crate::wm::Action::Settings);
        }
        let pa = ui.painter().clone();
        let back = Rect::from_min_size(r.min - card.min.to_vec2(), whole);
        again = Face { ctx, k: 1.0, cfg: &cfg, s: &skin(&cfg), still: false }.draw(Some(ui), &pa, r, back, id);
    });
    if let Some(t) = again.filter(|_| !covered) {
        ctx.request_repaint_after(t);
    }
}

// ---------------------------------------------------------------- the picture

/// The glass of the widgets never has the user's picture of the panel in it.
pub fn skin(cfg: &Config) -> Skin {
    let mut c = cfg.clone();
    c.notch_pic.on = false;
    glass::skin(&c)
}
pub struct Face<'a> {
    pub ctx: &'a egui::Context,
    /// 1 on the desktop, less in Settings
    pub k: f32,
    pub cfg: &'a Config,
    pub s: &'a Skin,
    /// only a picture: nothing moves
    pub still: bool,
}
impl Face<'_> {
    fn semi(&self, s: f32) -> FontId {
        theme::semi(s * self.k)
    }
    fn reg(&self, s: f32) -> FontId {
        theme::reg(s * self.k)
    }
    fn hair(&self) -> f32 {
        1.0 / self.ctx.pixels_per_point()
    }
    /// The card `id` on `r`. `back` is where the whole desktop lies. Returns when it changes next.
    pub fn draw(&self, ui: Option<&mut egui::Ui>, pa: &Painter, r: Rect, back: Rect, id: &str) -> Option<Duration> {
        self.ground(pa, r, back);
        match id {
            "clock" => self.clock(pa, r),
            "song" => self.song(ui, pa, r),
            "habits" => self.habits(ui, pa, r),
            "days" => self.days(pa, r),
            _ => self.photo(pa, r),
        }
    }
    fn ground(&self, pa: &Painter, r: Rect, back: Rect) {
        let (s, round) = (self.s, CornerRadius::same((ROUND * self.k) as u8));
        pa.add(egui::epaint::Shadow { offset: [0, (3.0 * self.k) as i8], blur: (10.0 * self.k) as u8, spread: 0, color: Color32::from_black_alpha(if s.c.dark { 90 } else { 50 }) }.as_shape(r, round));
        let mut tint = 0.9;
        if let Some(t) = crate::wallpaper::soft(self.ctx) {
            let of = theme::cover_uv(t.size_vec2(), back);
            let at = |q: Pos2| of.min + (q - back.min) / back.size() * of.size();
            pa.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(at(r.min), at(r.max))));
            tint = crate::wallpaper::soft_ends().map_or(tint, |e| glass::need(s.base, Color32::TRANSPARENT, s.c.sub, e, if s.c.dark { 0.58 } else { 0.66 }));
        }
        pa.rect_filled(r, round, alpha(s.base, tint));
        pa.rect_stroke(r, round, Stroke::new(self.hair(), mix(s.edge, alpha(s.c.text, 0.18), 0.5)), StrokeKind::Inside);
    }

    fn clock(&self, pa: &Painter, r: Rect) -> Option<Duration> {
        let (k, c) = (self.k, self.s.c);
        let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
        let time = crate::notch::when(self.cfg).1;
        let (big, half) = time.split_once(' ').unwrap_or((&time, ""));
        let g = pa.layout_no_wrap(big.into(), self.semi(64.0), c.text);
        let end = at(18.0, 0.0).x + g.size().x;
        pa.galley(pos2(at(17.0, 0.0).x, at(0.0, 55.0).y - g.size().y / 2.0), g, c.text);
        pa.text(pos2(end + 6.0 * k, at(0.0, 74.0).y), Align2::LEFT_CENTER, half, self.semi(16.0), c.sub);
        let day = if shared::is_demo() { demo_day() } else { chrono::Local::now().date_naive() };
        theme::text(pa, at(20.0, 99.0), Align2::LEFT_CENTER, &long_day(day), self.reg(14.0), c.sub, r.width() - 40.0 * k);
        // the way of the sun from one end of the day to the other, and of the moon at night
        let sun = crate::day::now().0;
        let (mid, w, h) = (at(153.5, 166.0), 119.0 * k, 35.0 * k);
        let on = |t: f32| mid + vec2(-(std::f32::consts::PI * t).cos() * w, -(std::f32::consts::PI * t).sin() * h);
        let line = |a: f32, b: f32| (0..=40).map(|i| on(a + (b - a) * i as f32 / 40.0)).collect::<Vec<_>>();
        pa.hline(at(22.0, 0.0).x..=at(285.0, 0.0).x, mid.y, Stroke::new(1.0 * k, alpha(c.text, 0.16)));
        pa.add(egui::Shape::line(line(0.0, 1.0), Stroke::new(2.0 * k, alpha(c.text, if sun.up() { 0.22 } else { 0.14 }))));
        let light = if sun.up() { self.s.lav } else { mix(c.text, self.s.lav, 0.25) };
        pa.add(egui::Shape::line(line(0.0, sun.way.max(0.01)), Stroke::new(2.0 * k, alpha(light, 0.75))));
        let q = on(sun.way);
        pa.circle_filled(q, 11.0 * k, alpha(light, 0.22));
        pa.circle_filled(q, 5.8 * k, light);
        let s = chrono::Timelike::second(&chrono::Local::now());
        Some(Duration::from_millis((60 - s.min(59)) as u64 * 1000 + 30))
    }

    fn song(&self, mut ui: Option<&mut egui::Ui>, pa: &Painter, r: Rect) -> Option<Duration> {
        let (k, s, c) = (self.k, self.s, self.s.c);
        let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
        let m = shared::get().media.clone();
        let cover = Rect::from_min_size(at(18.0, 17.0), Vec2::splat(58.0 * k));
        let low = if self.cfg.lyrics { 0.0 } else { -56.0 };
        let Some(m) = m else {
            let down = r.height() / k / 2.0 - 46.0; // alone it stands in the middle
            let at = |x: f32, y: f32| at(x, y + down);
            let cover = cover.translate(vec2(0.0, down * k));
            pa.rect_filled(cover, 10.0 * k, s.card);
            theme::icon(pa, cover.center(), ic::MUSIC, 22.0 * k, c.sub);
            theme::text(pa, at(90.0, 37.0), Align2::LEFT_CENTER, tr("Tidak ada yang diputar", "Nothing is playing"), self.semi(14.0), c.text, 198.0 * k);
            theme::text(pa, at(90.0, 57.0), Align2::LEFT_CENTER, tr("Putar sesuatu, nanti muncul di sini", "Play something and it shows up here"), self.reg(11.0), c.sub, 198.0 * k);
            return None;
        };
        match crate::notch::cover(self.ctx, Some(&m)) {
            Some(a) => theme::image(pa, cover, a.sharp, 10.0 * k, Color32::WHITE, theme::UV),
            None => theme::art(pa, cover, "musik", 1.0),
        }
        theme::text(pa, at(90.0, 38.0), Align2::LEFT_CENTER, &m.title, self.semi(16.0), c.text, 198.0 * k);
        theme::text(pa, at(90.0, 58.0), Align2::LEFT_CENTER, &m.artist, self.reg(12.0), c.sub, 198.0 * k);
        let now = lyrics::now(&m);
        let mut next = m.playing.then_some(Duration::from_secs(1));
        if self.cfg.lyrics {
            let say = |t: &str| { theme::text(pa, at(19.0, 110.0), Align2::LEFT_CENTER, t, self.reg(12.0), c.sub, 270.0 * k); };
            match lyrics::of(&m) {
                lyrics::Words::Asked => say(tr("Mencari lirik…", "Looking for the words…")),
                lyrics::Words::Failed(_) => say(tr("Lirik belum bisa diambil", "The words cannot be reached now")),
                lyrics::Words::None => say(tr("Tidak ada lirik untuk lagu ini", "No words for this song")),
                lyrics::Words::Here(l) => {
                    let i = lyrics::line(&l, now);
                    let words = i.map_or("", |i| l[i].1.as_str());
                    // a new line comes up into its place
                    let id = Id::new(("lyric", self.still));
                    let was: usize = self.ctx.data(|d| d.get_temp(id)).unwrap_or(usize::MAX);
                    let is = i.unwrap_or(usize::MAX - 1);
                    self.ctx.data_mut(|d| d.insert_temp(id, is));
                    let jump = was != is && was != usize::MAX;
                    if jump {
                        motion::value(self.ctx, id.with("t"), 0.0, Feel::Normal, true);
                    }
                    let t = if self.still { 1.0 } else { motion::value(self.ctx, id.with("t"), 1.0, Feel::Normal, false) };
                    let mut pb = pa.clone();
                    pb.multiply_opacity(0.15 + 0.85 * t);
                    let up = (1.0 - t) * 9.0 * k;
                    let mut job = egui::text::LayoutJob::simple(words.into(), self.semi(16.0), c.text, 270.0 * k);
                    job.wrap.max_rows = 2;
                    let g = pa.layout_job(job);
                    let tall = g.rows.len() > 1;
                    if words.is_empty() {
                        theme::icon(&pb, at(27.0, 101.0), ic::MUSIC, 14.0 * k, c.sub);
                    } else {
                        pb.galley(pos2(at(19.0, 0.0).x, at(0.0, 101.0 + if tall { 11.0 } else { 0.0 }).y - g.size().y / 2.0 + up), g, c.text);
                    }
                    let then = l[i.map_or(0, |i| i + 1).min(l.len() - 1)..].iter().find(|x| !x.1.is_empty() && x.0 > now);
                    if let (Some(n), false) = (then, tall) {
                        theme::text(&pb, at(19.0, 125.0) + vec2(0.0, up), Align2::LEFT_CENTER, &n.1, self.reg(14.0), c.sub, 270.0 * k);
                    }
                    if let (true, Some(t)) = (m.playing, lyrics::next(&l, now)) {
                        next = next.map(|n| n.min(t));
                    }
                }
            }
        }
        let line = Rect::from_min_size(at(19.0, 148.0 + low), vec2(269.0, 4.0) * k);
        pa.rect_filled(line, 2.0 * k, s.track);
        if m.len > 0.0 {
            crate::control::run(pa, Rect::from_min_size(line.min, vec2((line.width() * now / m.len).max(line.height()), line.height())), [s.bar[0], s.bar[1]]);
        }
        for (x, g, key) in [(101.0, ic::PREV_ON, -1), (153.5, if m.playing { ic::PAUSE_ON } else { ic::PLAY_ON }, 0), (206.0, ic::NEXT_ON, 1)] {
            let q = Rect::from_center_size(at(x, 175.0 + low), Vec2::splat(32.0 * k));
            let mut over = 0.0;
            if let Some(ui) = ui.as_deref_mut() {
                let res = ui.touch(q, Id::new(("song", key)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                over = motion::value(self.ctx, res.id.with("over"), res.hovered() as u8 as f32, Feel::Quick, false);
                if res.clicked() {
                    std::thread::spawn(move || {
                        sys::media_key(key);
                        std::thread::sleep(Duration::from_millis(350));
                        let m = sys::media();
                        shared::get().media = m;
                        repaint("song");
                        crate::pulse::repaint(crate::NOTCH_ID);
                    });
                }
            }
            pa.circle_filled(q.center(), 15.0 * k, alpha(s.over, over));
            theme::icon(pa, q.center(), g, 15.0 * k, mix(alpha(c.text, 0.88), c.text, over));
        }
        next
    }

    fn habits(&self, mut ui: Option<&mut egui::Ui>, pa: &Painter, r: Rect) -> Option<Duration> {
        let (k, s, c) = (self.k, self.s, self.s.c);
        let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
        let en = tr("a", "b") == "b";
        let today = if shared::is_demo() { demo_day() } else { chrono::Local::now().date_naive() };
        let week = deeds::week(today, en);
        theme::text(pa, at(19.0, 28.0), Align2::LEFT_CENTER, tr("Minggu ini", "This week"), self.semi(14.0), c.text, 100.0 * k);
        let x = |i: usize| 126.0 + i as f32 * 26.0;
        for (i, d) in week.iter().enumerate() {
            let n = d.weekday().num_days_from_monday() as usize;
            pa.text(at(x(i), 28.0), Align2::CENTER_CENTER, if en { ["M", "T", "W", "T", "F", "S", "S"][n] } else { ["S", "S", "R", "K", "J", "S", "M"][n] }, if *d == today { self.semi(10.0) } else { self.reg(10.0) }, if *d == today { c.text } else { c.sub });
        }
        for (row, h) in deeds::all().habits().iter().enumerate() {
            let y = 60.0 + row as f32 * 31.0;
            theme::text(pa, at(19.0, y), Align2::LEFT_CENTER, &h.name, self.reg(12.0), c.text, 90.0 * k);
            for (i, d) in week.into_iter().enumerate() {
                let q = Rect::from_center_size(at(x(i), y), Vec2::splat(19.0 * k));
                let done = h.days.contains(&d.to_string());
                let (mut over, mut t) = (0.0, done as u8 as f32);
                if let (Some(ui), true) = (ui.as_deref_mut(), d <= today) {
                    let res = ui.touch(q.expand(3.0), Id::new(("habit", row, i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    over = motion::value(self.ctx, res.id.with("over"), res.hovered() as u8 as f32, Feel::Quick, false);
                    t = motion::value(self.ctx, res.id.with("on"), t, Feel::Quick, false);
                    if res.clicked() {
                        deeds::change(|x| x.tick(row, d));
                    }
                }
                pa.rect_filled(q, 6.0 * k, alpha(c.text, if d <= today { 0.14 + 0.12 * over } else { 0.07 }));
                if t > 0.0 {
                    pa.rect_filled(q.shrink((1.0 - t) * 6.0 * k), 6.0 * k, alpha(s.lav, t));
                }
                if d == today {
                    pa.rect_stroke(q.expand(2.5 * k), 8.0 * k, Stroke::new(1.4 * k, alpha(c.text, 0.62)), StrokeKind::Inside);
                }
            }
        }
        Some(until_midnight())
    }

    fn days(&self, pa: &Painter, r: Rect) -> Option<Duration> {
        let (k, s, c) = (self.k, self.s, self.s.c);
        let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
        let today = if shared::is_demo() { demo_day() } else { chrono::Local::now().date_naive() };
        let (name, n, part) = countdown(self.cfg, today);
        let (mid, rad) = (at(73.0, 62.0), 40.0 * k);
        pa.circle_stroke(mid, rad, Stroke::new(5.0 * k, s.track));
        let on = |t: f32| mid + Vec2::angled(std::f32::consts::TAU * t - std::f32::consts::FRAC_PI_2) * rad;
        if part > 0.004 {
            pa.add(egui::Shape::line((0..=72).map(|i| on(part * i as f32 / 72.0)).collect(), Stroke::new(5.0 * k, s.lav)));
            pa.circle_filled(on(0.0), 2.5 * k, s.lav);
            pa.circle_filled(on(part), 2.5 * k, s.lav);
        }
        pa.text(mid, Align2::CENTER_CENTER, n.abs().to_string(), self.semi(if n.abs() > 999 { 20.0 } else { 28.0 }), c.text);
        theme::text(pa, at(73.0, 127.0), Align2::CENTER_CENTER, &name, self.semi(12.0), c.text, r.width() - 20.0 * k);
        let say = match n { 0 => tr("hari ini", "today"), 1 => tr("hari lagi", "day to go"), 2.. => tr("hari lagi", "days to go"), _ => tr("hari lalu", "days ago") };
        theme::text(pa, at(73.0, 145.0), Align2::CENTER_CENTER, say, self.reg(11.0), c.sub, r.width() - 20.0 * k);
        Some(until_midnight())
    }

    fn photo(&self, pa: &Painter, r: Rect) -> Option<Duration> {
        let q = r.shrink(10.0 * self.k);
        match picture(self.ctx, self.cfg) {
            Some(t) => theme::image(pa, q, t.id(), (ROUND - 6.0) * self.k, Color32::WHITE, theme::cover_uv(t.size_vec2(), q)),
            None => {
                pa.rect_filled(q, (ROUND - 6.0) * self.k, self.s.card);
                theme::icon(pa, q.center(), ic::PICTURE, 26.0 * self.k, self.s.c.sub);
            }
        }
        None
    }
}

/// The photo that was chosen, or a painting that goes with the look. It is kept for as long as it is shown.
fn picture(ctx: &egui::Context, cfg: &Config) -> Option<TextureHandle> {
    static KEPT: Mutex<Option<(String, TextureHandle)>> = Mutex::new(None);
    let own = std::path::PathBuf::from(&cfg.photo);
    let it = if !cfg.photo.is_empty() && own.is_file() { crate::wallpaper::Item::File(own) } else { crate::wallpaper::Item::Art(crate::looks::find(&cfg.look).map_or(13, |l| l.photo)) };
    let key = format!("{it:?}");
    let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = g.as_ref().filter(|t| t.0 == key) {
        return Some(t.1.clone());
    }
    let t = crate::wallpaper::thumb(ctx, &it, 640)?;
    *g = Some((key, t.clone()));
    Some(t)
}

/// All of them on an empty desktop, for pictures.
pub fn demo(cfg: &Config, screen: Vec2) -> Vec<(&'static str, Rect)> {
    arrange(&ALL.map(|id| (id, size(cfg, id, 3), None)), screen, 0.0)
}
pub fn demo_day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
}
fn until_midnight() -> Duration {
    use chrono::Timelike;
    Duration::from_secs(86_401 - chrono::Local::now().num_seconds_from_midnight().min(86_400) as u64)
}
pub fn long_day(d: NaiveDate) -> String {
    let en = (tr("a", "b") == "b") as usize;
    format!("{}, {} {}", crate::control::LONG_DAYS[en][d.weekday().num_days_from_monday() as usize], d.day(), crate::control::MONTHS[en][d.month0() as usize])
}
/// Name, days to go (less than nothing once it is over), and how much of the wait has passed.
fn countdown(cfg: &Config, today: NaiveDate) -> (String, i64, f32) {
    let date = |s: &str| s.parse::<NaiveDate>().ok();
    let (name, from, to) = match date(&cfg.count_to) {
        Some(to) => (if cfg.count_name.trim().is_empty() { tr("Hari itu", "The day").into() } else { cfg.count_name.clone() }, date(&cfg.count_from).unwrap_or(today), to),
        None => (format!("{} {}", tr("Tahun baru", "New year"), today.year() + 1), NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap_or(today), NaiveDate::from_ymd_opt(today.year() + 1, 1, 1).unwrap_or(today)),
    };
    let (left, all) = ((to - today).num_days(), (to - from).num_days().max(1));
    (name, left, (1.0 - left as f32 / all as f32).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(moved: &[(&str, [i32; 2])]) -> Vec<(&'static str, Vec2, Option<[i32; 2]>)> {
        let c = Config { lyrics: true, ..Default::default() };
        ALL.into_iter().map(|id| (id, size(&c, id, 5), moved.iter().find(|m| m.0 == id).map(|m| m.1))).collect()
    }
    #[test]
    fn cards_never_lie_on_each_other_or_on_the_icons() {
        for screen in [vec2(1536.0, 864.0), vec2(1920.0, 1080.0), vec2(1280.0, 720.0), vec2(1366.0, 768.0), vec2(2560.0, 1440.0)] {
            for icons in [0.0, 90.0, 270.0] {
                for moved in [&[][..], &[("clock", [600, 300])], &[("song", [40, 60]), ("days", [9000, -50])]] {
                    let l = arrange(&cards(moved), screen, icons);
                    assert_eq!(l.len(), 5);
                    let all = Rect::from_min_size(Pos2::ZERO, screen);
                    for (i, a) in l.iter().enumerate() {
                        assert!(all.contains_rect(a.1), "{screen} {icons} {a:?}");
                        assert!(moved.iter().any(|m| m.0 == a.0) || a.1.left() >= icons, "{screen} {icons} {a:?} on the icons");
                        for b in &l[i + 1..] {
                            assert!(!a.1.intersects(b.1), "{screen} {icons} {moved:?}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
        let l = arrange(&cards(&[]), vec2(1536.0, 864.0), 0.0);
        let at = |id: &str| l.iter().find(|x| x.0 == id).unwrap().1;
        assert_eq!((at("clock").min, at("song").min, at("photo").right()), (pos2(38.0, 58.0), pos2(38.0, 263.0), 1498.0), "as drawn");
    }

    #[test]
    fn a_card_finds_the_lines_of_its_neighbours() {
        let (a, screen) = (Rect::from_min_size(pos2(38.0, 58.0), vec2(307.0, 189.0)), vec2(1536.0, 864.0));
        let card = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(146.0, 170.0));
        assert_eq!(snap(card(42.0, 268.0), &[a], screen), pos2(38.0, 263.0));
        assert_eq!(snap(card(365.0, 61.0), &[a], screen), pos2(361.0, 58.0));
        assert_eq!(snap(card(600.4, 400.4), &[a], screen), pos2(600.0, 400.0));
        assert_eq!(snap(card(5000.0, -80.0), &[], screen), pos2(1382.0, 8.0), "it cannot leave the screen");
    }

    #[test]
    fn days_to_go() {
        let d = |s: &str| s.parse::<NaiveDate>().unwrap();
        let c = Config { count_name: "Liburan".into(), count_from: "2026-12-01".into(), count_to: "2027-01-25".into(), ..Default::default() };
        let (n, l, t) = countdown(&c, d("2027-01-01"));
        assert!(n == "Liburan" && l == 24 && (t - 31.0 / 55.0).abs() < 1e-4);
        assert_eq!((countdown(&c, d("2027-01-25")).1, countdown(&c, d("2027-02-01")).1, countdown(&c, d("2027-02-01")).2), (0, -7, 1.0));
        let c = Config::default();
        assert_eq!((countdown(&c, d("2027-01-01")).1, countdown(&c, d("2027-12-31")).1), (365, 1));
        // nonsense in the file is no date
        assert_eq!(countdown(&Config { count_to: "besok".into(), ..Default::default() }, d("2027-12-31")).1, 1);
    }

    #[test]
    fn widgets_on_and_off() {
        let mut c = Config::default();
        assert!(c.widgets.is_empty(), "nothing until somebody asks for it");
        ALL.iter().chain(["clock", "nonsense"].iter()).for_each(|w| turn_on(&mut c, w));
        assert_eq!(c.widgets, ALL);
        c.widget_places.insert("song".into(), [1, 2]);
        turn_off(&mut c, "song");
        assert!(c.widgets.len() == 4 && c.widget_places.is_empty());
    }
}
