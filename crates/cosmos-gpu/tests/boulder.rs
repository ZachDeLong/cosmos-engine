//! The boulder in the ring patch (docs/BOULDER.md) against the CPU trial, small
//! enough to run every time. Whole throws are in `examples/boulder.rs`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

#[path = "boulder_cpu/mod.rs"]
mod cpu;
#[path = "patch_mesh_cpu/mod.rs"]
mod cpu_mesh;
#[path = "patch_cpu/mod.rs"]
mod cpu_pairs;

use cosmos_core::rng::Rng;
use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::boulder::{Boulder, Moves};
use cosmos_gpu::patch::{Bodies, Patch, Setup, scatter_start, side};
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

const STEPS: u32 = 500;

fn setup(size: f64, hill: f64) -> Setup {
    Setup {
        size,
        steps: STEPS,
        restitution: 0.5,
        measure: false,
        hill,
        contacts: true,
        push: 10.0,
    }
}

/// A patch of `n` particles at depth `tau`, as if `step` steps had passed.
fn patch(ctx: &GpuContext, n: usize, tau: f64, hill: f64, step: u64) -> Patch {
    let size = side(n, tau);
    let (pos, vel) = scatter_start(n, size, hill, 7 + step);
    let mut p = Patch::new(&ctx.client, setup(size, hill), &pos, &vel).unwrap();
    p.start_at(step);
    p
}

fn ball(pos: [f64; 3], vel: [f64; 3], radius: f64) -> Boulder {
    Boulder { pos, vel, radius }
}

fn bits(b: &Bodies) -> Vec<[u32; 4]> {
    let all = b.pos.iter().chain(&b.vel);
    all.map(|v| v.map(f32::to_bits)).collect()
}

fn three(all: &[[f32; 4]]) -> Vec<[f32; 3]> {
    all.iter().map(|v| [v[0], v[1], v[2]]).collect()
}

/// How far it is between the nearest images of two places.
fn apart(a: [f64; 3], b: [f64; 3], size: f64, shift: f64) -> f64 {
    let dx = a[0] - b[0];
    let k = (dx / size).round();
    let dy = a[1] - b[1] + k * shift;
    let dy = dy - size * (dy / size).round();
    (dx - k * size).hypot(dy).hypot(a[2] - b[2])
}

/// Half a patch from the boulder two of its images are equally near. The trial
/// may change from one to the other within a move, so particles that are this
/// near to that are left out.
fn is_tied(q: &[f32], b: &Boulder, size: f64, slid: f64, near: f64) -> bool {
    let dx = f64::from(q[0]) - b.pos[0];
    let k = (dx / size).round();
    let dy = f64::from(q[1]) - b.pos[1] + k * slid;
    let half = |d: f64| (0.5 * size - (d - size * (d / size).round()).abs()) < near;
    half(dx) || half(dy)
}

