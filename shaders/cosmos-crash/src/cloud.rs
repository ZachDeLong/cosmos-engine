//! What is thrown out when moons of ice break (research/notes/ice-look.md, C to E): fog of ice
//! and of rock in a box of cells. Ice throws nearly all light on, so light goes deep into it:
//! a sheet of it has a lit side and a soft grey one, where rock dust would be black.

use crate::bodies::Body;
use crate::ice::{cooled, hot, tint, white};
use crate::noise::smooth;
use crate::pieces::{Seen, THIN};
use crate::thin::{dice, part, WIDEST};
use crate::{at, corner, put, seen, sunlit_by, Flat, Look};
use spirv_std::arch::{atomic_i_add, kill, IndexUnchecked};
use spirv_std::float::vec2_to_f16x2;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, UVec3, Vec2, Vec3, Vec4};
use spirv_std::memory::Scope;
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

pub type Box3 = spirv_std::Image!(3D, type = f32, sampled);

/// Numbers for each cell: how much light its ice stops, how much its rock, and that times the
/// rock's heat.
pub const EACH: u32 = 3;
/// Whole numbers for 1.
const ONE: f32 = 4096.0;
/// So many times as deep as the box has it a cloud is for what lies in its shadow: the depth of
/// a piece is cut there (`look.cells.w`).
const MORE: f32 = 8.0;
/// Of light that enters thick ice this comes through a depth of `t`: 1 / (1 + LOSS t).
const LOSS: f32 = 0.11;
/// Of all that light the cloud stops only this share here: what flies out lies in clumps and
/// threads that nobody can see, with gaps between them. By eye.
const FEW: f32 = 0.004;
/// What one sees of it lies about so deep, as the box has it: where the Sun stands behind the
/// eye it has all of the light there.
const SKIN: f32 = 1.2;
/// Its folds take some of the light away: with this a thick one still sends back what it
/// should (`scene::ice::tests`).
const FULL: f32 = 1.26;
/// A ray ends when no more than this is still to be seen behind it.
const ENOUGH: f32 = 0.07;
/// Pixels of the picture for one of the fog's.
pub const ROUGH: f32 = 2.0;

/// How much light the matter of a piece stops, over what a ball as large as it would. Never
/// molten: 0.001 m^2/kg, by the sizes that broken ice has. Molten: frozen spray of a
/// millimetre, 1.6; and of what boiled 0.3 froze to grains of 3 micrometres, 540.
fn stops(one: &Seen) -> f32 {
    // A ball of a piece of ice has 4.1e-8 m^2/kg.
    let icy = one.made.x < -0.5;
    let (melt, vapour) = (one.heat.z, one.heat.y);
    let spray = if icy {
        1.6 * melt + 162.0 * vapour
    } else {
        0.6 * melt
    };
    (0.001 + spray) * 2.4e7 * FEW
}

/// How far around its middle the matter of a piece is spread.
pub fn spread(one: &Seen, bodies: &[Body; 2]) -> f32 {
    let (room, lump) = (one.speed.w.max(one.made.y), one.made.y);
    // A dispersed piece represents a knot, not a uniform fill of the gap to its
    // neighbour. Keep the compact cloud unchanged. Use the same width for chips.
    let space = room.min(WIDEST * lump);
    let gap = (space - 2.2 * lump).max(0.0);
    let travel = (one.speed.truncate() - bodies[0].speed.truncate()).length() * one.made.w;
    let loose = smooth(0.5, 4.0, travel / lump.max(1e-6));
    1.4 * (space - 0.78 * loose * gap)
}

#[test]
fn the_halo_of_loose_ice_grows_without_filling_the_gap() {
    let mut piece = Seen {
        place: Vec4::ZERO,
        out: Vec4::ZERO,
        heat: Vec4::ZERO,
        speed: Vec4::ZERO,
        made: Vec4::ONE,
    };
    let bodies = [Body {
        place: Vec4::ZERO,
        speed: Vec4::ZERO,
        spin: Vec4::ZERO,
        turned: Vec4::W,
    }; 2];
    let mut previous = 0.0;
    for k in 0..=120 {
        let room = k as f32 * 0.1;
        piece.speed.w = room;
        piece.speed.x = 0.0;
        assert_eq!(spread(&piece, &bodies), 1.4 * room.max(1.0).min(WIDEST));
        piece.speed.x = 5.0;
        let width = spread(&piece, &bodies);
        assert!(width >= previous && width < 5.2);
        if room <= 2.2 {
            assert_eq!(width, 1.4 * room.max(1.0));
        }
        previous = width;
    }
}

