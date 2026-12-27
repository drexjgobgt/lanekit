//! Search (Alt+Space), Run (Win+R), App Grid and clipboard history.
//! Search is also a command palette: apps, open windows, LaneKit actions,
//! settings, folders and sums, in one list.

use crate::config::Config;
use crate::shared::{self, ClipItem};
use crate::motion::{self, enter};
use crate::theme::{self, alpha, ic, pal, reg, semi, tr};
use crate::wm::{self, Action};
use crate::{hotkeys, overlay, platform as p};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Id, Key, Rect, Sense, Stroke, Vec2};

#[derive(Clone, Debug, PartialEq)]
enum Do {
    Launch(String),
    Act(Action),
    Focus(isize),
    Copy(String),
    Shell(String),
    Settings(usize),
}
#[derive(Clone, Debug)]
struct Hit {
    title: String,
    sub: String,
    tag: &'static str,
    /// icon key, or a glyph with its tile colours
    icon: Result<String, (u32, u32, &'static str)>,
    act: Do,
    score: f32,
}

/// How well `q` matches `name`: 0 = not at all.
pub fn score(name: &str, q: &str) -> f32 {
    let n = name.to_lowercase();
    if n == q {
        return 120.0;
    }
    if n.starts_with(q) {
        return 100.0 - n.len() as f32 * 0.2;
    }
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(q)) {
        return 80.0 - n.len() as f32 * 0.2;
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if q.len() > 1 && initials.starts_with(q) {
        return 70.0;
    }
    if n.contains(q) {
        return 55.0 - n.len() as f32 * 0.1;
    }
    // letters in order ("vscd" finds Visual Studio Code)
    let mut it = n.chars();
    if q.len() > 2 && q.chars().all(|c| it.any(|x| x == c)) {
        return 25.0 - n.len() as f32 * 0.1;
    }
    0.0
}

/// Sums typed into search: + - * / ^ % ( ) sqrt pi
pub fn calc(s: &str) -> Option<f64> {
    struct P<'a>(&'a [u8], usize);
    impl P<'_> {
        fn peek(&mut self) -> u8 {
            while self.0.get(self.1) == Some(&b' ') {
                self.1 += 1;
            }
            *self.0.get(self.1).unwrap_or(&0)
        }
        fn sum(&mut self) -> Option<f64> {
            let mut a = self.mul()?;
            loop {
                match self.peek() {
                    b'+' => { self.1 += 1; a += self.mul()? }
                    b'-' => { self.1 += 1; a -= self.mul()? }
                    _ => return Some(a),
                }
            }
        }
        fn mul(&mut self) -> Option<f64> {
            let mut a = self.unary()?;
            loop {
                match self.peek() {
                    b'*' => { self.1 += 1; a *= self.unary()? }
                    b'/' => { self.1 += 1; a /= self.unary()? }
                    _ => return Some(a),
                }
            }
        }
        fn unary(&mut self) -> Option<f64> {
            if self.peek() == b'-' {
                self.1 += 1;
                return Some(-self.unary()?);
            }
            let a = self.atom()?;
            if self.peek() == b'^' {
                self.1 += 1;
                return Some(a.powf(self.unary()?));
            }
            Some(a)
        }
        fn atom(&mut self) -> Option<f64> {
            let mut v = match self.peek() {
                b'(' => {
                    self.1 += 1;
                    let v = self.sum()?;
                    if self.peek() != b')' { return None }
                    self.1 += 1;
                    v
                }
                c if c.is_ascii_alphabetic() => {
                    let a = self.1;
                    while self.0.get(self.1).is_some_and(|c| c.is_ascii_alphabetic()) { self.1 += 1 }
                    match &self.0[a..self.1] {
                        b"pi" => std::f64::consts::PI,
                        b"sqrt" => self.atom()?.sqrt(),
                        _ => return None,
                    }
                }
                _ => {
                    let a = self.1;
                    while self.0.get(self.1).is_some_and(|c| c.is_ascii_digit() || *c == b'.') { self.1 += 1 }
                    std::str::from_utf8(&self.0[a..self.1]).ok()?.parse().ok()?
                }
            };
            if self.peek() == b'%' {
                self.1 += 1;
                v /= 100.0;
            }
            Some(v)
        }
    }
    let t = s.trim().trim_start_matches('=').to_lowercase().replace(',', ".").replace(['×', 'x'], "*").replace(['÷', ':'], "/");
    if !t.bytes().any(|c| c.is_ascii_digit()) || !t.bytes().any(|c| b"+-*/^%(".contains(&c)) {
        return None;
    }
    let mut p = P(t.as_bytes(), 0);
    let v = p.sum()?;
    (p.peek() == 0 && v.is_finite()).then_some(v)
}
fn number(v: f64) -> String {
    let s = format!("{v:.8}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn folders(q: &str) -> Vec<Hit> {
    let home = std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let mut v = vec![];
    let mut add = |path: std::path::PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let s = if q.is_empty() { 1.0 } else { score(&name, q) };
        if s > 0.0 && !name.starts_with('.') {
            v.push(Hit { title: name, sub: path.to_string_lossy().into_owned(), tag: tr("Folder", "Folder"), icon: Ok("@berkas".into()), act: Do::Launch(path.to_string_lossy().into_owned()), score: s });
        }
    };
    let dirs = |p: &std::path::Path| std::fs::read_dir(p).map(|r| r.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    for d in dirs(&home) {
        if !q.is_empty() && ["Desktop", "Documents", "Downloads", "OneDrive", "Pictures", "Videos"].iter().any(|n| d.ends_with(n)) {
            for e in dirs(&d).into_iter().take(300) {
                add(e);
            }
        }
        add(d);
    }
    v
}

fn find(q: &str, run: bool) -> Vec<Hit> {
    let (cfg, apps, wins, usage, cur) = {
        let s = shared::get();
        (s.cfg.clone(), s.apps.clone(), s.wins.clone(), s.usage.clone(), s.desktops.0)
    };
    let used = |k: &str| usage.get(k).copied().unwrap_or(0) as f32;
    let raw = q.trim();
    let low = raw.to_lowercase();
    let mut out: Vec<Hit> = vec![];
    if run || raw.starts_with('!') {
        let cmd = raw.trim_start_matches('!').trim();
        if !cmd.is_empty() {
            out.push(Hit { title: cmd.into(), sub: if run { tr("Jalankan", "Run").into() } else { tr("Jalankan di terminal", "Run in a terminal").into() }, tag: tr("Perintah", "Command"), icon: Err((0x3A3F4B, 0x1B1E26, ic::TERMINAL)), act: if run { Do::Launch(cmd.into()) } else { Do::Shell(cmd.into()) }, score: 999.0 });
        }
        for (k, n) in usage.iter().filter(|(k, _)| k.starts_with("run:")) {
            let c = &k[4..];
            if c != cmd && c.to_lowercase().contains(&cmd.to_lowercase()) {
                out.push(Hit { title: c.into(), sub: tr("Pernah dijalankan", "Run before").into(), tag: tr("Riwayat", "History"), icon: Err((0x3A3F4B, 0x1B1E26, ic::CLOCK)), act: Do::Launch(c.into()), score: *n as f32 });
            }
        }
    } else if let Some(f) = low.strip_prefix('@') {
        out = folders(f.trim());
    } else if raw.is_empty() {
        // running first, then what you use most
        for (i, w) in wins.iter().filter(|w| w.desktop == cur).enumerate().take(4) {
            out.push(window_hit(w, 500.0 - i as f32));
        }
        for a in apps.iter() {
            let u = used(&a.target);
            if u > 0.0 {
                out.push(app_hit(a, u.min(400.0)));
            }
        }
        if out.len() < 7 {
            for id in ["mission", "app_grid", "wall_picker", "cheat_sheet"] {
                out.push(action_hit(id, &cfg, 0.5));
            }
        }
    } else {
        if let Some(v) = calc(raw) {
            out.push(Hit { title: number(v), sub: format!("{raw} · {}", tr("Enter untuk menyalin", "Enter to copy")), tag: tr("Hitung", "Sum"), icon: Err((0x34D399, 0x059669, ic::CALC)), act: Do::Copy(number(v)), score: 1000.0 });
        }
        let alias = cfg.aliases.iter().find(|(a, _)| *a == low).map(|(_, n)| n.to_lowercase());
        for a in apps.iter() {
            let mut s = score(&a.name, &low);
            if alias.as_ref().is_some_and(|n| a.name.to_lowercase().starts_with(n.as_str())) {
                s = 200.0;
            }
            if s > 0.0 {
                out.push(app_hit(a, s + (used(&a.target) * 2.0).min(18.0)));
            }
        }
        for w in &wins {
            let s = score(&w.title, &low);
            if s > 0.0 {
                out.push(window_hit(w, s + 6.0));
            }
        }
        for d in hotkeys::DEFAULTS {
            let s = score(d.name_id, &low).max(score(d.name_en, &low));
            if s > 0.0 {
                out.push(action_hit(d.id, &cfg, s - 8.0));
            }
        }
        for (i, name, words) in crate::settings::index() {
            let s = score(&name, &low).max(score(&words, &low) * 0.8);
            if s > 0.0 {
                out.push(Hit { title: name, sub: tr("Buka di Pengaturan", "Open in Settings").into(), tag: tr("Setelan", "Setting"), icon: Ok("@settings".into()), act: Do::Settings(i), score: s - 12.0 });
            }
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(40);
    out
}
fn app_hit(a: &crate::icons::App, score: f32) -> Hit {
    let tag = match a.kind { "Store" => "Store", "Tool" => tr("Alat", "Tool"), _ => tr("Aplikasi", "App") };
    Hit { title: a.name.clone(), sub: tr("Buka aplikasi", "Open app").into(), tag, icon: Ok(a.target.clone()), act: Do::Launch(a.target.clone()), score }
}
fn window_hit(w: &wm::Win, score: f32) -> Hit {
    Hit { title: w.title.clone(), sub: format!("{} {}", tr("Jendela terbuka di Desktop", "Open window on Desktop"), w.desktop + 1), tag: tr("Jendela", "Window"), icon: Ok(w.icon.clone()), act: Do::Focus(w.hwnd), score }
}
/// Colour says what kind of command it is, the sign says which one.
fn look(d: &hotkeys::Def) -> (u32, u32, &'static str) {
    let g = match d.id {
        "search" => ic::SEARCH,
        "mission" => ic::DESKTOPS,
        "cheat_sheet" => ic::KEYBOARD,
        "app_grid" => ic::APPS,
        "control_center" => ic::MIXER,
        "notifications" => ic::BELL,
        "wall_random" => ic::SHUFFLE,
        "wall_next" | "wall_picker" => ic::PICTURE,
        "ws_prev" | "ws_move_prev" | "snap_left" => ic::ARROW_LEFT,
        "ws_next" | "ws_move_next" | "snap_right" => ic::ARROW_RIGHT,
        "ws_last" => ic::UNDO,
        "ws_create" => ic::ADD,
        "pin_all" => ic::LAYERS,
        "close" => ic::CLOSE,
        "minimize" => ic::MIN,
        "cycle_size" | "fullscreen" => ic::RESIZE,
        "pin_top" => ic::PIN,
        "snap_up" => ic::ARROW_UP,
        "snap_down" => ic::ARROW_DOWN,
        "swap_monitors" => ic::SWAP,
        "move_monitor" => ic::MOVE,
        _ => ic::BOLT,
    };
    match d.group {
        "desktop" => (0x9B7BFF, 0x5B2FD6, g),
        "window" => (0x3DD6A8, 0x0B8A66, g),
        _ => (0x4DB5FF, 0x1F5BFF, g),
    }
}
fn action_hit(id: &str, cfg: &Config, score: f32) -> Hit {
    let d = hotkeys::DEFAULTS.iter().find(|d| d.id == id).unwrap();
    Hit { title: tr(d.name_id, d.name_en).into(), sub: hotkeys::key_of(cfg, id), tag: "LaneKit", icon: Err(look(d)), act: Do::Act(d.action), score }
}

fn run_hit(h: &Hit, run: bool) {
    if let Do::Launch(t) = &h.act {
        let k = if run { format!("run:{t}") } else { t.clone() };
        shared::get().used(&k);
    }
    // keep the focus where it was only when nothing new opens
    shared::dismiss(matches!(h.act, Do::Copy(_) | Do::Act(_)));
    match h.act.clone() {
        Do::Launch(t) => {
            std::thread::spawn(move || {
                let (file, args) = if t.starts_with("shell:") || std::path::Path::new(&p::expand_env(&t)).exists() { (t.as_str(), "") } else { t.split_once(' ').unwrap_or((&t, "")) };
                if !p::launch_with(file, args) {
                    shared::log('e', format!("{}: {t}", tr("Tidak bisa dibuka", "Could not open")));
                    wm::push_ui(wm::UiEvent::Badge(tr("Tidak bisa dibuka", "Could not open").into()));
                }
            });
        }
        Do::Shell(c) => {
            p::launch_with("cmd.exe", &format!("/k {c}"));
        }
        Do::Act(a) => wm::send(a),
        Do::Focus(w) => wm::send(Action::Focus(w)),
        Do::Copy(t) => p::clipboard_write(&p::Clip::Text(t)),
        Do::Settings(i) => {
            crate::settings::GOTO.store(i as i32, std::sync::atomic::Ordering::SeqCst);
            wm::send(Action::Settings);
        }
    }
}

fn field(ui: &mut egui::Ui, r: Rect, id: &str, text: &mut String, hint: &str, size: f32) -> bool {
    let c = pal();
    let e = egui::TextEdit::singleline(text).id(Id::new(id)).frame(false).font(reg(size)).text_color(c.text).hint_text(egui::RichText::new(hint).color(c.sub).font(reg(size))).margin(Vec2::ZERO).vertical_align(egui::Align::Center);
    let res = ui.put(r, e);
    if !res.has_focus() {
        res.request_focus();
    }
    res.changed()
}
fn hints(pa: &egui::Painter, mut x: f32, y: f32, list: &[(&str, &str)], a: f32) {
    let c = pal();
    for (k, t) in list {
        let g = pa.layout_no_wrap(k.to_string(), semi(11.0), c.text);
        let w = (g.size().x + 12.0).max(22.0);
        theme::keycap(pa, pos2(x + w, y), k, c.dark);
        x += w + 6.0;
        x += theme::text(pa, pos2(x, y), Align2::LEFT_CENTER, t, reg(12.0), alpha(c.sub, a), 300.0) + 16.0;
    }
}

pub fn search(ctx: &egui::Context, ui: &mut egui::Ui, age: f32, run: bool) {
    const ROW: f32 = 53.0;
    let (mut q, mut sel) = {
        let s = shared::get();
        (s.query.clone(), s.sel)
    };
    let scr = ctx.screen_rect();
    let a = enter(age, 0.14);
    let c = pal();
    let pa = ui.painter().clone();
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((70.0 * a) as u8));
    // recompute only when the question changes
    let key = Id::new("hits");
    type Memo = (String, usize, bool, std::sync::Arc<Vec<Hit>>);
    let napps = shared::get().apps.len();
    let hits = match ctx.data(|d| d.get_temp::<Memo>(key)).filter(|m| m.0 == q && m.1 == napps && m.2 == run && age > 0.05) {
        Some(m) => m.3,
        None => {
            let h = std::sync::Arc::new(find(&q, run));
            ctx.data_mut(|d| d.insert_temp::<Memo>(key, (q.clone(), napps, run, h.clone())));
            h
        }
    };
    let shown = hits.len().min(7);
    let head = 56.0;
    let label = if q.trim().is_empty() && shown > 0 { 24.0 } else { 0.0 };
    let want_h = head + label + shown as f32 * ROW + if shown > 0 { 8.0 } else { 0.0 } + 36.0;
    let h = motion::value(ctx, Id::new("sh"), want_h, 0.22, 1.0, age < 0.05);
    let r = Rect::from_min_size(pos2(scr.center().x - 330.0, scr.height() * 0.17 + (1.0 - a) * 10.0), vec2(660.0, h));
    theme::shadow(&pa, r, 18, (170.0 * a) as u8);
    pa.rect(r, CornerRadius::same(18), alpha(c.shell, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
    theme::icon(&pa, pos2(r.left() + 30.0, r.top() + head / 2.0), if run { ic::RUN } else { ic::SEARCH }, 17.0, alpha(c.sub, a));
    let hint = if run { tr("Jalankan: nama program, folder, atau alamat", "Run: a program, folder or address") } else { tr("Cari aplikasi, jendela, setelan, atau hitung…", "Search apps, windows, settings, or a sum…") };
    if field(ui, Rect::from_min_max(pos2(r.left() + 54.0, r.top() + 8.0), pos2(r.right() - 24.0, r.top() + head - 8.0)), "q", &mut q, hint, 18.0) {
        sel = 0;
        ctx.request_repaint();
    }
    pa.hline(r.x_range(), r.top() + head, Stroke::new(1.0_f32, alpha(c.border, a)));
    let (mut go, mut quit) = (None, false);
    let n = hits.len();
    ctx.input(|i| {
        if n > 0 {
            if i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::Tab) && !i.modifiers.shift { sel = (sel + 1) % n }
            if i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::Tab) && i.modifiers.shift { sel = (sel + n - 1) % n }
            if i.key_pressed(Key::Enter) { go = Some(sel.min(n - 1)) }
        }
        quit = i.key_pressed(Key::Escape);
    });
    let clip = pa.with_clip_rect(r.shrink(1.0));
    let mut y = r.top() + head;
    if label > 0.0 {
        clip.text(pos2(r.left() + 20.0, y + 15.0), Align2::LEFT_CENTER, tr("BERJALAN & SERING DIPAKAI", "RUNNING & FREQUENT"), semi(10.0), alpha(c.sub, a));
        y += label;
    }
    let first = sel.saturating_sub(6).min(n - shown);
    let mut hit = false;
    if n > 0 {
        // the marker glides to the chosen row
        let at = motion::value(ctx, Id::new("mark"), (sel - first) as f32, 0.18, 1.0, age < 0.05);
        let row = Rect::from_min_size(pos2(r.left() + 8.0, y + 4.0 + at * ROW), vec2(r.width() - 16.0, ROW));
        clip.rect_filled(row, CornerRadius::same(10), alpha(c.raised, a));
        clip.rect_filled(Rect::from_min_size(row.left_top() + vec2(0.0, 15.0), vec2(3.0, ROW - 30.0)), 1.5, alpha(c.accent, a));
    }
    for (i, h) in hits.iter().enumerate().skip(first).take(shown) {
        let row = Rect::from_min_size(pos2(r.left() + 8.0, y + 4.0), vec2(r.width() - 16.0, ROW));
        y += ROW;
        let res = ui.interact(row, Id::new(("hit", i)), Sense::click());
        if res.hovered() && ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            sel = i;
        }
        if res.clicked() {
            hit = true;
            go = Some(i);
        }
        let ir = Rect::from_center_size(pos2(row.left() + 32.0, row.center().y), Vec2::splat(34.0));
        match &h.icon {
            Ok(k) => overlay::win_icon(ctx, &clip, ir, k, &h.title, a),
            Err((t, b, g)) => theme::glyph_tile(&clip, ir, *t, *b, g, a),
        }
        let g = clip.layout_no_wrap(h.tag.into(), semi(11.0), alpha(c.sub, a));
        let pill = Rect::from_center_size(pos2(row.right() - 14.0 - g.size().x / 2.0, row.center().y), g.size() + vec2(16.0, 7.0));
        clip.rect(pill, CornerRadius::same(10), alpha(c.shell_card, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
        clip.galley(pill.center() - g.size() / 2.0, g, c.sub);
        let w = pill.left() - row.left() - 74.0;
        theme::text(&clip, pos2(row.left() + 60.0, row.center().y - 9.0), Align2::LEFT_CENTER, &h.title, semi(14.0), alpha(c.text, a), w);
        theme::text(&clip, pos2(row.left() + 60.0, row.center().y + 10.0), Align2::LEFT_CENTER, &h.sub, reg(12.0), alpha(c.sub, a), w);
    }
    let fy = r.bottom() - 18.0;
    pa.hline(r.x_range(), r.bottom() - 36.0, Stroke::new(1.0_f32, alpha(c.border, a)));
    let l: &[(&str, &str)] = if run { &[("Enter", tr("jalankan", "run")), ("Esc", tr("tutup", "close"))] } else { &[("Enter", tr("buka", "open")), ("!", tr("perintah", "command")), ("@", tr("folder", "folder")), ("Esc", tr("tutup", "close"))] };
    hints(&clip, r.left() + 18.0, fy, l, a);
    if n > 0 {
        clip.text(pos2(r.right() - 18.0, fy), Align2::RIGHT_CENTER, format!("{} / {n}", sel + 1), reg(12.0), alpha(c.sub, a));
    } else if !q.trim().is_empty() {
        clip.text(pos2(r.right() - 18.0, fy), Align2::RIGHT_CENTER, tr("Tidak ketemu", "Nothing found"), reg(12.0), alpha(c.sub, a));
    }
    if !hit && ctx.input(|i| i.pointer.primary_clicked()) && !r.contains(ctx.pointer_latest_pos().unwrap_or_default()) {
        quit = true;
    }
    {
        let mut s = shared::get();
        s.query = q;
        s.sel = sel;
    }
    if let Some(h) = go.and_then(|i| hits.get(i)) {
        run_hit(h, run);
    } else if quit {
        shared::dismiss(true);
    }
}

// ----------------------------------------------------------------- app grid

pub fn apps(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    const COLS: usize = 7;
    const ROWS: usize = 5;
    let (mut q, mut sel, all) = {
        let s = shared::get();
        (s.query.clone(), s.sel, s.apps.clone())
    };
    let scr = ctx.screen_rect();
    let a = enter(age, 0.2);
    let pa = ui.painter().clone();
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((214.0 * a) as u8));
    let w = |v: f32| Color32::WHITE.gamma_multiply(v * a);
    let box_ = Rect::from_center_size(pos2(scr.center().x, 58.0), vec2(360.0, 40.0));
    pa.rect(box_, CornerRadius::same(20), w(0.1), Stroke::new(1.0_f32, w(0.16)), egui::StrokeKind::Inside); // pill
    theme::icon(&pa, box_.left_center() + vec2(22.0, 0.0), ic::SEARCH, 14.0, w(0.6));
    let e = egui::TextEdit::singleline(&mut q).id(Id::new("gq")).frame(false).font(reg(14.0)).text_color(Color32::WHITE).hint_text(egui::RichText::new(tr("Cari aplikasi", "Search apps")).color(Color32::from_white_alpha(170))).vertical_align(egui::Align::Center);
    let res = ui.put(Rect::from_min_max(box_.min + vec2(40.0, 4.0), box_.max - vec2(14.0, 4.0)), e);
    res.request_focus();
    if res.changed() {
        sel = 0;
    }
    let low = q.trim().to_lowercase();
    let mut list: Vec<(f32, &crate::icons::App)> = all.iter().filter(|a| a.kind != "Tool" || !low.is_empty()).map(|a| (if low.is_empty() { 1.0 } else { score(&a.name, &low) }, a)).filter(|x| x.0 > 0.0).collect();
    if !low.is_empty() {
        list.sort_by(|x, y| y.0.total_cmp(&x.0));
    }
    let n = list.len();
    let per = COLS * ROWS;
    let (mut go, mut quit) = (None, false);
    ctx.input(|i| {
        let mut d = 0i32;
        if i.key_pressed(Key::ArrowRight) { d = 1 }
        if i.key_pressed(Key::ArrowLeft) { d = -1 }
        if i.key_pressed(Key::ArrowDown) { d = COLS as i32 }
        if i.key_pressed(Key::ArrowUp) { d = -(COLS as i32) }
        if i.key_pressed(Key::PageDown) || i.raw_scroll_delta.y < 0.0 { d = per as i32 }
        if i.key_pressed(Key::PageUp) || i.raw_scroll_delta.y > 0.0 { d = -(per as i32) }
        if n > 0 {
            sel = (sel as i32 + d).clamp(0, n as i32 - 1) as usize;
            if i.key_pressed(Key::Enter) { go = Some(sel) }
        }
        quit = i.key_pressed(Key::Escape);
    });
    let pages = n.div_ceil(per).max(1);
    let page = sel / per;
    let slide = motion::value(ctx, Id::new("page"), page as f32, 0.34, 0.95, age < 0.05);
    let area = Rect::from_min_max(pos2(scr.left() + 90.0, 112.0), pos2(scr.right() - 90.0, scr.bottom() - 74.0));
    let cell = vec2(area.width() / COLS as f32, area.height() / ROWS as f32);
    let size = (cell.y * 0.52).min(70.0);
    let mut hit = false;
    for (i, (_, app)) in list.iter().enumerate() {
        let off = (i / per) as f32 - slide;
        if off.abs() >= 1.0 {
            continue;
        }
        let k = i % per;
        let q = area.min + vec2(((k % COLS) as f32 + 0.5) * cell.x + off * scr.width(), ((k / COLS) as f32 + 0.5) * cell.y);
        let r = Rect::from_center_size(q, cell - vec2(16.0, 8.0));
        let res = ui.interact(r, Id::new(("app", i)), Sense::click());
        if res.clicked() {
            hit = true;
            go = Some(i);
        }
        if i == sel && !low.is_empty() || res.hovered() || i == sel && sel != 0 {
            pa.rect_filled(r, CornerRadius::same(18), w(if res.hovered() { 0.13 } else { 0.09 }));
        }
        let s = size * (0.9 + 0.1 * a);
        overlay::win_icon(ctx, &pa, Rect::from_center_size(q - vec2(0.0, 12.0), Vec2::splat(s)), &app.target, &app.name, a);
        theme::text(&pa, q + vec2(0.0, size / 2.0 + 6.0), Align2::CENTER_CENTER, &app.name, reg(12.0), w(0.95), cell.x - 26.0);
    }
    if n == 0 {
        pa.text(area.center(), Align2::CENTER_CENTER, if all.is_empty() { tr("Memuat daftar aplikasi…", "Loading the app list…") } else { tr("Tidak ada aplikasi dengan nama itu", "No app with that name") }, reg(16.0), w(0.7));
    }
    for d in 0..pages {
        let q = pos2(scr.center().x + (d as f32 - (pages - 1) as f32 / 2.0) * 18.0, scr.bottom() - 44.0);
        pa.circle_filled(q, if d == page { 4.5 } else { 3.5 }, w(if d == page { 1.0 } else { 0.35 }));
        if ui.interact(Rect::from_center_size(q, Vec2::splat(18.0)), Id::new(("dot", d)), Sense::click()).clicked() {
            hit = true;
            sel = d * per;
        }
    }
    for (on, x, g, to) in [(page > 0, scr.left() + 44.0, ic::LEFT, page.wrapping_sub(1)), (page + 1 < pages, scr.right() - 44.0, ic::RIGHT, page + 1)] {
        if on {
            let r = Rect::from_center_size(pos2(x, scr.center().y), Vec2::splat(44.0));
            let res = ui.interact(r, Id::new(("arrow", g)), Sense::click());
            pa.circle_filled(r.center(), 22.0, w(if res.hovered() { 0.22 } else { 0.1 }));
            theme::icon(&pa, r.center(), g, 15.0, w(1.0));
            if res.clicked() {
                hit = true;
                sel = to * per;
            }
        }
    }
    if !hit && ctx.input(|i| i.pointer.primary_clicked()) && !box_.contains(ctx.pointer_latest_pos().unwrap_or_default()) {
        quit = true;
    }
    {
        let mut s = shared::get();
        s.query = q;
        s.sel = sel;
    }
    if let Some((_, app)) = go.and_then(|i| list.get(i)) {
        run_hit(&app_hit(app, 0.0), false);
    } else if quit {
        shared::dismiss(true);
    }
}

// ---------------------------------------------------------------- clipboard

pub fn clips(ctx: &egui::Context, ui: &mut egui::Ui, age: f32) {
    let (mut q, mut sel, all) = {
        let s = shared::get();
        (s.query.clone(), s.sel, s.clips.clone())
    };
    let scr = ctx.screen_rect();
    let a = enter(age, 0.14);
    let c = pal();
    let pa = ui.painter().clone();
    pa.rect_filled(scr, 0.0, Color32::from_black_alpha((60.0 * a) as u8));
    let r = Rect::from_center_size(scr.center() + vec2(0.0, (1.0 - a) * 12.0), vec2(560.0, 560.0f32.min(scr.height() - 60.0)));
    theme::shadow(&pa, r, 18, (170.0 * a) as u8);
    pa.rect(r, CornerRadius::same(18), alpha(c.shell, a), Stroke::new(1.0_f32, alpha(c.border, a)), egui::StrokeKind::Inside);
    theme::icon(&pa, pos2(r.left() + 28.0, r.top() + 28.0), ic::CLIPBOARD, 16.0, alpha(c.sub, a));
    if field(ui, Rect::from_min_max(pos2(r.left() + 50.0, r.top() + 8.0), pos2(r.right() - 24.0, r.top() + 48.0)), "cq", &mut q, tr("Cari di riwayat clipboard", "Search clipboard history"), 16.0) {
        sel = 0;
    }
    pa.hline(r.x_range(), r.top() + 56.0, Stroke::new(1.0_f32, alpha(c.border, a)));
    let low = q.trim().to_lowercase();
    let mut list: Vec<(usize, &shared::ClipEntry)> = all.iter().enumerate().filter(|(_, e)| low.is_empty() || matches!(&e.item, ClipItem::Text(t) if t.to_lowercase().contains(&low))).collect();
    list.sort_by_key(|(i, e)| (!e.pinned, *i));
    let n = list.len();
    let (mut go, mut quit, mut pin, mut del) = (None, false, None, None);
    ctx.input(|i| {
        if n > 0 {
            if i.key_pressed(Key::ArrowDown) { sel = (sel + 1) % n }
            if i.key_pressed(Key::ArrowUp) { sel = (sel + n - 1) % n }
            if i.key_pressed(Key::Enter) { go = Some(sel) }
            if i.modifiers.ctrl && i.key_pressed(Key::P) { pin = Some(sel) }
            if i.key_pressed(Key::Delete) { del = Some(sel) }
        }
        quit = i.key_pressed(Key::Escape);
    });
    let body = Rect::from_min_max(pos2(r.left() + 8.0, r.top() + 62.0), pos2(r.right() - 8.0, r.bottom() - 40.0));
    let clip = pa.with_clip_rect(body);
    const ROW: f32 = 62.0;
    let fit = (body.height() / ROW) as usize;
    let first = sel.saturating_sub(fit.max(1) - 1);
    let mut hit = false;
    for (k, (_, e)) in list.iter().enumerate().skip(first).take(fit + 1) {
        let row = Rect::from_min_size(pos2(body.left(), body.top() + (k - first) as f32 * ROW), vec2(body.width(), ROW - 4.0));
        let res = ui.interact(row.intersect(body), Id::new(("clip", k)), Sense::click());
        if res.clicked() {
            hit = true;
            go = Some(k);
        }
        if k == sel || res.hovered() {
            clip.rect_filled(row, 10.0, alpha(if k == sel { c.raised } else { c.shell_card }, a));
        }
        match &e.item {
            ClipItem::Text(t) => {
                let one: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
                theme::icon(&clip, pos2(row.left() + 24.0, row.center().y), ic::TEXT, 16.0, alpha(c.sub, a));
                theme::text(&clip, pos2(row.left() + 48.0, row.center().y - 9.0), Align2::LEFT_CENTER, &one, semi(14.0), alpha(c.text, a), row.width() - 100.0);
                theme::text(&clip, pos2(row.left() + 48.0, row.center().y + 10.0), Align2::LEFT_CENTER, &format!("{} · {} {}", e.at, t.chars().count(), tr("huruf", "characters")), reg(12.0), alpha(c.sub, a), 300.0);
            }
            ClipItem::Image(i, png, id) => {
                let t = ctx.data(|d| d.get_temp::<egui::TextureHandle>(Id::new(("ct", id)))).unwrap_or_else(|| {
                    let t = ctx.load_texture("clip", i.clone(), egui::TextureOptions::LINEAR);
                    ctx.data_mut(|d| d.insert_temp(Id::new(("ct", id)), t.clone()));
                    t
                });
                let box_ = Rect::from_min_size(row.left_top() + vec2(10.0, 5.0), vec2(84.0, ROW - 14.0));
                theme::image(&clip, box_, t.id(), 6.0, Color32::WHITE.gamma_multiply(a), theme::cover_uv(t.size_vec2(), box_));
                theme::text(&clip, pos2(row.left() + 106.0, row.center().y - 9.0), Align2::LEFT_CENTER, tr("Gambar", "Picture"), semi(14.0), alpha(c.text, a), 200.0);
                theme::text(&clip, pos2(row.left() + 106.0, row.center().y + 10.0), Align2::LEFT_CENTER, &format!("{} · {} KB", e.at, png.len() / 1024), reg(12.0), alpha(c.sub, a), 300.0);
            }
        }
        let b = Rect::from_center_size(pos2(row.right() - 24.0, row.center().y), Vec2::splat(30.0));
        let pr = ui.interact(b, Id::new(("pin", k)), Sense::click());
        if pr.clicked() {
            hit = true;
            go = None;
            pin = Some(k);
        }
        if e.pinned || k == sel || res.hovered() || pr.hovered() {
            theme::icon(&clip, b.center(), ic::PIN, 14.0, alpha(if e.pinned { c.accent.lerp_to_gamma(c.text, 0.35) } else { c.sub }, a));
        }
    }
    if n == 0 {
        clip.text(body.center(), Align2::CENTER_CENTER, if all.is_empty() { tr("Belum ada. Salin sesuatu, nanti muncul di sini.", "Nothing yet. Copy something and it shows up here.") } else { tr("Tidak ketemu", "Nothing found") }, reg(14.0), alpha(c.sub, a));
    }
    pa.hline(r.x_range(), r.bottom() - 36.0, Stroke::new(1.0_f32, alpha(c.border, a)));
    hints(&pa, r.left() + 18.0, r.bottom() - 18.0, &[("Enter", tr("tempel", "paste")), ("Ctrl+P", tr("sematkan", "pin")), ("Del", tr("hapus", "delete")), ("Esc", tr("tutup", "close"))], a);
    if !hit && ctx.input(|i| i.pointer.primary_clicked()) && !r.contains(ctx.pointer_latest_pos().unwrap_or_default()) {
        quit = true;
    }
    let at = |k: Option<usize>| k.and_then(|k| list.get(k)).map(|x| x.0);
    let (go, pin, del) = (at(go), at(pin), at(del));
    {
        let mut s = shared::get();
        s.query = q;
        s.sel = sel.min(n.saturating_sub(1));
        if let Some(e) = pin.and_then(|i| s.clips.get_mut(i)) {
            e.pinned = !e.pinned;
        }
        if let Some(i) = del {
            s.clips.remove(i);
        }
    }
    if let Some(i) = go {
        let item = all[i].item.clone();
        shared::dismiss(true);
        std::thread::spawn(move || {
            let c = match item {
                ClipItem::Text(t) => p::Clip::Text(t),
                ClipItem::Image(_, png, _) => match crate::capture::unpng(&png) { Some(i) => p::Clip::Image(i), None => return },
            };
            p::clipboard_write(&c);
            std::thread::sleep(std::time::Duration::from_millis(120));
            p::send_keys(&[(0x11, false), (0x56, false), (0x56, true), (0x11, true)]);
        });
    } else if quit {
        shared::dismiss(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (s, v) in [("2+3*4", 14.0), ("(2+3)*4", 20.0), ("2^3^2", 512.0), ("-4+10", 6.0), ("200*15%", 30.0), ("7:2", 3.5), ("1,5 x 4", 6.0), ("sqrt(16)+1", 5.0), ("=8/4", 2.0)] {
            assert_eq!(calc(s), Some(v), "{s}");
        }
        for s in ["chrome", "2024", "1/0", "3+", "(2", "word 2"] {
            assert_eq!(calc(s), None, "{s}");
        }
    }

    #[test]
    fn ranking() {
        assert!(score("Google Chrome", "chrome") > score("Chromium Notes Archive", "rome"));
        assert!(score("Visual Studio Code", "vsc") > 0.0);
        assert!(score("Notepad", "note") > score("My Notes", "note"));
        assert_eq!(score("Paint", "zzz"), 0.0);
    }
}
