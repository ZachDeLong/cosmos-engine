//! The equations of `shaders/cosmos-hole` as the card runs them.

pub type R = f32;
pub type V = glam::Vec3;
/// They name the one that the shaders need.
pub trait Float {}
#[allow(dead_code, clippy::duplicate_mod, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-hole/src/aim.rs"]
pub mod aim;
#[allow(dead_code, clippy::duplicate_mod, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-hole/src/kerr.rs"]
pub mod kerr;
#[allow(dead_code, clippy::duplicate_mod, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-hole/src/matter.rs"]
pub mod matter;
