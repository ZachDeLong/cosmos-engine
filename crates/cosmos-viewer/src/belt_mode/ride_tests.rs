//! With a world to its end: how long that takes, and how time runs on the way.

use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn begin(ctx: &'static GpuContext) -> (Stage, BeltMode) {
    let mut stage = Stage::new(ctx);
    // Worlds that join: one that breaks has a pace and words of its own before they touch.
    let plan = Plan {
        breaks: false,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    (stage, b)
}

fn moved(b: &mut BeltMode, world: World, change: impl Fn(&mut Body)) {
    let mut to = *b.system().get(world.id()).expect("it is there");
    change(&mut to);
    let (id, r, v) = (to.id, to.r, to.v);
    assert!(b.act(Deed::Move { id, r, v }), "{:?}", b.said);
}

fn fly(stage: &mut Stage, b: &mut BeltMode, id: u32) {
    b.flight.fly(Who::Run(id), &b.things);
    let mut frames = 0;
    while b.flight.flies() {
        stage.frame(b, FRAME, vec![], None);
        frames += 1;
        assert!(frames < 2000, "it never arrives");
    }
}

/// How far the body is from `other` (the Sun: none), in what they are apart when they touch.
fn apart(b: &BeltMode, id: u32, other: Option<u32>) -> Option<f64> {
    let all = b.system();
    let me = all.get(id)?;
    Some(match other {
        Some(o) => {
            let o = all.get(o)?;
            (me.r - o.r).norm() / (me.radius + o.radius)
        }
        None => me.r.norm() / (me.radius + all.sun_radius),
    })
}

/// From where one is with the body until it touches: seconds of all of that and of the last
/// ten radii. Time makes no jump, and the words say why it is so fast.
fn ride(stage: &mut Stage, b: &mut BeltMode, id: u32, other: Option<u32>) -> [f64; 2] {
    // The way is worked out beside the window, in seconds of the clock on the wall.
    let begun = Instant::now();
    while !b.is_riding() {
        stage.frame(b, 0.0, vec![], None);
        assert!(begun.elapsed().as_secs() < 30, "no way: {}", b.time_text());
        std::thread::sleep(Duration::from_millis(2));
    }
    let what = b.called(other.unwrap_or(cosmos_core::belt_run::SUN));
    let calm = b.speed;
    let (mut frames, mut near, mut last, mut most) = (0, 0, b.flight.pace(), 0.0f64);
    while let Some(far) = apart(b, id, other) {
        assert!(b.is_riding(), "it ends at {far} radii");
        let says = b.time_text();
        assert!(says.ends_with(&format!(", until it hits {what}")), "{says}");
        stage.frame(b, FRAME, vec![], None);
        (frames, near) = (frames + 1, near + usize::from(far < 10.0));
        let now = b.flight.pace();
        assert!((now / last).ln().abs() < 0.07, "a jump: {last} to {now}");
        (last, most) = (now, most.max(now));
        assert!(frames < 4000, "it never hits: {far} radii");
    }
    assert!(last < most / 3.0, "slower at the end: {most} to {last}");
    assert!(b.speed <= calm, "{} was {calm}", b.speed);
    // And then it is calm.
    for _ in 0..600 {
        stage.frame(b, FRAME, vec![], None);
        let now = b.pace();
        assert!((now / last).ln() < 0.07 && now <= calm.max(last), "{now}");
        assert!(!b.is_riding() && !b.time_text().contains("until"));
        last = now;
    }
    let both = [frames, near].map(|n| n as f64 * FRAME);
    println!(
        "all {:.1} s, the last ten radii {:.1} s, at most {:.2} days a second, then {:.1} minutes",
        both[0],
        both[1],
        most * 365.25,
        last * 365.25 * 1440.0
    );
    both
}

/// The Earth, let go at rest: 64 days, seen from beside it in half a minute.
#[test]
fn with_the_earth_into_the_sun() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let (mut stage, mut b) = begin(ctx);
    let id = World::Earth.id();
    moved(&mut b, World::Earth, |e| e.v = e.v * 1e-3);
    fly(&mut stage, &mut b, id);
    let [all, near] = ride(&mut stage, &mut b, id, None);
    assert!((25.0..40.0).contains(&all), "{all}");
    assert!((8.0..12.0).contains(&near), "{near}");
    b.leave(ctx, &mut stage.renderer);
}

/// Our Moon onto the Earth, and one that is thrown while one stands beside it.
#[test]
fn with_the_moon_onto_the_earth() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let (mut stage, mut b) = begin(ctx);
    let (moon, earth) = (World::Moon.id(), World::Earth.id());
    fly(&mut stage, &mut b, moon);
    let along = b.system().get(earth).expect("it is there").v;
    moved(&mut b, World::Moon, |m| m.v = along);
    let [all, near] = ride(&mut stage, &mut b, moon, Some(earth));
    assert!((18.0..40.0).contains(&all), "{all}");
    assert!((8.0..12.0).contains(&near), "{near}");
    b.leave(ctx, &mut stage.renderer);
}

