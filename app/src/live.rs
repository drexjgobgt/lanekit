//! Living wallpapers: a video of your own, and weather over any wallpaper. A small process of its
//! own paints them behind the icons (living.rs); without them nothing of it is in memory.
//! Here is what falls, floats and shines, and what that process is told.

use crate::config::Config;
use crate::theme::hex;
use egui::{vec2, Color32, ColorImage, Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// key, name, English name
pub const EFFECTS: [(&str, &str, &str); 7] = [
    ("none", "Tanpa", "None"),
    ("rain", "Hujan", "Rain"),
    ("snow", "Salju", "Snow"),
    ("petals", "Sakura", "Petals"),
    ("leaves", "Daun", "Leaves"),
    ("fireflies", "Kunang-kunang", "Fireflies"),
    ("stars", "Bintang", "Stars"),
];

/// What the process shows. It reads this file when it is told to.
#[derive(Clone, PartialEq, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Order {
    pub picture: String,
    pub video: String,
    pub effect: String,
    pub amount: u32,
    pub speed: u32,
    /// percent, below 0 to the left
    pub wind: i32,
    pub dim: u32,
    pub fps: u32,
    pub rate: u32,
    pub volume: u32,
    /// stand still while the PC runs on its battery
    pub battery: bool,
}
impl Order {
    pub fn of(c: &Config, picture: String) -> Self {
        let wind = c.live_wind.min(100) as i32;
        Order { picture, video: c.live_video.clone(), effect: c.live_effect.clone(), amount: c.live_amount.min(100), speed: c.live_speed.clamp(20, 200), wind: if c.live_left { -wind } else { wind }, dim: c.live_dim.min(80), fps: if c.live_fps >= 60 { 60 } else { 30 }, rate: c.live_rate.clamp(25, 200), volume: c.live_volume.min(100), battery: c.live_battery }
    }
    pub fn some(&self) -> bool {
        !self.video.is_empty() || self.moves()
    }
    pub fn moves(&self) -> bool {
        EFFECTS[1..].iter().any(|e| e.0 == self.effect) && self.amount > 0
    }
}
pub fn order_file() -> PathBuf {
    Config::dir().join("live.json")
}
pub const CLASS: &str = "LaneKitLive";

/// Start, tell or end the process, as the settings want it. Never on the thread that paints.
pub fn sync() {
    static LAST: Mutex<Option<Order>> = Mutex::new(None);
    if crate::shared::is_demo() || crate::pulse::leaving() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let cfg = crate::shared::get().cfg.clone();
    let mut o = Order::of(&cfg, crate::platform::desktop_wallpaper());
    if !cfg.wallpaper_enabled {
        (o.video, o.effect) = Default::default();
    }
    let there = crate::living::find();
    if last.as_ref() == Some(&o) && there != 0 || there == 0 && !o.some() {
        return;
    }
    let _ = std::fs::create_dir_all(Config::dir());
    // whole or not at all: the process may be reading it
    let tmp = Config::dir().join("live.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&o).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, order_file())).is_err() {
        return;
    }
    let some = o.some();
    *last = Some(o);
    if !some {
        // it still goes over into the picture that is left
        crate::living::say(there, crate::living::END);
    } else if there != 0 {
        crate::living::say(there, crate::living::AGAIN);
    } else {
        run(&["--live", &std::process::id().to_string()]);
    }
}
fn run(args: &[&str]) -> Option<std::process::Child> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(std::env::current_exe().ok()?).args(args).creation_flags(0x0800_0000).spawn().ok()
}

// ---------------------------------------------------------------- videos

