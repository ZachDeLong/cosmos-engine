//! Rings with several moons (ADR-040, docs/SEVERAL-MOONS.md): the kernel
//! against the shipped one with one moon, against f64 with several, and
//! recorded runs that play back and seek to the same words.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::hash::StableHasher;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Event, Header, MoonMove, Receipt, Replay};
use cosmos_core::run4::{End, MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, UNITS, View, disc_radius};
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use cosmos_reference::moons::{Moon, MoonTracers, Moons};
use cubecl::CubeElement;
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

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
}

fn view() -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[10], m[15]) = (0.8, 0.8, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau: 0.0,
        size: (640, 640),
        radial: false,
        gain: 100.0,
    }
}

fn marks(ring: &GpuRing) -> Vec<u32> {
    let diag = ring.sim.read_diag(ring.client());
    diag.chunks(8).map(|d| d[7]).collect()
}

/// A ring in chunks of `chunk`, or a plain one.
fn ring(ctx: &GpuContext, sc: &Scenario, dt: f64, chunk: Option<usize>) -> GpuRing {
    let factor = ENCOUNTER_HILL_FACTOR;
    match chunk {
        Some(c) => GpuRing::compact(ctx, sc, dt, factor, c).unwrap(),
        None => GpuRing::plain(ctx, sc, dt, factor, None).unwrap(),
    }
}

fn bits(x: &[[f32; 4]]) -> Vec<[u32; 4]> {
    let one = |x: f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
    x.iter().map(|t| t.map(one)).collect()
}

/// E6, one moon: before any move, and with the moon inside the ring, heavy and
/// marking tracers.
#[test]
fn with_one_moon_the_state_is_the_shipped_kernels_bit_for_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 50_003).unwrap();
    for (moved, chunk) in [
        (false, Some(17_000)),
        (true, Some(17_000)),
        (false, None),
        (true, None),
    ] {
        let make = || {
            let mut r = ring(ctx, &sc, h.dt, chunk);
            r.advance_batches(&[100, 1, 49], true).unwrap();
            if moved {
                let m = MoonMove::thrown(150, [0.7, 0.0], [0.05, 0.1], h.moon_mass);
                r.move_moon(&m).unwrap();
                r.set_moon_mass(3e-4).unwrap();
            }
            r
        };
        let (mut a, mut b) = (make(), make());
        b.sim.use_moons_kernel(&ctx.client);
        for batches in [&[1u64; 20][..], &[180, 7, 193], &[400]] {
            a.advance_batches(batches, true).unwrap();
            b.sim.want_image(view());
            b.advance_batches(batches, true).unwrap();
            let state = |r: &GpuRing| bits(&r.sim.read_state(r.client()));
            let (x, y) = (state(&a), state(&b));
            let off = x.iter().zip(&y).filter(|(x, y)| x != y).count();
            assert_eq!(off, 0, "moved {moved}: tracers that differ");
            let drawn = |r: &GpuRing| {
                let (p, v) = r.sim.read_outputs(r.client());
                (bits(&p), bits(&v))
            };
            assert!(drawn(&a) == drawn(&b), "moved {moved}: what is drawn");
            let (x, y) = (marks(&a), marks(&b));
            assert_eq!(x.contains(&1), moved);
            assert_eq!(x.contains(&2), moved);
            assert_eq!(x, y);
        }
    }
}

/// E6, several moons: 20 periods against f64. Prints what it measures.
#[test]
fn several_moons_agree_with_f64() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    agree_with_f64(ctx, 71, 10_000);
}

/// "Done when" check 3, on seeds nothing else uses.
#[test]
#[ignore = "minutes"]
fn several_moons_agree_with_f64_on_new_seeds() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for seed in [121, 122, 123] {
        println!("seed {seed}");
        agree_with_f64(ctx, seed, 40_000);
    }
}

