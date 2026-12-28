//! The Dock. Sizes and the magnification curve were measured from the
//! original's clips (see MECHANICS.md).

use crate::config::{Config, PinnedApp};
use crate::platform::{self as p};
use crate::shared;
use crate::motion::{self, Feel, Spring};
use crate::theme::{self, alpha, ic, pal, semi, tr};
use crate::wm::{self, Action, Win};
use crate::{fx, overlay};
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// Space between icon slots, relative to the icon size (55.5 / 40 in the clips).
const PITCH: f32 = 1.3875;
const EDGE: f32 = 9.0;
const RADIUS: f32 = 20.0;
const LABEL: f32 = 44.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Launcher,
    Pin(PinnedApp),
    Run,
    /// the arrow: what is running
    Tray,
    Settings,
    Trash,
}
#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub icon: String,
    pub wins: Vec<Win>,
    /// draw a divider before this item
    pub split: bool,
}

/// Bell-shaped falloff: full size under the pointer, nothing one icon away.
/// `d` is the distance in icon pitches.
pub fn zoom(d: f32) -> f32 {
    const R: f32 = 0.93;
    if d >= R { 0.0 } else { 1.0 - (d / R).powi(2) }
}

/// Height of a hopping icon `t` seconds after the click, as a share of the first
/// hop. `seen` is when the app showed itself: that hop is finished and no other
/// begins. None once it is over.
fn hop(t: f64, seen: Option<f64>) -> Option<f32> {
    let mut from = 0.0;
    for (len, top) in [(0.40, 1.0), (0.36, 0.5), (0.32, 0.22)] {
        if seen.is_some_and(|s| s <= from) {
            return None;
        }
        if t < from + len {
            let q = ((t - from) / len) as f32;
            return Some(4.0 * q * (1.0 - q) * top);
        }
        from += len;
    }
    None
}

/// Tiles for well-known kinds of apps, so the Dock has one look.
/// LaneKit's own picture for the common kinds of app.
pub fn generic(key: &str) -> Option<&'static str> {
    let k = key.rsplit('\\').next().unwrap_or(key).to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| k.contains(x));
    Some(match k.as_str() {
        "@files" | "@berkas" | "explorer.exe" | "microsoft.windows.explorer" => "berkas",
        "@browser" => "peramban",
        "@terminal" | "cmd.exe" | "powershell.exe" | "pwsh.exe" => "terminal",
        "@settings" | "systemsettings.exe" => "setelan",
        _ if has(&["windowsterminal"]) => "terminal",
        _ if has(&["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"]) => "peramban",
        _ => return None,
    })
}

/// Does window `w` belong to the pinned app `cmd`?
pub fn owns(cmd: &str, w: &Win) -> bool {
    let exe = w.exe.as_str();
    match cmd {
        "@files" => exe == "explorer.exe",
        "@browser" => ["msedge.exe", "chrome.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe"].contains(&exe),
        "@terminal" => ["windowsterminal.exe", "cmd.exe", "powershell.exe", "pwsh.exe"].contains(&exe),
        _ if cmd.starts_with("shell:") => w.icon.eq_ignore_ascii_case(cmd) || crate::icons::window_app_id(w.hwnd).is_some_and(|i| cmd.ends_with(&i)),
        _ => cmd.rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case(exe)),
    }
}

