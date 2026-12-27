//! Crash guardian. A tiny second process waits for the shell to end. If the
//! shell did not clean up (killed, crashed), it puts the taskbar, the hidden
//! windows and Windows' own touchpad swipes back.

use crate::config::Config;
use crate::{platform as p, touchpad};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Default, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Recovery {
    pub hidden: Vec<isize>,
    /// The taskbar state before LaneKit hid it.
    pub taskbar: Option<u32>,
}

static STATE: Mutex<Option<Recovery>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    Config::dir().join("recovery.json")
}

/// Change what must be undone after a crash. Written to disk at once.
pub fn update(f: impl FnOnce(&mut Recovery)) {
    let mut g = STATE.lock().unwrap();
    let r = g.get_or_insert_with(Recovery::default);
    let before = r.clone();
    f(r);
    if *r != before {
        let _ = std::fs::create_dir_all(Config::dir());
        let _ = std::fs::write(path(), serde_json::to_string(r).unwrap_or_default());
    }
}

/// Undo everything a previous run left behind. Safe to call any time.
pub fn recover() -> usize {
    let Some(r) = std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str::<Recovery>(&s).ok()) else { return 0 };
    let mut n = 0;
    for w in r.hidden {
        if p::is_window(w) && !p::is_visible(w) {
            p::show_no_activate(w);
            n += 1;
        }
    }
    if let Some(s) = r.taskbar {
        p::taskbar_show(s);
        n += 1;
    }
    let _ = std::fs::remove_file(path());
    n
}

pub fn spawn() {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).args(["--guard", &std::process::id().to_string()]).creation_flags(0x0800_0000).spawn();
    }
}

/// Body of `lanekit --guard <pid>`.
pub fn run(pid: u32) {
    p::wait_for_process(pid);
    recover();
    touchpad::recover();
}
