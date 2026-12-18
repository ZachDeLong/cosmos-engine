//! Wisdom–Holman (Kepler drift + perturbation kick) for massless tracers
//! around a dominant central body, with at most one massive perturber.
//!
//! Tracers are kept in planet-centred coordinates. Their Hamiltonian splits
//! into a Kepler part about the planet (solved exactly by [`kepler_drift`])
//! and a perturbation that depends only on position and time:
//!
//! a_pert = G m_s [ (r_s − r)/|r_s − r|³ − r_s/|r_s|³ ]
//!
//! (direct pull of the perturber minus the indirect term from the planet's
//! own acceleration towards it). Kick–drift–kick over this split is
//! symplectic and second order in the step, with error proportional to the
//! perturber mass rather than the planet's.
//!
//! Tracers are massless, so the planet–perturber pair is an exact two-body
//! problem; its relative orbit comes from [`KeplerOrbit`] at each kick epoch.
//! This mirrors the plan's data flow: the small system's positions are
//! computed in f64 at every force epoch, then applied to many tracers.

use crate::kepler::{KeplerError, KeplerOrbit, kepler_drift};
use cosmos_core::{ForceModel, Softening, State, Vec3};

/// Exact planet–perturber motion in the barycentric frame.
#[derive(Clone, Copy, Debug)]
pub struct TwoBody {
    pub gm_central: f64,
    pub gm_secondary: f64,
    pub com_pos: Vec3,
    pub com_vel: Vec3,
    pub orbit: KeplerOrbit,
}

impl TwoBody {
    /// Secondary minus central at time `t`.
    pub fn relative(&self, t: f64) -> Result<Vec3, KeplerError> {
        self.orbit.position(t)
    }

    /// Barycentric positions (central, secondary) at time `t`.
    pub fn positions(&self, t: f64) -> Result<(Vec3, Vec3), KeplerError> {
        let rel = self.relative(t)?;
        let total = self.gm_central + self.gm_secondary;
        let com = self.com_pos + self.com_vel * t;
        Ok((
            com - rel * (self.gm_secondary / total),
            com + rel * (self.gm_central / total),
        ))
    }
}

#[derive(Debug)]
pub enum WhError {
    /// Supported: one central body, optionally one perturber.
    UnsupportedMassiveCount(usize),
    /// The Kepler split here assumes point masses.
    Softened,
    Kepler(KeplerError),
}

/// Wisdom–Holman state for a ring of tracers.
pub struct WhTracers {
    pub gm_central: f64,
    pub perturber: Option<TwoBody>,
    /// Planet-centred tracer positions and velocities.
    pub r: Vec<Vec3>,
    pub v: Vec<Vec3>,
    pub dt: f64,
    pub step: u64,
    acc: Vec<Vec3>,
    acc_step: Option<u64>,
    /// Newton iterations over all drifts, the worst single drift, and
    /// drifts that failed (tracer set to NaN, never silently kept).
    pub kepler_iterations: u64,
    pub kepler_max_iterations: u32,
    pub kepler_failures: u64,
    pub drifts: u64,
}

impl WhTracers {
    /// Build from a scenario state whose massive body 0 is the central body.
    pub fn new(s: &State, force: &ForceModel, dt: f64) -> Result<Self, WhError> {
        if force.softening != Softening::None {
            return Err(WhError::Softened);
        }
        let m = &s.massive;
        let g = force.g();
        let perturber = match m.len() {
            1 => None,
            2 => {
                let gm0 = g * m.mass[0];
                let gm1 = g * m.mass[1];
                let total = m.mass[0] + m.mass[1];
                let com_pos = (m.pos[0] * m.mass[0] + m.pos[1] * m.mass[1]) / total;
                let com_vel = (m.vel[0] * m.mass[0] + m.vel[1] * m.mass[1]) / total;
                let orbit =
                    KeplerOrbit::from_state(gm0 + gm1, m.pos[1] - m.pos[0], m.vel[1] - m.vel[0])
                        .map_err(WhError::Kepler)?;
                Some(TwoBody {
                    gm_central: gm0,
                    gm_secondary: gm1,
                    com_pos,
                    com_vel,
                    orbit,
                })
            }
            k => return Err(WhError::UnsupportedMassiveCount(k)),
        };
        let p0 = m.pos[0];
        let v0 = m.vel[0];
        Ok(Self {
            gm_central: g * m.mass[0],
            perturber,
            r: s.tracers.pos.iter().map(|x| *x - p0).collect(),
            v: s.tracers.vel.iter().map(|x| *x - v0).collect(),
            dt,
            step: 0,
            acc: Vec::new(),
            acc_step: None,
            kepler_iterations: 0,
            kepler_max_iterations: 0,
            kepler_failures: 0,
            drifts: 0,
        })
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.dt
    }

