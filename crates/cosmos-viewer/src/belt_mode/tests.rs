use super::*;
use crate::test_gpu;

#[path = "at_sun_tests.rs"]
mod at_sun_tests;
#[path = "at_the_door.rs"]
mod at_the_door;
#[path = "first.rs"]
mod first;
#[path = "lot_tests.rs"]
mod lot_tests;
#[path = "moons_tests.rs"]
mod moons_tests;
#[path = "own_tests.rs"]
mod own_tests;
#[path = "planets.rs"]
mod planets;
#[path = "ride_tests.rs"]
mod ride_tests;
#[path = "ring_light.rs"]
mod ring_light;
#[path = "travel_tests.rs"]
mod travel_tests;

const SIZE: (u32, u32) = (1600, 900);
/// 22 December 2026.
const DAY: f64 = 2_461_396.5;
/// Bodies at the start.
const BODIES: usize = 9;

/// Where a body is on the image.
fn on_screen(b: &BeltMode, r: Vec3) -> Option<(f64, f64)> {
    b.view(SIZE).place(d(r)).map(|p| (p[0], p[1]))
}

fn take(b: &mut BeltMode, mouse: (f64, f64)) -> bool {
    let view = b.view(SIZE);
    b.take(&view, mouse, 24.0, 1.0)
}

fn pull(b: &mut BeltMode, mouse: (f64, f64)) {
    let view = b.view(SIZE);
    b.pull(&view, mouse, 1.0);
}

/// A belt of `n`, made and ready.
fn open(ctx: &GpuContext, plan: Plan) -> BeltMode {
    let mut b = BeltMode::new(ctx, &plan);
    ready(ctx, &mut b);
    b
}

pub(super) fn few(n: usize) -> Plan {
    Plan {
        asteroids: Some(n),
        date: Some(DAY),
        zone: Some(0.0),
        ..Plan::default()
    }
}

fn ready(ctx: &GpuContext, b: &mut BeltMode) {
    let begun = Instant::now();
    while b.maker.is_some() {
        b.load(ctx);
        // The first one on a card also makes its programs.
        assert!(begun.elapsed().as_secs() < 240);
    }
}

/// Frames of `dt` seconds, as `redraw_belt` runs them.
fn play(ctx: &GpuContext, b: &mut BeltMode, frames: usize, dt: f64) {
    for _ in 0..frames {
        b.load(ctx);
        b.advance(dt, (160, 90));
    }
}

fn go(ctx: &GpuContext, b: &mut BeltMode, goal: Goal) {
    b.go(ctx, goal);
    for _ in 0..10_000 {
        play(ctx, b, 1, 0.016);
        if b.seek.is_none() && b.maker.is_none() {
            assert!(b.paused, "the player goes on, not the run");
            return;
        }
    }
    panic!("it never got there");
}

/// Whether the picture is at `tick`. The asteroids are at their last step before that.
fn is_shown(b: &BeltMode, tick: u64) -> bool {
    (b.run.place().tick + whole::ticks(b.left)).abs_diff(tick) <= 1
}

fn hash(b: &BeltMode) -> (u64, u64) {
    (b.run.place().tick, b.run.belt().hash())
}

/// Take a star from the edge and throw it by hand, `up` pixels a sample.
fn throw(b: &mut BeltMode, up: f64) {
    b.waits.get_or_insert_with(edge);
    let at = on_screen(b, b.waits.expect("a star")).expect("in view");
    let mouse = (at.0 + 3.0, at.1);
    assert!(!take(b, (mouse.0 + 60.0, mouse.1 - 90.0)));
    assert!(take(b, mouse));
    for k in 0..12 {
        let to = (mouse.0 + 12.0 * k as f64, mouse.1 - up * k as f64);
        pull(b, to);
        std::thread::sleep(Duration::from_millis(8));
    }
    b.let_go(true);
}

#[test]
fn a_script_is_read_and_checked() {
    let mut p = Plan::default();
    for ok in [
        "1:throw",
        "2.5:speed=10",
        "9:again",
        "3:year=2.5",
        "4:pause",
        "6:crash=dione",
        "5:save=x.cosmosbelt",
        "7:glide=3,-1,-0.5",
    ] {
        assert!(p.set_at(ok).is_some(), "{ok}");
    }
    assert_eq!(p.changes.len(), 8);
    assert_eq!(p.changes[7], (7.0, Cue::Glide([3.0, -1.0, -0.5])));
    assert_eq!(p.changes[3], (3.0, Cue::Year(2.5)));
    for bad in [
        "throw",
        "1:fly",
        "1:speed=x",
        "x:throw",
        "1:year=nan",
        "1:crash=mars",
        "1:glide=1,2",
        "1:a=1",
    ] {
        assert!(Plan::default().set_at(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_throw_has_the_speed_of_a_star() {
    // A brisk flick, seen from the start: some 20 km/s.
    let x = DVec3::X;
    let v = thrown(x * 2.0, HOME.distance);
    assert!((v.norm() * 13.0 - 18.2).abs() < 0.1, "{v:?}");
    // From twice as far the pointer covers twice the way.
    let w = thrown(x * 4.0, 2.0 * HOME.distance);
    assert!((v - w).norm() < 1e-9);
    assert!((thrown(x * 1e3, 1.0).norm() - FASTEST).abs() < 1e-9);
    assert_eq!(thrown(DVec3::ZERO, 1.0), Vec3::ZERO);
}

/// A body is put into the run where it is seen, not where it is a part of a step
/// later.
#[test]
fn what_is_let_go_stays_in_the_hand() {
    for (gm, v) in [(1e-3, 1.0), (0.5, 2.5), (0.0, 0.2)] {
        let m = Moon {
            id: 1,
            gm,
            r: Vec3::new(1.2, -0.3, 0.1),
            v: Vec3::new(0.2, v, 0.0),
        };
        let was = earlier(m, 0.09);
        assert!((was.r - m.r).norm() > 0.01);
        let mut h = cosmos_reference::belt::Heavies::new(vec![was]);
        h.moons.dt = 0.09;
        let now = h.moons.ahead(0.09)[0];
        assert!((now.r - m.r).norm() < 1e-9 && (now.v - m.v).norm() < 1e-9);
        assert_eq!(earlier(m, 0.0), m);
    }
}

/// The hand without a window: the star is taken at the edge, thrown, and goes
/// where it was thrown; Jupiter is taken and put down.
#[test]
fn the_hand_throws_a_star() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(20_000));
    let at = on_screen(&b, edge()).expect("in view");
    assert!(
        at.0 > 0.0 && at.0 < 800.0 && at.1 > 450.0 && at.1 < 900.0,
        "{at:?}"
    );
    throw(&mut b, 4.0);
    assert_eq!(b.bodies_now().len(), BODIES + 1);
    let star = b.bodies_now()[BODIES];
    assert!(star.v.x > 0.3 && star.v.y > 0.0, "{star:?}");
    assert!(b.waits.is_none() && star.r.x > edge().x);
    // A year a second, or less where the card cannot keep up.
    let year = |b: &BeltMode| years(b.run.place().tick) + b.left * YEAR;
    while year(&b) < 0.8 - 1e-6 {
        let was = year(&b);
        play(ctx, &mut b, 1, 0.016);
        let went = year(&b) - was;
        assert!(went > 0.0 && went < 0.016 + 1e-6, "{was}, then {went} more");
    }

    let jupiter = b.bodies()[0].r;
    let at = on_screen(&b, jupiter).expect("in view");
    assert!(take(&mut b, at));
    let to = (at.0 - 60.0, at.1 + 20.0);
    pull(&mut b, to);
    std::thread::sleep(Duration::from_millis(120));
    let hand = b.held.as_ref().unwrap().at;
    b.let_go(true);
    let j = b.bodies_now()[0];
    assert!((j.r - jupiter).norm() > 0.1);
    assert!((b.bodies()[0].r - hand).norm() < 1e-3, "where it is seen");
    let (_, e) = cosmos_reference::belt_run::moon(&j)
        .orbit(1.0)
        .expect("round the Sun");
    assert!(e < 0.05, "{e}");
    assert_eq!(b.run.record().events().len(), 2);

    b.again(ctx);
    assert_eq!((b.bodies_now().len(), b.run.place().tick), (BODIES, 0));
    assert!(b.waits.is_none() && b.run.record().events().is_empty());
}

/// A body that the camera belongs to follows the pointer and nothing else, and
/// the camera stays where it is, whether the body is let go or put back.
#[test]
fn a_body_is_dragged_from_beside_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(1000));
    play(ctx, &mut b, 1, 0.016);
    for id in [0, b.run.next_id()] {
        if id > 0 {
            // A star, in the same way.
            let r = Vec3::new(0.5, -0.8, 0.0);
            b.put_star(Moon::circular(id, 0.5, r, 1.0), Look::STAR);
        }
        let who = Who::Run(id);
        let place = |b: &BeltMode| b.bodies().iter().find(|m| m.id == id).unwrap().r;
        // One click of the wheel over it, and the camera belongs to it.
        play(ctx, &mut b, 1, 0.016);
        let at = on_screen(&b, place(&b)).expect("in view");
        b.flight.zoom(1.0, Some(who), at, SIZE, &b.things);
        play(ctx, &mut b, 200, 0.016);
        assert_eq!(b.flight.at(), who);

        for put in [false, true] {
            let (eye, start) = (b.flight.eye(), place(&b));
            let from = on_screen(&b, start).expect("in view");
            assert!(take(&mut b, from), "{id}");
            // To the right, and then a pixel to and fro for most of a second.
            for n in 0..60 {
                let to = (from.0 + (4 * n).min(60) as f64 + (n % 2) as f64, from.1);
                pull(&mut b, to);
                play(ctx, &mut b, 1, 0.016);
                if n < 3 {
                    // Not yet far enough to be meant.
                    continue;
                }
                let hand = b.held.as_ref().unwrap().at;
                let at = on_screen(&b, hand).expect("in view");
                let off = (at.0 - to.0).hypot(at.1 - to.1);
                let far = (hand - start).norm() * AU;
                assert!(off < 0.5, "{id}, {n}: {off} pixels, {far:.2} au");
                let moved = (b.flight.eye() - eye).length();
                assert!(moved < 1e-6, "{id}, {n}: the camera moved by {moved}");
            }
            let hand = b.held.as_ref().unwrap().at;
            std::thread::sleep(Duration::from_millis(120));
            b.let_go(put);
            play(ctx, &mut b, 1, 1e-6);
            let want = if put { hand } else { start };
            let off = (place(&b) - want).norm();
            assert!(off < 1e-3, "{id}, {put}: off by {off}, {:?}", b.said);
            let moved = (b.flight.eye() - eye).length();
            assert!(moved < 1e-3, "{id}, {put}: the camera moved by {moved}");
        }
        b.flight.home(&b.things);
        play(ctx, &mut b, 500, 0.016);
    }
}

/// A double click may shake by a few points: it flies there, and puts nothing
/// into the run.
#[test]
fn a_shaky_double_click_moves_no_planet() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(1000));
    play(ctx, &mut b, 1, 0.016);
    let at = on_screen(&b, b.bodies()[0].r).expect("in view");
    let shaken = (at.0 + 5.0, at.1 - 4.0);
    // As `belt_input` has it: down, a little to the side, up, and down again.
    assert!(!b.fly_there(at, SIZE, 1.0) && take(&mut b, at));
    let start = b.held.as_ref().unwrap().at;
    pull(&mut b, shaken);
    assert_eq!(b.held.as_ref().unwrap().at, start, "it stays put");
    b.let_go(true);
    assert!(b.run.record().events().is_empty(), "nothing was moved");
    assert!(b.fly_there(shaken, SIZE, 1.0));
    assert_eq!(b.flight.at(), Who::Run(0));

    // Who takes a moment over it means those few points, and so does who goes far.
    b.flight = Flight::new();
    b.flight.update(0.0, 1.0, &b.things);
    for (ago, by) in [(0.5, 5.0), (0.0, 30.0)] {
        let at = on_screen(&b, b.bodies()[0].r).expect("in view");
        let events = b.run.record().events().len();
        assert!(take(&mut b, at));
        b.held.as_mut().unwrap().since -= ago;
        pull(&mut b, (at.0 + by, at.1));
        b.let_go(true);
        assert_eq!(b.run.record().events().len(), events + 1, "{by}");
        let now = on_screen(&b, b.bodies()[0].r).expect("in view");
        assert!((now.0 - at.0 - by).abs() < 0.5, "{by}: {now:?}");
    }
}

