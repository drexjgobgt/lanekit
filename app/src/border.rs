//! Focus border: colours the thin frame Windows 11 draws around the active window.

use crate::config::Config;
use std::sync::atomic::{AtomicIsize, Ordering};

static LAST: AtomicIsize = AtomicIsize::new(0);

fn paint(h: isize, c: u32) {
    use windows_sys::Win32::Graphics::Dwm::*;
    unsafe { DwmSetWindowAttribute(h as _, DWMWA_BORDER_COLOR as u32, &c as *const _ as *const _, 4) };
}

pub fn update(cfg: &Config) {
    let now = if cfg.focus_border { crate::shared::get().foreground } else { 0 };
    let old = LAST.swap(now, Ordering::Relaxed);
    if old != 0 && old != now {
        paint(old, 0xFFFF_FFFF); // Windows' own colour
    }
    if now != 0 && crate::platform::is_app_window(now, false) {
        let a = crate::theme::pal().accent;
        paint(now, a.r() as u32 | (a.g() as u32) << 8 | (a.b() as u32) << 16);
    }
}
