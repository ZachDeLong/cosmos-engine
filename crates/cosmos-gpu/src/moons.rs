//! A ring that feels several moons (ADR-040, docs/SEVERAL-MOONS.md).
//!
//! While a run has only its first moon, the shipped kernels run it untouched.
//! From the hand-over on, the moons follow [`cosmos_reference::moons`] on the
//! CPU in f64, and [`wh_moons`] steps the same buffers: [`crate::compact`]'s
//! arithmetic with a loop over the moons in each kick, and the closest approach
//! kept in units of each moon's own marking distance.
//!
//! A large ring is stepped and drawn in place. A plain ring lends its buffers
//! as one chunk, and [`write_outputs`] then fills in what its sprites are drawn
//! from.

// `x == x` is the kernels' NaN test (as in `wh`), and kernels clamp by hand.
#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::GpuContext;
use crate::compact::{CAM, Chunk, Compact, View, add_light, groups, plan};
use crate::context::Client;
use crate::near;
use crate::packing::{Orbit, orbit_at};
use crate::ring::Snapshot;
use crate::ring_session::{GpuRing, GpuRingError};
use crate::solid::Solid;
use crate::wh::{CUBE, DIAG_U, MAX_NEWTON, arg, closest2, turn_angle, upload_f32, upload_u32};
use cosmos_core::Vec3;
use cosmos_core::replay::ENCOUNTER_HILL_FACTOR;
use cosmos_core::run4::MoonEvent;
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;
use cosmos_reference::moons::{MAX_MOONS, Moon, Moons};
use cosmos_reference::wh::TwoBody;
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::sync::Arc;

/// Floats per moon and step: x, y, G m, G m / |r|³ and 1 / (marking distance)².
/// A slot with G m = 0 is skipped.
const ROW: usize = 5;

/// `wh_polar_compact` with `nm` moons per epoch in `moons` ([`ROW`]).
///
/// `near`: smallest (distance / marking distance)² to any moon. `flags` as in
/// the compact kernel, bits 9–31 counting steps with `near` under 1. With
/// `marking`, such a tracer is marked, and lost once its orbit fails.
#[cube(launch_unchecked)]
#[allow(clippy::too_many_arguments)]
fn wh_moons(
    state: &mut [f32],
    params: &[u32],
    clock: &[u32],
    moons: &[f32],
    flags: &mut [u32],
    near: &mut [f32],
    ends: &[u32],
    cam: &[f32],
    image: &[Atomic<u32>],
    n: u32,
    k0: u32,
    eoff: u32,
    nb: u32,
    mbase: u32,
    dt: f32,
    nan: f32,
    #[comptime] nm: u32,
    #[comptime] marking: bool,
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
        let mut met = packed >> 9u32;
        let nearest = near[i as usize];
        let mut nmin = nearest;
        let stride = nm * 5u32;

        let mut kb0 = k0;
        for bi in 0..nb {
            let kb1 = ends[(eoff + bi) as usize];

            // Position at kb0 and opening half kick. A moon may just have been
            // placed next to the tracer, so this distance counts too.
            let mut th = turn_angle(turn0 + kb0 * rate) + ph;
            let mut c = f32::cos(th);
            let mut s = f32::sin(th);
            let mut rr = r0 * (1.0f32 + dr);
            let mut ax = 0.0f32;
            let mut ay = 0.0f32;
            let row = (kb0 - mbase) * stride;
            #[unroll]
            for j in 0..nm {
                let m = (row + j * 5u32) as usize;
                if moons[m + 2] > 0.0f32 {
                    let dx = moons[m] - rr * c;
                    let dy = moons[m + 1] - rr * s;
                    let d2 = dx * dx + dy * dy;
                    let g = moons[m + 2] / (d2 * f32::sqrt(d2));
                    ax += dx * g - moons[m] * moons[m + 3];
                    ay += dy * g - moons[m + 1] * moons[m + 3];
                    let q = d2 * moons[m + 4];
                    if q < nmin {
                        nmin = q;
                    }
                }
            }
            let mut hk = 0.5f32 * dt / vc;
            if kb1 == kb0 {
                hk = 0.0f32;
            }
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;

            // Where the last step ended.
            let mut rr0 = rr;
            let mut c0 = c;
            let mut s0 = s;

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
                ax = 0.0f32;
                ay = 0.0f32;
                let mut q = 1.0e30f32;
                let row = (k + 1 - mbase) * stride;
                #[unroll]
                for j in 0..nm {
                    let m = (row + j * 5u32) as usize;
                    if moons[m + 2] > 0.0f32 {
                        let dx = moons[m] - rr * c;
                        let dy = moons[m + 1] - rr * s;
                        let was = (row + j * 5u32 - stride) as usize;
                        let ox = moons[was] - rr0 * c0;
                        let oy = moons[was + 1] - rr0 * s0;
                        let c2 = closest2(ox, oy, 0.0f32, dx, dy, 0.0f32) * moons[m + 4];
                        if c2 < q {
                            q = c2;
                        }
                        let d2 = dx * dx + dy * dy;
                        let g = moons[m + 2] / (d2 * f32::sqrt(d2));
                        ax += dx * g - moons[m] * moons[m + 3];
                        ay += dy * g - moons[m + 1] * moons[m + 3];
                    }
                }
                if q < 1.0f32 && met < 8388607u32 {
                    met += 1u32;
                }
                if q < nmin {
                    nmin = q;
                }
                rr0 = rr;
                c0 = c;
                s0 = s;
                hk = dt / vc;
                if k + 1 == kb1 {
                    hk = 0.5f32 * dt / vc;
                }
                u += (ax * c + ay * s) * hk;
                w += (ay * c - ax * s) * hk;
            }
            if !(dr == dr && u == u && w == w && ph == ph) {
                nonfinite = 1;
            }
            kb0 = kb1;
        }
        if comptime![marking] {
            if mark == 0u32 && nmin < 1.0f32 {
                mark = 1u32;
            }
            let finite = f32::abs(dr) < f32::MAX
                && f32::abs(u) < f32::MAX
                && f32::abs(w) < f32::MAX
                && f32::abs(ph) < f32::MAX;
            if mark > 0u32 && !finite {
                mark = 2u32;
                dr = nan;
                u = nan;
                w = nan;
                ph = nan;
                it_max = 0u32;
                failed = 0u32;
                nonfinite = 0u32;
                met = 0u32;
                nmin = f32::MAX;
            }
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        let now = it_max + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (met << 9u32);
        if now != packed {
            flags[i as usize] = now;
        }
        if nmin != nearest {
            near[i as usize] = nmin;
        }
        if comptime![draw] {
            let th = turn_angle(turn0 + kb0 * rate) + ph;
            add_light(cam, image, r0 * (1.0f32 + dr), th, vc, u, w, mark);
        }
    }
}

