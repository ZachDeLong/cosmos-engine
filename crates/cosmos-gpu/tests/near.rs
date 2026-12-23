//! Steps about the moons (`near.rs`, ADR-046): the older kernels' bits where no
//! tracer is near a moon, the CPU's f32 where many are, and the same words
//! however many steps a call takes.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::{Moon, Moons};
use cosmos_reference::near::{About, Fate, REACH, Rows, Tracer};
use std::sync::{Mutex, MutexGuard, OnceLock};

const TAU: f64 = std::f64::consts::TAU;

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

/// A moon let go at its farthest point, at `turn` turns.
fn moon(id: u32, gm: f64, a: f64, e: f64, turn: f64) -> Moon {
    let (s, c) = (turn * TAU).sin_cos();
    let far = a * (1.0 + e);
    let mut m = Moon::circular(id, gm, Vec3::new(far * c, far * s, 0.0), 1.0);
    m.v = m.v * (1.0 - e).sqrt();
    m
}

/// A moon as far out as a player can push one (ADR-053), from 1.1 to 2.04.
fn far_out(id: u32, gm: f64, turn: f64) -> Moon {
    moon(id, gm, 1.1 / 0.7, 0.3, turn)
}

fn bits(ring: &GpuRing) -> Vec<[u32; 4]> {
    let one = |x: f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
    let state = ring.sim.read_state(ring.client());
    state.iter().map(|t| t.map(one)).collect()
}

fn marks(ring: &GpuRing) -> Vec<u32> {
    let diag = ring.sim.read_diag(ring.client());
    diag.chunks(8).map(|d| d[7]).collect()
}

/// G2 of the note.
#[test]
fn away_from_the_moons_the_bits_are_the_shipped_kernels() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 50_003).unwrap();
    let apart = [moon(0, 1e-5, 1.0, 0.0, 0.0), moon(1, 1e-6, 0.47, 0.0, 0.4)];
    for (moons, chunk) in [(1, Some(17_000)), (1, None), (2, Some(17_000)), (2, None)] {
        let factor = ENCOUNTER_HILL_FACTOR;
        let make = || {
            let mut r = match chunk {
                Some(c) => GpuRing::compact(ctx, &sc, h.dt, factor, c).unwrap(),
                None => GpuRing::plain(ctx, &sc, h.dt, factor, None).unwrap(),
            };
            if moons == 2 {
                let states: Vec<MoonState> = apart.iter().map(Moon::state).collect();
                r.start_moons(&states).unwrap();
            }
            r
        };
        let (mut a, mut b) = (make(), make());
        b.sim.use_near_kernel(&ctx.client, true);
        for batches in [&[1u64; 20][..], &[180, 7, 193], &[400]] {
            a.advance_batches(batches, true).unwrap();
            b.advance_batches(batches, true).unwrap();
            let (x, y) = (bits(&a), bits(&b));
            let off = x.iter().zip(&y).filter(|(x, y)| x != y).count();
            assert_eq!(
                off, 0,
                "{moons} moons, chunk {chunk:?}: tracers that differ"
            );
        }
        assert_eq!(marks(&a), marks(&b));
    }
}

/// How a ring ended up: shares lost and scattered far, in percent, and counts
/// in 0.02-wide rings from 0.5 to 0.9.
struct Shares {
    lost: f64,
    far: f64,
    bins: [f64; 20],
}

fn shares(all: impl Iterator<Item = Option<([f64; 2], [f64; 2])>>) -> Shares {
    let (mut n, mut lost, mut far, mut bins) = (0.0, 0.0, 0.0, [0.0; 20]);
    for t in all {
        n += 1.0;
        let Some((r, v)) = t else {
            lost += 1.0;
            continue;
        };
        let d = r[0].hypot(r[1]);
        let size = 1.0 / (2.0 / d - v[0] * v[0] - v[1] * v[1]);
        far += !(0.5..0.9).contains(&size) as u32 as f64;
        let bin = (d - 0.5) / 0.02;
        if (0.0..20.0).contains(&bin) {
            bins[bin as usize] += 1.0;
        }
    }
    Shares {
        lost: 100.0 * lost / n,
        far: 100.0 * far / n,
        bins,
    }
}

/// G3 of the note, on fewer tracers.
#[test]
fn near_the_moons_it_agrees_with_the_cpu() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    // A few tenths of a point are chance with this few.
    for system in systems().iter().chain([&met_far_out()]) {
        agree(ctx, system, 501..502, 10_000, 20.0, 0.8);
    }
}

