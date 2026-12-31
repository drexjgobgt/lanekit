//! Volume, screen brightness, radios and the song that is playing.

use crate::icons::com;
use egui::{Color32, ColorImage};
use std::sync::{Arc, Mutex};
use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};
use windows::Win32::Media::Audio::{eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

fn endpoint() -> Option<IAudioEndpointVolume> {
    com();
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        e.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// (0..=100, muted)
pub fn volume() -> Option<(u32, bool)> {
    let e = endpoint()?;
    unsafe { Some(((e.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u32, e.GetMute().ok()?.as_bool())) }
}
pub fn set_volume(v: u32) {
    if let Some(e) = endpoint() {
        unsafe {
            let _ = e.SetMasterVolumeLevelScalar(v.min(100) as f32 / 100.0, std::ptr::null());
            let _ = e.SetMute(v == 0, std::ptr::null());
        }
    }
}
pub fn toggle_mute() {
    if let (Some(e), Some((_, m))) = (endpoint(), volume()) {
        unsafe {
            let _ = e.SetMute(!m, std::ptr::null());
        }
    }
}

// ---- brightness of the built-in screen

fn lcd<T>(f: impl FnOnce(windows_sys::Win32::Foundation::HANDLE) -> T) -> Option<T> {
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Storage::FileSystem::*;
    unsafe {
        let h = CreateFileW(crate::platform::wide("\\\\.\\LCD").as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let r = f(h);
        CloseHandle(h);
        Some(r)
    }
}
pub fn brightness() -> Option<u32> {
    let mut b = [0u8; 3];
    let mut n = 0;
    let ok = lcd(|h| unsafe { windows_sys::Win32::System::IO::DeviceIoControl(h, 0x0023_0498, std::ptr::null(), 0, b.as_mut_ptr() as *mut _, 3, &mut n, std::ptr::null_mut()) })?;
    (ok != 0).then(|| if b[0] == 1 { b[1] } else { b[2] } as u32)
}
pub fn set_brightness(v: u32) {
    let b = [3u8, v.clamp(1, 100) as u8, v.clamp(1, 100) as u8];
    let mut n = 0;
    lcd(|h| unsafe { windows_sys::Win32::System::IO::DeviceIoControl(h, 0x0023_049C, b.as_ptr() as *const _, 3, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut()) });
}

// ---- Wi-Fi and Bluetooth

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Radios {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
}
pub fn radios() -> Radios {
    use windows::Devices::Radios::*;
    com();
    let mut r = Radios::default();
    if let Ok(list) = Radio::GetRadiosAsync().and_then(|a| a.get()) {
        for x in list {
            let on = x.State().map(|s| s == RadioState::On).unwrap_or(false);
            match x.Kind() {
                Ok(RadioKind::WiFi) => r.wifi = Some(on),
                Ok(RadioKind::Bluetooth) => r.bluetooth = Some(on),
                _ => {}
            }
        }
    }
    r
}
pub fn set_radio(bluetooth: bool, on: bool) {
    // a test that goes wrong must never take the user's connection away
    if crate::platform::test_title().is_some() {
        return;
    }
    use windows::Devices::Radios::*;
    com();
    let _ = Radio::RequestAccessAsync().and_then(|a| a.get());
    if let Ok(list) = Radio::GetRadiosAsync().and_then(|a| a.get()) {
        let want = if bluetooth { RadioKind::Bluetooth } else { RadioKind::WiFi };
        for x in list {
            if x.Kind() == Ok(want) {
                let _ = x.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.get());
            }
        }
    }
}

// ---- media

#[derive(Clone, Debug)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub app: String,
    pub app_id: String,
    pub art: Option<Arc<ColorImage>>,
    /// the liveliest colour of the cover
    pub accent: Color32,
    /// seconds, as of `at`
    pub pos: f32,
    pub len: f32,
    pub at: Option<std::time::Instant>,
    /// None: this player cannot do it
    pub shuffle: Option<bool>,
    /// 0 off, 1 this song, 2 the list
    pub repeat: Option<u8>,
}
impl Default for Media {
    fn default() -> Self {
        Media { title: String::new(), artist: String::new(), playing: false, app: String::new(), app_id: String::new(), art: None, accent: Color32::from_rgb(0xE8, 0x4A, 0x45), pos: 0.0, len: 0.0, at: None, shuffle: None, repeat: None }
    }
}
/// Only what the closed Notch shows: a moving time line is no reason to repaint it.
impl PartialEq for Media {
    fn eq(&self, o: &Self) -> bool {
        self.title == o.title && self.artist == o.artist && self.playing == o.playing && self.art.as_ref().map(Arc::as_ptr) == o.art.as_ref().map(Arc::as_ptr)
    }
}

fn accent(i: &ColorImage) -> Option<Color32> {
    // average of the pixels that have a clear colour, weighted by how strong it is
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for p in &i.pixels {
        let v = [p.r() as f32, p.g() as f32, p.b() as f32];
        let (hi, lo) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
        let s = if hi > 60.0 { (hi - lo) / hi } else { 0.0 };
        if s > 0.35 {
            let k = s * s * s;
            (0..3).for_each(|j| sum[j] += v[j] * k);
            n += k;
        }
    }
    if n < i.pixels.len() as f32 * 0.01 {
        return None;
    }
    let v = sum.map(|x| x / n);
    let k = 225.0 / v[0].max(v[1]).max(v[2]).max(1.0);
    let v = v.map(|x| (x * k).min(255.0));
    // white signs must stay readable on it
    let l = (0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2]) / 150.0;
    let v = v.map(|x| (x / l.max(1.0)) as u8);
    Some(Color32::from_rgb(v[0], v[1], v[2]))
}

fn cover(p: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<ColorImage> {
    use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
    let s = p.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let n = u32::try_from(s.Size().ok()?).ok().filter(|n| (1..8_000_000).contains(n))?;
    let b = s.ReadAsync(&Buffer::Create(n).ok()?, n, InputStreamOptions::None).ok()?.get().ok()?;
    let mut v = vec![0u8; b.Length().ok()? as usize];
    DataReader::FromBuffer(&b).ok()?.ReadBytes(&mut v).ok()?;
    let i = image::load_from_memory(&v).ok()?.resize_to_fill(112, 112, image::imageops::FilterType::Triangle).to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([112, 112], &i))
}

/// The network's name when Wi-Fi carries the connection.
pub fn wifi_name() -> String {
    com();
    let f = || -> windows::core::Result<String> {
        let p = windows::Networking::Connectivity::NetworkInformation::GetInternetConnectionProfile()?;
        Ok(if p.IsWlanConnectionProfile()? { p.ProfileName()?.to_string() } else { String::new() })
    };
    f().unwrap_or_default()
}

// ---- Windows' power mode: 0 saver, 1 balanced, 2 performance

const MODES: [windows::core::GUID; 3] = [
    windows::core::GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a),
    windows::core::GUID::from_u128(0),
    windows::core::GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238),
];
fn powrprof(name: &[u8]) -> Option<unsafe extern "system" fn() -> isize> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe { GetProcAddress(LoadLibraryW(crate::platform::wide("powrprof.dll").as_ptr()), name.as_ptr()) }
}
pub fn power_mode() -> Option<u8> {
    let f = powrprof(b"PowerGetEffectiveOverlayScheme\0")?;
    let mut g = windows::core::GUID::zeroed();
    let ok = unsafe { std::mem::transmute::<_, unsafe extern "system" fn(*mut windows::core::GUID) -> u32>(f)(&mut g) } == 0;
    ok.then(|| MODES.iter().position(|m| *m == g).unwrap_or(1) as u8)
}
pub fn set_power_mode(m: u8) {
    if let Some(f) = powrprof(b"PowerSetActiveOverlayScheme\0") {
        unsafe { std::mem::transmute::<_, unsafe extern "system" fn(*const windows::core::GUID) -> u32>(f)(&MODES[m.min(2) as usize]) };
    }
}
/// 0 lock, 1 sleep, 2 restart, 3 shut down
pub fn power(i: usize) {
    match i {
        0 => unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation(); },
        1 => unsafe { windows_sys::Win32::System::Power::SetSuspendState(0, 0, 0); },
        2 => { crate::platform::launch_with("shutdown.exe", "/r /t 0"); }
        _ => { crate::platform::launch_with("shutdown.exe", "/s /t 0"); }
    }
}
pub fn media() -> Option<Media> {
    com();
    let s = Manager::RequestAsync().ok()?.get().ok()?.GetCurrentSession().ok()?;
    let p = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let info = s.GetPlaybackInfo().ok()?;
    let playing = info.PlaybackStatus().ok()? == Status::Playing;
    let can = info.Controls().ok();
    let shuffle = can.as_ref().and_then(|c| c.IsShuffleEnabled().ok()).filter(|b| *b).map(|_| info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false));
    let repeat = can.as_ref().and_then(|c| c.IsRepeatEnabled().ok()).filter(|b| *b).map(|_| info.AutoRepeatMode().and_then(|v| v.Value()).map_or(0, |v| v.0.clamp(0, 2) as u8));
    let title = p.Title().ok()?.to_string();
    if title.is_empty() {
        return None;
    }
    let artist = p.Artist().map(|a| a.to_string()).unwrap_or_default();
    let app_id = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
    let app = app_id.rsplit(['!', '\\']).next().unwrap_or("").trim_end_matches(".exe").to_string();
    let mut m = Media { title, artist, playing, app, app_id, shuffle, repeat, ..Default::default() };
    if let Ok(t) = s.GetTimelineProperties() {
        let sec = |t: windows::core::Result<windows::Foundation::TimeSpan>| t.map(|t| t.Duration as f32 / 1e7).unwrap_or(0.0);
        m.len = sec(t.EndTime());
        m.pos = sec(t.Position());
        // players report the position now and then; add what has passed since
        if let (true, Ok(u)) = (playing, t.LastUpdatedTime()) {
            let now = chrono::Utc::now().timestamp_millis() as f64 / 1000.0;
            let since = now - (u.UniversalTime as f64 / 1e7 - 11_644_473_600.0);
            if (0.0..36_000.0).contains(&since) {
                m.pos = (m.pos + since as f32).min(m.len);
            }
        }
        m.at = Some(std::time::Instant::now());
    }
    // the cover is read once per song
    type Kept = Option<(String, Arc<ColorImage>, Option<Color32>)>;
    static KEPT: Mutex<Kept> = Mutex::new(None);
    let key = format!("{}\n{}", m.title, m.artist);
    let mut k = KEPT.lock().unwrap();
    if k.as_ref().is_none_or(|k| k.0 != key) {
        *k = cover(&p).map(|i| { let a = accent(&i); (key, Arc::new(i), a) });
    }
    if let Some((_, i, a)) = k.as_ref() {
        m.art = Some(i.clone());
        m.accent = a.unwrap_or(m.accent);
    }
    Some(m)
}
/// Go to `secs` in the song, if the player allows it.
pub fn seek(secs: f32) -> bool {
    com();
    let f = || -> windows::core::Result<bool> { Manager::RequestAsync()?.get()?.GetCurrentSession()?.TryChangePlaybackPositionAsync((secs as f64 * 1e7) as i64)?.get() };
    f().unwrap_or(false)
}
/// Ask the player for another order or another repeat; it answers whether it did it.
pub fn shuffle(on: bool) -> bool {
    com();
    let f = || -> windows::core::Result<bool> { Manager::RequestAsync()?.get()?.GetCurrentSession()?.TryChangeShuffleActiveAsync(on)?.get() };
    f().unwrap_or(false)
}
pub fn repeat(mode: u8) -> bool {
    com();
    let f = || -> windows::core::Result<bool> { Manager::RequestAsync()?.get()?.GetCurrentSession()?.TryChangeAutoRepeatModeAsync(windows::Media::MediaPlaybackAutoRepeatMode(mode as i32))?.get() };
    f().unwrap_or(false)
}

