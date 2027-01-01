//! The planets with their maps, in the belt's own frames (ADR-056).

use super::*;
use crate::render::planet_draw::tests as easel;
use cosmos_reference::planets::UNIT_KM;

/// Stand `far` mean radii from the middle of `name`, over the latitude `up`, so
/// far round to the east of the Sun (all degrees), and look at it. `past`: away
/// from its middle, in radians.
fn stand(b: &mut BeltMode, name: &str, [round, up, far]: [f64; 3], past: [f64; 2]) -> Thing {
    b.things = b.everything();
    let t = *b.things.iter().find(|t| t.name == name).expect("a body");
    let axes = t.face.expect("a face").axes;
    let sun = (-t.r).normalize();
    let lon = axes[1].dot(sun).atan2(axes[0].dot(sun)) + round.to_radians();
    let (sp, cp) = up.to_radians().sin_cos();
    let way = (axes[0] * lon.cos() + axes[1] * lon.sin()) * cp + axes[2] * sp;
    b.flight.look_from(t.r + way * (far * t.radius), t.r, past);
    b.flight.flown = true;
    t
}

/// Frames until the sharp map of `t` is on the card.
fn sharpen(stage: &mut Stage, b: &mut BeltMode, t: &Thing) {
    let begun = Instant::now();
    let world = t.face.expect("a face").body();
    while !stage.renderer.planets().is_sharp(world) {
        stage.frames(b, 1);
        let trouble = crate::render::planet_draw::trouble(world);
        assert!(trouble.is_none(), "{trouble:?}");
        assert!(begun.elapsed().as_secs() < 60, "{} never came", t.name);
        std::thread::sleep(Duration::from_millis(5));
    }
    stage.frames(b, 40);
}

/// Pictures of `COSMOS_SHOTS` into the folder that `COSMOS_PICTURES` names: names
/// and three numbers each, as in [`stand`].
#[test]
#[ignore = "to look at"]
fn pictures_of_the_planets() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let shots = std::env::var("COSMOS_SHOTS").unwrap_or_else(|_| {
        [
            "Mercury", "Venus", "Earth", "Moon", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune",
        ]
        .map(|n| format!("{n},50,12,4.4"))
        .join(" ")
    });
    let date = std::env::var("COSMOS_DAY").map_or(DAY, |d| DAY + d.parse::<f64>().unwrap());
    let mut stage = Stage::new(ctx);
    let plan = Plan {
        date: Some(date),
        ..few(std::env::var("COSMOS_ASTEROIDS").map_or(1000, |n| n.parse().unwrap()))
    };
    let mut b = open(ctx, plan);
    (b.paused, b.show_hud) = (true, false);
    b.names.about = std::env::var_os("COSMOS_ABOUT").is_some();
    b.names.bare = std::env::var_os("COSMOS_BARE").is_some();
    for shot in shots.split_whitespace() {
        let parts: Vec<&str> = shot.split(',').collect();
        let n: Vec<f64> = parts[1..].iter().map(|x| x.parse().unwrap()).collect();
        let past = [n.get(3), n.get(4)].map(|x| x.copied().unwrap_or(0.0));
        let t = stand(&mut b, parts[0], [n[0], n[1], n[2]], past);
        sharpen(&mut stage, &mut b, &t);
        let path = folder.join(format!("{}.png", shot.replace(',', "_")));
        stage.frame(&mut b, 0.0, vec![], Some(&path));
        println!(
            "{shot}: {} MB of maps",
            stage.renderer.planets().bytes() >> 20
        );
    }
}

/// A planet that fills the picture has a line below it, a click on that says what is
/// real, and Venus takes its clouds off.
#[test]
fn a_click_says_what_is_real() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.paused = true;
    let link = |name: &str| format!("{name}: what is real here?");
    assert!(stage.find(&mut b, &link("Mars")).is_none(), "it is a dot");
    stand(&mut b, "Mars", [40.0, 10.0, 4.4], [0.0; 2]);
    let viking = "Bright and dark ground by the Viking orbiters, 1976 to 1980. Relief by Mars \
                  Global Surveyor's laser, to scale.";
    assert!(stage.find(&mut b, viking).is_none());
    stage.click(&mut b, &link("Mars"));
    assert!(b.names.about && stage.find(&mut b, viking).is_some());
    stage.click(&mut b, "Close");
    assert!(!b.names.about && stage.find(&mut b, viking).is_none());
    stand(&mut b, "Venus", [40.0, 10.0, 4.4], [0.0; 2]);
    stage.click(&mut b, "See the ground below, by radar");
    assert!(b.names.bare);
    let venus = b.everything().into_iter().find(|t| t.name == "Venus");
    assert!(venus.unwrap().face.unwrap().bare);
    stage.click(&mut b, "Put the clouds back");
    assert!(!b.names.bare);
}

