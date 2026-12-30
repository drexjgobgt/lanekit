//! The arrow in the Dock: a list of what is running, with and without a window.
//! Which programs have a tray icon is read from Windows' own list of them; nothing
//! is put into Explorer. An app's own tray menu opens from here too, see traymenu.rs.

use crate::widgets::Touch as _;
use crate::motion::{self, enter, nth, Feel};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr};
use crate::wm::{self, Action, Win};
use crate::{overlay, platform as p, shared};
use egui::{pos2, vec2, Align2, CornerRadius, Id, Key, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Prog {
    pub name: String,
    /// full path of the program, also what stops it
    pub path: String,
    pub icon: String,
    pub mem: u64,
    /// its icon is in the tray now and has a menu
    pub menu: bool,
    /// empty: it runs in the background
    pub wins: Vec<Win>,
}

static LIST: Mutex<Option<Arc<Vec<Prog>>>> = Mutex::new(None);
/// The arrow on the screen, in pixels.
pub static ARROW: Mutex<p::Rect> = Mutex::new(p::Rect { l: 0, t: 0, r: 0, b: 0 });

/// Known folders that Windows writes as an id.
pub fn full_path(s: &str) -> String {
    let env = |n: &str| std::env::var(n).unwrap_or_default();
    for (id, to) in [
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", env("ProgramW6432")),
        ("{905E63B6-C1BF-494E-B29C-65B732D3D21A}", env("ProgramFiles")),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", env("ProgramFiles(x86)")),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", env("SystemRoot") + "\\System32"),
        ("{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}", env("SystemRoot") + "\\SysWOW64"),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", env("SystemRoot")),
    ] {
        if let Some(rest) = s.strip_prefix(id) {
            return to + rest;
        }
    }
    s.to_string()
}
/// Parts of Windows itself have tray icons too; those are not apps.
fn is_app(path: &str) -> bool {
    let l = path.to_lowercase();
    let file = l.rsplit('\\').next().unwrap_or("");
    let win = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    !file.is_empty() && file != "lanekit.exe" && (!l.starts_with(&format!("{win}\\")) || file == "securityhealthsystray.exe")
}
/// The package of a Store app, from its folder: `Name_1.2.0_x64__key` is `Name_key`.
pub fn family(path: &str) -> Option<String> {
    let l = path.to_lowercase();
    let dir = l.split("\\windowsapps\\").nth(1)?.split('\\').next()?;
    let (name, key) = (dir.split('_').next()?, dir.rsplit('_').next()?);
    (dir.matches('_').count() >= 3).then(|| format!("{name}_{key}"))
}

