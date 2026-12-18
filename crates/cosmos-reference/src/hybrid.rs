//! CPU f64 prototypes of encounter options D and E (EXP-037,
//! docs/encounter-architectures.md).
//!
//! Both wrap the production Wisdom–Holman split ([`crate::wh`]): a tracer
//! takes the planet-centred kick–drift–kick step unless a time-symmetric
//! trigger, evaluated on the step's two endpoints, says it passed near the
//! moon. Then the trial step is rejected and redone:
//!
//! * **D** (reversible switching with step rejection, TRACE-like): adaptive
//!   Bulirsch–Stoer in moon-relative coordinates over the base step, with the
//!   planet–moon pair on its exact two-body ephemeris.
//! * **E** (moon-centric drift): `sub` symmetric substeps. When the trigger's
//!   closest-approach estimate is inside `r_switch`, each substep drifts the
//!   tracer on an exact Kepler conic about the moon (universal variables) and
//!   kicks it with the planet's tide; otherwise it takes planet-centred WH
//!   substeps.
//!
//! The trigger depends only on the two endpoints and is symmetric under
//! swapping them, so a step taken backwards from its end makes the same
//! choice: the conservative dynamics stays time-reversible up to the
//! fallback's own symmetry (exact for E's symmetric splits, tolerance-level
//! for D). Absorption by a moon surface of radius R (ADR-026) is an
//! irreversible event, detected between steps: D by turning points and
//! endpoints inside the adaptive substeps, E analytically on each Kepler
//! conic.
//!
//! Nothing here is shared with [`crate::encounter`], the independent
//! reference these prototypes are scored against.

use crate::kepler::kepler_drift;
use crate::wh::TwoBody;
use cosmos_core::Vec3;

/// Encounter handling for flagged steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scheme {
    /// Plain WH, flag only (the current path; baseline).
    Wh,
    /// Option D: reject and re-integrate with adaptive BS at `tol` (relative
    /// to |ρ| and |v_ρ| separately).
    D { tol: f64 },
    /// Option E: `sub` substeps, moon-centric inside `r_switch`.
    E { sub: u32, r_switch: f64 },
    /// Option C (MERCURIUS-style changeover): the moon's direct term is
    /// split by a C² function K(ρ) — 1 inside `r_in`, 0 outside `r_out` —
    /// with (1 − K) in the kicks and K in the drift. The drift is the
    /// analytic Kepler flow when K = 0 along the step, otherwise adaptive BS
    /// at `tol`.
    C { r_in: f64, r_out: f64, tol: f64 },
}

impl Scheme {
    pub fn label(&self) -> String {
        match self {
            Scheme::Wh => "WH".into(),
            Scheme::D { tol } => format!("D BS {tol:.0e}"),
            Scheme::E { sub, r_switch } => format!("E ×{sub} r_s {r_switch:.4}"),
            Scheme::C { r_in, r_out, tol } => {
                format!("C {r_in:.4}–{r_out:.4} BS {tol:.0e}")
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub scheme: Scheme,
    /// Trigger radius (3 r_H in EXP-037).
    pub r_flag: f64,
    /// Moon surface radius; 0 is a point mass.
    pub radius: f64,
}

/// Absorption by the moon surface: time, hit angle of r − r_m, impact
/// speed, and the moon-relative state at the hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub psi: f64,
    pub v: f64,
    pub rho: Vec3,
    pub w: Vec3,
}

/// Irreversible events, recorded apart from the conservative integration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Absorbed {
        tracer: usize,
        hit: Hit,
    },
    /// A deliberate change of the moon (mass edit or drag) at time `t`.
    Intervention {
        t: f64,
        gm_before: f64,
        gm_after: f64,
    },
}

/// Per-tracer outcome log.
#[derive(Clone, Debug, Default)]
pub struct Log {
    /// Closest-approach minima below `r_flag`: (time, distance).
    pub minima: Vec<(f64, f64)>,
    pub flagged_steps: u64,
    /// Steps whose trial endpoint was non-finite or unbound.
    pub invalid_trials: u64,
    /// D: right-hand-side evaluations in the fallback; E: substeps.
    pub fallback_work: u64,
    pub moon_centric_steps: u64,
    pub hit: Option<Hit>,
    pub failed: bool,
}

/// A tracer in planet-centred coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    pub r: Vec3,
    pub v: Vec3,
    pub alive: bool,
}

/// Prototype integrator for one planet–moon pair.
#[derive(Clone, Copy, Debug)]
pub struct Hybrid {
    pub cfg: Config,
    pub moon: TwoBody,
}

// ----------------------------------------------------------------- moon

impl Hybrid {
    pub fn new(cfg: Config, moon: TwoBody) -> Self {
        Hybrid { cfg, moon }
    }

    fn gm_p(&self) -> f64 {
        self.moon.gm_central
    }

    fn gm_m(&self) -> f64 {
        self.moon.gm_secondary
    }

    /// Planet-centred moon position and velocity at `t`.
    pub fn moon_state(&self, t: f64) -> (Vec3, Vec3) {
        self.moon
            .orbit
            .state(t - self.moon.epoch)
            .expect("bound moon orbit")
    }

    /// A deliberate moon-mass change at `t` (an intervention event).
    pub fn set_moon_gm(&mut self, t: f64, gm: f64) -> Event {
        let before = self.moon.gm_secondary;
        self.moon = self.moon.with_secondary_gm(t, gm).expect("bound");
        Event::Intervention {
            t,
            gm_before: before,
            gm_after: gm,
        }
    }

