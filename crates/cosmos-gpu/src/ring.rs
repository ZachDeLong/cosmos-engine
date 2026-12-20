//! Persistent GPU ring simulation for the interactive viewer (Phase 2A).
//!
//! The tracer population lives on the GPU for the whole session; the CPU
//! holds only the planet–moon two-body solution and the integer step clock.
//! Each [`RingSim::advance`] dispatch computes the moon ephemeris for exactly
//! the steps it covers (f64, rounded to f32), so physics never depends on
//! frame timing. Moon-mass edits take effect at a step boundary: tracer
//! states are untouched and the two-body solution restarts from the moon's
//! current position and velocity with the new mass.
//!
//! Diagnostics (Newton failures, non-finite tracers, encounters) are reduced
//! on the GPU to one 32-byte record; the full state is never read back during
//! normal operation.

use crate::context::{Client, GpuContext};
use crate::replay_kernel::{WORD_CUBE, checksum_words, copy_words, wh_polar_replay};
use crate::wh::{
    CUBE, DIAG_U, GpuWhError, UNFIXED_FIRST_UNSUPPORTED_STEP, arg, decode_first_encounter,
    polar_ephemeris, polar_init, read_f32, read_u32, upload_f32, upload_u32, wh_polar,
};
use crate::wh_x::{XCfg, wh_polar_x, x_init};
use cosmos_core::Vec3;
use cosmos_core::scenario::Scenario;
use cosmos_reference::wh::{TwoBody, WhTracers};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Threads per cube in the diagnostics reduction.
pub const REDUCE: u32 = 256;

/// Per-tracer diagnostics → one record per tracer:
/// [failures, failed tracers, non-finite, encounter steps, encounter tracers,
///  max Newton iterations, min moon distance (f32 bits), 0].
#[cube(launch)]
pub fn diag_records(diag: &[u32], emin: &[f32], rec: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let d = (i * 8) as usize;
        let r = (i * 8) as usize;
        let fails = diag[d + 2];
        let enc = diag[d + 3];
        let mut failed = 0u32;
        if fails > 0 {
            failed = 1;
        }
        let mut met = 0u32;
        if enc > 0 {
            met = 1;
        }
        rec[r] = fails;
        rec[r + 1] = failed;
        rec[r + 2] = diag[d + 5];
        rec[r + 3] = enc;
        rec[r + 4] = met;
        rec[r + 5] = diag[d + 1];
        // Positive floats order like their bit patterns.
        rec[r + 6] = u32::reinterpret(emin[i as usize]);
        rec[r + 7] = 0;
    }
}

/// Reduce `count` records to one per cube: sums in slots 0–4, max in 5,
/// min in 6.
#[cube(launch)]
pub fn reduce_records(input: &[u32], out: &mut [u32], count: u32) {
    let i = ABSOLUTE_POS as u32;
    let lane = UNIT_POS;
    let mut sh = Shared::new_slice(8 * REDUCE as usize);
    let base = (lane * 8) as usize;
    let src = (i * 8) as usize;
    let inside = i < count;
    for s in 0..8u32 {
        let k = s as usize;
        if inside {
            sh[base + k] = input[src + k];
        } else if s == 6 {
            sh[base + k] = 4294967295u32;
        } else {
            sh[base + k] = 0u32;
        }
    }
    sync_cube();
    // Tree reduction over REDUCE = 256 lanes: 8 levels.
    for level in 0..8u32 {
        let stride = (REDUCE / 2) >> level;
        if lane < stride {
            let a = (lane * 8) as usize;
            let b = ((lane + stride) * 8) as usize;
            for s in 0..5u32 {
                let k = s as usize;
                let v = sh[a + k] + sh[b + k];
                sh[a + k] = v;
            }
            let mx = sh[b + 5];
            if mx > sh[a + 5] {
                sh[a + 5] = mx;
            }
            let mn = sh[b + 6];
            if mn < sh[a + 6] {
                sh[a + 6] = mn;
            }
        }
        sync_cube();
    }
    if lane == 0 {
        let o = CUBE_POS * 8;
        for s in 0..8u32 {
            let k = s as usize;
            out[o + k] = sh[k];
        }
    }
}

/// Encounter fallback harness (EXP-037 P3/P4): append the index of every
/// tracer among the first `n` whose drawable position is within √r2 of the
/// moon (planet-centred `moon[0..2]`). Order is nondeterministic.
#[cube(launch)]
pub fn flag_compact(
    pos: &[f32],
    moon: &[f32],
    r2: f32,
    n: u32,
    count: &[Atomic<u32>],
    idx: &mut [u32],
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let p = (i * 4) as usize;
        let dx = pos[p] - moon[0];
        let dy = pos[p + 1] - moon[1];
        if dx * dx + dy * dy < r2 {
            let k = count[0].fetch_add(1u32);
            idx[k as usize] = i;
        }
    }
}

