//! The boulder among the particles: one large sphere, in every image of the
//! patch. It is drawn with the size it collides with, takes and casts shadows,
//! and particles at rest on it darken it. Its colour and its dents are
//! decoration.
//!
//! `boulder[0]` is its place and radius. The radius is also in `View::level`,
//! and 0 there means that there is none.

use super::*;

/// The number of a pixel that shows the boulder, plus that of the image it is
/// in. Particles have lower ones.
pub const BOULDER: u32 = 1 << 31;

/// Its middle seen from the eye, and its radius. Like the ring, it dwindles
/// towards the horizon.
fn seen(view: &View, boulder: &[Vec4], image: Vec4) -> Vec4 {
    let ball = boulder[0];
    let to = ball.truncate() + image.truncate() - view.eye.truncate();
    to.extend(ball.w * far(view).left_over(to.length()))
}

/// One instance for each image in view.
#[spirv(vertex(entry_point_name = "boulder_vs"))]
pub fn boulder_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] images: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] boulder: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_ball: &mut Vec4,
    #[spirv(flat)] out_id: &mut u32,
) {
    let ball = seen(view, boulder, images[instance as usize]);
    let to = ball.truncate();
    let away = to.length();
    let r = ball.w;
    *out_ball = (view.eye.truncate() + to).extend(r);
    *out_id = BOULDER + instance;
    if r <= 0.0 || away <= 1.02 * r {
        *out_pos = NOWHERE;
        return;
    }
    let dir = to / away;
    let a = dir.cross(view.up.truncate()).normalize();
    let b = a.cross(dir);
    let share = r / away;
    let c = corner(vertex) * (r / (1.0 - share * share).sqrt());
    let at = view.eye.truncate() + to + a * c.x + b * c.y;
    *out_pos = view.view_proj * at.extend(1.0);
}

/// Its shadow in the sun map of the whole patch: four instances.
#[spirv(vertex(entry_point_name = "boulder_sun_vs"))]
pub fn boulder_sun_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] boulder: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_t: &mut f32,
) {
    let ball = boulder[0];
    let ray = sun_ray(view, ball.truncate());
    let uv = corner(vertex);
    let at = to_map(view, vec2(ray.x, ray.y));
    let off = shadow(view, uv) * ball.w;
    let p = in_map(view, at, off, instance, ball.w / view.sun.z);
    *out_pos = vec4(p.x, p.y, 0.5 * p.w, p.w);
    *out_uv = uv;
    *out_t = ray.z;
}

/// And in the finer one.
#[spirv(vertex(entry_point_name = "boulder_near_vs"))]
pub fn boulder_near_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] boulder: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_t: &mut f32,
) {
    let ball = boulder[0];
    let ray = sun_ray(view, ball.truncate());
    let uv = corner(vertex);
    let d = nearest(view, vec2(ray.x, ray.y) - vec2(view.near.x, view.near.y));
    let q = (d + shadow(view, uv) * ball.w) / view.near.z;
    *out_pos = vec4(q.x, q.y, 0.5, 1.0);
    *out_uv = uv;
    *out_t = ray.z;
}

/// [`sun_fs`] for its size.
#[spirv(fragment(entry_point_name = "boulder_sun_fs"))]
pub fn boulder_sun_fs(
    uv: Vec2,
    t: f32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    out: &mut Vec4,
) {
    let r2 = uv.dot(uv);
    if r2 > 1.0 {
        spirv_std::arch::kill();
    }
    let z = view.sun.z;
    let flat = (1.0 - z * z).max(0.0).sqrt();
    let top = t + view.level.w * ((1.0 - r2).sqrt() - uv.x * flat / z);
    *out = vec4(top, 0.0, 0.0, 0.0);
}

/// Dents of many sizes at the place `q` of a sphere of radius 1. Those smaller
/// than about `least` are left out.
fn dents(q: Vec3, least: f32) -> f32 {
    let q = q + vec3(3.1, 7.7, 1.3);
    let mut sum = 0.0;
    let mut deep = 1.1;
    let mut often = 1.6;
    let mut k = 0;
    while k < 6 {
        let left = 1.0 - smoothstep(0.25, 0.7, least * often);
        if left > 0.0 {
            sum += deep * left * (noise(q * often) - 0.5);
        }
        deep *= 0.51;
        often *= 2.17;
        k += 1;
    }
    sum
}

/// The light of the pixel in direction `dir`, which shows the boulder in
/// `image`, and how far away that is.
#[allow(clippy::too_many_arguments)]
pub fn shade(
    view: &View,
    shown: &[Vec4],
    start: &[u32],
    boulder: &[Vec4],
    image: Vec4,
    sun_map: &Flat,
    near_map: &Flat,
    dir: Vec3,
) -> Vec4 {
    let ball = seen(view, boulder, image);
    let (to, r) = (ball.truncate(), ball.w.max(1.0e-3));
    let along = to.dot(dir);
    let miss = to - dir * along;
    let t = along - (r * r - miss.dot(miss)).max(0.0).sqrt();
    let round = (dir * t - to).normalize();
    let least = 2.0 * t.max(0.1) * view.eye.w / r;
    let e = (0.5 * least).max(0.004);
    let h = dents(round, least);
    let slope = vec3(
        dents(round + vec3(e, 0.0, 0.0), least) - h,
        dents(round + vec3(0.0, e, 0.0), least) - h,
        dents(round + vec3(0.0, 0.0, e), least) - h,
    ) / e;
    let slope = slope - round * slope.dot(round);
    let normal = (round - slope * 0.22).normalize();
    let base = mix(
        vec3(0.42, 0.33, 0.26),
        vec3(0.74, 0.62, 0.50),
        smoothstep(-0.35, 0.40, h),
    );
    // Its surface in the middle patch, where the particles are.
    let p = view.eye.truncate() + dir * t;
    let q = p - image.truncate();
    let open = open_at(
        view,
        shown,
        start,
        cell_of(view, q),
        q - round,
        1 << 30,
        round,
    );
    let mut lit = 0.0;
    if round.dot(view.sun.truncate()) > -0.1 {
        lit = sunlight(view, sun_map, near_map, p, round);
    }
    let left = far(view).left(to.length());
    let lit = 1.0 - (1.0 - lit) * left;
    light(view, base, round, normal, -dir, lit, open, 0.2).extend(t)
}

/// The share of the light from all around that the boulder leaves to a particle
/// at `me`, on the side `out`.
pub fn leaves(view: &View, boulder: &[Vec4], me: Vec3, out: Vec3) -> f32 {
    let r = view.level.w;
    if r <= 0.0 {
        return 1.0;
    }
    let ball = boulder[0];
    let flat = nearest(view, vec2(ball.x - me.x, ball.y - me.y));
    let d = vec3(flat.x, flat.y, ball.z - me.z);
    let l2 = d.dot(d).max(r * r);
    let up = out.dot(d) / l2.sqrt();
    1.0 - 0.9 * clamp01(up) * r * r / l2
}

/// How far the pixel's centre is inside its outline: see [`inside`].
pub fn within(view: &View, boulder: &[Vec4], image: Vec4, dir: Vec3) -> Vec4 {
    let ball = seen(view, boulder, image);
    outline(view, ball.truncate(), ball.w, dir)
}
