//! From world to world as a player goes: with the pointer, in whole frames.

use super::*;

/// As a player who knows nothing: Zach's walk of 25 December 2026.
const WALK: [&str; 7] = [
    "Saturn", "Mimas", "Titan", "Jupiter", "Io", "Pallas", "Pluto",
];

/// The line of the list that says `name`. Beside a body the same name may stand too.
fn line(stage: &mut Stage, b: &mut BeltMode, name: &str) -> egui::Pos2 {
    let all = stage.words(b);
    let right = SCREEN.0 as f32 - 170.0;
    let found = all.iter().find(|t| t.0 == name && t.1.x > right);
    found.unwrap_or_else(|| panic!("no line for {name}")).1
}

fn press(stage: &mut Stage, b: &mut BeltMode, at: egui::Pos2) {
    stage.frame(b, 0.016, vec![egui::Event::PointerMoved(at)], None);
    for pressed in [true, false] {
        let click = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        stage.frame(b, 0.016, vec![click], None);
    }
}

fn arrive(stage: &mut Stage, b: &mut BeltMode) -> f64 {
    let mut n = 0;
    while b.flight.flies() {
        stage.frames(b, 1);
        n += 1;
        assert!(n < 1000, "it never arrives");
    }
    n as f64 * 0.016
}

fn named(b: &BeltMode, name: &str) -> Thing {
    let found = b.things.iter().find(|t| t.name == name);
    *found.unwrap_or_else(|| panic!("no {name}"))
}

