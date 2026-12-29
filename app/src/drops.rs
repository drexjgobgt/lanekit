//! Files that are dropped on an icon of the Dock: they are opened with that app.

use crate::dock::{Item, Kind};
use crate::platform as p;
use std::path::PathBuf;

/// What will be done with files on this icon.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// a program, and what comes before the files
    Program(String, &'static str),
    /// a Store app
    App(String),
    /// show them in their folder
    Folder,
    Terminal,
    Bin,
}
pub fn target(i: &Item) -> Option<To> {
    let exe = |s: &str| std::path::Path::new(s).is_absolute().then(|| To::Program(s.to_string(), ""));
    match &i.kind {
        Kind::Trash => return Some(To::Bin),
        Kind::Pin(_) | Kind::Run => {}
        _ => return None,
    }
    match i.icon.as_str() {
        "@files" => Some(To::Folder),
        "@terminal" => Some(To::Terminal),
        "@browser" => Some(To::Program(p::browser(), "")),
        s if s.starts_with("window:") => i.wins.first().and_then(|w| exe(&p::exe_path(w.hwnd))),
        s if s.starts_with("shell:") => {
            let id = s.rsplit('\\').next().unwrap_or("");
            if id.contains('!') { Some(To::App(id.to_string())) } else { crate::icons::program_of(s).and_then(|f| exe(&f)) }
        }
        s if s.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("explorer.exe")) => Some(To::Folder),
        s => exe(&p::expand_env(s)),
    }
}
/// The files as one line of arguments. A path cannot hold a quote, but one that ends in a
/// backslash would take the closing quote with it.
pub fn line(files: &[PathBuf]) -> String {
    files.iter().map(|f| { let s = f.to_string_lossy(); let more = s.len() - s.trim_end_matches('\\').len(); format!("\"{s}{}\"", "\\".repeat(more)) }).collect::<Vec<_>>().join(" ")
}
/// Do it. False when the app does not take them.
pub fn open(to: &To, files: &[PathBuf]) -> bool {
    let Some(first) = files.first() else { return true };
    match to {
        To::Program(exe, before) => p::open(exe, format!("{before} {}", line(files)).trim()),
        To::App(id) => p::app_takes(id, files),
        To::Folder => p::open("explorer.exe", &if first.is_dir() { line(&files[..1]) } else { format!("/select,{}", line(&files[..1])) }),
        To::Terminal => {
            let dir = if first.is_dir() { first.clone() } else { first.parent().unwrap_or(first).to_path_buf() };
            p::open("wt.exe", &format!("-d {}", line(&[dir.clone()]))) || p::open("cmd.exe", &format!("/k cd /d {}", line(&[dir])))
        }
        To::Bin => p::recycle(files),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PinnedApp;

    fn item(kind: Kind, icon: &str) -> Item {
        Item { kind, name: "x".into(), icon: icon.into(), wins: vec![], split: false }
    }

    #[test]
    fn every_icon_knows_what_to_do_with_a_file() {
        let pin = |c: &str| item(Kind::Pin(PinnedApp { name: "x".into(), command: c.into() }), c);
        assert_eq!(target(&pin("@files")), Some(To::Folder));
        assert_eq!(target(&pin("@terminal")), Some(To::Terminal));
        assert_eq!(target(&pin(r"C:\Windows\explorer.exe")), Some(To::Folder));
        assert_eq!(target(&pin(r"%SystemRoot%\System32\notepad.exe")).map(|t| matches!(t, To::Program(f, _) if f.to_lowercase().ends_with("system32\\notepad.exe"))), Some(true));
        assert_eq!(target(&pin(r"shell:AppsFolder\Microsoft.Paint_8wekyb3d8bbwe!App")), Some(To::App("Microsoft.Paint_8wekyb3d8bbwe!App".into())));
        assert_eq!(target(&item(Kind::Trash, "")), Some(To::Bin));
        for k in [Kind::Launcher, Kind::Tray, Kind::Settings] {
            assert_eq!(target(&item(k, "@settings")), None);
        }
    }

    #[test]
    fn paths_stay_whole() {
        let l = |v: &[&str]| line(&v.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(l(&[r"C:\a b\c.txt", r"D:\x.png"]), r#""C:\a b\c.txt" "D:\x.png""#);
        assert_eq!(l(&[r"D:\"]), r#""D:\\""#);
    }
}
