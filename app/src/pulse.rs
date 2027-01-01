//! The quiet heartbeat. It watches the pointer and Windows' own change
//! events, and repaints a surface only when what it shows has changed.

use crate::config::Config;
use crate::platform::{self as p, Rect};
use crate::shared::{self, Bar, ClipEntry, ClipItem, Hud, Ov, Stats};
use crate::wm::{self, Action, UiEvent};
use crate::{fx, guard, hotkeys, icons, switch, sys, touchpad};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub static DIRTY: AtomicBool = AtomicBool::new(true);
pub static SYSTEM_CHANGED: AtomicBool = AtomicBool::new(false);
static CTX: OnceLock<egui::Context> = OnceLock::new();
static BELL: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

pub fn wake() {
    *BELL.0.lock().unwrap() = true;
    BELL.1.notify_one();
}
pub fn repaint(id: &str) {
    if let Some(c) = CTX.get() {
        crate::repaint_live(c, crate::vid(id));
    }
}
fn repaint_all() {
    if let Some(c) = CTX.get() {
        for v in crate::surfaces() {
            c.request_repaint_of(v);
        }
    }
}

/// Push settings into the parts that keep their own copy.
pub fn configure(cfg: &Config) {
    wm::set_config(cfg);
    let on = !shared::get().paused; // a game that is running keeps its keys
    hotkeys::apply(&Config { shortcuts_enabled: cfg.shortcuts_enabled && on, alt_drag: cfg.alt_drag && on, ..cfg.clone() });
    crate::motion::configure(cfg);
    if let Some(c) = CTX.get() {
        crate::theme::apply(c, cfg);
    }
    for h in [&fx::OVERLAY, &fx::DOCK, &fx::NOTCH] {
        let h = h.load(Ordering::Relaxed);
        if h != 0 {
            p::capture_exclude(h, !cfg.show_in_capture);
        }
    }
    crate::desk::configure(cfg);
    taskbar(cfg.hide_taskbar && cfg.dock_enabled);
    let c = cfg.clone();
    std::thread::spawn(move || touchpad::apply_takeover(&c));
    std::thread::spawn(crate::live::sync);
    DIRTY.store(true, Ordering::Relaxed);
    wake();
    repaint_root(); // it opens, closes and places the other windows
    repaint_all();
}

/// The taskbar's state before we hid it; None = it is not hidden by us.
static BAR: Mutex<Option<u32>> = Mutex::new(None);
/// Set once we are leaving: from then on nothing may be hidden again.
static LEAVING: AtomicBool = AtomicBool::new(false);

/// Explorer restarted and shows its taskbar again. Under the same lock as the
/// way out, so a quit can never be undone by this.
fn keep_taskbar_hidden() {
    let s = BAR.lock().unwrap();
    if s.is_some() && p::taskbar_visible() {
        p::taskbar_hide();
    }
}

pub fn taskbar(hide: bool) {
    let mut s = BAR.lock().unwrap();
    let hide = hide && !LEAVING.load(Ordering::SeqCst);
    match (hide, *s) {
        (true, None) => {
            // write the way back first, then hide
            let before = p::taskbar_state();
            guard::update(|r| r.taskbar = Some(before));
            p::taskbar_hide();
            *s = Some(before);
        }
        (false, Some(b)) => {
            p::taskbar_show(b);
            guard::update(|r| r.taskbar = None);
            *s = None;
        }
        _ => {}
    }
}

pub fn leaving() -> bool {
    LEAVING.load(Ordering::SeqCst)
}
/// Leave Windows exactly as it was.
pub fn cleanup() {
    LEAVING.store(true, Ordering::SeqCst);
    taskbar(false);
    wm::restore_all();
    crate::pin::release();
    touchpad::restore_windows_gestures();
    crate::living::say(crate::living::find(), crate::living::END);
}

/// `lanekit --cmd "<action> [argument]"`
pub fn command(s: &str) {
    let (name, arg) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
    let n = arg.trim().parse::<usize>().unwrap_or(1);
    let a = match name {
        "goto" => Action::WsGoto(n.max(1) - 1),
        "move" => Action::WsMoveTo(n.max(1) - 1),
        "settings" => {
            if crate::update::just_said() {
                crate::settings::GOTO.store(9, Ordering::SeqCst);
            }
            Action::Settings
        }
        "update" => return crate::update::press(),
        "look" => {
            let arg = arg.to_string();
            std::thread::spawn(move || crate::looks::choose(&arg));
            return;
        }
        "focus-on" => {
            shared::get().begin_focus("", n as u32);
            return repaint(crate::NOTCH_ID);
        }
        "focus" => Action::Focus(arg.trim().parse().unwrap_or(0)),
        "run" => Action::Run,
        "close" => Action::Close(arg.trim().parse().unwrap_or(0)),
        "launch" => {
            let arg = arg.to_string();
            std::thread::spawn(move || p::launch(&arg));
            return;
        }
        "clipboard" => Action::Clipboard,
        "capture" => Action::Capture,
        "zoom" => Action::Zoom,
        "draw" => Action::Draw,
        "dock" => Action::ToggleDock,
        "win" => Action::WinKey,
        "tray" => Action::Tray,
        "escape" => return drop(std::thread::spawn(|| { close_panel(); shared::dismiss(true) })),
        "lose-hook" if std::env::var_os("LANEKIT_FX").is_some() => return hotkeys::lose_hook(),
        "quit" => {
            shared::get().quit = true;
            return repaint_root();
        }
        #[cfg(feature = "audit")]
        "audit" => return crate::audit::write(arg.trim()),
        "state" => {
            let arg = arg.to_string();
            std::thread::spawn(move || write_state(&arg));
            return;
        }
        "set" => {
            // set <field> <json value>
            if let Some((k, v)) = arg.split_once(' ') {
                let mut j = serde_json::to_value(&shared::get().cfg).unwrap();
                j[k] = serde_json::from_str(v).unwrap_or(serde_json::Value::String(v.into()));
                if let Ok(c) = serde_json::from_value::<Config>(j) {
                    shared::apply_soon(c);
                }
            }
            return;
        }
        _ => match hotkeys::DEFAULTS.iter().find(|d| d.id == name) {
            Some(d) => d.action,
            None => return,
        },
    };
    wm::send(a);
}
#[cfg(feature = "audit")]
pub fn ctx() -> Option<egui::Context> {
    CTX.get().cloned()
}
pub fn repaint_root() {
    if let Some(c) = CTX.get() {
        c.request_repaint_of(egui::ViewportId::ROOT);
    }
}