pub fn items(cfg: &Config, wins: &[Win], cur: usize) -> Vec<Item> {
    let mut left: Vec<Win> = wins.iter().filter(|w| cfg.dock_all_desktops || w.desktop == cur).cloned().collect();
    left.sort_by_key(|w| w.hwnd); // stable places: focus changes never shuffle icons
    let mut out = vec![Item { kind: Kind::Launcher, name: tr("Semua aplikasi", "All apps").into(), icon: String::new(), wins: vec![], split: false }];
    for (i, a) in cfg.pinned.iter().enumerate() {
        let mine: Vec<Win> = left.iter().filter(|w| owns(&a.command, w)).cloned().collect();
        left.retain(|w| !mine.iter().any(|m| m.hwnd == w.hwnd));
        out.push(Item { kind: Kind::Pin(a.clone()), name: a.name.clone(), icon: a.command.clone(), wins: mine, split: i == 0 });
    }
    let mut groups: Vec<Item> = vec![];
    for w in left {
        match groups.iter_mut().find(|g| g.icon == w.icon) {
            Some(g) => g.wins.push(w),
            None => {
                let name = w.exe.trim_end_matches(".exe").to_string();
                groups.push(Item { kind: Kind::Run, name, icon: w.icon.clone(), wins: vec![w], split: groups.is_empty() });
            }
        }
    }
    for g in &mut groups {
        if let [w] = g.wins.as_slice() {
            g.name = w.title.clone();
        }
    }
    out.extend(groups);
    if cfg.show_running {
        out.push(Item { kind: Kind::Tray, name: tr("Yang sedang berjalan", "What is running").into(), icon: String::new(), wins: vec![], split: true });
    }
    out.push(Item { kind: Kind::Settings, name: tr("Pengaturan LaneKit", "LaneKit settings").into(), icon: "@settings".into(), wins: vec![], split: !cfg.show_running });
    if cfg.show_trash {
        out.push(Item { kind: Kind::Trash, name: tr("Tempat sampah", "Recycle Bin").into(), icon: String::new(), wins: vec![], split: false });
    }
    out
}

fn click(i: &Item) {
    match &i.kind {
        Kind::Launcher => wm::send(Action::AppGrid),
        Kind::Tray => wm::send(Action::Tray),
        Kind::Settings => wm::send(Action::Settings),
        Kind::Trash => { p::launch_with("shell:RecycleBinFolder", ""); }
        Kind::Pin(a) if i.wins.is_empty() => {
            let c = a.command.clone();
            std::thread::spawn(move || {
                if !p::launch_with(&c, "") {
                    wm::push_ui(wm::UiEvent::Badge(tr("Tidak bisa dibuka", "Could not open").into()));
                }
            });
        }
        _ => {
            // several windows: go through them one by one
            let fg = shared::get().foreground;
            let w = match i.wins.iter().position(|w| w.hwnd == fg) {
                Some(k) if i.wins.len() > 1 => i.wins[(k + 1) % i.wins.len()].hwnd,
                Some(k) => i.wins[k].hwnd,
                None => i.wins[0].hwnd,
            };
            wm::send(Action::DockClick(w));
        }
    }
}

/// Win+1…9
pub fn activate_nth(n: usize) {
    let l = {
        let s = shared::get();
        items(&s.cfg, &s.wins, s.desktops.0)
    };
    if let Some(i) = l.iter().filter(|i| !matches!(i.kind, Kind::Launcher | Kind::Tray)).nth(n) {
        click(i);
    }
}

/// Size of the Dock's window in points.
pub fn window_size(cfg: &Config, screen: Vec2) -> Vec2 {
    let depth = cfg.magnified_size.max(cfg.icon_size) as f32 + 2.0 * EDGE + 14.0 + LABEL;
    if cfg.dock_position == "bottom" { vec2(screen.x, depth) } else { vec2(depth + 180.0, screen.y) }
}

/// An app that was clicked and has not shown itself yet.
#[derive(Clone)]
struct Launch {
    at: f64,
    /// the windows there were, and the one in front
    wins: Vec<isize>,
    front: isize,
    /// when something new came, in seconds after `at`
    seen: Option<f64>,
}

#[derive(Clone, Default)]
struct Anim {
    shown: Spring,
    last: f64,
    mag: Spring,
    /// the arrow: 0 points up, 1 points down
    turn: Spring,
    /// the pointer at the last picture
    at: (i32, i32),
    pass: Option<bool>,
    menu: Option<usize>,
    /// apps being opened, by icon
    bounce: HashMap<String, Launch>,
    drag: Option<usize>,
}
static AN: Mutex<Option<Anim>> = Mutex::new(None);

