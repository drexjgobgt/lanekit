//! Colours, fonts and drawing helpers. Sizes and colours were measured from
//! screenshots of the original (reference/original, 125 % scale).

use crate::config::{parse_hex, Config};
use egui::{pos2, vec2, Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Stroke, TextureHandle};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};

/// (id, Indonesian line, English line, name, background tint, accent)
pub const PRESETS: &[(&str, &str, &str, &str, u32, u32)] = &[
    ("pure", "Hitam pekat, tanpa gangguan", "True black, nothing in the way", "Pure Black", 0x000000, 0x0A84FF),
    ("glass", "Netral, selaras dengan Windows", "Neutral, at home in Windows", "Clear Glass", 0x12161F, 0x0078D4),
    ("ink", "Gelap dengan kontras tinggi", "Dark with high contrast", "Deep Ink", 0x05070C, 0x38B6FF),
    ("graphite", "Abu buram, mudah dibaca", "Matte grey, easy to read", "Graphite", 0x18181B, 0x8B5CF6),
    ("sage", "Hijau studio yang tenang", "Quiet studio green", "Sage", 0x101716, 0x0D9488),
    ("frost", "Biru kutub yang sejuk", "Cool polar blue", "Frost", 0x0E1A28, 0x60A5FA),
    ("amber", "Hangat seperti kertas senja", "Warm as paper at dusk", "Amber", 0x1F150D, 0xF59E0B),
    ("mocha", "Mocha lembut dan lavender", "Soft mocha and lavender", "Mocha", 0x181626, 0xB4BEFE),
    ("neon", "Indigo malam dan biru neon", "Night indigo and neon blue", "Night Neon", 0x0F1226, 0x7AA2F7),
    ("emerald", "Zamrud yang teduh", "Shaded emerald", "Emerald", 0x0A1C15, 0x10B981),
    ("rose", "Pastel merah muda", "Pink pastel", "Rose", 0x220E1E, 0xEC4899),
    ("coral", "Koral matahari tenggelam", "Sunset coral", "Coral", 0x241115, 0xFB6A6A),
    ("cyan", "Biru laut yang segar", "Fresh sea blue", "Cyan", 0x081D24, 0x06B6D4),
    ("crimson", "Merah rubi yang dalam", "Deep ruby red", "Crimson", 0x230A10, 0xF43F5E),
    ("ember", "Terakota dan bara", "Terracotta and embers", "Ember", 0x23120A, 0xF97316),
];

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    pub dark: bool,
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub sub: Color32,
    pub seg: Color32,
    pub seg_on: Color32,
    pub off: Color32,
    /// for lines and marks: at least 3:1 on every surface
    pub accent: Color32,
    /// the accent as a surface that carries white text
    pub fill: Color32,
    /// Dock, Notch and overlays
    pub shell: Color32,
    pub shell_card: Color32,
}

/// A theme by its name, those of the looks too.
pub fn preset(id: &str) -> (&'static str, &'static str, &'static str, &'static str, u32, u32) {
    let look = || crate::looks::find(id).map(|l| (l.id, "", "", l.name(), l.base, l.accent));
    PRESETS.iter().find(|p| p.0 == id).copied().or_else(look).unwrap_or(PRESETS[0])
}

pub const GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
pub const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x0A);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x45, 0x3A);

static PAL: RwLock<Option<Pal>> = RwLock::new(None);
static EN: AtomicBool = AtomicBool::new(false);

pub fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}
/// WCAG contrast of two solid colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let l = |c: Color32| {
        let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b()) + 0.05
    };
    let (a, b) = (l(a), l(b));
    if a > b { a / b } else { b / a }
}
/// Darken a colour until white text on it is easy to read.
pub fn readable(c: Color32) -> Color32 {
    (0..=20).map(|i| mix(c, Color32::BLACK, i as f32 * 0.04)).find(|c| contrast(*c, Color32::WHITE) >= 5.2).unwrap_or(Color32::BLACK)
}
/// Push a colour away from `on` until it stands out.
fn seen(c: Color32, on: Color32) -> Color32 {
    let to = if contrast(on, Color32::WHITE) > 4.5 { Color32::WHITE } else { Color32::BLACK };
    (0..=20).map(|i| mix(c, to, i as f32 * 0.04)).find(|c| contrast(*c, on) >= 3.05).unwrap_or(to)
}
pub fn alpha(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}

