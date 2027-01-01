//! What must hold in research/notes/own-system.md, by its numbers there.

use super::*;
use crate::belt::{AU, Heavies};
use crate::belt_run::{Goal, Run, heavies, rehearse};
use crate::coming::about;
use crate::planets::{radius_of, unit_days};
use crate::whole::time;
use cosmos_core::belt_run::{DAY, FIRST_NEW, Record, Remnant, Start};
use cosmos_core::replay::Receipt;
use cosmos_core::rng::Rng;
use std::time::{Duration, Instant};

fn here() -> Receipt {
    Receipt {
        revision: "a test".into(),
        ..Receipt::default()
    }
}

fn open(record: Record, last: Option<cosmos_core::belt_run::Last>, keeps: usize) -> Run<Heavies> {
    let mut run = Run::new(heavies(record.start()), record, last, here(), keeps);
    run.begin().unwrap();
    run
}

fn new(keeps: usize) -> Run<Heavies> {
    open(Record::new(Start::empty(), here()).unwrap(), None, keeps)
}

fn thing(look: Look, gm: f64, r: Vec3) -> Body {
    Body {
        id: FIRST_NEW - 1,
        look,
        gm,
        radius: radius_of(look, gm),
        r,
        v: Vec3::ZERO,
    }
}

fn world(w: World, r: Vec3) -> Body {
    thing(w.look(), w.gm(), r)
}

/// `b` let go still, as the hand does it.
fn put(all: &System, b: Body) -> Body {
    let c = centre(all, None, b.gm, b.r);
    Body {
        v: round(&c, b.gm, b.r),
        ..b
    }
}

fn au(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0) * (1.0 / AU)
}

fn all(run: &Run<Heavies>) -> System {
    run.belt().all().unwrap().clone()
}

fn on(run: &mut Run<Heavies>, tick: u64) {
    while !run.go(Goal::before(tick), None, 1000).unwrap().reached {}
}

const DUE: [u64; 14] = [
    0, 0, 777, 20_013, 20_013, 41_777, 90_001, 120_064, 200_300, 200_301, 240_000, 300_005,
    300_005, 420_000,
];

/// What is done, one after the other, as everything stands at its time.
fn deeds(k: usize, run: &Run<Heavies>) -> Vec<Deed> {
    let h = run.belt();
    let (all, _) = h.all_at(time(DUE[k] - h.tick)).unwrap();
    let add = |b: Body| {
        let id = run.next_id();
        vec![Deed::Add(Body { id, ..put(&all, b) })]
    };
    let look = Look::STAR;
    let weigh = |id, after| {
        let (before, look) = match id {
            SUN => (all.sun, Look::STAR),
            _ => all.get(id).map(|b| (b.gm, b.look)).unwrap(),
        };
        Deed::Mass {
            id,
            before,
            after,
            radius: radius_of(look, after),
        }
    };
    match k {
        0 => add(world(World::Earth, au(1.0, 0.0))),
        1 => add(world(World::Jupiter, au(-3.0, 4.0))),
        2 => add(world(World::Saturn, au(0.0, 9.0))),
        // One beside the first, thrown at it: they become one.
        3 => {
            let earth = *all.get(100).unwrap();
            vec![Deed::Add(Body {
                id: run.next_id(),
                v: earth.v - earth.r * (0.2 / earth.r.norm()),
                ..world(World::Mars, earth.r * 1.002)
            })]
        }
        4 => add(thing(look, 0.4, au(30.0, -5.0))),
        5 => vec![Deed::Look {
            id: 101,
            look: World::Neptune.look(),
            radius: radius_of(World::Neptune.look(), World::Jupiter.gm()),
        }],
        6 => vec![weigh(100, 5e-4)],
        // The star goes, and the worlds fly on.
        7 => vec![Deed::Mass {
            id: SUN,
            before: all.sun,
            after: GHOST,
            radius: 7e-7,
        }],
        8 => add(world(World::Moon, au(2.0, 2.0))),
        // Another in its place, from the side and moving.
        9 => {
            let star = Body {
                v: Vec3::new(0.05, 0.02, 0.01),
                ..thing(look, 1.7, au(0.4, -0.3))
            };
            into_the_middle(&all, &star)
        }
        10 => add(world(World::Venus, au(0.7, 0.1))),
        11 => vec![Deed::Remove { id: 102 }],
        12 => vec![weigh(SUN, 0.9)],
        _ => vec![],
    }
}

