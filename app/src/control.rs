//! The Control Center: tiles and sliders the user arranges in the panel itself,
//! pages that grow out of the tile they belong to, the song, the shelf and the
//! notifications.

use crate::config::Config;
use crate::motion::{self, Feel, Spring};
use crate::shared::{self, Stats};
use crate::sound::{self, Output, Voice};
use crate::sys::{self, Media};
use crate::theme::{self, alpha, ic, mix, pal, reg, semi, tr};
use crate::wm::{self, Action};
use crate::platform as p;
use egui::{emath::TSTransform, pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const W: f32 = 396.0;
/// width of the notification side, height of the song card
pub const SIDE: f32 = 316.0;
pub const MUSIC: f32 = 136.0;
const HEAD: f32 = 66.0;
/// The header, and under it the room for a picture that lies on top of the panel.
pub fn head(cfg: &Config) -> f32 {
    HEAD + if cfg.notch_pic.layout != "full" && crate::pic::any(&cfg.notch_pic) { 86.0 } else { 0.0 }
}
const PAD: f32 = 15.0;
const CELL: f32 = 50.0;
const GAP: f32 = 9.0;
/// columns of the grid
const COLS: usize = 4;

/// What it starts with. A number is how many of the four columns it takes.
pub const DEFAULT: [&str; 18] = ["wifi:2", "bluetooth:2", "power:2", "awake:2", "volume:4", "brightness:4", "capture:1", "clipboard:1", "files:1", "quiet:1", "dark:1", "wallpaper:1", "apps:1", "mission:1", "timer:1", "mic:1", "game:1", "search:1"];
/// Everything there is, in the order it is offered.
const ALL: [&str; 23] = ["wifi", "bluetooth", "power", "awake", "volume", "brightness", "capture", "clipboard", "files", "quiet", "dark", "wallpaper", "apps", "mission", "timer", "mic", "game", "search", "cheat", "draw", "running", "lock", "run"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page { Sound, Mode, Timer, Off }

#[derive(Clone, Default)]
struct State {
    page: Option<Page>,
    /// the page that is on its way out, and where pages grow from
    last: Option<Page>,
    from: Option<Rect>,
    edit: bool,
    /// the order while it is being edited
    list: Vec<String>,
    /// what is carried, and where it was taken
    drag: Option<(String, Vec2)>,
    scroll: f32,
    minutes: u32,
    /// restart (3) or shut down (4) was pressed once
    sure: u8,
    /// a place in the song the user is dragging to
    seek: Option<f32>,
    spots: Vec<(String, p::Rect)>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static SOUND: Mutex<(Vec<Output>, Vec<Voice>)> = Mutex::new((Vec::new(), Vec::new()));

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(Default::default))
}
/// The panel opens on its first page.
pub fn fresh() {
    with(|s| *s = State { minutes: 25, spots: std::mem::take(&mut s.spots), ..Default::default() });
}
/// Open it ready to be arranged.
pub fn arrange() {
    if !shared::get().panel {
        crate::pulse::open_panel(false);
    }
    let list = shared::get().cfg.cc_items.clone();
    with(|s| { s.edit = true; s.list = list; s.page = None; });
    crate::pulse::repaint(crate::NOTCH_ID);
}
pub fn editing() -> bool {
    with(|s| s.edit)
}
pub fn page_name() -> Option<String> {
    with(|s| s.page.map(|p| format!("{p:?}")))
}
/// Where everything is on the screen, for the tests.
pub fn spots() -> serde_json::Value {
    with(|s| s.spots.iter().map(|(n, r)| (n.clone(), serde_json::json!([r.l, r.t, r.r, r.b]))).collect::<serde_json::Map<_, _>>()).into()
}
pub fn demo(view: &str) {
    fresh();
    let list = shared::get().cfg.cc_items.clone();
    with(|s| {
        s.edit = view == "edit";
        s.list = list;
        s.page = match view { "sound" => Some(Page::Sound), "timer" => Some(Page::Timer), "mode" => Some(Page::Mode), "off" => Some(Page::Off), _ => None };
        s.last = s.page;
    });
    let o = |n: &str, on| Output { id: n.into(), name: n.into(), on };
    let v = |n: &str, e: &str, volume, playing| Voice { path: e.into(), name: n.into(), volume, muted: false, playing };
    *SOUND.lock().unwrap() = (vec![o("Speakers", true), o("Headphones", false)], vec![v("Ember Music", "demo:e", 80, true), v("Raven Browser", "demo:r", 45, true), v("Comet Chat", "demo:c", 100, false), v(tr("Suara Windows", "Windows sounds"), "", 60, false)]);
}
fn load_sound() {
    std::thread::spawn(|| {
        let l = (sound::outputs(), sound::voices());
        *SOUND.lock().unwrap() = l;
        crate::pulse::repaint(crate::NOTCH_ID);
    });
}

fn split(s: &str) -> (&str, usize) {
    let (n, w) = s.split_once(':').unwrap_or((s, "1"));
    (n, w.parse().unwrap_or(1).clamp(1, COLS))
}
/// How wide a thing may be.
fn sizes(id: &str) -> [usize; 2] {
    if matches!(id, "volume" | "brightness") { [2, 4] } else { [1, 2] }
}
/// Row and column of each item, filled like text.
fn flow(items: &[(&str, usize)]) -> (Vec<(usize, usize)>, usize) {
    let (mut r, mut c) = (0, 0);
    let v = items.iter().map(|(_, w)| {
        if c + w > COLS {
            (r, c) = (r + 1, 0);
        }
        let at = (r, c);
        c += w;
        at
    }).collect();
    (v, if items.is_empty() { 0 } else { r + 1 })
}
fn cell(at: (usize, usize), w: usize) -> Rect {
    let one = (W - 2.0 * PAD - (COLS - 1) as f32 * GAP) / COLS as f32;
    Rect::from_min_size(pos2(PAD + at.1 as f32 * (one + GAP), at.0 as f32 * (CELL + GAP)), vec2(w as f32 * one + (w - 1) as f32 * GAP, CELL))
}
/// Where a carried tile belongs: the place in the list that brings it closest to
/// where it is held. `rest` is the list without it. The place it has now wins a tie.
fn place(rest: &[(&str, usize)], me: (&str, usize), held: egui::Pos2, now: usize) -> usize {
    let far = |n: usize| {
        let mut l = rest.to_vec();
        l.insert(n, me);
        cell(flow(&l).0[n], me.1).center().distance(held)
    };
    let here = far(now.min(rest.len())) - 6.0;
    (0..=rest.len()).map(|n| (n, far(n))).filter(|(_, d)| *d < here).min_by(|a, b| a.1.total_cmp(&b.1)).map_or(now, |b| b.0)
}
fn rows_high(n: usize) -> f32 {
    (n as f32 * (CELL + GAP) - GAP).max(0.0)
}
fn unused(list: &[String]) -> Vec<&'static str> {
    ALL.into_iter().filter(|a| !list.iter().any(|l| split(l).0 == *a)).collect()
}

/// How high the panel wants to be.
pub fn tall(cfg: &Config) -> f32 {
    let (page, edit, list) = with(|s| (s.page, s.edit, s.list.clone()));
    let list = if edit { list } else { cfg.cc_items.clone() };
    let body = match page {
        Some(Page::Sound) => {
            let g = SOUND.lock().unwrap();
            44.0 + 47.0 + g.0.len().min(4) as f32 * 42.0 + if g.1.is_empty() { 0.0 } else { 28.0 + g.1.len().min(6) as f32 * 46.0 }
        }
        Some(Page::Mode) => 44.0 + 3.0 * 55.0,
        Some(Page::Timer) => 44.0 + 3.0 * 47.0,
        Some(Page::Off) => 44.0 + 2.0 * (CELL + GAP),
        None => rows_high(flow(&list.iter().map(|l| split(l)).collect::<Vec<_>>()).1) + if edit { 34.0 + rows_high(unused(&list).len().div_ceil(COLS)) + 50.0 } else { 0.0 },
    };
    (head(cfg) + body + PAD).max(230.0)
}
pub type Acts = Vec<Box<dyn FnOnce() + Send>>;

struct Look {
    glyph: &'static str,
    name: &'static str,
    sub: String,
    on: bool,
    can: bool,
    /// it has something behind it
    more: bool,
}

/// What the bar shows too: where it stands there (left end, middle). It travels from
/// there to its place in the header.
#[derive(Clone, Copy, Default)]
pub struct Carried {
    pub day: Option<Pos2>,
    pub time: Option<Pos2>,
    pub battery: Option<Pos2>,
    /// how far these items are on their way to the header, and their strength
    pub t: f32,
    pub a: f32,
}
/// The share of its way a travelling item has made: quick out of the bar, soft into the header.
fn way(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}
/// The time stands to the right of the date in the bar and above it in the header. It
/// gives up that distance (`gap`) late, when the date is already below it.
fn time_path(from: Pos2, to: Pos2, gap: f32, t: f32) -> Pos2 {
    (from - vec2(gap, 0.0)).lerp(to, way(t)) + vec2(gap * (1.0 - t * t), 0.0)
}
/// The battery, as a box. With `dip` it passes below the time and the date.
fn battery_path(from: Rect, to: Rect, dip: bool, t: f32) -> Rect {
    let e = way(t);
    let d = if dip { vec2(0.0, 104.0 * e * (1.0 - e)) } else { Vec2::ZERO };
    Rect::from_min_max(from.min.lerp(to.min, e) + d, from.max.lerp(to.max, e) + d)
}
/// The letters of a line that is `e` of the way from the bar to the font `f`, and their scale.
/// They are those of one end, scaled: a new size for every picture would fill the font texture.
fn letters(f: &FontId, e: f32) -> (FontId, f32) {
    let size = egui::lerp(crate::notch::TEXT..=f.size, e);
    let f = if e < 0.15 { semi(crate::notch::TEXT) } else { f.clone() };
    let k = size / f.size;
    (f, k)
}
/// Draw such a line.
fn grown(pa: &Painter, at: Pos2, a: Align2, s: &str, f: FontId, e: f32, c: Color32) {
    if e >= 1.0 {
        theme::text(pa, at, a, s, f, c, 110.0);
        return;
    }
    let (f, k) = letters(&f, e);
    let g = pa.layout_no_wrap(s.into(), f, c);
    let r = a.anchor_size(at, g.size() * k);
    let mut line = egui::Shape::from(egui::epaint::TextShape::new(r.min, g, c));
    line.transform(TSTransform::new(r.min.to_vec2() * (1.0 - k), k));
    pa.add(line);
}

