//! The Moon at the Earth in the game itself, frame by frame, without a window
//! (research/notes/handover.md, points 8 and 9).

use super::super::tests::{Stage, few};
use super::shown::{throw_dione, throw_the_moon};
use super::*;
use crate::test_gpu;
use std::f64::consts::TAU;

const FRAME: f64 = 1.0 / 60.0;

/// A run from before worlds broke, in which the Moon hit the Earth: it plays to the same bodies
/// as then, also if somebody goes on with it, and is written down as it was. Started again it is
/// a run of today.
#[test]
fn in_a_run_of_old_worlds_join() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let dir = std::env::temp_dir().join(format!("of-old-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("old.cosmosbelt");
    let old = Plan {
        breaks: false,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &old);
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    b.speed = 0.01;
    throw_the_moon(&mut b, 45.0, 1.0);
    let moon = World::Moon.id();
    while b.system().get(moon).is_some() {
        stage.frames(&mut b, 1);
        assert!(b.clock < 60.0, "{}", b.time_text());
    }
    stage.frames(&mut b, 10);
    b.save(&path);
    let file = std::fs::read(&path).unwrap();
    let (end, all) = (b.run.place().tick, b.system());

    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    assert!(b.worlds_break());
    b.path = path.display().to_string();
    b.asked = Some(Ask::Open);
    stage.frames(&mut b, 1);
    stage.ready(&mut b);
    assert!(!b.worlds_break());
    b.go(ctx, Goal::ON);
    stage.arrive(&mut b);
    assert_eq!((b.run.place().tick, b.system()), (end, all));
    assert_eq!(b.run.encode().unwrap()[8..12], [2, 0, 0, 0], "the version");
    assert!(file.windows(4).any(|w| w == [2, 0, 0, 0]));
    b.panel = true;
    // Somebody goes on with it: Venus falls on the Earth, and is swallowed.
    let (venus, earth) = (World::Venus.id(), World::Earth.id());
    let e = *b.system().get(earth).unwrap();
    let r = e.r + Vec3::new(3e-4, 1e-4, 0.0);
    let v = e.v + Vec3::new(-0.4, -0.13, 0.0);
    assert!(b.act(Deed::Move { id: venus, r, v }), "{:?}", b.said);
    (b.paused, b.speed) = (false, 0.01);
    let begun = b.clock;
    while b.system().get(venus).is_some() {
        stage.frames(&mut b, 1);
        assert!(!b.broken.is_near());
        assert!(b.clock < begun + 60.0, "{}", b.time_text());
    }
    b.again(ctx);
    assert!(b.worlds_break());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The Moon is thrown before its pieces are ready: time waits before the hit, and says so. If
/// they never come, the two join, and that is said too.
#[test]
fn a_hit_waits_for_its_pieces_and_says_so() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    b.speed = 0.01;
    throw_the_moon(&mut b, 45.0, 1.0);
    let begun = Instant::now();
    while !b.broken.is_near() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 30, "{}", b.time_text());
    }
    // As if whoever makes them took for ever.
    let (never, get) = channel();
    b.broken.hit.as_mut().unwrap().does = Does::Making(get);
    while !b.broken.waits() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 60, "{}", b.time_text());
    }
    let there = b.moment();
    stage.frames(&mut b, 60);
    assert_eq!(b.moment(), there);
    assert!(there <= b.broken.hit.as_ref().unwrap().begins);
    let says = stage.texts(&mut b);
    assert!(says.iter().any(|t| t == WAITS), "{says:?}");
    drop(never);
    let moon = World::Moon.id();
    while b.system().get(moon).is_some() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 90, "{}", b.time_text());
        if b.system().get(moon).is_some() {
            assert_eq!(b.said.as_deref(), Some(FAILED));
        }
    }
}

/// The list at the left would hide what comes down, so it folds while worlds break.
#[test]
fn the_list_folds_while_worlds_break() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    let mut b = BeltMode::new(ctx, &few(1000));
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    let listed = |stage: &mut Stage, b: &mut BeltMode| {
        stage.frames(b, 2);
        let texts = stage.texts(b);
        assert!(texts.iter().any(|t| t == "Try this"), "{texts:?}");
        texts.iter().any(|t| t == "A second Sun")
    };
    assert!(listed(&mut stage, &mut b));
    b.speed = 0.01;
    throw_the_moon(&mut b, 45.0, 1.0);
    let begun = Instant::now();
    while !b.broken.shows() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 90, "{}", b.time_text());
    }
    assert!(!listed(&mut stage, &mut b));
    b.undo(ctx, false);
    while b.broken.shows() {
        stage.frames(&mut b, 1);
        assert!(begun.elapsed().as_secs() < 120, "{}", b.time_text());
    }
    assert!(listed(&mut stage, &mut b));
}

/// The first thing to try: the Moon comes down on the Earth at a slant within a week, from
/// wherever it is on its way.
#[test]
fn the_moon_falls_with_one_click() {
    crate::PROCESS_START.get_or_init(Instant::now);
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::new(ctx);
    for days in [0.0, 7.0, 14.0, 21.0] {
        let plan = Plan {
            date: few(1000).date.map(|d| d + days),
            ..few(1000)
        };
        let mut b = BeltMode::new(ctx, &plan);
        stage.ready(&mut b);
        stage.frames(&mut b, 5);
        let from = b.moment();
        b.try_it(super::super::world_card::Try::Crash);
        let begun = Instant::now();
        while !b.broken.is_near() {
            stage.frames(&mut b, 1);
            assert!(begun.elapsed().as_secs() < 60, "{}", b.time_text());
        }
        let hit = b.broken.hit.as_ref().unwrap();
        let took = (hit.begins - from) * cosmos_reference::planets::unit_days();
        let [e, m] = hit.blow.bodies;
        let (r, v) = (m.r - e.r, m.v - e.v);
        let (gm, touch) = (m.gm + e.gm, m.radius + e.radius);
        let fast = (v.norm2() + 2.0 * gm * (1.0 / touch - 1.0 / r.norm())).sqrt();
        let along = r.dot(v) / r.norm();
        let across = (v.norm2() - along * along).max(0.0).sqrt();
        let angle = (r.norm() * across / (touch * fast)).asin().to_degrees();
        println!("{days} days on: {took:.2} days, {angle:.1} degrees");
        assert!((3.0..7.5).contains(&took), "{took}");
        assert!((25.0..65.0).contains(&angle), "{angle}");
    }
}

/// Seconds that a whole hit may take.
const LONGEST: u64 = 420;