/// With the known asteroids if their file is there: made-up ones have no names.
pub(super) fn at_the_start(ctx: &'static GpuContext) -> Option<(Stage, BeltMode)> {
    let known = real::installed().ok()?;
    let mut stage = Stage::new(ctx);
    let plan = Plan {
        asteroids: None,
        known: Some(Ok(known)),
        ..few(0)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    worlds::fold(&stage.egui, false);
    stage.frames(&mut b, 30);
    Some((stage, b))
}

/// One click for each world, no way back between them, and time never gets faster on the way.
#[test]
fn the_walk_takes_one_click_for_each_world() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let Some((mut stage, mut b)) = at_the_start(ctx) else {
        eprintln!("SKIP: no file of known asteroids");
        return;
    };
    assert_eq!(b.speed, MONTH);
    // All of it is there, also after it was folded away.
    worlds::fold(&stage.egui, true);
    stage.frames(&mut b, 3);
    let folded = b.names.list.unwrap().height();
    worlds::fold(&stage.egui, false);
    stage.frames(&mut b, 3);
    let open = b.names.list.unwrap().height();
    assert!(folded < 40.0 && open > 250.0, "{folded}, {open}");
    let (mut speed, mut sum) = (b.speed, 0.0);
    for name in WALK {
        let at = line(&mut stage, &mut b, name);
        press(&mut stage, &mut b, at);
        assert!(b.flight.flies(), "{name}");
        let took = arrive(&mut stage, &mut b);
        sum += took;
        assert_eq!(b.flight.at(), named(&b, name).who);
        stage.frames(&mut b, 30);
        println!("{name:<8} {took:.1} s, {}", b.time_text());
        assert!(b.speed <= speed && b.pace() <= speed, "{name}: {}", b.speed);
        speed = b.speed;
    }
    println!("{} clicks, {sum:.1} s of flights", WALK.len());

    // The button at the top says where it leads, and leads there.
    let at = line(&mut stage, &mut b, "Saturn");
    press(&mut stage, &mut b, at);
    arrive(&mut stage, &mut b);
    b.next_world(true);
    arrive(&mut stage, &mut b);
    assert_eq!(b.flight.at(), named(&b, "Mimas").who);
    stage.click(&mut b, "Back to Saturn");
    arrive(&mut stage, &mut b);
    assert_eq!(b.flight.at(), named(&b, "Saturn").who);
    stage.click(&mut b, "Back to all planets");
    arrive(&mut stage, &mut b);
    assert!(b.flight.leads_back(&b.things).is_none());
    let texts = stage.texts(&mut b);
    assert!(
        !texts.iter().any(|t| t.starts_with("Back to all")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Back to the ring"));

    // Nothing was thrown, and a world in the hand is not left for a click in the list.
    assert!(b.run.record().events().is_empty());
    b.show_hud = false;
    stage.frames(&mut b, 2);
    let texts = stage.texts(&mut b);
    assert!(!texts.iter().any(|t| t == "Worlds"), "{texts:?}");
}

/// Two clicks where the eye saw a moon a while ago lead to that moon, also while time is as
/// fast as it was before.
#[test]
fn moons_are_met_by_a_hand_that_is_late() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    b.show_hud = false;
    let (mut met, mut tried) = (0, 0);
    for (home, moon, out) in [
        ("Saturn", "Mimas", 8.0),
        ("Saturn", "Titan", 22.0),
        ("Jupiter", "Io", 10.0),
        ("Jupiter", "Callisto", 24.0),
    ] {
        for fast in [false, true] {
            let mut own = 0;
            const TRIES: usize = 12;
            let mut n = 0;
            for k in 0..60 {
                if n == TRIES {
                    break;
                }
                stage.frames(&mut b, 1);
                b.flight.fly(named(&b, home).who, &b.things);
                arrive(&mut stage, &mut b);
                b.flight.zoom(-out, None, (0.0, 0.0), SCREEN, &b.things);
                if fast {
                    // Three hours for Mimas, days for Titan: what it was once.
                    b.ask_pace(calm_before(&b));
                }
                stage.frames(&mut b, 60 + 7 * (k % 5));
                let on = |b: &BeltMode| {
                    let t = named(b, moon);
                    let p = b.view(SCREEN).place(t.r)?;
                    let inside = (60.0..1540.0).contains(&p[0]) && (60.0..800.0).contains(&p[1]);
                    (inside && !b.view(SCREEN).hidden(&t, &b.things)).then_some((p[0], p[1]))
                };
                // The hand follows for half a second, a quarter of a second late.
                let mut late = std::collections::VecDeque::new();
                for _ in 0..32 {
                    if let Some(at) = on(&b) {
                        late.push_back(at);
                    }
                    if late.len() > 15 {
                        let at = late.pop_front().unwrap();
                        b.near.moved(at, 1.0, false, b.lived);
                    }
                    stage.frames(&mut b, 1);
                }
                let Some(&at) = late.front().filter(|_| late.len() >= 15) else {
                    continue;
                };
                n += 1;
                let angle = 2.4 * k as f64;
                let hand = (at.0 + 4.0 * angle.cos(), at.1 + 4.0 * angle.sin());
                assert!(!b.fly_there(hand, SCREEN, 1.0));
                stage.frames(&mut b, 11);
                let flew = b.fly_there(hand, SCREEN, 1.0);
                own += (flew && b.flight.at() == named(&b, moon).who) as usize;
                b.clicked = None;
            }
            println!("{moon}, as fast as before: {fast}. Met {own} of {n}");
            if !fast {
                (met, tried) = (met + own, tried + n);
            }
        }
    }
    assert!(tried >= 24 && met * 10 >= tried * 9, "{met} of {tried}");
}

/// How fast time was where the camera is before it was made calmer: a moon there goes round
/// in 12 seconds.
fn calm_before(b: &BeltMode) -> f64 {
    let home = b.things.iter().filter(|t| !t.star);
    let round = |t: &Thing| {
        let far = (t.r - b.flight.eye()).length();
        let days = cosmos_reference::planets::unit_days();
        std::f64::consts::TAU * (far.powi(3) / t.gm).sqrt() * days / 365.25 / 12.0
    };
    home.map(round).fold(1.0, f64::min)
}

/// A throw is a reason for time to get faster, by and by, and the screen says why. Not if the
/// player has said how fast it is to run.
#[test]
fn a_throw_makes_time_faster_and_says_so() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    for own in [false, true] {
        let mut b = BeltMode::new(ctx, &few(1000));
        stage.ready(&mut b);
        // Somebody has been at Saturn, and time stands nearly still.
        b.flight.fly(named(&b, "Saturn").who, &b.things);
        arrive(&mut stage, &mut b);
        b.flight.back(&b.things);
        arrive(&mut stage, &mut b);
        stage.frames(&mut b, 10);
        assert!(b.pace() < 1e-3, "{}", b.pace());
        if own {
            b.change_pace(true);
        }
        let was = b.speed;
        b.throw_for_me();
        let mut last = b.pace();
        for _ in 0..240 {
            stage.frames(&mut b, 1);
            assert!(b.pace() < 1.12 * last, "a jump from {last} to {}", b.pace());
            last = b.pace();
        }
        let says = b.time_text();
        println!("{says}");
        assert_eq!(says.ends_with(", for your throw"), !own, "{says}");
        assert_eq!(b.speed, if own { was } else { 1.0 });
        // What was taken back is no reason any more.
        b.undo(ctx, false);
        while b.seek.is_some() {
            stage.frames(&mut b, 1);
        }
        b.paused = false;
        assert!(!b.time_text().contains("throw"), "{}", b.time_text());
        // The next planet is calm again.
        b.flight.fly(named(&b, "Jupiter").who, &b.things);
        arrive(&mut stage, &mut b);
        stage.frames(&mut b, 10);
        assert!(
            b.pace() < 1e-3 && !b.time_text().contains("throw"),
            "{}",
            b.time_text()
        );
        b.leave(ctx, &mut stage.renderer);
    }
}

