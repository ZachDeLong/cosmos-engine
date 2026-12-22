//! Exploratory (Tier 2): does the ring method lose too many tracers near a heavy moon?
//! Results and commands are in research/notes/heavy-moon.md. CPU only.
//!
//!   cargo run --release -p cosmos-reference --example heavy_moon -- OUT HOW[,HOW...] \
//!       [setups=parked,0.7+0.1] [masses=1e-5,3e-4] [seeds=301,302] [n=8000] [periods=20,100]
//!
//! Each run writes OUT/SETUP_MASS_HOW.bin: for each output time, seed and tracer the
//! seven f64 x, y, vx, vy (relative to the planet), closest approach to the moon,
//! flag and steps taken. heavy-moon.py reads them. HOW is one of:
//!
//!   engine        `wh_polar`'s f32 arithmetic, 16 steps per inner orbit
//!   f64-S         the same method in f64 at S steps per inner orbit
//!   open-S        the same, but an unbound orbit is followed instead of dropped
//!   soft-P        open-16, the moon's pull softened inside P% of a Hill radius
//!   ball-P        f64-16, the moon a ball of P% of a Hill radius: inside it the pull
//!                 falls to zero at the centre, outside it is a point's
//!   ball32-P      the same in the engine's f32 arithmetic
//!   near-P-R-L    open-16, with shorter steps within R Hill radii of the moon: P% of
//!                 the local time scale, at most 2^L per step
//!   swap-P-S      f64-16, but a step that brings the tracer within P% of a Hill radius
//!                 follows an exact orbit about the moon and takes the planet's tide as
//!                 the kick, in S equal parts
//!   swap32-P-S    the same in the engine's f32 arithmetic, the part about the moon in f64
//!   all32-P-S     the same with that part in f32 too
//!   rk4-S         RK4 at S fixed substeps per step, the reference of moon-throw.md
//!   ref-P         the reference: extrapolation, with steps of P% of the local time scale
//!   refball-P-B   the same for a moon that is a ball of B% of a Hill radius
//!   start         where the tracers start
//!   gbs           the project's adaptive integrator (encounter.rs) at 1e-13
//!
//! Units: G = 1, planet = 1, starting moon's orbit = 1.

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN, TAU};
use cosmos_reference::encounter::{Integrator, Method, Sys, Y};
use cosmos_reference::kepler::{KeplerError, kepler_drift, solve_kepler};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const THREADS: usize = 8;
/// Tracers advanced side by side, as a graphics card would: a subgroup of 32.
const GROUP: usize = 32;

const OK: f64 = 0.0;
/// The drift found an unbound orbit, and the method dropped the tracer.
const UNBOUND: f64 = 1.0;
/// The drift's solve did not converge.
const FAILED: f64 = 2.0;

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
/// a + b s
fn add(a: P, b: P, s: f64) -> P {
    [a[0] + b[0] * s, a[1] + b[1] * s]
}

// ------------------------------------------------------------------ set-up

/// The moon's orbit about the planet, at its far point on +x at t = 0.
#[derive(Clone, Copy)]
struct Moon {
    m: f64,
    a: f64,
    e: f64,
}

const SETUPS: [(&str, f64, f64); 5] = [
    ("home", 1.0, 0.0),
    ("parked", 0.7, 0.0),
    ("throw", 0.7, 0.2),
    ("drop", 1.0 / 1.3, 0.3),
    ("steep", 0.45 / 0.7, 0.3),
];

impl Moon {
    fn at(&self, t: f64) -> (P, P) {
        let n = ((1.0 + self.m) / self.a.powi(3)).sqrt();
        let x = solve_kepler(n * t + 0.5 * TAU, self.e).expect("moon");
        let ((s, c), b) = (x.sin_cos(), (1.0 - self.e * self.e).sqrt());
        let rate = n / (1.0 - self.e * c);
        (
            [-self.a * (c - self.e), -self.a * b * s],
            [self.a * s * rate, -self.a * b * c * rate],
        )
    }
    /// Per unit of the moon's present distance.
    fn hill(&self) -> f64 {
        (self.m / 3.0).cbrt()
    }
}

/// The engine's step: a sixteenth of an orbit at the ring's inner edge.
fn engine_dt() -> f64 {
    TAU * RING_R_MIN.powf(1.5) / 16.0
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

/// Steps of whole groups, the same with every group waiting for its slowest tracer, and
/// steps in which some tracer of a group is near the moon.
static GROUPS: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

fn count(slowest: usize, any: bool) {
    GROUPS[0].fetch_add(1, Ordering::Relaxed);
    GROUPS[1].fetch_add(slowest, Ordering::Relaxed);
    GROUPS[2].fetch_add(any as usize, Ordering::Relaxed);
}

#[derive(Clone, Copy)]
struct Tracer {
    r: P,
    v: P,
    close: f64,
    flag: f64,
    steps: f64,
}

/// Do `f` on groups of tracers in several threads, results in order.
fn parallel(
    start: &[(P, P)],
    f: impl Fn(&[(P, P)]) -> Vec<Vec<Tracer>> + Sync,
) -> Vec<Vec<Tracer>> {
    let next = AtomicUsize::new(0);
    let chunks: Vec<_> = start.chunks(GROUP).collect();
    let mut parts: Vec<(usize, Vec<Vec<Tracer>>)> = std::thread::scope(|s| {
        let work = || {
            let mut out = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = chunks.get(i) else { return out };
                out.push((i, f(c)));
            }
        };
        let hands: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        let join = |h: std::thread::ScopedJoinHandle<'_, _>| h.join().expect("worker");
        hands.into_iter().flat_map(join).collect()
    });
    parts.sort_by_key(|p| p.0);
    let outs = parts[0].1.len();
    (0..outs)
        .map(|o| parts.iter().flat_map(|p| p.1[o].iter().copied()).collect())
        .collect()
}

