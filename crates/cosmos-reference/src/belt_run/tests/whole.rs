//! Runs in which everything is a body.

use super::*;
use crate::planets::{HORIZONS_DAY, World, radius_of, whole_on};
use crate::system::System;
use crate::whole::{SUN_RADIUS, time};
use cosmos_core::belt_run::{GHOST, SUN};

fn new(keeps: usize, room: usize) -> Run<Few> {
    let start = whole_on(3, 100_000_000, HORIZONS_DAY);
    open(Record::new(start, here()).unwrap(), None, keeps, room)
}

fn thrown(id: u32, gm: f64) -> Body {
    let look = Look::STAR;
    Body {
        id,
        look,
        gm,
        radius: radius_of(look, gm),
        r: Vec3::new(-3.0, -2.1, 1.0),
        v: Vec3::new(1.1, 0.33, -0.33),
    }
}

/// When each deed is done, in ticks. Hardly any of them ends a day.
const DUE: [u64; 9] = [
    20_013, 20_014, 41_777, 90_001, 200_064, 300_300, 300_301, 340_000, 600_000,
];

fn deed(k: usize, run: &Run<Few>) -> Deed {
    let all = |id| *run.belt().h.all().unwrap().get(id).unwrap();
    let moon = World::Moon.id();
    match k {
        0 => Deed::Add(thrown(100, 0.5)),
        // The Moon is let go.
        1 => Deed::Move {
            id: moon,
            r: all(moon).r,
            v: all(moon).v * 1.1,
        },
        // Venus stops and falls into the Sun.
        2 => Deed::Move {
            id: World::Venus.id(),
            r: all(World::Venus.id()).r,
            v: all(World::Venus.id()).v * 0.01,
        },
        3 => Deed::Mass {
            id: 100,
            before: 0.5,
            after: 0.8,
            radius: radius_of(Look::STAR, 0.8),
        },
        4 => Deed::Mass {
            id: SUN,
            before: run.belt().h.sun(),
            after: 0.6,
            radius: radius_of(Look::STAR, 0.6),
        },
        // The Sun gets a push.
        5 => Deed::Move {
            id: SUN,
            r: Vec3::new(0.01, 0.0, 0.0),
            v: Vec3::new(0.0, 0.05, 0.02),
        },
        6 => Deed::Remove { id: 100 },
        _ => Deed::Mass {
            id: SUN,
            before: 0.6,
            after: GHOST,
            radius: 7e-7,
        },
    }
}

/// Like the one for runs of version 1, but what is done happens in the middle of steps.
fn play(run: &mut Run<Few>, deeds: std::ops::Range<usize>, seed: u64) {
    let mut g = Rng::new(seed);
    let mut left = 0.0;
    for k in deeds {
        loop {
            left += g.range(0.0, 0.5) * g.uniform();
            let goal = Goal::before(DUE[k]);
            let went = run.go(goal, Some(left), 1 + g.next_u64() as usize % 9);
            let went = went.unwrap();
            left = went.left.min(0.4);
            if went.reached {
                break;
            }
        }
        if k < 8 {
            let d = deed_then(k, run);
            run.act_at(DUE[k], d).unwrap();
        }
    }
}

/// Deed `k` as the player sees things at its time, between two steps.
fn deed_then(k: usize, run: &Run<Few>) -> Deed {
    let h = &run.belt().h;
    let (now, _) = h.all_at(time(DUE[k] - h.tick)).unwrap();
    let at = |id| (*now.get(id).unwrap(), 0);
    match deed(k, run) {
        Deed::Move { id, .. } if id != SUN => {
            let b = at(id).0;
            let by = if k == 1 { 1.1 } else { 0.01 };
            Deed::Move {
                id,
                r: b.r,
                v: b.v * by,
            }
        }
        d => d,
    }
}

fn whole() -> Run<Few> {
    let mut run = new(6, 6);
    play(&mut run, 0..9, 1);
    run
}

/// Frames and speed leave no trace, and a replay ends in the same bits.
#[test]
fn deeds_in_the_middle_of_steps_leave_no_other_trace() {
    let mut one = whole();
    let (end, file) = (state(&one), one.encode().unwrap());
    let events = one.record().events();

    let sun = Deed::Ended {
        id: World::Venus.id(),
        how: End::HitPlanet,
    };
    assert!(events.iter().any(|e| e.deed == sun), "Venus is in the Sun");
    assert_eq!(events.iter().filter(|e| e.deed.is_change()).count(), 8);
    for seed in 2..6 {
        let mut other = new(3, 3);
        play(&mut other, 0..9, seed);
        assert_eq!(state(&other), end);
        assert_eq!(other.encode().unwrap(), file);
    }
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    for most in [1, 7, 1000] {
        let mut again = open(record.clone(), Some(last), 0, 0);
        while again.is_behind() {
            again.go(Goal::ON, None, most).unwrap();
        }
        assert_eq!(state(&again), end, "{most} steps at a time");
        assert_eq!(again.ended_the_same(), Some(true));
    }
}

