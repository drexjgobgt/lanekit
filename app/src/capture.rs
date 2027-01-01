//! Win+Shift+S: pick an area to copy, save, read its text or a colour.
//! Also the two ZoomIt-style tools: draw on the screen and zoom into it.

use crate::widgets::Touch as _;
use crate::shared::{self, Ov};
use crate::theme::{self, ic, pal, semi, tr};
use crate::wm::{self, UiEvent};
use crate::{platform as p, sys};
use egui::{pos2, vec2, Align2, Color32, ColorImage, CornerRadius, Id, Key, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2};
use std::sync::{Arc, Mutex};

pub fn png(i: &ColorImage) -> Vec<u8> {
    use image::ImageEncoder;
    let raw: Vec<u8> = i.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let mut out = vec![];
    let e = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive);
    let _ = e.write_image(&raw, i.size[0] as u32, i.size[1] as u32, image::ExtendedColorType::Rgb8);
    out
}
pub fn unpng(b: &[u8]) -> Option<ColorImage> {
    let i = image::load_from_memory(b).ok()?.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i))
}
fn crop(i: &ColorImage, x: usize, y: usize, w: usize, h: usize) -> ColorImage {
    let mut px = Vec::with_capacity(w * h);
    for r in y..y + h {
        px.extend_from_slice(&i.pixels[r * i.size[0] + x..][..w]);
    }
    ColorImage { size: [w, h], pixels: px }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Mode {
    #[default]
    Copy,
    Text,
    Color,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Tool {
    #[default]
    Pen,
    Arrow,
    Box,
    Oval,
}
const TOOLS: [(Tool, Key, &str, &str); 4] = [(Tool::Pen, Key::P, "Pena", "Pen"), (Tool::Arrow, Key::A, "Panah", "Arrow"), (Tool::Box, Key::R, "Kotak", "Box"), (Tool::Oval, Key::O, "Lingkar", "Oval")];

/// The strokes that make one mark, from the points the pointer went through.
fn mark(l: &[Pos2], tool: Tool) -> Vec<Vec<Pos2>> {
    let (Some(&a), Some(&b)) = (l.first(), l.last()) else { return vec![] };
    match tool {
        Tool::Pen => vec![l.to_vec()],
        Tool::Arrow => {
            let d = b - a;
            let n = d.length();
            if n < 2.0 {
                return vec![];
            }
            let u = d / n;
            let s = (n * 0.3).clamp(10.0, 26.0);
            let side = |k: f32| b - u * s + vec2(-u.y, u.x) * s * 0.55 * k;
            vec![vec![a, b], vec![side(1.0), b, side(-1.0)]]
        }
        Tool::Box => vec![vec![a, pos2(b.x, a.y), b, pos2(a.x, b.y), a]],
        Tool::Oval => {
            let r = Rect::from_two_pos(a, b);
            vec![(0..=64).map(|i| i as f32 / 64.0 * std::f32::consts::TAU).map(|t| r.center() + vec2(t.cos() * r.width(), t.sin() * r.height()) / 2.0).collect()]
        }
    }
}

#[derive(Default)]
struct State {
    of: usize,
    tex: Option<TextureHandle>,
    mode: Mode,
    from: Option<Pos2>,
    lines: Vec<(Vec<Pos2>, Color32, f32, Tool)>,
    pen: usize,
    tool: Tool,
    zoom: f32,
    at: Vec2,
}
static ST: Mutex<Option<State>> = Mutex::new(None);
const PENS: [u32; 6] = [0xFF453A, 0xFFD60A, 0x30D158, 0x0A84FF, 0xFFFFFF, 0x000000];

pub fn paint(ctx: &egui::Context, ui: &mut egui::Ui, ov: Ov) {
    let Some(img) = shared::get().screen.clone() else { return };
    let mut g = ST.lock().unwrap();
    let id = Arc::as_ptr(&img) as usize;
    if g.as_ref().is_none_or(|s| s.of != id) {
        *g = Some(State { of: id, tex: Some(ctx.load_texture("screen", img.clone(), egui::TextureOptions::LINEAR)), zoom: 2.0, ..Default::default() });
    }
    let s = g.as_mut().unwrap();
    let ppp = ctx.pixels_per_point();
    let scr = Rect::from_min_size(Pos2::ZERO, vec2(img.size[0] as f32, img.size[1] as f32) / ppp);
    let pa = ui.painter().clone();
    let tex = s.tex.clone().unwrap();
    let esc = ctx.input(|i| i.key_pressed(Key::Escape));
    let mut done = esc;
    let pointer = ctx.pointer_latest_pos().unwrap_or(scr.center());
    match ov {
        Ov::Capture => {
            pa.image(tex.id(), scr, theme::UV, Color32::WHITE);
            let modes = [(Mode::Copy, ic::CROP, tr("Tangkap", "Capture"), "1"), (Mode::Text, ic::TEXT, tr("Ambil teks", "Read text"), "2"), (Mode::Color, ic::DROPPER, tr("Warna", "Colour"), "3")];
            for (m, k) in [(Mode::Copy, Key::Num1), (Mode::Text, Key::Num2), (Mode::Color, Key::Num3)] {
                if ctx.input(|i| i.key_pressed(k)) {
                    s.mode = m;
                }
            }
            let bar = Rect::from_center_size(pos2(scr.center().x, 54.0), vec2(3.0 * 128.0 + 12.0, 46.0));
            let res = ui.touch(scr, Id::new("cap"), Sense::click_and_drag());
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if s.mode == Mode::Color {
                let (x, y) = (((pointer.x * ppp) as usize).min(img.size[0] - 1), ((pointer.y * ppp) as usize).min(img.size[1] - 1));
                let c = img.pixels[y * img.size[0] + x];
                let hexs = format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
                // magnifier: 15 x 9 pixels
                let m = Rect::from_min_size(pointer + vec2(18.0, 18.0), vec2(150.0, 90.0));
                let m = m.translate(vec2(if m.right() > scr.right() { -186.0 } else { 0.0 }, if m.bottom() + 40.0 > scr.bottom() { -170.0 } else { 0.0 }));
                let u = |dx: f32, dy: f32| pos2((x as f32 + 0.5 + dx) / img.size[0] as f32, (y as f32 + 0.5 + dy) / img.size[1] as f32);
                theme::shadow(&pa, m, 10, 120);
                theme::image(&pa, m, tex.id(), 10.0, Color32::WHITE, Rect::from_min_max(u(-7.5, -4.5), u(7.5, 4.5)));
                pa.rect_stroke(Rect::from_center_size(m.center(), Vec2::splat(10.0)), 1.0, Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Outside);
                let l = Rect::from_min_size(m.left_bottom() + vec2(0.0, 6.0), vec2(150.0, 30.0));
                pa.rect_filled(l, 10.0, Color32::from_black_alpha(225));
                pa.rect_filled(Rect::from_min_size(l.min + vec2(7.0, 7.0), Vec2::splat(16.0)), 4.0, c);
                pa.text(l.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, &hexs, semi(14.0), Color32::WHITE);
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
                if res.clicked() && !bar.contains(pointer) {
                    p::clipboard_write(&p::Clip::Text(hexs.clone()));
                    wm::push_ui(UiEvent::Badge(format!("{hexs} {}", tr("disalin", "copied"))));
                    done = true;
                }
            } else {
                if res.drag_started() || res.is_pointer_button_down_on() && s.from.is_none() {
                    s.from = Some(ctx.input(|i| i.pointer.press_origin()).unwrap_or(pointer));
                }
                let sel = s.from.map(|f| Rect::from_two_pos(f, pointer).intersect(scr));
                let dark = Color32::from_black_alpha(118);
                match sel {
                    Some(r) => {
                        pa.rect_filled(Rect::from_min_max(scr.min, pos2(scr.right(), r.top())), 0.0, dark);
                        pa.rect_filled(Rect::from_min_max(pos2(scr.left(), r.bottom()), scr.max), 0.0, dark);
                        pa.rect_filled(Rect::from_min_max(pos2(scr.left(), r.top()), r.left_bottom()), 0.0, dark);
                        pa.rect_filled(Rect::from_min_max(r.right_top(), pos2(scr.right(), r.bottom())), 0.0, dark);
                        pa.rect_stroke(r, 0.0, Stroke::new(1.5_f32, Color32::WHITE), egui::StrokeKind::Outside);
                        let t = format!("{} × {}", (r.width() * ppp).round(), (r.height() * ppp).round());
                        let q = r.left_bottom() + vec2(0.0, if r.bottom() + 34.0 > scr.bottom() { -32.0 } else { 8.0 });
                        let g = pa.layout_no_wrap(t, semi(12.0), Color32::WHITE);
                        pa.rect_filled(Rect::from_min_size(q, g.size() + vec2(16.0, 8.0)), 7.0, Color32::from_black_alpha(220));
                        pa.galley(q + vec2(8.0, 4.0), g, Color32::WHITE);
                    }
                    None => { pa.rect_filled(scr, 0.0, Color32::from_black_alpha(90)); }
                }
                let whole = ctx.input(|i| i.key_pressed(Key::Enter));
                if whole || (ctx.input(|i| i.pointer.any_released()) && s.from.is_some()) {
                    let r = if whole { scr } else { sel.unwrap_or(scr) };
                    s.from = None;
                    let (x, y) = ((r.left() * ppp) as usize, (r.top() * ppp) as usize);
                    let (w, h) = (((r.width() * ppp).round() as usize).min(img.size[0] - x), ((r.height() * ppp).round() as usize).min(img.size[1] - y));
                    if w > 4 && h > 4 && !(bar.contains(r.center()) && w < 40) {
                        let part = crop(&img, x, y, w, h);
                        let text = s.mode == Mode::Text;
                        std::thread::spawn(move || finish(part, text));
                        done = true;
                    }
                }
            }
            if s.from.is_none() {
                let c = pal();
                theme::shadow(&pa, bar, 23, 120);
                pa.rect(bar, CornerRadius::same(23), c.shell, Stroke::new(1.0_f32, c.border), egui::StrokeKind::Inside); // pill
                for (i, (m, g, l, _)) in modes.iter().enumerate() {
                    let r = Rect::from_min_size(bar.min + vec2(6.0 + i as f32 * 128.0, 6.0), vec2(128.0, 34.0));
                    let on = s.mode == *m;
                    if on {
                        pa.rect_filled(r.shrink2(vec2(2.0, 0.0)), 17.0, c.fill);
                    }
                    let fg = if on { Color32::WHITE } else { c.text };
                    theme::icon(&pa, r.left_center() + vec2(24.0, 0.0), g, 14.0, fg);
                    pa.text(r.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, l, semi(12.0), fg);
                    if ui.touch(r, Id::new(("mode", i)), Sense::click()).clicked() {
                        s.mode = *m;
                    }
                }
                pa.text(pos2(scr.center().x, 94.0), Align2::CENTER_CENTER, tr("Tarik area   ·   Enter layar penuh   ·   Esc batal", "Drag an area   ·   Enter whole screen   ·   Esc cancels"), theme::reg(12.0), Color32::from_white_alpha(215));
            }
        }
        Ov::Draw => {
            pa.image(tex.id(), scr, theme::UV, Color32::WHITE);
            ctx.input(|i| {
                for (n, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6].into_iter().enumerate() {
                    if i.key_pressed(k) { s.pen = n }
                }
                for (t, k, _, _) in TOOLS {
                    if i.key_pressed(k) { s.tool = t }
                }
                if i.modifiers.ctrl && i.key_pressed(Key::Z) { s.lines.pop(); }
                if i.key_pressed(Key::E) { s.lines.clear() }
            });
            let col = theme::hex(PENS[s.pen]);
            let res = ui.touch(scr, Id::new("draw"), Sense::click_and_drag());
            if res.drag_started() {
                s.lines.push((vec![ctx.input(|i| i.pointer.press_origin()).unwrap_or(pointer)], col, 4.0, s.tool));
            }
            if res.dragged() {
                if let Some(l) = s.lines.last_mut() {
                    // Shift = straight line
                    if (l.3 != Tool::Pen || ctx.input(|i| i.modifiers.shift)) && l.0.len() > 1 { l.0.truncate(1) }
                    l.0.push(pointer);
                }
            }
            for (l, c, w, t) in &s.lines {
                for part in mark(l, *t) {
                    pa.add(egui::Shape::line(part, Stroke::new(*w, *c)));
                }
            }
            pa.circle_filled(pointer, 4.0, col);
            let bar = Rect::from_center_size(pos2(scr.center().x, scr.bottom() - 46.0), vec2(6.0 * 34.0 + 4.0 * 66.0 + 252.0, 44.0));
            pa.rect_filled(bar, 22.0, Color32::from_black_alpha(225));
            for (n, c) in PENS.iter().enumerate() {
                let q = bar.left_center() + vec2(28.0 + n as f32 * 34.0, 0.0);
                pa.circle(q, 10.0, theme::hex(*c), Stroke::new(if n == s.pen { 3.0_f32 } else { 1.0 }, Color32::from_white_alpha(if n == s.pen { 255 } else { 90 })));
                if ui.touch(Rect::from_center_size(q, Vec2::splat(30.0)), Id::new(("pen", n)), Sense::click()).clicked() {
                    s.pen = n;
                }
            }
            for (n, (t, _, a, b)) in TOOLS.into_iter().enumerate() {
                let q = Rect::from_center_size(bar.left_center() + vec2(248.0 + n as f32 * 66.0, 0.0), vec2(62.0, 30.0));
                if s.tool == t {
                    pa.rect_filled(q, 15.0, Color32::from_white_alpha(46));
                }
                pa.text(q.center(), Align2::CENTER_CENTER, tr(a, b), semi(12.0), Color32::WHITE);
                if ui.touch(q, Id::new(("tool", n)), Sense::click()).clicked() {
                    s.tool = t;
                }
            }
            pa.text(bar.left_center() + vec2(490.0, 0.0), Align2::LEFT_CENTER, tr("Ctrl+Z urungkan · E bersihkan · Esc", "Ctrl+Z undo · E clear · Esc"), theme::reg(12.0), Color32::from_white_alpha(190));
        }
        _ => {
            let wheel = crate::wheel::steps(ctx, "zoom", 0.25, false);
            ctx.input(|i| {
                let d = wheel as f32 * 0.25 + i.key_pressed(Key::ArrowUp) as i32 as f32 - i.key_pressed(Key::ArrowDown) as i32 as f32;
                s.zoom = (s.zoom * 1.18f32.powf(d)).clamp(1.0, 8.0);
                done |= i.pointer.secondary_clicked();
            });
            let z = crate::motion::value(ctx, Id::new("zoom"), s.zoom, crate::motion::Feel::Normal, false);
            // the picture glides so the pointer reaches every corner
            let want = vec2(pointer.x / scr.width(), pointer.y / scr.height());
            s.at += (want - s.at) * 0.35;
            if (want - s.at).length() > 0.001 {
                ctx.request_repaint();
            }
            let size = 1.0 / z;
            let o = s.at * (1.0 - size);
            pa.image(tex.id(), scr, Rect::from_min_size(o.to_pos2(), Vec2::splat(size)), Color32::WHITE);
            let l = Rect::from_center_size(pos2(scr.center().x, scr.bottom() - 40.0), vec2(300.0, 34.0));
            pa.rect_filled(l, 17.0, Color32::from_black_alpha(215));
            pa.text(l.center(), Align2::CENTER_CENTER, format!("{z:.1}×   {}", tr("roda mouse memperbesar · Esc", "wheel zooms · Esc")), semi(12.0), Color32::WHITE);
        }
    }
    if done {
        *g = None;
        drop(g);
        shared::dismiss(true);
    }
}

fn finish(part: ColorImage, text: bool) {
    if text {
        match sys::ocr(&part) {
            Some(t) if !t.trim().is_empty() => {
                let n = t.chars().count();
                p::clipboard_write(&p::Clip::Text(t));
                wm::push_ui(UiEvent::Badge(format!("{n} {}", tr("huruf disalin", "characters copied"))));
            }
            _ => wm::push_ui(UiEvent::Badge(tr("Tidak ada teks terbaca", "No text found").into())),
        }
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures").join("LaneKit");
    let f = dir.join(format!("{}.png", chrono::Local::now().format("%Y-%m-%d %H.%M.%S")));
    let saved = std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&f, png(&part)).is_ok();
    p::clipboard_write(&p::Clip::Image(part));
    if saved {
        shared::log('i', format!("capture: {}", f.display()));
    }
    wm::push_ui(UiEvent::Badge(if saved { tr("Disalin dan disimpan di Pictures\\LaneKit", "Copied and saved in Pictures\\LaneKit") } else { tr("Disalin ke clipboard", "Copied to the clipboard") }.into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks() {
        let l = [pos2(0.0, 0.0), pos2(5.0, 9.0), pos2(100.0, 0.0)];
        assert_eq!(mark(&l, Tool::Pen)[0].len(), 3);
        let a = mark(&l, Tool::Arrow);
        assert!(a[1][1] == l[2] && a[1][0].x < 100.0 && (a[1][0].y + a[1][2].y).abs() < 0.01);
        assert_eq!(mark(&l, Tool::Box)[0][0], mark(&l, Tool::Box)[0][4]);
        assert!(mark(&[], Tool::Oval).is_empty());
    }

    #[test]
    fn png_round_trip_and_crop() {
        let mut i = ColorImage::new([7, 5], Color32::from_rgb(1, 2, 3));
        i.pixels[2 * 7 + 3] = Color32::from_rgb(200, 100, 50);
        assert_eq!(unpng(&png(&i)).unwrap(), i);
        let c = crop(&i, 3, 2, 2, 2);
        assert_eq!(c.pixels[0], Color32::from_rgb(200, 100, 50));
        assert_eq!(c.size, [2, 2]);
    }
}