fn write_state(path: &str) {
    // take the other locks first, never while holding the shared one
    let (desk, placed, times) = (wm::desktops(), fx::placed(), fx::TIMES.lock().unwrap().clone());
    let running = crate::tray::known();
    let up = crate::update::view();
    let (cc, page, tab) = (crate::control::spots(), crate::control::page_name(), crate::control::tab_name());
    let player = crate::control::player().map(|v| serde_json::json!([v.name, v.volume, v.muted]));
    let rack = crate::rack::state();
    let pins = crate::pin::state();
    let widgets = crate::desk::state();
    let signs = crate::notch::SIGNS.lock().unwrap().map(|r| [r.l, r.t, r.r, r.b]);
    let v = crate::meter::view();
    let last = |r: &crate::meter::Row| r.back().copied();
    let meter = serde_json::json!({"kind": format!("{:?}", v.kind), "third": last(&v.third), "kept": v.last, "down": last(&v.down), "up": last(&v.up), "cpu": last(&v.cpu), "ram": last(&v.ram), "disk": v.disk, "seconds": v.third.len()});
    let mut icons: Vec<(isize, Rect)> = fx::SLOTS.lock().unwrap().iter().flatten().filter(|s| *s.0 < 0).map(|s| (-s.0, *s.1)).collect();
    icons.sort_by_key(|i| i.0);
    let ask = crate::apps::asking();
    let (peek, badges) = (crate::dock::PEEKS.lock().unwrap().iter().map(|x| serde_json::json!([x.0, x.1.l, x.1.t, x.1.r, x.1.b])).collect::<Vec<_>>(), crate::badge::all());
    let (arrow, dots, raised) = (*crate::tray::ARROW.lock().unwrap(), *crate::tray::DOTS.lock().unwrap(), crate::drops::raised());
    let seats = fx::SLOTS.lock().unwrap().clone().unwrap_or_default();
    let s = shared::get();
    let r = |r: Rect| serde_json::json!([r.l, r.t, r.r, r.b]);
    let icons: Vec<_> = icons.iter().map(|i| r(i.1)).collect();
    let j = serde_json::json!({
        "desktop": desk.0 + 1, "count": desk.1,
        "pins": pins, "widgets": widgets, "look": s.cfg.look, "overlay": s.ov.map(|o| format!("{o:?}")), "placed": placed,
        "dock": {"show": s.dock.show, "by": s.dock.by, "rest": r(s.dock.rest), "live": r(s.dock.live), "hover": s.dock.hover, "icons": icons, "peek": peek, "badges": badges, "carry": crate::drops::carrying(), "raised": raised},
        "notch": {"show": s.notch.show, "rest": r(s.notch.rest), "live": r(s.notch.live), "panel": s.panel, "rack": s.rack.is_some(), "shelf": rack, "signs": signs, "cc": cc, "player": player, "page": page, "tab": tab, "meter": meter, "night": s.night, "hud": s.hud.as_ref().map(|h| format!("{:?}", h.0).split(['(', ' ']).next().unwrap_or("").to_string()), "timer": s.timer.map(|t| t.0.saturating_duration_since(Instant::now()).as_secs()), "focus": s.focus.as_ref().map(|f| serde_json::json!([f.task, f.held, f.rest.is_some()])), "call": s.call.as_ref().map(|c| c.since.elapsed().as_secs()), "awake": s.awake, "mic": s.mic, "outs": s.outs.iter().map(|o| serde_json::json!([o.short(&s.outs), o.on, o.made, o.id])).collect::<Vec<_>>()}, "notes": s.notes.len(), "notes_ok": s.notes_ok, "unseen": s.unseen, "playing": s.media.as_ref().is_some_and(|m| m.playing),
        "settings": s.settings_open, "clips": s.clips.len(), "apps": s.apps.len(), "stats": format!("{:?}", s.stats),
        "windows": s.wins.iter().map(|w| serde_json::json!({"hwnd": w.hwnd, "title": w.title, "desktop": w.desktop + 1, "minimized": w.minimized, "frame": r(w.frame), "icon": seats.get(&w.hwnd).map(|q| r(*q))})).collect::<Vec<_>>(),
        "paints": crate::PAINTS.iter().map(|p| p.load(Ordering::Relaxed)).collect::<Vec<_>>(), "refreshes": REFRESHES.load(Ordering::Relaxed),
        "arrow": r(arrow), "running": running.iter().map(|x| serde_json::json!({"path": x.0, "windows": x.1, "menu": x.2})).collect::<Vec<_>>(), "dots": r(dots), "ask": ask, "sel": s.sel, "query": s.query,
        "update": {"state": up.state, "version": up.version, "percent": up.percent, "error": up.error},
        "fx_ms": times, "keys": switch::diary(),
        "logs": s.logs.iter().rev().take(20).map(|l| format!("{} {}", l.1, l.2)).collect::<Vec<_>>(),
    });
    let path = if path.is_empty() { Config::dir().join("state.json") } else { path.into() };
    let _ = std::fs::write(path, j.to_string());
}

pub fn start(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
    std::thread::Builder::new().name("apps".into()).spawn(|| {
        let a = icons::installed();
        shared::get().apps = std::sync::Arc::new(a);
    }).unwrap();
    std::thread::Builder::new().name("status".into()).spawn(status).unwrap();
    std::thread::Builder::new().name("pulse".into()).spawn(beat).unwrap();
    std::thread::spawn(crate::rack::tidy);
    std::thread::Builder::new().name("ears".into()).spawn(crate::sound::listen).unwrap();
    std::thread::Builder::new().name("calls".into()).spawn(crate::calls::listen).unwrap();
    // so that the first panel has its numbers from the first picture
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(4));
        numbers();
        crate::meter::first();
    });
}