/// In a picture of its own size: `size` is 2560 x 1440 where times are measured.
fn story(angle: f64, fast: f64, size: (u32, u32), name: &str, shots: bool) -> Option<BeltMode> {
    let (ctx, _turn) = test_gpu::turn()?;
    let mut stage = Stage::of_size(ctx, size);
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    let earth = World::Earth.id();
    b.flight
        .fly_near(Who::Run(earth), 7.0 * World::Earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    // As if its rock held nothing, to compare.
    b.broken.liquid = std::env::var_os("COSMOS_SOFT").is_some();
    throw_the_moon(&mut b, angle, fast);
    let bodies = b.system().list.len();
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    let mut times: Vec<(f64, f64)> = vec![];
    let mut shown = false;
    let mut wanted: Vec<(f64, &str)> = vec![
        (-0.3, "0-before"),
        // The six minutes in which the smaller one goes in.
        (-0.05, "0-close"),
        (0.0, "1-a-touch"),
        (0.02, "1-first"),
        (0.035, "1-two-minutes"),
        (0.05, "1-three-minutes"),
        (0.07, "1-four-minutes"),
        (0.1, "1-touch"),
        (0.25, "2-quarter"),
        (0.5, "2-half-hour"),
        (1.0, "2-hour"),
        (2.0, "3-two-hours"),
        (6.0, "4-six-hours"),
        (12.0, "5-twelve"),
        (23.5, "6-last-pieces"),
    ];
    let begun = Instant::now();
    // Where turns on the card are short: only the first seconds of it.
    let until = std::env::var("COSMOS_UNTIL").map_or(u64::MAX, |s| s.parse().unwrap());
    let mut frame = 0;
    // How long pictures take, by the hours since the hit.
    let mut phases = [0.0, 0.5, 1.5, 4.0, 8.0, 16.0].map(|from| (from, vec![]));
    // And seconds of the card for the pieces and for the picture, whatever else it did.
    let mut works = [(0.0, [0.0; 2]); 6];
    let talks = std::env::var_os("COSMOS_PACE").is_some();
    loop {
        let before = b.broken.shows();
        let from = Instant::now();
        let hours = b
            .broken
            .run()
            .map(|r| r.touched() / cosmos_crash::world::HOUR);
        let shot = hours
            .filter(|_| shots)
            .and_then(|h| (h > wanted.first()?.0).then(|| wanted.remove(0)));
        let path = shot.map(|s| dir.join(format!("{name}-{}.png", s.1)));
        stage.frame(&mut b, FRAME, vec![], path.as_deref());
        let ms = from.elapsed().as_secs_f64() * 1e3;
        let after = b.broken.shows();
        if let Some((h, run)) = hours.zip(b.broken.run()) {
            if talks && frame % 90 == 0 {
                let s = begun.elapsed().as_secs_f64();
                println!("{s:.0} s, {h:.2} h: {}", run.paces());
            }
            let k = phases.iter().rposition(|p| h > p.0);
            if let Some(own) = k.map(|k| &mut works[k]) {
                own.0 = h;
                own.1 = [0, 1].map(|k| own.1[k] + run.works()[k] * 1e-3);
            }
        }
        if path.is_none() {
            times.push((begun.elapsed().as_secs_f64(), ms));
            let on = hours.and_then(|h| phases.iter_mut().rev().find(|p| h > p.0));
            if let Some(on) = on {
                on.1.push(ms);
            }
        }
        if before != after {
            println!("frame {frame}: pieces {after}, this frame {ms:.1} ms");
        }
        shown |= after;
        if shown && !after || begun.elapsed().as_secs() >= until {
            break;
        }
        frame += 1;
        // As fast as a screen of 60 pictures, if the card can.
        let left = FRAME - from.elapsed().as_secs_f64();
        if left > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(left));
        }
        // Too long already, but how much is worth knowing.
        assert!(
            begun.elapsed().as_secs() < 2 * LONGEST,
            "no end: {}",
            b.time_text()
        );
    }
    stage.frame(
        &mut b,
        FRAME,
        vec![],
        shots
            .then(|| dir.join(format!("{name}-7-bodies.png")))
            .as_deref(),
    );
    say(&mut phases);
    for (to, [pieces, picture]) in works {
        println!(
            "up to {to:.2} h: the card had {pieces:.2} s for the pieces, {picture:.2} s for the picture"
        );
    }
    let mut ms: Vec<f64> = times.iter().map(|t| t.1).collect();
    ms.sort_by(f64::total_cmp);
    let of = |p: f64| ms[((ms.len() - 1) as f64 * p) as usize];
    println!(
        "{name}: {} frames in {:.0} s; median {:.1}, 95 of 100 {:.1}, 99 of 100 {:.1}, longest {:.1} ms; handovers {:.1} and {:.1} ms on the window's thread",
        ms.len(),
        begun.elapsed().as_secs_f64(),
        of(0.5),
        of(0.95),
        of(0.99),
        of(1.0),
        b.broken.took[0],
        b.broken.took[1]
    );
    println!(
        "said: {:?}; bodies {} of {bodies}",
        b.said,
        b.system().list.len()
    );
    let table: String = times
        .iter()
        .map(|t| format!("{:.3},{:.2}\n", t.0, t.1))
        .collect();
    std::fs::write(dir.join(format!("{name}-times.csv")), table).unwrap();
    let took = begun.elapsed().as_secs();
    assert!(took < LONGEST, "it takes too long: {took} s");
    b.paused = true;
    Some(b)
}

fn say(phases: &mut [(f64, Vec<f64>)]) {
    for (from, ms) in phases {
        ms.sort_by(f64::total_cmp);
        if let Some(half) = ms.get(ms.len() / 2) {
            println!(
                "from {from} h on: {} pictures, half of them under {half:.1} ms",
                ms.len()
            );
        }
    }
}

#[test]
#[ignore = "two minutes, and it needs the card for itself"]
fn the_moon_falls_in() {
    let Some(b) = story(45.0, 1.0, (1600, 900), "falls", true) else {
        return;
    };
    assert!(b.system().get(World::Moon.id()).is_none());
    assert_eq!(b.system().list.len(), 8);
    // It can be saved and is the same again.
    let mut b = b;
    let bytes = b.run.encode().expect("a file");
    assert!(Record::decode(&bytes).is_ok());
}

#[test]
#[ignore = "two minutes, and it needs the card for itself"]
fn the_moon_flies_on() {
    let Some(b) = story(60.0, 1.5, (1600, 900), "flies", true) else {
        return;
    };
    assert_eq!(b.system().list.len(), 9);
}

#[test]
#[ignore = "times, at 2560 x 1440: it needs the card for itself"]
fn it_runs_smoothly() {
    story(45.0, 1.0, (2560, 1440), "smooth", false);
}

/// `COSMOS_HIT=ANGLE,SPEED,NAME`, the speed over that of a fall: pictures and times of any hit.
#[test]
#[ignore = "minutes, for looking at"]
fn a_hit_as_asked() {
    let Ok(asked) = std::env::var("COSMOS_HIT") else {
        return;
    };
    let all: Vec<&str> = asked.split(',').collect();
    let [angle, fast] = [all[0], all[1]].map(|x| x.parse().expect("a number"));
    story(angle, fast, (1600, 900), all[2], true);
}

