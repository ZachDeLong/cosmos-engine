//! Mesh gravity for the ring patch (docs/RING-PATCH-MESH.md) against its CPU
//! version, small enough to run every time. The full comparison is in
//! `examples/patch_mesh.rs`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

#[path = "patch_mesh_cpu/mod.rs"]
mod cpu;
#[path = "patch_cpu/mod.rs"]
mod start;

use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::{Shape, Transform};
use cosmos_gpu::patch::{Patch, Setup};
use cubecl::prelude::*;
use std::f64::consts::TAU;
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

fn setup(size: f64, hill: f64) -> Setup {
    Setup {
        size,
        steps: 500,
        restitution: 0.5,
        measure: false,
        hill,
        contacts: true,
        push: 0.0,
    }
}

/// Root mean square of all numbers, and of the differences.
fn sizes(got: &[f64], want: &[f64]) -> (f64, f64) {
    let rms = |v: &mut dyn Iterator<Item = f64>| {
        (v.map(|q| q * q).sum::<f64>() / want.len() as f64).sqrt()
    };
    let off = rms(&mut got.iter().zip(want).map(|(a, b)| a - b));
    (rms(&mut want.iter().copied()), off)
}

/// Lengths with and without a round of twos, against the definition in f64,
/// and there and back.
#[test]
fn the_transform_is_a_fourier_transform() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    for log2 in [4u32, 5, 6] {
        let n = 1usize << log2;
        let layers = 2;
        let t = Transform::new(c, log2, layers);
        let start: Vec<f32> = (0..t.len() * 2)
            .map(|k| ((k * k * 7 + 3 * k) % 101) as f32 / 101.0 - 0.5)
            .collect();
        let mesh = c.create_from_slice(f32::as_bytes(&start));
        let read = || -> Vec<f64> {
            let b = c.read_one(mesh.clone()).expect("read");
            f32::from_bytes(&b).iter().map(|q| *q as f64).collect()
        };
        t.rows(c, &mesh, 1.0, false);
        t.columns(c, &mesh, false);
        let there = read();
        t.columns(c, &mesh, true);
        t.rows(c, &mesh, 1.0 / (n * n) as f32, true);
        let back = read();
        let mut want = Vec::new();
        for layer in start.chunks(2 * n * n) {
            for (kx, ky) in (0..n * n).map(|k| (k / n, k % n)) {
                let mut sum = [0.0f64; 2];
                for (x, y) in (0..n * n).map(|k| (k / n, k % n)) {
                    let turn = ((kx * x + ky * y) % n) as f64 / n as f64;
                    let (s, co) = (-TAU * turn).sin_cos();
                    let at = 2 * (x * n + y);
                    let (a, b) = (layer[at] as f64, layer[at + 1] as f64);
                    sum[0] += a * co - b * s;
                    sum[1] += a * s + b * co;
                }
                want.extend(sum);
            }
        }
        let (size, off) = sizes(&there, &want);
        assert!(off < 1e-6 * size, "{n}: {off:e} of {size:e}");
        let whole: Vec<f64> = start.iter().map(|q| *q as f64).collect();
        let (size, off) = sizes(&back, &whole);
        assert!(off < 1e-6 * size, "{n} there and back: {off:e} of {size:e}");
    }
}

/// The Fourier transform of `line`, whose length is a power of two, in f64.
/// `waves` holds one turn in as many steps.
fn fourier(line: &mut [[f64; 2]], waves: &[[f64; 2]]) {
    let n = line.len();
    for k in 0..n {
        let back = k.reverse_bits() >> (usize::BITS - n.ilog2());
        if k < back {
            line.swap(k, back);
        }
    }
    let mut half = 1;
    while half < n {
        for part in line.chunks_exact_mut(2 * half) {
            let (even, odd) = part.split_at_mut(half);
            for (k, (e, o)) in even.iter_mut().zip(odd).enumerate() {
                let ([a, b], [c, s]) = (*o, waves[k * (n / (2 * half))]);
                let [x, y] = [a * c - b * s, a * s + b * c];
                *o = [e[0] - x, e[1] - y];
                *e = [e[0] + x, e[1] + y];
            }
        }
        half *= 2;
    }
}

