//! The Settings window. Layout and sizes follow reference/original/*.png.

use crate::widgets::Touch as _;
use crate::config::{Config, Launcher, PinnedApp, Remap, Rule};
use crate::theme::{self, alpha, ic, icon, mix, pal, tr};
use crate::widgets::{self as w, button, card, combo, field, heading, pill, reg, row, segmented, semi, slider, stepper, toggle, BLUE, GREEN, INDIGO, ORANGE, PINK, PURPLE, SLATE};
use crate::wm::{self, Action};
use crate::{hotkeys, notch, platform as p, shared, sys, update, wallpaper};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Painter, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

pub const SIZE: Vec2 = vec2(860.0, 622.0);
const SIDE: f32 = 204.5;
/// Search asks for a page this way.
pub static GOTO: AtomicI32 = AtomicI32::new(-1);

/// Pages: theme, wallpaper, notch, dock, workspace, windows, touchpad, shortcuts, plugins, system, log, about, guide, looks and widgets
const NAV: [(&str, &str, &str, &[usize]); 8] = [
    (ic::PALETTE, "Tampilan & Wallpaper", "Appearance & Wallpaper", &[0, 1, LOOKS]),
    (ic::NOTCH, "Notch & Suara", "Notch & Sound", &[2]),
    (ic::DOCK, "Dock", "Dock", &[3]),
    (ic::DESKTOPS, "Workspace & Jendela", "Workspace & Windows", &[4, 5]),
    (ic::TOUCHPAD, "Kontrol & Pintasan", "Controls & Shortcuts", &[6, 7]),
    (ic::PUZZLE, "Plugin", "Plugins", &[8]),
    (ic::GEAR, "Sistem & Log", "System & Log", &[9, 10]),
    (ic::PERSON, "Akun & Lisensi", "Account & License", &[11]),
];
const PAGES: [(&str, &str, &str, &str, &str); 14] = [
    (ic::PALETTE, "Tema & Tampilan", "Theme & Look", "Tema, mode gelap/terang, warna aksen, dan lengkung sudut", "Theme, dark/light mode, accent colour and corners"),
    (ic::DOCK, "Wallpaper", "Wallpaper", "Koleksi wallpaper, transisi, dan ganti otomatis", "Wallpapers, transitions and automatic change"),
    (ic::NOTCH, "Notch & Suara", "Notch & Sound", "Kapsul status di tepi atas dan Control Center", "The status capsule at the top and the Control Center"),
    (ic::DOCK, "Dock", "Dock", "Cara muncul, ukuran, urutan pin, dan titik indikator", "How it appears, its size, pins and indicator dots"),
    (ic::DESKTOPS, "Workspace", "Workspace", "Desktop virtual, animasi, dan Mission Control", "Virtual desktops, animations and Mission Control"),
    (ic::WINDOW, "Jendela & Aturan", "Windows & Rules", "Smart Snap, border fokus, dan aturan per aplikasi", "Smart Snap, focus border and rules per app"),
    (ic::TOUCHPAD, "Touchpad", "Touchpad", "Gestur 3 dan 4 jari di Precision Touchpad", "3 and 4 finger gestures on a Precision Touchpad"),
    (ic::KEYBOARD, "Pintasan & Cari", "Shortcuts & Search", "Pintasan keyboard, peluncur aplikasi, dan alias", "Keyboard shortcuts, app launchers and aliases"),
    (ic::PUZZLE, "Plugin", "Plugins", "Alat tambahan. Nyalakan yang kamu butuhkan", "Extra tools. Turn on what you need"),
    (ic::GEAR, "Sistem", "System", "Bahasa, pembaruan, privasi rekam layar, dan pemulihan", "Language, updates, screen capture privacy and recovery"),
    (ic::PULSE, "Log", "Log", "Apa yang dilakukan LaneKit sejak dibuka", "What LaneKit has done since it started"),
    (ic::PERSON, "Akun & Lisensi", "Account & License", "Tidak ada akun, tidak ada lisensi", "No account and no license"),
    (ic::PALETTE, "Personalisasi", "Personalise", "Enam langkah. Desktop berubah selagi kamu memilih", "Six steps. The desktop changes while you choose"),
    (ic::PICTURE, "Look & Widget", "Looks & Widgets", "Suasana sekali klik, dan kartu kecil di desktop", "A mood in one click, and small cards on the desktop"),
];
const GUIDE: usize = 12;
pub const LOOKS: usize = 13;
/// The steps of the guide: title, what it is good for, and the page with the rest.
const STEPS: [(&str, &str, &str, &str, usize); 6] = [
    ("Tampilan", "The look", "Warna ini dipakai Dock, Notch, dan semua panel. Pilih yang enak dilihat seharian.", "Dock, Notch and every panel use these colours. Pick what is easy on your eyes all day.", 0),
    ("Wallpaper", "Wallpaper", "Gambar paling besar di layarmu, jadi paling terasa bedanya. Klik satu untuk memasangnya.", "The largest picture on your screen changes the mood the most. Click one to apply it.", 1),
    ("Dock", "Dock", "Tempat aplikasi yang sering kamu buka. Di layar kecil, Dock yang menyingkir memberi ruang lebih.", "Home of the apps you open often. On a small screen, a Dock that steps aside leaves more room.", 3),
    ("Notch", "Notch", "Jam dan keadaan PC dalam sekali lirik. Simpan hanya yang benar-benar kamu lihat.", "The time and the state of the PC at a glance. Keep only what you really look at.", 2),
    ("Gerakan & Suara", "Motion & sound", "Gerakan menunjukkan ke mana sesuatu pergi. LaneKit sendiri diam, hanya timer yang berbunyi.", "Motion shows where things go. LaneKit itself is silent, only the timer rings.", 4),
    ("Desktop & Pintasan", "Desktops & shortcuts", "Satu desktop untuk tiap kegiatan, dan empat pintasan yang paling berguna. Klik tombolnya untuk mengganti.", "One desktop for each activity, and the four shortcuts worth learning. Click the keys to change them.", 7),
];
const TOPICS: &[(usize, &str, &str)] = &[
    (0, "Mode warna", "Colour mode"), (0, "Pilihan tema", "Theme choice"), (0, "Warna aksen", "Accent colour"), (0, "Gaya latar Notch", "Notch backdrop"), (0, "Gaya sudut UI", "Corner style"), (0, "Kecepatan animasi", "Animation speed"),
    (1, "Wallpaper hidup", "Live wallpaper"), (1, "Video jadi wallpaper", "Video as wallpaper"), (1, "Efek hujan salju sakura daun kunang-kunang bintang", "Rain snow petals leaves fireflies stars"),
    (1, "Folder wallpaper", "Wallpaper folder"), (1, "Transisi wallpaper", "Wallpaper transition"), (1, "Ganti wallpaper otomatis", "Automatic wallpaper"),
    (2, "Aktifkan Notch", "Turn on the Notch"), (2, "Posisi Notch", "Notch position"), (2, "Jam CPU RAM baterai di Notch", "Clock CPU RAM battery in the Notch"), (2, "Rak sementara di Notch", "Shelf in the Notch"),
    (3, "Posisi Dock", "Dock position"), (3, "Cara munculkan Dock", "How the Dock appears"), (3, "Ukuran ikon Dock", "Dock icon size"), (3, "Pembesaran ikon", "Icon magnification"), (3, "Aplikasi di Dock", "Apps in the Dock"), (3, "Sembunyikan taskbar Windows", "Hide the Windows taskbar"), (3, "Panah aplikasi latar", "Arrow for background apps"),
    (4, "Jumlah desktop awal", "Desktops at start"), (4, "Gaya Mission Control", "Mission Control style"), (4, "Animasi pindah desktop", "Desktop animation"), (4, "Animasi minimize genie", "Genie minimise animation"),
    (5, "Smart Snap", "Smart Snap"), (5, "Border fokus", "Focus border"), (5, "Geser jendela pakai Alt klik", "Move windows with Alt click"), (5, "Padding dan jarak snap", "Snap padding and gap"), (5, "Aturan aplikasi", "App rules"),
    (0, "Gambar anime di Search", "Anime picture in Search"), (0, "Gambar anime di Notch", "Anime picture in the Notch"), (0, "Opasitas dan blur gambar", "Picture opacity and blur"),
    (6, "Gestur touchpad", "Touchpad gestures"),
    (7, "Tombol Win", "Win key"), (7, "Ubah pintasan", "Change shortcuts"), (7, "Alias pencarian", "Search aliases"), (7, "Peluncur aplikasi", "App launchers"),
    (8, "Remap keyboard", "Keyboard remap"), (8, "ZoomIt coret layar", "ZoomIt draw on screen"), (8, "Riwayat clipboard", "Clipboard history"),
    (9, "Bahasa", "Language"), (9, "Mulai saat login", "Start at sign-in"), (9, "Pembaruan otomatis", "Automatic updates"), (9, "Versi LaneKit", "LaneKit version"), (9, "Sembunyikan dari rekam layar", "Hide from screen capture"), (9, "Kembalikan setelan awal", "Reset to defaults"),
    (10, "Log aktivitas", "Activity log"),
    (LOOKS, "Look sekali klik", "One-click looks"), (LOOKS, "Widget jam lagu kebiasaan hitung mundur foto", "Widgets clock song habits countdown photo"), (LOOKS, "Lirik lagu", "Song lyrics"), (LOOKS, "Kebiasaan mingguan", "Weekly habits"), (LOOKS, "Hitung mundur", "Countdown"), (2, "Kartu panggilan Discord", "Discord call card"),
    (GUIDE, "Personalisasi desktop", "Personalise the desktop"),
];

/// Everything Settings can jump to: (page, name, other words).
pub fn index() -> Vec<(usize, String, String)> {
    TOPICS.iter().map(|(p, a, b)| (*p, tr(a, b).to_string(), tr(b, a).to_string())).collect()
}

#[derive(Default)]
struct St {
    page: usize,
    query: String,
    record: Option<String>,
    pin_query: String,
    rule_exe: String,
    alias: (String, String),
    launcher: (String, String, String),
    remap: (String, String),
    log_filter: String,
    tour: Option<usize>,
    guide: Option<Guide>,
    autostart: Option<bool>,
    plugin: usize,
    scroll_top: bool,
}
struct Guide {
    step: usize,
    /// the settings and the wallpaper from when it was opened
    before: Config,
    wall: String,
}
impl St {
    /// Open a page. Only the guide's own buttons leave it open behind another page.
    fn go(&mut self, page: usize, cfg: &Config) {
        (self.page, self.scroll_top) = (page, true);
        self.query.clear();
        if self.record.take().is_some() {
            hotkeys::RECORDING.store(false, Ordering::SeqCst);
        }
        let open = self.guide.take();
        self.guide = (page == GUIDE).then(|| match open {
            Some(g) => Guide { step: 0, ..g },
            None => Guide { step: 0, before: cfg.clone(), wall: p::desktop_wallpaper() },
        });
    }
}
#[derive(Clone)]
pub struct Settings(Arc<Mutex<St>>);

impl Settings {
    pub fn new() -> Self {
        // 12 to 17 are the steps of the guide, 20 the looks
        let tab = std::env::var("LANEKIT_TAB").ok().and_then(|v| v.parse::<usize>().ok()).filter(|p| *p < GUIDE + STEPS.len() || *p == 20).unwrap_or(0);
        let mut st = St { log_filter: "all".into(), ..Default::default() };
        let cfg = shared::get().cfg.clone();
        st.go(if tab == 20 { LOOKS } else { tab.min(GUIDE) }, &cfg);
        if let Some(g) = &mut st.guide {
            g.step = tab - GUIDE;
        }
        Self(Arc::new(Mutex::new(st)))
    }

    pub fn paint(&self, ctx: &egui::Context, live: bool) {
        let mut st = self.0.lock().unwrap();
        let st = &mut *st;
        let before = shared::get().cfg.clone();
        let g = GOTO.swap(-1, Ordering::SeqCst);
        if g >= 0 {
            st.go(g as usize, &before);
        }
        // a guide that was closed starts anew the next time
        if st.guide.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            st.go(0, &before);
        }
        let mut cfg = before.clone();
        if live && !cfg.onboarded && st.tour.is_none() {
            st.tour = Some(0);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let c = pal();
            let r = ctx.screen_rect();
            ui.painter().rect(r, CornerRadius::same(14), c.bg, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_min_max(r.min + vec2(1.0, 1.0), pos2(r.left() + SIDE, r.bottom() - 1.0)), CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, c.side);
            ui.painter().vline(r.left() + SIDE, r.top() + 1.0..=r.bottom() - 1.0, Stroke::new(1.0_f32, c.border));
            header(ctx, ui, r, st, &mut cfg);
            sidebar(ctx, ui, Rect::from_min_size(r.min, vec2(SIDE, r.height())), st, &mut cfg);
            let mut body = Rect::from_min_max(pos2(r.left() + SIDE + 1.0, r.top() + 53.0), r.max - vec2(3.0, 9.0));
            let foot = st.guide.is_some() && st.query.trim().is_empty();
            if foot {
                body.max.y -= FOOT;
            }
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body);
            let mut sa = egui::ScrollArea::vertical().id_salt(("page", st.page, st.query.is_empty())).auto_shrink([false, false]);
            if std::mem::take(&mut st.scroll_top) {
                sa = sa.vertical_scroll_offset(0.0);
            }
            if let Some(o) = std::env::var("LANEKIT_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()).filter(|_| !live) {
                sa = sa.vertical_scroll_offset(o);
            }
            sa.show(&mut child, |ui| {
                egui::Frame::NONE.inner_margin(egui::Margin { left: 20, right: 18, top: 0, bottom: 26 }).show(ui, |ui| {
                    ui.set_width(SIZE.x - SIDE - 42.0);
                    if st.query.trim().is_empty() { page(ctx, ui, st, &mut cfg) } else { results(ui, st, &cfg) }
                });
            });
            if foot {
                guide_foot(ctx, ui, Rect::from_min_size(body.left_bottom(), vec2(body.width(), FOOT + 8.0)), st, &cfg);
            }
            if let Some(i) = st.tour {
                tour(ctx, ui, r, st, i, &mut cfg);
            }
        });
        if cfg != before && live {
            shared::apply_soon(cfg);
        }
    }
}

