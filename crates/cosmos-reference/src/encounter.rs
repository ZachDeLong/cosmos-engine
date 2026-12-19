//! Independent CPU f64 close-encounter reference (EXP-033,
//! docs/validation/encounter-protocol.md).
//!
//! The full planar three-body problem — planet, moon and a massless tracer,
//! with the planet and moon integrated numerically as well — advanced by two
//! unrelated adaptive integrators:
//!
//! * [`Method::Bs`] Gragg–Bulirsch–Stoer polynomial extrapolation (primary);
//! * [`Method::Dp`] Dormand–Prince 5(4) with FSAL (second).
//!
//! Nothing here uses the Wisdom–Holman split, the Kepler solver or
//! `TwoBody`: only the force law, the masses and the fixture definitions are
//! shared with the production code. Closest approaches are located by
//! bisection on (r − r_m)·(v − v_m) with the integrator itself.

use cosmos_core::rng::Rng;
use std::f64::consts::{PI, TAU};

/// G·m of the planet and of the moon (G = 1, q = 10⁻⁵).
pub const GM_PLANET: f64 = 1.0;
pub const GM_MOON: f64 = 1e-5;

/// Hill radius of the moon at a = 1: (q/3)^(1/3).
pub fn hill() -> f64 {
    (GM_MOON / (3.0 * GM_PLANET)).cbrt()
}

/// Mean motion of the circular planet–moon pair at separation 1.
pub fn omega() -> f64 {
    (GM_PLANET + GM_MOON).sqrt()
}

pub fn moon_period() -> f64 {
    TAU / omega()
}

/// Escape speed from the moon at distance d.
pub fn v_esc(d: f64) -> f64 {
    (2.0 * GM_MOON / d).sqrt()
}

/// State: planet r (0..2), moon r (2..4), tracer r (4..6), then the three
/// velocities (6..12). Barycentric inertial, planar.
pub type Y = [f64; 12];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sys {
    pub gm_p: f64,
    pub gm_m: f64,
}

impl Sys {
    pub const NOMINAL: Sys = Sys {
        gm_p: GM_PLANET,
        gm_m: GM_MOON,
    };
}

fn deriv(s: &Sys, y: &Y) -> Y {
    let mut o = [0.0; 12];
    o[..6].copy_from_slice(&y[6..12]);
    let (px, py, mx, my, tx, ty) = (y[0], y[1], y[2], y[3], y[4], y[5]);
    // Planet–moon.
    let (dx, dy) = (mx - px, my - py);
    let r2 = dx * dx + dy * dy;
    let i3 = 1.0 / (r2 * r2.sqrt());
    o[6] = s.gm_m * dx * i3;
    o[7] = s.gm_m * dy * i3;
    o[8] = -s.gm_p * dx * i3;
    o[9] = -s.gm_p * dy * i3;
    // Tracer.
    let (ex, ey) = (tx - px, ty - py);
    let e2 = ex * ex + ey * ey;
    let j3 = 1.0 / (e2 * e2.sqrt());
    let mut ax = -s.gm_p * ex * j3;
    let mut ay = -s.gm_p * ey * j3;
    if s.gm_m != 0.0 {
        let (fx, fy) = (tx - mx, ty - my);
        let f2 = fx * fx + fy * fy;
        let k3 = 1.0 / (f2 * f2.sqrt());
        ax -= s.gm_m * fx * k3;
        ay -= s.gm_m * fy * k3;
    }
    o[10] = ax;
    o[11] = ay;
    o
}

/// The same derivative with the tracer slots (4, 5, 10, 11) holding the
/// moon-relative state r_t − r_m, v_t − v_m (EXP-034, revision V1): the moon
/// term and the moon distance need no cancellation.
fn deriv_rel(s: &Sys, y: &Y) -> Y {
    let mut o = [0.0; 12];
    o[..6].copy_from_slice(&y[6..12]);
    let (px, py, mx, my, rx, ry) = (y[0], y[1], y[2], y[3], y[4], y[5]);
    let (dx, dy) = (mx - px, my - py);
    let r2 = dx * dx + dy * dy;
    let i3 = 1.0 / (r2 * r2.sqrt());
    o[6] = s.gm_m * dx * i3;
    o[7] = s.gm_m * dy * i3;
    let (amx, amy) = (-s.gm_p * dx * i3, -s.gm_p * dy * i3);
    o[8] = amx;
    o[9] = amy;
    // Tracer − planet = r' + (moon − planet).
    let (ex, ey) = (rx + dx, ry + dy);
    let e2 = ex * ex + ey * ey;
    let j3 = 1.0 / (e2 * e2.sqrt());
    let mut ax = -s.gm_p * ex * j3;
    let mut ay = -s.gm_p * ey * j3;
    if s.gm_m != 0.0 {
        let f2 = rx * rx + ry * ry;
        let k3 = 1.0 / (f2 * f2.sqrt());
        ax -= s.gm_m * rx * k3;
        ay -= s.gm_m * ry * k3;
    }
    o[10] = ax - amx;
    o[11] = ay - amy;
    o
}

/// Barycentric state → moon-relative tracer slots.
pub fn to_rel(y: &Y) -> Y {
    let mut o = *y;
    o[4] -= y[2];
    o[5] -= y[3];
    o[10] -= y[8];
    o[11] -= y[9];
    o
}

/// Moon-relative tracer slots → barycentric state.
pub fn from_rel(y: &Y) -> Y {
    let mut o = *y;
    o[4] += y[2];
    o[5] += y[3];
    o[10] += y[8];
    o[11] += y[9];
    o
}

fn axpy(y: &Y, a: f64, x: &Y) -> Y {
    let mut o = *y;
    for i in 0..12 {
        o[i] += a * x[i];
    }
    o
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    Bs {
        tol: f64,
    },
    Dp {
        tol: f64,
    },
    /// Six-stage Gauss–Legendre collocation, order 12, with step-doubling
    /// error control (EXP-036 W1).
    Gl {
        tol: f64,
    },
}

impl Method {
    pub fn label(&self) -> String {
        match self {
            Method::Bs { tol } => format!("BS {tol:.0e}"),
            Method::Dp { tol } => format!("DP5 {tol:.0e}"),
            Method::Gl { tol } => format!("GL12 {tol:.0e}"),
        }
    }
    fn tol(&self) -> f64 {
        match self {
            Method::Bs { tol } | Method::Dp { tol } | Method::Gl { tol } => *tol,
        }
    }
}

/// Error scale: absolute where the component is small, relative where it
/// is large.
fn err_norm_max(tol: f64, y0: &Y, y1: &Y, e: &Y) -> f64 {
    let mut m = 0.0f64;
    for i in 0..12 {
        let sc = tol * (1.0 + y0[i].abs().max(y1[i].abs()));
        m = m.max((e[i] / sc).abs());
    }
    m
}

fn err_norm_rms(tol: f64, y0: &Y, y1: &Y, e: &Y) -> f64 {
    let mut s = 0.0;
    for i in 0..12 {
        let sc = tol * (1.0 + y0[i].abs().max(y1[i].abs()));
        s += (e[i] / sc).powi(2);
    }
    (s / 12.0).sqrt()
}

const BS_SEQ: [usize; 8] = [2, 4, 6, 8, 10, 12, 14, 16];
const H_MAX: f64 = 0.25;

/// Adaptive integrator state: the step-size guess and work counters.
#[derive(Clone, Debug)]
pub struct Integrator {
    pub sys: Sys,
    pub method: Method,
    pub h: f64,
    pub steps: u64,
    pub rejects: u64,
    pub fevals: u64,
    /// Set when the step size underflowed: (time, moon distance). The
    /// integration stops there; the state returned is the last accepted one.
    pub failed: Option<(f64, f64)>,
    /// Tracer slots are moon-relative (EXP-034) instead of barycentric.
    pub relative: bool,
    fsal: Option<(Y, Y)>,
}

