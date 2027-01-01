//! Friction inside rock and ice that is solid (research/notes/strength.md): the shear stress
//! S of each piece. It grows with the change of shape as in a spring and turns along with the
//! piece, but is never more than friction holds under the pressure there. Meier et al. 2026
//! (arXiv:2603.19764), equations 13, 18 to 24 and 31 to 37.
//!
//! These kernels and `push_solid_cs` only run if the host asks for strength. The others know
//! nothing of it.
//!
//! S has no trace, so five numbers are enough: xx, yy, xy, xz in the first four, yz in the
//! next, and beside that how much friction held when it was last asked. After that come six
//! numbers that make up for others lying unevenly around a piece ([`mended`]), and three fours
//! with how the speed changes along x, y and z. `hold` has these for the middle of the piece's
//! step, as its speed is, and `taut` as they are guessed to be now, six fours for each piece.
//! `rate` has two: how fast S changes, and behind that the pressure averaged over the others.
//!
//! The same six numbers go into the force as into the gradient of the speed. Then two pieces
//! never turn each other by what they do, and the work is what becomes heat (Bonet and Lok
//! 1999). With the gradient alone, as in Meier et al., a moon of 20,000 pieces lost 2.3% of its
//! spin in three turns.

use crate::made::{law, Table};
use crate::rock::{DENSE, HEAT};
use crate::{at, put, By, BUNCH, FROM_DENSE, NOW};
use spirv_std::glam::{vec3, vec4, Mat3, UVec3, UVec4, Vec3, Vec4};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;
use spirv_std::spirv;

/// How much friction holds, for iron, rock and ice, std140. In the units of `rock.rs`.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Grips {
    /// Two for each material. The first: which share of the pressure broken rock holds, the
    /// same for whole rock, the most that whole rock ever holds, and how stiff it is against
    /// shear. The second: what is held at least and which share of the pressure on top of
    /// that, as another limit (ice), how fast it gets weak towards its melting point, and
    /// what holds without any pressure.
    pub own: [Vec4; 6],
    /// A pull that is the same everywhere, for tests; pieces with a number below the last
    /// stay where they are.
    pub slope: Vec4,
    /// Iron, rock and ice with a number below these hold nothing: those of a world that is
    /// to be as soft as melt beside one that is not.
    pub from: Vec4,
}

/// Which of the three a piece is.
#[inline]
pub fn material(by: &By, number: u32) -> u32 {
    if (number as f32) < by.rock.y {
        0
    } else if (number as f32) >= by.ice.x {
        2
    } else {
        1
    }
}

/// S as a matrix.
#[inline]
pub fn full(a: Vec4, b: Vec4) -> Mat3 {
    Mat3::from_cols(
        vec3(a.x, a.z, a.w),
        vec3(a.z, a.y, b.x),
        vec3(a.w, b.x, -a.x - a.y),
    )
}

/// S, not larger than friction holds: by which share it has to shrink.
#[inline]
pub fn slips(a: Vec4, b: Vec4, holds: f32) -> f32 {
    let z = a.x + a.y;
    let two = 0.5 * (a.x * a.x + a.y * a.y + z * z) + a.z * a.z + a.w * a.w + b.x * b.x;
    let own = two.sqrt();
    if own > holds {
        holds / own
    } else {
        1.0
    }
}

/// How fast S changes: the gradient of the speed as three columns (how it changes along x, y
/// and z), and the stiffness.
#[inline]
pub fn grows(s: &Mat3, g: &Mat3, stiff: f32) -> (Vec4, Vec4) {
    let t = g.transpose();
    // How fast it is stretched, and how fast it turns.
    let stretch = (*g + t) * 0.5;
    let turn = (*g - t) * 0.5;
    let third = (stretch.x_axis.x + stretch.y_axis.y + stretch.z_axis.z) / 3.0;
    let round = turn * *s;
    // W S - S W, and S W is minus the transpose of W S.
    let round = round + round.transpose();
    let two = 2.0 * stiff;
    (
        vec4(
            two * (stretch.x_axis.x - third) + round.x_axis.x,
            two * (stretch.y_axis.y - third) + round.y_axis.y,
            two * stretch.y_axis.x + round.y_axis.x,
            two * stretch.z_axis.x + round.z_axis.x,
        ),
        vec4(two * stretch.z_axis.y + round.z_axis.y, 0.0, 0.0, 0.0),
    )
}

/// A symmetric matrix from xx, yy, zz and xy, xz, yz.
#[inline]
pub fn even(same: Vec3, cross: Vec3) -> Mat3 {
    Mat3::from_cols(
        vec3(same.x, cross.x, cross.y),
        vec3(cross.x, same.y, cross.z),
        vec3(cross.y, cross.z, same.z),
    )
}

/// The inverse of such a matrix that is nearly 1 inside of matter. A piece with too few
/// others around it gets 1.
#[inline]
pub fn mended(same: Vec3, cross: Vec3) -> (Vec3, Vec3) {
    let (a, b, c) = (same.x, same.y, same.z);
    let (d, e, f) = (cross.x, cross.y, cross.z);
    let xx = b * c - f * f;
    let xy = e * f - d * c;
    let xz = d * f - b * e;
    let all = a * xx + d * xy + e * xz;
    if all < 0.1 {
        return (Vec3::ONE, Vec3::ZERO);
    }
    let one = 1.0 / all;
    let yy = a * c - e * e;
    let yz = d * e - a * f;
    let zz = a * b - d * d;
    let (same, cross) = (vec3(xx, yy, zz) * one, vec3(xy, xz, yz) * one);
    // Some that fly alone and nearly in one plane would get a correction without end. On a
    // flat surface it is 2 along each way.
    if same.dot(same) + 2.0 * cross.dot(cross) > 64.0 {
        return (Vec3::ONE, Vec3::ZERO);
    }
    (same, cross)
}

