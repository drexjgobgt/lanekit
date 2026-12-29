//! The number on an icon of the Dock: how many notifications of that app have come since
//! it was last in front. Counted from the list Windows gives (see notify.rs).

use crate::dock::{Item, Kind};
use crate::notify::Note;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

static COUNT: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);
/// Notes whose app has been in front since they came.
static READ: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

pub fn of(icon: &str) -> usize {
    COUNT.lock().unwrap().as_ref().and_then(|c| c.get(icon).copied()).unwrap_or(0)
}
pub fn all() -> HashMap<String, usize> {
    COUNT.lock().unwrap().clone().unwrap_or_default()
}
pub fn demo(icon: &str, n: usize) {
    COUNT.lock().unwrap().get_or_insert_with(HashMap::new).insert(icon.into(), n);
}

/// Does the note belong to this icon? `id` gives the app id a window says it has.
fn mine(n: &Note, i: &Item, id: &dyn Fn(isize) -> Option<String>) -> bool {
    let app = n.target.rsplit('\\').next().unwrap_or("");
    if !matches!(i.kind, Kind::Pin(_) | Kind::Run) || app.is_empty() && n.app.is_empty() {
        return false;
    }
    let stem = |s: &str| s.rsplit(['\\', '/']).next().unwrap_or(s).trim_end_matches(".exe").to_lowercase();
    let name = n.app.to_lowercase();
    !app.is_empty() && (i.icon.eq_ignore_ascii_case(&n.target) || i.wins.iter().any(|w| id(w.hwnd).is_some_and(|x| x.eq_ignore_ascii_case(app))))
        || !name.is_empty() && !i.icon.starts_with('@') && (stem(&i.icon) == name || matches!(&i.kind, Kind::Pin(a) if a.name.to_lowercase() == name))
        // browsers call themselves by their app id only
        || i.icon == "@browser" && i.wins.iter().any(|w| stem(&w.exe) == name || name.ends_with(&stem(&w.exe)))
}
fn count(notes: &[Note], items: &[Item], front: isize, read: &mut HashSet<u32>, id: &dyn Fn(isize) -> Option<String>) -> HashMap<String, usize> {
    read.retain(|r| notes.iter().any(|n| n.id == *r)); // Windows may give the number out again
    let mut out = HashMap::new();
    for n in notes {
        let Some(i) = items.iter().find(|i| mine(n, i, id)) else { continue };
        if i.wins.iter().any(|w| w.hwnd == front) {
            read.insert(n.id);
        }
        if !read.contains(&n.id) {
            *out.entry(i.icon.clone()).or_insert(0) += 1;
        }
    }
    out
}

/// Called once a second; says whether a number has changed.
pub fn update() -> bool {
    let (cfg, wins, cur, notes, front) = {
        let s = crate::shared::get();
        (s.cfg.clone(), s.wins.clone(), s.desktops.0, s.notes.clone(), s.foreground)
    };
    let new = if !cfg.dock_badges || !cfg.notifications || notes.is_empty() {
        HashMap::new()
    } else {
        // windows of every desktop count: the message may have been read there
        let all = crate::config::Config { dock_all_desktops: true, ..cfg };
        let items = crate::dock::seen_items(&all, &wins, cur);
        count(&notes, &items, front, READ.lock().unwrap().get_or_insert_with(HashSet::new), &crate::icons::app_id)
    };
    let mut g = COUNT.lock().unwrap();
    let changed = g.as_ref().map_or(!new.is_empty(), |o| *o != new);
    *g = Some(new);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PinnedApp;
    use crate::wm::Win;

    #[test]
    fn a_note_counts_until_its_app_was_in_front() {
        let win = |h: isize, exe: &str| Win { hwnd: h, title: "t".into(), exe: exe.into(), icon: format!("C:\\p\\{exe}"), desktop: 0, minimized: false, frame: Default::default() };
        let pin = |name: &str, c: &str, wins: Vec<Win>| Item { kind: Kind::Pin(PinnedApp { name: name.into(), command: c.into() }), name: name.into(), icon: c.into(), wins, split: false };
        let note = |id: u32, app: &str, aumid: &str| Note { id, app: app.into(), target: format!("shell:AppsFolder\\{aumid}"), ..Default::default() };
        let items = vec![
            pin("WhatsApp", r"shell:AppsFolder\5319275A.WhatsApp_cv1g!App", vec![]),
            pin("Chat", r"C:\p\Discord.exe", vec![win(7, "Discord.exe")]),
            pin("Browser", "@browser", vec![win(9, "chrome.exe")]),
            Item { kind: Kind::Run, name: "Mail".into(), icon: r"C:\p\mail.exe".into(), wins: vec![win(8, "mail.exe")], split: false },
        ];
        let id = |h: isize| (h == 8).then(|| "Bento.Mail".to_string());
        let notes = vec![note(1, "WhatsApp", "5319275A.WhatsApp_cv1g!App"), note(2, "Discord", "com.squirrel.Discord.Discord"), note(3, "Discord", "com.squirrel.Discord.Discord"), note(4, "Bento", "Bento.Mail"), note(5, "Google Chrome", "Chrome"), note(6, "Other", "Other")];
        let mut read = HashSet::new();
        let c = count(&notes, &items, 0, &mut read, &id);
        let get = |c: &HashMap<String, usize>, i: usize| c.get(&items[i].icon).copied().unwrap_or(0);
        assert_eq!([0, 1, 2, 3].map(|i| get(&c, i)), [1, 2, 1, 1]);
        assert_eq!(c.values().sum::<usize>(), 5, "a note of an app that is not there counts nowhere");
        // Discord in front: read, and it stays read afterwards
        assert_eq!(get(&count(&notes, &items, 7, &mut read, &id), 1), 0);
        assert_eq!(get(&count(&notes, &items, 0, &mut read, &id), 1), 0);
        // a new one counts again, an old number is free once Windows has dropped its note
        let more = [notes.clone(), vec![note(12, "Discord", "com.squirrel.Discord.Discord")]].concat();
        assert_eq!(get(&count(&more, &items, 0, &mut read, &id), 1), 1);
        count(&notes[..1], &items, 0, &mut read, &id);
        assert!(read.is_empty());
    }
}
