//! Going back in a live run (ADR-041): to the same words as never having gone
//! back, and what is saved replays to the same words. With the shipped kernel,
//! its compact twin above a million tracers, and several moons on both, by
//! either method (ADR-046).
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::{Header, Receipt, Replay};
use cosmos_core::run4::TracerMethod;
use cosmos_core::session::{Mode, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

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
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The ring a player gets, or a small one in chunks as a large one is.
fn live(ctx: &GpuContext, n: u64, chunk: Option<usize>, method: TracerMethod) -> Session<GpuRing> {
    let (h, sc) = Header::ring_scenario(12, n).unwrap();
    let factor = h.encounter_hill_factor;
    let ring = match chunk {
        Some(c) => GpuRing::compact(ctx, &sc, h.dt, factor, c),
        None => GpuRing::new(ctx, &sc, h.dt, factor, None),
    };
    let ring = ring.unwrap().with_candidates(SeekCandidates::QUALIFIED);
    let mut s = Session::record(ring, h, Receipt::default()).unwrap();
    s.use_method(method).unwrap();
    s
}

/// Every word of the tracers, and the moons.
fn state(s: &Session<GpuRing>) -> (u64, u64, String) {
    let ring = s.backend();
    let sum = ring.sim.checksum_live(ring.client());
    let moons = ring.sim.moons().map(|m| (&m.list, &m.impacts));
    (s.tick(), sum, format!("{moons:?} {}", s.moon_mass()))
}

fn back_to(s: &mut Session<GpuRing>, tick: u64) {
    s.look_back().unwrap();
    if tick < s.tick() {
        assert!(s.rewind().unwrap(), "a copy of the start");
    }
    while !s.seek_done(tick) {
        s.seek_toward_capped(tick, 90, 0, u64::MAX).unwrap();
    }
}

/// What a player does, part by part. With `several`, two moons meet. Nothing
/// changes where a part ends: going back to there would make that change.
fn part(s: &mut Session<GpuRing>, k: usize, several: bool) {
    s.frame(2).unwrap();
    match k {
        1 => s.throw_moon_of(0, [0.7, 0.0], [0.1, 0.25]).unwrap(),
        2 if several => {
            s.throw_moon_of(0, [0.72, 0.0], [0.0; 2]).unwrap();
            _ = s.add_moon(1e-5, [0.85, 0.05], [-0.25, 0.0]).unwrap();
        }
        3 => _ = s.edit_mass_of(0, 3e-4).unwrap(),
        _ => {}
    }
    for b in [1, 1, 3, 40, 12, 7] {
        s.frame(b).unwrap();
    }
}

fn check(ctx: &GpuContext, n: u64, chunk: Option<usize>, several: bool) {
    for method in [TracerMethod::Kicks, TracerMethod::AboutMoons] {
        check_with(ctx, n, chunk, several, method);
    }
}

fn check_with(ctx: &GpuContext, n: u64, chunk: Option<usize>, several: bool, method: TracerMethod) {
    let name = format!("{n} {chunk:?} {several} {method:?}");
    let mut plain = live(ctx, n, chunk, method);
    let mut stops = Vec::new();
    for k in 0..4 {
        part(&mut plain, k, several);
        stops.push(state(&plain));
    }
    let (end, file) = (stops[3].clone(), plain.encode().unwrap());
    let moons = plain.moons().map(|m| m.len());
    assert_eq!(moons, several.then_some(1), "they merged");
    drop(plain);

    // Back to the end of a part, forward again, back again, and on from there.
    let mut s = live(ctx, n, chunk, method);
    (0..4).for_each(|k| part(&mut s, k, several));
    for k in [2, 0, 1] {
        back_to(&mut s, stops[k].0);
        assert_eq!(state(&s), stops[k], "{name}: back to {k}");
        back_to(&mut s, end.0);
        assert_eq!(state(&s), end, "{name}: forward again");
        back_to(&mut s, stops[k].0);
        s.go_on().unwrap();
        assert_eq!(s.mode(), Mode::Recording);
        (k + 1..4).for_each(|k| part(&mut s, k, several));
        assert_eq!(state(&s), end, "{name}: on from {k}");
        assert_eq!(s.encode().unwrap(), file, "{name}: the file");
    }

    // Another throw instead, saved and replayed.
    back_to(&mut s, stops[0].0);
    s.go_on().unwrap();
    s.throw_moon_of(0, [0.0, 0.8], [0.2, 0.1]).unwrap();
    part(&mut s, 0, several);
    let other = state(&s);
    assert_ne!(other.1, stops[1].1);
    assert_eq!(s.method(), method);
    let replay = Arc::new(Replay::decode(&s.encode().unwrap()).unwrap());
    assert_eq!(replay.method(), method);
    let ring = s.backend();
    assert_eq!(ring.sim.upload_bytes, ring.analytic_upload_bytes, "{name}");
    drop(s);
    let mut p = Session::play(replay, |r, sc| {
        let (dt, factor) = (r.header().dt, r.header().encounter_hill_factor);
        match chunk {
            Some(c) => GpuRing::compact(ctx, &sc, dt, factor, c),
            None => GpuRing::new(ctx, &sc, dt, factor, None),
        }
    })
    .unwrap();
    while !p.is_finished() {
        p.frame(50).unwrap();
    }
    assert_eq!(state(&p), other, "{name}: replayed");
}

#[test]
fn a_small_ring_goes_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    check(ctx, 20_001, None, false);
    check(ctx, 20_001, None, true);
}

#[test]
fn a_ring_in_chunks_goes_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    check(ctx, 20_001, Some(6_000), false);
    check(ctx, 20_001, Some(6_000), true);
}

/// At the sizes a player has: the largest plain ring and one above it.
#[test]
fn a_million_tracers_and_more_go_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for n in [1_000_000, 2_500_000] {
        check(ctx, n, None, false);
        check(ctx, n, None, true);
    }
}
