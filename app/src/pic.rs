//! Pictures behind Search and in the Notch: ten that come with LaneKit, or one of
//! your own. They are read and softened off the paint thread, and the veil over them
//! is measured from the picture itself, so the letters on it can always be read.

use crate::theme::{self, alpha, mix, pal, Pal};
use egui::{pos2, vec2, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, TextureHandle, Vec2};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

/// file in `wallpapers\panels`, title, and where its face is (percent from the left, from the top)
pub const BUILT_IN: [(&str, &str, u32, u32); 10] = [
    ("dawn", "Dawn", 65, 32),
    ("rain-city", "Rain City", 65, 36),
    ("shichimi", "Shichimi", 64, 40),
    ("enchanted-pages", "Enchanted Pages", 43, 46),
    ("pepper", "Pepper", 58, 48),
    ("winter-fairies", "Winter Fairies", 36, 40),
    ("asleep", "Asleep", 48, 42),
    ("in-bloom", "In Bloom", 38, 29),
    ("lofi-cyberpunk", "Lofi Cyberpunk", 46, 42),
    ("dreamers-lake", "A Dreamer's Lake", 68, 33),
];

/// Stands for whatever is on the desktop.
pub const DESKTOP: &str = "@wallpaper";

/// LaneKit's own view of the poles and the city, painted for this very hour.
pub const HOUR: &str = "@hour";
pub const HOUR_SCENE: usize = 1;

/// How one place shows its picture.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pic {
    pub on: bool,
    /// a name from `BUILT_IN`, `DESKTOP`, or the path of your own picture
    pub file: String,
    /// your own picture stays in the list while another one is chosen
    pub own: String,
    /// side | cover | full
    pub layout: String,
    /// percent
    pub opacity: u32,
    pub blur: u32,
    pub zoom: u32,
    /// the point of the picture that has to be seen, in percent
    pub x: u32,
    pub y: u32,
    /// the closed Notch shows it too
    pub bar: bool,
}
impl Default for Pic {
    fn default() -> Self {
        Pic { on: true, file: String::new(), own: String::new(), layout: "side".into(), opacity: 100, blur: 0, zoom: 100, x: 50, y: 50, bar: false }
    }
}
impl Pic {
    pub fn search() -> Self {
        Pic::default().with(3)
    }
    pub fn notch() -> Self {
        Pic { layout: "cover".into(), file: HOUR.into(), x: 50, y: 62, ..Pic::default() }
    }
    /// The built-in picture `i`, with its face where it can be seen.
    pub fn with(self, i: usize) -> Self {
        let (f, _, x, y) = BUILT_IN[i];
        Pic { file: f.into(), x, y, zoom: 100, ..self }
    }
    pub fn path(&self) -> Option<PathBuf> {
        if self.file.is_empty() {
            return None;
        }
        if BUILT_IN.iter().any(|b| b.0 == self.file) {
            return crate::wallpaper::art_dir().map(|d| d.join("panels").join(format!("{}.jpg", self.file)));
        }
        if self.file == HOUR {
            return Some(PathBuf::from(HOUR));
        }
        if self.file == DESKTOP {
            return crate::wallpaper::file_now();
        }
        Some(PathBuf::from(&self.file))
    }
    fn key(&self) -> String {
        format!("{}|{}", self.file, self.blur)
    }
}

/// A picture that can be painted.
#[derive(Clone)]
pub struct Shown {
    tex: TextureHandle,
    /// its lightest and its darkest parts
    light: Color32,
    dark: Color32,
    since: std::time::Instant,
}
enum State {
    Reading,
    Bad,
    Good(Held),
}
/// A picture that was read; its points are with the graphics card only while it is seen.
struct Held {
    p: crate::park::Parked,
    light: Color32,
    dark: Color32,
}
impl Held {
    fn shown(&mut self, ctx: &egui::Context) -> Option<Shown> {
        let (tex, since) = self.p.get(ctx)?;
        Some(Shown { tex, light: self.light, dark: self.dark, since })
    }
}
static ALL: Mutex<Vec<(String, State)>> = Mutex::new(Vec::new());
const MOST: u32 = 1300;