/// Moons of Saturn that become bodies in the middle of a step, meet and leave a part behind:
/// saved, opened and replayed to the last bit (research/notes/strength.md, point 19).
#[test]
fn moons_of_saturn_are_replayed_to_the_last_bit() {
    use crate::satellites::{SATELLITES, look};
    let saturn = World::Saturn.id();
    let play = |most: usize| {
        let mut run = new(3, 3);
        let at = 20_013;
        while !run.go(Goal::before(at), None, most).unwrap().reached {}
        let h = &run.belt().h;
        let (now, _) = h.all_at(time(at - h.tick)).unwrap();
        let home = *now.get(saturn).unwrap();
        let moon = |name: &str, id: u32| {
            let k = SATELLITES.iter().position(|m| m.name == name).unwrap();
            let (r, v) = SATELLITES[k].state(HORIZONS_DAY);
            Body {
                id,
                look: look(k),
                gm: SATELLITES[k].gm(),
                radius: SATELLITES[k].radius(),
                r: home.r + r,
                v: home.v + v,
            }
        };
        let (rhea, mut dione) = (moon("Rhea", 100), moon("Dione", 101));
        // A little beside it, and coming.
        let e = (rhea.r - home.r) * (1.0 / (rhea.r - home.r).norm());
        dione.r = rhea.r - e * (20.0 * rhea.radius);
        dione.v = rhea.v + e * 0.1;
        run.act_at(at, Deed::Add(rhea)).unwrap();
        run.act_at(at, Deed::Add(dione)).unwrap();
        while !run.go(Goal::before(40_000), None, most).unwrap().reached {}
        run
    };
    let mut one = play(1);
    let (end, file) = (state(&one), one.encode().unwrap());
    let events = one.record().events();
    let met = |e: &&cosmos_core::belt_run::Event| matches!(e.deed, Deed::Ended { id: 101, .. });
    assert!(events.iter().any(|e| met(&e)), "they meet: {events:?}");
    assert_eq!(play(9).encode().unwrap(), file);
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    for most in [1, 7, 1000] {
        let mut again = open(record.clone(), Some(last), 0, 0);
        while again.is_behind() {
            again.go(Goal::ON, None, most).unwrap();
        }
        assert_eq!(state(&again), end, "{most} steps at a time");
        assert_eq!(again.ended_the_same(), Some(true));
    }
}

/// Back to anywhere, also to between two steps, and on again.
#[test]
fn going_back_is_exact() {
    let mut plain = whole();
    let (end, file) = (state(&plain), plain.encode().unwrap());
    let changes: Vec<usize> = (0..plain.record().events().len())
        .filter(|&k| plain.record().events()[k].deed.is_change())
        .collect();
    let mut g = Rng::new(8);
    for (keeps, room) in [(1, 1), (3, 3), (40, 40), (6, 2)] {
        let mut run = new(keeps, room);
        play(&mut run, 0..9, 7);
        let mut seen: Vec<(Goal, State)> = vec![];
        for _ in 0..30 {
            let goal = match g.next_u64() % 6 {
                0 => Goal::ON,
                1 => Goal::before(DUE[g.next_u64() as usize % 8]),
                _ => Goal::before(g.next_u64() % 700_000),
            };
            walk(&mut run, goal);
            let now = state(&run);
            assert!(now.0.tick <= goal.tick);
            match seen.iter().find(|s| s.0 == goal) {
                Some(s) => assert_eq!(s.1, now, "{goal:?}"),
                None => seen.push((goal, now)),
            }
            assert_eq!(run.encode().unwrap(), file, "nothing is lost");
        }
        walk(&mut run, Goal::ON);
        assert_eq!(state(&run), end);
        // Back to before a deed, and the rest again by hand.
        for k in 0..8 {
            let e = plain.record().events()[changes[k]];
            walk(&mut run, Goal::before(e.tick));
            let d = deed_then(k, &run);
            assert_eq!(d, e.deed, "{k}: it looks the same");
            run.act_at(DUE[k], d).unwrap();
            play(&mut run, k + 1..9, 20 + k as u64);
            assert_eq!(state(&run), end, "again from {k}");
            assert_eq!(run.encode().unwrap(), file);
        }
    }
}

