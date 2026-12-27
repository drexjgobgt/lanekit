//! Wallpapers. The built-in ones are landscapes painted by code (no bundled
//! pictures); a folder of your own can be added. Also the picker.

use crate::shared;
use crate::motion::{self, enter, Feel};
use crate::theme::{self, pal, semi, tr};
use crate::{fx, platform as p};
use egui::{pos2, vec2, Align2, Color32, ColorImage, CornerRadius, Rect, Stroke, TextureHandle};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

struct Scene {
    name: &'static str,
    en: &'static str,
    /// sky top, sky bottom, sun, far ridge, near ridge, water
    c: [u32; 6],
    sun: (f32, f32),
    seed: f32,
}
const SCENES: &[Scene] = &[
    Scene { name: "Danau Pagi", en: "Morning Lake", c: [0x9CC3CF, 0xF1E3D3, 0xFFF6DC, 0xA9C3CE, 0x2E4F50, 0x5E9AA3], sun: (0.5, 0.47), seed: 1.3 },
    Scene { name: "Senja Merah", en: "Red Dusk", c: [0x2B1B4D, 0xF27A54, 0xFFE0A3, 0x7A3F6D, 0x1C1030, 0x6B2F55], sun: (0.66, 0.55), seed: 4.1 },
    Scene { name: "Malam Aurora", en: "Aurora Night", c: [0x050B1F, 0x0F4C5C, 0x7CFFCB, 0x123A4A, 0x040A14, 0x0B2F3D], sun: (0.35, 0.3), seed: 7.7 },
    Scene { name: "Gurun Emas", en: "Golden Desert", c: [0x3F6C93, 0xF7D9A1, 0xFFF3CF, 0xD99C5B, 0x7A4423, 0xC98B52], sun: (0.74, 0.38), seed: 2.9 },
    Scene { name: "Kabut Pinus", en: "Pine Mist", c: [0x86A39C, 0xE0E8DF, 0xFFFFFF, 0x8FAFA5, 0x1D3730, 0x6F9489], sun: (0.42, 0.33), seed: 9.4 },
    Scene { name: "Biru Kutub", en: "Polar Blue", c: [0x10305E, 0x9FD0F2, 0xFFFFFF, 0x7FB0DC, 0x123157, 0x2F6CA6], sun: (0.58, 0.44), seed: 5.6 },
    Scene { name: "Sakura", en: "Sakura", c: [0x6B3E75, 0xFBC7D4, 0xFFF1E6, 0xC687AB, 0x40204D, 0xA76796], sun: (0.3, 0.46), seed: 3.2 },
    Scene { name: "Bara", en: "Embers", c: [0x120608, 0x8C2A1C, 0xFFB45E, 0x54181A, 0x0B0305, 0x3C1014], sun: (0.5, 0.58), seed: 8.8 },
];

/// Paint built-in landscape `i`.
pub fn scene(i: usize, w: usize, h: usize) -> ColorImage {
    let s = &SCENES[i % SCENES.len()];
    let c = s.c.map(theme::hex);
    let f = |x: f32, k: f32, a: f32| (x * k + s.seed * a).sin();
    let ridge = |x: f32, n: usize| -> f32 {
        let k = 2.2 + n as f32 * 1.7;
        let y = f(x, k, 1.0) * 0.5 + f(x, k * 2.3, 2.1) * 0.27 + f(x, k * 5.1, 3.7) * 0.13 + f(x, k * 11.0, 1.9) * 0.05 + f(x, k * 27.0, 4.3) * 0.02;
        let base = [0.44, 0.5, 0.555, 0.6][n];
        base - (y * 0.5 + 0.35).max(0.0) * [0.2, 0.15, 0.09, 0.05][n]
    };
    const WATER: f32 = 0.64;
    let cols: Vec<[f32; 4]> = (0..w).map(|x| { let u = x as f32 / w as f32; [ridge(u, 0), ridge(u, 1), ridge(u, 2), ridge(u, 3)] }).collect();
    let ar = w as f32 / h as f32;
    let land = |u: f32, y: f32, r: &[f32; 4]| -> Color32 {
        for n in (0..4).rev() {
            if y > r[n] {
                let t = n as f32 / 3.0;
                let haze = ((y - r[n]) * 5.0).min(1.0) * 0.22;
                return theme::mix(theme::mix(c[3], c[4], t), c[1], haze * (1.0 - t * 0.7));
            }
        }
        let sky = theme::mix(c[0], c[1], (y / 0.55).clamp(0.0, 1.0).powf(1.15));
        let d = (((u - s.sun.0) * ar).powi(2) + (y - s.sun.1).powi(2)).sqrt();
        let glow = (1.0 - d * 2.6).max(0.0).powi(2) * 0.55 + if d < 0.045 { 1.0 } else { ((0.052 - d) / 0.007).clamp(0.0, 1.0) };
        theme::mix(sky, c[2], glow.min(1.0))
    };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let v = y as f32 / h as f32;
        for (x, r) in cols.iter().enumerate() {
            let u = x as f32 / w as f32;
            let col = if v < WATER {
                land(u, v, r)
            } else {
                // the lake mirrors the land, darker and slightly rippled
                let dv = v - WATER;
                let shift = ((v * 260.0 + (u * 40.0).sin() * 2.0).sin() * 0.0035 * (1.0 + dv * 8.0) * w as f32) as i32;
                let xi = (x as i32 + shift).clamp(0, w as i32 - 1) as usize;
                let m = land(xi as f32 / w as f32, WATER - dv * 1.25, &cols[xi]);
                theme::mix(m, c[5], 0.34 + dv * 0.9)
            };
            px.push(col);
        }
    }
    ColorImage { size: [w, h], pixels: px }
}

