//! The numbers of the system monitor. Processor and memory are kept all the time, they are
//! known anyway; everything else is read only while the panel is open.

use crate::platform as p;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Seconds that are kept.
pub const LONG: usize = 60;
pub type Row = VecDeque<f32>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub name: String,
    /// share of the whole processor, in percent
    pub cpu: f32,
    pub mem: u64,
}
/// What the third ring shows. A temperature only where Windows has one that moves: without
/// administrator rights many laptops give a fixed number, and that is not a temperature.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Third {
    #[default]
    Gpu,
    Temp,
}
#[derive(Clone, Default)]
pub struct View {
    pub cpu: Row,
    pub ram: Row,
    /// percent, or degrees
    pub third: Row,
    pub kind: Third,
    /// the newest of them, kept while nobody looks
    pub last: Option<f32>,
    /// bytes a second
    pub down: Row,
    pub up: Row,
    /// bytes free where Windows lives, and how many there are
    pub disk: (u64, u64),
    pub procs: Vec<Proc>,
}
static V: Mutex<Option<View>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut View) -> R) -> R {
    f(V.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(View::default))
}
fn push(r: &mut Row, v: f32) {
    if r.len() >= LONG {
        r.pop_front();
    }
    r.push_back(v);
}
pub fn view() -> View {
    with(|v| v.clone())
}
/// Once a second, from the status loop.
pub fn tick(cpu: u32, ram: u32) {
    with(|v| {
        push(&mut v.cpu, cpu as f32);
        push(&mut v.ram, ram as f32);
    });
}
/// Made-up numbers for pictures.
pub fn demo() {
    let wave = |a: f32, b: f32, s: f32| (0..LONG).map(|i| { let t = i as f32 / 60.0 * s; a + b * ((t * 9.0).sin() * 0.5 + (t * 23.0 + 1.0).sin() * 0.3 + (t * 41.0).sin() * 0.2) }).collect::<Row>();
    let proc = |n: &str, cpu, mb: u64| Proc { name: n.into(), cpu, mem: mb << 20 };
    with(|v| {
        *v = View { cpu: wave(12.0, 7.0, 1.0), ram: wave(46.0, 3.0, 0.4), third: wave(24.0, 12.0, 0.8), kind: Third::Gpu, last: None, down: wave(3.4e6, 1.6e6, 1.0), up: wave(5.2e5, 3.0e5, 1.3), disk: (142 << 30, 476 << 30), procs: vec![proc("Raven Browser", 6.2, 1240), proc("Ember Music", 2.1, 236), proc("Indigo Code", 1.4, 812), proc("Comet Chat", 0.8, 412), proc("Files", 0.3, 96)] };
        *v.cpu.back_mut().unwrap() = 14.0;
        *v.ram.back_mut().unwrap() = 48.0;
    });
}

/// 4.2 MB/s, 820 KB/s
pub fn speed(b: f32) -> String {
    if b >= 1e6 { format!("{:.1} MB/s", b / 1e6) } else { format!("{:.0} KB/s", b / 1e3) }
}
pub fn size(b: u64) -> String {
    let gb = b as f64 / (1u64 << 30) as f64;
    if gb >= 1024.0 { format!("{:.1} TB", gb / 1024.0) } else if gb >= 1.0 { format!("{gb:.*} GB", (gb < 10.0) as usize) } else { format!("{:.0} MB", gb * 1024.0) }
}
/// Hours and minutes since the start, or days and hours.
pub fn uptime() -> (u64, u64, u64) {
    let m = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 60_000;
    (m / 1440, m / 60 % 24, m % 60)
}

/// One look at the graphics card after the start, so that the first panel has a number too.
/// Another process looks: the counters of Windows would keep 4 MB of our memory for good.
pub fn first() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let Ok(out) = std::process::Command::new(exe).arg("--gpu").creation_flags(0x0800_0000 | 0x4000).output() else { return };
    if let Ok(x) = String::from_utf8_lossy(&out.stdout).trim().parse() {
        with(|v| if v.last.is_none() { v.last = Some(x) });
    }
}
/// The other process.
pub fn helper() {
    let Some(mut c) = Counters::open() else { return };
    std::thread::sleep(Duration::from_millis(400));
    if let Some((Third::Gpu, x)) = c.read() {
        println!("{x}");
    }
}

