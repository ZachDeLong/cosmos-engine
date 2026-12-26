//! Typed state, units, deterministic scenarios and hashing for Cosmos Engine.
//!
//! Everything here that produces initial conditions uses only IEEE-754
//! correctly rounded operations (`+ - * /` and `sqrt`) so that seeded
//! scenarios are bitwise reproducible across platforms and compilers.
//! Transcendental functions (`sin`, `cos`, `ln`, `powf`, `cbrt`) come from the
//! platform math library and are not guaranteed to round identically, so they
//! are kept out of initial-condition generation.

#![forbid(unsafe_code)]

pub mod belt_run;
pub mod blocks;
pub mod detmath;
pub mod hash;
pub mod journey;
pub mod packed;
pub mod pair;
pub mod replay;
pub mod rng;
pub mod run4;
pub mod saturn;
pub mod scenario;
pub mod session;
pub mod state;
pub mod timeline;
pub mod units;
pub mod vec3;

pub use state::{BodyId, ForceModel, Massive, Softening, State, Tracers};
pub use units::Units;
pub use vec3::Vec3;
