//! Radial profile measurement: the CPU twin of the GPU histogram
//! (MILESTONE-2-PLAN package D).
//!
//! # Binding contract
//!
//! The GPU kernel and this module must produce identical counts from the
//! same read-back state. Both follow these rules exactly:
//!
//! 1. **Radius.** For tracer `i` of the polar `wh_polar` state, the radius is
//!    the f32 value the kernel draws: `rho = r0 * (1.0 + dr)`, evaluated in
//!    f32 in that order ([`polar_radius`]), where `dr = state[4i]` and
//!    `r0 = params[4i]`. No square root, division or transcendental is
//!    involved, and the two operations are correctly rounded on both sides.
//! 2. **Bin.** The bin of a finite `rho` is
//!    [`lanes::bin_of`]`(rho as f64)`: the protocol's 300 bins of width 0.001
//!    over `[0.55, 0.85)`. A kernel cannot evaluate that in f64, so it uses
//!    [`bin_edges`] instead: 301 increasing f32 values with
//!    `bin_of(rho as f64) == Some(i)` exactly when
//!    `edges[i] <= rho < edges[i + 1]`. Only f32 comparisons against this
//!    table decide a bin; any arithmetic guess must be corrected by them.
//! 3. **Out of range.** A finite `rho < edges[0]` counts as `below`, a finite
//!    `rho >= edges[300]` as `above`, and a NaN or infinite `rho` as
//!    `non_finite`. `bins + below + above + non_finite = N` always. A kernel
//!    should detect non-finite values from the bit pattern (all exponent
//!    bits set): WGSL does not guarantee NaN or infinity semantics.
//! 4. **Output.** 303 integer counters in this order: the 300 bins, then
//!    `below`, `above`, `non_finite` (1,212 bytes as u32). Integer atomics
//!    only. Counts do not depend on tracer order or workgroup layout.
//!
//! The f64 analysis in [`lanes::radial_counts`] bins planet-centred f64
//! positions through `sqrt(x² + y²)`. On the f32 radius it agrees with this
//! module bin for bin (`radial_counts` of `(rho as f64, 0, 0)`; tested
//! below). Binning the drawable f32 Cartesian outputs instead can move a
//! tracer that lies within a few f32 ulps of an edge, so it is not part of
//! the contract.

use crate::lanes::{self, BINS};

/// Number of bin edges.
pub const EDGES: usize = BINS + 1;
/// Counters in the measured output: bins, below, above, non-finite.
pub const COUNTERS: usize = BINS + 3;

/// The radius the `wh_polar` kernel draws for a tracer, in f32.
#[inline]
pub fn polar_radius(r0: f32, dr: f32) -> f32 {
    r0 * (1.0 + dr)
}

/// Where a finite f32 radius falls: −1 below the range, `BINS` above it,
/// otherwise its bin. Non-decreasing in `rho`.
fn key(rho: f32) -> i64 {
    let r = rho as f64;
    if r < lanes::R_MIN {
        -1
    } else {
        match lanes::bin_of(r) {
            Some(b) => b as i64,
            None => BINS as i64,
        }
    }
}

/// The binding edge table: `edges[i]` is the smallest f32 whose key is at
/// least `i` (bin `i`, or "above" for `i == BINS`).
pub fn bin_edges() -> [f32; EDGES] {
    let mut e = [0.0f32; EDGES];
    for (i, edge) in e.iter_mut().enumerate() {
        let i = i as i64;
        let mut x = (lanes::R_MIN + i as f64 * lanes::BIN) as f32;
        while key(x) >= i {
            x = x.next_down();
        }
        while key(x) < i {
            x = x.next_up();
        }
        *edge = x;
    }
    e
}

/// Integer radial profile of one state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadialHistogram {
    /// Counts per bin, `lanes::BINS` of them.
    pub bins: Vec<u64>,
    pub below: u64,
    pub above: u64,
    pub non_finite: u64,
}

impl RadialHistogram {
    pub fn empty() -> Self {
        Self {
            bins: vec![0; BINS],
            below: 0,
            above: 0,
            non_finite: 0,
        }
    }

    /// Tracers counted, in and out of range.
    pub fn total(&self) -> u64 {
        self.bins.iter().sum::<u64>() + self.out_of_range()
    }

    pub fn out_of_range(&self) -> u64 {
        self.below + self.above + self.non_finite
    }

    /// The 303 counters in contract order.
    pub fn counters(&self) -> Vec<u64> {
        let mut c = self.bins.clone();
        c.extend([self.below, self.above, self.non_finite]);
        c
    }

    /// Rebuild from contract-order counters (for example a GPU readback).
    pub fn from_counters(c: &[u64]) -> Option<Self> {
        if c.len() != COUNTERS {
            return None;
        }
        Some(Self {
            bins: c[..BINS].to_vec(),
            below: c[BINS],
            above: c[BINS + 1],
            non_finite: c[BINS + 2],
        })
    }

