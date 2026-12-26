//! Saturn's clouds from Cassini's own pictures (ADR-064): each is laid on the
//! planet by where the spacecraft was and looked, its light is taken out, and all
//! are put together, with the winds between them taken into account.
//!
//! Which pictures, and how each of them lies, is in `saturn-pictures.txt`. It was
//! worked out once, from NASA's SPICE files and then from the clouds themselves
//! (research/notes/saturn-planet.md).

use super::rows::rows;
use sha2::{Digest, Sha256};
use std::f64::consts::PI;
use std::path::Path;

type Any = Box<dyn std::error::Error>;

/// Radii at the equator and at the poles, as the angles in the table were made with.
const WIDE: f64 = 60_268.0;
const HIGH: f64 = 54_364.0;
/// The ring, with some room: light that came through it says nothing of clouds.
const RING: [f64; 2] = [66_500.0, 142_000.0];
/// A moon that stood in front of the planet and three shadows of moons: latitude,
/// longitude and how far about them nothing counts, in degrees.
const MOONS: [[f64; 3]; 4] = [
    [-16.4, 302.6, 1.6],
    [28.5, 265.4, 1.1],
    [15.3, 100.8, 0.9],
    [14.4, 197.1, 0.9],
];
/// Rows for a degree of the mosaic.
pub const EACH: usize = 20;
const ROWS: usize = 180 * EACH;
const LONG: usize = 360 * EACH;

const LIST: &str = include_str!("saturn-pictures.txt");

/// Barkstrom's exponents at 16 and 64 degrees between Sun and eye, for red (650 nm),
/// green (570) and blue (450), from these pictures.
const LAW: [[f64; 2]; 3] = [[1.597, 1.441], [1.547, 1.385], [1.360, 1.232]];

/// A picture and how it lies.
#[derive(Clone)]
struct Shot {
    set: String,
    path: String,
    sum: String,
    colour: usize,
    size: usize,
    hour: f64,
    eye: [f64; 3],
    sun: [f64; 3],
    turn: [[f64; 3]; 3],
    aside: [f64; 2],
}

/// From 0 to 1 as `x` does, without a corner.
fn soft(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn list() -> Result<Vec<Shot>, Any> {
    let lines = LIST
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty());
    lines
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() != 23 {
                return Err(format!("not a picture: {l}").into());
            }
            let n: Vec<f64> = w[5..].iter().map(|x| x.parse()).collect::<Result<_, _>>()?;
            Ok(Shot {
                set: w[0].into(),
                path: w[1].into(),
                sum: w[2].into(),
                colour: ["RED", "GRN", "BL1"]
                    .iter()
                    .position(|c| *c == w[3])
                    .ok_or("a filter that is not foreseen")?,
                size: w[4].parse()?,
                hour: n[0],
                eye: [n[1], n[2], n[3]],
                sun: [n[4], n[5], n[6]],
                turn: [
                    [n[7], n[8], n[9]],
                    [n[10], n[11], n[12]],
                    [n[13], n[14], n[15]],
                ],
                aside: [n[16], n[17]],
            })
        })
        .collect()
}

/// What a picture shows of a place.
struct Seen {
    /// Column and row.
    at: [f64; 2],
    mu: f64,
    mu0: f64,
    /// How far beside the ring and its shadow, in kilometres as one looks at it; below
    /// zero is behind or under it.
    open: f64,
}

