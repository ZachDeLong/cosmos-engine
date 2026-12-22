//! The tests of the first two ring patch steps (docs/RING-PATCH.md, section
//! 6). No window. Results are in research/notes/ring-patch-gpu.md (collisions)
//! and research/notes/ring-patch-gravity.md.
//!
//! ```sh
//! cargo run --release -p cosmos-gpu --example ring_patch -- check 0.5
//! cargo run --release -p cosmos-gpu --example ring_patch -- time 1.5 1000000
//! ```
//!
//! `check TAU [N] [SETTLE] [ORBITS]`: touching pairs against the CPU model,
//! dispersion and viscosity, and a second run compared bit for bit.
//! `time TAU N...`: milliseconds per step, and of each pass.
//! `hash TAU [N] [STEPS]`: a fingerprint of the final state.
//!
//! With gravity:
//! `pull`: every particle's pull against the CPU model, and its limit.
//! `free`: momentum and energy without collisions, on both.
//! `wakes DIR TAU HILL EPS SIZE SEED [PUSH] [mesh] [twice] [shots]`: 20 orbits,
//! written as `ring-patch wakes` does for `ring-patch.py measure`. `mesh` puts
//! gravity on a mesh. `twice` repeats the run and compares bits.
//! `shots` writes the snapshots instead of counting their pairs, which takes
//! many minutes: `ring-patch-mesh.py maps DIR` counts them faster.
//! `overlap TAU HILL EPS SIZE SEED [PUSH]`: how far particles sink into each
//! other, orbit by orbit. `overlap-file FILE...`: the same for the last
//! snapshot of a wake run.
//! `wake-time N...`: milliseconds per step once wakes have formed.

#[path = "../tests/patch_cpu/mod.rs"]
mod cpu;

use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::{Bodies, PASSES, Patch, Setup, Tally, side};
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::time::Instant;

const STEPS: u32 = 500;
/// Steps between samples of the velocities.
const EVERY: u32 = 50;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn setup(size: f64, measure: bool) -> Setup {
    Setup {
        size,
        steps: STEPS,
        restitution: 0.5,
        measure,
        hill: 0.0,
        contacts: true,
        push: 0.0,
    }
}

fn median(v: &mut [f64], at: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * at).round() as usize]
}

/// Test 1. Leaves the patch's state as it was, in another memory order.
fn pairs(ctx: &GpuContext, patch: &mut Patch, size: f64, shifts: &[f64], what: &str) -> usize {
    let mut wrong = 0;
    for &shift in shifts {
        let gpu = patch.touching(&ctx.client, shift).expect("pairs");
        let b = patch.bodies(&ctx.client).by_number();
        let pos: Vec<[f32; 3]> = b.pos.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let cpu = cpu::touching(&pos, size, shift as f32);
        let across = |v: &[[u32; 2]]| {
            v.iter()
                .filter(|p| cpu::gap(&pos, **p, size, shift as f32).1)
                .count()
        };
        let odd: Vec<_> = cpu
            .iter()
            .filter(|p| gpu.binary_search(p).is_err())
            .chain(gpu.iter().filter(|p| cpu.binary_search(p).is_err()))
            .collect();
        println!(
            "pairs {what} shift={shift:.3}: cpu {} gpu {} across the sliding edge {} different {}",
            cpu.len(),
            gpu.len(),
            across(&cpu),
            odd.len()
        );
        for p in &odd {
            let (gap, edge) = cpu::gap(&pos, **p, size, shift as f32);
            println!("  {p:?} gap {gap:.3e} across={edge}");
        }
        wrong += odd.len();
    }
    wrong
}

/// Dispersion tensor (xx, yy, zz, xy) about the mean motion.
fn spread(b: &Bodies) -> [f64; 4] {
    let n = b.vel.len() as f64;
    let mean: [f64; 3] =
        std::array::from_fn(|k| b.vel.iter().map(|v| v[k] as f64).sum::<f64>() / n);
    let mut s = [0.0; 4];
    for v in &b.vel {
        let d: [f64; 3] = std::array::from_fn(|k| v[k] as f64 - mean[k]);
        for (q, a) in s
            .iter_mut()
            .zip([d[0] * d[0], d[1] * d[1], d[2] * d[2], d[0] * d[1]])
        {
            *q += a / (n - 1.0);
        }
    }
    s
}

