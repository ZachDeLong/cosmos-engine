//! Export the engine's side of the REBOUND comparison
//! (research/notes/rebound-comparison.md, exploratory).
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example rebound_export -- OUT_DIR SEED N LAST_STEP
//! ```
//!
//! Writes little-endian f64 arrays: the exact initial state, and
//! planet-centred (x, y, vx, vy) at each output step from the shipped f32
//! path (`RingSim`, frozen `wh_polar`), its massless-moon control, the f64
//! method at 16, 32 and 64 steps per inner orbit, the f64 method started
//! from the engine's rounded initial state, and the project's RK4 reference
//! (first ten outputs, EXP-044's 1,024-tracer sample). Requires a GPU.

use cosmos_core::Vec3;
use cosmos_core::replay::Header;
use cosmos_core::scenario::Scenario;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_gpu::wh::{polar_decode_fresh, polar_init};
use cosmos_reference::comparison::{self, Method, closest_approach};
use cosmos_reference::wh::WhTracers;
use std::path::{Path, PathBuf};

/// Steps per output inside the qualified range, as in EXP-044.
const M: u64 = 39;
const SAMPLE: usize = 1024;
/// RK4 steps per engine step, as in EXP-044.
const REF_FACTOR: u64 = 128;
/// Later outputs: about 20, 50, 100, 200, 500, 1,000 and 2,000 periods.
const LATER: [u64; 7] = [785, 1961, 3923, 7845, 19613, 39226, 78452];

fn write(dir: &Path, name: &str, v: &[f64]) {
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(dir.join(format!("{name}.f64")), bytes).expect("write");
    eprintln!("{name}: {} values", v.len());
}

fn push(out: &mut Vec<f64>, r: &[Vec3], v: &[Vec3]) {
    for (r, v) in r.iter().zip(v) {
        assert!(r.z == 0.0 && v.z == 0.0, "planar ring");
        out.extend_from_slice(&[r.x, r.y, v.x, v.y]);
    }
}

fn gpu(dir: &Path, name: &str, ctx: &GpuContext, sc: &Scenario, dt: f64, at: &[u64], moon: bool) {
    let c = &ctx.client;
    let mut sim = RingSim::new(ctx, sc, dt, 3.0 * hill_radius(1e-5, 1.0)).expect("ring");
    if !moon {
        sim.set_moon_gm(0.0).expect("massless moon");
    }
    let params = sim.read_params(c);
    let (mut cart, mut polar) = (Vec::new(), Vec::new());
    for &k in at {
        while sim.step < k {
            sim.advance(c, (k - sim.step).min(1024));
        }
        let (p, v) = sim.read_outputs(c);
        for (p, v) in p.iter().zip(&v) {
            cart.extend([p[0], p[1], v[0], v[1]].map(f64::from));
        }
        // Radius and velocity from the stored state, without the rounding
        // of the drawable Cartesian outputs.
        for (s, q) in sim.read_state(c).iter().zip(&params) {
            let [dr, u, w, _] = s.map(f64::from);
            let (r0, vc) = (f64::from(q[0]), f64::from(q[1]));
            polar.extend_from_slice(&[r0 * (1.0 + dr), vc * u, vc * (1.0 + w)]);
        }
    }
    eprintln!("{name}: {:?}", sim.summary(c));
    write(dir, name, &cart);
    write(dir, &format!("{name}_polar"), &polar);
}

