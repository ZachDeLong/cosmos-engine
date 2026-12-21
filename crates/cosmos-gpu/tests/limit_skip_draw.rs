//! EXP-050 addendum 1, supplementary: standalone D (skip-draw alone, no
//! shared window, not fused) refuses a request past the real last supported
//! tick before any part of it runs. This closes the coverage gap disclosed
//! in docs/validation/phase-wrap-guard-results.md; `limit_guards.rs` (G1)
//! covers the other modes and is unchanged.
//!
//! Skips without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::LAST_SUPPORTED_TICK as L;
use cosmos_core::scenario::ring_fixture;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::{ReplayMode, RingSim};
use cosmos_gpu::ring_session::hill_radius;
use cosmos_gpu::wh::GpuWhError;

#[test]
fn standalone_skip_draw_refuses_past_the_real_limit() {
    let ctx = match GpuContext::new() {
        Ok(c) => c,
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => return eprintln!("SKIP: no Vulkan GPU available ({e})"),
    };
    let c = &ctx.client;
    let d = ReplayMode {
        shared_window: false,
        fused: false,
        skip_draw: true,
    };
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let mut sim = RingSim::new(&ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0)).unwrap();
    sim.step = L - 5;
    let seen = |s: &RingSim| {
        (
            (s.step, s.dispatches, s.upload_bytes, s.copy_bytes),
            s.checksum_live(c),
            s.read_state(c),
        )
    };
    let before = seen(&sim);
    // A valid prefix then past L (ends at L + 1), an end at 2^32, and a
    // total that overflows u64; each with `draw_last` on and off.
    for batches in [&[3u64, 3][..], &[2, 5], &[1, u64::MAX]] {
        for draw_last in [true, false] {
            let r = sim.try_advance_batches(c, batches, d, draw_last);
            assert!(matches!(r, Err(GpuWhError::Clock(_))), "{batches:?}: {r:?}");
        }
    }
    assert!(seen(&sim) == before, "a refusal changed something");
    // Usable afterwards, up to exactly L and no further.
    sim.try_advance_batches(c, &[2, 3], d, true).unwrap();
    assert_eq!(sim.step, L);
    assert!(sim.dispatches > before.0.1);
    let at_l = seen(&sim);
    assert!(sim.try_advance_batches(c, &[1], d, true).is_err());
    assert!(seen(&sim) == at_l, "a refusal at L changed something");
}
