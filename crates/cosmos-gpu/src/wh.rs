//! Wisdom–Holman ring tracers on the GPU, in f32, two representations.
//!
//! Both follow the CPU f64 integrator in `cosmos_reference::wh`: tracers are
//! planet-centred; kick–drift–kick with the moon's direct and indirect
//! terms; the planet–moon pair follows its exact two-body orbit, evaluated in
//! f64 on the CPU at every kick epoch and uploaded once as an ephemeris
//! (plan §2 data flow). Tracers are independent, so one dispatch advances
//! every tracer through many steps with its state in registers.
//!
//! * [`Variant::Cartesian`] — position and velocity in f32, f and g Kepler
//!   drift. Straight port of the CPU method.
//! * [`Variant::Polar`] — planar residual form after Codex's CPU f32 probe
//!   (`wh-check`, 2026-12-18): each tracer stores its initial radius r₀ and
//!   circular speed v_c in f32 and four small residuals: δr = r/r₀ − 1,
//!   u = v_r/v_c, w = v_t/v_c − 1 and the longitude deviation φ from
//!   uniform circular motion. Rounding then scales with the residuals, not
//!   with the coordinates. Two GPU-specific changes: the uniform-motion clock
//!   is a u32 fixed-point turn counter (exact wrap, so sin/cos only ever see
//!   [−π, π)), and the true-minus-eccentric anomaly uses `atan(y/x)` with
//!   x > 0 instead of `atan2`.
//!
//! Numerical failures (unbound states, Newton not converging) set the tracer
//! to NaN and are counted per tracer; they are never silently kept.

// Kernel bodies compile to WGSL, not to Rust machine code: `x == x` is the
// NaN test there, and the explicit clamp keeps the generated code obvious.
#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::context::{Client, GpuContext};
use cosmos_core::Vec3;
use cosmos_core::hash::StableHasher;
use cosmos_core::scenario::Scenario;
use cosmos_reference::comparison::{Encounter, KeplerStats, Method, Run};
use cosmos_reference::wh::WhTracers;
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::time::Instant;

/// Newton iteration cap in the f32 drifts.
pub const MAX_NEWTON: u32 = 16;
/// Threads per cube for the tracer kernels.
pub const CUBE: u32 = 128;
/// Diagnostics per tracer (u32): iteration sum, iteration max, failures,
/// flagged steps, first flagged step, non-finite flag, 2 spare.
pub const DIAG_U: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Cartesian,
    Polar,
}

impl Variant {
    pub fn label(self) -> &'static str {
        match self {
            Variant::Cartesian => "gpu-wh-cartesian-f32",
            Variant::Polar => "gpu-wh-polar-f32",
        }
    }
}

// ---------------------------------------------------------------- kernels

