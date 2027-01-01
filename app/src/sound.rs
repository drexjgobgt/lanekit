//! Speakers, the microphone, and how loud each app is.

use crate::icons::com;
use crate::theme::{ic, tr};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use windows::core::{implement, Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// what it looks like
    pub glyph: &'static str,
    /// a cable that exists only in software
    pub made: bool,
}
impl Output {
    /// "Headphones (Realtek Audio)" is "Headphones", unless two are called that.
    pub fn short(&self, all: &[Output]) -> &str {
        let cut = |n: &'_ str| n.find(" (").unwrap_or(n.len());
        let n = &self.name;
        if all.iter().filter(|o| o.name[..cut(&o.name)] == n[..cut(n)]).count() > 1 {
            n.get(cut(n) + 2..).map_or(n, |s| s.strip_suffix(')').unwrap_or(s))
        } else {
            &n[..cut(n)]
        }
    }
}
/// The two between which one click changes: those the user has chosen, or else the first
/// two real ones.
pub fn pair(all: &[Output], chosen: &[String]) -> Vec<usize> {
    let mine: Vec<usize> = chosen.iter().filter_map(|c| all.iter().position(|o| o.id == *c)).take(2).collect();
    if mine.len() == 2 {
        return mine;
    }
    // one of them is not plugged in: the other one and what else is there
    let mut l = mine;
    l.extend((0..all.len()).filter(|i| !all[*i].made));
    let mut seen = vec![];
    l.retain(|i| !seen.contains(i) && { seen.push(*i); true });
    l.truncate(2);
    l
}
/// Where one click goes from here.
pub fn other(all: &[Output], chosen: &[String]) -> Option<usize> {
    pair(all, chosen).into_iter().find(|i| !all[*i].on)
}
/// The key and the button: play on the other one of the two.
pub fn swap() {
    let to = {
        let s = crate::shared::get();
        other(&s.outs, &s.cfg.speakers).map(|i| s.outs[i].id.clone())
    };
    match to {
        Some(id) => { use_output(&id); }
        None => crate::wm::push_ui(crate::wm::UiEvent::Badge(tr("Cuma ada satu speaker", "There is only one speaker").into())),
    }
}

/// One program that has opened the speakers. A browser with ten tabs is one program.
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    /// program path; empty for Windows' own sounds
    pub path: String,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
    pub playing: bool,
}

fn devices() -> Option<IMMDeviceEnumerator> {
    com();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() }
}
fn id_of(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Every speaker that is plugged in, the one in use marked.
pub fn outputs() -> Vec<Output> {
    const DEVICE: GUID = GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0);
    /// its name, who found it, and the shape Windows draws for it
    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: DEVICE, pid: 14 };
    const FOUND: PROPERTYKEY = PROPERTYKEY { fmtid: DEVICE, pid: 24 };
    const FORM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e), pid: 0 };
    let f = || -> Option<Vec<Output>> {
        let e = devices()?;
        unsafe {
            let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id_of(&d));
            let l = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
            Some((0..l.GetCount().ok()?).filter_map(|i| {
                let d = l.Item(i).ok()?;
                let id = id_of(&d)?;
                let store = d.OpenPropertyStore(STGM_READ).ok()?;
                let say = |k: &PROPERTYKEY| -> Option<String> {
                    let p = PropVariantToStringAlloc(&store.GetValue(k).ok()?).ok()?;
                    let s = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as *const _));
                    Some(s)
                };
                let name = say(&NAME)?;
                let glyph = match say(&FORM).and_then(|f| f.parse().ok()).unwrap_or(1u32) {
                    3 | 5 => ic::HEADPHONES,
                    9 => ic::SCREEN,
                    _ => ic::SPEAKER,
                };
                // drivers without a device hang on the root
                let made = say(&FOUND).is_some_and(|f| f.eq_ignore_ascii_case("root"));
                Some(Output { on: now.as_deref() == Some(id.as_str()), id, name, glyph, made })
            }).collect())
        }
    };
    f().unwrap_or_default()
}

