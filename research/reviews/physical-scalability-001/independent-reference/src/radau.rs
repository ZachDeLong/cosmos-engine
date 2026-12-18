//! Gauss–Radau 15th-order predictor–corrector (the IAS15 scheme of
//! Rein & Spiegel 2015, after Everhart 1985), written from the published
//! equations for this reference.
//!
//! Over a step of length Δt with τ ∈ [0, 1] the acceleration is a degree-7
//! polynomial
//!
//!   a(τ) = a₀ + Σₖ bₖ τ^{k+1},                                    k = 0..6
//!
//! which integrates exactly to
//!
//!   v(τ) = v₀ + Δt [a₀ τ + Σₖ bₖ τ^{k+2}/(k+2)]
//!   x(τ) = x₀ + v₀ Δt τ + Δt² [a₀ τ²/2 + Σₖ bₖ τ^{k+3}/((k+2)(k+3))].
//!
//! The bₖ are fixed by collocation at the seven non-zero Gauss–Radau nodes
//! h₁..h₇ (h₀ = 0). The same polynomial in Newton form,
//!
//!   a(τ) = a₀ + Σₘ gₘ Πⱼ₌₀ᵐ (τ − hⱼ),
//!
//! has gₘ equal to divided differences of the node accelerations. Here the
//! change of basis b = C g and its inverse are **computed at start-up** by
//! polynomial multiplication instead of being typed in, and the node values
//! are checked against the roots of P₇ + P₈ in the tests.
//!
//! Step control is the original global criterion: ε = max|b₆| / max|a| over
//! the physical components, Δt_new = Δt (ε_b/ε)^{1/7}, reject if
//! Δt_new < 0.25 Δt, and growth capped at ×4. (Pham, Rein & Spiegel 2024
//! proposed a different criterion; the original is adequate for these
//! near-circular orbits and is what the two-body tests exercise.) Fixed-step
//! mode skips the controller for order and refinement studies.
//!
//! The end-of-step update of x and v uses compensated (Kahan) summation.

use crate::problem::System;

/// Gauss–Radau spacings on [0, 1], h₀ = 0 (as published, 30 digits).
pub const NODES: [f64; 8] = [
    0.0,
    0.056_262_560_536_922_146_465_652_191_031_8,
    0.180_240_691_736_892_364_987_579_942_780,
    0.352_624_717_113_169_637_373_907_769_648,
    0.547_153_626_330_555_383_001_448_554_766,
    0.734_210_177_215_410_531_523_210_605_558,
    0.885_320_946_839_095_768_090_359_771_030,
    0.977_520_613_561_287_501_891_174_488_626,
];

/// Coefficients of τ^{k+3}/((k+2)(k+3)) and τ^{k+2}/(k+2) at τ = 1.
const XC: [f64; 7] = [
    1.0 / 6.0,
    1.0 / 12.0,
    1.0 / 20.0,
    1.0 / 30.0,
    1.0 / 42.0,
    1.0 / 56.0,
    1.0 / 72.0,
];
const VC: [f64; 7] = [
    1.0 / 2.0,
    1.0 / 3.0,
    1.0 / 4.0,
    1.0 / 5.0,
    1.0 / 6.0,
    1.0 / 7.0,
    1.0 / 8.0,
];

#[derive(Clone, Debug, Default)]
pub struct RadauStats {
    pub steps: u64,
    pub rejected: u64,
    pub pc_iterations: u64,
    /// Steps whose predictor–corrector hit the iteration cap without
    /// reaching 1e-16 and without stalling at round-off.
    pub pc_capped: u64,
    pub min_dt: f64,
    pub max_dt: f64,
}

pub struct Radau {
    c: [[f64; 7]; 7],
    d: [[f64; 7]; 7],
    pub eps_b: f64,
    pub safety: f64,
    pub fixed: bool,
    /// Proposed next step.
    pub dt: f64,
    b: Vec<[f64; 7]>,
    g: Vec<[f64; 7]>,
    csx: Vec<f64>,
    csv: Vec<f64>,
    a0: Vec<f64>,
    at: Vec<f64>,
    xs: Vec<f64>,
    b6old: Vec<f64>,
    pub stats: RadauStats,
}

/// Product Πⱼ₌₀ᵐ (τ − hⱼ) as coefficients of τ⁰..τ⁸.
fn newton_basis(m: usize) -> [f64; 9] {
    let mut p = [0.0; 9];
    p[0] = 1.0;
    for &hj in NODES.iter().take(m + 1) {
        let mut q = [0.0; 9];
        for i in 0..8 {
            q[i + 1] += p[i];
            q[i] -= hj * p[i];
        }
        p = q;
    }
    p
}

