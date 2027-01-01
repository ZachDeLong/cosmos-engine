//! A system of the player's own (research/notes/own-system.md, points 10 and 11), as a hand
//! builds it: with the window's own calls, in whole frames.

use super::lot_tests::{carry, off_round, press, release, thing};
use super::own::TYPE;
use super::*;
use cosmos_core::belt_run::GHOST;

fn own() -> Plan {
    Plan {
        own: true,
        ..few(1000)
    }
}

fn names(b: &BeltMode) -> Vec<&'static str> {
    b.things.iter().map(|t| t.name).collect()
}

/// Drag thing `k` from below to `to`, and let go of it still.
fn put(stage: &mut Stage, b: &mut BeltMode, k: usize, to: (f64, f64)) -> Body {
    let before = b.bodies_now().len();
    let from = thing(b, k);
    assert!(press(stage, b, from), "{k}");
    carry(stage, b, from, to);
    std::thread::sleep(Duration::from_millis(150));
    stage.frames(b, 1);
    release(b);
    let all = b.bodies_now();
    assert_eq!(all.len(), before + 1, "{k}: {:?}", b.said);
    *all.iter().max_by_key(|x| x.id).unwrap()
}

fn undo(stage: &mut Stage, b: &mut BeltMode) {
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(b);
}

/// A star, seven things to put in, one line that says what to do, and time that waits.
#[test]
fn the_first_second() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 40);
    assert!(b.is_own() && b.paused && b.asteroids() == 0);
    assert_eq!(b.run.place().tick, 0);
    assert_eq!(names(&b), ["Star"]);
    assert_eq!(b.lot.expect("there").things.len(), own::LOT.len());
    let says = stage.texts(&mut b);
    let has = |text: &str| says.iter().any(|t| t == text);
    for text in [
        "YOUR OWN SYSTEM",
        "Drag a world in from below. Let go, and it goes round the star.",
        "As far as Jupiter",
        "The real planets",
        "Saturn",
        "Year 0.0",
    ] {
        assert!(has(text), "{text}: {says:?}");
    }
    for text in [
        "Try this",
        "ASTEROID BELT",
        "Every asteroid whose orbit is well known",
    ] {
        assert!(!has(text), "{text}");
    }
    let dir = std::env::temp_dir().join(format!("own-first-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("first.png");
    stage.frame(&mut b, 0.016, vec![], Some(&path));
    assert!(path.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Each of the seven goes round the star where it was let go, has its name, and is taken back.
#[test]
fn whatever_is_put_in_goes_round() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    for (k, one) in own::LOT.iter().enumerate() {
        let new = put(&mut stage, &mut b, k, (520.0, 330.0));
        assert!(!b.paused, "{}: time goes on", one.name);
        let shown = in_stage(&b, new.r);
        let off = (shown.0 - 520.0).hypot(shown.1 - 330.0);
        assert!(off < 3.0, "{}: {off}", one.name);
        if new.gm < 0.1 {
            assert!(off_round(&new) < 0.03, "{}: {}", one.name, off_round(&new));
        }
        stage.frames(&mut b, 20);
        let name = if one.name == "Star" {
            "Star 2"
        } else {
            one.name
        };
        assert_eq!(names(&b), ["Star", name]);
        undo(&mut stage, &mut b);
        assert_eq!(b.bodies_now().len(), 0);
    }
    // Two of a kind have two names, and the words say which.
    for (n, to) in [(1, (520.0, 330.0)), (2, (1050.0, 300.0))] {
        let id = put(&mut stage, &mut b, 2, to).id;
        stage.frames(&mut b, 5);
        let name = ["the Earth", "Earth 2"][n - 1];
        assert_eq!(b.called(id), name);
    }
    assert_eq!(names(&b), ["Star", "Earth", "Earth 2"]);
}

/// The one Saturn has its face and its ring, and nobody goes into that.
#[test]
fn only_the_first_saturn_has_a_ring() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    let first = put(&mut stage, &mut b, 4, (520.0, 330.0)).id;
    put(&mut stage, &mut b, 4, (1050.0, 300.0));
    stage.frames(&mut b, 5);
    let ringed = |b: &BeltMode| -> Vec<Who> {
        let its = b
            .things
            .iter()
            .filter(|t| crate::render::ring_draw::has_ring(t));
        its.map(|t| t.who).collect()
    };
    assert_eq!(ringed(&b), [Who::Run(first)]);
    b.flight.fly(Who::Run(first), &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 30);
    // The door asks this before it opens.
    assert!(b.saturn().is_some() && !b.is_for_saturn());
}

/// A card has a row for the type. Whoever looks like Mars is called that, and is as heavy as
/// before.
#[test]
fn a_world_can_look_like_another() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    let earth = put(&mut stage, &mut b, 2, (520.0, 330.0));
    b.paused = true;
    stage.frames(&mut b, 5);
    b.clicked(
        in_stage(&b, b.system().get(earth.id).unwrap().r),
        SCREEN,
        1.0,
    );
    stage.frames(&mut b, 3);
    let says = stage.texts(&mut b);
    assert!(says.iter().any(|t| t == TYPE), "{says:?}");
    // The list opens with a click, and a click on a line there is a choice.
    let at = says.iter().filter(|t| *t == "Earth").count();
    assert!(at >= 2, "on the card and in its row: {says:?}");
    let look = World::Mars.look();
    let radius = radius_of(look, earth.gm);
    let id = earth.id;
    assert!(b.act(Deed::Look { id, look, radius }), "{:?}", b.said);
    stage.frames(&mut b, 3);
    let now = *b.system().get(id).unwrap();
    assert_eq!((now.look, now.gm, now.radius), (look, earth.gm, radius));
    let t = *b.things.iter().find(|t| t.who == Who::Run(id)).unwrap();
    assert_eq!((t.name, t.face.unwrap().world), ("Mars", World::Mars));
    // Every look there is can be drawn.
    for look in own::looks() {
        let radius = radius_of(look, earth.gm);
        assert!(
            b.act(Deed::Look { id, look, radius }),
            "{look:?}: {:?}",
            b.said
        );
        stage.frames(&mut b, 2);
    }
    // The star is no world, and has no such row.
    b.card = Some(world_card::Card::new(SUN, egui::pos2(700.0, 400.0)));
    stage.frames(&mut b, 3);
    let says = stage.texts(&mut b);
    assert!(says.iter().any(|t| t == "The star"), "{says:?}");
    assert!(!says.iter().any(|t| t == TYPE));
}

