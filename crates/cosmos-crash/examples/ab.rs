//! What a kept state costs on this card and how exact its gravity is, old way and new.
//!
//! `cargo run --release -p cosmos-crash --example ab -- STATE.bin ... [key=value ...]`:
//! theta=, span= (units of time for the run; 0: none), times= (rounds that are timed),
//! sample= (pieces whose pull is summed up exactly; 0: none), quick=1 (the pull leaf by
//! leaf), off=, wide=, first=, late= (`Quick`).

use cosmos_crash::crash::Heap;
use cosmos_crash::keep;
use cosmos_crash::stuff::Stuff;
use cosmos_crash::world::Piece;
use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, Quick};
use cosmos_gas::single::law::softened;
use glam::{DVec3, UVec4, Vec4};
use std::collections::HashMap;
use std::time::Instant;

/// Also the runs from before ice and tables.
fn load(path: &str) -> Result<Heap, String> {
    let all = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if all.get(..8) != Some(b"crash-01") {
        return keep::load(path);
    }
    let word = |k: usize| -> [u8; 8] { all[8 + 8 * k..16 + 8 * k].try_into().unwrap() };
    let count = [0, 1, 2, 3].map(|k| u64::from_le_bytes(word(k)) as usize);
    let list: Vec<Vec4> = bytemuck::pod_collect_to_vec(&all[48..]);
    Ok(Heap {
        pieces: (list.as_chunks::<2>().0.iter())
            .map(|p| Piece::from_card(p[0], p[1]))
            .collect(),
        iron: count[0] + count[1],
        ice: count.iter().sum(),
        one: f64::from_le_bytes(word(4)),
        theia: (count.iter().enumerate())
            .flat_map(|(k, &c)| std::iter::repeat_n(k % 2 == 1, c))
            .collect(),
        stuff: Stuff::Tillotson,
    })
}

/// The pull on some pieces, summed up over all pairs.
fn exact(place: &[Vec4], law: &Law, one: f64, some: &[usize]) -> Vec<DVec3> {
    let rock = law.rock.expect("rock");
    let weight = |i: usize| {
        if i < rock.iron as usize {
            f64::from(rock.ratio)
        } else if i >= rock.ice as usize {
            f64::from(rock.ice_ratio)
        } else {
            1.0
        }
    };
    let all: Vec<(DVec3, f64, f64)> = (place.iter().enumerate())
        .filter(|(_, p)| p.w > 0.0)
        .map(|(i, p)| {
            let h = f64::from(p.w.min(law.softest));
            (p.truncate().as_dvec3(), h, weight(i))
        })
        .collect();
    let soft = |r: f64, h: f64| {
        let q = r / h;
        if q >= 2.0 {
            1.0 / (r * r * r)
        } else {
            f64::from(softened(q as f32)) / (h * h * h)
        }
    };
    let one_of = |i: usize| {
        let (x, h) = (
            place[i].truncate().as_dvec3(),
            f64::from(place[i].w.min(law.softest)),
        );
        let mut sum = DVec3::ZERO;
        for &(y, k, w) in &all {
            let d = y - x;
            let r = d.length();
            if r > 0.0 {
                sum += d * (w * 0.5 * (soft(r, h) + soft(r, k)));
            }
        }
        sum * one * f64::from(law.pull)
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(32));
    std::thread::scope(|s| {
        let work: Vec<_> = some
            .chunks(some.len().div_ceil(threads))
            .map(|c| s.spawn(move || c.iter().map(|&i| one_of(i)).collect::<Vec<_>>()))
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    })
}

/// The pull as it is used now by the pieces whose step has just ended, by their numbers.
fn used(card: &Card, gas: &Gas) -> Vec<(usize, DVec3)> {
    let all = card.read(&[
        &gas.state,
        &gas.clock,
        &gas.weight,
        gas.trend.as_ref().unwrap_or(&gas.weight),
    ]);
    let state: Vec<UVec4> = bytemuck::pod_collect_to_vec(&all[0]);
    let now = bytemuck::pod_collect_to_vec::<u8, u32>(&all[1])[0];
    let weight: Vec<Vec4> = bytemuck::pod_collect_to_vec(&all[2]);
    let trend: Vec<Vec4> = bytemuck::pod_collect_to_vec(&all[3]);
    (state.iter().zip(weight.iter().zip(&trend)))
        .filter(|(s, _)| s.x == now)
        .map(|(s, (w, t))| {
            let mut a = w.truncate().as_dvec3();
            if gas.trend.is_some() {
                a += t.truncate().as_dvec3() * gas.time(now - w.w.to_bits());
            }
            (s.z as usize, a)
        })
        .collect()
}