fn bits(b: &Bodies) -> Vec<[u32; 4]> {
    let all = b.pos.iter().chain(&b.vel);
    all.map(|v| v.map(f32::to_bits)).collect()
}

fn check(ctx: &GpuContext, tau: f64, n: usize, settle: u32, orbits: u32) {
    let c = &ctx.client;
    let size = side(n, tau);
    let (pos, vel) = cpu::start(tau, size, 1);
    assert_eq!(pos.len(), n);
    println!("# tau={tau} n={n} size={size:.4} steps={STEPS} settle={settle} orbits={orbits}");
    let new = || Patch::new(c, setup(size, true), &pos, &vel).expect("patch");

    let shifts = [0.0, 0.31 * size, 0.5 * size, 0.99999 * size];
    let mut wrong = pairs(ctx, &mut new(), size, &shifts, "at the start");

    let clock = Instant::now();
    let mut p = new();
    for _ in 0..settle * STEPS {
        p.step(c);
    }
    p.tally(c);
    let blocks = 10;
    let mut rows = Vec::new();
    for _ in 0..blocks {
        let mut s = [0.0; 4];
        let steps = orbits * STEPS / blocks;
        for k in 1..=steps {
            p.step(c);
            if k % EVERY == 0 {
                for (a, b) in s.iter_mut().zip(spread(&p.bodies(c))) {
                    *a += b * (EVERY as f64 / steps as f64);
                }
            }
        }
        let Tally { flow, hits, .. } = p.tally(c);
        let per = n as f64 * steps as f64;
        let nu = 2.0 / 3.0 * (s[3] + flow / (per * p.dt()));
        let c2 = (s[0] + s[1] + s[2]) / 3.0;
        rows.push([c2, nu, s[0], s[1], s[2], s[3], hits * STEPS as f64 / per]);
    }
    let names = ["c2", "nu", "Wxx", "Wyy", "Wzz", "Wxy", "rate"];
    let mean = |r: &[[f64; 7]], k: usize| r.iter().map(|q| q[k]).sum::<f64>() / r.len() as f64;
    let mut line = String::from("physics");
    for (k, name) in names.iter().enumerate() {
        let m = mean(&rows, k);
        let var = rows.iter().map(|q| (q[k] - m).powi(2)).sum::<f64>();
        let e = (var / (blocks * (blocks - 1)) as f64).sqrt();
        line += &format!(" {name}={m:.4}~{e:.4}");
    }
    let (a, b) = rows.split_at(blocks as usize / 2);
    println!("{line} halves={:.4}/{:.4}", mean(a, 0), mean(b, 0));
    println!("first run took {:.1} s", clock.elapsed().as_secs_f64());

    let first = p.bodies(c);
    let mut again = new();
    for _ in 0..p.steps_done() {
        again.step(c);
    }
    let same = bits(&first) == bits(&again.bodies(c));
    println!(
        "second run after {} steps: same bits {same}",
        p.steps_done()
    );

    let mut shifts = shifts.to_vec();
    shifts.push(p.shift() as f64);
    wrong += pairs(ctx, &mut p, size, &shifts, "settled");
    println!("different pairs in all: {wrong}");
}

