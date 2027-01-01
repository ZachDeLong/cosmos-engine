//! Rock, iron and water on the card (research/notes/true-rock.md). `law.rs` is what a crash
//! needs; the kernels here only check and time it, next to Tillotson's formula of the gas
//! kernels. The host side is `crates/cosmos-rock`.

#![no_std]

use spirv_std::arch::IndexUnchecked;
use spirv_std::glam::{UVec3, UVec4, Vec4};
use spirv_std::spirv;

/// What `law.rs` counts with.
pub type R = f32;
pub type Four = Vec4;
#[allow(unused_imports)]
pub use spirv_std::num_traits::Float;

pub mod law;
#[path = "../../cosmos-gas/src/rock.rs"]
#[allow(dead_code)]
mod rock;

/// All materials in one buffer, and where this one begins.
#[derive(Clone, Copy)]
pub struct Table<'a> {
    pub all: &'a [Vec4],
    pub from: u32,
}

#[inline]
pub fn four(t: &Table, i: u32) -> Vec4 {
    // Every index in `law.rs` is held within the table that it reads.
    unsafe { *t.all.index_unchecked((t.from + i) as usize) }
}

/// A number above 0 as its octave and how far into it, from 0 up to 1.
#[inline]
pub fn split(x: f32) -> (f32, f32) {
    let bits = x.to_bits();
    let own = f32::from_bits(bits & 0x7f_ffff | 0x3f80_0000);
    (((bits >> 23) as i32 - 127) as f32, own - 1.0)
}

/// `points`: density, heat, where the material's table begins. `out`: pressure, sound,
/// temperature, melt; share of vapour.
#[spirv(compute(threads(64)))]
pub fn look_cs(
    #[spirv(global_invocation_id)] id: UVec3,
    #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] points: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Vec4],
    #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] out: &mut [Vec4],
    #[spirv(uniform, descriptor_set = 0, binding = 3)] by: &UVec4,
) {
    let i = id.x;
    if i >= by.x {
        return;
    }
    let p = unsafe { *points.index_unchecked(i as usize) };
    let t = Table {
        all,
        from: p.z as u32,
    };
    let l = law::look(&t, p.x, p.y);
    unsafe {
        *out.index_unchecked_mut(2 * i as usize) = Vec4::new(l.pressure, l.sound, l.kelvin, l.melt);
        *out.index_unchecked_mut(2 * i as usize + 1) = Vec4::new(l.vapour, 0.0, 0.0, 0.0);
    }
}

/// `by.z` questions one after the other for each of `by.x` pieces, each `by.y` points on:
/// 0 only reads the points, 1 asks the table, 2 Tillotson's formula.
#[inline]
fn many(points: &[Vec4], all: &[Vec4], by: &UVec4, i: u32, how: u32) -> Vec4 {
    let mut sum = Vec4::ZERO;
    let mut k = 0;
    let mut j = i;
    while k < by.z {
        let p = unsafe { *points.index_unchecked(j as usize) };
        if how == 1 {
            let t = Table {
                all,
                from: p.z as u32,
            };
            let (a, b) = law::push(&t, p.x, p.y);
            sum += Vec4::new(a, b, 0.0, 0.0);
        } else if how == 2 {
            let (rho, u) = (p.x / rock::DENSE, p.y / rock::HEAT);
            let (a, b) = if p.w > 0.5 {
                rock::push(&rock::IRON, rho, u)
            } else {
                rock::push(&rock::OLIVINE, rho, u)
            };
            sum += Vec4::new(a, b, 0.0, 0.0);
        } else {
            sum += p;
        }
        j += by.y;
        if j >= by.x {
            j -= by.x;
        }
        k += 1;
    }
    sum
}

macro_rules! timed {
    ($name:ident, $how:expr) => {
        #[spirv(compute(threads(64)))]
        pub fn $name(
            #[spirv(global_invocation_id)] id: UVec3,
            #[spirv(storage_buffer, descriptor_set = 0, binding = 0)] points: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 1)] all: &[Vec4],
            #[spirv(storage_buffer, descriptor_set = 0, binding = 2)] out: &mut [Vec4],
            #[spirv(uniform, descriptor_set = 0, binding = 3)] by: &UVec4,
        ) {
            if id.x < by.x {
                let own = many(points, all, by, id.x, $how);
                unsafe { *out.index_unchecked_mut(id.x as usize) = own };
            }
        }
    };
}

timed!(read_cs, 0);
timed!(table_cs, 1);
timed!(tillotson_cs, 2);
