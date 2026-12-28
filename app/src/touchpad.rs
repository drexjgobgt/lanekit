//! Touchpad gestures: reads Precision Touchpad contacts through Raw Input
//! (HID usage page 0x0D "Digitizer", usage 0x05 "Touch Pad"), recognizes
//! 3- and 4-finger swipes and runs the configured action.
//! Defaults from the original: 3-finger horizontal = alt_tab, 4-finger
//! horizontal = desktop_switch, natural swipe on, vertical swipe = Mission
//! Control, 3-finger down = show_desktop, 4-finger down = app_grid.

use crate::config::Config;
use crate::wm::{self, Action};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Fraction of the touchpad width/height a swipe must travel.
pub const SWIPE_THRESHOLD: f32 = 0.08;
/// A quick flick is over before that: this much is enough once the fingers lift.
pub const FLICK: f32 = 0.035;
/// Wait before acting so a 4th finger landing a moment later still counts (estimated).
pub const SETTLE_SECS: f64 = 0.07;

static DETECTED: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<String> = Mutex::new(String::new());

pub fn status() -> (bool, String) {
    (DETECTED.load(Ordering::Relaxed), LAST.lock().map(|s| s.clone()).unwrap_or_default())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swipe {
    pub fingers: usize,
    pub dir: Dir,
}

struct Active {
    /// The most fingers seen in this gesture
    fingers: usize,
    started_at: f64,
    /// Travel up to the last time a finger came or went
    before: (f32, f32),
    /// Where the fingers that are down now were at that time
    from: HashMap<u32, (f32, f32)>,
    fired: bool,
    /// Since when fewer than three fingers are down
    few: Option<f64>,
}

/// Turns touch contacts (normalized 0..1) into at most one swipe per gesture.
#[derive(Default)]
pub struct Recognizer {
    now: HashMap<u32, (f32, f32)>,
    active: Option<Active>,
    last_report: f64,
}

impl Recognizer {
    /// `frame`: every finger that touches at this moment, as (id, x, y).
    pub fn feed(&mut self, frame: &[(u32, f32, f32)], t: f64) -> Option<Swipe> {
        if t - self.last_report > 0.5 {
            self.active = None; // the end of an earlier gesture was never reported
        }
        self.last_report = t;
        let next: HashMap<u32, (f32, f32)> = frame.iter().map(|&(id, x, y)| (id, (x, y))).collect();
        let changed = next.len() != self.now.len() || next.keys().any(|id| !self.now.contains_key(id));
        let last = std::mem::replace(&mut self.now, next);
        let n = self.now.len();
        let Some(a) = &mut self.active else {
            if n >= 3 {
                self.active = Some(Active { fingers: n, started_at: t, before: (0.0, 0.0), from: self.now.clone(), fired: false, few: None });
            }
            return None;
        };
        if changed {
            // a finger that lands or lifts moves nothing by itself: count on from here
            let d = travel(&a.from, &last);
            a.before = (a.before.0 + d.0, a.before.1 + d.1);
            a.from = self.now.clone();
        }
        let d = travel(&a.from, &self.now);
        let d = (a.before.0 + d.0, a.before.1 + d.1);
        let need = if n >= 3 {
            a.few = None;
            a.fingers = a.fingers.max(n);
            if t - a.started_at < SETTLE_SECS { f32::MAX } else { SWIPE_THRESHOLD }
        } else {
            FLICK
        };
        let hit = !a.fired && a.few.is_none() && d.0.abs().max(d.1.abs()) >= need;
        let swipe = hit.then(|| Swipe { fingers: a.fingers.min(4), dir: direction(d) });
        a.fired |= hit;
        if n < 3 && (n == 0 || t - *a.few.get_or_insert(t) > 0.08) {
            self.active = None;
        }
        swipe
    }
}

/// How far the fingers that are in both have moved, on average.
fn travel(from: &HashMap<u32, (f32, f32)>, to: &HashMap<u32, (f32, f32)>) -> (f32, f32) {
    let mut sum = (0.0, 0.0);
    let mut n = 0.0f32;
    for (id, b) in to {
        if let Some(a) = from.get(id) {
            sum = (sum.0 + b.0 - a.0, sum.1 + b.1 - a.1);
            n += 1.0;
        }
    }
    (sum.0 / n.max(1.0), sum.1 / n.max(1.0))
}

fn direction((dx, dy): (f32, f32)) -> Dir {
    match (dx.abs() >= dy.abs(), dx < 0.0, dy < 0.0) {
        (true, true, _) => Dir::Left,
        (true, false, _) => Dir::Right,
        (false, _, true) => Dir::Up,
        (false, _, false) => Dir::Down,
    }
}

/// Puts the reports of a touchpad together. A report always has room for a fixed
/// number of fingers; the slots that are not in use still carry an id, often 0, the
/// same as a finger that is really there. Only the contact count says how many are
/// real. A pad with more fingers than slots sends them in several reports, and only
/// the first one carries the count.
#[derive(Default)]
pub struct Frames {
    left: usize,
    got: Vec<(u32, f32, f32)>,
}
impl Frames {
    /// `slots`: (id, finger touching, x, y). The whole frame once it is complete.
    pub fn add(&mut self, count: Option<usize>, slots: &[(u32, bool, f32, f32)]) -> Option<Vec<(u32, f32, f32)>> {
        match count {
            Some(0) if self.left == 0 => {
                // no fingers at all, or a pad that does not count: then the touching ones are it
                return Some(slots.iter().filter(|s| s.1).map(|&(id, _, x, y)| (id, x, y)).collect());
            }
            Some(0) => {}
            Some(n) => {
                self.got.clear();
                self.left = n;
            }
            None => {
                self.got.clear();
                self.left = slots.len();
            }
        }
        self.got.extend(slots.iter().filter(|s| s.1).take(self.left).map(|&(id, _, x, y)| (id, x, y)));
        self.left -= self.left.min(slots.len());
        (self.left == 0).then(|| std::mem::take(&mut self.got))
    }
}

/// What a swipe does with the current settings.
pub fn action_for(s: Swipe, cfg: &Config, mission_open: bool) -> Option<Action> {
    let horizontal = |mode: &str, dir: Dir| -> Option<Action> {
        match mode {
            "desktop_switch" => {
                let next = (dir == Dir::Left) == cfg.natural_desktop_swipe;
                Some(if next { Action::WsNext } else { Action::WsPrev })
            }
            "alt_tab" => Some(Action::SwitchApp(if dir == Dir::Left { 1 } else { -1 })),
            _ => None,
        }
    };
    let down = |mode: &str| -> Option<Action> {
        match mode {
            "show_desktop" => Some(Action::ShowDesktop),
            "app_grid" => Some(Action::AppGrid),
            _ => None,
        }
    };
    match s.dir {
        Dir::Left | Dir::Right => {
            let mode = if s.fingers >= 4 { &cfg.four_finger_horizontal } else { &cfg.three_finger_horizontal };
            horizontal(mode, s.dir)
        }
        Dir::Up => cfg.vertical_mission_control.then_some(Action::MissionOpen),
        Dir::Down => {
            if mission_open && cfg.vertical_mission_control {
                Some(Action::MissionClose)
            } else {
                down(if s.fingers >= 4 { &cfg.four_finger_down } else { &cfg.three_finger_down })
            }
        }
    }
}

fn describe(s: Swipe) -> String {
    let d = match s.dir {
        Dir::Left => "left",
        Dir::Right => "right",
        Dir::Up => "up",
        Dir::Down => "down",
    };
    format!("last: {}-finger swipe {d}", s.fingers)
}

static MISSION_OPEN: AtomicBool = AtomicBool::new(false);

/// The UI tells us whether Mission Control is open (for "swipe down closes it").
pub fn set_mission_open(open: bool) {
    MISSION_OPEN.store(open, Ordering::Relaxed);
}

fn on_swipe(s: Swipe) {
    let cfg = wm::cfg();
    if !cfg.touchpad_enabled {
        return;
    }
    if let Ok(mut l) = LAST.lock() {
        *l = describe(s);
    }
    if let Some(a) = action_for(s, &cfg, MISSION_OPEN.load(Ordering::Relaxed)) {
        wm::send(a);
    }
}

// ------------------------------------------------- Windows' own gestures

const PTP_KEY: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad";
const PTP_VALUES: [&str; 2] = ["ThreeFingerSlideEnabled", "FourFingerSlideEnabled"];

fn backup_path() -> std::path::PathBuf {
    Config::dir().join("windows-gestures-backup.txt")
}

#[cfg(windows)]
fn reg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(windows))]
fn reg(_: &[&str]) -> Option<String> {
    None
}