pub fn pal() -> Pal {
    PAL.read().unwrap().unwrap_or_else(|| build(&Config::default()))
}

/// Pick the text for the current language.
pub fn speak(cfg: &Config) {
    EN.store(cfg.language == "en", Ordering::Relaxed);
}
pub fn tr<'a>(id: &'a str, en: &'a str) -> &'a str {
    if EN.load(Ordering::Relaxed) { en } else { id }
}

pub fn accent_of(cfg: &Config) -> Color32 {
    let preset = preset(&cfg.theme);
    match cfg.accent_source.as_str() {
        "custom" => parse_hex(&cfg.custom_accent_hex).unwrap_or(hex(preset.5)),
        "theme" => hex(preset.5),
        _ => crate::platform::system_accent().map(|(r, g, b)| Color32::from_rgb(r, g, b)).unwrap_or(hex(preset.5)),
    }
}

fn build(cfg: &Config) -> Pal {
    let preset = preset(&cfg.theme);
    let dark = match cfg.color_mode.as_str() {
        "dark" => true,
        "light" => false,
        _ => !crate::platform::apps_use_light_theme(),
    };
    let accent = accent_of(cfg);
    let w = |c: Color32, t: f32| mix(c, Color32::WHITE, t);
    if dark {
        let bg = hex(preset.4);
        let pure = cfg.theme == "pure";
        Pal {
            dark,
            bg,
            side: if pure { hex(0x08080A) } else { w(bg, 0.02) },
            card: if pure { hex(0x111114) } else { w(bg, 0.055) },
            raised: if pure { hex(0x1F1F21) } else { w(bg, 0.12) },
            border: if pure { hex(0x232327) } else { w(bg, 0.13) },
            text: hex(0xF4F4F6),
            sub: {
                // a coloured panel is a little lighter than a grey one
                let on = w(bg, 0.12);
                (0..8).map(|i| mix(hex(0xA1A2AA), Color32::WHITE, i as f32 * 0.06)).find(|s| contrast(*s, on) >= 4.55).unwrap_or(Color32::WHITE)
            },
            seg: if pure { hex(0x0B0B0D) } else { w(bg, 0.015) },
            seg_on: if pure { hex(0x484849) } else { w(bg, 0.26) },
            off: if pure { hex(0x3E3E42) } else { w(bg, 0.25) },
            accent: seen(accent, w(bg, 0.12)),
            fill: readable(accent),
            shell: if pure { Color32::BLACK } else { bg },
            shell_card: if pure { hex(0x161616) } else { w(bg, 0.08) },
        }
    } else {
        let tint = mix(Color32::WHITE, hex(preset.5), 0.045);
        Pal {
            dark,
            bg: mix(tint, Color32::BLACK, 0.02),
            side: mix(tint, hex(preset.5), 0.045),
            card: Color32::WHITE,
            raised: hex(0xF1F2F6),
            border: hex(0xDFE1E8),
            text: hex(0x17181C),
            sub: hex(0x62656F),
            seg: hex(0xECEEF3),
            seg_on: Color32::WHITE,
            off: hex(0xC3C6CF),
            accent: seen(accent, hex(0xECEEF3)),
            fill: readable(accent),
            shell: hex(0xF7F8FB),
            shell_card: Color32::WHITE,
        }
    }
}

pub fn apply(ctx: &egui::Context, cfg: &Config) {
    crate::day::live_in(&cfg.sun_city);
    speak(cfg);
    STYLE.store(match cfg.icon_style.as_str() { "glass" => 1, "flat" => 2, _ => 0 }, Ordering::Relaxed);
    let p = build(cfg);
    *PAL.write().unwrap() = Some(p);
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.extreme_bg_color = p.seg;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = alpha(p.accent, 0.7);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(10);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(6);
        w.bg_fill = p.raised;
        w.weak_bg_fill = p.raised;
        w.bg_stroke = Stroke::new(1.0_f32, p.border);
        w.expansion = 0.0;
    }
    v.widgets.hovered.weak_bg_fill = mix(p.raised, p.text, 0.08);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 0.0);
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 4.0, floating_allocated_width: 0.0, ..egui::style::ScrollStyle::floating() };
        s.interaction.tooltip_delay = 0.15;
    });
}

// ------------------------------------------------------------------- fonts

