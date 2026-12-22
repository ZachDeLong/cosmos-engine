//! Prototype for ADR-040 (docs/SEVERAL-MOONS.md): the several-moon kernel
//! against the shipped one with one moon, against f64 with several, and a
//! format 4 file that plays back to the same words.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{Header, MoonMove, Receipt};
use cosmos_core::run4::{AnyRun, End, Event, MoonState, Run, Start, hash_moons, read};
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::View;
use cosmos_gpu::moons::{MoonRing, ended_event, play};
use cosmos_reference::moons::{Moon, MoonTracers, Moons};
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
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn at(id: u32, gm: f64, d: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    Moon::circular(id, gm, Vec3::new(d * c, d * s, 0.0), 1.0)
}

fn state(m: &Moon) -> MoonState {
    MoonState {
        id: m.id,
        mass: m.gm,
        pos: [m.r.x, m.r.y],
        vel: [m.v.x, m.v.y],
    }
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

fn marks(ring: &MoonRing) -> Vec<u32> {
    let diag = ring.ring.sim.read_diag(ring.ring.client());
    diag.chunks(8).map(|d| d[7]).collect()
}

/// E6, one moon: before any move, and with the moon inside the ring, heavy and
/// marking tracers.
#[test]
fn with_one_moon_the_state_is_the_shipped_kernels_bit_for_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(12, 50_003).unwrap();
    for moved in [false, true] {
        let make = || {
            let mut r = MoonRing::new(ctx, &sc, h.dt, 17_000).unwrap();
            r.advance(&[100, 1, 49], None).unwrap();
            if moved {
                let m = MoonMove::thrown(150, [0.7, 0.0], [0.05, 0.1], h.moon_mass);
                r.ring.move_moon(&m).unwrap();
                r.ring.set_moon_mass(3e-4).unwrap();
            }
            r
        };
        let (mut a, mut b) = (make(), make().with_one_moon_kernel());
        for batches in [&[1u64; 20][..], &[180, 7, 193], &[400]] {
            a.advance(batches, None).unwrap();
            b.advance(batches, Some(view())).unwrap();
            let bits = |r: &MoonRing| -> Vec<[u32; 4]> {
                let s = r.ring.sim.read_state(r.ring.client());
                let one = |x: f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
                s.into_iter().map(|t| t.map(one)).collect()
            };
            let (x, y) = (bits(&a), bits(&b));
            let off = x.iter().zip(&y).filter(|(x, y)| x != y).count();
            assert_eq!(off, 0, "moved {moved}: tracers that differ");
            let (x, y) = (marks(&a), marks(&b));
            assert_eq!(x.iter().any(|m| *m == 1), moved);
            assert_eq!(x.iter().any(|m| *m == 2), moved);
            assert_eq!(x, y);
        }
    }
}

