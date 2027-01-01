//! Shaders of the ring patch mode (docs/RING-PATCH.md), authored in Rust and
//! compiled to SPIR-V with Rust-GPU. The host side is
//! `crates/cosmos-viewer/src/patch_draw.rs`.
//!
//! Particles collide as spheres, of radius 1 or of many sizes ([`own`]), and are drawn as lumps of ice that
//! keep close to that (`shape.rs` makes the lumps when the mode opens, `piece.rs`
//! draws them). They are read straight from the simulation's buffers. In order:
//!
//! 1. `sun_*`: how high the layer reaches along every ray of sunlight, for the
//!    whole patch and again, finer, for what is near the camera.
//! 2. `ball_*`: which piece every pixel shows, with exact depth. Far away,
//!    where a particle is smaller than a pixel, fewer and larger spheres stand
//!    for all of them (`far.rs`).
//! 3. `shade_fs`: light on that piece, once per pixel. Further away still, the
//!    few spheres give way to the light of all particles together, as densely as
//!    they lie there (`from_afar`).
//! 4. `shrink_fs`: a small, blurred copy, for a glow around what is bright.
//! 5. `final_fs`: smooth outlines, the glow and the tone curve.
//!
//! A boulder, if there is one, joins 1 to 3 with shaders of its own
//! (`boulder.rs`).
//!
//! The patch repeats without end. Its images are `x + L, y - shift` and
//! `y + L`, so the first sun map is laid out in the coordinates
//! `(x / L, (y + x shift / L) / L)`, in which every image is a whole number
//! away and the map wraps without a seam.
//!
//! Shapes are made up, colour and light follow what is measured of the B ring.
//! Places and sizes are the simulation's, up to the distance where a particle is
//! smaller than a pixel.

#![no_std]

use spirv_std::glam::{vec2, vec3, vec4, IVec2, IVec3, Mat4, UVec3, UVec4, Vec2, Vec3, Vec4};
use spirv_std::image::{sample_with::lod, ImageWithMethods};
use spirv_std::num_traits::Float;
use spirv_std::spirv;
use spirv_std::{Image, Sampler};

pub mod boulder;
mod far;
mod ids;
pub mod piece;
pub mod shape;
use far::Far;
use ids::BOULDER;
use piece::{Block, Lumps, ICE};
use shape::MOST;

type Flat = Image!(2D, type = f32, sampled);
type Ids = Image!(2D, type = u32, sampled);

/// Per-frame uniforms, std140, 1024 bytes. Mirrored on the host. Lengths are in
/// particle radii.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct View {
    /// Depth is 1 close to the eye and 0 at infinity, which spreads the
    /// rounding of an f32 evenly over all distances.
    pub view_proj: Mat4,
    /// The camera's position. w: width of a pixel at distance 1.
    pub eye: Vec4,
    /// Camera right and up. w: tangent of half the field of view.
    pub right: Vec4,
    pub up: Vec4,
    /// Unit vector towards the sun. w: exposure.
    pub sun: Vec4,
    /// Unit vector towards the planet's centre. w: share of the sky it fills.
    pub planet: Vec4,
    /// (L, shift now, shift at the last step, pixels across the image)
    pub lattice: Vec4,
    /// Where the finer sun map is: centre x and y, half its width, or 0 for
    /// none. w: pixels down the image.
    pub near: Vec4,
    /// (the three distances of [`Far`], glow)
    pub far: Vec4,
    /// (its height and depth, about how far apart clumps are, radius of the
    /// boulder or 0)
    pub level: Vec4,
    /// The map of how densely particles lie: (squares along its finest level,
    /// the number of its coarsest level, root mean square height of particles
    /// above the plane, share of `from_afar` in the picture far away)
    pub cover: Vec4,
    /// (particles, cells along one side, texels along the sun map of the whole
    /// patch, along the finer one)
    pub count: UVec4,
    /// Images that need about as many spheres: (the first of them, spheres in
    /// each, 1 if these are all particles, how far from the plane anything is
    /// drawn).
    pub groups: [UVec4; 48],
    /// (1, or 0 for the simpler grade of slow cards; then the sizes of the
    /// pieces: the two numbers that [`own`] needs, and the largest radius)
    pub grade: Vec4,
}

/// The radius of the piece with this number, as `cosmos_gpu::sizes` has it: 1 if
/// all are equal.
fn own(view: &View, number: u32) -> f32 {
    1.0 / per2(view, number).sqrt()
}

/// 1 over the square of [`own`].
fn per2(view: &View, number: u32) -> f32 {
    let share = (number.wrapping_mul(2_654_435_769) >> 8) as f32 / 16_777_216.0;
    view.grade.y + view.grade.z * share
}

/// An instance number holds its group above this bit, and below it a sphere's
/// place in the group.
const GROUP: u32 = 26;

/// The radius of the sphere drawn for particle `number` at the distance `away`,
/// in an image that starts counting at particle `first`. Every image starts at
/// another one. If they all left out the same particles, those that are drawn
/// would line up into the distance.
///
/// A small piece is less than a pixel sooner than others, and then thins out
/// sooner. A large one does so later, up to [`far::LARGE`].
fn radius(view: &View, away: f32, number: f32, first: f32) -> f32 {
    let n = view.count.x as f32;
    let mut rank = number - first;
    if rank < 0.0 {
        rank += n;
    }
    let own = own(view, number as u32);
    let mut far = far(view);
    far.from *= own.min(far::LARGE);
    own * far.radius(away, (rank + 0.5) / n)
}

fn far(view: &View) -> Far {
    Far {
        from: view.far.x,
        start: view.far.y,
        end: view.far.z,
        height: view.level.x,
        depth: view.level.y,
    }
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a + (b - a) * t
}

