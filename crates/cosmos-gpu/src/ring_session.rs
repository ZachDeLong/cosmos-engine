//! The persistent GPU ring as a replay session backend (OPUS-REPLAY Run 2).
//!
//! [`GpuRing`] wraps an unchanged [`RingSim`]: the same buffers, kernel,
//! timestep and dispatch splitting. It adds only what the viewer already did
//! around a moon-mass edit (resize the diagnostic encounter radius to the
//! new Hill radius), so the viewer and the headless replay check share one
//! code path. The encounter radius feeds diagnostics only, never the
//! trajectories.

use crate::context::{Client, GpuContext};
use crate::ring::RingSim;
use crate::wh::CUBE;
use crate::wh_x::XCfg;
use cosmos_core::replay::{Header, Kernel};
use cosmos_core::scenario::{RING_MOON_A, RING_PLANET_MASS, Scenario};
use cosmos_core::session::RingBackend;
use std::fmt;

/// Hill radius of a moon of G·m `gm_moon` at `distance` from the planet;
/// zero for a massless moon.
pub fn hill_radius(gm_moon: f64, distance: f64) -> f64 {
    if gm_moon <= 0.0 {
        return 0.0;
    }
    distance * (gm_moon / (3.0 * RING_PLANET_MASS)).cbrt()
}

/// Why the GPU ring could not be built or edited.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuRingError(pub String);

impl fmt::Display for GpuRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuRingError {}

/// A [`RingSim`] driven through a [`cosmos_core::session::Session`].
pub struct GpuRing {
    pub sim: RingSim,
    client: Client,
    hill_factor: f64,
    g: f64,
}

impl GpuRing {
    /// Upload `sc` with fixed step `dt`. The encounter radius starts at
    /// `hill_factor` Hill radii of the initial moon at its orbital radius.
    /// `kernel` selects a candidate kernel (`None` = frozen `wh_polar`).
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        hill_factor: f64,
        kernel: Option<XCfg>,
    ) -> Result<Self, GpuRingError> {
        let n = sc.state.tracers.len() as u64;
        let groups = n.div_ceil(CUBE as u64);
        let limit = ctx.device.limits().max_compute_workgroups_per_dimension as u64;
        if n == 0 || groups > limit {
            return Err(GpuRingError(format!(
                "{n} tracers need {groups} workgroups; this device allows 1 to {limit}"
            )));
        }
        let massive = &sc.state.massive;
        if massive.len() != 2 {
            return Err(GpuRingError(
                "the ring run needs a planet and a moon".into(),
            ));
        }
        let g = sc.force.g();
        let radius = hill_factor * hill_radius(g * massive.mass[1], RING_MOON_A);
        let sim = match kernel {
            Some(k) if !k.valid() => {
                return Err(GpuRingError(format!("invalid candidate kernel {k:?}")));
            }
            Some(k) => RingSim::new_x(ctx, sc, dt, radius, k),
            None => RingSim::new(ctx, sc, dt, radius),
        }
        .map_err(|e| GpuRingError(format!("ring setup: {e:?}")))?;
        Ok(Self {
            sim,
            client: ctx.client.clone(),
            hill_factor,
            g,
        })
    }

    /// The ring a verified record describes (its fixture, timestep,
    /// encounter factor and kernel).
    pub fn for_record(
        ctx: &GpuContext,
        header: &Header,
        sc: &Scenario,
    ) -> Result<Self, GpuRingError> {
        match header.kernel {
            Kernel::WhPolar => Self::new(ctx, sc, header.dt, header.encounter_hill_factor, None),
        }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }
}

impl RingBackend for GpuRing {
    type Error = GpuRingError;

    fn advance(&mut self, steps: u64) -> Result<(), GpuRingError> {
        self.sim.advance(&self.client, steps);
        Ok(())
    }

    fn set_moon_mass(&mut self, mass: f64) -> Result<(), GpuRingError> {
        let gm = self.g * mass;
        let r = self.sim.moon_relative(self.sim.time()).norm();
        self.sim
            .set_moon_gm(gm)
            .map_err(|e| GpuRingError(format!("moon edit: {e:?}")))?;
        self.sim.encounter_radius = self.hill_factor * hill_radius(gm, r);
        Ok(())
    }
}
