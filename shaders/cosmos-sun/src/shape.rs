//! What the shaders and the host (`crates/cosmos-viewer/src/sun.rs`) both have
//! to know about a star's surface: the noise, and where its dark threads lie.
//! Both include this file. Lengths are in Mm (1,000 km).

// The shaders have to be told where to find `floor`, the host does not.
#[allow(unused_imports)]
use super::{Float, Vec3};

/// Cells of noise after which it repeats. Every cut through it is askew, so
/// that a star never shows the same piece twice in a row.
pub const PERIOD: i32 = 32;
/// Texels along a side of the volume it is kept in: four for a cell.
pub const VOLUME: u32 = 128;

/// Pseudorandom number in [0, 1) for a lattice point, as in `cosmos-draw`.
pub fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth noise, about -1 to 1, one feature per unit: slopes at the corners of
/// a grid. `kind` picks one of several that have nothing to do with each other.
pub fn noise(p: Vec3, kind: i32) -> f32 {
    let f = p.floor();
    let t = p - f;
    let s = t * t * t * (t * (t * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let (x, y, z) = (f.x as i32, f.y as i32, f.z as i32);
    let corner = |dx: i32, dy: i32, dz: i32| {
        let m = PERIOD - 1;
        let at = ((x + dx) & m, (y + dy) & m, (z + dz) & m);
        let h = (hash(at.0 + 64 * kind, at.1, at.2) * 65_536.0) as u32;
        let slope = |k: u32| (((h >> k) & 31) as f32 - 15.5) / 15.5;
        slope(0) * (t.x - dx as f32) + slope(5) * (t.y - dy as f32) + slope(10) * (t.z - dz as f32)
    };
    let edge = |dy: i32, dz: i32| {
        let a = corner(0, dy, dz);
        a + (corner(1, dy, dz) - a) * s.x
    };
    let near = edge(0, 0) + (edge(1, 0) - edge(0, 0)) * s.y;
    let far = edge(0, 1) + (edge(1, 1) - edge(0, 1)) * s.y;
    (2.1 * (near + (far - near) * s.z)).max(-1.3).min(1.3)
}

pub fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Turn a place before it is looked up in the noise, so that no face of the
/// star lies along the grid.
pub fn askew(p: Vec3) -> Vec3 {
    Vec3::new(
        0.7711 * p.x - 0.5273 * p.y + 0.3569 * p.z,
        0.2847 * p.x + 0.7891 * p.y + 0.5443 * p.z,
        -0.5687 * p.x - 0.3181 * p.y + 0.7585 * p.z,
    )
}

/// Dark threads: how far `p` is from the middle of the nearest one in units of
/// noise, and how much of one there is. They lie where a slow noise is zero, as
/// the real ones lie where the field turns over. `scale` is 1 for the Sun.
/// `noise` is the first kind of noise, askew.
pub fn thread(p: Vec3, scale: f32, shift: Vec3, noise: impl Fn(Vec3) -> f32) -> (f32, f32) {
    let w = p * (1.0 / (230.0 * scale)) + shift;
    let line = noise(w)
        + 0.09 * noise(w * 3.7 + Vec3::splat(3.1))
        + 0.012 * noise(w * 13.0 + Vec3::splat(5.3));
    let most = noise(w * 1.15 + Vec3::new(4.0, 4.5, 0.5));
    (line, step(0.26, 0.44, most))
}

/// How much there is of a thread at a share `u` of its way: nothing at both ends, and it
/// gets there without a step.
pub fn runs_out(u: f32) -> f32 {
    let u = u.max(0.0).min(1.0);
    let a = step(0.0, 0.34, u) * step(0.0, 0.34, 1.0 - u);
    a * a.sqrt()
}

/// A few threads of a bundle that light up together, and what they do now.
#[derive(Copy, Clone)]
pub struct Turn {
    /// How bright they are, 1 on average, and whether they are there at all: they change
    /// their place while nobody sees them.
    pub lit: f32,
    pub there: f32,
    /// How far to a side and up their place is from that of the bundle, -1 to 1.
    pub aside: f32,
    pub up: f32,
    pub own: f32,
}

/// Threads light up within minutes, stay for a while and cool. Then they are lit again
/// somewhere beside, or others are. One in five lasts an hour or two and the
/// others many hours to days, so that a
/// region is as alike to itself after 1 to 15 hours as real ones are. `t`: minutes.
/// `bundle`, `thread`: numbers from 0 to 1.
pub fn turn(t: f32, bundle: f32, thread: f32) -> Turn {
    let few = (thread * 6.0).floor();
    let key = (bundle * 1e6) as i32 + few as i32 * 77;
    let u = hash(key, 1, 611);
    let lasts = if u < 0.22 {
        60.0 + 400.0 * u
    } else {
        300.0 * (12.0f32).powf((u - 0.22) / 0.78)
    };
    // Whole turns in the minutes after which the card counts anew.
    let turns = (36_000.0 / lasts).round();
    let lasts = 36_000.0 / turns;
    // One after the other, within some minutes.
    let late = 0.10 * (thread * 6.0 - few);
    let x = t * (turns / 36_000.0) + hash(key, 2, 611) + 1.0 - late;
    let k = x.floor();
    let x = x - k;
    let k = (k - (k / turns).floor() * turns) as i32;
    let up = (9.0 / lasts).min(0.2);
    let bell = step(0.0, up, x) * (1.0 - step(0.30, 1.0, x));
    let own = hash(key, k, 612);
    Turn {
        lit: bell * (0.45 + 1.65 * own * own) / (0.65 - 0.5 * up),
        there: step(0.0, 0.5 * up, x) * (1.0 - step(0.93, 1.0, x)),
        aside: 2.0 * hash(key, k, 613) - 1.0,
        up: 2.0 * hash(key, k, 614) - 1.0,
        own: hash(key, k, 615),
    }
}
