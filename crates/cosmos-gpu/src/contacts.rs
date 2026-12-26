//! Splashed ice that hits the ring near a solid moon (docs/COLLISIONS.md,
//! section 3, ADR-048). The rule is [`cosmos_reference::contacts`], and it is
//! invented.
//!
//! In one step of the ring, splashed ice flies two disc radii. Whether it hits
//! something is decided over a tenth of one. So the particles around the moon,
//! in a square that moves with it (the *zone*), take about twenty short steps for
//! each of the ring's:
//!
//! 1. [`choose`] lists every particle that will be in the zone during the coming
//!    step, and [`load`] reads where it is, seen from the moon.
//! 2. For each short step, [`fly`] moves them, lets them splash off the moon and
//!    counts them into cells, in each of which chance deals them into small
//!    hands. [`reduce`] and [`scan`], the ring patch's, turn the counts into
//!    places, [`list`] and [`rank`] put the particles of a hand in order, and
//!    [`meet`] pairs them, a few times. Hands with nothing fresh sit out.
//! 3. [`settle`] writes back those that something has touched. Then the ring takes
//!    its step as it always does, without them. So all others get what the ring's
//!    kernel says, and without a splash not a bit changes. In the same pass it
//!    lists the particles for the next zone, as [`choose`] does.
//!
//! What happens in the zone depends on the ring's state at a step, on the moon and
//! on the ring's density. When the short steps are worked out does not matter:
//! all at once in a seek, or a few in every frame in slow motion.
//!
//! Only *fresh* ice hits the ring: what has splashed or been knocked on since it
//! was last outside the zone. Two bits for every particle of the ring keep that.
//! Ice from earlier hits is all over the ring. If it counted, the whole square
//! would light up.

// Kernels clamp by hand, and a kernel's variable needs a value before its
// branches give it one.
#![allow(clippy::manual_clamp, unused_assignments)]

use crate::compact::{CAM, Chunk, Compact, fill, groups};
use crate::context::Client;
use crate::moons::Start;
use crate::packing::{Orbit, orbit_at};
use crate::patch::{BLOCK, reduce, scan};
use crate::solid::{HALF_TURN, MOST_WORK, TURN, add_light, chance, mix};
use crate::wh::{CUBE, PI32, TURN24, arg, upload_f32};
use cosmos_core::scenario::{RING_R_MAX, RING_R_MIN};
use cosmos_reference::contacts::{
    CELL, HAND, KEEP, LAYER, ORDER, PAIR, PLACE, ROUND, ROUNDS, hands,
};
use cosmos_reference::moons::{Moon, Moons, disc_radius};
use cosmos_reference::splash::{FASTEST, SCATTER, SHINE, SLOWEST};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

type V4 = Vector<f32, Const<4>>;

/// Half the zone's width, in disc radii.
pub const HALF: f64 = 4.0;
/// How far the ring may flow past the moon in a short step, in disc radii.
pub const STEP: f64 = 0.1;
/// A slower moon is not thrown: it goes with the ring, and what it splashes is
/// too slow to be seen. The same as for slow motion.
const THROWN: f64 = 0.08;
/// Fewest and most short steps for one of the ring's.
const PARTS: [u32; 2] = [8, 96];
/// Room for so many percent of the particles that an even ring could have in the
/// zone. With more in it than that, the ring does not stop the spray in this step.
const ROOM: u32 = 130;
/// One in so many of these places is only for those that are listed but not in it.
const FREE: u32 = 26;
/// Bytes for each of them.
const PLACE_BYTES: u64 = 100;

/// Paths are not quite straight, so the zone is wider by this on each side, and the
/// list of who is in it by a little more. In disc radii.
const BENT: f64 = 0.3;
const SPARE: f64 = 0.01;

/// Where in the zone's numbers the length of a short step is, and a 0.
const SHORT: usize = 11;
const ZERO: usize = 15;
/// Floats in front of the moon's path in the zone's numbers. 0 to 2: the moon at
/// the step, 3: its disc's radius, 4 to 6: its velocity, 7: half the width that
/// the list covers, 8: the ring's step, 9: G m, 10: how much of 7 is to spare, 12
/// to 14: the moon's velocity after the step.
const HEAD: usize = 16;

/// What has happened to a particle, as it is kept in two bits.
pub const SPLASHED: u32 = 1;
pub const KNOCKED: u32 = 2;
pub const MET: u32 = 3;

// ---------------------------------------------------------------- kernels

#[cube]
fn v4(a: f32, b: f32, c: f32, d: f32) -> V4 {
    let mut v = V4::new(a);
    v.insert(1usize, b);
    v.insert(2usize, c);
    v.insert(3usize, d);
    v
}

/// Whether a particle at (`x`, `y`, `z`) with this velocity comes within `wide` of
/// the moon along each axis at some time in the coming step, going straight on.
/// Not if it is lost.
#[cube]
#[allow(clippy::too_many_arguments)]
fn comes_near(zone: &[f32], wide: f32, x: f32, y: f32, z: f32, vx: f32, vy: f32) -> bool {
    let zero = u32::reinterpret(zone[ZERO]);
    let qx = kept(x - zone[0usize], zero);
    let qy = kept(y - zone[1usize], zero);
    let qz = z - zone[2usize];
    let nx = qx + firm(kept(vx - zone[4usize], zero), zone[8usize], zero);
    let ny = qy + firm(kept(vy - zone[5usize], zero), zone[8usize], zero);
    let low = 0.0f32 - wide;
    (qx < wide || nx < wide)
        && (qx > low || nx > low)
        && (qy < wide || ny < wide)
        && (qy > low || ny > low)
        && qz < wide
        && qz > low
}

/// Whether it is on the zone's list for the coming step.
#[cube]
pub(crate) fn in_zone(zone: &[f32], x: f32, y: f32, z: f32, vx: f32, vy: f32) -> bool {
    comes_near(zone, zone[7usize], x, y, z, vx, vy)
}

/// Put number `number` on the zone's list if it will be there in the coming step
/// or just outside, and return whether it is on it. `head[0]` counts those on it,
/// and `head[1]`, in [`load`], those that really will be there.
///
/// Two kernels do this, and the driver may round in each in its own way. So the
/// list has some more than are needed, and only [`load`] says who is in.
#[cube]
#[allow(clippy::too_many_arguments)]
pub(crate) fn enter(
    zone: &[f32],
    head: &[Atomic<u32>],
    who: &mut [u32],
    room: u32,
    number: u32,
    x: f32,
    y: f32,
    z: f32,
    vx: f32,
    vy: f32,
) -> bool {
    let there = in_zone(zone, x, y, z, vx, vy);
    if there {
        let slot = head[0usize].fetch_add(1u32);
        if slot < room {
            who[(2 * slot) as usize] = number;
        }
    }
    there
}

/// What has happened to a particle, if it is fresh. The ring's kernel leaves such a
/// one alone: [`settle`] has moved it already.
#[cube]
pub(crate) fn touched(fresh: &[u32], number: u32) -> u32 {
    (fresh[(number / 16u32) as usize] >> ((number % 16u32) * 2u32)) & 3u32
}

/// List the particles that will be in the zone, for the first step in which there
/// is one, or after going back.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn choose(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    tilts: &[u32],
    zone: &[f32],
    head: &[Atomic<u32>],
    who: &mut [u32],
    n: u32,
    first: u32,
    k: u32,
    room: u32,
    #[comptime] orbits: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let zero = u32::reinterpret(zone[ZERO]);
        let (x, y, z, vx, vy, _vz) = place_of(state, params, clock, tilts, i, k, zero, orbits);
        enter(zone, head, who, room, first + i, x, y, z, vx, vy);
    }
}

/// Where particle `i` of a chunk is at step `k`, and how it moves, from the planet.
#[cube]
#[allow(clippy::too_many_arguments)]
fn place_of(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    tilts: &[u32],
    i: u32,
    k: u32,
    zero: u32,
    #[comptime] orbits: bool,
) -> (f32, f32, f32, f32, f32, f32) {
    let b = (i * 4) as usize;
    let Orbit {
        r0,
        vc,
        h: _,
        turn0,
        rate,
    } = orbit_at(params, clock, i, orbits);
    let (cn, sn, ci, si) = lies(tilts[i as usize], zero);
    let (c, s) = turned(
        kept(clock_angle(turn0 + k * rate, zero) + state[b + 3], zero),
        zero,
    );
    // As `frame` has it.
    let a = kept(firm(c, cn, zero) + firm(s, sn, zero), zero);
    let e = kept(firm(s, cn, zero) - firm(c, sn, zero), zero);
    let (ac, ec) = (firm(a, ci, zero), firm(e, ci, zero));
    let r = firm(r0, kept(1.0f32 + state[b], zero), zero);
    let vc = kept(vc, zero);
    let out = firm(vc, state[b + 1], zero);
    let along = firm(vc, kept(1.0f32 + state[b + 2], zero), zero);
    let rx = kept(firm(a, cn, zero) - firm(ec, sn, zero), zero);
    let ry = kept(firm(a, sn, zero) + firm(ec, cn, zero), zero);
    let rz = firm(e, si, zero);
    let tx = kept(firm(e, cn, zero) + firm(ac, sn, zero), zero);
    let tx = kept(0.0f32 - tx, zero);
    let ty = kept(firm(ac, cn, zero) - firm(e, sn, zero), zero);
    let tz = firm(a, si, zero);
    (
        firm(r, rx, zero),
        firm(r, ry, zero),
        firm(r, rz, zero),
        kept(firm(out, rx, zero) + firm(along, tx, zero), zero),
        kept(firm(out, ry, zero) + firm(along, ty, zero), zero),
        kept(firm(out, rz, zero) + firm(along, tz, zero), zero),
    )
}