/// Air between the battery and what it pushes out of the bar.
const AIR: f32 = 4.0;
/// Date, time and charge as the header writes them; no charge without a battery.
pub type Say = [String; 3];
pub fn say(cfg: &Config, st: &Stats) -> Say {
    let (day, time) = crate::notch::when(cfg);
    [day, time, st.battery.map_or(String::new(), |b| format!("{}%", b.0))]
}
/// Where date, time and battery are at one moment.
pub struct Places {
    pub day: Rect,
    pub time: Rect,
    pub battery: Rect,
    /// left end of the battery in the bar
    start: f32,
    /// right end of what travels
    end: f32,
}
impl Places {
    /// How far to the right `q`, an item of the bar, may be seen. The battery pushes away
    /// what it started to the right of.
    pub fn sweep(&self, q: Rect) -> f32 {
        if q.right() <= self.start - AIR { self.battery.left() - AIR } else { f32::INFINITY }
    }
    /// What the travelling items leave of the surface for the buttons.
    fn room(&self, mut surface: Rect) -> Rect {
        surface.min.x = surface.min.x.max(self.end + 6.0);
        surface
    }
}
impl Carried {
    /// The one place that says where they are when they are `t` of the way into the panel `r`.
    pub fn places(&self, pa: &Painter, [day, time, charge]: &Say, r: Rect, t: f32) -> Places {
        use crate::notch::wide;
        let (x0, y) = (r.left() + PAD + 2.0, r.top() + 33.0);
        let mut end = f32::NEG_INFINITY;
        let mut line = |from: Option<Pos2>, at: Pos2, s: &str, f: FontId| {
            let (g, k) = letters(&f, if from.is_some() { way(t) } else { 1.0 });
            let size = vec2((wide(pa, s, &g) * k).min(110.0), g.size * k);
            if from.is_some() {
                end = end.max(at.x + size.x);
            }
            Rect::from_min_size(at - vec2(0.0, size.y / 2.0), size)
        };
        // an item that is not in the bar is in its place at once
        let to = pos2(x0, y + 11.0);
        let day_at = line(self.day, self.day.map_or(to, |p| p.lerp(to, way(t))), day, reg(11.0));
        let to = pos2(x0, y - 7.0);
        let time_at = line(self.time, self.time.map_or(to, |p| time_path(p, to, p.x - self.day.unwrap_or(p).x, t)), time, semi(20.0));
        let left = x0 + wide(pa, time, &semi(20.0)).max(wide(pa, day, &reg(11.0))).min(110.0) + 12.0;
        let to = Rect::from_min_size(pos2(left, y - 11.0), vec2(56.0, 22.0));
        let (mut battery, mut start) = (to, f32::NEG_INFINITY);
        if let Some(b) = self.battery {
            // the same box around the battery in the bar, so its parts keep their places in it
            let from = Rect::from_min_max(b - vec2(3.0, 11.0), b + vec2(35.0 + wide(pa, charge, &semi(crate::notch::TEXT)), 11.0));
            let dip = b.x < self.time.map_or(to.left(), |t| t.x.max(to.left()));
            battery = battery_path(from, to, dip, t);
            // it keeps clear of the time, which is wider on its way than at the end
            if !dip {
                battery = battery.translate(vec2((end + 8.0 - battery.left()).clamp(0.0, 40.0), 0.0));
            }
            start = from.left();
            end = end.max(battery.right());
        }
        Places { day: day_at, time: time_at, battery, start, end }
    }
    /// Would `q`, an item of the bar, lie on something of the panel `r` when it is `o` open?
    /// On the way `back` it is not clipped, and nothing may be left where it comes in.
    #[allow(clippy::too_many_arguments)]
    pub fn touches(&self, at: &Places, charge: bool, q: Rect, r: Rect, surface: Rect, bell: bool, o: f32, back: bool) -> bool {
        use crate::notch::{travel, DARK, EARLY};
        let q = if back { q } else { Rect::from_min_max(q.min, pos2(q.right().min(at.sweep(q)), q.bottom())) };
        if q.width() <= 0.0 {
            return false;
        }
        // a line that does not travel comes in where it stands: until then one fades into the other
        let there = |from: Option<Pos2>| from.is_some() || if back { o > EARLY } else { o >= 0.12 };
        let seen = |b: Rect, room: Rect| if back { o > DARK && strength(b, room, o) > 0.0 } else { strength(b, room, o) > 0.5 };
        let room = at.room(surface);
        there(self.day) && at.day.intersects(q)
            || there(self.time) && at.time.intersects(q)
            // the box of the battery is higher than what is seen of it in the bar
            || charge && there(self.battery) && at.battery.shrink2(vec2(0.0, 3.0 * (1.0 - travel(o, back as u8 as f32)))).intersects(q)
            || (0..3 + bell as usize).map(|i| button(knob(r, i))).any(|b| seen(b, room) && b.intersects(q))
            || q.bottom() > r.top() + HEAD - 4.0
    }
}
/// The middle of the `i`-th round button of the header, from the right.
fn knob(r: Rect, i: usize) -> Pos2 {
    pos2(r.right() - PAD - 14.0 - i as f32 * 34.4, r.top() + 33.0)
}
fn button(at: Pos2) -> Rect {
    Rect::from_center_size(at, Vec2::splat(30.0))
}
/// How strong a round button is: it fades as a whole, before an edge of its room could cut it.
fn strength(q: Rect, room: Rect, t: f32) -> f32 {
    let low = (room.bottom() - q.bottom()) / 40.0;
    let sides = ((q.left() - room.left()) / 24.0).min((room.right() - q.right()) / 8.0);
    low.min(sides).min((t - 0.04) / 0.12).clamp(0.0, 1.0)
}

/// Everything the open Control Center needs to draw itself.
#[derive(Clone, Copy)]
pub struct Panel<'a> {
    pub ctx: &'a egui::Context,
    pub a: f32,
    /// how far it is open
    pub o: f32,
    pub bar: Carried,
    /// the strength of the lines in the header that the bar does not have
    pub lines: f32,
    pub say: &'a Say,
    /// what there is of the panel by now
    pub surface: Rect,
    /// it has only just begun to open: everything starts in its place
    pub fresh: bool,
    pub cfg: &'a Config,
    pub shelf: &'a [std::path::PathBuf],
    pub st: &'a Stats,
    /// it takes clicks
    pub live: bool,
    /// how solid the buttons are: less than 1 when a picture lies behind everything
    pub glass: f32,
    pub off: Vec2,
}

