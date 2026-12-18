//! Gragg–Bulirsch–Stoer extrapolation (Hairer, Nørsett & Wanner, Solving
//! ODEs I, §II.9), the cross-check integrator.
//!
//! The system is treated as first order, y = (x, v), y' = (v, a). Gragg's
//! modified midpoint rule with n substeps of h = H/n,
//!
//!   z₀ = y₀,  z₁ = z₀ + h f(z₀),  z_{m+1} = z_{m−1} + 2h f(z_m),
//!   T(n) = ½ (z_n + z_{n−1} + h f(z_n)),
//!
//! has an error expansion in even powers of h, so polynomial extrapolation
//! to h → 0 over the sequence n_j = 2, 4, 6, … (Aitken–Neville)
//!
//!   T_{j,k+1} = T_{j,k} + (T_{j,k} − T_{j−1,k}) / ((n_j/n_{j−k})² − 1)
//!
//! gives order 2(k+1) in column k. The local error estimate is the
//! subdiagonal difference |T_{j,j} − T_{j,j−1}| scaled by atol + rtol |y|
//! (Deuflhard 1983 uses the same subdiagonal measure). A step is accepted
//! at the first row j ≥ J_MIN whose estimate is ≤ 1; the next step is
//! H·clamp(0.94 (0.65/err)^{1/(2j+1)}, 0.2, 4). If row J_MAX does not
//! converge, H is reduced and the step retried.
//!
//! This shares no arithmetic with the Gauss–Radau scheme beyond the force
//! function, so agreement between the two bounds the reference error.

use crate::problem::System;

const J_MIN: usize = 5;
const J_MAX: usize = 9;

#[derive(Clone, Debug, Default)]
pub struct GbsStats {
    pub steps: u64,
    pub rejected: u64,
    pub columns: u64,
    pub min_dt: f64,
    pub max_dt: f64,
}

pub struct Gbs {
    pub rtol: f64,
    pub atol: f64,
    pub dt: f64,
    cs: Vec<f64>,
    pub stats: GbsStats,
}

impl Gbs {
    pub fn new(dim: usize, dt0: f64, tol: f64) -> Self {
        Self {
            rtol: tol,
            atol: tol,
            dt: dt0,
            cs: vec![0.0; 2 * dim],
            stats: GbsStats {
                min_dt: f64::INFINITY,
                ..Default::default()
            },
        }
    }

    fn deriv(sys: &dyn System, t: f64, y: &[f64], out: &mut [f64]) {
        let n = y.len() / 2;
        let (x, v) = y.split_at(n);
        let (dx, dv) = out.split_at_mut(n);
        dx.copy_from_slice(v);
        sys.accel(t, x, v, dv);
    }

    /// Modified midpoint, carried as increments Δ = z − y₀ to limit
    /// round-off in the extrapolation (the tableau holds increments too).
    fn midpoint(sys: &dyn System, t: f64, y0: &[f64], big_h: f64, nsub: usize) -> Vec<f64> {
        let h = big_h / nsub as f64;
        let len = y0.len();
        let mut f = vec![0.0; len];
        let mut y = y0.to_vec();
        Self::deriv(sys, t, &y, &mut f);
        let mut d0 = vec![0.0; len];
        let mut d1: Vec<f64> = (0..len).map(|i| h * f[i]).collect();
        for m in 1..nsub {
            for i in 0..len {
                y[i] = y0[i] + d1[i];
            }
            Self::deriv(sys, t + m as f64 * h, &y, &mut f);
            for i in 0..len {
                let d2 = d0[i] + 2.0 * h * f[i];
                d0[i] = d1[i];
                d1[i] = d2;
            }
        }
        for i in 0..len {
            y[i] = y0[i] + d1[i];
        }
        Self::deriv(sys, t + big_h, &y, &mut f);
        (0..len)
            .map(|i| 0.5 * (d1[i] + d0[i] + h * f[i]))
            .collect()
    }

    /// One step from `t`, at most `max_dt`. Returns (Δt taken, landed).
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
        let y0: Vec<f64> = x.iter().chain(v.iter()).copied().collect();
        let proposal = self.dt;
        let mut big_h = proposal.min(max_dt);
        loop {
            let mut table: Vec<Vec<Vec<f64>>> = Vec::with_capacity(J_MAX + 1);
            let mut accepted: Option<(Vec<f64>, usize, f64)> = None;
            let mut last_err = f64::INFINITY;
            for j in 0..=J_MAX {
                let nj = 2 * (j + 1);
                let mut row = vec![Self::midpoint(sys, t, &y0, big_h, nj)];
                for k in 1..=j {
                    let nk = 2 * (j - k + 1);
                    let r = (nj as f64 / nk as f64).powi(2) - 1.0;
                    let prev = &table[j - 1][k - 1];
                    let cur = &row[k - 1];
                    let next: Vec<f64> = (0..2 * n).map(|i| cur[i] + (cur[i] - prev[i]) / r).collect();
                    row.push(next);
                }
                self.stats.columns += 1;
                if j >= J_MIN {
                    let (d, s) = (&row[j], &row[j - 1]);
                    let mut err = 0.0f64;
                    for i in (0..nr).chain(n..n + nr) {
                        let sc = self.atol + self.rtol * y0[i].abs().max((y0[i] + d[i]).abs());
                        err = err.max((d[i] - s[i]).abs() / sc);
                    }
                    last_err = err;
                    if err <= 1.0 {
                        accepted = Some((row[j].clone(), j, err));
                        break;
                    }
                }
                table.push(row);
            }
            match accepted {
                Some((y1, j, err)) => {
                    for i in 0..2 * n {
                        let target = if i < n { &mut x[i] } else { &mut v[i - n] };
                        let y = y1[i] - self.cs[i];
                        let s = *target + y;
                        self.cs[i] = (s - *target) - y;
                        *target = s;
                    }
                    let fac = if err > 0.0 {
                        (0.94 * (0.65 / err).powf(1.0 / (2 * j + 1) as f64)).clamp(0.2, 2.0)
                    } else {
                        2.0
                    };
                    let landed = big_h == max_dt;
                    self.dt = if landed {
                        proposal
                    } else {
                        big_h * fac
                    };
                    self.stats.steps += 1;
                    self.stats.min_dt = self.stats.min_dt.min(big_h);
                    self.stats.max_dt = self.stats.max_dt.max(big_h);
                    return (big_h, landed);
                }
                None => {
                    self.stats.rejected += 1;
                    let fac = (0.94 * (0.65 / last_err).powf(1.0 / (2 * J_MAX + 1) as f64))
                        .clamp(0.2, 0.7);
                    big_h *= fac;
                }
            }
        }
    }
}