/// Beside an Earth a Moon from below goes round that.
#[test]
fn an_earth_gets_a_moon() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    let earth = put(&mut stage, &mut b, 2, (520.0, 330.0)).id;
    // It has to be in a picture before one can go there.
    stage.frames(&mut b, 2);
    b.flight
        .fly_near(Who::Run(earth), 60.0 * World::Earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 30);
    let (x, y) = on_screen_of(&b, earth);
    let moon = put(&mut stage, &mut b, 0, (x + 260.0, y - 40.0)).id;
    for _ in 0..100 {
        stage.frames(&mut b, 1);
        let all = b.system();
        let moon = all.get(moon).expect("it is there");
        assert_eq!(cosmos_reference::coming::about(&all, moon), earth);
    }
}

/// Saved, opened again, and all is as it was left, to the last bit: at the end of the file,
/// and time waits. Whoever has not asked for such systems is told how.
#[test]
fn a_system_is_saved_and_opened() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("own-system-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    assert_eq!(b.path, own::FILE);
    put(&mut stage, &mut b, 2, (520.0, 330.0));
    stage.frames(&mut b, 60);
    put(&mut stage, &mut b, 5, (1150.0, 250.0));
    b.speed = 2.0;
    stage.frames(&mut b, 120);
    b.path = dir.join(own::FILE).display().to_string();
    stage.click(&mut b, "Save");
    assert!(b.file_status.as_ref().unwrap().0, "{:?}", b.file_status);
    let file = std::fs::read(&b.path).unwrap();
    let (end, called) = (hash(&b), names(&b));
    let bodies = b.bodies_now();

    // From nothing again.
    stage.click(&mut b, "Start again");
    stage.arrive(&mut b);
    assert!(b.paused && b.bodies_now().is_empty());
    stage.click(&mut b, "Open");
    stage.arrive(&mut b);
    assert!(b.file_status.as_ref().unwrap().0, "{:?}", b.file_status);
    assert!(b.paused && !b.run.is_behind());
    assert_eq!((hash(&b), names(&b)), (end, called));
    assert_eq!(b.bodies_now(), bodies);
    assert_eq!(
        b.said.as_deref(),
        Some("The saved run ends here. Press Space to go on.")
    );
    let again = b.whole_file().unwrap();
    assert_eq!(again.is_empty(), file.is_empty());

    // Back to the first second, and on.
    b.asked = Some(Ask::Go(Goal::before(0)));
    stage.arrive(&mut b);
    assert!(b.bodies_now().is_empty());

    let mut planets = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut planets);
    planets.path = b.path.clone();
    planets.asked = Some(Ask::Open);
    stage.frames(&mut planets, 2);
    stage.arrive(&mut planets);
    assert!(planets.file_status.as_ref().unwrap().0);
    assert!(planets.is_own() && planets.bodies_now() == bodies);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// To the real planets and back. What was done takes a second click.
