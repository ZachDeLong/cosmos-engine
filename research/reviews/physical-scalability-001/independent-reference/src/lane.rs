//! The lane-protocol sample, matched epochs, and the runs being compared.
//!
//! Problem definition (fixture, subset rule, epochs, moon period) comes from
//! cosmos-core and cosmos-reference so that every run starts from bit-
//! identical initial conditions. The CPU f64 Wisdom–Holman runs call the
//! existing `WhTracers` unchanged: they are the thing under test.

use crate::integrate::{Clock, Megno, Method, Stepper, advance_to};
use crate::orbit::{Elements, elements};
use crate::problem::{Binary, Restricted, System};
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, Scenario, ring_fixture};
use cosmos_reference::comparison::moon_period;
use cosmos_reference::lanes;
use cosmos_reference::wh::WhTracers;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub const SEED: u64 = 20261217;
pub const N_FULL: usize = 1_000_000;
/// Protocol snapshots in base moon periods (ring-lanes-protocol.md).
pub const SNAPS: [f64; 6] = [500.0, 1000.37, 2000.0, 4000.61, 8000.0, 8000.29];
/// Supplementary resonance band (not in the A6 subset): tracers nearest 2:1.
pub const SUPPLEMENT_21: usize = 48;

#[derive(Clone, Debug)]
pub struct Tracer {
    /// Index into the 10⁶-tracer fixture.
    pub slot: usize,
    pub band: &'static str,
    pub r0: f64,
    /// Barycentric initial state, exactly as in the fixture.
    pub x0: [f64; 3],
    pub v0: [f64; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Epoch {
    pub periods: f64,
    /// Step index at the protocol's 16-steps-per-inner-orbit Δt.
    pub step16: u64,
    /// Exact output time t = step16 · Δt₁₆ (the WH and GPU sampling time).
    pub t: f64,
}

pub struct Setup {
    pub tracers: Vec<Tracer>,
    pub dt16: f64,
    pub epochs: Vec<Epoch>,
    pub fixture: Scenario,
    pub bin: Binary,
}

fn v3(v: cosmos_core::Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The A6 subset (96 nearest 3:2, 96 nearest 4:3, 64 controls) followed by
/// the 2:1 supplement.
pub fn setup() -> Setup {
    let full = ring_fixture(N_FULL, SEED, true);
    let p = full.state.massive.pos[0];
    let r0: Vec<f64> = full.state.tracers.pos.iter().map(|x| (*x - p).norm()).collect();
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let res = lanes::resonances();
    let at = |n: &str| lanes::resonance_radius(res.iter().find(|x| x.name == n).unwrap(), 1.0, q);
    let mut slots = lanes::subset(&r0, &[(at("3:2"), 96), (at("4:3"), 96)], 64, 1.0, q, 0.01);
    // 2:1 supplement: nearest by initial radius, stable order, excluding
    // anything already chosen.
    let mut idx: Vec<usize> = (0..r0.len()).collect();
    let t21 = at("2:1");
    idx.sort_by(|&a, &b| (r0[a] - t21).abs().total_cmp(&(r0[b] - t21).abs()).then(a.cmp(&b)));
    let extra: Vec<(usize, &'static str)> = idx
        .into_iter()
        .filter(|i| !slots.iter().any(|s| s.0 == *i))
        .take(SUPPLEMENT_21)
        .map(|i| (i, "2:1"))
        .collect();
    slots.extend(extra);
    let tracers = slots
        .iter()
        .map(|&(slot, band)| Tracer {
            slot,
            band,
            r0: r0[slot],
            x0: v3(full.state.tracers.pos[slot]),
            v0: v3(full.state.tracers.vel[slot]),
        })
        .collect();
    let dt16 = full.period / 16.0;
    let epochs = SNAPS
        .iter()
        .map(|&periods| {
            let step16 = (periods * moon_period() / dt16).round() as u64;
            Epoch {
                periods,
                step16,
                t: step16 as f64 * dt16,
            }
        })
        .collect();
    let m = &full.state.massive;
    let bin = Binary::circular(m.mass[0], m.mass[1], RING_MOON_A);
    Setup {
        tracers,
        dt16,
        epochs,
        fixture: full,
        bin,
    }
}

/// A planet-centred state and its elements at one epoch.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub r: [f64; 3],
    pub v: [f64; 3],
    pub el: Elements,
    /// ⟨Y⟩ and FTLE (reference runs with the tangent vector only).
    pub megno: f64,
    pub ftle: f64,
    /// Linearised sensitivity of a: |δa(t)|/a per unit |δ(0)| along the
    /// fixed initial tangent direction (NaN without the tangent vector).
    pub amp_a: f64,
}

#[derive(Clone, Debug)]
pub struct TracerRun {
    pub samples: Vec<Sample>,
    pub steps: u64,
    pub rejected: u64,
    pub extra: u64,
    pub evals: u64,
    pub min_dt: f64,
    pub max_dt: f64,
    pub wall_s: f64,
}

fn planet_centred(bin: &Binary, t: f64, x: &[f64], v: &[f64]) -> ([f64; 3], [f64; 3]) {
    let (p, _) = bin.positions(t);
    let (vp, _) = bin.velocities(t);
    (
        [x[0] - p[0], x[1] - p[1], x[2] - p[2]],
        [v[0] - vp[0], v[1] - vp[1], v[2] - vp[2]],
    )
}

/// Integrate one tracer with an independent method through `epochs`.
pub fn reference_tracer(bin: Binary, tr: &Tracer, method: Method, epochs: &[f64], tangent: bool) -> TracerRun {
    let start = Instant::now();
    let sys = Restricted::new(bin, tangent);
    let dim = sys.dim();
    let mut x = vec![0.0; dim];
    let mut v = vec![0.0; dim];
    x[..3].copy_from_slice(&tr.x0);
    v[..3].copy_from_slice(&tr.v0);
    let mut megno = None;
    if tangent {
        // Fixed, deterministic initial tangent vector in the orbital plane.
        let d = [0.6, 0.3, 0.0, 0.2, -0.5, 0.0];
        let norm = d.iter().map(|z| z * z).sum::<f64>().sqrt();
        for k in 0..3 {
            x[3 + k] = d[k] / norm;
            v[3 + k] = d[3 + k] / norm;
        }
        megno = Some(Megno::start(1.0));
    }
    let period = std::f64::consts::TAU * (tr.r0.powi(3) / bin.gm_p).sqrt();
    let mut st = Stepper::new(method, dim, period / 50.0);
    let mut clock = Clock::default();
    let mut samples = Vec::with_capacity(epochs.len());
    for &te in epochs {
        advance_to(&mut st, &sys, &mut clock, &mut x, &mut v, te, |st, t, x, v| {
            if let Some(m) = megno.as_mut() {
                let da = sys.tangent_accel(t, x);
                let (dx, dv) = (&x[3..6], &v[3..6]);
                let n2: f64 = dx.iter().chain(dv.iter()).map(|z| z * z).sum();
                let rate = (0..3).map(|k| dx[k] * dv[k] + dv[k] * da[k]).sum::<f64>() / n2;
                m.update(t, rate);
                if n2 > 1e16 {
                    let f = 1.0 / n2.sqrt();
                    for k in 3..6 {
                        x[k] *= f;
                        v[k] *= f;
                    }
                    st.scale_components(3..6, f);
                    m.log_scale += 0.5 * n2.ln();
                }
            }
        });
        let (r, vv) = planet_centred(&bin, te, &x, &v);
        let el = elements(bin.gm_p, r, vv);
        let (mean_y, ftle, amp_a) = match &megno {
            Some(m) => {
                let n: f64 = x[3..6].iter().chain(v[3..6].iter()).map(|z| z * z).sum::<f64>().sqrt();
                // δ(1/a) = −2 (r·δr)/r³ − 2 (v·δv)/μ, so
                // δa = a² [2 (r·δr)/r³ + 2 (v·δv)/μ]; the prescribed planet
                // motion leaves the tangent vector frame-independent.
                let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
                let rdr: f64 = (0..3).map(|k| r[k] * x[3 + k]).sum();
                let vdv: f64 = (0..3).map(|k| vv[k] * v[3 + k]).sum();
                let da = el.a * el.a * (2.0 * rdr / (rn * rn * rn) + 2.0 * vdv / bin.gm_p);
                (m.mean_y(), m.ftle(n), (da.abs() / el.a) * m.log_scale.exp())
            }
            None => (f64::NAN, f64::NAN, f64::NAN),
        };
        samples.push(Sample {
            r,
            v: vv,
            el,
            megno: mean_y,
            ftle,
            amp_a,
        });
    }
    let (steps, rejected, extra) = st.counters();
    let (min_dt, max_dt) = st.dt_range();
    TracerRun {
        samples,
        steps,
        rejected,
        extra,
        evals: sys.evals(),
        min_dt,
        max_dt,
        wall_s: start.elapsed().as_secs_f64(),
    }
}

/// Reference runs for many tracers on `threads` worker threads.
pub fn reference_all(
    bin: Binary,
    tracers: &[Tracer],
    method: Method,
    epochs: &[f64],
    tangent: bool,
    threads: usize,
) -> Vec<TracerRun> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<TracerRun>>> = Mutex::new(vec![None; tracers.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= tracers.len() {
                        break;
                    }
                    let r = reference_tracer(bin, &tracers[i], method, epochs, tangent);
                    out.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|r| r.unwrap()).collect()
}

/// The existing CPU f64 Wisdom–Holman integrator at Δt₁₆/refine, sampled at
/// step16·refine (the identical time, since refine is a power of two).
pub fn wh_all(setup: &Setup, tracers: &[Tracer], refine: u64, epochs: &[Epoch], threads: usize) -> (Vec<TracerRun>, f64) {
    assert!(refine.is_power_of_two());
    let start = Instant::now();
    let chunks: Vec<Vec<usize>> = {
        let k = threads.max(1).min(tracers.len().max(1));
        (0..k)
            .map(|c| (0..tracers.len()).filter(|i| i % k == c).collect())
            .collect()
    };
    let results: Mutex<Vec<Option<TracerRun>>> = Mutex::new(vec![None; tracers.len()]);
    std::thread::scope(|s| {
        for chunk in &chunks {
            let results = &results;
            s.spawn(move || {
                let mut sc = setup.fixture.clone();
                let t = &setup.fixture.state.tracers;
                sc.state.tracers.id = chunk.iter().map(|&i| t.id[tracers[i].slot]).collect();
                sc.state.tracers.pos = chunk.iter().map(|&i| t.pos[tracers[i].slot]).collect();
                sc.state.tracers.vel = chunk.iter().map(|&i| t.vel[tracers[i].slot]).collect();
                let dt = setup.dt16 / refine as f64;
                let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("wh");
                let mut per: Vec<Vec<Sample>> = vec![Vec::new(); chunk.len()];
                for ep in epochs {
                    let target = ep.step16 * refine;
                    while wh.step < target {
                        wh.step();
                    }
                    assert_eq!(wh.time(), ep.t, "matched epoch");
                    for (j, p) in per.iter_mut().enumerate() {
                        let r = v3(wh.r[j]);
                        let v = v3(wh.v[j]);
                        p.push(Sample {
                            r,
                            v,
                            el: elements(RING_PLANET_MASS, r, v),
                            megno: f64::NAN,
                            ftle: f64::NAN,
                            amp_a: f64::NAN,
                        });
                    }
                }
                let mut res = results.lock().unwrap();
                for (j, &i) in chunk.iter().enumerate() {
                    res[i] = Some(TracerRun {
                        samples: per[j].clone(),
                        steps: wh.step,
                        rejected: 0,
                        extra: wh.kepler_failures,
                        evals: wh.step,
                        min_dt: dt,
                        max_dt: dt,
                        wall_s: 0.0,
                    });
                }
            });
        }
    });
    let wall = start.elapsed().as_secs_f64();
    (results.into_inner().unwrap().into_iter().map(|r| r.unwrap()).collect(), wall)
}