/// Steps put together at random, and between them what is done.
fn play(run: &mut Run<Heavies>, from: usize, seed: u64) {
    let mut g = Rng::new(seed);
    let mut left = 0.0;
    for (k, due) in DUE.iter().enumerate().skip(from) {
        loop {
            left += g.range(0.0, 0.5) * g.uniform();
            let most = 1 + g.next_u64() as usize % 9;
            let went = run.go(Goal::before(*due), Some(left), most).unwrap();
            left = went.left.min(0.4);
            if went.reached {
                break;
            }
        }
        for d in deeds(k, run) {
            run.act_at(*due, d).unwrap();
        }
    }
}

/// 1: saved, opened and followed to the same bits, however the steps are put together.
#[test]
fn a_system_comes_back_to_the_last_bit() {
    let mut one = new(6);
    play(&mut one, 0, 1);
    let (end, file) = (one.now(), one.encode().unwrap());
    let events = one.record().events().to_vec();
    let joined = |e: &Event| matches!(e.deed, Deed::Ended { id: 103, .. });
    assert!(events.iter().any(joined), "two become one: {events:?}");
    for seed in 2..6 {
        let mut other = new(3);
        play(&mut other, 0, seed);
        assert_eq!(other.encode().unwrap(), file, "{seed}");
    }
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    for most in [1, 7, 1000] {
        let mut again = open(record.clone(), Some(last), 0);
        while again.is_behind() {
            again.go(Goal::ON, None, most).unwrap();
        }
        assert_eq!(again.ended_the_same(), Some(true));
        assert_eq!(again.now(), end);
        assert_eq!(again.encode().unwrap(), file);
        assert_eq!(all(&again), all(&one));
    }
}

/// 1: also after going back, and after undo and redo.
#[test]
fn going_back_and_undo_leave_no_trace() {
    let mut one = new(6);
    play(&mut one, 0, 1);
    let (end, file) = (one.now(), one.encode().unwrap());
    let mut g = Rng::new(5);
    for keeps in [1, 3, 40] {
        let mut run = new(keeps);
        run.keep_every(300_000_000);
        play(&mut run, 0, 9);
        for _ in 0..20 {
            let goal = Goal::before(g.next_u64() % DUE[13]);
            assert!(run.back_to(goal));
            while !run.seek(goal, 50).unwrap().reached {}
            assert_eq!(run.encode().unwrap(), file);
        }
        while !run.seek(Goal::ON, 50).unwrap().reached {}
        assert_eq!(run.now(), end);
    }
    let mark = one.mark();
    one.act(Deed::Remove { id: 101 }).unwrap();
    on(&mut one, 500_000);
    let (after, then) = (one.mark(), one.now());
    for _ in 0..2 {
        assert!(one.return_to(&mark));
        while !one.seek(mark.goal(), 9).unwrap().reached {}
        assert_eq!((one.now(), one.encode().unwrap()), (end, file.clone()));
        assert!(one.return_to(&after));
        while !one.seek(after.goal(), 9).unwrap().reached {}
        assert_eq!(one.now(), then);
    }
}

/// How near and how far `id` comes to what `about` says, in shares of the first distance.
fn range(run: &mut Run<Heavies>, id: u32, days: f64, of: impl Fn(&System) -> Vec3) -> [f64; 2] {
    let far = |run: &Run<Heavies>| {
        let all = all(run);
        (all.get(id).expect("it is there").r - of(&all)).norm()
    };
    let first = far(run);
    let (from, mut out) = (run.place().tick, [1.0f64; 2]);
    let parts = 2000;
    for k in 1..=parts {
        let to = from + (days / parts as f64 * k as f64) as u64 * DAY;
        on(run, to);
        let x = far(run) / first;
        out = [out[0].min(x), out[1].max(x)];
    }
    out
}

/// Days that one round takes at `at` about a mass `gm`.
fn round_days(at: f64, gm: f64) -> f64 {
    std::f64::consts::TAU * (at.powi(3) / gm).sqrt() * unit_days()
}

