//! The four things at the bottom, as a hand uses them: with the window's own calls, in whole
//! frames.

use super::*;

/// The middle of thing `k`, in pixels.
pub(super) fn thing(b: &BeltMode, k: usize) -> (f64, f64) {
    let at = b.lot.expect("they are there").things[k].center();
    (at.x as f64, at.y as f64)
}

pub(super) fn press(stage: &mut Stage, b: &mut BeltMode, at: (f64, f64)) -> bool {
    let to = egui::pos2(at.0 as f32, at.1 as f32);
    stage.frame(b, 0.016, vec![egui::Event::PointerMoved(to)], None);
    let view = b.view(SCREEN);
    b.presses_lot(&stage.egui, &view, at, 1.0)
}

/// As the window does it when the button goes up.
pub(super) fn release(b: &mut BeltMode) {
    if !b.keeps_new() {
        b.let_go(true);
    }
}

pub(super) fn carry(stage: &mut Stage, b: &mut BeltMode, from: (f64, f64), to: (f64, f64)) {
    for k in 1..=20 {
        let x = k as f64 / 20.0;
        let at = (from.0 + (to.0 - from.0) * x, from.1 + (to.1 - from.1) * x);
        b.pull(&b.view(SCREEN), at, 1.0);
        stage.frames(b, 1);
        std::thread::sleep(Duration::from_millis(6));
    }
}

/// How far from round a body's way about the Sun is.
pub(super) fn off_round(b: &Body) -> f64 {
    let way = cosmos_reference::belt_run::moon(b).orbit(1.0);
    way.map_or(f64::INFINITY, |w| w.1)
}

/// Each is dragged out and let go still: it goes round the Sun where it was let go. All of it
/// is taken back.
#[test]
fn what_is_let_go_still_goes_round() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 30);
    let before = b.bodies_now().len();
    for k in 0..lot::LOT.len() {
        let from = thing(&b, k);
        assert!(press(&mut stage, &mut b, from), "{k}");
        let tick = b.run.place().tick;
        carry(&mut stage, &mut b, from, (520.0, 330.0));
        assert_eq!(b.run.place().tick, tick, "time waits");
        std::thread::sleep(Duration::from_millis(150));
        // Now it rests, and that is another question.
        stage.frames(&mut b, 1);
        let begun = Instant::now();
        while !b.coming.is_done() && begun.elapsed().as_secs() < 8 {
            stage.frames(&mut b, 1);
        }
        let says = stage.texts(&mut b);
        assert!(says.iter().any(|t| t.starts_with("Goes round")), "{says:?}");
        release(&mut b);
        assert!(b.held.is_none());
        let all = b.bodies_now();
        assert_eq!(all.len(), before + 1, "{k}: {:?}", b.said);
        let new = *all.iter().max_by_key(|x| x.id).unwrap();
        let shown = in_stage(&b, new.r);
        let off = (shown.0 - 520.0).hypot(shown.1 - 330.0);
        println!("{}: {off:.2} pixels beside the hand", lot::LOT[k].name);
        assert!(off < 3.0, "{shown:?}");
        // A star is so heavy that it and the Sun go round each other.
        let own = new.gm < 0.1;
        assert!(!own || off_round(&new) < 0.03, "{}", off_round(&new));
        stage.frames(&mut b, 20);
        b.asked = Some(Ask::Undo { again: false });
        stage.arrive(&mut b);
        assert_eq!(b.bodies_now().len(), before);
        b.paused = false;
        stage.frames(&mut b, 5);
    }
}

/// Let go on the move, it flies on from there and not round.
#[test]
fn what_is_let_go_on_the_move_flies() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 30);
    b.helps = false;
    let from = thing(&b, 1);
    assert!(press(&mut stage, &mut b, from));
    carry(&mut stage, &mut b, from, (400.0, 250.0));
    release(&mut b);
    let new = *b.bodies_now().iter().max_by_key(|x| x.id).unwrap();
    assert!(new.id >= FIRST_NEW, "{:?}", b.said);
    assert_eq!(World::of(new.look), Some(World::Earth));
    assert!(off_round(&new) > 0.1, "{}", off_round(&new));
    assert!(
        b.time_text().ends_with(", for your throw"),
        "{}",
        b.time_text()
    );
}

