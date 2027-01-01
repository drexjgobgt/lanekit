//! The glass of the panel: what lies behind it, out of focus, under a dark or a light tint.
//! The screen is photographed once, small, in the moment the panel opens. Windows could blur
//! it live, but only through a second window and an interface it does not document.

use crate::config::Config;
use crate::platform as p;
use crate::theme::{self, alpha, contrast, hex, mix, pal, Pal};
use egui::{pos2, vec2, Color32, ColorImage, CornerRadius, Mesh, Painter, Pos2, Rect, Stroke, TextureHandle, TextureId, Vec2};
use std::sync::Mutex;
use std::time::Instant;

/// Colours of everything that lies on the glass.
#[derive(Clone, Copy)]
pub struct Skin {
    /// the usual names, for parts that are used elsewhere too
    pub c: Pal,
    /// lavender, or the accent the user chose
    pub lav: Color32,
    /// both ends of a slider
    pub bar: [Color32; 2],
    /// letters on lavender
    pub on: Color32,
    pub amber: Color32,
    pub cyan: Color32,
    /// an inner card, also under the pointer, and its edge
    pub card: Color32,
    pub over: Color32,
    pub edge: Color32,
    pub track: Color32,
    /// the glass itself
    pub base: Color32,
    /// a picture of the user lies behind everything
    pub pic: bool,
}
pub fn skin(cfg: &Config) -> Skin {
    let p = pal();
    let own = cfg.accent_source != "system";
    // the same step of brightness on any glass; egui's own white alpha is far lighter than it says
    let (w, b) = (|a: u8| Color32::from_rgba_premultiplied(a, a, a, a), Color32::from_black_alpha);
    let s = if p.dark {
        let lav = if own { p.accent } else { hex(0xAF9FF6) };
        Skin { c: p, lav, bar: if own { [mix(lav, Color32::BLACK, 0.12), mix(lav, Color32::WHITE, 0.3)] } else { [hex(0x868CF0), hex(0xD2B0F5)] }, on: Color32::BLACK, amber: hex(0xEBAF64), cyan: hex(0x5FD3E6), card: w(15), over: w(30), edge: w(20), track: w(30), base: crate::looks::find(&cfg.theme).map_or(hex(0x1C1F2D), |l| hex(l.base)), pic: false }
    } else {
        let lav = if own { p.accent } else { hex(0x6A55CE) };
        Skin { c: p, lav, bar: if own { [mix(lav, Color32::BLACK, 0.1), mix(lav, Color32::WHITE, 0.25)] } else { [hex(0x6E78E0), hex(0xA986DE)] }, on: Color32::WHITE, amber: hex(0x9A5B12), cyan: hex(0x0B6B80), card: w(120), over: w(190), edge: b(20), track: b(30), base: hex(0xEEEFF7), pic: false }
    };
    // on a picture the cards carry all letters, so that more of it can be seen between them
    let s = if !(cfg.notch_pic.on && cfg.notch_pic.layout == "full" && !cfg.notch_pic.file.is_empty()) {
        s
    } else if p.dark {
        Skin { card: b(150), over: b(120), edge: w(28), track: w(44), pic: true, ..s }
    } else {
        Skin { card: w(185), over: w(220), pic: true, ..s }
    };
    let on = if contrast(s.lav, Color32::WHITE) > contrast(s.lav, hex(0x16132A)) { Color32::WHITE } else { hex(0x16132A) };
    let (text, sub) = if p.dark { (hex(0xF4F4F8), hex(0xB9BBCB)) } else { (hex(0x17181C), hex(0x4C4F60)) };
    Skin { on, c: Pal { text, sub, raised: s.over, card: s.card, shell_card: s.card, border: s.edge, accent: s.lav, fill: s.lav, off: s.track, shell: s.base, ..p }, ..s }
}

/// Small and soft: a pixel of it is about eight points wide.
const SMALL: [usize; 2] = [160, 96];
/// The photograph, the part of the screen it shows (in pixels), its lightest and darkest
/// parts, and when it came.
struct Shot {
    tex: TextureHandle,
    of: p::Rect,
    ends: [Color32; 2],
    at: Instant,
}
static SHOT: Mutex<Option<Shot>> = Mutex::new(None);