/// Make `id` the speaker Windows plays to. Windows has no documented call for this;
/// it is the interface its own sound page uses, unchanged since Windows 7.
pub fn use_output(id: &str) -> bool {
    const CLASS: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// place of SetDefaultEndpoint in the interface
    const SET: usize = 13;
    com();
    unsafe {
        let Ok(u) = CoCreateInstance::<_, windows::core::IUnknown>(&CLASS, None, CLSCTX_ALL) else { return false };
        let mut raw = std::ptr::null_mut();
        if u.query(&POLICY, &mut raw).is_err() || raw.is_null() {
            return false;
        }
        let me = windows::core::IUnknown::from_raw(raw);
        let table = *(raw as *const *const usize);
        let set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, ERole) -> i32 = std::mem::transmute(*table.add(SET));
        let id = HSTRING::from(id);
        let ok = [eConsole, eMultimedia, eCommunications].into_iter().all(|r| set(raw, PCWSTR(id.as_ptr()), r) >= 0);
        drop(me);
        ok
    }
}

/// Every open connection to the current speaker, with its program.
fn sessions(mut f: impl FnMut(&str, bool, &IAudioSessionControl2, &ISimpleAudioVolume)) {
    let mut go = || -> Option<()> {
        unsafe {
            let d = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
            let l = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).ok()?.GetSessionEnumerator().ok()?;
            for i in 0..l.GetCount().ok()? {
                let Ok(s) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                let Ok(v) = s.cast::<ISimpleAudioVolume>() else { continue };
                if s.GetState().map(|x| x == AudioSessionStateExpired).unwrap_or(true) {
                    continue;
                }
                let windows = s.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                let path = if windows { String::new() } else { crate::platform::path_of(s.GetProcessId().unwrap_or(0)) };
                if windows || !path.is_empty() {
                    f(&path, windows, &s, &v);
                }
            }
        }
        Some(())
    };
    let _ = go();
}

/// The programs that listen to any microphone at this moment.
pub fn listeners() -> Vec<String> {
    let go = || -> windows::core::Result<Vec<String>> {
        let mut out = vec![];
        unsafe {
            let Some(e) = devices() else { return Ok(out) };
            let all = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                let Ok(l) = all.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
                for k in 0..l.GetCount().unwrap_or(0) {
                    let Ok(s) = l.GetSession(k).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                    if s.GetState().is_ok_and(|x| x == AudioSessionStateActive) {
                        out.push(crate::platform::path_of(s.GetProcessId().unwrap_or(0)));
                    }
                }
            }
        }
        Ok(out)
    };
    go().unwrap_or_default()
}

pub fn voices() -> Vec<Voice> {
    let mut out: Vec<Voice> = vec![];
    sessions(|path, windows, s, v| unsafe {
        let volume = (v.GetMasterVolume().unwrap_or(1.0) * 100.0).round() as u32;
        let muted = v.GetMute().map(|m| m.as_bool()).unwrap_or(false);
        let playing = s.GetState().map(|x| x == AudioSessionStateActive).unwrap_or(false);
        if let Some(o) = out.iter_mut().find(|o| o.path == path) {
            o.playing |= playing;
            return;
        }
        let file = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let name = if windows { tr("Suara Windows", "Windows sounds").to_string() } else { crate::platform::file_description(path).unwrap_or(file) };
        out.push(Voice { path: path.into(), name, volume, muted, playing });
    });
    // what is making sound right now first, Windows' own sounds last
    out.sort_by_key(|v| (v.path.is_empty(), !v.playing, v.name.to_lowercase()));
    out
}
/// Browsers: their sound is one, whatever tab the song plays in.
pub fn is_browser(path: &str) -> bool {
    ["chrome", "msedge", "brave", "firefox", "opera", "vivaldi", "arc", "zen", "browser"].contains(&stem(path).as_str())
}
fn stem(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").to_lowercase()
}
/// Is this the program that calls itself `app_id` in Windows' media controls?
fn belongs(path: &str, app_id: &str) -> bool {
    let (s, id) = (stem(path), app_id.to_lowercase());
    // the name without its folder or package, and without the app that lives in a browser
    let own = id.rsplit(['!', '\\']).next().unwrap_or("").trim_end_matches(".exe");
    let own = own.split("._crx_").next().unwrap_or(own);
    !s.is_empty() && (own == s || match s.as_str() {
        "firefox" => own == "308046b0af4a39cb",
        "microsoft.media.player" => id.contains("zunemusic"),
        _ => false,
    })
}
/// The sound of the program that plays the song. One that cannot be told by its name is taken
/// only when nothing else plays.
pub fn player(app_id: &str) -> Option<Voice> {
    let all = voices();
    all.iter().find(|v| belongs(&v.path, app_id)).or_else(|| {
        let mut on = all.iter().filter(|v| v.playing && !v.path.is_empty());
        on.next().filter(|_| on.next().is_none())
    }).cloned()
}
/// Change the volume of one program, or mute it.
pub fn set_voice(path: &str, volume: Option<u32>, mute: Option<bool>) {
    sessions(|p, _, _, v| unsafe {
        if p != path {
            return;
        }
        if let Some(x) = volume {
            let _ = v.SetMasterVolume(x.min(100) as f32 / 100.0, std::ptr::null());
        }
        if let Some(m) = mute {
            let _ = v.SetMute(m, std::ptr::null());
        }
    });
}

