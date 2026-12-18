//! Analytic bound two-body motion.
//!
//! [`KeplerOrbit`] is the exact reference for binaries. [`kepler_drift`] is
//! the drift step of the Wisdom–Holman integrator, so unlike the rest of this
//! module it produces simulation state. Both use platform `sin`/`cos`, which
//! may differ in the last bit between math libraries: trajectories that use
//! the drift are reproducible on one platform, and across platforms only to
//! round-off.
//!
//! Elliptic orbits only (0 ≤ e < 1).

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

    /// Relative position and velocity at time `t`.
    pub fn state(&self, t: f64) -> Result<(Vec3, Vec3), KeplerError> {
        let big_e = solve_kepler(self.m0 + self.n * t, self.e)?;
        let (s, c) = big_e.sin_cos();
        let b = (1.0 - self.e * self.e).sqrt();
        let x = self.a * (c - self.e);
        let y = self.a * b * s;
        let edot = self.n / (1.0 - self.e * c);
        let vx = -self.a * s * edot;
        let vy = self.a * b * c * edot;
        Ok((self.p * x + self.q * y, self.p * vx + self.q * vy))
    }

    /// Relative position at time `t`.
    pub fn position(&self, t: f64) -> Result<Vec3, KeplerError> {
        let big_e = solve_kepler(self.m0 + self.n * t, self.e)?;
        let x = self.a * (big_e.cos() - self.e);
        let y = self.a * (1.0 - self.e * self.e).sqrt() * big_e.sin();
        Ok(self.p * x + self.q * y)
    }
}

/// Newton iteration limit for [`kepler_drift`]; exceeding it is reported as
/// [`KeplerError::NoConvergence`], never silently accepted.
pub const DRIFT_MAX_ITERATIONS: u32 = 32;

/// Advance a bound Kepler orbit with gravitational parameter `mu` by `dt`,
/// using Gauss f and g functions in the eccentric-anomaly increment
/// x = ΔE (Danby §6.8). Returns the new position, velocity and the number of
/// Newton iterations used.
pub fn kepler_drift(
    mu: f64,
    r0: Vec3,
    v0: Vec3,
    dt: f64,
) -> Result<(Vec3, Vec3, u32), KeplerError> {
    let r0n = r0.norm();
    let inv_a = 2.0 / r0n - v0.norm2() / mu;
    if inv_a <= 0.0 {
        return Err(KeplerError::Unbound);
    }
    let a = 1.0 / inv_a;
    let n = (mu * inv_a * inv_a * inv_a).sqrt();
    // e cos E₀ and e sin E₀.
    let ec = 1.0 - r0n * inv_a;
    let es = r0.dot(v0) / (n * a * a);
    let m = n * dt;

    // Solve x − ec sin x + es (1 − cos x) = M.
    let mut x = m;
    let mut iters = 0;
    let (mut sx, mut cx);
    loop {
        sx = x.sin();
        cx = x.cos();
        let f = x - ec * sx + es * (1.0 - cx) - m;
        let fp = 1.0 - ec * cx + es * sx;
        let dx = f / fp;
        x -= dx;
        iters += 1;
        if dx.abs() <= 4.0 * f64::EPSILON * (1.0 + x.abs()) {
            sx = x.sin();
            cx = x.cos();
            break;
        }
        if iters >= DRIFT_MAX_ITERATIONS {
            return Err(KeplerError::NoConvergence {
                mean_anomaly: m,
                e: (ec * ec + es * es).sqrt(),
            });
        }
    }
    let r = a * (1.0 - ec * cx + es * sx);
    let f = 1.0 - a / r0n * (1.0 - cx);
    let g = dt - (x - sx) / n;
    let fdot = -(mu * a).sqrt() * sx / (r * r0n);
    let gdot = 1.0 - a / r * (1.0 - cx);
    Ok((r0 * f + v0 * g, r0 * fdot + v0 * gdot, iters))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_matches_analytic_orbit() {
        let mu = 1.0;
        let r0 = Vec3::new(0.7, 0.1, 0.02);
        let v0 = Vec3::new(-0.15, 1.1, 0.03);
        let o = KeplerOrbit::from_state(mu, r0, v0).unwrap();
        let (mut r, mut v) = (r0, v0);
        let dt = o.period() / 37.0;
        for k in 1..=200 {
            let (r1, v1, it) = kepler_drift(mu, r, v, dt).unwrap();
            assert!(it <= 8, "{it} iterations");
            r = r1;
            v = v1;
            let exact = o.position(k as f64 * dt).unwrap();
            assert!(
                (r - exact).norm() < 1e-12,
                "step {k}: {:e}",
                (r - exact).norm()
            );
        }
        // Energy is preserved by the exact flow.
        let e0 = 0.5 * v0.norm2() - mu / r0.norm();
        let e1 = 0.5 * v.norm2() - mu / r.norm();
        assert!(((e1 - e0) / e0).abs() < 1e-13);
    }

    #[test]
    fn state_round_trips() {
        let r = Vec3::new(0.3, -0.2, 0.05);
        let v = Vec3::new(0.9, 1.4, -0.1);
        let o = KeplerOrbit::from_state(1.0, r, v).unwrap();
        let (r0, v0) = o.state(0.0).unwrap();
        assert!((r0 - r).norm() < 1e-13 && (v0 - v).norm() < 1e-13);
        let (r1, v1) = o.state(0.37).unwrap();
        let (r2, v2, _) = kepler_drift(1.0, r, v, 0.37).unwrap();
        assert!((r1 - r2).norm() < 1e-12 && (v1 - v2).norm() < 1e-12);
    }

    #[test]
    fn drift_rejects_unbound() {
        let r = Vec3::new(1.0, 0.0, 0.0);
        let v = Vec3::new(0.0, 1.5, 0.0);
        assert!(matches!(
            kepler_drift(1.0, r, v, 0.1),
            Err(KeplerError::Unbound)
        ));
    }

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
