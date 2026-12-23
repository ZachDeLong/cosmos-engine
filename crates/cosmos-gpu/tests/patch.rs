//! The ring patch (docs/RING-PATCH.md, steps 1 and 2) against the CPU model, small enough to run every time. The full tests are in
//! `examples/ring_patch.rs`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

#[path = "patch_cpu/mod.rs"]
mod cpu;

use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Bodies, Patch, Setup, scatter_start, side};
use std::sync::OnceLock;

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

fn setup(size: f64, measure: bool) -> Setup {
    Setup {
        size,
        steps: 500,
        restitution: 0.5,
        measure,
        hill: 0.0,
        contacts: true,
        push: 0.0,
    }
}

fn gpu_pairs(ctx: &GpuContext, size: f64, pos: &[[f32; 3]], shift: f64) -> Vec<[u32; 2]> {
    let still = vec![[0.0; 3]; pos.len()];
    let mut p = Patch::new(&ctx.client, setup(size, false), pos, &still).unwrap();
    p.touching(&ctx.client, shift).unwrap()
}

/// Every pair checked, with no grid.
fn all_pairs(size: f64, pos: &[[f32; 3]], shift: f64) -> Vec<[u32; 2]> {
    let n = pos.len() as u32;
    (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| [i, j]))
        .filter(|p| cpu::gap(pos, *p, size, shift as f32).0 < 0.0)
        .collect()
}

fn bits(b: &Bodies) -> Vec<[u32; 4]> {
    let all = b.pos.iter().chain(&b.vel);
    all.map(|v| v.map(f32::to_bits)).collect()
}

/// Test 1 in small: from three cells a side up, at many offsets of the edges.
#[test]
fn touching_pairs_match_the_cpu_model() {
    let Some(ctx) = context() else { return };
    let mut across = 0;
    for (k, size) in [6.01, 8.1, 10.0, 25.0, 40.0, 97.3].into_iter().enumerate() {
        for tau in [0.5, 1.5] {
            let (pos, _) = cpu::start(tau, size, 10 + k as u64);
            for turn in [0.0, 0.013, 0.37, 0.5, 0.81, 0.99999] {
                let shift = turn * size;
                let cpu = cpu::touching(&pos, size, shift as f32);
                assert_eq!(
                    gpu_pairs(ctx, size, &pos, shift),
                    cpu,
                    "{size} {tau} {shift}"
                );
                across += cpu
                    .iter()
                    .filter(|p| cpu::gap(&pos, **p, size, shift as f32).1)
                    .count();
            }
        }
    }
    assert!(across > 100, "only {across} pairs across the sliding edge");
}

/// Hand-placed pairs at each edge, at a corner, and exactly on the edges.
#[test]
fn pairs_across_the_edges_are_found_once() {
    let Some(ctx) = context() else { return };
    let (size, h) = (40.0, 20.0f32);
    let shift = 7.25;
    // The patch outward is `shift` lower: x = h at y touches x = -h at y + shift.
    let pos = [
        [h - 0.5, 3.0, 0.0],
        [-h + 0.5, 3.0 + 7.25, 0.0], // touches 0 across the sliding edge
        [-h + 0.5, 3.0, 0.0],        // level with 0, but not touching it
        [5.0, h - 0.4, 0.0],
        [5.0, -h + 0.4, 0.5], // touches 3 across the wrapping edge
        [h - 0.2, h - 3.0, 0.0],
        [-h + 0.2, h - 3.0 + 7.25 - 40.0, 0.0], // touches 5 across both
        [h, -8.0, 0.5],
        [h - 1.9, -8.0, 0.0],   // touches 7, which is exactly on the edge
        [-h, -8.0 + 7.25, 0.0], // the same place as 7, so touches 8 as well
        [-10.0, 0.0, 0.0],
        [-8.001, 0.0, 0.0], // touches 10 by a thousandth
        [-10.0, 6.0, 0.0],
        [-7.999, 6.0, 0.0], // misses 12 by a thousandth
        [12.0, h, 0.0],
        [12.0, -h, 1.0], // the same height as 14, one radius above
    ];
    let want = [
        [0, 1],
        [3, 4],
        [5, 6],
        [7, 8],
        [7, 9],
        [8, 9],
        [10, 11],
        [14, 15],
    ];
    assert_eq!(all_pairs(size, &pos, shift), want, "the case itself");
    assert_eq!(gpu_pairs(ctx, size, &pos, shift), want);
}

