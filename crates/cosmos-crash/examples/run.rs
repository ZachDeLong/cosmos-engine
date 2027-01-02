//! A crash without a picture, with what must stay and what came of it.
//!
//! `cargo run --release -p cosmos-crash --example run -- OUT [key=value ...]`: OUT is a
//! folder for the states. case=classic, head, graze; or two worlds: m=1,0.5 (masses),
//! iron=0.3,0.3 ice=0,0 hot=0,0 day=0,0 cool=100,100 (kelvin on top of ice and rock).
//! link= (km: what is closer hangs together, for the line LINKED). angle=, speed= (over that of a fall together), or
//! far= (km/s when still far away), or
//! cr= (over the speed at which grazing worlds part, by Genda et al. 2012), or q= (energy
//! over that which halves them, by Leinhardt and Stewart 2012). stuff=old: Tillotson.
//! pieces=, hours= (from the touch on), every= (hours between two reports), calm= (units of
//! time); theta=, courant=, alpha=, fine=0 (no quadrupoles), quick=1 (the pull leaf by leaf; or the
//! share of it that may be left out), late= (by which share it may be off because it is old), fade=1 (the switch for
//! friction), strong=1 (rock and ice hold shear; none: the kernels for that, but nothing is
//! held), apart= (how far away they begin, over the touch), fades=0, turned= (degrees by which the smaller world is turned first);
//! from= (goes on from the state in OUT of so many hours), limit= (stops after so many
//! minutes, at the next report); start=1 only keeps the state at the start, for `kept`;
//! states=0 keeps none but the last.

