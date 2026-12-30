//! The building blocks of Settings. Sizes follow the measured screenshots.

use crate::theme::{self, alpha, ic, icon, mix, pal};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Settings text: egui draws a little larger than the measured original.
pub fn reg(s: f32) -> egui::FontId {
    theme::reg(s * 0.92)
}
pub fn semi(s: f32) -> egui::FontId {
    theme::semi(s * 0.92)
}

pub type Tile = (u32, &'static str);
pub const BLUE: u32 = 0x1296D3;
pub const GREEN: u32 = 0x12A575;
pub const ORANGE: u32 = 0xD88A08;
pub const PINK: u32 = 0xD14188;
pub const PURPLE: u32 = 0x8451DB;
pub const INDIGO: u32 = 0x5B5BD6;
pub const SLATE: u32 = 0x64748B;

pub fn heading(ui: &mut Ui, t: &str) {
    ui.add_space(18.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    ui.painter().text(r.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, t.to_uppercase(), semi(11.0), pal().sub);
    ui.add_space(8.0);
}

pub fn card<R>(ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal();
    ui.data_mut(|d| d.insert_temp(egui::Id::new("first-row"), true));
    egui::Frame::NONE.fill(c.card).stroke(Stroke::new(1.0_f32, c.border)).corner_radius(10).inner_margin(egui::Margin { left: 13, right: 14, top: 0, bottom: 0 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        f(ui)
    }).inner
}

fn divider(ui: &mut Ui) {
    let id = egui::Id::new("first-row");
    if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) {
        ui.data_mut(|d| d.insert_temp(id, false));
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, pal().border);
}

/// One line: coloured tile, title, optional second line, help, and a control on the right.
pub fn row(ui: &mut Ui, tile: Tile, title: &str, sub: &str, info: &str, control: impl FnOnce(&mut Ui)) {
    divider(ui);
    let c = pal();
    let h = if sub.is_empty() { 36.4 } else { 45.6 };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let t = Rect::from_center_size(pos2(r.left() + 10.5, r.center().y), Vec2::splat(24.0));
    ui.painter().rect_filled(t, 6.0, theme::hex(tile.0));
    icon(ui.painter(), t.center(), tile.1, 12.0, Color32::WHITE);
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left() + 120.0, r.top()), r.max)).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right.spacing_mut().item_spacing = vec2(8.0, 0.0);
    control(&mut right);
    let end = right.min_rect().left();
    let x = r.left() + 32.0;
    let max = (end - x - 12.0).max(80.0);
    let y = if sub.is_empty() { r.center().y } else { r.center().y - 7.6 };
    let w = theme::text(ui.painter(), pos2(x, y), Align2::LEFT_CENTER, title, if sub.is_empty() { reg(12.0) } else { semi(12.0) }, c.text, max - if info.is_empty() { 0.0 } else { 22.0 });
    if !info.is_empty() {
        let q = Rect::from_center_size(pos2(x + w + 15.0, y), Vec2::splat(15.0));
        let res = ui.touch(q, ui.id().with(("i", title)), Sense::hover());
        ui.painter().circle(q.center(), 7.5, c.raised, Stroke::new(1.0_f32, mix(c.border, c.text, 0.12)));
        ui.painter().text(q.center(), Align2::CENTER_CENTER, "i", reg(10.0), c.sub);
        res.on_hover_ui(|ui| {
            ui.set_max_width(260.0);
            ui.label(egui::RichText::new(info).font(reg(12.0)));
        });
    }
    if !sub.is_empty() {
        theme::text(ui.painter(), pos2(x, r.center().y + 8.6), Align2::LEFT_CENTER, sub, reg(11.0), c.sub, max);
    }
}

pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let c = pal();
    let (r, mut res) = ui.allocate_exact_size(vec2(38.0, 21.0), Sense::click());
    if res.clicked() {
        *on = !*on;
        res.mark_changed();
    }
    res.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, ""));
    let t = crate::motion::value(ui.ctx(), res.id.with("on"), *on as u8 as f32, crate::motion::Feel::Quick, false);
    ui.painter().rect_filled(r, 10.5, mix(c.off, c.accent, t));
    ui.painter().circle_filled(pos2(r.left() + 10.5 + 17.0 * t, r.center().y), 8.0, Color32::WHITE);
    res
}

