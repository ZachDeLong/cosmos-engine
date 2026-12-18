//! Ring-lane validation analysis (docs/validation/ring-lanes-protocol.md).
//!
//! Everything here works on simulation state (planet-centred positions and
//! velocities), never on rendered images.

use crate::wh::TwoBody;
use cosmos_core::Vec3;

/// Analysis range and binning, fixed by the protocol.
pub const R_MIN: f64 = 0.55;
pub const R_MAX: f64 = 0.85;
pub const BINS: usize = 300;
pub const BIN: f64 = (R_MAX - R_MIN) / BINS as f64;
/// Lane threshold and the location tolerance of criterion A2.
pub const LANE_Z: f64 = -5.0;
pub const LOCATION_TOL: f64 = 0.003;

/// A tabulated resonance with the moon (moon:tracer period ratio p:q).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resonance {
    pub name: &'static str,
    pub order: u32,
    /// a_res / a_m
    pub ratio: f64,
}

/// (p:q, order, (q/p)^{2/3}) for the resonances listed in the protocol.
pub fn resonances() -> Vec<Resonance> {
    let r = |name, p: f64, q: f64, order| Resonance {
        name,
        order,
        ratio: (q / p).powf(2.0 / 3.0),
    };
    vec![
        r("2:1", 2.0, 1.0, 1),
        r("3:2", 3.0, 2.0, 1),
        r("4:3", 4.0, 3.0, 1),
        r("5:4", 5.0, 4.0, 1),
        r("7:4", 7.0, 4.0, 3),
        r("5:3", 5.0, 3.0, 2),
        r("7:5", 7.0, 5.0, 2),
    ]
}

/// Resonance radius for a moon at `a_m` with mass ratio `q = m/M`.
pub fn resonance_radius(res: &Resonance, a_m: f64, q: f64) -> f64 {
    a_m * res.ratio * (1.0 / (1.0 + q)).cbrt()
}

