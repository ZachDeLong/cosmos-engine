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

use crate::between::{self, Coming};
use crate::compact::{self, Compact, Pass, View};
use crate::contacts;
use crate::context::{Client, GpuContext};
use crate::moons::{self, Mover, Plain, Several};
use crate::replay_kernel::{WORD_CUBE, checksum_words, copy_words, wh_polar_replay};
use crate::solid::Solid;
use crate::wh::{
    CUBE, DIAG_U, GpuWhError, arg, polar_ephemeris, polar_init, read_f32, read_u32, turn_angle,
    upload_f32, upload_u32, wh_polar,
};
use crate::wh_x::{XCfg, wh_polar_x, x_init};
use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, is_from_outside};
use cosmos_core::run4::{MOST_DENSE, MoonEvent, TracerMethod};
use cosmos_core::saturn;
use cosmos_core::scenario::{RingKind, Scenario};
use cosmos_core::state::{State, Tracers};
use cosmos_reference::moons::{Moon, Moons, PLANET_DISC};
use cosmos_reference::near::{REACH, Rows};
use cosmos_reference::wh::{TwoBody, WhTracers};
use cubecl::prelude::*;
use cubecl::server::Handle;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Threads per cube in the diagnostics reduction.
pub const REDUCE: u32 = 256;

/// Per-tracer diagnostics → one record per tracer:
/// [failures, failed tracers, non-finite, encounter steps, encounter tracers,
///  max Newton iterations, min moon distance (f32 bits), removed]. The last
/// has another meaning under [`CloseRule::Mark`]; see [`mark_records`].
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
        rec[r + 7] = diag[d + 7];
    }
}

/// Per-tracer word 7 after a throw or move that marks tracers → one record
/// per tracer for [`reduce_records`]: [marked, lost, 0, 0, 0, 0, 0, 0].
#[cube(launch)]
pub fn mark_records(diag: &[u32], rec: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let r = (i * 8) as usize;
        let word = diag[r + 7];
        for k in 0..8u32 {
            rec[r + k as usize] = 0u32;
        }
        if word > 0u32 {
            rec[r] = 1u32;
        }
        if word > 1u32 {
            rec[r + 1] = 1u32;
        }
    }
}

/// Reduce `count` records to one per cube: sums in slots 0–4 and 7, max in
/// 5, min in 6.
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
            let gone = sh[a + 7] + sh[b + 7];
            sh[a + 7] = gone;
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

/// Drawable x of a removed or lost tracer (its y is 0).
pub const PARKED_X: f32 = 1.0e6;

/// Removal pass (ADR-037): a tracer whose closest approach since the last
/// change of the moon is below `limit` is removed for the rest of the run.
/// Its state becomes NaN and its diagnostics a fixed value, with word 7 set,
/// so it is counted as removed and not as a numerical failure. Tracers
/// already removed are rewritten, which makes the result independent of how
/// the steps before it were batched. The drawable position is far outside any
/// view, because NaN vertices are undefined.
#[cube(launch)]
pub fn remove_close(
    state: &mut [f32],
    diag: &mut [u32],
    emin: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    limit: f32,
    nan: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let d = (i * 8) as usize;
        let mut gone = diag[d + 7];
        if emin[i as usize] < limit {
            gone = 1u32;
        }
        if gone > 0u32 {
            let b = (i * 4) as usize;
            for k in 0..4u32 {
                let j = k as usize;
                state[b + j] = nan;
                out_pos[b + j] = 0.0f32;
                out_vel[b + j] = 0.0f32;
            }
            out_pos[b] = 1.0e6f32; // PARKED_X
            out_pos[b + 3] = 1.0f32;
            out_vel[b + 1] = 1.0f32;
            for k in 0..8u32 {
                diag[d + k as usize] = 0u32;
            }
            diag[d + 4] = 4294967295u32;
            diag[d + 7] = 1u32;
            emin[i as usize] = f32::MAX;
        }
    }
}

/// Marking pass (ADR-038): a tracer whose closest approach since the last
/// change of the moon is below `limit` is marked for the rest of the run:
/// word 7 of its diagnostics is 1, and so is w of its drawable velocity,
/// which `wh_polar` writes as 0. Its state is untouched. A tracer whose state
/// is no longer finite is parked outside any view. If it was marked it is
/// lost, not a numerical failure: word 7 is 2 and its other words and state
/// are fixed values, which makes the result independent of batching.
#[cube(launch)]
pub fn mark_close(
    state: &mut [f32],
    diag: &mut [u32],
    emin: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    limit: f32,
    nan: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let d = (i * 8) as usize;
        let b = (i * 4) as usize;
        let mut mark = diag[d + 7];
        if mark == 0u32 && emin[i as usize] < limit {
            mark = 1u32;
        }
        let mut finite = 0u32;
        for k in 0..4u32 {
            if f32::abs(state[b + k as usize]) < f32::MAX {
                finite += 1u32;
            }
        }
        if finite == 4u32 {
            if mark > 0u32 {
                out_vel[b + 3] = 1.0f32;
            }
        } else {
            for k in 0..4u32 {
                let j = k as usize;
                out_pos[b + j] = 0.0f32;
                out_vel[b + j] = 0.0f32;
            }
            out_pos[b] = 1.0e6f32; // PARKED_X
            out_pos[b + 3] = 1.0f32;
            out_vel[b + 1] = 1.0f32;
            if mark > 0u32 {
                mark = 2u32;
                for k in 0..4u32 {
                    state[b + k as usize] = nan;
                }
                for k in 0..8u32 {
                    diag[d + k as usize] = 0u32;
                }
                diag[d + 4] = 4294967295u32;
                emin[i as usize] = f32::MAX;
            }
        }
        diag[d + 7] = mark;
    }
}