/// A line on how far pulls are from what they should be.
fn told(some: &[(DVec3, DVec3)]) -> String {
    let (mut net, mut all) = (DVec3::ZERO, 0.0);
    let mut off: Vec<f64> = (some.iter())
        .map(|(own, want)| {
            net += own - want;
            all += want.length();
            (own - want).length() / want.length()
        })
        .collect();
    off.sort_by(f64::total_cmp);
    let n = off.len();
    format!(
        "half {:.2e}, rms {:.2e}, 99% {:.2e}, 99.9% {:.2e}, most {:.2e}, net {:.1e}",
        off[n / 2],
        (off.iter().map(|o| o * o).sum::<f64>() / n as f64).sqrt(),
        off[n * 99 / 100],
        off[n * 999 / 1000],
        off[n - 1],
        net.length() / all
    )
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = (args.iter())
        .filter_map(|a| a.split_once('='))
        .map(|(k, v)| (k, v.parse().expect("a number")))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let card = Card::new()?;
    println!("{}", card.adapter.get_info().name);
    for path in args.iter().filter(|a| !a.contains('=')) {
        let heap = load(path)?;
        let law = Law {
            theta: key("theta", 0.5) as f32,
            quick: (key("quick", 0.0) > 0.5).then(|| Quick {
                off: key("off", 3e-3) as f32,
                wide: key("wide", 5e-3) as f32,
                first: key("first", 0.4) as f32,
                late: key("late", 0.0) as f32,
            }),
            ..heap.law()
        };
        println!(
            "{path}: {} pieces, theta {}, {:?}",
            heap.pieces.len(),
            law.theta,
            law.quick
        );
        // Without pressure what moves a piece is the pull alone, and all end each step.
        let still = Law {
            pressure: false,
            // So short that nothing moves.
            longest: 1e-9,
            ..law
        };
        let gas: Gas = heap.gas_by(&card, still);
        gas.go(&card, 1);
        if key("order", 0.0) > 0.5 {
            let all = card.read(&[&gas.state, &gas.place]);
            let state: Vec<UVec4> = bytemuck::pod_collect_to_vec(&all[0]);
            let place: Vec<Vec4> = bytemuck::pod_collect_to_vec(&all[1]);
            let mut there = vec![0u32; state.len()];
            state.iter().for_each(|s| there[s.z as usize] += 1);
            let odd = there.iter().filter(|t| **t != 1).count();
            let gaps = place
                .windows(2)
                .map(|p| (p[1] - p[0]).truncate().length() / p[0].w);
            let gap = gaps.map(f64::from).sum::<f64>() / place.len() as f64;
            println!("  {odd} numbers not there once, next ones {gap:.3} reaches apart");
        }
        let sample = key("sample", 4096.0) as usize;
        if sample > 0 {
            let now = gas.now(&card);
            let alive: Vec<usize> = now.alive().collect();
            let some: Vec<usize> = (alive.iter().copied())
                .step_by((alive.len() / sample).max(1))
                .collect();
            let want = exact(&now.place, &law, heap.one, &some);
            let pairs: Vec<_> = (some.iter().zip(&want))
                .map(|(&i, w)| (now.push[i].truncate().as_dvec3(), *w))
                .collect();
            println!("  pull off by: {}; full {}", told(&pairs), now.full);
        }
        // A card that had nothing to do is slow at first.
        let warm = |gas: &Gas| {
            let began = Instant::now();
            while began.elapsed().as_secs_f64() < 1.0 {
                gas.timed(&card, 16);
            }
        };
        let times = key("times", 64.0) as u32;
        if times > 0 {
            warm(&gas);
            let t = gas.timed(&card, times);
            let all: f64 = t.iter().take(8).map(|t| t.1).sum();
            let line: Vec<String> = t.iter().map(|(n, t)| format!("{n} {t:.3}")).collect();
            println!("  all awake, ms a round: {all:.3} = {}", line.join(", "));
        }
        let span = key("span", 0.1);
        if span > 0.0 {
            let still = gas;
            let gas = heap.gas_by(&card, law);
            warm(&still);
            // What is new settles first.
            gas.until(&card, 0.02, 16);
            let from = gas.now(&card);
            let began = Instant::now();
            let rounds = gas.until(&card, from.time + span, 16);
            let took = began.elapsed().as_secs_f64();
            let now = gas.now(&card);
            println!(
                "  run: {took:.3} s for {:.4} of time, {rounds} rounds, {:.3} ms a round, {:.4} s for 0.1; full {}",
                now.time - from.time,
                took * 1e3 / f64::from(rounds),
                took * 0.1 / (now.time - from.time),
                now.full
            );
            // The same number: the same places and speeds to the last bit.
            let mark = [&now.place, &now.speed, &now.push]
                .into_iter()
                .flat_map(|b| bytemuck::cast_slice::<Vec4, u64>(b))
                .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                    (h ^ b).wrapping_mul(0x100_0000_01b3).rotate_left(17)
                });
            println!("  mark {mark:016x}");
            if sample > 0 {
                let used = used(&card, &gas);
                let some: Vec<_> = (used.iter().step_by((used.len() / sample).max(1))).collect();
                let which: Vec<usize> = some.iter().map(|u| u.0).collect();
                let want = exact(&now.place, &law, heap.one, &which);
                let pairs: Vec<_> = some.iter().zip(want).map(|(u, w)| (u.1, w)).collect();
                println!(
                    "  in it {} ended a step, pull off by: {}",
                    used.len(),
                    told(&pairs)
                );
            }
            let t = gas.timed(&card, 64);
            let line: Vec<String> = t.iter().map(|(n, t)| format!("{n} {t:.3}")).collect();
            println!("  ms a round in it: {}", line.join(", "));
        }
    }
    Ok(())
}
