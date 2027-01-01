//! Wallpapers: 4K paintings by David Revoy from the `wallpapers` folder beside
//! the program, landscapes painted by code, and a folder of your own. Also the picker.

use crate::widgets::Touch as _;
use crate::day::Sun;
use crate::shared;
use crate::motion::{self, enter, Feel};
use crate::theme::{self, pal, semi, tr};
use crate::{fx, platform as p};
use egui::{pos2, vec2, Align2, Color32, ColorImage, CornerRadius, Rect, Stroke, TextureHandle};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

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

#[cfg(test)]
pub const SCENE_COUNT: usize = SCENES.len();

/// Paint built-in landscape `i`, in its own light or in that of an hour.
pub fn scene(i: usize, w: usize, h: usize, sun: Option<Sun>) -> ColorImage {
    let s = &SCENES[i % SCENES.len()];
    let mut c = s.c.map(theme::hex);
    let (mut disc, mut dark) = (s.sun, 0.0);
    if let Some(sun) = sun {
        // half of the picture's own colours stay, so every landscape is still itself
        let l = crate::day::look(sun);
        let own = c.map(|c| (c.r() as f32 + c.g() as f32 + c.b() as f32) / 765.0);
        let lit = [l.sky[0], l.sky[3], l.disc, l.sky[2], l.sky[0], l.sky[1]].map(|c| [c.r() as f32, c.g() as f32, c.b() as f32]);
        for k in 0..6 {
            let (e, m) = (c[k].to_array(), (lit[k][0] + lit[k][1] + lit[k][2]) / 3.0);
            // the hour gives the brightness of sky and sun, and dims the land
            let bright = [m / 255.0, m / 255.0, m / 255.0, own[3] * l.land[1], own[4] * l.land[1], own[5] * l.land[1]][k];
            let f = bright / own[k].max(0.04);
            let mine = [0, 1, 2].map(|j| (e[j] as f32 * f).min(255.0));
            let share = [0.62, 0.62, 0.8, 0.35, 0.25, 0.45][k];
            let hour = lit[k].map(|v| (v * bright * 255.0 / m.max(1.0)).min(255.0));
            c[k] = Color32::from_rgb((mine[0] + (hour[0] - mine[0]) * share) as u8, (mine[1] + (hour[1] - mine[1]) * share) as u8, (mine[2] + (hour[2] - mine[2]) * share) as u8);
        }
        let high = if sun.up() { (sun.alt / 60.0).clamp(0.0, 1.0).powf(0.7) } else { (sun.way * std::f32::consts::PI).sin() * 0.85 };
        disc = (0.14 + 0.72 * sun.way, 0.56 - 0.46 * high);
        dark = ((l.dark - 0.3) / 0.6).clamp(0.0, 1.0);
    }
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
        let d = (((u - disc.0) * ar).powi(2) + (y - disc.1).powi(2)).sqrt();
        let glow = (1.0 - d * 2.6).max(0.0).powi(2) * 0.55 + if d < 0.045 { 1.0 } else { ((0.052 - d) / 0.007).clamp(0.0, 1.0) };
        let star = if dark > 0.0 && d > 0.09 { crate::anime::star(u * ar, y) * dark * (1.0 - y / 0.6).max(0.0) } else { 0.0 };
        theme::mix(sky, c[2], glow.min(1.0).max(star))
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

/// The paintings: file in `wallpapers`, title. Sources and licence are in CREDITS.txt there.
const ART: [(&str, &str); 20] = [
    ("01-the-rendezvous", "The Rendezvous"),
    ("02-the-market", "The Market"),
    ("03-waterfall", "Cover Book Project"),
    ("04-the-blue-crystal", "The Blue Crystal"),
    ("05-volcano-harbour", "Episode 37, Page 1"),
    ("06-shichimi", "Shichimi"),
    ("07-light-in-the-darkness", "Light in the Darkness"),
    ("08-the-healer-castle", "The Healer, Landscape"),
    ("09-autumn-run", "Autumn Run"),
    ("10-the-temple-of-ah", "The Temple of Ah"),
    ("11-enjoying-the-trip", "Enjoying the Trip"),
    ("12-cepper-and-parrot", "Cepper and Parrot"),
    ("13-cozy", "Cozy"),
    ("14-lake-castle", "Landscape Study"),
    ("15-the-treasure", "The Treasure"),
    ("16-decorating-time", "It's Decorating Time"),
    ("17-first-flight", "First Cover"),
    ("18-the-old-aqueduct", "Landscape Study C"),
    ("19-confront-the-dragon", "Confront the Dragon"),
    ("20-lanternfish", "Lanternfish"),
];
pub const ART_CREDIT: &str = "David Revoy · CC BY 4.0";
/// Where the paintings are: beside the program, or in the source folder it was built in.
pub fn art_dir() -> Option<&'static PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        exe.ancestors().skip(1).take(4).flat_map(|d| [d.join("wallpapers"), d.join("assets\\wallpapers")]).find(|d| d.join("CREDITS.txt").exists())
    })
    .as_ref()
}