/// Distance from the origin to the segment a-b.
fn chord(a: P, b: P) -> f64 {
    let e = sub(b, a);
    let s = (-dot(a, e) / dot(e, e).max(1e-300)).clamp(0.0, 1.0);
    norm(add(a, e, s))
}

// -------------------------------------------------------- the method in f64

/// Kepler motion about the planet for bound and unbound orbits.
fn any_drift(r: P, v: P, dt: f64) -> Option<(P, P)> {
    let halves = || {
        let (r, v) = any_drift(r, v, 0.5 * dt)?;
        any_drift(r, v, 0.5 * dt)
    };
    match bound_drift(r, v, dt) {
        Ok(s) => return Some(s),
        Err(KeplerError::NoConvergence { .. }) if dt > 1e-9 => return halves(),
        Err(_) => {}
    }
    let rn = norm(r);
    let b = 1.0 / (dot(v, v) - 2.0 / rn);
    let n = (1.0 / (b * b * b)).sqrt();
    let (ec, es) = (1.0 + rn / b, dot(r, v) / b.sqrt());
    let mut x = n * dt * b / rn;
    let mut done = false;
    for _ in 0..60 {
        let (s, c) = (x.sinh(), x.cosh());
        let d = (ec * s + es * (c - 1.0) - x - n * dt) / (ec * c + es * s - 1.0);
        x -= d.clamp(-1.0, 1.0);
        if d.abs() < 1e-13 * (1.0 + x.abs()) {
            done = true;
            break;
        }
    }
    if !done {
        return if dt > 1e-9 { halves() } else { None };
    }
    let (s, c) = (x.sinh(), x.cosh());
    let r1 = b * (ec * c + es * s - 1.0);
    let (f, g) = (1.0 - b / rn * (c - 1.0), dt - (s - x) / n);
    let (fd, gd) = (-b.sqrt() / (r1 * rn) * s, 1.0 - b / r1 * (c - 1.0));
    Some((
        [r[0] * f + v[0] * g, r[1] * f + v[1] * g],
        [r[0] * fd + v[0] * gd, r[1] * fd + v[1] * gd],
    ))
}

fn bound_drift(r: P, v: P, dt: f64) -> Result<(P, P), KeplerError> {
    let (r, v, _) = kepler_drift(
        1.0,
        Vec3::new(r[0], r[1], 0.0),
        Vec3::new(v[0], v[1], 0.0),
        dt,
    )?;
    Ok(([r.x, r.y], [v.x, v.y]))
}

/// The moon's pull on a tracer, relative to the planet. `eps2`: softening, squared.
fn pull(m: f64, eps2: f64, r: P, q: P) -> P {
    let d = sub(q, r);
    with_strength(m / (dot(d, d) + eps2).powf(1.5), m, d, q)
}

/// The same for a ball of radius √`ball2`.
fn ball_pull(m: f64, ball2: f64, r: P, q: P) -> P {
    let d = sub(q, r);
    with_strength(m / dot(d, d).max(ball2).powf(1.5), m, d, q)
}

fn with_strength(g: f64, m: f64, d: P, q: P) -> P {
    let h = m / dot(q, q).powf(1.5);
    [d[0] * g - q[0] * h, d[1] * g - q[1] * h]
}

#[derive(Clone, Copy)]
struct Wh {
    /// Steps per inner orbit.
    per: u64,
    open: bool,
    /// Softening in Hill radii.
    soft: f64,
    /// Radius of the moon in Hill radii.
    ball: f64,
}

fn wh(part: &[(P, P)], moon: Moon, w: Wh, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt() * 16.0 / w.per as f64;
    let mut t: Vec<Tracer> = fresh(part);
    let mut out = vec![];
    let mut q = moon.at(0.0).0;
    for k in 0..outs[outs.len() - 1] * w.per / 16 {
        let q1 = moon.at((k + 1) as f64 * dt).0;
        let pull = |r: P, q: P| {
            let hill = moon.hill() * norm(q);
            if w.ball > 0.0 {
                ball_pull(moon.m, (w.ball * hill).powi(2), r, q)
            } else {
                pull(moon.m, (w.soft * hill).powi(2), r, q)
            }
        };
        for t in t.iter_mut().filter(|t| t.flag == OK) {
            let from = sub(q, t.r);
            t.v = add(t.v, pull(t.r, q), 0.5 * dt);
            if w.open {
                match any_drift(t.r, t.v, dt) {
                    Some(s) => (t.r, t.v) = s,
                    None => t.flag = FAILED,
                }
            } else {
                match bound_drift(t.r, t.v, dt) {
                    Ok(s) => (t.r, t.v) = s,
                    Err(KeplerError::Unbound) => t.flag = UNBOUND,
                    Err(_) => t.flag = FAILED,
                }
            }
            if t.flag != OK {
                continue;
            }
            t.close = t.close.min(chord(from, sub(q1, t.r)));
            t.v = add(t.v, pull(t.r, q1), 0.5 * dt);
            t.steps += 1.0;
        }
        q = q1;
        if (k + 1) * 16 % w.per == 0 && outs.contains(&((k + 1) * 16 / w.per)) {
            out.push(t.clone());
        }
    }
    out
}

fn fresh(part: &[(P, P)]) -> Vec<Tracer> {
    part.iter()
        .map(|&(r, v)| Tracer {
            r,
            v,
            close: f64::INFINITY,
            flag: OK,
            steps: 0.0,
        })
        .collect()
}

// ------------------------------------------------- shorter steps near the moon

#[derive(Clone, Copy)]
struct Near {
    /// Longest substep, as a share of the time to orbit or to cross the moon at
    /// the present distance.
    share: f64,
    /// Whole steps outside this many Hill radii.
    reach: f64,
    /// At most 2^cap substeps per step.
    cap: u32,
}