fn time(ctx: &GpuContext, tau: f64, n: usize) {
    let c = &ctx.client;
    let size = side(n, tau);
    let (pos, vel) = cpu::start(tau, size, 1);
    let mut p = Patch::new(c, setup(size, false), &pos, &vel).expect("patch");
    for k in 0..5 * STEPS {
        p.step(c);
        if k % 100 == 0 {
            sync(ctx);
        }
    }
    let s = spread(&p.bodies(c));
    sync(ctx);
    let mut wall = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        for _ in 0..100 {
            p.step(c);
        }
        sync(ctx);
        wall.push(t.elapsed().as_secs_f64() * 10.0);
    }
    let (_, device) = c
        .profile(|| (0..100).for_each(|_| p.step(c)), "100 steps")
        .expect("profile");
    let device = cubecl::future::block_on(device.resolve()).expect("device timing");
    let device = device.duration().as_secs_f64() * 10.0;
    let mut passes = vec![Vec::new(); PASSES.len()];
    for _ in 0..60 {
        for (v, t) in passes.iter_mut().zip(p.step_timed(c)) {
            v.push(t);
        }
    }
    let parts: Vec<String> = PASSES
        .iter()
        .zip(&mut passes)
        .map(|(name, v)| format!("{name} {:.3}", median(v, 0.5)))
        .collect();
    println!(
        "time tau={tau} n={n}: {:.3} ms per step (best {:.3}, worst {:.3} of 20 batches of 100), GPU clock {device:.3}, c2={:.3} | {}",
        median(&mut wall, 0.5),
        median(&mut wall, 0.0),
        median(&mut wall, 1.0),
        (s[0] + s[1] + s[2]) / 3.0,
        parts.join(", ")
    );
}

/// A fingerprint of a collisions-only run, to compare two builds.
fn hash(ctx: &GpuContext, tau: f64, n: usize, steps: usize, measure: bool) {
    let size = side(n, tau);
    let (pos, vel) = cpu::start(tau, size, 1);
    let mut p = Patch::new(&ctx.client, setup(size, measure), &pos, &vel).expect("patch");
    for _ in 0..steps {
        p.step(&ctx.client);
    }
    let words = bits(&p.bodies(&ctx.client)).into_iter().flatten();
    let h = words.fold(0xcbf2_9ce4_8422_2325u64, |h, w| {
        (h ^ w as u64).wrapping_mul(0x0100_0000_01b3)
    });
    println!("hash tau={tau} n={n} steps={steps} measure={measure}: {h:016x}");
}

/// The `a10` runs: wakes as in Michikoshi et al. (2015).
const WAKES: Setup = Setup {
    size: 400.7,
    steps: STEPS,
    restitution: 0.5,
    measure: false,
    hill: 0.81,
    contacts: true,
    push: 0.0,
};
const WAKE_TAU: f64 = 0.5;

fn places(b: &Bodies) -> Vec<[f32; 3]> {
    b.pos.iter().map(|p| [p[0], p[1], p[2]]).collect()
}

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|q| q * q).sum::<f64>().sqrt()
}

fn compare_pull(ctx: &GpuContext, p: &mut Patch, size: f64, shift: f64, what: &str) {
    let gpu = p.pull(&ctx.client, shift);
    let pos = places(&p.bodies(&ctx.client));
    let cpu = cpu::pull(&pos, size, shift as f32);
    let limit = cpu::rounding_limit(&pos, size, shift as f32);
    let rows: Vec<[f64; 4]> = (0..pos.len())
        .map(|i| {
            let off = length(std::array::from_fn(|k| gpu[i][k] as f64 - cpu[i][k]));
            let [rounding, ties] = limit[i];
            let tied = f64::from(ties > 0.0);
            [
                off / rounding,
                off / (rounding + ties),
                off / length(cpu[i]),
                tied,
            ]
        })
        .collect();
    let over: Vec<_> = rows.iter().filter(|r| r[0] > 1.0).collect();
    let worst = |k: usize| rows.iter().map(|r| r[k]).fold(0.0, f64::max);
    let untied = rows.iter().filter(|r| r[3] == 0.0).map(|r| r[0]);
    let mut relative: Vec<f64> = rows.iter().map(|r| r[2]).collect();
    println!(
        "pull {what} shift={shift:.3} n={}: worst {:.3} of the rounding limit, {} over it, {} of those with a pair half a patch away; worst without such a pair {:.3}, worst with them allowed for {:.3}; relative error median {:.2e} worst {:.2e}",
        pos.len(),
        worst(0),
        over.len(),
        over.iter().filter(|r| r[3] == 1.0).count(),
        untied.fold(0.0, f64::max),
        worst(1),
        median(&mut relative, 0.5),
        worst(2),
    );
}

