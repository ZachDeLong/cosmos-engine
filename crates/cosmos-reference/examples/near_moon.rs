//! Exploratory (Tier 2): steps about the moon, for one and several moons, against a
//! reference. Results and commands are in research/notes/near-moon.md. CPU only.
//!
//!   cargo run --release -p cosmos-reference --example near_moon -- OUT HOW[,HOW...] \
//!       SYSTEM[,SYSTEM...] [seeds=401,402] [n=8000] [periods=20,100]
//!
//! SYSTEM is parked, throw, drop or steep with a mass, as in `throw:1e-6`, or one of the
//! names in `several`. HOW is one of:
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
use cosmos_reference::moons::{MAX_MOONS, Moon, Moons};
use cosmos_reference::near::{self, About, Fate, Rows, Tracer};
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
/// a + b s
fn add(a: P, b: P, s: f64) -> P {
    [a[0] + b[0] * s, a[1] + b[1] * s]
}
fn sub(a: P, b: P) -> P {
    add(a, b, -1.0)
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
        _ => {
            let (shape, mass) = name.split_once(':').expect("a system");
            let (a, e) = match shape {
                "parked" => (0.7, 0.0),
                "throw" => (0.7, 0.2),
                "drop" => (1.0 / 1.3, 0.3),
                "steep" => (0.45 / 0.7, 0.3),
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

fn path(name: &str, steps: u64, parts: usize, reach: f64) -> Path {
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

/// Columns of the extrapolation: order 16.
const COLUMNS: usize = 8;
/// The moons relative to the planet, and last the tracer relative to one moon.
type Each = [P; MAX_MOONS + 1];

struct System<'a> {
    moons: &'a [Moon],
    /// The moon the tracer is measured from.
    base: usize,
}

impl System<'_> {
    fn force(&self, y: &Each) -> Each {
        let n = self.moons.len();
        let pull = |d: P, gm: f64| {
            let d2 = dot(d, d);
            let g = gm / (d2 * d2.sqrt());
            [d[0] * g, d[1] * g]
        };
        let mut a = [[0.0; 2]; MAX_MOONS + 1];
        let mut planet = [0.0; 2];
        for i in 0..n {
            planet = add(planet, pull(y[i], self.moons[i].gm), 1.0);
            a[i] = pull(y[i], -1.0);
        }
        for i in 0..n {
            a[i] = sub(a[i], planet);
            for j in 0..n {
                if i != j && self.moons[j].gm > 0.0 {
                    a[i] = add(a[i], pull(sub(y[j], y[i]), self.moons[j].gm), 1.0);
                }
            }
        }
        let (s, q) = (y[MAX_MOONS], y[self.base]);
        let mut t = add(
            pull(s, -self.moons[self.base].gm),
            pull(add(s, q, 1.0), -1.0),
            1.0,
        );
        t = add(t, pull(q, 1.0), 1.0);
        for i in (0..n).filter(|&i| i != self.base && self.moons[i].gm > 0.0) {
            let d = sub(y[i], q);
            t = add(
                t,
                sub(pull(sub(d, s), self.moons[i].gm), pull(d, self.moons[i].gm)),
                1.0,
            );
        }
        a[MAX_MOONS] = t;
        a
    }

    /// Störmer's rule with 1 to [`COLUMNS`] substeps, extrapolated to zero substep.
    fn step(&self, y: &Each, v: &Each, h: f64) -> (Each, Each) {
        let a0 = self.force(y);
        let used: Vec<usize> = (0..self.moons.len()).chain([MAX_MOONS]).collect();
        let mut table = [([[0.0; 2]; MAX_MOONS + 1], [[0.0; 2]; MAX_MOONS + 1]); COLUMNS];
        for j in 0..COLUMNS {
            let n = (j + 1) as f64;
            let s = h / n;
            let (mut x, mut d) = (*y, *v);
            for &i in &used {
                d[i] = add([0.0; 2], add(v[i], a0[i], 0.5 * s), s);
                x[i] = add(x[i], d[i], 1.0);
            }
            for _ in 1..=j {
                let a = self.force(&x);
                for &i in &used {
                    d[i] = add(d[i], a[i], s * s);
                    x[i] = add(x[i], d[i], 1.0);
                }
            }
            let a = self.force(&x);
            for &i in &used {
                d[i] = add([d[i][0] / s, d[i][1] / s], a[i], 0.5 * s);
            }
            table[j] = (x, d);
            // Neville's rule in the square of the substep.
            for l in (0..j).rev() {
                let ratio = (n / (l + 1) as f64).powi(2) - 1.0;
                let (up, old) = (table[l + 1], table[l]);
                for &i in &used {
                    table[l].0[i] = add(up.0[i], sub(up.0[i], old.0[i]), 1.0 / ratio);
                    table[l].1[i] = add(up.1[i], sub(up.1[i], old.1[i]), 1.0 / ratio);
                }
            }
        }
        table[0]
    }

    /// The shortest time scale: to orbit the planet, or to orbit or cross a moon.
    fn scale(&self, y: &Each, v: &Each) -> f64 {
        let q = y[self.base];
        let (s, w) = (y[MAX_MOONS], v[MAX_MOONS]);
        let meet = |d: P, v: P, gm: f64| {
            let d2 = dot(d, d);
            (d2 * d2.sqrt() / gm).min(d2 / dot(v, v))
        };
        let mut t2 = norm(add(s, q, 1.0)).powi(3);
        for (i, m) in self.moons.iter().enumerate().filter(|(_, m)| m.gm > 0.0) {
            t2 = t2.min(norm(y[i]).powi(3));
            let d = add(s, sub(q, y[i]), 1.0);
            t2 = t2.min(meet(d, add(w, sub(v[self.base], v[i]), 1.0), m.gm));
            for (k, o) in self.moons.iter().enumerate().skip(i + 1) {
                if o.gm > 0.0 {
                    t2 = t2.min(meet(sub(y[k], y[i]), sub(v[k], v[i]), m.gm + o.gm));
                }
            }
        }
        t2.sqrt()
    }
}

/// Smallest distance to the origin on the segment a-b, squared.
fn closest2(a: P, b: P) -> f64 {
    let e = sub(b, a);
    let s = (-dot(a, e) / dot(e, e).max(1e-300)).clamp(0.0, 1.0);
    let c = add(a, e, s);
    dot(c, c)
}

fn reference((mut r, mut v): (P, P), path: &Path, outs: &[u64], share: f64) -> Vec<Out> {
    let dt = engine_dt();
    let mut rows = vec![];
    let mut near = f64::INFINITY;
    for k in 0..outs[outs.len() - 1] as usize {
        // The moons start each step where the engine's mover has them.
        let moons = &path.at[k];
        let marks = &path.rows.rows[k * path.rows.parts * path.rows.count..];
        let (mut y, mut u): (Each, Each) = Default::default();
        for (i, m) in moons.iter().enumerate() {
            (y[i], u[i]) = (flat(m.r), flat(m.v));
        }
        let mut sys = System { moons, base: 0 };
        (y[MAX_MOONS], u[MAX_MOONS]) = (sub(r, y[0]), sub(v, u[0]));
        let mut now = 0.0;
        while now < dt {
            // Measure from the moon that pulls hardest.
            let (q, uq) = (y[sys.base], u[sys.base]);
            let to = |i: usize| add(y[MAX_MOONS], sub(q, y[i]), 1.0);
            let force = |i: usize| moons[i].gm / dot(to(i), to(i));
            let best = (0..moons.len()).max_by(|&a, &b| force(a).total_cmp(&force(b)));
            let best = best.expect("a moon");
            if best != sys.base {
                y[MAX_MOONS] = to(best);
                u[MAX_MOONS] = add(u[MAX_MOONS], sub(uq, u[best]), 1.0);
                sys.base = best;
            }
            let mut h = share * sys.scale(&y, &u);
            let last = now + h >= dt;
            if last {
                h = dt - now;
            }
            let (y1, u1) = sys.step(&y, &u, h);
            for i in (0..moons.len()).filter(|&i| moons[i].gm > 0.0) {
                let from = add(y[MAX_MOONS], sub(y[sys.base], y[i]), 1.0);
                let to = add(y1[MAX_MOONS], sub(y1[sys.base], y1[i]), 1.0);
                near = near.min(closest2(from, to) * marks[i].mark as f64);
            }
            (y, u) = (y1, u1);
            now = if last { dt } else { now + h };
        }
        r = add(y[MAX_MOONS], y[sys.base], 1.0);
        v = add(u[MAX_MOONS], u[sys.base], 1.0);
        if outs.contains(&(k as u64 + 1)) {
            rows.push(out(&path.at[k + 1], r, v, !r[0].is_finite(), near, 0.0));
        }
    }
    rows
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
            let parts = if parts == 0 {
                near::parts(&several(system), 1.0)
            } else {
                parts
            };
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