/// `demo` puts the pointer over an icon and skips everything that touches the desktop.
pub fn paint(ctx: &egui::Context, demo: Option<f32>) {
    let live = demo.is_none();
    let (cfg, wins, cur, fg, show, full, running) = {
        let s = shared::get();
        (s.cfg.clone(), s.wins.clone(), s.desktops.0, s.foreground, s.dock.show, s.trash, s.ov == Some(shared::Ov::Tray))
    };
    let mut guard = AN.lock().unwrap();
    let an = guard.get_or_insert_with(Anim::default);
    let list = items(&cfg, &wins, cur);
    let c = pal();
    let scr = ctx.screen_rect();
    let side = cfg.dock_position != "bottom";
    let right = cfg.dock_position == "right";
    let size = cfg.icon_size as f32;
    let max = if cfg.magnification { (cfg.magnified_size as f32).max(size) } else { size };
    let pitch = size * PITCH;
    let pad = size * 0.275;
    let height = size + 21.0;
    // ---- motion
    let now = ctx.input(|i| i.time);
    let dt = motion::step(&mut an.last, now);
    let show = show || demo.is_some();
    let up = show as u8 as f32;
    if live {
        // a small push at the start, so it answers at once; a small bounce on
        // the way in, none on the way out
        if show && an.shown == Spring::at(0.0) {
            an.shown.v = 3.0;
        }
        if show { an.shown.hop(up, dt) } else { an.shown.go(up, Feel::Normal, dt) }
    } else {
        an.shown = Spring::at(motion::filmed());
    }
    let turned = running as u8 as f32;
    if live { an.turn.go(turned, Feel::Normal, dt) } else { an.turn = Spring::at(turned * motion::enter()) }
    let out = an.shown.x;
    // ---- layout along the Dock
    let len = if side { scr.height() } else { scr.width() };
    let split = size * 0.36;
    let total = |extra: f32| 2.0 * pad + list.len() as f32 * pitch - (pitch - size) + list.iter().filter(|i| i.split).count() as f32 * split + extra;
    let base_len = total(0.0);
    let start = (len - base_len) / 2.0 + pad;
    let mut centers = vec![];
    let mut x = start;
    for i in &list {
        if i.split {
            x += split;
        }
        centers.push(x + size / 2.0);
        x += pitch;
    }
    // asked from Windows: a click-through window gets no pointer events
    let ptr = live.then(|| {
        let (x, y) = p::cursor_pos();
        let o = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
        pos2(x as f32, y as f32) / ctx.pixels_per_point() - o
    });
    let depth_of = |q: egui::Pos2| if !side { scr.bottom() - q.y } else if right { scr.right() - q.x } else { q.x - scr.left() };
    let along = demo.map(|k| centers[0] + k * pitch).or(ptr.map(|q| if side { q.y } else { q.x }));
    let near = demo.is_some() || out > 0.6 && ptr.is_some_and(|q| depth_of(q) < height + EDGE + (max - size)) && along.is_some_and(|a| a > start - pad && a < start - pad + base_len);
    let menu_open = an.menu.is_some();
    let goal = if near && !menu_open && cfg.magnification { 1.0 } else { 0.0 };
    if live {
        an.mag.go(goal, Feel::Quick, dt);
    } else {
        an.mag = Spring::at(goal);
    }
    let sizes: Vec<f32> = centers.iter().map(|k| size + (max - size) * along.map(|a| zoom((a - k).abs() / pitch)).unwrap_or(0.0) * an.mag.x).collect();
    // neighbours make room on both sides, so the icon under the pointer stays put
    let grow: f32 = sizes.iter().map(|s| s - size).sum();
    let pivot = along.map(|a| centers.iter().zip(&sizes).map(|(k, s)| (s - size) * ((a - k) / pitch + 0.5).clamp(0.0, 1.0)).sum::<f32>()).unwrap_or(0.0);
    let mut pos = vec![];
    let mut acc = -pivot;
    for (k, s) in centers.iter().zip(&sizes) {
        pos.push(k + acc + (s - size) / 2.0);
        acc += s - size;
    }
    let hide = (1.0 - out) * (height + EDGE + 6.0);
    // a rectangle from (along, away from the edge)
    let rect = |a: f32, l: f32, d: f32, t: f32| {
        let d = d - hide;
        if !side { Rect::from_min_size(pos2(scr.left() + a, scr.bottom() - d - t), vec2(l, t)) } else if right { Rect::from_min_size(pos2(scr.right() - d - t, scr.top() + a), vec2(t, l)) } else { Rect::from_min_size(pos2(scr.left() + d, scr.top() + a), vec2(t, l)) }
    };
    let bar = rect(start - pad - pivot, base_len + grow, EDGE, height);
    let radius = match cfg.corner_style.as_str() { "pill" => height / 2.0, "square" => 6.0, _ => RADIUS };
    let mut slots = HashMap::new();
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
        let pa = ui.painter().clone();
        if out <= 0.001 {
            return;
        }
        theme::panel(&pa, bar, radius as u8, alpha(c.shell, 0.97), if c.dark { Color32::from_white_alpha(34) } else { c.border });
        let mut hovered = None;
        for (i, it) in list.iter().enumerate() {
            let s = sizes[i];
            let tile = s * 0.9;
            let mut lift = 0.0;
            if let Some(l) = an.bounce.get_mut(&it.icon) {
                let t = now - l.at;
                // any new window counts: many apps show one that belongs to another exe
                if l.seen.is_none() {
                    let f = p::foreground(); // 0 while Windows changes from one to the next
                    if f != 0 && f != l.front || wins.iter().any(|w| !l.wins.contains(&w.hwnd)) {
                        l.seen = Some(t);
                    }
                }
                match hop(t, l.seen).filter(|_| motion::small()) {
                    Some(h) => {
                        lift = h * size * 0.34;
                        ctx.request_repaint();
                    }
                    None => { an.bounce.remove(&it.icon); }
                }
            }
            if it.split {
                let q = pos[i] - s / 2.0 - (pitch - size) / 2.0 - split / 2.0;
                pa.rect_filled(rect(q, 1.0, EDGE + height * 0.24, height * 0.52), 0.0, alpha(c.text, 0.17));
            }
            // icons stand on one line and grow away from the edge
            let r = rect(pos[i] - tile / 2.0, tile, EDGE + (height - size * 0.9) / 2.0 + 1.0 + lift, tile);
            let slot = rect(pos[i] - s / 2.0 - (pitch - size) / 2.0, s + pitch - size, EDGE, height.max(s + 10.0));
            let dim = if an.drag == Some(i) { 0.35 } else { 1.0 };
            match &it.kind {
                Kind::Launcher => {
                    theme::art(&pa, r, "aplikasi", 1.0);
                }
                Kind::Trash => theme::art(&pa, r, if full { "sampah_isi" } else { "sampah" }, 1.0),
                Kind::Settings => theme::art(&pa, r, "setelan", 1.0),
                Kind::Tray => arrow(&pa, r, an.turn.x, match cfg.dock_position.as_str() { "left" => vec2(1.0, 0.0), "right" => vec2(-1.0, 0.0), _ => vec2(0.0, -1.0) }),
                _ => match generic(&it.icon).filter(|_| cfg.generic_icons || it.icon.starts_with('@')) {
                    Some(art) => theme::art(&pa, r, art, dim),
                    None => overlay::win_icon(ctx, &pa, r, &it.icon, &it.name, dim),
                },
            }
            if cfg.show_indicators && !it.wins.is_empty() {
                let here = it.wins.iter().any(|w| w.desktop == cur);
                let mini = it.wins.iter().filter(|w| !here || w.desktop == cur).all(|w| w.minimized);
                let col = match (here, mini) { (true, false) => theme::GREEN, (true, true) => theme::hex(0xFFD60A), (false, false) => theme::hex(0x4DA3FF), (false, true) => theme::hex(0xA78BFA) };
                let n = it.wins.len().min(3);
                for k in 0..n {
                    let o = (k as f32 - (n - 1) as f32 / 2.0) * 6.0;
                    let q = rect(pos[i] + o - 2.0, 4.0, EDGE + 3.5, 4.0);
                    let active = it.wins.iter().any(|w| w.hwnd == fg);
                    pa.circle_filled(q.center(), if active { 2.4 } else { 1.9 }, col);
                }
            }
            let ppp = ctx.pixels_per_point();
            let o = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
            let rest = rect(centers[i] - size * 0.45, size * 0.9, EDGE + 11.0 + hide, size * 0.9).translate(o);
            let at = p::Rect { l: (rest.left() * ppp) as i32, t: (rest.top() * ppp) as i32, r: (rest.right() * ppp) as i32, b: (rest.bottom() * ppp) as i32 };
            if live && it.kind == Kind::Tray {
                *crate::tray::ARROW.lock().unwrap() = at;
            }
            slots.insert(-1 - i as isize, at); // by place, for `--cmd state`
            for w in &it.wins {
                slots.insert(w.hwnd, at);
            }
            if demo.is_some_and(|k| k.round() as usize == i) {
                hovered = Some((i, r));
            }
            if !live {
                continue;
            }
            let res = ui.interact(slot, Id::new(("dock", i)), Sense::click_and_drag());
            if res.contains_pointer() {
                hovered = Some((i, r));
            }
            if res.clicked() {
                an.menu = None;
                if it.wins.is_empty() && matches!(it.kind, Kind::Pin(_)) {
                    // a second click does not start it anew: the icon would jump
                    an.bounce.entry(it.icon.clone()).or_insert_with(|| Launch { at: now, wins: wins.iter().map(|w| w.hwnd).collect(), front: p::foreground(), seen: None });
                }
                click(it);
            }
            if res.middle_clicked() {
                if let Kind::Pin(a) = &it.kind {
                    p::launch_with(&a.command, "");
                }
            }
            if res.secondary_clicked() && !matches!(it.kind, Kind::Launcher | Kind::Settings | Kind::Tray) {
                an.menu = Some(i);
            }
            // drag a pinned icon to a new place
            if res.drag_started() && matches!(it.kind, Kind::Pin(_)) {
                an.drag = Some(i);
            }
        }
        if let (Some(from), Some(a)) = (an.drag, along) {
            let pins = cfg.pinned.len();
            let to = centers.iter().enumerate().skip(1).take(pins).min_by(|x, y| (x.1 - a).abs().total_cmp(&(y.1 - a).abs())).map(|x| x.0).unwrap_or(from);
            let q = rect(pos[to] + if to > from { sizes[to] / 2.0 + 4.0 } else { -sizes[to] / 2.0 - 6.0 }, 2.5, EDGE + 10.0, height - 20.0);
            if to != from {
                pa.rect_filled(q, 1.0, c.accent);
            }
            if ctx.input(|i| i.pointer.any_released()) {
                an.drag = None;
                if to != from {
                    let mut n = cfg.clone();
                    let x = n.pinned.remove(from - 1);
                    n.pinned.insert(to - 1, x);
                    std::thread::spawn(move || shared::apply(&n));
                }
            }
        }
        if let Some((i, r)) = hovered.filter(|h| an.menu.is_none() && an.drag.is_none() && !(running && list[h.0].kind == Kind::Tray)) {
            let g = pa.layout_no_wrap(list[i].name.chars().take(46).collect(), semi(12.0), c.text);
            let s = g.size() + vec2(20.0, 10.0);
            let q = if !side { pos2(r.center().x, r.top() - 10.0 - s.y / 2.0) } else if right { pos2(r.left() - 10.0 - s.x / 2.0, r.center().y) } else { pos2(r.right() + 10.0 + s.x / 2.0, r.center().y) };
            let l = Rect::from_center_size(pos2(q.x.clamp(scr.left() + s.x / 2.0 + 4.0, (scr.right() - s.x / 2.0 - 4.0).max(scr.left() + s.x / 2.0 + 4.0)), q.y), s);
            pa.rect(l, 10.0, c.shell, Stroke::new(1.0_f32, c.border), egui::StrokeKind::Inside);
            pa.galley(l.center() - g.size() / 2.0, g, c.text);
        }
    });
    if live {
        menu(ctx, an, &cfg, &list, &pos, bar, side);
    }
    // ---- tell the pulse where the Dock is
    let ppp = ctx.pixels_per_point();
    let o = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
    let px = |r: Rect| { let r = r.translate(o); p::Rect { l: (r.left() * ppp) as i32, t: (r.top() * ppp) as i32, r: (r.right() * ppp) as i32, b: (r.bottom() * ppp) as i32 } };
    if !live {
        return;
    }
    *fx::SLOTS.lock().unwrap() = Some(slots);
    let rest = rect(start - pad, base_len, EDGE + hide, height);
    let mut hot = bar.expand(EDGE);
    if near {
        hot = hot.union(rect(start - pad, base_len, 0.0, height + max - size + EDGE));
    }
    if menu_open || an.menu.is_some() {
        hot = scr;
    }
    let hover = {
        let mut s = shared::get();
        s.dock.rest = px(rest);
        s.dock.live = px(hot);
        s.dock.hover
    };
    // clicks beside the Dock go to whatever is behind it
    let pass = !(hover || menu_open || an.drag.is_some()) || out < 0.3;
    let hwnd = fx::DOCK.load(Ordering::Relaxed);
    if hwnd != 0 && an.pass != Some(pass) {
        an.pass = Some(pass);
        p::click_through(hwnd, pass);
    }
    if hwnd != 0 && !pass && hover && ctx.input(|i| i.pointer.latest_pos()).is_none() {
        p::tell_pointer(hwnd);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    let moving = !an.turn.still(turned) || !an.shown.still(up) || !an.mag.still(goal);
    if moving || an.drag.is_some() {
        ctx.request_repaint();
    } else if hover || an.mag.x > 0.0 || menu_open {
        // every frame while the pointer travels, none while it rests; the pulse
        // says when it moves again or leaves
        if std::mem::replace(&mut an.at, p::cursor_pos()) != an.at {
            ctx.request_repaint();
        }
    }
    drop(guard);
    let h = fx::DOCK.load(Ordering::Relaxed);
    if h == 0 {
        crate::adopt("LaneKit Dock", &fx::DOCK, true, &cfg);
        if let Some(a) = AN.lock().unwrap().as_mut() {
            a.pass = None;
        }
        ctx.request_repaint();
    }
}