use cosmos_crash::crash::{CLASSIC, Case, GRAZING, HEAD_ON, Worlds};
use cosmos_crash::keep;
use cosmos_crash::outcome::verdict;
use cosmos_crash::rules::{self, Pair};
use cosmos_crash::stuff::{Stuff, strength};
use cosmos_crash::tally::{Kept, MOON, ROCHE, TODAY, Tally, lumps, reach};
use cosmos_crash::world::{HOUR, KMS, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::gas::{Fade, Grip, Law, Quick, Solid, Two};
use std::collections::HashMap;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    let key = |k: &str, own: f64| keys.get(k).map_or(own, |v| v.parse().expect("a number"));
    let mut case = match keys.get("case").copied().unwrap_or("classic") {
        "head" => HEAD_ON,
        "graze" => GRAZING,
        _ => CLASSIC,
    };
    let two = |k: &str| -> Option<[f64; 2]> {
        let (a, b) = keys.get(k)?.split_once(',')?;
        Some([a.parse().ok()?, b.parse().ok()?])
    };
    if let Some(m) = two("m") {
        let (iron, ice) = (
            two("iron").unwrap_or([0.3; 2]),
            two("ice").unwrap_or([0.0; 2]),
        );
        let (hot, day) = (
            two("hot").unwrap_or([0.0; 2]),
            two("day").unwrap_or([0.0; 2]),
        );
        case = Case {
            worlds: [0, 1].map(|k| Recipe {
                hot: hot[k] > 0.5,
                day: day[k],
                cool: two("cool").map(|c| c[k]),
                ..Recipe::new(m[k], iron[k], ice[k])
            }),
            before: 100.0,
            apart: 2.8,
            ..case
        };
    }
    case.angle = key("angle", case.angle);
    case.apart = key("apart", case.apart);
    let stuff = if keys.get("stuff") == Some(&"old") {
        Stuff::Tillotson
    } else {
        Stuff::Tables
    };
    let many = key("pieces", 1e5) as usize;
    let card = Card::new()?;
    println!("{}", card.adapter.get_info().name);
    let began = Instant::now();
    let mut worlds = Worlds::of(&case.worlds, many, stuff);
    let pair = Pair::new(
        [worlds.earth.mass, worlds.theia.mass],
        [worlds.earth.radius, worlds.theia.radius],
        case.angle,
    );
    case.speed = key("speed", case.speed);
    if keys.contains_key("far") {
        case.speed = (1.0 + (key("far", 0.0) / KMS / worlds.falling()).powi(2)).sqrt();
    }
    if keys.contains_key("cr") {
        case.speed = key("cr", 1.0) * pair.parts();
    }
    if keys.contains_key("q") {
        case.speed = pair.speed(key("q", 1.0));
    }
    // At rest already?
    let text: String = format!("{:?}{stuff:?}{many}", case.worlds);
    let mark = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    });
    let path = |k: usize| format!("{out}/../rest-{mark:016x}-{k}.bin");
    match (keep::load(&path(0)), keep::load(&path(1))) {
        (Ok(a), Ok(b)) => worlds.heaps = [a, b],
        _ => {
            worlds.calm(&card, key("calm", 12.0));
            for (k, h) in worlds.heaps.iter().enumerate() {
                keep::save(&path(k), h)?;
            }
        }
    }
    let turned = glam::DQuat::from_rotation_z(key("turned", 0.0).to_radians());
    for p in &mut worlds.heaps[1].pieces {
        p.x = turned * p.x;
        p.v = turned * p.v;
    }
    let (mut heap, before) = worlds.meet(&case);
    let own = heap.law();
    let solid = match keys.get("strong").copied().unwrap_or("0") {
        "0" => None,
        "none" => Some(Solid {
            grips: [Grip::NONE; 3],
            ..strength()
        }),
        _ => Some(strength()),
    };
    let law = Law {
        solid,
        theta: key("theta", f64::from(own.theta)) as f32,
        courant: key("courant", f64::from(own.courant)) as f32,
        alpha: key("alpha", f64::from(own.alpha)) as f32,
        beta: 2.0 * key("alpha", f64::from(own.alpha)) as f32,
        fine: key("fine", 1.0) > 0.5,
        quick: match key("quick", 0.0) {
            0.0 => None,
            1.0 => Some(Quick {
                late: key("late", 0.0) as f32,
                ..Quick::default()
            }),
            off => Some(Quick {
                off: off as f32,
                late: key("late", 0.0) as f32,
                ..Quick::default()
            }),
        },
        fade: (key("fade", 0.0) > 0.5).then_some(Fade::PAPER),
        rock: own.rock.map(|r| Two {
            fades: key("fades", 1.0) > 0.5,
            ..r
        }),
        ..own
    };
    // What was there at first, also for a run that goes on.
    let start = heap.clone();
    if keys.contains_key("start") {
        return keep::save(&format!("{out}/start.bin"), &start);
    }
    let from = keys.get("from").map(|_| key("from", 0.0));
    if let Some(hours) = from {
        heap = keep::load(&format!("{out}/{hours:05.1}.bin"))?;
        assert_eq!(heap.pieces.len(), start.pieces.len());
    }
    let since = from.map_or(0.0, |h| before + h * HOUR);
    let gas = heap.gas_by(&card, law);
    // Every piece with every other takes minutes with a million: `kept` does that later.
    let large = heap.pieces.len() > 220_000;
    // No work of more than a second for the card at once.
    let each = key("each", if large { 4.0 } else { 32.0 }) as u32;
    let kept = |heap: &cosmos_crash::crash::Heap| {
        if large {
            Kept::without_weight(heap)
        } else {
            Kept::of(heap)
        }
    };
    let first = kept(&start);
    println!(
        "{case:?}\n{stuff:?}, {} pieces, {} iron, {} ice; ready after {:.0} s; L {:.3} of today's; b = {:.3}; radii {:.4} {:.4}; {:.2} km/s",
        gas.count,
        heap.iron,
        heap.pieces.len() - heap.ice,
        began.elapsed().as_secs_f64(),
        first.turn.z / TODAY,
        case.angle.to_radians().sin(),
        worlds.earth.radius,
        worlds.theia.radius,
        case.speed * worlds.falling() * KMS,
    );
    let q = pair.energy(case.speed * pair.escape()) / pair.halves();
    println!(
        "RULES grazes {} | parts at {:.3} | q {q:.3} (Marcus {:.3}) | {:?}, largest {:.3} | iron {:.3} dry {:.3}",
        pair.grazes(),
        pair.parts(),
        pair.energy(case.speed * pair.escape()) / pair.halves_by_marcus(),
        pair.regime(case.speed),
        pair.largest(case.speed),
        rules::iron(q),
        rules::dry(q),
    );
    println!(
        "hours | energy off (of the blow) heat | L off | planet  disc/Moon iron% theia% | beyond Roche, iron% | gone/Moon | L disc, all | day h | largest lumps beyond Roche: mass/Moon @ distance iron%"
    );
    // The blow: all that moves, seen from the middle, when they touch.
    let blow = first.motion.max(1e-9);
    let both = worlds.earth.mass + worlds.theia.mass;
    let graze = worlds.earth.mass * worlds.theia.mass / both
        * worlds.touch()
        * (case.speed * worlds.falling());
    let every = key("every", 2.0);
    let mut next = from.map_or(0.0, |h| h + every);
    let mut rounds = 0;
    let hours = key("hours", 24.0);
    let limit = 60.0 * key("limit", 1e6);
    let began = Instant::now();
    loop {
        let t = before + next * HOUR;
        rounds += gas.until(&card, t - since, each);
        let now = gas.now(&card);
        if now.full > 0 {
            println!("!! {} lists were full", now.full);
        }
        heap.take_from(&now);
        let done = next + every > hours + 1e-6 || began.elapsed().as_secs_f64() > limit;
        if done || key("states", 1.0) > 0.5 {
            keep::save(&format!("{out}/{next:05.1}.bin"), &heap)?;
        }
        let e = kept(&heap);
        let energy = if large { f64::NAN } else { e.energy() };
        let v = verdict(&heap, &worlds);
        let a = if case.worlds == CLASSIC.worlds && case.speed <= 1.0 {
            Tally::of(&heap)
        } else {
            v.tally.clone()
        };
        let mut text = String::new();
        for l in lumps(&heap, 1.5 * (heap.one / 0.15).cbrt(), 20) {
            let r = l.x.distance(a.middle);
            if r > ROCHE && l.mass > 0.02 * MOON {
                text += &format!("{:.2} @ {r:.1} {:.0}%  ", l.mass / MOON, 100.0 * l.iron);
            }
            if text.len() > 60 {
                break;
            }
        }
        println!(
            "{next:5.1} | {:+.3}% {:.4} | {:+.4}% | {:.4}  {:.2} {:.1} {:.1} | {:.2} {:.1} | {:.2} | {:.3} {:.3} | {:.2} | {text}",
            100.0 * (energy - first.energy()) / blow,
            e.heat,
            100.0
                * (e.turn.z / first.turn.z.abs().max(1e-3)
                    - first.turn.z / first.turn.z.abs().max(1e-3)),
            a.planet,
            a.disc / MOON,
            100.0 * a.disc_iron / a.disc.max(1e-12),
            100.0 * a.disc_theia / a.disc.max(1e-12),
            a.far / MOON,
            100.0 * a.far_iron / a.far.max(1e-12),
            a.lost / MOON,
            a.disc_turn,
            a.turn,
            a.day,
        );
        let all = v.outcome.total;
        print!("  RESTS free {:.4}", v.outcome.free() / all);
        for r in v.outcome.rests.iter().take(4) {
            print!(
                " | {:.4} (lump {:.4}) iron {:.3} ice {:.3} theia {:.2}",
                r.mass / all,
                r.lump / all,
                r.iron,
                r.ice,
                r.theia
            );
        }
        if let [a, b, ..] = &v.outcome.rests[..] {
            let m = a.mass + b.mass;
            let e = 0.5 * a.v.distance_squared(b.v) - m / a.x.distance(b.x);
            print!(
                " || the two: energy {e:+.4}, apart {:.1}",
                a.x.distance(b.x)
            );
        }
        println!("\n  {}", v.words);
        let link = 1.5 * (heap.one / 0.15).cbrt();
        if let Some(l) = lumps(&heap, link, 100).first() {
            let x: Vec<_> = (l.pieces.iter())
                .map(|&i| heap.pieces[i as usize].x)
                .collect();
            let r = reach(&x);
            println!(
                "  SHAPE of the largest lump: 1 : {:.3} : {:.3}, {:.0} km long; turn off by {:.4}% of what a graze has",
                r[1] / r[0],
                r[2] / r[0],
                r[0] * 6371.0,
                100.0 * (e.turn - first.turn).length() / graze,
            );
        }
        // As others count what hangs together: by distance alone.
        if keys.contains_key("link") {
            let own = lumps(&heap, key("link", 0.0) / 6371.0, 20);
            print!("  LINKED");
            for l in own.iter().take(5) {
                let ice = (l.pieces.iter().map(|&i| i as usize))
                    .filter(|&i| i >= heap.ice)
                    .map(|i| heap.mass(i))
                    .sum::<f64>();
                print!(" | {:.4} ice {:.3}", l.mass / all, ice / l.mass);
            }
            print!(" || the two largest");
            for share in [0.8, 1.0, 1.2] {
                let own = lumps(&heap, share * key("link", 0.0) / 6371.0, 20);
                let pair: f64 = own.iter().take(2).map(|l| l.mass / all).sum();
                print!(" {pair:.4}");
            }
            println!(" (link 20% less, as it is, 20% more)");
        }
        next += every;
        if done {
            break;
        }
    }
    println!("{rounds} rounds in {:.0} s", began.elapsed().as_secs_f64());
    Ok(())
}
