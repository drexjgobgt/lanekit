#![windows_subsystem = "windows"]
//! LaneKit: a Dock, a Notch, Mission Control, search and window tools for Windows 11.

mod anime;
mod apps;
#[cfg(feature = "audit")]
mod audit;
mod badge;
mod border;
mod calls;
mod capture;
mod config;
mod control;
mod day;
mod deeds;
mod desk;
mod dock;
mod drops;
mod finder;
mod fx;
mod glass;
mod glide;
mod glow;
mod guard;
mod hotkeys;
mod macros;
mod meter;
mod notify;
mod icons;
mod jot;
mod live;
mod living;
mod looks;
mod lyrics;
mod motion;
mod native;
mod notch;
mod ole;
mod overlay;
mod park;
mod peek;
mod pic;
mod pin;
mod platform;
mod pulse;
mod rack;
mod remove;
mod settings;
mod shared;
mod sound;
mod switch;
mod sys;
mod theme;
mod touchpad;
mod tray;
mod traymenu;
mod update;
mod wallpaper;
mod widgets;
mod wheel;
mod wm;

use config::Config;
use egui::{pos2, vec2, ViewportBuilder, ViewportId, WindowLevel};
use shared::Ov;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};


pub const DOCK_ID: &str = "dock";
pub const NOTCH_ID: &str = "notch";
pub const OVERLAY_ID: &str = "overlay";
pub const SETTINGS_ID: &str = "settings";
pub fn vid(id: &str) -> ViewportId {
    ViewportId::from_hash_of(id)
}
static ALIVE: std::sync::Mutex<Vec<ViewportId>> = std::sync::Mutex::new(Vec::new());
/// Every window that exists right now. Asking egui to repaint any other one
/// would make it open an empty "egui window" on the desktop.
pub fn surfaces() -> Vec<ViewportId> {
    ALIVE.lock().unwrap().clone()
}
pub fn repaint_live(ctx: &egui::Context, v: ViewportId) {
    if v == ViewportId::ROOT || surfaces().contains(&v) {
        ctx.request_repaint_of(v);
    }
}
fn alive(ctx: &egui::Context) {
    let v = ctx.viewport_id();
    PAINTS[[DOCK_ID, NOTCH_ID, OVERLAY_ID].iter().position(|i| vid(i) == v).unwrap_or(3)].fetch_add(1, Ordering::Relaxed);
    let mut g = ALIVE.lock().unwrap();
    if !g.contains(&v) {
        g.push(v);
    }
}
/// Pictures of the Notch and its panel for checks.
const NOTCH_VIEWS: [&str; 11] = ["chat", "incall", "focusing", "notch", "song", "note", "charge", "volume", "mute", "muted", "speaker"];
const SHELF_VIEWS: [&str; 5] = ["shelf", "shelfon", "shelfdrop", "shelfempty", "shelfmany"];
const PANEL_VIEWS: [&str; 16] = ["tasks", "focus", "lyrics", "call", "looks", "panel", "sound", "timer", "running", "mode", "off", "clips", "stats", "calendar", "empty", "many"];
pub static PAINTS: [std::sync::atomic::AtomicU32; 5] = [const { std::sync::atomic::AtomicU32::new(0) }; 5];
pub fn gone(id: &str) {
    ALIVE.lock().unwrap().retain(|v| *v != vid(id));
}

/// Remember a window's handle and turn it into a tool window that never steals the focus.
pub fn adopt(title: &str, slot: &AtomicIsize, no_activate: bool, cfg: &Config) {
    let h = platform::own_window(title);
    if h != 0 {
        platform::make_overlay(h, no_activate);
        platform::capture_exclude(h, !cfg.show_in_capture);
        platform::take_turns(h);
        slot.store(h, Ordering::SeqCst);
    }
}

