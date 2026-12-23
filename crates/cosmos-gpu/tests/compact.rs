//! Large rings (ADR-039, docs/SCALE-PUSH.md): the compact form against the
//! plain one, bit for bit, through every kind of change to the moon, and its
//! image against the tracers it should show.
//!
//! The two full-size checks are ignored by default; run them with
//! `cargo test --release -p cosmos-gpu --test compact -- --ignored`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::replay::{
    CloseRule, ENCOUNTER_HILL_FACTOR, Event, Header, MoonMove, Receipt, Replay,
};
use cosmos_core::run4::TracerMethod;
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_core::state::{State, Tracers};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, TWO_WRITES_FROM, UNITS, View};
use cosmos_gpu::ring_session::{GpuRing, LARGE_RING, SeekCandidates, check_memory, fits_memory};
use cubecl::prelude::*;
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

/// A view from straight above, `half` world units from centre to edge. The
/// plane z = 0 maps without perspective.
fn from_above(half: f32, size: (u32, u32)) -> View {
    let k = 1.0 / half;
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[10], m[15]) = (k, k, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau: 0.0,
        size,
        radial: false,
        gain: 100.0,
    }
}

/// A drag, a mass edit, a throw, a massless moon and another drag, in batches
/// of several lengths. The throw puts the moon inside the ring.
fn script(close: CloseRule) -> Vec<Event> {
    let mass = 1e-5;
    let mv = |tick: u64, pos, push: Option<[f64; 2]>, m| {
        Event::Move(match push {
            Some(push) if close == CloseRule::Mark => MoonMove::thrown(tick, pos, push, m),
            _ => MoonMove {
                close,
                ..MoonMove::circular(tick, pos, m)
            },
        })
    };
    let edit = |tick, before, after| {
        Event::Edit(cosmos_core::replay::MassEdit {
            tick,
            before,
            after,
        })
    };
    let mut v: Vec<Event> = [100, 1, 49].map(Event::Advance).to_vec();
    v.push(mv(150, [0.7, 0.0], None, mass));
    v.extend([1; 20].map(Event::Advance));
    v.push(Event::Advance(180));
    v.push(edit(350, mass, 3e-4));
    v.extend([7, 193].map(Event::Advance));
    v.push(mv(550, [0.0, -0.62], Some([0.2, 0.3]), 3e-4));
    v.extend([50, 3, 47].map(Event::Advance));
    v.push(edit(650, 3e-4, 0.0));
    v.push(Event::Advance(30));
    v.push(edit(680, 0.0, 1e-4));
    v.extend([1, 99].map(Event::Advance));
    v
}

fn apply(ring: &mut GpuRing, e: &Event) {
    match *e {
        Event::Advance(n) => ring.advance(n).unwrap(),
        Event::Edit(m) => ring.set_moon_mass(m.after).unwrap(),
        Event::Move(m) => ring.move_moon(&m).unwrap(),
        Event::Moons(m) => ring.moon_event(&m).unwrap(),
    }
}

/// Bits, with every NaN alike: the frozen kernel's own NaN payloads are not
/// part of a run's meaning.
fn bits(x: f32) -> u32 {
    if x.is_nan() { u32::MAX } else { x.to_bits() }
}

/// State, closest approach and diagnostics of every tracer as comparable
/// words. Of the diagnostics, what the compact form keeps.
fn words(ring: &GpuRing) -> Vec<[u32; 10]> {
    let c = ring.client();
    let near = ring.sim.read_enc_min(c);
    let diag = ring.sim.read_diag(c);
    let state = ring.sim.read_state(c);
    let each = state.iter().zip(&near).zip(diag.chunks(8));
    each.map(|((s, e), d)| {
        let [a, b, w, p] = s.map(bits);
        let failed = (d[2] > 0) as u32;
        [a, b, w, p, bits(*e), d[1], failed, d[3], d[5], d[7]]
    })
    .collect()
}

