//! An app's own tray menu, opened from LaneKit's list.
//!
//! Explorer keeps to itself where a tray icon sends its clicks, and nothing is put into
//! Explorer to find out. Windows has a public way for a new taskbar to learn it: the message
//! "TaskbarCreated" asks a program to introduce its icon again. So for a moment one of our
//! windows stands in front of the taskbar, that one program is asked, and its answer says
//! where the clicks go. Everything else that arrives meanwhile is handed on to Explorer.

use crate::platform as p;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// What a program sends to the taskbar. Handles are 32 bits here, also for 64 bit programs.
#[repr(C)]
#[derive(Clone, Copy)]
struct Nid {
    size: u32,
    hwnd: u32,
    id: u32,
    flags: u32,
    cb: u32,
    icon: u32,
    tip: [u16; 128],
    state: u32,
    mask: u32,
    info: [u16; 256],
    ver: u32,
    title: [u16; 64],
    iflags: u32,
    guid: GUID,
    balloon: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Said {
    magic: u32,
    what: u32,
    n: Nid,
}
const ADD: u32 = 0;
const MODIFY: u32 = 1;
const VERSION: u32 = 4;
const HAS_CALLBACK: u32 = 1;
const HAS_GUID: u32 = 0x20;

/// Where the clicks on an icon go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    hwnd: isize,
    id: u32,
    msg: u32,
    ver: u32,
}

#[derive(Default)]
struct Desk {
    taskbar: isize,
    pids: Vec<u32>,
    got: Vec<Line>,
}
static DESK: Mutex<Option<Desk>> = Mutex::new(None);
/// Programs that answered, and where; programs that did not.
static LINES: Mutex<Option<HashMap<String, Line>>> = Mutex::new(None);
/// (how often it was asked; one that is just starting may answer the second time)
static SILENT: Mutex<Option<HashMap<String, u8>>> = Mutex::new(None);
/// The program whose menu is on its way.
static ASKING: Mutex<String> = Mutex::new(String::new());