    /// WH perturbation (direct minus indirect), exactly as
    /// [`crate::wh::WhTracers`] evaluates it.
    fn pert(&self, rs: Vec3, r: Vec3) -> Vec3 {
        let gm = self.gm_m();
        let rs3 = rs.norm2() * rs.norm();
        let indirect = rs * (gm / rs3);
        let d = rs - r;
        let d2 = d.norm2();
        d * (gm / (d2 * d2.sqrt())) - indirect
    }

    /// One planet-centred WH kick–drift–kick step of `h` from `t0` to `t1`
    /// (= t0 + h, passed separately so the moon is evaluated at exactly the
    /// times `WhTracers` uses), with the same arithmetic as
    /// `WhTracers::step`: bitwise identical results.
    fn wh_step(&self, t0: f64, t1: f64, h: f64, r: Vec3, v: Vec3) -> Option<(Vec3, Vec3)> {
        let rs0 = self.moon.relative(t0).expect("bound");
        let half = 0.5 * h;
        let v = v + self.pert(rs0, r) * half;
        let (r1, v1, _) = kepler_drift(self.gm_p(), r, v, h).ok()?;
        let rs1 = self.moon.relative(t1).expect("bound");
        let v1 = v1 + self.pert(rs1, r1) * half;
        (r1.is_finite() && v1.is_finite()).then_some((r1, v1))
    }

    /// Tidal acceleration of the planet on a tracer at moon-relative ρ,
    /// in the moon's (accelerating) frame.
    fn tide(&self, rm: Vec3, rho: Vec3) -> Vec3 {
        let gm = self.gm_p();
        let r = rho + rm;
        let r3 = r.norm2() * r.norm();
        let m3 = rm.norm2() * rm.norm();
        -(r * (gm / r3) - rm * (gm / m3))
    }

    /// Moon-relative acceleration (moon point mass plus tide).
    fn accel_rel(&self, t: f64, rho: Vec3) -> Vec3 {
        let (rm, _) = self.moon_state(t);
        let d2 = rho.norm2();
        rho * (-self.gm_m() / (d2 * d2.sqrt())) + self.tide(rm, rho)
    }

    /// Option C drift force in moon-relative coordinates: the planet's
    /// Kepler force and the frame acceleration, plus the K-weighted part of
    /// the moon's direct term, −∇[K(ρ)·Φ(ρ)].
    fn accel_drift(&self, t: f64, rho: Vec3, r_in: f64, r_out: f64) -> Vec3 {
        let (rm, _) = self.moon_state(t);
        let gm = self.gm_m();
        let m3 = rm.norm2() * rm.norm();
        let base = self.tide(rm, rho) + rm * (gm / m3);
        let d = rho.norm();
        let (k, dk) = changeover(d, r_in, r_out);
        if k == 0.0 && dk == 0.0 {
            return base;
        }
        base - rho * (k * gm / (d * d * d)) + rho * (gm * dk / (d * d))
    }

    /// Option C kick acceleration at planet-centred r: (1 − K) of the
    /// moon's direct term, its changeover gradient and the indirect term.
    /// Outside r_out it is exactly the WH perturbation.
    fn kick_c(&self, rs: Vec3, r: Vec3, r_in: f64, r_out: f64) -> Vec3 {
        let rho = r - rs;
        let d = rho.norm();
        if d >= r_out {
            return self.pert(rs, r);
        }
        let gm = self.gm_m();
        let (k, dk) = changeover(d, r_in, r_out);
        let rs3 = rs.norm2() * rs.norm();
        rho * (-(1.0 - k) * gm / (d * d * d)) - rho * (gm * dk / (d * d)) - rs * (gm / rs3)
    }
}

/// MERCURIUS-style changeover K(r) and dK/dr: 1 for r ≤ r_in, 0 for
/// r ≥ r_out, and 10y³ − 15y⁴ + 6y⁵ with y = (r_out − r)/(r_out − r_in)
/// between (C², monotone).
pub fn changeover(r: f64, r_in: f64, r_out: f64) -> (f64, f64) {
    if r <= r_in {
        (1.0, 0.0)
    } else if r >= r_out {
        (0.0, 0.0)
    } else {
        let w = r_out - r_in;
        let y = (r_out - r) / w;
        let k = y * y * y * (10.0 - 15.0 * y + 6.0 * y * y);
        let dk_dy = 30.0 * y * y * (1.0 - y) * (1.0 - y);
        (k, -dk_dy / w)
    }
}

// --------------------------------------------------------------- trigger