impl Radau {
    pub fn new(dim: usize, dt0: f64, eps_b: f64) -> Self {
        // b_k = Σ_m C[k][m] g_m with C[k][m] = coefficient of τ^{k+1} in
        // the m-th Newton basis polynomial.
        let mut c = [[0.0; 7]; 7];
        for m in 0..7 {
            let p = newton_basis(m);
            for k in 0..7 {
                c[k][m] = p[k + 1];
            }
        }
        // C is upper triangular with unit diagonal: invert by back
        // substitution, column by column.
        let mut d = [[0.0; 7]; 7];
        for col in 0..7 {
            let mut e = [0.0; 7];
            e[col] = 1.0;
            let mut sol = [0.0; 7];
            for k in (0..7).rev() {
                let mut s = e[k];
                for m in k + 1..7 {
                    s -= c[k][m] * sol[m];
                }
                sol[k] = s / c[k][k];
            }
            for k in 0..7 {
                d[k][col] = sol[k];
            }
        }
        Self {
            c,
            d,
            eps_b,
            safety: 0.25,
            fixed: false,
            dt: dt0,
            b: vec![[0.0; 7]; dim],
            g: vec![[0.0; 7]; dim],
            csx: vec![0.0; dim],
            csv: vec![0.0; dim],
            a0: vec![0.0; dim],
            at: vec![0.0; dim],
            xs: vec![0.0; dim],
            b6old: vec![0.0; dim],
            stats: RadauStats {
                min_dt: f64::INFINITY,
                ..Default::default()
            },
        }
    }

    fn b_from_g(&mut self, i: usize) {
        let g = self.g[i];
        let mut b = [0.0; 7];
        for (k, bk) in b.iter_mut().enumerate() {
            let mut s = 0.0;
            for m in k..7 {
                s += self.c[k][m] * g[m];
            }
            *bk = s;
        }
        self.b[i] = b;
    }

    fn g_from_b(&mut self, i: usize) {
        let b = self.b[i];
        for m in 0..7 {
            let mut s = 0.0;
            for k in m..7 {
                s += self.d[m][k] * b[k];
            }
            self.g[i][m] = s;
        }
    }

    /// Scale components `range` of the polynomial state, e.g. after the
    /// caller renormalises a tangent vector (linear equations only).
    pub fn scale_components(&mut self, range: std::ops::Range<usize>, f: f64) {
        for i in range {
            for k in 0..7 {
                self.b[i][k] *= f;
                self.g[i][k] *= f;
            }
            self.csx[i] *= f;
            self.csv[i] *= f;
        }
    }

    fn rescale_prediction(&mut self, q: f64) {
        for bi in self.b.iter_mut() {
            let mut qk = q;
            for bk in bi.iter_mut() {
                *bk *= qk;
                qk *= q;
            }
        }
    }

