#![windows_subsystem = "windows"]
//! LaneKit: a Dock, a Notch, Mission Control, search and window tools for Windows 11.

mod anime;
mod border;
mod capture;
mod config;
mod dock;
mod finder;
mod fx;
mod guard;
mod hotkeys;
mod macros;
mod notify;
mod icons;
mod motion;
mod notch;
mod overlay;
mod platform;
mod pulse;
mod settings;
mod shared;
mod switch;
mod sys;
mod theme;
mod touchpad;
mod wallpaper;
mod widgets;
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
    let mut g = ALIVE.lock().unwrap();
    if !g.contains(&v) {
        g.push(v);
    }
}
fn gone(id: &str) {
    ALIVE.lock().unwrap().retain(|v| *v != vid(id));
}

/// Remember a window's handle and turn it into a tool window that never steals the focus.
pub fn adopt(title: &str, slot: &AtomicIsize, no_activate: bool, cfg: &Config) {
    let h = platform::own_window(title);
    if h != 0 {
        platform::make_overlay(h, no_activate);
        platform::capture_exclude(h, !cfg.show_in_capture);
        slot.store(h, Ordering::SeqCst);
    }
}

/// Animated windows share one clock: the screen. A window that comes round for
/// its second picture waits for the next refresh, and the others ride along.
pub fn pace(ctx: &egui::Context) {
    static DRAWN: std::sync::Mutex<Vec<ViewportId>> = std::sync::Mutex::new(Vec::new());
    let v = ctx.viewport_id();
    let mut d = DRAWN.lock().unwrap();
    if d.contains(&v) {
        d.clear();
        platform::next_frame();
        // A picture handed over right at the tick races with Windows composing the
        // screen and is sometimes a frame late (measured: 3 of 14). A little later is always in time.
        std::thread::sleep(std::time::Duration::from_micros(2500));
    }
    d.push(v);
}

struct Host {
    shot: Option<PathBuf>,
    frames: u32,
    view: String,
    settings: settings::Settings,
    asked: bool,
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
        self.frames += 1;
        let cfg = shared::get().cfg.clone();
        let ppp = ctx.pixels_per_point();
        let m = platform::primary_monitor().0;
        let at = |x: i32, y: i32| pos2(x as f32 / ppp, y as f32 / ppp);
        let screen = vec2(m.w() as f32, m.h() as f32) / ppp;
        let bare = |t: &str| ViewportBuilder::default().with_title(t).with_decorations(false).with_transparent(true).with_taskbar(false).with_resizable(false).with_active(false).with_window_level(WindowLevel::AlwaysOnTop);
        if cfg.dock_enabled {
            let s = dock::window_size(&cfg, screen);
            let pos = match cfg.dock_position.as_str() {
                "left" => at(m.l, m.t),
                "right" => at(m.r, m.t) - vec2(s.x, 0.0),
                _ => at(m.l, m.b) - vec2(0.0, s.y),
            };
            ctx.show_viewport_deferred(vid(DOCK_ID), bare("LaneKit Dock").with_position(pos).with_inner_size(s), |ctx, _| {
                alive(ctx);
                dock::paint(ctx, None);
                pace(ctx);
            });
        } else {
            gone(DOCK_ID);
            fx::DOCK.store(0, Ordering::Relaxed);
        }
        if cfg.notch_enabled {
            let full = cfg.notch_layout == "full_width_bar";
            let s = if full { vec2(screen.x, notch::WINDOW.y) } else { notch::WINDOW };
            let x = match cfg.notch_position.as_str() {
                _ if full => 0.0,
                "top_left" => 0.0,
                "top_right" => screen.x - s.x,
                _ => (screen.x - s.x) / 2.0,
            };
            ctx.show_viewport_deferred(vid(NOTCH_ID), bare("LaneKit Notch").with_position(at(m.l, m.t) + vec2(x, 0.0)).with_inner_size(s).with_drag_and_drop(true), |ctx, _| {
                alive(ctx);
                notch::paint(ctx, false);
                pace(ctx);
            });
        } else {
            gone(NOTCH_ID);
            fx::NOTCH.store(0, Ordering::Relaxed);
        }
        let far = at(-30000, -30000);
        ctx.show_viewport_deferred(vid(OVERLAY_ID), bare("LaneKit Overlay").with_position(far).with_inner_size(screen + vec2(0.0, 1.0 / ppp)), |ctx, _| {
            alive(ctx);
            overlay::paint(ctx, true);
            if fx::OVERLAY.load(Ordering::Relaxed) == 0 {
                adopt("LaneKit Overlay", &fx::OVERLAY, false, &shared::get().cfg.clone());
            }
            pace(ctx);
        });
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
                    platform::see_through(platform::own_window("LaneKit Settings"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                s.paint(ctx, true);
            });
        } else {
            gone(SETTINGS_ID);
        }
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
        let demo_bg = |ctx: &egui::Context| {
            if let Some(t) = wallpaper::thumb(ctx, &wallpaper::Item::Scene(0), 960) {
                ctx.layer_painter(egui::LayerId::background()).image(t.id(), ctx.screen_rect(), theme::UV, egui::Color32::WHITE);
            }
        };
        match self.view.as_str() {
            "" | "settings" => self.settings.paint(ctx, false),
            "dock" => {
                demo_bg(ctx);
                dock::paint(ctx, Some(std::env::var("LANEKIT_HOVER").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0)));
            }
            "notch" | "panel" | "notes" => {
                demo_bg(ctx);
                notch::paint(ctx, true);
            }
            _ => overlay::paint(ctx, false),
        }
        let ready = self.frames > 60 || self.frames > 12 && matches!(self.view.as_str(), "" | "settings");
        if ready && !self.asked {
            self.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let img = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let (Some(i), Some(path)) = (img, &self.shot) {
            let raw: Vec<u8> = i.pixels.iter().flat_map(|p| p.to_array()).collect();
            let ok = image::save_buffer(path, &raw, i.size[0] as u32, i.size[1] as u32, image::ColorType::Rgba8).is_ok();
            std::process::exit(if ok { 0 } else { 1 });
        }
        if self.frames > 1200 {
            std::process::exit(2);
        }
    }
}

