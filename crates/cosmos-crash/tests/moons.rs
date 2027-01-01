//! Moons of the giants that break beside their planet. What must hold was written down first
//! (research/notes/strength.md, stage 4, points 13 to 17).

use cosmos_core::Vec3;
use cosmos_core::belt_run::Body;
use cosmos_crash::crash::Worlds;
use cosmos_crash::handover::{Beside, Blow, Settled, Units, after, foresee, recipe};
use cosmos_crash::live::Run;
use cosmos_crash::stuff::{Stuff, strength};
use cosmos_crash::tally::lumps;
use cosmos_crash::world::{HOUR, KMS, Recipe, World as Ball};
use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, Pieces};
use cosmos_reference::planets::{HORIZONS_DAY, UNIT_KM, World, all_on};
use cosmos_reference::satellites::{self, SATELLITES};
use cosmos_reference::system::System;
use cosmos_reference::whole::SUN_RADIUS;
use glam::{DQuat, DVec3};
use std::f64::consts::PI;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// One test at a time has the card.
fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn number(name: &str) -> usize {
    let at = SATELLITES.iter().position(|m| m.name == name);
    at.expect("one of them")
}

/// The moon `name` as a body, where it is on the day of the start.
fn body(name: &str, id: u32, all: &[Body]) -> Body {
    let k = number(name);
    let moon = SATELLITES[k];
    let home = all.iter().find(|b| b.id == moon.of.id()).unwrap();
    let (r, v) = moon.state(HORIZONS_DAY);
    Body {
        id,
        look: satellites::look(k),
        gm: moon.gm(),
        radius: moon.radius(),
        r: home.r + r,
        v: home.v + v,
    }
}

/// Point 13.
#[test]
fn moons_are_as_large_as_they_are() {
    let all = all_on(HORIZONS_DAY);
    std::thread::scope(|s| {
        for m in SATELLITES {
            let all = &all;
            s.spawn(move || {
                let own = recipe(&body(m.name, 100, all)).expect("it can break");
                let km = Ball::new(&own, Stuff::Tables).radius * 6371.0;
                let off = km / m.radius_km - 1.0;
                println!("{}: {km:.0} km, {:+.2}%", m.name, 100.0 * off);
                assert!(off.abs() < 0.015, "{}: {km}", m.name);
            });
        }
    });
}

/// Point 14: pieces that feel nothing but Saturn, where Rhea goes round, for half a round.
#[test]
fn a_piece_alone_goes_round_the_planet() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let blow = at_saturn(45.0, 3.0);
    let near = blow.beside.expect("Saturn counts");
    let km = 1.0 / 6371.0;
    // As far around the middle as a cloud gets: within 30,000 km, up to half a km/s.
    let (n, mut dice) = (512, 7u64);
    let mut roll = || {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(9);
        (dice >> 40) as f64 / (1u64 << 23) as f64 - 1.0
    };
    let mut any = |most: f64| DVec3::new(roll(), roll(), roll()) * most;
    let start: Vec<_> = (0..n).map(|_| (any(3e4 * km), any(0.5 / KMS))).collect();
    let law = Law {
        pull: 1e-12,
        pressure: false,
        longest: 0.05,
        near: Some(near.near(0.0)),
        ..Law::default()
    };
    let pieces = Pieces {
        place: (start.iter().map(|s| s.0.as_vec3().extend(1e-3))).collect(),
        speed: start.iter().map(|s| s.1.as_vec3().extend(0.0)).collect(),
        mass: 1e-12,
    };
    let mut gas = Gas::new(&card, &pieces, law);
    let round = 2.0 * PI * (near.x.length().powi(3) / near.mass).sqrt();
    let mut time = 0.0;
    while time < 0.5 * round {
        // One round, which ends where the planet then is.
        let law = Law {
            near: Some(near.near(time + 0.05)),
            ..gas.law
        };
        gas.set(&card.queue, law);
        gas.until(&card, time + 0.04, 1);
        let clock = card.read(&[&gas.clock]);
        time = gas.time(bytemuck::cast_slice::<u8, u32>(&clock[0])[0]);
    }
    let now = gas.now(&card);
    let mut worst = 0.0f64;
    for (p, (x, v)) in now.place.iter().zip(&start) {
        // The same as two bodies, seen from the planet.
        let alone = Beside {
            x: near.x - *x,
            v: near.v - *v,
            ..near
        };
        let should = near.at(time) - alone.at(time);
        let is = DVec3::new(p.x.into(), p.y.into(), p.z.into());
        worst = worst.max(is.distance(should) / should.length());
    }
    println!(
        "after {time:.0} units, {:.2} rounds: at most {:.3}% of the way from the middle off",
        time / round,
        100.0 * worst
    );
    assert!(worst < 0.01, "{worst}");
}