/// Closest approach of linear relative motion d0 → d1, squared.
#[cube]
pub(crate) fn closest2(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> f32 {
    let ex = bx - ax;
    let ey = by - ay;
    let ez = bz - az;
    let l2 = ex * ex + ey * ey + ez * ez;
    let mut s = 0.0f32;
    if l2 > 0.0 {
        s = -(ax * ex + ay * ey + az * ez) / l2;
        if s < 0.0 {
            s = 0.0;
        }
        if s > 1.0 {
            s = 1.0;
        }
    }
    let cx = ax + s * ex;
    let cy = ay + s * ey;
    let cz = az + s * ez;
    cx * cx + cy * cy + cz * cz
}

/// Cartesian f32 WH. `pos`/`vel`: planet-centred vec4 per tracer, updated in
/// place. `moon`: per epoch (x, y, z, G m / |r|³) planet-centred, in f32.
/// Steps k0..k1 with a half kick at both ends.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn wh_cartesian(
    pos: &mut [f32],
    vel: &mut [f32],
    moon: &[f32],
    diag: &mut [u32],
    enc_min: &mut [f32],
    n: u32,
    k0: u32,
    k1: u32,
    gm_c: f32,
    gm_m: f32,
    dt: f32,
    enc_r2: f32,
    nan: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut x = pos[b];
        let mut y = pos[b + 1];
        let mut z = pos[b + 2];
        let mut vx = vel[b];
        let mut vy = vel[b + 1];
        let mut vz = vel[b + 2];
        let db = (i * 8) as usize;
        let mut it_sum = diag[db];
        let mut it_max = diag[db + 1];
        let mut fails = diag[db + 2];
        let mut enc_steps = diag[db + 3];
        let mut enc_first = diag[db + 4];
        let mut nonfinite = diag[db + 5];
        let mut emin = enc_min[i as usize];

        // Opening half kick at k0.
        let mb = (k0 * 4) as usize;
        let mut dx = moon[mb] - x;
        let mut dy = moon[mb + 1] - y;
        let mut dz = moon[mb + 2] - z;
        let mut d2 = dx * dx + dy * dy + dz * dz;
        let mut g = gm_m / (d2 * f32::sqrt(d2));
        let mut h = 0.5f32 * dt;
        vx += (dx * g - moon[mb] * moon[mb + 3]) * h;
        vy += (dy * g - moon[mb + 1] * moon[mb + 3]) * h;
        vz += (dz * g - moon[mb + 2] * moon[mb + 3]) * h;

        for k in k0..k1 {
            // Kepler drift by dt (Gauss f and g in ΔE).
            let r = f32::sqrt(x * x + y * y + z * z);
            let ia = 2.0f32 / r - (vx * vx + vy * vy + vz * vz) / gm_c;
            let mut ok = ia > 0.0;
            let a = 1.0f32 / ia;
            let nn = f32::sqrt(gm_c * ia * ia * ia);
            let ec = 1.0f32 - r * ia;
            let es = (x * vx + y * vy + z * vz) / (nn * a * a);
            let m = nn * dt;
            let mut e = m;
            let mut iters = 0u32;
            let mut conv = false;
            if ok {
                for _ in 0..MAX_NEWTON {
                    if !conv {
                        let s = f32::sin(e);
                        let c = f32::cos(e);
                        let d = (e - ec * s + es * (1.0f32 - c) - m) / (1.0f32 - ec * c + es * s);
                        e -= d;
                        iters += 1;
                        if f32::abs(d) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(e)) {
                            conv = true;
                        }
                    }
                }
            }
            ok = ok && conv;
            it_sum += iters;
            if iters > it_max {
                it_max = iters;
            }
            if ok {
                let s = f32::sin(e);
                let c = f32::cos(e);
                let r1 = a * (1.0f32 - ec * c + es * s);
                let f = 1.0f32 - a / r * (1.0f32 - c);
                let gg = dt - (e - s) / nn;
                let fd = -f32::sqrt(gm_c * a) * s / (r1 * r);
                let gd = 1.0f32 - a / r1 * (1.0f32 - c);
                let nx = f * x + gg * vx;
                let ny = f * y + gg * vy;
                let nz = f * z + gg * vz;
                vx = fd * x + gd * vx;
                vy = fd * y + gd * vy;
                vz = fd * z + gd * vz;
                x = nx;
                y = ny;
                z = nz;
            } else {
                fails += 1;
                // NaN arrives as a launch argument: a literal NaN is not valid WGSL.
                x = nan;
                y = x;
                z = x;
                vx = x;
                vy = x;
                vz = x;
            }

            // Kick at k+1: full inside the launch, half at its end.
            let mb = ((k + 1) * 4) as usize;
            let nx = moon[mb] - x;
            let ny = moon[mb + 1] - y;
            let nz = moon[mb + 2] - z;
            if enc_r2 > 0.0 {
                let c2 = closest2(dx, dy, dz, nx, ny, nz);
                if c2 < enc_r2 {
                    enc_steps += 1;
                    if enc_first == 4294967295u32 {
                        enc_first = k + 1;
                    }
                }
                let q = f32::sqrt(c2);
                if q < emin {
                    emin = q;
                }
            }
            dx = nx;
            dy = ny;
            dz = nz;
            d2 = dx * dx + dy * dy + dz * dz;
            g = gm_m / (d2 * f32::sqrt(d2));
            h = dt;
            if k + 1 == k1 {
                h = 0.5f32 * dt;
            }
            vx += (dx * g - moon[mb] * moon[mb + 3]) * h;
            vy += (dy * g - moon[mb + 1] * moon[mb + 3]) * h;
            vz += (dz * g - moon[mb + 2] * moon[mb + 3]) * h;
        }
        if !(x == x && vx == vx && y == y && vy == vy) {
            nonfinite = 1;
        }
        pos[b] = x;
        pos[b + 1] = y;
        pos[b + 2] = z;
        pos[b + 3] = 0.0;
        vel[b] = vx;
        vel[b + 1] = vy;
        vel[b + 2] = vz;
        vel[b + 3] = 0.0;
        diag[db] = it_sum;
        diag[db + 1] = it_max;
        diag[db + 2] = fails;
        diag[db + 3] = enc_steps;
        diag[db + 4] = enc_first;
        diag[db + 5] = nonfinite;
        enc_min[i as usize] = emin;
    }
}