/// 4: whatever is let go still goes round, near and far.
#[test]
fn what_is_let_go_still_stays_as_far_out() {
    let mut things: Vec<Body> = [
        World::Moon,
        World::Mars,
        World::Earth,
        World::Neptune,
        World::Saturn,
        World::Jupiter,
    ]
    .map(|w| world(w, Vec3::ZERO))
    .to_vec();
    things.push(thing(Look::STAR, 0.5, Vec3::ZERO));
    for b in things {
        for far in [0.3, 1.0, 5.2, 30.0] {
            let mut run = new(0);
            let r = au(0.6 * far, -0.8 * far);
            let b = put(&all(&run), Body { r, ..b });
            run.act(Deed::Add(Body { id: 100, ..b })).unwrap();
            let days = 10.0 * round_days(r.norm(), 1.0 + b.gm);
            let [least, most] = range(&mut run, 100, days, |_| Vec3::ZERO);
            assert!(least > 0.97 && most < 1.03, "{b:?} {far}: {least} {most}");
        }
    }
}

/// 5: outside of two stars it goes round both.
#[test]
fn outside_of_two_stars_it_goes_round_both() {
    let middle = |all: &System| {
        let b = all.get(100).unwrap();
        b.r * (b.gm / (all.sun + b.gm))
    };
    for gm in [0.2, 1.0] {
        let mut run = new(0);
        let star = put(&all(&run), thing(Look::STAR, gm, au(1.0, 0.0)));
        run.act(Deed::Add(Body { id: 100, ..star })).unwrap();
        for (k, turn) in [0.3f64, 2.0, 4.5].into_iter().enumerate() {
            let id = 101 + k as u32;
            let r = au(4.0 * turn.cos(), 4.0 * turn.sin());
            let earth = put(&all(&run), world(World::Earth, r));
            run.act(Deed::Add(Body { id, ..earth })).unwrap();
            let days = 10.0 * round_days(r.norm(), 1.0 + gm);
            let [least, most] = range(&mut run, id, days, middle);
            println!("a star of {gm}, {turn}: {least:.3} to {most:.3}");
            assert!(least > 0.8 && most < 1.25, "{gm} {turn}: {least} {most}");
            run.act(Deed::Remove { id }).unwrap();
        }
    }
}

/// 6: a Moon beside an Earth is its moon.
#[test]
fn a_moon_beside_an_earth_stays_there() {
    for radii in [20.0, 40.0, 60.0] {
        let mut run = new(0);
        let earth = put(&all(&run), world(World::Earth, au(0.0, 1.0)));
        run.act(Deed::Add(Body { id: 100, ..earth })).unwrap();
        let r = earth.r + Vec3::new(0.6, 0.8, 0.0) * (radii * earth.radius);
        let c = centre(&all(&run), None, World::Moon.gm(), r);
        assert!(c.planet && c.gm == earth.gm);
        let moon = put(&all(&run), world(World::Moon, r));
        run.act(Deed::Add(Body { id: 101, ..moon })).unwrap();
        on(&mut run, 3653 * DAY);
        let all = all(&run);
        let moon = all.get(101).expect("it is there");
        assert_eq!(about(&all, moon), 100, "{radii}");
    }
}

/// 7: a star put into an empty middle moves nobody.
#[test]
fn a_new_star_in_the_middle_moves_nobody() {
    let mut run = new(0);
    for (k, w) in [World::Earth, World::Jupiter].into_iter().enumerate() {
        let b = put(&all(&run), world(w, au(1.0 + 4.0 * k as f64, 0.3)));
        run.act(Deed::Add(Body {
            id: 100 + k as u32,
            ..b
        }))
        .unwrap();
    }
    assert!(!is_vacant(&all(&run)));
    let away = Deed::Mass {
        id: SUN,
        before: 1.0,
        after: GHOST,
        radius: 7e-7,
    };
    run.act(away).unwrap();
    on(&mut run, 100 * DAY);
    let before = all(&run);
    assert!(is_vacant(&before));
    let star = Body {
        v: Vec3::new(0.1, -0.2, 0.05),
        ..thing(Look::STAR, 2.0, au(-3.0, 0.5))
    };
    for d in into_the_middle(&before, &star) {
        run.act(d).unwrap();
    }
    let after = all(&run);
    assert_eq!((after.sun, after.sun_radius), (star.gm, star.radius));
    for b in &before.list {
        let now = after.get(b.id).unwrap();
        assert!((now.r + star.r - b.r).norm() < 1e-15 * 100.0);
        assert!((now.v + star.v - b.v).norm() < 1e-15 * 100.0);
    }
    // In the very middle there is nothing to move.
    let still = Body {
        r: Vec3::ZERO,
        v: Vec3::ZERO,
        ..star
    };
    assert_eq!(into_the_middle(&before, &still).len(), 1);
}

