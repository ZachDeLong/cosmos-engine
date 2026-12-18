//! Phase 1 integrator comparison on the ring fixture (docs/PLAN.md §3):
//! fixed-step leapfrog against Wisdom–Holman (Kepler drift + kicks), both
//! measured against an independent RK4 reference over ten moon periods with
//! identical initial conditions and output times.
//!
//! Thresholds below were fixed before the first sweep was run.

use crate::integrate::{Leapfrog, Rk4};
use crate::kepler::KeplerOrbit;
use crate::wh::WhTracers;
use cosmos_core::hash::StableHasher;
use cosmos_core::scenario::{self, RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, Scenario, TAU};
use cosmos_core::{State, Vec3, detmath};
use std::time::Instant;

/// Plan §3 smooth-ring gate: p99 position error below this fraction of each
/// tracer's initial radius, at every common output time.
pub const GATE_P99_POS_REL: f64 = 1e-3;
/// The reference's own refinement change must stay below this fraction of
/// the gate.
pub const GATE_REF_FRACTION: f64 = 0.1;
/// Secondary gate: RMS error of the moon-driven displacement (moon run minus
/// no-moon run) relative to the RMS of that displacement in the reference.
pub const GATE_MOON_EFFECT_REL_RMS: f64 = 1e-2;
/// Close-encounter flag radius, in Hill radii of the moon.
pub const ENCOUNTER_HILL_RADII: f64 = 3.0;
/// Tracers with initial radius in this band sample the 2:1 resonance (≈0.63).
pub const RESONANCE_BAND: (f64, f64) = (0.62, 0.645);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Leapfrog,
    WisdomHolman,
    Rk4,
    /// Produced outside this crate (GPU kernels); scored by the same
    /// [`Setup::accuracy`]. [`run`] cannot execute it.
    External(&'static str),
}