/// Read what is on the list, for those of one chunk: place and velocity seen from
/// the moon, and in `who` how the particle was tinted, and 4 if it has splashed
/// before. Whoever is not quite in the zone is not fresh here. What `fresh` says
/// stays, because all this may be done only for a picture. [`settle`] writes down who
/// is fresh after the step.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn load(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    flags: &[u32],
    tilts: &[u32],
    fresh: &[u32],
    zone: &[f32],
    head: &[Atomic<u32>],
    who: &mut [u32],
    pos: &mut [V4],
    vel: &mut [V4],
    room: u32,
    first: u32,
    n: u32,
    k: u32,
    #[comptime] orbits: bool,
) {
    let s = ABSOLUTE_POS;
    let listed = head[0usize].load();
    if (s as u32) < u32::min(listed, room) {
        let number = who[2 * s];
        if number >= first && number - first < n {
            let i = number - first;
            let zero = u32::reinterpret(zone[ZERO]);
            let (x, y, z, vx, vy, vz) = place_of(state, params, clock, tilts, i, k, zero, orbits);
            let mut is = touched(fresh, number);
            let wide = kept(zone[7usize] - zone[10usize], zero);
            if comes_near(zone, wide, x, y, z, vx, vy) {
                head[1usize].fetch_add(1u32);
            } else {
                is = 0u32;
            }
            let mut look = (flags[i as usize] >> 7u32) & 3u32;
            if tilts[i as usize] > 0u32 {
                look += 4u32;
            }
            who[2 * s + 1] = look;
            pos[s] = v4(x - zone[0usize], y - zone[1usize], z - zone[2usize], 0.0f32);
            vel[s] = v4(
                vx - zone[4usize],
                vy - zone[5usize],
                vz - zone[6usize],
                f32::cast_from(is),
            );
        }
    }
}

/// How many particles there are on the list. None if there were too many: then the
/// ring goes on as without this. Those in the zone are counted, because two kernels
/// make the list and may round its edge in two ways. What it has beyond them is far
/// less than the part of the room that stays free for it.
#[cube]
pub(crate) fn there(head: &[u32], room: u32) -> u32 {
    let mut n = head[0usize];
    if n > room || head[1usize] > room - room / FREE {
        n = 0u32;
    }
    n
}

// The driver has some freedom in how it rounds: it may merge a product and a sum into
// one operation, move the terms of a sum about, make `x y + y` of `(1 + x) y`, and divide
// in several ways. Nvidia's changes its mind while the program runs
// (research/notes/spray-rounding.md): the same input then gave other last bits for some
// of the ice that hits something, for a fraction of a second, and a run did not repeat.
// So what decides a particle's way through the short steps is written in single
// operations with [`kept`] between them, and tests/kernel_text.rs looks for any that it
// has missed. That this is enough was tried on one card with one driver. WGSL promises
// nothing of the kind, and does not say how `inverseSqrt` rounds, so another card may well
// give other bits. A driver that rounds in one way at a time repeats all the same.

/// Leave the driver its choice again, to see whether a test would notice (validation
/// only). To be set before the first kernel is made.
pub static LOOSE: AtomicBool = AtomicBool::new(false);

fn is_loose() -> bool {
    LOOSE.load(Ordering::Relaxed)
}

/// `x`, rounded here and now. `zero` is 0, read from a buffer, so the driver cannot
/// know that. It has to keep this step, and cannot merge what is before it with what
/// comes after.
#[cube]
fn kept(x: f32, zero: u32) -> f32 {
    if comptime![is_loose()] {
        x
    } else {
        f32::reinterpret(u32::reinterpret(x) | zero)
    }
}

/// `a b`, kept.
#[cube]
fn firm(a: f32, b: f32, zero: u32) -> f32 {
    kept(a * b, zero)
}

/// `a a' + b b' + c c'`, rounded in this order.
#[cube]
#[allow(clippy::too_many_arguments)]
fn sum_of(a: f32, a2: f32, b: f32, b2: f32, c: f32, c2: f32, zero: u32) -> f32 {
    let two = kept(firm(a, a2, zero) + firm(b, b2, zero), zero);
    kept(two + firm(c, c2, zero), zero)
}

/// One over the root of `x`, which is not negative.
#[cube]
fn per_root(x: f32, zero: u32) -> f32 {
    let x = f32::max(x, 1.0e-30f32);
    kept(f32::inverse_sqrt(x), zero)
}

/// One over `x`, which is not 0.
#[cube]
fn one_over(x: f32, zero: u32) -> f32 {
    let r = per_root(firm(x, x, zero), zero);
    firm(firm(x, r, zero), r, zero)
}

/// What pulls a particle at `q` from the moon, which is at `m`, away from the
/// moon's own path: the planet's tide and the moon.
#[cube]
#[allow(clippy::too_many_arguments)]
fn fall(
    qx: f32,
    qy: f32,
    qz: f32,
    mx: f32,
    my: f32,
    mz: f32,
    gm: f32,
    rad: f32,
    zero: u32,
) -> (f32, f32, f32) {
    let px = kept(mx + qx, zero);
    let py = kept(my + qy, zero);
    let pz = kept(mz + qz, zero);
    let a = cubed(per_root(sum_of(px, px, py, py, pz, pz, zero), zero), zero);
    let m = cubed(per_root(sum_of(mx, mx, my, my, mz, mz, zero), zero), zero);
    let b = kept(m - a, zero);
    // Inside the disc like a ball, as `over_cube` has it.
    let far = f32::max(sum_of(qx, qx, qy, qy, qz, qz, zero), firm(rad, rad, zero));
    let g = kept(a + firm(gm, cubed(per_root(far, zero), zero), zero), zero);
    (
        kept(firm(mx, b, zero) - firm(qx, g, zero), zero),
        kept(firm(my, b, zero) - firm(qy, g, zero), zero),
        kept(firm(mz, b, zero) - firm(qz, g, zero), zero),
    )
}

#[cube]
fn cubed(x: f32, zero: u32) -> f32 {
    firm(firm(x, x, zero), x, zero)
}

/// A stream of chances for number `n` at the short step `at`:
/// [`cosmos_reference::splash::chances`].
#[cube]
fn draw_three(n: u32, at: u32) -> (f32, f32, f32) {
    let a = mix(n ^ mix(at));
    let b = mix(a + 0x9e3779b9u32);
    let c = mix(b + 0x9e3779b9u32);
    (chance(a), chance(b), chance(c))
}

/// Cosine and sine of `x` and `quarter` quarters of a turn. `x` is at most an eighth
/// of a turn.
#[cube]
fn quarters(x: f32, quarter: u32, zero: u32) -> (f32, f32) {
    let x2 = firm(x, x, zero);
    let mut s = 2.755_731_9e-6f32;
    s = kept(firm(s, x2, zero) + -1.984_127e-4f32, zero);
    s = kept(firm(s, x2, zero) + 8.333_333e-3f32, zero);
    s = kept(firm(s, x2, zero) + -0.166_666_67f32, zero);
    let s = firm(kept(firm(s, x2, zero) + 1.0f32, zero), x, zero);
    let mut c = 2.480_158_7e-5f32;
    c = kept(firm(c, x2, zero) + -1.388_888_9e-3f32, zero);
    c = kept(firm(c, x2, zero) + 4.166_666_8e-2f32, zero);
    c = kept(firm(c, x2, zero) + -0.5f32, zero);
    let c = kept(firm(c, x2, zero) + 1.0f32, zero);
    let q = quarter % 4u32;
    let mut cos = c;
    let mut sin = s;
    if q == 1u32 {
        cos = kept(0.0f32 - s, zero);
        sin = c;
    } else if q == 2u32 {
        cos = kept(0.0f32 - c, zero);
        sin = kept(0.0f32 - s, zero);
    } else if q == 3u32 {
        cos = s;
        sin = kept(0.0f32 - c, zero);
    }
    (cos, sin)
}

/// Cosine and sine of this part of a full turn, from 0 to 1.
#[cube]
fn around(part: f32, zero: u32) -> (f32, f32) {
    // Exact, but for the last product.
    let quarter = f32::floor(firm(part, 4.0f32, zero) + 0.5f32);
    let rest = kept(part - firm(quarter, 0.25f32, zero), zero);
    let x = firm(rest, std::f32::consts::TAU, zero);
    quarters(x, quarter as u32, zero)
}

/// Cosine and sine of the angle `th`. In an old ring that is many turns, ahead or
/// behind: nothing brings the angle of ice back that has not splashed.
#[cube]
fn turned(th: f32, zero: u32) -> (f32, f32) {
    let q = f32::floor(firm(th, std::f32::consts::FRAC_2_PI, zero) + 0.5f32);
    // A quarter of a turn in three parts, the first ones with few digits, so that
    // little is lost (as in Cephes, by S. Moshier).
    let x = kept(th - firm(q, 1.570_312_5f32, zero), zero);
    let x = kept(x - firm(q, 4.837_513e-4f32, zero), zero);
    let x = kept(x - firm(q, 7.549_79e-8f32, zero), zero);
    // Which quarter of its turn, exactly.
    let turns = f32::floor(firm(q, 0.25f32, zero));
    quarters(x, (q - firm(turns, 4.0f32, zero)) as u32, zero)
}