/// Test 1 of the design: in one move the same particles are hit as in the
/// trial, and everything has the same speed and place afterwards. At many
/// places, also across the edges, at any speed and with gravity.
#[test]
fn one_move_is_that_of_the_trial() {
    let Some(ctx) = context() else { return };
    let mut rng = Rng::new(3);
    let (mut hits, mut across) = (0, 0);
    let mut worst = [0.0f64; 5];
    for case in 0..60 {
        let hill = [0.0, 0.81, 0.6][case % 3];
        let speed = [3.0, 40.0, 300.0, 600.0][case % 4];
        let radius = 4.0 + 16.0 * rng.uniform();
        let mut p = patch(ctx, 3000, 0.5, hill, 37 * case as u64);
        let size = p.setup().size;
        // Every third one near an edge.
        let near = |q: f64| {
            if case % 3 == 0 {
                0.5 - 0.02 * q
            } else {
                q - 0.5
            }
        };
        let at = [0, 1, 2].map(|k| near(rng.uniform()) * [size, size, 2.0][k]);
        let to = [0, 1, 2].map(|k| (rng.uniform() - 0.5) * [1.0, 1.0, 0.3][k]);
        let long = to.iter().map(|q| q * q).sum::<f64>().sqrt();
        let b = ball(at, to.map(|q| q / long * speed), radius);
        p.put_boulder(&ctx.client, &b, case as u32);
        let (before, b) = (p.bodies(&ctx.client), p.boulder(&ctx.client).unwrap());
        let (slid, part) = (f64::from(p.shift()), [1.0, 0.5, 0.25][case % 3]);
        p.move_only(&ctx.client, part);
        let (after, now) = (p.bodies(&ctx.client), p.boulder(&ctx.client).unwrap());
        let (theirs, there, touched, given) = cpu::one_move(
            &three(&before.pos),
            &three(&before.vel),
            size,
            slid,
            (b.pos, b.vel, b.radius),
            [0.5, 10.0, hill],
            part * p.dt(),
        );
        let gave = p.boulder_gave(&ctx.client).unwrap();
        let count = touched.iter().filter(|t| **t).count();
        assert_eq!(gave[3] as usize, count, "case {case}: hits");
        hits += count;
        across += usize::from(at[0].abs() + radius > 0.5 * size);
        // Speeds against that of the fastest thing there.
        let scale = 1.5 * speed + 10.0;
        let goes = 1.0 + 1.2 * (speed + 30.0) * part * p.dt();
        // On an edge the two may choose different images of the same place.
        let shift = f64::from(p.shift());
        for i in 0..before.pos.len() {
            for k in 0..3 {
                let dv = (f64::from(after.vel[i][k]) - theirs.1[i][k]).abs() / scale;
                if !is_tied(&before.pos[i], &b, size, slid, goes) {
                    worst[0] = worst[0].max(dv);
                }
            }
            let [x, y, z, _] = after.pos[i].map(f64::from);
            worst[1] = worst[1].max(apart([x, y, z], theirs.0[i], size, shift));
        }
        for k in 0..3 {
            worst[2] = worst[2].max((now.vel[k] - there.1[k]).abs() / scale);
            worst[3] =
                worst[3].max((f64::from(gave[k]) - given[k]).abs() / (scale * count as f64 + 1.0));
        }
        worst[4] = worst[4].max(apart(now.pos, there.0, size, shift));
    }
    eprintln!(
        "{hits} hits, {across} boulders over an edge; largest difference in a speed {:.1e}, in a place {:.1e}, in the boulder's speed {:.1e} and place {:.1e}, in what it gave {:.1e}",
        worst[0], worst[1], worst[2], worst[4], worst[3]
    );
    assert!(hits > 300 && across > 5);
    assert!(worst[0] < 1e-4 && worst[1] < 1e-3 && worst[2] < 1e-5 && worst[3] < 1e-4);
    assert!(worst[4] < 1e-3);
}

