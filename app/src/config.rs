//! All settings. Defaults match the original's own config template
//! (reference/original/general.toml). Saved as JSON in %APPDATA%\LaneKit\config.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PinnedApp {
    pub name: String,
    /// Program path, shell:AppsFolder id, or a token: @browser @files @terminal @settings
    pub command: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Launcher {
    pub name: String,
    pub key: String,
    pub command: String,
}

/// What happens to a window of `exe` when it opens.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub exe: String,
    /// maximized | left | right | top_left | top_right | bottom_left | bottom_right | center
    pub placement: String,
    /// 0 = stay on the current desktop, 1..9 = move there
    pub desktop: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Remap {
    pub from: String,
    /// "" or "disabled" switches the key off
    pub to: String,
}

macro_rules! config {
    ($($name:ident : $ty:ty = $def:expr;)*) => {
        #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
        #[serde(default)]
        pub struct Config { $(pub $name: $ty,)* }
        impl Default for Config { fn default() -> Self { Self { $($name: $def,)* } } }
    };
}

fn pin(n: &str, c: &str) -> PinnedApp {
    PinnedApp { name: n.into(), command: c.into() }
}
fn launcher(n: &str, k: &str, c: &str) -> Launcher {
    Launcher { name: n.into(), key: k.into(), command: c.into() }
}

