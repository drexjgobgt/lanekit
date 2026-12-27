//! Alt+Tab and Win+Tab: the one place that decides what happens to their keys,
//! and a small diary of those keys so a mishap can be explained afterwards.
//! No Windows calls in the state machine, so every order of keys can be tested.

use crate::wm::Action;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TAB: u16 = 0x09;
pub const ESC: u16 = 0x1B;

/// The list comes on screen this long after the first Tab. A quick tap is over
/// before that and switches without a flash. See `bukti/alt-tab`.
pub const SHOW_AFTER: Duration = Duration::from_millis(90);

pub fn is_alt(vk: u16) -> bool {
    matches!(vk, 0x12 | 0xA4 | 0xA5)
}
pub fn is_win(vk: u16) -> bool {
    matches!(vk, 0x5B | 0x5C)
}

#[derive(Clone, Copy, Default)]
pub struct Mods {
    pub alt: bool,
    pub win: bool,
    pub shift: bool,
}

/// What the keys mean right now.
#[derive(Default, Debug, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    Idle,
    /// Alt is down and the list is ours until Alt goes up or Esc is pressed
    List,
}

#[derive(Default)]
pub struct Flow {
    phase: Phase,
    /// Tab or Esc went down and we kept it: its repeats and its release are ours too
    tab: bool,
    esc: bool,
}

/// Keep the key from everyone else, and what LaneKit does for it.
#[derive(Debug, PartialEq)]
pub struct Verdict {
    pub keep: bool,
    pub act: Option<Action>,
}
const PASS: Verdict = Verdict { keep: false, act: None };
const EAT: Verdict = Verdict { keep: true, act: None };
fn does(a: Action) -> Verdict {
    Verdict { keep: true, act: Some(a) }
}

impl Flow {
    pub fn listing(&self) -> bool {
        self.phase == Phase::List
    }
    /// `on`: shortcuts are not paused. `mission`: Win+Tab belongs to Mission Control.
    pub fn key(&mut self, vk: u16, down: bool, m: Mods, on: bool, mission: bool) -> Verdict {
        let on = on || self.listing(); // a pause never cuts a switch in half
        match (vk, down) {
            (TAB, false) => Verdict { keep: std::mem::take(&mut self.tab), act: None },
            (ESC, false) => Verdict { keep: std::mem::take(&mut self.esc), act: None },
            (TAB, true) if on && m.win => {
                if !mission {
                    return PASS;
                }
                if std::mem::replace(&mut self.tab, true) {
                    return EAT; // still the same press
                }
                self.phase = Phase::Idle; // a list that was open makes way
                does(Action::MissionControl)
            }
            (TAB, true) if on && m.alt => {
                self.phase = Phase::List;
                self.tab = true;
                does(Action::SwitchStep(if m.shift { -1 } else { 1 }))
            }
            (0x25 | 0x26, true) if self.listing() => does(Action::SwitchStep(-1)),
            (0x27 | 0x28, true) if self.listing() => does(Action::SwitchStep(1)),
            (ESC, true) if self.listing() => {
                self.phase = Phase::Idle;
                self.esc = true;
                does(Action::SwitchCancel)
            }
            (ESC, true) if self.esc => EAT,
            (_, false) if is_alt(vk) => Verdict { keep: false, act: self.alt_is_up() },
            _ => PASS,
        }
    }
    /// Alt went up, or it turned out to be up without anyone telling us.
    pub fn alt_is_up(&mut self) -> Option<Action> {
        (std::mem::take(&mut self.phase) == Phase::List).then_some(Action::SwitchCommit)
    }
}

// ------------------------------------------------------------------- diary

/// Only Alt, Win, Tab, Shift, Esc and the arrows, and only around a shortcut.
/// Never other keys, never a window title. It lives in memory, 160 lines long.
struct Line {
    at: Instant,
    what: String,
}
static DIARY: Mutex<VecDeque<Line>> = Mutex::new(VecDeque::new());

