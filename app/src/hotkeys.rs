//! Global shortcuts. The "keys" thread owns the low-level keyboard hook and does
//! nothing else, so Windows never has to wait for it. The "hooks" thread has the
//! rest: the short lived mouse hook for Alt+drag and for a press beside the open
//! panel, the window-event hook and the control window used by `lanekit --cmd`.

use crate::config::Config;
use crate::wm::{self, Action};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Chord {
    pub win: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub vk: u16,
}

pub struct Def {
    pub id: &'static str,
    pub name_id: &'static str,
    pub name_en: &'static str,
    /// window | desktop | system
    pub group: &'static str,
    pub key: &'static str,
    pub action: Action,
}

macro_rules! defs { ($($id:literal, $a:literal, $b:literal, $g:literal, $k:literal, $act:expr;)*) => {
    pub const DEFAULTS: &[Def] = &[$(Def { id: $id, name_id: $a, name_en: $b, group: $g, key: $k, action: $act },)*];
}; }

defs! {
    "search", "Cari aplikasi & perintah", "Search apps & commands", "system", "Alt+Space", Action::Search;
    "mission", "Mission Control", "Mission Control", "system", "Win+Tab", Action::MissionControl;
    "cheat_sheet", "Daftar pintasan", "Shortcut list", "system", "Win+/", Action::Cheat;
    "app_grid", "App Grid", "App Grid", "system", "Alt+G", Action::AppGrid;
    "control_center", "Control Center", "Control Center", "system", "Alt+B", Action::ControlCenter;
    "notifications", "Notifikasi", "Notifications", "system", "Alt+N", Action::Notifications;
    "shelf", "Buka rak sementara", "Open the shelf", "system", "Alt+Shift+R", Action::Rack;
    "mic", "Bisukan semua mikrofon", "Mute every microphone", "system", "Alt+Shift+M", Action::Mic;
    "speaker", "Ganti speaker", "Switch speakers", "system", "Alt+Shift+O", Action::Speaker;
    "wall_next", "Wallpaper berikutnya", "Next wallpaper", "system", "Ctrl+Win+W", Action::WallNext;
    "wall_random", "Wallpaper acak", "Random wallpaper", "system", "Ctrl+Win+R", Action::WallRandom;
    "wall_picker", "Pilih wallpaper", "Pick a wallpaper", "system", "Shift+Win+W", Action::WallPicker;
    "ws_prev", "Desktop sebelumnya", "Previous desktop", "desktop", "Alt+A", Action::WsPrev;
    "ws_next", "Desktop berikutnya", "Next desktop", "desktop", "Alt+S", Action::WsNext;
    "ws_last", "Balik ke desktop terakhir", "Back to last desktop", "desktop", "Alt+D", Action::WsToggleLast;
    "ws_create", "Tambah desktop", "Add a desktop", "desktop", "Alt+Ctrl+`", Action::WsCreate;
    "ws_move_prev", "Pindahkan jendela ke kiri", "Move window to the left", "desktop", "Alt+Shift+A", Action::WsMovePrev;
    "ws_move_next", "Pindahkan jendela ke kanan", "Move window to the right", "desktop", "Alt+Shift+S", Action::WsMoveNext;
    "pin_all", "Tampil di semua desktop", "Show on every desktop", "desktop", "Alt+Shift+T", Action::PinAll;
    "close", "Tutup jendela", "Close window", "window", "Alt+Shift+Q", Action::CloseActive;
    "minimize", "Minimize", "Minimize", "window", "Alt+M", Action::Minimize;
    "cycle_size", "Ganti ukuran jendela", "Cycle window size", "window", "Alt+F", Action::CycleSize;
    "fullscreen", "Layar penuh tanpa bingkai", "Borderless full screen", "window", "Alt+Shift+F", Action::Fullscreen;
    "pin_top", "Selalu di depan", "Always on top", "window", "Alt+T", Action::PinOnTop;
    "fade", "Ganti opasitas jendela", "Change window opacity", "window", "Alt+Shift+Y", Action::Fade;
    "snap_left", "Snap kiri", "Snap left", "window", "Win+Left", Action::SnapLeft;
    "snap_right", "Snap kanan", "Snap right", "window", "Win+Right", Action::SnapRight;
    "snap_up", "Snap atas / penuh", "Snap up / fill", "window", "Win+Up", Action::SnapUp;
    "snap_down", "Snap bawah / melayang", "Snap down / float", "window", "Win+Down", Action::SnapDown;
    "swap_monitors", "Tukar isi monitor", "Swap monitors", "window", "Alt+Shift+X", Action::SwapMonitors;
    "move_monitor", "Pindah ke monitor lain", "Move to other monitor", "window", "Alt+Shift+D", Action::MoveMonitor;
}