fn on(run: &mut Run<Few>, goal: Goal) {
    while !run.go(goal, None, 1000).unwrap().reached {}
}

/// Undo: as if the deed had never been done. And redo.
#[test]
fn undone_is_undone() {
    let mut run = new(4, 4);
    play(&mut run, 0..4, 5);
    let never = {
        let mut other = new(4, 4);
        play(&mut other, 0..4, 6);
        on(&mut other, Goal::before(400_000));
        state(&other)
    };
    // Somewhere between two steps, some days after the last thing that was done.
    on(&mut run, Goal::before(150_000));
    let (mark, before) = (run.mark(), state(&run));
    let h = &run.belt().h;
    let tick = h.tick + h.stride() / 2 + 3;
    run.act_at(tick, Deed::Add(thrown(101, 3.0))).unwrap();
    // And another at once.
    run.act(Deed::Remove { id: 100 }).unwrap();
    on(&mut run, Goal::before(200_000));
    let (after, then) = (run.mark(), state(&run));
    for _ in 0..3 {
        assert!(run.return_to(&mark));
        while !run.seek(mark.goal(), 9).unwrap().reached {}
        assert_eq!(state(&run), before);
        assert_eq!(run.record(), &mark.record);
        assert!(run.return_to(&after));
        while !run.seek(after.goal(), 9).unwrap().reached {}
        assert_eq!(state(&run), then);
        assert_eq!(run.record(), &after.record);
    }
    run.return_to(&mark);
    while !run.seek(mark.goal(), 9).unwrap().reached {}
    on(&mut run, Goal::before(400_000));
    assert_eq!(state(&run), never, "the cut is gone too");
}

/// What the asteroids do does not depend on what else is there: a body without mass on
/// the way of one goes with it, through all that may become of the Sun.
#[test]
fn an_asteroid_stays_with_a_body_without_mass() {
    let start = whole_on(3, 100_000_000, HORIZONS_DAY);
    let run = open(Record::new(start, here()).unwrap(), None, 1, 1);
    let mut few = run.belt().clone();
    let Few { h, all, .. } = &mut few;
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    all.clear();
    let mut dust = vec![];
    for k in 0..5 {
        let r = Vec3::new(0.45 + 0.05 * k as f64, 0.1 * k as f64, 0.01);
        let v = Vec3::new(-0.2, 1.0, 0.05) * (1.0 / r.norm()).sqrt();
        all.push(Asteroid::new(r, v, &now));
        dust.push(Body {
            r,
            v,
            ..thrown(200 + k, 1e-13)
        });
    }
    let mut list = h.all().unwrap().list.clone();
    list.extend(dust.iter().map(|d| Body { radius: 1e-9, ..*d }));
    *h = Heavies::of_all(list);
    // Only what the asteroids feel.
    h.whole = Some({
        let mut w = h.whole.clone().unwrap();
        let mut now = (*w.now).clone();
        now.list
            .retain(|b| b.gm == 1e-13 || b.gm > crate::whole::PULLS);
        w.now = std::sync::Arc::new(now);
        w
    });
    few.before = few.h.dt();
    let off = |few: &Few| {
        let h = &few.h;
        let (now, before) = moment::<f64>(h.sun(), h.dt(), &h.moons.list, few.before);
        let one = |(k, a): (usize, &Asteroid)| {
            let dust = h.all().unwrap().get(200 + k as u32).unwrap();
            assert!(!a.lost());
            (a.state(before, &now).0 - dust.r).norm() / dust.r.norm()
        };
        few.all.iter().enumerate().map(one).fold(0.0, f64::max)
    };
    let mut worst: Vec<f64> = vec![];
    let sun = |after: f64| Deed::Mass {
        id: SUN,
        before: 0.0,
        after,
        radius: radius_of(Look::STAR, after),
    };
    for (tick, deed) in [
        (9_000, None),
        (9_100, Some(sun(3.0))),
        (12_001, None),
        (
            12_345,
            Some(Deed::Move {
                id: SUN,
                r: Vec3::new(0.02, -0.01, 0.0),
                v: Vec3::new(0.1, 0.1, 0.1),
            }),
        ),
        (14_000, Some(sun(0.3))),
        // Saturn is dropped into the Sun.
        (
            14_100,
            Some(Deed::Move {
                id: 1,
                r: Vec3::new(0.05, 0.0, 0.0),
                v: Vec3::new(0.0, 0.05, 0.0),
            }),
        ),
        (16_000, None),
    ] {
        few.h.until(Some(tick));
        while few.h.tick < tick {
            few.advance(1, None);
        }
        worst.push(off(&few));
        if let Some(d) = deed {
            few.change(&d);
            worst.push(off(&few));
        }
    }
    println!("{worst:?}");
    let sun = few.h.sun();
    assert!((sun / (0.3 + World::Saturn.gm()) - 1.0).abs() < 1e-12);
    assert!(worst.iter().all(|&x| x < 1e-3), "{worst:?}");
}