/// Read on while the panel is open. One thread, however often it is opened.
pub fn watch() {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut c = Counters::open();
        let (mut net, mut at) = (traffic(), Instant::now());
        let mut procs = Procs::default();
        let mut first = true;
        loop {
            // the first numbers come soon, then once a second
            std::thread::sleep(Duration::from_millis(if first { 350 } else { 1000 }));
            first = false;
            let open = crate::shared::get().panel;
            let list = crate::control::lists_programs();
            if !open {
                break;
            }
            let (now, t) = (traffic(), at.elapsed().as_secs_f32().max(0.05));
            // an adapter that goes takes its bytes with it
            let rate = [0, 1].map(|i| now[i].saturating_sub(net[i]) as f32 / t);
            (net, at) = (now, Instant::now());
            let third = c.as_mut().and_then(Counters::read);
            let top = list.then(|| procs.read());
            if !list {
                procs = Procs::default();
            }
            let disk = disk();
            with(|v| {
                push(&mut v.down, rate[0]);
                push(&mut v.up, rate[1]);
                if let Some((k, x)) = third {
                    if k != v.kind {
                        v.third.clear();
                        v.kind = k;
                    }
                    push(&mut v.third, x);
                    v.last = Some(x);
                }
                v.disk = disk;
                if let Some(t) = top {
                    v.procs = t;
                }
            });
            crate::pulse::repaint(crate::NOTCH_ID);
        }
        // the lines of another hour are not the last minute
        with(|v| for r in [&mut v.third, &mut v.down, &mut v.up] { r.clear() });
        ON.store(false, Ordering::SeqCst);
        if crate::shared::get().panel {
            watch(); // opened again while this was ending
        }
    });
}

/// Bytes in and out of the real network cards since the start.
fn traffic() -> [u64; 2] {
    use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    unsafe {
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return [0; 2];
        }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        // bit 0: hardware; bit 1: a filter that counts the same bytes once more
        let sum = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 3 == 1).fold([0u64; 2], |s, r| [s[0] + r.InOctets, s[1] + r.OutOctets]);
        FreeMibTable(t as *const _);
        sum
    }
}
fn disk() -> (u64, u64) {
    let root = format!("{}\\", std::env::var("SystemDrive").unwrap_or("C:".into()));
    let (mut free, mut all) = (0u64, 0u64);
    unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(p::wide(&root).as_ptr(), &mut free, &mut all, std::ptr::null_mut()) };
    (free, all)
}

/// Windows' own counters: the graphics card and the thermal zones.
struct Counters {
    query: isize,
    gpu: isize,
    heat: isize,
}
impl Counters {
    fn open() -> Option<Self> {
        use windows_sys::Win32::System::Performance::*;
        let mut c = Counters { query: 0, gpu: 0, heat: 0 };
        unsafe {
            if PdhOpenQueryW(std::ptr::null(), 0, &mut c.query) != 0 {
                return None;
            }
            for (path, to) in [("\\GPU Engine(*)\\Utilization Percentage", &mut c.gpu), ("\\Thermal Zone Information(*)\\Temperature", &mut c.heat)] {
                if PdhAddEnglishCounterW(c.query, p::wide(path).as_ptr(), 0, to) != 0 {
                    *to = 0;
                }
            }
            PdhCollectQueryData(c.query);
        }
        Some(c)
    }
    fn all(counter: isize) -> Vec<(String, f32)> {
        use windows_sys::Win32::System::Performance::*;
        if counter == 0 {
            return vec![];
        }
        let (mut size, mut n) = (0u32, 0u32);
        unsafe {
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut n, std::ptr::null_mut()) != PDH_MORE_DATA || size == 0 {
                return vec![];
            }
            // items of eight-byte alignment, with their names behind them
            let mut buf = vec![0u64; size as usize / 8 + 1];
            let at = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut n, at) != 0 {
                return vec![];
            }
            std::slice::from_raw_parts(at, n as usize).iter().filter(|i| i.FmtValue.CStatus <= 1).map(|i| {
                let long = (0..).take_while(|k| *i.szName.add(*k) != 0).count();
                (String::from_utf16_lossy(std::slice::from_raw_parts(i.szName, long)), i.FmtValue.Anonymous.doubleValue as f32)
            }).collect()
        }
    }
    fn read(&mut self) -> Option<(Third, f32)> {
        if unsafe { windows_sys::Win32::System::Performance::PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        let heat: Vec<f32> = Self::all(self.heat).into_iter().map(|z| z.1 - 273.15).collect();
        if let Some(t) = warm(&heat) {
            return Some((Third::Temp, t));
        }
        (self.gpu != 0).then(|| (Third::Gpu, busiest(&Self::all(self.gpu))))
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::System::Performance::PdhCloseQuery(self.query) };
    }
}
/// The hottest zone, once it has been seen to move.
fn warm(zones: &[f32]) -> Option<f32> {
    static SEEN: Mutex<Option<(f32, f32)>> = Mutex::new(None);
    moved(&mut SEEN.lock().unwrap(), zones)
}
fn moved(seen: &mut Option<(f32, f32)>, zones: &[f32]) -> Option<f32> {
    let t = zones.iter().copied().filter(|t| (20.0..115.0).contains(t)).fold(0.0, f32::max);
    if t == 0.0 {
        return None;
    }
    let (lo, hi) = seen.map_or((t, t), |s| (s.0.min(t), s.1.max(t)));
    *seen = Some((lo, hi));
    (hi - lo >= 2.0).then_some(t)
}
/// Every program has its share of an engine; like Task Manager, the busiest engine counts.
fn busiest(all: &[(String, f32)]) -> f32 {
    let mut sum: HashMap<&str, f32> = HashMap::new();
    for (n, v) in all {
        *sum.entry(n.find("luid").map_or(n, |i| &n[i..])).or_default() += v;
    }
    sum.into_values().fold(0.0, f32::max).min(100.0)
}

