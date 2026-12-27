//! The Notch: a status capsule at the top edge that grows into the Control Center.

use crate::config::Config;
use crate::shared::{self, Hud, Stats};
use crate::sys::{self, Media};
use crate::motion::{self, Spring};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr};
use crate::wm::{self, Action};
use crate::{fx, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Painter, Rect, Sense, Stroke, Vec2};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Duration;

/// Sizes measured on the original at 125 % (495 x 40 pixels, panel 891 x 478).
pub const W: f32 = 396.0;
pub const H: f32 = 32.0;
/// The Control Center hangs under the Notch; notifications open beside it.
const TALL: f32 = 382.0;
const SIDE: f32 = 316.0;
const MUSIC: f32 = 136.0;
const GAP: f32 = 11.0;
pub const WINDOW: Vec2 = vec2(2.0 * (W / 2.0 + SIDE + 16.0), 622.0);

/// Draw the status line inside `r` (also used by the previews in Settings).
pub fn status(pa: &Painter, r: Rect, k: f32, cfg: &Config, st: &Stats, media: Option<&Media>, art: Option<egui::TextureId>, clock: &str, bt: bool, fg: Color32) {
    let y = r.center().y - 0.5 * k;
    let f = semi(11.5 * k);
    let left = r.left() + 14.0 * k;
    let song = media.filter(|m| m.playing && cfg.show_music);
    // a song takes the place of the clock
    if cfg.show_clock && song.is_none() {
        theme::text(pa, pos2(left, y), Align2::LEFT_CENTER, clock, f.clone(), fg, 220.0 * k);
    }
    let mut x = r.right() - 14.0 * k;
    let mut put = |glyph: Option<(&str, Color32)>, text: &str| {
        if !text.is_empty() {
            x -= theme::text(pa, pos2(x, y), Align2::RIGHT_CENTER, text, f.clone(), fg, 60.0 * k) + 4.0 * k;
        }
        if let Some((g, c)) = glyph {
            theme::icon(pa, pos2(x - 6.5 * k, y), g, 12.5 * k, c);
            x -= 13.0 * k + 9.0 * k;
        }
    };
    if let (true, Some((v, plugged))) = (cfg.show_battery, st.battery) {
        put(None, &format!("{v}%"));
        x -= 1.0 * k;
        let b = Rect::from_min_size(pos2(x - 22.0 * k, y - 5.0 * k), vec2(20.0, 10.0) * k);
        let c = if !plugged && (v as u32) < cfg.low_battery_threshold { theme::RED } else { theme::GREEN };
        pa.rect_stroke(b, 3.0 * k, Stroke::new(1.0 * k, alpha(fg, 0.55)), egui::StrokeKind::Inside);
        pa.rect_filled(Rect::from_min_size(b.min + vec2(2.0, 2.0) * k, vec2(16.0 * v as f32 / 100.0, 6.0) * k), 1.5 * k, c);
        pa.rect_filled(Rect::from_min_size(b.right_center() + vec2(0.6, -1.8) * k, vec2(1.6, 3.6) * k), 0.8 * k, alpha(fg, 0.55));
        if plugged {
            theme::icon(pa, b.center(), ic::BOLT, 8.0 * k, fg);
        }
        x = b.left() - 9.0 * k;
    }
    let mut put = |glyph: &str, text: &str, c: Color32| {
        if !text.is_empty() {
            x -= theme::text(pa, pos2(x, y), Align2::RIGHT_CENTER, text, f.clone(), fg, 60.0 * k) + 4.0 * k;
        }
        theme::icon(pa, pos2(x - 6.5 * k, y), glyph, 12.5 * k, c);
        x -= 22.0 * k;
    };
    if cfg.show_ram {
        put(ic::RAM, &format!("{}%", st.ram), alpha(fg, 0.85));
    }
    if cfg.show_cpu {
        put(ic::CPU, &format!("{}%", st.cpu), alpha(fg, 0.85));
    }
    if cfg.show_network {
        put(if st.online { ic::WIFI } else { ic::NO_WIFI }, "", fg);
        if bt {
            put(ic::BLUETOOTH, "", theme::hex(0x4DA3FF));
        }
    }
    if let Some(m) = song {
        let mut at = r.left() + 11.0 * k;
        if let Some(t) = art {
            theme::image(pa, Rect::from_min_size(pos2(at, y - 7.5 * k), Vec2::splat(16.0 * k)), t, 4.0 * k, Color32::WHITE, theme::UV);
            at += 22.0 * k;
        }
        bars(pa, pos2(at, y + 0.5), 0.8 * k, m.accent, None);
        at += 17.0 * k;
        theme::text(pa, pos2(at, y), Align2::LEFT_CENTER, &m.title, f.clone(), fg, x - at - 8.0 * k);
    }
}

/// Four little level bars. They only move while the Control Center is open.
fn bars(pa: &Painter, at: egui::Pos2, k: f32, c: Color32, time: Option<f64>) {
    for i in 0..4 {
        let h = match time {
            Some(t) => 5.0 + 6.0 * ((t * (5.0 + i as f64 * 1.3) + i as f64 * 2.1).sin().abs() as f32),
            None => [7.0, 11.0, 8.0, 10.0][i],
        } * k;
        pa.rect_filled(Rect::from_min_size(pos2(at.x + i as f32 * 4.0 * k, at.y - h / 2.0), vec2(2.0 * k, h)), k, c);
    }
}

