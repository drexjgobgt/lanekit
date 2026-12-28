//! The app list (App Grid): every installed app over a soft picture of the
//! wallpaper. Kinds on top, what you use most first, letters at the side.

use crate::config::PinnedApp;
use crate::finder::{self, score};
use crate::icons::App;
use crate::motion::{self, enter, nth, Feel, Spring};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr};
use crate::remove::{self, Look, Way};
use crate::{dock, overlay, platform as p, shared};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Rect, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sort { All, Work, Web, Social, Create, Media, Games, Code, System }

/// The chips on top, in this order.
const SORTS: [(Sort, &str, &str, &str); 9] = [
    (Sort::All, "Semua", "All", ic::APPS),
    (Sort::Work, "Kerja", "Work", ic::EDIT),
    (Sort::Web, "Internet", "Internet", ic::GLOBE),
    (Sort::Social, "Sosial", "Social", ic::CHAT),
    (Sort::Create, "Kreatif", "Creative", ic::PALETTE),
    (Sort::Media, "Media", "Media", ic::MUSIC),
    (Sort::Games, "Game", "Games", ic::GAME),
    (Sort::Code, "Koding", "Code", ic::TERMINAL),
    (Sort::System, "Sistem", "System", ic::GEAR),
];

/// Words that tell the kind. One word must be a whole word of the name, several
/// words must appear side by side. The first kind that fits wins.
const WORDS: &[(Sort, &[&str])] = &[
    (Sort::Games, &["steam", "epic games", "roblox", "bloxstrap", "riot", "valorant", "league of legends", "minecraft", "xbox", "game", "games", "gaming", "genshin", "mumu", "mumuplayer", "bluestacks", "ldplayer", "solitaire", "origin", "ubisoft", "battle net", "geforce", "crosshair", "gog", "steamtools", "curseforge", "modrinth"]),
    (Sort::Code, &["visual studio", "code", "git", "github", "python", "node", "node js", "docker", "android studio", "terminal", "powershell", "command prompt", "developer", "roblox studio", "jetbrains", "intellij", "pycharm", "webstorm", "clion", "rider", "cursor", "windsurf", "antigravity", "postman", "xampp", "mysql", "sdk", "unity", "unity hub", "unreal", "wsl", "ubuntu", "debian", "claude", "codex", "arduino", "putty", "dev", "idle", "godot", "sublime", "vim", "t3", "ollama", "studio code"]),
    (Sort::Social, &["discord", "whatsapp", "telegram", "zoom", "teams", "slack", "skype", "line", "instagram", "linkedin", "messenger", "facebook", "tiktok", "twitter", "signal", "meet", "wechat"]),
    (Sort::Create, &["photoshop", "illustrator", "premiere", "after effects", "lightroom", "figma", "blender", "canva", "paint", "capcut", "davinci", "resolve", "obs", "obs studio", "gimp", "inkscape", "krita", "audacity", "clipchamp", "snipping tool", "maya", "3ds max", "cinema 4d", "substance", "affinity", "medal", "reaper", "fl studio", "ableton", "aseprite", "media encoder"]),
    (Sort::Media, &["spotify", "vlc", "media player", "music", "movies", "photos", "video", "camera", "sound recorder", "voice recorder", "netflix", "youtube", "disney", "itunes", "sonic", "mpc", "potplayer", "fdm", "equalizer", "wo mic"]),
    (Sort::Work, &["word", "excel", "powerpoint", "onenote", "office", "microsoft 365", "access", "publisher", "outlook", "mail", "calendar", "notion", "obsidian", "pdf", "acrobat", "foxit", "wps", "notepad", "sticky notes", "to do", "calculator", "docs", "sheets", "slides", "google drive", "onedrive", "dropbox", "evernote", "trello", "libreoffice", "clock", "copilot", "chatgpt", "gemini"]),
    (Sort::Web, &["chrome", "edge", "firefox", "brave", "opera", "vivaldi", "browser", "vpn", "warp", "cloudflare", "tailscale", "teamviewer", "anydesk", "download manager", "utorrent", "qbittorrent", "remote desktop", "tor", "arc", "weather", "maps", "news", "filezilla", "winscp", "phone link"]),
    (Sort::System, &["settings", "control panel", "task manager", "registry editor", "windows", "intel", "realtek", "nvidia", "amd", "security", "driver", "disk", "recovery", "defragment", "services", "file explorer", "run", "computer management", "event viewer", "system", "store", "microsoft store", "installer", "feedback hub", "get help", "quick assist", "tips", "compactgui", "translucenttb", "7 zip", "winrar", "administrative", "odbc", "iscsi", "memory diagnostic", "performance monitor", "resource monitor", "component services", "print management", "character map", "magnifier", "narrator", "on screen keyboard", "voice access", "live captions", "lanekit"]),
];

/// What kind of app this is. `All` means none of the kinds.
pub fn sort_of(a: &App) -> Sort {
    if a.kind == "Tool" {
        return Sort::System;
    }
    let name = format!(" {} ", a.name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    let mut best = (0, Sort::All);
    for (s, words) in WORDS {
        for w in *words {
            // the longest word that fits knows best: "roblox studio" over "roblox"
            if w.len() > best.0 && name.contains(&format!(" {w} ")) {
                best = (w.len(), *s);
            }
        }
    }
    best.1
}
/// The letter an app is filed under.
pub fn letter(name: &str) -> char {
    name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().next().unwrap_or(c)).filter(|c| c.is_ascii_uppercase()).unwrap_or('#')
}

/// Where a tile is now. Tiles glide when the list changes.
struct Spot { x: Spring, y: Spring, a: Spring, seen: u64 }

