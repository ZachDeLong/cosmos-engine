//! The colliding ring patch (docs/RING-PATCH.md, step 1) against the CPU
//! model, small enough to run every time. The full tests are in
//! `examples/ring_patch.rs`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

#[path = "patch_cpu/mod.rs"]
mod cpu;

use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Bodies, Patch, Setup, side};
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
    let Some(ctx) = context() else { return };
    let size = side(4000, 1.5);
    let (pos, vel) = cpu::start(1.5, size, 5);
    let mut p = Patch::new(&ctx.client, setup(size, true), &pos, &vel).unwrap();
    p.step(&ctx.client);
    let got = p.bodies(&ctx.client).by_number();
    let (at, speed, flow, hits) = cpu::run(&pos, &vel, size, 500, 1);
    let mut worst = [0.0f64; 2];
    for i in 0..pos.len() {
        for k in 0..3 {
            worst[0] = worst[0].max((got.pos[i][k] as f64 - at[i][k]).abs());
            worst[1] = worst[1].max((got.vel[i][k] as f64 - speed[i][k]).abs());
        }
    }
    let (gpu_flow, gpu_hits) = p.tally(&ctx.client);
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