impl Shot {
    /// The light of each pixel, 1 for a white wall that faces the Sun.
    fn read(&self, raw: &Path) -> Result<Vec<f32>, Any> {
        let path = raw.join("saturn-cassini").join(&self.path);
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sum: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if sum != self.sum {
            return Err(format!("{} is another file: SHA-256 {sum}", path.display()).into());
        }
        let head = std::str::from_utf8(bytes.get(..40).ok_or("no header")?)?;
        let long = head.strip_prefix("LBLSIZE=").ok_or("not a VICAR file")?;
        let long: usize = long.split_whitespace().next().unwrap_or("").parse()?;
        let n = self.size;
        let data = bytes.get(long..long + n * n * 4).ok_or("cut off")?;
        let one = |b: &[u8; 4]| f32::from_le_bytes(*b);
        // What is missing has numbers beyond any light.
        let clean = |v: f32| if v.abs() < 5.0 { v } else { 0.0 };
        let was: Vec<f32> = data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| clean(one(b)))
            .collect();
        // Single pixels that a particle hit, or that are missing.
        let mut out = was.clone();
        rows(&mut out, n, |y, row| {
            if y < 2 || y + 2 >= n {
                return;
            }
            for x in 2..n - 2 {
                let mut near = [0.0f32; 25];
                for (k, v) in near.iter_mut().enumerate() {
                    *v = was[(y + k / 5 - 2) * n + x + k % 5 - 2];
                }
                let (_, m, _) = near.select_nth_unstable_by(12, f32::total_cmp);
                if (row[x] - *m).abs() > 0.12 * m.abs() + 0.01 {
                    row[x] = *m;
                }
            }
        });
        Ok(out)
    }

    /// The angle between Sun and eye at the planet, in degrees.
    fn phase(&self) -> f64 {
        let e = self.eye;
        (dot(e, self.sun) / dot(e, e).sqrt()).acos().to_degrees()
    }

    fn seen(&self, lat: f64, lon: f64) -> Option<Seen> {
        let n = [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()];
        let by = ((n[0] * n[0] + n[1] * n[1]) * WIDE * WIDE + n[2] * n[2] * HIGH * HIGH).sqrt();
        let p = [
            n[0] * WIDE * WIDE / by,
            n[1] * WIDE * WIDE / by,
            n[2] * HIGH * HIGH / by,
        ];
        let e = self.eye;
        let v = [e[0] - p[0], e[1] - p[1], e[2] - p[2]];
        let far = dot(v, v).sqrt();
        let (mu, mu0) = (dot(n, v) / far, dot(n, self.sun));
        if mu < 0.12 || mu0 < 0.03 {
            return None;
        }
        let q = self.turn.map(|t| -dot(t, v));
        // The lens of the wide camera, and its slight bend; pixels of 12 thousandths
        // of a millimetre.
        let (x, y) = (q[0] / q[2] * 200.7761, q[1] / q[2] * 200.7761);
        let k = 1.0 + 60.89e-6 * (x * x + y * y);
        let by = (1024 / self.size) as f64;
        let on = |u: f64| (512.0 - u * k / 0.012) / by - 0.5;
        // Through the ring's plane on the way to the eye, and on the way from the Sun.
        let mut open = f64::INFINITY;
        for (to, most) in [(v, 1.0), (self.sun, f64::INFINITY)] {
            let t = -p[2] / to[2];
            if t > 0.0 && t < most {
                let r = (p[0] + to[0] * t).hypot(p[1] + to[1] * t);
                // Seen almost from the side, even a wide way over the ring is little.
                let flat = to[2].abs() / dot(to, to).sqrt();
                open = open.min((r - RING[1]).max(RING[0] - r) * flat);
            }
        }
        Some(Seen {
            at: [on(x) + self.aside[0], on(y) + self.aside[1]],
            mu,
            mu0,
            open,
        })
    }

    /// Between sixteen pixels (Catmull and Rom), and how far inside the frame.
    fn look(&self, data: &[f32], at: [f64; 2]) -> Option<(f64, f64)> {
        let n = self.size as f64;
        let inside = at[0].min(at[1]).min(n - 1.0 - at[0]).min(n - 1.0 - at[1]);
        if inside < 3.0 {
            return None;
        }
        let of = |f: f64| {
            [
                f * (-0.5 + f * (1.0 - 0.5 * f)),
                1.0 + f * f * (-2.5 + 1.5 * f),
                f * (0.5 + f * (2.0 - 1.5 * f)),
                f * f * (-0.5 + 0.5 * f),
            ]
        };
        let (x, y) = (at[0].floor(), at[1].floor());
        let (wx, wy) = (of(at[0] - x), of(at[1] - y));
        let (x, y) = (x as usize - 1, y as usize - 1);
        let mut sum = 0.0;
        for (j, wy) in wy.iter().enumerate() {
            let row = &data[(y + j) * self.size + x..][..4];
            sum += wy * row.iter().zip(wx).map(|(a, w)| *a as f64 * w).sum::<f64>();
        }
        Some((sum, inside * (1024 / self.size) as f64))
    }

    /// How bright ground of the brightness 1 is.
    fn law(&self, mu: f64, mu0: f64) -> f64 {
        let [a, b] = LAW[self.colour];
        let t = ((self.phase() - 16.0) / 48.0).clamp(0.0, 1.0);
        (2.0 * mu * mu0 / (mu + mu0)).powf(a + (b - a) * t) / mu
    }

    /// The logarithm of the brightness of the ground, and how good it is there.
    fn ground(&self, data: &[f32], lat: f64, lon: f64) -> Option<(f64, f64)> {
        let s = self.seen(lat, lon)?;
        let (v, inside) = self.look(data, s.at)?;
        if s.open < 0.0 || v < 0.002 {
            return None;
        }
        let good = soft((inside - 3.0) / 40.0)
            * soft(s.open / 300.0)
            * soft((s.mu - 0.16) / 0.25)
            * soft((s.mu0 - 0.05) / 0.25)
            * (s.mu * s.mu0).powf(1.2);
        (good > 0.0).then(|| ((v / self.law(s.mu, s.mu0)).ln(), good))
    }
}

