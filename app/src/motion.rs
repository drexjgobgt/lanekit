//! Motion that can be interrupted. A spring keeps its speed when its goal
//! changes half way, so nothing stops dead or jumps. Everything that moves in
//! LaneKit uses one of four springs; only the Dock is allowed to bounce.

use crate::config::Config;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

/// 0 follow Windows, 1 always, 2 never
static LEVEL: AtomicU8 = AtomicU8::new(0);
/// The user's speed setting, as a factor on every length.
static PACE: AtomicU32 = AtomicU32::new(0x3F80_0000);

/// The whole family.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feel {
    /// follows a key that is pressed again and again: the marker in Alt+Tab
    Key,
    /// answers a key or the pointer: lists, markers, switches
    Quick,
    /// something comes, goes, or changes size
    Normal,
    /// crosses the screen: desktops, windows, wallpaper
    Big,
}
impl Feel {
    /// Seconds of one swing; 95 % of the way takes three quarters of it.
    pub fn response(self) -> f32 {
        let s: f32 = match self { Feel::Key => 0.11, Feel::Quick => 0.18, Feel::Normal => 0.28, Feel::Big => 0.44 };
        s * f32::from_bits(PACE.load(Ordering::Relaxed))
    }
}

pub fn configure(cfg: &Config) {
    LEVEL.store(match cfg.animations.as_str() { "on" => 1, "off" => 2, _ => 0 }, Ordering::Relaxed);
    PACE.store(cfg.motion().to_bits(), Ordering::Relaxed);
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
    pub fn go(&mut self, goal: f32, feel: Feel, dt: f32) {
        self.to(goal, feel.response(), 1.0, dt);
    }
    /// The Dock comes in with a small bounce.
    pub fn hop(&mut self, goal: f32, dt: f32) {
        self.to(goal, Feel::Normal.response() * 1.15, 0.78, dt);
    }
    /// `go` for a picture that covers the screen: it aims a hair past the goal
    /// and stops on it, because the last thousandth of a spring takes as long as
    /// the rest and the real screen should come back. `from` is where the move began.
    pub fn land(&mut self, goal: f32, from: f32, feel: Feel, dt: f32) {
        self.land_past(goal, from, 0.008, feel, dt);
    }
    /// `past`: how far beyond the goal it aims, as a share of the way.
    pub fn land_past(&mut self, goal: f32, from: f32, past: f32, feel: Feel, dt: f32) {
        let way = goal - from;
        self.go(goal + way * past, feel, dt);
        if !small() || way == 0.0 && self.x == goal || way != 0.0 && (self.x - goal) * way.signum() >= 0.0 && self.v * way >= 0.0 {
            *self = Self::at(goal);
        }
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

/// One refresh of the screen, in seconds.
static TICK: AtomicU32 = AtomicU32::new(0x3C88_8889); // 1/60
pub fn set_tick(s: f32) {
    TICK.store(s.to_bits(), Ordering::Relaxed);
}
/// The time a picture stands for: whole refreshes after the one before it. After a
/// rest, or when it has run more than a refresh and a half ahead, the real time.
pub fn on_tick(last: Option<f64>, now: f64, one: f64) -> f64 {
    match last {
        Some(l) if (-0.1..0.1).contains(&(now - l)) => {
            let t = l + ((now - l) / one).round().max(1.0) * one;
            if t - now > 1.5 * one { now } else { t }
        }
        _ => now,
    }
}

/// Seconds since the last picture. After a rest the first step is one frame, not
/// the whole rest; a late picture slows the motion a little instead of making it jump.
pub fn step(last: &mut f64, now: f64) -> f32 {
    let d = (now - *last) as f32;
    *last = now;
    if !(0.0..0.1).contains(&d) { f32::from_bits(TICK.load(Ordering::Relaxed)) } else { d.min(0.034) }
}

/// A spring kept by egui under `id`. `jump` puts it on the goal at once.
pub fn value(ctx: &egui::Context, id: egui::Id, goal: f32, feel: Feel, jump: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let (mut s, mut last) = ctx.data(|d| d.get_temp::<(Spring, f64)>(id)).unwrap_or((Spring::at(goal), now));
    if jump {
        s = Spring::at(goal);
    }
    // scaled so that pixels settle as finely as shares do
    let dt = step(&mut last, now);
    if !s.still(goal) {
        s.go(goal, feel, dt);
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

/// How far the open overlay has come in, 0 to 1. One spring for both ways, so an
/// overlay that is closed half way turns round where it is.
static ENTER: AtomicU32 = AtomicU32::new(0x3F80_0000);
pub fn set_enter(a: f32) {
    ENTER.store(a.to_bits(), Ordering::Relaxed);
}
/// A film is one real move, in and out, painted at an exact 60 pictures a second.
pub fn film(s: &mut Spring, frame: usize, frames: usize, feel: Option<Feel>) {
    let goal = (frame >= 6 && frame < frames * 6 / 10) as u8 as f32;
    match feel {
        Some(f) => s.go(goal, f, 1.0 / 60.0),
        None if goal == 1.0 => s.hop(1.0, 1.0 / 60.0),
        None => s.go(0.0, Feel::Normal, 1.0 / 60.0),
    }
    set_enter(s.x);
    FILM.store(s.x.to_bits(), Ordering::Relaxed);
}
static FILM: AtomicU32 = AtomicU32::new(0x3F80_0000);
/// How far the filmed move is; 1 when nothing is filmed.
pub fn filmed() -> f32 {
    f32::from_bits(FILM.load(Ordering::Relaxed))
}
pub fn enter() -> f32 {
    f32::from_bits(ENTER.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}
/// The same for part `i` of a panel: each one follows the last by a little.
pub fn nth(a: f32, i: usize) -> f32 {
    let late = (i as f32 * 0.045).min(0.36);
    ((a - late) / (1.0 - late)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_count_in_whole_refreshes() {
        let one = 1.0 / 60.0;
        // made at uneven moments, the first two almost together
        let made = [5.0, 5.0015, 5.0195, 5.036, 5.0525, 5.0695, 5.086];
        let mut last = None;
        let mut steps = vec![];
        for m in made {
            let t = on_tick(last, m, one);
            if let Some(l) = last { steps.push(t - l) }
            assert!((t - m).abs() < 1.5 * one);
            last = Some(t);
        }
        assert!(steps.iter().all(|s| (s - one).abs() < 1e-9), "{steps:?}");
        // a picture that came one refresh late counts for two, and a rest starts anew
        assert!((on_tick(Some(1.0), 1.034, one) - 1.0 - 2.0 * one).abs() < 1e-9);
        assert_eq!(on_tick(Some(1.0), 9.0, one), 9.0);
        // pictures made faster than the screen shows them never run away from the clock
        let mut l = 0.0;
        for i in 1..500 {
            let now = i as f64 * 0.003;
            l = on_tick(Some(l), now, one);
            assert!(l - now <= 1.5 * one + 1e-9);
        }
    }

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
    fn lands_on_the_goal_from_both_sides() {
        for (from, goal) in [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (2.0, 3.0)] {
            let mut s = Spring::at(from);
            let mut n = 0;
            while !s.still(goal) && n < 200 {
                s.land(goal, from, Feel::Big, 1.0 / 60.0);
                assert!((s.x - goal) * (goal - from) <= 0.0001, "never past the goal");
                n += 1;
            }
            assert!((15..36).contains(&n), "{from} -> {goal}: {n} frames");
        }
        // turned round half way: back to the start, first onwards for a moment
        let mut s = Spring::at(0.0);
        (0..6).for_each(|_| s.land(1.0, 0.0, Feel::Big, 1.0 / 60.0));
        let half = s;
        s.land(0.0, 1.0, Feel::Big, 1.0 / 60.0);
        assert!(s.v < half.v && s.v > 0.0, "{half:?} {s:?}");
        (0..60).for_each(|_| s.land(0.0, 1.0, Feel::Big, 1.0 / 60.0));
        assert!(s.still(0.0), "{s:?}");
    }

    #[test]
    fn parts_follow_each_other_and_all_arrive() {
        assert!(nth(0.5, 0) > nth(0.5, 1) && nth(0.5, 1) > nth(0.5, 5));
        assert!((0..40).all(|i| nth(1.0, i) == 1.0 && nth(0.0, i) == 0.0));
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