impl Method {
    pub fn label(self) -> &'static str {
        match self {
            Method::Leapfrog => "leapfrog",
            Method::WisdomHolman => "wisdom-holman",
            Method::Rk4 => "rk4",
            Method::External(name) => name,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub n_tracers: usize,
    pub seed: u64,
    pub moon_periods: u64,
    pub steps_per_inner_orbit: Vec<u64>,
    pub reference_steps_per_inner_orbit: u64,
}

/// Moon period about the planet (two-body, G = 1).
pub fn moon_period() -> f64 {
    let a = RING_MOON_A;
    TAU * (a * a * a / (RING_PLANET_MASS + RING_MOON_MASS)).sqrt()
}

pub fn hill_radius() -> f64 {
    RING_MOON_A * detmath::cbrt(RING_MOON_MASS / (3.0 * RING_PLANET_MASS))
}

/// One integration: planet-centred tracer states at each output time.
pub struct Run {
    pub method: Method,
    pub with_moon: bool,
    pub n_steps: u64,
    pub dt: f64,
    pub pos: Vec<Vec<Vec3>>,
    pub vel: Vec<Vec<Vec3>>,
    pub encounters: Vec<Encounter>,
    pub kepler: Option<KeplerStats>,
    pub final_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Encounter {
    pub tracer_id: u32,
    pub step: u64,
    pub min_distance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeplerStats {
    pub mean_iterations: f64,
    pub max_iterations: u32,
    pub failures: u64,
    pub drifts: u64,
}

/// Steps for `moon_periods` with about `spp` steps per inner-edge orbit,
/// rounded up to a multiple of the output count so outputs land on steps.
pub fn steps_for(spp: u64, moon_periods: u64, inner_period: f64) -> u64 {
    let t = moon_periods as f64 * moon_period();
    let raw = (t * spp as f64 / inner_period).ceil() as u64;
    raw.div_ceil(moon_periods) * moon_periods
}

/// Closest approach of linear relative motion d0 → d1 over one step. Catches
/// a fast flyby whose endpoints are both far from the moon.
pub fn closest_approach(d0: Vec3, d1: Vec3) -> f64 {
    let dd = d1 - d0;
    let l2 = dd.norm2();
    let s = if l2 > 0.0 {
        (-(d0.dot(dd)) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (d0 + dd * s).norm()
}

fn hash_vectors(h: &mut StableHasher, xs: &[Vec3]) {
    for x in xs {
        h.vec3(*x);
    }
}

/// Planet-centred tracer positions/velocities and moon-relative positions
/// from a barycentric state (leapfrog, RK4).
fn centred(s: &State) -> (Vec<Vec3>, Vec<Vec3>) {
    let p = s.massive.pos[0];
    let v = s.massive.vel[0];
    (
        s.tracers.pos.iter().map(|x| *x - p).collect(),
        s.tracers.vel.iter().map(|x| *x - v).collect(),
    )
}

/// Integrate `sc` with `method` for `n_steps`, recording `n_out` equally
/// spaced outputs (plus t = 0). With `watch` set, every step is checked for
/// close encounters with the moon; checks never change the state.
pub fn run(
    method: Method,
    sc: &Scenario,
    n_steps: u64,
    n_out: u64,
    total_time: f64,
    watch: Option<f64>,
) -> Run {
    assert_eq!(n_steps % n_out, 0);
    let dt = total_time / n_steps as f64;
    let every = n_steps / n_out;
    let with_moon = sc.state.massive.len() == 2;
    let mut pos = Vec::new();
    let mut vel = Vec::new();
    let mut encounters = Vec::new();
    let ids = &sc.state.tracers.id;

    // Moon-relative tracer vectors, for encounter checks.
    let mut prev_rel: Vec<Vec3> = Vec::new();
    let mut check = |rel: Vec<Vec3>, step: u64, prev: &mut Vec<Vec3>| {
        if let Some(radius) = watch {
            if !prev.is_empty() {
                for (i, (a, b)) in prev.iter().zip(&rel).enumerate() {
                    let d = closest_approach(*a, *b);
                    if d < radius {
                        encounters.push(Encounter {
                            tracer_id: ids[i].0,
                            step,
                            min_distance: d,
                        });
                    }
                }
            }
            *prev = rel;
        }
    };

    let mut h = StableHasher::default();
    let kepler = match method {
        Method::External(name) => panic!("{name} runs outside cosmos-reference"),
        Method::Leapfrog | Method::Rk4 => {
            let mut s = sc.state.clone();
            let mut lf = Leapfrog::new();
            let mut rk = Rk4::new();
            let (p, v) = centred(&s);
            pos.push(p);
            vel.push(v);
            let moon_rel = |s: &State| -> Vec<Vec3> {
                let m = s.massive.pos[1];
                s.tracers.pos.iter().map(|x| *x - m).collect()
            };
            if with_moon {
                check(moon_rel(&s), 0, &mut prev_rel);
            }
            for k in 1..=n_steps {
                match method {
                    Method::Leapfrog => lf.step(&mut s, &sc.force, dt),
                    _ => rk.step(&mut s, &sc.force, dt),
                }
                if with_moon && watch.is_some() {
                    check(moon_rel(&s), k, &mut prev_rel);
                }
                if k % every == 0 {
                    let (p, v) = centred(&s);
                    pos.push(p);
                    vel.push(v);
                }
            }
            hash_vectors(&mut h, &s.tracers.pos);
            hash_vectors(&mut h, &s.tracers.vel);
            None
        }
        Method::WisdomHolman => {
            let mut wh = WhTracers::new(&sc.state, &sc.force, dt).expect("WH setup");
            pos.push(wh.r.clone());
            vel.push(wh.v.clone());
            let moon_rel = |wh: &WhTracers| -> Option<Vec<Vec3>> {
                wh.perturber_relative()
                    .map(|m| wh.r.iter().map(|x| *x - m).collect())
            };
            if let Some(r) = moon_rel(&wh) {
                check(r, 0, &mut prev_rel);
            }
            for k in 1..=n_steps {
                wh.step();
                if watch.is_some()
                    && let Some(r) = moon_rel(&wh)
                {
                    check(r, k, &mut prev_rel);
                }
                if k % every == 0 {
                    pos.push(wh.r.clone());
                    vel.push(wh.v.clone());
                }
            }
            hash_vectors(&mut h, &wh.r);
            hash_vectors(&mut h, &wh.v);
            Some(KeplerStats {
                mean_iterations: wh.kepler_iterations as f64 / wh.drifts.max(1) as f64,
                max_iterations: wh.kepler_max_iterations,
                failures: wh.kepler_failures,
                drifts: wh.drifts,
            })
        }
    };
    Run {
        method,
        with_moon,
        n_steps,
        dt,
        pos,
        vel,
        encounters,
        kepler,
        final_hash: h.finish(),
    }
}

impl Run {
    /// The same run restricted to the tracers at `idx` (encounters filtered
    /// to those tracers by ID).
    pub fn subset(&self, idx: &[usize], ids: &[u32]) -> Run {
        let keep: std::collections::HashSet<u32> = idx.iter().map(|&i| ids[i]).collect();
        Run {
            method: self.method,
            with_moon: self.with_moon,
            n_steps: self.n_steps,
            dt: self.dt,
            pos: self
                .pos
                .iter()
                .map(|p| idx.iter().map(|&i| p[i]).collect())
                .collect(),
            vel: self
                .vel
                .iter()
                .map(|v| idx.iter().map(|&i| v[i]).collect())
                .collect(),
            encounters: self
                .encounters
                .iter()
                .filter(|e| keep.contains(&e.tracer_id))
                .copied()
                .collect(),
            kepler: self.kepler,
            final_hash: self.final_hash,
        }
    }
}

impl Reference {
    /// Use two runs of any method (e.g. CPU f64 WH) as the comparison target.
    pub fn from_runs(moon: Run, control: Run) -> Self {
        Reference {
            moon,
            control,
            self_rel_diff: 0.0,
            moon_effect_rms_final: f64::NAN,
            control_p99_vs_kepler: f64::NAN,
        }
    }
}

fn percentile(mut v: Vec<f64>, q: f64) -> f64 {
    // NaN sorts last under total_cmp, so failures surface as the maximum.
    v.sort_by(f64::total_cmp);
    let i = ((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1;
    v[i]
}

fn wrapped_angle(a: Vec3, b: Vec3) -> f64 {
    let c = a.x * b.y - a.y * b.x;
    let d = a.x * b.x + a.y * b.y;
    c.atan2(d).abs()
}

/// Accuracy of one moon run (and its no-moon control) against the reference.
#[derive(Clone, Debug)]
pub struct Accuracy {
    /// Worst output time's p99 of |Δr| / r₀.
    pub p99_pos_rel: f64,
    pub max_pos_rel: f64,
    /// Same, restricted to the resonance band.
    pub p99_pos_rel_resonance: f64,
    /// Worst output time's p99 of |Δv| / v_circ(r₀).
    pub p99_vel_rel: f64,
    pub max_vel_rel: f64,
    pub max_phase_rad: f64,
    /// Tracers over the position gate at any output, and the first few IDs.
    pub failed_tracers: usize,
    pub failed_ids: Vec<u32>,
    /// Worst output's RMS error of the moon-driven displacement (moon run −
    /// no-moon run) relative to the reference displacement's RMS.
    pub moon_effect_pos_rel_rms: f64,
    pub moon_effect_vel_rel_rms: f64,
    /// No-moon control against the exact Kepler orbit of each tracer.
    pub control_p99_pos_rel: f64,
    pub control_max_pos_rel: f64,
    pub non_finite: bool,
}

pub struct Reference {
    pub moon: Run,
    pub control: Run,
    /// Refinement change of the moon reference (×2 steps), max over tracers
    /// and outputs, relative to r₀.
    pub self_rel_diff: f64,
    /// RMS moon-driven displacement in the reference at the last output.
    pub moon_effect_rms_final: f64,
    /// RK4 no-moon control against exact Kepler (p99 relative to r₀).
    pub control_p99_vs_kepler: f64,
}

pub struct Setup {
    pub cfg: Config,
    pub moon: Scenario,
    pub control: Scenario,
    pub r0: Vec<f64>,
    pub v_circ: Vec<f64>,
    pub kepler: Vec<KeplerOrbit>,
    pub total_time: f64,
    pub inner_period: f64,
    pub output_times: Vec<f64>,
    pub encounter_radius: f64,
}

impl Setup {
    pub fn new(cfg: Config) -> Self {
        let moon = scenario::ring_fixture(cfg.n_tracers, cfg.seed, true);
        let control = scenario::ring_fixture(cfg.n_tracers, cfg.seed, false);
        Self::from_scenarios(cfg, moon, control)
    }

    /// Same tracers (by slot) in a moon scenario and its no-moon control.
    pub fn from_scenarios(cfg: Config, moon: Scenario, control: Scenario) -> Self {
        assert_eq!(moon.state.tracers.len(), control.state.tracers.len());
        let p0 = control.state.massive.pos[0];
        let r0: Vec<f64> = control
            .state
            .tracers
            .pos
            .iter()
            .map(|x| (*x - p0).norm())
            .collect();
        let v_circ = r0.iter().map(|r| (RING_PLANET_MASS / r).sqrt()).collect();
        let kepler = control
            .state
            .tracers
            .pos
            .iter()
            .zip(&control.state.tracers.vel)
            .map(|(x, v)| KeplerOrbit::from_state(RING_PLANET_MASS, *x - p0, *v).expect("bound"))
            .collect();
        let total_time = cfg.moon_periods as f64 * moon_period();
        let output_times = (0..=cfg.moon_periods)
            .map(|k| k as f64 * moon_period())
            .collect();
        Self {
            inner_period: moon.period,
            encounter_radius: ENCOUNTER_HILL_RADII * hill_radius(),
            cfg,
            moon,
            control,
            r0,
            v_circ,
            kepler,
            total_time,
            output_times,
        }
    }

    /// A setup over the tracers at `idx` only. Tracers are massless, so
    /// their trajectories are exactly those they have in the full run.
    pub fn subset(&self, idx: &[usize]) -> Self {
        let pick = |sc: &Scenario| {
            let mut s = sc.clone();
            let t = &sc.state.tracers;
            s.state.tracers.id = idx.iter().map(|&i| t.id[i]).collect();
            s.state.tracers.pos = idx.iter().map(|&i| t.pos[i]).collect();
            s.state.tracers.vel = idx.iter().map(|&i| t.vel[i]).collect();
            s
        };
        let mut cfg = self.cfg.clone();
        cfg.n_tracers = idx.len();
        Self::from_scenarios(cfg, pick(&self.moon), pick(&self.control))
    }

    pub fn steps(&self, spp: u64) -> u64 {
        steps_for(spp, self.cfg.moon_periods, self.inner_period)
    }

    pub fn run(&self, method: Method, spp: u64, with_moon: bool, watch: bool) -> Run {
        let sc = if with_moon { &self.moon } else { &self.control };
        run(
            method,
            sc,
            self.steps(spp),
            self.cfg.moon_periods,
            self.total_time,
            watch.then_some(self.encounter_radius),
        )
    }

    pub fn reference(&self) -> Reference {
        let spp = self.cfg.reference_steps_per_inner_orbit;
        let moon = self.run(Method::Rk4, spp, true, true);
        let fine = self.run(Method::Rk4, 2 * spp, true, false);
        let control = self.run(Method::Rk4, spp, false, false);
        let mut self_diff = 0.0_f64;
        for (a, b) in moon.pos.iter().zip(&fine.pos) {
            for i in 0..self.r0.len() {
                self_diff = self_diff.max((a[i] - b[i]).norm() / self.r0[i]);
            }
        }
        let last = moon.pos.len() - 1;
        let rms = (0..self.r0.len())
            .map(|i| (moon.pos[last][i] - control.pos[last][i]).norm2())
            .sum::<f64>()
            / self.r0.len() as f64;
        let control_p99 = self.control_vs_kepler(&control).0;
        Reference {
            moon,
            control,
            self_rel_diff: self_diff,
            moon_effect_rms_final: rms.sqrt(),
            control_p99_vs_kepler: control_p99,
        }
    }

    /// (worst-output p99, max) of a no-moon run against exact Kepler.
    pub fn control_vs_kepler(&self, run: &Run) -> (f64, f64) {
        let mut worst_p99 = 0.0_f64;
        let mut max = 0.0_f64;
        for (k, snap) in run.pos.iter().enumerate() {
            let t = self.output_times[k];
            let e: Vec<f64> = (0..self.r0.len())
                .map(|i| {
                    (snap[i] - self.kepler[i].position(t).expect("kepler")).norm() / self.r0[i]
                })
                .collect();
            max = e.iter().copied().fold(max, f64::max);
            worst_p99 = worst_p99.max(percentile(e, 0.99));
        }
        (worst_p99, max)
    }

    pub fn accuracy(&self, reference: &Reference, moon: &Run, control: &Run) -> Accuracy {
        let n = self.r0.len();
        let in_band: Vec<usize> = (0..n)
            .filter(|&i| (RESONANCE_BAND.0..=RESONANCE_BAND.1).contains(&self.r0[i]))
            .collect();
        let mut a = Accuracy {
            p99_pos_rel: 0.0,
            max_pos_rel: 0.0,
            p99_pos_rel_resonance: 0.0,
            p99_vel_rel: 0.0,
            max_vel_rel: 0.0,
            max_phase_rad: 0.0,
            failed_tracers: 0,
            failed_ids: Vec::new(),
            moon_effect_pos_rel_rms: 0.0,
            moon_effect_vel_rel_rms: 0.0,
            control_p99_pos_rel: 0.0,
            control_max_pos_rel: 0.0,
            non_finite: false,
        };
        let mut failed = vec![false; n];
        for k in 0..moon.pos.len() {
            let (rp, rv) = (&reference.moon.pos[k], &reference.moon.vel[k]);
            let (mp, mv) = (&moon.pos[k], &moon.vel[k]);
            let pe: Vec<f64> = (0..n)
                .map(|i| (mp[i] - rp[i]).norm() / self.r0[i])
                .collect();
            let ve: Vec<f64> = (0..n)
                .map(|i| (mv[i] - rv[i]).norm() / self.v_circ[i])
                .collect();
            for i in 0..n {
                if pe[i].is_nan() || pe[i] > GATE_P99_POS_REL {
                    failed[i] = true;
                }
                if !pe[i].is_finite() || !ve[i].is_finite() {
                    a.non_finite = true;
                }
                a.max_phase_rad = a.max_phase_rad.max(wrapped_angle(mp[i], rp[i]));
            }
            a.max_pos_rel = pe.iter().copied().fold(a.max_pos_rel, f64::max);
            a.max_vel_rel = ve.iter().copied().fold(a.max_vel_rel, f64::max);
            if !in_band.is_empty() {
                let band: Vec<f64> = in_band.iter().map(|&i| pe[i]).collect();
                a.p99_pos_rel_resonance = a.p99_pos_rel_resonance.max(percentile(band, 0.99));
            }
            a.p99_pos_rel = a.p99_pos_rel.max(percentile(pe, 0.99));
            a.p99_vel_rel = a.p99_vel_rel.max(percentile(ve, 0.99));

            // Moon effect: displacement caused by the moon, method vs reference.
            if k > 0 {
                let (cp, cv) = (&control.pos[k], &control.vel[k]);
                let (rcp, rcv) = (&reference.control.pos[k], &reference.control.vel[k]);
                let (mut ep, mut sp, mut ev, mut sv) = (0.0, 0.0, 0.0, 0.0);
                for i in 0..n {
                    let dm = mp[i] - cp[i];
                    let dr = rp[i] - rcp[i];
                    ep += (dm - dr).norm2();
                    sp += dr.norm2();
                    let wm = mv[i] - cv[i];
                    let wr = rv[i] - rcv[i];
                    ev += (wm - wr).norm2();
                    sv += wr.norm2();
                }
                a.moon_effect_pos_rel_rms = a.moon_effect_pos_rel_rms.max((ep / sp).sqrt());
                a.moon_effect_vel_rel_rms = a.moon_effect_vel_rel_rms.max((ev / sv).sqrt());
            }
        }
        a.failed_tracers = failed.iter().filter(|f| **f).count();
        a.failed_ids = failed
            .iter()
            .enumerate()
            .filter(|(_, f)| **f)
            .take(8)
            .map(|(i, _)| self.moon.state.tracers.id[i].0)
            .collect();
        let (c99, cmax) = self.control_vs_kepler(control);
        a.control_p99_pos_rel = c99;
        a.control_max_pos_rel = cmax;
        a
    }

    /// Wall-clock seconds for an unobserved replay (outputs recorded, no
    /// encounter checks), plus its final-state hash.
    pub fn timed_replay(&self, method: Method, spp: u64) -> (f64, u64) {
        let t = Instant::now();
        let r = self.run(method, spp, true, false);
        (t.elapsed().as_secs_f64(), r.final_hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_approach_catches_flyby_between_endpoints() {
        let d0 = Vec3::new(-1.0, 0.01, 0.0);
        let d1 = Vec3::new(1.0, 0.01, 0.0);
        assert!((closest_approach(d0, d1) - 0.01).abs() < 1e-15);
        // Receding: minimum at the start.
        let d2 = Vec3::new(-2.0, 0.01, 0.0);
        assert_eq!(closest_approach(d0, d2), d0.norm());
    }

    #[test]
    fn steps_are_multiples_of_outputs() {
        let sc = scenario::ring_fixture(1, 1, true);
        for spp in [8, 16, 33, 128] {
            assert_eq!(steps_for(spp, 10, sc.period) % 10, 0);
        }
    }
}
