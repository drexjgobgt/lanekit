//! The Notch: a status capsule at the top edge. It is as wide as what it holds,
//! turns into whatever has just happened, and grows into the Control Center.

use crate::config::Config;
use crate::control::{self, Acts, Carried, Panel, MUSIC, SIDE, W};
use crate::motion::{self, Feel, Spring};
use crate::shared::{self, Hud, Stats};
use crate::sys::{self, Media};
use crate::theme::{self, alpha, ic, mix, pal, reg, semi, tr};
use crate::wm::{self, Action};
use crate::{fx, platform as p};
use egui::{lerp, pos2, vec2, Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, Vec2};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Duration;

/// Height of the bar; the wide style is as wide as the panel under it.
pub const H: f32 = 32.0;
const GAP: f32 = 11.0;
pub const WINDOW: Vec2 = vec2(2.0 * (W / 2.0 + SIDE + 16.0), 800.0);
/// Everything that can stand in the bar.
pub const ITEMS: [&str; 5] = ["clock", "network", "cpu", "ram", "battery"];

pub fn shown(cfg: &Config, id: &str) -> bool {
    match id { "clock" => cfg.show_clock, "network" => cfg.show_network, "cpu" => cfg.show_cpu, "ram" => cfg.show_ram, "battery" => cfg.show_battery, _ => false }
}
pub fn show(cfg: &mut Config, id: &str, on: bool) {
    match id { "clock" => cfg.show_clock = on, "network" => cfg.show_network = on, "cpu" => cfg.show_cpu = on, "ram" => cfg.show_ram = on, "battery" => cfg.show_battery = on, _ => {} }
}
/// The items of both sides. One that is in no list (an older config) goes to the right.
pub fn sides(cfg: &Config) -> [Vec<&str>; 2] {
    let known = |l: &[String]| -> Vec<&'static str> { l.iter().filter_map(|i| ITEMS.into_iter().find(|k| k == i)).collect() };
    let l = known(&cfg.notch_left);
    let mut r: Vec<&str> = known(&cfg.notch_right).into_iter().filter(|i| !l.contains(i)).collect();
    for i in ITEMS {
        if !l.contains(&i) && !r.contains(&i) {
            r.push(i);
        }
    }
    [l, r]
}

/// What the bar tells.
pub struct Facts<'a> {
    pub st: &'a Stats,
    pub media: Option<&'a Media>,
    pub art: Option<egui::TextureId>,
    pub clock: &'a str,
    pub bt: bool,
    pub timer: Option<(String, f32)>,
    /// seconds, when the bars of the song should move
    pub time: Option<f64>,
}

/// Size of the letters in the bar.
pub const TEXT: f32 = 11.5;

pub fn wide(pa: &Painter, s: &str, f: &egui::FontId) -> f32 {
    pa.layout_no_wrap(s.into(), f.clone(), Color32::WHITE).size().x
}
/// The little battery of the bar, `v` percent full.
pub fn cell(pa: &Painter, b: Rect, k: f32, v: f32, plugged: bool, c: Color32, fg: Color32) {
    pa.rect_stroke(b, 3.0 * k, Stroke::new(1.0 * k, alpha(fg, 0.55)), egui::StrokeKind::Inside);
    pa.rect_filled(Rect::from_min_size(b.min + vec2(2.0, 2.0) * k, vec2(16.0 * v / 100.0, 6.0) * k), 1.5 * k, c);
    pa.rect_filled(Rect::from_min_size(b.right_center() + vec2(0.6, -1.8) * k, vec2(1.6, 3.6) * k), 0.8 * k, alpha(fg, 0.55));
    if plugged {
        theme::icon(pa, b.center(), ic::BOLT, 8.0 * k, fg);
    }
}
/// One item with its left end at `x`; returns its width. Without `draw` it is only measured.
fn item(pa: &Painter, id: &str, x: f32, y: f32, k: f32, cfg: &Config, a: &Facts, fg: Color32, draw: bool) -> f32 {
    let f = semi(TEXT * k);
    let label = |x: f32, s: &str| {
        // room for the widest digits, so the bar does not twitch with every number
        let w = wide(pa, &s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>(), &f);
        if draw {
            pa.text(pos2(x, y), Align2::LEFT_CENTER, s, f.clone(), fg);
        }
        w
    };
    let sign = |x: f32, g: &str, c: Color32| if draw { theme::icon(pa, pos2(x + 6.5 * k, y), g, 12.5 * k, c) };
    let meter = |g: &str, v: u32| {
        sign(x, g, alpha(fg, 0.85));
        17.0 * k + label(x + 17.0 * k, &format!("{v:>2}%"))
    };
    match id {
        "clock" => label(x, a.clock),
        "cpu" => meter(ic::CPU, a.st.cpu),
        "ram" => meter(ic::RAM, a.st.ram),
        "network" => {
            sign(x, if a.st.online { ic::WIFI } else { ic::NO_WIFI }, fg);
            if a.bt {
                sign(x + 20.0 * k, ic::BLUETOOTH, theme::hex(0x4DA3FF));
            }
            if a.bt { 33.0 * k } else { 13.0 * k }
        }
        "battery" => {
            let Some((v, plugged)) = a.st.battery else { return 0.0 };
            if draw {
                let b = Rect::from_min_size(pos2(x, y - 5.0 * k), vec2(20.0, 10.0) * k);
                let c = if !plugged && (v as u32) < cfg.low_battery_threshold { theme::RED } else { theme::GREEN };
                cell(pa, b, k, v as f32, plugged, c, fg);
            }
            27.0 * k + label(x + 27.0 * k, &format!("{v}%"))
        }
        "timer" => {
            let Some((s, part)) = &a.timer else { return 0.0 };
            if draw {
                ring(pa, pos2(x + 7.0 * k, y), 5.5 * k, 2.0 * k, *part, theme::ORANGE, alpha(fg, 0.2));
            }
            19.0 * k + label(x + 19.0 * k, s)
        }
        "song" => {
            let Some(m) = a.media else { return 0.0 };
            let mut at = x;
            if let Some(t) = a.art {
                if draw {
                    theme::image(pa, Rect::from_min_size(pos2(at, y - 8.0 * k), Vec2::splat(16.0 * k)), t, 4.0 * k, Color32::WHITE, theme::UV);
                }
                at += 23.0 * k;
            }
            if draw {
                bars(pa, pos2(at, y + 0.5), 0.8 * k, m.accent, a.time);
            }
            at += 18.0 * k;
            let w = wide(pa, &m.title, &f).min(150.0 * k);
            if draw {
                theme::text(pa, pos2(at, y), Align2::LEFT_CENTER, &m.title, f.clone(), fg, w + 1.0);
            }
            at + w - x
        }
        _ => 0.0,
    }
}
/// A ring that is `part` full, from the top clockwise.
fn ring(pa: &Painter, c: Pos2, r: f32, w: f32, part: f32, on: Color32, off: Color32) {
    pa.circle_stroke(c, r, Stroke::new(w, off));
    let n = 28;
    let pts: Vec<Pos2> = (0..=n).map(|i| { let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * part.clamp(0.0, 1.0) * i as f32 / n as f32; c + vec2(a.cos(), a.sin()) * r }).collect();
    pa.add(egui::Shape::line(pts, Stroke::new(w, on)));
}