#[test]
#[ignore = "two minutes"]
fn near_the_moons_it_agrees_with_the_cpu_on_200000() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for periods in [20.0, 100.0] {
        for system in &systems() {
            agree(ctx, system, 503..504, 200_000, periods, 0.3);
        }
        // Here a single ring misses by chance too often: 503 does, by 0.54 after
        // 100 periods, and thirty rings lean neither way
        // (research/notes/pushed-moon-card.md).
        agree(ctx, &met_far_out(), 503..508, 200_000, periods, 0.3);
    }
}

type System = (&'static str, Vec<Moon>);

fn systems() -> Vec<System> {
    let spaced = |n: u32, gm, first: f64, gap: f64| -> Vec<Moon> {
        let one = |k: u32| moon(k, gm, first + gap * k as f64, 0.0, 0.31 * k as f64);
        (0..n).map(one).collect()
    };
    vec![
        ("own mass, parked", vec![moon(0, 1e-5, 0.7, 0.0, 0.0)]),
        ("own mass, thrown", vec![moon(0, 1e-5, 0.7, 0.2, 0.0)]),
        ("heaviest, parked", vec![moon(0, 3e-4, 0.7, 0.0, 0.0)]),
        ("heaviest, steep", vec![moon(0, 3e-4, 0.45 / 0.7, 0.3, 0.0)]),
        ("four", spaced(4, 1e-5, 0.58, 0.08)),
        (
            "merging",
            vec![moon(0, 1e-5, 0.7, 0.0, 0.0), moon(1, 1e-5, 0.735, 0.0, 0.1)],
        ),
        ("heaviest, far out", vec![far_out(0, 3e-4, 0.0)]),
    ]
}

/// One ploughs through the ring, and another far out meets what it scatters.
fn met_far_out() -> System {
    let through = moon(0, 3e-4, 0.45 / 0.7, 0.3, 0.0);
    let list = vec![through, far_out(1, 3e-4, 0.5)];
    ("two of the heaviest, one far out", list)
}

/// Shares lost and scattered far on the card are those on the CPU to within
/// `level` percentage points, on the average of the rings `seeds`.
fn agree(
    ctx: &GpuContext,
    (name, list): &System,
    seeds: std::ops::Range<u64>,
    n: usize,
    periods: f64,
    level: f64,
) {
    let (many, mut off) = (seeds.clone().count() as f64, [0.0; 2]);
    for seed in seeds {
        let (h, sc) = Header::ring_scenario(seed, n as u64).unwrap();
        let steps = (periods * TAU / h.dt).round() as u64;
        let batches: Vec<u64> = {
            let (mut left, mut out) = (steps, vec![]);
            for b in [1, 1, 60, 3].into_iter().cycle() {
                let b = b.min(left);
                out.push(b);
                left -= b;
                if left == 0 {
                    break;
                }
            }
            out
        };
        let factor = ENCOUNTER_HILL_FACTOR;
        let mut ring = GpuRing::compact(ctx, &sc, h.dt, factor, 64_000).unwrap();
        let states: Vec<MoonState> = list.iter().map(Moon::state).collect();
        ring.start_moons(&states).unwrap();
        ring.sim.use_near_kernel(&ctx.client, true);
        for &b in &batches {
            ring.advance(b).unwrap();
        }

        let mut moons = Moons::new(1.0, h.dt, list.clone());
        let m = &sc.state.massive;
        let start = sc.state.tracers.pos.iter().map(|r| *r - m.pos[0]);
        let mut cpu: Vec<Tracer> = start.map(|r| Tracer::circular([r.x, r.y], h.dt)).collect();
        let mut k = 0;
        for &b in &batches {
            let rows = Rows::follow(&mut moons, k, b, None, REACH, |_, _| {});
            std::thread::scope(|s| {
                for part in cpu.chunks_mut(n.div_ceil(8)) {
                    let rows = &rows;
                    s.spawn(move || {
                        for t in part {
                            t.advance(rows, k, k + b, h.dt, About::Single);
                        }
                    });
                }
            });
            k += b;
        }
        assert_eq!(ring.sim.moons(), Some(&moons), "{name}: the same moons");

        let (pos, vel) = ring.sim.read_outputs(ring.client());
        let marks = marks(&ring);
        let card = shares((0..n).map(|i| {
            let two = |x: &[f32; 4]| [x[0] as f64, x[1] as f64];
            (marks[i] != 2).then(|| (two(&pos[i]), two(&vel[i])))
        }));
        let host = shares(cpu.iter().map(|t| (t.fate == Fate::In).then(|| t.state(k))));
        let differ = (0..n).filter(|&i| (marks[i] > 0) != (cpu[i].near < 1.0));
        let differ = 100.0 * differ.count() as f64 / n as f64;
        let worst = card
            .bins
            .iter()
            .zip(&host.bins)
            .filter(|(_, c)| **c >= 1000.0);
        let worst = worst.map(|(g, c)| 100.0 * (g / c - 1.0).abs());
        println!(
            "{name}, ring {seed}, {periods} periods: lost {:.3}% on the card, {:.3}% on \
             the CPU; scattered far {:.2}%, {:.2}%; marks differ {differ:.2}%; worst density bin \
             {:.1}%",
            card.lost,
            host.lost,
            card.far,
            host.far,
            worst.fold(0.0, f64::max),
        );
        assert!(differ < 1.0, "{name}: marks");
        off[0] += (card.lost - host.lost) / many;
        off[1] += (card.far - host.far) / many;
    }
    assert!(off[0].abs() < level, "{name}: lost {:+.3}", off[0]);
    assert!(off[1].abs() < level, "{name}: scattered far {:+.3}", off[1]);
}

/// The recorded batches in one call each, as live, and many in a call, as in a
/// seek, give the same words, although two moons merge to one that needs steps
/// in more parts, and another comes close to the planet and leaves again.
#[test]
fn the_words_do_not_depend_on_the_calls() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(14, 30_001).unwrap();
    let merging = [
        moon(0, 1e-4, 0.49, 0.0, 0.0),
        moon(1, 1e-4, 0.52, 0.0, 0.06),
    ];
    let swinging = [
        moon(0, 2e-4, 0.62, 0.194, 0.0),
        moon(1, 3e-4, 0.85, 0.1, 0.4),
    ];
    let batches: Vec<u64> = [1, 1, 2, 40, 3].into_iter().cycle().take(60).collect();
    for (list, chunk) in [
        (merging, Some(9_000)),
        (swinging, Some(9_000)),
        (swinging, None),
    ] {
        let sums = [1, 7, 60].map(|together| {
            let mut ring = match chunk {
                Some(c) => GpuRing::compact(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, c),
                None => GpuRing::plain(ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None),
            }
            .unwrap();
            ring.set_method(TracerMethod::AboutMoons).unwrap();
            let states: Vec<MoonState> = list.iter().map(Moon::state).collect();
            ring.start_moons(&states).unwrap();
            for b in batches.chunks(together) {
                ring.advance_batches(b, true).unwrap();
            }
            assert!(ring.sim.steps_about_moons());
            assert_eq!(ring.sim.upload_bytes, ring.analytic_upload_bytes);
            ring.sim.checksum_live(ring.client())
        });
        assert_eq!(sums, [sums[0]; 3]);
    }
}

