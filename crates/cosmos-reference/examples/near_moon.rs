//! Exploratory (Tier 2): steps about the moon, for one and several moons, against a
//! reference. Results and commands are in research/notes/near-moon.md. CPU only.
//!
//!   cargo run --release -p cosmos-reference --example near_moon -- OUT HOW[,HOW...] \
//!       SYSTEM[,SYSTEM...] [seeds=401,402] [n=8000] [periods=20,100]
//!
//! SYSTEM is parked, throw, drop, steep or pushed with a mass, as in `throw:1e-6`, or one
//! of the names in `several`. HOW is one of:
//!
//!   engine      the engine as it is, in f32
//!   single-R-P  steps about a moon within R hundredths of a Hill radius, in P parts, in f32;
//!               P = 0: as many as `near::parts` says
//!   double-R-P  the same, with the orbit about the moon worked out in f64
//!   ref-S       the reference: extrapolation, with steps of S% of the local time scale
//!
//! Each run writes OUT/SYSTEM_HOW.bin: numbers of times, seeds and tracers, the times, and
//! for each of these the f64 x, y, orbit size, lost, (closest / marking distance)² and
//! parts of steps about a moon. near-moon.py reads them.

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN, TAU};
use cosmos_reference::fine;
use cosmos_reference::moons::{Moon, Moons};
use cosmos_reference::near::{About, Fate, Rows, Tracer};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

const THREADS: usize = 8;

type P = [f64; 2];

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn flat(v: Vec3) -> P {
    [v.x, v.y]
}

// ------------------------------------------------------------------ set-up

/// The engine's step: a sixteenth of an orbit at the ring's inner edge.
fn engine_dt() -> f64 {
    TAU * RING_R_MIN.powf(1.5) / 16.0
}

/// A moon let go at its farthest point, at `turn` turns.
fn moon(id: u32, gm: f64, a: f64, e: f64, turn: f64) -> Moon {
    let (s, c) = (turn * TAU).sin_cos();
    let far = a * (1.0 + e);
    let mut m = Moon::circular(id, gm, Vec3::new(far * c, far * s, 0.0), 1.0);
    m.v = m.v * (1.0 - e).sqrt();
    m
}

fn spaced(n: u32, gm: f64, first: f64, gap: f64) -> Vec<Moon> {
    let one = |k: u32| moon(k, gm, first + gap * k as f64, 0.0, 0.31 * k as f64);
    (0..n).map(one).collect()
}

fn several(name: &str) -> Vec<Moon> {
    match name {
        "two" => spaced(2, 1e-5, 0.64, 0.12),
        "four" => spaced(4, 1e-5, 0.58, 0.08),
        "eight" => spaced(8, 1e-6, 0.45, 0.07),
        "sharing" => vec![
            moon(0, 1e-5, 0.7, 0.0, 0.0),
            moon(1, 3e-6, 0.7035, 0.0, 0.5),
        ],
        // Their discs, 0.022 each, pass just outside touching.
        "passing" => vec![moon(0, 1e-5, 0.68, 0.0, 0.0), moon(1, 1e-5, 0.73, 0.0, 0.1)],
        "merging" => vec![moon(0, 1e-5, 0.7, 0.0, 0.0), moon(1, 1e-5, 0.735, 0.0, 0.1)],
        // Two about to hit at step 46.
        "thrown" => vec![
            moon(0, 1e-5, 1.0, 0.0, 0.2),
            moon(1, 1e-5, 0.7, 0.0, 0.7),
            moon(2, 1e-5, 0.8, 0.25, 0.0),
        ],
        // One crosses the other's orbit twice on every turn.
        "crossing" => vec![moon(0, 1e-5, 0.7, 0.0, 0.45), moon(1, 1e-5, 0.8, 0.25, 0.0)],
        "heavy" => vec![moon(0, 1e-4, 0.62, 0.0, 0.0), moon(1, 1e-4, 0.8, 0.0, 0.4)],
        // The second meets far out what the first scatters.
        "steep-and-pushed" => vec![
            moon(0, 3e-4, 0.45 / 0.7, 0.3, 0.0),
            moon(1, 3e-4, 1.1 / 0.7, 0.3, 0.5),
        ],
        _ => {
            let (shape, mass) = name.split_once(':').expect("a system");
            let (a, e) = match shape {
                "parked" => (0.7, 0.0),
                "throw" => (0.7, 0.2),
                "drop" => (1.0 / 1.3, 0.3),
                "steep" => (0.45 / 0.7, 0.3),
                // As far out as a player can push one (ADR-053).
                "pushed" => (1.1 / 0.7, 0.3),
                _ => panic!("unknown setup {shape}"),
            };
            vec![moon(0, mass.parse().expect("a mass"), a, e, 0.0)]
        }
    }
}