config! {
    // pictures in Search and the Notch, see pic.rs
    search_pic: crate::pic::Pic = crate::pic::Pic::search();
    notch_pic: crate::pic::Pic = crate::pic::Pic::notch();

    language: String = "id".into();                 // id | en
    onboarded: bool = false;

    // theme
    theme: String = "pure".into();                  // see theme::PRESETS
    color_mode: String = "auto".into();             // auto | dark | light
    accent_source: String = "system".into();        // system | theme | custom
    custom_accent_hex: String = "#0A84FF".into();
    corner_style: String = "rounded".into();        // pill | rounded | square
    motion_speed: String = "balanced".into();       // snappy | balanced | relaxed
    animations: String = "auto".into();             // auto = follow Windows | on | off
    icon_style: String = "solid".into();            // solid | glass | flat
    notch_backdrop: String = "solid".into();        // solid | wallpaper | frosted

    // notch
    notch_enabled: bool = true;
    notch_visibility: String = "smart_dodge".into(); // always_show | smart_dodge | hidden
    notch_position: String = "top_center".into();
    notch_layout: String = "compact_notch".into();   // compact_notch | full_width_bar
    low_battery_always_show: bool = true;
    low_battery_threshold: u32 = 30;
    show_battery: bool = true;
    show_network: bool = true;
    show_clock: bool = true;
    show_cpu: bool = true;
    show_ram: bool = true;
    show_music: bool = true;
    notch_size: String = "fit".into();              // fit = as wide as what is in it | wide
    notch_shape: String = "notch".into();           // notch = grows out of the edge | island = floats below it
    notch_left: Vec<String> = vec!["clock".into()];
    notch_right: Vec<String> = ["network", "cpu", "ram", "battery"].map(String::from).to_vec();
    clock_style: String = "auto".into();            // auto | 24 | 12
    clock_date: bool = true;
    notch_scroll: String = "volume".into();         // volume | desktop | off
    live_song: bool = true;                         // a new song shows its cover for a moment
    live_charge: bool = true;                       // so does the charger
    hover_expand: bool = false;
    rack: bool = true;
    // the two speakers one click goes between; empty = the first two real ones
    speakers: Vec<String> = vec![];
    notifications: bool = true;
    // the eight quick buttons of the panel, in order
    quick_buttons: Vec<String> = crate::control::QUICK.map(String::from).to_vec();
    notif_quiet: bool = false;                      // no notices in the Notch; the list keeps filling

    // dock
    dock_enabled: bool = true;
    hide_taskbar: bool = true;
    dock_position: String = "bottom".into();        // bottom | left | right
    reveal_mode: String = "smart_dodge".into();     // smart_dodge | win_key | edge_hover | always
    smart_dodge_dwell_ms: u32 = 180;
    hide_delay_ms: u32 = 600;
    win_summon_timeout_secs: u32 = 8;               // 0 = manual
    smart_dodge_idle_hide: bool = false;
    generic_icons: bool = true;
    icon_size: u32 = 40;
    magnification: bool = true;
    magnified_size: u32 = 64;
    show_indicators: bool = true;
    show_trash: bool = true;
    dock_previews: bool = true;                     // the windows of an app above its icon
    dock_badges: bool = true;                       // how many notifications an app has
    show_running: bool = true;                      // the arrow with everything that runs
    pinned: Vec<PinnedApp> = vec![pin("Files", "@files"), pin("Browser", "@browser"), pin("Terminal", "@terminal")];

    // workspace
    initial_count: u32 = 4;
    remember_focus: bool = true;
    wrap_around: bool = false;
    show_badge: bool = true;
    shortcut_instant_switch: bool = false;
    mission_all_desktops: bool = false;
    transition: String = "slide".into();            // none | slide
    overview_style: String = "spaces".into();       // spaces | grid
    dock_all_desktops: bool = false;
    dock_bring: bool = false;                       // Dock click pulls a window here instead of going there
    ignored_apps: Vec<String> = vec![];

    // window
    smart_snap: bool = true;
    snap_layout_mode: String = "full".into();       // full | quadrants_only | halves_only
    snap_down_action: String = "center_float".into(); // center_float | center_then_minimize | minimize
    snap_center_size: String = "medium".into();
    snap_gap_px: u32 = 8;
    fullscreen_padding: bool = true;
    padding_top_px: u32 = 36;
    padding_bottom_px: u32 = 8;
    padding_left_px: u32 = 8;
    padding_right_px: u32 = 8;
    app_animation: String = "genie".into();         // instant | genie | fluid
    focus_border: bool = false;
    alt_drag: bool = true;
    default_placement: String = "default".into();   // default | remember | maximized | center
    rules: Vec<Rule> = vec![];

    // touchpad
    touchpad_enabled: bool = true;
    three_finger_horizontal: String = "alt_tab".into();
    four_finger_horizontal: String = "desktop_switch".into();
    natural_desktop_swipe: bool = true;
    vertical_mission_control: bool = true;
    auto_takeover_windows_gestures: bool = true;
    three_finger_down: String = "show_desktop".into();
    four_finger_down: String = "app_grid".into();

    // shortcuts
    shortcuts_enabled: bool = true;
    solo_win: String = "dock".into();               // dock | app_grid | windows
    volume_hud: bool = true;
    block_taskbar_keys: bool = true;                // Win+T, Win+B
    win_number: String = "off".into();              // dock | off | windows
    block_win_m: bool = true;
    block_win_z: bool = true;
    intercept_win_q: bool = true;
    intercept_win_s: bool = true;
    intercept_win_r: bool = true;
    intercept_win_a: bool = true;
    intercept_win_i: bool = true;
    intercept_win_n: bool = true;
    intercept_capture: bool = true;                 // Win+Shift+S
    keys: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new(); // overrides of hotkeys::DEFAULTS
    launchers: Vec<Launcher> = vec![launcher("Terminal", "Alt+Enter", "@terminal"), launcher("Files", "Alt+Ctrl+F", "@files"), launcher("Browser", "Alt+Ctrl+E", "@browser")];
    aliases: Vec<(String, String)> = [("calc", "Calculator"), ("tg", "Telegram"), ("vsc", "Visual Studio Code"), ("wa", "WhatsApp"), ("wt", "Terminal")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();

    // wallpaper
    wallpaper_enabled: bool = true;
    wallpaper_transition: String = "grow".into();   // grow | fade | slices | random
    wallpaper_picker: String = "carousel".into();   // carousel | slices | grid | hex
    wallpaper_folder: String = String::new();
    wallpaper_auto_rotate: String = "off".into();   // off | 15m | 1h | workspace
    current_wallpaper: String = String::new();
    live_video: String = String::new();             // a film of your own behind the icons
    live_effect: String = "none".into();            // what falls over the wallpaper, see live::EFFECTS
    live_amount: u32 = 50;                          // percent
    live_speed: u32 = 100;                          // percent
    live_wind: u32 = 30;                            // percent
    live_left: bool = false;                        // the wind blows to the left
    live_dim: u32 = 0;                              // percent of darkness over the wallpaper
    live_fps: u32 = 60;                             // 30 | 60
    live_rate: u32 = 100;                           // speed of the film, percent
    live_volume: u32 = 0;                           // sound of the film, percent
    live_battery: bool = true;                      // stand still on battery
    wallpaper_daylight: bool = true;                // painted landscapes follow the real hour
    sun_city: String = String::new();               // a name from day::CITIES; empty = from the country and time zone
    daylight_shell: bool = true;                    // the Dock and the Notch catch that light

    // looks, and what lies on the desktop
    look: String = String::new();                   // see looks::ALL; empty = none
    look_before: Option<crate::looks::Before> = None; // how it was before the first one
    widgets: Vec<String> = vec![];                  // those that are shown, see desk::ALL
    widget_places: std::collections::BTreeMap<String, [i32; 2]> = std::collections::BTreeMap::new(); // in points, from the corner of the screen
    count_name: String = String::new();             // the countdown; empty = the next new year
    count_from: String = String::new();             // 2027-01-30
    count_to: String = String::new();
    photo: String = String::new();                  // empty = a painting

    // around the day
    lyrics: bool = false;                           // asks lrclib.net for the words of each song
    focus_minutes: u32 = 25;
    call_card: bool = true;                         // Discord in a call

    // plugins
    plugin_clipboard: bool = true;
    clipboard_max: u32 = 50;
    plugin_zoom: bool = false;
    plugin_remap: bool = false;
    remaps: Vec<Remap> = vec![];

    // system
    show_in_capture: bool = true;
    anticheat_guard: bool = true;
    update_check: bool = true;                      // say so when a new version is out
    update_auto: bool = false;                      // install it when nobody is at the PC
}

impl Config {
    pub fn dir() -> PathBuf {
        let base = std::env::var_os("LANEKIT_HOME").or_else(|| std::env::var_os("APPDATA")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("LaneKit")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::dir().join("config.json")).ok().and_then(|s| serde_json::from_str::<Self>(&s).ok()).map(|mut c| {
            // the picture nobody chose becomes the new one that nobody chose
            if c.notch_pic == (crate::pic::Pic { layout: "cover".into(), ..Default::default() }).with(0) {
                c.notch_pic = crate::pic::Pic::notch();
            }
            c
        }).unwrap_or_else(|| {
            // the first start speaks the language of Windows
            Self { language: if crate::platform::speaks_indonesian() { "id" } else { "en" }.into(), ..Self::default() }
        })
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(Self::dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            // write-then-rename, so a crash mid-write never leaves half a config
            let tmp = Self::dir().join("config.json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, Self::dir().join("config.json"));
            }
        }
    }

    /// Does the Win key on its own open something of ours?
    pub fn takes_win(&self) -> bool {
        self.solo_win == "app_grid" || self.solo_win == "dock" && self.dock_enabled
    }

    /// Center-float size as a fraction of the work area.
    pub fn center_fraction(&self) -> f32 {
        match self.snap_center_size.as_str() {
            "compact" => 0.62,
            "large" => 0.84,
            _ => 0.72,
        }
    }

    /// Multiplier on every animation length.
    pub fn motion(&self) -> f32 {
        match self.motion_speed.as_str() {
            "snappy" => 0.7,
            "relaxed" => 1.45,
            _ => 1.0,
        }
    }
}

pub fn parse_hex(s: &str) -> Option<egui::Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
