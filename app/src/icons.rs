//! App icons and the list of installed apps, both read from Windows itself.
//! Loading happens on one background thread; drawing never waits.

use egui::{Color32, ColorImage, TextureHandle};
use std::collections::HashMap;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Instant;
use windows::core::{GUID, HSTRING};
use windows::Win32::Foundation::{HWND, PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::UI::Shell::*;

/// Every picture in use, and when it was last drawn.
static CACHE: Mutex<Option<HashMap<String, (Option<TextureHandle>, Instant)>>> = Mutex::new(None);
static TX: OnceLock<Mutex<mpsc::Sender<(egui::Context, String)>>> = OnceLock::new();

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

/// The icon for a program path or a `shell:AppsFolder\…` id, when it is ready.
pub fn get(ctx: &egui::Context, key: &str) -> Option<TextureHandle> {
    if key.is_empty() || key.starts_with("demo:") {
        return None;
    }
    let mut g = CACHE.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(t) = m.get_mut(key) {
        t.1 = Instant::now();
        return t.0.clone();
    }
    m.insert(key.to_string(), (None, Instant::now()));
    drop(g);
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(egui::Context, String)>();
        let rx = std::sync::Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let rx = rx.clone();
            std::thread::Builder::new().name("icons".into()).spawn(move || {
            com();
            loop {
                let Ok((ctx, key)) = rx.lock().unwrap().recv() else { break };
                if let Some(img) = picture(&key) {
                    let t = ctx.load_texture(format!("icon:{key}"), img, crate::theme::SMOOTH);
                    CACHE.lock().unwrap().as_mut().unwrap().insert(key, (Some(t), Instant::now()));
                    for v in crate::surfaces() {
                        ctx.request_repaint_of(v);
                    }
                }
            }
            }).unwrap();
        }
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send((ctx.clone(), key.to_string()));
    None
}

/// Pixels of a finished picture. The largest an icon is drawn is 108.
const SIDE: usize = 128;

/// Let go of the pictures the app list has shown, except those in `keep`: 190 apps
/// are 60 MB. They wait a while first, the list is often opened twice.
pub fn trim(keep: &[String]) {
    let mut g = CACHE.lock().unwrap();
    if let Some(m) = g.as_mut().filter(|m| m.len() > keep.len()) {
        let n = m.len();
        m.retain(|k, v| v.1.elapsed().as_secs() < 12 || keep.contains(k));
        let gone = n - m.len();
        drop(g);
        if gone > 20 {
            // the drawing side frees them with its next picture; then Windows may have the room back
            crate::pulse::repaint(crate::OVERLAY_ID);
            std::thread::sleep(std::time::Duration::from_millis(400));
            crate::platform::give_back();
        }
    }
}

/// An app's picture in LaneKit's size.
fn picture(key: &str) -> Option<ColorImage> {
    let i = load(key, 256)?;
    // An old program only has small pictures. Windows then draws a thin frame with
    // the small one in the middle; take the small one and set it on a plate.
    if framed(&i) { load(key, 48).map(plated) } else { Some(even(i)) }
}
/// A line around the edge and nothing right behind it.
fn framed(i: &ColorImage) -> bool {
    let [w, h] = i.size;
    if w < 200 || h < 200 {
        return false;
    }
    let row = |y: usize| (0..w).filter(|x| i.pixels[y * w + x].a() > 24).count();
    let first = (0..h / 4).find(|y| row(*y) > w / 2);
    first.is_some_and(|y| (8..h / 5).all(|d| row(y + d) <= 14))
}
fn plated(i: ColorImage) -> ColorImage {
    const N: usize = SIDE;
    const IN: usize = SIDE * 92 / 160;
    let small = even(i);
    let src = image::RgbaImage::from_fn(N as u32, N as u32, |x, y| image::Rgba(small.pixels[y as usize * N + x as usize].to_array()));
    let s = image::imageops::resize(&src, IN as u32, IN as u32, image::imageops::FilterType::Triangle);
    let mut out = ColorImage::new([N, N], Color32::TRANSPARENT);
    let o = (N - IN) / 2;
    for y in 0..N {
        for x in 0..N {
            let d = crate::theme::squircle((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32) * N as f32;
            let shade = 250 - (y * 22 / N) as u8;
            let mut c = Color32::from_rgb(shade, shade, shade.saturating_add(3));
            if (o..o + IN).contains(&x) && (o..o + IN).contains(&y) {
                let p = s.get_pixel((x - o) as u32, (y - o) as u32).0;
                let k = 255 - p[3] as u32;
                let f = |a: u8, b: u8| (a as u32 + b as u32 * k / 255).min(255) as u8;
                c = Color32::from_rgb(f(p[0], c.r()), f(p[1], c.g()), f(p[2], c.b()));
            }
            out.pixels[y * N + x] = c.gamma_multiply((d + 0.5).clamp(0.0, 1.0));
        }
    }
    out
}

pub fn load(key: &str, size: i32) -> Option<ColorImage> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(crate::platform::expand_env(key)), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let img = bitmap(bmp);
        let _ = DeleteObject(bmp.into());
        img
    }
}