/// Processor time of every process at the last look.
#[derive(Default)]
struct Procs {
    was: HashMap<usize, i64>,
    at: Option<Instant>,
}
impl Procs {
    /// The programs that do the most, five of them.
    fn read(&mut self) -> Vec<Proc> {
        let all = snapshot();
        let span = self.at.map_or(0.0, |t| t.elapsed().as_secs_f32()) * 1e7 * std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        self.at = Some(Instant::now());
        let mut by: HashMap<String, Proc> = HashMap::new();
        for (pid, name, time, mem) in &all {
            let e = by.entry(name.to_lowercase()).or_insert_with(|| Proc { name: name.trim_end_matches(".exe").to_string(), ..Default::default() });
            e.mem += mem;
            if let (Some(w), true) = (self.was.get(pid), span > 0.0) {
                e.cpu += (time - w).max(0) as f32 / span * 100.0;
            }
        }
        self.was = all.into_iter().map(|p| (p.0, p.2)).collect();
        let mut v: Vec<Proc> = by.into_values().collect();
        v.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem)));
        v.truncate(5);
        v
    }
}
/// Id, program, processor time and private memory of everything that runs, in one question.
fn snapshot() -> Vec<(usize, String, i64, u64)> {
    use windows_sys::Wdk::System::SystemInformation::NtQuerySystemInformation;
    use windows_sys::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION as Info;
    let mut buf: Vec<u64> = vec![0; 64 << 10];
    let mut need = 0u32;
    for _ in 0..4 {
        let r = unsafe { NtQuerySystemInformation(5, buf.as_mut_ptr() as *mut _, buf.len() as u32 * 8, &mut need) };
        if r == 0 {
            break;
        }
        buf = vec![0; need as usize / 8 + (8 << 10)];
        need = 0;
    }
    if need == 0 {
        return vec![];
    }
    let (mut v, mut at) = (vec![], 0usize);
    loop {
        let i = unsafe { &*((buf.as_ptr() as *const u8).add(at) as *const Info) };
        let num = |o: usize| i64::from_le_bytes(i.Reserved1[o..o + 8].try_into().unwrap());
        let pid = i.UniqueProcessId as usize;
        if pid != 0 {
            let n = i.ImageName;
            let name = if n.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(n.Buffer, n.Length as usize / 2) }) };
            v.push((pid, name, num(32) + num(40), num(0) as u64));
        }
        if i.NextEntryOffset == 0 {
            return v;
        }
        at += i.NextEntryOffset as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_never_moves_is_no_temperature() {
        let mut s = None;
        for _ in 0..50 {
            assert_eq!(moved(&mut s, &[27.85, 0.0, -273.15]), None);
        }
        assert_eq!(moved(&mut s, &[28.9]), None);
        assert_eq!(moved(&mut s, &[41.0, 38.0]), Some(41.0));
        assert_eq!(moved(&mut s, &[41.0]), Some(41.0), "from then on it is one");
        assert_eq!(moved(&mut None, &[]), None);
        assert_eq!(moved(&mut None, &[200.0]), None);
    }

    #[test]
    fn the_busiest_engine_counts() {
        let e = |n: &str, v| (n.to_string(), v);
        let all = [e("pid_4_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 12.0), e("pid_9_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 20.0), e("pid_9_luid_0x0_0x1_phys_0_eng_1_engtype_Copy", 25.0)];
        assert_eq!(busiest(&all), 32.0);
        assert_eq!(busiest(&[]), 0.0);
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!((speed(4.21e6), speed(8.2e5), speed(0.0)), ("4.2 MB/s".into(), "820 KB/s".into(), "0 KB/s".into()));
        assert_eq!((size(142 << 30), size(3 << 29), size(700 << 20)), ("142 GB".into(), "1.5 GB".into(), "700 MB".into()));
    }

    /// The real PC: what we say has to be what Windows says elsewhere.
    #[test]
    fn windows_answers() {
        let v = snapshot();
        let me = v.iter().find(|x| x.0 == std::process::id() as usize).expect("we run ourselves");
        assert!(v.len() > 30 && me.3 > 1 << 20 && me.1.ends_with(".exe"), "{me:?}");
        let mut p = Procs::default();
        p.read();
        let t = Instant::now();
        let mut n = 0u64;
        while t.elapsed().as_millis() < 700 {
            n = n.wrapping_mul(31).wrapping_add(7);
        }
        std::hint::black_box(n);
        let top = p.read();
        let one = 100.0 / std::thread::available_parallelism().unwrap().get() as f32;
        let mine = me.1.trim_end_matches(".exe");
        let got = top.iter().find(|x| x.name == mine).map_or(0.0, |x| x.cpu);
        assert!(got > one * 0.6, "one core is {one}, we were {got}: {top:?}");
        let (free, all) = disk();
        assert!(free > 0 && free < all);
        let mut c = Counters::open().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let t = Instant::now();
        let r = c.read();
        println!("traffic {:?}, third {r:?} in {:?}, up {:?}", traffic(), t.elapsed(), uptime());
        assert!(r.is_none_or(|r| (0.0..=115.0).contains(&r.1)));
    }
}