/// 8: what `--break-worlds` writes down when a world has broken, here by hand.
#[test]
fn a_broken_world_is_in_the_file() {
    let mut run = new(3);
    let earth = put(&all(&run), world(World::Earth, au(1.0, 0.0)));
    run.act(Deed::Add(Body { id: 100, ..earth })).unwrap();
    let mars = Body {
        id: 101,
        v: earth.v - earth.r * (0.5 / earth.r.norm()),
        ..world(World::Mars, earth.r * 1.003)
    };
    run.act(Deed::Add(mars)).unwrap();
    // In the middle of a step, a little after they have become one.
    let then = 2 * DAY + 17;
    let now = run.belt().all_at(time(then)).unwrap().0;
    let left = *now.get(100).unwrap();
    assert!(now.get(101).is_none(), "they are one");
    let (look, gm) = (left.look, 0.9 * left.gm);
    let mut deeds = vec![
        Deed::Mass {
            id: 100,
            before: left.gm,
            after: gm,
            radius: radius_of(look, gm),
        },
        Deed::Move {
            id: 100,
            r: left.r,
            v: left.v,
        },
    ];
    let made = |id, iron| Deed::Remnant {
        id,
        of: Remnant {
            iron,
            ice: 0.0,
            turns: Vec3::new(10.0, -200.0, 3000.0),
            stands: [0.5, 0.5, -0.5, 0.5],
        },
    };
    deeds.push(made(100, 0.33));
    for (k, by) in [0.004, -0.006].into_iter().enumerate() {
        let gm = 0.03 * left.gm;
        let look = World::Mars.look();
        let piece = Body {
            id: 102 + k as u32,
            v: left.v + Vec3::new(0.0, 0.0, by * 20.0),
            ..thing(look, gm, left.r + Vec3::new(by, by, 0.0))
        };
        deeds.push(Deed::Add(piece));
        deeds.push(made(piece.id, 0.1));
    }
    for d in deeds {
        run.act_at(then, d).unwrap();
    }
    on(&mut run, 2000 * DAY);
    let file = run.encode().unwrap();
    let (record, last) = Record::decode(&file).unwrap();
    let mut again = open(record, Some(last), 0);
    while again.is_behind() {
        again.go(Goal::ON, None, 1000).unwrap();
    }
    assert_eq!(again.ended_the_same(), Some(true));
    assert_eq!(again.record().events(), run.record().events());
    let called =
        |run: &Run<Heavies>| [100, 101, 102, 103].map(|id| name(run.record().events(), id));
    assert_eq!(called(&again), called(&run));
    let piece = "A piece of Mars";
    assert_eq!(called(&again), ["Earth", "Mars", piece, piece]);
    // It broke by itself, and nobody is told that they did it.
    let says: Vec<_> = told(run.record().events()).into_iter().collect();
    let says: Vec<_> = says.iter().map(|t| (t.text.as_str(), t.by_hand)).collect();
    assert_eq!(says, [("Earth put in, Mars put in", 2), ("Earth broke", 0)]);
}