/// The angle of the point (`x`, `y`), from -pi to pi. Not for the origin.
#[cube]
fn angle_of(y: f32, x: f32, zero: u32) -> f32 {
    let (ax, ay) = (f32::abs(x), f32::abs(y));
    let (low, high) = (f32::min(ax, ay), f32::max(ax, ay));
    // Below an eighth of a turn, and from there below half of that.
    let mut from = 0.0f32;
    let mut a = low;
    let mut b = high;
    if low > firm(high, 0.414_213_57f32, zero) {
        from = std::f32::consts::FRAC_PI_4;
        a = kept(low - high, zero);
        b = kept(low + high, zero);
    }
    let t = firm(a, one_over(b, zero), zero);
    let t2 = firm(t, t, zero);
    // Cephes' polynomial.
    let mut p = 8.053_745e-2f32;
    p = kept(firm(p, t2, zero) + -1.387_768_6e-1f32, zero);
    p = kept(firm(p, t2, zero) + 1.997_771_1e-1f32, zero);
    p = kept(firm(p, t2, zero) + -3.333_295e-1f32, zero);
    let small = kept(firm(firm(p, t2, zero), t, zero) + t, zero);
    let mut at = kept(from + small, zero);
    if ay > ax {
        at = kept(std::f32::consts::FRAC_PI_2 - at, zero);
    }
    if x < 0.0f32 {
        at = kept(std::f32::consts::PI - at, zero);
    }
    if y < 0.0f32 {
        at = kept(0.0f32 - at, zero);
    }
    at
}

/// [`crate::wh::turn_angle`].
#[cube]
fn clock_angle(base: u32, zero: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    kept(firm(f32::cast_from(shifted), TURN24, zero) - PI32, zero)
}

/// [`crate::solid::lie`].
#[cube]
fn lies(tilt: u32, zero: u32) -> (f32, f32, f32, f32) {
    let mut cn = 1.0f32;
    let mut sn = 0.0f32;
    let mut ci = 1.0f32;
    let mut si = 0.0f32;
    if tilt > 0u32 {
        let node = firm(f32::cast_from(tilt & 65535u32), TURN / 65536.0f32, zero);
        let steep = firm(f32::cast_from(tilt >> 16u32), HALF_TURN / 65535.0f32, zero);
        let (a, b) = turned(node, zero);
        let (c, d) = turned(steep, zero);
        cn = a;
        sn = b;
        ci = c;
        si = d;
    }
    (cn, sn, ci, si)
}

/// The orbit of a particle at (`px`, `py`, `pz`) with the velocity (`sx`, `sy`,
/// `sz`), both from the planet: δr, u, w, the angle along the orbit, and how it
/// lies. As at the end of `splash` in [`crate::solid`].
#[cube]
#[allow(clippy::too_many_arguments)]
fn orbit_of(
    px: f32,
    py: f32,
    pz: f32,
    sx: f32,
    sy: f32,
    sz: f32,
    r0: f32,
    vc: f32,
    zero: u32,
) -> (f32, f32, f32, f32, u32) {
    // Its plane, then its place in it.
    let lx = kept(firm(py, sz, zero) - firm(pz, sy, zero), zero);
    let ly = kept(firm(pz, sx, zero) - firm(px, sz, zero), zero);
    let lz = kept(firm(px, sy, zero) - firm(py, sx, zero), zero);
    let flat2 = kept(firm(lx, lx, zero) + firm(ly, ly, zero), zero);
    let all2 = kept(flat2 + firm(lz, lz, zero), zero);
    let lxy = firm(flat2, per_root(flat2, zero), zero);
    let far2 = sum_of(px, px, py, py, pz, pz, zero);
    let per_far = per_root(far2, zero);
    let far = firm(far2, per_far, zero);
    let turns = firm(angle_of(lxy, lz, zero), 65535.0f32 / HALF_TURN, zero);
    let mut steep = (turns + 0.5f32) as u32;
    if steep < 1u32 {
        steep = 1u32;
    }
    if steep > 65535u32 {
        steep = 65535u32;
    }
    let mut node = 0.0f32;
    if flat2 > 0.0f32 {
        node = angle_of(lx, kept(0.0f32 - ly, zero), zero);
    }
    if node < 0.0f32 {
        node = kept(node + TURN, zero);
    }
    let rises = ((firm(node, 65536.0f32 / TURN, zero) + 0.5f32) as u32) & 65535u32;
    let tilt = steep * 65536u32 + rises;
    // Measured from the node as stored, so that rounding it moves nothing.
    let node = firm(f32::cast_from(rises), TURN / 65536.0f32, zero);
    let (cn, sn, ci, si) = lies(tilt, zero);
    let on = kept(firm(px, cn, zero) + firm(py, sn, zero), zero);
    let side = kept(firm(py, cn, zero) - firm(px, sn, zero), zero);
    let off = kept(firm(side, ci, zero) + firm(pz, si, zero), zero);
    let all = firm(all2, per_root(all2, zero), zero);
    let speed = firm(all, per_far, zero);
    let per_vc = one_over(vc, zero);
    let out = firm(sum_of(px, sx, py, sy, pz, sz, zero), per_far, zero);
    (
        firm(kept(far - r0, zero), one_over(r0, zero), zero),
        firm(out, per_vc, zero),
        firm(kept(speed - vc, zero), per_vc, zero),
        kept(node + angle_of(off, on, zero), zero),
        tilt,
    )
}

/// One short step: `row` is where the moon's place at its start is in `zone`, and
/// `at` its number since the run began. `place` gets the particle's hand, counted
/// through all cells, or their number if it cannot hit anything, and how many came
/// into that before.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn fly(
    pos: &mut [V4],
    vel: &mut [V4],
    who: &[u32],
    head: &[u32],
    zone: &[f32],
    count: &[Atomic<u32>],
    wets: &[Atomic<u32>],
    place: &mut [u32],
    room: u32,
    row: u32,
    at: u32,
    side: u32,
    hands: u32,
    cell: f32,
    thick: f32,
) {
    let i = ABSOLUTE_POS;
    if (i as u32) < there(head, room) {
        let p = pos[i];
        let q = vel[i];
        let rad = zone[3usize];
        let gm = zone[9usize];
        let h = zone[SHORT];
        let zero = u32::reinterpret(zone[ZERO]);
        let mut x = p.extract(0usize);
        let mut y = p.extract(1usize);
        let mut z = p.extract(2usize);
        let mut vx = q.extract(0usize);
        let mut vy = q.extract(1usize);
        let mut vz = q.extract(2usize);
        let mut is = q.extract(3usize) as u32;
        let number = who[2 * i];
        let m = row as usize;
        let (ax, ay, az) = fall(x, y, z, zone[m], zone[m + 1], zone[m + 2], gm, rad, zero);
        let half = 0.5f32 * h;
        vx = kept(vx + firm(ax, half, zero), zero);
        vy = kept(vy + firm(ay, half, zero), zero);
        vz = kept(vz + firm(az, half, zero), zero);

        // Straight on, and off the moon if it is in the way.
        let mut since = 0.0f32;
        let ex = firm(vx, h, zero);
        let ey = firm(vy, h, zero);
        let ez = firm(vz, h, zero);
        let a = sum_of(ex, ex, ey, ey, ez, ez, zero);
        let b = sum_of(x, ex, y, ey, z, ez, zero);
        let c = kept(sum_of(x, x, y, y, z, z, zero) - firm(rad, rad, zero), zero);
        let root = kept(firm(b, b, zero) - firm(a, c, zero), zero);
        let mut meets = 2.0f32;
        if b < 0.0f32 {
            if c <= 0.0f32 {
                meets = 0.0f32;
            } else if root > 0.0f32 {
                let way = kept(b + firm(root, per_root(root, zero), zero), zero);
                meets = firm(kept(0.0f32 - way, zero), one_over(a, zero), zero);
            }
        }
        if meets <= 1.0f32 {
            let cx = kept(x + firm(ex, meets, zero), zero);
            let cy = kept(y + firm(ey, meets, zero), zero);
            let cz = kept(z + firm(ez, meets, zero), zero);
            let per_far = per_root(sum_of(cx, cx, cy, cy, cz, cz, zero), zero);
            let nx = firm(cx, per_far, zero);
            let ny = firm(cy, per_far, zero);
            let nz = firm(cz, per_far, zero);
            // The rule of `cosmos_reference::splash::leave`.
            let (one, two, three) = draw_three(number, at);
            let up = kept(2.0f32 * one - 1.0f32, zero);
            let flat2 = f32::max(kept(1.0f32 - firm(up, up, zero), zero), 0.0f32);
            let flat = firm(firm(flat2, per_root(flat2, zero), zero), SCATTER, zero);
            let (cos, sin) = around(two, zero);
            let mut ox = kept(nx + firm(flat, cos, zero), zero);
            let mut oy = kept(ny + firm(flat, sin, zero), zero);
            let mut oz = kept(nz + firm(SCATTER, up, zero), zero);
            let mut long2 = sum_of(ox, ox, oy, oy, oz, oz, zero);
            if long2 <= 1.0e-6f32 {
                ox = nx;
                oy = ny;
                oz = nz;
                long2 = 1.0f32;
            }
            let keep = kept(SLOWEST + firm(FASTEST - SLOWEST, three, zero), zero);
            let v2 = sum_of(vx, vx, vy, vy, vz, vz, zero);
            let v = firm(v2, per_root(v2, zero), zero);
            let fast = firm(firm(keep, v, zero), per_root(long2, zero), zero);
            vx = firm(ox, fast, zero);
            vy = firm(oy, fast, zero);
            vz = firm(oz, fast, zero);
            let left = firm(kept(1.0f32 - meets, zero), h, zero);
            x = kept(firm(nx, rad, zero) + firm(vx, left, zero), zero);
            y = kept(firm(ny, rad, zero) + firm(vy, left, zero), zero);
            z = kept(firm(nz, rad, zero) + firm(vz, left, zero), zero);
            since = meets;
            if is != 3u32 {
                is = 1u32; // SPLASHED
            }
        } else {
            x = kept(x + ex, zero);
            y = kept(y + ey, zero);
            z = kept(z + ez, zero);
        }
        let (bx, by, bz) = fall(
            x,
            y,
            z,
            zone[m + 4],
            zone[m + 5],
            zone[m + 6],
            gm,
            rad,
            zero,
        );
        vx = kept(vx + firm(bx, half, zero), zero);
        vy = kept(vy + firm(by, half, zero), zero);
        vz = kept(vz + firm(bz, half, zero), zero);
        pos[i] = v4(x, y, z, since);
        vel[i] = v4(vx, vy, vz, f32::cast_from(is));

        // Its cell, if it was in the ring's layer for some of the time.
        let wide = firm(f32::cast_from(side) * 0.5f32, cell, zero);
        let per_cell = one_over(cell, zero);
        let gx = f32::floor(firm(kept(x + wide, zero), per_cell, zero));
        let gy = f32::floor(firm(kept(y + wide, zero), per_cell, zero));
        let most = f32::cast_from(side);
        let all = side * side * hands;
        let mut into = all;
        if gx >= 0.0f32 && gx < most && gy >= 0.0f32 && gy < most {
            let (from, to) = within(
                kept(z + belongs(number, thick, zero), zero),
                vz,
                since,
                0.5f32 * thick,
                h,
                zero,
            );
            if from < to {
                let luck = chance(mix(number ^ mix(at ^ HAND)));
                into = (gy as u32 * side + gx as u32) * hands
                    + firm(luck, f32::cast_from(hands), zero) as u32;
                if is > 0u32 {
                    wets[into as usize].store(1u32);
                }
            }
        }
        let mut before = 0u32;
        if into < all {
            before = count[into as usize].fetch_add(1u32);
        }
        place[2 * i] = into;
        place[2 * i + 1] = before;
    }
}