/// A quiet round button with an arrow that turns over while its list is open.
fn arrow(pa: &egui::Painter, r: Rect, turn: f32, away: Vec2) {
    let c = pal();
    let k = r.width();
    pa.rect(r.shrink(k * 0.07), k * 0.26, alpha(c.text, 0.09 + 0.09 * turn), Stroke::new(1.0_f32, alpha(c.text, 0.10)), egui::StrokeKind::Inside);
    // the tip travels from one side to the other, the ends the opposite way
    let (side, tip) = (vec2(-away.y, away.x) * k * 0.17, away * k * 0.09 * (1.0 - 2.0 * turn));
    let m = r.center();
    pa.add(egui::Shape::line(vec![m - side - tip, m + tip, m + side - tip], Stroke::new(k * 0.062, alpha(c.text, 0.92))));
}

fn menu(ctx: &egui::Context, an: &mut Anim, cfg: &Config, list: &[Item], pos: &[f32], bar: Rect, side: bool) {
    let Some(i) = an.menu else { return };
    let Some(it) = list.get(i) else {
        an.menu = None;
        return;
    };
    let mut rows: Vec<(&str, &str, u8)> = vec![];
    if !it.wins.is_empty() {
        rows.push((ic::CLOSE, tr("Tutup semua jendela", "Close all windows"), 0));
    }
    match &it.kind {
        Kind::Pin(_) => {
            rows.insert(0, (ic::ADD, tr("Buka jendela baru", "Open a new window"), 1));
            rows.push((ic::PIN, tr("Lepas dari Dock", "Remove from Dock"), 2));
        }
        Kind::Run => rows.push((ic::PIN, tr("Pasang di Dock", "Keep in Dock"), 3)),
        Kind::Trash => rows.push((ic::DELETE, tr("Buka tempat sampah", "Open Recycle Bin"), 4)),
        _ => {}
    }
    // The Dock's window is only as tall as the Dock, so the menu lies beside the icon, in one line.
    let c = pal();
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let area = egui::Area::new(Id::new("dock-menu")).order(egui::Order::Foreground);
    let w: f32 = rows.iter().map(|r| r.1.chars().count() as f32 * 6.6 + 46.0).sum::<f32>() + 8.0;
    let at = if side { pos2(if cfg.dock_position == "right" { bar.left() - w.min(190.0) - 8.0 } else { bar.right() + 8.0 }, pos[i] - 20.0) } else { pos2((pos[i] - w / 2.0).max(6.0), bar.top() - 42.0) };
    let res = area.fixed_pos(at).show(ctx, |ui| {
        egui::Frame::NONE.fill(c.shell).stroke(Stroke::new(1.0_f32, c.border)).corner_radius(11).inner_margin(4).show(ui, |ui| {
            let add = |ui: &mut egui::Ui, close: &mut bool| {
                for (g, t, k) in &rows {
                    let gal = ui.painter().layout_no_wrap(t.to_string(), semi(12.0), c.text);
                    let (r, res) = ui.allocate_exact_size(vec2(gal.size().x + 40.0, 28.0), Sense::click());
                    if res.hovered() {
                        ui.painter().rect_filled(r, 10.0, c.raised);
                    }
                    theme::icon(ui.painter(), r.left_center() + vec2(15.0, 0.0), g, 12.0, c.sub);
                    ui.painter().galley(r.left_center() + vec2(29.0, -gal.size().y / 2.0), gal, c.text);
                    if res.clicked() {
                        *close = true;
                        let mut n = cfg.clone();
                        match (k, &it.kind) {
                            (0, _) => it.wins.iter().for_each(|w| wm::send(Action::Close(w.hwnd))),
                            (1, Kind::Pin(a)) => { p::launch_with(&a.command, ""); }
                            (2, Kind::Pin(a)) => n.pinned.retain(|x| x != a),
                            (3, _) => n.pinned.push(PinnedApp { name: it.wins[0].exe.trim_end_matches(".exe").into(), command: it.icon.clone() }),
                            _ => { p::launch_with("shell:RecycleBinFolder", ""); }
                        }
                        if n != *cfg {
                            std::thread::spawn(move || shared::apply(&n));
                        }
                    }
                }
            };
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            if side { ui.vertical(|ui| add(ui, &mut close)); } else { ui.horizontal(|ui| add(ui, &mut close)); }
        });
    });
    let away = p::key_down(1) && !res.response.rect.contains(ctx.pointer_latest_pos().unwrap_or_default());
    if close || away || !shared::get().dock.hover {
        an.menu = None;
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_matches_the_measurement() {
        assert_eq!(zoom(0.0), 1.0);
        assert_eq!(zoom(1.0), 0.0);
        assert!((zoom(0.465) - 0.75).abs() < 0.01);
    }

    #[test]
    fn hops_get_lower_and_end_on_the_line() {
        let path = |seen| (0..2000).map(|i| hop(i as f64 / 1000.0, seen)).collect::<Vec<_>>();
        let top = |v: &[Option<f32>]| v.iter().flatten().fold(0.0_f32, |a, b| a.max(*b));
        let all = path(None);
        let (a, b, c) = (top(&all[..400]), top(&all[400..760]), top(&all[760..]));
        assert!((a - 1.0).abs() < 0.01 && (b - 0.5).abs() < 0.01 && (c - 0.22).abs() < 0.01, "{a} {b} {c}");
        // the app shows itself in the first, second or third hop, or never
        for (seen, end) in [(Some(0.1), 400), (Some(0.5), 760), (Some(0.9), 1080), (None, 1080)] {
            let v = path(seen);
            assert!(v[end - 1].is_some() && v[end + 1..].iter().all(|h| h.is_none()), "{seen:?}");
            // no jump anywhere, the start and the end included
            assert!(v[0] == Some(0.0) && v.windows(2).all(|w| (w[0].unwrap_or(0.0) - w[1].unwrap_or(0.0)).abs() < 0.011), "{seen:?}");
        }
    }

    fn win(h: isize, exe: &str, d: usize) -> Win {
        Win { hwnd: h, title: format!("w{h}"), exe: exe.into(), icon: format!("C:\\{exe}"), desktop: d, minimized: false, frame: Default::default() }
    }

    #[test]
    fn windows_join_their_pin_and_stay_in_place() {
        let cfg = Config::default();
        let a = items(&cfg, &[win(9, "zed.exe", 0), win(3, "chrome.exe", 0), win(5, "zed.exe", 0), win(7, "other.exe", 1)], 0);
        let b = items(&cfg, &[win(5, "zed.exe", 0), win(9, "zed.exe", 0), win(3, "chrome.exe", 0)], 0);
        let names = |v: &[Item]| v.iter().map(|i| (i.icon.clone(), i.wins.len())).collect::<Vec<_>>();
        assert_eq!(names(&a), names(&b));
        assert_eq!(a.iter().find(|i| i.icon == "@browser").unwrap().wins.len(), 1);
        assert_eq!(a.iter().find(|i| i.icon == "C:\\zed.exe").unwrap().wins.len(), 2);
        assert!(!a.iter().any(|i| i.icon.contains("other")));
    }
}
