//! Analytic bound two-body motion, used as the exact reference for binaries.
//!
//! Elliptic orbits only (0 ≤ e < 1). Uses platform `sin`/`cos`/`atan2`, which
//! is acceptable here: this is a comparison target, not simulation state.

use cosmos_core::Vec3;

#[derive(Debug)]
pub enum KeplerError {
    Unbound,
    NoConvergence { mean_anomaly: f64, e: f64 },
}

/// Relative orbit r(t) = r₂ − r₁ for gravitational parameter μ = G(m₁ + m₂).
#[derive(Clone, Copy, Debug)]
pub struct KeplerOrbit {
    pub a: f64,
    pub e: f64,
    /// Mean motion √(μ / a³).
    pub n: f64,
    /// Unit vector towards periapsis.
    pub p: Vec3,
    /// In-plane unit vector 90° ahead of `p` along the motion.
    pub q: Vec3,
    /// Mean anomaly at t = 0.
    pub m0: f64,
}

/// Solve Kepler's equation E − e sin E = M for E. Newton iteration with a
/// fixed tolerance; returns an error rather than an unconverged value.
pub fn solve_kepler(m: f64, e: f64) -> Result<f64, KeplerError> {
    let m = m.rem_euclid(std::f64::consts::TAU);
    let mut big_e = if e < 0.8 { m } else { std::f64::consts::PI };
    for _ in 0..64 {
        let f = big_e - e * big_e.sin() - m;
        let fp = 1.0 - e * big_e.cos();
        let d = f / fp;
        big_e -= d;
        if d.abs() <= 4.0 * f64::EPSILON * (1.0 + big_e.abs()) {
            return Ok(big_e);
        }
    }
    Err(KeplerError::NoConvergence { mean_anomaly: m, e })
}

impl KeplerOrbit {
    pub fn from_state(mu: f64, r: Vec3, v: Vec3) -> Result<Self, KeplerError> {
        let rn = r.norm();
        let h = r.cross(v);
        let inv_a = 2.0 / rn - v.norm2() / mu;
        if inv_a <= 0.0 {
            return Err(KeplerError::Unbound);
        }
        let a = 1.0 / inv_a;
        let e_vec = v.cross(h) / mu - r / rn;
        let e = e_vec.norm();
        let hn = h.norm();
        let w = h / hn;
        let (p, e0) = if e < 1e-12 {
            // Circular: periapsis undefined; measure from the initial position.
            (r / rn, 0.0)
        } else {
            let p = e_vec / e;
            let cos_e = (1.0 - rn / a) / e;
            let sin_e = r.dot(v) / (e * (mu * a).sqrt());
            (p, sin_e.atan2(cos_e))
        };
        let q = w.cross(p);
        Ok(Self {
            a,
            e,
            n: (mu / (a * a * a)).sqrt(),
            p,
            q,
            m0: e0 - e * e0.sin(),
        })
    }

    pub fn period(&self) -> f64 {
        std::f64::consts::TAU / self.n
    }

    /// Relative position at time `t`.
    pub fn position(&self, t: f64) -> Result<Vec3, KeplerError> {
        let big_e = solve_kepler(self.m0 + self.n * t, self.e)?;
        let x = self.a * (big_e.cos() - self.e);
        let y = self.a * (1.0 - self.e * self.e).sqrt() * big_e.sin();
        Ok(self.p * x + self.q * y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kepler_equation_residual() {
        for &e in &[0.0, 0.1, 0.5, 0.9, 0.99] {
            for k in 0..100 {
                let m = k as f64 * 0.0731;
                let big_e = solve_kepler(m, e).unwrap();
                let res = big_e - e * big_e.sin() - m.rem_euclid(std::f64::consts::TAU);
                assert!(res.abs() < 1e-14, "e={e} M={m} res={res}");
            }
        }
    }

    #[test]
    fn round_trip_initial_position() {
        let r = Vec3::new(0.3, -0.2, 0.05);
        let v = Vec3::new(0.9, 1.4, -0.1);
        let o = KeplerOrbit::from_state(1.0, r, v).unwrap();
        let r0 = o.position(0.0).unwrap();
        assert!((r0 - r).norm() < 1e-13);
        // And one full period later.
        let r1 = o.position(o.period()).unwrap();
        assert!((r1 - r).norm() < 1e-12);
    }
}