fn agree_with_f64(ctx: &GpuContext, seed: u64, n: usize) {
    let (h, sc) = Header::ring_scenario(seed, n as u64).unwrap();
    let steps = (20.0 * std::f64::consts::TAU / h.dt).round() as u64;
    let line = |k: u32, gm, first: f64, gap: f64| -> Vec<Moon> {
        let one = |j: u32| at(j, gm, first + gap * j as f64, 0.31 * j as f64);
        (0..k).map(one).collect()
    };
    // The first passes the other within half a radius; the second hits it.
    let thrown = |turn| {
        let mut two = vec![at(0, 1e-5, 0.7, turn), at(1, 1e-5, 0.62, 0.0)];
        two[1].v = two[1].v * 1.1;
        two
    };
    let systems = [
        ("two", line(2, 1e-5, 0.62, 0.16)),
        ("four", line(4, 1e-5, 0.58, 0.08)),
        ("eight", line(8, 1e-6, 0.50, 0.06)),
        (
            "sharing",
            vec![at(0, 1e-5, 0.7, 0.0), at(1, 3e-6, 0.7035, 0.5)],
        ),
        ("one thrown", thrown(0.15)),
        ("merging", thrown(0.7)),
    ];
    for (name, list) in systems {
        let mut ring = ring(ctx, &sc, h.dt, (name != "four").then_some(4_000));
        let states: Vec<MoonState> = list.iter().map(Moon::state).collect();
        ring.start_moons(&states).unwrap();
        // Short and long batches; f64 has no batches.
        let (mut left, mut ended) = (steps, 0);
        for b in [1, 1, 60, 3].into_iter().cycle() {
            let b = b.min(left);
            ring.advance(b).unwrap();
            ended += ring.take_ended().len();
            left -= b;
            if left == 0 {
                break;
            }
        }
        assert_eq!(ended, (name == "merging") as usize, "{name}");
        let m = &sc.state.massive;
        let moons = Moons::new(1.0, h.dt, list);
        let planet = (m.pos[0], m.vel[0]);
        let mut cpu = MoonTracers::from_tracers(moons, &sc.state.tracers, planet);
        for _ in 0..steps {
            cpu.step();
        }
        assert_eq!(ring.sim.moons(), Some(&cpu.moons), "same moons");

        let (gpu, _) = ring.sim.read_outputs(ring.client());
        let at = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
        let gpu: Vec<Vec3> = gpu.iter().map(at).collect();
        let marks = marks(&ring);
        let differ = (0..n).filter(|&i| (marks[i] > 0) != (cpu.near[i] < 1.0));
        let differ = differ.count() as f64 / n as f64;
        let bins = |r: &mut dyn Iterator<Item = f64>| {
            let mut h = [0.0f64; 20];
            for r in r {
                let k = ((r - 0.5) / 0.02).floor();
                if (0.0..20.0).contains(&k) {
                    h[k as usize] += 1.0;
                }
            }
            h
        };
        let a = bins(&mut gpu.iter().map(|x| x.norm()));
        let b = bins(&mut cpu.r.iter().map(|x| x.norm()));
        let full = a.iter().zip(&b).filter(|(_, b)| **b >= 250.0);
        let worst = full.map(|(a, b)| (a / b - 1.0).abs()).fold(0.0, f64::max);
        let marked = marks.iter().filter(|m| **m > 0).count() as f64 / n as f64;
        let mut apart: Vec<f64> = (0..n)
            .filter(|&i| marks[i] == 0 && cpu.near[i] >= 1.0)
            .map(|i| (gpu[i] - cpu.r[i]).norm())
            .collect();
        apart.sort_by(f64::total_cmp);
        println!(
            "{name:10} marked {:.1}%, marks differ {:.2}%, worst bin {:.1}%, unmarked apart p50 {:.1e} p95 {:.1e}",
            100.0 * marked,
            100.0 * differ,
            100.0 * worst,
            apart[apart.len() / 2],
            apart[apart.len() * 19 / 20]
        );
        assert!(marked > 0.05 && differ < 0.01 && worst <= 0.10, "{name}");
    }
}

/// Of the tracers, and of the impacts there are to draw.
fn sum(s: &Session<GpuRing>) -> u64 {
    let sim = &s.backend().sim;
    let mut h = StableHasher::default();
    h.u64(sim.checksum_live(s.backend().client()));
    let impacts = sim.moons().map(|m| &m.impacts);
    h.bytes(format!("{impacts:?}").as_bytes());
    h.finish()
}

fn play(
    ctx: &GpuContext,
    r: &Arc<Replay>,
    c: SeekCandidates,
    chunk: Option<usize>,
) -> Session<GpuRing> {
    let build =
        |r: &Replay, sc: Scenario| Ok(ring(ctx, &sc, r.header().dt, chunk).with_candidates(c));
    Session::play(Arc::clone(r), build).unwrap()
}

