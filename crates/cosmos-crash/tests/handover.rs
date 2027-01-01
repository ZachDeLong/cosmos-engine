//! A world of a run becomes pieces and bodies again: what must hold was written down first
//! (research/notes/handover.md, points 1 to 8).

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Record};
use cosmos_core::replay::Receipt;
use cosmos_crash::handover::{AFTER, Blow, Settled, Units, after, foresee, recipe};
use cosmos_crash::live::Run;
use cosmos_crash::outcome::Outcome;
use cosmos_crash::remnants::Remnants;
use cosmos_gas::card::Card;
use cosmos_reference::belt_run::{Goal, Run as Game, heavies};
use cosmos_reference::planets::{HORIZONS_DAY, World, whole_on};
use cosmos_reference::system::System;
use cosmos_reference::whole::{SUN_RADIUS, ticks, time};
use glam::{DQuat, DVec3};

const MANY: usize = 100_000;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The solar system with our Moon on its way to the Earth: with this angle at the touch and
/// so many times the speed of a fall together, `far` touching distances away. `beside`: it
/// passes at so many of them.
fn thrown(angle: f64, speed: f64, far: f64, beside: Option<f64>) -> Vec<Body> {
    let mut all = whole_on(1, 1, HORIZONS_DAY).bodies;
    let earth = *all.iter().find(|b| b.id == World::Earth.id()).unwrap();
    let moon = all.iter_mut().find(|b| b.id == World::Moon.id()).unwrap();
    let gm = earth.gm + moon.gm;
    let touch = (earth.radius + moon.radius) * beside.unwrap_or(1.0);
    let fast = speed * (2.0 * gm / touch).sqrt();
    let (s, c) = angle.to_radians().sin_cos();
    // In a plane of its own, so that no axis is special.
    let (e, n) = (Vec3::new(0.6, 0.64, 0.48), Vec3::new(-0.8, 0.48, 0.36));
    let (mut x, mut v) = (e * touch, (n * s - e * c) * fast);
    let h = 1e-3 * (touch.powi(3) / gm).sqrt();
    let pull = |x: Vec3| x * (-gm / x.norm().powi(3));
    while x.norm() < far * touch {
        v -= pull(x) * (0.5 * h);
        x -= v * h;
        v -= pull(x) * (0.5 * h);
    }
    (moon.r, moon.v) = (earth.r + x, earth.v + v);
    all
}

fn day() -> f64 {
    let u = Units::new();
    AFTER * u.time
}

/// The body that a run has made of the two, at the moment `at`.
fn middle(all: &[Body], at: f64) -> Body {
    let mut then = System::new(1.0, SUN_RADIUS, all.to_vec());
    then.go(at);
    *then.get(World::Earth.id()).expect("the Earth is there")
}

struct Told {
    blow: Blow,
    outcome: Outcome,
    deeds: Vec<Deed>,
    bodies: Vec<Body>,
    gone: f64,
    /// Ticks from the start to the end.
    tick: u64,
}

