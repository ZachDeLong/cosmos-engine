//! Moving the moon (ADR-037, exploratory): the removal pass, its replay by
//! every path a run can take, and the removed set against the f64 method.
//!
//! None of this is an accuracy claim about close passes. It checks that the
//! rule is applied as stated and that a run with moves is reproducible.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::{Header, Receipt, Replay};
use cosmos_core::session::{RingBackend, Session, SessionError};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::{GpuRing, GpuRingError, SeekCandidates};
use cosmos_gpu::wh_x::XCfg;
use cosmos_reference::replay::{CpuRing, preflight};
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

fn record(ctx: &GpuContext, seed: u64, n: u64) -> Session<GpuRing> {
    let (header, sc) = Header::ring_scenario(seed, n).unwrap();
    let ring = GpuRing::for_record(ctx, &header, &sc).unwrap();
    Session::record(ring, header, Receipt::default()).unwrap()
}

fn play(ctx: &GpuContext, r: &Arc<Replay>, c: SeekCandidates) -> Session<GpuRing> {
    Session::play(Arc::clone(r), |r, sc| {
        preflight(r, &sc).map_err(GpuRingError)?;
        GpuRing::for_record_with(ctx, r.header(), &sc, c)
    })
    .unwrap()
}

/// Every mutable device word: state, diagnostics, closest approaches and
/// drawable outputs.
fn words(s: &Session<GpuRing>) -> u64 {
    s.backend().sim.checksum_live(s.backend().client())
}

fn removed(s: &Session<GpuRing>) -> Vec<bool> {
    let d = s.backend().sim.read_diag(s.backend().client());
    d.chunks(8).map(|w| w[7] == 1).collect()
}

/// Two moves and a mass edit, in batches of several lengths.
fn busy_run(ctx: &GpuContext) -> (Session<GpuRing>, Vec<(u64, u64)>) {
    let mut s = record(ctx, 12, 4096);
    let mut seen = Vec::new();
    let mut go = |s: &mut Session<GpuRing>, batches: &[u64]| {
        for &b in batches {
            s.frame(b).unwrap();
            seen.push((s.tick(), words(s)));
        }
    };
    go(&mut s, &[100, 1, 49]);
    s.move_moon([0.7, 0.0]).unwrap();
    go(&mut s, &[1; 40]);
    go(&mut s, &[160]);
    s.edit_moon_mass(6e-5).unwrap();
    go(&mut s, &[7, 193]);
    s.move_moon([0.0, -0.62]).unwrap();
    go(&mut s, &[50, 3, 147]);
    (s, seen)
}

#[test]
fn a_run_with_moves_replays_to_the_same_words_by_every_path() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (live, seen) = busy_run(ctx);
    let end = words(&live);
    let sum = live.backend().sim.summary(live.backend().client());
    assert!(sum.moon_moved && sum.removed_tracers > 0);
    assert_eq!(
        sum.removed_tracers as usize,
        removed(&live).iter().filter(|g| **g).count()
    );
    let r = Arc::new(Replay::decode(&live.encode().unwrap()).unwrap());
    assert_eq!(r.moves().count(), 2);

    // One-step frames.
    let mut p = play(ctx, &r, SeekCandidates::INCUMBENT);
    while !p.is_finished() {
        p.frame(1).unwrap();
    }
    assert_eq!(words(&p), end);
    assert_eq!(p.backend().sim.summary(p.backend().client()), sum);

    // Seeks, in the shipped configuration (batches fused between events) and
    // the plain one: every recorded boundary without an event at it, forward
    // and then back past both moves.
    let events: Vec<u64> = vec![150, 350, 550];
    let mut ticks: Vec<(u64, u64)> = seen
        .into_iter()
        .filter(|(t, _)| !events.contains(t) && (*t < 151 || *t > 185))
        .collect();
    ticks.extend(ticks.clone().into_iter().rev());
    for c in [SeekCandidates::QUALIFIED, SeekCandidates::INCUMBENT] {
        let mut p = play(ctx, &r, c);
        for &(t, want) in &ticks {
            if t < p.tick() && !p.rewind().unwrap() {
                p = play(ctx, &r, c);
            }
            while !p.seek_done(t) {
                p.seek_toward_capped(t, 4096, 0, u64::MAX).unwrap();
            }
            assert_eq!(p.tick(), t);
            assert_eq!(words(&p), want, "{} at tick {t}", c.label());
        }
    }
}