/// Radians per unit of a turn counter shifted right by 8 bits (2π / 2²⁴).
pub(crate) const TURN24: f32 = std::f32::consts::TAU / 16_777_216.0;
pub(crate) const PI32: f32 = std::f32::consts::PI;

/// Uniform-motion angle in [−π, π) from a u32 turn counter.
#[cube]
pub(crate) fn turn_angle(base: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    f32::cast_from(shifted) * TURN24 - PI32
}

/// Planar polar-residual f32 WH.
/// `moon[e]` holds epoch `mbase + e`, so a dispatch needs only its own
/// window of the ephemeris. Step indices wrap modulo 2³²; the turn clock
/// `turn₀ + k·rate` is exact under that wrap. The loop runs over the
/// wrapping step count `k1 − k0`, so a dispatch ending at a multiple of 2³²
/// (`k1` = 0) executes every step (EXP-049 W-K; EXP-048 was the defect).
/// `khi` is the high word of the absolute step `k0`, for the first-encounter
/// step in diagnostic words 4 and 7 (see [`encode_first_encounter`]).
/// `state`: (δr, u, w, φ); `params`: (r₀, v_c, h = Δt v_c / r₀, 0);
/// `clock`: (turn₀, turns per step) in u32 fixed point (2³² per turn).
/// Writes Cartesian planet-centred `out_pos`/`out_vel` (drawable) at the end.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn wh_polar(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    moon: &[f32],
    diag: &mut [u32],
    enc_min: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    k0: u32,
    k1: u32,
    mbase: u32,
    khi: u32,
    dt: f32,
    enc_r2: f32,
    nan: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let r0 = params[b];
        let vc = params[b + 1];
        let h = params[b + 2];
        let cb = (i * 2) as usize;
        let turn0 = clock[cb];
        let rate = clock[cb + 1];
        let db = (i * 8) as usize;
        let mut it_sum = diag[db];
        let mut it_max = diag[db + 1];
        let mut fails = diag[db + 2];
        let mut enc_steps = diag[db + 3];
        let mut enc_first = diag[db + 4];
        let mut nonfinite = diag[db + 5];
        let mut enc_hi = diag[db + 7];
        let mut emin = enc_min[i as usize];

        // Position at k0 and opening half kick.
        let mut th = turn_angle(turn0 + k0 * rate) + ph;
        let mut c = f32::cos(th);
        let mut s = f32::sin(th);
        let mut rr = r0 * (1.0f32 + dr);
        let mb = ((k0 - mbase) * 4) as usize;
        let mut dx = moon[mb] - rr * c;
        let mut dy = moon[mb + 1] - rr * s;
        let mut d2 = dx * dx + dy * dy;
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        // Polar ephemeris: [mb + 2] carries G m_moon (planar, z unused) and
        // [mb + 3] = G m_moon / |r_m|³. Zero means no moon.
        if moon[mb + 2] > 0.0 {
            let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
            ax = dx * g - moon[mb] * moon[mb + 3];
            ay = dy * g - moon[mb + 1] * moon[mb + 3];
        }
        // Wrapping step count: k1 is 0 when the dispatch ends at 2³².
        let steps = k1 - k0;
        let mut hk = 0.5f32 * dt / vc;
        // A dispatch with no steps only refreshes the drawable outputs: an
        // unmatched half kick would corrupt the state.
        if steps == 0 {
            hk = 0.0f32;
        }
        u += (ax * c + ay * s) * hk;
        w += (ay * c - ax * s) * hk;

        for j in 0..steps {
            let k = k0 + j;
            // Drift: residual Kepler advance by h (units r₀, v_c).
            let r1 = 1.0f32 + dr;
            let dv = 2.0f32 * w + w * w + u * u;
            let di = -2.0f32 * dr / r1 - dv;
            let ia = 1.0f32 + di;
            let mut ok = ia > 0.0;
            let root = f32::sqrt(ia);
            let ec = dr + r1 * dv;
            let es = r1 * u * root;
            let dm = h * (di * root + di / (root + 1.0f32));
            let mut dz = dm;
            let mut iters = 0u32;
            let mut conv = false;
            if ok {
                for _ in 0..MAX_NEWTON {
                    if !conv {
                        let sn = f32::sin(h + dz);
                        let cs = f32::cos(h + dz);
                        let delta =
                            (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                        dz -= delta;
                        iters += 1;
                        if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                            conv = true;
                        }
                    }
                }
            }
            ok = ok && conv;
            it_sum += iters;
            if iters > it_max {
                it_max = iters;
            }
            if ok {
                let sn = f32::sin(h + dz);
                let cs = f32::cos(h + dz);
                let ec2 = ec * cs - es * sn;
                let es2 = ec * sn + es * cs;
                let rp = (-ec2 - di) / ia;
                let up = es2 / ((1.0f32 + rp) * root);
                let wp = (dr + r1 * w - rp) / (1.0f32 + rp);
                let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
                // f − E = 2 atan(e sin E / (1 + √(1−e²) − e cos E)); denominator > 0.
                let corr = 2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
                dr = rp;
                u = up;
                w = wp;
                ph = ph + dz + corr;
            } else {
                fails += 1;
                dr = nan;
                u = dr;
                w = dr;
                ph = dr;
            }

            // Kick at k+1.
            th = turn_angle(turn0 + (k + 1) * rate) + ph;
            c = f32::cos(th);
            s = f32::sin(th);
            rr = r0 * (1.0f32 + dr);
            let mb = ((k + 1 - mbase) * 4) as usize;
            let nx = moon[mb] - rr * c;
            let ny = moon[mb + 1] - rr * s;
            if enc_r2 > 0.0 {
                let c2 = closest2(dx, dy, 0.0f32, nx, ny, 0.0f32);
                if c2 < enc_r2 {
                    enc_steps += 1;
                    if enc_first == 4294967295u32 && enc_hi == 0u32 {
                        // First encounter at absolute step S = k + 1 ≥ 1:
                        // (S mod 2³², S / 2³²), except S = 2³² − 1 → (0, 0),
                        // since (MAX, 0) means none.
                        let lo = k + 1;
                        let mut hi = khi;
                        if lo < k0 {
                            hi += 1u32;
                        }
                        if hi == 0u32 && lo == 4294967295u32 {
                            enc_first = 0u32;
                            enc_hi = 0u32;
                        } else {
                            enc_first = lo;
                            enc_hi = hi;
                        }
                    }
                }
                let q = f32::sqrt(c2);
                if q < emin {
                    emin = q;
                }
            }
            dx = nx;
            dy = ny;
            d2 = dx * dx + dy * dy;
            ax = 0.0f32;
            ay = 0.0f32;
            if moon[mb + 2] > 0.0 {
                let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
                ax = dx * g - moon[mb] * moon[mb + 3];
                ay = dy * g - moon[mb + 1] * moon[mb + 3];
            }
            hk = dt / vc;
            if j + 1 == steps {
                hk = 0.5f32 * dt / vc;
            }
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;
        }
        if !(dr == dr && u == u && w == w && ph == ph) {
            nonfinite = 1;
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        out_pos[b] = rr * c;
        out_pos[b + 1] = rr * s;
        out_pos[b + 2] = 0.0;
        out_pos[b + 3] = 1.0;
        out_vel[b] = vc * (u * c - (1.0f32 + w) * s);
        out_vel[b + 1] = vc * (u * s + (1.0f32 + w) * c);
        out_vel[b + 2] = 0.0;
        out_vel[b + 3] = 0.0;
        diag[db] = it_sum;
        diag[db + 1] = it_max;
        diag[db + 2] = fails;
        diag[db + 3] = enc_steps;
        diag[db + 4] = enc_first;
        diag[db + 5] = nonfinite;
        diag[db + 7] = enc_hi;
        enc_min[i as usize] = emin;
    }
}

