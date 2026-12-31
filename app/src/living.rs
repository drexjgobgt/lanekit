//! The process that paints a living wallpaper: `lanekit --live <pid of LaneKit>`. Its window lies
//! among those of the desktop, behind the icons and in front of the wallpaper. It ends with
//! LaneKit, however that ends, and stands still whenever nobody can see it.

use crate::live::{self, Clock, Order, Sprite, CELL};
use crate::platform as p;
use egui::{vec2, ColorImage};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, Result, BSTR, HSTRING};
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::{Common::*, *};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows_numerics::Matrix3x2;
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

pub const AGAIN: u32 = wm::WM_APP + 1;
/// Answers with the number of pictures painted so far.
pub const COUNT: u32 = wm::WM_APP + 2;
/// Answers 1 while it stands still, 2 while a video plays, 0 otherwise.
pub const ASLEEP: u32 = wm::WM_APP + 3;
pub const END: u32 = wm::WM_CLOSE;

/// The window that hears LaneKit; the one with the picture belongs to the desktop.
pub fn find() -> isize {
    unsafe { wm::FindWindowW(p::wide(live::CLASS).as_ptr(), std::ptr::null()) as isize }
}
pub fn say(w: isize, msg: u32) {
    if w != 0 {
        unsafe { wm::PostMessageW(w as _, msg, 0, 0) };
    }
}

static VIEW: AtomicIsize = AtomicIsize::new(0);
static STALE: AtomicBool = AtomicBool::new(true);
static MOVED: AtomicBool = AtomicBool::new(false);
static LEAVE: AtomicBool = AtomicBool::new(false);
static DARK: AtomicBool = AtomicBool::new(false);
static PAINTED: AtomicU32 = AtomicU32::new(0);
static STATE: AtomicI32 = AtomicI32::new(0);

// ---------------------------------------------------------------- the place behind the icons

/// Ask Explorer for the layer between wallpaper and icons and put a window there. No code of ours
/// runs in Explorer: a window may belong to another one of any program.
unsafe fn settle(inst: *mut core::ffi::c_void) -> isize {
    use windows_sys::Win32::Foundation::*;
    unsafe {
        let progman = wm::FindWindowW(p::wide("Progman").as_ptr(), std::ptr::null());
        if progman.is_null() {
            return 0;
        }
        let mut r = 0;
        wm::SendMessageTimeoutW(progman, 0x052C, 0xD, 1, wm::SMTO_ABORTIFHUNG, 1000, &mut r);
        let icons = |w: HWND| wm::FindWindowExW(w, std::ptr::null_mut(), p::wide("SHELLDLL_DefView").as_ptr(), std::ptr::null());
        // Windows 11 24H2 keeps all of it inside one window; before, the wallpaper had one of its own
        let raised = wm::GetWindowLongPtrW(progman, wm::GWL_EXSTYLE) as u32 & wm::WS_EX_NOREDIRECTIONBITMAP != 0;
        let host = if raised {
            progman
        } else {
            unsafe extern "system" fn look(w: HWND, out: LPARAM) -> BOOL {
                unsafe {
                    if !wm::FindWindowExW(w, std::ptr::null_mut(), p::wide("SHELLDLL_DefView").as_ptr(), std::ptr::null()).is_null() {
                        *(out as *mut HWND) = wm::FindWindowExW(std::ptr::null_mut(), w, p::wide("WorkerW").as_ptr(), std::ptr::null());
                    }
                }
                1
            }
            let mut found: HWND = std::ptr::null_mut();
            wm::EnumWindows(Some(look), &mut found as *mut _ as LPARAM);
            if found.is_null() { progman } else { found }
        };
        let w = wm::CreateWindowExW(wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT | wm::WS_EX_NOACTIVATE | wm::WS_EX_NOPARENTNOTIFY, p::wide("LaneKitLiveView").as_ptr(), std::ptr::null(), wm::WS_CHILD, 0, 0, 1, 1, host, std::ptr::null_mut(), inst as _, std::ptr::null());
        if w.is_null() {
            return 0;
        }
        wm::SetLayeredWindowAttributes(w, 0, 255, wm::LWA_ALPHA);
        put(w as isize, host as isize);
        let view = icons(host);
        if raised && !view.is_null() {
            wm::SetWindowPos(w, view, 0, 0, 0, 0, wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOACTIVATE);
        }
        w as isize
    }
}
/// Over the main screen; the host may begin further to the left, on another one.
unsafe fn put(w: isize, host: isize) {
    let (m, o) = (p::primary_monitor().0, p::window_rect(host));
    unsafe { wm::SetWindowPos(w as _, std::ptr::null_mut(), m.l - o.l, m.t - o.t, m.w(), m.h(), wm::SWP_NOZORDER | wm::SWP_NOACTIVATE) };
}

