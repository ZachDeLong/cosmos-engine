//! Moons that ring particles splash off (ADR-043, docs/COLLISIONS.md): against
//! an f64 version, for energy, for replays, and for what is drawn between steps.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, Receipt, Replay};
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, TWO_WRITES_FROM, UNITS, View};
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use cosmos_gpu::solid::MOST_WORK;
use cosmos_reference::moons::{MOON_DISC, Moon, MoonTracers, Moons};
use cosmos_reference::splash::{FASTEST, SLOWEST};
use std::sync::atomic::Ordering::Relaxed;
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

/// A ring in chunks of `chunk`, or a plain one.
fn ring(ctx: &GpuContext, sc: &Scenario, dt: f64, chunk: Option<usize>) -> GpuRing {
    let factor = ENCOUNTER_HILL_FACTOR;
    match chunk {
        Some(c) => GpuRing::compact(ctx, sc, dt, factor, c).unwrap(),
        None => GpuRing::plain(ctx, sc, dt, factor, None).unwrap(),
    }
}

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
}

/// On its way into the ring from outside, as when a player throws it.
fn thrown(turn: f64) -> Moon {
    let mut m = at(0, 1e-5, 0.95, turn);
    m.v += m.r * -0.3;
    m
}

/// A ring that starts with `moons`, solid or not.
fn started(
    ctx: &GpuContext,
    sc: &Scenario,
    dt: f64,
    chunk: Option<usize>,
    moons: &[Moon],
    solid: bool,
) -> GpuRing {
    let mut ring = ring(ctx, sc, dt, chunk);
    let method = match solid {
        true => TracerMethod::Solid,
        false => TracerMethod::Kicks,
    };
    ring.set_method(method).unwrap();
    let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
    ring.start_moons(&states).unwrap();
    ring
}

fn vec3(p: &[f32; 4]) -> Vec3 {
    Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
}

fn view() -> View {
    let mut m = [0.0f32; 16];
    // Straight down, one unit of the ring to half the image.
    (m[0], m[5], m[15]) = (0.9, 0.9, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.3,
        moon_radius: 0.022,
        tau: 0.0,
        size: (640, 640),
        radial: false,
        gain: 10.0,
    }
}

/// The size of every particle's orbit, or `None` for a lost one.
fn sizes(r: &GpuRing) -> Vec<Option<f64>> {
    let (state, params) = (r.sim.read_state(r.client()), r.sim.read_params(r.client()));
    let each = state.iter().zip(&params).map(|(s, p)| {
        let [dr, u, w] = [s[0] as f64, s[1] as f64, s[2] as f64];
        let (d, vc) = (p[0] as f64 * (1.0 + dr), p[1] as f64);
        let a = 1.0 / (2.0 / d - vc * vc * (u * u + (1.0 + w) * (1.0 + w)));
        (a > 0.0 && a.is_finite()).then_some(a)
    });
    each.collect()
}

/// A moon that is set down in the ring loses none of the particles it covers. A
/// kick as from a point, as in old files, throws some of them out at once.
#[test]
fn a_solid_moon_loses_nothing_it_is_set_down_on() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(17, 1_000_000).unwrap();
    for gm in [1e-5, 3e-4] {
        for chunk in [None, Some(300_000)] {
            let lost = |solid| {
                let moon = [at(0, gm, 0.7, 0.3)];
                let mut r = started(ctx, &sc, h.dt, chunk, &moon, solid);
                r.advance_batches(&[1, 3, 36], true).unwrap();
                sizes(&r).iter().filter(|a| a.is_none()).count()
            };
            let (ball, point) = (lost(true), lost(false));
            println!("{gm:e}: {ball} lost, with a point {point}");
            assert!(ball == 0 && point > 0);
        }
    }
}