/// A clump far over the usual few per cell, and more cells than one level of
/// block totals can hold.
#[test]
fn clumps_and_wide_patches_sort_correctly() {
    let Some(ctx) = context() else { return };
    let (ball, _) = cpu::start(1.5, 12.0, 3);
    let dense: Vec<[f32; 3]> = (0..4)
        .flat_map(|k| {
            ball.iter()
                .map(move |p| [p[0] * 0.2, p[1] * 0.2, p[2] + 0.1 * k as f32])
        })
        .collect();
    assert_eq!(
        gpu_pairs(ctx, 30.0, &dense, 0.0),
        all_pairs(30.0, &dense, 0.0)
    );

    let size = 2600.0;
    let (spots, _) = cpu::start(0.0002, size, 4);
    let wide: Vec<[f32; 3]> = spots
        .iter()
        .flat_map(|s| ball.iter().map(|p| [s[0] + p[0], s[1] + p[1], p[2]]))
        .filter(|p| p[0].abs() < 1300.0 && p[1].abs() < 1300.0)
        .collect();
    let cpu = cpu::touching(&wide, size, 901.5);
    assert!(cpu.len() > 1000);
    assert_eq!(gpu_pairs(ctx, size, &wide, 901.5), cpu);
}

/// The same impulses as the CPU model, where many contacts share a particle.
#[test]
fn one_step_matches_the_cpu_model() {
    one_step(0.0);
}

/// The same with overlapping pairs pushed apart.
#[test]
fn one_step_with_a_push_matches_the_cpu_model() {
    one_step(10.0);
}

fn one_step(push: f64) {
    let Some(ctx) = context() else { return };
    let size = side(4000, 1.5);
    let (pos, vel) = cpu::start(1.5, size, 5);
    let s = Setup {
        push,
        ..setup(size, true)
    };
    let mut p = Patch::new(&ctx.client, s, &pos, &vel).unwrap();
    p.step(&ctx.client);
    let got = p.bodies(&ctx.client).by_number();
    let (at, speed, flow, hits) = cpu::run(&pos, &vel, size, 500, 1, push);
    let mut worst = [0.0f64; 2];
    for i in 0..pos.len() {
        for k in 0..3 {
            worst[0] = worst[0].max((got.pos[i][k] as f64 - at[i][k]).abs());
            worst[1] = worst[1].max((got.vel[i][k] as f64 - speed[i][k]).abs());
        }
    }
    let t = p.tally(&ctx.client);
    let (gpu_flow, gpu_hits) = (t.flow, t.hits);
    eprintln!("worst {worst:?}, flow {gpu_flow} {flow}, impulses {gpu_hits} {hits}");
    assert_eq!(gpu_hits, hits as f64);
    assert!(hits > 1000);
    assert!(worst[0] < 1e-4 && worst[1] < 1e-3, "{worst:?}");
    assert!(
        (gpu_flow - flow).abs() < 1e-4 * flow.abs(),
        "{gpu_flow} {flow}"
    );
}

/// Test 3 in small. Measuring must not change the run either.
#[test]
fn a_run_repeats_bit_for_bit() {
    let Some(ctx) = context() else { return };
    let size = side(20_000, 1.5);
    let (pos, vel) = cpu::start(1.5, size, 6);
    let run = |measure: bool| {
        let mut p = Patch::new(&ctx.client, setup(size, measure), &pos, &vel).unwrap();
        for _ in 0..600 {
            p.step(&ctx.client);
        }
        bits(&p.bodies(&ctx.client))
    };
    let first = run(false);
    assert!(first == run(false), "two runs differ");
    assert!(first == run(true), "measuring changed the run");
}

#[test]
fn bad_patches_are_refused() {
    let Some(ctx) = context() else { return };
    let one = [[0.0f32; 3]];
    let new = |s: Setup, p: &[[f32; 3]], v: &[[f32; 3]]| Patch::new(&ctx.client, s, p, v).is_err();
    let good = setup(50.0, false);
    assert!(!new(good, &one, &one));
    assert!(new(good, &[], &[]));
    assert!(new(good, &one, &[]));
    assert!(new(good, &[[f32::NAN, 0.0, 0.0]], &one));
    assert!(new(setup(5.0, false), &one, &one));
    assert!(new(Setup { steps: 0, ..good }, &one, &one));
    let bouncy = Setup {
        restitution: 1.5,
        ..good
    };
    assert!(new(bouncy, &one, &one));
}

