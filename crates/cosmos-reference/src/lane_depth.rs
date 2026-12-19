//! EXP-046 lane metrics: depth, width, centre, eccentricity and radial
//! density of resonance lanes, with paired bootstrap uncertainty
//! (docs/validation/lane-depth-protocol.md).
//!
//! Inputs are per-tracer planet-centred quantities at one epoch, stored in
//! fixture slot order, so two runs over the same population pair tracer by
//! tracer. Nothing here integrates. The same functions measure CPU, GPU
//! and independent-reference states.
//!
//! **Control.** A massless moon leaves circular Kepler orbits at their
//! radius, so the control radius of a tracer is its initial radius unless a
//! measured control state is supplied (the runner checks the two agree).
//!
//! **Uncertainty.** Poisson bootstrap: replicate k gives tracer slot s the
//! weight Poisson(1) drawn from a counter-based hash of (k, s). Replicate 0
//! is the measurement itself (every weight 1). Because the weight depends
//! only on the slot, every run of a population sees the same resampling in
//! the same replicate, and a difference between two runs is bootstrapped
//! paired.

use crate::lanes::{self, R_MAX, R_MIN};
use cosmos_core::scenario::{
    RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, Scenario, ring_fixture,
};
use cosmos_core::{BodyId, Massive, Vec3};
use std::io::{self, Read, Write};
use std::path::Path;

/// Profile bin widths of the binning-sensitivity study. Each divides the
/// ring [0.55, 0.85) into a whole number of bins; 0.001 is the protocol bin.
pub const BIN_WIDTHS: [f64; 4] = [0.0005, 0.001, 0.002, 0.004];
/// Bin counts for [`BIN_WIDTHS`].
pub const BIN_COUNTS: [usize; 4] = [600, 300, 150, 75];
/// Index of the protocol bin (0.001) in [`BIN_WIDTHS`].
pub const PROTOCOL_BIN: usize = 1;
/// Half-width of the binning-free core window around a resonance.
pub const CORE_HALF: f64 = 0.001;
/// Half-width of the window searched for a lane around a resonance, at
/// the nominal mass. See [`window_half`].
pub const WINDOW_HALF: f64 = 0.006;

/// Lane window half-width for mass ratio `q`: [`WINDOW_HALF`] scaled as
/// q^(2/3) above the nominal mass (resonance widths grow with mass; the
/// EXP-046 pilot measured lanes about twice as wide at q = 4e-5), never
/// below [`WINDOW_HALF`].
pub fn window_half(q: f64) -> f64 {
    WINDOW_HALF * (q / RING_MOON_MASS).powf(2.0 / 3.0).max(1.0)
}
/// Bins this close to either ring edge are left out of density statistics.
pub const EDGE_GUARD_R: f64 = 0.002;
/// The first-order resonances measured (all inside the ring for a_m = 1).
pub const LANES: [&str; 3] = ["2:1", "3:2", "4:3"];

/// The ring fixture for seed `seed` with a moon of mass ratio `q` (> 0) on
/// an exactly circular orbit.
///
/// The nominal mass returns the engine's fixture itself, so unedited and
/// edited runs equal the engine's ring bit for bit (an edit restarts the
/// moon from its barycentric state, whose rounding depends on the frame).
/// Any other mass is written in the planet's frame (planet at rest at the
/// origin) with the nominal fixture's planet-centred tracer states, computed
/// as the Wisdom–Holman setup computes them, so every `q` shares one tracer
/// population bit for bit. The moon's relative state uses the fixture's own
/// expressions.
pub fn fixture(n: usize, seed: u64, q: f64) -> Scenario {
    let nominal = ring_fixture(n, seed, true);
    if q.to_bits() == RING_MOON_MASS.to_bits() {
        return nominal;
    }
    let (pp, pv) = (nominal.state.massive.pos[0], nominal.state.massive.vel[0]);
    let mp = RING_PLANET_MASS;
    let mm = q * mp;
    let a = RING_MOON_A;
    let total = mp + mm;
    let v_rel = (total / a).sqrt();
    let fp = mm / total;
    let fm = mp / total;
    let planet = (
        Vec3::new(-fp * a, 0.0, 0.0),
        Vec3::new(0.0, -fp * v_rel, 0.0),
    );
    let moon = (Vec3::new(fm * a, 0.0, 0.0), Vec3::new(0.0, fm * v_rel, 0.0));
    let mut s = nominal.clone();
    let mut massive = Massive::default();
    massive.push(BodyId(0), mp, Vec3::ZERO, Vec3::ZERO);
    massive.push(BodyId(1), mm, moon.0 - planet.0, moon.1 - planet.1);
    s.state.massive = massive;
    for x in &mut s.state.tracers.pos {
        *x -= pp;
    }
    for v in &mut s.state.tracers.vel {
        *v -= pv;
    }
    s.name = format!("lane_depth_n{n}_seed{seed}_q{q:e}");
    s
}

