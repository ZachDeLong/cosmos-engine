//! Does the card round the same steps in the same way every time? (ADR-052)
//!
//! ```text
//! cargo run --release -p cosmos-gpu --example belt_rounding -- 8000 3
//! cargo run --release -p cosmos-gpu --example belt_rounding -- 4000 1 2 3 4 5 6 7 8
//! cargo run --release -p cosmos-gpu --example belt_rounding -- run 60000
//! ```
//!
//! Nothing in CubeCL or naga forbids a driver to fuse a product with a sum or to
//! change their order, and such a choice shows in what is stored after a single
//! step (`fusing_shows_in_what_is_stored`). Replays rest on it being the same
//! choice every time.
//!
//! **Repeats, then numbers of bodies.** 1 million asteroids with a star among
//! them, a few steps from the same state again and again, and the hash of what
//! comes out. For each number of bodies, for the pass that also draws, and for the
//! one that a change of the bodies starts with: each is a program of its own on
//! the card. A line `0 of 8000 otherwise` is what is wanted. If not, every other
//! result is listed with the repeats in which it came and how far it is off.
//!
//! **`run` and a number of steps.** The same run three times from one start, the
//! second time drawn, and for how many steps each was the same as the first. The
//! hash at the end is for comparing with another process.
//!
//! **Give it time.** On an RTX 5060 Ti with driver 621.47 the first other result
//! comes after some seconds: a spell of a third of a second in which the driver
//! runs another version of the program, always with the same result, and then back
//! or for good. It comes at nearly the same repeat every time. With 3,000 repeats
//! of a program that takes a millisecond one can miss it, and tests of a few
//! hundred steps never see it.
//!
//! **For another kernel** take [`What`], what is done again and again, and what is
//! hashed. Go back to the same state before each repeat, hash every word, and let
//! the state hold particles for every branch of the kernel: with 20 asteroids
//! about the star in place of 100,000 this showed nothing.
//!
//! `CUBECL_DEBUG_LOG=FILE` writes down the shaders that are sent.

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Look, Start};
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::{Belt, Sight};
use cosmos_reference::belt::{AU, Asteroid};
use cosmos_reference::belt_run::{block, heavies, start};
use std::collections::BTreeMap;
use std::time::Instant;

const N: u64 = 1_000_000;
const STEPS: usize = 4;

/// Half a Sun near the belt, the planets, and light bodies farther out, until
/// there are `bodies`.
fn begin(bodies: usize) -> Start {
    let mut s = start(1, N);
    let planets = std::mem::take(&mut s.bodies);
    let star = Body {
        id: 0,
        look: Look::NONE,
        radius: 0.0,
        gm: 0.5,
        r: Vec3::new(-2.0, -1.8, 0.8),
        v: Vec3::new(1.2, 0.5, -0.4),
    };
    let more = (3..99).map(|k| Body {
        id: k,
        look: Look::NONE,
        radius: 0.0,
        gm: 1e-5,
        r: Vec3::new(2.0 + 0.2 * k as f64, 0.5, 0.0),
        v: Vec3::new(0.0, 0.6, 0.0),
    });
    let planets = planets.into_iter().map(|b| Body { id: b.id + 1, ..b });
    s.bodies = std::iter::once(star)
        .chain(planets)
        .chain(more)
        .take(bodies)
        .collect();
    s
}

fn sight() -> Sight {
    let mut m = [0.0f32; 16];
    let s = (2.0 * AU / 60.0) as f32;
    (m[0], m[5], m[10], m[15]) = (s, s, -0.01, 1.0);
    Sight {
        view_proj: m,
        size: (640, 400),
        tau: 0.01,
    }
}

/// How `now` differs from what came out first: in how many asteroids that began
/// on an orbit and otherwise, and by how many units in the last place.
fn tell(now: &[Asteroid], was: &[Asteroid], from: &[Asteroid]) -> String {
    let differ: Vec<usize> = (0..now.len()).filter(|&i| now[i] != was[i]).collect();
    let orbits = differ.iter().filter(|&&i| from[i].in_orbit()).count();
    let mut off = [0usize; 3];
    for &i in &differ {
        for (a, b) in now[i].words.iter().zip(&was[i].words) {
            match (*a as i32).wrapping_sub(*b as i32).unsigned_abs() {
                0 => {}
                1 => off[0] += 1,
                2..=15 => off[1] += 1,
                _ => off[2] += 1,
            }
        }
    }
    format!(
        "{} asteroids, {orbits} of them on orbits; words off by 1, by 2 to 15, by more: {off:?}",
        differ.len()
    )
}

