//! A hit that is interrupted before it is over (research/notes/overlapping-impacts.md): by a
//! file, a way back, a change of something else, a change of the two, and by a third world.

use super::super::tests::{Stage, few};
use super::shown::throw_the_moon;
use super::*;
use crate::test_gpu;

const FRAME: f64 = 1.0 / 60.0;
/// So long after the touch the pieces are bodies again here, in units of theirs: two hours.
const AFTER: f64 = 2.0 * cosmos_crash::world::HOUR;
/// And so long after it something gets in the way: after the next tick at which the run can be
/// told something.
const MIDDLE: f64 = 0.5 * cosmos_crash::world::HOUR;

struct Hall {
    stage: Stage,
    begun: Instant,
}

impl Hall {
    /// Frames until `is` so, and no longer than four minutes for a whole test.
    fn until(&mut self, b: &mut BeltMode, what: &str, is: impl Fn(&BeltMode) -> bool) {
        while !is(b) {
            // As fast as a player can have it.
            b.broken.haste = HASTE;
            self.stage.frame(b, FRAME, vec![], None);
            let long = self.begun.elapsed().as_secs() > 240;
            assert!(!long, "{what}: {} {:?}", b.time_text(), b.said);
        }
    }
}

fn earth() -> u32 {
    World::Earth.id()
}

fn moon() -> u32 {
    World::Moon.id()
}

fn new(stage: &mut Stage, ctx: &'static GpuContext) -> BeltMode {
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    b.broken.after = Some(AFTER);
    b
}

fn touched(b: &BeltMode) -> f64 {
    b.broken.run().map_or(f64::MIN, |r| r.touched())
}

fn gm(b: &BeltMode, id: u32) -> f64 {
    b.system().get(id).map_or(0.0, |x| x.gm)
}

fn mass(b: &BeltMode) -> f64 {
    b.system().list.iter().map(|x| x.gm).sum()
}

/// What the run was told of what is left of `id`: the masses before and after, with all that
/// was put in.
fn told(b: &BeltMode, id: u32) -> Vec<(f64, f64)> {
    let events = b.run.record().events();
    let ends = events.iter().filter_map(|e| match e.deed {
        Deed::Remnant { id: own, .. } if own == id => Some(e.tick),
        _ => None,
    });
    let of = |tick: u64| {
        let same = events.iter().filter(|e| e.tick == tick);
        same.fold((0.0, 0.0), |(was, is), e| match e.deed {
            Deed::Mass {
                id: own,
                before,
                after,
                ..
            } if own == id => (before, is + after),
            Deed::Add(new) => (was, is + new.gm),
            _ => (was, is),
        })
    };
    ends.map(of).collect()
}

/// The Moon has just hit the Earth, and the pieces are on their way.
fn in_the_middle(hall: &mut Hall, b: &mut BeltMode) {
    throw_the_moon(b, 45.0, 1.0);
    hall.until(b, "the hit", |b| touched(b) > MIDDLE);
    assert!(b.system().get(moon()).is_none());
    assert!(b.hit_is_open());
}

/// All bodies at the tick at which something that is done now happens.
fn at_the_tick(b: &BeltMode) -> System {
    let on = whole::time(whole::ticks(b.tau()));
    b.run.belt().heavies().all_at(on).unwrap().0
}

/// Frames until a file that was opened has played to its end.
fn played(hall: &mut Hall, b: &mut BeltMode) {
    while b.run.is_behind() || b.sky.is_some() || b.opened {
        b.paused = false;
        hall.stage.frames(b, 1);
        assert!(hall.begun.elapsed().as_secs() < 240, "{}", b.time_text());
    }
}

fn hall() -> Option<(Hall, &'static GpuContext, impl Sized)> {
    crate::PROCESS_START.get_or_init(Instant::now);
    let (ctx, turn) = test_gpu::turn()?;
    let stage = Stage::of_size(ctx, (640, 360));
    let begun = Instant::now();
    Some((Hall { stage, begun }, ctx, turn))
}

/// To the end of the hit: it is told once, of the two and all their mass.
fn to_the_end(hall: &mut Hall, b: &mut BeltMode, both: f64) {
    hall.until(b, "the end", |b| !told(b, earth()).is_empty());
    let all = told(b, earth());
    assert_eq!(all.len(), 1);
    assert!((all[0].0 / both - 1.0).abs() < 1e-12, "{all:?} of {both}");
    assert!(all[0].1 <= both * (1.0 + 1e-12) && all[0].1 > 0.9 * both);
    assert!(!b.hit_is_open());
    // And not once more.
    hall.stage.frames(b, 30);
    assert_eq!(told(b, earth()).len(), 1);
}

