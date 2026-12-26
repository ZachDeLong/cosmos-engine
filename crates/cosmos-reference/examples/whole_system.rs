//! How well the bodies of a whole run go: against JPL Horizons, in energy, how long
//! Mercury and the Moon stay, and how long it takes. For the note whole-system.md.
//!
//! `cargo run --release -p cosmos-reference --example whole_system -- horizons`

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, DAY, Look};
use cosmos_reference::belt::AU;
use cosmos_reference::planets::{HORIZONS_DAY, World, all_on, radius_of, unit_days};
use cosmos_reference::system::System;
use cosmos_reference::whole::{SUN_RADIUS, time};
use std::time::Instant;

const SEEN: &str = include_str!("../tests/horizons.csv");
const JUDGED: &str = include_str!("../tests/horizons-judged.csv");
const AU_KM: f64 = 149_597_870.7;

fn system(date: f64) -> System {
    System::new(1.0, SUN_RADIUS, all_on(date))
}

/// The days of the table, and where all are then in units of length.
fn table(text: &str) -> Vec<(f64, Vec<(World, Vec3)>)> {
    let mut out: Vec<(f64, Vec<(World, Vec3)>)> = vec![];
    for line in text.lines().skip(2) {
        let f: Vec<&str> = line.split(',').collect();
        let x: Vec<f64> = f[1..].iter().map(|x| x.parse().unwrap()).collect();
        let world = World::ALL.into_iter().find(|w| format!("{w:?}") == f[0]);
        let one = (world.unwrap(), Vec3::new(x[1], x[2], x[3]) / AU);
        match out.iter_mut().find(|d| d.0 == x[0]) {
            Some(d) => d.1.push(one),
            None => out.push((x[0], vec![one])),
        }
    }
    out
}

fn horizons(text: &str) {
    println!("days from start, then the angle in arc seconds, and kilometres:");
    for (day, all) in table(text) {
        let here = system(day);
        let earth = |f: &dyn Fn(World) -> Vec3| f(World::Earth);
        print!("{:>8.1} y", (day - HORIZONS_DAY) / 365.25);
        for w in World::ALL {
            let mine = |w: World| here.get(w.id()).unwrap().r;
            let jpl = |w: World| all.iter().find(|x| x.0 == w).unwrap().1;
            // The Moon as seen from the Earth.
            let (a, b) = match w {
                World::Moon => (mine(w) - earth(&mine), jpl(w) - earth(&jpl)),
                w => (mine(w), jpl(w)),
            };
            let off = (a - b).norm();
            let sec = off / b.norm() * 206_264.8;
            print!("  {w:?} {sec:.2}\" {:.0}", off * AU * AU_KM);
        }
        println!();
    }
}

fn go(all: &mut System, years: f64) -> f64 {
    let days = (years * 365.25 / unit_days() / time(DAY)) as u64;
    let begun = Instant::now();
    for _ in 0..days {
        all.go(time(DAY));
    }
    begun.elapsed().as_secs_f64() * 1e3 / years
}

/// Largest and least distance from the Sun of Mercury, and of the Moon from the Earth.
fn long(years: f64) {
    let mut all = system(HORIZONS_DAY);
    let start = all.sums();
    let days = (years * 365.25 / unit_days() / time(DAY)) as u64;
    let every = days / 20;
    let (mut mercury, mut moon) = ([f64::MAX, 0.0f64], [f64::MAX, 0.0f64]);
    for day in 1..=days {
        let met = all.go(time(DAY));
        assert!(met.is_empty(), "{met:?}");
        let at = |w: World| all.get(w.id()).unwrap().r;
        let take = |x: &mut [f64; 2], d: f64| *x = [x[0].min(d), x[1].max(d)];
        take(&mut mercury, at(World::Mercury).norm() * AU);
        let d = (at(World::Moon) - at(World::Earth)).norm();
        take(&mut moon, d * AU * AU_KM);
        if day % every == 0 {
            let (e, l) = all.sums();
            println!(
                "{:>8.0} y: energy {:+.2e}, spin {:.2e}, Mercury {:.4} to {:.4} au, Moon {:.0} to {:.0} km",
                day as f64 * time(DAY) * unit_days() / 365.25,
                e / start.0 - 1.0,
                (l - start.1).norm() / start.1.norm(),
                mercury[0],
                mercury[1],
                moon[0],
                moon[1],
            );
            (mercury, moon) = ([f64::MAX, 0.0], [f64::MAX, 0.0]);
        }
    }
}