/// The cover of the current song as a texture.
fn cover(ctx: &egui::Context, m: Option<&Media>) -> Option<egui::TextureId> {
    static TEX: Mutex<Option<(usize, egui::TextureHandle)>> = Mutex::new(None);
    let art = m?.art.clone()?;
    let key = std::sync::Arc::as_ptr(&art) as usize;
    let mut g = TEX.lock().unwrap();
    if g.as_ref().is_none_or(|t| t.0 != key) {
        *g = Some((key, ctx.load_texture("cover", art, egui::TextureOptions::LINEAR)));
    }
    g.as_ref().map(|t| t.1.id())
}

/// The black capsule with its outward curves.
pub fn capsule(pa: &Painter, r: Rect, radius: f32, fill: Color32) {
    pa.rect_filled(r, CornerRadius { nw: 0, ne: 0, sw: radius as u8, se: radius as u8 }, fill);
    let f = (radius * 0.9).min(12.0);
    theme::flare(pa, r.left_top() + vec2(0.3, 0.0), f, -1.0, fill);
    theme::flare(pa, r.right_top() - vec2(0.3, 0.0), f, 1.0, fill);
}

#[derive(Clone, Default)]
struct Anim {
    shown: Spring,
    open: Spring,
    side: Spring,
    last: f64,
    pass: Option<bool>,
}
static AN: Mutex<Option<Anim>> = Mutex::new(None);

pub fn clock() -> String {
    let n = chrono::Local::now();
    if tr("a", "b") == "b" {
        return n.format("%a %-d %b  %-I:%M %p").to_string();
    }
    use chrono::{Datelike, Timelike};
    let d = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"][n.weekday().num_days_from_monday() as usize];
    let m = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"][n.month0() as usize];
    format!("{d} {} {m}  {:02}.{:02}", n.day(), n.hour(), n.minute())
}