/// Lightest and darkest twentieth of the picture.
fn ends(i: &ColorImage) -> (Color32, Color32) {
    let mut v: Vec<Color32> = i.pixels.iter().step_by((i.pixels.len() / 4000).max(1)).copied().collect();
    let luma = |c: &Color32| c.r() as u32 * 2 + c.g() as u32 * 7 + c.b() as u32;
    v.sort_by_key(luma);
    if v.is_empty() {
        return (Color32::WHITE, Color32::BLACK);
    }
    (v[v.len() * 95 / 100], v[v.len() * 5 / 100])
}
/// The light the view was painted in last.
static SEEN: Mutex<Option<(std::time::Instant, crate::day::Sun)>> = Mutex::new(None);
fn view() -> image::DynamicImage {
    let sun = crate::day::now().0;
    *SEEN.lock().unwrap() = Some((std::time::Instant::now(), sun));
    let i = crate::anime::paint(HOUR_SCENE, 1120, 630, Some(sun));
    let raw: Vec<u8> = i.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    image::RgbImage::from_raw(i.size[0] as u32, i.size[1] as u32, raw).unwrap_or_default().into()
}
/// Paint the view again when the light has changed. Called every second.
pub fn relight(ctx: &egui::Context, least: u64) {
    match *SEEN.lock().unwrap() {
        Some((at, was)) if at.elapsed().as_secs() >= least && crate::wallpaper::differs(was, crate::day::now().0) => {}
        _ => return,
    }
    let keys: Vec<String> = ALL.lock().unwrap().iter().filter(|e| e.0.starts_with(HOUR) && matches!(e.1, State::Good(_))).map(|e| e.0.clone()).collect();
    if keys.is_empty() {
        return;
    }
    SEEN.lock().unwrap().as_mut().unwrap().0 = std::time::Instant::now(); // one at a time
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        for k in keys {
            let blur = k.rsplit('|').next().and_then(|b| b.parse().ok()).unwrap_or(0);
            let Some(i) = read(std::path::Path::new(HOUR), blur) else { continue };
            let (l, d) = ends(&i);
            if let Some((_, State::Good(s))) = ALL.lock().unwrap().iter_mut().find(|e| e.0 == k) {
                s.p.set(&ctx, i);
                (s.light, s.dark) = (l, d);
            }
        }
    });
}
fn read(p: &std::path::Path, blur: u32) -> Option<ColorImage> {
    let i = if p == std::path::Path::new(HOUR) { view() } else { image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()? };
    let (w, h) = (i.width().max(1), i.height().max(1));
    // soft pictures need few points: the graphics card fills in the rest
    let small = 1.0_f32.max(blur as f32 / 4.0);
    let k = (MOST as f32 / w.max(h) as f32).min(1.0) / small;
    let mut i = i.resize_exact(((w as f32 * k) as u32).max(8), ((h as f32 * k) as u32).max(8), image::imageops::FilterType::Triangle).to_rgb8();
    if blur > 0 {
        i = image::imageops::blur(&i, blur as f32 / small);
    }
    Some(ColorImage::from_rgb([i.width() as usize, i.height() as usize], &i))
}
pub fn everyone(ctx: &egui::Context) {
    for v in crate::surfaces() {
        ctx.request_repaint_of(v);
    }
    ctx.request_repaint_of(egui::ViewportId::ROOT);
}
/// The picture `p` asks for, once it has been read. `Err` when there is no such picture.
pub fn get(ctx: &egui::Context, p: &Pic) -> Result<Option<Shown>, ()> {
    if !p.on {
        return Err(());
    }
    let path = p.path().ok_or(())?;
    let key = p.key();
    let mut g = ALL.lock().unwrap();
    match g.iter_mut().find(|e| e.0 == key).map(|e| &mut e.1) {
        Some(State::Good(h)) => return Ok(h.shown(ctx)),
        Some(State::Bad) => return Err(()),
        // while it is being made softer, the one from before stays
        Some(State::Reading) => return Ok(g.iter_mut().rev().find_map(|e| match &mut e.1 { State::Good(h) if e.0.starts_with(&format!("{}|", p.file)) => h.shown(ctx), _ => None })),
        None => g.push((key, State::Reading)),
    }
    drop(g);
    start(ctx, p, path);
    Ok(None)
}
/// Read the picture `p` in the background; it is in the list already.
fn start(ctx: &egui::Context, p: &Pic, path: PathBuf) {
    let key = p.key();
    let (ctx, blur) = (ctx.clone(), p.blur);
    std::thread::spawn(move || {
        // one at a time, and none that nobody waits for any more
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if !ALL.lock().unwrap().iter().any(|e| e.0 == key) {
            return;
        }
        let new = match read(&path, blur) {
            Some(i) => {
                let (light, dark) = ends(&i);
                State::Good(Held { p: crate::park::Parked::new(&ctx, &key, i), light, dark })
            }
            None => State::Bad,
        };
        if let Some(e) = ALL.lock().unwrap().iter_mut().find(|e| e.0 == key && matches!(e.1, State::Reading)) {
            e.1 = new;
        }
        everyone(&ctx);
    });
}
/// Nobody has seen them for a while: only their files stay.
pub fn rest(secs: u64) {
    for e in ALL.lock().unwrap().iter_mut() {
        if let State::Good(h) = &mut e.1 {
            h.p.rest(secs);
        }
    }
}
/// There is a picture to show, or there will be in a moment.
pub fn any(p: &Pic) -> bool {
    p.on && p.path().is_some() && !ALL.lock().unwrap().iter().any(|e| matches!(e.1, State::Bad) && e.0 == p.key())
}
/// Have the pictures ready before somebody opens a panel, and let go of the others.
pub fn keep(ctx: &egui::Context, cfg: &crate::config::Config) {
    let want: Vec<&Pic> = [&cfg.search_pic, &cfg.notch_pic].into_iter().filter(|p| p.on).collect();
    let keys: Vec<String> = want.iter().map(|p| p.key()).collect();
    {
        let mut g = ALL.lock().unwrap();
        let busy = g.iter().any(|e| matches!(e.1, State::Reading) && keys.contains(&e.0));
        g.retain(|e| keys.contains(&e.0) || busy && matches!(e.1, State::Good(_)));
    }
    for p in want {
        let Some(path) = p.path() else { continue };
        let key = p.key();
        let mut g = ALL.lock().unwrap();
        if !g.iter().any(|e| e.0 == key) {
            g.push((key, State::Reading));
            drop(g);
            start(ctx, p, path);
        }
    }
}
/// Another wallpaper: whoever shows it reads the new one.
pub fn forget_desktop() {
    ALL.lock().unwrap().retain(|e| !e.0.starts_with(DESKTOP));
}
/// It was asked for and could not be read. Choosing it again looks again.
pub fn bad(p: &Pic) -> bool {
    p.on && ALL.lock().unwrap().iter().any(|e| matches!(e.1, State::Bad) && e.0 == p.key())
}
pub fn again() {
    ALL.lock().unwrap().retain(|e| !matches!(e.1, State::Bad));
}