pub fn note(what: impl Into<String>) {
    let mut d = DIARY.lock().unwrap_or_else(|e| e.into_inner());
    if d.len() >= 160 {
        d.pop_front();
    }
    d.push_back(Line { at: Instant::now(), what: what.into() });
}
pub fn note_key(vk: u16, down: bool, v: &Verdict, late_ms: u32, took: Duration) {
    let name = match vk {
        TAB => "Tab",
        ESC => "Esc",
        0x10 | 0xA0 | 0xA1 => "Shift",
        0x25..=0x28 => "Arrow",
        v if is_alt(v) => "Alt",
        v if is_win(v) => "Win",
        _ => return,
    };
    note(format!("{name} {} {} late {late_ms} ms, took {} us{}", if down { "down" } else { "up" }, if v.keep { "kept" } else { "passed" }, took.as_micros(), v.act.map(|a| format!(" -> {a:?}")).unwrap_or_default()));
}
pub fn diary() -> Vec<String> {
    let d = DIARY.lock().unwrap_or_else(|e| e.into_inner());
    let Some(end) = d.back().map(|l| l.at) else { return vec![] };
    d.iter().map(|l| format!("-{:.1} ms {}", (end - l.at).as_secs_f64() * 1000.0, l.what)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALT: u16 = 0xA4;
    const WIN: u16 = 0x5B;
    const SHIFT: u16 = 0xA0;

    /// A keyboard, plus what the screen would do with the answers.
    #[derive(Default)]
    struct Desk {
        flow: Flow,
        down: std::collections::BTreeSet<u16>,
        list: bool,
        commits: u32,
        leaked: Vec<u16>,
    }
    impl Desk {
        fn key(&mut self, vk: u16, down: bool) {
            let has = |k| self.down.contains(&k);
            let m = Mods { alt: has(ALT), win: has(WIN), shift: has(SHIFT) };
            let v = self.flow.key(vk, down, m, true, true);
            if down { self.down.insert(vk) } else { self.down.remove(&vk) };
            if vk == TAB && down && (m.alt || m.win) && !v.keep {
                self.leaked.push(vk);
            }
            self.show(v.act);
        }
        fn show(&mut self, a: Option<Action>) {
            match a {
                Some(Action::SwitchStep(_)) => self.list = true,
                Some(Action::SwitchCommit) => { assert!(self.list, "commit without a list"); self.list = false; self.commits += 1 }
                Some(Action::SwitchCancel | Action::MissionControl) => self.list = false,
                _ => {}
            }
        }
    }

    #[test]
    fn tap_hold_and_cancel() {
        let mut d = Desk::default();
        for (k, on) in [(ALT, true), (TAB, true), (TAB, false), (ALT, false)] { d.key(k, on) }
        assert_eq!((d.commits, d.list), (1, false));
        for (k, on) in [(ALT, true), (TAB, true), (TAB, false), (ESC, true), (ESC, true), (ESC, false), (ALT, false)] { d.key(k, on) }
        assert_eq!((d.commits, d.list), (1, false));
        assert!(!d.flow.key(ESC, true, Mods::default(), true, true).keep, "a later Esc belongs to the app");
    }

    #[test]
    fn holding_win_tab_opens_once() {
        let (mut f, m) = (Flow::default(), Mods { win: true, ..Default::default() });
        assert_eq!(f.key(TAB, true, m, true, true), does(Action::MissionControl));
        for _ in 0..20 { assert_eq!(f.key(TAB, true, m, true, true), EAT) }
        assert_eq!(f.key(TAB, false, m, true, true), EAT);
        assert_eq!(f.key(TAB, true, m, true, true), does(Action::MissionControl));
    }

    #[test]
    fn pause_and_rebound_mission() {
        let (alt, win) = (Mods { alt: true, ..Default::default() }, Mods { win: true, ..Default::default() });
        let mut f = Flow::default();
        assert_eq!(f.key(TAB, true, alt, false, true), PASS); // a game: Windows does it
        assert_eq!(f.key(TAB, true, win, true, false), PASS); // Mission Control has another key
        f.key(TAB, true, alt, true, true);
        assert_eq!(f.key(ALT, false, alt, false, true).act, Some(Action::SwitchCommit)); // paused half way
    }

    #[test]
    fn a_million_random_keys_never_leak_or_stick() {
        let mut d = Desk::default();
        let mut r = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..1_000_000 {
            r ^= r << 13; r ^= r >> 7; r ^= r << 17;
            let k = [ALT, WIN, TAB, TAB, SHIFT, ESC, 0x25, 0x27, 0xA2][(r >> 20) as usize % 9];
            d.key(k, r >> 40 & 1 == 0);
            assert!(d.leaked.is_empty());
            assert_eq!(d.list, d.flow.listing(), "the screen and the keys disagree");
            if !d.down.contains(&ALT) && d.list {
                let a = d.flow.alt_is_up(); // the watchdog
                d.show(a);
            }
        }
        d.key(ALT, false);
        assert!(!d.list && d.commits > 1000);
    }
}
