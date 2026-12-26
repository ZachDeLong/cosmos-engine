//! A star that comes too near: pieces that hold together until the hole's tide
//! is stronger than the star, and then each fall their own way. Their paths are
//! exact for matter that nothing but the hole acts on (`matter.rs`). There is no
//! gas pressure, no friction and no pull between the pieces.
//!
//! Where a piece is seen is worked out here too: rays are sent from the eye and
//! aimed until they meet it (`aim.rs`), one for the light that comes by the
//! shorter way and one for the light that goes around the other side.

use crate::aim::{better, pass};
use crate::kerr::{Spin, Walk};
use crate::matter::Fall;
use crate::{corner, glow, image, mix, shape, Look, TAU};
use spirv_std::glam::{vec3, vec4, UVec3, Vec2, Vec3, Vec4};
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// A piece. The star holds a piece at its middle, and [`place`] says where in the
/// star it belongs.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Piece {
    /// Its direction from the hole and 1/r, and how fast both change.
    pub n: Vec4,
    pub m: Vec4,
    /// Its energy: negative while the star holds it, 0 when it is eaten. How far it
    /// is behind the common clock, how long its light took, and for how long its
    /// pictures were only carried on.
    pub state: Vec4,
    /// Where it is seen, by the picture's directions (right, up, ahead), and how
    /// much of the sky a unit of its size fills. 0 if it is not, and below that how
    /// often the search went on from here. For both ways.
    pub seen: [Vec4; 2],
    /// How fast those directions change, and over how long that was measured. Then
    /// how much more that is than the mean of that time.
    pub pace: [Vec4; 2],
    pub bend: [Vec4; 2],
    /// The shift of its light, for both ways, and how often no second picture of it
    /// is looked for.
    pub shift: Vec4,
}

/// How the pieces move, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Move {
    /// Time to go, how near the star comes before it is torn, its radius, and
    /// how many pieces there are.
    pub by: Vec4,
    /// The hole and the eye, as in [`Look`].
    pub hole: Vec4,
    pub place: Vec4,
    pub energy: Vec4,
    pub inward: Vec4,
    pub across: [Vec4; 3],
    /// Of the picture's right, up and ahead: times a direction, as someone sees it who
    /// hovers there, and 1. For the first guess only.
    pub axes: [Vec4; 3],
    /// From the hole to the eye, and the distance that the table of guesses is for.
    pub eye: Vec4,
    /// Time at the eye less `Spin::tortoise` there, and with it, both less the time
    /// that the pieces have fallen. Then 1 if the eye has moved, so that every
    /// picture is found anew.
    pub clocks: Vec4,
}

/// Where in the star a piece belongs, over the star's radius: denser inside.
pub fn place(i: u32) -> Vec3 {
    let h = |k: i32| shape::hash(i as i32, k, 911);
    let z = 2.0 * h(1) - 1.0;
    let a = TAU * h(2);
    let s = (1.0 - z * z).max(0.0).sqrt();
    // A share x of the mass lies within about this radius in a star like the Sun.
    let x = h(3);
    let r = 0.78 * x.powf(0.42) * (1.0 + 0.28 * x * x * x * x);
    vec3(s * a.cos(), s * a.sin(), z) * r
}

/// The ray that the eye sees in the direction `d` of its picture.
fn ray(by: &Move, hole: &Spin, d: Vec3) -> Walk {
    let d = d.extend(1.0);
    let m = vec3(
        by.across[0].dot(d),
        by.across[1].dot(d),
        by.across[2].dot(d),
    );
    let (e, w) = (by.energy.dot(d), by.inward.dot(d));
    let mut walk = Walk::new(hole, e, by.place.w, w, by.place.truncate(), m);
    walk.fine = 2.0;
    walk
}

/// Where a hole without spin would show the place: a first guess.
fn guess(by: &Move, table: &[Vec4], x: Vec3, other: bool) -> Vec3 {
    let (e1, r0) = (by.eye.truncate(), by.eye.w);
    let r = x.length();
    let cos = (x.dot(e1) / r).max(-1.0).min(1.0);
    let across = x * (1.0 / r) - e1 * cos;
    let sin = across.length().max(1e-6);
    let e2 = across * (1.0 / sin);
    let theta = sin.atan2(cos);
    let (phi, side) = if other {
        (TAU - theta, -1.0)
    } else {
        (theta, 1.0)
    };
    let psi = image(table, r0, phi, 1.0 / r).psi;
    let to = (e1 * -psi.cos() + e2 * (side * psi.sin())).extend(1.0);
    vec3(to.dot(by.axes[0]), to.dot(by.axes[1]), to.dot(by.axes[2])).normalize()
}

