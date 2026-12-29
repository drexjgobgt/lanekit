//! The line of light on the edge of the Notch and the Dock. Its colour and its brightest
//! place come from the hour (see day.rs). On the Notch it is a string: what happens plucks
//! it, music makes it swing, and a small sun on it says how far the day has gone.

use crate::day::Rim;
use crate::motion;
use crate::theme::{alpha, mix};
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Vec2};

/// Let go of at the place `p` (0 to 1), `amp` points from rest.
#[derive(Clone, Copy, Debug)]
struct Pluck {
    at: f64,
    p: f32,
    amp: f32,
}
impl Pluck {
    /// Seconds until it swings less than a sixteenth of a point: from then on nobody sees it.
    fn long(&self) -> f64 {
        ((self.amp.abs() / 0.06).max(1.0).ln() / DAMP).clamp(0.4, LONG) as f64
    }
}
/// A string with fixed ends.
#[derive(Clone, Default, Debug)]
pub struct Cord {
    plucks: Vec<Pluck>,
    /// how loud the music is, 0 to 1
    pub loud: f32,
}
/// Swings of the lowest tone in a second, and how fast it dies away.
const RATE: f32 = 2.6;
const DAMP: f32 = 4.2;
const LONG: f32 = 1.3;

impl Cord {
    pub fn pluck(&mut self, now: f64, p: f32, amp: f32) {
        if motion::small() {
            self.plucks.retain(|q| (0.0..q.long()).contains(&(now - q.at)));
            if self.plucks.len() > 5 {
                self.plucks.remove(0);
            }
            self.plucks.push(Pluck { at: now, p: p.clamp(0.06, 0.94), amp });
        }
    }
    pub fn moves(&self, now: f64) -> bool {
        self.loud > 0.01 || self.plucks.iter().any(|q| (0.0..q.long()).contains(&(now - q.at)))
    }
    /// How far below its rest the string is at `u` (0 to 1).
    pub fn at(&self, u: f32, now: f64) -> f32 {
        use std::f32::consts::{PI, TAU};
        let mut y = 0.0;
        for q in &self.plucks {
            let t = (now - q.at) as f32;
            let long = q.long() as f32;
            if !(0.0..long).contains(&t) {
                continue;
            }
            // the exact path of a plucked string; high tones die first. It starts and ends without a jump.
            let ends = (t / 0.03).min(1.0) * ((long - t) / 0.25).min(1.0);
            y += ends * q.amp * (1..=9).map(|n| {
                let n = n as f32;
                2.0 / (n * n * PI * PI * q.p * (1.0 - q.p)) * (n * PI * q.p).sin() * (n * PI * u).sin() * (n * TAU * RATE * t).cos() * (-DAMP * t * (1.0 + 0.05 * n * n)).exp()
            }).sum::<f32>();
        }
        if self.loud > 0.01 {
            let t = (now % 1000.0) as f32;
            y += self.loud * (2.6 * (TAU * u).sin() * (t * 15.0).sin() + 1.9 * (1.5 * TAU * u).sin() * (t * 23.0 + 1.0).sin() + 1.1 * (2.5 * TAU * u).sin() * (t * 37.0 + 2.0).sin());
        }
        y
    }
}

/// How far the edge of a shape with round corners has gone back, `d` from its side.
fn round(d: f32, radius: f32) -> f32 {
    if d < radius { radius - (radius * radius - (radius - d).powi(2)).max(0.0).sqrt() } else { 0.0 }
}