#[derive(Clone, PartialEq, Debug)]
pub enum Item {
    Art(usize),
    Anime(usize),
    Scene(usize),
    File(PathBuf),
}
impl Item {
    /// What is shown, in the language of the app.
    pub fn name(&self) -> String {
        match self {
            Item::Art(i) => ART[*i].1.into(),
            Item::Anime(i) => tr(crate::anime::NAMES[*i].0, crate::anime::NAMES[*i].1).into(),
            Item::Scene(i) => tr(SCENES[*i].name, SCENES[*i].en).into(),
            Item::File(p) => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        }
    }
    /// Who made it, when that has to be said.
    pub fn credit(&self) -> Option<&'static str> {
        matches!(self, Item::Art(_)).then_some(ART_CREDIT)
    }
    pub fn moves(&self) -> bool {
        matches!(self, Item::File(f) if crate::live::is_video(f))
    }
    /// What is saved: it stays the same in every language.
    pub fn key(&self) -> String {
        match self {
            Item::Art(i) => ART[*i].1.into(),
            Item::Anime(i) => crate::anime::NAMES[*i].0.into(),
            Item::Scene(i) => SCENES[*i].name.into(),
            Item::File(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(), // a.jpg and a.png are two
        }
    }
}
static FILES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Your own pictures: the folder from Settings, or Pictures\LaneKit Wallpaper (Pictures\LaneKit holds screen captures).
pub fn folder() -> String {
    let d = shared::get().cfg.wallpaper_folder.clone();
    p::expand_env(if d.trim().is_empty() { "%USERPROFILE%\\Pictures\\LaneKit Wallpaper" } else { d.trim() })
}
pub fn is_picture(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
}
pub fn rescan() {
    let dir = folder();
    let mut v = vec![];
    if !dir.is_empty() {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            v = rd.flatten().map(|e| e.path()).filter(|p| is_picture(p) || crate::live::is_video(p)).take(300).collect();
            v.sort();
        }
    }
    *FILES.lock().unwrap() = v;
}
pub fn library() -> Vec<Item> {
    let art = if art_dir().is_some() { ART.len() } else { 0 };
    (0..art).map(Item::Art).chain((0..crate::anime::NAMES.len()).map(Item::Anime)).chain((0..SCENES.len()).map(Item::Scene)).chain(FILES.lock().unwrap().iter().cloned().map(Item::File)).collect()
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
            Item::Anime(i) => Some(crate::anime::paint(*i, w, w * 9 / 16, light())),
            Item::Scene(i) => Some(scene(*i, w, w * 9 / 16, light())),
            Item::Art(i) => art_dir().and_then(|d| load(&d.join("previews").join(format!("{}.jpg", ART[*i].0)), w as u32)),
            Item::File(f) => {
                // a full-size picture takes 30 MB or more while it is read: one at a time
                static ONE: Mutex<()> = Mutex::new(());
                let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
                if it.moves() { crate::live::still(f).and_then(|s| load(&s, w as u32)) } else { load(f, w as u32) }
            }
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

/// 1600 px wide: 5.8 MB at 16:9.
static DESK: Mutex<Option<crate::park::Parked>> = Mutex::new(None);
static CTX: OnceLock<egui::Context> = OnceLock::new();
static SOFT: Mutex<Option<Option<TextureHandle>>> = Mutex::new(None);
/// Its lightest and its darkest part.
static ENDS: Mutex<Option<[Color32; 2]>> = Mutex::new(None);
pub fn soft_ends() -> Option<[Color32; 2]> {
    *ENDS.lock().unwrap()
}
/// The desktop's picture out of focus, for behind the app list. Small: 0.5 MB.
pub fn soft(ctx: &egui::Context) -> Option<TextureHandle> {
    let mut g = SOFT.lock().unwrap();
    if let Some(t) = g.as_ref() {
        return t.clone();
    }
    *g = Some(None);
    let (ctx, vp, demo) = (ctx.clone(), ctx.viewport_id(), crate::shared::is_demo());
    std::thread::spawn(move || {
        let img = if let (true, Some(l)) = (demo, crate::looks::find(&shared::get().cfg.look)) { art_dir().and_then(|d| load(&d.join("previews").join(format!("{}.jpg", ART[l.wall].0)), 160)).unwrap_or_else(|| scene(0, 160, 90, None)) } else if demo { crate::anime::paint(0, 160, 90, light()) } else { load(std::path::Path::new(&p::desktop_wallpaper()), 160).unwrap_or_else(|| scene(0, 160, 90, None)) };
        let [w, h] = img.size;
        let rgb = image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = img.pixels[y as usize * w + x as usize]; image::Rgb([c.r(), c.g(), c.b()]) });
        let big = image::imageops::resize(&image::imageops::blur(&rgb, 5.0), 480, (480 * h / w.max(1)).max(1) as u32, image::imageops::FilterType::CatmullRom);
        let i = ColorImage::from_rgb([big.width() as usize, big.height() as usize], &big);
        *ENDS.lock().unwrap() = Some(crate::glass::ends(&i));
        let t = ctx.load_texture("soft", i, egui::TextureOptions::LINEAR);
        *SOFT.lock().unwrap() = Some(Some(t));
        crate::repaint_live(&ctx, vp);
        crate::desk::repaint_all();
    });
    None
}
/// Something may have changed. Windows says so for every setting, so the pictures
/// only go when the wallpaper really is another one, and the new one loads at once.
pub fn forget() {
    if let Some(c) = CTX.get() {
        look(c.clone());
    }
}
/// The file that is on the desktop, as far as LaneKit has looked.
static NOW: Mutex<Option<PathBuf>> = Mutex::new(None);
pub fn file_now() -> Option<PathBuf> {
    if crate::shared::is_demo() {
        return art_dir().map(|d| d.join("previews").join(format!("{}.jpg", ART[16].0)));
    }
    NOW.lock().unwrap().clone()
}
/// Your own pictures in the folder.
pub fn files() -> Vec<PathBuf> {
    FILES.lock().unwrap().iter().filter(|f| is_picture(f)).cloned().collect()
}
fn look(ctx: egui::Context) {
    static LAST: Mutex<Option<(String, Option<std::time::SystemTime>)>> = Mutex::new(None);
    std::thread::spawn(move || {
        let mut last = LAST.lock().unwrap();
        let path = p::desktop_wallpaper();
        let now = Some((path.clone(), std::fs::metadata(&path).and_then(|m| m.modified()).ok()));
        if *last == now {
            return;
        }
        *NOW.lock().unwrap() = Some(PathBuf::from(&path)).filter(|p| p.is_file());
        crate::pic::forget_desktop();
        *SOFT.lock().unwrap() = None;
        *DESK.lock().unwrap() = None;
        let img = load(std::path::Path::new(&path), 1600).unwrap_or_else(|| scene(0, 960, 540, None));
        *DESK.lock().unwrap() = Some(crate::park::Parked::new(&ctx, "desktop", img));
        *last = now;
        // somebody chose another picture: that is what they want to see, and not the film
        let mut c = shared::get().cfg.clone();
        if !c.live_video.is_empty() && !crate::live::is_still(&path) {
            c.live_video.clear();
            shared::apply(&c);
        }
        crate::live::sync();
        crate::pulse::repaint(crate::OVERLAY_ID);
        crate::pulse::repaint(crate::NOTCH_ID);
        crate::desk::repaint_all();
    });
}
/// The picture that is on the desktop now. Whoever asks first starts loading it.
pub fn current(ctx: &egui::Context) -> Option<TextureHandle> {
    if crate::shared::is_demo() {
        let look = crate::looks::find(&shared::get().cfg.look).map_or(Item::Anime(0), |l| Item::Art(l.wall));
        return thumb(ctx, &look, 1600);
    }
    ready(ctx);
    DESK.lock().unwrap().as_mut()?.get(ctx).map(|t| t.0)
}
/// Have it read before anybody wants to see it.
pub fn ready(ctx: &egui::Context) {
    CTX.get_or_init(|| {
        look(ctx.clone());
        ctx.clone()
    });
}
/// Nobody has seen it for a while: only its file stays.
pub fn rest(secs: u64) {
    if let Some(d) = DESK.lock().unwrap().as_mut() {
        d.rest(secs);
    }
}