#[spirv(compute(threads(64)))]
pub fn move_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &Move,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] pieces: &mut [Piece],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] table: &[Vec4],
) {
    let i = id.x + id.y * 65_535 * 64;
    if i >= by.by.w as u32 {
        return;
    }
    let mut p = pieces[i as usize];
    let e = p.state.x;
    if e == 0.0 {
        return;
    }
    let hole = Spin {
        a: by.hole.x,
        rim: by.hole.y,
        under: by.hole.z,
    };
    let mut held = e < 0.0;
    let mut fall = Fall {
        u: p.n.w,
        w: p.m.w,
        n: p.n.truncate(),
        m: p.m.truncate(),
        e: e.abs(),
    };
    // Light from a far piece takes longer: it is shown as it was.
    let start = p.state.y + by.by.x - p.state.z;
    let mut left = start;
    let mut k = 0;
    while k < 24 && left > 1e-4 {
        k += 1;
        (fall, left) = fall.step(&hole, left, 0.09);
        if fall.u * hole.rim > 0.995 {
            p.state.x = 0.0;
            p.seen = [Vec4::ZERO; 2];
            pieces[i as usize] = p;
            return;
        }
        if held && fall.u * by.by.y > 1.0 {
            held = false;
            fall = fall.moved(&hole, place(i) * by.by.z);
        }
    }
    let x = if held {
        fall.at() + place(i) * by.by.z
    } else {
        fall.at()
    };
    // What goes slowly across the picture is carried on, and aimed at only now and
    // then: about 100 times on its way around.
    let since = p.state.w + by.by.x;
    let often = 0.07 / fall.u * (0.6 + 0.4 * shape::hash(i as i32, 3, 77));
    let moves = by.clocks.z > 0.5;
    let known = p.seen[0].w > 0.0 && !moves && !held;
    let search = p.seen[0].w < 0.0 || p.seen[1].w < 0.0;
    if known && !search && since < often {
        let mut way = 0;
        while way < 2 {
            let q = p.seen[way];
            if q.w > 0.0 {
                let d = (q.truncate() + p.pace[way].truncate() * by.by.x).normalize();
                p.seen[way] = d.extend(q.w);
            }
            way += 1;
        }
        p.n = fall.n.extend(fall.u);
        p.m = fall.m.extend(fall.w);
        p.state = vec4(fall.e, left + p.state.z, p.state.z, since);
        pieces[i as usize] = p;
        return;
    }
    let clocks = (by.clocks.x, by.clocks.y);
    let mut late = p.state.z;
    let mut rest = (p.shift.z - 1.0).max(0.0);
    let mut way = 0;
    while way < 2 {
        // The second picture of what is far away is next to nothing.
        if way == 1 && (rest > 0.0 || fall.u < 0.02) {
            p.seen[1] = Vec4::ZERO;
            break;
        }
        let mut d = p.seen[way].truncate();
        // How often it was tried in vain. After some times it begins anew.
        let mut tries = (-p.seen[way].w).max(0.0);
        let mut fresh = p.seen[way].w == 0.0 || tries > 5.5;
        if fresh {
            d = guess(by, table, x, way == 1);
            tries = 0.0;
        }
        let mut found = Vec4::ZERO;
        let mut hopeless = false;
        let mut k = 0;
        // From picture to picture once is enough. Whoever needs more waits, or all
        // others of its group would wait for it. But what is seen from an eye that
        // moves moves on meanwhile, and would never be caught up with.
        let most = if moves { 4 } else { 2 };
        while k < most {
            k += 1;
            let side = if d.z.abs() < 0.8 { Vec3::Z } else { Vec3::X };
            let s = d.cross(side).normalize();
            let t = d.cross(s);
            // Light that goes around the other side changes its way much faster.
            let (part, enough) = if way == 1 {
                (3e-5, if moves { 1.5e-3 } else { 3e-4 })
            } else {
                (4e-4, 1.5e-3)
            };
            let own = ray(by, &hole, d);
            // A picture that is known is near. So are the two rays beside this one.
            let within = if fresh || moves || tries > 0.0 { 300.0 } else { 3.0 };
            // Light that comes around the other side has gone more than half around.
            let after = if way == 1 { 2.6 } else { 0.0 };
            let now = pass(&hole, own, x, by.hole.w, clocks, within, after);
            let off = now.by.length();
            if off >= within {
                hopeless = fresh || tries > 0.0;
                break;
            }
            let beside = off + 1.0;
            let one = ray(by, &hole, (d + s * part).normalize());
            let two = ray(by, &hole, (d + t * part).normalize());
            let a = pass(&hole, one, x, by.hole.w, clocks, beside, after);
            let b = pass(&hole, two, x, by.hole.w, clocks, beside, after);
            let dx = (a.by - now.by) * (1.0 / part);
            let dy = (b.by - now.by) * (1.0 / part);
            let (p1, p2, area, stays) = better(now.by, dx, dy);
            let far = (p1 * p1 + p2 * p2).sqrt();
            // Not too far at once: near the shadow the way there is not straight.
            let share = (100.0 * enough / far.max(1e-9)).min(1.0);
            d = (d + (s * p1 + t * p2) * share).normalize();
            fresh = false;
            if far < enough && stays < 0.02 / fall.u {
                found = d.extend(1.0 / area.max(1e-6));
                let shift = 1.0 / fall.sent(hole.a, &own.ray, now.w, now.m).max(1e-3);
                if way == 0 {
                    p.shift.x = shift;
                    late = -now.when;
                } else {
                    p.shift.y = shift;
                }
                break;
            }
        }
        if way == 1 && found.w == 0.0 && (hopeless || tries > 4.5) {
            rest = 12.0;
        }
        if found.w == 0.0 && !hopeless {
            // The search goes on from here.
            found = d.extend(-1.0 - tries);
        }
        // From where it was carried on to, and back to where it was found last.
        let old = p.seen[way];
        let going = p.pace[way].truncate();
        p.pace[way] = if old.w > 0.0 && found.w > 0.0 && since > 1e-3 && !moves {
            // Its speed at the end of that time, from the mean of it and of the time
            // before.
            let last = old.truncate() - going * p.state.w;
            let mean = (found.truncate() - last) * (1.0 / since);
            let before = p.pace[way].w;
            let more = if before > 0.0 { since / (since + before) } else { 0.0 };
            let old_mean = going - p.bend[way].truncate();
            let change = (mean - old_mean) * more;
            p.bend[way] = change.extend(0.0);
            (mean + change).extend(since)
        } else {
            p.bend[way] = Vec4::ZERO;
            Vec4::ZERO
        };
        p.seen[way] = found;
        way += 1;
    }
    let e = if held { -fall.e } else { fall.e };
    p.n = fall.n.extend(fall.u);
    p.m = fall.m.extend(fall.w);
    p.state = vec4(e, left + p.state.z, late, 0.0);
    p.shift.z = rest;
    pieces[i as usize] = p;
}

