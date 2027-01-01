//! How a card rounds: what WGSL leaves to the driver, asked of the card that is there
//! (research/notes/built-in-card.md). The built-in graphics: `VK_LOADER_DRIVERS_SELECT='*amd*'`.
//!
//! `cargo run --release -p cosmos-gpu --example card_rounding`

use cosmos_gpu::GpuContext;
use cubecl::prelude::*;

const N: usize = 1 << 20;
const OUT: usize = 8;

#[cube(launch)]
fn ask(a: &[f32], b: &[f32], out: &mut [f32]) {
    let i = ABSOLUTE_POS;
    let (x, y) = (a[i], b[i]);
    let k = i * 8;
    let p = x * y;
    out[k] = p;
    // Not 0 if the product goes into the sum unrounded.
    out[k + 1] = x * y - y;
    out[k + 2] = x / y;
    out[k + 3] = f32::sqrt(x);
    out[k + 4] = f32::sin(x);
    out[k + 5] = f32::cos(x);
    out[k + 6] = f32::sqrt(x * x + y * y);
    // Smaller than the smallest normal number.
    out[k + 7] = x * 1.0e-39f32;
}

/// Units in the last place of `right` that `got` is off.
fn off(got: f32, right: f64) -> f64 {
    let near = right as f32;
    let unit = f64::from(f32::from_bits(near.abs().to_bits() + 1) - near.abs());
    (f64::from(got) - right).abs() / unit
}

fn main() {
    let ctx = GpuContext::new().expect("a card");
    println!("{}", ctx.adapter_summary());
    let mut z = 1u64;
    let mut dice = || {
        z = z
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        0.5 + (z >> 40) as f32 / (1u64 << 24) as f32 * 0.5
    };
    let a: Vec<f32> = (0..N).map(|_| dice()).collect();
    let b: Vec<f32> = (0..N).map(|_| dice()).collect();
    let c = &ctx.client;
    let (ha, hb) = (
        c.create_from_slice(f32::as_bytes(&a)),
        c.create_from_slice(f32::as_bytes(&b)),
    );
    let out = c.empty(4 * N * OUT);
    #[allow(unsafe_code)]
    // SAFETY: the lengths are those of the buffers.
    unsafe {
        ask::launch(
            c,
            CubeCount::Static((N / 256) as u32, 1, 1),
            CubeDim::new_1d(256),
            BufferArg::from_raw_parts(ha, N),
            BufferArg::from_raw_parts(hb, N),
            BufferArg::from_raw_parts(out.clone(), N * OUT),
        );
    }
    let all = c.read_one(out).expect("numbers");
    let all = f32::from_bytes(&all);
    let f = |i: usize| (f64::from(a[i]), f64::from(b[i]));
    let names = [
        "x y",
        "x / y",
        "sqrt x",
        "sin x",
        "cos x",
        "sqrt(x x + y y)",
    ];
    let right: [fn(f64, f64) -> f64; 6] = [
        |x, y| x * y,
        |x, y| x / y,
        |x, _| x.sqrt(),
        |x, _| x.sin(),
        |x, _| x.cos(),
        |x, y| (x * x + y * y).sqrt(),
    ];
    for (n, k) in [0, 2, 3, 4, 5, 6].into_iter().enumerate() {
        let (mut most, mut sum) = (0.0f64, 0.0);
        for i in 0..N {
            let (x, y) = f(i);
            let o = off(all[i * OUT + k], right[n](x, y));
            most = most.max(o);
            sum += o * o;
        }
        println!(
            "{:>16}: {:.2} last places off in the mean, {most:.2} at most",
            names[n],
            (sum / N as f64).sqrt()
        );
    }
    let fused = (0..N).filter(|&i| {
        let plain = a[i] * b[i] - b[i];
        let once = a[i].mul_add(b[i], -b[i]);
        plain != once && all[i * OUT + 1] == once
    });
    let differ = (0..N).filter(|&i| a[i] * b[i] - b[i] != a[i].mul_add(b[i], -b[i]));
    println!(
        "x y - y: rounded once in {} of {} that can tell",
        fused.count(),
        differ.count()
    );
    let kept = (0..N).filter(|&i| all[i * OUT + 7] != 0.0).count();
    println!(
        "numbers below 1.2e-38: {}",
        if kept > 0 { "kept" } else { "are 0" }
    );
}