/// Saturn's winds in degrees of longitude an hour to the east, every 1.5 degrees from
/// 69 south to 73.5 north, measured in the same pictures from one hour to the next.
/// Beyond, the poles turn as the planet does.
const WINDS: [f32; 96] = [
    -0.159, -0.156, -0.144, 0.060, 0.304, 0.687, 0.723, 0.509, 0.275, 0.156, 0.125, 0.254, 0.424,
    0.593, 0.629, 0.383, 0.154, 0.036, -0.007, -0.011, 0.040, 0.139, 0.226, 0.288, 0.350, 0.349,
    0.304, 0.350, 0.425, 0.500, 0.577, 0.685, 0.823, 0.910, 0.983, 1.081, 1.211, 1.313, 1.363,
    1.403, 1.403, 1.380, 1.403, 1.403, 1.385, 1.367, 1.349, 1.331, 1.313, 1.294, 1.288, 1.400,
    1.421, 1.386, 1.318, 1.260, 1.205, 1.111, 1.010, 0.924, 0.838, 0.766, 0.694, 0.602, 0.517,
    0.449, 0.399, 0.362, 0.327, 0.289, 0.206, 0.071, -0.011, -0.018, 0.035, 0.143, 0.326, 0.541,
    0.534, 0.332, 0.194, 0.078, 0.005, 0.001, 0.080, 0.238, 0.378, 0.431, 0.417, 0.419, 0.383,
    0.088, -0.193, -0.353, -0.407, -0.413,
];

fn wind(lat: f64) -> f64 {
    let x = (lat + 69.0) / 1.5;
    let last = (WINDS.len() - 1) as f64;
    // Ten degrees until there is none.
    let gone = 1.0 - ((-x).max(x - last) * 0.15).clamp(0.0, 1.0);
    let x = x.clamp(0.0, last);
    let k = (x as usize).min(WINDS.len() - 2);
    let (a, b) = (WINDS[k] as f64, WINDS[k + 1] as f64);
    (a + (b - a) * (x - k as f64)) * gone
}

/// `x` smeared three times over `2 r + 1` numbers: nearly a bell.
fn smear(x: &mut [f64], r: usize) {
    let n = x.len();
    let mut sums = vec![0.0; n + 1];
    for _ in 0..3 {
        for k in 0..n {
            sums[k + 1] = sums[k] + x[k];
        }
        for (k, v) in x.iter_mut().enumerate() {
            *v = sums[(k + r + 1).min(n)] - sums[k.saturating_sub(r)];
        }
    }
}

/// Take a straight line, fitted about each place, out of a row of brightnesses: what
/// is wider than some 12 degrees is light and not clouds. `good`: 0 where nothing is.
/// At the end of a piece that line is a guess: what is there counts for less.
fn level(row: &mut [f64], good: &mut [f64]) {
    let r = 12 * EACH;
    let n = row.len();
    let of = |f: &dyn Fn(usize) -> f64| {
        let mut x: Vec<f64> = (0..n).map(f).collect();
        smear(&mut x, r);
        x
    };
    let at = |k: usize| k as f64 / r as f64;
    let w = of(&|k| good[k]);
    let wx = of(&|k| good[k] * at(k));
    let wxx = of(&|k| good[k] * at(k) * at(k));
    let wy = of(&|k| good[k] * row[k]);
    let wxy = of(&|k| good[k] * at(k) * row[k]);
    let most = w.iter().copied().fold(0.0, f64::max);
    for k in 0..n {
        if good[k] <= 0.0 {
            row[k] = 0.0;
            continue;
        }
        good[k] *= soft((w[k] / most - 0.3) / 0.4);
        let (mx, my) = (wx[k] / w[k], wy[k] / w[k]);
        let (vx, vxy) = (wxx[k] / w[k] - mx * mx, wxy[k] / w[k] - mx * my);
        // No line where there is next to nothing to lay it through.
        row[k] -= my + vxy / (vx + 0.02) * (at(k) - mx);
    }
}