/// Particles that never touch a solid moon end as they do with steps about the
/// moon: the disc covers the place where those are taken. So nobody has to choose
/// between the two.
#[test]
fn what_only_passes_by_goes_as_with_steps_about_the_moon() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(23, 200_000).unwrap();
    let heavy = Moon {
        gm: 3e-4,
        ..thrown(0.1)
    };
    // As far out as a player can push one (ADR-053): from 1.1 to 2.04.
    let mut far_out = at(0, 3e-4, 1.1 * 1.3 / 0.7, 0.0);
    far_out.v = far_out.v * f64::sqrt(0.7);
    for moon in [
        far_out,
        thrown(0.1),
        heavy,
        at(0, 1e-5, 0.7, 0.0),
        at(0, 3e-4, 0.7, 0.0),
    ] {
        let end = |method| {
            let mut r = ring(ctx, &sc, h.dt, None);
            r.set_method(method).unwrap();
            r.start_moons(&[moon.state()]).unwrap();
            // Twenty periods of the ring's own moon.
            (0..98).for_each(|_| r.advance(8).unwrap());
            (sizes(&r), r.sim.read_tilts(r.client()))
        };
        let (solid, tilts) = end(TracerMethod::Solid);
        let (about, _) = end(TracerMethod::AboutMoons);
        let tilts = tilts.unwrap();
        let share = |all: &[Option<f64>], is: &dyn Fn(Option<f64>) -> bool| {
            let some = all.iter().zip(&tilts).filter(|(a, t)| **t == 0 && is(**a));
            100.0 * some.count() as f64 / all.len() as f64
        };
        let far = |a: Option<f64>| a.is_some_and(|a| !(0.5..0.9).contains(&a));
        let lost = |a: Option<f64>| a.is_none();
        let [a, b] = [&solid, &about].map(|all| (share(all, &far), share(all, &lost)));
        let here = share(&solid, &|_| true);
        println!("{here:.1}% never touched it; far and lost {a:.3?}, about it {b:.3?}");
        assert!((a.0 - b.0).abs() < 0.3 && (a.1 - b.1).abs() < 0.05);
    }
}

/// As long as nothing meets a moon, a ring with solid moons is the ring without,
/// up to rounding, and so is its picture. (The bits differ: another kernel lets
/// the driver round in another order.)
#[test]
fn without_a_hit_nothing_changes() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(141, 50_003).unwrap();
    let moons = [at(0, 1e-5, 1.0, 0.0), at(1, 3e-6, 0.965, 0.4)];
    for chunk in [Some(17_000), None] {
        let make = |solid| started(ctx, &sc, h.dt, chunk, &moons, solid);
        let (mut a, mut b) = (make(false), make(true));
        for batches in [&[1u64; 20][..], &[80, 7, 93]] {
            for r in [&mut a, &mut b] {
                r.sim.want_image(view());
                r.advance_batches(batches, true).unwrap();
            }
            assert_eq!(b.sim.upload_bytes, b.analytic_upload_bytes);
        }
        let tilts = b.sim.read_tilts(b.client()).unwrap();
        assert!(tilts.iter().all(|&t| t == 0));
        let [x, y] = [&a, &b].map(|r| r.sim.read_outputs(r.client()).0);
        let off = x.iter().zip(&y).map(|(x, y)| (vec3(x) - vec3(y)).norm());
        let off = off.fold(0.0, f64::max);
        let marks = [&a, &b].map(|r| r.sim.summary(r.client()).marked_tracers);
        println!("after 200 steps at most {off:.1e} apart, {marks:?} marked");
        assert!(off < 2e-5 && marks[0].abs_diff(marks[1]) <= 1);
        for tau in [0.0, 0.09] {
            let v = View { tau, ..view() };
            let light = |r: &GpuRing| {
                let h = r.sim.image(r.client(), v)?;
                let all = r.client().read_one(h).unwrap();
                let words = &all.as_chunks::<4>().0[..640 * 640 * 2];
                Some(
                    words
                        .iter()
                        .map(|w| u32::from_le_bytes(*w) as f64)
                        .collect(),
                )
            };
            let (x, y): (Option<Vec<f64>>, _) = (light(&a), light(&b));
            assert_eq!(x.is_some(), chunk.is_some());
            if let (Some(x), Some(y)) = (x, y) {
                let all: f64 = x.iter().sum();
                let moved: f64 = x.iter().zip(&y).map(|(x, y)| (x - y).abs()).sum();
                println!("light {all}, of which in another place {moved}");
                assert!(all > 1e5 && moved < 0.02 * all);
            }
        }
    }
}

