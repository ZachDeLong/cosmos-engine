//! EXP-043 fixtures: the absorbing-surface qualification of symmetric D
//! (docs/validation/encounter-absorbing-protocol.md).
//!
//! Every population is built for one moon radius R = r·r_H, with r from
//! [`RADII`]. Development and confirmation sets are kept apart:
//!
//! * **development**: HS-R and HR-R (EXP-036's S and chaotic R geometry with
//!   the surface at R), R39-R (EXP-040's 39 point-mass S8 failures, rerun
//!   with R), HD-dev (designed absorbing passes) and FX (diagnostic only);
//! * **confirmation**: US-R (a new shear population, seed [`US_SEED`]) and
//!   HD-conf (designed passes at held-out speeds and phases).
//!
//! Nothing here calls `encounter::confirm_fixtures`: EXP-042's
//! confirmation population (seed 20261218) stays unseen and is not
//! regenerated. Disjointness from it is checked on generator parameters.

use crate::encounter::{
    Family, Fixture, designed_rel, fixtures, fixtures_v3, hill, n_kepler, omega, shear_fixture,
    v_esc,
};
use cosmos_core::rng::Rng;

/// Tested radii, in Hill radii.
pub const RADII: [f64; 4] = [0.05, 0.2, 0.5, 1.0];

/// Seed of the confirmation shear population US-R.
pub const US_SEED: u64 = 20_261_219;

/// Designed-pass classes: periapse q = c·R.
pub const HD_CLASSES: [(&str, f64); 7] = [
    ("deep", 0.1),
    ("graze-in-2", 1.0 - 1e-2),
    ("graze-in-4", 1.0 - 1e-4),
    ("miss-4", 1.0 + 1e-4),
    ("miss-2", 1.0 + 1e-2),
    ("near-1.5", 1.5),
    ("near-3", 3.0),
];

/// Development speeds (κ × the moon's escape speed at q) and design times.
pub const HD_DEV_KAPPA: [f64; 3] = [1.05, 1.5, 3.0];
pub const HD_DEV_TC: [f64; 3] = [3.0, 3.05, 3.1];
/// Held-out confirmation speeds and design times.
pub const HD_CONF_KAPPA: [f64; 2] = [1.2, 2.0];
pub const HD_CONF_TC: [f64; 2] = [3.025, 3.075];

/// The diagnostic FX fixture. EXP-040 Part D's corrected-handoff event and
/// EXP-042's T1 failure are the same fixture.
pub const FX_ID: &str = "C d=0.05 κ=3 s=+1";

fn with_radius(mut f: Fixture, r: f64, family: Family, id: String) -> Fixture {
    f.radius = r * hill();
    f.family = family;
    f.id = id;
    f
}

/// HS-R: the 4,096 S tracers (seed 33, reference on every 16th) with the
/// surface at r·r_H. At r = 0.5 these are EXP-036's HS fixtures.
pub fn hs_r(r: f64) -> Vec<Fixture> {
    fixtures()
        .into_iter()
        .filter(|f| f.family == Family::S)
        .map(|f| {
            let id = f.id.replacen("S ", &format!("HS-R{r} "), 1);
            with_radius(f, r, Family::Hs, id)
        })
        .collect()
}

/// HR-R: the 32 chaotic R tracers (b = 2 r_H, 2,000 periods) with the
/// surface at r·r_H.
pub fn hr_r(r: f64) -> Vec<Fixture> {
    fixtures()
        .into_iter()
        .filter(|f| f.family == Family::R && f.chaotic)
        .map(|f| {
            let id = f.id.replacen("R chaotic", &format!("HR-R{r}"), 1);
            with_radius(f, r, Family::Hr, id)
        })
        .collect()
}

/// R39-R: the S tracers named in `ids` (EXP-040's 39 S8 failures), with the
/// surface at r·r_H. Panics if an id is missing.
pub fn r39_r(r: f64, ids: &[String]) -> Vec<Fixture> {
    let s: Vec<Fixture> = fixtures()
        .into_iter()
        .filter(|f| f.family == Family::S)
        .collect();
    ids.iter()
        .map(|id| {
            let f = s
                .iter()
                .find(|f| &f.id == id)
                .unwrap_or_else(|| panic!("R39 fixture {id}"))
                .clone();
            let nid = format!("R39-R{r} {id}");
            with_radius(f, r, Family::Hs, nid)
        })
        .collect()
}

/// FX: the unbound-from-the-start C fixture with the surface at r·r_H.
/// Diagnostic only; outside every gate.
pub fn fx_r(r: f64) -> Vec<Fixture> {
    fixtures_v3()
        .into_iter()
        .filter(|f| f.id == FX_ID)
        .map(|f| {
            let id = format!("FX-R{r} {}", f.id);
            let fam = f.family;
            with_radius(f, r, fam, id)
        })
        .collect()
}

fn hd(r: f64, set: &str, kappas: &[f64], tcs: &[f64]) -> Vec<Fixture> {
    let rr = r * hill();
    let mut v = Vec::new();
    for (name, c) in HD_CLASSES {
        for &k in kappas {
            for s in [1.0, -1.0] {
                for &tc in tcs {
                    let q = c * rr;
                    let mut f = designed_rel(
                        format!("{set}-R{r} {name} κ={k} s={:+} t_c={tc}", s as i32),
                        Family::H,
                        q,
                        k * v_esc(q),
                        s,
                        tc,
                    );
                    f.radius = rr;
                    v.push(f);
                }
            }
        }
    }
    v
}