/// After a visit the planets hardly move. The screen says that this is slow and no fault, and
/// one click helps. With the switch it gets a day a second by itself, by and by.
#[test]
fn after_a_visit_it_says_that_time_is_slow() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    for wakes in [false, true] {
        let mut b = BeltMode::new(ctx, &few(1000));
        b.wakes = wakes;
        stage.ready(&mut b);
        assert!(!b.time_text().contains("slow"), "{}", b.time_text());
        b.flight.fly(named(&b, "Saturn").who, &b.things);
        arrive(&mut stage, &mut b);
        stage.frames(&mut b, 5);
        let says = b.time_text();
        assert!(says.ends_with(", slow beside Saturn"), "{says}");
        b.flight.back(&b.things);
        arrive(&mut stage, &mut b);
        let mut last = b.pace();
        for _ in 0..200 {
            stage.frames(&mut b, 1);
            assert!(b.pace() < 1.12 * last, "a jump from {last} to {}", b.pace());
            last = b.pace();
        }
        let says = b.time_text();
        println!("{says}");
        if wakes {
            assert!((last * 365.25 - 1.0).abs() < 1e-6, "{last}");
            assert!(says.ends_with(", faster again"), "{says}");
        } else {
            assert!(last * 365.25 < 0.1, "{last}");
            assert!(says.ends_with(", still slow"), "{says}");
        }
        let faster = crate::frame::Places::on(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(SCREEN.0 as f32, SCREEN.1 as f32),
        ));
        press(&mut stage, &mut b, faster.faster.center());
        assert!(!b.time_text().contains("slow"), "{}", b.time_text());
        assert!(b.speed > 1.5 * last, "{} after {last}", b.speed);
        b.leave(ctx, &mut stage.renderer);
    }
}