/// What Zach asked for: throw a star, go back to just before that, and throw it
/// another way. Then save it, open it, and see the same.
#[test]
fn throw_go_back_throw_again_save_and_open() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(20_000));
    b.speed = 5.0;
    play(ctx, &mut b, 40, 0.016);
    throw(&mut b, 4.0);
    let thrown_at = b.run.place().tick;
    play(ctx, &mut b, 150, 0.016);
    let end = hash(&b);

    // Back to just before the throw. Nothing is lost.
    go(ctx, &mut b, Goal::before(thrown_at));
    assert!(is_shown(&b, thrown_at));
    assert_eq!(b.bodies_now().len(), BODIES);
    assert_eq!(b.run.record().end(), end.0);
    // It stands as long as the player does. Then it all comes again.
    play(ctx, &mut b, 5, 0.016);
    assert!(is_shown(&b, thrown_at) && b.bodies_now().len() == BODIES);
    go(ctx, &mut b, Goal::ON);
    assert_eq!((hash(&b), b.run.is_behind()), (end, false));
    go(ctx, &mut b, Goal::before(thrown_at));
    b.toggle_pause();
    // As a rule within three frames, but a busy processor gives up some of the time.
    for _ in 0..200 {
        play(ctx, &mut b, 1, 0.1);
        if b.bodies_now().len() > BODIES {
            break;
        }
    }
    assert!(b.waits.is_none() && b.bodies_now().len() == BODIES + 1);
    assert!(b.run.is_behind());

    // Another throw drops the first.
    go(ctx, &mut b, Goal::before(thrown_at));
    throw(&mut b, 14.0);
    assert!(!b.run.is_behind() && !b.paused);
    assert_eq!(b.run.record().events().len(), 1);
    play(ctx, &mut b, 150, 0.016);
    let other = hash(&b);
    assert_ne!(other.1, end.1);
    // Playing past the end of what came after goes on without a stop.
    go(ctx, &mut b, Goal::before(thrown_at + 640 * 64));
    b.toggle_pause();
    play(ctx, &mut b, 300, 0.016);
    assert!(!b.run.is_behind() && !b.paused && b.said.is_none());

    // The file, under a name that is not taken.
    let dir = std::env::temp_dir().join(format!("belt-{}", std::process::id()));
    b.save(&dir.join(FILE));
    let (ok, text) = b.file_status.clone().unwrap();
    assert!(ok && text.starts_with("saved 1 change to"), "{text}");
    let (end, first) = (hash(&b), b.path.clone());
    b.save(&dir.join(FILE));
    assert!(b.path.ends_with("belt-run-2.cosmosbelt"), "{}", b.path);

    // A bad file, a ring's, and none at all leave the run as it is.
    let bad = dir.join("bad.cosmosbelt");
    let mut bytes = std::fs::read(&first).unwrap();
    let k = bytes.len() / 2;
    bytes[k] ^= 1;
    std::fs::write(&bad, &bytes).unwrap();
    let ring = dir.join("ring.cosmosrp");
    std::fs::write(&ring, b"COSMOSRP\x01\0\0\0").unwrap();
    for (path, why) in [
        (bad.clone(), "damaged"),
        (ring.clone(), "saved ring, not an asteroid belt"),
        (dir.join("none"), "cannot open"),
    ] {
        b.path = path.display().to_string();
        b.open(ctx);
        let (ok, text) = b.file_status.clone().unwrap();
        assert!(!ok && text.contains(why), "{text}");
        assert!(b.maker.is_none());
        assert_eq!(hash(&b), end);
    }

    // Opened, it plays to its end at any speed, and stops there.
    let plan = Plan {
        open: Some(first.clone().into()),
        ..Plan::default()
    };
    let mut again = open(ctx, plan);
    assert!(again.opened && again.asteroids() == 20_000);
    again.speed = 17.0;
    play(ctx, &mut again, 300, 0.013);
    assert_eq!(hash(&again), end);
    assert!(again.paused && !again.opened);
    let said = again.said.clone().unwrap();
    assert!(said.contains("saved run ends here"), "{said}");
    // It can be gone back in and changed like any other.
    go(ctx, &mut again, Goal::before(thrown_at));
    throw(&mut again, 4.0);
    assert_eq!(again.run.record().events().len(), 1);
    assert!(std::fs::read(&first).unwrap().len() > 100);

    // One whose end was another is told.
    let (record, mut last, _) = read(first.as_ref()).unwrap();
    last.belt ^= 1;
    std::fs::write(&bad, record.encode(last)).unwrap();
    again.path = bad.display().to_string();
    again.open(ctx);
    ready(ctx, &mut again);
    again.speed = 30.0;
    play(ctx, &mut again, 300, 0.013);
    let said = again.said.clone().unwrap();
    assert!(said.contains("did not end as it did"), "{said}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A run that was saved comes back on the day that it was saved, with every body where it
/// was, and goes on to the same end as if nobody had saved it, also when something is done
/// next. Whatever was thrown before. `COSMOS_ASTEROIDS` as below.
#[test]
fn a_saved_run_comes_back_as_it_was() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(5000, |n| n.parse().unwrap());
    let dir = std::env::temp_dir().join(format!("belt-day-{}", std::process::id()));
    let moved = |id: u32, by: f64| {
        move |b: &mut BeltMode| {
            let x = *b.system().get(id).unwrap();
            let (r, v) = (x.r, x.v * by);
            b.act(Deed::Move { id, r, v });
        }
    };
    let star = |b: &mut BeltMode| b.put_star(for_me(b.run.next_id(), 0.5), Look::STAR);
    type Do<'a> = &'a dyn Fn(&mut BeltMode);
    let cases: [(&str, f64, Do); 6] = [
        ("nothing", 1.0, &|_| {}),
        ("nothing, fast", 200.0, &|_| {}),
        ("Saturn thrown", 1.0, &moved(World::Saturn.id(), 0.6)),
        ("Earth thrown", 1.0, &moved(World::Earth.id(), 1.2)),
        ("the Moon thrown", 0.02, &moved(World::Moon.id(), 1.01)),
        ("a star thrown", 1.0, &star),
    ];
    for (what, speed, deed) in cases {
        let plan = || Plan {
            asteroids: Some(n).filter(|&n| n > 0),
            ..few(n)
        };
        let mut b = open(ctx, plan());
        b.speed = speed;
        play(ctx, &mut b, 101, 0.016);
        deed(&mut b);
        play(ctx, &mut b, 149, 0.016);
        b.paused = true;
        play(ctx, &mut b, 1, 0.016);
        let _ = std::fs::remove_dir_all(&dir);
        b.save(&dir.join(FILE));
        assert!(b.file_status.as_ref().unwrap().0, "{:?}", b.file_status);
        let mut c = open(
            ctx,
            Plan {
                open: Some(b.path.clone().into()),
                ..plan()
            },
        );
        c.speed = 50.0;
        let begun = Instant::now();
        while c.opened || c.sky.is_some() {
            play(ctx, &mut c, 1, 0.016);
            assert!(begun.elapsed().as_secs() < 60, "{what}");
        }
        let day = |b: &BeltMode| b.date().unwrap();
        println!(
            "{what}: {:.2} days past a step of {:.1}; back {:.6} days from there",
            b.left * cosmos_reference::planets::unit_days(),
            b.run.belt().heavies().dt() * cosmos_reference::planets::unit_days(),
            day(&c) - day(&b)
        );
        assert_eq!(hash(&c), hash(&b), "{what}: the asteroids, to the last bit");
        assert_eq!(c.run.record().events(), b.run.record().events());
        // The bodies at the end of the last step, and on the same day after it.
        for tau in [0.0, b.left] {
            let at = |b: &BeltMode| hand::all_of(b.run.belt().heavies(), tau);
            assert_eq!(at(&c), at(&b), "{what}: the bodies");
        }
        let off = (day(&c) - day(&b)).abs();
        if std::env::var_os("COSMOS_ONLY_LOOK").is_none() {
            assert!(off < 1e-6 && c.paused, "{what}: {off} days off");
            // The same done next is done at the same moment.
            let mars = *b.system().get(World::Mars.id()).unwrap();
            for b in [&mut b, &mut c] {
                b.act(Deed::Move {
                    id: mars.id,
                    r: mars.r,
                    v: mars.v * 1.05,
                });
            }
            assert_eq!(c.run.record().events(), b.run.record().events());
        }
        // Both go on, at speeds of their own, to the same place.
        let end = b.run.place().tick + 16_000 * 64;
        for (b, speed) in [(&mut b, 3.0), (&mut c, 40.0)] {
            (b.paused, b.speed) = (false, speed);
            play(ctx, b, 40, 0.016);
            b.paused = true;
            while !b.run.go(Goal::before(end), None, 200).unwrap().reached {}
        }
        assert_eq!(hash(&c), hash(&b), "{what}: later");
        let at = |b: &BeltMode| hand::all_of(b.run.belt().heavies(), 0.0);
        assert_eq!(at(&c), at(&b), "{what}: the bodies later");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A planet that leaves the picture has its name beside it or at the edge, never both.
#[test]
fn no_planet_has_its_name_twice() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.speed = 10.0;
    let mut crossed = 0;
    for name in ["Saturn", "Uranus", "Neptune"] {
        let mut was = None;
        for _ in 0..500 {
            stage.frames(&mut b, 1);
            // Each is painted with its shadow.
            let n = stage.texts(&mut b).iter().filter(|t| *t == name).count();
            assert!(n <= 2, "{name}: {n} times");
            let [x, y, _] = b
                .things
                .iter()
                .find(|t| t.name == name)
                .and_then(|t| b.view(SCREEN).place(t.r))
                .unwrap_or([-1.0; 3]);
            let (w, h) = (f64::from(SCREEN.0), f64::from(SCREEN.1));
            let inside = (0.0..w).contains(&x) && (0.0..h).contains(&y);
            crossed += was.is_some_and(|w| w != inside) as u32;
            was = Some(inside);
        }
    }
    println!("{crossed} times over the edge");
    assert!(crossed > 1);
}

/// On a card with no room for a moment the belt is made again.
#[test]
fn going_back_without_a_kept_moment() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(5000));
    let start = b.run.record().start().clone();
    b.run = empty(ctx, Record::new(start, receipt(ctx)).unwrap(), None);
    b.make(ctx, Fill::Belt);
    ready(ctx, &mut b);
    assert_eq!(b.run.kept(), 0);
    b.speed = 10.0;
    play(ctx, &mut b, 50, 0.016);
    b.put_star(for_me(b.run.next_id(), 0.5), Look::STAR);
    let at = b.run.place().tick;
    play(ctx, &mut b, 50, 0.016);
    let end = hash(&b);
    go(ctx, &mut b, Goal::before(at));
    assert!(is_shown(&b, at));
    assert_eq!(b.bodies_now().len(), BODIES);
    go(ctx, &mut b, Goal::ON);
    assert_eq!(hash(&b), end);
    b.again(ctx);
    ready(ctx, &mut b);
    assert_eq!((b.run.place().tick, b.bodies_now().len()), (0, BODIES));
}

/// Drag the bar with a pointer: to both ends, and to the mark of the throw. The
/// arrows go five seconds.
#[test]
fn the_bar_goes_where_it_is_dragged() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(2000));
    assert_eq!((b.jump(false), b.jump(true)), (None, None));
    b.speed = 10.0;
    play(ctx, &mut b, 100, 0.016);
    b.put_star(for_me(b.run.next_id(), 0.5), Look::STAR);
    let at = b.run.place().tick;
    play(ctx, &mut b, 100, 0.016);
    let end = b.run.record().end();

    let egui = egui::Context::default();
    crate::hud::style(&egui);
    let frame = |b: &mut BeltMode, events: Vec<egui::Event>| {
        let size = egui::vec2(1600.0, 960.0);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut rect = None;
        let mut out = egui.run_ui(raw, |ui| rect = Some(b.bar(ui.ctx())));
        out.textures_delta.clear();
        let go = b.asked.take().map(|a| match a {
            Ask::Go(goal) => goal,
            a => panic!("{a:?}"),
        });
        (go, rect.expect("a bar"))
    };
    let mut rect = egui::Rect::NOTHING;
    (0..4).for_each(|_| rect = frame(&mut b, vec![]).1);
    assert!(rect.bottom() <= 960.0 && rect.height() < 60.0, "{rect:?}");
    let drag = |b: &mut BeltMode, from: f32, to: f32| {
        let at = |x: f32| egui::pos2(x, rect.center().y);
        let button = |x, pressed| egui::Event::PointerButton {
            pos: at(x),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let there = |x| egui::Event::PointerMoved(at(x));
        frame(b, vec![there(from)]);
        frame(b, vec![button(from, true)]);
        for k in 1..=5 {
            let x = from + (to - from) * k as f32 / 5.0;
            assert_eq!(frame(b, vec![there(x)]).0, None, "not yet");
        }
        frame(b, vec![button(to, false)]).0
    };
    let (left, right) = (rect.left() + 300.0, rect.right() - 110.0);
    assert_eq!(drag(&mut b, left, 5.0), Some(Goal::before(0)));
    assert_eq!(drag(&mut b, left, right + 60.0), Some(Goal::ON));
    // Somewhere the pointer meets the throw, and that is just before it.
    let near = (0..300).filter_map(|k| drag(&mut b, left, 300.0 + 4.0 * k as f32));
    let near: Vec<Goal> = near.collect();
    assert!(near.contains(&Goal::before(at)));
    assert!(near.iter().all(|g| g.tick <= end || *g == Goal::ON));

    // Five seconds at ten years a second.
    let fifty = (50.0 / years(1)) as u64;
    assert_eq!(b.jump(false), Some(Goal::before(end.saturating_sub(fifty))));
    assert_eq!(b.jump(true), None, "it is at the end");
    b.speed = 0.05;
    let steps = b.run.place().steps;
    let back = b.jump(false).unwrap();
    go(ctx, &mut b, back);
    assert!(b.run.place().steps < steps && b.run.is_behind());
    let on = b.jump(true).unwrap();
    let was = b.run.place().tick;
    go(ctx, &mut b, on);
    assert!(b.run.place().tick > was);
    go(ctx, &mut b, Goal::before(at));
    // The second row, and going on without what came after.
    (0..4).for_each(|_| rect = frame(&mut b, vec![]).1);
    assert!(rect.bottom() <= 960.0 && rect.height() < 90.0, "{rect:?}");
    b.forget();
    play(ctx, &mut b, 20, 0.1);
    assert_eq!((b.bodies_now().len(), b.run.is_behind()), (BODIES, false));
    assert!(b.run.record().events().is_empty());
}

/// Everything `redraw_belt` needs but the window: whole frames, with input, into
/// a picture.
pub(super) struct Stage {
    ctx: &'static GpuContext,
    egui: egui::Context,
    pub(super) renderer: Renderer,
    painter: egui_wgpu::Renderer,
    target: wgpu::Texture,
    size: (u32, u32),
}

const SCREEN: (u32, u32) = (1600, 960);
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Stage {
    pub(super) fn new(ctx: &'static GpuContext) -> Self {
        Self::of_size(ctx, SCREEN)
    }

    pub(super) fn of_size(ctx: &'static GpuContext, screen: (u32, u32)) -> Self {
        let mut renderer = Renderer::new(&ctx.device, &ctx.queue, FORMAT);
        (renderer.bodies, renderer.theme) = (false, Theme::Belt);
        let egui = egui::Context::default();
        crate::hud::style(&egui);
        // Or every name would stand on the screen twice.
        worlds::fold(&egui, true);
        let target = ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: screen.0,
                height: screen.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            ctx,
            egui,
            renderer,
            painter: egui_wgpu::Renderer::new(&ctx.device, FORMAT, Default::default()),
            target,
            size: screen,
        }
    }

    /// One frame of `dt` seconds, as `redraw_belt` makes it. `save`: a file.
    pub(super) fn frame(
        &mut self,
        b: &mut BeltMode,
        dt: f64,
        events: Vec<egui::Event>,
        save: Option<&Path>,
    ) {
        let (ctx, screen) = (self.ctx, self.size);
        b.step_frame(ctx, dt, screen);
        if !b.has_a_picture() {
            return;
        }
        ctx.client.flush().expect("flush compute");
        let size = egui::vec2(screen.0 as f32, screen.1 as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let view = self.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let mut with = Brushes {
            ctx,
            egui: &self.egui,
            renderer: &mut self.renderer,
            painter: &mut self.painter,
            format: FORMAT,
        };
        let painted = b.paint(&mut with, &mut enc, &view, screen, raw, 144.0);
        let picture = save.map(|_| bench::encode_capture(&ctx.device, &mut enc, &self.target));
        let index = ctx.queue.submit([enc.finish()]);
        self.renderer.after_submit();
        b.suns.after_submit();
        // The window's next frame starts when the last one is done, too. A slow card would
        // have them all at once, and give up.
        let _ = ctx.device.poll(wgpu::PollType::Wait {
            submission_index: Some(index),
            timeout: None,
        });
        for id in &painted.free {
            self.painter.free_texture(id);
        }
        if let Some((path, picture)) = save.zip(picture) {
            bench::save_capture(&ctx.device, picture, path, FORMAT);
        }
    }

    pub(super) fn frames(&mut self, b: &mut BeltMode, n: usize) {
        (0..n).for_each(|_| self.frame(b, 0.016, vec![], None));
    }

    /// Click on the button or label that says `text`.
    fn click(&mut self, b: &mut BeltMode, text: &str) {
        self.frames(b, 2);
        let at = self
            .find(b, text)
            .unwrap_or_else(|| panic!("no {text:?} on the screen"));
        self.frame(b, 0.0, vec![egui::Event::PointerMoved(at)], None);
        for pressed in [true, false] {
            let click = egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(b, 0.0, vec![click], None);
        }
        // The next frame begins with what was asked for.
        self.frame(b, 0.0, vec![], None);
    }

    /// The middle of the text on the screen.
    fn find(&mut self, b: &mut BeltMode, text: &str) -> Option<egui::Pos2> {
        let all = self.words(b);
        all.into_iter().find(|t| t.0 == text).map(|t| t.1)
    }

    /// All texts on the screen.
    pub(super) fn texts(&mut self, b: &mut BeltMode) -> Vec<String> {
        self.words(b).into_iter().map(|t| t.0).collect()
    }

    /// All texts on the screen, their middles, and how many lines each takes.
    fn words(&mut self, b: &mut BeltMode) -> Vec<(String, egui::Pos2, usize)> {
        let view = b.view(SCREEN);
        self.words_of(vec![], |ctx| b.ui(ctx, 144.0, &view))
    }

    /// The same of what `words` puts there, which `events` reach.
    fn words_of(
        &mut self,
        events: Vec<egui::Event>,
        mut words: impl FnMut(&egui::Context),
    ) -> Vec<(String, egui::Pos2, usize)> {
        let size = egui::vec2(SCREEN.0 as f32, SCREEN.1 as f32);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = self.egui.run_ui(raw, |ui| words(ui.ctx()));
        let shapes = std::mem::take(&mut out.shapes);
        for (id, deltas) in out.textures_delta.set.drain() {
            for delta in &deltas {
                let (device, queue) = (&self.ctx.device, &self.ctx.queue);
                self.painter.update_texture(device, queue, id, delta);
            }
        }
        let one = |s: &egui::epaint::ClippedShape| match &s.shape {
            egui::Shape::Text(t) => {
                let middle = t.pos + 0.5 * t.galley.size();
                Some((t.galley.text().into(), middle, t.galley.rows.len()))
            }
            _ => None,
        };
        shapes.iter().filter_map(one).collect()
    }

    /// Until the run is where it was asked to go, however long this card takes,
    /// and the panel shows it.
    pub(super) fn arrive(&mut self, b: &mut BeltMode) {
        let begun = Instant::now();
        self.frames(b, 1);
        while b.seek.is_some() || b.maker.is_some() {
            self.frames(b, 1);
            assert!(begun.elapsed().as_secs() < 60);
        }
        self.frames(b, 5);
    }

    pub(super) fn ready(&mut self, b: &mut BeltMode) {
        let begun = Instant::now();
        while b.maker.is_some() {
            self.frames(b, 1);
            // The first one on a card also makes its programs.
            assert!(begun.elapsed().as_secs() < 240);
        }
    }
}