#[test]
fn there_is_a_way_to_the_planets_and_back() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    put(&mut stage, &mut b, 2, (520.0, 330.0));
    b.paused = true;
    stage.click(&mut b, "The real planets");
    assert!(b.is_own() && b.said.is_some());
    stage.click(&mut b, "The real planets");
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    assert_eq!((b.is_own(), b.which()), (false, Which::MadeUp(1000)));
    assert_eq!(b.lot.expect("there").things.len(), lot::LOT.len());
    assert_eq!(b.path, FILE);
    assert!(b.date().is_some());
    // Nothing was done here, so one click is enough.
    stage.click(&mut b, "Your own system");
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    assert!(b.is_own() && b.bodies_now().is_empty());
}

/// Whoever comes to the planets without any switch sees two ways to it, and either leads there.
#[test]
fn the_planets_have_a_way_to_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 20);
    let says = stage.texts(&mut b);
    let has = |text: &str| says.iter().any(|t| t == text);
    assert!(has("Your own system") && has("Build your own system") && has("Try this"));
    assert!(!has("The real planets") && !has("As far as Jupiter"));
    assert_eq!(b.lot.expect("there").things.len(), 4);
    let file = b.run.encode().unwrap();
    assert_eq!(file[8..12], [4, 0, 0, 0], "worlds break in it");
    stage.click(&mut b, "Build your own system");
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    assert!(b.is_own());
}

/// Out of the planets it takes a second click if something would be lost, and to another file
/// too. What is in a file is not lost.
#[test]
fn leaving_asks_once_something_would_be_lost() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("leaving-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    b.throw_for_me();
    b.paused = true;
    stage.frames(&mut b, 5);
    let bodies = b.bodies_now().len();
    stage.click(&mut b, "Back to the ring");
    assert!(!b.to_ring && b.said.as_deref() == Some(LEAVES));
    (b.escaped, b.said) = (None, None);
    b.asked = Some(Ask::Open);
    stage.frames(&mut b, 1);
    assert!(b.said.is_some() && b.bodies_now().len() == bodies);
    b.own.asked = None;
    b.path = dir.join(FILE).display().to_string();
    b.asked = Some(Ask::Save);
    stage.frames(&mut b, 2);
    assert!(b.file_status.as_ref().unwrap().0, "{:?}", b.file_status);
    stage.click(&mut b, "Back to the ring");
    assert!(b.to_ring);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The star is put away, and another one that is put in is the middle. In between there is
/// nothing at all.
#[test]
fn a_star_is_put_away_and_another_put_in() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    assert!(b.act(Deed::Mass {
        id: SUN,
        before: 1.0,
        after: GHOST,
        radius: 7e-7,
    }));
    stage.frames(&mut b, 10);
    let says = stage.texts(&mut b);
    let nothing = "There is nothing here now";
    assert!(says.iter().any(|t| t.starts_with(nothing)), "{says:?}");
    let from = thing(&b, 6);
    assert!(press(&mut stage, &mut b, from));
    carry(&mut stage, &mut b, from, (620.0, 380.0));
    std::thread::sleep(Duration::from_millis(150));
    stage.frames(&mut b, 1);
    release(&mut b);
    stage.frames(&mut b, 5);
    let all = b.system();
    assert_eq!((all.sun, all.list.len()), (b.star, 0), "{:?}", b.said);
    // And what comes now goes round that.
    let earth = put(&mut stage, &mut b, 2, (520.0, 330.0));
    let way = cosmos_reference::belt_run::moon(&earth).orbit(b.star);
    assert!(way.is_some_and(|w| w.1 < 0.03), "{way:?}");
}

