//! Large rings: the same physics in 48 bytes per tracer, drawn into an image
//! (ADR-039, docs/SCALE-PUSH.md).
//!
//! A plain ring keeps 108 bytes per tracer and rewrites most of them in every
//! dispatch, and memory traffic is what limits its size. Here:
//!
//! - The ring is split into chunks of [`CHUNK`] tracers, because one dispatch
//!   takes at most 65,535 × 128.
//! - [`wh_polar_compact`] performs exactly the arithmetic of
//!   [`crate::wh::wh_polar`], once per recorded batch, with the batch
//!   boundaries of [`crate::replay_kernel::wh_polar_replay`]. State and closest
//!   approach must stay equal to the plain ring's bit for bit
//!   (`tests/compact.rs`). `wh_polar` itself is not touched.
//! - The eight diagnostic words are packed into one. The iteration sum, the
//!   number of failures after a tracer's first and the first warned step are
//!   not kept.
//! - There are no drawable outputs. A tracer adds light to an image of integer
//!   counters, in the pass that steps it when a view is waiting
//!   ([`Compact::want`]) or in a pass of its own ([`Compact::draw`]).
//!
//! Drawing never writes the simulation's state, so it cannot change a run.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand.
#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::context::Client;
use crate::ring::FUSE_MAX_STEPS;
use crate::wh::{
    CUBE, DIAG_U, GpuWhError, MAX_NEWTON, arg, closest2, polar_ephemeris, polar_init, read_f32,
    read_u32, turn_angle, upload_f32, upload_u32, wh_polar,
};
use cosmos_core::Vec3;
use cosmos_core::replay::CloseRule;
use cosmos_core::scenario::Scenario;
use cosmos_core::state::{State, Tracers};
use cosmos_reference::moons::{MAX_MOONS, Moon, Moons, disc_scale};
use cosmos_reference::wh::{TwoBody, WhTracers};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Tracers in one chunk. One dispatch takes at most 8,388,480.
pub const CHUNK: usize = 8_000_000;
/// Device bytes per tracer: state 16, parameters 16, clock 8, closest
/// approach 4, flags 4.
pub const BYTES_PER_TRACER: usize = 48;
/// Device bytes per tracer in a snapshot: state, closest approach, flags.
pub const SNAPSHOT_BYTES_PER_TRACER: usize = 24;
/// Light units one tracer adds, spread over its four nearest pixels.
pub const UNITS: u32 = 16;
/// Threads per cube in the copy, fill and totals kernels.
const WORD_CUBE: u32 = 256;
/// Most words one copy or fill dispatch covers.
const MOST_WORDS: usize = 65_535 * WORD_CUBE as usize;
/// Floats in the camera buffer; see [`add_light`].
pub(crate) const CAM: usize = 64;
const _: () = assert!(CAM >= 26 + 4 * MAX_MOONS);
const _: () = assert!(MAX_NEWTON < 32, "the worst iteration count has 5 bits");
const _: () = assert!(CHUNK as u64 <= 65_535 * CUBE as u64);

/// Whether the segment from the eye to the point `d` away first meets the
/// sphere of radius `r` that has the eye at offset `o` from its centre.
#[cube]
fn hidden(dx: f32, dy: f32, dz: f32, ox: f32, oy: f32, oz: f32, r: f32) -> bool {
    let a = dx * dx + dy * dy + dz * dz;
    let b = ox * dx + oy * dy + oz * dz;
    let c = ox * ox + oy * oy + oz * oz - r * r;
    let disc = b * b - a * c;
    let mut inside = false;
    if disc > 0.0f32 {
        let t = (0.0f32 - b - f32::sqrt(disc)) / a;
        inside = t > 0.0f32 && t < 1.0f32;
    }
    inside
}

