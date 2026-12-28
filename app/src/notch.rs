//! The Notch: a status capsule at the top edge. It is as wide as what it holds,
//! turns into whatever has just happened, and grows into the Control Center.

use crate::config::Config;
use crate::control::{self, Acts, Panel, MUSIC, SIDE, W};
use crate::motion::{self, Feel, Spring};
use crate::shared::{self, Hud, Stats};
use crate::sys::{self, Media};
use crate::theme::{self, alpha, ic, mix, pal, reg, semi, tr};
use crate::wm::{self, Action};
use crate::{fx, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Painter, Pos2, Rect, Sense, Stroke, Vec2};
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

fn wide(pa: &Painter, s: &str, f: &egui::FontId) -> f32 {
    pa.layout_no_wrap(s.into(), f.clone(), Color32::WHITE).size().x
}
/// One item with its left end at `x`; returns its width. Without `draw` it is only measured.
fn item(pa: &Painter, id: &str, x: f32, y: f32, k: f32, cfg: &Config, a: &Facts, fg: Color32, draw: bool) -> f32 {
    let f = semi(11.5 * k);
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
                pa.rect_stroke(b, 3.0 * k, Stroke::new(1.0 * k, alpha(fg, 0.55)), egui::StrokeKind::Inside);
                pa.rect_filled(Rect::from_min_size(b.min + vec2(2.0, 2.0) * k, vec2(16.0 * v as f32 / 100.0, 6.0) * k), 1.5 * k, c);
                pa.rect_filled(Rect::from_min_size(b.right_center() + vec2(0.6, -1.8) * k, vec2(1.6, 3.6) * k), 0.8 * k, alpha(fg, 0.55));
                if plugged {
                    theme::icon(pa, b.center(), ic::BOLT, 8.0 * k, fg);
                }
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

/// Draw the status line inside `r` (also used by the previews in Settings), or
/// only measure it. Returns the width it wants, with its ends.
pub fn status(pa: &Painter, r: Rect, k: f32, cfg: &Config, a: &Facts, fg: Color32, draw: bool) -> f32 {
    let y = r.center().y - 0.5 * k;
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
    let put = |l: &[&str], from: f32, draw: bool| -> f32 {
        let mut x = from;
        for i in l {
            let w = item(pa, i, x, y, k, cfg, a, fg, draw);
            x += if w > 0.0 { w + gap } else { 0.0 };
        }
        (x - from - gap).max(0.0)
    };
    let (l, q) = (put(&left, 0.0, false), put(&right, 0.0, false));
    if draw {
        put(&left, r.left() + 14.0 * k, true);
        put(&right, r.right() - 14.0 * k - q, true);
    }
    l + q + 28.0 * k + if l > 0.0 && q > 0.0 { 26.0 * k } else { 0.0 }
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

/// Draw a message inside `r`.
#[allow(clippy::too_many_arguments)]
fn message(ctx: &egui::Context, pa: &Painter, r: Rect, h: &Hud, dot: f32, vol: f32, st: &Stats, media: Option<&Media>, art: Option<egui::TextureId>) {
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
    let (cfg, st, media, hud, show, hover, panel, desk, bt, low, shelf, side, timer, unseen) = {
        let s = shared::get();
        if !demo {
            crate::hotkeys::watch_panel(s.panel); // a button in the panel may have closed it
        }
        (s.cfg.clone(), s.stats.clone(), s.media.clone(), s.hud.clone().map(|h| h.0), s.notch.show, s.notch.hover, s.panel, s.desktops, s.radios.bluetooth == Some(true), s.low_battery(), s.shelf.clone(), s.notes_page && s.cfg.notifications, s.timer, s.unseen)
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
    let beside = SIDE * an.side.x.clamp(0.0, 1.0) * o;
    let flip = cfg.notch_position == "top_left" && !full;
    let mw = bw + (W - bw) * o;
    let main = Rect::from_min_size(pos2(spread(mw), top - up), vec2(mw, bh + (tall - bh) * o));
    let r = if flip { Rect::from_min_max(main.min, main.max + vec2(beside, 0.0)) } else { Rect::from_min_max(main.min - vec2(beside, 0.0), main.max) };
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
            } else if island {
                pa.rect_filled(r, corners, c.shell);
            } else {
                capsule(&pa, r, radius, c.shell);
            }
        };
        if full && o < 0.999 {
            pa.rect_filled(Rect::from_min_size(pos2(scr.left(), scr.top() - up), vec2(scr.width(), H)), 0.0, c.shell);
        }
        if !full || o > 0.0 || an.hud.x > 0.0 {
            backdrop(r);
        }
        let line = if full { Rect::from_min_size(pos2(scr.left() + 6.0, scr.top() - up), vec2(scr.width() - 12.0, H)) } else { Rect::from_min_size(main.min, vec2(main.width(), bh)) };
        // the bar's own content makes way for a message, and both for the panel
        let gone = 1.0 - (o / 0.3).min(1.0);
        let faded = |a: f32| { let mut p = pa.with_clip_rect(if full { scr } else { r }); p.set_opacity(a.clamp(0.0, 1.0)); p };
        let base = if full { 1.0 } else { gone * (1.0 - an.hud.x * 2.4).clamp(0.0, 1.0) };
        if base > 0.0 {
            // laid out at the width it is made for, so nothing slides about while the bar grows
            let sit = if full { line } else { Rect::from_center_size(line.center(), vec2(plain.x.min(line.width().max(plain.x * 0.94)), line.height())) };
            let p = faded(base);
            status(&p, sit, 1.0, &cfg, &facts, fg, true);
            if cfg.notifications && unseen {
                p.circle_filled(pos2(line.left() + 6.5, line.center().y), 2.6, theme::RED);
            }
            if cfg.show_badge && !full && desk.1 > 1 {
                let w = 14.0;
                let x0 = line.center().x - desk.1 as f32 * w / 2.0;
                for k in 0..desk.1 {
                    let near = 1.0 - (an.dot.x - k as f32).abs().min(1.0);
                    let q = Rect::from_min_size(pos2(x0 + k as f32 * w + 2.0, line.bottom() - 4.0), vec2(w - 4.0, 1.6));
                    p.rect_filled(q, 0.8, mix(alpha(fg, 0.16), c.accent.lerp_to_gamma(fg, 0.2), near));
                }
            }
        }
        if let (Some(m), true) = (&an.msg, an.hud.x > 0.02 && gone > 0.0) {
            let size = size_of(&pa, m);
            let q = Rect::from_center_size(pos2(main.center().x, main.top() + bh / 2.0), size);
            message(ctx, &faded((an.hud.x - 0.3) / 0.7 * gone), q.translate(vec2(0.0, (1.0 - an.hud.x) * -6.0)), m, an.dot.x, an.vol.x, &st, media.as_ref(), art);
        }
        if low && o < 0.05 {
            pa.rect_filled(Rect::from_min_size(line.left_bottom() + vec2(12.0, -2.0), vec2(line.width() - 24.0, 2.0)), 1.0, theme::RED);
        }
        if o > 0.0 {
            // it takes clicks from its first picture on, and none on its way out
            ui.add_enabled_ui(panel || demo, |ui| {
            let f = ((o - 0.12) / 0.88).clamp(0.0, 1.0);
            let clip = pa.with_clip_rect(r);
            ui.set_clip_rect(scr);
            let body = Rect::from_min_size(pos2(spread(W), main.top()), vec2(W, tall));
            if panel {
                hot = hot.union(body);
            }
            let on = Panel { ctx, a: f, cfg: &cfg, shelf: &shelf, st: &st, live: panel || demo, off: ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default() };
            on.control(ui, &clip, body, side, &mut acts);
            if an.side.x > 0.6 && side {
                let x = if flip { body.right() } else { body.left() - SIDE };
                on.notes(ui, &clip, Rect::from_min_size(pos2(x, body.top()), vec2(SIDE, tall)), &mut acts);
                clip.vline(if flip { body.right() } else { body.left() }, (body.top() + 15.0)..=(body.bottom() - 14.0), Stroke::new(1.0_f32, alpha(c.border, f)));
            }
            // cards under the panel: the song, and files waiting on the shelf
            let shell = alpha(c.shell, (f * 3.0).min(1.0));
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
    if hwnd != 0 && !pass && hover && ctx.input(|i| i.pointer.latest_pos()).is_none() {
        p::tell_pointer(hwnd);
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    if !an.shown.still(goals[0]) || !an.open.still(goals[1]) || !an.side.still(goals[2]) || moving {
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