/// Every particle's pull within what rounding allows: an even patch, one with
/// fewer particles than a tile, and a tight ball across the edges.
#[test]
fn gravity_matches_the_cpu_model() {
    let Some(ctx) = context() else { return };
    let with = |size: f64| Setup {
        hill: 0.81,
        ..setup(size, false)
    };
    let (even, _) = cpu::start(0.5, 120.0, 7);
    let (ball, _) = cpu::start(1.5, 30.0, 8);
    // Centred on a corner, so that it wraps over both kinds of edge.
    let ball: Vec<[f32; 3]> = ball
        .iter()
        .map(|p| {
            let x = 60.0 + 0.3 * p[0];
            let y = 60.0 + 0.3 * p[1];
            // Past the outer edge lies the inner one, 13 further along.
            let over = |q: f32| if q > 60.0 { q - 120.0 } else { q };
            if x > 60.0 {
                [x - 120.0, over(over(y) + 13.0), p[2]]
            } else {
                [x, over(y), p[2]]
            }
        })
        .collect();
    for (pos, what) in [
        (&even, "even"),
        (&even[..50].to_vec(), "few"),
        (&ball, "ball"),
    ] {
        for shift in [0.0, 13.0, 60.0, 119.99] {
            let mut p = Patch::new(&ctx.client, with(120.0), pos, pos).unwrap();
            let gpu = p.pull(&ctx.client, shift);
            let cpu = cpu::pull(pos, 120.0, shift as f32);
            let limit = cpu::rounding_limit(pos, 120.0, shift as f32);
            let mut worst = 0.0f64;
            for i in 0..pos.len() {
                let off: f64 = (0..3).map(|k| (gpu[i][k] as f64 - cpu[i][k]).powi(2)).sum();
                worst = worst.max(off.sqrt() / (limit[i][0] + limit[i][1]));
            }
            eprintln!("{what} {shift}: {worst:.3} of the limit");
            assert!(worst < 1.0, "{what} {shift}: {worst} times the limit");
        }
    }
}

/// Where gravity comes in the step: a few whole steps without contacts.
#[test]
fn a_step_with_gravity_matches_the_cpu_model() {
    let Some(ctx) = context() else { return };
    let size = side(1000, 0.5);
    let (pos, vel) = cpu::start_with(0.5, size, 2, 0.81);
    let mut p = Patch::new(
        &ctx.client,
        Setup {
            hill: 0.81,
            contacts: false,
            ..setup(size, false)
        },
        &pos,
        &vel,
    )
    .unwrap();
    for _ in 0..5 {
        p.step(&ctx.client);
    }
    let got = p.bodies(&ctx.client);
    cpu::free(&pos, &vel, size, 0.81, 500, 5, |k, at, speed| {
        if k < 5 {
            return;
        }
        let mut worst = [0.0f64; 2];
        for i in 0..pos.len() {
            for k in 0..3 {
                worst[0] = worst[0].max((got.pos[i][k] as f64 - at[i][k]).abs());
                worst[1] = worst[1].max((got.vel[i][k] as f64 - speed[i][k]).abs());
            }
        }
        eprintln!("worst {worst:?}");
        assert!(worst[0] < 1e-3 && worst[1] < 1e-3, "{worst:?}");
    });
}

#[test]
fn a_run_with_gravity_repeats_bit_for_bit() {
    let Some(ctx) = context() else { return };
    let size = side(3000, 0.5);
    let (pos, vel) = cpu::start_with(0.5, size, 3, 0.81);
    let run = || {
        let s = Setup {
            hill: 0.81,
            ..setup(size, false)
        };
        let mut p = Patch::new(&ctx.client, s, &pos, &vel).unwrap();
        for _ in 0..600 {
            p.step(&ctx.client);
        }
        bits(&p.bodies(&ctx.client))
    };
    assert!(run() == run());
}