pub fn semi(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("semi".into()))
}
pub fn reg(s: f32) -> FontId {
    FontId::proportional(s)
}
pub fn icon_font(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("icons".into()))
}

/// Segoe UI and the Windows icon font, read from the PC (nothing is bundled).
pub fn install_fonts(ctx: &egui::Context) {
    set_fonts(ctx, false);
    let seen = std::sync::Mutex::new((false, std::collections::HashSet::new()));
    ctx.on_end_pass("letters", std::sync::Arc::new(move |ctx| {
        let mut s = seen.lock().unwrap_or_else(|e| e.into_inner());
        if s.0 {
            return;
        }
        let mut new = vec![];
        let layers: Vec<_> = ctx.memory(|m| std::iter::once(egui::LayerId::background()).chain(m.layer_ids()).collect());
        ctx.graphics(|g| for c in layers.iter().filter_map(|l| g.get(*l)).flat_map(|l| l.all_entries()) {
            rare(&c.shape, &mut |c| if s.1.insert(c) { new.push(c) });
        });
        if new.iter().any(|c| !ctx.fonts(|f| f.has_glyph(&semi(14.0), *c))) {
            s.0 = true;
            set_fonts(ctx, true);
            ctx.request_repaint();
        }
    }));
}
/// The letters of a shape that Segoe UI may not have. Our own signs are in the private area.
fn rare(s: &egui::Shape, found: &mut dyn FnMut(char)) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| rare(s, found)),
        // 0xC9 is the first byte of U+0240: plain text is passed over quickly
        egui::Shape::Text(t) if t.galley.job.text.bytes().any(|b| b >= 0xC9) => t.galley.job.text.chars().filter(|c| *c >= '\u{240}' && !('\u{E000}'..='\u{F8FF}').contains(c)).for_each(found),
        _ => {}
    }
}
/// `more`: the fonts for other scripts too. They cost 4 MB, so only once a letter needs them.
fn set_fonts(ctx: &egui::Context, more: bool) {
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let mut f = egui::FontDefinitions::default();
    // letters Segoe UI has not: other scripts, signs, fancy letters. Windows has them all
    const MORE: [&str; 7] = ["seguisym.ttf", "YuGothM.ttc", "msyh.ttc", "malgun.ttf", "LeelawUI.ttf", "Nirmala.ttc", "seguiemj.ttf"];
    let mut base = f.families[&FontFamily::Proportional].clone();
    for n in MORE.into_iter().filter(|_| more) {
        if let Some(data) = crate::platform::look_into(&dir.join(n)) {
            f.font_data.insert(n.into(), std::sync::Arc::new(egui::FontData::from_static(data)));
            base.push(n.into());
        }
    }
    let mut add = |key: &str, files: &[&str], fam: FontFamily, first: bool| {
        let mut list = base.clone();
        // looked at where Windows has them anyway: read in, egui would hold every font twice
        if let Some(data) = files.iter().find_map(|n| crate::platform::look_into(&dir.join(n))) {
            f.font_data.insert(key.into(), std::sync::Arc::new(egui::FontData::from_static(data)));
            if first { list.insert(0, key.into()) } else { list.push(key.into()) }
        }
        f.families.insert(fam, list);
    };
    add("segoe", &["segoeui.ttf"], FontFamily::Proportional, true);
    add("segoe-semi", &["seguisb.ttf", "segoeuib.ttf"], FontFamily::Name("semi".into()), true);
    add("segoe-icons", &["SegoeIcons.ttf", "segmdl2.ttf"], FontFamily::Name("icons".into()), true);
    ctx.set_fonts(f);
}

