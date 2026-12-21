//! EXP-050 G1 (docs/validation/phase-wrap-guard-protocol.md), GPU part:
//! at the real last supported tick L = 2³² − 2, every GPU layer refuses a
//! request that would pass it before any part of it runs. That covers the
//! ring, the session backend, comparison twins in lockstep, and the research
//! paths. A refusal leaves the step, `checksum_live`, the state and every
//! counter unchanged, and a valid request still runs afterwards. The ring
//! is placed through its public step (no 2³² real steps). The core session
//! layer is tested with a counting backend in `cosmos-core`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::LAST_SUPPORTED_TICK as L;
use cosmos_core::scenario::ring_fixture;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::lab::{LabCfg, LabSim};
use cosmos_gpu::ring::{ReplayMode, RingSim};
use cosmos_gpu::ring_session::{GpuRing, hill_radius};
use cosmos_gpu::wh::{GpuWhError, Variant};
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

fn modes() -> [ReplayMode; 3] {
    [
        ReplayMode::default(),
        ReplayMode {
            shared_window: true,
            fused: false,
            skip_draw: false,
        },
        ReplayMode {
            shared_window: true,
            fused: true,
            skip_draw: true,
        },
    ]
}

fn clock_err<T: std::fmt::Debug>(r: Result<T, GpuWhError>) {
    assert!(
        matches!(r, Err(GpuWhError::Clock(_))),
        "expected a clock refusal, got {r:?}"
    );
}

fn ring(ctx: &GpuContext, at: u64) -> RingSim {
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let mut sim = RingSim::new(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0)).unwrap();
    sim.step = at;
    sim
}

/// Single requests and batch groups ending at L + 1 (2³² − 1), at 2³² and
/// at u64 overflow are refused with nothing changed, including a valid
/// prefix followed by a batch past L; ends at L − 1 and L then run.
#[test]
fn ring_refuses_past_the_real_limit_in_every_mode() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    for mode in modes() {
        let mut sim = ring(ctx, L - 5);
        let before = seen(ctx, &sim);
        for steps in [6, 7, u64::MAX] {
            clock_err(sim.try_advance(&ctx.client, steps));
        }
        for batches in [&[3u64, 3][..], &[2, 2, 3], &[4, 1 << 32], &[1, u64::MAX]] {
            clock_err(sim.try_advance_batches(&ctx.client, batches, mode, true));
        }
        assert_eq!(seen(ctx, &sim), before, "{mode:?}");
        // Usable afterwards: ends at L - 1 and at L run.
        sim.try_advance_batches(&ctx.client, &[2, 2], mode, true)
            .unwrap();
        assert_eq!(sim.step, L - 1);
        sim.try_advance(&ctx.client, 1).unwrap();
        assert_eq!(sim.step, L);
        assert!(sim.dispatches > before.dispatches);
        let at_l = seen(ctx, &sim);
        clock_err(sim.try_advance(&ctx.client, 1));
        clock_err(sim.try_advance_batches(&ctx.client, &[1], mode, true));
        assert_eq!(seen(ctx, &sim), at_l);
        // A zero-step request at L is allowed (it only redraws).
        sim.try_advance_batches(&ctx.client, &[], mode, true)
            .unwrap();
        assert_eq!(sim.step, L);
    }
}

/// The session backend refuses before any counter moves, and two rings in
/// lockstep (a comparison's primary and twin) refuse identically.
#[test]
fn backend_and_twins_refuse_before_counting() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let mut rings: Vec<GpuRing> = (0..2)
        .map(|_| {
            let mut g = GpuRing::new(ctx, &sc, dt, 3.0, None).unwrap();
            g.sim.step = L - 4;
            g
        })
        .collect();
    let before: Vec<_> = rings
        .iter()
        .map(|g| (g.analytic_upload_bytes, seen(ctx, &g.sim)))
        .collect();
    for g in rings.iter_mut() {
        assert!(RingBackend::advance_batches(g, &[2, 3], true).is_err());
        assert!(RingBackend::advance(g, 5).is_err());
        assert!(RingBackend::advance(g, u64::MAX).is_err());
    }
    let after: Vec<_> = rings
        .iter()
        .map(|g| (g.analytic_upload_bytes, seen(ctx, &g.sim)))
        .collect();
    assert_eq!(after, before);
    for g in rings.iter_mut() {
        RingBackend::advance_batches(g, &[1, 3], true).unwrap();
        assert_eq!(g.sim.step, L);
    }
    assert_eq!(
        seen(ctx, &rings[0].sim).checksum,
        seen(ctx, &rings[1].sim).checksum,
        "the twins stay in lockstep"
    );
}

#[test]
fn experimental_kernel_ring_refuses_past_the_limit() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(256, 20261217, true);
    let dt = sc.period / 16.0;
    let cfg = XCfg::parse("baseline").unwrap();
    let mut sim = RingSim::new_x(ctx, &sc, dt, 3.0 * hill_radius(1e-5, 1.0), cfg).unwrap();
    sim.step = L - 9;
    let before = seen(ctx, &sim);
    clock_err(sim.try_advance(&ctx.client, 10));
    clock_err(sim.try_advance_batches(&ctx.client, &[4, 6], ReplayMode::default(), true));
    assert_eq!(seen(ctx, &sim), before);
    sim.try_advance(&ctx.client, 9).unwrap();
    assert_eq!(sim.step, L);
}

#[test]
fn gpu_wh_refuses_runs_past_the_limit() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let sc = ring_fixture(64, 20261217, true);
    for v in [Variant::Polar, Variant::Cartesian] {
        for n in [L + 1, 1 << 32] {
            let r = cosmos_gpu::wh::run(ctx, v, &sc, n, 1, 1.0, None, false, None);
            assert!(matches!(r, Err(GpuWhError::Clock(_))), "{v:?} {n}");
        }
    }
}

#[test]
#[should_panic(expected = "simulation limit")]
fn lab_refuses_past_the_limit() {
    let Some(ctx) = context() else {
        panic!("simulation limit (no GPU: skipped)")
    };
    let _g = exclusive();
    let sc = ring_fixture(64, 20261217, true);
    let dt = sc.period / 16.0;
    let mut lab = LabSim::new(ctx, &sc, dt, LabCfg::ALL32, None).unwrap();
    lab.step = L - 8;
    lab.advance(&ctx.client, 9);
}