/// All pictures of `set` in one colour, put together.
fn strip(raw: &Path, shots: &[Shot], colour: usize, hour: f64) -> Result<Strip, Any> {
    let mut sum = vec![[0.0f32; 2]; ROWS * LONG];
    // For each row: how much brighter the next one is, and how sure that is.
    let mut steps = vec![[0.0f64; 2]; ROWS];
    for s in shots.iter().filter(|s| s.colour == colour) {
        let data = s.read(raw)?;
        // Columns are counted from the far side, so that a picture is in one piece.
        let first = s.eye[1].atan2(s.eye[0]) - PI;
        let begin = (first.rem_euclid(2.0 * PI) / (2.0 * PI) * LONG as f64) as usize;
        let mut means = vec![[0.0f64; 2]; ROWS];
        let both = sum.chunks_mut(LONG).zip(&mut means);
        let mut both: Vec<_> = both.collect();
        rows(&mut both, 1, |y, one| {
            let (sum, mean) = &mut one[0];
            let lat = 90.0 - (y as f64 + 0.5) / EACH as f64;
            if lat.abs() > 82.0 {
                return;
            }
            let blown = wind(lat).to_radians() * (s.hour - hour);
            let (mut row, mut good) = (vec![0.0; LONG], vec![0.0; LONG]);
            let mut any = 0;
            for k in 0..LONG {
                let lon = ((begin + k) as f64 + 0.5) / LONG as f64 * 2.0 * PI + blown;
                if let Some((v, g)) = s.ground(&data, lat.to_radians(), lon) {
                    (row[k], good[k]) = (v, g);
                    any += 1;
                }
            }
            // A short piece says nothing of what is wide, and rows must not differ
            // because one is just long enough.
            let long = soft((any as f64 / EACH as f64 - 40.0) / 25.0);
            if long <= 0.0 {
                return;
            }
            // The ring from its edge lies along the equator as a line.
            let long = long * soft((lat.abs() - 0.1) / 0.5);
            good.iter_mut().for_each(|g| *g *= long);
            // The middle of the picture tells how bright the latitude is.
            let g: f64 = good.iter().map(|g| g * g).sum();
            let v: f64 = row.iter().zip(&good).map(|(v, g)| v * g * g).sum();
            **mean = [v / g, g / any as f64];
            level(&mut row, &mut good);
            for k in 0..LONG {
                let to = &mut sum[(begin + k) % LONG];
                to[0] += (row[k] * good[k]) as f32;
                to[1] += good[k] as f32;
            }
        });
        for y in 0..ROWS - 1 {
            let ([a, ga], [b, gb]) = (means[y], means[y + 1]);
            if ga > 0.0 && gb > 0.0 {
                let g = ga.min(gb);
                steps[y][0] += (b - a) * g;
                steps[y][1] += g;
            }
        }
    }
    let mut bands = vec![0.0; ROWS];
    for y in 0..ROWS - 1 {
        let [s, g] = steps[y];
        bands[y + 1] = bands[y] + if g > 0.0 { s / g } else { 0.0 };
    }
    for [v, g] in &mut sum {
        *v = if *g > 1e-4 { *v / *g } else { 0.0 };
    }
    Ok(Strip { sum, bands })
}

/// The planet between the poles.
#[derive(Default)]
struct Strip {
    /// The clouds and how good they are, row by row from the north, and in each to the
    /// east from longitude 0.
    sum: Vec<[f32; 2]>,
    bands: Vec<f64>,
}

/// The planet between the poles: April 2008, and April 2010 for what the ring's shadow
/// hid then and for a gap in the south. One colour.
fn between(raw: &Path, all: &[Shot], colour: usize) -> Result<Strip, Any> {
    let of = |set: &str| -> Result<Strip, Any> {
        let some: Vec<Shot> = all.iter().filter(|s| s.set == set).cloned().collect();
        strip(raw, &some, colour, middle(&some))
    };
    let (mut first, second) = (of("2008")?, of("2010")?);
    for (a, b) in first.sum.iter_mut().zip(&second.sum) {
        // The second only where the first is poor.
        let t = 1.0 - (a[1] / 0.12).min(1.0);
        let w = b[1] * t * t;
        let all = a[1] + w;
        if all > 1e-3 {
            *a = [(a[0] * a[1] + b[0] * w) / all, all];
        }
    }
    let (a, b) = (&first.bands, &second.bands);
    let mut bands = vec![0.0; ROWS];
    for y in 1..ROWS {
        let (s, t) = (a[y] - a[y - 1], b[y] - b[y - 1]);
        // Along the equator goes the edge of the ring's thin shadow: no bands from there.
        let near = (90.0 - y as f64 / EACH as f64).abs() < 3.0;
        bands[y] = bands[y - 1]
            + if near {
                0.0
            } else if s != 0.0 {
                s
            } else {
                t
            };
    }
    for [lat, lon, far] in MOONS {
        for y in
            ((90.0 - lat - far) * EACH as f64) as usize..((90.0 - lat + far) * EACH as f64) as usize
        {
            for x in ((lon - far) * EACH as f64) as usize..((lon + far) * EACH as f64) as usize {
                let at = |k: usize| k as f64 / EACH as f64;
                let away = (90.0 - at(y) - lat).hypot(at(x) - lon) / far;
                first.sum[y * LONG + x][1] *= soft((away - 0.6) / 0.4) as f32;
            }
        }
    }
    // Where no picture was good, what is at the same latitude elsewhere.
    rows(&mut first.sum, LONG, |_, row| {
        let was = row.to_vec();
        fill(&was, row, LONG);
    });
    first.bands = bands;
    Ok(first)
}