/// Something to put in, going round nothing: `r` in au.
fn body(b: &BeltMode, look: Look, gm: f64, r: [f64; 2], v: [f64; 2]) -> Body {
    Body {
        id: b.run.next_id(),
        look,
        gm,
        radius: radius_of(look, gm),
        r: Vec3::new(r[0] / AU, r[1] / AU, 0.0),
        v: Vec3::new(v[0], v[1], 0.0),
    }
}

/// Put it in as the hand would let it go still.
fn add(b: &mut BeltMode, look: Look, gm: f64, r: [f64; 2]) -> u32 {
    let new = body(b, look, gm, r, [0.0; 2]);
    let c = cosmos_reference::own::centre(&b.system(), None, gm, new.r);
    let v = cosmos_reference::own::round(&c, gm, new.r);
    assert!(b.act(Deed::Add(Body { v, ..new })), "{:?}", b.said);
    new.id
}

fn put_the_star_away(b: &mut BeltMode) {
    let before = b.system().sun;
    assert!(b.act(Deed::Mass {
        id: SUN,
        before,
        after: GHOST,
        radius: 7e-7,
    }));
}

/// From nothing again, and another file: both take two if something would be lost by it, and
/// one if it is in a file.
#[test]
fn nothing_is_lost_by_one_press() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("own-sure-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    // With nothing there is nothing to lose.
    b.asked = Some(Ask::Again);
    stage.frames(&mut b, 1);
    assert_eq!(b.said, None);
    let earth = World::Earth;
    add(&mut b, earth.look(), earth.gm(), [1.0, 0.0]);
    stage.frames(&mut b, 5);
    b.path = dir.join(own::FILE).display().to_string();
    for ask in [Ask::Again, Ask::Open, Ask::Again] {
        // One after the other is not twice the same.
        b.asked = Some(ask);
        stage.frames(&mut b, 1);
        assert_eq!(b.bodies_now().len(), 1, "{ask:?}");
        assert!(b.said.as_ref().is_some_and(|s| s.contains("Save it first")));
        assert!(b.file_status.is_none());
    }
    // Too late is not twice either.
    b.own.asked = Some((Ask::Again, flick_time() - 2.0 * LEAVE));
    b.asked = Some(Ask::Again);
    stage.frames(&mut b, 1);
    assert_eq!(b.bodies_now().len(), 1);
    b.asked = Some(Ask::Again);
    stage.frames(&mut b, 1);
    stage.arrive(&mut b);
    assert!(b.bodies_now().is_empty());
    // What is in a file is not lost.
    add(&mut b, earth.look(), earth.gm(), [1.0, 0.0]);
    stage.frames(&mut b, 5);
    b.asked = Some(Ask::Save);
    stage.frames(&mut b, 2);
    let (ok, says) = b.file_status.clone().unwrap();
    assert!(ok && says.starts_with("saved 1 change to"), "{says}");
    b.asked = Some(Ask::Again);
    stage.frames(&mut b, 1);
    stage.arrive(&mut b);
    assert!(b.bodies_now().is_empty());
    b.asked = Some(Ask::Open);
    stage.frames(&mut b, 1);
    stage.ready(&mut b);
    stage.arrive(&mut b);
    assert_eq!(b.bodies_now().len(), 1);
    // And from there back to the planets, whose file has its own name.
    stage.click(&mut b, "The real planets");
    stage.ready(&mut b);
    assert_eq!((b.is_own(), b.path.as_str()), (false, FILE));
    // Among those one press is enough, as ever.
    b.throw_for_me();
    b.asked = Some(Ask::Again);
    stage.frames(&mut b, 1);
    assert!(b.run.record().events().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The star in the middle goes while another is there: all goes round that one, for the hand,
/// the card, the view and the list.
#[test]
fn the_star_that_is_left_is_the_middle() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    let star = add(&mut b, Look::STAR, 0.5, [4.0, 0.0]);
    b.paused = true;
    stage.frames(&mut b, 5);
    // Its size is what its card says.
    let gm = 0.5;
    let radius = 3.0 * radius_of(Look::STAR, gm);
    let (before, after) = (gm, gm);
    let large = Deed::Mass {
        id: star,
        before,
        after,
        radius,
    };
    assert!(b.act(large));
    stage.frames(&mut b, 2);
    let who = Who::Run(star);
    let shown = |b: &BeltMode| *b.things.iter().find(|t| t.who == who).unwrap();
    assert_eq!(shown(&b).radius, radius);
    let listed = |b: &BeltMode| {
        let all = worlds::rows(&b.things, b.flight.at(), false);
        let sun = worlds::To::World(Who::Sun);
        let own = b.rows().iter().any(|r| r.to == sun);
        (all.iter().any(|r| r.to == sun), own)
    };
    assert_eq!(listed(&b), (true, true));
    assert_eq!(b.how_many(), "2 things, room for 19 more");
    let (sun_at, eye) = (DVec3::ZERO, b.flight.eye());
    put_the_star_away(&mut b);
    assert_eq!(b.done_words()[0], Some("putting the star away"));
    b.paused = true;
    stage.frames(&mut b, 2);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 30);
    assert_eq!((b.flight.middle(), b.flight.at()), (who, who));
    let from = b.flight.eye() - shown(&b).r;
    assert!((from - (eye - sun_at)).length() < 1e-3, "{from} {eye}");
    assert_eq!(listed(&b), (true, false));
    assert_eq!(b.how_many(), "1 thing, room for 19 more");
    let says = stage.texts(&mut b);
    assert!(says.iter().any(|t| t == "As far as Earth"), "{says:?}");
    // What is let go now goes round that star, beside where the other one was too.
    let c = in_stage(&b, b.system().get(star).unwrap().r);
    let earth = put(&mut stage, &mut b, 2, (c.0 - 150.0, c.1 + 20.0));
    b.paused = true;
    stage.frames(&mut b, 2);
    let all = b.system();
    assert_eq!(cosmos_reference::coming::about(&all, &earth), star);
    let words = b.own_way_words(all.get(earth.id).unwrap(), &all);
    assert!(words.starts_with("Goes round Star 2 in "), "{words}");
    let words = b.own_way_words(all.get(star).unwrap(), &all);
    assert_eq!(words, "In the middle of everything");
    // Undo brings the first one back, and the view to it.
    undo(&mut stage, &mut b);
    undo(&mut stage, &mut b);
    stage.frames(&mut b, 2);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    assert_eq!((b.flight.middle(), b.flight.at()), (Who::Sun, Who::Sun));
}