// ------------------------------------------------------------------ host

#[derive(Debug)]
pub enum GpuWhError {
    /// The polar variant is planar: z and v_z must vanish.
    NotPlanar {
        tracer: usize,
    },
    Setup(String),
    /// A request the step clock cannot take (EXP-049): the absolute step
    /// would overflow u64, or a path without the wrap fix would reach
    /// [`UNFIXED_FIRST_UNSUPPORTED_STEP`]. Refused before anything changed.
    Clock(String),
}

/// The earliest step a kernel without the EXP-049 fix cannot handle: its
/// first-encounter word collides with the "none" sentinel there, and its
/// loop fails one step later at 2³². Guarded paths (`GpuWh`, `lab`, the
/// experimental `wh_x` kernels) refuse any dispatch reaching it.
pub const UNFIXED_FIRST_UNSUPPORTED_STEP: u64 = (1u64 << 32) - 1;

/// EXP-049: the first-encounter step S (absolute, S ≥ 1, since a step is
/// flagged after its drift, as `k + 1`) as diagnostic words (4, 7):
/// (S mod 2³², S / 2³²), except S = 2³² − 1, which is (0, 0) because
/// (`u32::MAX`, 0) means "no encounter". Bijective on S in [1, 2⁶⁴ − 1].
pub fn encode_first_encounter(s: u64) -> (u32, u32) {
    assert!(s >= 1, "first-encounter steps are one-based");
    if s == (1u64 << 32) - 1 {
        (0, 0)
    } else {
        (s as u32, (s >> 32) as u32)
    }
}