#[test]
fn removal_starts_with_the_first_move_and_is_not_a_numerical_failure() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut s = record(ctx, 12, 4096);
    s.frame(200).unwrap();
    // A massive moon at 1.0 flags tracers at the outer edge; without a move
    // they are only flagged.
    s.edit_moon_mass(3e-4).unwrap();
    s.frame(400).unwrap();
    let c = s.backend().client().clone();
    let a = s.backend().sim.summary(&c);
    assert!(a.encounter_tracers > 0, "the setup must flag someone");
    assert!(!a.moon_moved && a.removed_tracers == 0);
    assert!(removed(&s).iter().all(|g| !g));

    s.edit_moon_mass(1e-5).unwrap();
    let state = s.backend().sim.read_state(&c);
    let failed_before = a.failed_tracers;
    s.move_moon([0.7, 0.0]).unwrap();
    let same = |x: &[[f32; 4]], y: &[[f32; 4]]| {
        x.iter()
            .zip(y)
            .all(|(p, q)| p.map(f32::to_bits) == q.map(f32::to_bits))
    };
    assert!(same(&state, &s.backend().sim.read_state(&c)));
    // The closest approach starts at the present distance.
    let (p, _) = s.backend().sim.read_outputs(&c);
    let d = p
        .iter()
        .map(|p| (p[0] as f64 - 0.7).hypot(p[1] as f64))
        .fold(f64::INFINITY, f64::min);
    let got = s.backend().sim.summary(&c).min_moon_distance;
    assert!((got - d).abs() < 1e-6, "{got} vs {d}");
    s.frame(400).unwrap();
    let b = s.backend().sim.summary(&c);
    assert!(b.removed_tracers > 0);
    assert!(b.failed_tracers <= failed_before, "{b:?}");
    let limit = s.backend().sim.encounter_radius;
    assert!((limit - 3.0 * 0.7 * (1e-5f64 / 3.0).cbrt()).abs() < 1e-15);
    assert!(b.min_moon_distance >= limit * (1.0 - 1e-6));
    let (pos, _) = s.backend().sim.read_outputs(&c);
    let state = s.backend().sim.read_state(&c);
    for ((g, p), st) in removed(&s).iter().zip(&pos).zip(&state) {
        assert!(p.iter().all(|x| x.is_finite()) || !g);
        if *g {
            assert!(st.iter().all(|x| x.is_nan()) && p[0] > 1e5);
        }
    }

    // A massless moon removes nobody else, and nobody comes back.
    s.edit_moon_mass(0.0).unwrap();
    let set = removed(&s);
    s.frame(400).unwrap();
    assert_eq!(removed(&s), set);
}

#[test]
fn a_refused_move_leaves_the_ring_and_record_unchanged() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut s = record(ctx, 12, 512);
    s.frame(50).unwrap();
    let (w, r) = (words(&s), s.encode().unwrap());
    for pos in [[0.44, 0.0], [1.01, 0.0], [f64::NAN, 0.7]] {
        assert!(matches!(s.move_moon(pos), Err(SessionError::Replay(_))));
    }
    assert_eq!((words(&s), s.encode().unwrap()), (w, r));
    assert!(!s.backend().sim.moon_moved() && s.backend().sim.edits.is_empty());

    let (h, sc) = Header::ring_scenario(12, 512).unwrap();
    let k = XCfg::parse("X-D").unwrap();
    let mut ring = GpuRing::new(ctx, &sc, h.dt, 3.0, Some(k)).unwrap();
    let m = cosmos_core::replay::MoonMove::circular(0, [0.7, 0.0], 1e-5);
    assert!(ring.move_moon(&m).is_err());
    assert!(!ring.sim.moon_moved());
}

