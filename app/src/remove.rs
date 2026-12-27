//! Uninstalling an app from the app list. A desktop program is removed by its own
//! uninstaller, the one Windows lists for it; a Store app by Windows itself.
//! Nothing starts before the user has seen the name of what goes and agreed.

use crate::icons::App;
use crate::theme::tr;
use crate::{platform as p, shared, wm};
use std::time::Duration;
use windows::core::{Interface, GUID, HSTRING};
use windows::ApplicationModel::PackageSignatureKind;
use windows::Management::Deployment::PackageManager;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};
use windows_sys::Win32::System::Registry::*;

const ROOT: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const ROOT32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

/// One line of the list Windows keeps of installed programs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    name: String,
    command: String,
    place: String,
    icon: String,
    fixed: bool,
    key: (bool, String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Program { name: String, file: String, args: String, key: (bool, String) },
    Store { name: String, family: String, full: String },
}
impl Way {
    pub fn name(&self) -> &str {
        match self { Way::Program { name, .. } | Way::Store { name, .. } => name }
    }
    fn there(&self) -> bool {
        match self {
            Way::Program { key, .. } => value(key.0, &key.1, "UninstallString").is_some(),
            Way::Store { family, .. } => package(family).is_some(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    Found(Way),
    /// a part of Windows, or locked by whoever installed it
    Fixed,
    Unknown,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn hive(user: bool) -> HKEY {
    if user { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }
}
fn value(user: bool, key: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 2048];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(hive(user), wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut len) };
    let s = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]);
    (r == 0 && !s.trim().is_empty()).then(|| s.trim().to_string())
}
fn flag(user: bool, key: &str, name: &str) -> bool {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(hive(user), wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut v as *mut _ as *mut _, &mut n) == 0 && v == 1 }
}
fn entries() -> Vec<Entry> {
    let mut v = vec![];
    for (user, root) in [(true, ROOT), (false, ROOT), (false, ROOT32)] {
        unsafe {
            let mut k: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(hive(user), wide(root).as_ptr(), 0, KEY_READ, &mut k) != 0 {
                continue;
            }
            for i in 0.. {
                let mut b = [0u16; 256];
                let mut n = b.len() as u32;
                if RegEnumKeyExW(k, i, b.as_mut_ptr(), &mut n, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                    break;
                }
                let key = format!("{root}\\{}", String::from_utf16_lossy(&b[..n as usize]));
                let get = |n| value(user, &key, n);
                let (Some(name), Some(command)) = (get("DisplayName"), get("UninstallString")) else { continue };
                // parts of other programs, and updates
                if flag(user, &key, "SystemComponent") || get("ParentKeyName").is_some() {
                    continue;
                }
                v.push(Entry { name, command, place: get("InstallLocation").unwrap_or_default(), icon: get("DisplayIcon").unwrap_or_default(), fixed: flag(user, &key, "NoRemove"), key: (user, key) });
            }
            RegCloseKey(k);
        }
    }
    v
}