/// The bodies go their way in days, whoever asks when and however long the asteroids'
/// steps are.
#[test]
fn nobody_changes_the_way_by_looking() {
    let mut h = heavies(&whole_on(3, 1, HORIZONS_DAY));
    let mut plain = System::new(1.0, SUN_RADIUS, h.all().unwrap().list.clone());
    let mut g = Rng::new(4);
    while h.tick < 60 * crate::belt::TICKS {
        let (all, _) = h.all_at(g.range(0.0, 3.0 * h.dt())).unwrap();
        assert_eq!(all.list.len(), 9);
        if g.next_u64().is_multiple_of(9) {
            // Another who has not seen any of it.
            h.whole.as_mut().unwrap().forget();
        }
        if g.next_u64().is_multiple_of(9) {
            h.look_ahead(700.0);
        }
        h.step();
    }
    for _ in 0..h.tick / DAY {
        plain.go(time(DAY));
    }
    assert_eq!(h.all().unwrap(), &plain);
}

/// Any build on any computer ends in these bits, or saved runs would end otherwise there.
#[test]
fn the_bits_of_a_whole_run() {
    let run = whole();
    let mut h = StableHasher::default();
    let all = run.belt().h.all().unwrap();
    h.u64(all.sun.to_bits());
    for b in &all.list {
        for x in [b.gm, b.r.x, b.r.y, b.r.z, b.v.x, b.v.y, b.v.z] {
            h.u64(x.to_bits());
        }
    }
    let end = (run.belt().h.tick, h.finish(), run.belt().hash());
    assert_eq!(
        end,
        (
            598_048,
            1_566_543_589_432_065_295,
            15_393_391_413_056_787_323
        )
    );
}

/// A saved run that begins with `bodies` and goes on for so many days.
fn saved(bodies: Vec<Body>, days: u64) -> Result<Vec<u8>, String> {
    let start = Start {
        bodies,
        ..whole_on(3, 1000, HORIZONS_DAY)
    };
    let record = Record::new(start, here()).map_err(|e| e.to_string())?;
    let h = heavies(record.start());
    let mut run = Run::new(h, record, None, here(), 0);
    run.begin()?;
    let goal = Goal::before(days * DAY);
    loop {
        let went = run.go(goal, None, 1000)?;
        if went.stuck {
            return Err("stuck".into());
        }
        if went.reached {
            return run.encode();
        }
    }
}

/// Opened as a player opens it, within so many milliseconds.
fn opened(file: &[u8], most: u128) -> Result<(), String> {
    let begun = std::time::Instant::now();
    let (record, last) = Record::decode(file).map_err(|e| e.to_string())?;
    let end = rehearse(&record, last, Duration::from_secs(1));
    let took = begun.elapsed().as_millis();
    assert!(took < most, "{took} ms");
    end
}

fn heavy(id: u32, r: Vec3, v: Vec3) -> Body {
    Body {
        id,
        look: Look::STAR,
        gm: 0.01,
        radius: radius_of(Look::STAR, 0.1),
        r,
        v,
    }
}

/// More heavy bodies than the kernel of the ring can take: as many as a run may have.
#[test]
fn twenty_heavy_bodies_are_saved_and_opened() {
    for n in 9..=20 {
        let one = |k: u32| {
            let far = 1.0 + 0.6 * k as f64;
            let (s, c) = (2.4 * k as f64).sin_cos();
            let v = 1.0 / far.sqrt();
            heavy(
                k,
                Vec3::new(far * c, far * s, 0.0),
                Vec3::new(-v * s, v * c, 0.0),
            )
        };
        let file = saved((0..n).map(one).collect(), 2000).unwrap();
        opened(&file, 5000).unwrap();
    }
    let too_many = (0..21).map(|k| heavy(k, Vec3::new(1.0 + k as f64, 0.0, 0.0), Vec3::ZERO));
    assert!(saved(too_many.collect(), 1).is_err());
}

