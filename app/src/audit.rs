//! Only with `--features audit`: counts every allocation and remembers who made the large ones.
//! `lanekit --cmd "audit <file>"` writes down what is alive.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

pub struct Count;
#[global_allocator]
static A: Count = Count;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static BLOCKS: AtomicUsize = AtomicUsize::new(0);
static MADE: AtomicUsize = AtomicUsize::new(0);
static SMALL: AtomicUsize = AtomicUsize::new(0);
const LEAST: usize = 2048;
type Stack = [usize; 40];
static WHO: Mutex<Option<HashMap<usize, (usize, Stack)>>> = Mutex::new(None);
thread_local!(static IN: Cell<bool> = const { Cell::new(false) });

fn add(p: *mut u8, n: usize) {
    LIVE.fetch_add(n, Relaxed);
    BLOCKS.fetch_add(1, Relaxed);
    MADE.fetch_add(1, Relaxed);
    if n < LEAST {
        SMALL.fetch_add(n, Relaxed);
        return;
    }
    let _ = IN.try_with(|i| {
        if !i.replace(true) {
            let mut s: Stack = [0; 40];
            unsafe { windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace(2, 40, s.as_mut_ptr() as *mut _, std::ptr::null_mut()) };
            WHO.lock().unwrap().get_or_insert_with(HashMap::new).insert(p as usize, (n, s));
            i.set(false);
        }
    });
}
fn sub(p: *mut u8, n: usize) {
    LIVE.fetch_sub(n, Relaxed);
    BLOCKS.fetch_sub(1, Relaxed);
    if n < LEAST {
        SMALL.fetch_sub(n, Relaxed);
        return;
    }
    let _ = IN.try_with(|i| {
        if !i.replace(true) {
            if let Some(m) = WHO.lock().unwrap().as_mut() {
                m.remove(&(p as usize));
            }
            i.set(false);
        }
    });
}
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        add(p, l.size());
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = System.alloc_zeroed(l);
        add(p, l.size());
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        sub(p, l.size());
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        sub(p, l.size());
        let q = System.realloc(p, l, n);
        add(q, n);
        q
    }
}
/// What parts of a loop cost: cycles since the last mark on this thread go to `name`.
static COST: Mutex<Vec<(&'static str, u64, u64)>> = Mutex::new(Vec::new());
pub fn mark(name: &'static str) {
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryThreadCycleTime(t: isize, c: *mut u64) -> i32;
    }
    thread_local!(static AT: Cell<u64> = const { Cell::new(0) });
    let mut c = 0;
    unsafe { QueryThreadCycleTime(-2, &mut c) };
    let was = AT.with(|a| a.replace(c));
    let mut l = COST.lock().unwrap();
    match l.iter_mut().find(|x| x.0 == name) {
        Some(x) => (x.1, x.2) = (x.1 + c - was, x.2 + 1),
        None => l.push((name, 0, 1)),
    }
}
pub fn write(path: &str) {
    IN.with(|i| i.set(true));
    let who: Vec<(usize, Stack)> = WHO.lock().unwrap().as_ref().map(|m| m.values().copied().collect()).unwrap_or_default();
    let mut by: HashMap<Stack, (usize, usize)> = HashMap::new();
    for (n, s) in who {
        let e = by.entry(s).or_default();
        *e = (e.0 + n, e.1 + 1);
    }
    let base = unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()) } as usize;
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
    let mut o = format!("live {} blocks {} made {} small {} base {base:x}\n", LIVE.load(Relaxed), BLOCKS.load(Relaxed), MADE.load(Relaxed), SMALL.load(Relaxed));
    unsafe {
        #[repr(C)]
        #[derive(Default)]
        struct Sum { cb: u32, used: usize, committed: usize, reserved: usize, most: usize }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetProcessHeaps(n: u32, h: *mut isize) -> u32;
            fn HeapSummary(h: isize, f: u32, s: *mut Sum) -> i32;
        }
        let mut h = [0isize; 64];
        let n = GetProcessHeaps(64, h.as_mut_ptr()) as usize;
        for x in &h[..n.min(64)] {
            let mut q = Sum { cb: std::mem::size_of::<Sum>() as u32, ..Default::default() };
            HeapSummary(*x, 0, &mut q);
            o += &format!("heap {x:x} used {} KB committed {} KB\n", q.used / 1024, q.committed / 1024);
        }
    }
    if let Some(c) = crate::pulse::ctx() {
        let t = c.tex_manager();
        let t = t.read();
        let mut l: Vec<_> = t.allocated().map(|(_, m)| (m.bytes_used(), m.name.clone(), m.size, m.options.mipmap_mode.is_some())).collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.0));
        o += &format!("heap textures {} with {} KB\n", l.len(), l.iter().map(|x| x.0).sum::<usize>() / 1024);
        for x in l.iter().take(25) {
            o += &format!("heap   {} KB {:?} mip {} {}\n", x.0 / 1024, x.2, x.3, x.1.chars().take(70).collect::<String>().replace('\n', " "));
        }
    }
    for x in std::mem::take(&mut *COST.lock().unwrap()) {
        o += &format!("heap cost {} {:.2} M cycles in {}\n", x.0, x.1 as f64 / 1e6, x.2);
    }
    for (s, (n, c)) in v.iter().take(400) {
        o += &format!("{n} {c}");
        for a in s.iter().take_while(|a| **a != 0) {
            o += &format!(" {:x}", a.wrapping_sub(base));
        }
        o += "\n";
    }
    let _ = std::fs::write(path, o);
    IN.with(|i| i.set(false));
}