impl Near {
    /// The substep from `at` (in units of 2^-cap of a step): the largest
    /// power of two that fits the grid and the distance to the moon.
    /// `d` and `u` are the tracer's position and velocity relative to the moon.
    fn choose(&self, at: u32, d: P, u: P, m: f64, hill: f64, dt: f64) -> u32 {
        let full = 1u32 << self.cap;
        let unit = dt / full as f64;
        let mut h = if at == 0 {
            full
        } else {
            1 << at.trailing_zeros()
        };
        let dn = norm(d);
        let want = self.share * (dn / norm(u)).min((dn.powi(3) / m).sqrt());
        while h > 1
            && h as f64 * unit > want
            && chord(d, add(d, u, h as f64 * unit)) < self.reach * hill
        {
            h /= 2;
        }
        h
    }
}

fn near(part: &[(P, P)], moon: Moon, w: Near, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt();
    let full = 1u32 << w.cap;
    let mut t: Vec<Tracer> = fresh(part);
    let mut out = vec![];
    for k in 0..outs[outs.len() - 1] {
        let t0 = k as f64 * dt;
        let at = |j: u32| moon.at(t0 + dt * (j as f64 / full as f64));
        let (first, last) = (at(0), at(full));
        let mut slowest = 1;
        for t in t.iter_mut().filter(|t| t.flag == OK) {
            let before = t.steps;
            let (mut j, mut q) = (0, first);
            while j < full {
                let hill = moon.hill() * norm(q.0);
                let from = sub(q.0, t.r);
                let h = w.choose(j, sub(t.r, q.0), sub(t.v, q.1), moon.m, hill, dt);
                let tau = dt * h as f64 / full as f64;
                j += h;
                let q1 = if j == full { last } else { at(j) };
                t.v = add(t.v, pull(moon.m, 0.0, t.r, q.0), 0.5 * tau);
                let Some(s) = any_drift(t.r, t.v, tau) else {
                    t.flag = FAILED;
                    break;
                };
                (t.r, t.v) = s;
                t.close = t.close.min(chord(from, sub(q1.0, t.r)));
                t.v = add(t.v, pull(moon.m, 0.0, t.r, q1.0), 0.5 * tau);
                t.steps += 1.0;
                q = q1;
            }
            slowest = slowest.max((t.steps - before) as usize);
        }
        count(slowest, slowest > 1);
        if outs.contains(&(k + 1)) {
            out.push(t.clone());
        }
    }
    out
}

// ----------------------------------------- the moon as the centre, when near

#[derive(Clone, Copy)]
struct Swap {
    /// In Hill radii.
    reach: f64,
    parts: u32,
}

impl Swap {
    /// Whether a step from here, in a straight line, comes near enough.
    fn wanted(&self, moon: Moon, (r, v): (P, P), (q, u): (P, P), dt: f64) -> bool {
        let d = sub(r, q);
        chord(d, add(d, sub(v, u), dt)) < self.reach * moon.hill() * norm(q)
    }

    /// The step from `t0`: position, velocity and closest approach.
    fn step(&self, moon: Moon, (r, v): (P, P), t0: f64, dt: f64) -> Option<(P, P, f64)> {
        let h = dt / self.parts as f64;
        let root = moon.m.sqrt();
        let tide = |s: P, q: P| {
            let r = add(s, q, 1.0);
            let (a, b) = (dot(r, r).powf(-1.5), dot(q, q).powf(-1.5));
            [q[0] * b - r[0] * a, q[1] * b - r[1] * a]
        };
        let (q, u) = moon.at(t0);
        let (mut s, mut w, mut q) = (sub(r, q), sub(v, u), q);
        let mut close = f64::INFINITY;
        let mut last = u;
        for i in 1..=self.parts {
            w = add(w, tide(s, q), 0.5 * h);
            // Units in which the moon's mass is 1. The closest point of this
            // orbit, if the tracer passes it within the step.
            let x = [w[0] / root, w[1] / root];
            let (s1, x1) = any_drift(s, x, h * root)?;
            close = close.min(norm(s)).min(norm(s1));
            if dot(s, x) < 0.0 && dot(s1, x1) > 0.0 {
                let l2 = (s[0] * x[1] - s[1] * x[0]).powi(2);
                let e = (1.0 + l2 * (dot(x, x) - 2.0 / norm(s))).max(0.0).sqrt();
                close = close.min(l2 / (1.0 + e));
            }
            (q, last) = moon.at(t0 + i as f64 * h);
            s = s1;
            w = add([x1[0] * root, x1[1] * root], tide(s, q), 0.5 * h);
        }
        Some((add(s, q, 1.0), add(w, last, 1.0), close))
    }
}

fn swap(part: &[(P, P)], moon: Moon, w: Swap, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt();
    let mut t = fresh(part);
    let mut out = vec![];
    let mut q = moon.at(0.0);
    for k in 0..outs[outs.len() - 1] {
        let t0 = k as f64 * dt;
        let q1 = moon.at((k + 1) as f64 * dt);
        let mut any = false;
        for t in t.iter_mut().filter(|t| t.flag == OK) {
            t.steps += 1.0;
            if w.wanted(moon, (t.r, t.v), q, dt) {
                any = true;
                t.steps += w.parts as f64 - 1.0;
                match w.step(moon, (t.r, t.v), t0, dt) {
                    Some((r, v, d)) => (t.r, t.v, t.close) = (r, v, t.close.min(d)),
                    None => t.flag = FAILED,
                }
                continue;
            }
            let from = sub(q.0, t.r);
            t.v = add(t.v, pull(moon.m, 0.0, t.r, q.0), 0.5 * dt);
            match bound_drift(t.r, t.v, dt) {
                Ok(s) => (t.r, t.v) = s,
                Err(e) => {
                    let unbound = matches!(e, KeplerError::Unbound);
                    t.flag = if unbound { UNBOUND } else { FAILED };
                    continue;
                }
            }
            t.close = t.close.min(chord(from, sub(q1.0, t.r)));
            t.v = add(t.v, pull(moon.m, 0.0, t.r, q1.0), 0.5 * dt);
        }
        count(1, any);
        q = q1;
        if outs.contains(&(k + 1)) {
            out.push(t.clone());
        }
    }
    out
}