// ------------------------------------------------------------- the library

#[derive(Clone, PartialEq, Debug)]
pub enum Item {
    Anime(usize),
    Scene(usize),
    File(PathBuf),
}
impl Item {
    /// What is shown, in the language of the app.
    pub fn name(&self) -> String {
        match self {
            Item::Anime(i) => tr(crate::anime::NAMES[*i].0, crate::anime::NAMES[*i].1).into(),
            Item::Scene(i) => tr(SCENES[*i].name, SCENES[*i].en).into(),
            Item::File(_) => self.key(),
        }
    }
    /// What is saved: it stays the same in every language.
    pub fn key(&self) -> String {
        match self {
            Item::Anime(i) => crate::anime::NAMES[*i].0.into(),
            Item::Scene(i) => SCENES[*i].name.into(),
            Item::File(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
}
static FILES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Your own pictures: the folder from Settings, or Pictures\LaneKit Wallpaper (Pictures\LaneKit holds screen captures).
pub fn folder() -> String {
    let d = shared::get().cfg.wallpaper_folder.clone();
    p::expand_env(if d.trim().is_empty() { "%USERPROFILE%\\Pictures\\LaneKit Wallpaper" } else { d.trim() })
}
pub fn rescan() {
    let dir = folder();
    let mut v = vec![];
    if !dir.is_empty() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            v = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))).take(300).collect();
            v.sort();
        }
    }
    *FILES.lock().unwrap() = v;
}
pub fn library() -> Vec<Item> {
    (0..crate::anime::NAMES.len()).map(Item::Anime).chain((0..SCENES.len()).map(Item::Scene)).chain(FILES.lock().unwrap().iter().cloned().map(Item::File)).collect()
}

fn load(path: &std::path::Path, max: u32) -> Option<ColorImage> {
    let i = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let i = if i.width() > max { i.thumbnail(max, max) } else { i }.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i))
}

type Thumbs = HashMap<String, Option<TextureHandle>>;
static THUMBS: Mutex<Option<Thumbs>> = Mutex::new(None);

/// A small picture of `it`, painted or decoded in the background.
pub fn thumb(ctx: &egui::Context, it: &Item, w: usize) -> Option<TextureHandle> {
    let key = format!("{it:?}{w}");
    let mut g = THUMBS.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(t) = m.get(&key) {
        return t.clone();
    }
    m.insert(key.clone(), None);
    let (ctx, it, vp) = (ctx.clone(), it.clone(), ctx.viewport_id());
    std::thread::spawn(move || {
        let img = match &it {
            Item::Anime(i) => Some(crate::anime::paint(*i, w, w * 9 / 16)),
            Item::Scene(i) => Some(scene(*i, w, w * 9 / 16)),
            Item::File(f) => load(f, w as u32),
        };
        if let Some(i) = img {
            let t = ctx.load_texture(&key, i, egui::TextureOptions::LINEAR);
            if let Some(m) = THUMBS.lock().unwrap().as_mut() {
                m.insert(key, Some(t));
            }
            crate::repaint_live(&ctx, vp);
        }
    });
    None
}
/// Free the pictures again.
pub fn drop_thumbs() {
    *THUMBS.lock().unwrap() = None;
}