/// Every piece, once for each way its light takes. Its light is what a small ball
/// of hot gas sends to the eye, as long as nothing is in the way.
#[spirv(vertex)]
pub fn fall_vs(
    #[spirv(vertex_index)] vertex: u32,
    #[spirv(instance_index)] instance: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] colours: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] pieces: &[Piece],
    #[spirv(position)] out: &mut Vec4,
    out_uv: &mut Vec2,
    out_light: &mut Vec4,
) {
    let count = look.fall.w as u32;
    let (i, way) = (instance % count, instance / count);
    let p = pieces[i as usize];
    *out = vec4(2.0, 2.0, 0.0, 1.0);
    *out_uv = Vec2::ZERO;
    *out_light = Vec4::ZERO;
    let seen = p.seen[(way & 1) as usize];
    if p.state.x == 0.0 || seen.w <= 0.0 || seen.z < 0.02 {
        return;
    }
    let shift = if way == 0 { p.shift.x } else { p.shift.y };
    let shift = mix(1.0, shift, look.light.w);
    let spread = seen.w;
    let pixel = look.lens.z;
    let own = look.fall.y * spread.sqrt() / pixel;
    let px = (own * own + 0.62 * 0.62).sqrt().min(24.0);
    let light = glow(look, colours, look.fall.z * shift);
    // Spread over the sprite so that the sum stays the same.
    let sum = look.fall.x * spread / (pixel * pixel) / (TAU * px * px);
    let c = corner(vertex) * 2.4;
    *out = vec4(
        seen.x / look.lens.x + c.x * px * 2.0 / look.size.x * seen.z,
        seen.y / look.lens.y + c.y * px * 2.0 / look.size.y * seen.z,
        0.5 * seen.z,
        seen.z,
    );
    *out_uv = c;
    *out_light = (light * sum.min(50.0)).extend(0.0);
}

#[spirv(fragment)]
pub fn fall_fs(uv: Vec2, light: Vec4, out: &mut Vec4) {
    *out = (light.truncate() * (-0.5 * uv.dot(uv)).exp()).extend(0.0);
}