/// A planet whose file is no good says so, and no other planet does.
#[test]
fn a_bad_file_is_told_of_at_its_own_planet() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("cosmos-bad-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("mars.map"), b"no map").unwrap();
    let mut stage = Stage::new(ctx);
    stage.renderer.planets_mut().look_in(Some(folder.clone()));
    let mut b = open(ctx, few(1000));
    (b.paused, b.names.about) = (true, true);
    let bad = "Only a small map here. mars.map: it is cut off";
    let missing = "Only a small map here. venus.map";
    for (name, says) in [
        ("Mars", [true, false]),
        ("Venus", [false, true]),
        ("Mars", [true, false]),
    ] {
        stand(&mut b, name, [40.0, 10.0, 4.4], [0.0; 2]);
        let begun = Instant::now();
        let mut said = vec![];
        while said.is_empty() && begun.elapsed().as_secs() < 20 {
            stage.frames(&mut b, 5);
            said = stage.texts(&mut b);
            said.retain(|t| t.starts_with("Only a small map"));
        }
        let is = [bad, missing].map(|t| said.iter().any(|s| s.starts_with(t)));
        assert_eq!(is, says, "{name}: {said:?}");
    }
    stage.renderer.planets_mut().look_in(None);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Pictures of a flight to Saturn, ten a second, into the folder that
/// `COSMOS_PICTURES` names.
#[test]
#[ignore = "to look at"]
fn pictures_of_a_flight_to_saturn() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(200_000));
    b.show_hud = false;
    stage.frames(&mut b, 5);
    let saturn = b.things.iter().find(|t| t.name == "Saturn").expect("there");
    let who = saturn.who;
    b.flight.fly(who, &b.things);
    let mut k = 0;
    while b.flight.flies() && k < 600 {
        let path = folder.join(format!("flight-{:03}.png", k / 6));
        let save = (k % 6 == 0).then_some(&path);
        stage.frame(&mut b, 1.0 / 60.0, vec![], save.map(|p| &**p));
        k += 1;
    }
    stage.frames(&mut b, 60);
    stage.frame(&mut b, 0.0, vec![], Some(&folder.join("flight-end.png")));
    println!("{:.1} seconds", k as f64 / 60.0);
}

/// Stand `high` km over the ring's side in the Sun, `out` km from Saturn's middle
/// and `round` degrees from the Sun, and look at a place `ahead` km farther along
/// the ring.
fn stand_low(b: &mut BeltMode, [out, round, high, ahead]: [f64; 4]) {
    b.things = b.everything();
    let t = *b.things.iter().find(|t| t.name == "Saturn").expect("there");
    let [_, _, north] = crate::render::ring_draw::axes(&t.face.expect("a face"));
    let sun = -t.r.normalize();
    let up = north * 1f64.copysign(north.dot(sun));
    let to = (sun - up * up.dot(sun)).normalize();
    let (s, c) = round.to_radians().sin_cos();
    let from = to * c + up.cross(to) * s;
    let along = up.cross(from);
    let km = 1.0 / UNIT_KM;
    let eye = t.r + (from * out + up * high) * km;
    let at = eye - up * (high * km) + (along * 0.8 - from * 0.6) * (ahead * km);
    b.flight.look_from(eye, at, [0.0; 2]);
    b.flight.flown = true;
}

/// Pictures from low over the ring, into the folder that `COSMOS_PICTURES` names:
/// from afar down to where our own grooves take over.
#[test]
#[ignore = "to look at"]
fn pictures_low_over_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    (b.paused, b.show_hud) = (true, false);
    for (k, at) in [
        [150_000.0, 40.0, 20_000.0, 40_000.0],
        [128_000.0, 60.0, 4_000.0, 9_000.0],
        [118_000.0, 40.0, 800.0, 2_000.0],
        [134_000.0, 50.0, 150.0, 400.0],
        [100_000.0, 50.0, 20.0, 50.0],
        [100_000.0, 50.0, 15.0, 1.0],
        [90_000.0, 100.0, -300.0, 900.0],
        [110_000.0, 50.0, 0.5, 60.0],
    ]
    .into_iter()
    .enumerate()
    {
        stand_low(&mut b, at);
        stage.frames(&mut b, 30);
        let path = folder.join(format!("low-{k}.png"));
        stage.frame(&mut b, 0.0, vec![], Some(&path));
    }
}