/// Rhea after Dione hit it, as the sheet of all places shows it. Its ground was once full of black
/// blotches and thin lines (research/notes/rhea-ground.md). `COSMOS_HOURS` after the touch;
/// `COSMOS_KEEP` as for `how_long_pictures_of_moons_take`, so that two programs draw the same
/// pieces; `COSMOS_NAME` is that of the pictures in `target/handover`.
#[test]
fn rhea_has_no_blotches_after_a_hit() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let size = (2560, 1440);
    let mut stage = Stage::of_size(ctx, size);
    let plan = Plan {
        breaks: true,
        changes: vec![
            (2.0, Cue::Crash("dione".into())),
            (3.0, Cue::Fly("rhea".into())),
        ],
        // The morning of 1 January 2027: on other days the cloud is before the ground.
        date: Some(2_461_406.84),
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    crate::bench::hide_panels();
    let name = std::env::var("COSMOS_NAME").unwrap_or("now".into());
    let keep = std::env::var_os("COSMOS_KEEP").map(std::path::PathBuf::from);
    let hours = std::env::var("COSMOS_HOURS").unwrap_or("1.3".into());
    while !b.broken.shows() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    for h in hours
        .split(',')
        .map(|h| h.parse::<f64>().expect("a number"))
    {
        let card = b.broken.card.as_ref().expect("a card").0.clone();
        let file = keep.as_ref().map(|k| k.join(format!("sheet-{h:05.2}")));
        // Played in any case: the eye goes by what it has seen.
        go_to(&mut b, &mut stage, h);
        if let (Some(file), Some(Does::Breaks(run))) =
            (&file, b.broken.hit.as_mut().map(|h| &mut h.does))
            && !take_up(run, &card, file)
        {
            put_by(run, &card, file);
        }
        b.paused = true;
        // The eye goes back as far as the cloud asks for.
        stage.frames(&mut b, 300);
        if let Some(Does::Breaks(run)) = b.broken.hit.as_mut().map(|h| &mut h.does) {
            let own = cosmos_crash::scene::Style::default();
            (run.style.cells, run.style.points) = (own.cells, own.points);
        }
        stage.frame(&mut b, FRAME, vec![], None);
        let to = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/handover");
        std::fs::create_dir_all(&to).unwrap();
        let to = to.join(format!("rhea-{name}-{h:05.2}.png"));
        stage.frame(&mut b, FRAME, vec![], Some(&to));
        b.paused = false;
        // Most of the pieces are Rhea's, and lie in it.
        let (blow, middle) = b.middle_of_hit().expect("a hit");
        let all = card
            .read(&kept(b.broken.run().expect("pieces")))
            .swap_remove(0);
        let all: &[[f32; 4]] = bytemuck::cast_slice(&all);
        let half = |k: usize| {
            let mut all: Vec<f32> = all.iter().filter(|p| p[3] > 0.0).map(|p| p[k]).collect();
            let half = all.len() / 2;
            *all.select_nth_unstable_by(half, f32::total_cmp).1 as f64
        };
        let at = blow.turn.inverse() * DVec3::new(half(0), half(1), half(2));
        let ball = (middle + at * blow.units.length, blow.bodies[0].radius);
        let (rough, black) = blotches(&to, &b, size, ball);
        println!("{h} h: {rough:.3} of Rhea is speckled, {black:.3} of its day black");
        assert!(rough < 0.05 && black < 0.02, "blotches on Rhea at {h} h");
    }
    b.leave(ctx, &mut stage.renderer);
}

/// How much of a ball, a little within its edge, stands out from what is around it by more than
/// 12 of 255, and how much of its half towards the Sun is darker than 30.
fn blotches(path: &Path, b: &BeltMode, size: (u32, u32), (ball, wide): (DVec3, f64)) -> (f64, f64) {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut png = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; png.output_buffer_size().unwrap()];
    let each = png.next_frame(&mut data).unwrap().color_type.samples();
    let light = |x: i32, y: i32| {
        let k = (y * size.0 as i32 + x) as usize * each;
        data[k..k + 3].iter().map(|c| *c as f64).sum::<f64>() / 3.0
    };
    let view = b.view(size);
    let at = view.place(ball).expect("in the picture");
    let radius = 0.6 * wide / (ball - view.eye).length() / view.pixel();
    let [x, y] = [0, 1].map(|k| at[k] as i32);
    let r = radius as i32;
    println!("Rhea at {x}, {y}, {r} pixels");
    assert!(r > 20, "too small to judge");
    let sun = [-ball.dot(view.right), ball.dot(view.up)];
    let (mut all, mut day, mut rough, mut black) = (0.0, 0.0, 0.0, 0.0);
    for (i, j) in (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))) {
        if i * i + j * j > r * r {
            continue;
        }
        let near = (-2..=2).flat_map(|v| (-2..=2).map(move |u| (u, v)));
        let mean = near.map(|(u, v)| light(x + i + u, y + j + v)).sum::<f64>() / 25.0;
        let own = light(x + i, y + j);
        all += 1.0;
        rough += f64::from((own - mean).abs() > 12.0);
        if i as f64 * sun[0] + j as f64 * sun[1] > 0.0 {
            day += 1.0;
            black += f64::from(own < 30.0);
        }
    }
    (rough / all, black / day)
}

/// How far the eye is from the Earth, in its radii.
fn far_from_earth(b: &BeltMode) -> f64 {
    let r = b.system().get(World::Earth.id()).map(|e| d(e.r));
    (b.flight.eye() - r.expect("the Earth")).length() / World::Earth.radius()
}

/// A hit is seen coming, shown, told, saved and taken back: all of it in short.
#[test]
fn a_hit_can_be_taken_back() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::of_size(ctx, (640, 360));
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    b.broken.after = Some(0.3);
    let earth = Who::Run(World::Earth.id());
    b.flight
        .fly_near(earth, 7.0 * World::Earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    throw_the_moon(&mut b, 45.0, 1.0);
    let begun = Instant::now();
    let mut far = 0.0;
    let mut shown = false;
    // Where the globe of the Earth is seen, in its radii: also when the run joins the two.
    let globe = |b: &BeltMode| {
        let at = b.middle_of_hit().filter(|_| b.broken.shows())?;
        let (_, stands) = b.globes_that_break(&at, &mut b.scene());
        let own = at.0.turn.inverse() * stands.globe[0].0 * at.0.units.length + at.1;
        let from = own - b.flight.eye();
        (stands.globe[0].1 > 0.0).then_some(from / World::Earth.radius())
    };
    let (mut last, mut most, mut seen) = (None, 0.0f64, 0);
    // How the globe of the Earth lies as the pieces have it.
    let lies = |b: &BeltMode| {
        let run = b.broken.run()?;
        let (blow, _) = b.middle_of_hit()?;
        let face = b.broken.stood.borrow()[0]?;
        Some(turned_on(face, blow.turns[0], run.time * blow.units.time).axes)
    };
    let mut lay = None;
    while !shown || b.broken.shows() {
        lay = lies(&b).or(lay);
        far = far_from_earth(&b);
        stage.frame(&mut b, FRAME, vec![], None);
        let now = globe(&b);
        if let Some((was, now)) = last.zip(now) {
            most = most.max((now - was as DVec3).length());
            seen += 1;
        }
        last = now;
        shown |= b.broken.shows();
        assert!(begun.elapsed().as_secs() < 90, "{}", b.time_text());
    }
    println!("the globe goes {most:.5} radii at most from one of {seen} pictures to the next");
    assert!(
        seen > 10 && most < 0.004,
        "the Earth jumps: {most} in {seen}"
    );
    // What is left of the Earth lies as it lay, and is made of what fell in too. Four minutes
    // after the touch the ground has hardly gone anywhere.
    let known = b.remnants();
    let left = known.get(World::Earth.id()).expect("it broke");
    let (tick, tau) = b.drawn_at();
    let off = (left.axes(tick, tau).iter().zip(lay.expect("it was seen")))
        .map(|(a, b)| a.angle_between(b).to_degrees())
        .fold(0.0, f64::max);
    let hours = TAU / d(left.of.turns).length() * unit_hours();
    println!(
        "the Earth's map lies {off:.2} degrees beside where it lay; it turns once in {hours:.1} h, iron {:.4}",
        left.of.iron
    );
    assert!(off < 2.0, "the map jumps by {off} degrees");
    assert!(hours > 5.0 && hours < 30.0 && left.of.iron < 0.32 && left.of.iron > 0.31);
    let deeds = b.run.record().events().len();
    assert!(deeds >= 4, "a throw, an end, and what is left: {deeds}");
    let after = far_from_earth(&b);
    assert!(
        (after - far).abs() < 0.2,
        "the picture jumps: {far} to {after}"
    );
    let bytes = b.run.encode().expect("a file");
    assert_eq!(bytes[8], 4);
    let (again, _) = Record::decode(&bytes).expect("it can be read");
    assert_eq!(again.events(), b.run.record().events());
    // It is burnt, in a file as here.
    let now = b.run.place().tick;
    let scars = b.scars(now);
    assert_eq!(scars.len(), 1);
    assert_eq!(scars[0].id, World::Earth.id());
    let after = |gm| b.broken.ticks_after(gm);
    assert_eq!(burnt::scars(&again, now, after), scars);
    let burns = |b: &BeltMode| {
        let all = b.everything();
        let seen = all.iter().find(|t| t.who == earth).expect("the Earth");
        seen.face.expect("a face").burnt.is_some()
    };
    assert!(burns(&b));
    // What came of it can be read for as long as the run has it.
    assert!(b.last_hit().is_some());
    // Back to before the throw.
    b.undo(ctx, false);
    let begun = Instant::now();
    while b.seek.is_some() {
        stage.frame(&mut b, FRAME, vec![], None);
        assert!(begun.elapsed().as_secs() < 30);
    }
    assert!(!b.broken.is_near());
    assert!(!burns(&b), "it was never hit");
    assert!(b.last_hit().is_none());
    assert!(b.remnants().is_empty());
    let all = b.system();
    let [e, m] = [World::Earth, World::Moon].map(|w| *all.get(w.id()).expect("both are there"));
    let apart = (m.r - e.r).norm() / e.radius;
    assert!((50.0..70.0).contains(&apart), "{apart}");
    b.leave(ctx, &mut stage.renderer);
}

