//! Anime-style skies, painted by code. All of it is our own: no picture is bundled.
//! Lengths are in screen heights, so every size shows the same picture.

use crate::day::{Look, Sun};
use crate::theme::{hex, mix};
use egui::{Color32, ColorImage};

pub const NAMES: [(&str, &str); 6] = [("Langit Musim Panas", "Summer Sky"), ("Senja di Kota", "City at Dusk"), ("Malam Komet", "Comet Night"), ("Torii di Laut", "Torii by the Sea"), ("Hujan Sakura", "Sakura Rain"), ("Neon Hujan", "Neon Rain")];

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65535.0
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v, i, j) = (s(x - i), s(y - j), i as i32, j as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(hash(i, j), hash(i + 1, j), u), l(hash(i, j + 1), hash(i + 1, j + 1), u), v)
}
fn fbm(x: f32, y: f32) -> f32 {
    noise(x, y) * 0.5 + noise(x * 2.1, y * 2.1) * 0.27 + noise(x * 4.3, y * 4.3) * 0.15 + noise(x * 8.9, y * 8.9) * 0.08
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    (x - a.0 - dx * t).hypot(y - a.1 - dy * t)
}
fn boxed(x: f32, y: f32, l: f32, t: f32, r: f32, b: f32) -> f32 {
    ((l - x).max(x - r)).max((t - y).max(y - b))
}

/// A sky full of stars as a function of the place: how bright it is there.
pub fn star(x: f32, y: f32) -> f32 {
    const N: f32 = 46.0;
    let (i, j) = ((x * N).floor(), (y * N).floor());
    let (a, b, c) = (hash(i as i32, j as i32), hash(i as i32 + 91, j as i32), hash(i as i32, j as i32 + 57));
    if c < 0.62 {
        return 0.0;
    }
    let d = (x * N - i - 0.15 - a * 0.7).hypot(y * N - j - 0.15 - b * 0.7);
    (1.0 - d / (0.03 + 0.05 * a)).clamp(0.0, 1.0) * (0.35 + 0.65 * b)
}

struct Rng(i32);
impl Rng {
    fn f(&mut self, a: f32, b: f32) -> f32 {
        self.0 += 1;
        a + (b - a) * hash(self.0, self.0.wrapping_mul(7) + 13)
    }
}