/// What is drawn between two steps ends where the next step puts it, so
/// nothing jumps, and starts where the last one left it.
#[test]
fn drawing_runs_from_one_step_to_the_next() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let size = side(5_000, 0.5);
    let (pos, vel) = scatter_start(5_000, size, 0.0, 3);
    let setup = Setup {
        push: 10.0,
        ..setup(size, false)
    };
    let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
    let read = |h: &cubecl::server::Handle| {
        let b = c.read_one(h.clone()).expect("read");
        let v = b.as_chunks::<4>().0.iter().map(|q| f32::from_le_bytes(*q));
        let v: Vec<f32> = v.take(5_000 * 4).collect();
        let mut v = v.as_chunks::<4>().0.to_vec();
        v.sort_by(|a, b| a[3].total_cmp(&b[3]));
        v
    };
    for _ in 0..3 {
        let first = p.shown(c, 0.0);
        let (a, b) = (read(&first.pos), p.bodies(c).by_number().pos);
        assert_eq!(a, b, "at the step itself");
        let last = p.shown(c, p.dt());
        let (a, shift) = (read(&last.pos), last.shift);
        p.step(c);
        assert!((shift - p.shift() as f64).abs() < 1e-3);
        for (a, b) in a.iter().zip(&p.bodies(c).by_number().pos) {
            // The step also wraps at the edges.
            let k = ((a[0] - b[0]) as f64 / size).round();
            let dx = (a[0] - b[0]) as f64 - k * size;
            let dy = (a[1] - b[1]) as f64 + k * shift;
            let dy = dy - size * (dy / size).round();
            let off = dx.hypot(dy).hypot((a[2] - b[2]) as f64);
            assert!(off < 2e-4, "{a:?} and {b:?}");
        }
    }
}

/// The sandbox's starting positions do not overlap, at any density it offers.
#[test]
fn a_start_has_no_overlaps() {
    for (n, tau, hill) in [(20_000, 0.1, 0.81), (20_000, 0.5, 0.0), (20_000, 2.0, 0.9)] {
        let size = side(n, tau);
        let (pos, vel) = scatter_start(n, size, hill, 7);
        assert_eq!((pos.len(), vel.len()), (n, n));
        assert_eq!(cpu::touching(&pos, size, 0.0), Vec::<[u32; 2]>::new());
    }
}

/// Switching gravity off and on again without a step in between changes
/// nothing, and a switched patch goes on exactly as one set up that way.
#[test]
fn gravity_switches_between_steps() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let size = side(4_000, 0.5);
    let (pos, vel) = scatter_start(4_000, size, 0.81, 5);
    let run = |switch: bool| {
        let setup = Setup {
            hill: 0.81,
            ..setup(size, false)
        };
        let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
        for k in 0..40 {
            if switch && k % 7 == 0 {
                p.change(0.0, 0.2, 10.0);
                p.change(0.81, 0.5, 0.0);
            }
            p.step(c);
        }
        let with = p.bodies(c);
        p.change(0.0, 0.5, 0.0);
        p.step(c);
        (with, p.bodies(c))
    };
    let (a, b) = (run(false), run(true));
    assert_eq!(a, b);
}

/// Done piece by piece, a step gives the same bits, however it is cut. Until
/// its last piece the patch shows as it was, and changes wait for the next one.
#[test]
fn a_step_in_pieces_is_the_same_step() {
    use cosmos_gpu::mesh::Shape;
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let n = 9_000;
    let size = side(n, 0.5);
    let (pos, vel) = scatter_start(n, size, 0.81, 9);
    let mesh = Shape::fit(size, n, 0.81);
    for (hill, mesh) in [(0.0, None), (0.81, None), (0.81, Some(mesh))] {
        let new = || {
            let setup = Setup {
                hill,
                push: 10.0,
                ..setup(size, false)
            };
            let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
            p.use_mesh(c, mesh);
            p
        };
        let (mut whole, mut cut, mut seen) = (new(), new(), new());
        let read = |h: &cubecl::server::Handle| c.read_one(h.clone()).expect("read").to_vec();
        for k in 0..12u32 {
            whole.change(hill, if k < 7 { 0.5 } else { 0.2 }, 10.0);
            whole.step(c);
            let shown = |p: &mut Patch| {
                let s = p.shown(c, 0.004);
                let all = [&s.pos, &s.cells, &s.slots, &s.start].map(read);
                (all, [s.shift, s.step_shift], s.turns, p.steps_done())
            };
            // Before the first step, showing it sorts it, and the sum over all
            // pairs runs in that order. So another one is shown then.
            let before = shown(if k == 0 { &mut seen } else { &mut cut });
            let pieces: Vec<u32> = (0..cut.costs().len() as u32)
                .map(|j| 1 + j % 4 * k)
                .collect();
            cut.begin(c, &pieces);
            let mut done = 0;
            loop {
                let (_, piece, of) = cut.next_piece().expect("under way");
                assert!(piece < of);
                if k == 6 && done == 1 {
                    cut.change(hill, 0.2, 10.0);
                }
                if done % 5 == 0 {
                    assert!(before == shown(&mut cut), "step {k}, piece {done}");
                }
                done += 1;
                if cut.go_on(c) {
                    break;
                }
            }
            assert!(cut.next_piece().is_none() && done as usize >= pieces.len());
            assert_eq!(whole.steps_done(), cut.steps_done());
        }
        assert!(
            bits(&whole.bodies(c)) == bits(&cut.bodies(c)),
            "hill {hill}"
        );
    }
}