/// A remnant turns in the picture as the record says, a copy of it is one too, and without the
/// switch nobody sees anything of it.
#[test]
fn a_remnant_turns_as_it_should() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::of_size(ctx, (640, 360));
    let plan = Plan {
        breaks: true,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    b.paused = true;
    stage.frames(&mut b, 5);
    let id = World::Mars.id();
    let face = |b: &BeltMode, id: u32| {
        let all = b.everything();
        all.iter()
            .find(|t| t.who == Who::Run(id))
            .unwrap()
            .face
            .unwrap()
    };
    let day = b.date().unwrap();
    assert_eq!(
        face(&b, id).axes,
        Face::new(World::Mars, day, 0.0, false).axes
    );
    // Once in five hours, around an axis that is not its own north.
    let turns = Vec3::new(1.0, 2.0, 2.0) * (TAU / 3.0 / 5.0 * unit_hours());
    let of = cosmos_core::belt_run::Remnant {
        iron: 0.6,
        ice: 0.0,
        turns,
        stands: glam::DQuat::from_rotation_x(1.0).to_array(),
    };
    assert!(
        b.act_all(vec![Deed::Remnant { id, of }], None),
        "{:?}",
        b.said
    );
    let first = face(&b, id);
    let lies = |axes: [DVec3; 3], should: glam::DQuat| {
        let off = |k: usize| axes[k].distance(should * DVec3::AXES[k]);
        off(0).max(off(1)).max(off(2))
    };
    let stands = glam::DQuat::from_rotation_x(1.0);
    // It is told at a whole tick, 23 minutes apart: the picture is up to one later.
    let start = b.run.record().start().date.unwrap();
    let told = cosmos_reference::planets::date_at(start, b.run.place().tick, 0.0);
    let axis = DVec3::new(1.0, 2.0, 2.0) / 3.0;
    let should = |b: &BeltMode| {
        let since = (b.date().unwrap() - told) * 24.0;
        (
            since,
            glam::DQuat::from_axis_angle(axis, since / 5.0 * TAU) * stands,
        )
    };
    assert!((0.0..0.4).contains(&should(&b).0));
    assert!(lies(first.axes, should(&b).1) < 1e-3, "{:?}", first.axes);
    let hours = 24.0 * TAU / first.spins.unwrap();
    assert!((hours - 5.0).abs() < 1e-9, "{hours}");
    b.paused = false;
    stage.frames(&mut b, 40);
    b.paused = true;
    stage.frames(&mut b, 1);
    let (since, should) = should(&b);
    let off = lies(face(&b, id).axes, should);
    println!("after {since:.3} hours {off:.1e} beside where it should be");
    // A date has 14 digits: some 40 microseconds.
    assert!(since > 0.4 && off < 1e-3, "{since} {off}");
    // Its next blow knows it.
    let mars = *b.system().get(id).unwrap();
    assert_eq!(b.remnants().recipe(&mars).unwrap().iron, 0.6);
    // A copy.
    b.copied = Some(mars);
    let new = b.run.next_id();
    let r = mars.r + Vec3::new(0.0, 0.0, 0.1);
    b.put_body(Body { id: new, r, ..mars });
    let copy = b.remnants().get(new).copied().expect("it is one too");
    assert_eq!((copy.of.iron, copy.of.turns), (0.6, turns));
    let (a, c) = (face(&b, id).axes, face(&b, new).axes);
    assert!((0..3).all(|k| a[k].distance(c[k]) < 1e-3));
    // Without the switch it is Mars, on its day.
    b.broken.on = false;
    let day = b.date().unwrap();
    let mut seen = face(&b, id);
    assert_eq!(seen.axes, Face::new(World::Mars, day, 0.0, false).axes);
    assert_eq!(seen.spins, None);
    b.broken.on = true;
    // Taken back, both.
    for _ in 0..2 {
        b.undo(ctx, false);
        let begun = Instant::now();
        while b.seek.is_some() {
            stage.frame(&mut b, FRAME, vec![], None);
            assert!(begun.elapsed().as_secs() < 30);
        }
    }
    assert!(b.remnants().is_empty());
    seen = face(&b, id);
    assert_eq!(seen.spins, None);
    b.leave(ctx, &mut stage.renderer);
}

/// Brightness on the screen of the pixels around the middle of the Earth, as far as `wide`
/// of its radii, with how much of the Sun reaches the globe there.
fn disc(path: &Path, b: &BeltMode, size: (u32, u32), wide: f64) -> Vec<(f64, f64)> {
    let earth = d(b.system().get(World::Earth.id()).unwrap().r);
    around(path, b, size, (earth, World::Earth.radius()), wide)
}

/// The same around another ball.
fn around(
    path: &Path,
    b: &BeltMode,
    size: (u32, u32),
    ball: (DVec3, f64),
    wide: f64,
) -> Vec<(f64, f64)> {
    let all = pixels(path, b, size, ball, wide).into_iter();
    all.map(|p| (p.0.iter().sum::<f64>() / 3.0, p.1)).collect()
}