/// All of it: seen coming, broken, counted and told.
fn story(card: &Card, start: &[Body]) -> Told {
    let system = System::new(1.0, SUN_RADIUS, start.to_vec());
    let (at, blow) = foresee(&system, 5.0 * day(), MANY, recipe).expect("they meet");
    // Nobody has broken them: they turn as on that day.
    let turns = |b: Body| Remnants::default().turns(&b, None, HORIZONS_DAY);
    let blow = blow.turning(blow.bodies.map(turns));
    let u = blow.units;
    // To a tick, where the run can be told something.
    let tick = ticks(at + day()) + 1;
    let long = blow.before + (time(tick) - at) / u.time;
    let mut run = Run::of_blow(card, &blow, MANY, FORMAT, 16);
    let heap = &run.first.0;
    let part = |t: bool| {
        let mass: f64 = (0..heap.pieces.len())
            .filter(|&i| heap.theia[i] == t)
            .map(|i| heap.mass(i))
            .sum();
        (mass, heap.middle(|i| heap.theia[i] == t))
    };
    let [(m, (x, v)), (n, (y, w))] = [false, true].map(part);
    // 1. Bodies to pieces.
    let near = |name: &str, off: f64| {
        println!("{name}: off by {:.4}%", 100.0 * off);
        assert!(off < 1e-3, "{name}: {off}");
    };
    let [a, b] = blow.recipes.map(|r| r.mass);
    near("mass of the pair", ((m + n) / (a + b) - 1.0).abs());
    near("mass of the smaller", (n / b - 1.0).abs());
    let mu = a * b / (a + b);
    near(
        "middle",
        ((v * m + w * n) / (mu * blow.v.length())).length(),
    );
    let turn = (y - x).cross(w - v) * (m * n / (m + n));
    let should = blow.x.cross(blow.v) * mu;
    near(
        "angular momentum",
        (turn - should).length() / should.length(),
    );
    // 8. The middles, over the Earth's radius.
    let place = (y - x).distance(blow.x);
    println!("the smaller one begins {place:.5} Earth radii beside its place");
    assert!(place < 0.01);

    run.go(card, long);
    let (heap, done) = run.state(card);
    let outcome = Outcome::of(&heap, 100);
    let (moved, slip) = heap.middle(|_| true);
    println!(
        "the middle of all pieces has moved by {:.4} Earth radii and goes at {:.3}% of the blow's speed (the pull is not the same both ways)",
        moved.length(),
        100.0 * slip.length() * (a + b) / (mu * blow.v.length())
    );
    let now = middle(start, time(tick));
    let settled = Settled::of(&blow, &run.first.0, &heap, &outcome);
    let maps = [DQuat::IDENTITY; 2];
    let own = after(&blow, &settled, &now, long - done, slip, maps, 100, 11)
        .expect("nothing else fell in");
    println!(
        "from {:.1} h before to {:.1} h after the touch, {:.3} units late",
        blow.before / cosmos_crash::world::HOUR,
        (done - blow.before) / cosmos_crash::world::HOUR,
        done - long
    );
    for (r, b) in outcome.rests.iter().zip(&own.bodies) {
        println!(
            "{:.4} of all, {:.0}% from the Moon, {} pieces, {:.2} Earth radii from the middle, body {}",
            r.mass / outcome.total,
            100.0 * r.theia,
            r.pieces,
            r.x.length(),
            b.id
        );
    }
    println!(
        "gone: {:.5} of all",
        own.gone / (blow.bodies[0].gm + blow.bodies[1].gm)
    );
    // 2. Nothing is lost.
    let before = blow.bodies[0].gm + blow.bodies[1].gm;
    let after: f64 = own.bodies.iter().map(|b| b.gm).sum::<f64>() + own.gone;
    assert!((after / before - 1.0).abs() < 1e-9);
    // 3. Of the pieces that are in no body the momentum is summed one by one.
    let free = (0..heap.pieces.len())
        .filter(|&i| outcome.of[i] == 255)
        .fold(DVec3::ZERO, |s, i| {
            s + (heap.pieces[i].v - slip) * heap.mass(i)
        });
    let of_bodies = (own.bodies.iter()).fold(DVec3::ZERO, |s, b| {
        let v = (b.v - now.v) * (1.0 / u.speed);
        s + blow.turn * DVec3::new(v.x, v.y, v.z) * (b.gm / u.mass)
    });
    let off =
        (free + of_bodies).length() / (mu * (blow.bodies[1].v - blow.bodies[0].v).norm() / u.speed);
    println!("momentum: off by {:.3}% of the blow's", 100.0 * off);
    assert!(off < 0.01, "{off}");
    // Before it is taken off: 2 to 3% at first.
    let raw = slip.length() * (a + b) / (mu * blow.v.length());
    assert!(raw < 0.1, "{raw}");
    Told {
        blow,
        outcome,
        deeds: own.deeds,
        bodies: own.bodies,
        gone: own.gone,
        tick,
    }
}

