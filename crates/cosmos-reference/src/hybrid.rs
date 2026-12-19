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
    /// Option D with a time-symmetric fallback (EXP-040): `stages`-stage
    /// Gauss–Legendre collocation in moon-relative coordinates, with
    /// subdivision `sub` and switching rule `rule`.
    Dg { stages: usize, sub: Sub, rule: Rule },
    /// Option D with a Sundman-time symmetric fallback (EXP-042):
    /// `stages`-stage Gauss–Legendre collocation in fictitious time s with
    /// dt/ds = τ(ρ, v_ρ), N equal s-steps whose length is solved so the
    /// physical end time is the step's end, N the smallest power of two
    /// with Δs ≤ `sigma` (at most `nmax`), and switching rule `rule`.
    Ds {
        stages: usize,
        sigma: f64,
        nmax: u32,
        rule: Rule,
    },
}

/// How a Gauss–Legendre fallback step is subdivided.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sub {
    /// N equal substeps.
    Fixed(u32),
    /// The smallest power of two N whose own collocation path satisfies
    /// N ≥ h/(η·τ_min), with τ_min = min |ρ|/√(|v_ρ|² + 2Gm/|ρ|) over the
    /// path's stage points and endpoints. The path is the same set of points
    /// forwards and backwards, so the choice depends on no direction.
    Sym { eta: f64, nmax: u32 },
}

/// How a step chooses between the WH trial and the fallback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// D's rule: the fallback if the trial pair's estimate is inside r_f.
    Trial,
    /// Symmetric rejection: when the trial estimate is inside
    /// r_f·(1 + prescreen), compute the fallback and accept it only if its
    /// own pair (start, fallback end, and its path samples) is inside r_f;
    /// otherwise take the WH trial.
    Consistent { prescreen: f64 },
    /// Conservative uncertainty band: the fallback if the trial estimate is
    /// inside r_f·(1 + u).
    Band { u: f64 },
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
            Scheme::Dg { stages, sub, rule } => {
                let sub = match sub {
                    Sub::Fixed(n) => format!("N={n}"),
                    Sub::Sym { eta, nmax } => format!("sym η={eta} ≤{nmax}"),
                };
                let rule = match rule {
                    Rule::Trial => "trial".to_string(),
                    Rule::Consistent { prescreen } => format!("consistent {prescreen}"),
                    Rule::Band { u } => format!("band {u}"),
                };
                format!("D-GL{} {sub} {rule}", 2 * stages)
            }
            Scheme::Ds {
                stages,
                sigma,
                nmax,
                rule,
            } => {
                let rule = match rule {
                    Rule::Trial => "trial".to_string(),
                    Rule::Consistent { prescreen } => format!("consistent {prescreen}"),
                    Rule::Band { u } => format!("band {u}"),
                };
                format!("D-SGL{} σ={sigma} ≤{nmax} {rule}", 2 * stages)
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

/// Why a step left WH (EXP-043). Bit flags: several can apply to one step.
pub mod fact {
    /// The trial endpoint is non-finite, or the drift did not converge.
    pub const INV: u8 = 1;
    /// The step's start state is unbound about the planet.
    pub const UNB_START: u8 = 2;
    /// The trial is unbound about the planet: the drift refused the kicked
    /// state as unbound, or the trial endpoint is unbound (and INV does not
    /// hold). [`REFUSED`] tells the two apart.
    pub const UNB_TRIAL: u8 = 4;
    /// The trigger's closest-approach estimate is inside r_f.
    pub const CLOSE: u8 = 8;
    /// The estimate lies between r_f and the switching rule's widened
    /// threshold (Band, or Consistent's prescreen); a closeness test fired.
    pub const BAND: u8 = 16;
    /// The accepted fallback path reached the moon surface.
    pub const SURF: u8 = 32;
    /// Diagnostic qualifier of UNB_TRIAL: the elliptic drift refused the
    /// kicked state (`KeplerError::Unbound`), so the trial has no endpoint.
    /// Without it, an UNB_TRIAL trial was computed and its endpoint is
    /// unbound.
    pub const REFUSED: u8 = 64;
}

/// What happened to a step that left WH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The fallback result was taken.
    Accepted,
    /// The fallback was computed and not taken (symmetric rejection); the
    /// step took its WH trial.
    Rejected,
    /// The fallback failed (non-convergence, cap, non-finite).
    Failed,
}

/// Class of a step that left WH, from its facts (EXP-043).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepClass {
    /// Closeness without invalid or unbound facts.
    Genuine,
    /// Closeness together with an invalid or unbound fact.
    Mixed,
    /// An invalid or unbound fact without closeness.
    NonEncounter,
}

/// One step that left WH: start time, facts, moon distance at the start and
/// outcome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepFacts {
    pub t: f64,
    pub facts: u8,
    pub d_start: f64,
    pub outcome: Outcome,
}

impl StepFacts {
    /// Protocol-defined class (EXP-043 as registered): closeness is F-close
    /// only (estimate inside r_f). A step sent to the fallback by a rule's
    /// widened threshold alone (BAND, no other fact) has no protocol class
    /// and returns `None`.
    pub fn class_protocol(&self) -> Option<StepClass> {
        let close = self.facts & fact::CLOSE != 0;
        let odd = self.facts & (fact::INV | fact::UNB_START | fact::UNB_TRIAL) != 0;
        match (close, odd) {
            (true, false) => Some(StepClass::Genuine),
            (true, true) => Some(StepClass::Mixed),
            (false, true) => Some(StepClass::NonEncounter),
            (false, false) => None,
        }
    }

    /// Extended class (producer note 3): closeness is F-close or BAND.
    pub fn class(&self) -> StepClass {
        let close = self.facts & (fact::CLOSE | fact::BAND) != 0;
        let odd = self.facts & (fact::INV | fact::UNB_START | fact::UNB_TRIAL) != 0;
        match (close, odd) {
            (true, false) => StepClass::Genuine,
            (true, true) => StepClass::Mixed,
            // A step leaves WH only through closeness or a failed trial, so
            // (false, false) cannot be recorded; class it with the odd ones.
            (false, _) => StepClass::NonEncounter,
        }
    }
}

/// Why a WH trial step was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrialFail {
    Unbound,
    NoConvergence,
    NonFinite,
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
    /// Gauss–Legendre fallback (EXP-040): collocation solves, fixed-point
    /// sweeps, solves that did not converge, the most sweeps in one solve,
    /// substeps taken, the largest subdivision and fallback evaluations
    /// that were computed but not accepted (symmetric rejection).
    pub gl_solves: u64,
    pub gl_sweeps: u64,
    pub gl_nonconv: u64,
    pub gl_max_sweeps: u32,
    pub gl_substeps: u64,
    pub gl_max_n: u32,
    pub gl_rejected: u64,
    /// Sundman-time fallback (EXP-042): failures by reason (collocation not
    /// converged at the cap, endpoint synchronization failed, subdivision
    /// cap exceeded, non-finite), synchronization iterations (total, most
    /// in one solve), largest synchronization residual |t_N − t1|/|h|, and
    /// the most collocation solves in one flagged step.
    pub ds_fail: [u64; 4],
    pub ds_sync_iters: u64,
    pub ds_max_sync: u32,
    pub ds_max_resid: f64,
    pub ds_max_step_solves: u64,
    /// Segments where σ was halved because a σ-step did not converge.
    pub ds_halved: u64,
    /// Synchronizations that stopped at the noise floor of T_N.
    pub ds_floor: u64,
    /// EXP-043 accounting (D, E, Dg, Ds): steps whose fallback was computed,
    /// split by outcome. attempted = accepted + rejected + failed.
    /// `flagged_steps` keeps its meaning (steps whose fallback was taken,
    /// plus D/E failures).
    pub fallback_attempted: u64,
    pub fallback_accepted: u64,
    pub fallback_rejected: u64,
    pub fallback_failed: u64,
    /// Gauss–Legendre work spent on rejected attempts (included in the gl_*
    /// totals above; accepted work is the difference).
    pub rej_gl_solves: u64,
    pub rej_gl_sweeps: u64,
    pub rej_gl_substeps: u64,
    /// Every step that left WH, with its facts and outcome.
    pub steps: Vec<StepFacts>,
}

impl Log {
    fn record(&mut self, t: f64, facts: u8, d_start: f64, outcome: Outcome) {
        self.fallback_attempted += 1;
        match outcome {
            Outcome::Accepted => self.fallback_accepted += 1,
            Outcome::Rejected => self.fallback_rejected += 1,
            Outcome::Failed => self.fallback_failed += 1,
        }
        self.steps.push(StepFacts {
            t,
            facts,
            d_start,
            outcome,
        });
    }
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
    pub fn wh_step(&self, t0: f64, t1: f64, h: f64, r: Vec3, v: Vec3) -> Option<(Vec3, Vec3)> {
        self.wh_trial(t0, t1, h, r, v).ok()
    }

    /// [`Self::wh_step`] with the reason a trial is refused (EXP-043 facts).
    /// The arithmetic is the same, so a successful trial is bitwise equal.
    pub fn wh_trial(
        &self,
        t0: f64,
        t1: f64,
        h: f64,
        r: Vec3,
        v: Vec3,
    ) -> Result<(Vec3, Vec3), TrialFail> {
        let rs0 = self.moon.relative(t0).expect("bound");
        let half = 0.5 * h;
        let v = v + self.pert(rs0, r) * half;
        let (r1, v1, _) = kepler_drift(self.gm_p(), r, v, h).map_err(|e| match e {
            crate::kepler::KeplerError::Unbound => TrialFail::Unbound,
            crate::kepler::KeplerError::NoConvergence { .. } => TrialFail::NoConvergence,
        })?;
        let rs1 = self.moon.relative(t1).expect("bound");
        let v1 = v1 + self.pert(rs1, r1) * half;
        if r1.is_finite() && v1.is_finite() {
            Ok((r1, v1))
        } else {
            Err(TrialFail::NonFinite)
        }
    }

