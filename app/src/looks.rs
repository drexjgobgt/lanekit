//! Looks: wallpaper, panel colour and accent that belong together, in one click. What was there
//! before the first one is kept, and comes back with one click too.

use crate::config::Config;
use crate::theme::{self, tr};
use crate::wallpaper::{self, Item};
use crate::wm::{self, Action};
use crate::{platform as p, shared};
use egui::{pos2, vec2, CornerRadius, Painter, Rect, Stroke, StrokeKind};
use serde::{Deserialize, Serialize};

pub struct Look {
    pub id: &'static str,
    name: (&'static str, &'static str),
    /// the colour of the panels, and of what is lit
    pub base: u32,
    pub accent: u32,
    /// paintings: on the desktop, and in the photo widget
    pub wall: usize,
    pub photo: usize,
}
pub const ALL: [Look; 6] = [
    Look { id: "senja", name: ("Senja", "Dusk"), base: 0x3A1620, accent: 0xFF8F7A, wall: 5, photo: 13 },
    Look { id: "danau", name: ("Danau", "Lake"), base: 0x0E2226, accent: 0xF0B84A, wall: 13, photo: 12 },
    Look { id: "malam", name: ("Malam", "Night"), base: 0x0B1626, accent: 0x8FB8FF, wall: 9, photo: 19 },
    Look { id: "lentera", name: ("Lentera", "Lantern"), base: 0x0F2A2A, accent: 0xFFAB45, wall: 6, photo: 12 },
    Look { id: "gugur", name: ("Musim gugur", "Autumn"), base: 0x1D2A14, accent: 0xF2D13C, wall: 8, photo: 13 },
    Look { id: "pelabuhan", name: ("Pelabuhan", "Harbour"), base: 0x0B2B3A, accent: 0xFF9A5C, wall: 4, photo: 13 },
];
pub fn find(id: &str) -> Option<&'static Look> {
    ALL.iter().find(|l| l.id == id)
}
impl Look {
    pub fn name(&self) -> &'static str {
        tr(self.name.0, self.name.1)
    }
}

/// How it was before the first look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    theme: String,
    color_mode: String,
    accent_source: String,
    current_wallpaper: String,
    live_video: String,
    /// the file that was on the desktop
    wall: String,
    /// the look brought the widgets
    widgets: bool,
}

/// The settings with this look in them. The wallpaper is a second step: `hang`.
pub fn wear(c: &mut Config, l: &Look, wall: String) {
    if c.look_before.is_none() {
        let widgets = c.widgets.is_empty();
        c.look_before = Some(Before { theme: c.theme.clone(), color_mode: c.color_mode.clone(), accent_source: c.accent_source.clone(), current_wallpaper: c.current_wallpaper.clone(), live_video: c.live_video.clone(), wall, widgets });
        if widgets {
            crate::desk::ALL.iter().for_each(|w| crate::desk::turn_on(c, w));
        }
    }
    (c.look, c.theme) = (l.id.into(), l.id.into());
    (c.color_mode, c.accent_source) = ("dark".into(), "theme".into());
}
pub fn hang(l: &'static Look) {
    if let Some(i) = wallpaper::library().iter().position(|x| *x == Item::Art(l.wall)) {
        wm::send(Action::WallSet(i));
    }
}
/// Everything as it was. Returns what has to go back on the desktop.
pub fn undress(c: &mut Config) -> Option<Before> {
    let b = c.look_before.take()?;
    c.look.clear();
    (c.theme, c.color_mode, c.accent_source) = (b.theme.clone(), b.color_mode.clone(), b.accent_source.clone());
    if b.widgets {
        c.widgets.clear();
    }
    Some(b)
}
pub fn hang_back(b: Before) {
    std::thread::spawn(move || {
        if !b.live_video.is_empty() {
            return wallpaper::own(b.live_video.into());
        }
        // one of ours is painted for this hour, any other is the file it was
        match wallpaper::library().iter().position(|x| x.key() == b.current_wallpaper && !matches!(x, Item::File(_))) {
            Some(i) => wm::send(Action::WallSet(i)),
            None if !b.wall.is_empty() => {
                let mut c = shared::get().cfg.clone();
                c.current_wallpaper = b.current_wallpaper;
                shared::apply(&c);
                p::set_desktop_wallpaper(&b.wall);
                wallpaper::forget();
            }
            None => {}
        }
    });
}
/// From the panel, and `--cmd look <id>`. Any other word takes it off again.
pub fn choose(id: &str) {
    let mut c = shared::get().cfg.clone();
    match find(id) {
        Some(l) => {
            wear(&mut c, l, p::desktop_wallpaper());
            shared::apply(&c);
            hang(l);
        }
        None => {
            let b = undress(&mut c);
            shared::apply(&c);
            b.into_iter().for_each(hang_back);
        }
    }
}

/// A small desktop in that look.
pub fn card(ctx: &egui::Context, pa: &Painter, r: Rect, l: &Look, round: u8) {
    let base = theme::hex(l.base);
    match wallpaper::thumb(ctx, &Item::Art(l.wall), 480) {
        Some(t) => theme::image(pa, r, t.id(), round as f32, egui::Color32::WHITE, theme::cover_uv(t.size_vec2(), r)),
        None => { pa.rect_filled(r, CornerRadius::same(round), theme::mix(base, theme::hex(l.accent), 0.2)); }
    }
    let k = r.width() / 277.0;
    let on = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(r.min + vec2(x, y) * k, vec2(w, h) * k);
    let high = r.height() / k;
    for q in [on(10.0, 12.0, 52.0, 26.0), on(10.0, 44.0, 52.0, 40.0), on(90.0, high - 26.0, 96.0, 17.0)] {
        pa.rect_filled(q, 5.0 * k, theme::alpha(base, 0.82));
    }
    pa.rect_filled(on(15.0, 48.0, 28.0, 4.0), 2.0 * k, theme::hex(l.accent));
    pa.rect_filled(on(15.0, 56.0, 40.0, 3.0), 1.5 * k, theme::alpha(egui::Color32::WHITE, 0.5));
    pa.circle_filled(pos2(r.right() - 21.0 * k, r.top() + 21.0 * k), 9.0 * k, theme::hex(l.accent));
    pa.rect_stroke(r, CornerRadius::same(round), Stroke::new(1.0_f32, theme::alpha(egui::Color32::WHITE, 0.14)), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_click_there_and_one_click_back() {
        let was = Config { theme: "sage".into(), color_mode: "light".into(), accent_source: "system".into(), current_wallpaper: "Bara".into(), ..Default::default() };
        let mut c = was.clone();
        for l in &ALL {
            wear(&mut c, l, "C:\\mine.jpg".into());
            assert_eq!((c.look.as_str(), c.theme.as_str(), c.widgets.len()), (l.id, l.id, crate::desk::ALL.len()));
            assert!(theme::preset(l.id).4 == l.base && theme::preset(l.id).5 == l.accent);
        }
        let b = undress(&mut c).unwrap();
        assert_eq!((b.wall.as_str(), b.current_wallpaper.as_str()), ("C:\\mine.jpg", "Bara"), "the first one, not the last look");
        c.widget_places.clear();
        assert_eq!(c, was);
        assert!(undress(&mut c).is_none());
        // widgets the user had already stay
        let mut c = Config { widgets: vec!["clock".into()], ..Default::default() };
        wear(&mut c, &ALL[0], String::new());
        undress(&mut c);
        assert_eq!(c.widgets, ["clock"]);
    }
}