    fn add(&mut self, rho: f32) {
        if !rho.is_finite() {
            self.non_finite += 1;
        } else {
            match key(rho) {
                -1 => self.below += 1,
                k if k == BINS as i64 => self.above += 1,
                k => self.bins[k as usize] += 1,
            }
        }
    }
}

/// Histogram of f32 radii, binned by the f64 definition.
pub fn histogram(radii: impl IntoIterator<Item = f32>) -> RadialHistogram {
    let mut h = RadialHistogram::empty();
    for rho in radii {
        h.add(rho);
    }
    h
}

/// The kernel's per-tracer `r0` (`params[4i]`) as `polar_init` computes it:
/// the initial planet-centred radius rounded to f32. A GPU test should
/// still compare against a parameter readback rather than rely on this.
pub fn polar_r0(wh: &crate::wh::WhTracers) -> Vec<f32> {
    wh.r.iter().map(|r| r.norm() as f32).collect()
}

/// Histogram of a read-back polar state: `r0` from the kernel parameters and
/// `dr` from the state, one per tracer in the same order.
pub fn histogram_polar(r0: &[f32], dr: &[f32]) -> RadialHistogram {
    assert_eq!(r0.len(), dr.len(), "one r0 and one dr per tracer");
    histogram(r0.iter().zip(dr).map(|(&a, &d)| polar_radius(a, d)))
}

/// Histogram by edge-table comparisons only, as a kernel computes it. Must
/// equal [`histogram`] for every input.
pub fn histogram_by_edges(
    edges: &[f32; EDGES],
    radii: impl IntoIterator<Item = f32>,
) -> RadialHistogram {
    let mut h = RadialHistogram::empty();
    for rho in radii {
        if !rho.is_finite() {
            h.non_finite += 1;
        } else if rho < edges[0] {
            h.below += 1;
        } else if rho >= edges[BINS] {
            h.above += 1;
        } else {
            // Largest i with edges[i] <= rho.
            let i = edges.partition_point(|&e| e <= rho) - 1;
            h.bins[i] += 1;
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::Vec3;

    #[test]
    fn edges_are_strictly_increasing_and_bracket_their_bins() {
        let e = bin_edges();
        assert!(e.windows(2).all(|w| w[0] < w[1]));
        for (i, &x) in e.iter().enumerate() {
            assert_eq!(key(x), i as i64, "edge {i}");
            assert_eq!(key(x.next_down()), i as i64 - 1, "below edge {i}");
        }
        assert_eq!(lanes::bin_of(e[0] as f64), Some(0));
        assert_eq!(lanes::bin_of(e[0].next_down() as f64), None);
        assert_eq!(lanes::bin_of(e[BINS] as f64), None);
        assert_eq!(lanes::bin_of(e[BINS].next_down() as f64), Some(BINS - 1));
    }

    /// Every f32 in [0.5, 1) (2²³ values) and a spread of out-of-range and
    /// non-finite values bin the same by the f64 definition and by the table.
    #[test]
    fn edge_table_matches_f64_binning_for_every_f32_near_the_ring() {
        let e = bin_edges();
        let mut radii: Vec<f32> = (0.5f32.to_bits()..1.0f32.to_bits())
            .map(f32::from_bits)
            .collect();
        radii.extend([
            0.0,
            -0.0,
            -0.6,
            0.1,
            2.0,
            f32::MAX,
            f32::MIN_POSITIVE,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ]);
        let a = histogram(radii.iter().copied());
        let b = histogram_by_edges(&e, radii.iter().copied());
        assert_eq!(a, b);
        assert_eq!(a.total(), radii.len() as u64);
        assert_eq!(a.non_finite, 3);
    }

    #[test]
    fn agrees_with_the_protocol_f64_binning_on_the_f32_radius() {
        let e = bin_edges();
        // Each edge and its f32 neighbours, plus a uniform sweep.
        let mut radii = Vec::new();
        for &x in &e {
            radii.extend([x.next_down(), x, x.next_up()]);
        }
        radii.extend((0..20_000).map(|k| 0.54 + 0.32 * k as f32 / 20_000.0));
        let h = histogram(radii.iter().copied());
        let f64_counts = lanes::radial_counts(radii.iter().map(|&r| Vec3::new(r as f64, 0.0, 0.0)));
        assert_eq!(h.bins, f64_counts);
    }

    #[test]
    fn counters_round_trip_and_sum_to_n() {
        let r0 = [0.6f32, 0.7, 0.8, 0.9, 0.5];
        let dr = [0.0f32, 0.001, -0.002, 0.0, f32::NAN];
        let h = histogram_polar(&r0, &dr);
        assert_eq!(h.total(), 5);
        assert_eq!((h.below, h.above, h.non_finite), (0, 1, 1));
        assert_eq!(
            RadialHistogram::from_counters(&h.counters()),
            Some(h.clone())
        );
        assert_eq!(RadialHistogram::from_counters(&[0; 3]), None);
        assert_eq!(polar_radius(0.7, 0.001), 0.7f32 * (1.0f32 + 0.001f32));
    }
}