/// Two that all but touch and are very small would go round each other in no time. They are
/// refused, and what is just let in ends the run soon, and nobody waits for it.
#[test]
fn small_heavy_things_close_together_stop_nobody() {
    let pair = |radius: f64, apart: f64, gm: f64| {
        let r = Vec3::new(1.0, 0.0, 0.0);
        let v = Vec3::new(0.0, 0.5, 0.0);
        let round = Vec3::new(0.0, 0.5 * (2.0 * gm / apart).sqrt(), 0.0);
        let one = |id, r, v| Body {
            gm,
            radius,
            ..heavy(id, r, v)
        };
        let off = Vec3::new(0.5 * apart, 0.0, 0.0);
        vec![one(0, r - off, v - round), one(1, r + off, v + round)]
    };
    let why = saved(pair(1e-9, 1e-7, 1e-5), 10).unwrap_err();
    assert!(why.contains("size"), "{why}");
    let mut stuck = 0;
    for gm in [1e-9, 1e-6, 1e-4, 3e-3] {
        let least = cosmos_core::belt_run::least_radius(gm);
        for far in [2.001, 2.5, 4.0, 30.0] {
            let begun = std::time::Instant::now();
            let bodies = pair(least, far * least, gm);
            // Three years, in which only seconds are for a file whose maker had more.
            let start = Start {
                bodies,
                ..whole_on(3, 1000, HORIZONS_DAY)
            };
            let record = Record::new(start, here()).unwrap();
            let h = heavies(record.start());
            let mut run = Run::new(h, record, None, here(), 0);
            run.begin().unwrap();
            let mut longest = 0;
            while begun.elapsed().as_millis() < 1500 {
                let call = std::time::Instant::now();
                let went = run.go(Goal::ON, Some(0.4), 1000).unwrap();
                longest = longest.max(call.elapsed().as_millis());
                if went.stuck {
                    stuck += 1;
                    break;
                }
            }
            assert!(longest < 400, "{gm}, {far}: {longest} ms in one go");
        }
    }
    println!("{stuck} of 16 ended there");
    assert!(stuck >= 4);
}

/// Whatever is changed in a file, it is refused, or it is opened and nobody waits. The
/// second half has its checksum made right again, as somebody who means harm would.
#[test]
fn a_cut_or_scrambled_file_stops_nobody() {
    let mut run = new(1, 1);
    play(&mut run, 0..4, 1);
    let file = run.encode().unwrap();
    for n in (0..file.len()).step_by(7) {
        assert!(opened(&file[..n], 1000).is_err(), "cut at {n}");
    }
    let mut g = Rng::new(12);
    let (mut good, body) = (0, file.len() - 8);
    for k in 0..600 {
        let mut bad = file.clone();
        for _ in 0..=g.next_u64() % 3 {
            let at = g.next_u64() as usize % body;
            bad[at] ^= 1 << (g.next_u64() % 8);
        }
        if k % 2 == 0 {
            assert!(opened(&bad, 1000).is_err());
            continue;
        }
        let mut h = StableHasher::default();
        h.bytes(&bad[..body]);
        bad[body..].copy_from_slice(&h.finish().to_le_bytes());
        // Whoever only asks has 1 s, and one step more.
        good += opened(&bad, 2500).is_ok() as u32;
    }
    println!("{good} of 300 with a right checksum could be opened");
}

/// Several at once are the same as one after the other, and if one is refused none is done.
#[test]
fn several_deeds_are_done_together_or_not_at_all() {
    let tick = 20_013;
    let at = |run: &mut Run<Few>| {
        while run.place().tick + run.belt().h.stride() < tick {
            run.go(Goal::ON, None, 1).unwrap();
        }
    };
    let mars = World::Mars.id();
    let good = [Deed::Add(thrown(100, 0.5)), Deed::Remove { id: mars }];
    let (mut one, mut two) = (new(6, 6), new(6, 6));
    at(&mut one);
    at(&mut two);
    let before = (state(&two), two.place(), two.record().clone());
    let bad = [good[0], good[1], Deed::Remove { id: mars }];
    assert!(two.act_all_at(tick, &bad).is_err());
    assert_eq!((state(&two), two.place(), two.record().clone()), before);
    for d in good {
        one.act_at(tick, d).unwrap();
    }
    two.act_all_at(tick, &good).unwrap();
    for run in [&mut one, &mut two] {
        run.go(Goal::ON, None, 5).unwrap();
    }
    assert_eq!(state(&one), state(&two));
    assert_eq!(one.encode().unwrap(), two.encode().unwrap());
}
