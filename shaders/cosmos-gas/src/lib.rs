//! Shaders of the gas, authored in Rust and compiled to SPIR-V with Rust-GPU
//! (research/notes/gas.md). The host side is `crates/cosmos-gas`.
//!
//! The gas is made of pieces of equal mass, each spread out over its nearest 60
//! neighbours (smoothed particles). They lie in the order of a curve that fills
//! space, so neighbours in space are neighbours in memory. 16 in a row are a leaf,
//! 64 a bunch, and four leaves (or four of what is above them) a box of the tree.
//!
//! Every piece has a step of its own, the longest one halved some times. One round:
//!
//! 1. `clock_cs`: on to the next moment at which a piece ends its step.
//! 2. `drift_cs`: all pieces move, with the hole's pull alone (`law::fall`).
//! 3. `leaf_cs`, `node_cs`: boxes of the tree.
//! 4. `mark_cs`: the bunches that have a piece whose step ends.
//! 5. `dense_cs`: how dense the gas is there.
//! 6. `pull_cs`: how strongly the pieces attract each other, if they do. Or the one of
//!    `group.rs`, which is quicker.
//! 7. `push_cs`: pressure and shocks, and with them the next step's length.
//! 8. `least_cs`: which step ends next.
//!
//! With `By::rock` the pieces are rock, iron and ice: `speed.w` is then their heat, not an
//! entropy, and `rock::Mark` says what `dense.w` holds.
//!
//! If the host asks for strength, `solid::carry_cs` goes with 2, `solid::cut_cs` with 5, and
//! `push_solid_cs` is 7.
//!
//! `tell_cs` says how much of this is done for one picture.
//!
//! Now and then `key_cs`, `count_cs`, `sum_cs`, `move_cs`, `before_cs` and `sorted_cs` put the
//! pieces in order again.

#![no_std]

use spirv_std::arch::{
    atomic_i_add, atomic_or, atomic_store, atomic_u_max, atomic_u_min,
    workgroup_memory_barrier_with_group_sync, IndexUnchecked,
};
use spirv_std::glam::{UVec4, Vec3, Vec4};
use spirv_std::memory::Scope;

/// What `law.rs` counts with.
pub type R = f32;
pub type V = Vec3;
#[allow(unused_imports)]
pub use spirv_std::num_traits::Float;

#[path = "../../cosmos-sun/src/shape.rs"]
#[allow(dead_code)]
mod shape;

pub mod draw;
pub mod gas;
pub mod group;
pub mod law;
pub mod lit;
pub mod made;
pub mod mist;
pub mod rock;
pub mod solid;
pub mod sort;
pub mod tell;
pub mod tree;

pub type Flat = spirv_std::Image!(2D, type = f32, sampled);

/// Pieces in a leaf and in a bunch.
pub const LEAF: u32 = 16;
pub const BUNCH: u32 = 64;
/// Boxes in the box above them.
pub const FOUR: u32 = 4;
/// Moments in the longest step.
pub const TICKS: u32 = 4096;
/// What is farther from the hole than this lies at the edge of the curve.
pub const FAR_AWAY: f32 = 1000.0;

/// What stays the same over many rounds, std140.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct By {
    /// Pieces, leaves, levels of the tree, bunches.
    pub count: UVec4,
    /// Where each level's boxes begin, and how many there are.
    pub level: [UVec4; 8],
    /// Mass of a piece, the gas's exponent, how wide a piece is over the distance to
    /// its neighbours, and the viscosity for sound.
    pub gas: Vec4,
    /// The viscosity for shocks, how much heat goes from piece to piece, and the
    /// share of the time that a sound or a pull takes, which a step may last.
    pub more: Vec4,
    /// 1 if there is a hole, how near it takes a piece away, how strongly the pieces
    /// attract each other, and how large a box may look for them.
    pub hole: Vec4,
    /// The longest step, the widest piece, and by how much speeds fall in a unit of
    /// time (to calm a star down). GM/c^2 of the hole: 1, or 0 for Newton's pull.
    pub time: Vec4,
    /// 1: every piece ends its step now. 1: no pressure. Only pieces with a number below
    /// the third attract each other. The bits of the reach beyond which no piece's own pull
    /// gets softer; 0: there is none.
    pub flags: UVec4,
    /// A star in place of the hole, if the first is not 0: how large its core is and
    /// how soft that is (`law::by_star`). Which share of their speed some pieces lose in
    /// a unit of time, and how many these are, from number 0 on.
    pub star: Vec4,
    /// Rock and iron in place of the ideal gas (`rock.rs`), if the first is 1: the pieces
    /// with a number below the second are iron, and each is so many times as heavy as one
    /// of rock. The last: 1 if friction fades where the matter only turns. With 2 as the
    /// first, pressure comes from the tables of `made.rs` and not from Tillotson's formula.
    pub rock: Vec4,
    /// Friction that rises where the gas is squeezed and fades away after that, if the
    /// first is 1 (Morris and Monaghan 1997): the least of it, and how fast it fades. The
    /// last: which part of its heat the gas shines away in a unit of time, down to a
    /// pressure over density of `over.w`; 0 if it keeps all.
    pub fade: Vec4,
    /// The sides of a box that goes on behind each wall as it began at the other, for
    /// tests, and 1 over them. A side of 0 has no walls.
    pub side: Vec4,
    pub over: Vec4,
    /// Pieces from the first number on are ice, each so many times as heavy as one of rock.
    pub ice: Vec4,
    /// Where the tables of iron, rock and ice begin.
    pub tables: UVec4,
    /// While `time.z` calms two worlds that lie at x = -a and x = a: a, and how fast the one
    /// and the other shall turn around z. 0: all come to rest.
    pub turn: Vec4,
    /// A large world near by, and its mass; 0: there is none. The place 0 falls freely about
    /// it, so a piece feels how its pull there differs from that at 0. Its radius; and for gas at a
    /// hole how much of what it brings neighbours together is no shock. The third: 1 if each
    /// piece has a step of its own and tells the others which one it needs (`gas::State`).
    pub near: Vec4,
    pub near_size: Vec4,
    /// For `group.rs`: which share of the least pull on a leaf's pieces what is left out of a
    /// box may have, by which share a pull may be off that is older than a step (0: it never is
    /// older), how wide a leaf may be over its distance to a box that it takes as a whole, and how
    /// wide both may be as long as no pull is known.
    pub quick: Vec4,
}

