//! Vapour, melt in drops and dust, as a volume (research/notes/broken-look.md, "third try"):
//! what flies by itself is spread over the cells of a box, sunlight goes through the box, and
//! each ray adds up what the cells on its way glow by their own heat and throw back of the
//! Sun's light. So thick places are bright or dark like a surface, thin ones are veils, and
//! one stands before the other.

use crate::bodies::{shone, Body};
use crate::noise::smooth;
use crate::pieces::Seen;
use crate::thin::{cooled, dice, part, WIDEST};
use crate::{at, glow, molten, put, sunlit_once, Flat, Look};
use spirv_std::arch::{atomic_i_add, IndexUnchecked};
use spirv_std::float::vec2_to_f16x2;
use spirv_std::glam::{vec2, vec3, vec4, IVec2, UVec3, Vec3, Vec4};
use spirv_std::memory::Scope;
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

type Box3 = spirv_std::Image!(3D, type = f32, sampled);

/// Numbers for each cell: how much light it holds back, that times its heat, and times how
/// much of it is vapour.
pub const EACH: u32 = 3;
/// Whole numbers for 1.
const ONE: f32 = 4096.0;

fn add(cells: &mut [u32], i: u32, x: f32) {
    // SAFETY: only atomics touch the cells while others may; `i` is below their number.
    unsafe {
        atomic_i_add::<u32, { Scope::QueueFamily as u32 }, 0>(
            cells.index_unchecked_mut(i as usize),
            (x * ONE + 0.5) as u32,
        );
    }
}

/// Every piece that flies by itself, as points in the room that it has, drawn out along its
/// way.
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
    if one.place.w <= 0.0 || one.out.w < 0.02 {
        return;
    }
    let (room, lump, vapour) = (one.speed.w, one.place.w, one.heat.y);
    let wide = (room * (0.85 + 0.4 * vapour)).max(lump).min(WIDEST * lump);
    // Far from all others there is too little of it to be seen.
    let lost = smooth(3.0, WIDEST, room / lump);
    let x = one.place.truncate();
    let mut much = look.cells.w * smooth(0.05, 0.6, one.out.w) * (1.0 - 0.85 * lost);
    // Rock that was never molten breaks into blocks more than into dust.
    much *= 1.0 - 0.6 * smooth(1.9, 1.4, one.heat.x);
    if look.home[1].w > 0.0 {
        // What falls into the glowing clouds is part of them.
        let b = bodies[0].place;
        let high = (x - b.truncate()).length() / b.w.max(1e-3);
        much *= 1.0 - (2.4 * look.home[1].w).min(0.88) * (1.0 - smooth(1.03, 1.22, high));
    }
    // Cold ground that a wave lifts is no cloud.
    let b = bodies[0].place;
    if b.w > 0.0 {
        let high = (x - b.truncate()).length() / b.w;
        much *= 1.0
            - smooth(2.15, 1.85, crate::fell::let_go(look, &one))
                * (1.0 - smooth(1.05, 1.14, high));
    }
    let cell = look.haze.w;
    let points = look.cells.z as u32;
    // As much as a ball of it holds back, over the face of a cell.
    let each = much * 3.1416 * lump * lump / (cell * cell * points as f32);
    if each * ONE < 0.05 {
        return;
    }
    let kelvin = 1e-3 * cooled(&one);
    let v = one.speed.truncate();
    let fast = v.length();
    let way = v * (1.0 / fast.max(1e-6)) * (1.3 * wide * fast.min(1.0));
    let n = look.cells.x as i32;
    let mut k = 0;
    while k < points {
        let h = dice(one.made.z as u32, k + 1);
        let g = dice(h, 77);
        let a = 6.2832 * part(h, 0);
        let z = 2.0 * part(h, 10) - 1.0;
        let far = part(h, 20);
        let out = (1.0 - z * z).max(0.0).sqrt();
        let p = x
            + vec3(out * a.cos(), out * a.sin(), z) * (wide * (0.15 + 0.95 * far * far.sqrt()))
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
                add(cells, to, w);
                add(cells, to + 1, w * kelvin);
                add(cells, to + 2, w * vapour);
                c += 1;
            }
        }
        k += 1;
    }
}

fn read(cells: &[u32], n: i32, x: i32, y: i32, z: i32) -> Vec3 {
    if x < 0 || y < 0 || z < 0 || x >= n || y >= n || z >= n {
        return Vec3::ZERO;
    }
    let i = EACH * ((z * n + y) * n + x) as u32;
    vec3(
        at(cells, i) as f32,
        at(cells, i + 1) as f32,
        at(cells, i + 2) as f32,
    ) * (1.0 / ONE)
}