// ---------------------------------------------------------------- applying

/// The light to paint in: that of the hour, or None when pictures keep their own.
fn light() -> Option<Sun> {
    // LANEKIT_HOUR asks for an hour in a check too
    (!shared::is_demo() && shared::get().cfg.wallpaper_daylight || shared::is_demo() && std::env::var_os("LANEKIT_HOUR").is_some()).then(|| crate::day::now().0)
}
/// When the desktop was painted last, and in which light.
static LIT: Mutex<Option<(std::time::Instant, Sun)>> = Mutex::new(None);
/// Would anyone see the difference between two moments?
pub fn differs(a: Sun, b: Sun) -> bool {
    let (x, y) = (crate::day::look(a), crate::day::look(b));
    let gap = |a: Color32, b: Color32| a.r().abs_diff(b.r()).max(a.g().abs_diff(b.g())).max(a.b().abs_diff(b.b()));
    (0..4).any(|k| gap(x.sky[k], y.sky[k]) >= 7 || gap(x.cloud[k], y.cloud[k]) >= 9) || a.up() != b.up() || (a.way - b.way).abs() > 0.07
}
/// Paint the desktop again when the light has changed. Called every second; almost always there
/// is nothing to do. Runs on a thread of its own, one at a time.
pub fn relight() {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let cfg = shared::get().cfg.clone();
    if !cfg.wallpaper_daylight || !cfg.wallpaper_enabled || cfg.current_wallpaper.is_empty() {
        return;
    }
    let least = crate::day::least(shared::get().stats.battery.is_some_and(|b| !b.1));
    let sun = crate::day::now().0;
    match *LIT.lock().unwrap() {
        Some((at, was)) if at.elapsed().as_secs() < least || !differs(was, sun) => return,
        _ => {}
    }
    let Some(it) = library().into_iter().find(|i| matches!(i, Item::Anime(_) | Item::Scene(_)) && i.key() == cfg.current_wallpaper) else { return };
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        // only while our own painting is still on the desktop: somebody may have chosen another one in Windows
        let ours = crate::config::Config::dir().join("wallpapers");
        if PathBuf::from(p::desktop_wallpaper().to_lowercase()).starts_with(ours.to_string_lossy().to_lowercase()) {
            if let Err(e) = apply(&it) {
                shared::log('e', format!("wallpaper: {e}"));
            }
            forget();
        }
        // also after a failure, so it is not tried again every second
        *LIT.lock().unwrap() = Some((std::time::Instant::now(), sun));
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

fn apply(it: &Item) -> Result<(), String> {
    let path = match it {
        Item::File(f) if it.moves() => crate::live::still(f).ok_or(tr("Windows tidak bisa memutar video ini", "Windows cannot play this video"))?,
        Item::File(f) => f.clone(),
        Item::Art(i) => art_dir().ok_or(tr("Folder wallpapers tidak ada", "The wallpapers folder is missing"))?.join(format!("{}.jpg", ART[*i].0)),
        Item::Anime(i) | Item::Scene(i) => {
            let dir = crate::config::Config::dir().join("wallpapers");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let m = p::primary_monitor().0;
            let kind = if matches!(it, Item::Anime(_)) { "anime" } else { "scene" };
            let sun = light();
            let f = if sun.is_some() {
                // two files in turn: Explorer may still be reading the last one
                let name = |s: &str| dir.join(format!("hour-{s}.png"));
                if p::desktop_wallpaper().to_lowercase().ends_with("hour-a.png") { name("b") } else { name("a") }
            } else {
                dir.join(format!("{kind}-{i}-{}x{}.png", m.w(), m.h()))
            };
            if sun.is_some() || !f.exists() {
                std::fs::write(&f, crate::capture::png(&if kind == "anime" { crate::anime::paint } else { scene }(*i, m.w() as usize, m.h() as usize, sun))).map_err(|e| e.to_string())?;
            }
            *LIT.lock().unwrap() = sun.map(|s| (std::time::Instant::now(), s));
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
    // a living wallpaper goes over into the next one by itself, and what falls keeps falling
    if crate::living::find() != 0 && (it.moves() || cfg.live_effect != "none") {
        r = place(it);
    } else {
        fx::wallpaper(mode, &cfg, || r = place(it));
    }
    match r {
        Ok(()) => shared::log('i', format!("wallpaper: {}", it.name())),
        Err(e) => {
            shared::log('e', format!("wallpaper: {e}"));
            crate::wm::push_ui(crate::wm::UiEvent::Badge(e));
        }
    }
}
/// On the desktop and in the settings.
fn place(it: &Item) -> Result<(), String> {
    apply(it)?;
    let mut c = shared::get().cfg.clone();
    c.current_wallpaper = it.key();
    c.live_video = match it {
        Item::File(f) if it.moves() => f.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    shared::apply(&c);
    forget();
    Ok(())
}
/// Any picture or video on this PC. The file stays where it is.
pub fn own(f: PathBuf) {
    remember_original();
    let good = is_picture(&f) || crate::live::is_video(&f);
    if let Err(e) = if good { place(&Item::File(f)) } else { Err(tr("File ini tidak bisa jadi wallpaper", "This file cannot be a wallpaper").into()) } {
        crate::wm::push_ui(crate::wm::UiEvent::Badge(e));
    }
}
/// The sign on a video.
pub fn play_sign(pa: &egui::Painter, r: Rect, a: f32) {
    let q = r.right_top() + vec2(-15.0, 15.0);
    pa.circle_filled(q, 9.5, Color32::from_black_alpha(150).gamma_multiply(a));
    theme::icon(pa, q + vec2(0.5, 0.0), theme::ic::PLAY_ON, 9.0, Color32::WHITE.gamma_multiply(a));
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

/// The chosen picture over the whole screen, the way it would look. Each new one comes
/// up over the last, so quick steps stay smooth. False as long as there is none yet.
fn preview(ctx: &egui::Context, pa: &egui::Painter, lib: &[Item], sel: usize, a: f32, fresh: bool) {
    let id = egui::Id::new("wall-preview");
    let (mut l, mut last): (Vec<(usize, motion::Spring)>, f64) = if fresh { Default::default() } else { ctx.data(|d| d.get_temp(id)).unwrap_or_default() };
    let dt = motion::step(&mut last, ctx.input(|i| i.time));
    if l.last().is_none_or(|x| x.0 != sel) && thumb(ctx, &lib[sel], 960).is_some() {
        l.push((sel, motion::Spring::at(0.0)));
    }
    let scr = ctx.screen_rect();
    for (i, s) in &mut l {
        s.go(1.0, Feel::Normal, dt);
        if let Some(t) = lib.get(*i).and_then(|it| thumb(ctx, it, 960)) {
            pa.image(t.id(), scr, theme::cover_uv(t.size_vec2(), scr), Color32::WHITE.gamma_multiply(a * s.x));
        }
    }
    if let Some(k) = l.iter().rposition(|x| x.1.still(1.0)) {
        l.drain(..k);
    }
    if l.iter().any(|x| !x.1.still(1.0)) {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (l, last)));
    // darker towards the row and the name
    let mut m = egui::Mesh::default();
    let mid = scr.top() + scr.height() * 0.45;
    for (y, k) in [(scr.top(), 26.0), (mid, 26.0), (scr.bottom(), 215.0)] {
        for x in [scr.left(), scr.right()] {
            m.colored_vertex(pos2(x, y), Color32::from_black_alpha((k * a) as u8));
        }
    }
    for k in [0, 2] {
        m.add_triangle(k, k + 1, k + 2);
        m.add_triangle(k + 1, k + 2, k + 3);
    }
    pa.add(m);
}

pub fn picker(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    let lib = library();
    let (mut sel, style) = {
        let s = shared::get();
        (s.sel.min(lib.len() - 1), s.cfg.wallpaper_picker.clone())
    };
    let scr = ctx.screen_rect();
    let pa = ui.painter().clone();
    let a = enter();
    let n = lib.len() as i32;
    let cols = if style == "grid" { 5 } else if style == "hex" { 6 } else { 1 };
    let first = age < 0.05;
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
    // the row has no end: the place is counted on past the last picture, the short way round
    let (id, m) = (egui::Id::new("wall-at"), n as f32);
    let turn = |v: f32| (v + m / 2.0).rem_euclid(m) - m / 2.0;
    let at = ctx.data(|d| d.get_temp::<f32>(id)).filter(|_| !first).unwrap_or(sel as f32);
    let at = at + turn(sel as f32 - at);
    ctx.data_mut(|d| d.insert_temp(id, at));
    let smooth = motion::value(ctx, egui::Id::new("wall-pos"), at, Feel::Normal, first);
    let mut order: Vec<usize> = (0..lib.len()).collect();
    if cols == 1 {
        order.sort_by(|x, y| turn(*y as f32 - smooth).abs().total_cmp(&turn(*x as f32 - smooth).abs()));
    }
    // the picture that is looked at first is asked for first
    let there = thumb(ctx, &lib[sel], if cols == 1 { 960 } else { 320 }).is_some();
    if cols == 1 {
        preview(ctx, &pa, &lib, sel, a, first);
    } else {
        pa.rect_filled(scr, 0.0, Color32::from_black_alpha((205.0 * a) as u8));
    }
    // grid and hex show a few rows and slide to the chosen one
    let (per, shown) = if style == "hex" { (6, 3.0) } else { (5, 4.0) };
    let rows = lib.len().div_ceil(per) as f32;
    let top = ((sel / per) as f32 - 1.0).clamp(0.0, (rows - shown).max(0.0));
    let top = motion::value(ctx, egui::Id::new(("wall-top", per)), top, Feel::Normal, first);
    let accent = pal().accent;
    let c = if cols == 1 { pos2(scr.center().x, scr.bottom() - 288.0) } else { scr.center() - vec2(0.0, 28.0) }; // room for the name
    let mut hit = false;
    for i in order {
        let d = if cols == 1 { turn(i as f32 - smooth) } else { i as f32 - smooth };
        let on = i == sel;
        // pictures far from the middle, or outside the rows shown, fade out
        let row = (i / per) as f32 - top;
        let near = if cols == 1 { (if there || age > 0.3 { 5.5 } else { 0.9 }) - d.abs() } else { 1.0 - (-row).max(row - shown + 1.0).max(0.0) * 1.6 }.clamp(0.0, 1.0);
        if near <= 0.0 {
            continue;
        }
        let a = a * near;
        let (r, poly): (Rect, Vec<egui::Pos2>) = match style.as_str() {
            "slices" => {
                let w = if d.abs() < 1.0 { 84.0 + 352.0 * (1.0 - d.abs()) } else { 84.0 };
                let x = if d.abs() < 1.0 { d * 274.0 } else { d.signum() * (274.0 + (d.abs() - 1.0) * 98.0) };
                let r = Rect::from_center_size(c + vec2(x, 0.0), vec2(w, 246.0));
                let k = 27.0;
                (r, vec![r.left_top() + vec2(k, 0.0), r.right_top() + vec2(k, 0.0), r.right_bottom() - vec2(k, 0.0), r.left_bottom() - vec2(k, 0.0)])
            }
            "grid" => {
                let (w, h) = (236.0, 133.0);
                let x = (i % 5) as f32 - 2.0;
                let y = row - (rows.min(shown) - 1.0) / 2.0;
                (Rect::from_center_size(c + vec2(x * (w + 18.0), y * (h + 18.0)), vec2(w, h)), vec![])
            }
            "hex" => {
                let s = 108.0;
                let (cx, ry) = ((i % 6) as f32 - 2.5, row - (rows.min(shown) - 1.0) / 2.0);
                let q = c + vec2(cx * s * 1.8 + if (i / 6) % 2 == 1 { s * 0.9 } else { 0.0 }, ry * s * 1.56);
                let s2 = if on { s * 1.05 } else { s * 0.98 };
                (Rect::from_center_size(q, vec2(s2 * 1.74, s2 * 2.0)), (0..6).map(|k| q + egui::Vec2::angled(std::f32::consts::FRAC_PI_3 * k as f32 + std::f32::consts::FRAC_PI_6) * s2).collect())
            }
            _ => {
                // the chosen one is larger, the rest stand side by side
                let k = 0.62 + 0.38 * (1.0 - d.abs()).max(0.0);
                let x = d.signum() * (d.abs().min(1.0) * 362.0 + (d.abs() - 1.0).max(0.0) * 286.0);
                (Rect::from_center_size(c + vec2(x, 0.0), vec2(432.0, 243.0) * k), vec![])
            }
        };
        if !scr.intersects(r) {
            continue;
        }
        let grow = 0.92 + 0.08 * enter();
        let r = Rect::from_center_size(c + (r.center() - c) * grow, r.size() * grow);
        let big = cols == 1;
        let tint = Color32::WHITE.gamma_multiply(a * if on || !big { 1.0 } else { (1.0 - d.abs() * 0.16).max(0.25) });
        let t = thumb(ctx, &lib[i], if big { 960 } else { 320 });
        let ready = motion::value(ctx, egui::Id::new(("wall-ready", i, big)), t.is_some() as u8 as f32, Feel::Quick, false);
        // an empty card is only shown when its picture takes long
        let seen = if big { ready.max(((age - 0.25) * 6.0).clamp(0.0, 1.0)) } else { 1.0 };
        if poly.is_empty() {
            if big {
                theme::shadow(&pa, r, 18, (130.0 * a * seen) as u8);
            }
            match &t {
                Some(t) if ready >= 1.0 => theme::image(&pa, r, t.id(), 14.0, tint, theme::cover_uv(t.size_vec2(), r)),
                _ => {
                    pa.rect_filled(r, 14.0, Color32::from_gray(28).gamma_multiply(a * seen));
                    if let Some(t) = &t {
                        theme::image(&pa, r, t.id(), 14.0, tint.gamma_multiply(ready), theme::cover_uv(t.size_vec2(), r));
                    }
                }
            }
            if lib[i].moves() {
                play_sign(&pa, r, a * seen);
            }
            if on {
                pa.rect_stroke(r.expand(4.0), CornerRadius::same(18), Stroke::new(2.5_f32, accent.gamma_multiply(a * seen)), egui::StrokeKind::Inside);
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
        let res = ui.touch(r, egui::Id::new(("wall", i)), egui::Sense::click());
        if res.clicked() {
            hit = true;
            if on { go = true } else { sel = i }
        }
    }
    let y = scr.bottom() - 118.0;
    theme::text(&pa, pos2(c.x, y), Align2::CENTER_CENTER, &lib[sel].name(), semi(20.0), Color32::WHITE.gamma_multiply(a), 600.0);
    if let Some(by) = lib[sel].credit() {
        pa.text(pos2(c.x, y - 21.0), Align2::CENTER_CENTER, by, theme::reg(11.0), Color32::from_white_alpha(150).gamma_multiply(a));
    }
    let mut x = c.x - 190.0;
    for (k, l) in STYLES {
        let r = Rect::from_min_size(pos2(x, y + 24.0), vec2(90.0, 28.0));
        let on = k == style;
        pa.rect_filled(r, 14.0, if on { pal().fill } else { Color32::from_white_alpha(22) }.gamma_multiply(a));
        pa.text(r.center(), Align2::CENTER_CENTER, l, semi(12.0), Color32::WHITE.gamma_multiply(a));
        if ui.touch(r, egui::Id::new(("ws", k)), egui::Sense::click()).clicked() {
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
        shared::apply_soon(c);
        ctx.request_repaint();
    }
    if go || quit {
        shared::dismiss(true); // the small pictures go once it has left the screen
    }
    if go {
        crate::wm::send(crate::wm::Action::WallSet(sel));
    }
}

#[cfg(test)]
mod tests {
    /// What the light of the hour costs: cargo test --release cost_of -- --ignored --nocapture
    #[test]
    #[ignore]
    fn cost_of_a_day_of_light() {
        use super::*;
        use chrono::TimeZone;
        let at = |m: i64| crate::day::at(crate::day::place(), chrono::Local.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap() + chrono::Duration::minutes(m)).0;
        let (mut last, mut then, mut n, mut most) = (at(0), 0, 0, 0);
        let mut hour = [0; 24];
        for m in 0..1440 {
            if m - then >= crate::day::least(false) as i64 / 60 && differs(last, at(m)) {
                (last, then, n) = (at(m), m, n + 1);
                hour[m as usize / 60] += 1;
                most = most.max(hour[m as usize / 60]);
            }
        }
        // CPU of all threads, in seconds
        let cpu = || unsafe {
            let mut t: [windows_sys::Win32::Foundation::FILETIME; 4] = std::mem::zeroed();
            let [a, b, k, u] = &mut t;
            windows_sys::Win32::System::Threading::GetProcessTimes(windows_sys::Win32::System::Threading::GetCurrentProcess(), a, b, k, u);
            [k, u].iter().map(|x| ((x.dwHighDateTime as u64) << 32 | x.dwLowDateTime as u64) as f64 / 1e7).sum::<f64>()
        };
        println!("{n} paintings a day, at most {most} an hour: {hour:?}");
        for (kind, len) in [("anime", crate::anime::NAMES.len()), ("scene", SCENES.len())] {
            for i in 0..len {
                let (t, c) = (std::time::Instant::now(), cpu());
                let p = if kind == "anime" { crate::anime::paint } else { scene }(i, 1920, 1080, Some(at(1090)));
                let a = t.elapsed();
                let b = crate::capture::png(&p);
                println!("{kind} {i}: paint {:?}, png {:?} {} KB, CPU {:.2} s", a, t.elapsed() - a, b.len() / 1024, cpu() - c);
            }
        }
    }
    #[test]
    fn every_painting_is_there_in_4k_and_credited() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers");
        let credits = std::fs::read_to_string(dir.join("CREDITS.txt")).unwrap();
        for (file, title) in super::ART {
            let size = |d: std::path::PathBuf| image::image_dimensions(d.join(format!("{file}.jpg"))).unwrap();
            assert_eq!(size(dir.clone()), (3840, 2160), "{file}");
            assert_eq!(size(dir.join("previews")), (960, 540), "{file}");
            assert!(credits.contains(&format!("{file}.jpg\r\n  \"{title}\" by David Revoy, CC BY 4.0")), "{file}");
        }
    }
}
