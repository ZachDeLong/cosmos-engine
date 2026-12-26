//! Make the file of all known asteroids from the Minor Planet Center's orbit
//! file, and see how good it is (ADR-057, research/notes/real-belt.md). The
//! orbit file stays out of the repo: `assets/ASTEROIDS.md` says where to get it.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example known_belt -- make MPCORB.DAT 2026-12-23 OUT
//! cargo run --release -p cosmos-viewer --example known_belt -- check OUT MPCORB.DAT DIR
//! cargo run --release -p cosmos-viewer --example known_belt -- sizes OUT > sizes.csv
//! cargo run --release -p cosmos-viewer --example known_belt -- time OUT
//! ```
//!
//! `check` compares with answers of JPL Horizons in DIR.

use cosmos_core::Vec3;
use cosmos_reference::belt::{AU, Asteroid, Control, Moment};
use cosmos_reference::belt_run::heavies;
use cosmos_reference::carry::Carrier;
use cosmos_reference::known::{Known, Middle, Small, class_of};
use cosmos_reference::mpcorb::{LONGEST_LINE, Line, MOST_ORBITS, Out, day_of, read};
use cosmos_reference::named::find;
use cosmos_reference::planets::{AU_KM, date_at, date_text, unit_days};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

/// Days in a step from the day of the elements.
const STEP: f64 = 2.0;
const HANDS: usize = 4;
/// Longest orbit file that is read.
const MOST_BYTES: u64 = 1 << 30;

/// The orbits of the file, and its checksum. The table begins below a line of
/// dashes.
fn orbits(path: &Path) -> (Vec<Line>, String) {
    let file = std::fs::File::open(path).expect("the orbit file");
    let mut from = BufReader::new(file.take(MOST_BYTES));
    let (mut all, mut sum, mut line) = (vec![], Sha256::new(), vec![]);
    let (mut table, mut bad) = (false, 0);
    loop {
        line.clear();
        let n = from.by_ref().take(1 << 16).read_until(b'\n', &mut line);
        if n.expect("a file that can be read") == 0 {
            break;
        }
        sum.update(&line);
        let text = line.trim_ascii_end();
        if !table {
            table = text.len() > 100 && text.iter().all(|&c| c == b'-');
        } else if !text.is_empty() {
            assert!(text.len() <= LONGEST_LINE && all.len() < MOST_ORBITS);
            match read(text) {
                Some(l) => all.push(l),
                None => bad += 1,
            }
        }
    }
    let sum: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
    eprintln!(
        "{} orbits, {bad} lines that are none, SHA-256 {sum}",
        all.len()
    );
    assert!(bad * 1000 < all.len(), "this is not the orbit file");
    (all, sum)
}

