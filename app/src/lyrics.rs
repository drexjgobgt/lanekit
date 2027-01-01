//! The words of the song, line by line, from lrclib.net. Only when the user has turned it on:
//! the title and the artist of each song leave this PC then, and nothing else.

use crate::shared;
use crate::sys::Media;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where each line begins, in seconds, and its words.
pub type Lines = Arc<Vec<(f32, String)>>;
#[derive(Clone, Debug)]
pub enum Words {
    /// on the way
    Asked,
    /// nobody has written them down, or not for this recording
    None,
    /// no answer; it may be asked again after that
    Failed(Instant),
    Here(Lines),
}
static KEPT: Mutex<Vec<(String, Words)>> = Mutex::new(Vec::new());
/// How far the length of a recording may be off, in seconds. Words of another version come too early or too late.
const OFF: f32 = 3.0;

/// The words of this song. Whoever asks first sends for them.
pub fn of(m: &Media) -> Words {
    if !shared::is_demo() && !shared::get().cfg.lyrics || m.title.is_empty() || m.len < 20.0 {
        return Words::None;
    }
    let (title, artist) = (title(&m.title, &m.artist), artist(&m.artist));
    let key = format!("{title}\n{artist}\n{:.0}", m.len);
    let mut l = KEPT.lock().unwrap();
    if let Some((_, w)) = l.iter().find(|k| k.0 == key) {
        if !matches!(w, Words::Failed(t) if *t < Instant::now()) {
            return w.clone();
        }
    }
    l.retain(|k| k.0 != key);
    if l.len() > 24 {
        l.remove(0);
    }
    l.push((key.clone(), Words::Asked));
    drop(l);
    let len = m.len;
    std::thread::spawn(move || {
        let w = fetch(&title, &artist, len);
        if let Some(k) = KEPT.lock().unwrap().iter_mut().find(|k| k.0 == key) {
            k.1 = w;
        }
        crate::pulse::repaint(crate::NOTCH_ID);
        crate::desk::repaint("song");
    });
    Words::Asked
}
/// The line that is sung at `at`, None before the first one.
pub fn line(l: &Lines, at: f32) -> Option<usize> {
    l.partition_point(|x| x.0 <= at + 0.12).checked_sub(1)
}
/// How long until the next line begins.
pub fn next(l: &Lines, at: f32) -> Option<Duration> {
    l.iter().find(|x| x.0 > at + 0.12).map(|x| Duration::from_secs_f32((x.0 - at - 0.11).max(0.02)))
}
/// Where the song is now.
pub fn now(m: &Media) -> f32 {
    (m.pos + if m.playing { m.at.map_or(0.0, |t| t.elapsed().as_secs_f32()) } else { 0.0 }).min(m.len.max(0.0))
}

fn fetch(title: &str, artist: &str, len: f32) -> Words {
    let ask = |t: &str, a: &str| {
        let url = format!("https://lrclib.net/api/search?track_name={}&artist_name={}", code(t), code(a));
        let mut body = vec![];
        crate::update::read_url(&url, 2 << 20, &mut body).then_some(body)
    };
    match ask(title, artist) {
        Some(b) => choose(&b, len).map_or(Words::None, |l| Words::Here(Arc::new(l))),
        None => Words::Failed(Instant::now() + Duration::from_secs(90)),
    }
}
/// The version whose length fits best.
fn choose(body: &[u8], len: f32) -> Option<Vec<(f32, String)>> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let mut best: Vec<(f32, &str)> = v.as_array()?.iter().filter_map(|x| {
        let off = (x["duration"].as_f64()? as f32 - len).abs();
        (off <= OFF).then_some((off, x["syncedLyrics"].as_str()?))
    }).collect();
    best.sort_by(|a, b| a.0.total_cmp(&b.0));
    best.into_iter().map(|b| lines(b.1)).find(|l| l.len() > 3)
}
/// Lines like `[01:02.50]words`. One line may be sung at several times.
fn lines(s: &str) -> Vec<(f32, String)> {
    let mut out = vec![];
    for l in s.lines() {
        let (mut rest, mut at) = (l.trim(), vec![]);
        while let Some((t, r)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some((m, s)) = t.split_once(':') else { break };
            let (Ok(m), Ok(s)) = (m.trim().parse::<u32>(), s.trim().parse::<f32>()) else { break };
            if !(0.0..60.0).contains(&s) || m > 600 {
                break;
            }
            at.push(m as f32 * 60.0 + s);
            rest = r.trim_start();
        }
        let words: String = rest.chars().filter(|c| !c.is_control()).take(160).collect();
        out.extend(at.into_iter().map(|t| (t, words.trim().to_string())));
    }
    out.sort_by(|a: &(f32, String), b| a.0.total_cmp(&b.0));
    out
}