fn header(ctx: &egui::Context, ui: &mut Ui, r: Rect, st: &mut St, cfg: &mut Config) {
    let c = pal();
    let pa = ui.painter().clone();
    let bar = Rect::from_min_size(r.min, vec2(r.width(), 52.0));
    let drag = ui.touch(bar, Id::new("title"), Sense::drag());
    if drag.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    pa.hline(r.left() + SIDE..=r.right() - 1.0, r.top() + 52.0, Stroke::new(1.0_f32, c.border));
    let pg = PAGES[st.page];
    let (t, s) = if st.query.trim().is_empty() { (tr(pg.1, pg.2), tr(pg.3, pg.4)) } else { (tr("Hasil pencarian", "Search results"), tr("Klik satu untuk membukanya", "Click one to open it")) };
    pa.text(pos2(r.left() + SIDE + 17.5, r.top() + 18.5), Align2::LEFT_CENTER, t, semi(16.0), c.text);
    pa.text(pos2(r.left() + SIDE + 17.5, r.top() + 37.0), Align2::LEFT_CENTER, s, reg(11.0), c.sub);
    let round = |x: f32, g: &str, tip: &str, id: &str| {
        let q = Rect::from_center_size(pos2(r.left() + x, r.top() + 25.8), Vec2::splat(26.4));
        let res = ui.touch(q, Id::new(id), Sense::click());
        ui.painter().circle(q.center(), 13.2, if res.hovered() { mix(c.raised, c.text, 0.12) } else { mix(c.bg, c.raised, 0.75) }, Stroke::new(1.0_f32, mix(c.border, c.text, 0.04)));
        icon(ui.painter(), q.center(), g, 9.0, c.text);
        res.on_hover_text(tip).clicked()
    };
    if ((0..9).contains(&st.page) || st.page == LOOKS) && round(763.0, ic::RESET, tr("Kembalikan halaman ini ke awal", "Reset this page"), "reset") {
        reset_page(st.page, cfg);
    }
    if round(797.6, ic::MIN, "Minimize", "min") {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    if round(830.4, ic::CLOSE, tr("Tutup. LaneKit tetap jalan", "Close. LaneKit keeps running"), "close") {
        shared::get().settings_open = false;
        if st.guide.is_some() {
            st.go(0, cfg);
        }
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }
}

/// Put the fields of one page back to their defaults.
fn reset_page(page: usize, cfg: &mut Config) {
    let keys: &[&str] = match page {
        0 => &["theme", "color_mode", "accent_source", "custom_accent_hex", "corner_style", "motion_speed", "animations", "notch_backdrop", "search_pic", "notch_pic"],
        1 => &["wallpaper_transition", "wallpaper_picker", "wallpaper_auto_rotate", "wallpaper_daylight", "sun_city", "daylight_shell", "live_effect", "live_amount", "live_speed", "live_wind", "live_left", "live_dim", "live_fps", "live_rate", "live_volume", "live_battery"],
        2 => &["notch_enabled", "notch_visibility", "notch_position", "notch_layout", "low_battery_always_show", "low_battery_threshold", "show_battery", "show_network", "show_clock", "show_cpu", "show_ram", "show_music", "notch_size", "notch_shape", "notch_left", "notch_right", "clock_style", "clock_date", "notch_scroll", "live_song", "live_charge", "quick_buttons", "hover_expand", "rack", "notifications", "notif_quiet", "call_card"],
        3 => &["dock_enabled", "hide_taskbar", "dock_position", "reveal_mode", "smart_dodge_dwell_ms", "hide_delay_ms", "win_summon_timeout_secs", "smart_dodge_idle_hide", "generic_icons", "icon_style", "icon_size", "magnification", "magnified_size", "show_indicators", "show_trash", "show_running", "dock_previews", "dock_badges", "pinned"],
        4 => &["initial_count", "remember_focus", "wrap_around", "show_badge", "transition", "overview_style", "dock_all_desktops", "dock_bring", "app_animation", "shortcut_instant_switch", "mission_all_desktops"],
        5 => &["smart_snap", "snap_layout_mode", "snap_down_action", "snap_center_size", "snap_gap_px", "fullscreen_padding", "padding_top_px", "padding_bottom_px", "padding_left_px", "padding_right_px", "focus_border", "alt_drag", "default_placement"],
        6 => &["touchpad_enabled", "three_finger_horizontal", "four_finger_horizontal", "natural_desktop_swipe", "vertical_mission_control", "auto_takeover_windows_gestures", "three_finger_down", "four_finger_down"],
        7 => &["shortcuts_enabled", "solo_win", "volume_hud", "block_taskbar_keys", "win_number", "block_win_m", "block_win_z", "intercept_win_q", "intercept_win_s", "intercept_win_r", "intercept_win_a", "intercept_win_i", "intercept_win_n", "intercept_capture", "keys"],
        LOOKS => &["widgets", "widget_places", "count_name", "count_from", "count_to", "photo", "lyrics"],
        _ => &["plugin_clipboard", "clipboard_max", "plugin_zoom", "plugin_remap"],
    };
    let (mut v, d) = (serde_json::to_value(&*cfg).unwrap(), serde_json::to_value(Config::default()).unwrap());
    for k in keys {
        v[*k] = d[*k].clone();
    }
    if let Ok(n) = serde_json::from_value(v) {
        *cfg = n;
    }
}

fn sidebar(ctx: &egui::Context, ui: &mut Ui, r: Rect, st: &mut St, cfg: &mut Config) {
    let c = pal();
    ui.painter().text(r.min + vec2(15.0, 24.4), Align2::LEFT_CENTER, "LaneKit", semi(16.0), c.text);
    ui.painter().text(r.min + vec2(15.0, 39.8), Align2::LEFT_CENTER, tr("Pengaturan", "Settings"), reg(10.0), c.sub);
    let q = Rect::from_min_size(r.min + vec2(12.0, 53.0), vec2(179.6, 27.6));
    ui.painter().rect(q, 6.0, mix(c.side, c.text, 0.02), Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    icon(ui.painter(), q.left_center() + vec2(15.5, 0.0), ic::SEARCH, 10.5, c.sub);
    let e = egui::TextEdit::singleline(&mut st.query).id(Id::new("set-q")).frame(false).font(reg(11.0)).text_color(c.text).hint_text(egui::RichText::new(tr("Cari... (Ctrl+F)", "Search... (Ctrl+F)")).color(c.sub)).margin(Vec2::ZERO).vertical_align(egui::Align::Center);
    let res = ui.put(Rect::from_min_max(q.min + vec2(26.0, 2.0), q.max - vec2(6.0, 2.0)), e);
    if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
        res.request_focus();
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.query.clear();
    }
    for (i, (g, a, b, pages)) in NAV.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(10.4, 87.6 + 40.0 * i as f32), vec2(183.2, 36.0));
        let on = pages.contains(&st.page) && st.query.trim().is_empty();
        let res = ui.touch(q, Id::new(("nav", i)), Sense::click());
        if on {
            ui.painter().rect(q, 10.0, c.raised, Stroke::new(1.0_f32, mix(c.raised, c.text, 0.08)), StrokeKind::Inside);
            ui.painter().rect_filled(Rect::from_center_size(q.left_center() + vec2(4.2, 0.0), vec2(2.8, 15.0)), 1.4, c.accent);
        } else if res.hovered() {
            ui.painter().rect_filled(q, 10.0, alpha(c.raised, 0.55));
        }
        icon(ui.painter(), q.left_center() + vec2(20.0, 0.0), g, 14.5, if on { c.text } else { mix(c.sub, c.text, 0.4) });
        ui.painter().text(q.left_center() + vec2(38.4, -0.5), Align2::LEFT_CENTER, tr(a, b), if on { semi(12.0) } else { reg(12.0) }, if on { c.text } else { mix(c.sub, c.text, 0.55) });
        if res.clicked() {
            st.go(pages[0], cfg);
        }
    }
    for (k, (x, up, bw, g, t)) in [(0.0, 160.0, 76.0, ic::VIDEO, tr("Tutorial", "Tour")), (82.0, 160.0, 101.6, ic::PALETTE, tr("Personalisasi", "Personalise")), (0.0, 126.0, 183.6, ic::KEYBOARD, tr("Pintasan", "Shortcuts"))].into_iter().enumerate() {
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(r.left() + 10.4 + x, r.bottom() - up), vec2(bw, 28.0))));
        if button(&mut u, g, t, bw).clicked() {
            match k {
                0 => st.tour = Some(0),
                1 => st.go(GUIDE, cfg),
                _ => wm::send(Action::Cheat),
            }
        }
    }
    let q = Rect::from_min_size(pos2(r.left() + 10.4, r.bottom() - 91.0), vec2(183.6, 49.6));
    ui.painter().rect(q, 10.0, mix(c.side, c.text, 0.09), Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    theme::logo(ui.painter(), Rect::from_min_size(q.min + vec2(9.0, 10.8), Vec2::splat(28.0)), 1.0);
    ui.painter().text(q.min + vec2(45.0, 17.6), Align2::LEFT_CENTER, "LaneKit", semi(11.0), c.text);
    ui.painter().text(q.min + vec2(45.0, 31.6), Align2::LEFT_CENTER, format!("v{}", env!("CARGO_PKG_VERSION")), reg(10.0), c.sub);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(q.min, q.max - vec2(8.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if pill(&mut u, tr("Semua fitur", "All features"), theme::hex(0x12A575), Color32::WHITE).clicked() {
        st.go(11, cfg);
    }
    let y = r.bottom() - 21.5;
    // the language is always one click away
    let q = Rect::from_min_size(pos2(r.left() + 10.4, y - 12.0), vec2(112.0, 24.0));
    ui.painter().rect(q, 10.0, c.seg, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    let to = if cfg.language == "en" { 1.0 } else { 0.0 };
    let at = crate::motion::value(ctx, Id::new("lang"), to, crate::motion::Feel::Quick, false);
    let half = Rect::from_min_size(q.min + vec2(2.0 + at * 54.0, 2.0), vec2(54.0, 20.0));
    ui.painter().rect_filled(half, 6.0, c.seg_on);
    for (i, (k, t, tip)) in [("id", "ID", "Bahasa Indonesia"), ("en", "EN", "English")].into_iter().enumerate() {
        let b = Rect::from_min_size(q.min + vec2(2.0 + i as f32 * 54.0, 2.0), vec2(54.0, 20.0));
        let res = ui.touch(b, Id::new(("lang", k)), Sense::click());
        ui.painter().text(b.center(), Align2::CENTER_CENTER, t, semi(10.0), if cfg.language == k { c.text } else { c.sub });
        if res.on_hover_text(tip).clicked() {
            cfg.language = k.into();
        }
    }
    for (x, g, tip, k) in [(145.0, ic::RESET, tr("Mulai ulang LaneKit", "Restart LaneKit"), 0), (179.6, ic::POWER, tr("Tutup LaneKit. Windows kembali seperti semula", "Quit LaneKit. Windows goes back to normal"), 1)] {
        let q = Rect::from_center_size(pos2(r.left() + x, y), Vec2::splat(24.0));
        let res = ui.touch(q, Id::new(("bottom", k)), Sense::click());
        if res.hovered() {
            ui.painter().rect_filled(q, 6.0, c.raised);
        }
        icon(ui.painter(), q.center(), g, 12.0, c.sub);
        if res.on_hover_text(tip).clicked() {
            if k == 0 {
                p::restart();
            }
            shared::get().quit = true;
            ctx.request_repaint_of(egui::ViewportId::ROOT);
        }
    }
}

fn results(ui: &mut Ui, st: &mut St, cfg: &Config) {
    let q = st.query.trim().to_lowercase();
    let mut hits: Vec<(f32, usize, String)> = index().into_iter().map(|(p, a, b)| (crate::finder::score(&a, &q).max(crate::finder::score(&b, &q) * 0.8), p, a)).filter(|h| h.0 > 0.0).collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    heading(ui, &format!("{} {}", hits.len(), tr("hasil", "results")));
    if hits.is_empty() {
        ui.label(egui::RichText::new(tr("Tidak ketemu. Coba kata lain, misalnya \"ikon\" atau \"desktop\".", "Nothing found. Try another word, such as \"icon\" or \"desktop\".")).color(pal().sub));
        return;
    }
    card(ui, |ui| {
        for (_, p, t) in hits {
            row(ui, (BLUE, PAGES[p].0), &t, tr(PAGES[p].1, PAGES[p].2), "", |ui| {
                if button(ui, ic::RIGHT, tr("Buka", "Open"), 82.0).clicked() {
                    st.go(p, cfg);
                }
            });
        }
    });
}

fn page(ctx: &egui::Context, ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    if let Some(n) = NAV.iter().find(|n| n.3.contains(&st.page) && n.3.len() > 1) {
        tabs(ui, st, n.3);
        ui.add_space(-3.0);
    }
    match st.page {
        0 => theme_page(ctx, ui, cfg),
        1 => wall_page(ctx, ui, cfg),
        2 => notch_page(ctx, ui, cfg),
        3 => dock_page(ctx, ui, st, cfg),
        4 => workspace_page(ui, cfg),
        5 => window_page(ui, st, cfg),
        6 => touchpad_page(ui, cfg),
        7 => shortcut_page(ctx, ui, st, cfg),
        8 => plugin_page(ui, st, cfg),
        9 => system_page(ui, st, cfg),
        10 => log_page(ui, st),
        GUIDE => guide_page(ctx, ui, st, cfg),
        LOOKS => looks_page(ctx, ui, cfg),
        _ => about_page(ui),
    }
}

fn tabs(ui: &mut Ui, st: &mut St, pages: &[usize]) {
    let c = pal();
    ui.add_space(19.4);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter().rect(r, 10.0, c.card, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    let w = (r.width() - 6.0) / pages.len() as f32;
    for (i, p) in pages.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(3.0 + i as f32 * w, 3.0), vec2(w, r.height() - 6.0));
        let res = ui.touch(q, Id::new(("tab", p)), Sense::click());
        let on = *p == st.page;
        if on {
            ui.painter().rect(q, 6.0, mix(c.card, c.accent, if c.dark { 0.21 } else { 0.14 }), Stroke::new(1.0_f32, mix(c.card, c.accent, 0.62)), StrokeKind::Inside);
        } else if res.hovered() {
            ui.painter().rect_filled(q, 6.0, alpha(c.raised, 0.6));
        }
        let fg = if on { c.text } else { c.sub };
        let g = ui.painter().layout_no_wrap(tr(PAGES[*p].1, PAGES[*p].2).into(), if on { semi(12.0) } else { reg(12.0) }, fg);
        let x = q.center().x - (g.size().x + 18.0) / 2.0;
        icon(ui.painter(), pos2(x + 5.0, q.center().y), PAGES[*p].0, 11.5, fg);
        ui.painter().galley(pos2(x + 18.0, q.center().y - g.size().y / 2.0 - 0.5), g, fg);
        if res.clicked() {
            st.page = *p;
            st.scroll_top = true;
            st.record = None; // the key button that would notice is not drawn any more
            hotkeys::RECORDING.store(false, Ordering::SeqCst);
        }
    }
}

// ---------------------------------------------------------------- previews

fn scene(ctx: &egui::Context, pa: &Painter, r: Rect, radius: f32) {
    let it = wallpaper::Item::Scene(0);
    match wallpaper::thumb(ctx, &it, 960) {
        Some(t) => theme::image(pa, r, t.id(), radius, Color32::WHITE, theme::cover_uv(t.size_vec2(), r)),
        None => { pa.rect_filled(r, radius, theme::hex(0x5E9AA3)); }
    }
}
fn fake_stats() -> shared::Stats {
    shared::Stats { cpu: 14, ram: 48, battery: Some((85, false)), online: true }
}
fn mini_notch(pa: &Painter, r: Rect, k: f32, cfg: &Config, icons_only: bool) {
    let c = pal();
    let h = if icons_only { 17.0 } else { notch::H * k };
    let show = Config { show_cpu: cfg.show_cpu && !icons_only, show_ram: cfg.show_ram && !icons_only, clock_date: cfg.clock_date && !icons_only, ..cfg.clone() };
    let time = notch::when(cfg);
    let time = if show.clock_date { format!("{}  {}", time.0, time.1) } else { time.1 };
    let facts = notch::Facts { st: &fake_stats(), media: None, art: None, clock: &time, bt: false, focus: None, call: None, mute: None, shelf: 0, timer: None, time: None };
    let s = h / notch::H;
    let w = if cfg.notch_size == "wide" && !icons_only { crate::control::W * s } else { notch::status(pa, r, s, &show, &facts, c.text, false).max(60.0 * s) };
    let x = match cfg.notch_position.as_str() { "top_left" => r.left() + 10.0, "top_right" => r.right() - w - 10.0, _ => r.center().x - w / 2.0 };
    let island = cfg.notch_shape == "island";
    let mut q = Rect::from_min_size(pos2(x, r.top() + if island { 5.0 * s } else { 0.0 }), vec2(w, h));
    if cfg.notch_layout == "full_width_bar" {
        q = Rect::from_min_size(r.min, vec2(r.width(), h));
        pa.rect_filled(q, CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, c.shell);
    } else if island {
        pa.rect_filled(q, h * 0.45, c.shell);
    } else {
        notch::capsule(pa, q, h * 0.36, c.shell);
    }
    notch::status(pa, q, s, &show, &facts, c.text, true);
}
/// The Dock in small: launcher, divider, apps. `zoomed` is the app under an imaginary pointer.
fn mini_dock(pa: &Painter, r: Rect, s: f32, pos: &str, zoomed: Option<usize>, max: f32) {
    let c = pal();
    let big = s > 14.0;
    let t = ["peramban", "berkas", "terminal", "musik", "setelan", "sampah"];
    let t: Vec<_> = if big { t.to_vec() } else { [0, 1, 2, 4].iter().map(|i| t[*i]).collect() };
    let side = pos != "bottom";
    let (gap, pad, th) = if big { (s * 0.38, s * 0.42, s * 1.6) } else { (s * 0.44, s * 0.68, s * if side { 1.5 } else { 2.2 }) };
    let sizes: Vec<f32> = (0..t.len()).map(|i| s + (max - s) * zoomed.map(|z| crate::dock::zoom((z as f32 - i as f32).abs() * 0.8)).unwrap_or(0.0)).collect();
    let lead = if side { 0.0 } else { s + gap * 2.0 };
    let len = 2.0 * pad + lead + sizes.iter().sum::<f32>() + gap * (t.len() - 1) as f32;
    let off = if big { 11.0 } else { 7.0 };
    let bar = match pos {
        "left" => Rect::from_center_size(pos2(r.left() + off + th / 2.0, r.center().y), vec2(th, len)),
        "right" => Rect::from_center_size(pos2(r.right() - off - th / 2.0, r.center().y), vec2(th, len)),
        _ => Rect::from_center_size(pos2(r.center().x, r.bottom() - off - th / 2.0), vec2(len, th)),
    };
    theme::panel(pa, bar, (th * 0.33) as u8, c.shell, alpha(c.text, 0.13));
    let mut a = (if side { bar.top() } else { bar.left() }) + pad;
    if !side {
        theme::art(pa, Rect::from_center_size(pos2(a + s / 2.0, bar.center().y), Vec2::splat(s)), "aplikasi", 1.0);
        pa.vline(a + s + gap, bar.center().y - s * 0.45..=bar.center().y + s * 0.45, Stroke::new(1.0_f32, alpha(c.text, 0.16)));
        a += lead;
    }
    for (i, g) in t.into_iter().enumerate() {
        let k = sizes[i];
        let q = if side { Rect::from_center_size(pos2(bar.center().x, a + k / 2.0), Vec2::splat(k)) } else { Rect::from_min_size(pos2(a, bar.center().y + s / 2.0 - k), Vec2::splat(k)) };
        theme::art(pa, q, g, 1.0);
        if i < 3 {
            let d = if side { pos2(bar.left() + 2.4, q.center().y) } else { pos2(q.center().x, bar.bottom() - if big { 3.4 } else { 3.8 }) };
            pa.circle_filled(d, if big { 1.4 } else { 1.0 }, if side { alpha(theme::GREEN, 0.0) } else { theme::GREEN });
        }
        a += k + gap;
    }
}
/// The wide Dock of the theme preview: five icons in the middle of a long bar.
fn theme_dock(pa: &Painter, r: Rect) {
    let c = pal();
    let bar = Rect::from_center_size(pos2(r.center().x, r.bottom() - 25.4), vec2(280.0, 30.4));
    theme::panel(pa, bar, 10, c.shell, alpha(c.text, 0.13));
    let t = ["peramban", "berkas", "terminal", "musik", "setelan"];
    for (i, g) in t.into_iter().enumerate() {
        let q = Rect::from_center_size(pos2(bar.center().x + (i as f32 - 2.0) * 25.0, bar.center().y - 1.6), Vec2::splat(17.6));
        theme::art(pa, q, g, 1.0);
        if i == 3 {
            pa.circle_filled(pos2(q.center().x, bar.bottom() - 3.4), 1.3, c.accent);
        }
    }
}
fn mini_window(pa: &Painter, r: Rect) {
    theme::panel(pa, r, 6, Color32::from_rgba_unmultiplied(56, 60, 82, 214), Color32::from_white_alpha(16));
    for (i, c) in [theme::RED, theme::ORANGE, theme::GREEN].into_iter().enumerate() {
        pa.circle_filled(r.min + vec2(7.0 + i as f32 * 6.0, 6.5), 1.7, c);
    }
}
fn preview(ui: &mut Ui, title: &str, tag: &str, h: f32, draw: impl FnOnce(&Painter, Rect)) {
    let c = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 39.0 + h + 18.0), Sense::hover());
    ui.painter().text(r.min + vec2(0.0, 17.6), Align2::LEFT_CENTER, title.to_uppercase(), semi(10.0), c.sub);
    let g = ui.painter().layout_no_wrap(tag.into(), semi(10.0), c.text);
    let q = Rect::from_min_size(pos2(r.right() - g.size().x - 14.0, r.top() + 7.6), g.size() + vec2(14.0, 6.0));
    ui.painter().rect(q, q.height() / 2.0, mix(c.card, c.accent, 0.2), Stroke::new(1.0_f32, mix(c.card, c.accent, 0.5)), StrokeKind::Inside);
    ui.painter().galley(q.center() - g.size() / 2.0, g, c.text);
    let v = Rect::from_min_size(r.min + vec2(0.0, 39.0), vec2(r.width(), h));
    scene(ui.ctx(), ui.painter(), v, 9.0);
    draw(&ui.painter().with_clip_rect(v), v);
    ui.data_mut(|d| d.insert_temp(Id::new("first-row"), false));
}

type Choice<'a> = (&'a str, &'a str, &'a str);
/// Three pictures to choose from.
fn choices(ui: &mut Ui, title: &str, info: &str, val: &mut String, opts: &[Choice], draw: impl Fn(&Painter, Rect, &str)) {
    let c = pal();
    w::line(ui);
    let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    let tw = theme::text(ui.painter(), h.left_center(), Align2::LEFT_CENTER, title, semi(12.0), c.text, 400.0);
    w::info(ui, pos2(h.left() + tw + 15.0, h.center().y), title, info);
    let gap = 14.4;
    let cw = (h.width() - gap * (opts.len() - 1) as f32) / opts.len() as f32;
    let (r, _) = ui.allocate_exact_size(vec2(h.width(), 82.4 + 52.0), Sense::hover());
    for (i, (k, a, b)) in opts.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2(i as f32 * (cw + gap), 2.0), vec2(cw, 82.4));
        let res = ui.touch(q.expand2(vec2(0.0, 2.0)), ui.id().with(("ch", title, k)), Sense::click());
        let on = val == k;
        scene(ui.ctx(), ui.painter(), q, 8.0);
        draw(&ui.painter().with_clip_rect(q), q, k);
        if on || res.hovered() {
            ui.painter().rect_stroke(q.expand(3.6), CornerRadius::same(14), Stroke::new(if on { 1.8_f32 } else { 1.0 }, if on { c.accent } else { c.off }), StrokeKind::Inside);
        }
        ui.painter().text(pos2(q.center().x, q.bottom() + 16.4), Align2::CENTER_CENTER, a, if on { semi(12.0) } else { reg(12.0) }, if on { c.text } else { mix(c.sub, c.text, 0.5) });
        ui.painter().text(pos2(q.center().x, q.bottom() + 32.6), Align2::CENTER_CENTER, b, reg(10.0), if on { mix(c.sub, c.text, 0.6) } else { c.sub });
        if res.clicked() {
            *val = k.to_string();
        }
    }
}

// --------------------------------------------- rows the guide shows as well