impl Integrator {
    pub fn new(sys: Sys, method: Method) -> Self {
        Integrator {
            sys,
            method,
            h: 1e-3,
            steps: 0,
            rejects: 0,
            fevals: 0,
            failed: None,
            relative: false,
            fsal: None,
        }
    }

    /// Integrator whose states carry moon-relative tracer slots.
    pub fn new_relative(sys: Sys, method: Method) -> Self {
        let mut i = Self::new(sys, method);
        i.relative = true;
        i
    }

    fn f(&mut self, y: &Y) -> Y {
        self.fevals += 1;
        if self.relative {
            deriv_rel(&self.sys, y)
        } else {
            deriv(&self.sys, y)
        }
    }

    fn midpoint(&mut self, y: &Y, big_h: f64, n: usize) -> Y {
        let h = big_h / n as f64;
        let mut z0 = *y;
        let f0 = self.f(&z0);
        let mut z1 = axpy(&z0, h, &f0);
        for _ in 1..n {
            let f1 = self.f(&z1);
            let z2 = axpy(&z0, 2.0 * h, &f1);
            z0 = z1;
            z1 = z2;
        }
        let fz = self.f(&z1);
        let mut o = [0.0; 12];
        for i in 0..12 {
            o[i] = 0.5 * (z1[i] + z0[i] + h * fz[i]);
        }
        o
    }

    /// One Bulirsch–Stoer step: Ok((y_new, h_next)) or Err(h_retry).
    fn try_bs(&mut self, y: &Y, big_h: f64, tol: f64) -> Result<(Y, f64), f64> {
        let mut t: Vec<Vec<Y>> = Vec::with_capacity(BS_SEQ.len());
        let mut last_err = f64::INFINITY;
        for k in 0..BS_SEQ.len() {
            let yk = self.midpoint(y, big_h, BS_SEQ[k]);
            let mut row = vec![yk];
            for j in 1..=k {
                let r = (BS_SEQ[k] as f64 / BS_SEQ[k - j] as f64).powi(2);
                let prev = &row[j - 1];
                let up = &t[k - 1][j - 1];
                let mut v = [0.0; 12];
                for i in 0..12 {
                    v[i] = prev[i] + (prev[i] - up[i]) / (r - 1.0);
                }
                row.push(v);
            }
            if k >= 1 {
                let mut e = [0.0; 12];
                for i in 0..12 {
                    e[i] = row[k][i] - row[k - 1][i];
                }
                let err = err_norm_max(tol, y, &row[k], &e);
                last_err = err;
                if err <= 1.0 {
                    let fac = if err == 0.0 {
                        4.0
                    } else {
                        (0.94 * (0.65 / err).powf(1.0 / (2.0 * k as f64 + 1.0))).clamp(0.25, 4.0)
                    };
                    return Ok((row[k], big_h * fac));
                }
            }
            t.push(row);
        }
        let k = BS_SEQ.len() - 1;
        let fac = (0.94 * (0.65 / last_err).powf(1.0 / (2.0 * k as f64 + 1.0))).clamp(0.1, 0.5);
        Err(big_h * fac)
    }

    /// One Dormand–Prince 5(4) step with first-same-as-last reuse.
    fn try_dp(&mut self, y: &Y, h: f64, tol: f64) -> Result<(Y, f64), f64> {
        let k1 = match self.fsal {
            Some((yy, k)) if yy == *y => k,
            _ => self.f(y),
        };
        let k2 = self.f(&axpy(y, h / 5.0, &k1));
        let mut s = *y;
        for i in 0..12 {
            s[i] += h * (3.0 / 40.0 * k1[i] + 9.0 / 40.0 * k2[i]);
        }
        let k3 = self.f(&s);
        let mut s = *y;
        for i in 0..12 {
            s[i] += h * (44.0 / 45.0 * k1[i] - 56.0 / 15.0 * k2[i] + 32.0 / 9.0 * k3[i]);
        }
        let k4 = self.f(&s);
        let mut s = *y;
        for i in 0..12 {
            s[i] += h
                * (19372.0 / 6561.0 * k1[i] - 25360.0 / 2187.0 * k2[i] + 64448.0 / 6561.0 * k3[i]
                    - 212.0 / 729.0 * k4[i]);
        }
        let k5 = self.f(&s);
        let mut s = *y;
        for i in 0..12 {
            s[i] += h
                * (9017.0 / 3168.0 * k1[i] - 355.0 / 33.0 * k2[i]
                    + 46732.0 / 5247.0 * k3[i]
                    + 49.0 / 176.0 * k4[i]
                    - 5103.0 / 18656.0 * k5[i]);
        }
        let k6 = self.f(&s);
        let mut yn = *y;
        for i in 0..12 {
            yn[i] += h
                * (35.0 / 384.0 * k1[i] + 500.0 / 1113.0 * k3[i] + 125.0 / 192.0 * k4[i]
                    - 2187.0 / 6784.0 * k5[i]
                    + 11.0 / 84.0 * k6[i]);
        }
        let k7 = self.f(&yn);
        let mut e = [0.0; 12];
        for i in 0..12 {
            e[i] = h
                * (71.0 / 57600.0 * k1[i] - 71.0 / 16695.0 * k3[i] + 71.0 / 1920.0 * k4[i]
                    - 17253.0 / 339200.0 * k5[i]
                    + 22.0 / 525.0 * k6[i]
                    - 1.0 / 40.0 * k7[i]);
        }
        let err = err_norm_rms(tol, y, &yn, &e);
        if err <= 1.0 {
            self.fsal = Some((yn, k7));
            let fac = if err == 0.0 {
                5.0
            } else {
                (0.9 * err.powf(-0.2)).clamp(0.2, 5.0)
            };
            Ok((yn, h * fac))
        } else {
            Err(h * (0.9 * err.powf(-0.2)).clamp(0.1, 0.5))
        }
    }

    fn try_step(&mut self, y: &Y, h: f64) -> Result<(Y, f64), f64> {
        let tol = self.method.tol();
        match self.method {
            Method::Bs { .. } => self.try_bs(y, h, tol),
            Method::Dp { .. } => self.try_dp(y, h, tol),
            Method::Gl { .. } => self.try_gl(y, h, tol),
        }
    }

    /// Integrate from (t0, y0) to t1 (either direction), calling `obs`
    /// after every accepted step. The last step lands exactly on t1.
    pub fn integrate(&mut self, t0: f64, y0: &Y, t1: f64, obs: &mut dyn FnMut(f64, &Y)) -> Y {
        self.integrate_ctl(t0, y0, t1, &mut |t, y| {
            obs(t, y);
            false
        })
        .1
    }

    /// As [`Integrator::integrate`], but `obs` may stop the integration by
    /// returning true. Returns (time reached, state, stopped).
    pub fn integrate_ctl(
        &mut self,
        t0: f64,
        y0: &Y,
        t1: f64,
        obs: &mut dyn FnMut(f64, &Y) -> bool,
    ) -> (f64, Y, bool) {
        let dir = if t1 >= t0 { 1.0 } else { -1.0 };
        let mut t = t0;
        let mut y = *y0;
        let mut h = self.h.abs().min(H_MAX) * dir;
        if h == 0.0 {
            h = 1e-3 * dir;
        }
        let mut stopped = false;
        while (t1 - t) * dir > 0.0 {
            let last = (t + h - t1) * dir >= 0.0;
            let hs = if last { t1 - t } else { h };
            match self.try_step(&y, hs) {
                Ok((yn, hn)) => {
                    t = if last { t1 } else { t + hs };
                    y = yn;
                    self.steps += 1;
                    if obs(t, &y) {
                        stopped = true;
                        if !last || hn.abs() < h.abs() {
                            h = hn.abs().min(H_MAX) * dir;
                        }
                        break;
                    }
                    if !last || hn.abs() < h.abs() {
                        h = hn.abs().min(H_MAX) * dir;
                    }
                }
                Err(hr) => {
                    self.rejects += 1;
                    h = hr;
                    if h.abs() <= 1e-14 {
                        self.failed = Some((
                            t,
                            tm(&y, self.relative).0[0].hypot(tm(&y, self.relative).0[1]),
                        ));
                        break;
                    }
                }
            }
        }
        self.h = h;
        (t, y, stopped)
    }

