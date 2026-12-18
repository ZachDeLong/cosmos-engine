//! Draw shaders, authored in Rust and compiled to SPIR-V with Rust-GPU.
//!
//! The vertex stage pulls positions straight out of the compute buffer
//! (`array<vec4<f32>>`, one record per body: x, y, z, w). There is no vertex
//! buffer: CubeCL allocates its storage without `VERTEX` usage, and pulling
//! from storage avoids any repacking copy.

#![no_std]

use spirv_std::glam::Vec4;
use spirv_std::spirv;

/// One point per body. Positions are already in clip space for the Phase 0B
/// feasibility pattern; a camera transform comes with the viewer.
#[spirv(vertex)]
pub fn point_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] positions: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
) {
    let p = positions[vertex_index as usize];
    *out_pos = Vec4::new(p.x, p.y, p.z, 1.0);
}

#[spirv(fragment)]
pub fn point_fs(out_color: &mut Vec4) {
    *out_color = Vec4::ONE;
}