fn colour_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (ORANGE, ic::SUN), tr("Mode Warna", "Colour mode"), tr("Berlaku untuk Dock, Notch, dan semua panel", "For the Dock, Notch and every panel"), tr("\"Ikuti Windows\" berubah sendiri saat kamu ganti mode di Windows.", "\"Follow Windows\" changes by itself when you switch mode in Windows."), |ui| segmented(ui, &mut cfg.color_mode, &[("auto", tr("Ikuti Windows", "Follow Windows")), ("dark", tr("Gelap", "Dark")), ("light", tr("Terang", "Light"))]));
}
/// Every theme as a small card, `ch` high.
fn themes(ui: &mut Ui, cfg: &mut Config, ch: f32) {
    let c = pal();
    w::line(ui);
    let (h, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let tw = theme::text(ui.painter(), h.left_center(), Align2::LEFT_CENTER, tr("Pilihan Tema", "Themes"), semi(12.0), c.text, 200.0);
    w::info(ui, pos2(h.left() + tw + 15.0, h.center().y), "themes", tr("Tema mengatur warna latar. Warna aksen bisa ikut tema atau Windows.", "A theme sets the background colours. The accent can follow the theme or Windows."));
    let (gx, gy) = (10.6, 10.0);
    let cw = (h.width() - 2.0 * gx) / 3.0;
    let rows = theme::PRESETS.len().div_ceil(3) as f32;
    let (r, _) = ui.allocate_exact_size(vec2(h.width(), rows * (ch + gy) + 2.0), Sense::hover());
    for (i, t) in theme::PRESETS.iter().enumerate() {
        let q = Rect::from_min_size(r.min + vec2((i % 3) as f32 * (cw + gx), (i / 3) as f32 * (ch + gy)), vec2(cw, ch));
        let res = ui.touch(q, Id::new(("theme", i)), Sense::click());
        let on = cfg.theme == t.0;
        let (bg, ac) = (theme::hex(t.4), theme::hex(t.5));
        ui.painter().rect(q, 10.0, mix(bg, ac, if t.0 == "pure" { 0.0 } else { 0.05 }), Stroke::new(if on { 1.8_f32 } else { 1.0 }, if on { ac } else { mix(bg, Color32::WHITE, if res.hovered() { 0.28 } else { 0.13 }) }), StrokeKind::Inside);
        let s = Rect::from_center_size(q.left_center() + vec2(27.0, 0.0), vec2(33.0, 33.0));
        ui.painter().rect(s, 6.0, mix(bg, Color32::BLACK, 0.35), Stroke::new(1.0_f32, mix(bg, Color32::WHITE, 0.12)), StrokeKind::Inside);
        ui.painter().rect_filled(Rect::from_min_size(s.min + vec2(5.0, 5.4), vec2(23.0, 11.6)), 3.6, ac);
        ui.painter().rect_filled(Rect::from_min_size(s.min + vec2(5.0, 21.0), vec2(23.0, 7.0)), 2.6, mix(bg, Color32::WHITE, 0.1));
        theme::text(ui.painter(), q.left_center() + vec2(54.0, -8.6), Align2::LEFT_CENTER, t.3, semi(12.0), Color32::WHITE, cw - 82.0);
        theme::text(ui.painter(), q.left_center() + vec2(54.0, 8.0), Align2::LEFT_CENTER, tr(t.1, t.2), reg(10.0), Color32::from_gray(172), cw - 62.0);
        if on {
            let b = Rect::from_min_size(q.right_top() + vec2(-22.0, 7.0), Vec2::splat(15.4));
            ui.painter().rect_filled(b, 6.0, ac);
            icon(ui.painter(), b.center(), ic::CHECK, 8.6, Color32::WHITE);
        }
        if res.clicked() {
            cfg.theme = t.0.into();
        }
    }
}
fn accent_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (PURPLE, ic::PALETTE), tr("Warna Aksen", "Accent colour"), tr("Untuk tombol aktif, garis, dan sorotan", "For active buttons, lines and highlights"), "", |ui| {
        segmented(ui, &mut cfg.accent_source, &[("system", "Windows"), ("theme", tr("Tema", "Theme")), ("custom", tr("Sendiri", "Custom"))]);
        if cfg.accent_source == "custom" {
            let mut col = crate::config::parse_hex(&cfg.custom_accent_hex).unwrap_or(theme::hex(0x0A84FF));
            if ui.color_edit_button_srgba(&mut col).changed() {
                cfg.custom_accent_hex = format!("#{:02X}{:02X}{:02X}", col.r(), col.g(), col.b());
            }
        }
    });
}
fn speed_rows(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (BLUE, ic::BOLT), tr("Kecepatan Animasi", "Animation speed"), "", tr("Seimbang = sama dengan durasi asli yang diukur dari video resmi.", "Balanced = the durations measured from the official clips."), |ui| segmented(ui, &mut cfg.motion_speed, &[("snappy", tr("Cepat", "Fast")), ("balanced", tr("Seimbang", "Balanced")), ("relaxed", tr("Santai", "Calm"))]));
    row(ui, (PURPLE, ic::PLAY), tr("Efek Animasi", "Animation effects"), match cfg.animations.as_str() {
        "on" => tr("Semua efek jalan, apa pun setelan Windows", "All effects play, whatever Windows says"),
        "off" => tr("Semua gerakan mati", "Nothing moves"),
        _ if p::animations_enabled() => tr("Mengikuti Windows: nyala", "Follows Windows: on"),
        _ => tr("Mengikuti Windows: efek layar penuh mati", "Follows Windows: full-screen effects are off"),
    }, tr("Efek layar penuh = geser desktop, genie, dan jendela menutup.", "Full-screen effects = desktop slide, genie and closing windows."), |ui| segmented(ui, &mut cfg.animations, &[("auto", tr("Ikut Windows", "As Windows")), ("on", tr("Nyala", "On")), ("off", tr("Mati", "Off"))]));
}
/// The first `most` wallpapers of the collection.
fn pictures(ctx: &egui::Context, ui: &mut Ui, cfg: &Config, most: usize) {
    let lib = wallpaper::library();
    let gap = 10.0;
    let cw = (ui.available_width() - 3.0 * gap) / 4.0;
    let ch = cw * 9.0 / 16.0;
    let n = lib.len().min(most);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), n.div_ceil(4) as f32 * (ch + 26.0) + 12.0), Sense::hover());
    for (i, it) in lib.iter().take(n).enumerate() {
        let q = Rect::from_min_size(r.min + vec2((i % 4) as f32 * (cw + gap), 10.0 + (i / 4) as f32 * (ch + 26.0)), vec2(cw, ch));
        let res = ui.touch(q, Id::new(("lib", i)), Sense::click());
        let c = pal();
        match wallpaper::thumb(ctx, it, 320) {
            Some(t) => theme::image(ui.painter(), q, t.id(), 10.0, Color32::WHITE, theme::cover_uv(t.size_vec2(), q)),
            None => { ui.painter().rect_filled(q, 10.0, c.raised); }
        }
        if it.moves() {
            wallpaper::play_sign(ui.painter(), q, 1.0);
        }
        let on = cfg.current_wallpaper == it.key();
        if on || res.hovered() {
            ui.painter().rect_stroke(q.expand(3.0), CornerRadius::same(13), Stroke::new(1.8_f32, if on { c.accent } else { c.off }), StrokeKind::Inside);
        }
        theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 12.0), Align2::CENTER_CENTER, &it.name(), reg(10.0), if on { c.text } else { c.sub }, cw);
        let tip = tr("Klik untuk memasang", "Click to apply");
        if res.on_hover_text(it.credit().map_or(tip.into(), |by| format!("{tip}\n{by}"))).clicked() {
            wm::send(Action::WallSet(i));
        }
    }
}
fn light_rows(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (ORANGE, ic::SUN), tr("Pemandangan Ikut Jam Asli", "Landscapes follow the hour"), tr("14 pemandangan buatan LaneKit berubah pelan dari pagi sampai malam", "The 14 landscapes LaneKit paints change slowly from morning to night"), tr("Letak matahari dihitung dari jam, negara di Windows, dan zona waktumu. Tidak ada yang ditanya ke internet dan lokasimu tidak dibaca. Wallpaper foto dan lukisan tidak diubah.", "The sun is worked out from the clock, the country set in Windows and your time zone. Nothing is asked from the internet and your location is never read. Photos and paintings stay as they are."), |ui| { toggle(ui, &mut cfg.wallpaper_daylight); });
    row(ui, (BLUE, ic::CLOCK), tr("Kota untuk Matahari", "City for the sun"), tr("Dipakai untuk jam terbit dan terbenam", "Used for sunrise and sunset"), tr("Otomatis memakai negara dan zona waktu di Windows. Lokasi PC tidak pernah dibaca.", "Automatic uses the country and time zone set in Windows. The place of the PC is never read."), |ui| {
        let list: Vec<(String, String)> = std::iter::once((String::new(), tr("Otomatis", "Automatic").to_string())).chain(crate::day::CITIES.iter().map(|c| (c.0.to_string(), c.0.to_string()))).collect();
        w::combo(ui, "sun-city", &mut cfg.sun_city, &list);
    });
    row(ui, (INDIGO, ic::MOON), tr("Cahaya di Dock & Notch", "Light on the Dock & Notch"), tr("Tepinya kena cahaya jam ini. Di Notch cahaya itu senar yang bergetar", "Their edges catch the light of the hour. On the Notch it is a string that moves"), tr("Titik terang di tepi Notch menunjukkan sudah sejauh mana hari berjalan. Saat volume diubah, titik itu jadi penunjuk volume.", "The bright spot on the edge of the Notch tells how far the day has gone. While you change the volume it shows the volume."), |ui| { toggle(ui, &mut cfg.daylight_shell); });
}
fn transition_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (PURPLE, ic::PLAY), tr("Transisi", "Transition"), tr("Efek saat wallpaper berganti", "The effect when the wallpaper changes"), "", |ui| segmented(ui, &mut cfg.wallpaper_transition, &[("grow", tr("Mekar", "Grow")), ("fade", tr("Pudar", "Fade")), ("slices", tr("Bilah", "Slices")), ("random", tr("Acak", "Random"))]));
}
fn rotate_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (ORANGE, ic::CLOCK), tr("Ganti Otomatis", "Change by itself"), "", "", |ui| segmented(ui, &mut cfg.wallpaper_auto_rotate, &[("off", tr("Mati", "Off")), ("15m", tr("15 menit", "15 min")), ("1h", tr("1 jam", "1 hour")), ("workspace", tr("Pindah desktop", "Per desktop"))]));
}
fn notch_rows(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (GREEN, ic::RESIZE), tr("Gaya Bar", "Bar style"), "", "", |ui| segmented(ui, &mut cfg.notch_layout, &[("compact_notch", tr("Notch Saja", "Notch only")), ("full_width_bar", tr("Bar Penuh", "Full width"))]));
    if cfg.notch_layout != "full_width_bar" {
        row(ui, (PURPLE, ic::NOTCH), tr("Bentuk", "Shape"), if cfg.notch_shape == "island" { tr("Melayang sedikit di bawah tepi layar", "Floats a little below the edge") } else { tr("Menyatu dengan tepi layar", "Grows out of the edge") }, "", |ui| segmented(ui, &mut cfg.notch_shape, &[("notch", "Notch"), ("island", tr("Pulau", "Island"))]));
        row(ui, (ORANGE, ic::RESIZE), tr("Lebar", "Width"), "", "", |ui| segmented(ui, &mut cfg.notch_size, &[("fit", tr("Sesuai Isi", "Fits its content")), ("wide", tr("Lebar", "Wide"))]));
        row(ui, (BLUE, ic::MOVE), tr("Posisi Notch di Layar", "Notch position"), "", "", |ui| segmented(ui, &mut cfg.notch_position, &[("top_left", tr("Kiri Atas", "Top left")), ("top_center", tr("Tengah Atas", "Top centre")), ("top_right", tr("Kanan Atas", "Top right"))]));
    }
}
fn scroll_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (BLUE, ic::VOLUME), tr("Gulir di Atas Notch", "Scrolling over the Notch"), tr("Klik tengah memutar atau menjeda lagu", "A middle click plays or pauses the song"), "", |ui| segmented(ui, &mut cfg.notch_scroll, &[("volume", tr("Volume", "Volume")), ("desktop", tr("Pindah Desktop", "Desktops")), ("off", tr("Mati", "Off"))]));
}
fn dock_places() -> [Choice<'static>; 3] {
    [("bottom", tr("Bawah", "Bottom"), tr("Mendatar di bawah", "Along the bottom")), ("left", tr("Kiri", "Left"), tr("Tegak di kiri", "Upright on the left")), ("right", tr("Kanan", "Right"), tr("Tegak di kanan", "Upright on the right"))]
}
fn reveal(ui: &mut Ui, cfg: &mut Config) {
    choices(ui, tr("Cara Munculkan Dock", "How the Dock appears"), tr("Smart Dodge: Dock terlihat di desktop kosong dan minggir saat ada jendela di atasnya.", "Smart Dodge: the Dock is visible on an empty desktop and steps aside for windows."), &mut cfg.reveal_mode, &[("smart_dodge", tr("Smart Dodge (Otomatis)", "Smart Dodge"), tr("Minggir saat tertutup", "Steps aside")), ("win_key", tr("Tombol Win", "Win key"), tr("Tekan Win sekali", "Tap Win")), ("edge_hover", tr("Hover Tepi", "Edge hover"), tr("Arahkan pointer ke tepi", "Point at the edge")), ("always", tr("Selalu Tampil", "Always shown"), tr("Tetap di atas jendela", "Stays above windows"))], |pa, r, k| {
        if k == "always" {
            mini_window(pa, Rect::from_min_max(r.min + vec2(20.0, 10.0), r.max - vec2(20.0, 6.0)));
        }
        mini_dock(pa, if k == "edge_hover" { r.translate(vec2(0.0, 11.0)) } else { r }, 10.7, "bottom", None, 10.7);
    });
}
fn size_rows(ui: &mut Ui, cfg: &mut Config) {
    slider(ui, (BLUE, ic::RESIZE), tr("Ukuran Ikon Dock", "Dock icon size"), "", &mut cfg.icon_size, 28, 64, 2, "px");
    row(ui, (PURPLE, ic::ZOOM_IN), tr("Pembesaran Ikon Saat Disentuh", "Magnify icons on hover"), "", "", |ui| { toggle(ui, &mut cfg.magnification); });
    if cfg.magnification {
        slider(ui, (ORANGE, ic::SEARCH), tr("Ukuran Paling Besar", "Largest size"), "", &mut cfg.magnified_size, 40, 96, 2, "px");
    }
    cfg.magnified_size = cfg.magnified_size.max(cfg.icon_size);
}
fn count_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (GREEN, ic::DESKTOPS), tr("Jumlah Desktop Awal", "Desktops at start"), "", tr("Bisa ditambah kapan saja dengan Alt+Ctrl+` atau tombol + di Mission Control. Berlaku mulai LaneKit dibuka lagi.", "Add more any time with Alt+Ctrl+` or the + in Mission Control. Used the next time LaneKit starts."), |ui| stepper(ui, &mut cfg.initial_count, 1, 9, 1, ""));
}
fn window_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (GREEN, ic::PLAY), tr("Animasi Jendela", "Window animation"), tr("Untuk minimize dan tutup lewat Dock atau pintasan LaneKit", "For minimising and closing from the Dock or LaneKit shortcuts"), "", |ui| segmented(ui, &mut cfg.app_animation, &[("instant", tr("Instan", "Instant")), ("genie", "Genie"), ("fluid", "Fluid")]));
}
fn volume_row(ui: &mut Ui, cfg: &mut Config) {
    row(ui, (ORANGE, ic::VOLUME), tr("Tampilkan Volume di Notch", "Show the volume in the Notch"), "", "", |ui| { toggle(ui, &mut cfg.volume_hud); });
}
fn shortcut_row(ui: &mut Ui, st: &mut St, cfg: &mut Config, d: &hotkeys::Def, tile: w::Tile) {
    let mut now = hotkeys::key_of(cfg, d.id);
    let was = now.clone();
    let clash = hotkeys::DEFAULTS.iter().any(|o| o.id != d.id && now != "disabled" && !now.is_empty() && hotkeys::parse(&hotkeys::key_of(cfg, o.id)) == hotkeys::parse(&now));
    row(ui, if clash { (ORANGE, ic::WARN) } else { tile }, tr(d.name_id, d.name_en), "", if clash { tr("Tombol ini juga dipakai pintasan lain. Hanya satu yang jalan.", "Another shortcut uses these keys too. Only one works.") } else { "" }, |ui| key_button(ui, st, d.id, &mut now));
    if now != was {
        if now == d.key { cfg.keys.remove(d.id); } else { cfg.keys.insert(d.id.into(), now); }
    }
}

// ------------------------------------------------------------------- guide

/// Height of the bar with the buttons of the guide.
const FOOT: f32 = 48.0;

fn turn(ctx: &egui::Context, st: &mut St, step: usize) {
    if let Some(g) = &mut st.guide {
        g.step = step;
    }
    st.scroll_top = true;
    crate::motion::value(ctx, Id::new("guide-in"), 0.0, crate::motion::Feel::Normal, true);
}

fn guide_page(ctx: &egui::Context, ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    let Some(step) = st.guide.as_ref().map(|g| g.step) else { return };
    let c = pal();
    ui.multiply_opacity(crate::motion::value(ctx, Id::new("guide-in"), 1.0, crate::motion::Feel::Normal, false));
    let (a, b, say_id, say_en, more) = STEPS[step];
    ui.add_space(14.0);
    let g = ui.painter().layout(tr(say_id, say_en).into(), reg(12.0), c.sub, ui.available_width() - 150.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0 + g.size().y), Sense::hover());
    ui.painter().text(r.min + vec2(4.0, 10.0), Align2::LEFT_CENTER, tr(a, b), semi(16.0), c.text);
    ui.painter().galley(r.min + vec2(4.0, 24.0), g, c.sub);
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(r.right_top() - vec2(124.0, 0.0), vec2(124.0, 28.0))));
    if button(&mut u, ic::RIGHT, tr("Selengkapnya", "More of this"), 124.0).clicked() {
        (st.page, st.scroll_top) = (more, true);
    }
    // each step has its own switches, so none of them slides over from the last step
    ui.push_id(("guide", step), |ui| match step {
        0 => card(ui, |ui| {
            colour_row(ui, cfg);
            themes(ui, cfg, 42.0);
            accent_row(ui, cfg);
        }),
        1 => card(ui, |ui| {
            w::line(ui);
            pictures(ctx, ui, cfg, 8);
            row(ui, (GREEN, ic::FOLDER), tr("Gambar Sendiri", "Your own picture"), tr("JPG, PNG, WebP, atau video dari PC ini", "A JPG, PNG, WebP or a video from this PC"), "", |ui| {
                if button(ui, "", tr("Pilih file", "Choose a file"), 110.0).clicked() {
                    std::thread::spawn(|| own_picture(false));
                }
            });
            transition_row(ui, cfg);
            rotate_row(ui, cfg);
        }),
        2 => card(ui, |ui| {
            row(ui, (BLUE, ic::DOCK), tr("Posisi di Layar", "Position"), "", "", |ui| segmented(ui, &mut cfg.dock_position, &dock_places().map(|p| (p.0, p.1))));
            reveal(ui, cfg);
            size_rows(ui, cfg);
            row(ui, (SLATE, ic::PIN), tr("Pasang Aplikasi", "Pin apps"), tr("Klik kanan di daftar aplikasi, lalu Pasang di Dock", "Right-click one in the app list, then Keep in Dock"), "", |ui| {
                if button(ui, "", tr("Buka daftarnya", "Open the list"), 110.0).clicked() {
                    wm::send(Action::AppGrid);
                }
            });
        }),
        3 => {
            card(ui, |ui| notch_rows(ui, cfg));
            heading(ui, tr("Isi Notch. Geser untuk memindahkan", "Inside the Notch. Drag to move"));
            lanes(ui, cfg);
        }
        4 => card(ui, |ui| {
            speed_rows(ui, cfg);
            window_row(ui, cfg);
            volume_row(ui, cfg);
            scroll_row(ui, cfg);
        }),
        _ => {
            card(ui, |ui| count_row(ui, cfg));
            ui.add_space(10.0);
            card(ui, |ui| {
                for d in ["search", "mission", "ws_next", "cheat_sheet"].iter().filter_map(|id| hotkeys::DEFAULTS.iter().find(|d| d.id == *id)) {
                    shortcut_row(ui, st, cfg, d, (PURPLE, ic::KEYBOARD));
                }
            });
            ui.add_space(10.0);
            card(ui, |ui| undo_row(ui, st, cfg));
        }
    });
}

fn undo_row(ui: &mut Ui, st: &St, cfg: &mut Config) {
    let Some(g) = &st.guide else { return };
    // the language is not part of the guide
    let old = Config { language: cfg.language.clone(), onboarded: true, ..g.before.clone() };
    let sub = if old == *cfg { tr("Setelan sama seperti saat panduan dibuka", "The settings are as they were when you opened it") } else { tr("Setelan dan wallpaper kembali seperti saat panduan dibuka", "Settings and wallpaper go back to when you opened it") };
    row(ui, (ORANGE, ic::UNDO), tr("Batalkan Semua dari Panduan Ini", "Undo everything from this guide"), sub, "", |ui| {
        if button(ui, "", tr("Batalkan", "Undo"), 96.0).clicked() {
            *cfg = old;
            let wall = g.wall.clone();
            std::thread::spawn(move || {
                if p::desktop_wallpaper() != wall {
                    p::set_desktop_wallpaper(&wall);
                    wallpaper::forget();
                }
            });
        }
    });
}

/// The bar under the guide, and the way back to it from a full page.
fn guide_foot(ctx: &egui::Context, ui: &mut Ui, r: Rect, st: &mut St, cfg: &Config) {
    let Some(step) = st.guide.as_ref().map(|g| g.step) else { return };
    let c = pal();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0_f32, c.border));
    let press = |ui: &mut Ui, x: f32, w: f32, t: &str| {
        let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, r.center().y - 13.5), vec2(w, 27.0))));
        button(&mut u, "", t, w).clicked()
    };
    let (x0, x1) = (r.left() + 20.0, r.right() - 16.0);
    if st.page != GUIDE {
        if press(ui, x0, 160.0, tr("Kembali ke panduan", "Back to the guide")) {
            st.page = GUIDE;
            turn(ctx, st, step);
        }
        return;
    }
    for (i, s) in STEPS.iter().enumerate() {
        let q = Rect::from_center_size(pos2(r.center().x + (i as f32 - 2.5) * 22.0, r.center().y), vec2(22.0, 24.0));
        let res = ui.touch(q, Id::new(("guide-dot", i)), Sense::click());
        let on = crate::motion::value(ctx, res.id.with("on"), (i == step) as u8 as f32, crate::motion::Feel::Quick, false);
        let col = mix(if res.hovered() { c.sub } else { c.off }, c.accent, on);
        ui.painter().rect_filled(Rect::from_center_size(q.center(), vec2(7.0 + 10.0 * on, 7.0)), 3.5, col);
        if res.on_hover_text(tr(s.0, s.1)).clicked() && i != step {
            turn(ctx, st, i);
        }
    }
    if step > 0 && press(ui, x0, 104.0, tr("Kembali", "Back")) {
        turn(ctx, st, step - 1);
    }
    let last = step + 1 == STEPS.len();
    if press(ui, x1 - 104.0, 104.0, if last { tr("Selesai", "Done") } else { tr("Lanjut", "Next") }) {
        if last { st.go(0, cfg) } else { turn(ctx, st, step + 1) }
    }
}

const PICTURES: &str = "*.png;*.jpg;*.jpeg;*.webp";
const VIDEOS: &str = "*.mp4;*.m4v;*.mov;*.webm;*.wmv";
/// Any picture or video on this PC as the wallpaper.
fn own_picture(video: bool) {
    let (title, kinds) = if video { (tr("Pilih video", "Choose a video"), VIDEOS.to_string()) } else { (tr("Pilih gambar atau video", "Choose a picture or a video"), format!("{PICTURES};{VIDEOS}")) };
    if let Some(f) = sys::choose_file(p::own_window("LaneKit Settings"), title, &kinds) {
        wallpaper::own(f.into());
    }
}

