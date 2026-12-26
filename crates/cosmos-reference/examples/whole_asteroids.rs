//! How far asteroids of an untouched run are from where f64 has them (limit W7 of the
//! note whole-system.md): with all planets as bodies, and as it was before with the four
//! giants alone. And what it does to them that small planets do not pull.
//!
//! The limit was judged with the first of the lines. The two after it were added when that
//! had been missed: its reference lets the small planets pull at the Sun and not at the
//! asteroids, which is neither what happens nor what the kernel does.
//!
//! `cargo run --release -p cosmos-reference --example whole_asteroids -- 100`

use cosmos_core::Vec3;
use cosmos_core::belt_run::{DAY, Start};
use cosmos_reference::belt::{AU, Asteroid, moment};
use cosmos_reference::belt_run::{block, heavies};
use cosmos_reference::planets::{HORIZONS_DAY, UNIT_KM, start_on, unit_days, whole_on};
use cosmos_reference::system::System;
use cosmos_reference::whole::{PULLS, SUN_RADIUS, time};

const MANY: u64 = 1500;
/// Steps of the reference in a day.
const PARTS: u64 = 4;

/// The Sun's own motion, and who pulls where.
struct Then {
    sun: Vec3,
    pulls: Vec<(f64, Vec3)>,
}

/// Who is lighter does not pull at asteroids, and at the Sun.
#[derive(Clone, Copy)]
struct Least {
    asteroids: f64,
    sun: f64,
}

const LIMIT: Least = Least {
    asteroids: PULLS,
    sun: 0.0,
};
const NEITHER: Least = Least {
    asteroids: PULLS,
    sun: PULLS,
};
const ALL: Least = Least {
    asteroids: 0.0,
    sun: 0.0,
};

fn then(all: &System, least: Least) -> Then {
    let one = |r: Vec3| r * (1.0 / (r.norm2() * r.norm()));
    let sum = |a: Vec3, b: Vec3| a + b;
    let sun = all.list.iter().filter(|b| b.gm >= least.sun);
    let sun = sun.map(|b| one(b.r) * b.gm);
    let pulls = all.list.iter().filter(|b| b.gm >= least.asteroids);
    Then {
        sun: sun.fold(Vec3::ZERO, sum),
        pulls: pulls.map(|b| (b.gm, b.r)).collect(),
    }
}

fn pull(t: &Then, r: Vec3) -> Vec3 {
    let one = |r: Vec3| r * (1.0 / (r.norm2() * r.norm()));
    let by = t.pulls.iter().map(|(gm, p)| one(*p - r) * *gm);
    by.fold(-one(r) - t.sun, |a, b| a + b)
}

/// All after so many days, with the classical step of the fourth order.
fn reference(start: &System, all: &[(Vec3, Vec3)], days: u64, least: Least) -> Vec<Vec3> {
    let h = time(DAY) / PARTS as f64;
    let mut way = start.clone();
    let mut times = vec![then(&way, least)];
    let mut now = all.to_vec();
    for _ in 0..days {
        times.drain(..times.len() - 1);
        for _ in 0..2 * PARTS {
            way.go(0.5 * h);
            times.push(then(&way, least));
        }
        let part = now.len().div_ceil(3);
        std::thread::scope(|s| {
            for some in now.chunks_mut(part) {
                let times = &times;
                s.spawn(move || {
                    for (r, v) in some {
                        for t in times.windows(3).step_by(2) {
                            let a = pull(&t[0], *r);
                            let (r2, v2) = (*r + *v * (0.5 * h), *v + a * (0.5 * h));
                            let b = pull(&t[1], r2);
                            let (r3, v3) = (*r + v2 * (0.5 * h), *v + b * (0.5 * h));
                            let c = pull(&t[1], r3);
                            let (r4, v4) = (*r + v3 * h, *v + c * h);
                            let e = pull(&t[2], r4);
                            *r += (*v + (v2 + v3) * 2.0 + v4) * (h / 6.0);
                            *v += (a + (b + c) * 2.0 + e) * (h / 6.0);
                        }
                    }
                });
            }
        });
    }
    now.iter().map(|x| x.0).collect()
}

fn say(what: &str, a: &[Vec3], b: &[Vec3]) {
    let mut off: Vec<f64> = a.iter().zip(b).map(|(a, b)| (*a - *b).norm()).collect();
    off.sort_by(f64::total_cmp);
    let at = |p: f64| off[(p * (off.len() - 1) as f64) as usize] * UNIT_KM;
    println!(
        "{what}: half {:.0} km, 90% {:.0}, 99% {:.0}, most {:.0}",
        at(0.5),
        at(0.9),
        at(0.99),
        at(1.0)
    );
}

/// Where the kernel's twin and the reference have them.
fn run(start: &Start, years: f64) {
    let mut h = heavies(start);
    let mut all: Vec<Asteroid> = block(start, 0);
    let (now, mut before) = moment::<f64>(h.sun(), h.dt(), &h.moons.list, h.dt());
    let first: Vec<_> = all.iter().map(|a| a.state(before, &now)).collect();
    let begin = System::new(1.0, SUN_RADIUS, start.bodies.clone());
    let end = (years * 365.25 / unit_days() / time(DAY)) as u64 * DAY;
    let mut pushes = 0;
    while h.tick < end {
        let (sun, dt) = (h.sun(), h.dt());
        let (now, was) = moment::<f32>(sun, dt, &h.moons.list, before);
        let done = h.step_in_place();
        let (next, last) = moment::<f32>(sun, h.dt(), &done.there, dt);
        all.iter_mut().for_each(|a| a.step(was as f32, &now, &next));
        before = dt;
        if let Some(t) = done.turn {
            for a in &mut all {
                a.settle(last as f32, &next, &t.slots);
                a.push::<f32>(&t.push);
            }
            before = h.dt();
            pushes += 1;
        }
    }
    let (now, before) = moment::<f64>(h.sun(), h.dt(), &h.moons.list, before);
    let mine: Vec<Vec3> = all.iter().map(|a| a.state(before, &now).0).collect();
    let days = h.tick / DAY;
    println!(
        "{} bodies, {:.1} years, {pushes} pushes, {} asteroids",
        start.bodies.len(),
        days as f64 * time(DAY) * unit_days() / 365.25,
        all.len()
    );
    let exact = reference(&begin, &first, days, LIMIT);
    say("the kernel against f64", &mine, &exact);
    let same = reference(&begin, &first, days, NEITHER);
    say("against f64 without small planets", &mine, &same);
    // The same asteroids, and all planets, also where the run knows only four.
    let whole = System::new(1.0, SUN_RADIUS, whole_on(7, MANY, HORIZONS_DAY).bodies);
    let full = reference(&whole, &first, days, ALL);
    say("against f64 with all planets", &mine, &full);
    let near = first.iter().filter(|x| x.0.norm() * AU < 2.0).count();
    println!("({near} of them began within 2 au)");
}

fn main() {
    let years = std::env::args()
        .nth(1)
        .map_or(100.0, |x| x.parse().unwrap());
    run(&start_on(7, MANY, HORIZONS_DAY), years);
    run(&whole_on(7, MANY, HORIZONS_DAY), years);
}