/// S times what makes up for the others, from the three fours of a piece.
#[inline]
pub fn pulls(a: Vec4, b: Vec4, c: Vec4) -> Mat3 {
    full(a, b) * even(vec3(b.z, b.w, c.x), vec3(c.y, c.z, c.w))
}

/// Two pieces `far` apart (over the larger reach) that go with the matter around them come
/// closer or part by so much for each length between them, by what each of the two sees around
/// it. Only what they do beyond that is noise or a shock, and has friction. Where the two do
/// not agree it is 0 (van Leer's limit, as in Frontiere et al. 2017 and Rosswog 2020). With the
/// share of Balsara in its place the noise stayed, and sand slid at 28 degrees that holds 30.
#[inline]
pub fn smooth(own: f32, its: f32, far: f32) -> f32 {
    let both = own + its;
    if own * its <= 0.0 {
        return 0.0;
    }
    let mut share = (4.0 * own * its / (both * both)).min(1.0);
    // Not for the closest: they shall not fall together.
    let close = (0.5 - far).max(0.0) * 5.0;
    share *= (-close * close).exp();
    0.5 * both * share
}

/// What each piece's S is guessed to be now. Goes with `drift_cs`.
#[spirv(compute(threads(64)))]
pub fn carry_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 16)] hold: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 17)] rate: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 18)] taut: &mut [Vec4],
) {
    let i = id.x;
    if i >= by.count.x {
        return;
    }
    let s = at(state, i);
    let gone = crate::gas::since(by, clock[NOW], s.x, s.y);
    let mut a = at(hold, 6 * i) + at(rate, 2 * i) * gone;
    let mut b = at(hold, 6 * i + 1);
    b.x += at(rate, 2 * i + 1).x * gone;
    let f = slips(a, b, b.y);
    a *= f;
    b.x *= f;
    put(taut, 6 * i, a);
    put(taut, 6 * i + 1, b);
    let mut k = 2;
    while k < 6 {
        put(taut, 6 * i + k, at(hold, 6 * i + k));
        k += 1;
    }
}

/// How much friction holds at a pressure.
#[inline]
pub fn holds(g: Vec4, h: Vec4, pressure: f32) -> f32 {
    let p = pressure.max(0.0);
    let whole = g.y * p / (1.0 + g.y * p / g.z.max(1e-20));
    h.w + (g.x * p).min(whole).min(h.x + h.y * p)
}

/// How much friction holds in the pieces whose step ends, and S no larger than that. Goes
/// after `dense_cs`, for the same bunches.
#[spirv(compute(threads(64)))]
pub fn cut_cs(
    #[spirv(workgroup_id)] group: UVec3,
    #[spirv(local_invocation_index)] lid: u32,
    #[spirv(uniform, descriptor_set = 0, binding = 0)] by: &By,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] place: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 5)] dense: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 6)] guess: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 7)] state: &[UVec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 8)] clock: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 10)] list: &[u32],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 14)] tables: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 17)] rate: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 18)] taut: &mut [Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 19)] grips: &Grips,
) {
    let i = at(list, group.x + clock[FROM_DENSE]) * BUNCH + lid;
    if i >= by.count.x || at(place, i).w <= 0.0 {
        return;
    }
    let d = at(dense, i);
    let number = at(state, i).z;
    let m = material(by, number);
    let (g, h) = (grips.own[2 * m as usize], grips.own[2 * m as usize + 1]);
    // The pressure around it from the last step. That of a single piece scatters by a third,
    // and then each piece slips at another time and another way. In the first step there is
    // none yet, and nothing holds.
    let from = if m == 0 {
        grips.from.x
    } else if m == 1 {
        grips.from.y
    } else {
        grips.from.z
    };
    let mut most = if (number as f32) < from {
        0.0
    } else {
        holds(g, h, at(rate, 2 * i + 1).y)
    };
    if most > 0.0 && h.z > 0.0 && by.rock.x > 1.5 {
        let from = if m == 0 {
            by.tables.x
        } else if m == 1 {
            by.tables.y
        } else {
            by.tables.z
        };
        let t = Table { all: tables, from };
        let rho = d.x * crate::weighs(by, number) * DENSE;
        let heat = at(guess, i).w * HEAT;
        let is = law::look(&t, rho, heat).kelvin;
        let melts = law::look(&t, rho, law::begins(&t, rho)).kelvin;
        // tanh, which is 1 long before its argument gets large.
        let x = (h.z * (melts / is.max(1.0) - 1.0)).max(0.0).min(9.0);
        let e = (-2.0 * x).exp();
        most *= (1.0 - e) / (1.0 + e);
    }
    let (mut a, mut b) = (at(taut, 6 * i), at(taut, 6 * i + 1));
    let f = slips(a, b, most);
    a *= f;
    b.x *= f;
    b.y = most;
    put(taut, 6 * i, a);
    put(taut, 6 * i + 1, b);
}
