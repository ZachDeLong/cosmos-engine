//! Whole throws of a boulder in the ring patch, measured with the ruler of the
//! CPU trial, and what a step with a boulder costs (docs/BOULDER.md,
//! research/notes/boulder.md). Exploratory.
//!
//! * `judge STATE PLACES key=value ...`: the throw at so many places in the
//!   patch that `boulder patch` of the trial wrote. Keys are those of
//!   `boulder throw`. Also `made=STEPS` of the state,
//!   `mesh=1`, and `more=K` moves than needed.
//! * `time PARTICLES pairs|mesh|off [RADIUS]`: milliseconds a step, with clumps.
//! * `cloud STATE FILE key=value ...`: a throw as in `judge`, and then where all
//!   particles are, the highest first, as `ring-patch-mesh.rs` reads it.
//! * `above FILE`: how far the mesh and the sum over all pairs are from the exact
//!   pull of the endless patch on them, by height. Needs FILE.exact64, which
//!   `ring-patch-mesh force FILE sample=N` writes for the first N.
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

/// One throw, step by step as the game does it: what the trial measures, and
/// the patch at the end.
fn throw(ctx: &GpuContext, file: &str, args: &str) -> (Vec<(&'static str, f64)>, Patch) {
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
    (judge.results(), p)
}

/// Positions after a throw, the highest first.
fn cloud(ctx: &GpuContext, state: &str, file: &str, args: &str) {
    let (_, p) = throw(ctx, state, args);
    let mut all = p.bodies(&ctx.client).pos;
    all.sort_by(|a, b| b[2].abs().total_cmp(&a[2].abs()));
    let mut text = format!("# {args}\n{} {}\n", p.setup().size, p.shift());
    for q in all {
        text += &format!("{} {} {}\n", q[0], q[1], q[2]);
    }
    std::fs::write(file, text).expect("write");
}

/// The mesh and the sum over all pairs against the exact pull, by height.
fn above(ctx: &GpuContext, file: &str) {
    let read = |name: &str| -> Vec<Vec<f64>> {
        let text = std::fs::read_to_string(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let rows = text.lines().filter(|l| !l.starts_with('#'));
        rows.map(|l| l.split(' ').map(|q| q.parse().expect("a number")).collect())
            .collect()
    };
    let state = read(file);
    let (size, shift) = (state[0][0], state[0][1]);
    let pos: Vec<[f32; 3]> = state[1..]
        .iter()
        .map(|r| [r[0] as f32, r[1] as f32, r[2] as f32])
        .collect();
    let exact = read(&format!("{file}.exact64"));
    let n = pos.len();
    let setup = Setup {
        size,
        steps: STEPS,
        restitution: 0.5,
        measure: false,
        hill: 0.81,
        contacts: true,
        push: 10.0,
    };
    let still = vec![[0.0; 3]; n];
    let pull = |mesh: Option<Shape>| {
        let mut p = Patch::new(&ctx.client, setup, &pos, &still).expect("a patch");
        p.use_mesh(&ctx.client, mesh);
        let got = p.pull(&ctx.client, shift);
        let mut by_number = vec![[0.0f64; 3]; n];
        for (q, f) in p.bodies(&ctx.client).pos.iter().zip(&got) {
            by_number[q[3] as usize] = f.map(f64::from);
        }
        by_number
    };
    let shape = Shape::fit(size, n, 0.81);
    let (mesh, pairs) = (pull(Some(shape)), pull(None));
    let ends = [0.0, 10.0, 20.0, 40.0, 80.0, 160.0, f64::INFINITY];
    println!(
        "{n} particles, {shape:?}, the exact pull on the {} highest",
        exact.len()
    );
    println!(
        "mean pull towards the plane, and root mean square difference from the exact one in the plane and across it, in G m / radius^2"
    );
    for w in ends.windows(2) {
        let within = |i: &usize| (w[0]..w[1]).contains(&f64::from(pos[*i][2]).abs());
        let some: Vec<usize> = (0..exact.len()).filter(within).collect();
        if some.is_empty() {
            continue;
        }
        let count = some.len() as f64;
        let down = |f: &dyn Fn(usize) -> f64| {
            let each = some.iter().map(|&i| -f(i) * f64::from(pos[i][2]).signum());
            each.sum::<f64>() / count
        };
        let off = |f: &[[f64; 3]], ks: std::ops::Range<usize>| {
            let sq = |i: usize| {
                ks.clone()
                    .map(|k| (f[i][k] - exact[i][k]).powi(2))
                    .sum::<f64>()
            };
            (some.iter().map(|&i| sq(i)).sum::<f64>() / count).sqrt()
        };
        let height = some
            .iter()
            .map(|&i| f64::from(pos[i][2]).abs())
            .sum::<f64>()
            / count;
        println!(
            "height {:.0} to {:.0}: {} particles at {height:.0} | exact {:.4} | mesh {:.4}, off {:.4} {:.4} | all pairs {:.4}, off {:.4} {:.4} | the planet's {:.2}",
            w[0],
            w[1],
            some.len(),
            down(&|i| exact[i][2]),
            down(&|i| mesh[i][2]),
            off(&mesh, 0..2),
            off(&mesh, 2..3),
            down(&|i| pairs[i][2]),
            off(&pairs, 0..2),
            off(&pairs, 2..3),
            height / (12.0 * 0.81f64.powi(3)),
        );
    }
}

fn judge(ctx: &GpuContext, file: &str, places: u32, args: &str) {
    let all: Vec<_> = (1..=places)
        .map(|k| throw(ctx, file, &format!("{args} seed={k}")).0)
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
        Some("cloud") => cloud(&ctx, &args[1], &args[2], &args[3..].join(" ")),
        Some("above") => above(&ctx, &args[1]),
        _ => println!("judge STATE PLACES key=value ... | time PARTICLES pairs|mesh|off [RADIUS]"),
    }
}