fn clamp01(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

fn hash(mut h: u32) -> f32 {
    h = (h ^ (h >> 16)).wrapping_mul(0x45d9_f3b5);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn hash3(x: i32, y: i32, z: i32) -> f32 {
    hash(
        (x as u32).wrapping_mul(0x8da6_b343)
            ^ (y as u32).wrapping_mul(0xd816_3841)
            ^ (z as u32).wrapping_mul(0xcb1a_b31f),
    )
}

/// Smooth noise in [0, 1], about one feature per unit.
fn noise(p: Vec3) -> f32 {
    let f = p.floor();
    let t = p - f;
    let t = t * t * (Vec3::splat(3.0) - t * 2.0);
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let edge = |dy: i32, dz: i32| {
        let a = hash3(x, y + dy, z + dz);
        a + (hash3(x + 1, y + dy, z + dz) - a) * t.x
    };
    let near = edge(0, 0) + (edge(1, 0) - edge(0, 0)) * t.y;
    let far = edge(0, 1) + (edge(1, 1) - edge(0, 1)) * t.y;
    near + (far - near) * t.z
}

fn fract(p: Vec2) -> Vec2 {
    p - p.floor()
}

/// Lattice coordinates of a point in the plane: whole numbers apart for images
/// of each other.
fn to_map(view: &View, q: Vec2) -> Vec2 {
    let per = 1.0 / view.lattice.x;
    vec2(q.x * per, (q.y + q.x * per * view.lattice.y) * per)
}

/// `d` between two particles, taken to the nearest image.
fn nearest(view: &View, d: Vec2) -> Vec2 {
    let size = view.lattice.x;
    let k = (d.x / size).round();
    let y = d.y + k * view.lattice.y;
    vec2(d.x - k * size, y - size * (y / size).round())
}

/// Where the sunlight through `p` crosses the plane z = 0, and how far up that
/// ray `p` is.
fn sun_ray(view: &View, p: Vec3) -> Vec3 {
    let sun = view.sun.truncate();
    let t = p.z / sun.z;
    vec3(p.x - sun.x * t, p.y - sun.y * t, t)
}

/// Corner `k` of a triangle around the unit circle.
fn corner(k: u32) -> Vec2 {
    if k == 0 {
        vec2(-1.732_050_8, -1.0)
    } else if k == 1 {
        vec2(1.732_050_8, -1.0)
    } else {
        vec2(0.0, 2.0)
    }
}

/// Share of the light of the planet and the stars that is kept.
const BACKDROP: f32 = 0.55;
/// Nothing is drawn from a triangle with all corners here.
const NOWHERE: Vec4 = vec4(2.0, 2.0, 2.0, 1.0);

/// Clip position in a map that covers one patch, of a point `off` from a
/// particle whose map coordinates are `at`. Image 0 has its centre in the map.
/// 1 to 3 are the images across one edge or both, needed near those edges.
fn in_map(view: &View, at: Vec2, off: Vec2, image: u32, reach: f32) -> Vec4 {
    let mut c = fract(at);
    let r = reach / view.lattice.x;
    if image % 2 == 1 {
        c.x += if c.x < 0.5 { 1.0 } else { -1.0 };
    }
    if image >= 2 {
        c.y += if c.y < 0.5 { 1.0 } else { -1.0 };
    }
    if c.x < -r || c.x > 1.0 + r || c.y < -2.0 * r || c.y > 1.0 + 2.0 * r {
        return NOWHERE;
    }
    let p = (c + to_map(view, off)) * 2.0 - Vec2::ONE;
    vec4(p.x, p.y, 0.0, 1.0)
}

/// From the middle of a particle's shadow on the plane z = 0, an ellipse, to
/// the place where `uv` of the particle's disc casts its shadow.
fn shadow(view: &View, uv: Vec2) -> Vec2 {
    let sun = view.sun.truncate();
    let flat = (sun.x * sun.x + sun.y * sun.y).sqrt().max(1e-6);
    let along = vec2(sun.x, sun.y) / flat;
    let across = vec2(-along.y, along.x);
    along * (uv.x / sun.z) + across * uv.y
}

/// Sun map of the whole patch: four instances per particle.
#[spirv(vertex)]
pub fn sun_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] shown: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_t: &mut f32,
    #[spirv(flat)] out_turn: &mut Vec4,
    #[spirv(flat)] out_kind: &mut Vec2,
) {
    let n = view.count.x;
    let ray = sun_ray(view, shown[(instance % n) as usize].truncate());
    let uv = corner(vertex) * MOST;
    let at = to_map(view, vec2(ray.x, ray.y));
    let number = shown[(instance % n) as usize].w as u32;
    let own = own(view, number);
    let off = shadow(view, uv) * own;
    *out_pos = in_map(view, at, off, instance / n, own * MOST / view.sun.z);
    *out_pos = vec4(out_pos.x, out_pos.y, 0.5 * out_pos.w, out_pos.w);
    *out_uv = uv;
    *out_t = ray.z;
    *out_turn = piece::turn(number);
    *out_kind = casts(number, own, view.lattice.x / view.count.z as f32);
}

/// Which lump casts a shadow on a sun map with texels `texel` wide, or -1 if
/// they are too wide for more than a disc, and its radius.
fn casts(number: u32, own: f32, texel: f32) -> Vec2 {
    let kind = if texel < 0.2 * own {
        piece::kind(number, own)
    } else {
        -1.0
    };
    vec2(kind, own)
}

/// Whether the ray of sunlight that crosses the plane z = 0 at `q` comes near
/// anything in view on its way through the ring. The finer map is a square, and
/// what the camera sees of it a wedge.
fn shades_what_is_seen(view: &View, q: Vec2, own: f32) -> bool {
    let top = view.groups[0].w as f32;
    if top <= 0.0 {
        return true;
    }
    let sun = view.sun.truncate() * (top / view.sun.z);
    let to = vec3(q.x, q.y, 0.0) - view.eye.truncate();
    let (a, b) = (to + sun, to - sun);
    let (right, up) = (view.right.truncate(), view.up.truncate());
    let ahead = up.cross(right);
    // The particle's own radius, that of the one in its shadow, larger far away,
    // and some texels.
    let beside = own
        + view.grade.w
        + 4.0 * view.eye.w * a.length().max(b.length())
        + 8.0 * view.near.z / view.count.w as f32;
    // How far a point is outside of an edge of the picture.
    let past = |p: Vec3, side: Vec3, tan: f32| {
        (p.dot(side) - tan * p.dot(ahead)) / (1.0 + tan * tan).sqrt()
    };
    let out = |side: Vec3, tan: f32| past(a, side, tan).min(past(b, side, tan)) > beside;
    !(out(right, view.right.w)
        || out(-right, view.right.w)
        || out(up, view.up.w)
        || out(-up, view.up.w))
}

/// The finer sun map around the camera: the nearest image of each particle.
#[spirv(vertex)]
pub fn near_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] shown: &[Vec4],
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
    out_t: &mut f32,
    #[spirv(flat)] out_turn: &mut Vec4,
    #[spirv(flat)] out_kind: &mut Vec2,
) {
    let ray = sun_ray(view, shown[instance as usize].truncate());
    let number = shown[instance as usize].w as u32;
    let own = own(view, number);
    let uv = corner(vertex) * MOST;
    let centre = vec2(view.near.x, view.near.y);
    let d = nearest(view, vec2(ray.x, ray.y) - centre);
    let half = view.near.z;
    let reach = half + own * MOST / view.sun.z;
    let mut p = NOWHERE;
    if d.x.abs() < reach && d.y.abs() < reach && shades_what_is_seen(view, centre + d, own) {
        let q = (d + shadow(view, uv) * own) / half;
        p = vec4(q.x, q.y, 0.5, 1.0);
    }
    *out_pos = p;
    *out_uv = uv;
    *out_t = ray.z;
    *out_turn = piece::turn(number);
    *out_kind = casts(number, own, 2.0 * half / view.count.w as f32);
}

/// How far up the ray the particle's sunlit side is. The map keeps the most.
#[spirv(fragment)]
pub fn sun_fs(
    uv: Vec2,
    t: f32,
    #[spirv(flat)] turn: Vec4,
    #[spirv(flat)] kind: Vec2,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(descriptor_set = 2, binding = 0)] lumps: &Lumps,
    #[spirv(descriptor_set = 2, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let r2 = uv.dot(uv);
    if r2 > MOST * MOST {
        spirv_std::arch::kill();
    }
    let sun = view.sun.truncate();
    let z = sun.z;
    let flat = (1.0 - z * z).max(0.0).sqrt();
    let mut reach = 1.0;
    if kind.x >= 0.0 {
        // Across the light, the disc's two axes.
        let per = 1.0 / flat.max(1.0e-6);
        let along = vec3(sun.x * z * per, sun.y * z * per, -flat);
        let across = vec3(-sun.y * per, sun.x * per, 0.0);
        let way = (along * uv.x + across * uv.y) / r2.sqrt().max(1.0e-4);
        reach = piece::edge(lumps, smp, &piece::piece(kind.x, turn), way, 1.5);
    }
    if r2 > reach * reach {
        spirv_std::arch::kill();
    }
    let top = t + kind.y * ((reach * reach - r2).sqrt() - uv.x * flat / z);
    *out = vec4(top, 0.0, 0.0, 0.0);
}

