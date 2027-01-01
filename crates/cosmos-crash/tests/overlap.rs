//! A hit that something else gets in the way of before it is over
//! (research/notes/overlapping-impacts.md). The contacts, the handover, the file and the
//! replay are the real ones. What is left of the pair is made up here, so that all mass and
//! momentum can be counted without a graphics card.

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Record, Start};
use cosmos_core::replay::Receipt;
use cosmos_crash::handover::{
    AFTER, After, Blow, Left, MANY, Settled, Units, Void, after, foresee, once_more, recipe,
};
use cosmos_crash::outcome::Rest;
use cosmos_reference::belt::Heavies;
use cosmos_reference::belt_run::{Goal, Run, heavies};
use cosmos_reference::planets::World;
use cosmos_reference::system::System;
use cosmos_reference::whole::{SUN_RADIUS, ticks, time};
use glam::{DQuat, DVec3};

type Game = Run<Heavies>;

fn day() -> f64 {
    AFTER * Units::new().time
}

fn body(w: World, id: u32, r: Vec3, v: Vec3) -> Body {
    Body {
        id,
        look: w.look(),
        gm: w.gm(),
        radius: w.radius(),
        r,
        v,
    }
}

/// Alone, so far from the Sun as the Earth.
fn first(w: World, id: u32) -> Body {
    body(w, id, Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0))
}

/// `far` radii of `at` away from it, and on its way there.
fn aimed(w: World, id: u32, at: &Body, far: f64) -> Body {
    let r = at.r + Vec3::new(far * at.radius, 0.0, 0.0);
    body(w, id, r, at.v + Vec3::new(-far.signum() * 0.45, 0.0, 0.0))
}

struct Story {
    game: Game,
    blow: Blow,
    /// When the pair touched, and the tick at which its pieces are bodies again.
    at: f64,
    tick: u64,
    /// All that was put in.
    gm: f64,
}

fn begun(bodies: &[Body]) -> Game {
    let record = Record::new(Start::empty(), Receipt::default()).unwrap();
    let mut game = Run::new(heavies(record.start()), record, None, Receipt::default(), 8);
    game.begin().unwrap();
    game.act_all_at(0, &bodies.iter().map(|b| Deed::Add(*b)).collect::<Vec<_>>())
        .unwrap();
    game
}

/// On to the last step before `tick`.
fn go_to(game: &mut Game, tick: u64) {
    while game.place().tick + game.belt().stride() < tick {
        game.go(Goal::ON, None, 1).unwrap();
    }
}

/// Until the first two that meet are over. `lost`: who falls into another by then, in order.
fn story(bodies: &[Body], lost: &[u32]) -> Story {
    let mut s = System::new(1.0, SUN_RADIUS, bodies.to_vec());
    let (at, blow) = foresee(&s, day(), MANY, recipe).expect("they meet");
    let tick = ticks(at + day()) + 1;
    let met: Vec<u32> = s.go(time(tick)).iter().map(|m| m.lost.id).collect();
    assert_eq!(met, lost);
    let mut game = begun(bodies);
    go_to(&mut game, tick);
    let gm = bodies.iter().map(|b| b.gm).sum();
    Story {
        game,
        blow,
        at,
        tick,
        gm,
    }
}

impl Story {
    /// All bodies at the moment the pieces are over.
    fn now(&self) -> System {
        let tau = time(self.tick - self.game.place().tick);
        self.game.belt().all_at(tau).unwrap().0
    }

    /// `parts`: of the mass of the pair, each with its place and speed in units of the pieces.
    fn after(&self, now: &Body, parts: &[(f64, DVec3, DVec3)], room: usize) -> Result<After, Void> {
        let next = self.game.next_id();
        let maps = [DQuat::IDENTITY; 2];
        let settled = made_up(&self.blow, parts);
        after(
            &self.blow,
            &settled,
            now,
            0.0,
            DVec3::ZERO,
            maps,
            next,
            room,
        )
    }
}