/// Orbits as they are on the day `day`, in steps of `step` days.
fn on_day(all: &[&Line], day: f64, step: f64) -> Vec<Option<(Vec3, Vec3)>> {
    let mut ways: BTreeMap<u64, Carrier> = BTreeMap::new();
    for l in all {
        let new = || Carrier::new(l.epoch, day, step);
        ways.entry(l.epoch.to_bits()).or_insert_with(new);
    }
    let one = |l: &&Line| {
        let (r, v) = l.state();
        ways[&l.epoch.to_bits()].carry(r, v)
    };
    let part = all.len().div_ceil(HANDS).max(1);
    std::thread::scope(|s| {
        let some: Vec<_> = all
            .chunks(part)
            .map(|p| s.spawn(move || p.iter().map(one).collect::<Vec<_>>()))
            .collect();
        some.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

fn km(a: Vec3, b: Vec3) -> f64 {
    (a - b).norm() * AU * AU_KM
}

fn share(all: &mut [f64], x: f64) -> f64 {
    all.sort_by(f64::total_cmp);
    all[((all.len() - 1) as f64 * x).round() as usize]
}

fn make(path: &Path, day: f64, out: &Path) {
    let (all, _) = orbits(path);
    let mut left = BTreeMap::<Out, usize>::new();
    let good: Vec<&Line> = all
        .iter()
        .filter(|l| match l.check(day) {
            Ok(()) => true,
            Err(why) => {
                *left.entry(why).or_default() += 1;
                false
            }
        })
        .collect();
    eprintln!("{} are good enough; left out: {left:?}", good.len());
    let begun = std::time::Instant::now();
    let there = on_day(&good, day, STEP);
    eprintln!("brought to {} in {:.1?}", date_text(day), begun.elapsed());
    let gone = there.iter().filter(|x| x.is_none()).count();
    // Half the step, for some.
    let some: Vec<&Line> = good.iter().step_by(50).copied().collect();
    let finer = on_day(&some, day, STEP / 2.0);
    let off = there.iter().step_by(50).zip(&finer);
    let mut off: Vec<f64> = off
        .filter_map(|(a, b)| Some(km((*a)?.0, (*b)?.0)))
        .collect();
    eprintln!(
        "half the step moves {} of them by {:.3} km (half), {:.1} km (99%), {:.0} km (most)",
        off.len(),
        share(&mut off, 0.5),
        share(&mut off, 0.99),
        share(&mut off, 1.0)
    );
    let states: Vec<_> = good
        .iter()
        .zip(&there)
        .filter_map(|(l, s)| s.map(|(r, v)| (l.number, class_of(l.h), r, v)))
        .collect();
    let written = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let written = written.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let written = 2_440_587.5 + written.map_or(0.0, |t| t.as_secs_f64() / 86_400.0);
    let source = format!("Minor Planet Center, MPCORB.DAT of {}", date_text(written));
    let known = Known::new(day, &source, all.len() as u64, &states).expect("a valid file");
    let bytes = known.write();
    // What was rounded away.
    let begun = std::time::Instant::now();
    let small = known.orbits().unwrap();
    eprintln!("unpacked in {:.2?}", begun.elapsed());
    let mut lost: Vec<f64> = states
        .iter()
        .step_by(7)
        .filter_map(|&(_, c, r, v)| Some(km(Small::new(r, v, c)?.state().0, r)))
        .collect();
    eprintln!(
        "rounding moves them by {:.0} km (half), {:.0} km (99%), {:.0} km (most)",
        share(&mut lost, 0.5),
        share(&mut lost, 0.99),
        share(&mut lost, 1.0)
    );
    std::fs::write(out, &bytes).expect("write the file");
    eprintln!(
        "{} asteroids, {} of them packed and {gone} lost on the way; {} bytes, {:.2} each; \
         checksum {:016x}",
        known.count(),
        small.len(),
        bytes.len(),
        bytes.len() as f64 / known.count() as f64,
        known.sum
    );
}

fn open(path: &Path) -> Known {
    Known::open(path).expect("a valid file")
}

/// The answers of JPL Horizons in `dir`: `names.txt` has a line for each,
/// `TAG|name as in the orbit file`, and `h_TAG.txt` is what Horizons said: day,
/// date, x, y, z and more, in au from the Sun along the ecliptic.
fn answers(dir: &Path) -> Vec<(String, Vec<(f64, Vec3)>)> {
    let names = std::fs::read_to_string(dir.join("names.txt")).expect("names.txt");
    let one = |l: &str| {
        let (tag, name) = l.split_once('|').expect("TAG|name");
        let text = std::fs::read_to_string(dir.join(format!("h_{tag}.txt"))).expect("an answer");
        let table = text
            .split("$$SOE")
            .nth(1)
            .and_then(|t| t.split("$$EOE").next());
        let row = |l: &str| {
            let x: Vec<&str> = l.split(',').map(str::trim).collect();
            let n = |k: usize| x.get(k)?.parse::<f64>().ok();
            Some((n(0)?, Vec3::new(n(2)?, n(3)?, n(4)?)))
        };
        let table = table.expect("a table").lines().filter_map(row).collect();
        (name.to_string(), table)
    };
    names.lines().map(one).collect()
}

/// How far from JPL's places our own are, in km: on the day of the elements, on
/// the file's day as brought there and as the file has them, and then as a run
/// goes on.
fn check(known: &Path, path: &Path, dir: &Path) {
    let known = open(known);
    let answers = answers(dir);
    let text = std::fs::read(path).expect("the orbit file");
    let mut lines = BTreeMap::new();
    for l in text.split(|&c| c == b'\n').filter(|l| l.len() > 190) {
        let name = String::from_utf8_lossy(&l[166..194]).trim().to_string();
        if answers.iter().any(|a| a.0 == name)
            && let Some(line) = read(l)
        {
            lines.insert(name, line);
        }
    }
    let day = known.day;
    let start = known.start(day);
    let first = heavies(&start);
    let to = |a: Vec3, au: Vec3| km(a, au * (1.0 / AU));
    let mut all: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    println!("name, class, then km from JPL: elements, brought, in the file, then by day");
    for (name, table) in &answers {
        let l = &lines[name];
        // The others were drawn by lot.
        let by_name = l.number.is_some_and(|n| find(n).is_some());
        let (r, v) = l.state();
        let at = |day: f64| table.iter().find(|a| a.0 == day).map(|a| a.1);
        let there = |days| Carrier::new(l.epoch, day, days).carry(r, v).unwrap();
        let mut row = vec![];
        let mut put = |what: String, x: f64| {
            row.push(format!("{x:.0}"));
            if !by_name {
                all.entry(what).or_default().push(x);
            }
        };
        put(
            "0 elements".into(),
            at(l.epoch).map_or(f64::NAN, |x| to(r, x)),
        );
        let (r, v) = there(STEP);
        put("1 brought".into(), to(r, at(day).unwrap()));
        let small = Small::new(r, v, 1);
        let (r, v) = small.map_or((r, v), |s| s.state());
        put("2 file".into(), to(r, at(day).unwrap()));
        // As the card's twin steps it, and as the picture shows it on the way.
        let (r, v) = Middle::on(day).from((r, v));
        let mut h = first.clone();
        let mut now = Moment::<f64>::new(h.dt(), &h.moons.list);
        let mut a = Asteroid::new(r, v, &now);
        let mut before = h.dt();
        for &(then, place) in table.iter().filter(|a| a.0 > day) {
            while date_at(day, h.tick + h.stride(), 0.0) <= then {
                let dt = h.dt();
                let was = Moment::<f32>::new(dt, &h.moons.list);
                h.step();
                a.step(
                    before as f32,
                    &was,
                    &Moment::<f32>::new(h.dt(), &h.moons.list),
                );
                before = dt;
            }
            now = Moment::new(h.dt(), &h.moons.list);
            let (r, v) = a.state(before, &now);
            let tau = (then - date_at(day, h.tick, 0.0)) / unit_days();
            let mut m = h.moons.clone();
            m.dt = h.dt();
            let seen = Control::new(r, v).place(before, &now, tau, &m.ahead(tau));
            let years = (then - day) / 365.25;
            put(
                format!("3 after {years:4.0} years"),
                to(seen.unwrap(), place),
            );
        }
        println!("{name}, {:?}, {}", l.unsure.unwrap(), row.join(", "));
    }
    println!("The ones drawn by lot: half / 90% / most");
    for (what, mut x) in all {
        x.retain(|x| x.is_finite());
        let [a, b, c] = [0.5, 0.9, 1.0].map(|q| share(&mut x, q));
        println!("{what}: {a:.0} / {b:.0} / {c:.0} km, {}", x.len());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["make", from, day, to] => {
            let d: Vec<u32> = day.split('-').map(|x| x.parse().expect("a day")).collect();
            let day = day_of(d[0] as i32, d[1], d[2]).expect("a day such as 2026-12-23");
            make(Path::new(from), day, Path::new(to));
        }
        ["check", from, orbits, dir] => {
            check(Path::new(from), Path::new(orbits), Path::new(dir));
        }
        ["time", from] => {
            let known = open(Path::new(from));
            for days in [0.0, 30.0, 365.0, 1826.0, 7300.0] {
                let start = known.start(known.day + days);
                let begun = std::time::Instant::now();
                known.begin(&start, 6, &|| false).unwrap();
                println!("{days} days later: {:.2?}", begun.elapsed());
            }
        }
        ["sizes", from] => {
            println!("size_au,oval,tilt_deg,longitude_deg");
            for a in open(Path::new(from)).orbits().unwrap() {
                let [size, oval, tilt, place] = a.numbers();
                println!("{size:.6},{oval:.5},{tilt:.3},{place:.3}");
            }
        }
        _ => panic!(
            "known_belt make MPCORB.DAT DAY OUT, check OUT MPCORB.DAT DIR, sizes OUT or time OUT"
        ),
    }
}