/// Gather `count` flagged tracers into compact records: 16 f32 (polar
/// state, params, drawable position, velocity) and 2 u32 (clock) each.
#[cube(launch)]
pub fn gather_records(
    idx: &[u32],
    count: u32,
    state: &[f32],
    params: &[f32],
    clock: &[u32],
    pos: &[f32],
    vel: &[f32],
    out_f: &mut [f32],
    out_u: &mut [u32],
) {
    let k = ABSOLUTE_POS as u32;
    if k < count {
        let i = idx[k as usize];
        let o = (k * 16) as usize;
        let s = (i * 4) as usize;
        for j in 0..4u32 {
            let jj = j as usize;
            out_f[o + jj] = state[s + jj];
            out_f[o + 4 + jj] = params[s + jj];
            out_f[o + 8 + jj] = pos[s + jj];
            out_f[o + 12 + jj] = vel[s + jj];
        }
        let c = (i * 2) as usize;
        let oc = (k * 2) as usize;
        out_u[oc] = clock[c];
        out_u[oc + 1] = clock[c + 1];
    }
}

/// Write `count` compact records back to their tracers (state, params,
/// clock).
#[cube(launch)]
pub fn scatter_records(
    idx: &[u32],
    count: u32,
    in_f: &[f32],
    in_u: &[u32],
    state: &mut [f32],
    params: &mut [f32],
    clock: &mut [u32],
) {
    let k = ABSOLUTE_POS as u32;
    if k < count {
        let i = idx[k as usize];
        let o = (k * 16) as usize;
        let s = (i * 4) as usize;
        for j in 0..4u32 {
            let jj = j as usize;
            state[s + jj] = in_f[o + jj];
            params[s + jj] = in_f[o + 4 + jj];
        }
        let c = (i * 2) as usize;
        let oc = (k * 2) as usize;
        clock[c] = in_u[oc];
        clock[c + 1] = in_u[oc + 1];
    }
}

/// Population-wide numerical diagnostics, cumulative since (re)start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub newton_failures: u64,
    pub failed_tracers: u64,
    pub non_finite_tracers: u64,
    pub encounter_steps: u64,
    pub encounter_tracers: u64,
    pub newton_max: u32,
    /// Closest approach of any tracer to the moon (∞ without a moon).
    pub min_moon_distance: f64,
}

/// A moon-mass edit as applied: at which step, from and to which G·m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit {
    pub step: u64,
    pub gm_before: f64,
    pub gm_after: f64,
}

/// How [`RingSim::advance_batches`] replays recorded batches (EXP-047).
/// The default is the incumbent: `advance` once per batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplayMode {
    /// A′: one ephemeris window per call, shared by its dispatches, instead
    /// of one upload per dispatch.
    pub shared_window: bool,
    /// F: consecutive batches fused into one dispatch of at most
    /// [`FUSE_MAX_STEPS`] steps.
    pub fused: bool,
    /// D: only the call's last dispatch writes the drawable outputs, and
    /// only when the call ends a frame.
    pub skip_draw: bool,
}

/// Most steps one fused replay dispatch takes (the EXP-046 TDR limit).
pub const FUSE_MAX_STEPS: u64 = 1024;

/// The u32 phase clock's period and the most steps one dispatch takes, as
/// in `cosmos_core::replay::dispatches`.
const PHASE_WRAP: u64 = cosmos_core::replay::PHASE_CLOCK_WRAP;
const MAX_DISPATCH: u64 = cosmos_core::replay::MAX_DISPATCH_STEPS;

/// Device copies of a ring's mutable buffers plus its CPU fields at one
/// step (EXP-047 B tick-0 snapshot and C keyframes).
pub struct Snapshot {
    bufs: [Handle; 5],
    pub step: u64,
    pub two_body: TwoBody,
    pub edits: Vec<Edit>,
    pub encounter_radius: f64,
}

pub struct RingSim {
    pub n: usize,
    pub dt: f64,
    pub step: u64,
    pub two_body: TwoBody,
    pub edits: Vec<Edit>,
    pub encounter_radius: f64,
    /// Total steps and dispatches since start.
    pub dispatches: u64,
    state: Handle,
    params: Handle,
    clock: Handle,
    diag: Handle,
    emin: Handle,
    pub out_pos: Handle,
    pub out_vel: Handle,
    /// Bytes uploaded since start (initial state + ephemeris windows).
    pub upload_bytes: u64,
    /// Device-to-device bytes copied by snapshots, keyframes and restores
    /// (EXP-047 B and C).
    pub copy_bytes: u64,
    /// Candidate kernel (precision study); `None` runs the frozen baseline
    /// `wh_polar`.
    pub kernel: Option<XCfg>,
    aux: Option<Handle>,
    offs: Option<Handle>,
    trig: Option<Handle>,
}

