//! Radial profile binning shared by the GPU histogram and its CPU twin
//! (milestone 2, package D).
//!
//! The observable is the f32 polar radius of each tracer as the frozen
//! `wh_polar` kernel stores it: `r = r0 * (1.0 + dr)` in f32, with `r0` the
//! per-tracer f32 parameter and `dr` the f32 state residual, in that
//! operation order (the kernel computes its drawable radius the same way).
//! The ring is planar, so this is the cylindrical radius up to f32 rounding.
//!
//! The bin rule is the ring-lanes protocol rule (`cosmos_reference::lanes::
//! bin_of`, f64, half-open `[0.55, 0.85)`, 300 bins of 0.001), applied to
//! `r as f64`. It is repeated here as [`bin_of`] because `cosmos-core`
//! cannot depend on `cosmos-reference`; a test there keeps the two equal.
//! The GPU never does this f64 arithmetic. Because `bin_of` is monotone in
//! `r`, the CPU computes [`thresholds`] — for each bin edge the smallest f32
//! whose bin is at least that edge — and the GPU classifies each f32 radius
//! by exact comparisons only. The result is bit-for-bit the f64 rule on the
//! f32 radius, whatever the device's float multiply-add habits.
//!
//! Every tracer lands in exactly one slot: a bin, `below` (r < 0.55,
//! including negative radii and −∞), `above` (r ≥ 0.85, including +∞) or
//! `non_finite` (NaN only). So `bins + below + above + non_finite == N`.

/// Analysis range and binning, as fixed by the ring-lanes protocol.
pub const R_MIN: f64 = 0.55;
pub const R_MAX: f64 = 0.85;
pub const BINS: usize = 300;
pub const BIN: f64 = (R_MAX - R_MIN) / BINS as f64;

/// Histogram slots: the bins, then below, above, NaN.
pub const SLOTS: usize = BINS + 3;
pub const SLOT_BELOW: usize = BINS;
pub const SLOT_ABOVE: usize = BINS + 1;
pub const SLOT_NAN: usize = BINS + 2;

/// The ring-lanes bin rule (identical to `lanes::bin_of`).
pub fn bin_of(r: f64) -> Option<usize> {
    if !(R_MIN..R_MAX).contains(&r) {
        return None;
    }
    Some((((r - R_MIN) / BIN) as usize).min(BINS - 1))
}

/// Centre of bin `i` in length units.
pub fn bin_center(i: usize) -> f64 {
    R_MIN + (i as f64 + 0.5) * BIN
}

/// The observable: f32 polar radius from the f32 parameter `r0` and the f32
/// residual `dr`, in the kernel's operation order.
#[inline]
pub fn polar_radius(r0: f32, dr: f32) -> f32 {
    r0 * (1.0f32 + dr)
}

/// Ordered key of an f32 (total order, −0 and +0 adjacent).
fn key(x: f32) -> i64 {
    let b = x.to_bits() as i32;
    if b < 0 {
        -((b & 0x7fff_ffff) as i64) - 1
    } else {
        b as i64
    }
}

fn from_key(k: i64) -> f32 {
    if k < 0 {
        f32::from_bits(((-(k + 1)) as u32) | 0x8000_0000)
    } else {
        f32::from_bits(k as u32)
    }
}

/// Slot of a finite or infinite f32 radius by the f64 rule.
fn slot_f64(r: f32) -> usize {
    if r.is_nan() {
        return SLOT_NAN;
    }
    let x = r as f64;
    match bin_of(x) {
        Some(b) => b,
        None if x < R_MIN => SLOT_BELOW,
        None => SLOT_ABOVE,
    }
}

/// Rank of a slot along increasing radius (below < bins < above).
fn rank(slot: usize) -> usize {
    match slot {
        SLOT_BELOW => 0,
        SLOT_ABOVE => BINS + 1,
        b => b + 1,
    }
}