struct Art {
    w: usize,
    h: usize,
    /// width in screen heights
    ar: f32,
    px: Vec<Color32>,
    /// the light of an hour, or None for the picture as it was thought of
    light: Option<Light>,
}
/// How the light of an hour changes a picture that was painted for another one.
#[derive(Clone, Copy)]
struct Light {
    look: Look,
    /// 1 at the hour the picture was painted for: then it is left alone
    own: f32,
    /// what to multiply the colours on the ground by
    land: [f32; 3],
    /// lamps, windows and stars: as strong as it is dark
    lamps: f32,
    /// height of the sun or the moon in the sky, 0 at the horizon and 1 at the top, and how far it has come
    body: (f32, f32),
    /// how much of the disc is lit; 1 for the sun
    phase: f32,
}
impl Light {
    /// `born`: the height of the sun the picture was painted for, and whether it is a morning.
    fn new(s: Sun, born: (f32, f32)) -> Self {
        let look = crate::day::look(s);
        let home = crate::day::look(Sun { alt: born.0, am: born.1, ..s });
        let far = (s.alt.clamp(-16.0, 26.0) - born.0) / 5.0;
        let own = (-far * far).exp() * (1.0 - (s.am - born.1).abs() * if born.0 > 20.0 || born.0 < -12.0 { 0.0 } else { 0.6 });
        let up = s.up();
        // the sun stands as high as it does, the moon makes one even arc through the night
        let high = if up { (s.alt / 60.0).clamp(0.0, 1.0).powf(0.7) } else { (s.way * std::f32::consts::PI).sin() * 0.85 };
        Light { look, own, land: std::array::from_fn(|k| (look.land[k] / home.land[k]).clamp(0.12, 3.2) * (1.0 - own) + own), lamps: ((look.dark - 0.12) / 0.45).clamp(0.0, 1.0), body: (high, s.way), phase: if up { 1.0 } else { 0.25 + 0.75 * s.moon } }
    }
    fn tint(&self, c: Color32) -> Color32 {
        let m = |v: u8, k: usize| (v as f32 * self.land[k]).min(255.0) as u8;
        Color32::from_rgb(m(c.r(), 0), m(c.g(), 1), m(c.b(), 2))
    }
}
/// The hour each picture was painted for: height of the sun, and morning or evening.
const BORN: [(f32, f32); 6] = [(40.0, 0.5), (0.5, 0.0), (-16.0, 0.5), (2.0, 1.0), (22.0, 1.0), (-16.0, 0.5)];
impl Art {
    /// The colour of something that only reflects the light.
    fn land(&self, c: Color32) -> Color32 {
        self.light.map_or(c, |l| l.tint(c))
    }
    /// How strong something is that shines by itself.
    fn lamp(&self) -> f32 {
        self.light.map_or(1.0, |l| l.lamps + (1.0 - l.lamps) * l.own)
    }
    /// Sun or moon and the light around it. `q`: where it stands and how large it is in the picture as painted.
    fn body(&mut self, x: f32, y: f32, r: f32, c: Color32, halo: (f32, Color32, f32)) {
        let Some(l) = self.light else {
            self.glow(x, y, halo.0, halo.1, halo.2);
            return self.disc(x, y, r, c, 1.0);
        };
        let c = mix(l.look.disc, c, l.own);
        self.glow(x, y, halo.0, mix(l.look.sky[3], halo.1, l.own), halo.2 + (l.look.glow - halo.2) * (1.0 - l.own));
        self.disc(x, y, r, c, 1.0);
        if l.phase < 0.97 && l.own < 0.5 {
            // the side of the moon that is in the dark ends in half an ellipse
            let shade = mix(l.look.sky_at(y), c, 0.10);
            self.shape((x - r, y - r, x + r, y + r), shade, 0.95, move |u, v| {
                let (p, q) = ((u - x) * 0.94 + (v - y) * 0.34, (v - y) * 0.94 - (u - x) * 0.34);
                (p.hypot(q) - r - 0.001).max(p - (r * r - q * q).max(0.0).sqrt() * (1.0 - 2.0 * l.phase))
            });
        }
    }
    /// Repaint every pixel inside a box, on all cores.
    fn each(&mut self, area: (f32, f32, f32, f32), f: impl Fn(f32, f32, Color32) -> Color32 + Sync) {
        let k = self.h as f32;
        let at = |v: f32, max: usize| (v * k).floor().clamp(0.0, max as f32) as usize;
        let (x0, x1, y0, y1) = (at(area.0, self.w), at(area.2 + 1.0 / k, self.w), at(area.1, self.h), at(area.3 + 1.0 / k, self.h));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.w;
        let rows = &mut self.px[y0 * w..y1 * w];
        let run = |first: usize, part: &mut [Color32]| {
            for (j, row) in part.chunks_mut(w).enumerate() {
                let y = (first + j) as f32 / k;
                for (x, p) in row[x0..x1].iter_mut().enumerate() {
                    *p = f((x0 + x) as f32 / k, y, *p);
                }
            }
        };
        if (x1 - x0) * (y1 - y0) < 40_000 {
            return run(y0, rows);
        }
        let n = (y1 - y0).div_ceil(8);
        std::thread::scope(|s| {
            for (i, part) in rows.chunks_mut(n * w).enumerate() {
                let run = &run;
                s.spawn(move || run(y0 + i * n, part));
            }
        });
    }
    /// A shape given by its distance function, with smooth edges.
    fn shape(&mut self, area: (f32, f32, f32, f32), c: Color32, a: f32, d: impl Fn(f32, f32) -> f32 + Sync) {
        let k = self.h as f32;
        self.each(area, |x, y, p| {
            let v = (0.5 - d(x, y) * k).clamp(0.0, 1.0) * a;
            if v > 0.0 { mix(p, c, v) } else { p }
        });
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Color32) {
        let area = (a.0.min(b.0) - w, a.1.min(b.1) - w, a.0.max(b.0) + w, a.1.max(b.1) + w);
        self.shape(area, c, 1.0, |x, y| seg(x, y, a, b) - w / 2.0);
    }
    fn disc(&mut self, x: f32, y: f32, r: f32, c: Color32, a: f32) {
        self.shape((x - r, y - r, x + r, y + r), c, a, |u, v| (u - x).hypot(v - y) - r);
    }
    fn glow(&mut self, x: f32, y: f32, r: f32, c: Color32, a: f32) {
        self.each((x - r, y - r, x + r, y + r), |u, v, p| {
            let t = (1.0 - (u - x).hypot(v - y) / r).max(0.0);
            let k = t * t * a;
            let add = |p: u8, c: u8| (p as f32 + c as f32 * k).min(255.0) as u8;
            Color32::from_rgb(add(p.r(), c.r()), add(p.g(), c.g()), add(p.b(), c.b()))
        });
    }
    fn sky(&mut self, stops: &[(f32, u32)]) {
        let s: Vec<_> = stops.iter().map(|s| (s.0, hex(s.1))).collect();
        let light = self.light;
        self.each((0.0, 0.0, self.ar, 1.0), |_, y, _| {
            let i = s.windows(2).position(|w| y <= w[1].0).unwrap_or(s.len() - 2);
            let c = mix(s[i].1, s[i + 1].1, ((y - s[i].0) / (s[i + 1].0 - s[i].0)).clamp(0.0, 1.0));
            light.map_or(c, |l| mix(l.look.sky_at(y / 0.86), c, l.own))
        });
    }
    fn stars(&mut self, n: usize, bottom: f32, seed: i32) {
        let mut r = Rng(seed);
        let on = self.lamp();
        if on <= 0.02 {
            return;
        }
        for _ in 0..n {
            let (x, y, s) = (r.f(0.0, self.ar), r.f(0.0, 1.0).powf(1.4) * bottom, r.f(0.0, 1.0).powi(6));
            let c = [hex(0xFFFFFF), hex(0xBFD8FF), hex(0xFFE3C8)][r.f(0.0, 2.99) as usize];
            self.disc(x, y, 0.0006 + s * 0.0014, c, (0.35 + s) * (1.0 - y / bottom * 0.6) * on);
            if s > 0.55 {
                self.glow(x, y, 0.014, c, 0.4 * on);
            }
        }
    }
    /// A towering cumulus: many puffs, lit from one side in flat steps like a painted cel.
    fn cloud(&mut self, x: f32, base: f32, size: f32, tall: f32, tones: [u32; 4], light: (f32, f32), seed: i32) {
        let mut r = Rng(seed * 97);
        let mut puffs = vec![];
        for i in 0..46 {
            let up = (i as f32 / 46.0).powf(0.8);
            let wide = size * (1.0 - up * 0.72) * (0.75 + 0.25 * (up * 9.0 + seed as f32).sin());
            let rad = size * r.f(0.11, 0.24) * (1.0 - up * 0.35);
            puffs.push((x + r.f(-1.0, 1.0) * wide, base - up * size * tall - rad * 0.35, rad));
        }
        let top = base - size * (tall + 0.4);
        let mut c = tones.map(hex);
        if let Some(l) = self.light {
            c = std::array::from_fn(|i| mix(l.look.cloud[i], c[i], l.own));
        }
        let k = self.h as f32;
        self.each((x - size * 1.35, top, x + size * 1.35, base + size * 0.06), |u, v, p| {
            let n = fbm(u * 7.0 / size.max(0.2) + seed as f32, v * 7.0 / size.max(0.2));
            let (wu, wv) = (u + (n - 0.5) * 0.16 * size, v + (fbm(v * 9.0 / size + 5.0, u * 9.0 / size + seed as f32) - 0.5) * 0.16 * size);
            let (mut d, mut lit) = (f32::MAX, 0.0);
            for &(a, b, s) in &puffs {
                let l = (wu - a).hypot(wv - b);
                if l - s < d { d = l - s }
                if l < s {
                    // how much of this puff looks at the light; the brightest one in front wins
                    let z = (1.0 - (l / s).powi(2)).sqrt();
                    let q = ((wu - a) * light.0 + (wv - b) * light.1) / s * 0.75 + z * 0.35;
                    lit = f32::max(lit, q);
                }
            }
            let cover = (0.5 - d * k * 0.35).clamp(0.0, 1.0) * step(base + size * 0.05, base - size * 0.10, v + (n - 0.5) * 0.08);
            if cover <= 0.0 {
                return p;
            }
            let h = ((base - v) / (size * tall)).clamp(0.0, 1.0);
            let q = lit * 0.75 + h * 0.34 + (n - 0.5) * 0.5;
            let mut t = mix(c[0], c[1], step(0.30, 0.40, q));
            t = mix(t, c[2], step(0.52, 0.60, q));
            t = mix(t, c[3], step(0.76, 0.82, q));
            mix(p, t, cover)
        });
    }
    /// Thin, streaky high clouds.
    fn cirrus(&mut self, y0: f32, y1: f32, c: u32, a: f32, seed: f32) {
        let c = self.light.map_or(hex(c), |l| mix(l.look.cloud[2], hex(c), l.own));
        self.each((0.0, y0, self.ar, y1), |x, y, p| {
            let n = fbm(x * 1.6 + seed + y * 2.0, (y + x * 0.12) * 13.0);
            let e = step(y0, y0 + 0.1, y) * step(y1, y1 - 0.1, y);
            mix(p, c, step(0.5, 0.78, n) * a * e)
        });
    }
    /// A row of buildings; some windows are lit.
    fn city(&mut self, base: f32, low: f32, high: f32, c: u32, lit: Option<(&[u32], f32)>, seed: i32) {
        let mut r = Rng(seed * 31);
        let (c, on) = (self.land(hex(c)), self.lamp());
        let mut x = -0.02;
        while x < self.ar {
            let (w, h) = (r.f(0.035, 0.11), low + (high - low) * r.f(0.0, 1.0).powi(2));
            let t = base - h;
            self.shape((x, t, x + w, 1.0), c, 1.0, |u, v| boxed(u, v, x, t, x + w, 1.1));
            if r.f(0.0, 1.0) > 0.6 {
                let a = x + w * r.f(0.2, 0.8);
                self.line((a, t), (a, t - r.f(0.015, 0.05)), 0.0022, c);
            }
            if let Some((cols, share)) = lit {
                let (cw, ch) = (0.0105, 0.015);
                for i in 1..((w / cw) as i32) {
                    for j in 1..((h / ch) as i32) {
                        if r.f(0.0, 1.0) < share {
                            let (l, m) = (x + i as f32 * cw, t + j as f32 * ch);
                            let k = hex(cols[r.f(0.0, cols.len() as f32 - 0.01) as usize]);
                            self.shape((l, m, l + 0.0055, m + 0.0075), k, r.f(0.45, 1.0) * on.max(0.10), |u, v| boxed(u, v, l, m, l + 0.0055, m + 0.0075));
                        }
                    }
                }
            }
            x += w + if r.f(0.0, 1.0) > 0.7 { r.f(0.004, 0.02) } else { 0.0 };
        }
    }
    /// Utility poles with sagging wires, the signature of a summer in Japan.
    fn poles(&mut self, at: &[(f32, f32, f32)], c: u32) {
        let c = self.land(hex(c));
        for &(x, base, h) in at {
            let t = base - h;
            self.line((x, t), (x, base + 0.1), h * 0.026, c);
            for (y, w) in [(0.07, 0.16), (0.15, 0.12)] {
                self.line((x - h * w, t + h * y), (x + h * w, t + h * y), h * 0.014, c);
                for s in [-0.92, -0.5, 0.5, 0.92] {
                    self.line((x + h * w * s, t + h * y), (x + h * w * s, t + h * (y - 0.028)), h * 0.014, c);
                }
            }
            self.shape((x, t, x + h * 0.09, t + h * 0.4), c, 1.0, |u, v| boxed(u, v, x + h * 0.012, t + h * 0.23, x + h * 0.065, t + h * 0.34));
        }
        for p in at.windows(2) {
            for (y, w) in [(0.045, -0.147), (0.045, 0.147), (0.125, -0.11), (0.125, 0.11), (0.24, 0.0)] {
                let end = |q: (f32, f32, f32)| (q.0 + q.2 * w, q.1 - q.2 + q.2 * y);
                let (a, b) = (end(p[0]), end(p[1]));
                let sag = (b.0 - a.0).abs() * 0.07;
                let on = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t + sag * 4.0 * t * (1.0 - t));
                for i in 0..24 {
                    self.line(on(i as f32 / 24.0), on((i + 1) as f32 / 24.0), 0.0016, c);
                }
            }
        }
    }
    /// Everything above `y` again below it, darker and in ripples.
    fn water(&mut self, y0: f32, c: u32, depth: f32) {
        let (w, h, src) = (self.w, self.h, self.px.clone());
        let c = self.land(hex(c));
        self.each((0.0, y0, self.ar, 1.0), |x, y, _| {
            let d = y - y0;
            let n = noise(x * 5.0 / (0.3 + d * 2.0), y * 190.0 / (1.0 + d * 5.0)) - 0.5;
            let (sx, sy) = (x + n * 0.05 * (0.15 + d * 2.2), (y0 - d * 1.15 + n * 0.02).clamp(0.0, 0.999));
            let p = src[((sy * h as f32) as usize).min(h - 1) * w + ((sx * h as f32).max(0.0) as usize).min(w - 1)];
            mix(p, c, (depth + d * 0.7 + (n.abs() - 0.25) * 0.25).clamp(0.0, 0.9))
        });
    }
    /// Blades of grass along the lower edge.
    fn grass(&mut self, base: f32, tall: f32, dark: u32, bright: u32, n: usize, seed: i32) {
        let mut r = Rng(seed * 53);
        let (dark, bright) = (self.land(hex(dark)), self.land(hex(bright)));
        for i in 0..n {
            let x = i as f32 / n as f32 * (self.ar + 0.1) - 0.05 + r.f(-0.01, 0.01);
            let (h, lean) = (tall * r.f(0.35, 1.0), r.f(-0.25, 0.55));
            let c = mix(dark, bright, r.f(0.0, 1.0).powi(2));
            let (m, t) = ((x + h * lean * 0.35, base - h * 0.55), (x + h * lean, base - h));
            self.line((x, base + 0.03), m, 0.0046, c);
            self.line(m, t, 0.0026, c);
        }
    }
}

