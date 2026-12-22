//! Times what it takes to make a large ring (docs/LOADING.md).
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example load -- 50000000 3
//! ```
//!
//! With a third argument, whatever it is, the plain way: a whole ring in
//! ordinary memory first, on one thread.

use cosmos_core::replay::Header;
use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::{self, Progress};
use cosmos_gpu::ring_session::{GpuRing, check_memory};
use std::time::Instant;

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |k: usize| args[k].parse().expect("a number");
    let (n, rounds): (u64, u64) = (number(0), number(1));
    println!("{}, {n} tracers", ctx.adapter_summary());
    for _ in 0..rounds {
        let t = Instant::now();
        let (header, ring) = match args.len() {
            2 => {
                check_memory(&ctx, n).expect("room");
                loading::ring(&ctx, 12, n, &Progress::default()).expect("ring")
            }
            _ => {
                let (h, sc) = Header::ring_scenario(12, n).expect("ring");
                let ring = GpuRing::new(&ctx, &sc, h.dt, h.encounter_hill_factor, None);
                (h, ring.expect("ring"))
            }
        };
        cubecl::future::block_on(ctx.client.sync()).expect("sync");
        let s = t.elapsed().as_secs_f64();
        println!("{s:.2} s, hash {:016x}", header.initial_hash);
        drop(ring);
    }
}