/// A whole step against moves of the trial, particle by particle. The pull
/// between particles comes in the middle, or over the mesh before the middle one
/// of three moves or more. It is worked out by the CPU versions. All particles
/// are too far apart to touch, so contacts change nothing.
#[test]
fn a_whole_step_is_that_of_the_trial() {
    let Some(ctx) = context() else { return };
    let (side, gap, hill) = (40, 4.5, 1.2);
    let size = f64::from(side) * gap;
    let shape = Shape::fit(size, (side * side) as usize, hill);
    let (pairs, mesh) = (None, Some(shape));
    for (mesh, each, pulls_at) in [
        (pairs, 1, 1.0 / 2.0),
        (pairs, 2, 1.0 / 2.0),
        (pairs, 3, 1.0 / 2.0),
        (pairs, 4, 1.0 / 2.0),
        (mesh, 1, 1.0 / 2.0),
        (mesh, 2, 1.0 / 2.0),
        (mesh, 3, 1.0 / 3.0),
        (mesh, 4, 1.0 / 2.0),
        (mesh, 5, 2.0 / 5.0),
    ] {
        let b = ball([20.0, -8.0, 0.5], [55.0, -30.0, 3.0], 6.0);
        let mut rng = Rng::new(u64::from(each));
        let mut some = |most: f64| 2.0 * most * (rng.uniform() - 0.5);
        let (mut pos, mut vel) = (Vec::new(), Vec::new());
        for k in 0..side * side {
            let at = |k: i32| (f64::from(k) + 0.5) * gap - 0.5 * size;
            let q = [
                at(k / side) + some(0.5),
                at(k % side) + some(0.5),
                some(1.0),
            ];
            if apart(q, b.pos, size, 0.0) > b.radius + 1.2 {
                pos.push(q.map(|q| q as f32));
                vel.push([some(3.0), some(3.0), some(1.0)].map(|q| q as f32));
            }
        }
        let setup = Setup {
            steps: 200,
            ..setup(size, hill)
        };
        let mut p = Patch::new(&ctx.client, setup, &pos, &vel).unwrap();
        p.use_mesh(&ctx.client, mesh);
        p.start_at(37);
        p.put_boulder(&ctx.client, &b, 1);
        p.divide(Moves { shorter: 1, each });
        let start = p.bodies(&ctx.client).by_number();
        assert_eq!(three(&start.pos), pos, "some had to make room");

        let first = f64::from(p.shift());
        let slid = |part: f64| first + 1.5 * size * part * p.dt();
        let mut times: Vec<f64> = (0..=each).map(|k| f64::from(k) / f64::from(each)).collect();
        if !times.contains(&pulls_at) {
            times.push(pulls_at);
            times.sort_by(f64::total_cmp);
        }
        let (mut theirs, mut hit) = ((b.pos, b.vel, b.radius), vec![false; pos.len()]);
        for t in times.windows(2) {
            let rule = [0.5, 10.0, hill];
            let (all, there, touched, _) = cpu::one_move(
                &pos,
                &vel,
                size,
                slid(t[0]),
                theirs,
                rule,
                (t[1] - t[0]) * p.dt(),
            );
            let short = |all: Vec<[f64; 3]>| all.iter().map(|q| q.map(|q| q as f32)).collect();
            (pos, vel, theirs) = (short(all.0), short(all.1), there);
            hit.iter_mut().zip(touched).for_each(|(h, t)| *h |= t);
            let shift = slid(t[1]).rem_euclid(size) as f32;
            assert!(cpu_pairs::touching(&pos, size, shift).is_empty());
            if t[1] == pulls_at {
                let pull = match mesh {
                    None => cpu_pairs::pull(&pos, size, shift),
                    Some(s) => cpu_mesh::mesh_pull(&pos, size, shift, 1 << s.log2, s.layers),
                };
                let kick = 12.0 * hill.powi(3) * p.dt();
                for (v, a) in vel.iter_mut().zip(pull) {
                    *v = [0, 1, 2].map(|k| (f64::from(v[k]) + kick * a[k]) as f32);
                }
            }
        }

        p.step(&ctx.client);
        let (now, there) = (
            p.bodies(&ctx.client).by_number(),
            p.boulder(&ctx.client).unwrap(),
        );
        let shift = f64::from(p.shift());
        // The ring slides by, faster than the boulder moves.
        let goes = 1.0 + 1.2 * (b.speed() + 0.75 * size + 30.0) * p.dt();
        // Largest differences in place and speed: of those not hit, and of the
        // others, whose bounce makes them larger.
        let (mut off, mut seen) = ([[0.0f64; 2]; 2], [0; 2]);
        for i in 0..pos.len() {
            if is_tied(&start.pos[i], &b, size, first, goes) {
                continue;
            }
            let of = usize::from(hit[i]);
            seen[of] += 1;
            let [x, y, z, _] = now.pos[i].map(f64::from);
            let far = apart([x, y, z], pos[i].map(f64::from), size, shift);
            off[of][0] = off[of][0].max(far);
            for k in 0..3 {
                let dv = f64::from((now.vel[i][k] - vel[i][k]).abs());
                off[of][1] = off[of][1].max(dv);
            }
        }
        let its = apart(there.pos, theirs.0, size, shift);
        let speed = (0..3)
            .map(|k| (there.vel[k] - theirs.1[k]).abs())
            .fold(0.0, f64::max);
        let what = format!(
            "{each} moves, {mesh:?}: {} not hit off by {:.1e} and {:.1e} in speed, {} hit by {:.1e} and {:.1e}, the boulder by {its:.1e} and {speed:.1e}",
            seen[0], off[0][0], off[0][1], seen[1], off[1][0], off[1][1]
        );
        eprintln!("{what}");
        assert!(seen[0] > pos.len() / 2, "{what}");
        assert!(off[0][0] < 3e-5 && off[0][1] < 5e-4, "{what}");
        assert!(off[1][0] < 1e-4 && off[1][1] < 5e-3, "{what}");
        assert!(its < 1e-4 && speed < 2e-3, "{what}");
    }
}

/// Particles and boulder together: sums of mass times velocity, and height.
fn sums(p: &Patch, ctx: &GpuContext) -> [f64; 4] {
    let all = p.bodies(&ctx.client);
    let b = p.boulder(&ctx.client).unwrap();
    let add = |v: &[[f32; 4]], k: usize| v.iter().map(|q| f64::from(q[k])).sum::<f64>();
    let m = b.mass();
    [
        add(&all.vel, 0) + m * b.vel[0],
        add(&all.vel, 1) + m * b.vel[1],
        add(&all.vel, 2) + m * b.vel[2],
        add(&all.pos, 2) + m * b.pos[2],
    ]
}