/// `sc` with only tracers `from..to`.
fn part(sc: &Scenario, from: usize, to: usize) -> Scenario {
    let t = &sc.state.tracers;
    Scenario {
        name: sc.name.clone(),
        state: State {
            step: sc.state.step,
            massive: sc.state.massive.clone(),
            tracers: Tracers {
                id: t.id[from..to].to_vec(),
                pos: t.pos[from..to].to_vec(),
                vel: t.vel[from..to].to_vec(),
            },
        },
        force: sc.force,
        period: sc.period,
        seed: sc.seed,
    }
}

/// Run `events` on a compact ring in chunks of `chunk`, and on plain rings of
/// `piece` tracers each, and compare them after every change of the moon and
/// at the end. Returns how many tracers were marked or removed, and lost.
fn compare(ctx: &GpuContext, n: usize, chunk: usize, piece: usize, events: &[Event]) -> (u64, u64) {
    let (h, sc) = Header::ring_scenario(12, n as u64).unwrap();
    let factor = ENCOUNTER_HILL_FACTOR;
    // Where the runs are compared: before each change of the moon and at the
    // end.
    let mut stops: Vec<usize> = (1..events.len())
        .filter(|&i| !matches!(events[i], Event::Advance(_)))
        .collect();
    stops.push(events.len());

    let mut ring = GpuRing::compact(ctx, &sc, h.dt, factor, chunk).unwrap();
    assert!(ring.sim.is_compact());
    let view = from_above(1.2, (640, 640));
    let mut seen = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if stops.contains(&i) {
            seen.push(words(&ring));
        }
        // Every other pass also draws, which must not matter.
        if i % 2 == 0 {
            ring.sim.want_image(view);
        }
        apply(&mut ring, e);
    }
    seen.push(words(&ring));
    let total = ring.sim.summary(ring.client());
    assert_eq!(ring.sim.upload_bytes, ring.analytic_upload_bytes);
    let outputs = (n <= 200_000).then(|| ring.sim.read_outputs(ring.client()));
    drop(ring);

    let mut sums = [0u64; 7];
    let (mut worst, mut near) = (0, f64::INFINITY);
    for from in (0..n).step_by(piece) {
        let to = (from + piece).min(n);
        let sub = part(&sc, from, to);
        let mut ring = GpuRing::plain(ctx, &sub, h.dt, factor, None).unwrap();
        let mut k = 0;
        for (i, e) in events.iter().enumerate() {
            if stops.contains(&i) {
                assert!(words(&ring) == seen[k][from..to], "stop {k}, from {from}");
                k += 1;
            }
            apply(&mut ring, e);
        }
        assert!(words(&ring) == seen[k][from..to], "end, from {from}");
        if let Some((p, v)) = &outputs {
            let (q, w) = ring.sim.read_outputs(ring.client());
            let same = |a: &[[f32; 4]], b: &[[f32; 4]]| {
                a.iter().zip(b).all(|(x, y)| x.map(bits) == y.map(bits))
            };
            assert!(same(&p[from..to], &q) && same(&v[from..to], &w));
        }
        let s = ring.sim.summary(ring.client());
        let parts = [
            s.failed_tracers,
            s.non_finite_tracers,
            s.encounter_steps,
            s.encounter_tracers,
            s.removed_tracers,
            s.marked_tracers,
            s.lost_tracers,
        ];
        sums = std::array::from_fn(|i| sums[i] + parts[i]);
        worst = worst.max(s.newton_max);
        near = near.min(s.min_moon_distance);
        assert_eq!(s.close_rule, total.close_rule);
    }
    let whole = [
        total.failed_tracers,
        total.non_finite_tracers,
        total.encounter_steps,
        total.encounter_tracers,
        total.removed_tracers,
        total.marked_tracers,
        total.lost_tracers,
    ];
    assert_eq!(whole, sums);
    assert_eq!((total.newton_max, total.min_moon_distance), (worst, near));
    (
        total.removed_tracers + total.marked_tracers,
        total.lost_tracers,
    )
}