/// Point 7: a run to which this is told, saved, opened and replayed.
fn the_same_again(start: &[Body], told: &Told) {
    let mut first = whole_on(1, 1, HORIZONS_DAY);
    first.bodies = start.to_vec();
    first.hash = 0;
    let receipt = Receipt::default();
    let record = Record::new(first, receipt.clone()).expect("a run");
    let mut run = Game::new(heavies(record.start()), record, None, receipt.clone(), 8);
    run.begin().expect("it begins");
    // Steps are long, and in the last one it happens.
    while run.place().tick + run.belt().stride() < told.tick {
        run.go(Goal::ON, None, 1).expect("it goes on");
    }
    for deed in &told.deeds {
        run.act_at(told.tick, *deed).expect("the run takes it");
    }
    let list = &run.belt().whole.as_ref().expect("a whole run").now.list;
    for b in &told.bodies {
        let own = list.iter().find(|x| x.id == b.id).expect("it is there");
        assert_eq!(own, b);
    }
    run.go(Goal::ON, None, 5).expect("it goes on");
    let bytes = run.encode().expect("a file");
    let (record, last) = Record::decode(&bytes).expect("it can be read");
    let mut again = Game::new(heavies(record.start()), record, Some(last), receipt, 8);
    again.begin().expect("it begins");
    while again.is_behind() {
        again.go(Goal::ON, None, 1000).expect("it goes on");
    }
    assert_eq!(again.now(), run.now());
    assert_eq!(again.ended_the_same(), Some(true));
}

/// One test at a time has the card: opened by two at once, now and then none is found.
fn turn() -> std::sync::MutexGuard<'static, ()> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    TURN.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn all_of(t: &Told) -> f64 {
    t.blow.bodies[0].gm + t.blow.bodies[1].gm
}

#[test]
fn a_moon_falls_in_and_is_one_with_the_earth() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let start = thrown(45.0, 1.0, 12.0, None);
    let told = story(&card, &start);
    // 4.
    assert_eq!(told.bodies.len(), 1, "{:?}", told.outcome.rests);
    assert!(told.bodies[0].gm / all_of(&told) > 0.95);
    assert!(told.gone / all_of(&told) < 0.05);
    the_same_again(&start, &told);
}

#[test]
fn a_moon_grazes_and_flies_on() {
    let _turn = turn();
    let card = Card::new().expect("a graphics card");
    let start = thrown(60.0, 1.5, 12.0, None);
    let told = story(&card, &start);
    // 5.
    assert_eq!(told.bodies.len(), 2, "{:?}", told.outcome.rests);
    assert!(told.bodies[0].gm / told.blow.bodies[0].gm > 0.99);
    assert_eq!(told.bodies[1].look, World::Moon.look());
    the_same_again(&start, &told);
}

/// Point 8: where the pieces begin, the bodies of the run are.
#[test]
fn the_pieces_begin_where_the_bodies_are() {
    for (angle, fast) in [(0.0, 1.0), (45.0, 1.0), (60.0, 1.5), (30.0, 3.0)] {
        let all = System::new(1.0, SUN_RADIUS, thrown(angle, fast, 12.0, None));
        let (at, blow) = foresee(&all, 5.0 * day(), MANY, recipe).expect("they meet");
        let mut then = all.clone();
        then.go(at - blow.before * blow.units.time);
        let of = |w: World| *then.get(w.id()).expect("it is there");
        let (a, b) = (of(World::Earth), of(World::Moon));
        let off = blow.inside(DVec3::new(b.r.x - a.r.x, b.r.y - a.r.y, b.r.z - a.r.z)) - blow.x;
        println!(
            "{angle} degrees, {fast}: {:.6} Earth radii beside it",
            off.length()
        );
        assert!(off.length() < 0.01, "{off}");
    }
}

/// Point 6, and what cannot break is joined as before.
#[test]
fn a_pass_is_no_blow() {
    let near = thrown(90.0, 1.2, 12.0, Some(1.5));
    let all = System::new(1.0, SUN_RADIUS, near);
    assert!(foresee(&all, 3.0 * day(), MANY, recipe).is_none());
    let mut hit = thrown(45.0, 1.0, 12.0, None);
    let far = System::new(1.0, SUN_RADIUS, hit.clone());
    assert!(foresee(&far, 5.0 * day(), MANY, recipe).is_some());
    // Too few pieces for so small a one.
    assert!(foresee(&far, 5.0 * day(), 10_000, recipe).is_none());
    let moon = hit.iter_mut().find(|b| b.id == World::Moon.id()).unwrap();
    moon.look = World::Jupiter.look();
    let gas = System::new(1.0, SUN_RADIUS, hit);
    assert!(foresee(&gas, 5.0 * day(), MANY, recipe).is_none());
}