/// A run with one moon that is moved and then made heavier is cured too. Marks
/// from before others join stay.
#[test]
fn one_moved_moon_loses_fewer() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 20_000).unwrap();
    let lost = |method, large: bool| {
        let factor = ENCOUNTER_HILL_FACTOR;
        let mut r = match large {
            true => GpuRing::compact(ctx, &sc, h.dt, factor, 8_000).unwrap(),
            false => GpuRing::plain(ctx, &sc, h.dt, factor, None).unwrap(),
        };
        r.set_method(method).unwrap();
        r.advance(40).unwrap();
        let m = MoonMove::thrown(40, [0.7, 0.0], [0.0, 0.05], h.moon_mass);
        r.move_moon(&m).unwrap();
        assert!(r.sim.steps_about_moons() == (method == TracerMethod::AboutMoons));
        r.advance(10).unwrap();
        r.set_moon_mass(3e-4).unwrap();
        r.advance(785).unwrap();
        let sum = r.sim.summary(r.client());
        assert!(sum.marked_tracers > 8_000, "{sum:?}");
        let marked = |r: &GpuRing| -> Vec<bool> { marks(r).iter().map(|m| *m > 0).collect() };
        let was = marked(&r);
        let tick = r.sim.step;
        let first = r.first_moon().unwrap();
        r.moon_event(&MoonEvent::HandOver { tick, first }).unwrap();
        r.moon_event(&MoonEvent::Remove { tick, id: 0 }).unwrap();
        r.advance(3).unwrap();
        assert!(marked(&r) == was, "nobody is unmarked");
        sum.lost_tracers
    };
    for large in [true, false] {
        let [old, new] = [TracerMethod::Kicks, TracerMethod::AboutMoons].map(|m| lost(m, large));
        println!("lost of 20,000: {old} with kicks, {new} with steps about the moon");
        assert!(old > 800 && new < 20);
    }
}
