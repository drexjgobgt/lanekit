//! Tasks, and habits that are ticked off day by day. They stay on this PC, in %APPDATA%\LaneKit\tasks.json.

use crate::config::Config;
use crate::theme::tr;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Mutex;

/// The longest name, in letters, and the most there can be of each.
pub const LONG: usize = 90;
pub const MANY: usize = 200;
pub const HABITS: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub text: String,
    pub done: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habit {
    pub name: String,
    /// the days it was done, as 2026-12-30
    pub days: BTreeSet<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deeds {
    pub tasks: Vec<Task>,
    /// None: nobody has chosen any yet
    pub habits: Option<Vec<Habit>>,
}
impl Deeds {
    /// The habits, or three to begin with.
    pub fn habits(&self) -> Vec<Habit> {
        self.habits.clone().unwrap_or_else(|| [tr("Olahraga", "Exercise"), tr("Baca", "Read"), tr("Tidur cukup", "Sleep well")].map(|n| Habit { name: n.into(), ..Default::default() }).into())
    }
    /// How many tasks are done, and how many there are.
    pub fn count(&self) -> (usize, usize) {
        (self.tasks.iter().filter(|t| t.done).count(), self.tasks.len())
    }
    pub fn add(&mut self, text: &str) -> bool {
        let t: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONG).collect();
        let ok = !t.is_empty() && self.tasks.len() < MANY;
        if ok {
            self.tasks.push(Task { text: t, done: false });
        }
        ok
    }
    pub fn tick(&mut self, habit: usize, day: NaiveDate) {
        let mut l = self.habits();
        if let Some(h) = l.get_mut(habit) {
            let d = day.to_string();
            if !h.days.remove(&d) {
                h.days.insert(d);
            }
        }
        self.habits = Some(l);
    }
}

static DEEDS: Mutex<Option<Deeds>> = Mutex::new(None);
fn file() -> std::path::PathBuf {
    Config::dir().join("tasks.json")
}
fn with<R>(f: impl FnOnce(&mut Deeds) -> R) -> R {
    f(DEEDS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| if crate::shared::is_demo() { Deeds::default() } else { crate::jot::read(&file()) }))
}
pub fn all() -> Deeds {
    with(|d| d.clone())
}
/// Change something, save it, and show it everywhere.
pub fn change(f: impl FnOnce(&mut Deeds)) {
    with(f);
    if crate::shared::is_demo() {
        return;
    }
    std::thread::spawn(|| {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let old = (chrono::Local::now().date_naive() - chrono::Duration::days(400)).to_string();
        let d = with(|d| {
            d.habits.iter_mut().flatten().for_each(|h| h.days.retain(|x| *x >= old));
            d.clone()
        });
        let _ = std::fs::create_dir_all(Config::dir());
        crate::jot::write(&file(), &d);
    });
    crate::pulse::repaint(crate::NOTCH_ID);
    crate::pulse::repaint(crate::SETTINGS_ID);
    crate::desk::repaint("habits");
}
/// The seven days of the week `day` is in. It begins on Monday, in English on Sunday.
pub fn week(day: NaiveDate, sunday: bool) -> [NaiveDate; 7] {
    let back = (day.weekday().num_days_from_monday() + sunday as u32) % 7;
    std::array::from_fn(|i| day + chrono::Duration::days(i as i64 - back as i64))
}

pub fn demo(today: NaiveDate) {
    with(|d| {
        *d = Deeds::default();
        for (t, done) in [(tr("Kirim laporan", "Send the report"), true), (tr("Beli galon", "Buy water"), true), (tr("Balas email kampus", "Answer the faculty"), false), (tr("Rapikan folder unduhan", "Tidy the downloads folder"), false)] {
            d.tasks.push(Task { text: t.into(), done });
        }
        let w = week(today, false);
        for (i, l) in [[1, 0, 1, 1, 1, 0, 0], [1, 1, 1, 0, 1, 0, 0], [0, 1, 1, 1, 1, 0, 0]].into_iter().enumerate() {
            (0..7).filter(|k| l[*k] == 1 && w[*k] <= today).for_each(|k| d.tick(i, w[k]));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_and_habits() {
        let mut d = Deeds::default();
        assert!(!d.add("   ") && d.add("  Beli   galon \n ini ") && d.add(&"x".repeat(500)));
        assert_eq!(d.tasks[0].text, "Beli galon ini");
        assert_eq!(d.tasks[1].text.chars().count(), LONG);
        d.tasks[0].done = true;
        assert_eq!(d.count(), (1, 2));
        let day = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(); // a Friday
        assert_eq!(week(day, false)[0].to_string(), "2026-12-28");
        assert_eq!(week(day, true)[0].to_string(), "2026-12-27");
        assert!((0..14).all(|i| { let x = day + chrono::Duration::days(i); week(x, i % 2 == 0).contains(&x) }));
        d.tick(1, day);
        assert!(d.habits()[1].days.contains("2027-01-01") && d.habits()[0].days.is_empty());
        let back: Deeds = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(back, d);
        d.tick(1, day);
        assert!(d.habits()[1].days.is_empty());
        d.tick(9, day); // none such: nothing happens
    }
}
