//! The Dock. Sizes and the magnification curve were measured from the
//! original's clips (see MECHANICS.md).

use crate::widgets::Touch as _;
use crate::config::{Config, PinnedApp};
use crate::platform::{self as p};
use crate::shared;
use crate::motion::{self, Feel, Spring};
use crate::theme::{self, alpha, ic, pal, semi, tr};
use crate::wm::{self, Action, Win};
use crate::{fx, overlay};
use egui::{pos2, vec2, Color32, Id, Rect, Sense, Stroke, Vec2};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// Space between icon slots, relative to the icon size (55.5 / 40 in the clips).
const PITCH: f32 = 1.3875;
/// Bar beyond the first and last icon, and the room of a divider, relative to the icon size.
const PAD: f32 = 0.275;
const SPLIT: f32 = 0.36;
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

/// A place in the Dock. An app that has gone keeps its place until it has closed.
#[derive(Clone)]
struct Seat {
    id: u64,
    item: Item,
    /// 0 not there, 1 full size
    p: Spring,
    /// when it came; it waits a moment for its picture, then grows
    at: f64,
    grows: bool,
    /// one of `items()`; false for an app that has gone
    real: bool,
    /// the running dots: 0 none, 1 there
    dots: Spring,
    /// how many, their radius and colour; kept while they go out
    mark: (usize, f32, Color32),
}
impl Seat {
    /// where `dots` is going
    fn lit(&self) -> f32 {
        (self.real && self.grows && !self.item.wins.is_empty()) as u8 as f32
    }
}

/// Give every item its seat, in the order of `list`. Those that have gone stay
/// behind the neighbour they had.
fn seat(mut old: Vec<Seat>, list: &[Item], now: f64, next: &mut u64) -> Vec<Seat> {
    old.retain(|s| s.real || !s.p.still(0.0));
    let same = |s: &Seat, i: &Item| std::mem::discriminant(&s.item.kind) == std::mem::discriminant(&i.kind) && s.item.icon == i.icon;
    let ids: Vec<u64> = old.iter().map(|s| s.id).collect();
    let mut used = vec![false; old.len()];
    let mut out: Vec<Seat> = vec![];
    for (i, it) in list.iter().enumerate() {
        let find = |real: bool| (0..old.len()).find(|k| !used[*k] && old[*k].real == real && same(&old[*k], it));
        // Icons are sorted by window, so an app that is opened again may belong
        // elsewhere: then it grows there, and the old place goes on closing.
        let fits = |g: &usize| list.iter().enumerate().filter_map(|(j, o)| Some((j, old.iter().position(|s| s.real && same(s, o))?))).all(|(j, k)| (j < i) == (k < *g));
        let k = find(true).or_else(|| find(false).filter(fits));
        out.push(match k {
            Some(k) => {
                used[k] = true;
                Seat { item: it.clone(), real: true, ..old[k].clone() }
            }
            None => {
                *next += 1;
                Seat { id: *next, item: it.clone(), p: Spring::at(0.0), at: now, grows: false, real: true, dots: Spring::at(0.0), mark: (0, 0.0, Color32::TRANSPARENT) }
            }
        });
    }
    for (k, s) in old.into_iter().enumerate().filter(|x| !used[x.0]) {
        let at = if k == 0 { 0 } else { out.iter().position(|o| o.id == ids[k - 1]).map_or(0, |p| p + 1) };
        out.insert(at, Seat { real: false, ..s });
    }
    out
}

/// How much of each seat is there, and of the divider before it. The running
/// apps share one divider, whichever of them is first.
fn parts(seats: &[Seat]) -> Vec<(f32, f32)> {
    let p = |s: &Seat| s.p.x.clamp(0.0, 1.0);
    let run = |s: &Seat| s.item.kind == Kind::Run;
    let first = seats.iter().position(run);
    let most = seats.iter().filter(|s| run(s)).map(p).fold(0.0, f32::max);
    seats.iter().enumerate().map(|(k, s)| (p(s), if run(s) { if first == Some(k) { most } else { 0.0 } } else { s.item.split as u8 as f32 })).collect()
}

/// The Dock at rest, in the middle of `len`: the centre of every seat and the
/// length of the bar.
fn lay(parts: &[(f32, f32)], size: f32, len: f32) -> (Vec<f32>, f32) {
    let (pitch, pad, split) = (size * PITCH, size * PAD, size * SPLIT);
    let base = 2.0 * pad + parts.iter().map(|q| q.0 * pitch + q.1 * split).sum::<f32>() - (pitch - size);
    let mut x = (len - base) / 2.0 + pad;
    let centers = parts.iter().map(|(p, gap)| {
        x += gap * split;
        let c = x + size / 2.0 - (1.0 - p) * pitch / 2.0;
        x += p * pitch;
        c
    }).collect();
    (centers, base)
}