/// A click takes one, and the next press lets it go, still. Over their place it is only put
/// back, and so is one that Esc takes out of the hand.
#[test]
fn a_click_takes_one_and_the_next_lets_it_go() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 30);
    let before = b.bodies_now().len();
    let waits = b.waits;
    let from = thing(&b, 2);
    for end in ["let go", "put back", "Esc"] {
        assert!(press(&mut stage, &mut b, from), "{end}");
        release(&mut b);
        assert!(b.held.as_ref().is_some_and(|h| h.sticky), "{end}");
        carry(&mut stage, &mut b, from, (600.0, 300.0));
        assert!(!b.held.as_ref().unwrap().home);
        match end {
            "let go" => {
                let to = (600.0, 300.0);
                assert!(press(&mut stage, &mut b, to));
                let new = *b.bodies_now().iter().max_by_key(|x| x.id).unwrap();
                assert!(new.id >= FIRST_NEW && off_round(&new) < 0.03, "{new:?}");
                b.asked = Some(Ask::Undo { again: false });
                stage.arrive(&mut b);
                b.paused = false;
            }
            "put back" => {
                carry(&mut stage, &mut b, (600.0, 300.0), from);
                assert!(b.held.as_ref().unwrap().home);
                assert!(press(&mut stage, &mut b, from));
            }
            _ => b.let_go(false),
        }
        assert!(b.held.is_none(), "{end}");
        assert_eq!(b.bodies_now().len(), before, "{end}");
        assert_eq!(b.waits, waits, "{end}: the star that waits still does");
        assert!(b.run.record().events().is_empty(), "{end}");
        stage.frames(&mut b, 5);
    }
}

/// A star from the row has no name while it is in the hand: the words below it say what will
/// come of it, and nobody asks for the throw that is being made.
#[test]
fn a_star_in_the_hand_is_not_asked_for() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 30);
    let from = thing(&b, 3);
    assert!(press(&mut stage, &mut b, from));
    carry(&mut stage, &mut b, from, (500.0, 300.0));
    // A name takes some frames to come.
    stage.frames(&mut b, 40);
    let says = stage.texts(&mut b);
    assert!(b.held.is_some());
    assert!(
        !says.iter().any(|t| t.starts_with("Throw this")),
        "{says:?}"
    );
}

/// A world that is dragged down onto them is put away, says so, and comes back with Undo.
#[test]
fn what_is_dragged_down_is_put_away() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 30);
    let id = World::Jupiter.id();
    let from = on_screen_of(&b, id);
    assert!(b.take(&b.view(SCREEN), from, 18.0, 1.0));
    let down = thing(&b, 1);
    carry(&mut stage, &mut b, from, down);
    let says = stage.texts(&mut b);
    assert!(
        says.iter().any(|t| t == "Let go here to put it away"),
        "{says:?}"
    );
    release(&mut b);
    assert!(b.system().get(id).is_none());
    assert_eq!(b.said.as_deref(), Some("Jupiter is put away."));
    stage.frames(&mut b, 10);
    b.asked = Some(Ask::Undo { again: false });
    stage.arrive(&mut b);
    assert!(b.system().get(id).is_some());

    // Without the panels they are not there, and nothing is put away by a drag to the edge.
    b.show_hud = false;
    stage.frames(&mut b, 2);
    assert!(b.lot.is_none() && !b.is_home((800.0, 890.0), 1.0));
}