/// Where in the ring's thickness a particle belongs.
#[cube]
fn belongs(number: u32, thick: f32, zero: u32) -> f32 {
    let part = kept(chance(mix(number ^ mix(PLACE))) - 0.5f32, zero);
    firm(part, thick, zero)
}

/// The part of the last short step, from `since` to 1, in which a particle now at
/// height `z` with speed `vz` was within `half` of the plane.
#[cube]
fn within(z: f32, vz: f32, since: f32, half: f32, h: f32, zero: u32) -> (f32, f32) {
    let e = firm(vz, h, zero);
    let mut from = 1.0f32;
    let mut to = 1.0f32;
    if f32::abs(e) < firm(1.0e-6f32, half, zero) {
        if f32::abs(z) < half {
            from = since;
        }
    } else {
        let per_e = one_over(e, zero);
        let a = 1.0f32 + firm(kept(half - z, zero), per_e, zero);
        let b = 1.0f32 - firm(kept(half + z, zero), per_e, zero);
        from = f32::max(f32::min(a, b), since);
        to = f32::min(f32::max(a, b), 1.0f32);
    }
    (from, to)
}

/// List the numbers of each hand's particles, in the order the atomics gave them.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn list(
    place: &[u32],
    start: &[u32],
    who: &[u32],
    head: &[u32],
    into: &mut [u32],
    room: u32,
    cells: u32,
) {
    let i = ABSOLUTE_POS;
    if (i as u32) < there(head, room) {
        let c = place[2 * i];
        if c < cells {
            into[(start[c as usize] + place[2 * i + 1]) as usize] = who[2 * i];
        }
    }
}

/// Put them in the order of their numbers in the ring, which is the same in every
/// run. Only in hands with something fresh; `place` then says of all others that
/// they are in none. `near` and `with` get the place and velocity of whoever plays.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn rank(
    place: &mut [u32],
    start: &[u32],
    wets: &[u32],
    who: &[u32],
    listed: &[u32],
    head: &[u32],
    pos: &[V4],
    vel: &[V4],
    near: &mut [V4],
    with: &mut [V4],
    zone: &[f32],
    room: u32,
    cells: u32,
    thick: f32,
    h: f32,
) {
    let i = ABSOLUTE_POS;
    if (i as u32) < there(head, room) {
        let c = place[2 * i];
        if c < cells {
            if wets[c as usize] == 0u32 {
                place[2 * i] = cells;
            } else {
                let zero = u32::reinterpret(zone[ZERO]);
                let number = who[2 * i];
                let first = start[c as usize];
                let mut k = first;
                for j in first..start[(c + 1) as usize] {
                    if listed[j as usize] < number {
                        k += 1u32;
                    }
                }
                place[2 * i + 1] = k;
                let p = pos[i];
                let q = vel[i];
                // When it was in the layer, and which chances it has.
                let z = kept(p.extract(2usize) + belongs(number, thick, zero), zero);
                let (from, to) = within(
                    z,
                    q.extract(2usize),
                    p.extract(3usize),
                    0.5f32 * thick,
                    h,
                    zero,
                );
                near[k as usize] = v4(from, to, f32::reinterpret(number), 0.0f32);
                with[k as usize] = q;
            }
        }
    }
}

/// One round: number k of a hand meets the one with which its number adds up to
/// what chance says. Both work out the same, and each writes its own velocity: to
/// `with_next`, or in the last round to where it belongs.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn meet(
    place: &[u32],
    start: &[u32],
    head: &[u32],
    near: &[V4],
    with: &[V4],
    with_next: &mut [V4],
    vel: &mut [V4],
    zone: &[f32],
    room: u32,
    side: u32,
    hands: u32,
    at: u32,
    round: u32,
    cell: f32,
    rad: f32,
    rate: f32,
    keep: f32,
    #[comptime] last: bool,
) {
    let i = ABSOLUTE_POS;
    if (i as u32) < there(head, room) {
        let hand = place[2 * i];
        if hand < side * side * hands {
            let own = place[2 * i + 1];
            let q = with[own as usize];
            let mut vx = q.extract(0usize);
            let mut vy = q.extract(1usize);
            let mut vz = q.extract(2usize);
            let mut is = q.extract(3usize) as u32;
            let first = start[hand as usize];
            let n = start[(hand + 1) as usize] - first;
            let k = own - first;
            let stream = at ^ (round * ROUND);
            let zero = u32::reinterpret(zone[ZERO]);
            let luck = chance(mix(hand ^ mix(stream ^ ORDER)));
            let sum = firm(luck, f32::cast_from(n), zero) as u32;
            let other = (sum + n - k) % n;
            if other != k {
                let theirs = (first + other) as usize;
                let o = with[theirs];
                let fresh = is + o.extract(3usize) as u32;
                let dx = kept(vx - o.extract(0usize), zero);
                let dy = kept(vy - o.extract(1usize), zero);
                let dz = kept(vz - o.extract(2usize), zero);
                let speed2 = sum_of(dx, dx, dy, dy, dz, dz, zero);
                let speed = firm(speed2, per_root(speed2, zero), zero);
                let a = near[own as usize];
                let b = near[theirs];
                let ends = f32::min(a.extract(1usize), b.extract(1usize));
                let begins = f32::max(a.extract(0usize), b.extract(0usize));
                let both = f32::max(kept(ends - begins, zero), 0.0f32);
                // The part of the cell that the moon leaves free.
                let c = hand / hands;
                let wide = firm(f32::cast_from(side) * 0.5f32, cell, zero);
                let column = kept(f32::cast_from(c % side) + 0.5f32, zero);
                let row = kept(f32::cast_from(c / side) + 0.5f32, zero);
                let gx = kept(firm(column, cell, zero) - wide, zero);
                let gy = kept(firm(row, cell, zero) - wide, zero);
                let far2 = kept(firm(gx, gx, zero) + firm(gy, gy, zero), zero);
                let per_far = per_root(far2, zero);
                let both_ways = kept(f32::abs(gx) + f32::abs(gy), zero);
                let across = firm(both_ways, firm(per_far, cell, zero), zero);
                let past = kept(firm(far2, per_far, zero) - rad, zero);
                let mut free = kept(0.5f32 + firm(past, one_over(across, zero), zero), zero);
                if free < 0.1f32 {
                    free = 0.1f32;
                }
                if free > 1.0f32 {
                    free = 1.0f32;
                }
                let often = firm(rate, one_over(free, zero), zero);
                let likely = firm(
                    firm(often, speed, zero),
                    firm(both, f32::cast_from(n), zero),
                    zero,
                );
                let mut low = u32::reinterpret(a.extract(2usize));
                let mut sign = 0.5f32;
                if other < k {
                    low = u32::reinterpret(b.extract(2usize));
                    sign = -0.5f32;
                }
                let (luck, two, three) = draw_three(low, stream ^ PAIR);
                if fresh > 0u32 && luck < likely {
                    let up = kept(2.0f32 * two - 1.0f32, zero);
                    let flat2 = f32::max(kept(1.0f32 - firm(up, up, zero), zero), 0.0f32);
                    let flat = firm(flat2, per_root(flat2, zero), zero);
                    let (cos, sin) = around(three, zero);
                    let fast = firm(firm(sign, keep, zero), speed, zero);
                    let wide = firm(flat, fast, zero);
                    vx = kept(
                        firm(kept(vx + o.extract(0usize), zero), 0.5f32, zero)
                            + firm(wide, cos, zero),
                        zero,
                    );
                    vy = kept(
                        firm(kept(vy + o.extract(1usize), zero), 0.5f32, zero)
                            + firm(wide, sin, zero),
                        zero,
                    );
                    vz = kept(
                        firm(kept(vz + o.extract(2usize), zero), 0.5f32, zero)
                            + firm(up, fast, zero),
                        zero,
                    );
                    if is % 2u32 == 1u32 {
                        is = 3u32; // MET
                    } else {
                        is = 2u32; // KNOCKED
                    }
                }
            }
            let now = v4(vx, vy, vz, f32::cast_from(is));
            if comptime![last] {
                vel[i] = now;
            } else {
                with_next[own as usize] = now;
            }
        }
    }
}

