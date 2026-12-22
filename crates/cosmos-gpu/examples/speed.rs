//! Times versions of the large-ring kernel against each other.
//! `speed TRACERS ROUNDS TUNE...`
use cosmos_core::replay::Header;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, TUNE, View};
use cosmos_gpu::moons::MoonRing;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

/// The ring at 1080p, seen from `tilt` (0 above) at a scale of `zoom`.
fn view(tilt: f32, zoom: f32, tau: f64) -> View {
    let mut m = [0.0f32; 16];
    let c = tilt.cos();
    (m[0], m[5], m[10], m[15]) = (0.55 * zoom, 0.98 * zoom * c, -0.01, 1.0);
    View {
        view_proj: m,
        eye: [0.0, -50.0 * tilt.sin(), 50.0 * c],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (1920, 1080),
        radial: false,
        gain: 100.0,
    }
}

fn hash(words: impl Iterator<Item = u32>) -> u64 {
    words.fold(0xcbf2_9ce4_8422_2325, |h, x| {
        (h ^ x as u64).wrapping_mul(0x100_0000_01b3)
    })
}

fn main() {
    let ctx = GpuContext::new().expect("GPU");
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (n, rounds, tunes) = (a[0], a[1], &a[2..]);
    println!("{}, {n} tracers, {rounds} rounds", ctx.adapter_summary());
    let (h, sc) = Header::ring_scenario(12, n).expect("ring");
    let mut ring = MoonRing::new(&ctx, &sc, h.dt, CHUNK).expect("ring");
    drop(sc);
    ring.advance(&[400], None).unwrap();
    let start = ring.save().expect("snapshot");
    let client = ctx.client.clone();
    let sync = || cubecl::future::block_on(client.sync()).expect("sync");
    let names = ["1 step", "1 + draw", "draw", "4 + draw", "12 + draw", "1 + draw, tilted", "1 + draw, close"];
    let mut ms = vec![vec![Vec::new(); names.len()]; tunes.len()];
    let mut sums = vec![Vec::new(); tunes.len()];
    for round in 0..=rounds {
        for v in 0..tunes.len() {
            // Each version leads in turn.
            let v = (v + round as usize) % tunes.len();
            TUNE.store(tunes[v] as u32, Relaxed);
            ring.restore(&start);
            ring.advance(&[8], Some(view(0.0, 1.0, 0.0))).unwrap();
            sync();
            for k in 0..names.len() {
                let tau = 1e-4 * (k + 1) as f64;
                let t = Instant::now();
                match k {
                    0 => drop(ring.advance(&[1], None).unwrap()),
                    1 => drop(ring.advance(&[1], Some(view(0.0, 1.0, tau))).unwrap()),
                    2 => drop(ring.ring.sim.image(&client, view(0.0, 1.0, tau))),
                    3 => drop(ring.advance(&[4], Some(view(0.0, 1.0, tau))).unwrap()),
                    4 => drop(ring.advance(&[12], Some(view(0.0, 1.0, tau))).unwrap()),
                    5 => drop(ring.advance(&[1], Some(view(1.2, 1.0, tau))).unwrap()),
                    _ => drop(ring.advance(&[1], Some(view(0.6, 4.0, tau))).unwrap()),
                }
                sync();
                let t = t.elapsed().as_secs_f64() * 1e3;
                if round > 0 {
                    ms[v][k].push(t);
                } else if k > 0 {
                    let (image, _) = ring.image().unwrap();
                    let b = client.read_one(image).unwrap();
                    let two = &b[..1920 * 1080 * 8];
                    sums[v].push(hash(two.as_chunks::<4>().0.iter().map(|x| u32::from_le_bytes(*x))));
                }
            }
            if round == 0 {
                let s = ring.ring.sim.read_state(&client);
                sums[v].push(hash(s.iter().flatten().map(|x| x.to_bits())));
                sums[v].push(hash(ring.ring.sim.read_diag(&client).into_iter()));
                let same = sums[v] == sums[0];
                println!("tune {:2}: {} {:016x}", tunes[v], if same { "same bits" } else { "DIFFERS" }, sums[v][6]);
                if !same {
                    println!("{:x?}\n{:x?}", sums[v], sums[0]);
                }
            }
        }
    }
    print!("{:>8}", "tune");
    names.iter().for_each(|x| print!("{x:>18}"));
    println!();
    for (v, row) in ms.iter_mut().enumerate() {
        print!("{:8}", tunes[v]);
        for x in row {
            x.sort_by(f64::total_cmp);
            print!("{:>18}", format!("{:.2} / {:.2}", x[0], x[x.len() / 2]));
        }
        println!();
    }
}