/// EXPERIMENT switches: 1 no bounds checks, 2 skip zero light, 4 write flags
/// and closest approach only when changed, 8 count light in bytes first.
pub static TUNE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn tune() -> u32 {
    TUNE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Add `add` to a word of four byte counters. A byte that overflows moves 256
/// to its pixel's full counter; the carry it leaves in the next byte is taken
/// back there. `corner` is the pixel of byte 0.
#[cube]
fn add_bytes(image: &[Atomic<u32>], word: u32, add: u32, corner: u32, row: u32) {
    if add > 0u32 {
        let old = image[word as usize].fetch_add(add);
        let carry = ((old & add) | ((old | add) & !(old + add))) & 2155905152u32;
        if carry > 0u32 {
            if carry & 128u32 > 0u32 {
                image[corner as usize].fetch_add(256u32);
                image[(corner + 1) as usize].fetch_add(4294967295u32);
            }
            if carry & 32768u32 > 0u32 {
                image[(corner + 1) as usize].fetch_add(256u32);
                image[(corner + row) as usize].fetch_add(4294967295u32);
            }
            if carry & 8388608u32 > 0u32 {
                image[(corner + row) as usize].fetch_add(256u32);
                image[(corner + row + 1) as usize].fetch_add(4294967295u32);
            }
            if carry & 2147483648u32 > 0u32 {
                image[(corner + row + 1) as usize].fetch_add(256u32);
            }
        }
    }
}

/// One tracer's four weights, into byte counters shared by 2 x 2 pixels.
/// `region` is the first word of those of its plane.
#[cube]
#[allow(clippy::too_many_arguments)]
fn splat_packed(
    image: &[Atomic<u32>],
    first: u32,
    row: u32,
    region: u32,
    ix: u32,
    iy: u32,
    l0: u32,
    l1: u32,
    l2: u32,
    l3: u32,
) {
    let ox = ix & 1u32;
    let oy = iy & 1u32;
    let half = row / 2u32;
    let word = region + (iy >> 1u32) * half + (ix >> 1u32);
    let corner = first - ox - oy * row;
    let mut top = l0 + (l1 << 8u32);
    let mut low = l2 + (l3 << 8u32);
    let mut top_right = 0u32;
    let mut low_right = 0u32;
    if ox > 0u32 {
        top = l0 << 8u32;
        low = l2 << 8u32;
        top_right = l1;
        low_right = l3;
    }
    if oy == 0u32 {
        add_bytes(image, word, top + (low << 16u32), corner, row);
        add_bytes(image, word + 1u32, top_right + (low_right << 16u32), corner + 2u32, row);
    } else {
        add_bytes(image, word, top << 16u32, corner, row);
        add_bytes(image, word + 1u32, top_right << 16u32, corner + 2u32, row);
        let below = corner + 2u32 * row;
        add_bytes(image, word + half, low, below, row);
        add_bytes(image, word + half + 1u32, low_right, below + 2u32, row);
    }
}

/// Add the byte counters to the full ones.
#[cube(launch)]
fn unpack_light(image: &mut [u32], plane: u32, row: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < 2u32 * plane {
        let mut at = i;
        let mut region = 2u32 * plane;
        if i >= plane {
            at = i - plane;
            region += plane / 4u32;
        }
        let y = at / row;
        let x = at - y * row;
        let word = image[(region + (y >> 1u32) * (row / 2u32) + (x >> 1u32)) as usize];
        let shift = ((y & 1u32) * 2u32 + (x & 1u32)) * 8u32;
        image[i as usize] += (word >> shift) & 255u32;
    }
}

/// Add one tracer at polar (`rr`, `th`) to the image, moved on along its own
/// angular rate by the display-only sub-step.
///
/// `cam`: 0–15 the column-major view-projection, 16–18 the eye, 19 the
/// planet's radius, 20 the sub-step, 21–22 the image size, 23 the colour mode,
/// 24 the colour gain, 25 the number of moons, and from 26 each moon's
/// position and radius.
///
/// The image has two planes of u32. By density: light of unmarked and of
/// marked tracers. By radial velocity: all light, and light times the
/// velocity's place on the colour scale, 0 to 32.
#[cube]
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_light(
    cam: &[f32],
    image: &[Atomic<u32>],
    rr: f32,
    th: f32,
    vc: f32,
    u: f32,
    w: f32,
    mark: u32,
    #[comptime] tune: u32,
) {
    let a = th + vc * (1.0f32 + w) / rr * cam[20];
    let x = rr * f32::cos(a);
    let y = rr * f32::sin(a);
    let wide = cam[21];
    let high = cam[22];
    let cw = cam[3] * x + cam[7] * y + cam[15];
    // Pixel coordinates measured from the first pixel's centre.
    let fx = ((cam[0] * x + cam[4] * y + cam[12]) / cw * 0.5f32 + 0.5f32) * wide - 0.5f32;
    let fy = (0.5f32 - (cam[1] * x + cam[5] * y + cam[13]) / cw * 0.5f32) * high - 0.5f32;
    // All false for the NaN state of a removed or lost tracer.
    let across = fx >= 0.0f32 && fx < wide - 1.0f32;
    let down = fy >= 0.0f32 && fy < high - 1.0f32;
    if cw > 0.0f32 && across && down {
        let dx = x - cam[16];
        let dy = y - cam[17];
        let dz = 0.0f32 - cam[18];
        let planet = hidden(dx, dy, dz, cam[16], cam[17], cam[18], cam[19]);
        let mut moon = false;
        let moons = cam[25] as u32;
        for j in 0..moons {
            let c = (26u32 + j * 4u32) as usize;
            let mx = cam[16] - cam[c];
            let my = cam[17] - cam[c + 1];
            let mz = cam[18] - cam[c + 2];
            if hidden(dx, dy, dz, mx, my, mz, cam[c + 3]) {
                moon = true;
            }
        }
        if !planet && !moon {
            let ix = f32::floor(fx);
            let iy = f32::floor(fy);
            let px = ((fx - ix) * 4.0f32 + 0.5f32) as u32;
            let py = ((fy - iy) * 4.0f32 + 0.5f32) as u32;
            let row = wide as u32;
            let plane = row * high as u32;
            let at = iy as u32 * row + ix as u32;
            let l0 = (4u32 - px) * (4u32 - py);
            let l1 = px * (4u32 - py);
            let l2 = (4u32 - px) * py;
            let l3 = px * py;
            let mut first = at;
            if cam[23] < 0.5f32 && mark > 0u32 {
                first = at + plane;
            }
            if comptime![tune & 8u32 > 0u32] {
                let mut region = 2u32 * plane;
                if first > at {
                    region += plane / 4u32;
                }
                splat_packed(image, first, row, region, ix as u32, iy as u32, l0, l1, l2, l3);
            } else if comptime![tune & 2u32 > 0u32] {
                if l0 > 0u32 {
                    image[first as usize].fetch_add(l0);
                }
                if l1 > 0u32 {
                    image[(first + 1) as usize].fetch_add(l1);
                }
                if l2 > 0u32 {
                    image[(first + row) as usize].fetch_add(l2);
                }
                if l3 > 0u32 {
                    image[(first + row + 1) as usize].fetch_add(l3);
                }
            } else {
                image[first as usize].fetch_add(l0);
                image[(first + 1) as usize].fetch_add(l1);
                image[(first + row) as usize].fetch_add(l2);
                image[(first + row + 1) as usize].fetch_add(l3);
            }
            if cam[23] > 0.5f32 {
                let speed = f32::sqrt(u * u + (1.0f32 + w) * (1.0f32 + w));
                let mut t = u / speed * cam[24];
                if t > 1.0f32 {
                    t = 1.0f32;
                }
                if t < -1.0f32 {
                    t = -1.0f32;
                }
                let q = ((t + 1.0f32) * 16.0f32 + 0.5f32) as u32;
                let second = at + plane;
                image[second as usize].fetch_add(l0 * q);
                image[(second + 1) as usize].fetch_add(l1 * q);
                image[(second + row) as usize].fetch_add(l2 * q);
                image[(second + row + 1) as usize].fetch_add(l3 * q);
            }
        }
    }
}

/// `wh_polar_replay` with packed diagnostics (`flags`), the close rule in the
/// same pass, and drawing into `image` instead of drawable outputs.
///
/// `flags`: bits 0–4 the worst iteration count, 5 failed, 6 non-finite, 7–8
/// marked or removed (1) or lost (2), 9–31 warned steps, saturating.
/// `rule`: 0 none, 1 [`CloseRule::Mark`], 2 [`CloseRule::Remove`], with the
/// limit `close`.
#[cube(launch, launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn wh_polar_compact(
    state: &mut [f32],
    params: &[u32],
    clock: &[u32],
    moon: &[f32],
    flags: &mut [u32],
    enc_min: &mut [f32],
    ends: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    dt: f32,
    enc_r2: f32,
    close: f32,
    nan: f32,
    #[comptime] rule: u32,
    #[comptime] draw: bool,
    #[comptime] tune: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let mut r0 = 0.0f32;
        let mut vc = 0.0f32;
        let mut h = 0.0f32;
        let mut turn0 = 0u32;
        let mut rate = 0u32;
        if comptime![tune & 16u32 > 0u32] {
            let cb = (i * 2) as usize;
            let bits = params[cb];
            turn0 = params[cb + 1];
            let t = bits - clock[0];
            let shift = clock[1];
            let row = (4u32 + (t >> shift) * 9u32) as usize;
            let f = t << (32u32 - shift);
            let f2 = u32::mul_hi(f, f);
            let half = clock[(PACK_TABLE as u32 + (i >> 1u32)) as usize];
            let fix = (half >> ((i & 1u32) * 16u32)) & 65535u32;
            rate = clock[row] - u32::mul_hi(clock[row + 1], f) + u32::mul_hi(clock[row + 2], f2)
                + (fix & 255u32) - 128u32;
            let hi = clock[row + 3] - u32::mul_hi(clock[row + 4], f)
                + u32::mul_hi(clock[row + 5], f2) + ((fix >> 8u32) & 15u32) - 8u32;
            let vi = clock[row + 6] - u32::mul_hi(clock[row + 7], f)
                + u32::mul_hi(clock[row + 8], f2) + (fix >> 12u32) - 8u32;
            r0 = f32::reinterpret(bits);
            h = f32::cast_from(hi) * f32::reinterpret(clock[2]);
            vc = f32::cast_from(vi) * f32::reinterpret(clock[3]);
        } else {
            r0 = f32::reinterpret(params[b]);
            vc = f32::reinterpret(params[b + 1]);
            h = f32::reinterpret(params[b + 2]);
            let cb = (i * 2) as usize;
            turn0 = clock[cb];
            rate = clock[cb + 1];
        }
        let packed = flags[i as usize];
        let mut it_max = packed & 31u32;
        let mut failed = (packed >> 5u32) & 1u32;
        let mut nonfinite = (packed >> 6u32) & 1u32;
        let mut mark = (packed >> 7u32) & 3u32;
        let mut enc_steps = packed >> 9u32;
        let before = enc_min[i as usize];
        let mut emin = before;

        let mut kb0 = k0;
        for bi in 0..nb {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick (the frozen dispatch
            // opening, from the state as it would be stored).
            let mut th = turn_angle(turn0 + kb0 * rate) + ph;
            let mut c = f32::cos(th);
            let mut s = f32::sin(th);
            let mut rr = r0 * (1.0f32 + dr);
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
                    failed = 1u32;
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
                    if c2 < enc_r2 && enc_steps < 8388607u32 {
                        enc_steps += 1u32;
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
        // The rule for close tracers, as `mark_close` and `remove_close` apply
        // it after a plain ring's dispatches.
        if comptime![rule > 0u32] {
            if mark == 0u32 && emin < close {
                mark = 1u32;
            }
            let mut gone = mark > 0u32;
            if comptime![rule == 1u32] {
                let finite = f32::abs(dr) < f32::MAX
                    && f32::abs(u) < f32::MAX
                    && f32::abs(w) < f32::MAX
                    && f32::abs(ph) < f32::MAX;
                gone = gone && !finite;
                if gone {
                    mark = 2u32;
                }
            }
            if gone {
                dr = nan;
                u = nan;
                w = nan;
                ph = nan;
                it_max = 0u32;
                failed = 0u32;
                nonfinite = 0u32;
                enc_steps = 0u32;
                emin = f32::MAX;
            }
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        let now =
            it_max + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (enc_steps << 9u32);
        if comptime![tune & 4u32 > 0u32] {
            if now != packed {
                flags[i as usize] = now;
            }
            if emin != before {
                enc_min[i as usize] = emin;
            }
        } else {
            flags[i as usize] = now;
            enc_min[i as usize] = emin;
        }
        if comptime![draw] {
            let th = turn_angle(turn0 + kb0 * rate) + ph;
            add_light(cam, image, r0 * (1.0f32 + dr), th, vc, u, w, mark, tune);
        }
    }
}

/// Draw without stepping: every tracer at step `k`.
#[cube(launch, launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn draw_compact(
    state: &[f32],
    params: &[f32],
    clock: &[u32],
    flags: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    k: u32,
    #[comptime] tune: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let c = (i * 2) as usize;
        let rr = params[b] * (1.0f32 + state[b]);
        let th = turn_angle(clock[c] + k * clock[c + 1]) + state[b + 3];
        let mark = (flags[i as usize] >> 7u32) & 3u32;
        let (vc, u, w) = (params[b + 1], state[b + 1], state[b + 2]);
        add_light(cam, image, rr, th, vc, u, w, mark, tune);
    }
}

/// `dst[from + j] = value` for `j < len`.
#[cube(launch)]
fn fill_words(dst: &mut [u32], from: u32, len: u32, value: u32) {
    let j = ABSOLUTE_POS as u32;
    if j < len {
        dst[(from + j) as usize] = value;
    }
}

/// `dst[from + j] = src[from + j]` for `j < len`, as raw words.
#[cube(launch)]
fn copy_part(src: &[u32], dst: &mut [u32], from: u32, len: u32) {
    let j = ABSOLUTE_POS as u32;
    if j < len {
        dst[(from + j) as usize] = src[(from + j) as usize];
    }
}

/// Add one chunk to the totals: failed, non-finite, met (any warned step),
/// marked or removed, lost, warned steps mod 2¹⁶ and above, worst iteration
/// count, and the smallest closest approach (f32 bits; positive floats order
/// like their bit patterns).
#[cube(launch)]
fn total_flags(flags: &[u32], emin: &[f32], out: &[Atomic<u32>], n: u32) {
    let sh = Shared::<[Atomic<u32>]>::new_slice(8usize);
    let lane = UNIT_POS;
    if lane < 7u32 {
        sh[lane as usize].store(0u32);
    }
    if lane == 7u32 {
        sh[7usize].store(4294967295u32);
    }
    sync_cube();
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let f = flags[i as usize];
        let mark = (f >> 7u32) & 3u32;
        let enc = f >> 9u32;
        sh[0usize].fetch_add((f >> 5u32) & 1u32);
        sh[1usize].fetch_add((f >> 6u32) & 1u32);
        if enc > 0u32 {
            sh[2usize].fetch_add(1u32);
        }
        if mark > 0u32 {
            sh[3usize].fetch_add(1u32);
        }
        if mark > 1u32 {
            sh[4usize].fetch_add(1u32);
        }
        // At most 256 × 2²³ in a group.
        sh[5usize].fetch_add(enc);
        sh[6usize].fetch_max(f & 31u32);
        sh[7usize].fetch_min(u32::reinterpret(emin[i as usize]));
    }
    sync_cube();
    if lane == 0u32 {
        for s in 0..5u32 {
            let v = sh[s as usize].load();
            out[s as usize].fetch_add(v);
        }
        let enc = sh[5usize].load();
        out[5usize].fetch_add(enc & 65535u32);
        out[6usize].fetch_add(enc >> 16u32);
        let worst = sh[6usize].load();
        out[7usize].fetch_max(worst);
        let near = sh[7usize].load();
        out[8usize].fetch_min(near);
    }
}

