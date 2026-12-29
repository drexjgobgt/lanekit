//! Large pictures that are only seen while a panel is open. Between two openings their
//! points lie in a file Windows keeps in its own cache, not in our memory: 12 MB less at
//! rest. Coming back takes a few milliseconds, inside the first frame, and not a point changes.

use egui::{Color32, ColorImage, TextureHandle};
use std::fs::File;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::sync::{atomic::{AtomicU32, Ordering}, mpsc, Arc};
use std::time::{Duration, Instant};

/// Longer than this no frame waits; the picture then comes in softly.
const WAIT: Duration = Duration::from_millis(9);

/// The points of one picture in their file.
#[derive(Clone)]
pub struct Points(Arc<File>, [usize; 2]);
impl Points {
    pub fn of(i: &ColorImage) -> Option<Self> {
        Some(Self(Arc::new(write(i).ok()?), i.size))
    }
    pub fn read(&self) -> Option<ColorImage> {
        read(&self.0, self.1)
    }
}

pub struct Parked {
    name: String,
    /// None: it could not be written, so the picture stays with the graphics card
    file: Option<Points>,
    tex: Option<TextureHandle>,
    coming: Option<mpsc::Receiver<Option<ColorImage>>>,
    used: Instant,
    came: Instant,
}

/// Every point is four bytes, in this order.
fn bytes(p: &[Color32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(p.as_ptr() as *const u8, p.len() * 4) }
}
/// The file has no use after us: it goes with its last handle, even after a crash, and
/// Windows writes it to the disk only when it needs the room.
fn write(i: &ColorImage) -> std::io::Result<File> {
    static N: AtomicU32 = AtomicU32::new(0);
    let path = std::env::temp_dir().join(format!("lanekit-{}-{}.raw", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let f = File::options().read(true).write(true).create(true).truncate(true).share_mode(0).attributes(0x100 /* temporary */).custom_flags(0x0400_0000 /* delete on close */).open(path)?;
    let (b, mut at) = (bytes(&i.pixels), 0);
    while at < b.len() {
        at += f.seek_write(&b[at..], at as u64)?;
    }
    Ok(f)
}
fn read(f: &File, size: [usize; 2]) -> Option<ColorImage> {
    let mut i = ColorImage { size, pixels: vec![Color32::TRANSPARENT; size[0] * size[1]] };
    let b = unsafe { std::slice::from_raw_parts_mut(i.pixels.as_mut_ptr() as *mut u8, i.pixels.len() * 4) };
    let mut at = 0;
    while at < b.len() {
        match f.seek_read(&mut b[at..], at as u64) {
            Ok(n) if n > 0 => at += n,
            _ => return None,
        }
    }
    Some(i)
}

impl Parked {
    pub fn new(ctx: &egui::Context, name: &str, i: ColorImage) -> Self {
        let mut me = Self { name: name.into(), file: None, tex: None, coming: None, used: Instant::now(), came: Instant::now() };
        me.set(ctx, i);
        me
    }
    /// Another picture in its place. On screen it changes at once.
    pub fn set(&mut self, ctx: &egui::Context, i: ColorImage) {
        self.coming = None;
        self.file = Points::of(&i);
        match &mut self.tex {
            Some(t) => t.set(i, egui::TextureOptions::LINEAR),
            None if self.file.is_none() => self.tex = Some(ctx.load_texture(&self.name, i, egui::TextureOptions::LINEAR)),
            None => {}
        }
    }
    /// The picture, for as long as somebody keeps asking for it, and since when it is there.
    pub fn get(&mut self, ctx: &egui::Context) -> Option<(TextureHandle, Instant)> {
        self.used = Instant::now();
        if self.tex.is_none() {
            let late = self.coming.is_some();
            if !late {
                let (f, ctx) = (self.file.clone()?, ctx.clone());
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let from = Instant::now();
                    let _ = tx.send(f.read());
                    if from.elapsed() >= WAIT / 2 {
                        crate::pic::everyone(&ctx);
                    }
                });
                self.coming = Some(rx);
            }
            match self.coming.as_ref()?.recv_timeout(if late { Duration::ZERO } else { WAIT }) {
                Ok(i) => {
                    self.coming = None;
                    self.tex = Some(ctx.load_texture(&self.name, i?, egui::TextureOptions::LINEAR));
                    if late {
                        self.came = Instant::now();
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => return None,
                Err(_) => {
                    self.coming = None;
                    return None;
                }
            }
        }
        self.tex.clone().map(|t| (t, self.came))
    }
    /// Nobody has looked at it for `secs`: only the file keeps it.
    pub fn rest(&mut self, secs: u64) {
        if self.file.is_some() && self.used.elapsed().as_secs() >= secs {
            self.tex = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_parked_picture_comes_back_the_same() {
        let ctx = egui::Context::default();
        let i = ColorImage { size: [37, 11], pixels: (0..37 * 11).map(|n| Color32::from_rgba_premultiplied(n as u8, (n / 3) as u8, 7, 255)).collect() };
        assert!(read(&write(&i).unwrap(), i.size).unwrap() == i);
        assert!(read(&write(&i).unwrap(), [38, 11]).is_none(), "a short file is no picture");
        let mut p = Parked::new(&ctx, "p", i);
        assert!(p.tex.is_none());
        let t = (0..200).find_map(|_| p.get(&ctx).or_else(|| { std::thread::sleep(Duration::from_millis(5)); None })).unwrap().0;
        assert_eq!(t.size(), [37, 11]);
        p.rest(60);
        assert!(p.tex.is_some());
        p.rest(0);
        assert!(p.tex.is_none());
    }
}
