//! Equations of motion, written for this reference only.
//!
//! The ring problem is integrated in the **barycentric inertial frame** with
//! the planet–moon pair on its exact circular orbit, evaluated analytically
//! from `cos(n t)`, `sin(n t)`. The tracer feels the direct Newtonian pull of
//! both bodies. There is no planet-centred frame, no indirect term, no Kepler
//! drift and no universal-variable solver: those belong to the Wisdom–Holman
//! formulation being tested.

use std::cell::Cell;

/// Second-order system x'' = a(t, x, v) on flat f64 slices.
pub trait System {
    /// Number of position components (velocities have the same count).
    fn dim(&self) -> usize;
    /// The leading components that are physical; the rest (if any) are
    /// variational and are excluded from step-size control.
    fn n_real(&self) -> usize;
    fn accel(&self, t: f64, x: &[f64], v: &[f64], a: &mut [f64]);
    fn evals(&self) -> u64;
}

/// Planet and moon on a circular orbit about their barycentre at the origin.
#[derive(Clone, Copy, Debug)]
pub struct Binary {
    pub gm_p: f64,
    pub gm_m: f64,
    pub sep: f64,
    /// Mean motion √(G(M+m)/a³).
    pub n: f64,
    /// Planet and moon distances from the barycentre, as fractions of `sep`.
    pub fp: f64,
    pub fm: f64,
}

impl Binary {
    pub fn circular(gm_p: f64, gm_m: f64, sep: f64) -> Self {
        let total = gm_p + gm_m;
        Self {
            gm_p,
            gm_m,
            sep,
            n: (total / (sep * sep * sep)).sqrt(),
            fp: gm_m / total,
            fm: gm_p / total,
        }
    }

    /// Barycentric (planet, moon) positions at time t. At t = 0 the moon is on
    /// +x and both move counter-clockwise, as in the ring fixture.
    pub fn positions(&self, t: f64) -> ([f64; 3], [f64; 3]) {
        let (s, c) = (self.n * t).sin_cos();
        let (rp, rm) = (self.fp * self.sep, self.fm * self.sep);
        ([-rp * c, -rp * s, 0.0], [rm * c, rm * s, 0.0])
    }

    /// Barycentric (planet, moon) velocities at time t.
    pub fn velocities(&self, t: f64) -> ([f64; 3], [f64; 3]) {
        let (s, c) = (self.n * t).sin_cos();
        let (vp, vm) = (self.fp * self.sep * self.n, self.fm * self.sep * self.n);
        ([vp * s, -vp * c, 0.0], [-vm * s, vm * c, 0.0])
    }
}

/// One massless tracer in the field of the circular binary, optionally with
/// its tangent (variational) vector appended: x = [r(3), δr(3)].
pub struct Restricted {
    pub bin: Binary,
    pub variational: bool,
    evals: Cell<u64>,
}

impl Restricted {
    pub fn new(bin: Binary, variational: bool) -> Self {
        Self {
            bin,
            variational,
            evals: Cell::new(0),
        }
    }
}

/// −GM d/|d|³ added to `a`, and (optionally) the tidal tensor term
/// GM (3 d dᵀ/|d|⁵ − I/|d|³) δ added to `da`.
#[inline]
fn point_mass(gm: f64, d: [f64; 3], a: &mut [f64], tangent: Option<(&[f64], &mut [f64])>) {
    let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let r = r2.sqrt();
    let inv3 = 1.0 / (r2 * r);
    for k in 0..3 {
        a[k] -= gm * d[k] * inv3;
    }
    if let Some((dx, da)) = tangent {
        let inv5 = inv3 / r2;
        let dd = d[0] * dx[0] + d[1] * dx[1] + d[2] * dx[2];
        for k in 0..3 {
            da[k] += gm * (3.0 * d[k] * dd * inv5 - dx[k] * inv3);
        }
    }
}

impl Restricted {
    /// δa = J δx for the tangent vector stored in x[3..6] (diagnostics only;
    /// not counted as a force evaluation).
    pub fn tangent_accel(&self, t: f64, x: &[f64]) -> [f64; 3] {
        let (p, m) = self.bin.positions(t);
        let mut a = [0.0; 3];
        let mut da = [0.0; 3];
        let dx = &x[3..6];
        point_mass(
            self.bin.gm_p,
            [x[0] - p[0], x[1] - p[1], x[2] - p[2]],
            &mut a,
            Some((dx, &mut da)),
        );
        point_mass(
            self.bin.gm_m,
            [x[0] - m[0], x[1] - m[1], x[2] - m[2]],
            &mut a,
            Some((dx, &mut da)),
        );
        da
    }
}