// ------------------------------------------------------------------ host

/// What to draw: a camera and an image size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Column-major view-projection of planet-centred world space.
    pub view_proj: [f32; 16],
    pub eye: [f32; 3],
    /// Radii of the spheres that hide tracers behind them. A moon's is for
    /// the ring's own moon at its usual mass ([`disc_radius`]).
    pub planet_radius: f32,
    pub moon_radius: f32,
    /// Display-only sub-step past the ring's time.
    pub tau: f64,
    pub size: (u32, u32),
    /// Colour by radial velocity instead of density.
    pub radial: bool,
    pub gain: f32,
}

/// The radius a moon of G·m `gm` is drawn with, if the ring's own moon is
/// drawn with `radius`. With [`cosmos_reference::moons::MOON_DISC`] it is the
/// radius it touches others at.
pub fn disc_radius(radius: f32, gm: f64) -> f32 {
    radius * disc_scale(gm) as f32
}

/// Words before the corrections in a packed clock buffer: 4 of header and 9
/// for each of 256 pieces.
pub const PACK_TABLE: usize = 4 + 256 * 9;

/// EXPERIMENT: parameters and clock in 10 bytes a tracer instead of 24.
fn pack(pa: &[f32], cl: &[u32]) -> Option<(Vec<u32>, Vec<u32>)> {
    let n = pa.len() / 4;
    let r0 = |i: usize| pa[i * 4];
    let (lo, hi) = (0..n).fold((f32::MAX, 0f32), |(a, b), i| (a.min(r0(i)), b.max(r0(i))));
    let base = lo.to_bits();
    let span = hi.to_bits() - base;
    let shift = (32 - span.leading_zeros()).max(9) - 8;
    // Every value is a power of the radius, taken from the first tracer.
    let p = &pa[..4];
    let (r, vc, h) = (p[0] as f64, p[1] as f64, p[2] as f64);
    let (kv, kh) = (vc * r.sqrt(), h * r * r.sqrt());
    let turns = 4294967296.0 / std::f64::consts::TAU;
    // Units: the spacing of f32 at the smallest value.
    let unit = |x: f64| 2f64.powi(x.log2().floor() as i32 - 23);
    let far = hi as f64;
    let (uh, uv) = (unit(kh / far / far.sqrt() * 0.999_999), unit(kv / far.sqrt() * 0.999_999));
    let mut t = vec![base, shift, (uh as f32).to_bits(), (uv as f32).to_bits()];
    let at = |x: f64| f32::from_bits(base) as f64 + 0.0 * x;
    let _ = at;
    let radius = |x: f64| {
        // The value of the (fractional) bit pattern base + x.
        let b = base as f64 + x;
        let (a, f) = (b.floor() as u32, b.fract());
        let (p, q) = (f32::from_bits(a) as f64, f32::from_bits(a + 1) as f64);
        p + (q - p) * f
    };
    for s in 0..256u32 {
        let w = (1u64 << shift) as f64;
        let x = [0.0, 0.5, 1.0].map(|f| radius((s as f64 + f) * w));
        let scaled: [(f64, f64); 3] = [(kh * turns, -1.5), (kh / uh, -1.5), (kv / uv, -0.5)];
        for (k, e) in scaled {
            let [a, m, b] = x.map(|r| k * r.powf(e));
            let c = (2.0 * (a + b) - 4.0 * m).max(0.0);
            t.extend([a, a - b + c, c].map(|v| v.round() as u32));
        }
    }
    assert_eq!(t.len(), PACK_TABLE);
    let mut two = Vec::with_capacity(n * 2);
    let mut fix = vec![0u32; n.div_ceil(2)];
    let hi32 = |a: u32, b: u32| ((a as u64 * b as u64) >> 32) as u32;
    let mut worst = [0i32; 3];
    for i in 0..n {
        let bits = r0(i).to_bits();
        two.extend([bits, cl[i * 2]]);
        let x = bits - base;
        let row = 4 + (x >> shift) as usize * 9;
        let f = x << (32 - shift);
        let f2 = hi32(f, f);
        let get = |k: usize| t[row + k].wrapping_sub(hi32(t[row + k + 1], f)).wrapping_add(hi32(t[row + k + 2], f2));
        let h = pa[i * 4 + 2] as f64 / uh;
        let v = pa[i * 4 + 1] as f64 / uv;
        if h.fract() != 0.0 || v.fract() != 0.0 {
            return None;
        }
        let off = [
            cl[i * 2 + 1].wrapping_sub(get(0)) as i32,
            (h as u32).wrapping_sub(get(3)) as i32,
            (v as u32).wrapping_sub(get(6)) as i32,
        ];
        for k in 0..3 {
            worst[k] = worst[k].max(off[k].abs());
        }
        if !(-128..128).contains(&off[0]) || !(-8..8).contains(&off[1]) || !(-8..8).contains(&off[2]) {
            println!("cannot pack {i}: {off:?}");
            return None;
        }
        let word = (off[0] + 128) as u32 | ((off[1] + 8) as u32) << 8 | ((off[2] + 8) as u32) << 12;
        fix[i / 2] |= word << (i % 2 * 16);
    }
    println!("packed, largest corrections {worst:?}");
    t.extend(fix);
    Some((two, t))
}

