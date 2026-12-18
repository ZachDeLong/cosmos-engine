//! Phase 0B GPU feasibility (docs/PLAN.md §2, §3).
//!
//! * [`context`] — one wgpu device owned by us and registered with CubeCL.
//! * [`kernels`] — Rust-authored compute (CubeCL): a known position pattern
//!   and tiled all-pairs gravity in f32.
//! * [`render`] — Rust-GPU point shaders drawing from the compute allocation.
//!
//! The CPU f64 reference in `cosmos-reference` stays the ground truth.

pub mod context;
pub mod kernels;
pub mod render;

pub use context::{Client, GpuContext, GpuInitError};