/// Animated windows share one clock: the screen. A window that comes round for
/// its second picture waits for the next refresh, and the others ride along.
/// Call it before painting: a picture made first and kept until the refresh shows
/// the past, and its small step looks like a stop at the start of every move.
pub fn pace(ctx: &egui::Context) {
    if overlay::hurries() {
        return; // its first pictures are not on screen yet, so nobody waits for the screen
    }
    let came = std::time::Instant::now();
    static DRAWN: std::sync::Mutex<Vec<ViewportId>> = std::sync::Mutex::new(Vec::new());
    let v = ctx.viewport_id();
    let mut d = DRAWN.lock().unwrap();
    if d.contains(&v) {
        d.clear();
        platform::next_frame();
        *TICKED.lock().unwrap() = Some(std::time::Instant::now());
    }
    d.push(v);
    drop(d);
    // Every picture stays on screen for whole refreshes, so motion counts in those
    // and not in the uneven moments at which the pictures happen to be made.
    static SEEN: std::sync::Mutex<Vec<(ViewportId, f64)>> = std::sync::Mutex::new(Vec::new());
    let one = platform::refresh_time();
    motion::set_tick(one as f32);
    let now = ctx.input(|i| i.time) + came.elapsed().as_secs_f64();
    let mut seen = SEEN.lock().unwrap();
    let t = motion::on_tick(seen.iter().find(|s| s.0 == v).map(|s| s.1), now, one);
    seen.retain(|s| s.0 != v);
    seen.push((v, t));
    ctx.input_mut(|i| i.time = t);
}

static TICKED: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
/// Call it after painting. A picture handed over right at the tick races with Windows
/// composing the screen and is sometimes a frame late (measured: 3 of 14). A little
/// later is always in time, and the painting itself is most of that little.
pub fn paced() {
    if let Some(t) = TICKED.lock().unwrap().take() {
        std::thread::sleep(std::time::Duration::from_micros(2500).saturating_sub(t.elapsed()));
    }
}

struct Host {
    shot: Option<PathBuf>,
    frames: u32,
    view: String,
    settings: settings::Settings,
    asked: bool,
    /// (pictures wanted, painted so far, the move)
    film: Option<(usize, usize, motion::Spring)>,
    /// the main screen, in pixels, and its scale, when the windows were last placed
    on: (platform::Rect, f32),
    /// the main screen changed at that time
    settle: Option<std::time::Instant>,
}

