//! The crash against what is known: `cargo test --release -p cosmos-crash` (it needs a
//! card). The slow ones: `-- --ignored`. What each must hold was written down before it was
//! judged (`research/notes/moon-crash.md`, and `planet-crash.md` for any two worlds).

use cosmos_crash::crash::{CLASSIC, Case, HEAD_ON, Heap, Worlds};
use cosmos_crash::outcome::{End, Outcome, verdict};
use cosmos_crash::rules::Pair;
use cosmos_crash::stuff::{Made, Stuff};
use cosmos_crash::tally::{Kept, MOON, Tally};
use cosmos_crash::world::{HOUR, KMS, Piece, Recipe, World};
use cosmos_gas::card::Card;
use cosmos_gas::double::rock::{DENSE, EARTH, HEAT, IRON, OLIVINE, cold, tillotson};
use cosmos_gas::gas::{Law, Now};
use cosmos_gas::star::crystal;
use glam::DVec3;
use std::sync::{Mutex, MutexGuard};

/// One at a time on the card.
static CARD: Mutex<()> = Mutex::new(());
fn alone() -> MutexGuard<'static, ()> {
    CARD.lock().unwrap_or_else(|e| e.into_inner())
}

fn off(is: f64, should: f64) -> f64 {
    100.0 * (is / should - 1.0)
}

/// The speed of sound is what the pressure says, everywhere.
#[test]
fn sound_follows_from_pressure() {
    for m in [IRON, OLIVINE] {
        for e in [0.05, 0.2, 0.6, 0.9, 0.99, 1.01, 1.5, 2.5] {
            for u in [0.2, 0.9, 1.1, 3.0, 6.0, 20.0, 100.0] {
                let (rho, u) = (e * m.rho0, u * m.boils);
                let (p, c2) = tillotson(&m, rho, u);
                let (h, k) = (1e-5 * rho, 1e-5 * u);
                let by_rho =
                    (tillotson(&m, rho + h, u).0 - tillotson(&m, rho - h, u).0) / (2.0 * h);
                let by_u = (tillotson(&m, rho, u + k).0 - tillotson(&m, rho, u - k).0) / (2.0 * k);
                let own = by_rho + p / (rho * rho) * by_u;
                assert!(
                    (own - c2).abs() < 1e-3 * (own.abs() + m.one / m.rho0),
                    "at {e} and {u}: {own} and {c2}"
                );
            }
        }
    }
}

/// The heat of cold matter under pressure against its integral.
#[test]
fn cold_heat() {
    for (m, most) in [(IRON, 2.1), (OLIVINE, 1.8)] {
        let mut u = 0.0;
        let n = 20_000;
        let h = (most - 1.0) * m.rho0 / f64::from(n);
        for k in 0..n {
            let rho = m.rho0 + (f64::from(k) + 0.5) * h;
            u += h * tillotson(&m, rho, u).0 / (rho * rho);
        }
        let own = cold(&m, most * m.rho0);
        println!("cold heat: {:+.1}%", off(own, u));
        assert!(off(own, u).abs() < 4.0, "{own} for {u}");
    }
}

/// 1b, second part: the same numbers from `tests/planet.py`.
#[test]
fn worlds_as_from_another_program() {
    for (mass, radius, middle) in [(0.887, 0.97873, 373.08), (0.133, 0.55021, 68.498)] {
        let w = World::new(&Recipe::new(mass, 0.3, 0.0), Stuff::Tillotson);
        let gpa = w.table[0][3] * 1444.81;
        println!(
            "{mass}: radius {:+.3}%, pressure {:+.2}%",
            off(w.radius, radius),
            off(gpa, middle)
        );
        assert!(off(w.radius, radius).abs() < 0.2);
        assert!(off(gpa, middle).abs() < 1.0);
    }
}