fn scan(wins: &[Win]) -> Vec<Prog> {
    let mut icons = p::tray_programs();
    icons.iter_mut().for_each(|i| i.path = full_path(&i.path));
    icons.retain(|i| is_app(&i.path));
    let mut tray: Vec<String> = icons.iter().map(|i| i.path.clone()).collect();
    tray.sort_by_key(|s| s.to_lowercase());
    tray.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    // one entry per app that has windows
    let mut out: Vec<Prog> = vec![];
    for w in wins {
        match out.iter_mut().find(|x| x.icon == w.icon) {
            Some(x) => x.wins.push(w.clone()),
            None => out.push(Prog { name: String::new(), path: p::exe_path(w.hwnd), icon: w.icon.clone(), mem: 0, menu: false, wins: vec![w.clone()] }),
        }
    }
    let file = |s: &str| s.rsplit('\\').next().unwrap_or(s).to_lowercase();
    let want: Vec<String> = tray.iter().map(|s| file(s)).chain(out.iter().map(|x| file(&x.path))).collect();
    let mut mem: HashMap<String, u64> = HashMap::new();
    let mut running = vec![];
    for (pid, path, m) in p::processes(|n| want.iter().any(|w| w == n)) {
        *mem.entry(path.to_lowercase()).or_default() += m;
        running.push((pid, path.to_lowercase()));
    }
    let menus = crate::traymenu::with_menu(&icons, &running);
    for t in tray {
        if mem.contains_key(&t.to_lowercase()) && !out.iter().any(|x| x.path.eq_ignore_ascii_case(&t)) {
            out.push(Prog { name: String::new(), path: t.clone(), icon: t, mem: 0, menu: false, wins: vec![] });
        }
    }
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut names = NAMES.lock().unwrap();
    let names = names.get_or_insert_with(HashMap::new);
    for x in &mut out {
        x.menu = menus.contains(&x.path.to_lowercase());
        x.mem = mem.get(&x.path.to_lowercase()).copied().unwrap_or(0);
        x.name = names.entry(x.path.clone()).or_insert_with(|| {
            let f = file(&x.path);
            p::file_description(&x.path).unwrap_or_else(|| f.trim_end_matches(".exe").to_string())
        }).clone();
        if file(&x.path) == "securityhealthsystray.exe" {
            x.name = tr("Keamanan Windows", "Windows Security").into();
        }
        if let ([w], true) = (x.wins.as_slice(), file(&x.path) == "applicationframehost.exe") {
            x.name = w.title.clone(); // Store apps share one host
        }
    }
    order(&mut out);
    out
}
/// The background first, the largest on top; then apps with windows, in a fixed order.
fn order(l: &mut [Prog]) {
    l.sort_by(|a, b| (!a.wins.is_empty()).cmp(&!b.wins.is_empty()).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

/// Look again, away from the screen's thread.
pub fn look() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if shared::is_demo() || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let wins = shared::get().wins.clone();
        let l = scan(&wins);
        *LIST.lock().unwrap() = Some(Arc::new(l));
        BUSY.store(false, Ordering::SeqCst);
        crate::pulse::repaint(crate::OVERLAY_ID);
    });
}
/// Names and sizes for `--cmd state`.
pub fn known() -> Vec<(String, usize, bool)> {
    LIST.lock().unwrap().as_ref().map(|l| l.iter().map(|x| (x.path.clone(), x.wins.len(), x.menu)).collect()).unwrap_or_default()
}
/// The three dots as they are on the screen, in pixels, for the live test.
pub static DOTS: Mutex<p::Rect> = Mutex::new(p::Rect { l: 0, t: 0, r: 0, b: 0 });

/// The app's own tray menu, at the pointer.
fn menu(x: &Prog) {
    let name = x.name.clone();
    crate::traymenu::open(&x.path, || shared::dismiss_now(true), move || {
        wm::push_ui(wm::UiEvent::Badge(if tr("a", "b") == "a" { format!("{name} tidak membagikan menunya") } else { format!("{name} does not share its menu") }));
        look();
    });
}
pub fn demo(l: Vec<Prog>) {
    *LIST.lock().unwrap() = Some(Arc::new(l));
}

pub fn size(b: u64) -> String {
    let mb = b as f64 / 1048576.0;
    let s = if mb >= 1000.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{:.0} MB", mb.max(1.0)) };
    if tr("a", "b") == "a" { s.replace('.', ",") } else { s }
}