/// Play every way there is to the end and back to each of `stops`.
fn replay_every_way(
    ctx: &GpuContext,
    bytes: &[u8],
    chunk: Option<usize>,
    stops: &[(u64, u64)],
    moons: &[MoonState],
) {
    let r = Arc::new(Replay::decode(bytes).unwrap());
    assert_eq!(r.format_version(), r.method().format_version());
    assert_eq!(r.encode(), bytes);
    let end = *stops.last().unwrap();
    let mut each = SeekCandidates::QUALIFIED;
    each.keyframes = chunk.is_none();
    for c in [SeekCandidates::QUALIFIED, SeekCandidates::INCUMBENT, each] {
        let mut p = play(ctx, &r, c, chunk);
        let back = stops.iter().rev().chain([&end]);
        for &(t, want) in back {
            if t < p.tick() && !p.rewind().unwrap() {
                drop(p);
                p = play(ctx, &r, c, chunk);
            }
            while !p.seek_done(t) {
                p.seek_toward_capped(t, 64, 0, u64::MAX).unwrap();
            }
            assert_eq!((p.tick(), sum(&p)), (t, want), "{}", c.label());
        }
        assert_eq!(p.moons().unwrap(), moons);
        let ring = p.backend();
        assert_eq!(ring.sim.upload_bytes, ring.analytic_upload_bytes);
    }
    // In frames, as the viewer plays it.
    let mut p = play(ctx, &r, SeekCandidates::QUALIFIED, chunk);
    while !p.is_finished() {
        p.frame(50).unwrap();
    }
    assert_eq!((p.tick(), sum(&p)), end);
}

/// One of everything a player can do to moons.
fn busy_run(ctx: &GpuContext, seed: u64, n: u64, chunk: Option<usize>) {
    for method in [TracerMethod::Kicks, TracerMethod::AboutMoons] {
        busy_run_with(ctx, seed, n, chunk, method);
    }
}

fn busy_run_with(ctx: &GpuContext, seed: u64, n: u64, chunk: Option<usize>, method: TracerMethod) {
    let (header, sc) = Header::ring_scenario(seed, n).unwrap();
    let ring = ring(ctx, &sc, header.dt, chunk);
    drop(sc);
    let mut s = Session::record(ring, header, Receipt::default()).unwrap();
    s.use_method(method).unwrap();
    let mut stops = Vec::new();
    let still = [0.0, 0.0];
    let go = |s: &mut Session<GpuRing>, stops: &mut Vec<(u64, u64)>, batches: &[u64]| {
        // Not where the moons change next: a seek there makes the change.
        for (i, &b) in batches.iter().enumerate() {
            if i > 0 && i + 1 == batches.len() {
                stops.push((s.tick(), sum(s)));
            }
            s.frame(b).unwrap();
        }
    };
    // The one moon, by the shipped code, then thrown.
    go(&mut s, &mut stops, &[100, 3, 57]);
    s.throw_moon([0.8, 0.0], [0.02, 0.05]).unwrap();
    go(&mut s, &mut stops, &[1, 1, 98]);
    // Two more moons. Number 2 later runs into what is left of the first.
    assert_eq!(s.add_moon(1e-5, [0.7, 0.0], still), Ok(1));
    let turn = 0.1 * std::f64::consts::TAU;
    let two = [0.755 * turn.cos(), 0.755 * turn.sin()];
    assert_eq!(s.add_moon(1e-5, two, still), Ok(2));
    go(&mut s, &mut stops, &[1, 7, 400]);
    // One dropped on top of the first merges at once.
    let first = s.moons().unwrap()[0].pos;
    let far = first[0].hypot(first[1]);
    let near = first.map(|x| x * 0.8 / far);
    s.throw_moon_of(0, near, still).unwrap();
    assert_eq!(s.add_moon(5e-5, near.map(|x| x * 1.001), still), Ok(3));
    go(&mut s, &mut stops, &[1, 200]);
    let how = End::Merged { into: 3 };
    let merged = Event::Moons(MoonEvent::Ended {
        tick: 669,
        id: 0,
        how,
    });
    assert!(s.replay().unwrap().events().contains(&merged));
    assert_eq!(s.moons().unwrap().len(), 2, "2 has merged too");
    let seen = &s.backend().sim.moons().unwrap().impacts;
    assert_eq!((seen.len(), seen[0].id), (1, 2), "still to be drawn");
    // The merged moon is made light, and it and the other go on.
    s.edit_mass_of(3, 1e-6).unwrap();
    go(&mut s, &mut stops, &[2000, 1500]);
    s.throw_moon_of(3, [0.0, 0.6], [0.05, 0.0]).unwrap();
    go(&mut s, &mut stops, &[100, 200]);
    // No moons at all, and one again.
    for m in s.moons().unwrap() {
        s.remove_moon(m.id).unwrap();
    }
    assert!(s.moons().unwrap().is_empty());
    go(&mut s, &mut stops, &[40, 1]);
    assert_eq!(s.add_moon(3e-5, [0.7, 0.1], still), Ok(4));
    go(&mut s, &mut stops, &[90]);
    stops.push((s.tick(), sum(&s)));

    let marked = s.backend().sim.summary(s.backend().client()).marked_tracers;
    assert!(marked > n / 20, "{marked} marked");
    let lost = s.backend().sim.summary(s.backend().client()).lost_tracers;
    let (bytes, moons) = (s.encode().unwrap(), s.moons().unwrap());
    println!(
        "{method:?}: {} bytes, {n} tracers, {marked} marked, {lost} lost",
        bytes.len()
    );
    drop(s);
    replay_every_way(ctx, &bytes, chunk, &stops, &moons);
}