/// Slow facts: once a second or less.
fn status() {
    icons::com();
    let mut prev = (0u64, 0u64, 0u64);
    let mut minute = String::new();
    let mut n = 0u32;
    let mut drawn = Instant::now();
    let mut mail = (None, None::<Instant>);
    let mut online = true;
    let mut awake = false;
    // memory to hand back: after the start, and again after everything that was open
    let mut owed = Some(Instant::now() + Duration::from_secs(4));
    loop {
        let want = shared::get().awake;
        if want != awake {
            awake = want;
            p::stay_awake(awake);
        }
        if n % 4 == 0 {
            online = p::online();
        }
        let (i, k, u) = p::cpu_times();
        let total = (k - prev.1.min(k)) + (u - prev.2.min(u));
        let cpu = if prev.1 != 0 && total > 0 { ((1.0 - (i - prev.0) as f32 / total as f32).clamp(0.0, 1.0) * 100.0).round() as u32 } else { 0 };
        prev = (i, k, u);
        let st = Stats { cpu, ram: p::memory_load(), battery: p::battery(), online };
        crate::meter::tick(st.cpu, st.ram);
        let (panel, music) = {
            let s = shared::get();
            (s.panel, s.cfg.show_music || crate::desk::on(&s.cfg, "song"))
        };
        let media = (music && n % 3 == 0 || panel).then(sys::media);
        if panel {
            crate::calls::ask_voice();
            crate::control::ask_player(media.as_ref().and_then(|m| m.as_ref()).map(|m| m.app_id.as_str()));
        }
        let vol = (panel || n % 10 == 0).then(sys::volume).flatten();
        let now = chrono::Local::now().format("%H:%M").to_string();
        let mut changed = now != minute;
        let mut song = false;
        minute = now;
        {
            let mut s = shared::get();
            // the meters follow every 3 s, and only when they are on screen; every
            // 10 s when nobody has touched the PC for a while
            let pace = Duration::from_millis(if p::untouched() < 15 { 2900 } else { 9900 });
            let meters = s.cfg.show_ram && s.stats.ram != st.ram || s.cfg.show_cpu && s.stats.cpu.abs_diff(st.cpu) >= 3;
            changed |= s.stats.battery != st.battery || s.stats.online != st.online || meters && drawn.elapsed() >= pace;
            changed &= s.notch.show || s.stats.battery != st.battery;
            // the charger came or went
            if let (Some(a), Some(b), true) = (s.stats.battery, st.battery, s.cfg.live_charge) {
                if a.1 != b.1 && n > 2 {
                    s.hud = Some((Hud::Charge(b.0, b.1), Instant::now()));
                    changed = true;
                }
            }
            if changed || !s.notch.show {
                s.stats = st;
            }
            if let Some(m) = media {
                let new = |a: &Option<sys::Media>| a.as_ref().filter(|m| m.playing).map(|m| m.title.clone());
                if s.cfg.show_music && s.cfg.live_song && n > 3 && new(&m).is_some() && new(&m) != s.media.as_ref().map(|m| m.title.clone()) && !s.panel {
                    s.hud = Some((Hud::Song, Instant::now()));
                }
                song = s.media != m;
                changed |= song;
                s.media = m;
            }
            if let Some(v) = vol {
                changed |= panel && s.volume != v;
                s.volume = v;
            }
        }
        if changed {
            drawn = Instant::now();
            repaint(crate::NOTCH_ID);
        }
        if song {
            crate::desk::repaint("song");
        }
        {
            let open = {
                let s = shared::get();
                s.ov.is_some() || s.panel || s.settings_open
            };
            if open || fx::playing() {
                owed = Some(Instant::now());
            } else if owed.is_some_and(|t| Instant::now().saturating_duration_since(t).as_secs() >= 18) {
                owed = None;
                crate::pic::rest(10);
                crate::wallpaper::rest(10);
                crate::wallpaper::drop_thumbs();
                if let Some(c) = CTX.get() {
                    crate::live::forget(c);
                }
                crate::overlay::rest();
                fx::rest();
                // the drawing side frees what is gone with its next picture; then Windows may have the room back
                repaint(crate::OVERLAY_ID);
                std::thread::sleep(Duration::from_millis(400));
                fx::shrink_parked();
                p::give_back();
            }
        }
        if n % 5 == 3 {
            let keep: Vec<String> = {
                let s = shared::get();
                if s.ov.is_some() { vec![] } else { s.wins.iter().map(|w| w.icon.clone()).chain(s.cfg.pinned.iter().map(|p| p.command.clone())).chain(s.notes.iter().map(|n| n.target.clone())).collect() }
            };
            if !keep.is_empty() {
                icons::trim(&keep);
            }
        }
        if n % 15 == 14 {
            let wins = shared::get().wins.clone(); // on its own line: the lock must be free again before the next one is taken
            wm::remember(&wins);
            fx::tidy();
        }
        if shared::get().cfg.notifications {
            // Asking Windows for the list is dear, looking at the date of its file is not.
            let stamp = crate::notify::stamp();
            if stamp != mail.0 || mail.1.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
                mail = (stamp, Some(Instant::now()));
                notes();
            }
        }
        if crate::badge::update() {
            repaint(crate::DOCK_ID);
        }
        let ask = {
            let s = shared::get();
            s.cfg.dock_enabled && s.cfg.show_trash && (n < 2 || s.dock.show && n % 15 == 0)
        };
        if ask {
            let full = p::trash_full();
            if std::mem::replace(&mut shared::get().trash, full) != full {
                repaint(crate::DOCK_ID);
            }
        }
        if let (1, Some(x)) = (n, CTX.get()) {
            crate::theme::warm(x);
        }
        rotate_wallpaper();
        daylight();
        n = n.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(1000));
    }
}

/// Look for new notifications and announce the newest one in the Notch.
fn notes() {
    static TOP: Mutex<Option<std::collections::HashSet<u32>>> = Mutex::new(None);
    let list = crate::notify::read();
    let mut fresh = None;
    {
        let mut s = shared::get();
        s.notes_ok = list.is_some();
        let Some(list) = list else { return };
        let mut known = TOP.lock().unwrap();
        // an empty list at the start counts too, or the first message after it would not be new
        if s.notes == list && known.is_some() {
            return;
        }
        if let Some(k) = known.as_ref() {
            fresh = list.iter().position(|n| !k.contains(&n.id)).map(|i| crate::notify::Note { many: crate::notify::same(&list[i..]), ..list[i].clone() });
            let new = list.iter().filter(|n| !k.contains(&n.id)).count() as u32;
            if let Some(f) = s.focus.as_mut() {
                f.held += new;
                fresh = None;
            }
        }
        *known = Some(list.iter().map(|n| n.id).collect());
        s.unseen = !list.is_empty() && (s.unseen || fresh.is_some()) && !s.panel;
        s.notes = list;
        if s.cfg.notif_quiet {
            fresh = None;
        }
    }
    if let Some(n) = fresh {
        wm::push_ui(UiEvent::Note(n));
    }
    repaint(crate::NOTCH_ID);
}