/// Point 15: Roche's distance for a liquid moon that keeps one side to its planet.
#[test]
fn a_moon_too_near_its_planet_is_torn() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let mut all = all_on(HORIZONS_DAY);
    all.push(body("Rhea", 100, &all));
    let own = recipe(all.last().unwrap()).unwrap();
    let saturn = World::Saturn;
    let (mass, radius) = (
        saturn.gm() / World::Earth.gm(),
        saturn.radius() * UNIT_KM / 6371.0,
    );
    let ball = Ball::new(&own, Stuff::Tables);
    let roche = 2.46 * (mass / own.mass).cbrt() * ball.radius;
    println!("Roche's distance: {:.2} radii of Saturn", roche / radius);
    for (share, torn) in [(0.8, true), (1.3, false)] {
        let far = share * roche;
        let pace = (mass / far.powi(3)).sqrt();
        let day = 2.0 * PI / pace / HOUR;
        let moon = Recipe { day, ..own };
        let mut worlds = Worlds::of(&[moon; 2], 8000, Stuff::Tables);
        worlds.calm(&card, 8.0);
        let mut heap = worlds.heaps[0].clone();
        // It turns as it goes round.
        let mut near = blow_near();
        (near.mass, near.radius) = (mass, radius);
        near.x = DVec3::X * far;
        near.v = DVec3::Y * (pace * far);
        let mut gas = heap.gas_by(
            &card,
            Law {
                near: Some(near.near(0.0)),
                ..heap.law()
            },
        );
        let round = 2.0 * PI / pace;
        let mut time = 0.0;
        while time < 3.0 * round {
            let law = Law {
                near: Some(near.near(time)),
                ..gas.law
            };
            gas.set(&card.queue, law);
            gas.until(&card, time, 8);
            let clock = card.read(&[&gas.clock]);
            time = gas.time(bytemuck::cast_slice::<u8, u32>(&clock[0])[0]);
        }
        heap.take(&card, &gas);
        let link = 1.5 * (heap.one / 0.15).cbrt();
        let largest = lumps(&heap, link, 20).first().map_or(0.0, |l| l.mass);
        let left = largest / heap.total();
        let wide = {
            let mut r: Vec<f64> = heap.pieces.iter().map(|p| p.x.length()).collect();
            r.sort_by(f64::total_cmp);
            r[r.len() * 9 / 10] / ball.radius
        };
        println!("{share} of it: {left:.4} hangs together, nine tenths within {wide:.2} radii");
        assert_eq!(left < 0.99, torn, "{share}: {left}");
        assert_eq!(wide > 2.0, torn, "{share}: {wide}");
    }
}

fn blow_near() -> Beside {
    at_saturn(45.0, 3.0).beside.expect("Saturn counts")
}

/// Dione on its way to Rhea, beside Saturn: with this angle at the touch, and as fast far
/// away, in km/s.
fn thrown(angle: f64, far: f64) -> Vec<Body> {
    let mut all = all_on(HORIZONS_DAY);
    let rhea = body("Rhea", 100, &all);
    let mut dione = body("Dione", 101, &all);
    let gm = rhea.gm + dione.gm;
    let touch = rhea.radius + dione.radius;
    let fast = ((far / KMS * Units::new().speed).powi(2) + 2.0 * gm / touch).sqrt();
    let (s, c) = angle.to_radians().sin_cos();
    let (e, n) = (Vec3::new(0.6, 0.64, 0.48), Vec3::new(-0.8, 0.48, 0.36));
    let (mut x, mut v) = (e * touch, (n * s - e * c) * fast);
    let h = 1e-3 * (touch.powi(3) / gm).sqrt();
    let pull = |x: Vec3| x * (-gm / x.norm().powi(3));
    while x.norm() < 3.5 * touch {
        v -= pull(x) * (0.5 * h);
        x -= v * h;
        v -= pull(x) * (0.5 * h);
    }
    (dione.r, dione.v) = (rhea.r + x, rhea.v + v);
    all.extend([rhea, dione]);
    all
}

fn at_saturn(angle: f64, far: f64) -> Blow {
    let all = System::new(1.0, SUN_RADIUS, thrown(angle, far));
    let u = Units::new();
    foresee(&all, 24.0 * HOUR * u.time, 100_000, recipe)
        .expect("they meet")
        .1
}