fn middle(shots: &[Shot]) -> f64 {
    shots.iter().map(|s| s.hour).sum::<f64>() / shots.len() as f64
}

/// Fill what is poor in a ring of `n` places from others of the same ring.
fn fill(was: &[[f32; 2]], out: &mut [[f32; 2]], n: usize) {
    const POOR: f32 = 0.05;
    for (k, to) in out.iter_mut().enumerate() {
        let lack = 1.0 - (was[k][1] / POOR).min(1.0);
        if lack <= 0.0 {
            continue;
        }
        // The first of seven other places that is good, going over to the next where
        // that one gets poor. A mean of them would have hardly any clouds.
        let (mut sum, mut good, mut rest) = (0.0, 0.0, 1.0);
        for j in 1..8 {
            let [v, g] = was[(k + j * n / 8 + j * n / 50) % n];
            let w = rest * soft((g / POOR - 1.0) as f64) as f32;
            sum += v * w;
            good += g * w;
            rest -= w;
        }
        if rest < 0.99 {
            let lack = soft(lack as f64) as f32;
            to[0] += (sum / (1.0 - rest) - to[0]) * lack;
            to[1] += (good / (1.0 - rest) - to[1]) * lack;
        }
    }
}

/// Take the camera's noise out: in each of a few sizes, a place keeps as much as
/// stands above the noise about it (Wiener's rule on wavelets). `wide` by `high`
/// places, how many of them along a row are as long as one across, and whether a row
/// closes to a ring.
fn calm(
    data: &mut [[f32; 2]],
    wide: usize,
    high: usize,
    long: impl Fn(usize) -> usize + Sync,
    ring: bool,
) {
    let place = |x: isize| match ring {
        true => x.rem_euclid(wide as isize) as usize,
        false => x.clamp(0, wide as isize - 1) as usize,
    };
    let across = |from: &[f32], step: usize, weights: &[f32]| -> Vec<f32> {
        let half = (weights.len() / 2) as isize;
        let mut mid = vec![0.0f32; from.len()];
        rows(&mut mid, wide, |y, row| {
            let from = &from[y * wide..][..wide];
            let step = (step * long(y)) as isize;
            for (x, to) in row.iter_mut().enumerate() {
                for (k, w) in weights.iter().enumerate() {
                    *to += w * from[place(x as isize + (k as isize - half) * step)];
                }
            }
        });
        let mut out = vec![0.0f32; from.len()];
        rows(&mut out, wide, |y, row| {
            for (k, w) in weights.iter().enumerate() {
                let y = y as isize + (k as isize - half) * step as isize;
                let from = &mid[y.clamp(0, high as isize - 1) as usize * wide..][..wide];
                row.iter_mut().zip(from).for_each(|(a, b)| *a += w * b);
            }
        });
        out
    };
    const SPLINE: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    let mut left: Vec<f32> = data.iter().map(|d| d[0]).collect();
    let mut out = vec![0.0f32; left.len()];
    for size in 0..4 {
        let step = 1 << size;
        let soft = across(&left, step, &SPLINE);
        let fine: Vec<f32> = left.iter().zip(&soft).map(|(a, b)| a - b).collect();
        // How much there is about each place, times how good it is there: noise alone
        // gives about the same everywhere, so the calmest tenth tells how much it is.
        let much: Vec<f32> = fine.iter().map(|v| v * v).collect();
        let much = across(&much, 2 * step, &[0.2; 5]);
        let mut some: Vec<f32> = (0..much.len())
            .step_by(97)
            .filter(|k| data[*k][1] > 0.02)
            .map(|k| much[k] * data[k][1])
            .collect();
        some.sort_by(f32::total_cmp);
        let noise = some[some.len() / 8] * 2.2;
        for (k, to) in out.iter_mut().enumerate() {
            let all = much[k];
            let keep = 1.0 - (noise / data[k][1].max(0.005)) / all.max(1e-12);
            *to += fine[k] * keep.max(0.0);
        }
        left = soft;
    }
    for ((d, a), b) in data.iter_mut().zip(out).zip(left) {
        d[0] = a + b;
    }
}

// ------------------------------------------------------------------ the poles

/// A pole from above, on a plane: distance is the angle from the pole.
struct Cap {
    data: Vec<[f32; 2]>,
}

const CAP: usize = 1600;
/// Degrees of a place on that plane.
const FINE: f64 = 0.04;