/// Start the closest approaches again at the tracers' present distances from
/// a moon at (`mx`, `my`) that has just changed. The present distance counts
/// because a tracer almost under a dropped moon can fail its first solve, and
/// `wh_polar` measures nothing on a failed step. `limit` 0 means no massive
/// moon, so nothing to measure.
#[cube(launch)]
pub fn reset_closest(
    state: &[f32],
    params: &[f32],
    clock: &[u32],
    emin: &mut [f32],
    n: u32,
    k: u32,
    mx: f32,
    my: f32,
    limit: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let c = (i * 2) as usize;
        emin[i as usize] = f32::MAX;
        if limit > 0.0 {
            let th = turn_angle(clock[c] + k * clock[c + 1]) + state[b + 3];
            let r = params[b] * (1.0f32 + state[b]);
            let dx = mx - r * f32::cos(th);
            let dy = my - r * f32::sin(th);
            let q = f32::sqrt(dx * dx + dy * dy);
            // Not for the NaN state of a removed or lost tracer.
            if q < f32::MAX {
                emin[i as usize] = q;
            }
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

/// Population-wide numerical diagnostics, cumulative since (re)start. Once
/// the moon has been moved, `min_moon_distance` covers the time since the moon
/// last changed, and it and the other counts leave out removed and lost
/// tracers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// Failed solves. A large ring counts each failed tracer once.
    pub newton_failures: u64,
    pub failed_tracers: u64,
    pub non_finite_tracers: u64,
    pub encounter_steps: u64,
    pub encounter_tracers: u64,
    pub newton_max: u32,
    /// Closest approach of any tracer to the moon (∞ without a moon, or with
    /// several).
    pub min_moon_distance: f64,
    /// What happens to close tracers, once the moon has been moved.
    pub close_rule: Option<CloseRule>,
    /// Tracers removed for passing close ([`CloseRule::Remove`]).
    pub removed_tracers: u64,
    /// Tracers that have passed close, including the lost ones, and those
    /// of them whose orbit has failed or escaped ([`CloseRule::Mark`]).
    pub marked_tracers: u64,
    pub lost_tracers: u64,
}

/// A moon-mass edit or move as applied: at which step, from and to which
/// G·m (equal for a move).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit {
    pub step: u64,
    pub gm_before: f64,
    pub gm_after: f64,
    /// Where the moon was put, when this is a move: its distance from the
    /// planet.
    pub moved_to: Option<f64>,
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

/// Device copies of a ring's mutable buffers plus its CPU fields at one
/// step (EXP-047 B tick-0 snapshot and C keyframes).
pub struct Snapshot {
    /// Each copy and its word count.
    bufs: Vec<(Handle, usize)>,
    pub step: u64,
    pub two_body: TwoBody,
    pub edits: Vec<Edit>,
    pub encounter_radius: f64,
    close_rule: Option<CloseRule>,
    several: Option<Several>,
    density: f64,
}

/// The tilts that `several` keeps, if particles splash.
fn tilts(several: &Option<Several>) -> Option<&Arc<Solid>> {
    several.as_ref()?.solid.as_ref()
}

pub struct RingSim {
    pub n: usize,
    pub dt: f64,
    pub step: u64,
    pub two_body: TwoBody,
    pub edits: Vec<Edit>,
    pub encounter_radius: f64,
    /// Set by [`RingSim::move_moon`]: from then on every batch is followed by
    /// [`remove_close`] or [`mark_close`].
    close_rule: Option<CloseRule>,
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
    /// The device state of a large ring (ADR-039). The buffers above are then
    /// one-word stand-ins.
    pub(crate) compact: Option<Compact>,
    /// Set by a hand-over (ADR-040): the moons pull on each other and are kept
    /// here. `two_body` then says where the first moon was. A moved moon that
    /// tracers step about is kept here too, on its exact orbit.
    several: Option<Several>,
    /// How particles are stepped once a moon is moved or others join: about the
    /// moons (ADR-046), or splashing off them (ADR-043).
    method: TracerMethod,
    /// The ring's optical depth for what splashes off solid moons (ADR-048), or 0
    /// if that passes through it.
    density: f64,
    /// See [`RingSim::draw_finely`]. A ring with solid moons keeps its own.
    fine: AtomicBool,
    /// A plain ring's sprites between steps: positions and velocities.
    between: Mutex<Option<(Handle, Handle)>>,
    /// See [`RingSim::further_on`], and whether it is to be used.
    ahead: Mutex<Option<Ahead>>,
    goes_ahead: AtomicBool,
    /// Radius of the planet, for moons that come down on it.
    planet: f64,
    /// How often this ring has taken steps or was put at another place.
    taken: u64,
    /// The sprites that [`RingSim::sprites`] gave last, and what they show.
    placed: Mutex<Option<(Placed, Sprites)>>,
    /// See [`RingSim::pictures`].
    draws: AtomicU64,
}

/// What a plain ring's sprites are drawn from: positions and velocities.
#[derive(Clone)]
pub struct Sprites {
    pub pos: Handle,
    pub vel: Handle,
    /// How long particles still go round the planet from there, at the same
    /// distance: the quick way. 0 if they are where they are drawn.
    pub tau: f64,
}

/// What sprites show: the ring as it was then ([`Ahead::of`]), its step and the time
/// past it, and whether every particle is on its way.
type Placed = ((u64, usize, u64), u64, u64, bool);

/// A copy of a ring that has gone on by some steps, for drawing a replay that
/// waits for a recorded batch of several.
struct Ahead {
    ring: Box<RingSim>,
    /// [`RingSim::taken`], the edits and the density when it was made, and whether
    /// the ring had several moons and how it was stepped.
    of: (u64, usize, u64),
    kind: (bool, TracerMethod, bool),
    /// Device bytes that it was given room for.
    bytes: u64,
}

impl RingSim {
    /// Like [`RingSim::new`] in the compact form for large rings (ADR-039):
    /// the same states and closest approaches bit for bit in
    /// [`compact::BYTES_PER_TRACER`] bytes per tracer, split into chunks of
    /// `chunk` tracers, and drawn with [`RingSim::image`] instead of from
    /// `out_pos` and `out_vel`.
    pub fn new_compact(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        encounter_radius: f64,
        chunk: usize,
    ) -> Result<Self, GpuWhError> {
        let store = Compact::new(&ctx.client, sc, dt, chunk)?;
        Self::from_compact(&ctx.client, sc, dt, encounter_radius, store)
    }

    /// A ring in the compact form from its device state, about the planet and
    /// with the moon of `sc`.
    pub(crate) fn from_compact(
        client: &Client,
        sc: &Scenario,
        dt: f64,
        encounter_radius: f64,
        store: Compact,
    ) -> Result<Self, GpuWhError> {
        let setup = |e| GpuWhError::Setup(format!("{e:?}"));
        let bodies = State {
            step: sc.state.step,
            massive: sc.state.massive.clone(),
            tracers: Tracers::default(),
        };
        let two_body = WhTracers::new(&bodies, &sc.force, dt)
            .map_err(setup)?
            .perturber
            .ok_or_else(|| GpuWhError::Setup("ring viewer needs a moon".into()))?;
        let none = client.empty(4);
        Ok(Self {
            n: store.chunks.iter().map(|c| c.n).sum(),
            dt,
            step: 0,
            two_body,
            edits: Vec::new(),
            encounter_radius,
            close_rule: None,
            dispatches: 0,
            state: none.clone(),
            params: none.clone(),
            clock: none.clone(),
            diag: none.clone(),
            emin: none.clone(),
            out_pos: none.clone(),
            out_vel: none,
            upload_bytes: store.expected_setup_bytes(),
            copy_bytes: 0,
            kernel: None,
            aux: None,
            offs: None,
            trig: None,
            compact: Some(store),
            several: None,
            method: TracerMethod::Kicks,
            density: 0.0,
            fine: AtomicBool::new(false),
            between: Mutex::default(),
            ahead: Mutex::default(),
            goes_ahead: AtomicBool::new(false),
            planet: PLANET_DISC,
            taken: 0,
            placed: Mutex::default(),
            draws: AtomicU64::new(0),
        })
    }

    /// The planet of this kind of ring is the one that moons fall on.
    pub fn be_of(&mut self, kind: RingKind) {
        self.planet = match kind {
            RingKind::Standard => PLANET_DISC,
            RingKind::Saturn => saturn::DISC,
        };
    }

    /// Radius of the planet.
    pub fn planet_disc(&self) -> f64 {
        self.planet
    }

    /// Every word that a large ring keeps on the device (validation only).
    pub fn read_device(&self, client: &Client) -> Option<Vec<Vec<u32>>> {
        self.compact.as_ref().map(|c| c.read_device(client))
    }

    /// Whether this is a large ring in the compact form.
    pub fn is_compact(&self) -> bool {
        self.compact.is_some()
    }

    pub(crate) fn pass(&self) -> Pass {
        Pass {
            two_body: self.two_body,
            dt: self.dt,
            start: self.step,
            encounter_radius: self.encounter_radius,
            rule: self.close_rule,
            edits: self.edits.len(),
            moons: self.moons().cloned(),
        }
    }

    /// Large rings: ask the next stepping pass that ends a frame to draw `v`
    /// as well, which costs less than a pass of its own. Between steps that pass
    /// draws only the quick way, except with solid moons.
    pub fn want_image(&self, v: View) {
        let own = v.tau == 0.0 || !self.draws_finely() || self.splashes();
        let own = own && self.steps_ahead(v.tau) == 0;
        if let Some(c) = self.compact.as_ref().filter(|_| own) {
            c.want(v);
        }
    }

    /// Large rings: the light counters of `v` at the present step (two planes
    /// of u32; see `compact`). `None` for a plain ring.
    pub fn image(&self, client: &Client, v: View) -> Option<Handle> {
        let c = self.compact.as_ref()?;
        let v = View {
            tau: self.within(v.tau),
            ..v
        };
        let further = |r: &Self, tau| r.image(client, View { tau, ..v });
        if let Some(image) = self.further_on(client, v.tau, further) {
            return image;
        }
        if !c.shows(&v, self.step, self.edits.len()) {
            self.draws.fetch_add(1, Ordering::Relaxed);
        }
        if let Some((solid, store, moons, from)) = self.solid() {
            solid.draw(client, store, moons, &from, v);
            return Some(store.last_image()?.0);
        }
        if let Some(now) = self.coming(v.tau) {
            between::draw(client, c, &now, v);
            return Some(c.last_image()?.0);
        }
        Some(c.draw(client, &self.pass(), v))
    }

    /// How many pictures of this ring were worked out so far. One that is asked for
    /// again is not.
    pub fn pictures(&self) -> u64 {
        self.draws.load(Ordering::Relaxed)
    }

    /// Whole steps to go on by before drawing `tau` after the present one: none if
    /// that is within the coming step, or if the ring itself has to do.
    fn steps_ahead(&self, tau: f64) -> u64 {
        if !self.goes_ahead.load(Ordering::Relaxed) || self.kernel.is_some() {
            return 0;
        }
        // Rounding must not take the last moment of a step for the next one.
        (tau / self.dt + 1e-9) as u64
    }

    /// The latest moment that can be shown, if `tau` is asked for. Where a particle
    /// splashes is known for the coming step only. So without the copy that goes
    /// ahead, solid moons stop just before it ends.
    fn within(&self, tau: f64) -> f64 {
        match self.solid().is_some() && self.steps_ahead(tau) == 0 {
            true => tau.min(0.999_999 * self.dt),
            false => tau,
        }
    }

    /// Whether a replay that waits for a batch of several steps is drawn on a copy
    /// of the ring that takes them one by one. A large ring needs memory for that
    /// ([`RingSim::ahead_bytes`]), so whoever draws has to see to it.
    pub fn go_ahead(&self, on: bool) {
        self.goes_ahead.store(on, Ordering::Relaxed);
    }

    pub fn may_go_ahead(&self) -> bool {
        self.goes_ahead.load(Ordering::Relaxed)
    }

    /// Whether that copy is there now, as this ring needs it.
    pub fn has_gone_ahead(&self) -> bool {
        self.other().as_ref().is_some_and(|a| a.kind == self.kind())
    }

    /// Device bytes that the copy takes up now.
    pub fn ahead_held(&self) -> u64 {
        self.other().as_ref().map_or(0, |a| a.bytes)
    }

    /// Device bytes for that copy, at most.
    pub fn ahead_bytes(&self) -> u64 {
        // The zone of a ploughing moon is made when one comes.
        let spray = match self.density > 0.0 {
            true => contacts::memory(self.n, self.dt),
            false => 0,
        };
        self.snapshot_bytes() + spray
    }

    /// Give that copy up, and its memory back to the driver.
    pub fn drop_ahead(&self, client: &Client) {
        self.go_ahead(false);
        if self.other().take().is_some() {
            // The library keeps freed memory for itself until it is told.
            let _ = client.memory_cleanup();
        }
    }

    fn other(&self) -> MutexGuard<'_, Option<Ahead>> {
        self.ahead.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rings between which this changes need different buffers.
    fn kind(&self) -> (bool, TracerMethod, bool) {
        (self.several.is_some(), self.method, self.density > 0.0)
    }

    /// This changes whenever the ring does.
    fn state_of(&self) -> (u64, usize, u64) {
        (self.taken, self.edits.len(), self.density.to_bits())
    }

    /// Draw `tau` after the present step, if that lies beyond the coming one, on a
    /// copy of this ring that has gone on until it is within its coming step. The
    /// ring itself does not change, and the copy is kept for the next picture.
    fn further_on<R>(
        &self,
        client: &Client,
        tau: f64,
        draw: impl FnOnce(&Self, f64) -> R,
    ) -> Option<R> {
        let steps = self.steps_ahead(tau);
        if steps == 0 {
            return None;
        }
        let (of, kind) = (self.state_of(), self.kind());
        let to = self.step + steps;
        let mut kept = self.other();
        kept.take_if(|a| a.kind != kind);
        let a = kept.get_or_insert_with(|| Ahead {
            ring: Box::new(self.twin(client)),
            of: (u64::MAX, 0, 0),
            kind,
            bytes: self.ahead_bytes(),
        });
        if a.of != of || a.ring.step > to {
            a.ring.become_like(client, self);
            a.of = of;
        }
        // At the last step that the clock can count it stays where it is.
        while a.ring.step < to && a.ring.try_advance(client, 1).is_ok() {}
        a.ring.draw_finely(self.draws_finely());
        let rest = tau - (a.ring.step - self.step) as f64 * self.dt;
        let before = a.ring.pictures();
        let drawn = draw(&a.ring, rest.clamp(0.0, 0.999_999 * self.dt));
        let new = a.ring.pictures() - before;
        self.draws.fetch_add(new, Ordering::Relaxed);
        Some(drawn)
    }

    /// A ring of the same kind with buffers of its own for all that a step changes,
    /// which hold nothing yet.
    fn twin(&self, client: &Client) -> Self {
        let empty = |c: &compact::Chunk| compact::Chunk {
            n: c.n,
            state: client.empty(c.n * 16),
            params: c.params.clone(),
            clock: c.clock.clone(),
            packed: c.packed,
            emin: client.empty(c.n * 4),
            flags: client.empty(c.n * 4),
        };
        let compact = self.compact.as_ref();
        let compact = compact.map(|c| Compact::of(client, c.chunks.iter().map(empty).collect()));
        // A large ring has stand-ins for these.
        let own = |bytes: usize| match compact {
            Some(_) => self.state.clone(),
            None => client.empty(self.n * bytes),
        };
        let (state, emin) = (own(16), own(4));
        let several = self.several.as_ref().map(|s| {
            let plain = s.plain.as_ref().map(|_| {
                let chunk = compact::Chunk {
                    state: state.clone(),
                    emin: emin.clone(),
                    ..self.chunk(client)
                };
                Arc::new(Compact::of_plain(client, chunk))
            });
            let store = compact.as_ref().or(plain.as_deref()).expect("chunks");
            let solid = s.solid.as_ref();
            let solid = solid.map(|_| Arc::new(Solid::new(client, store, !self.is_compact())));
            Several {
                mover: s.mover.clone(),
                marking: s.marking,
                plain,
                ended: Vec::new(),
                solid,
            }
        });
        Self {
            n: self.n,
            dt: self.dt,
            step: self.step,
            two_body: self.two_body,
            edits: Vec::new(),
            encounter_radius: self.encounter_radius,
            close_rule: self.close_rule,
            dispatches: 0,
            state,
            params: self.params.clone(),
            clock: self.clock.clone(),
            diag: own(DIAG_U * 4),
            emin,
            out_pos: own(16),
            out_vel: own(16),
            upload_bytes: 0,
            copy_bytes: 0,
            kernel: None,
            aux: None,
            offs: None,
            trig: None,
            compact,
            several,
            method: self.method,
            density: self.density,
            fine: AtomicBool::new(true),
            between: Mutex::default(),
            ahead: Mutex::default(),
            goes_ahead: AtomicBool::new(false),
            planet: self.planet,
            taken: 0,
            placed: Mutex::default(),
            draws: AtomicU64::new(0),
        }
    }

    /// Copy the state of `of`, whose [`RingSim::twin`] this is.
    fn become_like(&mut self, client: &Client, of: &Self) {
        if let (Some(a), Some(b)) = (&mut self.several, &of.several) {
            a.mover = b.mover.clone();
            a.marking = b.marking;
            a.ended.clear();
        }
        self.density = of.density;
        for ((from, words), (to, _)) in of.changing().iter().zip(&self.changing()) {
            self.copy(client, from, to, *words);
        }
        self.put(
            of.step,
            of.two_body,
            &of.edits,
            of.encounter_radius,
            of.close_rule,
        );
    }

    /// The coming step, for drawing it `tau` after the present one. `None` if the
    /// quick way is enough, and for a ring with solid moons, which has its own.
    fn coming(&self, tau: f64) -> Option<Coming> {
        let fine = self.fine.load(Ordering::Relaxed) && self.kernel.is_none();
        // Beyond the coming step nothing of it holds.
        let within = tau > 0.0 && tau < self.dt;
        if !within || !fine || self.solid().is_some() {
            return None;
        }
        let about = self.steps_about_moons();
        // Without steps about the moons, a step is one part.
        let parts = (!about).then_some(1);
        let (step, dt) = (self.step, self.dt);
        let rows = match self.moons() {
            Some(m) => Rows::follow(&mut m.clone(), step, 1, parts, REACH, |_, _| ()),
            None => {
                let limit = self.encounter_radius;
                Rows::orbit(&self.two_body, limit, dt, step, 1, parts, REACH)
            }
        };
        let shown = self.shown_moons(tau);
        Some(Coming {
            then: rows.within(&shown, self.two_body.gm_central, dt, tau),
            rows,
            shown,
            about,
            marking: self.close_rule == Some(CloseRule::Mark),
            step,
            edits: self.edits.len(),
            dt,
            tau,
        })
    }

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
            close_rule: None,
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
            compact: None,
            several: None,
            method: TracerMethod::Kicks,
            density: 0.0,
            fine: AtomicBool::new(false),
            between: Mutex::default(),
            ahead: Mutex::default(),
            goes_ahead: AtomicBool::new(false),
            planet: PLANET_DISC,
            taken: 0,
            placed: Mutex::default(),
            draws: AtomicU64::new(0),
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
            close_rule: None,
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
            compact: None,
            several: None,
            method: TracerMethod::Kicks,
            density: 0.0,
            fine: AtomicBool::new(false),
            between: Mutex::default(),
            ahead: Mutex::default(),
            goes_ahead: AtomicBool::new(false),
            planet: PLANET_DISC,
            taken: 0,
            placed: Mutex::default(),
            draws: AtomicU64::new(0),
        };
        sim.dispatch(client, 0);
        Ok(sim)
    }

    /// Persistent device bytes per tracer for the stepping state: state,
    /// params, clock, diagnostics, encounter minimum, drawable outputs and
    /// any candidate extras.
    pub fn bytes_per_tracer(&self) -> usize {
        if self.is_compact() {
            return compact::BYTES_PER_TRACER;
        }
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
            moved_to: None,
        });
        Ok(())
    }

    /// Every moon, once there may be several (ADR-040).
    pub fn moons(&self) -> Option<&Moons> {
        self.several.as_ref()?.moons()
    }

    /// The moons at `tau` past the present step, for drawing. In a run with
    /// one moon it is number 0.
    pub fn shown_moons(&self, tau: f64) -> Vec<Moon> {
        let one = &self.two_body;
        let ahead = self.time() + tau;
        match self.moons() {
            Some(m) => m.ahead(tau),
            None => vec![Moon {
                id: 0,
                gm: self.moon_gm(),
                r: self.moon_relative(ahead),
                v: one.orbit.state(ahead - one.epoch).expect("bound orbit").1,
            }],
        }
    }

    /// What moons that hit something leave to draw at `tau` past the present
    /// step. `None` if none did.
    pub fn shown_impacts(&self, tau: f64) -> Option<Moons> {
        let then = self.moons()?.at(tau);
        (!then.impacts.is_empty()).then_some(then)
    }

    /// From now on these moons pull on each other and on the tracers, and
    /// tracers that pass close to any of them are marked. Tracers marked so far
    /// stay marked.
    pub fn hand_over(&mut self, client: &Client, list: Vec<Moon>) -> Result<(), GpuWhError> {
        let mut moons = Moons::new(self.two_body.gm_central, self.dt, list);
        moons.discs.planet = self.planet;
        self.take_several(client, Mover::Moons(moons), true)?;
        self.close_rule = Some(CloseRule::Mark);
        Ok(())
    }

    /// Tests only: step the one moon's ring with the kernel for several.
    #[doc(hidden)]
    pub fn use_moons_kernel(&mut self, client: &Client) {
        let mover = Mover::OneMoon(self.two_body);
        self.take_several(client, mover, self.moon_moved())
            .expect("the shipped kernel");
    }

    /// Step particles by `method` once a moon is moved or others join. Not once
    /// that has happened, except before the first step.
    pub fn set_method(&mut self, client: &Client, method: TracerMethod) -> Result<(), GpuWhError> {
        let why = if method == self.method {
            return Ok(());
        } else if self.kernel.is_some() {
            "a candidate kernel knows no other method"
        } else if self.moon_moved() && self.step > 0 {
            "a moon has been moved already"
        } else {
            self.method = method;
            self.fit_solid(client);
            return Ok(());
        };
        Err(GpuWhError::Setup(why.into()))
    }

    /// Whether particles take steps about the moons once one has been moved.
    /// Whether a step close to a moon follows an exact orbit about it.
    pub fn is_near(&self) -> bool {
        self.method == TracerMethod::AboutMoons
    }

    /// How particles are stepped now, if a moon has been moved or others joined:
    /// before that every method is the same.
    pub fn method_now(&self) -> Option<TracerMethod> {
        self.moon_moved().then_some(self.method)
    }

    /// Whether a moon was pushed from outside 1 ([`is_from_outside`]).
    pub fn pushed_from_outside(&self) -> bool {
        let mut places = self.edits.iter().filter_map(|e| e.moved_to);
        places.any(is_from_outside)
    }

    /// Whether tracers take steps about the moons now.
    pub fn steps_about_moons(&self) -> bool {
        self.is_near() && self.several.is_some()
    }

    /// The one moon has just been moved: from now on tracers step about it, if
    /// they are to.
    pub(crate) fn begin_steps_about(&mut self, client: &Client) -> Result<(), GpuWhError> {
        if !self.is_near() || self.several.is_some() || self.close_rule != Some(CloseRule::Mark) {
            return Ok(());
        }
        self.take_several(client, Mover::OneMoon(self.two_body), true)
    }

    /// Tests and timings only: use the kernel for steps about the moons from now
    /// on, although no moon has moved, or stop using it.
    #[doc(hidden)]
    pub fn use_near_kernel(&mut self, client: &Client, on: bool) {
        self.method = match on {
            true => TracerMethod::AboutMoons,
            false => TracerMethod::Kicks,
        };
        if self.several.is_none() {
            self.use_moons_kernel(client);
        }
    }

    fn take_several(
        &mut self,
        client: &Client,
        mover: Mover,
        marking: bool,
    ) -> Result<(), GpuWhError> {
        if self.kernel.is_some() {
            return Err(GpuWhError::Setup(
                "several moons need the standard kernel".into(),
            ));
        }
        if let Some(s) = &mut self.several {
            // One moved moon was kept here already.
            (s.mover, s.marking) = (mover, marking);
            return Ok(());
        }
        let plain = (!self.is_compact()).then_some(Plain {
            n: self.n,
            state: &self.state,
            params: &self.params,
            clock: &self.clock,
            diag: &self.diag,
            emin: &self.emin,
        });
        self.taken += 1;
        self.several = Some(Several::new(client, mover, marking, plain));
        self.fit_solid(client);
        // From here on closest approaches are counted in another unit.
        self.forget_closest(client);
        Ok(())
    }

    fn forget_closest(&self, client: &Client) {
        for c in &self.store().expect("chunks").chunks {
            compact::fill(client, &c.emin, 0, c.n, f32::MAX.to_bits());
        }
    }

    /// Let what splashes off solid moons hit a ring of this optical depth, or
    /// with 0 pass through it ([`crate::contacts`]).
    pub fn set_density(&mut self, depth: f64) -> Result<(), GpuWhError> {
        if !(0.0..=MOST_DENSE).contains(&depth) {
            return Err(GpuWhError::Setup("the ring cannot be that dense".into()));
        }
        // The zone's room is that of an even ring, and one depth for all of Saturn's
        // would not be the one that Cassini measured.
        if depth > 0.0 && self.planet != PLANET_DISC {
            return Err(GpuWhError::Setup(
                "in Saturn's ring the spray passes through".into(),
            ));
        }
        self.density = depth;
        if let Some(c) = &self.compact {
            c.forget_image();
        }
        if let Some((solid, ..)) = self.solid() {
            match depth > 0.0 {
                true => solid.contacts.forget(),
                false => solid.contacts.end(),
            }
        }
        Ok(())
    }

    pub fn density(&self) -> f64 {
        self.density
    }

    /// Device bytes that this takes at the moment.
    pub fn spray_bytes(&self) -> u64 {
        self.solid().map_or(0, |(solid, ..)| solid.contacts.bytes())
    }

    /// Bring what flies around a ploughing moon to `tau` after the present step, for
    /// the next picture. Returns how many short steps that took, or `None` if there
    /// is nothing of the kind.
    pub fn fly_to(&self, client: &Client, tau: f64) -> Option<u32> {
        let tau = self.within(tau);
        if let Some(done) = self.further_on(client, tau, |r, tau| r.fly_to(client, tau)) {
            return done;
        }
        let (solid, store, moons, from) = self.solid()?;
        solid.up_to(client, store, moons, &from, tau)
    }

    /// Make room in the zone around a ploughing moon for so many percent of an even
    /// ring's particles (validation only).
    pub fn set_zone_room(&self, percent: u32) {
        if let Some((solid, ..)) = self.solid() {
            solid.contacts.room.store(percent, Ordering::Relaxed);
        }
    }

    /// What has happened to each particle since it was last away from a ploughing
    /// moon: see [`crate::contacts`] (validation only).
    pub fn read_fresh(&self, client: &Client) -> Option<Vec<u32>> {
        let (solid, ..) = self.solid()?;
        Some(solid.contacts.read_fresh(client, self.n))
    }

    /// The most tracer-steps that one submission has held since the last call
    /// (validation only).
    pub fn most_work(&self) -> Option<u64> {
        Some(self.store()?.most_work.swap(0, Ordering::Relaxed))
    }

    /// How many particles the zone of a ploughing moon holds, and how many it
    /// could (validation only).
    pub fn zone_count(&self, client: &Client) -> Option<([u32; 2], usize)> {
        self.solid()?.0.contacts.zone_count(client)
    }

    /// Whether particles splash off the moons, once these pull on each other.
    pub fn is_solid(&self) -> bool {
        self.method == TracerMethod::Solid
    }

    /// Draw every particle on its way through the coming step ([`crate::between`]),
    /// for when a step lasts several frames, or the quick way. It costs a large
    /// ring time. A ring with solid moons starts with this on, others without.
    pub fn draw_finely(&self, on: bool) {
        let solid = self.several.as_ref().and_then(|s| s.solid.as_ref());
        for fine in [Some(&self.fine), solid.map(|s| &s.fine)] {
            let was = fine.map(|f| f.swap(on, Ordering::Relaxed));
            if let (Some(c), true) = (&self.compact, was == Some(!on)) {
                c.forget_image();
            }
        }
    }

    /// Whether that is so.
    pub fn draws_finely(&self) -> bool {
        let solid = self.several.as_ref().and_then(|s| s.solid.as_ref());
        solid
            .map_or(&self.fine, |s| &s.fine)
            .load(Ordering::Relaxed)
    }

    /// Whether particles splash off the moons now.
    pub fn splashes(&self) -> bool {
        self.solid().is_some()
    }

    /// The buffers that say which particles have splashed, chunk by chunk.
    pub(crate) fn tilts(&self) -> Option<Vec<Handle>> {
        let (solid, store, ..) = self.solid()?;
        Some(
            solid
                .changing(store, false)
                .into_iter()
                .map(|t| t.0)
                .collect(),
        )
    }

    fn fit_solid(&mut self, client: &Client) {
        self.taken += 1;
        let new = self.is_solid().then(|| {
            let store = self.store()?;
            Some(Arc::new(Solid::new(client, store, !self.is_compact())))
        });
        if let Some(s) = &mut self.several {
            s.solid = new.flatten();
        }
    }

    /// What drawing a ring with solid moons needs. `None` without them.
    fn solid(&self) -> Option<(&Solid, &Compact, &Moons, moons::Start)> {
        let s = self.several.as_ref()?;
        Some((s.solid.as_ref()?, self.store()?, s.moons()?, self.start()))
    }

    /// What to draw a plain ring's sprites from, `tau` after the present step.
    /// `None` for a large ring.
    pub fn sprites(&self, client: &Client, tau: f64) -> Option<Sprites> {
        if self.is_compact() {
            return None;
        }
        let tau = self.within(tau);
        if let Some(to) = self.further_on(client, tau, |r, tau| r.sprites(client, tau)) {
            return to;
        }
        let shows = (
            self.state_of(),
            self.step,
            tau.to_bits(),
            self.draws_finely(),
        );
        let mut placed = self.placed.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, to)) = placed.as_ref().filter(|(s, _)| *s == shows) {
            return Some(to.clone());
        }
        let at = |(pos, vel): (Handle, Handle)| Sprites { pos, vel, tau: 0.0 };
        let to = if let Some((solid, store, moons, from)) = self.solid() {
            at(solid.sprites(client, store, moons, &from, tau)?)
        } else if let Some(now) = self.coming(tau) {
            let mut kept = self.between.lock().unwrap_or_else(PoisonError::into_inner);
            let new = || (client.empty(self.n * 16), client.empty(self.n * 16));
            let to = kept.get_or_insert_with(new).clone();
            self.write_between(client, &now, std::slice::from_ref(&to));
            at(to)
        } else {
            // Nothing to work out.
            return Some(Sprites {
                pos: self.out_pos.clone(),
                vel: self.out_vel.clone(),
                tau,
            });
        };
        self.draws.fetch_add(1, Ordering::Relaxed);
        *placed = Some((shows, to.clone()));
        Some(to)
    }

    fn write_between(&self, client: &Client, now: &Coming, to: &[(Handle, Handle)]) {
        match self.store() {
            Some(c) => between::sprites(client, c.chunks.iter(), now, false, to),
            None => {
                let plain = self.plain_chunk(self.diag.clone());
                between::sprites(client, [&plain].into_iter(), now, true, to);
            }
        }
    }

    /// Every particle as it is drawn `tau` after the present step, if that is not
    /// the quick way (validation only).
    #[allow(clippy::type_complexity)]
    pub fn read_shown(&self, client: &Client, tau: f64) -> Option<(Vec<[f32; 4]>, Vec<[f32; 4]>)> {
        let tau = self.within(tau);
        if let Some(all) = self.further_on(client, tau, |r, tau| r.read_shown(client, tau)) {
            return all;
        }
        if let Some((solid, store, moons, from)) = self.solid() {
            return Some(solid.read_outputs(client, store, moons, &from, tau));
        }
        if tau == 0.0 && self.draws_finely() {
            return Some(self.read_outputs(client));
        }
        let now = self.coming(tau)?;
        let sizes: Vec<usize> = match self.store() {
            Some(c) => c.chunks.iter().map(|c| c.n).collect(),
            None => vec![self.n],
        };
        let new = |n: &usize| (client.empty(n * 16), client.empty(n * 16));
        let to: Vec<_> = sizes.iter().map(new).collect();
        self.write_between(client, &now, &to);
        let read = |h: &Handle, n: usize| read_f32(client, h, n * 4).as_chunks::<4>().0.to_vec();
        let each = || to.iter().zip(&sizes);
        Some((
            each().flat_map(|(h, n)| read(&h.0, *n)).collect(),
            each().flat_map(|(h, n)| read(&h.1, *n)).collect(),
        ))
    }

    /// How each particle's orbit lies, in a ring with solid moons: 0 for one that
    /// has not hit any (validation only).
    pub fn read_tilts(&self, client: &Client) -> Option<Vec<u32>> {
        let (solid, store, ..) = self.solid()?;
        Some(solid.read_tilts(client, store))
    }

    fn start(&self) -> moons::Start {
        moons::Start {
            step: self.step,
            dt: self.dt,
            encounter_radius: self.encounter_radius,
            edits: self.edits.len(),
            near: self.is_near(),
            depth: self.density,
        }
    }

    /// The chunks of a large ring, or of a plain one with several moons.
    fn store(&self) -> Option<&Compact> {
        let plain = || self.several.as_ref()?.plain.as_deref();
        self.compact.as_ref().or_else(plain)
    }

    /// Change the moons at the present step.
    pub fn change_moons(&mut self, e: &MoonEvent) -> Result<(), &'static str> {
        let Some(Several {
            mover: Mover::Moons(moons),
            ..
        }) = &mut self.several
        else {
            return Err("only one moon so far");
        };
        let (id, moved_to) = match *e {
            MoonEvent::Mass { id, .. } | MoonEvent::Remove { id, .. } => (id, None),
            MoonEvent::Move { id, pos, .. } => (id, Some(pos[0].hypot(pos[1]))),
            MoonEvent::Add { moon, .. }
            | MoonEvent::Left { moon, .. }
            | MoonEvent::Split { moon, .. } => (moon.id, None),
            MoonEvent::HandOver { .. } | MoonEvent::Ended { .. } => return Ok(()),
            MoonEvent::Density { .. } => return Err("that is about the ring"),
        };
        let gm = |m: &Moons| m.get(id).map_or(0.0, |m| m.gm);
        let gm_before = gm(moons);
        moons.change(e)?;
        self.edits.push(Edit {
            step: self.step,
            gm_before,
            gm_after: gm(moons),
            moved_to,
        });
        Ok(())
    }

    /// The moons that ended since the last call.
    pub fn take_ended(&mut self) -> Vec<MoonEvent> {
        let ended = self.several.as_mut().map(|s| &mut s.ended);
        ended.map(std::mem::take).unwrap_or_default()
    }

    /// Step with several moons. `outputs`: also write what a plain ring's
    /// sprites are drawn from.
    fn run_moons(&mut self, client: &Client, batches: &[u64], may_draw: bool, outputs: bool) {
        let from = self.start();
        let mut several = self.several.take().expect("several moons");
        if let Mover::OneMoon(p) = &mut several.mover {
            *p = self.two_body;
        }
        let plain = several.plain.clone();
        let store = self.compact.as_ref().or(plain.as_deref()).expect("chunks");
        let (bytes, dispatches, end) = several.run(client, store, &from, batches, may_draw);
        if plain.is_some() && outputs && dispatches > 0 {
            match (&several.solid, several.moons()) {
                (Some(solid), Some(moons)) => {
                    let to = (self.out_pos.clone(), self.out_vel.clone());
                    let from = moons::Start { step: end, ..from };
                    solid.outputs(client, store, moons, &from, to);
                }
                _ => moons::outputs(client, store, &self.out_pos, &self.out_vel, end),
            }
            self.dispatches += 1;
        }
        self.several = Some(several);
        self.upload_bytes += bytes;
        self.dispatches += dispatches;
        self.step = end;
    }

    /// Bytes that stepping `batches` uploads, once there may be several moons.
    pub(crate) fn moon_upload_bytes(&self, batches: &[u64]) -> Option<u64> {
        let (several, store) = (self.several.as_ref()?, self.store()?);
        let n = store.chunks[0].n;
        Some(several.upload_bytes(n, batches, self.is_near()))
    }

    /// Compile the kernel for `moons` moons ahead of its first use.
    pub fn prepare_moons(&self, client: &Client, moons: usize) {
        if self.is_solid() {
            let _ = (0..).find(|&form| !self.prepare_solid(client, moons, form, false));
            return;
        }
        self.prepare_others(client, moons, self.is_near(), self.several.is_none());
    }

    /// Those of a ring whose moons are not solid, with orbits `about` them or without.
    /// `first`: also what one needs in which no moon has been moved.
    pub fn prepare_others(&self, client: &Client, moons: usize, about: bool, first: bool) {
        // Before a moon is moved nothing is stepped about it.
        if let Some(c) = &self.compact {
            for draw in [false, true] {
                moons::prepare(client, &c.chunks[0], moons, draw, about);
            }
            let show = |about| {
                between::prepare(client, &c.chunks[0], moons, about, false, c.two_pay());
            };
            show(about);
            if moons == 1 && about && first {
                show(false);
            }
            return;
        }
        let c = self.chunk(client);
        moons::prepare(client, &c, moons, false, about);
        between::prepare(client, &c, moons, about, false, false);
        if moons == 1 && first {
            between::prepare(client, &c, moons, false, true, false);
        }
    }

    /// Take the kernels of a large ring that is drawn with `two` writes for each particle,
    /// or of one that is not, however large this one is.
    pub fn stand_for(&mut self, two: bool) {
        if let Some(c) = &mut self.compact {
            c.two = Some(two);
        }
    }

    /// Compile one of the kernels that `moons` solid moons need, ahead of its
    /// first use, or with `dense` that a ring needs in addition which stops the
    /// spray. `false` if there is no number `form`.
    pub fn prepare_solid(&self, client: &Client, moons: usize, form: usize, dense: bool) -> bool {
        use crate::solid;
        if dense {
            let two = self.compact.as_ref().is_some_and(Compact::two_pay);
            return self.prepare_spray(client, moons, two, form);
        }
        if let Some(c) = &self.compact {
            if form == 0 {
                // Until the first throw.
                c.prepare_untouched(client);
            }
            return solid::prepare(client, &c.chunks[0], moons, c.two_pay(), form, false);
        }
        let chunk = self.chunk(client);
        if form == 0 {
            let plain = Some((self.chunk(client), &self.diag));
            moons::prepare_move(client, plain, [&self.out_pos, &self.out_vel]);
            // Until the first throw.
            between::prepare(client, &chunk, 1, false, true, false);
        }
        solid::prepare(client, &chunk, moons, false, form, false)
    }

    /// Those in addition, with `two` for a large ring that is drawn with two writes for
    /// each particle.
    pub(crate) fn prepare_spray(
        &self,
        client: &Client,
        moons: usize,
        two: bool,
        form: usize,
    ) -> bool {
        match &self.compact {
            Some(c) => contacts::prepare(client, &c.chunks[0], moons, two, form),
            None => contacts::prepare(client, &self.chunk(client), moons, false, form),
        }
    }

    /// A plain ring's buffers as a chunk, with empty diagnostics.
    fn chunk(&self, client: &Client) -> compact::Chunk {
        self.plain_chunk(client.empty(self.n * 4))
    }

    fn plain_chunk(&self, flags: Handle) -> compact::Chunk {
        compact::Chunk {
            n: self.n,
            state: self.state.clone(),
            params: self.params.clone(),
            clock: self.clock.clone(),
            packed: false,
            emin: self.emin.clone(),
            flags,
        }
    }

    /// Whether the moon has been moved in this run, or others have joined it.
    pub fn moon_moved(&self) -> bool {
        self.close_rule.is_some()
    }

    /// What happens to close tracers, once the moon has been moved.
    pub fn close_rule(&self) -> Option<CloseRule> {
        self.close_rule
    }

    /// The distance from the planet at which the encounter radius takes the
    /// moon's Hill radius: where the moon is now, or as the rule in force
    /// says ([`CloseRule::hill_distance`]).
    pub fn hill_distance(&self) -> f64 {
        let present = self.moon_relative(self.time()).norm();
        let o = &self.two_body.orbit;
        self.close_rule
            .map_or(present, |rule| rule.hill_distance(present, o.a, o.e))
    }

    /// Place the moon at `r` moving at `v`, both relative to the planet, at
    /// the current step boundary. Tracer states are untouched, but from now on
    /// `rule` applies to tracers that pass within the encounter radius. The
    /// caller sets that radius for the new orbit and then calls
    /// [`RingSim::reset_closest`].
    pub fn move_moon(&mut self, r: Vec3, v: Vec3, rule: CloseRule) -> Result<(), GpuWhError> {
        if self.kernel.is_some() {
            return Err(GpuWhError::Setup(
                "the moon cannot be moved with a candidate kernel".into(),
            ));
        }
        self.two_body = self
            .two_body
            .with_relative(self.time(), r, v)
            .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        let gm = self.moon_gm();
        self.edits.push(Edit {
            step: self.step,
            gm_before: gm,
            gm_after: gm,
            moved_to: Some(r.norm()),
        });
        self.close_rule = Some(rule);
        Ok(())
    }

    /// After a move, start the closest approaches again for a changed moon.
    /// The old limit was already applied after the last batch. Does nothing
    /// before the first move, so runs without one are unchanged.
    pub fn reset_closest(&mut self, client: &Client) {
        if !self.moon_moved() {
            return;
        }
        // Kernels that take moons in rows keep it in marking distances, have
        // marked whoever came close, and count the present distance themselves.
        if let Some(s) = &self.several {
            if let Mover::OneMoon(_) = s.mover {
                self.forget_closest(client);
            }
            return;
        }
        let moon = self.moon_relative(self.time());
        let limit = self.encounter_radius;
        if let Some(c) = &self.compact {
            let at = [moon.x as f32, moon.y as f32];
            c.reset_closest(client, at, self.step, limit as f32);
            self.dispatches += c.chunk_count();
            return;
        }
        reset_closest::launch(
            client,
            CubeCount::Static((self.n as u32).div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.state, self.n * 4),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
            arg(&self.emin, self.n),
            self.n as u32,
            self.step as u32,
            moon.x as f32,
            moon.y as f32,
            limit as f32,
        );
        self.dispatches += 1;
    }

    /// Compile what the first moon move needs, so that throwing the moon does
    /// not stall a frame. Launched over no tracers: nothing is written.
    pub fn prepare_move(&self, client: &Client) {
        let one = || (CubeCount::Static(1, 1, 1), CubeDim::new_1d(CUBE));
        let (groups, dim) = one();
        if self.method != TracerMethod::Kicks {
            let plain = (!self.is_compact()).then(|| (self.chunk(client), &self.diag));
            return moons::prepare_move(client, plain, [&self.out_pos, &self.out_vel]);
        }
        if let Some(c) = &self.compact {
            return c.prepare_move(client);
        }
        let state = || arg(&self.state, self.n * 4);
        let emin = || arg(&self.emin, self.n);
        reset_closest::launch(
            client,
            groups,
            dim,
            state(),
            arg(&self.params, self.n * 4),
            arg(&self.clock, self.n * 2),
            emin(),
            0,
            0,
            0.0,
            0.0,
            0.0,
        );
        let (groups, dim) = one();
        mark_close::launch(
            client,
            groups,
            dim,
            state(),
            arg(&self.diag, self.n * DIAG_U),
            emin(),
            arg(&self.out_pos, self.n * 4),
            arg(&self.out_vel, self.n * 4),
            0,
            0.0,
            f32::NAN,
        );
    }

    /// Apply the rule in force to tracers that have passed close.
    fn apply_close_rule(&mut self, client: &Client) {
        let Some(rule) = self.close_rule else { return };
        let groups = CubeCount::Static((self.n as u32).div_ceil(CUBE), 1, 1);
        let dim = CubeDim::new_1d(CUBE);
        let state = arg(&self.state, self.n * 4);
        let diag = arg(&self.diag, self.n * DIAG_U);
        let emin = arg(&self.emin, self.n);
        let pos = arg(&self.out_pos, self.n * 4);
        let vel = arg(&self.out_vel, self.n * 4);
        let (n, limit) = (self.n as u32, self.encounter_radius as f32);
        let launch = match rule {
            CloseRule::Remove => remove_close::launch,
            CloseRule::Mark => mark_close::launch,
        };
        launch(
            client,
            groups,
            dim,
            state,
            diag,
            emin,
            pos,
            vel,
            n,
            limit,
            f32::NAN,
        );
        self.dispatches += 1;
    }

    /// Advance `steps` physics steps in as few dispatches as the 2³² step
    /// wrap allows. Results are identical to one long run up to f32
    /// rounding of the split half kicks. Panics, before changing anything,
    /// on a request [`RingSim::try_advance`] refuses.
    pub fn advance(&mut self, client: &Client, steps: u64) {
        self.try_advance(client, steps).expect("RingSim::advance");
    }

    /// [`RingSim::advance`], refusing with [`GpuWhError::Clock`] and no
    /// change (no dispatch, upload or counter) when the request would pass
    /// the last supported tick (EXP-050; `cosmos_core::replay::check_limit`).
    pub fn try_advance(&mut self, client: &Client, steps: u64) -> Result<(), GpuWhError> {
        self.check_request(steps)?;
        self.taken += 1;
        if self.several.is_some() {
            self.run_moons(client, &[steps], true, true);
            return Ok(());
        }
        if self.is_compact() {
            self.run_compact(client, &[steps], true);
            return Ok(());
        }
        let mut left = steps;
        while left > 0 {
            let lo = self.step % (1 << 32);
            let room = (1u64 << 32) - lo;
            let now = left.min(room).min(u32::MAX as u64 / 2);
            self.dispatch(client, now);
            left -= now;
        }
        if steps > 0 {
            self.apply_close_rule(client);
        }
        Ok(())
    }

    /// Step a large ring through `batches`, which includes the rule for close
    /// tracers. The step clock's limit keeps every tick below 2³².
    fn run_compact(&mut self, client: &Client, batches: &[u64], may_draw: bool) {
        let pass = self.pass();
        let Some(c) = &self.compact else { return };
        let (bytes, dispatches) = c.run(client, &pass, batches, may_draw);
        self.upload_bytes += bytes;
        self.dispatches += dispatches;
        self.step += batches.iter().sum::<u64>();
    }

    /// For the harnesses that work on a plain ring's own buffers.
    fn assert_plain(&self) {
        assert!(!self.is_compact(), "not available for large rings");
    }

    /// EXP-050: validate a whole request of `total` steps from the current
    /// step before any of it runs.
    fn check_request(&self, total: u64) -> Result<u64, GpuWhError> {
        cosmos_core::replay::check_limit(self.step, total)
            .map_err(|e| GpuWhError::Clock(e.to_string()))
    }

    fn dispatch(&mut self, client: &Client, steps: u64) {
        self.assert_plain();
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
    /// of every batch) before any batch runs (EXP-050).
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
        self.taken += 1;
        if self.several.is_some() {
            let outputs = draw_last || !mode.skip_draw;
            self.run_moons(client, batches, draw_last, outputs);
            return;
        }
        if self.is_compact() {
            // One window, fused, drawn at most once, whatever the mode.
            self.run_compact(client, batches, draw_last);
            return;
        }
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
            self.apply_close_rule(client);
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
        self.assert_plain();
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
            self.dt as f32,
            r2,
            f32::NAN,
            draw,
        );
        self.dispatches += 1;
    }

    fn copy(&mut self, client: &Client, src: &Handle, dst: &Handle, words: usize) {
        if self.is_compact() {
            compact::copy(client, src, dst, words);
            self.copy_bytes += words as u64 * 4;
            return;
        }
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

    /// The mutable buffers: state, diagnostics, encounter minimum and drawable
    /// outputs, or for a large ring each chunk's state, encounter minimum and
    /// packed diagnostics.
    fn changing(&self) -> Vec<(Handle, usize)> {
        if let Some(c) = self.store() {
            let mut all = c.changing();
            if !self.is_compact() {
                all.push((self.out_pos.clone(), self.n * 4));
                all.push((self.out_vel.clone(), self.n * 4));
            }
            if let Some((solid, store, ..)) = self.solid() {
                all.extend(solid.changing(store, self.density > 0.0));
            }
            return all;
        }
        vec![
            (self.state.clone(), self.n * 4),
            (self.diag.clone(), self.n * DIAG_U),
            (self.emin.clone(), self.n),
            (self.out_pos.clone(), self.n * 4),
            (self.out_vel.clone(), self.n * 4),
        ]
    }

    /// Copy every mutable buffer (state, diagnostics, encounter minimum,
    /// drawable outputs) and the CPU fields at the current step
    /// (EXP-047 B and C). `None` for a candidate kernel, whose extra
    /// buffers are not covered.
    pub fn snapshot(&mut self, client: &Client) -> Option<Snapshot> {
        if self.kernel.is_some() {
            return None;
        }
        let mut bufs = Vec::new();
        for (src, words) in self.changing() {
            let to = client.empty(words * 4);
            self.copy(client, &src, &to, words);
            bufs.push((to, words));
        }
        Some(Snapshot {
            bufs,
            step: self.step,
            two_body: self.two_body,
            edits: self.edits.clone(),
            encounter_radius: self.encounter_radius,
            close_rule: self.close_rule,
            several: self.several.clone(),
            density: self.density,
        })
    }

    /// Restore a [`Snapshot`] of this ring by device copies. Counters
    /// (dispatches, uploads, copies) keep counting.
    pub fn restore(&mut self, client: &Client, s: &Snapshot) {
        // While it is still there: at the start of a run there are no several moons.
        if s.density == 0.0
            && let Some((solid, ..)) = self.solid()
        {
            solid.contacts.end();
        }
        // First, because they decide which buffers are live.
        self.several.clone_from(&s.several);
        self.density = s.density;
        let live = self.changing();
        assert_eq!(live.len(), s.bufs.len(), "a snapshot of another ring");
        for ((from, had), (to, words)) in s.bufs.iter().zip(&live) {
            assert_eq!(had, words, "a snapshot of another ring");
            self.copy(client, from, to, *words);
        }
        self.put(
            s.step,
            s.two_body,
            &s.edits,
            s.encounter_radius,
            s.close_rule,
        );
    }

    /// Give up the pictures of a large ring and its copy that goes ahead.
    pub(crate) fn let_pictures_go(&self, client: &Client) {
        self.drop_ahead(client);
        if let Some(c) = &self.compact {
            c.drop_image();
        }
    }

    /// Do `does` with every buffer that a large ring keeps, and those of its saved
    /// `start`: always the same in the same order.
    pub(crate) fn with_buffers<R>(
        &mut self,
        start: Option<&mut Snapshot>,
        does: impl FnOnce(Vec<&mut Handle>) -> R,
    ) -> R {
        let mut start = start;
        // Both know the same tilts, and only one of them can hand them out.
        let same = match (
            tilts(&self.several),
            start.as_ref().map(|s| tilts(&s.several)),
        ) {
            (Some(a), Some(Some(b))) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if let Some(s) = start.as_mut().filter(|_| same)
            && let Some(several) = &mut s.several
        {
            several.solid = None;
        }
        let done = {
            let chunks = self.compact.iter_mut().flat_map(|c| &mut c.chunks);
            let mut all: Vec<&mut Handle> = chunks.flat_map(|c| c.buffers()).collect();
            let own = self.several.as_mut();
            let (bufs, other) = match start.as_mut() {
                Some(s) => (Some(&mut s.bufs), s.several.as_mut()),
                None => (None, None),
            };
            for several in [own, other].into_iter().flatten() {
                if let Some(solid) = &mut several.solid {
                    let solid = Arc::get_mut(solid).expect("nobody else has them");
                    all.extend(solid.buffers());
                }
            }
            all.extend(bufs.into_iter().flatten().map(|b| &mut b.0));
            does(all)
        };
        if let Some(s) = start.filter(|_| same)
            && let Some(several) = &mut s.several
        {
            several.solid = tilts(&self.several).cloned();
        }
        done
    }

    /// The buffers, the moons and the density are those of this step now.
    fn put(
        &mut self,
        step: u64,
        two_body: TwoBody,
        edits: &[Edit],
        encounter_radius: f64,
        close_rule: Option<CloseRule>,
    ) {
        if let Some(c) = &self.compact {
            c.forget_image();
        }
        self.taken += 1;
        self.step = step;
        self.two_body = two_body;
        self.edits = edits.to_vec();
        self.encounter_radius = encounter_radius;
        self.close_rule = close_rule;
        if let Some((solid, ..)) = self.solid() {
            match self.density > 0.0 {
                true => solid.contacts.restored(),
                false => solid.contacts.end(),
            }
        }
    }

    /// Device bytes a [`Snapshot`] of this ring holds.
    pub fn snapshot_bytes(&self) -> u64 {
        self.changing().iter().map(|(_, w)| *w as u64 * 4).sum()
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
        self.checksum_of(client, &self.changing())
    }

    /// Verification test only (EXP-047 V5): flip bit `bit` of word 0 of
    /// buffer `buf` (0 state, 1 diagnostics, 2 encounter minimum, 3–4
    /// outputs) of a stored snapshot.
    pub fn corrupt_snapshot_word(&self, client: &Client, s: &Snapshot, buf: usize, bit: u32) {
        let w0 = read_u32(client, &s.bufs[buf].0, 1)[0] ^ (1u32 << (bit % 32));
        let one = upload_u32(client, &[w0]);
        copy_words::launch(
            client,
            CubeCount::Static(1, 1, 1),
            CubeDim::new_1d(WORD_CUBE),
            arg(&one, 1),
            arg(&s.bufs[buf].0, 1),
            1u32,
        );
    }

    fn checksum_of(&self, client: &Client, bufs: &[(Handle, usize)]) -> u64 {
        let mut h = cosmos_core::hash::StableHasher::default();
        for (buf, words) in bufs {
            let sums = upload_u32(client, &[0u32, 0u32]);
            let groups = (*words as u32).div_ceil(WORD_CUBE).min(256);
            let stride = groups * WORD_CUBE;
            checksum_words::launch(
                client,
                CubeCount::Static(groups, 1, 1),
                CubeDim::new_1d(WORD_CUBE),
                arg(buf, *words),
                arg(&sums, 2),
                *words as u32,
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
        if let Some(c) = self.store() {
            let t = c.totals(client);
            let of = |rule, count| {
                if self.close_rule == Some(rule) {
                    count
                } else {
                    0
                }
            };
            return Summary {
                newton_failures: t.failed,
                failed_tracers: t.failed,
                non_finite_tracers: t.non_finite,
                encounter_steps: t.encounter_steps,
                encounter_tracers: t.met,
                newton_max: t.newton_max,
                min_moon_distance: match self.several.as_ref().map(|s| &s.mover) {
                    _ if t.closest == f32::MAX => f64::INFINITY,
                    None => t.closest as f64,
                    Some(Mover::OneMoon(_)) => (t.closest as f64).sqrt() * self.encounter_radius,
                    // With several moons it is not kept as a distance.
                    Some(Mover::Moons(_)) => f64::INFINITY,
                },
                close_rule: self.close_rule,
                removed_tracers: of(CloseRule::Remove, t.marked),
                marked_tracers: of(CloseRule::Mark, t.marked),
                lost_tracers: of(CloseRule::Mark, t.lost),
            };
        }
        let count = self.n as u32;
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
        let r = Self::reduce(client, rec, count);
        let mut marks = [0u32; 8];
        if self.close_rule == Some(CloseRule::Mark) {
            let rec = client.empty(self.n * 32);
            mark_records::launch(
                client,
                CubeCount::Static(count.div_ceil(REDUCE), 1, 1),
                CubeDim::new_1d(REDUCE),
                arg(&self.diag, self.n * DIAG_U),
                arg(&rec, self.n * 8),
                count,
            );
            marks = Self::reduce(client, rec, count);
        }
        let removed = self.close_rule == Some(CloseRule::Remove);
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
            close_rule: self.close_rule,
            removed_tracers: if removed { r[7] as u64 } else { 0 },
            marked_tracers: marks[0] as u64,
            lost_tracers: marks[1] as u64,
        }
    }

    /// Reduce `count` records to one ([`reduce_records`]) and read it back.
    fn reduce(client: &Client, rec: Handle, mut count: u32) -> [u32; 8] {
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
        std::array::from_fn(|k| r[k])
    }

    /// Encounter harness: flag tracers among the first `n` within `r_flag`
    /// of the moon at the current step, and read back their count and
    /// indices (EXP-037 P3/P4). This read is the per-step synchronization.
    pub fn flag_compact(&self, client: &Client, r_flag: f64, n: usize) -> Vec<u32> {
        self.assert_plain();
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
        self.assert_plain();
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
        self.assert_plain();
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
        self.assert_plain();
        let d = read_u32(client, &self.diag, self.n * DIAG_U);
        d.chunks(DIAG_U).map(|c| c[6] as u64).sum()
    }

    /// Do `each` for the state and parameter buffers with their tracer count,
    /// in order: once, or for each chunk of a large ring.
    pub(crate) fn for_parts(&self, client: &Client, mut each: impl FnMut(&Handle, &Handle, usize)) {
        match &self.compact {
            Some(c) => c.for_parts(client, each),
            None => each(&self.state, &self.params, self.n),
        }
    }

    /// Per-tracer parameters (r₀, v_c, h, 0) (validation only).
    pub fn read_params(&self, client: &Client) -> Vec<[f32; 4]> {
        if let Some(c) = &self.compact {
            return c.read_params(client);
        }
        let s = read_f32(client, &self.params, self.n * 4);
        s.as_chunks::<4>().0.to_vec()
    }

    /// Raw polar state (δr, u, w, φ) per tracer (validation only).
    pub fn read_state(&self, client: &Client) -> Vec<[f32; 4]> {
        if let Some(c) = &self.compact {
            return c.read_state(client);
        }
        let s = read_f32(client, &self.state, self.n * 4);
        s.as_chunks::<4>().0.to_vec()
    }

    /// Full drawable state (validation only — never on the render path).
    pub fn read_outputs(&self, client: &Client) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        if let Some((solid, store, moons, from)) = self.solid() {
            return solid.read_outputs(client, store, moons, &from, 0.0);
        }
        if let Some(c) = &self.compact {
            return c.read_outputs(client, &self.pass());
        }
        let p = read_f32(client, &self.out_pos, self.n * 4);
        let v = read_f32(client, &self.out_vel, self.n * 4);
        (p.as_chunks::<4>().0.to_vec(), v.as_chunks::<4>().0.to_vec())
    }

    /// Raw per-tracer diagnostics, [`DIAG_U`] words each: Newton iteration
    /// sum, worst iteration count, failures, encounter steps, first
    /// encounter step (u32, `u32::MAX` = none), the non-finite flag, polynomial
    /// fallbacks (X-D only), and after a move whether the tracer was removed
    /// (1), or marked (1) or lost (2).
    /// Blocking readback; verification and instrumentation only.
    pub fn read_diag(&self, client: &Client) -> Vec<u32> {
        if let Some(c) = self.store() {
            return c.read_diag(client);
        }
        read_u32(client, &self.diag, self.n * DIAG_U)
    }

    /// EXP-050 G1: move a fresh ring's clock to step `s0` and rewrite the
    /// drawable outputs there with a zero-step dispatch (validation builds
    /// only), so the real limit can be tested without 2³² steps.
    #[cfg(feature = "validation")]
    #[doc(hidden)]
    pub fn place_for_validation(&mut self, client: &Client, s0: u64) {
        assert!(
            self.step == 0 && self.edits.is_empty(),
            "place a fresh ring only"
        );
        assert!(s0 <= cosmos_core::replay::LAST_SUPPORTED_TICK);
        self.step = s0;
        if !self.is_compact() {
            self.dispatch(client, 0);
        }
    }

    /// Per-tracer closest approach to the moon (blocking readback). With
    /// several moons: the smallest (distance / marking distance)² to any.
    pub fn read_enc_min(&self, client: &Client) -> Vec<f32> {
        if let Some(c) = &self.compact {
            return c.read_enc_min(client);
        }
        read_f32(client, &self.emin, self.n)
    }
}