/// A name without version, bits and punctuation: "7-Zip 24.08 (x64)" is "7 zip".
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut deep = 0;
    for c in s.to_lowercase().chars() {
        match c {
            '(' | '[' => deep += 1,
            ')' | ']' => deep = (deep - 1).max(0),
            _ if deep > 0 => {}
            c => out.push(if c.is_alphanumeric() || c == '.' || c == '+' { c } else { ' ' }),
        }
    }
    let version = |w: &str| {
        let w = w.strip_prefix('v').unwrap_or(w);
        w.contains('.') && w.starts_with(|c: char| c.is_ascii_digit())
    };
    out.split_whitespace().map(|w| w.trim_matches('.')).filter(|w| !w.is_empty() && !version(w) && !matches!(*w, "x64" | "x86" | "64bit" | "version")).collect::<Vec<_>>().join(" ")
}
fn path(s: &str) -> String {
    let s = s.trim().trim_matches('"');
    // "C:\x\app.exe,0"
    let s = s.rsplit_once(',').filter(|x| x.1.trim().trim_start_matches('-').chars().all(|c| c.is_ascii_digit())).map_or(s, |x| x.0);
    p::expand_env(s.trim_matches('"')).replace('/', "\\").trim_end_matches('\\').to_lowercase()
}
fn inside(file: &str, dir: &str) -> bool {
    file.strip_prefix(dir).is_some_and(|r| r.starts_with('\\'))
}
/// Folders that belong to many programs say nothing about one of them.
fn own_folder(dir: &str) -> bool {
    let known = ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "LOCALAPPDATA", "APPDATA", "USERPROFILE", "windir", "CommonProgramFiles", "CommonProgramFiles(x86)"].iter().filter_map(|v| std::env::var(v).ok()).map(|v| v.to_lowercase());
    let known: Vec<String> = known.chain(std::env::var("LOCALAPPDATA").ok().map(|v| format!("{}\\programs", v.to_lowercase()))).collect();
    dir.split('\\').count() >= 3 && !known.iter().any(|k| k == dir || inside(k, dir)) && !std::env::var("windir").is_ok_and(|w| inside(dir, &w.to_lowercase()))
}
/// Programs that only start something else.
fn helper(exe: &str) -> bool {
    let f = exe.rsplit('\\').next().unwrap_or(exe);
    f.ends_with("_proxy.exe") || matches!(f, "cmd.exe" | "powershell.exe" | "pwsh.exe" | "explorer.exe" | "wscript.exe" | "cscript.exe" | "mshta.exe" | "rundll32.exe" | "msiexec.exe" | "java.exe" | "javaw.exe" | "python.exe" | "pythonw.exe" | "node.exe")
}

/// The entry of an app. Unsure means none: the wrong program must never go.
fn choose<'a>(list: &'a [Entry], name: &str, exe: &str) -> Option<&'a Entry> {
    let exe = path(exe);
    let near = |e: &Entry| {
        let d = path(&e.place);
        own_folder(&d) && inside(&exe, &d)
    };
    let one = |v: Vec<&'a Entry>| if v.len() == 1 { Some(v[0]) } else { None };
    let want = plain(name);
    let same: Vec<&Entry> = list.iter().filter(|e| !want.is_empty() && plain(&e.name) == want).collect();
    if !same.is_empty() {
        return if same.len() == 1 { Some(same[0]) } else { one(same.into_iter().filter(|e| near(e) || path(&e.icon) == exe).collect()) };
    }
    if exe.is_empty() || helper(&exe) {
        return None;
    }
    let icon: Vec<&Entry> = list.iter().filter(|e| path(&e.icon) == exe).collect();
    if !icon.is_empty() {
        return one(icon);
    }
    let fits: Vec<(usize, &Entry)> = list.iter().filter_map(|e| {
        let d = path(&e.place);
        // a game inside Steam's folder is not Steam
        let guest = exe.find("\\steamapps\\").is_some_and(|i| d.len() <= i);
        (near(e) && !guest).then_some((d.len(), e))
    }).collect();
    let deep = fits.iter().map(|f| f.0).max()?;
    one(fits.into_iter().filter(|f| f.0 == deep).map(|f| f.1).collect())
}

/// Program and arguments of an uninstall command, which may lack its quotes.
fn split(cmd: &str, there: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let cmd = p::expand_env(cmd.trim());
    let low = cmd.to_ascii_lowercase();
    if let Some(i) = low.find("msiexec") {
        let id = low[i..].find('{').and_then(|a| Some(&cmd[i + a..=i + a + cmd[i + a..].find('}')?]))?;
        return Some(("msiexec.exe".into(), format!("/X{id}"))); // often written as /I, which repairs
    }
    if let Some(r) = cmd.strip_prefix('"') {
        let (f, a) = r.split_once('"')?;
        return there(f).then(|| (f.to_string(), a.trim().to_string()));
    }
    let ends = low.match_indices(".exe").map(|m| m.0 + 4).filter(|e| cmd[*e..].is_empty() || cmd[*e..].starts_with(' '));
    for e in ends {
        if there(&cmd[..e]) {
            return Some((cmd[..e].to_string(), cmd[e..].trim().to_string()));
        }
    }
    None
}