/// Share of nine texels around `at` (in texels) that the sun reaches at height
/// `t`, weighted so that it changes smoothly with `at`.
fn sunlit(map: &Flat, at: Vec2, t: f32, wrap: i32) -> f32 {
    let base = (at - Vec2::splat(0.5)).round();
    let off = at - Vec2::splat(0.5) - base;
    let (x0, y0) = (base.x as i32, base.y as i32);
    let mut sum = 0.0;
    let mut all = 0.0;
    let mut k = 0;
    while k < 9 {
        let (i, j) = (k % 3 - 1, k / 3 - 1);
        let wx = 1.5 - (i as f32 - off.x).abs();
        let wy = 1.5 - (j as f32 - off.y).abs();
        let w = wx.max(0.0) * wy.max(0.0);
        let mut x = x0 + i;
        let mut y = y0 + j;
        if wrap > 0 {
            x = (x + wrap) % wrap;
            y = (y + wrap) % wrap;
        }
        let top: Vec4 = map.fetch_with(IVec2::new(x, y), lod(0u32));
        if top.x <= t {
            sum += w;
        }
        all += w;
        k += 1;
    }
    sum / all
}

/// [`sunlit`] for a texel that is wider than a pixel: from 16 texels, so that
/// the edge of a shadow is a line and not a saw, and as sharp as that allows.
fn sunlit_near(map: &Flat, at: Vec2, t: f32) -> f32 {
    let base = (at - Vec2::splat(0.5)).floor();
    let f = at - Vec2::splat(0.5) - base;
    let (x0, y0) = (base.x as i32, base.y as i32);
    // Cubic B-spline.
    let part = |f: f32, k: i32| {
        let g = 1.0 - f;
        let six = if k == 0 {
            g * g * g
        } else if k == 1 {
            4.0 - 6.0 * f * f + 3.0 * f * f * f
        } else if k == 2 {
            4.0 - 6.0 * g * g + 3.0 * g * g * g
        } else {
            f * f * f
        };
        six / 6.0
    };
    let mut sum = 0.0;
    let mut k = 0;
    while k < 16 {
        let (i, j) = (k % 4, k / 4);
        let top: Vec4 = map.fetch_with(IVec2::new(x0 + i - 1, y0 + j - 1), lod(0u32));
        if top.x <= t {
            sum += part(f.x, i) * part(f.y, j);
        }
        k += 1;
    }
    smoothstep(0.2, 0.8, sum)
}

/// Share of the sunlight that gets past the other particles to `p`, on a
/// surface facing `n`.
fn sunlight(view: &View, sun_map: &Flat, near_map: &Flat, p: Vec3, n: Vec3) -> f32 {
    let texels = view.count.w as f32;
    // Moved off the surface by about a texel, so that it does not shade itself.
    let fine = 2.0 * view.near.z / texels;
    let ray = sun_ray(view, p + n * (1.2 * fine + 0.004));
    let q = vec2(ray.x - view.near.x, ray.y - view.near.y) / view.near.z.max(1e-3);
    if view.near.z > 0.0 && q.x.abs() < 0.98 && q.y.abs() < 0.98 {
        let at = (vec2(q.x, -q.y) * 0.5 + Vec2::splat(0.5)) * texels;
        let t = ray.z + 1.2 * fine / view.sun.z;
        let pixel = (p - view.eye.truncate()).length() * view.eye.w;
        if fine > 2.5 * pixel {
            return sunlit_near(near_map, at, t);
        }
        return sunlit(near_map, at, t, 0);
    }
    let texels = view.count.z as f32;
    let coarse = view.lattice.x / texels;
    let ray = sun_ray(view, p + n * (1.2 * coarse + 0.004));
    let c = fract(to_map(view, vec2(ray.x, ray.y)));
    let at = vec2(c.x, 1.0 - c.y) * texels;
    sunlit(
        sun_map,
        at,
        ray.z + 1.2 * coarse / view.sun.z,
        texels as i32,
    )
}

/// Light from the boulder, of colour `base`, towards `to_eye`. `lit` is the share
/// of sunlight that arrives, `open` the share of the sky that is not blocked.
/// `round` is the sphere's own normal, `n` that of its uneven surface. `icy` is
/// how much it shines and lets light through its edge.
#[allow(clippy::too_many_arguments)]
fn light(
    view: &View,
    base: Vec3,
    round: Vec3,
    n: Vec3,
    to_eye: Vec3,
    lit: f32,
    open: f32,
    icy: f32,
) -> Vec3 {
    let sun = view.sun.truncate();
    // Bumps catch no light past the edge of night, which is soft: ice lets a
    // little light through.
    let day = n.dot(sun).max(0.0) * smoothstep(-0.02, 0.30, round.dot(sun)) * lit;
    let half = (sun + to_eye).normalize();
    let facing = clamp01(n.dot(to_eye));
    let edge = 1.0 - facing;
    let edge = edge * edge * edge;
    let glint = clamp01(n.dot(half));
    let glint = icy * (0.16 * glint.powf(18.0) + 0.9 * glint.powf(160.0));
    // The planet is a wide, warm lamp. The rest of the sky is almost black, but
    // the sunlit ring all around gives a little light, more from above.
    let from_planet = clamp01(0.35 + 0.65 * n.dot(view.planet.truncate()));
    let warm = vec3(1.0, 0.70, 0.42);
    let glow = warm * (0.75 * view.planet.w * from_planet * from_planet);
    let sky = vec3(0.012, 0.018, 0.030) * (0.55 + 0.55 * n.z);
    // Light seen through thin edges, against the sun and the planet.
    let against = clamp01(-to_eye.dot(sun));
    let through = icy * (0.55 * edge * against * against * lit);
    let behind = clamp01(-to_eye.dot(view.planet.truncate()));
    let direct = vec3(1.0, 0.955, 0.88) * (2.5 * day * (0.35 + 0.65 * open));
    base * (direct + (glow + sky) * (open * open))
        + vec3(1.0, 0.97, 0.92) * (glint * day * open * 1.4)
        + vec3(0.70, 0.86, 1.0) * through
        + warm * (0.45 * view.planet.w * edge * behind * open)
}

/// For a piece too small to look around it: the share of the sky that others
/// leave open, and the light from them.
const OPEN: f32 = 0.5;
const BESIDE: f32 = 0.008;

/// More levels than a map has: one of 65536 squares a side would have so many.
const MOST_LEVELS: u32 = 16;

