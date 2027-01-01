//! A star at a hole without a window: numbers over time, and simple pictures of
//! where the gas is (left) and how hot it got (right).
//!
//! `cargo run --release -p cosmos-gas --example measure -- OUT CASE [key=value ...]`
//! with CASE dwarf, bonnerot or parabola, and pieces=, until= (periods or times),
//! every=, picture= (how wide), pressure=0, einstein=0, pull=0 (no weight of its
//! own), weightless= (from when on), theta=, courant=, near=, far=, from=, eaten=, alpha=,
//! fade=0 (friction always on), ease= (`Law::ease`), wide=0 (a spline in place of Wendland's function), eta=,
//! limit= (stops after so many minutes; the same command goes on from there).

use cosmos_gas::card::Card;
use cosmos_gas::double::law::kept;
use cosmos_gas::gas::{Fade, Gas, Law, Now, Shine};
use cosmos_gas::throw::Throw;
use std::collections::HashMap;
use std::io::Write;

fn picture(path: &str, now: &Now, wide: f64, mass: f64) {
    const N: usize = 700;
    let mut rho = vec![0.0f64; N * N];
    let mut heat = vec![0.0f64; N * N];
    for i in now.alive() {
        let p = now.place[i];
        let at = |x: f32| (f64::from(x) / wide + 0.5) * N as f64;
        let (x, y) = (at(p.x), N as f64 - at(p.y));
        if x >= 0.0 && y >= 0.0 && x < N as f64 && y < N as f64 {
            let k = y as usize * N + x as usize;
            rho[k] += mass;
            heat[k] += mass * f64::from(now.made[i]);
        }
    }
    let most = rho.iter().copied().fold(1e-30, f64::max);
    let mut image = vec![0u8; N * 2 * N * 3];
    for y in 0..N {
        for x in 0..N {
            let k = y * N + x;
            let r = if rho[k] > 0.0 {
                1.0 + (rho[k] / most).log10() / 4.0
            } else {
                0.0
            };
            let h = if rho[k] > 0.0 {
                (heat[k] / rho[k]).max(1e-12)
            } else {
                1e-12
            };
            let h = ((h.log10() + 6.0) / 5.0).clamp(0.0, 1.0);
            let a = (y * 2 * N + x) * 3;
            let b = a + N * 3;
            let c = (r.clamp(0.0, 1.0) * 255.0) as u8;
            image[a..a + 3].copy_from_slice(&[c, c, c]);
            let own = [
                (3.0 * h).min(1.0),
                (3.0 * h - 1.0).clamp(0.0, 1.0),
                (3.0 * h - 2.0).clamp(0.0, 1.0),
            ];
            for j in 0..3 {
                image[b + j] = (own[j] * 255.0) as u8;
            }
            let (dx, dy) = (x as f64 / N as f64 - 0.5, y as f64 / N as f64 - 0.5);
            if (dx * dx + dy * dy).sqrt() * wide < 2.0 {
                image[a..a + 3].copy_from_slice(&[0, 80, 160]);
                image[b..b + 3].copy_from_slice(&[0, 80, 160]);
            }
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut png = png::Encoder::new(file, 2 * N as u32, N as u32);
    png.set_color(png::ColorType::Rgb);
    png.write_header()
        .unwrap()
        .write_image_data(&image)
        .unwrap();
}

/// The angular momentum of `law::kept`.
fn kept_turn(x: glam::DVec3, v: glam::DVec3, g: f64) -> f64 {
    kept(x, v, g).1.length()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = args[2..]
        .iter()
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k, v.parse().unwrap())))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let mut throw = match args[1].as_str() {
        "dwarf" => Throw::dwarf(),
        "bonnerot" => Throw::bonnerot(),
        "parabola" => Throw::parabola(),
        _ => panic!("which star?"),
    };
    throw.near = key("near", throw.near);
    throw.far = key("far", throw.far);
    throw.from = key("from", throw.from.min(throw.far));
    throw.eaten = key("eaten", throw.eaten);
    throw.einstein = key("einstein", throw.einstein);
    let g = throw.einstein;
    let card = Card::new().unwrap();
    println!("{} on {}", throw.name, card.adapter.get_info().name);
    println!(
        "radius {:.4}, torn at {:.2}, closest {:.2} (beta {:.2}), own time {:.1}, period {:.0} = {:.0} s",
        throw.radius(),
        throw.tide(),
        throw.near,
        throw.tide() / throw.near,
        throw.own_time(),
        throw.period(),
        throw.period() * throw.hole * cosmos_gas::throw::SECONDS,
    );
    let calm = throw.calm(&card, key("pieces", 1e5) as usize);
    let wide_ = key("wide", 1.0) > 0.5;
    let law = Law {
        fine: key("fine", 1.0) > 0.5,
        fade: [None, Some(Fade::PAPER)][key("fade", 1.0) as usize],
        wide: wide_,
        eta: key("eta", 1.2) as f32,
        pressure: key("pressure", 1.0) > 0.5,
        pull: key("pull", 1.0) as f32,
        theta: key("theta", 0.6) as f32,
        ease: key("ease", f64::from(throw.law().ease)) as f32,
        courant: key("courant", 0.3) as f32,
        alpha: key("alpha", 1.0) as f32,
        widest: key("widest", 20.0) as f32,
        ..throw.law()
    };
    // Once it is torn: no pull of its own any more, and if asked for it shines its new heat
    // away in so many units of time, down to what the stream has then.
    let torn = Law {
        pull: 0.0,
        shines: keys.get("shines").map(|t| Shine {
            time: *t as f32,
            cold: key("cold", 3.2e-8) as f32,
        }),
        ..law
    };
    let mass = f64::from(calm.mass);
    let mut gas = Gas::new(&card, &throw.placed(&calm), law);
    let all = f64::from(gas.count);
    let every = key("every", throw.period().min(1e5) / 20.0);
    let wide = key(
        "picture",
        if throw.far.is_finite() {
            2.4 * throw.far
        } else {
            1000.0
        },
    );
    let until = key("until", 3.0 * throw.period().min(1e5));
    let mut before = vec![0.0f32; gas.count as usize];
    let (mut time, mut k) = (0.0, 0);
    let saved = format!("{}.kept", args[0]);
    let goes_on = std::fs::read(&saved).ok();
    if let Some(all) = &goes_on {
        let (head, rest) = all.split_at(8);
        gas.go_on(&card, rest).unwrap();
        k = u64::from_le_bytes(head.try_into().unwrap()) as i32;
        for _ in 0..k {
            time += every;
        }
        before = gas.now(&card).made;
        if time > key("weightless", 1e9) {
            gas.set(&card.queue, torn);
        }
        println!("goes on after {k} reports");
    }
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(goes_on.is_some())
        .truncate(goes_on.is_none())
        .open(format!("{}.csv", args[0]))
        .unwrap();
    if goes_on.is_none() {
        writeln!(
            out,
            "time,rounds,ms,eaten,made,bound,energy,middle,heat,where,bins"
        )
        .unwrap();
    }
    let begun = std::time::Instant::now();
    while time < until {
        time += every;
        k += 1;
        // From here on the star's own weight no longer counts.
        let last = key("weightless", 1e9);
        if time > last && gas.law.pull > 0.0 {
            gas.until(&card, last, 16);
            gas.set(&card.queue, torn);
        }
        let began = std::time::Instant::now();
        let rounds = gas.until(&card, time, 16);
        let ms = began.elapsed().as_secs_f64() * 1e3;
        let now = gas.now(&card);
        let mut bound = 0.0;
        let (mut energy, mut heat) = (0.0, 0.0);
        // Where new heat was made: over the distance from the hole.
        let mut where_ = [0.0f64; 40];
        let mut made = 0.0;
        let mut bins = [0u32; 13];
        for i in now.alive() {
            let (x, v) = (
                now.place[i].truncate().as_dvec3(),
                now.speed[i].truncate().as_dvec3(),
            );
            let e = kept(x, v, g).0;
            if e < 0.0 {
                bound += 1.0;
            }
            energy += e;
            heat += 1.5 * f64::from(now.dense[i].z);
            bins[now.dense[i].w as usize & 15] += 1;
            let new = f64::from(now.made[i] - before[i]);
            made += new;
            where_[((x.length() / 5.0) as usize).min(39)] += new;
        }
        before.copy_from_slice(&now.made);
        let alive = now.alive().count() as f64;
        let total: f64 = now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / all;
        let far = where_
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0 as f64
            * 5.0
            + 2.5;
        println!(
            "t {:8.1} ({:.2} P): {rounds:5} rounds, {:.2} ms each, eaten {:.3}, bound {:.3}, E {:.5}, heat {:.6}, made {:.6} (new {:.6}, at {far:.0}), steps {:?}, full {}",
            now.time,
            now.time / throw.period(),
            ms / f64::from(rounds),
            f64::from(now.eaten) / all,
            bound / alive,
            energy / alive,
            heat / alive,
            total,
            made / all,
            bins,
            now.full
        );
        if key("times", 0.0) > 0.5 {
            let raw: Vec<glam::Vec4> = bytemuck::pod_collect_to_vec(&card.read(&[&gas.place])[0]);
            for size in [16, 64] {
                let mut wide = 0.0f64;
                let mut reach = 0.0f64;
                let mut n = 0.0;
                let mut all = vec![];
                for b in raw.chunks(size) {
                    let (mut low, mut high) = (glam::Vec3::MAX, glam::Vec3::MIN);
                    let mut h = 0.0f32;
                    for p in b.iter().filter(|p| p.w > 0.0) {
                        low = low.min(p.truncate());
                        high = high.max(p.truncate());
                        h = h.max(p.w);
                    }
                    wide += f64::from((high - low).max_element());
                    all.push((high - low).max_element());
                    reach += f64::from(h);
                    n += 1.0;
                }
                all.sort_by(f32::total_cmp);
                println!(
                    "boxes of {size}: {:.3} wide, middle one {:.3}, largest {:.2}, reach {:.3}",
                    wide / n,
                    all[all.len() / 2],
                    all[all.len() - 1],
                    reach / n
                );
            }
            let all = gas.timed(&card, 65);
            for (name, ms) in all {
                print!("{name} {ms:.3}  ");
            }
            println!();
        }
        // New heat in each 5 GM/c^2 of distance, over all the gas there was.
        let places: Vec<String> = where_.iter().map(|w| format!("{:.3e}", w / all)).collect();
        writeln!(
            out,
            "{},{rounds},{ms},{},{total},{},{},{},{},{},{:?}",
            now.time,
            f64::from(now.eaten) / all,
            bound / alive,
            energy / alive,
            far,
            heat / alive,
            places.join(" "),
            bins
        )
        .unwrap();
        // Where the gas is that is left, in the terms of Bonnerot et al. 2016.
        if args[1] == "bonnerot" {
            let turn0 = {
                let (x, v) = throw.start();
                kept_turn(x, v, g)
            };
            let middle = |mut all: Vec<f64>, share: f64| {
                all.sort_by(f64::total_cmp);
                all[(share * (all.len() - 1) as f64) as usize]
            };
            let far: Vec<f64> = now
                .alive()
                .map(|i| f64::from(now.place[i].x.hypot(now.place[i].y)) / throw.tide())
                .collect();
            let turns: Vec<f64> = now
                .alive()
                .map(|i| {
                    let (x, v) = (now.place[i].truncate(), now.speed[i].truncate());
                    kept_turn(x.as_dvec3(), v.as_dvec3(), g) / turn0
                })
                .collect();
            let round = (turn0 * turn0) / throw.tide();
            let axis = 0.5 * (throw.near + throw.far) / throw.tide();
            let within =
                |a: f64, b: f64| far.iter().filter(|r| **r >= a && **r < b).count() as f64 / alive;
            println!(
                "  left: within 1.4 Rt {:.3}, 2.4 Rt {:.3}, from {round:.2} to {axis:.2} Rt {:.3}; half within {:.2} Rt; angular momentum over the star's {:.3} {:.3} {:.3}; friction on {:.3}",
                within(0.0, 1.4),
                within(0.0, 2.4),
                within(round, axis),
                middle(far.clone(), 0.5),
                middle(turns.clone(), 0.25),
                middle(turns.clone(), 0.5),
                middle(turns, 0.75),
                now.alive().map(|i| f64::from(now.fade[i])).sum::<f64>() / alive,
            );
            // The circle that has the star's angular momentum (their equation 13), and how
            // far their mean energy is from its.
            let l2 = turn0 * turn0;
            let circle = 0.5 * (l2 + (l2 * (l2 - 12.0 * g)).sqrt());
            let its = -0.5 / circle * (circle - 4.0 * g) / (circle - 3.0 * g);
            let of = |share: f64| middle(far.clone(), share) * throw.tide() / circle;
            let high: Vec<f64> = now
                .alive()
                .map(|i| f64::from(now.place[i].z.abs() / now.place[i].x.hypot(now.place[i].y)))
                .collect();
            println!(
                "  circle at {circle:.1}: a tenth, a quarter, half, three quarters, nine tenths of what is left within {:.2} {:.2} {:.2} {:.2} {:.2} of it; half no higher than {:.3} of its distance; energy off from the circle's by {:+.3}",
                of(0.1),
                of(0.25),
                of(0.5),
                of(0.75),
                of(0.9),
                middle(high, 0.5),
                (energy / alive - its) / its.abs(),
            );
        }
        if key("limit", 0.0) > 0.0 {
            let mut all = (k as u64).to_le_bytes().to_vec();
            all.extend(gas.keep(&card));
            std::fs::write(&saved, all).unwrap();
            if begun.elapsed().as_secs_f64() > 60.0 * key("limit", 0.0) && time < until {
                println!("stops here, to go on later");
                std::process::exit(3);
            }
        }
        if key("pictures", 1.0) > 0.5 {
            picture(&format!("{}-{k:03}.png", args[0]), &now, wide, mass);
        }
        if key("dump", 0.0) > 0.5 && time >= until {
            let mut to =
                std::io::BufWriter::new(std::fs::File::create(format!("{}.txt", args[0])).unwrap());
            for i in now.alive() {
                let (x, v) = (
                    now.place[i].truncate().as_dvec3(),
                    now.speed[i].truncate().as_dvec3(),
                );
                let (e, l) = kept(x, v, g);
                writeln!(
                    to,
                    "{} {} {} {e} {} {}",
                    x.x,
                    x.y,
                    x.z,
                    l.length(),
                    now.dense[i].z
                )
                .unwrap();
            }
        }
    }
}