static TAKEN_OVER: AtomicBool = AtomicBool::new(false);

/// One at a time: the settings, the way out and the check below may meet.
static WRITING: Mutex<()> = Mutex::new(());

fn switch_off() {
    for v in PTP_VALUES {
        let _ = reg(&["add", PTP_KEY, "/v", v, "/t", "REG_DWORD", "/d", "0", "/f"]);
    }
}

/// Turn Windows' 3/4-finger swipes off (saving the old values once), or put them back.
pub fn apply_takeover(cfg: &Config) {
    let want = cfg.touchpad_enabled && cfg.auto_takeover_windows_gestures;
    if !want {
        // A backup left by a run that was force-closed means Windows' swipes are
        // still turned off: treat them as taken over so they can be put back.
        if TAKEN_OVER.load(Ordering::SeqCst) || backup_path().exists() {
            TAKEN_OVER.store(true, Ordering::SeqCst);
            restore_windows_gestures();
        }
        return;
    }
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if TAKEN_OVER.load(Ordering::SeqCst) {
        return;
    }
    let bp = backup_path();
    if !bp.exists() {
        // remember what Windows had ("absent" = Windows default)
        let mut lines = Vec::new();
        for v in PTP_VALUES {
            let cur = reg(&["query", PTP_KEY, "/v", v])
                .and_then(|o| o.lines().find(|l| l.contains(v)).and_then(|l| l.split_whitespace().last().map(|s| s.to_string())))
                .unwrap_or_else(|| "absent".into());
            lines.push(format!("{v}={cur}"));
        }
        if let Some(d) = bp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if std::fs::write(&bp, lines.join("\n")).is_err() {
            return; // no way back: leave them alone
        }
    }
    // also when an old backup was found: the values may have come back since
    switch_off();
    TAKEN_OVER.store(true, Ordering::SeqCst);
}