/// How far the matter of a piece has been pulled apart: 1 as long as it hides what is behind
/// it. After that it flies in clumps and threads with ever more gaps between them, which are
/// finer than anything here.
fn whole(one: &Seen) -> f32 {
    let k = 2.2 / (one.speed.w / one.made.y).max(2.2);
    k * k * k.sqrt()
}

/// How much of it is fog and not yet a surface.
fn loose(one: &Seen) -> f32 {
    smooth(0.02, 0.55, one.out.w)
}

fn add(cells: &mut [u32], i: u32, x: f32) {
    // SAFETY: only atomics touch the cells while others may; `i` is below their number.
    unsafe {
        atomic_i_add::<u32, { Scope::QueueFamily as u32 }, 0>(
            cells.index_unchecked_mut(i as usize),
            (x * ONE + 0.5) as u32,
        );
    }
}

/// What one piece has flown since it is loose, no longer than its own room: along that its
/// matter is drawn out, for not all of it left with quite the same speed.
pub fn drawn(one: &Seen, bodies: &[Body; 2]) -> Vec3 {
    let v = one.speed.truncate() - bodies[0].speed.truncate();
    // The centre already travels at v. Only unresolved velocity dispersion
    // broadens a knot along its path, not the length of the entire flight.
    let long = (v.length() * one.made.w * 0.12).min(1.4 * spread(one, bodies));
    v * (long / v.length().max(1e-6))
}

/// Every loose piece, as points in the room that it has.
#[spirv(compute(threads(64)))]
pub fn fill_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] cells: &mut [u32],
) {
    if id.x >= look.tables.w >> 1 {
        return;
    }
    let one = at(all, id.x);
    let there = loose(&one);
    if one.place.w <= 0.0 || there <= 0.0 {
        return;
    }
    let (wide, lump, cell) = (spread(&one, bodies), one.made.y, look.haze.w);
    let way = drawn(&one, bodies);
    let long = way.length();
    // Through the middle of its room. More than some depth is all the same to the eye.
    let deep = stops(&one) * lump * lump / (wide * (wide + long));
    // When both spacing and flight distance grow, gaps between unresolved
    // knots transmit more light. Apply this to shadows and direct views alike.
    let flight = (one.speed.truncate() - bodies[0].speed.truncate()).length() * one.made.w;
    let open =
        smooth(2.2, 6.0, one.speed.w / lump.max(1e-6)) * smooth(1.0, 8.0, flight / lump.max(1e-6));
    let deep = there * deep.min(look.cells.w * whole(&one)) * (1.0 - 0.85 * open);
    let points = (4.0 + 6.0 * (wide * (wide + long)) / (cell * cell)).min(look.cells.z) as u32;
    let each = deep * 3.1416 * wide * (wide + long) / (cell * cell * points as f32);
    if each * ONE < 0.5 {
        return;
    }
    let rock = one.made.x > -0.5;
    let kelvin = 1e-3 * cooled(1e3 * one.heat.x, one.made.w);
    let x = one.place.truncate();
    let n = look.cells.x as i32;
    let mut k = 0;
    while k < points {
        let h = dice(one.made.z as u32, k + 1);
        let g = dice(h, 77);
        let a = 6.2832 * part(h, 0);
        let z = 2.0 * part(h, 10) - 1.0;
        // Thick in the middle and thin outside, so that neighbours run into each other.
        let far = part(h, 20);
        let far = far * (1.35 - 0.95 * far + 0.9 * far * far);
        let out = (1.0 - z * z).max(0.0).sqrt();
        let p = x
            + vec3(out * a.cos(), out * a.sin(), z) * (wide * far)
            + way * (part(g, 0) + part(g, 10) - 1.0);
        let q = (p - look.haze.truncate()) * (1.0 / cell) - Vec3::splat(0.5);
        let f = q.floor();
        let t = q - f;
        let (i, j, l) = (f.x as i32, f.y as i32, f.z as i32);
        if i >= 0 && j >= 0 && l >= 0 && i < n - 1 && j < n - 1 && l < n - 1 {
            let mut c = 0;
            while c < 8 {
                let (dx, dy, dz) = (c & 1, c >> 1 & 1, c >> 2);
                let on = |d: i32, t: f32| if d == 1 { t } else { 1.0 - t };
                let w = each * on(dx, t.x) * on(dy, t.y) * on(dz, t.z);
                let to = EACH * (((l + dz) * n + j + dy) * n + i + dx) as u32;
                if rock {
                    add(cells, to + 1, w);
                    add(cells, to + 2, w * kelvin);
                } else {
                    add(cells, to, w);
                }
                c += 1;
            }
        }
        k += 1;
    }
}