/// How much of the dark ground, and of what lies on it, is there. On the way out icons and
/// names go first: over the returning windows they would be a second picture.
#[derive(Clone, Copy, Default)]
struct Veil {
    leaving: bool,
    /// the way, the ground and the rest where it last turned round
    from: (f32, f32, f32),
    ground: f32,
    rest: f32,
}
impl Veil {
    fn go(&mut self, a: f32, leaving: bool) {
        if leaving != self.leaving {
            (self.leaving, self.from) = (leaving, (a, self.ground, self.rest));
        }
        let (was, ground, rest) = self.from;
        (self.ground, self.rest) = if leaving {
            let left = (a / was.max(0.001)).min(1.0);
            let k = (left / 0.6).min(1.0);
            (ground * k * k * (3.0 - 2.0 * k), rest * ((left - 0.6) / 0.4).max(0.0))
        } else {
            let k = if a >= 1.0 { 1.0 } else { ((a - was) / (1.0 - was)).max(0.0) };
            (ground + (1.0 - ground) * k, rest + (1.0 - rest) * k)
        };
    }
}

#[derive(Default)]
struct State {
    veil: Veil,
    sort: Option<Sort>,
    scroll: Spring,
    goal: f32,
    last: f64,
    frame: u64,
    spots: HashMap<String, Spot>,
    /// the arrow keys are in use: show where they are
    keys: bool,
    menu: Option<(App, egui::Pos2, f64)>,
    /// uninstall this one? And since when it asks
    ask: Option<(App, f64)>,
    query: String,
    kinds: HashMap<String, Sort>,
    was: Option<bool>,
}
static ST: Mutex<Option<State>> = Mutex::new(None);
/// Programs that run right now: Start Menu ids and exe names, in lower case.
static RUNS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// How the app that is asked about can be removed, once that is known.
static WAY: Mutex<Option<(String, Look)>> = Mutex::new(None);

/// For the tests: the app it asks about, and what would be removed.
pub fn asking() -> Option<(String, String)> {
    let a = ST.lock().unwrap().as_ref()?.ask.as_ref()?.0.clone();
    let w = WAY.lock().unwrap().clone().filter(|w| w.0 == a.target);
    Some((a.name, match w.map(|w| w.1) { Some(Look::Found(w)) => w.name().into(), x => format!("{x:?}") }))
}
fn ask(st: &mut State, a: &App, now: f64) {
    (st.ask, st.menu) = (Some((a.clone(), now)), None);
    if shared::is_demo() {
        *WAY.lock().unwrap() = Some((a.target.clone(), Look::Found(Way::Store { name: a.name.clone(), family: String::new(), full: String::new() })));
        return;
    }
    *WAY.lock().unwrap() = None;
    let a = a.clone();
    std::thread::spawn(move || {
        let l = remove::look(&a);
        *WAY.lock().unwrap() = Some((a.target, l));
        crate::pulse::repaint(crate::OVERLAY_ID);
    });
}