fn made_up(blow: &Blow, parts: &[(f64, DVec3, DVec3)]) -> Settled {
    let one = |&(share, x, v): &(f64, DVec3, DVec3)| Left {
        rest: Rest {
            mass: share * blow.gm() / blow.units.mass,
            lump: 1.0,
            iron: 0.3,
            ice: 0.0,
            theia: 0.01,
            x,
            v,
            turn: DVec3::ZERO,
            pieces: MANY,
        },
        of: vec![],
        like: 0,
        gm: share * blow.gm(),
        radius: blow.bodies[0].radius * share.cbrt(),
        spin: DVec3::ZERO,
        over: DVec3::ZERO,
        ground: None,
    };
    Settled {
        all: parts.iter().map(one).collect(),
    }
}

const WHOLE: [(f64, DVec3, DVec3); 1] = [(1.0, DVec3::ZERO, DVec3::ZERO)];

fn mass(all: &System) -> f64 {
    all.list.iter().map(|b| b.gm).sum()
}

fn momentum(all: &System) -> Vec3 {
    let each = all.list.iter().map(|b| b.v * b.gm);
    each.fold(Vec3::ZERO, |a, b| a + b)
}

/// Written down, read and played once more: as it was, to the last bit.
fn again(game: &mut Game) -> Game {
    let bytes = game.encode().unwrap();
    let (record, last) = Record::decode(&bytes).unwrap();
    let h = heavies(record.start());
    let mut new = Run::new(h, record, Some(last), Receipt::default(), 8);
    new.begin().unwrap();
    while new.is_behind() {
        new.go(Goal::ON, None, 1000).unwrap();
    }
    assert_eq!(new.ended_the_same(), Some(true));
    let all = |g: &Game| g.belt().all().unwrap().list.clone();
    assert_eq!(all(&new), all(game));
    new
}

/// Nothing gets in the way: all of the pair is there afterwards, also after a file.
#[test]
fn a_pair_alone_keeps_all_its_mass() {
    let e = first(World::Earth, 100);
    let mut s = story(&[e, aimed(World::Moon, 101, &e, 3.0)], &[101]);
    let before = s.now();
    let told = s.after(before.get(100).unwrap(), &WHOLE, 19).unwrap();
    assert_eq!(told.gone, 0.0);
    s.game.act_all_at(s.tick, &told.deeds).unwrap();
    for game in [&again(&mut s.game), &s.game] {
        let all = game.belt().all().unwrap();
        assert!((mass(all) / s.gm - 1.0).abs() < 1e-14);
        let off = (momentum(all) - momentum(&before)).norm() / momentum(&before).norm();
        assert!(off < 1e-14, "{off}");
    }
}

/// Codex's case: Mars falls onto the Earth three hours after the Moon did. What the pieces
/// of the Moon and the Earth say is refused, and nobody loses a planet.
#[test]
fn a_third_that_falls_in_is_not_lost() {
    let e = first(World::Earth, 100);
    let all = [
        e,
        aimed(World::Moon, 101, &e, 3.0),
        aimed(World::Mars, 102, &e, -14.0),
    ];
    let mut s = story(&all, &[101, 102]);
    let before = s.now();
    let now = before.get(100).unwrap();
    assert!((now.gm / s.gm - 1.0).abs() < 1e-14);
    assert!(matches!(s.after(now, &WHOLE, 19), Err(Void::OtherMass)));
    s.game.go(Goal::ON, None, 1).unwrap();
    let new = again(&mut s.game);
    for game in [&new, &s.game] {
        let there = game.belt().all().unwrap();
        assert_eq!(there.list.len(), 1);
        assert!((mass(there) / s.gm - 1.0).abs() < 1e-14);
    }
}

/// Something larger takes in what the two have become.
#[test]
fn a_larger_one_takes_over() {
    let m = first(World::Mars, 100);
    let all = [
        m,
        aimed(World::Moon, 101, &m, 3.0),
        aimed(World::Earth, 102, &m, -26.0),
    ];
    let s = story(&all, &[101, 100]);
    let now = s.now();
    assert_eq!(s.blow.holds(now.get(100)), Err(Void::Gone));
    let earth = now.get(102).unwrap();
    // Neither by its number nor by its mass is it the pair.
    assert_eq!(s.blow.holds(Some(earth)), Err(Void::OtherMass));
    let like = Body {
        gm: s.blow.gm(),
        ..*earth
    };
    assert_eq!(s.blow.holds(Some(&like)), Err(Void::Gone));
    assert!((mass(&now) / s.gm - 1.0).abs() < 1e-14);
}

