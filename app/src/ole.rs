//! What is dragged from one app to another: taken in at the Notch, and handed out again.
//! What apps really send was measured on 31 December 2026: Chrome puts a file ending in .url
//! beside every link and says in a second format that it is not meant, and VS Code sends the
//! files of its list as lines of text.

use crate::platform as p;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{implement, Ref, Result, BOOL, HRESULT, HSTRING};
use windows::Win32::Foundation::{COLORREF, DV_E_FORMATETC, HGLOBAL, HWND, OLE_E_ADVISENOTSUPPORTED, POINT, POINTL, SIZE};
use windows::Win32::System::Com::{CoCreateInstance, IAdviseSink, IDataObject, IDataObject_Impl, IEnumFORMATETC, IEnumSTATDATA, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL, TYMED_ISTREAM};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{Common::ITEMIDLIST, *};
use windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

const HDROP_: u16 = 15;
const TEXT: u16 = 13;
const DIB: u16 = 8;
/// The most that is read into memory from another app.
const MOST: usize = 256 << 20;
/// Letters of a text that is kept.
const LETTERS: usize = 1 << 20;

fn named(n: &str) -> u16 {
    unsafe { RegisterClipboardFormatW(p::wide(n).as_ptr()) as u16 }
}
/// Its own words for "the file beside this link is not meant".
const NOT_MEANT: &str = "chromium/x-ignore-file-contents";

// ------------------------------------------------------------ what is it?

/// What an app offers, as far as it matters here.
#[derive(Default, Debug)]
pub struct Seen {
    pub files: Vec<PathBuf>,
    /// names of files that exist only inside the drag
    pub made: Vec<String>,
    pub not_meant: bool,
    pub url: Option<(String, String)>,
    pub text: Option<String>,
    pub picture: bool,
}
#[derive(Debug, PartialEq)]
pub enum Pick {
    Files(Vec<PathBuf>),
    Made,
    Picture,
    Link(String, String),
    Text(String),
}
fn is_link(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && !s.contains(char::is_whitespace) && s.len() > 10
}
/// The path behind a `file:` address.
fn local(url: &str) -> Option<PathBuf> {
    let rest = url.get(..5).filter(|s| s.eq_ignore_ascii_case("file:")).map(|_| &url[5..])?;
    let (host, path) = rest.strip_prefix("//").map_or(("", rest), |r| r.split_at(r.find('/').unwrap_or(r.len())));
    let b = path.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 2;
            }
            (c, _) => out.push(c),
        }
        i += 1;
    }
    let s = String::from_utf8(out).ok()?.replace('/', "\\");
    Some(if host.is_empty() { PathBuf::from(s.trim_start_matches('\\')) } else { PathBuf::from(format!("\\\\{host}{s}")) })
}
pub fn choose(s: Seen, there: impl Fn(&Path) -> bool) -> Option<Pick> {
    if !s.files.is_empty() {
        return Some(Pick::Files(s.files));
    }
    let text = s.text.filter(|t| !t.trim().is_empty());
    if let Some(t) = &text {
        let l: Vec<PathBuf> = t.lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect();
        if l.len() <= 500 && l.iter().all(|f| f.is_absolute() && there(f)) {
            return Some(Pick::Files(l));
        }
    }
    if let Some(f) = s.url.as_ref().and_then(|u| local(&u.0)).filter(|f| there(f)) {
        return Some(Pick::Files(vec![f]));
    }
    if !s.made.is_empty() && !s.not_meant && !s.made.iter().all(|n| n.to_lowercase().ends_with(".url")) {
        return Some(Pick::Made);
    }
    if s.picture && s.url.is_none() {
        return Some(Pick::Picture);
    }
    if let Some((u, t)) = s.url.filter(|u| is_link(&u.0)) {
        return Some(Pick::Link(u, t));
    }
    let t = text?;
    Some(if is_link(t.trim()) { Pick::Link(t.trim().into(), String::new()) } else { Pick::Text(t) })
}