pub fn key_of(cfg: &Config, id: &str) -> String {
    cfg.keys.get(id).cloned().unwrap_or_else(|| DEFAULTS.iter().find(|d| d.id == id).map(|d| d.key).unwrap_or("").to_string())
}

pub fn parse(s: &str) -> Option<Chord> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("disabled") {
        return None;
    }
    let mut c = Chord::default();
    for part in s.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "win" => c.win = true,
            "alt" => c.alt = true,
            "ctrl" => c.ctrl = true,
            "shift" => c.shift = true,
            k => c.vk = key_vk(k)?,
        }
    }
    (c.vk != 0).then_some(c)
}

const NAMED: &[(&str, u16)] = &[
    ("Left", 0x25), ("Up", 0x26), ("Right", 0x27), ("Down", 0x28), ("Space", 0x20), ("Tab", 0x09), ("Enter", 0x0D), ("Esc", 0x1B),
    ("Backspace", 0x08), ("Delete", 0x2E), ("Insert", 0x2D), ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22),
    ("CapsLock", 0x14), ("`", 0xC0), ("/", 0xBF), ("-", 0xBD), ("=", 0xBB), (",", 0xBC), (".", 0xBE), (";", 0xBA), ("'", 0xDE), ("[", 0xDB), ("]", 0xDD), ("\\", 0xDC),
];

pub fn key_vk(k: &str) -> Option<u16> {
    let k = k.trim();
    if let Some((_, v)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)) {
        return Some(*v);
    }
    let up = k.to_ascii_uppercase();
    if up.len() == 1 && up.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(up.as_bytes()[0] as u16);
    }
    let n: u16 = up.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then_some(0x6F + n)
}