/// A plain ring's diagnostics packed as [`wh_moons`] keeps them.
#[cube(launch)]
fn pack_flags(diag: &[u32], flags: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let d = (i * 8) as usize;
        let mut worst = diag[d + 1];
        if worst > 31u32 {
            worst = 31u32;
        }
        let mut failed = 0u32;
        if diag[d + 2] > 0u32 {
            failed = 1u32;
        }
        let mut met = diag[d + 3];
        if met > 8388607u32 {
            met = 8388607u32;
        }
        let nonfinite = diag[d + 5];
        let mark = diag[d + 7];
        flags[i as usize] =
            worst + (failed << 5u32) + (nonfinite << 6u32) + (mark << 7u32) + (met << 9u32);
    }
}

/// What a plain ring's sprites are drawn from, at step `k`, as `wh_polar` and
/// `mark_close` write it: marked tracers have velocity w = 1, and tracers whose
/// orbit failed are parked far away.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn write_outputs(
    state: &[f32],
    params: &[f32],
    clock: &[u32],
    flags: &[u32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    k: u32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let cb = (i * 2) as usize;
        let u = state[b + 1];
        let w = state[b + 2];
        let th = turn_angle(clock[cb] + k * clock[cb + 1]) + state[b + 3];
        let c = f32::cos(th);
        let s = f32::sin(th);
        let rr = params[b] * (1.0f32 + state[b]);
        let vc = params[b + 1];
        let mut x = rr * c;
        let mut y = rr * s;
        let mut vx = vc * (u * c - (1.0f32 + w) * s);
        let mut vy = vc * (u * s + (1.0f32 + w) * c);
        let mut mark = 0.0f32;
        if ((flags[i as usize] >> 7u32) & 3u32) > 0u32 {
            mark = 1.0f32;
        }
        let finite = f32::abs(x) < f32::MAX && f32::abs(vx) < f32::MAX && f32::abs(vy) < f32::MAX;
        if !finite {
            x = 1.0e6f32; // PARKED_X
            y = 0.0f32;
            vx = 0.0f32;
            vy = 1.0f32;
            mark = 0.0f32;
        }
        out_pos[b] = x;
        out_pos[b + 1] = y;
        out_pos[b + 2] = 0.0f32;
        out_pos[b + 3] = 1.0f32;
        out_vel[b] = vx;
        out_vel[b + 1] = vy;
        out_vel[b + 2] = 0.0f32;
        out_vel[b + 3] = mark;
    }
}

