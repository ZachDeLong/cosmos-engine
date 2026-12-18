//! Candidate f32 polar kernels (docs/validation/fp32-precision-protocol.md,
//! Part 2).
//!
//! One kernel, [`wh_polar_x`], with each candidate modification as a
//! compile-time option. With every option off it is the baseline
//! [`crate::wh::wh_polar`] expression for expression (checked bitwise by a
//! test); the baseline itself is left untouched as the immutable reference.
//!
//! | Option | Id | Change |
//! |---|---|---|
//! | `params` | X-I | clock rate derived from the f32 h; Δt/v_c precomputed in f64 |
//! | `clock` | X-C | integer-anchored kick angle: octant reduction of the turn count, polynomial sin/cos |
//! | `fold` | X-P | whole clock units of φ moved into a per-tracer u32 turn offset each step |
//! | `kahan` | X-Pk | TwoSum accumulation of φ with a low word |
//! | `vel` | X-V | TwoSum kick accumulation of u, w; the drift reads the low words once |
//! | `drift` | X-D | drift trig by angle addition from per-tracer (sin h, cos h) as hi/lo f32 pairs, polynomial sin/cos/atan |
//! | `invariant` | X-E | state (Δi, e cos E, e sin E, φ): the drift leaves Δi untouched |
//!
//! None of the options uses the Jacobi constant.

#![allow(clippy::eq_op, clippy::manual_clamp)]
// Branches on `#[comptime]` options are resolved at kernel expansion, but
// rustc sees the defaults as dead stores.
#![allow(unused_assignments)]
// Polynomial coefficients are written as published (Cephes).
#![allow(clippy::excessive_precision)]

use cubecl::prelude::*;

use crate::wh::{GpuWhError, MAX_NEWTON, polar_init, turn};
use cosmos_reference::wh::WhTracers;

/// Candidate options; `Default` is the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct XCfg {
    pub params: bool,
    pub clock: bool,
    pub fold: bool,
    pub kahan: bool,
    pub vel: bool,
    pub drift: bool,
    pub invariant: bool,
}

impl XCfg {
    /// Protocol ids of the enabled options, e.g. "X-I+X-D"; "baseline" if none.
    pub fn label(&self) -> String {
        let mut v = Vec::new();
        for (on, id) in [
            (self.params, "X-I"),
            (self.clock, "X-C"),
            (self.fold, "X-P"),
            (self.kahan, "X-Pk"),
            (self.vel, "X-V"),
            (self.drift, "X-D"),
            (self.invariant, "X-E"),
        ] {
            if on {
                v.push(id);
            }
        }
        if v.is_empty() {
            "baseline".into()
        } else {
            v.join("+")
        }
    }

    /// Parse "X-I+X-D" (or "baseline").
    pub fn parse(s: &str) -> Option<Self> {
        let mut c = XCfg::default();
        if s == "baseline" {
            return Some(c);
        }
        for id in s.split('+') {
            match id {
                "X-I" => c.params = true,
                "X-C" => c.clock = true,
                "X-P" => c.fold = true,
                "X-Pk" => c.kahan = true,
                "X-V" => c.vel = true,
                "X-D" => c.drift = true,
                "X-E" => c.invariant = true,
                _ => return None,
            }
        }
        c.valid().then_some(c)
    }

    /// Fold and Kahan both own φ; compensated u, w has no meaning in the
    /// invariant state.
    pub fn valid(&self) -> bool {
        !(self.fold && self.kahan) && !(self.vel && self.invariant)
    }

    /// Extra persistent bytes per tracer over the baseline.
    pub fn extra_bytes(&self) -> usize {
        let mut b = 0;
        if self.fold {
            b += 4;
        }
        if self.kahan {
            b += 4;
        }
        if self.vel {
            b += 8;
        }
        if self.drift {
            b += 16;
        }
        b
    }

    pub fn needs_aux(&self) -> bool {
        self.kahan || self.vel
    }
}

const TURN24: f32 = std::f32::consts::TAU / 16_777_216.0;
const PI32: f32 = std::f32::consts::PI;
const QUARTER_PI: f32 = std::f32::consts::FRAC_PI_4;
/// Radians per unit of the u32 turn counter (2π / 2³²).
const TURN32: f32 = std::f32::consts::TAU / 4_294_967_296.0;
/// 2π − f32(2π), so TURN·(1 + lo/hi) carries the exact turn length.
const TAU_LO: f32 = (std::f64::consts::TAU - std::f32::consts::TAU as f64) as f32;
const TURN24_LO: f32 = TAU_LO / 16_777_216.0;
const TURN32_LO: f32 = TAU_LO / 4_294_967_296.0;