fn pull(ctx: &GpuContext) {
    let c = &ctx.client;
    let size = WAKES.size;
    let (pos, vel) = cpu::start_with(WAKE_TAU, size, 1, WAKES.hill);
    let mut p = Patch::new(c, WAKES, &pos, &vel).expect("patch");
    let shifts = [0.0, 0.31 * size, 0.5 * size, 0.99999 * size];
    for s in shifts {
        compare_pull(ctx, &mut p, size, s, "at the start");
    }
    for _ in 0..10 * STEPS {
        p.step(c);
    }
    let own = p.shift() as f64;
    for s in [&shifts[..], &[own]].concat() {
        compare_pull(ctx, &mut p, size, s, "with wakes");
    }
}

/// Largest departure of the mean velocity and height from one particle's
/// orbit, over a run. `rows` holds the time and the mean (u, v, w, z).
fn wander(rows: &[(f64, [f64; 4])]) -> f64 {
    let [u, v, w, z] = rows[0].1;
    let mut worst = 0.0f64;
    for (t, m) in rows {
        let (s, c) = t.sin_cos();
        let exact = [
            u * c + 2.0 * v * s,
            v * c - 0.5 * u * s,
            w * c - z * s,
            z * c + w * s,
        ];
        for k in 0..4 {
            worst = worst.max((m[k] - exact[k]).abs());
        }
    }
    worst
}

fn mean4(pos: &[[f64; 3]], vel: &[[f64; 3]]) -> [f64; 4] {
    let n = pos.len() as f64;
    let m = |f: &dyn Fn(usize) -> f64| (0..pos.len()).map(f).sum::<f64>() / n;
    [
        m(&|i| vel[i][0]),
        m(&|i| vel[i][1]),
        m(&|i| vel[i][2]),
        m(&|i| pos[i][2]),
    ]
}

/// Energy of a group far from the edges, per particle mass.
fn energy(pos: &[[f64; 3]], vel: &[[f64; 3]], hill: f64) -> f64 {
    let mut e = 0.0;
    for (i, (p, v)) in pos.iter().zip(vel).enumerate() {
        let along = v[1] - 1.5 * p[0];
        e += 0.5 * (v[0] * v[0] + along * along + v[2] * v[2] + p[2] * p[2]) - 1.5 * p[0] * p[0];
        for q in &pos[..i] {
            let r = length(std::array::from_fn(|k| p[k] - q[k]));
            let depth = if r < 2.0 {
                0.5 + (4.0 - r * r) / 16.0
            } else {
                1.0 / r
            };
            e -= 12.0 * hill.powi(3) * depth;
        }
    }
    e
}