impl RingSim {
    /// Upload `sc` (planet, one moon, planar tracers) and write the initial
    /// drawable positions. `dt` is the fixed physics step.
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        encounter_radius: f64,
    ) -> Result<Self, GpuWhError> {
        let client = &ctx.client;
        let wh = WhTracers::new(&sc.state, &sc.force, dt)
            .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        let two_body = wh
            .perturber
            .ok_or_else(|| GpuWhError::Setup("ring viewer needs a moon".into()))?;
        let n = wh.r.len();
        let (st, pa, cl) = polar_init(&wh, dt)?;
        let mut diag0 = vec![0u32; n * DIAG_U];
        for d in diag0.chunks_mut(DIAG_U) {
            d[4] = u32::MAX;
        }
        let mut sim = Self {
            n,
            dt,
            step: 0,
            two_body,
            edits: Vec::new(),
            encounter_radius,
            dispatches: 0,
            state: upload_f32(client, &st),
            params: upload_f32(client, &pa),
            clock: upload_u32(client, &cl),
            diag: upload_u32(client, &diag0),
            emin: upload_f32(client, &vec![f32::MAX; n]),
            out_pos: client.empty(n * 16),
            out_vel: client.empty(n * 16),
            upload_bytes: ((st.len() + pa.len() + n) * 4 + (cl.len() + diag0.len()) * 4) as u64,
            copy_bytes: 0,
            kernel: None,
            aux: None,
            offs: None,
            trig: None,
        };
        // A zero-step dispatch writes the drawable outputs for step 0.
        sim.dispatch(client, 0);
        Ok(sim)
    }

    /// Like [`RingSim::new`], but stepping with the candidate kernel
    /// [`wh_polar_x`] configured by `cfg` (the default config reproduces the
    /// baseline bitwise).
    pub fn new_x(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        encounter_radius: f64,
        cfg: XCfg,
    ) -> Result<Self, GpuWhError> {
        assert!(cfg.valid(), "invalid candidate {cfg:?}");
        let client = &ctx.client;
        let wh = WhTracers::new(&sc.state, &sc.force, dt)
            .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        let two_body = wh
            .perturber
            .ok_or_else(|| GpuWhError::Setup("ring viewer needs a moon".into()))?;
        let n = wh.r.len();
        let init = x_init(&wh, dt, cfg)?;
        let mut diag0 = vec![0u32; n * DIAG_U];
        for d in diag0.chunks_mut(DIAG_U) {
            d[4] = u32::MAX;
        }
        let aux_len = if cfg.needs_aux() { n * 4 } else { 4 };
        let offs_len = if cfg.fold { n } else { 1 };
        let mut sim = Self {
            n,
            dt,
            step: 0,
            two_body,
            edits: Vec::new(),
            encounter_radius,
            dispatches: 0,
            state: upload_f32(client, &init.state),
            params: upload_f32(client, &init.params),
            clock: upload_u32(client, &init.clock),
            diag: upload_u32(client, &diag0),
            emin: upload_f32(client, &vec![f32::MAX; n]),
            out_pos: client.empty(n * 16),
            out_vel: client.empty(n * 16),
            upload_bytes: ((init.state.len() + init.params.len() + n + init.trig.len()) * 4
                + (init.clock.len() + diag0.len()) * 4) as u64,
            copy_bytes: 0,
            kernel: Some(cfg),
            aux: Some(upload_f32(client, &vec![0f32; aux_len])),
            offs: Some(upload_u32(client, &vec![0u32; offs_len])),
            trig: Some(upload_f32(client, &init.trig)),
        };
        sim.dispatch(client, 0);
        Ok(sim)
    }

    /// Persistent device bytes per tracer for the stepping state: state,
    /// params, clock, diagnostics, encounter minimum, drawable outputs and
    /// any candidate extras.
    pub fn bytes_per_tracer(&self) -> usize {
        let base = 16 + 16 + 8 + DIAG_U * 4 + 4 + 32;
        base + self.kernel.map(|c| c.extra_bytes()).unwrap_or(0)
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.dt
    }

    /// G·m of the moon now in effect.
    pub fn moon_gm(&self) -> f64 {
        self.two_body.gm_secondary
    }

    /// Moon position relative to the planet at time `t` (f64).
    pub fn moon_relative(&self, t: f64) -> Vec3 {
        self.two_body.relative(t).expect("bound moon orbit")
    }

    /// Apply a moon-mass edit at the current step boundary.
    pub fn set_moon_gm(&mut self, gm: f64) -> Result<(), GpuWhError> {
        assert!(gm.is_finite() && gm >= 0.0);
        let before = self.two_body.gm_secondary;
        if gm == before {
            return Ok(());
        }
        self.two_body = self
            .two_body
            .with_secondary_gm(self.time(), gm)
            .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        self.edits.push(Edit {
            step: self.step,
            gm_before: before,
            gm_after: gm,
        });
        Ok(())
    }

    /// Advance `steps` physics steps in as few dispatches as the 2³² step
    /// wrap allows. Results are identical to one long run up to f32
    /// rounding of the split half kicks. Panics, before changing anything,
    /// on a request [`RingSim::try_advance`] refuses.
    pub fn advance(&mut self, client: &Client, steps: u64) {
        self.try_advance(client, steps).expect("RingSim::advance");
    }

    /// [`RingSim::advance`], refusing with [`GpuWhError::Clock`] and no
    /// change when the step would overflow, or when an experimental kernel
    /// (no wrap fix) would reach [`UNFIXED_FIRST_UNSUPPORTED_STEP`].
    pub fn try_advance(&mut self, client: &Client, steps: u64) -> Result<(), GpuWhError> {
        self.check_request(steps)?;
        let mut left = steps;
        while left > 0 {
            let lo = self.step % PHASE_WRAP;
            let room = PHASE_WRAP - lo;
            let now = left.min(room).min(MAX_DISPATCH);
            assert!((1..=MAX_DISPATCH).contains(&now));
            self.dispatch(client, now);
            left -= now;
        }
        Ok(())
    }

    /// EXP-049 A3: validate a whole request of `total` steps from the
    /// current step before any of it runs.
    fn check_request(&self, total: u64) -> Result<u64, GpuWhError> {
        let end = self.step.checked_add(total).ok_or_else(|| {
            GpuWhError::Clock(format!(
                "step {} + {total} overflows the u64 step clock",
                self.step
            ))
        })?;
        if self.kernel.is_some() && end >= UNFIXED_FIRST_UNSUPPORTED_STEP {
            return Err(GpuWhError::Clock(format!(
                "experimental kernel (no wrap fix): step {} + {total} reaches {}",
                self.step, UNFIXED_FIRST_UNSUPPORTED_STEP
            )));
        }
        Ok(end)
    }

    fn dispatch(&mut self, client: &Client, steps: u64) {
        let n = self.n as u32;
        let k0 = self.step;
        let k1 = k0 + steps;
        let eph = polar_ephemeris(&self.two_body, k0, k1, self.dt);
        self.upload_bytes += (eph.len() * 4) as u64;
        let moon = upload_f32(client, &eph);
        let r2 = (self.encounter_radius * self.encounter_radius) as f32;
        if let Some(c) = self.kernel {
            let (aux, offs, trig) = (
                self.aux.as_ref().unwrap(),
                self.offs.as_ref().unwrap(),
                self.trig.as_ref().unwrap(),
            );
            let aux_len = if c.needs_aux() { self.n * 4 } else { 4 };
            let offs_len = if c.fold { self.n } else { 1 };
            let trig_len = if c.drift { self.n * 4 } else { 4 };
            wh_polar_x::launch(
                client,
                CubeCount::Static(n.div_ceil(CUBE), 1, 1),
                CubeDim::new_1d(CUBE),
                arg(&self.state, self.n * 4),
                arg(&self.params, self.n * 4),
                arg(&self.clock, self.n * 2),
                arg(aux, aux_len),
                arg(offs, offs_len),
                arg(trig, trig_len),
                arg(&moon, eph.len()),
                arg(&self.diag, self.n * DIAG_U),
                arg(&self.emin, self.n),
                arg(&self.out_pos, self.n * 4),
                arg(&self.out_vel, self.n * 4),
                n,
                k0 as u32,
                k1 as u32,
                k0 as u32,
                self.dt as f32,
                r2,
                f32::NAN,
                1.0f32,
                c.params,
                c.clock,
                c.fold,
                c.kahan,
                c.vel,
                c.drift,
                c.invariant,
            );
            self.step = k1;
            self.dispatches += 1;
            return;
        }
        self.launch_frozen(client, k0, k1, &moon, k0, eph.len());
        self.step = k1;
    }

    /// One frozen `wh_polar` dispatch for steps k0..k1 whose ephemeris
    /// window `moon` (of `eph_len` floats) starts at epoch `mbase`.
    fn launch_frozen(
        &mut self,
        client: &Client,
        k0: u64,
        k1: u64,
        moon: &Handle,
        mbase: u64,
        eph_len: usize,
    ) {
        let n = self.n as u32;
        let r2 = (self.encounter_radius * self.encounter_radius) as f32;
        wh_polar::launch(
            client,
            CubeCount::Static(n.div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
            arg(moon, eph_len),
            arg(&self.diag, self.n * DIAG_U),
            arg(&self.emin, self.n),
            arg(&self.out_pos, self.n * 4),
            arg(&self.out_vel, self.n * 4),
            n,
            k0 as u32,
            k1 as u32,
            mbase as u32,
            (k0 >> 32) as u32,
            self.dt as f32,
            r2,
            f32::NAN,
        );
        self.dispatches += 1;
    }

    /// Replay recorded batches (EXP-047 candidates A′, D and F). The caller
    /// guarantees no moon edit falls between the batches. With the default
    /// mode this is exactly `advance` once per batch. A batch longer than
    /// [`FUSE_MAX_STEPS`] or one that reaches a multiple of 2³² always goes
    /// through `advance` (the incumbent path, including its EXP-048 wrap
    /// behaviour). `draw_last`: the call ends a presentation frame, so its
    /// last dispatch writes the drawable outputs even when `mode.skip_draw`.
    pub fn advance_batches(
        &mut self,
        client: &Client,
        batches: &[u64],
        mode: ReplayMode,
        draw_last: bool,
    ) {
        self.try_advance_batches(client, batches, mode, draw_last)
            .expect("RingSim::advance_batches");
    }

    /// [`RingSim::advance_batches`], validating the whole request (the sum
    /// of every batch) before any batch runs (EXP-049 A3).
    pub fn try_advance_batches(
        &mut self,
        client: &Client,
        batches: &[u64],
        mode: ReplayMode,
        draw_last: bool,
    ) -> Result<(), GpuWhError> {
        let total = batches
            .iter()
            .try_fold(0u64, |a, &b| a.checked_add(b))
            .ok_or_else(|| GpuWhError::Clock("batch total overflows u64".into()))?;
        self.check_request(total)?;
        self.run_batches(client, batches, mode, draw_last);
        Ok(())
    }

    fn run_batches(&mut self, client: &Client, batches: &[u64], mode: ReplayMode, draw_last: bool) {
        if mode == ReplayMode::default() || self.kernel.is_some() {
            for &b in batches {
                self.advance(client, b);
            }
            return;
        }
        let special = |step: u64, b: u64| {
            b == 0 || b > FUSE_MAX_STEPS || (step % (1u64 << 32)) + b >= (1u64 << 32)
        };
        let mut i = 0;
        while i < batches.len() {
            if special(self.step, batches[i]) {
                self.advance(client, batches[i]);
                i += 1;
                continue;
            }
            // Maximal run of ordinary batches from here.
            let mut j = i;
            let mut end = self.step;
            while j < batches.len() && !special(end, batches[j]) {
                end += batches[j];
                j += 1;
            }
            let last_run = j == batches.len();
            self.replay_run(client, &batches[i..j], mode, draw_last && last_run);
            i = j;
        }
    }

    /// Verification only (EXP-047 V8 negative control): the frozen kernel
    /// once per batch, every dispatch's ephemeris written in place into one
    /// persistent buffer with `client.write` and no ordering of our own. If
    /// a write could overtake dispatches still queued, later windows would
    /// replace earlier ones before they run. CubeCL submits the encoder's
    /// queued work before every write (cubecl-wgpu 0.11.4
    /// `compute/stream.rs`, `ScheduleTask::Write`), which is what makes A′'s
    /// fresh-per-group windows safe as well.
    #[doc(hidden)]
    pub fn advance_in_place_window(&mut self, client: &Client, batches: &[u64]) {
        let max = batches.iter().max().copied().unwrap_or(0) as usize + 1;
        let buf = client.empty(max * 16);
        for &b in batches {
            let k0 = self.step;
            let k1 = k0 + b;
            let mut eph = polar_ephemeris(&self.two_body, k0, k1, self.dt);
            eph.resize(max * 4, 0.0);
            client.write(
                &buf,
                cubecl::bytes::Bytes::from_bytes_vec(f32::as_bytes(&eph).to_vec()),
            );
            self.launch_frozen(client, k0, k1, &buf, k0, max * 4);
            self.step = k1;
        }
    }

    /// Replay one run of ordinary batches (see [`RingSim::advance_batches`]).
    fn replay_run(&mut self, client: &Client, batches: &[u64], mode: ReplayMode, draw_last: bool) {
        let start = self.step;
        // A run never reaches a multiple of 2³² (those batches go through
        // `advance`), so its u32 ticks do not wrap (EXP-049).
        assert!(start % PHASE_WRAP + batches.iter().sum::<u64>() < PHASE_WRAP);
        // Dispatch plan: (first batch, batch count, steps).
        let mut plan: Vec<(usize, usize, u64)> = Vec::new();
        for (bi, &b) in batches.iter().enumerate() {
            match plan.last_mut() {
                Some((_, nb, steps)) if mode.fused && *steps + b <= FUSE_MAX_STEPS => {
                    *nb += 1;
                    *steps += b;
                }
                _ => plan.push((bi, 1, b)),
            }
        }
        let total: u64 = batches.iter().sum();
        let shared = if mode.shared_window {
            let eph = polar_ephemeris(&self.two_body, start, start + total, self.dt);
            self.upload_bytes += (eph.len() * 4) as u64;
            Some((upload_f32(client, &eph), eph.len()))
        } else {
            None
        };
        let frozen = !mode.fused && !mode.skip_draw;
        // Batch end ticks (u32) for the replay kernel, uploaded once.
        let ends = (!frozen).then(|| {
            let mut t = start;
            let e: Vec<u32> = batches
                .iter()
                .map(|&b| {
                    t += b;
                    t as u32
                })
                .collect();
            self.upload_bytes += (e.len() * 4) as u64;
            (upload_u32(client, &e), e.len())
        });
        let last = plan.len() - 1;
        for (d, &(first, nb, steps)) in plan.iter().enumerate() {
            let k0 = self.step;
            let k1 = k0 + steps;
            let (moon, mbase, len) = match &shared {
                Some((h, len)) => (h.clone(), start, *len),
                None => {
                    let eph = polar_ephemeris(&self.two_body, k0, k1, self.dt);
                    self.upload_bytes += (eph.len() * 4) as u64;
                    (upload_f32(client, &eph), k0, eph.len())
                }
            };
            if frozen {
                self.launch_frozen(client, k0, k1, &moon, mbase, len);
            } else {
                let draw = !mode.skip_draw || (draw_last && d == last);
                let (eh, elen) = ends.as_ref().unwrap();
                self.launch_replay(client, k0, eh, *elen, first, nb, &moon, mbase, len, draw);
            }
            self.step = k1;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_replay(
        &mut self,
        client: &Client,
        k0: u64,
        ends: &Handle,
        ends_len: usize,
        first: usize,
        nb: usize,
        moon: &Handle,
        mbase: u64,
        eph_len: usize,
        draw: bool,
    ) {
        let n = self.n as u32;
        let r2 = (self.encounter_radius * self.encounter_radius) as f32;
        wh_polar_replay::launch(
            client,
            CubeCount::Static(n.div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
            arg(moon, eph_len),
            arg(&self.diag, self.n * DIAG_U),
            arg(&self.emin, self.n),
            arg(&self.out_pos, self.n * 4),
            arg(&self.out_vel, self.n * 4),
            arg(ends, ends_len),
            n,
            k0 as u32,
            first as u32,
            nb as u32,
            mbase as u32,
            (k0 >> 32) as u32,
            self.dt as f32,
            r2,
            f32::NAN,
            draw,
        );
        self.dispatches += 1;
    }

    fn copy(&mut self, client: &Client, src: &Handle, dst: &Handle, words: usize) {
        copy_words::launch(
            client,
            CubeCount::Static((words as u32).div_ceil(WORD_CUBE), 1, 1),
            CubeDim::new_1d(WORD_CUBE),
            arg(src, words),
            arg(dst, words),
            words as u32,
        );
        self.copy_bytes += words as u64 * 4;
    }

    /// Word counts of the mutable buffers a [`Snapshot`] holds.
    fn snapshot_words(&self) -> [usize; 5] {
        [self.n * 4, self.n * DIAG_U, self.n, self.n * 4, self.n * 4]
    }

    /// Copy every mutable buffer (state, diagnostics, encounter minimum,
    /// drawable outputs) and the CPU fields at the current step
    /// (EXP-047 B and C). `None` for a candidate kernel, whose extra
    /// buffers are not covered.
    pub fn snapshot(&mut self, client: &Client) -> Option<Snapshot> {
        if self.kernel.is_some() {
            return None;
        }
        let w = self.snapshot_words();
        let bufs: [Handle; 5] = std::array::from_fn(|k| client.empty(w[k] * 4));
        let srcs = [
            self.state.clone(),
            self.diag.clone(),
            self.emin.clone(),
            self.out_pos.clone(),
            self.out_vel.clone(),
        ];
        for k in 0..5 {
            self.copy(client, &srcs[k], &bufs[k], w[k]);
        }
        Some(Snapshot {
            bufs,
            step: self.step,
            two_body: self.two_body,
            edits: self.edits.clone(),
            encounter_radius: self.encounter_radius,
        })
    }

    /// Restore a [`Snapshot`] of this ring by device copies. Counters
    /// (dispatches, uploads, copies) keep counting.
    pub fn restore(&mut self, client: &Client, s: &Snapshot) {
        let w = self.snapshot_words();
        let dsts = [
            self.state.clone(),
            self.diag.clone(),
            self.emin.clone(),
            self.out_pos.clone(),
            self.out_vel.clone(),
        ];
        for k in 0..5 {
            self.copy(client, &s.bufs[k], &dsts[k], w[k]);
        }
        self.step = s.step;
        self.two_body = s.two_body;
        self.edits.clone_from(&s.edits);
        self.encounter_radius = s.encounter_radius;
    }

    /// Device bytes a [`Snapshot`] of this ring holds.
    pub fn snapshot_bytes(&self) -> u64 {
        self.snapshot_words().iter().sum::<usize>() as u64 * 4
    }

    /// 64-bit checksum of a snapshot's device buffers (two 32-bit sums of
    /// bijective position-dependent mixes per buffer, combined on the CPU).
    /// Blocking: reads back 8 bytes per buffer.
    pub fn checksum(&self, client: &Client, s: &Snapshot) -> u64 {
        self.checksum_of(client, &s.bufs)
    }

    /// [`RingSim::checksum`] of the ring's live buffers (equal to a
    /// snapshot's checksum exactly when their words are equal).
    pub fn checksum_live(&self, client: &Client) -> u64 {
        let live = [
            self.state.clone(),
            self.diag.clone(),
            self.emin.clone(),
            self.out_pos.clone(),
            self.out_vel.clone(),
        ];
        self.checksum_of(client, &live)
    }

    /// Verification test only (EXP-047 V5): flip bit `bit` of word 0 of
    /// buffer `buf` (0 state, 1 diagnostics, 2 encounter minimum, 3–4
    /// outputs) of a stored snapshot.
    pub fn corrupt_snapshot_word(&self, client: &Client, s: &Snapshot, buf: usize, bit: u32) {
        let w0 = read_u32(client, &s.bufs[buf], 1)[0] ^ (1u32 << (bit % 32));
        let one = upload_u32(client, &[w0]);
        copy_words::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(WORD_CUBE),
            arg(&one, 1),
            arg(&s.bufs[buf], 1),
            1u32,
        );
    }

    fn checksum_of(&self, client: &Client, bufs: &[Handle; 5]) -> u64 {
        let w = self.snapshot_words();
        let mut h = cosmos_core::hash::StableHasher::default();
        for k in 0..5 {
            let sums = upload_u32(client, &[0u32, 0u32]);
            let groups = (w[k] as u32).div_ceil(WORD_CUBE).min(256);
            let stride = groups * WORD_CUBE;
            checksum_words::launch(
                client,
                CubeCount::Static(groups, 1, 1),
                CubeDim::new_1d(WORD_CUBE),
                arg(&bufs[k], w[k]),
                arg(&sums, 2),
                w[k] as u32,
                stride,
            );
            let v = read_u32(client, &sums, 2);
            h.u32(v[0]);
            h.u32(v[1]);
        }
        h.finish()
    }

    /// Reduce diagnostics on the GPU and read back one 32-byte record.
    pub fn summary(&self, client: &Client) -> Summary {
        let mut count = self.n as u32;
        let rec = client.empty(self.n * 32);
        diag_records::launch(
            client,
            CubeCount::Static(count.div_ceil(REDUCE), 1, 1),
            CubeDim::new_1d(REDUCE),
            arg(&self.diag, self.n * DIAG_U),
            arg(&self.emin, self.n),
            arg(&rec, self.n * 8),
            count,
        );
        let mut input = rec;
        while count > 1 {
            let groups = count.div_ceil(REDUCE);
            let out = client.empty(groups as usize * 32);
            reduce_records::launch(
                client,
                CubeCount::Static(groups, 1, 1),
                CubeDim::new_1d(REDUCE),
                arg(&input, count as usize * 8),
                arg(&out, groups as usize * 8),
                count,
            );
            input = out;
            count = groups;
        }
        let r = read_u32(client, &input, 8);
        let min = f32::from_bits(r[6]);
        Summary {
            newton_failures: r[0] as u64,
            failed_tracers: r[1] as u64,
            non_finite_tracers: r[2] as u64,
            encounter_steps: r[3] as u64,
            encounter_tracers: r[4] as u64,
            newton_max: r[5],
            min_moon_distance: if min == f32::MAX {
                f64::INFINITY
            } else {
                min as f64
            },
        }
    }

    /// Encounter harness: flag tracers among the first `n` within `r_flag`
    /// of the moon at the current step, and read back their count and
    /// indices (EXP-037 P3/P4). This read is the per-step synchronization.
    pub fn flag_compact(&self, client: &Client, r_flag: f64, n: usize) -> Vec<u32> {
        let m = self.moon_relative(self.time());
        let moon = upload_f32(client, &[m.x as f32, m.y as f32]);
        let count = upload_u32(client, &[0u32]);
        let idx = client.empty(n.max(1) * 4);
        let r2 = (r_flag * r_flag) as f32;
        flag_compact::launch(
            client,
            CubeCount::Static((n as u32).div_ceil(CUBE).max(1), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.out_pos, self.n * 4),
            arg(&moon, 2),
            r2,
            n as u32,
            arg(&count, 1),
            arg(&idx, n.max(1)),
        );
        let k = read_u32(client, &count, 1)[0] as usize;
        if k == 0 {
            return Vec::new();
        }
        read_u32(client, &idx, k)
    }

    /// Gather the records of `idx` and read them back: (16 f32, 2 u32) per
    /// tracer.
    pub fn gather(&self, client: &Client, idx: &[u32]) -> (Vec<f32>, Vec<u32>) {
        let k = idx.len();
        if k == 0 {
            return (Vec::new(), Vec::new());
        }
        let ih = upload_u32(client, idx);
        let of = client.empty(k * 64);
        let ou = client.empty(k * 8);
        gather_records::launch(
            client,
            CubeCount::Static((k as u32).div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&ih, k),
            k as u32,
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
            arg(&self.out_pos, self.n * 4),
            arg(&self.out_vel, self.n * 4),
            arg(&of, k * 16),
            arg(&ou, k * 2),
        );
        (read_f32(client, &of, k * 16), read_u32(client, &ou, k * 2))
    }

    /// Upload records for `idx` and scatter them into the tracer state,
    /// then wait for the device.
    pub fn scatter(&self, client: &Client, idx: &[u32], f: &[f32], u: &[u32]) {
        let k = idx.len();
        if k == 0 {
            return;
        }
        let ih = upload_u32(client, idx);
        let fh = upload_f32(client, f);
        let uh = upload_u32(client, u);
        scatter_records::launch(
            client,
            CubeCount::Static((k as u32).div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&ih, k),
            k as u32,
            arg(&fh, k * 16),
            arg(&uh, k * 2),
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
        );
        cubecl::future::block_on(client.sync()).expect("sync");
    }

    /// Polynomial-range fallbacks summed over tracers (candidate X-D only;
    /// reads the full diagnostics buffer, validation only).
    pub fn fallbacks(&self, client: &Client) -> u64 {
        let d = read_u32(client, &self.diag, self.n * DIAG_U);
        d.chunks(DIAG_U).map(|c| c[6] as u64).sum()
    }

    pub(crate) fn state_handle(&self) -> &Handle {
        &self.state
    }

    pub(crate) fn params_handle(&self) -> &Handle {
        &self.params
    }

    /// Per-tracer parameters (r₀, v_c, h, 0) (validation only).
    pub fn read_params(&self, client: &Client) -> Vec<[f32; 4]> {
        let s = read_f32(client, &self.params, self.n * 4);
        s.as_chunks::<4>().0.to_vec()
    }

    /// Raw polar state (δr, u, w, φ) per tracer (validation only).
    pub fn read_state(&self, client: &Client) -> Vec<[f32; 4]> {
        let s = read_f32(client, &self.state, self.n * 4);
        s.as_chunks::<4>().0.to_vec()
    }

    /// Full drawable state (validation only — never on the render path).
    pub fn read_outputs(&self, client: &Client) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let p = read_f32(client, &self.out_pos, self.n * 4);
        let v = read_f32(client, &self.out_vel, self.n * 4);
        (p.as_chunks::<4>().0.to_vec(), v.as_chunks::<4>().0.to_vec())
    }

    /// Raw per-tracer diagnostics, [`DIAG_U`] words each: Newton iteration
    /// sum, worst iteration count, failures, encounter steps, first
    /// encounter step (low word; `u32::MAX` with word 7 = 0 means none),
    /// the non-finite flag, word 6 (experimental X-D fallbacks) and word 7
    /// (first-encounter high word, EXP-049; see
    /// [`crate::wh::decode_first_encounter`]). Blocking readback;
    /// verification and instrumentation only.
    pub fn read_diag(&self, client: &Client) -> Vec<u32> {
        read_u32(client, &self.diag, self.n * DIAG_U)
    }

    /// EXP-049 R2e: overwrite the diagnostic buffer (validation builds
    /// only).
    #[cfg(feature = "validation")]
    #[doc(hidden)]
    pub fn write_diag_for_validation(&mut self, client: &Client, diag: &[u32]) {
        assert_eq!(diag.len(), self.n * DIAG_U);
        let h = upload_u32(client, diag);
        let dst = self.diag.clone();
        self.copy(client, &h, &dst, self.n * DIAG_U);
    }

    /// EXP-049 N2: the ring's device buffers (state, params, clock, diag,
    /// encounter minimum, out_pos, out_vel) for a harness-only kernel
    /// (validation builds only).
    #[cfg(feature = "validation")]
    #[doc(hidden)]
    pub fn handles_for_validation(&self) -> [Handle; 7] {
        [
            self.state.clone(),
            self.params.clone(),
            self.clock.clone(),
            self.diag.clone(),
            self.emin.clone(),
            self.out_pos.clone(),
            self.out_vel.clone(),
        ]
    }

    /// EXP-049 A5: move a fresh ring's clock to step `s0` and rewrite the
    /// drawable outputs there with a zero-step dispatch (validation builds
    /// only). The turn clock and ephemeris follow the absolute step.
    #[cfg(feature = "validation")]
    #[doc(hidden)]
    pub fn place_for_validation(&mut self, client: &Client, s0: u64) {
        assert!(
            self.step == 0 && self.edits.is_empty(),
            "place a fresh ring only"
        );
        self.step = s0;
        self.dispatch(client, 0);
    }

    /// Absolute first-encounter step per tracer (EXP-049), `None` if the
    /// tracer has not met the moon. Blocking readback; validation only.
    pub fn first_encounter_steps(&self, client: &Client) -> Vec<Option<u64>> {
        self.read_diag(client)
            .chunks(DIAG_U)
            .map(|d| decode_first_encounter(d[4], d[7]))
            .collect()
    }

    /// Per-tracer closest approach to the moon (blocking readback).
    pub fn read_enc_min(&self, client: &Client) -> Vec<f32> {
        read_f32(client, &self.emin, self.n)
    }
}