/// Planar radius of a planet-centred position.
pub fn radius(p: Vec3) -> f64 {
    (p.x * p.x + p.y * p.y).sqrt()
}

/// Resonance radius of a tabulated resonance for the moon at a = 1, mass
/// ratio `q`.
pub fn resonance_radius(name: &str, q: f64) -> f64 {
    let res = lanes::resonances();
    let r = res
        .iter()
        .find(|x| x.name == name)
        .expect("tabulated resonance");
    lanes::resonance_radius(r, RING_MOON_A, q)
}

// ---------------------------------------------------------------- snapshots

const MAGIC: &[u8; 8] = b"LDS046v1";

/// Per-tracer state at one epoch: fixture slots, planet-centred planar
/// radius and osculating eccentricity about the planet (μ = G·M_planet).
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// Simulation time.
    pub t: f64,
    /// Step index at 16 steps per inner orbit that gives `t`.
    pub step16: u64,
    pub slots: Vec<u32>,
    pub r: Vec<f64>,
    pub e: Vec<f32>,
}

impl Snapshot {
    /// From planet-centred positions and velocities.
    pub fn from_states(t: f64, step16: u64, slots: Vec<u32>, r: &[Vec3], v: &[Vec3]) -> Self {
        let mu = RING_PLANET_MASS;
        let e = r
            .iter()
            .zip(v)
            .map(|(r, v)| lanes::elements(mu, *r, *v).1 as f32)
            .collect();
        Self {
            t,
            step16,
            slots,
            r: r.iter().map(|p| radius(*p)).collect(),
            e,
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Little-endian: magic, n (u64), t (f64), step16 (u64), then n slots
    /// (u32), n radii (f64), n eccentricities (f32).
    pub fn encode(&self) -> Vec<u8> {
        let n = self.len();
        assert!(self.r.len() == n && self.e.len() == n);
        let mut b = Vec::with_capacity(32 + 16 * n);
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&(n as u64).to_le_bytes());
        b.extend_from_slice(&self.t.to_le_bytes());
        b.extend_from_slice(&self.step16.to_le_bytes());
        for s in &self.slots {
            b.extend_from_slice(&s.to_le_bytes());
        }
        for r in &self.r {
            b.extend_from_slice(&r.to_le_bytes());
        }
        for e in &self.e {
            b.extend_from_slice(&e.to_le_bytes());
        }
        b
    }

    pub fn decode(b: &[u8]) -> io::Result<Self> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
        if b.len() < 32 || &b[..8] != MAGIC {
            return Err(bad("not an LDS046v1 snapshot"));
        }
        let u64_at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let n = u64_at(8) as usize;
        if b.len() != 32 + 16 * n {
            return Err(bad("snapshot length does not match its tracer count"));
        }
        let t = f64::from_bits(u64_at(16));
        let step16 = u64_at(24);
        let mut o = 32;
        let mut slots = Vec::with_capacity(n);
        for _ in 0..n {
            slots.push(u32::from_le_bytes(b[o..o + 4].try_into().unwrap()));
            o += 4;
        }
        let mut r = Vec::with_capacity(n);
        for _ in 0..n {
            r.push(f64::from_le_bytes(b[o..o + 8].try_into().unwrap()));
            o += 8;
        }
        let mut e = Vec::with_capacity(n);
        for _ in 0..n {
            e.push(f32::from_le_bytes(b[o..o + 4].try_into().unwrap()));
            o += 4;
        }
        Ok(Self {
            t,
            step16,
            slots,
            r,
            e,
        })
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let mut f = std::fs::File::create(path)?;
        f.write_all(&self.encode())
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let mut b = Vec::new();
        std::fs::File::open(path)?.read_to_end(&mut b)?;
        Self::decode(&b)
    }

