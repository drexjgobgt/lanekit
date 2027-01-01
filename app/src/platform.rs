//! Thin wrappers over the Windows calls the shell needs: windows, monitors,
//! battery/CPU/RAM, launching programs and moving other apps' windows.

#![allow(clippy::missing_safety_doc)]

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Rect {
    pub fn w(&self) -> i32 {
        self.r - self.l
    }
    pub fn h(&self) -> i32 {
        self.b - self.t
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        self.l < o.r && o.l < self.r && self.t < o.b && o.t < self.b
    }
    pub fn near(&self, o: &Rect, tol: i32) -> bool {
        (self.l - o.l).abs() <= tol
            && (self.t - o.t).abs() <= tol
            && (self.r - o.r).abs() <= tol
            && (self.b - o.b).abs() <= tol
    }
}

#[derive(Clone, Debug)]
pub struct WinInfo {
    pub hwnd: isize,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Dwm::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Networking::WinInet::InternetGetConnectedState;
    use windows_sys::Win32::System::Power::*;
    use windows_sys::Win32::System::SystemInformation::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    fn h(x: isize) -> HWND {
        x as HWND
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn from_rect(r: RECT) -> Rect {
        Rect { l: r.left, t: r.top, r: r.right, b: r.bottom }
    }

    pub fn own_pid() -> u32 {
        unsafe { GetCurrentProcessId() }
    }

    /// Seconds since the last key press or mouse move.
    pub fn untouched() -> u32 {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        let mut i = LASTINPUTINFO { cbSize: 8, dwTime: 0 };
        unsafe { if GetLastInputInfo(&mut i) == 0 { 0 } else { GetTickCount().wrapping_sub(i.dwTime) / 1000 } }
    }

    pub fn cursor_pos() -> (i32, i32) {
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        (p.x, p.y)
    }

    fn monitor_info_for(mon: HMONITOR) -> (Rect, Rect) {
        let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        unsafe { GetMonitorInfoW(mon, &mut mi) };
        (from_rect(mi.rcMonitor), from_rect(mi.rcWork))
    }

    /// (monitor rect, work area) of the primary monitor, in physical pixels.
    /// Pixels per point on the main screen. The hidden main window can keep an old scale
    /// for a while after the screen has changed, so Windows is asked.
    pub fn primary_scale() -> f32 {
        use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        let (mut x, mut y) = (0, 0);
        let m = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        if unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) } == 0 && x > 0 { x as f32 / 96.0 } else { 1.0 }
    }

    pub fn primary_monitor() -> (Rect, Rect) {
        let mon = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        monitor_info_for(mon)
    }

    pub fn monitor_of(hwnd: isize) -> (Rect, Rect) {
        let mon = unsafe { MonitorFromWindow(h(hwnd), MONITOR_DEFAULTTONEAREST) };
        monitor_info_for(mon)
    }

    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow() as isize }
    }

    pub fn window_pid(hwnd: isize) -> u32 {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h(hwnd), &mut pid) };
        pid
    }

    pub fn class_name(hwnd: isize) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetClassNameW(h(hwnd), buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    pub fn title(hwnd: isize) -> String {
        let len = unsafe { GetWindowTextLengthW(h(hwnd)) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = unsafe { GetWindowTextW(h(hwnd), buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    pub fn is_cloaked(hwnd: isize) -> bool {
        let mut cloaked: u32 = 0;
        let hr = unsafe {
            DwmGetWindowAttribute(
                h(hwnd),
                DWMWA_CLOAKED as u32,
                &mut cloaked as *mut u32 as *mut c_void,
                4,
            )
        };
        hr == 0 && cloaked != 0
    }

    /// Is this the title of Windows' Task View, in the language Windows speaks?
    pub fn is_task_view(title: &str) -> bool {
        use windows_sys::Win32::System::LibraryLoader::*;
        static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let name = NAME.get_or_init(|| unsafe {
            let m = LoadLibraryExW(wide("twinui.pcshell.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE | LOAD_LIBRARY_SEARCH_SYSTEM32);
            if m.is_null() {
                return String::new();
            }
            let mut b = [0u16; 128];
            let n = LoadStringW(m, 1512, b.as_mut_ptr(), b.len() as i32);
            FreeLibrary(m);
            String::from_utf16_lossy(&b[..n.max(0) as usize])
        });
        !title.is_empty() && (title == name || matches!(title, "Task View" | "Tampilan Tugas"))
    }

    /// In automated tests, only windows whose title starts with this are touched.
    pub fn test_title() -> Option<&'static str> {
        static T: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        T.get_or_init(|| std::env::var("LANEKIT_TEST_TITLE").ok()).as_deref()
    }

    /// Is this a normal app window a person would switch to?
    pub fn is_app_window(hwnd: isize, include_hidden: bool) -> bool {
        unsafe {
            let hw = h(hwnd);
            // First of all: asking one of our own windows for its title waits for the UI
            // thread. The callers hold a lock, and the UI thread may be waiting for that.
            if window_pid(hwnd) == own_pid() {
                return false;
            }
            if !include_hidden && IsWindowVisible(hw) == 0 {
                return false;
            }
            if !GetWindow(hw, GW_OWNER).is_null() {
                return false;
            }
            let ex = GetWindowLongPtrW(hw, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW != 0 {
                return false;
            }
            if GetWindowTextLengthW(hw) == 0 {
                return false;
            }
            if !include_hidden && is_cloaked(hwnd) {
                return false;
            }
            let cls = class_name(hwnd);
            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
            if let Some(t) = test_title() {
                return title(hwnd).starts_with(t);
            }
            true
        }
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp as *mut Vec<isize>);
        v.push(hwnd as isize);
        1
    }

    pub fn all_top_windows() -> Vec<isize> {
        let mut v: Vec<isize> = Vec::new();
        unsafe { EnumWindows(Some(enum_cb), &mut v as *mut Vec<isize> as LPARAM) };
        v
    }

    /// Visible app windows in z-order (front first).
    pub fn list_windows() -> Vec<WinInfo> {
        all_top_windows()
            .into_iter()
            .filter(|&w| is_app_window(w, false))
            .map(|w| WinInfo { hwnd: w })
            .collect()
    }

    /// A window that nobody can see, or that lets every click through, such as the
    /// layer a game or a recorder lays over the whole screen. It is no reason to make way.
    pub fn unseen(hwnd: isize) -> bool {
        unsafe {
            let ex = GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE) as u32;
            let (mut a, mut how, mut r) = (255u8, 0u32, std::mem::zeroed::<RECT>());
            ex & WS_EX_LAYERED != 0 && (ex & WS_EX_TRANSPARENT != 0 || GetLayeredWindowAttributes(h(hwnd), std::ptr::null_mut(), &mut a, &mut how) != 0 && how & LWA_ALPHA != 0 && a == 0)
                || windows_sys::Win32::Graphics::Gdi::GetWindowRgnBox(h(hwnd), &mut r) == 1
        }
    }

    pub fn is_window(hwnd: isize) -> bool {
        unsafe { IsWindow(h(hwnd)) != 0 }
    }

    pub fn is_minimized(hwnd: isize) -> bool {
        unsafe { IsIconic(h(hwnd)) != 0 }
    }

    pub fn is_maximized(hwnd: isize) -> bool {
        unsafe { IsZoomed(h(hwnd)) != 0 }
    }

    pub fn window_rect(hwnd: isize) -> Rect {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(h(hwnd), &mut r) };
        from_rect(r)
    }

    /// The visible frame (without the invisible resize borders).
    pub fn frame_rect(hwnd: isize) -> Rect {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        let hr = unsafe {
            DwmGetWindowAttribute(
                h(hwnd),
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                &mut r as *mut RECT as *mut c_void,
                std::mem::size_of::<RECT>() as u32,
            )
        };
        if hr == 0 {
            from_rect(r)
        } else {
            window_rect(hwnd)
        }
    }

    /// Place a window so that its *visible frame* lands exactly on `target`.
    pub fn place_frame(hwnd: isize, target: Rect) {
        unsafe {
            if IsZoomed(h(hwnd)) != 0 || IsIconic(h(hwnd)) != 0 {
                if answers(hwnd) { ShowWindow(h(hwnd), SW_RESTORE) } else { ShowWindowAsync(h(hwnd), SW_RESTORE) };
            }
            let wr = window_rect(hwnd);
            let fr = frame_rect(hwnd);
            let (dl, dt, dr, db) = (fr.l - wr.l, fr.t - wr.t, wr.r - fr.r, wr.b - fr.b);
            SetWindowPos(
                h(hwnd),
                std::ptr::null_mut(),
                target.l - dl,
                target.t - dt,
                target.w() + dl + dr,
                target.h() + dt + db,
                SWP_NOZORDER | SWP_NOACTIVATE | if answers(hwnd) { 0 } else { SWP_ASYNCWINDOWPOS },
            );
        }
    }

    pub fn minimize(hwnd: isize) {
        unsafe { if answers(hwnd) { ShowWindow(h(hwnd), SW_MINIMIZE) } else { ShowWindowAsync(h(hwnd), SW_MINIMIZE) } };
    }

    pub fn close(hwnd: isize) {
        unsafe { PostMessageW(h(hwnd), WM_CLOSE, 0, 0) };
    }

    pub fn is_topmost(hwnd: isize) -> bool {
        let ex = unsafe { GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE) } as u32;
        ex & WS_EX_TOPMOST != 0
    }

    pub fn set_topmost(hwnd: isize, on: bool) {
        unsafe {
            SetWindowPos(
                h(hwnd),
                if on { HWND_TOPMOST } else { HWND_NOTOPMOST },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS, // never waits for the app
            );
        }
    }

    /// A window that is already layered paints its own transparency; ours would break it.
    pub fn fadable(hwnd: isize) -> bool {
        unsafe { GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE) as u32 & WS_EX_LAYERED == 0 }
    }
    /// Give another app's window an opacity in percent. 100 takes the layer away again.
    /// Changing the style waits for that app, so one that hangs is left alone.
    pub fn fade(hwnd: isize, percent: u32) -> bool {
        unsafe {
            if !answers(hwnd) {
                return false;
            }
            let ex = GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE);
            let bit = WS_EX_LAYERED as isize;
            if percent >= 100 {
                SetLayeredWindowAttributes(h(hwnd), 0, 255, LWA_ALPHA);
                SetWindowLongPtrW(h(hwnd), GWL_EXSTYLE, ex & !bit);
                use windows_sys::Win32::Graphics::Gdi::*;
                RedrawWindow(h(hwnd), std::ptr::null(), std::ptr::null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
                return true;
            }
            if ex & bit == 0 {
                SetWindowLongPtrW(h(hwnd), GWL_EXSTYLE, ex | bit);
            }
            SetLayeredWindowAttributes(h(hwnd), 0, (percent * 255 / 100) as u8, LWA_ALPHA) != 0
        }
    }
    pub fn show_no_activate(hwnd: isize) {
        unsafe { ShowWindow(h(hwnd), SW_SHOWNA) };
    }

    pub fn is_visible(hwnd: isize) -> bool {
        unsafe { IsWindowVisible(h(hwnd)) != 0 }
    }

    /// Bring a window to the front, working around the foreground lock.
    /// Does the window react right now?
    pub fn answers(hwnd: isize) -> bool {
        let mut r = 0usize;
        unsafe { SendMessageTimeoutW(h(hwnd), WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 60, &mut r) != 0 }
    }
    pub fn activate(hwnd: isize) {
        unsafe {
            let hw = h(hwnd);
            if IsIconic(hw) != 0 {
                if answers(hwnd) { ShowWindow(hw, SW_RESTORE) } else { ShowWindowAsync(hw, SW_RESTORE) };
            }
            // Whoever sent the last input may choose the front window. Nothing here waits
            // for another app, so one that hangs cannot take LaneKit down with it.
            tap_dummy_key();
            SetForegroundWindow(hw);
            let fg = GetForegroundWindow();
            if fg == hw || !answers(fg as isize) || !answers(hwnd) {
                return;
            }
            let fg_thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let me = GetCurrentThreadId();
            let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, 1) != 0;
            BringWindowToTop(hw);
            SetForegroundWindow(hw);
            if attached {
                AttachThreadInput(me, fg_thread, 0);
            }
        }
    }

    /// Tap an unassigned key so a swallowed Win-combo doesn't open the Start menu.
    pub fn tap_dummy_key() {
        unsafe {
            let mut inputs: [INPUT; 2] = std::mem::zeroed();
            for (i, inp) in inputs.iter_mut().enumerate() {
                inp.r#type = INPUT_KEYBOARD;
                inp.Anonymous.ki = KEYBDINPUT {
                    wVk: 0xE8,
                    wScan: 0,
                    dwFlags: if i == 1 { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: super::MAGIC,
                };
            }
            SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    /// winit asks Windows for raw keyboard and mouse input. While one of our own windows
    /// has the focus, Windows then hands the keys to that and skips our keyboard hook, so
    /// Alt+Tab and Win+Tab went to Windows. Nothing here uses raw input: give it back.
    pub fn drop_raw_input() {
        use windows_sys::Win32::UI::Input::*;
        let d = [2u16, 6].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() });
        unsafe { RegisterRawInputDevices(d.as_ptr(), 2, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    }

    /// Press Win+D (Windows' own "show desktop" toggle).
    pub fn send_win_d() {
        unsafe {
            let keys: [(u16, bool); 4] = [(0x5B, false), (0x44, false), (0x44, true), (0x5B, true)];
            let mut inputs: [INPUT; 4] = std::mem::zeroed();
            for (inp, (vk, up)) in inputs.iter_mut().zip(keys) {
                inp.r#type = INPUT_KEYBOARD;
                inp.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: super::MAGIC };
            }
            SendInput(4, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn key_down(vk: u16) -> bool {
        unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
    }

    pub fn battery() -> Option<(u8, bool)> {
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return None;
        }
        if s.BatteryFlag == 128 || s.BatteryLifePercent == 255 {
            return None; // no battery
        }
        Some((s.BatteryLifePercent, s.ACLineStatus == 1))
    }

    pub fn memory_load() -> u32 {
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        unsafe { GlobalMemoryStatusEx(&mut m) };
        m.dwMemoryLoad
    }

    /// (idle, kernel, user) in 100ns units.
    pub fn cpu_times() -> (u64, u64, u64) {
        let mut i: FILETIME = unsafe { std::mem::zeroed() };
        let mut k: FILETIME = unsafe { std::mem::zeroed() };
        let mut u: FILETIME = unsafe { std::mem::zeroed() };
        unsafe { GetSystemTimes(&mut i, &mut k, &mut u) };
        let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        (f(i), f(k), f(u))
    }

    pub fn online() -> bool {
        let mut flags = 0u32;
        unsafe { InternetGetConnectedState(&mut flags, 0) != 0 }
    }

    pub fn browser() -> String {
        default_browser_exe().unwrap_or_else(|| "msedge.exe".into())
    }
    fn default_browser_exe() -> Option<String> {
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ext = wide(".html");
        let hr = unsafe {
            AssocQueryStringW(
                ASSOCF_NONE as u32,
                ASSOCSTR_EXECUTABLE,
                ext.as_ptr(),
                std::ptr::null(),
                buf.as_mut_ptr(),
                &mut len,
            )
        };
        if hr != 0 {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize]);
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    fn shell_open(file: &str, args: &str) -> bool {
        let op = wide("open");
        let f = wide(file);
        let a = wide(args);
        let r = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                f.as_ptr(),
                if args.is_empty() { std::ptr::null() } else { a.as_ptr() },
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        r as isize > 32
    }

    /// Resolve the special tokens and launch.
    pub fn launch(command: &str) -> bool {
        if let Some(m) = crate::macros::read(command) {
            return match m {
                Ok(s) => { std::thread::spawn(move || crate::macros::play(&s)); true }
                Err(e) => { crate::shared::log('e', format!("macro: {e}")); false }
            };
        }
        let cmd = std::env::var("LOCALAPPDATA").ok();
        match command {
            "@files" => shell_open("explorer.exe", ""),
            "@terminal" => {
                if let Some(l) = cmd {
                    let wt = format!("{l}\\Microsoft\\WindowsApps\\wt.exe");
                    if std::path::Path::new(&wt).exists() && shell_open(&wt, "") {
                        return true;
                    }
                }
                shell_open("cmd.exe", "")
            }
            "@browser" => match default_browser_exe() {
                Some(exe) => shell_open(&exe, ""),
                None => shell_open("msedge.exe", ""),
            },
            other => shell_open(&expand_env(other), ""),
        }
    }

    pub fn expand_env(s: &str) -> String {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = rest.find('%') {
            out.push_str(&rest[..i]);
            let after = &rest[i + 1..];
            if let Some(j) = after.find('%') {
                let name = &after[..j];
                out.push_str(&std::env::var(name).unwrap_or_default());
                rest = &after[j + 1..];
            } else {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
        out.push_str(rest);
        out
    }
}

pub use imp::*;

// ------------------------------------------------------------ additions v0.7

#[cfg(windows)]
mod ext {
    use super::*;
    use egui::ColorImage;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Dwm::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Marks key events LaneKit sends itself, so its own hook lets them pass.
    pub const MAGIC: usize = 0x4C4B_1701;

    fn h(x: isize) -> HWND {
        x as HWND
    }
    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn reg_dword(path: &str, name: &str) -> Option<u32> {
        let (mut v, mut n) = (0u32, 4u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut v as *mut _ as *mut c_void, &mut n) };
        (r == 0).then_some(v)
    }
    pub fn reg_qword(path: &str, name: &str) -> Option<u64> {
        let (mut v, mut n) = (0u64, 8u32);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_QWORD, std::ptr::null_mut(), &mut v as *mut _ as *mut c_void, &mut n) };
        (r == 0).then_some(v)
    }
    /// The names of the keys below this one.
    pub fn reg_keys(path: &str) -> Vec<String> {
        let mut v = vec![];
        unsafe {
            let mut k: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, KEY_READ, &mut k) != 0 {
                return v;
            }
            for i in 0.. {
                let mut name = [0u16; 256];
                let mut n = name.len() as u32;
                if RegEnumKeyExW(k, i, name.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                    break;
                }
                v.push(String::from_utf16_lossy(&name[..n as usize]));
            }
            RegCloseKey(k);
        }
        v
    }
    /// Sleep until something below this key changes, or so long. False: there is no such key.
    pub fn reg_wait(path: &str, ms: u32) -> bool {
        unsafe {
            let mut k: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, wide(path).as_ptr(), 0, KEY_NOTIFY, &mut k) != 0 {
                return false;
            }
            let bell = CreateEventW(std::ptr::null(), 0, 0, std::ptr::null());
            let ok = !bell.is_null() && RegNotifyChangeKeyValue(k, 1, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME, bell, 1) == 0;
            if ok {
                WaitForSingleObject(bell, ms);
            }
            RegCloseKey(k);
            if !bell.is_null() {
                CloseHandle(bell);
            }
            ok
        }
    }

    /// The window of the desktop with its icons.
    fn desktop() -> HWND {
        unsafe {
            let (view, main) = (wide("SHELLDLL_DefView"), FindWindowW(wide("Progman").as_ptr(), std::ptr::null()));
            if !FindWindowExW(main, std::ptr::null_mut(), view.as_ptr(), std::ptr::null()).is_null() {
                return main;
            }
            // on some versions of Windows the icons live in another window
            let mut w: HWND = std::ptr::null_mut();
            loop {
                w = FindWindowExW(std::ptr::null_mut(), w, wide("WorkerW").as_ptr(), std::ptr::null());
                if w.is_null() {
                    return main;
                }
                if !FindWindowExW(w, std::ptr::null_mut(), view.as_ptr(), std::ptr::null()).is_null() {
                    return w;
                }
            }
        }
    }
    /// Lay our window on the desktop: over the icons, under every app. Win+D lifts the desktop over
    /// what lies there, so this is looked after. True when it had to be moved.
    pub fn on_desktop(hwnd: isize) -> bool {
        unsafe {
            let d = desktop();
            if d.is_null() {
                return false;
            }
            let mut w = GetWindow(h(hwnd), GW_HWNDNEXT);
            while !w.is_null() && w != d {
                w = GetWindow(w, GW_HWNDNEXT);
            }
            if w == d {
                return false;
            }
            let above = GetWindow(d, GW_HWNDPREV);
            SetWindowPos(h(hwnd), if above.is_null() { HWND_TOP } else { above }, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) != 0
        }
    }
    /// How wide the columns of icons on the desktop are, in pixels, counted from the left.
    pub fn icons_wide() -> i32 {
        unsafe {
            let view = FindWindowExW(desktop(), std::ptr::null_mut(), wide("SHELLDLL_DefView").as_ptr(), std::ptr::null());
            let list = FindWindowExW(view, std::ptr::null_mut(), wide("SysListView32").as_ptr(), std::ptr::null());
            if list.is_null() || IsWindowVisible(list) == 0 {
                return 0;
            }
            let ask = |m: u32| { let mut r = 0usize; SendMessageTimeoutW(list, m, 0, 0, SMTO_ABORTIFHUNG, 300, &mut r); r as u32 };
            let (many, each) = (ask(0x1004) as i32, ask(0x1033)); // LVM_GETITEMCOUNT, LVM_GETITEMSPACING
            let (w, t) = ((each & 0xFFFF) as i32, (each >> 16) as i32);
            if many == 0 || w == 0 || t == 0 {
                return 0;
            }
            let rows = (window_rect(list as isize).h() / t).max(1);
            (many + rows - 1) / rows * w
        }
    }
    pub fn system_accent() -> Option<(u8, u8, u8)> {
        reg_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor").map(|v| (v as u8, (v >> 8) as u8, (v >> 16) as u8))
    }
    pub fn apps_use_light_theme() -> bool {
        reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(1)
    }
    pub fn animations_enabled() -> bool {
        // tests can measure the effects without changing the Windows setting
        if std::env::var_os("LANEKIT_FX").is_some() {
            return true;
        }
        let mut on: BOOL = 1;
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut _ as *mut c_void, 0) };
        on != 0
    }

    /// The picture a window carries, the largest first. It stays the window's own.
    pub fn window_icon(hwnd: isize) -> Option<isize> {
        unsafe {
            for (msg, n) in [(true, 1), (false, -14), (true, 2), (true, 0), (false, -34)] {
                let mut r = 0;
                if !msg {
                    r = GetClassLongPtrW(h(hwnd), n);
                } else if SendMessageTimeoutW(h(hwnd), WM_GETICON, n as usize, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 200, &mut r) == 0 {
                    r = 0;
                }
                if r != 0 {
                    return Some(r as isize);
                }
            }
        }
        None
    }

    pub fn exe_path(hwnd: isize) -> String {
        unsafe {
            let ph = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, window_pid(hwnd));
            if ph.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 520];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size);
            CloseHandle(ph);
            if ok == 0 { String::new() } else { String::from_utf16_lossy(&buf[..size as usize]) }
        }
    }

    /// A window of this process, by title.
    pub fn own_window(title: &str) -> isize {
        all_top_windows().into_iter().find(|&w| window_pid(w) == own_pid() && super::imp::title(w) == title).unwrap_or(0)
    }

    /// Let the desktop show through the empty parts of a window. Child viewports
    /// lose the setting winit makes while creating them, so it is made again here.
    pub fn see_through(hwnd: isize) {
        unsafe {
            let rgn = CreateRectRgn(0, 0, -1, -1);
            let bb = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION, fEnable: 1, hRgnBlur: rgn, fTransitionOnMaximized: 0 };
            DwmEnableBlurBehindWindow(h(hwnd), &bb);
            DeleteObject(rgn as _);
        }
    }

    /// Let clicks fall through a Dock or Notch window, or catch them. egui's own
    /// command makes winit write all extended styles anew, which drops
    /// WS_EX_NOACTIVATE, and then a click on the Dock steals the focus.
    pub fn click_through(hwnd: isize, on: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE);
            let bits = (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize;
            let want = if on { ex | bits } else { ex & !bits } | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
            if want != ex {
                SetWindowLongPtrW(h(hwnd), GWL_EXSTYLE, want);
                SetWindowPos(h(hwnd), std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_NOACTIVATE);
            }
        }
    }
    /// Tell a window where the pointer is. While clicks fell through it never heard
    /// of the pointer, and egui drops a click whose place it does not know: with a
    /// mouse that had already come to rest the first click was lost. Windows itself
    /// has to look again first (a move by nothing), or it says "gone" a moment later.
    /// False when another window lies over that place.
    pub fn tell_pointer(hwnd: isize) -> bool {
        let (x, y) = cursor_pos();
        if root_at(x, y) != hwnd {
            return false;
        }
        unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::mouse_event(windows_sys::Win32::UI::Input::KeyboardAndMouse::MOUSEEVENTF_MOVE, 0, 0, 0, 0) };
        let r = window_rect(hwnd);
        if x >= r.l && x < r.r && y >= r.t && y < r.b {
            // winit swallows a move to the place it heard last, so come from the pixel beside it
            for x in [(x - r.l) ^ 1, x - r.l] {
                unsafe { PostMessageW(h(hwnd), WM_MOUSEMOVE, 0, (((y - r.t) as isize) << 16) | x as isize) };
            }
        }
        true
    }

    /// Dock and Notch must never take the focus away from the app in use.
    pub fn make_overlay(hwnd: isize, no_activate: bool) {
        unsafe {
            let ex = GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE);
            let mut want = (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
            if no_activate {
                want |= WS_EX_NOACTIVATE as isize;
            }
            if want != ex {
                SetWindowLongPtrW(h(hwnd), GWL_EXSTYLE, want);
            }
            see_through(hwnd);
            let corner = 1i32; // DWMWCP_DONOTROUND
            DwmSetWindowAttribute(h(hwnd), DWMWA_WINDOW_CORNER_PREFERENCE as u32, &corner as *const _ as *const c_void, 4);
            let none = 0xFFFF_FFFEu32; // DWMWA_COLOR_NONE
            DwmSetWindowAttribute(h(hwnd), DWMWA_BORDER_COLOR as u32, &none as *const _ as *const c_void, 4);
        }
    }

    /// Windows of this thread are born one pixel large. winit shows a window before it
    /// gives it its size: until then it has the one Windows picks, three quarters of the
    /// screen, and that is white. It was seen when LaneKit started, and again for one
    /// refresh when the first panel came on screen.
    pub fn born_small() {
        unsafe extern "system" fn hear(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if code == HCBT_CREATEWND as i32 && lp != 0 {
                let c = (*(lp as *const CBT_CREATEWNDW)).lpcs;
                if !c.is_null() && (*c).cx == CW_USEDEFAULT {
                    ((*c).cx, (*c).cy) = (1, 1);
                }
            }
            CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
        }
        unsafe { SetWindowsHookExW(WH_CBT, Some(hear), std::ptr::null_mut(), windows_sys::Win32::System::Threading::GetCurrentThreadId()) };
    }

    pub fn capture_exclude(hwnd: isize, on: bool) {
        unsafe { SetWindowDisplayAffinity(h(hwnd), if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
    }

    pub fn no_transitions(hwnd: isize, on: bool) {
        let v = on as i32;
        unsafe { DwmSetWindowAttribute(h(hwnd), DWMWA_TRANSITIONS_FORCEDISABLED as u32, &v as *const _ as *const c_void, 4) };
    }

    /// Sleep until Windows starts its next frame. DwmFlush also waits for our own
    /// last picture to be shown, which costs a second frame: Dock and Notch then
    /// moved at 30 instead of 60 pictures a second.
    /// Is there anything in the Recycle Bin?
    pub fn trash_full() -> bool {
        use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
        unsafe {
            let mut i: SHQUERYRBINFO = std::mem::zeroed();
            i.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
            SHQueryRecycleBinW(std::ptr::null(), &mut i) == 0 && i.i64NumItems > 0
        }
    }
    pub fn next_frame() {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        type Wait = unsafe extern "system" fn(u32, *const *mut c_void, u32) -> u32;
        static WAIT: std::sync::LazyLock<Option<Wait>> = std::sync::LazyLock::new(|| unsafe {
            GetProcAddress(LoadLibraryW(wide("dcomp.dll").as_ptr()), c"DCompositionWaitForCompositorClock".as_ptr() as *const u8).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Wait>(f))
        });
        match *WAIT {
            // Windows 11; no handles, at most 50 ms
            Some(f) if TABS.with_borrow(|t| t.is_empty()) => unsafe { f(0, std::ptr::null(), 50); },
            // 0: the bell and not the clock
            Some(f) => while unsafe { f(1, &*RIDE as *const isize as *const *mut c_void, 50) } == 0 {
                ride_now();
            },
            None => dwm_flush(),
        }
    }

    /// How long one picture stays on the main screen, in seconds.
    pub fn refresh_time() -> f64 {
        use std::sync::Mutex;
        static KNOWN: Mutex<Option<(std::time::Instant, f64)>> = Mutex::new(None);
        let mut k = KNOWN.lock().unwrap();
        if let Some((_, s)) = k.filter(|(t, _)| t.elapsed().as_secs() < 2) {
            return s;
        }
        let s = unsafe {
            let dc = GetDC(std::ptr::null_mut());
            let hz = GetDeviceCaps(dc, VREFRESH as i32);
            ReleaseDC(std::ptr::null_mut(), dc);
            if (24..=1000).contains(&hz) { 1.0 / hz as f64 } else { 1.0 / 60.0 }
        };
        *k = Some((std::time::Instant::now(), s));
        s
    }

    pub fn dwm_flush() {
        unsafe { DwmFlush() };
    }

    pub fn raise(hwnd: isize) {
        unsafe { SetWindowPos(h(hwnd), HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }

    unsafe fn dib_to_image(dc: HDC, bmp: HBITMAP, w: i32, t: i32, crop: Rect) -> ColorImage {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut buf = vec![0u8; (w * t * 4) as usize];
        GetDIBits(dc, bmp, 0, t as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
        let (cw, ch) = (crop.w().max(1) as usize, crop.h().max(1) as usize);
        let mut px = Vec::with_capacity(cw * ch);
        for y in crop.t..crop.t + ch as i32 {
            let o = ((y * w + crop.l) * 4) as usize;
            px.extend(buf[o..o + cw * 4].chunks_exact(4).map(|c| egui::Color32::from_rgb(c[2], c[1], c[0])));
        }
        ColorImage { size: [cw, ch], pixels: px }
    }

    /// A picture of a window's visible frame, even when it is covered.
    pub fn snapshot(hwnd: isize) -> Option<ColorImage> {
        // PrintWindow waits for the app, and one that hangs would hold up everything
        if is_minimized(hwnd) || !answers(hwnd) {
            return None;
        }
        let (wr, fr) = (window_rect(hwnd), frame_rect(hwnd));
        // An app that ignores display scaling draws itself smaller than its window.
        let k = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h(hwnd)) as f32 / windows_sys::Win32::UI::HiDpi::GetDpiForSystem().max(96) as f32 };
        let k = if k > 0.0 && k < 1.0 { k } else { 1.0 };
        let f = |v: i32| (v as f32 * k) as i32;
        let (w, t) = (f(wr.w()), f(wr.h()));
        if w < 8 || t < 8 {
            return None;
        }
        unsafe {
            let sd = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(sd);
            let bmp = CreateCompatibleBitmap(sd, w, t);
            let old = SelectObject(dc, bmp as _);
            let ok = PrintWindow(h(hwnd), dc, 2 /* PW_RENDERFULLCONTENT */);
            SelectObject(dc, old);
            let crop = Rect { l: f(fr.l - wr.l).clamp(0, w - 1), t: f(fr.t - wr.t).clamp(0, t - 1), r: f(fr.r - wr.l).clamp(1, w), b: f(fr.b - wr.t).clamp(1, t) };
            let img = (ok != 0 && crop.w() > 0 && crop.h() > 0).then(|| dib_to_image(dc, bmp, w, t, crop));
            DeleteObject(bmp as _);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), sd);
            img
        }
    }

    pub fn capture_screen(r: Rect) -> ColorImage {
        unsafe {
            let sd = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(sd);
            let bmp = CreateCompatibleBitmap(sd, r.w(), r.h());
            let old = SelectObject(dc, bmp as _);
            BitBlt(dc, 0, 0, r.w(), r.h(), sd, r.l, r.t, SRCCOPY);
            SelectObject(dc, old);
            let img = dib_to_image(dc, bmp, r.w(), r.h(), Rect { l: 0, t: 0, r: r.w(), b: r.h() });
            DeleteObject(bmp as _);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), sd);
            img
        }
    }

    /// The same, made small by Windows while it copies: a hundredth of the points to fetch.
    pub fn capture_small(r: Rect, w: i32, t: i32) -> ColorImage {
        unsafe {
            let sd = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(sd);
            let bmp = CreateCompatibleBitmap(sd, w, t);
            let old = SelectObject(dc, bmp as _);
            SetStretchBltMode(dc, HALFTONE);
            StretchBlt(dc, 0, 0, w, t, sd, r.l, r.t, r.w(), r.h(), SRCCOPY);
            SelectObject(dc, old);
            let img = dib_to_image(dc, bmp, w, t, Rect { l: 0, t: 0, r: w, b: t });
            DeleteObject(bmp as _);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), sd);
            img
        }
    }

    /// Every monitor as (full rect, work area), primary first.
    pub fn monitors() -> Vec<(Rect, Rect)> {
        unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(m, &mut mi);
            let f = |r: RECT| Rect { l: r.left, t: r.top, r: r.right, b: r.bottom };
            (*(lp as *mut Vec<(Rect, Rect)>)).push((f(mi.rcMonitor), f(mi.rcWork)));
            1
        }
        let mut v: Vec<(Rect, Rect)> = vec![];
        unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(cb), &mut v as *mut _ as LPARAM) };
        v.sort_by_key(|(m, _)| (m.l != 0 || m.t != 0, m.l, m.t));
        v
    }

    /// Type text as characters, whatever the keyboard layout is.
    pub fn type_text(s: &str) {
        unsafe {
            let v: Vec<INPUT> = s.encode_utf16().flat_map(|u| [0, KEYEVENTF_KEYUP].map(|up| {
                let mut i: INPUT = std::mem::zeroed();
                i.r#type = INPUT_KEYBOARD;
                i.Anonymous.ki = KEYBDINPUT { wVk: 0, wScan: u, dwFlags: KEYEVENTF_UNICODE | up, time: 0, dwExtraInfo: MAGIC };
                i
            })).collect();
            SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    pub fn send_keys(keys: &[(u16, bool)]) {
        unsafe {
            let v: Vec<INPUT> = keys
                .iter()
                .map(|&(vk, up)| {
                    let mut i: INPUT = std::mem::zeroed();
                    i.r#type = INPUT_KEYBOARD;
                    i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: MAGIC };
                    i
                })
                .collect();
            SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }

    // ---- the Windows taskbar

    // not the one of traymenu.rs, that stands in front for a moment
    fn taskbars() -> Vec<isize> {
        all_top_windows().into_iter().filter(|&w| matches!(class_name(w).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") && window_pid(w) != own_pid()).collect()
    }
    /// Explorer's main taskbar.
    pub fn taskbar() -> isize {
        taskbars().into_iter().find(|&w| class_name(w) == "Shell_TrayWnd").unwrap_or(0)
    }
    fn appbar(msg: u32, state: isize) -> usize {
        unsafe {
            let mut d: APPBARDATA = std::mem::zeroed();
            d.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
            d.hWnd = h(taskbar());
            d.lParam = state;
            SHAppBarMessage(msg, &mut d)
        }
    }
    pub fn taskbar_state() -> u32 {
        appbar(ABM_GETSTATE, 0) as u32
    }
    /// Hides the taskbar and frees its space.
    pub fn taskbar_hide() {
        appbar(ABM_SETSTATE, ABS_AUTOHIDE as isize);
        for w in taskbars() {
            unsafe { ShowWindow(h(w), SW_HIDE) };
        }
    }
    pub fn taskbar_show(state: u32) {
        appbar(ABM_SETSTATE, state as isize);
        for w in taskbars() {
            unsafe { ShowWindow(h(w), SW_SHOWNA) };
        }
    }
    pub fn taskbar_visible() -> bool {
        taskbars().iter().any(|&w| is_visible(w))
    }

    /// Tabs that have to move: (tab, the window it follows, upper left corner), the newest wish only.
    static RIDES: std::sync::Mutex<Vec<(isize, isize, (i32, i32))>> = std::sync::Mutex::new(Vec::new());
    /// Rung for a thread that waits for the screen, so that a tab moves in the same picture as its
    /// window even while something else of ours is in motion.
    static RIDE: std::sync::LazyLock<isize> = std::sync::LazyLock::new(|| unsafe { windows_sys::Win32::System::Threading::CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) as isize });
    const WM_RIDE: u32 = WM_APP + 77;
    /// Put our window `tab` at `at` and right above `host` in the pile, without waiting for anybody.
    pub fn ride(tab: isize, host: isize, at: (i32, i32)) {
        {
            let mut l = RIDES.lock().unwrap();
            l.retain(|r| r.0 != tab);
            l.push((tab, host, at));
        }
        unsafe {
            PostMessageW(h(tab), WM_RIDE, 0, 0);
            windows_sys::Win32::System::Threading::SetEvent(*RIDE as _);
        }
    }
    /// On the thread of the windows.
    pub fn ride_now() {
        let l = std::mem::take(&mut *RIDES.lock().unwrap());
        for (tab, host, at) in l {
            unsafe {
                let above = GetWindow(h(host), GW_HWNDPREV);
                let flags = SWP_NOSIZE | SWP_NOACTIVATE | if above as isize == tab { SWP_NOZORDER } else { 0 };
                SetWindowPos(h(tab), if above.is_null() { HWND_TOPMOST } else { above }, at.0, at.1, 0, 0, flags);
            }
        }
    }

    // Only the thread of the windows adds, removes and asks, so nobody waits for a lock.
    thread_local!(static TABS: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) });
    /// This window only follows another one: where it is does not matter to its picture.
    pub fn only_follows(hwnd: isize) {
        TABS.with_borrow_mut(|t| t.push(hwnd));
    }

    pub fn borderless(hwnd: isize, on: bool, saved: &mut Option<(isize, Rect)>) {
        unsafe {
            if on {
                *saved = Some((GetWindowLongPtrW(h(hwnd), GWL_STYLE), window_rect(hwnd)));
                let st = GetWindowLongPtrW(h(hwnd), GWL_STYLE) & !((WS_CAPTION | WS_THICKFRAME) as isize);
                SetWindowLongPtrW(h(hwnd), GWL_STYLE, st);
                let (m, _) = monitor_of(hwnd);
                SetWindowPos(h(hwnd), HWND_TOP, m.l, m.t, m.w(), m.h(), SWP_FRAMECHANGED);
            } else if let Some((st, r)) = saved.take() {
                SetWindowLongPtrW(h(hwnd), GWL_STYLE, st);
                SetWindowPos(h(hwnd), std::ptr::null_mut(), r.l, r.t, r.w(), r.h(), SWP_FRAMECHANGED | SWP_NOZORDER);
            }
        }
    }
    pub fn move_raw(hwnd: isize, r: Rect) {
        unsafe { SetWindowPos(h(hwnd), std::ptr::null_mut(), r.l, r.t, r.w(), r.h(), SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }
    /// Is this point on the window's own close button? The window itself answers.
    pub fn on_close_button(w: isize, x: i32, y: i32) -> bool {
        hit(w, x, y) == Some(HTCLOSE)
    }
    /// The same for the minimise button. Some(true): the window says so. Some(false):
    /// it draws its title bar itself and says nothing, but the button is usually there.
    pub fn on_minimize_button(w: isize, x: i32, y: i32) -> Option<bool> {
        let style = unsafe { GetWindowLongPtrW(h(w), GWL_STYLE) } as u32;
        if style & WS_MINIMIZEBOX == 0 {
            return None;
        }
        match hit(w, x, y)? {
            HTMINBUTTON => Some(true),
            HTCLIENT => {
                let (f, m) = (frame_rect(w), monitor_of(w).0);
                let full = !is_maximized(w) && f.l <= m.l && f.t <= m.t && f.r >= m.r && f.b >= m.b; // a game or a film has no title bar
                let k = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(h(w)) }.max(96) as f32 / 96.0;
                let (a, b) = ((f.r - x) as f32 / k, (y - f.t) as f32 / k);
                (!full && (52.0..150.0).contains(&a) && b < 42.0).then_some(false)
            }
            _ => None,
        }
    }
    /// What the window says is under this point.
    fn hit(w: isize, x: i32, y: i32) -> Option<u32> {
        unsafe {
            let mut r = 0usize;
            // an old app counts in its own scaled pixels
            let mut q = POINT { x, y };
            windows_sys::Win32::UI::HiDpi::PhysicalToLogicalPointForPerMonitorDPI(h(w), &mut q);
            let at = ((q.y & 0xFFFF) << 16 | (q.x & 0xFFFF)) as isize;
            (SendMessageTimeoutW(h(w), WM_NCHITTEST, 0, at, SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, &mut r) != 0).then(|| drawn_button(w, x, y, r as u32).unwrap_or(r as u32))
        }
    }
    /// A title bar drawn by Windows: asked from outside, the window still answers with the
    /// narrow buttons of old, up to 70 px beside the ones on screen. Those are 47 px wide each.
    fn drawn_button(w: isize, x: i32, y: i32, says: u32) -> Option<u32> {
        if !matches!(says, HTCAPTION | HTMINBUTTON | HTMAXBUTTON | HTCLOSE) {
            return None;
        }
        let (style, ex) = unsafe { (GetWindowLongPtrW(h(w), GWL_STYLE) as u32, GetWindowLongPtrW(h(w), GWL_EXSTYLE) as u32) };
        if style & WS_CAPTION != WS_CAPTION || ex & (WS_EX_TOOLWINDOW | WS_EX_LAYOUTRTL) != 0 {
            return None;
        }
        let k = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() }.max(96) as f32 / 96.0;
        let (f, m) = (frame_rect(w), monitor_of(w).0);
        let mut c = POINT { x: 0, y: 0 };
        unsafe { windows_sys::Win32::Graphics::Gdi::ClientToScreen(h(w), &mut c) };
        if ((c.y - f.t.max(m.t)) as f32) < 20.0 * k || y >= c.y {
            return None; // the app draws up there itself and knows best
        }
        let boxes = style & (WS_MINIMIZEBOX | WS_MAXIMIZEBOX) != 0;
        Some(button_at((f.r.min(m.r) - x) as f32 / k, boxes))
    }
    /// The button this far from the right edge, in unscaled pixels.
    fn button_at(from_right: f32, boxes: bool) -> u32 {
        match (from_right / 47.0).floor() as i32 {
            0 => HTCLOSE,
            1 if boxes => HTMAXBUTTON,
            2 if boxes => HTMINBUTTON,
            _ => HTCAPTION,
        }
    }
    #[test]
    fn title_bar_buttons_are_where_windows_draws_them() {
        // measured at 125 %: centres 31, 90 and 148 px from the right edge
        for (px, b) in [(31.0, HTCLOSE), (90.0, HTMAXBUTTON), (148.0, HTMINBUTTON), (190.0, HTCAPTION)] {
            assert_eq!(button_at(px / 1.25, true), b);
        }
        assert_eq!(button_at(90.0 / 1.25, false), HTCAPTION);
    }
    /// Has the app captured the mouse, so that the release goes to it wherever it happens?
    /// Windows paints the topmost window of a thread first, every time. All our windows
    /// share one thread, so while the pointer runs over the Dock it would ask for picture
    /// after picture and the ones below it would never get any. Here every window that
    /// waits is painted before one that comes round again.
    pub fn take_turns(hwnd: isize) {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Mutex;
        /// (window, its procedure before)
        static OURS: Mutex<Vec<(isize, isize)>> = Mutex::new(Vec::new());
        static INSIDE: AtomicBool = AtomicBool::new(false);
        unsafe extern "system" fn hear(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if msg == WM_RIDE {
                ride_now();
                return 0;
            }
            // A tab that only moves needs no new picture. winit would order one for every step, and
            // the next step then waited for the screen: the tab was up to a refresh late.
            if msg == WM_WINDOWPOSCHANGED && (*(lp as *const WINDOWPOS)).flags & SWP_NOSIZE != 0 && TABS.with_borrow(|t| t.contains(&(w as isize))) {
                return 0;
            }
            let before = OURS.lock().unwrap().iter().find(|o| o.0 == w as isize).map_or(0, |o| o.1);
            if msg == WM_PAINT && !INSIDE.swap(true, Ordering::SeqCst) {
                let others: Vec<isize> = OURS.lock().unwrap().iter().map(|o| o.0).filter(|o| *o != w as isize).collect();
                for o in others {
                    let mut m: MSG = std::mem::zeroed();
                    if PeekMessageW(&mut m, h(o), WM_PAINT, WM_PAINT, PM_REMOVE | (QS_PAINT << 16)) != 0 {
                        DispatchMessageW(&m);
                    }
                }
                INSIDE.store(false, Ordering::SeqCst);
            }
            if msg == WM_NCDESTROY {
                TABS.with_borrow_mut(|t| t.retain(|o| *o != w as isize));
                OURS.lock().unwrap().retain(|o| o.0 != w as isize);
            }
            if before == 0 { DefWindowProcW(w, msg, wp, lp) } else { CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(before), w, msg, wp, lp) }
        }
        let mut l = OURS.lock().unwrap();
        if hwnd != 0 && !l.iter().any(|o| o.0 == hwnd) {
            unsafe {
                l.push((hwnd, GetWindowLongPtrW(h(hwnd), GWLP_WNDPROC)));
                drop(l); // changing the procedure can already send a message
                SetWindowLongPtrW(h(hwnd), GWLP_WNDPROC, hear as *const () as isize);
            }
        }
    }

    /// Let the overlay step aside for a press that is not meant for it, then press
    /// again. Windows asks a window first whether a click may activate it; that is
    /// early enough to keep both the focus and the click out of the overlay.
    pub fn see_past(hwnd: isize) {
        use std::sync::atomic::{AtomicIsize, Ordering};
        static BEFORE: AtomicIsize = AtomicIsize::new(0);
        unsafe extern "system" fn hear(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            let which = match if msg == WM_MOUSEACTIVATE { (lp >> 16) as u32 & 0xFFFF } else { msg } {
                WM_LBUTTONDOWN => 0,
                WM_RBUTTONDOWN => 1,
                WM_MBUTTONDOWN => 2,
                _ => 9,
            };
            if which < 9 && crate::fx::ONLY_SHOWS.load(Ordering::SeqCst) {
                crate::fx::step_aside();
                press_again(which);
                return if msg == WM_MOUSEACTIVATE { MA_NOACTIVATEANDEAT as LRESULT } else { 0 };
            }
            CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(BEFORE.load(Ordering::SeqCst)), w, msg, wp, lp)
        }
        unsafe {
            let old = GetWindowLongPtrW(h(hwnd), GWLP_WNDPROC);
            if old != hear as *const () as isize {
                BEFORE.store(old, Ordering::SeqCst);
                SetWindowLongPtrW(h(hwnd), GWLP_WNDPROC, hear as *const () as isize);
            }
        }
    }
    fn press_again(button: usize) {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        const DOWN: [MOUSE_EVENT_FLAGS; 3] = [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_MIDDLEDOWN];
        const UP: [MOUSE_EVENT_FLAGS; 3] = [MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_MIDDLEUP];
        // still held: the finger will send the "up"; already let go: say the whole click
        let held = key_down([1, 2, 4][button]);
        let tell = if held { [UP[button], DOWN[button]] } else { [DOWN[button], UP[button]] };
        unsafe {
            ReleaseCapture();
            for f in tell {
                mouse_event(f, 0, 0, 0, MAGIC);
            }
        }
    }
    pub fn holds_mouse(w: isize) -> bool {
        unsafe {
            let mut g: GUITHREADINFO = std::mem::zeroed();
            g.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            let t = GetWindowThreadProcessId(h(w), std::ptr::null_mut());
            GetGUIThreadInfo(t, &mut g) != 0 && !g.hwndCapture.is_null()
        }
    }
    /// The threads that could be dragging something that was picked up at this place.
    pub fn threads_at(x: i32, y: i32) -> [u32; 2] {
        unsafe { [WindowFromPoint(POINT { x, y }), GetForegroundWindow()].map(|w| GetWindowThreadProcessId(w, std::ptr::null_mut())) }
    }
    /// Is this thread carrying something from one app to another? Windows gives the pointer to
    /// a hidden window of its own while that goes on: this is the window, or 0.
    pub fn carries(thread: u32) -> isize {
        unsafe {
            let mut g: GUITHREADINFO = std::mem::zeroed();
            g.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
            let on = thread != 0 && GetGUIThreadInfo(thread, &mut g) != 0 && !g.hwndCapture.is_null() && class_name(g.hwndCapture as isize) == "CLIPBRDWNDCLASS";
            if on { g.hwndCapture as isize } else { 0 }
        }
    }
    /// Say Esc to one window, wherever the keyboard is.
    pub fn say_esc(hwnd: isize) {
        unsafe {
            PostMessageW(h(hwnd), WM_KEYDOWN, 0x1B, 0x0001_0001);
            PostMessageW(h(hwnd), WM_KEYUP, 0x1B, 0xC001_0001u32 as i32 as isize);
        }
    }
    pub fn root_at(x: i32, y: i32) -> isize {
        unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) as isize }
    }

    // ---- clipboard

    pub fn clipboard_seq() -> u32 {
        unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
    }
    pub enum Clip {
        Text(String),
        Image(ColorImage),
    }
    pub fn clipboard_read() -> Option<Clip> {
        use windows_sys::Win32::System::{DataExchange::*, Memory::*};
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            // password managers mark secrets; never keep those
            let secret = IsClipboardFormatAvailable(RegisterClipboardFormatW(wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr())) != 0;
            let mut out = None;
            if !secret {
                let t = GetClipboardData(13);
                if !t.is_null() {
                    let p = GlobalLock(t) as *const u16;
                    if !p.is_null() {
                        let max = GlobalSize(t) / 2;
                        let n = (0..max).take_while(|&i| *p.add(i) != 0).count();
                        out = Some(Clip::Text(String::from_utf16_lossy(std::slice::from_raw_parts(p, n))));
                        GlobalUnlock(t);
                    }
                } else {
                    let b = GetClipboardData(2);
                    if !b.is_null() {
                        let mut bm: BITMAP = std::mem::zeroed();
                        GetObjectW(b as _, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut c_void);
                        if bm.bmWidth > 0 && bm.bmHeight > 0 && bm.bmWidth as i64 * bm.bmHeight as i64 <= 40_000_000 {
                            let sd = GetDC(std::ptr::null_mut());
                            out = Some(Clip::Image(dib_to_image(sd, b as _, bm.bmWidth, bm.bmHeight, Rect { l: 0, t: 0, r: bm.bmWidth, b: bm.bmHeight })));
                            ReleaseDC(std::ptr::null_mut(), sd);
                        }
                    }
                }
            }
            CloseClipboard();
            out
        }
    }
    pub fn clipboard_write(c: &Clip) {
        use windows_sys::Win32::System::{DataExchange::*, Memory::*};
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return;
            }
            EmptyClipboard();
            let (fmt, bytes): (u32, Vec<u8>) = match c {
                Clip::Text(s) => (13, wide(s).iter().flat_map(|u| u.to_le_bytes()).collect()),
                Clip::Image(i) => {
                    let [w, t] = i.size;
                    let hd = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: t as i32, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, biSizeImage: (w * t * 4) as u32, biXPelsPerMeter: 0, biYPelsPerMeter: 0, biClrUsed: 0, biClrImportant: 0 };
                    let mut v = std::slice::from_raw_parts(&hd as *const _ as *const u8, 40).to_vec();
                    for y in (0..t).rev() {
                        v.extend(i.pixels[y * w..(y + 1) * w].iter().flat_map(|p| [p.b(), p.g(), p.r(), 255]));
                    }
                    (8, v)
                }
            };
            let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if !g.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(g) as *mut u8, bytes.len());
                GlobalUnlock(g);
                SetClipboardData(fmt, g);
            }
            CloseClipboard();
        }
    }

    // ---- autostart (current user's Run key)

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    pub fn autostart() -> bool {
        let mut n = 0u32;
        unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("LaneKit").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut n) == 0 }
    }
    pub fn set_autostart(on: bool) {
        unsafe {
            if on {
                let v = wide(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
                RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("LaneKit").as_ptr(), REG_SZ, v.as_ptr() as *const c_void, (v.len() * 2) as u32);
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("LaneKit").as_ptr());
            }
        }
    }

    pub fn open(target: &str, args: &str) -> bool {
        let a = wide(args);
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(&expand_env(target)).as_ptr(), if args.is_empty() { std::ptr::null() } else { a.as_ptr() }, std::ptr::null(), SW_SHOWNORMAL) };
        r as isize > 32
    }
}
#[cfg(windows)]
pub use ext::*;

