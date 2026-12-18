//! Node grid over initial labels, cubic interpolation and the skip-one
//! error estimator.

use std::f64::consts::PI;

pub const PAD: usize = 8;

pub fn lagrange(s: f64) -> [f64; 4] {
    [
        -s * (s - 1.0) * (s - 2.0) / 6.0,
        (s + 1.0) * (s - 1.0) * (s - 2.0) / 2.0,
        -(s + 1.0) * s * (s - 2.0) / 2.0,
        (s + 1.0) * s * (s - 1.0) / 6.0,
    ]
}

/// Radial nodes a_i = a0 + i·dr for i in 0..nrt (PAD extra each side of the
/// ring), angular nodes 2π j / na.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub a0: f64,
    pub dr: f64,
    pub nrt: usize,
    pub na: usize,
}

impl Grid {
    pub fn new(r_lo: f64, r_hi: f64, nr: usize, na: usize) -> Self {
        let dr = (r_hi - r_lo) / (nr - 1) as f64;
        Self { a0: r_lo - PAD as f64 * dr, dr, nrt: nr + 2 * PAD, na }
    }
    pub fn n(&self) -> usize {
        self.nrt * self.na
    }
    pub fn label(&self, k: usize) -> [f64; 2] {
        [self.a0 + (k / self.na) as f64 * self.dr, 2.0 * PI * (k % self.na) as f64 / self.na as f64]
    }
    /// Radial cell of a label: between nodes c and c+1.
    pub fn cell(&self, a: f64) -> usize {
        (((a - self.a0) / self.dr).floor() as isize).clamp(1, self.nrt as isize - 3) as usize
    }

    /// 4×4 interpolation with strides (sr, sa): uses every sr-th radial node
    /// (aligned to the ring's inner edge) and every sa-th angular node.
    pub fn interp<const N: usize>(&self, f: &[[f64; N]], lab: [f64; 2], sr: usize, sa: usize) -> [f64; N] {
        let u = (lab[0] - self.a0) / (self.dr * sr as f64) - (PAD / sr) as f64 - (PAD % sr) as f64 / sr as f64;
        let i0 = u.floor();
        let wr = lagrange(u - i0);
        let base = PAD as isize + (i0 as isize) * sr as isize;
        let nac = (self.na / sa) as isize;
        let v = lab[1].rem_euclid(2.0 * PI) / (2.0 * PI) * nac as f64;
        let j0 = v.floor();
        let wa = lagrange(v - j0);
        let mut out = [0.0; N];
        for (di, wri) in wr.iter().enumerate() {
            let i = (base + (di as isize - 1) * sr as isize).clamp(0, self.nrt as isize - 1) as usize;
            for (dj, waj) in wa.iter().enumerate() {
                let j = ((j0 as isize + dj as isize - 1).rem_euclid(nac) * sa as isize) as usize;
                let w = wri * waj;
                let fv = &f[i * self.na + j];
                for c in 0..N {
                    out[c] += w * fv[c];
                }
            }
        }
        out
    }

    /// Skip-one estimate of interpolation error at every radial node.
    /// `norm` maps a remainder difference at radial node i to a scalar.
    /// Returns per radial node the estimated fine-grid error (no safety
    /// factor) and the resolution ratio used.
    pub fn estimate(&self, f: &[[f64; 4]], norm: &dyn Fn(usize, [f64; 4]) -> f64) -> Vec<(f64, f64)> {
        let na = self.na as isize;
        let at = |i: isize, j: isize| -> [f64; 4] { f[(i.clamp(0, self.nrt as isize - 1) as usize) * self.na + j.rem_euclid(na) as usize] };
        let mid = |a: [f64; 4], b: [f64; 4], c: [f64; 4], d: [f64; 4], x: [f64; 4]| -> [f64; 4] {
            let mut o = [0.0; 4];
            for k in 0..4 {
                o[k] = x[k] - (-a[k] + 9.0 * b[k] + 9.0 * c[k] - d[k]) / 16.0;
            }
            o
        };
        (0..self.nrt as isize)
            .map(|i| {
                let (mut e2, mut e4) = (0.0f64, 0.0f64);
                for j in 0..na {
                    let x = at(i, j);
                    let r2 = norm(i as usize, mid(at(i - 3, j), at(i - 1, j), at(i + 1, j), at(i + 3, j), x));
                    let r4 = norm(i as usize, mid(at(i - 6, j), at(i - 2, j), at(i + 2, j), at(i + 6, j), x));
                    let p2 = norm(i as usize, mid(at(i, j - 3), at(i, j - 1), at(i, j + 1), at(i, j + 3), x));
                    let p4 = norm(i as usize, mid(at(i, j - 6), at(i, j - 2), at(i, j + 2), at(i, j + 6), x));
                    e2 = e2.max(r2 + p2);
                    e4 = e4.max(r4 + p4);
                }
                let q = if e2 > 0.0 { (e4 / e2).clamp(1.0, 16.0) } else { 16.0 };
                (e2 / q, q)
            })
            .collect()
    }
}