    /// Two-body energy about the planet in planet-centred coordinates (the
    /// drift's bound test).
    pub fn planet_energy(&self, r: Vec3, v: Vec3) -> f64 {
        0.5 * v.norm2() - self.gm_p() / r.norm()
    }

    /// Facts known before the switching decision: invalid or unbound trial,
    /// unbound start, and closeness against `r_f` and the rule's widened
    /// threshold `r_wide` (≥ r_f).
    fn pre_facts(
        &self,
        tr: &Tracer,
        trial: &Result<(Vec3, Vec3), TrialFail>,
        d_hat: Option<f64>,
        r_wide: f64,
    ) -> u8 {
        let mut f = 0;
        match trial {
            Err(TrialFail::Unbound) => f |= fact::UNB_TRIAL | fact::REFUSED,
            Err(_) => f |= fact::INV,
            Ok((r, v)) if self.planet_energy(*r, *v) >= 0.0 => f |= fact::UNB_TRIAL,
            Ok(_) => {}
        }
        if self.planet_energy(tr.r, tr.v) >= 0.0 {
            f |= fact::UNB_START;
        }
        if let Some(d) = d_hat {
            if d < self.cfg.r_flag {
                f |= fact::CLOSE;
            } else if d < r_wide {
                f |= fact::BAND;
            }
        }
        f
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

// ------------------------------------------------- Gauss–Legendre (EXP-040)

/// Butcher tableau of the s-stage Gauss–Legendre collocation method (s ≤ 8).
struct GlTab {
    c: Vec<f64>,
    a: Vec<Vec<f64>>,
    b: Vec<f64>,
}

/// Nodes: roots of the shifted Legendre polynomial (Newton on the
/// recurrence); weights 1/((1 − x²)P′²); a_ij = ∫₀^{c_i} L_j by the same
/// Gauss rule, with L_j in product form.
fn gl_tab(s: usize) -> &'static GlTab {
    static T: [std::sync::OnceLock<GlTab>; 9] = [const { std::sync::OnceLock::new() }; 9];
    assert!((1..=8).contains(&s), "Gauss–Legendre stages {s}");
    T[s].get_or_init(|| {
        let mut nodes: Vec<(f64, f64)> = (0..s)
            .map(|i| {
                let mut z = (std::f64::consts::PI * (i as f64 + 0.75) / (s as f64 + 0.5)).cos();
                let mut dp = 1.0;
                for _ in 0..100 {
                    let (mut p0, mut p1) = (1.0, z);
                    for k in 2..=s {
                        let p2 = ((2 * k - 1) as f64 * z * p1 - (k - 1) as f64 * p0) / k as f64;
                        p0 = p1;
                        p1 = p2;
                    }
                    dp = s as f64 * (z * p1 - p0) / (z * z - 1.0);
                    let dz = p1 / dp;
                    z -= dz;
                    if dz.abs() < 1e-17 {
                        break;
                    }
                }
                (0.5 * (1.0 + z), 1.0 / ((1.0 - z * z) * dp * dp))
            })
            .collect();
        if s == 1 {
            nodes = vec![(0.5, 1.0)];
        }
        nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let c: Vec<f64> = nodes.iter().map(|n| n.0).collect();
        let b: Vec<f64> = nodes.iter().map(|n| n.1).collect();
        let lag = |j: usize, x: f64| {
            (0..s)
                .filter(|&m| m != j)
                .map(|m| (x - c[m]) / (c[j] - c[m]))
                .product::<f64>()
        };
        let a = (0..s)
            .map(|i| {
                (0..s)
                    .map(|j| c[i] * (0..s).map(|k| b[k] * lag(j, c[i] * c[k])).sum::<f64>())
                    .collect()
            })
            .collect();
        GlTab { c, a, b }
    })
}

/// Output of one Gauss–Legendre fallback segment.
struct GlSeg {
    end: Result<(Vec3, Vec3), Hit>,
    /// Smallest moon distance over the stage points and substep endpoints.
    path_min: f64,
    /// Smallest local passage time τ over the same points.
    tau_min: f64,
    minima: Vec<(f64, f64)>,
    n: u32,
    /// The Sundman step length Δs (NaN for physical-time subdivision).
    step: f64,
}

impl Hybrid {
    fn rel_f(&self, t: f64, y: &S4) -> S4 {
        let a = self.accel_rel(t, Vec3::new(y[0], y[1], 0.0));
        [y[2], y[3], a.x, a.y]
    }

    /// Local passage time |ρ|/√(|v_ρ|² + 2Gm/|ρ|) at a moon-relative state.
    fn tau_of(&self, y: &S4) -> f64 {
        let d = dist(y);
        let v2 = y[2] * y[2] + y[3] * y[3];
        d / (v2 + 2.0 * self.gm_m() / d).sqrt()
    }

    /// One collocation solve of `hs` from (τ, y): the end state, the
    /// smallest stage distance and stage passage time; None if the
    /// fixed-point iteration does not converge.
    fn gl_step(
        &self,
        tau: f64,
        y: &S4,
        hs: f64,
        s: usize,
        log: &mut Log,
    ) -> Option<(S4, f64, f64)> {
        let g = gl_tab(s);
        let f0 = self.rel_f(tau, y);
        let mut z: Vec<S4> =
            g.c.iter()
                .map(|&c| std::array::from_fn(|k| c * hs * f0[k]))
                .collect();
        let rs = dist(y).max(1e-300);
        let ws = y[2].hypot(y[3]).max(1e-300);
        let mut prev = f64::INFINITY;
        let mut converged = false;
        let mut sweeps = 0u32;
        let mut fz: Vec<S4> = vec![[0.0; 4]; s];
        for _ in 0..100 {
            sweeps += 1;
            for i in 0..s {
                let yi: S4 = std::array::from_fn(|k| y[k] + z[i][k]);
                fz[i] = self.rel_f(tau + g.c[i] * hs, &yi);
            }
            let mut inc = 0.0f64;
            for i in 0..s {
                let mut zn = [0.0; 4];
                for k in 0..4 {
                    let mut acc = 0.0;
                    for j in 0..s {
                        acc += g.a[i][j] * fz[j][k];
                    }
                    zn[k] = hs * acc;
                }
                let dr = (zn[0] - z[i][0]).hypot(zn[1] - z[i][1]) / rs;
                let dv = (zn[2] - z[i][2]).hypot(zn[3] - z[i][3]) / ws;
                inc = inc.max(dr).max(dv);
                z[i] = zn;
            }
            if inc <= 4e-16 || (sweeps >= 3 && inc >= prev && inc <= 1e-12) {
                converged = true;
                break;
            }
            if sweeps >= 6 && inc >= prev {
                break;
            }
            prev = inc;
        }
        log.gl_solves += 1;
        log.gl_sweeps += sweeps as u64;
        log.gl_max_sweeps = log.gl_max_sweeps.max(sweeps);
        if !converged {
            log.gl_nonconv += 1;
            return None;
        }
        let mut stage_min = f64::INFINITY;
        let mut tau_min = f64::INFINITY;
        let mut yn = *y;
        for i in 0..s {
            let yi: S4 = std::array::from_fn(|k| y[k] + z[i][k]);
            stage_min = stage_min.min(dist(&yi));
            tau_min = tau_min.min(self.tau_of(&yi));
            fz[i] = self.rel_f(tau + g.c[i] * hs, &yi);
        }
        for k in 0..4 {
            let mut acc = 0.0;
            for i in 0..s {
                acc += g.b[i] * fz[i][k];
            }
            yn[k] += hs * acc;
        }
        (yn.iter().all(|x| x.is_finite())).then_some((yn, stage_min, tau_min))
    }