impl eframe::App for Host {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.shot.is_some() {
            return self.screenshot(ctx);
        }
        if shared::get().quit {
            pulse::cleanup();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            pulse::cleanup(); // Windows is shutting down or asked us to end
            return;
        }
        if self.frames == 0 {
            adopt("LaneKit", &HOST, true, &Config::default());
        }
        PAINTS[4].fetch_add(1, Ordering::Relaxed);
        self.frames += 1;
        let cfg = shared::get().cfg.clone();
        pic::keep(ctx, &cfg);
        let ppp = platform::primary_scale();
        let m = platform::primary_monitor().0;
        let at = |x: i32, y: i32| pos2(x as f32 / ppp, y as f32 / ppp);
        let screen = vec2(m.w() as f32, m.h() as f32) / ppp;
        let bare = |t: &str| ViewportBuilder::default().with_title(t).with_decorations(false).with_transparent(true).with_taskbar(false).with_resizable(false).with_active(false).with_window_level(WindowLevel::AlwaysOnTop);
        let (mut dock_at, mut notch_at) = (None, None);
        if cfg.dock_enabled {
            let s = dock::window_size(&cfg, screen);
            let pos = match cfg.dock_position.as_str() {
                "left" => at(m.l, m.t),
                "right" => at(m.r, m.t) - vec2(s.x, 0.0),
                _ => at(m.l, m.b) - vec2(0.0, s.y),
            };
            dock_at = Some((pos, s));
            ctx.show_viewport_deferred(vid(DOCK_ID), bare("LaneKit Dock").with_position(pos).with_inner_size(s).with_drag_and_drop(true), |ctx, _| {
                alive(ctx);
                pace(ctx); // first, so the pointer it reads is not a picture old
                dock::paint(ctx, None);
                paced();
            });
        } else {
            gone(DOCK_ID);
            fx::DOCK.store(0, Ordering::Relaxed);
        }
        if cfg.notch_enabled {
            let full = cfg.notch_layout == "full_width_bar";
            let s = vec2(if full { screen.x } else { notch::WINDOW.x.min(screen.x) }, notch::WINDOW.y.min(screen.y));
            let x = match cfg.notch_position.as_str() {
                _ if full => 0.0,
                "top_left" => 0.0,
                "top_right" => screen.x - s.x,
                _ => (screen.x - s.x) / 2.0,
            };
            notch_at = Some((at(m.l, m.t) + vec2(x, 0.0), s));
            ctx.show_viewport_deferred(vid(NOTCH_ID), bare("LaneKit Notch").with_position(at(m.l, m.t) + vec2(x, 0.0)).with_inner_size(s).with_drag_and_drop(false), |ctx, _| {
                alive(ctx);
                pace(ctx);
                notch::paint(ctx, false);
                paced();
            });
        } else {
            gone(NOTCH_ID);
            fx::NOTCH.store(0, Ordering::Relaxed);
        }
        // egui sends a place only when it differs from the last one it sent, but Windows
        // moves windows by itself when a screen comes, goes or changes its size
        // and tells them their new scale a little later: so place them once more after that.
        if std::mem::replace(&mut self.on, (m, ppp)) != (m, ppp) && self.frames > 1 {
            self.settle = Some(std::time::Instant::now());
        }
        let moved = self.settle.is_some();
        if self.settle.is_some_and(|t| t.elapsed().as_millis() > 1500) {
            self.settle = None;
        } else if moved {
            ctx.request_repaint_after(std::time::Duration::from_millis(400));
        }
        let place = |id: &str, at: egui::Pos2, s: egui::Vec2| {
            if moved {
                ctx.send_viewport_cmd_to(vid(id), egui::ViewportCommand::OuterPosition(at));
                ctx.send_viewport_cmd_to(vid(id), egui::ViewportCommand::InnerSize(s));
            }
        };
        if let Some((at, s)) = dock_at { place(DOCK_ID, at, s) }
        if let Some((at, s)) = notch_at { place(NOTCH_ID, at, s) }
        let far = at(-30000, -30000);
        if !fx::placed() { place(OVERLAY_ID, far, screen + vec2(0.0, 1.0 / ppp)) }
        ctx.show_viewport_deferred(vid(OVERLAY_ID), bare("LaneKit Overlay").with_position(far).with_inner_size(screen + vec2(0.0, 1.0 / ppp)), |ctx, _| {
            alive(ctx);
            pace(ctx);
            overlay::paint(ctx, true);
            paced();
            if fx::OVERLAY.load(Ordering::Relaxed) == 0 {
                adopt("LaneKit Overlay", &fx::OVERLAY, false, &shared::get().cfg.clone());
                platform::see_past(fx::OVERLAY.load(Ordering::Relaxed));
            }
        });
        for w in pin::tabs() {
            ctx.show_viewport_deferred(vid(&pin::name(w)), bare(&pin::title(w)).with_position(far).with_inner_size(pin::WINDOW), move |ctx, _| {
                alive(ctx);
                pace(ctx);
                pin::paint(ctx, w);
                paced();
            });
        }
        for (id, r) in desk::places(&cfg, screen, ppp) {
            let b = bare(&desk::title(id)).with_window_level(WindowLevel::AlwaysOnBottom).with_position(at(m.l, m.t) + r.min.to_vec2() - egui::Vec2::splat(desk::PAD)).with_inner_size(r.size() + egui::Vec2::splat(2.0 * desk::PAD));
            ctx.show_viewport_deferred(vid(&desk::name(id)), b, move |ctx, _| {
                alive(ctx);
                pace(ctx);
                desk::paint(ctx, id);
                paced();
            });
        }
        if shared::get().settings_open {
            let s = self.settings.clone();
            let b = ViewportBuilder::default().with_title("LaneKit Settings").with_decorations(false).with_transparent(true).with_resizable(false).with_inner_size(settings::SIZE).with_icon(app_icon());
            ctx.show_viewport_deferred(vid(SETTINGS_ID), b, move |ctx, _| {
                alive(ctx);
                if ctx.input(|i| i.viewport().close_requested()) {
                    shared::get().settings_open = false;
                    ctx.request_repaint_of(ViewportId::ROOT);
                }
                if std::mem::take(&mut shared::get().settings_focus) {
                    let h = platform::own_window("LaneKit Settings");
                    platform::see_through(h);
                    platform::take_turns(h);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                s.paint(ctx, true);
            });
        } else {
            gone(SETTINGS_ID);
        }
    }

    /// egui makes the sheet with the drawn letters as wide as the graphics card allows, 16384
    /// points: 4 MB, three quarters of them empty. This wide it grows with what is on it.
    fn raw_input_hook(&mut self, _: &egui::Context, i: &mut egui::RawInput) {
        i.max_texture_side = i.max_texture_side.map(|n| n.min(4096));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.shot.is_none() {
            pulse::cleanup();
        }
    }
}
static HOST: AtomicIsize = AtomicIsize::new(0);