fn package(family: &str) -> Option<windows::ApplicationModel::Package> {
    let l = PackageManager::new().ok()?.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family)).ok()?;
    l.into_iter().find(|p| !p.IsFramework().unwrap_or(false))
}
/// The program behind an entry of the Start Menu.
fn program(target: &str) -> String {
    const KEY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };
    unsafe {
        let get = || -> windows::core::Result<String> {
            let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(target), None)?;
            let s = i.cast::<IShellItem2>()?.GetString(&KEY)?;
            let t = s.to_string().unwrap_or_default();
            CoTaskMemFree(Some(s.0 as *const _));
            Ok(t)
        };
        get().unwrap_or_default()
    }
}

/// How this app can be removed. Takes some milliseconds, so not while drawing.
pub fn look(a: &App) -> Look {
    look_in(a, &entries())
}
fn look_in(a: &App, list: &[Entry]) -> Look {
    crate::icons::com();
    if a.kind == "Tool" {
        return Look::Fixed;
    }
    let id = a.target.rsplit("AppsFolder\\").next().unwrap_or(&a.target);
    if let Some((family, _)) = id.split_once('!') {
        if let Some(k) = package(family) {
            // Windows needs these two, though it does not always say so
            let needed = ["microsoft.sechealthui_", "microsoft.windowsstore_"].iter().any(|n| family.to_lowercase().starts_with(n));
            if needed || k.SignatureKind().is_ok_and(|s| s == PackageSignatureKind::System) {
                return Look::Fixed;
            }
            return match k.Id().and_then(|i| i.FullName()) {
                Ok(full) => Look::Found(Way::Store { name: k.DisplayName().map(|n| n.to_string()).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| a.name.clone()), family: family.into(), full: full.to_string() }),
                Err(_) => Look::Unknown,
            };
        }
    }
    let exe = program(&a.target);
    match choose(list, &a.name, &exe) {
        Some(e) if e.fixed => Look::Fixed,
        Some(e) => match split(&e.command, |f| std::path::Path::new(f).is_file()) {
            Some((file, args)) => Look::Found(Way::Program { name: e.name.clone(), file, args, key: e.key.clone() }),
            None => Look::Unknown,
        },
        None if std::env::var("windir").is_ok_and(|w| inside(&path(&exe), &w.to_lowercase())) => Look::Fixed,
        None => Look::Unknown,
    }
}
/// The program's name differs from the app's, so the user should see it.
pub fn other_name(a: &App, w: &Way) -> bool {
    plain(&a.name) != plain(w.name())
}