    /// State at τ_b from (τ_a, y_a) by one solve, halving into more solves
    /// if it does not converge.
    fn gl_reach(&self, ta: f64, ya: &S4, tb: f64, s: usize, log: &mut Log) -> Option<S4> {
        for k in 0..12u32 {
            let m = 1u32 << k;
            let hs = (tb - ta) / m as f64;
            let mut y = *ya;
            let mut ok = true;
            for j in 0..m {
                match self.gl_step(ta + j as f64 * hs, &y, hs, s, log) {
                    Some((yn, _, _)) => y = yn,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                return Some(y);
            }
        }
        None
    }

    /// N equal collocation substeps from (t, ρ₀, w₀) to t1, with minima and
    /// (forward only) surface crossings located by bisection.
    #[allow(clippy::too_many_arguments)]
    fn gl_run(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        s: usize,
        n: u32,
        log: &mut Log,
    ) -> Option<GlSeg> {
        let h = t1 - t;
        let hs = h / n as f64;
        let mut y: S4 = [rho0.x, rho0.y, w0.x, w0.y];
        let mut path_min = dist(&y);
        let mut tau_min = self.tau_of(&y);
        let mut minima = Vec::new();
        let radius = if h > 0.0 { self.cfg.radius } else { 0.0 };
        for k in 0..n {
            let ta = t + k as f64 * hs;
            let tb = if k + 1 == n { t1 } else { ta + hs };
            let (yb, smin, tmin) = self.gl_step(ta, &y, tb - ta, s, log)?;
            log.gl_substeps += 1;
            path_min = path_min.min(smin).min(dist(&yb));
            tau_min = tau_min.min(tmin).min(self.tau_of(&yb));
            if h > 0.0 {
                let turning = rr(&y) < 0.0 && rr(&yb) >= 0.0;
                let mut tm = None;
                if turning {
                    let (mut lo, mut hi, mut ylo) = (ta, tb, y);
                    for _ in 0..200 {
                        if (hi - lo).abs() <= 1e-13 * (1.0 + hi.abs()) {
                            break;
                        }
                        let mid = 0.5 * (lo + hi);
                        let ym = self.gl_reach(lo, &ylo, mid, s, log)?;
                        if rr(&ym) < 0.0 {
                            lo = mid;
                            ylo = ym;
                        } else {
                            hi = mid;
                        }
                    }
                    tm = Some((lo, ylo));
                    path_min = path_min.min(dist(&ylo));
                }
                if radius > 0.0 {
                    let bracket = match tm {
                        Some((tmm, ym)) if dist(&ym) <= radius => Some((ta, y, tmm)),
                        Some((tmm, ym)) if dist(&yb) <= radius => Some((tmm, ym, tb)),
                        None if dist(&yb) <= radius => Some((ta, y, tb)),
                        _ => None,
                    };
                    if let Some((t_a, y_a, t_b)) = bracket {
                        let (mut lo, mut hi, mut ylo) = (t_a, t_b, y_a);
                        for _ in 0..200 {
                            if (hi - lo).abs() <= 1e-13 * (1.0 + hi.abs()) {
                                break;
                            }
                            let mid = 0.5 * (lo + hi);
                            let ym = self.gl_reach(lo, &ylo, mid, s, log)?;
                            if dist(&ym) > radius {
                                lo = mid;
                                ylo = ym;
                            } else {
                                hi = mid;
                            }
                        }
                        let hit = Hybrid::hit_at(
                            lo,
                            Vec3::new(ylo[0], ylo[1], 0.0),
                            Vec3::new(ylo[2], ylo[3], 0.0),
                        );
                        return Some(GlSeg {
                            end: Err(hit),
                            path_min,
                            tau_min,
                            minima,
                            n,
                            step: f64::NAN,
                        });
                    }
                }
                if let Some((tmm, ym)) = tm
                    && dist(&ym) < self.cfg.r_flag
                {
                    minima.push((tmm, dist(&ym)));
                }
            }
            y = yb;
        }
        let (r, v) = self.abs_state(t1, Vec3::new(y[0], y[1], 0.0), Vec3::new(y[2], y[3], 0.0));
        (r.is_finite() && v.is_finite()).then_some(GlSeg {
            end: Ok((r, v)),
            path_min,
            tau_min,
            minima,
            n,
            step: f64::NAN,
        })
    }

    /// Gauss–Legendre fallback over a base step with the chosen subdivision.
    #[allow(clippy::too_many_arguments)]
    fn gl_segment(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        d_trial: f64,
        s: usize,
        sub: Sub,
        log: &mut Log,
    ) -> Option<GlSeg> {
        let h = (t1 - t).abs();
        let out = match sub {
            Sub::Fixed(n) => self.gl_run(t, t1, rho0, w0, s, n, log),
            Sub::Sym { eta, nmax } => {
                let need = |tau: f64| -> u32 {
                    let q = (h / (eta * tau)).ceil();
                    if q.is_finite() && q < nmax as f64 {
                        (q as u32).max(1)
                    } else {
                        nmax
                    }
                };
                let pow2 = |q: u32| q.max(1).next_power_of_two().min(nmax);
                // Starting guess from the trial estimate only; the accepted N
                // depends on the collocation path alone.
                let w0n = w0.norm();
                let d0 = d_trial.max(1e-300).min(rho0.norm());
                let tau0 = d0 / (w0n * w0n + 2.0 * self.gm_m() / d0).sqrt();
                // Ascend until the path is consistent with its subdivision,
                // then descend to the smallest consistent power of two.
                let mut n = pow2(need(tau0));
                let mut bad = 0u32;
                let mut cur: Option<GlSeg> = None;
                for _ in 0..40 {
                    let seg = self.gl_run(t, t1, rho0, w0, s, n, log);
                    match seg {
                        Some(g) if need(g.tau_min) <= n => {
                            cur = Some(g);
                            break;
                        }
                        other => {
                            bad = bad.max(n);
                            if n >= nmax {
                                break;
                            }
                            let want = other.map(|g| need(g.tau_min)).unwrap_or(2 * n);
                            n = pow2(want.max(2 * n));
                        }
                    }
                }
                let mut best = cur;
                if best.is_some() {
                    while n > 1 && n / 2 > bad {
                        match self.gl_run(t, t1, rho0, w0, s, n / 2, log) {
                            Some(g) if need(g.tau_min) <= n / 2 => {
                                n /= 2;
                                best = Some(g);
                            }
                            _ => break,
                        }
                    }
                }
                best
            }
        };
        if let Some(g) = &out {
            log.gl_max_n = log.gl_max_n.max(g.n);
        }
        out
    }

    /// EXP-043 seam diagnostic, not a scored path: one step with the
    /// switching decision forced. `fallback` true takes the scheme's
    /// fallback result (D: BS; Dg/Ds: the symmetric segment), false takes
    /// the WH trial. Returns false, leaving the tracer unchanged, when the
    /// forced choice does not exist (no finite trial, or the fallback
    /// failed). Absorption is applied as in a normal step.
    pub fn step_forced(
        &self,
        t: f64,
        t1: f64,
        h: f64,
        tr: &mut Tracer,
        log: &mut Log,
        fallback: bool,
    ) -> bool {
        if !tr.alive {
            return false;
        }
        let trial = self.wh_step(t, t1, h, tr.r, tr.v);
        if !fallback {
            return match trial {
                Some((r, v)) => {
                    tr.r = r;
                    tr.v = v;
                    true
                }
                None => false,
            };
        }
        let (rho0, w0) = self.rel_state(t, tr.r, tr.v);
        let end = match self.cfg.scheme {
            Scheme::D { tol } => match self.step_d(t, t1, rho0, w0, tol, log) {
                Some(Ok((r, v))) => Ok((r, v)),
                Some(Err(hit)) => Err(hit),
                None => return false,
            },
            Scheme::Dg { .. } | Scheme::Ds { .. } => {
                let dw = trial.map_or(0.0, |(r, v)| {
                    let (a1, b1) = self.rel_state(t1, r, v);
                    closest_estimate(rho0, w0, a1, b1, h)
                });
                match self.fallback_seg(t, t1, rho0, w0, dw, log) {
                    Some(g) => g.end,
                    None => return false,
                }
            }
            _ => return false,
        };
        match end {
            Ok((r, v)) => {
                tr.r = r;
                tr.v = v;
            }
            Err(hit) => {
                tr.alive = false;
                let (r, v) = self.abs_state(hit.t, hit.rho, hit.w);
                tr.r = r;
                tr.v = v;
                log.hit = Some(hit);
            }
        }
        true
    }

    /// Option D with the Gauss–Legendre fallback and switching `rule`.
    #[allow(clippy::too_many_arguments)]
    fn step_dg(&self, t: f64, t1: f64, h: f64, tr: &mut Tracer, log: &mut Log, rule: Rule) {
        let tf = self.wh_trial(t, t1, h, tr.r, tr.v);
        let trial = tf.ok();
        let (rho0, w0) = self.rel_state(t, tr.r, tr.v);
        let d_w = trial.map(|(r, v)| {
            let (a1, b1) = self.rel_state(t1, r, v);
            closest_estimate(rho0, w0, a1, b1, h)
        });
        if d_w.is_none() {
            log.invalid_trials += 1;
        }
        let dw = d_w.unwrap_or(0.0);
        let rf = self.cfg.r_flag;
        let r_wide = match rule {
            Rule::Trial => rf,
            Rule::Band { u } => rf * (1.0 + u),
            Rule::Consistent { prescreen } => rf * (1.0 + prescreen),
        };
        let d0 = rho0.norm();
        let mut pre: Option<GlSeg> = None;
        let use_b = match rule {
            Rule::Trial => dw < rf,
            Rule::Band { u } => dw < rf * (1.0 + u),
            Rule::Consistent { prescreen } => {
                if trial.is_some() && dw >= rf * (1.0 + prescreen) {
                    false
                } else {
                    let snap = (log.gl_solves, log.gl_sweeps, log.gl_substeps);
                    match self.fallback_seg(t, t1, rho0, w0, dw, log) {
                        None => {
                            let f = self.pre_facts(tr, &tf, d_w, r_wide);
                            log.record(t, f, d0, Outcome::Failed);
                            log.failed = true;
                            return;
                        }
                        Some(g) => {
                            let inside = match g.end {
                                Err(_) => true,
                                Ok((r1, v1)) => {
                                    let (a1, b1) = self.rel_state(t1, r1, v1);
                                    closest_estimate(rho0, w0, a1, b1, h).min(g.path_min) < rf
                                }
                            };
                            let take = inside || trial.is_none();
                            if !take {
                                log.gl_rejected += 1;
                                log.rej_gl_solves += log.gl_solves - snap.0;
                                log.rej_gl_sweeps += log.gl_sweeps - snap.1;
                                log.rej_gl_substeps += log.gl_substeps - snap.2;
                                let f = self.pre_facts(tr, &tf, d_w, r_wide);
                                log.record(t, f, d0, Outcome::Rejected);
                            }
                            pre = Some(g);
                            take
                        }
                    }
                }
            }
        };
        if !use_b {
            let (r, v) = trial.expect("finite trial");
            tr.r = r;
            tr.v = v;
            return;
        }
        log.flagged_steps += 1;
        let facts = self.pre_facts(tr, &tf, d_w, r_wide);
        let seg = match pre {
            Some(g) => Some(g),
            None => self.fallback_seg(t, t1, rho0, w0, dw, log),
        };
        match seg {
            None => {
                log.record(t, facts, d0, Outcome::Failed);
                log.failed = true;
            }
            Some(g) => {
                log.fallback_work += g.n as u64;
                log.minima.extend(g.minima);
                let surf = if g.end.is_err() { fact::SURF } else { 0 };
                log.record(t, facts | surf, d0, Outcome::Accepted);
                match g.end {
                    Ok((r, v)) => {
                        tr.r = r;
                        tr.v = v;
                    }
                    Err(hit) => {
                        tr.alive = false;
                        let (r, v) = self.abs_state(hit.t, hit.rho, hit.w);
                        tr.r = r;
                        tr.v = v;
                        log.hit = Some(hit);
                    }
                }
            }
        }
    }

    /// Accurate integration of one base step without a surface (EXP-040
    /// Part C truth): the smallest moon distance over the path (stage
    /// points, substep endpoints and located minima) and the end state.
    pub fn accurate_step(&self, t: f64, t1: f64, r: Vec3, v: Vec3) -> Option<(f64, Vec3, Vec3)> {
        if !matches!(self.cfg.scheme, Scheme::Dg { .. } | Scheme::Ds { .. }) {
            return None;
        }
        let probe = Hybrid {
            cfg: Config {
                radius: 0.0,
                r_flag: f64::INFINITY,
                ..self.cfg
            },
            moon: self.moon,
        };
        let mut log = Log::default();
        let (rho0, w0) = probe.rel_state(t, r, v);
        let g = probe.fallback_seg(t, t1, rho0, w0, rho0.norm(), &mut log)?;
        let Ok((r1, v1)) = g.end else { return None };
        let m = g.minima.iter().map(|x| x.1).fold(g.path_min, f64::min);
        Some((m, r1, v1))
    }

    /// Fallback-only reversibility (EXP-040 Part A): the Gauss–Legendre
    /// segment forward over [t, t1] from (r, v) and back again; the relative
    /// position error, and N each way. No surface.
    pub fn gl_fallback_round_trip(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
    ) -> Option<(f64, u32, u32)> {
        self.fallback_round_trip_log(t, t1, r, v)
            .ok()
            .map(|x| (x.0, x.1, x.2))
    }

    /// As [`Hybrid::gl_fallback_round_trip`] for either symmetric fallback
    /// (Dg or Ds), also returning the solver log of both directions; Err
    /// carries the log of a failed attempt.
    pub fn fallback_round_trip_log(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
    ) -> Result<(f64, u32, u32, Log), Box<Log>> {
        self.fallback_round_trip_steps(t, t1, r, v)
            .map(|x| (x.0, x.1, x.2, x.3))
    }

    /// As [`Hybrid::fallback_round_trip_log`], also returning the Sundman
    /// step lengths |Δs| forward and backward (NaN for Dg).
    #[allow(clippy::type_complexity)]
    pub fn fallback_round_trip_steps(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
    ) -> Result<(f64, u32, u32, Log, f64, f64), Box<Log>> {
        let mut log = Log::default();
        if !matches!(self.cfg.scheme, Scheme::Dg { .. } | Scheme::Ds { .. }) {
            return Err(Box::new(log));
        }
        let (rho0, w0) = self.rel_state(t, r, v);
        let probe = Hybrid {
            cfg: Config {
                radius: 0.0,
                ..self.cfg
            },
            moon: self.moon,
        };
        let Some(f) = probe.fallback_seg(t, t1, rho0, w0, rho0.norm(), &mut log) else {
            return Err(Box::new(log));
        };
        let Ok((r1, v1)) = f.end else {
            return Err(Box::new(log));
        };
        let (rho1, w1) = probe.rel_state(t1, r1, v1);
        let Some(b) = probe.fallback_seg(t1, t, rho1, w1, rho1.norm(), &mut log) else {
            return Err(Box::new(log));
        };
        let Ok((rb, _)) = b.end else {
            return Err(Box::new(log));
        };
        Ok((
            (rb - r).norm() / r.norm(),
            f.n,
            b.n,
            log,
            f.step.abs(),
            b.step.abs(),
        ))
    }

    /// One base step of the configured symmetric fallback alone (no
    /// surface, minima recorded): the planet-centred end state, the path's
    /// smallest moon distance and N; and the solver log (EXP-042).
    #[allow(clippy::type_complexity)]
    pub fn fallback_once(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
    ) -> (Option<(Vec3, Vec3, f64, u32)>, Log) {
        let probe = Hybrid {
            cfg: Config {
                radius: 0.0,
                r_flag: f64::INFINITY,
                ..self.cfg
            },
            moon: self.moon,
        };
        let mut log = Log::default();
        let (rho0, w0) = probe.rel_state(t, r, v);
        let out = probe
            .fallback_seg(t, t1, rho0, w0, rho0.norm(), &mut log)
            .and_then(|g| {
                let m = g.minima.iter().map(|x| x.1).fold(g.path_min, f64::min);
                g.end.ok().map(|(r1, v1)| (r1, v1, m, g.n))
            });
        (out, log)
    }

    /// Independent check for EXP-042: `sub` moon-centred drift–kick–drift
    /// substeps (exact universal-variable Kepler drifts about the moon, the
    /// planet's tide as kicks) over one base step, no surface. Planet-centred
    /// end state.
    pub fn kepler_split_once(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
        sub: u32,
    ) -> Option<(Vec3, Vec3)> {
        let probe = Hybrid {
            cfg: Config {
                radius: 0.0,
                r_flag: f64::INFINITY,
                ..self.cfg
            },
            moon: self.moon,
        };
        let mut log = Log::default();
        let (rho0, w0) = probe.rel_state(t, r, v);
        probe.step_e_moon(t, t1, rho0, w0, sub, &mut log)?.ok()
    }

    /// BS over one base step in moon-relative coordinates, no surface: the
    /// planet-centred end state and the smallest recorded moon distance.
    pub fn bs_once(
        &self,
        t: f64,
        t1: f64,
        r: Vec3,
        v: Vec3,
        tol: f64,
    ) -> Option<(Vec3, Vec3, f64)> {
        let probe = Hybrid {
            cfg: Config {
                radius: 0.0,
                r_flag: f64::INFINITY,
                ..self.cfg
            },
            moon: self.moon,
        };
        let mut log = Log::default();
        let (rho0, w0) = probe.rel_state(t, r, v);
        let end = probe.step_d(t, t1, rho0, w0, tol, &mut log)?.ok()?;
        let m = log.minima.iter().map(|x| x.1).fold(rho0.norm(), f64::min);
        Some((end.0, end.1, m))
    }

    /// The configured symmetric fallback over one base step.
    fn fallback_seg(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        dw: f64,
        log: &mut Log,
    ) -> Option<GlSeg> {
        match self.cfg.scheme {
            Scheme::Dg { stages, sub, .. } => {
                self.gl_segment(t, t1, rho0, w0, dw, stages, sub, log)
            }
            Scheme::Ds {
                stages,
                sigma,
                nmax,
                ..
            } => {
                let before = log.gl_solves;
                let out = self.ds_segment(t, t1, rho0, w0, dw, stages, sigma, nmax, log);
                log.ds_max_step_solves = log.ds_max_step_solves.max(log.gl_solves - before);
                out
            }
            _ => None,
        }
    }
}

// ------------------------------------------- Sundman time (EXP-042)

/// Moon-relative state extended with elapsed physical time since the
/// segment's start: (ρx, ρy, vx, vy, t − t₀).
type S5 = [f64; 5];

/// A Sundman-time run: end state, path minimum, minima, surface crossing.
type DsRun = (S5, f64, Vec<(f64, f64)>, Option<Hit>);

/// Why a Sundman-time fallback step failed (index into `Log::ds_fail`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsFail {
    /// The endpoint run did not converge at the selected N.
    NonConverged = 0,
    /// The step length could not be solved to land on the end time.
    Sync = 1,
    /// The path needed more than `nmax` s-steps.
    Cap = 2,
    NonFinite = 3,
}

impl Hybrid {
    /// dZ/ds = τ(y)·(v_ρ, a(t₀ + Z₄, ρ), 1), τ the local passage time.
    fn ds_f(&self, t0: f64, z: &S5) -> S5 {
        let y: S4 = [z[0], z[1], z[2], z[3]];
        let g = self.tau_of(&y);
        let a = self.accel_rel(t0 + z[4], Vec3::new(z[0], z[1], 0.0));
        [g * z[2], g * z[3], g * a.x, g * a.y, g]
    }