/// Texts on the screen in the last of a few frames.
fn sees(stage: &mut Stage, b: &mut BeltMode, text: &str) -> bool {
    stage.frames(b, 30);
    stage.find(b, text).is_some()
}

/// Saturn's words tell of the ring and of what is by eye, its moons have names once
/// they are apart from it, and nothing is written across the ring.
#[test]
fn saturn_says_what_is_real_and_shows_its_moons() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.paused = true;
    assert!(sees(&mut stage, &mut b, "Saturn"));
    b.waits = Some(edge());
    assert!(sees(&mut stage, &mut b, "Throw this star at the Sun"));
    assert!(!sees(&mut stage, &mut b, "Titan"), "in Saturn's dot");
    let saturn = stand(&mut b, "Saturn", [40.0, -20.0, 60.0], [0.0; 2]);
    for name in ["Saturn", "Titan", "Rhea"] {
        assert!(sees(&mut stage, &mut b, name), "{name}");
    }
    stand(&mut b, "Saturn", [40.0, -20.0, 4.9], [0.0; 2]);
    assert!(!sees(&mut stage, &mut b, "Throw this star at the Sun"));
    assert!(!sees(&mut stage, &mut b, "Saturn"), "across its ring");
    stage.click(&mut b, "Saturn: what is real here?");
    let words = b.names.about;
    assert!(words);
    stage.click(&mut b, "Close");

    // To a moon and back to Saturn.
    let titan = b.things.iter().find(|t| t.name == "Titan").unwrap().who;
    b.flight.fly(titan, &b.things);
    b.paused = false;
    while b.flight.flies() {
        stage.frame(&mut b, 1.0 / 60.0, vec![], None);
    }
    b.paused = true;
    assert_eq!(b.flight.at(), titan);
    assert!(sees(&mut stage, &mut b, "Titan: what is real here?"));
    assert!(b.flight.back(&b.things));
    assert_eq!(b.flight.at(), saturn.who);
}

/// The way through the ring's plane is told of, to either side and only for a while,
/// and so are grooves that nobody measured.
#[test]
fn the_ring_says_when_one_goes_through_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.paused = true;
    let sunny = "Through the plane of the ring, to its side in the Sun";
    let dark = "Through the plane of the ring, to its dark side";
    let grooves = "Cassini measured this ring kilometre by kilometre. The grooves finer than \
                   that are drawn by us.";
    let mut go = |b: &mut BeltMode, high: f64| {
        stand_low(b, [100_000.0, 40.0, high, 3_000.0]);
        stage.frame(b, 0.05, vec![], None);
        let all = [sunny, dark, grooves].map(|t| stage.find(b, t).is_some());
        (all, b.plane.mist)
    };
    // Just arrived: nothing was gone through.
    let (said, mist) = go(&mut b, 30_000.0);
    assert_eq!((said, mist), ([false; 3], 0.0));
    let (said, mist) = go(&mut b, -30_000.0);
    assert!(
        said == [false, true, false] && mist > 0.3,
        "{said:?}, {mist}"
    );
    let (said, _) = go(&mut b, 200.0);
    assert_eq!(said, [true, false, true]);
    let mut last = 1.0;
    for _ in 0..120 {
        let (_, mist) = go(&mut b, 200.0);
        assert!(mist <= last);
        last = mist;
    }
    let (said, mist) = go(&mut b, 200.0);
    assert!(
        said == [false, false, true] && mist < 1e-3,
        "{said:?}, {mist}"
    );
    // In the ice itself one sees little.
    let (_, mist) = go(&mut b, 0.5);
    assert!(mist > 0.6, "{mist}");
}