// ------------------------------------------------------------------- pages

/// The picture of Search or of the Notch, small. Dragging it chooses the part that is seen.
fn picture_view(ctx: &egui::Context, ui: &mut Ui, p: &mut crate::pic::Pic, search: bool, bar: bool) {
    let c = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 214.0), Sense::hover());
    scene(ctx, ui.painter(), r, 10.0);
    let pa = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let got = crate::pic::get(ctx, p).ok().flatten();
    let line = |x: f32, y: f32, w: f32, a: f32| { pa.rect_filled(Rect::from_min_size(pos2(x, y - 2.0), vec2(w, 4.0)), 2.0, alpha(c.text, a)); };
    let q = if search {
        let k = 0.41;
        let (side, hero) = match (&got, p.layout.as_str()) { (None, _) | (_, "full") => (0.0, 0.0), (_, "cover") => (0.0, 118.0 * k), _ => (236.0 * k, 0.0) };
        let q = Rect::from_center_size(r.center(), vec2(660.0 * k + side, 194.0));
        pa.rect_filled(q, 7.0, c.shell);
        if let Some(s) = &got {
            crate::finder::backdrop(ctx, &pa, s, p, q, side, hero + 56.0 * k, 1.0, k);
        }
        let l = Rect::from_min_max(q.min + vec2(0.0, hero), q.max - vec2(side, 0.0));
        if hero > 0.0 {
            pa.rect(Rect::from_min_size(l.min + vec2(5.0, 2.0), vec2(l.width() - 10.0, 18.0)), 5.0, alpha(c.shell, 0.86), Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
        } else {
            pa.hline(l.x_range(), l.top() + 56.0 * k, Stroke::new(1.0_f32, c.border));
        }
        icon(&pa, pos2(l.left() + 13.0, l.top() + 11.5), ic::SEARCH, 7.0, c.sub);
        line(l.left() + 23.0, l.top() + 11.5, 88.0, 0.4);
        let mut y = l.top() + 56.0 * k + 4.0;
        let mut i = 0;
        while y + 21.7 < q.bottom() - 4.0 {
            if i == 0 {
                pa.rect_filled(Rect::from_min_size(pos2(l.left() + 4.0, y), vec2(l.width() - 8.0, 21.7)), 4.0, c.raised);
            }
            pa.rect_filled(Rect::from_min_size(pos2(l.left() + 9.0, y + 4.0), Vec2::splat(13.6)), 3.0, theme::hex([0x3BA7FF, 0x2FCB8B, 0x7C5CFF, 0xFF9F43, 0xFF5C8A, 0x5B6B8C, 0x2FB5C9][i % 7]));
            line(l.left() + 28.0, y + 7.6, [62.0, 48.0, 56.0, 44.0, 66.0, 50.0, 58.0][i % 7], 0.85);
            line(l.left() + 28.0, y + 14.6, [90.0, 78.0, 84.0, 70.0, 80.0, 74.0, 88.0][i % 7], 0.35);
            y += 21.7;
            i += 1;
        }
        q
    } else {
        use crate::control::SIZE;
        let z = ((r.height() - 24.0) / SIZE.y).min((r.width() - 24.0) / SIZE.x);
        let q = Rect::from_min_size(pos2(r.center().x - SIZE.x * z / 2.0, r.top() + 20.0), SIZE * z);
        let skin = crate::glass::skin(&crate::shared::get().cfg);
        // the bar has the picture too when it is asked for (a full-width one never)
        let b = Rect::from_min_size(pos2(r.center().x - 60.0, r.top()), vec2(120.0, 14.0));
        crate::notch::capsule(&pa, b, 6.0, c.shell);
        if let Some(s) = got.as_ref().filter(|_| bar) {
            let from = Rect::from_min_size(pos2(b.center().x - 99.0, b.top()), vec2(198.0, 240.0));
            crate::pic::notch(&pa, s, p, b, from, 152.0, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, 0.0, 1.0, 0.5);
        }
        line(b.left() + 9.0, b.center().y, 32.0, 0.9);
        line(b.right() - 42.0, b.center().y, 33.0, 0.9);
        pa.rect_filled(Rect::from_min_max(pos2(b.center().x - 12.0, b.bottom() - 1.0), pos2(b.center().x + 12.0, q.top() + 1.0)), 0.0, skin.base);
        pa.rect_filled(q, 6.0, skin.base);
        let round = CornerRadius::same(6);
        if let Some(s) = got.as_ref().filter(|_| p.layout == "full") {
            s.paint(&pa, q, round, crate::pic::part(s.size(), q, q.size(), p, pos2(0.5, 0.4)), 1.0);
            pa.rect_filled(q, round, alpha(skin.base, 0.76));
        }
        pa.rect_stroke(q, round, Stroke::new(1.0_f32, skin.edge), StrokeKind::Inside);
        let at = |l, t, r, b| crate::control::on(q, l, t, r, b);
        for x in [753.0, 1247.0] {
            pa.vline(at(x, 87.0, x, 87.0).left(), q.y_range(), Stroke::new(1.0_f32, skin.edge));
        }
        let mut cards = vec![(312.0, 185.0, 727.0, 325.0), (312.0, 342.0, 727.0, 482.0), (312.0, 499.0, 727.0, 639.0), (312.0, 785.0, 727.0, 853.0), (1008.0, 357.0, 1220.0, 415.0), (780.0, 432.0, 992.0, 489.0), (780.0, 511.0, 1220.0, 568.0), (780.0, 586.0, 1220.0, 643.0), (1273.0, 114.0, 1688.0, 164.0), (1273.0, 185.0, 1688.0, 513.0), (1273.0, 535.0, 1688.0, 853.0)];
        cards.extend((0..8).map(|i| { let (x, y) = (780.0 + (i % 4) as f32 * 114.0, 664.0 + (i / 4) as f32 * 103.0); (x, y, x + 98.0, y + 86.0) }));
        for (l, t, r, b) in cards {
            pa.rect(at(l, t, r, b), 3.0, skin.card, Stroke::new(1.0_f32, skin.edge), StrokeKind::Inside);
        }
        for (l, t, r, b) in [(780.0, 357.0, 992.0, 415.0), (1008.0, 432.0, 1220.0, 489.0), (1277.0, 118.0, 1413.0, 160.0), (837.0, 532.0, 1040.0, 547.0), (837.0, 607.0, 1080.0, 622.0), (1299.0, 410.0, 1420.0, 418.0)] {
            pa.rect_filled(at(l, t, r, b), 2.0, skin.lav);
        }
        for (i, y) in [230.0, 387.0, 544.0].into_iter().enumerate() {
            let a = at(370.0, y, 370.0, y).min;
            line(a.x, a.y, 34.0 + i as f32 * 6.0, 0.7);
            line(a.x, a.y + 8.0, 46.0, 0.3);
        }
        let hero = at(780.0, 114.0, 1220.0, 335.0);
        let dark = theme::hex(0x0E1019);
        pa.rect_filled(hero, 4.0, dark);
        if let Some(s) = got.as_ref().filter(|_| p.layout != "full") {
            s.paint(&pa, hero, CornerRadius::same(6), crate::pic::part(s.size(), hero, hero.size(), p, pos2(0.62, 0.5)), p.opacity as f32 / 100.0);
            crate::pic::shade(&pa, hero, CornerRadius::same(6), dark, false, |t| 0.6 * (1.0 - crate::pic::soft(t, 0.34, 0.8)));
        }
        pa.text(at(799.0, 222.0, 0.0, 0.0).min, Align2::LEFT_CENTER, "15:04", semi(10.0), Color32::WHITE);
        q
    };
    if p.on {
        let res = ui.touch(q, Id::new("pic-drag"), Sense::drag());
        if res.hovered() || res.dragged() {
            ctx.set_cursor_icon(if res.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        // the parts of a percent wait here until they are one
        let id = Id::new("pic-rest");
        if res.drag_started() {
            ui.data_mut(|d| d.insert_temp(id, vec2(p.x as f32, p.y as f32)));
        }
        if res.dragged() {
            let at: Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or(vec2(p.x as f32, p.y as f32)) - res.drag_delta() * 0.4;
            let at = at.clamp(Vec2::ZERO, Vec2::splat(100.0));
            ui.data_mut(|d| d.insert_temp(id, at));
            (p.x, p.y) = (at.x.round() as u32, at.y.round() as u32);
        }
        res.on_hover_text(tr("Geser gambarnya untuk memilih bagian yang terlihat", "Drag the picture to choose the part you see"));
    }
}
/// New files in the wallpaper folder show up while this page is open.
fn watch_folder(ui: &Ui) {
    let now = ui.input(|i| i.time);
    if now - ui.data(|d| d.get_temp::<f64>(Id::new("scan")).unwrap_or(-9.0)) > 2.0 {
        ui.data_mut(|d| d.insert_temp(Id::new("scan"), now));
        std::thread::spawn(wallpaper::rescan);
    }
}
/// Ten pictures that come with LaneKit, and your own.
fn picture_list(ctx: &egui::Context, ui: &mut Ui, p: &mut crate::pic::Pic, search: bool) {
    let c = pal();
    w::line(ui);
    watch_folder(ui);
    // what everybody has, the desktop's own, the one that was picked, and the wallpaper folder
    let mut all: Vec<(crate::pic::Pic, String, String)> = crate::pic::BUILT_IN.iter().enumerate().map(|(i, b)| (crate::pic::Pic::default().with(i), b.1.to_string(), format!("{}\n{}", b.1, wallpaper::ART_CREDIT))).collect();
    let own = |f: String| crate::pic::Pic { file: f, ..Default::default() };
    if !search {
        all.insert(0, (crate::pic::Pic::notch(), tr("Jam Ini", "This Hour").into(), tr("Digambar LaneKit. Cahayanya ikut matahari dan bulan di jam ini", "Painted by LaneKit. Its light follows the sun and the moon of this hour").into()));
    }
    if wallpaper::file_now().is_some() {
        all.push((own(crate::pic::DESKTOP.into()), "Wallpaper".into(), tr("Selalu sama dengan wallpaper yang sedang dipakai", "Always the same as the wallpaper on the desktop").into()));
    }
    let file = |f: &std::path::Path| f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if !p.own.is_empty() {
        all.push((own(p.own.clone()), tr("Punyamu", "Yours").into(), file(std::path::Path::new(&p.own))));
    }
    for f in wallpaper::files().into_iter().take(36) {
        let s = f.to_string_lossy().into_owned();
        if s != p.own {
            all.push((own(s), f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), file(&f)));
        }
    }
    let gap = 9.0;
    // the Notch has one more; two rows hold what everybody has
    let n = if search { 6 } else { 7 };
    let cw = (ui.available_width() - (n - 1) as f32 * gap) / n as f32;
    let ch = cw * 0.72;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), (all.len() + 1).div_ceil(n) as f32 * (ch + 22.0) + 12.0), Sense::hover());
    let spot = |i: usize| Rect::from_min_size(r.min + vec2((i % n) as f32 * (cw + gap), 10.0 + (i / n) as f32 * (ch + 22.0)), vec2(cw, ch));
    let tile = |i: usize, one: &crate::pic::Pic, name: &str, tip: &str| -> bool {
        let q = spot(i);
        let res = ui.touch(q.expand2(vec2(2.0, 8.0)), Id::new(("pic", i)), Sense::click());
        let t = if one.file == crate::pic::HOUR { wallpaper::thumb(ctx, &wallpaper::Item::Anime(crate::pic::HOUR_SCENE), 320) } else { one.path().and_then(|f| wallpaper::thumb(ctx, &wallpaper::Item::File(f), 320)) };
        match t {
            Some(t) => theme::image(ui.painter(), q, t.id(), 9.0, Color32::WHITE, crate::pic::part(t.size_vec2(), q, q.size(), one, pos2(0.5, 0.45))),
            None => { ui.painter().rect_filled(q, 9.0, c.raised); }
        }
        let on = p.file == one.file;
        if on || res.hovered() {
            ui.painter().rect_stroke(q.expand(3.0), CornerRadius::same(12), Stroke::new(1.8_f32, if on { c.accent } else { c.off }), StrokeKind::Inside);
        }
        theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 11.0), Align2::CENTER_CENTER, name, reg(10.0), if on { c.text } else { c.sub }, cw);
        res.on_hover_text(tip).clicked()
    };
    let mut pick = None;
    for (i, (one, name, tip)) in all.iter().enumerate() {
        if tile(i, one, name, tip) {
            pick = Some(one.clone());
        }
    }
    if let Some(n) = pick {
        crate::pic::again();
        (p.file, p.x, p.y, p.zoom) = (n.file, n.x, n.y, 100);
    }
    // the last place: any picture on this PC
    let q = spot(all.len());
    let res = ui.touch(q, Id::new("pic-add"), Sense::click());
    ui.painter().rect(q, 9.0, if res.hovered() { c.raised } else { c.seg }, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    icon(ui.painter(), q.center(), ic::ADD, 14.0, c.text);
    theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 11.0), Align2::CENTER_CENTER, tr("Pilih gambar", "Choose"), reg(10.0), c.sub, cw + 6.0);
    if res.on_hover_text(tr("Gambar apa saja di PC ini: PNG, JPG, atau WebP. Gambar di folder wallpaper kamu juga muncul di sini", "Any picture on this PC: PNG, JPG or WebP. The pictures in your wallpaper folder show up here too")).clicked() {
        std::thread::spawn(move || {
            let Some(f) = sys::choose_file(p::own_window("LaneKit Settings"), tr("Pilih gambar", "Choose a picture"), PICTURES) else { return };
            crate::pic::again();
            let mut cfg = shared::get().cfg.clone();
            let p = if search { &mut cfg.search_pic } else { &mut cfg.notch_pic };
            (p.own, p.file, p.on, p.x, p.y, p.zoom) = (f.clone(), f, true, 50, 50, 100);
            shared::apply(&cfg);
        });
    }
}
fn picture_card(ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    heading(ui, tr("Gambar di Search & Notch", "Pictures in Search & Notch"));
    card(ui, |ui| {
        let id = Id::new("pic-place");
        let mut place: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| "search".into());
        row(ui, (PINK, ic::PICTURE), tr("Atur Gambar Untuk", "Picture for"), if place == "search" { tr("Panel pencarian", "The search panel") } else { tr("Control Center dan bar Notch", "The Control Center and the Notch bar") }, "", |ui| segmented(ui, &mut place, &[("search", "Search"), ("notch", "Notch")]));
        let search = place == "search";
        ui.data_mut(|d| d.insert_temp(id, place));
        let p = if search { &mut cfg.search_pic } else { &mut cfg.notch_pic };
        let bad = crate::pic::bad(p);
        row(ui, (GREEN, ic::CHECK), tr("Tampilkan Gambar", "Show the picture"), if bad { tr("Gambar ini tidak bisa dibaca atau sudah dipindah", "This picture cannot be read or has moved") } else { "" }, "", |ui| { toggle(ui, &mut p.on); });
        ui.add_space(8.0);
        let bar = !search && p.bar && p.on;
        picture_view(ctx, ui, p, search, bar);
        if !p.on {
            return;
        }
        ui.add_space(8.0);
        picture_list(ctx, ui, p, search);
        row(ui, (INDIGO, ic::LAYERS), tr("Tata Letak", "Layout"), match p.layout.as_str() { "cover" => tr("Di atas isi panel", "Above the controls"), "full" => tr("Di belakang semuanya", "Behind everything"), _ => tr("Di samping hasil", "Beside the results") }, "", |ui| {
            let all = [("side", tr("Samping", "Side")), ("cover", tr("Sampul", "Cover")), ("full", tr("Penuh", "Full"))];
            segmented(ui, &mut p.layout, if search { &all } else { &all[1..] });
        });
        slider(ui, (BLUE, ic::SUN), tr("Opasitas Gambar", "Picture opacity"), tr("Teks tetap terbaca: bagian di belakang huruf digelapkan sesuai terang gambarnya.", "The text stays readable: what lies behind the letters is dimmed by how bright the picture is."), &mut p.opacity, 10, 100, 5, "%");
        slider(ui, (PURPLE, ic::FOCUS), "Blur", "", &mut p.blur, 0, 40, 2, "px");
        slider(ui, (ORANGE, ic::ZOOM_IN), "Zoom", tr("Geser gambar di pratinjau untuk memilih bagian yang terlihat.", "Drag the picture in the preview to choose the part you see."), &mut p.zoom, 100, 300, 5, "%");
        if !search {
            row(ui, (GREEN, ic::NOTCH), tr("Tampil Juga di Bar Notch", "Show it in the closed Notch too"), "", "", |ui| { toggle(ui, &mut p.bar); });
        }
    });
}

fn theme_page(ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    heading(ui, tr("Tampilan & tema", "Look & theme"));
    let name = theme::preset(&cfg.theme).3;
    let c = pal();
    card(ui, |ui| {
        preview(ui, tr("Pratinjau tema langsung", "Live theme preview"), &format!("{name} · {}", if c.dark { tr("Gelap", "Dark") } else { tr("Terang", "Light") }), 96.3, |pa, r| {
            pa.rect_filled(r, 10.0, Color32::from_black_alpha(36));
            mini_notch(pa, r, 0.625, cfg, false);
            theme_dock(pa, r);
        });
        colour_row(ui, cfg);
        themes(ui, cfg, 54.9);
    });
    heading(ui, tr("Gaya tampilan", "Style"));
    card(ui, |ui| {
        accent_row(ui, cfg);
        row(ui, (INDIGO, ic::NOTCH), tr("Gaya Latar Notch", "Notch backdrop"), match cfg.notch_backdrop.as_str() { "wallpaper" => tr("Notch tembus ke wallpaper", "The wallpaper shows through the Notch"), "frosted" => tr("Seperti kaca buram", "Like frosted glass"), _ => tr("Warna penuh, mengikuti tema", "Solid colour that follows the theme") }, "", |ui| segmented(ui, &mut cfg.notch_backdrop, &[("solid", "Solid"), ("wallpaper", "Wallpaper"), ("frosted", tr("Kaca Buram", "Frosted"))]));
        row(ui, (GREEN, ic::LAYERS), tr("Gaya Sudut UI", "Corner style"), tr("Lengkung Dock dan Notch", "How round the Dock and Notch are"), "", |ui| segmented(ui, &mut cfg.corner_style, &[("pill", "Pill"), ("rounded", tr("Bulat", "Round")), ("square", tr("Tegas", "Square"))]));
        speed_rows(ui, cfg);
    });
    picture_card(ctx, ui, cfg);
}

