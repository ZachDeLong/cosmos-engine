//! A planet at a star without a window: numbers over time, and simple pictures of
//! where the gas is (from above and from the side) and how hot it got.
//!
//! `cargo run --release -p cosmos-gas --example dive -- OUT [key=value ...]` with
//! pieces= (of the planet), mass=, wide= (over Jupiter's), far=, near=, drag=,
//! dragged=, until=, every=, core=, longest=, pictures=0, times=1, planet=0 (the star
//! alone), star=0 (the planet alone).

use cosmos_gas::card::Card;
use cosmos_gas::double::law::kept_by_star;
use cosmos_gas::gas::{Gas, Law, Now, Pieces};
use cosmos_gas::planet::Dive;
use glam::DVec3;
use std::collections::HashMap;

fn picture(path: &str, now: &Now, planet: usize, wide: f64) {
    const N: usize = 700;
    let mut all = vec![[0.0f64; 3]; N * 2 * N];
    for i in now.alive() {
        let p = now.place[i];
        let at = |x: f32| (f64::from(x) / wide + 0.5) * N as f64;
        for (side, y) in [(0, p.y), (N, p.z)] {
            let (x, y) = (at(p.x), N as f64 - at(y));
            if x >= 0.0 && y >= 0.0 && x < N as f64 && y < N as f64 {
                let c = &mut all[y as usize * 2 * N + x as usize + side];
                c[usize::from(i >= planet)] += 1.0;
                c[2] += f64::from(now.made[i]);
            }
        }
    }
    let mut image = vec![];
    for c in all {
        let n = c[0] + c[1];
        let one = |x: f64| ((1.0 + x).ln() / 60f64.ln() * 255.0).min(255.0);
        let hot = if n > 0.0 {
            (c[2] / n / 0.1).sqrt()
        } else {
            0.0
        };
        image.extend([
            (255.0 * hot).min(255.0) as u8,
            one(c[0]) as u8,
            one(c[1]) as u8,
        ]);
    }
    let file = std::fs::File::create(path).unwrap();
    let mut png = png::Encoder::new(file, 2 * N as u32, N as u32);
    png.set_color(png::ColorType::Rgb);
    png.write_header()
        .unwrap()
        .write_image_data(&image)
        .unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = args[1..]
        .iter()
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k, v.parse().unwrap())))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let mut dive = Dive::default();
    dive.mass = key("mass", dive.mass);
    dive.wide = key("wide", dive.wide);
    dive.far = key("far", dive.far);
    dive.near = key("near", dive.near.min(dive.far));
    dive.drag = key("drag", dive.drag);
    dive.dragged = key("dragged", dive.dragged);
    dive.core = key("core", dive.core);
    let card = Card::new().unwrap();
    let mut planet = dive.calm_planet(&card, key("pieces", 5e4) as usize);
    let one = f64::from(planet.mass);
    let mut star = dive.calm_star(&card, one);
    if key("star", 1.0) < 0.5 {
        star.place.clear();
        star.speed.clear();
    }
    if key("planet", 1.0) < 0.5 {
        planet.place.clear();
        planet.speed.clear();
    }
    let of_planet = planet.place.len();
    println!(
        "planet {of_planet} pieces, star {} pieces ({:.5} of its mass), denser {:.2}, overflows at {:.3}, period {:.2}",
        star.place.len(),
        dive.layers(),
        dive.denser(),
        dive.roche(),
        dive.period()
    );
    let all: Pieces = dive.together(&planet, &star);
    let law = Law {
        drag: dive.drag as f32,
        dragged: of_planet as u32,
        heavy: if key("heavy", 1.0) > 0.5 {
            of_planet as u32
        } else {
            u32::MAX
        },
        longest: key("longest", 0.03) as f32,
        courant: key("courant", 0.3) as f32,
        ..dive.law()
    };
    let mut gas = Gas::new(&card, &all, law);
    let every = key("every", 1.0);
    let mut first = None;
    let mut k = 0;
    let (mut before, mut densest) = (0.0, 0.0f64);
    loop {
        let time = f64::from(k) * every;
        if time > key("until", 40.0) {
            break;
        }
        if time > dive.dragged && gas.law.drag > 0.0 {
            gas.set(&card.queue, Law { drag: 0.0, ..law });
        }
        let began = std::time::Instant::now();
        let rounds = if k > 0 { gas.until(&card, time, 16) } else { 0 };
        let ms = began.elapsed().as_secs_f64() * 1e3;
        let now = gas.now(&card);
        let (mut e, mut u, mut l) = (0.0, 0.0, DVec3::ZERO);
        let mut bins = [0u32; 13];
        let mut far = 0.0;
        for i in now.alive() {
            let (x, v) = (
                now.place[i].truncate().as_dvec3(),
                now.speed[i].truncate().as_dvec3(),
            );
            e += one * kept_by_star(x, v, dive.core, dive.soft);
            u += one * 1.5 * f64::from(now.dense[i].z);
            l += one * x.cross(v);
            bins[now.dense[i].w as usize & 15] += 1;
            if x.length() > 3.0 {
                far += one;
            }
        }
        // The densest place of the planet, and its middle.
        let mut own: Vec<usize> = (0..of_planet).collect();
        own.sort_by(|a, b| now.dense[*b].x.total_cmp(&now.dense[*a].x));
        let some = &own[..(of_planet / 50).min(500)];
        let middle = some
            .iter()
            .map(|&i| now.place[i].truncate().as_dvec3())
            .sum::<DVec3>()
            / some.len().max(1) as f64;
        let dense =
            some.iter().map(|&i| f64::from(now.dense[i].x)).sum::<f64>() / some.len().max(1) as f64;
        densest = densest.max(dense);
        let low = own
            .iter()
            .filter(|&&i| now.place[i].truncate().length() < 1.0)
            .count();
        let made = now.made.iter().map(|m| f64::from(*m) * one).sum::<f64>();
        let (e0, l0) = *first.get_or_insert((e + u, l.z));
        println!(
            "t {:6.2} {rounds:5} r {:5.2} ms | planet at {:.3}, densest {:.3} | under the surface {:.3}, beyond 3: {:.6} | E off {:+.3e} L off {:+.2e} | made {made:.3e} (+{:.2e}) | {:?} full {}",
            now.time,
            ms / f64::from(rounds.max(1)),
            middle.length(),
            dense / densest,
            low as f64 / of_planet.max(1) as f64,
            far,
            e + u - e0,
            l.z / l0 - 1.0,
            made - before,
            bins,
            now.full
        );
        before = made;
        if key("times", 0.0) > 0.5 {
            for (name, ms) in gas.timed(&card, 65) {
                print!("{name} {ms:.3}  ");
            }
            println!();
        }
        if key("pictures", 1.0) > 0.5 {
            picture(
                &format!("{}-{k:03}.png", args[0]),
                &now,
                of_planet,
                key("size", 4.5),
            );
        }
        k += 1;
    }
}
