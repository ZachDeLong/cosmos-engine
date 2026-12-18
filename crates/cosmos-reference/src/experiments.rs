//! Measurement routines shared by the acceptance tests and the benchmark, so
//! that both report exactly the same numbers.

use crate::diagnostics::diagnostics;
use crate::forces::{accel_gather_reverse, accel_pairwise};
use crate::integrate::{Leapfrog, Rk4};
use crate::kepler::{KeplerError, KeplerOrbit};
use cosmos_core::hash::state_hash;
use cosmos_core::scenario::{self, Scenario};
use cosmos_core::{Softening, State, Vec3};

/// What the binary's relative vector r₂ − r₁ is compared against.
#[derive(Clone, Copy, Debug)]
pub enum BinaryReference {
    /// (cos t, sin t, 0): the plan's acceptance circle.
    UnitCircle,
    /// Analytic Kepler orbit built from the initial state.
    Kepler(KeplerOrbit),
}

impl BinaryReference {
    fn at(&self, t: f64) -> Result<Vec3, KeplerError> {
        match self {
            BinaryReference::UnitCircle => Ok(Vec3::new(t.cos(), t.sin(), 0.0)),
            BinaryReference::Kepler(o) => o.position(t),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BinaryMetrics {
    pub steps_per_period: u64,
    pub periods: u64,
    pub dt: f64,
    /// Peak |r(t) − r_ref(t)| over every step, in units of the semi-major axis.
    pub max_pos_err: f64,
    /// Peak |θ(t) − θ_ref(t)| with both angles unwrapped continuously, radians.
    pub max_phase_err: f64,
    pub peak_rel_energy_err: f64,
    pub peak_rel_lz_err: f64,
    /// Peak |barycentre position| (it starts at the origin, at rest).
    pub max_com_drift: f64,
    pub all_finite: bool,
    pub force_evals: u64,
}

/// Signed angle from `a` to `b` about +z.
fn turn(a: Vec3, b: Vec3) -> f64 {
    let c = a.x * b.y - a.y * b.x;
    let d = a.x * b.x + a.y * b.y;
    c.atan2(d)
}

/// Integrate a two-body scenario with leapfrog and compare every step.
pub fn binary_run(
    sc: &Scenario,
    reference: BinaryReference,
    steps_per_period: u64,
    periods: u64,
) -> Result<BinaryMetrics, KeplerError> {
    assert_eq!(sc.state.massive.len(), 2);
    let dt = sc.period / steps_per_period as f64;
    let n_steps = steps_per_period * periods;
    let d0 = diagnostics(&sc.state.massive, &sc.force);
    let e0 = d0.energy;
    let lz0 = d0.angular_momentum.z;

    let mut s = sc.state.clone();
    let mut lf = Leapfrog::new();
    let rel = |s: &State| s.massive.pos[1] - s.massive.pos[0];

    let mut prev = rel(&s);
    let mut prev_ref = reference.at(0.0)?;
    let mut theta = 0.0;
    let mut theta_ref = 0.0;

    let mut m = BinaryMetrics {
        steps_per_period,
        periods,
        dt,
        max_pos_err: (prev - prev_ref).norm(),
        max_phase_err: 0.0,
        peak_rel_energy_err: 0.0,
        peak_rel_lz_err: 0.0,
        max_com_drift: d0.com_pos.norm(),
        all_finite: true,
        force_evals: 0,
    };

    for k in 1..=n_steps {
        lf.step(&mut s, &sc.force, dt);
        let t = k as f64 * dt;
        if !s.is_finite() {
            m.all_finite = false;
            break;
        }
        let r = rel(&s);
        let r_ref = reference.at(t)?;
        theta += turn(prev, r);
        theta_ref += turn(prev_ref, r_ref);
        prev = r;
        prev_ref = r_ref;

        let d = diagnostics(&s.massive, &sc.force);
        m.max_pos_err = m.max_pos_err.max((r - r_ref).norm());
        m.max_phase_err = m.max_phase_err.max((theta - theta_ref).abs());
        m.peak_rel_energy_err = m.peak_rel_energy_err.max(((d.energy - e0) / e0).abs());
        m.peak_rel_lz_err = m
            .peak_rel_lz_err
            .max(((d.angular_momentum.z - lz0) / lz0).abs());
        m.max_com_drift = m.max_com_drift.max(d.com_pos.norm());
    }
    m.force_evals = lf.force_evals;
    Ok(m)
}

pub fn circular_binary_run(steps_per_period: u64, periods: u64) -> BinaryMetrics {
    binary_run(
        &scenario::circular_binary(),
        BinaryReference::UnitCircle,
        steps_per_period,
        periods,
    )
    .expect("unit circle reference cannot fail")
}

pub fn eccentric_binary_run(
    e: f64,
    steps_per_period: u64,
    periods: u64,
) -> Result<BinaryMetrics, KeplerError> {
    let sc = scenario::eccentric_binary(e);
    let r = sc.state.massive.pos[1] - sc.state.massive.pos[0];
    let v = sc.state.massive.vel[1] - sc.state.massive.vel[0];
    let mu = sc.force.g() * sc.state.massive.total_mass();
    let orbit = KeplerOrbit::from_state(mu, r, v)?;
    binary_run(
        &sc,
        BinaryReference::Kepler(orbit),
        steps_per_period,
        periods,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapshotMetrics {
    pub n: usize,
    pub seed: u64,
    pub softening_eps: f64,
    pub state_hash: u64,
    pub energy: f64,
    /// 2K / |W|; 1 for a system in virial equilibrium.
    pub virial_ratio: f64,
    /// max over bodies of |a_pairwise − a_reverse| / |a_pairwise|.
    pub max_order_rel_diff: f64,
    /// |Σ mᵢ aᵢ| / Σ mᵢ |aᵢ| — zero for exact pairwise symmetry.
    pub net_force_residual_pairwise: f64,
    pub net_force_residual_reverse: f64,
}

pub fn plummer_snapshot(n: usize, seed: u64, softening: Softening) -> SnapshotMetrics {
    let sc = scenario::plummer(n, seed, softening);
    let m = &sc.state.massive;
    let mut a1 = vec![Vec3::ZERO; n];
    let mut a2 = vec![Vec3::ZERO; n];
    accel_pairwise(m, &sc.force, &mut a1);
    accel_gather_reverse(m, &sc.force, &mut a2);

    let mut max_rel = 0.0_f64;
    for i in 0..n {
        max_rel = max_rel.max((a1[i] - a2[i]).norm() / a1[i].norm());
    }
    let residual = |a: &[Vec3]| {
        let mut net = Vec3::ZERO;
        let mut scale = 0.0;
        for i in 0..n {
            net += a[i] * m.mass[i];
            scale += m.mass[i] * a[i].norm();
        }
        net.norm() / scale
    };
    let d = diagnostics(m, &sc.force);
    SnapshotMetrics {
        n,
        seed,
        softening_eps: softening.eps(),
        state_hash: state_hash(&sc.state),
        energy: d.energy,
        virial_ratio: 2.0 * d.kinetic / d.potential.abs(),
        max_order_rel_diff: max_rel,
        net_force_residual_pairwise: residual(&a1),
        net_force_residual_reverse: residual(&a2),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingConvergenceRow {
    pub steps_per_period: u64,
    /// Max over tracers of |x − x_ref| / r₀ (initial planet-relative radius).
    pub max_tracer_rel_err: f64,
    /// 99th percentile of the same quantity.
    pub p99_tracer_rel_err: f64,
    /// |moon − moon_ref|, in moon-separation units.
    pub moon_err: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingConvergence {
    pub n_tracers: usize,
    pub seed: u64,
    /// Integration length, in inner-edge orbital periods.
    pub periods: u64,
    pub rk4_steps_per_period: u64,
    /// Max tracer position change between RK4 at N and 2N steps per period,
    /// relative to r₀. Bounds the reference's own error.
    pub rk4_self_rel_diff: f64,
    pub rows: Vec<RingConvergenceRow>,
}

fn run_rk4(sc: &Scenario, steps: u64, dt: f64) -> State {
    let mut s = sc.state.clone();
    let mut rk = Rk4::new();
    for _ in 0..steps {
        rk.step(&mut s, &sc.force, dt);
    }
    s
}

/// Leapfrog on the planet–moon–tracer fixture against a converged RK4
/// reference over `periods` inner-edge orbits, at final time.
pub fn ring_convergence(
    n_tracers: usize,
    seed: u64,
    periods: u64,
    leapfrog_steps: &[u64],
    rk4_steps_per_period: u64,
) -> RingConvergence {
    let sc = scenario::ring_fixture(n_tracers, seed, true);
    let p0 = sc.state.massive.pos[0];
    let r0: Vec<f64> = sc
        .state
        .tracers
        .pos
        .iter()
        .map(|x| (*x - p0).norm())
        .collect();

    let ref_n = rk4_steps_per_period * periods;
    let reference = run_rk4(&sc, ref_n, sc.period / rk4_steps_per_period as f64);
    let reference2 = run_rk4(
        &sc,
        2 * ref_n,
        sc.period / (2 * rk4_steps_per_period) as f64,
    );
    let rel_errs = |s: &State| -> Vec<f64> {
        s.tracers
            .pos
            .iter()
            .zip(&reference.tracers.pos)
            .zip(&r0)
            .map(|((a, b), r)| (*a - *b).norm() / r)
            .collect()
    };
    let rk4_self = rel_errs(&reference2).into_iter().fold(0.0, f64::max);

    let rows = leapfrog_steps
        .iter()
        .map(|&spp| {
            let mut s = sc.state.clone();
            let mut lf = Leapfrog::new();
            let dt = sc.period / spp as f64;
            for _ in 0..spp * periods {
                lf.step(&mut s, &sc.force, dt);
            }
            let mut errs = rel_errs(&s);
            errs.sort_by(f64::total_cmp);
            let p99_idx = ((errs.len() as f64 * 0.99).ceil() as usize).clamp(1, errs.len()) - 1;
            RingConvergenceRow {
                steps_per_period: spp,
                max_tracer_rel_err: *errs.last().unwrap(),
                p99_tracer_rel_err: errs[p99_idx],
                moon_err: (s.massive.pos[1] - reference.massive.pos[1]).norm(),
            }
        })
        .collect();

    RingConvergence {
        n_tracers,
        seed,
        periods,
        rk4_steps_per_period,
        rk4_self_rel_diff: rk4_self,
        rows,
    }
}