/// HD-dev: 7 classes × κ ∈ {1.05, 1.5, 3} × s = ±1 × t_c ∈ {3.0, 3.05, 3.1}.
pub fn hd_dev(r: f64) -> Vec<Fixture> {
    hd(r, "HD-dev", &HD_DEV_KAPPA, &HD_DEV_TC)
}

/// HD-conf: 7 classes × κ ∈ {1.2, 2.0} × s = ±1 × t_c ∈ {3.025, 3.075}.
pub fn hd_conf(r: f64) -> Vec<Fixture> {
    hd(r, "HD-conf", &HD_CONF_KAPPA, &HD_CONF_TC)
}

/// US-R: 4,096 shear tracers from U-S's generator (b uniform in ±4 r_H,
/// |b| ≥ 0.3, 100-period window) with seed [`US_SEED`], reference on every
/// 16th, surface at r·r_H.
pub fn us_r(r: f64) -> Vec<Fixture> {
    let rh = hill();
    let mut v = Vec::new();
    let mut rng = Rng::new(US_SEED);
    let mut k = 0;
    while k < 4096 {
        let b = rng.range(-4.0, 4.0);
        if b.abs() < 0.3 {
            continue;
        }
        let a = 1.0 + b * rh;
        let phi = -(n_kepler(a) - omega()) * 50.0;
        let mut f = shear_fixture(format!("US-R{r} {k}"), Family::Hs, b, phi, Some(100.0));
        f.reference = k % 16 == 0;
        f.radius = r * rh;
        v.push(f);
        k += 1;
    }
    v
}

/// EXP-042's confirmation generator parameters, copied so that disjointness
/// can be checked without regenerating that population.
pub mod exp042 {
    pub const SEED: u64 = 20_261_218;
    pub const UD_KAPPA: [f64; 3] = [1.05, 1.5, 3.0];
    pub const UD_TC: [f64; 3] = [3.0, 3.05, 3.1];
    pub const UD_Q_RH: [f64; 6] = [1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_generators_are_disjoint() {
        // US-R uses neither the development seed (33) nor EXP-042's.
        assert_ne!(US_SEED, exp042::SEED);
        assert_ne!(US_SEED, 33);
        // No US-R initial state equals an HS-R (development) one.
        let dev = hs_r(0.5);
        let conf = us_r(0.5);
        assert_eq!((dev.len(), conf.len()), (4096, 4096));
        for c in &conf {
            assert!(!dev.iter().any(|d| d.y0 == c.y0), "{}", c.id);
        }
        // HD-conf's speeds and design times are held out from HD-dev's, and
        // from EXP-042's U-D grid (whose periapses are fixed q·r_H rather
        // than c·R).
        for k in HD_CONF_KAPPA {
            assert!(!HD_DEV_KAPPA.contains(&k) && !exp042::UD_KAPPA.contains(&k));
        }
        for t in HD_CONF_TC {
            assert!(!HD_DEV_TC.contains(&t) && !exp042::UD_TC.contains(&t));
        }
    }

    #[test]
    fn populations_have_declared_sizes_and_radii() {
        let rh = hill();
        for r in RADII {
            let hs = hs_r(r);
            assert_eq!(hs.len(), 4096);
            assert_eq!(hs.iter().filter(|f| f.reference).count(), 256);
            assert!(hs.iter().all(|f| f.radius == r * rh));
            assert_eq!(hr_r(r).len(), 32);
            let us = us_r(r);
            assert_eq!(us.iter().filter(|f| f.reference).count(), 256);
        }
        // HS-R at 0.5 r_H is EXP-036's HS, state for state.
        let hs: Vec<_> = fixtures_v3()
            .into_iter()
            .filter(|f| f.family == Family::Hs)
            .collect();
        let ours = hs_r(0.5);
        assert_eq!(hs.len(), ours.len());
        for (a, b) in hs.iter().zip(&ours) {
            assert_eq!((a.y0, a.radius, a.reference), (b.y0, b.radius, b.reference));
        }
    }

    #[test]
    fn designed_passes_reach_their_periapse() {
        let r = 0.5;
        let f = hd_dev(r);
        assert_eq!(f.len(), 7 * 3 * 2 * 3);
        assert_eq!(hd_conf(r).len(), 7 * 2 * 2 * 2);
        for fx in f.iter().step_by(17) {
            let d = fx.designed_d.unwrap();
            let rel = fx.design_rel.unwrap();
            assert_eq!(rel[0], d);
            assert!(fx.radius == r * hill());
        }
    }

    #[test]
    fn fx_is_one_unbound_fixture() {
        let f = fx_r(0.5);
        assert_eq!(f.len(), 1);
        let y = f[0].y0;
        let (rx, ry) = (y[4] - y[0], y[5] - y[1]);
        let (vx, vy) = (y[10] - y[6], y[11] - y[7]);
        let e = 0.5 * (vx * vx + vy * vy) - f[0].sys.gm_p / (rx * rx + ry * ry).sqrt();
        assert!(e > 0.0, "FX starts unbound about the planet");
    }
}