/// Radii in [R_MIN, R_MAX] where harmonic j of the synodic frequency
/// aliases at step `dt`: j (n − n_m) dt = 2πk, for j ≤ `j_max`.
/// Returns (radius, j, k).
pub fn step_alias_radii(
    dt: f64,
    a_m: f64,
    gm: f64,
    gm_moon: f64,
    j_max: u32,
) -> Vec<(f64, u32, u32)> {
    let n_m = ((gm + gm_moon) / (a_m * a_m * a_m)).sqrt();
    let mut out = Vec::new();
    for j in 1..=j_max {
        for k in 1..=j {
            // n = n_m + 2πk / (j dt)
            let n = n_m + std::f64::consts::TAU * k as f64 / (j as f64 * dt);
            let a = (gm / (n * n)).cbrt();
            if (R_MIN..=R_MAX).contains(&a) {
                out.push((a, j, k));
            }
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

pub fn bin_of(r: f64) -> Option<usize> {
    if !(R_MIN..R_MAX).contains(&r) {
        return None;
    }
    Some((((r - R_MIN) / BIN) as usize).min(BINS - 1))
}

pub fn bin_center(i: usize) -> f64 {
    R_MIN + (i as f64 + 0.5) * BIN
}

/// Counts of planet-centred cylindrical radius per bin.
pub fn radial_counts(pos: impl Iterator<Item = Vec3>) -> Vec<u64> {
    let mut h = vec![0u64; BINS];
    for p in pos {
        let r = (p.x * p.x + p.y * p.y).sqrt();
        if let Some(b) = bin_of(r) {
            h[b] += 1;
        }
    }
    h
}

/// Surface density per bin: counts / annular area, normalised so a uniform
/// ring of `n_total` tracers over [0.55, 0.85] gives 1.
pub fn surface_density(counts: &[u64], n_total: usize) -> Vec<f64> {
    let sigma0 = n_total as f64 / (std::f64::consts::PI * (R_MAX * R_MAX - R_MIN * R_MIN));
    (0..BINS)
        .map(|i| {
            let r0 = R_MIN + i as f64 * BIN;
            let area = std::f64::consts::PI * ((r0 + BIN).powi(2) - r0 * r0);
            counts[i] as f64 / area / sigma0
        })
        .collect()
}

/// Deficit D = N_on/N_off − 1 and its z-score from Poisson errors.
pub fn deficit(on: &[u64], off: &[u64]) -> (Vec<f64>, Vec<f64>) {
    let mut d = vec![0.0; BINS];
    let mut z = vec![0.0; BINS];
    for i in 0..BINS {
        let (a, b) = (on[i] as f64, off[i] as f64);
        if a > 0.0 && b > 0.0 {
            let ratio = a / b;
            d[i] = ratio - 1.0;
            let sigma = ratio * (1.0 / a + 1.0 / b).sqrt();
            z[i] = d[i] / sigma;
        }
    }
    (d, z)
}

/// Bins 2 from either edge are excluded from lane search (edge diffusion).
pub const EDGE_GUARD: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    /// Radius of the most significant bin.
    pub r: f64,
    pub z_min: f64,
    pub depth: f64,
    pub bins: usize,
    /// Nearest tabulated resonance and distance to it (for a_m, q given).
    pub nearest: &'static str,
    pub offset: f64,
}

/// Contiguous runs of z < LANE_Z.
pub fn find_lanes(d: &[f64], z: &[f64], a_m: f64, q: f64) -> Vec<Lane> {
    let res = resonances();
    let mut lanes = Vec::new();
    let mut i = EDGE_GUARD;
    while i < BINS - EDGE_GUARD {
        if z[i] < LANE_Z {
            let start = i;
            while i < BINS - EDGE_GUARD && z[i] < LANE_Z {
                i += 1;
            }
            let best = (start..i).min_by(|&a, &b| z[a].total_cmp(&z[b])).unwrap();
            let r = bin_center(best);
            let (name, off) = res
                .iter()
                .map(|x| (x.name, r - resonance_radius(x, a_m, q)))
                .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap();
            lanes.push(Lane {
                r,
                z_min: z[best],
                depth: d[best],
                bins: i - start,
                nearest: name,
                offset: off,
            });
        } else {
            i += 1;
        }
    }
    lanes
}

/// χ² per degree of freedom between two deficit profiles (each from its
/// own on/off counts), over the lane-search range.
pub fn chi2_dof(on1: &[u64], off1: &[u64], on2: &[u64], off2: &[u64]) -> f64 {
    let (d1, _) = deficit(on1, off1);
    let (d2, _) = deficit(on2, off2);
    let mut chi = 0.0;
    let mut n = 0;
    for i in EDGE_GUARD..BINS - EDGE_GUARD {
        let s1 = (1.0 + d1[i]) * (1.0 / on1[i] as f64 + 1.0 / off1[i] as f64).sqrt();
        let s2 = (1.0 + d2[i]) * (1.0 / on2[i] as f64 + 1.0 / off2[i] as f64).sqrt();
        let s2tot = s1 * s1 + s2 * s2;
        if s2tot.is_finite() && s2tot > 0.0 {
            chi += (d1[i] - d2[i]).powi(2) / s2tot;
            n += 1;
        }
    }
    chi / n as f64
}

/// Osculating semi-major axis and eccentricity about the planet.
pub fn elements(mu: f64, r: Vec3, v: Vec3) -> (f64, f64) {
    let rn = r.norm();
    let a = 1.0 / (2.0 / rn - v.norm2() / mu);
    let h = r.cross(v);
    let e = (v.cross(h) / mu - r / rn).norm();
    (a, e)
}

/// Jacobi constant of a tracer in the barycentric inertial frame of a
/// circular planet–moon pair rotating at `omega` (moon mean motion), given
/// barycentric tracer, planet and moon positions and the tracer velocity.
pub fn jacobi(omega: f64, (gm_p, gm_m): (f64, f64), r: Vec3, v: Vec3, r_p: Vec3, r_m: Vec3) -> f64 {
    2.0 * omega * (r.x * v.y - r.y * v.x) - v.norm2()
        + 2.0 * (gm_p / (r - r_p).norm() + gm_m / (r - r_m).norm())
}

/// Jacobi constant from a planet-centred tracer state, with the planet and
/// moon taken from the exact two-body solution at time `t`.
pub fn jacobi_planet_centred(tb: &TwoBody, t: f64, r_pc: Vec3, v_pc: Vec3) -> f64 {
    let ((rp, vp), (rm, _)) = tb.states(t).expect("two-body");
    let omega = tb.orbit.n;
    jacobi(
        omega,
        (tb.gm_central, tb.gm_secondary),
        r_pc + rp,
        v_pc + vp,
        rp,
        rm,
    )
}

/// Order statistics of a sample (median, p99, max), NaN-aware.
pub fn tails(v: &mut [f64]) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    let q = |p: f64| v[((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1];
    (q(0.5), q(0.99), *v.last().unwrap())
}

/// Subset of tracer slots by initial radius: the `k` nearest each target
/// radius (stable order), and `k_ctrl` evenly spaced tracers more than
/// `clear` from every tabulated resonance.
pub fn subset(
    r0: &[f64],
    targets: &[(f64, usize)],
    k_ctrl: usize,
    a_m: f64,
    q: f64,
    clear: f64,
) -> Vec<(usize, &'static str)> {
    let mut out: Vec<(usize, &'static str)> = Vec::new();
    let names = ["3:2", "4:3"];
    for (t, &(target, k)) in targets.iter().enumerate() {
        let mut idx: Vec<usize> = (0..r0.len()).collect();
        idx.sort_by(|&a, &b| {
            (r0[a] - target)
                .abs()
                .total_cmp(&(r0[b] - target).abs())
                .then(a.cmp(&b))
        });
        out.extend(idx.into_iter().take(k).map(|i| (i, names[t.min(1)])));
    }
    let res = resonances();
    let far: Vec<usize> = (0..r0.len())
        .filter(|&i| {
            res.iter()
                .all(|x| (r0[i] - resonance_radius(x, a_m, q)).abs() > clear)
        })
        .collect();
    for c in 0..k_ctrl {
        out.push((far[c * far.len() / k_ctrl], "control"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resonance_table_matches_protocol() {
        let r = resonances();
        let get = |n: &str| r.iter().find(|x| x.name == n).unwrap().ratio;
        assert!((get("2:1") - 0.62996).abs() < 1e-5);
        assert!((get("3:2") - 0.76314).abs() < 1e-5);
        assert!((get("4:3") - 0.82548).abs() < 1e-5);
        // The protocol table hand-rounded 7:5 as 0.79892 (exact 0.79906); see the report.
        assert!((get("7:5") - 0.79906).abs() < 1e-5);
    }

    #[test]
    fn uniform_ring_has_unit_density() {
        // Exactly uniform in area: place tracers at bin-area-weighted radii.
        let mut counts = vec![0u64; BINS];
        let n = 3_000_000;
        for (i, c) in counts.iter_mut().enumerate() {
            let r0 = R_MIN + i as f64 * BIN;
            let frac = ((r0 + BIN).powi(2) - r0 * r0) / (R_MAX * R_MAX - R_MIN * R_MIN);
            *c = (frac * n as f64).round() as u64;
        }
        let s = surface_density(&counts, n);
        assert!(s.iter().all(|x| (x - 1.0).abs() < 1e-3));
    }

    #[test]
    fn lane_finder_finds_injected_dip() {
        let off = vec![10_000u64; BINS];
        let mut on = off.clone();
        let target = bin_of(0.7631).unwrap();
        on[target] = 8_000;
        let (d, z) = deficit(&on, &off);
        let lanes = find_lanes(&d, &z, 1.0, 1e-5);
        assert_eq!(lanes.len(), 1);
        assert_eq!(lanes[0].nearest, "3:2");
        assert!(lanes[0].offset.abs() < LOCATION_TOL);
    }

    #[test]
    fn circular_orbit_elements() {
        let (a, e) = elements(
            1.0,
            Vec3::new(0.7, 0.0, 0.0),
            Vec3::new(0.0, (1.0f64 / 0.7).sqrt(), 0.0),
        );
        assert!((a - 0.7).abs() < 1e-14 && e < 1e-14);
    }
}