/// Bytes of one format, however the app hands them over.
unsafe fn read(d: &IDataObject, cf: u16, at: i32) -> Option<Vec<u8>> {
    let f = FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: at, tymed: (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32 };
    let mut m = d.GetData(&f).ok()?;
    let mut out = None;
    if m.tymed == TYMED_HGLOBAL.0 as u32 {
        let g = m.u.hGlobal.0;
        let (n, at) = (GlobalSize(g), GlobalLock(g) as *const u8);
        if !at.is_null() && n <= MOST {
            out = Some(std::slice::from_raw_parts(at, n).to_vec());
        }
        GlobalUnlock(g);
    } else if m.tymed == TYMED_ISTREAM.0 as u32 {
        if let Some(s) = &*m.u.pstm {
            let (mut v, mut part) = (vec![], vec![0u8; 1 << 16]);
            // some leave the stream at its end
            let _ = s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None);
            loop {
                let mut n = 0u32;
                let r = s.Read(part.as_mut_ptr() as *mut _, part.len() as u32, Some(&mut n));
                if r.is_err() || v.len() > MOST {
                    v.clear();
                    break;
                }
                v.extend_from_slice(&part[..n as usize]);
                if n == 0 {
                    break;
                }
            }
            out = (!v.is_empty()).then_some(v);
        }
    }
    ReleaseStgMedium(&mut m);
    out
}
fn letters(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).take(LETTERS).collect();
    String::from_utf16_lossy(&u)
}
/// The files inside a drag: name and size of the record are fixed by Windows.
const RECORD: usize = 592;
fn records(b: &[u8]) -> Vec<(String, bool)> {
    let n = b.get(..4).map_or(0, |n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize);
    b.get(4..).unwrap_or(&[]).chunks_exact(RECORD).take(n.min(500)).map(|r| (letters(&r[72..]), u32::from_le_bytes([r[36], r[37], r[38], r[39]]) & 16 != 0)).collect()
}
unsafe fn has(d: &IDataObject, cf: u16) -> bool {
    [TYMED_HGLOBAL.0, TYMED_ISTREAM.0].iter().any(|t| d.QueryGetData(&FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: *t as u32 }).0 == 0)
}
/// Is there anything the shelf can keep?
unsafe fn wanted(d: &IDataObject) -> bool {
    [HDROP_, TEXT, DIB, named("FileGroupDescriptorW"), named("UniformResourceLocatorW"), named("PNG")].iter().any(|f| has(d, *f))
}
/// What came in, in a form that no longer needs the other app.
#[derive(Debug, PartialEq)]
pub enum Got {
    Files(Vec<PathBuf>),
    Made(Vec<(String, Vec<u8>)>),
    Link(String, String),
    Text(String),
}
unsafe fn files(d: &IDataObject) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let f = FORMATETC { cfFormat: HDROP_, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
    let Ok(mut m) = d.GetData(&f) else { return vec![] };
    let h = HDROP(m.u.hGlobal.0);
    let v = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
        let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
        let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
        PathBuf::from(std::ffi::OsString::from_wide(&b[..n]))
    }).filter(|f| !f.as_os_str().is_empty()).collect();
    ReleaseStgMedium(&mut m);
    v
}
unsafe fn take(d: &IDataObject) -> Option<Got> {
    let text = |cf| read(d, cf, -1).map(|b| letters(&b)).filter(|s| !s.is_empty());
    let list = records(&read(d, named("FileGroupDescriptorW"), -1).unwrap_or_default());
    // the address, and the words on the link in the line below it
    let moz = text(named("text/x-moz-url"));
    let mut two = moz.as_deref().unwrap_or("").lines();
    let (first, title) = (two.next().map(str::to_string), two.next().unwrap_or("").trim().to_string());
    let png = named("PNG");
    let seen = Seen {
        files: files(d),
        made: list.iter().map(|l| l.0.clone()).collect(),
        not_meant: has(d, named(NOT_MEANT)),
        url: text(named("UniformResourceLocatorW")).or(first).map(|u| (u, title)),
        text: text(TEXT),
        picture: has(d, png) || has(d, DIB),
    };
    Some(match choose(seen, Path::exists)? {
        Pick::Files(f) => Got::Files(f),
        Pick::Link(u, t) => Got::Link(u, t),
        Pick::Text(t) => Got::Text(t),
        Pick::Made => {
            let cf = named("FileContents");
            let v: Vec<_> = list.iter().enumerate().filter(|l| !l.1 .1).filter_map(|(i, l)| Some((l.0.clone(), read(d, cf, i as i32)?))).collect();
            if v.is_empty() { return None }
            Got::Made(v)
        }
        Pick::Picture => {
            let png = read(d, png, -1).or_else(|| read(d, DIB, -1).and_then(|b| from_dib(&b)))?;
            Got::Made(vec![(format!("{} {}.png", crate::theme::tr("Gambar", "Picture"), chrono::Local::now().format("%H.%M.%S")), png)])
        }
    })
}
/// A plain picture without a file header, as PNG.
fn from_dib(b: &[u8]) -> Option<Vec<u8>> {
    let n = |i: usize| b.get(i..i + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (head, w, h, bits, how) = (n(0)? as usize, n(4)?, n(8)?, n(12)? >> 16, n(16)?);
    if w <= 0 || h == 0 || w as i64 * h.unsigned_abs() as i64 > 60_000_000 || !matches!(bits, 24 | 32) || !matches!(how, 0 | 3) {
        return None;
    }
    let (wide, high, px) = (w as usize, h.unsigned_abs() as usize, bits as usize / 8);
    let start = head + if how == 3 && head == 40 { 12 } else { 0 };
    let line = (wide * px + 3) & !3;
    let data = b.get(start..start + line * high)?;
    let i = image::RgbImage::from_fn(wide as u32, high as u32, |x, y| {
        let y = if h > 0 { high - 1 - y as usize } else { y as usize };
        let q = &data[y * line + x as usize * px..];
        image::Rgb([q[2], q[1], q[0]])
    });
    let mut out = std::io::Cursor::new(vec![]);
    i.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

// ------------------------------------------------------------ the way in

/// Something the shelf can keep is held over the Notch.
static OVER: AtomicBool = AtomicBool::new(false);
/// What is dragged comes from the shelf itself.
static OURS: AtomicBool = AtomicBool::new(false);
pub fn over() -> bool {
    OVER.load(Ordering::Relaxed)
}
pub fn ours() -> bool {
    OURS.load(Ordering::Relaxed)
}

#[implement(IDropTarget)]
struct Door {
    hwnd: isize,
    /// draws the picture the other app gave to what is dragged
    helper: Option<IDropTargetHelper>,
    can: Cell<bool>,
}
impl Door_Impl {
    unsafe fn answer(&self, at: &POINTL, e: *mut DROPEFFECT) -> DROPEFFECT {
        let on = self.can.get() && crate::rack::takes((at.x, at.y));
        // never "move": what is dragged stays where it is
        let d = if !on { DROPEFFECT_NONE } else if (*e).contains(DROPEFFECT_COPY) { DROPEFFECT_COPY } else if (*e).contains(DROPEFFECT_LINK) { DROPEFFECT_LINK } else { DROPEFFECT_NONE };
        *e = d;
        if OVER.swap(d != DROPEFFECT_NONE, Ordering::Relaxed) != (d != DROPEFFECT_NONE) {
            crate::pulse::repaint(crate::NOTCH_ID);
        }
        d
    }
    fn gone(&self) {
        self.can.set(false);
        if OVER.swap(false, Ordering::Relaxed) {
            crate::pulse::repaint(crate::NOTCH_ID);
        }
    }
}
impl IDropTarget_Impl for Door_Impl {
    fn DragEnter(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            self.can.set(!ours() && d.as_ref().is_some_and(|d| wanted(d)));
            let how = self.answer(at, e);
            if let Some(h) = &self.helper {
                let _ = h.DragEnter(HWND(self.hwnd as *mut _), d.as_ref(), &POINT { x: at.x, y: at.y }, how);
            }
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let how = self.answer(at, e);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: at.x, y: at.y }, how);
            }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.gone();
        if let Some(h) = &self.helper {
            unsafe { let _ = h.DragLeave(); }
        }
        Ok(())
    }
    fn Drop(&self, d: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let how = self.answer(at, e);
            if let Some(h) = &self.helper {
                let _ = h.Drop(d.as_ref(), &POINT { x: at.x, y: at.y }, how);
            }
            if let Some(d) = d.as_ref().filter(|_| how != DROPEFFECT_NONE) {
                match take(d) {
                    Some(g) => crate::rack::arrive(g, (at.x, at.y)),
                    None => {
                        *e = DROPEFFECT_NONE;
                        crate::wm::push_ui(crate::wm::UiEvent::Badge(crate::theme::tr("Yang ini tidak bisa disimpan di rak", "The shelf cannot keep this").into()));
                    }
                }
            }
        }
        self.gone();
        Ok(())
    }
}
/// Let this window take what is dropped on it. Call it on the thread of the window.
pub fn open_door(hwnd: isize) {
    unsafe {
        let _ = OleInitialize(None);
        let w = HWND(hwnd as *mut _);
        let _ = RevokeDragDrop(w);
        let t: IDropTarget = Door { hwnd, helper: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok(), can: Cell::new(false) }.into();
        if let Err(e) = RegisterDragDrop(w, &t) {
            crate::shared::log('e', format!("shelf: {e}"));
        }
    }
}

