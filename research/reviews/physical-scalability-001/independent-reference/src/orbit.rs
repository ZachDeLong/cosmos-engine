//! Orbital elements and the analytic Kepler solution, written for this
//! reference (no use of cosmos-reference's kepler module).

/// Planar osculating elements about a centre with gravitational parameter μ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elements {
    pub a: f64,
    pub e: f64,
    /// Mean longitude ϖ + M, radians in (−π, π].
    pub lambda: f64,
    /// True longitude atan2(y, x).
    pub theta: f64,
}

/// Elements from a relative state. The eccentricity vector is
/// e = ((v² − μ/r) r − (r·v) v) / μ, algebraically equal to the
/// v × h/μ − r̂ form used elsewhere but computed differently.
pub fn elements(mu: f64, r: [f64; 3], v: [f64; 3]) -> Elements {
    let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let v2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    let a = 1.0 / (2.0 / rn - v2 / mu);
    let k = v2 - mu / rn;
    let ev = [
        (k * r[0] - rv * v[0]) / mu,
        (k * r[1] - rv * v[1]) / mu,
        (k * r[2] - rv * v[2]) / mu,
    ];
    let e = (ev[0] * ev[0] + ev[1] * ev[1] + ev[2] * ev[2]).sqrt();
    let theta = r[1].atan2(r[0]);
    let varpi = ev[1].atan2(ev[0]);
    let f = theta - varpi;
    let ecc_anom = 2.0 * ((1.0 - e).sqrt() * (f / 2.0).sin()).atan2((1.0 + e).sqrt() * (f / 2.0).cos());
    let mean = ecc_anom - e * ecc_anom.sin();
    Elements {
        a,
        e,
        lambda: wrap(varpi + mean),
        theta,
    }
}

pub fn wrap(x: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let mut y = x % t;
    if y > std::f64::consts::PI {
        y -= t;
    } else if y <= -std::f64::consts::PI {
        y += t;
    }
    y
}

/// Analytic Kepler orbit with pericentre on +x at t = 0, counter-clockwise.
#[derive(Clone, Copy, Debug)]
pub struct Analytic {
    pub a: f64,
    pub e: f64,
    pub n: f64,
}

impl Analytic {
    pub fn new(mu: f64, a: f64, e: f64) -> Self {
        Self {
            a,
            e,
            n: (mu / (a * a * a)).sqrt(),
        }
    }

    /// Solve M = E − e sin E by Newton's method from E = M + e sin M
    /// (or π for high e), to full precision. M is reduced to (−π, π] first,
    /// so the phase error is set by n t, not by the solver.
    pub fn eccentric_anomaly(&self, t: f64) -> f64 {
        let m = wrap(self.n * t);
        let e = self.e;
        let mut ea = if e > 0.8 { std::f64::consts::PI.copysign(m) } else { m + e * m.sin() };
        for _ in 0..50 {
            let f = ea - e * ea.sin() - m;
            let d = f / (1.0 - e * ea.cos());
            ea -= d;
            if d.abs() < 1e-16 {
                break;
            }
        }
        ea
    }

    pub fn state(&self, t: f64) -> ([f64; 3], [f64; 3]) {
        let ea = self.eccentric_anomaly(t);
        let (s, c) = ea.sin_cos();
        let b = self.a * (1.0 - self.e * self.e).sqrt();
        let edot = self.n / (1.0 - self.e * c);
        (
            [self.a * (c - self.e), b * s, 0.0],
            [-self.a * s * edot, b * c * edot, 0.0],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analytic_state_is_consistent() {
        for &e in &[0.0, 0.1, 0.5, 0.9] {
            let k = Analytic::new(1.0, 1.3, e);
            for &t in &[0.0, 0.7, 3.1, 100.0] {
                let (r, v) = k.state(t);
                let el = elements(1.0, r, v);
                assert!((el.a - 1.3).abs() < 1e-13, "a {e} {t}");
                assert!((el.e - e).abs() < 1e-13, "e {e} {t}");
                if e > 0.0 {
                    assert!(wrap(el.lambda - k.n * t).abs() < 1e-12, "λ {e} {t}");
                }
            }
        }
    }

    #[test]
    fn matches_existing_element_formula() {
        use cosmos_core::Vec3;
        let r = [0.71, -0.12, 0.0];
        let v = [0.2, 1.15, 0.0];
        let mine = elements(1.0, r, v);
        let (a, e) = cosmos_reference::lanes::elements(
            1.0,
            Vec3::new(r[0], r[1], r[2]),
            Vec3::new(v[0], v[1], v[2]),
        );
        assert!((mine.a - a).abs() < 1e-14 && (mine.e - e).abs() < 1e-14);
    }
}