#[cfg(windows)]
mod more {
    use super::*;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    #[link(name = "user32")]
    extern "system" {
        fn IsHungAppWindow(h: HWND) -> BOOL;
    }
    pub fn maximize(w: isize) {
        unsafe { ShowWindow(w as HWND, SW_MAXIMIZE) };
    }
    pub fn is_resizable(w: isize) -> bool {
        unsafe { GetWindowLongPtrW(w as HWND, GWL_STYLE) as u32 & WS_THICKFRAME != 0 }
    }
    /// Show or hide another app's window without activating it. A window that
    /// does not answer is asked asynchronously, so it can never freeze LaneKit.
    pub fn set_shown(w: isize, on: bool) {
        let cmd = if on { SW_SHOWNA } else { SW_HIDE };
        unsafe {
            if IsHungAppWindow(w as HWND) != 0 { ShowWindowAsync(w as HWND, cmd) } else { ShowWindow(w as HWND, cmd) };
        }
    }
    /// Give the focus to the desktop when no window is left.
    pub fn focus_desktop() {
        let s = unsafe { FindWindowW(wide("Progman").as_ptr(), std::ptr::null()) } as isize;
        if s != 0 && test_title().is_none() {
            activate(s);
        }
    }
    /// A full-screen game (exclusive Direct3D) is in front.
    pub fn fullscreen_game() -> bool {
        let mut s = 0;
        unsafe { windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut s) == 0 && s == 3 }
    }
}
#[cfg(windows)]
pub use more::*;

