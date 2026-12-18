//! Phase 0A acceptance tests (docs/PLAN.md §1).
//!
//! Circular-binary gates are the plan's proposed CI thresholds. Thresholds for
//! the other cases were set after the first measured run and say so; they
//! guard against regressions, not against physics we have not checked.

use cosmos_core::Softening;
use cosmos_reference::experiments::{
    circular_binary_run, eccentric_binary_run, plummer_snapshot, ring_convergence,
};

fn assert_ratio(name: &str, coarse: f64, fine: f64) {
    let r = coarse / fine;
    assert!(
        (3.0..=5.0).contains(&r),
        "{name}: error ratio {r} outside [3, 5] ({coarse:e} -> {fine:e})"
    );
}

/// Plan §1: ten periods at 128, 256, 512 steps per period.
#[test]
fn circular_binary_plan_gates() {
    let runs: Vec<_> = [128, 256, 512]
        .iter()
        .map(|&s| circular_binary_run(s, 10))
        .collect();
    for m in &runs {
        assert!(m.all_finite, "{} spp: non-finite state", m.steps_per_period);
        assert!(
            m.max_com_drift <= 1e-10,
            "{} spp: barycentre drift {:e}",
            m.steps_per_period,
            m.max_com_drift
        );
        // Leapfrog conserves angular momentum to round-off for central forces.
        assert!(m.peak_rel_lz_err < 1e-13, "Lz err {:e}", m.peak_rel_lz_err);
    }
    assert_ratio("128->256", runs[0].max_pos_err, runs[1].max_pos_err);
    assert_ratio("256->512", runs[1].max_pos_err, runs[2].max_pos_err);
}

/// The plan's independent double-precision sanity values (not Rust results),
/// given to about six significant figures.
#[test]
fn circular_binary_matches_independent_calculation() {
    let expected = [
        (128, 0.0506374, 1.4463e-6),
        (256, 0.0126692, 9.0637e-8),
        (512, 0.00316787, 5.6687e-9),
    ];
    for (spp, pos, de) in expected {
        let m = circular_binary_run(spp, 10);
        let rp = (m.max_pos_err - pos).abs() / pos;
        let re = (m.peak_rel_energy_err - de).abs() / de;
        assert!(
            rp < 2e-5,
            "{spp} spp: pos err {:e} vs {pos:e}",
            m.max_pos_err
        );
        assert!(
            re < 1e-4,
            "{spp} spp: energy err {:e} vs {de:e}",
            m.peak_rel_energy_err
        );
    }
}

/// e = 0.5 against the analytic Kepler solution. The asymptotic second-order
/// regime starts near 512 steps per period (first run: ratios 3.96, 4.00);
/// below that, fixed steps under-resolve periapsis.
#[test]
fn eccentric_binary_converges_second_order() {
    let runs: Vec<_> = [512, 1024, 2048]
        .iter()
        .map(|&s| eccentric_binary_run(0.5, s, 10).expect("Kepler reference"))
        .collect();
    for m in &runs {
        assert!(m.all_finite);
        assert!(m.peak_rel_lz_err < 1e-13, "Lz err {:e}", m.peak_rel_lz_err);
    }
    assert_ratio("512->1024", runs[0].max_pos_err, runs[1].max_pos_err);
    assert_ratio("1024->2048", runs[1].max_pos_err, runs[2].max_pos_err);
}

/// Seeded snapshot: frozen IC hash, two independent summation orders agree,
/// and the pairwise sum has no net internal force.
#[test]
fn plummer_snapshot_is_reproducible_and_consistent() {
    let s = plummer_snapshot(1024, 20261217, Softening::Plummer { eps: 1.0 / 128.0 });
    assert_eq!(
        s.state_hash, 0x7a82_eae6_7f9c_1abe,
        "seeded initial conditions changed; every baseline is invalidated"
    );
    assert!(s.max_order_rel_diff < 1e-12, "{:e}", s.max_order_rel_diff);
    assert!(
        s.net_force_residual_pairwise < 1e-14,
        "{:e}",
        s.net_force_residual_pairwise
    );
    assert!(
        s.net_force_residual_reverse < 1e-14,
        "{:e}",
        s.net_force_residual_reverse
    );
}

/// Planet–moon–tracer fixture: RK4 reference is converged far below the
/// leapfrog errors, and leapfrog converges at second order towards it.
#[test]
fn ring_fixture_leapfrog_converges_to_rk4() {
    let r = ring_convergence(128, 20261217, 3, &[128, 256, 512], 2048);
    assert!(
        r.rk4_self_rel_diff < 1e-10,
        "RK4 self diff {:e}",
        r.rk4_self_rel_diff
    );
    let e: Vec<f64> = r.rows.iter().map(|x| x.max_tracer_rel_err).collect();
    assert!(
        e[2] > 100.0 * r.rk4_self_rel_diff,
        "reference not converged enough"
    );
    assert_ratio("ring 128->256", e[0], e[1]);
    assert_ratio("ring 256->512", e[1], e[2]);
}