/// Optical depth of the ring seen from above at the place `at` of the map, from
/// level `level` of it.
///
/// `level` comes from a float. The constant ends the loop whatever that was: one that never
/// ends loses the card, and the program with it.
fn depth_in(view: &View, cover: &[f32], at: Vec2, level: u32) -> f32 {
    let mut from = 0;
    let mut m = view.cover.x as u32;
    let mut k = 0;
    while k < level && k < MOST_LEVELS {
        from += m * m;
        m /= 2;
        k += 1;
    }
    // Between the middles of four squares. It wraps with the patch.
    let p = fract(at) * m as f32 + Vec2::splat(m as f32 - 0.5);
    let base = p.floor();
    let t = p - base;
    let wrap = m - 1;
    let (r, c) = (base.x as u32, base.y as u32);
    let low = from + (r & wrap) * m;
    let high = from + ((r + 1) & wrap) * m;
    let (left, right) = (c & wrap, (c + 1) & wrap);
    let v00 = cover[(low + left) as usize];
    let v01 = cover[(low + right) as usize];
    let v10 = cover[(high + left) as usize];
    let v11 = cover[(high + right) as usize];
    let a = v00 + (v01 - v00) * t.y;
    let b = v10 + (v11 - v10) * t.y;
    a + (b - a) * t.x
}

/// The same as a mean over about `wide` radii.
fn depth_around(view: &View, cover: &[f32], at: Vec2, wide: f32) -> f32 {
    let square = view.lattice.x / view.cover.x;
    let level = (wide / square).max(1.0).log2().min(view.cover.y);
    let low = level.floor();
    let a = depth_in(view, cover, at, low as u32);
    if level - low < 0.01 {
        return a;
    }
    a + (depth_in(view, cover, at, low as u32 + 1) - a) * (level - low)
}

/// The tone curve, for brightness `x`, and back.
fn curve(x: f32) -> f32 {
    let k = 1.0 + 0.5 * x;
    1.0 - 1.0 / (k * k)
}

fn uncurve(y: f32) -> f32 {
    2.0 * (1.0 / (1.0 - y.min(0.98)).sqrt() - 1.0)
}

fn bright(c: Vec3) -> f32 {
    c.dot(vec3(0.2126, 0.7152, 0.0722))
}

/// What a camera sees of the ring in direction `dir`, whose plane is `away`
/// from it, if it takes in all particles at once: their light, and the share of
/// the view that they cover.
///
/// Particles lie as densely as the map says. Within a small area they are taken
/// to be spread at random, which gives the usual formulas for how many are
/// hidden behind others or in their shadow. The more of the space they fill,
/// the less they overlap. The numbers for that and for thin rings are fitted to
/// pictures in which every particle is drawn, at five settings and four angles
/// (docs/RING-PATCH.md, section 7).
fn from_afar(view: &View, cover: &[f32], dir: Vec3, away: f32) -> Vec4 {
    let q = view.eye.truncate() + dir * away;
    let steep = dir.z.abs().max(1.0e-3);
    let level = (1.0 - steep * steep).max(0.0).sqrt();
    let per = 1.0 / level.max(1.0e-3);
    let along = vec2(dir.x * per, dir.y * per);
    // Over the thickness of the ring, the line of sight goes over this much of
    // the plane. A pixel covers some of it, too.
    let pixel = view.eye.w * away;
    let height = view.cover.z;
    let reach = (height * level / steep).max(0.4 * pixel / steep);
    let wide = pixel.max(reach);
    let mut sum = 0.0;
    let mut k = 0;
    while k < 5 {
        let off = k as f32 - 2.0;
        let share = if k == 2 {
            0.403
        } else if k == 1 || k == 3 {
            0.244
        } else {
            0.0545
        };
        let at = to_map(view, vec2(q.x, q.y) + along * (off * reach));
        let depth = depth_around(view, cover, at, wide);
        sum += share * depth * (1.0 + 0.43 * depth / height);
        k += 1;
    }
    // Towards the horizon the ring thins out.
    let depth = sum * far(view).left_over(away);
    let covered = 1.0 - (-depth / steep).exp();
    // How much of what is in view the sun reaches, from the same side of the
    // ring or through it.
    let sun = view.sun.truncate();
    let seen = covered.max(1.0e-4) * steep;
    let lit = if dir.z < 0.0 {
        let both = 1.0 / steep + 1.0 / sun.z;
        let some = (1.0 - (-depth * both).exp()) / (both * seen);
        // These are the shadows in a thick ring. In a thin one, those that are
        // seen lie on top and are in the sun.
        let thick = 1.0 - (-(height - 1.2).max(0.0) / 12.0).exp();
        1.0 - (1.0 - some) * thick
    } else {
        let both = 1.0 / steep - 1.0 / sun.z;
        let sum = if (both * depth).abs() < 1.0e-3 {
            depth
        } else {
            (1.0 - (-depth * both).exp()) / both
        };
        (-depth / sun.z).exp() * sum / seen
    };
    // The mean over the half of a sphere that faces the eye, from six places,
    // each in the sun or not. The mean is one of what the screen shows, whose
    // tone curve takes more from what is bright.
    let to_eye = -dir;
    let a = to_eye.cross(view.up.truncate()).normalize();
    let b = a.cross(to_eye);
    let mut color = Vec3::ZERO;
    let mut shown = 0.0;
    let mut k = 0;
    while k < 6 {
        let (x, y, z) = if k == 0 {
            (0.45, 0.0, 0.893)
        } else if k == 1 {
            (-0.45, 0.0, 0.893)
        } else if k == 2 {
            (0.6, 0.6, 0.529)
        } else if k == 3 {
            (-0.6, 0.6, 0.529)
        } else if k == 4 {
            (-0.6, -0.6, 0.529)
        } else {
            (0.6, -0.6, 0.529)
        };
        let n = a * x + b * y + to_eye * z;
        let day = piece::light(view, ICE, n, to_eye, 1.0, OPEN, BESIDE, 0.0);
        let night = piece::light(view, ICE, n, to_eye, 0.0, OPEN, BESIDE, 0.0);
        color += day * lit + night * (1.0 - lit);
        let exposed = |c: Vec3| curve(bright(c) * view.sun.w);
        shown += exposed(day) * lit + exposed(night) * (1.0 - lit);
        k += 1;
    }
    // Six places make it a tenth too bright, and seen from low down the sides
    // in view are more in shade than the rest.
    let fitted = 0.9 * (1.0 - 0.3 * (-steep / 0.12).exp());
    let light = uncurve(fitted * covered * shown / 6.0) / view.sun.w;
    (color * (light / bright(color).max(1.0e-6))).extend(covered)
}

/// Full-screen triangle.
#[spirv(vertex)]
pub fn full_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(position)] out_pos: &mut Vec4,
    out_uv: &mut Vec2,
) {
    let x = if vertex == 1 { 3.0 } else { -1.0 };
    let y = if vertex == 2 { 3.0 } else { -1.0 };
    *out_pos = vec4(x, y, 0.0, 1.0);
    *out_uv = vec2((x + 1.0) * 0.5, (1.0 - y) * 0.5);
}

/// Now and then the big ring's `disc_fs` has no number for the pixel in the very
/// middle of the planet, and blurred, that would spread over a large square.
fn is_light(c: Vec4) -> bool {
    c.x >= 0.0 && c.y >= 0.0 && c.z >= 0.0
}

/// The next smaller level of the blurred picture.
#[spirv(fragment)]
pub fn shrink_fs(
    uv: Vec2,
    #[spirv(descriptor_set = 1, binding = 2)] larger: &Flat,
    #[spirv(descriptor_set = 1, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let c: Vec4 = larger.sample_by_lod(*smp, uv, 0.0);
    *out = c;
    if !is_light(c) {
        *out = Vec4::ZERO;
    }
}