    /// One Gauss–Legendre collocation solve of `ds` in Sundman time: the
    /// end state and the smallest stage distance; None if the stage
    /// iteration does not converge.
    fn ds_step(&self, t0: f64, z: &S5, ds: f64, s: usize, log: &mut Log) -> Option<(S5, f64)> {
        self.ds_step_k(t0, z, ds, s, None, log).map(|x| (x.0, x.1))
    }

    /// As [`Hybrid::ds_step`], starting the stage iteration from `warm`
    /// (the previous equal step's stage increments) when given, and also
    /// returning the converged stage increments.
    #[allow(clippy::type_complexity)]
    fn ds_step_k(
        &self,
        t0: f64,
        z: &S5,
        ds: f64,
        s: usize,
        warm: Option<&[S5]>,
        log: &mut Log,
    ) -> Option<(S5, f64, Vec<S5>)> {
        let g = gl_tab(s);
        let f0 = self.ds_f(t0, z);
        let mut k: Vec<S5> = match warm {
            Some(w) if w.len() == s => w.to_vec(),
            _ => {
                g.c.iter()
                    .map(|&c| std::array::from_fn(|i| c * ds * f0[i]))
                    .collect()
            }
        };
        let rs = z[0].hypot(z[1]).max(1e-300);
        let ws = z[2].hypot(z[3]).max(1e-300);
        let ts = (ds * f0[4]).abs().max(1e-300);
        let mut prev = f64::INFINITY;
        let mut converged = false;
        let mut sweeps = 0u32;
        let mut fz: Vec<S5> = vec![[0.0; 5]; s];
        for _ in 0..100 {
            sweeps += 1;
            for i in 0..s {
                let zi: S5 = std::array::from_fn(|j| z[j] + k[i][j]);
                fz[i] = self.ds_f(t0, &zi);
            }
            let mut inc = 0.0f64;
            for i in 0..s {
                let mut kn = [0.0; 5];
                for (j, x) in kn.iter_mut().enumerate() {
                    let mut acc = 0.0;
                    for m in 0..s {
                        acc += g.a[i][m] * fz[m][j];
                    }
                    *x = ds * acc;
                }
                let dr = (kn[0] - k[i][0]).hypot(kn[1] - k[i][1]) / rs;
                let dv = (kn[2] - k[i][2]).hypot(kn[3] - k[i][3]) / ws;
                let dt = (kn[4] - k[i][4]).abs() / ts;
                inc = inc.max(dr).max(dv).max(dt);
                k[i] = kn;
            }
            if !inc.is_finite() {
                break;
            }
            if inc <= 4e-16 || (sweeps >= 3 && inc >= prev && inc <= 1e-12) {
                converged = true;
                break;
            }
            if sweeps >= 6 && inc >= prev {
                break;
            }
            prev = inc;
        }
        log.gl_solves += 1;
        log.gl_sweeps += sweeps as u64;
        log.gl_max_sweeps = log.gl_max_sweeps.max(sweeps);
        if !converged {
            log.gl_nonconv += 1;
            return None;
        }
        let mut stage_min = f64::INFINITY;
        let mut zn = *z;
        for i in 0..s {
            let zi: S5 = std::array::from_fn(|j| z[j] + k[i][j]);
            stage_min = stage_min.min(zi[0].hypot(zi[1]));
            fz[i] = self.ds_f(t0, &zi);
        }
        for (j, x) in zn.iter_mut().enumerate() {
            let mut acc = 0.0;
            for i in 0..s {
                acc += g.b[i] * fz[i][j];
            }
            *x += ds * acc;
        }
        zn.iter()
            .all(|x| x.is_finite())
            .then_some((zn, stage_min, k))
    }

