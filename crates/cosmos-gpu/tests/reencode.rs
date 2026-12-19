//! EXP-043 re-encoding: CPU only, no GPU needed. A fallback result written
//! back to the ring goes through `polar_encode`, which must reproduce
//! `polar_init` bitwise and round-trip within f32 precision.

use cosmos_core::Vec3;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::wh::{polar_decode_fresh, polar_encode, polar_init};
use cosmos_reference::wh::WhTracers;

#[test]
fn polar_encode_matches_polar_init_bitwise() {
    let sc = ring_fixture(512, 12, true);
    let dt = sc.period / 16.0;
    let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let (st, pa, cl) = polar_init(&wh, dt).unwrap();
    for i in 0..wh.r.len() {
        let (s, p, c) = polar_encode(wh.gm_central, dt, wh.r[i], wh.v[i]).unwrap();
        assert_eq!(s, st[4 * i..4 * i + 4], "state {i}");
        assert_eq!(p, pa[4 * i..4 * i + 4], "params {i}");
        assert_eq!(c, cl[2 * i..2 * i + 2], "clock {i}");
    }
}

#[test]
fn reencode_round_trip_within_f32_precision() {
    let sc = ring_fixture(512, 12, true);
    let dt = sc.period / 16.0;
    let wh = WhTracers::new(&sc.state, &sc.force, dt).unwrap();
    let mut worst = (0.0f64, 0.0f64);
    for i in 0..wh.r.len() {
        // Perturb the state off the circular orbit, as a fallback result is.
        let r = wh.r[i] * 1.01;
        let v = wh.v[i] * 0.98 + Vec3::new(0.01, -0.02, 0.0);
        let (s, p, c) = polar_encode(wh.gm_central, dt, r, v).unwrap();
        let (r2, v2) = polar_decode_fresh(s, p, c);
        worst.0 = worst.0.max((r2 - r).norm() / r.norm());
        worst.1 = worst.1.max((v2 - v).norm() / v.norm());
    }
    // f32 carries 2⁻²⁴ ≈ 6e-8 relative; allow a few roundings.
    assert!(worst.0 < 3e-7 && worst.1 < 3e-7, "{worst:?}");
}

#[test]
fn polar_encode_refuses_non_planar_states() {
    let r = Vec3::new(1.0, 0.0, 1e-6);
    assert!(polar_encode(1.0, 0.1, r, Vec3::new(0.0, 1.0, 0.0)).is_none());
}