fn free(ctx: &GpuContext) {
    let c = &ctx.client;
    let wide = |b: &[[f32; 4]]| -> Vec<[f64; 3]> {
        b.iter()
            .map(|p| std::array::from_fn(|k| p[k] as f64))
            .collect()
    };
    let no_contacts = |size: f64| Setup {
        size,
        contacts: false,
        ..WAKES
    };
    println!("# the CPU model in f{}", cpu::REAL);

    let size = side(5000, WAKE_TAU);
    let (pos, mut vel) = cpu::start_with(WAKE_TAU, size, 1, WAKES.hill);
    // A mean motion to keep, besides the chance one.
    vel.iter_mut().for_each(|v| v[0] += 1.0);
    let steps = 10 * STEPS as usize;
    let mut p = Patch::new(c, no_contacts(size), &pos, &vel).expect("patch");
    let mut gpu = Vec::new();
    for k in 0..=steps {
        if k > 0 {
            p.step(c);
        }
        if k % 10 == 0 {
            let b = p.bodies(c);
            gpu.push((k as f64 * p.dt(), mean4(&wide(&b.pos), &wide(&b.vel))));
        }
    }
    let mut cpu = Vec::new();
    cpu::free(
        &pos,
        &vel,
        size,
        WAKES.hill,
        STEPS as usize,
        steps,
        |k, x, v| {
            if k % 10 == 0 {
                cpu.push((k as f64 * p.dt(), mean4(x, v)));
            }
        },
    );
    println!(
        "momentum, 5,000 particles, 10 orbits: departure gpu {:.3e} cpu {:.3e}",
        wander(&gpu),
        wander(&cpu)
    );

    // A loose ball: 300 particles within 6 radii, below the speed of escape.
    let size = 2000.0;
    let (spots, speeds) = cpu::start(1.5, 200.0, 9);
    let pos: Vec<[f32; 3]> = spots
        .iter()
        .map(|p| [p[0] * 0.06, p[1] * 0.06, p[2] * 3.0])
        .filter(|p| length(p.map(f64::from)) < 6.0)
        .take(300)
        .collect();
    assert_eq!(pos.len(), 300);
    let vel: Vec<[f32; 3]> = speeds[..300]
        .iter()
        .map(|v| [v[0] * 2.3, v[1] * 4.6, v[2] * 2.3])
        .collect();
    let steps = 2 * STEPS as usize;
    let mut p = Patch::new(c, no_contacts(size), &pos, &vel).expect("patch");
    let mut far = 0.0f64;
    let mut gpu = vec![];
    for k in 0..=steps {
        if k > 0 {
            p.step(c);
        }
        let b = p.bodies(c);
        let x = wide(&b.pos);
        far = x.iter().fold(far, |m, q| m.max(q[0].abs()).max(q[1].abs()));
        gpu.push(energy(&x, &wide(&b.vel), WAKES.hill));
    }
    let mut cpu = vec![];
    cpu::free(
        &pos,
        &vel,
        size,
        WAKES.hill,
        STEPS as usize,
        steps,
        |_, x, v| cpu.push(energy(x, v, WAKES.hill)),
    );
    let worst = |e: &[f64]| e.iter().fold(0.0f64, |m, q| m.max((q - e[0]).abs()));
    println!(
        "energy, ball of 300, 2 orbits: start {:.1}, largest change gpu {:.3} cpu {:.3}, farthest particle {far:.0} of {:.0}",
        gpu[0],
        worst(&gpu),
        worst(&cpu),
        size / 2.0
    );
}