/// A round rectangle from one colour to another below it.
fn sky(pa: &Painter, r: Rect, radius: f32, top: Color32, low: Color32) {
    let mut path = vec![];
    egui::epaint::tessellator::path::rounded_rectangle(&mut path, r, egui::epaint::CornerRadiusF32::same(radius));
    let mut m = egui::Mesh::default();
    for q in &path {
        m.colored_vertex(*q, mix(top, low, (q.y - r.top()) / r.height()));
    }
    for i in 1..path.len() as u32 - 1 {
        m.add_triangle(0, i, i + 1);
    }
    pa.add(m);
}
/// The wallpaper in small with everything that moves over it, and how it moves.
fn live_card(ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    use crate::live;
    let c = pal();
    heading(ui, tr("Wallpaper hidup", "Live wallpaper"));
    let back = |pa: &Painter, r: Rect, radius: f32| match wallpaper::current(ctx) {
        Some(t) => theme::image(pa, r, t.id(), radius, Color32::WHITE, theme::cover_uv(t.size_vec2(), r)),
        None => { pa.rect_filled(r, radius, c.raised); }
    };
    card(ui, |ui| {
        let o = live::Order::of(cfg, String::new());
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 252.0), Sense::hover());
        let r = r.shrink2(vec2(0.0, 6.0));
        back(ui.painter(), r, 10.0);
        if o.dim > 0 {
            ui.painter().rect_filled(r, 10.0, Color32::from_black_alpha((o.dim as f32 * 2.55) as u8));
        }
        live::preview(ctx, ui.painter(), r, &o, r.height() / 864.0 * 1.5, true);
        // a chip tells what it is; the corners belong to the card again
        let name = live::EFFECTS.iter().find(|e| e.0 == cfg.live_effect).map_or("", |e| tr(e.1, e.2));
        let video = !cfg.live_video.is_empty();
        let tag = match (video, o.moves()) { (true, true) => format!("Video  ·  {name}"), (true, false) => "Video".into(), (false, true) => name.into(), _ => tr("Diam", "Still").into() };
        let g = ui.painter().layout_no_wrap(tag, semi(11.0), Color32::WHITE);
        let q = Rect::from_min_size(r.left_bottom() + vec2(10.0, -34.0), g.size() + vec2(20.0, 10.0));
        ui.painter().rect_filled(q, q.height() / 2.0, Color32::from_black_alpha(140));
        ui.painter().galley(q.center() - g.size() / 2.0, g, Color32::WHITE);

        // each effect at work, over your own wallpaper
        let n = live::EFFECTS.len() as f32;
        let gap = 9.0;
        let cw = (ui.available_width() - gap * (n - 1.0)) / n;
        let ch = (cw * 0.66).round();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ch + 34.0), Sense::hover());
        for (i, (key, id, en)) in live::EFFECTS.iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2(i as f32 * (cw + gap), 6.0), vec2(cw, ch));
            let res = ui.touch(q.expand2(vec2(0.0, 3.0)), Id::new(("live", key)), Sense::click());
            let on = cfg.live_effect == *key;
            if i == 0 {
                ui.painter().rect_filled(q, 8.0, c.raised);
                theme::icon(ui.painter(), q.center(), ic::CLOSE, 11.0, c.sub);
            } else {
                // a sky it belongs under
                let (top, low, many) = [(0x3A4A60, 0x71859A, 420), (0x24375E, 0x7E9CC4, 300), (0x7C6BA6, 0xF1B9C8, 950), (0x5A3F3A, 0xC98F5A, 1100), (0x0B2027, 0x2B5444, 1000), (0x090E26, 0x35407A, 330)][i - 1];
                sky(ui.painter(), q, 8.0, theme::hex(top), theme::hex(low));
                let small = live::Order { effect: key.to_string(), amount: many, speed: 60, wind: 20, ..Default::default() };
                live::preview(ctx, ui.painter(), q, &small, 0.42, on || res.hovered());
            }
            if on || res.hovered() || res.has_focus() {
                ui.painter().rect_stroke(q.expand(3.0), CornerRadius::same(11), Stroke::new(1.8_f32, if on { c.accent } else { c.off }), StrokeKind::Inside);
            }
            theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 14.0), Align2::CENTER_CENTER, tr(id, en), if on { semi(11.0) } else { reg(11.0) }, if on { c.text } else { c.sub }, cw + gap);
            if res.clicked() {
                cfg.live_effect = key.to_string();
            }
        }
        if o.moves() {
            w::slider(ui, (PURPLE, ic::GRID), tr("Jumlah", "Amount"), "", &mut cfg.live_amount, 5, 100, 5, "%");
            w::slider(ui, (ORANGE, ic::SPEED), tr("Kecepatan", "Speed"), "", &mut cfg.live_speed, 20, 200, 10, "%");
            w::slider(ui, (BLUE, ic::SHUFFLE), tr("Angin", "Wind"), "", &mut cfg.live_wind, 0, 100, 5, "%");
            if cfg.live_wind > 0 {
                row(ui, (BLUE, if cfg.live_left { ic::ARROW_LEFT } else { ic::ARROW_RIGHT }), tr("Arah Angin", "Wind direction"), "", "", |ui| {
                    let mut to = if cfg.live_left { "left" } else { "right" }.to_string();
                    segmented(ui, &mut to, &[("left", tr("Kiri", "Left")), ("right", tr("Kanan", "Right"))]);
                    cfg.live_left = to == "left";
                });
            }
        }
        let file = std::path::Path::new(&cfg.live_video).file_name().map(|f| f.to_string_lossy().into_owned());
        row(ui, (PINK, ic::VIDEO), tr("Video Sendiri", "Your own video"), file.as_deref().unwrap_or("MP4, MOV, WebM, WMV"), tr("Video diputar berulang di belakang ikon desktop. Video juga boleh ditaruh di folder wallpaper, nanti muncul di koleksi.", "The video plays in a loop behind the desktop icons. Videos in the wallpaper folder show up in the collection too."), |ui| {
            if button(ui, "", tr("Pilih video", "Choose a video"), 110.0).clicked() {
                std::thread::spawn(|| own_picture(true));
            }
            if video && button(ui, "", tr("Hentikan", "Stop"), 84.0).clicked() {
                cfg.live_video.clear();
            }
        });
        if video {
            w::slider(ui, (ORANGE, ic::SPEED), tr("Kecepatan Video", "Video speed"), "", &mut cfg.live_rate, 25, 200, 5, "%");
            w::slider(ui, (PURPLE, ic::VOLUME), tr("Suara Video", "Video sound"), "", &mut cfg.live_volume, 0, 100, 5, "%");
        }
        if o.some() {
            w::slider(ui, (INDIGO, ic::MOON), tr("Redupkan", "Dim"), tr("Wallpaper dibuat lebih gelap supaya ikon dan tulisan di desktop gampang dibaca.", "Makes the wallpaper darker, so icons and names on the desktop are easy to read."), &mut cfg.live_dim, 0, 80, 5, "%");
            row(ui, (GREEN, ic::PLAY), tr("Kehalusan Gerak", "Smoothness"), "", tr("60 gambar per detik paling halus. 30 lebih hemat daya.", "60 pictures a second are the smoothest. 30 use less power."), |ui| {
                let mut f = cfg.live_fps.to_string();
                segmented(ui, &mut f, &[("30", "30 fps"), ("60", "60 fps")]);
                cfg.live_fps = f.parse().unwrap_or(60);
            });
            row(ui, (GREEN, ic::BATTERY), tr("Diam Saat Pakai Baterai", "Stand still on battery"), tr("Selalu berhenti saat desktop tertutup jendela atau layar mati", "It always stops while windows cover the desktop or the screen is off"), "", |ui| { toggle(ui, &mut cfg.live_battery); });
        }
    });
}

fn wall_page(ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    live_card(ctx, ui, cfg);
    heading(ui, tr("Koleksi wallpaper", "Wallpapers"));
    card(ui, |ui| {
        row(ui, (GREEN, ic::FOLDER), tr("Folder Gambar", "Picture folder"), tr("Gambar dan video di folder ini ikut masuk koleksi", "Pictures and videos in this folder join the collection"), "", |ui| {
            if field(ui, &mut cfg.wallpaper_folder, "Pictures\\LaneKit Wallpaper", 230.0).changed() {
                std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(300)); wallpaper::rescan() });
            }
        });
        w::line(ui);
        row(ui, (PURPLE, ic::PICTURE), tr("Cari Wallpaper Anime", "Find anime wallpapers"), tr("Unduh dari situsnya ke folder di atas, nanti muncul di sini", "Download from the site into the folder above and they show up here"), "", |ui| {
            if button(ui, "", tr("Buka situs", "Open the site"), 96.0).clicked() {
                std::thread::spawn(|| p::launch_with("https://4kwallpapers.com/anime/", ""));
            }
            if button(ui, "", tr("Buka folder", "Open the folder"), 96.0).clicked() {
                std::thread::spawn(|| { let d = wallpaper::folder(); let _ = std::fs::create_dir_all(&d); p::launch_with(&d, "") });
            }
        });
        w::line(ui);
        row(ui, (ORANGE, ic::PICTURE), tr("Lukisan 4K", "4K paintings"), tr("Karya David Revoy, lisensi CC BY 4.0", "By David Revoy, licence CC BY 4.0"), "", |ui| {
            if button(ui, "", tr("Situs pelukis", "Artist's site"), 110.0).clicked() {
                std::thread::spawn(|| p::launch_with("https://www.peppercarrot.com/en/wallpapers/index.html", ""));
            }
        });
        w::line(ui);
        watch_folder(ui);
        pictures(ctx, ui, cfg, 80);
    });
    heading(ui, tr("Animasi & rotasi", "Animation & rotation"));
    card(ui, |ui| {
        transition_row(ui, cfg);
        light_rows(ui, cfg);
        row(ui, (INDIGO, ic::GRID), tr("Gaya Pemilih", "Picker style"), "Shift+Win+W", "", |ui| segmented(ui, &mut cfg.wallpaper_picker, &wallpaper::STYLES));
        rotate_row(ui, cfg);
        w::line(ui);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let bw = (ui.available_width() - 16.0) / 3.0;
            if button(ui, ic::PICTURE, tr("Buka pemilih", "Open the picker"), bw).clicked() { wm::send(Action::WallPicker) }
            if button(ui, ic::RIGHT, tr("Berikutnya", "Next"), bw).clicked() { wm::send(Action::WallNext) }
            if button(ui, ic::SHUFFLE, tr("Acak", "Random"), bw).clicked() { wm::send(Action::WallRandom) }
        });
        ui.add_space(8.0);
        if let Some(o) = wallpaper::original() {
            row(ui, (SLATE, ic::UNDO), tr("Wallpaper sebelum LaneKit", "Wallpaper from before LaneKit"), &o, "", |ui| {
                if button(ui, "", tr("Kembalikan", "Bring back"), 100.0).clicked() {
                    let o = o.clone();
                    std::thread::spawn(move || {
                        p::set_desktop_wallpaper(&o);
                        wallpaper::forget();
                    });
                }
            });
        }
    });
}

/// One click for the whole mood, and the cards on the desktop.
fn looks_page(ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    use crate::{deeds, desk, looks};
    use chrono::{Datelike, NaiveDate};
    let today = if shared::is_demo() { desk::demo_day() } else { chrono::Local::now().date_naive() };
    heading(ui, "Look");
    card(ui, |ui| {
        let c = pal();
        let gap = 14.0;
        let cw = (ui.available_width() - 2.0 * gap) / 3.0;
        let ch = cw * 0.56;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * (ch + 32.0) + 12.0), Sense::hover());
        for (i, l) in looks::ALL.iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2((i % 3) as f32 * (cw + gap), 13.0 + (i / 3) as f32 * (ch + 32.0)), vec2(cw, ch));
            let res = ui.touch(q, Id::new(("look", i)), Sense::click());
            let on = cfg.look == l.id;
            looks::card(ctx, ui.painter(), q, l, 10);
            if on || res.hovered() {
                ui.painter().rect_stroke(q.expand(3.5), 14.0, Stroke::new(1.8_f32, if on { theme::hex(l.accent) } else { c.off }), StrokeKind::Inside);
            }
            theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 15.0), Align2::CENTER_CENTER, l.name(), if on { semi(12.0) } else { reg(12.0) }, if on { c.text } else { mix(c.sub, c.text, 0.5) }, cw);
            if res.clicked() && !on {
                std::thread::spawn(|| looks::choose(l.id));
            }
        }
        let worn = cfg.look_before.is_some();
        row(ui, (ORANGE, ic::UNDO), tr("Kembalikan Seperti Semula", "Put everything back"), if worn { tr("Wallpaper, tema, aksen, dan widget sebelum Look pertama", "The wallpaper, theme, accent and widgets from before the first look") } else { tr("Look mengganti wallpaper, tema, aksen, dan menyalakan widget", "A look changes the wallpaper, theme and accent, and turns the widgets on") }, "", |ui| {
            if worn && button(ui, "", tr("Kembalikan", "Put back"), 100.0).clicked() {
                std::thread::spawn(|| looks::choose(""));
            }
        });
    });
    heading(ui, tr("Widget di desktop", "Widgets on the desktop"));
    card(ui, |ui| {
        let c = pal();
        let gap = 14.0;
        let cw = (ui.available_width() - 2.0 * gap) / 3.0;
        let ch = 124.0;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * (ch + 32.0) + 12.0), Sense::hover());
        let skin = desk::skin(cfg);
        for (i, id) in desk::ALL.into_iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2((i % 3) as f32 * (cw + gap), 13.0 + (i / 3) as f32 * (ch + 32.0)), vec2(cw, ch));
            let res = ui.touch(q, Id::new(("widget", i)), Sense::click());
            let on = desk::on(cfg, id);
            scene(ctx, ui.painter(), q, 10.0);
            let size = desk::size(cfg, id, deeds::all().habits().len());
            let k = ((cw - 20.0) / size.x).min((ch - 20.0) / size.y);
            let mut pa = ui.painter().with_clip_rect(q.intersect(ui.clip_rect()));
            if !on {
                pa.multiply_opacity(0.72);
            }
            desk::Face { ctx, k, cfg, s: &skin, still: true }.draw(None, &pa, Rect::from_center_size(q.center(), size * k), q, id);
            if on || res.hovered() {
                ui.painter().rect_stroke(q.expand(3.5), 14.0, Stroke::new(1.8_f32, if on { c.accent } else { c.off }), StrokeKind::Inside);
            }
            if on {
                let b = Rect::from_min_size(q.right_top() + vec2(-23.0, 7.0), Vec2::splat(16.0));
                ui.painter().rect_filled(b, 6.0, c.accent);
                icon(ui.painter(), b.center(), ic::CHECK, 9.0, Color32::WHITE);
            }
            let name = desk::label(id);
            theme::text(ui.painter(), pos2(q.center().x, q.bottom() + 15.0), Align2::CENTER_CENTER, tr(name.0, name.1), if on { semi(12.0) } else { reg(12.0) }, if on { c.text } else { mix(c.sub, c.text, 0.5) }, cw);
            if res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if on { desk::turn_off(cfg, id) } else { desk::turn_on(cfg, id) }
            }
        }
        row(ui, (BLUE, ic::MOVE), tr("Letak Widget", "Where they are"), if cfg.widget_places.is_empty() { tr("Seret kartunya di desktop untuk memindahkan", "Drag a card on the desktop to move it") } else { tr("Kamu sudah memindahkannya sendiri", "You have moved them yourself") }, tr("Widget ada di belakang semua jendela dan berhenti bekerja saat tertutup.", "Widgets lie behind every window and stop working while they are covered."), |ui| {
            if !cfg.widget_places.is_empty() && button(ui, "", tr("Rapikan", "Tidy up"), 100.0).clicked() {
                cfg.widget_places.clear();
            }
        });
        row(ui, (PINK, ic::PICTURE), tr("Foto", "Photo"), &if cfg.photo.is_empty() { tr("Lukisan yang cocok dengan Look", "A painting that goes with the look").to_string() } else { std::path::Path::new(&cfg.photo).file_name().map_or(cfg.photo.clone(), |f| f.to_string_lossy().into()) }, "", |ui| {
            if button(ui, "", tr("Pilih foto", "Choose"), 92.0).clicked() {
                std::thread::spawn(|| if let Some(f) = sys::choose_file(p::own_window("LaneKit Settings"), tr("Pilih foto", "Choose a photo"), PICTURES) {
                    let mut c = shared::get().cfg.clone();
                    c.photo = f;
                    shared::apply(&c);
                });
            }
            if !cfg.photo.is_empty() && button(ui, "", tr("Lepas", "Remove"), 70.0).clicked() {
                cfg.photo.clear();
            }
        });
    });
    heading(ui, tr("Lirik", "Lyrics"));
    card(ui, |ui| {
        row(ui, (PINK, ic::MUSIC), tr("Lirik yang Ikut Lagu", "Words that follow the song"), tr("Judul, artis, dan durasi lagu dikirim ke lrclib.net. Tidak ada yang lain", "The title, artist and length of the song go to lrclib.net. Nothing else does"), tr("Lirik muncul di Control Center dan di widget lagu. Klik satu baris untuk melompat ke sana. Tidak semua lagu punya lirik.", "They show in the Control Center and in the song widget. Click a line to go there. Not every song has them."), |ui| { toggle(ui, &mut cfg.lyrics); });
    });
    heading(ui, tr("Hitung mundur", "Countdown"));
    card(ui, |ui| {
        let next = || NaiveDate::from_ymd_opt(today.year() + 1, 1, 1).unwrap_or(today);
        let was = cfg.count_to.parse().unwrap_or_else(|_| next());
        row(ui, (GREEN, ic::CALENDAR), tr("Nama Harinya", "Name of the day"), "", "", |ui| {
            if field(ui, &mut cfg.count_name, tr("Misalnya Liburan", "Such as Holiday"), 230.0).changed() && cfg.count_to.is_empty() {
                (cfg.count_from, cfg.count_to) = (today.to_string(), was.to_string());
            }
        });
        let days = |y: i32, m: u32| (28..=31).rev().find(|d| NaiveDate::from_ymd_opt(y, m, *d).is_some()).unwrap_or(28);
        let (mut y, mut m, mut d) = (was.year() as u32, was.month0().to_string(), was.day());
        row(ui, (INDIGO, ic::CALENDAR), tr("Tanggalnya", "Its date"), &if cfg.count_to.is_empty() { tr("Sekarang menghitung ke tahun baru", "Now it counts to the new year").to_string() } else { desk::long_day(was) }, "", |ui| {
            stepper(ui, &mut y, today.year() as u32, today.year() as u32 + 30, 1, "");
            let en = (tr("a", "b") == "b") as usize;
            let list: Vec<(String, String)> = crate::control::MONTHS[en].iter().enumerate().map(|(i, n)| (i.to_string(), n.to_string())).collect();
            combo(ui, "count-month", &mut m, &list);
            stepper(ui, &mut d, 1, days(was.year(), was.month()), 1, "");
        });
        let m: u32 = m.parse::<u32>().unwrap_or(0) + 1;
        if let Some(to) = NaiveDate::from_ymd_opt(y as i32, m, d.min(days(y as i32, m))).filter(|t| *t != was) {
            (cfg.count_from, cfg.count_to) = (today.to_string(), to.to_string());
        }
    });
    heading(ui, tr("Kebiasaan mingguan", "Weekly habits"));
    card(ui, |ui| {
        let was = deeds::all().habits();
        let mut l = was.clone();
        let mut gone = None;
        for (i, h) in l.iter_mut().enumerate() {
            row(ui, (GREEN, ic::CHECK), &format!("{} {}", tr("Kebiasaan", "Habit"), i + 1), "", "", |ui| {
                if button(ui, "", tr("Hapus", "Delete"), 66.0).clicked() {
                    gone = Some(i);
                }
                field(ui, &mut h.name, tr("Nama kebiasaan", "What it is called"), 210.0);
                if h.name.chars().count() > 40 {
                    h.name = h.name.chars().take(40).collect();
                }
            });
        }
        if let Some(i) = gone {
            l.remove(i);
        }
        if l.len() < deeds::HABITS {
            row(ui, (BLUE, ic::ADD), tr("Tambah Kebiasaan", "Add a habit"), tr("Paling banyak lima. Centang harinya di widget", "Five at most. Tick the days on the widget"), "", |ui| {
                if button(ui, "", tr("Tambah", "Add"), 92.0).clicked() {
                    l.push(deeds::Habit::default());
                }
            });
        }
        if l != was {
            deeds::change(|d| d.habits = Some(l));
        }
    });
}