impl Cap {
    /// From the red pictures of these sets, the later ones where the ones before have
    /// nothing. `still`: the clouds stay where they are, as the hexagon does.
    fn new(raw: &Path, all: &[Shot], north: bool, sets: &[&str]) -> Result<Self, Any> {
        let mut data = vec![[0.0f32; 2]; CAP * CAP];
        for set in sets {
            let some: Vec<&Shot> = all.iter().filter(|s| s.set == *set).collect();
            let hour = some.iter().map(|s| s.hour).sum::<f64>() / some.len() as f64;
            let mut sum = vec![[0.0f32; 2]; CAP * CAP];
            for s in some {
                let picture = s.read(raw)?;
                let mut one = vec![[0.0f32; 2]; CAP * CAP];
                rows(&mut one, CAP, |y, row| {
                    for (x, to) in row.iter_mut().enumerate() {
                        let (lat, lon) = Self::place(north, x as f64 + 0.5, y as f64 + 0.5);
                        let blown = if north { 0.0 } else { wind(lat.to_degrees()) };
                        let lon = lon + blown.to_radians() * (s.hour - hour);
                        if let Some((v, g)) = s.ground(&picture, lat, lon) {
                            *to = [v as f32, g as f32];
                        }
                    }
                });
                even(&mut one);
                for (a, b) in sum.iter_mut().zip(&one) {
                    *a = [a[0] + b[0] * b[1], a[1] + b[1]];
                }
            }
            for (a, b) in data.iter_mut().zip(&sum) {
                let t = 1.0 - (a[1] / 0.03).min(1.0);
                let w = b[1] * t * t;
                if a[1] + w > 1e-4 {
                    let v = b[0] / b[1].max(1e-6);
                    *a = [(a[0] * a[1] + v * w) / (a[1] + w), a[1] + w];
                }
            }
        }
        let mut cap = Self { data };
        cap.fill();
        calm(&mut cap.data, CAP, CAP, |_| 1, false);
        Ok(cap)
    }

    fn place(north: bool, x: f64, y: f64) -> (f64, f64) {
        let (x, y) = (x - 0.5 * CAP as f64, y - 0.5 * CAP as f64);
        let lat = (90.0 - x.hypot(y) * FINE).to_radians();
        match north {
            true => (lat, y.atan2(x)),
            false => (-lat, -y.atan2(x)),
        }
    }

    fn at(&self, x: f64, y: f64) -> [f32; 2] {
        let most = CAP as f64 - 1.001;
        let (x, y) = ((x - 0.5).clamp(0.0, most), (y - 0.5).clamp(0.0, most));
        let (fx, fy) = (x.fract() as f32, y.fract() as f32);
        let k = y as usize * CAP + x as usize;
        std::array::from_fn(|v| {
            let g = |k: usize| self.data[k][v];
            let up = g(k) * (1.0 - fx) + g(k + 1) * fx;
            let low = g(k + CAP) * (1.0 - fx) + g(k + CAP + 1) * fx;
            up * (1.0 - fy) + low * fy
        })
    }

    /// The same distance from the pole and `turn` round it from the direction `(x, y)`.
    fn round(&self, far: f64, turn: f64) -> [f32; 2] {
        let half = 0.5 * CAP as f64;
        self.at(half + far * turn.cos(), half + far * turn.sin())
    }

    /// Rings round the pole filled as rows are.
    fn fill(&mut self) {
        let from = Self {
            data: self.data.clone(),
        };
        const N: usize = 720;
        rows(&mut self.data, CAP, |y, row| {
            for (x, to) in row.iter_mut().enumerate() {
                if to[1] >= 0.05 {
                    continue;
                }
                let half = 0.5 * CAP as f64;
                let (dx, dy) = (x as f64 + 0.5 - half, y as f64 + 0.5 - half);
                let (far, turn) = (dx.hypot(dy), dy.atan2(dx));
                if far > half {
                    continue;
                }
                let ring: Vec<[f32; 2]> = (0..N)
                    .map(|k| from.round(far, turn + k as f64 / N as f64 * 2.0 * PI))
                    .collect();
                let mut one = [*to];
                fill(&ring, &mut one, N);
                *to = one[0];
            }
        });
    }
}

/// Take out of a picture on the plane what is wider than some four degrees.
fn even(one: &mut [[f32; 2]]) {
    const WIDE: usize = 40;
    let blur = |x: Vec<f32>| -> Vec<f32> {
        let turn = |x: &[f32]| -> Vec<f32> {
            let mut out = vec![0.0f32; x.len()];
            rows(&mut out, CAP, |y, row| {
                let mut line: Vec<f64> = (0..CAP).map(|k| x[k * CAP + y] as f64).collect();
                smear(&mut line, WIDE);
                row.iter_mut().zip(line).for_each(|(a, b)| *a = b as f32);
            });
            out
        };
        // Smears along columns and lays them down as rows: twice is both ways.
        turn(&turn(&x))
    };
    let some = |g: f32| if g > 0.0 { 1.0 } else { 0.0 };
    let all = blur(one.iter().map(|o| some(o[1])).collect());
    let sum = blur(one.iter().map(|o| o[0] * some(o[1])).collect());
    for (k, o) in one.iter_mut().enumerate() {
        o[0] = if o[1] > 0.0 {
            o[0] - sum[k] / all[k].max(1e-3)
        } else {
            0.0
        };
    }
}

