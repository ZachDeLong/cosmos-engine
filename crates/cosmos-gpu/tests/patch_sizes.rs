//! The ring patch with pieces of many sizes (`cosmos_gpu::sizes`) against a plain
//! sum over all pairs on the processor. How it compares with REBOUND is in
//! research/notes/ring-sizes.md.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::Progress;
use cosmos_gpu::mesh::Shape;
use cosmos_gpu::patch::boulder::Boulder;
use cosmos_gpu::patch::{Bodies, Patch, Setup, scatter_sized, side};
use cosmos_gpu::sizes::Sizes;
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
        measure: true,
        hill,
        contacts: true,
        push: 10.0,
    }
}

type Start = (Vec<[f32; 3]>, Vec<[f32; 3]>);

/// Pieces that overlap here and there: pressed together from a free start.
fn start(n: usize, size: f64, sizes: Sizes, seed: u64) -> Start {
    let all = scatter_sized(n, size, 0.0, Some(sizes), seed, &Progress::default());
    let (mut pos, vel) = all.unwrap_or_else(|e| panic!("{e}"));
    pos.iter_mut().for_each(|p| p[2] *= 0.6);
    (pos, vel)
}

/// From b to a, by the nearest image, with the next patch outward `shift` back.
fn between(a: [f64; 3], b: [f64; 3], size: f64, shift: f64) -> [f64; 3] {
    let mut d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let turn = (d[0] / size).round();
    d[0] -= turn * size;
    d[1] += turn * shift;
    d[1] -= size * (d[1] / size).round();
    d
}

fn wide(p: &[f32; 3]) -> [f64; 3] {
    p.map(f64::from)
}

fn bits(b: &Bodies) -> Vec<[u32; 4]> {
    let all = b.pos.iter().chain(&b.vel);
    all.map(|v| v.map(f32::to_bits)).collect()
}

/// Every touching pair is found, once, wherever the edges are and however small
/// the patch.
#[test]
fn touching_pairs_are_all_found() {
    let Some(ctx) = context() else { return };
    let mut across = 0;
    for (ratio, n, depth) in [
        (5.0, 150, 0.6),
        (5.0, 2500, 1.5),
        (10.0, 500, 0.9),
        (10.0, 3000, 0.5),
        (2.0, 90, 0.8),
    ] {
        let (sizes, size) = (Sizes::new(ratio), side(n, depth));
        let (pos, vel) = start(n, size, sizes, 3);
        let mut p =
            Patch::with_sizes(&ctx.client, setup(size, 0.0), Some(sizes), &pos, &vel).unwrap();
        let mut some = 0;
        for turn in [0.0, 0.013, 0.37, 0.5, 0.81, 0.99999] {
            let shift = turn * size;
            let mut known = Vec::new();
            for i in 0..n {
                for j in i + 1..n {
                    let d = between(wide(&pos[i]), wide(&pos[j]), size, shift);
                    let r = d.iter().map(|q| q * q).sum::<f64>().sqrt();
                    let gap = r - sizes.radius(i as u32) - sizes.radius(j as u32);
                    assert!(gap.abs() > 1e-6, "too close to call");
                    if gap < 0.0 {
                        known.push([i as u32, j as u32]);
                        across += usize::from(d[0] != f64::from(pos[i][0] - pos[j][0]));
                    }
                }
            }
            some += known.len();
            assert_eq!(
                p.touching(&ctx.client, shift).unwrap(),
                known,
                "{ratio} {n} {turn}"
            );
        }
        assert!(some > n / 4, "{ratio} {n}: only {some} pairs");
    }
    assert!(across > 100, "only {across} pairs across the sliding edge");
}