/// Symmetric closest-approach estimate between two moon-relative endpoint
/// states over a step of `h`: the minimum of the cubic Hermite interpolant
/// (sampled at 33 points, endpoints included) and of the straight chord.
pub fn closest_estimate(rho0: Vec3, w0: Vec3, rho1: Vec3, w1: Vec3, h: f64) -> f64 {
    let (m0, m1) = (w0 * h, w1 * h);
    let mut best = f64::INFINITY;
    for k in 0..=32 {
        let s = k as f64 / 32.0;
        let (s2, s3) = (s * s, s * s * s);
        let p = rho0 * (2.0 * s3 - 3.0 * s2 + 1.0)
            + m0 * (s3 - 2.0 * s2 + s)
            + rho1 * (-2.0 * s3 + 3.0 * s2)
            + m1 * (s3 - s2);
        best = best.min(p.norm());
    }
    let e = rho1 - rho0;
    let l2 = e.norm2();
    let s = if l2 > 0.0 {
        (-(rho0.dot(e)) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    best.min((rho0 + e * s).norm())
}

// ------------------------------------------------------ universal Kepler

/// Stumpff functions c₂(z), c₃(z), accurate across z = 0.
fn stumpff(z: f64) -> (f64, f64) {
    if z.abs() < 0.1 {
        // Series to z⁶: truncation below 1e-17 for |z| < 0.1.
        let mut c2 = 0.0;
        let mut c3 = 0.0;
        let mut zk = 1.0;
        let mut f2 = 2.0; // (2k+2)!
        let mut f3 = 6.0; // (2k+3)!
        for k in 0..7 {
            let sgn = if k % 2 == 0 { 1.0 } else { -1.0 };
            c2 += sgn * zk / f2;
            c3 += sgn * zk / f3;
            zk *= z;
            let kk = k as f64;
            f2 *= (2.0 * kk + 3.0) * (2.0 * kk + 4.0);
            f3 *= (2.0 * kk + 4.0) * (2.0 * kk + 5.0);
        }
        (c2, c3)
    } else if z > 0.0 {
        let s = z.sqrt();
        let h = (0.5 * s).sin();
        (2.0 * h * h / z, (s - s.sin()) / (z * s))
    } else {
        let s = (-z).sqrt();
        let h = (0.5 * s).sinh();
        (2.0 * h * h / (-z), (s.sinh() - s) / (-z * s))
    }
}

/// Exact Kepler drift by `dt` (either sign) for any conic, in universal
/// variables with a bracketed Newton solve. None if it does not converge.
pub fn universal_drift(mu: f64, r0: Vec3, v0: Vec3, dt: f64) -> Option<(Vec3, Vec3)> {
    if dt == 0.0 {
        return Some((r0, v0));
    }
    let r0n = r0.norm();
    let sq = mu.sqrt();
    let sigma0 = r0.dot(v0) / sq;
    let alpha = 2.0 / r0n - v0.norm2() / mu;
    let target = sq * dt;
    let eval = |x: f64| {
        let z = alpha * x * x;
        let (c2, c3) = stumpff(z);
        let f = r0n * x + sigma0 * x * x * c2 + (1.0 - alpha * r0n) * x * x * x * c3 - target;
        let r = x * x * c2 + sigma0 * x * (1.0 - z * c3) + r0n * (1.0 - z * c2);
        (f, r, c2, c3)
    };
    // F is increasing in χ (F′ = r > 0): bracket the root, then Newton with
    // bisection fallback.
    let (mut lo, mut hi) = if dt > 0.0 {
        (0.0, target / r0n)
    } else {
        (target / r0n, 0.0)
    };
    for _ in 0..200 {
        if dt > 0.0 && eval(hi).0 < 0.0 {
            hi *= 2.0;
        } else if dt < 0.0 && eval(lo).0 > 0.0 {
            lo *= 2.0;
        } else {
            break;
        }
    }
    let mut x = target / r0n;
    if !(x > lo && x < hi) {
        x = 0.5 * (lo + hi);
    }
    let mut converged = false;
    for _ in 0..200 {
        let (f, r, _, _) = eval(x);
        if f == 0.0 {
            converged = true;
            break;
        }
        if f < 0.0 {
            lo = x;
        } else {
            hi = x;
        }
        let mut xn = x - f / r;
        if !(xn > lo && xn < hi) {
            xn = 0.5 * (lo + hi);
        }
        let dx = (xn - x).abs();
        x = xn;
        if dx <= 1e-16 * (1.0 + x.abs()) || hi - lo <= 4.0 * f64::EPSILON * x.abs().max(1e-300) {
            converged = true;
            break;
        }
    }
    if !converged {
        return None;
    }
    let (_, r, c2, c3) = eval(x);
    let z = alpha * x * x;
    let f = 1.0 - x * x * c2 / r0n;
    let g = dt - x * x * x * c3 / sq;
    let fdot = sq * x * (z * c3 - 1.0) / (r * r0n);
    let gdot = 1.0 - x * x * c2 / r;
    let rn = r0 * f + v0 * g;
    let vn = r0 * fdot + v0 * gdot;
    (rn.is_finite() && vn.is_finite()).then_some((rn, vn))
}

/// Conic geometry of a forward Kepler drift by `dt` > 0 about μ: the time
/// of the first inbound crossing of |r| = `radius` within (0, dt], and the
/// periapse passage (time, distance) within (0, dt], if any.
pub fn conic_events(
    mu: f64,
    r0: Vec3,
    v0: Vec3,
    dt: f64,
    radius: f64,
) -> (Option<f64>, Option<(f64, f64)>) {
    let r0n = r0.norm();
    let v2 = v0.norm2();
    let rv = r0.dot(v0);
    let ev = (r0 * (v2 - mu / r0n) - v0 * rv) / mu;
    let e = ev.norm();
    let inv_a = 2.0 / r0n - v2 / mu;
    if e < 1e-12 || inv_a == 0.0 {
        return (None, None);
    }
    let a = 1.0 / inv_a;
    let q = a * (1.0 - e);
    let (mut hit, mut peri) = (None, None);
    if inv_a > 0.0 && e < 1.0 {
        let n = (mu * inv_a * inv_a * inv_a).sqrt();
        let m_of = |big_e: f64| big_e - e * big_e.sin();
        let e0 = (rv / (mu * a).sqrt()).atan2(1.0 - r0n * inv_a);
        let m0 = m_of(e0).rem_euclid(std::f64::consts::TAU);
        let tp = (std::f64::consts::TAU - m0).rem_euclid(std::f64::consts::TAU) / n;
        if tp > 0.0 && tp <= dt {
            peri = Some((tp, q));
        }
        if radius > 0.0 && q < radius && r0n > radius {
            let er = ((1.0 - radius * inv_a) / e).clamp(-1.0, 1.0).acos();
            let mr = m_of(std::f64::consts::TAU - er);
            let th = (mr - m0).rem_euclid(std::f64::consts::TAU) / n;
            if th > 0.0 && th <= dt {
                hit = Some(th);
            }
        }
    } else if inv_a < 0.0 && e > 1.0 {
        let aa = -a;
        let n = (mu / (aa * aa * aa)).sqrt();
        let h0 = (rv / (e * (mu * aa).sqrt())).asinh();
        let m0 = e * h0.sinh() - h0;
        if m0 < 0.0 {
            let tp = -m0 / n;
            if tp <= dt {
                peri = Some((tp, q));
            }
            if radius > 0.0 && q < radius && r0n > radius {
                let hr = -((1.0 + radius / aa) / e).max(1.0).acosh();
                let mr = e * hr.sinh() - hr;
                let th = (mr - m0) / n;
                if th > 0.0 && th <= dt {
                    hit = Some(th);
                }
            }
        }
    }
    (hit, peri)
}

// ------------------------------------------------------- D: BS fallback

type S4 = [f64; 4];

fn bs_norm(tol: f64, y0: &S4, y1: &S4, e: &S4) -> f64 {
    let rs = y0[0].hypot(y0[1]).max(y1[0].hypot(y1[1])).max(1e-12);
    let ws = y0[2].hypot(y0[3]).max(y1[2].hypot(y1[3])).max(1e-12);
    let er = e[0].hypot(e[1]) / (tol * rs);
    let ew = e[2].hypot(e[3]) / (tol * ws);
    er.max(ew)
}

const BS_N: [usize; 8] = [2, 4, 6, 8, 10, 12, 14, 16];

/// Adaptive Bulirsch–Stoer for the moon-relative tracer state (ρ, v_ρ).
struct Bs<'a> {
    hy: &'a Hybrid,
    tol: f64,
    h: f64,
    fevals: u64,
    failed: bool,
    /// Option C drift force with (r_in, r_out); None is the full force (D).
    drift: Option<(f64, f64)>,
}

impl Bs<'_> {
    fn f(&mut self, t: f64, y: &S4) -> S4 {
        self.fevals += 1;
        let rho = Vec3::new(y[0], y[1], 0.0);
        let a = match self.drift {
            None => self.hy.accel_rel(t, rho),
            Some((a, b)) => self.hy.accel_drift(t, rho, a, b),
        };
        [y[2], y[3], a.x, a.y]
    }

    fn midpoint(&mut self, t: f64, y: &S4, big_h: f64, n: usize) -> S4 {
        let h = big_h / n as f64;
        let mut z0 = *y;
        let f0 = self.f(t, &z0);
        let mut z1: S4 = std::array::from_fn(|i| z0[i] + h * f0[i]);
        for m in 1..n {
            let f1 = self.f(t + m as f64 * h, &z1);
            let z2: S4 = std::array::from_fn(|i| z0[i] + 2.0 * h * f1[i]);
            z0 = z1;
            z1 = z2;
        }
        let fz = self.f(t + big_h, &z1);
        std::array::from_fn(|i| 0.5 * (z1[i] + z0[i] + h * fz[i]))
    }

    fn try_step(&mut self, t: f64, y: &S4, big_h: f64) -> Result<(S4, f64), f64> {
        let mut tab: Vec<Vec<S4>> = Vec::with_capacity(BS_N.len());
        let mut last = f64::INFINITY;
        for k in 0..BS_N.len() {
            let mut row = vec![self.midpoint(t, y, big_h, BS_N[k])];
            for j in 1..=k {
                let r = (BS_N[k] as f64 / BS_N[k - j] as f64).powi(2);
                let (p, u) = (row[j - 1], tab[k - 1][j - 1]);
                row.push(std::array::from_fn(|i| p[i] + (p[i] - u[i]) / (r - 1.0)));
            }
            if k >= 1 {
                let e: S4 = std::array::from_fn(|i| row[k][i] - row[k - 1][i]);
                let err = bs_norm(self.tol, y, &row[k], &e);
                last = err;
                if err <= 1.0 {
                    let fac = if err == 0.0 {
                        4.0
                    } else {
                        (0.94 * (0.65 / err).powf(1.0 / (2.0 * k as f64 + 1.0))).clamp(0.25, 4.0)
                    };
                    return Ok((row[k], big_h * fac));
                }
            }
            tab.push(row);
        }
        let k = BS_N.len() - 1;
        Err(big_h * (0.94 * (0.65 / last).powf(1.0 / (2.0 * k as f64 + 1.0))).clamp(0.1, 0.5))
    }

    /// Integrate from (t0, y0) to t1, calling `obs` after each accepted
    /// substep with (t_a, y_a, t_b, y_b); `obs` returns true to stop there.
    fn run(
        &mut self,
        t0: f64,
        y0: &S4,
        t1: f64,
        obs: &mut dyn FnMut(&mut Self, f64, &S4, f64, &S4) -> bool,
    ) -> (f64, S4, bool) {
        let dir = if t1 >= t0 { 1.0 } else { -1.0 };
        let span = (t1 - t0).abs();
        let (mut t, mut y) = (t0, *y0);
        let mut h = self.h.abs().min(span) * dir;
        if h == 0.0 {
            h = span * dir;
        }
        while (t1 - t) * dir > 0.0 {
            let last = (t + h - t1) * dir >= 0.0;
            let hs = if last { t1 - t } else { h };
            match self.try_step(t, &y, hs) {
                Ok((yn, hn)) => {
                    let tn = if last { t1 } else { t + hs };
                    let stop = obs(self, t, &y, tn, &yn);
                    t = tn;
                    y = yn;
                    if !last || hn.abs() < h.abs() {
                        h = hn.abs().min(span) * dir;
                    }
                    if stop {
                        return (t, y, true);
                    }
                }
                Err(hr) => {
                    h = hr;
                    if h.abs() <= 1e-15 * (1.0 + t.abs()) {
                        self.failed = true;
                        return (t, y, false);
                    }
                }
            }
        }
        self.h = h;
        (t, y, false)
    }

    /// State at `t` integrated from (ta, ya) with a fresh step size.
    fn reach(&mut self, ta: f64, ya: &S4, t: f64) -> S4 {
        let mut sub = Bs {
            hy: self.hy,
            tol: self.tol,
            h: (t - ta).abs(),
            fevals: 0,
            failed: false,
            drift: self.drift,
        };
        let (_, y, _) = sub.run(ta, ya, t, &mut |_, _, _, _, _| false);
        self.fevals += sub.fevals;
        self.failed |= sub.failed;
        y
    }
}