// ---------------------------------------------------- the engine's f32

/// One tracer in the engine's compact layout: the arithmetic of `wh_polar`
/// (crates/cosmos-gpu/src/wh.rs), on the CPU.
#[derive(Clone, Copy)]
struct Compact {
    dr: f32,
    u: f32,
    w: f32,
    ph: f32,
    r0: f32,
    vc: f32,
    h: f32,
    turn0: u32,
    rate: u32,
    flag: f64,
}

/// Sine and cosine as the graphics card gives them, near enough. The error is
/// about 3e-7 up to π, grows with the angle, and the pair is 7.5e-8 too short
/// on average, as measured in research/archive/EXP-032/results.md.
fn sin_cos(x: f32) -> (f32, f32) {
    let turns = x * std::f32::consts::FRAC_1_PI * 0.5;
    let (s, c) = (turns as f64 * TAU).sin_cos();
    ((s * (1.0 - 7.5e-8)) as f32, (c * (1.0 - 7.5e-8)) as f32)
}

/// Division by way of a reciprocal rounded toward zero: a guess at what the
/// card does, which gave its measured error growth to within a factor of two.
fn div(a: f32, b: f32) -> f32 {
    let x = 1.0 / b as f64;
    let r = x as f32;
    if (r as f64).abs() > x.abs() {
        a * f32::from_bits(r.to_bits() - 1)
    } else {
        a * r
    }
}

fn turn(angle: f64) -> u32 {
    let t = angle / TAU;
    (((t - t.floor()) * 4294967296.0).round() as u64 % 4294967296) as u32
}

fn turn_angle(base: u32) -> f32 {
    (base.wrapping_add(2147483648) >> 8) as f32 * (std::f32::consts::TAU / 16_777_216.0)
        - std::f32::consts::PI
}

impl Compact {
    /// On a circular orbit, as every ring tracer starts.
    fn new((r, _): (P, P), dt: f64) -> Self {
        let r0 = norm(r);
        let vc = (1.0 / r0).sqrt();
        let h = dt * vc / r0;
        Self {
            dr: 0.0,
            u: 0.0,
            w: 0.0,
            ph: 0.0,
            r0: r0 as f32,
            vc: vc as f32,
            h: h as f32,
            turn0: turn(r[1].atan2(r[0])),
            rate: turn(h),
            flag: OK,
        }
    }

    fn state(&self, clock: u32) -> (P, P) {
        let (s, c) = ((turn_angle(clock) + self.ph) as f64).sin_cos();
        let r = self.r0 as f64 * (1.0 + self.dr as f64);
        let vc = self.vc as f64;
        let (vr, vt) = (vc * self.u as f64, vc * (1.0 + self.w as f64));
        ([r * c, r * s], [vr * c - vt * s, vr * s + vt * c])
    }

    /// The reverse of [`Compact::state`], from single-precision x, y and speeds.
    fn set(&mut self, clock: u32, (r, v): (P, P)) {
        let single = |p: P| p.map(|x| x as f32 as f64);
        let (r, v) = (single(r), single(v));
        let (rn, vc) = (norm(r), self.vc as f64);
        self.dr = (rn / self.r0 as f64 - 1.0) as f32;
        self.u = (dot(r, v) / (rn * vc)) as f32;
        self.w = ((r[0] * v[1] - r[1] * v[0]) / (rn * vc) - 1.0) as f32;
        let turned = r[1].atan2(r[0]) - turn_angle(clock) as f64 - self.ph as f64;
        self.ph += (turned - TAU * (turned / TAU).round()) as f32;
    }

    /// `moon`: position, G m, G m / distance³ and radius squared. Returns moon minus tracer.
    fn kick(&mut self, clock: u32, moon: &[f32; 5], hk: f32) -> [f32; 2] {
        let (s, c) = sin_cos(turn_angle(clock) + self.ph);
        let rr = self.r0 * (1.0 + self.dr);
        let (dx, dy) = (moon[0] - rr * c, moon[1] - rr * s);
        let d2 = (dx * dx + dy * dy).max(moon[4]);
        let g = moon[2] / (d2 * d2.sqrt());
        let (ax, ay) = (dx * g - moon[0] * moon[3], dy * g - moon[1] * moon[3]);
        self.u += (ax * c + ay * s) * hk;
        self.w += (ay * c - ax * s) * hk;
        [dx, dy]
    }

    fn drift(&mut self, h: f32) {
        let (dr, u, w) = (self.dr, self.u, self.w);
        let r1 = 1.0 + dr;
        let dv = 2.0 * w + w * w + u * u;
        let di = div(-2.0 * dr, r1) - dv;
        let ia = 1.0 + di;
        let root = ia.sqrt();
        let (ec, es) = (dr + r1 * dv, r1 * u * root);
        let dm = h * (di * root + di / (root + 1.0));
        let mut dz = dm;
        self.flag = if ia > 0.0 { FAILED } else { UNBOUND };
        if ia > 0.0 {
            for _ in 0..16 {
                let (sn, cs) = sin_cos(h + dz);
                let delta = (dz - dm - ec * sn + es * (1.0 - cs)) / (1.0 - ec * cs + es * sn);
                dz -= delta;
                if delta.abs() <= 4.0 * f32::EPSILON * (1.0 + dz.abs()) {
                    self.flag = OK;
                    break;
                }
            }
        }
        if self.flag != OK {
            return;
        }
        let (sn, cs) = sin_cos(h + dz);
        let (ec2, es2) = (ec * cs - es * sn, ec * sn + es * cs);
        let rp = div(-ec2 - di, ia);
        self.u = div(es2, (1.0 + rp) * root);
        self.w = div(dr + r1 * w - rp, 1.0 + rp);
        let kk = 1.0 + (1.0 - ec * ec - es * es).sqrt();
        let corr = 2.0 * ((es2 / (kk - ec2)).atan() - (es / (kk - ec)).atan());
        self.dr = rp;
        self.ph = self.ph + dz + corr;
        if !(self.dr.is_finite() && self.u.is_finite() && self.w.is_finite() && self.ph.is_finite())
        {
            self.flag = FAILED;
        }
    }
}

