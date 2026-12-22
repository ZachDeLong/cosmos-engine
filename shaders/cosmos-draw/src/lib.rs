//! Draw shaders, authored in Rust and compiled to SPIR-V with Rust-GPU.
//!
//! Every stage reads simulation data straight from compute storage buffers
//! (`array<vec4<f32>>`); there are no vertex buffers. CubeCL allocates its
//! storage without `VERTEX` usage, and pulling from storage avoids repacking.
//!
//! Nothing here changes physics. The ring vertex stage may advance each
//! tracer along its own circular motion by a sub-step `tau` purely for
//! display, so motion stays smooth when a frame falls between physics steps.

#![no_std]

use spirv_std::glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

/// Phase 0B feasibility: one point per body, positions already in clip space.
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

/// Per-frame uniforms, std140, 176 bytes. Mirrored on the host.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Frame {
    pub view_proj: Mat4,
    /// Camera right and up in world space (w unused).
    pub right: Vec4,
    pub up: Vec4,
    /// (viewport width px, viewport height px, sprite size px, tau)
    pub p0: Vec4,
    /// (particle intensity, colour mode, colour gain, exposure)
    pub p1: Vec4,
    /// Orbit line colour (rgb, alpha as intensity).
    pub line: Vec4,
    /// (light per counter unit of a large ring, 0, 0, 0)
    pub light: Vec4,
}

const QUAD: [Vec2; 6] = [
    vec2(-1.0, -1.0),
    vec2(1.0, -1.0),
    vec2(1.0, 1.0),
    vec2(-1.0, -1.0),
    vec2(1.0, 1.0),
    vec2(-1.0, 1.0),
];

fn quad_corner(vertex_index: u32) -> Vec2 {
    let i = vertex_index % 6;
    let mut c = QUAD[0];
    if i == 1 {
        c = QUAD[1];
    } else if i == 2 {
        c = QUAD[2];
    } else if i == 3 {
        c = QUAD[3];
    } else if i == 4 {
        c = QUAD[4];
    } else if i == 5 {
        c = QUAD[5];
    }
    c
}

/// Diverging map for a signed quantity in [−1, 1]: blue, neutral grey, amber.
fn diverging(t: f32) -> Vec3 {
    let neutral = Vec3::new(0.62, 0.64, 0.68);
    let neg = Vec3::new(0.22, 0.52, 1.0);
    let pos = Vec3::new(1.0, 0.58, 0.22);
    let a = t.abs().min(1.0);
    if t < 0.0 {
        neutral + (neg - neutral) * a
    } else {
        neutral + (pos - neutral) * a
    }
}

/// One camera-facing sprite per tracer (instance), six vertices each.
#[spirv(vertex)]
pub fn ring_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] pos: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] vel: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_color: &mut Vec4,
) {
    let p = pos[instance_index as usize];
    let v = vel[instance_index as usize];
    // Display-only sub-step: advance along the tracer's own angular rate.
    let r2 = p.x * p.x + p.y * p.y;
    let omega = (p.x * v.y - p.y * v.x) / r2;
    let (s, c) = (omega * frame.p0.w).sin_cos();
    let x = c * p.x - s * p.y;
    let y = s * p.x + c * p.y;
    let mut clip = frame.view_proj * vec4(x, y, p.z, 1.0);
    let corner = quad_corner(vertex_index);
    let px = frame.p0.z;
    clip.x += corner.x * px * 2.0 / frame.p0.x * clip.w;
    clip.y += corner.y * px * 2.0 / frame.p0.y * clip.w;
    *out_pos = clip;
    *out_uv = corner;

    let intensity = frame.p1.x;
    let mut rgb = Vec3::new(0.86, 0.89, 1.0);
    // Marked: the tracer has passed close to a moved moon (ADR-038).
    if v.w > 0.5 {
        rgb = Vec3::new(1.0, 0.56, 0.30);
    }
    if frame.p1.y > 0.5 {
        // Measured radial velocity as a fraction of orbital speed.
        let speed = (v.x * v.x + v.y * v.y).sqrt();
        let vr = (p.x * v.x + p.y * v.y) / (r2.sqrt() * speed);
        rgb = diverging(vr * frame.p1.z);
    }
    *out_color = (rgb * intensity).extend(1.0);
}

