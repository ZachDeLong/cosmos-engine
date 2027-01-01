//! The cells of the maps in `fell.rs`, and how one of them shines on a place: sums that a test
//! works out again (`crates/cosmos-crash/tests/melt.rs`).

use core::f32::consts::PI;
use spirv_std::glam::{vec3, Vec3};
#[allow(unused_imports)]
use spirv_std::num_traits::Float;

/// Cells along a side: the ball unfolded to a square.
pub const SIDE: i32 = 48;

/// The direction of a cell.
pub fn way(i: i32, j: i32) -> Vec3 {
    way_at(i as f32 + 0.5, j as f32 + 0.5)
}

/// The direction of a place in the square, counted in cells.
pub fn way_at(i: f32, j: f32) -> Vec3 {
    let one = 2.0 / SIDE as f32;
    let (x, y) = (i * one - 1.0, j * one - 1.0);
    let z = 1.0 - x.abs() - y.abs();
    let sign = |x: f32| if x < 0.0 { -1.0 } else { 1.0 };
    let n = if z >= 0.0 {
        vec3(x, y, z)
    } else {
        vec3((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y), z)
    };
    n.normalize()
}

/// What one sees of matter so hot, in units of 2,300 K, to the fourth power: how much light
/// and heat come from it. Hotter vapour hides itself (`veil` in surface.rs says the same).
pub fn gives(kelvin: f32) -> f32 {
    let t = kelvin / 2.3;
    if t > 1.0 {
        t.powf(1.4).min(3.3)
    } else {
        t * t * t * t
    }
}

/// How much of the ball a cell is there, over the mean of all.
fn part_of_all(i: f32, j: f32) -> f32 {
    let one = 2.0 / SIDE as f32;
    let (x, y) = ((i * one - 1.0).abs(), (j * one - 1.0).abs());
    let z = 1.0 - x - y;
    // The eight sides are flat, 4 in all; what lies farther out on one looks smaller.
    let far = if z >= 0.0 {
        x * x + y * y + z * z
    } else {
        (1.0 - y) * (1.0 - y) + (1.0 - x) * (1.0 - x) + z * z
    };
    (1.0 / PI) / (far * far.sqrt())
}

/// How much of the sky over a place a cell and its neighbour fill together, `high` over the
/// ball that they lie on: as a small round plate does, or nine of them if they are near. `x` and
/// `n` are the place and its way out, in radii of that ball.
pub fn shines(i: i32, j: i32, high: f32, x: Vec3, n: Vec3) -> f32 {
    let middle = way(i, j) * (1.0 + high) - x;
    let parts = if middle.dot(middle) < 0.12 { 3 } else { 1 };
    let one = 2.0f32.sqrt() / parts as f32;
    let from = 0.5 - 0.5 * 2.0f32.sqrt();
    let size = 4.0 * PI / (SIDE * SIDE) as f32 * one * one * (1.0 + high) * (1.0 + high);
    let mut sum = 0.0;
    let mut k = 0;
    while k < parts * parts {
        let u = i as f32 + from + ((k % parts) as f32 + 0.5) * one;
        let v = j as f32 + from + ((k / parts) as f32 + 0.5) * one;
        let way = way_at(u, v);
        let d = way * (1.0 + high) - x;
        let far = d.dot(d);
        let faces = (-d.dot(way)).max(0.0) * d.dot(n).max(0.0);
        let face = size * part_of_all(u, v);
        sum += faces * face / (far * (PI * far + face)).max(1e-9);
        k += 1;
    }
    sum
}

/// How much of the sky over a place a round cloud of what glows fills, with a face of `a2`
/// (its radius squared): seen from all sides alike, and no nearer than it is wide (`soft`).
/// Nothing if the ball of radius 1, or the smaller world (`other`, its radius in `size`), stands
/// between. `to`, `x` and `n` as above.
pub fn stands_over(to: Vec3, a2: f32, soft: f32, x: Vec3, n: Vec3, other: Vec3, size: f32) -> f32 {
    let d = to - x;
    let up = d.dot(n);
    if up <= 0.0 {
        return 0.0;
    }
    let far = d.dot(d);
    let past = |m: Vec3, r: f32| {
        let t = (m - x).dot(d) / far.max(1e-9);
        let q = x + d * t.max(0.0).min(1.0) - m;
        t <= 0.02 || t >= 0.98 || q.dot(q) > r * r
    };
    if !past(Vec3::ZERO, 0.985) || (size > 0.0 && !past(other, 0.96 * size)) {
        return 0.0;
    }
    a2 * up / ((far + soft * soft) * (far + soft * soft).sqrt())
}

/// The same of a day over ground, for a place over it: every ninth cell throws back `bright` of
/// what it gets.
pub fn lit_below(i: i32, j: i32, bright: f32, x: Vec3, n: Vec3) -> f32 {
    let way = way(i, j);
    let d = way - x;
    let faces = (-d.dot(way)).max(0.0) * d.dot(n).max(0.0);
    let face = 9.0 * 4.0 * PI / (SIDE * SIDE) as f32 * part_of_all(i as f32 + 0.5, j as f32 + 0.5);
    let far = d.dot(d);
    bright * faces * face / (far * (PI * far + face)).max(1e-9)
}

/// How much of the Sun, half a degree wide, is seen past the edge of a ball `wide` that stands
/// `along` away towards it, where the middle of that ball is `miss` beside the way. `px`: the
/// width of a pixel there.
pub fn past_edge(wide: f32, along: f32, miss: f32, px: f32) -> f32 {
    let soft = 0.00465 * along + 0.5 * px;
    // The part of a round disc on one side of a line that crosses it.
    let t = ((miss - wide) / soft).max(-1.0).min(1.0);
    0.5 + (t * (1.0 - t * t).max(0.0).sqrt() + t.asin()) * (1.0 / PI)
}