#[derive(Default)]
struct Image {
    /// The counters and how many there are.
    words: Option<(Handle, usize)>,
    /// A view to draw in the next stepping pass.
    wanted: Option<View>,
    /// What the counters show: the view, the ring's step and its edit count.
    drawn: Option<(View, u64, usize)>,
}

pub(crate) struct Chunk {
    pub n: usize,
    pub state: Handle,
    pub params: Handle,
    pub clock: Handle,
    pub packed: Option<(Handle, Handle)>,
    pub emin: Handle,
    pub flags: Handle,
}

impl Chunk {
    /// The buffers a step changes, with their word counts.
    fn changing(&self) -> [(&Handle, usize); 3] {
        [
            (&self.state, self.n * 4),
            (&self.emin, self.n),
            (&self.flags, self.n),
        ]
    }
}

/// Totals over a compact ring; see [`crate::ring::Summary`].
pub(crate) struct Totals {
    pub failed: u64,
    pub non_finite: u64,
    pub met: u64,
    pub marked: u64,
    pub lost: u64,
    pub encounter_steps: u64,
    pub newton_max: u32,
    pub closest: f32,
}

/// The CPU-side facts a pass needs.
pub(crate) struct Pass {
    pub two_body: TwoBody,
    pub dt: f64,
    /// The ring's present step.
    pub start: u64,
    pub encounter_radius: f64,
    pub rule: Option<CloseRule>,
    pub edits: usize,
    /// The moons at `start`, once there may be several.
    pub moons: Option<Moons>,
}