/// `ball`: the moon's radius in Hill radii.
fn ephemeris(moon: Moon, q: P, ball: f64) -> [f32; 5] {
    let ind = moon.m / dot(q, q).powf(1.5);
    let ball2 = (ball * moon.hill() * norm(q)).powi(2);
    [q[0], q[1], moon.m, ind, ball2].map(|x| x as f32)
}

fn engine(part: &[(P, P)], moon: Moon, ball: f64, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt();
    let mut t = fresh(part);
    let mut c: Vec<Compact> = part.iter().map(|&s| Compact::new(s, dt)).collect();
    let table = |k: u64| ephemeris(moon, moon.at(k as f64 * dt).0, ball);
    let clock = |c: &Compact, k: u64| c.turn0.wrapping_add((k as u32).wrapping_mul(c.rate));
    let mut q = table(0);
    let mut from: Vec<[f32; 2]> = c
        .iter_mut()
        .map(|c| c.kick(c.turn0, &q, 0.5 * dt as f32 / c.vc))
        .collect();
    let mut out = vec![];
    for k in 1..=outs[outs.len() - 1] {
        q = table(k);
        // Whole kicks between outputs, two halves around one, as a dispatch does.
        let is_out = outs.contains(&k);
        let share = if is_out { 0.5 } else { 1.0 };
        for ((t, c), from) in t.iter_mut().zip(&mut c).zip(&mut from) {
            if c.flag != OK {
                continue;
            }
            c.drift(c.h);
            if c.flag != OK {
                t.flag = c.flag;
                continue;
            }
            let d = c.kick(clock(c, k), &q, share * dt as f32 / c.vc);
            let wide = |d: [f32; 2]| [d[0] as f64, d[1] as f64];
            t.close = t.close.min(chord(wide(*from), wide(d)));
            *from = d;
            t.steps += 1.0;
        }
        if is_out {
            for (t, c) in t.iter_mut().zip(&mut c).filter(|(t, _)| t.flag == OK) {
                (t.r, t.v) = c.state(clock(c, k));
                c.kick(clock(c, k), &q, 0.5 * dt as f32 / c.vc);
            }
            out.push(t.clone());
        }
    }
    out
}

type S = [f32; 2];

/// Newton steps of [`about_moon`]: how often it was called, and how many it took.
static SOLVES: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Motion about a point of mass 1 for a time `h`, in f32, for any kind of orbit
/// (universal variables, Laguerre's iteration).
fn about_moon(s: S, w: S, h: f32) -> Option<(S, S)> {
    let r0 = (s[0] * s[0] + s[1] * s[1]).sqrt();
    let sigma = s[0] * w[0] + s[1] * w[1];
    let alpha = 2.0 / r0 - (w[0] * w[0] + w[1] * w[1]);
    let mut h = h;
    if alpha > 0.0 {
        // Whole turns about the moon change nothing.
        let turn = std::f32::consts::TAU / (alpha * alpha.sqrt());
        h -= turn * (h / turn).floor();
    }
    // (1 - cos y) / y² and (y - sin y) / y³ with y² = psi, also below zero.
    let stumpff = |psi: f32| {
        if psi.abs() < 0.3 {
            (
                0.5 - psi * (1.0 / 24.0 - psi * (1.0 / 720.0 - psi / 40320.0)),
                1.0 / 6.0 - psi * (1.0 / 120.0 - psi * (1.0 / 5040.0 - psi / 362880.0)),
            )
        } else if psi > 0.0 {
            let y = psi.sqrt();
            let (sn, cs) = sin_cos(y);
            ((1.0 - cs) / psi, (y - sn) / (psi * y))
        } else {
            let y = (-psi).sqrt();
            ((y.cosh() - 1.0) / -psi, (y.sinh() - y) / (-psi * y))
        }
    };
    let beta = 1.0 - alpha * r0;
    let mut x = if alpha > 0.0 { h * alpha } else { h / r0 };
    if alpha <= 0.0 {
        // Not past where the hyperbola's sinh would be huge.
        x = x.min(6.0 / (-alpha).sqrt().max(0.05));
    }
    let mut done = false;
    let mut taken = 0;
    for _ in 0..16 {
        taken += 1;
        let (c2, c3) = stumpff(alpha * x * x);
        let parts = [sigma * x * x * c2, beta * x * x * x * c3, r0 * x];
        let f = parts[0] + parts[1] + parts[2] - h;
        // What rounding leaves of the sum above.
        let noise = 2.0 * f32::EPSILON * (parts[0].abs() + parts[1].abs() + parts[2].abs() + h);
        let r = sigma * x * (1.0 - alpha * x * x * c3) + beta * x * x * c2 + r0;
        let curve = sigma * (1.0 - alpha * x * x * c2) + beta * x * (1.0 - alpha * x * x * c3);
        let root = (16.0 * r * r - 20.0 * f * curve).abs().sqrt();
        let d = 5.0 * f / (r + root.copysign(r));
        x -= d;
        if d.abs() <= 4.0 * f32::EPSILON * x.abs() || f.abs() <= noise {
            done = true;
            break;
        }
    }
    SOLVES[0].fetch_add(1, Ordering::Relaxed);
    SOLVES[1].fetch_add(taken, Ordering::Relaxed);
    let (c2, c3) = stumpff(alpha * x * x);
    let (f, g) = (1.0 - x * x * c2 / r0, h - x * x * x * c3);
    let s1 = [s[0] * f + w[0] * g, s[1] * f + w[1] * g];
    let r1 = (s1[0] * s1[0] + s1[1] * s1[1]).sqrt();
    let (fd, gd) = (
        x * (alpha * x * x * c3 - 1.0) / (r0 * r1),
        1.0 - x * x * c2 / r1,
    );
    let w1 = [s[0] * fd + w[0] * gd, s[1] * fd + w[1] * gd];
    (done && s1[0].is_finite() && w1[0].is_finite()).then_some((s1, w1))
}