    /// One step from time `t`, at most `max_dt`. Returns (Δt taken, landed),
    /// where `landed` means the step was clamped to exactly `max_dt`.
    pub fn step(
        &mut self,
        sys: &dyn System,
        t: f64,
        x: &mut [f64],
        v: &mut [f64],
        max_dt: f64,
    ) -> (f64, bool) {
        let n = x.len();
        let nr = sys.n_real();
        sys.accel(t, x, v, &mut self.a0);
        let proposal = self.dt;
        let mut landed = proposal >= max_dt;
        if landed {
            self.rescale_prediction(max_dt / proposal);
            self.dt = max_dt;
        }
        loop {
            let dt = self.dt;
            for i in 0..n {
                self.g_from_b(i);
            }
            let mut prev = f64::INFINITY;
            let mut iter = 0;
            loop {
                iter += 1;
                for i in 0..n {
                    self.b6old[i] = self.b[i][6];
                }
                for s in 1..8 {
                    let tau = NODES[s];
                    for i in 0..n {
                        let b = &self.b[i];
                        let poly = self.a0[i] / 2.0
                            + tau
                                * (b[0] * XC[0]
                                    + tau
                                        * (b[1] * XC[1]
                                            + tau
                                                * (b[2] * XC[2]
                                                    + tau
                                                        * (b[3] * XC[3]
                                                            + tau
                                                                * (b[4] * XC[4]
                                                                    + tau
                                                                        * (b[5] * XC[5]
                                                                            + tau
                                                                                * b[6]
                                                                                * XC[6]))))));
                        self.xs[i] = x[i] + dt * tau * (v[i] + dt * tau * poly);
                    }
                    sys.accel(t + tau * dt, &self.xs, v, &mut self.at);
                    for i in 0..n {
                        let mut q = (self.at[i] - self.a0[i]) / NODES[s];
                        for j in 1..s {
                            q = (q - self.g[i][j - 1]) / (NODES[s] - NODES[j]);
                        }
                        self.g[i][s - 1] = q;
                        self.b_from_g(i);
                    }
                }
                self.stats.pc_iterations += 1;
                // Convergence of b₆, relative to the acceleration scale, for
                // the physical and the variational groups separately.
                let err = [0..nr, nr..n]
                    .into_iter()
                    .filter(|r| !r.is_empty())
                    .map(|r| {
                        let (mut db, mut ma) = (0.0f64, 0.0f64);
                        for i in r {
                            db = db.max((self.b[i][6] - self.b6old[i]).abs());
                            ma = ma.max(self.at[i].abs());
                        }
                        if ma > 0.0 { db / ma } else { db }
                    })
                    .fold(0.0, f64::max);
                if err < 1e-16 {
                    break;
                }
                if iter > 2 && err >= prev {
                    break; // stalled at round-off
                }
                if iter >= 12 {
                    self.stats.pc_capped += 1;
                    break;
                }
                prev = err;
            }

            let mut next = dt;
            if !self.fixed {
                let (mut mb, mut ma) = (0.0f64, 0.0f64);
                for i in 0..nr {
                    mb = mb.max(self.b[i][6].abs());
                    ma = ma.max(self.at[i].abs());
                }
                let err = mb / ma;
                let dt_new = if err > 0.0 && err.is_finite() {
                    dt * (self.eps_b / err).powf(1.0 / 7.0)
                } else {
                    dt / self.safety
                };
                if dt_new < self.safety * dt {
                    self.stats.rejected += 1;
                    self.rescale_prediction(dt_new / dt);
                    self.dt = dt_new;
                    landed = false;
                    continue;
                }
                next = dt_new.min(dt / self.safety);
            }

            // Accept: compensated update of x and v.
            for i in 0..n {
                let b = &self.b[i];
                let mut px = self.a0[i] / 2.0;
                let mut pv = self.a0[i];
                for k in 0..7 {
                    px += b[k] * XC[k];
                    pv += b[k] * VC[k];
                }
                let dx = dt * (v[i] + dt * px);
                let dv = dt * pv;
                let y = dx - self.csx[i];
                let s = x[i] + y;
                self.csx[i] = (s - x[i]) - y;
                x[i] = s;
                let y = dv - self.csv[i];
                let s = v[i] + y;
                self.csv[i] = (s - v[i]) - y;
                v[i] = s;
            }
            self.stats.steps += 1;
            self.stats.min_dt = self.stats.min_dt.min(dt);
            self.stats.max_dt = self.stats.max_dt.max(dt);

            if landed {
                // Resume the controller's proposal from before the clamp,
                // without extrapolating the short step's polynomial.
                self.dt = proposal;
                for bi in self.b.iter_mut() {
                    *bi = [0.0; 7];
                }
            } else {
                // Predict the next step's polynomial: a_old(1 + qτ').
                let q = next / dt;
                for bi in self.b.iter_mut() {
                    let old = *bi;
                    let mut qm = 1.0;
                    for m in 1..8 {
                        qm *= q;
                        let mut s = 0.0;
                        for (k, &bk) in old.iter().enumerate().skip(m - 1) {
                            s += binom(k + 1, m) * bk;
                        }
                        bi[m - 1] = qm * s;
                    }
                }
                self.dt = next;
            }
            return (dt, landed);
        }
    }
}

fn binom(n: usize, k: usize) -> f64 {
    let mut r = 1.0;
    for i in 0..k {
        r = r * (n - i) as f64 / (i + 1) as f64;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Legendre P_n(x) by the three-term recurrence.
    fn legendre(n: usize, x: f64) -> f64 {
        let (mut p0, mut p1) = (1.0, x);
        if n == 0 {
            return p0;
        }
        for k in 1..n {
            let p2 = ((2 * k + 1) as f64 * x * p1 - k as f64 * p0) / (k + 1) as f64;
            p0 = p1;
            p1 = p2;
        }
        p1
    }

    #[test]
    fn nodes_are_radau_roots() {
        // Left Radau nodes on [−1, 1]: −1 and the roots of P₇ + P₈.
        for &h in &NODES[1..] {
            let x = 2.0 * h - 1.0;
            let f = legendre(7, x) + legendre(8, x);
            assert!(f.abs() < 1e-14, "h = {h}: {f:e}");
        }
    }

    #[test]
    fn basis_change_is_inverse() {
        let r = Radau::new(1, 0.1, 1e-9);
        for i in 0..7 {
            for j in 0..7 {
                let s: f64 = (0..7).map(|k| r.c[i][k] * r.d[k][j]).sum();
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((s - want).abs() < 1e-12, "{i},{j}: {s}");
            }
        }
    }
}