/// Names follow from what was done, and nobody's changes because of somebody else.
#[test]
fn everything_has_a_name_of_its_own() {
    let at = |deed| Event { tick: 0, deed };
    let add = |id, look| {
        at(Deed::Add(Body {
            id,
            ..thing(look, 1e-6, Vec3::ZERO)
        }))
    };
    let dress = |id, look| {
        at(Deed::Look {
            id,
            look,
            radius: 1e-5,
        })
    };
    let (earth, mars) = (World::Earth.look(), World::Mars.look());
    let all = [
        add(100, earth),
        add(101, earth),
        add(102, Look::STAR),
        dress(100, mars),
        at(Deed::Remove { id: 101 }),
        add(103, earth),
        dress(103, earth),
        add(104, Look(15)),
        dress(100, earth),
    ];
    let names = |n: usize| [SUN, 100, 101, 102, 103, 104].map(|id| name(&all[..n], id));
    assert_eq!(
        names(8),
        ["Star", "Mars", "Earth 2", "Star 2", "Earth 3", "Titan"]
    );
    assert_eq!(names(9)[1], "Earth 4");
}

/// 9: going back a hundred years, or undoing, with ten bodies. The time is said and not
/// tested, but for one that no machine should need.
#[test]
fn going_back_is_quick() {
    let mut run = new(48);
    for k in 0..10 {
        let far = 0.4 * 1.6f64.powi(k);
        let w = World::ALL[k as usize % 9];
        let b = world(w, au(far * (k as f64).cos(), far * (k as f64).sin()));
        let b = put(&all(&run), b);
        run.act(Deed::Add(Body {
            id: 100 + k as u32,
            ..b
        }))
        .unwrap();
    }
    let year = 365 * DAY;
    on(&mut run, 400 * year);
    println!("{} moments, {} steps", run.kept(), run.place().steps);
    for back in [399, 300, 200, 1] {
        let goal = Goal::before(back * year);
        let begun = Instant::now();
        assert!(run.back_to(goal));
        while !run.seek(goal, 1000).unwrap().reached {}
        let took = begun.elapsed();
        println!("to year {back}: {took:?}");
        assert!(took < Duration::from_secs(20));
        while !run.seek(Goal::ON, 1000).unwrap().reached {}
    }
}

/// 3: a cut or scrambled file is refused, or can be opened and nobody waits.
#[test]
fn a_scrambled_system_stops_nobody() {
    let mut run = new(1);
    play(&mut run, 0, 1);
    let file = run.encode().unwrap();
    for n in (0..file.len()).step_by(7) {
        assert!(Record::decode(&file[..n]).is_err(), "cut at {n}");
    }
    let mut g = Rng::new(12);
    let (mut good, body) = (0, file.len() - 8);
    for _ in 0..200 {
        let mut bad = file.clone();
        for _ in 0..=g.next_u64() % 3 {
            bad[g.next_u64() as usize % body] ^= 1 << (g.next_u64() % 8);
        }
        let mut h = cosmos_core::hash::StableHasher::default();
        h.bytes(&bad[..body]);
        bad[body..].copy_from_slice(&h.finish().to_le_bytes());
        let Ok((record, last)) = Record::decode(&bad) else {
            continue;
        };
        let begun = Instant::now();
        good += rehearse(&record, last, Duration::from_millis(500)).is_ok() as u32;
        assert!(begun.elapsed() < Duration::from_secs(20));
    }
    println!("{good} of 200 could be opened");
}

fn system(sun: f64, list: Vec<Body>) -> System {
    System::new(sun, crate::whole::SUN_RADIUS, list)
}

fn numbered(id: u32, b: Body) -> Body {
    Body { id, ..b }
}

/// Two stars far apart: what is beside a world at the second is held by that only as far as
/// the second star leaves it to it, and else goes round that star.
#[test]
fn a_heavier_neighbour_takes_what_a_world_would_hold() {
    let star = numbered(100, thing(Look::STAR, 1.0, au(10.0, 0.0)));
    let jupiter = numbered(101, world(World::Jupiter, au(10.5, 0.0)));
    let all = system(1.0, vec![star, jupiter]);
    let gm = World::Moon.gm();
    // By the middle alone it would rule 0.7 au there. The star leaves it 0.035.
    let near = centre(&all, None, gm, au(10.51, 0.0));
    assert_eq!((near.planet, near.gm), (true, jupiter.gm));
    let far = centre(&all, None, gm, au(10.6, 0.0));
    assert_eq!((far.planet, far.gm), (true, star.gm));
    // And let go still it stays there: 0.03 of a round away it would be lost at Jupiter's pace.
    let mut run = new(0);
    run.act(Deed::Add(Body {
        v: round(
            &centre(&self::all(&run), None, star.gm, star.r),
            star.gm,
            star.r,
        ),
        ..star
    }))
    .unwrap();
    let r = star.r + au(0.6, 0.0);
    let mars = put(&self::all(&run), world(World::Mars, r));
    run.act(Deed::Add(numbered(101, mars))).unwrap();
    let days = 10.0 * round_days(0.6 / AU, 1.0);
    let [least, most] = range(&mut run, 101, days, |all| all.get(100).unwrap().r);
    assert!(least > 0.9 && most < 1.1, "{least} {most}");
}