/// Every button that puts another belt in, in whole frames as the window makes
/// them: the frame of the click has to be drawn too.
#[test]
fn whole_frames_live_through_every_new_belt() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("belt-frames-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = BeltMode::new(ctx, &few(20_000));
    b.panel = true;
    stage.ready(&mut b);
    b.speed = 10.0;
    stage.frames(&mut b, 20);
    stage.click(&mut b, "Throw it for me");
    assert_eq!(b.run.record().events().len(), 1);
    stage.frames(&mut b, 20);
    b.path = dir.join(FILE).display().to_string();
    stage.click(&mut b, "Save");
    assert!(b.file_status.as_ref().unwrap().0);

    stage.click(&mut b, "Open and replay");
    assert!(b.file_status.as_ref().unwrap().0 && b.opened, "opened");
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    stage.click(&mut b, "1 M");
    stage.ready(&mut b);
    assert_eq!(b.asteroids(), 1_000_000);

    // With no moment kept, going back and starting again make the belt again.
    let mut b = BeltMode::new(ctx, &few(20_000));
    b.panel = true;
    b.run.allow(0);
    stage.ready(&mut b);
    assert_eq!(b.run.kept(), 0);
    b.speed = 10.0;
    stage.frames(&mut b, 60);
    for again in [false, true] {
        match again {
            false => b.asked = b.jump(false).map(Ask::Go),
            true => stage.click(&mut b, "Start again"),
        }
        stage.frames(&mut b, 1);
        stage.ready(&mut b);
        stage.frames(&mut b, 5);
        b.paused = false;
        stage.frames(&mut b, 60);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Stars that merged can be heavier than the slider goes. Showing one changes
/// nothing, live or in a replay; moving the slider does, once.
#[test]
fn the_mass_slider_changes_nothing_by_itself() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    b.panel = true;
    stage.ready(&mut b);
    b.speed = 5.0;
    b.throw_for_me();
    b.act(Deed::Mass {
        id: 100,
        before: 0.5,
        after: 3.0,
        radius: radius_of(Look::STAR, 3.0),
    });
    // Time gets as fast as that by and by.
    while b.run.place().tick < (2.4 / years(1)) as u64 {
        stage.frames(&mut b, 1);
    }
    assert_eq!(b.run.record().events().len(), 2, "nobody touched it");
    assert_eq!((b.star, b.star_now().unwrap().gm), (3.0, 3.0));
    // Go back, and let it all come again.
    let later = b.run.place().tick;
    b.asked = Some(Ask::Go(Goal::before(100 * 64)));
    stage.arrive(&mut b);
    b.paused = false;
    stage.frames(&mut b, 3);
    assert!(b.run.is_behind() && b.star_now().is_some());
    assert_eq!(
        (b.run.record().events().len(), b.run.record().end()),
        (2, later)
    );

    // Drag the number beside the slider to the left. On the way there it is still
    // that of the star that waits.
    b.paused = true;
    b.asked = Some(Ask::Go(Goal::ON));
    stage.arrive(&mut b);
    let at = stage.find(&mut b, "3.00").expect("its mass");
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    stage.frame(&mut b, 0.0, vec![egui::Event::PointerMoved(at)], None);
    stage.frame(&mut b, 0.0, vec![button(at, true)], None);
    let to = |k: usize| at - egui::vec2(6.0 * k as f32, 0.0);
    for k in 1..=10 {
        stage.frame(&mut b, 0.0, vec![egui::Event::PointerMoved(to(k))], None);
        assert_eq!(b.run.record().events().len(), 2, "not yet");
    }
    stage.frame(&mut b, 0.0, vec![button(to(10), false)], None);
    stage.frames(&mut b, 5);
    let e = b.run.record().events();
    assert!(e.len() == 3 && matches!(e[2].deed, Deed::Mass { id: 100, .. }));
    assert!(b.star_now().unwrap().gm <= 2.0);
}

/// Two throws within one step of 65 days: two stars, one behind the other.
#[test]
fn two_stars_thrown_at_once_stay_two() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    b.panel = true;
    stage.ready(&mut b);
    b.speed = 0.05;
    for _ in 0..3 {
        stage.click(&mut b, "Throw it for me");
    }
    let stars: Vec<Body> = b.bodies_now()[BODIES..].to_vec();
    assert_eq!((stars.len(), b.said.clone()), (3, None));
    assert!((stars[0].r - stars[1].r).norm() > 0.2 && (stars[1].r - stars[2].r).norm() > 0.2);
    b.speed = 1.0;
    stage.frames(&mut b, 60);
    assert_eq!(b.bodies_now().len(), BODIES + 3);
}

/// The end of a file is compared with what was saved however it is reached: by
/// playing, by a jump, or because it ends where it starts.
#[test]
fn a_jump_to_the_end_of_a_file_is_compared_too() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("belt-end-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = open(ctx, few(5000));
    let write = |b: &mut BeltMode, name: &str, wrong: u64| {
        let (record, mut last) = Record::decode(&b.run.encode().unwrap()).unwrap();
        last.belt ^= wrong;
        std::fs::write(dir.join(name), record.encode(last)).unwrap();
    };
    write(&mut b, "at once", 0);
    b.speed = 5.0;
    b.throw_for_me();
    play(ctx, &mut b, 100, 0.016);
    write(&mut b, "right", 0);
    write(&mut b, "wrong", 1);
    for (name, says) in [
        ("right", "saved run ends here"),
        ("wrong", "did not end as it did"),
        ("at once", "saved run ends here"),
    ] {
        b.path = dir.join(name).display().to_string();
        b.open(ctx);
        ready(ctx, &mut b);
        if name != "at once" {
            assert!(b.opened && b.said.is_none());
            go(ctx, &mut b, Goal::before(300 * 64));
            assert!(b.opened, "not there yet");
            go(ctx, &mut b, Goal::ON);
        }
        let said = b.said.clone().unwrap_or_default();
        assert!(said.contains(says) && !b.opened, "{name}: {said:?}");
        // Once is enough.
        go(ctx, &mut b, Goal::ON);
        assert_eq!(b.said, None);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Runs that release candidate 0.4-b saved, when only the giants were bodies. They play to their end with the kernels of today: the bodies as they did on
/// any card, and the asteroids too on the card that made them.
#[test]
fn runs_of_an_earlier_program_end_as_they_did() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(1000));
    let mut same = 0;
    for name in ["old-run", "old-run-2"] {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../cosmos-reference/tests/");
        b.path = format!("{dir}{name}.cosmosbelt");
        let (record, last) = Record::decode(&std::fs::read(&b.path).unwrap()).unwrap();
        b.open(ctx);
        ready(ctx, &mut b);
        assert!(b.opened && !b.is_whole(), "{:?}", b.file_status);
        go(ctx, &mut b, Goal::ON);
        assert!(!b.run.is_behind());
        let now = b.run.now();
        assert_eq!(now.bodies, last.bodies, "{name}");
        let (made, here) = (record.receipt(), &b.here);
        if (&made.backend, &made.driver) == (&here.backend, &here.driver) {
            assert_eq!(now.belt, last.belt, "{name}");
            assert_eq!(b.run.ended_the_same(), Some(true));
            same += 1;
        }
    }
    println!("{same} of them made on this card, and those end the same to the bit");
}

/// Moments can be given back while the belt runs, and leaving gives back all.
#[test]
fn the_cards_memory_is_given_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let free = || {
        let _ = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        ctx.free_memory(u64::MAX).map(|f| f as f64 / 1e9)
    };
    let _ = ctx.client.memory_cleanup();
    let Some(before) = free() else { return };
    let mut b = open(ctx, few(8_000_000));
    b.run.keep_every(1);
    b.speed = 20.0;
    play(ctx, &mut b, 40, 0.016);
    let (kept, with) = (b.run.kept(), free().unwrap());
    println!("{before:.2} GB free, {with:.2} with the belt and {kept} moments");
    assert!(kept >= 4 && before - with > 1.0);
    let hash = hash(&b);
    b.run.allow(1);
    let fewer = free().unwrap();
    println!("{fewer:.2} with one");
    assert!(fewer - with > 0.7 * (kept - 1) as f64 * 0.224, "given back");
    go(ctx, &mut b, Goal::before(300 * 64));
    go(ctx, &mut b, Goal::ON);
    assert_eq!(super::tests::hash(&b), hash);
    b.leave(ctx, &mut Renderer::new(&ctx.device, &ctx.queue, FORMAT));
    let after = free().unwrap();
    println!("{after:.2} after leaving");
    // Kept by CubeCL for later, it would be more than half a gigabyte.
    assert!(before - after < 0.2, "all of it");
}

/// Leaving does not wait for a card that has a second of work before it, and what was in
/// use still goes afterwards.
#[test]
fn leaving_does_not_wait_for_a_busy_card() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let wait = || drop(ctx.device.poll(wgpu::PollType::wait_indefinitely()));
    let made = || ctx.device.get_internal_counters().hal.buffer_memory.read();
    let buffer = || {
        ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("work for the card"),
            size: 64 << 20,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    let (from, to) = (buffer(), buffer());
    let copy = |times: usize| {
        let begun = Instant::now();
        for _ in 0..times {
            let mut enc = ctx.device.create_command_encoder(&Default::default());
            enc.copy_buffer_to_buffer(&from, 0, &to, 0, 64 << 20);
            ctx.queue.submit([enc.finish()]);
        }
        begun
    };
    let b = open(ctx, few(1_000_000));
    let mut renderer = Renderer::new(&ctx.device, &ctx.queue, FORMAT);
    wait();
    let with = made();
    // As many copies as this card does in two seconds: it may find its pace only now.
    copy(4);
    wait();
    let trial = copy(40);
    wait();
    let times = (80.0 / trial.elapsed().as_secs_f64()) as usize;
    let begun = copy(times.clamp(20, 40_000));
    let left = Instant::now();
    b.leave(ctx, &mut renderer);
    let took = left.elapsed().as_secs_f64();
    wait();
    let all = begun.elapsed().as_secs_f64();
    println!("left in {took:.3} s, the card was busy for {all:.3} s");
    assert!(all > 0.4, "too little work to tell");
    assert!(took < 0.2, "the window stood still for {took:.3} s");
    assert!(made() < with, "nothing was given back");
}

/// The whole screen as a player sees it, drawn without a window into the folder
/// that `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_window() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(2_000_000, |n| n.parse().unwrap());
    let mut stage = Stage::new(ctx);
    let mut look = |b: &mut BeltMode, name: &str| {
        // A second without time going on, until the panels have faded in.
        let paused = std::mem::replace(&mut b.paused, true);
        stage.frames(b, 60);
        stage.frame(b, 0.0, vec![], Some(&folder.join(name)));
        b.paused = paused;
    };
    let mut b = open(ctx, few(n));
    look(&mut b, "1-start.png");
    b.speed = 5.0;
    play(ctx, &mut b, 60, 0.016);
    b.put_star(for_me(b.run.next_id(), 0.5), Look::STAR);
    let at = b.run.place().tick;
    play(ctx, &mut b, 150, 0.016);
    b.save(&folder.join(FILE));
    look(&mut b, "2-thrown.png");
    go(ctx, &mut b, Goal::before(at));
    look(&mut b, "3-gone-back.png");
    b.path = b.path.replace("cosmosbelt", "cosmosrp");
    std::fs::write(&b.path, b"COSMOSRP").unwrap();
    b.open(ctx);
    look(&mut b, "4-a-ring-is-refused.png");
}

/// What a player sees with a world in the hand, at its card, and when two meet, drawn
/// without a window into the folder that `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_hand() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(200_000, |n| n.parse().unwrap());
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(n));
    stage.ready(&mut b);
    b.speed = 0.3;
    stage.frames(&mut b, 80);
    let shot = |stage: &mut Stage, b: &mut BeltMode, name: &str| {
        let path = folder.join(format!("hand-{name}.png"));
        stage.frame(b, 0.0, vec![], Some(&path));
    };
    b.waits = Some(edge());
    let pull = |stage: &mut Stage, b: &mut BeltMode, id: Option<u32>, by: (f64, f64)| {
        let at = match id {
            Some(id) => on_screen_of(b, id),
            None => in_stage(b, edge()),
        };
        assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
        for k in 1..=15 {
            let k = k as f64 / 15.0;
            b.pull(&b.view(SCREEN), (at.0 + by.0 * k, at.1 + by.1 * k), 1.0);
            stage.frames(b, 1);
        }
        let begun = Instant::now();
        while !b.coming.is_done() && begun.elapsed().as_secs() < 8 {
            // As a hand that goes on: the pull of its last moments stays.
            stage.frames(b, 1);
        }
    };
    // From far off: Jupiter carried inwards.
    pull(&mut stage, &mut b, Some(0), (90.0, 40.0));
    shot(&mut stage, &mut b, "1-jupiter-carried");
    b.let_go(false);
    // Cards of Jupiter and the Sun.
    b.panel = true;
    let at = on_screen_of(&b, 0);
    b.clicked(at, SCREEN, 1.0);
    stage.frames(&mut b, 30);
    shot(&mut stage, &mut b, "2-card-jupiter");
    let sun = in_stage(&b, Vec3::ZERO);
    b.clicked(sun, SCREEN, 1.0);
    stage.frames(&mut b, 30);
    shot(&mut stage, &mut b, "3-card-sun");
    b.card = None;
    // Beside the Earth.
    let earth = World::Earth.id();
    b.flight.fly(Who::Run(earth), &b.things);
    stage.frames(&mut b, 500);
    pull(&mut stage, &mut b, Some(earth), (300.0, -80.0));
    shot(&mut stage, &mut b, "4-earth-taken");
    b.let_go(false);
    b.pushes = Some(earth);
    pull(&mut stage, &mut b, Some(earth), (-330.0, 60.0));
    shot(&mut stage, &mut b, "5-earth-pushed");
    b.let_go(false);
    b.flight.home(&b.things);
    stage.frames(&mut b, 400);
    for (k, (which, _, _)) in world_card::Try::ALL.into_iter().enumerate() {
        b.speed = 1.0;
        b.try_it(which);
        stage.frames(&mut b, 200);
        shot(&mut stage, &mut b, &format!("6-try-{k}"));
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(&mut b);
        b.flight.home(&b.things);
        stage.frames(&mut b, 200);
    }
    // Venus goes into the Earth.
    b.speed = 0.02;
    b.flight.fly(Who::Run(earth), &b.things);
    stage.frames(&mut b, 400);
    let all = b.system();
    let (v, e) = (all.get(World::Venus.id()).unwrap(), all.get(earth).unwrap());
    let r = e.r + Vec3::new(3e-4, 1e-4, 0.0);
    let speed = Vec3::new(-0.4, -0.13, 0.0);
    let (id, v) = (v.id, e.v + speed);
    assert!(b.act(Deed::Move { id, r, v }));
    let begun = Instant::now();
    while b.said.as_ref().is_none_or(|s| !s.contains("hit")) {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 60, "{:?}", b.said);
    }
    stage.frames(&mut b, 5);
    shot(&mut stage, &mut b, "7-flash");
    stage.frames(&mut b, 25);
    shot(&mut stage, &mut b, "8-after");
}

/// The Sun up close after its mass was changed, into the folder `COSMOS_PICTURES`.
#[test]
#[ignore = "pictures to look at"]
fn pictures_of_another_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(20_000));
    // Whatever this card would take.
    b.which_sun("extreme");
    stage.ready(&mut b);
    while !b.suns.near.is_ready() {
        stage.frames(&mut b, 1);
    }
    for mass in [1.0, 8.0, 0.2] {
        let before = b.system().sun;
        let deed = Deed::Mass {
            id: SUN,
            before,
            after: mass,
            radius: radius_of(Look::STAR, mass),
        };
        assert!(mass == before || b.act(deed), "{:?}", b.said);
        // The picture knows its new size, and then so does what draws the Sun.
        stage.frames(&mut b, 2);
        assert_eq!(
            b.suns.near.is_ready(),
            mass == 1.0,
            "only ours is drawn that closely"
        );
        b.flight.fly(Who::Sun, &b.things);
        let begun = Instant::now();
        stage.frames(&mut b, 60);
        while b.flight.flies() || (mass == 1.0 && b.suns.near.share() < 1.0) {
            stage.frames(&mut b, 1);
            assert!(
                begun.elapsed().as_secs() < 90,
                "{mass}: {}",
                b.suns.near.share()
            );
        }
        stage.frames(&mut b, 60);
        let path = folder.join(format!("sun-of-{mass}.png"));
        stage.frame(&mut b, 0.0, vec![], Some(&path));
        b.flight.home(&b.things);
        stage.frames(&mut b, 300);
    }
}