#[test]
fn a_run_with_several_moons_plays_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    busy_run(ctx, 12, 20_001, Some(6_000));
    busy_run(ctx, 12, 20_001, None);
}

/// Two moons that broke are, from their step on, the two that were left; also after going back,
/// and from a file. Head-on nothing is left, and the ring goes on without them.
#[test]
fn a_run_with_a_break_plays_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let still = [0.0; 2];
    for (chunk, left) in [(Some(2_000), 2), (None, 2), (None, 0)] {
        let (header, sc) = Header::ring_scenario(12, 5_000).unwrap();
        let ring = ring(ctx, &sc, header.dt, chunk);
        let mut s = Session::record(ring, header, Receipt::default()).unwrap();
        s.use_method(TracerMethod::AboutMoons).unwrap();
        s.throw_moon([0.7, 0.0], still).unwrap();
        assert_eq!(s.add_moon(1e-5, [0.7, 0.001], still), Ok(1));
        s.frame(1).unwrap();
        s.frame(2).unwrap();
        let mut stops = vec![(s.tick(), sum(&s))];
        s.frame(1).unwrap();
        let one = s.moons().unwrap();
        assert_eq!(one.len(), 1);
        let (at, v) = (one[0].pos, one[0].vel);
        // On orbits that no player could give them.
        let some = [
            (0.7e-5, at.map(|x| x * 1.08), v.map(|x| x * 1.25)),
            (0.6e-5, at.map(|x| x * 0.92), v.map(|x| x * 0.8)),
        ];
        s.break_moon(one[0].id, &some[..left]).unwrap();
        let now = s.moons().unwrap();
        assert_eq!(now.len(), left);
        for (m, (mass, pos, vel)) in now.iter().zip(&some) {
            assert_eq!((m.mass, m.pos, m.vel), (*mass, *pos, *vel));
        }
        for b in [1, 30, 9] {
            s.frame(b).unwrap();
            stops.push((s.tick(), sum(&s)));
        }
        let (bytes, moons) = (s.encode().unwrap(), s.moons().unwrap());
        drop(s);
        replay_every_way(ctx, &bytes, chunk, &stops, &moons);
    }
}

/// "Done when" check 2 without the separate process.
#[test]
#[ignore = "1M and 50M tracers: minutes and several GB"]
fn large_runs_with_several_moons_play_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    busy_run(ctx, 131, 1_000_000, None);
    busy_run(ctx, 132, 50_000_000, Some(CHUNK));
}