    /// The state `ds` along from `za`, by one solve, splitting into more
    /// solves if it does not converge (locating minima and surfaces).
    fn ds_reach(&self, t0: f64, za: &S5, ds: f64, s: usize, log: &mut Log) -> Option<S5> {
        for k in 0..12u32 {
            let m = 1u32 << k;
            let h = ds / m as f64;
            let mut z = *za;
            let mut ok = true;
            for _ in 0..m {
                match self.ds_step(t0, &z, h, s, log) {
                    Some((zn, _)) => z = zn,
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                return Some(z);
            }
        }
        None
    }

    /// N s-steps of `ds` from `z0`: the end state and the path minimum
    /// distance; with `detect`, also minima below r_flag and (forward only)
    /// the first surface crossing.
    #[allow(clippy::too_many_arguments)]
    fn ds_run(
        &self,
        t0: f64,
        z0: &S5,
        ds: f64,
        n: u32,
        s: usize,
        detect: bool,
        log: &mut Log,
    ) -> Option<DsRun> {
        let mut z = *z0;
        let d5 = |z: &S5| z[0].hypot(z[1]);
        let rr5 = |z: &S5| z[0] * z[2] + z[1] * z[3];
        let mut path_min = d5(&z);
        let mut minima = Vec::new();
        let fwd = detect && ds > 0.0;
        let radius = if fwd { self.cfg.radius } else { 0.0 };
        let mut warm: Option<Vec<S5>> = None;
        for _ in 0..n {
            let (zb, smin, k) = self.ds_step_k(t0, &z, ds, s, warm.as_deref(), log)?;
            warm = Some(k);
            path_min = path_min.min(smin).min(d5(&zb));
            if fwd {
                let mut tm: Option<(f64, S5)> = None;
                if rr5(&z) < 0.0 && rr5(&zb) >= 0.0 {
                    let (mut lo, mut hi, mut zlo) = (0.0, ds, z);
                    for _ in 0..200 {
                        if hi - lo <= 1e-14 * ds {
                            break;
                        }
                        let mid = 0.5 * (lo + hi);
                        let zm = self.ds_reach(t0, &zlo, mid - lo, s, log)?;
                        if rr5(&zm) < 0.0 {
                            lo = mid;
                            zlo = zm;
                        } else {
                            hi = mid;
                        }
                    }
                    path_min = path_min.min(d5(&zlo));
                    tm = Some((lo, zlo));
                }
                if radius > 0.0 {
                    let bracket = match tm {
                        Some((sm, zm)) if d5(&zm) <= radius => Some((0.0, z, sm)),
                        Some((sm, zm)) if d5(&zb) <= radius => Some((sm, zm, ds)),
                        None if d5(&zb) <= radius => Some((0.0, z, ds)),
                        _ => None,
                    };
                    if let Some((sa, za, sb)) = bracket {
                        let (mut lo, mut hi, mut zlo) = (sa, sb, za);
                        for _ in 0..200 {
                            if hi - lo <= 1e-14 * ds {
                                break;
                            }
                            let mid = 0.5 * (lo + hi);
                            let zm = self.ds_reach(t0, &zlo, mid - lo, s, log)?;
                            if d5(&zm) > radius {
                                lo = mid;
                                zlo = zm;
                            } else {
                                hi = mid;
                            }
                        }
                        let hit = Hybrid::hit_at(
                            t0 + zlo[4],
                            Vec3::new(zlo[0], zlo[1], 0.0),
                            Vec3::new(zlo[2], zlo[3], 0.0),
                        );
                        return Some((zlo, path_min, minima, Some(hit)));
                    }
                }
                if let Some((_, zm)) = tm
                    && d5(&zm) < self.cfg.r_flag
                {
                    minima.push((t0 + zm[4], d5(&zm)));
                }
            }
            z = zb;
        }
        Some((z, path_min, minima, None))
    }

    /// Count s-steps of σ from z₀ until they cover |h| of physical time:
    /// the count m and the interpolated s at which |h| is reached.
    #[allow(clippy::too_many_arguments)]
    fn ds_count(
        &self,
        t0: f64,
        h: f64,
        z0: &S5,
        sigma: f64,
        nmax: u32,
        s: usize,
        log: &mut Log,
    ) -> Result<(u32, f64), DsFail> {
        let span = h.abs();
        let ds = h.signum() * sigma;
        let mut z = *z0;
        let mut warm: Option<Vec<S5>> = None;
        for m in 1..=nmax {
            let Some((zn, _, k)) = self.ds_step_k(t0, &z, ds, s, warm.as_deref(), log) else {
                return Err(DsFail::NonConverged);
            };
            warm = Some(k);
            let (ta, tb) = (z[4].abs(), zn[4].abs());
            if tb >= span {
                // Cubic Hermite T(u) on the last σ-step (dT/ds = τ at its
                // ends), solved for T = |h| by a few Newton steps.
                let ga = self.tau_of(&[z[0], z[1], z[2], z[3]]) * sigma;
                let gb = self.tau_of(&[zn[0], zn[1], zn[2], zn[3]]) * sigma;
                let herm = |u: f64| {
                    let (u2, u3) = (u * u, u * u * u);
                    (
                        (2.0 * u3 - 3.0 * u2 + 1.0) * ta
                            + (u3 - 2.0 * u2 + u) * ga
                            + (-2.0 * u3 + 3.0 * u2) * tb
                            + (u3 - u2) * gb,
                        (6.0 * u2 - 6.0 * u) * ta
                            + (3.0 * u2 - 4.0 * u + 1.0) * ga
                            + (-6.0 * u2 + 6.0 * u) * tb
                            + (3.0 * u2 - 2.0 * u) * gb,
                    )
                };
                let mut u = ((span - ta) / (tb - ta)).clamp(0.0, 1.0);
                for _ in 0..4 {
                    let (f, df) = herm(u);
                    if df > 0.0 {
                        u = (u - (f - span) / df).clamp(0.0, 1.0);
                    }
                }
                return Ok((m, sigma * ((m - 1) as f64 + u)));
            }
            z = zn;
        }
        Err(DsFail::Cap)
    }

    /// Solve the s-step length Δs so N steps from z₀ cover exactly |h| of
    /// physical time: a safeguarded secant on the monotone T_N(Δs) − |h|,
    /// starting from `guess`.
    #[allow(clippy::too_many_arguments)]
    fn ds_sync(
        &self,
        t0: f64,
        h: f64,
        z0: &S5,
        n: u32,
        guess: f64,
        s: usize,
        log: &mut Log,
    ) -> Result<(f64, DsRun), DsFail> {
        let dir = h.signum();
        let span = h.abs();
        // 10⁻¹³ of the step: a time error well below the fallback's own
        // accuracy, and above T_N's round-off on ordinary paths.
        let tol = 1e-13 * span;
        // T_N(Δs) − |h| and its slope dT_N/dΔs ≈ N·τ(end), from a
        // detecting run (minima, and forward surface crossings) so the
        // accepted run is the final one. A crossing inside the step ends
        // the search; one beyond it bounds T_N from below.
        let eval = |a: f64, log: &mut Log| -> Result<(f64, f64, DsRun), DsFail> {
            log.ds_sync_iters += 1;
            match self.ds_run(t0, z0, dir * a, n, s, true, log) {
                Some(run) => {
                    let zn = run.0;
                    Ok((
                        zn[4].abs() - span,
                        n as f64 * self.tau_of(&[zn[0], zn[1], zn[2], zn[3]]),
                        run,
                    ))
                }
                None => Err(DsFail::NonConverged),
            }
        };
        let (mut lo, mut hi) = (0.0f64, f64::INFINITY);
        let (mut g_lo, mut g_hi) = (-span, f64::NAN);
        let mut a0 = guess;
        let (mut g0, d0, mut r0) = eval(a0, log)?;
        let mut it = 1u32;
        let (mut best_a, mut best_g, mut stall) = (a0, f64::INFINITY, 0u32);
        let mut best_r = r0.clone();
        let mut a1 = if d0 > 0.0 { a0 - g0 / d0 } else { 2.0 * a0 };
        loop {
            if r0.3.is_some() && g0 <= 0.0 {
                // Absorbed inside the step: forward-only, no end time.
                log.ds_max_sync = log.ds_max_sync.max(it);
                return Ok((dir * a0, r0));
            }
            if g0 < 0.0 {
                (lo, g_lo) = (a0, g0);
            } else {
                (hi, g_hi) = (a0, g0);
            }
            if r0.3.is_none()
                && (g0.abs() <= tol || (hi.is_finite() && hi - lo <= 4.0 * f64::EPSILON * hi))
            {
                log.ds_max_sync = log.ds_max_sync.max(it);
                log.ds_max_resid = log.ds_max_resid.max(g0.abs() / span);
                return Ok((dir * a0, r0));
            }
            if r0.3.is_none() && g0.abs() < best_g {
                (best_a, best_g, stall) = (a0, g0.abs(), 0);
                best_r = r0.clone();
            } else {
                stall += 1;
            }
            // At the noise floor of T_N (ill-conditioned paths): keep the
            // best Δs found and record its residual.
            if stall >= 3 || it >= 64 {
                log.ds_max_sync = log.ds_max_sync.max(it);
                log.ds_max_resid = log.ds_max_resid.max(best_g / span);
                log.ds_floor += 1;
                return if best_g <= 1e-6 * span {
                    Ok((dir * best_a, best_r))
                } else {
                    Err(DsFail::Sync)
                };
            }
            if !(a1 > lo && a1 < hi) {
                a1 = if hi.is_finite() {
                    // Regula falsi inside the bracket, else bisection.
                    let x = (lo * g_hi - hi * g_lo) / (g_hi - g_lo);
                    if x > lo && x < hi { x } else { 0.5 * (lo + hi) }
                } else {
                    2.0 * lo.max(a0)
                };
            }
            let (g1, d1, r1) = eval(a1, log)?;
            it += 1;
            // Newton with the endpoint slope; secant if the slope is unusable.
            let next = if d1 > 0.0 {
                a1 - g1 / d1
            } else if g1 != g0 {
                a1 - g1 * (a1 - a0) / (g1 - g0)
            } else {
                a1
            };
            (a0, g0, r0) = (a1, g1, r1);
            a1 = next;
        }
    }

    /// Sundman-time symmetric fallback over a base step. The step count m
    /// is the number of s-steps of σ that cover the step from its own
    /// start; N is the smallest power of two ≥ m (≤ nmax). σ is halved,
    /// up to three times, only if a σ-step does not converge. Δs is then
    /// solved so the N-step run ends at t1.
    #[allow(clippy::too_many_arguments)]
    fn ds_segment(
        &self,
        t: f64,
        t1: f64,
        rho0: Vec3,
        w0: Vec3,
        _d_trial: f64,
        s: usize,
        sigma: f64,
        nmax: u32,
        log: &mut Log,
    ) -> Option<GlSeg> {
        let h = t1 - t;
        let z0: S5 = [rho0.x, rho0.y, w0.x, w0.y, 0.0];
        if !z0.iter().all(|x| x.is_finite()) || h == 0.0 || !h.is_finite() {
            log.ds_fail[DsFail::NonFinite as usize] += 1;
            return None;
        }
        let mut counted = Err(DsFail::NonConverged);
        for k in 0..4 {
            let sk = sigma / f64::from(1u32 << k);
            counted = self.ds_count(t, h, &z0, sk, nmax, s, log);
            match counted {
                Err(DsFail::NonConverged) => log.ds_halved += 1,
                _ => break,
            }
        }
        let (m, s_star) = match counted {
            Ok(x) => x,
            Err(e) => {
                log.ds_fail[e as usize] += 1;
                return None;
            }
        };
        let n = m.next_power_of_two().min(nmax);
        let (step, (zn, path_min, minima, hit)) =
            match self.ds_sync(t, h, &z0, n, s_star / n as f64, s, log) {
                Ok(x) => x,
                Err(e) => {
                    log.ds_fail[e as usize] += 1;
                    return None;
                }
            };
        log.gl_substeps += n as u64;
        log.gl_max_n = log.gl_max_n.max(n);
        let end = match hit {
            Some(hit) => Err(hit),
            None => {
                // The run ends at t1 to within the synchronization
                // tolerance (recorded); the state is reported at t1.
                let (r, v) = self.abs_state(
                    t1,
                    Vec3::new(zn[0], zn[1], 0.0),
                    Vec3::new(zn[2], zn[3], 0.0),
                );
                if !(r.is_finite() && v.is_finite()) {
                    log.ds_fail[DsFail::NonFinite as usize] += 1;
                    return None;
                }
                Ok((r, v))
            }
        };
        Some(GlSeg {
            end,
            path_min,
            tau_min: f64::NAN,
            minima,
            n,
            step,
        })
    }
}

// ------------------------------------------------------------ stepping

impl Hybrid {
    pub fn rel_state(&self, t: f64, r: Vec3, v: Vec3) -> (Vec3, Vec3) {
        let (rm, vm) = self.moon_state(t);
        (r - rm, v - vm)
    }

