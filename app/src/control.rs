//! The panel under the Notch: notifications, controls, and the song with the system monitor.
//! Three columns of the same height that never changes. What needs more room, the sound, the
//! timer, the clipboard, grows out of its button over the middle column.

use crate::widgets::Touch as _;
use crate::config::Config;
use crate::glass::Skin;
use crate::motion::{self, Feel, Spring};
use crate::notch::{Cover, NIGHT, SOFT};
use crate::shared::{self, Stats};
use crate::sound::{self, Output, Voice};
use crate::sys::{self, Media};
use crate::theme::{self, alpha, ic, mix, tr};
use crate::wm::{self, Action};
use crate::{meter, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The widest a message or the wide bar gets.
pub const W: f32 = 396.0;
/// The design was drawn on a picture 2000 wide. Its places are used as they are; `S` makes
/// points of them, and the panel begins at `ORIGIN`.
const S: f32 = 0.768;
const ORIGIN: Pos2 = pos2(286.0, 87.0);
const END: Pos2 = pos2(1714.0, 878.0);
/// Size of the panel in points, and the gap to the bar above it.
pub const SIZE: Vec2 = vec2((END.x - ORIGIN.x) * S, (END.y - ORIGIN.y) * S);
pub const NECK: f32 = 15.0;
const ROUND: CornerRadius = CornerRadius::same(12);

/// A place of the design on a panel of any size.
pub fn on(q: Rect, l: f32, t: f32, r: f32, b: f32) -> Rect {
    let k = q.width() / (END.x - ORIGIN.x);
    let at = |x: f32, y: f32| q.min + vec2(x - ORIGIN.x, y - ORIGIN.y) * k;
    Rect::from_min_max(at(l, t), at(r, b))
}

/// The eight quick buttons, and everything that can be one.
pub const QUICK: [&str; 8] = ["capture", "clipboard", "night", "dashboard", "wallpaper", "settings", "timer", "game"];
pub const ALL: [&str; 22] = ["looks", "tasks", "capture", "clipboard", "night", "dashboard", "wallpaper", "settings", "timer", "game", "dark", "mic", "files", "apps", "mission", "search", "cheat", "draw", "running", "lock", "run", "sound"];
/// The list of the user, filled up where it is short or unknown.
pub fn quick(cfg: &Config) -> [&str; 8] {
    std::array::from_fn(|i| cfg.quick_buttons.get(i).and_then(|q| ALL.into_iter().find(|a| a == q)).unwrap_or(QUICK[i]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Sound,
    Mode,
    Timer,
    Clip,
    Looks,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Media,
    Tasks,
    Stats,
    Calendar,
}
const TABS: [Tab; 4] = [Tab::Media, Tab::Tasks, Tab::Stats, Tab::Calendar];

#[derive(Clone, Default)]
struct State {
    page: Option<Page>,
    /// the page that is leaving
    last: Option<Page>,
    /// the button the page grows out of
    from: Option<Rect>,
    tab: Tab,
    /// the power menu is open
    off: bool,
    /// restart or shut down was pressed once
    sure: u8,
    /// the month of the calendar, counted from this one
    month: i32,
    scroll: f32,
    minutes: u32,
    seek: Option<f32>,
    /// the day of the calendar that was pressed
    day: Option<chrono::NaiveDate>,
    /// a task that is being written
    draft: String,
    spots: Vec<(String, p::Rect)>,
    /// those of the picture that is being drawn
    next: Vec<(String, p::Rect)>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static SOUND: Mutex<Vec<Voice>> = Mutex::new(Vec::new());

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    f(STATE.lock().unwrap().get_or_insert_with(Default::default))
}
/// The panel opens on its first page.
pub fn fresh() {
    with(|s| *s = State { minutes: 25, spots: std::mem::take(&mut s.spots), ..Default::default() });
}
/// The list of copies, at once.
pub fn show_clips() {
    with(|s| (s.page, s.last, s.from, s.off) = (Some(Page::Clip), Some(Page::Clip), None, false));
}
/// The keyboard belongs to the panel while this is open.
pub fn typing() -> bool {
    with(|s| s.page == Some(Page::Clip))
}
pub fn lists_programs() -> bool {
    with(|s| s.tab == Tab::Stats)
}
pub fn page_name() -> Option<String> {
    with(|s| if s.off { Some("Off".into()) } else { s.page.map(|p| format!("{p:?}")) })
}
pub fn tab_name() -> String {
    with(|s| format!("{:?}", s.tab))
}
/// Where everything is on the screen, for the tests.
pub fn spots() -> serde_json::Value {
    with(|s| s.spots.iter().map(|(n, r)| (n.clone(), serde_json::json!([r.l, r.t, r.r, r.b]))).collect::<serde_json::Map<_, _>>()).into()
}
pub fn demo(view: &str) {
    fresh();
    with(|s| {
        s.page = match view { "sound" => Some(Page::Sound), "timer" | "running" => Some(Page::Timer), "mode" => Some(Page::Mode), "clips" => Some(Page::Clip), "looks" => Some(Page::Looks), _ => None };
        s.last = s.page;
        s.off = view == "off";
        s.tab = match view { "stats" => Tab::Stats, "calendar" => Tab::Calendar, "tasks" | "focus" => Tab::Tasks, _ => Tab::Media };
    });
    meter::demo();
    PLAYER.lock().unwrap().0 = (view != "empty" && view != "many").then(|| Voice { path: "demo:e".into(), name: tr("Pemutar", "Player").into(), volume: 70, muted: false, playing: true });
    if view == "calendar" {
        let d = |n| chrono::NaiveDate::from_ymd_opt(2026, 12, n).unwrap();
        crate::jot::set(d(30), tr("Kirim laporan ke tim, lalu telepon Ibu", "Send the report to the team, then call Mum"));
        crate::jot::set(d(24), tr("Beli kado", "Buy a present"));
    }
    let v = |n: &str, e: &str, volume, playing| Voice { path: e.into(), name: n.into(), volume, muted: false, playing };
    *SOUND.lock().unwrap() = vec![v("Ember Music", "demo:e", 80, true), v("Raven Browser", "demo:r", 45, true), v("Comet Chat", "demo:c", 100, false), v(tr("Suara Windows", "Windows sounds"), "", 60, false)];
}
pub fn demo_outs() -> Vec<Output> {
    let o = |n: &str, on, glyph| Output { id: n.into(), name: n.into(), on, glyph, made: false };
    vec![o("Speakers", true, ic::SPEAKER), o("Headphones", false, ic::HEADPHONES)]
}
/// The sound of the player whose song is shown, and when it was last moved here.
static PLAYER: Mutex<(Option<Voice>, Option<Instant>)> = Mutex::new((None, None));
pub fn player() -> Option<Voice> {
    PLAYER.lock().unwrap().0.clone()
}
/// Ask Windows how loud it is. What was just set here is newer than the answer.
pub fn ask_player(app_id: Option<&str>) {
    let v = app_id.and_then(sound::player);
    let mut p = PLAYER.lock().unwrap();
    if p.1.is_none_or(|t| t.elapsed().as_millis() > 700) && p.0 != v {
        p.0 = v;
        drop(p);
        crate::pulse::repaint(crate::NOTCH_ID);
    }
}
fn set_player(volume: Option<u32>, muted: bool, acts: &mut Acts) {
    let mut p = PLAYER.lock().unwrap();
    let Some(v) = p.0.as_mut() else { return };
    (v.volume, v.muted) = (volume.unwrap_or(v.volume), muted);
    p.1 = Some(Instant::now());
    acts.push(Box::new(|| {
        // one at a time and always the newest, like the other sliders
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = player() {
            sound::set_voice(&v.path, Some(v.volume), Some(v.muted));
        }
    }));
}
fn load_sound() {
    std::thread::spawn(|| {
        let l = sound::voices();
        *SOUND.lock().unwrap() = l;
        crate::pulse::repaint(crate::NOTCH_ID);
    });
}
pub type Acts = Vec<Box<dyn FnOnce() + Send>>;

/// How a slider sits on its ground.
#[derive(Clone, Copy, PartialEq)]
enum Face {
    /// on a card of its own
    Card,
    /// on what is there already
    Bare,
    /// the same, with its name and number above the bar
    Named(&'static str),
}
/// How much a button with a word asks for.
#[derive(Clone, Copy, PartialEq)]
enum Word {
    Main,
    Plain,
    Quiet,
}
struct Look {
    glyph: &'static str,
    name: &'static str,
    sub: String,
    on: bool,
    can: bool,
}

/// Everything the open panel needs to draw itself.
#[derive(Clone, Copy)]
pub struct Panel<'a> {
    pub ctx: &'a egui::Context,
    /// how strong it is, and how far it is open
    pub a: f32,
    pub o: f32,
    /// it has only just begun to open: everything starts in its place
    pub fresh: bool,
    pub cfg: &'a Config,
    pub st: &'a Stats,
    pub skin: &'a Skin,
    /// it takes clicks
    pub live: bool,
    /// upper left corner, scale, and where the window begins on the screen
    pub at: Pos2,
    pub k: f32,
    pub off: Vec2,
}

/// Shorter ways to draw.
impl Panel<'_> {
    /// Points from a length of the design.
    fn u(&self, v: f32) -> f32 {
        v * S * self.k
    }
    fn q(&self, l: f32, t: f32, r: f32, b: f32) -> Rect {
        Rect::from_min_max(self.p(l, t), self.p(r, b))
    }
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.at + vec2(self.u(x - ORIGIN.x), self.u(y - ORIGIN.y))
    }
    fn semi(&self, s: f32) -> FontId {
        theme::semi(s * self.k)
    }
    fn reg(&self, s: f32) -> FontId {
        theme::reg(s * self.k)
    }
    fn icon(&self, pa: &Painter, at: Pos2, g: &str, s: f32, c: Color32) {
        theme::icon(pa, at, g, s * self.k, c);
    }
    fn hair(&self) -> f32 {
        1.0 / self.ctx.pixels_per_point()
    }
    fn faded(&self, pa: &Painter, a: f32) -> Painter {
        let mut p = pa.clone();
        p.multiply_opacity(a);
        p
    }
    fn spot(&self, name: &str, r: Rect) {
        let k = self.ctx.pixels_per_point();
        let r = r.translate(self.off);
        with(|s| s.next.push((name.into(), p::Rect { l: (r.left() * k) as i32, t: (r.top() * k) as i32, r: (r.right() * k) as i32, b: (r.bottom() * k) as i32 })));
    }
    fn ease(&self, id: Id, on: bool) -> f32 {
        motion::value(self.ctx, id, on as u8 as f32, Feel::Quick, false)
    }
    /// The light of a button. While the panel opens the state behind it may still arrive:
    /// that is no change to look at, unless the pointer is there and made it.
    fn light(&self, res: &Response, key: &str, on: bool) -> f32 {
        motion::value(self.ctx, res.id.with(key), on as u8 as f32, Feel::Quick, self.o < 1.0 && !res.hovered())
    }
    fn press(&self, ui: &mut egui::Ui, q: Rect, key: impl std::hash::Hash, name: &str) -> Response {
        self.spot(name, q);
        ui.touch(q, Id::new(("panel", key)), if self.live { Sense::click() } else { Sense::hover() })
    }
    fn card(&self, pa: &Painter, q: Rect) {
        pa.rect(q, ROUND, self.skin.card, Stroke::new(self.hair(), self.skin.edge), StrokeKind::Inside);
    }
    /// The surface of a button: glass, brighter under the pointer, lavender when it is on.
    /// It gives way under the finger. Returns what is left of it and how much it is on.
    fn surface(&self, pa: &Painter, q: Rect, round: CornerRadius, lit: bool, res: &Response) -> (Rect, f32) {
        self.surface_in(pa, q, round, lit, res, self.skin.lav)
    }
    fn surface_in(&self, pa: &Painter, q: Rect, round: CornerRadius, lit: bool, res: &Response, tint: Color32) -> (Rect, f32) {
        let s = self.skin;
        let on = self.light(res, "lit", lit);
        let over = self.ease(res.id.with("over"), res.hovered());
        let q = q.shrink(2.0 * self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
        pa.rect_filled(q, round, mix(s.card, s.over, over));
        if on > 0.0 {
            pa.rect_filled(q, round, alpha(tint, 0.15 * on));
        }
        pa.rect_stroke(q, round, Stroke::new(self.hair() * (1.0 + 0.6 * on), mix(s.edge, alpha(tint, 0.9), on)), StrokeKind::Inside);
        (q, on)
    }
    /// A small button with a word on it.
    fn button(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, name: &str, say: &str, kind: Word) -> bool {
        let (s, c) = (self.skin, self.skin.c);
        let res = self.press(ui, q, ("word", name), name);
        let round = CornerRadius::same(10);
        let over = self.ease(res.id.with("over"), res.hovered());
        let (f, ink) = match kind {
            Word::Main => {
                let f = q.shrink(2.0 * self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
                pa.rect_filled(f, round, s.lav.lerp_to_gamma(if c.dark { Color32::WHITE } else { Color32::BLACK }, 0.14 * over));
                (f, s.on)
            }
            Word::Plain => (self.surface(pa, q, round, false, &res).0, c.text),
            Word::Quiet => (self.surface(pa, q, round, false, &res).0, mix(c.sub, c.text, over)),
        };
        theme::text(pa, f.center(), Align2::CENTER_CENTER, say, self.semi(11.0), ink, f.width() - 8.0);
        res.clicked()
    }
    /// A sign that answers the pointer, without a surface of its own.
    #[allow(clippy::too_many_arguments)]
    fn sign(&self, ui: &mut egui::Ui, pa: &Painter, at: Pos2, glyph: &str, size: f32, name: &str, tip: &str, [rest, over]: [Color32; 2]) -> bool {
        let q = Rect::from_center_size(at, Vec2::splat(30.0 * self.k));
        let res = self.press(ui, q, ("sign", name), name);
        let (h, d) = (self.ease(res.id.with("over"), res.hovered()), self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
        self.icon(pa, at, glyph, size * (1.0 + 0.08 * h - 0.1 * d), mix(rest, over, h));
        res.on_hover_text(tip).clicked()
    }
    /// A card that fills like a slider: a sign, the bar, the number. Drag, click, or turn the wheel.
    /// The sign is left to the caller; its place comes back.
    #[allow(clippy::too_many_arguments)]
    fn level(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, v: &mut u32, id: &str, dim: bool, unit: &str, face: Face) -> (bool, Pos2) {
        let s = self.skin;
        let named = matches!(face, Face::Named(_));
        let room = if named { 28.0 } else if unit.is_empty() { 66.0 } else { 100.0 };
        let mid = if named { q.top() + q.height() * 0.70 } else { q.center().y };
        let line = Rect::from_min_max(pos2(q.left() + self.u(57.0), mid - self.u(7.5)), pos2(q.right() - self.u(room - 11.0), mid + self.u(7.5)));
        let touch = Rect::from_min_max(pos2(line.left() - self.u(8.0), q.top()), pos2(line.right() + self.u(8.0), q.bottom()));
        self.spot(id, line);
        let res = ui.touch(touch, Id::new(("level", id)), if self.live { Sense::click_and_drag() } else { Sense::hover() });
        let old = *v;
        if let Some(h) = res.interact_pointer_pos().filter(|_| self.live) {
            *v = ((h.x - line.left()) / line.width() * 100.0).round().clamp(0.0, 100.0) as u32;
        } else if self.live && ui.rect_contains_pointer(q) {
            let d: f32 = self.ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y.signum() } else { 0.0 }).sum());
            *v = (*v as f32 + d * 4.0).clamp(0.0, 100.0) as u32;
        }
        let over = self.ease(res.id.with("over"), res.hovered() || res.dragged());
        // under the finger it is exact, from elsewhere it glides
        let t = motion::value(self.ctx, res.id.with("fill"), *v as f32, Feel::Quick, res.dragged() || self.fresh) / 100.0;
        if face == Face::Card {
            self.card(pa, q);
        }
        pa.rect_filled(line, line.height() / 2.0, s.track);
        let r = self.u(10.0);
        let x = line.left() + r + (line.width() - 2.0 * r) * t;
        let fill = Rect::from_min_max(line.min, pos2(x + line.height() / 2.0, line.bottom()));
        if dim { pa.rect_filled(fill, line.height() / 2.0, alpha(s.c.sub, 0.5)); } else { run(pa, fill, [s.bar[0], mix(s.bar[0], s.bar[1], 0.35 + 0.65 * t)]) };
        // the thumb throws a little light
        pa.circle_filled(pos2(x, line.center().y), r * (1.35 + 0.25 * over), alpha(Color32::WHITE, 0.10 + 0.08 * over));
        pa.circle_filled(pos2(x, line.center().y), r * (1.0 + 0.1 * over), Color32::WHITE);
        if !s.c.dark {
            pa.circle_stroke(pos2(x, line.center().y), r * (1.0 + 0.1 * over), Stroke::new(self.hair(), Color32::from_black_alpha(50)));
        }
        if let Face::Named(n) = face {
            let y = q.top() + q.height() * 0.28;
            let w = theme::text(pa, pos2(line.left(), y), Align2::LEFT_CENTER, n, self.semi(12.0), s.c.text, line.width() * 0.7);
            pa.text(pos2(line.left() + w + self.u(12.0), y), Align2::LEFT_CENTER, format!("{v}{unit}"), self.reg(12.0), s.c.sub);
        } else {
            pa.text(pos2(q.right() - self.u(17.0), q.center().y), Align2::RIGHT_CENTER, format!("{v}{unit}"), self.semi(12.0), s.c.text);
        }
        (*v != old, pos2(q.left() + self.u(30.0), q.center().y))
    }
    fn toggle(&self, ui: &mut egui::Ui, pa: &Painter, at: Pos2, on: bool, name: &str) -> bool {
        let s = self.skin;
        let q = Rect::from_center_size(at, vec2(self.u(42.0), self.u(25.0)));
        let res = self.press(ui, q.expand(4.0), ("toggle", name), name);
        let t = self.light(&res, "on", on);
        pa.rect_filled(q, q.height() / 2.0, mix(s.track, s.lav, t));
        let r = q.height() / 2.0 - 2.0;
        pa.circle_filled(pos2(egui::lerp(q.left() + r + 2.0..=q.right() - r - 2.0, t), q.center().y), r, Color32::WHITE);
        res.clicked()
    }
}

/// A bar with round ends whose colour runs from one to the other of `c`.
pub fn run(pa: &Painter, q: Rect, c: [Color32; 2]) {
    let r = q.height() / 2.0;
    if q.width() < 2.0 * r {
        pa.circle_filled(pos2(q.left() + r, q.center().y), r, c[0]);
        return;
    }
    pa.circle_filled(pos2(q.left() + r, q.center().y), r, c[0]);
    pa.circle_filled(pos2(q.right() - r, q.center().y), r, c[1]);
    let mut m = Mesh::default();
    for (x, c) in [(q.left() + r, c[0]), (q.right() - r, c[1])] {
        m.colored_vertex(pos2(x, q.top()), c);
        m.colored_vertex(pos2(x, q.bottom()), c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    pa.add(m);
}
/// Points of a line through `v`, the newest at the right end; `top` is the full height.
fn graph(v: &meter::Row, q: Rect, top: f32) -> Vec<Pos2> {
    let step = q.width() / (meter::LONG - 1) as f32;
    let n = v.len();
    v.iter().enumerate().map(|(i, x)| pos2(q.right() - (n - 1 - i) as f32 * step, q.bottom() - (x / top.max(0.001)).clamp(0.0, 1.0) * q.height())).collect()
}
/// The scale of a graph: it follows what is in it, but a calm line stays calm.
fn scale(v: &meter::Row, least: f32) -> f32 {
    v.iter().copied().fold(least, f32::max) * 1.15
}

impl Panel<'_> {
    fn draw_graph(&self, pa: &Painter, v: &meter::Row, q: Rect, top: f32, c: Color32) {
        let pts = graph(v, q, top);
        if pts.len() < 2 {
            return;
        }
        let mut m = Mesh::default();
        for (i, t) in pts.iter().enumerate() {
            m.colored_vertex(*t, alpha(c, 0.30));
            m.colored_vertex(pos2(t.x, q.bottom()), alpha(c, 0.02));
            if i > 0 {
                let k = i as u32 * 2;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k, k + 1);
            }
        }
        pa.add(m);
        pa.add(egui::Shape::line(pts, Stroke::new(1.5 * self.k, c)));
    }
    /// A ring that is `part` full, from the top clockwise, with round ends.
    fn gauge(&self, pa: &Painter, c: Pos2, part: f32, col: Color32, key: &str) {
        let (r, w) = (self.u(47.0), self.u(8.0));
        // a processor is never still: the ring moves for a change that can be seen on it, the number always
        let id = Id::new(("gauge", key));
        let want = part.clamp(0.0, 1.0) * 100.0;
        let goal = self.ctx.data(|d| d.get_temp::<f32>(id.with("goal"))).filter(|g| !self.fresh && (g - want).abs() < 4.0).unwrap_or(want);
        self.ctx.data_mut(|d| d.insert_temp(id.with("goal"), goal));
        let part = motion::value(self.ctx, id, goal / 10.0, Feel::Quick, self.fresh) / 10.0;
        pa.circle_stroke(c, r, Stroke::new(w, self.skin.track));
        if part < 0.005 {
            return;
        }
        let at = |t: f32| c + Vec2::angled(std::f32::consts::TAU * t - std::f32::consts::FRAC_PI_2) * r;
        let n = (part * 64.0).ceil().max(2.0) as usize;
        pa.add(egui::Shape::line((0..=n).map(|i| at(part * i as f32 / n as f32)).collect(), Stroke::new(w, col)));
        pa.circle_filled(at(0.0), w / 2.0, col);
        pa.circle_filled(at(part), w / 2.0, col);
    }
}

/// The three columns.
impl Panel<'_> {
    pub fn paint(&self, ui: &mut egui::Ui, pa: &Painter, media: Option<&Media>, art: Option<Cover>, picture: Option<&crate::pic::Shown>, acts: &mut Acts) {
        let st = with(|s| {
            s.next.clear();
            s.clone()
        });
        let pa = &self.faded(pa, self.a);
        for x in [753.0, 1247.0] {
            pa.vline(self.p(x, 0.0).x, self.p(0.0, 87.0).y..=self.p(0.0, 878.0).y, Stroke::new(self.hair(), self.skin.edge));
        }
        self.notes(ui, pa, acts);
        self.middle(ui, pa, &st, picture, acts);
        self.right(ui, pa, &st, media, art, acts);
        with(|s| s.spots = std::mem::take(&mut s.next));
    }

    // ------------------------------------------------------------ the left column

    /// What Windows' notification list holds, newest first. A card can be thrown aside.
    fn notes(&self, ui: &mut egui::Ui, pa: &Painter, acts: &mut Acts) {
        /// how far each card has been pushed, in card widths, and whether it was let go
        static PUSHED: Mutex<Option<HashMap<u32, (Spring, bool)>>> = Mutex::new(None);
        let (s, c) = (self.skin, self.skin.c);
        let (list, ok) = {
            let s = shared::get();
            (s.notes.clone(), s.notes_ok)
        };
        if s.pic {
            // beside the tabs on the other side
            self.card(pa, self.q(312.0, 114.0, 727.0, 164.0));
        }
        let bell = self.p(336.0, 139.0);
        self.icon(pa, bell, ic::BELL, 19.0, s.lav);
        if !list.is_empty() && self.cfg.notifications {
            let g = pa.layout_no_wrap(list.len().min(99).to_string(), self.semi(10.0), s.on);
            let q = Rect::from_center_size(bell + vec2(self.u(13.0), -self.u(11.0)), vec2((g.size().x + 8.0 * self.k).max(16.0 * self.k), 16.0 * self.k));
            pa.rect_filled(q.expand(1.5), q.height(), s.base);
            pa.rect_filled(q, q.height() / 2.0, s.lav);
            pa.galley(q.center() - g.size() / 2.0, g, s.on);
        }
        theme::text(pa, self.p(371.0, 139.0), Align2::LEFT_CENTER, tr("Notifikasi", "Notifications"), self.semi(16.0), c.text, self.u(230.0));
        let mut g = PUSHED.lock().unwrap();
        let pushed = g.get_or_insert_with(HashMap::new);
        pushed.retain(|k, _| list.iter().any(|n| n.id == *k));
        if !list.is_empty() && self.cfg.notifications {
            let say = tr("Hapus semua", "Clear all");
            let w = crate::notch::wide(pa, say, &self.semi(12.0));
            let q = Rect::from_min_max(pos2(self.p(713.0, 0.0).x - w - 6.0, self.p(0.0, 122.0).y), self.p(720.0, 156.0));
            let res = self.press(ui, q, "clear", "clear");
            pa.text(self.p(713.0, 139.0), Align2::RIGHT_CENTER, say, self.semi(12.0), mix(s.lav, c.text, self.ease(res.id.with("over"), res.hovered())));
            if res.clicked() {
                list.iter().for_each(|n| pushed.entry(n.id).or_default().1 = true);
                acts.push(Box::new(|| crate::notify::remove(None)));
            }
        }
        // ---- the footer
        let quiet = self.cfg.notif_quiet;
        self.card(pa, self.q(312.0, 785.0, 727.0, 853.0));
        self.icon(pa, self.p(339.0, 819.0), ic::MOON, 15.0, s.lav);
        theme::text(pa, self.p(358.0, 819.0), Align2::LEFT_CENTER, tr("Jangan Ganggu", "Do Not Disturb"), self.semi(12.0), c.text, self.u(116.0));
        if self.toggle(ui, pa, self.p(498.0, 819.0), quiet, "hush") {
            change(acts, move |n| n.notif_quiet = !quiet);
        }
        if self.button(ui, pa, self.q(536.0, 801.0, 709.0, 837.0), "note-settings", tr("Atur Notifikasi", "Notification Settings"), Word::Plain) {
            shared::get().panel = false;
            acts.push(Box::new(|| { p::launch_with("ms-settings:notifications", ""); }));
        }
        let call = shared::get().call.clone();
        let top = if let Some(c) = &call {
            self.call(ui, pa, c, acts);
            377.0
        } else {
            185.0
        };
        let area = self.q(312.0, top, 727.0, 768.0);
        if !self.cfg.notifications || list.is_empty() || !ok {
            let (t, sub) = if !self.cfg.notifications {
                (tr("Daftar notifikasi dimatikan", "The list is turned off"), tr("Nyalakan di Pengaturan, bagian Notch", "Turn it on in Settings, under Notch"))
            } else if !ok {
                (tr("Windows belum memberi izin", "Windows has not given access"), tr("Settings Windows, Privacy, Notifications", "Windows Settings, Privacy, Notifications"))
            } else {
                (tr("Tidak ada notifikasi", "No notifications"), tr("Yang baru muncul di sini", "New ones appear here"))
            };
            if s.pic {
                self.card(pa, Rect::from_center_size(area.center() - vec2(0.0, 9.0 * self.k), vec2(area.width(), 116.0 * self.k)));
            }
            self.icon(pa, area.center() - vec2(0.0, 36.0 * self.k), ic::BELL, 26.0, alpha(c.sub, 0.7));
            theme::text(pa, area.center(), Align2::CENTER_CENTER, t, self.semi(12.0), c.text, area.width());
            theme::text(pa, area.center() + vec2(0.0, 20.0 * self.k), Align2::CENTER_CENTER, sub, self.reg(11.0), c.sub, area.width());
            return;
        }
        // ---- how high each card is, and where it begins
        let gap = self.u(17.0);
        let body = |n: &crate::notify::Note| {
            let mut job = egui::text::LayoutJob::simple(if n.body.is_empty() { n.app.clone() } else { n.body.clone() }, self.reg(11.0), c.sub, self.u(337.0));
            job.wrap.max_rows = 2;
            pa.layout_job(job)
        };
        let mut y = 0.0;
        let cards: Vec<_> = list.iter().map(|n| {
            let g = body(n);
            let high = self.u(46.0) + g.size().y + self.u(66.0);
            let top = y;
            y += high + gap;
            (g, top, high)
        }).collect();
        let long = y - gap;
        let most = (long - area.height()).max(0.0);
        let id = Id::new("notes-scroll");
        let mut at: f32 = self.ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if self.live && ui.rect_contains_pointer(area) {
            at -= self.ctx.input(|i| i.smooth_scroll_delta.y);
        }
        at = at.clamp(0.0, most);
        self.ctx.data_mut(|d| d.insert_temp(id, at));
        if most > 0.0 {
            let h = area.height() * area.height() / long;
            pa.rect_filled(Rect::from_min_size(pos2(area.right() + self.u(9.0), area.top() + (area.height() - h) * at / most), vec2(3.0, h)), 1.5, alpha(c.text, 0.25));
        }
        let pa = pa.with_clip_rect(area.expand(1.0).intersect(pa.clip_rect()));
        let dt = self.ctx.input(|i| i.stable_dt).min(0.034);
        let mut away: Vec<u32> = vec![];
        for (i, (n, (text, top, high))) in list.iter().zip(cards).enumerate() {
            let top = motion::value(self.ctx, Id::new(("note-y", n.id)), top, Feel::Quick, self.fresh);
            let w = area.width();
            let rest = Rect::from_min_size(area.min + vec2(0.0, top - at), vec2(w, high));
            if !rest.intersects(area) {
                if pushed.get(&n.id).is_some_and(|p| p.1) {
                    away.push(n.id);
                }
                continue;
            }
            let res = ui.touch(rest.intersect(area), Id::new(("note", n.id)), if self.live { Sense::click_and_drag() } else { Sense::hover() });
            self.spot(&format!("note{i}"), rest.intersect(area));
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
            let lit = self.ease(res.id.with("over"), res.contains_pointer() && push == 0.0);
            pa.rect(q, ROUND, mix(s.card, s.over, lit * 0.6), Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
            let x = q.left() + self.u(59.0);
            let at = q.left_top() + vec2(self.u(31.0), self.u(32.0));
            match n.chat() {
                Some(tint) => crate::notch::avatar(self.ctx, &pa, at, 13.0 * self.k, n, tint, mix(s.base, c.text, 0.08)),
                None => crate::overlay::win_icon(self.ctx, &pa, Rect::from_center_size(at, Vec2::splat(24.0 * self.k)), &n.target, &n.app, 1.0),
            }
            let t = pa.text(pos2(q.right() - self.u(18.0), q.top() + self.u(31.0)), Align2::RIGHT_CENTER, &n.at, self.reg(11.0), c.sub);
            theme::text(&pa, pos2(x, q.top() + self.u(31.0)), Align2::LEFT_CENTER, &n.title, self.semi(14.0), c.text, t.left() - x - 8.0);
            pa.galley(pos2(x, q.top() + self.u(47.0)), text.clone(), c.sub);
            let y = q.top() + self.u(47.0) + text.size().y + self.u(11.0);
            let (nid, target) = (n.id, n.target.clone());
            // half cut off by the end of the list they are no buttons
            let live = Panel { live: self.live && y > area.top() && y + self.u(35.0) < area.bottom() + 1.0, ..*self };
            let mut bx = x;
            let mut word = |ui: &mut egui::Ui, name: String, say: &str, kind: Word| {
                let w = crate::notch::wide(&pa, say, &self.semi(11.0)) + self.u(28.0);
                let b = Rect::from_min_size(pos2(bx, y), vec2(w, self.u(35.0)));
                bx += w + self.u(12.0);
                live.button(ui, &pa, b, &name, say, kind)
            };
            let open = !target.is_empty() && word(ui, format!("note{i}open"), tr("Buka", "Open"), Word::Main);
            if word(ui, format!("note{i}x"), tr("Hapus", "Dismiss"), Word::Quiet) {
                pushed.entry(nid).or_default().1 = true;
                acts.push(Box::new(move || crate::notify::remove(Some(nid))));
                self.ctx.request_repaint();
            } else if (open || res.clicked()) && !target.is_empty() {
                open_note(nid, target, acts);
            }
        }
        if !away.is_empty() {
            shared::get().notes.retain(|x| !away.contains(&x.id));
            self.ctx.request_repaint();
        }
    }

    // ------------------------------------------------------------ the middle column

    fn middle(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, picture: Option<&crate::pic::Shown>, acts: &mut Acts) {
        let s = self.skin;
        let t = motion::value(self.ctx, Id::new("cc-page"), st.page.is_some() as u8 as f32, Feel::Normal, self.fresh);
        // tall pages take the banner's place too
        let tall = |p: Page| matches!(p, Page::Clip | Page::Sound | Page::Looks);
        let gone = if st.page.or(st.last).is_some_and(tall) { (t / 0.7).min(1.0) } else { 0.0 };
        if gone < 1.0 {
            self.banner(ui, &self.faded(pa, 1.0 - gone), st, picture);
        }
        if t < 0.7 {
            let g = self.faded(pa, 1.0 - (t / 0.7).min(1.0));
            let me = Panel { live: self.live && st.page.is_none() && !st.off, ..*self };
            me.grid(ui, &g, acts);
        }
        if let (Some(page), true) = (st.page.or(st.last), t > 0.0) {
            // the page grows out of the button it belongs to, and goes back into it
            let full = if tall(page) { self.q(780.0, 114.0, 1220.0, 853.0) } else { self.q(780.0, 357.0, 1220.0, 853.0) };
            let from = st.from.unwrap_or(full.shrink(18.0));
            let q = Rect::from_min_max(from.min + (full.min - from.min) * t, from.max + (full.max - from.max) * t);
            let k = (t * 4.0).min(1.0);
            self.faded(pa, k).rect(q, ROUND, s.card, Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
            let inner = self.faded(pa, ((t - 0.3) / 0.7).clamp(0.0, 1.0)).with_clip_rect(q.intersect(pa.clip_rect()));
            let me = Panel { live: self.live && st.page.is_some(), ..*self };
            me.page(ui, &inner, full, page, st, acts);
        }
        if st.page.is_none() && t == 0.0 && st.last.is_some() {
            with(|s| s.last = None);
        }
        self.power(ui, pa, st, acts);
    }

    /// Time, date and battery on the picture the user chose.
    fn banner(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, picture: Option<&crate::pic::Shown>) {
        let s = self.skin;
        let q = self.q(780.0, 114.0, 1220.0, 335.0);
        let dark = theme::hex(0x0E1019);
        let mut veil = 0.62;
        match picture.filter(|_| self.cfg.notch_pic.layout != "full") {
            Some(i) => {
                let uv = crate::pic::part(i.size(), q, q.size(), &self.cfg.notch_pic, pos2(0.62, 0.5));
                pa.rect_filled(q, ROUND, dark);
                i.paint(pa, q, ROUND, uv, self.cfg.notch_pic.opacity as f32 / 100.0 * i.there(self.ctx));
                veil = i.veil(dark, theme::hex(0xD5D6E2), 1.0).max(0.5);
            }
            None => {
                pa.rect_filled(q, ROUND, dark);
                crate::pic::shade(pa, q, ROUND, mix(s.lav, theme::hex(0x3A3F8F), 0.45), true, |t| 0.10 + 0.42 * t);
            }
        }
        // dark behind the letters, clear where the picture is worth seeing
        crate::pic::shade(pa, q, ROUND, dark, false, |t| veil * (1.0 - crate::pic::soft(t, 0.34, 0.80)));
        crate::pic::shade(pa, q, ROUND, dark, true, |t| 0.42 * crate::pic::soft(t, 0.45, 1.0));
        pa.rect_stroke(q, ROUND, Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
        let (day, time) = crate::notch::when(self.cfg);
        pa.text(self.p(799.0, 220.0), Align2::LEFT_CENTER, time, self.semi(28.0), Color32::WHITE);
        pa.text(self.p(800.0, 254.0), Align2::LEFT_CENTER, day, self.reg(14.0), theme::hex(0xD5D6E2));
        if let Some((v, plugged)) = self.st.battery {
            let low = !plugged && (v as u32) < self.cfg.low_battery_threshold;
            let tint = if low { theme::hex(0xFF8A80) } else { theme::hex(0x7FE0A0) };
            let g = pa.layout_no_wrap(format!("{v}%"), self.semi(11.0), tint);
            let b = Rect::from_min_size(self.p(800.0, 282.0), vec2(self.u(53.0) + g.size().x, self.u(33.0)));
            pa.rect(b, b.height() / 2.0, mix(dark, tint, 0.16), Stroke::new(self.hair(), alpha(tint, 0.35)), StrokeKind::Inside);
            crate::notch::cell(pa, Rect::from_center_size(b.left_center() + vec2(self.u(24.0), 0.0), vec2(20.0, 10.0) * self.k * 0.85), self.k * 0.85, v as f32, plugged, tint, tint);
            pa.galley(pos2(b.left() + self.u(42.0), b.center().y - g.size().y / 2.0), g, tint);
        }
        // the view of this hour says when the sun goes, or comes back
        if let (true, Some((up, down))) = (self.cfg.notch_pic.file == crate::pic::HOUR, crate::day::now().1) {
            let (sun, h) = (crate::day::now().0, |h: f32| crate::notch::hour(self.cfg, h));
            let t = if sun.up() { format!("{} {}", tr("Terbenam", "Sunset"), h(down)) } else { format!("{} {}", tr("Terbit", "Sunrise"), h(up)) };
            let g = pa.layout_no_wrap(t, self.semi(11.0), Color32::WHITE);
            let b = Rect::from_min_max(self.p(1203.0, 315.0) - g.size() - vec2(16.0, 6.0) * self.k, self.p(1203.0, 315.0));
            pa.rect_filled(b, 10.0, alpha(dark, 0.66));
            pa.galley(b.min + vec2(8.0, 3.0) * self.k, g, Color32::WHITE);
        }
        let me = Panel { live: self.live && !matches!(st.page, Some(Page::Clip | Page::Sound | Page::Looks)), ..*self };
        let b = self.q(1119.0, 132.0, 1157.0, 170.0);
        let res = me.press(ui, b, "looks", "looks");
        let over = self.ease(res.id.with("over"), res.hovered());
        pa.rect(b.shrink(1.5 * self.ease(res.id.with("down"), res.is_pointer_button_down_on())), CornerRadius::same(10), mix(alpha(dark, 0.62), mix(dark, s.lav, 0.45), over), Stroke::new(self.hair(), Color32::from_white_alpha(40)), StrokeKind::Inside);
        self.icon(pa, b.center(), ic::PALETTE, 14.0, Color32::WHITE);
        if res.on_hover_text(tr("Look: ganti suasana", "Looks: change the mood")).clicked() {
            self.open(Page::Looks, b);
        }
        let b = self.q(1165.0, 132.0, 1203.0, 170.0);
        let res = me.press(ui, b, "off", "off");
        let over = self.ease(res.id.with("over"), res.hovered() || st.off);
        pa.rect(b.shrink(1.5 * self.ease(res.id.with("down"), res.is_pointer_button_down_on())), CornerRadius::same(10), mix(alpha(dark, 0.62), theme::hex(0x4A2A38), over), Stroke::new(self.hair(), Color32::from_white_alpha(40)), StrokeKind::Inside);
        self.icon(pa, b.center(), ic::POWER, 14.0, Color32::WHITE);
        if res.on_hover_text(tr("Daya", "Power")).clicked() {
            with(|s| (s.off, s.sure) = (!s.off, 0));
            self.ctx.request_repaint();
        }
    }

    /// Lock, sleep, restart, shut down: a small card at the power button. Nothing else moves.
    fn power(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let t = motion::value(self.ctx, Id::new("cc-off"), st.off as u8 as f32, Feel::Quick, self.fresh);
        if t <= 0.0 {
            return;
        }
        let full = self.q(1003.0, 178.0, 1203.0, 374.0);
        // it comes out of the button above it
        let q = Rect::from_min_max(pos2(egui::lerp(full.right() - 40.0..=full.left(), t), full.top()), pos2(full.right(), egui::lerp(full.top() + 20.0..=full.bottom(), t)));
        let pa = self.faded(pa, (t * 1.6).min(1.0)).with_clip_rect(q.expand(30.0).intersect(pa.clip_rect()));
        theme::shadow(&pa, q, 12, 120);
        pa.rect(q, ROUND, mix(s.base, c.text, 0.06), Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
        let pa = pa.with_clip_rect(q.intersect(pa.clip_rect()));
        let me = Panel { live: self.live && st.off, ..*self };
        if me.live {
            ui.touch(full, Id::new("off-ground"), Sense::click()); // nothing behind it hears a click
        }
        let list = [(ic::LOCK, tr("Kunci", "Lock")), (ic::MOON, tr("Tidur", "Sleep")), (ic::RESET, tr("Mulai ulang", "Restart")), (ic::POWER, tr("Matikan", "Shut down"))];
        for (i, (g, name)) in list.into_iter().enumerate() {
            let y = 185.0 + i as f32 * 46.0;
            let r = self.q(1010.0, y, 1196.0, y + 44.0);
            let res = me.press(ui, r, ("off", i), &format!("off{i}"));
            let sure = st.sure == i as u8 + 1;
            let (over, hot) = (self.ease(res.id.with("over"), res.hovered()), self.ease(res.id.with("sure"), sure));
            pa.rect_filled(r, 10.0, mix(alpha(s.over, over), theme::hex(0xB3312B), hot));
            let fg = mix(c.text, Color32::WHITE, hot);
            self.icon(&pa, r.left_center() + vec2(self.u(24.0), 0.0), g, 13.0, fg);
            theme::text(&pa, r.left_center() + vec2(self.u(46.0), 0.0), Align2::LEFT_CENTER, if sure { tr("Klik lagi", "Click again") } else { name }, self.semi(12.0), fg, self.u(134.0));
            if res.clicked() {
                if i < 2 || sure {
                    shared::get().panel = false;
                    acts.push(Box::new(move || sys::power(i)));
                } else {
                    with(|s| s.sure = i as u8 + 1); // restart and shut down ask once more
                }
            }
        }
        // a click beside it closes it, and only that
        let away = self.ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.latest_pos()).flatten()).is_some_and(|h| !full.contains(h) && !self.q(1165.0, 132.0, 1203.0, 170.0).contains(h));
        if st.off && away {
            with(|s| (s.off, s.sure) = (false, 0));
        }
    }

    fn look(&self, id: &str) -> Look {
        let (radios, ssid, power, mic, awake, night, timer) = {
            let s = shared::get();
            (s.radios, s.ssid.clone(), s.power, s.mic, s.awake, s.night, s.clock())
        };
        let yes = |b: bool| if b { tr("Nyala", "On") } else { tr("Mati", "Off") };
        // radios, power mode and microphone arrive together, a moment after the first panel
        // opens; until then a tile has only its name
        let none = if power.is_none() { "" } else { tr("Tidak ada", "Not available") };
        let l = |glyph, name, sub: &str, on, can| Look { glyph, name, sub: sub.into(), on, can };
        let go = |glyph, name, sub: &str| Look { glyph, name, sub: sub.into(), on: false, can: true };
        match id {
            "wifi" => l(ic::WIFI, "Wi-Fi", if radios.wifi == Some(true) && !ssid.is_empty() { &ssid } else { radios.wifi.map(yes).unwrap_or(none) }, radios.wifi == Some(true), radios.wifi.is_some()),
            "bluetooth" => l(ic::BLUETOOTH, "Bluetooth", radios.bluetooth.map(yes).unwrap_or(none), radios.bluetooth == Some(true), radios.bluetooth.is_some()),
            "power" => l([ic::SPEED_LOW, ic::SPEED, ic::SPEED_HIGH][power.unwrap_or(1).min(2) as usize], tr("Mode Daya", "Power mode"), power.map(mode).unwrap_or(none), power == Some(2), power.is_some()),
            "awake" => l(ic::CUP, tr("Layar Nyala", "Keep awake"), yes(awake), awake, true),
            "night" => l(ic::MOON, tr("Mode Malam", "Night light"), if night { tr("Nyala, sampai LaneKit ditutup", "On, until LaneKit is closed") } else { tr("Warna layar lebih hangat", "Warmer colours") }, night, true),
            "dashboard" => go(ic::BOARD, tr("Dasbor", "Dashboard"), tr("Grafik dan program yang berjalan", "Graphs and programs")),
            "settings" => go(ic::GEAR, tr("Pengaturan", "Settings"), tr("Pengaturan LaneKit", "LaneKit settings")),
            "dark" => { let d = self.skin.c.dark; go(if d { ic::MOON } else { ic::SUN }, if d { tr("Gelap", "Dark") } else { tr("Terang", "Light") }, tr("Tampilan", "Appearance")) }
            "game" => l(ic::GAME, tr("Mode Game", "Game mode"), if self.cfg.shortcuts_enabled { tr("Jeda semua pintasan", "Pause every shortcut") } else { tr("Pintasan dijeda", "Shortcuts paused") }, !self.cfg.shortcuts_enabled, true),
            "mic" => l(ic::MIC, tr("Mikrofon", "Microphone"), match mic { None => none, Some((true, true)) => tr("Dibisukan", "Muted"), Some((true, _)) => tr("Bisu, mic lain nyala", "Muted, others on"), _ => tr("Nyala", "On") }, mic.is_some_and(|m| m.0), mic.is_some()),
            "timer" => l(ic::TIMER, "Timer", &timer.map(left).unwrap_or(tr("Hitung mundur", "Count down").into()), timer.is_some(), true),
            "capture" => go(ic::CAMERA, tr("Tangkap", "Capture"), tr("Pilih area layar", "Pick an area")),
            "clipboard" => go(ic::CLIPBOARD, "Clipboard", tr("Riwayat salinan", "What you copied")),
            "files" => go(ic::FOLDER, "Files", tr("Buka", "Open")),
            "wallpaper" => go(ic::PICTURE, "Wallpaper", tr("Ganti gambar", "Change the picture")),
            "apps" => go(ic::APPS, tr("Aplikasi", "Apps"), tr("Semua aplikasi", "Every app")),
            "mission" => go(ic::DESKTOPS, "Mission", "Mission Control"),
            "search" => go(ic::SEARCH, tr("Cari", "Search"), tr("Aplikasi dan file", "Apps and files")),
            "cheat" => go(ic::KEYBOARD, tr("Pintasan", "Shortcuts"), tr("Daftar tombol", "Every key")),
            "draw" => go(ic::EDIT, tr("Coret", "Draw"), tr("Gambar di layar", "Draw on the screen")),
            "running" => go(ic::LAYERS, tr("Berjalan", "Running"), tr("Semua yang berjalan", "Everything that runs")),
            "lock" => go(ic::LOCK, tr("Kunci", "Lock"), tr("Kunci layar", "Lock the screen")),
            "looks" => go(ic::PALETTE, "Look", tr("Wallpaper dan warna sekali klik", "Wallpaper and colours in one click")),
            "tasks" => go(ic::TASKS, tr("Tugas", "Tasks"), tr("Daftar tugas dan fokus", "Tasks and focus")),
            "run" => go(ic::TERMINAL, tr("Jalankan", "Run"), tr("Ketik perintah", "Type a command")),
            _ => go(ic::MIXER, tr("Suara", "Sound"), tr("Speaker dan suara tiap aplikasi", "Speakers, and how loud each app is")),
        }
    }

    /// What a press on a button does.
    fn act(&self, id: &str, q: Rect, acts: &mut Acts) {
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
            "sound" => self.open(Page::Sound, q),
            "looks" => self.open(Page::Looks, q),
            "tasks" => with(|s| s.tab = Tab::Tasks),
            "clipboard" if self.cfg.plugin_clipboard => {
                self.open(Page::Clip, q);
                acts.push(Box::new(crate::pulse::take_keys));
            }
            "clipboard" => leave(Action::Clipboard, acts),
            "awake" => {
                let mut s = shared::get();
                s.awake = !s.awake;
            }
            "night" => {
                let on = !shared::get().night;
                shared::get().night = on;
                sys::night(on);
            }
            "dashboard" => with(|s| s.tab = Tab::Stats),
            "mic" => {
                acts.push(Box::new(sound::swap_mic));
            }
            "game" => { let v = !self.cfg.shortcuts_enabled; change(acts, move |n| n.shortcuts_enabled = v) }
            "dark" => { let v = if self.skin.c.dark { "light" } else { "dark" }; change(acts, move |n| n.color_mode = v.into()) }
            "files" => {
                shared::get().panel = false;
                acts.push(Box::new(|| { p::launch("@files"); }));
            }
            "lock" => {
                shared::get().panel = false;
                acts.push(Box::new(|| sys::power(0)));
            }
            "settings" => leave(Action::Settings, acts),
            "capture" => leave(Action::Capture, acts),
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
    fn open(&self, page: Page, from: Rect) {
        if page == Page::Sound {
            load_sound();
        }
        with(|s| { s.page = Some(page); s.last = s.page; s.from = Some(from); s.scroll = 0.0; });
        self.ctx.request_repaint();
    }
    fn back(&self) {
        if typing() {
            std::thread::spawn(crate::pulse::give_keys);
            // called by its shortcut the list came alone, and it goes with everything around it
            if with(|s| s.from.is_none()) {
                shared::get().panel = false;
                return self.ctx.request_repaint();
            }
        }
        with(|s| s.page = None);
        self.ctx.request_repaint();
    }

    fn grid(&self, ui: &mut egui::Ui, pa: &Painter, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        for (i, id) in ["wifi", "bluetooth", "power", "awake"].into_iter().enumerate() {
            let (x, y) = (780.0 + (i % 2) as f32 * 228.0, 357.0 + (i / 2) as f32 * 75.0);
            let q = self.q(x, y, x + 212.0, y + 58.0);
            let l = self.look(id);
            let me = Panel { live: self.live && l.can, ..*self };
            let res = me.press(ui, q, id, id);
            // the network and the devices behind the switch
            let to = match id { "wifi" => "ms-availablenetworks:", "bluetooth" => "ms-settings:bluetooth", _ => "" };
            let arrow = Rect::from_min_max(pos2(q.right() - self.u(38.0), q.top()), q.max);
            let more = (!to.is_empty()).then(|| me.press(ui, arrow, ("more", id), &format!("{id}>")));
            // the fast mode costs power: it is on in another colour
            let tint = if id == "power" { s.amber } else { s.lav };
            let (f, on) = self.surface_in(pa, q, ROUND, l.on, &res, tint);
            let k = if l.can { 1.0 } else { 0.45 };
            let glyph = if id == "power" { mix(s.lav, tint, on) } else { mix(c.sub, tint, on) };
            self.icon(pa, f.left_center() + vec2(self.u(29.0), 0.0), l.glyph, 16.0, alpha(glyph, k));
            let near = res.contains_pointer() || more.as_ref().is_some_and(|m| m.hovered());
            let shown = more.as_ref().map_or(0.0, |m| self.ease(m.id.with("near"), near && l.can));
            let w = f.width() - self.u(58.0) - self.u(30.0) * shown;
            let up = if l.sub.is_empty() { 0.0 } else { self.u(10.5) };
            theme::text(pa, f.left_center() + vec2(self.u(51.0), -up), Align2::LEFT_CENTER, l.name, self.semi(12.0), alpha(c.text, k), w);
            theme::text(pa, f.left_center() + vec2(self.u(51.0), self.u(10.5)), Align2::LEFT_CENTER, &l.sub, self.reg(11.0), alpha(if id == "power" { mix(c.sub, tint, on) } else { c.sub }, k), w);
            if let Some(m) = more {
                let over = self.ease(m.id.with("over"), m.hovered());
                self.icon(pa, arrow.center() + vec2(1.5 * over, 0.0), ic::RIGHT, 9.0, alpha(mix(c.sub, c.text, over), shown));
                if m.on_hover_text(tr("Jaringan dan perangkat", "Networks and devices")).clicked() || res.secondary_clicked() {
                    shared::get().panel = false;
                    acts.push(Box::new(move || { p::launch_with(to, ""); }));
                    continue;
                }
            }
            if res.clicked() {
                self.act(id, q, acts);
            }
        }
        // ---- volume and brightness
        self.card(pa, self.q(780.0, 508.0, 1220.0, 646.0));
        self.volume(ui, pa, self.q(780.0, 511.0, 1220.0, 575.0), true, acts);
        self.brightness(ui, pa, self.q(780.0, 576.0, 1220.0, 640.0), acts);
        // ---- eight quick buttons
        for (i, id) in quick(self.cfg).into_iter().enumerate() {
            let (x, y) = (780.0 + (i % 4) as f32 * 114.0, 664.0 + (i / 4) as f32 * 103.0);
            let q = self.q(x, y, x + 98.0, y + 86.0);
            let l = self.look(id);
            let me = Panel { live: self.live && l.can, ..*self };
            let res = me.press(ui, q, ("quick", i), id);
            let (f, on) = self.surface(pa, q, ROUND, l.on, &res);
            let k = if l.can { 1.0 } else { 0.45 };
            let up = self.ease(res.id.with("over"), res.hovered());
            self.icon(pa, f.center() - vec2(0.0, self.u(12.0) + up), l.glyph, 17.0, alpha(mix(mix(c.sub, c.text, 0.35 + 0.65 * up), s.lav, on), k));
            // a running timer says what is left
            let name = if id == "timer" && l.on { l.sub.as_str() } else { l.name };
            theme::text(pa, f.center() + vec2(0.0, self.u(19.0)), Align2::CENTER_CENTER, name, self.reg(11.0), alpha(c.text, k), f.width() - 6.0);
            if res.on_hover_text(if l.sub.is_empty() { l.name.to_string() } else { format!("{}: {}", l.name, l.sub) }).clicked() {
                self.act(id, q, acts);
            }
        }
    }

    /// The sign opens the sound of every app; in that page it mutes.
    fn volume(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, mixer: bool, acts: &mut Acts) {
        let c = self.skin.c;
        let (mut v, muted) = shared::get().volume;
        let (new, at) = self.level(ui, pa, q, &mut v, "volume", muted, "", if mixer { Face::Named("Volume") } else { Face::Card });
        if new {
            shared::get().volume = (v, false);
            acts.push(newest(&VOLUME, v, sys::set_volume));
            self.ctx.request_repaint();
        }
        let glyph = if muted || v == 0 { ic::MUTE } else { ic::VOLUME };
        if mixer {
            if self.sign(ui, pa, at, glyph, 16.0, "mixer", tr("Speaker dan suara tiap aplikasi", "Speakers, and how loud each app is"), [c.sub, c.text]) {
                self.open(Page::Sound, q);
            }
            self.speaker(ui, pa, q, acts);
        } else if self.sign(ui, pa, at, glyph, 16.0, "mute", tr("Bisukan", "Mute"), [c.sub, c.text]) {
            shared::get().volume.1 = !muted;
            acts.push(Box::new(sys::toggle_mute));
        }
    }

    /// The speaker in use, beside the word Volume. One click plays on the other one.
    fn speaker(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let (outs, chosen) = { let s = shared::get(); (s.outs.clone(), s.cfg.speakers.clone()) };
        let Some(now) = outs.iter().find(|o| o.on) else { return };
        let to = sound::other(&outs, &chosen).map(|i| outs[i].short(&outs).to_string());
        let name = now.short(&outs);
        let end = if to.is_some() { self.u(55.0) } else { self.u(41.0) };
        let w = (crate::notch::wide(pa, name, &self.reg(11.0)) + end).min(q.width() * 0.48);
        let at = Rect::from_min_size(pos2(q.right() - self.u(17.0) - w, q.top() + q.height() * 0.28 - self.u(12.0)), vec2(w, self.u(24.0)));
        self.spot("speaker", at);
        // it hears drags too, or the slider behind it would
        let res = ui.touch(at, Id::new("panel-speaker"), if self.live { Sense::click_and_drag() } else { Sense::hover() });
        let (f, _) = self.surface(pa, at, CornerRadius::same((at.height() / 2.0) as u8), false, &res);
        let over = self.ease(res.id.with("over"), res.hovered());
        self.icon(pa, f.left_center() + vec2(self.u(14.5), 0.0), now.glyph, 11.0, mix(c.sub, s.lav, over));
        theme::text(pa, f.left_center() + vec2(self.u(28.0), 0.0), Align2::LEFT_CENTER, name, self.reg(11.0), mix(c.sub, c.text, 0.4 + 0.6 * over), f.width() - end + 1.0);
        let Some(to) = to else { return };
        self.icon(pa, f.right_center() - vec2(self.u(14.0), 0.0), ic::SWAP, 9.5, mix(c.sub, s.lav, over));
        if res.on_hover_text(format!("{} {to}", tr("Pindah ke", "Switch to"))).clicked() {
            acts.push(Box::new(sound::swap));
        }
    }

    fn brightness(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect, acts: &mut Acts) {
        let c = self.skin.c;
        let (now, known) = {
            let s = shared::get();
            (s.brightness, s.power.is_some())
        };
        let Some(mut b) = now else {
            theme::text(pa, q.center(), Align2::CENTER_CENTER, if known { tr("Kecerahan layar ini tidak bisa diatur", "This screen's brightness cannot be set") } else { tr("Kecerahan", "Brightness") }, self.reg(11.0), c.sub, q.width() - 16.0);
            return;
        };
        let (new, at) = self.level(ui, pa, q, &mut b, "brightness", false, "", Face::Named(tr("Kecerahan", "Brightness")));
        self.icon(pa, at, ic::SUN, 16.0, c.sub);
        if new {
            let b = b.max(1);
            shared::get().brightness = Some(b);
            acts.push(newest(&LIGHT, b, |b| { sys::set_brightness(b); }));
            self.ctx.request_repaint();
        }
    }

    // ----------------------------------------------------------- the pages

    fn page(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, page: Page, st: &State, acts: &mut Acts) {
        let c = self.skin.c;
        if self.live {
            ui.touch(r, Id::new("page-ground"), Sense::click()); // nothing behind it hears a click
        }
        if page == Page::Clip {
            match crate::finder::clip_list(self.ctx, ui, pa, r, c, 1.0, self.live) {
                crate::finder::Asked::Nothing => {}
                crate::finder::Asked::Close => self.back(),
                crate::finder::Asked::Paste(i) => {
                    shared::get().panel = false;
                    acts.push(Box::new(move || {
                        crate::pulse::give_keys();
                        crate::finder::paste(i);
                    }));
                }
            }
            if self.sign(ui, pa, pos2(r.left() + self.u(32.0), r.top() + 28.0), ic::ARROW_LEFT, 13.0, "back", tr("Kembali", "Back"), [c.sub, c.text]) {
                self.back();
            }
            return;
        }
        let x0 = r.left() + self.u(18.0);
        let w = r.width() - self.u(36.0);
        let y = r.top() + self.u(30.0);
        let title = match page { Page::Sound => tr("Suara", "Sound"), Page::Looks => "Look", Page::Mode => tr("Mode Daya", "Power mode"), _ => "Timer" };
        let b = Rect::from_min_size(pos2(r.left() + 6.0, y - self.u(20.0)), vec2(self.u(200.0), self.u(40.0)));
        let res = self.press(ui, b, "back", "back");
        let over = self.ease(res.id.with("over"), res.hovered());
        self.icon(pa, pos2(x0 + 7.0 - 1.5 * over, y), ic::ARROW_LEFT, 12.0, mix(c.sub, c.text, over));
        pa.text(pos2(x0 + 24.0 * self.k, y), Align2::LEFT_CENTER, title, self.semi(14.0), c.text);
        if res.clicked() {
            self.back();
        }
        let at = pos2(x0, r.top() + self.u(60.0));
        match page {
            Page::Sound => self.sound(ui, pa, Rect::from_min_max(at, r.max - vec2(self.u(18.0), self.u(14.0))), st, acts),
            Page::Mode => self.mode(ui, pa, at, w, acts),
            Page::Looks => self.looks(ui, pa, at, w, acts),
            _ => self.timer(ui, pa, at, w, st),
        }
    }

    fn mode(&self, ui: &mut egui::Ui, pa: &Painter, at: Pos2, w: f32, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let now = shared::get().power;
        let subs = [tr("Baterai lebih awet", "The battery lasts longer"), tr("Cocok untuk sehari-hari", "Right for most days"), tr("Paling cepat, lebih boros", "Fastest, uses more power")];
        for i in 0..3u8 {
            let q = Rect::from_min_size(at + vec2(0.0, i as f32 * self.u(84.0)), vec2(w, self.u(72.0)));
            let res = self.press(ui, q, ("mode", i), &format!("mode{i}"));
            let (f, on) = self.surface(pa, q, ROUND, now == Some(i), &res);
            self.icon(pa, f.left_center() + vec2(self.u(32.0), 0.0), [ic::SPEED_LOW, ic::SPEED, ic::SPEED_HIGH][i as usize], 17.0, mix(c.sub, s.lav, on));
            theme::text(pa, f.left_center() + vec2(self.u(60.0), -self.u(11.0)), Align2::LEFT_CENTER, mode(i), self.semi(12.0), c.text, w - self.u(110.0));
            theme::text(pa, f.left_center() + vec2(self.u(60.0), self.u(12.0)), Align2::LEFT_CENTER, subs[i as usize], self.reg(11.0), c.sub, w - self.u(110.0));
            self.icon(pa, f.right_center() - vec2(self.u(26.0), 0.0), ic::CHECK, 12.0, alpha(s.lav, on));
            if res.clicked() {
                shared::get().power = Some(i);
                acts.push(Box::new(move || {
                    sys::set_power_mode(i);
                    shared::get().power = sys::power_mode();
                    crate::pulse::repaint(crate::NOTCH_ID);
                }));
            }
        }
    }

    fn sound(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, st: &State, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let voices = SOUND.lock().unwrap().clone();
        let (outs, chosen) = { let s = shared::get(); (s.outs.clone(), s.cfg.speakers.clone()) };
        let two = sound::pair(&outs, &chosen);
        let (line, big) = (self.u(48.0), self.u(57.0));
        self.volume(ui, pa, Rect::from_min_size(r.min, vec2(r.width(), big)), false, acts);
        // the rest moves when there is more than fits
        let area = Rect::from_min_max(pos2(r.left(), r.top() + big + self.u(12.0)), r.max);
        let long = outs.len() as f32 * (line + self.u(8.0)) + if voices.is_empty() { 0.0 } else { self.u(44.0) + voices.len() as f32 * (big + self.u(8.0)) };
        let most = (long - area.height()).max(0.0);
        let mut scroll = st.scroll.min(most);
        // the wheel over a slider belongs to the slider
        let over_name = self.ctx.input(|i| i.pointer.latest_pos()).is_some_and(|h| area.contains(h) && h.x < r.left() + self.u(150.0));
        if self.live && over_name {
            scroll = (scroll - self.ctx.input(|i| i.smooth_scroll_delta.y)).clamp(0.0, most);
        }
        if scroll != st.scroll {
            with(|s| s.scroll = scroll);
        }
        let pa = &pa.with_clip_rect(area.expand(1.0).intersect(pa.clip_rect()));
        let mut y = area.top() - scroll;
        let live = |q: Rect| Panel { live: self.live && area.expand(2.0).contains_rect(q), ..*self };
        for (i, o) in outs.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), line));
            let res = live(q).press(ui, q, ("out", i), &format!("out{i}"));
            let (f, on) = self.surface(pa, q, ROUND, o.on, &res);
            self.icon(pa, f.left_center() + vec2(self.u(26.0), 0.0), o.glyph, 14.0, mix(c.sub, s.lav, on));
            let more = outs.len() > 2;
            theme::text(pa, f.left_center() + vec2(self.u(52.0), 0.0), Align2::LEFT_CENTER, &o.name, self.semi(12.0), c.text, f.width() - self.u(if more { 128.0 } else { 100.0 }));
            self.icon(pa, f.right_center() - vec2(self.u(24.0), 0.0), ic::CHECK, 11.0, alpha(s.lav, on));
            // with three or more, this says which two the quick switch goes between
            if more {
                let mine = two.contains(&i);
                let ink = if mine { [s.lav, c.text] } else { [alpha(c.sub, 0.45), c.text] };
                if live(q).sign(ui, pa, f.right_center() - vec2(self.u(54.0), 0.0), ic::SWAP, 11.0, &format!("swap{i}"), if mine { tr("Ikut tombol ganti speaker", "Part of the quick switch") } else { tr("Pakai di tombol ganti speaker", "Use it for the quick switch") }, ink) && !mine {
                    // the new one, and of the two before the one that plays or else the first
                    let keep = two.iter().find(|t| outs[**t].on).or(two.first()).map(|t| outs[*t].id.clone());
                    let l: Vec<String> = keep.into_iter().chain([o.id.clone()]).collect();
                    change(acts, move |n| n.speakers = l);
                }
            }
            if res.clicked() && !o.on {
                let id = o.id.clone();
                acts.push(Box::new(move || { sound::use_output(&id); }));
            }
            y += line + self.u(8.0);
        }
        if voices.is_empty() {
            return;
        }
        pa.text(pos2(r.left() + 2.0, y + self.u(20.0)), Align2::LEFT_CENTER, tr("Aplikasi", "Apps"), self.semi(12.0), c.sub);
        y += self.u(44.0);
        for (i, v) in voices.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + self.u(150.0), y), vec2(r.width() - self.u(150.0), big));
            let icon = Rect::from_center_size(pos2(r.left() + self.u(18.0), q.center().y), Vec2::splat(24.0 * self.k));
            let k = if v.playing { 1.0 } else { 0.6 };
            if v.path.is_empty() { self.icon(pa, icon.center(), ic::BELL, 15.0, c.sub) } else { crate::overlay::win_icon(self.ctx, pa, icon, &v.path, &v.name, k) }
            theme::text(pa, pos2(r.left() + self.u(42.0), q.center().y), Align2::LEFT_CENTER, &v.name, self.reg(11.0), alpha(c.text, k), self.u(102.0));
            let mut x = v.volume;
            let me = live(q);
            let (new, at) = me.level(ui, pa, q, &mut x, &format!("voice{i}"), v.muted, "", Face::Card);
            if new {
                if let Some(s) = SOUND.lock().unwrap().get_mut(i) {
                    (s.volume, s.muted) = (x, false);
                }
                let path = v.path.clone();
                acts.push(Box::new(move || sound::set_voice(&path, Some(x), Some(false))));
                self.ctx.request_repaint();
            }
            if me.sign(ui, pa, at, if v.muted || x == 0 { ic::MUTE } else { ic::VOLUME }, 14.0, &format!("voicemute{i}"), tr("Bisukan", "Mute"), [c.sub, c.text]) {
                let (path, on) = (v.path.clone(), !v.muted);
                if let Some(s) = SOUND.lock().unwrap().get_mut(i) {
                    s.muted = on;
                }
                acts.push(Box::new(move || sound::set_voice(&path, None, Some(on))));
            }
            y += big + self.u(8.0);
        }
    }

    fn timer(&self, ui: &mut egui::Ui, pa: &Painter, at: Pos2, w: f32, st: &State) {
        let (s, c) = (self.skin, self.skin.c);
        let now = shared::get().clock();
        let high = self.u(50.0);
        let gap = self.u(12.0);
        let button = |ui: &mut egui::Ui, q: Rect, key: &str, t: &str, lit: bool| {
            let res = self.press(ui, q, ("timer", key), key);
            let (f, _) = self.surface(pa, q, ROUND, lit, &res);
            theme::text(pa, f.center(), Align2::CENTER_CENTER, t, self.semi(12.0), c.text, f.width() - 8.0);
            res.clicked()
        };
        let set = |m: Option<u32>| {
            let mut s = shared::get();
            (s.timer, s.focus) = (m.map(|m| (Instant::now() + Duration::from_secs(m as u64 * 60), m * 60)), None);
            drop(s);
            self.ctx.request_repaint();
        };
        let half = (w - gap) / 2.0;
        if let Some((end, all)) = now {
            let rest = end.saturating_duration_since(Instant::now()).as_secs_f32();
            pa.text(pos2(at.x + w / 2.0, at.y + self.u(60.0)), Align2::CENTER_CENTER, left((end, all)), self.semi(38.0), c.text);
            let line = Rect::from_min_size(pos2(at.x, at.y + self.u(120.0)), vec2(w, self.u(10.0)));
            pa.rect_filled(line, line.height() / 2.0, s.track);
            run(pa, Rect::from_min_size(line.min, vec2(w * (rest / all as f32).clamp(0.0, 1.0), line.height())), s.bar);
            let y = at.y + self.u(160.0);
            if button(ui, Rect::from_min_size(pos2(at.x, y), vec2(half, high)), "stop", tr("Hentikan", "Stop"), false) {
                set(None);
            }
            if button(ui, Rect::from_min_size(pos2(at.x + half + gap, y), vec2(half, high)), "plus5", tr("Tambah 5 menit", "5 minutes more"), true) {
                let mut s = shared::get();
                match s.focus.as_mut().and_then(|f| f.rest.as_mut()) {
                    Some(r) => *r = (r.0 + Duration::from_secs(300), r.1 + 300),
                    None => s.timer = Some((end + Duration::from_secs(300), all + 300)),
                }
            }
            return;
        }
        let each = (w - 3.0 * gap) / 4.0;
        for (i, m) in [5, 15, 25, 45].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(at.x + i as f32 * (each + gap), at.y), vec2(each, high));
            if button(ui, q, &format!("min{m}"), &format!("{m} {}", tr("mnt", "min")), st.minutes == m) {
                with(|s| s.minutes = m);
            }
        }
        let mut m = st.minutes;
        let (new, sign) = self.level(ui, pa, Rect::from_min_size(pos2(at.x, at.y + high + gap), vec2(w, self.u(57.0))), &mut m, "minutes", false, tr(" mnt", " min"), Face::Card);
        self.icon(pa, sign, ic::TIMER, 15.0, c.sub);
        if new {
            with(|s| s.minutes = m.max(1));
        }
        if button(ui, Rect::from_min_size(pos2(at.x, at.y + high + self.u(57.0) + 2.0 * gap), vec2(w, high)), "start", tr("Mulai", "Start"), true) {
            set(Some(st.minutes.max(1)));
        }
    }

    // ------------------------------------------------------------ the right column

    fn right(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, media: Option<&Media>, art: Option<Cover>, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let bar = self.q(1273.0, 114.0, 1688.0, 164.0);
        pa.rect(bar, bar.height() / 2.0, s.card, Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
        let at = TABS.iter().position(|t| *t == st.tab).unwrap_or(0);
        let x = motion::value(self.ctx, Id::new("cc-tab"), 1277.5 + at as f32 * 101.5, Feel::Quick, self.fresh);
        let pill = self.q(x, 118.5, x + 102.0, 159.0);
        pa.rect_filled(pill, pill.height() / 2.0, s.lav);
        for (i, (t, name)) in TABS.into_iter().zip(["Media", tr("Tugas", "Tasks"), tr("Statistik", "Stats"), tr("Kalender", "Calendar")]).enumerate() {
            let q = self.q(1277.5 + i as f32 * 101.5, 118.5, 1379.5 + i as f32 * 101.5, 159.0);
            let res = self.press(ui, q, ("tab", i), &format!("tab{i}"));
            let near = 1.0 - ((pill.center().x - q.center().x).abs() / q.width()).min(1.0);
            theme::text(pa, q.center(), Align2::CENTER_CENTER, name, self.semi(12.0), mix(mix(c.sub, c.text, self.ease(res.id.with("over"), res.hovered())), s.on, near), q.width() - 8.0);
            if res.clicked() {
                with(|s| (s.tab, s.month) = (t, 0));
                self.ctx.request_repaint();
            }
        }
        // the tab that comes fades in, the one that goes is gone at once
        let id = Id::new("cc-tab-in");
        let was: Tab = self.ctx.data(|d| d.get_temp(id)).unwrap_or(st.tab);
        self.ctx.data_mut(|d| d.insert_temp(id, st.tab));
        let key = id.with("t");
        if was != st.tab {
            motion::value(self.ctx, key, 0.0, Feel::Quick, true);
        }
        let t = motion::value(self.ctx, key, 1.0, Feel::Quick, self.fresh);
        let pa = &self.faded(pa, 0.2 + 0.8 * t);
        match st.tab {
            Tab::Media => {
                let media = media.filter(|_| self.cfg.show_music);
                self.music(ui, pa, media, art, acts);
                match media.map(|m| (m, crate::lyrics::of(m))) {
                    Some((m, crate::lyrics::Words::Here(l))) => self.words(ui, pa, m, &l, acts),
                    _ => self.monitor(pa),
                }
            }
            Tab::Tasks => self.tasks(ui, pa, st, acts),
            Tab::Stats => self.stats(pa),
            Tab::Calendar => self.calendar(ui, pa, st, acts),
        }
    }

    fn music(&self, ui: &mut egui::Ui, pa: &Painter, m: Option<&Media>, art: Option<Cover>, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let r = self.q(1273.0, 185.0, 1688.0, 513.0);
        let Some(m) = m else {
            self.card(pa, r);
            self.icon(pa, r.center() - vec2(0.0, self.u(40.0)), ic::MUSIC, 30.0, alpha(c.sub, 0.7));
            theme::text(pa, r.center() + vec2(0.0, self.u(10.0)), Align2::CENTER_CENTER, tr("Tidak ada yang diputar", "Nothing is playing"), self.semi(14.0), c.text, r.width() - 24.0);
            let why = if self.cfg.show_music { tr("Putar sesuatu, nanti muncul di sini", "Play something and it shows up here") } else { tr("Musik dimatikan di Pengaturan, bagian Notch", "Music is turned off in Settings, under Notch") };
            theme::text(pa, r.center() + vec2(0.0, self.u(38.0)), Align2::CENTER_CENTER, why, self.reg(11.0), c.sub, r.width() - 24.0);
            return;
        };
        let (white, soft, dark) = (Color32::WHITE, theme::hex(SOFT), theme::hex(NIGHT));
        pa.rect_filled(r, ROUND, dark);
        // this card is dark in the light theme too
        let lav = if c.dark { s.lav } else { mix(s.lav, white, 0.5) };
        let bar = if c.dark { s.bar } else { [mix(s.lav, white, 0.25), mix(s.lav, white, 0.55)] };
        let ink = Skin { c: theme::Pal { dark: true, text: white, sub: soft, ..c }, lav, bar, track: Color32::from_rgba_premultiplied(48, 48, 48, 48), ..*s };
        match art {
            Some(a) => {
                theme::image(pa, r, a.soft, 12.0, white, theme::cover_uv(vec2(1.0, 1.0), r));
                crate::pic::shade(pa, r, ROUND, dark, true, |t| a.veil + (0.92 - a.veil) * 0.5 * t);
            }
            None => crate::pic::shade(pa, r, ROUND, mix(m.accent, dark, 0.35), true, |t| 0.55 - 0.40 * t),
        }
        pa.rect_stroke(r, ROUND, Stroke::new(self.hair(), s.edge), StrokeKind::Inside);
        let voice = player();
        // without a volume the rest has more air
        let down = if voice.is_some() { 0.0 } else { 1.0 };
        // ---- the cover opens the player
        let res = self.press(ui, self.q(1285.0, 197.0, 1676.0, 305.0), "player", "player");
        let over = self.ease(res.id.with("over"), res.hovered());
        let thumb = self.q(1297.0, 209.0 + 8.0 * down, 1385.0, 297.0 + 8.0 * down).expand(1.5 * over);
        match art {
            Some(a) => {
                theme::shadow(pa, thumb, 10, 90);
                theme::image(pa, thumb, a.sharp, 10.0, white, theme::cover_uv(vec2(1.0, 1.0), thumb));
            }
            None => theme::art(pa, thumb, "musik", 0.9),
        }
        let app = voice.as_ref().map_or(m.app.as_str(), |v| v.name.as_str());
        let mut job = egui::text::LayoutJob::simple(m.title.clone(), self.semi(16.0), white, self.u(222.0));
        job.wrap.max_rows = 2;
        let title = pa.layout_job(job);
        let by = if app.is_empty() { m.artist.clone() } else if m.artist.is_empty() { app.into() } else { format!("{}  ·  {app}", m.artist) };
        let high = title.size().y + self.u(24.0);
        let x = self.p(1401.0, 0.0).x;
        let y = thumb.center().y - high / 2.0;
        theme::text(pa, pos2(x, y + title.size().y + self.u(15.0)), Align2::LEFT_CENTER, &by, self.reg(11.0), soft, self.u(262.0));
        pa.galley(pos2(x, y), title, white);
        crate::notch::bars(pa, pos2(self.p(1644.0, 0.0).x, thumb.top() + self.u(16.0)), 1.1 * self.k, lav, m.playing.then(|| self.ctx.input(|i| i.time)));
        if res.on_hover_text(if app.is_empty() { tr("Buka pemutar", "Open the player").to_string() } else { format!("{} {app}", tr("Buka", "Open")) }).clicked() {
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
        // ---- time line: drag it to another place in the song
        let mut at = (m.pos + if m.playing { m.at.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 }).min(m.len);
        let y = 324.0 + 16.0 * down;
        let line = self.q(1299.0, y, 1663.0, y + 9.0);
        let track = ink.track;
        pa.rect_filled(line, line.height() / 2.0, track);
        if m.len > 0.0 {
            let res = ui.touch(line.expand2(vec2(4.0, 9.0)), Id::new("cc-seek"), if self.live { Sense::click_and_drag() } else { Sense::hover() });
            self.spot("seek", line.expand2(vec2(0.0, 6.0)));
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
            let x = line.left() + line.width() * at / m.len;
            run(pa, Rect::from_min_max(line.min, pos2(x.max(line.left() + line.height()), line.bottom())), bar);
            pa.circle_filled(pos2(x, line.center().y), self.u(9.0) * (1.0 + 0.15 * over), white);
            let say = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            pa.text(self.p(1299.0, y + 27.0), Align2::LEFT_CENTER, say(at), self.reg(11.0), soft);
            pa.text(self.p(1663.0, y + 27.0), Align2::RIGHT_CENTER, say(m.len), self.reg(11.0), soft);
        }
        // ---- buttons
        let y = 400.0 + 34.0 * down;
        let key = |i: i32| -> Box<dyn FnOnce() + Send> {
            Box::new(move || {
                sys::media_key(i);
                std::thread::sleep(Duration::from_millis(350));
                let m = sys::media();
                shared::get().media = m;
                crate::pulse::repaint(crate::NOTCH_ID);
            })
        };
        if self.sign(ui, pa, self.p(1412.0, y), ic::PREV_ON, 16.0, "prev", tr("Sebelumnya", "Previous"), [white; 2]) {
            acts.push(key(-1));
        }
        if self.sign(ui, pa, self.p(1550.0, y), ic::NEXT_ON, 16.0, "next", tr("Berikutnya", "Next"), [white; 2]) {
            acts.push(key(1));
        }
        let mid = self.p(1481.0, y);
        let b = Rect::from_center_size(mid, Vec2::splat(self.u(54.0)));
        let res = self.press(ui, b, "play", "play");
        let (over, down) = (self.ease(res.id.with("over"), res.hovered()), self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
        pa.circle_filled(mid, self.u(25.5) * (1.0 + 0.06 * over - 0.09 * down), mix(lav, white, 0.25 * over));
        self.icon(pa, mid, if m.playing { ic::PAUSE_ON } else { ic::PLAY_ON }, 16.0, dark);
        if res.on_hover_text(tr("Putar atau jeda", "Play or pause")).clicked() {
            acts.push(key(0));
        }
        // only for players that can do it
        let lit = |on: bool| if on { [lav; 2] } else { [alpha(white, 0.62), white] };
        let again = |ok: bool| {
            if ok {
                let m = sys::media();
                shared::get().media = m;
                crate::pulse::repaint(crate::NOTCH_ID);
            }
        };
        if let Some(on) = m.shuffle {
            if self.sign(ui, pa, self.p(1346.0, y), ic::SHUFFLE, 14.0, "shuffle", tr("Acak", "Shuffle"), lit(on)) {
                shared::get().media.iter_mut().for_each(|m| m.shuffle = Some(!on));
                acts.push(Box::new(move || again(sys::shuffle(!on))));
            }
        }
        if let Some(mode) = m.repeat {
            if self.sign(ui, pa, self.p(1616.0, y), if mode == 1 { ic::LOOP_ONE } else { ic::LOOP }, 14.0, "repeat", [tr("Ulangi", "Repeat"), tr("Mengulang lagu ini", "Repeating this song"), tr("Mengulang daftar", "Repeating the list")][mode.min(2) as usize], lit(mode > 0)) {
                let next = [2, 0, 1][mode.min(2) as usize];
                shared::get().media.iter_mut().for_each(|m| m.repeat = Some(next));
                acts.push(Box::new(move || again(sys::repeat(next))));
            }
        }
        // ---- how loud this player is, beside the volume of the PC
        if let Some(v) = voice {
            let q = self.q(1277.0, 441.0, 1681.0, 499.0);
            let me = Panel { skin: &ink, ..*self };
            let mut x = v.volume;
            let (new, at) = me.level(ui, pa, q, &mut x, "player-volume", v.muted, "", Face::Bare);
            if new {
                set_player(Some(x), false, acts);
                self.ctx.request_repaint();
            }
            let tip = if sound::is_browser(&v.path) { format!("{} {}", tr("Mengatur suara seluruh", "Sets the sound of all of"), v.name) } else { format!("{} {}, {}", tr("Volume", "Volume of"), v.name, tr("terpisah dari volume PC. Klik untuk membisukan", "apart from the volume of the PC. Click to mute")) };
            if me.sign(ui, pa, at, if v.muted || x == 0 { ic::MUTE } else { ic::VOLUME }, 14.0, "player-mute", &tip, [soft, white]) {
                set_player(None, !v.muted, acts);
                self.ctx.request_repaint();
            }
        }
    }

    fn third(v: &meter::View) -> (&'static str, String, f32) {
        // until the first new number comes the last one stays
        let x = v.third.back().copied().or(v.last).unwrap_or(0.0);
        match v.kind {
            meter::Third::Temp => (tr("Suhu", "Temp"), format!("{x:.0}°C"), x / 100.0),
            meter::Third::Gpu => ("GPU", format!("{x:.0}%"), x / 100.0),
        }
    }
    /// A temperature is a warning, the graphics card is one of three.
    fn third_colour(&self, v: &meter::View) -> Color32 {
        if v.kind == meter::Third::Temp { self.skin.amber } else { self.skin.lav }
    }
    fn speeds(&self, pa: &Painter, right: Pos2, v: &meter::View) {
        let mut x = right.x;
        for (g, row, col) in [(ic::ARROW_UP, &v.up, self.skin.lav), (ic::ARROW_DOWN, &v.down, self.skin.cyan)] {
            let t = pa.text(pos2(x, right.y), Align2::RIGHT_CENTER, meter::speed(row.back().copied().unwrap_or(0.0)), self.semi(11.0), col);
            self.icon(pa, pos2(t.left() - self.u(12.0), right.y), g, 10.0, col);
            x = t.left() - self.u(34.0);
        }
    }

    fn monitor(&self, pa: &Painter) {
        let (s, c) = (self.skin, self.skin.c);
        let v = meter::view();
        self.card(pa, self.q(1273.0, 535.0, 1688.0, 853.0));
        theme::text(pa, self.p(1294.0, 568.0), Align2::LEFT_CENTER, tr("Monitor Sistem", "System Monitor"), self.semi(14.0), c.text, self.u(150.0));
        self.speeds(pa, self.p(1667.0, 568.0), &v);
        let (name, say, part) = Self::third(&v);
        let now = |r: &meter::Row, old: u32| r.back().copied().unwrap_or(old as f32);
        let (cpu, ram) = (now(&v.cpu, self.st.cpu), now(&v.ram, self.st.ram));
        for (i, (name, say, part, row, least, col)) in [("CPU", format!("{cpu:.0}%"), cpu / 100.0, &v.cpu, 30.0, s.cyan), ("RAM", format!("{ram:.0}%"), ram / 100.0, &v.ram, 80.0, s.lav), (name, say, part, &v.third, 30.0, self.third_colour(&v))].into_iter().enumerate() {
            let at = self.p(1351.0 + i as f32 * 129.0, 658.0);
            self.gauge(pa, at, part, if i == 0 { s.lav } else { col }, ["cpu", "ram", "third"][i]);
            pa.text(at - vec2(0.0, self.u(13.0)), Align2::CENTER_CENTER, name, self.reg(11.0), c.sub);
            pa.text(at + vec2(0.0, self.u(11.0)), Align2::CENTER_CENTER, say, self.semi(16.0), c.text);
            let x = 1351.0 + i as f32 * 129.0;
            self.draw_graph(pa, row, self.q(x - 51.0, 729.0, x + 51.0, 764.0), scale(row, least), col);
        }
        pa.hline(self.p(1293.0, 0.0).x..=self.p(1667.0, 0.0).x, self.p(0.0, 791.0).y, Stroke::new(self.hair(), s.edge));
        self.foot(pa, 822.0, &v);
    }
    fn foot(&self, pa: &Painter, y: f32, v: &meter::View) {
        let c = self.skin.c;
        self.icon(pa, self.p(1304.0, y), ic::DRIVE, 14.0, c.sub);
        theme::text(pa, self.p(1322.0, y), Align2::LEFT_CENTER, &if v.disk.1 == 0 { "…".to_string() } else { format!("{} {}", meter::size(v.disk.0), tr("kosong", "free")) }, self.reg(11.0), c.sub, self.u(170.0));
        let (d, h, m) = if shared::is_demo() { (0, 2, 45) } else { meter::uptime() };
        let up = if d > 0 { format!("{d}{} {h}{}", tr("h", "d"), tr("j", "h")) } else { format!("{h}{} {m}m", tr("j", "h")) };
        let t = pa.text(self.p(1667.0, y), Align2::RIGHT_CENTER, format!("{} {up}", tr("Menyala", "Uptime")), self.reg(11.0), c.sub);
        self.icon(pa, pos2(t.left() - self.u(16.0), t.center().y), ic::CLOCK, 13.0, c.sub);
    }

    /// The last minute, and what works hardest.
    fn stats(&self, pa: &Painter) {
        let (s, c) = (self.skin, self.skin.c);
        let v = meter::view();
        self.card(pa, self.q(1273.0, 185.0, 1688.0, 584.0));
        let (name, say, _) = Self::third(&v);
        let now = |r: &meter::Row| r.back().copied().unwrap_or(0.0);
        for (i, (name, say, row, least, col)) in [("CPU", format!("{:.0}%", now(&v.cpu)), &v.cpu, 50.0, s.lav), ("RAM", format!("{:.0}%", now(&v.ram)), &v.ram, 100.0 / 1.15, s.lav), (name, say, &v.third, 50.0, self.third_colour(&v))].into_iter().enumerate() {
            let y = 210.0 + i as f32 * 88.0;
            theme::text(pa, self.p(1294.0, y), Align2::LEFT_CENTER, name, self.semi(12.0), c.text, self.u(150.0));
            pa.text(self.p(1667.0, y), Align2::RIGHT_CENTER, say, self.semi(12.0), c.text);
            self.draw_graph(pa, row, self.q(1294.0, y + 17.0, 1667.0, y + 61.0), scale(row, least), col);
        }
        theme::text(pa, self.p(1294.0, 474.0), Align2::LEFT_CENTER, tr("Jaringan", "Network"), self.semi(12.0), c.text, self.u(120.0));
        self.speeds(pa, self.p(1667.0, 474.0), &v);
        let top = scale(&v.down, 1e5).max(scale(&v.up, 1e5));
        let q = self.q(1294.0, 491.0, 1667.0, 541.0);
        self.draw_graph(pa, &v.down, q, top, s.cyan);
        self.draw_graph(pa, &v.up, q, top, s.lav);
        let mut x = self.p(1299.0, 0.0).x;
        for (name, col) in [(tr("Unduh", "Download"), s.cyan), (tr("Unggah", "Upload"), s.lav)] {
            let y = self.p(0.0, 562.0).y;
            pa.circle_filled(pos2(x, y), self.u(4.5), col);
            x += self.u(12.0);
            x += theme::text(pa, pos2(x, y), Align2::LEFT_CENTER, name, self.reg(11.0), c.sub, self.u(120.0)) + self.u(24.0);
        }
        // ---- programs
        self.card(pa, self.q(1273.0, 602.0, 1688.0, 853.0));
        theme::text(pa, self.p(1294.0, 629.0), Align2::LEFT_CENTER, tr("Paling sibuk", "Busiest"), self.semi(12.0), c.text, self.u(180.0));
        pa.text(self.p(1575.0, 629.0), Align2::RIGHT_CENTER, "CPU", self.reg(10.0), c.sub);
        pa.text(self.p(1667.0, 629.0), Align2::RIGHT_CENTER, "RAM", self.reg(10.0), c.sub);
        for (i, x) in v.procs.iter().enumerate() {
            let y = 661.0 + i as f32 * 30.0;
            theme::text(pa, self.p(1294.0, y), Align2::LEFT_CENTER, &x.name, self.reg(11.0), c.text, self.u(210.0));
            pa.text(self.p(1575.0, y), Align2::RIGHT_CENTER, format!("{:.1}%", x.cpu), self.reg(11.0), c.sub);
            pa.text(self.p(1667.0, y), Align2::RIGHT_CENTER, meter::size(x.mem), self.reg(11.0), c.sub);
        }
        self.foot(pa, 827.0, &v);
    }

    fn calendar(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, acts: &mut Acts) {
        use chrono::Datelike;
        let (s, c) = (self.skin, self.skin.c);
        let en = tr("a", "b") == "b";
        let today = if shared::is_demo() { chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap() } else { chrono::Local::now().date_naive() };
        let (y, m) = turn(today.year(), today.month(), st.month);
        let pick = st.day.unwrap_or(today);
        self.card(pa, self.q(1273.0, 185.0, 1688.0, 582.0));
        let name = MONTHS[en as usize][m as usize - 1];
        theme::text(pa, self.p(1297.0, 217.0), Align2::LEFT_CENTER, &format!("{name} {y}"), self.semi(16.0), c.text, self.u(230.0));
        for (x, g, name, d, tip) in [(1606.0, ic::LEFT, "month-", -1, tr("Bulan sebelumnya", "The month before")), (1652.0, ic::RIGHT, "month+", 1, tr("Bulan berikutnya", "The month after"))] {
            if self.sign(ui, pa, self.p(x, 217.0), g, 12.0, name, tip, [c.sub, c.text]) {
                with(|s| s.month = (s.month + d).clamp(-1200, 1200));
                self.ctx.request_repaint();
            }
        }
        let w = 415.0 - 36.0;
        let cell = |i: usize, row: f32| self.p(1291.0 + w / 7.0 * (i as f32 + 0.5), 260.0 + row * 49.0);
        for i in 0..7 {
            // weeks begin on Monday, in English on Sunday
            let d = (i + if en { 6 } else { 0 }) % 7;
            pa.text(cell(i, 0.0), Align2::CENTER_CENTER, DAYS[en as usize][d], self.semi(11.0), if d == 6 { s.lav } else { c.sub });
        }
        let first = chrono::NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today);
        let lead = (first.weekday().num_days_from_monday() + en as u32) % 7;
        let start = first - chrono::Duration::days(lead as i64);
        for i in 0..42 {
            let day = start + chrono::Duration::days(i as i64);
            let at = cell(i % 7, 1.0 + (i / 7) as f32);
            let here = day.month() == m;
            let res = self.press(ui, Rect::from_center_size(at, Vec2::splat(self.u(46.0))), ("day", i), &format!("day{i}"));
            if day == today {
                pa.circle_filled(at, self.u(20.0), s.lav);
            } else if day == pick {
                pa.circle(at, self.u(20.0), alpha(s.lav, 0.15), Stroke::new(1.0_f32, s.lav));
            } else {
                pa.circle_filled(at, self.u(20.0), alpha(s.over, self.ease(res.id.with("over"), res.hovered())));
            }
            if crate::jot::has(day) {
                pa.circle_filled(at + vec2(0.0, self.u(14.0)), self.u(2.6), if day == today { s.on } else { s.amber });
            }
            if res.clicked() {
                with(|s| s.day = Some(day));
                self.ctx.memory_mut(|m| m.surrender_focus(Id::new("day-note")));
                self.ctx.request_repaint();
            }
            let fg = if day == today { s.on } else if !here { alpha(c.sub, 0.55) } else if day.weekday() == chrono::Weekday::Sun { s.lav } else { c.text };
            pa.text(at, Align2::CENTER_CENTER, day.day().to_string(), if day == today { self.semi(12.0) } else { self.reg(12.0) }, fg);
        }
        // ---- the day that was pressed, or today
        self.card(pa, self.q(1273.0, 600.0, 1688.0, 853.0));
        let long = LONG_DAYS[en as usize][pick.weekday().num_days_from_monday() as usize];
        theme::text(pa, self.p(1297.0, 627.0), Align2::LEFT_CENTER, &format!("{long}, {} {} {}", pick.day(), MONTHS[en as usize][pick.month() as usize - 1], pick.year()), self.semi(14.0), c.text, self.u(366.0));
        let (of, all) = of_year(pick);
        theme::text(pa, self.p(1297.0, 652.0), Align2::LEFT_CENTER, &format!("{} {}, {} {of} {} {all}", tr("Minggu ke", "Week"), pick.iso_week().week(), tr("hari ke", "day"), tr("dari", "of")), self.reg(11.0), c.sub, self.u(366.0));
        if let Some((up, down)) = crate::day::hours(pick) {
            for (x, g, name, h) in [(1291.0, ic::SUN, tr("Terbit", "Sunrise"), up), (1485.0, ic::MOON, tr("Terbenam", "Sunset"), down)] {
                let at = self.p(x + 14.0, 692.0);
                self.icon(pa, at, g, 15.0, if g == ic::SUN { s.amber } else { s.lav });
                let w = theme::text(pa, at + vec2(self.u(22.0), 0.0), Align2::LEFT_CENTER, name, self.reg(11.0), c.sub, self.u(80.0));
                theme::text(pa, at + vec2(self.u(32.0) + w, 0.0), Align2::LEFT_CENTER, &crate::notch::hour(self.cfg, h), self.semi(14.0), c.text, self.u(90.0));
            }
        }
        self.note(ui, pa, pick, acts);
    }
    // ------------------------------------------------------------ tasks and focus

    fn tasks(&self, ui: &mut egui::Ui, pa: &Painter, st: &State, acts: &mut Acts) {
        use crate::deeds;
        let (s, c) = (self.skin, self.skin.c);
        self.card(pa, self.q(1273.0, 185.0, 1688.0, 600.0));
        let all = deeds::all().tasks;
        let (done, many) = deeds::all().count();
        let w = theme::text(pa, self.p(1297.0, 217.0), Align2::LEFT_CENTER, tr("Tugas", "Tasks"), self.semi(16.0), c.text, self.u(150.0));
        if many > 0 {
            pa.text(self.p(1297.0, 218.5) + vec2(w + 8.0 * self.k, 0.0), Align2::LEFT_CENTER, format!("{done} {} {many}", tr("dari", "of")), self.reg(11.0), c.sub);
        }
        if done > 0 {
            let say = tr("Hapus yang selesai", "Clear finished");
            let w = crate::notch::wide(pa, say, &self.semi(11.0));
            let q = Rect::from_min_max(pos2(self.p(1667.0, 0.0).x - w - 6.0, self.p(0.0, 201.0).y), self.p(1673.0, 234.0));
            let res = self.press(ui, q, "task-clear", "task-clear");
            pa.text(self.p(1667.0, 217.0), Align2::RIGHT_CENTER, say, self.semi(11.0), mix(s.lav, c.text, self.ease(res.id.with("over"), res.hovered())));
            if res.clicked() {
                deeds::change(|d| d.tasks.retain(|t| !t.done));
            }
        }
        let area = self.q(1285.0, 243.0, 1676.0, 536.0);
        let high = self.u(42.0);
        let most = (all.len() as f32 * high - area.height()).max(0.0);
        let id = Id::new("tasks-scroll");
        let mut from: f32 = self.ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if self.live && ui.rect_contains_pointer(area) {
            from -= self.ctx.input(|i| i.smooth_scroll_delta.y);
        }
        let from = from.clamp(0.0, most);
        self.ctx.data_mut(|d| d.insert_temp(id, from));
        if all.is_empty() {
            self.icon(pa, area.center() - vec2(0.0, self.u(34.0)), ic::TASKS, 26.0, alpha(c.sub, 0.7));
            theme::text(pa, area.center() + vec2(0.0, self.u(8.0)), Align2::CENTER_CENTER, tr("Belum ada tugas", "No tasks yet"), self.semi(12.0), c.text, area.width());
            theme::text(pa, area.center() + vec2(0.0, self.u(33.0)), Align2::CENTER_CENTER, tr("Tulis satu di bawah, lalu tekan Enter", "Write one below and press Enter"), self.reg(11.0), c.sub, area.width());
        }
        let list = pa.with_clip_rect(area.expand(1.0).intersect(pa.clip_rect()));
        for (i, t) in all.iter().enumerate() {
            let q = Rect::from_min_size(pos2(area.left(), area.top() + i as f32 * high - from), vec2(area.width(), high));
            if !q.intersects(area) {
                continue;
            }
            let me = Panel { live: self.live && area.contains(q.center()), ..*self };
            let res = me.press(ui, q.intersect(area), ("task", i), &format!("task{i}"));
            let near = self.ease(res.id.with("near"), res.contains_pointer());
            let on = self.light(&res, "done", t.done);
            list.rect_filled(q.shrink2(vec2(0.0, 1.5)), 10.0, alpha(s.over, 0.6 * near));
            let b = Rect::from_center_size(pos2(q.left() + self.u(24.0), q.center().y), Vec2::splat(self.u(23.0)));
            list.rect_stroke(b, 6.0, Stroke::new(1.5 * self.k, mix(alpha(c.sub, 0.8), s.lav, on)), StrokeKind::Inside);
            if on > 0.0 {
                list.rect_filled(b.shrink(self.u(6.0) * (1.0 - on)), 6.0, alpha(s.lav, on));
                self.icon(&list, b.center(), ic::CHECK, 10.0, alpha(s.on, on));
            }
            let (x, room) = (q.left() + self.u(48.0), q.width() - self.u(60.0) - self.u(66.0) * near);
            let w = theme::text(&list, pos2(x, q.center().y), Align2::LEFT_CENTER, &t.text, self.reg(12.0), mix(c.text, alpha(c.sub, 0.75), on), room);
            if on > 0.0 {
                list.hline(x..=x + w * on, q.center().y + 1.0, Stroke::new(1.0_f32, alpha(c.sub, 0.75)));
            }
            let mut gone = false;
            if near > 0.05 {
                let list = self.faded(&list, near);
                let ink = [c.sub, c.text];
                if me.sign(ui, &list, pos2(q.right() - self.u(18.0), q.center().y), ic::DELETE, 11.0, &format!("task{i}x"), tr("Hapus", "Delete"), ink) {
                    deeds::change(|d| if i < d.tasks.len() { d.tasks.remove(i); });
                    gone = true;
                }
                if !t.done && me.sign(ui, &list, pos2(q.right() - self.u(50.0), q.center().y), ic::TIMER, 12.0, &format!("task{i}go"), &format!("{} {} {}", tr("Fokus", "Focus for"), self.cfg.focus_minutes, tr("menit", "minutes")), [s.lav, c.text]) {
                    shared::get().begin_focus(&t.text, self.cfg.focus_minutes);
                    gone = true;
                }
            }
            if res.clicked() && !gone {
                deeds::change(|d| if let Some(t) = d.tasks.get_mut(i) { t.done = !t.done });
            }
        }
        if most > 0.0 {
            let h = area.height() * area.height() / (area.height() + most);
            pa.rect_filled(Rect::from_min_size(pos2(area.right() + self.u(3.0), area.top() + (area.height() - h) * from / most), vec2(3.0, h)), 1.5, alpha(c.text, 0.25));
        }
        // ---- a new one
        let q = self.q(1289.0, 545.0, 1672.0, 585.0);
        self.spot("task-new", q);
        let id = Id::new("task-new");
        let on = self.ctx.memory(|m| m.has_focus(id));
        pa.rect(q, 10.0, s.card, Stroke::new(self.hair() * if on { 1.6 } else { 1.0 }, if on { s.lav } else { s.edge }), StrokeKind::Inside);
        self.icon(pa, q.left_center() + vec2(self.u(20.0), 0.0), ic::ADD, 10.0, if on { s.lav } else { c.sub });
        let mut t = st.draft.clone();
        let area = Rect::from_min_max(q.min + vec2(self.u(38.0), 1.0), q.max - vec2(self.u(12.0), 1.0));
        let edit = egui::TextEdit::singleline(&mut t).id(id).frame(false).font(self.reg(12.0)).text_color(c.text).hint_text(egui::RichText::new(tr("Tambah tugas", "Add a task")).color(c.sub).font(self.reg(12.0))).margin(Vec2::ZERO).vertical_align(egui::Align::Center).desired_width(area.width()).char_limit(deeds::LONG).interactive(self.live);
        let res = ui.scope(|ui| {
            ui.multiply_opacity(self.a);
            ui.set_clip_rect(area.expand(2.0).intersect(pa.clip_rect()));
            ui.put(area, edit)
        }).inner;
        if res.gained_focus() {
            acts.push(Box::new(crate::pulse::take_keys));
        }
        if res.changed() {
            with(|s| s.draft = t.clone());
        }
        if res.lost_focus() {
            if self.ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !t.trim().is_empty() {
                deeds::change(|d| { d.add(&t); });
                with(|s| s.draft.clear());
                self.ctx.data_mut(|d| d.insert_temp(Id::new("tasks-scroll"), f32::MAX)); // to see it
                res.request_focus(); // and the next one
            } else {
                acts.push(Box::new(crate::pulse::give_keys));
            }
        }
        self.focus(ui, pa, acts);
    }

    /// A stretch of work: the time that is left, and what waits until it is over.
    fn focus(&self, ui: &mut egui::Ui, pa: &Painter, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        self.card(pa, self.q(1273.0, 618.0, 1688.0, 853.0));
        let (f, clock) = { let s = shared::get(); (s.focus.clone(), s.clock()) };
        let (mid, r) = (self.p(1367.0, 735.5), self.u(68.0));
        let minutes = self.cfg.focus_minutes.clamp(1, 180);
        let (say, part, still) = match (&f, clock) {
            (Some(f), Some(t)) => (left(t), (t.0.saturating_duration_since(Instant::now()).as_secs_f32() / t.1.max(1) as f32).clamp(0.0, 1.0), f.rest.is_some()),
            _ => (format!("{minutes}:00"), 1.0, true),
        };
        pa.circle_stroke(mid, r, Stroke::new(self.u(8.0), s.track));
        let at = |t: f32| mid + Vec2::angled(std::f32::consts::TAU * t - std::f32::consts::FRAC_PI_2) * r;
        if f.is_some() && part > 0.002 {
            let col = alpha(s.lav, if still { 0.5 } else { 1.0 });
            pa.add(egui::Shape::line((0..=90).map(|i| at(part * i as f32 / 90.0)).collect(), Stroke::new(self.u(8.0), col)));
            if !still {
                pa.circle_filled(at(0.0), self.u(4.0), col);
                pa.circle_filled(at(part), self.u(4.0), col);
            }
        }
        pa.text(mid, Align2::CENTER_CENTER, say, self.semi(20.0), if f.is_some() { c.text } else { c.sub });
        let x = 1463.0;
        let wide = self.u(1667.0 - x);
        if let Some(f) = f {
            let mut job = egui::text::LayoutJob::simple(if f.task.is_empty() { tr("Fokus", "Focus").into() } else { f.task.clone() }, self.semi(14.0), c.text, wide);
            job.wrap.max_rows = 2;
            let g = pa.layout_job(job);
            let y = self.p(0.0, 712.0).y;
            pa.galley(pos2(self.p(x, 0.0).x, y - g.size().y), g, c.text);
            theme::text(pa, self.p(x, 729.0), Align2::LEFT_CENTER, &if still { tr("Dijeda", "Paused").to_string() } else { held(f.held) }, self.reg(11.0), c.sub, wide);
            if self.button(ui, pa, self.q(x, 755.0, x + 96.0, 791.0), "focus-pause", if still { tr("Lanjut", "Go on") } else { tr("Jeda", "Pause") }, if still { Word::Main } else { Word::Plain }) {
                shared::get().pause_focus();
                self.ctx.request_repaint();
            }
            if self.button(ui, pa, self.q(x + 106.0, 755.0, x + 202.0, 791.0), "focus-end", tr("Selesai", "Finish"), Word::Plain) {
                let mut s = shared::get();
                (s.focus, s.timer) = (None, None);
                drop(s);
                self.ctx.request_repaint();
            }
            return;
        }
        theme::text(pa, self.p(x, 655.0), Align2::LEFT_CENTER, tr("Mode fokus", "Focus"), self.semi(14.0), c.text, wide);
        let mut job = egui::text::LayoutJob::simple(tr("Pesan di Notch ditahan. Toast Windows tetap muncul.", "Messages in the Notch wait. Windows' own pop-ups still come.").into(), self.reg(11.0), c.sub, wide);
        job.wrap.max_rows = 3;
        pa.galley(self.p(x, 672.0), pa.layout_job(job), c.sub);
        for (i, m) in [15, 25, 45].into_iter().enumerate() {
            let q = self.q(x + i as f32 * 69.0, 738.0, x + i as f32 * 69.0 + 64.0, 772.0);
            let res = self.press(ui, q, ("focus-min", m), &format!("focus{m}"));
            let (f, _) = self.surface(pa, q, CornerRadius::same(10), minutes == m, &res);
            theme::text(pa, f.center(), Align2::CENTER_CENTER, &format!("{m}"), self.semi(11.0), c.text, f.width() - 6.0);
            if res.clicked() {
                change(acts, move |n| n.focus_minutes = m);
            }
        }
        if self.button(ui, pa, self.q(x, 783.0, x + 202.0, 819.0), "focus-start", tr("Mulai", "Start"), Word::Main) {
            shared::get().begin_focus("", minutes);
            self.ctx.request_repaint();
        }
    }

    // ------------------------------------------------------------ the words of the song

    /// The line that is sung stays in the middle. A click on another one goes there.
    fn words(&self, ui: &mut egui::Ui, pa: &Painter, m: &Media, l: &crate::lyrics::Lines, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let card = self.q(1273.0, 535.0, 1688.0, 853.0);
        self.card(pa, card);
        let area = self.q(1285.0, 541.0, 1676.0, 847.0);
        let now = crate::lyrics::now(m);
        let i = crate::lyrics::line(l, now);
        let w = self.u(366.0);
        let text = |t: &str| pa.layout(if t.is_empty() { "· · ·".into() } else { t.to_string() }, self.semi(14.0), c.text, w);
        let gap = self.u(14.0);
        let mut y = 0.0;
        let rows: Vec<_> = l.iter().map(|x| { let g = text(&x.1); let top = y; y += g.size().y + gap; (top, g) }).collect();
        let aim = i.or(Some(0)).and_then(|i| rows.get(i)).map_or(0.0, |r| r.0 + r.1.size().y / 2.0);
        // the wheel looks ahead; a while later it is back at the line that is sung
        let id = Id::new("words");
        let (mut off, mut when): (f32, f64) = self.ctx.data(|d| d.get_temp(id.with("off"))).unwrap_or((0.0, -99.0));
        let time = self.ctx.input(|i| i.time);
        if self.live && ui.rect_contains_pointer(area) {
            let d = self.ctx.input(|i| i.smooth_scroll_delta.y);
            if d != 0.0 {
                off = (off - d).clamp(-aim, (y - aim).max(0.0));
                when = time;
            }
        }
        if time - when > 3.5 {
            off = 0.0;
        }
        self.ctx.data_mut(|d| d.insert_temp(id.with("off"), (off, when)));
        let key = id.with(l.as_ptr() as usize);
        let at = motion::value(self.ctx, key, (aim + off) / 10.0, Feel::Normal, self.fresh || time - when < 0.1) * 10.0;
        let pa = pa.with_clip_rect(area.intersect(pa.clip_rect()));
        for (n, (top, g)) in rows.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(area.left() + self.u(12.0), area.center().y - at + top), vec2(w, g.size().y));
            if !q.expand(gap).intersects(area) {
                continue;
            }
            let res = ui.touch(q.expand2(vec2(6.0, gap / 2.0)).intersect(area), id.with(("line", n)), if self.live { Sense::click() } else { Sense::hover() });
            let lit = motion::value(self.ctx, key.with(("lit", n)), (i == Some(n)) as u8 as f32, Feel::Quick, self.fresh);
            let over = self.ease(res.id.with("over"), res.hovered());
            // towards both ends of the card they get fainter
            let edge = ((area.height() / 2.0 - (q.center().y - area.center().y).abs()) / self.u(60.0)).clamp(0.0, 1.0);
            pa.galley_with_override_text_color(q.min, g, alpha(mix(mix(alpha(c.sub, 0.78), c.text, 0.6 * over), if s.c.dark { Color32::WHITE } else { c.text }, lit), edge));
            if res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                let to = l[n].0;
                self.ctx.data_mut(|d| d.insert_temp(id.with("off"), (0.0f32, -99.0f64)));
                acts.push(Box::new(move || {
                    if sys::seek(to) {
                        if let Some(m) = shared::get().media.as_mut() {
                            (m.pos, m.at) = (to, Some(Instant::now()));
                        }
                        crate::pulse::repaint(crate::NOTCH_ID);
                    }
                }));
            }
        }
    }

    // ------------------------------------------------------------ a call

    /// Discord uses the microphone. Who is there, Windows does not know, and nothing here pretends to.
    fn call(&self, ui: &mut egui::Ui, pa: &Painter, call: &crate::calls::Call, acts: &mut Acts) {
        use crate::calls;
        let (s, c) = (self.skin, self.skin.c);
        self.card(pa, self.q(312.0, 185.0, 727.0, 360.0));
        let tint = theme::hex(crate::notch::BLURPLE);
        let at = self.p(347.0, 221.0);
        pa.circle_filled(at, self.u(22.0), tint);
        self.icon(pa, at, ic::PHONE, 14.0, Color32::WHITE);
        theme::text(pa, self.p(382.0, 211.0), Align2::LEFT_CENTER, tr("Discord memakai mikrofon", "Discord uses the microphone"), self.semi(14.0), c.text, self.u(330.0));
        let t = call.since.elapsed().as_secs();
        pa.text(self.p(382.0, 234.0), Align2::LEFT_CENTER, if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }, self.reg(11.0), c.sub);
        if let Some(v) = calls::voice() {
            let mut x = v.volume;
            let (new, at) = self.level(ui, pa, self.q(317.0, 251.0, 725.0, 303.0), &mut x, "call-volume", v.muted, "", Face::Bare);
            if new {
                acts.push(calls::set_voice(Some(x), false));
                self.ctx.request_repaint();
            }
            if self.sign(ui, pa, at, if v.muted || x == 0 { ic::MUTE } else { ic::VOLUME }, 14.0, "call-mute", tr("Bisukan suara Discord", "Mute the sound of Discord"), [c.sub, c.text]) {
                acts.push(calls::set_voice(None, !v.muted));
                self.ctx.request_repaint();
            }
        } else {
            theme::text(pa, self.p(330.0, 277.0), Align2::LEFT_CENTER, tr("Tidak ada suara Discord di speaker ini", "No sound from Discord on this speaker"), self.reg(11.0), c.sub, self.u(380.0));
        }
        if let Some((off, _)) = shared::get().mic {
            if self.button(ui, pa, self.q(330.0, 309.0, 512.0, 345.0), "call-mic", if off { tr("Nyalakan mic", "Unmute mic") } else { tr("Bisukan mic", "Mute mic") }, if off { Word::Main } else { Word::Plain }) {
                acts.push(Box::new(sound::swap_mic));
            }
        }
        let q = self.q(527.0, 309.0, 709.0, 345.0);
        let res = self.press(ui, q, "call-open", "call-open");
        let over = self.ease(res.id.with("over"), res.hovered());
        let f = q.shrink(2.0 * self.ease(res.id.with("down"), res.is_pointer_button_down_on()));
        pa.rect_filled(f, CornerRadius::same(10), mix(tint, s.on, 0.0).lerp_to_gamma(Color32::BLACK, 0.16 * over));
        theme::text(pa, f.center(), Align2::CENTER_CENTER, tr("Buka Discord", "Open Discord"), self.semi(11.0), Color32::WHITE, f.width() - 8.0);
        if res.clicked() {
            shared::get().panel = false;
            let path = call.path.clone();
            acts.push(Box::new(move || calls::open(&path)));
        }
    }

    // ------------------------------------------------------------ looks

    fn looks(&self, ui: &mut egui::Ui, pa: &Painter, at: Pos2, w: f32, acts: &mut Acts) {
        use crate::looks;
        let (s, c) = (self.skin, self.skin.c);
        let gap = self.u(16.0);
        let size = vec2((w - gap) / 2.0, self.u(150.0));
        for (i, l) in looks::ALL.iter().enumerate() {
            let q = Rect::from_min_size(at + vec2((i % 2) as f32 * (size.x + gap), (i / 2) as f32 * self.u(190.0) + self.u(4.0)), size);
            let res = self.press(ui, q, ("look", i), &format!("look-{}", l.id));
            let on = self.light(&res, "on", self.cfg.look == l.id);
            let over = self.ease(res.id.with("over"), res.hovered());
            looks::card(self.ctx, pa, q.shrink(1.5 * self.ease(res.id.with("down"), res.is_pointer_button_down_on())), l, 10);
            if on.max(over) > 0.0 {
                pa.rect_stroke(q.expand(3.5), 12.0, Stroke::new(1.8_f32, mix(alpha(c.text, 0.35 * over), theme::hex(l.accent), on)), StrokeKind::Inside);
            }
            theme::text(pa, pos2(q.left() + 2.0, q.bottom() + self.u(17.0)), Align2::LEFT_CENTER, l.name(), if on > 0.5 { self.semi(12.0) } else { self.reg(12.0) }, c.text, size.x);
            if res.clicked() && self.cfg.look != l.id {
                acts.push(Box::new(|| looks::choose(l.id)));
            }
        }
        let y = at.y + self.u(4.0 + 3.0 * 190.0);
        let q = Rect::from_min_size(pos2(at.x, y), vec2(w, self.u(44.0)));
        if self.cfg.look_before.is_some() {
            if self.button(ui, pa, q, "look-back", tr("Kembalikan seperti semula", "Put everything back"), Word::Plain) {
                acts.push(Box::new(|| looks::choose("")));
            }
        } else {
            theme::text(pa, q.center(), Align2::CENTER_CENTER, tr("Wallpaper, warna, dan widget. Bisa dibatalkan.", "Wallpaper, colours and widgets. It can be undone."), self.reg(11.0), c.sub, w);
        }
        let _ = s;
    }

    /// A line or two about the day, kept on this PC.
    fn note(&self, ui: &mut egui::Ui, pa: &Painter, d: chrono::NaiveDate, acts: &mut Acts) {
        let (s, c) = (self.skin, self.skin.c);
        let q = self.q(1291.0, 720.0, 1670.0, 837.0);
        self.spot("day-note", q);
        let id = Id::new("day-note");
        let on = self.ctx.memory(|m| m.has_focus(id));
        pa.rect(q, 10.0, s.card, Stroke::new(self.hair() * if on { 1.6 } else { 1.0 }, if on { s.lav } else { s.edge }), StrokeKind::Inside);
        theme::text(pa, q.min + vec2(self.u(14.0), self.u(18.0)), Align2::LEFT_CENTER, tr("Catatan", "Note"), self.semi(11.0), c.sub, self.u(120.0));
        let mut t = crate::jot::get(d);
        let area = Rect::from_min_max(q.min + vec2(self.u(14.0), self.u(34.0)), q.max - vec2(self.u(14.0), self.u(8.0)));
        let edit = egui::TextEdit::multiline(&mut t).id(id).frame(false).font(self.reg(12.0)).text_color(c.text).hint_text(egui::RichText::new(tr("Tulis catatan singkat untuk hari ini", "Write a short note for this day")).color(c.sub).font(self.reg(12.0))).margin(Vec2::ZERO).desired_rows(3).desired_width(area.width()).char_limit(crate::jot::MOST).return_key(None).interactive(self.live);
        let res = ui.scope(|ui| {
            ui.multiply_opacity(self.a);
            ui.set_clip_rect(area.expand(2.0).intersect(pa.clip_rect()));
            ui.put(area, edit)
        }).inner;
        if res.gained_focus() {
            acts.push(Box::new(crate::pulse::take_keys));
        }
        if res.changed() {
            crate::jot::set(d, &t);
            acts.push(Box::new(crate::jot::save));
        }
        if res.has_focus() && self.ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            res.surrender_focus();
        }
        if res.lost_focus() {
            acts.push(Box::new(crate::pulse::give_keys));
        }
    }
}
/// Which day of its year it is, and how many the year has.
fn of_year(d: chrono::NaiveDate) -> (u32, u32) {
    use chrono::Datelike;
    (d.ordinal(), if d.leap_year() { 366 } else { 365 })
}
pub const MONTHS: [[&str; 12]; 2] = [["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"], ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]];
/// From Monday on.
pub const LONG_DAYS: [[&str; 7]; 2] = [["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"], ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]];
const DAYS: [[&str; 7]; 2] = [["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"], ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]];
/// The month that is `by` months after this one.
fn turn(y: i32, m: u32, by: i32) -> (i32, u32) {
    let n = y * 12 + m as i32 - 1 + by;
    (n.div_euclid(12), n.rem_euclid(12) as u32 + 1)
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

/// How many notifications have come during the focus.
pub fn held(n: u32) -> String {
    match n {
        0 => tr("Belum ada yang ditahan", "Nothing held back yet").into(),
        1 => tr("1 notifikasi ditahan", "1 notification held").into(),
        _ => format!("{n} {}", tr("notifikasi ditahan", "notifications held")),
    }
}
fn mode(i: u8) -> &'static str {
    [tr("Hemat", "Saver"), tr("Seimbang", "Balanced"), tr("Performa", "Performance")][i.min(2) as usize]
}
/// The name of a quick button, for Settings.
pub fn quick_name(id: &str) -> &'static str {
    match id {
        "capture" => tr("Tangkap layar", "Capture"),
        "clipboard" => "Clipboard",
        "night" => tr("Mode Malam", "Night light"),
        "dashboard" => tr("Dasbor", "Dashboard"),
        "wallpaper" => "Wallpaper",
        "settings" => tr("Pengaturan", "Settings"),
        "timer" => "Timer",
        "game" => tr("Mode Game", "Game mode"),
        "dark" => tr("Gelap atau terang", "Dark or light"),
        "mic" => tr("Mikrofon", "Microphone"),
        "files" => "Files",
        "apps" => tr("Semua aplikasi", "All apps"),
        "mission" => "Mission Control",
        "search" => tr("Cari", "Search"),
        "cheat" => tr("Daftar pintasan", "Shortcuts"),
        "draw" => tr("Coret layar", "Draw"),
        "running" => tr("Yang berjalan", "What is running"),
        "lock" => tr("Kunci layar", "Lock"),
        "run" => tr("Jalankan", "Run"),
        "looks" => "Look",
        "tasks" => tr("Tugas & fokus", "Tasks & focus"),
        _ => tr("Suara tiap aplikasi", "Sound of each app"),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quick_button_is_known_once() {
        assert!(QUICK.iter().all(|q| ALL.contains(q)));
        assert!(ALL.iter().enumerate().all(|(i, a)| !ALL[..i].contains(a)));
        let c = Config { quick_buttons: vec!["draw".into(), "nonsense".into()], ..Default::default() };
        assert_eq!(quick(&c)[..3], ["draw", "clipboard", "night"], "what is unknown or missing is as it was");
        assert_eq!(quick(&Config::default()), QUICK);
    }

    #[test]
    fn a_year_has_its_days() {
        let d = |y, m, d| of_year(chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap());
        assert_eq!([d(2026, 12, 30), d(2026, 12, 31), d(2027, 1, 1), d(2028, 12, 31), d(2100, 12, 31)], [(364, 365), (365, 365), (1, 365), (366, 366), (365, 365)]);
    }

    #[test]
    fn months_turn_over_the_year() {
        assert_eq!((turn(2026, 12, 1), turn(2027, 1, -1), turn(2026, 12, 0), turn(2026, 5, -17)), ((2027, 1), (2026, 12), (2026, 12), (2024, 12)));
    }

    #[test]
    fn a_graph_ends_at_its_right_side() {
        let q = Rect::from_min_size(pos2(10.0, 20.0), vec2(118.0, 40.0));
        let v: meter::Row = [0.0, 50.0, 100.0, 400.0].into();
        let g = graph(&v, q, 100.0);
        assert_eq!((g[0], g[1].y, g[3]), (pos2(122.0, 60.0), 40.0, pos2(128.0, 20.0)));
        assert!(graph(&meter::Row::new(), q, 1.0).is_empty() && scale(&v, 30.0) > 400.0);
    }

    #[test]
    fn the_rest_of_a_timer_reads_like_a_clock() {
        let t = |s| (Instant::now() + Duration::from_secs(s), 1);
        assert_eq!((left(t(1500)), left(t(59)), left(t(3725))), ("25:00".into(), "0:59".into(), "1:02:05".into()));
    }
}