// ------------------------------------------------------------------ all of it

/// Saturn's clouds and fine bands, as logarithms of how much brighter a place is than
/// about its latitude, in red and in blue. Green is 0.55 of the one and 0.45 of the
/// other.
pub struct Clouds {
    strip: [Strip; 2],
    /// North and south.
    caps: [Cap; 2],
    /// The rings of the caps, smeared, by their distance from the pole.
    rings: [Vec<f32>; 2],
}

/// Bands wider than this many degrees come from Hubble, the finer ones from here.
pub const SPLIT: f64 = 0.6;

/// `x` smeared to a bell of about `wide` places, with the ends going on as they are.
pub fn bell(x: &[f64], wide: f64) -> Vec<f64> {
    let far = (3.0 * wide) as isize;
    let last = x.len() as isize - 1;
    let of = |k: isize| {
        let (mut sum, mut all) = (0.0, 0.0);
        for j in -far..=far {
            let w = (-0.5 * (j as f64 / wide).powi(2)).exp();
            sum += w * x[(k + j).clamp(0, last) as usize];
            all += w;
        }
        sum / all
    };
    (0..=last).map(of).collect()
}

impl Clouds {
    pub fn new(raw: &Path) -> Result<Self, Any> {
        let all = list()?;
        println!("  {} pictures of Cassini's", all.len());
        let mut red = between(raw, &all, 0)?;
        let green = between(raw, &all, 1)?;
        // Red and green show the same clouds, green 0.7 to 0.9 as strongly: together
        // they have less noise.
        for (a, b) in red.sum.iter_mut().zip(&green.sum) {
            let g = a[1].min(b[1]);
            a[0] = 0.55 * a[0] + 0.45 * 1.25 * b[0];
            a[1] = g;
        }
        drop(green.sum);
        for (a, b) in red.bands.iter_mut().zip(&green.bands) {
            *a = 0.55 * *a + 0.45 * b;
        }
        let mut both = [red, between(raw, &all, 2)?];
        for s in &mut both {
            let long = |y: usize| {
                let lat = (90.0 - (y as f64 + 0.5) / EACH as f64).to_radians();
                (1.0 / lat.cos().max(0.12)).round() as usize
            };
            calm(&mut s.sum, LONG, ROWS, long, true);
            let wide = bell(&s.bands, SPLIT * EACH as f64);
            s.bands.iter_mut().zip(wide).for_each(|(a, b)| *a -= b);
        }
        let caps = [
            Cap::new(raw, &all, true, &["north"])?,
            Cap::new(raw, &all, false, &["south", "august"])?,
        ];
        let rings = [0, 1].map(|k: usize| {
            let ring = |r: usize| {
                let n = 360;
                let of =
                    |j| caps[k].round(r as f64 + 0.5, j as f64 / n as f64 * 2.0 * PI)[0] as f64;
                (0..n).map(of).sum::<f64>() / n as f64
            };
            let ring: Vec<f64> = (0..CAP / 2).map(ring).collect();
            bell(&ring, SPLIT / FINE)
                .into_iter()
                .map(|v| v as f32)
                .collect()
        });
        Ok(Self {
            strip: both,
            caps,
            rings,
        })
    }

    /// At a latitude and longitude in radians.
    pub fn look(&self, lat: f64, lon: f64) -> [f32; 2] {
        let ease = |a: f64, b: f64, x: f64| soft((x - a) / (b - a)) as f32;
        let deg = lat.to_degrees();
        let north = deg > 0.0;
        let k = usize::from(!north);
        let far = (90.0 - deg.abs()) / FINE;
        let turn = if north { lon } else { -lon };
        // The pictures of the poles, also farther out where they are good.
        let mut polar = if north {
            ease(74.0, 77.0, deg)
        } else {
            ease(-66.0, -71.0, deg)
        };
        let (from, to) = if north { (65.0, 69.0) } else { (-62.0, -66.0) };
        let mut v = 0.0;
        if ease(from, to, deg) > 0.0 {
            let [one, good] = self.caps[k].round(far, turn);
            v = one;
            polar = polar.max(ease(from, to, deg) * ease(0.055, 0.16, good as f64));
        }
        let mut out = [0.0; 2];
        if polar < 1.0 {
            out = std::array::from_fn(|k| self.strip[k].look(deg, lon));
        }
        if polar > 0.0 {
            // Bands that Hubble shows are taken out; at the pole itself it shows none.
            let r = (far as usize).min(self.rings[k].len() - 1);
            let v = v - self.rings[k][r] * (1.0 - ease(76.0, 80.0, deg.abs()));
            // Blue was not laid on the poles: there it is what it is beside them.
            let cap = [v, v * if north { 0.3 } else { 0.5 }];
            out = std::array::from_fn(|i| out[i] + (cap[i] - out[i]) * polar);
        }
        out
    }
}