/// The light of the hour, when nobody is in the middle of something.
fn daylight() {
    let busy = {
        let s = shared::get();
        s.paused || s.panel || s.ov.is_some() || fullscreen(&s, p::primary_monitor().0)
    };
    if !busy && !fx::playing() {
        crate::wallpaper::relight();
        let on_battery = shared::get().stats.battery.is_some_and(|b| !b.1);
        if let Some(c) = CTX.get() {
            crate::pic::relight(c, crate::day::least(on_battery));
        }
    }
}

fn rotate_wallpaper() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let every = match shared::get().cfg.wallpaper_auto_rotate.as_str() {
        "15m" => 900,
        "1h" => 3600,
        _ => return,
    };
    let mut l = LAST.lock().unwrap();
    let t = l.get_or_insert_with(Instant::now);
    let busy = {
        let s = shared::get();
        s.paused || s.ov.is_some() || fullscreen(&s, p::primary_monitor().0) // it waits until the film or the game is over
    };
    if t.elapsed().as_secs() >= every && !busy {
        *t = Instant::now();
        wm::send(Action::WallNext);
    }
}

/// Windows says the clipboard has something new.
pub fn clipboard_changed() {
    static ONE: Mutex<u32> = Mutex::new(0);
    let mut seen = ONE.lock().unwrap(); // one reader at a time, each change once
    let seq = p::clipboard_seq();
    let (on, max) = {
        let s = shared::get();
        (s.cfg.plugin_clipboard, s.cfg.clipboard_max as usize)
    };
    if !on || *seen == seq {
        return;
    }
    *seen = seq;
    if let Some(c) = p::clipboard_read() {
        add_clip(c, max);
    }
}

fn add_clip(c: p::Clip, max: usize) {
    let item = match c {
        p::Clip::Text(t) if t.trim().is_empty() || t.len() > 200_000 => return,
        p::Clip::Text(t) => ClipItem::Text(t),
        p::Clip::Image(i) => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            i.size.hash(&mut h);
            i.pixels.iter().step_by(97).for_each(|p| p.to_array().hash(&mut h));
            let png = std::sync::Arc::new(crate::capture::png(&i));
            ClipItem::Image(fx::shrink(&std::sync::Arc::new(i), 400), png, h.finish())
        }
    };
    let same = |a: &ClipItem| match (a, &item) {
        (ClipItem::Text(x), ClipItem::Text(y)) => x == y,
        (ClipItem::Image(_, _, x), ClipItem::Image(_, _, y)) => x == y,
        _ => false,
    };
    let mut s = shared::get();
    let pinned = s.clips.iter().any(|e| same(&e.item) && e.pinned);
    s.clips.retain(|e| !same(&e.item));
    s.clips.insert(0, ClipEntry { item, at: chrono::Local::now().format("%H:%M").to_string(), pinned });
    while s.clips.len() > max {
        match s.clips.iter().rposition(|e| !e.pinned) {
            Some(i) => { s.clips.remove(i); }
            None => break,
        }
    }
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.l && x < r.r && y >= r.t && y < r.b
}

/// How long the Dock stays once the pointer has left it. The whole delay is for a
/// pointer that slips just off; one that is clearly away does not come right back.
/// `scale` is 1 at 100 %.
fn linger(hide: Duration, live: Rect, (x, y): (i32, i32), scale: f32) -> Duration {
    let (dx, dy) = ((live.l - x).max(x - live.r).max(0), (live.t - y).max(y - live.b).max(0));
    if (dx as f32).hypot(dy as f32) > 120.0 * scale { hide.min(Duration::from_millis(120)) } else { hide }
}

/// When a bar was last wanted and since when it is covered.
#[derive(Default)]
struct Timing {
    left: Option<Instant>,
    covered: Option<Instant>,
    free: Option<Instant>,
}

struct Want<'a> {
    mode: &'a str,
    covered: bool,
    edge: bool,
    forced: bool,
    idle: bool,
}

/// The reveal rules, shared by the Dock and the Notch.
fn decide(b: &Bar, t: &mut Timing, w: &Want, hide: Duration, dwell: Duration) -> bool {
    let near = b.hover || (w.edge && w.mode != "win_key");
    if near {
        t.left = Some(Instant::now());
    }
    if w.forced || near || t.left.is_some_and(|l| b.show && l.elapsed() < hide) {
        return true;
    }
    match w.mode {
        "always" | "always_show" => true,
        "smart_dodge" => {
            let (a, z) = if w.covered { (&mut t.covered, &mut t.free) } else { (&mut t.free, &mut t.covered) };
            *z = None;
            let settled = a.get_or_insert_with(Instant::now).elapsed() >= dwell;
            let want = !w.covered && !w.idle;
            if settled { want } else { b.show && !w.idle }
        }
        _ => false,
    }
}

