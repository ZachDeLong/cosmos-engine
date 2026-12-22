//! Decoration: what is drawn where two moons, or a moon and the planet, touch.
//! The host (`cosmos-viewer/src/impact.rs`) works out every sprite from the
//! impact and the simulated time since. Nothing here is simulated and nothing
//! moves the tracers.
//!
//! A sprite is three `vec4`:
//!
//! ```text
//! a.xyz, half its width   b.xyz, kind   colour, lift or front
//! ```
//!
//! Kind 0 is a glow around `a`, drawn out to `b`, `lift` nearer to the eye than it
//! is. Kind 0.2 is a spark at `a` with a tail that fades towards `b`, and 0.4 a
//! ragged glow, like fire. Kind 1 is a ring in the plane of the tracers around `a`, half
//! its width in radius; `b.xy` is the direction in which it is stronger, as long
//! as it is so, and `front` is how thick it is as a share of the radius.

use crate::{noise, quad_corner, Frame};
use spirv_std::glam::{vec2, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

#[spirv(vertex(entry_point_name = "impact_vs"))]
pub fn impact_vs(
    #[spirv(vertex_index)] vertex_index: u32,
    #[spirv(instance_index)] instance_index: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] sprites: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 2)] frame: &Frame,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    #[spirv(flat)] out_shape: &mut Vec4,
    #[spirv(flat)] out_color: &mut Vec4,
) {
    let a = sprites[(instance_index * 3) as usize];
    let b = sprites[(instance_index * 3 + 1) as usize];
    let color = sprites[(instance_index * 3 + 2) as usize];
    let corner = quad_corner(vertex_index);
    let eye = frame.eye.truncate();
    let (from, half) = (a.truncate(), a.w);
    let world = if b.w > 0.5 {
        *out_uv = corner;
        *out_shape = Vec4::new(b.x, b.y, color.w, 1.0);
        from + Vec3::new(corner.x, corner.y, 0.0) * half
    } else {
        // The line as the eye sees it, and across it.
        let line = b.truncate() - from;
        let to = (from - eye).normalize();
        let seen = line - to * line.dot(to);
        let long = seen.length();
        let along = if long > half * 1e-3 {
            seen / long
        } else {
            frame.right.truncate()
        };
        let across = along.cross(to);
        let x = if corner.x > 0.0 { long + half } else { -half };
        *out_uv = vec2(x, corner.y * half) / half;
        *out_shape = Vec4::new(long / half, b.w, 0.0, 0.0);
        let at = from + along * x + across * (corner.y * half);
        at + (eye - at).normalize() * color.w
    };
    *out_pos = frame.view_proj * world.extend(1.0);
    *out_color = color;
}

#[spirv(fragment(entry_point_name = "impact_fs"))]
pub fn impact_fs(
    uv: Vec2,
    #[spirv(flat)] shape: Vec4,
    #[spirv(flat)] color: Vec4,
    out: &mut Vec4,
) {
    let glow = if shape.w > 0.5 {
        let r = uv.length();
        // Thin and sharp ahead, trailing off behind.
        let ahead = (r - 0.93) / 0.012;
        let behind = (0.93 - r).max(0.0) / shape.z;
        let front = (-ahead.max(0.0) * ahead.max(0.0) - behind).exp();
        let way = uv / r.max(1e-4);
        let share = vec2(shape.x, shape.y).length();
        let lean = way.dot(vec2(shape.x, shape.y)) / share.max(1e-4);
        let rays = noise(Vec3::new(way.x * 9.0, way.y * 9.0, r * 1.5));
        let uneven = 0.25 + 1.5 * rays * rays;
        front * uneven * (1.0 - share + share * lean * lean)
    } else {
        let past = (uv.x - shape.x).max(0.0) + (-uv.x).max(0.0);
        let mut d2 = past * past + uv.y * uv.y;
        let mut light = 1.0;
        if shape.y > 0.3 {
            let p = Vec3::new(uv.x, uv.y, 3.0);
            let rough = 0.6 * noise(p * 2.6) + 0.4 * noise(p * 6.5);
            d2 *= 0.45 + 1.6 * rough;
            light = 0.35 + 1.1 * rough;
        } else if shape.y > 0.1 {
            // Thinner and fainter towards the end of the tail.
            let left = 1.0 - (uv.x / shape.x.max(1e-3)).max(0.0).min(1.0);
            d2 = past * past + uv.y * uv.y / (0.15 + 0.85 * left);
            light = left * left;
        }
        // A bright middle and a faint rim, and zero at the sprite's edge.
        let edge = (1.0 - uv.y * uv.y - past * past).max(0.0);
        light * edge * edge * (0.8 * (-9.0 * d2).exp() + 0.2 * (-2.5 * d2).exp())
    };
    *out = (color.truncate() * glow).extend(0.0);
}