/// The items inside `r`, each with its left end and width, and the width they want with both ends.
fn lay<'a>(pa: &Painter, r: Rect, k: f32, cfg: &'a Config, a: &Facts) -> (Vec<(&'a str, f32, f32)>, f32) {
    let gap = 11.0 * k;
    let playing = cfg.show_music && a.media.is_some_and(|m| m.playing);
    let [mut left, mut right] = sides(cfg).map(|l| l.into_iter().filter(|i| shown(cfg, i)).collect::<Vec<_>>());
    // a song takes the place of the clock, a timer stands next to the middle
    if playing {
        left.retain(|i| *i != "clock");
        right.retain(|i| *i != "clock");
        left.insert(0, "song");
    }
    if a.timer.is_some() {
        right.insert(0, "timer");
    }
    let mut at = vec![];
    let mut put = |l: &[&'a str], from: f32| -> f32 {
        let mut x = from;
        for i in l {
            let w = item(pa, i, x, 0.0, k, cfg, a, Color32::WHITE, false);
            at.push((*i, x, w));
            x += if w > 0.0 { w + gap } else { 0.0 };
        }
        (x - from - gap).max(0.0)
    };
    let (l, q) = (put(&left, 0.0), put(&right, 0.0));
    put(&left, r.left() + 14.0 * k);
    put(&right, r.right() - 14.0 * k - q);
    at.drain(..left.len() + right.len()); // those were only measured
    (at, l + q + 28.0 * k + if l > 0.0 && q > 0.0 { 26.0 * k } else { 0.0 })
}
/// Draw the status line inside `r` (also used by the previews in Settings), or
/// only measure it. Returns the width it wants, with its ends.
pub fn status(pa: &Painter, r: Rect, k: f32, cfg: &Config, a: &Facts, fg: Color32, draw: bool) -> f32 {
    let (at, w) = lay(pa, r, k, cfg, a);
    if draw {
        for (i, x, _) in at {
            item(pa, i, x, r.center().y - 0.5 * k, k, cfg, a, fg, true);
        }
    }
    w
}

// How strong everything is while one thing becomes another. `o`: how far the panel
// is open, `h`: how far a message has come in. Something is always above 0.6.

/// What makes way for the panel: it goes between `from` and `gone`.
fn leaving(o: f32, from: f32, gone: f32) -> f32 {
    (1.0 - (o - from) / (gone - from)).clamp(0.0, 1.0)
}
/// The same for a message.
fn unsaid(o: f32) -> f32 {
    leaving(o, 0.075, 0.2)
}
/// When the panel is this far open, nothing is left that only the bar has. On the way back
/// what travels has arrived by then.
const GONE: f32 = 0.25;
/// On the way back the controls are gone here, before the edge gets to the last of them.
pub const DARK: f32 = 0.22;
/// And here the lines of the header that have no place in the bar, so something else can come in.
pub const EARLY: f32 = 0.6;
/// Where an item that has to be gone at `gone` begins to fade: not before the panel can be read.
fn from(gone: f32) -> f32 {
    (gone * 0.55).max(0.07).min(gone * 0.9)
}
/// How strong `q` is, an item that only the bar has, and how far to the right it may be seen.
/// It stays until something would lie on it, and comes back when nothing does. `seen` gives
/// the panel and its surface at any moment, as seen from where the bar is now.
#[allow(clippy::too_many_arguments)]
fn stay(pa: &Painter, q: Rect, o: f32, away: f32, bar: &Carried, say: &control::Say, bell: bool, seen: &dyn Fn(f32) -> (Rect, Rect)) -> (f32, f32) {
    let strong = |back: bool| {
        let touch = |o: f32| {
            let (r, surface) = seen(o);
            bar.touches(&bar.places(pa, say, r, travel(o, back as u8 as f32)), !say[2].is_empty(), q, r, surface, bell, o, back)
        };
        // when nothing travels there would be nothing to read once the controls are gone
        let most = if back && bar.time.or(bar.battery).is_none() { EARLY } else { GONE };
        let mut gone = most;
        if let Some(n) = (1..=10).find(|n| touch(most * *n as f32 / 10.0)) {
            let mut free = most * (n - 1) as f32 / 10.0;
            gone = most * n as f32 / 10.0;
            // to the point, or it would jump when the bar changes its size
            for _ in 0..6 {
                let half = (free + gone) / 2.0;
                if touch(half) { gone = half } else { free = half }
            }
            gone = free.max(0.01);
        }
        leaving(o, from(gone), gone)
    };
    let a = if away > 0.0 { lerp(strong(false)..=strong(true), away) } else { strong(false) };
    let right = bar.places(pa, say, seen(o).0, travel(o, away)).sweep(q);
    // on the way back it is there as a whole
    (a, right + (q.right() + 2.0 - right).max(0.0) * away)
}
/// Take out of the bar what the panel has too: it travels there.
fn take(pa: &Painter, items: &mut Vec<(&str, Rect)>, bar: &mut Carried, cfg: &Config, a: &Facts, time: &str) {
    let mut out = |id: &str| items.iter().position(|i| i.0 == id).map(|n| items.remove(n).1.left_center());
    let clock = out("clock");
    bar.battery = out("battery").filter(|_| a.st.battery.is_some());
    bar.day = clock.filter(|_| cfg.clock_date);
    bar.time = clock.map(|p| p + vec2(wide(pa, a.clock, &semi(TEXT)) - wide(pa, time, &semi(TEXT)), 0.0));
}
/// The controls of the panel. They are uncovered by its edge, so they need no slow fade.
fn coming(o: f32) -> f32 {
    (o / 0.12).clamp(0.0, 1.0)
}
/// The controls on the way back: they dim evenly while the surface shrinks.
fn going(o: f32) -> f32 {
    ((o - DARK) / 0.6).clamp(0.0, 1.0)
}
/// The lines of the header that have no place in the bar.
fn lines(o: f32, away: f32) -> f32 {
    lerp(coming(o)..=((o - EARLY) / (1.0 - EARLY)).max(0.0), away)
}
/// How far what travels is from the bar. On the way back it runs ahead of the surface.
pub fn travel(o: f32, away: f32) -> f32 {
    lerp(o..=((o - GONE) / (1.0 - GONE)).max(0.0).powi(2), away)
}
/// The bar's content under a message, and the message.
fn under(h: f32) -> f32 {
    (1.0 - (h - 0.2) / 0.5).clamp(0.0, 1.0)
}
fn over(h: f32) -> f32 {
    ((h - 0.05) / 0.5).clamp(0.0, 1.0)
}

/// Four little level bars; they move while somebody looks at them.
pub fn bars(pa: &Painter, at: Pos2, k: f32, c: Color32, time: Option<f64>) {
    for i in 0..4 {
        let h = match time {
            Some(t) => 4.0 + 8.0 * ((t * (4.2 + i as f64 * 1.1) + i as f64 * 2.1).sin() * 0.5 + 0.5) as f32,
            None => [7.0, 11.0, 8.0, 10.0][i],
        } * k;
        pa.rect_filled(Rect::from_min_size(pos2(at.x + i as f32 * 4.0 * k, at.y - h / 2.0), vec2(2.2 * k, h)), 1.1 * k, c);
    }
}

/// The cover of the current song as a texture.
fn cover(ctx: &egui::Context, m: Option<&Media>) -> Option<egui::TextureId> {
    static TEX: Mutex<Option<(usize, egui::TextureHandle)>> = Mutex::new(None);
    let art = m?.art.clone()?;
    let key = std::sync::Arc::as_ptr(&art) as usize;
    let mut g = TEX.lock().unwrap();
    if g.as_ref().is_none_or(|t| t.0 != key) {
        *g = Some((key, ctx.load_texture("cover", art, egui::TextureOptions::LINEAR)));
    }
    g.as_ref().map(|t| t.1.id())
}

/// The black capsule with its outward curves.
pub fn capsule(pa: &Painter, r: Rect, radius: f32, fill: Color32) {
    pa.rect_filled(r, CornerRadius { nw: 0, ne: 0, sw: radius as u8, se: radius as u8 }, fill);
    let f = (radius * 0.9).min(12.0);
    theme::flare(pa, r.left_top() + vec2(0.3, 0.0), f, -1.0, fill);
    theme::flare(pa, r.right_top() - vec2(0.3, 0.0), f, 1.0, fill);
}

#[derive(Clone, Default)]
struct Anim {
    shown: Spring,
    open: Spring,
    /// 1 while the panel is not wanted: closing looks different from opening
    away: Spring,
    side: Spring,
    /// size of the bar and height of the panel, in hundreds of points
    w: Spring,
    h: Spring,
    tall: Spring,
    /// the message that is shown or fading, and how far it has come in
    msg: Option<Hud>,
    hud: Spring,
    /// the lit dot travels from desktop to desktop; the volume bar glides
    dot: Spring,
    vol: Spring,
    lift: Spring,
    /// the edge of light, and what it has answered already
    cord: crate::glow::Cord,
    said: Option<std::time::Instant>,
    was: [bool; 2],
    last: f64,
    pass: Option<bool>,
}
static AN: Mutex<Option<Anim>> = Mutex::new(None);

/// Day and time, written the way the user likes.
pub fn when(cfg: &Config) -> (String, String) {
    use chrono::{Datelike, Timelike};
    let n = chrono::Local::now();
    let en = tr("a", "b") == "b";
    let half = match cfg.clock_style.as_str() { "24" => false, "12" => true, _ => en };
    let time = if half { n.format("%-I:%M %p").to_string() } else { format!("{:02}{}{:02}", n.hour(), if en { ':' } else { '.' }, n.minute()) };
    let day = if en { n.format("%a %-d %b").to_string() } else {
        let d = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"][n.weekday().num_days_from_monday() as usize];
        let m = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"][n.month0() as usize];
        format!("{d} {} {m}", n.day())
    };
    (day, time)
}
/// An hour like 18.15 (as a number), written the way the user likes.
pub fn hour(cfg: &Config, h: f32) -> String {
    let m = (h.rem_euclid(24.0) * 60.0).round() as u32 % 1440;
    let en = tr("a", "b") == "b";
    let half = match cfg.clock_style.as_str() { "24" => false, "12" => true, _ => en };
    let (h, m) = (m / 60, m % 60);
    if half { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) } else { format!("{h:02}{}{m:02}", if en { ':' } else { '.' }) }
}
fn clock(cfg: &Config) -> String {
    let (d, t) = when(cfg);
    if cfg.clock_date { format!("{d}  {t}") } else { t }
}

