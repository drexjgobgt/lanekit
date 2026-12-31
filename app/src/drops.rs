//! What is dragged over the Dock. Files that are dropped on an icon are opened with that app;
//! held there for a moment, the window of the app comes to the front, so that anything can be
//! dropped inside it.

use crate::dock::{Item, Kind};
use crate::platform as p;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Something is dragged from one app to another right now.
struct Carry {
    /// the thread that does it
    from: u32,
    /// the window that was in front when it began
    front: isize,
    /// a window was brought up for it
    raised: isize,
}
static CARRY: Mutex<Option<Carry>> = Mutex::new(None);
static ON: AtomicBool = AtomicBool::new(false);
/// How long something is held on an icon, or on the picture of a window, before that window comes.
pub const HOLD: f64 = 0.5;

pub fn carrying() -> bool {
    ON.load(Ordering::Relaxed)
}
/// The window that was brought up during this drag, for the tests.
pub fn raised() -> isize {
    CARRY.lock().unwrap().as_ref().map_or(0, |c| c.raised)
}
/// Look whether something is being dragged. Costs nothing while the button is up.
pub fn watch((x, y): (i32, i32)) {
    static PRESSED: Mutex<Option<[u32; 2]>> = Mutex::new(None);
    let down = p::key_down(1);
    let mut from = PRESSED.lock().unwrap();
    if !down {
        *from = None;
    } else if from.is_none() {
        *from = Some(p::threads_at(x, y));
    }
    let mut c = CARRY.lock().unwrap();
    let on = down && match c.as_ref() {
        Some(c) => p::carries(c.from) != 0,
        None => match from.and_then(|f| f.into_iter().find(|t| p::carries(*t) != 0)) {
            Some(from) => {
                *c = Some(Carry { from, front: p::foreground(), raised: 0 });
                true
            }
            None => false,
        },
    };
    let over = if on { None } else { c.take() };
    drop(c);
    if ON.swap(on, Ordering::Relaxed) != on {
        crate::pulse::repaint(crate::DOCK_ID);
    }
    // given up with Esc, the button is still down: what was in front comes back
    if let Some(c) = over.filter(|c| down && c.raised != 0 && p::foreground() == c.raised && p::is_window(c.front)) {
        std::thread::spawn(move || p::activate(c.front));
    }
}
/// Esc while a window was brought up, or for something from the shelf, which never has the
/// keyboard: the app that carries never hears of it. It is told. True when the key was meant for it.
pub fn give_up() -> bool {
    let from = if carrying() { CARRY.lock().unwrap().as_ref().filter(|c| c.raised != 0 || crate::ole::ours()).map(|c| c.from) } else { None };
    let w = from.map_or(0, p::carries);
    if w != 0 {
        p::say_esc(w);
    }
    w != 0
}
/// Bring a window to the front without a word to the drag that goes on.
pub fn raise(w: &crate::wm::Win, here: usize) {
    if let Some(c) = CARRY.lock().unwrap().as_mut() {
        c.raised = w.hwnd;
    }
    let (h, away) = (w.hwnd, w.desktop != here);
    std::thread::spawn(move || if away { crate::wm::send(crate::wm::Action::Focus(h)) } else { p::activate(h) });
}

/// What will be done with files on this icon.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// a program, and what comes before the files
    Program(String, &'static str),
    /// a Store app
    App(String),
    /// show them in their folder
    Folder,
    Terminal,
    Bin,
}
pub fn target(i: &Item) -> Option<To> {
    let exe = |s: &str| std::path::Path::new(s).is_absolute().then(|| To::Program(s.to_string(), ""));
    match &i.kind {
        Kind::Trash => return Some(To::Bin),
        Kind::Pin(_) | Kind::Run => {}
        _ => return None,
    }
    match i.icon.as_str() {
        "@files" => Some(To::Folder),
        "@terminal" => Some(To::Terminal),
        "@browser" => Some(To::Program(p::browser(), "")),
        s if s.starts_with("window:") => i.wins.first().and_then(|w| exe(&p::exe_path(w.hwnd))),
        s if s.starts_with("shell:") => {
            let id = s.rsplit('\\').next().unwrap_or("");
            if id.contains('!') { Some(To::App(id.to_string())) } else { crate::icons::program_of(s).and_then(|f| exe(&f)) }
        }
        s if s.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("explorer.exe")) => Some(To::Folder),
        s => exe(&p::expand_env(s)),
    }
}
/// The files as one line of arguments. A path cannot hold a quote, but one that ends in a
/// backslash would take the closing quote with it.
pub fn line(files: &[PathBuf]) -> String {
    files.iter().map(|f| { let s = f.to_string_lossy(); let more = s.len() - s.trim_end_matches('\\').len(); format!("\"{s}{}\"", "\\".repeat(more)) }).collect::<Vec<_>>().join(" ")
}
/// Do it. False when the app does not take them.
pub fn open(to: &To, files: &[PathBuf]) -> bool {
    let Some(first) = files.first() else { return true };
    match to {
        To::Program(exe, before) => p::open(exe, format!("{before} {}", line(files)).trim()),
        To::App(id) => p::app_takes(id, files),
        To::Folder => p::open("explorer.exe", &if first.is_dir() { line(&files[..1]) } else { format!("/select,{}", line(&files[..1])) }),
        To::Terminal => {
            let dir = if first.is_dir() { first.clone() } else { first.parent().unwrap_or(first).to_path_buf() };
            p::open("wt.exe", &format!("-d {}", line(&[dir.clone()]))) || p::open("cmd.exe", &format!("/k cd /d {}", line(&[dir])))
        }
        To::Bin => p::recycle(files),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PinnedApp;

    fn item(kind: Kind, icon: &str) -> Item {
        Item { kind, name: "x".into(), icon: icon.into(), wins: vec![], split: false }
    }

    #[test]
    fn every_icon_knows_what_to_do_with_a_file() {
        let pin = |c: &str| item(Kind::Pin(PinnedApp { name: "x".into(), command: c.into() }), c);
        assert_eq!(target(&pin("@files")), Some(To::Folder));
        assert_eq!(target(&pin("@terminal")), Some(To::Terminal));
        assert_eq!(target(&pin(r"C:\Windows\explorer.exe")), Some(To::Folder));
        assert_eq!(target(&pin(r"%SystemRoot%\System32\notepad.exe")).map(|t| matches!(t, To::Program(f, _) if f.to_lowercase().ends_with("system32\\notepad.exe"))), Some(true));
        assert_eq!(target(&pin(r"shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App")), Some(To::App("Microsoft.Paint_8wekyb3d8bbwe!App".into())));
        assert_eq!(target(&item(Kind::Trash, "")), Some(To::Bin));
        for k in [Kind::Launcher, Kind::Tray, Kind::Settings] {
            assert_eq!(target(&item(k, "@settings")), None);
        }
    }

    #[test]
    fn paths_stay_whole() {
        let l = |v: &[&str]| line(&v.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(l(&[r"C:\a b\c.txt", r"D:\x.png"]), r#""C:\a b\c.txt" "D:\x.png""#);
        assert_eq!(l(&[r"D:\"]), r#""D:\\""#);
    }
}