// ------------------------------------------------------------------ host

/// Who moves the moons.
#[derive(Clone)]
pub(crate) enum Mover {
    Moons(Moons),
    /// The ring's one moon on its exact orbit, for [`crate::near`]. With
    /// [`wh_moons`] in tests only: it must give the shipped kernel's state bit
    /// for bit.
    OneMoon(TwoBody),
}

/// A plain ring's buffers.
pub(crate) struct Plain<'a> {
    pub n: usize,
    pub state: &'a Handle,
    pub params: &'a Handle,
    pub clock: &'a Handle,
    pub diag: &'a Handle,
    pub emin: &'a Handle,
}

/// What a ring keeps once it may have several moons.
#[derive(Clone)]
pub(crate) struct Several {
    pub mover: Mover,
    /// Whether close tracers are marked: always, except in a test.
    pub marking: bool,
    /// A plain ring's buffers as one chunk.
    pub plain: Option<Arc<Compact>>,
    /// Moons that ended and were not reported yet.
    pub ended: Vec<MoonEvent>,
    /// Particles splash off the moons ([`crate::solid`]).
    pub solid: Option<Arc<Solid>>,
}

/// Where a pass starts.
pub(crate) struct Start {
    pub step: u64,
    pub dt: f64,
    /// For [`Mover::OneMoon`].
    pub encounter_radius: f64,
    pub edits: usize,
    /// Step with [`crate::near`]'s kernel.
    pub near: bool,
    /// The ring's optical depth for what splashes off solid moons, or 0 if that
    /// passes through ([`crate::contacts`]).
    pub depth: f64,
}

/// Bytes uploaded to step `batches` with `moons` moons.
fn expected_upload_bytes(moons: usize, batches: &[u64]) -> u64 {
    match batches.iter().sum::<u64>() {
        0 => 0,
        steps => {
            let rows = (moons * ROW) as u64 * (steps + 1);
            4 * (rows.max(1) + batches.iter().filter(|&&b| b > 0).count() as u64)
        }
    }
}

impl Several {
    /// `plain`: the buffers of a plain ring, whose diagnostics are packed now.
    pub fn new(client: &Client, mover: Mover, marking: bool, plain: Option<Plain>) -> Self {
        let plain = plain.map(|p| {
            let flags = client.empty(p.n * 4);
            pack_flags::launch(
                client,
                groups(p.n, CUBE),
                CubeDim::new_1d(CUBE),
                arg(p.diag, p.n * DIAG_U),
                arg(&flags, p.n),
                p.n as u32,
            );
            let chunk = Chunk {
                n: p.n,
                state: p.state.clone(),
                params: p.params.clone(),
                clock: p.clock.clone(),
                packed: false,
                emin: p.emin.clone(),
                flags,
            };
            Arc::new(Compact::of_plain(client, chunk))
        });
        Self {
            mover,
            marking,
            plain,
            ended: Vec::new(),
            solid: None,
        }
    }

    pub fn moons(&self) -> Option<&Moons> {
        match &self.mover {
            Mover::Moons(m) => Some(m),
            Mover::OneMoon(_) => None,
        }
    }

    /// Bytes uploaded to step `batches` of `n` tracers in a chunk, with
    /// [`crate::near`]'s kernel if `near`, or with that for solid moons if they are.
    pub fn upload_bytes(&self, n: usize, batches: &[u64], near: bool) -> u64 {
        if self.solid.is_some() {
            return crate::solid::expected_upload_bytes(self.count(), n, batches);
        }
        if near {
            let parts = near::parts(&self.mover);
            return near::expected_upload_bytes(self.count(), parts, batches);
        }
        expected_upload_bytes(self.count(), batches)
    }

    /// How many moons the next pass loops over.
    pub fn count(&self) -> usize {
        self.moons().map_or(1, |m| m.list.len())
    }