fn h(x: isize) -> HWND {
    x as HWND
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// An icon in Windows' own list of tray icons.
pub struct Icon {
    pub path: String,
    pub id: Option<u32>,
    pub guid: Option<GUID>,
}
fn on_taskbar(hwnd: isize, id: u32, guid: Option<GUID>) -> bool {
    unsafe {
        let mut n: NOTIFYICONIDENTIFIER = std::mem::zeroed();
        n.cbSize = std::mem::size_of_val(&n) as u32;
        match guid {
            Some(g) => n.guidItem = g,
            None => (n.hWnd, n.uID) = (h(hwnd), id),
        }
        let mut r = std::mem::zeroed();
        Shell_NotifyIconGetRect(&n, &mut r) >= 0
    }
}
/// Top windows and the unseen ones that only take messages.
fn windows() -> Vec<(isize, u32)> {
    let mut v: Vec<isize> = p::all_top_windows();
    let mut w = std::ptr::null_mut();
    loop {
        w = unsafe { FindWindowExW(HWND_MESSAGE, w, std::ptr::null(), std::ptr::null()) };
        if w.is_null() || v.len() > 20_000 {
            break;
        }
        v.push(w as isize);
    }
    v.into_iter().map(|w| (w, p::window_pid(w))).collect()
}

/// Which of these running programs (path in lower case, process) have an icon in the tray now
/// and can be asked for its menu.
pub fn with_menu(icons: &[Icon], running: &[(u32, String)]) -> HashSet<String> {
    let silent = SILENT.lock().unwrap().clone().unwrap_or_default();
    let wins = windows();
    let mut out = HashSet::new();
    for i in icons {
        let path = i.path.to_lowercase();
        if out.contains(&path) || silent.get(&path).is_some_and(|n| *n > 1) || !running.iter().any(|r| r.1 == path) {
            continue;
        }
        let mine = || wins.iter().filter(|w| running.iter().any(|r| r.0 == w.1 && r.1 == path));
        if i.guid.is_some_and(|g| on_taskbar(0, 0, Some(g))) || i.id.is_some_and(|id| mine().any(|w| on_taskbar(w.0, id, None))) {
            out.insert(path);
        }
    }
    out
}
pub fn asking(path: &str) -> bool {
    ASKING.lock().unwrap().eq_ignore_ascii_case(path)
}

/// What to do with a message to the taskbar: the answer to give, or None to let Explorer answer.
fn hear(d: &mut Desk, s: &Said, pid: u32, has: bool) -> Option<isize> {
    if !d.pids.contains(&pid) {
        return None;
    }
    let (hwnd, id) = (s.n.hwnd as i32 as isize, s.n.id);
    let at = d.got.iter().position(|l| l.hwnd == hwnd && l.id == id);
    match (s.what, at) {
        (ADD | MODIFY, _) if s.n.flags & HAS_CALLBACK != 0 => {
            let l = Line { hwnd, id, msg: s.n.cb, ver: at.map_or(0, |i| d.got[i].ver) };
            match at {
                Some(i) => d.got[i] = l,
                None => d.got.push(l),
            }
        }
        (VERSION, Some(i)) => d.got[i].ver = s.n.ver,
        _ => {}
    }
    match s.what {
        // Explorer would refuse a second one, and the program would give up its icon
        ADD if has => Some(1),
        // it tries whether its icon is still there; "no" makes it introduce itself
        MODIFY if at.is_none() && s.n.flags & HAS_CALLBACK == 0 => Some(0),
        _ => None,
    }
}

unsafe extern "system" fn desk(w: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    if m != WM_COPYDATA {
        return DefWindowProcW(w, m, a, l);
    }
    let on = |answer: &mut usize| {
        let bar = DESK.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |d| d.taskbar);
        SendMessageTimeoutW(h(bar), m, a, l, SMTO_ABORTIFHUNG, 1500, answer);
    };
    let mut answer = 0usize;
    let c = &*(l as *const COPYDATASTRUCT);
    if c.dwData == 1 && c.cbData as usize >= 8 + 24 && !c.lpData.is_null() {
        let mut s: Said = std::mem::zeroed();
        std::ptr::copy_nonoverlapping(c.lpData as *const u8, &mut s as *mut Said as *mut u8, (c.cbData as usize).min(std::mem::size_of::<Said>()));
        let hwnd = s.n.hwnd as i32 as isize;
        let has = on_taskbar(hwnd, s.n.id, (s.n.flags & HAS_GUID != 0).then_some(s.n.guid));
        let say = DESK.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|d| hear(d, &s, p::window_pid(hwnd), has));
        if let Some(say) = say {
            if s.what == MODIFY {
                on(&mut answer); // the change itself still has to arrive
            }
            return say;
        }
    }
    on(&mut answer);
    answer as LRESULT
}

fn pump(until: impl Fn() -> bool, ms: u64) {
    let t = std::time::Instant::now();
    let mut m: MSG = unsafe { std::mem::zeroed() };
    while (t.elapsed().as_millis() as u64) < ms && !until() {
        while unsafe { PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&m) };
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
}

/// Ask one program where its icon sends its clicks. At most a second.
fn ask(pids: &[u32]) -> Option<Line> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let name = wide("Shell_TrayWnd");
        let bar = p::taskbar();
        if bar == 0 {
            return None;
        }
        *DESK.lock().unwrap() = Some(Desk { taskbar: bar, pids: pids.to_vec(), got: vec![] });
        let inst = GetModuleHandleW(std::ptr::null());
        let mut c: WNDCLASSW = std::mem::zeroed();
        (c.lpfnWndProc, c.hInstance, c.lpszClassName) = (Some(desk as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), inst, name.as_ptr());
        RegisterClassW(&c);
        let w = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
        if w.is_null() {
            return None;
        }
        SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        if FindWindowW(name.as_ptr(), std::ptr::null()) == w {
            let made = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            for (x, pid) in windows() {
                if pids.contains(&pid) {
                    PostMessageW(h(x), made, 0, 0);
                }
            }
            pump(|| DESK.lock().unwrap().as_ref().is_some_and(|d| !d.got.is_empty()), 900);
            // the version comes right behind, and other icons of the same program
            pump(|| false, 150);
        }
        DestroyWindow(w);
        pump(|| false, 10);
    }
    let got = DESK.lock().unwrap().take()?.got;
    got.iter().find(|l| on_taskbar(l.hwnd, l.id, None)).or(got.first()).copied()
}