pub fn soften(i: &ColorImage, by: f32) -> ColorImage {
    let [w, h] = i.size;
    let rgb = image::RgbImage::from_fn(w as u32, h as u32, |x, y| { let c = i.pixels[y as usize * w + x as usize]; image::Rgb([c.r(), c.g(), c.b()]) });
    ColorImage::from_rgb([w, h], &image::imageops::blur(&rgb, by))
}
pub fn ends(i: &ColorImage) -> [Color32; 2] {
    let l = |c: &&Color32| c.r() as u32 * 3 + c.g() as u32 * 6 + c.b() as u32;
    [i.pixels.iter().max_by_key(l), i.pixels.iter().min_by_key(l)].map(|c| c.copied().unwrap_or(Color32::BLACK))
}
/// Photograph what lies behind the panel, on a thread of its own.
pub fn shoot(ctx: &egui::Context, of: p::Rect) {
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let i = soften(&p::capture_small(of, SMALL[0] as i32, SMALL[1] as i32), 4.5);
        let ends = ends(&i);
        let tex = ctx.load_texture("behind", i, egui::TextureOptions::LINEAR);
        *SHOT.lock().unwrap() = Some(Shot { tex, of, ends, at: Instant::now() });
        crate::pulse::repaint(crate::NOTCH_ID);
    });
}
/// The panel is closed: the next one takes its own.
pub fn forget() {
    let mut s = SHOT.lock().unwrap();
    if s.is_some() {
        *s = None;
    }
}

/// How strong the tint has to be until small letters on a card can be read on every part.
pub fn need(base: Color32, card: Color32, ink: Color32, parts: [Color32; 2], least: f32) -> f32 {
    let on = |part: Color32, t: f32| { let g = mix(part, base, t); let a = card.a() as f32 / 255.0; let f = |g: u8, c: u8| (c as f32 + g as f32 * (1.0 - a)).round().min(255.0) as u8; Color32::from_rgb(f(g.r(), card.r()), f(g.g(), card.g()), f(g.b(), card.b())) };
    (0..=50).map(|i| i as f32 / 50.0).filter(|t| *t >= least).find(|t| parts.iter().all(|q| contrast(on(*q, *t), ink) >= 4.6)).unwrap_or(1.0)
}

