//! The belt's kernel on the card (research/notes/orbit-kernel.md).
//!
//!     belt_card rounding            how this card rounds in a CubeCL kernel
//!     belt_card check 200000        the kernel against the CPU's f32 and f64
//!     belt_card time 1000000 5      milliseconds for whole calls
//!     belt_card picture FOLDER 10000000
//!     belt_card outside FOLDER 20000   for orbit-kernel-rebound.py
//!     belt_card long FILE 1000000 100000   the card's side of `belt_long`

use cosmos_core::Vec3;
use cosmos_core::rng::Rng;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::{Belt, CHUNK, Sight};
use cosmos_reference::belt::{
    AU, Asteroid, Control, Heavies, JUPITER, Moment, SATURN, YEAR, around_gaps, ellipse, gap,
    made_up,
};
use cosmos_reference::moons::Moon;
use cubecl::prelude::*;
use std::f64::consts::TAU;
use std::time::Instant;

#[cube(launch)]
fn probe(a: &[f32], b: &[f32], c: &[f32], w: &[u32], out: &mut [f32], n: u32) {
    let i = ABSOLUTE_POS;
    if (i as u32) < n {
        let (x, y) = (a[i], b[i]);
        let k = i * 10;
        out[k] = x / y;
        out[k + 1] = 1.0f32 / y;
        out[k + 2] = f32::sqrt(x);
        out[k + 3] = x * y;
        out[k + 4] = x + y;
        out[k + 5] = x * y + c[i];
        out[k + 6] = f32::cast_from(w[i]);
        out[k + 7] = f32::cast_from(w[i] as i32);
        out[k + 8] = f32::round(x * 1.0e6f32);
        out[k + 9] = f32::cast_from((x * 1.0e6f32) as i32);
    }
}

fn rounding(ctx: &GpuContext) {
    let mut g = Rng::new(1);
    let n = 2_000_000usize;
    let mut any = || (g.range(-3.0, 3.0).exp()) as f32;
    let a: Vec<f32> = (0..n).map(|_| any()).collect();
    let b: Vec<f32> = (0..n).map(|_| any()).collect();
    // What is left of the product after rounding shows whether it was rounded.
    let c: Vec<f32> = a.iter().zip(&b).map(|(a, b)| -(a * b)).collect();
    let mut g = Rng::new(2);
    let w: Vec<u32> = (0..n).map(|_| g.next_u64() as u32).collect();
    let client = &ctx.client;
    let up = |x: &[f32]| client.create_from_slice(f32::as_bytes(x));
    let out = client.empty(n * 40);
    let (ha, hb, hc) = (up(&a), up(&b), up(&c));
    let hw = client.create_from_slice(u32::as_bytes(&w));
    // SAFETY: every buffer has the length given here.
    #[allow(unsafe_code)]
    unsafe {
        probe::launch(
            client,
            CubeCount::Static((n as u32).div_ceil(128), 1, 1),
            CubeDim::new_1d(128),
            BufferArg::from_raw_parts(ha, n),
            BufferArg::from_raw_parts(hb, n),
            BufferArg::from_raw_parts(hc, n),
            BufferArg::from_raw_parts(hw, n),
            BufferArg::from_raw_parts(out.clone(), n * 10),
            n as u32,
        );
    }
    let bytes = client.read_one(out).expect("read");
    let out = f32::from_bytes(&bytes);
    let names = [
        "x / y",
        "1 / y",
        "sqrt x",
        "x y",
        "x + y",
        "x y + c",
        "u32 to f32",
        "i32 to f32",
        "round",
        "f32 to i32",
    ];
    let info = ctx.adapter.get_info();
    println!("{} ({:?}, {})", info.name, info.backend, info.driver_info);
    println!("units in the last place against the exact value; -0.5 to 0.5 is correctly rounded");
    for (k, name) in names.iter().enumerate() {
        let (mut least, mut most, mut lean, mut in_, mut near) = (0.0f64, 0.0f64, 0.0, 0, 0);
        for i in 0..n {
            let (x, y) = (a[i] as f64, b[i] as f64);
            let scaled = (a[i] * 1.0e6) as f64;
            let exact = match k {
                0 => x / y,
                1 => 1.0 / y,
                2 => x.sqrt(),
                3 => x * y,
                4 => x + y,
                5 => x * y + c[i] as f64,
                6 => w[i] as f64,
                7 => w[i] as i32 as f64,
                8 => scaled.round_ties_even(),
                _ => scaled.trunc(),
            };
            let got = out[i * 10 + k] as f64;
            let f = exact as f32;
            // Without fusing this is 0, whatever the exact value.
            if k == 5 {
                near += (got == 0.0 && exact != 0.0) as usize;
            }
            let ulp = (f32::from_bits(f.to_bits() + 1) as f64 - f as f64).abs();
            let off = (got - exact) / ulp * exact.signum();
            (least, most) = (least.min(off), most.max(off));
            lean += off / n as f64;
            in_ += (got == f as f64) as usize;
        }
        let same = 100.0 * in_ as f64 / n as f64;
        print!(
            "{name:11} from {least:6.2} to {most:5.2}, on average {lean:+.4}, as a CPU {same:5.1} %"
        );
        if k == 5 {
            print!(
                ", 0 though it is not: {:.1} %",
                100.0 * near as f64 / n as f64
            );
        }
        println!();
    }
}

