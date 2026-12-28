//! Snapping a window moves the real window, on the same spring as everything
//! else. A second snap on the way only changes the goal. This is for windows that
//! keep their size or stand on another monitor; the rest is `fx::travel`.

use crate::motion::{self, Feel, Spring};
use crate::platform::{self as p, Rect};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

struct Move {
    /// left, top, right, bottom in screen pixels
    side: [Spring; 4],
    goal: [f32; 4],
}
static MOVES: Mutex<Option<HashMap<isize, Move>>> = Mutex::new(None);

pub fn four(r: Rect) -> [f32; 4] {
    [r.l, r.t, r.r, r.b].map(|v| v as f32)
}
fn rect(v: [f32; 4]) -> Rect {
    let [l, t, r, b] = v.map(|v| v.round() as i32);
    Rect { l, t, r, b }
}

/// Is it on its way, resized step by step?
pub fn busy(w: isize) -> bool {
    MOVES.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(&w))
}

/// Where a window stands, or will stand once it has arrived.
pub fn frame(w: isize) -> Rect {
    MOVES.lock().unwrap().as_ref().and_then(|m| m.get(&w)).map(|m| rect(m.goal)).unwrap_or_else(|| p::frame_rect(w))
}

pub fn to(w: isize, goal: Rect) {
    let on_screen = p::is_visible(w) && !p::is_minimized(w);
    if !motion::big() || !on_screen || !p::answers(w) {
        return p::place_frame(w, goal);
    }
    let from = p::frame_rect(w);
    let mut g = MOVES.lock().unwrap();
    let idle = g.is_none();
    let m = g.get_or_insert_with(HashMap::new);
    match m.get_mut(&w) {
        Some(x) => x.goal = four(goal),
        None => {
            if p::is_maximized(w) {
                p::no_transitions(w, true);
                p::place_frame(w, from); // out of "maximised", but still where it was
                p::no_transitions(w, false);
            }
            m.insert(w, Move { side: four(from).map(Spring::at), goal: four(goal) });
        }
    }
    drop(g);
    if idle {
        std::thread::spawn(run);
    }
}

fn run() {
    let mut last = Instant::now();
    loop {
        p::next_frame();
        // real time: an app that draws slowly gets fewer steps, not a slower move
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let mut g = MOVES.lock().unwrap();
        let Some(m) = g.as_mut() else { return };
        let mut now = vec![];
        m.retain(|&w, x| {
            for (s, g) in x.side.iter_mut().zip(x.goal) {
                s.go(g, Feel::Normal, dt);
                if (s.x - g).abs() < 0.5 {
                    *s = Spring::at(g);
                }
            }
            // a hand on the mouse wins; so does the end
            let done = x.side.iter().zip(x.goal).all(|(s, g)| s.x == g) || p::key_down(1) || !motion::big();
            now.push((w, if done { rect(x.goal) } else { rect(x.side.map(|s| s.x)) }));
            !done && p::is_window(w) && !p::is_minimized(w)
        });
        let end = m.is_empty();
        if end {
            *g = None;
        }
        drop(g);
        for (w, r) in now {
            if p::is_window(w) && !p::is_minimized(w) {
                p::place_frame(w, r);
            }
        }
        if end {
            return;
        }
    }
}
