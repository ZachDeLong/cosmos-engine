//! The two bodies: where they are and how they turn, so that a crust that is painted on them
//! turns along; and how much light all that glows on each gives off.

use crate::pieces::Seen;
use crate::{at, glow, put, Flat, Look};
use spirv_std::glam::{IVec2, UVec3, UVec4, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// Where a body is and how large (0: there is none), how fast it goes, how it turns (an axis
/// times radians in a unit of time), and how far it has turned, as a quaternion.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Body {
    pub place: Vec4,
    pub speed: Vec4,
    pub spin: Vec4,
    pub turned: Vec4,
}

/// Which body a place belongs to, and how many of its radii it is away.
pub fn nearest(bodies: &[Body; 2], x: Vec3) -> (u32, f32) {
    let far = |b: Vec4| {
        if b.w > 0.0 {
            (x - b.truncate()).length() / b.w
        } else {
            1e9
        }
    };
    let (a, b) = (far(bodies[0].place), far(bodies[1].place));
    // What lies inside the larger one is its own by now.
    if b < a && a > 0.97 {
        (1, b)
    } else {
        (0, a)
    }
}

/// Which body a piece came from, by where it was at first: the smaller world is kept beside the
/// larger one there. Once one is deep in the other, places alone no longer tell.
pub fn born(bodies: &[Body; 2], first: Vec4) -> u32 {
    if first.x > 3.5 && bodies[1].place.w > 0.0 {
        1
    } else {
        0
    }
}

/// Rows of the small picture in which all pieces of a body are added up.
pub const ROWS: u32 = 5;
/// Sums of a group of pieces: the rows of both bodies.
pub const SUMS: u32 = 2 * ROWS;

/// What one piece adds to the sums of the body `k`: mass times place, mass times speed, turn
/// and lever; where light comes from, and its colour. `k` above 1: nothing.
pub struct Adds {
    pub k: u32,
    pub rows: [Vec4; ROWS as usize],
}

impl Adds {
    pub fn nothing() -> Self {
        Self {
            k: 2,
            rows: [Vec4::ZERO; ROWS as usize],
        }
    }
}

/// What a piece adds. `first`: its `dye`, only looked at inside another picture.
pub fn adds(look: &Look, bodies: &[Body; 2], colours: &[Vec4], s: &Seen, first: Vec4) -> Adds {
    let mut own = Adds::nothing();
    let x = s.place.truncate();
    let (mut k, mut far) = nearest(bodies, x);
    let mut counts = true;
    if look.inside.z > 0.5 {
        k = born(bodies, first);
        // The middle of the larger world would jump when the smaller one is no longer a body
        // of its own: what fell in never counts for it.
        counts = k != 0 || first.x <= 3.5;
        let b = if k == 0 { bodies[0] } else { bodies[1] };
        far = (x - b.place.truncate()).length() / b.place.w.max(1e-6);
    }
    let b = if k == 0 { bodies[0] } else { bodies[1] };
    own.k = k;
    let d = x - b.place.truncate();
    if counts && far <= 1.15 {
        let mass = if s.made.x > 0.5 {
            look.heavy.x
        } else if s.made.x < -0.5 {
            look.heavy.y
        } else {
            1.0
        };
        let v = s.speed.truncate();
        own.rows[0] = (x * mass).extend(mass);
        own.rows[1] = (v * mass).extend(0.0);
        own.rows[2] = turn_of(&b, d, v, mass);
    }
    let sure = s.out.truncate().length();
    if sure >= 0.5 && s.heat.x >= 1.2 {
        // A layer of the surface is about two pieces deep. A crust dims it.
        let lump = s.place.w;
        let dim = 1.0 - 0.7 * s.heat.z.max(0.0);
        let light = glow(look, colours, 1e3 * s.heat.x) * (0.5 * lump * lump * dim);
        let sum = light.x + light.y + light.z;
        own.rows[3] = (x * sum).extend(sum);
        own.rows[4] = light.extend(d.dot(d) * sum);
    }
    own
}

/// The sums of 64 groups become one. Always in the same order, so always the same to the bit,
/// and no small number is ever added to one of all ten million pieces.
/// `level`: where the sums begin that are read, how many groups there are, where the new ones go.
#[spirv(compute(threads(10)))]
pub fn gather_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] row: u32,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] parts: &mut [Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 1)] level: &UVec4,
) {
    let mut k = 64 * group.x;
    let end = (k + 64).min(level.y);
    let mut sum = Vec4::ZERO;
    while k < end {
        sum += at(parts, (level.x + k) * SUMS + row);
        k += 1;
    }
    put(parts, (level.z + group.x) * SUMS + row, sum);
}

/// The last sums in the order of the small picture, a row of which begins every 256 bytes in a
/// buffer that it is copied from.
#[spirv(compute(threads(1)))]
pub fn total_cs(
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] parts: &[Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 1)] level: &UVec4,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] to: &mut [Vec4],
) {
    let mut k = 0;
    while k < SUMS {
        put(to, k % ROWS * 16 + k / ROWS, at(parts, level.x * SUMS + k));
        k += 1;
    }
}