/// Inverse of [`encode_first_encounter`]; `None` for (`u32::MAX`, 0).
pub fn decode_first_encounter(w4: u32, w7: u32) -> Option<u64> {
    match (w4, w7) {
        (u32::MAX, 0) => None,
        (0, 0) => Some((1u64 << 32) - 1),
        (lo, hi) => Some(((hi as u64) << 32) | lo as u64),
    }
}

/// Per-run numerical diagnostics over the whole population.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagnostics {
    pub drifts: u64,
    pub newton_iterations: u64,
    pub newton_max: u32,
    pub failures: u64,
    pub failed_tracers: u64,
    pub non_finite_tracers: u64,
    pub encounter_tracers: u64,
    pub encounter_steps: u64,
    pub min_moon_distance: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    /// Host→device bytes: initial state, per-tracer parameters, ephemeris.
    pub upload_bytes: u64,
    /// Device→host bytes read for validation (zero in timed replays).
    pub readback_bytes: u64,
    /// Host time to build and upload inputs.
    pub upload_ms: f64,
    /// GPU time of all integration launches (timestamp queries).
    pub device_ms: f64,
    /// Host wall time from first launch to completed sync.
    pub launch_wall_ms: f64,
}

pub struct GpuWhResult {
    pub run: Run,
    pub diag: Diagnostics,
    pub timing: Timing,
}

/// Planet-centred moon position and indirect coefficient at every epoch,
/// computed in f64 from the exact two-body orbit, then rounded to f32.
/// Layout (x, y, z or G m_moon for polar, G m_moon / |r_m|³).
fn ephemeris(wh: &WhTracers, n_steps: u64, dt: f64, polar: bool) -> (Vec<f32>, f32) {
    let mut v = Vec::with_capacity((n_steps as usize + 1) * 4);
    let gm = wh.perturber.map(|p| p.gm_secondary).unwrap_or(0.0);
    for k in 0..=n_steps {
        let (r, ind) = match wh.perturber {
            Some(p) => {
                let r = p.relative(k as f64 * dt).expect("bound perturber");
                (r, gm / (r.norm2() * r.norm()))
            }
            // No moon: far away and massless, so kicks vanish exactly.
            None => (Vec3::new(1e6, 0.0, 0.0), 0.0),
        };
        let third = if polar { gm } else { r.z };
        v.extend_from_slice(&[r.x as f32, r.y as f32, third as f32, ind as f32]);
    }
    (v, gm as f32)
}

/// Polar residual initial state, per-tracer parameters and turn clock for
/// the tracers of `wh` at step size `dt` (all computed in f64, then rounded).
#[allow(clippy::type_complexity)]
pub fn polar_init(wh: &WhTracers, dt: f64) -> Result<(Vec<f32>, Vec<f32>, Vec<u32>), GpuWhError> {
    let n = wh.r.len();
    let gm_c = wh.gm_central;
    let mut st = Vec::with_capacity(n * 4);
    let mut pa = Vec::with_capacity(n * 4);
    let mut cl = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (r, v) = (wh.r[i], wh.v[i]);
        if r.z.abs() > 1e-12 || v.z.abs() > 1e-12 {
            return Err(GpuWhError::NotPlanar { tracer: i });
        }
        let r0 = r.norm();
        let vc = (gm_c / r0).sqrt();
        let h = dt * vc / r0;
        let ur = r.dot(v) / (r0 * vc);
        let wt = (r.x * v.y - r.y * v.x) / (r0 * vc) - 1.0;
        st.extend_from_slice(&[0.0, ur as f32, wt as f32, 0.0]);
        pa.extend_from_slice(&[r0 as f32, vc as f32, h as f32, 0.0]);
        cl.extend_from_slice(&[turn(r.y.atan2(r.x)), turn(h)]);
    }
    Ok((st, pa, cl))
}