fn app_icon() -> egui::IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    let mut fill = |x0: f32, y0: f32, w: f32, h: f32, r: f32, c: [f32; 4]| {
        for y in 0..n {
            for x in 0..n {
                let (fx, fy) = ((x as f32 + 0.5) / n as f32 * 36.0, (y as f32 + 0.5) / n as f32 * 36.0);
                let dx = (x0 + r - fx).max(fx - (x0 + w - r)).max(0.0);
                let dy = (y0 + r - fy).max(fy - (y0 + h - r)).max(0.0);
                let a = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0) * c[3];
                let p = &mut rgba[(y * n + x) * 4..][..4];
                for k in 0..3 {
                    p[k] = (p[k] as f32 * (1.0 - a) + c[k] * a) as u8;
                }
                p[3] = (p[3] as f32).max(a * 255.0) as u8;
            }
        }
    };
    fill(0.0, 0.0, 36.0, 36.0, 8.5, [52.0, 130.0, 255.0, 1.0]);
    let w = [255.0, 255.0, 255.0];
    fill(12.0, 8.0, 12.0, 4.0, 2.0, [w[0], w[1], w[2], 1.0]);
    fill(8.0, 15.5, 5.0, 12.5, 2.0, [w[0], w[1], w[2], 0.65]);
    fill(15.5, 15.5, 5.0, 12.5, 2.0, [w[0], w[1], w[2], 1.0]);
    fill(23.0, 15.5, 5.0, 12.5, 2.0, [w[0], w[1], w[2], 0.65]);
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

