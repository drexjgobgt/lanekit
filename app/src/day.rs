//! The light of the real hour. Where the sun stands follows from the clock, the
//! country set in Windows and its time zone: nothing is asked from the internet and
//! the place of the PC is never read. The painted wallpapers, the Dock and the Notch
//! all take their light from here.

use crate::theme::{hex, mix};
use chrono::{DateTime, Datelike, Local, Offset, Timelike};
use egui::Color32;
use std::sync::Mutex;

/// Where the PC is, as far as Windows' own settings tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub lat: f32,
    pub lon: f32,
}
/// Countries wider than their time zone: there the zone says more than the middle of the country.
const WIDE: [&str; 11] = ["US", "CA", "RU", "BR", "AU", "ID", "KZ", "MN", "MX", "CD", "GL"];
/// How far north the people of a time zone live. Asked when the country set in Windows says too
/// little: it is very wide, or it lies elsewhere, because many PCs are set to the United States.
const ZONES: [(&str, f32); 35] = [
    ("Hawaiian", 21.0), ("Alaskan", 61.0), ("Pacific SA", -33.0), ("Pacific", 37.0), ("US Mountain", 33.0), ("Mountain", 40.0), ("Central America", 14.0), ("Central Standard", 36.0), ("Eastern Standard", 40.0),
    ("SA Pacific", 2.0), ("Atlantic", 45.0), ("SA Western", 5.0), ("Argentina", -34.0), ("E. South America", -22.0), ("GMT", 52.0), ("W. Europe", 50.0), ("Romance", 45.0), ("W. Central Africa", 6.0),
    ("Egypt", 30.0), ("South Africa", -28.0), ("Israel", 32.0), ("Turkey", 40.0), ("Arab", 24.0), ("E. Africa", -1.0), ("Russian", 56.0), ("Iran", 34.0), ("Pakistan", 30.0), ("India", 22.0), ("Bangladesh", 24.0),
    ("SE Asia", 1.0), ("Singapore", 3.0), ("China", 32.0), ("Tokyo", 35.5), ("Korea", 37.0), ("AUS Eastern", -34.0),
];
/// Cities to choose from; the first of each Indonesian time zone also stands for the zone.
pub const CITIES: [(&str, f32, f32); 14] = [
    ("Jakarta", -6.2, 106.82), ("Makassar", -5.14, 119.42), ("Jayapura", -2.54, 140.71),
    ("Balikpapan", -1.27, 116.83), ("Bandung", -6.91, 107.61), ("Denpasar", -8.65, 115.22), ("Manado", 1.48, 124.85), ("Medan", 3.59, 98.67), ("Padang", -0.95, 100.35), ("Palembang", -2.98, 104.75), ("Pontianak", -0.03, 109.33), ("Semarang", -6.98, 110.42), ("Surabaya", -7.26, 112.75), ("Yogyakarta", -7.8, 110.37),
];
fn city(name: &str) -> Option<Place> {
    CITIES.iter().find(|c| c.0 == name).map(|c| Place { lat: c.1, lon: c.2 })
}
/// The city chosen in Settings; empty when Windows' own settings decide.
static CITY: Mutex<String> = Mutex::new(String::new());
pub fn live_in(name: &str) {
    let mut c = CITY.lock().unwrap();
    if *c != name {
        *c = name.into();
        *PLACE.lock().unwrap() = None;
    }
}
/// `offset_h` is the time zone without summer time, `name` what Windows calls it.
fn place_of(country: Option<(&str, f32, f32)>, offset_h: f32, name: &str) -> Place {
    let zone = offset_h * 15.0;
    let people = ZONES.iter().find(|z| name.starts_with(z.0)).map(|z| z.1);
    // Indonesia by its three zones, also on a PC that is set to a country far away
    let far = country.is_none_or(|c| ((c.2 - zone + 540.0).rem_euclid(360.0) - 180.0).abs() > 40.0);
    if country.is_some_and(|c| c.0 == "ID") || far && name.starts_with("SE Asia") {
        if let Some(c) = [7.0, 8.0, 9.0].iter().position(|z| *z == offset_h) {
            return Place { lat: CITIES[c].1, lon: CITIES[c].2 };
        }
    }
    match country {
        // this far from its own time lies no country but the widest
        Some((iso, lat, lon)) if ((lon - zone + 540.0).rem_euclid(360.0) - 180.0).abs() > 40.0 => Place { lat: people.unwrap_or(if iso == "RU" { lat } else { 30.0 }), lon: zone },
        Some((iso, lat, _)) if ["US", "CA", "RU", "AU", "BR"].contains(&iso) => Place { lat: people.unwrap_or(lat), lon: zone },
        Some((iso, lat, lon)) => Place { lat, lon: if WIDE.contains(&iso) { zone } else { lon } },
        None => Place { lat: people.unwrap_or(30.0), lon: zone },
    }
}