/// Windows, a driver or another program may turn its swipes on again; then one swipe
/// would open two things. Called every few seconds, and gives up after a few times.
pub fn keep_taken_over() {
    static TRIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let off = |v| crate::platform::reg_dword("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad", v) == Some(0);
    if !TAKEN_OVER.load(Ordering::SeqCst) || PTP_VALUES.into_iter().all(off) || TRIES.fetch_add(1, Ordering::SeqCst) >= 5 {
        return;
    }
    std::thread::spawn(|| {
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        if TAKEN_OVER.load(Ordering::SeqCst) {
            switch_off();
        }
    });
}

/// Called by the crash guardian: a leftover backup means the swipes are still off.
pub fn recover() {
    if backup_path().exists() {
        TAKEN_OVER.store(true, Ordering::SeqCst);
        restore_windows_gestures();
    }
}

/// Put Windows' own swipe settings back exactly as they were.
pub fn restore_windows_gestures() {
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    if !TAKEN_OVER.swap(false, Ordering::SeqCst) {
        return;
    }
    let bp = backup_path();
    let Ok(text) = std::fs::read_to_string(&bp) else { return };
    for line in text.lines() {
        if let Some((name, val)) = line.split_once('=') {
            if val == "absent" {
                let _ = reg(&["delete", PTP_KEY, "/v", name, "/f"]);
            } else {
                let dec = u32::from_str_radix(val.trim_start_matches("0x"), 16).unwrap_or(1).to_string();
                let _ = reg(&["add", PTP_KEY, "/v", name, "/t", "REG_DWORD", "/d", &dec, "/f"]);
            }
        }
    }
    let _ = std::fs::remove_file(bp);
}