/// Bits and record of a run in which a star is thrown in year 3 and which is
/// followed to year 12. `fly`: what the player does with the camera meanwhile,
/// given how often it was asked.
fn followed(
    ctx: &GpuContext,
    mut fly: impl FnMut(&mut BeltMode, usize),
) -> (u64, u64, Record, usize) {
    let mut b = open(ctx, few(200_000));
    let at = |year: f64| (year / years(1)) as u64;
    let (throw, end) = (at(3.0), at(12.0));
    let mut frames = 0;
    while b.run.place().tick < end {
        fly(&mut b, frames);
        // Everywhere as fast as is right there, or years beside a planet would take hours.
        b.speed = 1.0;
        play(ctx, &mut b, 1, 0.016);
        frames += 1;
        if b.run.place().tick >= throw && b.run.record().events().is_empty() {
            // At the step, and not where the picture is, which hangs on the frames.
            b.left = 0.0;
            b.put_star(for_me(b.run.next_id(), 0.5), Look::STAR);
        }
        assert!(frames < 100_000);
    }
    let (tick, hash) = hash(&b);
    (tick, hash, b.run.record().clone(), frames)
}

/// Every planet and the Moon can be taken, also from beside it and as large as half the
/// picture; time waits, and what will become of it is said. Undo has all of it
/// back to the last bit.
#[test]
fn any_world_is_taken_thrown_and_taken_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    stage.ready(&mut b);
    b.speed = 2.0;
    stage.frames(&mut b, 30);
    for world in World::ALL {
        let (id, name) = (world.id(), world.facts().name);
        // Beside it, as large as a flight ends.
        b.flight.fly(Who::Run(id), &b.things);
        stage.frames(&mut b, 600);
        assert!(!b.flight.flies() && b.flight.at() == Who::Run(id), "{name}");
        let view = b.view(SCREEN);
        let t = *b.things.iter().find(|t| t.who == Who::Run(id)).unwrap();
        // As it is with Saturn's ring around it, or a little farther.
        if view.pixels(&t) > 0.4 * view.size[1] {
            b.flight.zoom(-4.0, None, (800.0, 450.0), SCREEN, &b.things);
            stage.frames(&mut b, 60);
        }
        let (before, bits) = (b.run.record().clone(), hash(&b));
        let (tick, left) = (b.run.place().tick, b.left);
        let was = b.bodies();
        let view = b.view(SCREEN);
        let t = *b.things.iter().find(|t| t.who == Who::Run(id)).unwrap();
        let [x, y, _] = view.place(t.r).expect("in view");
        assert!(b.take(&view, (x, y), 24.0, 1.0), "{name}");
        assert_eq!(b.held.as_ref().unwrap().id, Some(id), "{name}");
        // A hand that moves on while frames go by.
        for k in 1..=20 {
            b.pull(&view, (x + 9.0 * k as f64, y - 4.0 * k as f64), 1.0);
            stage.frames(&mut b, 1);
            std::thread::sleep(Duration::from_millis(6));
        }
        // What will become of it is known soon after the hand rests.
        let begun = Instant::now();
        while !b.coming.is_done() {
            stage.frames(&mut b, 1);
            std::thread::sleep(Duration::from_millis(5));
            assert!(begun.elapsed().as_secs() < 20, "{name}");
        }
        println!(
            "{name}: {:?} after {:?}",
            b.coming.answer().map(|a| (a.about, a.end)),
            begun.elapsed()
        );
        assert_eq!((b.run.place().tick, b.left), (tick, left), "time waits");
        b.let_go(true);
        let events = b.run.record().events().len();
        assert_eq!(events, before.events().len() + 1, "{name}: {:?}", b.said);
        assert!(
            matches!(b.run.record().events()[events - 1].deed, Deed::Move { id: i, .. } if i == id)
        );
        assert_eq!(
            b.run.record().events()[events - 1].tick,
            tick + whole::ticks(left)
        );
        stage.frames(&mut b, 40);
        // And back.
        assert!(b.done.words()[0].is_some());
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(&mut b);
        assert_eq!(b.run.record(), &before, "{name}");
        assert_eq!((hash(&b), b.left), (bits, left), "{name}");
        let same = b.bodies();
        assert_eq!(was, same, "{name}: to the last bit");
        // Again, and back again.
        b.asked = Some(Ask::Undo { again: true });
        stage.arrive(&mut b);
        assert_eq!(b.run.record().events().len(), events);
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(&mut b);
        assert_eq!((hash(&b), b.left), (bits, left), "{name}");
        b.paused = false;
        b.flight.home(&b.things);
        stage.frames(&mut b, 400);
    }
}

/// Each thing to try does something at once and is taken back at once, and the run stays
/// one that can be gone on with.
#[test]
fn all_to_try_is_done_and_taken_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    stage.ready(&mut b);
    stage.frames(&mut b, 40);
    stage.click(&mut b, "More");
    stage.frames(&mut b, 30);
    for (which, text, _) in world_card::Try::ALL {
        b.paused = true;
        stage.frames(&mut b, 2);
        let (before, bits, was) = (b.run.record().clone(), hash(&b), b.system());
        stage.click(&mut b, text);
        let events = b.run.record().events().len();
        assert!(events > before.events().len(), "{text}: {:?}", b.said);
        assert_ne!(b.system(), was, "{text}");
        assert!(!b.paused, "{text}");
        stage.frames(&mut b, 60);
        assert!(b.run.halted().is_none(), "{text}: {:?}", b.said);
        if which == world_card::Try::NoSun {
            assert_eq!(
                b.point_at((800.0, 480.0), SCREEN, 1.0),
                None,
                "nothing is there"
            );
        }
        assert!(b.done.words()[0].is_some_and(|w| w.contains(text)));
        let says = b.tried.as_ref().and_then(|t| t.says.as_deref());
        assert_eq!(says.is_some(), which == world_card::Try::Crash, "{says:?}");
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(&mut b);
        assert!(b.tried.is_none(), "{text}");
        assert_eq!((b.run.record(), hash(&b)), (&before, bits), "{text}");
        assert_eq!(b.system(), was, "{text}");
        b.flight.home(&b.things);
        stage.frames(&mut b, 300);
    }
}

/// What happens by itself is told when it is seen: a moon that is lost, and a hit in the
/// middle of the asteroids' step, once. After going back it is new again.
#[test]
fn what_happens_is_told_when_it_is_seen() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    // Two that break are other news: this is about two that join.
    let plan = Plan {
        breaks: false,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    stage.frames(&mut b, 20);
    b.try_it(world_card::Try::LostMoon);
    // Not before somebody is there to see it.
    let (day, bodies) = (b.time_text(), b.system());
    while b.flight.flies() {
        stage.frames(&mut b, 1);
        assert!(
            !b.flight.flies() || b.system() == bodies,
            "{day}, {}",
            b.time_text()
        );
    }
    let mut n = 0;
    while b.news.words(b.lived) != Some("The Earth has lost the Moon.") {
        stage.frames(&mut b, 1);
        n += 1;
        assert!(n < 2000, "{:?}", b.news.words(b.lived));
    }

    // Venus is put before the Earth.
    let earth = World::Earth.id();
    b.flight.fly(Who::Run(earth), &b.things);
    stage.frames(&mut b, 500);
    b.paused = true;
    let id = World::Venus.id();
    let mut twice = vec![];
    for again in [false, true] {
        if again {
            b.asked = Some(Ask::Undo { again: false });
            stage.arrive(&mut b);
            assert!(b.system().get(id).is_some());
            b.paused = true;
        }
        let e = *b.system().get(earth).unwrap();
        let (r, v) = (Vec3::new(1.2e-4, 0.0, 0.0), Vec3::new(-0.4, 0.0, 0.0));
        assert!(b.act(Deed::Move {
            id,
            r: e.r + r,
            v: e.v + v
        }));
        let events = b.run.record().events().len();
        let mut n = 0;
        while b.system().get(id).is_some() {
            stage.frames(&mut b, 1);
            n += 1;
            assert!(n < 4000);
        }
        stage.frames(&mut b, 1);
        let said = b.said.clone().unwrap_or_default();
        assert!(said.starts_with("Venus hit the Earth at 1"), "{said}");
        assert_eq!(
            b.run.record().events().len(),
            events,
            "the step is not at its end"
        );
        twice.push(said);
        // And when it is, nobody says it again.
        b.said = None;
        b.flight.home(&b.things);
        stage.frames(&mut b, 400);
        b.ask_pace(1.0);
        stage.frames(&mut b, 400);
        assert_eq!(b.run.record().events().len(), events + 1);
        assert_eq!(b.said, None);
        b.flight.fly(Who::Run(earth), &b.things);
        stage.frames(&mut b, 500);
    }
    assert_eq!(twice[0].len(), twice[1].len());
}

/// A click opens the card, which goes away with a click beside it. An arrow from a body
/// pushes it and leaves it where it is, a copy waits beside it, and what is put away is
/// gone until it is taken back.
#[test]
fn the_card_of_a_world() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    stage.ready(&mut b);
    b.speed = 0.2;
    let jupiter = World::Jupiter.id();
    let open = |stage: &mut Stage, b: &mut BeltMode| {
        let at = on_screen_of(b, jupiter);
        assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
        b.let_go(true);
        b.clicked(at, SCREEN, 1.0);
        stage.frames(b, 3);
        assert!(stage.find(b, "As heavy as Jupiter").is_some());
        at
    };
    open(&mut stage, &mut b);
    assert!(
        stage
            .texts(&mut b)
            .iter()
            .any(|t| t.contains("Goes round the Sun in 12 years"))
    );
    b.clicked((1200.0, 700.0), SCREEN, 1.0);
    stage.frames(&mut b, 2);
    assert!(stage.find(&mut b, "As heavy as Jupiter").is_none());

    // A push.
    let at = open(&mut stage, &mut b);
    (b.pushes, b.card, b.helps) = (Some(jupiter), None, false);
    let was = *b.system().get(jupiter).unwrap();
    assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
    b.pull(&b.view(SCREEN), (at.0 + 60.0, at.1), 1.0);
    let texts = stage.texts(&mut b);
    assert!(
        texts.iter().any(|t| t == "Let go to push it that way"),
        "{texts:?}"
    );
    for k in 1..=10 {
        b.pull(&b.view(SCREEN), (at.0 + 12.0 * k as f64, at.1), 1.0);
        stage.frames(&mut b, 1);
    }
    b.let_go(true);
    let now = *b.system().get(jupiter).unwrap();
    assert!((now.r - was.r).norm() < 1e-9, "it stays where it is");
    let push = now.v - was.v;
    assert!(push.x > 0.3 && push.y.abs() < 0.1 * push.x, "{push:?}");
    assert!(b.pushes.is_none());

    // A copy of a heavier and smaller one.
    b.paused = true;
    let after = 5.0 * was.gm;
    let radius = 0.5 * radius_of(was.look, after);
    assert!(b.act(Deed::Mass {
        id: jupiter,
        before: was.gm,
        after,
        radius
    }));
    let heavy = *b.system().get(jupiter).unwrap();
    (b.kind, b.copied, b.waits) = (heavy.look, Some(heavy), Some(edge()));
    let at = in_stage(&b, edge());
    assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
    for k in 1..=10 {
        b.pull(&b.view(SCREEN), (at.0 + 9.0 * k as f64, at.1), 1.0);
        std::thread::sleep(Duration::from_millis(8));
    }
    b.let_go(true);
    let copy = b.star_now().expect("it was thrown");
    assert_eq!((copy.gm, copy.radius, copy.look), (after, radius, was.look));

    b.act(Deed::Remove { id: jupiter });
    stage.frames(&mut b, 3);
    assert!(b.things.iter().all(|t| t.who != Who::Run(jupiter)));
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(&mut b);
    assert!(b.things.iter().any(|t| t.who == Who::Run(jupiter)));
}

fn on_screen_of(b: &BeltMode, id: u32) -> (f64, f64) {
    in_stage(b, b.system().get(id).expect("it is there").r)
}

fn in_stage(b: &BeltMode, r: Vec3) -> (f64, f64) {
    let p = b.view(SCREEN).place(d(r)).expect("in view");
    (p[0], p[1])
}

/// A year passes every second, and a hand is a third of a second late: it takes the world
/// that it meant, where that was when the eye saw it.
#[test]
fn a_world_that_flies_is_caught_by_a_late_hand() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.speed = 1.0;
    stage.frames(&mut b, 150);
    for world in [World::Jupiter, World::Saturn, World::Uranus] {
        for _ in 0..4 {
            let at = on_screen_of(&b, world.id());
            stage.frames(&mut b, 20);
            let took = b.take(&b.view(SCREEN), at, 18.0, 1.0);
            assert!(took, "{world:?} is not taken");
            assert_eq!(b.held.take().unwrap().id, Some(world.id()));
        }
        // Where it was long ago there is nothing to take.
        let at = on_screen_of(&b, World::Jupiter.id());
        stage.frames(&mut b, 90);
        let took = b.take(&b.view(SCREEN), at, 18.0, 1.0);
        let held = b.held.take().map(|h| h.id);
        assert!(!took || held != Some(Some(World::Jupiter.id())), "{at:?}");
    }
}

/// The Earth goes round in a second. A hand that comes near slows that down until it can be
/// followed, and one that rests or is on the Sun does not take what flies by.
#[test]
fn time_slows_for_a_hand_near_a_world() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.speed = 1.0;
    stage.frames(&mut b, 150);
    assert_eq!(b.pace(), 1.0);
    for world in [World::Earth, World::Mars, World::Jupiter] {
        let mut hand = on_screen_of(&b, world.id());
        for _ in 0..60 {
            // It follows, a fifth of a second late.
            let to = on_screen_of(&b, world.id());
            hand = (
                hand.0 + 0.08 * (to.0 - hand.0),
                hand.1 + 0.08 * (to.1 - hand.1),
            );
            b.near.moved(hand, 1.0, false, b.lived);
            stage.frames(&mut b, 1);
        }
        assert!(b.pace() < 0.5, "{world:?}: {}", b.pace());
        assert!(b.take(&b.view(SCREEN), hand, 18.0, 1.0), "{world:?}");
        assert_eq!(b.held.take().unwrap().id, Some(world.id()));
    }
    // On the Sun there is nothing to take.
    let sun = in_stage(&b, Vec3::ZERO);
    for _ in 0..30 {
        assert!(!b.take(&b.view(SCREEN), sun, 18.0, 1.0));
        stage.frames(&mut b, 3);
    }
    // The hand rests, and time goes on.
    stage.frames(&mut b, 400);
    assert!(b.pace() > 0.95, "{}", b.pace());
}

/// A dot that was taken a little beside it is in the hand soon, so it can be put into the
/// Sun.
#[test]
fn a_dot_comes_to_the_hand() {
    // Without that no time goes by for the hand, and it never holds still.
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 20);
    let at = on_screen_of(&b, World::Jupiter.id());
    let from = (at.0 + 12.0, at.1 - 8.0);
    assert!(b.take(&b.view(SCREEN), from, 18.0, 1.0));
    let sun = in_stage(&b, Vec3::ZERO);
    for k in 1..=40 {
        let x = k as f64 / 40.0;
        let to = (from.0 + (sun.0 - from.0) * x, from.1 + (sun.1 - from.1) * x);
        b.pull(&b.view(SCREEN), to, 1.0);
        stage.frames(&mut b, 1);
    }
    let there = in_stage(&b, b.held.as_ref().unwrap().at);
    let off = (there.0 - sun.0).hypot(there.1 - sun.1);
    assert!(off < 1.0, "{off} pixels beside the hand");
    // Held still on the Sun and let go there, it falls in.
    std::thread::sleep(Duration::from_millis(150));
    let begun = Instant::now();
    while !b.coming.is_done() && begun.elapsed().as_secs() < 8 {
        stage.frames(&mut b, 1);
    }
    let said = stage.texts(&mut b).join(" | ");
    assert!(!said.contains("Goes round"), "{said}");
    println!("{said}");
    b.speed = 1.0;
    b.let_go(true);
    // It takes long enough to go there and watch, however fast time goes otherwise.
    let id = World::Jupiter.id();
    let mut frames = 0;
    while b.system().get(id).is_some() && frames < 1000 {
        stage.frames(&mut b, 1);
        frames += 1;
        let says = |s: &String| s.contains("Double-click the Sun to watch");
        assert!(
            frames > 2 || b.said.as_ref().is_some_and(says),
            "{:?}",
            b.said
        );
    }
    assert!((90..400).contains(&frames), "{frames} frames");
    stage.frames(&mut b, 3);
    assert!(
        b.system().get(World::Jupiter.id()).is_none(),
        "{:?}",
        b.said
    );
    assert!(
        b.said
            .as_ref()
            .is_some_and(|s| s.contains("fell into the Sun")),
        "{:?}",
        b.said
    );
}

