//! Motion that can be interrupted. A spring keeps its speed when its goal
//! changes half way, so nothing stops dead or jumps.

use crate::config::Config;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

/// 0 follow Windows, 1 always, 2 never
static LEVEL: AtomicU8 = AtomicU8::new(0);

pub fn configure(cfg: &Config) {
    LEVEL.store(match cfg.animations.as_str() { "on" => 1, "off" => 2, _ => 0 }, Ordering::Relaxed);
}
/// Small motion: Dock, Notch and panels. Off only when the user says so.
pub fn small() -> bool {
    LEVEL.load(Ordering::Relaxed) != 2
}
/// Full-screen effects: slide, genie, closing windows. These follow Windows' own switch.
pub fn big() -> bool {
    match LEVEL.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => crate::platform::animations_enabled(),
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Spring {
    pub x: f32,
    /// units per second
    pub v: f32,
}
impl Spring {
    pub fn at(x: f32) -> Self {
        Self { x, v: 0.0 }
    }
    /// Move towards `goal` for `dt` seconds. `response` is the time of one swing;
    /// damping 1 never passes the goal, less gives a small bounce. The exact
    /// solution, so the path is the same at 30, 60 or 144 pictures a second.
    pub fn to(&mut self, goal: f32, response: f32, damping: f32, dt: f32) {
        if !small() {
            *self = Self::at(goal);
            return;
        }
        let w = std::f32::consts::TAU / response.max(0.01);
        let (y, v) = (self.x - goal, self.v);
        let e = (-damping * w * dt).exp();
        if damping >= 1.0 {
            let k = v + w * y;
            self.x = goal + (y + k * dt) * e;
            self.v = (v - w * k * dt) * e;
        } else {
            let d = w * (1.0 - damping * damping).sqrt();
            let b = (v + damping * w * y) / d;
            let (s, c) = (d * dt).sin_cos();
            let p = (y * c + b * s) * e;
            self.x = goal + p;
            self.v = -damping * w * p + e * d * (b * c - y * s);
        }
        if (self.x - goal).abs() < 0.0008 && self.v.abs() < 0.02 {
            *self = Self::at(goal);
        }
    }
    pub fn still(&self, goal: f32) -> bool {
        self.x == goal && self.v == 0.0
    }
}

/// Seconds since the last picture. After a rest the first step is one frame, not
/// the whole rest; a late picture slows the motion a little instead of making it jump.
pub fn step(last: &mut f64, now: f64) -> f32 {
    let d = (now - *last) as f32;
    *last = now;
    if !(0.0..0.1).contains(&d) { 1.0 / 60.0 } else { d.min(0.034) }
}

/// A spring kept by egui under `id`. `jump` puts it on the goal at once.
pub fn value(ctx: &egui::Context, id: egui::Id, goal: f32, response: f32, damping: f32, jump: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let (mut s, mut last) = ctx.data(|d| d.get_temp::<(Spring, f64)>(id)).unwrap_or((Spring::at(goal), now));
    if jump {
        s = Spring::at(goal);
    }
    // scaled so that pixels settle as finely as shares do
    let dt = step(&mut last, now);
    if !s.still(goal) {
        s.to(goal, response, damping, dt);
        if (s.x - goal).abs() < 0.02 && s.v.abs() < 2.0 {
            s = Spring::at(goal);
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, (s, last)));
    if !s.still(goal) {
        ctx.request_repaint();
    }
    s.x
}

/// While an overlay fades out: how much of it is left. 1 = it is not leaving.
static LEAVE: AtomicU32 = AtomicU32::new(0x3F80_0000);
pub const LEAVE_S: f32 = 0.15;
pub fn set_leave(a: f32) {
    LEAVE.store(a.to_bits(), Ordering::Relaxed);
}
/// How far an overlay has come in, `age` seconds after it was opened. One that is
/// closed half way goes back from where it was.
pub fn enter(age: f32, seconds: f32) -> f32 {
    if small() { crate::theme::ease_out(age / seconds) * f32::from_bits(LEAVE.load(Ordering::Relaxed)) } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut Spring, goal: f32, damping: f32, fps: f32, secs: f32) -> f32 {
        let mut top = f32::MIN;
        for _ in 0..(secs * fps).round() as usize {
            s.to(goal, 0.3, damping, 1.0 / fps);
            top = top.max(s.x);
        }
        top
    }

    #[test]
    fn same_path_at_any_frame_rate() {
        for d in [1.0, 0.75] {
            let (mut a, mut b) = (Spring::at(0.0), Spring::at(0.0));
            run(&mut a, 1.0, d, 30.0, 0.1);
            run(&mut b, 1.0, d, 240.0, 0.1);
            assert!((a.x - b.x).abs() < 0.002 && (a.v - b.v).abs() < 0.03, "{a:?} {b:?}");
        }
    }

    #[test]
    fn settles_and_bounces_only_when_asked() {
        let mut a = Spring::at(0.0);
        assert!(run(&mut a, 1.0, 1.0, 60.0, 0.6) <= 1.0001);
        assert!(a.still(1.0));
        let mut b = Spring::at(0.0);
        let top = run(&mut b, 1.0, 0.75, 60.0, 0.8);
        assert!(top > 1.01 && top < 1.06, "{top}");
        assert!(b.still(1.0));
    }

    #[test]
    fn turning_half_way_keeps_the_speed() {
        let mut s = Spring::at(0.0);
        run(&mut s, 1.0, 1.0, 60.0, 0.08);
        let (x, v) = (s.x, s.v);
        s.to(0.0, 0.3, 1.0, 0.001);
        assert!((s.v - v).abs() < v * 0.1 && s.x > x, "it must swing round, not stop: {v} -> {}", s.v);
    }
}