/// A sphere on screen.
#[spirv(vertex)]
pub fn ball_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] shown: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] images: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] slots: &[u32],
    #[spirv(position)] out_pos: &mut Vec4,
    #[spirv(flat)] out_ball: &mut Vec4,
    #[spirv(flat)] out_id: &mut u32,
    #[spirv(flat)] out_turn: &mut Vec4,
    #[spirv(flat)] out_look: &mut Vec2,
) {
    let group = view.groups[(instance >> GROUP) as usize];
    let place = instance & ((1 << GROUP) - 1);
    let number = group.x + place / group.y;
    let image = images[number as usize];
    // All particles are taken as they lie in memory, a part of them by number.
    let mut slot = place % group.y;
    if group.z == 0 {
        slot = slots[((slot + image.w as u32) % view.count.x) as usize];
    }
    let p = shown[slot as usize];
    let centre = p.truncate() + image.truncate();
    let to = centre - view.eye.truncate();
    let away = to.length();
    let r = radius(view, away, p.w, image.w);
    *out_ball = centre.extend(r);
    *out_id = number * view.count.x + slot + 1;
    let px = r / (away * view.eye.w).max(1.0e-6);
    let most = r * (1.0 + (MOST - 1.0) * piece::relief(px));
    *out_turn = piece::turn(p.w as u32);
    let number = p.w as u32;
    *out_look = vec2(piece::kind(number, own(view, number)), px);
    if r <= 0.0 || away <= 1.02 * most {
        *out_pos = NOWHERE;
        return;
    }
    let r = most;
    let dir = to / away;
    let a = dir.cross(view.up.truncate()).normalize();
    let b = a.cross(dir);
    // The outline is a little larger than the sphere's own circle.
    let share = r / away;
    let c = corner(vertex) * (r / (1.0 - share * share).sqrt());
    *out_pos = in_front(view, centre + a * c.x + b * c.y, centre, r);
}

/// Clip position of `at`, with the depth where the sphere of radius `r` around
/// `centre` is nearest, and a hair more: no pixel of it has more than that.
/// So where something nearer is there already, the card leaves the sphere out
/// before it works out the exact depth. Everything drawn with `ball_fs` needs
/// this.
fn in_front(view: &View, at: Vec3, centre: Vec3, r: f32) -> Vec4 {
    let at = view.view_proj * at.extend(1.0);
    // `at.z` is the same for every point.
    let ahead = (view.view_proj * centre.extend(1.0)).w - r;
    let depth = if ahead > 1.001 * at.z {
        1.0001 * at.z / ahead
    } else {
        1.0
    };
    vec4(at.x, at.y, depth * at.w, at.w)
}

/// Direction from the eye through a pixel, not normalised.
fn ray(view: &View, at: Vec2) -> Vec3 {
    let right = view.right.truncate();
    let up = view.up.truncate();
    let x = (2.0 * at.x / view.lattice.w - 1.0) * view.right.w;
    let y = (1.0 - 2.0 * at.y / view.near.w) * view.up.w;
    up.cross(right) + right * x + up * y
}

/// Distance along unit vector `dir` to the sphere of radius `r` around `to`
/// (from the eye). Negative if it is missed.
fn enter(dir: Vec3, to: Vec3, r: f32) -> f32 {
    let along = to.dot(dir);
    let miss = to - dir * along;
    let rest = r * r - miss.dot(miss);
    if rest < 0.0 {
        return -1.0;
    }
    along - rest.sqrt()
}

/// The boulder. Its depth is never more than that of the triangle, see
/// `in_front`.
#[spirv(fragment(depth_replacing, depth_less))]
pub fn round_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(flat)] ball: Vec4,
    #[spirv(flat)] id: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(frag_depth)] out_depth: &mut f32,
    out: &mut u32,
) {
    let eye = view.eye.truncate();
    let dir = ray(view, vec2(at.x, at.y)).normalize();
    let t = enter(dir, ball.truncate() - eye, ball.w);
    if t <= 0.0 {
        spirv_std::arch::kill();
    }
    let clip = view.view_proj * (eye + dir * t).extend(1.0);
    *out_depth = clip.z / clip.w;
    *out = id;
}

/// A piece of ice, and here too the depth is never more than the triangle's.
#[spirv(fragment(depth_replacing, depth_less))]
pub fn ball_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(flat)] ball: Vec4,
    #[spirv(flat)] id: u32,
    #[spirv(flat)] turn: Vec4,
    // Which lump, and its radius in pixels.
    #[spirv(flat)] look: Vec2,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(descriptor_set = 2, binding = 0)] lumps: &Lumps,
    #[spirv(descriptor_set = 2, binding = 3)] smp: &Sampler,
    #[spirv(frag_depth)] out_depth: &mut f32,
    out: &mut u32,
) {
    let eye = view.eye.truncate();
    let dir = ray(view, vec2(at.x, at.y)).normalize();
    let one = piece::piece(look.x, turn);
    // Large ones have more to find on the way.
    let steps = 6 + (view.grade.x * (0.12 * look.y).max(6.0).min(20.0)) as u32;
    let to = ball.truncate() - eye;
    let t = piece::meets(lumps, smp, &one, dir, to, ball.w, look.y, steps);
    if t <= 0.0 {
        spirv_std::arch::kill();
    }
    let clip = view.view_proj * (eye + dir * t).extend(1.0);
    *out_depth = clip.z / clip.w;
    *out = id;
}

/// What a place on a sphere has around it.
#[derive(Copy, Clone)]
pub struct Around {
    /// Share of the light from all around that is let through.
    open: f32,
    /// The sunlight that others throw there, as a share of what a face turned to
    /// the Sun gets, and the direction it comes from, about as long as that.
    beside: f32,
    from: Vec3,
}

/// What the particles near particle `i` leave open and throw onto a point `out`
/// (unit vector) on its surface.
fn open_sky(
    view: &View,
    shown: &[Vec4],
    cells: &[u32],
    start: &[u32],
    large: &[u32],
    i: u32,
    out: Vec3,
) -> Around {
    let me = shown[i as usize];
    let own = own(view, me.w as u32);
    open_at(
        view,
        shown,
        start,
        large,
        cells[i as usize],
        me.truncate(),
        own,
        i,
        out,
    )
}

/// The cell of a place in the middle patch, or a little outside of it.
fn cell_of(view: &View, p: Vec3) -> u32 {
    let (size, m) = (view.lattice.x, view.count.y);
    let k = (p.x / size).round();
    let x = p.x / size - k + 0.5;
    let y = (p.y + k * view.lattice.z) / size;
    let y = y - y.round() + 0.5;
    let at = |q: f32| ((q * m as f32).max(0.0) as u32).min(m - 1);
    at(x) * m + at(y)
}

/// Where in its cell a place is, from 0 to 1 each way, with `m` cells a side.
fn place_in_cell(view: &View, p: Vec3, shift: f32, m: f32) -> Vec2 {
    let size = view.lattice.x;
    let k = (p.x / size).round();
    let y = (p.y + k * shift) / size;
    vec2(p.x / size - k + 0.5, y - y.round() + 0.5) * m
}