fn cell(n: i32, x: i32, y: i32, z: i32) -> u32 {
    EACH * ((z * n + y) * n + x) as u32
}

/// How much light a cell stops.
fn read(cells: &[u32], n: i32, x: i32, y: i32, z: i32) -> f32 {
    if x < 0 || y < 0 || z < 0 || x >= n || y >= n || z >= n {
        return 0.0;
    }
    let i = cell(n, x, y, z);
    (at(cells, i) + at(cells, i + 1)) as f32 * (1.0 / ONE)
}

/// The same between the cells' middles, or near shadows would have their edges.
fn between(cells: &[u32], n: i32, p: Vec3) -> f32 {
    let q = p - Vec3::splat(0.5);
    let f = q.floor();
    let t = q - f;
    let (i, j, l) = (f.x as i32, f.y as i32, f.z as i32);
    let mut sum = 0.0;
    let mut c = 0;
    while c < 8 {
        let (dx, dy, dz) = (c & 1, c >> 1 & 1, c >> 2);
        let on = |d: i32, t: f32| if d == 1 { t } else { 1.0 - t };
        sum += read(cells, n, i + dx, j + dy, l + dz) * on(dx, t.x) * on(dy, t.y) * on(dz, t.z);
        c += 1;
    }
    sum
}

/// Its rock alone, and that times the heat.
fn stony(cells: &[u32], n: i32, x: i32, y: i32, z: i32) -> Vec2 {
    if x < 0 || y < 0 || z < 0 || x >= n || y >= n || z >= n {
        return Vec2::ZERO;
    }
    let i = cell(n, x, y, z);
    vec2(at(cells, i + 1) as f32, at(cells, i + 2) as f32) * (1.0 / ONE)
}

