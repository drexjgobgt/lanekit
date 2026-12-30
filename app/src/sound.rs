//! Speakers, the microphone, and how loud each app is.

use crate::icons::com;
use crate::theme::tr;
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub on: bool,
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
    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    let f = || -> Option<Vec<Output>> {
        let e = devices()?;
        unsafe {
            let now = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| id_of(&d));
            let l = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).ok()?;
            Some((0..l.GetCount().ok()?).filter_map(|i| {
                let d = l.Item(i).ok()?;
                let id = id_of(&d)?;
                let v = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(&NAME).ok()?;
                let p = PropVariantToStringAlloc(&v).ok()?;
                let name = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                Some(Output { on: now.as_deref() == Some(id.as_str()), id, name })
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

fn mic() -> Option<IAudioEndpointVolume> {
    unsafe { devices()?.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok() }
}
/// Is the microphone muted? None = there is none.
pub fn mic_muted() -> Option<bool> {
    unsafe { mic()?.GetMute().ok().map(|m| m.as_bool()) }
}
pub fn mute_mic(on: bool) {
    if let Some(m) = mic() {
        unsafe {
            let _ = m.SetMute(on, std::ptr::null());
        }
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
    fn windows_answers() {
        let o = super::outputs();
        assert!(o.is_empty() || o.iter().filter(|o| o.on).count() == 1, "one speaker is in use");
        // counts only: what plays here is private
        println!("{} speakers, {} programs, microphone {:?}", o.len(), super::voices().len(), super::mic_muted());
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