/// φ − m·(2π/2²⁴) with the two-part turn constant, single roundings.
#[cube]
fn sub_turns(ph: f32, m: f32) -> f32 {
    let r = fma(-m, TURN24, ph);
    fma(-m, TURN24_LO, r)
}

#[cube]
fn turn_angle(base: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    f32::cast_from(shifted) * TURN24 - PI32
}

/// Closest approach of linear relative motion d0 → d1, squared (planar).
#[cube]
fn closest2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let ex = bx - ax;
    let ey = by - ay;
    let az = 0.0f32;
    let ez = 0.0f32;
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

/// sin on [−π/4, π/4] (Cephes sinf kernel, ~1 ulp).
#[cube]
fn sin_k(x: f32) -> f32 {
    let z = x * x;
    ((-1.9515295891e-4f32 * z + 8.3321608736e-3f32) * z - 1.6666654611e-1f32) * z * x + x
}

/// cos − 1 on [−π/4, π/4] (Cephes cosf kernel without the leading 1).
#[cube]
fn cosm1_k(x: f32) -> f32 {
    let z = x * x;
    ((2.443315711809948e-5f32 * z - 1.388731625493765e-3f32) * z + 4.166664568298827e-2f32) * z * z
        - 0.5f32 * z
}

/// atan on |x| ≤ tan(π/8) (Cephes atanf kernel).
#[cube]
fn atan_k(x: f32) -> f32 {
    let z = x * x;
    (((8.05374449538e-2f32 * z - 1.38776856032e-1f32) * z + 1.99777106478e-1f32) * z
        - 3.33329491539e-1f32)
        * z
        * x
        + x
}

/// (cos, sin) of the angle `turn·2π/2³² + ph` without forming a large f32
/// angle: φ's whole 2⁸-turn units join the integer turn, the turn is reduced
/// to the nearest quarter turn in integer arithmetic, and the remainder
/// (|y| ≤ π/4 + |φ residual|) goes through the polynomial kernels.
#[cube]
fn anchored_cs(turn: u32, ph: f32) -> (f32, f32) {
    let m = f32::round(ph / TURN24);
    let ph_r = sub_turns(ph, m);
    let t = turn + (u32::cast_from(i32::cast_from(m)) << 8u32);
    let tq = t + 536870912u32; // + 2²⁹: round to the nearest quarter turn
    let q = tq >> 30u32;
    let rem = i32::cast_from(tq & 1073741823u32) - 536870912i32;
    // Split the remainder so the high part converts to f32 exactly.
    let hi = rem & -256i32;
    let lo = rem - hi;
    let hf = f32::cast_from(hi);
    let y = fma(
        hf,
        TURN32,
        hf * TURN32_LO + (f32::cast_from(lo) * TURN32 + ph_r),
    );
    let s0 = sin_k(y);
    let c0 = 1.0f32 + cosm1_k(y);
    let mut c = c0;
    let mut s = s0;
    if q == 1 {
        c = -s0;
        s = c0;
    } else if q == 2 {
        c = -c0;
        s = -s0;
    } else if q == 3 {
        c = s0;
        s = -c0;
    }
    (c, s)
}

/// sin and cos of h + Δz: hardware (baseline) or angle addition from the
/// tracer's (sin h, cos h), each a hi + lo f32 pair, with polynomial sin/cos
/// of Δz. The low words make the result's error a fresh rounding at every
/// evaluation rather than a constant per-tracer norm error. Returns
/// (sin, cos, 1 if the hardware fallback was used).
#[cube]
#[allow(clippy::too_many_arguments)]
fn drift_sc(
    h: f32,
    dz: f32,
    sh: f32,
    shl: f32,
    ch: f32,
    chl: f32,
    #[comptime] xd: bool,
) -> (f32, f32, u32) {
    let mut sn = 0.0f32;
    let mut cs = 0.0f32;
    let mut fb = 0u32;
    if xd {
        if f32::abs(dz) <= QUARTER_PI {
            let sd = sin_k(dz);
            let cd = cosm1_k(dz);
            sn = sh + (shl + (sh * cd + ch * sd));
            cs = ch + (chl + (ch * cd - sh * sd));
        } else {
            sn = f32::sin(h + dz);
            cs = f32::cos(h + dz);
            fb = 1u32;
        }
    } else {
        sn = f32::sin(h + dz);
        cs = f32::cos(h + dz);
    }
    (sn, cs, fb)
}