/// What a step does by the formulas: the orbit, the pull of all others by mass if
/// there is any, the other half of the orbit, and all contacts at once.
fn by_hand(start: &Start, sizes: Sizes, s: &Setup) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, f64) {
    let dt = std::f64::consts::TAU / f64::from(s.steps);
    let own: Vec<f64> = (0..start.0.len()).map(|k| sizes.radius(k as u32)).collect();
    let mut pos: Vec<_> = start.0.iter().map(wide).collect();
    let mut vel: Vec<_> = start.1.iter().map(wide).collect();
    let size = s.size;
    let shift = |t: f64| (1.5 * size * t).rem_euclid(size);
    let go = |pos: &mut [[f64; 3]], vel: &mut [[f64; 3]], dt: f64, shift: f64| {
        let (s, c) = dt.sin_cos();
        for (p, q) in pos.iter_mut().zip(vel) {
            let ([x, y, z], [u, v, w]) = (*p, *q);
            let mut nx = x + 2.0 * v * (1.0 - c) + u * s;
            let mut ny = y - 1.5 * (x + 2.0 * v) * dt + 4.0 * v * s - 2.0 * u * (1.0 - c);
            let turn = (nx / size).round();
            nx -= turn * size;
            ny += turn * shift;
            ny -= size * (ny / size).round();
            *p = [nx, ny, z * c + w * s];
            *q = [u * c + 2.0 * v * s, v * c - 0.5 * u * s, w * c - z * s];
        }
    };
    let n = pos.len();
    if s.hill > 0.0 {
        go(&mut pos, &mut vel, 0.5 * dt, shift(0.5 * dt));
        let kick = 12.0 * s.hill.powi(3) * dt;
        for i in 0..n {
            for j in (0..n).filter(|j| *j != i) {
                let d = between(pos[i], pos[j], size, shift(0.5 * dt));
                let r = d.iter().map(|q| q * q).sum::<f64>().sqrt();
                let r = r.max(own[i] + own[j]);
                for k in 0..3 {
                    vel[i][k] -= kick * own[j].powi(3) * d[k] / r.powi(3);
                }
            }
        }
        go(&mut pos, &mut vel, 0.5 * dt, shift(dt));
    } else {
        go(&mut pos, &mut vel, dt, shift(dt));
    }
    let before = vel.clone();
    let mut hits = 0.0;
    for i in 0..n {
        for j in (0..n).filter(|j| *j != i) {
            let d = between(pos[i], pos[j], size, shift(dt));
            let r = d.iter().map(|q| q * q).sum::<f64>().sqrt();
            let touch = own[i] + own[j];
            if r >= touch {
                continue;
            }
            let g: Vec<f64> = (0..3).map(|k| before[i][k] - before[j][k]).collect();
            let open = (g[0] * d[0] + (g[1] - 1.5 * d[0]) * d[1] + g[2] * d[2]) / r;
            if open < 0.0 {
                let apart = (-s.restitution * open).max(s.push * (touch - r));
                let (a, b) = (own[i].powi(3), own[j].powi(3));
                for k in 0..3 {
                    vel[i][k] += b / (a + b) * (apart - open) * d[k] / r;
                }
                hits += 0.5;
            }
        }
    }
    (pos, vel, hits)
}

/// One step does what the formulas say, with and without gravity.
#[test]
fn one_step_is_what_the_formulas_say() {
    let Some(ctx) = context() else { return };
    for (ratio, hill) in [(5.0, 0.0), (5.0, 0.81), (10.0, 0.0), (10.0, 0.81)] {
        let (n, sizes) = (3000, Sizes::new(ratio));
        let s = setup(side(n, 1.0), hill);
        let begin = start(n, s.size, sizes, 5);
        let mut p = Patch::with_sizes(&ctx.client, s, Some(sizes), &begin.0, &begin.1).unwrap();
        p.step(&ctx.client);
        let got = p.bodies(&ctx.client).by_number();
        let (pos, vel, hits) = by_hand(&begin, sizes, &s);
        let mut worst = [0.0f64; 2];
        for i in 0..n {
            let far = between(
                [0, 1, 2].map(|k| f64::from(got.pos[i][k])),
                pos[i],
                s.size,
                f64::from(p.shift()),
            );
            for k in 0..3 {
                worst[0] = worst[0].max(far[k].abs());
                worst[1] = worst[1].max((f64::from(got.vel[i][k]) - vel[i][k]).abs());
            }
        }
        let t = p.tally(&ctx.client);
        eprintln!(
            "1 to {ratio}, Hill {hill}: worst {worst:?}, impulses {} {hits}",
            t.hits
        );
        assert!(hits > 500.0, "only {hits}");
        // One pair may be too close to call in 32 bits.
        assert!((t.hits - hits).abs() <= 1.0, "{} {hits}", t.hits);
        assert!(worst[0] < 1e-4 && worst[1] < 2e-3, "{worst:?}");
    }
}

