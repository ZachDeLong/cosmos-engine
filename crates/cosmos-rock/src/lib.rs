//! Rock, iron and water that know when they melt and boil (research/notes/true-rock.md).
//!
//! [`Matter`] is a material: pressure, speed of sound, temperature, and how much of it is
//! melted and boiled, from its density and heat, out of a table of some 100 kB
//! ([`shaders/cosmos-rock/src/law.rs`](double::law), the same source for a graphics card).
//! The way back, from a temperature or an entropy, is here only.
//!
//! [`source`] and [`bake`] made the tables from published ones; [`shock`] and [`world`] hold
//! them against what shocks and worlds do. All in SI units.

pub mod bake;
pub mod curve;
pub mod shock;
pub mod source;
pub mod table;
pub mod water;
pub mod world;

pub use table::{ALLOY, IRON, Kind, Matter, ROCK, WATER};

/// The law in f64, over the same table: what f32 is held against.
#[path = "."]
pub mod double {
    pub type R = f64;
    pub type Table = [[f32; 4]];
    pub trait Float {}

    #[derive(Clone, Copy)]
    pub struct Four {
        pub x: R,
        pub y: R,
        pub z: R,
        pub w: R,
    }

    #[inline]
    pub fn four(t: &Table, i: u32) -> Four {
        let [x, y, z, w] = t[i as usize].map(f64::from);
        Four { x, y, z, w }
    }

    /// A number above 0 as its octave and how far into it, from 0 up to 1.
    #[inline]
    #[allow(clippy::cast_possible_wrap)]
    pub fn split(x: R) -> (R, R) {
        let bits = x.to_bits();
        let own = f64::from_bits(bits & ((1 << 52) - 1) | 1023 << 52);
        (((bits >> 52) as i32 - 1023).into(), own - 1.0)
    }

    #[path = "../../../shaders/cosmos-rock/src/law.rs"]
    pub mod law;
}

/// The law in f32, as a graphics card has it.
#[path = "."]
pub mod single {
    pub type R = f32;
    pub type Table = [[f32; 4]];
    pub trait Float {}

    #[derive(Clone, Copy)]
    pub struct Four {
        pub x: R,
        pub y: R,
        pub z: R,
        pub w: R,
    }

    #[inline]
    pub fn four(t: &Table, i: u32) -> Four {
        let [x, y, z, w] = t[i as usize];
        Four { x, y, z, w }
    }

    /// A number above 0 as its octave and how far into it, from 0 up to 1.
    #[inline]
    #[allow(clippy::cast_possible_wrap)]
    pub fn split(x: R) -> (R, R) {
        let bits = x.to_bits();
        let own = f32::from_bits(bits & 0x7f_ffff | 0x3f80_0000);
        (((bits >> 23) as i32 - 127) as f32, own - 1.0)
    }

    #[path = "../../../shaders/cosmos-rock/src/law.rs"]
    #[allow(clippy::duplicate_mod)]
    pub mod law;
}