#[test]
fn a_hit_goes_on_in_a_file() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("cut-in-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = new(&mut hall.stage, ctx);
    let both = gm(&b, earth()) + gm(&b, moon());
    in_the_middle(&mut hall, &mut b);
    let path = dir.join("middle.cosmosbelt");
    b.save(&path);
    let (done, text) = b.file_status.clone().unwrap();
    assert!(done && text.contains(NOT_OVER), "{text}");
    // Who saved goes on undisturbed.
    to_the_end(&mut hall, &mut b, both);
    let after = dir.join("after.cosmosbelt");
    b.save(&after);
    let (done, text) = b.file_status.clone().unwrap();
    assert!(done && !text.contains(NOT_OVER), "{text}");
    let (all, tick) = (b.system().list, b.run.place().tick);

    let open = |hall: &mut Hall, path: &Path| {
        let mut b = new(&mut hall.stage, ctx);
        b.path = path.display().to_string();
        b.asked = Some(Ask::Open);
        hall.stage.frames(&mut b, 1);
        hall.stage.ready(&mut b);
        played(hall, &mut b);
        b
    };
    let mut b = open(&mut hall, &path);
    assert!(told(&b, earth()).is_empty());
    assert!(b.hit_is_open(), "{:?}", b.said);
    let there = b.moment();
    b.paused = false;
    hall.until(&mut b, "the pieces", |b| b.broken.shows());
    assert!(b.moment() - there < whole::time(2), "the others wait");
    to_the_end(&mut hall, &mut b, both);

    // What was over stays as it was.
    let b = open(&mut hall, &after);
    assert_eq!(told(&b, earth()).len(), 1);
    assert!(!b.hit_is_open());
    assert_eq!(b.run.place().tick, tick);
    let same = |x: &Body| all.iter().any(|y| (y.id, y.gm) == (x.id, x.gm));
    assert!(b.system().list.iter().all(same));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_way_back_loses_no_hit() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let mut b = new(&mut hall.stage, ctx);
    let both = gm(&b, earth()) + gm(&b, moon());
    in_the_middle(&mut hall, &mut b);
    b.paused = true;
    hall.stage.frames(&mut b, 10);
    assert!(b.broken.shows());
    let there = b.moment();
    b.go(ctx, Goal::before(0));
    hall.stage.arrive(&mut b);
    assert!(b.system().get(moon()).is_some());
    b.go(ctx, Goal::ON);
    hall.stage.arrive(&mut b);
    assert!((b.moment() - there).abs() < 1e-9);
    b.paused = false;
    to_the_end(&mut hall, &mut b, both);
    // Undo leads to before the throw, and there is no hit.
    b.undo(ctx, false);
    hall.stage.arrive(&mut b);
    assert!(b.system().get(moon()).is_some());
    assert!(told(&b, earth()).is_empty() && !b.hit_is_open());
}

#[test]
fn a_change_elsewhere_leaves_a_hit_alone() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let mut b = new(&mut hall.stage, ctx);
    let both = gm(&b, earth()) + gm(&b, moon());
    in_the_middle(&mut hall, &mut b);
    let venus = *b.system().get(World::Venus.id()).unwrap();
    let was = touched(&b);
    assert!(b.act(Deed::Mass {
        id: venus.id,
        before: venus.gm,
        after: 2.0 * venus.gm,
        radius: venus.radius,
    }));
    hall.stage.frames(&mut b, 3);
    assert!(touched(&b) >= was, "the same pieces go on");
    to_the_end(&mut hall, &mut b, both);
    assert_eq!(gm(&b, venus.id), 2.0 * venus.gm);
}

#[test]
fn a_change_of_the_two_ends_a_hit_and_says_so() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let mut b = new(&mut hall.stage, ctx);
    in_the_middle(&mut hall, &mut b);
    let e = *b.system().get(earth()).unwrap();
    assert!(b.act(Deed::Mass {
        id: e.id,
        before: e.gm,
        after: 2.0 * e.gm,
        radius: e.radius,
    }));
    hall.stage.frames(&mut b, 2);
    assert!(!b.broken.is_near() && !b.hit_is_open());
    let said = b.said.clone().unwrap_or_default();
    assert!(said.contains("before the hit was over"), "{said}");
    hall.stage.frames(&mut b, 60);
    assert!(told(&b, earth()).is_empty());
    assert_eq!(gm(&b, e.id), 2.0 * e.gm);
}