impl Host {
    /// Draw one surface into the main window, save it, and end. Nothing else is touched.
    fn screenshot(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        ctx.request_repaint();
        let cfg = shared::get().cfg.clone();
        pic::keep(ctx, &cfg);
        ctx.input_mut(|i| i.pointer = Default::default()); // the real mouse is not in the picture
        let demo_bg = |ctx: &egui::Context| {
            if let Some(t) = wallpaper::current(ctx) {
                let r = ctx.screen_rect();
                // a strip of the desktop: its lower end for the Dock, its upper end for the Notch
                let share = (r.height() / (r.width() * 9.0 / 16.0)).min(1.0);
                let uv = if self.view == "dock" { egui::Rect::from_min_max(pos2(0.0, 1.0 - share), pos2(1.0, 1.0)) } else { egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, share)) };
                ctx.layer_painter(egui::LayerId::background()).image(t.id(), r, uv, egui::Color32::WHITE);
            }
        };
        let film = self.film.is_some() && self.frames > 60 && wallpaper::current(ctx).is_some();
        if let (true, false, Some((n, k, s))) = (film, self.asked, self.film.as_mut()) {
            motion::film(s, *k, *n, shared::get().ov.map(|o| overlay::feel(o, *k >= *n * 6 / 10)).or((self.view != "dock").then_some(motion::Feel::Normal)));
        }
        match self.view.as_str() {
            "" | "settings" => self.settings.paint(ctx, false),
            "dock" => {
                demo_bg(ctx);
                dock::paint(ctx, Some(std::env::var("LANEKIT_HOVER").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0)));
            }
            v if NOTCH_VIEWS.contains(&v) || PANEL_VIEWS.contains(&v) || SHELF_VIEWS.contains(&v) => {
                demo_bg(ctx);
                notch::paint(ctx, true);
            }
            "desk" => {
                demo_bg(ctx);
                let r = ctx.screen_rect();
                let pa = ctx.layer_painter(egui::LayerId::background());
                let s = desk::skin(&cfg);
                for (id, q) in desk::demo(&cfg, r.size()) {
                    desk::Face { ctx, k: 1.0, cfg: &cfg, s: &s, still: true }.draw(None, &pa, q, r, id);
                }
            }
            v if pin::VIEWS.contains(&v) => {
                demo_bg(ctx);
                pin::demo(ctx, v, &cfg);
            }
            v => {
                if v != "mission" && v != "missiongrid" {
                    demo_bg(ctx);
                }
                overlay::paint(ctx, false);
            }
        }
        let ready = self.frames > 60 && wallpaper::current(ctx).is_some() || self.frames > 12 && matches!(self.view.as_str(), "" | "settings");
        if ready && !self.asked {
            self.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let img = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let (Some(i), Some(path)) = (img, &self.shot) {
            let raw: Vec<u8> = i.pixels.iter().flat_map(|p| p.to_array()).collect();
            if let Some((n, k, _)) = self.film.as_mut() {
                // raw pictures one after another, for ffmpeg
                use std::io::Write;
                if *k == 0 {
                    let _ = std::fs::remove_file(path);
                    println!("{}x{}", i.size[0], i.size[1]);
                }
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(&raw));
                (*k, self.asked) = (*k + 1, false);
                if *k < *n {
                    return;
                }
                std::process::exit(0);
            }
            let ok = image::save_buffer(path, &raw, i.size[0] as u32, i.size[1] as u32, image::ColorType::Rgba8).is_ok();
            std::process::exit(if ok { 0 } else { 1 });
        }
        if self.frames > 1200 && self.film.is_none() {
            std::process::exit(2);
        }
    }
}

/// Decoded once for as long as the settings are open, not for every picture they draw.
fn app_icon() -> std::sync::Arc<egui::IconData> {
    static KEPT: std::sync::Mutex<std::sync::Weak<egui::IconData>> = std::sync::Mutex::new(std::sync::Weak::new());
    let mut k = KEPT.lock().unwrap();
    if let Some(i) = k.upgrade() {
        return i;
    }
    let i = image::load_from_memory(include_bytes!("../assets/lanekit.png")).expect("the icon is part of the exe").to_rgba8();
    let i = std::sync::Arc::new(egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() });
    *k = std::sync::Arc::downgrade(&i);
    i
}