/// for the tests: how often the list of windows was read anew
static REFRESHES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn beat() {
    let (mut td, mut tn) = (Timing::default(), Timing::default());
    DIRTY.store(true, Ordering::Relaxed);
    let mut last_refresh = Instant::now();
    let mut last_move = Instant::now();
    let mut cursor = (0, 0);
    let mut slow = 0u32;
    let mut baseline = false;
    loop {
        // 40 ms while something happens, slower when the PC is left alone
        let nap = match last_move.elapsed().as_secs() {
            0..3 => 40,
            _ if !baseline => 40,
            3..20 => 90,
            _ => 180,
        };
        let nap = if LATER.lock().unwrap().is_some() { 8 } else { nap };
        {
            let g = BELL.0.lock().unwrap();
            let (mut g, _) = BELL.1.wait_timeout_while(g, Duration::from_millis(nap), |b| !*b).unwrap();
            *g = false;
        }
        events();
        hotkeys::check();
        let c = p::cursor_pos();
        if c != cursor {
            cursor = c;
            last_move = Instant::now();
            if shared::get().dock.hover {
                repaint(crate::DOCK_ID);
            }
        }
        slow += 1;
        let cfg = shared::get().cfg.clone();
        if last_move.elapsed() < Duration::from_millis(200) {
            let w = p::root_at(c.0, c.1);
            let f = p::frame_rect(w);
            if c.0 > f.r - 80 && c.0 <= f.r && c.1 >= f.t && c.1 < f.t + 60 && p::is_app_window(w, false) && p::on_close_button(w, c.0, c.1) {
                fx::watch_x(w, &cfg);
            } else if c.0 > f.r - 420 && c.0 <= f.r && c.1 >= f.t && c.1 < f.t + 90 && p::is_app_window(w, false) {
                if let Some(sure) = p::on_minimize_button(w, c.0, c.1) {
                    fx::watch_min(w, sure, &cfg);
                }
            }
        }
        if SYSTEM_CHANGED.swap(false, Ordering::Relaxed) {
            if let Some(x) = CTX.get() {
                crate::theme::apply(x, &cfg);
            }
            crate::wallpaper::forget();
            repaint_root(); // it places the other windows
            repaint_all();
        }
        if (DIRTY.load(Ordering::Relaxed) && last_refresh.elapsed() > Duration::from_millis(110)) || last_refresh.elapsed() > Duration::from_secs(5) {
            DIRTY.store(false, Ordering::Relaxed);
            last_refresh = Instant::now();
            REFRESHES.fetch_add(1, Ordering::Relaxed);
            let wins = wm::refresh();
            let fg = p::foreground();
            let desk = wm::desktops();
            if !baseline {
                baseline = true;
                shared::log('i', format!("{} window(s) found", wins.len()));
            }
            let changed = {
                let mut s = shared::get();
                let key = |w: &wm::Win| (w.hwnd, w.desktop, w.minimized, w.icon.clone());
                let a: std::collections::BTreeSet<_> = s.wins.iter().map(key).collect();
                let b: std::collections::BTreeSet<_> = wins.iter().map(key).collect();
                let ch = a != b || s.foreground != fg || s.desktops != desk;
                s.wins = wins;
                s.foreground = fg;
                s.desktops = desk;
                ch
            };
            if changed {
                repaint(crate::DOCK_ID);
                repaint(crate::NOTCH_ID);
            }
            // a hidden bar must never stand in the way of the app below it
            {
                let (dock, notch) = { let s = shared::get(); (s.dock.show || s.dock.hover, s.notch.show || s.notch.hover) };
                for (w, used) in [(&fx::DOCK, dock), (&fx::NOTCH, notch)] {
                    let w = w.load(Ordering::Relaxed);
                    if w != 0 && !used {
                        p::click_through(w, true);
                    }
                }
            }
            keep_taskbar_hidden();
            touchpad::keep_taken_over();
            crate::border::update(&cfg);
            crate::pin::check();
            let (wins, cur) = { let s = shared::get(); if s.cfg.widgets.is_empty() { (vec![], 0) } else { (s.wins.clone(), s.desktops.0) } };
            crate::desk::keep(&wins, cur);
        }
        if slow % 25 == 0 && cfg.anticheat_guard {
            let game = p::fullscreen_game();
            let was = std::mem::replace(&mut shared::get().paused, game);
            if was != game {
                hotkeys::apply(&Config { shortcuts_enabled: cfg.shortcuts_enabled && !game, alt_drag: cfg.alt_drag && !game, ..cfg.clone() });
                shared::log('i', if game { crate::theme::tr("game layar penuh, pintasan dijeda", "game in full screen, shortcuts paused") } else { crate::theme::tr("game ditutup, pintasan aktif lagi", "game closed, shortcuts are back") });
            }
        }
        crate::drops::watch(cursor);
        bars(&cfg, cursor, last_move, &mut td, &mut tn);
        let (rest, free) = { let s = shared::get(); (s.notch.rest, !s.covered()) };
        crate::pin::watch(cursor, rest, free);
    }
}

/// The window in front covers the whole monitor `m`: a film or a game. An app that was
/// only made that large keeps its frame, and there the edges still bring the bars out.
pub fn fullscreen(s: &shared::Shared, m: Rect) -> bool {
    s.wins.iter().any(|w| w.hwnd == s.foreground && !w.minimized && w.frame.l <= m.l && w.frame.t <= m.t && w.frame.r >= m.r && w.frame.b >= m.b) && !p::has_frame(s.foreground)
}