/// The same throw in f64: as many particles hit, and pushed as hard. None gains
/// energy, seen from the moon, and none is found inside it.
#[test]
fn a_throw_through_the_ring_agrees_with_f64() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 100_000;
    for (seed, chunk, turn) in [(142, Some(30_000), 0.1), (143, None, 0.63)] {
        let (h, sc) = Header::ring_scenario(seed, n as u64).unwrap();
        let moons = [thrown(turn)];
        let mut gpu = started(ctx, &sc, h.dt, chunk, &moons, true);
        let mut none = started(ctx, &sc, h.dt, chunk, &moons, false);
        let m = &sc.state.massive;
        let planet = (m.pos[0], m.vel[0]);
        let cpu = |solid| {
            let moons = Moons::new(1.0, h.dt, moons.to_vec());
            let mut t = MoonTracers::from_tracers(moons, &sc.state.tracers, planet);
            t.solid = solid;
            t
        };
        let (mut cpu, mut cpu_none) = (cpu(true), cpu(false));

        let read = |r: &GpuRing| {
            let (p, v) = r.sim.read_outputs(r.client());
            let all: Vec<(Vec3, Vec3)> = p.iter().map(vec3).zip(v.iter().map(vec3)).collect();
            (all, r.sim.read_tilts(r.client()))
        };
        let mut before = read(&gpu);
        let mut worst = 0.0f64;
        for step in 0..14 {
            let was = gpu.sim.moons().unwrap().list[0];
            gpu.advance(1).unwrap();
            none.advance(1).unwrap();
            cpu.step();
            cpu_none.step();
            let now = read(&gpu);
            let moon = gpu.sim.moons().unwrap().list[0];
            let tilts = [&before, &now].map(|x| x.1.as_ref().unwrap());
            for i in 0..n {
                let d = (now.0[i].0 - moon.r).norm();
                assert!(d > 0.93 * MOON_DISC, "step {step}: {i} at {d}");
                if tilts[0][i] != tilts[1][i] {
                    let come = (before.0[i].1 - was.v).norm();
                    worst = worst.max((now.0[i].1 - moon.v).norm() / come);
                }
            }
            before = now;
        }
        // The moon and the planet pull too, in the rest of the step.
        assert!(
            worst < FASTEST as f64 + 0.2 && worst > SLOWEST as f64,
            "{worst}"
        );

        let tilts = before.1.unwrap();
        let hits = tilts.iter().filter(|&&t| t > 0).count();
        let cpu_hits = cpu.hits.iter().filter(|&&k| k > 0).count();
        let differ = (0..n).filter(|&i| (tilts[i] > 0) != (cpu.hits[i] > 0));
        let differ = differ.count();
        // What the hits did to the ring's momentum, from runs with and without.
        let (free, _) = read(&none);
        // Within the plane: sprites have no upward velocity. A few particles pass
        // so near a moon that is not solid that they are lost.
        let kept = |i: &usize| {
            free[*i].0.norm() < 100.0
                && before.0[*i].0.norm() < 100.0
                && cpu.v[*i].is_finite()
                && cpu_none.v[*i].is_finite()
        };
        let sum = |of: &dyn Fn(usize) -> Vec3| {
            let all = (0..n).filter(kept).map(of);
            let v = all.fold(Vec3::ZERO, |s, v| s + v);
            Vec3::new(v.x, v.y, 0.0)
        };
        let push = sum(&|i| before.0[i].1 - free[i].1);
        let cpu_push = sum(&|i| cpu.v[i] - cpu_none.v[i]);
        let off = |i: &usize| (before.0[*i].0 - cpu.r[*i]).norm();
        let mut apart: Vec<f64> = (0..n)
            .filter(|&i| tilts[i] > 0 && cpu.hits[i] == 1)
            .map(|i| off(&i))
            .collect();
        apart.sort_by(f64::total_cmp);
        println!(
            "seed {seed}: {hits} hit, {cpu_hits} in f64, {differ} differ; pushed {push:?} and \
             {cpu_push:?}; apart p50 {:.1e} p95 {:.1e}; keeps at most {worst:.2}",
            apart[apart.len() / 2],
            apart[apart.len() * 19 / 20]
        );
        assert!(hits > n / 200, "{hits}");
        assert!((hits as f64 / cpu_hits as f64 - 1.0).abs() < 0.01);
        assert!((push - cpu_push).norm() < 0.01 * cpu_push.norm());
    }
}

