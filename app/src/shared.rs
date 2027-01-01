//! State shared by the Dock, the Notch, the overlays and Settings.

use crate::config::Config;
use crate::icons::App;
use crate::platform as p;
use crate::sys::{Media, Radios};
use crate::wm::Win;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub cpu: u32,
    pub ram: u32,
    pub battery: Option<(u8, bool)>,
    pub online: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ov {
    Mission { grid: bool },
    Search,
    Run,
    Apps,
    Switcher,
    Cheat,
    Wall,
    Clip,
    Capture,
    Draw,
    Zoom,
    /// what is running, opened by the arrow in the Dock
    Tray,
}

#[derive(Clone, Debug)]
pub enum Hud {
    Badge(String),
    Desktop(usize, usize),
    Volume(u32, bool),
    /// a new notification
    Note(crate::notify::Note),
    /// the song that has just begun
    Song,
    /// the charger came or went
    Charge(u8, bool),
    /// a sign and a word: which speaker, or the microphone (true: in red)
    Sign(&'static str, String, bool),
}
impl Hud {
    /// How long it stays.
    pub fn time(&self) -> std::time::Duration {
        std::time::Duration::from_millis(match self { Hud::Note(_) => 4200, Hud::Song => 3000, Hud::Charge(..) => 2600, _ => 1500 })
    }
    /// Worth covering a film or a game for a moment: only what the user has just done.
    pub fn urgent(&self) -> bool {
        !matches!(self, Hud::Note(_) | Hud::Song | Hud::Charge(..))
    }
}

#[derive(Clone)]
pub enum ClipItem {
    Text(String),
    /// a small picture to show, the full one as PNG, and its fingerprint
    Image(Arc<egui::ColorImage>, Arc<Vec<u8>>, u64),
}
#[derive(Clone)]
pub struct ClipEntry {
    pub item: ClipItem,
    pub at: String,
    pub pinned: bool,
}

#[derive(Default)]
pub struct Bar {
    /// wanted on screen
    pub show: bool,
    /// pointer is over it
    pub hover: bool,
    /// the window that lies over its place
    pub by: isize,
    /// its rectangle at rest, in screen pixels
    pub rest: p::Rect,
    /// what must react to the pointer right now, in screen pixels
    pub live: p::Rect,
}

/// One stretch of work. Its clock is the timer; what the Notch would have said meanwhile waits.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    /// empty: no task was chosen
    pub task: String,
    /// notifications that have come since
    pub held: u32,
    /// it stands still with so much left, of so many seconds
    pub rest: Option<(std::time::Duration, u32)>,
}

pub struct Shared {
    pub cfg: Config,
    pub stats: Stats,
    pub wins: Vec<Win>,
    pub foreground: isize,
    pub apps: Arc<Vec<App>>,
    pub desktops: (usize, usize),
    pub hud: Option<(Hud, Instant)>,
    pub ov: Option<Ov>,
    pub ov_at: Instant,
    /// an overlay that was closed and is still fading out
    /// what, since when, and how old it was when it was closed
    pub leaving: Option<(Ov, Instant, f32)>,
    /// the window that has, or should have, the focus once no overlay is open
    pub front: isize,
    /// something is in the Recycle Bin
    pub trash: bool,
    pub query: String,
    pub sel: usize,
    /// window that had the focus before an overlay took it
    pub before: isize,
    pub switch: Vec<Win>,
    pub screen: Option<Arc<egui::ColorImage>>,
    pub dock: Bar,
    pub notch: Bar,
    pub summoned: Option<Instant>,
    pub panel: bool,
    pub panel_at: Instant,
    pub notes: Vec<crate::notify::Note>,
    pub notes_ok: bool,
    pub unseen: bool,
    pub volume: (u32, bool),
    pub brightness: Option<u32>,
    pub radios: Radios,
    pub ssid: String,
    /// 0 saver, 1 balanced, 2 performance
    pub power: Option<u8>,
    pub media: Option<Media>,
    /// the microphone apps listen to is muted, and so are all others; None = there is none
    pub mic: Option<(bool, bool)>,
    /// every speaker
    pub outs: Vec<crate::sound::Output>,
    /// the screen may not go dark
    pub awake: bool,
    /// warm colours, until LaneKit ends
    pub night: bool,
    /// when it rings, and how many seconds it was set to
    pub timer: Option<(Instant, u32)>,
    pub focus: Option<Focus>,
    /// Discord uses the microphone
    pub call: Option<crate::calls::Call>,
    pub clips: Vec<ClipEntry>,
    /// the shelf is open
    pub rack: Option<crate::rack::Open>,
    pub paused: bool,
    pub settings_open: bool,
    pub settings_focus: bool,
    pub logs: Vec<(char, String, String)>,
    pub quit: bool,
    pub usage: std::collections::HashMap<String, u32>,
}

