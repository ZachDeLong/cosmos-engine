//! Exploration (Tier 2) for ADR-040: several moons on the CPU in f64. See
//! `research/notes/several-moons.md`.
//!
//! ```text
//! cargo run --release -p cosmos-reference --example several_moons -- moons OUT
//! cargo run --release -p cosmos-reference --example several_moons -- tracers OUT
//! cargo run --release -p cosmos-reference --example several_moons -- presets OUT
//! ```
//!
//! `moons` and `tracers` also write what `several-moons.py` compares with
//! REBOUND: little-endian f64 rows.

use cosmos_core::replay::Header;
use cosmos_core::state::{Massive, Tracers};
use cosmos_core::{BodyId, State, Vec3};
use cosmos_reference::Rk4;
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Ended, Moon, MoonTracers, Moons};
use std::path::Path;
use std::time::Instant;

const TAU: f64 = std::f64::consts::TAU;
/// Reference RK4 steps per tracer step, as in the moon-throw note.
const SUB: u32 = 64;

type Named = (&'static str, Vec<Moon>);

/// A moon let go at its nearest point, at `turn` turns.
fn moon(id: u32, gm: f64, a: f64, e: f64, turn: f64) -> Moon {
    let (s, c) = (turn * TAU).sin_cos();
    let near = a * (1.0 - e);
    let mut m = Moon::circular(id, gm, Vec3::new(near * c, near * s, 0.0), 1.0);
    m.v = m.v * (1.0 + e).sqrt();
    m
}

fn dt() -> f64 {
    Header::ring(1, 1).expect("the standard ring").dt
}

fn steps(periods: f64) -> u64 {
    (periods * TAU / (1.0f64 + 1e-5).sqrt() / dt()).round() as u64
}

fn write(dir: &Path, name: &str, v: &[f64]) {
    std::fs::create_dir_all(dir).expect("output directory");
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(dir.join(format!("{name}.f64")), bytes).expect("write");
}

fn row(m: &Moon) -> [f64; 5] {
    [m.gm, m.r.x, m.r.y, m.v.x, m.v.y]
}

/// `n` equal moons on circular orbits `gap` apart.
fn spaced(n: u32, gm: f64, first: f64, gap: f64) -> Vec<Moon> {
    let one = |k: u32| moon(k, gm, first + gap * k as f64, 0.0, 0.31 * k as f64);
    (0..n).map(one).collect()
}

fn sharing() -> Vec<Moon> {
    vec![
        moon(0, 1e-5, 0.7, 0.0, 0.0),
        moon(1, 3e-6, 0.7035, 0.0, 0.5),
    ]
}

fn systems() -> Vec<Named> {
    let apart = vec![moon(0, 1e-5, 1.0, 0.0, 0.0), moon(1, 1e-5, 0.7, 0.0, 0.3)];
    let pass = vec![moon(0, 1e-5, 0.7, 0.0, 0.0), moon(1, 1e-5, 0.735, 0.0, 0.1)];
    let thrown = vec![
        moon(0, 1e-5, 1.0, 0.0, 0.2),
        moon(1, 1e-5, 0.7, 0.0, 0.7),
        moon(2, 1e-5, 0.8, 0.3, 0.0),
    ];
    vec![
        ("apart", apart),
        ("eight", spaced(8, 1e-6, 0.45, 0.07)),
        ("swap", sharing()),
        ("pass", pass),
        ("thrown", thrown),
    ]
}

/// NaN once a moon is unbound, as for tracers.
fn drift(m: &mut Moon, h: f64) {
    let bad = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
    let end = kepler_drift(1.0 + m.gm, m.r, m.v, h);
    (m.r, m.v, _) = end.unwrap_or((bad, bad, 0));
}

/// The tracers' own method applied to the moons (E3), in `sub` parts.
fn kick_drift_kick(m: &mut Moons, sub: u32) {
    let h = m.dt / sub as f64;
    let kick = |l: &mut Vec<Moon>| {
        let old = l.clone();
        for m in l.iter_mut() {
            for o in old.iter().filter(|o| o.id != m.id) {
                let d = o.r - m.r;
                let pull = d / (d.norm2() * d.norm()) - o.r / (o.r.norm2() * o.r.norm());
                m.v += pull * (o.gm * 0.5 * h);
            }
        }
    };
    for _ in 0..sub {
        kick(&mut m.list);
        for m in &mut m.list {
            drift(m, h);
        }
        kick(&mut m.list);
    }
}

fn alone(m: &mut Moons) {
    for x in &mut m.list {
        drift(x, m.dt);
    }
}

fn run_moons(dir: &Path) {
    let dt = dt();
    let at = [1.0, 3.0, 10.0, 30.0, 100.0, 300.0, 1000.0].map(steps);
    let clock = [dt].into_iter().chain(at.iter().map(|k| *k as f64));
    write(dir, "steps", &clock.collect::<Vec<_>>());
    type Step = fn(&mut Moons) -> Vec<Ended>;
    let ways: [(&str, Step); 4] = [
        ("mover", |m| m.step()),
        ("alone", |m| {
            alone(m);
            Vec::new()
        }),
        ("kdk1", |m| {
            kick_drift_kick(m, 1);
            Vec::new()
        }),
        ("kdk16", |m| {
            kick_drift_kick(m, 16);
            Vec::new()
        }),
    ];
    for (name, list) in systems() {
        let init: Vec<f64> = list.iter().flat_map(row).collect();
        write(dir, &format!("{name}_init"), &init);
        for (way, step) in ways {
            let mut m = Moons::new(1.0, dt, list.clone());
            let (mut out, mut k, mut near) = (Vec::new(), 0, f64::INFINITY);
            let t = Instant::now();
            for &to in &at {
                while k < to {
                    for e in step(&mut m) {
                        println!("{name} {way}: step {}: {e:?}", k + 1);
                    }
                    k += 1;
                    for (i, a) in m.list.iter().enumerate() {
                        for b in &m.list[i + 1..] {
                            let mid = 0.5 * (a.r.norm() + b.r.norm());
                            let hill = mid * ((a.gm + b.gm) / 3.0).cbrt();
                            near = near.min((a.r - b.r).norm() / hill);
                        }
                    }
                }
                if way == "mover" {
                    println!("{name}: nearest pair so far {near:.2} mutual r_H at step {k}");
                }
                for o in &list {
                    out.extend(m.get(o.id).map_or([f64::NAN; 5], row));
                }
            }
            let each = t.elapsed().as_secs_f64() * 1e6 / k as f64;
            println!("{name} {way}: {each:.2} us per step, nearest pair {near:.2} mutual r_H");
            write(dir, &format!("{name}_{way}"), &out);
        }
    }
}

/// Split `n` tracers over all cores and collect what `f` returns, in order.
fn spread<T: Send>(n: usize, f: impl Fn(std::ops::Range<usize>) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(8, |c| c.get());
    let each = n.div_ceil(cores);
    std::thread::scope(|s| {
        let f = &f;
        let jobs: Vec<_> = (0..n)
            .step_by(each)
            .map(|a| s.spawn(move || f(a..(a + each).min(n))))
            .collect();
        let done = jobs.into_iter().map(|j| j.join().expect("worker"));
        done.collect()
    })
}

/// Final planet-centred states, and closest approaches in mark radii.
#[derive(Default)]
struct End {
    r: Vec<Vec3>,
    v: Vec<Vec3>,
    near: Vec<f64>,
}

impl End {
    fn join(parts: Vec<Self>) -> Self {
        let mut end = Self::default();
        for p in parts {
            end.r.extend(p.r);
            end.v.extend(p.v);
            end.near.extend(p.near);
        }
        end
    }

    /// Orbit sizes; 99 when unbound or failed.
    fn sizes(&self) -> Vec<f64> {
        let each = self.r.iter().zip(&self.v);
        each.map(|(r, v)| size(*r, *v)).collect()
    }

    fn radii(&self) -> Vec<f64> {
        self.r.iter().map(|r| r.norm()).collect()
    }
}

fn size(r: Vec3, v: Vec3) -> f64 {
    let ia = 2.0 / r.norm() - v.norm2();
    if ia > 0.0 { 1.0 / ia } else { 99.0 }
}

fn method(list: &[Moon], r: &[Vec3], v: &[Vec3], steps: u64) -> End {
    End::join(spread(r.len(), |a| {
        let moons = Moons::new(1.0, dt(), list.to_vec());
        let mut t = MoonTracers::new(moons, r[a.clone()].to_vec(), v[a].to_vec());
        for k in 0..steps {
            let e = t.step();
            assert!(e.is_empty(), "step {k}: {e:?}");
        }
        let (r, v, near) = (t.r, t.v, t.near);
        End { r, v, near }
    }))
}

/// The project's independent RK4 over the planet, the moons and the tracers.
fn reference(list: &[Moon], r: &[Vec3], v: &[Vec3], steps: u64, sub: u32) -> End {
    let mut massive = Massive::default();
    massive.push(BodyId(0), 1.0, Vec3::ZERO, Vec3::ZERO);
    for m in list.iter().filter(|m| m.gm > 0.0) {
        massive.push(BodyId(1 + m.id), m.gm, m.r, m.v);
    }
    let force = cosmos_core::ForceModel::NEWTON_NBODY;
    End::join(spread(r.len(), |a| {
        let tracers = Tracers {
            id: a.clone().map(|i| BodyId(1000 + i as u32)).collect(),
            pos: r[a.clone()].to_vec(),
            vel: v[a].to_vec(),
        };
        let mut s = State {
            step: 0,
            massive: massive.clone(),
            tracers,
        };
        let mut rk = Rk4::new();
        for _ in 0..steps * sub as u64 {
            rk.step(&mut s, &force, dt() / sub as f64);
        }
        let (p, q) = (s.massive.pos[0], s.massive.vel[0]);
        End {
            r: s.tracers.pos.iter().map(|x| *x - p).collect(),
            v: s.tracers.vel.iter().map(|x| *x - q).collect(),
            near: Vec::new(),
        }
    }))
}

/// The ring's tracers, planet-centred.
fn ring(n: usize, seed: u64) -> (Vec<Vec3>, Vec<Vec3>) {
    let (_, sc) = Header::ring_scenario(seed, n as u64).expect("ring");
    let (p, q) = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
    let t = &sc.state.tracers;
    let r = t.pos.iter().map(|x| *x - p).collect();
    (r, t.vel.iter().map(|x| *x - q).collect())
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    let at = v.len().saturating_sub(1) as f64 * p;
    v.get(at.round() as usize).copied().unwrap_or(f64::NAN)
}

fn histogram(r: &[f64], lo: f64, width: f64, n: usize) -> Vec<f64> {
    let mut h = vec![0.0; n];
    for x in r {
        let k = ((x - lo) / width).floor();
        if k >= 0.0 && k < n as f64 {
            h[k as usize] += 1.0;
        }
    }
    h
}

fn setups() -> Vec<Named> {
    let two = vec![moon(0, 1e-5, 0.62, 0.0, 0.0), moon(1, 1e-5, 0.78, 0.0, 0.3)];
    let outer = vec![moon(0, 1e-5, 1.0, 0.0, 0.0), moon(1, 1e-7, 0.7, 0.0, 0.3)];
    let thrown = vec![moon(0, 1e-5, 0.7, 0.0, 0.7), moon(1, 1e-5, 0.8, 0.3, 0.0)];
    vec![
        ("one", vec![moon(0, 1e-5, 0.7, 0.0, 0.0)]),
        ("two", two),
        ("outer+small", outer),
        ("four", spaced(4, 1e-5, 0.58, 0.08)),
        ("eight", spaced(8, 1e-6, 0.50, 0.06)),
        ("sharing", sharing()),
        ("one+thrown", thrown),
    ]
}

fn run_tracers(dir: &Path) {
    let n = 40_000;
    let k = steps(20.0);
    let (r0, v0) = ring(n, 71);
    let start: Vec<f64> = r0.iter().map(|r| r.norm()).collect();
    println!("{n} tracers, 20 periods ({k} steps), seed 71");
    for (name, list) in setups() {
        let a = method(&list, &r0, &v0, k);
        let b = reference(&list, &r0, &v0, k, SUB);
        let (sw, sr) = (a.sizes(), b.sizes());
        println!("\n{name}: {} moons", list.len());
        // Distances are kept in mark radii, which are 3 Hill radii.
        for (lo, hi) in [
            (0.0, 0.3),
            (0.3, 1.0),
            (1.0, 2.0),
            (2.0, 3.0),
            (3.0, 5.0),
            (5.0, 99.0),
            (3.0, 99.0),
        ] {
            let inside = |i: &usize| (lo..hi).contains(&(a.near[*i] * 3.0));
            let of: Vec<usize> = (0..n).filter(inside).collect();
            if of.len() < 20 {
                continue;
            }
            let mut err: Vec<f64> = of.iter().map(|&i| (sw[i] - sr[i]).abs()).collect();
            let mut real: Vec<f64> = of.iter().map(|&i| (sr[i] - start[i]).abs()).collect();
            let (e50, e95) = (pct(&mut err, 0.5), pct(&mut err, 0.95));
            let (r50, r95) = (pct(&mut real, 0.5), pct(&mut real, 0.95));
            println!(
                "  {lo:>3}-{hi:<3} r_H {:>5}: size error {e50:.1e} p95 {e95:.1e} | real {r50:.1e} p95 {r95:.1e} | p95 ratio {:.3}",
                of.len(),
                e95 / r95
            );
        }
        let share = |c: usize| 100.0 * c as f64 / n as f64;
        let left = |s: &[f64]| share(s.iter().filter(|a| !(0.5..0.9).contains(*a)).count());
        let bins = |e: &End| histogram(&e.radii(), 0.5, 0.02, 20);
        let (hw, hr) = (bins(&a), bins(&b));
        let off = hw.iter().zip(&hr).filter(|(_, r)| **r >= 1000.0);
        let worst = off.map(|(w, r)| (w / r - 1.0).abs()).fold(0.0, f64::max);
        println!(
            "  marked {:.1}%, worst bin off {:.1}%, left the ring {:.2}% (reference {:.2}%)",
            share(a.near.iter().filter(|x| **x < 1.0).count()),
            100.0 * worst,
            left(&sw),
            left(&sr)
        );
        // 1,000 tracers go to REBOUND.
        let few = 1000;
        let flat = |r: &[Vec3], v: &[Vec3]| -> Vec<f64> {
            let each = r[..few].iter().zip(&v[..few]);
            each.flat_map(|(r, v)| [r.x, r.y, v.x, v.y]).collect()
        };
        let moons: Vec<f64> = list.iter().flat_map(row).collect();
        write(dir, &format!("t_{name}_moons"), &moons);
        write(dir, &format!("t_{name}_init"), &flat(&r0, &v0));
        write(dir, &format!("t_{name}_method"), &flat(&a.r, &a.v));
        write(dir, &format!("t_{name}_rk4"), &flat(&b.r, &b.v));
        write(dir, &format!("t_{name}_near"), &a.near[..few]);
    }
    write(dir, "t_time", &[k as f64 * dt()]);
}

/// Tracers on circular orbits at uniform surface density between two radii.
fn band(n: usize, lo: f64, hi: f64) -> (Vec<Vec3>, Vec<Vec3>) {
    let (mut r, mut v) = ring(n, 72);
    for (r, v) in r.iter_mut().zip(&mut v) {
        let d = r.norm();
        let part = (d * d - 0.55 * 0.55) / (0.85 * 0.85 - 0.55 * 0.55);
        let scale = (lo * lo + part * (hi * hi - lo * lo)).sqrt() / d;
        *r = *r * scale;
        *v = *v / scale.sqrt();
    }
    (r, v)
}

/// Print a radial profile as a share of the starting one.
fn profile(what: &str, start: &[Vec3], now: &[f64], lo: f64, width: f64) {
    let r: Vec<f64> = start.iter().map(|r| r.norm()).collect();
    let (a, b) = (histogram(&r, lo, width, 20), histogram(now, lo, width, 20));
    print!("  {what:<28}");
    for (a, b) in a.iter().zip(&b) {
        print!(" {:.2}", b / a.max(1.0));
    }
    println!();
}

fn run_presets() {
    let n = 48_000;
    println!("E8, a small moon at 0.70 inside the ring. Tracers in each bin / at the start.");
    for gm in [1e-6, 1e-7] {
        let list = [moon(0, gm, 0.7, 0.0, 0.0)];
        let hill = 0.7 * (gm / 3.0f64).cbrt();
        let lo = 0.7 - 10.0 * hill;
        let (r, v) = band(n, 0.7 - 12.0 * hill, 0.7 + 12.0 * hill);
        println!(" mass {gm:e}, bins of 1 Hill radius ({hill:.4}) from -10 to 10");
        for p in [10.0, 100.0, 1000.0] {
            let e = method(&list, &r, &v, steps(p));
            profile(&format!("{p} periods, radius"), &r, &e.radii(), lo, hill);
            profile(&format!("{p} periods, size"), &r, &e.sizes(), lo, hill);
        }
        let k = steps(20.0);
        let (e, f) = (method(&list, &r, &v, k), reference(&list, &r, &v, k, SUB));
        profile("20 periods, radius", &r, &e.radii(), lo, hill);
        profile("20 periods, reference", &r, &f.radii(), lo, hill);
    }

    println!("E9, the 2:1 resonance (0.62996) of a moon at 1.0. Bins of 0.002 from 0.610.");
    let (r, v) = band(n, 0.60, 0.66);
    for (gm, p) in [
        (1e-5, 100.0),
        (1e-5, 1000.0),
        (1e-4, 1000.0),
        (6.6e-8, 1000.0),
    ] {
        let e = method(&[moon(0, gm, 1.0, 0.0, 0.0)], &r, &v, steps(p));
        profile(
            &format!("mass {gm:e}, {p}: radius"),
            &r,
            &e.radii(),
            0.61,
            0.002,
        );
        profile(
            &format!("mass {gm:e}, {p}: size"),
            &r,
            &e.sizes(),
            0.61,
            0.002,
        );
    }

    println!("E10, a ring from 0.695 to 0.705 between moons at 0.67 and 0.73.");
    let (r, v) = band(n, 0.695, 0.705);
    for gm in [0.0, 1e-7, 1e-6] {
        for p in [10.0, 100.0, 1000.0] {
            let list = [moon(0, gm, 0.67, 0.0, 0.0), moon(1, gm, 0.73, 0.0, 0.4)];
            let e = method(&list, &r, &v, steps(p));
            let wide = |mut x: Vec<f64>| pct(&mut x, 0.95) - pct(&mut x, 0.05);
            println!(
                "  mass {gm:e}, {p} periods: middle 90% of orbit sizes {:.5} wide, of radii {:.5}",
                wide(e.sizes()),
                wide(e.radii())
            );
        }
    }

    println!("E11, two moons sharing an orbit: both orbit sizes.");
    let mut m = Moons::new(1.0, dt(), sharing());
    for k in 0..=steps(400.0) {
        if k % steps(20.0) == 0 {
            let s: Vec<f64> = m.list.iter().map(|m| size(m.r, m.v)).collect();
            let p = k as f64 / steps(1.0) as f64;
            println!("  {p:>4.0} periods: {:.5} {:.5}", s[0], s[1]);
        }
        assert!(m.step().is_empty());
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [what, dir] = &a[..] else {
        panic!("usage: several_moons moons|tracers|presets OUT")
    };
    let t = Instant::now();
    match what.as_str() {
        "moons" => run_moons(Path::new(dir)),
        "tracers" => run_tracers(Path::new(dir)),
        "presets" => run_presets(),
        other => panic!("unknown experiment {other:?}"),
    }
    eprintln!("{:.0} s", t.elapsed().as_secs_f64());
}
