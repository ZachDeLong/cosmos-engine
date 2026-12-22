//! Exploration (Tier 2, not a qualified benchmark): how many massless tracers
//! one GPU can step and draw. See `research/notes/scale-ceiling.md`.
//!
//! The ring is held in chunks that each fit one dispatch, stepped by the
//! frozen `wh_polar` kernel, unchanged. All chunks share one pair of drawable
//! output buffers: each chunk is stepped, then splatted into the image, before
//! the next chunk overwrites them. Sprites through the viewer's own renderer
//! are timed for comparison. `step_compact` is a prototype: `wh_polar`'s
//! arithmetic with packed counters, drawing in the same pass; `--same` checks
//! it against `wh_polar` bit for bit.
//!
//! ```text
//! cargo run --release -p cosmos-viewer --example scale_ceiling -- \
//!     --tracers 50000000 [--chunk 8000000] [--same] [--sprites] [--png out.png]
//! ```

// `step_compact` keeps `wh_polar`'s source form, as `cosmos_gpu::wh` does.
#![allow(clippy::eq_op, clippy::manual_clamp, clippy::collapsible_if)]

#[allow(dead_code)]
#[path = "../src/camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../src/render.rs"]
mod render;

use camera::{Camera, Pose};
use cosmos_core::scenario::{RING_MOON_A, ring_fixture};
use cosmos_gpu::GpuContext;
use cosmos_gpu::render::SharedAllocation;
use cosmos_gpu::ring_session::hill_radius;
use cosmos_gpu::wh::{CUBE, DIAG_U, polar_ephemeris, polar_init, wh_polar};
use cosmos_reference::wh::{TwoBody, WhTracers};
use cubecl::prelude::*;
use cubecl::server::Handle;
use glam::{Mat4, Vec3};
use std::time::Instant;

const W: u32 = 1920;
const H: u32 = 1080;
const PLANET_R: f32 = 0.26;
/// Image light one tracer adds at 1M tracers with the viewer's default
/// sprites (0.018 × 1.25² px² × the Gaussian's integral over the quad).
const LIGHT_AT_1M: f32 = 0.0304;

/// Add each drawable tracer to the image counters. `cam` is the column-major
/// view-projection, then eye (x, y, z), planet radius, then the display
/// sub-step. `bilinear` spreads 16 units over the four nearest pixels;
/// otherwise one unit goes to one pixel. `marks` keeps a second plane for
/// marked tracers.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn splat(
    pos: &[f32],
    vel: &[f32],
    cam: &[f32],
    grid: &[Atomic<u32>],
    n: u32,
    w: u32,
    h: u32,
    #[comptime] bilinear: bool,
    #[comptime] marks: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let px = pos[b];
        let py = pos[b + 1];
        let om = (px * vel[b + 1] - py * vel[b]) / (px * px + py * py);
        let a = om * cam[20];
        let (s, c) = (f32::sin(a), f32::cos(a));
        let x = c * px - s * py;
        let y = s * px + c * py;
        let cw = cam[3] * x + cam[7] * y + cam[15];
        let sx = ((cam[0] * x + cam[4] * y + cam[12]) / cw * 0.5f32 + 0.5f32) * w as f32;
        let sy = (0.5f32 - (cam[1] * x + cam[5] * y + cam[13]) / cw * 0.5f32) * h as f32;
        // Hidden if the planet's sphere lies between the eye and the tracer.
        let dx = x - cam[16];
        let dy = y - cam[17];
        let dz = -cam[18];
        let qa = dx * dx + dy * dy + dz * dz;
        let qb = cam[16] * dx + cam[17] * dy + cam[18] * dz;
        let qc = cam[16] * cam[16] + cam[17] * cam[17] + cam[18] * cam[18] - cam[19] * cam[19];
        let disc = qb * qb - qa * qc;
        let mut seen = cw > 0.0f32;
        if disc > 0.0f32 {
            let t = (-qb - f32::sqrt(disc)) / qa;
            if t > 0.0f32 && t < 1.0f32 {
                seen = false;
            }
        }
        if seen && sx >= 1.0f32 && sy >= 1.0f32 && sx < w as f32 - 1.0f32 && sy < h as f32 - 1.0f32
        {
            let mut plane = 0u32;
            if marks && vel[b + 3] > 0.5f32 {
                plane = w * h;
            }
            if bilinear {
                let fx = sx - 0.5f32;
                let fy = sy - 0.5f32;
                let ix = f32::floor(fx);
                let iy = f32::floor(fy);
                let u = ((fx - ix) * 4.0f32 + 0.5f32) as u32;
                let v = ((fy - iy) * 4.0f32 + 0.5f32) as u32;
                let g = plane + iy as u32 * w + ix as u32;
                grid[g as usize].fetch_add((4u32 - u) * (4u32 - v));
                grid[(g + 1) as usize].fetch_add(u * (4u32 - v));
                grid[(g + w) as usize].fetch_add((4u32 - u) * v);
                grid[(g + w + 1) as usize].fetch_add(u * v);
            } else {
                let g = plane + sy as u32 * w + sx as u32;
                grid[g as usize].fetch_add(1u32);
            }
        }
    }
}