/// Go over into the picture that stays, and end.
fn leave() {
    LEAVE.store(true, SeqCst);
    STALE.store(true, SeqCst);
}
/// Begin anew in another process.
fn again(boss: u32) -> ! {
    use std::os::windows::process::CommandExt;
    std::thread::sleep(Duration::from_millis(1500));
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).args(["--live", &boss.to_string()]).creation_flags(0x0800_0000).spawn();
    }
    std::process::exit(0)
}

unsafe extern "system" fn hear(w: windows_sys::Win32::Foundation::HWND, msg: u32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::System::Power::POWERBROADCAST_SETTING;
    match msg {
        AGAIN => {
            LEAVE.store(false, SeqCst);
            STALE.store(true, SeqCst);
        }
        COUNT => return PAINTED.load(SeqCst) as isize,
        ASLEEP => return STATE.load(SeqCst) as isize,
        wm::WM_CLOSE => leave(),
        wm::WM_DISPLAYCHANGE => MOVED.store(true, SeqCst),
        // the screen was switched off or on
        wm::WM_POWERBROADCAST if wp == 0x8013 && lp != 0 => DARK.store(unsafe { (*(lp as *const POWERBROADCAST_SETTING)).Data[0] } == 0, SeqCst),
        _ => return unsafe { wm::DefWindowProcW(w, msg, wp, lp) },
    }
    0
}

/// Body of `lanekit --live <pid>`.
pub fn run(boss: u32) {
    if find() != 0 {
        return;
    }
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(-4isize as _);
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let names = [p::wide(live::CLASS), p::wide("LaneKitLiveView")];
        for (i, f) in [hear as unsafe extern "system" fn(_, _, _, _) -> _, wm::DefWindowProcW].into_iter().enumerate() {
            wm::RegisterClassW(&wm::WNDCLASSW { lpfnWndProc: Some(f), hInstance: inst, lpszClassName: names[i].as_ptr(), ..std::mem::zeroed() });
        }
        let ears = wm::CreateWindowExW(wm::WS_EX_TOOLWINDOW, names[0].as_ptr(), std::ptr::null(), wm::WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
        let bell = ears as isize;
        let screen = windows_sys::core::GUID { data1: 0x6fe69556, data2: 0x704a, data3: 0x47a0, data4: [0x8f, 0x24, 0xc2, 0x8d, 0x93, 0x6f, 0xda, 0x47] };
        windows_sys::Win32::System::Power::RegisterPowerSettingNotification(ears as _, &screen, 0);
        std::thread::spawn(move || {
            p::wait_for_process(boss);
            leave();
            std::thread::sleep(Duration::from_secs(2));
            std::process::exit(0);
        });
        // at sign-in Explorer may still be on its way
        for _ in 0..40 {
            let v = settle(inst);
            VIEW.store(v, SeqCst);
            if v != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        std::thread::spawn(move || {
            let from = Instant::now();
            if let Err(e) = paint() {
                let _ = std::fs::write(crate::config::Config::dir().join("live-error.txt"), format!("{e:?}"));
                // the driver of the graphics card began anew; not one that never works
                if from.elapsed().as_secs() > 20 {
                    say(bell, AGAIN + 9);
                    std::thread::sleep(Duration::from_secs(5));
                }
            }
            std::process::exit(0);
        });
        wm::SetTimer(ears, 1, 1000, None);
        let mut m: wm::MSG = std::mem::zeroed();
        while wm::GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            // or Explorer began anew and took the window with it
            if m.message == AGAIN + 9 || m.message == wm::WM_TIMER && !p::is_window(VIEW.load(SeqCst)) {
                wm::DestroyWindow(ears);
                again(boss);
            }
            if MOVED.swap(false, SeqCst) {
                let v = VIEW.load(SeqCst);
                put(v, wm::GetParent(v as _) as isize);
                STALE.store(true, SeqCst);
            }
            wm::DispatchMessageW(&m);
        }
    }
}