fn planet(id: u32, gm: f64, a: f64, e: f64, angles: [f64; 4]) -> Moon {
    let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
    Moon { id, gm, r, v }
}

fn bodies(name: &str) -> Vec<Moon> {
    let speed = TAU * AU / 11.862;
    let saturn = planet(9, SATURN, 9.5367, 0.054, [0.0434, 1.98, 1.616, 3.2]);
    let jupiter = |a, e| planet(0, JUPITER, a, e, [0.0228, 1.75, 0.257, 0.6]);
    let star = |y: f64| Moon {
        id: 1,
        gm: 0.5,
        r: Vec3::new(-16.0, y, 5.0) * (1.0 / AU),
        v: Vec3::new(3.06, 0.9, -0.9) * (1.0 / speed),
    };
    match name {
        "home" => vec![jupiter(5.2044, 0.0489), saturn],
        "thrown" => vec![jupiter(3.64, 0.3), saturn],
        "star" => vec![star(-10.5), jupiter(5.2044, 0.0489), saturn],
        _ => panic!("no case {name}"),
    }
}

fn start(n: usize) -> Vec<(Vec3, Vec3)> {
    let mut g = Rng::new(77);
    let rayleigh = |g: &mut Rng, s: f64| s * (-2.0 * g.uniform_open0().ln()).sqrt();
    (0..n)
        .map(|_| {
            let e = rayleigh(&mut g, 0.1).min(0.3);
            let i = rayleigh(&mut g, 0.1).min(1.0);
            let a = g.range(2.0, 3.5) / AU;
            let turn = [0; 3].map(|_| g.range(0.0, TAU));
            ellipse(1.0, a, e, [i, turn[0], turn[1], turn[2]])
        })
        .collect()
}

fn check(ctx: &GpuContext, n: usize) {
    let begin = start(n);
    for (name, steps) in [("home", 600), ("star", 209), ("thrown", 600)] {
        let h = Heavies::new(bodies(name));
        let path = h.clone().follow(steps);
        let double: Vec<Moment<f64>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let single: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let first: Vec<Asteroid> = begin
            .iter()
            .map(|&(r, v)| Asteroid::new(r, v, &double[0]))
            .collect();
        let mut belt = Belt::new(&ctx.client, &first, h.clone());
        // One at a time, then the rest at once.
        for _ in 0..5 {
            belt.advance(&ctx.client, 1, None);
        }
        belt.advance(&ctx.client, steps - 5, None);
        let card = belt.read(&ctx.client);
        let mut again = Belt::new(&ctx.client, &first, h);
        again.advance(&ctx.client, steps, None);
        let same = card == again.read(&ctx.client);
        let last = path[steps - 1].0;
        let (mut off, mut forms, mut lost) = ([vec![], vec![]], [0; 3], 0);
        for (i, a) in card.iter().enumerate() {
            let mut cpu = first[i];
            let mut c = Control::new(begin[i].0, begin[i].1);
            for k in 0..steps {
                let before = k.max(1) - 1;
                cpu.step(single[before].dt, &single[k], &single[k + 1]);
                c.step(double[before].dt, &double[k], &double[k + 1]);
            }
            lost += a.lost() as usize;
            forms[(!a.in_orbit()) as usize + a.about_body().is_some() as usize] += 1;
            let at = a.state(last, &double[steps]).0;
            let want = c.state(last, &double[steps]).0;
            off[0].push((at - want).norm() * AU);
            off[1].push((cpu.state(last, &double[steps]).0 - want).norm() * AU);
        }
        println!(
            "{name}: {n} for {steps} steps; the same bits in other batches: {same}; lost {lost}; on orbits, free, about a body {forms:?}"
        );
        for (o, what) in off.iter_mut().zip(["card", "CPU, f32"]) {
            o.sort_by(f64::total_cmp);
            let p = |x: f64| o[(x * (n - 1) as f64) as usize];
            println!(
                "  {what:9} off f64 by {:.1e} / {:.1e} / {:.1e} au (half, 95%, 99%)",
                p(0.5),
                p(0.95),
                p(0.99)
            );
        }
    }
}

