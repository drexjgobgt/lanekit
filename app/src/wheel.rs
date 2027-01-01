//! Steps out of a wheel. A mouse sends one whole notch at a time; two fingers on a touchpad send
//! a hundred small parts of one. Whatever moves in steps counts the parts together here.

use egui::{Context, Event, Id, Modifiers, MouseWheelUnit};

#[derive(Clone, Copy, Default)]
struct Turn {
    kept: f32,
    last: f64,
}
impl Turn {
    /// `d` notches at the time `t`; every `each` of them is a step.
    fn add(&mut self, d: f32, each: f32, t: f64) -> i32 {
        // another way, or after a rest, it begins anew
        if self.kept * d < 0.0 || t - self.last > 0.4 {
            self.kept = 0.0;
        }
        (self.kept, self.last) = (self.kept + d, t);
        // 0.1 ten times is not quite one
        let n = ((self.kept.abs() + 1e-3) / each).floor() * self.kept.signum();
        self.kept -= n * each;
        n as i32
    }
}

/// Steps since the last picture, up is more than nothing. `each`: how much of a notch is one step.
/// `both`: to the side counts too, for a row.
pub fn steps(ctx: &Context, id: &str, each: f32, both: bool) -> i32 {
    let (d, t) = ctx.input(|i| {
        let d = i.events.iter().map(|e| match e {
            Event::MouseWheel { unit, delta, modifiers } if *modifiers != Modifiers::CTRL => (delta.y + if both { delta.x } else { 0.0 }) / if *unit == MouseWheelUnit::Point { 40.0 } else { 1.0 },
            _ => 0.0,
        }).sum::<f32>();
        (d, i.time)
    });
    if d == 0.0 {
        return 0;
    }
    ctx.data_mut(|m| m.get_temp_mut_or_default::<Turn>(Id::new(("wheel", id))).add(d, each, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_fingers_turn_as_far_as_a_wheel() {
        let mut m = Turn::default();
        assert_eq!([1.0, 1.0, -1.0, 3.0].map(|d| m.add(d, 1.0, 1.0)), [1, 1, -1, 3], "a mouse: one notch, one step, at once");
        for parts in [10, 24, 40, 120] {
            let mut p = Turn::default();
            let n: i32 = (0..parts * 3).map(|k| p.add(1.0 / parts as f32, 1.0, k as f64 * 0.008)).sum();
            assert_eq!(n, 3, "{parts} parts");
        }
        let mut v = Turn::default();
        assert_eq!(v.add(1.0, 0.25, 0.0), 4, "a slider: a notch is four");
        let mut r = Turn::default();
        assert_eq!((r.add(0.9, 1.0, 0.0), r.add(-0.2, 1.0, 0.01), r.add(-0.8, 1.0, 0.02)), (0, 0, -1), "back is felt at once");
        assert_eq!((r.add(0.9, 1.0, 1.0), r.add(0.2, 1.0, 3.0)), (0, 0), "an old rest does not count");
    }

    #[test]
    fn events_of_a_touchpad_reach_it() {
        let ctx = Context::default();
        let mut all = 0;
        for k in 0..60 {
            let e = Event::MouseWheel { unit: MouseWheelUnit::Line, delta: egui::vec2(0.0, 0.05), modifiers: Modifiers::NONE };
            let _ = ctx.run(egui::RawInput { time: Some(k as f64 * 0.016), events: vec![e], ..Default::default() }, |c| all += steps(c, "t", 1.0, false));
        }
        assert_eq!(all, 3, "60 events are 3 notches, they used to be 60 steps");
    }
}