/// Design check 2, small: chunks that do not line up with anything.
#[test]
fn the_compact_ring_equals_the_plain_one_bit_for_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (close, lost) = compare(ctx, 50_003, 17_000, 50_003, &script(CloseRule::Mark));
    assert!(close > 0 && lost > 0, "{close} close, {lost} lost");
    let (close, lost) = compare(ctx, 50_003, 17_000, 50_003, &script(CloseRule::Remove));
    assert!(close > 0 && lost == 0, "{close} removed, {lost} lost");
    // Without a move no rule applies at all.
    let quiet: Vec<Event> = [300, 1, 90].map(Event::Advance).to_vec();
    assert_eq!(compare(ctx, 5_000, 5_000, 5_000, &quiet), (0, 0));
}

/// Design check 2: 10M tracers in two chunks.
#[test]
#[ignore = "10M tracers: minutes and several GB"]
fn ten_million_tracers_equal_the_plain_ring_bit_for_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (close, lost) = compare(ctx, 10_000_000, CHUNK, 2_000_000, &script(CloseRule::Mark));
    eprintln!("10M: {close} passed close, {lost} of them lost");
    assert!(close > 0 && lost > 0);
}

fn play(ctx: &GpuContext, r: &Arc<Replay>, c: SeekCandidates, chunk: usize) -> Session<GpuRing> {
    Session::play(Arc::clone(r), |r, sc| {
        let h = r.header();
        let ring = GpuRing::compact(ctx, &sc, h.dt, h.encounter_hill_factor, chunk)?;
        Ok(ring.with_candidates(c))
    })
    .unwrap()
}

fn sum(s: &Session<GpuRing>) -> u64 {
    s.backend().sim.checksum_live(s.backend().client())
}

/// A saved run replays to the same words in one-step frames, fused, and after
/// seeking back past every change of the moon.
fn replay_every_way(ctx: &GpuContext, n: u64, chunk: usize) {
    for method in [TracerMethod::Kicks, TracerMethod::AboutMoons] {
        replay_with(ctx, n, chunk, method);
    }
}

fn replay_with(ctx: &GpuContext, n: u64, chunk: usize, method: TracerMethod) {
    let (h, sc) = Header::ring_scenario(12, n).unwrap();
    let ring = GpuRing::compact(ctx, &sc, h.dt, h.encounter_hill_factor, chunk).unwrap();
    drop(sc);
    let mut live = Session::record(ring, h, Receipt::default()).unwrap();
    live.use_method(method).unwrap();
    for b in [100, 3, 57] {
        live.frame(b).unwrap();
    }
    let early = (live.tick(), sum(&live));
    live.frame(40).unwrap();
    live.throw_moon([0.7, 0.0], [0.1, 0.25]).unwrap();
    for b in [1, 1, 98, 100] {
        live.frame(b).unwrap();
    }
    live.edit_moon_mass(3e-4).unwrap();
    live.frame(150).unwrap();
    let end = (live.tick(), sum(&live));
    let r = Arc::new(Replay::decode(&live.encode().unwrap()).unwrap());
    let format = if method == TracerMethod::Kicks { 3 } else { 5 };
    assert_eq!(r.format_version(), format);
    drop(live);

    for c in [SeekCandidates::QUALIFIED, SeekCandidates::INCUMBENT] {
        let mut p = play(ctx, &r, c, chunk);
        for (t, want) in [end, early, end] {
            if t < p.tick() && !p.rewind().unwrap() {
                drop(p);
                p = play(ctx, &r, c, chunk);
            }
            while !p.seek_done(t) {
                p.seek_toward_capped(t, 64, 0, u64::MAX).unwrap();
            }
            assert_eq!((p.tick(), sum(&p)), (t, want), "{}", c.label());
        }
    }
}

#[test]
fn a_large_run_replays_and_seeks_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    replay_every_way(ctx, 20_001, 6_000);
}