/// [`Swap::step`] in f32. Its closest approach is only that of the ends.
fn swap_step32(w: Swap, moon: Moon, (r, v): (P, P), t0: f64, dt: f64) -> Option<(P, P, f64)> {
    let single = |p: P| p.map(|x| x as f32);
    let h = (dt / w.parts as f64) as f32;
    let root = (moon.m as f32).sqrt();
    let tide = |s: S, q: S| {
        let r = [s[0] + q[0], s[1] + q[1]];
        let (r2, q2) = (r[0] * r[0] + r[1] * r[1], q[0] * q[0] + q[1] * q[1]);
        let (a, b) = (1.0 / (r2 * r2.sqrt()), 1.0 / (q2 * q2.sqrt()));
        [q[0] * b - r[0] * a, q[1] * b - r[1] * a]
    };
    let kick = |x: S, t: S| [x[0] + t[0] * 0.5 * h, x[1] + t[1] * 0.5 * h];
    let (q, u) = moon.at(t0);
    let (r, v, mut q, mut u) = (single(r), single(v), single(q), single(u));
    let mut s = [r[0] - q[0], r[1] - q[1]];
    let mut x = [v[0] - u[0], v[1] - u[1]];
    let mut close = s[0].hypot(s[1]);
    for i in 1..=w.parts {
        x = kick(x, tide(s, q));
        let (s1, x1) = about_moon(s, x.map(|x| x / root), h * root)?;
        let at = moon.at(t0 + dt * i as f64 / w.parts as f64);
        (q, u) = (single(at.0), single(at.1));
        s = s1;
        x = kick(x1.map(|x| x * root), tide(s, q));
        close = close.min(s[0].hypot(s[1]));
    }
    let wide = |a: S, b: S| [(a[0] + b[0]) as f64, (a[1] + b[1]) as f64];
    Some((wide(s, q), wide(x, u), close as f64))
}

/// [`swap`] in the engine's arithmetic. Unless `all`, the part about the moon is
/// computed in f64 and handed over in f32.
fn swap32(part: &[(P, P)], moon: Moon, w: Swap, all: bool, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt();
    let mut t = fresh(part);
    let mut c: Vec<Compact> = part.iter().map(|&s| Compact::new(s, dt)).collect();
    let mut out = vec![];
    let mut q = moon.at(0.0);
    for k in 0..outs[outs.len() - 1] {
        let q1 = moon.at((k + 1) as f64 * dt);
        let (now, next) = (ephemeris(moon, q.0, 0.0), ephemeris(moon, q1.0, 0.0));
        for (t, c) in t.iter_mut().zip(&mut c).filter(|(t, _)| t.flag == OK) {
            let clock = c.turn0.wrapping_add((k as u32).wrapping_mul(c.rate));
            let after = clock.wrapping_add(c.rate);
            t.steps += 1.0;
            let at = c.state(clock);
            if w.wanted(moon, at, q, dt) {
                t.steps += w.parts as f64 - 1.0;
                let single = |p: P| p.map(|x| x as f32 as f64);
                let t0 = k as f64 * dt;
                let near = if all {
                    swap_step32(w, moon, at, t0, dt)
                } else {
                    w.step(moon, (single(at.0), single(at.1)), t0, dt)
                };
                match near {
                    Some((r, v, d)) => {
                        c.set(after, (r, v));
                        t.close = t.close.min(d);
                    }
                    None => t.flag = FAILED,
                }
                continue;
            }
            let hk = 0.5 * dt as f32 / c.vc;
            let from = c.kick(clock, &now, hk);
            c.drift(c.h);
            t.flag = c.flag;
            if c.flag == OK {
                let to = c.kick(after, &next, hk);
                let wide = |d: [f32; 2]| [d[0] as f64, d[1] as f64];
                t.close = t.close.min(chord(wide(from), wide(to)));
            }
        }
        q = q1;
        if outs.contains(&(k + 1)) {
            for (t, c) in t.iter_mut().zip(&c).filter(|(t, _)| t.flag == OK) {
                (t.r, t.v) = c.state(c.turn0.wrapping_add((k as u32 + 1).wrapping_mul(c.rate)));
            }
            out.push(t.clone());
        }
    }
    out
}

// --------------------------------------------------------------- references

/// RK4 at `per` equal substeps per step, relative to the planet.
fn rk4(part: &[(P, P)], moon: Moon, per: u64, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let h = engine_dt() / per as f64;
    let mut t = fresh(part);
    let mut out = vec![];
    let force = |r: P, q: P| add(pull(moon.m, 0.0, r, q), r, -dot(r, r).powf(-1.5));
    let mut qa = moon.at(0.0).0;
    for k in 0..outs[outs.len() - 1] * per {
        let (qb, qc) = (
            moon.at((k as f64 + 0.5) * h).0,
            moon.at((k as f64 + 1.0) * h).0,
        );
        for t in &mut t {
            let from = sub(qa, t.r);
            let (r1, v1) = (t.v, force(t.r, qa));
            let (r2, v2) = (add(t.v, v1, 0.5 * h), force(add(t.r, r1, 0.5 * h), qb));
            let (r3, v3) = (add(t.v, v2, 0.5 * h), force(add(t.r, r2, 0.5 * h), qb));
            let (r4, v4) = (add(t.v, v3, h), force(add(t.r, r3, h), qc));
            let sum = |a: P, b: P, c: P, d: P| add(add(add(a, b, 2.0), c, 2.0), d, 1.0);
            t.r = add(t.r, sum(r1, r2, r3, r4), h / 6.0);
            t.v = add(t.v, sum(v1, v2, v3, v4), h / 6.0);
            t.close = t.close.min(chord(from, sub(qc, t.r)));
            t.steps += 1.0;
        }
        qa = qc;
        if (k + 1) % per == 0 && outs.contains(&((k + 1) / per)) {
            out.push(t.clone());
        }
    }
    out
}