/// The pull on a mesh is that between all pairs, as closely as for equal pieces.
#[test]
fn the_mesh_pulls_as_all_pairs_do() {
    let Some(ctx) = context() else { return };
    for ratio in [5.0, 10.0] {
        let (n, sizes) = (20_000, Sizes::new(ratio));
        let size = side(n, 0.5);
        let (pos, vel) = start(n, size, sizes, 9);
        let shift = 0.3 * size;
        let pull = |mesh: Option<Shape>| {
            let s = setup(size, 0.81);
            let mut p = Patch::with_sizes(&ctx.client, s, Some(sizes), &pos, &vel).unwrap();
            p.use_mesh(&ctx.client, mesh);
            let got = p.pull(&ctx.client, shift);
            let bad = got.iter().flatten().filter(|q| !q.is_finite()).count();
            assert_eq!(bad, 0, "{mesh:?}");
            let b = p.bodies(&ctx.client);
            let mut by = vec![[0.0f32; 3]; n];
            for (g, q) in got.iter().zip(&b.pos) {
                by[q[3] as usize] = *g;
            }
            by
        };
        let known = pull(None);
        let shape = Shape::fit(size, n, 0.9 * sizes.mass().cbrt());
        let got = pull(Some(shape));
        // A pair sum takes one image of each, the mesh all of them, so compare
        // against how strong the pull is all in all.
        let square = |v: &[f32; 3]| v.iter().map(|q| f64::from(*q).powi(2)).sum::<f64>();
        let all = known.iter().map(square).sum::<f64>();
        let off = known.iter().zip(&got).map(|(a, b)| {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            square(&d)
        });
        let off = (off.sum::<f64>() / all).sqrt();
        eprintln!("1 to {ratio}: mesh {shape:?} off by {off:.4} of the pull");
        assert!(off < 0.02, "{off}");
    }
}

/// The same run twice, also piece by piece, gives the same bits.
#[test]
fn a_run_repeats_bit_for_bit() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (n, sizes) = (12_000, Sizes::new(10.0));
    let size = side(n, 1.0);
    let (pos, vel) = start(n, size, sizes, 7);
    for mesh in [None, Some(Shape::fit(size, n, 1.0))] {
        let new = || {
            let mut p = Patch::with_sizes(c, setup(size, 0.81), Some(sizes), &pos, &vel).unwrap();
            p.use_mesh(c, mesh);
            p
        };
        let (mut a, mut b) = (new(), new());
        for _ in 0..60 {
            a.step(c);
            let pieces = vec![3; b.costs().len()];
            b.begin(c, &pieces);
            b.finish_step(c);
        }
        assert!(bits(&a.bodies(c)) == bits(&b.bodies(c)), "{mesh:?}");
    }
}