impl Pass {
    /// The moons at `tau` past step `step`. Several are known at `start` only.
    fn shown(&self, step: u64, tau: f64) -> Vec<Moon> {
        if let Some(m) = &self.moons {
            return m.ahead(tau);
        }
        let t = step as f64 * self.dt + tau;
        vec![Moon {
            id: 0,
            gm: self.two_body.gm_secondary,
            r: self.two_body.relative(t).expect("bound moon orbit"),
            v: Vec3::ZERO,
        }]
    }
}

/// Device state of a large ring.
pub(crate) struct Compact {
    pub chunks: Vec<Chunk>,
    image: Mutex<Image>,
    /// Stand-ins for the camera and image of a pass that does not draw.
    pub no_camera: Handle,
    pub no_image: Handle,
}

/// Bytes a new ring of `n` tracers uploads: state, parameters and clock.
pub fn expected_setup_bytes(n: u64) -> u64 {
    40 * n
}

/// Bytes uploaded to step `batches`: one ephemeris window over all of them
/// and one word per batch end. Cameras are not counted.
pub fn expected_upload_bytes(batches: &[u64]) -> u64 {
    match batches.iter().sum::<u64>() {
        0 => 0,
        steps => 16 * (steps + 1) + 4 * batches.iter().filter(|&&b| b > 0).count() as u64,
    }
}

/// (first batch end, batch count, steps) of one dispatch.
type Dispatch = (usize, usize, u64);

/// Fuse `batches` from step `start` into dispatches of at most
/// [`FUSE_MAX_STEPS`] steps (a longer batch gets its own): the dispatches, the
/// step each batch ends at, and the last of those.
pub(crate) fn plan(start: u64, batches: &[u64]) -> (Vec<Dispatch>, Vec<u32>, u64) {
    let mut plan: Vec<Dispatch> = Vec::new();
    let mut ends = Vec::with_capacity(batches.len());
    let mut end = start;
    for &b in batches.iter().filter(|&&b| b > 0) {
        end += b;
        match plan.last_mut() {
            Some((_, nb, s)) if *s + b <= FUSE_MAX_STEPS => {
                *nb += 1;
                *s += b;
            }
            _ => plan.push((ends.len(), 1, b)),
        }
        ends.push(end as u32);
    }
    (plan, ends, end)
}