/// The grid that finds overlaps while particles are placed changes nothing:
/// looking at all of them gives the same places.
#[test]
fn a_start_is_the_same_without_a_grid() {
    use cosmos_core::rng::Rng;
    for (n, tau, hill) in [(700, 0.5, 0.81), (900, 2.0, 0.9), (60, 0.1, 0.0)] {
        let size = side(n, tau);
        let (pos, _) = scatter_start(n, size, hill, 21);
        let speed = match hill {
            0.0 => 1.0f64,
            _ => (2.0 * 3.36 * 12.0 * hill.powi(3) * tau / std::f64::consts::PI).max(1.0),
        };
        let height = speed.max(2.7 * tau);
        let (mut rng, mut other) = (Rng::new(21), Rng::new(!21));
        let mut normal = || {
            let long = (-2.0 * other.uniform_open0().ln()).sqrt();
            long * (std::f64::consts::TAU * other.uniform()).cos()
        };
        let mut want: Vec<[f32; 3]> = Vec::new();
        for _ in 0..n {
            let mut p = [0.0f32; 3];
            for _ in 0..200 {
                p = [
                    ((rng.uniform() - 0.5) * size) as f32,
                    ((rng.uniform() - 0.5) * size) as f32,
                    (height * normal()) as f32,
                ];
                let off = |k: usize, o: &[f32; 3]| {
                    let d = (p[k] - o[k]) as f64;
                    d - size * (d / size).round()
                };
                let touches = |o: &[f32; 3]| {
                    let up = (p[2] - o[2]) as f64;
                    off(0, o).powi(2) + off(1, o).powi(2) + up.powi(2) < 4.0
                };
                if !want.iter().any(touches) {
                    break;
                }
            }
            want.push(p);
        }
        assert_eq!(pos, want, "{n} at {tau}");
    }
}

/// The map for far views has every particle in it, where it is, in all of its
/// levels, also across the edges.
#[test]
fn the_map_has_every_particle() {
    use cosmos_gpu::patch::Cover;
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let size = 100.0;
    // One in a corner, one on the sliding edge and three inside.
    let pos = [
        [50.0f32, 50.0, 0.0],
        [-50.0, 11.0, 2.0],
        [3.1, -20.2, 0.0],
        [3.3, -20.9, 1.0],
        [-31.0, 27.0, 0.0],
    ];
    let mut p = Patch::new(c, setup(size, false), &pos, &[[0.0; 3]; 5]).unwrap();
    // The edges slide a quarter of a patch.
    let ahead = 0.25 / 1.5;
    let shown = p.shown(c, ahead);
    let read = |h: &cubecl::server::Handle, len: usize| -> Vec<f32> {
        let b = c.read_one(h.clone()).expect("read");
        let all = b.as_chunks::<4>().0.iter().take(len);
        all.map(|q| f32::from_le_bytes(*q)).collect()
    };
    let side = shown.cover.side as usize;
    let square = size / side as f64;
    assert!(
        side.is_power_of_two() && (2.0..=4.0).contains(&square),
        "{square}"
    );
    let map = read(&shown.cover.map, Cover::len(side as u32));
    let at = read(&shown.pos, 20);
    let (mut from, mut m) = (0, side);
    while m >= 2 {
        let level = &map[from..from + m * m];
        // Together they cover five times pi.
        let all: f64 = level.iter().map(|q| *q as f64).sum::<f64>() * (size / m as f64).powi(2);
        assert!(
            (all / (5.0 * std::f64::consts::PI) - 1.0).abs() < 0.01,
            "{m}: {all}"
        );
        // Each is in the squares around it.
        for q in at.as_chunks::<4>().0 {
            let x = q[0] as f64 / size;
            let y = q[1] as f64 / size + x * 0.25;
            let near = |v: f64, k: usize| {
                let d = v * m as f64 - (k as f64 + 0.5);
                (d - m as f64 * (d / m as f64).round()).abs() < 1.0
            };
            let here = (0..m * m).filter(|k| near(x, k / m) && near(y, k % m));
            let sum: f64 = here.map(|k| level[k] as f64).sum::<f64>();
            let sum = sum * (size / m as f64).powi(2);
            assert!(sum > 0.99 * std::f64::consts::PI, "{q:?} at {m}: {sum}");
        }
        from += m * m;
        m /= 2;
    }
    assert_eq!(from, map.len());
}