/// A Moon that is thrown at the Earth from near by, while one looks at that, is seen to come
/// down: at the pace from before it would be there at once.
#[test]
fn a_throw_from_near_is_seen() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let (mut stage, mut b) = begin(ctx);
    let id = World::Earth.id();
    fly(&mut stage, &mut b, id);
    // At the beginning of a step, where a deed is done.
    b.left = 0.0;
    let e = *b.system().get(id).expect("it is there");
    let way = Vec3::new(0.6, -0.8, 0.0);
    // 24 km a second.
    let fast = 24.0 * 86_400.0 * cosmos_reference::planets::unit_days()
        / cosmos_reference::planets::UNIT_KM;
    let gm = World::Moon.gm();
    let moon = Body {
        id: FIRST_NEW,
        look: World::Moon.look(),
        gm,
        radius: radius_of(World::Moon.look(), gm),
        r: e.r + way * (3.0 * e.radius),
        v: e.v - way * fast,
    };
    let bodies = b.system().list.len();
    assert!(b.act(Deed::Add(moon)), "{:?}", b.said);
    let (mut frames, mut said) = (0, false);
    loop {
        stage.frame(&mut b, FRAME, vec![], None);
        // As long as a picture takes on the wall too.
        std::thread::sleep(Duration::from_millis(10));
        if b.system().list.len() == bodies {
            break;
        }
        frames += 1;
        said |= b.time_text().contains("until it hits");
        assert!(frames < 1000, "it never hits");
    }
    println!("{:.1} s", frames as f64 * FRAME);
    assert!(said && frames > 90, "{said} {frames}");
    b.leave(ctx, &mut stage.renderer);
}

/// A star at Jupiter, from beside the star.
#[test]
fn with_a_star_at_jupiter() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let (mut stage, mut b) = begin(ctx);
    let id = World::Jupiter.id();
    let j = *b.system().get(id).expect("it is there");
    let far = Vec3::new(0.08, -0.06, 0.01);
    let star = Body {
        id: FIRST_NEW,
        look: Look::STAR,
        gm: 0.2,
        radius: radius_of(Look::STAR, 0.2),
        r: j.r + far,
        v: j.v - far * 5.0,
    };
    assert!(b.act(Deed::Add(star)), "{:?}", b.said);
    b.paused = true;
    stage.frames(&mut b, 1);
    let new = |x: &&Body| x.look == Look::STAR;
    let star = b.system().list.iter().find(new).expect("it is there").id;
    fly(&mut stage, &mut b, star);
    b.paused = false;
    let [all, near] = ride(&mut stage, &mut b, star, Some(id));
    assert!((15.0..40.0).contains(&all), "{all}");
    assert!((6.0..12.0).contains(&near), "{near}");
    b.leave(ctx, &mut stage.renderer);
}