/// The hand in a film: `at` is where it goes to, in pixels.
struct Filmed {
    stage: Stage,
    dir: std::path::PathBuf,
    n: usize,
    each: usize,
    at: (f64, f64),
    down: bool,
    flings: bool,
    pointer: Vec<String>,
}

impl Filmed {
    const DT: f64 = 1.0 / 60.0;

    /// So many seconds, while the hand goes to where `to` says at the end of them.
    fn go(&mut self, b: &mut BeltMode, seconds: f64, to: impl Fn(&BeltMode) -> Option<(f64, f64)>) {
        let from = self.at;
        let n = (seconds / Self::DT).round() as usize;
        for k in 1..=n {
            let x = k as f64 / n as f64;
            // A throw is let go on the move.
            let x = if self.flings {
                x * x
            } else {
                x * x * (3.0 - 2.0 * x)
            };
            if let Some(to) = to(b) {
                self.at = (from.0 + (to.0 - from.0) * x, from.1 + (to.1 - from.1) * x);
            }
            self.one(b);
        }
    }

    fn one(&mut self, b: &mut BeltMode) {
        crate::FILMED.set(Some(1.0 + self.n as f64 * Self::DT));
        if self.down {
            b.pull(&b.view(self.stage.size), self.at, 1.0);
        }
        let path = self.dir.join(format!("{:05}.png", self.n));
        let save = self.n.is_multiple_of(self.each).then_some(path);
        let at = egui::pos2(self.at.0 as f32, self.at.1 as f32);
        let moved = vec![egui::Event::PointerMoved(at)];
        self.stage.frame(b, Self::DT, moved, save.as_deref());
        let (x, y) = self.at;
        self.pointer
            .push(format!("{} {x:.1} {y:.1} {}", self.n, self.down));
        self.n += 1;
    }

    fn of(&self, b: &BeltMode, r: Vec3) -> (f64, f64) {
        let p = b.view(self.stage.size).place(d(r)).expect("in view");
        (p[0], p[1])
    }
}

/// A film of the hand for people to look at: the Earth into the Sun, and the Moon taken from
/// beside the Earth. `COSMOS_FILM`: the folder for its pictures; `COSMOS_FILM_EACH`: only
/// every so many-th; `COSMOS_FILM_ALL`: with every known asteroid.
#[test]
#[ignore = "makes a film"]
fn film_of_the_hand() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var("COSMOS_FILM").expect("COSMOS_FILM"));
    std::fs::create_dir_all(&dir).unwrap();
    let each = std::env::var("COSMOS_FILM_EACH").map_or(1, |n| n.parse().unwrap());
    let plan = match std::env::var("COSMOS_FILM_ALL") {
        Ok(_) => Plan {
            asteroids: None,
            ..few(0)
        },
        Err(_) => few(200_000),
    };
    let mut b = BeltMode::new(ctx, &plan);
    let size = (1600, 900);
    let mut f = Filmed {
        stage: Stage::of_size(ctx, size),
        dir,
        n: 0,
        each,
        at: (1120.0, 700.0),
        down: false,
        flings: false,
        pointer: vec![],
    };
    f.stage.arrive(&mut b);
    if std::env::var("COSMOS_FILM_SUN").is_ok() {
        b.which_sun("extreme");
    }
    let begun = Instant::now();
    while b.suns.near.without() == Some(crate::flight_suns::near::Without::Coming)
        && begun.elapsed().as_secs() < 60
    {
        f.stage.frames(&mut b, 1);
    }
    b.waits = None;
    let earth = |b: &BeltMode| b.system().get(World::Earth.id()).unwrap().r;
    let moon = |b: &BeltMode| b.system().get(World::Moon.id()).unwrap().r;

    // From afar.
    b.speed = 0.12;
    let out = |f: &Filmed, b: &BeltMode| f.of(b, earth(b));
    f.stage.frames(&mut b, 200);
    f.go(&mut b, 0.5, |_| None);
    let seen = f.stage.size;
    let place = move |b: &BeltMode, r: Vec3| b.view(seen).place(d(r)).map(|p| (p[0], p[1]));
    f.go(&mut b, 0.9, |b| place(b, earth(b)));
    let _ = out;
    assert!(b.take(&b.view(seen), f.at, 18.0, 1.0), "the Earth is taken");
    f.down = true;
    // Away from the Sun first, and then onto it.
    let from = f.at;
    let sun = f.of(&b, Vec3::ZERO);
    let side = (from.0 - sun.0).signum();
    f.go(&mut b, 0.7, |_| Some((sun.0 + side * 180.0, sun.1 + 30.0)));
    f.go(&mut b, 0.8, |_| Some((sun.0 + side * 2.0, sun.1 + 1.0)));
    f.go(&mut b, 0.7, |_| None);
    let says = |f: &mut Filmed, b: &mut BeltMode| {
        let all = f.stage.texts(b);
        println!("in the hand: {:?}", all.iter().find(|t| t.contains(" in ")));
    };
    says(&mut f, &mut b);
    f.down = false;
    b.let_go(true);
    b.speed = 1.0;
    b.flight.fly(Who::Sun, &b.things);
    let mut told = false;
    let mut after = 0;
    for _ in 0..600 {
        f.one(&mut b);
        told |= b.system().get(World::Earth.id()).is_none();
        after += told as usize;
        if after > 150 {
            break;
        }
    }
    println!("told {told}, frame {}, {:?}", f.n, b.said);

    // Beside the Earth: a cut, and all is as before.
    b.undo(ctx, false);
    while b.seek.is_some() {
        f.stage.frames(&mut b, 1);
    }
    (b.paused, b.said) = (false, None);
    b.speed = 1.0;
    let mut tries = 0;
    loop {
        b.flight.fly(Who::Run(World::Earth.id()), &b.things);
        while b.flight.flies() {
            f.stage.frames(&mut b, 1);
        }
        // Some way back, so there is room for an orbit about it.
        b.flight.zoom(-14.0, None, (0.0, 0.0), seen, &b.things);
        f.stage.frames(&mut b, 90);
        let p = place(&b, moon(&b));
        let fits = |p: (f64, f64)| (150.0..1450.0).contains(&p.0) && (90.0..700.0).contains(&p.1);
        tries += 1;
        if p.is_some_and(fits) || tries > 20 {
            break;
        }
        b.flight.home(&b.things);
        while b.flight.flies() {
            f.stage.frames(&mut b, 1);
        }
        f.stage.frames(&mut b, 25);
    }
    println!(
        "cut at {}, the Moon at {:?} after {tries}",
        f.n,
        place(&b, moon(&b))
    );
    f.at = (1000.0, 640.0);
    f.go(&mut b, 0.5, |_| None);
    f.go(&mut b, 0.8, |b| place(b, moon(b)));
    assert!(b.take(&b.view(seen), f.at, 18.0, 1.0), "the Moon is taken");
    f.down = true;
    // Past the Earth to ten radii of it, where it goes round in two days.
    let view = b.view(seen);
    let side = view.right.dot(d(moon(&b) - earth(&b))).signum();
    let side = view.right * -side;
    let near = d(earth(&b)) + side * 11.0 * World::Earth.radius();
    let near = place(&b, v(near)).unwrap();
    f.go(&mut b, 1.3, |_| Some(near));
    f.go(&mut b, 0.9, |_| None);
    says(&mut f, &mut b);
    f.down = false;
    b.let_go(true);
    b.speed = 1.0 / 365.25;
    f.go(&mut b, 4.2, |_| None);
    println!("end at {}, {:?}", f.n, b.said);
    std::fs::write(f.dir.join("pointer.txt"), f.pointer.join("\n")).unwrap();
}

/// Beside the Earth the Moon can be brought near to it, and then goes round it there.
#[test]
fn the_moon_comes_to_the_earth_with_the_hand() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    let (earth, moon) = (World::Earth.id(), World::Moon.id());
    b.flight.fly(Who::Run(earth), &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    b.flight.zoom(-14.0, None, (0.0, 0.0), SCREEN, &b.things);
    stage.frames(&mut b, 90);
    let away = |b: &BeltMode| {
        let all = b.system();
        (all.get(moon).unwrap().r - all.get(earth).unwrap().r).norm() / World::Earth.radius()
    };
    let view = b.view(SCREEN);
    let of = |b: &BeltMode, id| {
        let [x, y, _] = view.place(d(b.system().get(id).unwrap().r)).unwrap();
        (x, y)
    };
    let (from, middle) = (of(&b, moon), of(&b, earth));
    assert!(b.take(&view, from, 18.0, 1.0));
    // Ten radii beside the Earth, as the picture shows it.
    let near = d(b.system().get(earth).unwrap().r) + view.right * 10.0 * World::Earth.radius();
    let [x, y, _] = view.place(near).unwrap();
    let near = (x, y);
    for k in 1..=40 {
        let k = f64::from(k) / 40.0;
        let on = |a: f64, b: f64| a + k * (b - a);
        b.pull(&view, (on(from.0, near.0), on(from.1, near.1)), 1.0);
        stage.frames(&mut b, 1);
    }
    let held = (d(b.held.as_ref().unwrap().at) - d(b.system().get(earth).unwrap().r)).length();
    let held = held / World::Earth.radius();
    assert!((9.0..14.0).contains(&held), "{held} radii");
    // Over the disc it is before it.
    b.pull(&view, middle, 1.0);
    let at = b.held.as_ref().unwrap().at;
    assert!((at - b.system().get(earth).unwrap().r).norm() > World::Earth.radius());
    b.pull(&view, near, 1.0);
    std::thread::sleep(Duration::from_millis(400));
    b.pull(&view, near, 1.0);
    b.let_go(true);
    for _ in 0..200 {
        stage.frames(&mut b, 1);
        let far = away(&b);
        assert!((8.0..15.0).contains(&far), "{far} radii");
    }
}

/// Whoever looks for a planet finds its name: Mercury's beside the Sun, Neptune's at the edge
/// of the picture, and where the Moon is when they stand beside the Earth.
#[test]
fn every_planet_can_be_found_by_its_name() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    let mut mercury = 0;
    let (mut seen, mut told) = (0, 0);
    const TIMES: usize = 6;
    // Names alone, not what is said about them.
    let names = |stage: &mut Stage, b: &mut BeltMode| {
        let mut all = stage.texts(b);
        // Those at the bottom are "A Moon" and "An Earth".
        all.retain(|t| t.chars().count() <= 9 && !t.starts_with('A'));
        all
    };
    for k in 0..TIMES {
        b.speed = 1.0;
        b.paused = false;
        // By and by it is as fast as that, also after a visit.
        stage.frames(&mut b, 220 + k);
        b.paused = true;
        stage.frames(&mut b, 60);
        let texts = names(&mut stage, &mut b);
        for w in [
            "Venus", "Earth", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune",
        ] {
            let found = texts.iter().any(|t| t.contains(w));
            let place = b.things.iter().find(|t| t.name == w);
            let place = place.and_then(|t| b.view(SCREEN).place(t.r));
            assert!(
                found || w == "Venus" || w == "Mars",
                "{k}: {w} at {place:?}, the list {:?}, in {texts:?}",
                b.names.tries
            );
        }
        mercury += texts.iter().any(|t| t == "Mercury") as usize;
        // Two clicks on the name at the edge lead there.
        let neptune = texts
            .iter()
            .find(|t| t.contains("Neptune"))
            .unwrap()
            .clone();
        let at = stage.find(&mut b, &neptune).unwrap();
        let who = b.point_at((at.x as f64, at.y as f64), SCREEN, 1.0);
        assert_eq!(who, Some(Who::Run(World::Neptune.id())), "{k}");
        b.paused = false;
        let earth = Who::Run(World::Earth.id());
        b.flight.fly(earth, &b.things);
        while b.flight.flies() {
            stage.frames(&mut b, 1);
        }
        stage.frames(&mut b, 60);
        let moon = b
            .view(SCREEN)
            .place(d(b.system().get(World::Moon.id()).unwrap().r));
        let inside = moon.is_some_and(|[x, y, _]| {
            (0.0..SCREEN.0 as f64).contains(&x) && (70.0..SCREEN.1 as f64 - 150.0).contains(&y)
        });
        let texts = names(&mut stage, &mut b);
        let told_so = texts.iter().any(|t| t.contains("Moon"));
        assert!(told_so, "{k}: {moon:?} {texts:?}");
        // Never at the night side alone.
        let r = b.system().get(World::Earth.id()).unwrap().r;
        let day = (b.flight.eye() - d(r)).normalize().dot(-d(r).normalize());
        assert!(day > 0.1, "{k}: {day}");
        *if inside { &mut seen } else { &mut told } += 1;
        b.flight.home(&b.things);
        while b.flight.flies() {
            stage.frames(&mut b, 1);
        }
    }
    println!("Mercury {mercury} of {TIMES}; the Moon in the picture {seen}, told {told}");
    assert!(
        mercury * 10 >= TIMES * 8 && seen * 3 >= TIMES,
        "{mercury} {seen}"
    );
}

/// Saturn held on Jupiter's dot meets it.
#[test]
fn a_world_is_put_onto_another() {
    // Without that no time goes by for the hand, and it never holds still.
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.speed = 0.05;
    stage.frames(&mut b, 20);
    let from = on_screen_of(&b, World::Saturn.id());
    assert!(b.take(&b.view(SCREEN), from, 18.0, 1.0));
    let to = on_screen_of(&b, World::Jupiter.id());
    for k in 1..=20 {
        let x = k as f64 / 20.0;
        let at = (from.0 + (to.0 - from.0) * x, from.1 + (to.1 - from.1) * x);
        b.pull(&b.view(SCREEN), at, 1.0);
        stage.frames(&mut b, 1);
    }
    std::thread::sleep(Duration::from_millis(150));
    b.let_go(true);
    stage.frames(&mut b, 60);
    let left = [World::Jupiter, World::Saturn].map(|w| b.system().get(w.id()).is_some());
    assert_eq!(left, [true, false], "{:?}", b.said);
}

/// What is told of a hit goes away again, and a click on the star that waits says how it
/// is thrown.
#[test]
fn words_pass() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 20);
    b.waits = Some(edge());
    let star = in_stage(&b, edge());
    b.clicked(star, SCREEN, 1.0);
    assert!(
        b.said.as_ref().is_some_and(|s| s.starts_with("Drag it")),
        "{:?}",
        b.said
    );
    stage.frames(&mut b, 600);
    assert!(b.said.is_some());
    stage.frames(&mut b, 300);
    assert_eq!(b.said, None);
}

/// How well somebody takes a world who has only read "Drag any planet to throw it": they
/// press where they saw it a while ago. Prints how often that takes what they meant.
#[test]
#[ignore = "a measurement; prints a table"]
fn how_often_a_stranger_takes_what_they_mean() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(200_000));
    stage.ready(&mut b);
    stage.frames(&mut b, 120);
    println!("{} years a second, {}", b.speed, b.pace());
    // Neptune is outside the first picture.
    for world in World::ALL.into_iter().filter(|w| *w != World::Neptune) {
        let who = Who::Run(world.id());
        let mut line = format!("{:<8}", world.facts().name);
        for (late, trail) in [
            (0, false),
            (9, false),
            (18, false),
            (0, true),
            (9, true),
            (18, true),
        ] {
            let (mut right, mut wrong, mut none, mut far) = (0, 0, 0, 0.0);
            for _ in 0..20 {
                let at = on_screen_of(&b, world.id());
                stage.frames(&mut b, late + 7);
                // The last seven are only for another place on its way.
                let now = on_screen_of(&b, world.id());
                if !trail {
                    b.seen.clear();
                }
                far += (now.0 - at.0).hypot(now.1 - at.1) / 20.0;
                match b.take(&b.view(SCREEN), at, 18.0, 1.0) {
                    true if b.held.as_ref().unwrap().id == Some(world.id()) => right += 1,
                    true => wrong += 1,
                    false => none += 1,
                }
                b.held = None;
            }
            let ms = (late + 7) * 16;
            line += &format!(
                " | {ms} ms: {far:>4.0} px, right {right:>2}, other {wrong:>2}, none {none:>2}"
            );
        }
        println!("{line} {}", b.things.iter().any(|t| t.who == who));
    }
}