/// A picture under the tint: `uv` of it lies on `area` of the window.
struct Layer {
    tex: TextureId,
    area: Rect,
    uv: Rect,
    a: f32,
}
pub struct Glass {
    under: Vec<Layer>,
    tint: Color32,
    bare: Color32,
}
impl Glass {
    /// The glass at this moment. `off` is where the window begins on the screen, in points;
    /// `whole` the open panel. A picture the user wants behind the panel takes the place of the screen.
    pub fn now(ctx: &egui::Context, cfg: &Config, s: &Skin, off: Vec2, whole: Rect, picture: Option<&crate::pic::Shown>) -> Glass {
        let k = ctx.pixels_per_point();
        let scr = ctx.screen_rect();
        let mut under = vec![];
        let mut parts = [Color32::WHITE, Color32::BLACK];
        // a picture that was chosen is there to be seen: only as much tint as the letters need
        let least = if picture.is_some() { 0.3 } else if s.c.dark { 0.74 } else { 0.66 };
        if let Some(q) = picture {
            let uv = crate::pic::part(q.size(), whole, whole.size(), &cfg.notch_pic, pos2(0.5, 0.4));
            under.push(Layer { tex: q.id(), area: whole, uv, a: 1.0 });
            parts = q.ends();
        } else {
            let shot = SHOT.lock().unwrap();
            let t = shot.as_ref().map_or(0.0, |s| (s.at.elapsed().as_secs_f32() / 0.12).min(1.0));
            if t < 1.0 {
                if let Some(w) = crate::wallpaper::soft(ctx) {
                    // the wallpaper lies on the whole screen
                    let m = p::primary_monitor().0;
                    let area = if crate::shared::is_demo() { Rect::from_min_size(scr.min, vec2(scr.width(), scr.width() * 9.0 / 16.0)) } else { Rect::from_min_size(pos2(m.l as f32 / k, m.t as f32 / k) - off, vec2(m.w() as f32, m.h() as f32) / k) };
                    under.push(Layer { tex: w.id(), area, uv: theme::UV, a: 1.0 });
                    parts = crate::wallpaper::soft_ends().unwrap_or(parts);
                }
                if t > 0.0 { ctx.request_repaint() }
            }
            if let Some(s) = shot.as_ref() {
                let r = s.of;
                under.push(Layer { tex: s.tex.id(), area: Rect::from_min_max(pos2(r.l as f32, r.t as f32) / k - off, pos2(r.r as f32, r.b as f32) / k - off), uv: theme::UV, a: t });
                if t >= 1.0 { parts = s.ends }
            }
        }
        // on its way to the ground it may not jump
        // the bar has letters without a card below them
        let bare = need(s.base, Color32::TRANSPARENT, s.c.sub, parts, least);
        let mut want = need(s.base, s.over, s.c.sub, parts, least);
        if picture.is_some() {
            for ink in [s.c.sub, s.lav].into_iter().filter(|i| contrast(s.base, *i) >= 4.6) {
                want = need(s.base, s.card, ink, parts, want);
            }
        }
        // the strength the user chose for the picture
        let want = picture.map_or(want, |_| 1.0 - (1.0 - want) * cfg.notch_pic.opacity as f32 / 100.0);
        let a = crate::motion::value(ctx, egui::Id::new("glass-tint"), want, crate::motion::Feel::Normal, false);
        Glass { under, tint: alpha(s.base, a), bare: alpha(s.base, if picture.is_some() { a.max(bare) } else { a }) }
    }
    pub fn fill(&self, pa: &Painter, r: Rect, round: CornerRadius, a: f32) {
        self.fill_in(pa, r, round, a, self.tint);
    }
    fn fill_in(&self, pa: &Painter, r: Rect, round: CornerRadius, a: f32, tint: Color32) {
        for l in &self.under {
            let at = |q: Pos2| l.uv.min + (q - l.area.min) / l.area.size() * l.uv.size();
            pa.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE.gamma_multiply(l.a * a)).with_texture(l.tex, Rect::from_min_max(at(r.min), at(r.max))));
        }
        pa.rect_filled(r, round, alpha(tint, a));
    }
    /// The same on any fan of points around the first one.
    fn fan(&self, pa: &Painter, pts: &[Pos2], a: f32) {
        let each = |tex: TextureId, c: Color32, uv: &dyn Fn(Pos2) -> Pos2| {
            let mut m = Mesh::with_texture(tex);
            for (i, q) in pts.iter().enumerate() {
                m.vertices.push(egui::epaint::Vertex { pos: *q, uv: uv(*q), color: c });
                if i > 1 {
                    m.add_triangle(0, i as u32 - 1, i as u32);
                }
            }
            pa.add(m);
        };
        for l in &self.under {
            each(l.tex, Color32::WHITE.gamma_multiply(l.a * a), &|q| l.uv.min + (q - l.area.min) / l.area.size() * l.uv.size());
        }
        each(TextureId::default(), alpha(self.bare, a), &|_| egui::epaint::WHITE_UV);
    }
    /// The bar in the same glass, with its curves to the edge of the screen when it has them.
    pub fn bar(&self, pa: &Painter, r: Rect, round: CornerRadius, a: f32) {
        self.fill_in(pa, r, round, a, self.bare);
        if round.nw > 0 {
            return;
        }
        let f = (round.sw as f32 * 0.9).min(12.0);
        for (x, dir) in [(r.left(), -1.0), (r.right(), 1.0)] {
            let mut pts = vec![pos2(x, r.top())];
            pts.extend((0..=12).map(|i| { let t = std::f32::consts::FRAC_PI_2 * i as f32 / 12.0; pos2(x + dir * f * (1.0 - t.sin()), r.top() + f * (1.0 - t.cos())) }));
            self.fan(pa, &pts, a);
        }
    }
    /// The short neck between the bar and the panel, with round corners on both sides.
    pub fn neck(&self, pa: &Painter, x: f32, top: f32, bottom: f32, half: f32, edge: Color32) {
        let high = bottom - top;
        if high < 0.5 {
            return;
        }
        let r = (high / 2.0).min(6.0);
        // rectangles lie on whole pixels, the curves beside them have to begin there too
        let k = pa.ctx().pixels_per_point();
        let [x, half] = [x, half].map(|v| (v * k).round() / k);
        // it lies a little under both, so no gap shows between them
        self.fill_in(pa, Rect::from_min_max(pos2(x - half, top), pos2(x + half, bottom)), CornerRadius::ZERO, 1.0, self.bare);
        for dir in [-1.0, 1.0] {
            let side = x + dir * half;
            let mut line = vec![];
            for (y, up) in [(top, 1.0), (bottom, -1.0)] {
                let mid = pos2(side + dir * r, y + up * r);
                let mut pts = vec![pos2(side, y)];
                pts.extend((0..=8).map(|i| { let a = std::f32::consts::FRAC_PI_2 * i as f32 / 8.0; pos2(mid.x - dir * r * a.cos(), mid.y - up * r * a.sin()) }));
                self.fan(pa, &pts, 1.0);
                let arc = pts.split_off(1);
                if up > 0.0 { line.extend(arc.into_iter().rev()) } else { line.extend(arc) }
            }
            pa.add(egui::Shape::line(line, Stroke::new(1.0 / pa.ctx().pixels_per_point(), edge)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_can_be_read_on_every_screen() {
        for mode in ["dark", "light"] {
            theme::apply(&egui::Context::default(), &Config { color_mode: mode.into(), ..Default::default() });
            let s = skin(&Config::default());
            for parts in [[Color32::WHITE, Color32::BLACK], [hex(0xFFE000), hex(0x0020FF)], [Color32::from_gray(128); 2], [Color32::BLACK; 2]] {
                let t = need(s.base, s.over, s.c.sub, parts, 0.6);
                for part in parts {
                    let g = mix(part, s.base, t);
                    let a = s.over.a() as f32 / 255.0;
                    let f = |g: u8, c: u8| (c as f32 + g as f32 * (1.0 - a)) as u8;
                    let on = Color32::from_rgb(f(g.r(), s.over.r()), f(g.g(), s.over.g()), f(g.b(), s.over.b()));
                    assert!(contrast(on, s.c.sub) >= 4.5 && contrast(on, s.c.text) >= 4.5, "{mode} {parts:?}: {}", contrast(on, s.c.sub));
                }
            }
            assert!(contrast(s.lav, s.on) >= 4.5, "{mode}: {}", contrast(s.lav, s.on));
        }
        for l in &crate::looks::ALL {
            let cfg = Config { theme: l.id.into(), accent_source: "theme".into(), ..Default::default() };
            theme::apply(&egui::Context::default(), &cfg);
            let s = skin(&cfg);
            let t = need(s.base, s.over, s.c.sub, [Color32::WHITE, Color32::BLACK], 0.6);
            assert!(t < 1.0 && contrast(s.lav, s.on) >= 4.5 && contrast(s.base, s.lav) >= 4.5, "{} {t} {}", l.id, contrast(s.base, s.lav));
        }
        theme::apply(&egui::Context::default(), &Config::default());
    }

    #[test]
    fn letters_can_be_read_on_every_picture() {
        for mode in ["dark", "light"] {
            let mut cfg = Config { color_mode: mode.into(), ..Default::default() };
            cfg.notch_pic.layout = "full".into();
            theme::apply(&egui::Context::default(), &cfg);
            let s = skin(&cfg);
            assert!(s.pic);
            for parts in [[Color32::WHITE, Color32::BLACK], [hex(0xFFE000), hex(0x0020FF)]] {
                let t = need(s.base, s.card, s.lav, parts, need(s.base, s.card, s.c.sub, parts, 0.3));
                for part in parts {
                    let g = mix(part, s.base, t);
                    let a = s.card.a() as f32 / 255.0;
                    let f = |g: u8, c: u8| (c as f32 + g as f32 * (1.0 - a)) as u8;
                    let on = Color32::from_rgb(f(g.r(), s.card.r()), f(g.g(), s.card.g()), f(g.b(), s.card.b()));
                    assert!(contrast(on, s.c.sub) >= 4.5 && contrast(on, s.lav) >= 4.5, "{mode} {parts:?} {t}");
                }
            }
        }
        theme::apply(&egui::Context::default(), &Config::default());
    }

    #[test]
    fn a_photograph_is_soft() {
        let mut i = ColorImage::new(SMALL, Color32::BLACK);
        i.pixels.iter_mut().enumerate().filter(|p| p.0 % 2 == 0).for_each(|p| *p.1 = Color32::WHITE);
        // away from the edge, where the blur has only half a picture to work with
        let i = soften(&i, 4.5).region(&Rect::from_min_max(pos2(30.0, 30.0), pos2(130.0, 66.0)), Some(1.0));
        let [a, b] = ends(&i);
        assert!(a.r() as i32 - (b.r() as i32) < 30, "{a:?} {b:?}");
    }
}
