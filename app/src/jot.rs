//! Short notes on the days of the calendar. They stay on this PC, in %APPDATA%\LaneKit\days.json.

use crate::config::Config;
use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

/// By date, as 2026-12-30.
type Days = BTreeMap<String, String>;
/// The longest note, in letters: it is one or two lines.
pub const MOST: usize = 140;
static DAYS: Mutex<Option<Days>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Days) -> R) -> R {
    f(DAYS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| if crate::shared::is_demo() { Days::new() } else { read(&Config::dir().join("days.json")) }))
}
/// A small file of ours. One that is broken is kept beside it.
pub fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(s) = std::fs::read_to_string(path) else { return T::default() };
    serde_json::from_str(&s).unwrap_or_else(|_| {
        // not ours to throw away: the next save would write over it
        let _ = std::fs::rename(path, path.with_extension("json.bad"));
        T::default()
    })
}
pub fn get(d: NaiveDate) -> String {
    with(|m| m.get(&d.to_string()).cloned().unwrap_or_default())
}
pub fn has(d: NaiveDate) -> bool {
    with(|m| m.contains_key(&d.to_string()))
}
/// An empty note is no note.
pub fn set(d: NaiveDate, text: &str) {
    with(|m| if text.trim().is_empty() { m.remove(&d.to_string()); } else { m.insert(d.to_string(), text.into()); });
}
pub fn save() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let days = with(|m| m.clone());
    let _ = std::fs::create_dir_all(Config::dir());
    write(&Config::dir().join("days.json"), &days);
}
pub fn write<T: serde::Serialize>(path: &Path, days: &T) {
    let tmp = path.with_extension("json.tmp");
    if serde_json::to_string_pretty(days).is_ok_and(|s| std::fs::write(&tmp, s).is_ok()) {
        let _ = std::fs::rename(tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_back_and_a_broken_file_is_kept() {
        let dir = std::env::temp_dir().join(format!("lanekit-jot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("days.json");
        let d = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap().to_string();
        write(&f, &Days::from([(d.clone(), "Rapat jam 3 日本".to_string())]));
        assert_eq!(read::<Days>(&f)[&d], "Rapat jam 3 日本");
        std::fs::write(&f, "{half").unwrap();
        assert!(read::<Days>(&f).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("days.json.bad")).unwrap(), "{half");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