fn notch_page(_ctx: &egui::Context, ui: &mut Ui, cfg: &mut Config) {
    heading(ui, tr("Tampilan Notch", "The Notch"));
    let vis = match cfg.notch_visibility.as_str() { "always_show" => tr("Selalu tampil", "Always shown"), "hidden" => tr("Sembunyi", "Hidden"), _ => tr("Pintar", "Smart") };
    let pos = match cfg.notch_position.as_str() { "top_left" => tr("Kiri Atas", "Top left"), "top_right" => tr("Kanan Atas", "Top right"), _ => tr("Tengah Atas", "Top centre") };
    let seen = cfg.clone();
    card(ui, |ui| {
        preview(ui, tr("Pratinjau Notch", "Notch preview"), &format!("{vis} · {pos}"), 132.0, |pa, r| {
            mini_window(pa, Rect::from_min_max(r.min + vec2(82.0, 30.0), r.max - vec2(82.0, 8.0)));
            mini_notch(pa, r, 0.72, &seen, false);
        });
        row(ui, (INDIGO, ic::NOTCH), tr("Aktifkan Notch", "Turn on the Notch"), "", tr("Klik Notch untuk membuka Control Center.", "Click the Notch to open the Control Center."), |ui| { toggle(ui, &mut cfg.notch_enabled); });
        choices(ui, tr("Cara Muncul", "How it appears"), tr("Pintar: Notch minggir saat ada jendela di bawahnya. Arahkan pointer ke tepi atas untuk memanggilnya.", "Smart: the Notch steps aside when a window is under it. Point at the top edge to call it."), &mut cfg.notch_visibility, &[("always_show", tr("Selalu Tampil", "Always shown"), tr("Tetap di atas jendela", "Stays above windows")), ("smart_dodge", tr("Pintar", "Smart"), tr("Minggir saat tertutup", "Steps aside")), ("hidden", tr("Sembunyi", "Hidden"), tr("Muncul saat ke tepi", "Point at the edge"))], |pa, r, k| {
            if k == "hidden" {
                pa.rect_filled(Rect::from_center_size(r.center_top() + vec2(0.0, 3.0), vec2(56.0, 2.0)), 1.0, Color32::from_white_alpha(36));
            } else {
                if k == "smart_dodge" {
                    mini_window(pa, Rect::from_min_max(r.min + vec2(26.0, 24.0), r.max - vec2(26.0, 6.0)));
                }
                mini_notch(pa, r, 0.0, &seen, true);
            }
        });
        slider(ui, (BLUE, ic::TIMER), tr("Jeda Sembunyi Notch & Dock", "Delay before Notch & Dock hide"), tr("Berapa lama menunggu setelah pointer pergi.", "How long to wait after the pointer leaves."), &mut cfg.hide_delay_ms, 0, 3000, 50, "ms");
        notch_rows(ui, cfg);
    });
    heading(ui, tr("Isi Notch", "Inside the Notch"));
    lanes(ui, cfg);
    ui.add_space(10.0);
    card(ui, |ui| {
        row(ui, (INDIGO, ic::CLOCK), tr("Format Jam", "Clock"), "", "", |ui| {
            segmented(ui, &mut cfg.clock_style, &[("auto", tr("Otomatis", "Automatic")), ("24", tr("24 jam", "24 h")), ("12", tr("12 jam", "12 h"))]);
        });
        row(ui, (INDIGO, ic::CLOCK), tr("Tanggal di Samping Jam", "Date next to the clock"), "", "", |ui| { toggle(ui, &mut cfg.clock_date); });
        scroll_row(ui, cfg);
    });
    heading(ui, "Control Center");
    card(ui, |ui| {
        let all: Vec<(String, String)> = crate::control::ALL.iter().map(|q| (q.to_string(), crate::control::quick_name(q).to_string())).collect();
        let was = crate::control::quick(cfg).map(String::from);
        let mut now = was.clone();
        for r in 0..4 {
            let (a, b) = (r * 2, r * 2 + 1);
            row(ui, (GREEN, ic::GRID), &format!("{} {} {} {}", tr("Tombol", "Buttons"), a + 1, tr("dan", "and"), b + 1), "", "", |ui| {
                // from the right to the left
                combo(ui, &format!("quick{b}"), &mut now[b], &all);
                combo(ui, &format!("quick{a}"), &mut now[a], &all);
            });
        }
        if let Some(i) = (0..8).find(|i| now[*i] != was[*i]) {
            // one that is there already changes places with it
            if let Some(j) = (0..8).find(|j| *j != i && now[*j] == now[i]) {
                now[j] = was[i].clone();
            }
            cfg.quick_buttons = now.to_vec();
        }
    });
    heading(ui, tr("Yang muncul di Notch", "What the Notch tells you"));
    card(ui, |ui| {
        let t = |ui: &mut Ui, tile, a: &str, sub: &str, v: &mut bool| row(ui, tile, a, sub, "", |ui| { toggle(ui, v); });
        t(ui, (PURPLE, ic::RUN), tr("Buka Control Center Saat Disentuh", "Open the Control Center on hover"), tr("Cukup arahkan pointer, tanpa klik", "Just point at it, no click"), &mut cfg.hover_expand);
        t(ui, (BLUE, ic::BOX), tr("Rak Sementara", "Shelf"), tr("Seret file, teks, gambar, atau tautan ke tepi atas layar, lalu tarik lagi ke app mana saja", "Drag files, text, pictures or links to the top edge, then out again into any app"), &mut cfg.rack);
        t(ui, (theme::RED.r() as u32 * 65536 + 0x4440, ic::BELL), tr("Panel Notifikasi", "Notification panel"), tr("Alt+N membuka daftar notifikasi Windows di Notch", "Alt+N opens the Windows notification list in the Notch"), &mut cfg.notifications);
        if cfg.notifications {
            t(ui, (INDIGO, ic::MOON), tr("Jangan Ganggu", "Do not disturb"), tr("Notch diam saat ada notifikasi baru. Pop-up Windows tidak berubah", "The Notch stays quiet. Windows' own pop-ups do not change"), &mut cfg.notif_quiet);
        }
        t(ui, (crate::notch::BLURPLE, ic::PHONE), tr("Kartu Panggilan Discord", "Discord call card"), tr("Saat Discord memakai mikrofon: durasi, volume, dan tombol mic di Control Center", "While Discord uses the microphone: how long, its volume and the mic button in the Control Center"), &mut cfg.call_card);
        t(ui, (PURPLE, ic::MUSIC), tr("Musik di Notch", "Music"), tr("Judul lagu yang sedang diputar", "The song that is playing"), &mut cfg.show_music);
        if cfg.show_music {
            t(ui, (PINK, ic::MUSIC), tr("Kabari Lagu Baru", "Announce a new song"), tr("Sampul dan judulnya muncul sebentar", "Its cover and title appear for a moment"), &mut cfg.live_song);
        }
        t(ui, (GREEN, ic::BOLT), tr("Kabari Saat Pengisi Daya Dipasang", "Announce the charger"), "", &mut cfg.live_charge);
        t(ui, (theme::RED.r() as u32 * 65536 + 0x4440, ic::WARN), tr("Peringatan Baterai Lemah", "Low battery warning"), tr("Notch muncul dan memberi garis merah", "The Notch appears with a red line"), &mut cfg.low_battery_always_show);
        if cfg.low_battery_always_show {
            slider(ui, (ORANGE, ic::BATTERY), tr("Batas Baterai Lemah", "Low battery level"), "", &mut cfg.low_battery_threshold, 5, 60, 5, "%");
        }
    });
}

/// Three columns, left, right and hidden; the items are dragged from one to another.
fn lanes(ui: &mut Ui, cfg: &mut Config) {
    let c = pal();
    let ctx = ui.ctx().clone();
    let [l, r] = notch::sides(cfg).map(|l| l.into_iter().map(String::from).collect::<Vec<_>>());
    let hidden: Vec<String> = l.iter().chain(&r).filter(|i| !notch::shown(cfg, i)).cloned().collect();
    let mut cols = [l, r].map(|l| l.into_iter().filter(|i| notch::shown(cfg, i)).collect::<Vec<_>>()).into_iter().chain([hidden]).collect::<Vec<_>>();
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0 + 5.0 * 32.0), Sense::hover());
    let pa = ui.painter().clone();
    let w = (all.width() - 20.0) / 3.0;
    let col = |i: usize| Rect::from_min_size(pos2(all.left() + i as f32 * (w + 10.0), all.top()), vec2(w, all.height()));
    let hand = ctx.input(|i| i.pointer.latest_pos());
    let held = egui::Id::new("lane-held");
    let carried: Option<(String, Vec2)> = ctx.data(|d| d.get_temp(held)).flatten();
    for (i, t) in [tr("Kiri", "Left"), tr("Kanan", "Right"), tr("Tidak tampil", "Hidden")].into_iter().enumerate() {
        let q = col(i);
        let over = carried.is_some() && hand.is_some_and(|h| q.contains(h));
        pa.rect(q, 10.0, if over { mix(c.card, c.accent, 0.10) } else { c.card }, Stroke::new(1.0_f32, if over { c.accent } else { c.border }), StrokeKind::Inside);
        pa.text(q.left_top() + vec2(13.0, 17.0), Align2::LEFT_CENTER, t, semi(11.0), c.sub);
    }
    let old = cols.clone();
    let mut items: Vec<(usize, usize, String)> = cols.iter().enumerate().flat_map(|(i, l)| l.iter().enumerate().map(move |(k, n)| (i, k, n.clone()))).collect();
    items.sort_by_key(|x| carried.as_ref().is_some_and(|d| d.0 == x.2)); // the carried one on top
    for (i, k, n) in items {
        let id = egui::Id::new(("lane", n.clone()));
        let goal = col(i).left_top() + vec2(8.0, 32.0 + k as f32 * 32.0) - all.min.to_vec2();
        let g = |a: &str, v: f32| crate::motion::value(&ctx, id.with(a), v, crate::motion::Feel::Quick, false);
        let mut q = Rect::from_min_size(all.min + vec2(g("x", goal.x), g("y", goal.y)), vec2(w - 16.0, 28.0));
        let mine = carried.as_ref().filter(|d| d.0 == n);
        if let (Some(d), Some(h)) = (mine, hand) {
            q = Rect::from_min_size(h - d.1, q.size());
            theme::shadow(&pa, q, 8, 90);
        }
        let res = ui.touch(q, id, Sense::drag());
        let (glyph, name) = match n.as_str() { "clock" => (ic::CLOCK, tr("Jam", "Clock")), "network" => (ic::WIFI, tr("Jaringan", "Network")), "cpu" => (ic::CPU, "CPU"), "ram" => (ic::RAM, "RAM"), _ => (ic::BATTERY, tr("Baterai", "Battery")) };
        pa.rect(q, 8.0, if res.hovered() || mine.is_some() { mix(c.raised, c.text, 0.08) } else { c.raised }, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
        let k = if i == 2 && mine.is_none() { 0.55 } else { 1.0 };
        icon(&pa, q.left_center() + vec2(17.0, 0.0), glyph, 12.0, alpha(c.text, k));
        pa.text(q.left_center() + vec2(33.0, 0.0), Align2::LEFT_CENTER, name, reg(12.0), alpha(c.text, k));
        for d in 0..6 {
            pa.circle_filled(q.right_center() + vec2(-15.0 + (d % 2) as f32 * 4.5, (d / 2) as f32 * 4.5 - 4.5), 1.0, c.sub); // the grip
        }
        if res.drag_started() {
            ctx.data_mut(|d| d.insert_temp(held, Some((n.clone(), hand.map(|h| h - q.min).unwrap_or_default()))));
        }
        if let (true, Some(h)) = (res.dragged(), hand) {
            if let Some(to) = (0..3).find(|i| h.x < col(*i).right() + 5.0).or(Some(2)) {
                cols.iter_mut().for_each(|l| l.retain(|x| *x != n));
                let at = (((h.y - all.top() - 32.0) / 32.0).max(0.0) as usize).min(cols[to].len());
                cols[to].insert(at, n.clone());
            }
            ctx.request_repaint();
        }
        if res.drag_stopped() {
            ctx.data_mut(|d| d.insert_temp(held, None::<(String, Vec2)>));
        }
    }
    if cols != old {
        for (i, l) in cols.iter().enumerate() {
            l.iter().for_each(|n| notch::show(cfg, n, i < 2));
        }
        cfg.notch_left = cols[0].clone();
        cfg.notch_right = cols[1].iter().chain(&cols[2]).cloned().collect();
    }
}

fn dock_page(ctx: &egui::Context, ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    heading(ui, tr("Posisi & tampilan Dock", "Dock position & look"));
    let seen = cfg.clone();
    card(ui, |ui| {
        let mode = match cfg.reveal_mode.as_str() { "win_key" => tr("Tombol Win", "Win key"), "edge_hover" => tr("Hover Tepi", "Edge hover"), "always" => tr("Selalu", "Always"), _ => "Smart Dodge" };
        preview(ui, tr("Pratinjau Dock", "Dock preview"), &format!("{mode} · {}px → {}px", cfg.icon_size, if cfg.magnification { cfg.magnified_size } else { cfg.icon_size }), 136.0, |pa, r| {
            let s = seen.icon_size as f32 * 0.5;
            mini_dock(pa, r, s, &seen.dock_position, (seen.dock_position == "bottom").then_some(2), if seen.magnification { (seen.magnified_size as f32 * 0.5).min(38.0) } else { s });
        });
        row(ui, (BLUE, ic::DOCK), tr("Aktifkan Dock", "Turn on the Dock"), "", "", |ui| { toggle(ui, &mut cfg.dock_enabled); });
        row(ui, (SLATE, ic::REMOVE), tr("Sembunyikan Taskbar Windows", "Hide the Windows taskbar"), "", tr("Taskbar kembali saat LaneKit ditutup, juga kalau LaneKit berhenti mendadak.", "The taskbar comes back when LaneKit closes, even if it stops suddenly."), |ui| { toggle(ui, &mut cfg.hide_taskbar); });
        choices(ui, tr("Posisi di Layar", "Position"), "", &mut cfg.dock_position, &dock_places(), |pa, r, k| mini_dock(pa, r, 10.7, k, None, 10.7));
        reveal(ui, cfg);
        slider(ui, (BLUE, ic::TIMER), tr("Jeda Sembunyi Dock", "Delay before the Dock hides"), "", &mut cfg.hide_delay_ms, 0, 3000, 50, "ms");
        let mut t = cfg.win_summon_timeout_secs.to_string();
        row(ui, (BLUE, ic::CLOCK), tr("Batas Waktu Setelah Tombol Win", "Time shown after the Win key"), "", tr("Dock yang dipanggil dengan tombol Win hilang sendiri setelah waktu ini.", "A Dock called with the Win key leaves by itself after this time."), |ui| segmented(ui, &mut t, &[("5", tr("5d", "5s")), ("8", tr("8d", "8s")), ("15", tr("15d", "15s")), ("30", tr("30d", "30s")), ("0", "Manual")]));
        cfg.win_summon_timeout_secs = t.parse().unwrap_or(8);
        row(ui, (BLUE, ic::MOON), tr("Sembunyi Saat Tidak Dipakai", "Hide when idle"), "", tr("Dock turun setelah pointer diam 5 detik.", "The Dock leaves after the pointer rests for 5 seconds."), |ui| { toggle(ui, &mut cfg.smart_dodge_idle_hide); });
        row(ui, (BLUE, ic::APPS), tr("Ikon Seragam untuk Files, Browser & Terminal", "Matching icons for Files, Browser & Terminal"), "", "", |ui| { toggle(ui, &mut cfg.generic_icons); });
        row(ui, (PURPLE, ic::PALETTE), tr("Gaya Ikon LaneKit", "LaneKit icon style"), tr("Untuk ikon yang digambar LaneKit sendiri", "For the icons LaneKit draws itself"), "", |ui| segmented(ui, &mut cfg.icon_style, &[("solid", tr("Padat", "Solid")), ("glass", tr("Kaca", "Glass")), ("flat", tr("Datar", "Flat"))]));
        row(ui, (SLATE, ic::DELETE), tr("Tempat Sampah di Dock", "Recycle Bin in the Dock"), "", "", |ui| { toggle(ui, &mut cfg.show_trash); });
        row(ui, (PURPLE, ic::WINDOW), tr("Gambar Jendela di Atas Ikon", "Window previews"), tr("Arahkan mouse ke ikon untuk melihat, membuka, atau menutup jendelanya", "Rest the pointer on an icon to see its windows, go to one, or close it"), tr("Gambarnya hidup: video di dalamnya tetap berjalan. Klik tengah pada gambar juga menutup jendela.", "The pictures are live: a video in them keeps playing. A middle click on one closes its window."), |ui| { toggle(ui, &mut cfg.dock_previews); });
        row(ui, (PINK, ic::BELL), tr("Angka Notifikasi di Ikon", "Notification count on icons"), tr("Hilang setelah app-nya kamu buka", "Gone once you have opened the app"), tr("Dihitung dari daftar notifikasi Windows. App yang tidak mengirim notifikasi ke Windows tidak punya angka.", "Counted from the list of notifications in Windows. An app that sends none there has no number."), |ui| { toggle(ui, &mut cfg.dock_badges); });
        row(ui, (GREEN, ic::ARROW_UP), tr("Panah Aplikasi Latar", "Arrow for background apps"), tr("Membuka daftar semua yang sedang berjalan, termasuk yang tanpa jendela", "Opens a list of everything that runs, also without a window"), "", |ui| { toggle(ui, &mut cfg.show_running); });
    });
    heading(ui, tr("Ukuran ikon & pembesaran", "Icon size & magnification"));
    card(ui, |ui| {
        size_rows(ui, cfg);
    });
    heading(ui, tr("Aplikasi di Dock", "Apps in the Dock"));
    card(ui, |ui| {
        let n = cfg.pinned.len();
        let (mut del, mut up, mut down) = (None, None, None);
        for (i, a) in cfg.pinned.iter().enumerate() {
            row(ui, (SLATE, ic::PIN), &a.name, "", "", |ui| {
                if button(ui, ic::DELETE, "", 28.0).clicked() { del = Some(i) }
                if button(ui, ic::ARROW_DOWN, "", 28.0).clicked() && i + 1 < n { down = Some(i) }
                if button(ui, ic::ARROW_UP, "", 28.0).clicked() && i > 0 { up = Some(i) }
            });
        }
        if let Some(i) = del { cfg.pinned.remove(i); }
        if let Some(i) = up { cfg.pinned.swap(i, i - 1); }
        if let Some(i) = down { cfg.pinned.swap(i, i + 1); }
        w::line(ui);
        ui.add_space(8.0);
        field(ui, &mut st.pin_query, tr("Cari aplikasi untuk dipasang, atau tulis path .exe", "Search an app to pin, or type an .exe path"), ui.available_width());
        ui.add_space(4.0);
        let q = st.pin_query.trim().to_lowercase();
        if !q.is_empty() {
            let apps = shared::get().apps.clone();
            let mut hits: Vec<(f32, PinnedApp)> = apps.iter().map(|a| (crate::finder::score(&a.name, &q), PinnedApp { name: a.name.clone(), command: a.target.clone() })).filter(|h| h.0 > 0.0).collect();
            hits.sort_by(|a, b| b.0.total_cmp(&a.0));
            if q.ends_with(".exe") {
                let t = st.pin_query.trim().to_string();
                hits.insert(0, (0.0, PinnedApp { name: t.rsplit('\\').next().unwrap_or(&t).trim_end_matches(".exe").into(), command: t }));
            }
            for (_, a) in hits.into_iter().take(5) {
                row(ui, (GREEN, ic::ADD), &a.name, "", "", |ui| {
                    if button(ui, ic::PIN, tr("Pasang", "Pin"), 84.0).clicked() {
                        cfg.pinned.push(a.clone());
                        st.pin_query.clear();
                    }
                });
            }
        }
        ui.add_space(4.0);
    });
    heading(ui, tr("Indikator Dock", "Dock indicators"));
    card(ui, |ui| {
        row(ui, (GREEN, ic::INFO), tr("Titik di Bawah Ikon", "Dots under icons"), tr("Hijau terbuka · kuning minimize · biru dan ungu di desktop lain", "Green open · yellow minimised · blue and purple on other desktops"), "", |ui| { toggle(ui, &mut cfg.show_indicators); });
        row(ui, (BLUE, ic::DESKTOPS), tr("Tampilkan Jendela dari Semua Desktop", "Show windows from every desktop"), tr("Klik jendela di desktop lain langsung pindah ke sana", "Clicking a window elsewhere takes you there"), "", |ui| { toggle(ui, &mut cfg.dock_all_desktops); });
        if cfg.dock_all_desktops {
            row(ui, (PURPLE, ic::MOVE), tr("Tarik Jendela ke Desktop Ini", "Bring the window to this desktop"), tr("Bukan pindah ke desktop jendela itu", "Instead of going to the window's desktop"), "", |ui| { toggle(ui, &mut cfg.dock_bring); });
        }
    });
    let _ = ctx;
}

fn workspace_page(ui: &mut Ui, cfg: &mut Config) {
    heading(ui, "Workspace & Mission Control");
    card(ui, |ui| {
        count_row(ui, cfg);
        row(ui, (BLUE, ic::GRID), tr("Gaya Mission Control", "Mission Control style"), tr("Tekan G di dalamnya untuk berpindah gaya", "Press G inside it to switch"), "", |ui| segmented(ui, &mut cfg.overview_style, &[("spaces", "Spaces"), ("grid", tr("Grid Desktop", "Desktop grid"))]));
        row(ui, (ORANGE, ic::LAYERS), tr("Tampilkan Jendela dari Semua Desktop", "Show windows from every desktop"), tr("Di panggung utama Mission Control", "On the main stage of Mission Control"), "", |ui| { toggle(ui, &mut cfg.mission_all_desktops); });
        row(ui, (INDIGO, ic::NOTCH), tr("Garis Desktop di Notch", "Desktop line in the Notch"), "", "", |ui| { toggle(ui, &mut cfg.show_badge); });
        row(ui, (PURPLE, ic::LOOP), tr("Putar Balik di Ujung Desktop", "Wrap around at the last desktop"), "", "", |ui| { toggle(ui, &mut cfg.wrap_around); });
        row(ui, (BLUE, ic::FOCUS), tr("Ingat Jendela Terakhir", "Remember the last window"), tr("Setiap desktop kembali ke jendela yang terakhir dipakai", "Each desktop returns to the window you used last"), "", |ui| { toggle(ui, &mut cfg.remember_focus); });
    });
    heading(ui, tr("Animasi", "Animation"));
    card(ui, |ui| {
        window_row(ui, cfg);
        row(ui, (BLUE, ic::BOLT), tr("Animasi Pindah Desktop", "Desktop animation"), "", "", |ui| segmented(ui, &mut cfg.transition, &[("none", tr("Instan", "Instant")), ("slide", "Slide")]));
        if cfg.transition == "slide" {
            row(ui, (PURPLE, ic::KEYBOARD), tr("Pintasan Pindah Tanpa Animasi", "Shortcuts switch without animation"), tr("Geser touchpad tetap beranimasi", "Touchpad swipes keep the animation"), "", |ui| { toggle(ui, &mut cfg.shortcut_instant_switch); });
        }
        if !crate::motion::big() {
            row(ui, (ORANGE, ic::WARN), tr("Animasi ini sedang dijeda", "These animations are paused"), if cfg.animations == "off" { tr("Efek animasi LaneKit dimatikan", "LaneKit's animation effects are off") } else { tr("Efek animasi Windows mati. LaneKit bisa tetap memutarnya", "Windows animation effects are off. LaneKit can still play them") }, "", |ui| {
                if button(ui, "", tr("Nyalakan", "Turn on"), 90.0).clicked() {
                    cfg.animations = "on".into();
                }
            });
        }
    });
}