/// A boulder loses what the pieces it hits and pulls get, by mass.
#[test]
fn a_boulder_loses_what_the_pieces_get() {
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (n, sizes) = (8_000, Sizes::new(5.0));
    let size = side(n, 0.5);
    let (pos, vel) = start(n, size, sizes, 2);
    let mut p = Patch::with_sizes(c, setup(size, 0.0), Some(sizes), &pos, &vel).unwrap();
    let b = Boulder {
        pos: [0.0; 3],
        vel: [300.0, 0.0, 0.0],
        radius: 10.0,
    };
    p.put_boulder(c, &b, 1);
    // Nothing is inside of it.
    for q in &p.bodies(c).pos {
        let far = q[..3].iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!(f64::from(far) > 10.0 + sizes.radius(q[3] as u32) - 1e-3);
    }
    // So short a move that hardly anything bends. What the pieces got beside their
    // own orbits, by mass, is what the boulder says it gave.
    let before = p.bodies(c).by_number();
    let had = p.boulder(c).unwrap();
    p.move_only(c, 1.0);
    let after = p.bodies(c).by_number();
    let dt = p.dt();
    let mut got = [0.0; 3];
    for k in 0..n {
        let free = Boulder {
            pos: [0, 1, 2].map(|a| f64::from(before.pos[k][a])),
            vel: [0, 1, 2].map(|a| f64::from(before.vel[k][a])),
            radius: 1.0,
        }
        .after(dt);
        for a in 0..3 {
            got[a] += sizes.radius(k as u32).powi(3) * (f64::from(after.vel[k][a]) - free.vel[a]);
        }
    }
    let gave = p.boulder_gave(c).unwrap();
    let now = p.boulder(c).unwrap();
    assert!(gave[3] > 5.0, "{gave:?}");
    let most = got.iter().fold(0.0, |m: f64, g| m.max(g.abs()));
    for a in 0..3 {
        let lost = had.mass() * (had.after(dt).vel[a] - now.vel[a]);
        assert!(
            (got[a] - f64::from(gave[a])).abs() < 0.01 * most,
            "{got:?} {gave:?}"
        );
        assert!((got[a] - lost).abs() < 0.01 * most, "{a}: {got:?} {lost}");
    }
}

/// The lists that the light is looked up in have every large piece once, in the
/// square it is in, and no small one.
#[test]
fn large_pieces_are_listed_where_they_are() {
    let Some(ctx) = context() else { return };
    let (n, sizes) = (4_000, Sizes::new(10.0));
    let size = side(n, 0.5);
    let (pos, vel) = start(n, size, sizes, 5);
    let mut patch =
        Patch::with_sizes(&ctx.client, setup(size, 0.0), Some(sizes), &pos, &vel).unwrap();
    for _ in 0..37 {
        patch.step(&ctx.client);
    }
    let shown = patch.shown(&ctx.client, 0.4 * patch.dt());
    let (lists, len) = shown.large.clone().expect("lists");
    let bytes = ctx.client.read_one(lists).expect("read");
    let words: Vec<u32> = (bytes.as_chunks::<4>().0.iter())
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let bytes = ctx.client.read_one(shown.pos.clone()).expect("read");
    let at: Vec<f32> = (bytes.as_chunks::<4>().0.iter())
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let m = words[0] as usize;
    assert_eq!(len, 1 + m * m + n);
    let mut seen = vec![0; n];
    for square in 0..m * m {
        let mut j = words[1 + square] as usize;
        while j > 0 {
            let p = &at[4 * (j - 1)..4 * j];
            seen[j - 1] += 1;
            assert!(sizes.radius(p[3] as u32) > 0.999 * sizes.large());
            // Its middle is in the square, a rounding aside.
            let here = |k: usize| ((k as f64 + 0.5) / m as f64 - 0.5) * size;
            let middle = [here(square / m), here(square % m), 0.0];
            let from = [f64::from(p[0]), f64::from(p[1]), 0.0];
            let d = between(from, middle, size, shown.shift);
            let half = 0.5 * size / m as f64 + 1.0e-3;
            assert!(d[0].abs() < half && d[1].abs() < half, "{p:?} in {square}");
            j = words[m * m + j] as usize;
        }
    }
    let large = |k: usize| sizes.radius(at[4 * k + 3] as u32) > sizes.large();
    let wrong = (0..n).filter(|&k| seen[k] != u32::from(large(k))).count();
    let all = seen.iter().sum::<u32>();
    println!("{all} of {n} are large, {wrong} listed wrongly");
    assert!(all > 100 && wrong == 0);
}
