//! What is behind the hole besides the real stars: the Milky Way, painted. It
//! lies where the real one does, brightest towards its middle. Its clouds and
//! dark lanes are made up.

use super::{light, shape};
use crate::stars;
use glam::{DVec3, Mat3, Vec3, Vec4};

/// `cells.rs` names the one that the shaders use.
type V = Vec3;
#[allow(dead_code)]
trait Float {}
#[allow(dead_code, clippy::manual_clamp)]
#[path = "../../../shaders/cosmos-hole/src/cells.rs"]
pub mod cells;

pub const WIDE: u32 = 4096;

/// Many layers of noise. Finer ones are weaker.
fn layers(p: Vec3, kind: i32, many: i32) -> f32 {
    let (mut sum, mut p, mut share) = (0.0, p, 1.0);
    for k in 0..many {
        sum += share * shape::noise(p + Vec3::splat(5.7 * k as f32), kind);
        p = shape::askew(p) * 2.03;
        share *= 0.55;
    }
    sum
}

/// A direction by galactic longitude and latitude in degrees.
fn on_sky(l: f32, b: f32) -> Vec3 {
    let (l, b) = (l.to_radians(), b.to_radians());
    Vec3::new(b.cos() * l.cos(), b.cos() * l.sin(), b.sin())
}

/// Light from a direction in the galaxy's own axes: x to its middle, z north.
fn light(d: Vec3) -> Vec3 {
    let long = d.y.atan2(d.x);
    let b = d.z.asin().to_degrees();
    let away = long.abs().to_degrees();
    let near = (-(away / 55.0).powi(2)).exp();
    let warp = 1.4 * layers(d * 1.7, 0, 3);
    let y = b - warp;
    let wide = 3.6 + 4.8 * near;
    let clouds = 0.8 * layers(d * 6.0, 1, 7);
    let band = (-(y / wide).abs().powf(1.35)).exp() * (0.32 + 0.95 * near);
    let bulge = 1.3 * (-(away / 13.0).powi(2) - (b / 8.5).powi(2)).exp();
    // Dust lies in a thin sheet along the middle, torn into lanes.
    let lane = 1.0
        - (2.2 * layers(d * 4.2 + Vec3::splat(9.0), 2, 7))
            .abs()
            .min(1.0);
    let sheet = (-((b + 0.6 - 0.8 * warp) / (2.3 + 2.4 * near)).powi(2)).exp();
    let dust = (sheet * (0.35 + 1.25 * lane + 0.5 * layers(d * 11.0, 3, 5))).max(0.0) * 1.9;
    let glow = (band * (1.15 * clouds).exp() + bulge * (0.5 * clouds).exp()).max(0.0);
    let old = near * 0.65;
    let colour = Vec3::new(0.80, 0.95, 1.40).lerp(Vec3::new(1.34, 0.96, 0.58), old);
    // Dust takes more of the blue.
    let through = Vec3::new(-0.8 * dust, -dust, -1.3 * dust);
    let through = Vec3::new(through.x.exp(), through.y.exp(), through.z.exp());
    let pink = (layers(d * 23.0, 1, 3) - 0.95).max(0.0) * band * 1.6;
    let two = [
        (280.5f32, -32.9f32, 4.2f32, 0.30f32),
        (302.8, -44.3, 2.1, 0.16),
    ];
    let mut clouds_of_magellan = 0.0;
    for (l, b, size, strong) in two {
        let at = on_sky(l, b);
        let off = at.dot(d).clamp(-1.0, 1.0).acos().to_degrees() / size;
        clouds_of_magellan += strong * (-off * off).exp() * (0.9 * layers(d * 30.0, 2, 5)).exp();
    }
    // The faint light that is everywhere.
    let all = 0.004 * (1.0 + 0.5 * layers(d * 2.0, 3, 4));
    // Faint stars, too many to tell apart: one here and there is brighter.
    let speck = shape::hash((long * 1303.0) as i32, (b * 22.7) as i32, 5);
    let specks = 0.75 + 5.0 * speck.powi(24) + 22.0 * speck.powi(500);
    (colour * glow * specks) * through
        + Vec3::new(1.0, 0.36, 0.42) * pink * through
        + Vec3::new(0.9, 0.97, 1.15) * (clouds_of_magellan + all)
}