/// A throw that points nearly at Jupiter is bent so that it hits, and the words said so.
#[test]
fn a_throw_at_jupiter_is_helped() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(5000));
    stage.ready(&mut b);
    b.speed = 1.0;
    let j = *b.system().get(World::Jupiter.id()).unwrap();
    // As fast a hand on every computer: with the real clock a busy one throws too slowly, and
    // the star falls into the Sun.
    crate::FILMED.set(Some(1.0));
    b.waits = Some(j.r + Vec3::new(0.5, -0.45, 0.0));
    let from = in_stage(&b, b.waits.unwrap());
    let to = on_screen_of(&b, j.id);
    assert!(b.take(&b.view(SCREEN), from, 24.0, 1.0));
    let way = (to.0 - from.0, to.1 - from.1);
    let long = way.0.hypot(way.1);
    // Some degrees beside it.
    let (x, y) = (way.0 / long, way.1 / long);
    let (x, y) = (x - 0.06 * y, y + 0.06 * x);
    for k in 1..=12 {
        crate::FILMED.set(Some(1.0 + 0.012 * k as f64));
        let far = 9.0 * k as f64;
        b.pull(&b.view(SCREEN), (from.0 + x * far, from.1 + y * far), 1.0);
        stage.frames(&mut b, 1);
    }
    b.let_go(true);
    crate::FILMED.set(None);
    let begun = Instant::now();
    while b.star_now().is_some() && b.system().get(j.id).is_some() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 40, "it never hits");
    }
    let said = b.said.clone().unwrap_or_default();
    assert!(said.contains("hit") && said.contains("Jupiter"), "{said}");
}

/// What was said of a throw in the last picture before it was let go is what it does, at any
/// speed of the hand.
#[test]
fn a_throw_does_what_was_said_of_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let (mut time, mut at_jupiter, mut in_the_sun) = (100.0, 0, 0);
    for ms in [8, 12, 14, 16, 18, 20, 26] {
        for beside in [-0.12, 0.0, 0.06] {
            let mut b = BeltMode::new(ctx, &few(1000));
            stage.ready(&mut b);
            b.speed = 1.0;
            let j = *b.system().get(World::Jupiter.id()).unwrap();
            b.waits = Some(j.r + Vec3::new(0.5, -0.45, 0.0));
            let from = in_stage(&b, b.waits.unwrap());
            let to = on_screen_of(&b, j.id);
            crate::FILMED.set(Some(time));
            assert!(b.take(&b.view(SCREEN), from, 24.0, 1.0));
            let way = (to.0 - from.0, to.1 - from.1);
            let long = way.0.hypot(way.1);
            let (x, y) = (way.0 / long, way.1 / long);
            let (x, y) = (x - beside * y, y + beside * x);
            for k in 1..=14 {
                time += ms as f64 * 1e-3;
                crate::FILMED.set(Some(time));
                let far = 9.0 * k as f64;
                b.pull(&b.view(SCREEN), (from.0 + x * far, from.1 + y * far), 1.0);
                stage.frames(&mut b, 1);
                std::thread::sleep(Duration::from_millis(ms));
            }
            let told = b.told.as_ref().map(|a| a.end);
            b.let_go(true);
            // A fall into the Sun is shown slowly at its end: up to 24 seconds in all.
            for _ in 0..3000 {
                if b.star_now().is_none() || b.system().get(j.id).is_none() {
                    break;
                }
                stage.frames(&mut b, 1);
            }
            let said = b.said.clone().unwrap_or_default();
            println!("{ms} ms, {beside}: told {told:?}, and then: {said}");
            let Some(cosmos_reference::coming::End::Hits { what, .. }) = told else {
                continue;
            };
            let sun = what == cosmos_core::belt_run::SUN;
            (at_jupiter, in_the_sun) = match what == j.id {
                true => (at_jupiter + 1, in_the_sun),
                false => (at_jupiter, in_the_sun + usize::from(sun)),
            };
            if what == j.id || sun {
                let word = if sun { "Sun" } else { "Jupiter" };
                assert!(said.contains(word), "told {word}, and then: {said}");
            }
        }
    }
    crate::FILMED.set(None);
    println!("told Jupiter {at_jupiter} times, the Sun {in_the_sun} times");
    assert!(at_jupiter > 0, "it never says so in time");
}

/// However one flies, the run is the same to the last bit: the same steps, the
/// same record, the same asteroids.
#[test]
fn a_flight_changes_no_bit_of_the_run() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let still = followed(ctx, |_, _| {});
    assert_eq!(still.2.events().len(), 1);
    let names = ["Jupiter", "Moon", "Saturn", "Sun", "Star", "Neptune"];
    let flown = followed(ctx, |b, k| {
        let to = names[k / 700 % names.len()];
        let who = b.things.iter().find(|t| t.name == to).map(|t| t.who);
        match k % 700 {
            0 if k > 0 => who.into_iter().for_each(|w| b.flight.fly(w, &b.things)),
            420..450 => b.flight.zoom(0.7, who, (800.0, 450.0), SIZE, &b.things),
            450..470 => b.flight.orbit(9.0, 2.0, &b.things),
            470..490 => b.flight.look(5.0, 3.0, 1e-3),
            500 => _ = b.flight.back(&b.things),
            _ => {}
        }
    });
    println!("{} frames without and {} with flights", still.3, flown.3);
    assert!(flown.3 > still.3 + 1000, "the clock did slow");
    assert_eq!((still.0, still.1), (flown.0, flown.1));
    assert_eq!(still.2, flown.2);
}

/// A run from before there were dates still opens: with its own two planets,
/// counted in years, and nothing said about today.
#[test]
fn a_run_without_a_date_still_opens() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(2000));
    let old = cosmos_reference::belt_run::start(0, 2000);
    let record = Record::new(old, receipt(ctx)).unwrap();
    b.begin(ctx, record, None).unwrap();
    ready(ctx, &mut b);
    play(ctx, &mut b, 30, 0.016);
    let names: Vec<_> = b.things.iter().map(|t| t.name).collect();
    assert_eq!(names, ["Sun", "Jupiter", "Saturn"]);
    assert_eq!((b.date(), b.when(0)), (None, "Year 0.0".to_string()));
    b.flight.fly(Who::Run(0), &b.things);
    play(ctx, &mut b, 500, 0.016);
    assert_eq!((b.flight.at(), b.flight.flies()), (Who::Run(0), false));
}

/// The small print is true for as long as it is there: it names the day of the
/// start as that, however far the run has gone, and says how the Sun is drawn
/// only while that is in the picture.
#[test]
fn the_small_print_stays_true() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.speed = 50.0;
    // Ten years on.
    while b.date().expect("it began on a day") < DAY + 3652.0 {
        stage.frames(&mut b, 1);
    }
    let begun = "1,000 asteroids, all made up, and so is what you throw. The planets \
                 began where they stood on 22 December 2026.";
    assert!(stage.find(&mut b, begun).is_some());

    let sun = crate::sun::HONEST_SUN;
    let eye = DVec3::new(0.6, -0.8, 0.0) * (4.5 * b.things[0].radius);
    for (to, seen) in [(DVec3::ZERO, true), (eye * 2.0, false)] {
        b.flight.look_from(eye, to, [0.0; 2]);
        stage.frames(&mut b, 3);
        // It comes after what the light is, where one is at the Sun.
        let says = stage.texts(&mut b).iter().any(|t| t.ends_with(sun));
        assert_eq!(says, seen, "{seen}");
        assert_eq!(stage.find(&mut b, begun).is_some(), !seen, "{seen}");
    }
}

/// The star can be taken and thrown from wherever it is seen, also from low over
/// a planet, where the planets' plane is seen from the side. Its name is no place
/// to fly to.
#[test]
fn the_star_is_thrown_from_a_planet() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(2000));
    stage.ready(&mut b);
    for name in ["Saturn", "Earth", "Neptune"] {
        b.again(ctx);
        b.waits = Some(edge());
        b.speed = 1e-3;
        let t = *b.things.iter().find(|t| t.name == name).unwrap();
        let star = d(edge());
        // Beside the planet, with the star right behind the camera's middle.
        let way = (star - t.r).normalize();
        let eye = t.r + (DVec3::Z * 0.3 - way).normalize() * (4.0 * t.radius);
        b.flight.look_from(eye, star, [0.02, -0.01]);
        stage.frames(&mut b, 30);
        let view = b.view(SCREEN);
        let [x, y, _] = view.place(star).expect("ahead");
        let (middle, scale) = ((x, y), 1.0);
        assert_eq!(
            b.point_at((x + 40.0, y), SCREEN, scale),
            None,
            "{name}: its name"
        );
        assert!(!b.fly_there(middle, SCREEN, scale) && !b.fly_there(middle, SCREEN, scale));

        assert!(b.take(&view, middle, 24.0, 1.0), "{name}");
        for k in 0..12 {
            b.pull(&view, (x + 14.0 * k as f64, y - 6.0 * k as f64), 1.0);
            std::thread::sleep(Duration::from_millis(8));
        }
        let hand = d(b.held.as_ref().unwrap().at);
        let at = view.place(hand).unwrap();
        assert!(
            (at[0] - x - 154.0).hypot(at[1] - y + 66.0) < 0.5,
            "{name}: {at:?}"
        );
        b.let_go(true);
        let thrown = b
            .star_now()
            .unwrap_or_else(|| panic!("{name}: {:?}", b.said));
        // To the right and up on the screen, as the pointer went.
        let to = d(thrown.v).normalize();
        assert!(
            to.dot(view.right) > 0.8 && to.dot(view.up) > 0.1,
            "{name}: {to}"
        );
        let speed = thrown.v.norm();
        assert!((0.1..=FASTEST * 1.001).contains(&speed), "{name}: {speed}");
    }
}

/// The middle of what `balls` add to a picture of nothing but the sky.
fn middle(stage: &mut Stage, b: &BeltMode, view: &View, ball: flight_draw::Ball) -> [f64; 2] {
    let ctx = stage.ctx;
    let words = SCREEN.0 as usize * SCREEN.1 as usize * 2;
    let dark = ctx.client.create_from_slice(&vec![0u8; words * 4]);
    ctx.client.flush().expect("flush compute");
    let image = SharedAllocation::of_handle(ctx, &dark);
    let mut picture = |balls: Vec<flight_draw::Ball>| {
        let pieces = flight_draw::Pieces {
            balls,
            ..Default::default()
        };
        let target = stage.target.create_view(&Default::default());
        let mut enc = ctx.device.create_command_encoder(&Default::default());
        let onto = Onto {
            device: &ctx.device,
            queue: &ctx.queue,
            encoder: &mut enc,
            view: &target,
            size: SCREEN,
        };
        let light = image.binding(words as u64 * 4);
        let all = 0..pieces.balls.len() as u32;
        let solid = |f: &FlightPass, pass: &mut wgpu::RenderPass| f.draw_balls(pass, &all);
        let frame = b.frame(view);
        stage
            .renderer
            .encode_flight(onto, &frame, light, &pieces, solid);
        let c = bench::encode_capture(&ctx.device, &mut enc, &stage.target);
        ctx.queue.submit([enc.finish()]);
        c.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let data = c.buffer.slice(..).get_mapped_range().expect("mapped");
        let rows = data.chunks(c.row as usize);
        let rows = rows.flat_map(|r| r[..SCREEN.0 as usize * 4].to_vec());
        rows.collect::<Vec<u8>>()
    };
    let (with, without) = (picture(vec![ball]), picture(vec![]));
    let (mut sum, mut at) = (0.0, [0.0; 2]);
    let pixels = with.chunks(4).zip(without.chunks(4));
    for (i, (a, b)) in pixels.enumerate() {
        let light = |c: &[u8]| (0..3).map(|k| c[k] as f64).sum::<f64>();
        // The sky's own noise is a step or two. A disc hides the stars behind it,
        // so all of its light counts and not only what it adds.
        let more = light(a);
        if (more - light(b)).abs() > 12.0 {
            let (x, y) = (i % SCREEN.0 as usize, i / SCREEN.0 as usize);
            sum += more;
            at[0] += more * (x as f64 + 0.5);
            at[1] += more * (y as f64 + 0.5);
        }
    }
    assert!(sum > 0.0, "nothing drawn");
    at.map(|x| x / sum)
}

/// The glow of a star that is a dot is only worked out around it. No edge of that
/// may show: one row of pixels is as bright as the next, all the way across.
#[test]
fn a_stars_glow_has_no_edge() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1));
    (b.show_hud, b.waits) = (false, None);
    stage.ready(&mut b);
    b.paused = true;
    let folder = std::env::temp_dir().join(format!("glow-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("glow.png");
    let radius = b.things[0].radius;
    for disc in [0.3, 0.66, 1.0, 1.15, 1.25, 1.7, 4.0, 12.0] {
        // Below the ecliptic, where there is no other body near the Sun.
        let view = b.view(SCREEN);
        let eye = DVec3::new(0.1, -0.2, -1.0).normalize() * (radius / (disc * view.pixel()));
        b.flight.look_from(eye, DVec3::ZERO, [0.0; 2]);
        stage.frames(&mut b, 5);
        stage.frame(&mut b, 0.0, vec![], Some(&path));
        let png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&path).unwrap()));
        let mut reader = png.read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        let (row, each) = (info.line_size, info.line_size / info.width as usize);
        // The middle of the light in a piece of a column: stars do not count.
        let light = |x: usize| {
            let some = (300..460).map(|y| data[y * row + x * each] as u32);
            let mut some: Vec<u32> = some.collect();
            some.sort_unstable();
            some[40..120].iter().sum::<u32>() as f64 / 80.0
        };
        // From where the glow is flat enough to the edge of the image.
        for x in 940..1580 {
            let (here, next) = (light(x), light(x + 6));
            let step = (here - next).abs();
            assert!(step < 1.5, "disc {disc}: {here} to {next} at {x}");
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Every body is drawn within a tenth of a pixel of where f64 has it, as a small and a
/// large disc, and nearly so as a dot from the start: where in a pixel a dot falls moves
/// its middle by up to 0.127 (24 places for each body, built-in AMD graphics).
#[test]
fn bodies_are_drawn_where_f64_has_them() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.paused = true;
    play(ctx, &mut b, 1, 0.016);
    let mut worst = 0.0f64;
    let things = b.things.clone();
    for t in &things {
        for far in [0.0, 3000.0, 60.0, 9.0] {
            if far > 0.0 {
                // Beside the middle, where the image's own axes do not help. A
                // large sphere there is an egg whose middle is farther out, so
                // that one is looked at straight.
                let eye = t.r + DVec3::new(0.6, -0.7, 0.3).normalize() * (far * t.radius);
                let past = if far > 20.0 {
                    [0.031, -0.017]
                } else {
                    [0.0; 2]
                };
                b.flight.look_from(eye, t.r, past);
            } else {
                b.flight = Flight::new();
                b.flight.update(0.0, 1.0, &things);
            }
            let view = b.view(SCREEN);
            let Some([x, y, _]) = view.place(t.r) else {
                continue;
            };
            let inside = (90.0..1510.0).contains(&x) && (90.0..870.0).contains(&y);
            if !inside {
                assert_eq!(far, 0.0, "{} at {x}, {y}", t.name);
                continue;
            }
            // Lit from the camera: a night side would move the middle. So would
            // what is on a map; `planet_draw` has a test of its own.
            let lit = Thing {
                color: [0.4; 3],
                face: None,
                ..*t
            };
            let ball = flight_draw::ball(&view, &lit, view.eye - t.r).expect("in view");
            let at = middle(&mut stage, &b, &view, ball);
            let away = (at[0] - x).hypot(at[1] - y);
            worst = worst.max(away);
            assert!(
                away < if far > 0.0 { 0.1 } else { 0.15 },
                "{} from {far} radii: {at:?}, not {x}, {y}",
                t.name
            );
        }
    }
    println!("{worst:.3} pixels at most");
}

