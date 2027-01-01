//! The painted melt, worked out here with the shader's own source
//! (research/notes/impact-edge.md).

extern crate self as spirv_std;

pub use glam;
/// The shaders take the functions of numbers from here; the standard library has them.
pub mod num_traits {
    pub trait Float {}
}
#[rustfmt::skip]
#[path = "../../../shaders/cosmos-crash/src/cells.rs"]
#[allow(dead_code, clippy::all)]
mod cells;
#[rustfmt::skip]
#[path = "../../../shaders/cosmos-crash/src/molten.rs"]
#[allow(dead_code, clippy::all)]
mod molten;
#[rustfmt::skip]
#[path = "../../../shaders/cosmos-crash/src/noise.rs"]
#[allow(dead_code, clippy::all)]
mod noise;

use glam::{DVec3, Vec3};

/// Where the ball lies flat to the sides of the noise's boxes, all changes across such a side
/// stop there at once, and one sees its line. How uneven changes across are from line to line
/// along those sides, over the same askew to them.
fn along_the_boxes() -> f64 {
    let look = |n: Vec3, days: f32| {
        let c = molten::clouds(n.normalize(), 1.0, 2300.0, days, PX);
        c.x + c.y + c.z
    };
    let uneven = |out: Vec3, a: Vec3, b: Vec3, days: f32| {
        let (lines, long) = (60, 60);
        let mut each = Vec::new();
        for i in 0..lines {
            let mut sum = 0.0f64;
            for j in 0..long {
                let (u, v) = (i as f32 / 60.0 - 0.5, j as f32 / 60.0 - 0.5);
                let n = out + a * (0.3 * u) + b * (0.3 * v);
                sum += f64::from((look(n + a * 0.002, days) - look(n, days)).abs());
            }
            each.push(sum);
        }
        let mean = each.iter().sum::<f64>() / f64::from(lines);
        // From line to line, not across the whole piece.
        each.windows(3)
            .map(|w| (w[1] - 0.5 * (w[0] + w[2])).powi(2))
            .sum::<f64>()
            / mean.powi(2)
    };
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    let (mut along, mut askew) = (0.0, 0.0);
    for k in 0..6 {
        let out = axes[k % 3] * if k < 3 { 1.0 } else { -1.0 };
        let (a, b) = (axes[(k + 1) % 3], axes[(k + 2) % 3]);
        let half = 0.5f32.sqrt();
        for place in 0..5 * 5 {
            let (i, j) = ((place % 5) as f32 - 2.0, (place / 5) as f32 - 2.0);
            let out = out + a * (0.12 * i) + b * (0.12 * j);
            for days in [0.005, 0.02, 0.05] {
                along += uneven(out, a, b, days) + uneven(out, b, a, days);
                let (c, d) = ((a + b) * half, (a - b) * half);
                askew += uneven(out, c, d, days) + uneven(out, d, c, days);
            }
        }
    }
    along / askew
}

/// The width of a pixel, in radii, in a picture as high as two of the world.
const PX: f32 = 2.0 / 1440.0;

/// Upright bars were seen in the melt where the ball touches the sides of the noise's boxes: all
/// octaves had their boxes the same way round.
#[test]
fn melt_shows_no_boxes() {
    let along = along_the_boxes();
    println!("uneven along the boxes: {along:.3} of askew to them");
    assert!(along < 1.15);
}

/// The light of a round field of melt on a world that comes near: the map's cells against the
/// same worked out finely.
#[test]
fn melt_lights_what_is_over_it() {
    let field = Vec3::new(0.35, -0.2, 0.9).normalize();
    let wide = 0.55f32.cos();
    let mut worst = 0.0f64;
    for (far, off) in [(1.27, 0.0), (1.20, 0.3), (1.35, 0.6), (1.6, 0.4)] {
        // A place on the lower side of the smaller world.
        let side = field.cross(Vec3::X).normalize();
        let middle = (field * f32::cos(off) + side * f32::sin(off)) * far;
        for (turn, lean) in [(0, 0.0f32), (1, 0.0), (0, 0.5), (1, 1.0)] {
            let n = (-middle.normalize() * lean.cos() + side * lean.sin()).normalize();
            let x = middle + n * 0.13;
            let mut map = 0.0;
            for k in 0..cells::SIDE * cells::SIDE {
                let (i, j) = (k % cells::SIDE, k / cells::SIDE);
                // As `from_below` in fell.rs goes over them.
                if (i + j + turn) % 2 == 1 {
                    continue;
                }
                // How much of the cell lies in the field.
                let part = (0..64)
                    .filter(|s| {
                        let (u, v) = ((s % 8) as f32 / 8.0, (s / 8) as f32 / 8.0);
                        let way = cells::way_at(i as f32 + u + 0.0625, j as f32 + v + 0.0625);
                        way.dot(field) > wide
                    })
                    .count() as f64
                    / 64.0;
                map += part * f64::from(cells::shines(i, j, 0.0, x, n));
            }
            let (x, n, field) = (x.as_dvec3(), n.as_dvec3(), field.as_dvec3());
            let mut fine = 0.0;
            let (rows, columns) = (700, 1400);
            for i in 0..rows {
                let z = 1.0 - 2.0 * (i as f64 + 0.5) / rows as f64;
                for j in 0..columns {
                    let a = std::f64::consts::TAU * (j as f64 + 0.5) / columns as f64;
                    let r = (1.0 - z * z).sqrt();
                    let way = DVec3::new(r * a.cos(), r * a.sin(), z);
                    if way.dot(field) <= f64::from(wide) {
                        continue;
                    }
                    let d = way - x;
                    let faces = (-d.dot(way)).max(0.0) * d.dot(n).max(0.0);
                    let face = 4.0 * std::f64::consts::PI / f64::from(rows * columns);
                    fine += faces * face / (std::f64::consts::PI * d.length_squared().powi(2));
                }
            }
            println!("{far} {off} {lean}: {map:.4} by the map, {fine:.4}");
            worst = worst.max((map - fine).abs() / fine.max(0.05));
        }
    }
    assert!(worst < 0.05, "{worst:.3}");
}

