//! The night behind the hole: the game's painted Milky Way (a copy of
//! `cosmos-viewer/src/hole_sky.rs`, so that the trial changes nothing there), where the
//! real one lies among the real stars.

use crate::sun::shape;
use glam::{DMat3, DQuat, DVec3, Vec3};

const WIDE: u32 = 4096;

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

fn place(long: f64, lat: f64) -> DVec3 {
    let ((sl, cl), (sb, cb)) = (long.to_radians().sin_cos(), lat.to_radians().sin_cos());
    DVec3::new(cb * cl, cb * sl, sb)
}

/// The galaxy's axes in J2000: to its middle, along it, north.
fn sky() -> DMat3 {
    let north = place(192.859_48, 27.128_25);
    let middle = place(266.404_99, -28.936_17);
    let middle = (middle - north * middle.dot(north)).normalize();
    DMat3::from_cols(middle, north.cross(middle), north)
}

/// From directions of J2000 to the hole's axes, turned so that the middle of the galaxy
/// is seen beside the hole from where the eye is at first (`round` and `above`, degrees).
/// The columns of the second one are the galaxy's axes there.
pub fn turned(round: f64, above: f64) -> (DMat3, DMat3) {
    let middle = place(round + 180.0 - 24.0, 12.0 - above);
    let right = middle.cross(DVec3::Z).normalize();
    let up = right.cross(middle);
    let (s, c) = 62f64.to_radians().sin_cos();
    let north = up * c - right * s;
    let own = DMat3::from_cols(middle, north.cross(middle), north);
    (own * sky().transpose(), own)
}

/// The same as in the game (`hole::turned` of the viewer) for a star whose way has there
/// this `turn` and `lean`: to set the two beside each other.
pub fn as_in_the_game(turn: f64, lean: f64) -> (DMat3, DMat3) {
    let way = DMat3::from_rotation_z(turn.to_radians()) * DMat3::from_rotation_x(lean.to_radians());
    game(way)
}

/// The same for a way that is turned by this from the gas's axes to the hole's there.
pub fn turned_in_the_game(way: DQuat) -> (DMat3, DMat3) {
    game(DMat3::from_quat(way))
}

fn game(way: DMat3) -> (DMat3, DMat3) {
    let round = 200.0 + 180.0 + 9.0;
    let middle = place(round, 7.0);
    let (s, c) = f64::to_radians(round).sin_cos();
    let right = DVec3::new(s, -c, 0.0);
    let up = right.cross(middle);
    let (s, c) = 58f64.to_radians().sin_cos();
    let north = up * c + right * s;
    let own = DMat3::from_cols(middle, north.cross(middle), north);
    let own = way.transpose() * own;
    (own * sky().transpose(), own)
}