static S: OnceLock<Mutex<Shared>> = OnceLock::new();
static OPEN: AtomicBool = AtomicBool::new(false);

pub fn init(cfg: Config) {
    let usage = std::fs::read_to_string(Config::dir().join("usage.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let _ = S.set(Mutex::new(Shared {
        cfg,
        stats: Stats::default(),
        wins: vec![],
        foreground: 0,
        apps: Arc::new(vec![]),
        desktops: (0, 4),
        hud: None,
        ov: None,
        ov_at: Instant::now(),
        leaving: None,
        front: 0,
        trash: false,
        query: String::new(),
        sel: 0,
        before: 0,
        switch: vec![],
        screen: None,
        dock: Bar::default(),
        notch: Bar { show: true, ..Bar::default() },
        summoned: None,
        panel: false,
        panel_at: Instant::now(),
        notes: vec![],
        notes_ok: true,
        unseen: false,
        volume: (0, false),
        brightness: None,
        radios: Radios::default(),
        ssid: String::new(),
        power: None,
        media: None,
        mic: None,
        outs: vec![],
        awake: false,
        night: false,
        timer: None,
        focus: None,
        call: None,
        clips: vec![],
        rack: None,
        paused: false,
        settings_open: false,
        settings_focus: false,
        logs: vec![],
        quit: false,
        usage,
    }));
}

/// Who took the lock last, so a freeze can be explained afterwards.
static HOLDER: Mutex<Option<&'static std::panic::Location<'static>>> = Mutex::new(None);

#[track_caller]
pub fn get() -> MutexGuard<'static, Shared> {
    let me = std::panic::Location::caller();
    let m = S.get().expect("shared state");
    let mut start: Option<Instant> = None;
    loop {
        match m.try_lock() {
            Ok(g) => {
                *HOLDER.lock().unwrap() = Some(me);
                return g;
            }
            Err(std::sync::TryLockError::Poisoned(e)) => return e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                let t = *start.get_or_insert_with(Instant::now);
                if t.elapsed().as_secs() >= 3 {
                    let h = *HOLDER.lock().unwrap();
                    let _ = std::fs::write(Config::dir().join("last-hang.txt"), format!("{me} waits for {h:?}"));
                    return m.lock().unwrap_or_else(|e| e.into_inner());
                }
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
        }
    }
}

pub fn overlay_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

pub fn log(kind: char, msg: impl Into<String>) {
    get().log(kind, msg.into());
}