fn rr(y: &S4) -> f64 {
    y[0] * y[2] + y[1] * y[3]
}

fn dist(y: &S4) -> f64 {
    y[0].hypot(y[1])
}

// ------------------------------------------------------------ stepping

impl Hybrid {
    fn rel_state(&self, t: f64, r: Vec3, v: Vec3) -> (Vec3, Vec3) {
        let (rm, vm) = self.moon_state(t);
        (r - rm, v - vm)
    }

    fn abs_state(&self, t: f64, rho: Vec3, w: Vec3) -> (Vec3, Vec3) {
        let (rm, vm) = self.moon_state(t);
        (rho + rm, w + vm)
    }

    /// Advance one tracer by one base step of `h` from `t` to `t1`
    /// (= t + h; h < 0 runs backwards for the reversibility test, where
    /// absorption is not detected).
    pub fn step(&self, t: f64, t1: f64, h: f64, tr: &mut Tracer, log: &mut Log) {
        if !tr.alive || log.failed {
            return;
        }
        if let Scheme::C { r_in, r_out, tol } = self.cfg.scheme {
            self.step_c(t, t1, h, tr, log, r_in, r_out, tol);
            return;
        }
        let trial = self.wh_step(t, t1, h, tr.r, tr.v);
        if self.cfg.scheme == Scheme::Wh {
            match trial {
                Some((r, v)) => {
                    let (a0, b0) = self.rel_state(t, tr.r, tr.v);
                    let (a1, b1) = self.rel_state(t1, r, v);
                    let d = closest_estimate(a0, b0, a1, b1, h);
                    if d < self.cfg.r_flag {
                        log.flagged_steps += 1;
                        log.minima.push((t1, d));
                    }
                    tr.r = r;
                    tr.v = v;
                }
                None => log.failed = true,
            }
            return;
        }
        let (rho0, w0) = self.rel_state(t, tr.r, tr.v);
        let d_hat = match trial {
            Some((r, v)) => {
                let (rho1, w1) = self.rel_state(t1, r, v);
                closest_estimate(rho0, w0, rho1, w1, h)
            }
            None => {
                log.invalid_trials += 1;
                0.0
            }
        };
        if d_hat >= self.cfg.r_flag {
            let (r, v) = trial.expect("finite trial");
            tr.r = r;
            tr.v = v;
            return;
        }
        log.flagged_steps += 1;
        let out = match self.cfg.scheme {
            Scheme::D { tol } => self.step_d(t, t1, rho0, w0, tol, log),
            Scheme::E { sub, r_switch } => {
                if d_hat < r_switch {
                    log.moon_centric_steps += 1;
                    self.step_e_moon(t, t1, rho0, w0, sub, log)
                } else {
                    self.step_e_planet(t, t1, tr.r, tr.v, sub, log)
                }
            }
            Scheme::Wh | Scheme::C { .. } => unreachable!(),
        };
        match out {
            Some(Ok((r, v))) => {
                tr.r = r;
                tr.v = v;
            }
            Some(Err(hit)) => {
                tr.alive = false;
                let (r, v) = self.abs_state(hit.t, hit.rho, hit.w);
                tr.r = r;
                tr.v = v;
                log.hit = Some(hit);
            }
            None => log.failed = true,
        }
    }