/// A tracer almost under the dropped moon gets so large a first kick that its
/// solve fails and no closest approach is measured on that step. It must
/// still be removed, not counted as a numerical failure.
#[test]
fn tracers_under_the_dropped_moon_are_removed_not_failed() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut s = record(ctx, 12, 1_000_000);
    s.frame(20).unwrap();
    for (pos, mass) in [([0.7, 0.0], 1e-5), ([0.0, -0.6], 3e-4), ([-0.8, 0.1], 6e-5)] {
        s.edit_moon_mass(mass).unwrap();
        s.move_moon(pos).unwrap();
        for steps in [1, 2, 60] {
            s.frame(steps).unwrap();
            let sum = s.backend().sim.summary(s.backend().client());
            assert_eq!(
                (sum.non_finite_tracers, sum.newton_failures),
                (0, 0),
                "{pos:?}, mass {mass:e}, tick {}: {sum:?}",
                s.tick()
            );
            assert!(sum.removed_tracers > 0);
        }
    }
}

/// Design check 4: the removed set against f64 at 10,000 tracers. Over 1%
/// disagreement means stop and look.
#[test]
fn removed_set_matches_the_f64_method() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for (r, mass, steps) in [
        (0.7, 1e-5, 785),
        (0.7, 1e-4, 785),
        (0.7, 1e-6, 785),
        (0.6, 1e-5, 785),
        (0.85, 1e-5, 785),
    ] {
        let n = 10_000u64;
        let (header, sc) = Header::ring_scenario(12, n).unwrap();
        let mut gpu = record(ctx, 12, n);
        let mut cpu = Session::record(
            CpuRing::new(&sc, header.dt).unwrap(),
            header,
            Receipt::default(),
        )
        .unwrap();
        let mass_bits = header.moon_mass.to_bits();
        gpu.frame(40).unwrap();
        cpu.frame(40).unwrap();
        if f64::to_bits(mass) != mass_bits {
            gpu.edit_moon_mass(mass).unwrap();
            cpu.edit_moon_mass(mass).unwrap();
        }
        gpu.move_moon([r, 0.0]).unwrap();
        cpu.move_moon([r, 0.0]).unwrap();
        gpu.frame(steps).unwrap();
        cpu.frame(steps).unwrap();
        let g = removed(&gpu);
        let c = &cpu.backend().removed;
        let count = |v: &[bool]| v.iter().filter(|x| **x).count();
        let differ = g.iter().zip(c).filter(|(a, b)| a != b).count();
        let (pos, _) = gpu.backend().sim.read_outputs(gpu.backend().client());
        let mut err: Vec<f64> = (0..n as usize)
            .filter(|&i| !g[i] && !c[i])
            .map(|i| {
                let q = cpu.backend().wh.r[i];
                (pos[i][0] as f64 - q.x).hypot(pos[i][1] as f64 - q.y) / q.norm()
            })
            .collect();
        err.sort_by(f64::total_cmp);
        println!(
            "moon at {r}, mass {mass:e}, {steps} steps: removed GPU {} f64 {}, disagree {differ} ({:.3}%); kept tracers |GPU - f64|/r median {:.1e}, p99 {:.1e}, max {:.1e}",
            count(&g),
            count(c),
            100.0 * differ as f64 / n as f64,
            err[err.len() / 2],
            err[err.len() * 99 / 100],
            err[err.len() - 1],
        );
        assert!((differ as f64) < 0.01 * n as f64);
        assert!(count(&g) > 0);
    }
}