/// The moons at every step, and what the engine is given of them.
struct Path {
    at: Vec<Vec<Moon>>,
    rows: Rows,
}

fn path(name: &str, steps: u64, parts: Option<usize>, reach: f64) -> Path {
    let start = Moons::new(1.0, engine_dt(), several(name));
    let mut m = start.clone();
    let mut nearest = f64::INFINITY;
    let mut at = vec![m.list.clone()];
    for _ in 0..steps {
        m.step();
        // An ended moon keeps its slot, without mass.
        let mut now = at[at.len() - 1].clone();
        for s in &mut now {
            match m.get(s.id) {
                Some(m) => *s = *m,
                None => s.gm = 0.0,
            }
        }
        at.push(now);
        for (i, a) in m.list.iter().enumerate() {
            for b in &m.list[i + 1..] {
                nearest = nearest.min((a.r - b.r).norm());
            }
        }
    }
    if start.list.len() > 1 {
        println!("{name}: moons no nearer than {nearest:.4}");
    }
    let say = |k, e| println!("{name}: step {k}: {e:?}");
    let rows = Rows::follow(&mut start.clone(), 0, steps, parts, reach, say);
    Path { at, rows }
}

/// Circular orbits spread evenly over the ring, as in `ring_fixture`.
fn ring(n: usize, seed: u64) -> Vec<(P, P)> {
    let mut g = Rng::new(seed);
    let (lo, hi) = (RING_R_MIN * RING_R_MIN, RING_R_MAX * RING_R_MAX);
    (0..n)
        .map(|_| {
            let r = (lo + (hi - lo) * g.uniform()).sqrt();
            let (s, c) = (TAU * g.uniform()).sin_cos();
            let v = 1.0 / r.sqrt();
            ([r * c, r * s], [-v * s, v * c])
        })
        .collect()
}

/// What is written for one tracer at one time.
type Out = [f64; 6];

fn out(moons: &[Moon], r: P, v: P, dropped: bool, near: f64, about: f64) -> Out {
    let energy = 0.5 * dot(v, v) - 1.0 / norm(r);
    let away = moons.iter().filter(|m| m.gm > 0.0).all(|m| {
        let q = flat(m.r);
        norm(sub(r, q)) > (m.gm / 3.0).cbrt() * norm(q)
    });
    let lost = dropped || (energy >= 0.0 && away);
    let size = if energy < 0.0 { -0.5 / energy } else { 99.0 };
    [r[0], r[1], size, lost as u32 as f64, near, about]
}

/// Do `f` for every tracer in several threads: a row of outputs each, in order.
fn parallel(start: &[(P, P)], f: impl Fn(P, P) -> Vec<Out> + Sync) -> Vec<Vec<Out>> {
    let next = AtomicUsize::new(0);
    let chunks: Vec<_> = start.chunks(64).collect();
    let mut parts: Vec<(usize, Vec<Vec<Out>>)> = std::thread::scope(|s| {
        let work = || {
            let mut out = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = chunks.get(i) else { return out };
                out.push((i, c.iter().map(|&(r, v)| f(r, v)).collect()));
            }
        };
        let hands: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        let join = |h: std::thread::ScopedJoinHandle<'_, _>| h.join().expect("worker");
        hands.into_iter().flat_map(join).collect()
    });
    parts.sort_by_key(|p| p.0);
    parts.into_iter().flat_map(|p| p.1).collect()
}

// --------------------------------------------------------------- the engine

