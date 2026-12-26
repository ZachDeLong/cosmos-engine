//! Time of the ring patch's steps with gravity between all pairs, and a sum over
//! the state, to compare builds. No window.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example pairs_time -- 60000 [WARM [CALLS]]
//! ```

use cosmos_gpu::GpuContext;
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
use std::time::Instant;

fn main() {
    let args: Vec<usize> = (std::env::args().skip(1))
        .map(|a| a.parse().expect("a number"))
        .collect();
    let n = args.first().copied().unwrap_or(60_000);
    let warm = args.get(1).copied().unwrap_or(300);
    let calls = args.get(2).copied().unwrap_or(200);
    let ctx = GpuContext::new().expect("a card");
    let wait = || cubecl::future::block_on(ctx.client.sync()).expect("sync");
    let (size, hill) = (side(n, 0.5), 0.81);
    let (pos, vel) = scatter_start(n, size, hill, 11);
    let setup = Setup {
        size,
        steps: 500,
        restitution: 0.5,
        measure: false,
        hill,
        contacts: true,
        push: 10.0,
    };
    let mut patch = Patch::new(&ctx.client, setup, &pos, &vel).expect("patch");
    let mut ms = Vec::new();
    for k in 0..warm + calls {
        let t = Instant::now();
        patch.step(&ctx.client);
        wait();
        if k >= warm {
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
    }
    ms.sort_by(f64::total_cmp);
    let at = |share: f64| ms[((ms.len() - 1) as f64 * share) as usize];
    let state = patch.bodies(&ctx.client);
    let words = state.pos.iter().chain(&state.vel).flatten();
    let sum = words.fold(0xcbf2_9ce4_8422_2325u64, |h, x| {
        (h ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3)
    });
    println!(
        "{n} particles, {} steps: {:.2} ms a step, 99th {:.2}, state {sum:016x}",
        warm + calls,
        at(0.5),
        at(0.99)
    );
}