fn bars(cfg: &Config, (x, y): (i32, i32), last_move: Instant, td: &mut Timing, tn: &mut Timing) {
    let m = p::primary_monitor().0;
    let hide = Duration::from_millis(cfg.hide_delay_ms as u64);
    let dwell = Duration::from_millis(cfg.smart_dodge_dwell_ms as u64);
    let scale = CTX.get().map_or(1.0, |c| c.pixels_per_point());
    let mut s = shared::get();
    let cur = s.desktops.0;
    let covers = |s: &shared::Shared, r: Rect| s.wins.iter().find(|w| !w.minimized && w.desktop == cur && w.frame.intersects(&r) && !p::unseen(w.hwnd)).map_or(0, |w| w.hwnd);
    // the pointer belongs to whatever covers both
    let free = !s.covered();
    // ---- dock
    let rest = s.dock.rest;
    let edge = free && match cfg.dock_position.as_str() {
        "left" => x <= m.l + 1 && y >= rest.t && y <= rest.b,
        "right" => x >= m.r - 2 && y >= rest.t && y <= rest.b,
        _ => y >= m.b - 2 && x >= rest.l && x <= rest.r,
    };
    // with something in hand nobody has to hit the very edge
    let carry = free && crate::drops::carrying();
    let near = (32.0 * scale) as i32;
    let edge = edge || carry && match cfg.dock_position.as_str() {
        "left" => x <= m.l + near && y >= rest.t && y <= rest.b,
        "right" => x >= m.r - near && y >= rest.t && y <= rest.b,
        _ => y >= m.b - near && x >= rest.l && x <= rest.r,
    };
    let hover = free && s.dock.show && inside(s.dock.live, x, y) || (s.dock.show && edge);
    let timeout = cfg.win_summon_timeout_secs as u64;
    if s.summoned.is_some_and(|t| timeout > 0 && t.elapsed().as_secs() >= timeout && !hover) {
        s.summoned = None;
    }
    let fullscreen = fullscreen(&s, m);
    let mut dock_changed = hover != s.dock.hover;
    s.dock.hover = hover;
    let by = covers(&s, rest);
    let want = Want {
        mode: if fullscreen { "hidden" } else { &cfg.reveal_mode },
        covered: by != 0,
        edge: edge && !fullscreen,
        forced: s.summoned.is_some() || s.ov == Some(Ov::Tray) || carry && edge && !fullscreen,
        idle: cfg.smart_dodge_idle_hide && last_move.elapsed().as_secs() >= 5,
    };
    // an icon that is being dragged may wander further
    let stay = if p::key_down(1) { hide } else { linger(hide, s.dock.live, (x, y), scale) };
    let show = decide(&s.dock, td, &want, stay, dwell);
    dock_changed |= show != s.dock.show;
    if s.dock.show && !show && cfg.reveal_mode == "smart_dodge" {
        // who made it go, for the page of messages
        let who = s.wins.iter().find(|w| w.hwnd == if fullscreen { s.foreground } else { by }).map(|w| w.title.clone());
        s.log('i', format!("Dock: {}", who.as_deref().unwrap_or("-")));
    }
    s.dock.by = by;
    s.dock.show = show;
    // ---- notch
    let nr = s.notch.rest;
    let edge = free && y <= m.t + 1 && x >= nr.l && x <= nr.r;
    let hover = free && s.notch.show && inside(s.notch.live, x, y);
    // ---- the shelf comes down for what is carried towards it, over a window of any size
    let now = crate::rack::Now {
        at: Instant::now(),
        carry,
        ours: crate::ole::ours(),
        // not lower: below begin the address and the bookmarks of a maximized window
        near: y <= m.t + (36.0 * scale) as i32 && (x - (nr.l + nr.r) / 2).abs() <= (260.0 * scale) as i32,
        inside: hover,
        landed: crate::rack::landed(),
    };
    let rack = if cfg.rack && cfg.notch_enabled && free && !s.paused { crate::rack::next(s.rack, now) } else { None };
    let rack_changed = rack.is_some() != s.rack.is_some();
    s.rack = rack;
    if rack_changed && rack.is_some() {
        s.panel = false;
    }
    let mut notch_changed = hover != s.notch.hover;
    s.notch.hover = hover;
    let hud = s.hud.as_ref().is_some_and(|(h, t)| t.elapsed() < h.time() && (h.urgent() || !fullscreen));
    let low = cfg.low_battery_always_show && s.low_battery();
    let want = Want { mode: if fullscreen { "hidden" } else { &cfg.notch_visibility }, covered: covers(&s, nr) != 0, edge, forced: hud || s.panel || s.rack.is_some() || low && !fullscreen, idle: false };
    let show = decide(&s.notch, tn, &want, hide, dwell);
    notch_changed |= show != s.notch.show;
    s.notch.show = show;
    // panel: open on hover when asked to, and then close when the pointer leaves
    let mut panel_changed = rack_changed;
    if cfg.hover_expand && hover && !s.panel && show && s.rack.is_none() && !carry {
        s.panel = true;
        s.panel_at = Instant::now();
        panel_changed = true;
    }
    // opened by a key it stays until the pointer has been there and left
    static BEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let there = s.panel && (inside(s.notch.live, x, y) || BEEN.load(Ordering::Relaxed));
    BEEN.store(there, Ordering::Relaxed);
    if cfg.hover_expand && there && s.panel_at.elapsed() > Duration::from_millis(350) && !inside(s.notch.live, x, y) {
        s.panel = false;
        s.panel_at = Instant::now();
        panel_changed = true;
    }
    hotkeys::watch_panel(s.panel || s.rack.is_some()); // also for those who only set the flag
    if s.hud.as_ref().is_some_and(|(h, t)| t.elapsed() > h.time() && !(hover && matches!(h, Hud::Note(_)))) {
        s.hud = None;
        panel_changed = true;
    }
    let rang = s.timer.is_some_and(|t| t.0 <= Instant::now());
    if rang {
        s.timer = None;
        let say = match s.focus.take() {
            Some(f) if f.held > 0 => format!("{}  ·  {}", crate::theme::tr("Fokus selesai", "Focus is over"), crate::control::held(f.held)),
            Some(_) => crate::theme::tr("Fokus selesai", "Focus is over").into(),
            None => crate::theme::tr("Waktu habis", "Time is up").into(),
        };
        s.hud = Some((Hud::Badge(say), Instant::now() + Duration::from_secs(4)));
        panel_changed = true;
    }
    drop(s);
    if rang {
        p::chime();
    }
    if dock_changed {
        repaint(crate::DOCK_ID);
    }
    if notch_changed || panel_changed {
        repaint(crate::NOTCH_ID);
    }
}

fn close_panel() {
    {
        let mut s = shared::get();
        s.panel = false;
        s.rack = None;
        s.panel_at = Instant::now();
        hotkeys::watch_panel(false);
    }
    repaint(crate::NOTCH_ID);
}

/// Does a press close the panel? Not one on the Notch or what hangs below it, and
/// not one from before the panel was opened: that may be the press that opened it.
fn closes(live: Rect, (x, y): (i32, i32), when: Instant, opened: Instant) -> bool {
    when >= opened && !inside(live, x, y)
}
/// The mouse hook heard a press while the panel was open.
pub fn pressed(at: (i32, i32), when: Instant) {
    let hit = {
        let s = shared::get();
        (s.panel || s.rack.is_some()) && closes(s.notch.live, at, when, if s.panel { s.panel_at } else { when })
    };
    if hit {
        close_panel();
    }
}
/// The keyboard goes to the panel, so that something can be typed there.
pub fn take_keys() {
    let f = front();
    {
        let mut s = shared::get();
        s.before = f;
        s.query.clear();
        s.sel = 0;
    }
    p::activate(fx::NOTCH.load(Ordering::Relaxed));
}
/// And back to the window that had it.
pub fn give_keys() {
    let w = shared::get().before;
    if p::foreground() == fx::NOTCH.load(Ordering::Relaxed) && w != 0 && p::is_window(w) {
        p::activate(w);
    }
}
/// What was copied: in the panel, or in the middle of the screen when there is no Notch.
fn clipboard() {
    let typing = crate::control::typing();
    let (notch, on, ov) = {
        let s = shared::get();
        (s.cfg.notch_enabled && fx::NOTCH.load(Ordering::Relaxed) != 0, s.panel && typing, s.ov.is_some())
    };
    if !notch {
        return open(Ov::Clip);
    }
    if on {
        return close_panel();
    }
    take_keys();
    if ov {
        shared::dismiss(false);
    }
    if !shared::get().panel {
        open_panel();
    }
    crate::control::show_clips();
    repaint(crate::NOTCH_ID);
}
pub fn open_panel() {
    crate::control::fresh();
    {
        let mut s = shared::get();
        s.panel = !s.panel;
        s.rack = None;
        s.unseen = false;
        s.panel_at = Instant::now();
        hotkeys::watch_panel(s.panel);
    }
    repaint(crate::NOTCH_ID); // move first, ask Windows for the numbers after
    std::thread::spawn(numbers);
}
/// What the tiles of the Control Center show.
fn numbers() {
    let (v, b) = (sys::volume(), sys::brightness());
    {
        let mut s = shared::get();
        s.volume = v.unwrap_or(s.volume);
        s.brightness = b;
    }
    repaint(crate::NOTCH_ID);
    let (r, n, w, m) = (sys::radios(), sys::wifi_name(), sys::power_mode(), sys::media());
    crate::control::ask_player(m.as_ref().map(|m| m.app_id.as_str()));
    {
        let mut s = shared::get();
        s.radios = r;
        s.ssid = n;
        s.power = w;
        s.media = m;
    }
    repaint(crate::NOTCH_ID);
}