/// Paint anime sky `i`, in its own light or in that of an hour.
pub fn paint(i: usize, w: usize, h: usize, sun: Option<Sun>) -> ColorImage {
    let mut a = Art { w, h, ar: w as f32 / h as f32, px: vec![Color32::BLACK; w * h], light: sun.map(|s| Light::new(s, BORN[i.min(BORN.len() - 1)])) };
    let lit = a.light;
    // colours on the ground, and those that glow
    let land = move |c: u32| lit.map_or(hex(c), |l| l.tint(hex(c)));
    let on = a.lamp();
    let ar = a.ar;
    match i {
        0 => {
            a.sky(&[(0.0, 0x0A4DB8), (0.35, 0x2C86E3), (0.68, 0x8FD0F6), (1.0, 0xE4F6FB)]);
            a.stars(700, 0.80, 21);
            if let Some(l) = lit {
                // it travels from one side to the other, behind the clouds
                let (x, y) = ((0.10 + 0.80 * l.body.1) * ar, 0.86 - 0.80 * l.body.0);
                a.body(x, y, 0.036, hex(0xFFFDF2), (0.75, hex(0xFFF6D8), 0.5));
            }
            a.cirrus(0.02, 0.42, 0xFFFFFF, 0.5, 3.0);
            let day = [0x7FA9DC, 0xB4D3F1, 0xEAF5FD, 0xFFFFFF];
            a.cloud(0.18 * ar, 0.80, 0.30, 0.95, day, (0.6, -0.8), 4);
            a.cloud(0.94 * ar, 0.84, 0.34, 1.0, day, (-0.2, -0.98), 9);
            a.cloud(0.63 * ar, 0.86, 0.46, 1.32, day, (0.6, -0.8), 2);
            a.cloud(0.40 * ar, 0.86, 0.20, 0.5, day, (0.6, -0.8), 7);
            let (far, near) = (land(0x4E9A8D), land(0x2F7A52));
            a.shape((0.0, 0.6, ar, 1.0), far, 1.0, |x, y| 0.835 + (x * 2.3 + 1.0).sin() * 0.018 + fbm(x * 9.0, 2.0) * 0.02 - y);
            a.shape((0.0, 0.6, ar, 1.0), near, 1.0, |x, y| 0.905 - (x * 1.25 + 0.2).sin() * 0.035 + fbm(x * 40.0, 1.0) * 0.012 - y);
            a.poles(&[(-0.35, 1.0, 0.86), (0.23, 0.95, 0.62), (0.62, 0.925, 0.44), (0.90, 0.91, 0.32), (1.10, 0.90, 0.24), (1.25, 0.895, 0.18)], 0x24425E);
            a.grass(1.0, 0.15, 0x1B5A3C, 0x9BD86B, 1500, 3);
            if lit.is_none() {
                a.glow(0.86 * ar, 0.02, 0.62, hex(0xFFF6D8), 0.5);
            }
        }
        1 => {
            a.sky(&[(0.0, 0x2A2A72), (0.28, 0x7A4A9E), (0.52, 0xE8738A), (0.72, 0xFFB26B), (1.0, 0xFFE3A6)]);
            a.stars(120, 0.35, 11);
            a.cirrus(0.10, 0.60, 0xFFC1A8, 0.65, 8.0);
            // the sun sinks behind the city; a moon stands above it
            let sun = lit.map_or(0.735, |l| 0.735 * l.own + (0.80 - 0.66 * l.body.0) * (1.0 - l.own));
            a.body(0.60 * ar, sun, 0.052, hex(0xFFF6D6), (0.9, hex(0xFFB45A), 0.7));
            let dusk = [0x6A4A92, 0xB45F98, 0xF08E84, 0xFFDDA4];
            a.cloud(0.22 * ar, 0.74, 0.36, 0.95, dusk, (0.9, 0.25), 5);
            a.cloud(0.88 * ar, 0.72, 0.28, 0.75, dusk, (-0.9, 0.3), 12);
            a.cloud(0.50 * ar, 0.80, 0.16, 0.35, dusk, (0.7, 0.2), 8);
            a.city(0.83, 0.04, 0.22, 0xB05E86, None, 3);
            let haze = lit.map_or(hex(0xFF9E77), |l| mix(l.look.sky[3], hex(0xFF9E77), l.own));
            a.each((0.0, 0.6, ar, 1.0), |_, y, p| mix(p, haze, 0.35 * step(0.6, 0.9, y)));
            a.city(0.91, 0.05, 0.27, 0x5D3570, Some((&[0xFFD98A, 0xFFB46B], 0.10)), 7);
            a.city(1.0, 0.05, 0.22, 0x27194A, Some((&[0xFFE2A0, 0xFFC070, 0x9FD4FF], 0.17)), 12);
            a.poles(&[(1.95, 1.06, 0.98), (1.42, 1.02, 0.66), (1.12, 1.0, 0.46), (0.93, 0.99, 0.33)], 0x140D2C);
        }
        2 => {
            a.sky(&[(0.0, 0x060B2E), (0.35, 0x15296E), (0.62, 0x3B5DB0), (0.8, 0x9C86C9)]);
            a.each((0.0, 0.0, ar, 0.75), |x, y, p| {
                let d = (y - 0.55 + x * 0.32).abs();
                let n = fbm(x * 5.0, y * 5.0 + 3.0);
                mix(p, mix(hex(0x5C6FD6), hex(0xE3B6F2), n), ((0.17 - d) * 4.0).clamp(0.0, 1.0) * n * 0.62 * on)
            });
            a.stars(1500, 0.76, 5);
            // the comet, and the piece that broke off
            let (head, tail) = ((0.40 * ar, 0.36), (0.86 * ar, 0.015));
            let long = (tail.0 - head.0).hypot(tail.1 - head.1);
            for (off, wide, c, al) in [(0.0, 0.085, 0x6FB6FF, 0.75), (0.012, 0.038, 0xBFF0FF, 0.95), (-0.02, 0.03, 0xFF9AD5, 0.6)] {
                let (dx, dy) = ((tail.0 - head.0) / long, (tail.1 - head.1) / long);
                a.each((0.0, 0.0, ar, 0.5), |x, y, p| {
                    let (u, v) = (x - head.0, y - head.1);
                    let (t, s) = ((u * dx + v * dy) / long, -u * dy + v * dx + off * ((u * dx + v * dy) / long));
                    if t <= 0.0 { return p }
                    let k = (1.0 - (s / (0.004 + wide * t)).abs()).max(0.0).powf(1.3) * (1.0 - t).max(0.0).powf(1.1) * (0.75 + 0.5 * noise(t * 9.0, s * 260.0));
                    mix(p, hex(c), (k * al * on).min(1.0))
                });
            }
            a.glow(head.0, head.1, 0.15, hex(0x9FE0FF), 0.9 * on);
            a.disc(head.0, head.1, 0.0065, Color32::WHITE, on);
            for (x, y, l) in [(0.24, 0.42, 0.10), (0.30, 0.52, 0.06), (0.15, 0.25, 0.08)] {
                for k in 0..14 {
                    let t = k as f32 / 14.0;
                    a.disc(x * ar + l * t, y - l * 0.62 * t, 0.0018 * (1.0 - t) + 0.0003, Color32::WHITE, (1.0 - t) * on);
                }
            }
            let night = [0x1B2559, 0x31448A, 0x5E74BE, 0xA9B4E6];
            a.cloud(0.08 * ar, 0.76, 0.22, 0.5, night, (0.6, -0.8), 6);
            a.cloud(0.93 * ar, 0.77, 0.27, 0.6, night, (-0.8, -0.6), 3);
            a.shape((0.0, 0.5, ar, 0.76), land(0x2A3A7C), 1.0, |x, y| 0.70 - fbm(x * 2.2, 4.0) * 0.13 + (x * 3.0).sin() * 0.015 - y);
            a.shape((0.0, 0.5, ar, 0.76), land(0x121A48), 1.0, |x, y| 0.755 - fbm(x * 3.1 + 9.0, 7.0) * 0.10 - y);
            let mut r = Rng(77);
            for _ in 0..230 {
                let x = r.f(0.0, 1.0);
                let (x, y) = ((x + r.f(-0.04, 0.04)) * ar, 0.754 - r.f(0.0, 1.0).powi(3) * 0.04);
                a.glow(x, y, 0.011, hex(0xFFB765), 0.55 * on);
                a.disc(x, y, 0.0012, hex(0xFFF0C4), on.max(0.25));
            }
            a.water(0.76, 0x0B1440, 0.16);
            a.shape((0.0, 0.8, ar, 1.0), land(0x050920), 1.0, |x, y| 0.985 - (x / ar - 0.5).abs().powf(1.6) * 0.30 - fbm(x * 30.0, 3.0) * 0.02 - y);
            a.grass(1.0, 0.10, 0x050920, 0x14235C, 900, 9);
        }
        3 => {
            a.sky(&[(0.0, 0x1D3B7A), (0.25, 0x5F6FB8), (0.48, 0xE795A8), (0.64, 0xFFD2A1), (1.0, 0xFFEBC2)]);
            a.cirrus(0.04, 0.55, 0xFFD9D2, 0.7, 21.0);
            let c = [0x8A6FAE, 0xCB86AC, 0xF7AFA2, 0xFFE9C4];
            a.cloud(0.12 * ar, 0.66, 0.30, 0.8, c, (0.95, 0.1), 14);
            a.cloud(0.90 * ar, 0.67, 0.36, 0.95, c, (-0.95, 0.1), 2);
            // it stays in the gate at every hour: the sun by day, the moon by night
            a.body(0.5 * ar, 0.50, 0.125, hex(0xFFF4D2), (0.75, hex(0xFFC37A), 0.7));
            a.shape((0.0, 0.5, ar, 0.68), land(0x9A7BB0), 1.0, |x, y| 0.655 - fbm(x * 2.0 + 3.0, 1.0) * 0.12 * (x / ar - 0.5).abs().mul_add(2.4, 0.0) - y);
            // torii
            let (m, red, dark) = (0.5 * ar, land(0xC8372F), land(0x7C1F2C));
            for s in [-1.0f32, 1.0] {
                a.line((m + s * 0.150, 0.36), (m + s * 0.166, 0.70), 0.026, red);
                a.line((m + s * 0.158, 0.36), (m + s * 0.174, 0.70), 0.009, dark);
                a.line((m + s * 0.166, 0.672), (m + s * 0.166, 0.70), 0.036, land(0x2B1626));
            }
            a.line((m - 0.205, 0.425), (m + 0.205, 0.425), 0.019, red);
            a.line((m - 0.205, 0.432), (m + 0.205, 0.432), 0.006, dark);
            a.line((m, 0.35), (m, 0.42), 0.022, dark);
            let bow = move |x: f32| 0.338 - ((x - m) / 0.26).powi(2) * 0.022;
            a.shape((m - 0.26, 0.28, m + 0.26, 0.40), red, 1.0, |x, y| ((y - bow(x) - 0.012).abs() - 0.013).max((x - m).abs() - 0.235));
            a.shape((m - 0.28, 0.28, m + 0.28, 0.40), land(0x2B1626), 1.0, |x, y| ((y - bow(x) + 0.008).abs() - 0.010).max((x - m).abs() - 0.262 - (0.33 - y) * 0.3));
            a.water(0.70, 0x35518F, 0.10);
            let path = lit.map_or(hex(0xFFE9B8), |l| mix(l.look.disc, hex(0xFFE9B8), l.own));
            a.each((0.0, 0.70, ar, 1.0), |x, y, p| {
                let d = y - 0.70;
                let s = noise(x * 16.0 / (0.3 + d * 3.0), y * 260.0 / (1.0 + d * 6.0));
                mix(p, path, step(0.72, 0.9, s) * (1.0 - ((x - m).abs() / (0.10 + d * 1.3))).clamp(0.0, 1.0) * 0.85)
            });
            let mut r = Rng(5);
            for i in 0..9 {
                let (x, y, s) = (m - 0.55 + i as f32 * 0.035 + r.f(-0.01, 0.01), 0.20 + (i as f32 - 4.0).abs() * 0.014 + r.f(0.0, 0.01), 0.011);
                a.line((x - s, y - s * 0.5), (x, y), 0.0022, land(0x3A2B58));
                a.line((x, y), (x + s, y - s * 0.5), 0.0022, land(0x3A2B58));
            }
        }
        4 => {
            a.sky(&[(0.0, 0x5C8FDC), (0.4, 0xA9C8F3), (0.7, 0xF9D3E2), (1.0, 0xFFEAE6)]);
            let c = [0xB9B4E0, 0xE3CDEB, 0xFBE9F3, 0xFFFFFF];
            a.cloud(0.70 * ar, 0.80, 0.40, 1.0, c, (0.5, -0.85), 15);
            a.cloud(0.36 * ar, 0.82, 0.26, 0.6, c, (0.5, -0.85), 21);
            a.cirrus(0.0, 0.4, 0xFFFFFF, 0.55, 14.0);
            a.shape((0.0, 0.6, ar, 1.0), land(0x8FA6CF), 1.0, |x, y| 0.80 - fbm(x * 2.4, 11.0) * 0.12 - y);
            a.shape((0.0, 0.7, ar, 1.0), land(0x6E9A8C), 1.0, |x, y| 0.90 - fbm(x * 3.0 + 4.0, 2.0) * 0.07 - y);
            // the tree: branches first, then blossom in three tones
            let mut r = Rng(1234);
            let mut tips: Vec<((f32, f32), f32)> = vec![];
            let mut todo = vec![((-0.02f32, 1.05f32), -1.18f32, 0.30f32, 0.085f32, 0)];
            while let Some((p, ang, len, wide, depth)) = todo.pop() {
                let q = (p.0 + ang.cos() * len, p.1 + ang.sin() * len);
                a.line(p, q, wide, land(0x4B3346));
                a.line((p.0 + wide * 0.22, p.1), (q.0 + wide * 0.16, q.1), wide * 0.3, land(0x7B5566));
                if depth >= 2 { tips.push((q, 0.045 + len * 0.35)) }
                if depth < 5 {
                    for s in [-1.0f32, 1.0] {
                        todo.push((q, ang + s * r.f(0.22, 0.62) + 0.10, len * r.f(0.62, 0.86), wide * 0.60, depth + 1));
                    }
                }
            }
            for (tone, dy, k) in [(0xD77FA8u32, 0.016f32, 1.0f32), (0xF4A9C6, 0.0, 0.86), (0xFFDCE8, -0.016, 0.55)] {
                for (p, s) in &tips {
                    for _ in 0..7 {
                        let (x, y, q) = (p.0 + r.f(-1.0, 1.0) * s, p.1 + r.f(-0.8, 0.8) * s + dy, s * r.f(0.18, 0.42) * k);
                        a.shape((x - q * 1.4, y - q * 1.4, x + q * 1.4, y + q * 1.4), land(tone), 1.0, |u, v| (u - x).hypot(v - y) - q * (0.72 + 0.55 * noise(u * 70.0, v * 70.0)));
                    }
                }
            }
            a.grass(1.0, 0.09, 0x3F7A66, 0xB4DD9C, 1200, 6);
            for i in 0..300 {
                let (x, y, z, t) = (r.f(0.0, ar), r.f(0.05, 1.0), r.f(0.0, 1.0).powi(3), r.f(0.0, 3.1));
                let (s, c) = (0.0028 + z * 0.009, land([0xFFC4D9, 0xF59BBF, 0xFFE8F0][i % 3]));
                a.shape((x - s * 2.0, y - s * 2.0, x + s * 2.0, y + s * 2.0), c, 0.92 - z * 0.25, |u, v| {
                    let (p, q) = ((u - x) * t.cos() + (v - y) * t.sin(), (v - y) * t.cos() - (u - x) * t.sin());
                    (p / 1.5).hypot(q / 0.75) - s
                });
            }
        }
        _ => {
            a.sky(&[(0.0, 0x080720), (0.4, 0x1D1250), (0.66, 0x7A1F78), (0.8, 0xF0508E)]);
            a.cirrus(0.05, 0.6, 0x6A3FC0, 0.45, 31.0);
            a.disc(0.70 * ar, 0.27, 0.115, lit.map_or(hex(0xFFD3E6), |l| mix(l.look.disc, hex(0xFFD3E6), l.own)), 1.0);
            a.each((0.0, 0.1, ar, 0.45), |x, y, p| {
                let d = (x - 0.70 * ar).hypot(y - 0.27);
                if d < 0.115 { mix(p, hex(0xE58BC0), step(0.45, 0.62, fbm(x * 11.0, y * 11.0)) * 0.5 * on) } else { p }
            });
            a.glow(0.70 * ar, 0.27, 0.5, lit.map_or(hex(0xC04CC8), |l| mix(l.look.sky[3], hex(0xC04CC8), l.own)), 0.55 - 0.2 * (1.0 - on));
            a.city(0.72, 0.08, 0.34, 0x4B1B6B, Some((&[0xFF7AC0, 0x7AD8FF], 0.10)), 21);
            let haze = lit.map_or(hex(0xB0307E), |l| mix(l.look.sky[3], hex(0xB0307E), l.own));
            a.each((0.0, 0.3, ar, 0.74), |_, y, p| mix(p, haze, 0.30 * step(0.35, 0.74, y)));
            a.city(0.74, 0.08, 0.42, 0x21104A, Some((&[0x63E6FF, 0xFF6FB5, 0xFFD37A], 0.20)), 5);
            let mut r = Rng(909);
            for i in 0..15 {
                let (x, y, w, h) = (r.f(0.02, 0.96) * ar, r.f(0.53, 0.64), r.f(0.014, 0.026), r.f(0.045, 0.09));
                let c = hex([0x35F0FF, 0xFF3FA4, 0xFFB03A, 0x9B6BFF][i % 4]);
                a.glow(x + w / 2.0, y + h / 2.0, 0.13, c, 0.55 * on);
                a.shape((x, y, x + w, y + h), land(0x120A2E), 1.0, |u, v| boxed(u, v, x, y, x + w, y + h));
                a.shape((x, y, x + w, y + h), c, 1.0, |u, v| (boxed(u, v, x + 0.0022, y + 0.0022, x + w - 0.0022, y + h - 0.0022)).abs() - 0.0011);
                for k in 0..((h / 0.019) as i32) {
                    let (l, t) = (x + w * 0.28, y + 0.006 + k as f32 * 0.019);
                    a.line((l, t), (x + w * 0.72, t), 0.0028, c);
                    a.line((l + w * r.f(0.0, 0.44), t), (l + w * r.f(0.0, 0.44), t + 0.010), 0.0028, c);
                    a.line((l, t + 0.010), (x + w * 0.72, t + 0.010), 0.0022, c);
                }
            }
            a.water(0.74, 0x0B0726, 0.12);
            for _ in 0..620 {
                let (x, y, l) = (r.f(-0.1, ar), r.f(-0.05, 1.0), r.f(0.02, 0.07));
                let (p, q) = ((x, y), (x + l * 0.16, y + l));
                a.shape((x - 0.002, y, q.0 + 0.002, q.1), land(0xBFD9FF), r.f(0.10, 0.34), |u, v| seg(u, v, p, q) - 0.0005);
            }
        }
    }
    ColorImage { size: [w, h], pixels: a.px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sky_is_a_full_picture_and_differs() {
        let all: Vec<_> = (0..NAMES.len()).map(|i| paint(i, 160, 90, None)).collect();
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a.pixels.len(), 160 * 90);
            assert!(a.pixels.iter().all(|p| p.a() == 255));
            assert!(all[..i].iter().all(|b| b.pixels != a.pixels));
        }
    }

    /// LANEKIT_DUMP=<folder> cargo test dump_skies -- --ignored
    #[test]
    #[ignore]
    fn dump_skies() {
        let dir = std::env::var("LANEKIT_DUMP").unwrap();
        for i in 0..NAMES.len() {
            let t = std::time::Instant::now();
            let p = paint(i, 1920, 1080, None);
            println!("{} {} ms", NAMES[i].1, t.elapsed().as_millis());
            std::fs::write(format!("{dir}/anime{i}.png"), crate::capture::png(&p)).unwrap();
        }
    }

    /// LANEKIT_DUMP=<folder> cargo test dump_hours -- --ignored: every picture through one day
    #[test]
    #[ignore]
    fn dump_hours() {
        let dir = std::env::var("LANEKIT_DUMP").unwrap();
        let at = |alt, am, way| Sun { alt, am, way, moon: 0.7 };
        let day = [("0-subuh", at(-8.0, 1.0, 0.95)), ("1-terbit", at(1.0, 1.0, 0.03)), ("2-pagi", at(9.0, 1.0, 0.12)), ("3-siang", at(60.0, 0.5, 0.5)), ("4-sore", at(9.0, 0.0, 0.88)), ("5-terbenam", at(0.0, 0.0, 0.97)), ("6-petang", at(-7.0, 0.0, 0.05)), ("7-malam", at(-45.0, 0.5, 0.4))];
        std::thread::scope(|t| {
            for (n, s) in &day {
                let dir = &dir;
                t.spawn(move || {
                    for i in 0..NAMES.len() {
                        std::fs::write(format!("{dir}/a{i}-{n}.png"), crate::capture::png(&paint(i, 480, 270, Some(*s)))).unwrap();
                    }
                    for i in 0..crate::wallpaper::SCENE_COUNT {
                        std::fs::write(format!("{dir}/s{i}-{n}.png"), crate::capture::png(&crate::wallpaper::scene(i, 480, 270, Some(*s)))).unwrap();
                    }
                });
            }
        });
    }
}
