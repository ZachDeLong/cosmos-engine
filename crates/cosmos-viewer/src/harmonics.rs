//! The shapes of small worlds as sums of waves round a ball, for the program and for the tool
//! that makes them out of shape models (`examples/small_shapes.rs`).
//!
//! A shape is how far the ground is over the body's three axes, against its distance from the
//! middle: a sum of real spherical harmonics up to a degree. The telescopes saw nothing finer.

/// How many waves there are up to a degree.
pub const fn count(degree: usize) -> usize {
    (degree + 1) * (degree + 1)
}

/// All waves up to `degree` in the direction `v`, which has the length 1. The square of each
/// has the mean 1.
pub fn waves(v: [f64; 3], degree: usize) -> Vec<f64> {
    let [x, y, z] = v;
    let flat = x.hypot(y).max(1e-12);
    let (c, s) = (x / flat, y / flat);
    let mut out = vec![0.0; count(degree)];
    // Legendre's functions, each order from its first degree upwards.
    let (mut first, mut cm, mut sm) = (1.0f64, 1.0f64, 0.0f64);
    for m in 0..=degree {
        let (mut before, mut now) = (0.0, first);
        for l in m..=degree {
            let at = l * l + l;
            let both = if m == 0 { 1.0 } else { 2f64.sqrt() };
            out[at + m] = both * now * cm;
            if m > 0 {
                out[at - m] = both * now * sm;
            }
            let (lf, mf) = ((l + 1) as f64, m as f64);
            let a = ((4.0 * lf * lf - 1.0) / (lf * lf - mf * mf)).sqrt();
            let b = (((lf - 1.0).powi(2) - mf * mf) / (4.0 * (lf - 1.0).powi(2) - 1.0)).max(0.0);
            let next = a * (z * now - b.sqrt() * before);
            (before, now) = (now, next);
        }
        let m = (m + 1) as f64;
        first *= flat * ((2.0 * m + 1.0) / (2.0 * m)).sqrt();
        (cm, sm) = (cm * c - sm * s, sm * c + cm * s);
    }
    out
}

/// A shape that is carried in the program.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub name: String,
    pub parts: Vec<f32>,
}

impl Shape {
    pub fn degree(&self) -> usize {
        self.parts.len().isqrt() - 1
    }

    /// How far the ground is over the body's axes in the direction `v`, against that distance.
    pub fn over(&self, v: [f64; 3]) -> f64 {
        let waves = waves(v, self.degree());
        waves
            .iter()
            .zip(&self.parts)
            .map(|(w, p)| w * *p as f64)
            .sum()
    }
}

/// Some shapes as a file: for each its name, and its parts in 32,767ths of the largest.
#[allow(dead_code)]
pub fn write(all: &[Shape]) -> Vec<u8> {
    let mut out = vec![];
    for s in all {
        out.push(s.name.len() as u8);
        out.extend(s.name.bytes());
        out.extend((s.parts.len() as u16).to_le_bytes());
        let most = s.parts.iter().fold(1e-9f32, |m, p| m.max(p.abs()));
        out.extend(most.to_le_bytes());
        for p in &s.parts {
            out.extend(((p / most * 32_767.0).round() as i16).to_le_bytes());
        }
    }
    out
}

pub fn read(mut bytes: &[u8]) -> Option<Vec<Shape>> {
    let mut all = vec![];
    while let Some((long, rest)) = bytes.split_first() {
        let (name, rest) = rest.split_at_checked(*long as usize)?;
        let (many, rest) = rest.split_first_chunk::<2>()?;
        let (most, rest) = rest.split_first_chunk::<4>()?;
        let many = u16::from_le_bytes(*many) as usize;
        let (parts, rest) = rest.split_at_checked(2 * many)?;
        let most = f32::from_le_bytes(*most);
        let of = |b: &[u8; 2]| i16::from_le_bytes(*b) as f32 / 32_767.0 * most;
        if many.isqrt() * many.isqrt() != many || many == 0 {
            return None;
        }
        all.push(Shape {
            name: std::str::from_utf8(name).ok()?.into(),
            parts: parts.as_chunks::<2>().0.iter().map(of).collect(),
        });
        bytes = rest;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Directions spread evenly over a ball.
    fn all_over(n: usize) -> impl Iterator<Item = [f64; 3]> {
        (0..n).map(move |k| {
            let z = 1.0 - (2 * k + 1) as f64 / n as f64;
            let (s, c) = (k as f64 * 2.399_963_229_7).sin_cos();
            let r = (1.0 - z * z).sqrt();
            [r * c, r * s, z]
        })
    }

    /// The waves are all different and of the same strength: the mean of the product of two
    /// is 0, and that of one with itself 1.
    #[test]
    fn waves_have_nothing_in_common() {
        const D: usize = 6;
        let n = count(D);
        let mut sum = vec![0.0; n * n];
        for v in all_over(20_000) {
            let w = waves(v, D);
            for i in 0..n {
                for j in 0..n {
                    sum[i * n + j] += w[i] * w[j] / 20_000.0;
                }
            }
        }
        for i in 0..n {
            for j in 0..n {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((sum[i * n + j] - want).abs() < 0.01, "{i} {j}");
            }
        }
    }

    #[test]
    fn a_shape_comes_back_as_it_was_written() {
        let one = Shape {
            name: "Pallas".into(),
            parts: vec![0.0, 0.01, -0.02, 0.005],
        };
        let back = read(&write(std::slice::from_ref(&one))).unwrap();
        assert_eq!((back.len(), &back[0].name), (1, &one.name));
        for v in all_over(50) {
            assert!((back[0].over(v) - one.over(v)).abs() < 1e-5);
        }
        assert!(read(&[3, 1, 2]).is_none());
    }
}
