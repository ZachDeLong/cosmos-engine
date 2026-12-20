//! Replay-only GPU kernels for timeline seeks (EXP-047, Milestone 4A).
//!
//! Nothing here is used by live runs or normal-speed playback, which keep
//! the frozen [`crate::wh::wh_polar`]. Each kernel must reproduce, bit for
//! bit, what the frozen kernel dispatched once per recorded batch produces;
//! `cosmos-bench seek-verify` checks that (protocol V1–V8).
//!
//! - [`wh_polar_replay`] runs a list of consecutive recorded batches in one
//!   dispatch (candidate F) and can skip the drawable outputs (candidate D).
//!   Every batch boundary keeps the frozen per-dispatch operation sequence:
//!   the ending batch's closing half kick, then everything a fresh dispatch
//!   derives from the stored state (turn angle, cos, sin, radius, moon offset,
//!   d², acceleration), then the next batch's opening half kick, never merged
//!   into one kick; the non-finite test runs at every batch end, where the
//!   frozen kernel runs it at each dispatch end. Diagnostics and the
//!   encounter minimum accumulate in registers exactly as consecutive frozen
//!   dispatches accumulate them through memory.
//! - [`copy_words`] copies a buffer as raw 32-bit words (tick-0 snapshots and
//!   keyframes, candidates B and C): no float is loaded, so NaN payloads and
//!   signed zeros survive.
//! - [`checksum_words`] reduces a buffer to two order-independent 32-bit
//!   sums of position-dependent bijective mixes (keyframe verification,
//!   candidate C). Changing any single word changes both sums.

// `x == x` is the kernels' NaN test (as in `wh`).
#![allow(clippy::eq_op)]

use crate::wh::{MAX_NEWTON, closest2, turn_angle};
use cubecl::prelude::*;

/// Threads per cube for the copy and checksum kernels.
pub const WORD_CUBE: u32 = 256;

/// Polar WH over the recorded batches ending at `ends[eoff..eoff + nb]`
/// (absolute steps as u32), starting at `k0`. `moon[e]` holds epoch `mbase + e`.
/// With `draw`, writes the drawable outputs after the last batch.
/// Same buffer layouts as `wh_polar`; `khi` is the high word of the
/// absolute step `k0` (first-encounter encoding, EXP-049). A run never
/// reaches a multiple of 2³² (`RingSim::advance_batches` routes such
/// batches to `wh_polar`).
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn wh_polar_replay(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    moon: &[f32],
    diag: &mut [u32],
    enc_min: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    ends: &[u32],
    n: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    khi: u32,
    dt: f32,
    enc_r2: f32,
    nan: f32,
    #[comptime] draw: bool,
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

        let mut c = 0.0f32;
        let mut s = 0.0f32;
        let mut rr = 0.0f32;
        let mut kb0 = k0;
        for bi in 0..nb {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick (the frozen dispatch
            // opening, from the state as it would be stored).
            let mut th = turn_angle(turn0 + kb0 * rate) + ph;
            c = f32::cos(th);
            s = f32::sin(th);
            rr = r0 * (1.0f32 + dr);
            let mb = ((kb0 - mbase) * 4) as usize;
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
            let mut hk = 0.5f32 * dt / vc;
            if kb1 == kb0 {
                hk = 0.0f32;
            }
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;

            for k in kb0..kb1 {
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
                            let delta = (dz - dm - ec * sn + es * (1.0f32 - cs))
                                / (1.0f32 - ec * cs + es * sn);
                            dz -= delta;
                            iters += 1;
                            if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz))
                            {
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
                            // As `wh_polar` (EXP-049 encoding).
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
                if k + 1 == kb1 {
                    hk = 0.5f32 * dt / vc;
                }
                u += (ax * c + ay * s) * hk;
                w += (ay * c - ax * s) * hk;
            }
            // The frozen kernel's end-of-dispatch test, at every batch end.
            if !(dr == dr && u == u && w == w && ph == ph) {
                nonfinite = 1;
            }
            kb0 = kb1;
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        if comptime![draw] {
            out_pos[b] = rr * c;
            out_pos[b + 1] = rr * s;
            out_pos[b + 2] = 0.0;
            out_pos[b + 3] = 1.0;
            out_vel[b] = vc * (u * c - (1.0f32 + w) * s);
            out_vel[b + 1] = vc * (u * s + (1.0f32 + w) * c);
            out_vel[b + 2] = 0.0;
            out_vel[b + 3] = 0.0;
        }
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

/// `dst[j] = src[j]` for `j < len`, as raw words.
#[cube(launch)]
pub fn copy_words(src: &[u32], dst: &mut [u32], len: u32) {
    let j = ABSOLUTE_POS as u32;
    if j < len {
        dst[j as usize] = src[j as usize];
    }
}

#[cube]
fn mix_a(x: u32) -> u32 {
    let mut v = x;
    v ^= v >> 16u32;
    v *= 0x7feb352du32;
    v ^= v >> 15u32;
    v *= 0x846ca68bu32;
    v ^= v >> 16u32;
    v
}

#[cube]
fn mix_b(x: u32) -> u32 {
    let mut v = x;
    v ^= v >> 17u32;
    v *= 0xed5ad4bbu32;
    v ^= v >> 11u32;
    v *= 0xac4c1b51u32;
    v ^= v >> 15u32;
    v *= 0x31848babu32;
    v ^= v >> 14u32;
    v
}

/// Adds Σ mix_a(w_j ⊕ j·φ) and Σ mix_b(w_j + j·φ') over `j < len` into
/// `sums[0..2]` (wrapping). Both mixes are bijections, so any single changed
/// word changes both sums; the sums do not depend on scheduling order.
/// Each thread folds a grid-strided set of words before one atomic add.
#[cube(launch)]
pub fn checksum_words(data: &[u32], sums: &[Atomic<u32>], len: u32, stride: u32) {
    let mut j = ABSOLUTE_POS as u32;
    let mut a = 0u32;
    let mut bb = 0u32;
    while j < len {
        let x = data[j as usize];
        a += mix_a(x ^ (j * 0x9e3779b9u32));
        bb += mix_b(x + j * 0x85ebca6bu32);
        j += stride;
    }
    sums[0].fetch_add(a);
    sums[1].fetch_add(bb);
}