/// Nothing shines: whatever star comes is the one in the middle, and that is said. It takes
/// nobody's place, and a copy that has waited for that waits no longer.
#[test]
fn an_empty_middle_takes_a_star() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    for k in 0..MOST_BODIES {
        let turn = k as f64;
        let far = 3.0 + 1.5 * turn;
        let r = [far * turn.cos(), far * turn.sin()];
        add(&mut b, World::Mars.look(), World::Mars.gm(), r);
    }
    b.paused = true;
    stage.frames(&mut b, 3);
    assert_eq!(b.how_many(), "21 things, no room for more");
    // The star is copied, and then put away.
    let copy = Body {
        id: SUN,
        gm: 1.0,
        radius: b.system().sun_radius,
        ..body(&b, Look::STAR, 1.0, [0.0; 2], [0.0; 2])
    };
    (b.kind, b.copied, b.star) = (Look::STAR, Some(copy), 1.0);
    b.waits = Some(Vec3::new(0.3, 0.3, 0.0));
    put_the_star_away(&mut b);
    b.paused = true;
    stage.frames(&mut b, 3);
    assert!(b.waits.is_some(), "it waits still");
    assert_eq!(b.how_many(), "20 things, room for a star");
    // A world finds no room, and a star does.
    let from = thing(&b, 2);
    press(&mut stage, &mut b, from);
    assert!(b.held.is_none());
    let from = thing(&b, 6);
    assert!(press(&mut stage, &mut b, from) && b.held.is_some());
    carry(&mut stage, &mut b, from, (620.0, 380.0));
    std::thread::sleep(Duration::from_millis(150));
    stage.frames(&mut b, 3);
    let says = stage.texts(&mut b);
    let middle = "It will be the star in the middle";
    assert!(says.iter().any(|t| t == middle), "{says:?}");
    assert!(!says.iter().any(|t| t.starts_with("Hits")), "{says:?}");
    b.let_go(false);
    // The copy that waits is thrown.
    let at = in_stage(&b, b.waits.unwrap());
    assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
    for k in 1..12 {
        b.pull(&b.view(SCREEN), (at.0 + 9.0 * k as f64, at.1), 1.0);
        std::thread::sleep(Duration::from_millis(8));
    }
    b.let_go(true);
    assert_eq!((b.system().sun, b.waits), (1.0, None), "{:?}", b.said);
    assert_eq!(b.bodies_now().len(), MOST_BODIES);
    assert_eq!(b.done_words()[0], Some("the new star"));
    let told = b.own_told();
    let last: Vec<_> = told.iter().map(|t| t.text.as_str()).collect();
    assert!(
        last.last().unwrap().ends_with("more") || last.last() == Some(&"A new star"),
        "{last:?}"
    );
}