/// All of it, with smaller and smaller copies: longitude across, latitude down.
pub fn paint() -> Vec<(u32, Vec<Vec3>)> {
    let (wide, high) = (WIDE as usize, WIDE as usize / 2);
    let mut first = vec![Vec3::ZERO; wide * high];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let part = high.div_ceil(threads);
    std::thread::scope(|s| {
        for (k, rows) in first.chunks_mut(part * wide).enumerate() {
            s.spawn(move || {
                for (i, c) in rows.iter_mut().enumerate() {
                    let (x, y) = (i % wide, k * part + i / wide);
                    let l = ((x as f32 + 0.5) / wide as f32 - 0.5) * std::f32::consts::TAU;
                    let b = (0.5 - (y as f32 + 0.5) / high as f32) * std::f32::consts::PI;
                    *c = light(Vec3::new(b.cos() * l.cos(), b.cos() * l.sin(), b.sin()));
                }
            });
        }
    });
    smaller(WIDE, first)
}

/// Pixels across of the picture of stars that cannot be told apart.
pub const FAINT: u32 = 1024;

/// The stars as the shader needs them. Two `Vec4` each: direction and temperature,
/// then their light for the film and in lux. They are sorted into the pieces of
/// the sky in `cells.rs`, and the second list says where each piece begins. Then
/// the same light as a picture, in candela per square metre, with smaller copies.
pub struct Stars {
    pub all: Vec<Vec4>,
    pub cells: Vec<u32>,
    pub faint: Vec<(u32, Vec<Vec3>)>,
}

/// `turn`: from the engine's axes to the disc's. `galaxy`: the galaxy's axes in
/// the disc's.
pub fn stars(turn: Mat3, galaxy: [DVec3; 3]) -> Stars {
    let mut sorted: Vec<(u32, [Vec4; 2])> = (stars::decode(stars::TABLE).iter())
        .map(|s| {
            // Temperature from the colour (Ballesteros 2012, arXiv:1201.1809).
            let b = 0.92 * s.bv.clamp(-0.4, 3.0);
            let kelvin = 4600.0 * (1.0 / (b + 1.7) + 1.0 / (b + 0.62));
            let dir = (turn * stars::to_world(s.dir)).normalize();
            let lux = light::MAGNITUDE_0 as f32 * 10f32.powf(-0.4 * s.v);
            let own = [
                dir.extend(kelvin),
                Vec4::new(stars::light(s.v), lux, 0.0, 0.0),
            ];
            (cells::cell(dir), own)
        })
        .collect();
    sorted.sort_by_key(|s| s.0);
    let begin = |k: u32| sorted.partition_point(|s| s.0 < k) as u32;
    let starts = (0..=cells::COUNT).map(begin).collect();

    let (wide, high) = (FAINT as usize, FAINT as usize / 2);
    let mut first = vec![Vec3::ZERO; wide * high];
    for (_, [dir, lights]) in &sorted {
        let d = dir.truncate().as_dvec3();
        let g = DVec3::from(galaxy.map(|a| a.dot(d)));
        let x = (g.y.atan2(g.x) / std::f64::consts::TAU + 0.5) * wide as f64;
        let y = (0.5 - g.z.clamp(-1.0, 1.0).asin() / std::f64::consts::PI) * high as f64;
        let (x, y) = ((x as usize).min(wide - 1), (y as usize).min(high - 1));
        // The solid angle of a pixel of this row.
        let part = std::f64::consts::PI / high as f64;
        let area = part * part * ((y as f64 + 0.5) * part).sin();
        first[y * wide + x] += Vec3::splat(lights.y / area as f32);
    }
    Stars {
        all: sorted.iter().flat_map(|s| s.1).collect(),
        cells: starts,
        faint: smaller(FAINT, first),
    }
}

/// A picture with smaller and smaller copies.
fn smaller(wide: u32, first: Vec<Vec3>) -> Vec<(u32, Vec<Vec3>)> {
    let mut all = vec![(wide, first)];
    while all.last().expect("one").0 > 2 {
        let (w, from) = all.last().expect("one");
        let (w, h) = (*w as usize, *w as usize / 2);
        let to = (0..w / 2 * (h / 2)).map(|i| {
            let (x, y) = (i % (w / 2) * 2, i / (w / 2) * 2);
            (from[y * w + x]
                + from[y * w + x + 1]
                + from[(y + 1) * w + x]
                + from[(y + 1) * w + x + 1])
                * 0.25
        });
        let to = to.collect();
        all.push((w as u32 / 2, to));
    }
    all
}

/// The galaxy's axes in the engine's: towards its middle, along its plane, and
/// its north pole, from their places in the sky (J2000).
pub fn axes(to_world: impl Fn(Vec3) -> Vec3) -> [DVec3; 3] {
    let place = |ra: f64, dec: f64| {
        let (ra, dec) = (ra.to_radians(), dec.to_radians());
        let d = DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin());
        to_world(d.as_vec3()).as_dvec3().normalize()
    };
    let north = place(192.859_48, 27.128_25);
    let middle = place(266.404_99, -28.936_17);
    let middle = (middle - north * middle.dot(north)).normalize();
    [middle, north.cross(middle), north]
}