/// The colour of each pixel there, the cosine of the Sun's distance from overhead, and how far
/// from the middle it lies.
fn pixels(
    path: &Path,
    b: &BeltMode,
    size: (u32, u32),
    (earth, wide_is): (DVec3, f64),
    wide: f64,
) -> Vec<([f64; 3], f64, f64)> {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut png = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; png.output_buffer_size().unwrap()];
    let info = png.next_frame(&mut data).unwrap();
    let each = info.color_type.samples();
    let view = b.view(size);
    let at = view.place(earth).unwrap();
    let radius = wide_is / (earth - view.eye).length() / view.pixel();
    let sun = -earth.normalize();
    let mut all = vec![];
    for y in 0..size.1 {
        for x in 0..size.0 {
            let (u, v) = (
                (x as f64 + 0.5 - at[0]) / radius,
                (y as f64 + 0.5 - at[1]) / radius,
            );
            let q = u * u + v * v;
            if q > wide * wide {
                continue;
            }
            let n = view.right * u - view.up * v - view.ahead * (1.0 - q).max(0.0).sqrt();
            let k = (y * size.0 + x) as usize * each;
            let light = [0, 1, 2].map(|c| data[k + c] as f64);
            all.push((light, n.dot(sun), q.sqrt()));
        }
    }
    all
}

fn apart(a: &[(f64, f64)], b: &[(f64, f64)]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(a, b)| (a.0 - b.0).abs()).sum();
    sum / a.len() as f64
}

/// Points 1 to 3 of research/notes/broken-look.md.
#[test]
#[ignore = "a minute and a half, and it needs the card for itself"]
fn the_look_holds() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let size = (1280, 720);
    let mut stage = Stage::of_size(ctx, size);
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    b.broken.after = Some(4.2 * cosmos_crash::world::HOUR);
    let earth = Who::Run(World::Earth.id());
    b.flight
        .fly_near(earth, 5.0 * World::Earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    throw_the_moon(&mut b, 45.0, 1.0);
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    let shot = |b: &mut BeltMode, stage: &mut Stage, dt: f64, name: &str| {
        let path = dir.join(format!("look-{name}.png"));
        stage.frame(b, dt, vec![], Some(&path));
        path
    };
    while !b.broken.shows() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    // Some seconds on, for the sharp maps and for what is said to fade.
    b.paused = true;
    stage.frames(&mut b, 420);
    let with = shot(&mut b, &mut stage, 0.0, "with");
    b.broken.alone = true;
    let alone = shot(&mut b, &mut stage, 0.0, "alone");
    b.broken.alone = false;
    b.broken.hides = true;
    let without = shot(&mut b, &mut stage, 0.0, "without");
    b.broken.hides = false;
    let of = |path: &Path, b: &BeltMode, wide| disc(path, b, size, wide);
    let first = apart(&of(&with, &b, 1.1), &of(&without, &b, 1.1));
    // By day, and not at the very edge.
    let day: Vec<(f64, f64)> = (of(&alone, &b, 0.93).into_iter())
        .zip(of(&without, &b, 0.93))
        .filter(|(a, _)| a.1 > 0.15)
        .map(|(a, b)| (a.0, b.0))
        .collect();
    let n = day.len() as f64;
    let mean = |f: &dyn Fn(&(f64, f64)) -> f64| day.iter().map(f).sum::<f64>() / n;
    let (x, y) = (mean(&|p| p.0), mean(&|p| p.1));
    let both = mean(&|p| (p.0 - x) * (p.1 - y));
    let (xx, yy) = (mean(&|p| (p.0 - x).powi(2)), mean(&|p| (p.1 - y).powi(2)));
    let same = both / (xx * yy).sqrt();
    println!("1: {first:.3} of 255. 2: {same:.3}, brightness {x:.0} for {y:.0}");
    b.paused = false;
    let begun = Instant::now();
    while b.broken.shows() {
        let from = Instant::now();
        stage.frame(&mut b, FRAME, vec![], None);
        std::thread::sleep(Duration::from_secs_f64(FRAME).saturating_sub(from.elapsed()));
        assert!(begun.elapsed().as_secs() < 240, "{}", b.time_text());
    }
    // Every picture while the pieces give way, and some after.
    let mut last: Option<Vec<(f64, f64)>> = None;
    let (mut most, mut sum) = (0.0f64, 0.0);
    let steps = 60;
    for k in 0..steps {
        let name = format!("end-{}", k % 2);
        let path = shot(&mut b, &mut stage, FRAME, &name);
        let now = of(&path, &b, 1.1);
        if let Some(last) = &last {
            let step = apart(last, &now);
            (most, sum) = (most.max(step), sum + step);
        } else {
            std::fs::copy(&path, dir.join("look-end-first.png")).unwrap();
        }
        last = Some(now);
    }
    println!(
        "3: at most {most:.2} of 255 from one picture to the next, {:.2} in the mean",
        sum / (steps - 1) as f64
    );
    assert!(!b.broken.has_pieces());
    let seen = b.things.iter().find(|t| t.who == earth).unwrap();
    let burnt = seen.face.unwrap().burnt.expect("it was hit");
    assert!(burnt.hidden > 0.99, "{burnt:?}");
    assert!(first < 1.0 && same > 0.9 && most < 3.0);
}

/// On to so many hours after the touch. Nobody waits for it: as much work at once as the card
/// can bear, and pictures finer than while one plays.
fn go_to(b: &mut BeltMode, stage: &mut Stage, hours: f64) {
    loop {
        let now = b.broken.run().map(|r| r.touched());
        let left = now.map(|t| {
            let unit = b.broken.hit.as_ref().unwrap().blow.units.time * unit_hours();
            (hours / unit - t) / rate(t)
        });
        if left.is_some_and(|l| l < 1e-5) {
            return;
        }
        if let Some(Does::Breaks(run)) = b.broken.hit.as_mut().map(|h| &mut h.does) {
            run.pace.budget = 150.0;
            (run.style.cells, run.style.points) = (256, 40);
        }
        stage.frame(b, left.map_or(FRAME, |l| l.min(FRAME)), vec![], None);
    }
}

/// Seen from the side the Moon comes down behind the Earth's edge. There the Earth has few pieces,
/// and the Moon once shone through it (research/notes/first-contact.md).
#[test]
#[ignore = "a minute, and it needs the card for itself"]
fn the_earth_hides_a_moon_behind_it() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let size = (1280, 720);
    let mut stage = Stage::of_size(ctx, size);
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    crate::bench::hide_panels();
    stage.frames(&mut b, 5);
    b.broken.many = Some(30_000);
    b.paused = true;
    let earth = Who::Run(World::Earth.id());
    let far = 5.0 * World::Earth.radius();
    let sun = -d(b.system().get(World::Earth.id()).unwrap().r).normalize();
    let side = DVec3::new(-sun.y, sun.x, 0.0).normalize();
    let ((s, c), (t, u)) = (110f64.to_radians().sin_cos(), 15f64.to_radians().sin_cos());
    let way = ((sun * c + side * s) * u + DVec3::Z * t).normalize();
    b.flight.stand(earth, way * far, -way, far, &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    stage.frames(&mut b, 420);
    throw_the_moon(&mut b, 45.0, 1.0);
    b.paused = false;
    while !b.broken.shows() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    for hours in [-0.15, -0.1, -0.05] {
        b.paused = false;
        go_to(&mut b, &mut stage, hours);
        b.paused = true;
        stage.frames(&mut b, 2);
        let path = dir.join(format!("behind{hours}.png"));
        stage.frame(&mut b, 0.0, vec![], Some(&path));
        // By day the Earth's rim is blue or bright. What is grey and dim is the Moon's night.
        let ball = d(b.system().get(World::Earth.id()).unwrap().r);
        let rim = pixels(&path, &b, size, (ball, World::Earth.radius()), 0.97);
        let rim = rim.iter().filter(|p| p.2 > 0.8 && p.1 > 0.3);
        let (all, moon) = rim.fold((0, 0), |(all, moon), ([r, g, b], ..)| {
            let is = (r - b).abs() < 14.0 && r + g + b < 345.0;
            (all + 1, moon + u32::from(is))
        });
        println!("{hours} h: {moon} of {all} pixels are the Moon's");
        assert!(all > 3000 && moon < 30, "the Moon shines through the Earth");
    }
}