    /// One collocation solve of the 6-stage Gauss–Legendre method:
    /// Some(y_new), or None if the stage iteration did not converge.
    fn gl_solve(&mut self, y: &Y, h: f64, tol: f64) -> Option<Y> {
        let g = gl_tableau();
        let f0 = self.f(y);
        let mut z = [[0.0; 12]; GL_S];
        for (i, zi) in z.iter_mut().enumerate() {
            for k in 0..12 {
                zi[k] = g.c[i] * h * f0[k];
            }
        }
        let mut fz = [[0.0; 12]; GL_S];
        let mut prev = f64::INFINITY;
        let mut converged = false;
        for _ in 0..GL_SWEEPS {
            for i in 0..GL_S {
                let mut yi = *y;
                for k in 0..12 {
                    yi[k] += z[i][k];
                }
                fz[i] = self.f(&yi);
            }
            let mut inc = 0.0f64;
            for i in 0..GL_S {
                for k in 0..12 {
                    let mut acc = 0.0;
                    for j in 0..GL_S {
                        acc += g.a[i][j] * fz[j][k];
                    }
                    let zn = h * acc;
                    inc = inc.max((zn - z[i][k]).abs() / (1.0 + y[k].abs()));
                    z[i][k] = zn;
                }
            }
            if inc <= 1e-3 * tol || (inc >= prev && inc <= 1e-1 * tol) {
                converged = true;
                break;
            }
            prev = inc;
        }
        if !converged {
            return None;
        }
        for i in 0..GL_S {
            let mut yi = *y;
            for k in 0..12 {
                yi[k] += z[i][k];
            }
            fz[i] = self.f(&yi);
        }
        let mut yn = *y;
        for k in 0..12 {
            let mut acc = 0.0;
            for j in 0..GL_S {
                acc += g.b[j] * fz[j][k];
            }
            yn[k] += h * acc;
        }
        Some(yn)
    }

    /// One Gauss–Legendre step with step-doubling error control.
    fn try_gl(&mut self, y: &Y, h: f64, tol: f64) -> Result<(Y, f64), f64> {
        let full = self.gl_solve(y, h, tol);
        let half = self
            .gl_solve(y, 0.5 * h, tol)
            .and_then(|m| self.gl_solve(&m, 0.5 * h, tol));
        let (Some(full), Some(half)) = (full, half) else {
            return Err(0.5 * h);
        };
        let mut e = [0.0; 12];
        let p = (1u64 << (2 * GL_S)) as f64 - 1.0;
        for k in 0..12 {
            e[k] = (half[k] - full[k]) / p;
        }
        let err = err_norm_max(tol, y, &half, &e);
        let ex = -1.0 / (2.0 * GL_S as f64 + 1.0);
        if err <= 1.0 {
            let fac = if err == 0.0 {
                4.0
            } else {
                (0.9 * err.powf(ex)).clamp(0.2, 4.0)
            };
            Ok((half, h * fac))
        } else {
            Err(h * (0.9 * err.powf(ex)).clamp(0.1, 0.5))
        }
    }
}

// ------------------------------------------------------ Gauss–Legendre

const GL_S: usize = 6;
const GL_SWEEPS: usize = 60;

/// Butcher tableau of the s-stage Gauss–Legendre collocation method.
pub struct GlTableau {
    pub c: [f64; GL_S],
    pub a: [[f64; GL_S]; GL_S],
    pub b: [f64; GL_S],
}

/// Nodes are the roots of the shifted Legendre polynomial (Newton on the
/// three-term recurrence), b the Gauss weights 1/((1 − x²)·P′(x)²), and
/// a_ij = ∫₀^{c_i} L_j by the same Gauss rule on [0, c_i], which is exact
/// for the degree-5 Lagrange basis L_j evaluated in product form.
pub fn gl_tableau() -> &'static GlTableau {
    static T: std::sync::OnceLock<GlTableau> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let n = GL_S;
        let mut nodes = [(0.0, 0.0); GL_S];
        for (i, nd) in nodes.iter_mut().enumerate() {
            let mut z = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut dp = 1.0;
            for _ in 0..100 {
                let (mut p0, mut p1) = (1.0, z);
                for k in 2..=n {
                    let p2 = ((2 * k - 1) as f64 * z * p1 - (k - 1) as f64 * p0) / k as f64;
                    p0 = p1;
                    p1 = p2;
                }
                dp = n as f64 * (z * p1 - p0) / (z * z - 1.0);
                let dz = p1 / dp;
                z -= dz;
                if dz.abs() < 1e-17 {
                    break;
                }
            }
            // Map [−1, 1] → [0, 1]: node (1 + x)/2, weight 1/((1 − x²) P′²).
            *nd = (0.5 * (1.0 + z), 1.0 / ((1.0 - z * z) * dp * dp));
        }
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let c: [f64; GL_S] = std::array::from_fn(|i| nodes[i].0);
        let b: [f64; GL_S] = std::array::from_fn(|i| nodes[i].1);
        let lagrange = |j: usize, x: f64| {
            (0..n)
                .filter(|&m| m != j)
                .map(|m| (x - c[m]) / (c[j] - c[m]))
                .product::<f64>()
        };
        let a: [[f64; GL_S]; GL_S] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                c[i] * (0..n).map(|k| b[k] * lagrange(j, c[i] * c[k])).sum::<f64>()
            })
        });
        GlTableau { c, a, b }
    })
}

// --------------------------------------------------------------- geometry

/// Tracer relative to the moon: (Δr, Δv).
fn rel_moon(y: &Y) -> ([f64; 2], [f64; 2]) {
    ([y[4] - y[2], y[5] - y[3]], [y[10] - y[8], y[11] - y[9]])
}

pub fn moon_distance(y: &Y) -> f64 {
    let (r, _) = rel_moon(y);
    r[0].hypot(r[1])
}

/// Tracer relative to the moon in either frame.
fn tm(y: &Y, relative: bool) -> ([f64; 2], [f64; 2]) {
    if relative {
        ([y[4], y[5]], [y[10], y[11]])
    } else {
        rel_moon(y)
    }
}

fn radial_rate(y: &Y, relative: bool) -> f64 {
    let (r, v) = tm(y, relative);
    r[0] * v[0] + r[1] * v[1]
}

fn distance(y: &Y, relative: bool) -> f64 {
    let (r, _) = tm(y, relative);
    r[0].hypot(r[1])
}

/// Planet-centred osculating (a, e) of the tracer, μ = G·m_planet.
pub fn elements(gm_p: f64, y: &Y) -> (f64, f64) {
    let (rx, ry) = (y[4] - y[0], y[5] - y[1]);
    let (vx, vy) = (y[10] - y[6], y[11] - y[7]);
    let r = rx.hypot(ry);
    let v2 = vx * vx + vy * vy;
    let a = 1.0 / (2.0 / r - v2 / gm_p);
    let rv = rx * vx + ry * vy;
    let ex = ((v2 - gm_p / r) * rx - rv * vx) / gm_p;
    let ey = ((v2 - gm_p / r) * ry - rv * vy) / gm_p;
    (a, ex.hypot(ey))
}