/// The belt from above, 12 au high, at 1080p.
fn above() -> Sight {
    let mut m = [0.0f32; 16];
    let y = (2.0 * AU / 12.0) as f32;
    (m[0], m[5], m[10], m[15]) = (y * 9.0 / 16.0, y, -0.01, 1.0);
    Sight {
        view_proj: m,
        size: (1920, 1080),
        tau: 0.0,
    }
}

fn time(ctx: &GpuContext, n: usize, rounds: usize) {
    let some = start(500_000.min(n));
    let client = &ctx.client;
    let sync = || cubecl::future::block_on(client.sync()).expect("sync");
    for name in ["home", "thrown", "star"] {
        let h = Heavies::new(bodies(name));
        let now = Moment::<f64>::new(h.dt(), &h.moons.list);
        let first: Vec<Asteroid> = some
            .iter()
            .map(|&(r, v)| Asteroid::new(r, v, &now))
            .collect();
        let mut belt = Belt::new(client, &[], h);
        // Copies of the same orbits, elsewhere on them.
        let mut left = n;
        let mut turn = 0u32;
        while left > 0 {
            let mut part = Vec::with_capacity(CHUNK.min(left));
            while part.len() < CHUNK.min(left) {
                turn = turn.wrapping_add(2_654_435_769);
                let more = (CHUNK.min(left) - part.len()).min(first.len());
                part.extend(first[..more].iter().map(|a| {
                    let mut a = *a;
                    a.words[5] = a.words[5].wrapping_add(turn);
                    a
                }));
            }
            left -= part.len();
            belt.add(client, &part);
            sync();
        }
        let mut line = format!("{n:9} {name:7}");
        for (steps, draw) in [
            (0usize, true),
            (1, false),
            (1, true),
            (16, false),
            (64, false),
        ] {
            let see = draw.then(above);
            let mut ms = vec![];
            for round in 0..=rounds {
                let t = Instant::now();
                belt.advance(client, steps, see.as_ref());
                sync();
                if round > 0 {
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
            }
            ms.sort_by(f64::total_cmp);
            let mid = ms[ms.len() / 2];
            let what = if draw { "+draw" } else { "" };
            line += &format!(
                "  {steps}{what} {mid:.2} ms ({:.4} ns)",
                mid * 1e6 / (n * steps.max(1)) as f64
            );
        }
        println!("{line}");
    }
}

/// The card's side of `belt_long`: the same start and the same rule for what is
/// taken out, with more asteroids. Goes on from FILE to `years` and writes it
/// again, so that a million years take several turns at the card.
fn long(ctx: &GpuContext, file: &str, n: usize, years: f64) {
    const LOOK: usize = 1024;
    const MARS: f64 = 1.666 / AU;
    let begin = around_gaps(n, 0.05, 91);
    let mut h = Heavies::new(bodies("home"));
    // `bodies` has Jupiter at 5.2044 au and Saturn, as `belt_long` does.
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let mut all: Vec<Asteroid> = begin
        .iter()
        .map(|&(_, r, v)| Asteroid::new(r, v, &now))
        .collect();
    let mut here = vec![true; n];
    let mut before = h.dt();
    if let Ok(bytes) = std::fs::read(file) {
        let words = bytes.as_chunks::<8>().0;
        let mut words = words.iter().map(|b| u64::from_le_bytes(*b));
        let mut next = || words.next().expect("a whole file");
        assert_eq!(next(), n as u64);
        h.tick = next();
        before = f64::from_bits(next());
        for m in &mut h.moons.list {
            let mut x = || f64::from_bits(next());
            (m.r, m.v) = (Vec3::new(x(), x(), x()), Vec3::new(x(), x(), x()));
        }
        for (a, here) in all.iter_mut().zip(&mut here) {
            let four = [next(), next(), next(), next()];
            let half = |i: usize| (four[i / 2] >> (32 * (i % 2))) as u32;
            *a = Asteroid {
                words: std::array::from_fn(half),
                tag: half(6),
            };
            *here = half(7) > 0;
        }
    }
    let t = Instant::now();
    let mut belt = Belt::new(&ctx.client, &all, h);
    belt.before = before;
    while belt.heavies.years() < years {
        belt.advance(&ctx.client, LOOK, None);
        all = belt.read(&ctx.client);
        for (a, here) in all.iter().zip(&mut here) {
            let [al, h, k] = [0, 1, 2].map(|i| a.words[i]);
            let e = (h as i32 as f64).hypot(k as i32 as f64) / 1_073_741_824.0;
            let q = (1.0 - e) / (al as f64 / 268_435_456.0);
            // What is no longer stored as an orbit is far too oval.
            *here &= a.in_orbit() && !a.met() && !a.lost() && q > MARS;
        }
    }
    let mut out = vec![n as u64, belt.heavies.tick, belt.before.to_bits()];
    for m in &belt.heavies.moons.list {
        out.extend([m.r.x, m.r.y, m.r.z, m.v.x, m.v.y, m.v.z].map(f64::to_bits));
    }
    for (a, here) in all.iter().zip(&here) {
        let w = a.words;
        let two = |x: u32, y: u32| x as u64 | (y as u64) << 32;
        out.extend([
            two(w[0], w[1]),
            two(w[2], w[3]),
            two(w[4], w[5]),
            two(a.tag, *here as u32),
        ]);
    }
    let bytes: Vec<u8> = out.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(file, bytes).expect("write");

    let end = Moment::<f64>::new(belt.heavies.dt(), &belt.heavies.moons.list);
    let size = |a: &Asteroid| {
        let (r, v) = a.state(belt.before, &end);
        AU / (2.0 / r.norm() - v.norm2())
    };
    // The first ones are those that `belt_long` follows.
    for some in [n, 16_000.min(n)] {
        let sizes: Vec<(f64, f64)> = (0..some)
            .filter(|&i| here[i])
            .map(|i| (size(&all[i]), begin[i].0))
            .collect();
        print!(
            "{:9.0} years, {some}: left {:5.1} %",
            belt.heavies.years(),
            100.0 * sizes.len() as f64 / some as f64
        );
        for (name, ratio) in [("3:1", 3.0), ("5:2", 2.5), ("7:3", 7.0 / 3.0), ("2:1", 2.0)] {
            let near = |a: f64| (a - gap(ratio)).abs() < 0.025;
            let was = begin[..some].iter().filter(|s| near(s.0)).count() as f64;
            let is = sizes.iter().filter(|x| near(x.0)).count() as f64;
            print!("  {name} {:.3}±{:.3}", is / was, is.sqrt() / was);
        }
        let mut moved: Vec<f64> = sizes.iter().map(|x| x.0 / x.1 - 1.0).collect();
        moved.sort_by(f64::total_cmp);
        println!("  size moved, middle: {:.1e}", moved[moved.len() / 2]);
    }
    println!("  {:.0} s", t.elapsed().as_secs_f64());
}

/// For REBOUND: a calm belt, Jupiter thrown, and ten stars. Each file has the
/// number of bodies and asteroids and the time, then the bodies (mass, place,
/// speed) at the start and the end, the asteroids' start, and where the card has them at the end (place
/// and speed; NaN if lost). All f64, from the Sun.
fn outside(ctx: &GpuContext, dir: &str, n: usize) {
    std::fs::create_dir_all(dir).expect("folder");
    let mut g = Rng::new(2026);
    let mut cases = vec![
        ("home".to_string(), bodies("home"), 237.0),
        ("thrown".to_string(), bodies("thrown"), 237.0),
    ];
    let speed = TAU * AU / 11.862;
    for i in 0..10 {
        // Comes from 17 to 23 au away, aimed to pass the Sun at 2 to 9 au on
        // some side, at 12 to 24 km/s.
        let to = |g: &mut Rng| {
            let z = g.range(-0.6, 0.6);
            let (s, c) = g.range(0.0, TAU).sin_cos();
            let w = (1.0 - z * z).sqrt();
            Vec3::new(w * c, w * s, z)
        };
        let from = to(&mut g);
        let side = to(&mut g).cross(from);
        let side = side * (g.range(2.0, 9.0) / AU / side.norm());
        let v = g.range(12.0, 24.0) / 4.740_47 / speed;
        let star = Moon {
            id: 1,
            gm: g.range(0.1, 1.0),
            r: from * (g.range(17.0, 23.0) / AU) + side,
            v: -from * v,
        };
        let mut all = vec![star];
        all.extend(bodies("home"));
        cases.push((format!("star-{i}"), all, 15.0));
    }
    let begin = start(n);
    for (name, list, years) in cases {
        let h = Heavies::new(list.clone());
        let now = Moment::<f64>::new(h.dt(), &h.moons.list);
        let first: Vec<Asteroid> = begin
            .iter()
            .map(|&(r, v)| Asteroid::new(r, v, &now))
            .collect();
        let mut belt = Belt::new(&ctx.client, &first, h);
        let mut closest = f64::INFINITY;
        while belt.heavies.years() < years {
            belt.advance(&ctx.client, if name == "home" { 16 } else { 4 }, None);
            closest = closest.min(belt.heavies.moons.list[0].r.norm() * AU);
        }
        let end = Moment::<f64>::new(belt.heavies.dt(), &belt.heavies.moons.list);
        let mut words = vec![list.len() as f64, n as f64, belt.heavies.years() / YEAR];
        for m in list.iter().chain(&belt.heavies.moons.list) {
            words.extend_from_slice(&[m.gm, m.r.x, m.r.y, m.r.z, m.v.x, m.v.y, m.v.z]);
        }
        let mut put = |(r, v): (Vec3, Vec3)| words.extend([r.x, r.y, r.z, v.x, v.y, v.z]);
        begin.iter().for_each(|&x| put(x));
        for a in belt.read(&ctx.client) {
            let nan = Vec3::new(f64::NAN, 0.0, 0.0);
            put(if a.lost() {
                (nan, nan)
            } else {
                a.state(belt.before, &end)
            });
        }
        let bytes: Vec<u8> = words.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(format!("{dir}/{name}.f64"), bytes).expect("write");
        println!(
            "{name}: {years} years, body 0 closest at about {closest:.1} au, mass {:.2}",
            list[0].gm
        );
    }
}

/// A star thrown at the made-up belt: the counters at some moments, and where
/// the bodies are, for research/notes/orbit-kernel-picture.py.
fn picture(ctx: &GpuContext, dir: &str, n: usize) {
    let speed = TAU * AU / 11.862;
    let star = Moon {
        id: 1,
        gm: 0.5,
        r: Vec3::new(-16.0, -11.0, 5.0) * (1.0 / AU),
        v: Vec3::new(3.06, 0.9, -0.9) * (1.0 / speed),
    };
    let bodies = vec![
        star,
        planet(0, JUPITER, 5.2029, 0.0484, [0.0228, 1.75, 0.257, 0.6]),
        planet(9, SATURN, 9.537, 0.054, [0.0434, 1.98, 1.616, 3.2]),
    ];
    let h = Heavies::new(bodies);
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let client = &ctx.client;
    let mut belt = Belt::new(client, &[], h);
    const BLOCK: usize = 100_000;
    let blocks: Vec<u64> = (0..n.div_ceil(BLOCK) as u64).collect();
    for (c, some) in blocks.chunks(CHUNK / BLOCK).enumerate() {
        let make = |b: &u64| {
            let of = made_up(*b, BLOCK, 0.6).into_iter();
            of.map(|(r, v, kind)| Asteroid::new(r, v, &now).of_kind(kind))
                .collect::<Vec<_>>()
        };
        let part: Vec<Asteroid> = std::thread::scope(|s| {
            let hands: Vec<_> = some
                .chunks(some.len().div_ceil(3))
                .map(|b| s.spawn(move || b.iter().flat_map(make).collect::<Vec<_>>()))
                .collect();
            hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        belt.add(client, &part);
        println!("chunk {c}: {} made", part.len());
    }
    std::fs::create_dir_all(dir).expect("folder");
    let mut about = String::new();
    for (year, dist) in [
        (0.0, 19.0),
        (3.4, 19.0),
        (5.0, 19.0),
        (6.2, 19.0),
        (8.0, 26.0),
        (13.0, 34.0),
    ] {
        let t = Instant::now();
        let mut steps = 0;
        while belt.heavies.years() + belt.heavies.dt() * YEAR < year {
            belt.advance(client, 1, None);
            steps += 1;
        }
        let size = (1280u32, 840u32);
        let see = Sight {
            view_proj: camera(0.72, -1.57, dist, size),
            size,
            tau: (year - belt.heavies.years()) / YEAR,
        };
        belt.draw(client, &see);
        let (image, _) = belt.image().expect("drawn");
        let bytes = client.read_one(image).expect("read");
        let ms = t.elapsed().as_secs_f64() * 1e3;
        std::fs::write(format!("{dir}/{year}.u32"), &bytes[..]).expect("write");
        about += &format!("{year} {dist} {n}");
        for m in belt.shown(see.tau) {
            about += &format!(" {:.5},{:.5},{:.5}", m.r.x * AU, m.r.y * AU, m.r.z * AU);
        }
        about += "\n";
        println!("year {year}: {steps} steps and a picture in {ms:.0} ms");
    }
    std::fs::write(format!("{dir}/about.txt"), about).expect("write");
    let all = belt.read(client);
    let count = |f: &dyn Fn(&Asteroid) -> bool| all.iter().filter(|a| f(a)).count();
    println!(
        "{n}: on orbits {}, leaving {}, about the star {}, about a planet {}, lost {}",
        count(&|a| a.in_orbit()),
        count(&|a| !a.in_orbit() && a.about_body().is_none()),
        count(&|a| a.about_body() == Some(0)),
        count(&|a| a.about_body().is_some_and(|b| b > 0)),
        count(&|a| a.lost()),
    );
}

/// From `dist` au away, `pitch` above the plane, looking at the Sun: 38 degrees
/// high.
fn camera(pitch: f64, yaw: f64, dist: f64, size: (u32, u32)) -> [f32; 16] {
    let to = Vec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        pitch.sin(),
    );
    let (eye, f) = (to * (dist / AU), -to);
    let r = Vec3::new(-yaw.sin(), yaw.cos(), 0.0);
    let u = r.cross(f);
    let up = 1.0 / 19f64.to_radians().tan();
    let across = up * size.1 as f64 / size.0 as f64;
    let mut m = [0.0f32; 16];
    let row = |m: &mut [f32; 16], i: usize, v: Vec3, s: f64| {
        let of = [v.x * s, v.y * s, v.z * s, -v.dot(eye) * s];
        for (c, x) in of.into_iter().enumerate() {
            m[c * 4 + i] = x as f32;
        }
    };
    row(&mut m, 0, r, across);
    row(&mut m, 1, u, up);
    row(&mut m, 3, f, 1.0);
    m
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, or: usize| args.get(i).map_or(or, |x| x.parse().unwrap());
    let ctx = GpuContext::new().expect("a Vulkan card");
    match args.first().map(String::as_str) {
        Some("rounding") => rounding(&ctx),
        Some("check") => check(&ctx, num(1, 20_000)),
        Some("time") => time(&ctx, num(1, 1_000_000), num(2, 5)),
        Some("long") => long(&ctx, &args[1], num(2, 1_000_000), num(3, 100_000) as f64),
        Some("outside") => outside(&ctx, &args[1], num(2, 20_000)),
        Some("picture") => picture(&ctx, &args[1], num(2, 10_000_000)),
        _ => println!("rounding | check N | time N ROUNDS | picture FOLDER N | outside FOLDER N"),
    }
}