/// What a piece of so much `mass`, `d` from the middle of its body, adds to how that turns: its
/// turn, and its lever around the axis that the body has now. One without an axis is taken as
/// a ball.
pub fn turn_of(b: &Body, d: Vec3, v: Vec3, mass: f32) -> Vec4 {
    let turn = d.cross(v - b.speed.truncate()) * mass;
    let fast = b.spin.truncate().length();
    let far = d.dot(d);
    let lever = if fast > 1e-6 {
        let along = d.dot(b.spin.truncate()) / fast;
        far - along * along
    } else {
        far * (2.0 / 3.0)
    };
    turn.extend(lever * mass)
}

/// For `ice::sum_vs`, which still adds up by drawing points.
#[spirv(fragment)]
pub fn sum_fs(#[spirv(flat)] own: Vec4, out: &mut Vec4) {
    *out = own;
}

/// One body from its sums.
fn next(b: Body, a: Vec4, v: Vec4, t: Vec4, dt: f32) -> Body {
    if a.w <= 0.0 || b.place.w <= 0.0 {
        return b;
    }
    let one = 1.0 / a.w;
    let spin = t.truncate() * (1.0 / t.w.max(1e-9));
    // Smoothly, for in a crash there is no one turn.
    let was = b.spin.truncate();
    let own = was + (spin - was) * (dt * 2.0).min(1.0);
    // Half of what it turns by, and that after what it had turned.
    let half = own * (0.5 * dt);
    let far = half.length();
    let part = if far > 1e-9 { far.sin() / far } else { 1.0 };
    let (p, c) = (half * part, far.cos());
    let q = b.turned.truncate();
    let turned = (q * c + p * b.turned.w + p.cross(q)).extend(c * b.turned.w - p.dot(q));
    Body {
        place: (a.truncate() * one).extend(b.place.w),
        speed: (v.truncate() * one).extend(0.0),
        spin: own.extend(0.0),
        turned: turned * (1.0 / turned.length().max(1e-9)),
    }
}

/// Where the bodies are now, from the sums.
#[spirv(compute(threads(1)))]
pub fn bodies_cs(
    #[spirv(uniform, descriptor_set = 0, binding = 0)] look: &Look,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] bodies: &mut [Body; 2],
    #[spirv(descriptor_set = 0, binding = 2)] sums: &Flat,
) {
    let row = |k: i32, r: i32| -> Vec4 { sums.fetch(IVec2::new(k, r)) };
    let dt = look.how.z;
    let a = next(bodies[0], row(0, 0), row(0, 1), row(0, 2), dt);
    let mut b = next(bodies[1], row(1, 0), row(1, 1), row(1, 2), dt);
    // Two that have become one.
    let d = a.place.truncate() - b.place.truncate();
    if b.place.w > 0.0 && d.length() < 0.6 * a.place.w {
        if look.inside.z > 0.5 {
            // It is drawn as a body of its own for 0.1 hours, however deep it is by then, and
            // nothing may jump when it ends. Hours in a unit of time: 0.224.
            if 24.0 * look.home[2].w > 0.1 {
                b.place.w -= a.place.w * (0.224 * dt) * 3.0;
            }
            if b.place.w < 0.01 * a.place.w {
                b.place.w = 0.0;
            }
        } else {
            b.place.w = 0.0;
        }
    }
    bodies[0] = a;
    bodies[1] = b;
}

/// The light of one body's glow at `x`.
fn one_shines(sums: &Flat, own: Vec3, k: i32, x: Vec3, n: Vec3) -> Vec3 {
    let a: Vec4 = sums.fetch(IVec2::new(k, 3));
    let c: Vec4 = sums.fetch(IVec2::new(k, 4));
    if a.w <= 0.0 {
        return Vec3::ZERO;
    }
    let one = 1.0 / a.w;
    let middle = a.truncate() * one;
    let off = middle - own;
    let wide = (c.w * one - off.dot(off)).max(0.0);
    let to = middle - x;
    let far = to.dot(to);
    let facing = if n.dot(n) > 0.5 {
        (n.dot(to) / (far + 0.3 * wide).max(1e-6).sqrt()).max(0.0)
    } else {
        0.35
    };
    c.truncate() * (facing / (3.1416 * (far + 0.6 * wide + 0.01)))
}

/// The light of what glows on the bodies, at a place from which `n` points to the outside
/// (0: it takes light from all sides). As from one ball around the middle of the glow,
/// without shadows but for the body's own.
pub fn shone(sums: &Flat, bodies: &[Body; 2], x: Vec3, n: Vec3) -> Vec3 {
    one_shines(sums, bodies[0].place.truncate(), 0, x, n)
        + one_shines(sums, bodies[1].place.truncate(), 1, x, n)
}

/// `d` turned by the quaternion of `axis` and `w`.
fn round(axis: Vec3, w: f32, d: Vec3) -> Vec3 {
    let side = axis.cross(d) * 2.0;
    d + side * w + axis.cross(side)
}

/// A direction of a body as it was at first, turned as that body is now.
pub fn turned(b: &Body, d: Vec3) -> Vec3 {
    round(b.turned.truncate(), b.turned.w, d)
}

/// A direction as seen from a body that turns: the other way round.
pub fn turned_back(b: &Body, d: Vec3) -> Vec3 {
    round(-b.turned.truncate(), b.turned.w, d)
}

/// As seen from a body that turns: back by how far it has turned.
pub fn back(b: &Body, x: Vec3) -> Vec3 {
    turned_back(b, x - b.place.truncate())
}