    /// The tracers whose slot is below `n` (a nested population: the first
    /// `n` tracers of a seed's fixture are the `n`-tracer fixture).
    pub fn prefix(&self, n: usize) -> Self {
        let keep: Vec<usize> = (0..self.len())
            .filter(|&i| (self.slots[i] as usize) < n)
            .collect();
        self.select(&keep)
    }

    /// The tracers at positions `idx`, in that order.
    pub fn select(&self, idx: &[usize]) -> Self {
        Self {
            t: self.t,
            step16: self.step16,
            slots: idx.iter().map(|&i| self.slots[i]).collect(),
            r: idx.iter().map(|&i| self.r[i]).collect(),
            e: idx.iter().map(|&i| self.e[i]).collect(),
        }
    }

    /// The tracers whose slot appears in `slots` (sorted ascending), in
    /// slot order.
    pub fn restrict(&self, slots: &[u32]) -> Self {
        let idx: Vec<usize> = (0..self.len())
            .filter(|&i| slots.binary_search(&self.slots[i]).is_ok())
            .collect();
        self.select(&idx)
    }
}

// ---------------------------------------------------------------- bootstrap

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Bootstrap weight of fixture slot `slot` in replicate `rep`: 1 for
/// replicate 0, otherwise Poisson(1).
pub fn weight(rep: u32, slot: u32) -> u32 {
    if rep == 0 {
        return 1;
    }
    let h = mix(mix(0x0046_0046 ^ (rep as u64)) ^ slot as u64);
    let u = (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
    // Inverse CDF of Poisson(1).
    let mut k = 0u32;
    let mut p = (-1.0f64).exp();
    let mut c = p;
    while u >= c && k < 30 {
        k += 1;
        p /= k as f64;
        c += p;
    }
    k
}

// ---------------------------------------------------------------- metrics

/// One population at one epoch: the run being measured and its control.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub slots: &'a [u32],
    /// Planet-centred planar radius now.
    pub r: &'a [f64],
    /// Control radius now (the initial radius for a massless moon).
    pub r_off: &'a [f64],
    /// Initial radius (eccentricity profiles are binned by it).
    pub r0: &'a [f64],
    pub e: &'a [f32],
}

/// Lane metrics around one resonance at one bin width. NaN where the
/// metric is undefined (no dip, or the dip is not bracketed by the window).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneMetrics {
    /// Binning-free core deficit N_on(|r − c| < h) / N_off(|r − c| < h) − 1.
    pub core: f64,
    /// Deepest binned deficit in the window.
    pub min: f64,
    /// Parabolic vertex of the binned deficit around its minimum.
    pub centre: f64,
    /// Full width of the dip at half its depth (linear interpolation).
    pub width: f64,
    /// Largest mean eccentricity over initial-radius bins in the window.
    pub e_peak: f64,
    /// Parabolic vertex of the mean-eccentricity peak.
    pub e_peak_r: f64,
    /// Mean eccentricity of tracers with |r0 − c| < h (binning-free).
    pub e_core: f64,
    /// Control tracers in the core (weighted).
    pub n_core_off: f64,
}

/// Names of the [`LaneMetrics`] fields in [`LaneMetrics::values`] order.
pub const METRICS: [&str; 7] = [
    "core", "min", "centre", "width", "e_peak", "e_peak_r", "e_core",
];

impl LaneMetrics {
    pub fn values(&self) -> [f64; 7] {
        [
            self.core,
            self.min,
            self.centre,
            self.width,
            self.e_peak,
            self.e_peak_r,
            self.e_core,
        ]
    }
}

/// Everything measured for one population at one epoch in one replicate.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    /// `lanes[l][b]`: lane `l` of the centres passed in, bin width `b`.
    pub lanes: Vec<[LaneMetrics; 4]>,
    /// `deficit[b][i]`: on/off − 1 per bin at bin width b (NaN if off = 0).
    pub deficit: [Vec<f64>; 4],
    /// `counts[b]`: (on, off) weighted counts per bin.
    pub counts: [(Vec<f64>, Vec<f64>); 4],
}

fn bin_index(r: f64, nb: usize) -> Option<usize> {
    if !(R_MIN..R_MAX).contains(&r) {
        return None;
    }
    // For nb = 300 this is lanes::bin_of exactly.
    Some((((r - R_MIN) / ((R_MAX - R_MIN) / nb as f64)) as usize).min(nb - 1))
}