/// How far a place at `at` in its cell is from the cell `k` further, in cells.
fn beyond(k: i32, at: f32) -> f32 {
    if k > 0 {
        k as f32 - at
    } else if k < 0 {
        at - (k + 1) as f32
    } else {
        0.0
    }
}

/// Of many sizes, one hides the sky and gives light up to so many of its radii away.
const HIDES: f32 = 2.2;
/// Those larger than so many times the smallest have lists of their own
/// (`cosmos_gpu::sizes::Sizes::large`). There are few of them, but looking for
/// all others as far away as for them took five times as long.
const SPLIT: f32 = 2.5;

/// What is left of the sky, and what came instead, while going through those that
/// stand around.
#[derive(Copy, Clone)]
struct Left {
    open: f32,
    beside: f32,
    from: Vec3,
}

impl Left {
    /// Another sphere at `o`, for a place `out` from the centre of the lit one at
    /// `me`, `own` away. `per2` is 1 over the square of its radius, or 0 if all have
    /// radius 1.
    fn behind(self, view: &View, o: Vec4, me: Vec3, own: f32, per2: f32, out: Vec3) -> Self {
        let mixed = per2 > 0.0;
        let flat = nearest(view, vec2(o.x - me.x, o.y - me.y));
        let mut d = vec3(flat.x, flat.y, o.z - me.z) - out * own;
        if mixed {
            if d.dot(d) * per2 >= HIDES * HIDES {
                return self;
            }
            // In radii of the other one.
            d *= per2.sqrt();
        }
        let above = out.dot(d);
        let d2 = d.dot(d);
        // Below the horizon it hides nothing.
        if above <= -1.0 {
            return self;
        }
        let l2 = d2.max(1.0);
        let l = l2.sqrt();
        // Solid angle of the sphere, tilted towards the normal and fading at the
        // horizon.
        let up = above / l;
        let sink = clamp01((up * l + 1.0) * 0.5);
        let block = clamp01(up.max(0.0) + 0.25 * sink) / l2;
        let mut hides = 0.85 * block.min(1.0) * sink;
        if mixed {
            // Out of reach without a jump.
            hides *= clamp01((HIDES - l) * 1.25);
        }
        // How much of its lit side faces this place.
        let day = 0.5 - 0.5 * d.dot(view.sun.truncate()) / l;
        let gives = self.open * hides * day * day.sqrt();
        Self {
            open: self.open * (1.0 - hides),
            beside: self.beside + gives,
            from: self.from + d * (gives / l),
        }
    }
}

/// [`open_sky`] for a sphere of radius `own` at `me` in cell `cell`, leaving out
/// particle `i`.
#[allow(clippy::too_many_arguments)]
fn open_at(
    view: &View,
    shown: &[Vec4],
    start: &[u32],
    large: &[u32],
    cell: u32,
    me: Vec3,
    own: f32,
    i: u32,
    out: Vec3,
) -> Around {
    let mut sum = Left {
        open: 1.0,
        beside: 0.0,
        from: Vec3::ZERO,
    };
    let m = view.count.y as i32;
    let per_cell = view.lattice.x / m as f32;
    // Equal ones are so large that the cells beside this one will do. Of many sizes
    // these are the small ones, counted from the lit place itself.
    let mixed = view.grade.z > 0.0;
    let place = me + out * own;
    let mut c = cell as i32;
    let mut wide = 1;
    let split = SPLIT / (view.grade.y + view.grade.z).sqrt();
    let far = HIDES * split / per_cell;
    let mut within = Vec2::ZERO;
    if mixed {
        c = cell_of(view, place) as i32;
        wide = (far as i32 + 1).min((m - 2) / 2);
        within = fract(place_in_cell(view, place, view.lattice.z, m as f32));
    }
    let (cx, cy) = (c / m, c % m);
    let mut k = -wide;
    while k <= wide {
        let mut col = cx + k;
        let mut row = cy;
        let mut reach = wide;
        // Past the inner or outer edge the cells have slid along.
        if col < 0 || col >= m {
            let slid = view.lattice.z / per_cell;
            let to = if col < 0 { slid } else { -slid };
            // The neighbour across is this column seen from the other side.
            row = (cy as f32 - to).round() as i32;
            col = (col + m) % m;
            reach = wide + 1;
        }
        // How far this column is from the place, in cells, and what that leaves for
        // the rows. Where they have slid, all are looked at.
        let aside = beyond(k, within.x);
        let mut left = far * far - aside * aside;
        if reach > wide {
            left = 1.0e9;
        }
        let mut r = -reach;
        while r <= reach {
            let ahead = beyond(r, within.y);
            if mixed && ahead * ahead > left {
                r += 1;
                continue;
            }
            let line = (row + r + 4 * m) % m;
            let cell = (col * m + line) as usize;
            let mut j = start[cell];
            let end = start[cell + 1];
            while j < end {
                if j != i {
                    let o = shown[j as usize];
                    let mut small = 0.0;
                    if mixed {
                        small = per2(view, o.w as u32);
                    }
                    if small * split * split >= 1.0 || !mixed {
                        sum = sum.behind(view, o, me, own, small, out);
                    }
                }
                j += 1;
            }
            r += 1;
        }
        k += 1;
    }
    if mixed {
        sum = large_ones(view, shown, large, sum, me, own, i, out);
    }
    // Some of them are in shadow themselves, the more so the closer they stand.
    let much = 0.17 * (0.05 + 0.95 * sum.open * sum.open);
    Around {
        open: sum.open,
        beside: sum.beside * much,
        from: sum.from * much,
    }
}

/// The part of the large ones in [`open_at`], from their lists.
#[allow(clippy::too_many_arguments)]
fn large_ones(
    view: &View,
    shown: &[Vec4],
    large: &[u32],
    mut sum: Left,
    me: Vec3,
    own: f32,
    i: u32,
    out: Vec3,
) -> Left {
    let m = large[0] as i32;
    let per_cell = view.lattice.x / m as f32;
    let far = HIDES * view.grade.w / per_cell;
    let wide = (far as i32 + 1).min((m - 1) / 2);
    let at = place_in_cell(view, me + out * own, view.lattice.y, m as f32);
    let slid = view.lattice.y / per_cell;
    let cx = at.x.floor();
    let mut k = -wide;
    while k <= wide {
        let aside = beyond(k, at.x - cx);
        let left = far * far - aside * aside;
        let mut col = cx as i32 + k;
        // Past the inner or outer edge the squares have slid along.
        let mut y = at.y;
        if col < 0 {
            col += m;
            y -= slid;
        } else if col >= m {
            col -= m;
            y += slid;
        }
        let row = y.floor();
        let mut r = -wide;
        while r <= wide {
            let ahead = beyond(r, y - row);
            if ahead * ahead <= left {
                let line = (row as i32 + r + 4 * m) % m;
                let mut j = large[(1 + col * m + line) as usize];
                while j > 0 {
                    if j - 1 != i {
                        let o = shown[(j - 1) as usize];
                        sum = sum.behind(view, o, me, own, per2(view, o.w as u32), out);
                    }
                    j = large[(m * m) as usize + j as usize];
                }
            }
            r += 1;
        }
        k += 1;
    }
    sum
}