/// The part of a picture of size `tex` that fills `r`, a hole in front of a `frame` that is
/// as wide or as high as the place ever gets. `p` says which point should be at `at` of `r`.
pub fn part(tex: Vec2, r: Rect, frame: Vec2, p: &Pic, at: Pos2) -> Rect {
    let all = theme::cover_uv(tex, Rect::from_min_size(Pos2::ZERO, frame));
    let k = 100.0 / p.zoom.clamp(100, 400) as f32;
    let w = (all.width() * k * r.width() / frame.x.max(1.0)).min(1.0);
    let h = (all.height() * k * r.height() / frame.y.max(1.0)).min(1.0);
    let x = (p.x as f32 / 100.0 - w * at.x).clamp(0.0, 1.0 - w);
    let y = (p.y as f32 / 100.0 - h * at.y).clamp(0.0, 1.0 - h);
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

impl Shown {
    pub fn size(&self) -> Vec2 {
        self.tex.size_vec2()
    }
    /// It comes in softly when it was not there in time.
    pub fn there(&self, ctx: &egui::Context) -> f32 {
        let t = self.since.elapsed().as_secs_f32() / 0.18;
        if t < 1.0 && !crate::shared::is_demo() {
            ctx.request_repaint();
            return t;
        }
        1.0
    }
    pub fn paint(&self, pa: &Painter, r: Rect, round: CornerRadius, uv: Rect, a: f32) {
        pa.add(egui::epaint::RectShape::filled(r, round, Color32::WHITE.gamma_multiply(a.clamp(0.0, 1.0))).with_texture(self.tex.id(), uv));
    }
    /// How solid the buttons on it have to be, so their small letters can be read.
    pub fn glass(&self, p: &Pic) -> f32 {
        let c = pal();
        self.veil(c.shell_card, c.sub, p.opacity as f32 / 100.0).max(0.72)
    }
    /// How much of `ground` has to lie on the picture before `ink` can be read on every part
    /// of it (4.5 to 1), when the picture itself is `opacity` strong.
    pub fn veil(&self, ground: Color32, ink: Color32, opacity: f32) -> f32 {
        // on its way to the ground a part may pass the very colour of the letters
        let need = |part: Color32| (0..=50).rev().map(|i| i as f32 / 50.0).take_while(|t| theme::contrast(mix(part, ground, *t), ink) >= 4.5).last().unwrap_or(1.0);
        let all = need(self.light).max(need(self.dark));
        (1.0 - (1.0 - all) / opacity.max(0.01)).clamp(0.0, 1.0)
    }
}

/// `c` over `r`, as strong as `f` says at every place between the start (0) and the end (1).
/// The corners are left out, so nothing sticks out of a rounded surface.
pub fn shade(pa: &Painter, r: Rect, round: CornerRadius, c: Color32, down: bool, f: impl Fn(f32) -> f32) {
    let mut m = egui::Mesh::default();
    let (a, b) = if down { (r.top(), r.bottom()) } else { (r.left(), r.right()) };
    let long = (b - a).max(1.0);
    let (near, far) = if down { ([round.nw, round.ne], [round.sw, round.se]) } else { ([round.nw, round.sw], [round.ne, round.se]) };
    // close steps where the corners are
    let mut at: Vec<f32> = (0..=24).map(|i| i as f32 / 24.0).collect();
    let most = near.iter().chain(&far).copied().max().unwrap_or(0) as f32 / long;
    for i in 0..10 {
        let t = most * (1.0 - (i as f32 / 10.0 * std::f32::consts::FRAC_PI_2).cos());
        at.extend([t, 1.0 - t]);
    }
    at.retain(|t| (0.0..=1.0).contains(t));
    at.sort_by(f32::total_cmp);
    let inset = |t: f32, k: usize| -> f32 {
        let cut = |rad: u8, d: f32| { let q = rad as f32; if d < q { q - (q * q - (q - d) * (q - d)).max(0.0).sqrt() } else { 0.0 } };
        cut(near[k], t * long).max(cut(far[k], (1.0 - t) * long))
    };
    for t in at {
        let (p, col) = (a + long * t, alpha(c, f(t).clamp(0.0, 1.0)));
        let (u, v) = (inset(t, 0), inset(t, 1));
        let q = if down { [pos2(r.left() + u, p), pos2(r.right() - v, p)] } else { [pos2(p, r.top() + u), pos2(p, r.bottom() - v)] };
        for q in q {
            m.colored_vertex(q, col);
        }
    }
    for i in (0..m.vertices.len() as u32 - 2).step_by(2) {
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i + 1, i + 2, i + 3);
    }
    pa.add(egui::Shape::mesh(m));
}
/// 0 before `a`, 1 after `b`, and soft in between.
pub fn soft(t: f32, a: f32, b: f32) -> f32 {
    let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The picture of the open panel and of the closed bar. `main` is the surface by now, `body`
/// the open panel, `o` how far it is open. `k` is the scale, for the small one in Settings.
#[allow(clippy::too_many_arguments)]
pub fn notch(pa: &Painter, s: &Shown, p: &Pic, main: Rect, body: Rect, head: f32, round: CornerRadius, o: f32, there: f32, k: f32) {
    let c: Pal = pal();
    let op = p.opacity as f32 / 100.0 * there;
    let cover = p.layout != "full";
    let high = if cover { (head + 34.0) * k } else { body.height() };
    // the closed bar looks at the same picture through a smaller hole
    let r = Rect::from_min_max(main.min, pos2(main.right(), main.bottom().min(main.top() + high)));
    let whole = part(s.size(), Rect::from_min_size(body.min, vec2(body.width(), high)), vec2(body.width(), high), p, if cover { pos2(0.5, 0.57) } else { pos2(0.5, 0.4) });
    let unit = whole.size() / vec2(body.width(), high);
    let uv = Rect::from_min_size(whole.min + (r.min - pos2(body.left(), main.top())) * unit, r.size() * unit);
    let ends = main.bottom() - r.bottom() < 1.0;
    let round = if ends { round } else { CornerRadius { sw: 0, se: 0, ..round } };
    let show = if p.bar { 1.0 } else { soft(o, 0.0, 0.35) };
    s.paint(pa, r, round, uv, op * show);
    // its last line is as solid as what follows
    let r = if ends { r } else { Rect::from_min_max(r.min, r.max + vec2(0.0, 1.0)) };
    let text = s.veil(c.shell, c.text, op);
    let quiet = s.veil(c.shell, c.sub, op);
    // a closed bar is all letters; an open one has them in its header
    let line = (72.0 * k / r.height()).min(1.0);
    shade(pa, r, round, c.shell, true, |t| {
        let open = if cover { (quiet * (1.0 - soft(t, line * 0.62, line * 1.25))).max(soft(t, 0.62, 1.0)) } else { (quiet * (1.0 - soft(t, line * 0.7, line * 1.6))).max(text * 0.55) };
        egui::lerp(text..=open, soft(o, 0.1, 0.8)) * show
    });
    // the bar grows out of the edge with two dark curves: the picture fades before it meets them
    if p.bar && o < 1.0 && round.nw == 0 {
        let w = (18.0 * k / r.width()).min(0.5);
        shade(pa, r, round, c.shell, false, |t| (1.0 - soft(t.min(1.0 - t), 0.0, w)) * (1.0 - o));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_never_stretched_and_never_outside() {
        for (tex, r) in [(vec2(1600.0, 1000.0), vec2(230.0, 470.0)), (vec2(1300.0, 1612.0), vec2(396.0, 180.0)), (vec2(1000.0, 1000.0), vec2(660.0, 92.0))] {
            for (x, y, zoom) in [(0, 0, 100), (50, 50, 100), (100, 100, 250), (30, 80, 400)] {
                let p = Pic { x, y, zoom, ..Pic::default() };
                let u = part(tex, Rect::from_min_size(Pos2::ZERO, r), vec2(r.x, r.y.max(470.0)), &p, pos2(0.5, 0.5));
                assert!(u.left() >= -1e-5 && u.top() >= -1e-5 && u.right() <= 1.00001 && u.bottom() <= 1.00001, "{u:?}");
                let seen = (u.width() * tex.x) / (u.height() * tex.y);
                assert!((seen / (r.x / r.y) - 1.0).abs() < 0.02, "{seen} for {r:?}");
            }
        }
    }

    #[test]
    fn the_ten_pictures_are_there_and_their_letters_can_be_read() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/panels");
        let notes = std::fs::read_to_string(dir.join("../CREDITS.txt")).unwrap();
        let ctx = egui::Context::default();
        for (f, title, x, y) in BUILT_IN {
            let i = read(&dir.join(format!("{f}.jpg")), 0).expect(f);
            assert!(x < 100 && y < 100 && notes.contains(&format!("panels\\{f}.jpg")) && notes.contains(title), "{f} is not in the credits");
            let (light, dark) = ends(&i);
            let s = Shown { tex: ctx.load_texture(f, i, Default::default()), light, dark, since: std::time::Instant::now() };
            for (ground, ink) in [(Color32::BLACK, theme::hex(0xA1A2AA)), (theme::hex(0xF7F8FB), theme::hex(0x62656F))] {
                for op in [0.2, 0.6, 1.0] {
                    let v = s.veil(ground, ink, op);
                    for worst in [light, dark] {
                        let seen = mix(mix(ground, worst, op), ground, v);
                        assert!(theme::contrast(seen, ink) >= 4.4, "{f}: {} at {op}", theme::contrast(seen, ink));
                    }
                }
            }
        }
    }

    #[test]
    fn a_soft_picture_is_small() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers/panels/dawn.jpg");
        let [w, _] = read(&dir, 20).unwrap().size;
        assert!(w < 300, "{w}");
        assert!(read(std::path::Path::new("nothing.jpg"), 0).is_none());
    }
}