/// The run `ring-patch wakes DIR ... settle=5 orbits=15` on the GPU.
#[allow(clippy::too_many_arguments)]
fn wakes(
    ctx: &GpuContext,
    dir: &str,
    tau: f64,
    hill: f64,
    eps: f64,
    size: f64,
    seed: u64,
    push: f64,
    [mesh, twice, raw]: [bool; 3],
) {
    const SETTLE: u32 = 5 * STEPS;
    const MEASURED: u32 = 15 * STEPS;
    const BLOCKS: usize = 20;
    const SAMPLE: u32 = 10;
    let c = &ctx.client;
    let clock = Instant::now();
    let (pos, vel) = cpu::start_with(tau, size, seed, hill);
    let n = pos.len();
    let setup = Setup {
        size,
        steps: STEPS,
        restitution: eps,
        measure: true,
        hill,
        contacts: true,
        push,
    };
    let new = || {
        let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
        p.use_mesh(c, mesh.then(|| Shape::fit(size, n, hill)));
        p
    };
    let mut p = new();
    let mut shots = Vec::new();
    // Per block: c2, Wxx, Wyy, Wzz, Wxy, samples, then flow.
    let mut sums = [[0.0f64; 7]; BLOCKS];
    let (mut hits, mut deepest) = (0.0, 0.0f64);
    for step in 1..=SETTLE + MEASURED {
        p.step(c);
        if step == SETTLE {
            p.tally(c);
        }
        if step >= SETTLE && step % (STEPS / 10) == 0 {
            shots.push((places(&p.bodies(c)), p.shift()));
        }
        if step <= SETTLE {
            continue;
        }
        let done = step - SETTLE;
        let b = (done - 1) as usize * BLOCKS / MEASURED as usize;
        if step % SAMPLE == 0 {
            let s = spread(&p.bodies(c));
            sums[b][0] += (s[0] + s[1] + s[2]) / 3.0;
            for k in 0..4 {
                sums[b][k + 1] += s[k];
            }
            sums[b][5] += 1.0;
        }
        if done.is_multiple_of(MEASURED / BLOCKS as u32) {
            let t = p.tally(c);
            sums[b][6] = t.flow;
            hits += t.hits;
            deepest = deepest.max(t.deepest);
        }
    }
    let ran = clock.elapsed().as_secs_f64();
    if twice {
        let mut again = new();
        for _ in 0..p.steps_done() {
            again.step(c);
        }
        let same = bits(&p.bodies(c)) == bits(&again.bodies(c));
        println!(
            "second run after {} steps: same bits {same}",
            p.steps_done()
        );
    }
    // Whoever shares the GPU can have it now.
    println!("# the rest runs on the CPU");

    let rows: Vec<[f64; 6]> = sums
        .iter()
        .map(|b| {
            let m: [f64; 5] = std::array::from_fn(|k| b[k] / b[5]);
            let time = MEASURED as f64 / BLOCKS as f64 * p.dt();
            let nu = 2.0 / 3.0 * (m[4] + b[6] / (n as f64 * time));
            [m[0], m[1], m[2], m[3], m[4], nu]
        })
        .collect();
    let lam = 48.0 * PI * hill.powi(3) * tau;
    let m = 2 * (12.8 * size / lam).round() as usize;
    let mut line = format!(
        "contact=Together tau={tau} size={size} n={n} steps={STEPS} eps={eps} seed={seed} real=32 hill={hill} push={push} gravity={}",
        if mesh { "mesh" } else { "direct" }
    );
    for (k, name) in ["c2", "Wxx", "Wyy", "Wzz", "Wxy", "nu"].iter().enumerate() {
        let mean = rows.iter().map(|q| q[k]).sum::<f64>() / BLOCKS as f64;
        let var = rows.iter().map(|q| (q[k] - mean).powi(2)).sum::<f64>();
        let e = (var / (BLOCKS * (BLOCKS - 1)) as f64).sqrt();
        write!(line, " {name}={mean:.4}~{e:.4}").unwrap();
    }
    let half = |r: &[[f64; 6]]| r.iter().map(|q| q[0]).sum::<f64>() / r.len() as f64;
    write!(
        line,
        " halves={:.3}/{:.3} rate={:.2} deepest={deepest:.3} seconds={ran:.1} bins={m} shots={}",
        half(&rows[..BLOCKS / 2]),
        half(&rows[BLOCKS / 2..]),
        hits * STEPS as f64 / (n as f64 * MEASURED as f64),
        shots.len()
    )
    .unwrap();
    println!("{line}");
    std::fs::create_dir_all(dir).expect("output directory");
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(format!("{dir}/{name}"), bytes).expect("write output");
    };
    write("run.txt", format!("{line}\n").as_bytes());
    if raw {
        // Per snapshot: the offset of the edge, then x and y of every particle.
        let numbers = shots.iter().flat_map(|(pos, shift)| {
            let places = pos.iter().flat_map(|q| [q[0], q[1]]);
            std::iter::once(*shift).chain(places)
        });
        let bytes: Vec<u8> = numbers.flat_map(f32::to_le_bytes).collect();
        return write("shots.bin", &bytes);
    }
    let maps: Vec<u8> = shots
        .iter()
        .flat_map(|(pos, shift)| cpu::separations(pos, size, *shift, m))
        .flat_map(u32::to_le_bytes)
        .collect();
    write("maps.bin", &maps);
    let mut text = format!("# {line}\n");
    for q in &shots[shots.len() - 1].0 {
        writeln!(text, "{:.3} {:.3} {:.3}", q[0], q[1], q[2]).unwrap();
    }
    write("positions.txt", text.as_bytes());
}

/// The touching pairs of one snapshot.
#[derive(Default)]
struct Sunk {
    pairs: usize,
    /// Pairs that overlap by more than 0.2 radii.
    over: usize,
    /// All overlaps added up, and the deepest one.
    sum: f64,
    deepest: f64,
}