/// E6, several moons: 20 periods against f64. Prints what it measures.
#[test]
fn several_moons_agree_with_f64() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 10_000;
    let (h, sc) = Header::ring_scenario(71, n as u64).unwrap();
    let steps = (20.0 * std::f64::consts::TAU / h.dt).round() as u64;
    let line = |k: u32, gm, first: f64, gap: f64| -> Vec<Moon> {
        let one = |j: u32| at(j, gm, first + gap * j as f64, 0.31 * j as f64);
        (0..k).map(one).collect()
    };
    let mut thrown = vec![at(0, 1e-5, 0.7, 0.7), at(1, 1e-5, 0.62, 0.0)];
    thrown[1].v = thrown[1].v * 1.1;
    let systems = [
        ("two", line(2, 1e-5, 0.62, 0.16)),
        ("four", line(4, 1e-5, 0.58, 0.08)),
        ("eight", line(8, 1e-6, 0.50, 0.06)),
        (
            "sharing",
            vec![at(0, 1e-5, 0.7, 0.0), at(1, 3e-6, 0.7035, 0.5)],
        ),
        ("one thrown", thrown),
    ];
    for (name, list) in systems {
        let mut ring = MoonRing::new(ctx, &sc, h.dt, 4_000).unwrap();
        ring = ring.with_moons(list.clone());
        // Short and long batches; f64 has no batches.
        let mut left = steps;
        for b in [1, 1, 60, 3].into_iter().cycle() {
            let b = b.min(left);
            assert!(ring.advance(&[b], None).unwrap().is_empty());
            left -= b;
            if left == 0 {
                break;
            }
        }
        let m = &sc.state.massive;
        let moons = Moons::new(1.0, h.dt, list);
        let planet = (m.pos[0], m.vel[0]);
        let mut cpu = MoonTracers::from_tracers(moons, &sc.state.tracers, planet);
        for _ in 0..steps {
            cpu.step();
        }
        assert_eq!(ring.moons(), Some(&cpu.moons), "same moons");

        let gpu = ring.read_cartesian();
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
        let a = bins(&mut gpu.iter().map(|x| x.0.norm()));
        let b = bins(&mut cpu.r.iter().map(|x| x.norm()));
        let full = a.iter().zip(&b).filter(|(_, b)| **b >= 250.0);
        let worst = full.map(|(a, b)| (a / b - 1.0).abs()).fold(0.0, f64::max);
        let marked = marks.iter().filter(|m| **m > 0).count() as f64 / n as f64;
        let mut apart: Vec<f64> = (0..n)
            .filter(|&i| marks[i] == 0 && cpu.near[i] >= 1.0)
            .map(|i| (gpu[i].0 - cpu.r[i]).norm())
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

/// Everything a format 4 file can say, played back twice.
#[test]
fn a_run_with_several_moons_plays_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let chunk = 6_000;
    let (header, sc) = Header::ring_scenario(12, 20_001).unwrap();
    let mut ring = MoonRing::new(ctx, &sc, header.dt, chunk).unwrap();
    let mut events = Vec::new();
    let go = |ring: &mut MoonRing, events: &mut Vec<Event>, batches: &[u64]| {
        for &steps in batches {
            events.push(Event::Advance { steps });
            let ended = ring.advance(&[steps], None).unwrap();
            events.extend(ended.into_iter().map(|(t, e)| ended_event(t, e)));
        }
    };
    let add = |ring: &mut MoonRing, events: &mut Vec<Event>, m: Moon| {
        let (tick, moon) = (ring.step(), state(&m));
        ring.put_moon(&moon).unwrap();
        events.push(Event::Add { tick, moon });
    };

    // The one moon, by the shipped code, then thrown.
    go(&mut ring, &mut events, &[100, 3, 57]);
    let m = MoonMove::thrown(160, [0.8, 0.0], [0.02, 0.05], header.moon_mass);
    ring.ring.move_moon(&m).unwrap();
    let (tick, id, pos, vel) = (160, 0, m.pos, m.vel);
    events.push(Event::Move { tick, id, pos, vel });
    go(&mut ring, &mut events, &[1, 1, 98]);
    // Two more moons, which meet after 2,180 steps or so without the first.
    let first = ring.first_moon().unwrap();
    ring.hand_over(&first);
    events.push(Event::HandOver { tick: 260, first });
    add(&mut ring, &mut events, at(1, 1e-5, 0.7, 0.0));
    add(&mut ring, &mut events, at(2, 1e-5, 0.735, 0.1));
    let early = ring.save().unwrap();
    let from = events.len();
    go(&mut ring, &mut events, &[1, 7, 400]);
    // One dropped on top of the first merges at once.
    let mut on_top = *ring.moons().unwrap().get(0).unwrap();
    (on_top.id, on_top.gm) = (3, 5e-5);
    on_top.r = on_top.r * 1.001;
    let on_top = Moon::circular(3, on_top.gm, on_top.r * (0.8 / on_top.r.norm()), 1.0);
    let here = MoonMove::circular(ring.step(), [on_top.r.x, on_top.r.y], 1e-5);
    let mut zero = state(ring.moons().unwrap().get(0).unwrap());
    (zero.pos, zero.vel) = (here.pos, here.vel);
    ring.put_moon(&zero).unwrap();
    events.push(Event::Move {
        tick: ring.step(),
        id: 0,
        pos: zero.pos,
        vel: zero.vel,
    });
    add(&mut ring, &mut events, on_top);
    go(&mut ring, &mut events, &[1, 200]);
    let how = End::Merged { into: 3 };
    let merged = Event::Ended {
        tick: 669,
        id: 0,
        how,
    };
    assert!(events.contains(&merged), "{events:?}");
    // The merged moon goes, and the other two go on until they meet.
    let tick = ring.step();
    let mut heavy = state(ring.moons().unwrap().get(3).unwrap());
    let before = heavy.mass;
    heavy.mass = 1e-6;
    ring.put_moon(&heavy).unwrap();
    let (id, after) = (3, heavy.mass);
    events.push(Event::Mass {
        tick,
        id,
        before,
        after,
    });
    go(&mut ring, &mut events, &[2000, 1500]);

    let moons_hash = hash_moons(&ring.moon_states());
    let run = Run {
        header,
        preset: String::new(),
        start: Start::Ring,
        receipt: Receipt::default(),
        events,
        moons_hash,
    };
    let bytes = run.encode().unwrap();
    let AnyRun::Several(back) = read(&bytes).unwrap() else {
        panic!("format 4")
    };
    assert_eq!(back, run);
    println!("{} bytes, ends: {:?}", bytes.len(), {
        let ended = run.events.iter();
        let ended = ended.filter(|e| matches!(e, Event::Ended { .. }));
        ended.collect::<Vec<_>>()
    });
    let words = |r: &MoonRing| r.ring.sim.checksum_live(r.ring.client());
    let want = words(&ring);
    let again = play(ctx, &back, chunk).unwrap();
    assert_eq!(words(&again), want);
    assert_eq!(again.moons(), ring.moons());
    drop(again);

    // Back to a saved step, and forward again.
    ring.restore(&early);
    assert_eq!(ring.step(), 260);
    for e in &run.events[from..] {
        match *e {
            Event::Advance { steps } => _ = ring.advance(&[steps], None).unwrap(),
            Event::Add { ref moon, .. } => ring.put_moon(moon).unwrap(),
            Event::Move { id, pos, vel, .. } => {
                let mass = ring.moons().unwrap().get(id).unwrap().gm;
                ring.put_moon(&MoonState { id, mass, pos, vel }).unwrap();
            }
            Event::Mass { id, after, .. } => {
                let mut m = state(ring.moons().unwrap().get(id).unwrap());
                m.mass = after;
                ring.put_moon(&m).unwrap();
            }
            _ => {}
        }
    }
    assert_eq!(words(&ring), want);

    // A file that leaves out an end, or ends the moons elsewhere, is refused.
    let mut wrong = run.clone();
    wrong.moons_hash ^= 1;
    assert!(play(ctx, &wrong, chunk).is_err());
    let mut wrong = run;
    let k = wrong.events.iter().position(|e| *e == merged).unwrap();
    wrong.events[k] = Event::Ended {
        tick: 669,
        id: 0,
        how: End::HitPlanet,
    };
    assert!(play(ctx, &wrong, chunk).is_err());
}