/// Among the real planets everything rules as far as it did, but for the Moon: the Earth
/// leaves it 60,000 km. And each goes about what it did.
#[test]
fn the_real_planets_rule_as_far_as_before() {
    for day in [0.0, 100.0, 4000.0] {
        let mut all = system(
            1.0,
            crate::planets::all_on(crate::planets::HORIZONS_DAY + day),
        );
        for b in &all.list {
            let was = rules(all.sun, b.gm, b.r);
            let is = reach_in(&all, b);
            if World::of(b.look) == Some(World::Moon) {
                let km = is * crate::planets::UNIT_KM;
                assert!((56_000.0..66_000.0).contains(&km), "{km}");
                assert!(is < was);
            } else {
                assert_eq!(is.to_bits(), was.to_bits(), "{:?}", b.look);
            }
            let to = match World::of(b.look) {
                Some(World::Moon) => World::Earth.id(),
                _ => SUN,
            };
            assert_eq!(about(&all, b), to);
        }
        // Something small near each is held by it, as before.
        for w in World::ALL {
            let p = *all.get(w.id()).unwrap();
            let far = 0.2 * reach_in(&all, &p).min(rules(1.0, p.gm, p.r));
            let r = p.r + Vec3::new(far, 0.0, 0.0);
            let v = p.v + Vec3::new(0.0, (p.gm / far).sqrt(), 0.0);
            let small = Body {
                id: 100,
                gm: 1e-12,
                r,
                v,
                ..p
            };
            all.list.push(small);
            assert_eq!(about(&all, &small), w.id());
            all.list.pop();
        }
    }
}

/// The star in the middle is gone and another one is there: all goes round that.
#[test]
fn an_empty_middle_leaves_the_heaviest_star() {
    let mut run = new(0);
    let star = put(&all(&run), thing(Look::STAR, 0.5, au(6.0, 0.0)));
    run.act(Deed::Add(numbered(100, star))).unwrap();
    assert!(lead(&all(&run), None).is_none() && !wants_a_star(&all(&run)));
    let away = Deed::Mass {
        id: SUN,
        before: 1.0,
        after: GHOST,
        radius: 7e-7,
    };
    run.act(away).unwrap();
    let now = all(&run);
    assert_eq!(star_left(&now).map(|b| b.id), Some(100));
    assert!(is_vacant(&now) && !wants_a_star(&now));
    let of_star = |all: &System| all.get(100).unwrap().r;
    // First right beside where the other one was. Later that place is far behind.
    for (k, off) in [au(-5.7, 0.1), au(1.0, 0.0), au(-9.0, 3.0)]
        .into_iter()
        .enumerate()
    {
        let r = of_star(&all(&run)) + off;
        let c = centre(&all(&run), None, World::Earth.gm(), r);
        assert_eq!((c.planet, c.gm), (false, 0.5));
        let id = 101 + k as u32;
        let earth = put(&all(&run), world(World::Earth, r));
        run.act(Deed::Add(numbered(id, earth))).unwrap();
        let far = (r - of_star(&all(&run))).norm();
        assert_eq!(about(&all(&run), all(&run).get(id).unwrap()), 100);
        let days = round_days(far, 0.5);
        let is = way(&all(&run), all(&run).get(id).unwrap());
        let Way::Round { whom, days: is } = is else {
            panic!("{k}: {is:?}")
        };
        assert!(
            whom == [100] && (is / days - 1.0).abs() < 1e-3,
            "{is} {days}"
        );
        let [least, most] = range(&mut run, id, 5.0 * days, of_star);
        assert!(least > 0.97 && most < 1.03, "{k}: {least} {most}");
        run.act(Deed::Remove { id }).unwrap();
    }
    let now = all(&run);
    assert_eq!(way(&now, now.get(100).unwrap()), Way::Leads);
    run.act(Deed::Remove { id: 100 }).unwrap();
    assert!(wants_a_star(&all(&run)));
}