impl System for Restricted {
    fn dim(&self) -> usize {
        if self.variational { 6 } else { 3 }
    }
    fn n_real(&self) -> usize {
        3
    }
    fn accel(&self, t: f64, x: &[f64], _v: &[f64], a: &mut [f64]) {
        self.evals.set(self.evals.get() + 1);
        let (p, m) = self.bin.positions(t);
        let dp = [x[0] - p[0], x[1] - p[1], x[2] - p[2]];
        let dm = [x[0] - m[0], x[1] - m[1], x[2] - m[2]];
        a.fill(0.0);
        if self.variational {
            let (ar, rest) = a.split_at_mut(3);
            let dx = &x[3..6];
            point_mass(self.bin.gm_p, dp, ar, Some((dx, &mut rest[..3])));
            point_mass(self.bin.gm_m, dm, ar, Some((dx, &mut rest[..3])));
        } else {
            point_mass(self.bin.gm_p, dp, a, None);
            point_mass(self.bin.gm_m, dm, a, None);
        }
    }
    fn evals(&self) -> u64 {
        self.evals.get()
    }
}

/// Kepler problem about a fixed centre at the origin (analytic tests).
pub struct Kepler {
    pub mu: f64,
    evals: Cell<u64>,
}

impl Kepler {
    pub fn new(mu: f64) -> Self {
        Self {
            mu,
            evals: Cell::new(0),
        }
    }
}

impl System for Kepler {
    fn dim(&self) -> usize {
        3
    }
    fn n_real(&self) -> usize {
        3
    }
    fn accel(&self, _t: f64, x: &[f64], _v: &[f64], a: &mut [f64]) {
        self.evals.set(self.evals.get() + 1);
        a.fill(0.0);
        point_mass(self.mu, [x[0], x[1], x[2]], a, None);
    }
    fn evals(&self) -> u64 {
        self.evals.get()
    }
}

/// x'' = −ω² x, used to measure the order of convergence.
pub struct Oscillator {
    pub omega: f64,
    evals: Cell<u64>,
}

impl Oscillator {
    pub fn new(omega: f64) -> Self {
        Self {
            omega,
            evals: Cell::new(0),
        }
    }
}

impl System for Oscillator {
    fn dim(&self) -> usize {
        1
    }
    fn n_real(&self) -> usize {
        1
    }
    fn accel(&self, _t: f64, x: &[f64], _v: &[f64], a: &mut [f64]) {
        self.evals.set(self.evals.get() + 1);
        a[0] = -self.omega * self.omega * x[0];
    }
    fn evals(&self) -> u64 {
        self.evals.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_matches_fixture_construction() {
        let b = Binary::circular(1.0, 1e-5, 1.0);
        let (p, m) = b.positions(0.0);
        let (vp, vm) = b.velocities(0.0);
        let total = 1.0 + 1e-5;
        let v_rel = (total / 1.0f64).sqrt();
        assert_eq!(p, [-(1e-5 / total), 0.0, 0.0]);
        assert_eq!(m, [1.0 / total, 0.0, 0.0]);
        assert!((vp[1] + 1e-5 / total * v_rel).abs() < 1e-18);
        assert!((vm[1] - 1.0 / total * v_rel).abs() < 1e-15);
        // Barycentre at rest.
        assert!((1.0 * vp[1] + 1e-5 * vm[1]).abs() < 1e-18);
    }

    #[test]
    fn tidal_tensor_matches_finite_difference() {
        let sys = Restricted::new(Binary::circular(1.0, 1e-2, 1.0), true);
        let x = [0.6, 0.3, 0.01, 1.0, -2.0, 0.5];
        let mut a = [0.0; 6];
        sys.accel(0.3, &x, &[0.0; 6], &mut a);
        let eps = 1e-6;
        let mut xp = x;
        let mut xm = x;
        let mut ap = [0.0; 6];
        let mut am = [0.0; 6];
        for k in 0..3 {
            xp[k] += eps * x[3 + k];
            xm[k] -= eps * x[3 + k];
        }
        sys.accel(0.3, &xp, &[0.0; 6], &mut ap);
        sys.accel(0.3, &xm, &[0.0; 6], &mut am);
        for k in 0..3 {
            let fd = (ap[k] - am[k]) / (2.0 * eps);
            assert!((fd - a[3 + k]).abs() < 1e-7, "{k}: {fd} vs {}", a[3 + k]);
        }
    }
}
