//! Fixed-step integrators over the full state (massive bodies and tracers).
//!
//! * [`Leapfrog`] — kick–drift–kick, second order, symplectic for the massive
//!   subsystem. The production reference.
//! * [`Rk4`] — classical fourth-order Runge–Kutta. Not symplectic, used only
//!   as an independent high-order check on short runs. It uses the
//!   independently ordered force sum.

use crate::forces::{accel_gather_reverse, accel_pairwise, accel_tracers};
use cosmos_core::{ForceModel, Massive, State, Vec3};

/// Kick–drift–kick leapfrog.
///
/// Caches the acceleration at the end of each step for reuse as the first
/// kick of the next. The cache is tagged with the step index; any change to
/// the state outside [`Leapfrog::step`] must call [`Leapfrog::invalidate`].
#[derive(Default)]
pub struct Leapfrog {
    acc_m: Vec<Vec3>,
    acc_t: Vec<Vec3>,
    cached_step: Option<u64>,
    /// Number of massive-force evaluations performed (for cost accounting).
    pub force_evals: u64,
}

impl Leapfrog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self) {
        self.cached_step = None;
    }

    fn eval(&mut self, s: &State, force: &ForceModel) {
        self.acc_m.resize(s.massive.len(), Vec3::ZERO);
        self.acc_t.resize(s.tracers.len(), Vec3::ZERO);
        accel_pairwise(&s.massive, force, &mut self.acc_m);
        accel_tracers(&s.massive, &s.tracers.pos, force, &mut self.acc_t);
        self.force_evals += 1;
        self.cached_step = Some(s.step);
    }

    pub fn step(&mut self, s: &mut State, force: &ForceModel, dt: f64) {
        if self.cached_step != Some(s.step)
            || self.acc_m.len() != s.massive.len()
            || self.acc_t.len() != s.tracers.len()
        {
            self.eval(s, force);
        }
        let h = 0.5 * dt;
        kick(&mut s.massive.vel, &self.acc_m, h);
        kick(&mut s.tracers.vel, &self.acc_t, h);
        drift(&mut s.massive.pos, &s.massive.vel, dt);
        drift(&mut s.tracers.pos, &s.tracers.vel, dt);
        s.step += 1;
        self.eval(s, force);
        kick(&mut s.massive.vel, &self.acc_m, h);
        kick(&mut s.tracers.vel, &self.acc_t, h);
    }
}

fn kick(v: &mut [Vec3], a: &[Vec3], h: f64) {
    for (v, a) in v.iter_mut().zip(a) {
        *v += *a * h;
    }
}

fn drift(x: &mut [Vec3], v: &[Vec3], dt: f64) {
    for (x, v) in x.iter_mut().zip(v) {
        *x += *v * dt;
    }
}

/// Classical RK4 on positions and velocities of all bodies and tracers.
#[derive(Default)]
pub struct Rk4 {
    tmp: State,
}

/// Derivative (dx/dt, dv/dt) for every massive body then every tracer.
struct Deriv {
    dx_m: Vec<Vec3>,
    dv_m: Vec<Vec3>,
    dx_t: Vec<Vec3>,
    dv_t: Vec<Vec3>,
}

fn derivative(s: &State, force: &ForceModel) -> Deriv {
    let mut dv_m = vec![Vec3::ZERO; s.massive.len()];
    let mut dv_t = vec![Vec3::ZERO; s.tracers.len()];
    accel_gather_reverse(&s.massive, force, &mut dv_m);
    accel_tracers(&s.massive, &s.tracers.pos, force, &mut dv_t);
    Deriv {
        dx_m: s.massive.vel.clone(),
        dv_m,
        dx_t: s.tracers.vel.clone(),
        dv_t,
    }
}

fn offset(base: &State, k: &Deriv, h: f64, out: &mut State) {
    out.step = base.step;
    out.massive = Massive {
        id: base.massive.id.clone(),
        mass: base.massive.mass.clone(),
        pos: base
            .massive
            .pos
            .iter()
            .zip(&k.dx_m)
            .map(|(x, d)| *x + *d * h)
            .collect(),
        vel: base
            .massive
            .vel
            .iter()
            .zip(&k.dv_m)
            .map(|(x, d)| *x + *d * h)
            .collect(),
    };
    out.tracers.id = base.tracers.id.clone();
    out.tracers.pos = base
        .tracers
        .pos
        .iter()
        .zip(&k.dx_t)
        .map(|(x, d)| *x + *d * h)
        .collect();
    out.tracers.vel = base
        .tracers
        .vel
        .iter()
        .zip(&k.dv_t)
        .map(|(x, d)| *x + *d * h)
        .collect();
}

impl Rk4 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(&mut self, s: &mut State, force: &ForceModel, dt: f64) {
        let k1 = derivative(s, force);
        offset(s, &k1, 0.5 * dt, &mut self.tmp);
        let k2 = derivative(&self.tmp, force);
        offset(s, &k2, 0.5 * dt, &mut self.tmp);
        let k3 = derivative(&self.tmp, force);
        offset(s, &k3, dt, &mut self.tmp);
        let k4 = derivative(&self.tmp, force);
        let w = dt / 6.0;
        let combine = |x: &mut [Vec3], a: &[Vec3], b: &[Vec3], c: &[Vec3], d: &[Vec3]| {
            for i in 0..x.len() {
                x[i] += (a[i] + b[i] * 2.0 + c[i] * 2.0 + d[i]) * w;
            }
        };
        combine(&mut s.massive.pos, &k1.dx_m, &k2.dx_m, &k3.dx_m, &k4.dx_m);
        combine(&mut s.massive.vel, &k1.dv_m, &k2.dv_m, &k3.dv_m, &k4.dv_m);
        combine(&mut s.tracers.pos, &k1.dx_t, &k2.dx_t, &k3.dx_t, &k4.dx_t);
        combine(&mut s.tracers.vel, &k1.dv_t, &k2.dv_t, &k3.dv_t, &k4.dv_t);
        s.step += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::scenario::circular_binary;

    #[test]
    fn leapfrog_cache_matches_fresh_eval() {
        let sc = circular_binary();
        let dt = sc.period / 64.0;
        let mut a = sc.state.clone();
        let mut lf = Leapfrog::new();
        for _ in 0..10 {
            lf.step(&mut a, &sc.force, dt);
        }
        // Same run with the cache dropped every step must give identical bits.
        let mut b = sc.state.clone();
        let mut lf2 = Leapfrog::new();
        for _ in 0..10 {
            lf2.invalidate();
            lf2.step(&mut b, &sc.force, dt);
        }
        assert_eq!(a, b);
        assert_eq!(lf.force_evals, 11);
        assert_eq!(lf2.force_evals, 20);
    }

    #[test]
    fn leapfrog_is_time_reversible() {
        let sc = circular_binary();
        let dt = sc.period / 128.0;
        let mut s = sc.state.clone();
        let mut lf = Leapfrog::new();
        for _ in 0..200 {
            lf.step(&mut s, &sc.force, dt);
        }
        for v in s.massive.vel.iter_mut() {
            *v = -*v;
        }
        lf.invalidate();
        for _ in 0..200 {
            lf.step(&mut s, &sc.force, dt);
        }
        for i in 0..2 {
            assert!((s.massive.pos[i] - sc.state.massive.pos[i]).norm() < 1e-12);
        }
    }
}