/// Give every fresh particle the orbit it has after the step, at step `k`, for
/// those of one chunk, and note in `fresh`, which is all 0, what has happened to
/// it. The ring's kernel then leaves them out.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn settle(
    pos: &[V4],
    vel: &[V4],
    who: &[u32],
    head: &[u32],
    zone: &[f32],
    params: &[u32],
    clock: &[u32],
    state: &mut [f32],
    tilts: &mut [u32],
    flags: &mut [u32],
    near: &mut [f32],
    fresh: &[Atomic<u32>],
    room: u32,
    row: u32,
    first: u32,
    n: u32,
    k: u32,
    #[comptime] orbits: bool,
) {
    let i = ABSOLUTE_POS;
    if (i as u32) < there(head, room) {
        let q = vel[i];
        let is = q.extract(3usize) as u32;
        let number = who[2 * i];
        if is > 0u32 && number >= first && number - first < n {
            let p = pos[i];
            let m = row as usize;
            let own = number - first;
            let Orbit {
                r0,
                vc,
                h: _,
                turn0,
                rate,
            } = orbit_at(params, clock, own, orbits);
            let zero = u32::reinterpret(zone[ZERO]);
            let (dr, u, w, angle, tilt) = orbit_of(
                kept(p.extract(0usize) + zone[m], zero),
                kept(p.extract(1usize) + zone[m + 1], zero),
                kept(p.extract(2usize) + zone[m + 2], zero),
                kept(q.extract(0usize) + zone[12usize], zero),
                kept(q.extract(1usize) + zone[13usize], zero),
                kept(q.extract(2usize) + zone[14usize], zero),
                r0,
                kept(vc, zero),
                zero,
            );
            let ph = kept(angle - clock_angle(turn0 + k * rate, zero), zero);
            let ph = ph - firm(TURN, f32::round(firm(ph, 1.0f32 / TURN, zero)), zero);
            let b = (own * 4u32) as usize;
            state[b] = dr;
            state[b + 1] = u;
            state[b + 2] = w;
            state[b + 3] = ph;
            tilts[own as usize] = tilt;
            // Its path comes from a rule, so it is tinted as after a close pass.
            // One that the ring's kernel lost is back.
            let was = flags[own as usize];
            flags[own as usize] = (was & !(3u32 << 7u32)) | (1u32 << 7u32);
            near[own as usize] = 0.0f32;
            let shift = (number % 16u32) * 2u32;
            fresh[(number / 16u32) as usize].fetch_or(is << shift);
        }
    }
}

/// Draw the zone's particles `late` after the last short step, with the moon at
/// (`mx`, `my`, `mz`): into the image, or where a plain ring's sprites are drawn
/// from. With `short` also if they did not all fit: the ring's own pass left them
/// out before that was known.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn show(
    pos: &[V4],
    vel: &[V4],
    who: &[u32],
    head: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    room: u32,
    late: f32,
    mx: f32,
    my: f32,
    mz: f32,
    mvx: f32,
    mvy: f32,
    shine: f32,
    short: u32,
    #[comptime] sprites: bool,
) {
    let i = ABSOLUTE_POS;
    let mut most = there(head, room);
    if short > 0u32 {
        most = u32::min(head[0usize], room);
    }
    if (i as u32) < most {
        let p = pos[i];
        let q = vel[i];
        let is = q.extract(3usize) as u32;
        let x = mx + p.extract(0usize) + q.extract(0usize) * late;
        let y = my + p.extract(1usize) + q.extract(1usize) * late;
        let z = mz + p.extract(2usize) + q.extract(2usize) * late;
        let vx = q.extract(0usize) + mvx;
        let vy = q.extract(1usize) + mvy;
        let far = f32::sqrt(x * x + y * y);
        let out = (vx * x + vy * y) / far;
        let along = (vy * x - vx * y) / far;
        let look = who[2 * i + 1];
        let mut mark = look & 3u32;
        let mut wet = look >> 2u32;
        if is > 0u32 {
            mark = 1u32;
            wet = 1u32;
        }
        if comptime![sprites] {
            let b = (who[2 * i] * 4u32) as usize;
            out_pos[b] = x;
            out_pos[b + 1] = y;
            out_pos[b + 2] = z;
            let mut bright = 1.0f32;
            if wet > 0u32 {
                bright = shine;
            }
            out_pos[b + 3] = bright;
            out_vel[b] = vx;
            out_vel[b + 1] = vy;
            out_vel[b + 2] = 0.0f32;
            let mut hue = 0.0f32;
            if mark > 0u32 {
                hue = 1.0f32;
            }
            out_vel[b + 3] = hue;
        } else {
            add_light(cam, image, x, y, z, out, along - 1.0f32, mark, wet);
        }
    }
}

// ------------------------------------------------------------------ host

/// The moon whose splash can hit the ring in the coming step, and in how many
/// short steps that is worked out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub moon: Moon,
    pub parts: u32,
    /// How fast it goes through the ring.
    pub flow: f64,
}

/// How many moons have their discs over the ring in the coming step.
pub fn over_the_ring(moons: &Moons) -> Vec<Moon> {
    let next = moons.at(moons.dt);
    let over = |m: &&Moon| {
        let d = disc_radius(m.gm);
        let (a, b) = (
            m.r.norm(),
            next.get(m.id).map_or(m.r.norm(), |n| n.r.norm()),
        );
        a.min(b) < RING_R_MAX + d && a.max(b) > RING_R_MIN - d
    };
    moons.list.iter().filter(over).copied().collect()
}

/// Only one moon at a time, and only if it is thrown through the ring.
pub fn plan(moons: &Moons) -> Option<Plan> {
    let [moon] = over_the_ring(moons)[..] else {
        return None;
    };
    let with = Moon::circular(0, 0.0, moon.r, moons.gm_central).v;
    let flow = (moon.v - with).norm();
    // One that ends in this step has no zone at its end, and one that another moon
    // falls onto jumps to where the two balance. The spray must not.
    let all_stay = moons.at(moons.dt).list.len() == moons.list.len();
    if flow < THROWN || !all_stay {
        return None;
    }
    let parts = (flow * moons.dt / (STEP * disc_radius(moon.gm))).ceil();
    let parts = (parts as u32).clamp(PARTS[0], PARTS[1]);
    Some(Plan { moon, parts, flow })
}

/// Room for the particles of a zone in a ring of `n`: `half` disc radii to each
/// side of a moon of this mass, while the ring flows `flow` past it.
fn room_for(n: usize, gm: f64, half: f64, flow: f64, percent: u32) -> usize {
    let (disc, wide) = (disc_radius(gm), 2.0 * half);
    // A square on its way covers most if it goes across.
    let area = (wide * wide + wide * flow * std::f64::consts::SQRT_2) * disc * disc;
    let room = (per_area(n) * area * percent as f64 / 100.0) as usize + 4096;
    room.min(n).next_multiple_of(4096)
}

/// How fast a thrown moon goes through the ring at most, for [`memory`]: as fast
/// as the ring itself. Few throws come near that.
const FAST: f64 = 1.0;

/// Device bytes that this takes in a ring of `n` particles with a time step `dt`:
/// the zone around the largest moon, as discs stop growing with the mass, and two
/// bits for each particle, now, after the step and at a saved starting point.
pub fn memory(n: usize, dt: f64) -> u64 {
    let gm = 1.0;
    let disc = disc_radius(gm);
    let room = room_for(n, gm, HALF + BENT + SPARE, FAST * dt / disc, ROOM) as u64;
    let side = (2.0 * HALF / CELL).ceil() as u64;
    let hands = hands(per_area(n) * (CELL * disc).powi(2)) as u64;
    room * PLACE_BYTES + side * side * hands * 12 + 12 * n.div_ceil(16) as u64
}

/// Cubes for `n` particles or words, or somewhat more. In one row there can be
/// 65,535 of them, which a heavy moon in a large ring needs more than once.
fn cubes_for(n: usize) -> CubeCount {
    let all = (n as u32).div_ceil(CUBE);
    let rows = all.div_ceil(u16::MAX as u32).max(1);
    CubeCount::Static(all.div_ceil(rows), rows, 1)
}

/// The buffers for a zone with room for `room` particles.
struct Buffers {
    room: usize,
    side: u32,
    hands: u32,
    pos: Handle,
    vel: Handle,
    who: Handle,
    place: Handle,
    listed: Handle,
    /// By the order in the hands: when each was in the layer, and velocities.
    near: Handle,
    with: [Handle; 2],
    head: Handle,
    count: Handle,
    wets: Handle,
    start: Handle,
    sums: Handle,
    bases: Handle,
    /// Stand-ins for what a pass does not use.
    none: Handle,
}

impl Buffers {
    fn new(client: &Client, room: usize, side: u32, hands: u32) -> Self {
        let cells = (side * side * hands) as usize + 1;
        let words = |n: usize| client.empty(n * 4);
        let count = words(cells);
        let wets = words(cells);
        fill(client, &count, 0, cells, 0);
        fill(client, &wets, 0, cells, 0);
        let blocks = cells.div_ceil(BLOCK as usize);
        // The sums take two passes.
        assert!(blocks <= BLOCK as usize, "{hands} hands are too many");
        Self {
            room,
            side,
            hands,
            pos: words(room * 4),
            vel: words(room * 4),
            who: words(room * 2),
            place: words(room * 2),
            listed: words(room),
            near: words(room * 4),
            with: [words(room * 4), words(room * 4)],
            head: words(2),
            count,
            wets,
            start: words(cells),
            sums: words(blocks),
            bases: words(blocks),
            none: words(4),
        }
    }

    /// The hands of all cells.
    fn cells(&self) -> usize {
        (self.side * self.side * self.hands) as usize
    }
}

/// The zone for one step of the ring.
struct Now {
    /// The step, the edits before it and the density's bits.
    of: (u64, usize, u64),
    plan: Plan,
    /// How many particles may be in it. The buffers may have more room, from an
    /// earlier zone, and that must not matter.
    room: usize,
    zone: Handle,
    zone_len: usize,
    /// Whether the particles have been read, and how many short steps are done.
    loaded: bool,
    done: u32,
}

