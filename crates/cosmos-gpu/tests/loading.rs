//! Large rings made by several threads (docs/LOADING.md) against those made the
//! plain way, bit for bit, and what happens to one that is cancelled.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::Header;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::{self, Progress, Stopped};
use cosmos_gpu::rehearsal::Rehearsal;
use cosmos_gpu::ring_session::GpuRing;
use std::sync::{Mutex, MutexGuard, OnceLock};

fn turn() -> Option<(&'static GpuContext, MutexGuard<'static, ()>)> {
    static GPU: OnceLock<Option<GpuContext>> = OnceLock::new();
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let gpu = GPU.get_or_init(|| match GpuContext::new() {
        Ok(gpu) => Some(gpu),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    });
    Some((gpu.as_ref()?, turn))
}

/// Whatever the chunks and threads, every word on the device and the record's
/// header are the same.
#[test]
fn the_ring_is_the_same_to_the_last_bit() {
    let Some((ctx, _turn)) = turn() else { return };
    for (seed, n, chunk, threads) in [
        (12, 1, 1, 1),
        (12, 40_003, 11_000, 3),
        (7, 100_000, 25_001, 8),
        (3, 250_000, 8_000_000, 16),
        (12, 8192 * 5, 8192, 2),
    ] {
        let (header, sc) = Header::ring_scenario(seed, n).unwrap();
        let factor = header.encounter_hill_factor;
        let old = GpuRing::compact(ctx, &sc, header.dt, factor, chunk).unwrap();
        let progress = Progress::default();
        let (made, new) = loading::ring_in(ctx, seed, n, chunk, threads, &progress).unwrap();
        assert_eq!(made, header, "{n} tracers in {chunk}s");
        let words = |r: &GpuRing| r.sim.read_device(&ctx.client).expect("a large ring");
        assert!(words(&old) == words(&new), "{n} tracers in {chunk}s");
        assert_eq!(progress.share(), 1.0);
        let rest = |r: &GpuRing| {
            let s = &r.sim;
            let moon = format!("{:?}", s.two_body);
            (s.n, s.dt, s.step, moon, s.encounter_radius)
        };
        assert_eq!(rest(&old), rest(&new));
        assert_eq!(old.sim.upload_bytes, new.sim.upload_bytes);
    }
}

/// A cancelled ring stops early, and the next one is not affected.
#[test]
fn a_ring_can_be_cancelled() {
    let Some((ctx, _turn)) = turn() else { return };
    let progress = Progress::default();
    let stopped = std::thread::scope(|s| {
        s.spawn(|| {
            while progress.share() < 0.1 {
                std::thread::yield_now();
            }
            progress.cancel();
        });
        loading::ring_in(ctx, 12, 20_000_000, 8_000_000, 4, &progress)
    });
    assert_eq!(stopped.err(), Some(Stopped::Cancelled));
    assert!(progress.share() < 0.9, "{}", progress.share());
    let progress = Progress::default();
    let (header, _) = loading::ring_in(ctx, 12, 50_000, 20_000, 4, &progress).unwrap();
    assert_eq!(header, Header::ring(12, 50_000).unwrap());
}

/// Compiling kernels beside a running ring does not change that ring, whether
/// it goes on to its end or is broken off.
#[test]
fn a_rehearsal_leaves_a_running_ring_alone() {
    let Some((ctx, _turn)) = turn() else { return };
    let ring = || {
        let progress = Progress::default();
        let made = loading::ring_in(ctx, 12, 50_000, 20_000, 4, &progress);
        made.unwrap().1
    };
    let words = |r: &GpuRing| r.sim.read_device(&ctx.client).expect("a large ring");
    for whole in [false, true] {
        let rehearsal = Rehearsal::start(ctx);
        let (mut beside, mut steps) = (ring(), 0);
        while !(rehearsal.is_over() || !whole && steps == 5) {
            beside.advance(2).unwrap();
            steps += 1;
        }
        rehearsal.wait_for_first();
        drop(rehearsal);
        let mut alone = ring();
        for _ in 0..steps {
            alone.advance(2).unwrap();
        }
        assert!(words(&beside) == words(&alone), "after {steps} batches");
    }
}
