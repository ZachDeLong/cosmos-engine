//! What a crash is made of, from the tables of `crates/cosmos-rock`: pressure, sound and
//! temperature of iron, rock and ice, in the units of `rock.rs`. The law that reads the
//! tables is `shaders/cosmos-rock/src/law.rs`.

use super::rock::{DENSE, HEAT};
use spirv_std::arch::IndexUnchecked;
#[allow(unused_imports)]
pub use spirv_std::num_traits::Float;

/// What `law.rs` counts with.
pub type R = f32;
pub type Four = spirv_std::glam::Vec4;

#[path = "../../cosmos-rock/src/law.rs"]
#[allow(clippy::manual_clamp)]
pub mod law;

/// All materials in one buffer, and where this one begins.
#[derive(Clone, Copy)]
pub struct Table<'a> {
    pub all: &'a [Four],
    pub from: u32,
}

#[inline]
pub fn four(t: &Table, i: u32) -> Four {
    // SAFETY: every index in `law.rs` is held within the table that it reads.
    unsafe { *t.all.index_unchecked((t.from + i) as usize) }
}

/// A number above 0 as its octave and how far into it, from 0 up to 1.
#[inline]
pub fn split(x: f32) -> (f32, f32) {
    let bits = x.to_bits();
    let own = f32::from_bits(bits & 0x7f_ffff | 0x3f80_0000);
    (((bits >> 23) as i32 - 127) as f32, own - 1.0)
}

/// As `rock::push`: pressure and speed of sound, never slower than a tenth of the sound in
/// the cold material.
#[inline]
pub fn push(t: &Table, rho: f32, u: f32) -> (f32, f32) {
    let (p, c) = law::push(t, rho * DENSE, u * HEAT);
    (p / DENSE / HEAT, c / HEAT.sqrt())
}
