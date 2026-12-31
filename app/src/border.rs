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
        pinned(old);
    }
    if now != 0 && crate::platform::is_app_window(now, false) {
        paint(now, rgb(crate::theme::pal().accent));
    }
}
fn rgb(a: egui::Color32) -> u32 {
    a.r() as u32 | (a.g() as u32) << 8 | (a.b() as u32) << 16
}
/// The frame of a window that has no other reason for a colour: lavender while it is pinned.
pub fn pinned(h: isize) {
    if crate::pin::has(h) { paint(h, rgb(crate::glass::skin(&crate::shared::get().cfg.clone()).lav)) } else { plain(h) }
}
/// Windows' own colour.
pub fn plain(h: isize) {
    paint(h, 0xFFFF_FFFF);
}
