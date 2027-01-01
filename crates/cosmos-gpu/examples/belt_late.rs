//! Which pictures of a fast belt come late: those in which its pace is measured, or those
//! that keep a moment?
//!
//!   belt_late ASTEROIDS measured|fixed|keeps [years a second]
//!
//! `measured`: as in the game. `fixed`: the same number of steps in a submission as the
//! measurement found, but no more measurements. `keeps`: that, and every 40th picture
//! keeps the moment in new memory.

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::{Belt, CHUNK, Sight};
use cosmos_reference::belt::{AU, Asteroid, Heavies, JUPITER, Moment, SATURN, YEAR, ellipse};
use cosmos_reference::moons::Moon;
use std::f64::consts::TAU;
use std::time::Instant;

fn planet(id: u32, gm: f64, a: f64, e: f64, angles: [f64; 4]) -> Moon {
    let (r, v): (Vec3, Vec3) = ellipse(1.0 + gm, a / AU, e, angles);
    Moon { id, gm, r, v }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let how = args[2].as_str();
    let pace: f64 = args.get(3).map_or(200.0, |p| p.parse().unwrap());
    let ctx = GpuContext::new().expect("a card");
    let client = &ctx.client;
    println!("{} | {n} {how} {pace} years/s", ctx.adapter_summary());
    let h = Heavies::new(vec![
        planet(0, JUPITER, 5.2044, 0.0489, [0.0228, 1.75, 0.257, 0.6]),
        planet(9, SATURN, 9.5367, 0.054, [0.0434, 1.98, 1.616, 3.2]),
    ]);
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let mut g = Rng::new(77);
    let all: Vec<Asteroid> = (0..n)
        .map(|_| {
            let a = g.range(2.0, 3.5) / AU;
            let turn = [0; 3].map(|_| g.range(0.0, TAU));
            let e = g.range(0.0, 0.2);
            let (r, v) = ellipse(1.0, a, e, [0.1, turn[0], turn[1], turn[2]]);
            Asteroid::new(r, v, &now)
        })
        .collect();
    let mut belt = Belt::new(client, &[], h);
    all.chunks(CHUNK).for_each(|part| belt.add(client, part));
    let size = (1920u32, 1080u32);
    let mut view_proj = [0.0; 16];
    let half = 5.6f32 / AU as f32;
    view_proj[0] = size.1 as f32 / size.0 as f32 / half;
    (view_proj[5], view_proj[15]) = (1.0 / half, 1.0);
    let see = Sight {
        view_proj,
        size,
        tau: 0.0,
    };
    let mut kept = vec![];
    let mut frame = |belt: &mut Belt, k: usize, measures: bool| {
        // As the window: what the last picture took, and at most 10 ms of steps.
        let steps = belt.work_in(10.0).unwrap_or(1.2e7) / n as f64;
        let wanted = pace / 60.0 / YEAR / belt.heavies.dt();
        let steps = steps.max(1.0).min(wanted.max(1.0)) as usize;
        // How many the measurement allows in one submission, for the picture before.
        let piece = belt.work_in(20.0).map_or(0.0, |w| w / n as f64);
        let at = Instant::now();
        if how == "keeps" && !measures && k % 40 == 20 && kept.len() < 24 {
            kept.push(belt.save(client, None));
        }
        belt.advance(client, steps, Some(&see));
        let given = at.elapsed().as_secs_f64() * 1e3;
        let _ = cubecl::future::block_on(client.sync());
        (steps, given, at.elapsed().as_secs_f64() * 1e3, piece)
    };
    for k in 0..200 {
        let _ = frame(&mut belt, k, true);
    }
    if how != "measured" {
        let piece = belt.work_in(20.0).expect("measured") as u64;
        belt.set_pace(piece.min(300_000_000));
    }
    let steps = frame(&mut belt, 0, true).0;
    let all: Vec<_> = (0..600).map(|k| frame(&mut belt, k, false)).collect();
    let mut ms: Vec<f64> = all.iter().map(|f| f.2).collect();
    let usual = {
        ms.sort_by(f64::total_cmp);
        ms[ms.len() / 2]
    };
    let over = |x: f64| ms.iter().filter(|&&t| t > x).count();
    println!(
        "{steps} steps a picture; median {usual:.2}, 95% {:.2}, 99% {:.2}, worst {:.2} ms; over 16.7: {}, over 1.3 medians: {}",
        ms[ms.len() * 95 / 100],
        ms[ms.len() * 99 / 100],
        ms[ms.len() - 1],
        over(16.7),
        over(1.3 * usual)
    );
    let late: Vec<String> = all
        .iter()
        .enumerate()
        .filter(|(_, f)| f.2 > 1.3 * usual)
        .map(|(k, f)| {
            format!(
                "{k}: {:.1} of {:.1}, {} steps, {:.1} allowed",
                f.1, f.2, f.0, f.3
            )
        })
        .collect();
    println!(
        "late (given to the card after, of all, steps, by the pace): {}",
        late.join(", ")
    );
}