struct Work {
    buffers: Option<Buffers>,
    now: Option<Now>,
    /// Two bits for each particle, and room for the same after a step. Only once
    /// the ring stops the spray.
    fresh: Option<[Handle; 2]>,
    /// Something may be fresh.
    any: bool,
}

/// What a ring with solid moons keeps for this.
pub(crate) struct Contacts {
    client: Client,
    /// Words with two bits for each particle.
    words: usize,
    work: Mutex<Work>,
    /// [`HALF`]; tests take more.
    pub half: f64,
    /// [`ROOM`]; tests take less.
    pub room: AtomicU32,
}

/// The ring's particles that a zone is made from.
#[derive(Clone, Copy)]
pub(crate) struct Ring<'a> {
    pub client: &'a Client,
    pub store: &'a Compact,
    pub tilts: &'a [Handle],
    pub moons: &'a Moons,
    pub from: &'a Start,
    /// The ring's optical depth.
    pub depth: f64,
}

/// Particles per area in the ring, before anything has touched it.
fn per_area(n: usize) -> f64 {
    n as f64 / (std::f64::consts::PI * (RING_R_MAX * RING_R_MAX - RING_R_MIN * RING_R_MIN))
}

impl Contacts {
    pub fn new(client: &Client, store: &Compact) -> Self {
        let n: usize = store.chunks.iter().map(|c| c.n).sum();
        Self {
            client: client.clone(),
            words: n.div_ceil(16),
            work: Mutex::new(Work {
                buffers: None,
                now: None,
                fresh: None,
                any: false,
            }),
            half: HALF,
            room: AtomicU32::new(ROOM),
        }
    }

    /// What a step changes.
    pub fn changing(&self) -> (Handle, usize) {
        (self.fresh(&mut self.work())[0].clone(), self.words)
    }

    fn fresh<'a>(&self, work: &'a mut Work) -> &'a mut [Handle; 2] {
        work.fresh.get_or_insert_with(|| {
            let fresh = [0; 2].map(|_| self.client.empty(self.words * 4));
            fill(&self.client, &fresh[0], 0, self.words, 0);
            fresh
        })
    }

    fn work(&self) -> std::sync::MutexGuard<'_, Work> {
        self.work
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The ring is at another place, or its zone is not wanted any more.
    pub fn forget(&self) {
        self.work().now = None;
    }

    /// The ring was put at another step, with whatever was fresh there.
    pub fn restored(&self) {
        let mut work = self.work();
        (work.now, work.any) = (None, true);
    }

    /// Nothing is fresh any more. For when a moon has left the ring.
    pub fn all_old(&self) {
        let mut work = self.work();
        if let Some([now, _]) = &work.fresh {
            fill(&self.client, now, 0, self.words, 0);
        }
        (work.now, work.any) = (None, false);
    }

    /// The ring stops the spray no more, or is at a step where it does not yet: give
    /// back what that takes.
    pub fn end(&self) {
        let mut work = self.work();
        (work.now, work.any) = (None, false);
        let had = (work.fresh.take(), work.buffers.take());
        drop(work);
        if had.0.is_some() || had.1.is_some() {
            drop(had);
            // The library keeps freed memory for itself until it is told.
            let _ = self.client.memory_cleanup();
        }
    }

    /// Device bytes that all this takes now.
    pub fn bytes(&self) -> u64 {
        let work = self.work();
        let zone = work.buffers.as_ref();
        let zone = zone.map_or(0, |b| b.room as u64 * PLACE_BYTES + 12 * b.cells() as u64);
        zone + work.fresh.as_ref().map_or(0, |_| 8 * self.words as u64)
    }

    /// The ring takes a step in which no moon ploughs.
    pub fn rest(&self) {
        if self.work().any {
            self.all_old();
        }
    }

    /// Work out the coming step in the zone up to its short step `upto`, or all of
    /// it. What is done already is kept. Returns how many short steps this took.
    pub fn go(&self, ring: Ring, plan: Plan, upto: Option<u32>) -> u32 {
        let mut work = self.work();
        let of = (ring.from.step, ring.from.edits, ring.depth.to_bits());
        if work.now.as_ref().is_none_or(|n| n.of != of) {
            self.begin(&mut work, ring, plan, of);
        }
        let fresh = self.fresh(&mut work)[0].clone();
        let Work {
            buffers: Some(b),
            now: Some(now),
            ..
        } = &mut *work
        else {
            unreachable!("begun")
        };
        if !now.loaded {
            self.load(ring, b, now, &fresh);
            now.loaded = true;
        }
        let upto = upto.unwrap_or(plan.parts).min(plan.parts);
        let from = now.done;
        let of = Of {
            client: ring.client,
            store: Some(ring.store),
            n: ring.store.chunks.iter().map(|c| c.n).sum(),
            dt: ring.from.dt,
            depth: ring.depth,
        };
        while now.done < upto {
            step(of, b, now);
            now.done += 1;
        }
        now.done - from
    }

    /// Read the particles on the zone's list, before its first short step.
    fn load(&self, ring: Ring, b: &Buffers, now: &Now, fresh: &Handle) {
        let mut first = 0;
        for (c, tilts) in ring.store.chunks.iter().zip(ring.tilts) {
            let (params, clock) = c.orbits();
            make_way(ring.client, ring.store, now.room);
            // SAFETY: as in `begin`; each place on the list is read by the chunk
            // that has its particle.
            #[allow(unsafe_code)]
            unsafe {
                load::launch_unchecked(
                    ring.client,
                    cubes_for(now.room),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(&c.flags, c.n),
                    arg(tilts, c.n),
                    arg(fresh, self.words),
                    arg(&now.zone, now.zone_len),
                    arg(&b.head, 2),
                    arg(&b.who, b.room * 2),
                    arg(&b.pos, b.room),
                    arg(&b.vel, b.room),
                    now.room as u32,
                    first,
                    c.n as u32,
                    ring.from.step as u32,
                    c.packed,
                );
            }
            first += c.n as u32;
        }
    }

    /// List the particles that the zone will hold.
    fn begin(&self, work: &mut Work, ring: Ring, plan: Plan, of: (u64, usize, u64)) {
        self.make(work, ring, plan, of);
        let (Some(b), Some(now)) = (&work.buffers, &work.now) else {
            unreachable!("made")
        };
        let mut first = 0;
        for (c, tilts) in ring.store.chunks.iter().zip(ring.tilts) {
            let (params, clock) = c.orbits();
            make_way(ring.client, ring.store, c.n);
            // SAFETY: every buffer of the ring holds `n` particles, and nothing is
            // written past `room`.
            #[allow(unsafe_code)]
            unsafe {
                choose::launch_unchecked(
                    ring.client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(tilts, c.n),
                    arg(&now.zone, now.zone_len),
                    arg(&b.head, 2),
                    arg(&b.who, b.room * 2),
                    c.n as u32,
                    first,
                    ring.from.step as u32,
                    now.room as u32,
                    c.packed,
                );
            }
            first += c.n as u32;
        }
    }

    /// An empty zone for the step that `ring` is about to take.
    fn make(&self, work: &mut Work, ring: Ring, plan: Plan, of: (u64, usize, u64)) {
        let Ring {
            client,
            store,
            moons,
            ..
        } = ring;
        let m = plan.moon;
        let disc = disc_radius(m.gm);
        let n: usize = store.chunks.iter().map(|c| c.n).sum();
        let half = self.half + BENT + SPARE;
        let percent = self.room.load(Ordering::Relaxed);
        let room = room_for(n, m.gm, half, plan.flow * moons.dt / disc, percent);
        let side = (2.0 * self.half / CELL).ceil() as u32;
        let hands = hands(per_area(n) * (CELL * disc).powi(2));
        let fits = |b: &Buffers| b.room >= room && (b.side, b.hands) == (side, hands);
        if !work.buffers.as_ref().is_some_and(fits) {
            work.buffers = None;
            work.buffers = Some(Buffers::new(client, room, side, hands));
        }
        let b = work.buffers.as_ref().expect("made");

        let end = moons.at(moons.dt);
        let last = end.get(m.id).expect("it stays");
        let mut zone = vec![0.0f64; HEAD];
        zone[..11].copy_from_slice(&[
            m.r.x,
            m.r.y,
            m.r.z,
            disc,
            m.v.x,
            m.v.y,
            m.v.z,
            half * disc,
            moons.dt,
            m.gm,
            SPARE * disc,
        ]);
        zone[SHORT] = moons.dt / plan.parts as f64;
        zone[12..15].copy_from_slice(&[last.v.x, last.v.y, last.v.z]);
        for k in 0..=plan.parts {
            let at = moons.at(moons.dt * k as f64 / plan.parts as f64);
            let r = at.get(m.id).expect("it stays").r;
            zone.extend_from_slice(&[r.x, r.y, r.z, 0.0]);
        }
        let zone: Vec<f32> = zone.iter().map(|x| *x as f32).collect();
        fill(client, &b.head, 0, 2, 0);
        work.now = Some(Now {
            of,
            plan,
            room,
            zone: upload_f32(client, &zone),
            zone_len: zone.len(),
            loaded: false,
            done: 0,
        });
    }

    /// After [`Contacts::settle`]: what the ring's kernel needs to leave out those
    /// that are fresh, and to fill the zone of the next step, if there is one.
    /// `ring` is as it will be then.
    pub fn hand_on(&self, ring: Ring, plan: Option<Plan>) -> Zoned {
        let mut work = self.work();
        match plan {
            Some(plan) => {
                let of = (ring.from.step, ring.from.edits, ring.depth.to_bits());
                self.make(&mut work, ring, plan, of);
            }
            None => work.now = None,
        }
        let fresh = self.fresh(&mut work)[0].clone();
        let b = work.buffers.as_ref().expect("the last zone's");
        let zone = work.now.as_ref();
        Zoned {
            fresh: (fresh, self.words),
            zone: zone.map_or((b.none.clone(), 4), |n| (n.zone.clone(), n.zone_len)),
            head: b.head.clone(),
            who: (b.who.clone(), b.room * 2),
            room: zone.map_or(0, |n| n.room),
            next: zone.is_some(),
        }
    }

    /// The step that the zone is for is worked out, and leads to `step`: everything
    /// fresh is there from now on.
    pub fn settle(&self, client: &Client, store: &Compact, tilts: &[Handle], step: u64) {
        let mut work = self.work();
        let Work {
            buffers: Some(b),
            now: Some(now),
            fresh: Some(fresh),
            any,
        } = &mut *work
        else {
            return;
        };
        assert!(now.done == now.plan.parts && now.of.0 + 1 == step, "whole");
        // Whoever is not in the zone any more is fresh no longer.
        fresh.swap(0, 1);
        *any = true;
        fill(client, &fresh[0], 0, self.words, 0);
        let mut first = 0;
        for (c, tilts) in store.chunks.iter().zip(tilts) {
            let (params, clock) = c.orbits();
            make_way(client, store, now.room);
            // SAFETY: as in `begin`; a particle is written only by the chunk that
            // has its number.
            #[allow(unsafe_code)]
            unsafe {
                settle::launch_unchecked(
                    client,
                    cubes_for(now.room),
                    CubeDim::new_1d(CUBE),
                    arg(&b.pos, b.room),
                    arg(&b.vel, b.room),
                    arg(&b.who, b.room * 2),
                    arg(&b.head, 2),
                    arg(&now.zone, now.zone_len),
                    params,
                    clock,
                    arg(&c.state, c.n * 4),
                    arg(tilts, c.n),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&fresh[0], self.words),
                    now.room as u32,
                    HEAD as u32 + 4 * now.plan.parts,
                    first,
                    c.n as u32,
                    step as u32,
                    c.packed,
                );
            }
            first += c.n as u32;
        }
    }

    /// Draw the zone `tau` after the step it is for, as far as [`Contacts::go`]
    /// has brought it: into the image that `cam` belongs to, or where a plain
    /// ring's sprites are drawn from. `short`: the rest was drawn in the ring's own
    /// pass.
    pub fn draw(&self, client: &Client, moons: &Moons, tau: f64, onto: Onto, short: bool) {
        let work = self.work();
        let (Some(b), Some(now)) = (&work.buffers, &work.now) else {
            return;
        };
        let h = moons.dt / now.plan.parts as f64;
        let late = tau - now.done as f64 * h;
        let then = moons.at(tau);
        let m = then.get(now.plan.moon.id).unwrap_or(&now.plan.moon);
        let none = || arg(&b.none, 4);
        let (cam, image, pos, vel) = match onto {
            Onto::Image(cam, image, words) => (arg(cam, CAM), arg(image, words), none(), none()),
            Onto::Sprites(pos, vel, n) => (none(), none(), arg(pos, n * 4), arg(vel, n * 4)),
        };
        let sprites = matches!(onto, Onto::Sprites(..));
        // SAFETY: every particle has a place of its own in the sprites, and `spot`
        // gives only pixels inside the image.
        #[allow(unsafe_code)]
        unsafe {
            show::launch_unchecked(
                client,
                cubes_for(now.room),
                CubeDim::new_1d(CUBE),
                arg(&b.pos, b.room),
                arg(&b.vel, b.room),
                arg(&b.who, b.room * 2),
                arg(&b.head, 2),
                cam,
                image,
                pos,
                vel,
                now.room as u32,
                late as f32,
                m.r.x as f32,
                m.r.y as f32,
                m.r.z as f32,
                m.v.x as f32,
                m.v.y as f32,
                SHINE as f32,
                short as u32,
                sprites,
            );
        }
    }

    /// The numbers that say who is in the zone, and how many there are, for the
    /// kernel that draws everyone else.
    pub fn who_is_out(&self) -> Option<(Handle, usize, Handle, u32)> {
        let work = self.work();
        let (b, now) = (work.buffers.as_ref()?, work.now.as_ref()?);
        Some((
            now.zone.clone(),
            now.zone_len,
            b.head.clone(),
            now.room as u32,
        ))
    }

    /// How many particles are listed for the zone and how many are in it, and how
    /// many it has room for (validation only).
    pub fn zone_count(&self, client: &Client) -> Option<([u32; 2], usize)> {
        let work = self.work();
        let (b, now) = (work.buffers.as_ref()?, work.now.as_ref()?);
        let count = crate::wh::read_u32(client, &b.head, 2);
        Some(([count[0], count[1]], now.room))
    }

    /// What has happened to each particle of the ring: 0, [`SPLASHED`],
    /// [`KNOCKED`] or [`MET`] (validation only).
    pub fn read_fresh(&self, client: &Client, n: usize) -> Vec<u32> {
        let words = crate::wh::read_u32(client, &self.changing().0, self.words);
        (0..n).map(|i| words[i / 16] >> (i % 16 * 2) & 3).collect()
    }
}

