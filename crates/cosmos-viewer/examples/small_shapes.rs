//! Makes the shapes of small worlds that the program carries (`assets/small-shapes.bin`) out
//! of DAMIT's shape models (docs/PLANET-MAPS.md).
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example small_shapes -- RAW OUT
//! ```
//!
//! `RAW` holds `damit/s/NUMBER/shape.obj` for each. It also says what belongs into the table
//! in `cosmos-reference/src/small.rs`: the three axes that fit best, and by how much the
//! longest is turned from the model's own.

#[allow(dead_code)]
#[path = "../src/harmonics.rs"]
mod harmonics;

use harmonics::{Shape, waves};
use std::path::Path;

/// Folder, name, and the diameter of a ball of its size in kilometres, from the papers that
/// go with the models.
const ALL: [(&str, &str, f64); 8] = [
    ("2", "Pallas", 513.0),
    ("3", "Juno", 254.0),
    ("10", "Hygiea", 434.0),
    ("16", "Psyche", 222.0),
    ("87", "Sylvia", 273.0),
    ("511", "Davida", 298.0),
    ("704", "Interamnia", 332.0),
    ("3200", "Phaethon", 5.1),
];
/// Finer than this the models only guess.
const DEGREE: usize = 12;

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

struct Model(Vec<[V3; 3]>);

impl Model {
    fn open(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (mut points, mut faces) = (vec![], vec![]);
        for line in text.lines() {
            let mut w = line.split_whitespace();
            match w.next() {
                Some("v") => {
                    let p: Vec<f64> = w.map(str::parse).collect::<Result<_, _>>()?;
                    points.push(<V3>::try_from(p.get(..3).ok_or("a point")?)?);
                }
                Some("f") => {
                    let k = w.map(|w| w.split('/').next().unwrap_or("").parse::<usize>());
                    let k: Vec<usize> = k.collect::<Result<_, _>>()?;
                    let at = |i: usize| points.get(k[i].wrapping_sub(1)).copied();
                    if k.len() != 3 {
                        return Err("a face with other than three corners".into());
                    }
                    let one = [0, 1, 2].map(at);
                    faces.push([
                        one[0].ok_or("a corner")?,
                        one[1].ok_or("a corner")?,
                        one[2].ok_or("a corner")?,
                    ]);
                }
                _ => {}
            }
        }
        Ok(Self(faces))
    }

    /// How far its ground is from its middle in the direction `v`: the farthest, if it lies
    /// over itself.
    fn far(&self, v: V3) -> f64 {
        let mut most = 0.0f64;
        for [a, b, c] in &self.0 {
            let (e, f) = (
                std::array::from_fn(|i| b[i] - a[i]),
                std::array::from_fn(|i| c[i] - a[i]),
            );
            let n = cross(e, f);
            let down = dot(v, n);
            if down.abs() < 1e-12 {
                continue;
            }
            let t = dot(*a, n) / down;
            let p: V3 = std::array::from_fn(|i| v[i] * t - a[i]);
            let long = dot(n, n);
            let (s, u) = (dot(cross(p, f), n) / long, dot(cross(e, p), n) / long);
            if t > 0.0 && s >= -1e-9 && u >= -1e-9 && s + u <= 1.0 + 1e-9 {
                most = most.max(t);
            }
        }
        most
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(raw), Some(out)) = (args.next(), args.next()) else {
        return Err("small_shapes RAW OUT".into());
    };
    let mut shapes = vec![];
    for (folder, name, wide) in ALL {
        let model = Model::open(
            &Path::new(&raw)
                .join("damit/s")
                .join(folder)
                .join("shape.obj"),
        )?;
        const MANY: usize = 12_000;
        let ways: Vec<V3> = (0..MANY)
            .map(|k| {
                let z = 1.0 - (2 * k + 1) as f64 / MANY as f64;
                let (s, c) = (k as f64 * 2.399_963_229_7).sin_cos();
                let r = (1.0 - z * z).sqrt();
                [r * c, r * s, z]
            })
            .collect();
        let far: Vec<f64> = ways.iter().map(|v| model.far(*v)).collect();
        if far.iter().any(|r| *r <= 0.0) {
            return Err(format!("{name}: a hole").into());
        }
        let ball = (far.iter().map(|r| r.powi(3)).sum::<f64>() / MANY as f64).cbrt();
        let far: Vec<f64> = far.iter().map(|r| r / ball).collect();
        // An ellipsoid about the pole: 1/r2 = a x2 + b y2 + c z2 + d x y, by least squares.
        let mut m = [[0.0f64; 5]; 4];
        for (v, r) in ways.iter().zip(&far) {
            let row = [
                v[0] * v[0],
                v[1] * v[1],
                v[2] * v[2],
                v[0] * v[1],
                r.powi(-2),
            ];
            for i in 0..4 {
                (0..5).for_each(|j| m[i][j] += row[i] * row[j]);
            }
        }
        for i in 0..4 {
            for j in 0..4 {
                if i != j {
                    let by = m[j][i] / m[i][i];
                    (0..5).for_each(|k| m[j][k] -= by * m[i][k]);
                }
            }
        }
        let [a, b, c, d]: [f64; 4] = std::array::from_fn(|i| m[i][4] / m[i][i]);
        // The longest axis along the equator is where that is least.
        let turn = 0.5 * d.atan2(a - b) + std::f64::consts::FRAC_PI_2;
        let (s, co) = turn.sin_cos();
        let along = a * co * co + b * s * s + d * s * co;
        let beside = a * s * s + b * co * co - d * s * co;
        let axes = [along, beside, c].map(|q| q.powf(-0.5));
        let by = axes.iter().product::<f64>().cbrt();
        let axes = axes.map(|x| x / by);
        // From here on along its own axes.
        let mut parts = vec![0.0f64; harmonics::count(DEGREE)];
        let (mut least, mut most) = (0.0f64, 0.0f64);
        for (v, r) in ways.iter().zip(&far) {
            let own = [v[0] * co + v[1] * s, v[1] * co - v[0] * s, v[2]];
            let q = (0..3).map(|i| (own[i] / axes[i]).powi(2)).sum::<f64>();
            let over = r * q.sqrt() - 1.0;
            (least, most) = (least.min(over), most.max(over));
            let w = waves(own, DEGREE);
            parts
                .iter_mut()
                .zip(w)
                .for_each(|(p, w)| *p += w * over / MANY as f64);
        }
        println!(
            "{name}: axes {:?} km, turned by {:.1} degrees, ground from {least:.3} to {most:.3} over them",
            axes.map(|a| (a * wide * 0.5 * 10.0).round() / 10.0),
            turn.to_degrees(),
        );
        shapes.push(Shape {
            name: name.into(),
            parts: parts.iter().map(|p| *p as f32).collect(),
        });
    }
    let bytes = harmonics::write(&shapes);
    println!("{out}: {} bytes", bytes.len());
    std::fs::write(out, bytes)?;
    Ok(())
}