impl Shared {
    pub fn begin_focus(&mut self, task: &str, minutes: u32) {
        self.focus = Some(Focus { task: task.into(), held: 0, rest: None });
        self.timer = Some((Instant::now() + std::time::Duration::from_secs(minutes as u64 * 60), minutes * 60));
    }
    /// Stand still, or go on.
    pub fn pause_focus(&mut self) {
        let Some(f) = self.focus.as_mut() else { return };
        match (f.rest.take(), self.timer) {
            (Some((left, all)), _) => self.timer = Some((Instant::now() + left, all)),
            (None, Some((end, all))) => (f.rest, self.timer) = (Some((end.saturating_duration_since(Instant::now()), all)), None),
            _ => {}
        }
    }
    /// The timer as it is shown: one that stands still too.
    pub fn clock(&self) -> Option<(Instant, u32)> {
        self.timer.or_else(|| self.focus.as_ref()?.rest.map(|r| (Instant::now() + r.0, r.1)))
    }
    pub fn log(&mut self, kind: char, msg: String) {
        self.logs.push((kind, chrono::Local::now().format("%H:%M:%S").to_string(), msg));
        if self.logs.len() > 400 {
            self.logs.remove(0);
        }
    }
    pub fn open(&mut self, o: Ov) {
        self.ov = Some(o);
        self.leaving = None;
        self.ov_at = Instant::now();
        self.query.clear();
        self.sel = 0;
        self.panel = false;
        self.rack = None;
        OPEN.store(true, Ordering::SeqCst);
        crate::touchpad::set_mission_open(matches!(o, Ov::Mission { .. }));
    }
    pub fn close(&mut self) {
        self.ov = None;
        self.screen = None;
        OPEN.store(false, Ordering::SeqCst);
        crate::touchpad::set_mission_open(false);
    }
    /// An overlay lies over the Dock and the Notch, so the pointer is not theirs.
    /// The list of running apps is the only one that leaves the Dock in use.
    pub fn covered(&self) -> bool {
        !matches!(self.ov, None | Some(Ov::Tray))
    }
    pub fn low_battery(&self) -> bool {
        matches!(self.stats.battery, Some((v, false)) if (v as u32) < self.cfg.low_battery_threshold)
    }
    pub fn used(&mut self, key: &str) {
        *self.usage.entry(key.to_string()).or_default() += 1;
        let text = serde_json::to_string(&self.usage).unwrap_or_default();
        std::thread::spawn(move || std::fs::write(Config::dir().join("usage.json"), text)); // nobody waits for the disk
    }
}

/// Pictures for checks and the README: made-up windows, and our own wallpaper.
pub static DEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn is_demo() -> bool {
    DEMO.load(std::sync::atomic::Ordering::Relaxed)
}

/// Close the overlay and give the focus back (unless something else takes it).
pub fn dismiss(refocus: bool) {
    close_overlay(refocus, true);
}
/// The same without the fade, when the screen behind it changes at once.
pub fn dismiss_now(refocus: bool) {
    close_overlay(refocus, false);
}
fn close_overlay(refocus: bool, fade: bool) {
    let (before, leaving, tray) = {
        let mut s = get();
        let tray = s.ov == Some(Ov::Tray);
        if let Some(o) = s.ov {
            // the Alt+Tab list always takes its moment, or it would only flash
            let can = fade && (crate::motion::small() || o == Ov::Switcher) && crate::fx::placed() && !matches!(o, Ov::Capture | Ov::Draw | Ov::Zoom);
            s.leaving = can.then(|| (o, Instant::now(), s.ov_at.elapsed().as_secs_f32()));
        }
        if refocus {
            s.front = s.before;
        }
        s.close();
        (s.before, s.leaving.is_some(), tray)
    };
    if !crate::fx::active() && !leaving {
        crate::fx::place(false);
    }
    if refocus && before != 0 && p::is_window(before) {
        p::activate(before);
    }
    crate::pulse::repaint(crate::OVERLAY_ID);
    if tray {
        crate::pulse::repaint(crate::DOCK_ID);
    }
}

/// Change settings: save, then tell every part that depends on them.
pub fn apply(cfg: &Config) {
    let old = std::mem::replace(&mut get().cfg, cfg.clone());
    if old != *cfg {
        settle();
    }
}
/// The same without waiting. The new settings count at once and in the order they were made.
pub fn apply_soon(cfg: Config) {
    let old = std::mem::replace(&mut get().cfg, cfg.clone());
    if old != cfg {
        std::thread::spawn(settle);
    }
}
/// One at a time, and always the newest, however many threads come here.
fn settle() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let cfg = get().cfg.clone();
    cfg.save();
    crate::pulse::configure(&cfg);
}