/// Between steps a large ring is drawn with two writes for each particle, 16 bits
/// for each pixel, and four for those that splashed. The image must be the one
/// that four writes for all make, with and without the exact path near the moons,
/// also when a pixel has too much light for 16 bits, and for the images after
/// that.
#[test]
fn a_splash_is_the_same_with_two_writes_as_with_four() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let usual = TWO_WRITES_FROM.load(Relaxed);
    // The light of 4,000 particles fits in 16 bits without the tenfold light of
    // those that splashed. That of 200,000 does not, even without them.
    for (n, chunk) in [(4_000, 1_500), (200_000, 70_000)] {
        let (h, sc) = Header::ring_scenario(12, n).unwrap();
        let moons: Vec<Moon> = (0..4)
            .map(|k| Moon {
                id: k,
                ..thrown(k as f64 / 4.0)
            })
            .collect();
        let mut ring = started(ctx, &sc, h.dt, Some(chunk), &moons, true);
        ring.advance(400).unwrap();
        let tilts = ring.sim.read_tilts(ring.client()).unwrap();
        let wet = tilts.iter().filter(|t| **t != 0).count();
        let mut most = 0;
        // A scale of 40 puts the ring into a few dozen pixels, one of 2000 into
        // one, or four if the image has an even number.
        let scales = [1.2, 40.0, 1.2, 2000.0, 0.3, 2000.0, 1.2];
        let rest = std::iter::repeat_n(1.2, 65);
        for (k, scale) in scales.into_iter().chain(rest).enumerate() {
            let size = [(600, 500), (601, 333)][k % 2];
            let plane = (size.0 * size.1) as usize;
            let mut v = View {
                size,
                tau: h.dt * (k % 5) as f64 / 5.0,
                ..view()
            };
            (v.view_proj[0], v.view_proj[5]) = (1.0 / scale, 1.0 / scale);
            ring.sim.draw_finely(k % 3 != 0);
            let image = |v: View, from: usize| {
                TWO_WRITES_FROM.store(from, Relaxed);
                let h = ring.sim.image(ring.client(), v).unwrap();
                TWO_WRITES_FROM.store(usual, Relaxed);
                let all = ring.client().read_one(h).unwrap();
                let words = all.as_chunks::<4>().0[..2 * plane].iter();
                words.map(|w| u32::from_le_bytes(*w)).collect::<Vec<_>>()
            };
            // By radial velocity the first plane has all light, by four writes. In
            // between, so that no image is taken for the one before it.
            let velocity = View { radial: true, ..v };
            let two = image(v, 0);
            let all = image(velocity, 0);
            let four = image(v, usize::MAX);
            assert!(two == four, "image {k} of {n}");
            let sums = (0..plane).map(|i| two[i] + two[plane + i]);
            assert!(sums.eq(all[..plane].iter().copied()), "image {k} of {n}");
            most = most.max(two.iter().copied().max().unwrap());
        }
        println!("{wet} of {n} splashed, at most {most} light in a pixel");
        // At a scale of 2000 all of them are in four pixels at most.
        let dry = (n as usize - wet) * UNITS as usize;
        assert!(wet > 0 && most > 1 << 16);
        assert_eq!(dry / 4 > 1 << 16, n == 200_000, "whether it spills");
    }
}

fn sum(s: &Session<GpuRing>) -> u64 {
    s.backend().sim.checksum_live(s.backend().client())
}

/// Large rings are drawn by the pass that steps them, with a kernel of its own for
/// each way of drawing, and a seek steps without. The driver may round in each of
/// them in its own way, and a run must not depend on who watched it.
#[test]
fn drawing_while_stepping_changes_nothing() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(149, 400_000).unwrap();
    for more in [0, 1, 3, 7] {
        let set_down = |k: u32| at(k, 1e-5, 0.55 + 0.04 * k as f64, 0.37 * k as f64);
        let moons: Vec<Moon> = [thrown(0.3)]
            .into_iter()
            .chain((1..=more).map(set_down))
            .collect();
        let make = || started(ctx, &sc, h.dt, Some(150_000), &moons, true);
        let mut all = [make(), make(), make()];
        for (k, b) in [1u64, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 5, 1, 7]
            .into_iter()
            .enumerate()
        {
            for (way, ring) in all.iter_mut().enumerate() {
                if way > 0 {
                    ring.sim.draw_finely(way == 1);
                    ring.sim.want_image(View {
                        tau: 0.3 * h.dt,
                        ..view()
                    });
                }
                ring.advance_batches(&[b], way > 0).unwrap();
            }
            let sums = all.each_ref().map(|r| r.sim.checksum_live(r.client()));
            assert_eq!(sums, [sums[0]; 3], "{} moons, batch {k}", more + 1);
        }
        let tilts = all[0].sim.read_tilts(all[0].client()).unwrap();
        let hit = tilts.iter().filter(|&&t| t > 0).count();
        println!("{} moons: {hit} hit", more + 1);
        assert!(hit > 2_000);
    }
}

