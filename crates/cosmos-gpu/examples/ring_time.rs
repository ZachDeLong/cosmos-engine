//! What a large ring costs the graphics card from picture to picture, by the card's
//! own clock: Saturn's ring, whole and torn, near and far, at the sizes of a window.
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example ring_time -- 50000000 [key=value ...]
//!   sizes=1600x960,2560x1440,3840x2160   rounds=24   only=torn,years
//! ```
//!
//! "draw": a picture between two steps, exact or quick (`Ring::draw_finely`). "step": a
//! picture at the end of one. The sum over the pictures and the state at the end has to
//! be the same in two builds. The pictures' sums do not depend on the time they took.

use cosmos_core::Vec3;
use cosmos_core::run4::{MoonState, TracerMethod};
use cosmos_core::scenario::RingKind;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::View;
use cosmos_gpu::loading::{self, Progress};
use cosmos_reference::moons::Moon;
use std::f64::consts::TAU;

/// The camera so far from the middle of the picture, `at`, `high` above the ring.
fn view(at: Vec3, distance: f64, high: f64, tau: f64, size: (u32, u32)) -> View {
    let ((sy, cy), (sp, cp)) = ((-0.6f64).sin_cos(), high.sin_cos());
    let back = Vec3::new(cp * cy, cp * sy, sp);
    let ahead = -back;
    let right = ahead.cross(Vec3::new(0.0, 0.0, 1.0));
    let right = right / right.norm();
    let up = right.cross(ahead);
    let eye = at + back * distance;
    let tall = 1.0 / 19f64.to_radians().tan();
    let wide = tall * f64::from(size.1) / f64::from(size.0);
    let mut m = [0.0f32; 16];
    for (k, (axis, scale)) in [(right, wide), (up, tall), (ahead, 1.0), (ahead, 1.0)]
        .into_iter()
        .enumerate()
    {
        for (l, x) in [axis.x, axis.y, axis.z].into_iter().enumerate() {
            m[4 * l + k] = (x * scale) as f32;
        }
        m[12 + k] = (-eye.dot(axis) * scale) as f32;
    }
    View {
        view_proj: m,
        eye: [eye.x, eye.y, eye.z].map(|x| x as f32),
        planet_radius: 0.3,
        moon_radius: 0.0,
        tau,
        size,
        radial: false,
        gain: 100.0,
    }
}

/// On its way inwards through the ring, or the other way round.
fn thrown(id: u32, gm: f64, turn: f64) -> Moon {
    let (s, c) = (turn * TAU).sin_cos();
    let mut m = Moon::circular(id, gm, Vec3::new(0.95 * c, 0.95 * s, 0.0), 1.0);
    m.v += m.r * (-0.28 / 0.95);
    m
}

fn part(all: &mut [f64], share: f64) -> f64 {
    all.sort_by(f64::total_cmp);
    all[((all.len() as f64 * share).ceil() as usize).clamp(1, all.len()) - 1]
}

fn hash(h: u64, words: impl Iterator<Item = u32>) -> u64 {
    words.fold(h, |h, x| (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: u64 = args[0].parse().expect("particles");
    let word = |key: &str| {
        let mut all = args[1..].iter();
        all.find_map(|s| s.strip_prefix(key)?.strip_prefix('='))
    };
    let rounds: usize = word("rounds").map_or(24, |r| r.parse().expect("a number"));
    let sizes: Vec<(u32, u32)> = word("sizes")
        .unwrap_or("1600x960,2560x1440,3840x2160")
        .split(',')
        .map(|s| {
            let (w, h) = s.split_once('x').expect("WIDTHxHEIGHT");
            (w.parse().unwrap(), h.parse().unwrap())
        })
        .collect();
    let ctx = GpuContext::new().expect("GPU");
    println!("{}, {n} particles", ctx.adapter_summary());
    let took = |work: &mut (dyn FnMut() + Send)| {
        let ((), prof) = ctx.client.profile(work, "ring").expect("profile");
        let took = cubecl::future::block_on(prof.resolve()).expect("a clock");
        took.duration().as_secs_f64() * 1e3
    };
    println!("ring,view,width,height,draw exact p50,p99,draw quick p50,p99,step p50,p99,sum");
    // Name, the moons' mass, how many, and steps since they were thrown.
    for (name, gm, moons, steps) in [
        ("whole", 0.0, 0u32, 8u64),
        ("thrown", 1e-5, 1, 60),
        ("years", 1e-5, 1, 6_000),
        ("torn", 3e-4, 1, 6_000),
        ("torn by three", 1e-4, 3, 3_000),
    ] {
        if !word("only").is_none_or(|o| o.split(',').any(|o| name.contains(o))) {
            continue;
        }
        let progress = Progress::default();
        let (_, mut ring) =
            loading::ring_of(&ctx, RingKind::Saturn, 7, n, &progress).unwrap_or_else(|_| panic!());
        let client = ctx.client.clone();
        if moons > 0 {
            ring.set_method(TracerMethod::Solid).expect("solid");
            let all: Vec<MoonState> = (0..moons)
                .map(|k| thrown(k, gm, f64::from(k) / f64::from(moons)).state())
                .collect();
            ring.start_moons(&all).expect("moons");
        }
        let mut left = steps;
        while left > 0 {
            let now = left.min(4);
            ring.advance(now).expect("advance");
            cubecl::future::block_on(client.sync()).expect("sync");
            left -= now;
        }
        let near = Vec3::new(0.62, -0.42, 0.0);
        for (place, at, distance, high) in [
            ("home", Vec3::ZERO, 1.77, 0.25),
            ("above", Vec3::ZERO, 2.7, 1.2),
            ("near", near, 0.25, 0.3),
        ] {
            for &size in &sizes {
                let mut ms = [const { Vec::new() }; 3];
                let mut sum = 0xcbf2_9ce4_8422_2325;
                for round in 0..rounds + 2 {
                    for (k, list) in ms.iter_mut().enumerate() {
                        ring.sim.draw_finely(k != 1);
                        let tau = ring.sim.dt * (0.1 + 0.8 * round as f64 / (rounds + 2) as f64);
                        let v = view(at, distance, high, tau, size);
                        let ms = took(&mut || {
                            if k == 2 {
                                ring.sim.want_image(v);
                                ring.advance(1).expect("advance");
                            }
                            ring.sim.image(&client, v).expect("a large ring");
                        });
                        // The first rounds compile the kernels.
                        if round >= 2 {
                            list.push(ms);
                        } else {
                            let image = ring.sim.image(&client, v).expect("a large ring");
                            let bytes = client.read_one(image).expect("read");
                            let words = bytes.as_chunks::<4>().0.iter();
                            sum = hash(sum, words.map(|x| u32::from_le_bytes(*x)));
                        }
                    }
                }
                let [a, b, c] = &mut ms;
                println!(
                    "{name},{place},{},{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},{sum:016x}",
                    size.0,
                    size.1,
                    part(a, 0.5),
                    part(a, 0.99),
                    part(b, 0.5),
                    part(b, 0.99),
                    part(c, 0.5),
                    part(c, 0.99),
                );
            }
        }
        println!(
            "{name}: state {:016x}, {} moons left",
            ring.sim.checksum_live(&client),
            ring.sim.moons().map_or(0, |m| m.list.len())
        );
    }
}