// ------------------------------------------------------- raw input reader

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Finger {
        link: u16,
        xmax: f32,
        ymax: f32,
        xmin: f32,
        ymin: f32,
    }

    struct Device {
        preparsed: Vec<u8>,
        fingers: Vec<Finger>,
        /// The link collection that carries the contact count
        count: Option<u16>,
    }

    struct Reader {
        devices: HashMap<isize, Option<Device>>,
        frames: HashMap<isize, Frames>,
        rec: Recognizer,
        t0: std::time::Instant,
    }

    static READER: Mutex<Option<Reader>> = Mutex::new(None);

    fn pp(d: &Device) -> PHIDP_PREPARSED_DATA {
        d.preparsed.as_ptr() as PHIDP_PREPARSED_DATA
    }

    unsafe fn open_device(h: HANDLE) -> Option<Device> {
        let mut size = 0u32;
        GetRawInputDeviceInfoW(h, RIDI_PREPARSEDDATA, std::ptr::null_mut(), &mut size);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetRawInputDeviceInfoW(h, RIDI_PREPARSEDDATA, buf.as_mut_ptr() as *mut c_void, &mut size) == u32::MAX {
            return None;
        }
        let mut dev = Device { preparsed: buf, fingers: vec![], count: None };
        let mut caps: HIDP_CAPS = std::mem::zeroed();
        if HidP_GetCaps(pp(&dev), &mut caps) != HIDP_STATUS_SUCCESS {
            return None;
        }
        let mut n = caps.NumberInputValueCaps;
        let mut vcaps: Vec<HIDP_VALUE_CAPS> = vec![std::mem::zeroed(); n as usize];
        if HidP_GetValueCaps(HidP_Input, vcaps.as_mut_ptr(), &mut n, pp(&dev)) != HIDP_STATUS_SUCCESS {
            return None;
        }
        // one "finger" per link collection that carries Generic Desktop X
        for vc in &vcaps[..n as usize] {
            let usage = if vc.IsRange != 0 { vc.Anonymous.Range.UsageMin } else { vc.Anonymous.NotRange.Usage };
            if vc.UsagePage == 0x0D && usage == 0x54 {
                dev.count = Some(vc.LinkCollection);
            }
            if vc.UsagePage == 0x01 && usage == 0x30 {
                let y = vcaps[..n as usize].iter().find(|c| {
                    let u = if c.IsRange != 0 { c.Anonymous.Range.UsageMin } else { c.Anonymous.NotRange.Usage };
                    c.UsagePage == 0x01 && u == 0x31 && c.LinkCollection == vc.LinkCollection
                });
                if let Some(y) = y {
                    dev.fingers.push(Finger {
                        link: vc.LinkCollection,
                        xmin: vc.LogicalMin as f32,
                        xmax: vc.LogicalMax as f32,
                        ymin: y.LogicalMin as f32,
                        ymax: y.LogicalMax as f32,
                    });
                }
            }
        }
        if dev.fingers.is_empty() {
            None
        } else {
            Some(dev)
        }
    }

    unsafe fn value(dev: &Device, page: u16, link: u16, usage: u16, report: &mut [u8]) -> Option<u32> {
        let mut v = 0u32;
        let st = HidP_GetUsageValue(HidP_Input, page, link, usage, &mut v, pp(dev), report.as_mut_ptr() as _, report.len() as u32);
        (st == HIDP_STATUS_SUCCESS).then_some(v)
    }

    unsafe fn tip(dev: &Device, link: u16, report: &mut [u8]) -> bool {
        let mut usages = [0u16; 16];
        let mut len = usages.len() as u32;
        let st = HidP_GetUsages(HidP_Input, 0x0D, link, usages.as_mut_ptr(), &mut len, pp(dev), report.as_mut_ptr() as _, report.len() as u32);
        st == HIDP_STATUS_SUCCESS && usages[..len as usize].contains(&0x42)
    }

    unsafe fn handle_input(lp: LPARAM) {
        let mut size = 0u32;
        let hdr = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        GetRawInputData(lp as HRAWINPUT, RID_INPUT, std::ptr::null_mut(), &mut size, hdr);
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize];
        if GetRawInputData(lp as HRAWINPUT, RID_INPUT, buf.as_mut_ptr() as *mut c_void, &mut size, hdr) != size {
            return;
        }
        let raw = &*(buf.as_ptr() as *const RAWINPUT);
        if raw.header.dwType != RIM_TYPEHID {
            return;
        }
        let hid = &raw.data.hid;
        let each = hid.dwSizeHid as usize;
        let count = hid.dwCount as usize;
        let data_off = std::mem::size_of::<RAWINPUTHEADER>() + 8; // after dwSizeHid + dwCount
        let mut guard = READER.lock().unwrap();
        let Some(reader) = guard.as_mut() else { return };
        let key = raw.header.hDevice as isize;
        if !reader.devices.contains_key(&key) {
            let d = open_device(raw.header.hDevice);
            if d.is_some() {
                DETECTED.store(true, Ordering::Relaxed);
            }
            reader.devices.insert(key, d);
        }
        let t = reader.t0.elapsed().as_secs_f64();
        let mut swipes = Vec::new();
        let frames = reader.frames.entry(key).or_default();
        if let Some(Some(dev)) = reader.devices.get(&key) {
            for i in 0..count {
                let start = data_off + i * each;
                if start + each > buf.len() {
                    break;
                }
                let mut report = buf[start..start + each].to_vec();
                let mut contacts = Vec::new();
                for f in &dev.fingers {
                    let (Some(x), Some(y)) = (value(dev, 0x01, f.link, 0x30, &mut report), value(dev, 0x01, f.link, 0x31, &mut report)) else {
                        continue;
                    };
                    let id = value(dev, 0x0D, f.link, 0x51, &mut report).unwrap_or(f.link as u32);
                    let down = tip(dev, f.link, &mut report);
                    let nx = (x as f32 - f.xmin) / (f.xmax - f.xmin).max(1.0);
                    let ny = (y as f32 - f.ymin) / (f.ymax - f.ymin).max(1.0);
                    contacts.push((id, down, nx, ny));
                }
                let n = dev.count.and_then(|l| value(dev, 0x0D, l, 0x54, &mut report)).map(|n| n as usize);
                if let Some(s) = frames.add(n, &contacts).and_then(|f| reader.rec.feed(&f, t)) {
                    swipes.push(s);
                }
            }
        }
        drop(guard);
        for s in swipes {
            on_swipe(s);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_INPUT {
            handle_input(lp);
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    /// What the touchpads of this PC say about themselves: slots, and whether they count.
    #[cfg(test)]
    pub fn describe_pads() -> Vec<(usize, bool, u32)> {
        unsafe {
            let size = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
            let mut n = 0;
            GetRawInputDeviceList(std::ptr::null_mut(), &mut n, size);
            let mut v: Vec<RAWINPUTDEVICELIST> = vec![std::mem::zeroed(); n as usize];
            GetRawInputDeviceList(v.as_mut_ptr(), &mut n, size);
            v.iter().filter_map(|d| {
                let mut i: RID_DEVICE_INFO = std::mem::zeroed();
                let mut s = std::mem::size_of::<RID_DEVICE_INFO>() as u32;
                i.cbSize = s;
                GetRawInputDeviceInfoW(d.hDevice, RIDI_DEVICEINFO, &mut i as *mut _ as *mut c_void, &mut s);
                if d.dwType != RIM_TYPEHID || i.Anonymous.hid.usUsagePage != 0x0D || i.Anonymous.hid.usUsage != 0x05 {
                    return None;
                }
                open_device(d.hDevice).map(|p| (p.fingers.len(), p.count.is_some(), i.Anonymous.hid.dwVendorId))
            }).collect()
        }
    }

    pub fn start() {
        *READER.lock().unwrap() = Some(Reader { devices: HashMap::new(), frames: HashMap::new(), rec: Recognizer::default(), t0: std::time::Instant::now() });
        std::thread::spawn(|| unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cls: Vec<u16> = "LaneKitTouchpad\0".encode_utf16().collect();
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: cls.as_ptr(),
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(0, cls.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), hinst, std::ptr::null());
            if hwnd.is_null() {
                return;
            }
            let dev = RAWINPUTDEVICE { usUsagePage: 0x0D, usUsage: 0x05, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
            if RegisterRawInputDevices(&dev, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn start() {}
}

pub use imp::start;

#[cfg(test)]
mod tests {
    use super::*;

    fn fingers(n: u32, x: f32, y: f32) -> Vec<(u32, f32, f32)> {
        (0..n).map(|i| (i, x + i as f32 * 0.05, y)).collect()
    }
    /// Swipe up with three fingers, `steps` reports of 8 ms each.
    fn up(r: &mut Recognizer, t0: f64, steps: u32, each: f32) -> Vec<Swipe> {
        let mut v: Vec<Swipe> = (0..steps).filter_map(|k| r.feed(&fingers(3, 0.4, 0.8 - k as f32 * each), t0 + k as f64 * 0.008)).collect();
        v.extend(r.feed(&[], t0 + steps as f64 * 0.008));
        v
    }
    const UP: Swipe = Swipe { fingers: 3, dir: Dir::Up };

    #[test]
    #[ignore = "looks at the touchpad of this PC"]
    fn this_pad() {
        println!("(slots, counts, vendor) {:?}", imp::describe_pads());
    }

    #[test]
    fn empty_slots_do_not_take_a_finger_away() {
        // five slots, three fingers, the two empty ones say id 0: that used to end finger 0
        let slots = |y: f32| vec![(0, true, 0.3, y), (1, true, 0.4, y), (2, true, 0.5, y), (0, false, 0.0, 0.0), (0, false, 0.0, 0.0)];
        let (mut f, mut r, mut got) = (Frames::default(), Recognizer::default(), vec![]);
        for k in 0..30 {
            let frame = f.add(Some(3), &slots(0.8 - k as f32 * 0.01)).expect("complete");
            assert_eq!(frame.len(), 3);
            got.extend(r.feed(&frame, k as f64 * 0.008));
        }
        assert_eq!(got, [UP]);
    }

    #[test]
    fn one_finger_per_report_makes_one_frame() {
        let mut f = Frames::default();
        assert_eq!(f.add(Some(3), &[(4, true, 0.1, 0.1)]), None);
        assert_eq!(f.add(Some(0), &[(5, true, 0.2, 0.1)]), None);
        assert_eq!(f.add(Some(0), &[(6, true, 0.3, 0.1)]).map(|v| v.len()), Some(3));
        assert_eq!(f.add(Some(0), &[(6, true, 0.3, 0.1), (0, false, 0.0, 0.0)]).map(|v| v.len()), Some(1), "a pad that does not count");
        let apart = [(1, true, 0.1, 0.1), (0, false, 0.0, 0.0), (2, true, 0.2, 0.1), (0, false, 0.0, 0.0), (3, true, 0.3, 0.1)];
        assert_eq!(f.add(Some(3), &apart).map(|v| v.len()), Some(3), "fingers in any slot");
        assert_eq!(f.add(Some(1), &[(4, false, 0.1, 0.1)]), Some(vec![]), "a finger that lifts is still counted");
        assert_eq!(f.add(None, &[(1, true, 0.0, 0.0), (2, false, 0.0, 0.0)]).map(|v| v.len()), Some(1));
    }

    #[test]
    fn a_quick_flick_counts_and_a_rest_does_not() {
        // 48 ms long and 6 % of the pad: over before the old rule even looked
        assert_eq!(up(&mut Recognizer::default(), 0.0, 6, 0.012), [UP]);
        assert_eq!(up(&mut Recognizer::default(), 0.0, 60, 0.0003), []);
    }

    #[test]
    fn swipe_after_swipe_after_swipe() {
        let mut r = Recognizer::default();
        for k in 0..20 {
            assert_eq!(up(&mut r, k as f64 * 0.25, 20, 0.01), [UP], "swipe {k}");
        }
    }

    #[test]
    fn fingers_that_land_and_lift_one_by_one_do_not_swipe() {
        // the middle of the hand jumps each time, but no finger moves
        let all = [(0, 0.2, 0.7), (1, 0.4, 0.3), (2, 0.6, 0.3), (3, 0.8, 0.6)];
        let mut r = Recognizer::default();
        for (k, n) in [1, 2, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 3, 2, 1, 0].into_iter().enumerate() {
            assert_eq!(r.feed(&all[..n], k as f64 * 0.02), None);
        }
    }

    #[test]
    fn one_swipe_even_if_a_finger_flutters() {
        let (mut r, mut n) = (Recognizer::default(), 0);
        for k in 0..60 {
            let mut f = fingers(3, 0.4, 0.9 - k as f32 * 0.01);
            if k % 13 == 12 {
                f.pop();
            }
            n += r.feed(&f, k as f64 * 0.008).is_some() as u32;
        }
        assert_eq!(n, 1);
    }

    #[test]
    fn four_finger_left_is_next_desktop() {
        let mut r = Recognizer::default();
        let mut got = None;
        for k in 0..20 {
            let t = k as f64 * 0.016;
            if let Some(s) = r.feed(&fingers(4, 0.6 - k as f32 * 0.02, 0.5), t) {
                got = Some(s);
            }
        }
        let s = got.expect("swipe");
        assert_eq!(s, Swipe { fingers: 4, dir: Dir::Left });
        let cfg = Config::default();
        assert_eq!(action_for(s, &cfg, false), Some(Action::WsNext));
    }

    #[test]
    fn three_finger_up_opens_mission_control_once() {
        let mut r = Recognizer::default();
        let mut n = 0;
        for k in 0..30 {
            if r.feed(&fingers(3, 0.4, 0.8 - k as f32 * 0.02), k as f64 * 0.016).is_some() {
                n += 1;
            }
        }
        assert_eq!(n, 1);
    }

    #[test]
    fn two_fingers_do_nothing() {
        let mut r = Recognizer::default();
        for k in 0..30 {
            assert!(r.feed(&fingers(2, 0.2 + k as f32 * 0.03, 0.5), k as f64 * 0.016).is_none());
        }
    }
}