/// Two moons are bodies again after half a day and have fewer pieces; the Moon at the Earth
/// is as before.
#[test]
fn small_worlds_take_half_a_day() {
    use cosmos_crash::handover::{AFTER_STRONG, MANY_STRONG, lasts, pieces};
    let gm = |w: World| w.gm();
    let moons = 2.0 * gm(World::Moon);
    assert_eq!((pieces(moons), lasts(moons)), (MANY_STRONG, AFTER_STRONG));
    let ours = gm(World::Earth) + gm(World::Moon);
    assert_eq!((pieces(ours), lasts(ours)), (100_000, AFTER));
}

/// The rock of small worlds holds, and that of our Moon at the Earth. Nobody else's.
#[test]
fn who_has_strength() {
    use cosmos_crash::handover::holds;
    let of = |w: World| Body {
        id: w.id(),
        look: w.look(),
        gm: w.gm(),
        radius: w.radius(),
        r: Vec3::ZERO,
        v: Vec3::ZERO,
    };
    let two = |a, b| holds(&[of(a), of(b)]);
    assert!(two(World::Moon, World::Moon) && two(World::Mars, World::Moon));
    assert!(two(World::Earth, World::Moon));
    assert!(!two(World::Earth, World::Mars) && !two(World::Venus, World::Moon));
}

/// Our Moon is rock and stays nearly round until it touches the Earth; as a liquid it is an egg.
/// Only its pieces hold, not the Earth's (research/notes/collision-audit.md).
#[test]
fn the_moon_stays_round() {
    let card = &Card::new().expect("a card");
    let system = System::new(1.0, SUN_RADIUS, thrown(45.0, 1.0, 5.0, None));
    let (_, blow) = foresee(&system, 5.0 * day(), MANY, recipe).expect("they meet");
    // They turn as on that day.
    let turns = |b: Body| Remnants::default().turns(&b, None, HORIZONS_DAY);
    let blow = blow.turning(blow.bodies.map(turns));
    let (mut seen, mut begins) = (vec![], vec![]);
    for liquid in [false, true] {
        let mut run = match liquid {
            false => Run::of_blow(card, &blow, MANY, FORMAT, 16),
            true => Run::of_blow_as(card, &blow, MANY, FORMAT, 16, false),
        };
        begins.push(run.first.0.pieces.iter().map(|p| p.x).collect::<Vec<_>>());
        run.go(card, run.before);
        let (heap, _) = run.state(card);
        // Half of how far the Moon reaches along a way in the plane of the hit, but for its
        // outermost hundredth.
        let wide = |k: i32| {
            let (s, c) = f64::from(k * 5).to_radians().sin_cos();
            let own = (0..heap.pieces.len()).filter(|&i| heap.theia[i]);
            let mut all: Vec<f64> = own
                .map(|i| heap.pieces[i].x.dot(DVec3::new(c, s, 0.0)))
                .collect();
            all.sort_by(f64::total_cmp);
            all[all.len() * 99 / 100] - all[all.len() / 100]
        };
        let all: Vec<f64> = (0..36).map(wide).collect();
        let long =
            all.iter().copied().fold(0.0, f64::max) / all.iter().copied().fold(9.0, f64::min);
        println!("liquid {liquid}: the Moon is {long:.3} times as long as wide");
        seen.push(long);
        // Of iron, rock and ice alike: what is behind these numbers is the Moon's and nothing
        // before them is.
        let from = heap.first_of_theia().map(|n| n as usize);
        let ends = [heap.iron, heap.ice, heap.pieces.len()];
        for i in 0..heap.pieces.len() {
            let m = (0..3).find(|&m| i < ends[m]).expect("one of the three");
            assert_eq!(heap.theia[i], i >= from[m], "piece {i}");
        }
    }
    assert!(begins[0] == begins[1], "they come to rest otherwise");
    let [rock, melt] = seen[..] else {
        unreachable!()
    };
    assert!(rock < 1.15 && melt > 1.4, "{seen:?}");
}