impl Strip {
    fn look(&self, deg: f64, lon: f64) -> f32 {
        let y = ((90.0 - deg) * EACH as f64 - 0.5).clamp(0.0, ROWS as f64 - 1.001);
        let x = (lon / (2.0 * PI)).rem_euclid(1.0) * LONG as f64 - 0.5;
        let (fx, fy) = ((x - x.floor()) as f32, y.fract() as f32);
        let x0 = x.floor().rem_euclid(LONG as f64) as usize % LONG;
        let x1 = (x0 + 1) % LONG;
        let row = |y: usize| {
            let g = |x: usize| self.sum[y * LONG + x][0];
            g(x0) * (1.0 - fx) + g(x1) * fx + self.bands[y] as f32
        };
        let y = y as usize;
        row(y) * (1.0 - fy) + row(y + 1) * fy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every picture of the list can be read, is there once, and looks at Saturn.
    #[test]
    fn the_list_is_whole() {
        let all = list().unwrap();
        assert_eq!(all.len(), 135);
        let mut paths: Vec<&str> = all.iter().map(|s| s.path.as_str()).collect();
        paths.sort_unstable();
        paths.dedup();
        assert_eq!(paths.len(), all.len());
        for s in &all {
            assert!(
                s.sum.len() == 64 && matches!(s.size, 512 | 1024),
                "{}",
                s.path
            );
            assert!((dot(s.sun, s.sun) - 1.0).abs() < 1e-3, "{}", s.path);
            for (k, a) in s.turn.iter().enumerate() {
                for (j, b) in s.turn.iter().enumerate() {
                    let should = if j == k { 1.0 } else { 0.0 };
                    assert!((dot(*a, *b) - should).abs() < 1e-3, "{}", s.path);
                }
            }
            // Some place on the planet falls into the frame and is lit.
            let seen = (0..36 * 72).any(|k| {
                let (lat, lon) = ((k / 72) as f64 * 5.0 - 87.5, (k % 72) as f64 * 5.0);
                let p = s.seen(lat.to_radians(), lon.to_radians());
                p.is_some_and(|p| p.at.iter().all(|x| (4.0..s.size as f64 - 4.0).contains(x)))
            });
            assert!(seen, "{} sees nothing", s.path);
        }
    }

    /// Noise goes and clouds stay.
    #[test]
    fn noise_is_taken_out_and_clouds_are_not() {
        const N: usize = 256;
        let mut h = 1u32;
        let mut noise = || {
            h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (h >> 8) as f32 / 8_388_608.0 - 1.0
        };
        // Round clouds of 3 places and 0.05 in one half, nothing in the other.
        let cloud = |x: usize, y: usize| {
            let (dx, dy) = ((x % 32) as f32 - 16.0, (y % 32) as f32 - 16.0);
            let v = 0.05 * (-(dx * dx + dy * dy) / 18.0).exp();
            if x < N / 2 { v } else { 0.0 }
        };
        let mut data: Vec<[f32; 2]> = (0..N * N)
            .map(|k| [cloud(k % N, k / N) + 0.01 * noise(), 1.0])
            .collect();
        calm(&mut data, N, N, |_| 1, true);
        let top = data[(5 * 32 + 16) * N + 32 + 16][0];
        assert!((top - 0.05).abs() < 0.012, "{top}");
        let calm = (0..N * N).filter(|k| (N * 5 / 8..N * 7 / 8).contains(&(k % N)));
        let calm: Vec<f32> = calm.map(|k| data[k][0]).collect();
        let rms = (calm.iter().map(|v| v * v).sum::<f32>() / calm.len() as f32).sqrt();
        // 0.0058 of it went in.
        assert!(rms < 0.0022, "{rms}");
    }

    /// A gap gets what is elsewhere at the same latitude, as strong as there.
    #[test]
    fn a_gap_is_filled_with_clouds() {
        const N: usize = 800;
        let was: Vec<[f32; 2]> = (0..N)
            .map(|k| {
                let gap = (300..420).contains(&k);
                [
                    if k % 8 < 4 { 0.02 } else { -0.02 },
                    if gap { 0.0 } else { 1.0 },
                ]
            })
            .collect();
        let mut out = was.clone();
        out[300..420].fill([0.0, 0.0]);
        let gap = out.clone();
        fill(&gap, &mut out, N);
        assert!(
            out[330..390]
                .iter()
                .all(|v| v[0].abs() > 0.019 && v[1] > 0.9)
        );
        assert!(out[..300] == was[..300], "what was good is as it was");
    }
}