/// For each cell: how much light a length of it stops, which share of that is rock, how much of
/// the Sun's light comes there, and the heat of its rock.
#[spirv(compute(threads(4, 4, 4)))]
#[allow(clippy::too_many_arguments)]
pub fn light_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(uniform, descriptor_set = 0, binding = 1)] lamp: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] cells: &[u32],
    #[spirv(descriptor_set = 0, binding = 3)] shade: &Flat,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 4)] to: &mut [u32],
) {
    let n = look.cells.x as i32;
    let (x, y, z) = (id.x as i32, id.y as i32, id.z as i32);
    if x >= n || y >= n || z >= n {
        return;
    }
    let (a, b) = (read(cells, n, x - 1, y, z), read(cells, n, x + 1, y, z));
    let (c, d) = (read(cells, n, x, y - 1, z), read(cells, n, x, y + 1, z));
    let (e, f) = (read(cells, n, x, y, z - 1), read(cells, n, x, y, z + 1));
    // Its neighbours smooth it: the points are few.
    let own = read(cells, n, x, y, z) * 0.34 + (a + b + c + d + e + f) * 0.11;
    let mut out = Vec4::ZERO;
    if own > 1e-3 {
        let wide = look.haze.w;
        let sun = look.sun.truncate();
        let here = vec3(x as f32, y as f32, z as f32) + Vec3::splat(0.5);
        let mut deep = 0.35 * own;
        let mut far = 1.0;
        let mut k = 0;
        while k < 9 {
            let p = here + sun * far;
            let long = 0.55 * far + 0.5;
            deep += long
                * if k < 4 {
                    between(cells, n, p)
                } else {
                    read(cells, n, p.x as i32, p.y as i32, p.z as i32)
                };
            far += long;
            k += 1;
        }
        let place = look.haze.truncate() + here * wide;
        // What lies behind something solid has only light from its neighbours.
        deep += 120.0 * (1.0 - sunlit_by(lamp, shade, place, 0.02 * look.hit.w, 0.05 * look.hit.w));
        // Which side of the cloud this is.
        let lean = vec3(a - b, c - d, e - f);
        let long = lean.length();
        let sharp = smooth(0.05, 0.5, long / own.max(1e-3)) * smooth(0.3, 2.0, own);
        let faces = 0.5 + 0.5 * lean.dot(sun) / long.max(1e-6);
        let side = 1.0 + (0.10 + 1.0 * faces * faces.max(0.0).sqrt() - 1.0) * sharp;
        // Light that is thrown around in it meets the rock of the cells around too.
        let mut rock = stony(cells, n, x, y, z) * 0.34;
        let mut k = 0;
        while k < 6 {
            let d = if k % 2 == 0 { 1 } else { -1 };
            let (dx, dy, dz) = (
                if k / 2 == 0 { d } else { 0 },
                if k / 2 == 1 { d } else { 0 },
                if k / 2 == 2 { d } else { 0 },
            );
            rock += stony(cells, n, x + dx, y + dy, z + dz) * 0.11;
            k += 1;
        }
        let comes = side * ((1.0 + SKIN * MORE * LOSS) / (1.0 + MORE * LOSS * deep)).min(1.1);
        // Each times the first, so that a cell without fog says nothing between two.
        out = vec4(1.0, rock.x / own, comes, rock.y / own) * (own / wide);
    }
    let i = 2 * ((z * n + y) * n + x) as u32;
    put(to, i, vec2_to_f16x2(vec2(out.x, out.y)));
    put(to, i + 1, vec2_to_f16x2(vec2(out.z, out.w)));
}

/// How much of the Sun's light comes through the cloud to a place.
pub fn far_along(look: &Look, cloud: &Box3, smp: &spirv_std::Sampler, x: Vec3, sun: Vec3) -> f32 {
    let one = 1.0 / (look.haze.w * look.cells.x);
    let mut far = 0.7 * look.haze.w;
    let mut deep = 0.0;
    let mut k = 0;
    while k < 11 {
        let q = (x + sun * far - look.haze.truncate()) * one;
        let long = 0.35 * far + 0.5 * look.haze.w;
        let c: Vec4 = cloud.sample_by_lod(*smp, q, 0.0);
        let there = if q.min_element() > 0.0 && q.max_element() < 1.0 {
            1.0
        } else {
            0.0
        };
        deep += c.x * long * there;
        far += long;
        k += 1;
    }
    1.0 / (1.0 + 12.0 * deep)
}

/// The light within the fog at a place, and how much there is of that fog: what lies in it has
/// light from all sides.
pub fn light_in(look: &Look, cloud: &Box3, smp: &spirv_std::Sampler, x: Vec3) -> f32 {
    let q = (x - look.haze.truncate()) * (1.0 / (look.haze.w * look.cells.x));
    let c: Vec4 = cloud.sample_by_lod(*smp, q, 0.0);
    1.1 * c.z / c.x.max(1e-6) * (1.0 - (-2.0 * c.x * look.haze.w).exp())
}

/// From where to where there is fog in front of each pixel, in a small picture.
#[spirv(vertex)]
#[allow(clippy::too_many_arguments)]
pub fn reach_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] k: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Seen],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] lists: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 3)] bodies: &[Body; 2],
    #[spirv(position)] out: &mut Vec4,
    #[spirv(flat)] near: &mut Vec2,
) {
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *near = Vec2::ZERO;
    let one = at(all, at(lists, THIN * (look.tables.w >> 1) + k));
    let s = seen(look, one.place.truncate());
    let wide = spread(&one, bodies) + drawn(&one, bodies).length() + 2.0 * look.haze.w;
    if s.z < -wide {
        return;
    }
    // All of the picture if the eye is in it.
    let front = s.z - wide;
    let c = corner(vertex);
    *out = if front < 0.02 {
        vec4(c.x, c.y, 0.5, 1.0)
    } else {
        let c = c * (wide * s.z / front) + vec2(s.x, s.y);
        let edge = corner(vertex) * (24.0 / look.size.y);
        vec4(
            c.x / (look.right.w * s.z) + edge.x,
            c.y / (look.up.w * s.z) + edge.y,
            0.5,
            1.0,
        )
    };
    *near = vec2(1.0 / front.max(0.02), s.z + wide);
}