fn placements() -> Vec<(String, String)> {
    [("maximized", "Penuh", "Maximised"), ("center", "Tengah", "Centre"), ("left", "Kiri", "Left"), ("right", "Kanan", "Right"), ("top_left", "Kiri atas", "Top left"), ("top_right", "Kanan atas", "Top right"), ("bottom_left", "Kiri bawah", "Bottom left"), ("bottom_right", "Kanan bawah", "Bottom right")].iter().map(|(k, a, b)| (k.to_string(), tr(a, b).to_string())).collect()
}

fn window_page(ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    heading(ui, tr("Smart Snap & jendela", "Smart Snap & windows"));
    card(ui, |ui| {
        row(ui, (ORANGE, ic::WINDOW), tr("Smart Snap (Win + Panah)", "Smart Snap (Win + arrows)"), "", tr("Kiri dan kanan membagi dua, lalu atas dan bawah membagi empat.", "Left and right split in two, then up and down split in four."), |ui| { toggle(ui, &mut cfg.smart_snap); });
        if cfg.smart_snap {
            row(ui, (ORANGE, ic::GRID), tr("Mode Layout Snap", "Snap layout"), "", "", |ui| segmented(ui, &mut cfg.snap_layout_mode, &[("full", tr("Penuh", "Full")), ("quadrants_only", tr("4 Bagian", "Quarters")), ("halves_only", tr("2 Bagian", "Halves"))]));
            row(ui, (PINK, ic::ARROW_DOWN), tr("Aksi Win + Bawah", "Win + Down"), "", "", |ui| segmented(ui, &mut cfg.snap_down_action, &[("center_float", tr("Melayang", "Float")), ("center_then_minimize", tr("Melayang, lalu min", "Float, then min")), ("minimize", "Minimize")]));
            row(ui, (BLUE, ic::RESIZE), tr("Ukuran Jendela Melayang", "Floating size"), "", "", |ui| segmented(ui, &mut cfg.snap_center_size, &[("compact", "62%"), ("medium", "72%"), ("large", "84%")]));
        }
        row(ui, (INDIGO, ic::PALETTE), tr("Border Fokus", "Focus border"), "", tr("Mewarnai bingkai jendela aktif dengan warna aksen.", "Colours the frame of the active window."), |ui| { toggle(ui, &mut cfg.focus_border); });
        row(ui, (BLUE, ic::MOVE), tr("Geser & Ubah Ukuran Pakai Alt+Klik", "Move & resize with Alt+click"), "", tr("Tahan Alt lalu tarik jendela dari mana saja. Klik kanan untuk ubah ukuran.", "Hold Alt and drag a window anywhere. Right-drag resizes."), |ui| { toggle(ui, &mut cfg.alt_drag); });
        row(ui, (GREEN, ic::SAVE), tr("Posisi Aplikasi yang Baru Dibuka", "Position of newly opened apps"), "", "", |ui| combo(ui, "place", &mut cfg.default_placement, &[("default".into(), tr("Terserah aplikasi", "Up to the app").into()), ("remember".into(), tr("Ingat terakhir", "Remember last").into()), ("maximized".into(), tr("Selalu penuh", "Always maximised").into()), ("center".into(), tr("Selalu di tengah", "Always centred").into())]));
    });
    heading(ui, tr("Padding & jarak", "Padding & gap"));
    card(ui, |ui| {
        row(ui, (BLUE, ic::RESIZE), tr("Beri Jarak dari Tepi Layar", "Keep away from the screen edges"), "", "", |ui| { toggle(ui, &mut cfg.fullscreen_padding); });
        if cfg.fullscreen_padding {
            for (g, t, v) in [(ic::ARROW_UP, tr("Padding Atas", "Top"), &mut cfg.padding_top_px), (ic::ARROW_DOWN, tr("Padding Bawah", "Bottom"), &mut cfg.padding_bottom_px), (ic::ARROW_LEFT, tr("Padding Kiri", "Left"), &mut cfg.padding_left_px), (ic::ARROW_RIGHT, tr("Padding Kanan", "Right"), &mut cfg.padding_right_px)] {
                row(ui, (BLUE, g), t, "", "", |ui| stepper(ui, v, 0, 120, 2, " px"));
            }
        }
        row(ui, (GREEN, ic::SWAP), tr("Jarak Antar Jendela", "Gap between windows"), "", "", |ui| stepper(ui, &mut cfg.snap_gap_px, 0, 36, 2, " px"));
    });
    heading(ui, tr("Aturan per aplikasi", "Rules per app"));
    card(ui, |ui| {
        let mut del = None;
        for (i, r) in cfg.rules.iter_mut().enumerate() {
            row(ui, (PURPLE, ic::WINDOW), &r.exe, "", "", |ui| {
                if button(ui, ic::DELETE, "", 28.0).clicked() { del = Some(i) }
                let mut d = r.desktop.to_string();
                let l: Vec<(String, String)> = (0..=9).map(|n| (n.to_string(), if n == 0 { tr("Desktop aktif", "Current desktop").into() } else { format!("Desktop {n}") })).collect();
                combo(ui, &format!("rd{i}"), &mut d, &l);
                r.desktop = d.parse().unwrap_or(0);
                combo(ui, &format!("rp{i}"), &mut r.placement, &placements());
            });
        }
        if let Some(i) = del { cfg.rules.remove(i); }
        row(ui, (GREEN, ic::ADD), tr("Aturan Baru", "New rule"), "", tr("Saat aplikasi ini dibuka, jendelanya langsung ditaruh di tempat yang kamu pilih.", "When this app opens, its window goes to the place you chose."), |ui| {
            if button(ui, ic::ADD, tr("Tambah", "Add"), 88.0).clicked() && !st.rule_exe.trim().is_empty() {
                let mut e = st.rule_exe.trim().to_lowercase();
                if !e.ends_with(".exe") { e.push_str(".exe") }
                cfg.rules.push(Rule { exe: e, placement: "maximized".into(), desktop: 0 });
                st.rule_exe.clear();
            }
            let mut open: Vec<String> = shared::get().wins.iter().map(|w| w.exe.clone()).collect();
            open.sort();
            open.dedup();
            let l: Vec<(String, String)> = open.into_iter().map(|e| (e.clone(), e)).collect();
            field(ui, &mut st.rule_exe, "chrome.exe", 130.0);
            let mut pick = String::from(tr("Yang terbuka", "Open now"));
            let was = pick.clone();
            combo(ui, "open-now", &mut pick, &l);
            if pick != was { st.rule_exe = pick }
        });
    });
}

fn touchpad_page(ui: &mut Ui, cfg: &mut Config) {
    heading(ui, "Precision Touchpad");
    let (ok, msg) = crate::touchpad::status();
    card(ui, |ui| {
        row(ui, (PINK, ic::TOUCHPAD), tr("Aktifkan Gestur LaneKit", "Turn on LaneKit gestures"), "", tr("Dibaca langsung dari touchpad, tanpa driver tambahan.", "Read straight from the touchpad, with no extra driver."), |ui| { toggle(ui, &mut cfg.touchpad_enabled); });
        row(ui, (if ok { GREEN } else { ORANGE }, if ok { ic::CHECK } else { ic::INFO }), tr("Status Touchpad", "Touchpad status"), &msg, "", |_| {});
        row(ui, (BLUE, ic::SHIELD), tr("Matikan Gestur Bawaan Windows Sementara", "Pause Windows' own gestures"), tr("Dikembalikan persis seperti semula saat LaneKit ditutup", "Put back exactly as they were when LaneKit closes"), "", |ui| { toggle(ui, &mut cfg.auto_takeover_windows_gestures); });
    });
    heading(ui, tr("Pemetaan gestur", "Gestures"));
    card(ui, |ui| {
        let sw = tr("Ganti Desktop", "Desktops");
        let off = tr("Nonaktif", "Off");
        row(ui, (BLUE, ic::SWAP), tr("Geser 3 Jari (Kiri / Kanan)", "3 fingers left / right"), "", "", |ui| segmented(ui, &mut cfg.three_finger_horizontal, &[("alt_tab", "Alt + Tab"), ("desktop_switch", sw), ("disabled", off)]));
        row(ui, (GREEN, ic::DESKTOPS), tr("Geser 4 Jari (Kiri / Kanan)", "4 fingers left / right"), "", "", |ui| segmented(ui, &mut cfg.four_finger_horizontal, &[("desktop_switch", sw), ("alt_tab", "Alt + Tab"), ("disabled", off)]));
        let mut v = if cfg.vertical_mission_control { "on".to_string() } else { "off".into() };
        row(ui, (INDIGO, ic::ARROW_UP), tr("Geser Ke Atas (3 & 4 Jari)", "Swipe up (3 & 4 fingers)"), "", "", |ui| segmented(ui, &mut v, &[("on", "Mission Control"), ("off", off)]));
        cfg.vertical_mission_control = v == "on";
        row(ui, (ORANGE, ic::ARROW_DOWN), tr("Geser 3 Jari Ke Bawah", "3 fingers down"), "", "", |ui| segmented(ui, &mut cfg.three_finger_down, &[("show_desktop", "Show Desktop"), ("app_grid", "App Grid"), ("disabled", off)]));
        row(ui, (PINK, ic::ARROW_DOWN), tr("Geser 4 Jari Ke Bawah", "4 fingers down"), "", "", |ui| segmented(ui, &mut cfg.four_finger_down, &[("app_grid", "App Grid"), ("show_desktop", "Show Desktop"), ("disabled", off)]));
        row(ui, (BLUE, ic::LOOP), tr("Arah Alami", "Natural direction"), tr("Geser kiri = desktop berikutnya", "Swipe left = next desktop"), "", |ui| { toggle(ui, &mut cfg.natural_desktop_swipe); });
    });
}

fn key_button(ui: &mut Ui, st: &mut St, id: &str, now: &mut String) {
    let c = pal();
    let rec = st.record.as_deref() == Some(id);
    let label = if rec { tr("Tekan tombol…", "Press keys…").to_string() } else if now.is_empty() || now == "disabled" { tr("Nonaktif", "Off").into() } else { now.clone() };
    let (r, res) = ui.allocate_exact_size(vec2(122.0, 25.0), Sense::click());
    ui.painter().rect(r, 6.0, if rec { mix(c.seg, c.accent, 0.3) } else { c.seg }, Stroke::new(1.0_f32, if rec || res.hovered() { c.accent } else { c.border }), StrokeKind::Inside);
    ui.painter().text(r.center() - vec2(0.0, 0.5), Align2::CENTER_CENTER, label, semi(11.0), if now == "disabled" && !rec { c.sub } else { c.text });
    if rec {
        if let Some(k) = hotkeys::RECORDED.lock().unwrap().take() {
            st.record = None;
            hotkeys::RECORDING.store(false, Ordering::SeqCst);
            // Esc cancels, Backspace switches the shortcut off
            let bare = !(k.win || k.alt || k.ctrl || k.shift);
            match hotkeys::chord_name(k) {
                _ if bare && k.vk == 0x1B => {}
                _ if bare && k.vk == 0x08 => *now = "disabled".into(),
                Some(n) if !bare || k.vk >= 0x70 => *now = n,
                _ => {}
            }
        }
        let focused = ui.ctx().input(|i| i.viewport().focused != Some(false));
        if res.clicked_elsewhere() || !focused {
            st.record = None;
            hotkeys::RECORDING.store(false, Ordering::SeqCst);
        }
    } else if res.on_hover_text(tr("Klik, lalu tekan pintasan baru. Backspace mematikan, Esc batal", "Click, then press the new shortcut. Backspace turns it off, Esc cancels")).clicked() {
        st.record = Some(id.into());
        *hotkeys::RECORDED.lock().unwrap() = None;
        hotkeys::RECORDING.store(true, Ordering::SeqCst);
    }
}

fn shortcut_page(_ctx: &egui::Context, ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    heading(ui, tr("Kontrol cepat & tombol Win", "Quick controls & Win key"));
    card(ui, |ui| {
        row(ui, (BLUE, ic::KEYBOARD), tr("Aktifkan Pintasan LaneKit", "Turn on LaneKit shortcuts"), "", "", |ui| { toggle(ui, &mut cfg.shortcuts_enabled); });
        row(ui, (BLUE, ic::START), tr("Tombol Win Ditekan Sendirian", "Win key on its own"), "", "", |ui| segmented(ui, &mut cfg.solo_win, &[("dock", "Dock"), ("app_grid", tr("Daftar Aplikasi", "App list")), ("windows", "Start Windows")]));
        volume_row(ui, cfg);
        row(ui, (PURPLE, ic::KEYBOARD), tr("Daftar Pintasan Aktif", "List of active shortcuts"), tr("Bisa dibuka kapan saja", "Open it any time"), "", |ui| {
            if button(ui, "", &hotkeys::key_of(cfg, "cheat_sheet"), 84.0).clicked() { wm::send(Action::Cheat) }
        });
    });
    heading(ui, tr("Pintasan bawaan Windows", "Windows' own shortcuts"));
    card(ui, |ui| {
        let t = |ui: &mut Ui, tile, a: &str, v: &mut bool| row(ui, tile, a, "", "", |ui| { toggle(ui, v); });
        t(ui, (PURPLE, ic::SEARCH), tr("Alihkan Win + Q ke Pencarian", "Win + Q opens search"), &mut cfg.intercept_win_q);
        t(ui, (PURPLE, ic::SEARCH), tr("Alihkan Win + S ke Pencarian", "Win + S opens search"), &mut cfg.intercept_win_s);
        t(ui, (SLATE, ic::RUN), tr("Alihkan Win + R ke Jalankan LaneKit", "Win + R opens LaneKit's Run"), &mut cfg.intercept_win_r);
        t(ui, (GREEN, ic::NOTCH), tr("Alihkan Win + A ke Control Center", "Win + A opens the Control Center"), &mut cfg.intercept_win_a);
        t(ui, (GREEN, ic::BELL), tr("Alihkan Win + N ke Notifikasi LaneKit", "Win + N opens LaneKit's notifications"), &mut cfg.intercept_win_n);
        t(ui, (SLATE, ic::GEAR), tr("Alihkan Win + I ke Pengaturan Ini", "Win + I opens these settings"), &mut cfg.intercept_win_i);
        t(ui, (BLUE, ic::CROP), tr("Alihkan Win + Shift + S ke Tangkap Layar", "Win + Shift + S opens Capture"), &mut cfg.intercept_capture);
        t(ui, (BLUE, ic::LOCK), tr("Blokir Win + T dan Win + B", "Block Win + T and Win + B"), &mut cfg.block_taskbar_keys);
        t(ui, (ORANGE, ic::REMOVE), tr("Blokir Win + M dan Win + Home", "Block Win + M and Win + Home"), &mut cfg.block_win_m);
        t(ui, (GREEN, ic::WINDOW), tr("Blokir Win + Z", "Block Win + Z"), &mut cfg.block_win_z);
        row(ui, (INDIGO, ic::APPS), "Win + 1..9", "", "", |ui| segmented(ui, &mut cfg.win_number, &[("dock", tr("Item Dock", "Dock item")), ("off", tr("Nonaktif", "Off")), ("windows", "Windows")]));
    });
    for (g, a, b, tile) in [("system", "Pintasan sistem", "System shortcuts", (BLUE, ic::BOLT)), ("desktop", "Pintasan desktop", "Desktop shortcuts", (PURPLE, ic::DESKTOPS)), ("window", "Pintasan jendela", "Window shortcuts", (GREEN, ic::WINDOW))] {
        heading(ui, tr(a, b));
        card(ui, |ui| {
            for d in hotkeys::DEFAULTS.iter().filter(|d| d.group == g) {
                shortcut_row(ui, st, cfg, d, tile);
            }
        });
    }
    heading(ui, tr("Peluncur & makro", "Launchers & macros"));
    card(ui, |ui| {
        let mut del = None;
        for i in 0..cfg.launchers.len() {
            let l = cfg.launchers[i].clone();
            let mut k = l.key.clone();
            row(ui, (ORANGE, ic::RUN), &l.name, "", "", |ui| {
                if button(ui, ic::DELETE, "", 28.0).clicked() { del = Some(i) }
                key_button(ui, st, &format!("launch{i}"), &mut k);
            });
            cfg.launchers[i].key = k;
        }
        if let Some(i) = del { cfg.launchers.remove(i); }
        row(ui, (GREEN, ic::ADD), tr("Baru", "New"), "", tr("Makro: tulis keys: lalu langkahnya. Contoh  keys: Ctrl+C, 200ms, \"halo\", Enter", "Macro: write keys: and the steps. Example  keys: Ctrl+C, 200ms, \"hello\", Enter"), |ui| {
            if button(ui, ic::ADD, tr("Tambah", "Add"), 88.0).clicked() && !matches!(crate::macros::read(&st.launcher.1), Some(Err(_))) && !st.launcher.0.trim().is_empty() && !st.launcher.1.trim().is_empty() {
                let (n, c, _) = std::mem::take(&mut st.launcher);
                cfg.launchers.push(Launcher { name: n.trim().into(), key: "disabled".into(), command: c.trim().into() });
            }
            field(ui, &mut st.launcher.1, tr("Path, alamat, atau keys: …", "Path, address or keys: …"), 210.0);
            field(ui, &mut st.launcher.0, tr("Nama", "Name"), 110.0);
        });
    });
    heading(ui, tr("Alias pencarian", "Search aliases"));
    card(ui, |ui| {
        let mut del = None;
        for (i, (a, n)) in cfg.aliases.iter().enumerate() {
            row(ui, (INDIGO, ic::SEARCH), &format!("{a}  →  {n}"), "", "", |ui| {
                if button(ui, ic::DELETE, "", 28.0).clicked() { del = Some(i) }
            });
        }
        if let Some(i) = del { cfg.aliases.remove(i); }
        row(ui, (GREEN, ic::ADD), tr("Baru", "New"), "", tr("Ketik singkatannya di pencarian untuk langsung menemukan aplikasinya.", "Type the short form in search to find the app at once."), |ui| {
            if button(ui, ic::ADD, tr("Tambah", "Add"), 88.0).clicked() && !st.alias.0.trim().is_empty() && !st.alias.1.trim().is_empty() {
                let (a, n) = std::mem::take(&mut st.alias);
                cfg.aliases.push((a.trim().to_lowercase(), n.trim().into()));
            }
            field(ui, &mut st.alias.1, tr("Nama aplikasi", "App name"), 180.0);
            field(ui, &mut st.alias.0, tr("Singkatan", "Short form"), 100.0);
        });
    });
}