/// The Dock magnified by up to `more` around `along`.
struct Swell {
    sizes: Vec<f32>,
    pos: Vec<f32>,
    grow: f32,
    /// how much of `grow` goes to the side before the pointer
    pivot: f32,
}
fn swell(centers: &[f32], parts: &[(f32, f32)], along: Option<f32>, size: f32, more: f32) -> Swell {
    let pitch = size * PITCH;
    let sizes: Vec<f32> = centers.iter().zip(parts).map(|(k, q)| q.0 * (size + more * along.map_or(0.0, |a| zoom((a - k).abs() / pitch)))).collect();
    // neighbours make room on both sides, so the icon under the pointer stays put
    let extra: Vec<f32> = sizes.iter().zip(parts).map(|(s, q)| s - q.0 * size).collect();
    let pivot = along.map_or(0.0, |a| (0..extra.len()).map(|i| extra[i] * ((a - centers[i]) / (parts[i].0 * pitch).max(0.01) + 0.5).clamp(0.0, 1.0)).sum());
    let mut acc = -pivot;
    let pos = centers.iter().zip(&extra).map(|(k, e)| {
        acc += e;
        k + acc - e / 2.0
    }).collect();
    Swell { sizes, pos, grow: extra.iter().sum(), pivot }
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
        _ if cmd.starts_with("shell:") => w.icon.eq_ignore_ascii_case(cmd) || crate::icons::app_id(w.hwnd).is_some_and(|i| cmd.ends_with(&i)),
        _ => cmd.rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case(exe)),
    }
}

/// Programs that a pin started under another name (Discord's Update.exe): the
/// program's path and the pin's command, for this session.
type Homes = BTreeMap<String, String>;
static HOMES: Mutex<Homes> = Mutex::new(BTreeMap::new());
/// How long after the click a new window can still be the app's, in seconds.
const LOOK: f64 = 15.0;

/// Did starting `cmd` bring window `w`? Only if its program lies with the pin's
/// and had no window `before`. `windows` is the Windows folder.
fn started(cmd: &str, w: &Win, before: &[Win], windows: &str) -> bool {
    let path = |s: &str| PathBuf::from(s.to_lowercase());
    let exe = |f: &Path| f.is_absolute() && f.extension().is_some_and(|e| e == "exe");
    let (pin, app) = (path(cmd), path(&w.icon));
    // everything lies below the root of a drive, so that says nothing
    let Some(dir) = pin.parent().filter(|d| d.parent().is_some()) else { return false };
    exe(&pin) && exe(&app) && app.starts_with(dir) && !dir.starts_with(path(windows)) && !before.iter().any(|b| b.hwnd == w.hwnd || b.icon.eq_ignore_ascii_case(&w.icon))
}

/// Give the new windows of apps being opened to the pins that started them.
fn take_in(homes: &mut Homes, pins: &[PinnedApp], opened: &HashMap<String, Launch>, wins: &[Win]) {
    if opened.is_empty() {
        return;
    }
    let windows = std::env::var("SystemRoot").unwrap_or_default();
    for w in wins {
        let mine = |a: &&PinnedApp| opened.get(&a.command).is_some_and(|l| started(&p::expand_env(&a.command), w, &l.wins, &windows));
        // of two, the one whose folder is nearer
        let Some(a) = pins.iter().filter(mine).max_by_key(|a| p::expand_env(&a.command).rfind(['\\', '/'])) else { continue };
        if !pins.iter().any(|b| owns(&b.command, w) || homes.get(&w.icon) == Some(&b.command)) {
            homes.insert(w.icon.clone(), a.command.clone());
        }
    }
}

