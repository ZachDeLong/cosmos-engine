//! What comes of hits, beside the published rules, and how far a Moon that hits the Earth is
//! drawn out by the pieces themselves (research/notes/collision-audit.md).
//!
//! `cargo run --release -p cosmos-crash --example audit -- outcomes [pieces] [which pair, 0 to 2]`
//! `cargo run --release -p cosmos-crash --example audit -- cost [pieces] [angle] [speed] [solid]`
//! `cargo run --release -p cosmos-crash --example audit -- shape [pieces] [angle] [speed] [solid]`
//!
//! `shape` goes the way of the game, from bodies to pieces. `solid` 1: rock holds shear, which
//! the game leaves out for two as heavy as these.

use cosmos_core::Vec3;
use cosmos_core::belt_run::Body;
use cosmos_crash::crash::{CLASSIC, Case};
use cosmos_crash::handover::{AFTER, LEAST, Units, foresee, recipe};
use cosmos_crash::live::Run;
use cosmos_crash::outcome::Outcome;
use cosmos_crash::rules::Pair;
use cosmos_crash::stuff::Stuff;
use cosmos_crash::tally::lumps;
use cosmos_crash::world::{HOUR, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::film::Easel;
use cosmos_reference::planets::{HORIZONS_DAY, World, whole_on};
use cosmos_reference::system::System;
use cosmos_reference::whole::SUN_RADIUS;
use glam::DVec3;

fn of(w: World) -> Recipe {
    let all = whole_on(1, 1, HORIZONS_DAY).bodies;
    recipe(all.iter().find(|b| b.id == w.id()).unwrap()).expect("rock")
}

fn begin(card: &Card, both: [World; 2], angle: f64, speed: f64, many: usize) -> Run {
    let case = Case {
        worlds: both.map(of),
        angle,
        speed,
        ..CLASSIC
    };
    let mut run = Run::new(card, &case, many, Stuff::Tables, 0.5, Easel::FORMAT);
    run.start_now(card);
    run
}

fn outcomes(card: &Card, many: usize, which: Option<usize>) {
    println!(
        "pair, angle, speed over that of a fall | largest (rule), second, in no body | rule says | \
         middle moved, of the speed of the hit | turn lost | lumps of {LEAST} and more in no body"
    );
    use World::{Earth, Mars, Moon};
    let all = [[Earth, Moon], [Earth, Mars], [Mars, Moon]];
    let all = (0..3)
        .filter(|k| which.is_none_or(|w| w == *k))
        .map(|k| all[k]);
    for both in all {
        for (angle, speed) in [
            (0.0, 1.0),
            (0.0, 3.0),
            (45.0, 1.0),
            (45.0, 2.0),
            (60.0, 1.5),
        ] {
            let mut run = begin(card, both, angle, speed, many);
            let (first, _) = run.state(card);
            let turn = |h: &cosmos_crash::crash::Heap| {
                let (x, v) = h.middle(|_| true);
                h.turn(0..h.pieces.len(), x, v)
            };
            let (l, start) = (turn(&first), first.middle(|_| true).1);
            let fast = run.worlds.falling() * speed;
            run.go(card, run.before + 24.0 * HOUR);
            let (heap, _) = run.state(card);
            let out = Outcome::of(&heap, LEAST);
            let of = |k: usize| out.rests.get(k).map_or(0.0, |r| r.mass / out.total);
            // What is dust by the count and yet lies together.
            let mut free = heap.clone();
            for (i, p) in free.pieces.iter_mut().enumerate() {
                if out.of[i] != 255 {
                    p.x = DVec3::splat(1e5 + 10.0 * i as f64);
                }
            }
            let link = 1.5 * (heap.one / 0.15).cbrt();
            let lost: Vec<f64> = (lumps(&free, link, LEAST).iter())
                .map(|l| l.mass / out.total)
                .collect();
            let w = [&run.worlds.earth, &run.worlds.theia];
            let pair = Pair::new(w.map(|w| w.mass), w.map(|w| w.radius), angle);
            println!(
                "{both:?} {angle:2.0} {speed:.1} | {:.3} ({:.3}) {:.3} {:.4} | {:?} | {:.1e} | {:.2}% | {lost:.4?}",
                of(0),
                pair.largest(speed),
                of(1),
                out.free() / out.total,
                pair.regime(speed),
                (heap.middle(|_| true).1 - start).length() / fast,
                100.0 * (turn(&heap) - l).length() / l.length().max(0.01 * fast),
            );
        }
    }
}

/// The solar system with our Moon on its way to the Earth.
fn thrown(angle: f64, speed: f64) -> Vec<Body> {
    let mut all = whole_on(1, 1, HORIZONS_DAY).bodies;
    let earth = *all.iter().find(|b| b.id == World::Earth.id()).unwrap();
    let moon = all.iter_mut().find(|b| b.id == World::Moon.id()).unwrap();
    let gm = earth.gm + moon.gm;
    let touch = earth.radius + moon.radius;
    let fast = speed * (2.0 * gm / touch).sqrt();
    let (s, c) = angle.to_radians().sin_cos();
    let (e, n) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    let (mut x, mut v) = (e * touch, (n * s - e * c) * fast);
    let h = 1e-3 * (touch.powi(3) / gm).sqrt();
    let pull = |x: Vec3| x * (-gm / x.norm().powi(3));
    while x.norm() < 5.0 * touch {
        v -= pull(x) * (0.5 * h);
        x -= v * h;
        v -= pull(x) * (0.5 * h);
    }
    (moon.r, moon.v) = (earth.r + x, earth.v + v);
    all
}

/// How the Moon's pieces lie, in radii of the Moon as it was. `along`: the way it comes.
fn shape(card: &Card, many: usize, angle: f64, speed: f64, solid: bool) {
    let start = System::new(1.0, SUN_RADIUS, thrown(angle, speed));
    let within = AFTER * Units::new().time;
    let (_, blow) = foresee(&start, within, many, recipe).expect("they meet");
    let mut run = Run::of_blow_as(card, &blow, many, Easel::FORMAT, 16, solid);
    let (big, small) = (run.worlds.earth.radius, run.worlds.theia.radius);
    let km = |x: f64| x * 6371.0;
    let piece = (run.first.0.one / 0.182).cbrt();
    println!(
        "{many} pieces, {angle} degrees, {speed}, solid {solid}: one is {:.0} km wide, the Moon {:.1} of them",
        km(piece),
        2.0 * small / piece
    );
    println!(
        "h | from the Earth, over the touch | longest, narrowest, across the plane | past 1.1, 1.3, \
         1.6 radii, % | ahead, behind | in one lump %"
    );
    for h in [
        -0.3, -0.1, -0.05, 0.0, 0.01, 0.02, 0.035, 0.04, 0.045, 0.05, 0.058, 0.08, 0.1, 0.15, 0.3,
    ] {
        run.go(card, run.before + h * HOUR);
        let (heap, done) = run.state(card);
        let own: Vec<usize> = (0..heap.pieces.len()).filter(|&i| heap.theia[i]).collect();
        // The one in the middle, which what flies off does not move.
        let half = |f: &dyn Fn(DVec3) -> f64| {
            let mut all: Vec<f64> = own.iter().map(|&i| f(heap.pieces[i].x)).collect();
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        };
        let mid = DVec3::new(half(&|x| x.x), half(&|x| x.y), half(&|x| x.z));
        let ((x, v), (y, w)) = (
            heap.middle(|i| !heap.theia[i]),
            heap.middle(|i| heap.theia[i]),
        );
        let ahead = (w - v).normalize();
        // How far it reaches along a way: all but the outermost hundredth.
        let reach = |way: DVec3| {
            let mut all: Vec<f64> = own
                .iter()
                .map(|&i| (heap.pieces[i].x - mid).dot(way))
                .collect();
            all.sort_by(f64::total_cmp);
            all[all.len() * 99 / 100]
        };
        let wide = |way: DVec3| 0.5 * (reach(way) + reach(-way)) / small;
        let round = (0..36).map(|k| {
            let (s, c) = (f64::from(k) * 5.0).to_radians().sin_cos();
            wide(DVec3::new(c, s, 0.0))
        });
        let round: Vec<f64> = round.collect();
        let past = |by: f64| {
            let n = own
                .iter()
                .filter(|&&i| heap.pieces[i].x.distance(mid) > by * small);
            100.0 * n.count() as f64 / own.len() as f64
        };
        let mut alone = heap.clone();
        for i in 0..heap.pieces.len() {
            if !heap.theia[i] {
                alone.pieces[i].x = DVec3::splat(1e4 + 10.0 * i as f64);
            }
        }
        let link = 1.5 * (heap.one / 0.15).cbrt();
        let lump = lumps(&alone, link, 20)
            .first()
            .map_or(0.0, |l| l.pieces.len() as f64 / own.len() as f64);
        println!(
            "{:6.3} | {:.3} | {:.3} {:.3} {:.3} | {:.1} {:.1} {:.1} | {:.3} {:.3} | {:.0}",
            (done - run.before) / HOUR,
            (y - x).length() / (big + small),
            round.iter().copied().fold(0.0, f64::max),
            round.iter().copied().fold(9.0, f64::min),
            wide(DVec3::Z),
            past(1.1),
            past(1.3),
            past(1.6),
            reach(ahead) / small,
            reach(-ahead) / small,
            100.0 * lump,
        );
    }
}

/// A whole day of the hit: how long the card takes, and what is left.
fn cost(card: &Card, many: usize, angle: f64, speed: f64, solid: bool) {
    let start = System::new(1.0, SUN_RADIUS, thrown(angle, speed));
    let within = AFTER * Units::new().time;
    let (_, blow) = foresee(&start, within, many, recipe).expect("they meet");
    let mut run = Run::of_blow_as(card, &blow, many, Easel::FORMAT, 16, solid);
    let begun = std::time::Instant::now();
    let mut rounds = 0;
    for h in [0.0, 1.0, 6.0, 24.0] {
        rounds += run.go(card, run.before + h * HOUR);
        let (heap, _) = run.state(card);
        let out = Outcome::of(&heap, LEAST);
        println!(
            "solid {solid}, {angle} {speed}: {h:4.1} h | {rounds} rounds, {:.1} s | largest {:.4}, second {:.4}, in no body {:.4}",
            begun.elapsed().as_secs_f64(),
            out.rests[0].mass / out.total,
            out.rests.get(1).map_or(0.0, |r| r.mass / out.total),
            out.free() / out.total,
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let of = |k: usize, own: f64| args.get(k).map_or(own, |a| a.parse().expect("a number"));
    let card = Card::new().expect("a card");
    match args.first().map(String::as_str) {
        Some("outcomes") => outcomes(
            &card,
            of(1, 3e4) as usize,
            args.get(2).map(|a| a.parse().expect("a number")),
        ),
        Some("shape") => shape(
            &card,
            of(1, 1e5) as usize,
            of(2, 45.0),
            of(3, 1.0),
            of(4, 0.0) > 0.0,
        ),
        Some("cost") => cost(
            &card,
            of(1, 1e5) as usize,
            of(2, 45.0),
            of(3, 1.0),
            of(4, 0.0) > 0.0,
        ),
        _ => println!("outcomes, cost or shape"),
    }
}
