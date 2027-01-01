//! Moons of Saturn in the hand (research/notes/strength.md, points 18 and 19), with the
//! window's own calls.

use super::*;
use cosmos_core::belt_run::Record;
use cosmos_reference::satellites::{self, SATELLITES};

fn number(name: &str) -> usize {
    let at = SATELLITES.iter().position(|m| m.name == name);
    at.expect("one of them")
}

fn thing(b: &BeltMode, name: &str) -> Thing {
    let all: Vec<_> = b.things.iter().filter(|t| t.name == name).collect();
    assert_eq!(all.len(), 1, "{name} is there once");
    *all[0]
}

fn at_saturn(stage: &mut Stage, breaks: bool) -> BeltMode {
    let plan = Plan {
        breaks,
        ..few(1000)
    };
    let mut b = BeltMode::new(stage.ctx, &plan);
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    let saturn = Who::Run(World::Saturn.id());
    let far = 26.0 * World::Saturn.radius();
    b.flight.fly_near(saturn, far, &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    b.paused = true;
    stage.frames(&mut b, 5);
    b
}

/// From `from` to `to` and let go on the move.
fn throw(stage: &mut Stage, b: &mut BeltMode, from: (f64, f64), to: (f64, f64)) {
    for k in 1..=6 {
        let x = k as f64 / 6.0;
        let at = (from.0 + (to.0 - from.0) * x, from.1 + (to.1 - from.1) * x);
        b.pull(&b.view(SCREEN), at, 1.0);
        stage.frames(b, 1);
    }
}

/// Which moon to throw at which: today they stand anywhere, so first the two that lie most
/// apart from everything else as seen along the throw.
fn clear_throws(b: &BeltMode) -> Vec<(&'static str, &'static str)> {
    let seen = |t: &Thing| {
        let p = b.view(SCREEN).place(t.r)?;
        let inside = (40.0..SCREEN.0 as f64 - 40.0).contains(&p[0])
            && (40.0..SCREEN.1 as f64 - 200.0).contains(&p[1]);
        Some((t.name, glam::DVec2::new(p[0], p[1]), inside))
    };
    let moon =
        |t: &&Thing| matches!(t.who, Who::Moon(k) if SATELLITES[k as usize].of == World::Saturn);
    let moons: Vec<_> = b.things.iter().filter(moon).filter_map(seen).collect();
    let saturn = b.things.iter().find(|t| t.name == "Saturn").and_then(seen);
    let mut best: Vec<(f64, _)> = vec![];
    for a in moons.iter().filter(|m| m.2) {
        for o in moons.iter().filter(|m| m.2 && m.0 != a.0) {
            let way = o.1 - a.1;
            let others = moons.iter().chain(&saturn);
            let others = others.filter(|x| x.0 != a.0 && x.0 != o.0);
            let clear = others.map(|x| way.angle_to(x.1 - a.1).abs());
            let clear = clear.fold(f64::INFINITY, f64::min);
            if way.length() > 90.0 && clear > 0.17 {
                best.push((clear, (a.0, o.0)));
            }
        }
    }
    best.sort_by(|a, b| b.0.total_cmp(&a.0));
    best.into_iter().map(|b| b.1).collect()
}

/// Moons are thrown at others: both are bodies then, where their pictures were, and in most
/// throws they meet. All of it is in the file, and one Undo takes it back.
#[test]
fn moons_are_thrown_at_others() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, true);
    let before = b.bodies_now().len();
    let all = clear_throws(&b);
    let (mut meet, mut others, some) = (0, 0, all.len().min(8));
    assert!(some > 0, "all in one line");
    for (one, other) in all.into_iter().take(8) {
        println!("{one} at {other}");
        match throws_one(&mut stage, &mut b, [one, other], before) {
            Some(true) => meet += 1,
            Some(false) => {}
            None => others += 1,
        }
    }
    println!("{meet} of {some} hit, {others} went to another one that lay near the way");
    assert!(
        meet > 0 && 3 * meet >= 2 * (some - others),
        "{meet} of {some}"
    );
    b.leave(ctx, &mut stage.renderer);
}