impl Panel<'_> {
    fn faded(&self, pa: &Painter, a: f32) -> Painter {
        let mut p = pa.clone();
        p.multiply_opacity(a);
        p
    }
    fn spot(&self, name: &str, r: Rect) {
        let k = self.ctx.pixels_per_point();
        let r = r.translate(self.off);
        with(|s| s.spots.push((name.into(), p::Rect { l: (r.left() * k) as i32, t: (r.top() * k) as i32, r: (r.right() * k) as i32, b: (r.bottom() * k) as i32 })));
    }
    fn ease(&self, id: Id, on: bool) -> f32 {
        motion::value(self.ctx, id, on as u8 as f32, Feel::Quick, false)
    }
    /// The light of a button. While the panel opens the state behind it may still arrive:
    /// that is no change to look at, unless the pointer is there and made it.
    fn light(&self, res: &Response, key: &str, on: bool) -> f32 {
        motion::value(self.ctx, res.id.with(key), on as u8 as f32, Feel::Quick, self.o < 1.0 && !res.hovered())
    }

    /// The surface of a button. It lights up softly and gives way under the finger.
    fn surface(&self, pa: &Painter, q: Rect, radius: u8, lit: bool, res: &Response) -> (Rect, f32) {
        let c = pal();
        let on = self.light(res, "lit", lit);
        let over = self.ease(res.id.with("over"), res.hovered());
        let down = self.ease(res.id.with("down"), res.is_pointer_button_down_on());
        let q = q.shrink(2.2 * down);
        let see = egui::lerp(self.glass..=self.glass.max(0.92), on);
        pa.rect_filled(q, CornerRadius::same(radius), alpha(mix(mix(c.shell_card, c.raised, over), mix(c.fill, Color32::WHITE, over * 0.08), on), see));
        if on < 1.0 {
            pa.rect_stroke(q, CornerRadius::same(radius), Stroke::new(1.0_f32, alpha(c.border, 0.8 * (1.0 - on))), egui::StrokeKind::Inside);
        }
        (q, on)
    }

    /// A round button in the header.
    fn round(&self, ui: &mut egui::Ui, pa: &Painter, at: egui::Pos2, glyph: &str, fill: Option<Color32>, key: &str, tip: &str) -> bool {
        let c = pal();
        let r = button(at);
        self.spot(key, r);
        let k = strength(r, self.surface, self.o);
        let res = ui.interact(r, Id::new(("round", key)), if k * self.a < 0.5 { Sense::hover() } else { Sense::click() });
        // the clip of the panel is narrower than its surface while it grows
        let pa = &self.faded(pa, k).with_clip_rect(self.surface);
        let (over, down) = (self.ease(res.id.with("over"), res.hovered()), self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
        pa.circle(at, 14.0 - 1.4 * down, fill.unwrap_or(mix(c.shell_card, c.raised, over)), Stroke::new(1.0_f32, alpha(c.border, 0.8)));
        theme::icon(pa, at, glyph, 13.0, if fill.is_some() { Color32::WHITE } else { c.text });
        res.on_hover_text(tip).clicked()
    }

    /// A slider that fills like a glass. Drag, click, or turn the wheel over it.
    #[allow(clippy::too_many_arguments)]
    fn level(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, glyph: &str, v: &mut u32, id: &str, dim: bool, unit: &str) -> bool {
        let c = pal();
        self.spot(id, r);
        let res = ui.interact(r, Id::new(("level", id)), if self.live { Sense::click_and_drag() } else { Sense::hover() });
        let old = *v;
        if let Some(q) = res.interact_pointer_pos().filter(|_| self.live) {
            *v = ((q.x - r.left()) / r.width() * 100.0).round().clamp(0.0, 100.0) as u32;
        } else if res.hovered() && self.live {
            let d: f32 = self.ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum());
            *v = (*v as f32 + d * 4.0).clamp(0.0, 100.0) as u32;
        }
        let over = self.ease(res.id.with("over"), res.hovered() || res.dragged());
        // under the finger it is exact, from elsewhere it glides
        let w = motion::value(self.ctx, res.id.with("fill"), r.width() * *v as f32 / 100.0, Feel::Quick, res.dragged());
        let round = CornerRadius::same(14);
        pa.rect_filled(r, round, alpha(mix(c.shell_card, c.raised, 0.5 + 0.5 * over), self.glass));
        if w > 0.5 {
            // short fills keep the round left end of the track
            pa.with_clip_rect(Rect::from_min_size(r.min, vec2(w.max(10.0), r.height())).intersect(pa.clip_rect())).rect_filled(Rect::from_min_size(r.min, vec2(w.max(27.0), r.height())), round, if dim { c.off } else { mix(c.fill, Color32::WHITE, over * 0.08) });
        }
        pa.rect_stroke(r, round, Stroke::new(1.0_f32, alpha(c.border, 0.8)), egui::StrokeKind::Inside);
        theme::icon(pa, r.left_center() + vec2(20.0, 0.0), glyph, 14.0, if w > 30.0 && !dim { Color32::WHITE } else { c.text });
        pa.text(r.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, format!("{v}{unit}"), semi(12.0), if w > r.width() - 24.0 && !dim { Color32::WHITE } else { c.text });
        *v != old
    }

    fn look(&self, id: &str) -> Look {
        let (radios, ssid, power, mic, awake, timer) = {
            let s = shared::get();
            (s.radios, s.ssid.clone(), s.power, s.mic, s.awake, s.timer)
        };
        let yes = |b: bool| if b { tr("Nyala", "On") } else { tr("Mati", "Off") };
        // radios, power mode and microphone arrive together, a moment after the first panel
        // opens; until then a tile has only its name
        let none = if power.is_none() { "" } else { tr("Tidak ada", "Not available") };
        let l = |glyph, name, sub: &str, on, can, more| Look { glyph, name, sub: sub.into(), on, can, more };
        let go = |glyph, name, sub: &str| Look { glyph, name, sub: sub.into(), on: false, can: true, more: false };
        let open = tr("Buka", "Open");
        match id {
            "wifi" => l(ic::WIFI, "Wi-Fi", if radios.wifi == Some(true) && !ssid.is_empty() { &ssid } else { radios.wifi.map(yes).unwrap_or(none) }, radios.wifi == Some(true), radios.wifi.is_some(), true),
            "bluetooth" => l(ic::BLUETOOTH, "Bluetooth", radios.bluetooth.map(yes).unwrap_or(none), radios.bluetooth == Some(true), radios.bluetooth.is_some(), true),
            "power" => l(ic::BOLT, tr("Mode Daya", "Power mode"), power.map(mode).unwrap_or(none), power == Some(2), power.is_some(), true),
            "awake" => l(ic::CUP, tr("Layar Nyala", "Keep awake"), if awake { tr("Layar tidak akan mati", "The screen stays on") } else { tr("Mati", "Off") }, awake, true, false),
            "quiet" => l(ic::HUSH, tr("Senyap", "Quiet"), yes(self.cfg.notif_quiet), self.cfg.notif_quiet, true, false),
            "dark" => { let d = pal().text.r() > 128; l(if d { ic::MOON } else { ic::SUN }, if d { tr("Gelap", "Dark") } else { tr("Terang", "Light") }, tr("Tampilan", "Appearance"), false, true, false) }
            "game" => l(ic::GAME, tr("Mode Game", "Game mode"), if self.cfg.shortcuts_enabled { tr("Mati", "Off") } else { tr("Pintasan dijeda", "Shortcuts paused") }, !self.cfg.shortcuts_enabled, true, false),
            "mic" => l(ic::MIC, tr("Mikrofon", "Microphone"), match mic { None => none, Some(true) => tr("Dibisukan", "Muted"), _ => tr("Nyala", "On") }, mic == Some(true), mic.is_some(), false),
            "timer" => l(ic::TIMER, "Timer", &timer.map(left).unwrap_or(tr("Mati", "Off").into()), timer.is_some(), true, true),
            "capture" => go(ic::CROP, tr("Tangkap", "Capture"), tr("Pilih area layar", "Pick an area")),
            "clipboard" => go(ic::CLIPBOARD, "Clipboard", tr("Riwayat salinan", "What you copied")),
            "files" => go(ic::FOLDER, "Files", open),
            "wallpaper" => go(ic::PALETTE, "Wallpaper", tr("Ganti gambar", "Change the picture")),
            "apps" => go(ic::APPS, tr("Aplikasi", "Apps"), tr("Semua aplikasi", "Every app")),
            "mission" => go(ic::DESKTOPS, "Mission", "Mission Control"),
            "search" => go(ic::SEARCH, tr("Cari", "Search"), tr("Aplikasi dan file", "Apps and files")),
            "cheat" => go(ic::KEYBOARD, tr("Pintasan", "Shortcuts"), tr("Daftar tombol", "Every key")),
            "draw" => go(ic::EDIT, tr("Coret", "Draw"), tr("Gambar di layar", "Draw on the screen")),
            "running" => go(ic::LAYERS, tr("Berjalan", "Running"), tr("Semua yang berjalan", "Everything that runs")),
            "lock" => go(ic::LOCK, tr("Kunci", "Lock"), tr("Kunci layar", "Lock the screen")),
            "run" => go(ic::TERMINAL, tr("Jalankan", "Run"), tr("Ketik perintah", "Type a command")),
            "volume" => go(ic::VOLUME, tr("Suara", "Sound"), ""),
            _ => go(ic::SUN, tr("Kecerahan", "Brightness"), ""),
        }
    }

    /// What a press on a tile does.
    fn press(&self, id: &str, q: Rect, acts: &mut Acts) {
        let leave = |a: Action, acts: &mut Acts| {
            shared::get().panel = false;
            acts.push(Box::new(move || {
                if a == Action::Capture {
                    std::thread::sleep(Duration::from_millis(350)); // let the panel close first
                }
                wm::send(a);
            }));
        };
        match id {
            "wifi" | "bluetooth" => {
                let bt = id == "bluetooth";
                let on = {
                    let mut s = shared::get();
                    let x = if bt { &mut s.radios.bluetooth } else { &mut s.radios.wifi };
                    let on = *x != Some(true);
                    *x = Some(on);
                    on
                };
                acts.push(Box::new(move || sys::set_radio(bt, on)));
            }
            "power" => self.open(Page::Mode, q),
            "timer" => self.open(Page::Timer, q),
            "awake" => {
                let mut s = shared::get();
                s.awake = !s.awake;
            }
            "mic" => {
                let on = shared::get().mic != Some(true);
                shared::get().mic = Some(on);
                acts.push(Box::new(move || sound::mute_mic(on)));
            }
            "quiet" => { let v = !self.cfg.notif_quiet; change(acts, move |n| n.notif_quiet = v) }
            "game" => { let v = !self.cfg.shortcuts_enabled; change(acts, move |n| n.shortcuts_enabled = v) }
            "dark" => { let v = if pal().text.r() > 128 { "light" } else { "dark" }; change(acts, move |n| n.color_mode = v.into()) }
            "files" => {
                shared::get().panel = false;
                acts.push(Box::new(|| { p::launch("@files"); }));
            }
            "lock" => {
                shared::get().panel = false;
                acts.push(Box::new(|| sys::power(0)));
            }
            "capture" => leave(Action::Capture, acts),
            "clipboard" => leave(Action::Clipboard, acts),
            "wallpaper" => leave(Action::WallPicker, acts),
            "apps" => leave(Action::AppGrid, acts),
            "mission" => leave(Action::MissionControl, acts),
            "search" => leave(Action::Search, acts),
            "cheat" => leave(Action::Cheat, acts),
            "draw" => leave(Action::Draw, acts),
            "running" => leave(Action::Tray, acts),
            "run" => leave(Action::Run, acts),
            _ => {}
        }
        self.ctx.request_repaint();
    }
    /// The small arrow on a wide tile.
    fn more(&self, id: &str, q: Rect, acts: &mut Acts) {
        let to = match id {
            "wifi" => "ms-availablenetworks:",
            "bluetooth" => "ms-settings:bluetooth",
            _ => return self.press(id, q, acts),
        };
        shared::get().panel = false;
        acts.push(Box::new(move || { p::launch_with(to, ""); }));
    }
    fn open(&self, page: Page, from: Rect) {
        if page == Page::Sound {
            load_sound();
        }
        with(|s| { s.page = Some(page); s.last = s.page; s.from = Some(from); s.sure = 0; });
        self.ctx.request_repaint();
    }

    pub fn control(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, side: bool, acts: &mut Acts) {
        let c = pal();
        let down = self.ctx.input(|i| i.pointer.any_down());
        let st = with(|s| {
            s.spots.clear();
            // nothing is carried without a finger on the button, whatever egui has missed
            if !down {
                s.drag = None;
            }
            s.clone()
        });
        self.header(ui, pa, r, side, &st, acts);
        let t = motion::value(self.ctx, Id::new("cc-page"), st.page.is_some() as u8 as f32, Feel::Normal, self.fresh);
        let body = Rect::from_min_max(pos2(r.left(), r.top() + head(self.cfg)), r.max);
        if t < 0.6 {
            let g = self.faded(pa, 1.0 - (t / 0.6).min(1.0)).with_clip_rect(body.expand2(vec2(0.0, 6.0)).intersect(pa.clip_rect()));
            let me = Panel { live: self.live && st.page.is_none(), ..*self };
            me.grid(ui, &g, body, &st, acts);
        }
        if let (Some(page), true) = (st.page.or(st.last), t > 0.0) {
            // the page grows out of the tile it belongs to, and goes back into it
            let full = Rect::from_min_max(body.min + vec2(PAD, 0.0), body.max - vec2(PAD, PAD));
            let from = st.from.unwrap_or(full);
            let q = Rect::from_min_max(from.min + (full.min - from.min) * t, from.max + (full.max - from.max) * t);
            let k = (t * 4.0).min(1.0) * self.a;
            self.faded(pa, k).rect_filled(q, CornerRadius::same(14), c.shell_card);
            self.faded(pa, k).rect_stroke(q, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(c.border, 0.8)), egui::StrokeKind::Inside);
            let inner = self.faded(pa, ((t - 0.3) / 0.7).clamp(0.0, 1.0) * self.a).with_clip_rect(q.intersect(pa.clip_rect()));
            let me = Panel { live: self.live && st.page.is_some(), ..*self };
            ui.add_enabled_ui(me.live, |ui| me.page(ui, &inner, full, page, &st, acts));
        }
        if st.page.is_none() && t == 0.0 && st.last.is_some() {
            with(|s| s.last = None);
        }
    }

    fn header(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, side: bool, st: &State, acts: &mut Acts) {
        let c = pal();
        let bar = self.bar;
        let (pa, lines, carry) = (self.faded(pa, self.a), self.faded(pa, self.lines), self.faded(pa, bar.a));
        let how = |from: Option<Pos2>| if from.is_some() { (&carry, way(bar.t)) } else { (&lines, 1.0) };
        let [day, time, charge] = self.say;
        let at = bar.places(&pa, self.say, r, bar.t);
        let (p, e) = how(bar.day);
        grown(p, at.day.left_center(), Align2::LEFT_CENTER, day, reg(11.0), e, mix(c.text, c.sub, e));
        let (p, e) = how(bar.time);
        grown(p, at.time.left_center(), Align2::LEFT_CENTER, time, semi(20.0), e, c.text);
        if let Some((v, plugged)) = self.st.battery {
            let low = !plugged && (v as u32) < self.cfg.low_battery_threshold;
            let tint = if low { theme::RED } else { theme::GREEN };
            let (p, e) = how(bar.battery);
            let q = at.battery;
            p.rect_filled(q, 11.0, alpha(tint, 0.16 * e));
            // one battery turns into the other
            let sign = q.left_center() + vec2(13.0, 0.0);
            if e < 0.7 {
                crate::notch::cell(&self.faded(p, ((0.7 - e) / 0.4).min(1.0)), Rect::from_center_size(sign, vec2(20.0, 10.0)), 1.0, v as f32, plugged, tint, c.text);
            }
            theme::icon(&self.faded(p, ((e - 0.2) / 0.4).clamp(0.0, 1.0)), sign, if plugged { ic::BOLT } else { ic::BATTERY }, if plugged { 11.0 } else { 15.0 }, tint);
            grown(p, q.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, charge, semi(11.0), e, c.text);
        }
        // the buttons keep clear of what travels past them
        let me = Panel { surface: at.room(self.surface), ..*self };
        let at = |i: usize| knob(r, i);
        let off = st.page == Some(Page::Off);
        if me.round(ui, &pa, at(0), ic::POWER, Some(if off { theme::RED } else { theme::hex(if c.dark { 0x3A1214 } else { 0xC4322A }) }), "off", tr("Daya", "Power")) {
            if off { self.back() } else { self.open(Page::Off, Rect::from_center_size(at(0), Vec2::splat(28.0))) }
        }
        if me.round(ui, &pa, at(1), ic::GEAR, None, "settings", tr("Pengaturan", "Settings")) {
            shared::get().panel = false;
            wm::send(Action::Settings);
        }
        if me.round(ui, &pa, at(2), if st.edit { ic::CHECK } else { ic::EDIT }, st.edit.then_some(c.fill), "edit", if st.edit { tr("Selesai", "Done") } else { tr("Atur isi panel", "Arrange this panel") }) {
            let list = self.cfg.cc_items.clone();
            with(|s| {
                s.edit = !s.edit;
                s.list = list;
                s.page = None;
                s.scroll = 0.0;
            });
            self.ctx.request_repaint();
        }
        if self.cfg.notifications && me.round(ui, &pa, at(3), ic::BELL, side.then_some(c.fill), "bell", tr("Panel notifikasi", "Notification panel")) {
            show_side(!side, acts);
        }
    }
    fn back(&self) {
        with(|s| { s.page = None; s.sure = 0; });
        self.ctx.request_repaint();
    }

    // ------------------------------------------------------------ the grid

    fn grid(&self, ui: &mut egui::Ui, pa: &Painter, body: Rect, st: &State, acts: &mut Acts) {
        let c = pal();
        let list = if st.edit { &st.list } else { &self.cfg.cc_items };
        let items: Vec<(&str, usize)> = list.iter().map(|l| split(l)).filter(|i| ALL.contains(&i.0)).collect();
        let (at, rows) = flow(&items);
        // more rows than the screen has room for: the wheel moves them
        let long = tall(self.cfg) - head(self.cfg) - PAD;
        let most = (long - (body.height() - PAD)).max(0.0);
        let mut scroll = st.scroll.min(most);
        if most > 1.0 && self.live && ui.rect_contains_pointer(body) {
            scroll = (scroll - self.ctx.input(|i| i.smooth_scroll_delta.y)).clamp(0.0, most);
        }
        if scroll != st.scroll {
            with(|s| s.scroll = scroll);
        }
        let o = body.min.to_vec2() - vec2(0.0, scroll);
        let hand = self.ctx.input(|i| i.pointer.latest_pos());
        let mut change_list: Option<Vec<String>> = None;
        // the carried tile is painted last, above the others
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|i| st.drag.as_ref().is_some_and(|d| d.0 == items[*i].0));
        for i in order {
            let (id, span) = items[i];
            let goal = cell(at[i], span);
            let key = Id::new(("cc-tile", id));
            let still = self.fresh || !motion::small();
            let g = |k: &str, v: f32| motion::value(self.ctx, key.with(k), v, Feel::Quick, still);
            let mut q = Rect::from_min_size(pos2(g("x", goal.left()), g("y", goal.top())), vec2(g("w", goal.width()), CELL)).translate(o);
            let carried = st.drag.as_ref().filter(|d| d.0 == id);
            if let (Some(d), Some(h)) = (carried, hand) {
                q = Rect::from_min_size(h - d.1, q.size());
            }
            let pa = self.faded(pa, self.a);
            if carried.is_some() {
                theme::shadow(&pa, q, 15, 110);
            }
            if st.edit {
                self.dummy(&pa, q, id, span);
                // under the badges: the tile itself, to carry it
                let res = ui.interact(q, key.with("carry"), if self.live { Sense::drag() } else { Sense::hover() });
                self.spot(id, q);
                // it leaves its place after a few points, so a click on a badge stays a click
                let from = self.ctx.input(|i| i.pointer.press_origin());
                if let (true, None, Some(a), Some(h)) = (res.dragged(), &st.drag, from, hand) {
                    if a.distance(h) > 5.0 {
                        with(|s| s.drag = Some((id.to_string(), a - q.min)));
                        self.ctx.request_repaint();
                    }
                }
                if let (true, Some(_), Some(h)) = (res.dragged(), carried, hand) {
                    let rest: Vec<(&str, usize)> = items.iter().filter(|x| x.0 != id).copied().collect();
                    let grab = carried.map_or(q.size() / 2.0, |d| d.1);
                    let n = place(&rest, (id, span), h - grab + q.size() / 2.0 - o, i);
                    let mut l: Vec<String> = rest.iter().map(|(a, w)| format!("{a}:{w}")).collect();
                    l.insert(n, format!("{id}:{span}"));
                    if &l != list {
                        change_list = Some(l);
                    }
                    self.ctx.request_repaint();
                }
                if carried.is_none() {
                    let x = q.left_top() + vec2(5.0, 5.0);
                    if self.badge(ui, &pa, x, ic::REMOVE, theme::RED, key.with("out"), &format!("{id}-"), tr("Lepas", "Remove")) {
                        change_list = Some(list.iter().filter(|l| split(l).0 != id).cloned().collect());
                    }
                    let [a, b] = sizes(id);
                    if self.badge(ui, &pa, q.right_bottom() - vec2(6.0, 6.0), ic::RESIZE, c.fill, key.with("size"), &format!("{id}+"), tr("Ubah lebar", "Change the width")) {
                        change_list = Some(list.iter().map(|l| if split(l).0 == id { format!("{id}:{}", if span == a { b } else { a }) } else { l.clone() }).collect());
                    }
                }
                continue;
            }
            match id {
                "volume" => self.volume(ui, &pa, q, true, acts),
                "brightness" => self.brightness(ui, &pa, q, acts),
                _ => self.tile(ui, &pa, q, id, span, acts),
            }
        }
        if st.edit {
            self.shelf_of_tiles(ui, &self.faded(pa, self.a), body, o, rows, list, &mut change_list);
        }
        if let Some(l) = change_list {
            with(|s| s.list = l.clone());
            change(acts, move |n| n.cc_items = l);
            self.ctx.request_repaint();
        }
    }

    /// What is not in the panel yet, and the way back to the start.
    #[allow(clippy::too_many_arguments)]
    fn shelf_of_tiles(&self, ui: &mut egui::Ui, pa: &Painter, body: Rect, o: Vec2, rows: usize, list: &[String], change_list: &mut Option<Vec<String>>) {
        let c = pal();
        let y = rows_high(rows) + 34.0;
        let rest = unused(list);
        let say = if rest.is_empty() { tr("Semua sudah dipakai", "Everything is in use") } else { tr("Klik untuk menambahkan", "Click to add") };
        pa.text(pos2(body.left() + PAD + 2.0, o.y + y - 16.0), Align2::LEFT_CENTER, say, semi(11.0), c.sub);
        for (i, id) in rest.iter().enumerate() {
            let q = cell((i / COLS, i % COLS), 1).translate(o + vec2(0.0, y));
            let res = ui.interact(q, Id::new(("cc-add", id)), if self.live { Sense::click() } else { Sense::hover() });
            self.spot(&format!("+{id}"), q);
            let l = self.look(id);
            let (q, _) = self.surface(&self.faded(pa, 0.75), q, 14, false, &res);
            self.small(pa, q, &l, 0.0, 0.75);
            pa.circle_filled(q.right_top() + vec2(-6.0, 6.0), 8.0, theme::hex(0x2BA84A));
            theme::icon(pa, q.right_top() + vec2(-6.0, 6.0), ic::ADD, 8.0, Color32::WHITE);
            if res.clicked() {
                let mut l = list.to_vec();
                l.push(format!("{id}:{}", sizes(id)[usize::from(matches!(*id, "volume" | "brightness"))]));
                *change_list = Some(l);
            }
        }
        let y = o.y + y + rows_high(rest.len().div_ceil(COLS)) + 12.0;
        let q = Rect::from_min_size(pos2(body.left() + PAD, y), vec2(W - 2.0 * PAD, 34.0));
        let res = ui.interact(q, Id::new("cc-reset"), if self.live { Sense::click() } else { Sense::hover() });
        self.spot("reset", q);
        let (q, _) = self.surface(pa, q, 14, false, &res);
        pa.text(q.center(), Align2::CENTER_CENTER, tr("Kembalikan susunan awal", "Back to the first arrangement"), semi(11.0), c.text);
        if res.clicked() {
            *change_list = Some(DEFAULT.map(String::from).to_vec());
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn badge(&self, ui: &mut egui::Ui, pa: &Painter, at: egui::Pos2, glyph: &str, fill: Color32, id: Id, name: &str, tip: &str) -> bool {
        let r = Rect::from_center_size(at, Vec2::splat(22.0));
        let res = ui.interact(r, id, if self.live { Sense::click() } else { Sense::hover() });
        self.spot(name, r);
        pa.circle(at, 8.0 + 1.2 * self.ease(id.with("over"), res.hovered()), fill, Stroke::new(1.5_f32, pal().shell));
        theme::icon(pa, at, glyph, 7.5, Color32::WHITE);
        res.on_hover_text(tip).clicked()
    }

    /// A tile while the panel is being arranged: it shows itself but does nothing.
    fn dummy(&self, pa: &Painter, q: Rect, id: &str, span: usize) {
        let c = pal();
        let l = self.look(id);
        pa.rect_filled(q, CornerRadius::same(14), c.raised);
        pa.rect_stroke(q, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(c.accent, 0.55)), egui::StrokeKind::Inside);
        if span == 1 { self.small(pa, q, &l, 0.0, 1.0) } else { self.wide(pa, q, &Look { more: false, ..l }, 0.0) }
    }
    fn small(&self, pa: &Painter, q: Rect, l: &Look, on: f32, k: f32) {
        let fg = alpha(mix(pal().text, Color32::WHITE, on), if l.can { k } else { k * 0.45 });
        theme::icon(pa, q.center() - vec2(0.0, 8.0), l.glyph, 15.0, fg);
        theme::text(pa, q.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, l.name, reg(10.0), fg, q.width() - 8.0);
    }
    fn wide(&self, pa: &Painter, q: Rect, l: &Look, on: f32) {
        let c = pal();
        let k = if l.can { 1.0 } else { 0.5 };
        let at = q.left_center() + vec2(25.0, 0.0);
        pa.circle_filled(at, 15.0, alpha(mix(c.raised, mix(c.fill, Color32::WHITE, 0.16), on), k));
        theme::icon(pa, at, l.glyph, 14.5, alpha(mix(c.text, Color32::WHITE, on), k));
        let max = q.width() - 56.0 - if l.more { 28.0 } else { 6.0 };
        let y = if l.sub.is_empty() { 0.0 } else { 8.0 };
        theme::text(pa, q.left_center() + vec2(48.0, -y), Align2::LEFT_CENTER, l.name, semi(12.0), alpha(mix(c.text, Color32::WHITE, on), k), max);
        theme::text(pa, q.left_center() + vec2(48.0, 8.5), Align2::LEFT_CENTER, &l.sub, reg(11.0), alpha(mix(c.sub, Color32::from_gray(232), on), k), max);
    }

    fn tile(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, id: &str, span: usize, acts: &mut Acts) {
        let c = pal();
        let l = self.look(id);
        let sense = if self.live && l.can { Sense::click() } else { Sense::hover() };
        let res = ui.interact(q, Id::new(("cc", id)), sense);
        self.spot(id, q);
        let (f, on) = self.surface(pa, q, 14, l.on, &res);
        if span == 1 {
            self.small(pa, f, &l, on, 1.0);
            if res.clone().on_hover_text(if l.sub.is_empty() { l.name.to_string() } else { format!("{} · {}", l.name, l.sub) }).clicked() {
                self.press(id, q, acts);
            }
            if res.secondary_clicked() && l.more {
                self.more(id, q, acts);
            }
            return;
        }
        self.wide(pa, f, &l, on);
        let mut arrow = false;
        if l.more {
            let a = Rect::from_min_max(pos2(q.right() - 32.0, q.top()), q.max);
            let r = ui.interact(a, Id::new(("cc-more", id)), sense);
            self.spot(&format!("{id}>"), a);
            let over = self.ease(r.id.with("over"), r.hovered());
            let fg = mix(c.sub, Color32::WHITE, on);
            pa.vline(a.left() + 1.0, (a.top() + 14.0)..=(a.bottom() - 14.0), Stroke::new(1.0_f32, alpha(fg, 0.35)));
            theme::icon(pa, a.center() + vec2(1.0 + 1.5 * over, 0.0), ic::RIGHT, 9.0, fg);
            arrow = r.clicked();
        }
        if arrow || res.secondary_clicked() && l.more {
            self.more(id, q, acts);
        } else if res.clicked() {
            self.press(id, q, acts);
        }
    }

    fn volume(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, mixer: bool, acts: &mut Acts) {
        let c = pal();
        let (mut v, muted) = shared::get().volume;
        let q = q.shrink2(vec2(0.0, 5.0));
        let side = if mixer { 46.0 } else { 0.0 };
        let r = Rect::from_min_max(q.min, q.max - vec2(side, 0.0));
        if self.level(ui, pa, r, if muted || v == 0 { ic::MUTE } else { ic::VOLUME }, &mut v, "volume", muted, "") {
            shared::get().volume = (v, false);
            acts.push(newest(&VOLUME, v, sys::set_volume));
            self.ctx.request_repaint();
        }
        // the sign itself mutes
        let m = Rect::from_min_size(r.min, vec2(34.0, r.height()));
        self.spot("mute", m);
        if ui.interact(m, Id::new("cc-mute"), if self.live { Sense::click() } else { Sense::hover() }).on_hover_text(tr("Bisukan", "Mute")).clicked() {
            shared::get().volume.1 = !muted;
            acts.push(Box::new(sys::toggle_mute));
        }
        if mixer {
            let b = Rect::from_min_size(pos2(q.right() - 40.0, q.top()), vec2(40.0, q.height()));
            let res = ui.interact(b, Id::new("cc-mixer"), if self.live { Sense::click() } else { Sense::hover() });
            self.spot("mixer", b);
            let (f, _) = self.surface(pa, b, 14, false, &res);
            theme::icon(pa, f.center(), ic::MIXER, 14.5, c.text);
            if res.on_hover_text(tr("Speaker dan suara tiap aplikasi", "Speakers, and how loud each app is")).clicked() {
                self.open(Page::Sound, q);
            }
        }
    }

    fn brightness(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, acts: &mut Acts) {
        let c = pal();
        let q = q.shrink2(vec2(0.0, 5.0));
        let (now, known) = {
            let s = shared::get();
            (s.brightness, s.power.is_some())
        };
        let Some(mut b) = now else {
            pa.rect_stroke(q, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(c.border, 0.8)), egui::StrokeKind::Inside);
            theme::text(pa, q.center(), Align2::CENTER_CENTER, if known { tr("Kecerahan layar ini tidak bisa diatur", "This screen's brightness cannot be set") } else { tr("Kecerahan", "Brightness") }, reg(11.0), c.sub, q.width() - 16.0);
            return;
        };
        if self.level(ui, pa, q, ic::SUN, &mut b, "brightness", false, "") {
            let b = b.max(1);
            shared::get().brightness = Some(b);
            acts.push(newest(&LIGHT, b, |b| { sys::set_brightness(b); }));
            self.ctx.request_repaint();
        }
    }

    // ----------------------------------------------------------- the pages

    fn page(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, page: Page, st: &State, acts: &mut Acts) {
        let c = pal();
        let (x0, w) = (r.left() + 12.0, r.width() - 24.0);
        let y = r.top() + 22.0;
        let title = match page { Page::Sound => tr("Suara", "Sound"), Page::Mode => tr("Mode Daya", "Power mode"), Page::Timer => "Timer", Page::Off => tr("Daya", "Power") };
        let b = Rect::from_min_size(pos2(r.left() + 6.0, y - 15.0), vec2(120.0, 30.0));
        let res = ui.interact(b, Id::new("cc-back"), Sense::click());
        self.spot("back", b);
        let over = self.ease(res.id.with("over"), res.hovered());
        theme::icon(pa, pos2(x0 + 7.0 - 1.5 * over, y), ic::ARROW_LEFT, 12.0, mix(c.sub, c.text, over));
        pa.text(pos2(x0 + 24.0, y), Align2::LEFT_CENTER, title, semi(12.0), c.text);
        if res.clicked() {
            self.back();
        }
        let mut y = r.top() + 44.0;
        match page {
            Page::Sound => self.sound(ui, pa, pos2(x0, y), w, acts),
            Page::Mode => {
                let now = shared::get().power;
                let subs = [tr("Baterai lebih awet", "The battery lasts longer"), tr("Cocok untuk sehari-hari", "Right for most days"), tr("Paling cepat, lebih boros", "Fastest, uses more power")];
                for i in 0..3u8 {
                    let q = Rect::from_min_size(pos2(x0, y), vec2(w, 48.0));
                    let res = ui.interact(q, Id::new(("cc-mode", i)), Sense::click());
                    self.spot(&format!("mode{i}"), q);
                    let (f, on) = self.surface(pa, q, 14, now == Some(i), &res);
                    self.wide(pa, f, &Look { glyph: [ic::BATTERY, ic::SUN, ic::BOLT][i as usize], name: mode(i), sub: subs[i as usize].into(), on: false, can: true, more: true }, on);
                    if on > 0.0 {
                        theme::icon(pa, f.right_center() - vec2(20.0, 0.0), ic::CHECK, 12.0, alpha(Color32::WHITE, on));
                    }
                    if res.clicked() {
                        shared::get().power = Some(i);
                        acts.push(Box::new(move || {
                            sys::set_power_mode(i);
                            shared::get().power = sys::power_mode();
                            crate::pulse::repaint(crate::NOTCH_ID);
                        }));
                    }
                    y += 55.0;
                }
            }
            Page::Timer => self.timer(ui, pa, pos2(x0, y), w, st),
            Page::Off => {
                let list = [(ic::LOCK, tr("Kunci", "Lock")), (ic::MOON, tr("Tidur", "Sleep")), (ic::RESET, tr("Mulai ulang", "Restart")), (ic::POWER, tr("Matikan", "Shut down"))];
                let half = (w - GAP) / 2.0;
                for (i, (g, t)) in list.into_iter().enumerate() {
                    let q = Rect::from_min_size(pos2(x0 + (i % 2) as f32 * (half + GAP), y + (i / 2) as f32 * (CELL + GAP - 5.0)), vec2(half, CELL - 5.0));
                    let res = ui.interact(q, Id::new(("cc-off", i)), Sense::click());
                    self.spot(&format!("off{i}"), q);
                    let sure = st.sure == i as u8 + 1;
                    let (f, _) = self.surface(pa, q, 14, false, &res);
                    let hot = self.ease(res.id.with("sure"), sure);
                    pa.rect_filled(f, CornerRadius::same(14), alpha(theme::RED, hot));
                    let fg = mix(c.text, Color32::WHITE, hot);
                    theme::icon(pa, f.left_center() + vec2(22.0, 0.0), g, 14.0, fg);
                    theme::text(pa, f.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, if sure { tr("Klik lagi", "Click again") } else { t }, semi(12.0), fg, half - 46.0);
                    if res.clicked() {
                        if i < 2 || sure {
                            shared::get().panel = false;
                            acts.push(Box::new(move || sys::power(i)));
                        } else {
                            with(|s| s.sure = i as u8 + 1); // restart and shut down ask once more
                        }
                    }
                }
            }
        }
    }

    fn sound(&self, ui: &mut egui::Ui, pa: &Painter, at: egui::Pos2, w: f32, acts: &mut Acts) {
        let c = pal();
        let (outs, voices) = SOUND.lock().unwrap().clone();
        let mut y = at.y;
        self.volume(ui, pa, Rect::from_min_size(pos2(at.x, y - 5.0), vec2(w, CELL)), false, acts);
        y += 47.0;
        for (i, o) in outs.iter().take(4).enumerate() {
            let q = Rect::from_min_size(pos2(at.x, y), vec2(w, 36.0));
            let res = ui.interact(q, Id::new(("cc-out", i)), Sense::click());
            self.spot(&format!("out{i}"), q);
            let (f, _) = self.surface(pa, q, 14, false, &res);
            let lit = self.light(&res, "on", o.on);
            theme::icon(pa, f.left_center() + vec2(18.0, 0.0), if o.name.to_lowercase().contains("head") || o.name.to_lowercase().contains("ear") { ic::HEADPHONES } else { ic::VOLUME }, 13.0, mix(c.sub, c.accent, lit));
            theme::text(pa, f.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, &o.name, if o.on { semi(11.0) } else { reg(11.0) }, c.text, w - 70.0);
            theme::icon(pa, f.right_center() - vec2(17.0, 0.0), ic::CHECK, 11.0, alpha(c.accent, lit));
            if res.clicked() && !o.on {
                SOUND.lock().unwrap().0.iter_mut().for_each(|x| x.on = x.id == o.id);
                let id = o.id.clone();
                acts.push(Box::new(move || {
                    sound::use_output(&id);
                    if let Some(v) = sys::volume() {
                        shared::get().volume = v;
                    }
                    load_sound();
                }));
            }
            y += 42.0;
        }
        if voices.is_empty() {
            return;
        }
        pa.text(pos2(at.x + 2.0, y + 13.0), Align2::LEFT_CENTER, tr("Aplikasi", "Apps"), semi(11.0), c.sub);
        y += 28.0;
        for (i, v) in voices.iter().take(6).enumerate() {
            let icon = Rect::from_center_size(pos2(at.x + 15.0, y + 19.0), Vec2::splat(26.0));
            let k = if v.playing { 1.0 } else { 0.6 };
            if v.path.is_empty() { theme::icon(pa, icon.center(), ic::BELL, 15.0, c.sub) } else { crate::overlay::win_icon(self.ctx, pa, icon, &v.path, &v.name, k) }
            theme::text(pa, pos2(at.x + 36.0, y + 19.0), Align2::LEFT_CENTER, &v.name, reg(11.0), alpha(c.text, k), 104.0);
            let mut x = v.volume;
            let q = Rect::from_min_max(pos2(at.x + 146.0, y + 3.0), pos2(at.x + w, y + 35.0));
            let gone = v.muted || x == 0;
            if self.level(ui, pa, q, if gone { ic::MUTE } else { ic::VOLUME }, &mut x, &format!("voice{i}"), v.muted, "") {
                if let Some(s) = SOUND.lock().unwrap().1.get_mut(i) {
                    (s.volume, s.muted) = (x, false);
                }
                let path = v.path.clone();
                acts.push(Box::new(move || sound::set_voice(&path, Some(x), Some(false))));
                self.ctx.request_repaint();
            }
            let m = Rect::from_min_size(q.min, vec2(32.0, q.height()));
            if ui.interact(m, Id::new(("cc-vm", i)), Sense::click()).clicked() {
                let (path, on) = (v.path.clone(), !v.muted);
                if let Some(s) = SOUND.lock().unwrap().1.get_mut(i) {
                    s.muted = on;
                }
                acts.push(Box::new(move || sound::set_voice(&path, None, Some(on))));
            }
            y += 46.0;
        }
    }

    fn timer(&self, ui: &mut egui::Ui, pa: &Painter, at: egui::Pos2, w: f32, st: &State) {
        let c = pal();
        let now = shared::get().timer;
        let button = |ui: &mut egui::Ui, q: Rect, key: &str, t: &str, lit: bool| {
            let res = ui.interact(q, Id::new(("cc-timer", key)), Sense::click());
            self.spot(key, q);
            let (f, on) = self.surface(pa, q, 14, lit, &res);
            pa.text(f.center(), Align2::CENTER_CENTER, t, semi(12.0), mix(c.text, Color32::WHITE, on));
            res.clicked()
        };
        let set = |m: Option<u32>| {
            shared::get().timer = m.map(|m| (Instant::now() + Duration::from_secs(m as u64 * 60), m * 60));
            self.ctx.request_repaint();
        };
        let half = (w - GAP) / 2.0;
        if let Some((end, all)) = now {
            let rest = end.saturating_duration_since(Instant::now()).as_secs_f32();
            pa.text(pos2(at.x + w / 2.0, at.y + 28.0), Align2::CENTER_CENTER, left((end, all)), semi(38.0), c.text);
            let line = Rect::from_min_size(pos2(at.x, at.y + 66.0), vec2(w, 6.0));
            pa.rect_filled(line, 3.0, c.off);
            pa.rect_filled(Rect::from_min_size(line.min, vec2(w * (rest / all as f32).clamp(0.0, 1.0), 6.0)), 3.0, c.accent);
            if button(ui, Rect::from_min_size(pos2(at.x, at.y + 88.0), vec2(half, 38.0)), "stop", tr("Hentikan", "Stop"), false) {
                set(None);
            }
            if button(ui, Rect::from_min_size(pos2(at.x + half + GAP, at.y + 88.0), vec2(half, 38.0)), "plus5", tr("Tambah 5 menit", "5 minutes more"), true) {
                shared::get().timer = Some((end + Duration::from_secs(300), all + 300));
            }
            return;
        }
        let each = (w - 3.0 * GAP) / 4.0;
        for (i, m) in [5, 15, 25, 45].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(at.x + i as f32 * (each + GAP), at.y), vec2(each, 38.0));
            if button(ui, q, &format!("min{m}"), &format!("{m} {}", tr("mnt", "min")), st.minutes == m) {
                with(|s| s.minutes = m);
            }
        }
        let mut m = st.minutes;
        if self.level(ui, pa, Rect::from_min_size(pos2(at.x, at.y + 47.0), vec2(w, 38.0)), ic::TIMER, &mut m, "minutes", false, tr(" menit", " minutes")) {
            with(|s| s.minutes = m.max(1));
        }
        if button(ui, Rect::from_min_size(pos2(at.x, at.y + 94.0), vec2(w, 38.0)), "start", tr("Mulai", "Start"), true) {
            set(Some(st.minutes.max(1)));
        }
    }

    // ------------------------------------------------------ cards below it

    /// The song card under the Control Center.
    pub fn music(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, m: &Media, art: Option<egui::TextureId>, acts: &mut Acts) {
        let c = pal();
        let pa = &self.faded(pa, self.a);
        if let Some(i) = art {
            // the middle of the cover, stretched until only its colours are left
            let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(0.5, 0.16));
            theme::image(pa, r, i, 18.0, Color32::from_white_alpha(if c.dark { 64 } else { 52 }), uv);
        }
        let t = Rect::from_min_size(r.min + vec2(12.0, 12.0), Vec2::splat(56.0));
        match art {
            Some(i) => theme::image(pa, t, i, 10.0, Color32::WHITE, theme::UV),
            None => theme::art(pa, t, "musik", 1.0),
        }
        let x = r.left() + 80.0;
        let w = r.right() - 48.0 - x;
        theme::text(pa, pos2(x, r.top() + 24.0), Align2::LEFT_CENTER, &m.title, semi(14.0), c.text, w);
        theme::text(pa, pos2(x, r.top() + 41.0), Align2::LEFT_CENTER, &m.artist, reg(11.0), c.sub, w);
        theme::text(pa, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, &format!("{}{}", if m.playing { tr("Memutar", "Playing") } else { tr("Dijeda", "Paused") }, if m.app.is_empty() { String::new() } else { format!(" · {}", m.app) }), reg(11.0), c.sub, w);
        crate::notch::bars(pa, r.right_top() + vec2(-31.0, 43.0), 1.1, m.accent, m.playing.then(|| self.ctx.input(|i| i.time)));
        // ---- time line: drag it to another place in the song
        let y = r.top() + 84.0;
        let mut at = (m.pos + if m.playing { m.at.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 }).min(m.len);
        let line = Rect::from_min_max(pos2(r.left() + 50.0, y - 2.0), pos2(r.right() - 56.0, y + 2.0));
        if m.len > 0.0 {
            let res = ui.interact(line.expand2(vec2(4.0, 9.0)), Id::new("cc-seek"), Sense::click_and_drag());
            self.spot("seek", line.expand2(vec2(0.0, 9.0)));
            let held = with(|s| s.seek);
            if let Some(q) = res.interact_pointer_pos() {
                let to = ((q.x - line.left()) / line.width()).clamp(0.0, 1.0) * m.len;
                with(|s| s.seek = Some(to));
                at = to;
                self.ctx.request_repaint();
            } else if let Some(to) = held {
                at = to;
            }
            if res.drag_stopped() || res.clicked() {
                let to = at;
                acts.push(Box::new(move || {
                    let ok = sys::seek(to);
                    {
                        let mut s = shared::get();
                        if let (true, Some(m)) = (ok, s.media.as_mut()) {
                            (m.pos, m.at) = (to, Some(Instant::now()));
                        }
                    }
                    with(|s| s.seek = None);
                    crate::pulse::repaint(crate::NOTCH_ID);
                }));
            }
            let over = self.ease(res.id.with("over"), res.hovered() || res.dragged());
            let bar = line.expand2(vec2(0.0, over));
            let say = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            pa.rect_filled(bar, 3.0, c.off);
            pa.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * at / m.len, bar.height())), 3.0, m.accent);
            pa.circle_filled(pos2(bar.left() + bar.width() * at / m.len, y), 6.0 * over, Color32::WHITE);
            pa.text(pos2(r.left() + 12.0, y), Align2::LEFT_CENTER, say(at), reg(10.0), c.sub);
            pa.text(pos2(r.right() - 12.0, y), Align2::RIGHT_CENTER, format!("-{}", say(m.len - at)), reg(10.0), c.sub);
        } else {
            pa.rect_filled(line, 2.0, c.off);
        }
        // ---- buttons
        let y = r.top() + 113.0;
        for (i, (g, tip)) in [(ic::RUN, tr("Buka pemutar", "Open the player")), (ic::PREV, tr("Sebelumnya", "Previous")), (if m.playing { ic::PAUSE } else { ic::PLAY }, tr("Putar atau jeda", "Play or pause")), (ic::NEXT, tr("Berikutnya", "Next")), (ic::VOLUME, tr("Speaker dan suara tiap aplikasi", "Speakers, and how loud each app is"))].into_iter().enumerate() {
            let q = pos2(r.center().x + (i as f32 - 2.0) * 74.4, y);
            let big = i == 2;
            let b = Rect::from_center_size(q, Vec2::splat(34.0));
            let res = ui.interact(b, Id::new(("mk", i)), Sense::click());
            self.spot(["player", "prev", "play", "next", "device"][i], b);
            let (over, down) = (self.ease(res.id.with("over"), res.hovered()), self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
            pa.circle_filled(q, if big { 17.0 } else { 15.0 } - 1.8 * down, if big { mix(theme::readable(m.accent), Color32::WHITE, over * 0.1) } else { mix(alpha(c.shell_card, 0.7), c.raised, over) });
            theme::icon(pa, q, g, if big { 15.0 } else { 13.0 }, if big { Color32::WHITE } else { c.text });
            if res.on_hover_text(tip).clicked() {
                match i {
                    0 => {
                        shared::get().panel = false;
                        let id = m.app_id.clone();
                        acts.push(Box::new(move || {
                            let exe = id.trim_end_matches(".exe").to_lowercase();
                            let open = shared::get().wins.iter().find(|w| !exe.is_empty() && (w.exe.trim_end_matches(".exe").eq_ignore_ascii_case(&exe) || w.icon.to_lowercase().ends_with(&id.to_lowercase()))).map(|w| w.hwnd);
                            match open {
                                Some(w) => wm::send(Action::Focus(w)),
                                None => { p::launch_with(&format!("shell:AppsFolder\\{id}"), ""); }
                            }
                        }));
                    }
                    4 => self.open(Page::Sound, Rect::from_center_size(q - vec2(0.0, 60.0), Vec2::splat(30.0))),
                    _ => acts.push(Box::new(move || {
                        sys::media_key(i as i32 - 2);
                        std::thread::sleep(Duration::from_millis(350));
                        let m = sys::media();
                        shared::get().media = m;
                        crate::pulse::repaint(crate::NOTCH_ID);
                    })),
                }
            }
        }
    }

    /// Files dropped on the Notch.
    pub fn files(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect) {
        let c = pal();
        let a = self.a;
        for (i, f) in self.shelf.iter().take(5).enumerate() {
            let b = Rect::from_min_size(q.min + vec2(10.0 + i as f32 * 62.0, 7.0), vec2(56.0, 50.0));
            let res = ui.interact(b, Id::new(("shelf", i)), Sense::click());
            if res.hovered() {
                pa.rect_filled(b, 10.0, alpha(c.raised, a));
            }
            crate::overlay::win_icon(self.ctx, pa, Rect::from_center_size(b.center() - vec2(0.0, 8.0), Vec2::splat(26.0)), &f.to_string_lossy(), "F", a);
            theme::text(pa, b.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_CENTER, &f.file_name().unwrap_or_default().to_string_lossy(), reg(10.0), alpha(c.sub, a), 54.0);
            if res.clicked() {
                p::launch_soon(f.to_string_lossy());
            }
            if res.secondary_clicked() {
                shared::get().shelf.remove(i);
                break;
            }
        }
        let b = Rect::from_center_size(q.right_center() - vec2(26.0, 0.0), Vec2::splat(28.0));
        theme::icon(pa, b.center(), ic::DELETE, 13.0, alpha(c.sub, a));
        if ui.interact(b, Id::new("shelf-clear"), Sense::click()).clicked() {
            shared::get().shelf.clear();
        }
    }

    /// What Windows' notification list holds, newest first. A card can be thrown aside.
    pub fn notes(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, acts: &mut Acts) {
        /// how far each card has been pushed, in card widths, and whether it was let go
        static PUSHED: Mutex<Option<HashMap<u32, (Spring, bool)>>> = Mutex::new(None);
        let c = pal();
        let pa = &self.faded(pa, self.a);
        let (list, ok) = {
            let s = shared::get();
            (s.notes.clone(), s.notes_ok)
        };
        let y = r.top() + 33.0;
        theme::icon(pa, pos2(r.left() + 22.0, y), ic::BELL, 14.0, c.text);
        let w = theme::text(pa, pos2(r.left() + 38.0, y), Align2::LEFT_CENTER, tr("Notifikasi", "Notifications"), semi(12.0), c.text, 120.0);
        if !list.is_empty() {
            let q = Rect::from_center_size(pos2(r.left() + 38.0 + w + 17.0, y), vec2(22.0, 16.0));
            pa.rect_filled(q, 8.0, c.raised);
            pa.text(q.center(), Align2::CENTER_CENTER, list.len().min(99).to_string(), semi(10.0), c.sub);
        }
        let quiet = self.cfg.notif_quiet;
        let x1 = r.right() - 15.0;
        let mut g = PUSHED.lock().unwrap();
        let pushed = g.get_or_insert_with(HashMap::new);
        pushed.retain(|k, _| list.iter().any(|n| n.id == *k));
        if self.round(ui, pa, pos2(x1 - 14.0, y), ic::CHECK, None, "clear", tr("Hapus semua", "Clear all")) && !list.is_empty() {
            list.iter().for_each(|n| pushed.entry(n.id).or_default().1 = true);
            acts.push(Box::new(|| crate::notify::remove(None)));
        }
        if self.round(ui, pa, pos2(x1 - 48.4, y), ic::MOON, quiet.then_some(c.fill), "hush", tr("Jangan ganggu: Notch diam saat ada yang baru", "Do not disturb: the Notch stays quiet")) {
            change(acts, move |n| n.notif_quiet = !quiet);
        }
        pa.hline((r.left() + 14.4)..=x1, r.top() + 58.0, Stroke::new(1.0_f32, c.border));
        let area = Rect::from_min_max(pos2(r.left() + 14.4, r.top() + HEAD), pos2(x1, r.bottom() - 14.0));
        if list.is_empty() || !ok {
            let (t, s) = if !ok {
                (tr("Windows belum memberi izin", "Windows has not given access"), tr("Settings Windows, Privacy, Notifications", "Windows Settings, Privacy, Notifications"))
            } else {
                (tr("Tidak ada notifikasi", "No notifications"), tr("Yang baru muncul di sini", "New ones appear here"))
            };
            theme::icon(pa, area.center() - vec2(0.0, 34.0), ic::BELL, 26.0, alpha(c.sub, 0.8));
            pa.text(area.center(), Align2::CENTER_CENTER, t, semi(12.0), c.text);
            pa.text(area.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, s, reg(11.0), c.sub);
            return;
        }
        let (step, w) = (78.4, area.width());
        let id = Id::new("notes-scroll");
        let long = list.len() as f32 * step - 7.6;
        let most = (long - area.height()).max(0.0);
        let mut at: f32 = self.ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if ui.rect_contains_pointer(r) {
            at -= self.ctx.input(|i| i.smooth_scroll_delta.y);
        }
        at = at.clamp(0.0, most);
        self.ctx.data_mut(|d| d.insert_temp(id, at));
        if most > 0.0 {
            let h = area.height() * area.height() / long;
            pa.rect_filled(Rect::from_min_size(pos2(area.right() + 9.5, area.top() + (area.height() - h) * at / most), vec2(3.0, h)), 1.5, alpha(c.text, 0.25));
        }
        let pa = pa.with_clip_rect(area.intersect(pa.clip_rect()));
        let dt = self.ctx.input(|i| i.stable_dt).min(0.034);
        let mut away: Vec<u32> = vec![];
        for (i, n) in list.iter().enumerate() {
            let top = motion::value(self.ctx, Id::new(("note-y", n.id)), i as f32 * step, Feel::Quick, self.fresh);
            let rest = Rect::from_min_size(area.min + vec2(0.0, top - at), vec2(w, step - 7.6));
            if !rest.intersects(area) {
                if pushed.get(&n.id).is_some_and(|p| p.1) {
                    away.push(n.id);
                }
                continue;
            }
            let res = ui.interact(rest.intersect(area), Id::new(("note", n.id)), Sense::click_and_drag());
            let mut push = 0.0;
            if res.dragged() {
                let e = pushed.entry(n.id).or_default();
                e.0.x += res.drag_delta().x / w;
                e.0.v = self.ctx.input(|i| i.pointer.velocity().x) / w;
                push = e.0.x;
            } else if let Some(e) = pushed.get_mut(&n.id) {
                if res.drag_stopped() && (e.0.x.abs() > 0.3 || e.0.v.abs() > 2.2 && e.0.x.abs() > 0.05) {
                    e.1 = true;
                    let nid = n.id;
                    acts.push(Box::new(move || crate::notify::remove(Some(nid))));
                }
                let goal = if !e.1 { 0.0 } else if e.0.x < 0.0 { -1.2 } else { 1.2 };
                e.0.go(goal, Feel::Normal, dt);
                push = e.0.x;
                if e.1 && (push.abs() > 1.05 || !motion::small()) {
                    away.push(n.id);
                } else if !e.1 && e.0.still(0.0) {
                    pushed.remove(&n.id);
                }
                self.ctx.request_repaint();
            }
            let q = rest.translate(vec2(push * w, 0.0));
            let pa = self.faded(&pa, 1.0 - (push.abs() * 0.9).min(0.95));
            let over = res.contains_pointer() && push == 0.0;
            let lit = self.ease(res.id.with("over"), over);
            pa.rect_filled(q, CornerRadius::same(14), mix(c.shell_card, c.raised, lit));
            pa.rect_stroke(q, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(c.border, 0.8)), egui::StrokeKind::Inside);
            crate::overlay::win_icon(self.ctx, &pa, Rect::from_center_size(q.left_center() + vec2(28.0, 0.0), Vec2::splat(34.0)), &n.target, &n.app, 1.0);
            theme::text(&pa, pos2(q.left() + 56.0, q.top() + 20.0), Align2::LEFT_CENTER, &n.title, semi(12.0), c.text, w - 104.0);
            let mut job = egui::text::LayoutJob::simple(if n.body.is_empty() { n.app.clone() } else { n.body.clone() }, reg(11.0), c.sub, w - 74.0);
            job.wrap.max_rows = 2;
            let g = pa.layout_job(job);
            pa.galley(pos2(q.left() + 56.0, q.top() + 29.0), g, c.sub);
            let x = Rect::from_center_size(pos2(rest.right() - 18.0, rest.top() + 19.0), Vec2::splat(26.0));
            let gone = ui.interact(x.intersect(area), Id::new(("note-x", n.id)), Sense::click());
            self.spot(&format!("note{i}x"), x);
            self.spot(&format!("note{i}"), rest);
            if over || gone.contains_pointer() {
                theme::icon(&pa, x.center(), ic::CLOSE, 9.0, if gone.hovered() { c.text } else { c.sub });
            } else {
                pa.text(pos2(q.right() - 11.5, q.top() + 20.0), Align2::RIGHT_CENTER, &n.at, reg(10.0), c.sub);
            }
            let (nid, target) = (n.id, n.target.clone());
            if gone.clicked() {
                pushed.entry(nid).or_default().1 = true;
                acts.push(Box::new(move || crate::notify::remove(Some(nid))));
                self.ctx.request_repaint();
            } else if res.clicked() && !target.is_empty() {
                open_note(nid, target, acts);
            }
        }
        if !away.is_empty() {
            shared::get().notes.retain(|x| !away.contains(&x.id));
            self.ctx.request_repaint();
        }
    }
}

