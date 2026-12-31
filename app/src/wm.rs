//! Window manager: Smart Snap, virtual desktops, rules and window actions.
//! Everything here runs on one worker thread, so actions never overlap.

use crate::config::Config;
use crate::platform::{self as p, Rect};
use crate::{fx, glide, guard, theme::tr};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    SnapLeft, SnapRight, SnapUp, SnapDown,
    WsPrev, WsNext, WsToggleLast, WsGoto(usize), WsCreate, WsRemove(usize),
    WsMovePrev, WsMoveNext, WsMoveTo(usize), MoveWin(isize, usize), PinAll,
    CloseActive, Close(isize), Minimize, CycleSize, Fullscreen, PinOnTop, SwapMonitors, MoveMonitor,
    /// Dock click: focus, minimise or restore
    DockClick(isize), Focus(isize),
    /// a window went away by its own minimise button, its picture is on screen
    Sink(isize),
    DockItem(usize), Launch(usize),
    MissionControl, MissionOpen, MissionClose, Search, Run, AppGrid, Cheat, ControlCenter, Notifications, Settings, Clipboard, Capture, Draw, Zoom,
    /// the Win key on its own
    WinKey,
    Tray,
    /// the shelf in the Notch
    Rack,
    Mic,
    Speaker,
    ToggleDock, ShowDesktop, Volume(i32),
    /// Touchpad swipe through windows: +1 previous, -1 oldest
    SwitchApp(i32),
    SwitchStep(i32), SwitchCommit, SwitchCancel,
    WallNext, WallRandom, WallPicker, WallSet(usize),
}