#[cfg(windows)]
pub fn wait_for_process(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(0x0010_0000 /* SYNCHRONIZE */, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, INFINITE);
            CloseHandle(h);
        }
    }
}

#[cfg(windows)]
pub fn move_top(w: isize, r: Rect) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe { SetWindowPos(w as _, HWND_TOPMOST, r.l, r.t, r.w(), r.h(), SWP_NOACTIVATE | SWP_NOOWNERZORDER) };
}

#[cfg(windows)]
pub fn desktop_wallpaper() -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut b = [0u16; 520];
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, b.as_mut_ptr() as *mut _, 0) };
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])
}
#[cfg(windows)]
pub fn set_desktop_wallpaper(path: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let w = wide(path);
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w.as_ptr() as *mut _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) != 0 }
}

/// Let Windows draw the live picture of window `src` into our window `into`.
#[cfg(windows)]
pub fn thumbnail(into: isize, src: isize) -> Option<isize> {
    let mut id = 0;
    (into != 0 && unsafe { windows_sys::Win32::Graphics::Dwm::DwmRegisterThumbnail(into as _, src as _, &mut id) } >= 0).then_some(id)
}
/// Where it is, in pixels of our window, and how strong. It keeps the shape of the window.
#[cfg(windows)]
pub fn thumbnail_at(id: isize, r: Rect, strong: u8) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: windows_sys::Win32::Foundation::RECT { left: r.l, top: r.t, right: r.r, bottom: r.b }, rcSource: unsafe { std::mem::zeroed() }, opacity: strong, fVisible: 1, fSourceClientAreaOnly: 0 };
    unsafe { DwmUpdateThumbnailProperties(id, &p) };
}
#[cfg(windows)]
pub fn thumbnail_end(id: isize) {
    unsafe { windows_sys::Win32::Graphics::Dwm::DwmUnregisterThumbnail(id) };
}