#[spirv(fragment)]
pub fn reach_fs(#[spirv(flat)] near: Vec2, out: &mut Vec4) {
    *out = vec4(near.x, near.y, 0.0, 0.0);
}

/// Turned askew, so that the edges of the noise's cells do not lie on each other.
fn askew(x: Vec3) -> Vec3 {
    vec3(
        0.36 * x.x + 0.48 * x.y - 0.80 * x.z,
        -0.80 * x.x + 0.60 * x.y,
        0.48 * x.x + 0.64 * x.y + 0.60 * x.z,
    )
}

/// How much light a grain throws on at this cosine, over one that throws it evenly.
fn ahead(c: f32) -> f32 {
    const G: f32 = 0.7;
    let k = 1.0 + G * G - 2.0 * G * c;
    (1.0 - G * G) / (k * k.sqrt())
}

/// Along the ray of a pixel, in a picture `ROUGH` times smaller than the whole one.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn fog_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] bodies: &[Body; 2],
    #[spirv(descriptor_set = 0, binding = 2)] own: &Box3,
    #[spirv(descriptor_set = 0, binding = 3)] smp: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 4)] grain: &Box3,
    #[spirv(descriptor_set = 0, binding = 5)] again: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 6)] front: &Flat,
    #[spirv(descriptor_set = 0, binding = 7)] reach: &Flat,
    out: &mut Vec4,
) {
    let there: Vec4 = reach.fetch(IVec2::new(
        (frag.x * ROUGH * (1.0 / 16.0)) as i32,
        (frag.y * ROUGH * (1.0 / 16.0)) as i32,
    ));
    if there.y <= 0.0 {
        kill();
    }
    let uv = vec2(ROUGH * frag.x / look.size.x, ROUGH * frag.y / look.size.y);
    let ray = look.ahead.truncate()
        + look.right.truncate() * ((2.0 * uv.x - 1.0) * look.right.w)
        + look.up.truncate() * ((1.0 - 2.0 * uv.y) * look.up.w);
    let eye = look.eye.truncate();
    let cell = look.haze.w;
    let wide = cell * look.cells.x;
    let over = |x: f32| if x.abs() < 1e-6 { 1e6 } else { 1.0 / x };
    let one = vec3(over(ray.x), over(ray.y), over(ray.z));
    let a = (look.haze.truncate() - eye) * one;
    let b = (look.haze.truncate() + Vec3::splat(wide) - eye) * one;
    let (low, high) = (a.min(b), a.max(b));
    let long = ray.length();
    // The nearest of it is thinned out, or one would see nothing but white.
    let near = 0.45 * look.how.w;
    let mut t = low
        .x
        .max(low.y)
        .max(low.z)
        .max(1.0 / there.x)
        .max(0.25 * near / long);
    let mut end = high.x.min(high.y).min(high.z).min(there.y);
    let first: Vec4 = front.fetch(IVec2::new(
        (frag.x * ROUGH * 0.5) as i32,
        (frag.y * ROUGH * 0.5) as i32,
    ));
    if first.x > 0.0 {
        // It is kept in steps of a two-thousandth, which one would see as rings.
        let any = (0.754_877_67 * frag.x + 0.569_840_3 * frag.y).fract() - 0.5;
        end = end.min((1.0 + any * 1e-3) / first.x);
    }
    *out = Vec4::ZERO;
    let step = 0.7 * cell / long;
    // Not by chance: so that four neighbours together have looked everywhere.
    let shift = (0.067_110_56 * frag.x + 0.005_837_15 * frag.y).fract();
    t += step * (52.982_918 * shift).fract();
    if t >= end {
        kill();
    }
    let unit = look.hit.w;
    // What flies away freely grows with time: so do the streaks in it.
    let grown = 1.0 / (unit * (1.0 + 3.0 * 24.0 * look.home[2].w));
    let from = bodies[0].place.truncate() + look.hit.truncate() * bodies[0].place.w;
    let sun = look.sun.truncate();
    let c = ray.dot(sun) / long;
    let on = ahead(c) * 0.25;
    let (mut light, mut left) = (Vec3::ZERO, 1.0f32);
    let (mut straight, mut glows) = (Vec3::ZERO, Vec3::ZERO);
    let mut k = 0;
    while k < 260 && t < end + 0.5 * step && left > ENOUGH {
        let x = eye + ray * t;
        let q = (x - look.haze.truncate()) * (1.0 / wide);
        let c: Vec4 = own.sample_by_lod(*smp, q, 0.0);
        if c.x * cell < 6e-3 {
            t += 2.2 * step;
            k += 1;
            continue;
        }
        // Nothing holds it up or swirls it around: it flies on straight ways from where it was
        // thrown out, so its streaks point away from there.
        let w = (x - from) * grown;
        let r = w.length();
        let ray3: Vec4 =
            grain.sample_by_lod(*again, w * (0.33 / r.max(0.02)) + Vec3::splat(0.15), 0.0);
        // Resolve finer folds farther from the launch point, where the
        // angular streaks would otherwise fill much of the view.
        let outer = smooth(0.4, 1.6, r);
        let at = askew(w) * ((2.6 + 2.2 * outer) * r.max(0.05).powf(-0.65)) + Vec3::splat(0.3);
        let b: Vec4 = grain.sample_by_lod(*again, at, 0.0);
        // What lies behind most of it needs no such care.
        let fine = if left > 0.4 {
            let c: Vec4 = grain.sample_by_lod(*again, askew(at) * 3.1, 0.0);
            c.x - 0.5
        } else {
            0.0
        };
        let turns = if left > 0.25 {
            let to = at + askew(sun) * (0.05 / r.max(0.3));
            let c: Vec4 = grain.sample_by_lod(*again, to, 0.0);
            b.y - c.y
        } else {
            0.0
        };
        // Not where they would all meet: there one would see a star.
        let rays = (1.1 * (ray3.x - 0.42) + 0.6 * (ray3.y - 0.42)) * smooth(0.2, 1.4, r);
        let wisp = 1.0 * (b.x - 0.5) + 1.1 * (b.y - 0.5) + 0.7 * fine;
        let much = (4.5 * wisp + 3.5 * rays).exp().min(4.0);
        let much = much * smooth(0.25 * near, near, t * long);
        // Only as much of the last step as lies before the ground.
        let before = ((end - t) / step + 0.5).max(0.0).min(1.0);
        let deep_here = c.x * much * step * long * before;
        let holds = 1.0 - (-deep_here).exp();
        // The side of each fold that looks at the Sun.
        let fold = (1.0 + (3.6 + 2.0 * outer) * turns).max(0.35).min(1.2)
            * (0.70 + 0.30 * much.min(1.0))
            * FULL;
        let all = 1.0 / c.x;
        let (rock, comes) = ((c.y * all).max(0.0).min(1.0), c.z * all);
        let kelvin = 1e3 * c.w / c.y.max(1e-6);
        let deep = (1.0 / comes.max(0.02) - 0.9).max(0.0) * (1.0 / LOSS);
        let own = tint(rock) * (white(rock) * left * holds);
        light += own * (comes * fold);
        straight += own * (on * (-deep).exp());
        glows += hot(look, kelvin) * (rock * left * holds);
        left *= 1.0 - holds;
        t += if deep_here < 0.04 || left < 0.4 {
            1.6 * step
        } else {
            step
        };
        k += 1;
    }
    // What would come after so little is left is no other than what is before it.
    left = ((left - ENOUGH) / (1.0 - ENOUGH)).max(0.0);
    let all = 1.0 / (1.0 - ENOUGH);
    light *= all;
    straight *= all;
    glows *= all;
    // Light finds its way back out of thick fog after many turns. Thin fog lets it go on: one
    // sees only what one grain threw to the eye.
    let thick = 0.05 + 0.95 * (1.0 - left) * (1.0 - left);
    let light = (light * thick + straight) * (look.sun.w * look.lit.w) + glows;
    *out = light.extend(1.0 - left);
}