/// Jacobi constant of the tracer for a circular pair rotating at Ω.
pub fn jacobi(s: &Sys, om: f64, y: &Y) -> f64 {
    let (x, yy, vx, vy) = (y[4], y[5], y[10], y[11]);
    let dp = (x - y[0]).hypot(yy - y[1]);
    let dm = (x - y[2]).hypot(yy - y[3]);
    let mut c = 2.0 * om * (x * vy - yy * vx) - (vx * vx + vy * vy) + 2.0 * s.gm_p / dp;
    if s.gm_m != 0.0 {
        c += 2.0 * s.gm_m / dm;
    }
    c
}

/// Moon-relative velocity direction (radians).
fn rel_vel_angle(y: &Y) -> f64 {
    let (_, v) = rel_moon(y);
    v[1].atan2(v[0])
}

// --------------------------------------------------------------- fixtures

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    G,
    C,
    F,
    R,
    S,
    X,
    /// Designed passes against an absorbing moon surface (EXP-036).
    H,
    /// The S geometry with an absorbing moon surface.
    Hs,
    /// The R chaotic ensemble with an absorbing moon surface.
    Hr,
}

impl Family {
    pub fn name(&self) -> &'static str {
        match self {
            Family::G => "G",
            Family::C => "C",
            Family::F => "F",
            Family::R => "R",
            Family::S => "S",
            Family::X => "X",
            Family::H => "H",
            Family::Hs => "HS",
            Family::Hr => "HR",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Fixture {
    pub id: String,
    pub family: Family,
    pub sys: Sys,
    pub y0: Y,
    pub duration: f64,
    /// Circular planet–moon pair (a Jacobi constant exists).
    pub circular: bool,
    /// Chaotic ensemble member: compared only as a distribution.
    pub chaotic: bool,
    /// In the reference subsample (S family; true elsewhere).
    pub reference: bool,
    /// Designed state at time t_c of the window (C, F).
    pub design: Option<(f64, Y)>,
    /// Designed closest approach and relative speed (C, F).
    pub designed_d: Option<f64>,
    pub designed_v: Option<f64>,
    /// Physical moon radius (ADR-026); 0 is a point mass. A tracer whose
    /// moon distance reaches it is absorbed.
    pub radius: f64,
    /// Designed moon-relative state (ρ, v_ρ) at t_c, exact (EXP-036 W2).
    pub design_rel: Option<[f64; 4]>,
}

impl Fixture {
    /// The same fixture with a massless point-mass moon (control).
    pub fn control(&self) -> Fixture {
        let mut f = self.clone();
        f.sys.gm_m = 0.0;
        f.radius = 0.0;
        f.id = format!("{} control", self.id);
        f
    }
}

/// Circular planet–moon pair at separation 1, moon at longitude 0.
fn circular_pair() -> Y {
    let q = GM_MOON / (GM_PLANET + GM_MOON);
    let om = omega();
    let mut y = [0.0; 12];
    y[0] = -q;
    y[2] = 1.0 - q;
    y[7] = -om * q;
    y[9] = om * (1.0 - q);
    y
}

/// Pair at pericentre of an orbit with semi-major axis 1 and eccentricity e.
fn eccentric_pair(e: f64) -> Y {
    let q = GM_MOON / (GM_PLANET + GM_MOON);
    let r = 1.0 - e;
    let v = ((GM_PLANET + GM_MOON) * (1.0 + e) / r).sqrt();
    let mut y = [0.0; 12];
    y[0] = -q * r;
    y[2] = (1.0 - q) * r;
    y[7] = -q * v;
    y[9] = (1.0 - q) * v;
    y
}

/// Put the tracer on a circular planet-centred orbit of radius a at
/// longitude φ (planet frame).
fn with_circular_tracer(mut y: Y, a: f64, phi: f64) -> Y {
    let v = (GM_PLANET / a).sqrt();
    y[4] = y[0] + a * phi.cos();
    y[5] = y[1] + a * phi.sin();
    y[10] = y[6] - v * phi.sin();
    y[11] = y[7] + v * phi.cos();
    y
}

pub(crate) fn n_kepler(a: f64) -> f64 {
    (GM_PLANET / (a * a * a)).sqrt()
}

pub(crate) fn t_syn(a: f64) -> f64 {
    TAU / (n_kepler(a) - omega()).abs()
}

pub(crate) fn shear_fixture(
    id: String,
    family: Family,
    b: f64,
    phi: f64,
    duration: Option<f64>,
) -> Fixture {
    let a = 1.0 + b * hill();
    Fixture {
        id,
        family,
        sys: Sys::NOMINAL,
        y0: with_circular_tracer(circular_pair(), a, phi),
        duration: duration.unwrap_or_else(|| t_syn(a)),
        circular: true,
        chaotic: false,
        reference: true,
        design: None,
        designed_d: None,
        designed_v: None,
        radius: 0.0,
        design_rel: None,
    }
}

/// Designed encounter: at t = 0 the tracer is at the moon + d·r̂ with
/// moon-relative velocity s·v·θ̂; the fixture starts `back` time units
/// earlier (reference backward integration) and lasts 2·back.
fn designed(id: String, family: Family, d: f64, v: f64, s: f64, back: f64) -> Fixture {
    let mut yc = circular_pair();
    // r̂ = +x (moon direction from the planet), θ̂ = +y.
    yc[4] = yc[2] + d;
    yc[5] = yc[3];
    yc[10] = yc[8];
    yc[11] = yc[9] + s * v;
    let mut integ = Integrator::new(Sys::NOMINAL, Method::Bs { tol: 1e-14 });
    let y0 = integ.integrate(0.0, &yc, -back, &mut |_, _| {});
    Fixture {
        id,
        family,
        sys: Sys::NOMINAL,
        y0,
        duration: 2.0 * back,
        circular: true,
        chaotic: false,
        reference: true,
        design: Some((back, yc)),
        designed_d: Some(d),
        designed_v: Some(v),
        radius: 0.0,
        design_rel: None,
    }
}

/// Designed encounter built in moon-relative coordinates (EXP-036 W2): the
/// state at t_c is exactly ρ = d·r̂, v_ρ = s·v·θ̂, and the backward
/// integration uses the moon-relative BS 10⁻¹⁴ integrator.
pub(crate) fn designed_rel(
    id: String,
    family: Family,
    d: f64,
    v: f64,
    s: f64,
    back: f64,
) -> Fixture {
    let mut yr = circular_pair();
    yr[4] = d;
    yr[5] = 0.0;
    yr[10] = 0.0;
    yr[11] = s * v;
    let mut integ = Integrator::new_relative(Sys::NOMINAL, Method::Bs { tol: 1e-14 });
    let y0 = from_rel(&integ.integrate(0.0, &yr, -back, &mut |_, _| {}));
    Fixture {
        id,
        family,
        sys: Sys::NOMINAL,
        y0,
        duration: 2.0 * back,
        circular: true,
        chaotic: false,
        reference: true,
        design: Some((back, from_rel(&yr))),
        designed_d: Some(d),
        designed_v: Some(v),
        radius: 0.0,
        design_rel: Some([d, 0.0, 0.0, s * v]),
    }
}

/// Every EXP-033 fixture, in protocol order. S has all 4,096 tracers with
/// `reference` set on every 16th.
pub fn fixtures() -> Vec<Fixture> {
    let rh = hill();
    let mut v = Vec::new();
    for b in [1.8, 2.0, 2.2, 2.5, 3.0, 4.0, 6.0] {
        for sgn in [1.0, -1.0] {
            v.push(shear_fixture(
                format!("G b={:+.1}", sgn * b),
                Family::G,
                sgn * b,
                PI,
                None,
            ));
        }
    }
    for d in [1.0, 0.5, 0.2, 0.1, 0.05] {
        for k in [1.2, 3.0] {
            for s in [1.0, -1.0] {
                v.push(designed(
                    format!("C d={d} κ={k} s={:+}", s as i32),
                    Family::C,
                    d * rh,
                    k * v_esc(d * rh),
                    s,
                    30.0,
                ));
            }
        }
    }
    for vr in [0.1, 0.3] {
        for d in [0.2, 0.5, 1.0, 2.0] {
            v.push(designed(
                format!("F v={vr} d={d}"),
                Family::F,
                d * rh,
                vr,
                1.0,
                10.0,
            ));
        }
    }
    let t_r = 2000.0 * moon_period();
    for b in [0.5, 1.0] {
        v.push(shear_fixture(
            format!("R horseshoe b={b}"),
            Family::R,
            b,
            PI,
            Some(t_r),
        ));
    }
    for k in 0..32 {
        let mut f = shear_fixture(
            format!("R chaotic k={k}"),
            Family::R,
            2.0,
            PI + 0.01 * k as f64,
            Some(t_r),
        );
        f.chaotic = true;
        v.push(f);
    }
    let mut rng = Rng::new(33);
    let mut k = 0;
    while k < 4096 {
        let b = rng.range(-4.0, 4.0);
        if b.abs() < 0.3 {
            continue;
        }
        let a = 1.0 + b * rh;
        let phi = -(n_kepler(a) - omega()) * 50.0;
        let mut f = shear_fixture(format!("S {k}"), Family::S, b, phi, Some(100.0));
        f.reference = k % 16 == 0;
        v.push(f);
        k += 1;
    }
    let mut rng = Rng::new(34);
    let pair = eccentric_pair(0.15);
    for k in 0..256 {
        let a = rng.range(0.80, 0.95);
        let phi = rng.range(0.0, TAU);
        v.push(Fixture {
            id: format!("X {k}"),
            family: Family::X,
            sys: Sys::NOMINAL,
            y0: with_circular_tracer(pair, a, phi),
            duration: 5.0 * moon_period(),
            circular: false,
            chaotic: false,
            reference: true,
            design: None,
            designed_d: None,
            designed_v: None,
            radius: 0.0,
            design_rel: None,
        });
    }
    v
}

/// Exploratory pilot fixtures for EXP-037 parameter choice, disjoint from
/// every EXP-033/036 fixture: other impact parameters, distances, speeds,
/// radii and RNG seeds. Families reuse the G/C/F/S/H codes; `reference` marks
/// the S-like reference subsample.
pub fn pilot_fixtures() -> Vec<Fixture> {
    let rh = hill();
    let mut v = Vec::new();
    for b in [1.9, 2.7, 3.5] {
        for sgn in [1.0, -1.0] {
            v.push(shear_fixture(
                format!("P-G b={:+.1}", sgn * b),
                Family::G,
                sgn * b,
                PI,
                None,
            ));
        }
    }
    for d in [0.7, 0.3, 0.07] {
        for k in [1.5, 2.2] {
            for s in [1.0, -1.0] {
                v.push(designed_rel(
                    format!("P-C d={d} κ={k} s={:+}", s as i32),
                    Family::C,
                    d * rh,
                    k * v_esc(d * rh),
                    s,
                    20.0,
                ));
            }
        }
    }
    for vr in [0.15, 0.25] {
        for d in [0.3, 0.8] {
            v.push(designed_rel(
                format!("P-F v={vr} d={d}"),
                Family::F,
                d * rh,
                vr,
                1.0,
                10.0,
            ));
        }
    }
    for (delta, k) in [(-0.2, 2.0), (0.05, 2.0), (-0.05, 1.3), (0.2, 1.3)] {
        let r = 0.2 * rh;
        let d = r * (1.0 + delta);
        let mut f = designed_rel(
            format!("P-H R=0.2 δ={delta:+} κ={k}"),
            Family::H,
            d,
            k * v_esc(d),
            1.0,
            10.0,
        );
        f.radius = r;
        v.push(f);
    }
    for (seed, fam, radius, prefix) in [
        (133u64, Family::S, 0.0, "P-S"),
        (134, Family::Hs, 0.3 * rh, "P-HS"),
    ] {
        let mut rng = Rng::new(seed);
        let mut k = 0;
        while k < 512 {
            let b = rng.range(-4.0, 4.0);
            if b.abs() < 0.3 {
                continue;
            }
            let a = 1.0 + b * rh;
            let phi = -(n_kepler(a) - omega()) * 50.0;
            let mut f = shear_fixture(format!("{prefix} {k}"), fam, b, phi, Some(100.0));
            f.reference = k % 8 == 0;
            f.radius = radius;
            v.push(f);
            k += 1;
        }
    }
    v
}

/// Near-grazing passes about a sphere of radius `r` (EXP-040 Part C): the
/// designed moon-relative periapse is exactly r·(1 + δ) at t_c, with
/// δ ∈ {−10⁻², −10⁻⁴, +10⁻⁴, +10⁻²}, speed ∈ {0.05, 0.3}, s = ±1 and
/// three phases of t_c within a 16-step-per-inner-orbit step.
pub fn near_graze_fixtures(r: f64) -> Vec<Fixture> {
    let mut v = Vec::new();
    for delta in [-1e-2, -1e-4, 1e-4, 1e-2] {
        for speed in [0.05, 0.3] {
            for s in [1.0, -1.0] {
                for back in [3.0, 3.05, 3.1] {
                    v.push(designed_rel(
                        format!("NG δ={delta:+e} v={speed} s={:+} t_c={back}", s as i32),
                        Family::H,
                        r * (1.0 + delta),
                        speed,
                        s,
                        back,
                    ));
                }
            }
        }
    }
    v
}

/// EXP-042's unseen confirmation fixtures, never run before the
/// confirmatory run:
///
/// - "U-S k": 4,096 point-mass shear tracers from S's generator with the
///   new seed 20261218 (every 16th marked `reference`);
/// - "U-D …": 108 designed point-mass passes whose moon-relative periapse is
///   q·r_H, q ∈ {10⁻², …, 10⁻⁷}, at κ ∈ {1.05, 1.5, 3} times the escape
///   speed there, s = ±1, and three phases of the periapse within a step.
pub fn confirm_fixtures() -> Vec<Fixture> {
    let rh = hill();
    let mut v = Vec::new();
    let mut rng = Rng::new(20261218);
    let mut k = 0;
    while k < 4096 {
        let b = rng.range(-4.0, 4.0);
        if b.abs() < 0.3 {
            continue;
        }
        let a = 1.0 + b * rh;
        let phi = -(n_kepler(a) - omega()) * 50.0;
        let mut f = shear_fixture(format!("U-S {k}"), Family::S, b, phi, Some(100.0));
        f.reference = k % 16 == 0;
        v.push(f);
        k += 1;
    }
    for q in [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7] {
        for kappa in [1.05, 1.5, 3.0] {
            for s in [1.0, -1.0] {
                for back in [3.0, 3.05, 3.1] {
                    let d = q * rh;
                    v.push(designed_rel(
                        format!("U-D q={q:e} κ={kappa} s={:+} t_c={back}", s as i32),
                        Family::C,
                        d,
                        kappa * v_esc(d),
                        s,
                        back,
                    ));
                }
            }
        }
    }
    v
}

/// Every EXP-036 fixture: G, R, S and X exactly as in [`fixtures`]; C and F
/// rebuilt in moon-relative coordinates (W2); and the absorbing-surface
/// families H, HS and HR (W4).
pub fn fixtures_v3() -> Vec<Fixture> {
    let rh = hill();
    let mut v: Vec<Fixture> = Vec::new();
    for f in fixtures() {
        match f.family {
            Family::C => {
                let (d, vv) = (f.designed_d.unwrap(), f.designed_v.unwrap());
                let s = f.design.unwrap().1[11] - f.design.unwrap().1[9];
                v.push(designed_rel(
                    f.id.clone(),
                    Family::C,
                    d,
                    vv,
                    s.signum(),
                    30.0,
                ));
            }
            Family::F => {
                let (d, vv) = (f.designed_d.unwrap(), f.designed_v.unwrap());
                v.push(designed_rel(f.id.clone(), Family::F, d, vv, 1.0, 10.0));
            }
            _ => v.push(f),
        }
    }
    for r in [0.05, 0.5] {
        for delta in [-0.5, -0.01, 0.01, 0.5] {
            for (label, k, escape) in [
                ("κ=1.2", 1.2, true),
                ("κ=3", 3.0, true),
                ("v=0.3", 0.3, false),
            ] {
                for s in [1.0, -1.0] {
                    let d = r * rh * (1.0 + delta);
                    let vv = if escape { k * v_esc(d) } else { k };
                    let mut f = designed_rel(
                        format!("H R={r} δ={delta:+} {label} s={:+}", s as i32),
                        Family::H,
                        d,
                        vv,
                        s,
                        10.0,
                    );
                    f.radius = r * rh;
                    v.push(f);
                }
            }
        }
    }
    let base = fixtures();
    for f in base.iter().filter(|f| f.family == Family::S) {
        let mut g = f.clone();
        g.family = Family::Hs;
        g.id = f.id.replacen("S ", "HS ", 1);
        g.radius = 0.5 * rh;
        v.push(g);
    }
    for f in base.iter().filter(|f| f.family == Family::R && f.chaotic) {
        let mut g = f.clone();
        g.family = Family::Hr;
        g.id = f.id.replacen("R chaotic", "HR", 1);
        g.radius = 0.5 * rh;
        v.push(g);
    }
    v
}

// ------------------------------------------------------------- reference

/// A local minimum of the tracer–moon distance: (time, distance).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub t: f64,
    pub d: f64,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub method: Method,
    /// Minima of the moon distance below `radius` (3 r_H).
    pub events: Vec<Event>,
    pub y_end: Y,
    pub a0: f64,
    pub e0: f64,
    pub da: f64,
    pub de: f64,
    /// Angle between moon-relative velocity at start and end (radians,
    /// wrapped to [0, π]).
    pub deflection: f64,
    /// Relative Jacobi change over the window (circular pair only).
    pub jacobi_rel: Option<f64>,
    /// Max relative error of the tracer state at the design time (C, F).
    pub design_err: Option<f64>,
    /// Integration failure (step-size underflow): (time, moon distance).
    pub failure: Option<(f64, f64)>,
    /// Moon-relative velocity at the sample time, if one was requested.
    pub sample_v: Option<[f64; 2]>,
    /// Moon–planet separation error against the circular orbit (max over
    /// the window, circular pair only).
    pub pair_err: Option<f64>,
    pub steps: u64,
    pub fevals: u64,
    /// Absorption by the moon surface (fixtures with a radius): the window
    /// ends at the hit, and Δa, Δe, Jacobi and the end state refer to it.
    pub absorbed: Option<Hit>,
    /// Moon-relative velocity at the two window times, if requested.
    pub window_v: Option<([f64; 2], [f64; 2])>,
    /// Design-time error in the moon-relative norm (C, F, H built with W2).
    pub design_err_rel: Option<f64>,
}

/// First crossing of the moon surface: time, hit angle of r_t − r_m
/// (inertial, radians) and impact speed |v_t − v_m|.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub psi: f64,
    pub v: f64,
}