/// What falls onto what is left of a star is told so, and its place is not in the list.
#[test]
fn what_falls_on_the_rest_of_a_star_is_told_so() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    put_the_star_away(&mut b);
    let earth = World::Earth;
    let new = body(&b, earth.look(), earth.gm(), [0.05, 0.0], [-2.0, 0.0]);
    assert!(b.act(Deed::Add(new)));
    b.speed = 0.02;
    let begun = Instant::now();
    while !b.bodies_now().is_empty() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 60, "{}", b.time_text());
    }
    stage.frames(&mut b, 2);
    let said = b.said.clone().unwrap_or_default();
    let right = "The Earth fell into what is left of the star at ";
    assert!(said.starts_with(right), "{said}");
}

/// Whoever pulls at the star in the middle is told why it stays, and whoever turns the view
/// beside it is not.
#[test]
fn the_first_star_says_why_it_stays() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    let at = in_stage(&b, Vec3::ZERO);
    for (from, says) in [((at.0 + 200.0, at.1), false), (at, true)] {
        b.down = Some(from);
        b.presses_the_middle(SCREEN, 1.0);
        b.pulls_the_middle((from.0 + 3.0, from.1), 1.0);
        assert_eq!(b.said, None);
        b.pulls_the_middle((from.0 + 30.0, from.1), 1.0);
        let said = b
            .said
            .as_ref()
            .is_some_and(|s| s.contains("stays in the middle"));
        assert_eq!(said, says);
    }
}

/// A world that only looks like Titan is thrown like any other.
#[test]
fn a_world_that_looks_like_a_moon_is_thrown_like_a_world() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    let gm = World::Mars.gm();
    let titan = cosmos_reference::satellites::look(5);
    let thrown = |b: &BeltMode, look| {
        let was = body(b, look, gm, [1.0, 0.0], [0.0, 1.0]);
        let mut h = Held::new(was, Vec3::new(1.0, 0.5, 0.0), (0.0, 0.0));
        (h.id, h.start) = (Some(100), was.r);
        for k in 0..6 {
            h.flick
                .add(flick_time() - 0.02 * (5 - k) as f64, [0.05 * k as f64, 0.0]);
        }
        b.thrown_now(&h).expect("it is thrown")
    };
    let ((moon, still), (mars, _)) = (thrown(&b, titan), thrown(&b, World::Mars.look()));
    assert!(
        !still && (moon - mars).norm() < 0.05 * mars.norm(),
        "{moon:?} {mars:?}"
    );
}