fn bin_centre(i: usize, nb: usize) -> f64 {
    R_MIN + (i as f64 + 0.5) * ((R_MAX - R_MIN) / nb as f64)
}

/// Measure every lane in `centres` (windows of half-width `half`) and the
/// density deficit at every bin width, with bootstrap replicate `rep`
/// (0 = the measurement itself).
pub fn measure(inp: &Inputs, centres: &[f64], half: f64, rep: u32) -> Measured {
    let n = inp.slots.len();
    assert!(inp.r.len() == n && inp.r_off.len() == n && inp.r0.len() == n && inp.e.len() == n);
    let mut on: [Vec<f64>; 4] = BIN_COUNTS.map(|nb| vec![0.0; nb]);
    let mut off: [Vec<f64>; 4] = BIN_COUNTS.map(|nb| vec![0.0; nb]);
    let mut es: [Vec<f64>; 4] = BIN_COUNTS.map(|nb| vec![0.0; nb]);
    let mut en: [Vec<f64>; 4] = BIN_COUNTS.map(|nb| vec![0.0; nb]);
    let mut core_on = vec![0.0; centres.len()];
    let mut core_off = vec![0.0; centres.len()];
    let mut core_e = vec![0.0; centres.len()];
    let mut core_en = vec![0.0; centres.len()];
    for i in 0..n {
        let w = weight(rep, inp.slots[i]) as f64;
        if w == 0.0 {
            continue;
        }
        let (r, ro, r0, e) = (inp.r[i], inp.r_off[i], inp.r0[i], inp.e[i] as f64);
        for (b, &nb) in BIN_COUNTS.iter().enumerate() {
            if let Some(k) = bin_index(r, nb) {
                on[b][k] += w;
            }
            if let Some(k) = bin_index(ro, nb) {
                off[b][k] += w;
            }
            if let Some(k) = bin_index(r0, nb) {
                es[b][k] += w * e;
                en[b][k] += w;
            }
        }
        for (l, &c) in centres.iter().enumerate() {
            if (r - c).abs() < CORE_HALF {
                core_on[l] += w;
            }
            if (ro - c).abs() < CORE_HALF {
                core_off[l] += w;
            }
            if (r0 - c).abs() < CORE_HALF {
                core_e[l] += w * e;
                core_en[l] += w;
            }
        }
    }
    let deficit: [Vec<f64>; 4] = std::array::from_fn(|b| {
        on[b]
            .iter()
            .zip(&off[b])
            .map(|(a, o)| if *o > 0.0 { a / o - 1.0 } else { f64::NAN })
            .collect()
    });
    let lanes = centres
        .iter()
        .enumerate()
        .map(|(l, &c)| {
            std::array::from_fn(|b| {
                let nb = BIN_COUNTS[b];
                let emean: Vec<f64> = es[b]
                    .iter()
                    .zip(&en[b])
                    .map(|(s, k)| if *k > 0.0 { s / k } else { f64::NAN })
                    .collect();
                let mut m = window_metrics(&deficit[b], &emean, c, half, nb);
                m.core = if core_off[l] > 0.0 {
                    core_on[l] / core_off[l] - 1.0
                } else {
                    f64::NAN
                };
                m.n_core_off = core_off[l];
                m.e_core = if core_en[l] > 0.0 {
                    core_e[l] / core_en[l]
                } else {
                    f64::NAN
                };
                m
            })
        })
        .collect();
    Measured {
        lanes,
        deficit,
        counts: std::array::from_fn(|b| (on[b].clone(), off[b].clone())),
    }
}

/// Parabolic vertex offset (in bins, within ±0.5) through three points.
fn vertex(ym: f64, y0: f64, yp: f64) -> f64 {
    let den = ym - 2.0 * y0 + yp;
    if !(den.is_finite() && den != 0.0) {
        return 0.0;
    }
    (0.5 * (ym - yp) / den).clamp(-0.5, 0.5)
}