pub fn is_video(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "mp4" | "m4v" | "mov" | "webm" | "wmv"))
}
/// A still of the video, 1920 wide. It is the wallpaper Windows itself knows of: it is there
/// before the video plays, and when LaneKit is not.
pub fn still(video: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let m = std::fs::metadata(video).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (video, m.len(), m.modified().ok()).hash(&mut h);
    let dir = Config::dir().join("live");
    let f = dir.join(format!("{:016x}.jpg", h.finish()));
    // two askers for one video wait for one still
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if !f.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        // the decoders stay out of LaneKit's own memory
        let mut c = run(&["--still", video.to_str()?, f.to_str()?])?;
        let t = std::time::Instant::now();
        while c.try_wait().ok()?.is_none() {
            if t.elapsed().as_secs() > 12 {
                let _ = c.kill();
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    f.exists().then_some(f)
}
pub fn is_still(p: &str) -> bool {
    Path::new(&p.to_lowercase()).starts_with(Config::dir().join("live").to_string_lossy().to_lowercase())
}

// ---------------------------------------------------------------- what falls and floats

/// One picture of the sheet, somewhere on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub at: Pos2,
    pub size: Vec2,
    pub turn: f32,
    pub a: f32,
    pub cell: usize,
}
/// Time as the air feels it. Kept as sums, so a new speed or wind bends the way and nothing jumps.
#[derive(Clone, Copy, Default, Debug)]
pub struct Clock {
    pub t: f32,
    pub fall: f32,
    pub drift: f32,
    pub wind: f32,
}
impl Clock {
    pub fn go(&mut self, dt: f32, speed: u32, wind: i32) {
        let v = dt * speed as f32 / 100.0;
        // wind comes and goes a little
        let gust = 1.0 + 0.25 * (self.t * 0.31).sin() + 0.12 * (self.t * 0.83).sin();
        self.wind += (wind as f32 / 100.0 * gust - self.wind) * (dt * 2.0).min(1.0);
        self.t += v;
        self.fall += v;
        self.drift += v * self.wind;
    }
    /// Somewhere in the middle, so it does not begin with an empty sky.
    pub fn new(wind: i32) -> Self {
        Clock { t: 40.0, fall: 40.0, drift: 0.0, wind: wind as f32 / 100.0 }
    }
}

/// A number from 0 to 1 that belongs to particle `i`.
fn own(i: usize, k: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    ((x ^ (x >> 15)) >> 8) as f32 / 16_777_216.0
}

/// Everything of one effect at one moment, on a screen of `size`.
/// `k` is how large it is: 1 on a screen 864 high.
pub fn sprites(effect: &str, amount: u32, c: &Clock, size: Vec2, k: f32, out: &mut Vec<Sprite>) {
    out.clear();
    let (w, h) = (size.x / k, size.y / k);
    let n = |most: f32| (most * w * h / (1536.0 * 864.0) * amount as f32 / 100.0).round() as usize;
    let mut put = |x: f32, y: f32, w: f32, h: f32, turn: f32, a: f32, cell: usize| out.push(Sprite { at: Pos2::new(x * k, y * k), size: vec2(w * k, h * k), turn, a, cell });
    // round the screen, with room for the whole thing outside of it
    // (`u` from 0 to 1 is where it set out)
    let round = |u: f32, v: f32, l: f32, m: f32| (u * (l + 2.0 * m) + v).rem_euclid(l + 2.0 * m) - m;
    use std::f32::consts::TAU;
    match effect {
        "rain" => for i in 0..n(620.0) {
            let d = own(i, 1).powf(1.6); // 0 far, 1 near
            let v = 900.0 + 900.0 * d;
            let side = 520.0 * (0.6 + 0.4 * d);
            let y = round(own(i, 2), c.fall * v, h, 90.0);
            // it leans with the wind of now, and moves with all the wind there was
            let x = round(own(i, 3), c.drift * side, w, 90.0);
            let long = 34.0 + 70.0 * d;
            put(x, y, 1.6 + 1.8 * d, long, -(c.wind * side).atan2(v), 0.16 + 0.36 * d, 0);
        },
        "snow" => for i in 0..n(420.0) {
            let d = own(i, 1).powf(2.2);
            let v = 26.0 + 74.0 * d;
            let p = own(i, 4) * TAU;
            let y = round(own(i, 2), c.fall * v, h, 60.0);
            let x = round(own(i, 3), c.drift * (60.0 + 150.0 * d) + (c.t * (0.4 + 0.5 * own(i, 5)) + p).sin() * (10.0 + 22.0 * d), w, 60.0);
            let s = 5.0 + 20.0 * d;
            let near = d > 0.82;
            put(x, y, if near { s * 1.7 } else { s }, if near { s * 1.7 } else { s }, 0.0, if near { 0.42 } else { 0.55 + 0.4 * own(i, 6) }, near as usize);
        },
        "petals" | "leaves" => {
            let leaf = effect == "leaves";
            for i in 0..n(if leaf { 70.0 } else { 120.0 }) {
                let d = own(i, 1).powf(1.7);
                let v = if leaf { 40.0 + 70.0 * d } else { 30.0 + 52.0 * d };
                let (p, f) = (own(i, 4) * TAU, 0.5 + 0.7 * own(i, 5));
                let sway = (c.t * f + p).sin();
                let y = round(own(i, 2), c.fall * v + (c.t * f * 2.0 + p).cos() * 7.0, h, 70.0);
                let x = round(own(i, 3), c.drift * (90.0 + 130.0 * d) + sway * (18.0 + 30.0 * d), w, 70.0);
                let s = if leaf { 17.0 + 27.0 * d } else { 14.0 + 23.0 * d };
                // it tumbles: seen from the side it is thin, never gone
                let flat = (c.t * (0.7 + 0.8 * own(i, 6)) + p * 3.0).cos();
                put(x, y, s, s * (0.28 + 0.72 * flat.abs()), p + c.t * (own(i, 7) - 0.5) * 1.5 + sway * 0.5, 0.62 + 0.36 * d, (own(i, 8) * 3.99) as usize);
            }
        }
        "fireflies" => for i in 0..n(70.0) {
            let (p, q, f) = (own(i, 1) * TAU, own(i, 2) * TAU, 0.10 + 0.16 * own(i, 3));
            let x = w * (0.02 + 0.96 * own(i, 4)) + (c.t * f + p).sin() * 90.0 + (c.t * f * 2.7 + q).sin() * 26.0 + c.drift * 8.0 * (own(i, 9) - 0.2);
            let y = h * (0.34 + 0.60 * own(i, 5)) + (c.t * f * 1.3 + q).cos() * 60.0 + (c.t * f * 3.1 + p).sin() * 18.0;
            // it lights up slowly, stays a moment, and rests
            let l = ((c.t * (0.5 + 0.7 * own(i, 6)) + p).sin() * 0.5 + 0.5).powf(2.4);
            let s = 26.0 + 40.0 * own(i, 7).powi(2);
            put(round(0.0, x + 60.0, w, 60.0), y, s, s, 0.0, 0.06 + 0.94 * l, 0);
        },
        "stars" => {
            for i in 0..n(230.0) {
                let y = h * 0.62 * own(i, 2).powf(1.5);
                let l = 0.35 + 0.65 * ((c.t * (0.5 + 1.8 * own(i, 3)) + own(i, 4) * TAU).sin() * 0.5 + 0.5);
                let big = own(i, 1).powi(7);
                let s = 3.0 + 4.0 * own(i, 6) + 19.0 * big;
                put(w * own(i, 5), y, s, s, 0.0, l * (0.5 + 0.5 * own(i, 7)) * (1.0 - y / h * 0.9), (big > 0.25) as usize);
            }
            // now and then one falls
            for lane in 0..2 {
                let every = 9.0 + 5.0 * lane as f32;
                let turn = (c.t / every).floor();
                let s = (c.t - turn * every) / 0.9;
                let i = turn as usize * 2 + lane;
                if s < 1.0 && own(i, 21) < 0.35 + amount as f32 / 160.0 {
                    let way = 0.38 + 0.3 * own(i, 22);
                    let dir = if own(i, 23) < 0.5 { -1.0 } else { 1.0 };
                    let go = 460.0 * s * (2.0 - s);
                    let (x, y) = (w * (0.2 + 0.6 * own(i, 24)) + dir * go * way.cos(), h * (0.06 + 0.22 * own(i, 25)) + go * way.sin());
                    put(x, y, 170.0, 5.0, if dir > 0.0 { way } else { std::f32::consts::PI - way }, (s * std::f32::consts::PI).sin(), 2);
                }
            }
        }
        _ => {}
    }
}

/// Side of one picture on the sheet; there are four in a row.
pub const CELL: usize = 64;
/// The four little pictures of an effect. Without solid parts they add light and take none away.
pub fn sheet(effect: &str) -> ColorImage {
    let mut img = ColorImage::new([CELL * 4, CELL], Color32::TRANSPARENT);
    let soft = |e: f32, w: f32| (0.5 - e / w).clamp(0.0, 1.0); // e: distance from the edge, outside above 0
    for cell in 0..4 {
        for py in 0..CELL {
            for px in 0..CELL {
                // four samples a pixel
                let mut sum = [0.0f32; 4];
                for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let (x, y) = ((px as f32 + sx) / CELL as f32 * 2.0 - 1.0, (py as f32 + sy) / CELL as f32 * 2.0 - 1.0);
                    let r = x.hypot(y);
                    // colour, how much it covers, how much light it adds
                    let (c, cover, glow) = match effect {
                        "rain" => { let a = (1.0 - x * x).max(0.0).powi(2) * (1.0 - y.abs().powi(3)).max(0.0) * (0.35 + 0.65 * (y + 1.0) / 2.0); (hex(0xDCEAF8), a * 0.55, a * 0.45) }
                        "snow" => { let a = if cell == 1 { (1.0 - r).clamp(0.0, 1.0).powf(1.3) } else { (1.0 - (r * 1.15).powi(3)).clamp(0.0, 1.0) }; (hex(0xF7FBFF), a, 0.0) }
                        "petals" => {
                            // narrow where it grew, wide at the other end, with the notch of a cherry
                            let u = (y + 0.90) / 1.80;
                            let half = if (0.0..=1.0).contains(&u) { 0.92 * u.powf(0.95) * (1.0 - u.powf(4.5)).max(0.0).powf(0.55) } else { -0.2 };
                            let notch = 0.19 - x.abs() * 1.25 - (0.90 - y);
                            let e = (x.abs() - half).max(notch);
                            let (a, b) = [(0xFFD9E6, 0xF59ABB), (0xFFE9F0, 0xF7B3CB), (0xFFC9DC, 0xEC82A9), (0xFFF3F6, 0xF9C6D7)][cell];
                            // veins spread from the narrow end
                            let fan = x / (u * 0.9 + 0.1);
                            let vein = [-0.42, 0.0, 0.42f32].iter().map(|v| (1.0 - ((fan - v) * 11.0).abs()).max(0.0)).fold(0.0, f32::max) * 0.30 * (1.0 - u * 0.6).max(0.0);
                            let light = (u.clamp(0.0, 1.0).powf(0.8) - 0.22 * (x + 0.3).max(0.0)).clamp(0.0, 1.0);
                            (crate::theme::mix(crate::theme::mix(hex(b), hex(a), light), hex(b), vein), soft(e, 0.05), 0.0)
                        }
                        "leaves" => {
                            let (bx, u) = (x - 0.10 * (y * 2.4).sin(), (y + 0.88) / 1.6);
                            let half = if (0.0..=1.0).contains(&u) { 0.50 * (u * std::f32::consts::PI).sin().max(0.0).powf(0.78) * (1.12 - 0.3 * u) } else { -0.2 };
                            let stem = if y > 0.62 { (bx.abs() - 0.028).max(y - 0.95) } else { 1.0 };
                            let e = (bx.abs() - half).min(stem);
                            let (a, b) = [(0xF0A23A, 0xC8571B), (0xE2622B, 0x9E2F18), (0xF3C64B, 0xCB8420), (0xB98A3A, 0x7A5220)][cell];
                            let rib = ((y * 7.0 + bx.abs() * 5.0).rem_euclid(1.0) - 0.5).abs();
                            let vein = (1.0 - (bx * 26.0).abs()).max(0.0).max((1.0 - rib * 14.0).max(0.0) * 0.55);
                            (crate::theme::mix(crate::theme::mix(hex(a), hex(b), (bx.abs() * 1.4 + (1.0 - u) * 0.35).clamp(0.0, 1.0)), hex(b), vein * 0.6), soft(e, 0.04), 0.0)
                        }
                        "fireflies" => { let (halo, core) = ((1.0 - r).max(0.0).powf(2.6), (1.0 - r * 5.0).clamp(0.0, 1.0)); (crate::theme::mix(hex(0xD8F06A), hex(0xFFFFE2), core), core * 0.8, halo * 0.62) }
                        _ => match cell {
                            1 => { let ray = |a: f32, b: f32| (1.0 - a.abs()).max(0.0).powi(3) * (1.0 - (b * 16.0).abs()).max(0.0); let a = (ray(x, y) + ray(y, x) + (1.0 - r * 3.2).max(0.0).powi(2) * 1.6).min(1.0); (hex(0xF2F6FF), a * 0.3, a * 0.7) }
                            2 => { let a = ((x + 1.0) / 2.0).powi(3) * (1.0 - y * y).max(0.0).powi(2) * (1.0 - x.max(0.0).powi(12)); (hex(0xF4F8FF), a * 0.25, a * 0.75) }
                            _ => { let a = (1.0 - r).max(0.0).powf(1.6); (hex(0xEEF3FF), a * 0.4, a * 0.6) }
                        },
                    };
                    let all = (cover + glow).min(1.0) / 4.0;
                    for (s, v) in sum.iter_mut().zip([c.r(), c.g(), c.b()]) {
                        *s += v as f32 * all;
                    }
                    sum[3] += cover * 255.0 / 4.0;
                }
                let [r, g, b, a] = sum.map(|v| v.round().clamp(0.0, 255.0) as u8);
                img.pixels[py * CELL * 4 + cell * CELL + px] = Color32::from_rgba_premultiplied(r, g, b, a);
            }
        }
    }
    img
}