/// The shortest way between two places in the box of [`By::side`].
#[inline]
pub fn shortest(by: &By, d: Vec3) -> Vec3 {
    d - by.side.truncate() * (d * by.over.truncate() + 0.5).floor()
}

/// How many times as heavy as `By::gas.x` the piece with this number is.
#[inline]
pub fn weighs(by: &By, number: u32) -> f32 {
    if (number as f32) < by.rock.y {
        by.rock.z
    } else if (number as f32) >= by.ice.x {
        by.ice.y
    } else {
        1.0
    }
}

/// Places in the buffer of the clock.
pub const NOW: usize = 0;
pub const STEP: usize = 1;
pub const NEXT: usize = 2;
pub const EATEN: usize = 3;
pub const FULL: usize = 4;
pub const DONE: usize = 5;
/// The first bunch of the list that is up in `dense_cs`, `pull_cs` and `push_cs`, if a
/// round is done in parts (`tell.rs`).
pub const FROM_DENSE: usize = 8;
pub const FROM_PULL: usize = 9;
pub const FROM_PUSH: usize = 10;

/// Everything on the card that belongs to this program.
pub const DEVICE: u32 = Scope::QueueFamily as u32;
pub const GROUP: u32 = Scope::Workgroup as u32;
/// No order besides the atomic's own.
pub const FREE: u32 = 0;

/// `list[i]` without a check.
#[inline]
pub fn at<T: Copy>(list: &[T], i: u32) -> T {
    // SAFETY: every index comes from a count that the host has made the buffer for.
    unsafe { *list.index_unchecked(i as usize) }
}

#[inline]
pub fn put<T: Copy>(list: &mut [T], i: u32, x: T) {
    // SAFETY: as in `at`.
    unsafe { *list.index_unchecked_mut(i as usize) = x }
}

/// The same for what a group shares.
#[inline]
pub fn of<T: Copy, const N: usize>(list: &[T; N], i: u32) -> T {
    // SAFETY: as in `at`; the kernels stay below the length of these too.
    unsafe { *list.index_unchecked(i as usize) }
}

#[inline]
pub fn lay<T: Copy, const N: usize>(list: &mut [T; N], i: u32, x: T) {
    // SAFETY: as in `of`.
    unsafe { *list.index_unchecked_mut(i as usize) = x }
}

pub fn add(x: &mut u32, by: u32) -> u32 {
    // SAFETY: only atomics touch such a place while others may.
    unsafe { atomic_i_add::<u32, DEVICE, FREE>(x, by) }
}

pub fn add_here(x: &mut u32, by: u32) -> u32 {
    // SAFETY: as in `add`.
    unsafe { atomic_i_add::<u32, GROUP, FREE>(x, by) }
}

pub fn most(x: &mut u32, by: u32) {
    // SAFETY: as in `add`.
    unsafe {
        atomic_u_max::<u32, DEVICE, FREE>(x, by);
    }
}

pub fn most_here(x: &mut u32, by: u32) {
    // SAFETY: as in `add`.
    unsafe {
        atomic_u_max::<u32, GROUP, FREE>(x, by);
    }
}

pub fn least(x: &mut u32, by: u32) {
    // SAFETY: as in `add`.
    unsafe {
        atomic_u_min::<u32, DEVICE, FREE>(x, by);
    }
}

pub fn least_here(x: &mut u32, by: u32) {
    // SAFETY: as in `add`.
    unsafe {
        atomic_u_min::<u32, GROUP, FREE>(x, by);
    }
}

pub fn either(x: &mut u32, by: u32) {
    // SAFETY: as in `add`.
    unsafe {
        atomic_or::<u32, GROUP, FREE>(x, by);
    }
}

pub fn set_here(x: &mut u32, to: u32) {
    // SAFETY: as in `add`.
    unsafe { atomic_store::<u32, GROUP, FREE>(x, to) }
}

pub fn wait() {
    workgroup_memory_barrier_with_group_sync();
}

pub fn largest(v: Vec3) -> f32 {
    v.x.max(v.y).max(v.z)
}