/// Height of the sun in degrees at `utc_h` hours of day `n` of the year.
fn altitude(p: Place, n: f32, utc_h: f32) -> f32 {
    let g = std::f32::consts::TAU / 365.0 * (n - 1.0 + (utc_h - 12.0) / 24.0);
    // NOAA's short series: the equation of time in minutes, and the declination
    let eq = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos() + 0.00148 * (3.0 * g).sin();
    let turn = ((utc_h * 60.0 + eq + 4.0 * p.lon) / 4.0 - 180.0).to_radians();
    let lat = p.lat.to_radians();
    (lat.sin() * dec.sin() + lat.cos() * dec.cos() * turn.cos()).clamp(-1.0, 1.0).asin().to_degrees()
}

/// A moment of light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// degrees above the horizon
    pub alt: f32,
    /// 1 in the morning, 0 in the evening; the one becomes the other around noon and midnight
    pub am: f32,
    /// 0 at sunrise, 1 at sunset; by night 0 at sunset, 1 at sunrise
    pub way: f32,
    /// how much of the moon is lit, 0 to 1
    pub moon: f32,
}
impl Sun {
    pub fn up(&self) -> bool {
        self.alt > RISE
    }
}
/// The upper rim touches the horizon here, seen through the air.
const RISE: f32 = -0.83;

/// Share of the moon that is lit, `days` after 1970.
fn moon(days: f64) -> f32 {
    let age = (days - 10962.76).rem_euclid(29.530_588) / 29.530_588; // the new moon of 6 January 2000
    ((1.0 - (age * std::f64::consts::TAU).cos()) / 2.0) as f32
}

/// The light at `t`, and the hours of sunrise and sunset around it (none far in the north or south).
pub fn at(p: Place, t: DateTime<Local>) -> (Sun, Option<(f32, f32)>) {
    let off = t.offset().fix().local_minus_utc() as f32 / 3600.0;
    let h = t.hour() as f32 + t.minute() as f32 / 60.0 + t.second() as f32 / 3600.0;
    let n = t.ordinal() as f32;
    let alt = |local: f32| altitude(p, n, local - off);
    // the highest moment of the day, then the two crossings beside it
    let noon = (0..=96).map(|i| 6.0 + i as f32 / 8.0).max_by(|a, b| alt(*a).total_cmp(&alt(*b))).unwrap_or(12.0);
    let cross = |mut lo: f32, mut hi: f32| {
        // `lo` is dark and `hi` is light
        (alt(lo) < RISE && alt(hi) > RISE).then(|| {
            for _ in 0..20 {
                let m = (lo + hi) / 2.0;
                if alt(m) > RISE { hi = m } else { lo = m }
            }
            hi
        })
    };
    let edges = cross(noon - 12.0, noon).zip(cross(noon + 12.0, noon));
    let way = match edges {
        Some((r, s)) if (r..=s).contains(&h) => (h - r) / (s - r),
        Some((r, s)) => (h - s).rem_euclid(24.0) / (24.0 - (s - r)),
        None => h / 24.0,
    };
    let sun = Sun { alt: alt(h), am: (0.5 - ((h - noon) / 24.0 * std::f32::consts::TAU).sin() * 2.0).clamp(0.0, 1.0), way: way.clamp(0.0, 1.0), moon: moon(t.timestamp() as f64 / 86400.0) };
    (sun, edges)
}