/// Design check 3 without the separate process.
#[test]
#[ignore = "50M tracers: minutes and several GB"]
fn fifty_million_tracers_replay_and_seek_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    replay_every_way(ctx, 50_000_000, CHUNK);
}

fn image(ctx: &GpuContext, ring: &GpuRing, v: View) -> Vec<u32> {
    let h = ring.sim.image(&ctx.client, v).expect("compact ring");
    let bytes = ctx.client.read_one(h).unwrap();
    u32::from_bytes(&bytes)[..(v.size.0 * v.size.1 * 2) as usize].to_vec()
}

/// The image holds every visible tracer's light where the tracer is, marked
/// ones apart, whichever pass draws it.
#[test]
fn the_image_shows_every_visible_tracer_once() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 30_000;
    let (h, sc) = Header::ring_scenario(12, n as u64).unwrap();
    let mut ring = GpuRing::compact(ctx, &sc, h.dt, h.encounter_hill_factor, 11_000).unwrap();
    let size = (600, 500);
    let plane = (size.0 * size.1) as usize;
    let v = from_above(1.2, size);
    let light = |x: &[u32]| x.iter().map(|&x| x as u64).sum::<u64>();

    // At the start only the discs could hide anything, and nothing is there.
    let first = image(ctx, &ring, v);
    assert_eq!(light(&first), n as u64 * UNITS as u64);
    assert_eq!(light(&first[plane..]), 0);

    // Where the light is.
    let (pos, _) = ring.sim.read_outputs(ring.client());
    let mut want = vec![0u32; plane];
    for p in &pos {
        let fx = (p[0] / 1.2 * 0.5 + 0.5) * size.0 as f32 - 0.5;
        let fy = (0.5 - p[1] / 1.2 * 0.5) * size.1 as f32 - 0.5;
        let at = |x: f32, y: f32| y as usize * size.0 as usize + x as usize;
        let (ix, iy) = (fx.floor(), fy.floor());
        let q = |f: f32| (f * 4.0 + 0.5) as u32;
        let (px, py) = (q(fx - ix), q(fy - iy));
        want[at(ix, iy)] += (4 - px) * (4 - py);
        want[at(ix + 1.0, iy)] += px * (4 - py);
        want[at(ix, iy + 1.0)] += (4 - px) * py;
        want[at(ix + 1.0, iy + 1.0)] += px * py;
    }
    let off: u64 = first
        .iter()
        .zip(&want)
        .map(|(a, b)| a.abs_diff(*b) as u64)
        .sum();
    // Rounding may move a quarter pixel here and there.
    assert!(off * 200 < light(&first), "{off} units misplaced");

    // Marked tracers go to the second plane, lost ones nowhere.
    ring.move_moon(&MoonMove::circular(0, [0.7, 0.0], 1e-5))
        .unwrap();
    ring.set_moon_mass(3e-4).unwrap();
    ring.sim.want_image(v);
    ring.advance(300).unwrap();
    let while_stepping = image(ctx, &ring, v);
    let s = ring.sim.summary(ring.client());
    assert!(s.marked_tracers > s.lost_tracers && s.lost_tracers > 0);
    let marked = light(&while_stepping[plane..]);
    assert!(marked > 0 && marked <= (s.marked_tracers - s.lost_tracers) * UNITS as u64);
    // Another view and back forces a drawing pass of its own.
    let radial = image(ctx, &ring, View { radial: true, ..v });
    let alone = image(ctx, &ring, v);
    assert!(alone == while_stepping);

    // By radial velocity: all light in the first plane, its colour position
    // within 0 to 32 in the second.
    assert_eq!(light(&radial[..plane]), light(&alone));
    for i in 0..plane {
        assert!(radial[plane + i] <= 32 * radial[i]);
    }

    // A planet larger than the ring hides all of it, and a view of a small
    // patch at the centre has none of it.
    let all = View {
        planet_radius: 2.0,
        eye: [0.0, 0.0, 50.0],
        ..v
    };
    assert_eq!(light(&image(ctx, &ring, all)), 0);
    let close_up = View {
        view_proj: from_above(1e-3, size).view_proj,
        ..v
    };
    assert_eq!(light(&image(ctx, &ring, close_up)), 0);
}