// ---------------------------------------------------------------- can anybody see it

/// Is the main screen covered by windows, or locked?
fn covered(boss_and_me: [u32; 2]) -> bool {
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    struct Left {
        rest: HRGN,
        not: [u32; 2],
        done: bool,
    }
    unsafe extern "system" fn each(w: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let left = &mut *(l as *mut Left);
            let h = w as isize;
            if wm::IsWindowVisible(w) == 0 || p::is_minimized(h) || p::is_cloaked(h) || left.not.contains(&p::window_pid(h)) {
                return 1;
            }
            let (mut a, mut how) = (255u8, 0u32);
            let ex = wm::GetWindowLongPtrW(w, wm::GWL_EXSTYLE) as u32;
            if ex & wm::WS_EX_LAYERED != 0 && (wm::GetLayeredWindowAttributes(w, std::ptr::null_mut(), &mut a, &mut how) == 0 || how & wm::LWA_ALPHA == 0 || a < 255) {
                return 1; // it can be seen through
            }
            if matches!(p::class_name(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                return 1;
            }
            let f = p::frame_rect(h);
            if f.w() < 200 || f.h() < 200 {
                return 1;
            }
            // the gap between windows side by side is no reason to paint
            let r = CreateRectRgn(f.l - 14, f.t - 14, f.r + 14, f.b + 14);
            left.done = CombineRgn(left.rest, left.rest, r, RGN_DIFF) == NULLREGION;
            DeleteObject(r as _);
            !left.done as i32
        }
    }
    unsafe {
        let desk = windows_sys::Win32::System::StationsAndDesktops::OpenInputDesktop(0, 0, 1);
        if desk.is_null() {
            return true; // locked, or a question of Windows in front of everything
        }
        windows_sys::Win32::System::StationsAndDesktops::CloseDesktop(desk);
        // without the taskbar's strip
        let (m, work) = p::primary_monitor();
        let r = if work.w() > 0 { work } else { m };
        let mut l = Left { rest: CreateRectRgn(r.l, r.t, r.r, r.b), not: boss_and_me, done: false };
        wm::EnumWindows(Some(each), &mut l as *mut _ as LPARAM);
        DeleteObject(l.rest as _);
        l.done
    }
}
fn on_battery() -> bool {
    unsafe {
        let mut s: windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS = std::mem::zeroed();
        windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0
    }
}

// ---------------------------------------------------------------- painting