static DESK: Mutex<Option<Option<TextureHandle>>> = Mutex::new(None);
static SOFT: Mutex<Option<Option<TextureHandle>>> = Mutex::new(None);
/// The desktop's picture out of focus, for behind the app list. Small: 0.5 MB.
pub fn soft(ctx: &egui::Context) -> Option<TextureHandle> {
    let mut g = SOFT.lock().unwrap();
    if let Some(t) = g.as_ref() {
        return t.clone();
    }
    *g = Some(None);
    let (ctx, vp, demo) = (ctx.clone(), ctx.viewport_id(), crate::shared::is_demo());
    std::thread::spawn(move || {
        let img = if demo { crate::anime::paint(0, 160, 90) } else { load(std::path::Path::new(&p::desktop_wallpaper()), 160).unwrap_or_else(|| scene(0, 160, 90)) };
        let [w, h] = img.size;
        let rgb = image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = img.pixels[y as usize * w + x as usize]; image::Rgb([c.r(), c.g(), c.b()]) });
        let big = image::imageops::resize(&image::imageops::blur(&rgb, 5.0), 480, (480 * h / w.max(1)).max(1) as u32, image::imageops::FilterType::CatmullRom);
        let i = ColorImage::from_rgb([big.width() as usize, big.height() as usize], &big);
        let t = ctx.load_texture("soft", i, egui::TextureOptions::LINEAR);
        *SOFT.lock().unwrap() = Some(Some(t));
        crate::repaint_live(&ctx, vp);
    });
    None
}
pub fn forget() {
    *SOFT.lock().unwrap() = None;
    *DESK.lock().unwrap() = None;
}
/// The picture that is on the desktop now.
pub fn current(ctx: &egui::Context) -> Option<TextureHandle> {
    if crate::shared::is_demo() {
        return thumb(ctx, &Item::Anime(0), 1600);
    }
    let mut g = DESK.lock().unwrap();
    if let Some(t) = g.as_ref() {
        return t.clone();
    }
    *g = Some(None);
    let (ctx, vp) = (ctx.clone(), ctx.viewport_id());
    std::thread::spawn(move || {
        let img = load(std::path::Path::new(&p::desktop_wallpaper()), 1600).unwrap_or_else(|| scene(0, 960, 540));
        let t = ctx.load_texture("desktop", img, egui::TextureOptions::LINEAR);
        *DESK.lock().unwrap() = Some(Some(t));
        crate::repaint_live(&ctx, vp);
    });
    None
}

// ---------------------------------------------------------------- applying

fn apply(it: &Item) -> Result<(), String> {
    let path = match it {
        Item::File(f) => f.clone(),
        Item::Anime(i) | Item::Scene(i) => {
            let dir = crate::config::Config::dir().join("wallpapers");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let m = p::primary_monitor().0;
            let kind = if matches!(it, Item::Anime(_)) { "anime" } else { "scene" };
            let f = dir.join(format!("{kind}-{i}-{}x{}.png", m.w(), m.h()));
            if !f.exists() {
                std::fs::write(&f, crate::capture::png(&if kind == "anime" { crate::anime::paint } else { scene }(*i, m.w() as usize, m.h() as usize))).map_err(|e| e.to_string())?;
            }
            f
        }
    };
    if p::set_desktop_wallpaper(&path.to_string_lossy()) { Ok(()) } else { Err(tr("Windows menolak wallpaper ini", "Windows refused this wallpaper").into()) }
}

/// Runs on the worker thread.
pub fn set(i: usize) {
    let lib = library();
    let Some(it) = lib.get(i) else { return };
    let cfg = shared::get().cfg.clone();
    remember_original();
    let mode = match cfg.wallpaper_transition.as_str() {
        "fade" => 1,
        "slices" => 2,
        "random" => (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) / 1000 % 3) as u8,
        _ => 0,
    };
    let mut r = Ok(());
    fx::wallpaper(mode, &cfg, || r = apply(it));
    forget();
    match r {
        Ok(()) => {
            let mut c = shared::get().cfg.clone();
            c.current_wallpaper = it.key();
            shared::apply(&c);
            shared::log('i', format!("wallpaper: {}", it.name()));
        }
        Err(e) => shared::log('e', format!("wallpaper: {e}")),
    }
}
/// The picture from before LaneKit changed it, so Settings can bring it back.
fn remember_original() {
    let f = crate::config::Config::dir().join("original-wallpaper.txt");
    if !f.exists() {
        let _ = std::fs::write(f, p::desktop_wallpaper());
    }
}
pub fn original() -> Option<String> {
    std::fs::read_to_string(crate::config::Config::dir().join("original-wallpaper.txt")).ok().filter(|s| !s.is_empty())
}

