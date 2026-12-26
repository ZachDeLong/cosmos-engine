//! Craters for ground whose pictures show none (ADR-070): made up, in the numbers that such
//! ground has, and put only where `shading.rs` found that relief is missing.
//!
//! From one size to the next half as large there are four times as many, so every size
//! covers as much ground (Hartmann 1984). Most are old and worn. A fresh one is a fifth as
//! deep as it is wide (Pike 1977). The same numbers and the same shape as in the shader
//! (`shaders/cosmos-planet/src/moon.rs`), which goes on from here to smaller ones.

use super::planet_map::way;
use super::rows::rows;

struct Crater {
    at: [f64; 3],
    /// In radians.
    radius: f32,
    /// 1 for a young one.
    fresh: f32,
}

/// Numbers from 0 to 1 that are the same each time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The smallest and the largest, in degrees across. A larger one would be seen in any
/// picture, so there is none where the picture shows none.
const FROM: f64 = 0.26;
const TO: f64 = 2.4;

pub struct Craters(Vec<Crater>);

impl Craters {
    /// `much`: 1 for ground that is as full as can be.
    pub fn new(much: f32, seed: u64) -> Self {
        let mut dice = Dice(seed);
        // Each doubling of the size covers this share of the ground.
        let share = 0.24 * much as f64;
        let (a, b) = ((0.5 * FROM).to_radians(), (0.5 * TO).to_radians());
        // n(r) dr = c r^-3 dr: from r to 2 r they cover pi c ln 2.
        let c = share * 4.0 * std::f64::consts::PI / (std::f64::consts::PI * 2f64.ln());
        let count = 0.5 * c * (a.powi(-2) - b.powi(-2));
        let mut all: Vec<Crater> = (0..count as usize)
            .map(|_| {
                let z = 2.0 * dice.next() - 1.0;
                let (s, c) = (2.0 * std::f64::consts::PI * dice.next()).sin_cos();
                let flat = (1.0 - z * z).sqrt();
                let u = dice.next();
                let radius = (a.powi(-2) * (1.0 - u) + b.powi(-2) * u).powf(-0.5);
                let age = dice.next().powi(2);
                Crater {
                    at: [flat * c, flat * s, z],
                    radius: radius as f32,
                    fresh: 0.22 + 0.78 * age as f32,
                }
            })
            .collect();
        // The small ones came after the large ones, more or less.
        all.sort_by(|a, b| b.radius.total_cmp(&a.radius));
        Self(all)
    }

    /// Heights in radii on a face with `size` texels a side, and one texel more all around.
    pub fn face(&self, face: usize, size: usize) -> Vec<f32> {
        let wide = size + 2;
        let step = std::f64::consts::FRAC_PI_2 / size as f64;
        let place = |x: f64, y: f64| {
            let v = way(face, x, y, size as u32);
            let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
            v.map(|x| x / l)
        };
        // Those near each band of rows.
        const BAND: usize = 32;
        let mut out = vec![0.0f32; wide * wide.div_ceil(BAND) * BAND];
        rows(&mut out, wide * BAND, |band, part| {
            // In blocks: what comes near a block's middle.
            for b in 0..wide.div_ceil(BAND) {
                let (x0, y0) = (b * BAND, band * BAND);
                let half = BAND as f64 / 2.0;
                let mid = place(x0 as f64 + half - 0.5, y0 as f64 + half - 0.5);
                let near: Vec<&Crater> = self
                    .0
                    .iter()
                    .filter(|c| {
                        let d: f64 = (0..3).map(|i| (c.at[i] - mid[i]).powi(2)).sum();
                        d.sqrt() < 1.5 * c.radius as f64 + 1.1 * BAND as f64 * step
                    })
                    .collect();
                for y in 0..BAND {
                    for x in x0..(x0 + BAND).min(wide) {
                        let v = place(x as f64 - 0.5, (y0 + y) as f64 - 0.5);
                        let mut h = 0.0f32;
                        for c in &near {
                            let d: f64 = (0..3).map(|i| (c.at[i] - v[i]).powi(2)).sum();
                            let q = d.sqrt() as f32 / c.radius;
                            if q < 1.5 {
                                let (deep, bare) = bowl(q);
                                // A new one wipes out half of what was there.
                                h = h * (1.0 - 0.6 * bare * c.fresh) + deep * c.fresh * c.radius;
                            }
                        }
                        part[y * wide + x] = h;
                    }
                }
            }
        });
        out.truncate(wide * wide);
        out
    }
}

/// Height at `q` radii from the middle, in radii, and how much of the ground there is new.
fn bowl(q: f32) -> (f32, f32) {
    const DEEP: f32 = 0.33;
    const RIM: f32 = 0.075;
    if q < 1.0 {
        let q2 = q * q;
        ((DEEP + RIM) * q2 * (0.55 + 0.45 * q2) - DEEP, 1.0)
    } else {
        let t = ((1.5 - q) * 2.0).max(0.0);
        (RIM * t * t * t, t * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crater is a hole with a wall around it, and there is no step where it ends.
    #[test]
    fn a_crater_has_a_floor_a_rim_and_no_edge() {
        assert!((bowl(0.0).0 + 0.33).abs() < 1e-6);
        assert!((bowl(0.9999).0 - bowl(1.0).0).abs() < 1e-3);
        assert!(bowl(1.0).0 > 0.07);
        assert!(bowl(1.4999).0.abs() < 1e-6);
    }

    /// They come out the same each time, and go on from one face to the next.
    #[test]
    fn craters_are_the_same_each_time_and_have_no_seams() {
        let n = 512;
        let (a, b) = (Craters::new(0.5, 11), Craters::new(0.5, 11));
        let one = a.face(0, n);
        assert_eq!(one, b.face(0, n));
        assert!(one.iter().any(|h| *h < -1e-3));
        // The edge of a face lies half way between its last texel and the one beyond, and
        // the same places are the edge of another face.
        let edges = |face: usize| -> Vec<([f64; 3], f32)> {
            let h = a.face(face, n);
            let w = n + 2;
            let of = |i: usize, j: usize| h[j * w + i];
            let at = |x: f64, y: f64| {
                let v = way(face, x, y, n as u32);
                let l = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                v.map(|x| x / l)
            };
            let end = n as f64;
            (1..=n)
                .flat_map(|k| {
                    let m = k as f64 - 0.5;
                    [
                        (at(0.0, m), 0.5 * (of(0, k) + of(1, k))),
                        (at(end, m), 0.5 * (of(n, k) + of(n + 1, k))),
                        (at(m, 0.0), 0.5 * (of(k, 0) + of(k, 1))),
                        (at(m, end), 0.5 * (of(k, n) + of(k, n + 1))),
                    ]
                })
                .collect()
        };
        let mine = edges(0);
        let others: Vec<_> = (1..6).flat_map(edges).collect();
        let (mut found, mut off, mut all) = (0, 0.0f32, 0.0f32);
        for (p, h) in &mine {
            for (q, g) in &others {
                if (0..3).all(|c| (p[c] - q[c]).abs() < 1e-9) {
                    found += 1;
                    off += (h - g).powi(2);
                    all += h * h;
                }
            }
        }
        assert_eq!(found, 4 * n);
        // A rim is sharp, so half way between two texels is not quite the same.
        assert!(off < 0.03 * all, "{}", off / all);
    }
}
