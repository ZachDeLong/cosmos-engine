//! Heights and speeds by size in a ring patch of pieces from small to large, to
//! compare with REBOUND (research/notes/ring-sizes.md and `ring-sizes.py` there,
//! which measures the same). No window.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example ring_sizes -- \
//!     run OUT.csv RATIO TAU N SEED STEPS SETTLE ORBITS HILL PUSH [mesh]
//! cargo run --release -p cosmos-gpu --example ring_sizes -- time RATIO TAU HILL ORBITS N...
//! ```
//!
//! `run` writes a line for each of 20 moments an orbit: height, then speed, then
//! its three parts, root mean square, for each of four kinds from small to large.
//! A ratio of 1 is equal pieces. `time` prints milliseconds a step after so many
//! orbits, of whole steps and of each pass, and what the deepest overlap is.

use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::Progress;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::{Bodies, PASSES, Patch, Setup, scatter_sized, side};
use cosmos_gpu::sizes::Sizes;
use std::fmt::Write as _;
use std::time::Instant;

const KINDS: usize = 4;

/// Mean square of height and of the three speeds about the mean motion of all,
/// for each quarter of the range of sizes, in the logarithm.
fn by_size(b: &Bodies, sizes: Option<Sizes>) -> [[f64; 4]; KINDS] {
    let n = b.vel.len() as f64;
    let mean: [f64; 3] =
        std::array::from_fn(|k| b.vel.iter().map(|v| f64::from(v[k])).sum::<f64>() / n);
    let mut sums = [[0.0; 4]; KINDS];
    let mut count = [0.0; KINDS];
    for (p, v) in b.pos.iter().zip(&b.vel) {
        let kind = sizes.map_or(0, |s| {
            let share = (s.radius(p[3] as u32) / s.least()).ln() / s.ratio().ln();
            ((share * KINDS as f64) as usize).min(KINDS - 1)
        });
        count[kind] += 1.0;
        sums[kind][0] += f64::from(p[2]).powi(2);
        for k in 0..3 {
            sums[kind][k + 1] += (f64::from(v[k]) - mean[k]).powi(2);
        }
    }
    for (s, c) in sums.iter_mut().zip(count) {
        s.iter_mut().for_each(|q| *q /= c);
    }
    sums
}