/// What is done again and again.
#[derive(Clone, Copy, Debug)]
enum What {
    Steps,
    StepsAndPicture,
    /// The pass that a change of the bodies starts with.
    Change,
}

/// A whole run of `steps` steps, three times from the same start: where it is
/// first another one.
fn runs(ctx: &GpuContext, steps: usize) {
    let client = &ctx.client;
    let begin = begin(3);
    let mut belt = Belt::new(client, &block(&begin, 0), heavies(&begin));
    let from = belt.save(client, None);
    let mut first: Vec<u64> = vec![];
    for run in 1..=3 {
        belt.restore(client, &from);
        let t = Instant::now();
        let see = (run == 2).then(sight);
        let each = || {
            belt.advance(client, 100, see.as_ref());
            belt.hash(client)
        };
        let all: Vec<u64> = std::iter::repeat_with(each).take(steps / 100).collect();
        if first.is_empty() {
            first = all.clone();
        }
        let same = all.iter().zip(&first).take_while(|(a, b)| a == b).count();
        println!(
            "run {run}: {} steps in {:.1} s, the same as the first for {}, then {}, hash {:016x}",
            100 * all.len(),
            t.elapsed().as_secs_f64(),
            100 * same,
            if same == all.len() {
                "it is over"
            } else {
                "another"
            },
            all[all.len() - 1],
        );
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("run") {
        let steps = std::env::args().nth(2).expect("how many steps");
        return runs(
            &GpuContext::new().expect("a graphics card"),
            steps.parse().expect("a number"),
        );
    }
    let mut args = std::env::args()
        .skip(1)
        .map(|a| a.parse::<usize>().expect("a number"));
    let repeats = args.next().expect("how often");
    let mut bodies: Vec<usize> = args.collect();
    if bodies.is_empty() {
        bodies = (1..=8).collect();
    }
    let ctx = GpuContext::new().expect("a graphics card");
    let client = &ctx.client;
    println!(
        "{}, {N} asteroids, {STEPS} steps, {repeats} times",
        ctx.adapter_summary()
    );
    for bodies in bodies {
        let begin = begin(bodies);
        let mut belt = Belt::new(client, &block(&begin, 0), heavies(&begin));
        // Until the star has many about it and many on their way out.
        belt.advance(client, 250, None);
        let from = belt.save(client, None);
        let all = belt.read(client);
        let count = |f: &dyn Fn(&Asteroid) -> bool| all.iter().filter(|a| f(a)).count();
        let (orbits, about) = (
            count(&|a| a.in_orbit()),
            count(&|a| a.about_body() == Some(0)),
        );
        let free = N as usize - count(&|a| a.in_orbit() || a.about_body().is_some());
        assert!(
            orbits.min(about).min(free) > 30_000,
            "every kind of step is there"
        );
        for what in [What::Steps, What::StepsAndPicture, What::Change] {
            let t = Instant::now();
            let mut first: Option<(u64, Vec<Asteroid>)> = None;
            // Every other result, and the spells in which it came: from, to.
            let mut others: BTreeMap<u64, (String, Vec<[usize; 2]>)> = BTreeMap::new();
            for repeat in 0..repeats {
                belt.restore(client, &from);
                match what {
                    What::Steps => drop(belt.advance(client, STEPS, None)),
                    What::StepsAndPicture => drop(belt.advance(client, STEPS, Some(&sight()))),
                    What::Change => belt.change_list(client, |_| {}),
                }
                let hash = belt.hash(client);
                let Some((want, was)) = &first else {
                    first = Some((hash, belt.read(client)));
                    continue;
                };
                if hash == *want {
                    continue;
                }
                let tell = || (tell(&belt.read(client), was, &all), vec![]);
                let spells = &mut others.entry(hash).or_insert_with(tell).1;
                match spells.last_mut() {
                    Some(s) if s[1] + 1 == repeat => s[1] = repeat,
                    _ => spells.push([repeat; 2]),
                }
            }
            let otherwise = others.values().flat_map(|o| &o.1).map(|s| s[1] - s[0] + 1);
            println!(
                "{bodies} bodies, {what:?}: {} of {repeats} otherwise ({orbits} on orbits, {about} about \
                 the star, {free} free), {:.0} s",
                otherwise.sum::<usize>(),
                t.elapsed().as_secs_f64()
            );
            for (hash, (how, spells)) in &others {
                println!("    {hash:016x}, repeats {spells:?}: {how}");
            }
        }
    }
}
