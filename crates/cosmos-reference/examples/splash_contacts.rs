//! Splashed ice that hits the ring, on orbits and with the moon's gravity
//! (research/notes/splash-contacts.md).
//!
//! ```text
//! splash_contacts limit [PER]       a tiny moon without mass: straight flow, as in
//!                                   the first trial (splash-contacts.py)
//! splash_contacts throw [PER]       a real throw, from outside the ring
//! splash_contacts settings [PER]    cells, steps, seeds, thickness, and rounds
//! splash_contacts fewer             as many particles as the ring has from 1 to
//!                                   50 million, with cells for each
//! splash_contacts picture DEPTH FILE [PER] [GM]   the particles around the moon
//! ```
//!
//! PER: ring particles in a square as wide as the disc's radius, 6000 if not
//! given. At 50 million there are 18,300, at 1 million 370. THREADS in the
//! environment: how many to use, 4 if not given. The results are the same.

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN};
use cosmos_reference::contacts::{CELL, KNOCKED, MET, Near, Rule, SPLASHED, hands};
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Moon, disc_radius};
use std::f64::consts::TAU;
use std::io::Write;

#[derive(Clone, Copy)]
struct Case {
    gm: f64,
    /// The disc's radius.
    radius: f64,
    /// Ring particles in a square of that width.
    per: f64,
    /// Set down in the middle of the ring with a cleared lane behind it, as in
    /// the trial, or coming in from outside.
    within: bool,
    /// How long, in disc radii that the ring flows past at first.
    long: f64,
    /// Short steps for each cell that it flows past.
    parts: f64,
    seed: u64,
    rule: Option<Rule>,
}

impl Case {
    fn new(rule: Option<Rule>, per: f64) -> Self {
        Self {
            gm: 1e-5,
            radius: disc_radius(1e-5),
            per,
            within: false,
            long: 12.0,
            parts: 1.0 / 0.6,
            seed: 3,
            rule,
        }
    }
}

fn ring_speed(r: Vec3) -> Vec3 {
    let s = r.norm().powf(-1.5);
    Vec3::new(-r.y * s, r.x * s, 0.0)
}

/// A throw inwards from 0.95, at the moment it comes to `to` on its way in.
fn thrown(gm: f64, to: f64) -> Moon {
    let mut m = Moon::circular(0, gm, Vec3::new(0.95, 0.0, 0.0), 1.0);
    m.v += Vec3::new(-0.28, 0.0, 0.0);
    while m.r.norm() > to {
        (m.r, m.v, _) = kepler_drift(1.0 + gm, m.r, m.v, 1e-4).expect("bound");
    }
    m
}

/// The moon and every ring particle that would come near it by the end.
fn set_up(c: &Case) -> (Near, f64) {
    let moon = match c.within {
        true => thrown(c.gm, 0.8),
        false => thrown(c.gm, RING_R_MAX + 1.3 * c.radius),
    };
    let flow = ring_speed(moon.r) - moon.v;
    let unit = c.radius / flow.norm();
    let cell = c.rule.map_or(0.05, |r| r.cell);
    let dt = cell * unit / c.parts;
    let end = c.long * unit;
    // As far as anything flies that still counts.
    let half = 6.0 * c.radius;
    let edge = half + c.radius;
    let times: Vec<f64> = (0..=(c.long * 4.0) as usize)
        .map(|k| k as f64 * 0.25 * unit)
        .collect();
    let path: Vec<Vec3> = times
        .iter()
        .map(|t| match *t {
            0.0 => moon.r,
            t => {
                kepler_drift(1.0 + c.gm, moon.r, moon.v, t)
                    .expect("bound")
                    .0
            }
        })
        .collect();
    let wrap = |a: f64| a - TAU * (a / TAU).round();
    let turn = |r: Vec3| r.y.atan2(r.x);
    let (near, far) = path.iter().fold((9.0f64, 0.0f64), |(a, b), p| {
        (a.min(p.norm()), b.max(p.norm()))
    });
    let (r0, r1) = (
        (near - 1.5 * edge).max(RING_R_MIN),
        (far + 1.5 * edge).min(RING_R_MAX),
    );
    // Where a particle at these distances has to start to meet the path.
    let (mut a0, mut a1) = (9.0f64, -9.0f64);
    for k in 0..=20 {
        let r = r0 + (r1 - r0) * k as f64 / 20.0;
        for (t, p) in times.iter().zip(&path) {
            let a = wrap(turn(*p) - r.powf(-1.5) * t);
            let w = 1.5 * edge / r;
            (a0, a1) = (a0.min(a - w), a1.max(a + w));
        }
    }
    let area = 0.5 * (a1 - a0).min(TAU) * (r1 * r1 - r0 * r0);
    let per_area = c.per / (c.radius * c.radius);
    let mut rng = Rng::new(c.seed);
    let (mut r, mut v) = (Vec::new(), Vec::new());
    let ahead = flow / flow.norm();
    for _ in 0..(per_area * area) as u64 {
        let d = (r0 * r0 + (r1 * r1 - r0 * r0) * rng.uniform()).sqrt();
        let a = a0 + (a1 - a0).min(TAU) * rng.uniform();
        let rate = d.powf(-1.5);
        let comes = times.iter().zip(&path).any(|(t, p)| {
            let apart = wrap(a + rate * t - turn(*p)) * d;
            (d - p.norm()).abs() < 1.2 * edge && apart.abs() < 1.2 * edge
        });
        let at = Vec3::new(d * a.cos(), d * a.sin(), 0.0);
        let to = at - moon.r;
        let along = to.dot(ahead);
        let aside = (to - ahead * along).norm();
        // The trial's flow began five radii upstream.
        let wake = c.within
            && (to.norm() < c.radius || along > 0.0 && aside < c.radius || along < -5.0 * c.radius);
        if comes && !wake {
            r.push(at);
            v.push(ring_speed(at));
        }
    }
    let mut new = Near::new(moon, c.radius, r, v, per_area, c.rule, half, dt);
    new.circles = true;
    if let Some(n) = std::env::var("THREADS").ok().and_then(|n| n.parse().ok()) {
        new.threads = n;
    }
    (new, end)
}