/// The wheel comes down on the ring under the pointer as on a ground: nearer with
/// each click, never through it, and straight back up.
#[test]
fn the_wheel_comes_down_on_the_ring() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut b = open(ctx, few(1000));
    b.paused = true;
    play(ctx, &mut b, 1, 0.016);
    let saturn = b.things.iter().find(|t| t.name == "Saturn").unwrap().who;
    b.flight.fly(saturn, &b.things);
    b.paused = false;
    while b.flight.flies() {
        play(ctx, &mut b, 1, 1.0 / 60.0);
    }
    b.paused = true;
    play(ctx, &mut b, 30, 0.016);
    let over = |b: &BeltMode| {
        let t = b.things.iter().find(|t| t.who == saturn).unwrap();
        crate::render::ring_draw::over(t, b.flight.eye()).unwrap()
    };
    let begin = over(&b);
    // The right part of the ring, in the picture where the flight ends.
    let view = b.view(SIZE);
    let t = *b.things.iter().find(|t| t.who == saturn).unwrap();
    let px = (0..SIZE.0)
        .rev()
        .map(|x| (x as f64, 0.33 * SIZE.1 as f64))
        .find(|px| {
            let at = crate::render::ring_draw::under(&b.flight.ring, &t, view.eye, view.ray(*px));
            at.is_some_and(|p| (100_000.0..115_000.0).contains(&(p.length() * UNIT_KM)))
        })
        .expect("the B ring");
    let mut last = begin.1;
    for k in 0..140 {
        b.flight.zoom(1.0, None, px, SIZE, &b.things);
        play(ctx, &mut b, 30, 0.016);
        let (out, high) = over(&b);
        assert!(high * begin.1 > 0.0, "{k}: through it, at {high}");
        assert!(high.abs() <= last.abs() + 1e-6, "{k}: {high} after {last}");
        assert!((75_000.0..400_000.0).contains(&out), "{k}: {out}");
        last = high;
    }
    println!("from {:.0} km to {:.1} km over the ring", begin.1, last);
    assert!((1.0..40.0).contains(&last.abs()), "{last} km over it");
    for _ in 0..140 {
        b.flight.zoom(-1.0, None, px, SIZE, &b.things);
        play(ctx, &mut b, 6, 0.016);
        let (_, high) = over(&b);
        assert!(
            high.abs() > last.abs() && high * begin.1 > 0.0,
            "{high} {last}"
        );
        last = high;
        if high.abs() > 300_000.0 {
            break;
        }
    }
    assert!(last.abs() > 100_000.0, "only {last} km up");
}

