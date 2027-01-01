//! Moving and throwing the moon (ADR-037, ADR-038, exploratory): what happens
//! to tracers that pass close, its replay by every path a run can take, and
//! the marked set and ring density against the f64 method. By kicks, as files
//! up to format 4 were made, and by steps about the moon (ADR-046).
//!
//! None of this is an accuracy claim about close passes. It checks that the
//! rule is applied as stated and that a run with moves is reproducible.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, Event, Header, MoonMove, Receipt, Replay};
use cosmos_core::run4::TracerMethod;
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

const METHODS: [TracerMethod; 2] = [TracerMethod::Kicks, TracerMethod::AboutMoons];

fn record_by(ctx: &GpuContext, seed: u64, n: u64, method: TracerMethod) -> Session<GpuRing> {
    let mut s = record(ctx, seed, n);
    s.use_method(method).unwrap();
    s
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

/// Word 7 of each tracer: 0, or 1 marked or removed, or 2 lost.
fn close_words(ring: &GpuRing) -> Vec<u32> {
    let d = ring.sim.read_diag(ring.client());
    d.chunks(8).map(|w| w[7]).collect()
}

/// `r` as a format 2 file would hold it: circular moves that remove tracers.
fn as_format_2(r: &Replay) -> Replay {
    let mut mass = r.header().moon_mass;
    let events = r.events().iter().map(|e| match *e {
        Event::Move(m) => Event::Move(MoonMove {
            close: CloseRule::Remove,
            ..MoonMove::circular(m.tick, m.pos, mass)
        }),
        Event::Edit(m) => {
            mass = m.after;
            Event::Edit(m)
        }
        e => e,
    });
    let events = events.collect();
    let r = Replay::new(*r.header(), events, r.receipt().clone()).unwrap();
    assert_eq!(r.format_version(), 2);
    Replay::decode(&r.encode()).unwrap()
}

/// The device words after every advance of `r`, one recorded batch at a time
/// on a bare ring.
fn step_through(ctx: &GpuContext, r: &Replay) -> Vec<(u64, u64)> {
    let mut ring = GpuRing::for_record(ctx, r.header(), &r.scenario().unwrap()).unwrap();
    ring.set_method(r.method()).unwrap();
    let mut seen = Vec::new();
    for e in r.events() {
        match *e {
            Event::Advance(n) => {
                ring.advance(n).unwrap();
                seen.push((ring.sim.step, ring.sim.checksum_live(ring.client())));
            }
            Event::Edit(m) => ring.set_moon_mass(m.after).unwrap(),
            Event::Move(m) => ring.move_moon(&m).unwrap(),
            Event::Moons(m) => ring.moon_event(&m).unwrap(),
        }
    }
    seen
}

/// A drag, a mass edit, a throw and another drag, in batches of several
/// lengths.
fn busy_run(ctx: &GpuContext, method: TracerMethod) -> Session<GpuRing> {
    let mut s = record_by(ctx, 12, 4096, method);
    let go = |s: &mut Session<GpuRing>, batches: &[u64]| {
        for &b in batches {
            s.frame(b).unwrap();
        }
    };
    go(&mut s, &[100, 1, 49]);
    s.move_moon([0.7, 0.0]).unwrap();
    go(&mut s, &[1; 40]);
    go(&mut s, &[160]);
    s.edit_moon_mass(3e-4).unwrap();
    go(&mut s, &[7, 193]);
    s.throw_moon([0.0, -0.62], [0.2, 0.3]).unwrap();
    go(&mut s, &[50, 3, 147]);
    s.move_moon([-0.8, 0.1]).unwrap();
    go(&mut s, &[90, 10]);
    s
}

/// Design check 2, small: every path a replay can take, for both rules and both
/// methods.
#[test]
fn a_run_with_moves_replays_to_the_same_words_by_every_path() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let [kicks, about] = METHODS.map(|m| busy_run(ctx, m));
    let read = |s: &Session<GpuRing>| Replay::decode(&s.encode().unwrap()).unwrap();
    let (new, old) = (read(&about), read(&kicks));
    assert_eq!((new.format_version(), old.format_version()), (5, 3));
    let oldest = as_format_2(&old);
    for (r, live) in [(new, &about), (old, &kicks), (oldest, &kicks)] {
        let few = r.method() == TracerMethod::AboutMoons;
        let r = Arc::new(r);
        let rule = r.moves().next().unwrap().close;
        assert_eq!(r.moves().count(), 3);
        let seen = step_through(ctx, &r);
        let end = seen.last().unwrap().1;

        // One-step frames.
        let mut p = play(ctx, &r, SeekCandidates::INCUMBENT);
        while !p.is_finished() {
            p.frame(1).unwrap();
        }
        assert_eq!(words(&p), end);
        let sum = p.backend().sim.summary(p.backend().client());
        let w = close_words(p.backend());
        let count = |k: u32| w.iter().filter(|x| **x == k).count() as u64;
        assert_eq!(sum.close_rule, Some(rule));
        match rule {
            CloseRule::Remove => {
                assert!(sum.removed_tracers > 0 && count(2) == 0);
                assert_eq!(sum.removed_tracers, count(1));
                assert_eq!((sum.marked_tracers, sum.lost_tracers), (0, 0));
            }
            CloseRule::Mark => {
                assert_eq!(words(live), end);
                assert_eq!(live.backend().sim.summary(live.backend().client()), sum);
                assert!(count(1) > 0 && (few || count(2) > 0), "{sum:?}");
                assert!(!few || count(2) < 5, "{sum:?}");
                assert_eq!(sum.marked_tracers, count(1) + count(2));
                assert_eq!((sum.removed_tracers, sum.lost_tracers), (0, count(2)));
            }
        }

        // Seeks, in the shipped configuration (batches fused between events)
        // and the plain one: every recorded boundary without an event at it,
        // forward and then back past every event.
        let events: Vec<u64> = vec![150, 350, 550, 750];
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
                assert_eq!(words(&p), want, "{rule:?}, {} at tick {t}", c.label());
            }
        }
    }
}