fn refine_min(sys: Sys, method: Method, rel: bool, t_a: f64, y_a: &Y, t_b: f64) -> (f64, Y) {
    // Bisection on the radial rate g(t) = (r − r_m)·(v − v_m): g(t_a) < 0 ≤ g(t_b).
    let (mut lo, mut hi) = (t_a, t_b);
    let mut y_lo = *y_a;
    let mut t_lo_abs = t_a;
    for _ in 0..200 {
        if hi - lo <= 1e-13 * (1.0 + hi.abs()) {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let mut integ = Integrator::new(sys, method);
        integ.relative = rel;
        integ.h = (mid - t_lo_abs).abs().max(1e-12);
        let ym = integ.integrate(t_lo_abs, &y_lo, mid, &mut |_, _| {});
        if radial_rate(&ym, rel) < 0.0 {
            lo = mid;
            y_lo = ym;
            t_lo_abs = mid;
        } else {
            hi = mid;
        }
    }
    (lo, y_lo)
}

/// First time in (t_a, t_b] at which the moon distance reaches `radius`,
/// by bisection on |r_t − r_m| − R with the integrator itself; the distance
/// is above R at t_a. Returns the time and the state there (just outside).
fn locate_hit(
    sys: Sys,
    method: Method,
    rel: bool,
    t_a: f64,
    y_a: &Y,
    t_b: f64,
    radius: f64,
) -> (f64, Y) {
    let (mut lo, mut hi) = (t_a, t_b);
    let mut y_lo = *y_a;
    for _ in 0..200 {
        if (hi - lo).abs() <= 1e-13 * (1.0 + hi.abs()) {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let mut integ = Integrator::new(sys, method);
        integ.relative = rel;
        integ.h = (mid - lo).abs().max(1e-12);
        let ym = integ.integrate(lo, &y_lo, mid, &mut |_, _| {});
        if distance(&ym, rel) > radius {
            lo = mid;
            y_lo = ym;
        } else {
            hi = mid;
        }
    }
    (lo, y_lo)
}

/// Options of a reference run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RefOpts {
    /// Integrate the tracer in moon-relative coordinates (EXP-034 V1).
    pub relative: bool,
    /// Also record the moon-relative velocity at this time (EXP-034 V3).
    pub sample_at: Option<f64>,
    /// Displace the tracer's initial position radially (about the planet)
    /// by this relative amount (EXP-034 V4 shadow runs).
    pub perturb: f64,
    /// Also record the moon-relative velocity at these two times (EXP-036 W3).
    pub window: Option<(f64, f64)>,
}

/// Run the reference on one fixture (EXP-033 settings: barycentric).
pub fn run_reference(fx: &Fixture, method: Method, radius: f64) -> Outcome {
    run_reference_with(fx, method, radius, RefOpts::default())
}

/// Jacobi constant in either frame; the moon distance comes from the
/// moon-relative slots directly when `relative`.
fn jacobi_f(s: &Sys, om: f64, y: &Y, relative: bool) -> f64 {
    if !relative {
        return jacobi(s, om, y);
    }
    let b = from_rel(y);
    let (x, yy, vx, vy) = (b[4], b[5], b[10], b[11]);
    let dp = (y[4] + y[2] - y[0]).hypot(y[5] + y[3] - y[1]);
    let dm = y[4].hypot(y[5]);
    let mut c = 2.0 * om * (x * vy - yy * vx) - (vx * vx + vy * vy) + 2.0 * s.gm_p / dp;
    if s.gm_m != 0.0 {
        c += 2.0 * s.gm_m / dm;
    }
    c
}

/// Run the reference on one fixture with the given options.
pub fn run_reference_with(fx: &Fixture, method: Method, radius: f64, o: RefOpts) -> Outcome {
    let sys = fx.sys;
    let om = omega();
    let rel = o.relative;
    let surface = fx.radius;
    let mut y_init = fx.y0;
    if o.perturb != 0.0 {
        let (dx, dy) = (y_init[4] - y_init[0], y_init[5] - y_init[1]);
        y_init[4] += dx * o.perturb;
        y_init[5] += dy * o.perturb;
    }
    let (a0, e0) = elements(sys.gm_p, &y_init);
    let c0 = fx.circular.then(|| jacobi(&sys, om, &y_init));
    let mut integ = Integrator::new(sys, method);
    integ.relative = rel;
    let y_start = if rel { to_rel(&y_init) } else { y_init };
    let mut events = Vec::new();
    let mut prev = (0.0, y_start, radial_rate(&y_start, rel));
    let mut pending: Vec<(f64, Y, f64)> = Vec::new();
    let mut pair_err = 0.0f64;
    let circular = fx.circular;
    // Crossing bracket (t_a, y_a, t_b): distance above R at t_a, at or
    // below it at t_b (EXP-036 W4).
    let mut bracket: Option<(f64, Y, f64)> = None;
    let mut obs = |t: f64, y: &Y| -> bool {
        let g = radial_rate(y, rel);
        if surface > 0.0 {
            let d = distance(y, rel);
            if prev.2 < 0.0 && g >= 0.0 && distance(&prev.1, rel).min(d) < 10.0 * surface {
                let (tmin, ymin) = refine_min(sys, method, rel, prev.0, &prev.1, t);
                if distance(&ymin, rel) <= surface {
                    bracket = Some((prev.0, prev.1, tmin));
                } else if d <= surface {
                    bracket = Some((tmin, ymin, t));
                }
            } else if d <= surface {
                bracket = Some((prev.0, prev.1, t));
            }
            if bracket.is_some() {
                return true;
            }
        }
        if prev.2 < 0.0 && g >= 0.0 {
            pending.push((prev.0, prev.1, t));
        }
        if circular {
            let sep = (y[2] - y[0]).hypot(y[3] - y[1]);
            pair_err = pair_err.max((sep - 1.0).abs());
        }
        prev = (t, *y, g);
        false
    };
    // Checkpoints in time order: design (0), sample (1), window ends (2, 3).
    let mut marks: Vec<(f64, u8)> = Vec::new();
    if let Some((tc, _)) = fx.design {
        marks.push((tc, 0));
    }
    if let Some(ts) = o.sample_at {
        marks.push((ts.min(fx.duration), 1));
    }
    if let Some((ta, tb)) = o.window {
        marks.push((ta.min(fx.duration), 2));
        marks.push((tb.min(fx.duration), 3));
    }
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut y = y_start;
    let mut t = 0.0;
    let mut design_err = None;
    let mut design_err_rel = None;
    let mut sample_v = None;
    let mut win: [Option<[f64; 2]>; 2] = [None, None];
    let mut stopped = false;
    for (tm_, kind) in marks {
        if integ.failed.is_some() {
            break;
        }
        let (_, yy, st) = integ.integrate_ctl(t, &y, tm_, &mut obs);
        y = yy;
        if st {
            stopped = true;
            break;
        }
        t = tm_;
        match kind {
            0 => {
                let yd = fx.design.unwrap().1;
                let yb = if rel { from_rel(&y) } else { y };
                let dr = (yb[4] - yd[4]).hypot(yb[5] - yd[5]) / yd[4].hypot(yd[5]);
                let dv = (yb[10] - yd[10]).hypot(yb[11] - yd[11]) / yd[10].hypot(yd[11]);
                design_err = Some(dr.max(dv));
                if let Some(d) = fx.design_rel {
                    let (r, v) = tm(&y, rel);
                    let er = (r[0] - d[0]).hypot(r[1] - d[1]) / d[0].hypot(d[1]);
                    let ev = (v[0] - d[2]).hypot(v[1] - d[3]) / d[2].hypot(d[3]);
                    design_err_rel = Some(er.max(ev));
                }
            }
            1 => sample_v = Some(tm(&y, rel).1),
            k => win[(k - 2) as usize] = Some(tm(&y, rel).1),
        }
    }
    let y_last = if integ.failed.is_none() && !stopped {
        let (_, yy, st) = integ.integrate_ctl(t, &y, fx.duration, &mut obs);
        stopped = st;
        yy
    } else {
        y
    };
    let mut absorbed = None;
    let y_last = match (stopped, bracket) {
        (true, Some((ta, ya, tb))) => {
            let (th, yh) = locate_hit(sys, method, rel, ta, &ya, tb, surface);
            let (r, v) = tm(&yh, rel);
            absorbed = Some(Hit {
                t: th,
                psi: r[1].atan2(r[0]),
                v: v[0].hypot(v[1]),
            });
            yh
        }
        _ => y_last,
    };
    for (ta, ya, tb) in pending {
        let (tmin, ym) = refine_min(sys, method, rel, ta, &ya, tb);
        let d = distance(&ym, rel);
        if d < radius {
            events.push(Event { t: tmin, d });
        }
    }
    let y_end = if rel { from_rel(&y_last) } else { y_last };
    let (a1, e1) = elements(sys.gm_p, &y_end);
    let mut defl = (rel_vel_angle(&y_end) - rel_vel_angle(&y_init)).rem_euclid(TAU);
    if defl > PI {
        defl = TAU - defl;
    }
    Outcome {
        method,
        events,
        y_end,
        a0,
        e0,
        da: a1 - a0,
        de: e1 - e0,
        deflection: defl,
        jacobi_rel: c0.map(|c| ((jacobi_f(&sys, om, &y_last, rel) - c) / c).abs()),
        design_err,
        failure: integ.failed,
        sample_v,
        pair_err: circular.then_some(pair_err),
        steps: integ.steps,
        fevals: integ.fevals,
        absorbed,
        window_v: win[0].zip(win[1]),
        design_err_rel,
    }
}

/// Analytic two-body hyperbolic deflection at impact parameter b and
/// relative speed v at infinity: θ = 2·atan(G m / (b v²)).
pub fn hyperbolic_deflection(b: f64, v: f64) -> f64 {
    2.0 * (GM_MOON / (b * v * v)).atan()
}

/// Hill-regime distant-encounter eccentricity: 2.24 q (a/Δa)².
pub fn hill_delta_e(da: f64) -> f64 {
    2.24 * (GM_MOON / GM_PLANET) / (da * da)
}

/// Two-body (moon-only) hyperbola with periapse distance q and periapse
/// speed v: (eccentricity, |a|, mean motion).
fn hyperbola(q: f64, v: f64) -> (f64, f64, f64) {
    let e = q * v * v / GM_MOON - 1.0;
    let a = q / (e - 1.0);
    (e, a, (GM_MOON / (a * a * a)).sqrt())
}

/// Rotation of the moon-relative velocity over the symmetric window
/// [t_p − τ, t_p + τ] about periapse, on the two-body hyperbola with
/// periapse distance q and speed v (EXP-036 W3 analytic value).
pub fn two_body_window_rotation(q: f64, v: f64, tau: f64) -> f64 {
    let (e, _, n) = hyperbola(q, v);
    let m = n * tau;
    let mut h = (m / e).asinh();
    for _ in 0..200 {
        let dh = (e * h.sinh() - h - m) / (e * h.cosh() - 1.0);
        h -= dh;
        if dh.abs() <= 1e-16 * (1.0 + h.abs()) {
            break;
        }
    }
    let nu = 2.0 * (((e + 1.0) / (e - 1.0)).sqrt() * (0.5 * h).tanh()).atan();
    2.0 * ((e + nu.cos()).atan2(-nu.sin()) - 0.5 * PI)
}

/// Time from moon distance r (≥ q) to periapse on the same hyperbola.
pub fn two_body_time_to_periapse(q: f64, v: f64, r: f64) -> f64 {
    let (e, a, n) = hyperbola(q, v);
    let h = ((r / a + 1.0) / e).max(1.0).acosh();
    (e * h.sinh() - h) / n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_counts_match_the_protocol() {
        let f = fixtures();
        let count = |fam: Family| f.iter().filter(|x| x.family == fam).count();
        assert_eq!(count(Family::G), 14);
        assert_eq!(count(Family::C), 20);
        assert_eq!(count(Family::F), 8);
        assert_eq!(count(Family::R), 34);
        assert_eq!(count(Family::S), 4096);
        assert_eq!(
            f.iter()
                .filter(|x| x.family == Family::S && x.reference)
                .count(),
            256
        );
        assert_eq!(count(Family::X), 256);
        assert_eq!(f.iter().filter(|x| x.chaotic).count(), 32);
        assert!((hill() - 0.014938).abs() < 1e-6);
    }

    /// The integrated pair stays on its circular orbit and both methods
    /// agree with the analytic motion.
    #[test]
    fn methods_follow_the_circular_pair() {
        let y0 = with_circular_tracer(circular_pair(), 0.7, 1.0);
        let t1 = 20.0 * moon_period();
        for (m, bound) in [
            (Method::Bs { tol: 1e-13 }, 1e-9),
            (Method::Dp { tol: 1e-12 }, 1e-8),
        ] {
            let mut integ = Integrator::new(Sys::NOMINAL, m);
            let y = integ.integrate(0.0, &y0, t1, &mut |_, _| {});
            let ang = omega() * t1;
            let q = GM_MOON / (GM_PLANET + GM_MOON);
            let (mx, my) = ((1.0 - q) * ang.cos(), (1.0 - q) * ang.sin());
            let err = (y[2] - mx).hypot(y[3] - my);
            assert!(err < bound, "{m:?}: moon error {err:e}");
        }
    }

    #[test]
    fn jacobi_is_conserved_through_a_close_encounter() {
        let f = fixtures()
            .into_iter()
            .find(|x| x.id == "C d=0.1 κ=1.2 s=+1")
            .unwrap();
        let o = run_reference(&f, Method::Bs { tol: 1e-13 }, 3.0 * hill());
        assert!(o.jacobi_rel.unwrap() < 1e-10, "{:e}", o.jacobi_rel.unwrap());
        assert!(o.design_err.unwrap() < 1e-8, "{:e}", o.design_err.unwrap());
        let d = o.events.iter().map(|e| e.d).fold(f64::INFINITY, f64::min);
        assert!((d / (0.1 * hill()) - 1.0).abs() < 1e-6, "d_min {d:e}");
    }

    /// With a massless moon the tracer is Keplerian about the planet.
    #[test]
    fn massless_moon_control_is_keplerian() {
        let f = fixtures()
            .into_iter()
            .find(|x| x.id == "F v=0.1 d=0.2")
            .unwrap()
            .control();
        let o = run_reference(&f, Method::Bs { tol: 1e-13 }, 3.0 * hill());
        assert!(
            o.da.abs() < 1e-11 && o.de.abs() < 1e-11,
            "{} {}",
            o.da,
            o.de
        );
    }

    /// The moon-relative frame reproduces the barycentric one away from the
    /// moon and conserves Jacobi tightly through a deep pass.
    #[test]
    fn relative_frame_agrees_and_conserves() {
        let f = fixtures();
        let g = f.iter().find(|x| x.id == "G b=+6.0").unwrap();
        let rh = 3.0 * hill();
        let a = run_reference(g, Method::Bs { tol: 1e-13 }, rh);
        let opts = RefOpts {
            relative: true,
            ..Default::default()
        };
        let b = run_reference_with(g, Method::Bs { tol: 1e-13 }, rh, opts);
        assert!(
            (a.de - b.de).abs() < 1e-10 * a.de.abs(),
            "{} {}",
            a.de,
            b.de
        );
        let c = f.iter().find(|x| x.id == "C d=0.05 κ=1.2 s=+1").unwrap();
        let o = run_reference_with(c, Method::Bs { tol: 1e-14 }, rh, opts);
        assert!(o.jacobi_rel.unwrap() < 1e-11, "{:e}", o.jacobi_rel.unwrap());
        let d = o.events.iter().map(|e| e.d).fold(f64::INFINITY, f64::min);
        assert!((d / (0.05 * hill()) - 1.0).abs() < 1e-6, "d_min {d:e}");
    }

    #[test]
    fn gauss_legendre_tableau_is_consistent() {
        let g = gl_tableau();
        let sb: f64 = g.b.iter().sum();
        assert!((sb - 1.0).abs() < 1e-14, "Σb − 1 = {:e}", sb - 1.0);
        for i in 0..GL_S {
            let row: f64 = g.a[i].iter().sum();
            assert!((row - g.c[i]).abs() < 1e-14, "row {i}: {row} vs {}", g.c[i]);
            assert!((g.c[i] + g.c[GL_S - 1 - i] - 1.0).abs() < 1e-15);
            assert!((g.b[i] - g.b[GL_S - 1 - i]).abs() < 1e-14);
        }
        // Order conditions Σ b_j c_j^k = 1/(k+1) up to k = 2s − 1.
        for k in 0..2 * GL_S {
            let q: f64 = (0..GL_S).map(|j| g.b[j] * g.c[j].powi(k as i32)).sum();
            assert!((q - 1.0 / (k as f64 + 1.0)).abs() < 1e-14, "k {k}: {q}");
        }
    }

    #[test]
    fn gauss_legendre_follows_the_circular_pair() {
        let y0 = with_circular_tracer(circular_pair(), 0.7, 1.0);
        let t1 = 20.0 * moon_period();
        let mut integ = Integrator::new(Sys::NOMINAL, Method::Gl { tol: 1e-13 });
        let y = integ.integrate(0.0, &y0, t1, &mut |_, _| {});
        let ang = omega() * t1;
        let q = GM_MOON / (GM_PLANET + GM_MOON);
        let err = (y[2] - (1.0 - q) * ang.cos()).hypot(y[3] - (1.0 - q) * ang.sin());
        assert!(err < 1e-10, "moon error {err:e}");
        assert!(integ.failed.is_none());
    }

    #[test]
    fn two_body_window_limits() {
        let (q, v) = (0.01, 0.1);
        let e = q * v * v / GM_MOON - 1.0;
        let full = two_body_window_rotation(q, v, 1e6);
        assert!((full - 2.0 * (1.0 / e).asin()).abs() < 1e-9, "{full}");
        // Short window: rotation ≈ 2·(Gm/q²)·τ/v.
        let short = two_body_window_rotation(q, v, 1e-6);
        let lin = 2.0 * GM_MOON / (q * q) * 1e-6 / v;
        assert!((short / lin - 1.0).abs() < 1e-6, "{short:e} vs {lin:e}");
        assert!(two_body_time_to_periapse(q, v, q) == 0.0);
        // Nearly straight passage (Gm/(r·v²) = 1e-4): time ≈ sqrt(r² − q²)/v.
        let t = two_body_time_to_periapse(1e-3, 10.0, 2e-3);
        assert!((t - (3e-6f64).sqrt() / 10.0).abs() < 1e-3 * t, "{t}");
    }

    /// Designed H passes just inside and just outside the surface are
    /// absorbed before t_c, or survive through it.
    #[test]
    fn absorbing_surface_classifies_designed_passes() {
        let f = fixtures_v3();
        let opts = RefOpts {
            relative: true,
            ..Default::default()
        };
        for (id, absorbed) in [
            ("H R=0.05 δ=-0.01 κ=3 s=+1", true),
            ("H R=0.05 δ=+0.01 κ=3 s=+1", false),
        ] {
            let fx = f.iter().find(|x| x.id == id).unwrap();
            let o = run_reference_with(fx, Method::Bs { tol: 1e-13 }, 3.0 * hill(), opts);
            let tc = fx.design.unwrap().0;
            match (absorbed, o.absorbed) {
                (true, Some(h)) => {
                    let d = fx.designed_d.unwrap();
                    let dt = two_body_time_to_periapse(d, fx.designed_v.unwrap(), fx.radius);
                    assert!(((tc - h.t) / dt - 1.0).abs() < 1e-2, "{} {}", tc - h.t, dt);
                }
                (false, None) => {
                    let d = o.events.iter().map(|e| e.d).fold(f64::INFINITY, f64::min);
                    assert!(d > fx.radius, "{d:e}");
                }
                (_, h) => panic!("{id}: {h:?}"),
            }
        }
    }

    #[test]
    fn deflection_formulas() {
        assert!((hyperbolic_deflection(1.0, 1.0) - 2e-5).abs() < 1e-12);
        assert!((hill_delta_e(0.1) - 2.24e-3).abs() < 1e-12);
    }
}