/// A soft line of width `w` through `pts`; `col` gives its colour from start (0) to end (1).
fn line(m: &mut Mesh, pts: &[Pos2], w: f32, soft: f32, col: impl Fn(f32) -> Color32) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let first = m.vertices.len() as u32;
    for i in 0..n {
        let d = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalized();
        let up = vec2(d.y, -d.x);
        let c = col(i as f32 / (n - 1) as f32);
        for (k, c) in [(-w / 2.0 - soft, Color32::TRANSPARENT), (-w / 2.0, c), (w / 2.0, c), (w / 2.0 + soft, Color32::TRANSPARENT)] {
            m.colored_vertex(pts[i] + up * k, c);
        }
    }
    for i in 0..n as u32 - 1 {
        for k in 0..3 {
            let a = first + i * 4 + k;
            m.add_triangle(a, a + 1, a + 4);
            m.add_triangle(a + 1, a + 4, a + 5);
        }
    }
}
fn halo(m: &mut Mesh, c: Pos2, r: f32, col: Color32) {
    let first = m.vertices.len() as u32;
    m.colored_vertex(c, col);
    // two rings, so it falls off softly
    for (k, a) in [(0.4, 0.34), (1.0, 0.0)] {
        for i in 0..24 {
            m.colored_vertex(c + Vec2::angled(i as f32 / 24.0 * std::f32::consts::TAU) * r * k, alpha(col, a));
        }
    }
    for i in 0..24 {
        let (a, b) = (first + 1 + i, first + 1 + (i + 1) % 24);
        m.add_triangle(first, a, b);
        m.add_triangle(a, b, a + 24);
        m.add_triangle(b, a + 24, b + 24);
    }
}

/// How the light lies on an edge.
#[derive(Clone, Copy)]
pub struct Lie {
    pub rim: Rim,
    /// where the sun is on it, 0 to 1
    pub at: f32,
    /// it says how much there is of something: beyond `at` it is dark
    pub level: f32,
    /// strength of the whole
    pub a: f32,
}
impl Lie {
    pub fn of(rim: Rim) -> Self {
        Lie { rim, at: (0.5 + rim.side * 0.46).clamp(0.04, 0.96), level: 0.0, a: 1.0 }
    }
    fn colour(&self, u: f32) -> Color32 {
        let near = 1.0 - ((u - self.at).abs() / if u < self.at { 0.62 } else { 0.4 }).min(1.0);
        let near = near * near * (3.0 - 2.0 * near);
        let sun = mix(self.rim.c, mix(self.rim.c, Color32::WHITE, 0.72), near);
        let day = (0.16 + 0.84 * near) * (0.35 + 0.65 * self.rim.a);
        let full = if u <= self.at { 0.62 + 0.38 * near } else { 0.10 };
        // the ends melt into the edge
        let ends = (u.min(1.0 - u) / 0.035).min(1.0);
        alpha(sun, (day + (full - day) * self.level) * self.a * ends)
    }
}