pub fn step(random: bool) {
    rescan();
    let lib = library();
    let cur = shared::get().cfg.current_wallpaper.clone();
    let i = lib.iter().position(|x| x.key() == cur).unwrap_or(lib.len() - 1);
    let n = lib.len();
    let next = if random {
        let r = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize / 100).unwrap_or(0);
        (i + 1 + r % (n - 1)) % n
    } else {
        (i + 1) % n
    };
    set(next);
}

// ------------------------------------------------------------------ picker

pub const STYLES: [(&str, &str); 4] = [("carousel", "Carousel"), ("slices", "Slices"), ("grid", "Grid"), ("hex", "Hex")];

pub fn picker(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    let lib = library();
    let (mut sel, style) = {
        let s = shared::get();
        (s.sel.min(lib.len() - 1), s.cfg.wallpaper_picker.clone())
    };
    let scr = ctx.screen_rect();
    let pa = ui.painter().clone();
    let a = enter();
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((205.0 * a) as u8));
    let n = lib.len() as i32;
    let cols = if style == "grid" { 5 } else if style == "hex" { 6 } else { 1 };
    let (mut go, mut quit, mut new_style) = (false, false, None);
    ctx.input(|i| {
        use egui::Key::*;
        let mut d = 0;
        if i.key_pressed(ArrowRight) { d = 1 }
        if i.key_pressed(ArrowLeft) { d = -1 }
        if i.key_pressed(ArrowDown) { d = cols }
        if i.key_pressed(ArrowUp) { d = -cols }
        d -= i.raw_scroll_delta.y.signum() as i32 * (i.raw_scroll_delta.y != 0.0) as i32;
        sel = (sel as i32 + d).rem_euclid(n) as usize;
        go = i.key_pressed(Enter);
        quit = i.key_pressed(Escape);
        if i.key_pressed(Tab) {
            let k = STYLES.iter().position(|s| s.0 == style).unwrap_or(0);
            new_style = Some(STYLES[(k + 1) % 4].0.to_string());
        }
    });
    let smooth = motion::value(ctx, egui::Id::new("wall-pos"), sel as f32, Feel::Normal, age < 0.05);
    let mut order: Vec<usize> = (0..lib.len()).collect();
    if cols == 1 {
        order.sort_by(|x, y| (*y as f32 - smooth).abs().total_cmp(&(*x as f32 - smooth).abs()));
    }
    let accent = pal().accent;
    let c = scr.center();
    let mut hit = false;
    for i in order {
        let d = i as f32 - smooth;
        let on = i == sel;
        let (r, poly): (Rect, Vec<egui::Pos2>) = match style.as_str() {
            "slices" => {
                let w = if d.abs() < 1.0 { 90.0 + 560.0 * (1.0 - d.abs()) } else { 90.0 };
                let x = if d.abs() < 1.0 { d * 385.0 } else { d.signum() * (385.0 + (d.abs() - 1.0) * 104.0) };
                let r = Rect::from_center_size(c + vec2(x, 0.0), vec2(w, 420.0));
                let k = 46.0;
                (r, vec![r.left_top() + vec2(k, 0.0), r.right_top() + vec2(k, 0.0), r.right_bottom() - vec2(k, 0.0), r.left_bottom() - vec2(k, 0.0)])
            }
            "grid" => {
                let (w, h) = (236.0, 133.0);
                let rows = lib.len().div_ceil(5) as f32;
                let row = (smooth / 5.0).floor();
                let off = if rows > 4.0 { (row - 1.5).max(0.0) * (h + 18.0) } else { 0.0 };
                let x = (i % 5) as f32 - 2.0;
                let y = (i / 5) as f32 - (rows.min(4.0) - 1.0) / 2.0;
                (Rect::from_center_size(c + vec2(x * (w + 18.0), y * (h + 18.0) - off), vec2(w, h)), vec![])
            }
            "hex" => {
                let s = 108.0;
                let rows = lib.len().div_ceil(6) as f32;
                let (cx, ry) = ((i % 6) as f32 - 2.5, (i / 6) as f32 - (rows - 1.0) / 2.0);
                let q = c + vec2(cx * s * 1.8 + if (i / 6) % 2 == 1 { s * 0.9 } else { 0.0 }, ry * s * 1.56);
                let s2 = if on { s * 1.05 } else { s * 0.98 };
                (Rect::from_center_size(q, vec2(s2 * 1.74, s2 * 2.0)), (0..6).map(|k| q + egui::Vec2::angled(std::f32::consts::FRAC_PI_3 * k as f32 + std::f32::consts::FRAC_PI_6) * s2).collect())
            }
            _ => {
                let k = 0.82f32.powf(d.abs());
                let x = d.signum() * (1.0 - 0.7f32.powf(d.abs())) * 760.0;
                (Rect::from_center_size(c + vec2(x, 0.0), vec2(720.0, 405.0) * k), vec![])
            }
        };
        if !scr.intersects(r) {
            continue;
        }
        let r = Rect::from_center_size(c + (r.center() - c) * (0.92 + 0.08 * a), r.size() * (0.92 + 0.08 * a));
        let big = cols == 1;
        let tint = Color32::WHITE.gamma_multiply(a * if on || !big { 1.0 } else { (1.0 - d.abs() * 0.16).max(0.25) });
        let t = thumb(ctx, &lib[i], if big { 960 } else { 320 });
        let ready = motion::value(ctx, egui::Id::new(("wall-ready", i, big)), t.is_some() as u8 as f32, Feel::Quick, false);
        if poly.is_empty() {
            if big {
                theme::shadow(&pa, r, 18, (130.0 * a) as u8);
            }
            match &t {
                Some(t) if ready >= 1.0 => theme::image(&pa, r, t.id(), 14.0, tint, theme::cover_uv(t.size_vec2(), r)),
                _ => {
                    pa.rect_filled(r, 14.0, Color32::from_gray(28).gamma_multiply(a));
                    if let Some(t) = &t {
                        theme::image(&pa, r, t.id(), 14.0, tint.gamma_multiply(ready), theme::cover_uv(t.size_vec2(), r));
                    }
                }
            }
            if on {
                pa.rect_stroke(r.expand(4.0), CornerRadius::same(18), Stroke::new(2.5_f32, accent.gamma_multiply(a)), egui::StrokeKind::Inside);
            }
        } else {
            let b = Rect::from_points(&poly);
            if let Some(t) = &t {
                let uv = theme::cover_uv(t.size_vec2(), b);
                let mut m = egui::Mesh::with_texture(t.id());
                for q in &poly {
                    let k = (*q - b.min) / b.size();
                    m.vertices.push(egui::epaint::Vertex { pos: *q, uv: uv.min + k * uv.size(), color: tint });
                }
                for k in 1..poly.len() as u32 - 1 {
                    m.add_triangle(0, k, k + 1);
                }
                pa.add(m);
            }
            pa.add(egui::Shape::closed_line(poly.clone(), Stroke::new(if on { 3.0_f32 } else { 1.0 }, if on { accent } else { Color32::from_white_alpha(40) }.gamma_multiply(a))));
        }
        let res = ui.interact(r, egui::Id::new(("wall", i)), egui::Sense::click());
        if res.clicked() {
            hit = true;
            if on { go = true } else { sel = i }
        }
    }
    let y = scr.bottom() - 118.0;
    theme::text(&pa, pos2(c.x, y), Align2::CENTER_CENTER, &lib[sel].name(), semi(20.0), Color32::WHITE.gamma_multiply(a), 600.0);
    let mut x = c.x - 190.0;
    for (k, l) in STYLES {
        let r = Rect::from_min_size(pos2(x, y + 24.0), vec2(90.0, 28.0));
        let on = k == style;
        pa.rect_filled(r, 14.0, if on { pal().fill } else { Color32::from_white_alpha(22) }.gamma_multiply(a));
        pa.text(r.center(), Align2::CENTER_CENTER, l, semi(12.0), Color32::WHITE.gamma_multiply(a));
        if ui.interact(r, egui::Id::new(("ws", k)), egui::Sense::click()).clicked() {
            hit = true;
            new_style = Some(k.into());
        }
        x += 96.0;
    }
    pa.text(pos2(c.x, y + 74.0), Align2::CENTER_CENTER, tr("Panah pilih   ·   Enter pasang   ·   Tab ganti gaya   ·   Esc tutup", "Arrows choose   ·   Enter apply   ·   Tab changes style   ·   Esc closes"), theme::reg(12.0), Color32::from_white_alpha(150).gamma_multiply(a));
    if !hit && !go && ui.input(|i| i.pointer.primary_clicked()) {
        quit = true;
    }
    shared::get().sel = sel;
    if let Some(s) = new_style {
        let mut c = shared::get().cfg.clone();
        c.wallpaper_picker = s;
        std::thread::spawn(move || shared::apply(&c));
        ctx.request_repaint();
    }
    if go || quit {
        shared::dismiss(true);
        drop_thumbs();
    }
    if go {
        crate::wm::send(crate::wm::Action::WallSet(sel));
    }
}