struct Found {
    /// Particles in all, splashed, and of those the share that hit the ring.
    all: usize,
    splashed: usize,
    again: f64,
    /// Knocked on for each that splashed: those that move noticeably, and all.
    knocked: [f64; 2],
    /// Heights in disc radii that half and nine tenths of what moves are below.
    height: [f64; 2],
    /// The same of what splashed or was knocked on, however little.
    height_all: [f64; 2],
    /// Those on orbits of a size outside 0.5 to 0.9, for each that splashed.
    far: f64,
}

fn measure(s: &Near, flow: f64) -> Found {
    let (mut splashed, mut met, mut some, mut any, mut far) = (0, 0, 0, 0, 0);
    let (mut z, mut all) = (Vec::new(), Vec::new());
    for ((r, v), t) in s.r.iter().zip(&s.v).zip(&s.touched) {
        let hit = t & SPLASHED != 0;
        // As in the trial: more than a twentieth of the flow's speed.
        let moves = (*v - ring_speed(*r)).norm() > 0.05 * flow;
        let size = 1.0 / (2.0 / r.norm() - v.norm2());
        far += !(0.5..0.9).contains(&size) as usize;
        splashed += hit as usize;
        met += (t & MET != 0) as usize;
        let knocked = !hit && t & KNOCKED != 0;
        any += knocked as usize;
        some += (knocked && moves) as usize;
        if hit || knocked && moves {
            z.push(r.z.abs() / s.radius);
        }
        if hit || knocked {
            all.push(r.z.abs() / s.radius);
        }
    }
    let parts = |z: &mut Vec<f64>| {
        z.sort_unstable_by(f64::total_cmp);
        [0.5, 0.9].map(|p| z.get((z.len() as f64 * p) as usize).copied().unwrap_or(0.0))
    };
    let each = |n: usize| n as f64 / splashed.max(1) as f64;
    Found {
        all: s.r.len(),
        splashed,
        again: each(met),
        knocked: [each(some), each(any)],
        height: parts(&mut z),
        height_all: parts(&mut all),
        far: each(far),
    }
}

fn run(c: &Case) -> (Near, f64) {
    let (mut s, end) = set_up(c);
    let flow = (ring_speed(s.moon.r) - s.moon.v).norm();
    for _ in 0..(end / s.dt) as u64 {
        s.step();
    }
    (s, flow)
}

fn say(name: &str, c: &Case) {
    let began = std::time::Instant::now();
    let (s, flow) = run(c);
    let f = measure(&s, flow);
    println!(
        "{name}: {} particles, {} steps, splashed {}, hit the ring {:.1}%, knocked on {:.2} each ({:.2} with the slowest), height {:.3} and {:.3} ({:.3} and {:.3}), far {:.3}, {} meetings, likeliest {:.2} ({} over 1), failures {} [{:.0} s]",
        f.all,
        s.step,
        f.splashed,
        100.0 * f.again,
        f.knocked[0],
        f.knocked[1],
        f.height[0],
        f.height[1],
        f.height_all[0],
        f.height_all[1],
        f.far,
        s.count.meetings,
        s.count.likeliest,
        s.count.sure,
        s.count.failures,
        began.elapsed().as_secs_f64()
    );
    std::io::stdout().flush().expect("say it");
}

const DEPTHS: [f64; 3] = [0.1, 0.5, 1.5];
/// How far the ring flows past in a short step, in disc radii: for the
/// reference, and as far as the large ring's kernel may go.
const STEP: f64 = 0.03;
const QUICK: f64 = 0.1;

/// The trial's setting: five radii of flow past a moon in the middle.
fn like_trial(rule: Option<Rule>, per: f64) -> Case {
    Case {
        within: true,
        long: 5.0,
        ..Case::new(rule, per)
    }
}

/// The rule of splash-contacts.py: one round of pairing, and cells that the moon
/// covers in part taken as free.
fn first_trial(depth: f64) -> Rule {
    Rule {
        rounds: 1,
        whole: true,
        ..Rule::new(depth)
    }
}