/// Whether the first hits the second then. `None`: it was understood as a throw at something
/// else. After it all is as it was.
fn throws_one(
    stage: &mut Stage,
    b: &mut BeltMode,
    names: [&'static str; 2],
    before: usize,
) -> Option<bool> {
    let [one, other] = names.map(|n| thing(b, n));
    let free = b.free_moons();
    let before_v = free
        .iter()
        .find(|m| m.look == satellites::look(number(names[0])));
    let before_v = before_v.unwrap().v;
    let [from, to] = [one.r, other.r].map(|r| in_stage(b, v(r)));
    let took = b.take(&b.view(SCREEN), from, 4.0, 1.0);
    assert!(
        took && b
            .held
            .as_ref()
            .is_some_and(|h| h.moon == Some(number(names[0])))
    );
    // Some of the way there, on the move.
    let end = (
        from.0 + (to.0 - from.0) * 0.2,
        from.1 + (to.1 - from.1) * 0.2,
    );
    throw(stage, b, from, end);
    let hand = b.held.as_ref().unwrap().at;
    println!("told {:?}", b.coming.answer().map(|a| a.end));
    b.let_go(true);
    let all = b.bodies_now();
    let look = satellites::look(number(names[1]));
    if all.iter().all(|x| x.look != look) {
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(b);
        stage.frames(b, 2);
        return None;
    }
    assert_eq!(all.len(), before + 2, "{:?}", b.said);
    let [r, o] = names.map(|name| {
        let look = satellites::look(number(name));
        let own = all.iter().find(|x| x.look == look);
        *own.unwrap_or_else(|| panic!("{name} is no body: {all:?}"))
    });
    let shown = |id: u32| b.system().get(id).unwrap().r;
    let jump = |a: Vec3, b: Vec3| (a - b).norm() * cosmos_reference::planets::UNIT_KM;
    let jumps = jump(shown(o.id), v(other.r));
    println!(
        "{} jumps by {jumps:.2} km, {} by {:.2} km from the hand",
        names[1],
        names[0],
        jump(shown(r.id), hand)
    );
    assert!(jumps < 1.0, "{jumps}");
    let speed = (r.v - before_v).norm() * hand::km_s();
    println!("thrown with {speed:.1} km/s");
    // They meet.
    let mut then = b.system();
    let met = then.go(20.0 / cosmos_reference::planets::unit_days());
    let hit = |m: &&cosmos_reference::system::Met| {
        let ids = [Some(m.lost.id), m.kept.map(|k| k.id)];
        ids.contains(&Some(r.id)) && ids.contains(&Some(o.id))
    };
    let hits = met.iter().any(|m| hit(&m));
    println!("they meet: {hits}");
    stage.frames(b, 1);
    let last = b.star_now().map(|x| x.id);
    assert_eq!(last, Some(r.id), "\"Remove\" takes what was thrown");
    // Each is there once, with its name and its face.
    for name in names {
        let t = thing(b, name);
        assert!(matches!(t.who, Who::Run(_)) && !t.star);
        assert_eq!(t.face.and_then(|f| f.moon).map(|m| m.name()), Some(name));
    }
    assert_eq!(b.are_bodies().iter().filter(|t| **t).count(), 2);
    // A file has it.
    let (again, _) = Record::decode(&b.run.encode().unwrap()).unwrap();
    assert_eq!(again.events(), b.run.record().events());
    // And back.
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(b);
    assert_eq!(b.bodies_now().len(), before);
    stage.frames(b, 2);
    for name in names {
        assert!(matches!(thing(b, name).who, Who::Moon(_)));
    }
    Some(hits)
}

/// Without the switch they stay what they were: pictures.
#[test]
fn without_the_switch_moons_are_pictures() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, false);
    let rhea = in_stage(&b, v(thing(&b, "Rhea").r));
    assert!(!b.take(&b.view(SCREEN), rhea, GRAB_POINTS, 1.0));
    assert!(b.free_moons().is_empty());
    b.leave(ctx, &mut stage.renderer);
}