/// How the screen looks with the list, also in a small window. `COSMOS_PICTURES`: a folder.
#[test]
#[ignore = "to look at"]
fn pictures_of_the_list() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os("COSMOS_PICTURES").expect("a folder"));
    std::fs::create_dir_all(&folder).unwrap();
    for size in [(1366, 768), (2560, 1440)] {
        let mut stage = Stage::of_size(ctx, size);
        worlds::fold(&stage.egui, false);
        let mut b = BeltMode::new(
            ctx,
            &Plan {
                asteroids: None,
                ..few(0)
            },
        );
        stage.ready(&mut b);
        for name in [
            "", "Saturn", "Titan", "Mimas", "Iapetus", "Pallas", "Pluto", "Sun",
        ] {
            if !name.is_empty() {
                b.flight.fly(named(&b, name).who, &b.things);
                arrive(&mut stage, &mut b);
            }
            for _ in 0..150 {
                stage.frames(&mut b, 1);
                std::thread::sleep(Duration::from_millis(5));
            }
            let path = folder.join(format!(
                "{}-{}.png",
                size.0,
                if name.is_empty() { "start" } else { name }
            ));
            stage.frame(&mut b, 0.0, vec![], Some(&path));
        }
        // One of the four in the hand, among all planets.
        b.flight.home(&b.things);
        arrive(&mut stage, &mut b);
        stage.frames(&mut b, 5);
        let from = b.lot.unwrap().things[2].center();
        let from = (from.x as f64, from.y as f64);
        stage.frame(&mut b, 0.0, vec![], None);
        let view = b.view(size);
        assert!(b.presses_lot(&stage.egui, &view, from, 1.0));
        for k in 1..=10 {
            let up = 0.03 * k as f64 * size.1 as f64;
            b.pull(&b.view(size), (from.0 - 1.2 * up, from.1 - up), 1.0);
            stage.frames(&mut b, 3);
        }
        std::thread::sleep(Duration::from_millis(300));
        stage.frames(&mut b, 5);
        stage.frame(
            &mut b,
            0.0,
            vec![],
            Some(&folder.join(format!("{}-hand.png", size.0))),
        );
        b.let_go(false);
        b.names.more = true;
        b.flight.home(&b.things);
        arrive(&mut stage, &mut b);
        stage.frames(&mut b, 30);
        stage.frame(
            &mut b,
            0.0,
            vec![],
            Some(&folder.join(format!("{}-more.png", size.0))),
        );
        b.leave(ctx, &mut stage.renderer);
    }
}

/// The walk as a film: `COSMOS_FILM` is the folder for its pictures, and `pointer.txt` there
/// says where the pointer was.
#[test]
#[ignore = "makes a film"]
fn film_of_the_walk() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let dir = PathBuf::from(std::env::var_os("COSMOS_FILM").expect("COSMOS_FILM"));
    std::fs::create_dir_all(&dir).unwrap();
    let (stage, mut b) = at_the_start(ctx).expect("the known asteroids");
    let mut f = Filmed {
        stage,
        dir,
        n: 0,
        each: 2,
        at: (1000.0, 640.0),
        down: false,
        flings: false,
        pointer: vec![],
    };
    f.go(&mut b, 1.5, |_| None);
    for name in WALK {
        let at = line(&mut f.stage, &mut b, name);
        f.go(&mut b, 0.7, |_| Some((at.x as f64, at.y as f64)));
        f.go(&mut b, 0.2, |_| None);
        press(&mut f.stage, &mut b, at);
        println!("{name} at {}", f.n);
        while b.flight.flies() {
            f.one(&mut b);
        }
        // Until the sharp map is there.
        let sharp = Instant::now();
        while sharp.elapsed().as_secs_f64() < 1.0 {
            f.stage.frame(&mut b, 0.0, vec![], None);
        }
        f.go(&mut b, 1.6, |_| None);
        if name == "Saturn" {
            // The wheel goes out, and nothing whirls.
            for _ in 0..18 {
                b.flight.zoom(-1.0, None, (0.0, 0.0), SCREEN, &b.things);
                f.go(&mut b, 0.07, |_| None);
            }
            f.go(&mut b, 2.5, |_| None);
        }
    }
    std::fs::write(f.dir.join("pointer.txt"), f.pointer.join("\n")).unwrap();
    println!("{} frames", f.n);
}