/// Give every icon the same visual size. Empty borders go, the picture itself
/// stays. A full square plate gets the corner of LaneKit's own icons.
fn even(img: ColorImage) -> ColorImage {
    const N: usize = SIDE;
    let [w, h] = img.size;
    let solid = |x: usize, y: usize| img.pixels[y * w + x].a();
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if solid(x, y) > 24 {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    if r <= l || b <= t {
        return img;
    }
    let (cw, ch) = (r - l, b - t);
    let full = (t..b).map(|y| (l..r).filter(|x| solid(*x, y) > 200).count()).sum::<usize>() as f32 / (cw * ch) as f32;
    let plate = full > 0.93 && (cw as f32 / ch as f32 - 1.0).abs() < 0.07;
    let k = N as f32 * if plate { 0.97 } else { 0.94 } / cw.max(ch) as f32;
    let (nw, nh) = (((cw as f32 * k).round() as u32).clamp(1, N as u32), ((ch as f32 * k).round() as u32).clamp(1, N as u32));
    let src = image::RgbaImage::from_fn(cw as u32, ch as u32, |x, y| image::Rgba(img.pixels[(y as usize + t) * w + x as usize + l].to_array()));
    let s = image::imageops::resize(&src, nw, nh, image::imageops::FilterType::CatmullRom);
    let (ox, oy) = ((N - nw as usize) / 2, (N - nh as usize) / 2);
    let mut out = ColorImage::new([N, N], Color32::TRANSPARENT);
    for (x, y, p) in s.enumerate_pixels() {
        let [r, g, b, a] = p.0;
        // sharpening may push a colour past its cover
        let mut c = Color32::from_rgba_premultiplied(r.min(a), g.min(a), b.min(a), a);
        let (px, py) = (ox + x as usize, oy + y as usize);
        if plate {
            let d = crate::theme::squircle((px as f32 + 0.5) / N as f32, (py as f32 + 0.5) / N as f32) * N as f32;
            c = c.gamma_multiply((d + 0.5).clamp(0.0, 1.0));
        }
        out.pixels[py * N + px] = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drawn(size: usize, from: usize, to: usize, round: bool) -> ColorImage {
        let mut i = ColorImage::new([size, size], Color32::TRANSPARENT);
        let (m, r) = ((from + to) as f32 / 2.0, (to - from) as f32 / 2.0);
        for y in from..to {
            for x in from..to {
                if !round || (x as f32 + 0.5 - m).hypot(y as f32 + 0.5 - m) <= r {
                    i.pixels[y * size + x] = Color32::RED;
                }
            }
        }
        i
    }
    fn width(i: &ColorImage) -> usize {
        let w = i.size[0];
        i.pixels[w * (w / 2)..w * (w / 2 + 1)].iter().filter(|c| c.a() > 127).count()
    }
    #[test]
    fn icons_get_one_size() {
        let a = even(drawn(256, 0, 256, true));
        let b = even(drawn(256, 40, 216, true));
        let c = even(drawn(48, 8, 40, true));
        assert!(width(&a).abs_diff(width(&b)) <= 1 && width(&a).abs_diff(width(&c)) <= 2, "{} {} {}", width(&a), width(&b), width(&c));
    }
    #[test]
    fn a_small_picture_in_a_frame_is_noticed() {
        let mut f = drawn(256, 104, 152, false);
        for k in 0..256 {
            for p in [k, 255 * 256 + k, k * 256, k * 256 + 255] {
                f.pixels[p] = Color32::GRAY;
            }
        }
        assert!(framed(&f));
        assert!(!framed(&drawn(256, 0, 256, false)) && !framed(&drawn(256, 40, 216, true)) && !framed(&drawn(256, 0, 256, true)));
        let p = plated(drawn(48, 0, 48, false));
        assert_eq!((p.pixels[0].a(), p.pixels[64 * SIDE + 64]), (0, Color32::RED));
    }
    /// cargo test frames -- --ignored --nocapture: what Windows gives for old icons
    #[test]
    #[ignore]
    fn frames() {
        for a in installed().iter().filter(|a| ["About Java", "XAMPP Control Panel", "Database Compare"].contains(&a.name.as_str())) {
            let i = load(&a.target, 256).unwrap();
            let [w, h] = i.size;
            println!("{} {w}x{h} framed {}", a.name, framed(&i));
            for y in [0, 1, 2, 3, 4, 5, 8, 20, 40] { println!("  row {y}: {} over 24, {} over 0", (0..w).filter(|x| i.pixels[y * w + x].a() > 24).count(), (0..w).filter(|x| i.pixels[y * w + x].a() > 0).count()); }
        }
    }
    #[test]
    fn square_plates_get_round_corners_and_round_ones_keep_theirs() {
        let p = even(drawn(256, 0, 256, false));
        assert_eq!(p.pixels[3 * SIDE + 3].a(), 0);
        assert_eq!(p.pixels[64 * SIDE + 64], Color32::RED);
        assert!(width(&p) >= 122);
        let empty = even(ColorImage::new([64, 64], Color32::TRANSPARENT));
        assert_eq!(empty.size, [64, 64]);
    }
}

unsafe fn bitmap(b: HBITMAP) -> Option<ColorImage> {
    let mut bm = BITMAP::default();
    GetObjectW(b.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let n = GetDIBits(dc, b, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if n == 0 {
        return None;
    }
    let opaque = buf.chunks_exact(4).all(|c| c[3] == 0);
    let pixels = buf.chunks_exact(4).map(|c| Color32::from_rgba_premultiplied(c[2], c[1], c[0], if opaque { 255 } else { c[3] })).collect();
    Some(ColorImage { size: [w as usize, h as usize], pixels })
}

/// The Start Menu id of a window (needed for Store apps, which all share one exe).
pub fn window_app_id(hwnd: isize) -> Option<String> {
    const KEY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(HWND(hwnd as *mut _)).ok()?;
        let v = s.GetValue(&KEY).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        t.filter(|t| !t.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    /// what to launch, also the icon key
    pub target: String,
    /// "App" | "Store" | "Tool"
    pub kind: &'static str,
}

/// Every app in the Windows app list, plus a few system tools.
pub fn installed() -> Vec<App> {
    com();
    let mut out = vec![];
    unsafe {
        let run = || -> windows::core::Result<Vec<App>> {
            let mut v = vec![];
            let folder: IShellItem = SHCreateItemFromParsingName(windows::core::w!("shell:AppsFolder"), None)?;
            let e: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut one = [None];
                let mut n = 0;
                if e.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(it) = one[0].take() else { break };
                let get = |k| -> Option<String> {
                    let p = it.GetDisplayName(k).ok()?;
                    let s = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    s
                };
                if let (Some(name), Some(id)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_PARENTRELATIVEPARSING)) {
                    let low = name.to_lowercase();
                    // manuals and web pages are in the Start Menu too, but they are no apps
                    let end = id.to_lowercase();
                    let paper = [".txt", ".chm", ".htm", ".html", ".url", ".pdf", ".rtf", ".hlp", ".md", ".doc", ".ini"].iter().any(|e| end.ends_with(e));
                    if paper || low.contains("uninstall") || low.contains("readme") || id.starts_with("http") {
                        continue;
                    }
                    let kind = if id.contains('!') { "Store" } else { "App" };
                    v.push(App { name, target: format!("shell:AppsFolder\\{id}"), kind });
                }
            }
            Ok(v)
        };
        out.extend(run().unwrap_or_default());
    }
    for (n, t) in [("Task Manager", "taskmgr.exe"), ("Device Manager", "devmgmt.msc"), ("Disk Management", "diskmgmt.msc"), ("Services", "services.msc"), ("Event Viewer", "eventvwr.msc"), ("Network Connections", "ncpa.cpl"), ("Programs and Features", "appwiz.cpl"), ("Registry Editor", "regedit.exe"), ("Startup Folder", "shell:startup")] {
        if !out.iter().any(|a: &App| a.name.eq_ignore_ascii_case(n)) {
            out.push(App { name: n.into(), target: t.into(), kind: "Tool" });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