    /// Moon rows for the steps from now through `steps` more, and how many
    /// moons each has. Moves the moons.
    fn rows(&mut self, from: &Start, steps: u64) -> (Vec<f32>, usize) {
        let mut out = Vec::new();
        let count = self.count();
        match &mut self.mover {
            Mover::OneMoon(p) => {
                let (gm, limit) = (p.gm_secondary, from.encounter_radius);
                for k in from.step..=from.step + steps {
                    let r = p.relative(k as f64 * from.dt).expect("bound moon");
                    let ind = gm / (r.norm2() * r.norm());
                    let row = [r.x, r.y, gm, ind, 1.0 / (limit * limit)];
                    out.extend(row.map(|x| x as f32));
                }
            }
            Mover::Moons(m) => {
                let slots: Vec<u32> = m.list.iter().map(|m| m.id).collect();
                let mut last: Vec<Vec3> = m.list.iter().map(|m| m.r).collect();
                for k in 0..=steps {
                    if k > 0 {
                        let now = m.step();
                        let now = now.iter().map(|e| e.event(from.step + k));
                        self.ended.extend(now);
                    }
                    for (id, last) in slots.iter().zip(&mut last) {
                        let mut row = [last.x, last.y, 0.0, 0.0, 0.0];
                        if let Some(x) = m.get(*id).filter(|x| x.gm > 0.0) {
                            let limit = x.mark_radius(m.gm_central);
                            let ind = x.gm / (x.r.norm2() * x.r.norm());
                            row = [x.r.x, x.r.y, x.gm, ind, 1.0 / (limit * limit)];
                            *last = x.r;
                        }
                        out.extend(row.map(|x| x as f32));
                    }
                }
            }
        }
        if out.is_empty() {
            out.push(0.0);
        }
        (out, count)
    }

    /// Step `store` through the recorded `batches`, fused as
    /// [`Compact::run`] fuses them. If a view is waiting and `may_draw`, the
    /// last pass also draws it. Returns the bytes uploaded, the dispatches
    /// issued and the step reached.
    pub fn run(
        &mut self,
        client: &Client,
        store: &Compact,
        from: &Start,
        batches: &[u64],
        may_draw: bool,
    ) -> (u64, u64, u64) {
        if let (Some(solid), Mover::Moons(moons)) = (&self.solid, &mut self.mover) {
            let ended = &mut self.ended;
            return solid.run(client, store, moons, ended, from, batches, may_draw);
        }
        if from.near {
            let Self { mover, ended, .. } = self;
            let marking = self.marking;
            return near::run(
                client, store, mover, marking, ended, from, batches, may_draw,
            );
        }
        let (plan, ends, end) = plan(store.chunks[0].n, from.step, batches);
        if plan.is_empty() {
            return (0, 0, from.step);
        }
        let (rows, nm) = self.rows(from, end - from.step);
        let view = may_draw.then(|| store.take_wanted()).flatten();
        let canvas = view.map(|v| {
            let shown = match &self.mover {
                Mover::Moons(m) => m.ahead(v.tau),
                Mover::OneMoon(p) => {
                    let t = end as f64 * from.dt + v.tau;
                    Moon::first(p, t).into_iter().collect()
                }
            };
            store.canvas(client, &v, &shown)
        });
        let moons = upload_f32(client, &rows);
        let ends_h = upload_u32(client, &ends);
        let none = (store.no_camera.clone(), store.no_image.clone(), 1);
        let mut dispatches = 0;
        for c in &store.chunks {
            let mut k0 = from.step;
            for (d, &(first, nb, steps)) in plan.iter().enumerate() {
                let onto = canvas.as_ref().filter(|_| d + 1 == plan.len());
                let (cam, image, words) = onto.unwrap_or(&none);
                let (params, clock) = c.orbits();
                // SAFETY: as in [`Compact::run`], with a row for every moon and
                // each step from the first to the last.
                #[allow(unsafe_code)]
                unsafe {
                    wh_moons::launch_unchecked(
                        client,
                        groups(c.n, CUBE),
                        CubeDim::new_1d(CUBE),
                        arg(&c.state, c.n * 4),
                        params,
                        clock,
                        arg(&moons, rows.len()),
                        arg(&c.flags, c.n),
                        arg(&c.emin, c.n),
                        arg(&ends_h, ends.len()),
                        arg(cam, CAM),
                        arg(image, *words),
                        c.n as u32,
                        k0 as u32,
                        first as u32,
                        nb as u32,
                        from.step as u32,
                        from.dt as f32,
                        f32::NAN,
                        nm as u32,
                        self.marking,
                        c.packed,
                        onto.is_some(),
                    );
                }
                store.queued(client, c.n as u64 * steps);
                k0 += steps;
                dispatches += 1;
            }
        }
        if let Some(v) = view {
            store.now_shows(v, end, from.edits);
        }
        ((rows.len() + ends.len()) as u64 * 4, dispatches, end)
    }
}