    pub fn abs_state(&self, t: f64, rho: Vec3, w: Vec3) -> (Vec3, Vec3) {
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
        if !(tr.r.is_finite() && tr.v.is_finite()) {
            log.failed = true;
            return;
        }
        if let Scheme::C { r_in, r_out, tol } = self.cfg.scheme {
            self.step_c(t, t1, h, tr, log, r_in, r_out, tol);
            return;
        }
        if let Scheme::Dg { rule, .. } | Scheme::Ds { rule, .. } = self.cfg.scheme {
            self.step_dg(t, t1, h, tr, log, rule);
            return;
        }
        let tf = self.wh_trial(t, t1, h, tr.r, tr.v);
        let trial = tf.ok();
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
        let d_est = trial.map(|(r, v)| {
            let (rho1, w1) = self.rel_state(t1, r, v);
            closest_estimate(rho0, w0, rho1, w1, h)
        });
        let d_hat = match d_est {
            Some(d) => d,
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
        let facts = self.pre_facts(tr, &tf, d_est, self.cfg.r_flag);
        let d0 = rho0.norm();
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
            Scheme::Wh | Scheme::C { .. } | Scheme::Dg { .. } | Scheme::Ds { .. } => {
                unreachable!()
            }
        };
        match out {
            Some(Ok((r, v))) => {
                log.record(t, facts, d0, Outcome::Accepted);
                tr.r = r;
                tr.v = v;
            }
            Some(Err(hit)) => {
                log.record(t, facts | fact::SURF, d0, Outcome::Accepted);
                tr.alive = false;
                let (r, v) = self.abs_state(hit.t, hit.rho, hit.w);
                tr.r = r;
                tr.v = v;
                log.hit = Some(hit);
            }
            None => {
                log.record(t, facts, d0, Outcome::Failed);
                log.failed = true;
            }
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

/// The S window's encounter workload (EXP-037/040 P4 and the EXP-040
/// frame benchmark): for each base step of the 4,096-tracer simultaneous
/// crossing, the tracers `scheme` flags and their pre-step states.
pub struct Workload {
    pub hy: Hybrid,
    pub dt: f64,
    pub steps: Vec<Vec<(usize, Tracer)>>,
}

impl Workload {
    /// Redo the flagged steps of base step `k` for `items` on `threads`
    /// threads (the CPU fallback's work for that step).
    pub fn fallback(&self, k: usize, items: &[(usize, Tracer)], threads: usize) {
        let chunk = items.len().div_ceil(threads.max(1)).max(1);
        let (hy, dt) = (&self.hy, self.dt);
        std::thread::scope(|s| {
            for c in items.chunks(chunk) {
                s.spawn(move || {
                    for (_, tr) in c {
                        let mut t = *tr;
                        let mut log = Log::default();
                        hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut t, &mut log);
                        std::hint::black_box(&t);
                    }
                });
            }
        });
    }
}

impl Workload {
    /// Redo flagged steps from several base steps at once, each item
    /// carrying its own step index (batched fallback).
    pub fn fallback_many(&self, items: &[(usize, Tracer)], threads: usize) {
        let chunk = items.len().div_ceil(threads.max(1)).max(1);
        let (hy, dt) = (&self.hy, self.dt);
        std::thread::scope(|s| {
            for c in items.chunks(chunk) {
                s.spawn(move || {
                    for (k, tr) in c {
                        let mut t = *tr;
                        let mut log = Log::default();
                        hy.step(*k as f64 * dt, (*k + 1) as f64 * dt, dt, &mut t, &mut log);
                        std::hint::black_box(&t);
                    }
                });
            }
        });
    }
}

/// Which steps a workload keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    /// Steps whose fallback was taken (`flagged_steps`): EXP-037/040.
    Flagged,
    /// Steps whose fallback was computed, taken or not
    /// (`fallback_attempted`): EXP-043, which counts DG-R1's rejected work.
    Attempted,
}

pub fn s_window_workload(scheme: Scheme, r_flag: f64) -> Workload {
    use crate::encounter::{Family, fixtures};
    let s: Vec<_> = fixtures()
        .into_iter()
        .filter(|f| f.family == Family::S)
        .collect();
    window_workload(&s, scheme, r_flag, 0.0, Select::Flagged)
}

/// The encounter workload of a window shared by `fixtures` (one planet–moon
/// pair and one duration, as the S and HS families): for each base step,
/// the tracers `select` keeps and their pre-step states, with the moon
/// surface at `radius`.
pub fn window_workload(
    fixtures: &[crate::encounter::Fixture],
    scheme: Scheme,
    r_flag: f64,
    radius: f64,
    select: Select,
) -> Workload {
    use crate::encounter::GM_PLANET;
    let s = fixtures;
    let inner = std::f64::consts::TAU * (0.55f64.powi(3) / GM_PLANET).sqrt();
    let n = (s[0].duration / (inner / 16.0)).round() as u64;
    let dt = s[0].duration / n as f64;
    let y = s[0].y0;
    let tb = TwoBody::from_states(
        s[0].sys.gm_p,
        s[0].sys.gm_m,
        (Vec3::new(y[0], y[1], 0.0), Vec3::new(y[6], y[7], 0.0)),
        (Vec3::new(y[2], y[3], 0.0), Vec3::new(y[8], y[9], 0.0)),
        0.0,
    )
    .expect("pair");
    let hy = Hybrid::new(
        Config {
            scheme,
            r_flag,
            radius,
        },
        tb,
    );
    let count = |log: &Log| match select {
        Select::Flagged => log.flagged_steps,
        Select::Attempted => log.fallback_attempted,
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = s.len().div_ceil(threads).max(1);
    let per: Vec<Vec<(usize, usize, Tracer)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = s
            .chunks(chunk)
            .enumerate()
            .map(|(ci, c)| {
                let hy = &hy;
                sc.spawn(move || {
                    let mut out = Vec::new();
                    for (j, f) in c.iter().enumerate() {
                        let y = f.y0;
                        let mut tr = Tracer {
                            r: Vec3::new(y[4] - y[0], y[5] - y[1], 0.0),
                            v: Vec3::new(y[10] - y[6], y[11] - y[7], 0.0),
                            alive: true,
                        };
                        let mut log = Log::default();
                        for k in 0..n {
                            let pre = tr;
                            let b = count(&log);
                            hy.step(k as f64 * dt, (k + 1) as f64 * dt, dt, &mut tr, &mut log);
                            if count(&log) > b {
                                out.push((k as usize, ci * chunk + j, pre));
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });
    let mut steps = vec![Vec::new(); n as usize];
    for (k, j, tr) in per.into_iter().flatten() {
        steps[k].push((j, tr));
    }
    for st in &mut steps {
        st.sort_by_key(|x| x.0);
    }
    Workload { hy, dt, steps }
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
    fn dg(rule: Rule) -> Scheme {
        Scheme::Dg {
            stages: 4,
            sub: Sub::Sym {
                eta: 0.25,
                nmax: 16_384,
            },
            rule,
        }
    }

    /// A straight moon-relative pass at offset `d` whose closest approach
    /// falls mid-step: one base step of `h` from t = 0.
    fn pass(hy: &Hybrid, d: f64, u: f64, h: f64) -> Tracer {
        let (r, v) = hy.abs_state(0.0, Vec3::new(d, -0.5 * u * h, 0.0), Vec3::new(0.0, u, 0.0));
        Tracer { r, v, alive: true }
    }

    fn identity(log: &Log) {
        assert_eq!(
            log.fallback_attempted,
            log.fallback_accepted + log.fallback_rejected + log.fallback_failed
        );
        assert_eq!(log.fallback_attempted as usize, log.steps.len());
    }

    #[test]
    fn step_classes_follow_facts() {
        let c = |facts| {
            StepFacts {
                t: 0.0,
                facts,
                d_start: 1.0,
                outcome: Outcome::Accepted,
            }
            .class()
        };
        assert_eq!(c(fact::CLOSE), StepClass::Genuine);
        assert_eq!(c(fact::BAND), StepClass::Genuine);
        assert_eq!(c(fact::CLOSE | fact::SURF), StepClass::Genuine);
        assert_eq!(c(fact::CLOSE | fact::INV), StepClass::Mixed);
        assert_eq!(c(fact::CLOSE | fact::UNB_START), StepClass::Mixed);
        assert_eq!(c(fact::BAND | fact::UNB_TRIAL), StepClass::Mixed);
        assert_eq!(c(fact::INV), StepClass::NonEncounter);
        assert_eq!(
            c(fact::UNB_START | fact::UNB_TRIAL),
            StepClass::NonEncounter
        );
        let p = |facts| {
            StepFacts {
                t: 0.0,
                facts,
                d_start: 1.0,
                outcome: Outcome::Accepted,
            }
            .class_protocol()
        };
        assert_eq!(p(fact::CLOSE), Some(StepClass::Genuine));
        assert_eq!(p(fact::BAND), None);
        assert_eq!(p(fact::BAND | fact::INV), Some(StepClass::NonEncounter));
        assert_eq!(p(fact::CLOSE | fact::UNB_TRIAL), Some(StepClass::Mixed));
    }

    #[test]
    fn pre_facts_separate_invalid_unbound_and_close() {
        let rf = 0.075;
        let hy = Hybrid::new(
            Config {
                scheme: Scheme::D { tol: 1e-11 },
                r_flag: rf,
                radius: 0.0,
            },
            pair(),
        );
        let bound = Tracer {
            r: Vec3::new(0.6, 0.0, 0.0),
            v: Vec3::new(0.0, (1.0f64 / 0.6).sqrt(), 0.0),
            alive: true,
        };
        let free = Tracer {
            v: Vec3::new(0.0, 2.0, 0.0),
            ..bound
        };
        let ok = Ok((bound.r, bound.v));
        let unb = Ok((free.r, free.v));
        assert_eq!(hy.pre_facts(&bound, &ok, Some(0.5 * rf), rf), fact::CLOSE);
        assert_eq!(
            hy.pre_facts(&bound, &ok, Some(1.0005 * rf), 1.001 * rf),
            fact::BAND
        );
        assert_eq!(hy.pre_facts(&bound, &ok, Some(2.0 * rf), 1.001 * rf), 0);
        assert_eq!(
            hy.pre_facts(&bound, &Err(TrialFail::NonFinite), None, rf),
            fact::INV
        );
        assert_eq!(
            hy.pre_facts(&bound, &Err(TrialFail::NoConvergence), None, rf),
            fact::INV
        );
        assert_eq!(
            hy.pre_facts(&free, &Err(TrialFail::Unbound), None, rf),
            fact::UNB_START | fact::UNB_TRIAL | fact::REFUSED
        );
        assert_eq!(
            hy.pre_facts(&bound, &unb, Some(0.5 * rf), rf),
            fact::CLOSE | fact::UNB_TRIAL
        );
    }

    #[test]
    fn close_and_unbound_steps_are_recorded() {
        let rf = 0.075;
        let h = 0.05;
        for scheme in [
            Scheme::D { tol: 1e-11 },
            dg(Rule::Band { u: 1e-3 }),
            dg(Rule::Consistent { prescreen: 0.01 }),
        ] {
            let hy = Hybrid::new(
                Config {
                    scheme,
                    r_flag: rf,
                    radius: 0.0,
                },
                pair(),
            );
            // Genuine close pass.
            let mut tr = pass(&hy, 0.3 * rf, 0.1, h);
            let mut log = Log::default();
            hy.step(0.0, h, h, &mut tr, &mut log);
            identity(&log);
            assert_eq!(log.fallback_accepted, 1, "{scheme:?}");
            assert_eq!(log.steps[0].class(), StepClass::Genuine);
            assert!(log.steps[0].facts & fact::CLOSE != 0);
            assert!(
                (log.steps[0].d_start - (0.3f64.powi(2) + 0.0025f64.powi(2)).sqrt() * rf).abs()
                    < 1e-3
            );
            // Unbound far from the moon: the drift refuses the trial.
            let mut tr = Tracer {
                r: Vec3::new(-0.6, 0.0, 0.0),
                v: Vec3::new(0.0, -2.0, 0.0),
                alive: true,
            };
            let mut log = Log::default();
            hy.step(0.0, h, h, &mut tr, &mut log);
            identity(&log);
            assert_eq!(log.fallback_attempted, 1, "{scheme:?}");
            let s = log.steps[0];
            assert_eq!(
                s.facts & (fact::UNB_START | fact::UNB_TRIAL),
                fact::UNB_START | fact::UNB_TRIAL
            );
            assert_eq!(s.facts & (fact::CLOSE | fact::BAND), 0);
            assert_eq!(s.class(), StepClass::NonEncounter);
            assert_eq!(log.invalid_trials, 1);
        }
    }

    #[test]
    fn forced_decisions_reproduce_each_branch() {
        let rf = 0.075;
        let h = 0.05;
        for scheme in [Scheme::D { tol: 1e-11 }, dg(Rule::Band { u: 1e-3 })] {
            let hy = Hybrid::new(
                Config {
                    scheme,
                    r_flag: rf,
                    radius: 0.0,
                },
                pair(),
            );
            // A close pass takes the fallback: forcing the fallback matches.
            let start = pass(&hy, 0.3 * rf, 0.1, h);
            let (mut a, mut b) = (start, start);
            hy.step(0.0, h, h, &mut a, &mut Log::default());
            assert!(hy.step_forced(0.0, h, h, &mut b, &mut Log::default(), true));
            assert_eq!((a.r, a.v), (b.r, b.v), "{scheme:?}");
            // Forcing WH there gives the trial.
            let mut c = start;
            assert!(hy.step_forced(0.0, h, h, &mut c, &mut Log::default(), false));
            let t = hy.wh_step(0.0, h, h, start.r, start.v).unwrap();
            assert_eq!((c.r, c.v), t);
            // A far pass takes WH: forcing WH matches bitwise.
            let far = pass(&hy, 3.0 * rf, 0.1, h);
            let (mut a, mut b) = (far, far);
            hy.step(0.0, h, h, &mut a, &mut Log::default());
            assert!(hy.step_forced(0.0, h, h, &mut b, &mut Log::default(), false));
            assert_eq!((a.r, a.v), (b.r, b.v));
        }
    }

    #[test]
    fn rejected_attempts_are_counted_and_selected() {
        // DG-R1 computes the fallback inside 1.01 r_f and rejects it when
        // its own pair stays outside r_f: that work must be counted
        // (EXP-043), though `flagged_steps` does not see it.
        let rf = 0.075;
        let h = 0.05;
        let hy = Hybrid::new(
            Config {
                scheme: dg(Rule::Consistent { prescreen: 0.01 }),
                r_flag: rf,
                radius: 0.0,
            },
            pair(),
        );
        let mut found = false;
        for i in 0..=40 {
            let d = rf * (1.0005 + 0.0002 * i as f64);
            let mut tr = pass(&hy, d, 0.1, h);
            let mut log = Log::default();
            hy.step(0.0, h, h, &mut tr, &mut log);
            identity(&log);
            if log.fallback_rejected == 1 {
                found = true;
                assert_eq!(log.flagged_steps, 0);
                assert_eq!(log.gl_rejected, 1);
                assert!(log.rej_gl_solves > 0 && log.rej_gl_solves == log.gl_solves);
                assert_eq!(log.steps[0].outcome, Outcome::Rejected);
                assert!(log.steps[0].facts & fact::BAND != 0);
                // The WH trial was taken.
                let (r, v) = hy
                    .wh_step(0.0, h, h, pass(&hy, d, 0.1, h).r, pass(&hy, d, 0.1, h).v)
                    .unwrap();
                assert_eq!((tr.r, tr.v), (r, v));
            }
        }
        assert!(found, "no rejected attempt in the scan");
    }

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
            Scheme::Dg {
                stages: 4,
                sub: Sub::Sym {
                    eta: 0.1,
                    nmax: 4096,
                },
                rule: Rule::Consistent { prescreen: 0.01 },
            },
            Scheme::Ds {
                stages: 4,
                sigma: 0.4,
                nmax: 4096,
                rule: Rule::Band { u: 1e-3 },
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

    #[test]
    fn gauss_legendre_tableaux_meet_order_conditions() {
        for s in [2usize, 4, 6] {
            let g = gl_tab(s);
            for k in 0..2 * s {
                let q: f64 = (0..s).map(|j| g.b[j] * g.c[j].powi(k as i32)).sum();
                assert!(
                    (q - 1.0 / (k as f64 + 1.0)).abs() < 1e-14,
                    "s {s} k {k}: {q}"
                );
            }
            for i in 0..s {
                let row: f64 = g.a[i].iter().sum();
                assert!((row - g.c[i]).abs() < 1e-14);
            }
        }
    }

    /// A deep pass through the Gauss–Legendre fallback reverses to
    /// round-off with either subdivision, and agrees with D's BS fallback.
    #[test]
    fn gauss_legendre_fallback_reverses_and_agrees_with_bs() {
        let tb = pair();
        let rh = (1e-5f64 / 3.0).cbrt();
        let t = 3.0;
        let mk = |scheme| {
            Hybrid::new(
                Config {
                    scheme,
                    r_flag: 5.0 * rh,
                    radius: 0.0,
                },
                tb,
            )
        };
        let probe = mk(Scheme::D { tol: 1e-13 });
        let (rm, vm) = probe.moon_state(t);
        // 0.1 r_H periapse in the middle of a 0.16 step at about 0.15 speed.
        let rho = Vec3::new(0.1 * rh, -0.012, 0.0);
        let w = Vec3::new(0.0, 0.15, 0.0);
        let (r, v) = (rho + rm, w + vm);
        for sub in [
            Sub::Fixed(512),
            Sub::Sym {
                eta: 0.1,
                nmax: 1 << 14,
            },
        ] {
            let hy = mk(Scheme::Dg {
                stages: 4,
                sub,
                rule: Rule::Trial,
            });
            let (err, nf, nb) = hy.gl_fallback_round_trip(t, t + 0.16, r, v).unwrap();
            assert!(err < 1e-13, "{sub:?}: round trip {err:e} (N {nf}, {nb})");
            let mut log = Log::default();
            let a = hy
                .gl_segment(t, t + 0.16, rho, w, 0.0, 4, sub, &mut log)
                .unwrap();
            let Ok((ra, _)) = a.end else { panic!() };
            let mut log2 = Log::default();
            let Some(Ok((rb, _))) = probe.step_d(t, t + 0.16, rho, w, 1e-13, &mut log2) else {
                panic!()
            };
            assert!(
                (ra - rb).norm() < 1e-9 * rh,
                "{sub:?}: GL vs BS {:e}",
                (ra - rb).norm()
            );
            assert_eq!(log.gl_nonconv, 0, "{sub:?}");
        }
    }

    /// EXP-042: the Sundman-time fallback reverses, lands on the step's
    /// end time and agrees with BS 1e-13 on deep passes down to 1e-6 r_H,
    /// with far fewer substeps than uniform subdivision.
    #[test]
    fn sundman_fallback_reverses_and_agrees_with_bs() {
        let tb = pair();
        let rh = (1e-5f64 / 3.0).cbrt();
        let t = 3.0;
        let mk = |scheme| {
            Hybrid::new(
                Config {
                    scheme,
                    r_flag: 5.0 * rh,
                    radius: 0.0,
                },
                tb,
            )
        };
        let probe = mk(Scheme::D { tol: 1e-13 });
        let (rm, vm) = probe.moon_state(t);
        for depth in [0.1, 1e-3, 1e-6] {
            let rho = Vec3::new(depth * rh, -0.012, 0.0);
            let w = Vec3::new(0.0, 0.15, 0.0);
            let (r, v) = (rho + rm, w + vm);
            let hy = mk(Scheme::Ds {
                stages: 4,
                sigma: 0.1,
                nmax: 1 << 12,
                rule: Rule::Trial,
            });
            let (err, nf, nb, log) = hy.fallback_round_trip_log(t, t + 0.16, r, v).unwrap();
            assert!(err < 1e-13, "{depth}: round trip {err:e} (N {nf}, {nb})");
            eprintln!(
                "{depth}: N {nf}, round trip {err:e}, solves {}, sync {:e}, iters {} floor {}",
                log.gl_solves, log.ds_max_resid, log.ds_sync_iters, log.ds_floor
            );
            assert_eq!(nf, nb, "{depth}");
            assert!(nf <= 1024, "{depth}: N {nf}");
            assert!(
                log.ds_max_resid <= 1e-12,
                "{depth}: sync {:e}",
                log.ds_max_resid
            );
            let mut log = Log::default();
            let a = hy.fallback_seg(t, t + 0.16, rho, w, 0.0, &mut log).unwrap();
            let Ok((ra, _)) = a.end else { panic!() };
            let mut log2 = Log::default();
            let Some(Ok((rb, _))) = probe.step_d(t, t + 0.16, rho, w, 1e-13, &mut log2) else {
                panic!()
            };
            assert!(
                (ra - rb).norm() < 1e-9 * rh,
                "{depth}: Sundman vs BS {:e} (N {})",
                (ra - rb).norm(),
                a.n
            );
            assert_eq!(log.gl_nonconv, 0, "{depth}");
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