/// Things the screen has to show.
#[derive(Clone, Debug)]
pub enum UiEvent {
    /// a sign and a word in the Notch, true: in red
    Sign(&'static str, String, bool),
    Badge(String),
    /// like Badge, but private: never written to the log
    Note(crate::notify::Note),
    Desktop(usize, usize),
    Volume(u32, bool),
    Act(Action),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    pub exe: String,
    /// icon key: program path or shell:AppsFolder id
    pub icon: String,
    pub desktop: usize,
    pub minimized: bool,
    pub frame: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot { Left, Right, TopLeft, TopRight, BottomLeft, BottomRight, Max, Center, Other }

pub struct Desktops {
    pub current: usize,
    pub count: usize,
    pub last: usize,
    owner: HashMap<isize, usize>,
    /// hidden by us; must be shown again on exit
    hidden: Vec<isize>,
    pub sticky: HashSet<isize>,
    focus: HashMap<usize, isize>,
    seen: HashMap<isize, (String, String)>,
    /// the icons know about these windows
    pictured: HashSet<isize>,
    started: bool,
    full: HashMap<isize, (isize, Rect)>,
}

static WS: Mutex<Option<Desktops>> = Mutex::new(None);
static CFG: Mutex<Option<Config>> = Mutex::new(None);
/// What the worker still has to do. An effect may look at the front of the line,
/// so that asking for the opposite turns it round instead of waiting for its end.
static LINE: Mutex<VecDeque<Action>> = Mutex::new(VecDeque::new());
static MORE: Condvar = Condvar::new();
static UI: Mutex<Vec<UiEvent>> = Mutex::new(Vec::new());
static PENDING: AtomicUsize = AtomicUsize::new(0);
static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Window work is queued or under way; a new job has to wait its turn.
pub fn busy() -> bool {
    PENDING.load(Ordering::SeqCst) > 0 || RUNNING.load(Ordering::SeqCst)
}
/// The next desktop switch was asked for on the keyboard.
pub static BY_KEY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Guard(MutexGuard<'static, Option<Desktops>>);
impl std::ops::Deref for Guard {
    type Target = Desktops;
    fn deref(&self) -> &Desktops { self.0.as_ref().unwrap() }
}
impl std::ops::DerefMut for Guard {
    fn deref_mut(&mut self) -> &mut Desktops { self.0.as_mut().unwrap() }
}
fn ws() -> Guard {
    let mut g = WS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| Desktops { current: 0, count: 4, last: 0, owner: HashMap::new(), hidden: vec![], sticky: HashSet::new(), focus: HashMap::new(), seen: HashMap::new(), pictured: HashSet::new(), started: false, full: HashMap::new() });
    Guard(g)
}

pub fn set_config(cfg: &Config) {
    let first = CFG.lock().unwrap().replace(cfg.clone()).is_none();
    if first {
        ws().count = cfg.initial_count.clamp(1, 9) as usize;
    }
}
pub fn cfg() -> Config {
    CFG.lock().unwrap().clone().unwrap_or_default()
}
/// (current, count)
pub fn desktops() -> (usize, usize) {
    let w = ws();
    (w.current, w.count)
}
pub fn is_sticky(h: isize) -> bool {
    ws().sticky.contains(&h)
}

pub fn push_ui(e: UiEvent) {
    UI.lock().unwrap().push(e);
    crate::pulse::wake();
}
pub fn take_ui() -> Vec<UiEvent> {
    std::mem::take(&mut *UI.lock().unwrap())
}
fn badge(id: &str, en: &str) {
    push_ui(UiEvent::Badge(tr(id, en).to_string()));
}

pub fn start(cfg: &Config) {
    set_config(cfg);
    std::thread::Builder::new().name("wm".into()).spawn(move || {
        loop {
            let a = {
                let mut l = MORE.wait_while(LINE.lock().unwrap(), |l| l.is_empty()).unwrap();
                RUNNING.store(true, Ordering::SeqCst);
                PENDING.fetch_sub(1, Ordering::SeqCst);
                l.pop_front().unwrap()
            };
            run(a);
            RUNNING.store(false, Ordering::SeqCst);
        }
    }).unwrap();
}
pub fn send(a: Action) {
    PENDING.fetch_add(1, Ordering::SeqCst);
    LINE.lock().unwrap().push_back(a);
    MORE.notify_one();
}
/// Take the next job if `f` can use it.
fn take_if<T>(f: impl Fn(Action) -> Option<T>) -> Option<T> {
    let mut l = LINE.lock().unwrap();
    let r = f(*l.front()?)?;
    l.pop_front();
    PENDING.fetch_sub(1, Ordering::SeqCst);
    Some(r)
}
/// While the genie plays for `w`: was the same window asked to go the other way?
fn turned(w: isize, open: bool) -> bool {
    take_if(|a| match a {
        Action::DockClick(x) if x == w => Some(true),
        Action::Focus(x) if x == w => Some(!open),
        Action::Minimize if open => Some(true),
        _ => None,
    }).unwrap_or(false)
}
/// The desktop a job leads to.
fn aim(a: Action) -> Option<usize> {
    let (cur, n) = desktops();
    let wrap = cfg().wrap_around;
    match a {
        Action::WsNext => if cur + 1 < n { Some(cur + 1) } else { wrap.then_some(0) },
        Action::WsPrev => if cur > 0 { Some(cur - 1) } else { wrap.then_some(n - 1) },
        Action::WsToggleLast => Some(ws().last),
        Action::WsGoto(i) => Some(i),
        _ => None,
    }.filter(|i| *i < n)
}

fn target() -> Option<isize> {
    let fg = p::foreground();
    (fg != 0 && p::is_app_window(fg, false)).then_some(fg)
}

fn run(a: Action) {
    use Action::*;
    let c = cfg();
    match a {
        Nothing => {}
        SnapLeft | SnapRight | SnapUp | SnapDown => {
            if let (Some(w), true) = (target(), c.smart_snap) {
                snap(w, a, &c);
            }
        }
        WsPrev | WsNext | WsToggleLast | WsGoto(_) => {
            if let Some(to) = aim(a) {
                switch_to(to);
            }
        }
        WsCreate => {
            let n = {
                let mut w = ws();
                w.count = (w.count + 1).min(9);
                w.count
            };
            push_ui(UiEvent::Badge(format!("Desktop {n}")));
        }
        WsRemove(i) => remove_desktop(i),
        WsMovePrev | WsMoveNext | WsMoveTo(_) => {
            let (cur, n) = desktops();
            let to = match a {
                WsMovePrev => cur.wrapping_sub(1),
                WsMoveNext => cur + 1,
                WsMoveTo(i) => i,
                _ => cur,
            };
            if let (Some(w), true) = (target(), to < n) {
                move_window(w, to);
                push_ui(UiEvent::Badge(format!("{} Desktop {}", tr("Pindah ke", "Moved to"), to + 1)));
            }
        }
        MoveWin(w, to) => move_window(w, to),
        PinAll => {
            if let Some(w) = target() {
                let on = {
                    let mut d = ws();
                    if !d.sticky.remove(&w) { d.sticky.insert(w) } else { false }
                };
                if on { badge("Tampil di semua desktop", "On every desktop") } else { badge("Hanya di desktop ini", "Only on this desktop") }
            }
        }
        CloseActive => {
            if let Some(w) = target() {
                fx::close(w, &c);
            }
        }
        Close(w) => fx::close(w, &c),
        Minimize => {
            if let Some(w) = target() {
                minimize(w, &c);
            }
        }
        CycleSize => {
            if let Some(w) = target() {
                cycle(w, &c);
            }
        }
        Fullscreen => {
            if let Some(w) = target() {
                let mut saved = ws().full.remove(&w);
                let on = saved.is_none();
                p::borderless(w, on, &mut saved);
                if let (true, Some(s)) = (on, saved) {
                    ws().full.insert(w, s);
                }
            }
        }
        PinOnTop => {
            if let Some(w) = target() {
                let on = !p::is_topmost(w);
                p::set_topmost(w, on);
                if on { badge("Selalu di depan", "Always on top") } else { badge("Tidak lagi di depan", "No longer on top") }
            }
        }
        MoveMonitor | SwapMonitors => monitors(a == SwapMonitors),
        DockClick(w) => dock_click(w, &c),
        Sink(w) => fx::sink(w, |open| turned(w, open)),
        Focus(w) => focus(w, &c),
        Launch(i) => {
            if let Some(l) = c.launchers.get(i) {
                let c = l.command.clone();
                std::thread::spawn(move || p::launch(&c)); // UAC may ask first
            }
        }
        Volume(d) => {
            use crate::sys;
            if d == 0 {
                sys::toggle_mute();
            } else if let Some((v, _)) = sys::volume() {
                sys::set_volume((v as i32 + d).clamp(0, 100) as u32);
            }
            if let Some((v, m)) = sys::volume() {
                push_ui(UiEvent::Volume(v, m));
            }
        }
        SwitchApp(dir) => {
            let l: Vec<isize> = p::list_windows().into_iter().map(|w| w.hwnd).filter(|&w| !p::is_minimized(w)).collect();
            if l.len() > 1 {
                p::activate(if dir > 0 { l[1] } else { l[l.len() - 1] });
            }
        }
        ShowDesktop => p::send_win_d(),
        WallNext => crate::wallpaper::step(false),
        WallRandom => crate::wallpaper::step(true),
        WallSet(i) => crate::wallpaper::set(i),
        other => push_ui(UiEvent::Act(other)),
    }
}

// ---------------------------------------------------------------- snapping

/// The area windows snap into: the screen minus the padding, never over a visible taskbar.
fn snap_area(hwnd: isize, c: &Config) -> Rect {
    let (_, work) = p::monitor_of(hwnd);
    if !c.fullscreen_padding {
        return work;
    }
    let s = |v: u32| v as i32; // screen pixels, measured on the original at 125 %
    Rect { l: work.l + s(c.padding_left_px), t: work.t + s(c.padding_top_px), r: work.r - s(c.padding_right_px), b: work.b - s(c.padding_bottom_px) }
}

fn slot_rect(area: Rect, slot: Slot, c: &Config) -> Rect {
    let g = c.snap_gap_px.min(36) as i32;
    let (hw, hh) = ((area.w() - g) / 2, (area.h() - g) / 2);
    let left = Rect { r: area.l + hw, ..area };
    let right = Rect { l: area.r - hw, ..area };
    match slot {
        Slot::Left => left,
        Slot::Right => right,
        Slot::TopLeft => Rect { b: area.t + hh, ..left },
        Slot::TopRight => Rect { b: area.t + hh, ..right },
        Slot::BottomLeft => Rect { t: area.b - hh, ..left },
        Slot::BottomRight => Rect { t: area.b - hh, ..right },
        Slot::Max => area,
        Slot::Center | Slot::Other => centered(area, c.center_fraction()),
    }
}
fn centered(area: Rect, f: f32) -> Rect {
    let (w, h) = ((area.w() as f32 * f) as i32, (area.h() as f32 * f) as i32);
    let (l, t) = (area.l + (area.w() - w) / 2, area.t + (area.h() - h) / 2);
    Rect { l, t, r: l + w, b: t + h }
}

fn current_slot(hwnd: isize, area: Rect, c: &Config) -> Slot {
    use Slot::*;
    if p::is_maximized(hwnd) {
        return Max;
    }
    slot_at(glide::frame(hwnd), area, c)
}
fn slot_at(fr: Rect, area: Rect, c: &Config) -> Slot {
    use Slot::*;
    [Left, Right, TopLeft, TopRight, BottomLeft, BottomRight, Max, Center].into_iter().find(|&s| fr.near(&slot_rect(area, s, c), 12)).unwrap_or(Other)
}

/// Where a Win+Arrow press takes a window. None = minimise.
fn next_slot(cur: Slot, a: Action, c: &Config) -> Option<Slot> {
    use Slot::*;
    let quads = c.snap_layout_mode != "halves_only";
    let halves = c.snap_layout_mode != "quadrants_only";
    let down = c.snap_down_action.as_str();
    Some(match (a, cur) {
        (Action::SnapLeft, TopRight) if quads => TopLeft,
        (Action::SnapLeft, BottomRight) if quads => BottomLeft,
        (Action::SnapLeft, Right) => Center,
        (Action::SnapLeft, _) => if halves { Left } else { TopLeft },
        (Action::SnapRight, TopLeft) if quads => TopRight,
        (Action::SnapRight, BottomLeft) if quads => BottomRight,
        (Action::SnapRight, Left) => Center,
        (Action::SnapRight, _) => if halves { Right } else { TopRight },
        (Action::SnapUp, Left) if quads => TopLeft,
        (Action::SnapUp, Right) if quads => TopRight,
        (Action::SnapUp, BottomLeft) => if halves { Left } else { TopLeft },
        (Action::SnapUp, BottomRight) => if halves { Right } else { TopRight },
        (Action::SnapUp, _) => Max,
        (Action::SnapDown, Left) if quads => BottomLeft,
        (Action::SnapDown, Right) if quads => BottomRight,
        (Action::SnapDown, TopLeft) => if halves { Left } else { BottomLeft },
        (Action::SnapDown, TopRight) => if halves { Right } else { BottomRight },
        (Action::SnapDown, Center) if down != "center_float" => return None,
        (Action::SnapDown, _) if down == "minimize" => return None,
        (Action::SnapDown, _) => Center,
        _ => cur,
    })
}

fn snap(w: isize, a: Action, c: &Config) {
    let area = snap_area(w, c);
    match next_slot(current_slot(w, area, c), a, c) {
        Some(s) => go(w, slot_rect(area, s, c), c),
        None => minimize(w, c),
    }
}

/// Take a window to a new place and size. A new size is work for the app, so its
/// picture moves and the app is asked once; a second snap on the way turns it.
fn go(w: isize, to: Rect, c: &Config) {
    let area = snap_area(w, c);
    let next = |at: Rect| {
        take_if(|a| match a {
            Action::SnapLeft | Action::SnapRight | Action::SnapUp | Action::SnapDown => next_slot(slot_at(at, area, c), a, c).map(|s| slot_rect(area, s, c)),
            _ => None,
        })
    };
    if glide::busy(w) || !fx::travel(w, to, next) {
        glide::to(w, to);
    }
}

/// Alt+F: full, full with gaps, medium, small, and round again.
fn cycle(w: isize, c: &Config) {
    let (_, work) = p::monitor_of(w);
    let area = snap_area(w, &Config { fullscreen_padding: true, ..c.clone() });
    if p::is_maximized(w) {
        return go(w, area, c);
    }
    let fr = glide::frame(w);
    if fr.near(&area, 12) && area != work {
        go(w, centered(area, 0.72), c);
    } else if fr.near(&centered(area, 0.72), 12) {
        go(w, centered(area, 0.5), c);
    } else {
        p::maximize(w);
    }
}

fn monitors(swap: bool) {
    let mons = p::monitors();
    if mons.len() < 2 {
        return badge("Cuma ada satu monitor", "Only one monitor is connected");
    }
    let at = |w: isize| mons.iter().position(|m| m.0 == p::monitor_of(w).0).unwrap_or(0);
    let shift = |w: isize, from: usize, to: usize| {
        let (a, b) = (mons[from].1, mons[to].1);
        let max = p::is_maximized(w);
        let f = p::frame_rect(w);
        let (kx, ky) = (b.w() as f32 / a.w() as f32, b.h() as f32 / a.h() as f32);
        let l = b.l + ((f.l - a.l) as f32 * kx) as i32;
        let t = b.t + ((f.t - a.t) as f32 * ky) as i32;
        p::place_frame(w, Rect { l, t, r: l + (f.w() as f32 * kx) as i32, b: t + (f.h() as f32 * ky) as i32 });
        if max {
            p::maximize(w);
        }
    };
    if swap {
        for w in p::list_windows().into_iter().filter(|w| !p::is_minimized(w.hwnd)) {
            let m = at(w.hwnd);
            if m < 2 {
                shift(w.hwnd, m, 1 - m);
            }
        }
    } else if let Some(w) = target() {
        let m = at(w);
        shift(w, m, (m + 1) % mons.len());
    }
}

// ------------------------------------------------------- minimise and focus

fn minimize(w: isize, c: &Config) {
    fx::minimize(w, c, |open| turned(w, open));
}

fn focus(w: isize, c: &Config) {
    let d = ws().owner.get(&w).copied();
    if let Some(d) = d {
        if d != desktops().0 && !is_sticky(w) {
            switch_to(d);
        }
    }
    if p::is_minimized(w) && !fx::restore(w, c, |open| turned(w, open)) {
        return; // sent back on the way
    }
    p::activate(w);
}

fn dock_click(w: isize, c: &Config) {
    let cur = desktops().0;
    if c.dock_bring && ws().owner.get(&w).is_some_and(|d| *d != cur) {
        move_window(w, cur);
    }
    // a window hidden with its desktop can still count as the active one
    let here = ws().owner.get(&w).is_none_or(|d| *d == cur);
    if here && p::foreground() == w && !p::is_minimized(w) {
        minimize(w, c);
    } else {
        focus(w, c);
    }
}

// ---------------------------------------------------------------- desktops

/// Bring the desktop bookkeeping up to date and return every managed window, front first.
pub fn refresh() -> Vec<Win> {
    let c = cfg();
    let all = p::all_top_windows();
    let mut fresh = vec![];
    let mut out = vec![];
    {
        let mut guard = ws();
        let d: &mut Desktops = &mut guard;
        let alive: HashSet<isize> = all.iter().copied().collect();
        d.owner.retain(|h, _| alive.contains(h));
        d.hidden.retain(|h| alive.contains(h));
        d.sticky.retain(|h| alive.contains(h));
        d.seen.retain(|h, _| alive.contains(h));
        d.pictured.retain(|h| alive.contains(h));
        for h in all {
            let ours = d.hidden.contains(&h);
            if !ours && !p::is_app_window(h, false) {
                continue;
            }
            if !d.seen.contains_key(&h) {
                let path = p::exe_path(h);
                let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
                if d.started {
                    fresh.push((h, exe.clone()));
                }
                d.seen.insert(h, (exe, path));
            }
            // Windows may not say yet, or never, which program it is: then the window has to do
            if d.seen[&h].1.is_empty() || d.seen[&h].1.starts_with("window:") {
                let path = p::exe_path(h);
                let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
                let new = if path.is_empty() { (exe, format!("window:{h}")) } else { (exe, path) };
                if d.seen[&h] != new {
                    d.seen.insert(h, new);
                    d.pictured.remove(&h);
                }
            }
            // Store apps share one host, and say who they are a little after they show
            if d.seen[&h].1.to_lowercase().ends_with("\\applicationframehost.exe") {
                if let (Some(i), Some(s)) = (crate::icons::window_app_id(h), d.seen.get_mut(&h)) {
                    s.1 = format!("shell:AppsFolder\\{i}");
                }
            }
            if d.pictured.insert(h) {
                crate::icons::window(&d.seen[&h].1, h);
            }
            let (exe, icon) = d.seen[&h].clone();
            if c.ignored_apps.iter().any(|i| i.eq_ignore_ascii_case(&exe)) {
                d.owner.remove(&h);
                continue;
            }
            let cur = d.current;
            let e = d.owner.entry(h).or_insert(cur);
            if !ours && *e != cur {
                *e = cur; // its app showed it again: it lives here now
            }
            let desktop = *e;
            out.push(Win { hwnd: h, title: p::title(h), exe, icon, desktop, minimized: p::is_minimized(h), frame: p::frame_rect(h) });
        }
        d.started = true;
    }
    for (h, exe) in fresh {
        place_new(h, &exe, &c);
    }
    out
}

fn place_new(h: isize, exe: &str, c: &Config) {
    if p::window_rect(h).w() < 300 || !p::is_resizable(h) {
        return;
    }
    let area = snap_area(h, c);
    let rule = c.rules.iter().find(|r| r.exe.eq_ignore_ascii_case(exe));
    let how = rule.map(|r| r.placement.as_str()).unwrap_or(&c.default_placement);
    let slot = match how {
        "maximized" => { p::maximize(h); None }
        "remember" => { if let Some(r) = remembered(exe) { p::place_frame(h, r) } None }
        "left" => Some(Slot::Left),
        "right" => Some(Slot::Right),
        "top_left" => Some(Slot::TopLeft),
        "top_right" => Some(Slot::TopRight),
        "bottom_left" => Some(Slot::BottomLeft),
        "bottom_right" => Some(Slot::BottomRight),
        "center" => Some(Slot::Center),
        _ => None,
    };
    if let Some(s) = slot {
        p::place_frame(h, slot_rect(area, s, c));
    }
    if let Some(d) = rule.map(|r| r.desktop as usize).filter(|d| *d > 0) {
        send(Action::MoveWin(h, d - 1));
    }
}

static PLACES: Mutex<Option<HashMap<String, [i32; 4]>>> = Mutex::new(None);
fn places_path() -> std::path::PathBuf {
    Config::dir().join("window-places.json")
}
fn remembered(exe: &str) -> Option<Rect> {
    let mut g = PLACES.lock().unwrap();
    let m = g.get_or_insert_with(|| std::fs::read_to_string(places_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default());
    m.get(exe).map(|r| Rect { l: r[0], t: r[1], r: r[2], b: r[3] })
}
/// Keep the last normal position of each app (used by "remember").
pub fn remember(wins: &[Win]) {
    let _ = remembered("");
    let mut g = PLACES.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    let mut changed = false;
    for w in wins.iter().filter(|w| !w.minimized && w.desktop == desktops().0 && !p::is_maximized(w.hwnd)) {
        let r = [w.frame.l, w.frame.t, w.frame.r, w.frame.b];
        changed |= m.insert(w.exe.clone(), r) != Some(r);
    }
    if changed {
        let _ = std::fs::write(places_path(), serde_json::to_string(m).unwrap_or_default());
    }
}

/// Hide the old desktop's windows and show the new one's.
fn swap(to: usize) -> Option<isize> {
    refresh();
    let c = cfg();
    let mut d = ws();
    let from = d.current;
    let fg = p::foreground();
    if d.owner.get(&fg) == Some(&from) {
        d.focus.insert(from, fg);
    }
    let sticky = d.sticky.clone();
    for (_, o) in d.owner.iter_mut().filter(|(h, _)| sticky.contains(h)) {
        *o = to;
    }
    let of = |d: &Desktops, i: usize| -> Vec<isize> { d.owner.iter().filter(|(_, &o)| o == i).map(|(h, _)| *h).collect() };
    let (arriving, leaving) = (of(&d, to), of(&d, from));
    // note first, act second: a crash in between can always be undone
    for h in &leaving {
        if !d.hidden.contains(h) {
            d.hidden.push(*h);
        }
    }
    let list = d.hidden.clone();
    guard::update(|r| r.hidden = list);
    for &h in &arriving {
        if d.hidden.contains(&h) {
            p::set_shown(h, true);
        }
    }
    for &h in &leaving {
        p::set_shown(h, false);
    }
    d.hidden.retain(|h| !arriving.contains(h));
    let list = d.hidden.clone();
    guard::update(|r| r.hidden = list);
    d.last = from;
    d.current = to;
    c.remember_focus.then(|| d.focus.get(&to).copied()).flatten().filter(|f| arriving.contains(f) && !p::is_minimized(*f)).or_else(|| arriving.iter().copied().find(|h| !p::is_minimized(*h)))
}

pub fn switch_to(to: usize) {
    let (cur, n) = desktops();
    if to >= n || to == cur {
        return;
    }
    let c = cfg();
    // when more switches are already waiting, skip straight through
    let instant = BY_KEY.swap(false, Ordering::Relaxed) && c.shortcut_instant_switch;
    let animate = !instant && c.transition == "slide" && PENDING.load(Ordering::SeqCst) == 0 && crate::motion::big() && fx::OVERLAY.load(Ordering::Relaxed) != 0;
    // the keyboard belongs to the new desktop at once, not when the picture has arrived
    let go = |to: usize| match swap(to) {
        Some(f) => p::activate(f),
        None => p::focus_desktop(),
    };
    if animate {
        fx::slide(cur, to, &c, go, || take_if(aim).filter(|t| *t != desktops().0));
    } else {
        go(to);
    }
    let to = desktops().0;
    if c.show_badge {
        push_ui(UiEvent::Desktop(to, n));
    }
    if c.wallpaper_auto_rotate == "workspace" {
        crate::wallpaper::step(false);
    }
    crate::pulse::DIRTY.store(true, Ordering::Relaxed);
}

pub fn move_window(h: isize, to: usize) {
    refresh();
    let mut d = ws();
    if to >= d.count || d.owner.get(&h) == Some(&to) {
        return;
    }
    d.owner.insert(h, to);
    if to == d.current {
        d.hidden.retain(|x| *x != h);
        p::set_shown(h, true);
    } else if !d.hidden.contains(&h) {
        d.hidden.push(h);
        let list = d.hidden.clone();
        guard::update(|r| r.hidden = list);
        p::set_shown(h, false);
    }
    let list = d.hidden.clone();
    guard::update(|r| r.hidden = list);
    drop(d);
    crate::pulse::DIRTY.store(true, Ordering::Relaxed);
}

fn remove_desktop(i: usize) {
    let (cur, n) = desktops();
    if n < 2 || i >= n {
        return;
    }
    if cur == i {
        switch_to(if i > 0 { i - 1 } else { 1 });
    }
    let mut d = ws();
    let into = i.saturating_sub(1);
    let keep = |x: usize| if x == i { into } else if x > i { x - 1 } else { x };
    for o in d.owner.values_mut() {
        *o = keep(*o);
    }
    d.focus = d.focus.iter().filter(|(k, _)| **k != i).map(|(k, v)| (keep(*k), *v)).collect();
    d.current = keep(d.current);
    d.last = keep(d.last);
    d.count -= 1;
    let here = d.current;
    let back: Vec<isize> = d.hidden.iter().copied().filter(|h| d.owner.get(h) == Some(&here)).collect();
    for h in back {
        p::set_shown(h, true);
        d.hidden.retain(|x| *x != h);
    }
    drop(d);
    crate::pulse::DIRTY.store(true, Ordering::Relaxed);
}

/// Show every window we hid. Called on exit and from the panic hook.
pub fn restore_all() {
    let mut g = match WS.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(_) => return, // the guardian does it
    };
    if let Some(d) = g.as_mut() {
        for h in d.hidden.drain(..) {
            p::set_shown(h, true);
        }
        let full = std::mem::take(&mut d.full);
        for (h, s) in full {
            p::borderless(h, false, &mut Some(s));
        }
        guard::update(|r| r.hidden.clear());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_rules() {
        let c = Config::default();
        let n = |s, a| next_slot(s, a, &c);
        assert_eq!(n(Slot::Other, Action::SnapLeft), Some(Slot::Left));
        assert_eq!(n(Slot::Left, Action::SnapUp), Some(Slot::TopLeft));
        assert_eq!(n(Slot::TopLeft, Action::SnapDown), Some(Slot::Left));
        assert_eq!(n(Slot::Left, Action::SnapRight), Some(Slot::Center));
        assert_eq!(n(Slot::Center, Action::SnapDown), Some(Slot::Center));
        let c = Config { snap_down_action: "center_then_minimize".into(), ..c };
        assert_eq!(next_slot(Slot::Center, Action::SnapDown, &c), None);
    }

    #[test]
    fn slots_tile_with_the_gap() {
        let c = Config::default();
        let a = Rect { l: 0, t: 0, r: 1000, b: 800 };
        let (l, r) = (slot_rect(a, Slot::Left, &c), slot_rect(a, Slot::Right, &c));
        assert_eq!(r.l - l.r, c.snap_gap_px as i32);
        assert_eq!((l.l, r.r), (0, 1000));
        let (t, b) = (slot_rect(a, Slot::TopLeft, &c), slot_rect(a, Slot::BottomLeft, &c));
        assert_eq!(b.t - t.b, c.snap_gap_px as i32);
    }
}
