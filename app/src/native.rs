//! Windows opens its own Task View or Start although LaneKit has one of its own.
//! That happens where LaneKit hears no keys and no touchpad (a window that runs as
//! administrator is in front), where the keyboard hook was late, and where a touchpad
//! swipe also reached Windows. Then LaneKit's own view takes the place, without
//! touching Explorer: the native one closes by itself once it is no longer in front.

use crate::config::Config;
use crate::hotkeys;
use crate::platform as p;
use crate::shared::{self, Ov};
use crate::wm::{self, Action, UiEvent};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TASKS: &str = "XamlExplorerHostIslandWindow";
const START: &str = "Windows.UI.Core.CoreWindow";

/// The app window that was in front before a native view.
static UNDER: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static SOLO: Mutex<Option<Instant>> = Mutex::new(None);
static WANTED: Mutex<Option<Instant>> = Mutex::new(None);

fn lately(m: &Mutex<Option<Instant>>, ms: u64) -> bool {
    m.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(ms))
}
/// LaneKit heard the Win key on its own and answers it.
pub fn solo_heard() {
    *SOLO.lock().unwrap() = Some(Instant::now());
}
/// A shortcut was left to Windows on purpose: what it opens stays.
pub fn left_to_windows() {
    *WANTED.lock().unwrap() = Some(Instant::now());
}

fn passing(class: &str) -> bool {
    matches!(class, TASKS | START | "ForegroundStaging")
}
/// Is a native view (or its short-lived helper window) in front, or being seen off?
pub fn in_front() -> bool {
    if BUSY.load(Ordering::SeqCst) {
        return true;
    }
    let f = p::foreground();
    f == 0 || passing(&p::class_name(f))
}
/// The window to come back to: never a native view.
pub fn under(front: isize) -> isize {
    if front != 0 && passing(&p::class_name(front)) {
        let u = UNDER.load(Ordering::Relaxed);
        if p::is_window(u) { u } else { 0 }
    } else {
        front
    }
}

/// Another window came to the front. Called on the hooks thread, so it is brief.
pub fn front_changed(w: isize) {
    let class = p::class_name(w);
    if !passing(&class) {
        UNDER.store(w, Ordering::Relaxed);
    } else if class != "ForegroundStaging" && !BUSY.swap(true, Ordering::SeqCst) {
        std::thread::spawn(move || {
            stand_in(w, class == TASKS);
            BUSY.store(false, Ordering::SeqCst);
        });
    }
}

/// Does LaneKit have something of its own for this view?
fn ours(tasks: bool, c: &Config) -> bool {
    if tasks {
        (c.shortcuts_enabled && hotkeys::parse(&hotkeys::key_of(c, "mission")) == hotkeys::parse("Win+Tab"))
            || (c.touchpad_enabled && c.vertical_mission_control && c.auto_takeover_windows_gestures)
    } else {
        c.shortcuts_enabled && c.solo_win != "windows"
    }
}

fn stand_in(w: isize, tasks: bool) {
    let (cfg, paused) = {
        let s = shared::get();
        (s.cfg.clone(), s.paused)
    };
    if paused || !ours(tasks, &cfg) || lately(&WANTED, 1500) || p::key_down(0x12) || p::key_down(0x11) {
        return;
    }
    let (x, y) = p::cursor_pos();
    if p::class_name(p::root_at(x, y)).ends_with("TrayWnd") {
        return; // clicked on the taskbar: that is what the person wants
    }
    if tasks {
        if !p::is_task_view(&p::title(w)) {
            return; // the native Alt+Tab list
        }
        crate::switch::note("Windows opened Task View -> Mission Control instead");
        if matches!(shared::get().ov, Some(Ov::Mission { .. })) {
            p::activate(crate::fx::OVERLAY.load(Ordering::Relaxed)); // both opened: ours stays
        } else {
            wm::push_ui(UiEvent::Act(Action::MissionOpen));
        }
    } else {
        let exe = p::exe_path(w).to_lowercase();
        if !exe.ends_with("\\searchhost.exe") && !exe.ends_with("\\startmenuexperiencehost.exe") {
            return;
        }
        crate::switch::note("Windows opened Start -> closed");
        if !lately(&SOLO, 900) {
            wm::push_ui(UiEvent::Act(Action::WinKey));
        }
    }
    // the Dock takes no focus, so Start would stay behind it
    leave(if tasks || cfg.solo_win == "app_grid" { 140 } else { 0 });
}

fn native(class: &str) -> bool {
    class == TASKS || class == START
}

/// See a native view off: ours goes in front of it, and one that comes back all the
/// same gets an Esc after `ms`. This only ends once it has stayed away for a while.
fn leave(ms: u64) {
    let t = Instant::now();
    let (mut away, mut esc) = (Instant::now(), None::<Instant>);
    let mut was = true;
    while t.elapsed() < Duration::from_millis(ms + 1200) && away.elapsed() < Duration::from_millis(300) {
        std::thread::sleep(Duration::from_millis(15));
        let f = p::foreground();
        if native(&p::class_name(f)) {
            (away, was) = (Instant::now(), true);
            if t.elapsed() >= Duration::from_millis(ms) && esc.is_none_or(|e| e.elapsed() > Duration::from_millis(300)) {
                crate::switch::note("native view -> Esc");
                p::send_keys(&[(0x1B, false), (0x1B, true)]);
                esc = Some(Instant::now());
            }
        } else if std::mem::take(&mut was) && esc.is_some() {
            // the front may have gone to the app below instead of back to ours
            let me = crate::fx::OVERLAY.load(Ordering::Relaxed);
            if f != me && crate::fx::placed() && shared::get().ov.is_some_and(|o| o != Ov::Switcher) {
                p::activate(me);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_replaces_what_lanekit_has_itself() {
        let c = Config::default();
        assert!(ours(true, &c) && ours(false, &c));
        assert!(!ours(false, &Config { solo_win: "windows".into(), ..c.clone() }));
        let mut other = Config { touchpad_enabled: false, ..c.clone() };
        other.keys.insert("mission".into(), "Alt+W".into());
        assert!(!ours(true, &other));
        assert!(!ours(false, &Config { shortcuts_enabled: false, ..c }));
    }
}
