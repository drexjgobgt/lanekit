//! Windows notifications, read through the listener Windows offers to apps.

use crate::icons::com;
use windows::UI::Notifications::Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    /// shell:AppsFolder id: the icon, and what a click opens
    pub target: String,
    pub title: String,
    pub body: String,
    pub at: String,
    /// how many of the same sender wait, when it is announced
    pub many: u32,
}
impl Note {
    /// A chat: the title is who wrote it. The colour of the app.
    pub fn chat(&self) -> Option<egui::Color32> {
        let t = format!("{} {}", self.app, self.target).to_lowercase();
        [("discord", 0x5865F2), ("whatsapp", 0x1F9E55), ("telegram", 0x2A8FCB), ("signal", 0x3A76F0), ("messenger", 0x7A5CF0), ("slack", 0x7C3085)].iter().find(|c| t.contains(c.0)).map(|c| crate::theme::hex(c.1)).filter(|_| self.title != self.app)
    }
}
/// How many at the head of the list are from the same sender as the first one.
pub fn same(l: &[Note]) -> u32 {
    l.first().map_or(0, |a| l.iter().take_while(|b| b.title == a.title && b.app == a.app).count() as u32)
}

fn clock(windows_ticks: i64) -> String {
    let unix = windows_ticks / 10_000_000 - 11_644_473_600;
    chrono::DateTime::from_timestamp(unix, 0).map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default()
}

/// When Windows last wrote to its notification store. Only the date and size are
/// looked at, never the content. None = not found, then the slow check does the work.
pub fn stamp() -> Option<(std::time::SystemTime, u64)> {
    let f = std::path::Path::new(&std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db-wal");
    let m = std::fs::metadata(f).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Newest first. None = Windows does not let us read them.
pub fn read() -> Option<Vec<Note>> {
    com();
    let l = Listener::Current().ok()?;
    if l.GetAccessStatus().ok()? != Access::Allowed {
        return None;
    }
    let mut out: Vec<(i64, Note)> = vec![];
    for n in l.GetNotificationsAsync(NotificationKinds::Toast).ok()?.get().ok()? {
        let mut note = Note { id: n.Id().unwrap_or(0), ..Default::default() };
        let at = n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0);
        note.at = clock(at);
        if let Ok(a) = n.AppInfo() {
            note.app = a.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
            note.target = a.AppUserModelId().map(|s| format!("shell:AppsFolder\\{s}")).unwrap_or_default();
        }
        let texts = (|| n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements())();
        if let Ok(t) = texts {
            let mut lines = t.into_iter().filter_map(|e| e.Text().ok()).map(|s| s.to_string().replace(['\r', '\n'], " ")).filter(|s| !s.trim().is_empty());
            note.title = lines.next().unwrap_or_default();
            note.body = lines.collect::<Vec<_>>().join(" · ");
        }
        if note.title.is_empty() {
            note.title = note.app.clone();
        }
        out.push((at, note));
    }
    out.sort_by_key(|n| std::cmp::Reverse(n.0));
    Some(out.into_iter().map(|n| n.1).collect())
}

/// Remove one from Windows' own list too, or all of them.
pub fn remove(id: Option<u32>) {
    com();
    if let Ok(l) = Listener::Current() {
        let _ = match id {
            Some(i) => l.RemoveNotification(i),
            None => l.ClearNotifications(),
        };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn several_from_one_sender() {
        let n = |title: &str, app: &str| super::Note { title: title.into(), app: app.into(), ..Default::default() };
        let l = [n("Raka", "Discord"), n("Raka", "Discord"), n("Mira", "Discord"), n("Raka", "Discord")];
        assert_eq!((super::same(&l), super::same(&l[2..]), super::same(&[])), (2, 1, 0));
        assert!(l[0].chat().is_some() && n("Mail", "Outlook").chat().is_none() && n("Discord", "Discord").chat().is_none());
    }

    #[test]
    fn windows_answers() {
        let t = std::time::Instant::now();
        let n = super::read();
        // counts only: the content is private
        println!("notifications: {:?} in {:?}", n.map(|n| n.len()), t.elapsed());
        assert_eq!(super::clock(116_444_736_000_000_000 + 60 * 10_000_000).len(), 5);
    }
}