/// EXP-043 re-encoding (harness use; `polar_init` itself is unchanged): one
/// planar f64 state into the polar residual state, parameters and turn
/// clock, with `polar_init`'s arithmetic for a tracer at the start of its own
/// reference orbit. `None` if the state is not planar.
pub fn polar_encode(
    gm_c: f64,
    dt: f64,
    r: Vec3,
    v: Vec3,
) -> Option<([f32; 4], [f32; 4], [u32; 2])> {
    if r.z.abs() > 1e-12 || v.z.abs() > 1e-12 {
        return None;
    }
    let r0 = r.norm();
    let vc = (gm_c / r0).sqrt();
    let h = dt * vc / r0;
    let ur = r.dot(v) / (r0 * vc);
    let wt = (r.x * v.y - r.y * v.x) / (r0 * vc) - 1.0;
    Some((
        [0.0, ur as f32, wt as f32, 0.0],
        [r0 as f32, vc as f32, h as f32, 0.0],
        [turn(r.y.atan2(r.x)), turn(h)],
    ))
}

/// Inverse of [`polar_encode`] for a freshly encoded state (δr = φ = 0),
/// for validation: the planet-centred position and velocity it stands for.
pub fn polar_decode_fresh(st: [f32; 4], pa: [f32; 4], cl: [u32; 2]) -> (Vec3, Vec3) {
    let th = cl[0] as f64 / 4294967296.0 * std::f64::consts::TAU;
    let (r0, vc) = (pa[0] as f64, pa[1] as f64);
    let (c, s) = (th.cos(), th.sin());
    let (vr, vt) = (st[1] as f64 * vc, (1.0 + st[2] as f64) * vc);
    (
        Vec3::new(r0 * c, r0 * s, 0.0),
        Vec3::new(vr * c - vt * s, vr * s + vt * c, 0.0),
    )
}

/// Angle as a u32 fraction of a turn (2³² per turn), rounded in f64.
pub fn turn(angle: f64) -> u32 {
    let t = angle / std::f64::consts::TAU;
    let f = t - t.floor();
    ((f * 4294967296.0).round() as u64 % 4294967296) as u32
}

/// Moon ephemeris window for steps `k0..=k1` of size `dt`: planet-centred
/// (x, y, G m_moon, G m_moon / |r|³) per epoch, for the polar kernel.
pub fn polar_ephemeris(p: &cosmos_reference::wh::TwoBody, k0: u64, k1: u64, dt: f64) -> Vec<f32> {
    let mut v = Vec::with_capacity(((k1 - k0) as usize + 1) * 4);
    let gm = p.gm_secondary;
    for k in k0..=k1 {
        let r = p.relative(k as f64 * dt).expect("bound perturber");
        let ind = gm / (r.norm2() * r.norm());
        v.extend_from_slice(&[r.x as f32, r.y as f32, gm as f32, ind as f32]);
    }
    v
}

pub(crate) fn upload_f32(client: &Client, data: &[f32]) -> Handle {
    client.create_from_slice(f32::as_bytes(data))
}

pub(crate) fn upload_u32(client: &Client, data: &[u32]) -> Handle {
    client.create_from_slice(u32::as_bytes(data))
}

pub(crate) fn read_f32(client: &Client, h: &Handle, len: usize) -> Vec<f32> {
    let b = client.read_one(h.clone()).expect("GPU read");
    f32::from_bytes(&b)[..len].to_vec()
}

pub(crate) fn read_u32(client: &Client, h: &Handle, len: usize) -> Vec<u32> {
    let b = client.read_one(h.clone()).expect("GPU read");
    u32::from_bytes(&b)[..len].to_vec()
}

#[allow(unsafe_code)]
pub(crate) fn arg(h: &Handle, len: usize) -> BufferArg {
    // SAFETY: every handle passed here was allocated with at least `len`
    // elements of the kernel's element type, and the kernels index below it.
    unsafe { BufferArg::from_raw_parts(h.clone(), len) }
}

