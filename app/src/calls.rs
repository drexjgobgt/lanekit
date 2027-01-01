//! Discord uses the microphone: that is a call. Windows writes down which program listens, for
//! its own privacy page, and that list is all LaneKit looks at. Who is in the call is not known here.

use crate::sound::Voice;
use crate::theme::{ic, tr};
use crate::{platform as p, shared};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// the program
    pub path: String,
    pub since: Instant,
}
const LIST: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone\NonPackaged";

/// `C:#Users#me#AppData#Local#Discord#app-1.0#Discord.exe` is a path in that list.
fn path(key: &str) -> Option<String> {
    let f = key.rsplit('#').next()?.to_lowercase();
    (f.starts_with("discord") && f.ends_with(".exe")).then(|| key.replace('#', "\\"))
}
/// The program that listens now, and for how many seconds.
fn look() -> Option<(String, u64)> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() + 11_644_473_600;
    let found = p::reg_keys(LIST).into_iter().filter_map(|k| {
        let f = path(&k)?;
        let at = |n| p::reg_qword(&format!("{LIST}\\{k}"), n);
        let (from, to) = (at("LastUsedTimeStart")?, at("LastUsedTimeStop")?);
        (from > 0 && to == 0).then(|| (f, now.saturating_sub(from / 10_000_000)))
    }).min_by_key(|x| x.1)?;
    // one that was ended by force leaves its mark behind
    let name = found.0.rsplit('\\').next()?.to_lowercase();
    p::processes(|n| n == name).iter().any(|x| x.1.eq_ignore_ascii_case(&found.0)).then_some(found)
}
/// Sleeps until Windows changes the list.
pub fn listen() {
    loop {
        let on = shared::get().cfg.call_card;
        let now = on.then(look).flatten();
        let begun = {
            let mut s = shared::get();
            let new = now.as_ref().map(|n| n.0.as_str()) != s.call.as_ref().map(|c| c.path.as_str());
            if new {
                s.call = now.as_ref().map(|(path, secs)| Call { path: path.clone(), since: Instant::now().checked_sub(Duration::from_secs(*secs)).unwrap_or_else(Instant::now) });
            }
            new.then(|| (s.call.is_some(), s.cfg.notif_quiet || s.focus.is_some()))
        };
        if let Some((there, quiet)) = begun {
            if there && !quiet {
                crate::wm::push_ui(crate::wm::UiEvent::Sign(ic::PHONE, tr("Discord memakai mikrofon", "Discord uses the microphone").into(), false));
            }
            ask_voice();
            crate::pulse::repaint(crate::NOTCH_ID);
        }
        // a program that is killed changes nothing in the list, so a call is looked after
        if !p::reg_wait(LIST, if now.is_some() { 4000 } else { 60_000 }) {
            std::thread::sleep(Duration::from_secs(20)); // Windows has no such list yet
        }
        std::thread::sleep(Duration::from_millis(120)); // one change is written in several steps
    }
}

/// Its sound, and when it was last moved here.
static VOICE: Mutex<(Option<Voice>, Option<Instant>)> = Mutex::new((None, None));
pub fn voice() -> Option<Voice> {
    VOICE.lock().unwrap().0.clone()
}
/// Ask Windows how loud it is, while somebody can see it.
pub fn ask_voice() {
    let Some(c) = shared::get().call.clone() else { return };
    let v = crate::sound::voices().into_iter().find(|v| v.path.eq_ignore_ascii_case(&c.path));
    let mut g = VOICE.lock().unwrap();
    if g.1.is_none_or(|t| t.elapsed().as_millis() > 700) {
        g.0 = v;
    }
}
/// Shown at once; the returned job tells Windows, always the newest.
pub fn set_voice(volume: Option<u32>, muted: bool) -> Box<dyn FnOnce() + Send> {
    let mut g = VOICE.lock().unwrap();
    if let Some(v) = g.0.as_mut() {
        (v.volume, v.muted) = (volume.unwrap_or(v.volume), muted);
    }
    g.1 = Some(Instant::now());
    Box::new(|| {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = voice() {
            crate::sound::set_voice(&v.path, Some(v.volume), Some(v.muted));
        }
    })
}
/// Bring Discord to the front.
pub fn open(path: &str) {
    let name = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    let w = shared::get().wins.iter().find(|w| w.exe.to_lowercase() == name || w.exe.to_lowercase() == name.trim_end_matches(".exe")).map(|w| w.hwnd);
    match w {
        Some(w) => crate::wm::send(crate::wm::Action::Focus(w)),
        // it waits beside the clock: started again it shows itself
        None => { p::launch_with(path, ""); }
    }
}

pub fn demo() {
    shared::get().call = Some(Call { path: "demo:c".into(), since: Instant::now().checked_sub(Duration::from_secs(724)).unwrap_or_else(Instant::now) });
    VOICE.lock().unwrap().0 = Some(Voice { path: "demo:c".into(), name: "Discord".into(), volume: 70, muted: false, playing: true });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_discord() {
        assert_eq!(super::path("C:#Users#me#AppData#Local#Discord#app-1.0.9#Discord.exe").as_deref(), Some(r"C:\Users\me\AppData\Local\Discord\app-1.0.9\Discord.exe"));
        assert!(super::path("C:#Apps#DiscordPTB.exe").is_some());
        for k in ["C:#Discord#Update.exe", "C:#Apps#NotDiscord.exe", "C:#Apps#chrome.exe", "", "discord"] {
            assert!(super::path(k).is_none(), "{k}");
        }
        // whether somebody talks here is private: only that it answers
        let t = std::time::Instant::now();
        let _ = super::look();
        println!("looked in {:?}", t.elapsed());
    }
}