/// Test 2: the momentum of all together is that of one particle on its orbit,
/// after 1,000 moves within 10⁻⁵ of the boulder's at the start.
#[test]
fn momentum_is_kept() {
    let Some(ctx) = context() else { return };
    let shape = Shape::fit(side(5000, 0.5), 5000, 0.81);
    let mesh = Some(shape);
    for (hill, mesh, shorter, each) in [
        (0.0, None, 1, 4),
        (0.81, None, 1, 4),
        (0.81, None, 4, 1),
        (0.81, None, 1, 3),
        (0.81, mesh, 4, 1),
        (0.81, mesh, 2, 2),
        (0.81, mesh, 1, 3),
        (0.81, mesh, 1, 4),
    ] {
        let moves = Moves { shorter, each };
        let mut p = patch(ctx, 5000, 0.5, hill, 0);
        p.use_mesh(&ctx.client, mesh);
        let b = ball([5.0, -8.0, 0.0], [-240.0, 60.0, 5.0], 10.0);
        p.put_boulder(&ctx.client, &b, 1);
        p.divide(moves);
        let before = sums(&p, ctx);
        let steps = 1000 / moves.each;
        (0..steps).for_each(|_| p.step(&ctx.client));
        let after = sums(&p, ctx);
        let mass = p.len() as f64 + b.mass();
        let mean = ball(
            [0.0, 0.0, before[3] / mass],
            [before[0] / mass, before[1] / mass, before[2] / mass],
            1.0,
        );
        let free = mean.after(f64::from(steps) * p.stride() * p.dt());
        let off: f64 = (0..3)
            .map(|k| (after[k] / mass - free.vel[k]).powi(2))
            .sum::<f64>()
            .sqrt()
            * mass
            / (b.mass() * b.speed());
        let gave = p.boulder_gave(&ctx.client).unwrap();
        let now = p.boulder(&ctx.client).unwrap();
        eprintln!(
            "Hill ratio {hill}, {mesh:?}, {moves:?}: {} hits, momentum off by {off:.1e} of the throw, loop {:.0} of {:.0}",
            gave[3],
            now.reach(),
            b.reach()
        );
        assert!(off < 1e-5 && gave[3] > 500.0);
        // If nothing were exchanged, that would hold as well. The ring takes a
        // good part of the throw.
        let left = now.reach() / b.reach();
        assert!((0.4..0.75).contains(&left), "{left:.2} of the throw left");
    }
}

/// Test 4: the same throw twice gives the same bits, also in pieces, and also
/// after going back.
#[test]
fn a_throw_repeats_to_the_last_bit() {
    let Some(ctx) = context() else { return };
    let shape = Shape::fit(side(4000, 0.5), 4000, 0.81);
    for mesh in [None, Some(shape)] {
        let throw = |pieces: bool, back: bool| {
            let mut p = patch(ctx, 4000, 0.5, 0.81, 11);
            p.use_mesh(&ctx.client, mesh);
            (0..3).for_each(|_| p.step(&ctx.client));
            let kept = back.then(|| p.keep(&ctx.client));
            let b = ball([0.0, 0.0, 0.0], [200.0, 70.0, 0.0], 9.0);
            let go = |p: &mut Patch| {
                p.put_boulder(&ctx.client, &b, 5);
                for moves in [
                    Moves {
                        shorter: 4,
                        each: 1,
                    },
                    Moves {
                        shorter: 2,
                        each: 2,
                    },
                    Moves {
                        shorter: 1,
                        each: 3,
                    },
                    Moves {
                        shorter: 1,
                        each: 4,
                    },
                ] {
                    p.divide(moves);
                    for _ in 0..8 {
                        if pieces {
                            let many = p.costs().iter().map(|_| 3).collect::<Vec<_>>();
                            p.begin(&ctx.client, &many);
                            // Drawing in the middle changes nothing.
                            p.go_on(&ctx.client);
                            p.shown(&ctx.client, 0.003);
                            p.finish_step(&ctx.client);
                        } else {
                            p.step(&ctx.client);
                        }
                    }
                }
            };
            go(&mut p);
            if let Some(kept) = kept {
                p.go_back(&ctx.client, &kept);
                go(&mut p);
            }
            let b = p.boulder(&ctx.client).unwrap();
            (bits(&p.bodies(&ctx.client)), b, p.now())
        };
        let first = throw(false, false);
        assert_eq!(first.2, 11.0 + 3.0 + 2.0 + 4.0 + 8.0 + 8.0);
        assert!(throw(false, false) == first, "a second time");
        assert!(throw(true, false) == first, "in pieces");
        assert!(throw(false, true) == first, "after going back");
    }
}