/// A run with solid moons: a throw of the ring's own moon, another moon, a hit
/// between the two. It plays back to the same words, also after seeking back. The
/// run itself is drawn, as in the window, and a seek is not.
fn plays_back(ctx: &GpuContext, seed: u64, n: u64, chunk: Option<usize>) {
    let (header, sc) = Header::ring_scenario(seed, n).unwrap();
    let live = ring(ctx, &sc, header.dt, chunk);
    drop(sc);
    let mut s = Session::record(live, header, Receipt::default()).unwrap();
    let mut stops = Vec::new();
    s.frame(20).unwrap();
    s.set_solid(true).unwrap();
    s.throw_moon_of(0, [0.95, 0.0], [-0.28, 0.0]).unwrap();
    assert!(!s.can_use_method() && s.set_solid(false).is_err());
    for b in [1, 1, 1, 4, 9] {
        s.backend().sim.want_image(view());
        s.frame(b).unwrap();
        stops.push((s.tick(), sum(&s)));
    }
    s.add_moon(1e-5, [0.0, 0.7], [0.0, 0.0]).unwrap();
    for b in [3, 60, 200] {
        s.backend().sim.want_image(view());
        s.frame(b).unwrap();
        stops.push((s.tick(), sum(&s)));
    }
    let ring = s.backend();
    let tilts = ring.sim.read_tilts(ring.client()).unwrap();
    let hit = tilts.iter().filter(|&&t| t > 0).count() as u64;
    println!("{hit} of {n} hit");
    assert!(hit > n / 100);
    drop(tilts);
    let bytes = s.encode().unwrap();
    drop(s);

    let r = Arc::new(Replay::decode(&bytes).unwrap());
    assert_eq!((r.format_version(), r.method()), (5, TracerMethod::Solid));
    let mut each = SeekCandidates::QUALIFIED;
    each.keyframes = chunk.is_none();
    let end = *stops.last().unwrap();
    for c in [SeekCandidates::QUALIFIED, SeekCandidates::INCUMBENT, each] {
        let open = || {
            let build = |r: &Replay, sc: Scenario| {
                let new = self::ring(ctx, &sc, r.header().dt, chunk);
                Ok(new.with_candidates(c))
            };
            Session::play(Arc::clone(&r), build).unwrap()
        };
        let mut p = open();
        for &(t, want) in stops.iter().rev().chain([&end]) {
            if t < p.tick() && !p.rewind().unwrap() {
                drop(p);
                p = open();
            }
            while !p.seek_done(t) {
                p.seek_toward_capped(t, 64, 0, u64::MAX).unwrap();
            }
            // Where the moons change next, a seek makes the change too.
            if t != 36 {
                assert_eq!((p.tick(), sum(&p)), (t, want), "{}", c.label());
            }
        }
        let ring = p.backend();
        assert_eq!(ring.sim.upload_bytes, ring.analytic_upload_bytes);
    }
}