/// Segoe Fluent Icons code points used in the app.
pub mod ic {
    pub const SEARCH: &str = "\u{E721}";
    pub const PALETTE: &str = "\u{E790}";
    pub const PICTURE: &str = "\u{E8B9}";
    pub const NOTCH: &str = "\u{E90C}";
    pub const DOCK: &str = "\u{E7F4}";
    pub const DESKTOPS: &str = "\u{E7C4}";
    pub const WINDOW: &str = "\u{E737}";
    pub const TOUCHPAD: &str = "\u{EFA5}";
    pub const KEYBOARD: &str = "\u{E765}";
    pub const PUZZLE: &str = "\u{EA86}";
    pub const GEAR: &str = "\u{E713}";
    pub const PULSE: &str = "\u{E9D9}";
    pub const PERSON: &str = "\u{E77B}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const RESET: &str = "\u{E72C}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const MIN: &str = "\u{E921}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const CHECK: &str = "\u{E73E}";
    pub const POWER: &str = "\u{E7E8}";
    pub const INFO: &str = "\u{E946}";
    pub const SUN: &str = "\u{E706}";
    pub const MOON: &str = "\u{E708}";
    pub const LAYERS: &str = "\u{E81E}";
    pub const MIXER: &str = "\u{E9E9}";
    pub const BELL: &str = "\u{EA8F}";
    pub const CLOCK: &str = "\u{E823}";
    pub const TIMER: &str = "\u{E916}";
    pub const CPU: &str = "\u{E950}";
    pub const RAM: &str = "\u{E964}";
    pub const BATTERY: &str = "\u{E83F}";
    pub const MUSIC: &str = "\u{E8D6}";
    pub const WIFI: &str = "\u{E701}";
    pub const NO_WIFI: &str = "\u{EB55}";
    pub const BLUETOOTH: &str = "\u{E702}";
    pub const VOLUME: &str = "\u{E767}";
    pub const MUTE: &str = "\u{E74F}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const TERMINAL: &str = "\u{E756}";
    pub const EDIT: &str = "\u{E70F}";
    pub const RESIZE: &str = "\u{E740}";
    pub const ZOOM_IN: &str = "\u{E8A3}";
    pub const GRID: &str = "\u{F0E2}";
    pub const APPS: &str = "\u{F0E2}";
    pub const LOOP: &str = "\u{E8EE}";
    pub const PLAY_ON: &str = "\u{F5B0}";
    pub const PAUSE_ON: &str = "\u{F8AE}";
    pub const PREV_ON: &str = "\u{F8AC}";
    pub const NEXT_ON: &str = "\u{F8AD}";
    pub const LOOP_ONE: &str = "\u{E8ED}";
    pub const BOARD: &str = "\u{F246}";
    pub const DRIVE: &str = "\u{EDA2}";
    pub const CAMERA: &str = "\u{E722}";
    pub const LEFT: &str = "\u{E76B}";
    pub const SPEED_LOW: &str = "\u{EC48}";
    pub const SPEED: &str = "\u{EC49}";
    pub const SPEED_HIGH: &str = "\u{EC4A}";
    pub const BOLT: &str = "\u{E945}";
    pub const WARN: &str = "\u{E7BA}";
    pub const DOWN: &str = "\u{E70D}";
    pub const RIGHT: &str = "\u{E76C}";
    pub const ARROW_UP: &str = "\u{E74A}";
    pub const ARROW_DOWN: &str = "\u{E74B}";
    pub const ARROW_LEFT: &str = "\u{E72B}";
    pub const ARROW_RIGHT: &str = "\u{E72A}";
    pub const ADD: &str = "\u{E710}";
    pub const REMOVE: &str = "\u{E738}";
    pub const DELETE: &str = "\u{E74D}";
    pub const PLAY: &str = "\u{E768}";
    pub const SHUFFLE: &str = "\u{E8B1}";
    pub const MOVE: &str = "\u{E7C2}";
    pub const PIN: &str = "\u{E718}";
    pub const PIN_ON: &str = "\u{E841}";
    pub const BOX: &str = "\u{E7B8}";
    pub const FILE: &str = "\u{E8A5}";
    pub const DROP: &str = "\u{E896}";
    pub const CROP: &str = "\u{E7A8}";
    pub const TEXT: &str = "\u{E8D2}";
    pub const DROPPER: &str = "\u{EF3C}";
    pub const CLIPBOARD: &str = "\u{F0E3}";
    pub const LANGUAGE: &str = "\u{F2B7}";
    pub const VIDEO: &str = "\u{E714}";
    pub const GAME: &str = "\u{E7FC}";
    pub const LOCK: &str = "\u{E72E}";
    pub const FOCUS: &str = "\u{E81C}";
    pub const CALC: &str = "\u{E8EF}";
    pub const RUN: &str = "\u{E8A7}";
    pub const START: &str = "\u{E765}";
    pub const SWAP: &str = "\u{E8AB}";
    pub const SAVE: &str = "\u{E74E}";
    pub const GLOBE: &str = "\u{E774}";
    pub const CHAT: &str = "\u{E8BD}";
    pub const CUP: &str = "\u{EC32}";
    pub const MIC: &str = "\u{E720}";
    pub const MIC_OFF: &str = "\u{F781}";
    pub const SPEAKER: &str = "\u{E7F5}";
    pub const SCREEN: &str = "\u{E7F4}";
    pub const HEADPHONES: &str = "\u{E7F6}";
    pub const COPY: &str = "\u{E8C8}";
    pub const PHONE: &str = "\u{E717}";
    pub const TASKS: &str = "\u{E9D5}";
    pub const CALENDAR: &str = "\u{E787}";
}