#[spirv(fragment)]
pub fn ring_fs(uv: Vec2, color: Vec4, out: &mut Vec4) {
    let falloff = (-2.8 * uv.dot(uv)).exp();
    *out = (color.truncate() * falloff).extend(0.0);
}

/// A large ring's light (ADR-039), drawn as a full-screen triangle over the
/// scene. `image` holds two planes of counters, one per pixel each: by density
/// the light of unmarked and marked tracers; by radial velocity all light, and
/// light times its place on the colour scale, 0 to 32.
#[spirv(fragment)]
pub fn light_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] image: &[u32],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let row = frame.p0.x as u32;
    let plane = row * frame.p0.y as u32;
    let i = at.y as u32 * row + at.x as u32;
    let first = image[i as usize] as f32;
    let second = image[(i + plane) as usize] as f32;
    let mut rgb = Vec3::new(0.86, 0.89, 1.0) * first + Vec3::new(1.0, 0.56, 0.30) * second;
    if frame.p1.y > 0.5 {
        let t = second / first.max(1.0) / 16.0 - 1.0;
        rgb = diverging(t) * first;
    }
    *out = (rgb * frame.light.x).extend(0.0);
}

/// Sphere impostors for the planet and moon. `discs[2i]` = (centre, radius),
/// `discs[2i + 1]` = (colour, 0). Depth is the billboard plane at the centre.
#[spirv(vertex)]
pub fn disc_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] discs: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_color: &mut Vec4,
) {
    let d = discs[(instance_index * 2) as usize];
    let col = discs[(instance_index * 2 + 1) as usize];
    let corner = quad_corner(vertex_index);
    let world = d.truncate()
        + (frame.right.truncate() * corner.x + frame.up.truncate() * corner.y) * d.w;
    *out_pos = frame.view_proj * world.extend(1.0);
    *out_uv = corner;
    *out_color = col;
}

#[spirv(fragment)]
pub fn disc_fs(uv: Vec2, color: Vec4, out: &mut Vec4) {
    let r2 = uv.dot(uv);
    if r2 > 1.0 {
        spirv_std::arch::kill();
    }
    let n = Vec3::new(uv.x, uv.y, (1.0 - r2).sqrt());
    let light = Vec3::new(-0.45, 0.55, 0.70).normalize();
    let lambert = n.dot(light).max(0.0);
    let rim = (1.0 - n.z).powf(3.0) * 0.08;
    let shade = 0.04 + 0.96 * lambert + rim;
    *out = (color.truncate() * shade).extend(1.0);
}

/// Line strip through `points` in world space (the moon's orbit).
#[spirv(vertex)]
pub fn line_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] points: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_color: &mut Vec4,
) {
    let p = points[vertex_index as usize];
    *out_pos = frame.view_proj * vec4(p.x, p.y, p.z, 1.0);
    *out_color = (frame.line.truncate() * frame.line.w).extend(1.0);
}

#[spirv(fragment)]
pub fn line_fs(color: Vec4, out: &mut Vec4) {
    *out = color;
}

/// Full-screen triangle.
#[spirv(vertex)]
pub fn tone_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
) {
    let x = if vertex_index == 1 { 3.0 } else { -1.0 };
    let y = if vertex_index == 2 { 3.0 } else { -1.0 };
    *out_pos = vec4(x, y, 0.0, 1.0);
    *out_uv = vec2((x + 1.0) * 0.5, (1.0 - y) * 0.5);
}

/// HDR → display: exposure then 1 − e^(−x) per channel. The target is an
/// sRGB surface, so the hardware applies the transfer curve.
#[spirv(fragment)]
pub fn tone_fs(
    uv: Vec2,
    #[spirv(descriptor_set = 0, binding = 0)] hdr: &Image!(2D, type = f32, sampled),
    #[spirv(descriptor_set = 0, binding = 1)] smp: &Sampler,
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    out: &mut Vec4,
) {
    let c: Vec4 = hdr.sample(*smp, uv);
    let e = frame.p1.w;
    let m = Vec3::new(
        1.0 - (-c.x * e).exp(),
        1.0 - (-c.y * e).exp(),
        1.0 - (-c.z * e).exp(),
    );
    *out = m.extend(1.0);
}
