//! Simulation clock: decouples the fixed physics step from rendering.
//!
//! Real time accrues simulated time at the chosen speed; whole physics steps
//! are dispatched, the remainder becomes the display-only sub-step `tau`.
//! Under load the per-frame step budget caps the work and simulated time
//! slows down; the physics step is never enlarged.

use cosmos_core::scenario::{self, RING_MOON_MASS, RING_PLANET_MASS};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::{RingSim, Summary};
use cosmos_gpu::wh_x::XCfg;
use cosmos_reference::comparison::moon_period;

/// Physics steps per orbit at the ring's inner edge (Phase 1 operating point).
pub const STEPS_PER_INNER_ORBIT: f64 = 16.0;
/// Most physics steps dispatched in one frame.
pub const STEP_BUDGET: u64 = 1024;

pub struct Clock {
    pub sim: RingSim,
    pub n: usize,
    pub seed: u64,
    /// Candidate kernel (EXP-032); `None` = the frozen baseline.
    pub kernel: Option<XCfg>,
    pub paused: bool,
    /// Target speed in moon periods per real second.
    pub speed: f64,
    /// Simulated time owed but not yet stepped (< dt after each frame).
    pub owed: f64,
    /// True when the last frame hit the step budget.
    pub limited: bool,
    pub pending_gm: Option<f64>,
    pub summary: Summary,
    pub steps_last_frame: u64,
}

pub fn hill_radius(gm_moon: f64, distance: f64) -> f64 {
    if gm_moon <= 0.0 {
        return 0.0;
    }
    distance * (gm_moon / (3.0 * RING_PLANET_MASS)).cbrt()
}

impl Clock {
    pub fn new(ctx: &GpuContext, n: usize, seed: u64, kernel: Option<XCfg>) -> Self {
        let sc = scenario::ring_fixture(n, seed, true);
        let dt = sc.period / STEPS_PER_INNER_ORBIT;
        let radius = 3.0 * hill_radius(RING_MOON_MASS, 1.0);
        let sim = match kernel {
            Some(k) => RingSim::new_x(ctx, &sc, dt, radius, k),
            None => RingSim::new(ctx, &sc, dt, radius),
        }
        .expect("ring setup");
        Self {
            sim,
            n,
            seed,
            kernel,
            paused: false,
            speed: 0.5,
            owed: 0.0,
            limited: false,
            pending_gm: None,
            summary: Summary {
                min_moon_distance: f64::INFINITY,
                ..Default::default()
            },
            steps_last_frame: 0,
        }
    }

    pub fn dt(&self) -> f64 {
        self.sim.dt
    }

    /// Steps to run this frame for `real_dt` seconds of wall time. Applies a
    /// pending moon-mass edit first, at the current step boundary.
    pub fn plan(&mut self, real_dt: f64) -> u64 {
        if let Some(gm) = self.pending_gm.take() {
            let r = self.sim.moon_relative(self.sim.time()).norm();
            self.sim.set_moon_gm(gm).expect("moon edit");
            self.sim.encounter_radius = 3.0 * hill_radius(gm, r);
        }
        if self.paused {
            self.limited = false;
            return 0;
        }
        self.owed += real_dt.min(0.25) * self.speed * moon_period();
        let dt = self.dt();
        let mut steps = (self.owed / dt).floor() as u64;
        self.limited = steps > STEP_BUDGET;
        if self.limited {
            steps = STEP_BUDGET;
            // Drop the debt beyond one step: simulated time slows instead.
            self.owed = steps as f64 * dt + dt * 0.999;
        }
        self.owed -= steps as f64 * dt;
        steps
    }

    /// Display-only sub-step in [0, dt).
    pub fn tau(&self) -> f64 {
        self.owed.clamp(0.0, self.dt() * 0.999)
    }

    pub fn moon_periods_elapsed(&self) -> f64 {
        self.sim.time() / moon_period()
    }
}