#[spirv(fragment)]
pub fn shade_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] shown: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] images: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] cells: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] start: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] large: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] cover: &[f32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] boulder: &[Vec4],
    #[spirv(descriptor_set = 1, binding = 0)] sun_map: &Flat,
    #[spirv(descriptor_set = 1, binding = 1)] near_map: &Flat,
    #[spirv(descriptor_set = 1, binding = 4)] ids: &Ids,
    #[spirv(descriptor_set = 1, binding = 6)] depth: &Flat,
    #[spirv(descriptor_set = 2, binding = 0)] lumps: &Lumps,
    #[spirv(descriptor_set = 2, binding = 1)] hollows: &Lumps,
    #[spirv(descriptor_set = 2, binding = 2)] frost: &Block,
    #[spirv(descriptor_set = 2, binding = 3)] smp: &Sampler,
    out: &mut Vec4,
) {
    let pixel = vec2(at.x, at.y);
    let id: UVec4 = ids.fetch_with(IVec2::new(at.x as i32, at.y as i32), lod(0u32));
    // The planet and the stars are dimmed, so that the ice stands out.
    let behind = 1.0 - BACKDROP;
    let dir = ray(view, pixel).normalize();
    // Far away, the more so the more particles each sphere there stands for,
    // this pixel shows all of those around the place where it sees the plane.
    let far_away = |away: f32| smoothstep(1.0, 2.5, away / view.far.x);
    let away = -view.eye.z / dir.z;
    let mut share = 0.0;
    if away > view.far.x && away < view.far.z {
        // Large clumps show with the spheres alone, and unless seen from
        // above, in all their depth.
        let large = smoothstep(20.0, 50.0, view.level.z / (view.eye.w * away));
        let slanted = 1.0 - smoothstep(0.6, 0.9, dir.z.abs());
        share = view.cover.w * far_away(away) * (1.0 - large * slanted);
    }
    let mut one = Vec3::ZERO.extend(behind);
    if id.x >= BOULDER {
        let image = images[(id.x - BOULDER) as usize];
        let ball = boulder::shade(
            view, shown, start, large, boulder, image, sun_map, near_map, dir,
        );
        one = ball.truncate().extend(1.0);
        // What is above the plane is in front of the ring's light.
        share *= far_away(ball.w);
        if ball.w < away {
            share = 0.0;
        }
    } else if id.x != 0 {
        // The place itself, from the depth.
        let deep: Vec4 = depth.fetch_with(IVec2::new(at.x as i32, at.y as i32), lod(0u32));
        let seen = ray(view, pixel) * (NEAR / deep.x.max(1.0e-9));
        let ball = particle(
            view, shown, images, cells, start, large, boulder, sun_map, near_map, lumps, hollows,
            frost, smp, id.x, dir, seen,
        );
        one = ball.truncate().extend(1.0);
        // A sphere close by may be in front of all that.
        share *= far_away(ball.w);
    }
    // Much of the work far away, so only where it shows.
    if share > 0.0 {
        let seen = from_afar(view, cover, dir, away);
        let all = seen
            .truncate()
            .extend(1.0 - (1.0 - seen.w) * (1.0 - behind));
        one = all * share + one * (1.0 - share);
    }
    *out = one;
}

/// Where depth is 1, as `patch_draw::endless` has it.
const NEAR: f32 = 0.05;

/// The light of the pixel in direction `dir`, which shows the piece `id` at the
/// place `seen` from the eye, and how far away the piece is.
#[allow(clippy::too_many_arguments)]
fn particle(
    view: &View,
    shown: &[Vec4],
    images: &[Vec4],
    cells: &[u32],
    start: &[u32],
    large: &[u32],
    boulder: &[Vec4],
    sun_map: &Flat,
    near_map: &Flat,
    lumps: &Lumps,
    hollows: &Lumps,
    frost: &Block,
    smp: &Sampler,
    id: u32,
    dir: Vec3,
    seen: Vec3,
) -> Vec4 {
    let n = view.count.x;
    let i = (id - 1) % n;
    let ball = shown[i as usize];
    let number = ball.w as u32;
    let eye = view.eye.truncate();
    let sun = view.sun.truncate();
    let image = images[((id - 1) / n) as usize];
    let to = ball.truncate() + image.truncate() - eye;
    let away = to.length();
    let r = radius(view, away, ball.w, image.w).max(1.0e-3);
    let px = r / (away.max(0.1) * view.eye.w);
    let own_radius = own(view, number);
    let one = piece::piece(piece::kind(number, own_radius), piece::turn(number));
    let s = piece::surface(
        lumps,
        hollows,
        frost,
        smp,
        &one,
        number,
        own_radius,
        (seen - to) / r,
        px,
        -dir,
        sun,
        view.grade.x,
    );
    let round = s.at.normalize();
    let shown_relief = piece::relief(px);
    // The smaller it is, the more of its own shadows are too small to see.
    let seen_of_it = shown_relief * (1.0 - (2.8 / px).min(1.0));

    let (mut open, mut beside) = (OPEN, BESIDE);
    let near = smoothstep(1.6, 4.0, px);
    if near > 0.0 {
        let a = open_sky(view, shown, cells, start, large, i, round);
        // It comes from one side: faces turned there get more of it.
        let faces =
            s.normal.dot(a.from).max(0.0) / round.dot(a.from).max(0.25 * a.beside).max(1.0e-6);
        let a_beside = a.beside * (0.25 + 0.75 * faces.min(2.5));
        open += (a.open - open) * near;
        beside += (a_beside - beside) * near;
    }
    let around = open;
    open *= boulder::leaves(view, boulder, ball.truncate(), round);
    let mut lit = 0.0;
    let day = s.normal.dot(sun);
    if day > 0.0 && s.lit > 0.0 {
        // A larger sphere far away has the light and shadow of the particle it
        // stands for, whose surface is here. The ray of light is followed from
        // where it entered the shell around the piece: the relief within has
        // been seen to.
        let most = 1.0 + (MOST - 1.0) * shown_relief;
        let up = s.at.dot(sun);
        let out = (most * most - s.at.dot(s.at) + up * up).max(0.0).sqrt() - up;
        let p = eye + to + (s.at + sun * out.max(0.0)) * own_radius;
        lit = s.lit * sunlight(view, sun_map, near_map, p, round);
    }
    // Where the ring thins out, less is left to stand in the light.
    let left = far(view).left(away);
    lit = 1.0 - (1.0 - lit) * left;
    open = 1.0 - (1.0 - open) * left;
    // White walls light their own hollows.
    let hollow = 1.0 - s.open;
    let own = 0.10 * hollow * clamp01(0.3 + 0.7 * round.dot(sun)) * around;
    beside = beside * s.open + own;
    // The light of the planet and the ring gets into them only from outside.
    let open = open * s.open * s.open.sqrt();
    piece::light(view, s.base, s.normal, -dir, lit, open, beside, seen_of_it).extend(away)
}

/// HDR to display, as the big ring's `tone_fs`: slope 1 at first, then slowly
/// levelling off, mostly on luminance.
fn tone(view: &View, c: Vec3) -> Vec3 {
    let c = c * view.sun.w;
    let l = bright(c);
    let kept = c * (curve(l) / l.max(1e-6));
    let each = vec3(curve(c.x), curve(c.y), curve(c.z));
    mix(each, kept, 0.6).max(Vec3::ZERO).min(Vec3::ONE)
}