struct Gpu {
    d3d: ID3D11Device,
    dc: ID2D1DeviceContext3,
    chain: IDXGISwapChain1,
    target: Option<ID2D1Bitmap1>,
    size: (u32, u32),
    batch: ID2D1SpriteBatch,
}
const PIXEL: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
impl Gpu {
    unsafe fn new(view: isize) -> Result<Self> {
        unsafe {
            let mut d3d = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
            let d3d: ID3D11Device = d3d.unwrap();
            let _ = d3d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); // the video decoder uses it too
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            dxgi.SetMaximumFrameLatency(1)?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let m = p::primary_monitor().0;
            let size = (m.w() as u32, m.h() as u32);
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: size.0, Height: size.1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let chain = factory.CreateSwapChainForHwnd(&d3d, HWND(view as _), &desc, None, None)?;
            let d2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dc: ID2D1DeviceContext3 = d2.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?.cast()?;
            let batch = dc.CreateSpriteBatch()?;
            let mut g = Gpu { d3d, dc, chain, target: None, size, batch };
            g.aim()?;
            Ok(g)
        }
    }
    unsafe fn aim(&mut self) -> Result<()> {
        unsafe {
            let s: IDXGISurface = self.chain.GetBuffer(0)?;
            let prop = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { alphaMode: D2D1_ALPHA_MODE_IGNORE, ..PIXEL }, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() };
            let t = self.dc.CreateBitmapFromDxgiSurface(&s, Some(&prop))?;
            self.dc.SetTarget(&t);
            self.target = Some(t);
            Ok(())
        }
    }
    unsafe fn resize(&mut self) -> Result<()> {
        let m = p::primary_monitor().0;
        let size = (m.w() as u32, m.h() as u32);
        if size != self.size {
            unsafe {
                self.dc.SetTarget(None);
                self.target = None;
                self.chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
            self.size = size;
            unsafe { self.aim()? };
        }
        Ok(())
    }
    unsafe fn bitmap(&self, i: &ColorImage) -> Result<ID2D1Bitmap1> {
        let px: Vec<u8> = i.pixels.iter().flat_map(|c| [c.b(), c.g(), c.r(), c.a()]).collect();
        let prop = D2D1_BITMAP_PROPERTIES1 { pixelFormat: PIXEL, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: i.size[0] as u32, height: i.size[1] as u32 }, Some(px.as_ptr() as _), i.size[0] as u32 * 4, &prop) }
    }
    /// The picture at the size of the screen, cut the way Windows does it.
    unsafe fn picture(&self, path: &str) -> Option<ID2D1Bitmap1> {
        let read = |p: &std::path::Path| image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok();
        // Windows keeps a copy of its own, also of a file that is gone by now
        let i = read(path.as_ref()).or_else(|| if path.is_empty() { None } else { read(&std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper")) })?;
        let (w, h) = self.size;
        let i = i.resize_to_fill(w, h, image::imageops::FilterType::CatmullRom).to_rgb8();
        unsafe { self.bitmap(&ColorImage::from_rgb([w as usize, h as usize], &i)).ok() }
    }
}

/// Windows N plays no videos until its media pack is there; calling into a missing DLL would end us.
fn plays() -> Result<()> {
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
    let all = ["mfplat.dll", "mfreadwrite.dll"].iter().all(|d| unsafe { !LoadLibraryW(p::wide(d).as_ptr()).is_null() });
    if all { Ok(()) } else { Err(windows::core::Error::from_win32()) }
}
#[implement(IMFMediaEngineNotify)]
struct Notes;
static BROKEN: AtomicBool = AtomicBool::new(false);
impl IMFMediaEngineNotify_Impl for Notes_Impl {
    fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            BROKEN.store(true, SeqCst);
        }
        Ok(())
    }
}
struct Video {
    path: String,
    engine: IMFMediaEngine,
    /// the newest picture, and the same for Direct2D
    texture: ID3D11Texture2D,
    bitmap: ID2D1Bitmap1,
    mute: bool,
    any: bool,
    /// keeps the decoder and the painter on one device
    _shared: IMFDXGIDeviceManager,
}
impl Video {
    unsafe fn new(g: &Gpu, path: &str, mute: bool) -> Result<Self> {
        plays()?;
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let (mut token, mut shared) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut shared)?;
            let shared: IMFDXGIDeviceManager = shared.unwrap();
            shared.ResetDevice(&g.d3d, token)?;
            let mut a = None;
            MFCreateAttributes(&mut a, 3)?;
            let a: IMFAttributes = a.unwrap();
            let notes: IMFMediaEngineNotify = Notes.into();
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notes)?;
            a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &shared)?;
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL)?;
            // without a sound it does not open the speaker at all
            let engine = f.CreateInstance(if mute { MF_MEDIA_ENGINE_FORCEMUTE.0 as u32 } else { 0 }, &a)?;
            BROKEN.store(false, SeqCst);
            engine.SetLoop(true)?;
            engine.SetAutoPlay(true)?;
            engine.SetSource(&BSTR::from(path))?;
            let desc = D3D11_TEXTURE2D_DESC { Width: g.size.0, Height: g.size.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
            let mut t = None;
            g.d3d.CreateTexture2D(&desc, None, Some(&mut t))?;
            let texture = t.unwrap();
            let prop = D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { alphaMode: D2D1_ALPHA_MODE_IGNORE, ..PIXEL }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
            let bitmap = g.dc.CreateBitmapFromDxgiSurface(&texture.cast::<IDXGISurface>()?, Some(&prop))?;
            Ok(Video { path: path.into(), engine, texture, bitmap, mute, any: false, _shared: shared })
        }
    }
    /// Is there a new picture at this moment? `S_FALSE` says no, which `Result` cannot tell.
    unsafe fn due(&self) -> bool {
        let mut at = 0i64;
        unsafe { (self.engine.vtable().OnVideoStreamTick)(self.engine.as_raw(), &mut at) == windows::Win32::Foundation::S_OK }
    }
    /// Put it on `into`, which is as large as the screen.
    unsafe fn put(&mut self, into: &ID3D11Texture2D, size: (u32, u32)) -> bool {
        unsafe {
            let (mut w, mut h) = (0, 0);
            if self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)).is_err() || w == 0 || h == 0 {
                return false;
            }
            // fill the screen, cut what is too much on both sides
            let (video, screen) = (w as f32 / h as f32, size.0 as f32 / size.1 as f32);
            let (x, y) = if video > screen { ((1.0 - screen / video) / 2.0, 0.0) } else { (0.0, (1.0 - video / screen) / 2.0) };
            let from = MFVideoNormalizedRect { left: x, top: y, right: 1.0 - x, bottom: 1.0 - y };
            let to = RECT { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 };
            let ok = self.engine.TransferVideoFrame(into, Some(&from), &to, None).is_ok();
            self.any |= ok;
            ok
        }
    }
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = unsafe { self.engine.Shutdown() };
    }
}