/// The Moon goes in and does not come out: no picture may stand out from its neighbours, as one
/// did when the Moon stopped being a body of its own (research/notes/broken-look.md, "A direct
/// hit"). The bound is that of the check of the films.
#[test]
#[ignore = "a minute, and it needs the card for itself"]
fn nothing_jumps_in_a_direct_hit() {
    // Until 0.22 hours, as slowly as in the film.
    no_jumps_when_the_moon_falls(
        0.0,
        1.5,
        "direct",
        (0..240).map(|k| 0.02 + k as f64 * 0.05 / 60.0),
    );
}

/// The hit of the film: from the touch, while the Moon goes over from one body to its pieces,
/// and ground from whole to molten (research/notes/impact-edge.md, bound 7).
#[test]
#[ignore = "a minute, and it needs the card for itself"]
fn nothing_jumps_in_a_grazing_hit() {
    no_jumps_when_the_moon_falls(
        45.0,
        1.0,
        "graze",
        (0..300).map(|k| 0.002 + k as f64 * 0.001),
    );
}

fn no_jumps_when_the_moon_falls(
    angle: f64,
    fast: f64,
    name: &str,
    hours: impl Iterator<Item = f64>,
) {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let size = (720, 720);
    let mut stage = Stage::of_size(ctx, size);
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    let earth = World::Earth;
    (b.flight).fly_near(Who::Run(earth.id()), 4.0 * earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    b.paused = true;
    stage.frames(&mut b, 120);
    b.paused = false;
    // With fewer the run takes longer steps than one picture shows, and each is seen a little.
    b.broken.many = Some(400_000);
    throw_the_moon(&mut b, angle, fast);
    let place = |b: &BeltMode| {
        let earth = d(b.system().get(World::Earth.id()).unwrap().r);
        (earth, World::Earth.radius())
    };
    no_jumps(&mut b, &mut stage, size, name, hours, place);
    // And one can ask what of it is real.
    assert!(b.broken.about(Who::Run(World::Earth.id())).is_some());
    assert!(b.broken.about(Who::Run(World::Mars.id())).is_none());
}

/// Two moons of ice: from just before the touch, where the globes give way to the pieces, to
/// half an hour after it (research/notes/ice-look.md, points 10 and 15).
#[test]
#[ignore = "two minutes, and it needs the card for itself"]
fn nothing_jumps_when_moons_of_ice_break() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let size = (720, 720);
    let mut stage = Stage::of_size(ctx, size);
    let plan = Plan {
        breaks: true,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    // At the touch a line of text comes up, right in the middle.
    crate::bench::hide_panels();
    stage.frames(&mut b, 5);
    b.broken.many = Some(100_000);
    let rhea = throw_dione(&mut b, 45.0, 3.0)[0];
    b.paused = true;
    stage.frames(&mut b, 2);
    let wide = b.system().get(rhea).unwrap().radius;
    (b.flight).fly_near(Who::Run(rhea), 6.0 * wide, &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    stage.frames(&mut b, 420);
    b.paused = false;
    let hours = (0..240).map(|k| -0.03 + k as f64 * 0.002);
    // The run puts the larger one in the middle of both at the touch, and the eye stays where
    // it is: so does what is compared.
    let place = |b: &BeltMode| {
        let view = b.view(size);
        (view.eye + view.ahead * (6.0 * wide), wide)
    };
    let light = no_jumps(&mut b, &mut stage, size, "ice", hours, place);
    // Two minutes after the hit against just before it.
    let (before, after) = (light[13], light[32]);
    println!("the brightest tenth: {before:.1} before, {after:.1} after");
    assert!(after > 0.9 * before);
    b.leave(ctx, &mut stage.renderer);
}

/// One picture for each of the hours: none may stand out from its neighbours. Gives how bright
/// the brightest tenth of what is seen is in each.
fn no_jumps(
    b: &mut BeltMode,
    stage: &mut Stage,
    size: (u32, u32),
    name: &str,
    hours: impl Iterator<Item = f64>,
    place: impl Fn(&BeltMode) -> (DVec3, f64),
) -> Vec<f64> {
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    std::fs::create_dir_all(dir).unwrap();
    let mut last: Option<Vec<(f64, f64)>> = None;
    let mut steps = vec![];
    let mut light = vec![];
    for (k, h) in hours.enumerate() {
        go_to(b, stage, h);
        let all = std::env::var_os("COSMOS_SHOTS").is_some();
        let path = dir.join(format!("{name}-{:03}.png", if all { k } else { k % 2 }));
        stage.frame(b, 0.0, vec![], Some(&path));
        let now = around(&path, b, size, place(b), 1.3);
        let mut all: Vec<f64> = now.iter().map(|p| p.0).filter(|&l| l > 15.0).collect();
        all.sort_by(f64::total_cmp);
        let top = &all[all.len() * 9 / 10..];
        light.push(top.iter().sum::<f64>() / top.len().max(1) as f64);
        steps.extend(last.as_ref().map(|l| apart(l, &now)));
        last = Some(now);
    }
    let odd: Vec<_> = (1..steps.len() - 1)
        .filter(|&k| steps[k] > 0.8 * (steps[k - 1] + steps[k + 1]) + 0.05)
        .map(|k| (k, steps[k - 1], steps[k], steps[k + 1]))
        .collect();
    let most = steps.iter().copied().fold(0.0, f64::max);
    println!("{name}: at most {most:.2} of 255 from one picture to the next; odd: {odd:.2?}");
    assert!(odd.is_empty(), "{odd:?}");
    light
}

/// Pictures for a film, with the hours after the touch of each. They are 1440 x 2560, as a
/// phone is held, and room at the sides for a picture that moves.
/// `COSMOS_FILM`: angle, speed over that of a fall, how far the eye is in radii of the Earth,
/// how many of the pictures (1: all), a folder, and how many seconds of it.
#[test]
#[ignore = "some minutes, and it needs the card for itself"]
fn a_film_for_a_phone() {
    let Ok(how) = std::env::var("COSMOS_FILM") else {
        return;
    };
    let how: Vec<&str> = how.split(',').collect();
    let of = |k: usize| how[k].parse::<f64>().expect("a number");
    let dir = Path::new(how[4]);
    std::fs::create_dir_all(dir).unwrap();
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let mut stage = Stage::of_size(ctx, (2240, 2560));
    let mut b = BeltMode::new(
        ctx,
        &Plan {
            breaks: true,
            ..few(1000)
        },
    );
    stage.ready(&mut b);
    crate::bench::hide_panels();
    stage.frames(&mut b, 5);
    let earth = World::Earth;
    (b.flight).fly_near(Who::Run(earth.id()), of(2) * earth.radius(), &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    if how.len() > 6 {
        // From higher up: degrees over the plane in which they meet.
        let (s, c) = of(6).to_radians().sin_cos();
        let to = b.things.iter().find(|t| t.who == Who::Run(earth.id()));
        let sun = -to.unwrap().r.normalize();
        let side = glam::DVec3::new(-sun.y, sun.x, 0.0).normalize();
        // Half before the lit side, half beside the way of the Moon.
        let flat = (sun * of(7).to_radians().cos() - side * of(7).to_radians().sin()).normalize();
        let eye = flat * c + glam::DVec3::Z * s;
        let far = of(2) * earth.radius();
        (b.flight).stand(Who::Run(earth.id()), eye * far, -eye, far, &b.things);
        while b.flight.flies() {
            stage.frame(&mut b, FRAME, vec![], None);
        }
    }
    // For the sharp maps.
    b.paused = true;
    stage.frames(&mut b, 420);
    b.paused = false;
    throw_the_moon(&mut b, of(0), of(1));
    // Hours a second of the film.
    let speed = |t: f64| -> f64 {
        let all: [(f64, f64); 5] = [
            (0.0, 0.1),
            (3.5, 0.05),
            (9.0, 0.05),
            (16.0, 0.16),
            (24.0, 0.5),
        ];
        all.windows(2).find(|w| t < w[1].0).map_or(0.5, |w| {
            let f = (t - w[0].0) / (w[1].0 - w[0].0);
            w[0].1 * (w[1].1 / w[0].1).powf(f)
        })
    };
    let begun = Instant::now();
    let (mut want, mut table) = (-0.32, String::new());
    for k in 0..(60.0 * of(5)) as usize {
        go_to(&mut b, &mut stage, want);
        assert!(begun.elapsed().as_secs() < 7200, "{k}: {}", b.time_text());
        if k % of(3) as usize == 0 {
            let path = dir.join(format!("{:04}.png", k / of(3) as usize));
            stage.frame(&mut b, 0.0, vec![], Some(&path));
            table += &format!("{want:.5}\n");
        }
        want += speed(k as f64 / 60.0) / 60.0;
    }
    std::fs::write(dir.join("hours.txt"), table).unwrap();
}

/// Two moons of Saturn break in the game: `COSMOS_MOONS` has the angle, the speed far away in
/// km/s, the pieces, and `liquid` or not, with commas between them. `COSMOS_AFTER`: they are
/// bodies again after so many hours.
#[test]
#[ignore = "minutes, and it needs the card for itself"]
fn moons_of_saturn_break() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let asked = std::env::var("COSMOS_MOONS").unwrap_or("45,3,60000,solid".into());
    let asked: Vec<&str> = asked.split(',').collect();
    let of = |k: usize| asked[k].parse::<f64>().expect("a number");
    let shots = std::env::var_os("COSMOS_SHOTS").is_some();
    let name = format!("moons-{}", asked.join("-"));
    let mut stage = Stage::of_size(ctx, if shots { (1600, 900) } else { (2560, 1440) });
    let plan = Plan {
        breaks: true,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    stage.frames(&mut b, 5);
    (b.broken.many, b.broken.liquid) = (Some(of(2) as usize), asked[3] == "liquid");
    b.broken.after = std::env::var("COSMOS_AFTER")
        .ok()
        .map(|h| h.parse::<f64>().expect("hours") * cosmos_crash::world::HOUR);
    let ids = throw_dione(&mut b, of(0), of(1));
    b.paused = true;
    stage.frames(&mut b, 2);
    let far = 9.0 * b.system().get(ids[0]).unwrap().radius;
    b.flight.fly_near(Who::Run(ids[0]), far, &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    b.paused = false;
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    let mut hour = 0.0;
    let mut wanted = vec![-0.15, 0.03, 0.15, 0.4, 1.0, 2.0, 4.0, 8.0, 11.5, 23.5];
    let (mut ms, mut shown) = (vec![], None);
    let until: Option<f64> = std::env::var("COSMOS_UNTIL")
        .ok()
        .and_then(|u| u.parse().ok());
    let begun = Instant::now();
    loop {
        let from = Instant::now();
        let hours = (b.broken.run()).map(|r| r.touched() / cosmos_crash::world::HOUR);
        let shot = hours.filter(|h| shots && wanted.first().is_some_and(|w| h > w));
        let path = shot.map(|_| dir.join(format!("{name}-{:05.2}.png", wanted.remove(0))));
        stage.frame(&mut b, FRAME, vec![], path.as_deref());
        if hours.is_some() && path.is_none() {
            ms.push(from.elapsed().as_secs_f64() * 1e3);
        }
        shown = shown.or(hours.map(|_| Instant::now()));
        if let (Some(h), Some(s)) = (hours.filter(|h| *h >= hour), shown) {
            println!("HOUR {h:.2} after {:.0} s", s.elapsed().as_secs_f64());
            if let Some(r) = b.broken.run() {
                let (p, l) = (&r.pace, &r.pace.last);
                let bins = r.gas.bunches();
                println!(
                    "  CARD gas {:.1} ms, picture {:.1}, rounds {}, sorts {}, bunches {:?} of {bins}, aimed {:.1}, spare {:.1}, costs {:.4?}",
                    l.gas,
                    l.picture,
                    l.rounds,
                    l.sorts,
                    l.bunches,
                    l.aimed,
                    p.spare,
                    p.costs.as_ref().map(|c| c.now)
                );
            }
            hour += if hour < 2.0 { 0.25 } else { 2.0 };
            if until.is_some_and(|u| h > u) {
                break;
            }
        }
        if shown.is_some() && !b.broken.shows() {
            break;
        }
        std::thread::sleep(Duration::from_secs_f64(
            (FRAME - from.elapsed().as_secs_f64()).max(0.0),
        ));
        assert!(
            begun.elapsed().as_secs() < 1500,
            "too long: {}",
            b.time_text()
        );
    }
    let long = shown.unwrap().elapsed().as_secs_f64();
    if shots {
        // Until the last pieces have faded.
        stage.frames(&mut b, 400);
    }
    let path = shots.then(|| dir.join(format!("{name}-bodies.png")));
    stage.frame(&mut b, FRAME, vec![], path.as_deref());
    ms.sort_by(f64::total_cmp);
    let of = |p: f64| ms[((ms.len() - 1) as f64 * p) as usize];
    println!(
        "TIME {name}: {long:.0} s from the pieces to the bodies, {:.0} s before; {} pictures, half {:.1}, 99 of 100 {:.1}, longest {:.1} ms",
        begun.elapsed().as_secs_f64() - long,
        ms.len(),
        of(0.5),
        of(0.99),
        of(1.0)
    );
    println!("SAID {:?}", b.said);
    let saturn = b.system().get(World::Saturn.id()).unwrap().r;
    for x in b.system().list.iter().filter(|x| x.id >= FIRST_NEW) {
        println!(
            "BODY {} look {}: {:.0} km, {:.0} km from Saturn",
            x.id,
            x.look.0,
            x.radius * UNIT_KM,
            (x.r - saturn).norm() * UNIT_KM
        );
    }
    let bytes = b.run.encode().expect("a file");
    assert!(Record::decode(&bytes).is_ok());
    b.leave(ctx, &mut stage.renderer);
}

/// All that a picture is made of: the pieces, and what the picture itself remembers.
fn kept(run: &Run) -> Vec<&wgpu::Buffer> {
    let g = &run.gas;
    let mut all = vec![&g.place, &g.guess, &g.clock, &g.state, &g.dense, &g.lean];
    all.extend(run.scene.kept());
    all
}

/// The moment in this file instead of the one that is shown. False: there is no such file.
fn take_up(run: &mut Run, card: &Card, path: &Path) -> bool {
    let Ok(all) = std::fs::read(path) else {
        return false;
    };
    let (time, mut rest) = all.split_at(8);
    for b in kept(run) {
        let (own, more) = rest.split_at((b.size() as usize).min(rest.len()));
        card.queue.write_buffer(b, 0, own);
        rest = more;
    }
    assert!(rest.is_empty(), "{path:?} is of other pieces");
    let time = f64::from_le_bytes(time.try_into().unwrap());
    (run.time, run.done) = (time, time);
    true
}

fn put_by(run: &Run, card: &Card, path: &Path) {
    let mut all = run.time.to_le_bytes().to_vec();
    card.read(&kept(run)).iter().for_each(|b| all.extend(b));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, all).unwrap();
}

/// Two moons of Saturn at a few moments, each drawn again and again while time stands: how long
/// the parts of a picture take at 2560 x 1440, and one picture of each. `COSMOS_MOONS` as above;
/// with `earth` at its end it is our Moon at the Earth, and the speed is over that of a fall.
/// `COSMOS_KEEP`: a folder. A moment that is not there yet is put there, one that is there is
/// drawn as it is, so that two pictures show the same. `COSMOS_EYE`: how many radii away, and
/// degrees round and above, from the side of the Sun. `COSMOS_BARE`: without menus.
/// `COSMOS_FINELY`: with this share of the pixels along each side; `COSMOS_CELLS`: with so
/// many cells along the box of dust and vapour.
#[test]
#[ignore = "minutes, and it needs the card for itself"]
fn how_long_pictures_of_moons_take() {
    let Some((ctx, _turn)) = test_gpu::turn() else {
        return;
    };
    let asked = std::env::var("COSMOS_MOONS").unwrap_or("45,3,60000,solid".into());
    let how: Vec<&str> = asked.split(',').collect();
    let of = |k: usize| how[k].parse::<f64>().expect("a number");
    let name = std::env::var("COSMOS_NAME").unwrap_or("now".into());
    let mut stage = Stage::of_size(ctx, (2560, 1440));
    let plan = Plan {
        breaks: true,
        ..few(1000)
    };
    let mut b = BeltMode::new(ctx, &plan);
    stage.ready(&mut b);
    if std::env::var_os("COSMOS_BARE").is_some() {
        crate::bench::hide_panels();
    }
    stage.frames(&mut b, 5);
    b.broken.many = Some(of(2) as usize);
    let earth = how[3] == "earth";
    let first = match earth {
        true => World::Earth.id(),
        false => throw_dione(&mut b, of(0), of(1))[0],
    };
    b.paused = true;
    stage.frames(&mut b, 2);
    let eye = std::env::var("COSMOS_EYE").ok();
    let eye: Option<Vec<f64>> =
        eye.map(|e| e.split(',').map(|x| x.parse().expect("a number")).collect());
    let wide = b.system().get(first).unwrap().radius;
    let far = eye.as_ref().map_or(9.0, |e| e[0]) * wide;
    b.flight.fly_near(Who::Run(first), far, &b.things);
    while b.flight.flies() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    if let Some(eye) = eye.filter(|e| e.len() > 2) {
        let sun = -d(b.system().get(first).unwrap().r).normalize();
        let side = DVec3::new(-sun.y, sun.x, 0.0).normalize();
        let ((s, c), (t, u)) = (eye[1].to_radians().sin_cos(), eye[2].to_radians().sin_cos());
        let way = ((sun * c + side * s) * u + DVec3::Z * t).normalize();
        (b.flight).stand(Who::Run(first), way * far, -way, far, &b.things);
        while b.flight.flies() {
            stage.frame(&mut b, FRAME, vec![], None);
        }
    }
    // For the sharp maps.
    stage.frames(&mut b, 420);
    if earth {
        throw_the_moon(&mut b, of(0), of(1));
    }
    let set = |name: &str| {
        std::env::var(name)
            .ok()
            .map(|x| x.parse().expect("a number"))
    };
    b.broken.finely = set("COSMOS_FINELY");
    b.paused = false;
    while !b.broken.shows() {
        stage.frame(&mut b, FRAME, vec![], None);
    }
    let dir = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/handover"
    ));
    std::fs::create_dir_all(dir).expect("a folder for what it writes");
    std::fs::create_dir_all(dir).unwrap();
    let keep = std::env::var_os("COSMOS_KEEP").map(std::path::PathBuf::from);
    let hours = std::env::var("COSMOS_HOURS").unwrap_or("-0.1,0.03,0.15,0.4,1,2,4".into());
    for h in hours
        .split(',')
        .map(|h| h.parse::<f64>().expect("a number"))
    {
        let card = b.broken.card.as_ref().expect("a card").0.clone();
        let file = keep.as_ref().map(|k| k.join(format!("{asked}-{h:05.2}")));
        let again = match (&file, b.broken.hit.as_mut().map(|h| &mut h.does)) {
            (Some(file), Some(Does::Breaks(run))) => take_up(run, &card, file),
            _ => false,
        };
        if again {
            // The first picture after a leap ages what the picture remembers: once more.
            b.paused = true;
            stage.frame(&mut b, FRAME, vec![], None);
            if let (Some(file), Some(Does::Breaks(run))) =
                (&file, b.broken.hit.as_mut().map(|h| &mut h.does))
            {
                take_up(run, &card, file);
            }
        } else {
            go_to(&mut b, &mut stage, h);
            if let (Some(file), Some(run)) = (&file, b.broken.run()) {
                put_by(run, &card, file);
            }
        }
        b.paused = true;
        if let Some(Does::Breaks(run)) = b.broken.hit.as_mut().map(|h| &mut h.does) {
            let own = cosmos_crash::scene::Style::default();
            (run.style.cells, run.style.points) = (own.cells, own.points);
            if let Some(cells) = set("COSMOS_CELLS") {
                run.style.cells = cells as u32;
            }
            run.pace.budget = cosmos_crash::live::BUDGET;
        }
        let (mut parts, mut all): (Vec<(&str, f64)>, f64) = (vec![], 0.0);
        const MANY: usize = 60;
        for k in 0..MANY + 10 {
            if k == 10
                && let Some(Does::Breaks(run)) = b.broken.hit.as_mut().map(|h| &mut h.does)
            {
                run.scene.marks = Some(cosmos_crash::scene::Marks::new(&card));
            }
            stage.frame(&mut b, FRAME, vec![], None);
            if k >= 10 {
                let run = b.broken.run().expect("pieces");
                all += run.pace.last.picture / MANY as f64;
                let now = run.scene.marks.as_ref().unwrap().read(&card);
                parts.resize(now.len(), ("", 0.0));
                for (to, own) in parts.iter_mut().zip(now) {
                    *to = (own.0, to.1 + own.1 / MANY as f64);
                }
            }
        }
        let path = dir.join(format!("moons-{name}-{h:05.2}.png"));
        stage.frame(&mut b, FRAME, vec![], Some(&path));
        let parts: Vec<_> = parts
            .iter()
            .map(|p| format!("{} {:.2}", p.0, p.1))
            .collect();
        println!("AT {h}: {all:.1} ms: {}", parts.join(", "));
        if let Some(Does::Breaks(run)) = b.broken.hit.as_mut().map(|h| &mut h.does) {
            run.scene.marks = None;
        }
        b.paused = false;
    }
    b.leave(ctx, &mut stage.renderer);
}