pub fn segmented(ui: &mut Ui, val: &mut String, opts: &[(&str, &str)]) {
    let c = pal();
    let fonts: Vec<f32> = opts.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), semi(11.0), c.text).size().x).collect();
    // Every option is as wide as the longest one, as in the original.
    let each = fonts.iter().fold(48.0_f32, |a, b| a.max(b + 17.0));
    let w = vec![each; opts.len()];
    let (r, _) = ui.allocate_exact_size(vec2(w.iter().sum::<f32>() + 4.0, 25.0), Sense::hover());
    ui.painter().rect_filled(r, 6.0, c.seg);
    let mut x = r.left() + 2.0;
    for ((k, l), w) in opts.iter().zip(w) {
        let q = Rect::from_min_size(pos2(x, r.top() + 2.0), vec2(w, 21.0));
        x += w;
        let res = ui.touch(q, ui.id().with(("seg", r.min.x as i32, r.min.y as i32, k)), Sense::click());
        let on = val == k;
        if on {
            ui.painter().rect(q, CornerRadius::same(6), c.seg_on, Stroke::new(1.0_f32, mix(c.seg_on, c.text, 0.1)), StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_center_size(q.center_bottom() - vec2(0.0, 1.5), vec2(20.0, 2.0)), 1.0, c.accent);
        } else if res.hovered() {
            ui.painter().rect_filled(q, 6.0, alpha(c.seg_on, 0.35));
        }
        ui.painter().text(q.center() - vec2(0.0, 0.5), Align2::CENTER_CENTER, l, if on { semi(11.0) } else { reg(11.0) }, if on { c.text } else { c.sub });
        if res.clicked() {
            *val = k.to_string();
        }
    }
}

pub fn stepper(ui: &mut Ui, v: &mut u32, min: u32, max: u32, step: u32, unit: &str) {
    let c = pal();
    let (r, _) = ui.allocate_exact_size(vec2(if unit.is_empty() { 90.0 } else { 92.0 }, 28.0), Sense::hover());
    ui.painter().rect(r, 6.0, c.seg, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    for (i, g) in ["−", "+"].iter().enumerate() {
        let q = Rect::from_min_size(pos2(if i == 0 { r.left() + 3.0 } else { r.right() - 25.0 }, r.top() + 3.0), vec2(22.0, 22.0));
        let can = if i == 0 { *v > min } else { *v < max };
        let res = ui.touch(q, ui.id().with(("st", r.min.y as i32, i)), Sense::click());
        ui.painter().rect_filled(q, 6.0, if res.hovered() && can { c.seg_on } else { c.raised });
        ui.painter().text(q.center() - vec2(0.0, 0.5), Align2::CENTER_CENTER, g, semi(12.0), if can { c.text } else { c.off });
        if res.clicked() && can {
            *v = if i == 0 { v.saturating_sub(step).max(min) } else { (*v + step).min(max) };
        }
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{v}{unit}"), semi(11.0), c.text);
}

/// Title and value above, a slider below: the tall row used for sizes and times.
#[allow(clippy::too_many_arguments)]
pub fn slider(ui: &mut Ui, tile: Tile, title: &str, info: &str, v: &mut u32, min: u32, max: u32, step: u32, unit: &str) {
    let r = {
        let y = ui.cursor().top();
        let val = *v;
        row_tall(ui, tile, title, info, &format!("{val} {unit}"));
        Rect::from_min_max(pos2(ui.min_rect().left() + 32.0, y), pos2(ui.min_rect().right(), ui.cursor().top()))
    };
    let c = pal();
    let t = Rect::from_min_max(pos2(r.left(), r.bottom() - 15.0), pos2(r.right(), r.bottom() - 11.0));
    let res = ui.touch(t.expand2(vec2(2.0, 7.0)), ui.id().with(("sl", title)), Sense::click_and_drag());
    if let Some(p) = res.interact_pointer_pos() {
        let k = ((p.x - t.left()) / t.width()).clamp(0.0, 1.0);
        let n = min + ((k * (max - min) as f32) / step as f32).round() as u32 * step;
        *v = n.min(max);
    }
    let k = (*v - min.min(*v)) as f32 / (max - min) as f32;
    ui.painter().rect_filled(t, 2.0, c.off);
    ui.painter().rect_filled(Rect::from_min_size(t.min, vec2(t.width() * k, 4.0)), 2.0, c.accent);
    ui.painter().circle(pos2(t.left() + t.width() * k, t.center().y), if res.hovered() || res.dragged() { 6.5 } else { 5.8 }, Color32::WHITE, Stroke::new(1.0_f32, Color32::from_black_alpha(40)));
}
fn row_tall(ui: &mut Ui, tile: Tile, title: &str, info: &str, value: &str) {
    divider(ui);
    let c = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 45.6), Sense::hover());
    let t = Rect::from_center_size(pos2(r.left() + 10.5, r.center().y), Vec2::splat(24.0));
    ui.painter().rect_filled(t, 6.0, theme::hex(tile.0));
    icon(ui.painter(), t.center(), tile.1, 12.0, Color32::WHITE);
    let y = r.top() + 14.0;
    let w = theme::text(ui.painter(), pos2(r.left() + 32.0, y), Align2::LEFT_CENTER, title, reg(12.0), c.text, 400.0);
    if !info.is_empty() {
        let q = Rect::from_center_size(pos2(r.left() + 47.0 + w, y), Vec2::splat(15.0));
        let res = ui.touch(q, ui.id().with(("i", title)), Sense::hover());
        ui.painter().circle(q.center(), 7.5, c.raised, Stroke::new(1.0_f32, mix(c.border, c.text, 0.12)));
        ui.painter().text(q.center(), Align2::CENTER_CENTER, "i", reg(10.0), c.sub);
        res.on_hover_ui(|ui| {
            ui.set_max_width(260.0);
            ui.label(egui::RichText::new(info).font(reg(12.0)));
        });
    }
    let g = ui.painter().layout_no_wrap(value.into(), semi(11.0), c.text);
    let p = Rect::from_min_size(pos2(r.right() - g.size().x - 14.0, y - 9.5), g.size() + vec2(14.0, 5.0));
    ui.painter().rect_filled(p, 6.0, c.seg);
    ui.painter().galley(p.center() - g.size() / 2.0, g, c.text);
}

