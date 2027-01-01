//! Large rings: the same physics in 34 bytes per tracer, drawn into an image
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
//! - What stays the same of each orbit is packed ([`crate::packing`]), and the
//!   diagnostics and the closest approach are written only when they change.
//! - There are no drawable outputs. A tracer adds light to an image of integer
//!   counters, in the pass that steps it when a view is waiting
//!   ([`Compact::want`]) or in a pass of its own ([`Compact::draw`]).
//!
//! Drawing never writes the simulation's state, so it cannot change a run.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand.
#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::context::Client;
use crate::light::{FOUR, Pairs, WAY};
use crate::packing::{self, Orbit, orbit_at};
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
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Tracers in one chunk. One dispatch takes at most 8,388,480.
pub const CHUNK: usize = 8_000_000;
/// Device bytes per tracer: state 16, orbit 10, closest approach 4, flags 4.
pub const BYTES_PER_TRACER: usize = 24 + packing::BYTES_PER_TRACER;
/// Device bytes per tracer in a snapshot: state, closest approach, flags.
pub const SNAPSHOT_BYTES_PER_TRACER: usize = 24;
/// Light units one tracer adds, spread over its four nearest pixels.
pub const UNITS: u32 = 16;
/// Threads per cube in the copy, fill and totals kernels.
const WORD_CUBE: u32 = 256;
/// Most words one copy or fill dispatch covers.
const MOST_WORDS: usize = 65_535 * WORD_CUBE as usize;
/// A ring of at least this many tracers is drawn with two writes per tracer
/// when it is not stepped ([`crate::light`]). With fewer, the work per pixel
/// costs more than that saves. The image is the same; tests lower it.
pub static TWO_WRITES_FROM: AtomicUsize = AtomicUsize::new(10_000_000);
/// Floats in the camera buffer; see [`spot`].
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

/// Where a tracer is in the image: its first pixel, and how far it is into the
/// next ones, in quarters.
#[derive(CubeType, Clone, Copy)]
pub(crate) struct Spot {
    /// In view, and not behind the planet or a moon.
    pub seen: bool,
    pub x: u32,
    pub y: u32,
    pub px: u32,
    pub py: u32,
}

/// The place in the image of a tracer at polar (`rr`, `th`), moved on along its
/// own angular rate by the display-only sub-step.
///
/// `cam`: 0–15 the column-major view-projection, 16–18 the eye, 19 the
/// planet's radius, 20 the sub-step, 21–22 the image size, 23 the colour mode,
/// 24 the colour gain, 25 the number of moons, and from 26 each moon's
/// position and radius.
#[cube]
pub(crate) fn spot(cam: &[f32], rr: f32, th: f32, vc: f32, w: f32) -> Spot {
    let mut seen = false;
    let mut at_x = 0u32;
    let mut at_y = 0u32;
    let mut px = 0u32;
    let mut py = 0u32;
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
            px = ((fx - ix) * 4.0f32 + 0.5f32) as u32;
            py = ((fy - iy) * 4.0f32 + 0.5f32) as u32;
            at_x = ix as u32;
            at_y = iy as u32;
            seen = true;
        }
    }
    Spot {
        seen,
        x: at_x,
        y: at_y,
        px,
        py,
    }
}