/// A drawing of an app window: title bar, side list, lines of text.
fn demo_window(kind: isize, f: platform::Rect) -> egui::ColorImage {
    let (w, h) = (f.w() as usize, f.h() as usize);
    let hex = theme::hex;
    let (bg, bar, ink, tint) = match kind {
        1 => (hex(0xFFFFFF), hex(0xF1F3F7), hex(0xC5CBD6), hex(0x2F7BFF)),
        2 => (hex(0xF8FAFD), hex(0xE7ECF4), hex(0xCBD3E0), hex(0xFFC24B)),
        3 => (hex(0x14172A), hex(0x20243C), hex(0x4B5478), hex(0x6EF0C0)),
        4 => (hex(0x22252E), hex(0x2C303B), hex(0x454B5A), hex(0xFF9F43)),
        _ => (hex(0xFFFFFF), hex(0xEDEAF8), hex(0xD8D2F0), hex(0x8B5CF6)),
    };
    let mut i = egui::ColorImage::new([w, h], bg);
    let mut fill = |x: usize, y: usize, l: usize, t: usize, c| for yy in y..(y + t).min(h) { for p in &mut i.pixels[yy * w + x.min(w)..yy * w + (x + l).min(w)] { *p = c } };
    fill(0, 0, w, 40, bar);
    fill(18, 16, 130, 8, ink);
    (0..3).for_each(|k| fill(w - 40 - k * 42, 15, 12, 10, ink));
    match kind {
        2 | 5 => {
            fill(0, 40, 190, h, bar);
            (0..7).for_each(|k| fill(24, 74 + k * 38, 110 + k * 7 % 30, 10, ink));
            for y in 0..(h - 80) / 150 { for x in 0..(w - 230) / 150 { fill(226 + x * 150, 76 + y * 150, 96, 74, if (x + y) % 3 == 0 { tint } else { tint.lerp_to_gamma(bg, 0.45) }); fill(226 + x * 150, 160 + y * 150, 80, 8, ink); } }
        }
        4 => for y in 0..5 { for x in 0..4 { fill(16 + x * (w - 16) / 4, 170 + y * (h - 186) / 5, (w - 16) / 4 - 14, (h - 186) / 5 - 14, if x == 3 { tint } else { ink }) } },
        _ => {
            fill(40, 76, 230, 18, tint);
            (0..(h - 150) / 30).for_each(|k| fill(40, 124 + k * 30, (w - 120) * [92, 78, 86, 40, 90, 70, 55][k % 7] / 100, 9, ink));
        }
    }
    i
}