/// How loud the speakers are at this moment, 0 to 1, against the loudest of the last seconds:
/// quiet music counts as much as loud music. Only the level is read, never the sound.
pub fn level() -> f32 {
    use std::{cell::RefCell, time::Instant};
    thread_local!(static METER: RefCell<Option<(Instant, Option<IAudioMeterInformation>, f32)>> = const { RefCell::new(None) });
    METER.with(|m| {
        let mut m = m.borrow_mut();
        // the speaker may have changed
        if m.as_ref().is_none_or(|x| x.0.elapsed().as_secs() >= 3) {
            let top = m.as_ref().map_or(0.0, |x| x.2);
            let new = unsafe { devices().and_then(|d| d.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()) };
            *m = Some((Instant::now(), new, top));
        }
        let Some((_, Some(i), top)) = m.as_mut() else { return 0.0 };
        let v = unsafe { i.GetPeakValue() }.unwrap_or(0.0).clamp(0.0, 1.0);
        *top = (*top * 0.997).max(v);
        if *top < 0.004 { 0.0 } else { (v / *top).powf(1.6) }
    })
}

// ------------------------------------------------------------ microphones

/// Every microphone, with its id.
fn mics() -> Vec<(String, IAudioEndpointVolume)> {
    let f = || unsafe {
        let l = devices()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE).ok()?;
        Some((0..l.GetCount().ok()?).filter_map(|i| {
            let d = l.Item(i).ok()?;
            Some((id_of(&d)?, d.Activate(CLSCTX_ALL, None).ok()?))
        }).collect())
    };
    f().unwrap_or_default()
}
fn shut(m: &IAudioEndpointVolume) -> bool {
    unsafe { m.GetMute().is_ok_and(|m| m.as_bool()) }
}
/// Is the microphone apps listen to muted, and is every other one too? None = there is none.
pub fn mic_muted() -> Option<(bool, bool)> {
    let main = unsafe { id_of(&devices()?.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?)? };
    let l: Vec<(bool, bool)> = mics().iter().map(|(id, m)| (*id == main, shut(m))).collect();
    let first = l.iter().find(|m| m.0)?.1;
    Some((first, l.iter().all(|m| m.1)))
}
/// Those that were muted here. None: LaneKit holds none.
static HELD: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// Mute every microphone, whichever one an app has chosen. The way back wakes only those that
/// were muted here; when it was somebody else, the one apps listen to.
pub fn mute_mic(on: bool) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let main = unsafe { devices().and_then(|d| d.GetDefaultAudioEndpoint(eCapture, eConsole).ok()).and_then(|d| id_of(&d)) };
    let set = |m: &IAudioEndpointVolume, on: bool| unsafe { m.SetMute(on, std::ptr::null()).is_ok() };
    if on {
        let l = held.get_or_insert_default();
        for (id, m) in mics() {
            if !shut(&m) && set(&m, true) && !l.contains(&id) {
                l.push(id);
            }
        }
    } else {
        let l = held.take().unwrap_or_default();
        for (id, m) in mics() {
            if l.contains(&id) || Some(&id) == main.as_ref() {
                set(&m, false);
            }
        }
    }
}
/// The key and the sign in the Notch. What it is now is asked, not remembered.
pub fn swap_mic() {
    match mic_muted() {
        Some((now, _)) => mute_mic(!now),
        None => crate::wm::push_ui(crate::wm::UiEvent::Badge(tr("Tidak ada mikrofon", "There is no microphone").into())),
    }
}