/// The right click on the icon, where the pointer is.
fn click(l: Line) -> bool {
    unsafe {
        let mut q: POINT = std::mem::zeroed();
        GetCursorPos(&mut q);
        let send = |m: u32| match l.ver {
            4.. => PostMessageW(h(l.hwnd), l.msg, ((q.y as u16 as usize) << 16) | q.x as u16 as usize, (m | (l.id & 0xFFFF) << 16) as isize) != 0,
            _ => PostMessageW(h(l.hwnd), l.msg, l.id as usize, m as isize) != 0,
        };
        // only the program in front may put another in front, and a menu needs that to close again
        p::tap_dummy_key();
        AllowSetForegroundWindow(p::window_pid(l.hwnd));
        let ok = send(WM_RBUTTONDOWN) & send(WM_RBUTTONUP);
        ok && (l.ver < 3 || send(WM_CONTEXTMENU))
    }
}

/// Open the menu of a program. `ready` runs once it is known that there is one to open.
pub fn open(path: &str, ready: impl FnOnce() + Send + 'static, silent: impl FnOnce() + Send + 'static) {
    let path = path.to_lowercase();
    {
        let mut a = ASKING.lock().unwrap();
        if !a.is_empty() {
            return;
        }
        *a = path.clone();
    }
    std::thread::spawn(move || {
        let file = path.rsplit('\\').next().unwrap_or("").to_string();
        let pids: Vec<u32> = p::processes(|n| n == file).into_iter().filter(|q| q.1.eq_ignore_ascii_case(&path)).map(|q| q.0).collect();
        let known = LINES.lock().unwrap().as_ref().and_then(|l| l.get(&path).copied()).filter(|l| pids.contains(&p::window_pid(l.hwnd)));
        let line = known.or_else(|| ask(&pids));
        if let Some(l) = line {
            LINES.lock().unwrap().get_or_insert_with(HashMap::new).insert(path, l);
            ready();
            // the list has to be gone, or its going takes the menu with it
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(12));
                if !crate::fx::placed() {
                    break;
                }
            }
            click(l);
        } else {
            *SILENT.lock().unwrap().get_or_insert_with(HashMap::new).entry(path).or_default() += 1;
            silent();
        }
        ASKING.lock().unwrap().clear();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(what: u32, flags: u32, cb: u32, ver: u32) -> Said {
        let mut s: Said = unsafe { std::mem::zeroed() };
        (s.what, s.n.hwnd, s.n.id, s.n.flags, s.n.cb, s.n.ver) = (what, 0x90, 7, flags, cb, ver);
        s
    }
    #[test]
    fn the_layout_is_the_one_windows_sends() {
        assert_eq!(std::mem::size_of::<Nid>(), 956);
        assert_eq!(std::mem::offset_of!(Nid, ver), 800);
    }
    #[test]
    fn a_program_introduces_its_icon() {
        let mut d = Desk { taskbar: 1, pids: vec![5], got: vec![] };
        // first it tries to change the icon: no, there is none
        assert_eq!(hear(&mut d, &said(MODIFY, 2, 0, 0), 5, true), Some(0));
        // then it introduces it; Explorer has it already and is left alone
        assert_eq!(hear(&mut d, &said(ADD, 7, 0x8001, 0), 5, true), Some(1));
        assert_eq!(hear(&mut d, &said(VERSION, 0, 0, 4), 5, true), None);
        assert_eq!(d.got, [Line { hwnd: 0x90, id: 7, msg: 0x8001, ver: 4 }]);
        // later changes go on to Explorer
        assert_eq!(hear(&mut d, &said(MODIFY, 2, 0, 0), 5, true), None);
    }
    #[test]
    fn everyone_else_talks_to_explorer() {
        let mut d = Desk { taskbar: 1, pids: vec![5], got: vec![] };
        for what in 0..5 {
            assert_eq!(hear(&mut d, &said(what, 7, 0x8001, 0), 6, true), None);
        }
        assert!(d.got.is_empty());
        // an icon Explorer does not have is given to it
        assert_eq!(hear(&mut d, &said(ADD, 7, 0x8001, 0), 5, false), None);
    }
}