fn same_bits(x: &[[f32; 4]], y: &[[f32; 4]]) -> bool {
    x.iter()
        .zip(y)
        .all(|(p, q)| p.map(f32::to_bits) == q.map(f32::to_bits))
}

/// The two rules side by side on one ring each: they start with the first
/// move, flag the same tracers, and differ only in what becomes of them.
#[test]
fn both_rules_start_with_the_first_move_and_flag_the_same_tracers() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 4096).unwrap();
    let mut rings =
        [CloseRule::Remove, CloseRule::Mark].map(|_| GpuRing::for_record(ctx, &h, &sc).unwrap());
    let c = rings[0].client().clone();
    let limit = 3.0 * 0.7 * (1e-5f64 / 3.0).cbrt();
    for (ring, rule) in rings.iter_mut().zip([CloseRule::Remove, CloseRule::Mark]) {
        ring.advance(200).unwrap();
        // A massive moon at 1.0 flags tracers at the outer edge; without a
        // move they are only counted.
        ring.set_moon_mass(3e-4).unwrap();
        ring.advance(400).unwrap();
        let a = ring.sim.summary(&c);
        assert!(a.encounter_tracers > 0, "the setup must flag someone");
        assert!(a.close_rule.is_none() && a.removed_tracers + a.marked_tracers == 0);
        assert!(close_words(ring).iter().all(|w| *w == 0));

        ring.set_moon_mass(1e-5).unwrap();
        let state = ring.sim.read_state(&c);
        let m = MoonMove {
            close: rule,
            ..MoonMove::circular(600, [0.7, 0.0], 1e-5)
        };
        ring.move_moon(&m).unwrap();
        assert!(same_bits(&state, &ring.sim.read_state(&c)));
        // The closest approach starts at the present distance.
        let (p, _) = ring.sim.read_outputs(&c);
        let d = p
            .iter()
            .map(|p| (p[0] as f64 - 0.7).hypot(p[1] as f64))
            .fold(f64::INFINITY, f64::min);
        let got = ring.sim.summary(&c).min_moon_distance;
        assert!((got - d).abs() < 1e-6, "{got} vs {d}");
        ring.advance(400).unwrap();
        let b = ring.sim.summary(&c);
        assert!(b.failed_tracers <= a.failed_tracers, "{b:?}");
        assert!((ring.sim.encounter_radius - limit).abs() < 1e-15);
    }
    let [gone, marked] = [&rings[0], &rings[1]].map(close_words);
    assert!(gone.contains(&1) && gone.contains(&0));
    assert_eq!(gone, marked.iter().map(|w| *w.min(&1)).collect::<Vec<_>>());
    assert!(rings[0].sim.summary(&c).min_moon_distance >= limit * (1.0 - 1e-6));
    assert!(rings[1].sim.summary(&c).min_moon_distance < limit);

    let out = [&rings[0], &rings[1]].map(|r| (r.sim.read_state(&c), r.sim.read_outputs(&c)));
    for i in 0..gone.len() {
        let [(st0, (p0, v0)), (st1, (p1, v1))] = &out;
        if gone[i] == 1 {
            assert!(st0[i].iter().all(|x| x.is_nan()) && p0[i][0] > 1e5);
        } else {
            // Untouched tracers do not depend on the rule.
            assert!(same_bits(&st0[i..=i], &st1[i..=i]) && same_bits(&p0[i..=i], &p1[i..=i]));
            assert!(same_bits(&v0[i..=i], &v1[i..=i]));
        }
        // The ring shader reads this mark.
        assert_eq!(v1[i][3], if marked[i] == 1 { 1.0 } else { 0.0 });
        if marked[i] == 1 {
            assert!(st1[i].iter().all(|x| x.is_finite()) && p1[i][0].abs() < 1e5);
        }
    }

    // A massless moon flags nobody else, and nobody comes back.
    for (ring, set) in rings.iter_mut().zip([gone, marked]) {
        ring.set_moon_mass(0.0).unwrap();
        ring.advance(400).unwrap();
        let now = close_words(ring);
        assert!(now.iter().zip(&set).all(|(a, b)| (*a > 0) == (*b > 0)));
    }
}