/// For each cell: how much light a length of it holds back, how hot it is, how much of it is
/// vapour, and how much of the Sun's light gets there.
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
    // Its neighbours smooth it: the points are few.
    let sides = read(cells, n, x - 1, y, z)
        + read(cells, n, x + 1, y, z)
        + read(cells, n, x, y - 1, z)
        + read(cells, n, x, y + 1, z)
        + read(cells, n, x, y, z - 1)
        + read(cells, n, x, y, z + 1);
    let own = read(cells, n, x, y, z) * 0.34 + sides * 0.11;
    let mut out = Vec4::ZERO;
    if own.x > 1e-4 {
        let cell = look.haze.w;
        let sun = look.sun.truncate();
        let mut deep = 0.35 * own.x;
        let mut far = 1.0;
        let mut k = 0;
        while k < 9 {
            let p = vec3(x as f32, y as f32, z as f32) + Vec3::splat(0.5) + sun * far;
            let long = 0.55 * far + 0.5;
            deep += read(cells, n, p.x as i32, p.y as i32, p.z as i32).x * long;
            far += long;
            k += 1;
        }
        let place =
            look.haze.truncate() + (vec3(x as f32, y as f32, z as f32) + Vec3::splat(0.5)) * cell;
        // Light that is thrown on several times gets deeper than light that is not.
        let lit = 0.75 * (-deep).exp() + 0.25 * (-0.25 * deep).exp();
        out = vec4(
            own.x / cell,
            own.y / own.x,
            own.z / own.x,
            lit * sunlit_once(lamp, shade, place),
        );
    }
    // Four halves, for a copy into the picture that is read: not every card can write to one
    // of this kind.
    let i = 2 * ((z * n + y) * n + x) as u32;
    put(to, i, vec2_to_f16x2(vec2(out.x, out.y)));
    put(to, i + 1, vec2_to_f16x2(vec2(out.z, out.w)));
}

/// Turned askew, so that the edges of the noise's cells do not lie on each other.
fn turned(x: Vec3) -> Vec3 {
    vec3(
        0.36 * x.x + 0.48 * x.y - 0.80 * x.z,
        -0.80 * x.x + 0.60 * x.y,
        0.48 * x.x + 0.64 * x.y + 0.60 * x.z,
    )
}

/// How far strands stray to the side, over their way.
const STRAYS: f32 = 0.22;

/// The speed with which something left that is `d` from there after a time `t`, and `x` from the
/// middle of a world so `wide` that pulls as the Earth does: a straight way and the fall in that
/// time, by the pull halfway.
fn left_with(d: Vec3, x: Vec3, t: f32, wide: f32) -> Vec3 {
    let half = x - d * 0.4;
    let r = half.length().max(0.9 * wide);
    d * (1.0 / t) + half * (0.5 * t * wide * wide * wide / (r * r * r)).min(2.0 / t)
}