/// Two others meet far away: that is no reason to forget the first two.
#[test]
fn a_hit_elsewhere_changes_nothing() {
    let e = first(World::Earth, 100);
    let v = body(
        World::Venus,
        102,
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(-0.7, 0.0, 0.0),
    );
    let all = [
        e,
        aimed(World::Moon, 101, &e, 3.0),
        v,
        aimed(World::Mars, 103, &v, 14.0),
    ];
    let mut s = story(&all, &[101, 103]);
    let before = s.now();
    let told = s.after(before.get(100).unwrap(), &WHOLE, 17).unwrap();
    s.game.act_all_at(s.tick, &told.deeds).unwrap();
    let new = again(&mut s.game);
    let there = new.belt().all().unwrap();
    assert_eq!(there.list.len(), 2);
    assert!((mass(there) / s.gm - 1.0).abs() < 1e-14);
    // Days are cut otherwise where something is done, which is worth the last digit.
    let [is, was] = [there, &before].map(|all| *all.get(102).unwrap());
    assert_eq!((is.gm, is.radius), (was.gm, was.radius));
    assert!((is.r - was.r).norm() < 1e-12 && (is.v - was.v).norm() < 1e-12);
}

/// Some of it flies off, some is dust and one world has no room: each gram is in one of
/// these, and so is its momentum.
#[test]
fn what_is_gone_is_counted() {
    let e = first(World::Earth, 100);
    let mut s = story(&[e, aimed(World::Moon, 101, &e, 3.0)], &[101]);
    let before = s.now();
    let now = *before.get(100).unwrap();
    let parts = [
        (
            0.95,
            DVec3::new(0.1, 0.0, 0.0),
            DVec3::new(-0.02, 0.01, 0.0),
        ),
        (0.03, DVec3::new(-40.0, 5.0, 0.0), DVec3::new(0.5, 0.2, 0.0)),
        (0.01, DVec3::new(60.0, 9.0, 0.0), DVec3::new(-0.3, 0.4, 0.1)),
    ];
    let told = s.after(&now, &parts, 1).unwrap();
    s.game.act_all_at(s.tick, &told.deeds).unwrap();
    let new = again(&mut s.game);
    let there = new.belt().all().unwrap();
    assert_eq!(there.list.len(), 2);
    let pair = s.blow.gm();
    assert!((mass(there) / pair - 0.98).abs() < 1e-12);
    assert!((told.gone / pair - 0.02).abs() < 1e-12);
    assert_eq!(told.no_room.0, 1);
    assert!((told.no_room.1 / pair - 0.01).abs() < 1e-12);
    // Without what is gone, by the numbers that were put in and not by those of the handover.
    let units = s.blow.units.speed;
    let own = parts[..2].iter().fold(Vec3::ZERO, |sum, (share, _, v)| {
        let v = s.blow.turn.inverse() * *v * units;
        sum + (now.v + Vec3::new(v.x, v.y, v.z)) * (share * pair)
    });
    let off = (momentum(there) - own).norm() / own.norm();
    assert!(off < 1e-9, "{off}");
    let all = momentum(there) + now.v * told.gone + told.push;
    let off = (all - now.v * pair).norm() / (now.v * pair).norm();
    assert!(off < 1e-12, "{off}");
}

/// All that is left goes into the run, or nothing does.
#[test]
fn half_a_result_is_never_told() {
    let e = first(World::Earth, 100);
    let mut s = story(&[e, aimed(World::Moon, 101, &e, 3.0)], &[101]);
    let now = *s.now().get(100).unwrap();
    let away = DVec3::new(-40.0, 5.0, 0.0);
    let parts = [(0.9, DVec3::ZERO, DVec3::ZERO), (0.1, away, DVec3::X)];
    let mut told = s.after(&now, &parts, 19).unwrap();
    let last = told.deeds.len() - 1;
    let Deed::Remnant { of, .. } = &mut told.deeds[last] else {
        panic!("the last is what the second is made of")
    };
    of.iron = 7.0;
    let (place, events) = (s.game.place(), s.game.record().events().to_vec());
    assert!(s.game.act_all_at(s.tick, &told.deeds).is_err());
    assert_eq!(s.game.place(), place);
    assert_eq!(s.game.record().events(), events);
    s.game.go(Goal::ON, None, 1).unwrap();
    assert!((mass(again(&mut s.game).belt().all().unwrap()) / s.gm - 1.0).abs() < 1e-14);
}