/// The marking pass changes no trajectory: a marked ring and one stepped by
/// the plain kernel along the same thrown moon end with the same bits.
#[test]
fn marking_changes_no_trajectory() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 4096).unwrap();
    let mut a = GpuRing::for_record(ctx, &h, &sc).unwrap();
    let mut b = GpuRing::for_record(ctx, &h, &sc).unwrap();
    let c = a.client().clone();
    let m = MoonMove::thrown(0, [0.7, 0.0], [0.1, 0.1], 1e-5);
    a.move_moon(&m).unwrap();
    let (r, v) = (
        Vec3::new(m.pos[0], m.pos[1], 0.0),
        Vec3::new(m.vel[0], m.vel[1], 0.0),
    );
    b.sim.two_body = b.sim.two_body.with_relative(0.0, r, v).unwrap();
    for _ in 0..8 {
        a.advance(50).unwrap();
        b.advance(50).unwrap();
    }
    let w = close_words(&a);
    assert!(w.iter().filter(|w| **w == 1).count() > 100);
    let (sa, sb) = (a.sim.read_state(&c), b.sim.read_state(&c));
    for i in 0..w.len() {
        assert!(w[i] == 2 || same_bits(&sa[i..=i], &sb[i..=i]), "tracer {i}");
    }
}

/// The encounter radius of a thrown moon is taken at its farthest point,
/// capped at 1, and stays right after a mass edit.
#[test]
fn encounter_radius_is_taken_at_the_far_point() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut s = record(ctx, 12, 64);
    let hill = |mass: f64| 3.0 * (mass / 3.0).cbrt();
    for (pos, speed, far) in [
        // Let go at the nearest point: far = r (1 + e) / (1 - e).
        ([0.6, 0.0], 1.1f64.sqrt(), 0.6 * 1.1 / 0.9),
        ([0.0, 0.9], 1.2f64.sqrt(), 1.0),
        ([0.7, 0.0], 1.0, 0.7),
    ] {
        s.edit_moon_mass(1e-5).unwrap();
        let c = MoonMove::circular(0, pos, 1e-5).vel;
        s.place_moon(pos, c.map(|v| v * speed)).unwrap();
        let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-4, "{a} vs {b}");
        near(s.backend().sim.encounter_radius, far * hill(1e-5));
        s.frame(17).unwrap();
        s.edit_moon_mass(2e-5).unwrap();
        near(s.backend().sim.encounter_radius, far * hill(2e-5));
    }
}

/// The closest approach since the last change is told by either method, though
/// they keep it in other units.
#[test]
fn the_closest_approach_starts_again_with_every_change() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut told = METHODS.map(|method| {
        let mut s = record_by(ctx, 12, 4096, method);
        let mut all = Vec::new();
        for (pos, mass) in [([0.7, 0.0], 2e-8), ([0.0, -0.6], 3e-8), ([-0.8, 0.1], 4e-8)] {
            s.edit_moon_mass(mass).unwrap();
            s.move_moon(pos).unwrap();
            s.frame(2).unwrap();
            all.push(
                s.backend()
                    .sim
                    .summary(s.backend().client())
                    .min_moon_distance,
            );
        }
        all
    });
    let about = told[1].split_off(0);
    println!("{:?} {about:?}", told[0]);
    for (a, b) in told[0].iter().zip(&about) {
        assert!(*a > 0.0 && (a / b - 1.0).abs() < 1e-2, "{a} {b}");
    }
}