// ------------------------------------------------------------ the way out

#[derive(Default, Clone)]
pub struct Out {
    pub files: Vec<PathBuf>,
    /// address and title
    pub link: Option<(String, String)>,
    pub text: Option<String>,
}
unsafe fn put(d: &IDataObject, cf: u16, at: i32, bytes: &[u8]) -> Result<()> {
    let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
    let q = GlobalLock(g) as *mut u8;
    if q.is_null() {
        return Err(windows::core::Error::from_win32());
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), q, bytes.len());
    GlobalUnlock(g);
    let f = FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: at, tymed: TYMED_HGLOBAL.0 as u32 };
    let m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: HGLOBAL(g) }, pUnkForRelease: std::mem::ManuallyDrop::new(None) };
    d.SetData(&f, &m, true)
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
/// A name Windows takes for a file.
pub fn file_name(s: &str) -> String {
    let s: String = s.rsplit(['\\', '/']).next().unwrap_or("").chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { ' ' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').trim();
    let (stem, end) = s.rsplit_once('.').filter(|(_, e)| e.len() < 9).unwrap_or((s, ""));
    let stem: String = stem.chars().take(80).collect();
    let stem = if stem.trim().is_empty() { "file" } else { stem.trim() };
    if end.is_empty() { stem.into() } else { format!("{stem}.{end}") }
}
/// The content of the file Windows makes of a link.
pub fn shortcut(url: &str) -> String {
    format!("[InternetShortcut]\r\nURL={url}\r\n")
}
/// One file that exists only inside the drag, for a folder that takes it.
unsafe fn made(d: &IDataObject, name: &str, bytes: &[u8]) -> Result<()> {
    let mut r = vec![0u8; 4 + RECORD];
    r[0] = 1;
    // unicode names, and the size is known
    r[4..8].copy_from_slice(&0x8000_0040u32.to_le_bytes());
    r[72..76].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    let n = utf16(&file_name(name));
    r[76..76 + n.len()].copy_from_slice(&n);
    put(d, named("FileGroupDescriptorW"), -1, &r)?;
    put(d, named("FileContents"), 0, bytes)
}
/// Words and links with the file a folder makes of them. Browsers and chats would take that
/// file instead of the words, so only a folder and the desktop get to see it.
#[implement(IDataObject)]
struct Veil(IDataObject);
impl Veil {
    fn hides(cf: u16) -> bool {
        if cf != named("FileGroupDescriptorW") && cf != named("FileContents") {
            return false;
        }
        let (x, y) = p::cursor_pos();
        !matches!(p::class_name(p::root_at(x, y)).as_str(), "CabinetWClass" | "ExploreWClass" | "Progman" | "WorkerW")
    }
}
impl IDataObject_Impl for Veil_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
        unsafe { if Veil::hides((*f).cfFormat) { Err(DV_E_FORMATETC.into()) } else { self.0.GetData(f) } }
    }
    fn GetDataHere(&self, f: *const FORMATETC, m: *mut STGMEDIUM) -> Result<()> {
        unsafe { if Veil::hides((*f).cfFormat) { Err(DV_E_FORMATETC.into()) } else { self.0.GetDataHere(f, m) } }
    }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
        unsafe { if Veil::hides((*f).cfFormat) { DV_E_FORMATETC } else { self.0.QueryGetData(f) } }
    }
    fn GetCanonicalFormatEtc(&self, f: *const FORMATETC, o: *mut FORMATETC) -> HRESULT {
        unsafe { self.0.GetCanonicalFormatEtc(f, o) }
    }
    fn SetData(&self, f: *const FORMATETC, m: *const STGMEDIUM, release: BOOL) -> Result<()> {
        unsafe { self.0.SetData(f, m, release.as_bool()) }
    }
    /// Asked for once, before the drag begins: so all of them.
    fn EnumFormatEtc(&self, way: u32) -> Result<IEnumFORMATETC> {
        unsafe { self.0.EnumFormatEtc(way) }
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<'_, IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }
}
/// The first words of a text, for its name.
pub fn first_words(t: &str) -> String {
    let l = t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if l.chars().count() <= 40 { l.into() } else { format!("{}…", l.chars().take(39).collect::<String>().trim_end()) }
}
/// `file`: with the file a folder can make of words or a link.
unsafe fn parcel(o: &Out, file: bool) -> Result<IDataObject> {
    let l: Vec<*mut ITEMIDLIST> = o.files.iter().map(|f| ILCreateFromPathW(&HSTRING::from(f.as_os_str()))).filter(|q| !q.is_null()).collect();
    let raw: Vec<*const ITEMIDLIST> = l.iter().map(|q| *q as *const _).collect();
    let d: Result<IDataObject> = if raw.is_empty() { SHCreateDataObject(None, None, None) } else { SHCreateShellItemArrayFromIDLists(&raw).and_then(|a| a.BindToHandler(None, &BHID_DataObject)) };
    l.iter().for_each(|q| ILFree(Some(*q)));
    let d = d?;
    if let Some((url, title)) = &o.link {
        put(&d, named("UniformResourceLocatorW"), -1, &utf16(url))?;
        put(&d, named("text/x-moz-url"), -1, &utf16(&format!("{url}\n{}", if title.is_empty() { url } else { title })))?;
        put(&d, TEXT, -1, &utf16(url))?;
        let name = if title.is_empty() { crate::rack::host(url).to_string() } else { title.replace('.', " ") };
        if file { made(&d, &format!("{name}.url"), shortcut(url).as_bytes())? }
    } else if let Some(t) = &o.text {
        put(&d, TEXT, -1, &utf16(t))?;
        if file { made(&d, &format!("{}.txt", first_words(t).replace('.', " ")), t.as_bytes())? }
    }
    Ok(d)
}
/// A picture that hangs on the pointer, held in its middle.
unsafe fn dress(d: &IDataObject, i: &egui::ColorImage) -> Result<()> {
    let [w, h] = i.size.map(|n| n as i32);
    let head = windows_sys::Win32::Graphics::Gdi::BITMAPINFO { bmiHeader: windows_sys::Win32::Graphics::Gdi::BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }, ..std::mem::zeroed() };
    let mut bits = std::ptr::null_mut();
    let b = windows_sys::Win32::Graphics::Gdi::CreateDIBSection(std::ptr::null_mut(), &head, 0, &mut bits, std::ptr::null_mut(), 0);
    if b.is_null() || bits.is_null() {
        return Err(windows::core::Error::from_win32());
    }
    let to = std::slice::from_raw_parts_mut(bits as *mut [u8; 4], i.pixels.len());
    for (o, c) in to.iter_mut().zip(&i.pixels) {
        *o = [c.b(), c.g(), c.r(), c.a()];
    }
    let s: IDragSourceHelper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
    let r = s.InitializeFromBitmap(&SHDRAGIMAGE { sizeDragImage: SIZE { cx: w, cy: h }, ptOffset: POINT { x: w / 2, y: h * 5 / 8 }, hbmpDragImage: windows::Win32::Graphics::Gdi::HBITMAP(b), crColorKey: COLORREF(0xFFFF_FFFF) }, d);
    if r.is_err() {
        windows_sys::Win32::Graphics::Gdi::DeleteObject(b);
    }
    r
}
/// Hand it to whatever the pointer is let go over. Waits until that is over, on a thread of
/// its own: the Notch goes on moving. Windows gives the pointer only to the thread it was
/// pressed in, so for this time both hear the same input. True when somebody took it.
pub fn hand_out(o: &Out, look: Option<egui::ColorImage>, hwnd: isize) -> bool {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        if OleInitialize(None).is_err() {
            return false;
        }
        let (me, ui) = (GetCurrentThreadId(), GetWindowThreadProcessId(hwnd as *mut _, std::ptr::null_mut()));
        let mut taken = false;
        OURS.store(true, Ordering::SeqCst);
        AttachThreadInput(me, ui, 1);
        match parcel(o, true).map(|d| if o.files.is_empty() { Veil(d).into() } else { d }) {
            Ok(d) if p::key_down(1) => {
                if let Some(i) = look {
                    let _ = dress(&d, &i);
                }
                // never "move": the shelf forgets a thing, it does not take the file away
                taken = SHDoDragDrop(None, &d, None, DROPEFFECT_COPY | DROPEFFECT_LINK).is_ok_and(|e| e != DROPEFFECT_NONE);
            }
            Ok(_) => {}
            Err(e) => crate::shared::log('e', format!("shelf, out: {e}")),
        }
        AttachThreadInput(me, ui, 0);
        OURS.store(false, Ordering::SeqCst);
        // the release went to the other app. One without a place to it is not heard, so the
        // pointer comes back for a moment, to a corner where there is nothing
        PostMessageW(hwnd as *mut _, WM_MOUSEMOVE, 0, 0x0001_0001);
        PostMessageW(hwnd as *mut _, WM_LBUTTONUP, 0, 0);
        OleUninitialize();
        taken
    }
}
/// Put it on the clipboard, ready for Ctrl+V anywhere.
pub fn copy(o: Out) {
    std::thread::spawn(move || unsafe {
        if OleInitialize(None).is_ok() {
            match parcel(&o, false).and_then(|d| OleSetClipboard(&d)).and_then(|_| OleFlushClipboard()) {
                Ok(()) => {}
                Err(e) => crate::shared::log('e', format!("shelf, copy: {e}")),
            }
            OleUninitialize();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The formats each app sent on this PC, see the top of the file.
    #[test]
    fn what_real_apps_send_becomes_the_right_thing() {
        let url = |u: &str, t: &str| Some((u.to_string(), t.to_string()));
        let there = |f: &Path| f.starts_with(r"D:\x");
        let p = |s: &str| PathBuf::from(s);
        // Explorer
        assert_eq!(choose(Seen { files: vec![p(r"D:\x\a.txt")], made: vec!["a.txt".into()], ..Default::default() }, there), Some(Pick::Files(vec![p(r"D:\x\a.txt")])));
        // Chrome: words, a link, a picture from the web, a picture from this PC
        assert_eq!(choose(Seen { text: Some("words to carry".into()), ..Default::default() }, there), Some(Pick::Text("words to carry".into())));
        assert_eq!(choose(Seen { made: vec!["Link.url".into()], not_meant: true, url: url("https://a.example/x?a=1", "Link"), text: Some("https://a.example/x?a=1".into()), ..Default::default() }, there), Some(Pick::Link("https://a.example/x?a=1".into(), "Link".into())));
        assert_eq!(choose(Seen { made: vec!["p.png".into()], url: url("https://a.example/p.png", ""), text: Some("https://a.example/p.png".into()), ..Default::default() }, there), Some(Pick::Made));
        assert_eq!(choose(Seen { made: vec!["p.png".into()], url: url("file:///D:/x/p%20q.png", ""), ..Default::default() }, there), Some(Pick::Files(vec![p(r"D:\x\p q.png")])));
        // VS Code: one file, several files, and words that only look like a path
        assert_eq!(choose(Seen { made: vec!["b.txt.url".into()], not_meant: true, url: url("file:///d%3A/x/b.txt", ""), text: Some(r"D:\x\b.txt".into()), ..Default::default() }, there), Some(Pick::Files(vec![p(r"D:\x\b.txt")])));
        assert_eq!(choose(Seen { text: Some("D:\\x\\b.txt\r\nD:\\x\\c.txt".into()), ..Default::default() }, there), Some(Pick::Files(vec![p(r"D:\x\b.txt"), p(r"D:\x\c.txt")])));
        assert_eq!(choose(Seen { text: Some(r"C:\nowhere\b.txt".into()), ..Default::default() }, there), Some(Pick::Text(r"C:\nowhere\b.txt".into())));
        assert_eq!(choose(Seen { picture: true, ..Default::default() }, there), Some(Pick::Picture));
        assert_eq!(choose(Seen { text: Some("  \n".into()), ..Default::default() }, there), None);
        assert_eq!(local("file://server/share/a.txt"), Some(p(r"\\server\share\a.txt")));
    }

    #[test]
    fn names_from_elsewhere_cannot_leave_the_folder() {
        for (a, b) in [(r"..\..\evil.exe", "evil.exe"), ("a/b:c?.png", "b c.png"), ("..", "file"), ("", "file"), ("rapat. ", "rapat"), ("日本.txt", "日本.txt")] {
            assert_eq!(file_name(a), b);
        }
        assert!(file_name(&"x".repeat(900)).len() <= 80);
        assert_eq!(first_words("\n  Rapat jam 3 \nlagi"), "Rapat jam 3");
    }

    /// What goes out can be read back in as the same thing, through the objects of Windows.
    #[test]
    fn what_goes_out_comes_back_the_same() {
        let dir = std::env::temp_dir().join(format!("lanekit-ole-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f: Vec<PathBuf> = ["a b.txt", "日本.txt"].iter().map(|n| dir.join(n)).collect();
        f.iter().for_each(|f| std::fs::write(f, "x").unwrap());
        unsafe {
            OleInitialize(None).unwrap();
            let round = |o: Out| take(&parcel(&o, false).unwrap()).unwrap();
            assert_eq!(round(Out { files: f.clone(), ..Default::default() }), Got::Files(f.clone()));
            assert_eq!(round(Out { text: Some("Rapat jam 3 日本\r\nbaris dua".into()), ..Default::default() }), Got::Text("Rapat jam 3 日本\r\nbaris dua".into()));
            assert_eq!(round(Out { link: Some(("https://a.example/x".into(), "Judul".into())), ..Default::default() }), Got::Link("https://a.example/x".into(), "Judul".into()));
            // a folder finds a file in it
            let d = parcel(&Out { text: Some("isi catatan".into()), ..Default::default() }, true).unwrap();
            assert_eq!(records(&read(&d, named("FileGroupDescriptorW"), -1).unwrap()), [("isi catatan.txt".to_string(), false)]);
            assert_eq!(read(&d, named("FileContents"), 0).unwrap(), b"isi catatan");
            OleUninitialize();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_bare_picture_becomes_a_file() {
        // two by two, 24 bits, from the bottom up
        let mut b = vec![0u8; 40];
        b[0] = 40;
        b[4] = 2;
        b[8] = 2;
        b[12] = 1;
        b[14] = 24;
        b.extend([255, 0, 0, 0, 255, 0, 0, 0, 0, 0, 255, 9, 9, 9, 0, 0]);
        let i = image::load_from_memory(&from_dib(&b).unwrap()).unwrap().to_rgb8();
        assert_eq!((i.dimensions(), i.get_pixel(0, 1).0, i.get_pixel(1, 1).0, i.get_pixel(0, 0).0), ((2, 2), [0, 0, 255], [0, 255, 0], [255, 0, 0]));
        assert!(from_dib(&b[..50]).is_none());
    }
}