#[cube]
fn atan_x(x: f32, #[comptime] xd: bool) -> (f32, u32) {
    let mut r = 0.0f32;
    let mut fb = 0u32;
    if xd {
        if f32::abs(x) <= 0.41421356f32 {
            r = atan_k(x);
        } else {
            r = f32::atan(x);
            fb = 1u32;
        }
    } else {
        r = f32::atan(x);
    }
    (r, fb)
}

/// TwoSum: (s, e) with s + e = a + b exactly.
///
/// The NVIDIA Vulkan compiler folds `(a + b) − a` to `b` and
/// `s − (s − a)` to `a`, which silently zeroes or truncates the error term
/// (WGSL has no `precise`). Forming the sum and the second difference as
/// FMAs with `one` = 1.0 passed at launch hides them from those rewrites;
/// the roundings are identical. Checked by a GPU test.
#[cube]
fn two_sum(a: f32, b: f32, one: f32) -> (f32, f32) {
    let s = fma(a, one, b);
    let bp = s - a;
    let ap = fma(-bp, one, s);
    (s, (a - ap) + (b - bp))
}

/// (δr, u, w) from the invariant state (Δi, e cos E, e sin E).
#[cube]
fn from_invariant(di: f32, ec: f32, es: f32) -> (f32, f32, f32) {
    let ia = 1.0f32 + di;
    let root = f32::sqrt(ia);
    let e2 = ec * ec + es * es;
    let rp = (-ec - di) / ia;
    let up = es / ((1.0f32 + rp) * root);
    let l = f32::sqrt((1.0f32 - e2) / ia);
    // L − 1 in residual form: ((1 − e²)/ia − 1)/(L + 1).
    let lm1 = (-e2 - di) / (ia * (l + 1.0f32));
    let wp = (lm1 - rp) / (1.0f32 + rp);
    (rp, up, wp)
}