/// The sizes that large patches use, 128 to 1,024 nodes a side, against a
/// transform on the CPU, and there and back.
#[test]
fn large_transforms_match_the_cpu() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    for log2 in 7u32..=10 {
        let n = 1usize << log2;
        let t = Transform::new(c, log2, 2);
        // Not a repeating pattern: those have only a few waves in them.
        let mut state = 7u32 + log2;
        let start: Vec<f32> = (0..t.len() * 2)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect();
        let mesh = c.create_from_slice(f32::as_bytes(&start));
        let read = || -> Vec<f64> {
            let b = c.read_one(mesh.clone()).expect("read");
            f32::from_bytes(&b).iter().map(|q| *q as f64).collect()
        };
        t.rows(c, &mesh, 1.0, false);
        t.columns(c, &mesh, false);
        let there = read();
        t.columns(c, &mesh, true);
        t.rows(c, &mesh, 1.0 / (n * n) as f32, true);
        let back = read();
        let wave = |k: usize| {
            let (s, c) = (-TAU * k as f64 / n as f64).sin_cos();
            [c, s]
        };
        let waves: Vec<_> = (0..n).map(wave).collect();
        let mut want = Vec::new();
        for layer in start.as_chunks::<2>().0.chunks(n * n) {
            let mut all: Vec<[f64; 2]> = layer.iter().map(|z| z.map(f64::from)).collect();
            for row in all.chunks_mut(n) {
                fourier(row, &waves);
            }
            for y in 0..n {
                let mut column: Vec<_> = (0..n).map(|x| all[x * n + y]).collect();
                fourier(&mut column, &waves);
                (0..n).for_each(|x| all[x * n + y] = column[x]);
            }
            want.extend(all.into_iter().flatten());
        }
        let whole: Vec<f64> = start.iter().map(|q| *q as f64).collect();
        for (what, got, want) in [("there", there, want), ("and back", back, whole)] {
            let (size, off) = sizes(&got, &want);
            println!("{n} {what}: off by {:.2e} of {size:.2e}", off / size);
            assert!(off < 1e-6 * size, "{n} {what}: {off:e} of {size:e}");
        }
    }
}

/// The pull on every particle, at offsets of the sliding edge where the mesh
/// leans by nothing, a little and the most. The second patch is so dense that
/// it needs more layers than are written out in the kernel.
///
/// The limit is that of docs/RING-PATCH-MESH.md, a third of the method's own
/// error. The counters' 16 bits make about 0.03% here.
#[test]
fn the_pull_matches_the_cpu_version() {
    let Some(ctx) = context() else { return };
    let size = 80.0;
    for (tau, hill, most) in [(0.5, 0.81, 24), (1.5, 0.81, 96)] {
        let (pos, vel) = start::start_with(tau, size, 3, hill);
        let mut p = Patch::new(&ctx.client, setup(size, hill), &pos, &vel).unwrap();
        p.use_mesh(&ctx.client, Some(Shape::fit(size, pos.len(), hill)));
        for shift in [0.0f64, 13.0, 39.9, 40.1, 79.99] {
            let got = p.pull(&ctx.client, shift);
            let b = p.bodies(&ctx.client);
            let at: Vec<[f32; 3]> = b.pos.iter().map(|q| [q[0], q[1], q[2]]).collect();
            let mesh = p.mesh().expect("a mesh");
            assert!(mesh.layers() <= most && (most == 24 || mesh.layers() > 24));
            let want = cpu::mesh_pull(&at, size, shift as f32, mesh.side(), mesh.layers());
            let got: Vec<f64> = got.iter().flatten().map(|q| *q as f64).collect();
            let (size, off) = sizes(&got, &want.concat());
            println!(
                "depth {tau}, {} layers, shift {shift}: off by {:.5}%",
                mesh.layers(),
                100.0 * off / size
            );
            assert!(off < 1e-3 * size, "depth {tau}, shift {shift}");
        }
    }
}

/// Whole numbers on the mesh, and particles in a fixed order.
#[test]
fn a_run_on_the_mesh_repeats_bit_for_bit() {
    let Some(ctx) = context() else { return };
    let size = 120.0;
    let (pos, vel) = start::start_with(0.5, size, 5, 0.81);
    let run = || {
        let mut p = Patch::new(&ctx.client, setup(size, 0.81), &pos, &vel).unwrap();
        p.use_mesh(&ctx.client, Some(Shape::fit(size, pos.len(), 0.81)));
        (0..400).for_each(|_| p.step(&ctx.client));
        let b = p.bodies(&ctx.client);
        let all = b.pos.iter().chain(&b.vel);
        all.map(|v| v.map(f32::to_bits)).collect::<Vec<_>>()
    };
    let first = run();
    assert!(
        first
            .iter()
            .flatten()
            .all(|w| f32::from_bits(*w).is_finite())
    );
    assert_eq!(first, run());
}