/// The card leaves out no asteroid and puts none elsewhere: in squares of 40
/// pixels the light is what f64 says, from the start, from the edge of the belt,
/// from its middle and from a planet, with time under way. A clip plane, a depth
/// range or a camera's rounding would leave a gap here.
#[test]
fn every_asteroid_in_view_is_drawn() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const SIDE: usize = 40;
    let across = SCREEN.0 as usize / SIDE;
    let mut b = open(ctx, few(300_000));
    let out = DVec3::new(0.0, -0.53, 0.0);
    let earth = |b: &BeltMode| b.things.iter().find(|t| t.name == "Earth").unwrap().r;
    for k in 0..6 {
        // A quarter of a year on, and somewhere within a step.
        play(ctx, &mut b, 25, 0.01);
        match k {
            0 | 1 => {
                b.flight = Flight::new();
                b.flight.update(0.0, 1.0, &b.things);
            }
            2 => b
                .flight
                .look_from(out * 2.5 + DVec3::Z * 0.2, DVec3::ZERO, [0.1, 0.0]),
            3 => b
                .flight
                .look_from(out, out + DVec3::new(1.0, 0.2, 0.05), [0.0; 2]),
            4 => b.flight.look_from(out, DVec3::ZERO, [0.3, 0.1]),
            _ => {
                let eye = earth(&b) + DVec3::new(3e-5, 1e-5, 1e-5);
                b.flight.look_from(eye, earth(&b), [0.8, 0.0]);
            }
        }
        // Those that rush by are dimmed, which is no loss but would look like it.
        (b.paused, b.rush.0) = (true, 0.0);
        b.advance(0.0, SCREEN);
        b.paused = false;
        let view = b.view(SCREEN);
        let (_, stand) = b.shine(&view);
        let mut want = vec![0.0f64; across * SCREEN.1 as usize / SIDE];
        let h = b.run.belt().heavies();
        let moment = cosmos_reference::belt::Moment::<f64>::new(h.dt(), &h.moons.list);
        let (before, tau) = (b.run.belt().belt().before, b.tau());
        for a in b.run.belt().read() {
            let (r, v) = a.state(before, &moment);
            let Some(e) = about([r.x, r.y, r.z], [v.x, v.y, v.z], tau) else {
                continue;
            };
            let r = DVec3::from_array(e.s);
            let Some([x, y, _]) = view.place(r) else {
                continue;
            };
            let inside = (0.5..SCREEN.0 as f64 - 0.5).contains(&x)
                && (0.5..SCREEN.1 as f64 - 0.5).contains(&y);
            if inside {
                let far = (r - view.eye).length_squared();
                let much = (stand.gain as f64 / far).clamp(1.0, stand.most as f64);
                // Over its four nearest pixels, as the card spreads it.
                let (x, y) = (x - 0.5, y - 0.5);
                for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let part = |x: f64, i: f64| 1.0 - (x.floor() + i - x).abs();
                    let at = |x: f64, i: f64| (x.floor() + i) as usize / SIDE;
                    let share = part(x, i) * part(y, j);
                    want[at(y, j) * across + at(x, i)] += share * much.round();
                }
            }
        }
        let (image, words) = b.run.belt().belt().image().unwrap();
        let bytes = ctx.client.read_one(image).expect("read");
        let mut got = vec![0.0f64; want.len()];
        let counts = bytes[..words * 4].as_chunks::<4>().0.iter().enumerate();
        for (i, c) in counts {
            let i = i % (words / 2);
            let (x, y) = (i % SCREEN.0 as usize, i / SCREEN.0 as usize);
            let n = u32::from_le_bytes(*c) as f64 / cosmos_gpu::belt::FINE_UNITS as f64;
            got[y / SIDE * across + x / SIDE] += n;
        }
        let (all, seen) = (want.iter().sum::<f64>(), got.iter().sum::<f64>());
        assert!(
            all > 1e4 && (seen / all - 1.0).abs() < 2e-3,
            "{k}: {seen} of {all}"
        );
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            let bright = all / want.len() as f64;
            let off = (g - w).abs();
            assert!(
                off < 0.03 * w + 0.05 * bright,
                "{k}, square {i}: {g}, not {w}"
            );
        }
    }
}

/// While a kernel is made the belt stands: after half a second it says why, and no longer
/// once it goes on.
#[test]
fn a_belt_that_waits_says_so() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    stage.frames(&mut b, 3);
    let says = |stage: &mut Stage, b: &mut BeltMode| {
        stage.texts(b).iter().any(|t| t == crate::kernels::WAITS)
    };
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let work = std::thread::spawn(move || crate::kernels::beside(|| _ = wait.recv()));
    let begun = Instant::now();
    while !b.stands {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 10, "it never stood");
    }
    assert!(!says(&mut stage, &mut b), "at once");
    std::thread::sleep(Duration::from_millis(600));
    stage.frames(&mut b, 1);
    assert!(b.stands && says(&mut stage, &mut b));
    go.send(()).unwrap();
    work.join().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    stage.frames(&mut b, 2);
    assert!(!b.stands && !says(&mut stage, &mut b));
}

/// Whoever asked for the ring patch and went to the planets before it was there ended the
/// program: the first frame stood, and had no picture before it to show.
#[test]
fn a_belt_that_stands_from_the_first_frame_waits() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let work = std::thread::spawn(move || crate::kernels::beside(|| _ = wait.recv()));
    // The place before this one has a picture, and says that it can stand.
    let begun = Instant::now();
    while !crate::kernels::stands(true) {
        assert!(begun.elapsed().as_secs() < 10, "it never stood");
    }
    stage.frames(&mut b, 3);
    assert!(b.stands && !b.has_a_picture());
    go.send(()).unwrap();
    work.join().unwrap();
    stage.frames(&mut b, 2);
    assert!(!b.stands && b.has_a_picture());
}

/// Asteroids close by do not shake. The camera stands among them and moves
/// slowly, and each frame the card has one where f64 has it, but for the
/// asteroid's own 32 bits: some 100 km, of which a pixel here is 5,000.
#[test]
fn asteroids_near_the_camera_do_not_shake() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(1));
    b.speed = 1.0 / 365.25;
    let mut last: Option<DVec3> = None;
    let mut worst = (0.0f64, 0.0f64);
    for k in 0..300 {
        // Where it is in this frame, by the processor and in f64.
        let now = {
            let h = b.run.belt().heavies();
            let (dt, tau) = (h.dt(), b.left + 0.016 * b.speed / YEAR);
            let bodies = &h.moons.list;
            let moment = cosmos_reference::belt::Moment::<f64>::new(dt, bodies);
            let a = b.run.belt().read()[0];
            let before = b.run.belt().belt().before;
            let (r, v) = a.state(before, &moment);
            let end = about([r.x, r.y, r.z], [v.x, v.y, v.z], tau).unwrap();
            DVec3::from_array(end.s)
        };
        let eye = now
            + DVec3::new(0.7, -0.7, 0.1).normalize() * 0.01
            + DVec3::new(0.0, 0.0, 1.0) * (1e-7 * k as f64);
        b.flight.look_from(eye, now, [0.02, 0.01]);
        b.advance(0.016, SCREEN);
        let view = b.view(SCREEN);
        let (image, words) = b.run.belt().belt().image().unwrap();
        let bytes = ctx.client.read_one(image).expect("read");
        let counts = bytes[..words * 4].as_chunks::<4>().0;
        let counts = counts.iter().map(|c| u32::from_le_bytes(*c));
        let (mut sum, mut at) = (0.0, [0.0; 2]);
        for (i, n) in counts.enumerate().filter(|c| c.1 > 0) {
            let i = i % (words / 2);
            sum += n as f64;
            at[0] += n as f64 * ((i % SCREEN.0 as usize) as f64 + 0.5);
            at[1] += n as f64 * ((i / SCREEN.0 as usize) as f64 + 0.5);
        }
        assert!(sum > 0.0, "it is in view");
        let at = DVec3::new(at[0] / sum, at[1] / sum, 0.0);
        let [x, y, _] = view.place(now).unwrap();
        let off = at - DVec3::new(x, y, 0.0);
        worst.0 = worst.0.max(off.length());
        if let Some(last) = last {
            worst.1 = worst.1.max((off - last).length());
        }
        last = Some(off);
    }
    println!(
        "{:.3} pixels off, {:.3} from one frame to the next",
        worst.0, worst.1
    );
    assert!(worst.0 < 0.25 && worst.1 < 0.1, "{worst:?}");
}

/// One fixed flight, timed: to Saturn, Earth, Jupiter, down to the Sun, through the
/// belt with a star thrown, and home, at a year a second, with the card idle before
/// each frame. For `COSMOS_ASTEROIDS`, or 1, 10 and 50 million; 0 are the known
/// ones.
#[test]
#[ignore = "a measurement"]
fn frame_times_of_a_flight() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    fn say(what: &str, times: &[f64]) {
        let mut times = times.to_vec();
        times.sort_by(f64::total_cmp);
        let at = |x: f64| times[((times.len() - 1) as f64 * x) as usize];
        println!(
            "  {what:<18} {:>5} frames, median {:>6.2} ms, 95% {:>6.2}, 99% {:>6.2}, longest {:>6.2}",
            times.len(),
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0)
        );
    }
    println!("{}", ctx.adapter_summary());
    let mut stage = Stage::new(ctx);
    let all = [1_000_000, 10_000_000, 50_000_000];
    let asked = std::env::var("COSMOS_ASTEROIDS").map(|n| n.parse().unwrap());
    for n in asked.map_or(all.to_vec(), |n| vec![n]) {
        let plan = Plan {
            asteroids: Some(n).filter(|&n| n > 0),
            ..few(n)
        };
        let mut b = BeltMode::new(ctx, &plan);
        stage.ready(&mut b);
        stage.frames(&mut b, 60);
        let idle = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        idle.expect("poll");
        let (n, which) = (b.asteroids(), b.which());
        println!("{n} asteroids, {which:?}, {} x {}", SCREEN.0, SCREEN.1);
        let mut every = vec![];
        let mut run = |b: &mut BeltMode, stage: &mut Stage, what: &str, frames: usize, near| {
            let mut times = vec![];
            let mut k = 0;
            while k < frames || b.flight.flies() {
                k += 1;
                // Nearer by hand, once it has arrived.
                if let Some(who) = near
                    && !b.flight.flies()
                    && k % 5 == 0
                {
                    let middle = (800.0, 480.0);
                    b.flight.zoom(1.0, Some(who), middle, SCREEN, &b.things);
                }
                let begun = Instant::now();
                stage.frame(b, 1.0 / 60.0, vec![], None);
                let wait = ctx.device.poll(wgpu::PollType::wait_indefinitely());
                wait.expect("poll");
                times.push(begun.elapsed().as_secs_f64() * 1e3);
            }
            say(what, &times);
            every.extend(times);
        };
        run(&mut b, &mut stage, "at the start", 120, None);
        for (name, what) in [
            ("Saturn", "to Saturn"),
            ("Earth", "to Earth"),
            ("Jupiter", "to Jupiter"),
            ("Sun", "to the Sun"),
        ] {
            let to = b.things.iter().find(|t| t.name == name).unwrap().who;
            b.flight.fly(to, &b.things);
            run(&mut b, &mut stage, what, 420, Some(to));
        }
        let r = DVec3::new(0.0, -0.53, 0.02);
        b.flight
            .look_from(r, r + DVec3::new(1.0, 0.3, 0.0), [0.0; 2]);
        run(&mut b, &mut stage, "among them", 120, None);
        b.throw_for_me();
        run(&mut b, &mut stage, "with a star", 300, None);
        b.flight.home(&b.things);
        run(&mut b, &mut stage, "home", 200, None);
        say("all", &every);
        b.leave(ctx, &mut stage.renderer);
    }
}

/// What a player does with all bodies, timed at 2560 x 1440 without a window: the real belt,
/// three stars thrown, a planet in the hand and thrown, taken back, fast and slow. Each
/// frame waits for the card, as at worst in the window. `COSMOS_ASTEROIDS` as above.
#[test]
#[ignore = "a measurement"]
fn frame_times_of_throws() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    const LARGE: (u32, u32) = (2560, 1440);
    println!("{}", ctx.adapter_summary());
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(0, |n| n.parse().unwrap());
    let plan = Plan {
        asteroids: Some(n).filter(|&n| n > 0),
        ..few(n)
    };
    let mut stage = Stage::of_size(ctx, LARGE);
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    // The first seconds make kernels and pipelines.
    stage.frames(&mut b, 300);
    println!("{} asteroids, {:?}", b.asteroids(), b.which());
    let mut every = vec![];
    let mut run = |b: &mut BeltMode, what: &str, frames: usize, hand: Option<(f64, f64)>| {
        let mut times = vec![];
        let mut late = vec![];
        for k in 0..frames {
            let begun = Instant::now();
            let tick = b.run.belt().heavies().tick;
            if let Some(at) = hand {
                let a = k as f64 * 0.02;
                let to = (at.0 + 200.0 * a.sin(), at.1 - 120.0 * (1.0 - a.cos()));
                b.pull(&b.view(LARGE), to, 1.0);
            }
            stage.frame(b, 1.0 / 60.0, vec![], None);
            let wait = ctx.device.poll(wgpu::PollType::wait_indefinitely());
            wait.expect("poll");
            times.push(begun.elapsed().as_secs_f64() * 1e3);
            let h = b.run.belt().heavies();
            let steps = (h.tick - tick.min(h.tick)) / h.stride();
            late.extend((times[k] > 16.7).then_some((k, times[k].round(), steps)));
        }
        if !late.is_empty() {
            println!("    late: frame, ms, steps in it: {late:?}");
        }
        every.extend(times.iter().copied());
        times.sort_by(f64::total_cmp);
        let at = |x: f64| times[((times.len() - 1) as f64 * x) as usize];
        let slow = times.iter().filter(|t| **t > 16.7).count();
        println!(
            "  {what:<26} {frames:>5} frames, median {:>6.2} ms, 99% {:>6.2}, longest {:>6.2}, \
             over 16.7: {slow}, over 33: {}",
            at(0.5),
            at(0.99),
            at(1.0),
            times.iter().filter(|t| **t > 33.0).count()
        );
    };
    b.speed = 1.0;
    run(&mut b, "nobody touches anything", 600, None);
    for k in ["one star", "two stars", "three stars"] {
        b.throw_for_me();
        run(&mut b, k, 400, None);
    }
    for speed in [5.0, 20.0, 200.0] {
        b.speed = speed;
        let what = format!("{speed} years a second");
        run(&mut b, &what, 300, None);
        println!("    reached {:.0}% of it", 100.0 * b.reached);
    }
    b.speed = 1.0;
    // Beside the Earth, or what is left of the planets.
    let there = b.system();
    let worlds = [World::Earth, World::Mars, World::Venus, World::Jupiter];
    let id = worlds
        .map(World::id)
        .into_iter()
        .find(|id| there.get(*id).is_some());
    let id = id.expect("a world is left");
    b.flight.fly(Who::Run(id), &b.things);
    run(&mut b, "the flight to a world", 500, None);
    let p = b
        .view(LARGE)
        .place(d(b.system().get(id).unwrap().r))
        .unwrap();
    assert!(b.take(&b.view(LARGE), (p[0], p[1]), 24.0, 1.0));
    run(&mut b, "it is in the hand", 400, Some((p[0], p[1])));
    b.let_go(true);
    run(&mut b, "it is thrown", 400, None);
    b.asked = Some(Ask::Undo { again: false });
    run(&mut b, "that is taken back", 200, None);
    b.flight.home(&b.things);
    run(&mut b, "home", 400, None);
    every.sort_by(f64::total_cmp);
    let share = |x: f64| every[((every.len() - 1) as f64 * x) as usize];
    println!(
        "  all: {} frames, median {:.2} ms, 99% {:.2}, 99.9% {:.2}, longest {:.2}",
        every.len(),
        share(0.5),
        share(0.99),
        share(0.999),
        share(1.0)
    );
}

/// Four frames in a row from the middle of the belt, to see whether asteroids
/// that rush by flicker. Into the folder that `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_from_the_middle_of_the_belt() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(2_000_000, |n| n.parse().unwrap());
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(n));
    stage.ready(&mut b);
    let r = DVec3::new(0.0, -0.53, 0.01);
    b.flight
        .look_from(r, r + DVec3::new(1.0, 0.9, 0.0), [0.0; 2]);
    for speed in [1.0, 0.0] {
        b.paused = speed == 0.0;
        stage.frames(&mut b, 60);
        for k in 0..2 {
            let path = folder.join(format!("among-{speed}-{k}.png"));
            stage.frame(&mut b, 0.016, vec![], Some(&path));
        }
    }
}