/// A star of half a Sun from the side, that passes at 2 au.
fn star(id: u32) -> Body {
    let look = Look::STAR;
    Body {
        id,
        look,
        gm: 0.5,
        radius: radius_of(look, 0.5),
        r: Vec3::new(-3.0, -2.1, 1.0),
        v: Vec3::new(1.1, 0.33, -0.33),
    }
}

fn speed() {
    let mut all = system(HORIZONS_DAY);
    println!("untouched: {:.3} ms a year", go(&mut all, 200.0));
    let mut giants = system(HORIZONS_DAY);
    giants.list.retain(|b| b.id < 4);
    println!("only giants: {:.3} ms a year", go(&mut giants, 200.0));
    let mut no_moon = system(HORIZONS_DAY);
    no_moon.list.retain(|b| b.id != World::Moon.id());
    println!("without the Moon: {:.3} ms a year", go(&mut no_moon, 200.0));
    for k in 0..6 {
        let b = star(100 + k);
        let turn = Vec3::new(b.r.y, b.r.x, b.r.z) * (1.0 + k as f64);
        all.list.push(Body {
            r: turn,
            gm: 1e-3,
            ..b
        });
    }
    println!("with six more: {:.3} ms a year", go(&mut all, 100.0));
}

/// Four throws, for whole-system-throws.py: the state at the start and after ten years, in
/// this program's units, each number in full.
fn throws() {
    let row = |when: &str, name: &str, all: &System| {
        println!("{when} {name} sun {:e} 0 0 0 0 0 0", all.sun);
        for b in &all.list {
            let (r, v) = (b.r, b.v);
            println!(
                "{when} {name} {} {:e} {:e} {:e} {:e} {:e} {:e} {:e}",
                b.id, b.gm, r.x, r.y, r.z, v.x, v.y, v.z
            );
        }
    };
    let long = 10.0 * 365.25 / unit_days();
    println!("time {long:e}");
    for name in ["star", "second-sun", "slow-jupiter", "heavy-jupiter"] {
        let mut all = system(HORIZONS_DAY);
        let earth = *all.get(World::Earth.id()).unwrap();
        match name {
            "star" => all.list.push(star(100)),
            "second-sun" => all.list.push(Body {
                gm: 1.0,
                r: earth.r * 1.6,
                v: Vec3::new(-0.4, 0.3, 0.1),
                ..star(100)
            }),
            "slow-jupiter" => all.list[0].v = all.list[0].v * 0.5,
            _ => all.list[0].gm = 1.0,
        }
        row("start", name, &all);
        // Days as in a run, and what is left over.
        let (day, mut left) = (time(DAY), long);
        let mut met = vec![];
        while left > 0.0 {
            met.extend(all.go(left.min(day)));
            left -= day;
        }
        for m in met {
            println!(
                "met {name} {} {:?} at {:e}",
                m.lost.id,
                m.kept.map(|k| k.id),
                m.at
            );
        }
        row("end", name, &all);
    }
}

fn main() {
    let arg = |n| std::env::args().nth(n);
    match arg(1).as_deref() {
        Some("horizons") => horizons(SEEN),
        Some("judged") => horizons(JUDGED),
        Some("throws") => throws(),
        Some("long") => long(arg(2).map_or(1000.0, |x| x.parse().unwrap())),
        _ => speed(),
    }
}