fn read() -> Option<Order> {
    std::fs::read_to_string(live::order_file()).ok().and_then(|s| serde_json::from_str(&s).ok())
}
/// The desktop's own colour: what Windows shows where there is no picture.
fn plain() -> D2D1_COLOR_F {
    let c = unsafe { windows_sys::Win32::Graphics::Gdi::GetSysColor(windows_sys::Win32::Graphics::Gdi::COLOR_BACKGROUND) };
    let part = |s: u32| (c >> s & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: part(0), g: part(8), b: part(16), a: 1.0 }
}

/// The thread that paints. It never waits for the one with the windows, nor that one for it:
/// Explorer shares its input with that one.
fn paint() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let view = VIEW.load(SeqCst);
        if view == 0 {
            return Err(windows::core::Error::from_win32());
        }
        let mut g = Gpu::new(view)?;
        let me = [std::process::id(), std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(0)];
        let mut o = Order::default();
        // the wallpaper, and the one before it while the new one comes up over it
        let (mut back, mut old, mut since): (Option<ID2D1Bitmap1>, Option<ID2D1Bitmap1>, Instant) = (None, None, Instant::now());
        let mut film: Option<Video> = None;
        let mut sheet: Option<ID2D1Bitmap1> = None;
        let mut clock = Clock::default();
        let (mut parts, mut there, mut dim, mut air) = (Vec::<Sprite>::new(), 0.0f32, 0.0f32, String::new());
        let (mut last, mut seen, mut asleep) = (Instant::now(), None::<Instant>, false);
        let (mut shown, mut turn, mut film_there) = (false, 0u32, 0.0f32);
        loop {
            if STALE.swap(false, SeqCst) {
                // one that cannot be read changes nothing; without any there is nothing to show
                let mut new = match read() {
                    Some(n) => n,
                    None if shown => o.clone(),
                    None => return Ok(()),
                };
                if LEAVE.load(SeqCst) {
                    if !shown {
                        return Ok(());
                    }
                    new.video.clear();
                }
                let size = g.size;
                g.resize()?;
                let mute = new.volume == 0;
                let other = film.as_ref().is_some_and(|f| f.path != new.video || f.mute != mute || size != g.size);
                if new.picture != o.picture || size != g.size || back.is_none() {
                    old = back.take();
                    back = g.picture(&new.picture);
                    since = Instant::now();
                }
                // the last picture of the film goes over into what comes now
                if let Some(mut f) = film.take_if(|_| other).filter(|f| f.any && film_there > 0.0 && size == g.size) {
                    let t = f.texture.clone();
                    f.put(&t, g.size);
                    old = Some(f.bitmap.clone());
                    since = Instant::now();
                }
                if film.is_none() {
                    film_there = 0.0;
                    if !new.video.is_empty() {
                        film = Video::new(&g, &new.video, mute).ok();
                    }
                }
                if let Some(f) = &film {
                    let rate = new.rate as f64 / 100.0;
                    let _ = f.engine.SetDefaultPlaybackRate(rate);
                    let _ = f.engine.SetPlaybackRate(rate);
                    let _ = f.engine.SetVolume(new.volume as f64 / 100.0);
                }
                o = new;
                (seen, asleep) = (None, false); // a film that is new does not know it should stand still
                last = Instant::now();
            }
            let leave = LEAVE.load(SeqCst);
            if seen.is_none_or(|t| t.elapsed() > Duration::from_millis(400)) {
                seen = Some(Instant::now());
                let still = shown && !leave && (DARK.load(SeqCst) || o.battery && on_battery() || covered(me));
                if still != asleep {
                    asleep = still;
                    if let Some(f) = &film {
                        let _ = if still { f.engine.Pause() } else { f.engine.Play() };
                    }
                    if still {
                        // give the memory of the graphics card back that only painting needs
                        g.d3d.cast::<IDXGIDevice3>()?.Trim();
                    }
                    last = Instant::now();
                }
            }
            STATE.store(if asleep { 1 } else if film.as_ref().is_some_and(|f| f.any) { 2 } else { 0 }, SeqCst);
            if asleep {
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            p::next_frame();
            turn = turn.wrapping_add(1);
            // half of the pictures of the screen are enough for what drifts slowly
            let every = if o.fps >= 60 { 1 } else { (p::refresh_time().recip() / 30.0).round().max(1.0) as u32 };
            let due = film.as_ref().is_some_and(|f| f.due());
            // nothing goes over the film: straight onto the screen with it
            if due && film_there >= 1.0 && !leave && !o.moves() && there <= 0.0 && o.dim == 0 && dim <= 0.0 {
                let f = film.as_mut().unwrap();
                if f.put(&g.chain.GetBuffer(0)?, g.size) {
                    g.chain.Present(0, DXGI_PRESENT(0)).ok()?;
                    PAINTED.fetch_add(1, SeqCst);
                }
                last = Instant::now();
                continue;
            }
            let fresh = due && film.as_mut().is_some_and(|f| { let t = f.texture.clone(); f.put(&t, g.size) });
            let coming = since.elapsed().as_secs_f32() < 0.7;
            // what falls leaves before something else begins to fall
            if there <= 0.0 && air != o.effect {
                sheet = o.moves().then(|| g.bitmap(&live::sheet(&o.effect))).transpose()?;
                clock = Clock::new(o.wind);
                air = o.effect.clone();
            }
            let falls = o.moves() && !leave && air == o.effect;
            let dark = if leave { 0.0 } else { o.dim as f32 / 100.0 };
            let busy = coming || leave || !falls && there > 0.0 || dim != dark || film.is_some() && film_there < 1.0;
            let mine = turn % every == 0;
            if !(shown && (!mine || !(o.moves() || busy)) && !fresh) {
                let dt = last.elapsed().as_secs_f32().min(0.1);
                last = Instant::now();
                clock.go(dt, o.speed, o.wind);
                let to = |v: &mut f32, goal: f32, t: f32| *v += (goal - *v).clamp(-dt / t, dt / t);
                to(&mut there, falls as u8 as f32, if falls { 0.8 } else { 0.35 });
                to(&mut dim, dark, 0.8);
                if film.as_ref().is_some_and(|f| f.any) {
                    to(&mut film_there, 1.0, 0.6);
                }
                let (w, h) = (g.size.0 as f32, g.size.1 as f32);
                let all = D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h };
                let dc = &g.dc;
                dc.BeginDraw();
                let come = (since.elapsed().as_secs_f32() / 0.6).min(1.0);
                let come = come * come * (3.0 - 2.0 * come);
                let full = film_there >= 1.0;
                if let Some(b) = old.as_ref().filter(|_| come < 1.0 && !full) {
                    dc.DrawBitmap(b, Some(&all), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
                } else if !full && back.is_none() {
                    dc.Clear(Some(&plain()));
                }
                if let Some(b) = back.as_ref().filter(|_| !full) {
                    dc.DrawBitmap(b, Some(&all), if old.is_some() { come } else { 1.0 }, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
                }
                if come >= 1.0 {
                    old = None;
                }
                if let Some(f) = film.as_ref().filter(|f| f.any) {
                    dc.DrawBitmap(&f.bitmap, Some(&all), film_there, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
                }
                if dim > 0.003 {
                    let b = dc.CreateSolidColorBrush(&D2D1_COLOR_F { a: dim, ..Default::default() }, None)?;
                    dc.FillRectangle(&all, &b);
                }
                if let Some(s) = sheet.as_ref().filter(|_| there > 0.0) {
                    live::sprites(&air, o.amount.max(1), &clock, vec2(w, h), h / 864.0, &mut parts);
                    g.batch.Clear();
                    let to: Vec<D2D_RECT_F> = parts.iter().map(|s| D2D_RECT_F { left: -s.size.x / 2.0, top: -s.size.y / 2.0, right: s.size.x / 2.0, bottom: s.size.y / 2.0 }).collect();
                    let from: Vec<D2D_RECT_U> = parts.iter().map(|s| D2D_RECT_U { left: (s.cell * CELL) as u32, top: 0, right: ((s.cell + 1) * CELL) as u32, bottom: CELL as u32 }).collect();
                    let tint: Vec<D2D1_COLOR_F> = parts.iter().map(|s| { let a = s.a * there; D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a } }).collect();
                    let way: Vec<Matrix3x2> = parts.iter().map(|s| { let (n, c) = s.turn.sin_cos(); Matrix3x2 { M11: c, M12: n, M21: -n, M22: c, M31: s.at.x, M32: s.at.y } }).collect();
                    if !parts.is_empty() {
                        g.batch.AddSprites(parts.len() as u32, to.as_ptr(), Some(from.as_ptr()), Some(tint.as_ptr()), Some(way.as_ptr()), 16, 16, 16, 24)?;
                        dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                        dc.DrawSpriteBatch(&g.batch, 0, parts.len() as u32, s, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_SPRITE_OPTIONS_NONE);
                    }
                }
                dc.EndDraw(None, None)?;
                g.chain.Present(0, DXGI_PRESENT(0)).ok()?;
                PAINTED.fetch_add(1, SeqCst);
                if !shown {
                    shown = true; // only now, so nobody sees an empty window
                    wm::ShowWindowAsync(view as _, wm::SW_SHOWNA);
                }
                if leave && there <= 0.0 && dim <= 0.003 && come >= 1.0 {
                    return Ok(());
                }
            }
            if BROKEN.swap(false, SeqCst) {
                film = None;
                film_there = 0.0;
            }
        }
    }
}