/// Dragged down onto the things at the bottom a moon is put away, and Undo brings it back.
#[test]
fn a_moon_is_put_away() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, true);
    let before = b.bodies_now().len();
    let from = in_stage(&b, v(thing(&b, "Titan").r));
    assert!(b.take(&b.view(SCREEN), from, GRAB_POINTS, 1.0));
    let home = b.lot.expect("they are there").home.center();
    throw(&mut stage, &mut b, from, (home.x.into(), home.y.into()));
    b.let_go(true);
    stage.frames(&mut b, 2);
    assert_eq!(b.bodies_now().len(), before, "{:?}", b.said);
    assert!(b.things.iter().all(|t| t.name != "Titan"), "{:?}", b.said);
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(&mut b);
    stage.frames(&mut b, 2);
    assert!(matches!(thing(&b, "Titan").who, Who::Moon(_)));
    b.leave(ctx, &mut stage.renderer);
}

/// Whoever stands at a moon that something is thrown at stays there, also when that is taken
/// back; and a run that stands right before the throw has its moons.
#[test]
fn the_camera_stays_at_a_moon_that_wakes() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, true);
    let rhea = Who::Moon(number("Rhea") as u32);
    b.flight.fly(rhea, &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    let eye = |b: &BeltMode| b.flight.eye() - thing(b, "Rhea").r;
    let before = eye(&b);
    let dione = b.free_moons().into_iter();
    let dione = dione.chain(b.moon_asked(moons::id_of(number("Dione"))));
    let look = satellites::look(number("Dione"));
    let dione = dione.into_iter().find(|m| m.look == look).unwrap();
    let id = b.run.next_id();
    let woken = b.wake(moons::id_of(number("Rhea")), id);
    b.put_with(
        Body {
            id: id + 1,
            ..dione
        },
        woken,
    );
    b.paused = true;
    stage.frames(&mut b, 3);
    assert_eq!(b.flight.at(), Who::Run(id));
    assert_eq!(b.star_now().map(|x| x.id), Some(id + 1));
    let off = (eye(&b) - before).length() / before.length();
    assert!(off < 0.05, "the picture jumps by {off}");
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(&mut b);
    stage.frames(&mut b, 3);
    assert_eq!(b.flight.at(), rhea);
    assert!((eye(&b) - before).length() / before.length() < 0.05);
    b.leave(ctx, &mut stage.renderer);
}

/// With as many bodies as fit but one, a moon can still be thrown, but at no other moon.
#[test]
fn a_full_run_wakes_no_second_moon() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, true);
    let most = cosmos_core::belt_run::MOST_BODIES;
    let mut k = 0.0;
    while b.bodies_now().len() + 1 < most {
        k += 1.0;
        let body = Body {
            id: b.run.next_id(),
            look: World::Moon.look(),
            gm: World::Moon.gm(),
            radius: World::Moon.radius(),
            r: Vec3::new(30.0 + k, 0.0, 0.0),
            v: Vec3::new(0.0, 0.18, 0.0),
        };
        assert!(b.act(Deed::Add(body)), "{:?}", b.said);
    }
    b.paused = true;
    stage.frames(&mut b, 2);
    let from = in_stage(&b, v(thing(&b, "Rhea").r));
    assert!(b.take(&b.view(SCREEN), from, 4.0, 1.0));
    throw(&mut stage, &mut b, from, (from.0 + 60.0, from.1 + 30.0));
    assert!(b.moons_to_hit(b.held.as_ref().unwrap()).is_empty());
    b.let_go(true);
    stage.frames(&mut b, 2);
    assert_eq!(b.bodies_now().len(), most, "{:?}", b.said);
    b.leave(ctx, &mut stage.renderer);
}

/// Saturn carries its moons along: it cannot be thrown at them, and a copy of a moon can.
#[test]
fn a_planet_is_not_thrown_at_its_own_moons() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = at_saturn(&mut stage, true);
    let from = in_stage(&b, v(thing(&b, "Saturn").r));
    assert!(b.take(&b.view(SCREEN), from, 4.0, 1.0));
    let h = b.held.as_ref().unwrap();
    assert_eq!(h.id, Some(World::Saturn.id()));
    assert!(b.moons_to_hit(h).is_empty());
    b.let_go(false);
    b.leave(ctx, &mut stage.renderer);
}
