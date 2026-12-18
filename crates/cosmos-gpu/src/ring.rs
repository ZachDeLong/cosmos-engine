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
use crate::wh::{
    CUBE, DIAG_U, GpuWhError, arg, polar_ephemeris, polar_init, read_f32, read_u32, upload_f32,
    upload_u32, wh_polar,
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
    /// rounding of the split half kicks.
    pub fn advance(&mut self, client: &Client, steps: u64) {
        let mut left = steps;
        while left > 0 {
            let lo = self.step % (1 << 32);
            let room = (1u64 << 32) - lo;
            let now = left.min(room).min(u32::MAX as u64 / 2);
            self.dispatch(client, now);
            left -= now;
        }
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
        wh_polar::launch(
            client,
            CubeCount::Static(n.div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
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
        );
        self.step = k1;
        self.dispatches += 1;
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

    /// Polynomial-range fallbacks summed over tracers (candidate X-D only;
    /// reads the full diagnostics buffer, validation only).
    pub fn fallbacks(&self, client: &Client) -> u64 {
        let d = read_u32(client, &self.diag, self.n * DIAG_U);
        d.chunks(DIAG_U).map(|c| c[6] as u64).sum()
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
}