/// In the middle of a hit the run is written down and opened: the hit is found again in what
/// is there, begins where it began, and what comes of it is taken. Before and after the step
/// in which the two met is over.
#[test]
fn a_hit_that_was_not_over_is_found_again() {
    let e = first(World::Earth, 100);
    let all = [e, aimed(World::Moon, 101, &e, 3.0)];
    for steps in [0, 1] {
        let s = story(&all, &[101]);
        let mut game = begun(&all);
        let hour = time(ticks(s.at + day() / 24.0));
        // Something else is done meanwhile, which ends a step.
        let far = body(
            World::Venus,
            102,
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(-0.7, 0.0, 0.0),
        );
        if steps > 0 {
            game.act_all_at(ticks(hour) + 1, &[Deed::Add(far)]).unwrap();
        }
        let mut new = again(&mut game);
        let tau = hour + time(2) - time(new.place().tick);
        let past = new.belt().past(tau);
        assert_eq!(past.len(), 1, "{steps}");
        let (begins, at, blow) = once_more(&past, 0, MANY, recipe).expect("it broke");
        // A twentieth of a second: how days are cut makes so much.
        assert!((at - s.at).abs() < 1e-8, "{at} {}", s.at);
        assert!(begins <= at);
        assert_eq!(blow.bodies.map(|b| b.id), [100, 101]);
        // The way to the touch is that which was foreseen, from where the pieces begin.
        let early = s.at - s.blow.before * s.blow.units.time;
        assert!(
            (begins - early.max(0.0)).abs() < 1e-3 * day(),
            "{begins} {early}"
        );
        assert!(blow.x.distance(s.blow.x) < 0.01, "{} {}", blow.x, s.blow.x);
        go_to(&mut new, s.tick);
        let own = Story {
            game: new,
            blow,
            ..s
        };
        let now = own.now();
        let told = own.after(now.get(100).unwrap(), &WHOLE, 18).unwrap();
        let mut game = own.game;
        game.act_all_at(own.tick, &told.deeds).unwrap();
        let should = own.gm + if steps > 0 { far.gm } else { 0.0 };
        let is = mass(again(&mut game).belt().all().unwrap());
        assert!((is / should - 1.0).abs() < 1e-14);
    }
}

/// What is left of a hit can be hit once more.
#[test]
fn what_is_left_can_be_hit_again() {
    let e = first(World::Earth, 100);
    let mut s = story(&[e, aimed(World::Moon, 101, &e, 3.0)], &[101]);
    let now = *s.now().get(100).unwrap();
    let told = s.after(&now, &WHOLE, 19).unwrap();
    s.game.act_all_at(s.tick, &told.deeds).unwrap();
    let left = *s.game.belt().all().unwrap().get(100).unwrap();
    let mars = aimed(World::Mars, 101 + 1, &left, -8.0);
    // Number 101 was the Moon's, and none is used twice.
    assert_eq!(s.game.next_id(), 102);
    s.game.act_all_at(s.tick, &[Deed::Add(mars)]).unwrap();
    let all = s.game.belt().all().unwrap().clone();
    let (at, blow) = foresee(&all, day(), MANY, recipe).expect("they meet");
    let tick = s.tick + ticks(at + day()) + 1;
    go_to(&mut s.game, tick);
    let mut s = Story { blow, tick, ..s };
    let now = *s.now().get(100).unwrap();
    let told = s.after(&now, &WHOLE, 19).unwrap();
    s.game.act_all_at(tick, &told.deeds).unwrap();
    let is = mass(again(&mut s.game).belt().all().unwrap());
    assert!((is / (s.gm + mars.gm) - 1.0).abs() < 1e-14);
}
