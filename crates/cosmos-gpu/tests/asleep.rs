//! A ring and a belt that waited in ordinary memory go on with the same bits (ADR-063).

use cosmos_core::replay::Receipt;
use cosmos_core::run4::MoonState;
use cosmos_core::scenario::RingKind;
use cosmos_core::session::Session;
use cosmos_gpu::GpuContext;
use cosmos_gpu::asleep::{Asleep, has_room};
use cosmos_gpu::belt::Belt;
use cosmos_gpu::loading::{Progress, ring_in};
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use cosmos_reference::belt::Heavies;
use cosmos_reference::belt_run::{heavies, start};
use std::sync::OnceLock;

fn gpu() -> Option<&'static GpuContext> {
    static GPU: OnceLock<Option<GpuContext>> = OnceLock::new();
    let open = || match GpuContext::new() {
        Ok(gpu) => Some(gpu),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => panic!("{e}"),
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    };
    GPU.get_or_init(open).as_ref()
}

/// Saturn's ring in three chunks, with solid moons and a saved start.
fn ring(ctx: &GpuContext) -> Session<GpuRing> {
    let made = ring_in(
        ctx,
        RingKind::Saturn,
        7,
        50_000,
        20_000,
        2,
        &Progress::default(),
    );
    let (header, ring) = made.unwrap();
    let ring = ring.with_candidates(SeekCandidates::QUALIFIED);
    let none: Vec<MoonState> = vec![];
    let mut run =
        Session::record_with_moons(ring, header, Receipt::default(), "Saturn's ring", none)
            .unwrap();
    run.set_solid(true).unwrap();
    run
}

fn bits(ctx: &GpuContext, run: &Session<GpuRing>) -> Vec<u32> {
    let sim = &run.backend().sim;
    let state = sim.read_state(&ctx.client);
    let mut all: Vec<u32> = state.as_flattened().iter().map(|x| x.to_bits()).collect();
    all.extend(sim.read_tilts(&ctx.client).unwrap());
    all.extend(sim.read_enc_min(&ctx.client).iter().map(|x| x.to_bits()));
    all
}

#[test]
fn a_ring_that_slept_goes_on_as_if_it_had_not() {
    let Some(ctx) = gpu() else { return };
    let play = |sleeps: bool| {
        let mut run = ring(ctx);
        run.frame(3).unwrap();
        run.add_moon(1e-5, [1.0, 0.0], [-0.2, -0.03]).unwrap();
        for _ in 0..30 {
            run.frame(1).unwrap();
        }
        let mut after = vec![];
        if sleeps {
            let before = bits(ctx, &run);
            let mut asleep = Asleep::default();
            let ring = run.waiting_backend_mut();
            // State, orbits, clock, closest and flags of three chunks and their tilts, and
            // the saved start: three of each that changes, and the tilts again.
            let mut n = 1;
            while ring.sleep(ctx, &mut asleep) {
                n += 1;
            }
            assert_eq!(n, 3 * 5 + 3 + 3 * 3 + 3);
            // Nothing of it is left on the card but what a stand-in takes.
            assert!(asleep.bytes() > 50_000 * 60, "{}", asleep.bytes());
            while ring.wake(ctx, &mut asleep) {}
            assert_eq!(asleep.bytes(), 0);
            after = before;
        }
        if sleeps {
            assert_eq!(bits(ctx, &run), after, "woken up");
        }
        for _ in 0..40 {
            run.frame(1).unwrap();
        }
        let end = bits(ctx, &run);
        // And back to its start, which slept too.
        run.look_back().unwrap();
        assert!(run.rewind().unwrap());
        let start = bits(ctx, &run);
        (end, start)
    };
    let (one, other) = (play(false), play(true));
    assert!(one.0.iter().any(|x| *x != 0));
    assert!(one.0 == other.0, "another end");
    assert!(one.1 == other.1, "another start");
}

#[test]
fn a_belt_that_slept_goes_on_as_if_it_had_not() {
    let Some(ctx) = gpu() else { return };
    let start = start(3, 30_000);
    let all = cosmos_reference::belt_run::block(&start, 0);
    let play = |sleeps: bool| {
        let h: Heavies = heavies(&start);
        let mut belt = Belt::new(&ctx.client, &all[..10_000], h);
        belt.add(&ctx.client, &all[10_000..]);
        belt.advance(&ctx.client, 5, None);
        if sleeps {
            let hash = belt.hash(&ctx.client);
            let mut asleep = Asleep::default();
            assert!(belt.sleep(&ctx.client, &mut asleep));
            assert!(!belt.sleep(&ctx.client, &mut asleep));
            assert_eq!((asleep.bytes(), belt.len()), (belt.bytes(), 30_000));
            assert!(belt.wake(&ctx.client, &mut asleep));
            assert!(!belt.wake(&ctx.client, &mut asleep));
            assert_eq!(belt.hash(&ctx.client), hash);
        }
        belt.advance(&ctx.client, 5, None);
        belt.hash(&ctx.client)
    };
    assert_eq!(play(false), play(true));
}

#[test]
fn nobody_can_sleep_where_there_is_no_room() {
    assert!(has_room(0));
    assert!(!cfg!(windows) || !has_room(1 << 50));
}