pub fn paint(ctx: &egui::Context, demo: bool) {
    let (cfg, st, media, hud, show, panel, desk, bt, low, shelf, side) = {
        let s = shared::get();
        (s.cfg.clone(), s.stats.clone(), s.media.clone(), s.hud.clone(), s.notch.show, s.panel, s.desktops, s.radios.bluetooth == Some(true), s.low_battery(), s.shelf.clone(), s.notes_page && s.cfg.notifications)
    };
    let art = cover(ctx, media.as_ref());
    let mut g = AN.lock().unwrap();
    let an = g.get_or_insert_with(Anim::default);
    let now = ctx.input(|i| i.time);
    let dt = motion::step(&mut an.last, now);
    let m = cfg.motion();
    let goals = [show, panel, side].map(|b| b as u8 as f32);
    for ((s, g), t) in [&mut an.shown, &mut an.open, &mut an.side].into_iter().zip(goals).zip([0.28, 0.30, 0.26]) {
        if demo { *s = Spring::at(g) } else { s.to(g, t * m, 1.0, dt) }
    }
    if demo {
        an.shown = Spring::at(1.0);
    }
    let o = an.open.x.clamp(0.0, 1.0);
    let c = pal();
    let scr = ctx.screen_rect();
    let full = cfg.notch_layout == "full_width_bar";
    let up = (1.0 - an.shown.x) * (H + 4.0);
    let mut cx = scr.center().x;
    if !full {
        cx = match cfg.notch_position.as_str() {
            "top_left" => scr.left() + W / 2.0 + 18.0,
            "top_right" => scr.right() - W / 2.0 - 18.0,
            _ => cx,
        };
    }
    let mut rest = Rect::from_min_size(pos2(cx - W / 2.0, scr.top()), vec2(W, H));
    if full {
        rest = Rect::from_min_size(scr.min, vec2(scr.width(), H));
    }
    // the notification side grows to the left, or to the right when the Notch sits in the left corner
    let wide = SIDE * an.side.x.clamp(0.0, 1.0) * o;
    let flip = cfg.notch_position == "top_left" && !full;
    let main = Rect::from_min_size(pos2(cx - W / 2.0, scr.top() - up), vec2(W, H + (TALL - H) * o));
    let r = if flip { Rect::from_min_max(main.min, main.max + vec2(wide, 0.0)) } else { Rect::from_min_max(main.min - vec2(wide, 0.0), main.max) };
    let mut hot = r.union(rest);
    let radius = match cfg.corner_style.as_str() { "pill" => 16.0, "square" => 4.0, _ => 13.0 } + 7.0 * o;
    // the bar can follow the theme, the wallpaper, or stay solid
    let solid = if cfg.notch_backdrop == "solid" { c.shell } else { alpha(c.shell, 0.86) };
    let fg = c.text;
    let mut acts: Vec<Box<dyn FnOnce() + Send>> = vec![];
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let pa = ui.painter().clone();
        if an.shown.x <= 0.001 {
            return;
        }
        let backdrop = |r: Rect, rad: f32| {
            if cfg.notch_backdrop != "solid" {
                if let Some(t) = crate::wallpaper::current(ctx) {
                    let q = (r.left() - scr.left()) / scr.width() * 0.25 + 0.36;
                    // "frosted" samples a tiny strip, which the GPU smears into a soft blur
                    let h = if cfg.notch_backdrop == "frosted" { 0.004 } else { r.height() / 860.0 };
                    let uv = Rect::from_min_size(pos2(q, 0.0), vec2(r.width() / 1536.0, h));
                    pa.add(egui::epaint::RectShape::filled(r, CornerRadius { nw: 0, ne: 0, sw: rad as u8, se: rad as u8 }, Color32::WHITE).with_texture(t.id(), uv));
                }
                pa.rect_filled(r, CornerRadius { nw: 0, ne: 0, sw: rad as u8, se: rad as u8 }, alpha(c.shell, if cfg.notch_backdrop == "frosted" { 0.62 } else { 0.42 }));
            } else {
                capsule(&pa, r, rad, solid);
            }
        };
        if full && o < 0.999 {
            pa.rect_filled(Rect::from_min_size(pos2(scr.left(), scr.top() - up), vec2(scr.width(), H)), 0.0, c.shell);
        }
        if !full || o > 0.0 {
            backdrop(r, radius);
        }
        let line = Rect::from_min_size(if full { pos2(scr.left() + 6.0, scr.top() - up) } else { main.left_top() }, vec2(if full { scr.width() - 12.0 } else { W }, H));
        if full || o < 0.35 {
        match hud.filter(|_| o < 0.05) {
            Some((h, _)) => {
                let y = line.center().y;
                match h {
                    Hud::Badge(t) => { theme::text(&pa, pos2(cx, y), Align2::CENTER_CENTER, &t, semi(12.0), fg, W - 40.0); }
                    Hud::Desktop(i, n) => {
                        // one numbered dot per desktop, the current one lit; the numbers on the right stay
                        for k in 0..n {
                            let q = pos2(line.left() + 20.0 + k as f32 * 24.0, y);
                            let on = k == i;
                            pa.circle_filled(q, 10.0, if on { c.fill } else { c.shell_card });
                            pa.text(q, Align2::CENTER_CENTER, format!("{}", k + 1), semi(11.0), if on { Color32::WHITE } else { alpha(fg, 0.75) });
                        }
                        status(&pa, line, 1.0, &Config { show_clock: false, show_music: false, ..cfg.clone() }, &st, None, None, "", bt, fg);
                    }
                    Hud::Volume(v, m) => {
                        theme::icon(&pa, pos2(cx - 150.0, y), if m || v == 0 { ic::MUTE } else { ic::VOLUME }, 14.0, fg);
                        let b = Rect::from_min_size(pos2(cx - 130.0, y - 2.5), vec2(240.0, 5.0));
                        pa.rect_filled(b, 2.5, alpha(fg, 0.2));
                        pa.rect_filled(Rect::from_min_size(b.min, vec2(b.width() * if m { 0.0 } else { v as f32 / 100.0 }, 5.0)), 2.5, fg);
                        pa.text(pos2(cx + 152.0, y), Align2::RIGHT_CENTER, format!("{v}%"), semi(12.0), fg);
                    }
                }
            }
            None => {
                status(&pa, line, 1.0, &cfg, &st, media.as_ref(), art, &clock(), bt, fg);
                if cfg.notifications && shared::get().unseen {
                    pa.circle_filled(pos2(line.left() + 7.0, line.center().y), 2.6, theme::RED);
                }
                if cfg.show_badge && !full && desk.1 > 1 && o < 0.3 {
                    let w = 14.0;
                    let x0 = cx - desk.1 as f32 * w / 2.0;
                    for k in 0..desk.1 {
                        let q = Rect::from_min_size(pos2(x0 + k as f32 * w + 2.0, line.bottom() - 4.0), vec2(w - 4.0, 1.6));
                        pa.rect_filled(q, 0.8, if k == desk.0 { c.accent.lerp_to_gamma(fg, 0.2) } else { alpha(fg, 0.16) });
                    }
                }
            }
        }
        }
        if low && o < 0.05 {
            pa.rect_filled(Rect::from_min_size(line.left_bottom() + vec2(12.0, -2.0), vec2(line.width() - 24.0, 2.0)), 1.0, theme::RED);
        }
        if o > 0.35 && (panel || demo) {
            let f = ((o - 0.35) / 0.65).clamp(0.0, 1.0);
            let clip = pa.with_clip_rect(r);
            ui.set_clip_rect(r);
            let on = Panel { ctx, a: f, cfg: &cfg, shelf: &shelf, st: &st };
            let body = Rect::from_min_size(main.min, vec2(W, TALL));
            on.control(ui, &clip, body, side, &mut acts);
            if an.side.x > 0.6 && side {
                let x = if flip { body.right() } else { body.left() - SIDE };
                on.notes(ui, &clip, Rect::from_min_size(pos2(x, body.top()), vec2(SIDE, TALL)), &mut acts);
                clip.vline(if flip { body.right() } else { body.left() }, (body.top() + 15.0)..=(body.bottom() - 14.0), Stroke::new(1.0_f32, alpha(c.border, f)));
            }
            // cards under the panel: the song, and files waiting on the shelf
            ui.set_clip_rect(scr);
            let mut y = main.bottom() + GAP;
            if let (Some(m), true) = (&media, cfg.show_music) {
                let q = Rect::from_min_size(pos2(main.left(), y), vec2(W, MUSIC));
                backdrop_card(&pa, q, alpha(c.shell, f));
                on.music(ui, &pa, q, m, art, &mut acts);
                hot = hot.union(q);
                y += MUSIC + GAP;
            }
            if cfg.file_shelf && !shelf.is_empty() {
                let q = Rect::from_min_size(pos2(main.left(), y), vec2(W, 64.0));
                backdrop_card(&pa, q, alpha(c.shell, f));
                on.files(ui, &pa, q);
                hot = hot.union(q);
            }
        }
        if !demo && an.shown.x > 0.5 && !panel {
            let res = ui.interact(line, Id::new("notch"), Sense::click());
            if res.clicked() {
                acts.push(Box::new(|| crate::pulse::open_panel(false)));
            }
            if res.secondary_clicked() {
                acts.push(Box::new(|| wm::send(Action::Settings)));
            }
        }
        // files dropped on the Notch wait on the shelf
        let drops: Vec<_> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if cfg.file_shelf && !drops.is_empty() {
            let mut s = shared::get();
            for d in drops {
                if !s.shelf.contains(&d) {
                    s.shelf.push(d);
                }
            }
            s.panel = true;
            s.panel_at = std::time::Instant::now();
        }
    });
    for a in acts {
        std::thread::spawn(a);
    }
    if demo {
        return;
    }
    let ppp = ctx.pixels_per_point();
    let off = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
    let px = |r: Rect| { let r = r.translate(off); p::Rect { l: (r.left() * ppp) as i32, t: (r.top() * ppp) as i32, r: (r.right() * ppp) as i32, b: (r.bottom() * ppp) as i32 } };
    let hover = {
        let mut s = shared::get();
        s.notch.rest = px(rest);
        s.notch.live = px(hot);
        s.notch.hover
    };
    let dropping = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let pass = !(hover || dropping || cfg.file_shelf && show && p::key_down(1)) || an.shown.x < 0.3;
    let hwnd = fx::NOTCH.load(Ordering::Relaxed);
    if hwnd != 0 && an.pass != Some(pass) {
        an.pass = Some(pass);
        p::click_through(hwnd, pass);
    }
    if !an.shown.still(goals[0]) || !an.open.still(goals[1]) || !an.side.still(goals[2]) {
        ctx.request_repaint();
    } else if panel {
        ctx.request_repaint_after(Duration::from_millis(400));
    }
    drop(g);
    if fx::NOTCH.load(Ordering::Relaxed) == 0 {
        crate::adopt("LaneKit Notch", &fx::NOTCH, true, &cfg);
        if let Some(a) = AN.lock().unwrap().as_mut() {
            a.pass = None;
        }
        ctx.request_repaint();
    }
}