/// Go to the app a notification came from; the notification is done.
pub fn open_note(id: u32, target: String, acts: &mut Acts) {
    let mut s = shared::get();
    s.panel = false;
    s.hud = None;
    s.notes.retain(|x| x.id != id);
    s.unseen &= !s.notes.is_empty();
    drop(s);
    acts.push(Box::new(move || {
        p::launch_with(&target, "");
        crate::notify::remove(Some(id));
    }));
}

fn mode(i: u8) -> &'static str {
    [tr("Hemat", "Saver"), tr("Seimbang", "Balanced"), tr("Performa", "Performance")][i.min(2) as usize]
}
/// What is left of a timer, as 24:59 or 1:04:59.
pub fn left(t: (Instant, u32)) -> String {
    let s = t.0.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// What a slider was last moved to. Every step is a job of its own; whichever comes
/// first sets the newest value, so a late one cannot bring an old value back.
struct Slot(std::sync::atomic::AtomicU32, std::sync::Mutex<()>);
static VOLUME: Slot = Slot(std::sync::atomic::AtomicU32::new(0), std::sync::Mutex::new(()));
static LIGHT: Slot = Slot(std::sync::atomic::AtomicU32::new(0), std::sync::Mutex::new(()));
fn newest(slot: &'static Slot, v: u32, set: fn(u32)) -> Box<dyn FnOnce() + Send> {
    use std::sync::atomic::Ordering::SeqCst;
    slot.0.store(v, SeqCst);
    Box::new(move || {
        let _one = slot.1.lock().unwrap_or_else(|e| e.into_inner());
        set(slot.0.load(SeqCst));
    })
}
/// Change one setting from the panel and save it.
fn change(acts: &mut Acts, f: impl FnOnce(&mut Config) + Send + 'static) {
    acts.push(Box::new(move || {
        let mut n = shared::get().cfg.clone();
        f(&mut n);
        shared::apply(&n);
    }));
}
/// Show or hide the notification side, and remember it.
fn show_side(on: bool, acts: &mut Acts) {
    let mut s = shared::get();
    s.notes_page = on;
    s.unseen &= !on;
    drop(s);
    change(acts, move |n| n.notif_panel_open = on);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn travelling_items_start_and_end_in_their_places() {
        let (day, time) = (pos2(87.3, 15.5), pos2(149.1, 15.5));
        let (to_day, to_time) = (pos2(17.0, 44.0), pos2(17.0, 26.0));
        let gap = time.x - day.x;
        assert!(time_path(time, to_time, gap, 0.0).distance(time) < 0.001);
        assert_eq!(time_path(time, to_time, gap, 1.0), to_time);
        let (a, b) = (Rect::from_min_size(pos2(20.7, 4.5), vec2(63.0, 22.0)), Rect::from_min_size(pos2(114.0, 22.0), vec2(56.0, 22.0)));
        for dip in [false, true] {
            assert_eq!((battery_path(a, b, dip, 0.0), battery_path(a, b, dip, 1.0)), (a, b));
        }
        let mut last = time;
        for i in 1..=100 {
            let t = i as f32 / 100.0;
            let (d, q) = (day.lerp(to_day, way(t)), time_path(time, to_time, gap, t));
            assert!(q.x - d.x > 55.0 || d.y - q.y > 9.0, "the time lies on the date at {t}");
            assert!(q.distance(last) < 6.0, "no jump at {t}");
            last = q;
        }
    }

    #[test]
    fn a_round_button_is_never_cut() {
        let body = Rect::from_min_size(pos2(100.0, 0.0), vec2(W, 230.0));
        for i in 0..4 {
            let q = button(knob(body, i));
            // the date and the time are 110 wide at most, then comes the battery
            let mut room = body;
            room.min.x += PAD + 2.0 + 110.0 + 12.0 + 56.0 + 6.0;
            assert_eq!((strength(q, body, 1.0), strength(q, room, 1.0)), (1.0, 1.0), "at rest it is all there");
            for d in 0..400 {
                let d = d as f32;
                let (mut low, mut left, mut right) = (body, body, body);
                low.max.y -= d;
                left.min.x += d;
                right.max.x -= d;
                for room in [low, left, right] {
                    assert!(strength(q, room, 1.0) == 0.0 || room.contains_rect(q), "button {i} is cut by {room:?}");
                }
            }
        }
    }

    #[test]
    fn items_fill_the_rows_like_text() {
        let (v, rows) = flow(&[("a", 2), ("b", 2), ("c", 4), ("d", 1), ("e", 1), ("f", 4)]);
        assert_eq!(v, [(0, 0), (0, 2), (1, 0), (2, 0), (2, 1), (3, 0)]);
        assert_eq!((rows, flow(&[]).1), (4, 0));
    }

    #[test]
    fn a_carried_tile_lands_where_the_pointer_is() {
        let rest = [("a", 1), ("b", 1), ("c", 2), ("d", 4)];
        for me in [("x", 1), ("y", 2), ("z", 4)] {
            for n in 0..=rest.len() {
                let mut l = rest.to_vec();
                l.insert(n, me);
                let at = cell(flow(&l).0[n], me.1).center();
                assert_eq!(place(&rest, me, at + vec2(4.0, 3.0), n), n, "a small shake changes nothing");
                let to = place(&rest, me, at, 0);
                l.remove(n);
                l.insert(to, me);
                assert!(cell(flow(&l).0[to], me.1).center().distance(at) < 6.1, "it goes where it is held");
            }
        }
    }

    #[test]
    fn every_tile_exists_and_fits() {
        for d in DEFAULT {
            let (n, w) = split(d);
            assert!(ALL.contains(&n) && sizes(n).contains(&w), "{d}");
        }
        let l: Vec<String> = DEFAULT.map(String::from).to_vec();
        assert_eq!(unused(&l).len(), ALL.len() - DEFAULT.len());
        let (at, _) = flow(&l.iter().map(|l| split(l)).collect::<Vec<_>>());
        assert!(at.iter().zip(&l).all(|(a, l)| cell(*a, split(l).1).right() <= W - PAD + 0.1));
    }

    #[test]
    fn the_rest_of_a_timer_reads_like_a_clock() {
        let t = |s| (Instant::now() + Duration::from_secs(s), 1);
        assert_eq!((left(t(1500)), left(t(59)), left(t(3725))), ("25:00".into(), "0:59".into(), "1:02:05".into()));
    }
}