static PLACE: Mutex<Option<(i32, Place)>> = Mutex::new(None);
pub fn place() -> Place {
    if let Some(p) = city(&CITY.lock().unwrap()) {
        return p;
    }
    let off = Local::now().offset().fix().local_minus_utc();
    let mut g = PLACE.lock().unwrap();
    match *g {
        Some((o, p)) if o == off => p,
        _ => {
            let c = crate::platform::country();
            let (name, zone) = crate::platform::time_zone();
            let p = place_of(c.as_ref().map(|c| (c.0.as_str(), c.1, c.2)), zone, &name);
            *g = Some((off, p));
            p
        }
    }
}
/// LANEKIT_HOUR=18.2 shows another hour, for pictures and tests; 17x240 begins at 17 and runs 240 times as fast.
fn asked() -> Option<(f64, f64)> {
    static SET: std::sync::OnceLock<Option<(f64, f64)>> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        let v = std::env::var("LANEKIT_HOUR").ok()?;
        let (h, k) = v.split_once('x').unwrap_or((&v, "0"));
        Some((h.parse().ok()?, k.parse().ok()?))
    })
}
/// Seconds between two paintings: more on battery.
pub fn least(on_battery: bool) -> u64 {
    if asked().is_some_and(|a| a.1 > 0.0) { 3 } else if on_battery { 600 } else { 300 }
}
fn clock() -> DateTime<Local> {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = Local::now();
    let set = asked().map(|(h, k)| (h + BEGAN.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * k / 3600.0).min(23.99));
    set.and_then(|h| t.date_naive().and_hms_opt(0, 0, 0)?.and_local_timezone(Local).earliest().map(|d| d + chrono::Duration::seconds((h * 3600.0) as i64))).unwrap_or(t)
}
pub fn now() -> (Sun, Option<(f32, f32)>) {
    at(place(), clock())
}

/// Sunrise and sunset of a day, in the hours of this PC.
pub fn hours(d: chrono::NaiveDate) -> Option<(f32, f32)> {
    at(place(), d.and_hms_opt(12, 0, 0)?.and_local_timezone(Local).earliest()?).1
}

/// What the light does to colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// the sky from the top down
    pub sky: [Color32; 4],
    /// clouds from shade to light
    pub cloud: [Color32; 4],
    /// what is left of the colours on the ground
    pub land: [f32; 3],
    /// the sun or the moon itself, and how much it glows
    pub disc: Color32,
    pub glow: f32,
    /// how dark it is: stars and lamps
    pub dark: f32,
}
type Row = (f32, [u32; 4], [u32; 4], [f32; 3], u32, f32, f32);
/// By height of the sun, darkest first. Morning air is clearer and pinker, so it has its own two rows.
const NIGHT: Row = (-16.0, [0x050A24, 0x0B1740, 0x152A5E, 0x24407A], [0x111B40, 0x1B2A58, 0x2C4076, 0x5A72A8], [0.20, 0.25, 0.44], 0xEEF3FF, 0.30, 1.0);
const BLUE: Row = (-8.0, [0x0B1640, 0x1E2F72, 0x4A4C94, 0xA0689A], [0x232B60, 0x3C3F80, 0x6A5796, 0xB07FA6], [0.32, 0.34, 0.56], 0xFFE2D0, 0.34, 0.72);
const DUSK: Row = (-1.5, [0x23306F, 0x6A4C96, 0xDD6E78, 0xFFB067], [0x4E427F, 0x8F5589, 0xDC7C7C, 0xFFC792], [0.60, 0.46, 0.54], 0xFFE0A8, 0.62, 0.34);
const GOLD: Row = (7.0, [0x3D6FBE, 0x86A2D2, 0xF4C79A, 0xFFE3B0], [0x9A86AE, 0xD9A99E, 0xFBD9AE, 0xFFF3D6], [1.02, 0.84, 0.68], 0xFFF3CF, 0.36, 0.04);
const DAY: Row = (24.0, [0x0A4DB8, 0x2C86E3, 0x8FD0F6, 0xE4F6FB], [0x7FA9DC, 0xB4D3F1, 0xEAF5FD, 0xFFFFFF], [1.0, 1.0, 1.0], 0xFFFDF2, 0.42, 0.0);
const DAWN: Row = (-1.5, [0x2A3F86, 0x7B70B4, 0xEE9DB0, 0xFFD3B4], [0x625C9C, 0xA57FAE, 0xEDAFBC, 0xFFE0CC], [0.62, 0.54, 0.64], 0xFFEBCF, 0.34, 0.30);
const FRESH: Row = (7.0, [0x3C7BCB, 0x7FB2E4, 0xD9DDE6, 0xFFF0D6], [0x93A3CC, 0xC9C6DC, 0xF6E3DC, 0xFFFAF0], [0.96, 0.92, 0.82], 0xFFF8E2, 0.24, 0.02);