/// The single moon is shown on the orbit it is on: at the start, after a mass
/// edit and after a throw. Its position is the one the steps use.
#[test]
fn the_one_moon_is_shown_with_its_orbit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let mut s = record(ctx, 12, 64);
    for stage in 0..3 {
        match stage {
            1 => assert!(s.edit_moon_mass(6e-5).unwrap()),
            2 => _ = s.throw_moon([0.7, 0.1], [0.02, 0.05]).unwrap(),
            _ => {}
        }
        s.frame(40).unwrap();
        let before = words(&s);
        let sim = &s.backend().sim;
        let tau = 0.4 * sim.dt;
        let [moon] = sim.shown_moons(tau)[..] else {
            panic!("one moon");
        };
        assert_eq!(moon.r, sim.moon_relative(sim.time() + tau));
        let (a, e) = moon.orbit(sim.two_body.gm_central).unwrap();
        let orbit = &sim.two_body.orbit;
        assert!((a - orbit.a).abs() < 1e-12, "stage {stage}: {a}");
        assert!((e - orbit.e).abs() < 1e-12, "stage {stage}: {e}");
        assert_eq!(e > 0.02, stage == 2, "stage {stage}: {e}");
        assert_eq!(words(&s), before);
    }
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
    // Design check 3: backward, too eccentric, too close, not finite.
    for vel in [
        [0.0, -1.195],
        [0.0, 1.4],
        [0.0, 1.0],
        [0.0, f64::INFINITY],
        [f64::NAN, 1.195],
    ] {
        let e = s.place_moon([0.7, 0.0], vel);
        assert!(matches!(e, Err(SessionError::Replay(_))), "{vel:?}");
    }
    assert_eq!((words(&s), s.encode().unwrap()), (w, r));
    assert!(!s.backend().sim.moon_moved() && s.backend().sim.edits.is_empty());

    let (h, sc) = Header::ring_scenario(12, 512).unwrap();
    let k = XCfg::parse("X-D").unwrap();
    let mut ring = GpuRing::new(ctx, &sc, h.dt, 3.0, Some(k)).unwrap();
    let m = MoonMove::circular(0, [0.7, 0.0], 1e-5);
    assert!(ring.move_moon(&m).is_err());
    assert!(!ring.sim.moon_moved());
}

/// A tracer almost under the dropped moon gets so large a first kick that its
/// solve fails and no closest approach is measured on that step. It must
/// still be lost, not counted as a numerical failure.
#[test]
fn tracers_under_the_dropped_moon_are_lost_not_failed() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for method in METHODS {
        dropped(record_by(ctx, 12, 1_000_000, method));
    }
}

fn dropped(mut s: Session<GpuRing>) {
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
            assert!(sum.marked_tracers > sum.lost_tracers);
        }
    }
    let sum = s.backend().sim.summary(s.backend().client());
    println!("{:?}: {} lost", s.method(), sum.lost_tracers);
    let many = s.method() == TracerMethod::Kicks;
    assert_eq!(sum.lost_tracers > 1000, many, "{sum:?}");
}

/// Design check 4 of ADR-038: on the GPU the marked set differs from the f64 method's by
/// under 1%, and no radial bin of the ring by more than 10%. The moons are those of
/// `research/notes/moon-throw.md` (part 2) and the drags checked for ADR-037. Bins are 0.02
/// wide from 0.50 to 0.90, as in the note, where f64 has at least one tracer in a hundred.
///
/// The design had 10,000 tracers. That is too few to tell a fault from chance: behind the
/// heaviest moon, f64 runs whose start is nudged by as much as f32 rounds differ from each
/// other by 7 to 22% in the worst bin, 12 of 14 by more than 10%. The RTX had 8.5% there and
/// the graphics built into a Ryzen 11.5%. With ten times as many they differ by 4.3% at most,
/// and a moon that pulls a tenth too strongly by 23% (`examples/moon_scatter.rs`,
/// `research/notes/built-in-card.md`). With steps about the moon close tracers really
/// scatter, and only bins with one in twenty are compared.
#[test]
fn marked_set_and_density_match_the_f64_method() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    match_f64(ctx, TracerMethod::Kicks, 100_000, 1000);
    match_f64(ctx, TracerMethod::AboutMoons, 100_000, 5000);
}

/// Orbit size, eccentricity and mass of a moon.
type Thrown = (f64, f64, f64);