pub fn items(cfg: &Config, wins: &[Win], cur: usize, homes: &Homes) -> Vec<Item> {
    let mut left: Vec<Win> = wins.iter().filter(|w| cfg.dock_all_desktops || w.desktop == cur).cloned().collect();
    left.sort_by_key(|w| w.hwnd); // stable places: focus changes never shuffle icons
    let mut out = vec![Item { kind: Kind::Launcher, name: tr("Semua aplikasi", "All apps").into(), icon: String::new(), wins: vec![], split: false }];
    for (i, a) in cfg.pinned.iter().enumerate() {
        let home = |w: &Win| homes.get(&w.icon) == Some(&a.command) && !cfg.pinned.iter().any(|b| owns(&b.command, w));
        let mine: Vec<Win> = left.iter().filter(|w| owns(&a.command, w) || home(w)).cloned().collect();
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
        Kind::Trash => p::launch_soon("shell:RecycleBinFolder"),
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

/// Close the list of running apps and give the focus back, so that the click that
/// follows finds the app in front that was there before.
fn close_list() {
    if shared::get().ov == Some(shared::Ov::Tray) {
        shared::dismiss(true);
        let mut s = shared::get();
        s.foreground = s.before;
    }
}

/// Win+1…9
pub fn activate_nth(n: usize) {
    let l = {
        let homes = HOMES.lock().unwrap().clone();
        let s = shared::get();
        items(&s.cfg, &s.wins, s.desktops.0, &homes)
    };
    if let Some(i) = l.iter().filter(|i| !matches!(i.kind, Kind::Launcher | Kind::Tray)).nth(n) {
        click(i);
    }
}

/// The items as they are drawn, for whoever counts something for them.
pub fn seen_items(cfg: &Config, wins: &[Win], cur: usize) -> Vec<Item> {
    let homes = HOMES.lock().unwrap().clone();
    items(cfg, wins, cur, &homes)
}

/// Size of the Dock's window in points.
pub fn window_size(cfg: &Config, screen: Vec2) -> Vec2 {
    let icons = cfg.magnified_size.max(cfg.icon_size) as f32 + 2.0 * EDGE + 14.0;
    let (over, beside) = if cfg.dock_previews { (LABEL.max(crate::peek::HIGH + 16.0), crate::peek::WIDE + 16.0) } else { (LABEL, 0.0) };
    if cfg.dock_position == "bottom" { vec2(screen.x, icons + over) } else { vec2(icons + (LABEL + 180.0_f32).max(beside), screen.y) }
}

/// An app that was clicked. It hops until it shows itself, and is kept for `LOOK`.
#[derive(Clone)]
struct Launch {
    at: f64,
    /// the windows there were, and the one in front
    wins: Vec<Win>,
    front: isize,
    /// when something new came, in seconds after `at`
    seen: Option<f64>,
}

/// The pictures above an icon, in pixels of the screen, for `--cmd state`.
pub static PEEKS: Mutex<Vec<(isize, p::Rect)>> = Mutex::new(Vec::new());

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
    /// apps opened a moment ago, by icon
    bounce: HashMap<String, Launch>,
    drag: Option<usize>,
    seats: Vec<Seat>,
    /// the last seat id given out
    ids: u64,
    /// what the seats were made for; when it changes nothing moves
    look: Look,
    /// how far the Dock is from the middle of the screen
    off: Spring,
    /// the seat under the pointer and where its centre has to stay
    hold: Option<(u64, f32)>,
    peek: crate::peek::Peek,
    /// the seat something is held over, and since when; 0 once its window has come
    load: Option<(u64, f64)>,
    /// how large the number on an icon is, by icon
    badge: HashMap<String, (usize, Spring)>,
}
/// length of the screen, icon size, position, pins, switches that add or remove icons
type Look = (u32, u32, String, Vec<PinnedApp>, [bool; 3]);
static AN: Mutex<Option<Anim>> = Mutex::new(None);

/// `demo` puts the pointer over an icon and skips everything that touches the desktop.
pub fn paint(ctx: &egui::Context, demo: Option<f32>) {
    let live = demo.is_none();
    let (cfg, wins, cur, fg, show, full, running, under_cover) = {
        let s = shared::get();
        (s.cfg.clone(), s.wins.clone(), s.desktops.0, s.foreground, s.dock.show, s.trash, s.ov == Some(shared::Ov::Tray), s.covered())
    };
    let mut guard = AN.lock().unwrap();
    let an = guard.get_or_insert_with(Anim::default);
    let now = ctx.input(|i| i.time);
    // before the layout, so a pin's window never shows as an icon of its own
    an.bounce.retain(|_, l| (0.0..LOOK).contains(&(now - l.at)));
    let list = {
        let mut homes = HOMES.lock().unwrap();
        take_in(&mut homes, &cfg.pinned, &an.bounce, &wins);
        items(&cfg, &wins, cur, &homes)
    };
    let c = pal();
    let scr = ctx.screen_rect();
    let side = cfg.dock_position != "bottom";
    let right = cfg.dock_position == "right";
    let size = cfg.icon_size as f32;
    let max = if cfg.magnification { (cfg.magnified_size as f32).max(size) } else { size };
    let pitch = size * PITCH;
    let pad = size * PAD;
    let height = size + 21.0;
    // ---- motion
    let dt = motion::step(&mut an.last, now);
    let show = show || demo.is_some();
    let up = show as u8 as f32;
    let hidden = an.shown.x < 0.02;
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
    let split = size * SPLIT;
    let look = (len as u32, cfg.icon_size, cfg.dock_position.clone(), cfg.pinned.clone(), [cfg.show_running, cfg.show_trash, cfg.dock_all_desktops]);
    let changed = look != an.look;
    an.look = look;
    let jump = !live || hidden || changed;
    let menu_id = an.menu.and_then(|m| an.seats.iter().filter(|s| s.real).nth(m)).map(|s| s.id);
    an.seats = seat(std::mem::take(&mut an.seats), &list, now, &mut an.ids);
    if jump {
        an.seats.retain(|s| s.real);
    }
    for s in &mut an.seats {
        if s.real && !s.grows {
            const WAIT: f64 = 0.15;
            let left = WAIT - (now - s.at);
            s.grows = overlay::icon_ready(ctx, &s.item.icon) || jump || left <= 0.0;
            if !s.grows {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        let goal = (s.real && s.grows) as u8 as f32;
        if jump { s.p = Spring::at(goal) } else { s.p.go(goal, Feel::Normal, dt) }
        let lit = s.lit();
        if jump || !cfg.show_indicators { s.dots = Spring::at(lit) } else { s.dots.go(lit, Feel::Quick, dt) }
    }
    // the seat of every item in `list`
    let real: Vec<usize> = (0..an.seats.len()).filter(|k| an.seats[*k].real).collect();
    an.menu = menu_id.and_then(|m| real.iter().position(|k| an.seats[*k].id == m));
    let parts = parts(&an.seats);
    let (mut centers, base_len) = lay(&parts, size, len);
    // the icon under the pointer stays where it is; without a pointer the Dock
    // goes back to the middle
    if !live || hidden {
        an.off = Spring::at(0.0);
    } else if let Some((id, at)) = an.hold {
        if let Some(k) = an.seats.iter().position(|s| s.id == id).filter(|_| !changed) {
            an.off = Spring::at(at - centers[k]);
        }
    } else {
        an.off.go(0.0, Feel::Normal, dt);
    }
    let room = ((len - base_len) / 2.0 - EDGE - (max - size)).max(0.0);
    an.off.x = an.off.x.clamp(-room, room);
    centers.iter_mut().for_each(|k| *k += an.off.x);
    let start = (len - base_len) / 2.0 + pad + an.off.x;
    // asked from Windows: a click-through window gets no pointer events
    let ptr = live.then(|| {
        let (x, y) = p::cursor_pos();
        let o = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
        pos2(x as f32, y as f32) / ctx.pixels_per_point() - o
    });
    let depth_of = |q: egui::Pos2| if !side { scr.bottom() - q.y } else if right { scr.right() - q.x } else { q.x - scr.left() };
    let along = demo.map(|k| centers[0] + k * pitch).or(ptr.map(|q| if side { q.y } else { q.x }));
    // the list of running apps begins right above the bar, so the big icons' room is not the Dock's then
    let above = if running { 0.0 } else { max - size };
    let near = demo.is_some() || !under_cover && out > 0.6 && ptr.is_some_and(|q| depth_of(q) < height + EDGE + above) && along.is_some_and(|a| a > start - pad && a < start - pad + base_len);
    let menu_open = an.menu.is_some();
    // files on their way to an icon
    let falls = live && ctx.input(|i| !i.raw.hovered_files.is_empty());
    // or anything else that is dragged from one app to another
    let carry = falls || live && crate::drops::carrying();
    let goal = if near && !menu_open && cfg.magnification { 1.0 } else { 0.0 };
    if live {
        an.mag.go(goal, Feel::Quick, dt);
    } else {
        an.mag = Spring::at(goal);
    }
    let under = match an.menu {
        Some(m) => real.get(m).copied(),
        None => along.filter(|_| near).and_then(|a| {
            let far = |k: &usize| (a - centers[*k]).abs() - parts[*k].0 * pitch / 2.0;
            (0..centers.len()).min_by(|x, y| far(x).total_cmp(&far(y)))
        }),
    };
    an.hold = under.filter(|_| live).map(|k| (an.seats[k].id, centers[k]));
    let Swell { sizes, pos, grow, pivot } = swell(&centers, &parts, along, size, (max - size) * an.mag.x);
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
        if cfg.daylight_shell {
            crate::glow::above(&pa, bar, radius, crate::glow::Lie::of(crate::day::rim()));
        }
        let mut hovered = None;
        for (k, seat) in an.seats.iter_mut().enumerate() {
            let (it, i) = (&seat.item, real.iter().position(|r| *r == k));
            let (s, (part, gap)) = (sizes[k], parts[k]);
            let cell = s + (pitch - size) * part;
            let tile = s * 0.9;
            let mut lift = 0.0;
            if let Some(l) = an.bounce.get_mut(&it.icon) {
                let t = now - l.at;
                // any new window counts: many apps show one that belongs to another exe
                if l.seen.is_none() {
                    let f = p::foreground(); // 0 while Windows changes from one to the next
                    if f != 0 && f != l.front || wins.iter().any(|w| !l.wins.iter().any(|o| o.hwnd == w.hwnd)) {
                        l.seen = Some(t);
                    }
                }
                if let Some(h) = hop(t, l.seen).filter(|_| motion::small()) {
                    lift = h * size * 0.34;
                    ctx.request_repaint();
                }
            }
            if gap > 0.0 {
                let q = pos[k] - cell / 2.0 - gap * split / 2.0;
                pa.rect_filled(rect(q, 1.0, EDGE + height * 0.24, height * 0.52), 0.0, alpha(c.text, 0.17 * gap));
            }
            // icons stand on one line and grow away from the edge
            let r = rect(pos[k] - tile / 2.0, tile, EDGE + (height - size * 0.9) / 2.0 + 1.0 + lift, tile);
            let slot = rect(pos[k] - cell / 2.0, cell, EDGE, height.max(s + 10.0));
            let dim = if i.is_some() && an.drag == i { 0.35 } else { 1.0 };
            match &it.kind {
                _ if s < 0.5 => {} // not there yet, or gone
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
            if seat.real && !it.wins.is_empty() {
                let here = it.wins.iter().any(|w| w.desktop == cur);
                let mini = it.wins.iter().filter(|w| !here || w.desktop == cur).all(|w| w.minimized);
                let col = match (here, mini) { (true, false) => theme::GREEN, (true, true) => theme::hex(0xFFD60A), (false, false) => theme::hex(0x4DA3FF), (false, true) => theme::hex(0xA78BFA) };
                let active = it.wins.iter().any(|w| w.hwnd == fg);
                seat.mark = (it.wins.len().min(3), if active { 2.4 } else { 1.9 }, col);
            }
            // how many notifications wait there
            let n = if seat.real { crate::badge::of(&it.icon) } else { 0 };
            if n > 0 || an.badge.contains_key(&it.icon) {
                let b = an.badge.entry(it.icon.clone()).or_default();
                if n > 0 { b.0 = n }
                let goal = (n > 0) as u8 as f32;
                if live && !jump { b.1.go(goal, Feel::Normal, dt) } else { b.1 = Spring::at(goal) }
                if !b.1.still(goal) { ctx.request_repaint() }
                let z = b.1.x.max(0.0) * (s / size).max(0.01);
                if z > 0.05 {
                    let g = pa.layout_no_wrap(if b.0 > 99 { "99+".into() } else { b.0.to_string() }, semi(10.0), Color32::WHITE);
                    let q = Rect::from_center_size(pos2(r.right() - 3.0, r.top() + 4.0), vec2((g.size().x + 9.0).max(16.0), 16.0) * z.min(1.25));
                    pa.rect_filled(q.expand(1.5), q.height(), c.shell);
                    pa.rect_filled(q, q.height() / 2.0, theme::RED);
                    if z > 0.7 { pa.galley(q.center() - g.size() / 2.0, g, Color32::WHITE); }
                }
                if n == 0 && b.1.still(0.0) { an.badge.remove(&it.icon); }
            }
            if cfg.show_indicators && seat.dots.x > 0.0 {
                let (n, radius, col) = seat.mark;
                for d in 0..n {
                    let o = (d as f32 - (n - 1) as f32 / 2.0) * 6.0 * part;
                    let q = rect(pos[k] + o - 2.0, 4.0, EDGE + 3.5, 4.0);
                    pa.circle_filled(q.center(), radius * part * seat.dots.x, alpha(col, seat.dots.x));
                }
            }
            let Some(i) = i else { continue };
            let ppp = ctx.pixels_per_point();
            let o = ctx.input(|i| i.viewport().inner_rect).map(|r| r.min.to_vec2()).unwrap_or_default();
            let rest = rect(centers[k] - size * 0.45, size * 0.9, EDGE + 11.0 + hide, size * 0.9).translate(o);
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
            let res = ui.touch(slot, Id::new(("dock", seat.id)), Sense::click_and_drag());
            if res.contains_pointer() {
                hovered = Some((i, r));
            }
            if res.clicked() {
                an.menu = None;
                an.peek.leave();
                if running && it.kind != Kind::Tray {
                    close_list();
                }
                if it.wins.is_empty() && matches!(it.kind, Kind::Pin(_)) {
                    // a second click does not start it anew while it hops: the icon would jump
                    if an.bounce.get(&it.icon).is_none_or(|l| hop(now - l.at, l.seen).is_none()) {
                        an.bounce.insert(it.icon.clone(), Launch { at: now, wins: wins.clone(), front: p::foreground(), seen: None });
                    }
                }
                click(it);
            }
            if res.middle_clicked() {
                if let Kind::Pin(a) = &it.kind {
                    p::launch_soon(&a.command);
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
        // a press on the Dock closes the list of running apps, wherever it lands; the arrow does it itself
        if live && running && ctx.input(|i| i.pointer.any_click()) && !hovered.is_some_and(|h| list[h.0].kind == Kind::Tray) {
            close_list();
        }
        if let (Some(from), Some(a)) = (an.drag, along) {
            let pins = cfg.pinned.len();
            let to = real.iter().map(|k| centers[*k]).enumerate().skip(1).take(pins).min_by(|x, y| (x.1 - a).abs().total_cmp(&(y.1 - a).abs())).map(|x| x.0).unwrap_or(from);
            let k = real[to];
            let q = rect(pos[k] + if to > from { sizes[k] / 2.0 + 4.0 } else { -sizes[k] / 2.0 - 6.0 }, 2.5, EDGE + 10.0, height - 20.0);
            if to != from {
                pa.rect_filled(q, 1.0, c.accent);
            }
            if ctx.input(|i| i.pointer.any_released()) {
                an.drag = None;
                if to != from {
                    let mut n = cfg.clone();
                    let x = n.pinned.remove(from - 1);
                    n.pinned.insert(to - 1, x);
                    shared::apply_soon(n);
                }
            }
        }
        // egui hears nothing of a pointer that carries files
        if carry {
            hovered = under.and_then(|k| Some((real.iter().position(|r| *r == k)?, rect(pos[k] - sizes[k] * 0.45, sizes[k] * 0.9, EDGE + (height - size * 0.9) / 2.0 + 1.0, sizes[k] * 0.9))));
        }
        let onto = hovered.filter(|_| falls).and_then(|h| crate::drops::target(&list[h.0]));
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if live && !files.is_empty() {
            // on an icon, or on one of its windows
            let on = under.filter(|_| near).or_else(|| an.peek.seat().filter(|_| crate::peek::holds(an.peek.zone, ptr)).and_then(|id| an.seats.iter().position(|s| s.id == id)));
            let to = on.and_then(|k| real.iter().position(|r| *r == k)).and_then(|i| crate::drops::target(&list[i]));
            std::thread::spawn(move || {
                if !to.is_some_and(|t| crate::drops::open(&t, &files)) {
                    wm::push_ui(wm::UiEvent::Badge(tr("App itu tidak bisa membuka file ini", "That app cannot open this file").into()));
                }
            });
        }
        // ---- the windows of the app under the pointer
        let ready = cfg.dock_previews && !running && an.menu.is_none() && an.drag.is_none() && out > 0.9 && (live || std::env::var_os("LANEKIT_PEEK").is_some());
        let over = hovered.filter(|_| ready && (demo.is_some() || carry || !p::key_down(1))).map(|h| (an.seats[real[h.0]].id, list[h.0].wins.as_slice()));
        // with something in hand one window comes by itself; only of several one has to choose
        let over = over.map(|(id, w)| (id, if carry && w.len() < 2 { &[] } else { w }));
        if !ready {
            an.peek.leave();
        }
        let seats = &an.seats;
        let middle = |id: u64| seats.iter().position(|s| s.id == id && s.real).map(|k| (centers[k], seats[k].item.wins.clone()));
        an.peek.paint(ctx, ui, &cfg, over, middle, ptr, bar, (max - size) * 0.9 + 9.0, now, dt, !live, carry);
        // held on an icon for a moment: its window comes to the front
        let on = hovered.filter(|h| carry && list[h.0].wins.len() == 1).map(|h| (an.seats[real[h.0]].id, h.0));
        an.load = on.map(|(id, _)| an.load.filter(|l| l.0 == id).unwrap_or((id, now)));
        let mut come = an.peek.chosen.take().and_then(|h| wins.iter().find(|w| w.hwnd == h));
        let mut part = 0.0;
        if let (Some((_, i)), Some((_, since))) = (on, an.load) {
            part = ((now - since) / crate::drops::HOLD).min(1.0) as f32;
            if part >= 1.0 && since > 0.0 {
                an.load = an.load.map(|l| (l.0, -1.0));
                come = list[i].wins.first();
            }
            if since < 0.0 { part = 0.0 }
        }
        if let Some(w) = come.filter(|w| w.hwnd != fg || w.minimized) {
            crate::drops::raise(w, cur);
        }
        if an.peek.moves() {
            ctx.request_repaint();
        }
        // no names over the list of running apps, which lies right there, nor over the windows
        if let Some((i, r)) = hovered.filter(|h| an.menu.is_none() && an.drag.is_none() && !running && (!an.peek.shown() || list[h.0].wins.is_empty())) {
            let hold = carry && !list[i].wins.is_empty() && an.load.is_none_or(|l| l.1 > 0.0);
            let say = match &onto {
                _ if hold && !matches!(onto, Some(crate::drops::To::Program(..) | crate::drops::To::App(_))) => format!("{} {}", tr("Tahan untuk ke", "Hold to go to"), list[i].name.chars().take(34).collect::<String>()),
                Some(_) if hold => format!("{} {}, {}", tr("Buka dengan", "Open with"), list[i].name.chars().take(28).collect::<String>(), tr("atau tahan untuk ke jendelanya", "or hold to go to its window")),
                _ if !falls => list[i].name.chars().take(46).collect(),
                None => list[i].name.clone(),
                Some(crate::drops::To::Bin) => tr("Buang ke tempat sampah", "Move to the Recycle Bin").to_string(),
                Some(crate::drops::To::Folder) => tr("Tampilkan di foldernya", "Show in its folder").to_string(),
                Some(_) => format!("{} {}", tr("Buka dengan", "Open with"), list[i].name.chars().take(34).collect::<String>()),
            };
            let g = pa.layout_no_wrap(say, semi(12.0), c.text);
            let s = g.size() + vec2(20.0, 10.0);
            let q = if !side { pos2(r.center().x, r.top() - 10.0 - s.y / 2.0) } else if right { pos2(r.left() - 10.0 - s.x / 2.0, r.center().y) } else { pos2(r.right() + 10.0 + s.x / 2.0, r.center().y) };
            let l = Rect::from_center_size(pos2(q.x.clamp(scr.left() + s.x / 2.0 + 4.0, (scr.right() - s.x / 2.0 - 4.0).max(scr.left() + s.x / 2.0 + 4.0)), q.y), s);
            pa.rect(l, 10.0, c.shell, Stroke::new(1.0_f32, c.border), egui::StrokeKind::Inside);
            pa.galley(l.center() - g.size() / 2.0, g, c.text);
            if part > 0.0 {
                pa.rect_filled(Rect::from_min_size(l.left_bottom() + vec2(10.0, -4.0), vec2((l.width() - 20.0) * part, 2.0)), 1.0, c.accent);
            }
        }
    });
    if live {
        let pos: Vec<f32> = real.iter().map(|k| pos[*k]).collect();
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
        hot = hot.union(rect(start - pad, base_len, 0.0, height + above + EDGE));
    }
    if menu_open || an.menu.is_some() {
        hot = scr;
    } else if crate::peek::holds(an.peek.zone, ptr) {
        // only while the pointer is on them: what lies beside belongs to the window below
        hot = hot.union(an.peek.zone.unwrap_or(hot));
    }
    *PEEKS.lock().unwrap() = an.peek.cells.iter().map(|x| (x.0, px(x.1))).collect();
    let hover = {
        let mut s = shared::get();
        s.dock.rest = px(rest);
        s.dock.live = px(hot);
        s.dock.hover
    };
    // clicks beside the Dock go to whatever is behind it
    let pass = !(hover || menu_open || an.drag.is_some() || falls) || out < 0.3;
    let hwnd = fx::DOCK.load(Ordering::Relaxed);
    if hwnd != 0 && an.pass != Some(pass) {
        an.pass = Some(pass);
        p::click_through(hwnd, pass);
    }
    if hwnd != 0 && !pass && hover && ctx.input(|i| i.pointer.latest_pos()).is_none() && p::tell_pointer(hwnd) {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
    let seats = an.seats.iter().any(|s| !s.p.still((s.real && s.grows) as u8 as f32) || !s.dots.still(s.lit())) || an.hold.is_none() && !an.off.still(0.0);
    let moving = seats || !an.turn.still(turned) || !an.shown.still(up) || !an.mag.still(goal);
    if moving || an.drag.is_some() || falls || carry && (near || an.peek.shown()) {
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
    an.peek.leave();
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
                            (1, Kind::Pin(a)) => p::launch_soon(&a.command),
                            (2, Kind::Pin(a)) => n.pinned.retain(|x| x != a),
                            (3, _) if it.icon.starts_with("window:") => {} // nothing to start it with
                            (3, _) => n.pinned.push(PinnedApp { name: it.wins[0].exe.trim_end_matches(".exe").into(), command: it.icon.clone() }),
                            _ => p::launch_soon("shell:RecycleBinFolder"),
                        }
                        if n != *cfg {
                            shared::apply_soon(n);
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

    #[test]
    fn all_there_is_the_plain_layout() {
        let q = [(1.0, 0.0), (1.0, 1.0), (1.0, 0.0), (1.0, 1.0), (1.0, 1.0)];
        for size in [32.0_f32, 40.0, 57.0] {
            let (pitch, pad, split) = (size * 1.3875, size * 0.275, size * 0.36);
            let base = 2.0 * pad + 5.0 * pitch - (pitch - size) + 3.0 * split;
            let (c, l) = lay(&q, size, 1536.0);
            assert!((l - base).abs() < 0.001, "{l} {base}");
            let mut x = (1536.0 - base) / 2.0 + pad;
            for (k, (_, gap)) in c.iter().zip(q) {
                x += gap * split;
                assert!((k - x - size / 2.0).abs() < 0.001);
                x += pitch;
            }
        }
    }

    #[test]
    fn not_there_takes_no_room() {
        let (a, l) = lay(&[(1.0, 0.0), (1.0, 1.0), (0.0, 0.0), (1.0, 1.0)], 40.0, 1536.0);
        let (b, m) = lay(&[(1.0, 0.0), (1.0, 1.0), (1.0, 1.0)], 40.0, 1536.0);
        assert_eq!(l, m);
        assert_eq!([a[0], a[1], a[3]], [b[0], b[1], b[2]]);
    }

    #[test]
    fn the_held_icon_stays_while_a_neighbour_grows() {
        for (h, n) in [(1, 2), (2, 1)] {
            for lean in [-24.0, 0.0, 9.0, 24.0] {
                let mut first = None;
                for step in 0..=20 {
                    let mut q = [(1.0, 0.0); 4];
                    q[n] = (step as f32 / 20.0, step as f32 / 20.0);
                    let (mut c, _) = lay(&q, 40.0, 1536.0);
                    let off = 700.0 - c[h];
                    c.iter_mut().for_each(|k| *k += off);
                    let w = swell(&c, &q, Some(700.0 + lean), 40.0, 24.0);
                    // magnified too: neither its place nor its size changes
                    let (p, s) = *first.get_or_insert((w.pos[h], w.sizes[h]));
                    assert!((w.pos[h] - p).abs() < 0.01 && (w.sizes[h] - s).abs() < 0.01, "{h} {lean} {step}");
                }
            }
        }
    }

    #[test]
    fn seats_outlive_their_apps() {
        let cfg = Config::default();
        let of = |w: &[Win]| items(&cfg, w, 0, &Homes::new());
        let run = |v: &[Seat]| v.iter().filter(|s| s.item.kind == Kind::Run).map(|s| (s.item.name.clone(), s.real, s.p.x)).collect::<Vec<_>>();
        let full = |mut v: Vec<Seat>| { v.iter_mut().for_each(|s| s.p = Spring::at(1.0)); v };
        let (a, b, c) = (win(3, "a.exe", 0), win(5, "b.exe", 0), win(7, "c.exe", 0));
        let mut n = 0;
        let v = full(seat(vec![], &of(&[a.clone(), b, c.clone()]), 0.0, &mut n));
        // the one in the middle goes and keeps its place
        let mut v = seat(v, &of(&[a.clone(), c.clone()]), 1.0, &mut n);
        assert_eq!(run(&v), [("w3".into(), true, 1.0), ("w5".into(), false, 1.0), ("w7".into(), true, 1.0)]);
        let ghost = v.iter_mut().find(|s| !s.real).unwrap();
        ghost.p.x = 0.4;
        let id = ghost.id;
        // back at the same place: it turns round
        let same = seat(v.clone(), &of(&[a.clone(), win(6, "b.exe", 0), c.clone()]), 1.1, &mut n);
        assert_eq!(run(&same), [("w3".into(), true, 1.0), ("w6".into(), true, 0.4), ("w7".into(), true, 1.0)]);
        assert!(same.iter().any(|s| s.id == id));
        // back at another place: it does not jump there
        let other = seat(v.clone(), &of(&[a.clone(), c.clone(), win(9, "b.exe", 0)]), 1.1, &mut n);
        assert_eq!(run(&other), [("w3".into(), true, 1.0), ("w5".into(), false, 0.4), ("w7".into(), true, 1.0), ("w9".into(), true, 0.0)]);
        // closed: dropped
        v.iter_mut().filter(|s| !s.real).for_each(|s| s.p = Spring::at(0.0));
        assert_eq!(run(&seat(v, &of(&[a, c]), 1.2, &mut n)).len(), 2);
        // the first window of a pin changes nothing
        let v = full(seat(vec![], &of(&[]), 0.0, &mut n));
        let w = seat(v.clone(), &of(&[win(1, "chrome.exe", 0)]), 1.0, &mut n);
        assert!(v.len() == w.len() && v.iter().zip(&w).all(|(a, b)| a.id == b.id && b.p.still(1.0)));
    }

    #[test]
    fn running_apps_share_one_divider() {
        let cfg = Config::default();
        let mut n = 0;
        let mut v = seat(vec![], &items(&cfg, &[win(5, "b.exe", 0)], 0, &Homes::new()), 0.0, &mut n);
        v.iter_mut().for_each(|s| s.p = Spring::at(1.0));
        let before = lay(&parts(&v), 40.0, 1536.0).1;
        // a new first one takes the divider over, without a jump
        let v = seat(v, &items(&cfg, &[win(3, "a.exe", 0), win(5, "b.exe", 0)], 0, &Homes::new()), 1.0, &mut n);
        assert_eq!(lay(&parts(&v), 40.0, 1536.0).1, before);
        // and the last ones keep it while they go
        let v = seat(v, &items(&cfg, &[], 0, &Homes::new()), 1.0, &mut n);
        assert_eq!(lay(&parts(&v), 40.0, 1536.0).1, before);
    }

    fn win(h: isize, exe: &str, d: usize) -> Win {
        Win { hwnd: h, title: format!("w{h}"), exe: exe.into(), icon: format!("C:\\{exe}"), desktop: d, minimized: false, frame: Default::default() }
    }

    fn app(h: isize, path: &str) -> Win {
        Win { icon: path.into(), ..win(h, &path.rsplit('\\').next().unwrap().to_lowercase(), 0) }
    }

    #[test]
    fn only_the_app_that_was_started_counts() {
        const PIN: &str = "C:\\Apps\\Discord\\Update.exe";
        let ok = |cmd: &str, path: &str, before: &[Win]| started(cmd, &app(5, path), before, "C:\\Windows");
        let main = "C:\\Apps\\Discord\\app-1.0\\Discord.exe";
        assert!(ok(PIN, main, &[]) && ok("c:/apps/DISCORD/update.EXE", main, &[]));
        assert!(ok(PIN, "C:\\Apps\\Discord\\Discord.exe", &[app(1, "C:\\Apps\\zed.exe")]));
        // there before: the window, or another one of its program
        assert!(!ok(PIN, main, &[app(5, "C:\\x.exe")]) && !ok(PIN, main, &[app(1, main)]));
        // elsewhere, also where the name only begins the same
        for path in ["C:\\Apps\\zed.exe", "C:\\Apps\\Discord2\\a.exe", "D:\\Apps\\Discord\\a.exe", "shell:AppsFolder\\a.exe", "Discord.exe", ""] {
            assert!(!ok(PIN, path, &[]), "{path}");
        }
        // pins that are no full path to an exe
        for cmd in ["@files", "Update.exe", "shell:AppsFolder\\Discord", "C:\\Apps\\Discord\\Discord.lnk", ""] {
            assert!(!ok(cmd, main, &[]), "{cmd}");
        }
        // folders that everybody shares
        assert!(!ok("C:\\setup.exe", main, &[]));
        assert!(!ok("C:\\Windows\\a.exe", "C:\\Windows\\b.exe", &[]) && !ok("C:\\WINDOWS\\System32\\a.exe", "C:\\Windows\\System32\\b.exe", &[]));
    }

    #[test]
    fn a_pin_takes_in_what_it_started() {
        let pin = |c: &str| PinnedApp { name: c.into(), command: c.into() };
        let (up, other) = ("C:\\Apps\\D\\Update.exe", "C:\\Apps\\D\\Other.exe");
        let mut cfg = Config { pinned: vec![pin(up), pin(other)], ..Config::default() };
        let click = |c: &str| HashMap::from([(c.to_string(), Launch { at: 0.0, wins: vec![], front: 0, seen: None })]);
        let counts = |cfg: &Config, w: &[Win], h: &Homes| items(cfg, w, 0, h).iter().filter(|i| matches!(i.kind, Kind::Pin(_) | Kind::Run)).map(|i| i.wins.len()).collect::<Vec<_>>();
        let (splash, main, zed) = (app(1, "C:\\Apps\\D\\Splash.exe"), app(2, "C:\\Apps\\D\\app\\D.exe"), app(3, "C:\\zed.exe"));
        let mut h = Homes::new();
        // nothing was clicked
        take_in(&mut h, &cfg.pinned, &HashMap::new(), &[main.clone()]);
        assert_eq!(counts(&cfg, &[main.clone()], &h), [0, 0, 1]);
        // the splash, then the app; a stranger stays by itself
        take_in(&mut h, &cfg.pinned, &click(up), &[splash.clone(), zed.clone()]);
        take_in(&mut h, &cfg.pinned, &click(up), &[splash.clone(), zed.clone(), main.clone()]);
        assert_eq!(counts(&cfg, &[splash, zed, main.clone()], &h), [2, 0, 1]);
        // another pin of the same folder does not take it away
        take_in(&mut h, &cfg.pinned, &click(other), &[main.clone()]);
        assert_eq!(counts(&cfg, &[main.clone()], &h), [1, 0]);
        // a window that has its pin is left there
        take_in(&mut h, &cfg.pinned, &click(up), &[app(4, other)]);
        assert_eq!(counts(&cfg, &[app(4, other)], &h), [0, 1]);
        // and the program's own pin comes first
        cfg.pinned.push(pin(&main.icon));
        assert_eq!(counts(&cfg, &[main], &h), [0, 0, 1]);
    }

    #[test]
    fn windows_join_their_pin_and_stay_in_place() {
        let cfg = Config::default();
        let a = items(&cfg, &[win(9, "zed.exe", 0), win(3, "chrome.exe", 0), win(5, "zed.exe", 0), win(7, "other.exe", 1)], 0, &Homes::new());
        let b = items(&cfg, &[win(5, "zed.exe", 0), win(9, "zed.exe", 0), win(3, "chrome.exe", 0)], 0, &Homes::new());
        let names = |v: &[Item]| v.iter().map(|i| (i.icon.clone(), i.wins.len())).collect::<Vec<_>>();
        assert_eq!(names(&a), names(&b));
        assert_eq!(a.iter().find(|i| i.icon == "@browser").unwrap().wins.len(), 1);
        assert_eq!(a.iter().find(|i| i.icon == "C:\\zed.exe").unwrap().wins.len(), 2);
        assert!(!a.iter().any(|i| i.icon.contains("other")));
    }
}