fn backdrop_card(pa: &Painter, r: Rect, fill: Color32) {
    pa.rect_filled(r, CornerRadius::same(18), fill);
}

type Acts = Vec<Box<dyn FnOnce() + Send>>;

/// Everything the open Control Center needs to draw itself.
struct Panel<'a> {
    ctx: &'a egui::Context,
    a: f32,
    cfg: &'a Config,
    shelf: &'a [std::path::PathBuf],
    st: &'a Stats,
}

impl Panel<'_> {
    fn card(&self, pa: &Painter, r: Rect, radius: u8, lit: bool, over: bool) {
        let c = pal();
        pa.rect_filled(r, CornerRadius::same(radius), alpha(if lit { c.fill } else if over { c.raised } else { c.shell_card }, self.a));
        if !lit {
            pa.rect_stroke(r, CornerRadius::same(radius), Stroke::new(1.0_f32, alpha(c.border, self.a * 0.8)), egui::StrokeKind::Inside);
        }
    }

    /// A round button in the header.
    fn round(&self, ui: &mut egui::Ui, pa: &Painter, at: egui::Pos2, glyph: &str, fill: Option<Color32>, tip: &str) -> bool {
        let c = pal();
        let res = ui.interact(Rect::from_center_size(at, Vec2::splat(30.0)), Id::new(("round", tip)), Sense::click());
        pa.circle(at, 14.0, alpha(fill.unwrap_or(if res.hovered() { c.raised } else { c.shell_card }), self.a), Stroke::new(1.0_f32, alpha(c.border, self.a * 0.8)));
        theme::icon(pa, at, glyph, 13.0, alpha(if fill.is_some() { Color32::WHITE } else { c.text }, self.a));
        res.on_hover_text(tip).clicked()
    }

    /// A slider that fills like a glass.
    fn level(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, glyph: &str, v: &mut u32, id: &str) -> bool {
        let c = pal();
        let res = ui.interact(r, Id::new(id), Sense::click_and_drag());
        let mut ch = false;
        if let Some(q) = res.interact_pointer_pos() {
            let n = ((q.x - r.left()) / r.width() * 100.0).round().clamp(0.0, 100.0) as u32;
            ch = n != *v;
            *v = n;
        }
        pa.rect_filled(r, CornerRadius::same(14), alpha(c.raised, self.a));
        let w = r.width() * *v as f32 / 100.0;
        if *v > 0 {
            // short fills keep the round left end of the track
            pa.with_clip_rect(Rect::from_min_size(r.min, vec2(w.max(10.0), r.height())).intersect(pa.clip_rect())).rect_filled(Rect::from_min_size(r.min, vec2(w.max(27.0), r.height())), CornerRadius::same(14), alpha(c.fill, self.a));
        }
        pa.rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0_f32, alpha(c.border, self.a * 0.8)), egui::StrokeKind::Inside);
        theme::icon(pa, r.left_center() + vec2(20.0, 0.0), glyph, 14.0, alpha(if w > 30.0 { Color32::WHITE } else { c.text }, self.a));
        pa.text(r.right_center() - vec2(15.0, 0.0), Align2::RIGHT_CENTER, format!("{v}"), semi(12.0), alpha(if w > r.width() - 24.0 { Color32::WHITE } else { c.text }, self.a));
        ch
    }

    fn control(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, side: bool, acts: &mut Acts) {
        let c = pal();
        let a = self.a;
        let (mut vol, muted, mut bright, radios, ssid, power) = {
            let s = shared::get();
            (s.volume.0, s.volume.1, s.brightness, s.radios, s.ssid.clone(), s.power)
        };
        let menu = Id::new("power-menu");
        let mut open: u8 = self.ctx.data(|d| d.get_temp(menu)).unwrap_or(0);
        let was = open;
        let (x0, x1) = (r.left() + 14.4, r.right() - 14.4);
        let w = x1 - x0;
        // ---- header
        let y = r.top() + 33.0;
        let now = chrono::Local::now();
        let full = clock();
        let (day, _) = full.split_once("  ").unwrap_or((&full, ""));
        let mut x = x0 + theme::text(pa, pos2(x0, y), Align2::LEFT_CENTER, &now.format("%H:%M").to_string(), semi(12.0), alpha(c.text, a), 60.0) + 8.0;
        x += theme::text(pa, pos2(x, y), Align2::LEFT_CENTER, day, reg(12.0), alpha(c.sub, a), 90.0) + 10.0;
        if let Some((v, plugged)) = self.st.battery {
            let g = if plugged { ic::BOLT } else { ic::BATTERY };
            theme::icon(pa, pos2(x + 6.0, y), g, if plugged { 12.0 } else { 17.0 }, alpha(if !plugged && (v as u32) < self.cfg.low_battery_threshold { theme::RED } else { theme::GREEN }, a));
            theme::text(pa, pos2(x + if plugged { 15.0 } else { 19.0 }, y), Align2::LEFT_CENTER, &format!("{v}%"), semi(12.0), alpha(c.text, a), 50.0);
        }
        let at = |i: f32| pos2(x1 - 14.0 - i * 34.4, y);
        if self.round(ui, pa, at(0.0), ic::POWER, Some(if open > 0 { theme::RED } else { theme::hex(if c.dark { 0x3A1214 } else { 0xC4322A }) }), tr("Daya", "Power")) {
            open = (open == 0) as u8;
        }
        if self.round(ui, pa, at(1.0), ic::GEAR, None, tr("Pengaturan", "Settings")) {
            shared::get().panel = false;
            wm::send(Action::Settings);
        }
        if self.cfg.notifications && self.round(ui, pa, at(2.0), ic::BELL, side.then_some(c.fill), tr("Panel notifikasi", "Notification panel")) {
            show_side(!side, acts);
        }
        // ---- tiles
        let (tw, th) = (179.0, 51.5);
        let gap = w - 2.0 * tw;
        let yes = |b: bool| if b { tr("Nyala", "On") } else { tr("Mati", "Off") };
        let none = tr("Tidak ada", "Not available");
        let tile = |i: usize, g: &str, name: &str, sub: &str, on: bool, enabled: bool| -> bool {
            let q = Rect::from_min_size(pos2(x0 + (i % 2) as f32 * (tw + gap), r.top() + 61.0 + (i / 2) as f32 * 62.2), vec2(tw, th));
            let res = ui.interact(q, Id::new(("cc", i)), Sense::click());
            self.card(pa, q, 15, on, res.hovered() && enabled);
            let k = if enabled { a } else { a * 0.5 };
            pa.circle_filled(q.left_center() + vec2(25.5, 0.0), 15.0, alpha(if on { c.fill.lerp_to_gamma(Color32::WHITE, 0.16) } else { c.raised }, k));
            let (fg, sc) = if on { (Color32::WHITE, Color32::from_white_alpha(232)) } else { (c.text, c.sub) };
            theme::icon(pa, q.left_center() + vec2(25.5, 0.0), g, 14.5, alpha(fg, k));
            theme::text(pa, q.left_center() + vec2(49.5, -8.0), Align2::LEFT_CENTER, name, semi(12.0), alpha(fg, k), tw - 58.0);
            theme::text(pa, q.left_center() + vec2(49.5, 8.5), Align2::LEFT_CENTER, sub, reg(11.0), alpha(sc, k), tw - 58.0);
            res.clicked() && enabled
        };
        let wifi = if radios.wifi == Some(true) && !ssid.is_empty() { ssid.as_str() } else { radios.wifi.map(yes).unwrap_or(none) };
        if tile(0, ic::WIFI, "Wi-Fi", wifi, radios.wifi == Some(true), radios.wifi.is_some()) {
            let on = radios.wifi != Some(true);
            shared::get().radios.wifi = Some(on);
            acts.push(Box::new(move || sys::set_radio(false, on)));
        }
        if tile(1, ic::BLUETOOTH, "Bluetooth", radios.bluetooth.map(yes).unwrap_or(none), radios.bluetooth == Some(true), radios.bluetooth.is_some()) {
            let on = radios.bluetooth != Some(true);
            shared::get().radios.bluetooth = Some(on);
            acts.push(Box::new(move || sys::set_radio(true, on)));
        }
        let game = !self.cfg.shortcuts_enabled;
        if tile(2, ic::GAME, tr("Mode Game", "Game mode"), if game { tr("Pintasan dijeda", "Shortcuts paused") } else { tr("Mati", "Off") }, game, true) {
            change(acts, move |n| n.shortcuts_enabled = game);
        }
        let names = [tr("Hemat", "Saver"), tr("Seimbang", "Balanced"), tr("Performa", "Performance")];
        if tile(3, ic::BOLT, tr("Mode Baterai", "Power mode"), power.map(|p| names[p.min(2) as usize]).unwrap_or(none), power == Some(2), power.is_some()) {
            let n = (power.unwrap_or(1) + 1) % 3;
            acts.push(Box::new(move || {
                sys::set_power_mode(n);
                shared::get().power = sys::power_mode();
                crate::pulse::repaint(crate::NOTCH_ID);
            }));
        }
        // ---- levels
        let y = r.top() + 185.6;
        if self.level(ui, pa, Rect::from_min_size(pos2(x0, y), vec2(w - 46.4, 38.4)), if muted || vol == 0 { ic::MUTE } else { ic::VOLUME }, &mut vol, "vol") {
            shared::get().volume = (vol, false);
            acts.push(Box::new(move || sys::set_volume(vol)));
            self.ctx.request_repaint();
        }
        let small = |ui: &mut egui::Ui, q: Rect, g: &str, tip: &str, lit: bool| {
            let res = ui.interact(q, Id::new(("cb", tip)), Sense::click());
            self.card(pa, q, 13, lit, res.hovered());
            theme::icon(pa, q.center(), g, 14.5, alpha(if lit { Color32::WHITE } else { c.text }, a));
            res.on_hover_text(tip).clicked()
        };
        if small(ui, Rect::from_min_size(pos2(x1 - 38.4, y), Vec2::splat(38.4)), ic::MIXER, tr("Pengatur suara", "Sound mixer"), false) {
            shared::get().panel = false;
            acts.push(Box::new(|| { p::launch_with("ms-settings:apps-volume", ""); }));
        }
        let q = Rect::from_min_size(pos2(x0, r.top() + 234.4), vec2(w, 38.4));
        match bright.as_mut() {
            Some(b) => {
                if self.level(ui, pa, q, ic::SUN, b, "lcd") {
                    let b = (*b).max(1);
                    shared::get().brightness = Some(b);
                    acts.push(Box::new(move || sys::set_brightness(b)));
                    self.ctx.request_repaint();
                }
            }
            None => {
                self.card(pa, q, 13, false, false);
                pa.text(q.center(), Align2::CENTER_CENTER, tr("Kecerahan layar ini tidak bisa diatur", "This screen's brightness cannot be set"), reg(11.0), alpha(c.sub, a));
            }
        }
        // ---- ten buttons, or the power menu
        let top = r.top() + 283.2;
        if open > 0 {
            let list = [(ic::LOCK, tr("Kunci", "Lock")), (ic::MOON, tr("Tidur", "Sleep")), (ic::RESET, tr("Mulai ulang", "Restart")), (ic::POWER, tr("Matikan", "Shut down"))];
            for (i, (g, t)) in list.into_iter().enumerate() {
                let q = Rect::from_min_size(pos2(x0 + (i % 2) as f32 * (tw + gap), top + (i / 2) as f32 * 46.4), vec2(tw, 38.4));
                let res = ui.interact(q, Id::new(("pw", i)), Sense::click());
                let sure = open == i as u8 + 1 && i > 1;
                self.card(pa, q, 13, false, res.hovered());
                if sure {
                    pa.rect_filled(q, CornerRadius::same(14), alpha(theme::RED, a));
                }
                theme::icon(pa, q.left_center() + vec2(24.0, 0.0), g, 14.0, alpha(if sure { Color32::WHITE } else { c.text }, a));
                pa.text(q.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, if sure { tr("Klik lagi untuk yakin", "Click again to confirm") } else { t }, semi(12.0), alpha(if sure { Color32::WHITE } else { c.text }, a));
                if res.clicked() {
                    if i < 2 || sure {
                        open = 0;
                        shared::get().panel = false;
                        acts.push(Box::new(move || sys::power(i)));
                    } else {
                        open = i as u8 + 1; // restart and shut down ask once more
                    }
                }
            }
        } else {
            let quiet = self.cfg.notif_quiet;
            let dark = c.text.r() > 128;
            let list: [(&str, &str, Action, bool); 10] = [
                (ic::CROP, tr("Tangkap layar", "Capture"), Action::Capture, false),
                (ic::CLIPBOARD, tr("Riwayat clipboard", "Clipboard history"), Action::Clipboard, false),
                (ic::FOLDER, "Files", Action::Nothing, false),
                (ic::MOON, tr("Jangan ganggu", "Do not disturb"), Action::Nothing, quiet),
                (ic::SUN, tr("Ganti terang atau gelap", "Light or dark"), Action::Nothing, false),
                (ic::PALETTE, "Wallpaper", Action::WallPicker, false),
                (ic::APPS, "App Grid", Action::AppGrid, false),
                (ic::DESKTOPS, "Mission Control", Action::MissionControl, false),
                (ic::KEYBOARD, tr("Daftar pintasan", "Shortcut list"), Action::Cheat, false),
                (ic::SEARCH, tr("Cari", "Search"), Action::Search, false),
            ];
            let step = (w + 8.4) / 5.0;
            for (i, (g, t, act, lit)) in list.into_iter().enumerate() {
                let q = Rect::from_min_size(pos2(x0 + (i % 5) as f32 * step, top + (i / 5) as f32 * 46.4), vec2(step - 8.4, 38.4));
                if !small(ui, q, g, t, lit) {
                    continue;
                }
                match i {
                    3 => change(acts, move |n| n.notif_quiet = !quiet),
                    4 => change(acts, move |n| n.color_mode = if dark { "light" } else { "dark" }.into()),
                    _ => {
                        shared::get().panel = false;
                        acts.push(Box::new(move || {
                            if act == Action::Nothing {
                                p::launch("@files");
                                return;
                            }
                            if act == Action::Capture {
                                std::thread::sleep(Duration::from_millis(350)); // let the panel close first
                            }
                            wm::send(act);
                        }));
                    }
                }
            }
        }
        if open != was {
            self.ctx.data_mut(|d| d.insert_temp(menu, open));
            self.ctx.request_repaint();
        }
    }

    /// The song card under the Control Center.
    fn music(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, m: &Media, art: Option<egui::TextureId>, acts: &mut Acts) {
        let c = pal();
        let a = self.a;
        let t = Rect::from_min_size(r.min + vec2(12.0, 12.0), Vec2::splat(56.0));
        match art {
            Some(i) => theme::image(pa, t, i, 10.0, alpha(Color32::WHITE, a), theme::UV),
            None => theme::art(pa, t, "musik", a),
        }
        let x = r.left() + 80.0;
        let w = r.right() - 48.0 - x;
        theme::text(pa, pos2(x, r.top() + 24.0), Align2::LEFT_CENTER, &m.title, semi(14.0), alpha(c.text, a), w);
        theme::text(pa, pos2(x, r.top() + 41.0), Align2::LEFT_CENTER, &m.artist, reg(11.0), alpha(c.sub, a), w);
        theme::text(pa, pos2(x, r.top() + 58.0), Align2::LEFT_CENTER, &format!("● {}{}", if m.playing { tr("Memutar", "Playing") } else { tr("Dijeda", "Paused") }, if m.app.is_empty() { String::new() } else { format!(" · {}", m.app) }), reg(11.0), alpha(c.sub, a), w);
        bars(pa, r.right_top() + vec2(-31.0, 43.0), 1.1, alpha(m.accent, a), m.playing.then(|| self.ctx.input(|i| i.time)));
        // ---- time line
        let y = r.top() + 84.0;
        let at = (m.pos + if m.playing { m.at.map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 }).min(m.len);
        let line = Rect::from_min_max(pos2(r.left() + 50.0, y - 2.0), pos2(r.right() - 56.0, y + 2.0));
        pa.rect_filled(line, 2.0, alpha(c.off, a));
        if m.len > 0.0 {
            let say = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
            pa.rect_filled(Rect::from_min_size(line.min, vec2(line.width() * at / m.len, 4.0)), 2.0, alpha(m.accent, a));
            pa.text(pos2(r.left() + 12.0, y), Align2::LEFT_CENTER, say(at), reg(10.0), alpha(c.sub, a));
            pa.text(pos2(r.right() - 12.0, y), Align2::RIGHT_CENTER, format!("-{}", say(m.len - at)), reg(10.0), alpha(c.sub, a));
        }
        // ---- buttons
        let y = r.top() + 113.0;
        for (i, (g, tip)) in [(ic::RUN, tr("Buka pemutar", "Open the player")), (ic::PREV, tr("Sebelumnya", "Previous")), (if m.playing { ic::PAUSE } else { ic::PLAY }, tr("Putar atau jeda", "Play or pause")), (ic::NEXT, tr("Berikutnya", "Next")), (ic::VOLUME, tr("Perangkat suara", "Sound device"))].into_iter().enumerate() {
            let q = pos2(r.center().x + (i as f32 - 2.0) * 74.4, y);
            let big = i == 2;
            let res = ui.interact(Rect::from_center_size(q, Vec2::splat(34.0)), Id::new(("mk", i)), Sense::click());
            pa.circle_filled(q, if big { 17.0 } else { 15.0 }, alpha(if big { theme::readable(m.accent) } else if res.hovered() { c.raised } else { c.shell_card }, a));
            theme::icon(pa, q, g, if big { 15.0 } else { 13.0 }, alpha(if big { Color32::WHITE } else { c.text }, a));
            if res.on_hover_text(tip).clicked() {
                match i {
                    0 => {
                        shared::get().panel = false;
                        let id = m.app_id.clone();
                        acts.push(Box::new(move || {
                            let exe = id.trim_end_matches(".exe").to_lowercase();
                            let open = shared::get().wins.iter().find(|w| !exe.is_empty() && (w.exe.trim_end_matches(".exe").eq_ignore_ascii_case(&exe) || w.icon.to_lowercase().ends_with(&id.to_lowercase()))).map(|w| w.hwnd);
                            match open {
                                Some(w) => wm::send(Action::Focus(w)),
                                None => { p::launch_with(&format!("shell:AppsFolder\\{id}"), ""); }
                            }
                        }));
                    }
                    4 => {
                        shared::get().panel = false;
                        acts.push(Box::new(|| { p::launch_with("ms-settings:sound", ""); }));
                    }
                    _ => acts.push(Box::new(move || {
                        sys::media_key(i as i32 - 2);
                        std::thread::sleep(Duration::from_millis(350));
                        let m = sys::media();
                        shared::get().media = m;
                        crate::pulse::repaint(crate::NOTCH_ID);
                    })),
                }
            }
        }
    }

    /// Files dropped on the Notch.
    fn files(&self, ui: &mut egui::Ui, pa: &Painter, q: Rect) {
        let c = pal();
        let a = self.a;
        for (i, f) in self.shelf.iter().take(5).enumerate() {
            let b = Rect::from_min_size(q.min + vec2(10.0 + i as f32 * 62.0, 7.0), vec2(56.0, 50.0));
            let res = ui.interact(b, Id::new(("shelf", i)), Sense::click());
            if res.hovered() {
                pa.rect_filled(b, 10.0, alpha(c.raised, a));
            }
            crate::overlay::win_icon(self.ctx, pa, Rect::from_center_size(b.center() - vec2(0.0, 8.0), Vec2::splat(26.0)), &f.to_string_lossy(), "F", a);
            theme::text(pa, b.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_CENTER, &f.file_name().unwrap_or_default().to_string_lossy(), reg(10.0), alpha(c.sub, a), 54.0);
            if res.clicked() {
                p::launch_with(&f.to_string_lossy(), "");
            }
            if res.secondary_clicked() {
                shared::get().shelf.remove(i);
                break;
            }
        }
        let b = Rect::from_center_size(q.right_center() - vec2(26.0, 0.0), Vec2::splat(28.0));
        theme::icon(pa, b.center(), ic::DELETE, 13.0, alpha(c.sub, a));
        if ui.interact(b, Id::new("shelf-clear"), Sense::click()).clicked() {
            shared::get().shelf.clear();
        }
    }

    /// What Windows' notification list holds, newest first.
    fn notes(&self, ui: &mut egui::Ui, pa: &Painter, r: Rect, acts: &mut Acts) {
        let c = pal();
        let a = self.a;
        let (list, ok) = {
            let s = shared::get();
            (s.notes.clone(), s.notes_ok)
        };
        let y = r.top() + 33.0;
        theme::icon(pa, pos2(r.left() + 22.0, y), ic::BELL, 14.0, alpha(c.text, a));
        pa.text(pos2(r.left() + 38.0, y), Align2::LEFT_CENTER, tr("Notifikasi", "Notifications"), semi(12.0), alpha(c.text, a));
        let quiet = self.cfg.notif_quiet;
        let x1 = r.right() - 15.0;
        if self.round(ui, pa, pos2(x1 - 14.0, y), ic::CHECK, None, tr("Hapus semua", "Clear all")) && !list.is_empty() {
            shared::get().notes.clear();
            acts.push(Box::new(|| crate::notify::remove(None)));
        }
        if self.round(ui, pa, pos2(x1 - 48.4, y), ic::MOON, quiet.then_some(c.fill), tr("Jangan ganggu: Notch diam saat ada yang baru", "Do not disturb: the Notch stays quiet")) {
            change(acts, move |n| n.notif_quiet = !quiet);
        }
        pa.hline((r.left() + 14.4)..=x1, r.top() + 54.5, Stroke::new(1.0_f32, alpha(c.border, a)));
        let area = Rect::from_min_max(pos2(r.left() + 14.4, r.top() + 61.0), pos2(x1, r.bottom() - 14.0));
        if list.is_empty() || !ok {
            let (t, s) = if !ok {
                (tr("Windows belum memberi izin", "Windows has not given access"), tr("Settings Windows, Privacy, Notifications", "Windows Settings, Privacy, Notifications"))
            } else {
                (tr("Tidak ada notifikasi", "No notifications"), tr("Yang baru muncul di sini", "New ones appear here"))
            };
            theme::icon(pa, area.center() - vec2(0.0, 34.0), ic::BELL, 26.0, alpha(c.sub, a * 0.8));
            pa.text(area.center(), Align2::CENTER_CENTER, t, semi(12.0), alpha(c.text, a));
            pa.text(area.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, s, reg(11.0), alpha(c.sub, a));
            return;
        }
        let (step, w) = (78.4, area.width());
        let id = Id::new("notes-scroll");
        let long = list.len() as f32 * step - 7.6;
        let most = (long - area.height()).max(0.0);
        let mut at: f32 = self.ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
        if ui.rect_contains_pointer(r) {
            at -= self.ctx.input(|i| i.smooth_scroll_delta.y);
        }
        at = at.clamp(0.0, most);
        self.ctx.data_mut(|d| d.insert_temp(id, at));
        if most > 0.0 {
            let h = area.height() * area.height() / long;
            pa.rect_filled(Rect::from_min_size(pos2(area.right() + 9.5, area.top() + (area.height() - h) * at / most), vec2(3.0, h)), 1.5, alpha(c.text, a * 0.25));
        }
        let pa = pa.with_clip_rect(area.intersect(pa.clip_rect()));
        for (i, n) in list.iter().enumerate() {
            let q = Rect::from_min_size(area.min + vec2(0.0, i as f32 * step - at), vec2(w, step - 7.6));
            if !q.intersects(area) {
                continue;
            }
            let res = ui.interact(q.intersect(area), Id::new(("note", n.id)), Sense::click());
            let over = res.contains_pointer();
            self.card(&pa, q, 13, false, over);
            crate::overlay::win_icon(self.ctx, &pa, Rect::from_center_size(q.left_center() + vec2(28.0, 0.0), Vec2::splat(34.0)), &n.target, &n.app, a);
            theme::text(&pa, pos2(q.left() + 56.0, q.top() + 20.0), Align2::LEFT_CENTER, &n.title, semi(12.0), alpha(c.text, a), w - 104.0);
            let mut job = egui::text::LayoutJob::simple(if n.body.is_empty() { n.app.clone() } else { n.body.clone() }, reg(11.0), alpha(c.sub, a), w - 74.0);
            job.wrap.max_rows = 2;
            let g = pa.layout_job(job);
            pa.galley(pos2(q.left() + 56.0, q.top() + 29.0), g, c.sub);
            let x = Rect::from_center_size(pos2(q.right() - 18.0, q.top() + 19.0), Vec2::splat(26.0));
            let gone = ui.interact(x.intersect(area), Id::new(("note-x", n.id)), Sense::click());
            if over || gone.contains_pointer() {
                theme::icon(&pa, x.center(), ic::CLOSE, 9.0, alpha(if gone.hovered() { c.text } else { c.sub }, a));
            } else {
                pa.text(pos2(q.right() - 11.5, q.top() + 20.0), Align2::RIGHT_CENTER, &n.at, reg(10.0), alpha(c.sub, a));
            }
            let (nid, target) = (n.id, n.target.clone());
            if gone.clicked() {
                shared::get().notes.retain(|x| x.id != nid);
                acts.push(Box::new(move || crate::notify::remove(Some(nid))));
            } else if res.clicked() && !target.is_empty() {
                let mut s = shared::get();
                s.panel = false;
                s.notes.retain(|x| x.id != nid);
                drop(s);
                acts.push(Box::new(move || {
                    p::launch_with(&target, "");
                    crate::notify::remove(Some(nid));
                }));
            }
        }
    }
}

/// Change one setting from the panel and save it.
fn change(acts: &mut Acts, f: impl FnOnce(&mut Config) + Send + 'static) {
    acts.push(Box::new(move || {
        let mut n = shared::get().cfg.clone();
        f(&mut n);
        shared::apply(&n);
    }));
}
/// Show or hide the notification side, and remember it.
fn show_side(on: bool, acts: &mut Acts) {
    let mut s = shared::get();
    s.notes_page = on;
    s.unseen &= !on;
    drop(s);
    change(acts, move |n| n.notif_panel_open = on);
}
