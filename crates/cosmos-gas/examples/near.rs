//! What the gas does close to the hole, before its stream crosses itself: how much heat
//! friction makes there and how much wider the stream leaves than it came (checks 3 to 6 of
//! `research/notes/gas-in-game.md`), and when the gas of a star on a parabola comes back.
//!
//! `cargo run --release -p cosmos-gas --example near -- OUT dwarf [key=value ...]` with
//! pieces=, until=, every=, einstein=0, pressure=0, alpha=, beta=, conduct=, courant=, widest=,
//! ease=, fade=0, limit= (stops after so many minutes; the same command goes on from there).
//! `-- OUT fallback [pieces=, until=, every=]` for the parabola.

use cosmos_gas::card::Card;
use cosmos_gas::double::law::kept;
use cosmos_gas::gas::{Fade, Gas, Law};
use cosmos_gas::near::{Piece, Sample, ends, follow, told};
use cosmos_gas::throw::{SECONDS, Throw};
use std::collections::HashMap;
use std::io::Write;

/// When the gas of a star on a parabola comes back, from its energies: the most Suns in a
/// year, and when that is.
fn fallback(card: &Card, out: &str, key: &dyn Fn(&str, f64) -> f64) {
    let throw = Throw::parabola();
    let calm = throw.calm(card, key("pieces", 1e5) as usize);
    let gas = Gas::new(card, &throw.placed(&calm), throw.law());
    let every = key("every", 1000.0);
    let mut time = 0.0;
    let mut file = std::fs::File::create(format!("{out}.csv")).unwrap();
    writeln!(file, "time,bin,peak suns a year,peak years").unwrap();
    while time < key("until", 6000.0) {
        time += every;
        gas.until(card, time, 16);
        let now = gas.now(card);
        assert_eq!(now.full, 0);
        let year = 365.25 * 86400.0 / (SECONDS * throw.hole);
        let back: Vec<f64> = now
            .alive()
            .map(|i| {
                let (x, v) = (now.place[i].truncate(), now.speed[i].truncate());
                kept(x.as_dvec3(), v.as_dvec3(), throw.einstein).0
            })
            .filter(|e| *e < 0.0)
            .map(|e| std::f64::consts::TAU * (-2.0 * e).powf(-1.5) / year)
            .collect();
        print!(
            "t {:.0}: bound {:.3}, heat made {:.2e};",
            now.time,
            back.len() as f64 / f64::from(gas.count),
            now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / f64::from(gas.count)
        );
        for wide in [0.05, 0.075, 0.1] {
            let mut bins = HashMap::new();
            for t in &back {
                *bins
                    .entry((t.log10() / wide).floor() as i64)
                    .or_insert(0u32) += 1;
            }
            let (peak, when) = bins
                .iter()
                .map(|(k, n)| {
                    let (a, b) = (*k as f64 * wide, (*k as f64 + 1.0) * wide);
                    let long = 10f64.powf(b) - 10f64.powf(a);
                    let mass = f64::from(*n) / f64::from(gas.count) * throw.star;
                    (mass / long, 10f64.powf(0.5 * (a + b)))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            print!(
                " peak {peak:.2} Suns a year ({:+.0}%) after {when:.3} years ({:+.0}%);",
                100.0 * (peak / 1.33 - 1.0),
                100.0 * (when / 0.162 - 1.0)
            );
            writeln!(file, "{},{wide},{peak},{when}", now.time).unwrap();
        }
        println!();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, f64> = args[2..]
        .iter()
        .filter_map(|a| a.split_once('=').map(|(k, v)| (k, v.parse().unwrap())))
        .collect();
    let key = |k: &str, own: f64| keys.get(k).copied().unwrap_or(own);
    let card = Card::new().unwrap();
    println!(
        "{} on {}",
        args[1..].join(" "),
        card.adapter.get_info().name
    );
    if args[1] == "fallback" {
        return fallback(&card, &args[0], &key);
    }
    let mut throw = Throw::dwarf();
    throw.einstein = key("einstein", throw.einstein);
    let g = throw.einstein;
    let own = throw.law();
    // As in the show.
    let law = Law {
        widest: key("widest", 10.0) as f32,
        pressure: key("pressure", 1.0) > 0.5,
        alpha: key("alpha", f64::from(own.alpha)) as f32,
        beta: key("beta", f64::from(own.beta)) as f32,
        conduct: key("conduct", f64::from(own.conduct)) as f32,
        courant: key("courant", f64::from(own.courant)) as f32,
        ease: key("ease", f64::from(own.ease)) as f32,
        fade: (key("fade", 1.0) > 0.5).then_some(Fade::PAPER),
        ..own
    };
    let calm = throw.calm(&card, key("pieces", 1e5) as usize);
    let mut gas = Gas::new(&card, &throw.placed(&calm), law);
    let last = throw.weightless();
    let (until, every) = (key("until", 3100.0), key("every", 10.0));
    let mut pieces = Piece::all(&throw, calm.place.len());
    let mut samples = vec![];
    let (mut before, mut rounds) = (0.0, 0);
    let saved = format!("{}.kept", args[0]);
    let list = format!("{}.csv", args[0]);
    if let Ok(all) = std::fs::read(&saved) {
        let (head, rest) = all.split_at(size_of::<Piece>() * pieces.len());
        bytemuck::cast_slice_mut(&mut pieces).copy_from_slice(head);
        gas.go_on(&card, rest).unwrap();
        for line in std::fs::read_to_string(&list).unwrap().lines().skip(1) {
            let all: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
            samples.push(Sample {
                time: all[0],
                near: all[1],
                far: all[2],
                eaten: all[3],
                back: all[4],
                over: all[5],
                bound: all[6],
                bins: std::array::from_fn(|k| all[8 + k]),
            });
            rounds = all[7] as u32;
        }
        before = samples.last().map_or(0.0, |s| s.time);
        println!("goes on at {before:.1}");
    }
    if before > last {
        gas.set(&card.queue, Law { pull: 0.0, ..law });
    }
    let begun = std::time::Instant::now();
    while before < until {
        let mut next = before + every;
        if gas.law.pull > 0.0 && next > last {
            if before >= last {
                gas.set(&card.queue, Law { pull: 0.0, ..law });
            } else {
                next = last;
            }
        }
        rounds += gas.until(&card, next, 8);
        let now = gas.now(&card);
        assert_eq!(now.full, 0, "something did not fit");
        let s = follow(&mut pieces, &now, before, g);
        before = s.time;
        if samples.len() % 20 == 0 {
            println!(
                "t {:.0}, {rounds} rounds, {:.0} s: back {:.3}, eaten {:.3}",
                s.time,
                begun.elapsed().as_secs_f64(),
                s.back,
                s.eaten
            );
        }
        samples.push(s);
        if begun.elapsed().as_secs_f64() > 60.0 * key("limit", 1e9) {
            break;
        }
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(&list).unwrap());
    writeln!(
        file,
        "time,near,far,eaten,back,over,bound,rounds,made in each 5"
    )
    .unwrap();
    for s in &samples {
        let bins: Vec<String> = s.bins.iter().map(f64::to_string).collect();
        writeln!(
            file,
            "{},{},{},{},{},{},{},{rounds},{}",
            s.time,
            s.near,
            s.far,
            s.eaten,
            s.back,
            s.over,
            s.bound,
            bins.join(",")
        )
        .unwrap();
    }
    // `exit` below would leave the end of it unwritten.
    file.flush().unwrap();
    if before < until {
        let mut all: Vec<u8> = bytemuck::cast_slice(&pieces).to_vec();
        all.extend(gas.keep(&card));
        std::fs::write(&saved, all).unwrap();
        println!("stops at {before:.1}, to go on later");
        std::process::exit(3);
    }
    let _ = std::fs::remove_file(&saved);
    println!("{rounds} rounds");
    told(&samples, &pieces, &throw);
    for time in [3000.0, 6600.0].into_iter().filter(|t| *t <= until) {
        let [eaten, bound, made] = ends(&samples, time);
        println!("by {time:.0}: eaten {eaten:.5}, bound {bound:.5}, made {made:.5e}");
    }
}