/// How far the pixel's centre is inside the outline of sphere `id`, in pixels.
/// Rgb of the result is the way out in the world, w that distance.
fn inside(
    view: &View,
    shown: &[Vec4],
    images: &[Vec4],
    boulder: &[Vec4],
    lumps: &Lumps,
    smp: &Sampler,
    id: u32,
    dir: Vec3,
) -> Vec4 {
    if id >= BOULDER {
        return boulder::within(view, boulder, images[(id - BOULDER) as usize], dir);
    }
    let n = view.count.x;
    let ball = shown[((id - 1) % n) as usize];
    let image = images[((id - 1) / n) as usize];
    let to = ball.truncate() + image.truncate() - view.eye.truncate();
    let r = radius(view, to.length(), ball.w, image.w);
    let round = outline(view, to, r, dir);
    let px = r / (to.length() * view.eye.w);
    if piece::relief(px) <= 0.0 {
        return round;
    }
    let number = ball.w as u32;
    let kind = piece::kind(number, own(view, number));
    let one = piece::piece(kind, piece::turn(number));
    let out = piece::misses(lumps, smp, &one, dir, to, r, px);
    round.truncate().extend(-out * px)
}

/// The same for a sphere of radius `r` whose middle is at `to` from the eye.
fn outline(view: &View, to: Vec3, r: f32, dir: Vec3) -> Vec4 {
    let along = to.dot(dir);
    let miss = dir * along - to;
    let l = miss.length();
    // At the outline the sphere is seen edge on, at this distance.
    let away = (to.dot(to) - r * r).max(0.01).sqrt();
    (miss / l.max(1e-6)).extend((r - l) / (away * view.eye.w))
}

#[spirv(fragment)]
pub fn final_fs(
    #[spirv(frag_coord)] at: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] view: &View,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] shown: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] images: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] boulder: &[Vec4],
    #[spirv(descriptor_set = 1, binding = 2)] blurred: &Flat,
    #[spirv(descriptor_set = 1, binding = 3)] smp: &Sampler,
    #[spirv(descriptor_set = 1, binding = 4)] ids: &Ids,
    #[spirv(descriptor_set = 1, binding = 5)] hdr: &Flat,
    #[spirv(descriptor_set = 2, binding = 0)] lumps: &Lumps,
    #[spirv(descriptor_set = 2, binding = 3)] frost_smp: &Sampler,
    out: &mut Vec4,
) {
    // Decoration: a glow, wider and fainter with every level.
    let uv = vec2(at.x / view.lattice.w, at.y / view.near.w);
    let mut glow = Vec3::ZERO;
    let mut level = 0;
    while level < 5 {
        let c: Vec4 = blurred.sample_by_lod(*smp, uv, level as f32);
        glow += c.truncate() * 0.2;
        level += 1;
    }
    let glow = glow * view.far.w;
    let (w, h) = (view.lattice.w as i32, view.near.w as i32);
    let (x, y) = (at.x as i32, at.y as i32);
    let id_at = |x: i32, y: i32| {
        let q = IVec2::new(x.max(0).min(w - 1), y.max(0).min(h - 1));
        let v: UVec4 = ids.fetch_with(q, lod(0u32));
        v.x
    };
    let color = |x: i32, y: i32| {
        let q = IVec2::new(x.max(0).min(w - 1), y.max(0).min(h - 1));
        let mut v: Vec4 = hdr.fetch_with(q, lod(0u32));
        if !is_light(v) {
            // Close by, it looks the same.
            v = hdr.fetch_with(IVec2::new((q.x - 3).max(0), q.y), lod(0u32));
        }
        tone(view, v.truncate() + glow)
    };
    let dir = ray(view, vec2(at.x, at.y)).normalize();
    let id = id_at(x, y);
    let mut c = color(x, y);
    let beside = [
        id_at(x + 1, y),
        id_at(x - 1, y),
        id_at(x, y + 1),
        id_at(x, y - 1),
    ];
    // Most pixels are not at an edge.
    let same = beside[0] == id && beside[1] == id && beside[2] == id && beside[3] == id;
    if id != 0 && same {
        // Ice against ice of the same piece: a speck or a ledge that stands out
        // from all four beside it is finer than a pixel, and would flicker.
        let near = |x: i32, y: i32| -> Vec3 {
            let v: Vec4 = hdr.fetch_with(IVec2::new(x, y), lod(0u32));
            v.truncate()
        };
        let (a, b) = (near(x + 1, y), near(x - 1, y));
        let (d, e) = (near(x, y + 1), near(x, y - 1));
        let mean = (a + b + d + e) * 0.25;
        let own: Vec4 = hdr.fetch_with(IVec2::new(x, y), lod(0u32));
        if is_light(own) {
            let (la, lb, ld, le) = (bright(a), bright(b), bright(d), bright(e));
            let (l, m) = (bright(own.truncate()), bright(mean));
            let hi = l.max(la.max(lb)).max(ld.max(le));
            let lo = l.min(la.min(lb)).min(ld.min(le));
            let sharp = (hi - lo) / hi.max(1.0e-4);
            let much = 0.75
                * smoothstep(0.05, 0.6, (l - m).abs() / (hi - lo).max(1.0e-4))
                * smoothstep(0.1, 0.4, sharp);
            if much > 0.0 {
                c = mix(c, tone(view, mean + glow), much);
            }
        }
    }
    if id != 0 && !same {
        // Just inside its own outline: some of what is behind shows.
        let e = inside(view, shown, images, boulder, lumps, frost_smp, id, dir);
        if e.w < 0.5 {
            let sx = e.truncate().dot(view.right.truncate());
            let sy = -e.truncate().dot(view.up.truncate());
            let (mut dx, mut dy) = (0, 0);
            if sx.abs() > 0.38 {
                dx = if sx > 0.0 { 1 } else { -1 };
            }
            if sy.abs() > 0.38 {
                dy = if sy > 0.0 { 1 } else { -1 };
            }
            if id_at(x + dx, y + dy) == id {
                // An uneven outline does not always face away from the middle.
                (dx, dy) = if beside[0] != id {
                    (1, 0)
                } else if beside[1] != id {
                    (-1, 0)
                } else if beside[2] != id {
                    (0, 1)
                } else {
                    (0, -1)
                };
            }
            c = mix(color(x + dx, y + dy), c, clamp01(0.5 + e.w));
        }
    }
    // Just outside the outline of a sphere beside it that is in front.
    let mut k = 0;
    while k < 4 && !same {
        let (dx, dy) = if k == 0 {
            (1, 0)
        } else if k == 1 {
            (-1, 0)
        } else if k == 2 {
            (0, 1)
        } else {
            (0, -1)
        };
        let other = beside[k];
        if other != 0 && other != id {
            let e = inside(view, shown, images, boulder, lumps, frost_smp, other, dir);
            if e.w > -0.5 && e.w < 0.0 {
                c = mix(c, color(x + dx, y + dy), 0.5 + e.w);
            }
        }
        k += 1;
    }
    // Half a step of noise hides bands in the dark gradients.
    let n = (hash3(x, y, 1) - 0.5) / 255.0;
    let step = vec3(c.x.sqrt(), c.y.sqrt(), c.z.sqrt()) * 1.9 + Vec3::splat(0.077);
    *out = (c + step * n).extend(1.0);
}