type Sheets = std::collections::HashMap<String, egui::TextureHandle>;
/// The same in one of LaneKit's own windows: `at` is a little screen of its own, `k` how large
/// things are in it, and `runs` whether it moves.
pub fn preview(ctx: &egui::Context, pa: &egui::Painter, at: Rect, o: &Order, k: f32, runs: bool) {
    if !o.moves() {
        return;
    }
    let all = egui::Id::new("live-sheets");
    let mut sheets: Sheets = ctx.data_mut(|d| d.remove_temp(all)).unwrap_or_default();
    let tex = sheets.entry(o.effect.clone()).or_insert_with(|| ctx.load_texture("live-sheet", sheet(&o.effect), egui::TextureOptions::LINEAR)).id();
    ctx.data_mut(|d| d.insert_temp(all, sheets));
    let id = all.with((&o.effect, at.width() as i32));
    let now = ctx.input(|i| i.time);
    let (mut c, last): (Clock, f64) = ctx.data(|d| d.get_temp(id)).unwrap_or((Clock::new(o.wind), now));
    if runs {
        c.go((now - last).clamp(0.0, 0.1) as f32, o.speed, o.wind);
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (c, now)));
    let mut l = Vec::new();
    sprites(&o.effect, o.amount, &c, at.size(), k, &mut l);
    let mut m = egui::Mesh::with_texture(tex);
    for s in &l {
        let i = m.vertices.len() as u32;
        let (sin, cos) = s.turn.sin_cos();
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let (px, py) = (x * s.size.x, y * s.size.y);
            m.vertices.push(egui::epaint::Vertex { pos: at.min + s.at.to_vec2() + vec2(px * cos - py * sin, px * sin + py * cos), uv: Pos2::new((s.cell as f32 + x + 0.5) / 4.0, y + 0.5), color: Color32::WHITE.gamma_multiply(s.a) });
        }
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }
    pa.with_clip_rect(at.intersect(pa.clip_rect())).add(m);
}
/// Nobody looks at the settings any more.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<Sheets>(egui::Id::new("live-sheets")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_jumps_and_all_of_it_is_a_number() {
        let size = vec2(1920.0, 1080.0);
        for e in &EFFECTS[1..] {
            let mut c = Clock::new(40);
            // no part of the sky stays empty
            let mut l = vec![];
            for t in 0..12 {
                sprites(e.0, 100, &Clock { t: t as f32 * 3.0, fall: t as f32 * 3.0, ..c }, size, 1.25, &mut l);
                let rows = if matches!(e.0, "stars" | "fireflies") { 0..0 } else { 0..6 };
                for r in rows {
                    assert!(l.iter().any(|s| (s.at.y / 180.0).floor() as i32 == r && s.at.x > 0.0 && s.at.x < size.x), "{} {t} {r}", e.0);
                }
            }
            let (mut a, mut b) = (vec![], vec![]);
            sprites(e.0, 100, &c, size, 1.25, &mut a);
            assert!(a.len() > 40, "{} {}", e.0, a.len());
            for step in 0..240 {
                // in the middle somebody turns the speed and the wind
                let (speed, wind) = if step < 120 { (100, 40) } else { (200, -100) };
                c.go(1.0 / 60.0, speed, wind);
                sprites(e.0, 100, &c, size, 1.25, &mut b);
                let most = if e.0 == "rain" { 110.0 } else { 40.0 };
                let still = a.len().min(b.len()).min(if e.0 == "stars" { 200 } else { 9999 });
                for (p, q) in a[..still].iter().zip(&b[..still]) {
                    assert!(q.at.x.is_finite() && q.at.y.is_finite() && (0.0..=1.0).contains(&q.a) && q.cell < 4, "{} {q:?}", e.0);
                    // one that leaves at an end comes back at the other, out of sight or on its way in
                    let out = |s: &Sprite| { let r = s.size.x.max(s.size.y) / 2.0 - most; s.at.x < -r || s.at.y < -r || s.at.x > size.x + r || s.at.y > size.y + r };
                    assert!((p.at - q.at).length() < most || out(p) && out(q), "{} {p:?} {q:?}", e.0);
                }
                std::mem::swap(&mut a, &mut b);
            }
        }
    }

    #[test]
    fn a_sheet_has_soft_edges_and_nothing_on_its_border() {
        for e in &EFFECTS[1..] {
            let s = sheet(e.0);
            assert_eq!(s.size, [CELL * 4, CELL]);
            if let Some(d) = std::env::var_os("LANEKIT_SHEETS") {
                std::fs::write(PathBuf::from(d).join(format!("{}.png", e.0)), crate::capture::png(&s)).unwrap();
            }
            // whatever touches the border of a cell would show a line
            let cells = if matches!(e.0, "rain" | "fireflies") { 1 } else if e.0 == "snow" { 2 } else if e.0 == "stars" { 3 } else { 4 };
            for cell in 0..cells {
                assert!((0..CELL).any(|y| (0..CELL).any(|x| s.pixels[y * CELL * 4 + cell * CELL + x].r() > 120)), "{} {cell} is empty", e.0);
                for y in 0..CELL {
                    for x in [cell * CELL, cell * CELL + CELL - 1] {
                        assert!(s.pixels[y * CELL * 4 + x].r() < 60, "{} {cell} at {y}", e.0);
                    }
                }
            }
        }
    }
}