pub(crate) fn groups(n: usize, cube: u32) -> CubeCount {
    CubeCount::Static((n as u32).div_ceil(cube), 1, 1)
}

impl Compact {
    /// Upload `sc` in chunks of `chunk` tracers. Returns the store and the
    /// bytes uploaded.
    pub fn new(
        client: &Client,
        sc: &Scenario,
        dt: f64,
        chunk: usize,
    ) -> Result<(Self, u64), GpuWhError> {
        assert!(chunk > 0 && chunk <= CHUNK);
        let t = &sc.state.tracers;
        let mut chunks = Vec::new();
        let mut at = 0;
        while at < t.len() {
            let to = (at + chunk).min(t.len());
            let part = State {
                step: sc.state.step,
                massive: sc.state.massive.clone(),
                tracers: Tracers {
                    id: t.id[at..to].to_vec(),
                    pos: t.pos[at..to].to_vec(),
                    vel: t.vel[at..to].to_vec(),
                },
            };
            let wh = WhTracers::new(&part, &sc.force, dt)
                .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
            drop(part);
            let (st, pa, cl) = polar_init(&wh, dt).map_err(|e| match e {
                GpuWhError::NotPlanar { tracer } => GpuWhError::NotPlanar {
                    tracer: tracer + at,
                },
                other => other,
            })?;
            drop(wh);
            let n = to - at;
            let packed = pack(&pa, &cl).map(|(a, b)| (upload_u32(client, &a), upload_u32(client, &b)));
            let c = Chunk {
                n,
                packed,
                state: upload_f32(client, &st),
                params: upload_f32(client, &pa),
                clock: upload_u32(client, &cl),
                emin: client.empty(n * 4),
                flags: client.empty(n * 4),
            };
            fill(client, &c.emin, 0, n, f32::MAX.to_bits());
            fill(client, &c.flags, 0, n, 0);
            // Staging copies of one chunk at a time.
            cubecl::future::block_on(client.sync())
                .map_err(|e| GpuWhError::Setup(format!("upload: {e:?}")))?;
            chunks.push(c);
            at = to;
        }
        let store = Self {
            chunks,
            image: Mutex::default(),
            no_camera: upload_f32(client, &[0.0f32; CAM]),
            no_image: client.empty(4),
        };
        Ok((store, expected_setup_bytes(t.len() as u64)))
    }

    /// A plain ring's own buffers seen as one chunk, with packed diagnostics,
    /// for the kernel of several moons.
    pub fn of_plain(client: &Client, chunk: Chunk) -> Self {
        Self {
            chunks: vec![chunk],
            image: Mutex::default(),
            no_camera: upload_f32(client, &[0.0f32; CAM]),
            no_image: client.empty(4),
        }
    }

