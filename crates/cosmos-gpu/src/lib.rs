//! Phase 0B GPU feasibility (docs/PLAN.md §2, §3).
//!
//! * [`context`] — one wgpu device owned by us and registered with CubeCL.
//! * [`kernels`] — Rust-authored compute (CubeCL): a known position pattern
//!   and tiled all-pairs gravity in f32.
//! * [`render`] — Rust-GPU point shaders drawing from the compute allocation.
//! * [`ring`] — persistent ring simulation for the viewer, with edits and GPU-reduced diagnostics.
//! * [`ring_session`] — the ring as a recorded or replayed session backend.
//! * [`loading`], [`rehearsal`] — large rings made and their kernels compiled
//!   beside a running one (docs/LOADING.md).
//! * [`belt`] — the asteroids of the solar system (ADR-051).
//! * [`belt_run`] — a run of the belt that is saved, replayed and gone back in
//!   (ADR-052).
//! * `between` — where every particle is within a step, for slow motion.
//! * [`moons`] — a ring with several moons (ADR-040, docs/SEVERAL-MOONS.md).
//! * [`wh`] — Wisdom–Holman ring tracers in f32, Cartesian and polar-residual.
//! * [`lab`], [`math64`] — precision lab: the polar step with per-component
//!   f32/f64 switches, and software f64 transcendentals.
//! * [`wh_x`] — candidate f32 polar kernels (precision study options).
//!
//! The CPU f64 reference in `cosmos-reference` stays the ground truth.

pub mod asleep;
pub mod belt;
pub mod belt_run;
mod between;
pub mod compact;
pub mod contacts;
pub mod context;
pub mod kernels;
pub mod lab;
mod light;
pub mod loading;
pub mod math64;
pub mod mesh;
pub mod moons;
pub mod near;
pub mod packing;
pub mod patch;
pub mod patch_fit;
pub mod profile;
pub mod rehearsal;
pub mod render;
pub mod replay_kernel;
pub mod report;
pub mod ring;
pub mod ring_count;
pub mod ring_session;
pub mod sizes;
pub mod solid;
pub mod wh;
pub mod wh_x;

pub use context::{Client, GpuContext, GpuInitError};