/// A batch that would keep a slow graphics card busy for too long comes in pieces.
/// They end with the same words as the whole, down to pieces of one step, drawn or
/// not, among others or alone, also when moons merge or end on the way.
#[test]
fn a_long_batch_in_pieces_ends_like_the_whole() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 60_000usize;
    let usual = MOST_WORK.load(Relaxed);
    let (h, sc) = Header::ring_scenario(150, n as u64).unwrap();
    for (more, chunk) in [
        (0, None),
        (1, Some(25_000)),
        (2, None),
        (7, Some(25_000)),
        (7, None),
    ] {
        let set_down = |k: u32| at(k, 1e-5, 0.52 + 0.05 * k as f64, 0.37 * k as f64);
        let moons: Vec<Moon> = [thrown(0.3)]
            .into_iter()
            .chain((1..=more).map(set_down))
            .collect();
        // One call or one for each batch, in pieces of so many steps.
        let run = |steps: u64, together: bool| {
            MOST_WORK.store(steps * chunk.unwrap_or(n) as u64, Relaxed);
            let mut r = started(ctx, &sc, h.dt, chunk, &moons, true);
            for lot in [&[5u64, 300, 0, 1, 77][..], &[412]] {
                r.sim.want_image(view());
                match together {
                    true => r.advance_batches(lot, true).unwrap(),
                    false => lot.iter().for_each(|&b| r.advance(b).unwrap()),
                }
                assert_eq!(r.sim.upload_bytes, r.analytic_upload_bytes);
            }
            let image = r.sim.image(r.client(), view());
            let image = image.map(|h| r.client().read_one(h).unwrap()[..].to_vec());
            let moons = r.sim.moons().unwrap().list.clone();
            MOST_WORK.store(usual, Relaxed);
            let end = (r.sim.step, r.sim.checksum_live(r.client()), image, moons);
            (end, r.sim.dispatches, r.take_ended())
        };
        let whole = run(1024, true);
        for (steps, together) in [
            (1024, false),
            (100, true),
            (37, false),
            (37, true),
            (1, true),
        ] {
            let now = run(steps, together);
            assert!(now.0 == whole.0, "{more} more, {steps} steps, {together}");
            assert_eq!(now.2, whole.2);
            assert!(
                steps == 1024 || now.1 >= whole.1 + 6,
                "{} dispatches",
                now.1
            );
        }
        println!("{} moons: {} in the end", more + 1, whole.0.3.len());
    }
}

#[test]
fn a_run_with_solid_moons_plays_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    plays_back(ctx, 144, 30_001, Some(11_000));
    plays_back(ctx, 145, 30_001, None);
}

#[test]
#[ignore = "1M and 50M tracers: minutes and several GB"]
fn large_runs_with_solid_moons_play_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    plays_back(ctx, 146, 1_000_000, None);
    plays_back(ctx, 147, 50_000_000, Some(CHUNK));
}

/// What is drawn between two steps leads from the one to the other: no particle
/// is ever inside the moon, and none jumps when the step ends, whether it is
/// about to be hit, was hit before, or never is.
#[test]
fn between_steps_every_particle_is_on_its_way() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 200_000;
    let (h, sc) = Header::ring_scenario(148, n).unwrap();
    for chunk in [Some(90_000), None] {
        let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(0.3)], true);
        ring.advance(4).unwrap();
        let client = ring.client().clone();
        let shown = |r: &GpuRing, part: f64| {
            let (p, _) = r.sim.read_shown(&client, part * h.dt).unwrap();
            p.iter().map(vec3).collect::<Vec<_>>()
        };
        for _ in 0..4 {
            let parts: Vec<f64> = (0..=16).map(|k| k as f64 / 16.0 * 0.999_999).collect();
            let old = ring.sim.read_tilts(&client).unwrap();
            let mut last: Option<Vec<Vec3>> = None;
            let mut fastest = 0.0f64;
            for &part in &parts {
                let now = shown(&ring, part);
                let moon = ring.sim.shown_moons(part * h.dt)[0].r;
                for (i, r) in now.iter().enumerate() {
                    let d = (*r - moon).norm();
                    assert!(d > 0.95 * MOON_DISC, "{i} at {d}, {part} of a step");
                    if let Some(l) = &last {
                        fastest = fastest.max((*r - l[i]).norm() / (h.dt / 16.0));
                    }
                }
                last = Some(now);
            }
            // Orbits at the ring's inner edge run at 1.41.
            assert!(fastest < 2.0, "something jumped: speed {fastest}");
            ring.advance(1).unwrap();
            let new = ring.sim.read_tilts(&client).unwrap();
            let next = shown(&ring, 0.0);
            let mut off = [0.0f64; 3];
            for (i, l) in last.unwrap().iter().enumerate() {
                let kind = match (old[i] != new[i], old[i] > 0) {
                    (true, _) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                };
                off[kind] = off[kind].max((*l - next[i]).norm());
            }
            let hits = (0..n as usize).filter(|&i| old[i] != new[i]).count();
            println!(
                "{hits} hit; jumps at the step: hit {:.1e}, hit before {:.1e}, never {:.1e}",
                off[0], off[1], off[2]
            );
            assert!(hits > 100);
            // A twentieth of the moon's disc is a pixel or so.
            assert!(off.iter().all(|&x| x < 0.05 * MOON_DISC), "{off:?}");
        }
        assert!(shown(&ring, 0.5).iter().any(|r| r.z.abs() > 0.02));
    }
}