/// What the ring's kernel needs while a moon ploughs.
pub(crate) struct Zoned {
    pub fresh: (Handle, usize),
    pub zone: (Handle, usize),
    pub head: Handle,
    pub who: (Handle, usize),
    pub room: usize,
    /// Whether there is another zone to fill.
    pub next: bool,
}

/// Where [`Contacts::draw`] draws to.
#[derive(Clone, Copy)]
pub(crate) enum Onto<'a> {
    /// The camera, the image and its words.
    Image(&'a Handle, &'a Handle, usize),
    /// Positions, velocities and how many particles they are for.
    Sprites(&'a Handle, &'a Handle, usize),
}

/// Count a pass over `n` particles or cells that comes next. On the graphics built into
/// a Ryzen 7 9700X the passes here take half as long for each as a step of the ring.
/// What waits is submitted first if both are more than a slow card can take at once:
/// see [`MOST_WORK`].
fn make_way(client: &Client, store: &Compact, n: usize) {
    store.make_way(client, n as u64, MOST_WORK.load(Ordering::Relaxed));
}

/// A ring of `n` particles that stops the spray.
#[derive(Clone, Copy)]
struct Of<'a> {
    client: &'a Client,
    /// None in a rehearsal.
    store: Option<&'a Compact>,
    n: usize,
    dt: f64,
    depth: f64,
}

/// One short step of everything in the zone.
fn step(ring: Of, b: &Buffers, now: &Now) {
    let client = ring.client;
    let way = |n: usize| {
        if let Some(store) = ring.store {
            make_way(client, store, n);
        }
    };
    let (parts, disc) = (now.plan.parts, disc_radius(now.plan.moon.gm));
    let h = ring.dt / parts as f64;
    let (cell, thick) = (CELL * disc, LAYER * disc);
    let room = now.room as u32;
    let cells = b.cells();
    let at = (now.of.0 as u32).wrapping_mul(128).wrapping_add(now.done);
    let over = || (cubes_for(now.room), CubeDim::new_1d(CUBE));
    let head = || arg(&b.head, 2);
    // SAFETY, for all passes: the first dimension of every buffer is `room`, or
    // `cells` and one more, and the kernels index below what `head` says and never
    // above `room`. A hand's places in `listed`, `near` and `with` are as many as it
    // has particles.
    let (cubes, dim) = over();
    way(now.room);
    #[allow(unsafe_code)]
    unsafe {
        fly::launch_unchecked(
            client,
            cubes,
            dim,
            arg(&b.pos, b.room),
            arg(&b.vel, b.room),
            arg(&b.who, b.room * 2),
            head(),
            arg(&now.zone, now.zone_len),
            arg(&b.count, cells + 1),
            arg(&b.wets, cells + 1),
            arg(&b.place, b.room * 2),
            room,
            HEAD as u32 + 4 * now.done,
            at,
            b.side,
            b.hands,
            cell as f32,
            thick as f32,
        );
    }
    let blocks = (cells + 1).div_ceil(BLOCK as usize);
    let sum = |len: usize| {
        let cubes = CubeCount::Static((len as u32).div_ceil(BLOCK), 1, 1);
        (cubes, CubeDim::new_1d(crate::patch::CUBE))
    };
    let (cubes, dim) = sum(cells + 1);
    // Two passes over the cells, and one that clears a buffer in the end.
    way(3 * cells);
    reduce::launch(
        client,
        cubes,
        dim,
        arg(&b.count, cells + 1),
        arg(&b.sums, blocks),
        cells as u32 + 1,
    );
    let (cubes, dim) = sum(blocks);
    scan::launch(
        client,
        cubes,
        dim,
        arg(&b.sums, blocks),
        arg(&b.none, 1),
        arg(&b.bases, blocks),
        blocks as u32,
        false,
    );
    let (cubes, dim) = sum(cells + 1);
    scan::launch(
        client,
        cubes,
        dim,
        arg(&b.count, cells + 1),
        arg(&b.bases, blocks),
        arg(&b.start, cells + 1),
        cells as u32 + 1,
        true,
    );
    let (cubes, dim) = over();
    way(now.room);
    #[allow(unsafe_code)]
    unsafe {
        list::launch_unchecked(
            client,
            cubes,
            dim,
            arg(&b.place, b.room * 2),
            arg(&b.start, cells + 1),
            arg(&b.who, b.room * 2),
            head(),
            arg(&b.listed, b.room),
            room,
            cells as u32,
        );
    }
    let (cubes, dim) = over();
    way(now.room);
    #[allow(unsafe_code)]
    unsafe {
        rank::launch_unchecked(
            client,
            cubes,
            dim,
            arg(&b.place, b.room * 2),
            arg(&b.start, cells + 1),
            arg(&b.wets, cells + 1),
            arg(&b.who, b.room * 2),
            arg(&b.listed, b.room),
            head(),
            arg(&b.pos, b.room),
            arg(&b.vel, b.room),
            arg(&b.near, b.room),
            arg(&b.with[0], b.room),
            arg(&now.zone, now.zone_len),
            room,
            cells as u32,
            thick as f32,
            h as f32,
        );
    }
    let rate = ring.depth / per_area(ring.n) * h / (cell * cell * thick * ROUNDS as f64);
    let rate = rate * b.hands as f64;
    for round in 0..ROUNDS {
        let (from, into) = (round as usize % 2, (round as usize + 1) % 2);
        let (cubes, dim) = over();
        way(now.room);
        #[allow(unsafe_code)]
        unsafe {
            meet::launch_unchecked(
                client,
                cubes,
                dim,
                arg(&b.place, b.room * 2),
                arg(&b.start, cells + 1),
                head(),
                arg(&b.near, b.room),
                arg(&b.with[from], b.room),
                arg(&b.with[into], b.room),
                arg(&b.vel, b.room),
                arg(&now.zone, now.zone_len),
                room,
                b.side,
                b.hands,
                at,
                round,
                cell as f32,
                disc as f32,
                rate as f32,
                KEEP as f32,
                round + 1 == ROUNDS,
            );
        }
    }
    fill(client, &b.wets, 0, cells + 1, 0);
}