const THROWN: [Thrown; 10] = [
    (0.7, 0.0, 1e-5),
    (0.7, 0.0, 1e-4),
    (0.7, 0.0, 1e-6),
    (0.6, 0.0, 1e-5),
    (0.85, 0.0, 1e-5),
    (0.7, 0.2, 1e-5),
    (0.643, 0.3, 1e-5),
    (0.7, 0.2, 1e-6),
    (0.8, 0.3, 1e-4),
    (0.7, 0.1, 3e-4),
];

/// Twenty starting-moon periods with such a moon, let go at its nearest point.
fn throw_and_run<B: RingBackend>(s: &mut Session<B>, (a, e, mass): Thrown)
where
    B::Error: std::fmt::Debug,
{
    let r: f64 = a * (1.0 - e);
    let v = ((1.0 + mass) * (1.0 + e) / r).sqrt();
    s.frame(40).unwrap();
    s.edit_moon_mass(mass).unwrap();
    s.place_moon([r, 0.0], [0.0, v]).unwrap();
    s.frame(785).unwrap();
}

/// What is left of a ring: how many are in each bin, who passed close, who is lost.
struct Left {
    bins: [i64; 20],
    close: Vec<bool>,
    lost: Vec<bool>,
}

impl Left {
    fn new(radius: impl Iterator<Item = f64>, close: Vec<bool>, lost: Vec<bool>) -> Self {
        let mut bins = [0; 20];
        for r in radius {
            let k = ((r - 0.5) / 0.02).floor();
            if (0.0..20.0).contains(&k) {
                bins[k as usize] += 1;
            }
        }
        Self { bins, close, lost }
    }

    fn of_f64(moon: Thrown, method: TracerMethod, n: usize) -> Self {
        let (header, sc) = Header::ring_scenario(12, n as u64).unwrap();
        let ring = CpuRing::new(&sc, header.dt).unwrap();
        let mut s = Session::record(ring, header, Receipt::default()).unwrap();
        s.use_method(method).unwrap();
        throw_and_run(&mut s, moon);
        let ring = s.backend();
        let lost = (0..n).map(|i| ring.gone(i)).collect();
        Self::new(
            ring.wh.r.iter().map(|r| r.norm()),
            ring.passed_close.clone(),
            lost,
        )
    }

    fn of_card(ctx: &GpuContext, moon: Thrown, method: TracerMethod, n: usize) -> Self {
        let mut s = record_by(ctx, 12, n as u64, method);
        throw_and_run(&mut s, moon);
        let (ring, words) = (s.backend(), close_words(s.backend()));
        let (pos, _) = ring.sim.read_outputs(ring.client());
        Self::new(
            pos.iter().map(|p| f64::from(p[0]).hypot(f64::from(p[1]))),
            words.iter().map(|w| *w > 0).collect(),
            words.iter().map(|w| *w == 2).collect(),
        )
    }
}

fn match_f64(ctx: &GpuContext, method: TracerMethod, n: usize, least: i64) {
    println!("{method:?}");
    let right: Vec<Left> = std::thread::scope(|s| {
        let hands = THROWN.map(|m| s.spawn(move || Left::of_f64(m, method, n)));
        hands.map(|h| h.join().unwrap()).into()
    });
    let mut worst = Vec::new();
    for (moon, f) in THROWN.into_iter().zip(right) {
        let g = Left::of_card(ctx, moon, method, n);
        let count = |x: &[bool]| x.iter().filter(|x| **x).count();
        let differ = |a: &[bool], b: &[bool]| a.iter().zip(b).filter(|(a, b)| a != b).count();
        let marks = differ(&g.close, &f.close) as f64 / n as f64;
        let off = (g.bins.iter().zip(&f.bins))
            .filter(|(_, f)| **f >= least)
            .map(|(g, f)| (g - f).abs() as f64 / *f as f64)
            .fold(0.0, f64::max);
        let (a, e, mass) = moon;
        println!(
            "a {a}, e {e}, mass {mass:e}: marked GPU {} f64 {}, disagree {:.3}%; lost GPU {} f64 {}, disagree {}; worst bin {:.1}%",
            count(&g.close),
            count(&f.close),
            100.0 * marks,
            count(&g.lost),
            count(&f.lost),
            differ(&g.lost, &f.lost),
            100.0 * off,
        );
        assert!(count(&g.close) > 0);
        worst.push((a, e, mass, marks, off));
    }
    for (a, e, mass, differ, off) in worst {
        assert!(
            differ < 0.01 && off <= 0.10,
            "a {a}, e {e}, mass {mass:e}: marked sets differ by {differ}, worst bin by {off}"
        );
    }
}
