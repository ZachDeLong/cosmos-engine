//! The sky in pieces, so that a pixel finds the stars near its own direction:
//! the six sides of a cube, each cut into squares. The host sorts the stars into
//! them (`crates/cosmos-viewer/src/hole_sky.rs`), the shader looks them up.

#[allow(unused_imports)]
use super::{Float, V};

/// Pieces along a side of the cube.
pub const SIDE: u32 = 24;
pub const COUNT: u32 = 6 * SIDE * SIDE;

/// The piece that a direction lies in.
pub fn cell(d: V) -> u32 {
    let (x, y, z) = (d.x.abs(), d.y.abs(), d.z.abs());
    let (side, across, up, long) = if x >= y && x >= z {
        (if d.x > 0.0 { 0 } else { 1 }, d.y, d.z, x)
    } else if y >= z {
        (if d.y > 0.0 { 2 } else { 3 }, d.z, d.x, y)
    } else {
        (if d.z > 0.0 { 4 } else { 5 }, d.x, d.y, z)
    };
    let to = |c: f32| {
        let at = (0.5 + 0.5 * c / long) * SIDE as f32;
        (at.max(0.0) as u32).min(SIDE - 1)
    };
    (side * SIDE + to(up)) * SIDE + to(across)
}