impl Sunk {
    fn add(&mut self, pos: &[[f32; 3]], size: f64, shift: f32) {
        for pair in cpu::touching(pos, size, shift) {
            let d = -cpu::gap(pos, pair, size, shift).0;
            self.pairs += 1;
            self.over += usize::from(d > 0.2);
            self.sum += d;
            self.deepest = self.deepest.max(d);
        }
    }

    fn share(&self) -> f64 {
        100.0 * self.over as f64 / self.pairs as f64
    }
}

/// How far particles sink into each other, orbit by orbit from the start: the
/// deepest overlap in any step, and the share of touching pairs over 0.2 radii
/// in ten snapshots an orbit. The last line covers orbits 6 to 20, with the
/// overlap per particle that `ring-patch.rs` prints as `overlap`.
fn overlap(ctx: &GpuContext, [tau, hill, eps, size, seed]: [f64; 5], push: f64) {
    let c = &ctx.client;
    let (pos, vel) = cpu::start_with(tau, size, seed as u64, hill);
    let setup = Setup {
        size,
        hill,
        push,
        restitution: eps,
        measure: true,
        ..WAKES
    };
    let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
    println!("overlap tau={tau} hill={hill} eps={eps} size={size} seed={seed} push={push}");
    let (mut late, mut deepest) = (Sunk::default(), 0.0f64);
    for orbit in 1..=20 {
        let mut now = Sunk::default();
        for _ in 0..10 {
            (0..STEPS / 10).for_each(|_| p.step(c));
            let pos = places(&p.bodies(c));
            now.add(&pos, size, p.shift());
            if orbit > 5 {
                late.add(&pos, size, p.shift());
            }
        }
        let deep = p.tally(c).deepest;
        if orbit > 5 {
            deepest = deepest.max(deep);
        }
        println!(
            "  orbit {orbit}: deepest {deep:.3}, over 0.2: {:.3}% of {} pairs a snapshot",
            now.share(),
            now.pairs / 10
        );
    }
    println!(
        "  orbits 6 to 20: deepest {deepest:.3}, over 0.2: {:.3}%, overlap per particle {:.4}",
        late.share(),
        late.sum / (150 * pos.len()) as f64
    );
}

/// The same for the last snapshot of a wake run, here or on the CPU, from its
/// `positions.txt` after 20 orbits.
fn overlap_file(path: &str) {
    let text = std::fs::read_to_string(path).expect("positions.txt");
    let head = text.lines().next().expect("header");
    let size: f64 = head
        .split_whitespace()
        .find_map(|w| w.strip_prefix("size="))
        .and_then(|w| w.parse().ok())
        .expect("size");
    let pos: Vec<[f32; 3]> = text
        .lines()
        .skip(1)
        .map(|l| {
            let mut q = l.split_whitespace().map(|w| w.parse().expect("number"));
            std::array::from_fn(|_| q.next().expect("three numbers"))
        })
        .collect();
    let shift = (1.5 * size * 20.0 * std::f64::consts::TAU).rem_euclid(size);
    let mut last = Sunk::default();
    last.add(&pos, size, shift as f32);
    println!(
        "{path}: deepest {:.3}, over 0.2: {} of {} pairs, {:.3}%",
        last.deepest,
        last.over,
        last.pairs,
        last.share()
    );
}

