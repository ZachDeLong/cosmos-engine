//! Common driver: compensated clock, exact landing on output epochs, and the
//! MEGNO chaos indicator from the tangent vector.

use crate::gbs::Gbs;
use crate::problem::System;
use crate::radau::Radau;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    /// Gauss–Radau, adaptive, ε_b.
    Radau(f64),
    /// Gauss–Radau, fixed step.
    RadauFixed(f64),
    /// Gragg–Bulirsch–Stoer, tolerance.
    Gbs(f64),
}

impl Method {
    pub fn label(&self) -> String {
        match self {
            Method::Radau(e) => format!("radau-eps{e:.0e}"),
            Method::RadauFixed(dt) => format!("radau-fixed-dt{dt:.3e}"),
            Method::Gbs(t) => format!("gbs-tol{t:.0e}"),
        }
    }
}

pub enum Stepper {
    Radau(Radau),
    Gbs(Gbs),
}

impl Stepper {
    pub fn new(m: Method, dim: usize, dt0: f64) -> Self {
        match m {
            Method::Radau(eps) => Stepper::Radau(Radau::new(dim, dt0, eps)),
            Method::RadauFixed(dt) => {
                let mut r = Radau::new(dim, dt, 0.0);
                r.fixed = true;
                Stepper::Radau(r)
            }
            Method::Gbs(tol) => Stepper::Gbs(Gbs::new(dim, dt0, tol)),
        }
    }

    pub fn step(
        &mut self,
        sys: &dyn System,
        t: f64,
        x: &mut [f64],
        v: &mut [f64],
        max_dt: f64,
    ) -> (f64, bool) {
        match self {
            Stepper::Radau(r) => r.step(sys, t, x, v, max_dt),
            Stepper::Gbs(g) => g.step(sys, t, x, v, max_dt),
        }
    }

    pub fn scale_components(&mut self, range: std::ops::Range<usize>, f: f64) {
        match self {
            Stepper::Radau(r) => r.scale_components(range, f),
            Stepper::Gbs(_) => {} // GBS carries no polynomial state between steps
        }
    }

    /// (steps, rejected, extra) where extra is PC-capped steps (Radau) or
    /// extrapolation columns (GBS).
    pub fn counters(&self) -> (u64, u64, u64) {
        match self {
            Stepper::Radau(r) => (r.stats.steps, r.stats.rejected, r.stats.pc_capped),
            Stepper::Gbs(g) => (g.stats.steps, g.stats.rejected, g.stats.columns),
        }
    }

    pub fn dt_range(&self) -> (f64, f64) {
        match self {
            Stepper::Radau(r) => (r.stats.min_dt, r.stats.max_dt),
            Stepper::Gbs(g) => (g.stats.min_dt, g.stats.max_dt),
        }
    }
}

/// Kahan-compensated time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    pub t: f64,
    c: f64,
}

impl Clock {
    pub fn add(&mut self, dt: f64) {
        let y = dt - self.c;
        let s = self.t + y;
        self.c = (s - self.t) - y;
        self.t = s;
    }
    pub fn set(&mut self, t: f64) {
        self.t = t;
        self.c = 0.0;
    }
}

/// Advance to exactly `t_end`, calling `each(t, x, v)` after every step.
pub fn advance_to(
    st: &mut Stepper,
    sys: &dyn System,
    clock: &mut Clock,
    x: &mut [f64],
    v: &mut [f64],
    t_end: f64,
    mut each: impl FnMut(&mut Stepper, f64, &mut [f64], &mut [f64]),
) {
    while clock.t < t_end {
        let (dt, landed) = st.step(sys, clock.t, x, v, t_end - clock.t);
        if landed {
            clock.set(t_end);
        } else {
            clock.add(dt);
        }
        each(st, clock.t, x, v);
    }
}

/// MEGNO (Cincotta & Simó 2000) from the tangent vector δ = (δx, δv):
/// Y(t) = (2/t) ∫₀ᵗ s (δ·δ̇)/|δ|² ds, ⟨Y⟩(t) = (1/t) ∫₀ᵗ Y ds, plus the
/// finite-time Lyapunov exponent ln(|δ(t)|/|δ(0)|)/t. ⟨Y⟩ → 2 for
/// quasi-periodic motion with shear, grows ∝ t for chaotic motion.
#[derive(Clone, Copy, Debug, Default)]
pub struct Megno {
    t_prev: f64,
    f_prev: f64,
    y_prev: f64,
    integral: f64,
    y_integral: f64,
    pub log_scale: f64,
    pub log_norm0: f64,
}

impl Megno {
    pub fn start(norm0: f64) -> Self {
        Self {
            log_norm0: norm0.ln(),
            ..Default::default()
        }
    }

    /// `rate` = (δ·δ̇)/|δ|² at time t.
    pub fn update(&mut self, t: f64, rate: f64) {
        let f = t * rate;
        let dt = t - self.t_prev;
        self.integral += 0.5 * (f + self.f_prev) * dt;
        let y = if t > 0.0 { 2.0 * self.integral / t } else { 0.0 };
        self.y_integral += 0.5 * (y + self.y_prev) * dt;
        self.t_prev = t;
        self.f_prev = f;
        self.y_prev = y;
    }

    pub fn mean_y(&self) -> f64 {
        if self.t_prev > 0.0 { self.y_integral / self.t_prev } else { 0.0 }
    }
    pub fn ftle(&self, norm: f64) -> f64 {
        if self.t_prev > 0.0 {
            (norm.ln() + self.log_scale - self.log_norm0) / self.t_prev
        } else {
            0.0
        }
    }
}