    /// Perturber position relative to the central body at the current step.
    pub fn perturber_relative(&self) -> Option<Vec3> {
        self.perturber
            .map(|p| p.relative(self.time()).expect("perturber orbit is bound"))
    }

    fn eval_perturbation(&mut self) {
        self.acc.resize(self.r.len(), Vec3::ZERO);
        match self.perturber {
            None => self.acc.fill(Vec3::ZERO),
            Some(p) => {
                let rs = p.relative(self.time()).expect("perturber orbit is bound");
                let gm = p.gm_secondary;
                let rs3 = rs.norm2() * rs.norm();
                let indirect = rs * (gm / rs3);
                for (a, &r) in self.acc.iter_mut().zip(&self.r) {
                    let d = rs - r;
                    let d2 = d.norm2();
                    *a = d * (gm / (d2 * d2.sqrt())) - indirect;
                }
            }
        }
        self.acc_step = Some(self.step);
    }

    fn kick(&mut self, h: f64) {
        for (v, a) in self.v.iter_mut().zip(&self.acc) {
            *v += *a * h;
        }
    }

    pub fn step(&mut self) {
        if self.acc_step != Some(self.step) || self.acc.len() != self.r.len() {
            self.eval_perturbation();
        }
        let h = 0.5 * self.dt;
        self.kick(h);
        for i in 0..self.r.len() {
            match kepler_drift(self.gm_central, self.r[i], self.v[i], self.dt) {
                Ok((r, v, it)) => {
                    self.r[i] = r;
                    self.v[i] = v;
                    self.kepler_iterations += it as u64;
                    self.kepler_max_iterations = self.kepler_max_iterations.max(it);
                }
                Err(_) => {
                    self.kepler_failures += 1;
                    self.r[i] = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
                    self.v[i] = self.r[i];
                }
            }
            self.drifts += 1;
        }
        self.step += 1;
        self.eval_perturbation();
        self.kick(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::scenario::ring_fixture;

    /// Without a perturber the method is the exact Kepler flow.
    #[test]
    fn no_moon_is_exact_kepler() {
        let sc = ring_fixture(64, 3, false);
        let dt = sc.period / 16.0;
        let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
        let orbits: Vec<KeplerOrbit> = (0..64)
            .map(|i| KeplerOrbit::from_state(1.0, wh.r[i], wh.v[i]).unwrap())
            .collect();
        for _ in 0..400 {
            wh.step();
        }
        for (i, o) in orbits.iter().enumerate() {
            let exact = o.position(wh.time()).unwrap();
            assert!(
                (wh.r[i] - exact).norm() < 1e-11,
                "{:e}",
                (wh.r[i] - exact).norm()
            );
        }
        assert_eq!(wh.kepler_failures, 0);
    }

    #[test]
    fn two_body_positions_reproduce_initial_state() {
        let sc = ring_fixture(1, 3, true);
        let wh = WhTracers::new(&sc.state, &sc.force, 0.1).unwrap();
        let (p, m) = wh.perturber.unwrap().positions(0.0).unwrap();
        // Round-off from rebuilding the orbit (first run: 1.1e-15 for the moon).
        assert!((p - sc.state.massive.pos[0]).norm() < 1e-14);
        let dm = (m - sc.state.massive.pos[1]).norm();
        assert!(dm < 1e-14, "{dm:e}");
    }
}
