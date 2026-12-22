//! Times a large ring's step and drawing, and sums up all it writes
//! (docs/OPTIMIZATION.md).
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example speed -- 50000000 8
//! ```
//!
//! Build it in two versions of the code and run them in turn: the sums must be
//! the same. Times are whole calls, from the first command to an idle GPU.

use cosmos_core::replay::Header;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::moons::MoonRing;
use std::time::Instant;

/// The ring at 1080p, seen from `tilt` (0 above) at a scale of `zoom`.
fn view(tilt: f32, zoom: f32, tau: f64) -> View {
    let mut m = [0.0f32; 16];
    let c = tilt.cos();
    (m[0], m[5], m[10], m[15]) = (0.55 * zoom, 0.98 * zoom * c, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, -50.0 * tilt.sin(), 50.0 * c],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (1920, 1080),
        radial: false,
        gain: 100.0,
    }
}

fn hash(words: impl Iterator<Item = u32>) -> u64 {
    words.fold(0xcbf2_9ce4_8422_2325, |h, x| {
        (h ^ x as u64).wrapping_mul(0x100_0000_01b3)
    })
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    let args = std::env::args().skip(1);
    let args: Vec<u64> = args.map(|x| x.parse().expect("a number")).collect();
    let [n, rounds] = args[..] else {
        panic!("speed TRACERS ROUNDS");
    };
    println!("{}, {n} tracers, {rounds} rounds", ctx.adapter_summary());
    let (h, sc) = Header::ring_scenario(12, n).expect("ring");
    let mut ring = MoonRing::new(&ctx, &sc, h.dt, CHUNK).expect("ring");
    drop(sc);
    ring.advance(&[400], None).expect("advance");
    let start = ring.save().expect("snapshot");
    let client = ctx.client.clone();
    let sync = || cubecl::future::block_on(client.sync()).expect("sync");
    let above = |tau| view(0.0, 1.0, tau);
    type View1 = fn(f64) -> View;
    // Name, steps, and what to draw.
    let cases: [(&str, u64, Option<View1>); 9] = [
        ("1 step", 1, None),
        ("1 + draw", 1, Some(above)),
        ("draw", 0, Some(above)),
        ("4 + draw", 4, Some(above)),
        ("12 + draw", 12, Some(above)),
        ("draw, tilt", 0, Some(|tau| view(1.2, 1.0, tau))),
        ("draw close", 0, Some(|tau| view(0.6, 4.0, tau))),
        ("1, tilted", 1, Some(|tau| view(1.2, 1.0, tau))),
        ("1, close", 1, Some(|tau| view(0.6, 4.0, tau))),
    ];
    let mut ms = vec![Vec::new(); cases.len()];
    let mut seen = Vec::new();
    for round in 0..=rounds {
        ring.restore(&start);
        ring.advance(&[8], Some(above(0.0))).expect("advance");
        sync();
        for (k, (_, steps, look)) in cases.iter().enumerate() {
            let look = look.map(|v| v(1e-4 * (k + 1) as f64));
            let t = Instant::now();
            match (steps, look) {
                (0, Some(v)) => drop(ring.ring.sim.image(&client, v)),
                (steps, look) => drop(ring.advance(&[*steps], look).expect("advance")),
            }
            sync();
            let t = t.elapsed().as_secs_f64() * 1e3;
            if round > 0 {
                ms[k].push(t);
            } else if look.is_some() {
                let (image, _) = ring.image().expect("drawn");
                let bytes = client.read_one(image).expect("read");
                let words = bytes.as_chunks::<4>().0.iter();
                seen.push(hash(words.map(|x| u32::from_le_bytes(*x))));
            }
        }
        if round == 0 {
            let sim = &ring.ring.sim;
            let state = sim.read_state(&client);
            seen.push(hash(state.iter().flatten().map(|x| x.to_bits())));
            seen.push(hash(sim.read_diag(&client).into_iter()));
            seen.push(hash(
                sim.read_enc_min(&client).into_iter().map(f32::to_bits),
            ));
            let all = seen.iter().flat_map(|x| [*x as u32, (*x >> 32) as u32]);
            println!("pictures, states and warnings: {:016x}", hash(all));
        }
    }
    for ((name, ..), x) in cases.iter().zip(&mut ms) {
        x.sort_by(f64::total_cmp);
        println!(
            "{name:>10} {:7.2} least {:7.2} median",
            x[0],
            x[x.len() / 2]
        );
    }
}