/// A file of known asteroids, made up for a test, with Ceres and Apophis in it.
fn a_catalogue(source: &str) -> Arc<Known> {
    let around = cosmos_reference::planets::start_on(0, 1, DAY).jupiter;
    let mut all: Vec<_> = cosmos_reference::belt::made_up(9, 20_000, around)
        .into_iter()
        .enumerate()
        .map(|(k, (r, v, _))| (None, (k % 45) as u8, r, v))
        .collect();
    for (number, a, e, angles) in [
        (1, 2.77, 0.08, [0.18, 1.4, 2.7, 0.3]),
        (99_942, 0.92, 0.19, [0.06, 3.6, 5.8, 1.0]),
    ] {
        let (r, v) = cosmos_reference::belt::ellipse(1.0, a / AU, e, angles);
        all.push((Some(number), 12, r, v));
    }
    Arc::new(Known::new(DAY, source, 25_000, &all).unwrap())
}

fn known(source: &str) -> Plan {
    Plan {
        known: Some(Ok(a_catalogue(source))),
        date: Some(DAY + 0.4),
        zone: Some(0.0),
        ..Plan::default()
    }
}

/// The belt opens with every known asteroid, says so, and never calls a made-up
/// one real. A run of them is saved, opened, and refused with another file.
#[test]
fn real_and_made_up_asteroids_are_never_mixed_up() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, known("One"));
    let words = |b: &BeltMode| b.what_is_real(b.run.record().start().date.unwrap());
    assert_eq!((b.which(), b.asteroids()), (Which::Known, 20_000));
    let said = words(&b);
    let put = "20,002 real asteroids where their orbits put them on 22 December 2026";
    assert!(said.starts_with(put), "{said}");
    assert!(
        said.contains("moved on from there by this program"),
        "{said}"
    );
    let credit = b.credit().unwrap();
    assert!(
        credit.starts_with("Orbits: One. 20,002 of the 25,000"),
        "{credit}"
    );
    // The panel promises neither all of them nor that each is there.
    let mut stage = Stage::new(ctx);
    b.panel = true;
    stage.frames(&mut b, 30);
    let texts = stage.texts(&mut b);
    let choice = "Every asteroid whose orbit is well known";
    assert!(texts.iter().any(|t| t == choice), "{texts:?}");
    let promises = |t: &String| t.contains("very known asteroid") || t.contains("where it is");
    assert!(!texts.iter().any(promises), "{texts:?}");
    let off = "half were within 5,000 km and the farthest was 9 million off";
    assert!(texts.iter().any(|t| t.contains(off)), "{texts:?}");
    let ceres = |b: &BeltMode| b.things.iter().find(|t| t.name == "Ceres").copied();
    play(ctx, &mut b, 60, 0.016);
    throw(&mut b, 4.0);
    play(ctx, &mut b, 60, 0.016);
    let (end, there) = (hash(&b), ceres(&b).expect("a named one").r);
    let dir = std::env::temp_dir().join(format!("real-{}", std::process::id()));
    b.save(&dir.join(FILE));
    let file = PathBuf::from(b.path.clone());

    // Made-up ones, and back.
    b.choose(ctx, Which::MadeUp(3000));
    ready(ctx, &mut b);
    play(ctx, &mut b, 2, 0.016);
    assert_eq!(
        (b.which(), ceres(&b).is_none()),
        (Which::MadeUp(3000), true)
    );
    let said = words(&b);
    assert!(said.starts_with("3,000 asteroids, all made up"), "{said}");
    assert_eq!((b.credit(), b.sizes), (None, [0.0; 2]));
    b.choose(ctx, Which::Known);
    ready(ctx, &mut b);
    assert!(b.sizes[1] > 0.0);

    // The saved run, with the same file and with another.
    let mut again = open(
        ctx,
        Plan {
            open: Some(file.clone()),
            ..known("One")
        },
    );
    assert_eq!(again.which(), Which::Known);
    again.speed = 15.0;
    play(ctx, &mut again, 200, 0.013);
    assert_eq!(
        (hash(&again), again.paused),
        (end, true),
        "{:?}",
        again.said
    );
    let off = (ceres(&again).unwrap().r - there).length();
    assert!(off < 0.3, "not at the same moment of a step: {off}");
    for plan in [
        known("Another"),
        Plan {
            known: Some(Err("no file".into())),
            ..few(2000)
        },
    ] {
        let refused = open(
            ctx,
            Plan {
                open: Some(file.clone()),
                ..plan
            },
        );
        let (ok, text) = refused.file_status.clone().unwrap();
        assert!(!ok && text.contains("asteroids"), "{text}");
        assert_eq!(refused.run.record().events().len(), 0);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Without the file the belt is made up, and the player reads why.
#[test]
fn without_their_file_the_asteroids_are_made_up() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            known: Some(Err("the file x is missing".into())),
            date: Some(DAY),
            ..Plan::default()
        },
    );
    assert_eq!(b.which(), Which::MadeUp(COUNTS[2]));
    let said = b.said.clone().unwrap();
    assert_eq!(said, "The file x is missing. The asteroids are made up.");
    // Asked for, they are not promised either.
    b.choose(ctx, Which::Known);
    assert_eq!(b.which(), Which::MadeUp(COUNTS[0]));
}

/// To an asteroid with a name and down to it, while time goes on: it fills the
/// picture and does not shake. Going back in the run takes it along.
#[test]
fn one_can_fly_to_ceres() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, known("One"));
    play(ctx, &mut b, 30, 0.016);
    let ceres = |b: &BeltMode| *b.things.iter().find(|t| t.who == Who::Rock(1)).unwrap();
    let begun = (b.run.place().tick, ceres(&b).r);
    b.flight.fly(Who::Rock(1), &b.things);
    play(ctx, &mut b, 420, 0.016);
    assert_eq!((b.flight.at(), b.flight.flies()), (Who::Rock(1), false));
    let (mut last, mut most) = (None, 0.0f64);
    for _ in 0..200 {
        play(ctx, &mut b, 1, 0.016);
        let view = b.view(SCREEN);
        let t = ceres(&b);
        assert!(
            (250.0..400.0).contains(&view.pixels(&t)),
            "{}",
            view.pixels(&t)
        );
        let [x, y, _] = view.place(t.r).unwrap();
        if let Some((a, b)) = last.replace((x, y)) {
            most = most.max((x - a).hypot(y - b));
        }
    }
    assert!(most < 0.1, "{most} pixels from one frame to the next");
    // Hours a second here, or the Sun would race over it.
    assert!(b.pace() < 0.01, "{}", b.pace());
    go(ctx, &mut b, Goal::before(begun.0));
    let off = (ceres(&b).r - begun.1).length();
    assert!(off < 0.3 && b.run.place().tick == begun.0, "{off}");
    // What is wrong with Apophis is said at Apophis.
    b.flight.fly(Who::Rock(99_942), &b.things);
    assert!(b.what_is_real(DAY).contains("Earth pulls at nothing"));
}

/// The belt and a thrown star from beside the Sun, with that in the picture and
/// behind the camera. Into the folder that `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_from_beside_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(2_000_000, |n| n.parse().unwrap());
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(n));
    stage.ready(&mut b);
    b.throw_for_me();
    while b.star_now().is_some_and(|m| m.r.norm() > 4.5 / AU) {
        stage.frames(&mut b, 1);
    }
    b.paused = true;
    let star = d(b.star_now().expect("on its way").r).normalize();
    let turned = |by: f64| glam::DQuat::from_rotation_z(by) * star;
    for (name, sun, ahead) in [("beside", 0.62, 0.24), ("behind", 3.0, 0.1)] {
        let eye = turned(sun) * (-4.47 * b.things[0].radius);
        b.flight.look_from(eye, eye + turned(ahead), [0.0; 2]);
        stage.frames(&mut b, 200);
        stage.frame(
            &mut b,
            0.0,
            vec![],
            Some(&folder.join(format!("{name}.png"))),
        );
    }
}

/// The real asteroids from their file, in pictures, into the folder that
/// `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_real_belt() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let plan = Plan {
        date: Some(DAY + 1.0),
        ..Plan::default()
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &plan);
    assert_eq!(b.which(), Which::Known, "{:?}", b.said);
    b.panel = std::env::var_os("COSMOS_PANEL").is_some();
    let begun = Instant::now();
    stage.ready(&mut b);
    println!("made in {:.1?}", begun.elapsed());
    stage.frames(&mut b, 60);
    let save = |b: &mut BeltMode, stage: &mut Stage, name: &str| {
        let path = folder.join(format!("real-{name}.png"));
        stage.frame(b, 0.0, vec![], Some(&path));
    };
    save(&mut b, &mut stage, "home");
    let shots = std::env::var("COSMOS_FLY").unwrap_or("top wide in Ceres Vesta Eris".into());
    for name in shots.split_whitespace() {
        match name {
            "top" | "wide" | "in" => {
                let (eye, at) = match name {
                    "top" => (DVec3::new(0.0, -0.01, 3.2), DVec3::ZERO),
                    "wide" => (DVec3::new(0.0, -16.0, 9.0), DVec3::ZERO),
                    _ => (DVec3::new(0.0, -0.53, 0.01), DVec3::new(1.0, 0.37, 0.01)),
                };
                b.flight.look_from(eye, at, [0.0; 2]);
                b.paused = true;
                stage.frames(&mut b, 90);
            }
            // Nine years after it was thrown.
            "star" => {
                b.flight.home(&b.things);
                b.paused = false;
                b.throw_for_me();
                let end = b.run.place().tick + (9.0 / years(1)) as u64;
                while b.run.place().tick < end {
                    stage.frames(&mut b, 1);
                }
            }
            _ => {
                let to = b.things.iter().find(|t| t.name == name).unwrap().who;
                b.flight.fly(to, &b.things);
                let mut k = 0;
                while b.flight.flies() {
                    stage.frames(&mut b, 1);
                    k += 1;
                    if k == 60 {
                        save(&mut b, &mut stage, &format!("{name}-way"));
                    }
                }
                stage.frames(&mut b, 60);
            }
        }
        save(&mut b, &mut stage, name);
    }
}

/// A flight in pictures, drawn without a window into the folder that
/// `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_a_flight() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let n = std::env::var("COSMOS_ASTEROIDS").map_or(2_000_000, |n| n.parse().unwrap());
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(n));
    stage.ready(&mut b);
    stage.frames(&mut b, 60);
    stage.frame(&mut b, 0.0, vec![], Some(&folder.join("fly-0.png")));
    let shots = std::env::var("COSMOS_FLY").unwrap_or("Jupiter Saturn Earth Moon Sun".into());
    for name in shots.split_whitespace() {
        if name == "Star" {
            b.throw_for_me();
            stage.frames(&mut b, 5);
        }
        let to = b.things.iter().find(|t| t.name == name).unwrap().who;
        b.flight.fly(to, &b.things);
        let mut k = 0;
        while b.flight.flies() {
            stage.frames(&mut b, 1);
            k += 1;
            if k % 60 == 0 {
                let path = folder.join(format!("fly-{name}-{}.png", k / 60));
                stage.frame(&mut b, 0.0, vec![], Some(&path));
            }
        }
        stage.frames(&mut b, 60);
        println!("{name}: {k} frames, {}", b.time_text());
        stage.frame(
            &mut b,
            0.0,
            vec![],
            Some(&folder.join(format!("fly-{name}.png"))),
        );
    }
    b.flight.back(&b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 60);
    stage.frame(&mut b, 0.0, vec![], Some(&folder.join("fly-back.png")));
}

/// The real asteroids could not be brought to their day, and the card still has
/// programs to get ready: that is not forgotten meanwhile. The player reads it, and no
/// empty belt goes as every known asteroid.
#[test]
fn a_failure_while_they_load_is_not_lost() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    // The second: whoever made them is gone without a word.
    for why in [Some("the asteroids are damaged"), None] {
        let mut b = BeltMode::new(ctx, &known("One"));
        let maker = b.maker.as_mut().expect("it loads");
        let (to, parts) = sync_channel(1);
        if let Some(why) = why {
            to.send((0, Err(why.into()))).unwrap();
        }
        drop(to);
        maker.parts = parts;
        b.crew = None;
        let begun = Instant::now();
        while b.maker.is_some() && b.which() == Which::Known {
            b.load(ctx);
            assert!(begun.elapsed().as_secs() < 20, "it waits for ever");
        }
        assert_eq!(b.which(), Which::MadeUp(COUNTS[0]), "{:?}", b.said);
        let why = why.unwrap_or("the asteroids could not be made");
        assert_eq!(b.said, Some(say(why)));
        let (ok, text) = b.file_status.clone().expect("said in the panel too");
        assert_eq!((ok, &*text), (false, why));
        ready(ctx, &mut b);
        assert_eq!(b.run.belt().belt().len(), COUNTS[0]);
    }
}

/// A run begins at this very moment wherever one is, so Earth has the hour that it
/// has. The screen has the day of the calendar on the wall, also where that is not the
/// day in Greenwich.
#[test]
fn a_run_begins_now_and_has_the_day_that_it_is_here() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    use cosmos_reference::planets::{date_text, place};
    // One place where it is still yesterday and one where it is tomorrow.
    let hour = (today() + 0.5).fract();
    for zone in [-hour - 0.02, 0.0, 1.02 - hour] {
        let plan = Plan {
            asteroids: Some(1000),
            zone: Some(zone),
            ..Plan::default()
        };
        let b = open(ctx, plan);
        let start = b.run.record().start().date.expect("a day");
        assert!(
            (start - today()).abs() < 1.0 / 1440.0,
            "{start}, {}",
            today()
        );
        assert_eq!(b.when(0), date_text(today() + zone));
        assert_eq!(b.when(0) == date_text(today()), zone == 0.0, "{zone}");
        // At noon in Greenwich the Sun stands over it, and an hour later 15 degrees
        // farther west. The equation of time makes it four degrees at most.
        let sun = place(World::Earth, start) * -1.0;
        let (_, lon) = cosmos_reference::turning::below(World::Earth, start, sun);
        let should = 180.0 - 360.0 * (start + 0.5).fract();
        assert!(
            (lon - should + 540.0).rem_euclid(360.0) - 180.0 < 4.5,
            "{lon} for {should}"
        );
        assert!(
            (lon - should + 540.0).rem_euclid(360.0) - 180.0 > -4.5,
            "{lon} for {should}"
        );
    }
    let here = chrono::Local::now().format("%-d %B %Y").to_string();
    assert_eq!(date_text(today() + flying::zone_here()), here);
}

/// A reason that is already a sentence gets no second full stop.
#[test]
fn a_reason_ends_with_one_full_stop() {
    assert_eq!(say("no room. Try 1 million."), "No room. Try 1 million.");
    assert_eq!(say("no room"), "No room.");
}

/// A planet behind the buttons at the top or behind the list at the left has its name at the
/// edge of what is free, as one outside the picture has.
#[test]
fn a_planet_behind_buttons_has_a_name() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.paused = true;
    stage.frames(&mut b, 60);
    let list = b.names.tries.expect("the list is there");
    for to in [egui::pos2(571.0, 10.0), list.center()] {
        // Neptune along the line of sight through that place.
        let view = b.view(SCREEN);
        let id = World::Neptune.id();
        let far = d(b.system().get(id).unwrap().r).length();
        let k = b.things.iter().position(|t| t.who == Who::Run(id)).unwrap();
        let ray = view.ray((to.x as f64, to.y as f64));
        b.things[k].r = view.eye + ray * far;
        let t = b.things[k];
        let at = view.place(t.r).expect("before the camera");
        assert!((at[0] - to.x as f64).hypot(at[1] - to.y as f64) < 2.0);
        let screen = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(SCREEN.0 as f32, SCREEN.1 as f32),
        );
        assert!(b.is_beyond(&t, &view, 1.0, screen), "{to:?}");
        // There is room for it, and that is beside the list.
        let mut names = std::collections::HashMap::new();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let _ = egui::Context::default().run_ui(input, |ui| {
            let painter = ui.painter().clone();
            b.names_beyond(&painter, &view, (1.0, screen, 0.1), vec![list], &mut names);
        });
        let (_, name) = names.get(&t.who).expect("it has a name");
        assert!(!name.intersects(list), "{name:?}");
    }
}