/// The particles where the boulder is put go elsewhere, and touch nothing
/// there. The others stay.
#[test]
fn there_is_room_for_the_boulder() {
    let Some(ctx) = context() else { return };
    for (k, tau) in [0.1, 0.5, 1.0, 2.0].into_iter().enumerate() {
        let mut p = patch(ctx, 20_000, tau, 0.0, 400 * k as u64);
        let size = p.setup().size;
        // Let it settle, or random overlaps count.
        (0..100).for_each(|_| p.step(&ctx.client));
        let before = p.bodies(&ctx.client).by_number();
        let touching = p.touching(&ctx.client, f64::from(p.shift())).unwrap().len();
        let b = ball([0.49 * size, 0.2 * size, 0.0], [0.0; 3], 20.0);
        p.put_boulder(&ctx.client, &b, 9);
        let after = p.bodies(&ctx.client).by_number();
        let (at, shift) = (p.boulder(&ctx.client).unwrap().pos, f64::from(p.shift()));
        let far = |q: &[f32; 4]| apart([0, 1, 2].map(|k| f64::from(q[k])), at, size, shift);
        let moved = (0..p.len())
            .filter(|&i| before.pos[i] != after.pos[i])
            .collect::<Vec<_>>();
        let inside = (0..p.len())
            .filter(|&i| far(&before.pos[i]) < 20.999)
            .count();
        assert!(after.pos.iter().all(|q| far(q) > 20.999));
        assert!(moved.len().abs_diff(inside) <= 1 && inside > 20);
        assert!(moved.iter().all(|&i| before.pos[i][2] == after.pos[i][2]));
        assert_eq!(before.vel, after.vel);
        let now = p.touching(&ctx.client, f64::from(p.shift())).unwrap().len();
        eprintln!("depth {tau}: {inside} moved, touching pairs {touching} before and {now} after");
        assert!(now <= touching + moved.len() / 20 + 2);
    }
}

/// In the picture no particle is ever inside the boulder, and at the end of a
/// step all are where the step takes them.
#[test]
fn the_picture_meets_the_boulder_as_the_step_does() {
    let Some(ctx) = context() else { return };
    let mut p = patch(ctx, 6000, 0.3, 0.0, 0);
    (0..60).for_each(|_| p.step(&ctx.client));
    let b = ball([0.0, 0.0, 0.0], [90.0, 20.0, 0.0], 12.0);
    p.put_boulder(&ctx.client, &b, 2);
    let mut met = 0;
    for _ in 0..12 {
        let now = p.boulder(&ctx.client).unwrap();
        let start = p.bodies(&ctx.client);
        let dt = p.dt();
        let mut last = Vec::new();
        for part in [0.0, 0.3, 0.7, 1.0] {
            let shown = p.shown(&ctx.client, part * dt);
            let all = p.read_shown(&ctx.client, &shown);
            let ball = now.after(part * dt);
            for q in &all {
                let d = [0, 1, 2].map(|k| f64::from(q[k]) - ball.pos[k]);
                let far = d.iter().map(|q| q * q).sum::<f64>().sqrt();
                assert!(far > 12.98, "{far} at {part}");
            }
            last = all;
        }
        p.move_only(&ctx.client, 1.0);
        let end = p.bodies(&ctx.client);
        for ((a, s), e) in last.iter().zip(&start.pos).zip(&end.pos) {
            let free = (0..3).all(|k| (a[k] - e[k]).abs() < 2e-3);
            let size = p.setup().size as f32;
            let wrapped = (a[0].abs() > 0.49 * size) || (a[1].abs() > 0.49 * size);
            assert!(free || wrapped, "{a:?} and {e:?} from {s:?}");
        }
        p.start_at(p.steps_done() + 1);
        met = p.boulder_gave(&ctx.client).unwrap()[3] as usize;
    }
    assert!(met > 20, "{met}");
}