// ---------------------------------------------------------------- a still of a video

/// Body of `lanekit --still <video> <file>`: one picture from a little after the beginning.
pub fn still(video: &str, into: &str) -> Result<()> {
    plays()?;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        let mut a = None;
        MFCreateAttributes(&mut a, 1)?;
        let a: IMFAttributes = a.unwrap();
        a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        let r = MFCreateSourceReaderFromURL(&HSTRING::from(video), &a)?;
        let first = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        r.SetCurrentMediaType(first, None, &t)?;
        let mut best = None;
        for _ in 0..40 {
            let (mut flags, mut s) = (0, None);
            r.ReadSample(first, 0, None, Some(&mut flags), None, Some(&mut s))?;
            if s.is_some() {
                best = s;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        let got = r.GetCurrentMediaType(first)?;
        let size = got.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((size >> 32) as usize, size as u32 as usize);
        let step = got.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(w as i32 * 4, |v| v as i32);
        let b = best.ok_or(windows::core::Error::from_win32())?.ConvertToContiguousBuffer()?;
        let (mut at, mut n) = (std::ptr::null_mut(), 0);
        b.Lock(&mut at, None, Some(&mut n))?;
        let px = std::slice::from_raw_parts(at, n as usize);
        let line = step.unsigned_abs() as usize;
        let i = image::RgbImage::from_fn(w as u32, h as u32, |x, y| {
            let y = if step < 0 { h - 1 - y as usize } else { y as usize };
            let q = y * line + x as usize * 4;
            px.get(q..q + 3).map_or(image::Rgb([0; 3]), |c| image::Rgb([c[2], c[1], c[0]]))
        });
        let _ = b.Unlock();
        let i = image::DynamicImage::ImageRgb8(i);
        let i = if w > 1920 { i.resize(1920, 1920, image::imageops::FilterType::Triangle) } else { i };
        let f = std::fs::File::create(into).map_err(|_| windows::core::Error::from_win32())?;
        let _ = i.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(f, 92));
        Ok(())
    }
}