/// Two that break leave what they leave, and that is in the file.
#[test]
#[ignore = "a minute, and it needs the card for itself"]
fn a_broken_world_is_saved_and_opened() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("own-broken-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = Plan {
        breaks: true,
        ..own()
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    stage.frames(&mut b, 10);
    let id = put(&mut stage, &mut b, 2, (520.0, 330.0)).id;
    let far = 7.0 * World::Earth.radius();
    b.flight.fly_near(Who::Run(id), far, &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    let earth = *b.system().get(id).unwrap();
    let out = earth.r * (1.0 / earth.r.norm());
    let gm = World::Mars.gm();
    let radius = World::Mars.radius();
    let fast = (2.0 * (earth.gm + gm) / (earth.radius + radius)).sqrt();
    assert!(b.act(Deed::Add(Body {
        id: b.run.next_id(),
        look: World::Mars.look(),
        gm,
        radius,
        r: earth.r + out * (12.0 * earth.radius),
        v: earth.v - out * fast,
    })));
    let begun = Instant::now();
    let mut broke = false;
    while !broke || b.broken.shows() {
        broke |= b.broken.shows();
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 300, "{}", b.time_text());
    }
    stage.frames(&mut b, 30);
    b.path = dir.join(own::FILE).display().to_string();
    stage.click(&mut b, "Save");
    assert!(b.file_status.as_ref().unwrap().0, "{:?}", b.file_status);
    let (end, bodies, called) = (hash(&b), b.bodies_now(), names(&b));
    println!("{called:?}");
    b.asked = Some(Ask::Open);
    stage.frames(&mut b, 1);
    stage.ready(&mut b);
    stage.arrive(&mut b);
    assert_eq!((hash(&b), b.bodies_now(), names(&b)), (end, bodies, called));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Pictures of the first minute, for the eye: target/own-*.png.
#[test]
#[ignore = "pictures, for the eye"]
fn pictures_of_an_own_system() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &own());
    stage.ready(&mut b);
    stage.frames(&mut b, 60);
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target"));
    let shot = |stage: &mut Stage, b: &mut BeltMode, name: &str| {
        stage.frame(b, 0.016, vec![], Some(&dir.join(format!("own-{name}.png"))));
    };
    shot(&mut stage, &mut b, "1-start");
    let earth = put(&mut stage, &mut b, 2, (520.0, 330.0)).id;
    stage.frames(&mut b, 30);
    shot(&mut stage, &mut b, "2-earth");
    put(&mut stage, &mut b, 5, (900.0, 300.0));
    put(&mut stage, &mut b, 1, (700.0, 440.0));
    put(&mut stage, &mut b, 4, (380.0, 420.0));
    stage.frames(&mut b, 200);
    shot(&mut stage, &mut b, "3-four");
    let far = 12.0 * World::Earth.radius();
    b.flight.fly_near(Who::Run(earth), far, &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 30);
    let (x, y) = on_screen_of(&b, earth);
    put(&mut stage, &mut b, 0, (x + 260.0, y - 40.0));
    stage.frames(&mut b, 60);
    shot(&mut stage, &mut b, "4-moon");
    b.card = Some(world_card::Card::new(earth, egui::pos2(300.0, 200.0)));
    stage.frames(&mut b, 5);
    shot(&mut stage, &mut b, "5-card");
    let saturn = b
        .things
        .iter()
        .find(|t| t.name == "Saturn")
        .expect("it is there");
    let (who, far) = (saturn.who, 7.0 * saturn.radius);
    b.flight.fly_near(who, far, &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    stage.frames(&mut b, 60);
    b.card = None;
    shot(&mut stage, &mut b, "6-saturn");
}
