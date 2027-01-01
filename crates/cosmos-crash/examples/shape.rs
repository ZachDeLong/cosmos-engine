//! Our Moon thrown at the Earth: what the pieces themselves say about its shape, melt and
//! heat, to hold a picture of it against (research/notes/broken-look.md).
//!
//! `cargo run --release -p cosmos-crash --example shape -- [pieces] [angle] [speed]`

use cosmos_crash::crash::{CLASSIC, Case};
use cosmos_crash::handover::recipe;
use cosmos_crash::live::Run;
use cosmos_crash::outcome::Outcome;
use cosmos_crash::stuff::{Made, Stuff};
use cosmos_crash::tally::{MOON, axes, lumps};
use cosmos_crash::world::{HOUR, KMS};
use cosmos_gas::card::Card;
use cosmos_gas::film::Easel;
use cosmos_reference::planets::{HORIZONS_DAY, World, whole_on};
use glam::DVec3;

/// The value below which a share `p` of them lies.
fn part(all: &mut [f64], p: f64) -> f64 {
    if all.is_empty() {
        return f64::NAN;
    }
    all.sort_by(f64::total_cmp);
    all[((all.len() - 1) as f64 * p).round() as usize]
}

fn main() -> Result<(), String> {
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("a number"))
        .collect();
    let of = |k: usize, own: f64| args.get(k).copied().unwrap_or(own);
    let all = whole_on(1, 1, HORIZONS_DAY).bodies;
    let body = |w: World| recipe(all.iter().find(|b| b.id == w.id()).unwrap()).expect("rock");
    let case = Case {
        worlds: [body(World::Earth), body(World::Moon)],
        angle: of(1, 60.0),
        speed: of(2, 1.5),
        ..CLASSIC
    };
    let card = Card::new()?;
    let (many, size) = (of(0, 1e5) as usize, Easel::FORMAT);
    let mut run = Run::new(&card, &case, many, Stuff::Tables, 0.5, size);
    run.start_now(&card);
    let (r, s) = (run.worlds.earth.radius, run.worlds.theia.radius);
    println!(
        "{many} pieces, one is {:.0} km wide; {:.0} km thrown at {:.0} km, {:.1} km/s at {} degrees",
        (run.first.0.one / 0.182).cbrt() * 6371.0,
        2.0 * s * 6371.0,
        2.0 * r * 6371.0,
        case.speed * run.worlds.falling() * KMS,
        case.angle,
    );
    // Which pieces were far up at the last look.
    let mut up: Vec<bool> = Vec::new();
    for hours in [
        -0.1, 0.05, 0.1, 0.2, 0.35, 0.5, 0.65, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.4, 6.0,
        12.0,
    ] {
        run.go(&card, run.before + hours * HOUR);
        let (heap, _) = run.state(&card);
        let now = run.gas.now(&card);
        let n = heap.pieces.len();
        let rho = |i: usize| f64::from(now.dense[i].x) * heap.stuff.ratio(heap.made(i));
        let looks: Vec<_> = (0..n)
            .map(|i| heap.stuff.look(heap.made(i), rho(i), heap.pieces[i].u))
            .collect();
        println!("\n== {hours} h after the touch");

        // The Moon: how much of it has melted and boiled, and the shape of what holds together.
        let own: Vec<usize> = (0..n).filter(|&i| heap.theia[i]).collect();
        let rock: Vec<usize> = (own.iter().copied())
            .filter(|&i| heap.made(i) == Made::Rock)
            .collect();
        let share =
            |f: &dyn Fn(usize) -> f64| rock.iter().map(|&i| f(i)).sum::<f64>() / rock.len() as f64;
        println!(
            "Moon's rock: {:.0}% molten, {:.1}% boiled, {:.0}% above 2,000 K, {:.0}% above 3,000 K",
            100.0 * share(&|i| looks[i].melt),
            100.0 * share(&|i| looks[i].vapour),
            100.0 * share(&|i| f64::from(looks[i].kelvin > 2000.0)),
            100.0 * share(&|i| f64::from(looks[i].kelvin > 3000.0)),
        );
        let link = 1.5 * (heap.one / 0.15).cbrt();
        let mut alone = heap.clone();
        // Seen by itself: everything else is put far away.
        for i in 0..n {
            if !heap.theia[i] {
                alone.pieces[i].x = DVec3::splat(1e4 + 10.0 * i as f64);
            }
        }
        if let Some(l) = lumps(&alone, link, 20).first() {
            let x: Vec<DVec3> = (l.pieces.iter())
                .map(|&i| heap.pieces[i as usize].x)
                .collect();
            let (a, ways) = axes(&x);
            let flat = ways[2];
            // Of an even ball each is its radius over the root of 5.
            println!(
                "  its largest lump: {:.0}% of the Moon, axes {:.2} : {:.2} : {:.2} of its first radius, flat along {flat:.2} (z: across the way)",
                100.0 * l.mass / own.iter().map(|&i| heap.mass(i)).sum::<f64>(),
                a[0] * 5f64.sqrt() / s,
                a[1] * 5f64.sqrt() / s,
                a[2] * 5f64.sqrt() / s,
            );
        }

        // The Earth: how high its dense surface stands, seen from the middle of its iron, and
        // how hot it is there, by the angle from where it was hit.
        let (mid, slip) = heap.middle(|i| !heap.theia[i] && heap.made(i) == Made::Iron);
        let mut tops = vec![(0.0f64, usize::MAX); 2000];
        let count = tops.len() as f64;
        // Evenly over a ball.
        let ways: Vec<DVec3> = (0..tops.len())
            .map(|k| {
                let z = 1.0 - (2.0 * k as f64 + 1.0) / count;
                let turn = k as f64 * 2.399_963_229_728_653;
                let flat = (1.0 - z * z).sqrt();
                DVec3::new(z, flat * turn.cos(), flat * turn.sin())
            })
            .collect();
        for i in (0..n).filter(|&i| rho(i) > 0.5 * 3300.0 / 5500.0 * 0.238_732) {
            let d = heap.pieces[i].x - mid;
            let far = d.length();
            if !(0.5..2.0).contains(&(far / r)) {
                continue;
            }
            // What stands within a piece's width of the ray.
            let wide = 0.8 * (heap.one / 0.182).cbrt() / far;
            for (k, w) in ways.iter().enumerate() {
                if d.dot(*w) > far * (1.0 - 0.5 * wide * wide) && far > tops[k].0 {
                    tops[k] = (far, i);
                }
            }
        }
        print!("Earth's surface, km from where it was:");
        for band in 0..6 {
            let some = (0..tops.len()).filter(|&k| {
                tops[k].1 != usize::MAX
                    && (ways[k].x.clamp(-1.0, 1.0).acos().to_degrees() / 30.0) as usize == band
            });
            let some: Vec<usize> = some.collect();
            let mut high: Vec<f64> = some.iter().map(|&k| (tops[k].0 - r) * 6371.0).collect();
            let mut hot: Vec<f64> = some.iter().map(|&k| looks[tops[k].1].kelvin).collect();
            let mut dense: Vec<f64> = some
                .iter()
                .map(|&k| rho(tops[k].1) / 0.238_732 * 5.5)
                .collect();
            print!(
                "\n  {:3}-{:3} deg: {:6.0} {:6.0} {:6.0} km; {:6.0} {:6.0} {:6.0} K; {:5.2} {:5.2} {:5.2} g/cm3",
                30 * band,
                30 * band + 30,
                part(&mut high, 0.1),
                part(&mut high, 0.5),
                part(&mut high, 0.9),
                part(&mut hot, 0.1),
                part(&mut hot, 0.5),
                part(&mut hot, 0.9),
                part(&mut dense, 0.1),
                part(&mut dense, 0.5),
                part(&mut dense, 0.9),
            );
        }
        println!("   (a tenth below, half, nine tenths)");
        // How far it is from a ball: the mean square of its height without the mean, and the
        // part of that which is an egg or a lens along the way it was hit.
        let high: Vec<(f64, f64)> = (0..tops.len())
            .filter(|&k| tops[k].1 != usize::MAX)
            .map(|k| (tops[k].0 * 6371.0, ways[k].x))
            .collect();
        let mean = high.iter().map(|h| h.0).sum::<f64>() / high.len() as f64;
        let rough =
            (high.iter().map(|h| (h.0 - mean).powi(2)).sum::<f64>() / high.len() as f64).sqrt();
        let egg = 5.0
            * high
                .iter()
                .map(|h| (h.0 - mean) * (1.5 * h.1 * h.1 - 0.5))
                .sum::<f64>()
            / high.len() as f64;
        println!("it is {rough:.0} km from a ball in the mean, {egg:.0} km longer along the hit");

        // What has come down since the last look, and how far round.
        let far = |i: usize| (heap.pieces[i].x - mid).length() / r;
        if !up.is_empty() {
            let down: Vec<usize> = (0..n).filter(|&i| up[i] && far(i) < 1.05).collect();
            let mut round = [0; 6];
            for &i in &down {
                let c = (heap.pieces[i].x - mid).normalize().x;
                round[(c.clamp(-1.0, 1.0).acos().to_degrees() / 30.0).min(5.0) as usize] += 1;
            }
            println!(
                "came down from over 1.15 radii: {} pieces, by 30 degrees from the hit {round:?}",
                down.len(),
            );
        }
        up = (0..n).map(|i| far(i) > 1.15).collect();
        // How high what is held will rise, and for how long it goes on flying.
        let (mut tall, mut long) = (Vec::new(), Vec::new());
        for i in (0..n).filter(|&i| up[i]) {
            let x = heap.pieces[i].x - mid;
            let v = heap.pieces[i].v - slip;
            let gm = run.worlds.earth.mass;
            let e = 0.5 * v.length_squared() - gm / x.length();
            if e < 0.0 {
                let a = -0.5 * gm / e;
                let round = (1.0 - x.cross(v).length_squared() / (gm * a))
                    .max(0.0)
                    .sqrt();
                tall.push(a * (1.0 + round) / r);
                long.push(std::f64::consts::TAU * (a.powi(3) / gm).sqrt() / HOUR);
            }
        }
        println!(
            "held and over 1.15 radii: {} pieces; highest point {:.2} {:.2} {:.2} radii; once round in {:.1} {:.1} {:.1} h",
            tall.len(),
            part(&mut tall, 0.1),
            part(&mut tall, 0.5),
            part(&mut tall, 0.9),
            part(&mut long, 0.1),
            part(&mut long, 0.5),
            part(&mut long, 0.9),
        );

        // What flies: away for good, or it comes back.
        let out = Outcome::of(&heap, 100);
        let held = heap.total() - out.free();
        let aloft: f64 = (0..n)
            .filter(|&i| {
                let far = heap.pieces[i].x - mid;
                let slow = (heap.pieces[i].v - slip).length_squared() * 0.5
                    < run.worlds.earth.mass / far.length();
                far.length() > 1.25 * r && slow
            })
            .map(|i| heap.mass(i))
            .sum();
        println!(
            "bodies: {:?} Moons; flying free: {:.2} Moons; held but aloft: {:.2}; {:.4} of all is held",
            (out.rests.iter().take(3))
                .map(|b| (b.mass / MOON * 100.0).round() / 100.0)
                .collect::<Vec<_>>(),
            out.free() / MOON,
            aloft / MOON,
            held / heap.total(),
        );
    }
    Ok(())
}