/// A run may start with other moons than the ring's own, also when seeking
/// back to its start.
#[test]
fn a_run_that_starts_with_several_moons_plays_back() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (header, sc) = Header::ring_scenario(12, 5_000).unwrap();
    let methods = [TracerMethod::Kicks, TracerMethod::AboutMoons];
    for (chunk, method) in [Some(2_000), None]
        .into_iter()
        .flat_map(|c| methods.map(|m| (c, m)))
    {
        let list = [at(0, 1e-5, 0.6, 0.0), at(1, 3e-5, 0.8, 0.4)];
        let list = list.iter().map(Moon::state).collect();
        let ring = ring(ctx, &sc, header.dt, chunk);
        let by = Receipt::default();
        let mut s = Session::record_with_moons(ring, header, by, "two moons", list).unwrap();
        s.use_method(method).unwrap();
        let mut stops = vec![(0, sum(&s))];
        for b in [1, 80, 7] {
            s.frame(b).unwrap();
            stops.push((s.tick(), sum(&s)));
        }
        let (bytes, moons) = (s.encode().unwrap(), s.moons().unwrap());
        replay_every_way(ctx, &bytes, chunk, &stops, &moons);
    }
}

/// Compiling the kernels ahead of need writes nothing. Prints what it costs.
#[test]
fn preparing_for_more_moons_writes_nothing() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (header, sc) = Header::ring_scenario(12, 5_000).unwrap();
    let methods = [TracerMethod::Kicks, TracerMethod::AboutMoons];
    for (chunk, method) in [Some(2_000), None]
        .into_iter()
        .flat_map(|c| methods.map(|m| (c, m)))
    {
        let mut ring = ring(ctx, &sc, header.dt, chunk);
        ring.set_method(method).unwrap();
        ring.advance(30).unwrap();
        let before = ring.sim.checksum_live(&ctx.client);
        let first = ring.first_moon().unwrap();
        for more in [false, true] {
            if more {
                ring.start_moons(&[first]).unwrap();
            }
            let at = ring.sim.checksum_live(&ctx.client);
            ring.sim.prepare_move(&ctx.client);
            for moons in 0..=8 {
                let t = std::time::Instant::now();
                ring.sim.prepare_moons(&ctx.client, moons);
                assert_eq!(ring.sim.checksum_live(&ctx.client), at);
                println!("{moons} moons: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
            }
            assert_eq!(at == before, !more);
        }
    }
}

/// Every moon hides the tracers behind it, by its size, whichever pass draws.
#[test]
fn every_moon_hides_what_is_behind_it() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 200_000;
    let (header, sc) = Header::ring_scenario(12, n).unwrap();
    let mut ring = ring(ctx, &sc, header.dt, Some(70_000));
    let moons = [
        at(0, 1e-5, 0.6, 0.0),
        at(1, 1e-6, 0.7, 0.3),
        at(2, 1e-4, 0.8, 0.6),
    ];
    let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
    ring.start_moons(&states).unwrap();
    let mut v = view();
    v.planet_radius = 0.01;
    v.eye = [0.0, 0.0, 3.0];
    for steps in [0, 3] {
        if steps > 0 {
            ring.sim.want_image(v);
            ring.advance(steps).unwrap();
        }
        let h = ring.sim.image(&ctx.client, v).unwrap();
        let bytes = ctx.client.read_one(h).unwrap();
        let words = &u32::from_bytes(&bytes)[..(v.size.0 * v.size.1 * 2) as usize];
        let light: u64 = words.iter().map(|&x| x as u64).sum();
        let (pos, _) = ring.sim.read_outputs(&ctx.client);
        let now = ring.sim.shown_moons(0.0);
        // The same test of the line of sight, in f64.
        let eye = Vec3::new(v.eye[0] as f64, v.eye[1] as f64, v.eye[2] as f64);
        let behind = |p: &&[f32; 4]| {
            let d = Vec3::new(p[0] as f64, p[1] as f64, 0.0) - eye;
            now.iter().any(|m| {
                let o = eye - m.r;
                let r = disc_radius(v.moon_radius, m.gm) as f64;
                let (a, b) = (d.norm2(), o.dot(d));
                let disc = a * r * r - o.cross(d).norm2();
                disc > 0.0 && (0.0..a).contains(&(-b - disc.sqrt()))
            })
        };
        let hidden = pos.iter().filter(behind).count() as f64;
        // Lost tracers are not drawn at all.
        let lost = ring.sim.summary(&ctx.client).lost_tracers;
        let gone = (n - lost) as f64 - light as f64 / UNITS as f64;
        println!("hidden {hidden}, light missing for {gone}");
        assert!(hidden > 500.0 && (gone / hidden - 1.0).abs() < 0.03);
    }
}