/// Draw the letters and signs of the Control Center once, off the main thread.
/// Otherwise the first panel that opens spends several frames on it. Only what
/// that panel uses: every letter in every size would cost 12 MB.
pub fn warm(ctx: &egui::Context) {
    let s: String = ('a'..='z').chain('0'..='9').chain("WBMGKSNTFRJ:%·.-".chars()).collect();
    for f in [semi(12.0), reg(11.0), semi(14.0), reg(12.0)] {
        ctx.fonts(|x| x.layout_no_wrap(s.clone(), f, Color32::WHITE));
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    let signs = [ic::WIFI, ic::BLUETOOTH, ic::VOLUME, ic::SUN, ic::MOON, ic::GEAR, ic::POWER, ic::BELL, ic::GAME, ic::BOLT, ic::MIXER, ic::CROP, ic::CLIPBOARD, ic::FOLDER, ic::PALETTE, ic::APPS, ic::DESKTOPS, ic::KEYBOARD, ic::SEARCH].concat();
    for size in [13.0, 14.0, 14.5] {
        ctx.fonts(|x| x.layout_no_wrap(signs.clone(), icon_font(size), Color32::WHITE));
    }
}

// ------------------------------------------------------------- draw helpers

pub fn icon(p: &Painter, at: Pos2, glyph: &str, size: f32, c: Color32) {
    p.text(at, Align2::CENTER_CENTER, glyph, icon_font(size), c);
}

/// One line, cut with … when wider than `max`. Returns the drawn width.
pub fn text(p: &Painter, at: Pos2, a: Align2, s: &str, f: FontId, c: Color32, max: f32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), f, c);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max.max(1.0));
    let g = p.layout_job(job);
    let r = a.anchor_size(at, g.size());
    p.galley(r.min, g, c);
    r.width()
}

/// A filled shape with a thin edge drawn over the fill, so a see-through edge stays subtle.
pub fn panel(p: &Painter, r: Rect, radius: u8, fill: Color32, edge: Color32) {
    p.rect_filled(r, CornerRadius::same(radius), fill);
    p.rect_stroke(r, CornerRadius::same(radius), Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
}

pub fn shadow(p: &Painter, r: Rect, radius: u8, strength: u8) {
    p.add(egui::epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(strength) }.as_shape(r, CornerRadius::same(radius)));
}

/// A picture with rounded corners.
pub fn image(p: &Painter, r: Rect, tex: egui::TextureId, radius: f32, tint: Color32, uv: Rect) {
    p.add(egui::epaint::RectShape::filled(r, CornerRadius::same(radius.min(255.0) as u8), tint).with_texture(tex, uv));
}
pub const UV: Rect = Rect { min: Pos2 { x: 0.0, y: 0.0 }, max: Pos2 { x: 1.0, y: 1.0 } };

/// The part of a texture that fills `r` without stretching.
pub fn cover_uv(tex: egui::Vec2, r: Rect) -> Rect {
    let (ta, ra) = (tex.x / tex.y.max(1.0), r.width() / r.height().max(1.0));
    if ta > ra {
        let w = ra / ta;
        Rect::from_min_max(pos2(0.5 - w / 2.0, 0.0), pos2(0.5 + w / 2.0, 1.0))
    } else {
        let h = ta / ra;
        Rect::from_min_max(pos2(0.0, 0.5 - h / 2.0), pos2(1.0, 0.5 + h / 2.0))
    }
}

/// The small outward curve where the Notch meets the top edge.
pub fn flare(p: &Painter, corner: Pos2, r: f32, dir: f32, c: Color32) {
    let mut m = Mesh::default();
    let centre = pos2(corner.x + dir * r, corner.y + r);
    m.colored_vertex(corner, c);
    for i in 0..=12 {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 12.0;
        m.colored_vertex(pos2(centre.x - dir * r * a.sin(), centre.y - r * a.cos()), c);
        if i > 0 {
            m.add_triangle(0, i, i + 1);
        }
    }
    p.add(m);
}

