//! Every flare and eruption that the Sun makes by itself (`src/sun_rhythm.rs`), as a list.
//! It needs no card and no window.
//!
//! ```text
//! sun_rhythm quiet|usual|very DAYS [seed=1] [from=MINUTE] [least=C1] [seen]
//!   from=   the first minute, 0 without
//!   least=  only flares of this class or more: B5, C1, M1
//!   seen    only those on the side that faced the Earth
//! ```
//!
//! A line for each: the minute its light begins to rise, that as day and hour, the group of
//! spots, longitude from the middle of that side and latitude in degrees, the class, how
//! bright and how large it is drawn, minutes to the peak and from there to half of it, how
//! long it is seen, and what kind of eruption comes of it.

#[allow(dead_code)]
#[path = "../src/gpu_time.rs"]
mod gpu_time;
#[allow(dead_code)]
#[path = "../src/sun.rs"]
mod sun;

use sun::extreme::Kind;
use sun::rhythm::{Event, list};
use sun::{Activity, Star};

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let word = |key: &str| {
        v.iter()
            .find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let number = |key: &str, or: f64| word(key).map_or(or, |t| t.parse().expect("a number"));
    let activity = match v.first().map(String::as_str) {
        Some("quiet") => Activity::Quiet,
        Some("usual") => Activity::Usual,
        Some("very") => Activity::Very,
        _ => panic!("quiet, usual or very"),
    };
    let days: f64 = v.get(1).map_or(1.0, |d| d.parse().expect("days"));
    let star = Star {
        seed: number("seed", 1.0) as i32,
        ..Star::sun_in(activity)
    };
    let least = word("least").map_or(0.0, |w| {
        let (letter, x) = w.split_at(1);
        let one = match letter {
            "X" => 1e-4,
            "M" => 1e-5,
            "C" => 1e-6,
            _ => 1e-7,
        };
        one * x.parse::<f64>().unwrap_or(1.0)
    });
    let from = number("from", 0.0);
    let seen = v.iter().any(|w| w == "seen");
    println!("minute,day_hour,group,lon,lat,class,bright,size,rise,half,lasts,eruption");
    let mut counts = [0; 4];
    for e in list(&star, from, from + days * 1440.0) {
        let (lon, lat) = at(&e);
        if (seen && lon.abs() > 90.0) || (e.flares && e.class < least) {
            continue;
        }
        counts[0] += (e.flares && e.class >= 1e-6) as i32;
        counts[1] += (e.flares && e.class >= 1e-5) as i32;
        counts[2] += (e.flares && e.class >= 1e-4) as i32;
        counts[3] += e.erupts.is_some() as i32;
        let (day, left) = ((e.start / 1440.0).floor(), e.start.rem_euclid(1440.0));
        let kind = match e.erupts {
            None => "",
            Some(Kind::Leaves) => "tears off",
            Some(Kind::Falls) => "falls back",
            Some(Kind::Jet) => "jet",
        };
        println!(
            "{:.1},{day} {:02}:{:02},{},{lon:.0},{lat:.0},{},{:.2},{:.2},{:.1},{:.1},{:.0},{kind}",
            e.start,
            (left / 60.0) as u32,
            (left % 60.0) as u32,
            e.group,
            e.name(),
            e.power(),
            e.size(),
            e.curve.rise,
            e.curve.half,
            e.curve.lasts(),
        );
    }
    let [c, m, x, gone] = counts.map(|n| f64::from(n) / days);
    eprintln!(
        "a day: {c:.2} of class C or more, {m:.2} of M or more, {x:.2} of X, {gone:.2} eruptions"
    );
}

/// Longitude from the middle of the side that faced the Earth, and latitude.
fn at(e: &Event) -> (f64, f64) {
    let lon = e.at.y.atan2(e.at.x).to_degrees() + 90.0;
    let lon = if lon > 180.0 { lon - 360.0 } else { lon };
    (lon, e.at.z.asin().to_degrees())
}