/// Fill in a plain ring's drawable outputs at step `k`.
pub(crate) fn outputs(client: &Client, store: &Compact, pos: &Handle, vel: &Handle, k: u64) {
    let c = &store.chunks[0];
    write_outputs::launch(
        client,
        groups(c.n, CUBE),
        CubeDim::new_1d(CUBE),
        arg(&c.state, c.n * 4),
        arg(&c.params, c.n * 4),
        arg(&c.clock, c.n * 2),
        arg(&c.flags, c.n),
        arg(pos, c.n * 4),
        arg(vel, c.n * 4),
        c.n as u32,
        k as u32,
    );
}

/// Compile what the first move of a moon needs besides [`crate::near`]'s kernel:
/// for a plain ring what changes its form (its chunk and diagnostics) and what
/// its sprites, at `out`, are drawn from. Writes nothing.
pub(crate) fn prepare_move(client: &Client, plain: Option<(Chunk, &Handle)>, out: [&Handle; 2]) {
    let Some((c, diag)) = plain else { return };
    let one = || (CubeCount::Static(1, 1, 1), CubeDim::new_1d(CUBE));
    let (groups, dim) = one();
    pack_flags::launch(
        client,
        groups,
        dim,
        arg(diag, c.n * DIAG_U),
        arg(&c.flags, c.n),
        0,
    );
    let (groups, dim) = one();
    write_outputs::launch(
        client,
        groups,
        dim,
        arg(&c.state, c.n * 4),
        arg(&c.params, c.n * 4),
        arg(&c.clock, c.n * 2),
        arg(&c.flags, c.n),
        arg(out[0], c.n * 4),
        arg(out[1], c.n * 4),
        0,
        0,
    );
}

/// Compile [`wh_moons`], or [`crate::near`]'s kernel, for `moons` moons, so that
/// adding a moon does not stall a frame. Launched over no tracers: nothing is
/// written.
pub(crate) fn prepare(client: &Client, chunk: &Chunk, moons: usize, draw: bool, near: bool) {
    assert!(moons <= MAX_MOONS);
    if near {
        return near::prepare(client, chunk, moons, draw);
    }
    let c = chunk;
    let floats = || client.empty(CAM * 4);
    let (rows, cam) = (floats(), floats());
    let (ends, image) = (client.empty(4), client.empty(4));
    let (params, clock) = c.orbits();
    // SAFETY: over no tracers the kernel reads and writes nothing.
    #[allow(unsafe_code)]
    unsafe {
        wh_moons::launch_unchecked(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&c.state, c.n * 4),
            params,
            clock,
            arg(&rows, CAM),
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
            f32::NAN,
            moons as u32,
            true,
            c.packed,
            draw,
        );
    }
}

/// A large ring that starts with any moons, for the timings in
/// `examples/moon_cost.rs`.
pub struct MoonRing {
    pub ring: GpuRing,
}

impl MoonRing {
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        chunk: usize,
    ) -> Result<Self, GpuRingError> {
        let ring = GpuRing::compact(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, chunk)?;
        Ok(Self { ring })
    }

    /// Start with these moons instead of the ring's own.
    pub fn with_moons(mut self, list: Vec<Moon>) -> Self {
        assert_eq!(self.ring.sim.step, 0);
        let list: Vec<_> = list.iter().map(Moon::state).collect();
        self.ring.start_moons(&list).expect("standard kernel");
        self
    }

    /// Step `batches`, drawing `view` in the last pass. Returns the moons that
    /// ended.
    pub fn advance(
        &mut self,
        batches: &[u64],
        view: Option<View>,
    ) -> Result<Vec<MoonEvent>, GpuRingError> {
        if let Some(v) = view {
            self.ring.sim.want_image(v);
        }
        self.ring.advance_batches(batches, true)?;
        Ok(self.ring.take_ended())
    }

    /// The image the last drawing pass made, two planes of counters, and how
    /// many counters there are.
    pub fn image(&self) -> Option<(Handle, usize)> {
        self.ring.sim.compact.as_ref()?.last_image()
    }

    pub fn save(&mut self) -> Option<Snapshot> {
        let client = self.ring.client().clone();
        self.ring.sim.snapshot(&client)
    }

    pub fn restore(&mut self, s: &Snapshot) {
        let client = self.ring.client().clone();
        self.ring.sim.restore(&client, s);
    }
}
