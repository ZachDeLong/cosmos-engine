//! Are the shells around a star that has passed the belt real? The same
//! asteroids at the same moments in the kernel's method (f32), in that method
//! without rounding (f64), and in the reference, for
//! research/notes/orbit-kernel-shells.py (orbit-kernel.md).
//!
//!     belt_shells OUT n=1000000 threads=4 years=14,24 throw=hand
//!
//! `throw=hand`: from where the star waits in the window, in the belt's plane;
//! `throw=button`: what "Throw it for me" does. For each moment OUT-YEAR.bin
//! has, for every asteroid, place and speed from the Sun in au and units of
//! speed, 6 f32 for each of the three methods, and one f32: how the kernel's
//! method stores it (0 orbit, 1 free, 2 about the star, 3 about a planet).

use cosmos_core::Vec3;
use cosmos_reference::belt::{
    AU, Asteroid, Control, Heavies, JUPITER, Moment, SATURN, ellipse, made_up,
};
use cosmos_reference::belt_fine::follow;
use cosmos_reference::moons::Moon;
use std::f64::consts::TAU;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

const BLOCK: usize = 2000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let find = |key: &str| {
        let key = format!("{key}=");
        args.iter().find_map(|x| x.strip_prefix(&key))
    };
    let num = |key: &str, or: usize| find(key).map_or(or, |x| x.parse().unwrap());
    let (n, threads) = (num("n", 100_000), num("threads", 4));
    let share: f64 = find("share").map_or(0.12, |x| x.parse().unwrap());
    let years = find("years").unwrap_or("14,24").split(',');
    let years: Vec<f64> = years.map(|x| x.parse().unwrap()).collect();
    let speed = TAU * AU / 11.862;
    let star = |r: Vec3, v: Vec3| Moon {
        id: 100,
        gm: 0.5,
        r: r * (1.0 / AU),
        v: v * (1.0 / speed),
    };
    let star = match find("throw").unwrap_or("hand") {
        "button" => star(Vec3::new(-16.0, -11.0, 5.0), Vec3::new(3.06, 0.9, -0.9)),
        _ => star(Vec3::new(-8.5, -5.0, 0.0), Vec3::new(3.6, 0.35, 0.0)),
    };
    let planet = |id, gm: f64, a: f64, e, angles| {
        let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
        Moon { id, gm, r, v }
    };
    let mut h = Heavies::new(vec![
        planet(0, JUPITER, 5.2029, 0.0484, [0.0228, 1.75, 0.257, 0.6]),
        planet(1, SATURN, 9.537, 0.054, [0.0434, 1.98, 1.616, 3.2]),
        star,
    ]);
    let mut path = h.follow(0);
    let mut outs = vec![];
    let mut closest = (f64::INFINITY, 0.0);
    for y in &years {
        while h.years() < *y {
            path.extend(h.follow(1).drain(1..));
            let d = h.moons.list[2].r.norm() * AU;
            if d < closest.0 {
                closest = (d, h.years());
            }
        }
        outs.push((path.len() - 1, h.years()));
    }
    let steps = path.len() - 1;
    println!(
        "{n} asteroids, {steps} steps, the star closest at {:.2} au in year {:.2}",
        closest.0, closest.1
    );
    let double: Vec<Moment<f64>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
    let single: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
    let at: Vec<usize> = outs.iter().map(|o| o.0).collect();
    let one = |&(r, v, _): &(Vec3, Vec3, u8)| -> Vec<[f32; 19]> {
        let mut a = Asteroid::new(r, v, &double[0]);
        let mut c = Control::new(r, v);
        let mut found = vec![];
        let fine = follow((r, v), &path, &at, share);
        for k in 0..steps {
            let was = k.max(1) - 1;
            a.step(single[was].dt, &single[k], &single[k + 1]);
            c.step(double[was].dt, &double[k], &double[k + 1]);
            let Some(i) = at.iter().position(|&x| x == k + 1) else {
                continue;
            };
            assert!(!a.lost() && !c.lost);
            let (before, now) = (path[k].0, &double[k + 1]);
            let mut row = [0.0f32; 19];
            for (j, (r, v)) in [a.state(before, now), c.state(before, now), fine[i]]
                .into_iter()
                .enumerate()
            {
                let six = [r.x * AU, r.y * AU, r.z * AU, v.x, v.y, v.z];
                row[j * 6..j * 6 + 6].copy_from_slice(&six.map(|x| x as f32));
            }
            row[18] = match a.about_body() {
                _ if a.in_orbit() => 0.0,
                None => 1.0,
                Some(2) => 2.0,
                Some(_) => 3.0,
            };
            found.push(row);
        }
        found
    };
    let next = AtomicUsize::new(0);
    let blocks = n.div_ceil(BLOCK);
    let mut all: Vec<(usize, Vec<Vec<[f32; 19]>>)> = std::thread::scope(|s| {
        let work = || {
            let mut out = vec![];
            loop {
                let b = next.fetch_add(1, Ordering::Relaxed);
                if b >= blocks {
                    return out;
                }
                let some = made_up(1_000_000 + b as u64, BLOCK, 0.6);
                out.push((b, some.iter().map(one).collect()));
            }
        };
        let hands: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    for (i, (k, year)) in outs.iter().enumerate() {
        let name = format!("{}-{:.0}.bin", args[0], year);
        let mut f = std::io::BufWriter::new(std::fs::File::create(&name).unwrap());
        for row in all.iter().flat_map(|b| &b.1) {
            for x in row[i] {
                f.write_all(&x.to_le_bytes()).unwrap();
            }
        }
        let m = &path[*k].1[2];
        let hill = (m.gm / 3.0).cbrt() * m.r.norm() * AU;
        println!(
            "{name} {year:.4} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {hill:.4} {:.4}",
            m.r.x * AU,
            m.r.y * AU,
            m.r.z * AU,
            m.v.x,
            m.v.y,
            m.v.z,
            closest.1
        );
    }
}