/// Columns of the extrapolation: order 16.
const COLUMNS: usize = 8;

/// The tracer relative to the moon and the moon relative to the planet, so no
/// digits are lost near the moon.
type Pair = [f64; 4];

/// `ball2`: the moon's radius, squared.
fn pair_force(m: f64, ball2: f64, y: &Pair) -> Pair {
    let (r2, q2, s2) = (
        (y[0] + y[2]).powi(2) + (y[1] + y[3]).powi(2),
        y[2] * y[2] + y[3] * y[3],
        (y[0] * y[0] + y[1] * y[1]).max(ball2),
    );
    let (a, b, c) = (
        1.0 / (r2 * r2.sqrt()),
        1.0 / (q2 * q2.sqrt()),
        m / (s2 * s2.sqrt()),
    );
    [
        -(y[0] + y[2]) * a + y[2] * b - y[0] * c,
        -(y[1] + y[3]) * a + y[3] * b - y[1] * c,
        -(1.0 + m) * y[2] * b,
        -(1.0 + m) * y[3] * b,
    ]
}

/// One step of Störmer's rule with 1 to [`COLUMNS`] substeps, extrapolated to zero step.
fn extrapolated(m: f64, ball2: f64, y: &Pair, v: &Pair, h: f64) -> (Pair, Pair) {
    let a0 = pair_force(m, ball2, y);
    let mut table = [[0.0f64; 8]; COLUMNS];
    for j in 0..COLUMNS {
        let n = (j + 1) as f64;
        let s = h / n;
        let mut x = *y;
        let mut d: Pair = std::array::from_fn(|i| s * (v[i] + 0.5 * s * a0[i]));
        for i in 0..4 {
            x[i] += d[i];
        }
        for _ in 1..=j {
            let a = pair_force(m, ball2, &x);
            for i in 0..4 {
                d[i] += s * s * a[i];
                x[i] += d[i];
            }
        }
        let a = pair_force(m, ball2, &x);
        table[j] = std::array::from_fn(|i| {
            if i < 4 {
                x[i]
            } else {
                d[i - 4] / s + 0.5 * s * a[i - 4]
            }
        });
        // Neville's rule in the square of the substep.
        for l in (0..j).rev() {
            let ratio = (n / (l + 1) as f64).powi(2) - 1.0;
            for i in 0..8 {
                table[l][i] = table[l + 1][i] + (table[l + 1][i] - table[l][i]) / ratio;
            }
        }
    }
    let y = &table[0];
    ([y[0], y[1], y[2], y[3]], [y[4], y[5], y[6], y[7]])
}

fn reference(part: &[(P, P)], moon: Moon, share: f64, ball: f64, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let dt = engine_dt();
    let mut rows = vec![vec![]; outs.len()];
    for mut t in fresh(part) {
        let (q, u) = moon.at(0.0);
        let (s, w) = (sub(t.r, q), sub(t.v, u));
        let (mut y, mut v): (Pair, Pair) = ([s[0], s[1], q[0], q[1]], [w[0], w[1], u[0], u[1]]);
        let mut now = 0.0;
        for (o, &k) in outs.iter().enumerate() {
            let to = k as f64 * dt;
            while now < to {
                let (s, w) = ([y[0], y[1]], [v[0], v[1]]);
                let ball2 = (ball * moon.hill() * norm([y[2], y[3]])).powi(2);
                // Inside a ball the time scale stays that of its surface.
                let d = norm(s).max(ball2.sqrt());
                // The moon goes on circling when the tracer is far out.
                let out = norm(add(s, [y[2], y[3]], 1.0));
                let local = out.min(norm([y[2], y[3]])).powf(1.5);
                let near = (d.powi(3) / moon.m).sqrt().min(d / norm(w));
                let mut h = share * local.min(near);
                let last = now + h >= to;
                if last {
                    h = to - now;
                }
                let (y1, v1) = extrapolated(moon.m, ball2, &y, &v, h);
                // Closest approach along the cubic through both ends.
                let (e, x) = ([y1[0], y1[1]], [v1[0], v1[1]]);
                let mut a = s;
                for i in 1..=8 {
                    let z = i as f64 / 8.0;
                    let (z2, z3) = (z * z, z * z * z);
                    let b = [0, 1].map(|c| {
                        (2.0 * z3 - 3.0 * z2 + 1.0) * s[c]
                            + (z3 - 2.0 * z2 + z) * h * w[c]
                            + (3.0 * z2 - 2.0 * z3) * e[c]
                            + (z3 - z2) * h * x[c]
                    });
                    t.close = t.close.min(chord(a, b));
                    a = b;
                }
                (y, v) = (y1, v1);
                now = if last { to } else { now + h };
                t.steps += 1.0;
                // The moon's own orbit is known exactly.
                let (q, u) = moon.at(now);
                (y[2], y[3], v[2], v[3]) = (q[0], q[1], u[0], u[1]);
                if !y[0].is_finite() {
                    t.flag = FAILED;
                    break;
                }
            }
            t.r = [y[0] + y[2], y[1] + y[3]];
            t.v = [v[0] + v[2], v[1] + v[3]];
            rows[o].push(t);
        }
    }
    rows
}