/// Made-up windows and numbers, so checks never photograph anything private.
fn demo(view: &str) {
    shared::DEMO.store(true, Ordering::Relaxed);
    let tr = theme::tr;
    let mut s = shared::get();
    s.stats = shared::Stats { cpu: 14, ram: 48, battery: Some((85, false)), online: true };
    s.volume = (62, false);
    s.brightness = Some(70);
    s.radios = sys::Radios { wifi: Some(true), bluetooth: Some(true) };
    let f = |l, t, r, b| platform::Rect { l, t, r, b };
    let win = |h: isize, t: &str, e: &str, d: usize, m: bool, r| wm::Win { hwnd: h, title: t.into(), exe: e.into(), icon: format!("C:\\Windows\\System32\\{e}"), desktop: d, minimized: m, frame: r };
    s.wins = vec![
        win(1, tr("Catatan rapat", "Meeting notes"), "notepad.exe", 0, false, f(120, 120, 1020, 760)),
        win(2, tr("Unduhan", "Downloads"), "explorer.exe", 0, false, f(700, 260, 1700, 900)),
        win(3, "Terminal", "cmd.exe", 0, false, f(300, 420, 1100, 940)),
        win(4, tr("Kalkulator", "Calculator"), "calc.exe", 0, true, f(400, 200, 800, 800)),
        win(5, "Paint", "mspaint.exe", 1, false, f(200, 160, 1500, 900)),
    ];
    s.foreground = 1;
    s.switch = s.wins[..4].to_vec();
    s.sel = 0;
    s.panel = PANEL_VIEWS.contains(&view);
    s.mic = Some(if view.starts_with("mute") { (true, true) } else { (false, false) });
    s.outs = control::demo_outs();
    s.ssid = tr("Rumah 5G", "Home 5G").into();
    for w in &s.wins {
        fx::demo_shot(w.hwnd, demo_window(w.hwnd, w.frame), w.frame);
    }
    s.power = Some(if view == "stats" { 2 } else { 1 });
    s.media = (view != "notch").then(|| sys::Media { title: tr("Lagu Contoh", "Example Song").into(), artist: tr("Musisi Contoh", "Example Artist").into(), playing: true, app: tr("Pemutar", "Player").into(), len: 214.0, pos: 63.0, shuffle: Some(true), repeat: Some(0), ..Default::default() });
    // a cover for pictures and checks
    if let (Some(m), Some(i)) = (s.media.as_mut(), std::env::var("LANEKIT_COVER").ok().and_then(|f| image::open(f).ok())) {
        let i = i.thumbnail(300, 300).to_rgb8();
        m.art = Some(std::sync::Arc::new(egui::ColorImage::from_rgb([i.width() as usize, i.height() as usize], &i)));
    }
    s.notes = [(tr("Kalender", "Calendar"), tr("Rapat tim", "Team meeting"), tr("Mulai 15 menit lagi di ruang 2", "Starts in 15 minutes, room 2"), "14:45", "calc.exe"), ("Paint", tr("Gambar tersimpan", "Picture saved"), "poster-final.png", "14:12", "charmap.exe"), ("Notepad", tr("Pengingat", "Reminder"), tr("Kirim laporan sebelum jam 5", "Send the report before 5"), "13:30", "notepad.exe")].iter().enumerate().map(|(i, (a, t, b, c, e))| notify::Note { id: i as u32 + 1, app: a.to_string(), target: format!("C:\\Windows\\System32\\{e}"), title: t.to_string(), body: b.to_string(), at: c.to_string(), many: 1 }).collect();
    for (t, p) in [("npm run build -- --release", true), (tr("Rapat dipindah ke jam 3 sore, ruang yang sama.", "The meeting moved to 3 pm, same room."), false), ("https://example.com/guide", false)] {
        s.clips.push(shared::ClipEntry { item: shared::ClipItem::Text(t.into()), at: "14.05".into(), pinned: p });
    }
    if matches!(view, "chat" | "call" | "incall") {
        let n = |id, who: &str, app: &str, body: &str, at: &str| notify::Note { id, app: app.into(), target: format!("demo:{app}"), title: who.into(), body: body.into(), at: at.into(), many: 3 };
        s.notes = vec![n(1, "Raka", "Discord", tr("jadi main jam 8?", "still on for 8?"), "17:40"), n(2, "Raka", "Discord", tr("gue udah di lobby", "I am in the lobby"), "17:39"), n(3, "Raka", "Discord", tr("bro", "hey"), "17:38"), n(4, "Mira", "WhatsApp", tr("Besok jadi ke perpustakaan?", "Library tomorrow?"), "16:58")];
    }
    if matches!(view, "focus" | "focusing") {
        s.begin_focus(tr("Balas email kampus", "Answer the faculty"), 25);
        s.timer = Some((std::time::Instant::now() + std::time::Duration::from_millis(1_048_500), 1500));
        s.focus.as_mut().unwrap().held = 2;
    }
    s.cfg.lyrics |= matches!(view, "lyrics" | "desk");
    match view {
        "running" => s.timer = Some((std::time::Instant::now() + std::time::Duration::from_millis(754_900), 1500)),
        "empty" => (s.notes, s.media, s.clips, s.brightness, s.stats.battery, s.mic) = (vec![], None, vec![], None, None, None),
        "many" => {
            let one = s.notes[0].clone();
            s.notes = (1..=30).map(|i| notify::Note { id: i, title: format!("{} {i}", tr("Judul notifikasi yang panjang sekali dan tidak muat", "The title of a message that is far too long to fit")), body: tr("Isinya juga panjang. Kalimat ini terus berjalan sampai lebih dari dua baris, supaya kelihatan apa yang terjadi ketika tempatnya habis.", "The text is long too. This sentence goes on for more than two lines, to show what happens when there is no more room for it.").repeat((i % 3) as usize), ..one.clone() }).collect();
            if let Some(m) = &mut s.media {
                m.title = tr("Judul lagu yang luar biasa panjang dan tidak akan pernah muat di kartu ini", "A song with an extraordinarily long name that will never fit on this card").into();
                m.artist = "One Artist, Another Artist, A Third Artist, And The Whole Orchestra Behind Them".into();
                (m.shuffle, m.repeat) = (None, None);
            }
        }
        _ => {}
    }
    s.hud = match view { "song" => Some(shared::Hud::Song), "note" | "chat" => Some(shared::Hud::Note(s.notes[0].clone())), "charge" => Some(shared::Hud::Charge(85, true)), "volume" => Some(shared::Hud::Volume(62, false)), "mute" => Some(shared::Hud::Sign(theme::ic::MIC_OFF, theme::tr("Mikrofon bisu", "Microphone muted").into(), true)), "speaker" => Some(shared::Hud::Sign(theme::ic::HEADPHONES, "Headphones".into(), false)), _ => None }.map(|h| (h, std::time::Instant::now()));
    s.ov = match view {
        "mission" => Some(Ov::Mission { grid: false }),
        "missiongrid" => Some(Ov::Mission { grid: true }),
        "search" => Some(Ov::Search),
        "run" => Some(Ov::Run),
        "grid" => Some(Ov::Apps),
        "switcher" => Some(Ov::Switcher),
        "cheat" => Some(Ov::Cheat),
        "tray" => Some(Ov::Tray),
        "wallpaper" => Some(Ov::Wall),
        "clip" => Some(Ov::Clip),
        "draw" => {
            s.screen = Some(std::sync::Arc::new(egui::ColorImage::new([1920, 1080], egui::Color32::from_rgb(38, 70, 96))));
            Some(Ov::Draw)
        }
        _ => None,
    };
    if view == "dock" {
        drop(std::mem::replace(&mut s.media, None));
        badge::demo("C:\\Windows\\System32\\calc.exe", 3);
        badge::demo("@browser", 12);
    }
    if view == "switcher" {
        s.sel = 1;
    }
    if let Ok(q) = std::env::var("LANEKIT_QUERY") {
        s.query = q;
    }
    if SHELF_VIEWS.contains(&view) {
        s.rack = Some(Default::default());
    }
    let song = s.media.clone();
    drop(s);
    deeds::demo(desk::demo_day());
    if matches!(view, "call" | "incall") {
        calls::demo();
    }
    if let (Some(m), true) = (song, matches!(view, "lyrics" | "desk" | "settings" | "")) {
        lyrics::demo(&m);
    }
    control::demo(view);
    if SHELF_VIEWS.contains(&view) || view == "panel" || view == "notch" || view == "muted" {
        rack::demo(view);
    }
    if view == "grid" || view == "search" {
        // real Windows tools, and made-up apps that show LaneKit's own letter tiles
        let app = |n: &str, t: String| icons::App { name: n.to_string(), target: t, kind: "App" };
        let mut l: Vec<icons::App> = ["Calculator", "Notepad", "Paint", "Task Manager", "Snipping Tool", "Character Map", "Registry Editor"].iter().zip(["calc.exe", "notepad.exe", "mspaint.exe", "taskmgr.exe", "SnippingTool.exe", "charmap.exe", "..\\regedit.exe"]).map(|(n, e)| app(n, format!("C:\\Windows\\System32\\{e}"))).collect();
        l.extend([("Files", "@files"), ("Browser", "@browser"), ("Terminal", "@terminal")].map(|(n, t)| app(n, t.into())));
        l.extend(["Atlas Maps", "Bento Mail", "Birch Notes", "Cobalt Video", "Comet Chat", "Dune Photos", "Ember Music", "Fable Reader", "Fern Calendar", "Glide Slides", "Harbor VPN", "Indigo Code", "Juniper Docs", "Kite Games", "Lumen Camera", "Maple Sheets", "Nova Game Launcher", "Onyx Git", "Orbit Teams", "Pebble Clock", "Quill Word", "Raven Browser", "Sable Audio", "Tide Weather", "Umber Paint", "Vista News", "Willow PDF", "Yarrow Podcast", "Zephyr Player"].map(|n| app(n, format!("demo:{n}"))));
        l.sort_by_key(|a| a.name.to_lowercase());
        let mut s = shared::get();
        s.usage = l.iter().step_by(4).enumerate().map(|(i, a)| (a.target.clone(), 40 - i as u32)).collect();
        s.apps = std::sync::Arc::new(l);
    }
    if view == "tray" {
        let wins = shared::get().wins.clone();
        let p = |n: &str, icon: &str, mem: u64, wins: Vec<wm::Win>| tray::Prog { name: n.into(), path: icon.into(), icon: icon.into(), mem: mem << 20, menu: wins.is_empty(), wins };
        tray::demo(vec![
            p("Bento Mail", "demo:b", 184, vec![]), p("Comet Chat", "demo:c", 412, vec![]), p("Ember Music", "demo:e", 236, vec![]), p("Harbor VPN", "demo:h", 58, vec![]),
            p(tr("Kalkulator", "Calculator"), &wins[3].icon, 31, wins[3..4].to_vec()), p("Notepad", &wins[0].icon, 47, wins[..1].to_vec()), p("Paint", &wins[4].icon, 96, wins[4..5].to_vec()),
        ]);
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if let Some(pid) = after("--guard").and_then(|p| p.parse().ok()) {
        guard::run(pid);
        return Ok(());
    }
    if let Some(pid) = after("--live").and_then(|p| p.parse().ok()) {
        living::run(pid);
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--still") {
        if args.len() > i + 2 && living::still(&args[i + 1], &args[i + 2]).is_err() {
            std::process::exit(1);
        }
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--install") {
        update::helper(&args[i + 1..]);
        return Ok(());
    }
    if args.iter().any(|a| a == "--gpu") {
        meter::helper();
        return Ok(());
    }
    if args.iter().any(|a| a == "--icons") {
        icons::helper();
        return Ok(());
    }
    if args.iter().any(|a| a == "--ask") {
        icons::asked();
        return Ok(());
    }
    if let Some(c) = after("--cmd") {
        std::process::exit(if hotkeys::send_command(&c) { 0 } else { 1 });
    }
    let shot = after("--screenshot").map(PathBuf::from);
    if shot.is_none() && already_running() {
        hotkeys::send_command("settings");
        return Ok(());
    }

    // Never leave windows hidden on another desktop if something goes wrong.
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::create_dir_all(Config::dir());
        let _ = std::fs::write(Config::dir().join("last-crash.txt"), format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        prev(info);
        std::process::exit(101); // the guardian puts everything back
    }));

    let mut cfg = if shot.is_some() { Config::default() } else { Config::load() };
    let view = std::env::var("LANEKIT_VIEW").unwrap_or_default();
    if shot.is_some() {
        if let Ok(j) = std::env::var("LANEKIT_SET") {
            // LANEKIT_SET={"theme":"frost"} previews other settings in checks
            let mut v = serde_json::to_value(&cfg).unwrap();
            if let Ok(serde_json::Value::Object(o)) = serde_json::from_str(&j) {
                for (k, x) in o {
                    v[k] = x;
                }
            }
            cfg = serde_json::from_value(v).unwrap_or(cfg);
        }
    }
    shared::init(cfg.clone());
    let vb = if shot.is_some() {
        theme::speak(&cfg);
        demo(&view);
        let size = match view.as_str() {
            "" | "settings" => settings::SIZE,
            "dock" => vec2(1536.0, dock::window_size(&cfg, vec2(1536.0, 864.0)).y),
            v if pin::VIEWS.contains(&v) => vec2(1000.0, 330.0),
            v if NOTCH_VIEWS.contains(&v) || PANEL_VIEWS.contains(&v) || SHELF_VIEWS.contains(&v) => std::env::var("LANEKIT_SIZE").ok().and_then(|s| { let (w, h) = s.split_once('x')?; Some(vec2(w.parse().ok()?, h.parse().ok()?)) }).unwrap_or(vec2(1200.0, 720.0)),
            _ => vec2(1536.0, 864.0),
        };
        ViewportBuilder::default().with_title("LaneKit check").with_inner_size(size).with_decorations(false).with_transparent(true).with_active(false).with_taskbar(false).with_window_level(WindowLevel::AlwaysOnBottom)
    } else {
        let n = guard::recover();
        if n > 0 {
            shared::log('w', format!("{} {n}", theme::tr("sesi terakhir berhenti mendadak, yang dikembalikan:", "the last run ended badly, things put back:")));
        }
        guard::spawn();
        ViewportBuilder::default().with_title("LaneKit").with_inner_size([8.0, 8.0]).with_position([-20000.0, -20000.0]).with_icon(egui::IconData::default()).with_decorations(false).with_transparent(true).with_taskbar(false).with_active(false)
    };
    let options = eframe::NativeOptions { viewport: vb, vsync: shot.is_some(), persist_window: false, centered: false, ..Default::default() };
    platform::born_small();
    eframe::run_native("LaneKit", options, Box::new(move |cc| {
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &cfg);
        if shot.is_none() {
            wm::start(&cfg);
            wallpaper::rescan();
            platform::drop_raw_input();
            hotkeys::install();
            touchpad::start();
            pulse::start(&cc.egui_ctx);
            icons::start();
            pulse::configure(&cfg);
            update::start();
            if !cfg.onboarded {
                let mut s = shared::get();
                s.settings_open = true;
                s.settings_focus = true;
            }
        }
        Ok(Box::new(Host { shot, frames: 0, view, settings: settings::Settings::new(), asked: false, film: std::env::var("LANEKIT_FILM").ok().and_then(|v| v.parse().ok()).map(|n| (n, 0, Default::default())), on: Default::default(), settle: None }))
    }))
}

/// Held by the running shell; the setup looks for it too.
pub const MUTEX: &str = "Local\\LaneKitShell";
fn already_running() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = platform::wide(MUTEX);
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS
    }
}