/// An overlay that was asked for while an effect still had the screen.
static LATER: Mutex<Option<(Ov, Instant)>> = Mutex::new(None);

/// The window Windows would call active if no overlay were there.
fn front() -> isize {
    let fg = crate::native::under(p::foreground());
    let s = shared::get();
    let notch = fx::NOTCH.load(Ordering::Relaxed);
    if fg != 0 && fg != fx::OVERLAY.load(Ordering::Relaxed) && fg != notch {
        fg
    } else if s.ov.is_some() || fg == notch {
        s.before
    } else {
        s.front
    }
}

/// Every window Alt+Tab offers, the latest one first.
fn switch_list() -> Vec<wm::Win> {
    let wins = wm::refresh(); // ask Windows now: the copy we keep may be a moment old
    let cur = wm::desktops().0;
    let mut l: Vec<wm::Win> = wins.iter().filter(|w| w.desktop == cur).cloned().collect();
    let open = {
        let mut s = shared::get();
        s.wins = wins;
        s.settings_open
    };
    // our own Settings window is a window like any other
    let me = if open { p::own_window("LaneKit Settings") } else { 0 };
    if me != 0 {
        let order = p::all_top_windows();
        let at = |h: isize| order.iter().position(|x| *x == h).unwrap_or(usize::MAX);
        let icon = std::env::current_exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let i = l.iter().position(|w| at(w.hwnd) > at(me)).unwrap_or(l.len());
        l.insert(i, wm::Win { hwnd: me, title: p::title(me), exe: "lanekit.exe".into(), icon, desktop: cur, minimized: p::is_minimized(me), frame: p::frame_rect(me) });
    }
    l.sort_by_key(|w| w.minimized); // minimised windows last
    // a window that was just chosen may still be on its way up
    let f = front();
    if let Some(i) = l.iter().position(|w| w.hwnd == f) {
        l[..=i].rotate_right(1);
    }
    l
}

/// Open a full-screen surface.
fn open(o: Ov) {
    if LATER.lock().unwrap().take().is_some_and(|l| l.0 == o) {
        return; // asked twice while waiting: no, then
    }
    let toggle = {
        let s = shared::get();
        matches!((s.ov, o), (Some(a), b) if std::mem::discriminant(&a) == std::mem::discriminant(&b))
    };
    if toggle {
        return shared::dismiss(true);
    }
    if fx::playing() {
        *LATER.lock().unwrap() = Some((o, Instant::now()));
        return;
    }
    let f = front();
    let wins: Vec<isize> = {
        let mut s = shared::get();
        if s.ov.is_none() {
            s.before = f;
        }
        s.wins.iter().map(|w| w.hwnd).collect()
    };
    match o {
        Ov::Mission { .. } => {
            let w = wm::refresh();
            fx::shoot(&wins);
            shared::get().wins = w;
        }
        Ov::Capture | Ov::Draw | Ov::Zoom => {
            let i = p::capture_screen(p::primary_monitor().0);
            shared::get().screen = Some(std::sync::Arc::new(i));
        }
        _ => {}
    }
    crate::overlay::prepare(o);
    shared::get().open(o);
    repaint(crate::OVERLAY_ID);
}

fn events() {
    let due = LATER.lock().unwrap().as_ref().map(|l| l.1.elapsed());
    if let Some(waited) = due.filter(|_| !fx::playing()) {
        let l = LATER.lock().unwrap().take();
        if let (Some((o, _)), true) = (l, waited < Duration::from_secs(2)) {
            open(o);
        }
    }
    for e in wm::take_ui() {
        let hud = |h| {
            shared::get().hud = Some((h, Instant::now()));
            repaint(crate::NOTCH_ID);
        };
        match e {
            UiEvent::Badge(b) => {
                shared::log('i', b.clone());
                hud(Hud::Badge(b));
            }
            UiEvent::Note(b) => hud(Hud::Note(b)),
            UiEvent::Sign(g, t, red) => hud(Hud::Sign(g, t, red)),
            UiEvent::Desktop(i, n) => {
                shared::get().desktops = (i, n);
                shared::log('i', format!("desktop {}", i + 1));
                hud(Hud::Desktop(i, n));
            }
            UiEvent::Volume(v, m) => {
                shared::get().volume = (v, m);
                hud(Hud::Volume(v, m));
            }
            UiEvent::Act(a) => act(a),
        }
    }
}

