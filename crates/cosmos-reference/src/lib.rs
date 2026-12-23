//! CPU f64 reference physics for Cosmos Engine.
//!
//! This crate is the ground truth the GPU paths are measured against, so it
//! favours clarity and reproducibility over speed: single-threaded, fixed
//! summation orders, no fused multiply-add.

#![forbid(unsafe_code)]

pub mod absorbing;
pub mod comparison;
pub mod diagnostics;
pub mod encounter;
pub mod experiments;
pub mod fine;
pub mod forces;
pub mod guides;
pub mod hybrid;
pub mod integrate;
pub mod kepler;
pub mod lanes;
pub mod moons;
pub mod near;
pub mod profile;
pub mod replay;
pub mod splash;
pub mod wh;

pub use diagnostics::{Diagnostics, diagnostics};
pub use integrate::{Leapfrog, Rk4};