pub fn combo(ui: &mut Ui, id: &str, val: &mut String, opts: &[(String, String)]) {
    let c = pal();
    let now = opts.iter().find(|o| o.0 == *val).map(|o| o.1.clone()).unwrap_or_else(|| val.clone());
    let g = ui.painter().layout_no_wrap(now.chars().take(30).collect(), semi(11.0), c.text);
    let (r, res) = ui.allocate_exact_size(vec2((g.size().x + 42.0).max(96.0), 26.0), Sense::click());
    ui.painter().rect(r, 6.0, if res.hovered() { c.raised } else { c.seg }, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    ui.painter().galley(pos2(r.left() + 11.0, r.center().y - g.size().y / 2.0), g, c.text);
    icon(ui.painter(), pos2(r.right() - 14.0, r.center().y), ic::DOWN, 8.5, c.sub);
    let pid = ui.make_persistent_id(("combo", id));
    if res.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    egui::popup_below_widget(ui, pid, &res, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(r.width().max(170.0));
        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            for (k, l) in opts {
                let (q, res) = ui.allocate_exact_size(vec2(ui.available_width().max(170.0), 27.0), Sense::click());
                if res.hovered() || k == val {
                    ui.painter().rect_filled(q, 6.0, c.raised);
                }
                theme::text(ui.painter(), q.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, l, reg(12.0), c.text, q.width() - 30.0);
                if k == val {
                    icon(ui.painter(), q.right_center() - vec2(12.0, 0.0), ic::CHECK, 10.0, c.text);
                }
                if res.clicked() {
                    *val = k.clone();
                }
            }
        });
    });
}