/// Open files with a Store app. False when it does not take them.
#[cfg(windows)]
pub fn app_takes(id: &str, files: &[std::path::PathBuf]) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    use windows::Win32::UI::Shell::*;
    crate::icons::com();
    unsafe {
        let l: Vec<_> = files.iter().map(|f| ILCreateFromPathW(&HSTRING::from(f.as_os_str()))).filter(|p| !p.is_null()).collect();
        let raw: Vec<*const _> = l.iter().map(|p| *p as *const _).collect();
        let done = (|| {
            let a = SHCreateShellItemArrayFromIDLists(&raw)?;
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            m.ActivateForFile(&HSTRING::from(id), &a, &HSTRING::from("open"))
        })();
        l.iter().for_each(|p| ILFree(Some(*p)));
        done.is_ok()
    }
}
/// Into the Recycle Bin, from where they can come back. Windows asks when it cannot keep one.
#[cfg(windows)]
pub fn recycle(files: &[std::path::PathBuf]) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::*;
    let from: Vec<u16> = files.iter().flat_map(|f| f.as_os_str().encode_wide().chain([0])).chain([0]).collect();
    unsafe {
        let mut o: SHFILEOPSTRUCTW = std::mem::zeroed();
        o.wFunc = FO_DELETE;
        o.pFrom = from.as_ptr();
        o.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING) as u16;
        SHFileOperationW(&mut o) == 0
    }
}

