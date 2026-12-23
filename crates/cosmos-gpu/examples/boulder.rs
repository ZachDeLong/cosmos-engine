//! Whole throws of a boulder in the ring patch, measured with the ruler of the
//! CPU trial, and what a step with a boulder costs (docs/BOULDER.md,
//! research/notes/boulder.md). Exploratory.
//!
//! * `judge STATE PLACES key=value ...`: the throw at so many places in the
//!   patch that `boulder patch` of the trial wrote. Keys are those of
//!   `boulder throw`. Also `made=STEPS` of the state,
//!   `mesh=1`, and `more=K` moves than needed.
//! * `time PARTICLES pairs|mesh|off [RADIUS]`: milliseconds a step, with clumps.
#![allow(clippy::print_stdout)]

#[path = "../tests/boulder_cpu/mod.rs"]
mod cpu;

use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::boulder::{Boulder, Moves};
use cosmos_gpu::patch::{Patch, Setup, scatter_start, side};
use std::time::Instant;

const STEPS: u32 = 500;

fn wait(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn number(args: &str, key: &str) -> Option<f64> {
    let of = |a: &str| a.strip_prefix(key)?.strip_prefix('=')?.parse().ok();
    args.split_whitespace().find_map(of)
}

/// One throw, step by step as the game does it.
fn throw(ctx: &GpuContext, file: &str, args: &str) -> Vec<(&'static str, f64)> {
    let mut judge = cpu::Judge::new(file, args);
    let f = |v: &[[f64; 3]]| v.iter().map(|q| q.map(|a| a as f32)).collect::<Vec<_>>();
    let (pos, vel) = judge.particles();
    let hill = number(args, "hill").unwrap_or(0.0);
    let setup = Setup {
        size: judge.side(),
        steps: STEPS,
        restitution: number(args, "eps").unwrap_or(0.5),
        measure: false,
        hill,
        contacts: true,
        push: 10.0,
    };
    let mut p = Patch::new(&ctx.client, setup, &f(&pos), &f(&vel)).expect("a patch");
    if number(args, "mesh") == Some(1.0) {
        p.use_mesh(&ctx.client, Some(Shape::fit(setup.size, pos.len(), hill)));
    }
    // The state was made in this many steps, so the edges have slid as far.
    let made = number(args, "made").expect("made=STEPS of the state");
    p.start_at(made as u64);
    let (at, go, radius) = judge.ball();
    let b = Boulder {
        pos: at,
        vel: go,
        radius,
    };
    p.put_boulder(&ctx.client, &b, 1);
    let more = number(args, "more").unwrap_or(0.0) as u32;
    let stop = number(args, "stop").unwrap_or(f64::INFINITY);
    let steps = (number(args, "orbits").unwrap_or(0.5) * f64::from(STEPS)).round() as u32;
    let mut now = p.boulder(&ctx.client).expect("a boulder");
    for _ in 0..steps {
        let mut moves = Moves::of(1, p.dt(), now.speed());
        moves.each = (moves.each + more).min(Moves::MOST);
        p.divide(moves);
        p.step(&ctx.client);
        now = p.boulder(&ctx.client).expect("a boulder");
        let all = p.bodies(&ctx.client).by_number();
        let three = |v: &[[f32; 4]]| v.iter().map(|q| [q[0], q[1], q[2]]).collect::<Vec<_>>();
        let ball = (now.pos, now.vel, now.radius);
        judge.stepped(
            &three(&all.pos),
            &three(&all.vel),
            ball,
            f64::from(p.shift()),
            p.dt(),
        );
        if judge.path() >= stop {
            break;
        }
    }
    judge.results()
}

fn judge(ctx: &GpuContext, file: &str, places: u32, args: &str) {
    let all: Vec<_> = (1..=places)
        .map(|k| throw(ctx, file, &format!("{args} seed={k}")))
        .collect();
    let mut line = args.to_string();
    for (k, (name, _)) in all[0].iter().enumerate() {
        let each: Vec<f64> = all.iter().map(|r| r[k].1).collect();
        let n = each.len() as f64;
        let mean = each.iter().sum::<f64>() / n;
        let var = each.iter().map(|q| (q - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
        line += &format!(" | {name} {mean:.4}~{:.2}", (var / n).sqrt());
    }
    println!("{line}");
}

/// Median milliseconds a step, over batches.
fn step_ms(ctx: &GpuContext, p: &mut Patch) -> f64 {
    let mut all: Vec<f64> = (0..15)
        .map(|_| {
            wait(ctx);
            let t = Instant::now();
            (0..20).for_each(|_| p.step(&ctx.client));
            wait(ctx);
            t.elapsed().as_secs_f64() * 1e3 / 20.0
        })
        .collect();
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

fn time(ctx: &GpuContext, n: usize, gravity: &str, radius: f64) {
    let hill = if gravity == "off" { 0.0 } else { 0.81 };
    let size = side(n, 0.5);
    let setup = Setup {
        size,
        steps: STEPS,
        restitution: 0.5,
        measure: false,
        hill,
        contacts: true,
        push: 10.0,
    };
    let (pos, vel) = scatter_start(n, size, hill, 1);
    let mut p = Patch::new(&ctx.client, setup, &pos, &vel).expect("a patch");
    if gravity == "mesh" {
        p.use_mesh(&ctx.client, Some(Shape::fit(size, n, hill)));
    }
    for k in 0..1500 {
        p.step(&ctx.client);
        if k % 20 == 0 {
            wait(ctx);
        }
    }
    println!(
        "{n} particles, {gravity}: {:.3} ms a step without a boulder",
        step_ms(ctx, &mut p)
    );
    let kept = p.keep(&ctx.client);
    for speed in [50.0, 100.0, 200.0, 300.0, 400.0] {
        p.go_back(&ctx.client, &kept);
        let b = Boulder {
            pos: [0.0; 3],
            vel: [-0.966 * speed, 0.259 * speed, 0.0],
            radius,
        };
        p.put_boulder(&ctx.client, &b, 1);
        let moves = Moves::of(1, p.dt(), speed);
        p.divide(moves);
        let ms = step_ms(ctx, &mut p);
        let now = p.boulder(&ctx.client).expect("a boulder");
        println!(
            "  speed {speed}: {} moves a step, {ms:.3} ms, {:.0} of the loop left after {:.2} orbits",
            moves.each,
            now.reach(),
            300.0 / f64::from(STEPS)
        );
    }
    // Slow motion: short steps with one move each, a pull in every one.
    p.go_back(&ctx.client, &kept);
    let b = Boulder {
        pos: [0.0; 3],
        vel: [-290.0, 77.0, 0.0],
        radius,
    };
    p.put_boulder(&ctx.client, &b, 1);
    p.divide(Moves {
        shorter: 4,
        each: 1,
    });
    println!("  a quarter of a step: {:.3} ms", step_ms(ctx, &mut p));
    p.go_back(&ctx.client, &kept);
    println!("  without a boulder again: {:.3} ms", step_ms(ctx, &mut p));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ctx = GpuContext::new().expect("a graphics card");
    match args.first().map(String::as_str) {
        Some("judge") => judge(
            &ctx,
            &args[1],
            args[2].parse().expect("places"),
            &args[3..].join(" "),
        ),
        Some("time") => {
            let radius = args.get(3).map_or(20.0, |r| r.parse().expect("a radius"));
            time(&ctx, args[1].parse().expect("particles"), &args[2], radius);
        }
        _ => println!("judge STATE PLACES key=value ... | time PARTICLES pairs|mesh|off [RADIUS]"),
    }
}