fn limit(per: f64) {
    for depth in [None, Some(0.1), Some(0.5), Some(1.5)] {
        for smaller in [100.0, 1.0] {
            for gm in [0.0, 1e-5] {
                let c = Case {
                    radius: disc_radius(1e-5) / smaller,
                    gm,
                    ..like_trial(depth.map(first_trial), per)
                };
                if smaller > 1.0 && gm > 0.0 {
                    continue;
                }
                let depth = depth.unwrap_or(0.0);
                say(&format!("depth {depth}, disc / {smaller}, mass {gm:e}"), &c);
            }
        }
    }
}

fn throw(per: f64) {
    for depth in [None, Some(0.1), Some(0.5), Some(1.5)] {
        for gm in [1e-5, 3e-4] {
            let c = Case {
                gm,
                radius: disc_radius(gm.max(1e-5)),
                ..Case::new(depth.map(Rule::new), per)
            };
            let depth = depth.unwrap_or(0.0);
            say(&format!("throw, depth {depth}, mass {gm:e}"), &c);
        }
    }
}

/// The trial's setting without the moon's pull, which makes no difference here
/// and takes much longer.
fn calm(rule: Rule, per: f64, step: f64) -> Case {
    Case {
        gm: 0.0,
        parts: rule.cell / step,
        ..like_trial(Some(rule), per)
    }
}

fn fewer() {
    for depth in DEPTHS {
        for per in [18300.0, 3700.0, 370.0] {
            let dealt = hands(per * CELL * CELL);
            for (step, hands) in [(STEP, 1), (QUICK, 1), (STEP, dealt), (QUICK, dealt)] {
                let rule = Rule {
                    hands,
                    ..Rule::new(depth)
                };
                say(
                    &format!("depth {depth}, {per} per square, steps of {step}, {hands} hands"),
                    &calm(rule, per, step),
                );
            }
        }
    }
}

fn settings(per: f64) {
    for depth in [0.03, 0.05, 0.07] {
        say(
            &format!("depth {depth}"),
            &calm(Rule::new(depth), per, STEP),
        );
    }
    for depth in DEPTHS {
        let rule = Rule::new(depth);
        let one = |what: &str, rule: Rule, step: f64| {
            say(&format!("depth {depth}, {what}"), &calm(rule, per, step));
        };
        one("usual", rule, STEP);
        let c = calm(rule, per, STEP);
        say(&format!("depth {depth}, seed 4"), &Case { seed: 4, ..c });
        one("steps half as long", rule, 0.5 * STEP);
        for step in [0.05, 0.1, 0.2, 0.4] {
            one(&format!("steps of {step}"), rule, step);
        }
        one("8 rounds", Rule { rounds: 8, ..rule }, STEP);
        one("8 rounds, steps of 0.1", Rule { rounds: 8, ..rule }, QUICK);
        one("1 round", Rule { rounds: 1, ..rule }, STEP);
        for cell in [0.025, 0.1, 0.2] {
            one(&format!("cells of {cell}"), Rule { cell, ..rule }, STEP);
        }
        for layer in [0.02, 0.08] {
            one(&format!("layer of {layer}"), Rule { layer, ..rule }, STEP);
        }
        for keep in [0.1, 0.6] {
            one(
                &format!("{keep} of the speed kept"),
                Rule { keep, ..rule },
                STEP,
            );
        }
        one("as in the first trial", first_trial(depth), STEP);
    }
}

/// Every particle near the moon: where it is, seen from there in disc radii with
/// the ring flowing along x, and what has happened to it. Four f32 each.
fn picture(depth: f64, file: &str, per: f64, gm: f64) {
    let c = Case {
        gm,
        radius: disc_radius(gm.max(1e-5)),
        ..like_trial((depth > 0.0).then(|| Rule::new(depth)), per)
    };
    let (s, _) = run(&c);
    let ahead = ring_speed(s.moon.r) - s.moon.v;
    let x = ahead / ahead.norm();
    let y = Vec3::new(-x.y, x.x, 0.0);
    let mut out = Vec::new();
    for (r, t) in s.r.iter().zip(&s.touched) {
        let d = (*r - s.moon.r) / s.radius;
        for a in [d.dot(x), d.dot(y), d.z, *t as f64] {
            out.extend((a as f32).to_le_bytes());
        }
    }
    std::fs::write(file, out).expect("write the picture's data");
    let f = measure(&s, ahead.norm());
    println!(
        "{file}: {} splashed, {:.0}% hit the ring",
        f.splashed,
        100.0 * f.again
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |k: usize, or: f64| args.get(k).map_or(or, |a| a.parse().expect("a number"));
    match args.first().map(String::as_str) {
        Some("limit") => limit(number(1, 6000.0)),
        Some("throw") => throw(number(1, 6000.0)),
        Some("fewer") => fewer(),
        Some("settings") => settings(number(1, 6000.0)),
        Some("picture") => picture(number(1, 0.1), &args[2], number(3, 6000.0), number(4, 1e-5)),
        _ => panic!("splash_contacts limit|throw|settings|fewer|picture"),
    }
}