/// Binned lane metrics (min, centre, width, e_peak, e_peak_r) from a
/// deficit profile and a mean-eccentricity profile by initial radius.
pub fn window_metrics(d: &[f64], emean: &[f64], c: f64, half: f64, nb: usize) -> LaneMetrics {
    let bw = (R_MAX - R_MIN) / nb as f64;
    let win: Vec<usize> = (0..nb)
        .filter(|&i| (bin_centre(i, nb) - c).abs() <= half)
        .collect();
    let mut m = LaneMetrics {
        min: f64::NAN,
        centre: f64::NAN,
        width: f64::NAN,
        e_peak: f64::NAN,
        e_peak_r: f64::NAN,
        ..Default::default()
    };
    if win.len() < 3 {
        return m;
    }
    let (lo, hi) = (win[0], *win.last().unwrap());
    // Deepest bin.
    if let Some(k) = win
        .iter()
        .copied()
        .filter(|&i| d[i].is_finite())
        .min_by(|&a, &b| d[a].total_cmp(&d[b]))
    {
        m.min = d[k];
        if d[k] < 0.0 && k > lo && k < hi {
            m.centre = bin_centre(k, nb) + vertex(d[k - 1], d[k], d[k + 1]) * bw;
            let half = 0.5 * d[k];
            let left = (lo..k).rev().find(|&j| d[j] >= half);
            let right = (k + 1..=hi).find(|&j| d[j] >= half);
            if let (Some(a), Some(b)) = (left, right) {
                // Crossing between bins a and a + 1, and b − 1 and b.
                let xl = bin_centre(a, nb) + bw * (half - d[a]) / (d[a + 1] - d[a]);
                let xr = bin_centre(b - 1, nb) + bw * (half - d[b - 1]) / (d[b] - d[b - 1]);
                m.width = xr - xl;
            }
        }
    }
    if let Some(k) = win
        .iter()
        .copied()
        .filter(|&i| emean[i].is_finite())
        .max_by(|&a, &b| emean[a].total_cmp(&emean[b]))
    {
        m.e_peak = emean[k];
        m.e_peak_r = if k > lo && k < hi {
            bin_centre(k, nb) + vertex(emean[k - 1], emean[k], emean[k + 1]) * bw
        } else {
            f64::NAN
        };
    }
    m
}

/// Bins of width index `b` that count towards density statistics (inside
/// the ring by more than [`EDGE_GUARD_R`]).
pub fn density_bins(b: usize) -> std::ops::Range<usize> {
    let nb = BIN_COUNTS[b];
    let guard = (EDGE_GUARD_R / BIN_WIDTHS[b]).round() as usize;
    guard..nb - guard
}

/// Sample standard deviation, ignoring non-finite values; NaN with fewer
/// than two finite values.
pub fn std_dev(v: &[f64]) -> f64 {
    let f: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if f.len() < 2 {
        return f64::NAN;
    }
    let mean = f.iter().sum::<f64>() / f.len() as f64;
    (f.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (f.len() - 1) as f64).sqrt()
}