/// Pictures that are drawn much smaller than they are.
pub const SMOOTH: egui::TextureOptions = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };

/// Distance to the edge of the icon shape in a unit square, positive inside.
/// A superellipse: the corner flows into the side. The same outline as tools/ikon.
pub fn squircle(x: f32, y: f32) -> f32 {
    let (u, v) = (((x - 0.5) / 0.4844).abs(), ((y - 0.5) / 0.4844).abs());
    let q = (u.powi(5) + v.powi(5)).powf(0.2);
    if q < 0.02 {
        return 0.5;
    }
    // first-order distance: value over the length of its gradient
    let g = ((u / q).powi(8) + (v / q).powi(8)).sqrt() / 0.4844;
    (1.0 - q) / g.max(0.1)
}

macro_rules! art {
    ($($style:literal: $($name:literal)*;)*) => { &[$($(($style, $name, include_bytes!(concat!("../assets/ikon/", $style, "_", $name, ".png")) as &[u8]),)*)*] };
}
/// LaneKit's own icons, drawn in tools/ikon.
static ART: &[(&str, &str, &[u8])] = art! {
    "padat": "aplikasi" "berkas" "peramban" "terminal" "setelan" "sampah" "sampah_isi" "musik" "lanekit";
    "kaca": "aplikasi" "berkas" "peramban" "terminal" "setelan" "sampah" "sampah_isi" "musik" "lanekit";
    "datar": "aplikasi" "berkas" "peramban" "terminal" "setelan" "sampah" "sampah_isi" "musik" "lanekit";
};
static STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn art(p: &Painter, r: Rect, name: &'static str, a: f32) {
    art_in(p, r, ["padat", "kaca", "datar"][STYLE.load(Ordering::Relaxed) as usize % 3], name, a);
}
pub fn art_in(p: &Painter, r: Rect, style: &'static str, name: &'static str, a: f32) {
    static CACHE: Mutex<Option<HashMap<(&str, &str), TextureHandle>>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap();
    let t = g.get_or_insert_with(HashMap::new).entry((style, name)).or_insert_with(|| {
        let b = ART.iter().find(|x| x.0 == style && x.1 == name).map(|x| x.2).unwrap_or(ART[0].2);
        let i = image::load_from_memory(b).expect("own picture").to_rgba8();
        p.ctx().load_texture(format!("art-{style}-{name}"), ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), SMOOTH)
    });
    p.image(t.id(), r, UV, Color32::WHITE.gamma_multiply(a));
}

/// Rounded tile with a vertical gradient, drawn once per colour pair and cached.
pub fn tile(ctx: &egui::Context, top: u32, bottom: u32) -> TextureHandle {
    static CACHE: Mutex<Option<HashMap<(u32, u32), TextureHandle>>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap();
    g.get_or_insert_with(HashMap::new)
        .entry((top, bottom))
        .or_insert_with(|| {
            const N: usize = 128;
            let mut img = ColorImage::new([N, N], Color32::TRANSPARENT);
            for y in 0..N {
                for x in 0..N {
                    let (fx, fy) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
                    let d = squircle(fx, fy) * N as f32;
                    // the same light as the drawn icons: a glow from above and a fine bright rim
                    let glow = (1.0 - ((fx - 0.5).powi(2) + (fy + 0.12).powi(2)).sqrt() / 0.85).max(0.0) * 0.28;
                    let rim = (1.0 - (d - 1.0).abs() / 1.1).clamp(0.0, 1.0) * (0.55 - 0.52 * fy);
                    let c = mix(mix(hex(top), hex(bottom), fy), Color32::WHITE, (glow + rim).min(1.0));
                    img.pixels[y * N + x] = c.gamma_multiply((d + 0.5).clamp(0.0, 1.0));
                }
            }
            ctx.load_texture(format!("tile-{top:x}-{bottom:x}"), img, SMOOTH)
        })
        .clone()
}

pub fn glyph_tile(p: &Painter, r: Rect, top: u32, bottom: u32, glyph: &str, a: f32) {
    let t = tile(p.ctx(), top, bottom);
    p.image(t.id(), r, UV, Color32::WHITE.gamma_multiply(a));
    icon(p, r.center(), glyph, r.width() * 0.54, Color32::WHITE.gamma_multiply(a));
}