/// Without what only the video has in its name: "(Official Video)", "Artist - " in front.
fn title(t: &str, by: &str) -> String {
    const EXTRA: [&str; 16] = ["official", "video", "lyric", "lirik", "audio", "visualizer", "remaster", "hd", "4k", "mv", "m/v", "feat", "ft.", "live at", "live from", "karaoke"];
    let mut t = t.to_string();
    let mut from = 0;
    while let Some(a) = t[from..].find(['(', '[']).map(|i| i + from) {
        let end = if t[a..].starts_with('(') { ')' } else { ']' };
        let Some(b) = t[a..].find(end).map(|i| a + i + 1) else { break };
        let inner = t[a + 1..b - 1].to_lowercase();
        if inner.split(|c: char| !c.is_alphanumeric() && c != '.' && c != '/').any(|w| EXTRA.contains(&w)) || EXTRA.iter().any(|e| e.contains(' ') && inner.contains(e)) {
            t.replace_range(a..b, " ");
            from = a;
        } else {
            from = b;
        }
    }
    let mut t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let by = artist(by).to_lowercase();
    for cut in [" - ", " – ", " — "] {
        if let Some((a, b)) = t.split_once(cut) {
            let a = a.to_lowercase();
            if !by.is_empty() && !b.trim().is_empty() && (a.contains(&by) || by.contains(a.trim())) {
                t = b.trim().to_string();
                break;
            }
        }
    }
    let low = t.to_lowercase();
    // letters can change their length in lower case, so only where both agree
    for cut in [" feat. ", " ft. ", " | "] {
        if let Some(i) = low.find(cut).filter(|i| *i > 0 && t.is_char_boundary(*i) && low.len() == t.len()) {
            return t[..i].trim().to_string();
        }
    }
    t
}
/// The first of several, without the channel's "- Topic" and "VEVO".
fn artist(a: &str) -> String {
    let a = a.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO");
    a.split([',', ';']).next().unwrap_or("").split(" & ").next().unwrap_or("").trim().to_string()
}
/// For an address.
fn code(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Words of our own, for pictures.
pub fn demo(m: &Media) {
    let l: Vec<(f32, String)> = [crate::theme::tr("lampu kota menyala satu satu", "the city lights come on one by one"), crate::theme::tr("angin sore lewat di jendela", "the evening wind is passing by"), crate::theme::tr("aku pulang pelan pelan", "I am walking slowly home"), crate::theme::tr("langit masih menyimpan senja", "the sky still keeps a little sun"), crate::theme::tr("dan malam belum juga datang", "and night is still not here"), crate::theme::tr("kita duduk di tepi danau", "we sit beside the lake")].iter().enumerate().map(|(i, t)| (now(m) - 9.0 + i as f32 * 4.0, t.to_string())).collect();
    *KEPT.lock().unwrap() = vec![(format!("{}\n{}\n{:.0}", title(&m.title, &m.artist), artist(&m.artist), m.len), Words::Here(Arc::new(l)))];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_videos_become_names_of_songs() {
        for (t, a, want, by) in [
            ("Bohemian Rhapsody (Official Video Remastered)", "Queen Official", "Bohemian Rhapsody", "Queen Official"),
            ("Queen - Bohemian Rhapsody [4K]", "Queen - Topic", "Bohemian Rhapsody", "Queen"),
            ("Evaluasi", "Hindia, Someone", "Evaluasi", "Hindia"),
            ("Sial (Lirik)", "MahaliniVEVO", "Sial", "Mahalini"),
            ("(I Can't Get No) Satisfaction", "The Rolling Stones", "(I Can't Get No) Satisfaction", "The Rolling Stones"),
            ("Lampu ft. Seseorang", "A & B", "Lampu", "A"),
            ("夜に駆ける (Official Video)", "YOASOBI", "夜に駆ける", "YOASOBI"),
            ("Half (open", "X", "Half (open", "X"),
            ("İstanbul ft. X", "Y", "İstanbul ft. X", "Y"),
        ] {
            assert_eq!((title(t, a).as_str(), artist(a).as_str()), (want, by), "{t}");
        }
        assert_eq!(code("a b&c/é"), "a%20b%26c%2F%C3%A9");
    }

    #[test]
    fn lines_and_their_time() {
        let l = lines("[ar:Somebody]\n[00:10.00]one\n[00:05.50][01:00.00] two \nno time\n[00:20.00]\n[99:99.00]odd\n[x:y]z");
        assert_eq!(l, [(5.5, "two".into()), (10.0, "one".into()), (20.0, "".into()), (60.0, "two".into())]);
        let l = Arc::new(l);
        assert_eq!((line(&l, 0.0), line(&l, 5.5), line(&l, 12.0), line(&l, 999.0)), (None, Some(0), Some(1), Some(3)));
        assert!(next(&l, 12.0).unwrap().as_secs_f32() > 7.5 && next(&l, 70.0).is_none());
    }

    #[test]
    fn only_the_same_recording() {
        let b = br#"[{"duration":200,"syncedLyrics":"[00:01.00]a\n[00:02.00]b\n[00:03.00]c\n[00:04.00]far"},{"duration":181.5,"syncedLyrics":"[00:01.00]a\n[00:02.00]b\n[00:03.00]c\n[00:04.00]near"},{"duration":180,"syncedLyrics":null}]"#;
        assert_eq!(choose(b, 180.0).unwrap()[3].1, "near");
        assert!(choose(b, 190.0).is_none());
        assert!(choose(b"[]", 180.0).is_none() && choose(b"<html>", 180.0).is_none());
    }

    /// Asks the real service: `cargo test -- --ignored lrclib`.
    #[test]
    #[ignore]
    fn lrclib_answers() {
        let Words::Here(l) = fetch("Bohemian Rhapsody", "Queen", 354.0) else { panic!("no words") };
        println!("{} lines", l.len());
        assert!(l.len() > 20);
    }
}