/// Warm colours in the evening. Windows takes them back by itself when LaneKit ends, however
/// it ends, and nothing is written anywhere. All of it has to happen on one thread.
pub fn night(on: bool) {
    use std::sync::mpsc::{channel, Sender};
    static TO: Mutex<Option<Sender<bool>>> = Mutex::new(None);
    let mut to = TO.lock().unwrap();
    if to.is_none() && !on {
        return;
    }
    let tell = to.get_or_insert_with(|| {
        let (tx, rx) = channel::<bool>();
        std::thread::spawn(move || {
            use windows_sys::Win32::UI::Magnification::{MagInitialize, MagSetFullscreenColorEffect, MagUninitialize, MAGCOLOREFFECT};
            let set = |t: f32| {
                let mut m = [0.0f32; 25];
                for (i, low) in [0.0, 0.17, 0.40, 0.0, 0.0].into_iter().enumerate() {
                    m[i * 6] = 1.0 - low * t;
                }
                unsafe { MagSetFullscreenColorEffect(&MAGCOLOREFFECT { transform: m }) };
            };
            let (mut now, mut live) = (0.0f32, false);
            while let Ok(want) = rx.recv() {
                if want && !live {
                    live = unsafe { MagInitialize() } != 0;
                }
                let goal = want as u8 as f32;
                while live && now != goal {
                    now = if now < goal { (now + 0.07).min(goal) } else { (now - 0.07).max(goal) };
                    set(now);
                    crate::platform::next_frame();
                }
                if !want && live {
                    unsafe { MagUninitialize() };
                    live = false;
                }
            }
        });
        tx
    });
    let _ = tell.send(on);
}
/// -1 previous, 0 play/pause, 1 next
pub fn media_key(k: i32) {
    let vk = match k { -1 => 0xB1, 1 => 0xB0, _ => 0xB3 };
    crate::platform::send_keys(&[(vk, false), (vk, true)]);
}