/// The lower edge of a surface: its light, bent by `cord`.
pub fn below(pa: &Painter, r: Rect, radius: f32, lie: Lie, cord: &Cord, now: f64) {
    let from = radius * 0.16;
    let long = r.width() - 2.0 * from;
    if long < 20.0 || lie.a < 0.01 {
        return;
    }
    let edge = |u: f32| {
        let d = from + long * u;
        let bend = ((d - radius) / (r.width() - 2.0 * radius)).clamp(0.0, 1.0);
        pos2(r.left() + d, r.bottom() - 0.8 - round(d.min(r.width() - d), radius) + cord.at(bend, now))
    };
    let pts: Vec<Pos2> = (0..=96).map(|i| edge(i as f32 / 96.0)).collect();
    let mut m = Mesh::default();
    line(&mut m, &pts, 1.0, 3.6, |u| alpha(lie.colour(u), 0.30));
    line(&mut m, &pts, 1.1, 0.7, |u| lie.colour(u));
    let sun = edge(lie.at);
    let c = mix(lie.rim.c, Color32::WHITE, 0.72);
    halo(&mut m, sun, 13.0 + 3.0 * lie.level, alpha(lie.rim.c, 0.55 * lie.a));
    pa.add(m);
    pa.circle_filled(sun, 2.2 + 1.5 * lie.level, alpha(c, lie.a));
}
/// The upper edge of the Dock catches the same light.
pub fn above(pa: &Painter, r: Rect, radius: f32, lie: Lie) {
    let radius = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let from = radius * 0.16;
    let long = r.width() - 2.0 * from;
    let pts: Vec<Pos2> = (0..=72).map(|i| {
        let d = from + long * i as f32 / 72.0;
        pos2(r.left() + d, r.top() + 0.6 + round(d.min(r.width() - d), radius))
    }).collect();
    let mut m = Mesh::default();
    line(&mut m, &pts, 0.8, 3.0, |u| alpha(lie.colour(u), 0.22));
    line(&mut m, &pts, 0.8, 0.6, |u| alpha(lie.colour(u), 0.85));
    pa.add(m);
}
/// The surface between the round corners, down to the string.
pub fn body(pa: &Painter, r: Rect, radius: f32, fill: Color32, cord: &Cord, now: f64) {
    let (a, b) = (r.left() + radius, r.right() - radius);
    let mut m = Mesh::default();
    for i in 0..=80 {
        let u = i as f32 / 80.0;
        let x = a + (b - a) * u;
        let y = r.bottom() + cord.at(u, now);
        for (y, c) in [(r.top(), fill), (y - 0.4, fill), (y + 0.4, Color32::TRANSPARENT)] {
            m.colored_vertex(pos2(x, y), c);
        }
        if i > 0 {
            let k = i * 3 - 3;
            for j in [k, k + 1] {
                m.add_triangle(j, j + 1, j + 3);
                m.add_triangle(j + 1, j + 3, j + 4);
            }
        }
    }
    pa.add(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_starts_soft_stays_near_and_comes_to_rest() {
        let mut s = Cord::default();
        assert!(!s.moves(0.0) && s.at(0.5, 0.0) == 0.0);
        for (p, amp) in [(0.1, 7.0), (0.5, -5.0), (0.93, 2.0)] {
            s.plucks.clear();
            s.pluck(10.0, p, amp);
            let mut last = [0.0; 21];
            for k in 0..=(LONG * 240.0) as usize {
                let t = 10.0 + k as f64 / 240.0;
                for (i, l) in last.iter_mut().enumerate() {
                    let y = s.at(i as f32 / 20.0, t);
                    assert!(y.abs() <= amp.abs() * 1.02, "{y} is more than it was pulled");
                    assert!((y - *l).abs() < amp.abs() * 0.2, "a jump at {i} {k}: {l} to {y}");
                    *l = y;
                }
                assert!(last[0].abs() < 1e-3 && last[20].abs() < 1e-3, "the ends are fixed");
            }
            assert!(!s.moves(10.0 + LONG as f64) && s.at(0.4, 10.0 + LONG as f64) == 0.0);
        }
    }

    #[test]
    fn many_plucks_do_not_pile_up() {
        let mut s = Cord::default();
        for i in 0..200 {
            s.pluck(i as f64 * 0.02, 0.5, 2.0);
        }
        assert!(s.plucks.len() <= 6);
        assert!((0..=20).all(|i| s.at(i as f32 / 20.0, 4.0).abs() <= 12.0));
    }

    #[test]
    fn the_light_is_brightest_at_the_sun_and_ends_at_the_level() {
        let sum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        for side in [-1.0, -0.3, 0.4, 1.0] {
            let mut l = Lie::of(Rim { c: Color32::from_rgb(255, 184, 120), a: 0.8, side });
            let most = (0..=100).max_by_key(|i| sum(l.colour(*i as f32 / 100.0))).unwrap() as f32 / 100.0;
            assert!((most - l.at).abs() < 0.04, "{most} for {}", l.at);
            (l.level, l.at) = (1.0, 0.5);
            assert!(sum(l.colour(0.45)) > 4 * sum(l.colour(0.55)), "a level can be read");
        }
    }
}