/// LaneKit's own mark: a notch above three lanes.
pub fn logo(p: &Painter, r: Rect, a: f32) {
    art(p, r, "lanekit", a);
}

pub fn keycap(p: &Painter, right: Pos2, label: &str, dark: bool) -> f32 {
    let (fill, line, fg) = if dark { (hex(0x1D1D20), hex(0x333338), hex(0xECECEF)) } else { (hex(0xF4F5F8), hex(0xD5D8E0), hex(0x25272E)) };
    let g = p.layout_no_wrap(label.to_owned(), semi(11.0), fg);
    let w = (g.size().x + 12.0).max(22.0);
    let r = Rect::from_min_size(pos2(right.x - w, right.y - 10.0), vec2(w, 20.0));
    p.rect(r, CornerRadius::same(6), fill, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, fg);
    w
}

/// "Alt+Shift+Q" as keycaps, right-aligned at `right`.
pub fn chord(p: &Painter, right: Pos2, chord: &str, dark: bool) -> f32 {
    let mut x = right.x;
    for k in chord.split('+').rev() {
        x -= keycap(p, pos2(x, right.y), k.trim(), dark) + 4.0;
    }
    right.x - x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_readable_in_every_theme() {
        let mut low = vec![];
        for p in PRESETS.iter().map(|p| p.0).chain(crate::looks::ALL.iter().map(|l| l.id)).map(preset) {
            for mode in ["dark", "light"] {
                let c = build(&Config { theme: p.0.into(), color_mode: mode.into(), accent_source: "theme".into(), ..Default::default() });
                for (n, on) in [("bg", c.bg), ("side", c.side), ("card", c.card), ("raised", c.raised), ("seg", c.seg), ("shell", c.shell), ("shell_card", c.shell_card)] {
                    for (t, v, min) in [("text", c.text, 4.5), ("sub", c.sub, 4.5), ("accent", c.accent, 3.0)] {
                        let k = contrast(v, on);
                        if k < min {
                            low.push(format!("{} {mode} {t} on {n}: {k:.2}", p.0));
                        }
                    }
                }
                let sub = mix(c.fill, Color32::WHITE, 232.0 / 255.0);
                for (n, k) in [("text on seg_on", contrast(c.text, c.seg_on)), ("white on fill", contrast(Color32::WHITE, c.fill)), ("sub on fill", contrast(sub, c.fill))] {
                    if k < 4.5 {
                        low.push(format!("{} {mode} {n}: {k:.2}", p.0));
                    }
                }
            }
        }
        assert!(low.is_empty(), "{}\n{}", low.len(), low.join("\n"));
    }

    /// One scale for the whole app: a new size has to be a decision, not an accident.
    #[test]
    fn only_the_agreed_sizes() {
        const TEXT: [f32; 8] = [10.0, 11.0, 12.0, 14.0, 16.0, 20.0, 28.0, 38.0]; // the last two: the clock of the panel, the running timer
        const ROUND: [f32; 5] = [6.0, 10.0, 12.0, 14.0, 18.0];
        let mut odd = vec![];
        for (f, s) in [("capture", include_str!("capture.rs")), ("control", include_str!("control.rs")), ("dock", include_str!("dock.rs")), ("finder", include_str!("finder.rs")), ("notch", include_str!("notch.rs")), ("overlay", include_str!("overlay.rs")), ("settings", include_str!("settings.rs")), ("wallpaper", include_str!("wallpaper.rs")), ("widgets", include_str!("widgets.rs"))] {
            for (i, l) in s.lines().enumerate() {
                let after = |k: &str| l.split(k).skip(1).filter_map(|r| r.split(')').next()?.parse::<f32>().ok()).collect::<Vec<_>>();
                for v in after("reg(").into_iter().chain(after("semi(")) {
                    if !TEXT.contains(&v) {
                        odd.push(format!("{f}:{} text {v}", i + 1));
                    }
                }
                // rings around a shape and full pills follow the shape
                if !l.contains(".expand(") && !l.contains("// pill") {
                    for v in after("CornerRadius::same(") {
                        if !ROUND.contains(&v) {
                            odd.push(format!("{f}:{} corner {v}", i + 1));
                        }
                    }
                }
            }
        }
        assert!(odd.is_empty(), "{}", odd.join("\n"));
    }
}
