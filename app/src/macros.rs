//! Macros: one shortcut plays several keys, waits and pieces of text.
//! `keys: Ctrl+C, 200ms, "hello", Enter`

use crate::hotkeys::{parse, Chord};
use crate::platform as p;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Key(Chord),
    Text(String),
    Wait(u64),
}

/// None = not a macro. Err names the step that makes no sense.
pub fn read(s: &str) -> Option<Result<Vec<Step>, String>> {
    let s = s.trim();
    if !s.get(..5)?.eq_ignore_ascii_case("keys:") {
        return None;
    }
    let mut parts = vec![String::new()];
    let mut quoted = false;
    for c in s[5..].chars() {
        match c {
            '"' => { quoted = !quoted; parts.last_mut().unwrap().push(c) }
            ',' if !quoted => parts.push(String::new()),
            c => parts.last_mut().unwrap().push(c),
        }
    }
    let one = |t: &str| -> Result<Step, String> {
        if let Some(x) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
            return Ok(Step::Text(x.into()));
        }
        if let Some(n) = t.strip_suffix("ms").and_then(|n| n.trim().parse::<u64>().ok()) {
            return Ok(Step::Wait(n.min(10_000)));
        }
        parse(t).map(Step::Key).ok_or_else(|| t.to_string())
    };
    let steps: Result<Vec<_>, _> = parts.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).map(one).collect();
    Some(steps.and_then(|v| if v.is_empty() { Err("keys:".into()) } else { Ok(v) }))
}

/// Play it on the calling thread. False when it cannot be read.
pub fn play(steps: &[Step]) {
    // the shortcut that started this is still held down
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(1500) && [0x10, 0x11, 0x12, 0x5B, 0x5C].iter().any(|k| p::key_down(*k)) {
        std::thread::sleep(Duration::from_millis(8));
    }
    for s in steps {
        match s {
            Step::Wait(ms) => std::thread::sleep(Duration::from_millis(*ms)),
            Step::Text(t) => p::type_text(t),
            Step::Key(c) => {
                let mods: Vec<u16> = [(c.ctrl, 0x11), (c.win, 0x5B), (c.alt, 0x12), (c.shift, 0x10)].iter().filter(|m| m.0).map(|m| m.1).collect();
                let mut k: Vec<(u16, bool)> = mods.iter().map(|m| (*m, false)).collect();
                k.extend([(c.vk, false), (c.vk, true)]);
                k.extend(mods.iter().rev().map(|m| (*m, true)));
                p::send_keys(&k);
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steps() {
        assert_eq!(read("notepad.exe"), None);
        let v = read("keys: Ctrl+C, 200ms, \"a, b\", Enter").unwrap().unwrap();
        assert_eq!(v.len(), 4);
        assert_eq!(v[1], Step::Wait(200));
        assert_eq!(v[2], Step::Text("a, b".into()));
        assert_eq!(read("keys: Ctrl+C, wat").unwrap(), Err("wat".into()));
        assert!(read("keys:").unwrap().is_err());
    }
}