/// The Earth is pushed with the hand: against its way by `much` of its speed, and let go when
/// the words say what comes of it. Whether that is the Sun.
fn push(stage: &mut Stage, b: &mut BeltMode, much: f64) -> bool {
    let id = World::Earth.id();
    let earth = *b.system().get(id).expect("it is there");
    let at = b
        .view(SCREEN)
        .place(d(earth.r))
        .expect("it is in the picture");
    b.pushes = Some(id);
    assert!(b.take(&b.view(SCREEN), (at[0], at[1]), 24.0, 1.0));
    b.pull(&b.view(SCREEN), (at[0] + 60.0, at[1]), 1.0);
    let h = b.held.as_mut().expect("in the hand");
    let per = h.arrow.expect("a push").1;
    h.arrow = Some((h.at - earth.v * (much / per), per));
    let begun = Instant::now();
    let hits = loop {
        stage.frame(b, FRAME, vec![], None);
        match b.told.as_ref().map(|a| a.end) {
            Some(cosmos_reference::coming::End::Hits { what, .. }) => break what == SUN,
            Some(cosmos_reference::coming::End::Round { .. }) => break false,
            _ => assert!(begun.elapsed().as_secs() < 30, "nothing is said"),
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    b.let_go(true);
    hits
}

/// The Earth is pushed into the Sun among all planets. There is time to click on it, and time
/// waits while one flies there, so all of the last way is still to come. Without a hit time
/// goes on during both.
#[test]
fn there_is_time_to_go_with_what_was_pushed() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let id = World::Earth.id();
    for hits in [true, false] {
        let (mut stage, mut b) = begin(ctx);
        let much = if hits { 1.0 } else { 0.2 };
        assert_eq!(push(&mut stage, &mut b, much), hits);
        assert_eq!(b.at_sun.dropped, hits.then_some(id));
        // Somebody needs so long to find it.
        for _ in 0..300 {
            stage.frame(&mut b, FRAME, vec![], None);
        }
        assert!(b.system().get(id).is_some(), "it is gone already");
        let slowed = b.pace() < 0.9 * b.speed;
        assert_eq!(slowed, hits, "{} of {}", b.pace(), b.speed);
        let far = apart(&b, id, None);
        b.flight.fly(Who::Run(id), &b.things);
        stage.frames(&mut b, 3);
        let was = b.date();
        assert_eq!(b.waits_to_arrive(), hits);
        while b.flight.flies() {
            stage.frame(&mut b, FRAME, vec![], None);
        }
        println!("{far:?} radii, {} and then {:?}", b.time_text(), b.date());
        if hits {
            let [all, near] = ride(&mut stage, &mut b, id, None);
            assert!((12.0..40.0).contains(&all), "{all}");
            assert!((8.0..12.0).contains(&near), "{near}");
        } else {
            assert!(b.date() > was, "it waits for nothing");
            assert!(!b.is_riding());
        }
        b.leave(ctx, &mut stage.renderer);
    }
}

/// Slower and Faster win over the brake in the overview, from the pace that it has, and Undo
/// ends it.
#[test]
fn the_player_wins_over_the_brake() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    for faster in [false, true] {
        let (mut stage, mut b) = begin(ctx);
        assert!(push(&mut stage, &mut b, 1.0));
        for _ in 0..120 {
            stage.frame(&mut b, FRAME, vec![], None);
        }
        let brakes = b.pace();
        assert!(brakes < 0.9 * b.speed && b.at_sun.dropped.is_some());
        b.change_pace(faster);
        let set = b.speed;
        assert_eq!(set > brakes, faster, "{set} after {brakes}");
        stage.frames(&mut b, 2);
        assert!(b.at_sun.dropped.is_none() && b.speed == set);
        b.leave(ctx, &mut stage.renderer);
    }
    let (mut stage, mut b) = begin(ctx);
    assert!(push(&mut stage, &mut b, 1.0));
    stage.frames(&mut b, 30);
    b.undo(ctx, false);
    stage.frames(&mut b, 5);
    assert!(b.at_sun.dropped.is_none() && b.at_sun.falls.is_none());
    b.leave(ctx, &mut stage.renderer);
}

/// Beside a world that hits nothing time stays as calm as ever, also after a deed.
#[test]
fn without_a_hit_time_stays_calm() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let (mut stage, mut b) = begin(ctx);
    moved(&mut b, World::Mars, |m| m.v = m.v * 1.05);
    for world in [World::Earth, World::Mars, World::Jupiter] {
        fly(&mut stage, &mut b, world.id());
        stage.frames(&mut b, 5);
        let calm = b.pace();
        let begun = Instant::now();
        while begun.elapsed().as_secs() < 3 {
            stage.frame(&mut b, FRAME, vec![], None);
            assert!(!b.is_riding() && b.pace() <= calm * 1.001, "{}", b.pace());
        }
        assert!(!b.time_text().contains("until"), "{}", b.time_text());
    }
    b.leave(ctx, &mut stage.renderer);
}

/// Faster, Slower and Pause win over the ride, from the speed that it has, and it does not
/// come back by itself.
#[test]
fn the_player_wins_over_the_ride() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    for faster in [false, true] {
        let (mut stage, mut b) = begin(ctx);
        let id = World::Earth.id();
        moved(&mut b, World::Earth, |e| e.v = e.v * 1e-3);
        fly(&mut stage, &mut b, id);
        let begun = Instant::now();
        while !b.is_riding() {
            stage.frame(&mut b, 0.0, vec![], None);
            assert!(begun.elapsed().as_secs() < 30, "no way");
        }
        for _ in 0..180 {
            stage.frame(&mut b, FRAME, vec![], None);
        }
        b.toggle_pause();
        let was = b.left;
        stage.frames(&mut b, 20);
        assert_eq!(b.left, was, "it goes on in a pause");
        b.toggle_pause();
        let rode = b.flight.pace();
        b.change_pace(faster);
        let set = b.speed;
        assert_eq!(set > rode, faster, "{set} after {rode}");
        assert!((0.1..10.0).contains(&(set / rode)), "{set} after {rode}");
        for _ in 0..240 {
            stage.frame(&mut b, FRAME, vec![], None);
            assert!(!b.is_riding() && b.speed == set);
        }
        assert!((b.pace() / set - 1.0).abs() < 1e-3, "{} {set}", b.pace());
        b.leave(ctx, &mut stage.renderer);
    }
}