/// Candidate polar kernel. Buffers as [`crate::wh::wh_polar`] plus:
/// `aux` (φ low, u low, w low, 0) when `kahan` or `vel`; `offs` per-tracer
/// u32 turn offset when `fold`; `trig` (sin h hi, lo, cos h hi, lo) when
/// `drift`. Unused
/// extras may be one-element dummies. `params[3]` holds Δt/v_c (used with
/// `params`). Diagnostics slot 6 counts polynomial-range fallbacks.
/// With `invariant`, `state` holds (Δi, e cos E, e sin E, φ).
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn wh_polar_x(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    aux: &mut [f32],
    offs: &mut [u32],
    trig: &[f32],
    moon: &[f32],
    diag: &mut [u32],
    enc_min: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    k0: u32,
    k1: u32,
    mbase: u32,
    dt: f32,
    enc_r2: f32,
    nan: f32,
    one: f32,
    #[comptime] xi: bool,
    #[comptime] xc: bool,
    #[comptime] xp: bool,
    #[comptime] xpk: bool,
    #[comptime] xv: bool,
    #[comptime] xd: bool,
    #[comptime] xe: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        // Baseline state (δr, u, w, φ), or invariant (Δi, ec, es, φ).
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let mut di_s = 0.0f32;
        let mut ec_s = 0.0f32;
        let mut es_s = 0.0f32;
        if xe {
            di_s = state[b];
            ec_s = state[b + 1];
            es_s = state[b + 2];
            let (a, bb, cc) = from_invariant(di_s, ec_s, es_s);
            dr = a;
            u = bb;
            w = cc;
        }
        let r0 = params[b];
        let vc = params[b + 1];
        let h = params[b + 2];
        let hkp = params[b + 3];
        let cb = (i * 2) as usize;
        let turn0 = clock[cb];
        let rate = clock[cb + 1];
        let mut off = 0u32;
        if xp {
            off = offs[i as usize];
        }
        let mut ph_lo = 0.0f32;
        let mut u_lo = 0.0f32;
        let mut w_lo = 0.0f32;
        if xpk {
            ph_lo = aux[b];
        }
        if xv {
            u_lo = aux[b + 1];
            w_lo = aux[b + 2];
        }
        let mut sh = 0.0f32;
        let mut shl = 0.0f32;
        let mut ch = 0.0f32;
        let mut chl = 0.0f32;
        if xd {
            sh = trig[b];
            shl = trig[b + 1];
            ch = trig[b + 2];
            chl = trig[b + 3];
        }
        let db = (i * 8) as usize;
        let mut it_sum = diag[db];
        let mut it_max = diag[db + 1];
        let mut fails = diag[db + 2];
        let mut enc_steps = diag[db + 3];
        let mut enc_first = diag[db + 4];
        let mut nonfinite = diag[db + 5];
        let mut fallback = diag[db + 6];
        let mut emin = enc_min[i as usize];

        // Position at k0 and opening half kick.
        let mut c = 0.0f32;
        let mut s = 0.0f32;
        if xc {
            let (c1, s1) = anchored_cs(turn0 + k0 * rate + off, ph);
            c = c1;
            s = s1;
        } else {
            let th = turn_angle(turn0 + k0 * rate + off) + ph;
            c = f32::cos(th);
            s = f32::sin(th);
        }
        let mut rr = r0 * (1.0f32 + dr);
        let mb = ((k0 - mbase) * 4) as usize;
        let mut dx = moon[mb] - rr * c;
        let mut dy = moon[mb + 1] - rr * s;
        let mut d2 = dx * dx + dy * dy;
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        if moon[mb + 2] > 0.0 {
            let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
            ax = dx * g - moon[mb] * moon[mb + 3];
            ay = dy * g - moon[mb + 1] * moon[mb + 3];
        }
        let mut hk = 0.0f32;
        if xi {
            hk = 0.5f32 * hkp;
        } else {
            hk = 0.5f32 * dt / vc;
        }
        if k1 == k0 {
            hk = 0.0f32;
        }
        if xe {
            let du = (ax * c + ay * s) * hk;
            let dw = (ay * c - ax * s) * hk;
            let ddv = dw * (2.0f32 + 2.0f32 * w + dw) + du * (2.0f32 * u + du);
            let r1 = 1.0f32 + dr;
            u += du;
            w += dw;
            di_s -= ddv;
            ec_s += r1 * ddv;
            es_s = r1 * u * f32::sqrt(1.0f32 + di_s);
        } else if xv {
            let (us, ue) = two_sum(u, (ax * c + ay * s) * hk, one);
            let (ws, we) = two_sum(w, (ay * c - ax * s) * hk, one);
            u = us;
            w = ws;
            u_lo += ue;
            w_lo += we;
        } else {
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;
        }

        for k in k0..k1 {
            // ---------------------------------------------------- drift
            let mut r1 = 1.0f32 + dr;
            let mut di = 0.0f32;
            let mut ec = 0.0f32;
            let mut es = 0.0f32;
            let mut ia = 0.0f32;
            let mut root = 0.0f32;
            if xe {
                di = di_s;
                ec = ec_s;
                es = es_s;
                ia = 1.0f32 + di;
                root = f32::sqrt(ia);
            } else if xv {
                let dv =
                    2.0f32 * w + w * w + u * u + (2.0f32 * (1.0f32 + w) * w_lo + 2.0f32 * u * u_lo);
                di = -2.0f32 * dr / r1 - dv;
                ia = 1.0f32 + di;
                root = f32::sqrt(ia);
                ec = dr + r1 * dv;
                es = r1 * (u + u_lo) * root;
            } else {
                let dv = 2.0f32 * w + w * w + u * u;
                di = -2.0f32 * dr / r1 - dv;
                ia = 1.0f32 + di;
                root = f32::sqrt(ia);
                ec = dr + r1 * dv;
                es = r1 * u * root;
            }
            let mut ok = ia > 0.0;
            let dm = h * (di * root + di / (root + 1.0f32));
            let mut dz = dm;
            let mut iters = 0u32;
            let mut conv = false;
            if ok {
                for _ in 0..MAX_NEWTON {
                    if !conv {
                        let (sn, cs, fb) = drift_sc(h, dz, sh, shl, ch, chl, xd);
                        fallback += fb;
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
                let (sn, cs, fb) = drift_sc(h, dz, sh, shl, ch, chl, xd);
                fallback += fb;
                let ec2 = ec * cs - es * sn;
                let es2 = ec * sn + es * cs;
                let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
                let (a2, f2) = atan_x(es2 / (kk - ec2), xd);
                let (a1, f1) = atan_x(es / (kk - ec), xd);
                fallback += f1 + f2;
                let corr = 2.0f32 * (a2 - a1);
                if xe {
                    ec_s = ec2;
                    es_s = es2;
                    let (a, bb, cc) = from_invariant(di_s, ec_s, es_s);
                    dr = a;
                    u = bb;
                    w = cc;
                } else {
                    let rp = (-ec2 - di) / ia;
                    let up = es2 / ((1.0f32 + rp) * root);
                    let wp = (dr + r1 * w - rp) / (1.0f32 + rp);
                    dr = rp;
                    u = up;
                    w = wp;
                    if xv {
                        u_lo = 0.0f32;
                        w_lo = 0.0f32;
                    }
                }
                // ------------------------------------------------ phase
                if xpk {
                    let (s1, e1) = two_sum(ph, dz, one);
                    let (s2, e2) = two_sum(s1, corr, one);
                    let (s3, e3) = two_sum(s2, ph_lo + (e1 + e2), one);
                    ph = s3;
                    ph_lo = e3;
                } else {
                    ph = ph + dz + corr;
                }
                if xp {
                    let m = f32::round(ph / TURN24);
                    ph = sub_turns(ph, m);
                    off += u32::cast_from(i32::cast_from(m)) << 8u32;
                }
            } else {
                fails += 1;
                dr = nan;
                u = dr;
                w = dr;
                ph = dr;
                if xe {
                    di_s = dr;
                    ec_s = dr;
                    es_s = dr;
                }
            }

            // ----------------------------------------------- kick at k+1
            if xc {
                let (c1, s1) = anchored_cs(turn0 + (k + 1) * rate + off, ph);
                c = c1;
                s = s1;
            } else {
                let th = turn_angle(turn0 + (k + 1) * rate + off) + ph;
                c = f32::cos(th);
                s = f32::sin(th);
            }
            rr = r0 * (1.0f32 + dr);
            let mb = ((k + 1 - mbase) * 4) as usize;
            let nx = moon[mb] - rr * c;
            let ny = moon[mb + 1] - rr * s;
            if enc_r2 > 0.0 {
                let c2 = closest2(dx, dy, nx, ny);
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
            d2 = dx * dx + dy * dy;
            ax = 0.0f32;
            ay = 0.0f32;
            if moon[mb + 2] > 0.0 {
                let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
                ax = dx * g - moon[mb] * moon[mb + 3];
                ay = dy * g - moon[mb + 1] * moon[mb + 3];
            }
            if xi {
                hk = hkp;
                if k + 1 == k1 {
                    hk = 0.5f32 * hkp;
                }
            } else {
                hk = dt / vc;
                if k + 1 == k1 {
                    hk = 0.5f32 * dt / vc;
                }
            }
            if xe {
                let du = (ax * c + ay * s) * hk;
                let dw = (ay * c - ax * s) * hk;
                let ddv = dw * (2.0f32 + 2.0f32 * w + dw) + du * (2.0f32 * u + du);
                r1 = 1.0f32 + dr;
                u += du;
                w += dw;
                di_s -= ddv;
                ec_s += r1 * ddv;
                es_s = r1 * u * f32::sqrt(1.0f32 + di_s);
            } else if xv {
                let (us, ue) = two_sum(u, (ax * c + ay * s) * hk, one);
                let (ws, we) = two_sum(w, (ay * c - ax * s) * hk, one);
                u = us;
                w = ws;
                u_lo += ue;
                w_lo += we;
            } else {
                u += (ax * c + ay * s) * hk;
                w += (ay * c - ax * s) * hk;
            }
        }
        if !(dr == dr && u == u && w == w && ph == ph) {
            nonfinite = 1;
        }
        if xe {
            state[b] = di_s;
            state[b + 1] = ec_s;
            state[b + 2] = es_s;
        } else {
            state[b] = dr;
            state[b + 1] = u;
            state[b + 2] = w;
        }
        state[b + 3] = ph;
        if xp {
            offs[i as usize] = off;
        }
        if xpk {
            aux[b] = ph_lo;
        }
        if xv {
            aux[b + 1] = u_lo;
            aux[b + 2] = w_lo;
        }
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
        diag[db + 6] = fallback;
        enc_min[i as usize] = emin;
    }
}

/// Probe kernel for tests: per input (turn, φ, h, Δz) → anchored (cos, sin),
/// X-D drift (sin, cos) of h + Δz from hi/lo (sin h, cos h), the guarded
/// TwoSum error of (φ, Δz), polynomial atan(Δz).
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn probe_x(turn: &[u32], x: &[f32], trig: &[f32], out: &mut [f32], n: u32, one: f32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let ph = x[b];
        let h = x[b + 1];
        let dz = x[b + 2];
        let (c, s) = anchored_cs(turn[i as usize], ph);
        let (sn, cs, _) = drift_sc(h, dz, trig[b], trig[b + 1], trig[b + 2], trig[b + 3], true);
        let (_, e) = two_sum(ph, dz, one);
        let o = (i * 8) as usize;
        out[o] = c;
        out[o + 1] = s;
        out[o + 2] = sn;
        out[o + 3] = cs;
        out[o + 4] = e;
        out[o + 5] = atan_k(dz);
        out[o + 6] = 0.0;
        out[o + 7] = 0.0;
    }
}

/// Run [`probe_x`]: inputs (turn, φ, h, Δz); outputs per input
/// [cos, sin, sin(h+Δz), cos(h+Δz), TwoSum error, atan(Δz), 0, 0].
pub fn probe(ctx: &crate::GpuContext, inp: &[(u32, f32, f32, f32)]) -> Vec<[f32; 8]> {
    let n = inp.len();
    let client = &ctx.client;
    let turns: Vec<u32> = inp.iter().map(|x| x.0).collect();
    let mut x = Vec::with_capacity(n * 4);
    let mut trig = Vec::with_capacity(n * 4);
    for &(_, ph, h, dz) in inp {
        x.extend_from_slice(&[ph, h, dz, 0.0]);
        let h = h as f64;
        trig.extend_from_slice(&hi_lo(h.sin()));
        trig.extend_from_slice(&hi_lo(h.cos()));
    }
    let th = client.create_from_slice(u32::as_bytes(&turns));
    let xh = client.create_from_slice(f32::as_bytes(&x));
    let gh = client.create_from_slice(f32::as_bytes(&trig));
    let oh = client.empty(n * 32);
    probe_x::launch(
        client,
        CubeCount::Static((n as u32).div_ceil(128), 1, 1),
        CubeDim::new_1d(128),
        crate::wh::arg(&th, n),
        crate::wh::arg(&xh, n * 4),
        crate::wh::arg(&gh, n * 4),
        crate::wh::arg(&oh, n * 8),
        n as u32,
        1.0f32,
    );
    let b = client.read_one(oh).expect("GPU read");
    f32::from_bytes(&b)[..n * 8].as_chunks::<8>().0.to_vec()
}

/// Host-side initial data for a candidate: state, params (with Δt/v_c),
/// clock, and (sin h, cos h) pairs, from f64 tracer states.
pub struct XInit {
    pub state: Vec<f32>,
    pub params: Vec<f32>,
    pub clock: Vec<u32>,
    pub trig: Vec<f32>,
}

/// Build [`XInit`] for `cfg`: the baseline polar initial data, plus
/// Δt/v_c in `params[3]` (f64 division, rounded once), the clock rate from
/// the f32 h (X-I), (sin h, cos h) of the f32 h as hi/lo pairs (X-D), and
/// the invariant state from the f64 initial u, w (X-E).
pub fn x_init(wh: &WhTracers, dt: f64, cfg: XCfg) -> Result<XInit, GpuWhError> {
    let (mut st, mut pa, mut cl) = polar_init(wh, dt)?;
    let n = wh.r.len();
    let mut trig = vec![0f32; if cfg.drift { n * 4 } else { 4 }];
    for i in 0..n {
        let (r, v) = (wh.r[i], wh.v[i]);
        let r0 = r.norm();
        let vc = (wh.gm_central / r0).sqrt();
        pa[4 * i + 3] = (dt / vc) as f32;
        let h32 = pa[4 * i + 2] as f64;
        if cfg.params {
            cl[2 * i + 1] = turn(h32);
        }
        if cfg.drift {
            let [a, b] = hi_lo(h32.sin());
            let [c, d] = hi_lo(h32.cos());
            trig[4 * i..4 * i + 4].copy_from_slice(&[a, b, c, d]);
        }
        if cfg.invariant {
            let u = r.dot(v) / (r0 * vc);
            let w = (r.x * v.y - r.y * v.x) / (r0 * vc) - 1.0;
            let dv = 2.0 * w + w * w + u * u;
            let di = -dv;
            st[4 * i] = di as f32;
            st[4 * i + 1] = dv as f32;
            st[4 * i + 2] = (u * (1.0 + di).sqrt()) as f32;
        }
    }
    Ok(XInit {
        state: st,
        params: pa,
        clock: cl,
        trig,
    })
}

/// x as hi + lo f32 words (hi = x rounded, lo = the remainder rounded).
pub fn hi_lo(x: f64) -> [f32; 2] {
    let hi = x as f32;
    [hi, (x - hi as f64) as f32]
}