/// The year of a world outside of two stars is that round both, wherever it stands on its way
/// and wherever they do.
#[test]
fn the_year_round_two_stars_stays_what_it_is() {
    for (gm, far) in [(1.0, 3.0), (0.2, 3.0), (2.5, 3.5)] {
        let mut run = new(0);
        let star = put(&all(&run), thing(Look::STAR, gm, au(1.0, 0.0)));
        run.act(Deed::Add(numbered(100, star))).unwrap();
        let middle = star.r * (gm / (1.0 + gm));
        let earth = put(&all(&run), world(World::Earth, middle - au(far, 0.0)));
        run.act(Deed::Add(numbered(101, earth))).unwrap();
        let year = round_days(far / AU, 1.0 + gm);
        for k in 1..200 {
            on(&mut run, k * 20 * DAY);
            let now = all(&run);
            let is = way(&now, now.get(101).unwrap());
            let Way::Round { whom, days } = is else {
                panic!("{gm} {k}: {is:?}")
            };
            assert_eq!(whom, [SUN, 100], "{gm} {k}");
            assert!((days / year - 1.0).abs() < 0.25, "{gm} {k}: {days} {year}");
        }
        let now = all(&run);
        let two = way(&now, now.get(100).unwrap());
        let Way::Round { whom, .. } = two else {
            panic!("{two:?}")
        };
        assert_eq!(whom, [SUN]);
    }
    // One that is thrown away leaves.
    let fast = Body {
        v: Vec3::new(0.0, 9.0, 0.0),
        ..numbered(100, world(World::Earth, au(1.0, 0.0)))
    };
    assert_eq!(way(&system(1.0, vec![fast]), &fast), Way::Leaves);
}

/// What the line of time says: one line for each moment, and the right words for the star.
#[test]
fn what_was_done_is_told_by_the_moment() {
    let mut run = new(3);
    play(&mut run, 0, 1);
    let says: Vec<_> = told(run.record().events()).into_iter().collect();
    let says: Vec<_> = says.iter().map(|t| (t.text.as_str(), t.by_hand)).collect();
    assert_eq!(
        says,
        [
            ("Earth put in, Jupiter put in", 2),
            ("Saturn put in", 1),
            ("Mars put in, Star 2 put in", 2),
            ("Neptune from now on", 1),
            ("Earth changed", 1),
            ("Star put away", 1),
            ("Moon put in", 1),
            ("A new star", 1),
            ("Venus put in", 1),
            ("Saturn put away, Star changed", 2),
        ]
    );
    // Many at once are not all named.
    let many: Vec<_> = (0..6u8)
        .map(|k| {
            let b = numbered(100 + k as u32, thing(Look(1 + k), 1e-6, Vec3::ZERO));
            Event {
                tick: 5,
                deed: Deed::Add(b),
            }
        })
        .collect();
    let one = told(&many);
    assert_eq!((one.len(), one[0].by_hand), (1, 6));
    let text = "Mercury put in, Venus put in, Earth put in and 3 more";
    assert_eq!(one[0].text, text);
}

/// The ring is that of whoever looked like Saturn first, and not of the lowest number.
#[test]
fn whoever_looked_like_that_first_comes_first() {
    let saturn = World::Saturn.look();
    let at = |deed| Event { tick: 0, deed };
    let add = |id, look| at(Deed::Add(numbered(id, thing(look, 1e-6, Vec3::ZERO))));
    let dress = |id, look| {
        at(Deed::Look {
            id,
            look,
            radius: 1e-5,
        })
    };
    let all = [
        add(100, World::Earth.look()),
        add(101, saturn),
        dress(100, saturn),
        dress(101, World::Mars.look()),
        dress(101, saturn),
        at(Deed::Remove { id: 100 }),
    ];
    assert_eq!(by_look(&all[..3], saturn), [101, 100]);
    assert_eq!(by_look(&all[..5], saturn), [100, 101]);
    assert_eq!(by_look(&all, saturn), [101]);
}