/// `t[e]` for e in 0..=BINS: the smallest f32 whose rank is at least e + 1.
/// So r < t[0] is below, r ≥ t[BINS] is above, and otherwise the bin is the
/// largest b with t[b] ≤ r. Computed by bisection over f32 order.
pub fn thresholds() -> [f32; BINS + 1] {
    let mut t = [0f32; BINS + 1];
    let (lo_k, hi_k) = (key(f32::NEG_INFINITY), key(f32::INFINITY));
    for (e, out) in t.iter_mut().enumerate() {
        // Smallest key with rank ≥ e + 1; rank is monotone in key.
        let (mut lo, mut hi) = (lo_k, hi_k);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if rank(slot_f64(from_key(mid))) > e {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        *out = from_key(lo);
    }
    t
}

/// Slot of `r` by threshold comparisons only — the GPU's procedure.
pub fn slot_by_thresholds(r: f32, t: &[f32; BINS + 1]) -> usize {
    if r.is_nan() {
        return SLOT_NAN;
    }
    if r < t[0] {
        return SLOT_BELOW;
    }
    if r >= t[BINS] {
        return SLOT_ABOVE;
    }
    // Invariant t[lo] <= r < t[hi].
    let (mut lo, mut hi) = (0usize, BINS);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if r >= t[mid] {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Slot of `r` by the f64 rule (the reference for [`slot_by_thresholds`]).
pub fn slot_of(r: f32) -> usize {
    slot_f64(r)
}

/// Integer radial histogram at one tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadialHistogram {
    pub tick: u64,
    pub bins: Vec<u32>,
    pub below: u32,
    pub above: u32,
    pub non_finite: u32,
}

impl RadialHistogram {
    /// From the `SLOTS` raw counters (bins, below, above, NaN).
    pub fn from_slots(tick: u64, slots: &[u32]) -> Self {
        assert_eq!(slots.len(), SLOTS, "radial histogram needs {SLOTS} slots");
        Self {
            tick,
            bins: slots[..BINS].to_vec(),
            below: slots[SLOT_BELOW],
            above: slots[SLOT_ABOVE],
            non_finite: slots[SLOT_NAN],
        }
    }

    /// CPU twin: classify f32 radii by the f64 rule.
    pub fn from_radii(tick: u64, radii: impl IntoIterator<Item = f32>) -> Self {
        let mut s = vec![0u32; SLOTS];
        for r in radii {
            s[slot_of(r)] += 1;
        }
        Self::from_slots(tick, &s)
    }

    /// CPU twin from read-back polar state `(dr, u, w, φ)` and parameters
    /// `(r0, v_c, h, 0)`.
    pub fn from_polar(tick: u64, state: &[[f32; 4]], params: &[[f32; 4]]) -> Self {
        assert_eq!(state.len(), params.len());
        Self::from_radii(
            tick,
            state
                .iter()
                .zip(params)
                .map(|(s, p)| polar_radius(p[0], s[0])),
        )
    }

    /// Every tracer counted once.
    pub fn total(&self) -> u64 {
        self.bins.iter().map(|&c| c as u64).sum::<u64>()
            + self.below as u64
            + self.above as u64
            + self.non_finite as u64
    }

    /// Bin counts widened for `lanes::deficit` and friends.
    pub fn counts_u64(&self) -> Vec<u64> {
        self.bins.iter().map(|&c| c as u64).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(x: f32) -> f32 {
        from_key(key(x) + 1)
    }
    fn down(x: f32) -> f32 {
        from_key(key(x) - 1)
    }

    #[test]
    fn key_order_round_trips() {
        for x in [
            f32::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            f32::MIN_POSITIVE,
            0.55,
            1.0,
            f32::INFINITY,
        ] {
            assert_eq!(from_key(key(x)).to_bits(), x.to_bits());
        }
        assert!(key(-0.0) < key(0.0));
        assert!(key(-1.0) < key(-0.5));
    }

    #[test]
    fn thresholds_are_strictly_increasing_and_pinned_at_the_ends() {
        let t = thresholds();
        for e in 1..=BINS {
            assert!(t[e] > t[e - 1], "edge {e}");
        }
        // t0: smallest f32 with r as f64 >= 0.55; t300: first f32 >= 0.85.
        assert!(t[0] as f64 >= R_MIN && (down(t[0]) as f64) < R_MIN);
        assert!(t[BINS] as f64 >= R_MAX && (down(t[BINS]) as f64) < R_MAX);
    }

    #[test]
    fn thresholds_reproduce_the_f64_rule_at_and_around_every_edge() {
        let t = thresholds();
        for &edge in &t {
            for r in [down(down(edge)), down(edge), edge, up(edge), up(up(edge))] {
                assert_eq!(slot_by_thresholds(r, &t), slot_of(r), "r = {r:e}");
            }
        }
        for r in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -0.7,
            0.0,
            -0.0,
            0.55,
            0.85,
            1e30,
        ] {
            assert_eq!(slot_by_thresholds(r, &t), slot_of(r), "r = {r:e}");
        }
        assert_eq!(slot_of(f32::NAN), SLOT_NAN);
        assert_eq!(slot_of(f32::INFINITY), SLOT_ABOVE);
        assert_eq!(slot_of(f32::NEG_INFINITY), SLOT_BELOW);
        assert_eq!(slot_of(-0.7), SLOT_BELOW);
    }

    /// Every f32 in [0.5, 1) (2²³ values) plus [0.25, 0.5): exhaustive.
    #[test]
    fn thresholds_match_the_f64_rule_exhaustively_over_the_ring() {
        let t = thresholds();
        let (a, b) = (0.25f32.to_bits(), 1.0f32.to_bits());
        for bits in a..b {
            let r = f32::from_bits(bits);
            assert_eq!(slot_by_thresholds(r, &t), slot_of(r), "r = {r:e}");
        }
    }

    #[test]
    fn histogram_counts_every_tracer_once() {
        let radii = [
            0.5,
            0.55,
            0.6,
            0.849_999,
            0.85,
            f32::NAN,
            f32::INFINITY,
            -1.0,
        ];
        let h = RadialHistogram::from_radii(7, radii);
        assert_eq!(h.total(), radii.len() as u64);
        assert_eq!((h.below, h.above, h.non_finite), (2, 2, 1));
        assert_eq!(h.bins.iter().sum::<u32>(), 3);
        assert_eq!(h.bins[0], 1);
        assert_eq!(h.bins[BINS - 1], 1);
    }
}