    /// Option C: kick (1 − K) at t, drift (analytic when K = 0 along the
    /// step, else BS on the K-weighted drift), kick at t1. Far from the
    /// moon this is the WH step bitwise.
    #[allow(clippy::too_many_arguments)]
    fn step_c(
        &self,
        t: f64,
        t1: f64,
        h: f64,
        tr: &mut Tracer,
        log: &mut Log,
        r_in: f64,
        r_out: f64,
        tol: f64,
    ) {
        let half = 0.5 * h;
        let rs0 = self.moon.relative(t).expect("bound");
        let v = tr.v + self.kick_c(rs0, tr.r, r_in, r_out) * half;
        // Analytic drift unless the drift path may enter r_out (with a 25%
        // margin on the symmetric endpoint estimate).
        let trial = kepler_drift(self.gm_p(), tr.r, v, h)
            .ok()
            .map(|(r1, v1, _)| (r1, v1))
            .filter(|(r1, v1)| r1.is_finite() && v1.is_finite());
        let d_hat = match trial {
            Some((r1, v1)) => {
                let (a0, b0) = self.rel_state(t, tr.r, v);
                let (a1, b1) = self.rel_state(t1, r1, v1);
                closest_estimate(a0, b0, a1, b1, h)
            }
            None => {
                log.invalid_trials += 1;
                0.0
            }
        };
        let (r1, v1) = if d_hat >= 1.25 * r_out {
            trial.expect("finite trial")
        } else {
            log.flagged_steps += 1;
            let (rho0, w0) = self.rel_state(t, tr.r, v);
            match self.bs_segment(t, t1, rho0, w0, tol, Some((r_in, r_out)), log) {
                Some(Ok(x)) => x,
                Some(Err(hit)) => {
                    tr.alive = false;
                    let (r, v) = self.abs_state(hit.t, hit.rho, hit.w);
                    tr.r = r;
                    tr.v = v;
                    log.hit = Some(hit);
                    return;
                }
                None => {
                    log.failed = true;
                    return;
                }
            }
        };
        let rs1 = self.moon.relative(t1).expect("bound");
        let v1 = v1 + self.kick_c(rs1, r1, r_in, r_out) * half;
        if !(r1.is_finite() && v1.is_finite()) {
            log.failed = true;
            return;
        }
        tr.r = r1;
        tr.v = v1;
    }

