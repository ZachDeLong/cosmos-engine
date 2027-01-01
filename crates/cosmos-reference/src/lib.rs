//! CPU f64 reference physics for Cosmos Engine.
//!
//! This crate is the ground truth the GPU paths are measured against, so it
//! favours clarity and reproducibility over speed: single-threaded, fixed
//! summation orders, no fused multiply-add.

#![forbid(unsafe_code)]

pub mod absorbing;
pub mod belt;
pub mod belt_fine;
pub mod belt_run;
pub mod carry;
pub mod coming;
pub mod comparison;
pub mod contacts;
pub mod diagnostics;
pub mod encounter;
pub mod experiments;
pub mod fine;
pub mod forces;
pub mod guides;
pub mod hitting;
pub mod hybrid;
pub mod integrate;
pub mod kepler;
pub mod kerr;
pub mod known;
pub mod lanes;
pub mod moons;
pub mod mpcorb;
pub mod named;
pub mod near;
pub mod own;
pub mod planets;
pub mod profile;
pub mod replay;
pub mod satellites;
pub mod small;
pub mod splash;
pub mod system;
pub mod turning;
pub mod wh;
pub mod whole;

pub use diagnostics::{Diagnostics, diagnostics};
pub use integrate::{Leapfrog, Rk4};
