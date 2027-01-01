//! Discord uses the microphone: that is a call. Windows keeps a list of who is connected to a
//! microphone, and that is all LaneKit looks at. Who is in the call is not known here. (The list
//! in the registry behind the privacy page would do too, but newer versions of Windows leave it empty.)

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

/// Discord, its test versions too.
fn is_it(path: &str) -> bool {
    let f = path.rsplit('\\').next().unwrap_or("").to_lowercase();
    f.starts_with("discord") && f.ends_with(".exe")
}
/// The Discord that listens to a microphone now.
fn look() -> Option<String> {
    // most of the time it is not even open, and that is quick to see
    if p::processes(is_it).is_empty() {
        return None;
    }
    crate::sound::listeners().into_iter().find(|f| is_it(f))
}
/// Windows tells nobody when a program begins to listen, so this looks now and then.
pub fn listen() {
    let mut missed = 0;
    loop {
        let on = shared::get().cfg.call_card;
        let now = on.then(look).flatten();
        // one silent look is a change of microphone, not the end
        missed = if now.is_some() { 0 } else { missed + 1 };
        if now.is_some() || missed > 1 || !on {
            let begun = {
                let mut s = shared::get();
                let new = now.as_deref() != s.call.as_ref().map(|c| c.path.as_str());
                if new {
                    s.call = now.map(|path| Call { path, since: Instant::now() });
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
        }
        std::thread::sleep(Duration::from_secs(3));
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
        for f in [r"C:\Users\me\AppData\Local\Discord\app-1.0.9\Discord.exe", r"C:\Apps\DiscordPTB.exe"] {
            assert!(super::is_it(f), "{f}");
        }
        for f in [r"C:\Discord\Update.exe", r"C:\Apps\NotDiscord.exe", r"C:\Apps\chrome.exe", "", "discord"] {
            assert!(!super::is_it(f), "{f}");
        }
        // whether somebody talks here is private: only that it answers, and how soon
        let t = std::time::Instant::now();
        let _ = crate::sound::listeners();
        println!("listeners in {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let _ = crate::platform::processes(super::is_it);
        println!("programs in {:?}", t.elapsed());
    }

    /// For the tests on the screen: they wait while somebody is in a call.
    #[test]
    #[ignore]
    fn is_there_a_call() {
        println!("call: {}", super::look().is_some());
    }
}