fn say(s: String) {
    wm::push_ui(wm::UiEvent::Badge(s));
}
/// Remove it, then take it out of the list and the Dock.
pub fn start(a: App, w: Way) {
    std::thread::spawn(move || {
        crate::icons::com();
        match &w {
            Way::Program { file, args, .. } => {
                // asks for administrator rights itself when it needs them
                if !p::open(file, args) {
                    shared::log('e', format!("uninstall {}: {file} did not start", w.name()));
                    return say(tr("Penghapusnya tidak terbuka", "The uninstaller did not open").into());
                }
                for _ in 0..450 {
                    std::thread::sleep(Duration::from_secs(2));
                    if !w.there() {
                        break;
                    }
                }
                if w.there() {
                    return; // the user changed their mind
                }
            }
            Way::Store { full, .. } => {
                say(format!("{} {}…", tr("Mencopot", "Uninstalling"), a.name));
                let r = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full.as_str()))).and_then(|o| o.get());
                if r.is_err() || w.there() {
                    shared::log('e', format!("uninstall {full}: {:?}", r.map(|r| r.ErrorText())));
                    return say(tr("Tidak bisa dicopot", "Could not be uninstalled").into());
                }
            }
        }
        // Windows takes some seconds to drop it from its own list
        let mut new = vec![];
        for _ in 0..15 {
            std::thread::sleep(Duration::from_millis(800));
            new = crate::icons::installed();
            if !new.iter().any(|x| x.target == a.target) {
                break;
            }
        }
        if !new.is_empty() {
            let gone = !new.iter().any(|x| x.target == a.target);
            shared::get().apps = std::sync::Arc::new(new);
            let mut c = shared::get().cfg.clone();
            if gone && c.pinned.iter().any(|x| x.command == a.target) {
                c.pinned.retain(|x| x.command != a.target);
                shared::apply(&c);
            }
        }
        shared::log('i', format!("uninstalled {}", w.name()));
        say(format!("{} {}", a.name, tr("sudah dicopot", "is uninstalled")));
        crate::pulse::repaint(crate::OVERLAY_ID);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, place: &str, icon: &str) -> Entry {
        Entry { name: name.into(), place: place.into(), icon: icon.into(), ..Default::default() }
    }
    #[test]
    fn names_without_versions() {
        for (a, b) in [("7-Zip 24.08 (x64)", "7 zip"), ("Notepad++ (64-bit x64)", "notepad++"), ("Adobe Photoshop 2024", "adobe photoshop 2024"), ("Blender v4.2.1", "blender"), ("LaneKit", "lanekit")] {
            assert_eq!(plain(a), b);
        }
    }
    #[test]
    fn the_right_entry_or_none() {
        let l = [
            e("Steam", "C:\\Games\\Steam", ""),
            e("Google Chrome", "C:\\Program Files\\Google\\Chrome\\Application", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe,0"),
            e("Microsoft 365 - en-us", "C:\\Program Files\\Microsoft Office", ""),
            e("Wide Net", "C:\\Program Files", ""),
            e("Tool 1.2 (x86)", "C:\\Apps\\Tool86", ""),
            e("Tool 1.2 (x64)", "C:\\Apps\\Tool64\\", ""),
            e("Suite", "C:\\Apps\\Suite", ""),
            e("Suite Paint", "C:\\Apps\\Suite\\Paint", ""),
        ];
        let f = |n: &str, x: &str| choose(&l, n, x).map(|e| e.name.as_str());
        assert_eq!(f("Steam", "C:\\Games\\Steam\\steam.exe"), Some("Steam"));
        assert_eq!(f("Some Game", "C:\\Games\\Steam\\steamapps\\common\\Some Game\\game.exe"), None);
        assert_eq!(f("Chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"), Some("Google Chrome"));
        // a web page kept as an app is not Chrome
        assert_eq!(f("YouTube", "C:\\Program Files\\Google\\Chrome\\Application\\chrome_proxy.exe"), None);
        assert_eq!(f("Word", "C:\\Program Files\\Microsoft Office\\root\\Office16\\WINWORD.EXE"), Some("Microsoft 365 - en-us"));
        assert_eq!(f("Stranger", "C:\\Program Files\\Stranger\\s.exe"), None);
        assert_eq!(f("Tool", "C:\\Apps\\Tool64\\tool.exe"), Some("Tool 1.2 (x64)"));
        assert_eq!(f("Tool", ""), None);
        assert_eq!(f("Paint It", "C:\\Apps\\Suite\\Paint\\p.exe"), Some("Suite Paint"));
        assert_eq!(f("Other", "C:\\Apps\\Suite Two\\p.exe"), None);
    }
    #[test]
    fn commands_are_taken_apart() {
        let there = |f: &str| f == "C:\\Program Files\\A.exe b\\un.exe" || f == "C:\\x\\u.exe";
        let s = |c: &str| split(c, there);
        let r = |f: &str, a: &str| Some((f.to_string(), a.to_string()));
        assert_eq!(s("\"C:\\x\\u.exe\" --uninstall -s"), r("C:\\x\\u.exe", "--uninstall -s"));
        assert_eq!(s("C:\\Program Files\\A.exe b\\un.exe /q"), r("C:\\Program Files\\A.exe b\\un.exe", "/q"));
        assert_eq!(s("MsiExec.exe /I{12-AB}"), r("msiexec.exe", "/X{12-AB}"));
        assert_eq!(s("\"C:\\gone\\u.exe\""), None);
        assert_eq!(s("cmd /c del *"), None);
    }
    /// What it would do for every app on this PC: `cargo test every_app -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn every_app_on_this_pc() {
        let l = entries();
        println!("{} entries", l.len());
        for a in crate::icons::installed() {
            println!("{:<44} {}", a.name, match look_in(&a, &l) {
                Look::Found(Way::Program { name, file, args, .. }) => format!("{}{name} | {} {args}", if plain(&a.name) != plain(&name) { "!! " } else { "" }, file.rsplit('\\').next().unwrap()),
                Look::Found(Way::Store { name, .. }) => format!("store {name}"),
                x => format!("{x:?} [{}]", program(&a.target)),
            });
        }
    }
}