    /// Step the recorded `batches`, fused into dispatches of at most
    /// [`FUSE_MAX_STEPS`] steps (a longer batch gets its own). If a view is
    /// waiting and `may_draw`, the last dispatch draws it. Returns the bytes
    /// uploaded and the dispatches issued.
    pub fn run(&self, client: &Client, p: &Pass, batches: &[u64], may_draw: bool) -> (u64, u64) {
        let (plan, ends, end) = plan(p.start, batches);
        if plan.is_empty() {
            return (0, 0);
        }
        let eph = polar_ephemeris(&p.two_body, p.start, end, p.dt);
        let bytes = (eph.len() + ends.len()) as u64 * 4;
        let moon = upload_f32(client, &eph);
        let ends_h = upload_u32(client, &ends);
        let view = if may_draw {
            self.image().wanted.take()
        } else {
            None
        };
        let canvas = view.map(|v| self.canvas(client, &v, &p.shown(end, v.tau)));
        let none = (self.no_camera.clone(), self.no_image.clone(), 1usize);
        let rule = match p.rule {
            None => 0u32,
            Some(CloseRule::Mark) => 1,
            Some(CloseRule::Remove) => 2,
        };
        let mut dispatches = 0;
        let tune = tune() & if view.is_some_and(|v| v.radial) { 23 } else { 31 };
        for c in &self.chunks {
            let packed = c.packed.as_ref().filter(|_| tune & 16 > 0);
            let (pa, npa, cl, ncl) = match packed {
                Some((a, b)) => (a, c.n * 2, b, PACK_TABLE + c.n.div_ceil(2)),
                None => (&c.params, c.n * 4, &c.clock, c.n * 2),
            };
            let tune = if packed.is_none() { tune & 15 } else { tune };
            let mut k0 = p.start;
            for (d, &(first, nb, steps)) in plan.iter().enumerate() {
                let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
                let (cam, image, words) = onto.unwrap_or(&none);
                if tune & 1 > 0 {
                    #[allow(unsafe_code)]
                    unsafe {
                wh_polar_compact::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    arg(pa, npa),
                    arg(cl, ncl),
                    arg(&moon, eph.len()),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&ends_h, ends.len()),
                    arg(cam, CAM),
                    arg(image, *words),
                    c.n as u32,
                    k0 as u32,
                    first as u32,
                    nb as u32,
                    p.start as u32,
                    p.dt as f32,
                    (p.encounter_radius * p.encounter_radius) as f32,
                    p.encounter_radius as f32,
                    f32::NAN,
                    rule,
                    onto.is_some(),
                    tune,
                );
                    }
                } else {
                wh_polar_compact::launch(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    arg(pa, npa),
                    arg(cl, ncl),
                    arg(&moon, eph.len()),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&ends_h, ends.len()),
                    arg(cam, CAM),
                    arg(image, *words),
                    c.n as u32,
                    k0 as u32,
                    first as u32,
                    nb as u32,
                    p.start as u32,
                    p.dt as f32,
                    (p.encounter_radius * p.encounter_radius) as f32,
                    p.encounter_radius as f32,
                    f32::NAN,
                    rule,
                    onto.is_some(),
                    tune,
                );
                }
                k0 += steps;
                dispatches += 1;
            }
        }
        if let Some(v) = view {
            self.unpack(client, &v);
            self.now_shows(v, end, p.edits);
        }
        (bytes, dispatches)
    }

    fn unpack(&self, client: &Client, v: &View) {
        if tune() & 8 == 0 || v.radial {
            return;
        }
        let (h, words) = self.image().words.clone().expect("image");
        let plane = v.size.0 as usize * v.size.1 as usize;
        unpack_light::launch(
            client,
            groups(2 * plane, WORD_CUBE),
            CubeDim::new_1d(WORD_CUBE),
            arg(&h, words),
            plane as u32,
            v.size.0,
        );
    }

    /// The view waiting to be drawn, if any.
    pub fn take_wanted(&self) -> Option<View> {
        self.image().wanted.take()
    }

    /// The image shows `v` at step `step` after `edits` edits.
    pub fn now_shows(&self, v: View, step: u64, edits: usize) {
        self.image().drawn = Some((v, step, edits));
    }

    /// A cleared image for `v` and its camera, with the moons that hide
    /// tracers: (camera, image, image words).
    pub fn canvas(&self, client: &Client, v: &View, moons: &[Moon]) -> (Handle, Handle, usize) {
        let plane = v.size.0 as usize * v.size.1 as usize;
        let words = plane * 2 + plane / 2;
        let mut im = self.image();
        if im.words.as_ref().is_none_or(|(_, w)| *w != words) {
            im.words = Some((client.empty(words * 4), words));
        }
        let (h, _) = im.words.clone().expect("image");
        fill(client, &h, 0, words, 0);
        let mut cam = v.view_proj.to_vec();
        cam.extend_from_slice(&v.eye);
        cam.extend_from_slice(&[
            v.planet_radius,
            v.tau as f32,
            v.size.0 as f32,
            v.size.1 as f32,
            v.radial as u32 as f32,
            v.gain,
            moons.len() as f32,
        ]);
        for m in moons {
            let radius = disc_radius(v.moon_radius, m.gm);
            cam.extend_from_slice(&[m.r.x as f32, m.r.y as f32, m.r.z as f32, radius]);
        }
        cam.resize(CAM, 0.0);
        (upload_f32(client, &cam), h, words)
    }

    fn image(&self) -> MutexGuard<'_, Image> {
        self.image.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Draw `v` in the next stepping pass that ends a frame.
    pub fn want(&self, v: View) {
        self.image().wanted = Some(v);
    }

    /// The image of `v` at the present step, drawn now unless a stepping pass
    /// already did.
    pub fn draw(&self, client: &Client, p: &Pass, v: View) -> Handle {
        let key = Some((v, p.start, p.edits));
        self.image().wanted = None;
        if self.image().drawn != key {
            let (cam, image, words) = self.canvas(client, &v, &p.shown(p.start, v.tau));
            let tune = tune() & if v.radial { 23 } else { 31 };
            for c in &self.chunks {
                if tune & 1 > 0 {
                    #[allow(unsafe_code)]
                    unsafe {
                draw_compact::launch_unchecked(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    arg(&c.params, c.n * 4),
                    arg(&c.clock, c.n * 2),
                    arg(&c.flags, c.n),
                    arg(&cam, CAM),
                    arg(&image, words),
                    c.n as u32,
                    p.start as u32,
                    tune,
                );
                    }
                } else {
                draw_compact::launch(
                    client,
                    groups(c.n, CUBE),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    arg(&c.params, c.n * 4),
                    arg(&c.clock, c.n * 2),
                    arg(&c.flags, c.n),
                    arg(&cam, CAM),
                    arg(&image, words),
                    c.n as u32,
                    p.start as u32,
                    tune,
                );
                }
            }
            self.unpack(client, &v);
            self.image().drawn = key;
        }
        let im = self.image();
        im.words.as_ref().expect("drawn").0.clone()
    }

    pub fn reset_closest(&self, client: &Client, moon: [f32; 2], step: u64, limit: f32) {
        for c in &self.chunks {
            crate::ring::reset_closest::launch(
                client,
                groups(c.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(&c.state, c.n * 4),
                arg(&c.params, c.n * 4),
                arg(&c.clock, c.n * 2),
                arg(&c.emin, c.n),
                c.n as u32,
                step as u32,
                moon[0],
                moon[1],
                limit,
            );
        }
    }

    /// See `RingSim::prepare_move`: compiles, writes nothing.
    pub fn prepare_move(&self, client: &Client) {
        let c = &self.chunks[0];
        crate::ring::reset_closest::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&c.state, c.n * 4),
            arg(&c.params, c.n * 4),
            arg(&c.clock, c.n * 2),
            arg(&c.emin, c.n),
            0,
            0,
            0.0,
            0.0,
            0.0,
        );
    }

    pub fn totals(&self, client: &Client) -> Totals {
        let mut start = [0u32; 9];
        start[8] = u32::MAX;
        let out = upload_u32(client, &start);
        for c in &self.chunks {
            total_flags::launch(
                client,
                groups(c.n, WORD_CUBE),
                CubeDim::new_1d(WORD_CUBE),
                arg(&c.flags, c.n),
                arg(&c.emin, c.n),
                arg(&out, 9),
                c.n as u32,
            );
        }
        let r = read_u32(client, &out, 9);
        Totals {
            failed: r[0] as u64,
            non_finite: r[1] as u64,
            met: r[2] as u64,
            marked: r[3] as u64,
            lost: r[4] as u64,
            encounter_steps: r[5] as u64 + ((r[6] as u64) << 16),
            newton_max: r[7],
            closest: f32::from_bits(r[8]),
        }
    }

    pub fn chunk_count(&self) -> u64 {
        self.chunks.len() as u64
    }

    /// Per chunk: the state and parameter buffers and the tracer count.
    pub fn parts(&self) -> impl Iterator<Item = (&Handle, &Handle, usize)> {
        self.chunks.iter().map(|c| (&c.state, &c.params, c.n))
    }

    /// Everything a step changes, chunk by chunk, with word counts.
    pub fn changing(&self) -> Vec<(Handle, usize)> {
        let all = self.chunks.iter().flat_map(Chunk::changing);
        all.map(|(h, words)| (h.clone(), words)).collect()
    }

    /// The counters last drawn, and how many there are.
    pub fn last_image(&self) -> Option<(Handle, usize)> {
        self.image().words.clone()
    }

    /// The state was replaced: the image no longer shows it.
    pub fn forget_image(&self) {
        self.image().drawn = None;
    }

    pub fn read_state(&self, client: &Client) -> Vec<[f32; 4]> {
        self.read_vec4(client, |c| &c.state)
    }

    pub fn read_params(&self, client: &Client) -> Vec<[f32; 4]> {
        self.read_vec4(client, |c| &c.params)
    }

    fn read_vec4(&self, client: &Client, h: impl Fn(&Chunk) -> &Handle) -> Vec<[f32; 4]> {
        let mut out = Vec::with_capacity(self.chunks.iter().map(|c| c.n).sum());
        for c in &self.chunks {
            out.extend_from_slice(read_f32(client, h(c), c.n * 4).as_chunks::<4>().0);
        }
        out
    }

    pub fn read_enc_min(&self, client: &Client) -> Vec<f32> {
        let read = |c: &Chunk| read_f32(client, &c.emin, c.n);
        self.chunks.iter().flat_map(read).collect()
    }

    /// The diagnostics as `wh_polar` lays them out, [`DIAG_U`] words each.
    /// Words that are not kept read as 0 (iteration sum, polynomial fallbacks)
    /// or `u32::MAX` (first warned step), and failures as 0 or 1.
    pub fn read_diag(&self, client: &Client) -> Vec<u32> {
        let mut out = Vec::new();
        for c in &self.chunks {
            for f in read_u32(client, &c.flags, c.n) {
                let bit = |b: u32| (f >> b) & 1;
                let mark = (f >> 7) & 3;
                out.extend_from_slice(&[0, f & 31, bit(5), f >> 9, u32::MAX, bit(6), 0, mark]);
            }
        }
        out
    }

    /// The drawable outputs a plain ring would hold at the present step, made
    /// by a zero-step `wh_polar` pass over copies (validation only).
    pub fn read_outputs(&self, client: &Client, p: &Pass) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let (mut pos, mut vel) = (Vec::new(), Vec::new());
        let eph = polar_ephemeris(&p.two_body, p.start, p.start, p.dt);
        let moon = upload_f32(client, &eph);
        for c in &self.chunks {
            let state = client.empty(c.n * 16);
            copy(client, &c.state, &state, c.n * 4);
            let (diag, emin) = (client.empty(c.n * DIAG_U * 4), client.empty(c.n * 4));
            let (op, ov) = (client.empty(c.n * 16), client.empty(c.n * 16));
            wh_polar::launch(
                client,
                groups(c.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(&state, c.n * 4),
                arg(&c.params, c.n * 4),
                arg(&c.clock, c.n * 2),
                arg(&moon, eph.len()),
                arg(&diag, c.n * DIAG_U),
                arg(&emin, c.n),
                arg(&op, c.n * 4),
                arg(&ov, c.n * 4),
                c.n as u32,
                p.start as u32,
                p.start as u32,
                p.start as u32,
                p.dt as f32,
                0.0f32,
                f32::NAN,
            );
            let at = pos.len();
            pos.extend_from_slice(read_f32(client, &op, c.n * 4).as_chunks::<4>().0);
            vel.extend_from_slice(read_f32(client, &ov, c.n * 4).as_chunks::<4>().0);
            if p.rule.is_none() {
                continue;
            }
            // What the plain ring's close pass writes.
            let flags = read_u32(client, &c.flags, c.n);
            for (i, f) in flags.iter().enumerate() {
                let i = at + i;
                if !pos[i][0].is_finite() {
                    pos[i] = [crate::ring::PARKED_X, 0.0, 0.0, 1.0];
                    vel[i] = [0.0, 1.0, 0.0, 0.0];
                } else if (f >> 7) & 3 > 0 {
                    vel[i][3] = 1.0;
                }
            }
        }
        (pos, vel)
    }
}

/// Copy `words` words in as many dispatches as they need.
pub(crate) fn copy(client: &Client, src: &Handle, dst: &Handle, words: usize) {
    for from in (0..words).step_by(MOST_WORDS) {
        let now = (words - from).min(MOST_WORDS);
        copy_part::launch(
            client,
            groups(now, WORD_CUBE),
            CubeDim::new_1d(WORD_CUBE),
            arg(src, words),
            arg(dst, words),
            from as u32,
            now as u32,
        );
    }
}

/// Write `value` into the `len` words of `dst` from word `from`.
pub(crate) fn fill(client: &Client, dst: &Handle, from: usize, len: usize, value: u32) {
    for at in (from..from + len).step_by(MOST_WORDS) {
        let now = (from + len - at).min(MOST_WORDS);
        fill_words::launch(
            client,
            groups(now, WORD_CUBE),
            CubeDim::new_1d(WORD_CUBE),
            arg(dst, from + len),
            at as u32,
            now as u32,
            value,
        );
    }
}