// ------------------------------------------------------------ Windows says when something changes

#[derive(PartialEq)]
enum Heard {
    Mute,
    Devices,
}
#[implement(IAudioEndpointVolumeCallback)]
struct Ear(Sender<Heard>);
impl IAudioEndpointVolumeCallback_Impl for Ear_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        let _ = self.0.send(Heard::Mute);
        Ok(())
    }
}
#[implement(IMMNotificationClient)]
struct Porter(Sender<Heard>);
impl Porter_Impl {
    fn tell(&self) -> windows::core::Result<()> {
        let _ = self.0.send(Heard::Devices);
        Ok(())
    }
}
impl IMMNotificationClient_Impl for Porter_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        self.tell()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.tell()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        self.tell()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        self.tell()
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}
/// Keeps what LaneKit knows of speakers and microphones true, whoever changes them. It sleeps
/// until Windows calls.
pub fn listen() {
    com();
    let Some(e) = devices() else { return };
    let (tx, rx) = std::sync::mpsc::channel();
    let porter: IMMNotificationClient = Porter(tx.clone()).into();
    let ear: IAudioEndpointVolumeCallback = Ear(tx).into();
    if unsafe { e.RegisterEndpointNotificationCallback(&porter) }.is_err() {
        return;
    }
    let mut heard = vec![Heard::Devices];
    let mut on: Vec<(String, IAudioEndpointVolume)> = vec![];
    let mut first = true;
    loop {
        if heard.contains(&Heard::Devices) {
            // a microphone that comes while they are muted is muted too
            if HELD.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                mute_mic(true);
            }
            unsafe {
                on.drain(..).for_each(|(_, m)| { let _ = m.UnregisterControlChangeNotify(&ear); });
                on = mics();
                on.iter().for_each(|(_, m)| { let _ = m.RegisterControlChangeNotify(&ear); });
            }
            let (outs, volume) = (outputs(), crate::sys::volume());
            let mut s = crate::shared::get();
            let was = std::mem::replace(&mut s.outs, outs);
            s.volume = volume.unwrap_or(s.volume);
            let now = |l: &[Output]| l.iter().find(|o| o.on).map(|o| (o.glyph, o.short(l).to_string(), o.id.clone()));
            let (was, now) = (now(&was), now(&s.outs));
            drop(s);
            if let Some((glyph, name, _)) = now.filter(|n| !first && was.is_none_or(|w| w.2 != n.2)) {
                crate::wm::push_ui(crate::wm::UiEvent::Sign(glyph, name, false));
            }
        }
        let mic = mic_muted();
        // somebody else woke it
        if mic.is_some_and(|m| !m.0) {
            HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
        }
        let was = std::mem::replace(&mut crate::shared::get().mic, mic);
        if let (Some(w), Some(m), false) = (was, mic, first) {
            if w.0 != m.0 {
                crate::wm::push_ui(if m.0 { crate::wm::UiEvent::Sign(ic::MIC_OFF, tr("Mikrofon bisu", "Microphone muted").into(), true) } else { crate::wm::UiEvent::Sign(ic::MIC, tr("Mikrofon nyala", "Microphone on").into(), false) });
            }
        }
        first = false;
        crate::pulse::repaint(crate::NOTCH_ID);
        // one change is told several times
        heard.clear();
        let Ok(h) = rx.recv() else { return };
        heard.push(h);
        std::thread::sleep(std::time::Duration::from_millis(25));
        heard.extend(rx.try_iter());
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_player_is_found_by_its_name() {
        for (path, id, yes) in [
            ("C:\\A\\ytm-rs.exe", "ytm-rs.exe", true),
            ("C:\\S\\Spotify.exe", "Spotify.exe", true),
            ("C:\\W\\Spotify.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", true),
            ("C:\\B\\brave.exe", "Brave._crx_cinhimbnkkaeohfgghhklpknlkffjgod", true),
            ("C:\\W\\Microsoft.Media.Player.exe", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", true),
            ("C:\\D\\Discord.exe", "Spotify.exe", false),
            ("", "", false),
        ] {
            assert_eq!(super::belongs(path, id), yes, "{path} {id}");
        }
        assert!(super::is_browser("C:\\B\\brave.exe") && !super::is_browser("C:\\A\\ytm-rs.exe"));
    }

    #[test]
    fn one_click_goes_to_the_right_speaker() {
        let o = |id: &str, name: &str, on, made| super::Output { id: id.into(), name: name.into(), on, glyph: "", made };
        let all = [o("c", "CABLE Input (VB-Audio)", false, true), o("s", "Speakers (Realtek(R) Audio)", true, false), o("h", "Headphones (Realtek(R) Audio)", false, false), o("b", "Headphones (Buds)", false, false)];
        let to = |all: &[super::Output], l: &[&str]| super::other(all, &l.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|i| all[i].id.clone());
        assert_eq!(to(&all, &[]).as_deref(), Some("h"), "real ones first");
        assert_eq!(to(&all, &["s", "c"]).as_deref(), Some("c"), "the user may want a cable");
        assert_eq!(to(&all, &["h", "b"]).as_deref(), Some("h"), "in use is neither of them");
        assert_eq!(to(&all, &["b", "gone"]).as_deref(), Some("b"));
        assert_eq!(to(&all[..2], &[]), None);
        assert_eq!((all[1].short(&all), all[3].short(&all), all[2].short(&all)), ("Speakers", "Buds", "Realtek(R) Audio"));
    }

    #[test]
    fn windows_answers() {
        let o = super::outputs();
        assert!(o.is_empty() || o.iter().filter(|o| o.on).count() == 1, "one speaker is in use");
        // counts only: what plays here is private
        println!("{} speakers ({} made of software), {} programs, microphone {:?}", o.len(), o.iter().filter(|o| o.made).count(), super::voices().len(), super::mic_muted());
    }

    /// Changes real settings of this PC and puts them back: `cargo test -- --ignored speaker_and`.
    #[test]
    #[ignore]
    fn speaker_and_one_program() {
        // the speaker that is in use already, so nothing is heard elsewhere
        let on = |l: Vec<super::Output>| l.into_iter().find(|o| o.on).map(|o| o.id);
        let now = on(super::outputs()).expect("no speaker");
        assert!(super::use_output(&now), "Windows refused");
        assert_eq!(on(super::outputs()), Some(now));
        // a program that plays six seconds of silence
        let play = "$n=96000;$m=New-Object IO.MemoryStream;$w=New-Object IO.BinaryWriter($m);$a=[Text.Encoding]::ASCII;$w.Write($a.GetBytes('RIFF'));$w.Write([int](36+$n));$w.Write($a.GetBytes('WAVEfmt '));$w.Write(16);$w.Write([int16]1);$w.Write([int16]1);$w.Write(8000);$w.Write(16000);$w.Write([int16]2);$w.Write([int16]16);$w.Write($a.GetBytes('data'));$w.Write([int]$n);$w.Write((New-Object byte[] $n));$m.Position=0;(New-Object Media.SoundPlayer $m).PlaySync()";
        let mut child = std::process::Command::new("powershell").args(["-NoProfile", "-Command", play]).spawn().unwrap();
        let find = || super::voices().into_iter().find(|v| v.path.to_lowercase().ends_with("powershell.exe"));
        let first = (0..50).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            find()
        });
        let Some(first) = first else {
            let _ = child.kill();
            panic!("the program never showed up");
        };
        super::set_voice(&first.path, Some(37), Some(true));
        let there = find();
        super::set_voice(&first.path, Some(first.volume), Some(first.muted));
        let back = find();
        let _ = child.kill();
        let _ = child.wait();
        let (there, back) = (there.unwrap(), back.unwrap());
        assert_eq!((there.volume, there.muted), (37, true));
        assert_eq!((back.volume, back.muted), (first.volume, first.muted));
    }
}