fn wake_time(ctx: &GpuContext, n: usize) {
    let c = &ctx.client;
    let size = side(n, WAKE_TAU);
    let (pos, vel) = cpu::start_with(WAKE_TAU, size, 1, WAKES.hill);
    let full = Setup { size, ..WAKES };
    let bounce = Setup { hill: 0.0, ..full };
    let batch = |what: &str, p: &mut Patch, steps: usize, wall: &mut Vec<f64>| {
        let t = Instant::now();
        (0..steps).for_each(|_| p.step(c));
        sync(ctx);
        wall.push(t.elapsed().as_secs_f64() * 1e3 / steps as f64);
        if wall.len() == 20 {
            let [mid, best, worst] = [0.5, 0.0, 1.0].map(|q| median(wall, q));
            println!(
                "wake-time n={n} {what}: {mid:.3} ms per step (best {best:.3}, worst {worst:.3} of 20 batches of {steps})"
            );
        }
    };
    let settle = |setup: Setup| {
        let mut p = Patch::new(c, setup, &pos, &vel).expect("patch");
        for k in 0..5 * STEPS {
            p.step(c);
            if k % 50 == 0 {
                sync(ctx);
            }
        }
        sync(ctx);
        p
    };
    let mut wakes = settle(full);
    let mut wall = Vec::new();
    (0..20).for_each(|_| batch("whole step, wakes", &mut wakes, 50, &mut wall));
    // Collisions alone, for 0.1 orbit from the same positions every time, so
    // the wakes have no time to spread.
    for (what, from) in [
        ("collisions alone, wakes", wakes),
        ("collisions alone, even patch", settle(bounce)),
    ] {
        let b = from.bodies(c).by_number();
        let cut = |v: &[[f32; 4]]| v.iter().map(|q| [q[0], q[1], q[2]]).collect::<Vec<_>>();
        let (pos, vel) = (cut(&b.pos), cut(&b.vel));
        let mut wall = Vec::new();
        for _ in 0..20 {
            let mut p = Patch::new(c, bounce, &pos, &vel).expect("patch");
            p.step(c);
            sync(ctx);
            batch(what, &mut p, 50, &mut wall);
        }
        let mut p = Patch::new(c, bounce, &pos, &vel).expect("patch");
        let times: Vec<_> = (0..50).map(|_| p.step_timed(c)).collect();
        let parts: Vec<String> = (2..PASSES.len())
            .map(|k| {
                let mut v: Vec<f64> = times.iter().map(|t| t[k]).collect();
                format!("{} {:.4}", PASSES[k], median(&mut v, 0.5))
            })
            .collect();
        println!("wake-time n={n} {what}, passes: {}", parts.join(", "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |k: usize| args.get(k).and_then(|a| a.parse::<f64>().ok());
    let what = args.first().map_or("", String::as_str);
    let ctx = GpuContext::new().expect("GPU");
    println!("# {}", ctx.adapter_summary());
    match what {
        "pull" => return pull(&ctx),
        "free" => return free(&ctx),
        "wake-time" => {
            return (1..args.len())
                .filter_map(number)
                .for_each(|n| wake_time(&ctx, n as usize));
        }
        "overlap" => {
            let of = std::array::from_fn(|k| number(k + 1).expect("TAU HILL EPS SIZE SEED"));
            return overlap(&ctx, of, number(6).unwrap_or(0.0));
        }
        "overlap-file" => return args[1..].iter().for_each(|f| overlap_file(f)),
        "wakes" => {
            let [tau, hill, eps, size, seed] =
                std::array::from_fn(|k| number(k + 2).expect("DIR TAU HILL EPS SIZE SEED"));
            let push = number(7).unwrap_or(0.0);
            let words = ["mesh", "twice", "shots"].map(|w| args.iter().any(|a| a == w));
            return wakes(
                &ctx,
                &args[1],
                tau,
                hill,
                eps,
                size,
                seed as u64,
                push,
                words,
            );
        }
        _ => {}
    }
    let Some(tau) = number(1) else {
        eprintln!("see the top of examples/ring_patch.rs");
        std::process::exit(2);
    };
    let whole = |k: usize, or: f64| number(k).unwrap_or(or);
    match what {
        "check" => check(
            &ctx,
            tau,
            whole(2, 1e5) as usize,
            whole(3, 50.0) as u32,
            whole(4, 50.0) as u32,
        ),
        "hash" => {
            for measure in [false, true] {
                hash(
                    &ctx,
                    tau,
                    whole(2, 1e5) as usize,
                    whole(3, 5e3) as usize,
                    measure,
                );
            }
        }
        "time" => {
            for k in 2..args.len() {
                time(&ctx, tau, whole(k, 1e6) as usize);
            }
        }
        _ => eprintln!("unknown command {what}"),
    }
}