/// A ring that somebody has changed is changed for everybody: where a hole was torn
/// into the B ring the picture is empty, the wheel finds nothing to come down on, no
/// ice is flown through and a name behind it shows. Where ice was put into a gap it is
/// the other way round. The words tell of it, and then the old ring comes back.
#[test]
fn a_torn_ring_is_torn_for_everybody() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = open(ctx, few(1000));
    b.paused = true;
    const HOLE: f64 = 100_000.0;
    // Outside of the A ring, where today there is nothing.
    const HEAP: f64 = 138_300.0;
    // Only on one side of Saturn: the map has angles.
    let (wide, round) = (2_048u32, 64u32);
    let torn = |turns: f64| Ice {
        wide,
        round,
        to: crate::render::ring_map::TO,
        tau: (0..wide * round)
            .map(|k| {
                let r = Ice::middle((k % wide) as usize, wide);
                let turn = (k / wide) as f64 + 0.5 - turns * round as f64;
                let off = (turn / round as f64 + 0.5).rem_euclid(1.0) - 0.5;
                let near = |at: f64| (r - at).abs() < 1_500.0 && off.abs() < 0.1;
                let ice = (92_000.0..136_000.0).contains(&r) && !near(HOLE) || near(HEAP);
                if ice { 2.0 } else { 0.0 }
            })
            .collect(),
    };
    // What each of them says of the place `out` km from Saturn, 40 degrees from the
    // Sun: how much the picture hides, whether the wheel comes down there, how much
    // mist there is in the ice, whether one can see through, and whether the words
    // tell of grooves.
    let mut easel = easel::Easel::new(ctx);
    let mut ask = |stage: &mut Stage, b: &mut BeltMode, out: f64| {
        stand_low(b, [out, 40.0, 3_000.0, 1.0]);
        stage.frames(b, 2);
        let t = *b.things.iter().find(|t| t.name == "Saturn").unwrap();
        let (eye, km) = (b.flight.eye(), 1.0 / UNIT_KM);
        let [_, _, north] = crate::render::ring_draw::axes(&t.face.unwrap());
        let up = north * (eye - t.r).dot(north).signum();
        let wheel = crate::render::ring_draw::under(&b.flight.ring, &t, eye, -up).is_some();
        let below = eye - up * (6_000.0 * km);
        let open = crate::render::ring_draw::comes_through(&b.flight.ring, &t, eye, below);
        let view = b.flight.view(easel::SIZE);
        let band = crate::render::ring_draw::band(&b.flight.ring, &view, &t, -t.r, 0.0, &[], false);
        easel.now = b.flight.ring.clone();
        let picture = easel.only_ring(&view, band.as_ref());
        let middle = (easel::SIZE.1 / 2 * easel::SIZE.0 + easel::SIZE.0 / 2) as usize;
        let hides = picture[middle][3] as f64;
        // A click of the wheel goes an eighth of the way down to the ice, or on through
        // empty space by a part of Saturn's radius.
        let px = (SCREEN.0 as f64 / 2.0, SCREEN.1 as f64 / 2.0);
        b.flight.zoom(1.0, Some(t.who), px, SCREEN, &b.things);
        stage.frames(b, 90);
        let (_, high) = crate::render::ring_draw::over(&t, b.flight.eye()).unwrap();
        assert_eq!(high.abs() > 2_600.0, wheel, "{high} km over it");
        // Low over it, and in it.
        stand_low(b, [out, 40.0, 200.0, 3_000.0]);
        stage.frames(b, 2);
        let grooves = stage.texts(b).into_iter().find(|t| t.contains("grooves"));
        b.plane = Default::default();
        stand_low(b, [out, 40.0, 0.5, 60.0]);
        stage.frame(b, 0.05, vec![], None);
        (hides, wheel, b.plane.mist, open, grooves)
    };
    let full = |a: &(f64, bool, f64, f64, Option<String>)| {
        a.0 > 0.7 && a.1 && a.2 > 0.5 && a.3 < 0.25 && a.4.is_some()
    };
    let empty = |a: &(f64, bool, f64, f64, Option<String>)| {
        a.0 < 0.05 && !a.1 && a.2 < 0.05 && a.3 > 0.9 && a.4.is_none()
    };
    let measured = "Cassini measured this ring kilometre by kilometre";
    let (hole, heap) = (ask(&mut stage, &mut b, HOLE), ask(&mut stage, &mut b, HEAP));
    assert!(full(&hole) && empty(&heap), "today: {hole:?}, {heap:?}");
    assert!(hole.4.unwrap().starts_with(measured));

    // Which way that place is along the ring's own axes.
    stand_low(&mut b, [HOLE, 40.0, 3_000.0, 1.0]);
    let t = *b.things.iter().find(|t| t.name == "Saturn").unwrap();
    let at = crate::render::ring_draw::stands(&t, b.flight.eye()).unwrap();
    let here = at.y.atan2(at.x) / std::f64::consts::TAU;
    for (turns, there) in [(here, true), (here + 0.5, false)] {
        b.fill_ring(Some(torn(turns)));
        let (hole, heap) = (ask(&mut stage, &mut b, HOLE), ask(&mut stage, &mut b, HEAP));
        println!("torn here: {there}. {hole:?}, {heap:?}");
        assert!(if there { empty(&hole) } else { full(&hole) }, "{hole:?}");
        assert!(if there { full(&heap) } else { empty(&heap) }, "{heap:?}");
        let words = hole.4.or(heap.4).unwrap();
        assert!(words.starts_with("This is the ring as you left it, in steps of 48 km."));
    }
    // The panel no longer calls it measured.
    stand(&mut b, "Saturn", [40.0, -20.0, 4.9], [0.0; 2]);
    b.names.about = true;
    stage.frames(&mut b, 2);
    let tells = |stage: &mut Stage, b: &mut BeltMode, of: &str| {
        stage.texts(b).iter().any(|t| t.contains(of))
    };
    assert!(tells(&mut stage, &mut b, "The ring is as you left it."));
    assert!(!tells(&mut stage, &mut b, "by Cassini in 2008"));

    // Today's ring again.
    b.fill_ring(None);
    stage.frames(&mut b, 2);
    assert!(tells(&mut stage, &mut b, "by Cassini in 2008"));
    b.names.about = false;
    let (hole, heap) = (ask(&mut stage, &mut b, HOLE), ask(&mut stage, &mut b, HEAP));
    assert!(full(&hole) && empty(&heap), "again: {hole:?}, {heap:?}");
    assert!(hole.4.unwrap().starts_with(measured));
}