/// Width and height of a message.
fn size_of(pa: &Painter, h: &Hud) -> Vec2 {
    match h {
        Hud::Badge(t) => vec2((wide(pa, t, &semi(12.0)) + 48.0).clamp(150.0, W), H),
        Hud::Desktop(_, n) => vec2((*n as f32 * 26.0 + 40.0).max(150.0), H + 2.0),
        Hud::Volume(..) => vec2(300.0, H + 2.0),
        Hud::Charge(..) => vec2(236.0, H + 4.0),
        Hud::Note(_) => vec2(W, 62.0),
        Hud::Song => vec2(340.0, 60.0),
    }
}

/// Draw a message inside `r`. When the edge of light shows the level (`lit`), it needs no bar.
#[allow(clippy::too_many_arguments)]
fn message(ctx: &egui::Context, pa: &Painter, r: Rect, h: &Hud, dot: f32, vol: f32, st: &Stats, media: Option<&Media>, art: Option<egui::TextureId>, lit: bool) {
    let c = pal();
    let (y, cx) = (r.center().y, r.center().x);
    match h {
        Hud::Badge(t) => { theme::text(pa, r.center(), Align2::CENTER_CENTER, t, semi(12.0), c.text, r.width() - 24.0); }
        Hud::Desktop(_, n) => {
            let x0 = cx - (*n as f32 - 1.0) * 13.0;
            for k in 0..*n {
                pa.circle_filled(pos2(x0 + k as f32 * 26.0, y), 10.0, c.shell_card);
            }
            pa.circle_filled(pos2(x0 + dot * 26.0, y), 11.0, c.fill);
            for k in 0..*n {
                let near = 1.0 - (dot - k as f32).abs().min(1.0);
                pa.text(pos2(x0 + k as f32 * 26.0, y - 0.5), Align2::CENTER_CENTER, format!("{}", k + 1), semi(11.0), mix(alpha(c.text, 0.75), Color32::WHITE, near));
            }
        }
        Hud::Volume(v, m) => {
            theme::icon(pa, pos2(r.left() + 24.0, y), if *m || *v == 0 { ic::MUTE } else { ic::VOLUME }, 14.0, c.text);
            if lit {
                pa.text(pos2(r.left() + 42.0, y), Align2::LEFT_CENTER, if *m { tr("Bisu", "Muted") } else { "Volume" }, semi(12.0), c.text);
                pa.text(pos2(r.right() - 18.0, y), Align2::RIGHT_CENTER, format!("{v}%"), semi(12.0), c.text);
                return;
            }
            let b = Rect::from_min_max(pos2(r.left() + 42.0, y - 3.0), pos2(r.right() - 54.0, y + 3.0));
            pa.rect_filled(b, 3.0, alpha(c.text, 0.2));
            pa.rect_filled(Rect::from_min_size(b.min, vec2(b.width() * vol.clamp(0.0, 1.0), 6.0)), 3.0, if *m { c.off } else { c.text });
            pa.text(pos2(r.right() - 16.0, y), Align2::RIGHT_CENTER, format!("{v}%"), semi(12.0), c.text);
        }
        Hud::Charge(v, on) => {
            let v = st.battery.map(|b| b.0).unwrap_or(*v);
            let tint = if *on { theme::GREEN } else { theme::ORANGE };
            ring(pa, pos2(r.left() + 25.0, y), 9.0, 2.4, v as f32 / 100.0, tint, alpha(c.text, 0.16));
            theme::icon(pa, pos2(r.left() + 25.0, y), if *on { ic::BOLT } else { ic::BATTERY }, 8.5, tint);
            pa.text(pos2(r.left() + 45.0, y), Align2::LEFT_CENTER, if *on { tr("Mengisi daya", "Charging") } else { tr("Pakai baterai", "On battery") }, semi(12.0), c.text);
            pa.text(pos2(r.right() - 18.0, y), Align2::RIGHT_CENTER, format!("{v}%"), semi(12.0), tint);
        }
        Hud::Note(n) => {
            crate::overlay::win_icon(ctx, pa, Rect::from_center_size(pos2(r.left() + 36.0, y), Vec2::splat(34.0)), &n.target, &n.app, 1.0);
            let (x, w) = (r.left() + 64.0, r.width() - 84.0);
            theme::text(pa, pos2(x, y - 9.0), Align2::LEFT_CENTER, &n.title, semi(12.0), c.text, w - 60.0);
            theme::text(pa, pos2(x, y + 10.0), Align2::LEFT_CENTER, if n.body.is_empty() { &n.app } else { &n.body }, reg(11.0), c.sub, w);
            theme::text(pa, pos2(r.right() - 18.0, y - 9.0), Align2::RIGHT_CENTER, &n.app, reg(10.0), c.sub, 64.0);
        }
        Hud::Song => {
            let Some(m) = media else { return };
            let t = Rect::from_center_size(pos2(r.left() + 34.0, y), Vec2::splat(40.0));
            match art {
                Some(i) => theme::image(pa, t, i, 9.0, Color32::WHITE, theme::UV),
                None => theme::art(pa, t, "musik", 1.0),
            }
            let (x, w) = (r.left() + 66.0, r.width() - 112.0);
            theme::text(pa, pos2(x, y - 9.0), Align2::LEFT_CENTER, &m.title, semi(12.0), c.text, w);
            theme::text(pa, pos2(x, y + 10.0), Align2::LEFT_CENTER, &m.artist, reg(11.0), c.sub, w);
            bars(pa, pos2(r.right() - 34.0, y), 1.1, m.accent, Some(ctx.input(|i| i.time)));
        }
    }
}