fn start(x: &Prog) {
    if let Some(w) = x.wins.first() {
        return wm::send(Action::Focus(w.hwnd));
    }
    let store = family(&x.path).and_then(|f| shared::get().apps.iter().find(|a| a.target.to_lowercase().contains(&f)).map(|a| a.target.clone()));
    let what = if x.path.to_lowercase().ends_with("securityhealthsystray.exe") { "windowsdefender:".to_string() } else { store.unwrap_or_else(|| x.path.clone()) };
    std::thread::spawn(move || {
        if !p::launch_with(&what, "") {
            wm::push_ui(wm::UiEvent::Badge(tr("Tidak bisa dibuka", "Could not open").into()));
        }
    });
}
fn stop(x: &Prog) {
    if !x.wins.is_empty() {
        return x.wins.iter().for_each(|w| wm::send(Action::Close(w.hwnd)));
    }
    let x = x.clone();
    std::thread::spawn(move || {
        let file = x.path.rsplit('\\').next().unwrap_or("").to_lowercase();
        let pids: Vec<u32> = p::processes(|n| n == file).into_iter().filter(|q| q.1.eq_ignore_ascii_case(&x.path)).map(|q| q.0).collect();
        let ok = pids.into_iter().fold(true, |ok, pid| p::end_process(pid) && ok);
        if !ok {
            wm::push_ui(wm::UiEvent::Badge(tr("Aplikasi ini dilindungi Windows", "Windows protects this app").into()));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        look();
    });
}

#[derive(Default)]
struct State {
    sel: Option<usize>,
    /// the cross was pressed once
    sure: Option<String>,
    scroll: f32,
    looked: f64,
}
static ST: Mutex<Option<State>> = Mutex::new(None);
pub fn reset() {
    *ST.lock().unwrap() = None;
    look();
}

const ROW: f32 = 50.0;
const HEAD: f32 = 30.0;
const WIDE: f32 = 348.0;

pub fn paint(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    let mut g = ST.lock().unwrap();
    let st = g.get_or_insert_with(State::default);
    let list = LIST.lock().unwrap().clone();
    let ready = list.is_some();
    let list = list.unwrap_or_default();
    let (cfg, live) = (shared::get().cfg.clone(), !shared::is_demo());
    let now = ctx.input(|i| i.time);
    if live {
        // sizes change while you look at them
        if now - st.looked > 2.0 {
            st.looked = now;
            look();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(2100));
    }
    let scr = ctx.screen_rect();
    let a = enter();
    let c = pal();
    let pa = ui.painter().clone();

    // ---- where: at the arrow, or where the Dock would be
    let ppp = ctx.pixels_per_point();
    let m = p::primary_monitor().0;
    let r = *ARROW.lock().unwrap();
    let to = |x: i32, y: i32| scr.min + vec2((x - m.l) as f32, (y - m.t) as f32) / ppp;
    let known = r.r > r.l && cfg.dock_enabled && live;
    let arrow = if known { Rect::from_min_max(to(r.l, r.t), to(r.r, r.b)) } else {
        Rect::from_center_size(match cfg.dock_position.as_str() { "left" => pos2(scr.left() + 36.0, scr.center().y), "right" => pos2(scr.right() - 36.0, scr.center().y), _ => pos2(scr.center().x, scr.bottom() - 40.0) }, Vec2::splat(36.0))
    };
    let back = list.iter().filter(|x| x.wins.is_empty()).count();
    let front = list.len() - back;
    let none = if back == 0 { ROW } else { 0.0 };
    let inner = 8.0 + HEAD + back as f32 * ROW + none + if front > 0 { HEAD + 8.0 + front as f32 * ROW } else { 0.0 };
    const TOP: f32 = 54.0;
    const FOOT: f32 = 44.0;
    let body = inner.min(scr.height() * 0.62 - TOP - FOOT);
    let want = TOP + body + FOOT;
    let h = motion::value(ctx, Id::new("trayh"), want, Feel::Normal, age < 0.05 || !ready);
    let (box_, from) = match cfg.dock_position.as_str() {
        "left" => { let y = (arrow.center().y - h / 2.0).clamp(12.0, scr.bottom() - h - 12.0); (Rect::from_min_size(pos2(arrow.right() + 24.0, y), vec2(WIDE, h)), vec2(-1.0, 0.0)) }
        "right" => { let y = (arrow.center().y - h / 2.0).clamp(12.0, scr.bottom() - h - 12.0); (Rect::from_min_size(pos2(arrow.left() - 24.0 - WIDE, y), vec2(WIDE, h)), vec2(1.0, 0.0)) }
        _ => { let x = (arrow.center().x - WIDE / 2.0).clamp(12.0, scr.right() - WIDE - 12.0); (Rect::from_min_size(pos2(x, arrow.top() - 24.0 - h), vec2(WIDE, h)), vec2(0.0, 1.0)) }
    };
    // it grows out of the arrow and goes back into it
    let tip = arrow.center() - from * (arrow.height() / 2.0 + 10.0);
    let k = 0.55 + 0.45 * a;
    let near = |q: egui::Pos2| tip + (q - tip) * k;
    let r = Rect::from_min_max(near(box_.min), near(box_.max));
    theme::shadow(&pa, r, 18, (165.0 * a) as u8);
    // the small tip that points at the arrow
    let side = vec2(from.y, from.x) * 9.0;
    let base = match cfg.dock_position.as_str() { "left" => pos2(r.left(), arrow.center().y), "right" => pos2(r.right(), arrow.center().y), _ => pos2(arrow.center().x.clamp(r.left() + 28.0, r.right() - 28.0), r.bottom()) };
    pa.add(egui::Shape::convex_polygon(vec![base - side - from, base + from * 8.0, base + side - from], alpha(c.shell, a), Stroke::NONE));
    pa.rect(r, CornerRadius::same(18), alpha(c.shell, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
    let clip = pa.with_clip_rect(r.shrink(1.0));

    // ---- keys
    let n = list.len();
    let (mut go, mut del, mut own, mut quit) = (None, None, None, false);
    ctx.input(|i| {
        if n > 0 {
            if i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::Tab) && !i.modifiers.shift { st.sel = Some(st.sel.map_or(0, |s| (s + 1) % n)) }
            if i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::Tab) && i.modifiers.shift { st.sel = Some(st.sel.map_or(n - 1, |s| (s + n - 1) % n)) }
            if i.key_pressed(Key::Enter) { go = st.sel }
            if i.key_pressed(Key::Delete) { del = st.sel }
        }
        quit = i.key_pressed(Key::Escape);
        st.scroll -= i.raw_scroll_delta.y;
    });
    st.sel = st.sel.filter(|s| *s < n);

    // ---- head
    let o = r.min;
    let total: u64 = list.iter().map(|x| x.mem).sum();
    pa.text(o + vec2(20.0, 28.0), Align2::LEFT_CENTER, tr("Sedang berjalan", "Running now"), semi(16.0), alpha(c.text, a));
    if n > 0 {
        let g = pa.layout_no_wrap(size(total), semi(11.0), alpha(c.sub, a));
        let q = Rect::from_center_size(pos2(r.right() - 20.0 - g.size().x / 2.0 - 8.0, o.y + 28.0), g.size() + vec2(18.0, 8.0));
        pa.rect_filled(q, CornerRadius::same(11), alpha(c.shell_card, a)); // pill
        pa.galley(q.center() - g.size() / 2.0, g, c.sub);
    }

    // ---- rows
    let area = Rect::from_min_max(pos2(r.left(), r.top() + TOP), pos2(r.right(), r.bottom() - FOOT));
    let far = (inner - area.height()).max(0.0);
    if let (Some(s), true) = (st.sel, ctx.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::Tab))) {
        let y = HEAD + s as f32 * ROW + if s >= back { none + HEAD + 8.0 } else { 0.0 };
        st.scroll = st.scroll.max(y + ROW - area.height()).min(y - HEAD);
    }
    st.scroll = st.scroll.clamp(0.0, far);
    let scroll = motion::value(ctx, Id::new("trays"), st.scroll, Feel::Quick, age < 0.05);
    let rows = pa.with_clip_rect(area.intersect(r.shrink(1.0)));
    let mut y = area.top() - scroll;
    let title = |y: f32, t: &str, k: usize, a: f32| {
        let w = theme::text(&rows, pos2(r.left() + 20.0, y + 14.0), Align2::LEFT_CENTER, t, semi(10.0), alpha(c.sub, a), 260.0);
        rows.text(pos2(r.left() + 28.0 + w, y + 14.0), Align2::LEFT_CENTER, k.to_string(), semi(10.0), alpha(c.sub, 0.7 * a));
    };
    let shown = ((area.height() / ROW) as usize).max(1);
    // nearest to the arrow first
    let late = |i: usize| nth(a, if from.y > 0.0 { shown.saturating_sub(i) } else { i } / 2);
    title(y, tr("DI LATAR BELAKANG", "IN THE BACKGROUND"), back, late(0));
    y += HEAD;
    if back == 0 {
        let t = if ready { tr("Tidak ada aplikasi di latar belakang", "Nothing runs in the background") } else { tr("Melihat apa yang berjalan…", "Looking at what is running…") };
        rows.text(pos2(r.left() + 20.0, y + 18.0), Align2::LEFT_CENTER, t, reg(12.0), alpha(c.sub, late(1)));
        y += ROW;
    }
    let mut hit = false;
    let busy = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    for (i, x) in list.iter().enumerate() {
        if i == back {
            y += 8.0;
            title(y, tr("PUNYA JENDELA", "WITH WINDOWS"), front, late(i + 1));
            y += HEAD;
        }
        let row = Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(r.width() - 16.0, ROW));
        y += ROW;
        if row.bottom() < area.top() || row.top() > area.bottom() {
            continue;
        }
        let a = late(i + 1);
        let res = ui.touch(row.intersect(area), Id::new(("tray", &x.path, &x.icon)), Sense::click());
        let over = res.contains_pointer();
        if over && busy && st.sel != Some(i) {
            st.sel = Some(i);
            st.sure = None;
        }
        let on = st.sel == Some(i);
        let lit = motion::value(ctx, Id::new(("trayl", &x.path, &x.icon)), on as u8 as f32, Feel::Quick, age < 0.05);
        if lit > 0.0 {
            rows.rect_filled(row, CornerRadius::same(10), alpha(c.raised, a * lit));
        }
        let q = row.translate(from * (1.0 - a) * 10.0);
        overlay::win_icon(ctx, &rows, Rect::from_center_size(pos2(q.left() + 28.0, q.center().y), Vec2::splat(32.0)), &x.icon, &x.name, a);
        let sure = st.sure.as_deref() == Some(&x.path);
        let bw = if sure { 86.0 } else { 28.0 };
        let dots = x.menu && !sure;
        let b = Rect::from_center_size(pos2(row.right() - 10.0 - bw / 2.0, row.center().y), vec2(bw, 28.0));
        let room = q.width() - 64.0 - if on { bw + 18.0 + if dots { 34.0 } else { 0.0 } } else { 14.0 };
        theme::text(&rows, pos2(q.left() + 54.0, q.center().y - 9.0), Align2::LEFT_CENTER, &x.name, semi(12.0), alpha(c.text, a), room);
        let what = match x.wins.as_slice() {
            _ if on && x.menu && crate::traymenu::asking(&x.path) => tr("membuka menunya…", "opening its menu…").to_string(),
            [] if on => tr("klik untuk membuka", "click to open").to_string(),
            [] => String::new(),
            [w] => format!("Desktop {}{}", w.desktop + 1, if w.minimized { tr(" · diminimize", " · minimized") } else { "" }),
            l => format!("{} {}", l.len(), tr("jendela", "windows")),
        };
        theme::text(&rows, pos2(q.left() + 54.0, q.center().y + 9.0), Align2::LEFT_CENTER, &[if x.mem > 0 { size(x.mem) } else { String::new() }, what].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "), reg(11.0), alpha(c.sub, a), room);
        if on && dots {
            let m0 = p::primary_monitor().0;
            let m = b.translate(vec2(-34.0, 0.0));
            let mr = ui.touch(m.intersect(area), Id::new(("traym", &x.path, &x.icon)), Sense::click());
            let hot = mr.contains_pointer() || crate::traymenu::asking(&x.path);
            rows.rect_filled(m, CornerRadius::same(14), alpha(if hot { c.fill } else { c.shell_card }, a * lit));
            for k in [-5.0, 0.0, 5.0] {
                rows.circle_filled(m.center() + vec2(k, 0.0), 1.6, alpha(if hot { egui::Color32::WHITE } else { c.sub }, a * lit));
            }
            let px = |q: egui::Pos2| ((q - scr.min) * ppp).to_pos2();
            let (s, e) = (px(m.min), px(m.max));
            *DOTS.lock().unwrap() = crate::platform::Rect { l: s.x as i32 + m0.l, t: s.y as i32 + m0.t, r: e.x as i32 + m0.l, b: e.y as i32 + m0.t };
            if mr.clicked() {
                (own, hit) = (Some(i), true);
            }
        }
        if res.secondary_clicked() && x.menu {
            (own, hit) = (Some(i), true);
        }
        if on {
            let br = ui.touch(b.intersect(area), Id::new(("trayx", &x.path, &x.icon)), Sense::click());
            let hot = br.contains_pointer();
            rows.rect_filled(b, CornerRadius::same(14), if sure || hot { alpha(theme::hex(0xD23B33), a * lit) } else { alpha(c.shell_card, a * lit) });
            let fg = alpha(if sure || hot { egui::Color32::WHITE } else { c.sub }, a * lit);
            if sure { rows.text(b.center(), Align2::CENTER_CENTER, tr("Tutup paksa", "Force quit"), semi(11.0), fg); } else { theme::icon(&rows, b.center(), ic::CLOSE, 9.0, fg); }
            if br.clicked() {
                (del, hit) = (Some(i), true);
            }
        }
        if res.clicked() && del != Some(i) && own != Some(i) {
            (go, hit) = (Some(i), true);
        }
    }

    // ---- foot
    pa.hline(r.x_range(), r.bottom() - FOOT, Stroke::new(1.0_f32, alpha(c.border, a)));
    let t = tr("Buka Task Manager", "Open Task Manager");
    let g = clip.layout_no_wrap(t.into(), semi(12.0), alpha(c.text, a));
    let b = Rect::from_min_size(pos2(r.left() + 10.0, r.bottom() - FOOT + 7.0), vec2(g.size().x + 46.0, FOOT - 14.0));
    let res = ui.touch(b, Id::new("traytm"), Sense::click());
    if res.hovered() {
        clip.rect_filled(b, CornerRadius::same(10), alpha(c.raised, a));
    }
    theme::icon(&clip, b.left_center() + vec2(18.0, 0.0), ic::PULSE, 13.0, alpha(c.sub, a));
    clip.galley(b.left_center() + vec2(34.0, -g.size().y / 2.0), g, c.text);
    let mut key = clip.clone();
    key.multiply_opacity(a);
    theme::keycap(&key, pos2(r.right() - 16.0, b.center().y), "Esc", c.dark);
    if res.clicked() {
        shared::dismiss(false);
        std::thread::spawn(|| p::launch_with("taskmgr.exe", ""));
        return;
    }

    if !hit && ctx.input(|i| i.pointer.any_click()) && !r.contains(ctx.pointer_latest_pos().unwrap_or_default()) {
        quit = true;
    }
    if let Some(x) = own.and_then(|i| list.get(i)) {
        if live {
            menu(x);
        }
        ctx.request_repaint();
    } else if let Some(x) = del.and_then(|i| list.get(i)) {
        // a window can ask to save; a program without one is simply ended, so ask first
        if x.wins.is_empty() && st.sure.as_deref() != Some(&x.path) {
            st.sure = Some(x.path.clone());
        } else {
            st.sure = None;
            stop(x);
            st.looked = now - 1.5;
        }
        ctx.request_repaint();
    } else if let Some(x) = go.and_then(|i| list.get(i)) {
        shared::dismiss(false);
        start(x);
    } else if quit {
        shared::dismiss(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_packages() {
        let f = |s: &str| family(&format!("C:\\Program Files\\WindowsApps\\{s}\\App.exe"));
        assert_eq!(f("5319275A.WhatsAppDesktop_2.2587.10.0_x64__cv1g1gvanyjgm").as_deref(), Some("5319275a.whatsappdesktop_cv1g1gvanyjgm"));
        assert_eq!(f("Odd"), None);
        assert_eq!(family("C:\\Tools\\App.exe"), None);
    }
    #[test]
    fn parts_of_windows_are_not_apps() {
        let w = std::env::var("SystemRoot").unwrap();
        assert!(!is_app(&format!("{w}\\explorer.exe")) && !is_app(&format!("{w}\\System32\\rundll32.exe")) && !is_app("D:\\x\\LaneKit.exe"));
        assert!(is_app(&format!("{w}\\System32\\SecurityHealthSystray.exe")) && is_app("C:\\Program Files\\Steam\\steam.exe"));
    }
    #[test]
    fn known_folders() {
        assert_eq!(full_path("{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe"), format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap()));
        assert_eq!(full_path("D:\\a.exe"), "D:\\a.exe");
    }
    #[test]
    fn this_process_is_found_with_its_memory() {
        let me = std::env::current_exe().unwrap();
        let file = me.file_name().unwrap().to_string_lossy().to_lowercase();
        let l = p::processes(|n| n == file);
        let x = l.iter().find(|x| x.0 == std::process::id()).expect("found");
        assert!(x.1.to_lowercase().ends_with(&file) && x.2 > 100_000, "{x:?}");
    }
    #[test]
    fn background_comes_first() {
        let w = Win { hwnd: 1, title: "t".into(), exe: "b.exe".into(), icon: "b".into(), desktop: 0, minimized: false, frame: Default::default() };
        let x = |n: &str, wins: Vec<Win>| Prog { name: n.into(), path: n.into(), icon: n.into(), mem: 1, menu: false, wins };
        let mut l = vec![x("b", vec![w]), x("Z", vec![]), x("a", vec![])];
        order(&mut l);
        assert_eq!(l.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["a", "Z", "b"]);
    }
}