/// From wherever one sets out and whatever the season, a flight to Saturn goes
/// through nothing and ends over the ring's side in the Sun, with all of the ring
/// in a window of the usual shape.
#[test]
fn flights_to_saturn_end_where_the_ring_is_best() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    for (k, from) in ["Sun", "Jupiter", "Earth", "Neptune", "Titan", "Sun"]
        .iter()
        .enumerate()
    {
        let plan = Plan {
            date: Some(DAY + 1_900.0 * k as f64),
            ..few(1000)
        };
        let mut b = open(ctx, plan);
        play(ctx, &mut b, 1, 0.016);
        let who = |b: &BeltMode, name: &str| b.things.iter().find(|t| t.name == name).unwrap().who;
        for to in [from, "Saturn"] {
            let to = who(&b, to);
            b.flight.fly(to, &b.things);
            while b.flight.flies() {
                play(ctx, &mut b, 1, 1.0 / 60.0);
                for t in b.things.iter() {
                    let far = (b.flight.eye() - t.r).length() / t.radius;
                    assert!(far > 1.04, "{far} radii from {}", t.name);
                }
            }
        }
        let t = *b.things.iter().find(|t| t.name == "Saturn").unwrap();
        let (_, high) = crate::render::ring_draw::over(&t, b.flight.eye()).unwrap();
        assert!(
            crate::render::ring_draw::sunny(&t, high),
            "{k}: the dark side"
        );
        let view = b.view(SIZE);
        let axes = crate::render::ring_draw::axes(&t.face.unwrap());
        let (mut least, mut most) = (f64::INFINITY, -f64::INFINITY);
        for n in 0..90 {
            let (s, c) = (n as f64 * 4f64.to_radians()).sin_cos();
            let r = t.r + (axes[0] * c + axes[1] * s) * (136_775.0 / UNIT_KM);
            let at = view.place(r).expect("ahead");
            (least, most) = (least.min(at[0]), most.max(at[0]));
            // In some seasons its edge is a little outside: by 15 of 900 at most, worked out
            // for the whole of Saturn's year.
            let high = SIZE.1 as f64;
            assert!((-0.02 * high..1.02 * high).contains(&at[1]), "{k}: {at:?}");
        }
        let wide = (most - least) / SIZE.0 as f64;
        println!("{from}: the ring takes {:.0}% of the width", 100.0 * wide);
        assert!(
            least > 0.0 && most < SIZE.0 as f64 && wide > 0.7,
            "{k}: {least} {most}"
        );
    }
}

/// Who leaves the belt gets all of the card's memory back: the planets' maps go too,
/// also one that was still on its way. The next flight has them again.
#[test]
fn leaving_the_belt_gives_the_maps_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    // Bytes of all textures on the card.
    let room = || {
        let done = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        ctx.device.get_internal_counters().hal.texture_memory.read()
    };
    // The first frame makes what every picture needs.
    let mut b = open(ctx, few(1000));
    stage.frames(&mut b, 1);
    b.leave(ctx, &mut stage.renderer);
    std::thread::sleep(Duration::from_millis(400));
    let mut before = room();
    for (visit, late) in [false, true, false].into_iter().enumerate() {
        let mut b = open(ctx, few(1000));
        b.paused = true;
        let mars = stand(&mut b, "Mars", [40.0, 10.0, 4.4], [0.0; 2]);
        stage.frames(&mut b, 3);
        if !late && crate::render::planet_draw::has_folder() {
            sharpen(&mut stage, &mut b, &mars);
            assert!(stage.renderer.planets().bytes() > 50 << 20);
        }
        let with = room();
        println!(
            "late: {late}: {} kB before, {} kB with maps",
            before >> 10,
            with >> 10
        );
        assert!(with > before, "nothing was there to give back");
        b.leave(ctx, &mut stage.renderer);
        let planets = stage.renderer.planets();
        assert_eq!((planets.bytes(), planets.is_sharp(World::Mars)), (0, false));
        // A thread that was at it lets go of its room when nobody listens, on a busy PC
        // seconds later. What is kept for good is still there after that.
        let left = Instant::now();
        // Built-in AMD graphics keep 448 kB from the first visit on, once and for good.
        let few = if visit == 0 { 1 << 20 } else { 0 };
        while room() > before + few && left.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let now = room();
        assert!(now <= before + few, "late: {late}: {now} and {before}");
        before = before.max(now);
    }
}
