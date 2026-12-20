//! EXP-049 G1 (docs/validation/phase-wrap-fix-registration.md): every guard
//! refuses a request that would overflow the step clock, or that would take
//! a path without the wrap fix to step 2³² − 1, before any part of it runs.
//! Each is tried with a valid prefix followed by an overflowing batch.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::scenario::ring_fixture;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::lab::{LabCfg, LabSim};
use cosmos_gpu::ring::{ReplayMode, RingSim};
use cosmos_gpu::ring_session::{GpuRing, hill_radius};
use cosmos_gpu::wh::{GpuWhError, UNFIXED_FIRST_UNSUPPORTED_STEP, Variant};
use cosmos_gpu::wh_x::XCfg;
use std::sync::{Mutex, MutexGuard, OnceLock};

fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    })
    .as_ref()
}

fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Everything a refused call must leave unchanged.
#[derive(Debug, PartialEq)]
struct Seen {
    step: u64,
    dispatches: u64,
    upload_bytes: u64,
    copy_bytes: u64,
    checksum: u64,
    state: Vec<[f32; 4]>,
}

fn seen(ctx: &GpuContext, sim: &RingSim) -> Seen {
    cubecl::future::block_on(ctx.client.sync()).unwrap();
    Seen {
        step: sim.step,
        dispatches: sim.dispatches,
        upload_bytes: sim.upload_bytes,
        copy_bytes: sim.copy_bytes,
        checksum: sim.checksum_live(&ctx.client),
        state: sim.read_state(&ctx.client),
    }
}

fn fused() -> ReplayMode {
    ReplayMode {
        shared_window: true,
        fused: true,
        skip_draw: true,
    }
}

fn clock_err<T: std::fmt::Debug>(r: Result<T, GpuWhError>) {
    assert!(
        matches!(r, Err(GpuWhError::Clock(_))),
        "expected a clock refusal, got {r:?}"
    );
}

#[test]
fn ring_refuses_u64_overflow_before_any_batch() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let mut sim = RingSim::new(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0)).unwrap();
    sim.step = u64::MAX - 10;
    let before = seen(ctx, &sim);
    clock_err(sim.try_advance(&ctx.client, 20));
    for mode in [ReplayMode::default(), fused()] {
        clock_err(sim.try_advance_batches(&ctx.client, &[5, 10], mode, true));
        clock_err(sim.try_advance_batches(&ctx.client, &[5, u64::MAX], mode, true));
    }
    assert_eq!(seen(ctx, &sim), before);
}

#[test]
fn experimental_kernel_refuses_the_unfixed_boundary() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let cfg = XCfg {
        params: false,
        clock: false,
        fold: false,
        kahan: false,
        vel: false,
        drift: false,
        invariant: false,
    };
    let mut sim = RingSim::new_x(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0), cfg).unwrap();
    sim.step = (1u64 << 32) - 10;
    let before = seen(ctx, &sim);
    clock_err(sim.try_advance(&ctx.client, 9));
    clock_err(sim.try_advance_batches(&ctx.client, &[4, 5], ReplayMode::default(), true));
    assert_eq!(seen(ctx, &sim), before);
    // One step short of the boundary is still allowed.
    sim.try_advance(&ctx.client, 8).unwrap();
    assert_eq!(sim.step, UNFIXED_FIRST_UNSUPPORTED_STEP - 1);
}

#[test]
fn session_backend_refuses_before_counting() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let mut g = GpuRing::new(ctx, &sc, dt, 3.0, None).unwrap();
    g.sim.step = u64::MAX - 10;
    let analytic = g.analytic_upload_bytes;
    let before = seen(ctx, &g.sim);
    assert!(RingBackend::advance_batches(&mut g, &[5, 10], true).is_err());
    assert!(RingBackend::advance(&mut g, 20).is_err());
    assert_eq!(g.analytic_upload_bytes, analytic);
    assert_eq!(seen(ctx, &g.sim), before);
}

#[test]
fn gpu_wh_refuses_runs_reaching_the_unfixed_boundary() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(64, 20261217, true);
    for v in [Variant::Polar, Variant::Cartesian] {
        let r = cosmos_gpu::wh::run(
            ctx,
            v,
            &sc,
            UNFIXED_FIRST_UNSUPPORTED_STEP,
            1,
            1.0,
            None,
            false,
            None,
        );
        assert!(matches!(r, Err(GpuWhError::Clock(_))));
    }
}

#[test]
#[should_panic(expected = "unsupported 2^32 boundary")]
fn lab_refuses_the_unfixed_boundary() {
    let Some(ctx) = context() else {
        panic!("unsupported 2^32 boundary (no GPU: skipped)")
    };
    let _g = exclusive();
    let sc = ring_fixture(64, 20261217, true);
    let dt = sc.period / 16.0;
    let mut lab = LabSim::new(ctx, &sc, dt, LabCfg::ALL32, None).unwrap();
    lab.step = (1u64 << 32) - 10;
    lab.advance(&ctx.client, 9);
}

/// EXP-049 A2: the first-encounter encoding is a bijection on [1, 2⁶⁴ − 1]
/// that never produces the "none" pair (host side; R2f runs it at scale).
#[test]
fn first_encounter_encoding_round_trips() {
    use cosmos_gpu::wh::{decode_first_encounter, encode_first_encounter};
    assert_eq!(decode_first_encounter(u32::MAX, 0), None);
    assert_eq!(encode_first_encounter((1 << 32) - 1), (0, 0));
    assert_eq!(encode_first_encounter((1 << 32) - 2), (u32::MAX - 1, 0));
    assert_eq!(encode_first_encounter(1 << 32), (0, 1));
    assert_eq!(encode_first_encounter((2 << 32) - 1), (u32::MAX, 1));
    for s in [
        1u64,
        2,
        (1 << 32) - 2,
        (1 << 32) - 1,
        1 << 32,
        (1 << 32) + 1,
        1 << 63,
        u64::MAX,
    ] {
        let (a, b) = encode_first_encounter(s);
        assert_ne!((a, b), (u32::MAX, 0));
        assert_eq!(decode_first_encounter(a, b), Some(s));
    }
}