pub fn button(ui: &mut Ui, glyph: &str, label: &str, w: f32) -> Response {
    let c = pal();
    let (r, res) = ui.allocate_exact_size(vec2(w, 27.0), Sense::click());
    ui.painter().rect(r, 6.0, if res.hovered() { mix(c.raised, c.text, 0.08) } else { mix(c.raised, c.text, 0.03) }, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    let g = ui.painter().layout_no_wrap(label.into(), semi(11.0), c.text);
    let iw = if glyph.is_empty() { 0.0 } else { 20.0 };
    let x = r.center().x - (g.size().x + iw) / 2.0;
    if !glyph.is_empty() {
        icon(ui.painter(), pos2(x + 6.0, r.center().y), glyph, 12.0, c.text);
    }
    ui.painter().galley(pos2(x + iw, r.center().y - g.size().y / 2.0), g, c.text);
    res
}

pub fn field(ui: &mut Ui, v: &mut String, hint: &str, w: f32) -> Response {
    let c = pal();
    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    ui.painter().rect(r, 6.0, c.seg, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    let e = egui::TextEdit::singleline(v).frame(false).font(reg(12.0)).text_color(c.text).hint_text(egui::RichText::new(hint).color(c.sub)).margin(Vec2::ZERO).vertical_align(egui::Align::Center);
    ui.put(r.shrink2(vec2(9.0, 2.0)), e)
}

pub fn pill(ui: &mut Ui, label: &str, fill: Color32, fg: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(label.into(), semi(11.0), fg);
    let (r, res) = ui.allocate_exact_size(g.size() + vec2(18.0, 7.0), Sense::click());
    ui.painter().rect_filled(r, r.height() / 2.0, if fg == Color32::WHITE { theme::readable(fill) } else { fill });
    ui.painter().galley(r.center() - g.size() / 2.0, g, fg);
    res
}

/// A plain divider, for parts that are not rows.
pub fn line(ui: &mut Ui) {
    divider(ui);
}
/// The round "i" with a tip.
pub fn info(ui: &mut Ui, at: egui::Pos2, id: &str, text: &str) {
    if text.is_empty() {
        return;
    }
    let c = pal();
    let q = Rect::from_center_size(at, Vec2::splat(15.0));
    let res = ui.touch(q, ui.id().with(("i", id)), Sense::hover());
    ui.painter().circle(q.center(), 7.5, c.raised, Stroke::new(1.0_f32, mix(c.border, c.text, 0.12)));
    ui.painter().text(q.center(), Align2::CENTER_CENTER, "i", reg(10.0), c.sub);
    res.on_hover_ui(|ui| {
        ui.set_max_width(260.0);
        ui.label(egui::RichText::new(text).font(reg(12.0)));
    });
}

/// Every place that hears the mouse goes through here. egui stops the whole app when the
/// rectangle holds something that is no number (0.9.0 did, on 29 December 2026), and it
/// does so wherever the pointer is. Such a place hears nothing for that picture, and the
/// line of code it came from is written down once.
pub trait Touch {
    #[track_caller]
    fn touch(&self, r: Rect, id: Id, sense: Sense) -> egui::Response;
}
impl Touch for Ui {
    #[track_caller]
    fn touch(&self, r: Rect, id: Id, sense: Sense) -> egui::Response {
        if !r.any_nan() {
            return self.interact(r, id, sense);
        }
        static TOLD: std::sync::Once = std::sync::Once::new();
        let _at = std::panic::Location::caller();
        TOLD.call_once(|| {
            #[cfg(not(test))]
            let _ = std::fs::write(crate::config::Config::dir().join("last-odd-place.txt"), format!("{_at} {r:?}"));
        });
        self.interact(Rect::from_min_size(egui::pos2(-9e6, -9e6), egui::Vec2::ZERO), id, sense)
    }
}

#[cfg(test)]
mod touch_tests {
    use super::*;
    use egui::{pos2, vec2};

    /// Two pictures with the pointer far from a place whose rectangle is `r`.
    fn pictures(r: Rect, guarded: bool) {
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
                events: vec![egui::Event::PointerMoved(pos2(700.0, 500.0))],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (id, s) = (Id::new("odd"), Sense::click_and_drag());
                    let _ = if guarded { ui.touch(r, id, s) } else { ui.interact(r, id, s) };
                });
            });
        }
    }
    fn odd() -> Rect {
        Rect::from_min_max(pos2(f32::NAN, 10.0), pos2(f32::NAN, 550.0))
    }

    #[test]
    #[should_panic(expected = "called `Option::unwrap()` on a `None` value")]
    fn egui_alone_stops_on_a_place_that_is_no_number() {
        pictures(odd(), false);
    }
    #[test]
    fn a_place_that_is_no_number_hears_nothing() {
        pictures(odd(), true);
    }
}