fn plugin_page(ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    ui.add_space(18.0);
    let c = pal();
    let list = [
        (PURPLE, ic::KEYBOARD, tr("Keyboard Remap", "Keyboard remap"), tr("Ganti fungsi tombol yang rusak, atau matikan tombol yang macet.", "Give a broken key another job, or switch off a stuck one.")),
        (BLUE, ic::ZOOM_IN, tr("Perbesar & Coret Layar", "Zoom & draw"), tr("Ctrl+1 mencoret di layar, Ctrl+2 memperbesar layar.", "Ctrl+1 draws on the screen, Ctrl+2 zooms in.")),
        (INDIGO, ic::CLIPBOARD, tr("Riwayat Clipboard (Win + V)", "Clipboard history (Win + V)"), tr("Teks dan gambar yang disalin, bisa dicari dan disematkan.", "Copied text and pictures, searchable and pinnable.")),
    ];
    for (i, (col, g, t, s)) in list.into_iter().enumerate() {
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 53.6), Sense::click());
        let on = match i { 0 => &mut cfg.plugin_remap, 1 => &mut cfg.plugin_zoom, _ => &mut cfg.plugin_clipboard };
        ui.painter().rect(r, 10.0, if res.hovered() { c.raised } else { c.card }, Stroke::new(1.0_f32, if *on { mix(c.border, c.accent, 0.7) } else { c.border }), StrokeKind::Inside);
        let q = Rect::from_center_size(r.left_center() + vec2(27.0, 0.0), Vec2::splat(28.6));
        ui.painter().rect_filled(q, 10.0, theme::hex(col));
        icon(ui.painter(), q.center(), g, 13.0, Color32::WHITE);
        ui.painter().text(r.left_center() + vec2(52.6, -7.4), Align2::LEFT_CENTER, t, semi(12.0), c.text);
        theme::text(ui.painter(), r.left_center() + vec2(52.6, 8.6), Align2::LEFT_CENTER, s, reg(11.0), c.sub, 400.0);
        icon(ui.painter(), r.right_center() - vec2(16.0, 0.0), if st.plugin == i + 1 { ic::DOWN } else { ic::RIGHT }, 9.0, c.sub);
        let mut u = ui.new_child(egui::UiBuilder::new().id_salt(("pl", i)).max_rect(Rect::from_min_max(r.min, r.max - vec2(30.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        toggle(&mut u, on);
        if res.clicked() {
            st.plugin = if st.plugin == i + 1 { 0 } else { i + 1 };
        }
        ui.add_space(7.4);
        if st.plugin != i + 1 {
            continue;
        }
        match i {
            0 => card(ui, |ui| {
                let mut del = None;
                for (k, m) in cfg.remaps.iter().enumerate() {
                    let to = if hotkeys::key_vk(&m.to).is_some() { m.to.as_str() } else { tr("mati", "off") };
                    row(ui, (PURPLE, ic::KEYBOARD), &format!("{}  →  {to}", m.from), "", "", |ui| {
                        if button(ui, ic::DELETE, "", 28.0).clicked() { del = Some(k) }
                    });
                }
                if let Some(k) = del { cfg.remaps.remove(k); }
                row(ui, (GREEN, ic::ADD), tr("Baru", "New"), "", tr("Tulis nama tombol: A, F5, CapsLock, Esc, Delete. Tujuan kosong mematikan tombol.", "Write key names: A, F5, CapsLock, Esc, Delete. An empty target switches the key off."), |ui| {
                    let good = hotkeys::key_vk(&st.remap.0).is_some() && (st.remap.1.trim().is_empty() || hotkeys::key_vk(&st.remap.1).is_some());
                    if button(ui, ic::ADD, tr("Tambah", "Add"), 88.0).clicked() && good {
                        let (a, b) = std::mem::take(&mut st.remap);
                        cfg.remaps.retain(|m| !m.from.eq_ignore_ascii_case(a.trim()));
                        cfg.remaps.push(Remap { from: a.trim().into(), to: b.trim().into() });
                    }
                    field(ui, &mut st.remap.1, tr("jadi", "becomes"), 110.0);
                    field(ui, &mut st.remap.0, tr("tombol", "key"), 110.0);
                });
            }),
            1 => card(ui, |ui| {
                row(ui, (BLUE, ic::EDIT), tr("Coret Layar", "Draw on screen"), tr("1 sampai 6 warna · P pena · A panah · R kotak · O lingkar", "1 to 6 colour · P pen · A arrow · R box · O oval"), "", |ui| { if button(ui, "", "Ctrl+1", 72.0).clicked() { wm::send(Action::Draw) } });
                row(ui, (BLUE, ic::ZOOM_IN), tr("Perbesar Layar", "Zoom"), tr("Gambar diam. Roda mouse mengatur besarnya", "A still picture. The wheel sets the size"), "", |ui| { if button(ui, "", "Ctrl+2", 72.0).clicked() { wm::send(Action::Zoom) } });
            }),
            _ => card(ui, |ui| {
                slider(ui, (INDIGO, ic::CLIPBOARD), tr("Jumlah yang Disimpan", "How many to keep"), tr("Hanya di memori. Hilang saat LaneKit ditutup, dan kata sandi dari pengelola kata sandi dilewati.", "Only in memory. Gone when LaneKit closes, and secrets from password managers are skipped."), &mut cfg.clipboard_max, 10, 200, 10, "");
                row(ui, (SLATE, ic::DELETE), tr("Kosongkan Riwayat", "Clear the history"), "", "", |ui| { if button(ui, "", tr("Kosongkan", "Clear"), 96.0).clicked() { shared::get().clips.clear() } });
            }),
        }
        ui.add_space(7.4);
    }
}

fn system_page(ui: &mut Ui, st: &mut St, cfg: &mut Config) {
    heading(ui, tr("Bahasa aplikasi", "Language"));
    card(ui, |ui| row(ui, (BLUE, ic::LANGUAGE), tr("Bahasa Aplikasi", "App language"), tr("Langsung berubah tanpa mulai ulang", "Changes at once, no restart"), "", |ui| segmented(ui, &mut cfg.language, &[("id", "Bahasa Indonesia"), ("en", "English")])));
    heading(ui, tr("Pembaruan", "Updates"));
    card(ui, |ui| update_rows(ui, cfg));
    heading(ui, tr("Sistem & privasi", "System & privacy"));
    card(ui, |ui| {
        let on = st.autostart.get_or_insert_with(p::autostart);
        row(ui, (GREEN, ic::POWER), tr("Mulai Saat Login", "Start at sign-in"), "", "", |ui| {
            if toggle(ui, on).changed() { p::set_autostart(*on) }
        });
        row(ui, (PURPLE, ic::VIDEO), tr("Tampil di Rekaman Layar", "Show in screen recordings"), tr("Matikan supaya Dock, Notch, dan panel tidak ikut terekam", "Turn off to keep the Dock, Notch and panels out of recordings"), "", |ui| { toggle(ui, &mut cfg.show_in_capture); });
        row(ui, (GREEN, ic::GAME), tr("Jeda Saat Game Layar Penuh", "Pause during full-screen games"), tr("Pintasan LaneKit berhenti dulu. LaneKit tidak menyuntik apa pun ke aplikasi lain", "LaneKit's shortcuts stop. LaneKit never injects anything into other apps"), "", |ui| { toggle(ui, &mut cfg.anticheat_guard); });
    });
    heading(ui, tr("Pemulihan", "Recovery"));
    card(ui, |ui| {
        row(ui, (GREEN, ic::SHIELD), tr("Penjaga Aktif", "The guardian is running"), tr("Kalau LaneKit berhenti mendadak, taskbar, jendela, dan gestur Windows dikembalikan", "If LaneKit stops suddenly, the taskbar, windows and Windows gestures come back"), "", |ui| { pill(ui, tr("Aktif", "On"), theme::hex(GREEN), Color32::WHITE); });
        row(ui, (ORANGE, ic::UNDO), tr("Kembalikan Semua ke Setelan Awal", "Reset everything"), tr("Pin, aturan, dan pintasan buatanmu ikut terhapus", "This also removes your pins, rules and shortcuts"), "", |ui| {
            let id = Id::new("sure");
            let sure = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            if button(ui, "", if sure { tr("Yakin? Klik lagi", "Sure? Click again") } else { tr("Kembalikan", "Reset") }, 124.0).clicked() {
                if sure {
                    *cfg = Config { onboarded: true, language: cfg.language.clone(), ..Default::default() };
                }
                ui.data_mut(|d| d.insert_temp(id, !sure));
            }
        });
    });
}

fn update_rows(ui: &mut Ui, cfg: &mut Config) {
    let u = update::view();
    let (own, v) = (update::VERSION, &u.version);
    let ready = u.state == "ready";
    let direct = ready && update::can_install();
    let (tile, title, sub) = match u.state {
        "newest" => ((GREEN, ic::CHECK), format!("LaneKit {own} {}", tr("sudah yang terbaru", "is the newest")), ""),
        "ready" => ((BLUE, ic::ARROW_DOWN), u.title.clone(), if direct {
            tr("LaneKit menutup sebentar, lalu terbuka lagi", "LaneKit closes for a moment and comes back")
        } else if update::installed() {
            tr("Tidak bisa dipasang dari sini. Unduh dari halamannya", "It cannot be installed from here. Download it from its page")
        } else {
            tr("Salinan ini tidak dipasang lewat setup. Unduh dari halamannya", "This copy did not come from the setup. Download it from its page")
        }),
        "looking" => ((BLUE, ic::RESET), tr("Mencari versi baru…", "Looking for a new version…").to_string(), ""),
        "loading" => ((BLUE, ic::ARROW_DOWN), format!("{} {v}: {}%", tr("Mengunduh", "Downloading"), u.percent.unwrap_or(0)), ""),
        "installing" => ((BLUE, ic::ARROW_DOWN), format!("{} {v}…", tr("Memasang", "Installing")), ""),
        "error" => ((ORANGE, ic::WARN), format!("LaneKit {own}"), u.error.unwrap_or("")),
        _ => ((SLATE, ic::INFO), format!("LaneKit {own}"), tr("Belum pernah dicek", "Not checked yet")),
    };
    row(ui, tile, &title, sub, "", |ui| {
        if matches!(u.state, "looking" | "loading" | "installing") {
            return;
        }
        let label = if direct { tr("Perbarui sekarang", "Update now") } else if ready { tr("Buka halamannya", "Open the page") } else { tr("Cek sekarang", "Check now") };
        if button(ui, "", label, 124.0).clicked() {
            update::press();
        }
    });
    row(ui, (PURPLE, ic::BELL), tr("Kabari Kalau Ada Versi Baru", "Tell me about new versions"), tr("Bertanya ke GitHub sekali sehari, tanpa data tentang kamu atau PC ini", "Asks GitHub once a day, with nothing about you or this PC"), "", |ui| { toggle(ui, &mut cfg.update_check); });
    if update::installed() {
        row(ui, (GREEN, ic::LOOP), tr("Perbarui Sendiri", "Update by itself"), tr("Saat PC tidak disentuh selama 5 menit", "When nobody has touched the PC for 5 minutes"), tr("Tidak saat ada layar penuh, panel, atau timer. Juga bertanya ke GitHub sekali sehari.", "Not during a full screen, an open panel or a timer. It asks GitHub once a day too."), |ui| { toggle(ui, &mut cfg.update_auto); });
    }
    row(ui, (SLATE, ic::GLOBE), tr("Catatan Rilis", "Release notes"), "", "", |ui| {
        if button(ui, "", tr("Buka", "Open"), 82.0).clicked() {
            std::thread::spawn(|| p::launch_with(&update::page(), ""));
        }
    });
}

fn log_page(ui: &mut Ui, st: &mut St) {
    heading(ui, tr("Log aktivitas (terbaru di atas)", "Activity log (newest first)"));
    let c = pal();
    card(ui, |ui| {
        row(ui, (BLUE, ic::PULSE), tr("Tampilkan", "Show"), "", "", |ui| segmented(ui, &mut st.log_filter, &[("all", tr("Semua", "All")), ("err", tr("Masalah", "Problems"))]));
        w::line(ui);
        ui.add_space(8.0);
        let logs = shared::get().logs.clone();
        let only = st.log_filter == "err";
        let l: Vec<_> = logs.iter().rev().filter(|l| !only || l.0 != 'i').take(200).collect();
        egui::Frame::NONE.fill(c.seg).stroke(Stroke::new(1.0_f32, c.border)).corner_radius(8).inner_margin(6).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("log").max_height(270.0).min_scrolled_height(270.0).auto_shrink([false, false]).show(ui, |ui| {
                if l.is_empty() {
                    ui.label(egui::RichText::new(if only { tr("Tidak ada masalah.", "No problems.") } else { tr("Belum ada catatan.", "Nothing yet.") }).color(c.sub));
                }
                for (k, t, m) in l {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                    let (tag, col) = match k { 'e' => ("ERR", 0x7F2A2E), 'w' => ("WARN", 0x7A5312), _ => ("INFO", 0x2E3642) };
                    let q = Rect::from_min_size(r.min + vec2(2.0, 3.0), vec2(34.0, 14.0));
                    ui.painter().rect_filled(q, 6.0, theme::hex(col));
                    ui.painter().text(q.center(), Align2::CENTER_CENTER, tag, semi(10.0), Color32::WHITE);
                    ui.painter().text(r.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, t, reg(10.0), c.sub);
                    theme::text(ui.painter(), r.left_center() + vec2(98.0, 0.0), Align2::LEFT_CENTER, m, reg(11.0), c.text, r.width() - 104.0);
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let bw = (ui.available_width() - 16.0) / 3.0;
            if button(ui, ic::COPY, tr("Salin", "Copy"), bw).clicked() {
                p::clipboard_write(&p::Clip::Text(logs.iter().map(|l| format!("{} {} {}\r\n", l.1, l.0, l.2)).collect()));
            }
            if button(ui, ic::FOLDER, tr("Buka folder data", "Open the data folder"), bw).clicked() { p::launch_soon(Config::dir().to_string_lossy()) }
            if button(ui, ic::DELETE, tr("Bersihkan", "Clear"), bw).clicked() { shared::get().logs.clear() }
        });
        ui.add_space(8.0);
    });
}

fn about_page(ui: &mut Ui) {
    let c = pal();
    heading(ui, tr("Status", "Status"));
    card(ui, |ui| row(ui, (GREEN, ic::CHECK), tr("Semua fitur terbuka", "Every feature is open"), tr("Tanpa akun, tanpa lisensi, tanpa pelacakan", "No account, no license, no tracking"), "", |ui| { pill(ui, tr("AKTIF", "ON"), theme::hex(0x0E4B38), theme::hex(0x6EE7B7)); }));
    heading(ui, tr("Yang kamu dapat", "What you get"));
    let cols = [
        (tr("Dasar", "Basics"), 0x3B4252, [tr("Notch dengan status PC", "Notch with PC status"), tr("Control Center", "Control Center"), tr("Musik, volume, kecerahan", "Music, volume, brightness"), tr("15 tema, gelap dan terang", "15 themes, dark and light"), tr("Dua bahasa", "Two languages")]),
        (tr("Kerja", "Work"), 0x1D4ED8, [tr("Dock dan Mission Control", "Dock and Mission Control"), tr("Desktop virtual sampai 9", "Up to 9 virtual desktops"), tr("Smart Snap dan gestur", "Smart Snap and gestures"), tr("Pencarian dan App Grid", "Search and App Grid"), tr("Tangkap layar dan baca teks", "Capture and read text")]),
        (tr("Lanjutan", "Advanced"), 0xD97706, [tr("Animasi slide dan genie", "Slide and genie animation"), tr("Aturan per aplikasi", "Rules per app"), tr("Semua pintasan bisa diubah", "Every shortcut can change"), tr("Wallpaper dan transisi", "Wallpapers and transitions"), tr("Penjaga pemulihan", "Recovery guardian")]),
    ];
    card(ui, |ui| {
        ui.add_space(9.0);
        let gap = 9.0;
        let cw = (ui.available_width() - 2.0 * gap) / 3.0;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
        for (i, (t, col, l)) in cols.iter().enumerate() {
            let q = Rect::from_min_size(r.min + vec2(i as f32 * (cw + gap), 0.0), vec2(cw, 130.0));
            ui.painter().rect(q, 10.0, mix(c.card, theme::hex(*col), 0.16), Stroke::new(1.0_f32, mix(c.border, theme::hex(*col), 0.6)), StrokeKind::Inside);
            ui.painter().text(q.min + vec2(12.0, 18.0), Align2::LEFT_CENTER, t, semi(14.0), c.text);
            for (k, s) in l.iter().enumerate() {
                icon(ui.painter(), q.min + vec2(17.0, 42.0 + k as f32 * 17.6), ic::CHECK, 8.5, theme::hex(0x34D399));
                theme::text(ui.painter(), q.min + vec2(28.0, 42.0 + k as f32 * 17.6), Align2::LEFT_CENTER, s, reg(11.0), c.text, cw - 34.0);
            }
        }
        ui.add_space(9.0);
    });
    heading(ui, tr("Kendali dari terminal", "Control from a terminal"));
    card(ui, |ui| {
        for (a, b) in [("lanekit --cmd \"goto 2\"", tr("Pindah ke desktop 2", "Go to desktop 2")), ("lanekit --cmd mission", tr("Buka Mission Control", "Open Mission Control")), ("lanekit --cmd \"set theme frost\"", tr("Ganti setelan", "Change a setting")), ("lanekit --cmd state", tr("Tulis keadaan sekarang ke state.json", "Write the current state to state.json"))] {
            row(ui, (SLATE, ic::TERMINAL), a, b, "", |ui| {
                if button(ui, ic::COPY, "", 30.0).clicked() { p::clipboard_write(&p::Clip::Text(a.into())) }
            });
        }
    });
}

// -------------------------------------------------------------------- tour

fn tour(ctx: &egui::Context, ui: &mut Ui, r: Rect, st: &mut St, i: usize, cfg: &mut Config) {
    let c = pal();
    let steps: [(&str, &str, &str, &str); 5] = [
        (ic::DOCK, tr("Dock ada di bawah layar", "The Dock is at the bottom"), tr("Dock minggir kalau ada jendela di atasnya. Tekan Win sekali, atau arahkan pointer ke tepi bawah, untuk memanggilnya. Taskbar Windows disembunyikan selama LaneKit jalan.", "It steps aside for windows. Tap Win, or point at the bottom edge, to call it. The Windows taskbar is hidden while LaneKit runs."), "Win"),
        (ic::SEARCH, tr("Cari apa saja", "Search anything"), tr("Aplikasi, jendela terbuka, setelan, bahkan hitungan seperti 12*8. Tulis ! untuk perintah dan @ untuk folder.", "Apps, open windows, settings, even sums like 12*8. Type ! for commands and @ for folders."), "Alt+Space"),
        (ic::DESKTOPS, tr("Empat desktop, satu keyboard", "Four desktops, one keyboard"), tr("Alt+A dan Alt+S berpindah desktop. Win+Tab membuka Mission Control, tempat kamu bisa menarik jendela ke desktop lain.", "Alt+A and Alt+S switch desktops. Win+Tab opens Mission Control, where you can drag windows between desktops."), "Win+Tab"),
        (ic::NOTCH, tr("Notch di atas", "The Notch on top"), tr("Klik Notch untuk Wi-Fi, volume, kecerahan, dan musik.", "Click the Notch for Wi-Fi, volume, brightness and music."), "Win+A"),
        (ic::SHIELD, tr("Aman ditutup kapan saja", "Safe to close any time"), tr("Tombol daya di kiri bawah menutup LaneKit dan mengembalikan Windows seperti semula. Kalau LaneKit berhenti mendadak pun, penjaganya yang membereskan.", "The power button at the bottom left closes LaneKit and puts Windows back. If LaneKit ever stops suddenly, its guardian cleans up."), "Win+/"),
    ];
    let bg = ui.touch(r, Id::new("tour-bg"), Sense::click_and_drag());
    let _ = bg;
    ui.painter().rect_filled(r, 14.0, Color32::from_black_alpha(170));
    let q = Rect::from_center_size(r.center(), vec2(430.0, 270.0));
    theme::shadow(ui.painter(), q, 18, 150);
    ui.painter().rect(q, 18.0, c.card, Stroke::new(1.0_f32, c.border), StrokeKind::Inside);
    let (g, t, s, k) = steps[i];
    theme::glyph_tile(ui.painter(), Rect::from_min_size(q.min + vec2(26.0, 26.0), Vec2::splat(46.0)), 0x3BC9FF, 0x2B4BFF, g, 1.0);
    theme::chord(ui.painter(), pos2(q.right() - 26.0, q.top() + 49.0), k, c.dark);
    ui.painter().text(q.min + vec2(26.0, 98.0), Align2::LEFT_CENTER, t, semi(16.0), c.text);
    let gal = ui.painter().layout(s.into(), reg(12.0), c.sub, q.width() - 52.0);
    ui.painter().galley(q.min + vec2(26.0, 118.0), gal, c.sub);
    for d in 0..steps.len() {
        ui.painter().circle_filled(q.left_bottom() + vec2(32.0 + d as f32 * 13.0, -34.0), if d == i { 3.6 } else { 2.8 }, if d == i { c.text } else { c.off });
    }
    let mut u = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(q.left_bottom() + vec2(100.0, -50.0), q.max - vec2(26.0, 18.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let last = i + 1 == steps.len();
    let next = button(&mut u, "", if last { tr("Mulai pakai", "Start") } else { tr("Lanjut", "Next") }, 104.0).clicked() || ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::ArrowRight));
    let own = last && button(&mut u, "", tr("Personalisasi", "Personalise"), 112.0).clicked();
    let skip = !last && button(&mut u, "", tr("Lewati", "Skip"), 74.0).clicked() || ctx.input(|i| i.key_pressed(Key::Escape));
    if skip || own || next && last {
        st.tour = None;
        cfg.onboarded = true;
        if own {
            st.go(GUIDE, cfg);
        }
    } else if next {
        st.tour = Some(i + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_of_the_guide_fits_without_scrolling() {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        for language in ["id", "en"] {
            let mut cfg = Config { language: language.into(), ..Default::default() };
            theme::apply(&ctx, &cfg);
            for step in 0..STEPS.len() {
                let mut st = St::default();
                st.go(GUIDE, &cfg);
                st.guide.as_mut().unwrap().step = step;
                let mut high = 0.0;
                for _ in 0..2 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), SIZE)), ..Default::default() };
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                            ui.set_width(SIZE.x - SIDE - 42.0);
                            let top = ui.cursor().top();
                            guide_page(ctx, ui, &mut st, &mut cfg);
                            high = ui.cursor().top() - top;
                        });
                    });
                }
                // the body of the window, without its lower margin and the bar with the buttons
                assert!(high > 200.0 && high <= SIZE.y - 62.0 - FOOT - 26.0, "{language}, step {}: {high}", step + 1);
            }
            // the narrowest button that carries the name, with its sign
            let name = ctx.fonts(|f| f.layout_no_wrap(tr("Personalisasi", "Personalise").into(), semi(11.0), Color32::WHITE).size().x);
            assert!(name + 20.0 <= 101.6 - 6.0, "{language}: {name}");
        }
    }

    #[test]
    fn the_guide_keeps_its_first_settings_until_it_is_left() {
        let (a, b) = (Config::default(), Config { theme: "frost".into(), ..Default::default() });
        let mut st = St::default();
        st.go(GUIDE, &a);
        st.go(GUIDE, &b);
        assert!(st.guide.as_ref().unwrap().before == a);
        st.go(0, &b);
        assert!(st.guide.is_none());
        st.go(GUIDE, &b);
        assert!(st.guide.as_ref().unwrap().before == b);
    }
}