/// Called when the list is about to open.
pub fn reset() {
    let kinds = ST.lock().unwrap().take().map(|s| s.kinds).unwrap_or_default();
    *ST.lock().unwrap() = Some(State { kinds, ..Default::default() });
    if shared::is_demo() {
        return;
    }
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        crate::icons::com();
        let mut r = HashSet::new();
        let wins = shared::get().wins.clone();
        for w in &wins {
            r.insert(w.exe.to_lowercase());
            if let Some(i) = crate::icons::window_app_id(w.hwnd) {
                r.insert(i.to_lowercase());
            }
        }
        *RUNS.lock().unwrap() = Some(r);
        crate::pulse::repaint(crate::OVERLAY_ID);
        // apps that were installed or removed since the last look
        static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
        let due = LOOKED.lock().unwrap().is_none_or(|t| t.elapsed().as_secs() > 60);
        if due {
            std::thread::sleep(std::time::Duration::from_millis(600)); // not while it opens
            let new = crate::icons::installed();
            *LOOKED.lock().unwrap() = Some(Instant::now());
            let mut s = shared::get();
            if !new.is_empty() && *s.apps != new {
                s.apps = std::sync::Arc::new(new);
            }
            drop(s);
            crate::pulse::repaint(crate::OVERLAY_ID);
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

fn runs(a: &App) -> bool {
    let g = RUNS.lock().unwrap();
    let Some(r) = g.as_ref() else { return false };
    let id = a.target.rsplit("AppsFolder\\").next().unwrap_or(&a.target).to_lowercase();
    r.contains(&id) || id.ends_with(".exe") && r.contains(id.rsplit('\\').next().unwrap_or(&id))
}

/// Rows of tiles under headings: (heading, first tile, how many, top, app per tile).
struct Group { title: Option<String>, from: usize, n: usize, top: f32 }

const HEAD: f32 = 34.0;
pub const TILE: Vec2 = vec2(136.0, 124.0);

/// Place groups below each other. Returns their tops and the full height.
fn stack(parts: &[(Option<String>, usize)], cols: usize) -> (Vec<Group>, f32) {
    let (mut y, mut from, mut out) = (0.0, 0, vec![]);
    for (t, n) in parts {
        if t.is_some() {
            y += HEAD;
        }
        out.push(Group { title: t.clone(), from, n: *n, top: y });
        y += n.div_ceil(cols) as f32 * TILE.y + 14.0;
        from += n;
    }
    (out, y)
}
/// One step with an arrow key, over the edges of groups.
fn step(groups: &[Group], cols: usize, sel: usize, dx: i32, dy: i32) -> usize {
    let n: usize = groups.iter().map(|g| g.n).sum();
    if n == 0 {
        return 0;
    }
    if dx != 0 {
        return (sel as i32 + dx).clamp(0, n as i32 - 1) as usize;
    }
    let g = groups.iter().position(|g| sel < g.from + g.n).unwrap_or(0);
    let (row, col) = ((sel - groups[g].from) / cols, (sel - groups[g].from) % cols);
    let rows = |g: &Group| g.n.div_ceil(cols);
    let at = |g: &Group, row: usize| g.from + (row * cols + col).min(g.n - 1);
    match dy {
        d if d > 0 && row + 1 < rows(&groups[g]) => at(&groups[g], row + 1),
        d if d > 0 && g + 1 < groups.len() => at(&groups[g + 1], 0),
        d if d < 0 && row > 0 => at(&groups[g], row - 1),
        d if d < 0 && g > 0 => at(&groups[g - 1], rows(&groups[g - 1]) - 1),
        _ => sel,
    }
}

pub fn paint(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    let (mut q, mut sel, all, usage, cfg, leaving) = {
        let s = shared::get();
        (s.query.clone(), s.sel, s.apps.clone(), s.usage.clone(), s.cfg.clone(), s.ov.is_none())
    };
    let mut guard = ST.lock().unwrap();
    let st = guard.get_or_insert_with(State::default);
    let scr = ctx.screen_rect();
    st.veil.go(enter(), leaving);
    let Veil { ground, rest: a, .. } = st.veil;
    let pa = ui.painter().clone();
    let w = |v: f32| Color32::WHITE.gamma_multiply(v * a);
    st.frame += 1;
    let now = ctx.input(|i| i.time);
    let dt = motion::step(&mut st.last, now);
    let jump = age < 0.05 || st.frame < 3;
    if st.frame == 20 && shared::is_demo() && std::env::var_os("LANEKIT_ASK").is_some() {
        if let Some(x) = all.iter().find(|x| x.kind != "Tool") {
            ask(st, x, now);
        }
    }

    // ---- the wallpaper, out of focus
    if let Some(t) = crate::wallpaper::soft(ctx) {
        pa.image(t.id(), scr, theme::cover_uv(t.size_vec2(), scr), Color32::WHITE.gamma_multiply(ground));
        pa.rect_filled(scr, 0.0, Color32::from_black_alpha((132.0 * ground) as u8));
    } else {
        pa.rect_filled(scr, 0.0, Color32::from_black_alpha((222.0 * ground) as u8));
    }

    // ---- search field
    let field = Rect::from_center_size(pos2(scr.center().x, 58.0 - (1.0 - a) * 14.0), vec2(440.0, 44.0));
    pa.rect(field, CornerRadius::same(22), w(0.13), Stroke::new(1.0_f32, w(0.2)), egui::StrokeKind::Inside); // pill
    theme::icon(&pa, field.left_center() + vec2(24.0, 0.0), ic::SEARCH, 15.0, w(0.75));
    let q_before = q.clone();
    let e = egui::TextEdit::singleline(&mut q).id(Id::new("gq")).frame(false).font(reg(16.0)).text_color(Color32::WHITE).hint_text(egui::RichText::new(tr("Cari aplikasi", "Search apps")).color(Color32::WHITE.gamma_multiply(0.66)).font(reg(16.0))).vertical_align(egui::Align::Center);
    let typed = q_before;
    let res = ui.scope(|ui| {
        ui.multiply_opacity(a); // the cursor too
        ui.put(Rect::from_min_max(field.min + vec2(46.0, 5.0), field.max - vec2(44.0, 5.0)), e)
    }).inner;
    res.request_focus();
    let asks = st.ask.is_some();
    if asks {
        q = typed.clone(); // the question has the keyboard
    }
    let same = q == typed;
    let mut hit = false;
    if !q.is_empty() {
        let x = Rect::from_center_size(field.right_center() - vec2(24.0, 0.0), Vec2::splat(24.0));
        let r = ui.interact(x, Id::new("gx"), Sense::click());
        pa.circle_filled(x.center(), 10.0, w(if r.hovered() { 0.3 } else { 0.16 }));
        theme::icon(&pa, x.center(), ic::CLOSE, 8.0, w(1.0));
        if r.clicked() {
            q.clear();
            hit = true;
        }
    }
    let low = q.trim().to_lowercase();
    if low != st.query {
        st.query = low.clone();
        (sel, st.goal, st.keys, st.menu) = (0, 0.0, false, None);
    }

    // ---- what is in it
    if st.kinds.len() != all.len() {
        st.kinds = all.iter().map(|a| (a.target.clone(), sort_of(a))).collect();
    }
    let kind = |a: &App| st.kinds.get(&a.target).copied().unwrap_or(Sort::All);
    let sort = st.sort.unwrap_or(Sort::All);
    let mut tiles: Vec<&App> = vec![];
    let mut parts: Vec<(Option<String>, usize)> = vec![];
    if low.is_empty() {
        let mine: Vec<&App> = all.iter().filter(|a| if sort == Sort::All { a.kind != "Tool" } else { kind(a) == sort }).collect();
        if sort == Sort::All {
            let mut top: Vec<(u32, &App)> = mine.iter().filter_map(|a| Some((*usage.get(&a.target)?, *a))).collect();
            top.sort_by(|x, y| y.0.cmp(&x.0).then_with(|| x.1.name.cmp(&y.1.name)));
            top.truncate(COLS);
            if top.len() >= 3 {
                parts.push((Some(tr("Sering dipakai", "Most used").into()), top.len()));
                tiles.extend(top.iter().map(|t| t.1));
            }
            parts.push((Some(format!("{}  ·  {}", tr("Semua aplikasi", "All apps"), mine.len())), mine.len()));
        } else {
            let (_, id, en, _) = SORTS.iter().find(|s| s.0 == sort).unwrap();
            parts.push((Some(format!("{}  ·  {}", tr(id, en), mine.len())), mine.len()));
        }
        tiles.extend(mine);
    } else {
        let mut l: Vec<(f32, &App)> = all.iter().map(|a| (score(&a.name, &low), a)).filter(|x| x.0 > 0.0).map(|(s, a)| (s + (usage.get(&a.target).copied().unwrap_or(0) as f32 * 2.0).min(18.0), a)).collect();
        l.sort_by(|x, y| y.0.total_cmp(&x.0));
        if !l.is_empty() {
            parts.push((Some(tr("Hasil pencarian", "Results").into()), l.len()));
        }
        tiles.extend(l.iter().map(|x| x.1));
    }
    let n = tiles.len();
    const COLS: usize = 8;
    let cols = (((scr.width() - 190.0) / TILE.x) as usize).clamp(3, COLS);
    let (groups, tall) = stack(&parts, cols);

    // ---- chips
    let counts: Vec<usize> = SORTS.iter().map(|s| if s.0 == Sort::All { 1 } else { all.iter().filter(|a| kind(a) == s.0).count() }).collect();
    let shown: Vec<usize> = (0..SORTS.len()).filter(|i| counts[*i] > 0).collect();
    let dim = motion::value(ctx, Id::new("gdim"), if low.is_empty() { 1.0 } else { 0.55 }, Feel::Quick, jump);
    let widths: Vec<f32> = shown.iter().map(|i| pa.layout_no_wrap(tr(SORTS[*i].1, SORTS[*i].2).into(), semi(12.0), Color32::WHITE).size().x + 46.0).collect();
    let mut x = scr.center().x - (widths.iter().sum::<f32>() + 6.0 * (widths.len() - 1) as f32) / 2.0;
    let y = 106.0 - (1.0 - a) * 10.0;
    let mut chips = vec![];
    for cw in &widths {
        chips.push(Rect::from_min_size(pos2(x, y), vec2(*cw, 30.0)));
        x += cw + 6.0;
    }
    if let Some(k) = shown.iter().position(|i| SORTS[*i].0 == sort) {
        // the marker glides from chip to chip
        let l = motion::value(ctx, Id::new("gcl"), chips[k].left(), Feel::Normal, jump);
        let r = motion::value(ctx, Id::new("gcr"), chips[k].right(), Feel::Normal, jump);
        pa.rect_filled(Rect::from_min_max(pos2(l, y), pos2(r, y + 30.0)), CornerRadius::same(15), w(0.94 * dim)); // pill
    }
    let mut pick = None;
    for (i, r) in shown.iter().zip(&chips) {
        let s = &SORTS[*i];
        let on = s.0 == sort;
        let res = ui.interact(*r, Id::new(("chip", i)), Sense::click());
        let lit = motion::value(ctx, Id::new(("chl", i)), on as u8 as f32, Feel::Quick, jump);
        if !on {
            pa.rect_filled(*r, CornerRadius::same(15), w(if res.hovered() { 0.2 } else { 0.09 } * dim)); // pill
        }
        let fg = theme::mix(Color32::WHITE, theme::hex(0x15161A), lit).gamma_multiply(a * dim);
        theme::icon(&pa, r.left_center() + vec2(17.0, 0.0), s.3, 12.0, fg);
        pa.text(r.left_center() + vec2(31.0, -0.5), Align2::LEFT_CENTER, tr(s.1, s.2), semi(12.0), fg);
        if res.clicked() {
            pick = Some(s.0);
        }
    }

    // ---- keys and wheel
    let view = Rect::from_min_max(pos2(scr.left(), 150.0), pos2(scr.right(), scr.bottom() - 18.0));
    let far = (tall - view.height() + 26.0).max(0.0);
    let (mut go, mut quit) = (None, false);
    let menu_open = st.menu.is_some() || asks;
    let (mut yes, mut del) = (false, None);
    ctx.input(|i| {
        quit = i.key_pressed(Key::Escape);
        if asks {
            yes = i.key_pressed(Key::Enter);
            return;
        }
        let (mut dx, mut dy) = (0, 0);
        if i.key_pressed(Key::ArrowRight) { dx = 1 }
        if i.key_pressed(Key::ArrowLeft) { dx = -1 }
        if i.key_pressed(Key::ArrowDown) { dy = 1 }
        if i.key_pressed(Key::ArrowUp) { dy = -1 }
        if (dx, dy) != (0, 0) && n > 0 {
            sel = if st.keys || !low.is_empty() { step(&groups, cols, sel, dx, dy) } else { 0 };
            st.keys = true;
            st.menu = None;
            let g = groups.iter().find(|g| sel < g.from + g.n).unwrap();
            let top = g.top + ((sel - g.from) / cols) as f32 * TILE.y;
            st.goal = st.goal.clamp(top + TILE.y + 40.0 - view.height(), (top - HEAD - 6.0).max(0.0));
        }
        if i.key_pressed(Key::Tab) && low.is_empty() {
            let k = shown.iter().position(|i| SORTS[*i].0 == sort).unwrap_or(0);
            let k = if i.modifiers.shift { k + shown.len() - 1 } else { k + 1 } % shown.len();
            pick = Some(SORTS[shown[k]].0);
        }
        if i.key_pressed(Key::PageDown) { st.goal += view.height() * 0.85 }
        if i.key_pressed(Key::PageUp) { st.goal -= view.height() * 0.85 }
        if i.raw_scroll_delta.y != 0.0 {
            st.goal -= i.raw_scroll_delta.y * 2.4;
            st.menu = None;
        }
        if i.key_pressed(Key::Enter) && n > 0 { go = Some(sel.min(n - 1)) }
        // Delete that took a letter away was meant for the words
        if i.key_pressed(Key::Delete) && same && n > 0 && (st.keys || !low.is_empty()) { del = Some(sel.min(n - 1)) }
    });
    if let Some(s) = pick {
        hit = true;
        st.sort = Some(s);
        (sel, st.goal, st.keys, st.menu) = (0, 0.0, false, None);
        if !low.is_empty() {
            q.clear();
        }
    }
    st.goal = st.goal.clamp(0.0, far);
    if jump { st.scroll = Spring::at(st.goal) } else if !st.scroll.still(st.goal) {
        st.scroll.go(st.goal, Feel::Quick, dt);
        if (st.scroll.x - st.goal).abs() < 0.1 && st.scroll.v.abs() < 4.0 { st.scroll = Spring::at(st.goal) } else { ctx.request_repaint() }
    }
    let scroll = st.scroll.x;

    // ---- tiles
    let left = scr.center().x - cols as f32 * TILE.x / 2.0;
    let origin = pos2(left, view.top() + 8.0 - scroll);
    let clip = pa.with_clip_rect(view);
    // things fade out where the list ends, instead of being cut
    let top = 1.0 - (scroll / 30.0).clamp(0.0, 1.0); // nothing is hidden above yet
    let soft = |y: f32| ((y - view.top() + 6.0) / 34.0).clamp(top, 1.0) * ((view.bottom() + 8.0 - y) / 44.0).clamp(0.0, 1.0);
    for g in &groups {
        let y = origin.y + g.top - HEAD / 2.0;
        if let Some(t) = g.title.as_ref().filter(|_| y > view.top() - 20.0 && y < view.bottom() + 20.0) {
            clip.text(pos2(left + 14.0, y + 1.0), Align2::LEFT_CENTER, t, semi(12.0), w(0.72 * soft(y - 8.0)));
        }
    }
    let place = |i: usize| {
        let g = groups.iter().find(|g| i < g.from + g.n).unwrap();
        let k = i - g.from;
        (pos2(((k % cols) as f32 + 0.5) * TILE.x, g.top + ((k / cols) as f32 + 0.5) * TILE.y), g.from)
    };
    let mark = (st.keys || !low.is_empty()) && n > 0;
    if mark {
        let c = place(sel.min(n - 1)).0;
        let fresh = st.was != Some(true);
        let c = pos2(motion::value(ctx, Id::new("gmx"), c.x, Feel::Quick, fresh), motion::value(ctx, Id::new("gmy"), c.y, Feel::Quick, fresh));
        let r = Rect::from_center_size(origin + c.to_vec2(), TILE - vec2(12.0, 8.0));
        clip.rect(r, CornerRadius::same(18), w(0.16 * soft(r.center().y)), Stroke::new(1.0_f32, w(0.22 * soft(r.center().y))), egui::StrokeKind::Inside);
    }
    st.was = Some(mark);
    let ptr = ctx.pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0));
    let moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    let mut right = None;
    let mut bin = del.map(|i| tiles[i].clone());
    for (i, app) in tiles.iter().enumerate() {
        let (to, from) = place(i);
        let y = origin.y + to.y;
        let on = y > view.top() - TILE.y && y < view.bottom() + TILE.y;
        // an app can be in two groups at once
        let key = if from == 0 { app.target.clone() } else { format!("{}#", app.target) };
        if !on {
            st.spots.remove(&key);
            continue;
        }
        let fresh = !st.spots.get(&key).is_some_and(|s| s.seen + 1 >= st.frame);
        let s = st.spots.entry(key).or_insert_with(|| Spot { x: Spring::at(to.x), y: Spring::at(to.y), a: Spring::at(1.0), seen: 0 });
        if fresh || jump {
            // while scrolling a tile is simply there; after a change of the list it grows in
            let quiet = jump || (scroll - st.goal).abs() > 1.0 || st.frame < 4;
            (s.x, s.y, s.a) = (Spring::at(to.x), Spring::at(to.y), Spring::at(if quiet { 1.0 } else { 0.0 }));
        }
        s.seen = st.frame;
        for (v, goal, eps) in [(&mut s.x, to.x, 0.1), (&mut s.y, to.y, 0.1), (&mut s.a, 1.0, 0.004)] {
            if !v.still(goal) {
                v.go(goal, Feel::Normal, dt);
                if (v.x - goal).abs() < eps && v.v.abs() < eps * 40.0 { *v = Spring::at(goal) } else { ctx.request_repaint() }
            }
        }
        let c = origin + vec2(s.x.x, s.y.x);
        // from the middle of the screen outwards
        let ring = ((c.x - scr.center().x).abs() / TILE.x + (c.y - view.center().y).abs() / TILE.y) as usize;
        let a = nth(a, ring) * s.a.x * soft(c.y);
        let r = Rect::from_center_size(c, TILE - vec2(12.0, 8.0));
        let mut hov = false;
        if view.contains(c) && !menu_open {
            let res = ui.interact(r, Id::new(("app", i)), Sense::click());
            hov = res.hovered();
            if res.clicked() {
                hit = true;
                go = Some(i);
            }
            if res.secondary_clicked() {
                right = Some((*app).clone());
            }
        }
        if hov && moved {
            st.keys = false;
        }
        // a small bin in the corner of the tile under the pointer
        let can = app.kind != "Tool" && !menu_open;
        let corner = Rect::from_center_size(r.right_top() + vec2(-17.0, 17.0), Vec2::splat(26.0));
        let bres = (can && view.contains(c) && r.contains(ptr)).then(|| ui.interact(corner, Id::new(("bin", i)), Sense::click()));
        let over = bres.as_ref().is_some_and(|b| b.hovered());
        hov |= over;
        if bres.as_ref().is_some_and(|b| b.clicked()) {
            (hit, bin) = (true, Some((*app).clone()));
        }
        let up = motion::value(ctx, Id::new(("gh", &app.target, from)), hov as u8 as f32, Feel::Quick, jump);
        if up > 0.0 {
            clip.rect_filled(r, CornerRadius::same(18), Color32::WHITE.gamma_multiply(0.1 * up * a));
        }
        let size = 62.0 * (0.8 + 0.2 * a) * (1.0 + 0.07 * up);
        overlay::win_icon(ctx, &clip, Rect::from_center_size(c - vec2(0.0, 18.0), Vec2::splat(size)), &app.target, &app.name, a);
        if can && up > 0.01 {
            let k = up * a;
            clip.circle_filled(corner.center(), 12.0, if over { theme::hex(0xD23B33).gamma_multiply(k) } else { Color32::from_black_alpha(110).gamma_multiply(k) });
            theme::icon(&clip, corner.center(), ic::DELETE, 11.0, Color32::WHITE.gamma_multiply(k * if over { 1.0 } else { 0.85 }));
        }
        // the letters that were typed stand out
        name(&clip, c + vec2(0.0, 27.0), &app.name, &low, a, TILE.x - 26.0);
        if runs(app) {
            clip.circle_filled(c + vec2(0.0, 22.5), 2.2, theme::GREEN.gamma_multiply(a));
        }
    }
    let f = st.frame;
    st.spots.retain(|_, s| s.seen == f);

    // ---- nothing found
    if n == 0 && !asks {
        let c = view.center() - vec2(0.0, 60.0);
        if all.is_empty() {
            pa.text(c, Align2::CENTER_CENTER, tr("Memuat daftar aplikasi…", "Loading the app list…"), reg(16.0), w(0.75));
        } else {
            theme::icon(&pa, c - vec2(0.0, 42.0), ic::SEARCH, 34.0, w(0.4));
            pa.text(c, Align2::CENTER_CENTER, format!("{} “{}”", tr("Tidak ada aplikasi bernama", "No app called"), q.trim()), semi(16.0), w(0.95));
            let t = tr("Cari di jendela, setelan, dan folder", "Search windows, settings and folders");
            let g = pa.layout_no_wrap(t.into(), semi(12.0), w(1.0));
            let b = Rect::from_center_size(c + vec2(0.0, 40.0), g.size() + vec2(36.0, 18.0));
            let res = ui.interact(b, Id::new("gmore"), Sense::click());
            pa.rect_filled(b, CornerRadius::same(17), w(if res.hovered() { 0.24 } else { 0.14 })); // pill
            pa.galley(b.center() - g.size() / 2.0, g, w(1.0));
            if res.clicked() || ctx.input(|i| i.key_pressed(Key::Enter)) {
                finder::look_for(q.trim());
                return;
            }
        }
    }

    // ---- letters at the side
    if low.is_empty() && sort == Sort::All && far > 0.0 {
        let g = groups.last().unwrap();
        let mut first: Vec<(char, usize)> = vec![];
        for i in g.from..g.from + g.n {
            let l = letter(&tiles[i].name);
            if !first.iter().any(|f| f.0 == l) {
                first.push((l, i));
            }
        }
        first.sort_by_key(|f| if f.0 == '#' { '\0' } else { f.0 });
        let x = scr.right() - 38.0;
        let h = 18.0f32.min((view.height() - 30.0) / first.len().max(1) as f32);
        let top = view.center().y - h * first.len() as f32 / 2.0;
        let rail = Rect::from_min_size(pos2(x - 24.0, top - 6.0), vec2(48.0, h * first.len() as f32 + 12.0));
        let res = ui.interact(rail, Id::new("rail"), Sense::click_and_drag());
        let near = motion::value(ctx, Id::new("railn"), res.contains_pointer() as u8 as f32, Feel::Quick, jump);
        let row = |i: usize| g.top + ((i - g.from) / cols) as f32 * TILE.y;
        // the letter that is at the top of the list now
        let here = first.iter().rposition(|f| row(f.1) <= scroll + 60.0).unwrap_or(0);
        for (k, (l, i)) in first.iter().enumerate() {
            let y = top + (k as f32 + 0.5) * h;
            let z = dock::zoom((ptr.y - y).abs() / (h * 2.6)) * near;
            let on = k == here && scroll > 60.0;
            let col = if on { Color32::WHITE } else { Color32::from_white_alpha(170) };
            pa.text(pos2(x - 16.0 * z, y), Align2::CENTER_CENTER, l, egui::FontId::new(11.0 + 9.0 * z, semi(11.0).family), col.gamma_multiply(a * if on { 1.0 } else { 0.75 + 0.25 * z }));
            if res.is_pointer_button_down_on() && (ptr.y - y).abs() <= h / 2.0 {
                st.goal = (row(*i) - HEAD - 4.0).clamp(0.0, far);
                st.menu = None;
                ctx.request_repaint();
            }
        }
        if res.contains_pointer() || res.is_pointer_button_down_on() {
            hit = true;
        }
    }

    // ---- menu of one app
    if let Some(app) = right {
        hit = true;
        st.menu = Some((app, ptr, now));
    }
    if let Some((app, at, since)) = st.menu.clone() {
        let c = pal();
        let pinned = cfg.pinned.iter().any(|x| x.command == app.target);
        let mut rows = vec![(ic::RUN, tr("Buka", "Open")), (ic::PIN, if pinned { tr("Lepas dari Dock", "Remove from Dock") } else { tr("Pasang di Dock", "Keep in Dock") }), (ic::SHIELD, tr("Buka sebagai administrator", "Run as administrator"))];
        if app.kind != "Tool" {
            rows.push((ic::DELETE, tr("Copot aplikasi…", "Uninstall…")));
        }
        let k = if motion::small() { ((now - since) as f32 / 0.11).min(1.0) } else { 1.0 };
        if k < 1.0 {
            ctx.request_repaint();
        }
        let k = (1.0 - (1.0 - k).powi(3)) * a;
        let size = vec2(236.0, 12.0 + 34.0 * rows.len() as f32);
        let at = pos2(at.x.min(scr.right() - size.x - 10.0), at.y.min(scr.bottom() - size.y - 10.0));
        let r = Rect::from_min_size(at, size * vec2(1.0, 0.86 + 0.14 * k));
        theme::shadow(&pa, r, 14, (150.0 * k) as u8);
        pa.rect(r, CornerRadius::same(14), alpha(c.shell, k), Stroke::new(1.0_f32, alpha(c.border, k)), egui::StrokeKind::Inside);
        for (i, (g, t)) in rows.iter().enumerate() {
            let q = Rect::from_min_size(at + vec2(6.0, 6.0 + 34.0 * i as f32), vec2(size.x - 12.0, 34.0));
            let res = ui.interact(q, Id::new(("gmenu", i)), Sense::click());
            if res.hovered() {
                pa.rect_filled(q, CornerRadius::same(10), alpha(c.raised, k));
            }
            theme::icon(&pa, q.left_center() + vec2(18.0, 0.0), g, 13.0, alpha(c.sub, k));
            theme::text(&pa, q.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, t, reg(12.0), alpha(c.text, k), q.width() - 44.0);
            if res.clicked() {
                hit = true;
                st.menu = None;
                match i {
                    0 => go = tiles.iter().position(|t| t.target == app.target),
                    1 => {
                        let mut n = cfg.clone();
                        if pinned { n.pinned.retain(|x| x.command != app.target) } else { n.pinned.push(PinnedApp { name: app.name.clone(), command: app.target.clone() }) }
                        std::thread::spawn(move || shared::apply(&n));
                    }
                    3 => bin = Some(app.clone()),
                    _ => {
                        shared::dismiss(false);
                        let t = app.target.clone();
                        std::thread::spawn(move || p::run_as_admin(&t));
                    }
                }
            }
        }
        if quit || ctx.input(|i| i.pointer.any_pressed()) && !r.contains(ptr) && now > since {
            st.menu = None;
            (quit, hit) = (false, true);
        }
    } else if let Some((app, since)) = st.ask.clone() {
        let was = quit;
        quit = false;
        hit = true;
        match question(ctx, ui, &app, (now - since) as f32, a, yes) {
            _ if was => st.ask = None,
            Answer::Wait => {}
            Answer::No => st.ask = None,
            Answer::Yes(w) => {
                st.ask = None;
                shared::dismiss(false);
                remove::start(app, w);
            }
            Answer::Settings => {
                st.ask = None;
                shared::dismiss(false);
                std::thread::spawn(|| p::launch_with("ms-settings:appsfeatures", ""));
            }
        }
        if st.ask.is_none() {
            ctx.request_repaint();
        }
    } else if quit && !q.is_empty() {
        q.clear(); // first the words, then the list
        quit = false;
    }
    if let Some(x) = bin.filter(|x| x.kind != "Tool") {
        hit = true;
        ask(st, &x, now);
        ctx.request_repaint();
    }
    if !hit && !menu_open && ctx.input(|i| i.pointer.primary_clicked()) && !field.contains(ptr) {
        quit = true;
    }
    {
        let mut s = shared::get();
        s.query = q;
        s.sel = sel;
    }
    drop(guard);
    if let Some(app) = go.and_then(|i| tiles.get(i)) {
        finder::open_app(app);
    } else if quit {
        shared::dismiss(true);
    }
}