/// Beside the Earth a new Moon goes round that, and not the Sun.
#[test]
fn a_new_moon_goes_round_the_earth() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    let earth = World::Earth.id();
    b.flight.fly(Who::Run(earth), &b.things);
    while b.flight.flies() {
        stage.frames(&mut b, 1);
    }
    b.flight.zoom(-14.0, None, (0.0, 0.0), SCREEN, &b.things);
    stage.frames(&mut b, 90);
    let from = thing(&b, 0);
    assert!(press(&mut stage, &mut b, from));
    let e = on_screen_of(&b, earth);
    carry(&mut stage, &mut b, from, (e.0 + 230.0, e.1 + 40.0));
    std::thread::sleep(Duration::from_millis(400));
    b.pull(&b.view(SCREEN), (e.0 + 230.0, e.1 + 40.0), 1.0);
    release(&mut b);
    let away = |b: &BeltMode| {
        let all = b.system();
        let new = all.list.iter().max_by_key(|x| x.id).unwrap();
        assert!(new.id >= FIRST_NEW, "{:?}", b.said);
        (new.r - all.get(earth).unwrap().r).norm() / World::Earth.radius()
    };
    let begun = away(&b);
    for _ in 0..300 {
        stage.frames(&mut b, 1);
        let far = away(&b);
        assert!(
            (0.8..1.25).contains(&(far / begun)),
            "{far} from {begun} radii"
        );
    }
    println!("{begun:.1} radii from the Earth");
}

/// What the four are for, as a film: `COSMOS_FILM` is the folder for its pictures.
#[test]
#[ignore = "makes a film"]
fn film_of_the_four() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let dir = PathBuf::from(std::env::var_os("COSMOS_FILM").expect("COSMOS_FILM"));
    std::fs::create_dir_all(&dir).unwrap();
    let (stage, mut b) = travel_tests::at_the_start(ctx).expect("the known asteroids");
    let mut f = Filmed {
        stage,
        dir,
        n: 0,
        each: 2,
        at: (900.0, 640.0),
        down: false,
        flings: false,
        pointer: vec![],
    };
    let b = &mut b;
    let undo = |f: &mut Filmed, b: &mut BeltMode| {
        let at = (42.0, SCREEN.1 as f64 - 76.0);
        f.go(b, 0.8, |_| Some(at));
        b.asked = Some(Ask::Undo { again: false });
        while b.asked.is_some() || b.seek.is_some() {
            f.stage.frame(b, 0.0, vec![], None);
        }
        f.go(b, 0.8, |_| None);
        b.paused = false;
    };
    let take = |f: &mut Filmed, b: &mut BeltMode, k: usize| {
        let at = thing(b, k);
        f.go(b, 0.7, |_| Some(at));
        assert!(press(&mut f.stage, b, at));
        f.down = true;
    };
    f.go(b, 1.0, |_| None);
    println!("a star let go still at {}", f.n);
    take(&mut f, b, 3);
    f.go(b, 1.0, |_| Some((600.0, 300.0)));
    f.go(b, 1.4, |_| None);
    release(b);
    f.down = false;
    f.go(b, 5.0, |_| None);
    undo(&mut f, b);
    println!("a star thrown at {}", f.n);
    take(&mut f, b, 3);
    f.go(b, 0.8, |_| Some((560.0, 520.0)));
    f.flings = true;
    f.go(b, 0.3, |_| Some((700.0, 455.0)));
    f.flings = false;
    release(b);
    f.down = false;
    f.go(b, 6.0, |_| None);
    undo(&mut f, b);
    println!("Jupiter put away at {}", f.n);
    let id = World::Jupiter.id();
    let dot = |b: &BeltMode| {
        let r = b.bodies().iter().find(|m| m.id == id).expect("Jupiter").r;
        let p = b.view(SCREEN).place(d(r)).expect("in view");
        (p[0], p[1])
    };
    f.go(b, 0.8, |b| Some(dot(b)));
    let at = f.at;
    assert!(b.take(&b.view(SCREEN), at, 24.0, 1.0));
    f.down = true;
    let home = thing(b, 2);
    f.go(b, 1.2, |_| Some(home));
    f.go(b, 0.8, |_| None);
    release(b);
    f.down = false;
    f.go(b, 2.5, |_| None);
    undo(&mut f, b);
    println!("the Sun at half its weight at {}", f.n);
    let start = "The Sun at half its weight";
    let at = f.stage.find(b, start).expect("in plain sight");
    f.go(b, 0.8, |_| Some((at.x as f64, at.y as f64)));
    f.stage.click(b, start);
    f.go(b, 12.0, |_| None);
    std::fs::write(f.dir.join("pointer.txt"), f.pointer.join("\n")).unwrap();
    println!("{} pictures", f.n);
}