/// The project's own adaptive reference, as a check on the one above.
fn project(part: &[(P, P)], moon: Moon, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let mut rows = vec![vec![]; outs.len()];
    let sys = Sys {
        gm_p: 1.0,
        gm_m: moon.m,
    };
    let (q, u) = moon.at(0.0);
    let (fp, fm) = (-moon.m / (1.0 + moon.m), 1.0 / (1.0 + moon.m));
    for mut t in fresh(part) {
        let (s, w) = (sub(t.r, q), sub(t.v, u));
        let mut y: Y = [
            q[0] * fp,
            q[1] * fp,
            q[0] * fm,
            q[1] * fm,
            s[0],
            s[1],
            u[0] * fp,
            u[1] * fp,
            u[0] * fm,
            u[1] * fm,
            w[0],
            w[1],
        ];
        let mut it = Integrator::new_relative(sys, Method::Bs { tol: 1e-13 });
        let mut now = 0.0;
        for (o, &k) in outs.iter().enumerate() {
            let to = k as f64 * engine_dt();
            if it.failed.is_none() {
                y = it.integrate(now, &y, to, &mut |_, y| {
                    t.close = t.close.min(y[4].hypot(y[5]));
                });
            }
            now = to;
            if it.failed.is_some() {
                t.flag = FAILED;
            }
            t.r = [y[4] + y[2] - y[0], y[5] + y[3] - y[1]];
            t.v = [y[10] + y[8] - y[6], y[11] + y[9] - y[7]];
            rows[o].push(t);
        }
    }
    rows
}

// ------------------------------------------------------------------ running

fn run(how: &str, start: &[(P, P)], moon: Moon, outs: &[u64]) -> Vec<Vec<Tracer>> {
    let mut words = how.split('-');
    let name = words.next().expect("a method");
    let v: Vec<u64> = words
        .map(|x| x.parse().unwrap_or_else(|_| panic!("bad number in {how}")))
        .collect();
    let part = |x: u64| x as f64 / 100.0;
    let step = |per, open, soft| Wh {
        per,
        open,
        soft,
        ball: 0.0,
    };
    let ball = |ball| Wh {
        ball,
        ..step(16, false, 0.0)
    };
    let short = |v: &[u64]| Near {
        share: part(v[0]),
        reach: v[1] as f64,
        cap: v[2] as u32,
    };
    let about = |v: &[u64]| Swap {
        reach: part(v[0]),
        parts: v[1] as u32,
    };
    parallel(start, |p| match name {
        "engine" => engine(p, moon, 0.0, outs),
        "ball32" => engine(p, moon, part(v[0]), outs),
        "ball" => wh(p, moon, ball(part(v[0])), outs),
        "f64" => wh(p, moon, step(v[0], false, 0.0), outs),
        "open" => wh(p, moon, step(v[0], true, 0.0), outs),
        "soft" => wh(p, moon, step(16, true, part(v[0])), outs),
        "near" => near(p, moon, short(&v), outs),
        "swap" => swap(p, moon, about(&v), outs),
        "swap32" => swap32(p, moon, about(&v), false, outs),
        "all32" => swap32(p, moon, about(&v), true, outs),
        "rk4" => rk4(p, moon, v[0], outs),
        "ref" => reference(p, moon, part(v[0]), 0.0, outs),
        "refball" => reference(p, moon, part(v[0]), part(v[1]), outs),
        "start" => vec![fresh(p); outs.len()],
        "gbs" => project(p, moon, outs),
        _ => panic!("unknown method {how}"),
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, hows, more @ ..] = &args[..] else {
        panic!("OUT HOW[,HOW...] [key=value ...]");
    };
    let list = |key: &str, default: &str| -> Vec<String> {
        let given = more.iter().find_map(|a| a.strip_prefix(&format!("{key}=")));
        let words = given.unwrap_or(default).split(',');
        words.map(String::from).collect()
    };
    let num = |s: &String| -> f64 { s.parse().unwrap_or_else(|_| panic!("bad number {s}")) };
    let n = num(&list("n", "8000")[0]) as usize;
    let seeds = list("seeds", "301,302,303,304,305");
    let periods: Vec<f64> = list("periods", "20,100").iter().map(num).collect();
    let outs: Vec<u64> = periods
        .iter()
        .map(|p| (p * TAU / engine_dt()).round() as u64)
        .collect();
    let start: Vec<(P, P)> = seeds.iter().flat_map(|s| ring(n, num(s) as u64)).collect();
    std::fs::create_dir_all(dir).expect("output folder");
    for setup in list("setups", "home,parked,throw,drop,steep") {
        let known = SETUPS.iter().find(|s| s.0 == setup);
        let (a, e) = known.map_or_else(
            || {
                let (a, e) = setup.split_once('+').expect("a setup's name, or A+E");
                (num(&a.into()), num(&e.into()))
            },
            |s| (s.1, s.2),
        );
        for mass in list("masses", "1e-7,1e-6,3e-6,1e-5,3e-5,1e-4,3e-4") {
            let moon = Moon {
                m: num(&mass),
                a,
                e,
            };
            for how in hows.split(',') {
                let clock = Instant::now();
                let rows = run(how, &start, moon, &outs);
                let mut bytes = vec![];
                for x in [outs.len(), seeds.len(), n] {
                    bytes.extend((x as f64).to_le_bytes());
                }
                bytes.extend(periods.iter().flat_map(|p| p.to_le_bytes()));
                for t in rows.iter().flatten() {
                    let all = [t.r[0], t.r[1], t.v[0], t.v[1], t.close, t.flag, t.steps];
                    bytes.extend(all.iter().flat_map(|x| x.to_le_bytes()));
                }
                let file = format!("{dir}/{setup}_{mass}_{how}.bin");
                std::fs::write(&file, bytes).expect("write");
                let [all, slowest, any] = GROUPS.each_ref().map(|x| x.swap(0, Ordering::Relaxed));
                print!("{file} {:.1} s", clock.elapsed().as_secs_f64());
                if all > 0 {
                    let share = |x| x as f64 / all as f64;
                    print!(
                        "  groups of {GROUP}: slowest {:.3} steps, near in {:.4} of steps",
                        share(slowest),
                        share(any)
                    );
                }
                let [solves, taken] = SOLVES.each_ref().map(|x| x.swap(0, Ordering::Relaxed));
                if solves > 0 {
                    print!("  {:.2} iterations a solve", taken as f64 / solves as f64);
                }
                println!();
            }
        }
    }
}