/// Windows' own window to choose a file, starting in Pictures. It waits for the answer,
/// so call it on a thread of its own.
/// `kinds` as Windows writes them: `*.png;*.jpg`.
pub fn choose_file(owner: isize, title: &str, kinds: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FOLDERID_Pictures, FileOpenDialog, IFileOpenDialog, IShellItem, SHGetKnownFolderItem, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH};
    let ask = || -> windows::core::Result<String> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
            d.SetTitle(&HSTRING::from(title))?;
            let (name, spec) = (HSTRING::from(title), HSTRING::from(kinds));
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(name.as_ptr()), pszSpec: windows::core::PCWSTR(spec.as_ptr()) }])?;
            if let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) {
                d.SetDefaultFolder(&f)?;
            }
            d.Show(Some(HWND(owner as _)))?;
            let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = name.to_string();
            CoTaskMemFree(Some(name.0 as _));
            Ok(s?)
        }
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = ask();
        CoUninitialize();
        r.ok()
    }
}

// ---- text recognition with the engine built into Windows

pub fn ocr(img: &egui::ColorImage) -> Option<String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    com();
    let [w, h] = img.size;
    let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| [p.b(), p.g(), p.r(), 255]).collect();
    let dw = DataWriter::new().ok()?;
    dw.WriteBytes(&bytes).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&dw.DetachBuffer().ok()?, BitmapPixelFormat::Bgra8, w as i32, h as i32).ok()?;
    let r = OcrEngine::TryCreateFromUserProfileLanguages().ok()?.RecognizeAsync(&bmp).ok()?.get().ok()?;
    let lines: Vec<String> = r.Lines().ok()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string()).collect();
    Some(lines.join("\r\n"))
}
