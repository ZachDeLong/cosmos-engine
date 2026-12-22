//! GPU radial histogram of the ring (milestone 2, package D).
//!
//! Implements the binding contract of [`cosmos_reference::profile`]
//! (docs/M2-INTERFACES.md): each tracer's f32 polar radius `r0 * (1 + dr)`
//! is classified against the 301 f32 edges of
//! [`cosmos_reference::profile::bin_edges`] by exact f32 comparisons, so the
//! counts equal the ring-lanes f64 bin rule on that radius bit for bit.
//! Counts are u32 atomics (integer only, no float atomics): per-workgroup in
//! shared memory, then one global add per nonzero counter. The readback is
//! the 303 counters (1,212 bytes); the tracer state stays on the GPU and is
//! never modified.

use crate::context::Client;
use crate::ring::RingSim;
use crate::wh::{arg, read_u32, upload_f32, upload_u32};

use cosmos_reference::profile::{COUNTERS, EDGES, RadialHistogram, bin_edges};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Threads per workgroup for the histogram.
pub const HIST_CUBE: u32 = 256;

/// True if an f32 loaded from memory is NaN or ±∞, by its bit pattern.
#[cube]
fn non_finite_bits(x: f32) -> bool {
    (u32::reinterpret(x) & 2147483647u32) >= 2139095040u32
}

/// Counter of radius `r` against the 301 edges `thr`: bins 0..300, then
/// 300 below, 301 above, 302 non-finite (NaN or ±∞). `bad_input` flags a
/// non-finite `r0` or `dr` as loaded.
///
/// WGSL guarantees no NaN or infinity semantics (contract rule 3). On the
/// RTX 5060 Ti driver a hand-written bit test on the computed product
/// `r0 * (1 + dr)` was folded away (a NaN radius landed in bin 0) although
/// the emitted WGSL was correct, while cubecl's `is_nan`/`is_inf` lowering
/// worked. So the kernel tests the loaded inputs' bits and the product with
/// `is_nan`/`is_inf`; the GPU edge test covers NaN and ±∞ in either input.
#[cube]
fn slot(r: f32, bad_input: bool, thr: &[f32]) -> u32 {
    let mut s = 302u32;
    if !bad_input && !f32::is_nan(r) && !f32::is_inf(r) {
        if r < thr[0] {
            s = 300u32;
        } else if r >= thr[300] {
            s = 301u32;
        } else {
            // Invariant thr[lo] <= r < thr[hi]; 300 bins need 9 halvings.
            let mut lo = 0u32;
            let mut hi = 300u32;
            for _ in 0..9u32 {
                if hi - lo > 1 {
                    let mid = (lo + hi) / 2;
                    if r >= thr[mid as usize] {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
            }
            s = lo;
        }
    }
    s
}

/// The f32 polar radius and whether either input is non-finite.
#[cube]
fn radius(state: &[f32], params: &[f32], i: u32) -> (f32, bool) {
    let b = (i * 4) as usize;
    let r0 = params[b];
    let dr = state[b];
    // Same operation order as `wh_polar`'s drawable radius.
    (
        r0 * (1.0f32 + dr),
        non_finite_bits(r0) || non_finite_bits(dr),
    )
}

/// Histogram of the first `n` tracers into `hist` (303 u32, zeroed).
#[cube(launch)]
pub fn radial_hist(state: &[f32], params: &[f32], thr: &[f32], hist: &[Atomic<u32>], n: u32) {
    let lane = UNIT_POS;
    let sh = Shared::<[Atomic<u32>]>::new_slice(303usize);
    // Zero the 303 shared counters with 256 lanes.
    let mut k = lane;
    while k < 303u32 {
        sh[k as usize].store(0u32);
        k += HIST_CUBE;
    }
    sync_cube();
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let (r, bad) = radius(state, params, i);
        let s = slot(r, bad, thr);
        sh[s as usize].fetch_add(1u32);
    }
    sync_cube();
    let mut j = lane;
    while j < 303u32 {
        let c = sh[j as usize].load();
        if c > 0u32 {
            hist[j as usize].fetch_add(c);
        }
        j += HIST_CUBE;
    }
}

/// Validation only: the slot of every tracer, to compare per tracer with
/// the CPU twin (catches a device computing a different radius).
#[cube(launch)]
pub fn radial_slots(state: &[f32], params: &[f32], thr: &[f32], out: &mut [u32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let (r, bad) = radius(state, params, i);
        out[i as usize] = slot(r, bad, thr);
    }
}

/// One measured profile and the tick it was taken at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileSample {
    pub tick: u64,
    pub hist: RadialHistogram,
}

/// Uploaded edge table; build once per device and reuse.
pub struct Profiler {
    thr: Handle,
}

/// Why a histogram could not be taken.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileError(pub String);

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProfileError {}

impl Profiler {
    pub fn new(client: &Client) -> Self {
        Self {
            thr: upload_f32(client, &bin_edges()),
        }
    }

    fn check(sim: &RingSim) -> Result<(), ProfileError> {
        if sim.kernel.is_some() {
            return Err(ProfileError(
                "the radial profile reads the frozen wh_polar state; candidate kernels store a different layout".into(),
            ));
        }
        if sim.n > u32::MAX as usize {
            return Err(ProfileError("too many tracers for u32 counts".into()));
        }
        Ok(())
    }

    /// Histogram of the current state, tagged with the simulation tick.
    /// Reads back 303 u32.
    pub fn histogram(&self, client: &Client, sim: &RingSim) -> Result<ProfileSample, ProfileError> {
        let hist = self.launch(client, sim)?;
        let c: Vec<u64> = read_u32(client, &hist, COUNTERS)
            .into_iter()
            .map(u64::from)
            .collect();
        Ok(ProfileSample {
            tick: sim.step,
            hist: RadialHistogram::from_counters(&c).expect("303 counters"),
        })
    }

    /// Enqueue the histogram kernel without reading it back (timing and
    /// batching); returns the 303-counter buffer.
    pub fn launch(&self, client: &Client, sim: &RingSim) -> Result<Handle, ProfileError> {
        Self::check(sim)?;
        let hist = upload_u32(client, &[0u32; COUNTERS]);
        sim.for_parts(client, |state, params, n| {
            radial_hist::launch(
                client,
                CubeCount::Static((n as u32).div_ceil(HIST_CUBE), 1, 1),
                CubeDim::new_1d(HIST_CUBE),
                arg(state, n * 4),
                arg(params, n * 4),
                arg(&self.thr, EDGES),
                arg(&hist, COUNTERS),
                n as u32,
            );
        });
        Ok(hist)
    }

    /// Validation only: per-tracer slots (reads back N u32).
    pub fn slots(&self, client: &Client, sim: &RingSim) -> Result<Vec<u32>, ProfileError> {
        Self::check(sim)?;
        let mut slots = Vec::with_capacity(sim.n);
        sim.for_parts(client, |state, params, n| {
            let out = client.empty(n * 4);
            radial_slots::launch(
                client,
                CubeCount::Static((n as u32).div_ceil(HIST_CUBE), 1, 1),
                CubeDim::new_1d(HIST_CUBE),
                arg(state, n * 4),
                arg(params, n * 4),
                arg(&self.thr, EDGES),
                arg(&out, n),
                n as u32,
            );
            slots.extend(read_u32(client, &out, n));
        });
        Ok(slots)
    }
}