    fn hit_at(t: f64, rho: Vec3, w: Vec3) -> Hit {
        Hit {
            t,
            psi: rho.y.atan2(rho.x),
            v: w.norm(),
            rho,
            w,
        }
    }

    /// Option D: adaptive BS over the base step in moon-relative
    /// coordinates, recording minima and locating surface crossings.
    #[allow(clippy::type_complexity)]
    fn step_d(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        tol: f64,
        log: &mut Log,
    ) -> Option<Result<(Vec3, Vec3), Hit>> {
        self.bs_segment(t, t1, rho0, w0, tol, None, log)
    }

    /// Adaptive BS from (t, ρ₀, w₀) to t1 in moon-relative coordinates with
    /// the full force (`drift` None) or option C's drift force, recording
    /// minima and locating surface crossings (forward only).
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn bs_segment(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        tol: f64,
        drift: Option<(f64, f64)>,
        log: &mut Log,
    ) -> Option<Result<(Vec3, Vec3), Hit>> {
        let h = t1 - t;
        let y0: S4 = [rho0.x, rho0.y, w0.x, w0.y];
        let dt_guess = 0.1 * rho0.norm() / w0.norm().max(1e-12);
        let mut bs = Bs {
            hy: self,
            tol,
            h: dt_guess.min(h.abs()),
            fevals: 0,
            failed: false,
            drift,
        };
        let radius = if h > 0.0 { self.cfg.radius } else { 0.0 };
        let r_flag = self.cfg.r_flag;
        let mut minima: Vec<(f64, f64)> = Vec::new();
        let mut hit: Option<Hit> = None;
        let mut obs = |bs: &mut Bs, ta: f64, ya: &S4, tb: f64, yb: &S4| -> bool {
            let turning = rr(ya) < 0.0 && rr(yb) >= 0.0 && h > 0.0;
            let mut tmin = None;
            if turning {
                // Bisection on the radial rate for the minimum.
                let (mut lo, mut hi, mut ylo) = (ta, tb, *ya);
                for _ in 0..200 {
                    if (hi - lo).abs() <= 1e-13 * (1.0 + hi.abs()) {
                        break;
                    }
                    let mid = 0.5 * (lo + hi);
                    let ym = bs.reach(lo, &ylo, mid);
                    if rr(&ym) < 0.0 {
                        lo = mid;
                        ylo = ym;
                    } else {
                        hi = mid;
                    }
                }
                tmin = Some((lo, ylo));
            }
            if radius > 0.0 {
                let bracket = match tmin {
                    Some((tm, ym)) if dist(&ym) <= radius => Some((ta, *ya, tm)),
                    Some((tm, ym)) if dist(yb) <= radius => Some((tm, ym, tb)),
                    None if dist(yb) <= radius => Some((ta, *ya, tb)),
                    _ => None,
                };
                if let Some((t_a, y_a, t_b)) = bracket {
                    let (mut lo, mut hi, mut ylo) = (t_a, t_b, y_a);
                    for _ in 0..200 {
                        if (hi - lo).abs() <= 1e-13 * (1.0 + hi.abs()) {
                            break;
                        }
                        let mid = 0.5 * (lo + hi);
                        let ym = bs.reach(lo, &ylo, mid);
                        if dist(&ym) > radius {
                            lo = mid;
                            ylo = ym;
                        } else {
                            hi = mid;
                        }
                    }
                    hit = Some(Hybrid::hit_at(
                        lo,
                        Vec3::new(ylo[0], ylo[1], 0.0),
                        Vec3::new(ylo[2], ylo[3], 0.0),
                    ));
                    return true;
                }
            }
            if let Some((tm, ym)) = tmin
                && dist(&ym) < r_flag
            {
                minima.push((tm, dist(&ym)));
            }
            false
        };
        let (_, y1, stopped) = bs.run(t, &y0, t1, &mut obs);
        log.fallback_work += bs.fevals;
        log.minima.extend(minima);
        if bs.failed {
            return None;
        }
        if stopped {
            return hit.map(Err);
        }
        let (r, v) = self.abs_state(
            t1,
            Vec3::new(y1[0], y1[1], 0.0),
            Vec3::new(y1[2], y1[3], 0.0),
        );
        (r.is_finite() && v.is_finite()).then_some(Ok((r, v)))
    }