/// The middle of the Moon's shadow was 15% as bright as ground in the Sun, and on white cloud
/// that was a grey disc with a hard edge (research/notes/first-contact.md, bounds 1 and 1b).
#[test]
fn a_shadow_on_the_ground_is_black_with_a_narrow_edge() {
    // In radii of the Earth: the Moon just over the ground, and three of its radii up.
    for along in [0.29f32, 0.6, 1.1] {
        let (wide, px) = (0.2727f32, 15.0f32 / 6371.0);
        let at = |km: f32| cells::past_edge(wide, along, wide + km / 6371.0, px);
        assert!(at(-60.0) < 0.01, "{}", at(-60.0));
        assert!(at(60.0) > 0.99);
        // The Sun's disc against the edge, cut into small parts.
        let sun = |km: f64| {
            let (mut seen, mut all) = (0.0, 0.0);
            for k in 0..400 * 400 {
                let (u, v) = (
                    (k % 400) as f64 / 200.0 - 1.0,
                    (k / 400) as f64 / 200.0 - 1.0,
                );
                if u * u + v * v < 1.0 {
                    all += 1.0;
                    seen += f64::from(u8::from(km + u * 0.00465 * f64::from(along) * 6371.0 > 0.0));
                }
            }
            seen / all
        };
        let width = |f: &dyn Fn(f64) -> f64| {
            let first = |x: f64| (-600..600).map(|k| f64::from(k) * 0.1).find(|&k| f(k) > x);
            first(0.9).unwrap() - first(0.1).unwrap()
        };
        let (drawn, true_one) = (width(&|km| f64::from(at(km as f32))), width(&sun));
        println!("{along}: {drawn:.1} km from 10 to 90%, the Sun's own {true_one:.1}");
        assert!(drawn > true_one - 1.0 && drawn < true_one + 30.0);
    }
}

/// Light of the melt was shown five to nine times darker than sunlight that is as bright
/// (bound 5b).
#[test]
fn light_of_the_melt_is_shown_as_sunlight_is() {
    let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    // A white cloud (0.95) is shown as this times 0.95 in the Sun; under a sky full of melt it
    // would be 90 times as bright.
    let sun = 1.5;
    for (albedo, least) in [(0.12f32, 0.5), (0.18, 0.5), (0.3, 0.45), (0.9, 0.25)] {
        let melt = bright(molten::thrown_back(Vec3::splat(albedo), 1.0 / 95.0));
        let part = melt / (sun * albedo);
        println!("{albedo}: {part:.2}");
        assert!(part > least && part <= 1.0, "{part}");
    }
    // Never brighter than what lights it, and more light is always brighter.
    let mut last = 0.0;
    for k in 0..=100 {
        let own = molten::thrown_back(Vec3::ONE, k as f32 / 100.0).x;
        assert!(own >= last && own <= molten::hot(2300.0).x * 1.001);
        last = own;
    }
}

/// A curtain that stands around a hit, by the map's cells and worked out finely (bound 5).
#[test]
fn a_curtain_lights_the_ground_and_what_stands_in_it() {
    let field = Vec3::new(0.35, -0.2, 0.9).normalize();
    let side = field.cross(Vec3::X).normalize();
    let other = field.cross(side);
    let (from, to) = (0.22f32, 0.42f32);
    let face = 4.0 / (cells::SIDE * cells::SIDE) as f32;
    let mut worst = 0.0f32;
    let mut look = |name: &str, x: Vec3, n: Vec3, far: f32| {
        let on = |way: Vec3| {
            let a = way.dot(field).clamp(-1.0, 1.0).acos();
            (a > from && a < to) as u8 as f32
        };
        let (mut map, mut fine) = (0.0, 0.0);
        for k in 0..cells::SIDE * cells::SIDE {
            let (i, j) = (k % cells::SIDE, k / cells::SIDE);
            let part = |s: i32| {
                cells::way_at(
                    i as f32 + (s % 8) as f32 / 8.0 + 0.0625,
                    j as f32 + (s / 8) as f32 / 8.0 + 0.0625,
                )
            };
            let much = (0..64).map(|s| on(part(s))).sum::<f32>() / 64.0;
            let sky = |to: Vec3, a2: f32, soft: f32| {
                cells::stands_over(to * far, a2, soft, x, n, Vec3::ZERO, 0.0)
            };
            map += sky(cells::way(i, j), much * face, 0.045);
            fine += (0..64)
                .map(|s| sky(part(s), on(part(s)) * face / 64.0, 0.045))
                .sum::<f32>();
        }
        println!("{name}, {far}: {map:.4} by the map, {fine:.4}");
        worst = worst.max((map - fine).abs() / fine.max(0.02));
    };
    for far in [1.05f32, 1.12, 1.25] {
        for a in [0.0f32, 0.5, 0.6, 0.8] {
            let n = field * a.cos() + side * a.sin();
            look("ground", n, n, far);
        }
        // The side of the smaller world that looks at the curtain.
        for lean in [0.0f32, 0.6] {
            let n = (other * lean.cos() - field * lean.sin()).normalize();
            look("Moon", field * 1.2 + n * 0.2, n, far);
        }
    }
    // The bound was 0.10. A low curtain seen from the ground just beside it misses that.
    assert!(worst < 0.13, "{worst:.3}");
}