/// 1a, 1b, 1c.
#[test]
fn a_world_alone_stays_at_rest() {
    let _one = alone();
    let card = Card::new().unwrap();
    let mut worlds = Worlds::new(&CLASSIC, 100_000);
    worlds.calm(&card, 12.0);
    for (world, heap) in [&worlds.earth, &worlds.theia]
        .into_iter()
        .zip(&mut worlds.heaps)
    {
        let gas = heap.gas(&card);
        let half = |h: &Heap| {
            let mut r: Vec<f64> = h.pieces.iter().map(|p| p.x.length()).collect();
            r.sort_by(f64::total_cmp);
            r[r.len() / 2]
        };
        let (before, first) = (Kept::of(heap), half(heap));
        gas.until(&card, 20.0, 32);
        let now = gas.now(&card);
        assert_eq!(now.full, 0);
        heap.take(&card, &gas);
        let after = Kept::of(heap);
        let energy = 100.0 * (after.energy() - before.energy()) / before.heat;
        println!(
            "energy {energy:+.3}% of the heat, half radius {:+.3}%",
            off(half(heap), first)
        );
        assert!(energy.abs() < 1.0);
        assert!(off(half(heap), first).abs() < 0.5);

        let (x, _) = heap.middle(|_| true);
        let mut all: Vec<(f64, f64, f64)> = (heap.pieces.iter().enumerate())
            .map(|(i, p)| {
                let ratio = heap.stuff.ratio(heap.made(i));
                (p.x.distance(x), f64::from(now.dense[i].x) * ratio, p.h)
            })
            .collect();
        // Each against the solution at its own place. Pieces of one material may lie a
        // little beyond the edge: they are compared with what is theirs.
        let edge = world.core;
        let should = |i: usize, r: f64| {
            let r = if i < heap.iron {
                r.min(edge - 1e-3)
            } else {
                r.max(edge + 1e-3)
            };
            world.at(r)[1]
        };
        let mut near = [(0.0, 0u32); 2];
        for (i, a) in all.iter_mut().enumerate() {
            a.1 /= should(i, a.0);
            if (a.0 - edge).abs() < a.2 {
                let n = &mut near[usize::from(i >= heap.iron)];
                n.0 += a.1;
                n.1 += 1;
            }
        }
        for (name, (sum, n)) in ["iron", "rock"].iter().zip(near) {
            let own = off(sum / f64::from(n), 1.0);
            println!("  {name} at the core's edge {own:+.2}% ({n} pieces)");
            assert!(own.abs() < 3.0);
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for k in 0..16 {
            let part = &all[all.len() * k / 16..all.len() * (k + 1) / 16];
            let own = off(
                part.iter().map(|a| a.1).sum::<f64>() / part.len() as f64,
                1.0,
            );
            println!("  {:.3}: density {own:+.2}%", part[part.len() / 2].0);
            assert!(
                own.abs() < if k < 14 { 2.0 } else { 5.0 },
                "layer {k}: {own}%"
            );
        }
    }
}

/// Where a shock is that runs away from x = 0 into matter of the speed `v`: where half of
/// that speed is left.
fn front(now: &Now, v: f64) -> f64 {
    const WIDE: f64 = 0.02;
    let mut bins = [[0.0; 2]; 50];
    for (x, s) in now.place.iter().zip(&now.speed) {
        if x.y.abs() < 0.2
            && x.z.abs() < 0.2
            && let Some(b) = bins.get_mut((f64::from(x.x.abs()) / WIDE) as usize)
        {
            b[0] += 1.0;
            b[1] += f64::from(s.x.abs());
        }
    }
    let of = |k: usize| bins[k][1] / bins[k][0].max(1.0);
    for k in 1..bins.len() {
        if of(k - 1) < 0.5 * v && of(k) >= 0.5 * v {
            let f = (0.5 * v - of(k - 1)) / (of(k) - of(k - 1));
            return (k as f64 - 0.5 + f) * WIDE;
        }
    }
    f64::NAN
}

/// 1d. Two blocks of the same material run into each other, for all materials, against the
/// solution of `cosmos_rock::shock::Hit`.
#[test]
fn shocks_in_iron_rock_and_ice() {
    let _one = alone();
    // Pieces in a unit of volume.
    let many = std::env::var("PIECES").map_or(1.8e5, |n| n.parse().unwrap());
    let card = Card::new().unwrap();
    let (mut worst, mut ahead): (f64, f64) = (0.0, 0.0);
    for made in Made::ALL {
        let kelvin = if made == Made::Ice { 200.0 } else { 300.0 };
        let rest = made.matter().rest_at(kelvin, 1e5);
        for km in [4.0, 8.0] {
            let v = km / KMS;
            let m = made.matter();
            let moving = |v: f64| cosmos_rock::shock::Block {
                v: v * 1000.0,
                ..rest
            };
            let hit = cosmos_rock::shock::Hit::new(m, moving(km), m, moving(-km));
            let behind = hit.inner[1];
            // Against the matter in front of it.
            let fast = hit.shocks[1] / 1000.0 / KMS + v;
            let (rho0, rho) = (rest.rho / DENSE, behind.rho / DENSE);
            let (p, heat) = (behind.p / DENSE / HEAT, behind.u / HEAT);
            let (long, wide) = (1.0, 0.95);
            let places = crystal(DVec3::new(long, wide, wide), many);
            let each = 8.0 * long * wide * wide / places.len() as f64;
            let h = 1.2 * each.cbrt();
            let ratio = Stuff::Tables.ratio(made);
            let all = places.len();
            let heap = Heap {
                iron: if made == Made::Iron { all } else { 0 },
                ice: if made == Made::Ice { 0 } else { all },
                theia: vec![false; all],
                pieces: (places.iter())
                    .map(|&x| Piece {
                        x,
                        v: DVec3::X * if x.x > 0.0 { -v } else { v },
                        u: rest.u / HEAT,
                        h,
                    })
                    .collect(),
                one: rho0 * each / ratio,
                stuff: Stuff::Tables,
            };
            let gas = heap.gas_by(
                &card,
                Law {
                    pull: 0.0,
                    ..heap.law()
                },
            );
            // Where the shock is halfway, and when it has come half as far as the block then
            // is long: its speed lies between the two.
            gas.until(&card, 0.25 / fast, 4);
            let early = gas.now(&card);
            let before = front(&early, v);
            gas.until(&card, 0.5 / fast, 4);
            let now = gas.now(&card);
            assert_eq!(now.full, 0);
            let t = now.time;
            let way = (fast - v) * t;
            let mut bins = vec![[0.0; 5]; 50];
            for i in 0..places.len() {
                let x = now.place[i];
                if x.y.abs() > 0.2 || x.z.abs() > 0.2 {
                    continue;
                }
                let k = (f64::from(x.x.abs()) / 0.02) as usize;
                if let Some(b) = bins.get_mut(k) {
                    let d = now.dense[i];
                    let own = [
                        1.0,
                        f64::from(d.x) * ratio,
                        f64::from(d.z * d.x),
                        f64::from(now.speed[i].w),
                        f64::from(now.speed[i].x.abs()),
                    ];
                    for (a, b) in b.iter_mut().zip(own) {
                        *a += b;
                    }
                }
            }
            // Away from the place where they met, whose heat is a known fault of all such
            // codes, and from the shock itself.
            let mut sum = [0.0; 5];
            for (k, b) in bins.iter().enumerate() {
                let x = (k as f64 + 0.5) * 0.02;
                if x > 0.35 * way && x < 0.8 * way {
                    for (a, b) in sum.iter_mut().zip(b) {
                        *a += b;
                    }
                }
            }
            let at = front(&now, v);
            assert!(at.is_finite() && before.is_finite());
            let speed = (at - before) / (t - early.time);
            let got = [1, 2, 3].map(|k| sum[k] / sum[0]);
            let place = off(at, way);
            // Smoothed shocks run ahead by about the width over which they are smoothed, and
            // no more: that shrinks with more pieces.
            ahead = ahead.max((at - way).abs() / each.cbrt());
            let off = [
                off(got[0], rho),
                off(got[1], p),
                off(got[2], heat),
                off(speed, fast - v),
            ];
            println!(
                "{made:?}, {km} km/s: {:.0} GPa, density {:+.2}%, pressure {:+.2}%, heat {:+.2}%, speed of the shock {:+.2}%, its place {:+.2}% ({way:.3}, {} pieces)",
                p * 1444.81,
                off[0],
                off[1],
                off[2],
                off[3],
                place,
                places.len()
            );
            worst = off.iter().fold(worst, |a, o| a.max(o.abs()));
        }
    }
    assert!(worst < 3.0, "{worst:.2}% off");
    assert!(
        ahead < 1.2,
        "{ahead:.2} of the way between two pieces ahead"
    );
}

/// 2 and 3, with 100,000 pieces, and the head-on blow of 4. The bounds are those written
/// down before the runs. See `research/notes/planet-crash.md`.
#[test]
#[ignore = "takes some minutes, and fails at its last line: a known miss by a point"]
fn the_classic_crash() {
    let _one = alone();
    let card = Card::new().unwrap();
    let mut worlds = Worlds::new(&CLASSIC, 100_000);
    worlds.calm(&card, 12.0);
    let run = |case| {
        let (mut heap, before) = worlds.meet(case);
        let gas = heap.gas(&card);
        let first = Kept::of(&heap);
        gas.until(&card, before + 24.0 * HOUR, 32);
        assert_eq!(gas.now(&card).full, 0);
        heap.take(&card, &gas);
        let last = Kept::of(&heap);
        let energy = 100.0 * (last.energy() - first.energy()) / first.motion;
        (Tally::of(&heap), energy, off(last.turn.z, first.turn.z))
    };
    let (a, energy, turn) = run(&CLASSIC);
    println!(
        "{:?}, energy {energy:+.2}%, turn {turn:+.3}%",
        Tally {
            place: vec![],
            ..a.clone()
        }
    );
    assert!(energy.abs() < 2.0 && turn.abs() < 0.5);
    let share = |x: f64| x / a.disc;
    assert!((0.9..2.0).contains(&(a.disc / MOON)));
    assert!(share(a.disc_iron) < 0.1);
    assert!((0.2..1.1).contains(&(a.lost / MOON)));
    assert!((1.05..1.25).contains(&a.turn));
    assert!((4.0..5.5).contains(&a.day));
    let (b, _, _) = run(&HEAD_ON);
    println!("head-on: {:.3} Moons", b.disc / MOON);
    assert!(b.disc < 0.1 * a.disc);
    // Last, for it is a known miss: 58.6 to 59.9% with the rock of the tables. The bound stays.
    assert!((0.60..0.92).contains(&share(a.disc_theia)));
}

/// The published rules, with numbers that the papers give.
#[test]
fn rules_as_published() {
    // Genda et al. 2012, in their text: 1:1 at 30, 45 and 60 degrees part at 1.37 to 1.39,
    // 1.19 and 1.09 to 1.11, 4:1 at 30 degrees at 1.53 to 1.57.
    for (m, angle, parts) in [
        ([0.5, 0.5], 30.0, 1.38),
        ([0.5, 0.5], 45.0, 1.19),
        ([0.5, 0.5], 60.0, 1.10),
        ([0.8, 0.2], 30.0, 1.55),
    ] {
        let own = Pair::new(m, [0.8, 0.8], angle).parts();
        println!("{m:?} at {angle}: {own:.3}, {parts}");
        assert!((own - parts).abs() < 0.04);
    }
    // At the energy that halves, half is left. Marcus et al. 2009 say that their planets need
    // less than their own formula says, but not less than half of it; the later fit to
    // planets of Leinhardt and Stewart lies lower still.
    let pair = Pair::new([5.0, 2.5], [1.55, 1.27], 0.0);
    assert!((pair.largest(pair.speed(1.0)) - 0.5).abs() < 1e-9);
    let two = pair.halves() / pair.halves_by_marcus();
    println!("Leinhardt and Stewart over Marcus: {two:.2}");
    assert!((0.3..1.0).contains(&two));
}

/// Worlds that turn hold their day, and stay in one piece.
#[test]
fn a_world_that_turns() {
    let _one = alone();
    let card = Card::new().unwrap();
    let turning = Recipe {
        day: 5.0,
        ..Recipe::new(1.0, 0.32, 0.0)
    };
    let icy = Recipe {
        day: -8.0,
        ..Recipe::new(0.3, 0.1, 0.45)
    };
    let mut worlds = Worlds::of(&[turning, icy], 40_000, Stuff::Tables);
    worlds.calm(&card, 6.0);
    for (w, h) in [&worlds.earth, &worlds.theia]
        .into_iter()
        .zip(&worlds.heaps)
    {
        let gas = h.gas(&card);
        gas.until(&card, 6.0, 32);
        let mut own = h.clone();
        own.take(&card, &gas);
        let (mut turn, mut lever, mut wide, mut high) = (0.0, 0.0, 0.0f64, 0.0f64);
        for (i, p) in own.pieces.iter().enumerate() {
            turn += own.mass(i) * p.x.cross(p.v).z;
            lever += own.mass(i) * p.x.truncate().length_squared();
            wide = wide.max(p.x.truncate().length());
            high = high.max(p.x.z.abs());
        }
        let is = turn / lever;
        println!(
            "turns {:+.2}% off, {:.4} wide and {:.4} high; still {:.4}",
            off(is, w.spin()),
            wide,
            high,
            w.radius
        );
        assert!(off(is, w.spin()).abs() < 3.0);
        assert!(wide < 1.25 * w.radius && high < wide);
        let all = Outcome::of(&own, 20);
        assert_eq!(all.rests.len(), 1);
        assert!(all.free() < 1e-3 * all.total);
    }
}

/// Two moons of 115 km come to rest: far from the middle their pieces could not
/// (`research/notes/strength.md`).
#[test]
fn a_small_moon_lies_still() {
    let _one = alone();
    let card = Card::new().unwrap();
    let moon = Recipe::new(2.1e19 / EARTH, 0.0, 0.0);
    let mut worlds = Worlds::of(&[moon; 2], 24_000, Stuff::Tables);
    worlds.calm(&card, 6.0);
    let heap = &mut worlds.heaps[0];
    let gas = heap.gas(&card);
    gas.until(&card, HOUR, 32);
    heap.take(&card, &gas);
    let (_, v) = heap.middle(|_| true);
    let many = heap.pieces.len() as f64;
    let fast = heap.pieces.iter().map(|p| p.v.distance_squared(v));
    let own = 100.0 * (fast.sum::<f64>() / many).sqrt() / worlds.earth.escape();
    println!("pieces move at {own:.2}% of the escape speed");
    assert!(own < 1.0);
}

/// The sentence at the end: a slow blow merges, a fast grazing one does not.
#[test]
fn how_it_ends() {
    let _one = alone();
    let card = Card::new().unwrap();
    let case = Case {
        worlds: [Recipe::new(0.5, 0.3, 0.0), Recipe::new(0.3, 0.3, 0.0)],
        before: 100.0,
        apart: 1.5,
        ..HEAD_ON
    };
    let mut worlds = Worlds::new(&case, 20_000);
    worlds.calm(&card, 4.0);
    for (angle, speed, end) in [(10.0, 1.0, End::Merged), (60.0, 1.6, End::FlewOn)] {
        let case = Case {
            angle,
            speed,
            ..case
        };
        let (mut heap, before) = worlds.meet(&case);
        let gas = heap.gas(&card);
        gas.until(&card, before + 5.0 * HOUR, 32);
        heap.take(&card, &gas);
        let v = verdict(&heap, &worlds);
        println!("{angle} degrees, {speed}: {}", v.words);
        assert_eq!(v.end, end);
    }
}
