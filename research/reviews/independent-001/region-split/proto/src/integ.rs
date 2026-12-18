//! Direct integration: planet-centred tracers, one moon on a circle of
//! radius 1, fourth-order composition of Wisdom–Holman steps, f64.

use std::f64::consts::PI;

/// Moon on a circle of radius 1. Longitude θ(t) = th0 + np·(t − t0).
#[derive(Clone, Copy, Debug)]
pub struct Moon {
    pub mu: f64,
    pub np: f64,
    pub th0: f64,
    pub t0: f64,
}
impl Moon {
    pub fn new(mu: f64) -> Self {
        Self { mu, np: (1.0 + mu).sqrt(), th0: 0.0, t0: 0.0 }
    }
    pub fn lon(&self, t: f64) -> f64 {
        self.th0 + self.np * (t - self.t0)
    }
    /// Same position at time t, new mass (declared edit semantics).
    pub fn edited(&self, t: f64, mu: f64) -> Self {
        Self { mu, np: (1.0 + mu).sqrt(), th0: self.lon(t), t0: t }
    }
}

#[derive(Clone, Default)]
pub struct Bodies {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub vx: Vec<f64>,
    pub vy: Vec<f64>,
}
impl Bodies {
    pub fn len(&self) -> usize {
        self.x.len()
    }
    pub fn push_polar(&mut self, p: [f64; 4]) {
        let c = to_cart(p);
        self.x.push(c[0]);
        self.y.push(c[1]);
        self.vx.push(c[2]);
        self.vy.push(c[3]);
    }
    pub fn set_polar(&mut self, i: usize, p: [f64; 4]) {
        let c = to_cart(p);
        self.x[i] = c[0];
        self.y[i] = c[1];
        self.vx[i] = c[2];
        self.vy[i] = c[3];
    }
    pub fn cart(&self, i: usize) -> [f64; 4] {
        [self.x[i], self.y[i], self.vx[i], self.vy[i]]
    }
    pub fn polar(&self, i: usize) -> [f64; 4] {
        to_polar(self.cart(i))
    }
}

/// Polar state is (r, θ, ṙ, θ̇).
pub fn to_cart(p: [f64; 4]) -> [f64; 4] {
    let (s, c) = p[1].sin_cos();
    let vt = p[0] * p[3];
    [p[0] * c, p[0] * s, p[2] * c - vt * s, p[2] * s + vt * c]
}
pub fn to_polar(q: [f64; 4]) -> [f64; 4] {
    let r = q[0].hypot(q[1]);
    [r, q[1].atan2(q[0]), (q[0] * q[2] + q[1] * q[3]) / r, (q[0] * q[3] - q[1] * q[2]) / (r * r)]
}

/// Exact two-body drift (GM = 1) of one state by dt, elliptic orbits only.
#[inline]
pub fn kepler_drift(x: &mut f64, y: &mut f64, vx: &mut f64, vy: &mut f64, dt: f64) {
    let r0 = (*x * *x + *y * *y).sqrt();
    let v2 = *vx * *vx + *vy * *vy;
    let inv_a = 2.0 / r0 - v2;
    if !(inv_a > 0.0) {
        *x = f64::NAN;
        return;
    }
    let a = 1.0 / inv_a;
    let n = inv_a * inv_a.sqrt();
    let ec = 1.0 - r0 * inv_a;
    let es = (*x * *vx + *y * *vy) * inv_a.sqrt();
    let dm = n * dt;
    let mut de = dm;
    let (mut s, mut c) = de.sin_cos();
    for _ in 0..12 {
        let f = de - ec * s + es * (1.0 - c) - dm;
        let fp = 1.0 - ec * c + es * s;
        let d = f / fp;
        de -= d;
        let sc = de.sin_cos();
        s = sc.0;
        c = sc.1;
        if d.abs() < 1e-15 * (1.0 + de.abs()) {
            break;
        }
    }
    let r = a * (1.0 - ec * c + es * s);
    let f = 1.0 - a * (1.0 - c) / r0;
    let g = dt - (de - s) / n;
    let fd = -a * a * n * s / (r * r0);
    let gd = 1.0 - a * (1.0 - c) / r;
    let (nx, ny) = (f * *x + g * *vx, f * *y + g * *vy);
    let (nvx, nvy) = (fd * *x + gd * *vx, fd * *y + gd * *vy);
    *x = nx;
    *y = ny;
    *vx = nvx;
    *vy = nvy;
}