/// Launch a token, program, folder, address or app id, with arguments.
pub fn launch_with(target: &str, args: &str) -> bool {
    match target {
        t if t.starts_with('@') => launch(t),
        // the shell namespace is Explorer's own, so Explorer opens it
        t if t.starts_with("shell:") => open("explorer.exe", t),
        t => open(t, args),
    }
}

/// The same without waiting: Windows may ask for admin rights first, or look for a slow drive.
pub fn launch_soon(target: impl Into<String>) {
    let t = target.into();
    std::thread::spawn(move || launch_with(&t, ""));
}

/// Start LaneKit again once this process has ended.
pub fn restart() {
    use std::os::windows::process::CommandExt;
    if let Ok(exe) = std::env::current_exe() {
        let c = format!("/c ping -n 3 127.0.0.1 >nul & start \"\" \"{}\"", exe.display());
        let _ = std::process::Command::new("cmd").raw_arg(c).creation_flags(0x0800_0000).spawn();
    }
}

// ---------------------------------------------------- what runs on this PC

#[cfg(windows)]
mod running {
    use super::wide;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Storage::FileSystem::*;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    fn text(b: &[u16]) -> String {
        String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
    }

    /// Every program that ever had a tray icon, the way Windows writes it down for
    /// its own settings page. Known folders are written as ids.
    pub fn tray_programs() -> Vec<crate::traymenu::Icon> {
        const ROOT: &str = "Control Panel\\NotifyIconSettings";
        let mut v = vec![];
        unsafe {
            let mut k: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, wide(ROOT).as_ptr(), 0, KEY_READ, &mut k) != 0 {
                return v;
            }
            for i in 0.. {
                let mut name = [0u16; 256];
                let mut n = name.len() as u32;
                if RegEnumKeyExW(k, i, name.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                    break;
                }
                let mut buf = [0u16; 1024];
                let mut len = std::mem::size_of_val(&buf) as u32;
                if RegGetValueW(k, name.as_ptr(), wide("ExecutablePath").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) == 0 {
                    let path = text(&buf);
                    let mut id = 0u32;
                    let mut four = 4u32;
                    let id = (RegGetValueW(k, name.as_ptr(), wide("UID").as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut id as *mut _ as *mut _, &mut four) == 0).then_some(id);
                    len = std::mem::size_of_val(&buf) as u32;
                    let guid = (RegGetValueW(k, name.as_ptr(), wide("IconGuid").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) == 0)
                        .then(|| text(&buf).chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>())
                        .and_then(|s| u128::from_str_radix(&s, 16).ok())
                        .map(windows_sys::core::GUID::from_u128);
                    v.push(crate::traymenu::Icon { path, id, guid });
                }
            }
            RegCloseKey(k);
        }
        v
    }

    /// Running programs whose file name (lower case) is wanted: id, path, private memory.
    pub fn processes(want: impl Fn(&str) -> bool) -> Vec<(u32, String, u64)> {
        let mut v = vec![];
        unsafe {
            let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if s == INVALID_HANDLE_VALUE {
                return v;
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(s, &mut e);
            while more != 0 {
                if want(&text(&e.szExeFile).to_lowercase()) {
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                    if !h.is_null() {
                        let mut buf = [0u16; 1024];
                        let mut n = buf.len() as u32;
                        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
                        let size = std::mem::size_of_val(&m) as u32;
                        K32GetProcessMemoryInfo(h, &mut m as *mut _ as *mut _, size);
                        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) != 0 {
                            v.push((e.th32ProcessID, text(&buf), m.PrivateUsage as u64));
                        }
                        CloseHandle(h);
                    }
                }
                more = Process32NextW(s, &mut e);
            }
            CloseHandle(s);
        }
        v
    }

    /// The program file of a process, empty when Windows does not tell.
    pub fn path_of(pid: u32) -> String {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 1024];
            let mut n = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) != 0;
            CloseHandle(h);
            if ok { text(&buf) } else { String::new() }
        }
    }

    /// Keep the screen on, or let it sleep again. Windows ties this to the calling thread.
    pub fn stay_awake(on: bool) {
        use windows_sys::Win32::System::Power::*;
        unsafe {
            SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
        }
    }

    /// Windows' own "look here" sound.
    pub fn chime() {
        unsafe {
            windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK);
        }
    }

    /// End a program at once. False when Windows does not allow it.
    pub fn end_process(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if h.is_null() {
                return GetLastError() == ERROR_INVALID_PARAMETER; // it is gone already
            }
            let ok = TerminateProcess(h, 0) != 0;
            CloseHandle(h);
            ok
        }
    }

    /// The name a program gives itself ("Discord" for discord.exe).
    pub fn file_description(path: &str) -> Option<String> {
        unsafe {
            let f = wide(path);
            let n = GetFileVersionInfoSizeW(f.as_ptr(), std::ptr::null_mut());
            if n == 0 {
                return None;
            }
            let mut b = vec![0u8; n as usize];
            if GetFileVersionInfoW(f.as_ptr(), 0, n, b.as_mut_ptr() as *mut _) == 0 {
                return None;
            }
            let ask = |q: &str| -> Option<&[u16]> {
                let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
                (VerQueryValueW(b.as_ptr() as *const _, wide(q).as_ptr(), &mut at, &mut len) != 0 && len > 0).then(|| std::slice::from_raw_parts(at as *const u16, len as usize))
            };
            let lang = ask("\\VarFileInfo\\Translation").filter(|l| l.len() >= 2).map(|l| format!("{:04x}{:04x}", l[0], l[1])).unwrap_or("040904b0".into());
            ["FileDescription", "ProductName"].iter().find_map(|k| ask(&format!("\\StringFileInfo\\{lang}\\{k}")).map(text).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
        }
    }

    /// A file as memory without reading it in: Windows brings the pages that are looked at, and
    /// shares them with every other program. It stays for as long as LaneKit runs.
    pub fn look_into(path: &std::path::Path) -> Option<&'static [u8]> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY};
        let f = std::fs::File::open(path).ok()?;
        let n = f.metadata().ok()?.len() as usize;
        unsafe {
            let m = CreateFileMappingW(f.as_raw_handle() as _, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null());
            if m.is_null() || n == 0 {
                return None;
            }
            let at = MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0).Value as *const u8;
            CloseHandle(m); // the view keeps it
            (!at.is_null()).then(|| std::slice::from_raw_parts(at, n))
        }
    }

    /// Hand memory that is no longer used back to Windows.
    pub fn give_back() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetProcessHeap() -> HANDLE;
            fn HeapCompact(h: HANDLE, flags: u32) -> usize;
        }
        unsafe { HeapCompact(GetProcessHeap(), 0) };
    }

    /// Windows asks the user itself before it agrees.
    pub fn run_as_admin(target: &str) -> bool {
        unsafe { ShellExecuteW(std::ptr::null_mut(), wide("runas").as_ptr(), wide(&super::expand_env(target)).as_ptr(), std::ptr::null(), std::ptr::null(), 1) as isize > 32 }
    }

    /// The country set in Windows and its middle: two letters, latitude, longitude.
    pub fn country() -> Option<(String, f32, f32)> {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultGeoName(name: *mut u16, len: i32) -> i32;
            fn GetGeoInfoEx(place: *const u16, kind: i32, out: *mut u16, len: i32) -> i32;
        }
        unsafe {
            let mut name = [0u16; 16];
            if GetUserDefaultGeoName(name.as_mut_ptr(), 16) <= 0 {
                return None;
            }
            let ask = |kind: i32| -> Option<f32> {
                let mut b = [0u16; 32];
                (GetGeoInfoEx(name.as_ptr(), kind, b.as_mut_ptr(), 32) > 0).then(|| text(&b))?.trim().replace(',', ".").parse().ok()
            };
            Some((text(&name), ask(2)?, ask(3)?))
        }
    }

    /// The time zone: its name in Windows, and its hours east of Greenwich without summer time.
    pub fn time_zone() -> (String, f32) {
        use windows_sys::Win32::System::Time::*;
        unsafe {
            let mut z: DYNAMIC_TIME_ZONE_INFORMATION = std::mem::zeroed();
            GetDynamicTimeZoneInformation(&mut z);
            (text(&z.TimeZoneKeyName), (z.Bias + z.StandardBias) as f32 / -60.0)
        }
    }

    /// Windows itself speaks Indonesian.
    pub fn speaks_indonesian() -> bool {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x21 }
    }
}
#[cfg(windows)]
pub use running::*;