pub fn paint(ctx: &egui::Context, demo: bool) {
    let (cfg, st, media, hud, since, show, hover, panel, desk, bt, low, shelf, side, timer, unseen) = {
        let s = shared::get();
        if !demo {
            crate::hotkeys::watch_panel(s.panel); // a button in the panel may have closed it
        }
        (s.cfg.clone(), s.stats.clone(), s.media.clone(), s.hud.clone().map(|h| h.0), s.hud.as_ref().map(|h| h.1), s.notch.show, s.notch.hover, s.panel, s.desktops, s.radios.bluetooth == Some(true), s.low_battery(), s.shelf.clone(), s.notes_page && s.cfg.notifications, s.timer, s.unseen)
    };
    let art = cover(ctx, media.as_ref());
    let mut g = AN.lock().unwrap();
    let an = g.get_or_insert_with(Anim::default);
    let now = ctx.input(|i| i.time);
    let dt = motion::step(&mut an.last, now);
    let goals = [show, panel, side].map(|b| b as u8 as f32);
    for (s, g) in [&mut an.shown, &mut an.open, &mut an.side].into_iter().zip(goals) {
        if demo { *s = Spring::at(g * motion::filmed()) } else { s.go(g, Feel::Normal, dt) }
    }
    if demo {
        an.shown = Spring::at(1.0);
    }
    let o = an.open.x.clamp(0.0, 1.0);
    if demo || !panel && an.open.still(0.0) { an.away = Spring::at(0.0) } else { an.away.go(!panel as u8 as f32, Feel::Quick, dt) }
    // the last bit of a spring is slow: the way back has its own look long before it ends
    let away = (an.away.x / 0.7).clamp(0.0, 1.0);
    let c = pal();
    let scr = ctx.screen_rect();
    let full = cfg.notch_layout == "full_width_bar";
    let island = cfg.notch_shape == "island" && !full;
    // ---- how big the bar wants to be
    let pa0 = ctx.layer_painter(egui::LayerId::background());
    let song = cfg.show_music && media.as_ref().is_some_and(|m| m.playing);
    let facts = Facts { st: &st, media: media.as_ref(), art, clock: &clock(&cfg), bt, timer: timer.map(|t| (control::left(t), t.0.saturating_duration_since(std::time::Instant::now()).as_secs_f32() / t.1.max(1) as f32)), time: (hover && song && !panel).then_some(now) };
    let bar_h = if island { 28.0 } else { H };
    let plain = vec2(if cfg.notch_size == "wide" { W } else { (status(&pa0, Rect::ZERO, 1.0, &cfg, &facts, c.text, false).max(desk.1 as f32 * 14.0 + 60.0) / 4.0).ceil().clamp(30.0, W * 1.25 / 4.0) * 4.0 }, bar_h);
    if let Some(h) = &hud {
        if an.msg.as_ref().is_none_or(|m| std::mem::discriminant(m) != std::mem::discriminant(h)) {
            an.hud = Spring::at(0.0);
            if let Hud::Volume(v, _) = h { an.vol = Spring::at(*v as f32 / 100.0) }
            if let Hud::Desktop(..) = h { an.dot = Spring::at(an.dot.x) }
        }
        an.msg = Some(h.clone());
    }
    let talk = hud.is_some() && !panel;
    let want = match (&an.msg, talk) { (Some(m), true) => size_of(&pa0, m), _ => plain };
    let lift = hover && !panel && !talk;
    let tall = control::tall(&cfg);
    // the panel may use what the cards under it leave of the screen
    let cards = if cfg.show_music && media.is_some() && !control::editing() { MUSIC + GAP } else { 0.0 } + if cfg.file_shelf && !shelf.is_empty() { 64.0 + GAP } else { 0.0 };
    let tall = tall.min(scr.height() - cards - 14.0);
    let (dot, vol) = match &an.msg { Some(Hud::Desktop(i, _)) => (*i as f32, an.vol.x), Some(Hud::Volume(v, m)) => (an.dot.x, if *m { 0.0 } else { *v as f32 / 100.0 }), _ => (desk.0 as f32, an.vol.x) };
    let quiet = an.w.x == 0.0 || demo;
    let mut moving = false;
    for (s, goal, feel) in [
        (&mut an.w, (want.x + lift as u8 as f32 * 10.0) / 100.0, Feel::Normal),
        (&mut an.h, (want.y + lift as u8 as f32 * 2.0) / 100.0, Feel::Normal),
        (&mut an.tall, tall / 100.0, Feel::Normal),
        (&mut an.hud, talk as u8 as f32, Feel::Normal),
        (&mut an.dot, dot, Feel::Normal),
        (&mut an.vol, vol, Feel::Quick),
        (&mut an.lift, lift as u8 as f32, Feel::Quick),
    ] {
        if quiet { *s = Spring::at(goal) } else { s.go(goal, feel, dt) }
        // hundreds of points: a tenth of a pixel is the end of the way
        if (s.x - goal).abs() < 0.001 && s.v.abs() < 0.03 {
            *s = Spring::at(goal);
        }
        moving |= !s.still(goal);
    }
    // ---- the edge of light answers what happens
    let lit = cfg.daylight_shell;
    let here = p::cursor_pos().0 as f32 / ctx.pixels_per_point() - ctx.input(|i| i.viewport().inner_rect).map_or(0.0, |r| r.left()) - scr.left();
    if since != an.said && !demo {
        an.said = since;
        if let (Some(h), true, true) = (&hud, lit, !panel) {
            let (p, amp) = match h {
                Hud::Note(_) => (0.09, 7.0),
                Hud::Volume(..) => (vol, 1.8),
                Hud::Desktop(..) => (0.5, 2.0),
                Hud::Song => (0.12, 5.0),
                Hud::Charge(v, _) => (*v as f32 / 100.0, 5.0),
                Hud::Badge(_) => (0.5, 3.0),
            };
            an.cord.pluck(now, p, amp);
        }
    }
    let was = std::mem::replace(&mut an.was, [panel, lift]);
    if was != an.was && lit && !demo {
        if was[0] != panel {
            an.cord.pluck(now, 0.5, if panel { 5.0 } else { -6.0 });
        } else if lift && !panel {
            // the pointer touches the string where it comes in
            an.cord.pluck(now, 0.5 + (here - scr.width() / 2.0) / (an.w.x * 100.0).max(1.0), 1.6);
        }
    }
    let sings = lit && song && !panel && !demo && motion::small() && (hover && !talk || matches!(hud, Some(Hud::Song)));
    let loud = if sings { crate::sound::level() } else { 0.0 };
    // up at once, down softly, like the string it moves
    an.cord.loud = if loud > an.cord.loud { an.cord.loud + (loud - an.cord.loud) * 0.6 } else { (an.cord.loud - dt * 4.5).max(loud) };
    if demo && matches!(hud, Some(Hud::Song)) {
        an.cord.loud = 0.9;
    }
    let waves = an.cord.moves(now);
    if o < 0.01 {
        an.tall = Spring::at(tall / 100.0);
    }
    let tall = an.tall.x * 100.0;
    let (bw, bh) = (an.w.x * 100.0, an.h.x * 100.0);
    let top = scr.top() + if island { 5.0 } else { 0.0 };
    let up = (1.0 - an.shown.x) * (bh + 9.0);
    // a bar of width `w` keeps its place: the corner it sits in, or the middle
    let spread = |w: f32| -> f32 {
        match cfg.notch_position.as_str() {
            _ if full => scr.center().x - w / 2.0,
            "top_left" => scr.left() + 18.0,
            "top_right" => scr.right() - 18.0 - w,
            _ => scr.center().x - w / 2.0,
        }
    };
    let rest = if full { Rect::from_min_size(scr.min, vec2(scr.width(), H)) } else { Rect::from_min_max(pos2(spread(plain.x), scr.top()), pos2(spread(plain.x) + plain.x, top + plain.y)) };
    // the notification side grows to the left, or to the right when the Notch sits in the left corner
    let beside = SIDE * an.side.x.clamp(0.0, 1.0);
    let flip = cfg.notch_position == "top_left" && !full;
    // the surface when the panel is `o` open, without and with that side
    let grow = |o: f32| {
        let mw = bw + (W - bw) * o;
        let main = Rect::from_min_size(pos2(spread(mw), top - up), vec2(mw, bh + (tall - bh) * o));
        let d = vec2(beside * o, 0.0);
        (main, if flip { Rect::from_min_max(main.min, main.max + d) } else { Rect::from_min_max(main.min - d, main.max) })
    };
    let (main, r) = grow(o);
    let body = Rect::from_min_size(pos2(spread(W), main.top()), vec2(W, tall));
    let say = control::say(&cfg, &st);
    // asked for only when it is seen
    let picture = (o > 0.0 || cfg.notch_pic.bar && !full).then(|| crate::pic::get(ctx, &cfg.notch_pic).ok().flatten()).flatten();
    let mut hot = r.union(rest);
    let round = match cfg.corner_style.as_str() { "pill" => 16.0, "square" => 4.0, _ => 13.0 };
    let radius = (round + 3.0 * an.hud.x * (bh > 40.0) as u8 as f32 + 7.0 * o).min(bh / 2.0 + 7.0 * o);
    // the bar can follow the theme, the wallpaper, or stay solid
    let fg = c.text;
    let mut acts: Acts = vec![];
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let pa = ui.painter().clone();
        if an.shown.x <= 0.001 {
            return;
        }
        let corners = CornerRadius { nw: if island { radius as u8 } else { 0 }, ne: if island { radius as u8 } else { 0 }, sw: radius as u8, se: radius as u8 };
        let backdrop = |r: Rect| {
            if cfg.notch_backdrop != "solid" {
                if let Some(t) = crate::wallpaper::current(ctx) {
                    let q = (r.left() - scr.left()) / scr.width() * 0.25 + 0.36;
                    // "frosted" samples a tiny strip, which the GPU smears into a soft blur
                    let h = if cfg.notch_backdrop == "frosted" { 0.004 } else { r.height() / 860.0 };
                    let uv = Rect::from_min_size(pos2(q, 0.0), vec2(r.width() / 1536.0, h));
                    pa.add(egui::epaint::RectShape::filled(r, corners, Color32::WHITE).with_texture(t.id(), uv));
                }
                pa.rect_filled(r, corners, alpha(c.shell, if cfg.notch_backdrop == "frosted" { 0.62 } else { 0.42 }));
                pa.rect_stroke(r, corners, Stroke::new(1.0_f32, alpha(c.text, 0.10)), egui::StrokeKind::Inside);
            } else {
                let plain = |pa: &Painter| if island { pa.rect_filled(r, corners, c.shell); } else { capsule(pa, r, radius, c.shell) };
                if lit && waves && r.width() > 4.0 * radius {
                    // the corners stay, the part between them follows the string
                    for (a, b) in [(scr.left(), r.left() + radius + 1.0), (r.right() - radius - 1.0, scr.right())] {
                        plain(&pa.with_clip_rect(Rect::from_x_y_ranges(a..=b, scr.y_range())));
                    }
                    crate::glow::body(&pa, r, radius, c.shell, &an.cord, now);
                } else {
                    plain(&pa);
                }
            }
        };
        if full && o < 0.999 {
            pa.rect_filled(Rect::from_min_size(pos2(scr.left(), scr.top() - up), vec2(scr.width(), H)), 0.0, c.shell);
        }
        if !full || o > 0.0 || an.hud.x > 0.0 {
            backdrop(r);
        }
        if let (Some(s), true) = (&picture, o > 0.0 || cfg.notch_pic.bar && !full) {
            // where the notification side begins, the picture ends straight
            let mut round = corners;
            if beside * o > 1.0 {
                if flip { (round.ne, round.se) = (0, 0) } else { (round.nw, round.sw) = (0, 0) }
            }
            crate::pic::notch(&pa, s, &cfg.notch_pic, main, body, control::head(&cfg), round, o, s.there(ctx), 1.0);
            // the view of this hour says when the sun goes, or comes back
            if let (true, Some((up, down))) = (cfg.notch_pic.file == crate::pic::HOUR && cfg.notch_pic.layout == "cover", crate::day::now().1) {
                let (sun, h) = (crate::day::now().0, |h: f32| crate::notch::hour(&cfg, h));
                let t = if sun.up() { format!("{} {}", tr("Terbenam", "Sunset"), h(down)) } else { format!("{} {}", tr("Terbit", "Sunrise"), h(up)) };
                let mut p = pa.with_clip_rect(r);
                p.set_opacity(lines(o, away));
                let g = p.layout_no_wrap(t, semi(11.0), c.text);
                let q = Rect::from_min_size(pos2(body.left() + 15.0, main.top() + control::head(&cfg) - 28.0), g.size() + vec2(18.0, 8.0));
                p.rect_filled(q, 10.0, alpha(c.shell, 0.72));
                p.galley(q.min + vec2(9.0, 4.0), g, c.text);
            }
        }
        let line = if full { Rect::from_min_size(pos2(scr.left() + 6.0, scr.top() - up), vec2(scr.width() - 12.0, H)) } else { Rect::from_min_size(main.min, vec2(main.width(), bh)) };
        // the bar's own content makes way for a message, and both for the panel
        let faded = |a: f32| { let mut p = pa.with_clip_rect(if full { scr } else { r }); p.set_opacity(a.clamp(0.0, 1.0)); p };
        // a message pushes the content down and out: their middles stay this far apart, so
        // both can be seen half way without lying on each other
        let push = match &an.msg { Some(m) if an.hud.x > 0.0 => (size_of(&pa, m).y - 4.0) / 2.0, _ => 0.0 };
        let mut bar = Carried { t: travel(o, away), a: under(an.hud.x).max(coming(o)), ..Default::default() };
        if full || o < 1.0 {
            let line = if full { line } else { line.translate(vec2(0.0, an.hud.x * push)) };
            // laid out at the width it is made for, so nothing slides about while the bar grows
            let sit = if full { line } else { Rect::from_center_size(line.center(), vec2(plain.x.min(line.width().max(plain.x * 0.94)), line.height())) };
            let y = sit.center().y - 0.5;
            let mut items: Vec<(&str, Rect)> = lay(&pa, sit, 1.0, &cfg, &facts).0.into_iter().map(|(i, x, w)| (i, Rect::from_min_size(pos2(x, y - 6.0), vec2(w, 12.0)))).collect();
            // a full-width bar keeps everything
            if o > 0.0 && !full {
                take(&pa, &mut items, &mut bar, &cfg, &facts, &say[1]);
            }
            if cfg.notifications && unseen {
                items.push(("unseen", Rect::from_center_size(pos2(line.left() + 6.5, line.center().y), Vec2::splat(5.2))));
            }
            let w = 14.0;
            if cfg.show_badge && !full && desk.1 > 1 {
                let x0 = line.center().x - desk.1 as f32 * w / 2.0;
                items.push(("desktops", Rect::from_min_size(pos2(x0, line.bottom() - 4.0), vec2(desk.1 as f32 * w, 1.6))));
            }
            if !full && o >= if away > 0.0 { EARLY } else { GONE } {
                items.clear();
            }
            let seen = |o: f32| {
                let (m, r) = grow(o);
                let d = vec2(main.center().x - m.center().x, 0.0);
                (body.translate(d), r.translate(d))
            };
            for (id, q) in items {
                let mut p = faded(if full { 1.0 } else { under(an.hud.x) });
                if o > 0.0 && !full {
                    let (a, right) = stay(&pa, q, o, away, &bar, &say, cfg.notifications, &seen);
                    p.multiply_opacity(a);
                    p.set_clip_rect(Rect::from_min_max(r.min, pos2(r.right().min(right), r.bottom())));
                }
                match id {
                    "unseen" => { p.circle_filled(pos2(line.left() + 6.5, line.center().y), 2.6, theme::RED); }
                    "desktops" => for k in 0..desk.1 {
                        let near = 1.0 - (an.dot.x - k as f32).abs().min(1.0);
                        let q = Rect::from_min_size(pos2(q.left() + k as f32 * w + 2.0, q.top()), vec2(w - 4.0, 1.6));
                        p.rect_filled(q, 0.8, mix(alpha(fg, 0.16), c.accent.lerp_to_gamma(fg, 0.2), near));
                    },
                    _ => { item(&p, id, q.left(), y, 1.0, &cfg, &facts, fg, true); }
                }
            }
        }
        let said = over(an.hud.x) * unsaid(o);
        if let (Some(m), true) = (&an.msg, said > 0.0) {
            let size = size_of(&pa, m);
            let q = Rect::from_center_size(pos2(main.center().x, main.top() + bh / 2.0), size);
            message(ctx, &faded(said), q.translate(vec2(0.0, (an.hud.x - 1.0) * push)), m, an.dot.x, an.vol.x, &st, media.as_ref(), art, lit);
        }
        if lit {
            let q = if full && o < 0.5 && an.hud.x < 0.5 { line.expand2(vec2(6.0, 0.0)) } else { r };
            let mut lie = crate::glow::Lie::of(crate::day::rim());
            // a level is shown by the same light: the sun goes to it and back
            let level = match &an.msg { Some(Hud::Volume(..)) => Some((an.vol.x, None)), Some(Hud::Charge(v, on)) => Some((*v as f32 / 100.0, Some(if *on { theme::GREEN } else { theme::ORANGE }))), _ => None };
            if let Some((v, tint)) = level.filter(|_| an.hud.x > 0.0) {
                lie.at += (v.clamp(0.03, 0.97) - lie.at) * an.hud.x;
                lie.level = an.hud.x;
                if let Some(t) = tint { lie.rim.c = mix(lie.rim.c, t, an.hud.x) }
            }
            if low {
                lie.rim.c = mix(lie.rim.c, theme::RED, 1.0 - o);
                lie.rim.a += (1.0 - lie.rim.a) * (1.0 - o);
            }
            if full && o < 0.5 { lie.a = 0.8 }
            // only the solid surface moves with the string
            let still = Default::default();
            crate::glow::below(&pa, q, if full && o < 0.5 && an.hud.x < 0.5 { 0.0 } else { radius }, lie, if cfg.notch_backdrop == "solid" { &an.cord } else { &still }, now);
        }
        if low && o < 0.05 && !lit {
            pa.rect_filled(Rect::from_min_size(line.left_bottom() + vec2(12.0, -2.0), vec2(line.width() - 24.0, 2.0)), 1.0, theme::RED);
        }
        if o > 0.0 {
            // it takes clicks from its first picture on, and none on its way out
            ui.add_enabled_ui(panel || demo, |ui| {
            let f = lerp(coming(o)..=going(o), away);
            // while it grows, its edge cuts through controls: they must not stick out of the round corners
            let cut = 0.3 * radius * ((1.0 - o) * 8.0).min(1.0);
            let clip = pa.with_clip_rect(Rect::from_min_max(r.min + vec2(cut, 0.0), r.max - vec2(cut, cut)));
            ui.set_clip_rect(scr);
            if panel {
                hot = hot.union(body);
            }
            let on = Panel { ctx, a: f, o, bar, lines: lines(o, away), say: &say, surface: r, fresh: o < 0.15, cfg: &cfg, shelf: &shelf, st: &st, live: panel || demo, glass: picture.as_ref().filter(|_| cfg.notch_pic.layout == "full").map_or(1.0, |s| s.glass(&cfg.notch_pic)), off: ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default() };
            on.control(ui, &clip, body, side, &mut acts);
            if an.side.x > 0.6 && side {
                let x = if flip { body.right() } else { body.left() - SIDE };
                on.notes(ui, &clip, Rect::from_min_size(pos2(x, body.top()), vec2(SIDE, tall)), &mut acts);
                clip.vline(if flip { body.right() } else { body.left() }, (body.top() + 15.0)..=(body.bottom() - 14.0), Stroke::new(1.0_f32, alpha(c.border, f)));
            }
            // cards under the panel: the song, and files waiting on the shelf
            // (as wide as the open panel from the start, so they come a little softer)
            let on = Panel { a: lerp((o / 0.3).min(1.0)..=going(o), away), ..on };
            let shell = alpha(c.shell, on.a);
            let mut y = main.bottom() + GAP;
            if let (Some(m), true) = (&media, cfg.show_music && !control::editing()) {
                let q = Rect::from_min_size(pos2(body.left(), y), vec2(W, MUSIC));
                pa.rect_filled(q, CornerRadius::same(18), shell);
                on.music(ui, &pa, q, m, art, &mut acts);
                hot = hot.union(q);
                y += MUSIC + GAP;
            }
            if cfg.file_shelf && !shelf.is_empty() {
                let q = Rect::from_min_size(pos2(body.left(), y), vec2(W, 64.0));
                pa.rect_filled(q, CornerRadius::same(18), shell);
                on.files(ui, &pa, q);
                hot = hot.union(q);
            }
            });
        }
        if !demo && an.shown.x > 0.5 && !panel {
            let res = ui.interact(line.union(if an.hud.x > 0.5 { r } else { line }), Id::new("notch"), Sense::click());
            if res.clicked() {
                match an.msg.clone().filter(|_| talk) {
                    Some(Hud::Note(n)) if !n.target.is_empty() => control::open_note(n.id, n.target, &mut acts),
                    _ => acts.push(Box::new(|| crate::pulse::open_panel(false))),
                }
            }
            if res.secondary_clicked() {
                acts.push(Box::new(|| wm::send(Action::Settings)));
            }
            if res.middle_clicked() && media.is_some() {
                acts.push(Box::new(|| sys::media_key(0)));
            }
            if res.hovered() {
                let d: f32 = ctx.input(|i| i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum());
                match cfg.notch_scroll.as_str() {
                    "volume" if d != 0.0 => wm::send(Action::Volume(if d > 0.0 { 4 } else { -4 })),
                    "desktop" if d != 0.0 => wm::send(if d > 0.0 { Action::WsPrev } else { Action::WsNext }),
                    _ => {}
                }
            }
        }
        // files dropped on the Notch wait on the shelf
        let drops: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if cfg.file_shelf && !drops.is_empty() {
            let mut s = shared::get();
            for d in drops {
                if !s.shelf.contains(&d) {
                    s.shelf.push(d);
                }
            }
            s.panel = true;
            s.panel_at = std::time::Instant::now();
            crate::hotkeys::watch_panel(true);
        }
    });
    for a in acts {
        std::thread::spawn(a);
    }
    if demo {
        return;
    }
    let ppp = ctx.pixels_per_point();
    let off = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
    let px = |r: Rect| { let r = r.translate(off); p::Rect { l: (r.left() * ppp) as i32, t: (r.top() * ppp) as i32, r: (r.right() * ppp) as i32, b: (r.bottom() * ppp) as i32 } };
    let hover = {
        let mut s = shared::get();
        s.notch.rest = px(rest);
        s.notch.live = px(hot);
        s.notch.hover
    };
    let dropping = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let pass = !(hover || dropping || cfg.file_shelf && show && p::key_down(1)) || an.shown.x < 0.3;
    let hwnd = fx::NOTCH.load(Ordering::Relaxed);
    if hwnd != 0 && an.pass != Some(pass) {
        an.pass = Some(pass);
        p::click_through(hwnd, pass);
    }
    if hwnd != 0 && !pass && hover && ctx.input(|i| i.pointer.latest_pos()).is_none() && p::tell_pointer(hwnd) {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    if !an.shown.still(goals[0]) || !an.open.still(goals[1]) || panel && !demo && !an.away.still(0.0) || !an.side.still(goals[2]) || moving || lit && waves || sings {
        ctx.request_repaint();
    } else if !show {
    } else if song && (panel || hover) || matches!(hud, Some(Hud::Song)) {
        ctx.request_repaint_after(Duration::from_millis(33)); // the bars of the song
    } else if timer.is_some() {
        // just after the second that is shown is over
        let ms = timer.map_or(0, |t| t.0.saturating_duration_since(std::time::Instant::now()).subsec_millis());
        ctx.request_repaint_after(Duration::from_millis(ms as u64 + 20));
    } else if panel {
        ctx.request_repaint_after(Duration::from_millis(1000));
    }
    drop(g);
    if fx::NOTCH.load(Ordering::Relaxed) == 0 {
        crate::adopt("LaneKit Notch", &fx::NOTCH, true, &cfg);
        if let Some(a) = AN.lock().unwrap().as_mut() {
            a.pass = None;
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_something_to_read() {
        assert_eq!((unsaid(0.0), unsaid(1.0)), (1.0, 0.0));
        assert_eq!((coming(0.0), coming(1.0)), (0.0, 1.0));
        assert_eq!((under(0.0), under(1.0), over(0.0), over(1.0)), (1.0, 0.0, 0.0, 1.0));
        assert_eq!(coming(0.25), 1.0, "easy to read a quarter of the way");
        let part = |i: i32| i as f32 / 200.0;
        for (o, h) in (0..=200).flat_map(|o| (0..=200).map(move |h| (part(o), part(h)))) {
            // nothing travels and the bar goes as early as it ever does, or something travels
            let alone = (leaving(o, from(0.1), 0.1) * under(h)).max(over(h) * unsaid(o)).max(coming(o));
            let travels = under(h).max(coming(o)).max(over(h) * unsaid(o));
            assert!(alone >= 0.6 && travels >= 0.6, "o {o} h {h}: {alone} {travels}");
        }
    }

    #[test]
    fn closing_has_its_own_look_and_the_same_ends() {
        let part = |i: i32| i as f32 / 200.0;
        let looks = |o: f32, away: f32| [travel(o, away), lines(o, away), lerp(coming(o)..=going(o), away)];
        for o in (0..=200).map(part) {
            assert_eq!(looks(o, 0.0), [o, coming(o), coming(o)], "opening is as it was");
            assert!(travel(o, 1.0) <= o, "what travels runs ahead at {o}");
            for away in (0..=200).map(part) {
                assert!(looks(0.0, away) == [0.0; 3] && looks(1.0, away).iter().all(|x| (x - 1.0).abs() < 1e-6), "a panel at rest shows no direction");
                for next in [looks(o + 0.005, away), looks(o, away + 0.005)] {
                    assert!(looks(o, away).iter().zip(next).all(|(a, b)| (a - b).abs() < 0.05), "a jump at {o} {away}");
                }
            }
        }
        assert_eq!((travel(GONE, 1.0), going(DARK), lines(EARLY, 1.0)), (0.0, 0.0, 0.0));
    }

    /// Several bars on their way into the panel and back, with the real letters.
    #[test]
    fn the_bar_stays_until_something_would_lie_on_it() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let pa = ctx.layer_painter(egui::LayerId::background());
            let list = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
            let song = Media { title: "A song with quite a long name".into(), playing: true, ..Default::default() };
            for (left, right, power, media) in [
                ("clock", "network cpu ram battery", true, None),
                ("clock", "network cpu ram battery", true, Some(&song)),
                ("clock", "network cpu ram battery", false, Some(&song)),
                ("battery", "clock network cpu ram", true, None),
                ("network clock", "battery cpu ram", true, None),
                ("network cpu ram", "clock battery", false, None),
            ] {
                let cfg = Config { notch_left: list(left), notch_right: list(right), ..Config::default() };
                let st = Stats { cpu: 12, ram: 47, battery: power.then_some((80, false)), online: true };
                let facts = Facts { st: &st, media, art: None, clock: &clock(&cfg), bt: false, timer: None, time: None };
                let say = control::say(&cfg, &st);
                let w = status(&pa, Rect::ZERO, 1.0, &cfg, &facts, Color32::WHITE, false);
                let body = Rect::from_min_size(pos2(300.0, 0.0), vec2(W, 485.0));
                let seen = |o: f32| {
                    let size = vec2(w + (W - w) * o, H + (body.height() - H) * o);
                    (body, Rect::from_min_size(pos2(body.center().x - size.x / 2.0, 0.0), size))
                };
                let sit = seen(0.0).1;
                let y = sit.center().y - 0.5;
                let mut items: Vec<_> = lay(&pa, sit, 1.0, &cfg, &facts).0.into_iter().map(|(i, x, w)| (i, Rect::from_min_size(pos2(x, y - 6.0), vec2(w, 12.0)))).collect();
                items.push(("desktops", Rect::from_min_size(pos2(sit.center().x - 28.0, sit.bottom() - 4.0), vec2(56.0, 1.6))));
                let mut bar = Carried::default();
                take(&pa, &mut items, &mut bar, &cfg, &facts, &say[1]);
                let travels = bar.time.or(bar.battery).is_some();
                for o in (1..=200).map(|i| i as f32 / 200.0) {
                    let (r, surface) = seen(o);
                    let at = bar.places(&pa, &say, r, o);
                    let mut best = coming(o).max(travels as u8 as f32);
                    for (id, q) in &items {
                        let (a, right) = stay(&pa, *q, o, 0.0, &bar, &say, true, &seen);
                        best = best.max(a);
                        assert!(o > 0.005 || a == 1.0 && right >= q.right(), "{id} jumps at the start");
                        if a == 0.0 {
                            continue;
                        }
                        assert!(o < GONE, "{id} is still there at {o}");
                        assert!(!bar.touches(&at, power, *q, r, surface, true, o, false), "something lies on {id} at {o}");
                        let q = Rect::from_min_max(q.min, pos2(q.right().min(right), q.bottom()));
                        assert!(bar.battery.is_none() || q.width() <= 0.0 || !q.intersects(at.battery.shrink2(vec2(0.0, 3.0))), "{id} lies under the battery at {o}");
                        if left == "clock" && power && media.is_none() {
                            assert!(o > 0.12 || a == 1.0, "{id} comes back late: {a} at {o}");
                        }
                    }
                    assert!(best >= 0.6, "{left} | {right}: only {best} at {o}");
                }
                // and back
                for o in (0..=200).map(|i| i as f32 / 200.0) {
                    let (r, surface) = seen(o);
                    let at = bar.places(&pa, &say, r, travel(o, 1.0));
                    let mut best = going(o).max(travels as u8 as f32);
                    for (id, q) in &items {
                        let (a, right) = stay(&pa, *q, o, 1.0, &bar, &say, true, &seen);
                        best = best.max(a);
                        assert!(right >= q.right(), "{id} is cut at {o}");
                        assert!(o > 0.12 || a == 1.0, "{id} comes back late: {a} at {o}");
                        assert!(a == 0.0 || !bar.touches(&at, power, *q, r, surface, true, o, true), "something lies on {id} at {o}");
                        for (there, b) in [(bar.day, at.day), (bar.time, at.time), (bar.battery, at.battery.shrink2(vec2(0.0, 3.0)))] {
                            assert!(a == 0.0 || there.is_none() || !b.intersects(*q), "{id} lies under what travels at {o}");
                        }
                    }
                    assert!(best >= 0.4, "{left} | {right}: only {best} at {o} on the way back");
                }
                // a small step is a small change, whichever way it goes
                for away in [0.0, 0.5, 1.0_f32] {
                    for (id, q) in &items {
                        let a = |o: f32, away: f32| stay(&pa, *q, o, away, &bar, &say, true, &seen).0;
                        for o in (0..=350).map(|i| i as f32 / 500.0) {
                            let now = a(o, away);
                            assert!((a(o + 0.0005, away) - now).abs() < 0.1, "{id} jumps at {o} {away}");
                            assert!((a(o, (away - 0.01).abs()) - now).abs() < 0.011, "{id} jumps when it turns round at {o} {away}");
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn every_item_stands_somewhere_once() {
        let mut c = Config { notch_left: vec!["battery".into(), "nonsense".into()], notch_right: vec!["clock".into(), "battery".into()], ..Config::default() };
        let [l, r] = sides(&c);
        assert_eq!(l, ["battery"]);
        assert_eq!(r, ["clock", "network", "cpu", "ram"]);
        for i in ITEMS {
            show(&mut c, i, false);
            assert!(!shown(&c, i));
        }
    }
}