/// Add one tracer to the image; see [`spot`].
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
) {
    let Spot { seen, x, y, px, py } = spot(cam, rr, th, vc, w);
    if seen {
        let row = cam[21] as u32;
        let plane = row * cam[22] as u32;
        let at = y * row + x;
        let l0 = (4u32 - px) * (4u32 - py);
        let l1 = px * (4u32 - py);
        let l2 = (4u32 - px) * py;
        let l3 = px * py;
        let mut first = at;
        if cam[23] < 0.5f32 && mark > 0u32 {
            first = at + plane;
        }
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

/// `wh_polar_replay` with packed diagnostics (`flags`), the close rule in the
/// same pass, and drawing into `image` instead of drawable outputs.
///
/// `flags`: bits 0–4 the worst iteration count, 5 failed, 6 non-finite, 7–8
/// marked or removed (1) or lost (2), 9–31 warned steps, saturating.
/// `rule`: 0 none, 1 [`CloseRule::Mark`], 2 [`CloseRule::Remove`], with the
/// limit `close`.
///
/// Runs without CubeCL's bounds checks: they took a quarter of a step's time.
/// The solver's loop is left with `break`, because the driver unrolls it
/// otherwise and then rounds some sums differently.
#[cube(launch_unchecked)]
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
    #[comptime] orbits: bool,
    #[comptime] draw: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let Orbit {
            r0,
            vc,
            h,
            turn0,
            rate,
        } = orbit_at(params, clock, i, orbits);
        let packed = flags[i as usize];
        let mut it_max = packed & 31u32;
        let mut failed = (packed >> 5u32) & 1u32;
        let mut nonfinite = (packed >> 6u32) & 1u32;
        let mut mark = (packed >> 7u32) & 3u32;
        let mut enc_steps = packed >> 9u32;
        let near = enc_min[i as usize];
        let mut emin = near;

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
                        let sn = f32::sin(h + dz);
                        let cs = f32::cos(h + dz);
                        let delta =
                            (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                        dz -= delta;
                        iters += 1;
                        if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                            conv = true;
                        }
                        if conv {
                            break;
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
        // Most stay as they are, and memory is what a large ring waits for.
        let now =
            it_max + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (enc_steps << 9u32);
        if now != packed {
            flags[i as usize] = now;
        }
        if emin != near {
            enc_min[i as usize] = emin;
        }
        if comptime![draw] {
            let th = turn_angle(turn0 + kb0 * rate) + ph;
            add_light(cam, image, r0 * (1.0f32 + dr), th, vc, u, w, mark);
        }
    }
}