/// Parts of steps about a moon, Newton steps in them, and solvers that failed.
static WORK: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn engine(start: P, path: &Path, outs: &[u64], how: About) -> Vec<Out> {
    let dt = engine_dt();
    let mut t = Tracer::circular(start, dt);
    let mut last = 0;
    let rows = outs.iter().map(|&k| {
        t.advance(&path.rows, last, k, dt, how);
        last = k;
        let ((r, v), gone) = (t.state(k), t.fate != Fate::In);
        let near = t.near as f64;
        out(&path.at[k as usize], r, v, gone, near, t.about as f64)
    });
    let rows = rows.collect();
    WORK[0].fetch_add(t.about as u64, Ordering::Relaxed);
    WORK[1].fetch_add(t.solves as u64, Ordering::Relaxed);
    WORK[2].fetch_add((t.fate == Fate::Failed) as u64, Ordering::Relaxed);
    rows
}

// ------------------------------------------------------------ the reference

fn reference(start: (P, P), path: &Path, outs: &[u64], share: f64) -> Vec<Out> {
    let all = fine::follow(start, &path.at, outs, share, engine_dt());
    let one = |(s, &k): (fine::State, &u64)| {
        let moons = &path.at[k as usize];
        out(moons, s.r, s.v, !s.r[0].is_finite(), s.near, 0.0)
    };
    all.into_iter().zip(outs).map(one).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, hows, systems, more @ ..] = &args[..] else {
        panic!("OUT HOW[,HOW...] SYSTEM[,SYSTEM...] [key=value ...]");
    };
    let list = |key: &str, default: &str| -> Vec<f64> {
        let given = more.iter().find_map(|a| a.strip_prefix(&format!("{key}=")));
        let words = given.unwrap_or(default).split(',');
        words.map(|w| w.parse().expect("a number")).collect()
    };
    let n = list("n", "8000")[0] as usize;
    let seeds = list("seeds", "401,402,403,404,405");
    let periods = list("periods", "20,100");
    let steps = |p: &f64| (p * TAU / engine_dt()).round() as u64;
    let outs: Vec<u64> = periods.iter().map(steps).collect();
    let start: Vec<(P, P)> = seeds.iter().flat_map(|s| ring(n, *s as u64)).collect();
    std::fs::create_dir_all(dir).expect("output folder");
    for system in systems.split(',') {
        for how in hows.split(',') {
            let mut words = how.split('-');
            let name = words.next().expect("a method");
            let v: Vec<f64> = words.map(|x| x.parse().expect("a number")).collect();
            let (reach, parts) = match v[..] {
                [r, p] => (r / 100.0, p as usize),
                _ => (1.0, 1),
            };
            let share = v.first().map_or(1.0, |x| x / 100.0);
            let parts = (parts > 0).then_some(parts);
            let path = path(system, outs[outs.len() - 1], parts, reach);
            let clock = Instant::now();
            let rows = parallel(&start, |r, v| match name {
                "engine" => engine(r, &path, &outs, About::Off),
                "single" => engine(r, &path, &outs, About::Single),
                "double" => engine(r, &path, &outs, About::Double),
                "ref" => reference((r, v), &path, &outs, share),
                _ => panic!("unknown method {how}"),
            });
            let mut bytes = vec![];
            let head = [outs.len(), seeds.len(), n].map(|x| x as f64);
            for x in head.iter().chain(&periods) {
                bytes.extend(x.to_le_bytes());
            }
            for o in 0..outs.len() {
                for t in &rows {
                    bytes.extend(t[o].iter().flat_map(|x| x.to_le_bytes()));
                }
            }
            let file = format!("{dir}/{}_{how}.bin", system.replace(':', "@"));
            std::fs::write(&file, bytes).expect("write");
            let [parts, solves, failed] = WORK.each_ref().map(|x| x.swap(0, Ordering::Relaxed));
            println!(
                "{file} {:.1} s, {parts} parts about a moon, {:.2} Newton steps each, {failed} failed",
                clock.elapsed().as_secs_f64(),
                solves as f64 / parts.max(1) as f64
            );
        }
    }
}