/// Compile number `form` of the kernels that a ring with `moons` solid moons needs
/// to stop the spray, beside those it has anyway, and return whether there is one.
/// See [`crate::solid::prepare`].
pub(crate) fn prepare(client: &Client, c: &Chunk, moons: usize, two: bool, form: usize) -> bool {
    // None of the kernels here depends on how many moons there are.
    let Some(form) = form.checked_sub(1) else {
        if moons == 1 {
            rehearse(client, c);
        }
        return true;
    };
    crate::solid::prepare(client, c, moons, two, form, true)
}

/// Run every kernel here once, for a zone with nothing in it.
fn rehearse(client: &Client, c: &Chunk) {
    let moon = Moon::circular(0, 1e-5, cosmos_core::Vec3::new(0.7, 0.0, 0.0), 1.0);
    let b = Buffers::new(client, 4096, 2, 1);
    fill(client, &b.head, 0, 2, 0);
    let parts = PARTS[0];
    let len = HEAD + 4 * (parts as usize + 1);
    let now = Now {
        of: (0, 0, 0),
        plan: Plan {
            moon,
            parts,
            flow: 0.0,
        },
        zone: upload_f32(client, &vec![0.0; len]),
        zone_len: len,
        room: b.room,
        loaded: true,
        done: 0,
    };
    let (n, dt, depth) = (1_000_000, 0.1, 0.1);
    let of = Of {
        client,
        store: None,
        n,
        dt,
        depth,
    };
    step(of, &b, &now);
    let word = || arg(&b.none, 4);
    let one = || (CubeCount::Static(1, 1, 1), CubeDim::new_1d(CUBE));
    let zone = || arg(&now.zone, len);
    let list = || (arg(&b.head, 2), arg(&b.who, b.room * 2));
    let flying = || (arg(&b.pos, b.room), arg(&b.vel, b.room));
    let (cubes, dim) = one();
    let (params, clock) = c.orbits();
    let (head, who) = list();
    // SAFETY, here and below: of no particle, so nothing is read or written.
    #[allow(unsafe_code)]
    unsafe {
        choose::launch_unchecked(
            client,
            cubes,
            dim,
            word(),
            params,
            clock,
            word(),
            zone(),
            head,
            who,
            0,
            0,
            0,
            0,
            c.packed,
        );
    }
    let (cubes, dim) = one();
    let (params, clock) = c.orbits();
    let ((head, who), (pos, vel)) = (list(), flying());
    #[allow(unsafe_code)]
    unsafe {
        load::launch_unchecked(
            client,
            cubes,
            dim,
            word(),
            params,
            clock,
            word(),
            word(),
            word(),
            zone(),
            head,
            who,
            pos,
            vel,
            0,
            0,
            0,
            0,
            c.packed,
        );
    }
    let (cubes, dim) = one();
    let (params, clock) = c.orbits();
    let ((head, who), (pos, vel)) = (list(), flying());
    #[allow(unsafe_code)]
    unsafe {
        settle::launch_unchecked(
            client,
            cubes,
            dim,
            pos,
            vel,
            who,
            head,
            zone(),
            params,
            clock,
            word(),
            word(),
            word(),
            word(),
            word(),
            0,
            0,
            0,
            0,
            0,
            c.packed,
        );
    }
    let (cubes, dim) = one();
    let ((head, who), (pos, vel)) = (list(), flying());
    let cam = client.empty(CAM * 4);
    // Large rings are drawn as light, others as sprites.
    let sprites = !c.packed;
    #[allow(unsafe_code)]
    unsafe {
        show::launch_unchecked(
            client,
            cubes,
            dim,
            pos,
            vel,
            who,
            head,
            arg(&cam, CAM),
            word(),
            word(),
            word(),
            0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0,
            sprites,
        );
    }
}

const _: () = assert!(PARTS[1] <= 128, "every short step has a number of its own");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::GpuContext;
    use crate::wh::{read_f32, upload_u32};

    /// Meetings on the card, far from the moon and in so short a step that nothing
    /// pulls: momentum stays as it was up to rounding, and energy only gets less.
    /// Half of the particles are fresh, and those that are not never meet each other.
    #[test]
    fn meetings_keep_momentum_and_lose_energy() {
        let ctx = match GpuContext::new() {
            Ok(c) => c,
            Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => panic!("{e:?}"),
            Err(_) => return,
        };
        let client = &ctx.client;
        let moon = Moon::circular(0, 1e-5, cosmos_core::Vec3::new(0.7, 0.0, 0.0), 1.0);
        let disc = disc_radius(moon.gm);
        let (n, side, hands) = (20_000usize, (2.0 * HALF / CELL).ceil() as u32, 2);
        let b = Buffers::new(client, n.next_multiple_of(4096), side, hands);
        let chance = |k: usize, what: u32| {
            let [x, y, z] = cosmos_reference::splash::chances(k as u32, what);
            [x - 0.5, y - 0.5, z - 0.5]
        };
        // A strip two discs from the moon, thick enough to fill the ring's layer.
        let (mut pos, mut vel, mut who) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..b.room {
            let ([x, y, _], v) = (chance(k, 1), chance(k, 2));
            pos.extend([(2.0 + x) * disc, 3.0 * y * disc, 0.0, 0.0].map(|x| x as f32));
            vel.extend([v[0], v[1], v[2]].map(|x| x as f32));
            vel.push((k % 2) as f32);
            who.extend([k as u32, 0]);
        }
        let b = Buffers {
            pos: upload_f32(client, &pos),
            vel: upload_f32(client, &vel),
            who: upload_u32(client, &who),
            // None is counted as in the zone: only `load` does that.
            head: upload_u32(client, &[n as u32, 0]),
            ..b
        };
        let parts = PARTS[0];
        let mut zone = vec![0.0f32; HEAD + 4 * (parts as usize + 1)];
        zone[3] = disc as f32;
        for row in zone[HEAD..].chunks_mut(4) {
            row[0] = moon.r.x as f32;
        }
        let mut now = Now {
            of: (7, 0, 0),
            plan: Plan {
                moon,
                parts,
                flow: 0.0,
            },
            room: b.room,
            zone: upload_f32(client, &zone),
            zone_len: zone.len(),
            loaded: true,
            done: 0,
        };
        // Dense enough that in so short a step many meet all the same.
        let of = Of {
            client,
            store: None,
            n: 1_000_000,
            dt: 1e-6,
            depth: 3e3,
        };
        let sums = |v: &[f32]| {
            let each = v.as_chunks::<4>().0[..n].iter();
            each.fold(([0.0f64; 3], 0.0f64), |(mut p, mut e), q| {
                for (p, q) in p.iter_mut().zip(q) {
                    *p += *q as f64;
                    e += (*q as f64).powi(2);
                }
                (p, e)
            })
        };
        let read = || read_f32(client, &b.vel, b.room * 4);
        let mut before = (read(), sums(&vel));
        for k in 0..3 {
            step(of, &b, &now);
            now.done += 1;
            let after = (read(), sums(&read()));
            let state = |v: &[f32], i: usize| v[4 * i + 3] as u32;
            // The planet still bends them a little.
            let changed = |i: usize| {
                let part = |a: usize| (before.0[4 * i + a] - after.0[4 * i + a]).abs();
                part(0).max(part(1)).max(part(2)) > 1e-5
            };
            let met = (0..n).filter(|&i| changed(i)).count();
            let off = (0..3).map(|a| (after.1.0[a] - before.1.0[a]).abs());
            let off = off.fold(0.0, f64::max);
            let kept = after.1.1 / before.1.1;
            println!("step {k}: {met} of {n} met; momentum off by {off:.1e}, energy {kept:.3}");
            assert!(met > 500, "{met}");
            // Of about 0.3 for each of them.
            assert!(off < 1e-6 * met as f64, "{off}");
            assert!(kept < 0.999);
            for i in 0..n {
                let (was, is) = (state(&before.0, i), state(&after.0, i));
                let fits = match (was, changed(i)) {
                    (0, true) => is == KNOCKED,
                    (_, true) => is == MET || is == KNOCKED,
                    // Two that fly alike may meet and hardly show it.
                    (_, false) => is == was || is >= KNOCKED,
                };
                assert!(fits, "{i}: {was} and then {is}");
            }
            before = after;
        }
    }
}