/// Draw without stepping: every tracer at step `k`, unless `asked` and `way`
/// says that [`crate::light`] has done it.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn draw_compact(
    state: &[f32],
    params: &[u32],
    clock: &[u32],
    flags: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    way: &[u32],
    n: u32,
    k: u32,
    #[comptime] orbits: bool,
    #[comptime] asked: bool,
) {
    let i = ABSOLUTE_POS as u32;
    let mut go = i < n;
    if comptime![asked] {
        go = go && way[FOUR] == 1u32;
    }
    if go {
        let b = (i * 4) as usize;
        let o = orbit_at(params, clock, i, orbits);
        let rr = o.r0 * (1.0f32 + state[b]);
        let th = turn_angle(o.turn0 + k * o.rate) + state[b + 3];
        let mark = (flags[i as usize] >> 7u32) & 3u32;
        let (u, w) = (state[b + 1], state[b + 2]);
        add_light(cam, image, rr, th, o.vc, u, w, mark);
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

#[derive(Default)]
struct Image {
    /// The counters and how many there are.
    words: Option<(Handle, usize)>,
    /// A view to draw in the next stepping pass.
    wanted: Option<View>,
    /// What the counters show: the view, the ring's step and its edit count.
    drawn: Option<(View, u64, usize)>,
    /// What drawing with two writes needs besides.
    pairs: Option<Pairs>,
}

pub(crate) struct Chunk {
    pub n: usize,
    pub state: Handle,
    /// The orbits: as [`crate::packing`] has them if `packed`, otherwise as
    /// `wh_polar`'s parameters and clock.
    pub params: Handle,
    pub clock: Handle,
    pub packed: bool,
    pub emin: Handle,
    pub flags: Handle,
}

impl Chunk {
    /// Room for `n` tracers with packed orbits. No warnings, and nothing met.
    pub fn empty(client: &Client, n: usize) -> Self {
        let (params, clock) = packing::words(n);
        let c = Self {
            n,
            state: client.empty(n * 16),
            params: client.empty(params * 4),
            clock: client.empty(clock * 4),
            packed: true,
            emin: client.empty(n * 4),
            flags: client.empty(n * 4),
        };
        c.clear(client);
        c
    }

    fn clear(&self, client: &Client) {
        fill(client, &self.emin, 0, self.n, f32::MAX.to_bits());
        fill(client, &self.flags, 0, self.n, 0);
    }

    /// Words of `params` and `clock`.
    fn orbit_words(&self) -> (usize, usize) {
        match self.packed {
            true => packing::words(self.n),
            false => (self.n * 4, self.n * 2),
        }
    }

    /// The two orbit buffers for a kernel that takes them either way.
    pub fn orbits(&self) -> (BufferArg, BufferArg) {
        let (params, clock) = self.orbit_words();
        (arg(&self.params, params), arg(&self.clock, clock))
    }

    /// The orbits as `wh_polar` keeps them, for the kernels that are not run
    /// every frame. `room` is reused from chunk to chunk.
    pub fn plain_orbits(
        &self,
        client: &Client,
        room: &mut Option<(Handle, Handle)>,
    ) -> (Handle, Handle) {
        if !self.packed {
            return (self.params.clone(), self.clock.clone());
        }
        packing::unpacked(client, &self.params, &self.clock, self.n, room)
    }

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
    /// Tracer-steps queued since the last submission: [`Self::queued`].
    work: AtomicU64,
    /// The most that ever were in one (validation only).
    pub most_work: AtomicU64,
    /// Whether two writes pay, for one that stands for a ring of another size.
    pub two: Option<bool>,
    /// Stand-ins for the camera and image of a pass that does not draw.
    pub no_camera: Handle,
    pub no_image: Handle,
}

/// Bytes uploaded to step `batches`: one ephemeris window over all of them
/// and one word per batch end. Cameras are not counted.
pub fn expected_upload_bytes(batches: &[u64]) -> u64 {
    match batches.iter().sum::<u64>() {
        0 => 0,
        steps => 16 * (steps + 1) + 4 * batches.iter().filter(|&&b| b > 0).count() as u64,
    }
}

/// Tracer-steps to fuse into one dispatch and to queue before the GPU gets
/// them. Windows resets a graphics driver when one submission takes two
/// seconds, and a batch of 2,000 steps for 50M tracers took longer (2.4 s, all
/// its chunks in one submission). This is about 25 ms on that card.
pub(crate) const MOST_WORK: u64 = 1_000_000_000;

/// (first batch end, batch count, steps) of one dispatch.
pub(crate) type Dispatch = (usize, usize, u64);

/// Fuse `batches` of `n` tracers from step `start` into dispatches of at most
/// [`FUSE_MAX_STEPS`] steps and [`MOST_WORK`] (a longer batch gets its own):
/// the dispatches, the step each batch ends at, and the last of those.
pub(crate) fn plan(n: usize, start: u64, batches: &[u64]) -> (Vec<Dispatch>, Vec<u32>, u64) {
    plan_for(n, start, batches, 1)
}

/// [`plan`] for a kernel whose steps take up to `cost` times as long.
pub(crate) fn plan_for(
    n: usize,
    start: u64,
    batches: &[u64],
    cost: u64,
) -> (Vec<Dispatch>, Vec<u32>, u64) {
    let most = (MOST_WORK / (n.max(1) as u64 * cost)).min(FUSE_MAX_STEPS);
    fuse(start, batches, most)
}

/// Fuse `batches` from step `start` into dispatches of at most `most` steps, as
/// [`plan`] does.
pub(crate) fn fuse(start: u64, batches: &[u64], most: u64) -> (Vec<Dispatch>, Vec<u32>, u64) {
    let mut plan: Vec<Dispatch> = Vec::new();
    let mut ends = Vec::with_capacity(batches.len());
    let mut end = start;
    for &b in batches.iter().filter(|&&b| b > 0) {
        end += b;
        match plan.last_mut() {
            Some((_, nb, s)) if *s + b <= most => {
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
    /// Bytes that making this ring uploads: states and orbits.
    pub fn expected_setup_bytes(&self) -> u64 {
        let words = |c: &Chunk| {
            let (params, clock) = c.orbit_words();
            c.n * 4 + params + clock
        };
        self.chunks.iter().map(words).sum::<usize>() as u64 * 4
    }

    /// Upload `sc` in chunks of `chunk` tracers.
    pub fn new(client: &Client, sc: &Scenario, dt: f64, chunk: usize) -> Result<Self, GpuWhError> {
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
            let (params, clock, packed) = match packing::pack(&pa, &cl) {
                Some((p, c)) => (upload_u32(client, &p), upload_u32(client, &c), true),
                None => (upload_f32(client, &pa), upload_u32(client, &cl), false),
            };
            let c = Chunk {
                n,
                state: upload_f32(client, &st),
                params,
                clock,
                packed,
                emin: client.empty(n * 4),
                flags: client.empty(n * 4),
            };
            c.clear(client);
            // Staging copies of one chunk at a time.
            cubecl::future::block_on(client.sync())
                .map_err(|e| GpuWhError::Setup(format!("upload: {e:?}")))?;
            chunks.push(c);
            at = to;
        }
        Ok(Self::of(client, chunks))
    }

    /// A plain ring's own buffers seen as one chunk, with packed diagnostics,
    /// for the kernel of several moons.
    pub fn of_plain(client: &Client, chunk: Chunk) -> Self {
        Self::of(client, vec![chunk])
    }

    /// A ring from its chunks.
    pub fn of(client: &Client, chunks: Vec<Chunk>) -> Self {
        Self {
            chunks,
            image: Mutex::default(),
            work: AtomicU64::new(0),
            most_work: AtomicU64::new(0),
            two: None,
            no_camera: upload_f32(client, &[0.0f32; CAM]),
            no_image: client.empty(4),
        }
    }

    /// Step the recorded `batches`, fused into dispatches of at most
    /// [`FUSE_MAX_STEPS`] steps (a longer batch gets its own). If a view is
    /// waiting and `may_draw`, the last dispatch draws it. Returns the bytes
    /// uploaded and the dispatches issued.
    pub fn run(&self, client: &Client, p: &Pass, batches: &[u64], may_draw: bool) -> (u64, u64) {
        let (plan, ends, end) = plan(self.chunks[0].n, p.start, batches);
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
        for c in &self.chunks {
            let mut k0 = p.start;
            for (d, &(first, nb, steps)) in plan.iter().enumerate() {
                let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
                let (cam, image, words) = onto.unwrap_or(&none);
                let (params, clock) = c.orbits();
                // SAFETY: every buffer holds `n` tracers, `ends` the batch ends
                // and `moon` a row for each step to the last of them, and the
                // kernel stays below those. `add_light` stays inside the image
                // that the camera gives the size of. Every loop ends.
                #[allow(unsafe_code)]
                unsafe {
                    wh_polar_compact::launch_unchecked(
                        client,
                        groups(c.n, CUBE),
                        CubeDim::new_1d(CUBE),
                        arg(&c.state, c.n * 4),
                        params,
                        clock,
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
                        c.packed,
                        onto.is_some(),
                    );
                }
                self.queued(client, c.n as u64 * steps);
                k0 += steps;
                dispatches += 1;
            }
        }
        if let Some(v) = view {
            self.now_shows(v, end, p.edits);
        }
        (bytes, dispatches)
    }

    /// Count `work` tracer-steps just queued, and submit once there are
    /// [`MOST_WORK`]. An ordinary frame stays below that.
    pub fn queued(&self, client: &Client, work: u64) {
        let work = work + self.work.fetch_add(work, Relaxed);
        self.most_work.fetch_max(work, Relaxed);
        if work >= MOST_WORK {
            self.work.store(0, Relaxed);
            // A failure shows at the next read, as it would without this.
            let _ = client.flush();
        }
    }

    /// Count `work` tracer-steps that come next, for a kernel of which a submission
    /// should hold no more than `most`: what waits is submitted first if both
    /// together are over that.
    pub fn make_way(&self, client: &Client, work: u64, most: u64) {
        let waits = self.work.load(Relaxed);
        let full = waits > 0 && waits + work > most;
        let now = if full { work } else { waits + work };
        self.work.store(now, Relaxed);
        self.most_work.fetch_max(now, Relaxed);
        if full {
            // As in [`Self::queued`].
            let _ = client.flush();
        }
    }

    /// The view waiting to be drawn, if any.
    pub fn take_wanted(&self) -> Option<View> {
        self.image().wanted.take()
    }

    /// Whether the image shows `v` at step `step` after `edits` edits.
    pub fn shows(&self, v: &View, step: u64, edits: usize) -> bool {
        self.image().drawn == Some((*v, step, edits))
    }

    /// The image shows `v` at step `step` after `edits` edits.
    pub fn now_shows(&self, v: View, step: u64, edits: usize) {
        self.image().drawn = Some((v, step, edits));
    }

    /// A cleared image for `v` and its camera, with the moons that hide
    /// tracers: (camera, image, image words).
    pub fn canvas(&self, client: &Client, v: &View, moons: &[Moon]) -> (Handle, Handle, usize) {
        let plane = v.size.0 as usize * v.size.1 as usize;
        let words = plane * 2;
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

    fn tracers(&self) -> usize {
        self.chunks.iter().map(|c| c.n).sum()
    }

    /// Whether the ring is large enough for two writes per tracer to be faster.
    pub fn two_pay(&self) -> bool {
        let usual = || self.tracers() >= TWO_WRITES_FROM.load(Relaxed);
        self.two.unwrap_or_else(usual)
    }

    /// Whether to draw `v` with two writes per tracer: if that is worth it and
    /// possible. Two writes leave out the colours of velocities, and the light
    /// must add up in 32 bits.
    fn in_two(&self, v: &View) -> bool {
        let fit = self.tracers() < (u32::MAX / UNITS) as usize;
        !v.radial && self.two_pay() && fit
    }

    /// What drawing `v` with two writes per tracer needs, if it is drawn so.
    pub fn pairs(&self, client: &Client, v: &View) -> Option<Pairs> {
        let two = self.in_two(v);
        two.then(|| Pairs::sized(&mut self.image().pairs, client, v.size))
    }

    /// The image of `v` at the present step, drawn now unless a stepping pass
    /// already did.
    pub fn draw(&self, client: &Client, p: &Pass, v: View) -> Handle {
        self.draw_with(client, p, v, self.in_two(&v))
    }

    /// [`Compact::draw`], with `two` writes per tracer or four.
    pub fn draw_with(&self, client: &Client, p: &Pass, v: View, two: bool) -> Handle {
        let key = Some((v, p.start, p.edits));
        self.image().wanted = None;
        if self.image().drawn != key {
            let (cam, image, words) = self.canvas(client, &v, &p.shown(p.start, v.tau));
            let pairs = two.then(|| Pairs::sized(&mut self.image().pairs, client, v.size));
            if let Some(two) = &pairs {
                two.draw(client, &self.chunks, &cam, &image, p.start as u32);
            }
            for c in &self.chunks {
                let (params, clock) = c.orbits();
                // SAFETY: as in [`Compact::run`].
                #[allow(unsafe_code)]
                unsafe {
                    draw_compact::launch_unchecked(
                        client,
                        groups(c.n, CUBE),
                        CubeDim::new_1d(CUBE),
                        arg(&c.state, c.n * 4),
                        params,
                        clock,
                        arg(&c.flags, c.n),
                        arg(&cam, CAM),
                        arg(&image, words),
                        match &pairs {
                            Some(p) => arg(&p.way, WAY),
                            None => arg(&self.no_image, 1),
                        },
                        c.n as u32,
                        p.start as u32,
                        c.packed,
                        pairs.is_some(),
                    );
                }
            }
            self.image().drawn = key;
        }
        let im = self.image();
        im.words.as_ref().expect("drawn").0.clone()
    }

    pub fn reset_closest(&self, client: &Client, moon: [f32; 2], step: u64, limit: f32) {
        let mut room = None;
        for c in &self.chunks {
            let (params, clock) = c.plain_orbits(client, &mut room);
            crate::ring::reset_closest::launch(
                client,
                groups(c.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(&c.state, c.n * 4),
                arg(&params, c.n * 4),
                arg(&clock, c.n * 2),
                arg(&c.emin, c.n),
                c.n as u32,
                step as u32,
                moon[0],
                moon[1],
                limit,
            );
        }
    }

    /// Compile what this ring runs until its moon is touched. Launched over no tracers:
    /// nothing is written.
    pub(crate) fn prepare_untouched(&self, client: &Client) {
        let c = &self.chunks[0];
        let word = || client.empty(CAM * 4);
        let (moon, ends, cam, image) = (word(), word(), word(), word());
        for draw in [false, true] {
            let (params, clock) = c.orbits();
            // SAFETY: no tracer, so nothing is read or written.
            #[allow(unsafe_code)]
            unsafe {
                wh_polar_compact::launch_unchecked(
                    client,
                    CubeCount::Static(1, 1, 1),
                    CubeDim::new_1d(CUBE),
                    arg(&c.state, c.n * 4),
                    params,
                    clock,
                    arg(&moon, CAM),
                    arg(&c.flags, c.n),
                    arg(&c.emin, c.n),
                    arg(&ends, 1),
                    arg(&cam, CAM),
                    arg(&image, 1),
                    0,
                    0,
                    0,
                    0,
                    0,
                    0.0,
                    0.0,
                    0.0,
                    f32::NAN,
                    0,
                    c.packed,
                    draw,
                );
            }
        }
        crate::between::prepare(client, c, 1, false, false, self.two_pay());
    }

    /// See `RingSim::prepare_move`: compiles, writes nothing.
    pub fn prepare_move(&self, client: &Client) {
        let c = &self.chunks[0];
        let (params, clock) = c.plain_orbits(client, &mut None);
        crate::ring::reset_closest::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&c.state, c.n * 4),
            arg(&params, c.n * 4),
            arg(&clock, c.n * 2),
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

    /// Do `each` for every chunk's state, plain parameters and tracer count.
    pub fn for_parts(&self, client: &Client, mut each: impl FnMut(&Handle, &Handle, usize)) {
        let mut room = None;
        for c in &self.chunks {
            each(&c.state, &c.plain_orbits(client, &mut room).0, c.n);
        }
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

    /// Give up the image and what is drawn with it. The next one makes them again.
    pub fn drop_image(&self) {
        *self.image() = Image::default();
    }

    pub fn read_state(&self, client: &Client) -> Vec<[f32; 4]> {
        let mut out = Vec::with_capacity(self.chunks.iter().map(|c| c.n).sum());
        for c in &self.chunks {
            out.extend_from_slice(read_f32(client, &c.state, c.n * 4).as_chunks::<4>().0);
        }
        out
    }

    /// Every word of every buffer, as it lies on the device.
    pub fn read_device(&self, client: &Client) -> Vec<Vec<u32>> {
        let all = self.chunks.iter().flat_map(|c| {
            let (params, clock) = c.orbit_words();
            let orbits = [(&c.params, params), (&c.clock, clock)];
            c.changing().into_iter().chain(orbits)
        });
        all.map(|(h, words)| read_u32(client, h, words)).collect()
    }

    pub fn read_params(&self, client: &Client) -> Vec<[f32; 4]> {
        let mut out = Vec::new();
        self.for_parts(client, |_, params, n| {
            out.extend_from_slice(read_f32(client, params, n * 4).as_chunks::<4>().0);
        });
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
        let mut room = None;
        for c in &self.chunks {
            let (params, clock) = c.plain_orbits(client, &mut room);
            let state = client.empty(c.n * 16);
            copy(client, &c.state, &state, c.n * 4);
            let (diag, emin) = (client.empty(c.n * DIAG_U * 4), client.empty(c.n * 4));
            let (op, ov) = (client.empty(c.n * 16), client.empty(c.n * 16));
            wh_polar::launch(
                client,
                groups(c.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(&state, c.n * 4),
                arg(&params, c.n * 4),
                arg(&clock, c.n * 2),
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