enum Answer { Wait, No, Yes(Way), Settings }
/// The card that asks before anything is removed. It names what would go.
fn question(ctx: &egui::Context, ui: &mut egui::Ui, app: &App, age: f32, a: f32, enter: bool) -> Answer {
    let c = pal();
    let scr = ctx.screen_rect();
    let pa = ui.painter().clone();
    let k = if motion::small() { (age / 0.14).min(1.0) } else { 1.0 };
    if k < 1.0 {
        ctx.request_repaint();
    }
    let k = (1.0 - (1.0 - k).powi(3)) * a;
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((120.0 * k) as u8));
    // the list behind it takes no clicks
    let back = ui.interact(scr, Id::new("askback"), Sense::click());
    let way = WAY.lock().unwrap().clone().filter(|w| w.0 == app.target).map(|w| w.1);
    let other = match &way { Some(Look::Found(w)) if remove::other_name(app, w) => Some(w.name().to_string()), _ => None };
    let r = Rect::from_center_size(scr.center() - vec2(0.0, 20.0 - 10.0 * k), vec2(400.0, if other.is_some() { 262.0 } else { 236.0 }));
    ui.interact(r, Id::new("askcard"), Sense::click());
    theme::shadow(&pa, r, 22, (170.0 * k) as u8);
    pa.rect(r, CornerRadius::same(22), alpha(c.shell, k), Stroke::new(1.0_f32, alpha(c.border, k)), egui::StrokeKind::Inside);
    let mid = |y: f32| pos2(r.center().x, r.top() + y);
    overlay::win_icon(ctx, &pa, Rect::from_center_size(mid(52.0), Vec2::splat(56.0)), &app.target, &app.name, k);
    let line = |y: f32, s: &str, f: egui::FontId, col: Color32| {
        let mut job = egui::text::LayoutJob::simple(s.into(), f, alpha(col, k), r.width() - 56.0);
        job.halign = egui::Align::Center;
        job.wrap.max_rows = 2;
        let g = pa.layout_job(job);
        pa.galley(mid(y), g, c.text);
    };
    let title = match &way {
        Some(Look::Fixed) => app.name.clone(),
        _ => format!("{} {}?", tr("Copot", "Uninstall"), app.name),
    };
    theme::text(&pa, mid(103.0), Align2::CENTER_CENTER, &title, semi(17.0), alpha(c.text, k), r.width() - 48.0);
    let body = match &way {
        None => tr("Mencari penghapusnya…", "Looking for its uninstaller…"),
        Some(Look::Found(Way::Program { .. })) => tr("Penghapus bawaan aplikasi ini akan dibuka.", "This opens the app's own uninstaller."),
        Some(Look::Found(Way::Store { .. })) => tr("Aplikasi dan datanya akan dihapus dari akun Windows ini.", "The app and its data will be removed from this Windows account."),
        Some(Look::Fixed) => tr("Ini bagian dari Windows atau dikunci, jadi tidak bisa dicopot.", "This is part of Windows or locked, so it cannot be uninstalled."),
        Some(Look::Unknown) => tr("LaneKit tidak menemukan penghapusnya. Cari aplikasinya di Setelan Windows.", "LaneKit found no uninstaller for it. Look for the app in Windows Settings."),
    };
    line(122.0, body, reg(12.5), c.sub);
    if let Some(o) = &other {
        theme::text(&pa, mid(174.0), Align2::CENTER_CENTER, &format!("{} {o}", tr("Yang dicopot:", "This removes:")), semi(12.5), alpha(theme::ORANGE, k), r.width() - 48.0);
    }
    let y = r.bottom() - 40.0;
    let (act, col) = match &way {
        Some(Look::Found(_)) => (Some(tr("Copot", "Uninstall")), theme::hex(0xD23B33)),
        Some(Look::Unknown) => (Some(tr("Buka Setelan", "Open Settings")), c.fill),
        _ => (None, c.accent),
    };
    let wide = r.width() - 48.0;
    let bw = if act.is_some() { (wide - 10.0) / 2.0 } else { wide };
    let button = |x: f32, id: &str, t: &str, fill: Color32, fg: Color32| {
        let b = Rect::from_min_size(pos2(x, y - 18.0), vec2(bw, 36.0));
        let res = ui.interact(b, Id::new(("ask", id)), Sense::click());
        pa.rect_filled(b, CornerRadius::same(12), alpha(if res.hovered() { theme::mix(fill, Color32::WHITE, 0.1) } else { fill }, k));
        pa.text(b.center(), Align2::CENTER_CENTER, t, semi(13.0), alpha(fg, k));
        res.clicked()
    };
    let no = button(r.left() + 24.0, "no", if matches!(way, Some(Look::Fixed)) { tr("Tutup", "Close") } else { tr("Batal", "Cancel") }, c.raised, c.text);
    let ok = act.is_some_and(|t| button(r.left() + 34.0 + bw, "yes", t, col, Color32::WHITE));
    // an Enter that was still on its way from the list does not count
    let ok = ok || enter && age > 0.3 && act.is_some();
    match way {
        Some(Look::Found(w)) if ok => Answer::Yes(w),
        Some(Look::Unknown) if ok => Answer::Settings,
        _ if no || back.clicked() && age > 0.2 => Answer::No,
        _ => Answer::Wait,
    }
}