/// Made-up windows and numbers, so checks never photograph anything private.
fn demo(view: &str) {
    let mut s = shared::get();
    s.stats = shared::Stats { cpu: 14, ram: 48, battery: Some((85, false)), online: true };
    s.volume = (62, false);
    s.brightness = Some(70);
    s.radios = sys::Radios { wifi: Some(true), bluetooth: Some(true) };
    let f = |l, t, r, b| platform::Rect { l, t, r, b };
    let win = |h: isize, t: &str, e: &str, d: usize, m: bool, r| wm::Win { hwnd: h, title: t.into(), exe: e.into(), icon: format!("C:\\Windows\\System32\\{e}"), desktop: d, minimized: m, frame: r };
    s.wins = vec![
        win(1, "Catatan rapat", "notepad.exe", 0, false, f(120, 120, 1020, 760)),
        win(2, "Unduhan", "explorer.exe", 0, false, f(700, 260, 1700, 900)),
        win(3, "Terminal", "cmd.exe", 0, false, f(300, 420, 1100, 940)),
        win(4, "Kalkulator", "calc.exe", 0, true, f(400, 200, 800, 800)),
        win(5, "Paint", "mspaint.exe", 1, false, f(200, 160, 1500, 900)),
    ];
    s.foreground = 1;
    s.switch = s.wins[..4].to_vec();
    s.sel = 0;
    s.panel = view == "panel" || view == "notes";
    s.notes_page = view == "notes";
    s.ssid = "Rumah 5G".into();
    s.power = Some(1);
    s.media = (view != "notch").then(|| sys::Media { title: "Lagu Contoh".into(), artist: "Musisi Contoh".into(), playing: true, app: "Pemutar".into(), len: 214.0, pos: 63.0, ..Default::default() });
    s.notes = [("Kalender", "Rapat tim", "Mulai 15 menit lagi di ruang 2", "14:45", "calc.exe"), ("Paint", "Gambar tersimpan", "poster-akhir.png", "14:12", "mspaint.exe"), ("Notepad", "Pengingat", "Kirim laporan sebelum jam 5", "13:30", "notepad.exe")].iter().enumerate().map(|(i, (a, t, b, c, e))| notify::Note { id: i as u32 + 1, app: a.to_string(), target: format!("C:\\Windows\\System32\\{e}"), title: t.to_string(), body: b.to_string(), at: c.to_string() }).collect();
    for (t, p) in [("npm run build -- --release", true), ("Rapat dipindah ke jam 3 sore, ruang yang sama.", false), ("https://example.com/panduan", false)] {
        s.clips.push(shared::ClipEntry { item: shared::ClipItem::Text(t.into()), at: "14.05".into(), pinned: p });
    }
    s.ov = match view {
        "mission" => Some(Ov::Mission { grid: false }),
        "missiongrid" => Some(Ov::Mission { grid: true }),
        "search" => Some(Ov::Search),
        "run" => Some(Ov::Run),
        "grid" => Some(Ov::Apps),
        "switcher" => Some(Ov::Switcher),
        "cheat" => Some(Ov::Cheat),
        "wallpaper" => Some(Ov::Wall),
        "clip" => Some(Ov::Clip),
        "draw" => {
            s.screen = Some(std::sync::Arc::new(egui::ColorImage::new([1920, 1080], egui::Color32::from_rgb(38, 70, 96))));
            Some(Ov::Draw)
        }
        _ => None,
    };
    if view == "switcher" {
        s.sel = 1;
    }
    if let Ok(q) = std::env::var("LANEKIT_QUERY") {
        s.query = q;
    }
    drop(s);
    if view == "grid" || view == "search" {
        shared::get().apps = std::sync::Arc::new(["Calculator", "Notepad", "Paint", "Task Manager", "Snipping Tool", "Character Map", "Registry Editor"].iter().zip(["calc.exe", "notepad.exe", "mspaint.exe", "taskmgr.exe", "SnippingTool.exe", "charmap.exe", "..\\regedit.exe"]).map(|(n, e)| icons::App { name: n.to_string(), target: format!("C:\\Windows\\System32\\{e}"), kind: "App" }).collect());
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let after = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if let Some(pid) = after("--guard").and_then(|p| p.parse().ok()) {
        guard::run(pid);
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
        demo(&view);
        let size = match view.as_str() {
            "" | "settings" => settings::SIZE,
            "dock" => vec2(1536.0, 170.0),
            "notch" | "panel" | "notes" => vec2(1100.0, 640.0),
            _ => vec2(1536.0, 864.0),
        };
        ViewportBuilder::default().with_title("LaneKit check").with_inner_size(size).with_decorations(false).with_transparent(true).with_active(false).with_taskbar(false).with_window_level(WindowLevel::AlwaysOnBottom)
    } else {
        let n = guard::recover();
        if n > 0 {
            shared::log('w', format!("last run ended badly: {n} thing(s) put back"));
        }
        guard::spawn();
        ViewportBuilder::default().with_title("LaneKit").with_inner_size([8.0, 8.0]).with_position([-20000.0, -20000.0]).with_decorations(false).with_transparent(true).with_taskbar(false).with_active(false)
    };
    let options = eframe::NativeOptions { viewport: vb, vsync: shot.is_some(), persist_window: false, centered: false, ..Default::default() };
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
            pulse::configure(&cfg);
            if !cfg.onboarded {
                let mut s = shared::get();
                s.settings_open = true;
                s.settings_focus = true;
            }
        }
        Ok(Box::new(Host { shot, frames: 0, view, settings: settings::Settings::new(), asked: false }))
    }))
}

fn already_running() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = platform::wide("Local\\LaneKitShell");
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS
    }
}