/// Point 17: from bodies to pieces and back, six hours after the touch, with fewer pieces than
/// in the game.
#[test]
fn moons_break_beside_saturn() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let start = System::new(1.0, SUN_RADIUS, thrown(45.0, 3.0));
    let u = Units::new();
    let many = 20_000;
    let (at, blow) = foresee(&start, 24.0 * HOUR * u.time, many, recipe).expect("they meet");
    let near = blow.beside.expect("Saturn counts");
    let km = |x: f64| x * 6371.0;
    println!(
        "Saturn is {:.0} km away and has {:.1} Earths",
        km(near.x.length()),
        near.mass
    );
    let long = blow.before + 6.0 * HOUR;
    let mut run = Run::of_blow(&card, &blow, many, FORMAT, 16);
    let heap = &run.first.0;
    let [(x, v), (y, w)] = [false, true].map(|t| heap.middle(|i| heap.theia[i] == t));
    let [a, b] = blow.recipes.map(|r| r.mass);
    let mu = a * b / (a + b);
    let share = |off: f64, of: f64, most: f64, what: &str| {
        println!("{what}: off by {:.4}%", 100.0 * off / of);
        assert!(off / of < most, "{what}: {}", off / of);
    };
    share((heap.total() - a - b).abs(), a + b, 1e-3, "mass");
    share(
        (v * a + w * b).length(),
        mu * blow.v.length(),
        1e-3,
        "middle",
    );
    let turned = ((y - x).cross(w - v) - blow.x.cross(blow.v)).length();
    share(
        turned,
        blow.x.cross(blow.v).length(),
        1e-3,
        "angular momentum",
    );
    let radius = blow.bodies[0].radius / u.length;
    share(
        (y - x).distance(blow.x),
        radius,
        0.01,
        "place of the smaller one",
    );

    run.go(&card, long);
    let (heap, done) = run.state(&card);
    let outcome = Run::outcome(blow.beside, &heap, done, 100);
    let (moved, slip) = heap.middle(|_| true);
    println!(
        "the middle of all pieces: {:.0} km beside its place, {:.2} m/s",
        km(moved.length()),
        slip.length() * KMS * 1e3
    );
    let own = blow.beside.expect("Saturn").moves(&heap, blow.before, done);
    println!(
        "of that {:.2} m/s from Saturn, {:.2} not from it",
        own.length() * KMS * 1e3,
        (slip - own).length() * KMS * 1e3
    );
    let mut then = start.clone();
    then.go(at + 6.0 * HOUR * u.time);
    let now = *then.get(100).expect("Rhea is there");
    let settled = Settled::of(&blow, &run.first.0, &heap, &outcome);
    let maps = [DQuat::IDENTITY; 2];
    let told = after(&blow, &settled, &now, long - done, slip, maps, 102, 8)
        .expect("nothing else fell in");
    let all = blow.bodies[0].gm + blow.bodies[1].gm;
    for (r, b) in outcome.rests.iter().zip(&told.bodies) {
        println!(
            "{:.3} of all, ice {:.2}, {:.0}% from Dione, {:.0} km from the middle; body {} of look {}",
            b.gm / all,
            r.ice,
            100.0 * r.theia,
            km(r.x.length()),
            b.id,
            b.look.0
        );
    }
    println!("gone: {:.3} of all", told.gone / all);
    let after: f64 = told.bodies.iter().map(|b| b.gm).sum::<f64>() + told.gone;
    share((after - all).abs(), all, 1e-9, "mass afterwards");
    let sum = |which: &dyn Fn(usize) -> bool| {
        let own = (0..heap.pieces.len()).filter(|&i| which(i));
        own.fold(DVec3::ZERO, |s, i| {
            s + (heap.pieces[i].v - slip) * heap.mass(i)
        })
    };
    let bodies = told.bodies.iter().fold(DVec3::ZERO, |s, b| {
        let v = (b.v - now.v) * (1.0 / u.speed);
        s + blow.turn * DVec3::new(v.x, v.y, v.z) * (b.gm / u.mass)
    });
    let off = (sum(&|i| outcome.of[i] == 255) + bodies).length();
    share(off, mu * blow.v.length(), 0.01, "momentum");
    assert!(told.bodies.len() >= 2, "both are left at this angle");
    assert!(
        told.bodies
            .iter()
            .all(|b| b.radius < blow.bodies[0].radius * 1.2)
    );
}

/// Point 16: how still moons lie that have rested only as long as in the game.
#[test]
fn moons_lie_still_in_the_game() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let rests: Option<f64> = std::env::var("RESTS").ok().and_then(|r| r.parse().ok());
    let all = all_on(HORIZONS_DAY);
    for name in ["Mimas", "Rhea", "Europa", "Titan"] {
        let one = body(name, 100, &all);
        let mut own = recipe(&one).unwrap();
        own.day = 0.0;
        let run = Run::at_rest_now(&card, [own; 2], 20_000, FORMAT, rests);
        let mut heap = run.worlds.heaps[0].clone();
        let half = |h: &cosmos_crash::crash::Heap| {
            let mut r: Vec<f64> = h.pieces.iter().map(|p| p.x.length()).collect();
            r.sort_by(f64::total_cmp);
            r[r.len() / 2]
        };
        let was = half(&heap);
        let law = Law {
            solid: Some(strength()),
            ..heap.law()
        };
        let gas = heap.gas_by(&card, law);
        let mut most = 0.0f64;
        for hours in 1..=5 {
            gas.until(&card, f64::from(hours) * HOUR, 16);
            heap.take(&card, &gas);
            let off = half(&heap) / was - 1.0;
            if off.abs() > most.abs() {
                most = off;
            }
        }
        let m = heap.total();
        let still = (heap
            .pieces
            .iter()
            .map(|p| p.v.length_squared())
            .sum::<f64>()
            / heap.pieces.len() as f64)
            .sqrt();
        println!(
            "{name}: half of it within {:+.2}% at most, pieces go at {:.2}% of the speed to get away",
            100.0 * most,
            100.0 * still / (2.0 * m / run.worlds.earth.radius).sqrt()
        );
        assert!(rests.is_some() || most.abs() < 0.01, "{name}: {most}");
    }
}