/// The name of an app under `at`, centred, in at most two lines, with the typed part in white and the rest quieter.
fn name(pa: &egui::Painter, at: egui::Pos2, s: &str, q: &str, a: f32, max: f32) {
    let main = Color32::WHITE.gamma_multiply(0.96 * a);
    let found = (!q.is_empty()).then(|| s.to_lowercase().find(q)).flatten().filter(|i| s.is_char_boundary(*i) && s.is_char_boundary(i + q.len()));
    let mut job = egui::text::LayoutJob::default();
    let quiet = Color32::WHITE.gamma_multiply(if found.is_some() { 0.66 } else { 0.96 } * a);
    let f = |font, color| egui::TextFormat { font_id: font, color, ..Default::default() };
    match found {
        Some(i) => {
            job.append(&s[..i], 0.0, f(reg(12.0), quiet));
            job.append(&s[i..i + q.len()], 0.0, f(semi(12.0), main));
            job.append(&s[i + q.len()..], 0.0, f(reg(12.0), quiet));
        }
        None => job.append(s, 0.0, f(reg(12.0), quiet)),
    }
    job.wrap = egui::text::TextWrapping { max_width: max, max_rows: 2, ..Default::default() };
    job.halign = egui::Align::Center;
    let g = pa.layout_job(job);
    pa.galley(at, g, main);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_leave_before_the_ground_and_nothing_jumps() {
        let mut v = Veil::default();
        let mut go = |a: f32, leaving| { v.go(a, leaving); (v.ground, v.rest) };
        assert_eq!((go(0.0, false), go(0.5, false), go(1.0, false)), ((0.0, 0.0), (0.5, 0.5), (1.0, 1.0)));
        assert!(go(1.0, true).1 > 0.999);
        assert!(go(0.8, true).1 < 0.51);
        let (g, r) = go(0.59, true);
        assert!(g > 0.99 && r == 0.0);
        // opened again half way: on from what is there, up to all of it
        let (g, r) = go(0.3, true);
        assert_eq!(go(0.3, false), (g, r));
        let (g2, r2) = go(0.31, false);
        assert!(g2 > g && g2 < g + 0.02 && r2 > r && r2 < 0.02);
        assert_eq!(go(1.0, false), (1.0, 1.0));
        // closed before it was all there
        let mut v = Veil::default();
        v.go(0.4, false);
        v.go(0.4, true);
        assert!((v.ground - 0.4).abs() < 0.001 && (v.rest - 0.4).abs() < 0.001);
        v.go(0.0, true);
        assert_eq!((v.ground, v.rest), (0.0, 0.0));
    }
    fn app(n: &str) -> App {
        App { name: n.into(), target: n.into(), kind: "App" }
    }
    #[test]
    fn apps_go_to_the_right_kind() {
        for (n, s) in [("Google Chrome", Sort::Web), ("Roblox Player", Sort::Games), ("Roblox Studio", Sort::Code), ("Visual Studio Code", Sort::Code), ("Discord", Sort::Social), ("Adobe Photoshop 2024", Sort::Create), ("Spotify", Sort::Media), ("Excel", Sort::Work), ("Control Panel", Sort::System), ("Zebra Thing", Sort::All), ("Codec Pack", Sort::All)] {
            assert_eq!(sort_of(&app(n)), s, "{n}");
        }
        assert_eq!(sort_of(&App { kind: "Tool", ..app("Whatever") }), Sort::System);
    }
    #[test]
    fn letters() {
        assert_eq!((letter("anki"), letter("7-Zip"), letter("Émile"), letter("(Old) Paint")), ('A', '#', '#', 'O'));
    }
    #[test]
    fn arrow_keys_cross_groups() {
        let (g, _) = stack(&[(Some("a".into()), 5), (Some("b".into()), 20)], 8);
        assert_eq!(step(&g, 8, 2, 0, 1), 7); // same column in the next group
        assert_eq!(step(&g, 8, 7, 0, -1), 2);
        assert_eq!(step(&g, 8, 12, 0, -1), 4); // the short row ends earlier
        assert_eq!(step(&g, 8, 20, 0, 1), 24); // the last row is short too
        assert_eq!(step(&g, 8, 24, 0, 1), 24);
        assert_eq!(step(&g, 8, 4, 1, 0), 5);
        assert_eq!(step(&g, 8, 0, -1, 0), 0);
        assert_eq!(step(&[], 8, 0, 1, 0), 0);
    }
    #[test]
    fn groups_never_overlap() {
        let (g, h) = stack(&[(Some("a".into()), 8), (Some("b".into()), 17)], 8);
        assert!(g[1].top - HEAD >= g[0].top + TILE.y && h >= g[1].top + 3.0 * TILE.y);
    }
}