const W1: f64 = 1.351_207_191_959_657_8;
const W0: f64 = -1.702_414_383_919_315_5;

fn advance_chunk(x: &mut [f64], y: &mut [f64], vx: &mut [f64], vy: &mut [f64], moon: &Moon, t0: f64, h: f64, nsteps: usize, order4: bool) {
    let mu = moon.mu;
    let kick = |x: &[f64], y: &[f64], vx: &mut [f64], vy: &mut [f64], t: f64, hk: f64| {
        let (s, c) = moon.lon(t).sin_cos();
        for i in 0..x.len() {
            let (dx, dy) = (c - x[i], s - y[i]);
            let d2 = dx * dx + dy * dy;
            let g = mu / (d2 * d2.sqrt());
            vx[i] += hk * (dx * g - mu * c);
            vy[i] += hk * (dy * g - mu * s);
        }
    };
    let subs: &[f64] = if order4 { &[W1, W0, W1] } else { &[1.0] };
    let mut t = t0;
    for _ in 0..nsteps {
        for &w in subs {
            let hs = w * h;
            kick(x, y, vx, vy, t, 0.5 * hs);
            for i in 0..x.len() {
                kepler_drift(&mut x[i], &mut y[i], &mut vx[i], &mut vy[i], hs);
            }
            t += hs;
            kick(x, y, vx, vy, t, 0.5 * hs);
        }
    }
}

/// Advance every body from t0 to t1 with at least `steps_per_2pi` macro
/// steps per 2π of time.
pub fn advance(b: &mut Bodies, moon: &Moon, t0: f64, t1: f64, steps_per_2pi: usize, order4: bool, threads: usize) {
    let n = b.len();
    if n == 0 || t1 <= t0 {
        return;
    }
    let nsteps = (((t1 - t0) / (2.0 * PI / steps_per_2pi as f64)).ceil() as usize).max(1);
    let h = (t1 - t0) / nsteps as f64;
    let chunk = n.div_ceil(threads.max(1));
    std::thread::scope(|sc| {
        let it = b.x.chunks_mut(chunk).zip(b.y.chunks_mut(chunk)).zip(b.vx.chunks_mut(chunk).zip(b.vy.chunks_mut(chunk)));
        for ((x, y), (vx, vy)) in it {
            sc.spawn(move || advance_chunk(x, y, vx, vy, moon, t0, h, nsteps, order4));
        }
    });
}

/// Independent check integrator: classical RK4 on the same equations.
pub fn rk4(q: &mut [f64; 4], moon: &Moon, t0: f64, t1: f64, nsteps: usize) {
    let h = (t1 - t0) / nsteps as f64;
    let f = |q: &[f64; 4], t: f64| {
        let (s, c) = moon.lon(t).sin_cos();
        let r2 = q[0] * q[0] + q[1] * q[1];
        let r3 = r2 * r2.sqrt();
        let (dx, dy) = (c - q[0], s - q[1]);
        let d2 = dx * dx + dy * dy;
        let g = moon.mu / (d2 * d2.sqrt());
        [q[2], q[3], -q[0] / r3 + dx * g - moon.mu * c, -q[1] / r3 + dy * g - moon.mu * s]
    };
    for k in 0..nsteps {
        let t = t0 + k as f64 * h;
        let k1 = f(q, t);
        let mut w = [0.0; 4];
        for i in 0..4 {
            w[i] = q[i] + 0.5 * h * k1[i];
        }
        let k2 = f(&w, t + 0.5 * h);
        for i in 0..4 {
            w[i] = q[i] + 0.5 * h * k2[i];
        }
        let k3 = f(&w, t + 0.5 * h);
        for i in 0..4 {
            w[i] = q[i] + h * k3[i];
        }
        let k4 = f(&w, t + h);
        for i in 0..4 {
            q[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
    }
}