fn patch(ctx: &GpuContext, n: usize, tau: f64, sizes: Option<Sizes>, s: Setup, seed: u64) -> Patch {
    let start = scatter_sized(n, side(n, tau), s.hill, sizes, seed, &Progress::default());
    let (pos, vel) = start.unwrap_or_else(|e| panic!("{e}"));
    Patch::with_sizes(&ctx.client, s, sizes, &pos, &vel).expect("a patch")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let f = |k: usize| args[k].parse::<f64>().expect("a number");
    let ctx = GpuContext::new().expect("a card");
    let c = &ctx.client;
    let wait = || cubecl::future::block_on(c.sync()).expect("sync");
    let sizes = |ratio: f64| (ratio > 1.0).then(|| Sizes::new(ratio));
    let setup = |n: usize, tau: f64, steps: u32, hill: f64, push: f64| Setup {
        size: side(n, tau),
        steps,
        restitution: 0.5,
        measure: false,
        hill,
        contacts: true,
        push,
    };
    match args[0].as_str() {
        "run" => {
            let (ratio, tau, n, seed) = (f(2), f(3), f(4) as usize, f(5) as u64);
            let (steps, settle, orbits) = (f(6) as u32, f(7) as u32, f(8) as u32);
            let sizes = sizes(ratio);
            let s = setup(n, tau, steps, f(9), f(10));
            let mut p = patch(&ctx, n, tau, sizes, s, seed);
            if args.get(11).is_some_and(|a| a == "mesh") {
                let heavier = sizes.map_or(1.0, |s| s.mass().cbrt());
                p.use_mesh(c, Some(Shape::fit(s.size, n, 0.9 * heavier)));
            }
            let begun = Instant::now();
            for k in 0..settle * steps {
                p.step(c);
                if k % 50 == 0 {
                    wait();
                }
            }
            let mut text = String::new();
            for _ in 0..orbits * 20 {
                (0..steps / 20).for_each(|_| p.step(c));
                let rows = by_size(&p.bodies(c), sizes);
                let line: Vec<String> = (rows.iter())
                    .map(|r| {
                        let speed = ((r[1] + r[2] + r[3]) / 3.0).sqrt();
                        let parts = [r[0].sqrt(), speed, r[1].sqrt(), r[2].sqrt(), r[3].sqrt()];
                        parts.map(|q| format!("{q:.6}")).join(",")
                    })
                    .collect();
                writeln!(text, "{}", line.join(",")).unwrap();
            }
            std::fs::write(&args[1], text).expect("write");
            println!(
                "{}: {:.0} s",
                args[2..].join(" "),
                begun.elapsed().as_secs_f64()
            );
        }
        "time" => {
            let (ratio, tau, hill, orbits) = (f(1), f(2), f(3), f(4));
            for n in &args[5..] {
                let n: usize = n.parse().expect("a number of pieces");
                let sizes = sizes(ratio);
                let s = Setup {
                    measure: true,
                    ..setup(n, tau, 500, hill, 10.0)
                };
                let mut p = patch(&ctx, n, tau, sizes, s, 11);
                if hill > 0.0 && n > 60_000 {
                    let heavier = sizes.map_or(1.0, |s| s.mass().cbrt());
                    p.use_mesh(c, Some(Shape::fit(s.size, n, 0.9 * heavier)));
                }
                for k in 0..(orbits * 500.0) as u32 {
                    p.step(c);
                    if k % 20 == 0 {
                        wait();
                    }
                }
                p.tally(c);
                p.step(c);
                let deep = p.tally(c);
                // Without the measuring, as in the window.
                let b = p.bodies(c).by_number();
                let three = |v: &Vec<[f32; 4]>| -> Vec<[f32; 3]> {
                    v.iter().map(|q| [q[0], q[1], q[2]]).collect()
                };
                let highest = b.pos.iter().map(|q| q[2].abs()).fold(0.0, f32::max);
                let plain = Setup {
                    measure: false,
                    ..s
                };
                let mesh = p.mesh().map(|m| m.shape());
                let steps = p.steps_done();
                let mut p =
                    Patch::with_sizes(c, plain, sizes, &three(&b.pos), &three(&b.vel)).unwrap();
                p.use_mesh(c, mesh);
                p.start_at(steps);
                let mut all = Vec::new();
                for k in 0..260 {
                    wait();
                    let t = Instant::now();
                    p.step(c);
                    wait();
                    if k >= 60 {
                        all.push(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
                all.sort_by(f64::total_cmp);
                let mut passes = vec![Vec::new(); PASSES.len()];
                for _ in 0..40 {
                    for (v, t) in passes.iter_mut().zip(p.step_timed(c)) {
                        v.push(t);
                    }
                }
                let parts: Vec<String> = (PASSES.iter().zip(&mut passes))
                    .map(|(name, v)| {
                        v.sort_by(f64::total_cmp);
                        format!("{name} {:.3}", v[v.len() / 2])
                    })
                    .collect();
                println!(
                    "1 to {ratio}, depth {tau}, Hill {hill}, {n} pieces, {orbits} orbits, {:?}: \
                     {:.2} ms a step, 95th {:.2} | {} | contacts {:.2} a piece, deepest {:.2} of \
                     the smaller, highest {highest:.1}",
                    p.gravity(),
                    all[all.len() / 2],
                    all[all.len() * 95 / 100],
                    parts.join(", "),
                    deep.hits / n as f64,
                    deep.deepest,
                );
            }
        }
        other => panic!("{other}?"),
    }
}