/// Drawing alone takes two writes per tracer, 16 bits for each pixel. The image
/// must be the one that four writes make, also when a pixel has more light than
/// 16 bits hold, and for the images after that.
#[test]
fn an_image_is_the_same_with_two_writes_as_with_four() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    TWO_WRITES_FROM.store(0, std::sync::atomic::Ordering::Relaxed);
    let n = 200_000;
    let (h, sc) = Header::ring_scenario(12, n).unwrap();
    let mut ring = GpuRing::compact(ctx, &sc, h.dt, h.encounter_hill_factor, 70_000).unwrap();
    // Some marked tracers, for the second plane.
    ring.move_moon(&MoonMove::circular(0, [0.7, 0.0], 1e-5))
        .unwrap();
    ring.advance(200).unwrap();
    let mut most = [0; 2];
    // A scale of 40 puts the ring into a few dozen pixels, one of 2000 into four.
    let scales = [1.2, 40.0, 1.2, 2000.0, 0.3, 1.2];
    let rest = std::iter::repeat_n(1.2, 65);
    for (k, scale) in scales.into_iter().chain(rest).enumerate() {
        // The first and the one drawn with four writes after a spill also on a
        // screen so wide that one dispatch cannot go through its pixels.
        let size = match k {
            0 | 4 => (5120, 2160),
            _ => [(600, 500), (601, 333)][k % 2],
        };
        let plane = (size.0 * size.1) as usize;
        let tau = k as f64 * 1e-4;
        let v = View {
            tau,
            ..from_above(scale, size)
        };
        let two = image(ctx, &ring, v);
        // By radial velocity the first plane has all light, by four writes.
        let four = image(ctx, &ring, View { radial: true, ..v });
        for i in 0..plane {
            assert_eq!(two[i] + two[plane + i], four[i], "image {k}, pixel {i}");
        }
        for (m, x) in most.iter_mut().zip([&two[..plane], &two[plane..]]) {
            *m = x.iter().copied().max().unwrap().max(*m);
        }
    }
    assert!(
        most[0] > 1 << 16 && most[1] > 1 << 16,
        "nothing spilled: {most:?}"
    );
}

#[test]
fn preparing_for_a_moon_move_writes_nothing() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 5_000).unwrap();
    let rings = [
        GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None),
        GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, 2000),
    ];
    for ring in rings {
        let mut ring = ring.unwrap();
        ring.advance(40).unwrap();
        let before = words(&ring);
        ring.sim.prepare_move(ring.client());
        assert!(words(&ring) == before);
    }
}

#[test]
fn a_ring_the_device_cannot_hold_is_refused_from_its_size_alone() {
    let Some(ctx) = context() else { return };
    let _gpu = exclusive();
    let refused = check_memory(ctx, 1 << 40).unwrap_err().to_string();
    assert!(refused.contains("not enough graphics memory"), "{refused}");
    check_memory(ctx, LARGE_RING as u64).unwrap();
}

#[test]
fn the_suggested_count_fits_and_is_one_a_run_may_have() {
    let refused = |n, free| fits_memory(n, free).unwrap_err().to_string();
    let text = refused(200_000_000, 10_000_000_000);
    assert!(text.ends_with("Try 134 million or fewer."), "{text}");
    let text = refused(50_000_000, 2_000_000_000);
    assert!(text.ends_with("Try 22 million or fewer."), "{text}");
    fits_memory(22_000_000, 2_000_000_000).unwrap();
    assert!(refused(5_000_000, 0).ends_with("Try 1 million."));
    fits_memory(LARGE_RING as u64, 0).unwrap();
}