/// Fraction of non-finite values.
pub fn nan_fraction(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().filter(|x| !x.is_finite()).count() as f64 / v.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wh::WhTracers;

    #[test]
    fn bin_index_equals_the_protocol_bins() {
        for k in 0..30_000 {
            let r = 0.5 + k as f64 * 1.37e-5;
            assert_eq!(bin_index(r, 300), lanes::bin_of(r), "{r}");
        }
        for (b, &nb) in BIN_COUNTS.iter().enumerate() {
            assert!((nb as f64 * BIN_WIDTHS[b] - 0.3).abs() < 1e-12);
            assert_eq!(bin_index(R_MAX - 1e-12, nb), Some(nb - 1));
            assert_eq!(bin_index(R_MIN, nb), Some(0));
            assert_eq!(bin_index(R_MAX, nb), None);
        }
    }

    #[test]
    fn nominal_mass_fixture_is_the_engine_ring_bit_for_bit() {
        // Planet-frame tracers equal the nominal fixture's planet-centred
        // tracers, and the nominal mass is the engine's fixture.
        let a = ring_fixture(64, 7, true);
        let b = fixture(64, 7, 1e-5);
        assert_eq!(a.state, b.state);
        let c = fixture(64, 7, 4e-5);
        let f = a.force;
        let wc = WhTracers::new(&c.state, &f, a.period / 16.0).unwrap();
        let mut wa = WhTracers::new(&a.state, &f, a.period / 16.0).unwrap();
        assert_eq!(wa.r, wc.r);
        assert_eq!(wa.v, wc.v);
        let mut wb = WhTracers::new(&b.state, &f, a.period / 16.0).unwrap();
        let bits = |w: &WhTracers| {
            w.r.iter()
                .chain(&w.v)
                .flat_map(|p| [p.x, p.y, p.z])
                .map(f64::to_bits)
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&wa), bits(&wb));
        for _ in 0..200 {
            wa.step();
            wb.step();
        }
        assert_eq!(bits(&wa), bits(&wb));
        wa.set_perturber_gm(4e-5).unwrap();
        wb.set_perturber_gm(4e-5).unwrap();
        for _ in 0..50 {
            wa.step();
            wb.step();
        }
        assert_eq!(bits(&wa), bits(&wb));
    }

    #[test]
    fn every_mass_shares_the_tracers_and_has_a_circular_moon() {
        let a = fixture(32, 9, 1e-6);
        for q in [2.5e-6, 1e-5, 4e-5] {
            let b = fixture(32, 9, q);
            let wa = WhTracers::new(&a.state, &a.force, a.period / 16.0).unwrap();
            let w = WhTracers::new(&b.state, &b.force, b.period / 16.0).unwrap();
            assert_eq!(wa.r, w.r);
            assert_eq!(wa.v, w.v);
            assert_eq!(b.state.massive.mass[1], q);
            let o = w.perturber.unwrap().orbit;
            let r = o.position(0.0).unwrap().norm();
            let r_half = o.position(std::f64::consts::PI).unwrap().norm();
            assert!((r - 1.0).abs() < 1e-14 && (r_half - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn snapshot_round_trip_and_prefix() {
        let s = Snapshot {
            t: 12.5,
            step16: 77,
            slots: vec![0, 3, 5, 9],
            r: vec![0.6, 0.7, 0.71, 0.8],
            e: vec![0.0, 0.01, 0.02, 0.5],
        };
        let b = s.encode();
        assert_eq!(Snapshot::decode(&b).unwrap(), s);
        assert!(Snapshot::decode(&b[..b.len() - 1]).is_err());
        let p = s.prefix(5);
        assert_eq!(p.slots, [0, 3]);
        assert_eq!(s.restrict(&[3, 9]).r, [0.7, 0.8]);
    }

    #[test]
    fn poisson_weights_have_unit_mean_and_variance() {
        let n = 200_000u32;
        let w: Vec<f64> = (0..n).map(|s| weight(5, s) as f64).collect();
        let mean = w.iter().sum::<f64>() / n as f64;
        let var = w.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
        assert!(
            (mean - 1.0).abs() < 0.01 && (var - 1.0).abs() < 0.02,
            "{mean} {var}"
        );
        assert!((0..1000).all(|s| weight(0, s) == 1));
        assert_ne!(
            (0..64).map(|s| weight(1, s)).collect::<Vec<_>>(),
            (0..64).map(|s| weight(2, s)).collect::<Vec<_>>()
        );
    }

    /// A synthetic population with a known triangular dip: controls uniform
    /// in r; tracers within `half` of `c` are moved out, depth falling
    /// linearly from `depth` at c to 0 at ±half.
    fn synthetic(
        n: usize,
        c: f64,
        half: f64,
        depth: f64,
    ) -> (Vec<u32>, Vec<f64>, Vec<f64>, Vec<f32>) {
        let mut r = Vec::with_capacity(n);
        let mut r0 = Vec::with_capacity(n);
        let mut e = Vec::with_capacity(n);
        for k in 0..n {
            let x = R_MIN + (R_MAX - R_MIN) * (k as f64 + 0.5) / n as f64;
            r0.push(x);
            let dist = (x - c).abs();
            let keep = 1.0 - depth * (1.0 - dist / half).max(0.0);
            // Move the removed fraction deterministically far away.
            let u = ((k as u64).wrapping_mul(2_654_435_761) % 1000) as f64 / 1000.0;
            r.push(if u < keep { x } else { 0.5 });
            e.push(if dist < half {
                0.02 * (1.0 - dist / half) as f32
            } else {
                0.0
            });
        }
        ((0..n as u32).collect(), r, r0, e)
    }

    #[test]
    fn metrics_recover_a_known_dip() {
        let c = 0.7631;
        let (slots, r, r0, e) = synthetic(3_000_000, c, 0.002, 0.5);
        let inp = Inputs {
            slots: &slots,
            r: &r,
            r_off: &r0,
            r0: &r0,
            e: &e,
        };
        let m = measure(&inp, &[c], WINDOW_HALF, 0);
        let fine = m.lanes[0][0];
        // Triangular dip of depth 0.5 and half-width 0.002: FWHM 0.002;
        // core mean over ±0.001 is 0.5 · 0.75.
        assert!((fine.core + 0.375).abs() < 0.01, "{fine:?}");
        assert!((fine.centre - c).abs() < 1.5e-4, "{fine:?}");
        assert!((fine.width - 0.002).abs() < 2.5e-4, "{fine:?}");
        assert!((fine.min + 0.5).abs() < 0.08, "{fine:?}");
        assert!((fine.e_peak - 0.02).abs() < 0.003, "{fine:?}");
        assert!((fine.e_peak_r - c).abs() < 2.5e-4, "{fine:?}");
        assert!((fine.e_core - 0.015).abs() < 0.001, "{fine:?}");
        // Wider bins smear the dip: shallower minimum.
        assert!(m.lanes[0][3].min > fine.min);
        // No dip anywhere else: density deficit is zero outside the lane.
        let d = &m.deficit[PROTOCOL_BIN];
        let far = bin_index(0.65, 300).unwrap();
        assert_eq!(d[far], 0.0);
    }

    #[test]
    fn no_dip_gives_no_centre_or_width() {
        let n = 100_000;
        let slots: Vec<u32> = (0..n as u32).collect();
        let r: Vec<f64> = (0..n)
            .map(|k| R_MIN + 0.3 * (k as f64 + 0.5) / n as f64)
            .collect();
        let e = vec![0.0f32; n];
        let inp = Inputs {
            slots: &slots,
            r: &r,
            r_off: &r,
            r0: &r,
            e: &e,
        };
        let m = measure(&inp, &[0.7], WINDOW_HALF, 0).lanes[0][PROTOCOL_BIN];
        assert_eq!(m.core, 0.0);
        assert_eq!(m.min, 0.0);
        assert!(m.centre.is_nan() && m.width.is_nan());
    }

    #[test]
    fn bootstrap_spread_matches_poisson_for_core_depth() {
        // Uniform population: the core deficit is 0 with σ ≈ √(2/n_core)
        // for independent on/off; here on and off are the same tracers,
        // so every replicate gives exactly 0 (paired), while an
        // independent control does not.
        let n = 400_000usize;
        let slots: Vec<u32> = (0..n as u32).collect();
        let r: Vec<f64> = (0..n)
            .map(|k| R_MIN + 0.3 * ((k as u64 * 7_919) % n as u64) as f64 / n as f64)
            .collect();
        let e = vec![0.0f32; n];
        let inp = Inputs {
            slots: &slots,
            r: &r,
            r_off: &r,
            r0: &r,
            e: &e,
        };
        let reps: Vec<f64> = (1..60)
            .map(|k| measure(&inp, &[0.7], WINDOW_HALF, k).lanes[0][1].core)
            .collect();
        assert!(reps.iter().all(|&x| x == 0.0));
        // Unpaired: the control is a different shuffle of the same radii.
        let r_off: Vec<f64> = (0..n)
            .map(|k| R_MIN + 0.3 * ((k as u64 * 104_729) % n as u64) as f64 / n as f64)
            .collect();
        let inp2 = Inputs {
            r_off: &r_off,
            ..inp
        };
        let reps: Vec<f64> = (1..120)
            .map(|k| measure(&inp2, &[0.7], WINDOW_HALF, k).lanes[0][1].core)
            .collect();
        let n_core = n as f64 * 2.0 * CORE_HALF / 0.3;
        let want = (2.0 / n_core).sqrt();
        let got = std_dev(&reps);
        assert!((got / want - 1.0).abs() < 0.25, "{got} vs {want}");
    }

    #[test]
    fn window_grows_with_mass_only_above_nominal() {
        assert_eq!(window_half(1e-5), WINDOW_HALF);
        assert_eq!(window_half(2.5e-6), WINDOW_HALF);
        assert!((window_half(4e-5) / WINDOW_HALF - 4f64.powf(2.0 / 3.0)).abs() < 1e-12);
    }

    #[test]
    fn resonance_radii_shift_with_mass_only_slightly() {
        let a = resonance_radius("3:2", 1e-5);
        let b = resonance_radius("3:2", 4e-5);
        assert!(a > b && a - b < 1e-5);
        assert_eq!(
            a.to_bits(),
            crate::guides::GuideSet::nominal(0.1).physical[1]
                .radius
                .to_bits()
        );
    }
}