    /// Moon-centric half drift of `dt` from (τ, ρ, w), with analytic
    /// minimum and crossing detection (forward only).
    fn moon_drift(
        &self,
        tau: f64,
        rho: Vec3,
        w: Vec3,
        dt: f64,
        log: &mut Log,
    ) -> Option<Result<(Vec3, Vec3), Hit>> {
        let mu = self.gm_m();
        if dt > 0.0 {
            let (hit, peri) = conic_events(mu, rho, w, dt, self.cfg.radius);
            if let Some(th) = hit {
                let (rh, wh) = universal_drift(mu, rho, w, th)?;
                return Some(Err(Hybrid::hit_at(tau + th, rh, wh)));
            }
            if let Some((tp, q)) = peri
                && q < self.cfg.r_flag
            {
                log.minima.push((tau + tp, q));
            }
        }
        universal_drift(mu, rho, w, dt).map(Ok)
    }

    /// Option E inside r_switch: `sub` drift–kick–drift substeps with the
    /// moon as central body and the planet's tide as the kick.
    fn step_e_moon(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        sub: u32,
        log: &mut Log,
    ) -> Option<Result<(Vec3, Vec3), Hit>> {
        let hs = (t1 - t) / sub as f64;
        let (mut rho, mut w) = (rho0, w0);
        for k in 0..sub {
            let tau = t + k as f64 * hs;
            match self.moon_drift(tau, rho, w, 0.5 * hs, log)? {
                Ok((a, b)) => (rho, w) = (a, b),
                Err(hit) => return Some(Err(hit)),
            }
            let tm = tau + 0.5 * hs;
            let (rm, _) = self.moon_state(tm);
            w += self.tide(rm, rho) * hs;
            match self.moon_drift(tm, rho, w, 0.5 * hs, log)? {
                Ok((a, b)) => (rho, w) = (a, b),
                Err(hit) => return Some(Err(hit)),
            }
            log.fallback_work += 1;
        }
        let (r, v) = self.abs_state(t1, rho, w);
        (r.is_finite() && v.is_finite()).then_some(Ok((r, v)))
    }