/// The text for a chord, as saved in the settings.
pub fn chord_name(c: Chord) -> Option<String> {
    let k = NAMED.iter().find(|n| n.1 == c.vk).map(|n| n.0.to_string()).or_else(|| match c.vk {
        0x30..=0x39 | 0x41..=0x5A => Some((c.vk as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", c.vk - 0x6F)),
        _ => None,
    })?;
    let mut s = String::new();
    for (on, n) in [(c.ctrl, "Ctrl+"), (c.win, "Win+"), (c.alt, "Alt+"), (c.shift, "Shift+")] {
        if on {
            s.push_str(n);
        }
    }
    Some(s + &k)
}
/// What the recorder heard.
pub static RECORDED: std::sync::Mutex<Option<Chord>> = std::sync::Mutex::new(None);

static ENABLED: AtomicBool = AtomicBool::new(false);
static ALT_DRAG: AtomicBool = AtomicBool::new(false);
/// The shortcut recorder is listening: let every key through to Settings.
pub static RECORDING: AtomicBool = AtomicBool::new(false);
/// The keyboard hook has heard the Alt or Win key that is down now.
static HEARD: AtomicBool = AtomicBool::new(false);
/// The Control Center is open: hear every press, also one that is over in a moment.
static PANEL: AtomicBool = AtomicBool::new(false);
static KEYS: AtomicU32 = AtomicU32::new(0);
static HOOKS: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct Table {
    keys: Vec<(Chord, Action)>,
    remap: Vec<(u16, Option<u16>)>,
    solo: Option<Action>,
    /// Win+Tab opens Mission Control
    mission: bool,
}
static TABLE: RwLock<Table> = RwLock::new(Table { keys: Vec::new(), remap: Vec::new(), solo: None, mission: false });

fn build(cfg: &Config) -> Table {
    let mut v: Vec<(Chord, Action)> = DEFAULTS.iter().filter_map(|d| Some((parse(&key_of(cfg, d.id))?, d.action))).collect();
    for i in 1..=9u16 {
        v.push((Chord { alt: true, vk: 0x30 + i, ..Default::default() }, Action::WsGoto(i as usize - 1)));
        v.push((Chord { alt: true, shift: true, vk: 0x30 + i, ..Default::default() }, Action::WsMoveTo(i as usize - 1)));
    }
    for (i, l) in cfg.launchers.iter().enumerate() {
        if let Some(c) = parse(&l.key) {
            v.push((c, Action::Launch(i)));
        }
    }
    let mut add = |on: bool, keys: &[&str], a: Action| {
        if on {
            v.extend(keys.iter().filter_map(|k| parse(k)).map(|c| (c, a)));
        }
    };
    add(cfg.intercept_win_q, &["Win+Q"], Action::Search);
    add(cfg.intercept_win_s, &["Win+S"], Action::Search);
    add(cfg.intercept_win_r, &["Win+R"], Action::Run);
    add(cfg.intercept_win_a && cfg.notch_enabled, &["Win+A"], Action::ControlCenter);
    add(cfg.intercept_win_n && cfg.notch_enabled, &["Win+N"], Action::Notifications);
    add(cfg.intercept_win_i, &["Win+I"], Action::Settings);
    add(cfg.intercept_capture, &["Win+Shift+S"], Action::Capture);
    add(cfg.plugin_clipboard, &["Win+V"], Action::Clipboard);
    add(cfg.plugin_zoom, &["Ctrl+1"], Action::Draw);
    add(cfg.plugin_zoom, &["Ctrl+2"], Action::Zoom);
    // Windows goes to its tray with Win+B; the list of running apps takes its place
    add(cfg.block_taskbar_keys, &["Win+B"], Action::Tray);
    add(cfg.block_taskbar_keys, &["Win+T"], Action::Nothing);
    add(cfg.block_win_m, &["Win+M", "Win+Home"], Action::Nothing);
    add(cfg.block_win_z, &["Win+Z"], Action::Nothing);
    if cfg.win_number != "windows" {
        for i in 1..=9u16 {
            v.push((Chord { win: true, vk: 0x30 + i, ..Default::default() }, if cfg.win_number == "dock" { Action::DockItem(i as usize - 1) } else { Action::Nothing }));
        }
    }
    if cfg.volume_hud {
        v.push((Chord { vk: 0xAD, ..Default::default() }, Action::Volume(0)));
        v.push((Chord { vk: 0xAE, ..Default::default() }, Action::Volume(-2)));
        v.push((Chord { vk: 0xAF, ..Default::default() }, Action::Volume(2)));
    }
    if !cfg.notch_enabled {
        v.retain(|(_, a)| !matches!(a, Action::ControlCenter | Action::Notifications | Action::Rack)); // they open in the Notch
    }
    let remap = if cfg.plugin_remap { cfg.remaps.iter().filter_map(|r| Some((key_vk(&r.from)?, key_vk(&r.to)))).collect() } else { vec![] };
    let solo = cfg.takes_win().then_some(Action::WinKey);
    let mission = parse(&key_of(cfg, "mission")) == parse("Win+Tab");
    Table { keys: v, remap, solo, mission }
}

pub fn apply(cfg: &Config) {
    *TABLE.write().unwrap() = build(cfg);
    ENABLED.store(cfg.shortcuts_enabled, Ordering::SeqCst);
    ALT_DRAG.store(cfg.alt_drag, Ordering::SeqCst);
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::platform::{self as p, Rect, MAGIC};
    use crate::switch::{self, Flow, Mods};
    use std::cell::{Cell, RefCell};
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    #[derive(Clone, Copy)]
    struct Drag {
        hwnd: isize,
        from: Rect,
        at: (i32, i32),
        resize: bool,
        moved: bool,
        /// when it was last heard of, in Windows' own milliseconds
        heard: u32,
    }

    thread_local! {
        static WIN_USED: Cell<bool> = const { Cell::new(false) };
        static FLOW: RefCell<Flow> = RefCell::new(Flow::default());
        static WATCH: Cell<usize> = const { Cell::new(0) };
        static HOOK: Cell<isize> = const { Cell::new(0) };
        static MOUSE: Cell<isize> = const { Cell::new(0) };
        /// Alt is held and may drag windows
        static ALT: Cell<bool> = const { Cell::new(false) };
        static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
    }

    /// The mouse hook is there while Alt is held or the panel is open, and only then.
    unsafe fn mouse_hook() {
        let want = ALT.get() || PANEL.load(Ordering::SeqCst);
        if want && MOUSE.get() == 0 {
            MOUSE.set(SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), GetModuleHandleW(std::ptr::null()), 0) as isize);
        } else if !want && MOUSE.get() != 0 {
            UnhookWindowsHookEx(MOUSE.replace(0) as HHOOK);
        }
    }

    /// Say whether the panel is open. Call it with the shared state still locked, so
    /// two threads cannot tell it in the wrong order; it never waits.
    pub fn watch_panel(open: bool) {
        if PANEL.swap(open, Ordering::SeqCst) != open {
            unsafe { PostThreadMessageW(HOOKS.load(Ordering::SeqCst), PANEL_TURNED, 0, 0) };
        }
    }

    unsafe extern "system" fn key_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let k = &*(lp as *const KBDLLHOOKSTRUCT);
        let down = matches!(wp as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if code >= 0 && down && (switch::is_alt(k.vkCode as u16) || switch::is_win(k.vkCode as u16)) {
            HEARD.store(true, Ordering::Relaxed);
        }
        if code >= 0 && k.dwExtraInfo != MAGIC && RECORDING.load(Ordering::Relaxed) && p::foreground() == p::own_window("LaneKit Settings") {
            let vk = k.vkCode as u16;
            let modifier = matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
            if down && !modifier {
                p::tap_dummy_key();
                *RECORDED.lock().unwrap() = Some(Chord { win: p::key_down(0x5B) || p::key_down(0x5C), alt: p::key_down(0x12), ctrl: p::key_down(0x11), shift: p::key_down(0x10), vk });
                crate::pulse::repaint(crate::SETTINGS_ID);
                return 1;
            }
            return CallNextHookEx(null_mut(), code, wp, lp);
        }
        if code >= 0 && down && k.vkCode as u16 == switch::ESC && crate::drops::give_up() {
            return 1;
        }
        if code >= 0 && k.dwExtraInfo != MAGIC && handle(k.vkCode as u16, down, k.time) {
            return 1;
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }

    /// The list is open: look every now and then whether Alt is still down. The
    /// release can go missing (lock screen, an admin window, the UAC prompt).
    unsafe fn watch_alt(on: bool) {
        let id = WATCH.get();
        if on && id == 0 {
            WATCH.set(SetTimer(null_mut(), 0, 30, None));
        } else if !on && id != 0 {
            KillTimer(null_mut(), id);
            WATCH.set(0);
        }
    }
    unsafe fn alt_lost() {
        let gone = !p::key_down(0x12);
        let a = if gone { FLOW.with_borrow_mut(|f| f.alt_is_up()) } else { None };
        if let Some(a) = a {
            switch::note("Alt is up but nobody said so -> commit");
            wm::push_ui(wm::UiEvent::Act(a));
        }
        if gone {
            watch_alt(false);
        }
    }

    /// Alt+Tab and Win+Tab. true = swallow the key
    unsafe fn switching(vk: u16, down: bool, time: u32, mission: bool) -> bool {
        let t = std::time::Instant::now();
        let m = Mods { alt: p::key_down(0x12), win: p::key_down(0x5B) || p::key_down(0x5C), shift: p::key_down(0x10) };
        let v = FLOW.with_borrow_mut(|f| {
            let v = f.key(vk, down, m, ENABLED.load(Ordering::Relaxed), mission);
            watch_alt(f.listing());
            v
        });
        if let Some(a) = v.act {
            if v.keep {
                WIN_USED.set(true);
                p::tap_dummy_key(); // so the released Win/Alt opens no menu
            }
            wm::push_ui(wm::UiEvent::Act(a)); // straight to the screen, not behind other work
        }
        if v.keep || v.act.is_some() || m.alt || m.win || switch::is_alt(vk) || switch::is_win(vk) {
            switch::note_key(vk, down, &v, windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(time), t.elapsed());
        }
        v.keep
    }

    /// true = swallow the key
    unsafe fn handle(vk: u16, down: bool, time: u32) -> bool {
        let Ok(t) = TABLE.read() else { return false };
        if let Some((_, to)) = t.remap.iter().find(|(f, _)| *f == vk) {
            if let Some(to) = to {
                p::send_keys(&[(*to, !down)]);
            }
            return true;
        }
        if switching(vk, down, time, t.mission) {
            return true;
        }
        if !ENABLED.load(Ordering::Relaxed) {
            return false;
        }
        let (is_win, is_alt) = (switch::is_win(vk), switch::is_alt(vk));
        if is_win {
            if down {
                if !p::key_down(vk) {
                    WIN_USED.set(false);
                }
            } else if !WIN_USED.get() {
                if let Some(a) = t.solo {
                    p::tap_dummy_key();
                    crate::native::solo_heard();
                    wm::send(a);
                }
            }
            return false;
        }
        if is_alt {
            if !down {
                PostThreadMessageW(HOOKS.load(Ordering::Relaxed), ALT_UP, 0, 0);
            } else if ALT_DRAG.load(Ordering::Relaxed) && !p::key_down(vk) {
                PostThreadMessageW(HOOKS.load(Ordering::Relaxed), ALT_DOWN, 0, 0);
            }
            return false;
        }
        if !down {
            return false;
        }
        let c = Chord { win: p::key_down(0x5B) || p::key_down(0x5C), alt: p::key_down(0x12), ctrl: p::key_down(0x11), shift: p::key_down(0x10), vk };
        if c.win {
            WIN_USED.set(true);
        }
        if let Some((_, a)) = t.keys.iter().find(|(k, _)| *k == c) {
            if c.win || c.alt {
                p::tap_dummy_key(); // so the released Win/Alt opens no menu
            }
            if matches!(a, Action::WsPrev | Action::WsNext | Action::WsToggleLast | Action::WsGoto(_)) {
                wm::BY_KEY.store(true, Ordering::Relaxed);
            }
            wm::send(*a);
            return true;
        }
        if c.win || (c.ctrl && vk == switch::ESC) {
            crate::native::left_to_windows();
        }
        false
    }

    unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if code >= 0 {
            let m = &*(lp as *const MSLLHOOKSTRUCT);
            let (x, y) = (m.pt.x, m.pt.y);
            if matches!(wp as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN) && PANEL.load(Ordering::Relaxed) {
                PostThreadMessageW(HOOKS.load(Ordering::Relaxed), PRESSED, x as usize, y as isize);
            }
            // The release can go missing (lock screen, UAC). Another press, or a pause
            // without Alt, means that nothing is held any more.
            if let Some(d) = DRAG.get() {
                if matches!(wp as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN) || !p::key_down(0x12) && m.time.wrapping_sub(d.heard) > 1500 {
                    DRAG.set(None);
                }
            }
            match wp as u32 {
                // the hook may be here for the panel only: then Alt drags nothing
                WM_LBUTTONDOWN | WM_RBUTTONDOWN if ALT.get() && p::key_down(0x12) && DRAG.get().is_none() => {
                    let w = p::root_at(x, y);
                    if p::is_app_window(w, false) && !p::is_maximized(w) {
                        DRAG.set(Some(Drag { hwnd: w, from: p::window_rect(w), at: (x, y), resize: wp as u32 == WM_RBUTTONDOWN, moved: false, heard: m.time }));
                        p::tap_dummy_key();
                        return 1;
                    }
                }
                WM_MOUSEMOVE => {
                    if let Some(mut d) = DRAG.get() {
                        let (dx, dy) = (x - d.at.0, y - d.at.1);
                        let f = d.from;
                        let r = if !d.resize {
                            Rect { l: f.l + dx, t: f.t + dy, r: f.r + dx, b: f.b + dy }
                        } else {
                            // the corner nearest to the pointer follows it
                            let (left, top) = (d.at.0 < (f.l + f.r) / 2, d.at.1 < (f.t + f.b) / 2);
                            let mut r = f;
                            if left { r.l = (f.l + dx).min(f.r - 200) } else { r.r = (f.r + dx).max(f.l + 200) }
                            if top { r.t = (f.t + dy).min(f.b - 120) } else { r.b = (f.b + dy).max(f.t + 120) }
                            r
                        };
                        d.moved = true;
                        d.heard = m.time;
                        DRAG.set(Some(d));
                        p::move_raw(d.hwnd, r);
                    }
                }
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    if let Some(d) = DRAG.get().filter(|d| d.resize == (wp as u32 == WM_RBUTTONUP)) {
                        DRAG.set(None);
                        if !d.moved {
                            wm::send(Action::Focus(d.hwnd));
                        }
                        if !p::key_down(0x12) {
                            ALT.set(false);
                            mouse_hook();
                        }
                        return 1;
                    }
                }
                _ => {}
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }

    unsafe extern "system" fn event_proc(_: HWINEVENTHOOK, ev: u32, hwnd: HWND, obj: i32, _: i32, _: u32, _: u32) {
        if obj == OBJID_WINDOW && !hwnd.is_null() {
            crate::pulse::DIRTY.store(true, Ordering::Relaxed);
            crate::pin::moved(hwnd as isize);
            if ev == EVENT_SYSTEM_FOREGROUND {
                crate::native::front_changed(hwnd as isize);
            }
        }
    }

    unsafe extern "system" fn ipc_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_COPYDATA => {
                let c = &*(lp as *const COPYDATASTRUCT);
                let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData.min(4096) as usize);
                if let Ok(s) = std::str::from_utf8(b) {
                    crate::pulse::command(s);
                }
                1
            }
            WM_CLIPBOARDUPDATE => {
                std::thread::spawn(crate::pulse::clipboard_changed);
                0
            }
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
                crate::pulse::SYSTEM_CHANGED.store(true, Ordering::Relaxed);
                0
            }
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }

    const ALT_DOWN: u32 = WM_APP + 1;
    const ALT_UP: u32 = WM_APP + 2;
    const REHOOK: u32 = WM_APP + 3;
    const UNHOOK: u32 = WM_APP + 4;
    const PANEL_TURNED: u32 = WM_APP + 5;
    const PRESSED: u32 = WM_APP + 6;

    pub const IPC: &str = "LaneKitControl";

    pub fn install() {
        std::thread::Builder::new().name("hooks".into()).spawn(|| unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let name = p::wide(IPC);
            let wc = WNDCLASSW { lpfnWndProc: Some(ipc_proc), hInstance: inst, lpszClassName: name.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let w = CreateWindowExW(WS_EX_TOOLWINDOW, name.as_ptr(), name.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null_mut());
            windows_sys::Win32::System::DataExchange::AddClipboardFormatListener(w);
            HOOKS.store(GetCurrentThreadId(), Ordering::SeqCst);
            // foreground, minimise, show/hide, move, cloak
            for (a, b) in [(0x0003, 0x0003), (0x0016, 0x0017), (0x8000, 0x8003), (0x800B, 0x800C), (0x8017, 0x8018)] {
                SetWinEventHook(a, b, null_mut(), Some(event_proc), 0, 0, 2 /* out of context, skip own process */);
            }
            mouse_hook(); // the panel may have been opened before this thread could be told
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                match msg.message {
                    ALT_DOWN => {
                        ALT.set(true);
                        mouse_hook();
                    }
                    ALT_UP if DRAG.get().is_none() => {
                        ALT.set(false);
                        mouse_hook();
                    }
                    ALT_UP => {}
                    PANEL_TURNED => {
                        // the release of Alt can go missing, see watch_alt
                        if DRAG.get().is_none() && !p::key_down(0x12) {
                            ALT.set(false);
                        }
                        mouse_hook();
                    }
                    PRESSED => {
                        // on a thread of its own: this one must stay free for the mouse
                        let (at, when) = ((msg.wParam as i32, msg.lParam as i32), std::time::Instant::now());
                        std::thread::spawn(move || crate::pulse::pressed(at, when));
                    }
                    _ => { DispatchMessageW(&msg); }
                }
            }
        }).unwrap();
        std::thread::Builder::new().name("keys".into()).spawn(|| unsafe {
            // Windows gives this hook a deadline; it must run even when the CPU is full
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            KEYS.store(GetCurrentThreadId(), Ordering::SeqCst);
            hook();
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                match msg.message {
                    WM_TIMER => alt_lost(),
                    REHOOK => hook(),
                    UNHOOK => { UnhookWindowsHookEx(HOOK.replace(0) as HHOOK); }
                    _ => {}
                }
            }
        }).unwrap();
    }
    unsafe fn hook() {
        let old = HOOK.replace(SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), GetModuleHandleW(std::ptr::null()), 0) as isize);
        if old != 0 {
            UnhookWindowsHookEx(old as HHOOK);
        }
    }

    /// Called with every heartbeat. Alt or Win is down but the hook never heard it:
    /// Windows has dropped the hook, which it does without a word. Put it back.
    pub fn check() {
        if ![0x12, 0x5B, 0x5C].into_iter().any(p::key_down) {
            HEARD.store(false, Ordering::Relaxed);
        } else if !HEARD.swap(true, Ordering::Relaxed) {
            // The hook always hears a key before Windows counts it as down, so once is enough.
            unsafe { PostThreadMessageW(KEYS.load(Ordering::Relaxed), REHOOK, 0, 0) };
            switch::note("the keyboard hook was gone -> installed again");
            crate::shared::log('w', crate::theme::tr("Windows melepas pendengar keyboard, sudah dipasang lagi", "Windows had dropped the keyboard hook, it is back"));
        }
    }
    /// For the tests: lose the hook the way Windows does it.
    pub fn lose_hook() {
        unsafe { PostThreadMessageW(KEYS.load(Ordering::Relaxed), UNHOOK, 0, 0) };
    }

    /// Hand a command to the LaneKit that is already running.
    pub fn send_command(cmd: &str) -> bool {
        unsafe {
            let n = p::wide(IPC);
            let h = FindWindowW(n.as_ptr(), n.as_ptr());
            if h.is_null() {
                return false;
            }
            let c = COPYDATASTRUCT { dwData: 1, cbData: cmd.len() as u32, lpData: cmd.as_ptr() as *mut _ };
            AllowSetForegroundWindow(0xFFFF_FFFF);
            let mut out = 0usize;
            SendMessageTimeoutW(h, WM_COPYDATA, 0, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut out) != 0
        }
    }
}
pub use imp::{check, install, lose_hook, send_command, watch_panel};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_parses_and_is_unique() {
        let cfg = Config { plugin_zoom: true, ..Default::default() };
        let t = build(&cfg);
        for d in DEFAULTS {
            assert!(parse(d.key).is_some(), "{} does not parse", d.key);
        }
        for (i, (c, a)) in t.keys.iter().enumerate() {
            assert!(!t.keys[..i].iter().any(|(o, _)| o == c), "{c:?} bound twice, second is {a:?}");
        }
    }

    #[test]
    fn names_round_trip() {
        for d in DEFAULTS {
            let c = parse(d.key).unwrap();
            assert_eq!(parse(&chord_name(c).unwrap()), Some(c));
        }
    }

    #[test]
    fn overrides_and_disabled() {
        let mut cfg = Config::default();
        cfg.keys.insert("search".into(), "Ctrl+Alt+F5".into());
        cfg.keys.insert("close".into(), "disabled".into());
        let t = build(&cfg);
        let hit = |s: &str| t.keys.iter().find(|(c, _)| *c == parse(s).unwrap()).map(|x| x.1);
        assert_eq!(hit("Ctrl+Alt+F5"), Some(Action::Search));
        assert_eq!(hit("Alt+Space"), None);
        assert_eq!(hit("Alt+Shift+Q"), None);
    }
}