/// Run `variant` on `sc` for `n_steps` of `total_time / n_steps`, with
/// `n_out` equally spaced outputs. With `observe`, outputs are read back
/// (validation); otherwise only the final state is read, after timing.
/// `encounter_radius` enables close-encounter flagging (moon runs only).
/// `keep` restricts the recorded outputs (and listed encounters) to those
/// tracer slots; diagnostics always cover the whole population.
#[allow(clippy::too_many_arguments)]
pub fn run(
    ctx: &GpuContext,
    variant: Variant,
    sc: &Scenario,
    n_steps: u64,
    n_out: u64,
    total_time: f64,
    encounter_radius: Option<f64>,
    observe: bool,
    keep: Option<&[usize]>,
) -> Result<GpuWhResult, GpuWhError> {
    assert_eq!(n_steps % n_out, 0);
    // EXP-049 A3: this path keeps u32 step indices without the wrap fix.
    if n_steps >= UNFIXED_FIRST_UNSUPPORTED_STEP {
        return Err(GpuWhError::Clock(format!(
            "GpuWh runs at most {} steps (u32 indices, no wrap fix); asked for {n_steps}",
            UNFIXED_FIRST_UNSUPPORTED_STEP - 1
        )));
    }
    let client = &ctx.client;
    let dt = total_time / n_steps as f64;
    let every = n_steps / n_out;
    let t_up = Instant::now();
    let wh = WhTracers::new(&sc.state, &sc.force, dt)
        .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
    let n = wh.r.len();
    let polar = variant == Variant::Polar;
    let (moon, gm_m) = ephemeris(&wh, n_steps, dt, polar);
    let enc_r2 = match (wh.perturber, encounter_radius) {
        (Some(_), Some(r)) => (r * r) as f32,
        _ => 0.0,
    };

    let mut diag0 = vec![0u32; n * DIAG_U];
    for d in diag0.chunks_mut(DIAG_U) {
        d[4] = u32::MAX;
    }
    let moon_h = upload_f32(client, &moon);
    let diag_h = upload_u32(client, &diag0);
    let emin_h = upload_f32(client, &vec![f32::MAX; n]);
    let mut upload_bytes = (moon.len() * 4 + diag0.len() * 4 + n * 4) as u64;

    // Variant-specific state.
    let gm_c = wh.gm_central;
    let (a_h, b_h, params_h, clock_h);
    let out_pos_h;
    let out_vel_h;
    match variant {
        Variant::Cartesian => {
            let mut p = Vec::with_capacity(n * 4);
            let mut v = Vec::with_capacity(n * 4);
            for i in 0..n {
                p.extend_from_slice(&[wh.r[i].x as f32, wh.r[i].y as f32, wh.r[i].z as f32, 0.0]);
                v.extend_from_slice(&[wh.v[i].x as f32, wh.v[i].y as f32, wh.v[i].z as f32, 0.0]);
            }
            a_h = upload_f32(client, &p);
            b_h = upload_f32(client, &v);
            upload_bytes += (p.len() + v.len()) as u64 * 4;
            params_h = None;
            clock_h = None;
            out_pos_h = a_h.clone();
            out_vel_h = b_h.clone();
        }
        Variant::Polar => {
            let (st, pa, cl) = polar_init(&wh, dt)?;
            a_h = upload_f32(client, &st);
            b_h = a_h.clone();
            params_h = Some(upload_f32(client, &pa));
            clock_h = Some(upload_u32(client, &cl));
            upload_bytes += ((st.len() + pa.len()) * 4 + cl.len() * 4) as u64;
            out_pos_h = client.empty(n * 16);
            out_vel_h = client.empty(n * 16);
        }
    }
    cubecl::future::block_on(client.sync()).expect("sync");
    let upload_ms = t_up.elapsed().as_secs_f64() * 1e3;

    let cubes = CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1);
    let launch = |k0: u32, k1: u32| match variant {
        Variant::Cartesian => wh_cartesian::launch(
            client,
            cubes.clone(),
            CubeDim::new_1d(CUBE),
            arg(&a_h, n * 4),
            arg(&b_h, n * 4),
            arg(&moon_h, moon.len()),
            arg(&diag_h, n * DIAG_U),
            arg(&emin_h, n),
            n as u32,
            k0,
            k1,
            gm_c as f32,
            gm_m,
            dt as f32,
            enc_r2,
            f32::NAN,
        ),
        Variant::Polar => wh_polar::launch(
            client,
            cubes.clone(),
            CubeDim::new_1d(CUBE),
            arg(&a_h, n * 4),
            arg(params_h.as_ref().unwrap(), n * 4),
            arg(clock_h.as_ref().unwrap(), n * 2),
            arg(&moon_h, moon.len()),
            arg(&diag_h, n * DIAG_U),
            arg(&emin_h, n),
            arg(&out_pos_h, n * 4),
            arg(&out_vel_h, n * 4),
            n as u32,
            k0,
            k1,
            0,
            0,
            dt as f32,
            enc_r2,
            f32::NAN,
        ),
    };

    // Initial output (t = 0) as the representation sees it: f32 inputs.
    let all: Vec<usize> = (0..n).collect();
    let keep = keep.unwrap_or(&all);
    let to_vec = |f: &[f32]| -> Vec<Vec3> {
        let c = f.as_chunks::<4>().0;
        keep.iter()
            .map(|&i| Vec3::new(c[i][0] as f64, c[i][1] as f64, c[i][2] as f64))
            .collect()
    };
    let mut pos = vec![keep.iter().map(|&i| wh.r[i]).collect::<Vec<_>>()];
    let mut vel = vec![keep.iter().map(|&i| wh.v[i]).collect::<Vec<_>>()];
    let kept: std::collections::HashSet<usize> = keep.iter().copied().collect();
    let mut readback_bytes = 0u64;
    let mut device_ms = 0.0;
    let t_launch = Instant::now();
    for o in 0..n_out {
        let k0 = (o * every) as u32;
        let k1 = ((o + 1) * every) as u32;
        let (_, profile) = client
            .profile(|| launch(k0, k1), variant.label())
            .expect("profile");
        let ticks = cubecl::future::block_on(profile.resolve()).expect("device time");
        device_ms += ticks.duration().as_secs_f64() * 1e3;
        if observe || o + 1 == n_out {
            if o + 1 == n_out {
                cubecl::future::block_on(client.sync()).expect("sync");
            }
            let p = read_f32(client, &out_pos_h, n * 4);
            let v = read_f32(client, &out_vel_h, n * 4);
            readback_bytes += (n * 32) as u64;
            pos.push(to_vec(&p));
            vel.push(to_vec(&v));
        }
    }
    let launch_wall_ms = t_launch.elapsed().as_secs_f64() * 1e3;

    let d = read_u32(client, &diag_h, n * DIAG_U);
    let em = read_f32(client, &emin_h, n);
    readback_bytes += (n * DIAG_U * 4 + n * 4) as u64;
    let mut diag = Diagnostics {
        drifts: n as u64 * n_steps,
        min_moon_distance: f64::INFINITY,
        ..Default::default()
    };
    let mut encounters = Vec::new();
    for (i, c) in d.chunks(DIAG_U).enumerate() {
        diag.newton_iterations += c[0] as u64;
        diag.newton_max = diag.newton_max.max(c[1]);
        diag.failures += c[2] as u64;
        diag.failed_tracers += (c[2] > 0) as u64;
        diag.encounter_steps += c[3] as u64;
        diag.non_finite_tracers += c[5] as u64;
        if c[3] > 0 {
            diag.encounter_tracers += 1;
        }
        if c[3] > 0 && kept.contains(&i) {
            encounters.push(Encounter {
                tracer_id: sc.state.tracers.id[i].0,
                step: c[4] as u64,
                min_distance: em[i] as f64,
            });
        }
        if enc_r2 > 0.0 {
            diag.min_moon_distance = diag.min_moon_distance.min(em[i] as f64);
        }
    }

    let mut h = StableHasher::default();
    for x in pos.last().unwrap().iter().chain(vel.last().unwrap()) {
        h.vec3(*x);
    }
    let run = Run {
        method: Method::External(variant.label()),
        with_moon: wh.perturber.is_some(),
        n_steps,
        dt,
        pos,
        vel,
        encounters,
        kepler: Some(KeplerStats {
            mean_iterations: diag.newton_iterations as f64 / diag.drifts.max(1) as f64,
            max_iterations: diag.newton_max,
            failures: diag.failures,
            drifts: diag.drifts,
        }),
        final_hash: h.finish(),
    };
    Ok(GpuWhResult {
        run,
        diag,
        timing: Timing {
            upload_bytes,
            readback_bytes,
            upload_ms,
            device_ms,
            launch_wall_ms,
        },
    })
}