fn act(a: Action) {
    let grid = shared::get().cfg.overview_style == "grid";
    match a {
        Action::MissionControl => open(Ov::Mission { grid }),
        Action::MissionOpen => {
            let waiting = matches!(LATER.lock().unwrap().as_ref(), Some((Ov::Mission { .. }, _)));
            if shared::get().ov.is_none() && !waiting {
                open(Ov::Mission { grid });
            }
        }
        Action::MissionClose => shared::dismiss(true),
        Action::Search => open(Ov::Search),
        Action::Run => open(Ov::Run),
        Action::AppGrid => open(Ov::Apps),
        Action::Cheat => open(Ov::Cheat),
        Action::Clipboard => clipboard(),
        Action::Capture => open(Ov::Capture),
        Action::Draw => open(Ov::Draw),
        Action::Zoom => open(Ov::Zoom),
        Action::WallPicker => {
            crate::wallpaper::rescan();
            open(Ov::Wall);
        }
        Action::ControlCenter | Action::Notifications => open_panel(),
        Action::Rack => crate::rack::toggle(true),
        Action::Mic => drop(std::thread::spawn(crate::sound::swap_mic)),
        Action::Speaker => drop(std::thread::spawn(crate::sound::swap)),
        Action::Settings => {
            let mut s = shared::get();
            s.settings_open = true;
            s.settings_focus = true;
            drop(s);
            repaint_root();
            repaint(crate::SETTINGS_ID);
        }
        Action::Tray => {
            open(Ov::Tray);
            repaint(crate::DOCK_ID); // the arrow turns
        }
        Action::WinKey => {
            // whatever is open goes first, the way Start does it
            let (open_now, grid) = {
                let mut s = shared::get();
                let busy = s.ov.is_some() || s.panel || s.rack.is_some();
                if busy {
                    s.summoned = None;
                }
                (busy.then_some((s.ov.is_some(), s.panel || s.rack.is_some())), s.cfg.solo_win == "app_grid")
            };
            match open_now {
                Some((ov, panel)) => {
                    *LATER.lock().unwrap() = None;
                    if ov {
                        shared::dismiss(true);
                    }
                    if panel {
                        close_panel();
                    }
                }
                None if LATER.lock().unwrap().take().is_some() => {}
                None => act(if grid { Action::AppGrid } else { Action::ToggleDock }),
            }
        }
        Action::ToggleDock => {
            let mut s = shared::get();
            if s.dock.show && s.summoned.is_some() {
                s.summoned = None;
            } else {
                s.summoned = Some(Instant::now());
            }
        }
        Action::DockItem(i) => crate::dock::activate_nth(i),
        Action::SwitchStep(d) => {
            if shared::get().ov != Some(Ov::Switcher) {
                // another overlay that is open makes way for the list
                *LATER.lock().unwrap() = None;
                let (f, list) = (front(), switch_list());
                if list.is_empty() {
                    return shared::dismiss(true);
                }
                crate::overlay::prepare(Ov::Switcher);
                let mut s = shared::get();
                s.before = f;
                s.open(Ov::Switcher);
                s.sel = if list[0].hwnd == f || d < 0 { 0 } else { list.len() - 1 };
                s.switch = list;
            }
            let mut s = shared::get();
            let n = s.switch.len() as i32;
            s.sel = (s.sel as i32 + d).rem_euclid(n) as usize;
            drop(s);
            repaint(crate::OVERLAY_ID);
        }
        Action::SwitchCommit => {
            let w = {
                let s = shared::get();
                if s.ov != Some(Ov::Switcher) {
                    return;
                }
                s.switch.get(s.sel).map(|w| w.hwnd).filter(|w| p::is_window(*w))
            };
            let Some(w) = w else { return shared::dismiss(true) };
            shared::get().front = w;
            shared::dismiss(false);
            if wm::busy() || p::is_minimized(w) {
                wm::send(Action::Focus(w)); // after the slide, or with the genie
            } else {
                p::activate(w);
            }
        }
        // the focus only has to go back if an overlay had it
        Action::SwitchCancel => {
            if shared::get().ov == Some(Ov::Switcher) {
                shared::dismiss(p::foreground() == fx::OVERLAY.load(Ordering::Relaxed));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_rules() {
        let z = Duration::ZERO;
        let far = Duration::from_secs(60);
        let bar = |show, hover| Bar { show, hover, ..Default::default() };
        let w = |mode, covered, edge, forced| Want { mode, covered, edge, forced, idle: false };
        // smart dodge: free desktop shows it, a window over it hides it, the screen edge brings it back
        assert!(decide(&bar(false, false), &mut Timing::default(), &w("smart_dodge", false, false, false), z, z));
        assert!(!decide(&bar(true, false), &mut Timing::default(), &w("smart_dodge", true, false, false), z, z));
        assert!(decide(&bar(false, false), &mut Timing::default(), &w("smart_dodge", true, true, false), z, z));
        // the dwell time keeps it from flickering
        assert!(decide(&bar(true, false), &mut Timing::default(), &w("smart_dodge", true, false, false), z, far));
        // Win key mode ignores the edge and obeys the key
        assert!(!decide(&bar(false, false), &mut Timing::default(), &w("win_key", false, true, false), z, z));
        assert!(decide(&bar(false, false), &mut Timing::default(), &w("win_key", true, false, true), z, z));
        // edge mode stays hidden until the pointer arrives, then lingers
        assert!(!decide(&bar(false, false), &mut Timing::default(), &w("edge_hover", false, false, false), z, z));
        let mut t = Timing::default();
        assert!(decide(&bar(true, true), &mut t, &w("edge_hover", false, false, false), far, z));
        assert!(decide(&bar(true, false), &mut t, &w("edge_hover", false, false, false), far, z));
    }

    #[test]
    fn a_press_beside_the_panel_closes_it() {
        let live = Rect { l: 600, t: 0, r: 1300, b: 700 };
        let ms = Duration::from_millis;
        let before = Instant::now();
        let opened = before + ms(1);
        assert!(closes(live, (200, 500), opened + ms(1200), opened));
        assert!(closes(live, (200, 500), opened + ms(1), opened)); // right after opening too
        assert!(closes(live, (900, 700), opened + ms(1), opened)); // the first row below it
        assert!(closes(live, (-1500, 300), opened + ms(1), opened)); // a monitor to the left
        assert!(!closes(live, (900, 10), opened + ms(1200), opened)); // the bar
        assert!(!closes(live, (600, 699), opened + ms(1200), opened)); // the last card
        // the press that opened it, wherever it was
        assert!(!closes(live, (200, 500), before, opened));
    }

    #[test]
    fn the_dock_waits_only_for_a_pointer_that_is_near() {
        let ms = Duration::from_millis;
        let live = Rect { l: 500, t: 1000, r: 1400, b: 1080 };
        let at = |x, y, scale| linger(ms(600), live, (x, y), scale);
        assert_eq!(at(900, 1040, 1.0), ms(600)); // on it
        assert_eq!(at(900, 880, 1.0), ms(600)); // just off
        assert_eq!(at(900, 879, 1.0), ms(120));
        assert_eq!(at(1521, 1040, 1.0), ms(120)); // sideways too
        assert_eq!(at(400, 900, 1.0), ms(120)); // and across the corner
        assert_eq!(at(900, 830, 1.5), ms(600)); // 170 px are near at 150 %
        assert_eq!(at(900, 819, 1.5), ms(120));
        // a shorter delay of the user's own is kept
        assert_eq!(linger(ms(50), live, (900, 100), 1.0), ms(50));
    }
}