/// The f64 method at `sub` steps per engine step, optionally from the
/// engine's rounded start.
fn wh(dir: &Path, name: &str, sc: &Scenario, dt: f64, at: &[u64], sub: u64, rounded: bool) {
    let mut wh = WhTracers::new(&sc.state, &sc.force, dt / sub as f64).expect("WH");
    if rounded {
        let (st, pa, cl) = polar_init(&wh, dt).expect("planar");
        for i in 0..wh.r.len() {
            let f = |a: &[f32]| [a[4 * i], a[4 * i + 1], a[4 * i + 2], a[4 * i + 3]];
            let (r, v) = polar_decode_fresh(f(&st), f(&pa), [cl[2 * i], cl[2 * i + 1]]);
            (wh.r[i], wh.v[i]) = (r, v);
        }
    }
    let rel = |wh: &WhTracers| -> Vec<Vec3> {
        let m = wh.perturber_relative().expect("moon");
        wh.r.iter().map(|r| *r - m).collect()
    };
    let watch = sub == 1 && !rounded;
    let mut prev = rel(&wh);
    let mut near = vec![f64::INFINITY; wh.r.len()];
    let (mut out, mut closest) = (Vec::new(), Vec::new());
    for &k in at {
        while wh.step < k * sub {
            wh.step();
            if watch {
                let now = rel(&wh);
                for i in 0..near.len() {
                    near[i] = near[i].min(closest_approach(prev[i], now[i]));
                }
                prev = now;
            }
        }
        push(&mut out, &wh.r, &wh.v);
        closest.extend_from_slice(&near);
    }
    assert_eq!(wh.kepler_failures, 0);
    write(dir, name, &out);
    if watch {
        write(dir, "closest", &closest);
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [dir, seed, n, last] = &a[..] else {
        panic!("usage: rebound_export OUT_DIR SEED N LAST_STEP")
    };
    let (dir, seed) = (PathBuf::from(dir), seed.parse().expect("seed"));
    let (n, last): (usize, u64) = (n.parse().expect("N"), last.parse().expect("step"));
    std::fs::create_dir_all(&dir).expect("output directory");

    let (header, sc) = Header::ring_scenario(seed, n as u64).expect("standard ring");
    let dt = header.dt;
    let at: Vec<u64> = (1..=10)
        .map(|k| k * M)
        .chain(LATER)
        .filter(|&k| k <= last)
        .collect();

    let (m, t) = (&sc.state.massive, &sc.state.tracers);
    let bodies = m.pos.iter().zip(&m.vel).chain(t.pos.iter().zip(&t.vel));
    let init: Vec<f64> = bodies
        .flat_map(|(r, v)| [r.x, r.y, v.x, v.y])
        .chain(m.mass.iter().copied())
        .collect();
    write(&dir, "init", &init);
    let steps: Vec<f64> = [dt]
        .into_iter()
        .chain(at.iter().map(|&k| k as f64))
        .collect();
    write(&dir, "steps", &steps);

    let ctx = GpuContext::new().expect("GPU");
    eprintln!("{}", ctx.adapter_summary());
    gpu(&dir, "f32", &ctx, &sc, dt, &at, true);
    gpu(&dir, "f32_control", &ctx, &sc, dt, &at, false);
    std::thread::scope(|s| {
        let (dir, sc, at) = (&dir, &sc, &at[..]);
        s.spawn(move || wh(dir, "wh16", sc, dt, at, 1, false));
        s.spawn(move || wh(dir, "wh16_rounded_start", sc, dt, at, 1, true));
        s.spawn(move || wh(dir, "wh32", sc, dt, at, 2, false));
        s.spawn(move || wh(dir, "wh64", sc, dt, at, 4, false));
        s.spawn(move || {
            let mut few = sc.clone();
            let t = &mut few.state.tracers;
            let k = SAMPLE.min(n);
            let pick = |v: &[Vec3]| (0..k).map(|i| v[i * n / k]).collect::<Vec<_>>();
            (t.pos, t.vel) = (pick(&t.pos), pick(&t.vel));
            t.id = (0..k).map(|i| t.id[i * n / k]).collect();
            let total = (10 * M) as f64 * dt;
            let r = comparison::run(Method::Rk4, &few, 10 * M * REF_FACTOR, 10, total, None);
            let mut out = Vec::new();
            for (p, v) in r.pos.iter().zip(&r.vel).skip(1) {
                push(&mut out, p, v);
            }
            write(dir, "rk4", &out);
        });
    });
}
