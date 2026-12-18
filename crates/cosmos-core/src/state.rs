//! Simulation state.
//!
//! Gravitating bodies and massless tracers are distinct types: a tracer has no
//! mass field, so it cannot accidentally source gravity. Both are stored as
//! contiguous struct-of-arrays with stable IDs; the array slot is not the ID.

use crate::{units::Units, vec3::Vec3};

/// Stable identity of a body or tracer. Unique across both populations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyId(pub u32);

/// Bodies whose mass sources gravity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Massive {
    pub id: Vec<BodyId>,
    pub mass: Vec<f64>,
    pub pos: Vec<Vec3>,
    pub vel: Vec<Vec3>,
}

impl Massive {
    pub fn len(&self) -> usize {
        self.id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    pub fn push(&mut self, id: BodyId, mass: f64, pos: Vec3, vel: Vec3) {
        assert!(
            mass.is_finite() && mass > 0.0,
            "massive body {id:?} needs positive finite mass, got {mass}"
        );
        self.id.push(id);
        self.mass.push(mass);
        self.pos.push(pos);
        self.vel.push(vel);
    }

    pub fn total_mass(&self) -> f64 {
        self.mass.iter().sum()
    }
}

/// Massless test particles: they feel gravity from [`Massive`] bodies and
/// exert none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tracers {
    pub id: Vec<BodyId>,
    pub pos: Vec<Vec3>,
    pub vel: Vec<Vec3>,
}

impl Tracers {
    pub fn len(&self) -> usize {
        self.id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.id.is_empty()
    }

    pub fn push(&mut self, id: BodyId, pos: Vec3, vel: Vec3) {
        self.id.push(id);
        self.pos.push(pos);
        self.vel.push(vel);
    }
}

/// Gravitational softening. Always recorded explicitly; never implicit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Softening {
    /// Exact Newtonian point masses.
    None,
    /// Plummer softening: force ∝ r / (r² + ε²)^{3/2}, potential −Gm/√(r² + ε²).
    Plummer { eps: f64 },
}

impl Softening {
    pub fn eps2(self) -> f64 {
        match self {
            Softening::None => 0.0,
            Softening::Plummer { eps } => eps * eps,
        }
    }

    pub fn eps(self) -> f64 {
        match self {
            Softening::None => 0.0,
            Softening::Plummer { eps } => eps,
        }
    }
}

/// Everything that defines the force law.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForceModel {
    pub units: Units,
    pub softening: Softening,
}

impl ForceModel {
    pub const NEWTON_NBODY: ForceModel = ForceModel {
        units: Units::NBody,
        softening: Softening::None,
    };

    pub fn g(&self) -> f64 {
        self.units.g()
    }
}

/// Full simulation state at an integer step index.
///
/// Physical time is `step as f64 * dt` for the run's fixed `dt`, which the run
/// configuration owns. Keeping the clock an integer avoids accumulated
/// round-off in time itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub step: u64,
    pub massive: Massive,
    pub tracers: Tracers,
}

impl State {
    pub fn is_finite(&self) -> bool {
        self.massive.pos.iter().all(|p| p.is_finite())
            && self.massive.vel.iter().all(|v| v.is_finite())
            && self.tracers.pos.iter().all(|p| p.is_finite())
            && self.tracers.vel.iter().all(|v| v.is_finite())
    }
}