// ------------------------------------------------------- compact prototype

const MAX_NEWTON: u32 = 16;
const TURN24: f32 = std::f32::consts::TAU / 16_777_216.0;
const PI32: f32 = std::f32::consts::PI;

#[cube]
fn turn_angle(base: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    f32::cast_from(shifted) * TURN24 - PI32
}

#[cube]
fn closest2(ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> f32 {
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

/// Project one tracer at polar (`rr`, `th`), moved on by the display sub-step
/// at angular rate `om`, and add 16 units over its four nearest pixels.
/// `cam[21]` and `cam[22]` are the image width and height.
#[cube]
fn add_light(cam: &[f32], grid: &[Atomic<u32>], rr: f32, th: f32, om: f32, marked: u32) {
    let a = th + om * cam[20];
    let x = rr * f32::cos(a);
    let y = rr * f32::sin(a);
    let wf = cam[21];
    let hf = cam[22];
    let cw = cam[3] * x + cam[7] * y + cam[15];
    let sx = ((cam[0] * x + cam[4] * y + cam[12]) / cw * 0.5f32 + 0.5f32) * wf;
    let sy = (0.5f32 - (cam[1] * x + cam[5] * y + cam[13]) / cw * 0.5f32) * hf;
    // Hidden if the planet's sphere lies between the eye and the tracer.
    let dx = x - cam[16];
    let dy = y - cam[17];
    let dz = -cam[18];
    let qa = dx * dx + dy * dy + dz * dz;
    let qb = cam[16] * dx + cam[17] * dy + cam[18] * dz;
    let qc = cam[16] * cam[16] + cam[17] * cam[17] + cam[18] * cam[18] - cam[19] * cam[19];
    let disc = qb * qb - qa * qc;
    let mut seen = cw > 0.0f32;
    if disc > 0.0f32 {
        let t = (-qb - f32::sqrt(disc)) / qa;
        if t > 0.0f32 && t < 1.0f32 {
            seen = false;
        }
    }
    if seen && sx >= 1.0f32 && sy >= 1.0f32 && sx < wf - 1.0f32 && sy < hf - 1.0f32 {
        let ww = wf as u32;
        let mut plane = 0u32;
        if marked > 0u32 {
            plane = ww * hf as u32;
        }
        let fx = sx - 0.5f32;
        let fy = sy - 0.5f32;
        let ix = f32::floor(fx);
        let iy = f32::floor(fy);
        let u = ((fx - ix) * 4.0f32 + 0.5f32) as u32;
        let v = ((fy - iy) * 4.0f32 + 0.5f32) as u32;
        let g = plane + iy as u32 * ww + ix as u32;
        grid[g as usize].fetch_add((4u32 - u) * (4u32 - v));
        grid[(g + 1) as usize].fetch_add(u * (4u32 - v));
        grid[(g + ww) as usize].fetch_add((4u32 - u) * v);
        grid[(g + ww + 1) as usize].fetch_add(u * v);
    }
}

/// Draw without stepping, straight from the stepping state.
#[cube(launch)]
fn draw_compact(
    state: &[f32],
    params: &[f32],
    clock: &[u32],
    flags: &[u32],
    cam: &[f32],
    grid: &[Atomic<u32>],
    n: u32,
    k: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let cb = (i * 2) as usize;
        let rr = params[b] * (1.0f32 + state[b]);
        let th = turn_angle(clock[cb] + k * clock[cb + 1]) + state[b + 3];
        let om = params[b + 1] * (1.0f32 + state[b + 2]) / rr;
        add_light(cam, grid, rr, th, om, (flags[i as usize] >> 7u32) & 1u32);
    }
}

/// `wh_polar` with its arithmetic unchanged, packed diagnostics and no
/// drawable outputs. Optionally draws in the same pass.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn step_compact(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    moon: &[f32],
    flags: &mut [u32],
    enc_min: &mut [f32],
    cam: &[f32],
    grid: &[Atomic<u32>],
    n: u32,
    k0: u32,
    k1: u32,
    mbase: u32,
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
        // Packed: worst iteration count (5 bits), failed, non-finite, marked,
        // then warned steps, saturating.
        let packed = flags[i as usize];
        let mut it_max = packed & 31u32;
        let mut failed = (packed >> 5u32) & 1u32;
        let mut nonfinite = (packed >> 6u32) & 1u32;
        let marked = (packed >> 7u32) & 1u32;
        let mut enc_steps = packed >> 8u32;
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
        let mut hk = 0.5f32 * dt / vc;
        // A dispatch with no steps only refreshes the drawable outputs: an
        // unmatched half kick would corrupt the state.
        if k1 == k0 {
            hk = 0.0f32;
        }
        u += (ax * c + ay * s) * hk;
        w += (ay * c - ax * s) * hk;

        for k in k0..k1 {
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
                if c2 < enc_r2 {
                    if enc_steps < 16777215u32 {
                        enc_steps += 1;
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
            if k + 1 == k1 {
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
        flags[i as usize] = it_max
            + (failed << 5u32)
            + (nonfinite << 6u32)
            + (marked << 7u32)
            + (enc_steps << 8u32);
        enc_min[i as usize] = emin;
        if draw {
            add_light(cam, grid, rr, th, vc * (1.0f32 + w) / rr, marked);
        }
    }
}

#[cube(launch)]
fn clear(grid: &mut [u32], len: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < len {
        grid[i as usize] = 0u32;
    }
}

// Same scoped exception as `cosmos_gpu::wh::arg`: CubeCL has no safe way to
// bind a handle.
#[allow(unsafe_code)]
fn arg(h: &Handle, len: usize) -> BufferArg {
    // SAFETY: every handle here holds at least `len` elements of its kernel's
    // element type, and the kernels index below it.
    unsafe { BufferArg::from_raw_parts(h.clone(), len) }
}

struct Chunk {
    n: usize,
    state: Handle,
    params: Handle,
    clock: Handle,
    diag: Handle,
    emin: Handle,
    flags: Handle,
}

struct Ring {
    chunks: Vec<Chunk>,
    out_pos: Handle,
    out_vel: Handle,
    two_body: TwoBody,
    dt: f64,
    step: u64,
    enc_r2: f32,
}

impl Ring {
    fn new(ctx: &GpuContext, n: usize, chunk: usize) -> Self {
        let c = &ctx.client;
        let (mut chunks, mut two_body, mut dt) = (Vec::new(), None, 0.0);
        let mut left = n;
        while left > 0 {
            let m = left.min(chunk);
            // A different seed per chunk. A real build needs one stream.
            let sc = ring_fixture(m, 1 + chunks.len() as u64, true);
            dt = sc.period / 16.0;
            let wh = WhTracers::new(&sc.state, &sc.force, dt).expect("tracers");
            drop(sc);
            two_body = wh.perturber;
            let (st, pa, cl) = polar_init(&wh, dt).expect("planar");
            drop(wh);
            let mut diag = vec![0u32; m * DIAG_U];
            for d in diag.chunks_mut(DIAG_U) {
                d[4] = u32::MAX;
            }
            chunks.push(Chunk {
                n: m,
                state: c.create_from_slice(f32::as_bytes(&st)),
                params: c.create_from_slice(f32::as_bytes(&pa)),
                clock: c.create_from_slice(u32::as_bytes(&cl)),
                diag: c.create_from_slice(u32::as_bytes(&diag)),
                emin: c.create_from_slice(f32::as_bytes(&vec![f32::MAX; m])),
                flags: c.create_from_slice(u32::as_bytes(&vec![0u32; m])),
            });
            sync(ctx);
            left -= m;
        }
        let two_body = two_body.expect("moon");
        let r = 3.0 * hill_radius(two_body.gm_secondary, RING_MOON_A);
        let big = chunk.min(n);
        Self {
            chunks,
            out_pos: c.empty(big * 16),
            out_vel: c.empty(big * 16),
            two_body,
            dt,
            step: 0,
            enc_r2: (r * r) as f32,
        }
    }

    /// Advance every chunk by `steps`, calling `then` after each while its
    /// drawable outputs are in the shared buffers.
    fn advance(&mut self, ctx: &GpuContext, steps: u64, mut then: impl FnMut(&Self, usize)) {
        let (k0, k1) = (self.step, self.step + steps);
        let eph = polar_ephemeris(&self.two_body, k0, k1, self.dt);
        let moon = ctx.client.create_from_slice(f32::as_bytes(&eph));
        for ch in &self.chunks {
            let n = ch.n;
            wh_polar::launch(
                &ctx.client,
                CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
                CubeDim::new_1d(CUBE),
                arg(&ch.state, n * 4),
                arg(&ch.params, n * 4),
                arg(&ch.clock, n * 2),
                arg(&moon, eph.len()),
                arg(&ch.diag, n * DIAG_U),
                arg(&ch.emin, n),
                arg(&self.out_pos, n * 4),
                arg(&self.out_vel, n * 4),
                n as u32,
                k0 as u32,
                k1 as u32,
                k0 as u32,
                self.dt as f32,
                self.enc_r2,
                f32::NAN,
            );
            then(self, n);
        }
        self.step = k1;
    }

    /// The same steps with `step_compact`, optionally drawing in the pass.
    fn advance_compact(&mut self, ctx: &GpuContext, steps: u64, cv: &Canvas, draw: bool) {
        let (k0, k1) = (self.step, self.step + steps);
        let eph = polar_ephemeris(&self.two_body, k0, k1, self.dt);
        let moon = ctx.client.create_from_slice(f32::as_bytes(&eph));
        for ch in &self.chunks {
            let n = ch.n;
            step_compact::launch(
                &ctx.client,
                CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
                CubeDim::new_1d(CUBE),
                arg(&ch.state, n * 4),
                arg(&ch.params, n * 4),
                arg(&ch.clock, n * 2),
                arg(&moon, eph.len()),
                arg(&ch.flags, n),
                arg(&ch.emin, n),
                arg(&cv.cam, 24),
                arg(&cv.grid, (W * H * 2) as usize),
                n as u32,
                k0 as u32,
                k1 as u32,
                k0 as u32,
                self.dt as f32,
                self.enc_r2,
                f32::NAN,
                draw,
            );
        }
        self.step = k1;
    }

    fn draw_compact(&self, ctx: &GpuContext, cv: &Canvas) {
        for ch in &self.chunks {
            let n = ch.n;
            draw_compact::launch(
                &ctx.client,
                CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
                CubeDim::new_1d(CUBE),
                arg(&ch.state, n * 4),
                arg(&ch.params, n * 4),
                arg(&ch.clock, n * 2),
                arg(&ch.flags, n),
                arg(&cv.cam, 24),
                arg(&cv.grid, (W * H * 2) as usize),
                n as u32,
                self.step as u32,
            );
        }
    }

    /// Bits of every chunk's state and encounter minimum.
    fn bits(&self, ctx: &GpuContext) -> Vec<Vec<u8>> {
        let read = |h: &Handle| ctx.client.read_one(h.clone()).expect("read").to_vec();
        self.chunks
            .iter()
            .flat_map(|c| [read(&c.state), read(&c.emin)])
            .collect()
    }
}

#[derive(Clone, Copy)]
struct Splat {
    bilinear: bool,
    marks: bool,
}

struct Canvas {
    grid: Handle,
    cam: Handle,
}

impl Canvas {
    fn new(ctx: &GpuContext, pose: Pose) -> Self {
        let c = &ctx.client;
        let mut data = view(pose).0.to_cols_array().to_vec();
        let eye = eye_of(pose);
        data.extend_from_slice(&[eye.x, eye.y, eye.z, PLANET_R, 0.01, W as f32, H as f32, 0.0]);
        Self {
            grid: c.empty((W * H * 2 * 4) as usize),
            cam: c.create_from_slice(f32::as_bytes(&data)),
        }
    }

    fn clear(&self, ctx: &GpuContext) {
        let len = W * H * 2;
        clear::launch(
            &ctx.client,
            CubeCount::Static(len.div_ceil(256), 1, 1),
            CubeDim::new_1d(256),
            arg(&self.grid, len as usize),
            len,
        );
    }

    fn add(&self, ctx: &GpuContext, ring: &Ring, n: usize, s: Splat) {
        splat::launch(
            &ctx.client,
            CubeCount::Static((n as u32).div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&ring.out_pos, n * 4),
            arg(&ring.out_vel, n * 4),
            arg(&self.cam, 24),
            arg(&self.grid, (W * H * 2) as usize),
            n as u32,
            W,
            H,
            s.bilinear,
            s.marks,
        );
    }
}

fn camera(pose: Pose) -> Camera {
    let mut c = Camera::new();
    c.goal = pose;
    c.now = pose;
    c
}

fn view(pose: Pose) -> (Mat4, Vec3, Vec3) {
    camera(pose).matrices(W as f32 / H as f32)
}

fn eye_of(p: Pose) -> Vec3 {
    let (sy, cy) = p.yaw.sin_cos();
    let (sp, cp) = p.pitch.sin_cos();
    p.target + Vec3::new(cp * cy, cp * sy, sp) * p.distance
}

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

/// (median, 95th percentile, maximum) of wall milliseconds, sorted copy.
fn stats(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.95), v[v.len() - 1])
}

/// Wall time of `f` followed by a full GPU sync, `reps` times after 3 to warm up.
fn timed(ctx: &GpuContext, reps: usize, mut f: impl FnMut()) -> (f64, f64, f64) {
    let mut v = Vec::new();
    for k in 0..reps + 3 {
        sync(ctx);
        let t = Instant::now();
        f();
        sync(ctx);
        if k >= 3 {
            v.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    stats(v)
}

fn show(label: &str, (p50, p95, max): (f64, f64, f64)) {
    println!("  {label:<44} p50 {p50:8.2}  p95 {p95:8.2}  max {max:8.2} ms");
}

fn write_png(path: &str, grid: &[u32], unit: f32, n: usize) {
    let light = LIGHT_AT_1M * 1e6 / n as f32 / unit * 1.3;
    let srgb = |x: f32| {
        let y = if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (y.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
    for &g in &grid[..(W * H) as usize] {
        let e = g as f32 * light;
        for tint in [0.86f32, 0.89, 1.0] {
            rgba.push(srgb(1.0 - (-(e * tint + 0.005)).exp()));
        }
        rgba.push(255);
    }
    let file = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W, H);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("png header");
    w.write_image_data(&rgba).expect("png data");
}

/// Time the viewer's own sprite pass over every tracer, from one merged
/// buffer pair.
fn sprites(ctx: &GpuContext, ring: &mut Ring, n: usize, pose: Pose) {
    let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
    let make = || {
        ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("merged"),
            size: n as u64 * 16,
            usage,
            mapped_at_creation: false,
        })
    };
    let (pos, vel) = (make(), make());
    let mut at = 0u64;
    ring.advance(ctx, 0, |r, m| {
        let bytes = m as u64 * 16;
        let mut e = ctx.device.create_command_encoder(&Default::default());
        for (src, dst) in [(&r.out_pos, &pos), (&r.out_vel, &vel)] {
            let a = SharedAllocation::of_handle(ctx, src);
            e.copy_buffer_to_buffer(a.buffer(), a.offset(), dst, at, bytes);
        }
        ctx.queue.submit([e.finish()]);
        at += bytes;
    });
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = ctx.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: W,
            height: H,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let tv = target.create_view(&Default::default());
    let mut r = render::Renderer::new(&ctx.device, &ctx.queue, format);
    r.set_discs(
        &ctx.queue,
        &[
            ([0.0; 3], PLANET_R, [0.5, 0.46, 0.41]),
            ([1.0, 0.0, 0.0], 0.022, [0.78; 3]),
        ],
    );
    r.set_orbit(&ctx.queue, &[[1.0, 0.0, 0.0]]);
    let (view_proj, right, up) = view(pose);
    let frame = render::FrameUniform {
        view_proj,
        right,
        up,
        viewport: [W as f32, H as f32],
        sprite_px: 1.25,
        tau: 0.01,
        intensity: 0.018 * 1e6 / n as f32,
        color_mode: 0.0,
        color_gain: 1.0,
        exposure: 1.3,
        line: [0.0; 4],
        light: 0.0,
        eye: eye_of(pose),
        planet_radius: PLANET_R,
        theme: render::Theme::Grey,
    };
    let t = timed(ctx, 15, || {
        let mut e = ctx.device.create_command_encoder(&Default::default());
        let bind = |b| wgpu::BufferBinding {
            buffer: b,
            offset: 0,
            size: None,
        };
        r.encode(
            &ctx.device,
            &ctx.queue,
            &mut e,
            &tv,
            (W, H),
            &frame,
            render::RingSource::Sprites([bind(&pos), bind(&vel)], n as u32),
            false,
        );
        ctx.queue.submit([e.finish()]);
        r.after_submit();
        ctx.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
    });
    show("sprites (current renderer)", t);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .map(|i| args[i + 1].clone())
    };
    let n: usize = get("--tracers").map_or(10_000_000, |v| v.parse().expect("--tracers N"));
    let chunk: usize = get("--chunk").map_or(8_000_000, |v| v.parse().expect("--chunk N"));
    let ctx = GpuContext::new().expect("gpu");
    let l = ctx.device.limits();
    println!("{}", ctx.adapter_summary());
    println!(
        "limits: {} groups per dimension, storage binding {} MiB, buffer {} MiB",
        l.max_compute_workgroups_per_dimension,
        l.max_storage_buffer_binding_size >> 20,
        l.max_buffer_size >> 20
    );
    let t = Instant::now();
    let mut ring = Ring::new(&ctx, n, chunk);
    println!(
        "{n} tracers in {} chunks, built in {:.1} s",
        ring.chunks.len(),
        t.elapsed().as_secs_f64()
    );

    println!("physics (all chunks):");
    for steps in [0u64, 1, 2, 4, 16] {
        let t = timed(&ctx, 15, || ring.advance(&ctx, steps, |_, _| {}));
        show(&format!("{steps} steps"), t);
    }

    let far = Pose {
        distance: 12.0,
        ..Pose::HOME
    };
    let near = Pose {
        target: Vec3::new(0.7, 0.0, 0.0),
        distance: 0.5,
        ..Pose::HOME
    };
    println!("refresh outputs and splat (0 steps):");
    for (name, pose) in [("home", Pose::HOME), ("far", far), ("near", near)] {
        let cv = Canvas::new(&ctx, pose);
        for (kind, s) in [
            ("nearest", (false, false)),
            ("nearest+marks", (false, true)),
            ("bilinear+marks", (true, true)),
        ] {
            let s = Splat {
                bilinear: s.0,
                marks: s.1,
            };
            let t = timed(&ctx, 15, || {
                cv.clear(&ctx);
                ring.advance(&ctx, 0, |r, m| cv.add(&ctx, r, m, s));
            });
            show(&format!("{name}, {kind}"), t);
        }
    }

    println!("whole frame, home, bilinear+marks, 200 frames:");
    let cv = Canvas::new(&ctx, Pose::HOME);
    let s = Splat {
        bilinear: true,
        marks: true,
    };
    for steps in [1u64, 2, 4] {
        let t = timed(&ctx, 200, || {
            cv.clear(&ctx);
            ring.advance(&ctx, steps, |r, m| cv.add(&ctx, r, m, s));
        });
        show(&format!("{steps} steps + splat"), t);
    }
    if let Some(path) = get("--png") {
        let bytes = ctx.client.read_one(cv.grid.clone()).expect("read grid");
        let grid = u32::from_bytes(&bytes);
        let total: u64 = grid.iter().map(|&g| g as u64).sum();
        println!(
            "  image: {:.2}M tracers on screen, busiest pixel {}",
            total as f64 / 16e6,
            grid.iter().max().unwrap() / 16
        );
        write_png(&path, grid, 16.0, n);
    }
    println!("compact prototype, home:");
    let t = timed(&ctx, 50, || {
        cv.clear(&ctx);
        ring.draw_compact(&ctx, &cv);
    });
    show("draw only", t);
    for steps in [1u64, 4, 16] {
        let t = timed(&ctx, 50, || ring.advance_compact(&ctx, steps, &cv, false));
        show(&format!("{steps} steps"), t);
        let t = timed(&ctx, 200, || {
            cv.clear(&ctx);
            ring.advance_compact(&ctx, steps, &cv, true);
        });
        show(&format!("{steps} steps + draw"), t);
    }
    if args.iter().any(|a| a == "--same") {
        // The same tracers drawn both ways. The two compute positions in a
        // different order, so a few land in the neighbouring sixteenth.
        let image = |compact: bool, ring: &mut Ring| -> Vec<u32> {
            cv.clear(&ctx);
            if compact {
                ring.draw_compact(&ctx, &cv);
            } else {
                ring.advance(&ctx, 0, |r, m| cv.add(&ctx, r, m, s));
            }
            let bytes = ctx.client.read_one(cv.grid.clone()).expect("read grid");
            u32::from_bytes(&bytes).to_vec()
        };
        let (a, b) = (image(false, &mut ring), image(true, &mut ring));
        let sum = |g: &[u32]| g.iter().map(|&x| x as u64).sum::<u64>();
        let moved: u64 = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
        println!(
            "  light drawn {} and {}, {:.4}% placed differently",
            sum(&a),
            sum(&b),
            moved as f64 / 2.0 / sum(&a) as f64 * 100.0
        );
        // Same start, same irregular batches, both kernels.
        let run = |compact: bool| {
            let mut r = Ring::new(&ctx, n, chunk);
            for steps in [1u64, 7, 40, 3, 200, 149] {
                if compact {
                    r.advance_compact(&ctx, steps, &cv, true);
                } else {
                    r.advance(&ctx, steps, |_, _| {});
                }
            }
            r.bits(&ctx)
        };
        println!(
            "  400 steps bitwise equal to wh_polar: {}",
            run(true) == run(false)
        );
    }
    if args.iter().any(|a| a == "--sprites") {
        sprites(&ctx, &mut ring, n, Pose::HOME);
    }
}