/// Along the ray of a pixel. The picture is half as large as the whole one.
#[spirv(fragment)]
#[allow(clippy::too_many_arguments)]
pub fn haze_fs(
    #[spirv(frag_coord)] frag: Vec4,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] bodies: &[Body; 2],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] colours: &[Vec4],
    #[spirv(descriptor_set = 0, binding = 3)] own: &Box3,
    #[spirv(descriptor_set = 0, binding = 4)] smp: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 5)] grain: &Box3,
    #[spirv(descriptor_set = 0, binding = 6)] again: &spirv_std::Sampler,
    #[spirv(descriptor_set = 0, binding = 7)] front: &Flat,
    #[spirv(descriptor_set = 0, binding = 8)] shines: &Flat,
    out: &mut Vec4,
) {
    let uv = vec2(2.0 * frag.x / look.size.x, 2.0 * frag.y / look.size.y);
    let ray = look.ahead.truncate()
        + look.right.truncate() * ((2.0 * uv.x - 1.0) * look.right.w)
        + look.up.truncate() * ((1.0 - 2.0 * uv.y) * look.up.w);
    let eye = look.eye.truncate();
    let cell = look.haze.w;
    let wide = cell * look.cells.x;
    // Where the ray is in the box.
    let over = |x: f32| if x.abs() < 1e-6 { 1e6 } else { 1.0 / x };
    let one = vec3(over(ray.x), over(ray.y), over(ray.z));
    let a = (look.haze.truncate() - eye) * one;
    let b = (look.haze.truncate() + Vec3::splat(wide) - eye) * one;
    let (low, high) = (a.min(b), a.max(b));
    let mut t = low.x.max(low.y).max(low.z).max(0.05);
    let mut end = high.x.min(high.y).min(high.z);
    let first: Vec4 = front.fetch(IVec2::new((2.0 * frag.x) as i32, (2.0 * frag.y) as i32));
    if first.x > 0.0 {
        end = end.min(1.0 / first.x);
    }
    *out = Vec4::ZERO;
    if t >= end {
        return;
    }
    let long = ray.length();
    let step = 0.8 * cell / long;
    // Not all rays begin at the same depth, or one would see layers.
    t += step * part(dice(frag.x as u32, frag.y as u32), 3);
    // What flies away freely grows with time: so do the wisps in it.
    let grown = 1.0 / (1.0 + 45.0 * look.home[2].w);
    let later = 0.75 * smooth(0.5, 1.5, 24.0 * look.home[2].w);
    let from = bodies[0].place.truncate() + look.hit.truncate() * bodies[0].place.w;
    let middle = bodies[0].place.truncate();
    let wide_of = bodies[0].place.w;
    // In the units of the run. Not all of it left at once: the Moon needs minutes to go in.
    let since = (24.0 * look.home[2].w + 0.02) * (1.0 / 0.224);
    let sun = look.sun.truncate();
    let c = ray.dot(sun) / long;
    // Dust throws more light on than back.
    let ahead = 0.75 + 0.55 * c + 0.45 * c * c;
    let (mut light, mut left) = (Vec3::ZERO, 1.0f32);
    // `thrown_back` for as little light as gets into the cloud, without its logarithm.
    let melt = molten::thrown_back(Vec3::ONE, 1.0) * (molten::FILM / (1.0 + molten::FILM).ln());
    let mut bent = Vec4::splat(-1.0);
    let most = look.cells.y as u32;
    let mut k = 0;
    while k < most && t < end && left > 0.015 {
        let x = eye + ray * t;
        let q = (x - look.haze.truncate()) * (1.0 / wide);
        let c: Vec4 = own.sample_by_lod(*smp, q, 0.0);
        if c.x < 2e-3 {
            t += 1.6 * step;
            k += 1;
            continue;
        }
        // Nothing holds it up or swirls it around, as air would: it falls freely, and what one
        // sees together left together. So its streaks follow the speed with which it must have
        // left to be here now. They bend, for the slow falls back while the fast flies on.
        let v = left_with(x - from, x - middle, since, wide_of);
        let r = v.length().max(0.02);
        let way = v * (1.0 / r);
        // Grains that hit each other on the way out gather in strands, and those stray a little
        // to the side: a tenth of the way at most (Kadono et al. 2020).
        // (That changes slowly along the ray: every second step looks it up.)
        if k & 1 == 0 || bent.x < 0.0 {
            bent = grain.sample_by_lod(*again, v * 0.045 + Vec3::splat(0.61), 0.0);
        }
        let way =
            way + (vec3(bent.x, bent.y, bent.x * 0.5 + bent.y * 0.5) - Vec3::splat(0.5)) * STRAYS;
        // It is thrown out unevenly to all sides, for no two worlds are smooth balls: few broad
        // rays, finer ones in them, none as strong or as fast as the next.
        let broad: Vec4 = grain.sample_by_lod(*again, way * 0.085 + Vec3::splat(0.15), 0.0);
        let fine: Vec4 = grain.sample_by_lod(*again, way * 0.30 + Vec3::splat(0.47), 0.0);
        let reach = 0.55 + 2.6 * fine.y * broad.y;
        let ray =
            1.0 * (broad.x - 0.46) + 0.75 * (fine.x - 0.48) - 0.30 * (r - reach).max(0.0).min(1.5);
        // Later much of it falls back and crosses what still rises: then there are no streaks.
        let w = (x - from) * grown;
        let w = (way * (0.62 + 0.42 * r)).lerp(w * (1.9 / grown).min(3.0), later);
        let a: Vec4 = grain.sample_by_lod(*again, w * 1.7, 0.0);
        let b: Vec4 = grain.sample_by_lod(*again, turned(w) * 4.3 + Vec3::splat(0.3), 0.0);
        let c3: Vec4 =
            grain.sample_by_lod(*again, turned(turned(w)) * 10.0 + Vec3::splat(0.7), 0.0);
        let wisp = 2.0 * (a.x - 0.5) + 1.2 * (b.y - 0.5) + 0.8 * (c3.x - 0.5);
        let deep = c.x * (3.6 * wisp + 6.0 * (1.0 - later) * ray).exp() * step * long;
        // Of a cloud one sees the layer where drops form, at 2,300 K or little more.
        let over = (c.y / 2.3).max(1.0);
        let kelvin = 1e3
            * c.y.min(2.3)
            * over.powf(0.30)
            * (1.0 + (0.12 + 0.16 * smooth(2.2, 3.4, c.y)) * wisp).max(0.3);
        // Where it is thin it has become drops and dust: dark threads between what glows.
        let dusty = smooth(0.10, -0.75, wisp + 0.5 * ray) * smooth(3.2, 2.2, c.y);
        let kelvin = kelvin * (1.0 - 0.38 * dusty);
        let deep = deep * (1.0 + 2.0 * dusty);
        let holds = 1.0 - (-deep).exp();
        // Cold rock vapour is grey-brown dust.
        let pale = vec3(0.25, 0.215, 0.19) * (1.0 + 0.9 * wisp).max(0.25);
        let day = look.sun.w * 0.32 * ahead * c.w;
        // Most of that is held back by the cloud itself.
        let share = shone(shines, bodies, x, Vec3::ZERO).x * (0.05 / 2.6);
        let all = pale * (day + 0.004)
            + melt * (pale * share * (1.0 / (1.0 + 0.36 * molten::FILM * pale.y * share)))
            + glow(look, colours, kelvin);
        light += all * (left * holds);
        left *= 1.0 - holds;
        t += step;
        k += 1;
    }
    *out = light.extend(1.0 - left);
}