    /// Option E outside r_switch: `sub` planet-centred WH substeps, with
    /// Hermite minima between substep endpoints.
    fn step_e_planet(
        &self,
        t: f64,
        t1: f64,
        r0: Vec3,
        v0: Vec3,
        sub: u32,
        log: &mut Log,
    ) -> Option<Result<(Vec3, Vec3), Hit>> {
        let h = t1 - t;
        let hs = h / sub as f64;
        let (mut r, mut v) = (r0, v0);
        let (mut a0, mut b0) = self.rel_state(t, r, v);
        for k in 0..sub {
            let tau = t + k as f64 * hs;
            let tn = if k + 1 == sub { t1 } else { tau + hs };
            let (r1, v1) = self.wh_step(tau, tn, hs, r, v)?;
            let (a1, b1) = self.rel_state(tn, r1, v1);
            if h > 0.0 && a0.dot(b0) < 0.0 && a1.dot(b1) >= 0.0 {
                let d = closest_estimate(a0, b0, a1, b1, hs);
                if d < self.cfg.r_flag {
                    log.minima.push((tau + 0.5 * hs, d));
                }
            }
            (r, v, a0, b0) = (r1, v1, a1, b1);
            log.fallback_work += 1;
        }
        Some(Ok((r, v)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kepler::KeplerOrbit;

    fn pair() -> TwoBody {
        let q = 1e-5 / (1.0 + 1e-5);
        let om = (1.0f64 + 1e-5).sqrt();
        TwoBody::from_states(
            1.0,
            1e-5,
            (Vec3::new(-q, 0.0, 0.0), Vec3::new(0.0, -om * q, 0.0)),
            (
                Vec3::new(1.0 - q, 0.0, 0.0),
                Vec3::new(0.0, om * (1.0 - q), 0.0),
            ),
            0.0,
        )
        .unwrap()
    }

    #[test]
    fn universal_drift_matches_elliptic_and_hyperbolic_motion() {
        let mu = 2.0;
        let (r0, v0) = (Vec3::new(0.9, 0.2, 0.0), Vec3::new(-0.3, 1.4, 0.0));
        let o = KeplerOrbit::from_state(mu, r0, v0).unwrap();
        for dt in [1e-6, 0.03, 0.7, 3.0, -0.4] {
            let (r, v) = universal_drift(mu, r0, v0, dt).unwrap();
            let (re, ve) = o.state(dt).unwrap();
            assert!(
                (r - re).norm() < 1e-12 && (v - ve).norm() < 1e-12,
                "dt {dt}"
            );
        }
        // Hyperbolic: energy and angular momentum are conserved, and the
        // drift inverts.
        let (r0, v0) = (Vec3::new(1e-3, 2e-4, 0.0), Vec3::new(-0.05, 0.3, 0.0));
        let mu = 1e-5;
        let en = |r: Vec3, v: Vec3| 0.5 * v.norm2() - mu / r.norm();
        for dt in [1e-4, 0.01, 0.2] {
            let (r, v) = universal_drift(mu, r0, v0, dt).unwrap();
            assert!(((en(r, v) - en(r0, v0)) / en(r0, v0)).abs() < 1e-12);
            assert!((r.x * v.y - r.y * v.x - (r0.x * v0.y - r0.y * v0.x)).abs() < 1e-17);
            let (rb, vb) = universal_drift(mu, r, v, -dt).unwrap();
            let (er, ev) = ((rb - r0).norm() / r0.norm(), (vb - v0).norm() / v0.norm());
            assert!(er < 1e-12 && ev < 1e-12, "dt {dt}: {er:e} {ev:e}");
        }
    }

    /// The analytic crossing time agrees with a bisection along the drift.
    #[test]
    fn conic_crossing_matches_bisection() {
        let mu = 1e-5;
        for (r0, v0) in [
            (Vec3::new(4e-3, 1e-4, 0.0), Vec3::new(-0.2, 0.0, 0.0)),
            (Vec3::new(2e-3, 3e-4, 0.0), Vec3::new(-0.02, 0.015, 0.0)),
        ] {
            let (radius, dt) = (5e-4, 0.5);
            let (hit, _) = conic_events(mu, r0, v0, dt, radius);
            let th = hit.expect("crossing");
            let (mut lo, mut hi) = (0.0, th * 1.5);
            for _ in 0..100 {
                let mid = 0.5 * (lo + hi);
                if universal_drift(mu, r0, v0, mid).unwrap().0.norm() > radius {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            assert!((th - lo).abs() < 1e-12 * (1.0 + th), "{th} vs {lo}");
        }
        // A pass whose periapse is outside never crosses.
        let (hit, peri) = conic_events(
            mu,
            Vec3::new(4e-3, 2e-3, 0.0),
            Vec3::new(-0.2, 0.0, 0.0),
            0.5,
            5e-4,
        );
        assert!(hit.is_none() && peri.is_some());
    }

    /// Unflagged steps are bitwise the production CPU WH step (D and C).
    #[test]
    fn unflagged_steps_match_wh() {
        use crate::wh::WhTracers;
        use cosmos_core::scenario::ring_fixture;
        for scheme in [
            Scheme::D { tol: 1e-12 },
            Scheme::C {
                r_in: 0.0075,
                r_out: 0.045,
                tol: 1e-12,
            },
        ] {
            let sc = ring_fixture(32, 5, true);
            let dt = sc.period / 16.0;
            let mut wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
            let hy = Hybrid::new(
                Config {
                    scheme,
                    r_flag: 0.045,
                    radius: 0.0,
                },
                wh.perturber.unwrap(),
            );
            let mut trs: Vec<Tracer> = (0..wh.r.len())
                .map(|i| Tracer {
                    r: wh.r[i],
                    v: wh.v[i],
                    alive: true,
                })
                .collect();
            let mut log = Log::default();
            for k in 0..300u64 {
                for tr in &mut trs {
                    hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, tr, &mut log);
                }
                wh.step();
            }
            for (i, tr) in trs.iter().enumerate() {
                assert_eq!((tr.r, tr.v), (wh.r[i], wh.v[i]), "{scheme:?} tracer {i}");
            }
            assert_eq!(log.flagged_steps, 0);
        }
    }

    #[test]
    fn changeover_is_smooth_and_split_sums_to_the_full_force() {
        let (a, b) = (0.01, 0.05);
        for r in [0.0101, 0.02, 0.03, 0.0499] {
            let (k, dk) = changeover(r, a, b);
            let e = 1e-7;
            let num = (changeover(r + e, a, b).0 - changeover(r - e, a, b).0) / (2.0 * e);
            assert!(
                (dk - num).abs() < 1e-6 * (1.0 + dk.abs()),
                "{r}: {dk} vs {num}"
            );
            assert!((0.0..=1.0).contains(&k));
        }
        assert_eq!(changeover(0.005, a, b), (1.0, 0.0));
        assert_eq!(changeover(0.06, a, b), (0.0, 0.0));
        // Kick + drift accelerations add up to the full moon-relative force.
        let hy = Hybrid::new(
            Config {
                scheme: Scheme::C {
                    r_in: a,
                    r_out: b,
                    tol: 1e-12,
                },
                r_flag: 0.075,
                radius: 0.0,
            },
            pair(),
        );
        let t = 0.7;
        let (rm, _) = hy.moon_state(t);
        let rs = hy.moon.relative(t).unwrap();
        for rho in [Vec3::new(0.02, 0.01, 0.0), Vec3::new(-0.004, 0.003, 0.0)] {
            let r = rho + rm;
            let full = hy.accel_rel(t, rho);
            let kick = hy.kick_c(rs, r, a, b);
            let drift = hy.accel_drift(t, rho, a, b);
            // Drift is in the moon frame; the planet-centred kick adds to it.
            let sum = drift + kick;
            let planet = r * (-1.0 / (r.norm2() * r.norm()));
            let full_pc = full + planet - planet; // same frame as drift + kick
            assert!(
                (sum - full_pc).norm() < 1e-12 * full.norm().max(1e-9),
                "{:e}",
                (sum - full_pc).norm()
            );
        }
    }

    /// E's symmetric substeps reverse exactly up to round-off.
    #[test]
    fn moon_centric_step_reverses() {
        let tb = pair();
        let hy = Hybrid::new(
            Config {
                scheme: Scheme::E {
                    sub: 8,
                    r_switch: 0.015,
                },
                r_flag: 0.045,
                radius: 0.0,
            },
            tb,
        );
        let (rho, w) = (Vec3::new(3e-3, -1e-3, 0.0), Vec3::new(-0.01, 0.05, 0.0));
        let mut log = Log::default();
        let (r1, v1) = hy
            .step_e_moon(2.0, 2.16, rho, w, 8, &mut log)
            .unwrap()
            .unwrap();
        let (rho1, w1) = hy.rel_state(2.16, r1, v1);
        let (rb, vb) = hy
            .step_e_moon(2.16, 2.0, rho1, w1, 8, &mut log)
            .unwrap()
            .unwrap();
        let (rho_b, w_b) = hy.rel_state(2.0, rb, vb);
        assert!((rho_b - rho).norm() < 1e-14 && (w_b - w).norm() < 1e-13);
    }
}