pub fn look(s: Sun) -> Look {
    let (a, b) = (half(s.alt, [NIGHT, BLUE, DUSK, GOLD, DAY]), half(s.alt, [NIGHT, BLUE, DAWN, FRESH, DAY]));
    a.toward(&b, s.am)
}
fn half(alt: f32, rows: [Row; 5]) -> Look {
    let i = rows.windows(2).position(|w| alt < w[1].0).unwrap_or(rows.len() - 2);
    let (a, b) = (rows[i], rows[i + 1]);
    let t = ((alt - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let l = |x: f32, y: f32| x + (y - x) * t;
    let four = |x: [u32; 4], y: [u32; 4]| std::array::from_fn(|k| mix(hex(x[k]), hex(y[k]), t));
    Look { sky: four(a.1, b.1), cloud: four(a.2, b.2), land: std::array::from_fn(|k| l(a.3[k], b.3[k])), disc: mix(hex(a.4), hex(b.4), t), glow: l(a.5, b.5), dark: l(a.6, b.6) }
}
impl Look {
    fn toward(&self, o: &Look, t: f32) -> Look {
        let l = |x: f32, y: f32| x + (y - x) * t;
        let four = |x: [Color32; 4], y: [Color32; 4]| std::array::from_fn(|k| mix(x[k], y[k], t));
        Look { sky: four(self.sky, o.sky), cloud: four(self.cloud, o.cloud), land: std::array::from_fn(|k| l(self.land[k], o.land[k])), disc: mix(self.disc, o.disc, t), glow: l(self.glow, o.glow), dark: l(self.dark, o.dark) }
    }
    /// The sky at height `y`, 0 at the top and 1 at the horizon.
    pub fn sky_at(&self, y: f32) -> Color32 {
        let k = [0.0, 0.35, 0.72, 1.0];
        let i = (0..2).find(|i| y <= k[i + 1]).unwrap_or(2);
        mix(self.sky[i], self.sky[i + 1], ((y - k[i]) / (k[i + 1] - k[i])).clamp(0.0, 1.0))
    }
}

/// The light on the Dock and the Notch: its colour, how strong it is (0 to 1), and how far to
/// the right it comes from (-1 to 1). It moves with the sun, or with the moon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    pub c: Color32,
    pub a: f32,
    pub side: f32,
}
pub fn rim() -> Rim {
    // half a minute old is new enough, and the shell asks with every picture
    static LAST: Mutex<Option<(std::time::Instant, Rim)>> = Mutex::new(None);
    let mut g = LAST.lock().unwrap();
    if let Some((t, r)) = *g {
        if t.elapsed().as_secs() < 30 {
            return r;
        }
    }
    let r = rim_of(now().0);
    *g = Some((std::time::Instant::now(), r));
    r
}
fn rim_of(s: Sun) -> Rim {
    let l = look(s);
    // low sun colours most, noon is white and even, the moon is faint
    let low = (1.0 - (s.alt - 1.0).abs() / 16.0).clamp(0.0, 1.0);
    // the glow stays where the sun went down until the moon takes over, and in the morning it waits for the sun
    let moon = ((-4.0 - s.alt) / 7.0).clamp(0.0, 1.0);
    let c = mix(mix(l.sky[3], l.cloud[2], 0.35), mix(l.cloud[3], Color32::WHITE, 0.25), moon);
    let sun = if s.up() { s.way * 2.0 - 1.0 } else { 1.0 - 2.0 * s.am };
    Rim { c, a: 0.34 + 0.5 * low, side: sun + (s.way * 2.0 - 1.0 - sun) * moon }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn edges(p: Place, offset: f32, n: f32) -> (f32, f32) {
        // read from the curve itself, minute by minute, in local hours
        let up: Vec<f32> = (0..1440).map(|m| m as f32 / 60.0).filter(|h| altitude(p, n, h - offset) > RISE).collect();
        (up[0], up[up.len() - 1])
    }

    #[test]
    fn the_sun_rises_when_the_almanac_says() {
        let near = |(a, b): (f32, f32), (r, s): (f32, f32)| assert!((a - r).abs() < 0.1 && (b - s).abs() < 0.1, "{a} {b} for {r} {s}");
        // Jakarta 29 December: 5:39 and 18:09. London 21 June: 4:43 and 21:21. London 21 December: 8:04 and 15:53.
        near(edges(Place { lat: -6.2, lon: 106.8 }, 7.0, 363.0), (5.65, 18.15));
        near(edges(Place { lat: 51.5, lon: -0.1 }, 1.0, 172.0), (4.72, 21.35));
        near(edges(Place { lat: 51.5, lon: -0.1 }, 0.0, 355.0), (8.07, 15.88));
    }

    /// Against sunrise-sunset.org, to three minutes.
    #[test]
    fn indonesian_cities_see_the_sun_on_time() {
        for (name, zone, day, up, down) in [("Jakarta", 7.0, 364.0, 5.678, 18.158), ("Makassar", 8.0, 364.0, 5.868, 18.287), ("Jayapura", 9.0, 172.0, 5.660, 17.636)] {
            let (r, s) = edges(city(name).unwrap(), zone, day);
            assert!((r - up).abs() < 0.05 && (s - down).abs() < 0.05, "{name}: {r} {s} for {up} {down}");
        }
        assert_eq!(city("Atlantis"), None);
    }

    #[test]
    fn wide_countries_use_their_zone() {
        let at = |c, z, n| { let p = place_of(c, z, n); (p.lat, p.lon) };
        assert_eq!(at(Some(("ID", -5.0, 120.0)), 7.0, "SE Asia Standard Time"), (-6.2, 106.82));
        assert_eq!(at(Some(("ID", -5.0, 120.0)), 9.0, "Tokyo Standard Time"), (-2.54, 140.71));
        assert_eq!(at(Some(("TH", 15.0, 101.0)), 7.0, "SE Asia Standard Time"), (15.0, 101.0));
        assert_eq!(at(Some(("ES", 40.0, -4.0)), 1.0, "Romance Standard Time"), (40.0, -4.0));
        assert_eq!(at(None, -5.0, "?"), (30.0, -75.0));
        // set to the United States, used in Jakarta
        assert_eq!(at(Some(("US", 39.0, -98.0)), 7.0, "SE Asia Standard Time"), (-6.2, 106.82));
        assert_eq!(at(Some(("US", 39.0, -98.0)), -10.0, "Hawaiian Standard Time"), (21.0, -150.0));
        assert_eq!(at(Some(("CL", -30.0, -71.0)), -4.0, "Pacific SA Standard Time"), (-30.0, -71.0));
    }

    #[test]
    fn the_light_never_jumps() {
        let p = Place { lat: -6.2, lon: 106.8 };
        let gap = |a: Color32, b: Color32| a.r().abs_diff(b.r()).max(a.g().abs_diff(b.g())).max(a.b().abs_diff(b.b()));
        for p in [p, Place { lat: 51.5, lon: 0.0 }, Place { lat: 78.0, lon: 15.0 }] {
            let day = Local.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap();
            let mut last: Option<(Look, Rim)> = None;
            for m in (0..1440).step_by(5) {
                let (s, _) = at(p, day + chrono::Duration::minutes(m));
                assert!((0.0..=1.0).contains(&s.way) && (0.0..=1.0).contains(&s.moon));
                let now = (look(s), rim_of(s));
                if let Some((l, r)) = last {
                    for k in 0..4 {
                        assert!(gap(l.sky[k], now.0.sky[k]) < 60, "sky {k} at {m} min");
                        assert!(gap(l.cloud[k], now.0.cloud[k]) < 60, "cloud {k} at {m} min");
                    }
                    assert!(gap(r.c, now.1.c) < 40 && (r.a - now.1.a).abs() < 0.1 && (r.side - now.1.side).abs() < 0.45, "rim at {m} min");
                }
                last = Some(now);
            }
        }
    }

    #[test]
    fn the_moon_is_full_when_it_was() {
        // full 2025-01-13 22:27, new 2025-01-29 12:36 UTC
        assert!(moon(1_736_807_220.0 / 86400.0) > 0.98);
        assert!(moon(1_738_154_160.0 / 86400.0) < 0.02);
    }
}