/// Codex's case, in the game: Mars comes down while the Moon's pieces still fly.
#[test]
fn a_third_world_keeps_its_mass() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let mut b = new(&mut hall.stage, ctx);
    let mars = World::Mars.id();
    let all = gm(&b, earth()) + gm(&b, moon()) + gm(&b, mars);
    let sum = mass(&b);
    in_the_middle(&mut hall, &mut b);
    let there = at_the_tick(&b);
    let [e, m] = [earth(), mars].map(|id| *there.get(id).unwrap());
    let fast = 3.0 * handover::Units::new().speed;
    assert!(b.act(Deed::Move {
        id: mars,
        r: e.r + Vec3::new(3.0 * (e.radius + m.radius), 0.0, 0.0),
        v: e.v + Vec3::new(-fast, 0.3 * fast, 0.0),
    }));
    hall.until(&mut b, "the first is given up", |b| {
        (b.said.as_ref()).is_some_and(|s| s.contains("before the last hit was over"))
    });
    let made = b.broken.hit.as_ref().map(|h| h.seen);
    hall.until(&mut b, "Mars", |b| b.system().get(mars).is_none());
    hall.until(&mut b, "the end", |b| !told(b, earth()).is_empty());
    assert!(made.is_some() && b.broken.given_up == [moon()]);
    let own = told(&b, earth());
    assert_eq!(own.len(), 1);
    assert!((own[0].0 / all - 1.0).abs() < 1e-12, "{own:?} of {all}");
    let gone = own[0].0 - own[0].1;
    assert!(gone >= -1e-12 * all && gone < 0.3 * all);
    assert!((mass(&b) + gone - sum).abs() < 1e-12 * sum);
}

/// The same in a system of one's own: saved before the touch, and after it.
#[test]
fn a_hit_goes_on_in_a_file_of_an_own_system() {
    let Some((mut hall, ctx, _turn)) = hall() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("cut-in-own-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = Plan {
        own: true,
        ..few(1000)
    };
    let make = |hall: &mut Hall| {
        let mut b = BeltMode::new(ctx, &plan);
        hall.stage.ready(&mut b);
        hall.stage.frames(&mut b, 10);
        b.broken.after = Some(AFTER);
        b
    };
    let mut b = make(&mut hall);
    let body = |w: World, id, far: f64, v: f64| Body {
        id,
        look: w.look(),
        gm: w.gm(),
        radius: w.radius(),
        r: Vec3::new(1.0 + far * World::Earth.radius(), 0.0, 0.0),
        v: Vec3::new(-v, 1.0, 0.0),
    };
    let first = b.run.next_id();
    let e = body(World::Earth, first, 0.0, 0.0);
    let m = body(World::Moon, first + 1, 6.0, 0.4);
    let both = e.gm + m.gm;
    assert!(
        b.act_all(vec![Deed::Add(e), Deed::Add(m)], None),
        "{:?}",
        b.said
    );
    (b.paused, b.speed) = (false, 0.01);
    hall.until(&mut b, "it is seen", |b| b.broken.is_near());
    assert!(b.system().get(m.id).is_some());
    let paths = ["before", "middle"].map(|n| dir.join(format!("{n}.cosmosbelt")));
    b.save(&paths[0]);
    assert!(!b.file_status.clone().unwrap().1.contains(NOT_OVER));
    hall.until(&mut b, "the hit", |b| touched(b) > MIDDLE);
    b.save(&paths[1]);
    assert!(b.file_status.clone().unwrap().1.contains(NOT_OVER));
    for path in &paths {
        let mut b = make(&mut hall);
        b.path = path.display().to_string();
        b.asked = Some(Ask::Open);
        hall.stage.frames(&mut b, 1);
        hall.stage.ready(&mut b);
        played(&mut hall, &mut b);
        (b.paused, b.speed) = (false, 0.01);
        hall.until(&mut b, "the end", |b| !told(b, e.id).is_empty());
        let own = told(&b, e.id);
        assert_eq!(own.len(), 1);
        assert!((own[0].0 / both - 1.0).abs() < 1e-12, "{own:?} of {both}");
        b.leave(ctx, &mut hall.stage.renderer);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
