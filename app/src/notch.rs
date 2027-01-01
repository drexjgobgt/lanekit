//! The Notch: a status capsule at the top edge. It is as wide as what it holds,
//! turns into whatever has just happened, and the panel hangs below it.

use crate::widgets::Touch as _;
use crate::config::Config;
use crate::control::{self, Acts, Panel, NECK, SIZE, W};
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

/// Height of the bar.
pub const H: f32 = 32.0;
/// The bar, the panel and the shadow around it.
pub const WINDOW: Vec2 = vec2(SIZE.x + 84.0, H + NECK + SIZE.y + 48.0);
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
    /// the timer belongs to a stretch of work, maybe one that stands still
    pub focus: Option<bool>,
    /// how long Discord has used the microphone
    pub call: Option<String>,
    /// the microphone is muted; false: only the one apps listen to
    pub mute: Option<bool>,
    /// how many things wait on the shelf
    pub shelf: usize,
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
                let c = match a.focus { None => theme::ORANGE, Some(still) => alpha(c_shelf(cfg), if still { 0.5 } else { 1.0 }) };
                ring(pa, pos2(x + 7.0 * k, y), 5.5 * k, 2.0 * k, *part, c, alpha(fg, 0.2));
            }
            19.0 * k + label(x + 19.0 * k, s)
        }
        "call" => {
            let Some(t) = &a.call else { return 0.0 };
            sign(x, ic::PHONE, mix(theme::hex(BLURPLE), fg, 0.25));
            17.0 * k + label(x + 17.0 * k, t)
        }
        "mic" => {
            sign(x, ic::MIC_OFF, if a.mute == Some(true) { theme::RED } else { theme::ORANGE });
            13.0 * k
        }
        "shelf" => {
            sign(x, ic::BOX, c_shelf(cfg));
            17.0 * k + label(x + 17.0 * k, &a.shelf.to_string())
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
/// Discord.
pub const BLURPLE: u32 = 0x5865F2;
/// Who wrote: the first letter on the colour of the app, and the app itself at its edge.
pub fn avatar(ctx: &egui::Context, pa: &Painter, at: Pos2, r: f32, n: &crate::notify::Note, c: Color32, ground: Color32) {
    pa.circle_filled(at, r, c);
    let first = n.title.chars().find(|c| c.is_alphanumeric()).map_or("?".into(), |c| c.to_uppercase().to_string());
    pa.text(at, Align2::CENTER_CENTER, first, semi(r * 0.94), Color32::WHITE);
    let q = Rect::from_center_size(at + Vec2::splat(r * 0.74), Vec2::splat(r * 0.84));
    pa.circle_filled(q.center(), r * 0.56, ground);
    crate::overlay::win_icon(ctx, pa, q, &n.target, &n.app, 1.0);
}
/// The colour of the shelf: the one of the Control Center.
fn c_shelf(cfg: &Config) -> Color32 {
    crate::glass::skin(cfg).lav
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
    if a.call.is_some() {
        right.insert(0, "call");
    }
    if a.shelf > 0 {
        right.insert(0, "shelf");
    }
    if a.mute.is_some() {
        right.insert(0, "mic");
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
// is open, `h`: how far a message has come in.

/// The controls of the panel. They are uncovered by its edge, so they need no slow fade.
fn coming(o: f32) -> f32 {
    (o / 0.35).clamp(0.0, 1.0)
}
/// The controls on the way back: gone before the edge gets to the last of them.
fn going(o: f32) -> f32 {
    ((o - 0.22) / 0.6).clamp(0.0, 1.0)
}
/// The open panel: below the bar, no wider and no higher than the screen has room for. Its scale comes with it.
fn place(scr: Rect, x: f32, top: f32) -> (Rect, f32) {
    let top = top + NECK;
    let k = ((scr.width() - 16.0) / SIZE.x).min((scr.bottom() - top - 8.0) / SIZE.y).clamp(0.3, 1.0);
    let w = SIZE.x * k;
    let l = (x - w / 2.0).max(scr.left() + 8.0).min(scr.right() - 8.0 - w);
    (Rect::from_min_size(pos2(l, top), SIZE * k), k)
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

/// The cover of the current song, the same out of focus, and how dark that has to be made
/// until small light letters can be read on every part of it.
#[derive(Clone, Copy)]
pub struct Cover {
    pub sharp: egui::TextureId,
    pub soft: egui::TextureId,
    pub veil: f32,
}
pub fn cover(ctx: &egui::Context, m: Option<&Media>) -> Option<Cover> {
    type Kept = Option<(usize, [egui::TextureHandle; 2], f32)>;
    static TEX: Mutex<Kept> = Mutex::new(None);
    let art = m?.art.clone()?;
    let key = std::sync::Arc::as_ptr(&art) as usize;
    let mut g = TEX.lock().unwrap();
    if g.as_ref().is_none_or(|t| t.0 != key) {
        let soft = crate::glass::soften(&small(&art, 48), 3.2);
        let veil = veil(crate::glass::ends(&soft)[0]);
        *g = Some((key, [ctx.load_texture("cover", art, egui::TextureOptions::LINEAR), ctx.load_texture("cover-soft", soft, egui::TextureOptions::LINEAR)], veil));
    }
    g.as_ref().map(|t| Cover { sharp: t.1[0].id(), soft: t.1[1].id(), veil: t.2 })
}
fn small(i: &egui::ColorImage, n: usize) -> egui::ColorImage {
    let [w, h] = i.size;
    let rgb = image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = i.pixels[y as usize * w + x as usize]; image::Rgb([c.r(), c.g(), c.b()]) });
    egui::ColorImage::from_rgb([n, n], &image::imageops::thumbnail(&rgb, n as u32, n as u32))
}
/// The dark of the song card and the softer of its two inks.
pub const NIGHT: u32 = 0x0E1019;
pub const SOFT: u32 = 0xD5D6E2;
fn veil(lightest: Color32) -> f32 {
    (40..=90).map(|i| i as f32 / 100.0).find(|t| theme::contrast(mix(lightest, theme::hex(NIGHT), *t), theme::hex(SOFT)) >= 4.6).unwrap_or(0.9)
}

/// Where the signs of the shelf and the microphone are on the screen, for the tests.
pub static SIGNS: Mutex<[p::Rect; 2]> = Mutex::new([p::Rect { l: 0, t: 0, r: 0, b: 0 }; 2]);
/// The painter for what comes in: only inside `r`, and so strong.
fn faded_in(pa: &Painter, r: Rect, a: f32) -> Painter {
    let mut p = pa.with_clip_rect(r);
    p.set_opacity(a);
    p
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
    /// size of the bar, in hundreds of points
    w: Spring,
    h: Spring,
    /// the message that is shown or fading, and how far it has come in
    msg: Option<Hud>,
    hud: Spring,
    /// how far the bar has become the shelf
    rack: Spring,
    racked: bool,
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
        Hud::Sign(_, t, _) => vec2((wide(pa, t, &semi(12.0)) + 76.0).clamp(150.0, W), H + 4.0),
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
        Hud::Sign(g, t, red) => {
            let at = pos2(r.left() + 25.0, y);
            let tint = if *red { theme::RED } else { c.accent };
            pa.circle_filled(at, 11.0, alpha(tint, 0.2));
            theme::icon(pa, at, g, 12.0, if *red { theme::RED } else { c.text });
            theme::text(pa, pos2(r.left() + 46.0, y), Align2::LEFT_CENTER, t, semi(12.0), c.text, r.width() - 60.0);
        }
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
        Hud::Note(n) if n.chat().is_some() => {
            let tint = n.chat().unwrap_or(c.fill);
            avatar(ctx, pa, pos2(r.left() + 36.0, y), 18.0, n, tint, c.shell);
            let x = r.left() + 68.0;
            let mut end = r.right() - 20.0;
            if n.many > 1 {
                let g = pa.layout_no_wrap(n.many.min(99).to_string(), semi(11.0), Color32::WHITE);
                let q = Rect::from_center_size(pos2(r.right() - 32.0, y), vec2((g.size().x + 14.0).max(22.0), 22.0));
                pa.rect_filled(q, 10.0, tint);
                pa.galley(q.center() - g.size() / 2.0, g, Color32::WHITE);
                end = q.left() - 12.0;
            }
            let w = theme::text(pa, pos2(x, y - 9.0), Align2::LEFT_CENTER, &n.title, semi(12.0), c.text, end - x - 70.0);
            theme::text(pa, pos2(x + w + 8.0, y - 9.0), Align2::LEFT_CENTER, &n.app, reg(10.0), c.sub, end - x - w - 8.0);
            theme::text(pa, pos2(x, y + 10.0), Align2::LEFT_CENTER, &n.body, reg(11.0), c.sub, end - x);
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
    let (cfg, st, media, hud, since, show, hover, panel, desk, bt, low, rack, timer, unseen, mic, focus, call) = {
        let s = shared::get();
        if !demo {
            crate::hotkeys::watch_panel(s.panel || s.rack.is_some()); // a button in the panel may have closed it
        }
        (s.cfg.clone(), s.stats.clone(), s.media.clone(), s.hud.clone().map(|h| h.0), s.hud.as_ref().map(|h| h.1), s.notch.show, s.notch.hover, s.panel, s.desktops, s.radios.bluetooth == Some(true), s.low_battery(), s.rack, s.clock(), s.unseen && s.focus.is_none(), s.mic, s.focus.as_ref().map(|f| f.rest.is_some()), s.call.as_ref().map(|c| c.since))
    };
    let cover = cover(ctx, media.as_ref());
    let art = cover.map(|c| c.sharp);
    let mut g = AN.lock().unwrap();
    let an = g.get_or_insert_with(Anim::default);
    let now = ctx.input(|i| i.time);
    let dt = motion::step(&mut an.last, now);
    let goals = [show, panel].map(|b| b as u8 as f32);
    // the first step of the spring is already a good part of the way
    let shut = an.open.x < 0.05;
    for (s, g) in [&mut an.shown, &mut an.open].into_iter().zip(goals) {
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
    let facts = Facts { st: &st, media: media.as_ref(), art, clock: &clock(&cfg), bt, focus, call: call.map(|t| { let m = t.elapsed().as_secs() / 60; if m < 60 { format!("{m} {}", tr("mnt", "min")) } else { format!("{}:{:02}", m / 60, m % 60) } }), mute: mic.filter(|m| m.0).map(|m| m.1), shelf: if cfg.rack { crate::rack::count() } else { 0 }, timer: timer.map(|t| (control::left(t), t.0.saturating_duration_since(std::time::Instant::now()).as_secs_f32() / t.1.max(1) as f32)), time: (hover && song).then_some(now) };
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
    let racked = rack.is_some() && !panel;
    let carry = racked && !demo && crate::rack::coming() || demo && std::env::var("LANEKIT_VIEW").is_ok_and(|v| v == "shelfdrop");
    // it keeps its place for what is held over it while it closes
    let size = crate::rack::room(carry);
    if racked && !std::mem::replace(&mut an.racked, racked) && !demo {
        crate::rack::look_again();
    }
    an.racked = racked;
    let talk = hud.is_some() && !panel && !racked;
    let want = if racked { size } else { match (&an.msg, talk) { (Some(m), true) => size_of(&pa0, m), _ => plain } };
    let lift = hover && !panel && !talk && !racked;
    let (dot, vol) = match &an.msg { Some(Hud::Desktop(i, _)) => (*i as f32, an.vol.x), Some(Hud::Volume(v, m)) => (an.dot.x, if *m { 0.0 } else { *v as f32 / 100.0 }), _ => (desk.0 as f32, an.vol.x) };
    let quiet = an.w.x == 0.0 || demo;
    let mut moving = false;
    for (s, goal, feel) in [
        (&mut an.w, (want.x + lift as u8 as f32 * 10.0) / 100.0, Feel::Normal),
        (&mut an.h, (want.y + lift as u8 as f32 * 2.0) / 100.0, Feel::Normal),
        (&mut an.hud, talk as u8 as f32, Feel::Normal),
        (&mut an.rack, racked as u8 as f32, Feel::Normal),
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
                Hud::Sign(..) => (0.1, 4.0),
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
    let main = Rect::from_min_size(pos2(spread(bw), top - up), vec2(bw, bh));
    let (body, k) = place(scr, main.center().x, main.top() + bh.min(plain.y));
    // it comes out from behind the bar
    let r = Rect::from_min_max(main.min + (body.min - main.min) * o, main.max + (body.max - main.max) * o);
    // asked for only when it is seen
    let picture = (o > 0.0 || cfg.notch_pic.bar && !full).then(|| crate::pic::get(ctx, &cfg.notch_pic).ok().flatten()).flatten();
    let skin = crate::glass::skin(&cfg);
    let off = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
    let px = |r: Rect| { let (r, k) = (r.translate(off), ctx.pixels_per_point()); p::Rect { l: (r.left() * k) as i32, t: (r.top() * k) as i32, r: (r.right() * k) as i32, b: (r.bottom() * k) as i32 } };
    if was[0] != panel && !demo {
        if panel {
            // one that is still closing keeps the glass it has, or it would photograph itself
            if shut { crate::glass::shoot(ctx, px(body)) }
            crate::meter::watch();
        } else {
            std::thread::spawn(crate::pulse::give_keys);
        }
    }
    if !panel && o == 0.0 && !demo {
        crate::glass::forget();
    }
    if !racked && an.rack.x == 0.0 && !demo {
        crate::rack::forget();
    }
    let mut hot = main.union(rest);
    let round = match cfg.corner_style.as_str() { "pill" => 16.0, "square" => 4.0, _ => 13.0 };
    let radius = (round + 3.0 * an.hud.x * (bh > 40.0) as u8 as f32).min(bh / 2.0).max((round + 9.0 * an.rack.x).min(bh / 2.0));
    // the bar turns into the glass of the panel below it
    let shell = if full { mix(c.shell, skin.base, o) } else { alpha(mix(c.shell, skin.base, an.rack.x.clamp(0.0, 1.0)), 1.0 - o) };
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
                pa.rect_filled(r, corners, {
                    // a shelf is read, a bar is only glanced at
                    let a = if cfg.notch_backdrop == "frosted" { 0.62 } else { 0.42 };
                    alpha(shell, a + (0.9 - a) * an.rack.x.clamp(0.0, 1.0))
                });
                pa.rect_stroke(r, corners, Stroke::new(1.0_f32, alpha(c.text, 0.10)), egui::StrokeKind::Inside);
            } else {
                let plain = |pa: &Painter| if island { pa.rect_filled(r, corners, shell); } else { capsule(pa, r, radius, shell) };
                if lit && waves && r.width() > 4.0 * radius {
                    // the corners stay, the part between them follows the string
                    for (a, b) in [(scr.left(), r.left() + radius + 1.0), (r.right() - radius - 1.0, scr.right())] {
                        plain(&pa.with_clip_rect(Rect::from_x_y_ranges(a..=b, scr.y_range())));
                    }
                    crate::glow::body(&pa, r, radius, shell, &an.cord, now);
                } else {
                    plain(&pa);
                }
            }
        };
        let mut glass = None;
        if o > 0.0 {
            let there = (o * 8.0).min(1.0);
            let round = CornerRadius::same(18);
            let g = crate::glass::Glass::now(ctx, &cfg, &skin, off, body, picture.as_ref().filter(|_| cfg.notch_pic.layout == "full"));
            theme::shadow(&pa, r, 18, (if c.dark { 130.0 } else { 70.0 } * there * o) as u8);
            g.fill(&pa, r, round, there);
            // it takes clicks from its first picture on, and none on its way out
            ui.add_enabled_ui(panel || demo, |ui| {
                // while it grows, its edge cuts through controls: they must not stick out of the round corners
                let cut = 5.0 * ((1.0 - o) * 8.0).min(1.0);
                let clip = pa.with_clip_rect(r.shrink(cut));
                ui.set_clip_rect(scr);
                let on = Panel { ctx, a: lerp(coming(o)..=going(o), away), o, fresh: o < 0.15, cfg: &cfg, st: &st, skin: &skin, live: panel || demo, at: body.min, k, off };
                on.paint(ui, &clip, media.as_ref(), cover, picture.as_ref(), &mut acts);
            });
            pa.rect_stroke(r, round, Stroke::new(1.0 / ctx.pixels_per_point(), alpha(skin.edge, there)), egui::StrokeKind::Inside);
            g.neck(&pa, main.center().x, main.bottom(), r.top() + 1.0, 11.0, skin.edge);
            glass = Some(g);
            if panel {
                hot = hot.union(body);
                // beside the bar there is nothing of ours
                let beside = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.latest_pos()).flatten()).is_some_and(|q| q.y < body.top() && !main.expand(4.0).contains(q) && (q.x - main.center().x).abs() > 60.0);
                if beside && !demo && !full {
                    shared::get().panel = false;
                }
            }
        }
        if full {
            pa.rect_filled(Rect::from_min_size(pos2(scr.left(), scr.top() - up), vec2(scr.width(), H)), 0.0, shell);
        }
        if an.rack.x > 0.0 {
            theme::shadow(&pa, main, radius as u8, (if c.dark { 120.0 } else { 60.0 } * an.rack.x.min(1.0)) as u8);
        }
        if !full || an.hud.x > 0.0 || an.rack.x > 0.0 {
            backdrop(main);
        }
        if let Some(g) = glass.filter(|_| !full) {
            g.bar(&pa, main, corners, o);
        }
        if let (Some(s), true) = (&picture, cfg.notch_pic.bar && !full) {
            // the closed bar looks at the picture through a small hole
            let strip = Rect::from_min_size(pos2(spread(W), main.top()), vec2(W, 485.0));
            crate::pic::notch(&pa, s, &cfg.notch_pic, main, strip, 152.0, corners, 0.0, s.there(ctx), 1.0);
        }
        let line = if full { Rect::from_min_size(pos2(scr.left() + 6.0, scr.top() - up), vec2(scr.width() - 12.0, H)) } else { main };
        // the bar's own content makes way for a message
        let faded = |a: f32| { let mut p = pa.with_clip_rect(if full { scr } else { main }); p.set_opacity(a.clamp(0.0, 1.0)); p };
        // a message pushes the content down and out: their middles stay this far apart, so
        // both can be seen half way without lying on each other
        let sign;
        let push = match &an.msg { Some(m) if an.hud.x > 0.0 => (size_of(&pa, m).y - 4.0) / 2.0, _ => 0.0 };
        {
            let line = if full { line } else { line.translate(vec2(0.0, an.hud.x * push)) };
            // laid out at the width it is made for, so nothing slides about while the bar grows
            // the shelf grows out of the bar: what the bar holds stays at the top
            let line = if an.rack.x > 0.0 && !full { Rect::from_min_size(line.min, vec2(line.width(), plain.y)) } else { line };
            let sit = if full { line } else { Rect::from_center_size(line.center(), vec2(plain.x.min(line.width().max(plain.x * 0.94)), line.height())) };
            let y = sit.center().y - 0.5;
            let mut items: Vec<(&str, Rect)> = lay(&pa, sit, 1.0, &cfg, &facts).0.into_iter().map(|(i, x, w)| (i, Rect::from_min_size(pos2(x, y - 6.0), vec2(w, 12.0)))).collect();
            if cfg.notifications && unseen {
                items.push(("unseen", Rect::from_center_size(pos2(line.left() + 6.5, line.center().y), Vec2::splat(5.2))));
            }
            let w = 14.0;
            if cfg.show_badge && !full && desk.1 > 1 {
                let x0 = line.center().x - desk.1 as f32 * w / 2.0;
                items.push(("desktops", Rect::from_min_size(pos2(x0, line.bottom() - 4.0), vec2(desk.1 as f32 * w, 1.6))));
            }
            sign = ["shelf", "mic"].map(|n| items.iter().find(|i| i.0 == n).map(|i| i.1.expand2(vec2(5.5, 10.0))));
            for (id, q) in items {
                let p = faded(under(an.hud.x.max(an.rack.x)));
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
        let said = over(an.hud.x);
        if let (Some(m), true) = (&an.msg, said > 0.0) {
            let size = size_of(&pa, m);
            let q = Rect::from_center_size(pos2(main.center().x, main.top() + bh / 2.0), size);
            message(ctx, &faded(said), q.translate(vec2(0.0, (an.hud.x - 1.0) * push)), m, an.dot.x, an.vol.x, &st, media.as_ref(), art, lit);
        }
        let seen = ((an.rack.x - 0.15) / 0.6).clamp(0.0, 1.0);
        if seen > 0.0 {
            let r = Rect::from_min_size(pos2(main.center().x - size.x / 2.0, main.top()), size);
            crate::rack::View { ctx, pa: faded_in(&pa, main, seen), skin: &skin, r, live: racked && !demo, carry, px: &px }.paint(ui);
        }
        if racked && !demo && rack.is_some_and(|o| o.keys) {
            crate::rack::escape(ctx);
        }
        if lit {
            let q = if full && an.hud.x < 0.5 && an.rack.x < 0.5 { line.expand2(vec2(6.0, 0.0)) } else { main };
            let mut lie = crate::glow::Lie::of(crate::day::rim());
            // a level is shown by the same light: the sun goes to it and back
            let level = match &an.msg { Some(Hud::Volume(..)) => Some((an.vol.x, None)), Some(Hud::Charge(v, on)) => Some((*v as f32 / 100.0, Some(if *on { theme::GREEN } else { theme::ORANGE }))), _ => None };
            if let Some((v, tint)) = level.filter(|_| an.hud.x > 0.0) {
                lie.at += (v.clamp(0.03, 0.97) - lie.at) * an.hud.x;
                lie.level = an.hud.x;
                if let Some(t) = tint { lie.rim.c = mix(lie.rim.c, t, an.hud.x) }
            }
            if low {
                (lie.rim.c, lie.rim.a) = (theme::RED, 1.0);
            }
            if full { lie.a = 0.8 }
            lie.a *= 1.0 - o; // the panel hangs where the string is
            // only the solid surface moves with the string
            let still = Default::default();
            crate::glow::below(&pa, q, if full && an.hud.x < 0.5 && an.rack.x < 0.5 { 0.0 } else { radius }, lie, if cfg.notch_backdrop == "solid" { &an.cord } else { &still }, now);
        }
        if low && o < 0.05 && !lit {
            pa.rect_filled(Rect::from_min_size(line.left_bottom() + vec2(12.0, -2.0), vec2(line.width() - 24.0, 2.0)), 1.0, theme::RED);
        }
        if !demo && an.shown.x > 0.5 && !racked {
            let res = ui.touch(line.union(if an.hud.x > 0.5 { main } else { line }), Id::new("notch"), Sense::click());
            if res.clicked() {
                match an.msg.clone().filter(|_| talk) {
                    Some(Hud::Note(n)) if !n.target.is_empty() => control::open_note(n.id, n.target, &mut acts),
                    _ => acts.push(Box::new(|| crate::pulse::open_panel())),
                }
            }
            for (i, q) in sign.into_iter().enumerate().filter_map(|(i, q)| Some((i, q.filter(|_| !talk)?))) {
                SIGNS.lock().unwrap()[i] = px(q);
                if ui.touch(q, Id::new(("notch-sign", i)), Sense::click()).clicked() {
                    if i == 0 { crate::rack::toggle(false) } else { acts.push(Box::new(|| crate::sound::mute_mic(false))) }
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
    });
    for a in acts {
        std::thread::spawn(a);
    }
    if demo {
        return;
    }
    let hover = {
        let mut s = shared::get();
        s.notch.rest = px(rest);
        s.notch.live = px(hot);
        s.notch.hover
    };
    let pass = !hover || an.shown.x < 0.3;
    let hwnd = fx::NOTCH.load(Ordering::Relaxed);
    if hwnd != 0 && an.pass != Some(pass) {
        an.pass = Some(pass);
        p::click_through(hwnd, pass);
    }
    if hwnd != 0 && !pass && hover && ctx.input(|i| i.pointer.latest_pos()).is_none() && p::tell_pointer(hwnd) {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    if !an.shown.still(goals[0]) || !an.open.still(goals[1]) || panel && !demo && !an.away.still(0.0) || moving || lit && waves || sings {
        ctx.request_repaint();
    } else if !show {
    } else if song && (panel || hover) || matches!(hud, Some(Hud::Song)) {
        ctx.request_repaint_after(Duration::from_millis(33)); // the bars of the song
    } else if timer.is_some() && focus != Some(true) {
        // just after the second that is shown is over
        let ms = timer.map_or(0, |t| t.0.saturating_duration_since(std::time::Instant::now()).subsec_millis());
        ctx.request_repaint_after(Duration::from_millis(ms as u64 + 20));
    } else if panel {
        ctx.request_repaint_after(Duration::from_millis(1000));
    } else if let Some(t) = call {
        ctx.request_repaint_after(Duration::from_millis(60_050 - t.elapsed().as_millis() as u64 % 60_000));
    }
    drop(g);
    if fx::NOTCH.load(Ordering::Relaxed) == 0 {
        crate::adopt("LaneKit Notch", &fx::NOTCH, true, &cfg);
        crate::ole::open_door(fx::NOTCH.load(Ordering::Relaxed));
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
    fn a_message_and_the_bar_take_turns() {
        assert_eq!((under(0.0), under(1.0), over(0.0), over(1.0)), (1.0, 0.0, 0.0, 1.0));
        assert_eq!((coming(0.0), coming(1.0), going(0.0), going(1.0)), (0.0, 1.0, 0.0, 1.0));
        for h in (0..=200).map(|i| i as f32 / 200.0) {
            assert!(under(h).max(over(h)) >= 0.6, "nothing to read at {h}");
        }
    }

    #[test]
    fn letters_can_be_read_on_every_cover() {
        for c in [Color32::WHITE, Color32::BLACK, Color32::YELLOW, Color32::from_rgb(255, 120, 90)] {
            assert!(theme::contrast(mix(c, theme::hex(NIGHT), veil(c)), theme::hex(SOFT)) >= 4.6, "{c:?}");
        }
        assert_eq!(veil(Color32::BLACK), 0.4, "a dark cover keeps its colours");
    }

    /// Whole on every screen, below the bar, in the same proportions.
    #[test]
    fn the_panel_fits_on_every_screen() {
        for (w, h) in [(1536.0, 864.0), (1920.0, 1080.0), (1280.0, 720.0), (1093.0, 614.0), (853.0, 480.0)] {
            let scr = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            for x in [100.0, w / 2.0, w - 100.0] {
                let (r, k) = place(scr, x, H);
                assert!(scr.contains_rect(r.expand(7.9)) && r.top() == H + NECK, "{w}: {r:?}");
                assert!((r.width() / r.height() - SIZE.x / SIZE.y).abs() < 1e-3 && (k == 1.0) == (w > 1200.0 && h > 700.0), "{w}: {k}");
                assert!(r.left() + 60.0 < x && x < r.right() - 60.0, "the neck needs a place to land");
            }
        }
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
