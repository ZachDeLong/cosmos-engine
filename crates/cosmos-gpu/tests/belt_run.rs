//! Runs of the belt on the card (ADR-052): the same bits live, replayed, in a new
//! process, and after going back and forth. The logic itself is tested without a
//! card in `cosmos_reference::belt_run`.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`. Ten million takes a while:
//! `cargo test --release -p cosmos-gpu --test belt_run -- --ignored ten_million`.

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, DAY, Deed, GHOST, Last, Look, Record, SUN};
use cosmos_core::replay::Receipt;
use cosmos_core::rng::Rng;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::{Block, Sight};
use cosmos_gpu::belt_run::{CardBelt, CardRun};
use cosmos_reference::belt::{AU, Asteroid, Control, Heavies, Moment, Push, Turn, moment};
use cosmos_reference::belt_run::{
    Goal, Place, Stepper, block, blocks, change, heavies, rehearse, start,
};
use cosmos_reference::planets::{HORIZONS_DAY, World, radius_of, whole_on};
use cosmos_reference::whole::time;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    })
    .as_ref()
}

fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn here() -> Receipt {
    Receipt {
        revision: "a test".into(),
        ..Receipt::default()
    }
}

/// The belt from above, 60 au wide.
fn sight() -> Sight {
    let mut m = [0.0f32; 16];
    let s = (2.0 * AU / 60.0) as f32;
    (m[0], m[5], m[10], m[15]) = (s, s, -0.01, 1.0);
    Sight {
        view_proj: m,
        size: (320, 200),
        tau: 0.0,
    }
}

/// A run at the beginning of `record`, drawn or not.
fn open(
    ctx: &GpuContext,
    parts: &[Vec<Asteroid>],
    record: Record,
    last: Option<Last>,
    keeps: usize,
    draw: bool,
) -> CardRun {
    let mut belt = CardBelt::new(ctx, record.start());
    parts.iter().for_each(|p| belt.add(p));
    belt.look(draw.then(sight));
    let mut run = CardRun::new(belt, record, last, here(), keeps);
    // Forty steps apart: in a run as short as these there would be none else.
    run.keep_every(40 * run.record().start().asteroids);
    run.begin().expect("the belt of the record");
    run
}

fn fresh(ctx: &GpuContext, parts: &[Vec<Asteroid>], n: u64, keeps: usize) -> CardRun {
    let record = Record::new(start(5, n), here()).unwrap();
    open(ctx, parts, record, None, keeps, true)
}

/// Ticks at which something is done, and the last one of the run.
const DUE: [u64; 5] = [320 * DAY, 900 * DAY, 1500 * DAY, 2000 * DAY, 3000 * DAY];

/// Throw a star through the belt, make it heavier, throw Jupiter, take the star
/// out.
fn deed(k: usize, run: &CardRun) -> Deed {
    let list = &run.belt().heavies().moons.list;
    match k {
        0 => Deed::Add(Body {
            id: 100,
            look: Look::NONE,
            radius: 0.0,
            gm: 0.5,
            r: Vec3::new(-1.6, -1.4, 0.6),
            v: Vec3::new(1.2, 0.5, -0.4),
        }),
        1 => Deed::Mass {
            id: 100,
            before: 0.5,
            after: 0.8,
            radius: 0.0,
        },
        2 => Deed::Move {
            id: 0,
            r: list[0].r * 0.7,
            v: list[0].v,
        },
        _ => Deed::Remove { id: 100 },
    }
}

/// Play with frames of any length at any speed.
fn play(run: &mut CardRun, deeds: std::ops::Range<usize>, seed: u64) {
    let mut g = Rng::new(seed);
    let mut left = 0.0;
    for k in deeds {
        loop {
            left += g.range(0.0, 0.6) * g.uniform();
            let most = 1 + g.next_u64() as usize % 12;
            let went = run.go(Goal::before(DUE[k]), Some(left), most).unwrap();
            left = went.left.min(0.4);
            if went.reached {
                break;
            }
        }
        if k < 4 {
            run.act(deed(k, run)).unwrap();
        }
    }
}

fn walk(run: &mut CardRun, goal: Goal, most: usize) {
    assert!(run.back_to(goal));
    while !run.seek(goal, most).unwrap().reached {}
}

fn state(run: &CardRun) -> (Place, u64) {
    (run.place(), run.belt().hash())
}

fn check(n: u64, in_a_new_process: bool) {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let begin = start(5, n);
    let parts: Vec<_> = (0..blocks(&begin)).map(|k| block(&begin, k)).collect();
    let mut live = fresh(ctx, &parts, n, 4);
    play(&mut live, 0..5, 1);
    let end = state(&live);
    let file = live.encode().unwrap();
    println!("{n}: {} steps, {:#018x}", end.0.steps, end.1);
    let all = live.belt().read();
    assert!(all.iter().all(|a| !a.lost()));
    assert!(all.iter().filter(|a| a.met()).count() > all.len() / 50);
    drop((live, all));

    // Again from the file, in other batches and not drawn.
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    let mut again = open(ctx, &parts, record.clone(), Some(last), 0, false);
    while again.is_behind() {
        again.go(Goal::ON, None, 101).unwrap();
    }
    assert_eq!(state(&again), end, "replayed");
    assert_eq!(again.ended_the_same(), Some(true));
    drop(again);

    // Back and forth, with a few moments kept and with the start alone.
    let goals = [900, 0, 2999, 320, 1700, 321, 1500].map(|day| day * DAY);
    let mut first: Vec<(Place, u64)> = vec![];
    // And with submissions of any size: one step at a time, or all at once.
    for (keeps, pace) in [(1, None), (3, None), (3, Some(1)), (3, Some(u64::MAX))] {
        let mut run = fresh(ctx, &parts, n, keeps);
        if let Some(work) = pace {
            run.belt_mut().set_pace(work);
        }
        play(&mut run, 0..5, 2 + keeps as u64);
        assert_eq!(run.kept(), keeps, "moments are kept in the middle of it");
        assert_eq!((state(&run), run.encode().unwrap()), (end, file.clone()));
        let mut from_the_middle = 0;
        let there = goals.map(|t| {
            let goal = Goal::before(t);
            assert!(run.back_to(goal));
            from_the_middle += (run.place().steps > 0) as usize;
            walk(&mut run, goal, 57);
            state(&run)
        });
        assert_eq!(
            from_the_middle >= 3,
            keeps > 1,
            "{from_the_middle} restored"
        );
        match first.is_empty() {
            true => first = there.to_vec(),
            false => assert_eq!(first, there, "each place is as it was"),
        }
        walk(&mut run, Goal::ON, 1000);
        assert_eq!((state(&run), run.encode().unwrap()), (end, file.clone()));
        // Throw it another way, do not like that either, and do the first again.
        walk(&mut run, Goal::before(DUE[0]), 1000);
        let mut other = deed(0, &run);
        if let Deed::Add(b) = &mut other {
            b.v = b.v * 0.8;
        }
        run.act(other).unwrap();
        run.go(Goal::ON, None, 60).unwrap();
        assert_ne!(run.belt().hash(), end.1);
        walk(&mut run, Goal::before(DUE[0]), 1000);
        play(&mut run, 0..5, 9);
        assert_eq!((state(&run), run.encode().unwrap()), (end, file.clone()));
    }
    assert_eq!(first[1].0.events, 0);
    assert_eq!((first[3].0.events, first[5].0.events), (0, 1));

    if in_a_new_process {
        let name = format!("belt-{n}-{}.cosmosbelt", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, &file).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "the_other_process", "--ignored", "--nocapture"])
            .env("COSMOS_BELT_FILE", &path)
            .output()
            .expect("another process");
        let _ = std::fs::remove_file(&path);
        let said = String::from_utf8_lossy(&out.stdout).to_string();
        let want = format!("replayed to {} {:#018x}", end.0.steps, end.1);
        let errors = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains(&want), "{want}\n{said}\n{errors}");
    }
}

/// Run by [`check`] in a process of its own, with a file to replay.
#[test]
#[ignore = "started by the other tests"]
fn the_other_process() {
    let Some(path) = std::env::var_os("COSMOS_BELT_FILE") else {
        return;
    };
    let ctx = context().expect("the card the first process used");
    let (record, last) = Record::decode(&std::fs::read(path).unwrap()).unwrap();
    let parts: Vec<_> = (0..blocks(record.start()))
        .map(|k| block(record.start(), k))
        .collect();
    let mut run = open(ctx, &parts, record, Some(last), 2, true);
    while run.is_behind() {
        run.go(Goal::ON, Some(1.3), 40).unwrap();
    }
    assert_eq!(run.ended_the_same(), Some(true));
    let (place, hash) = state(&run);
    println!("replayed to {} {hash:#018x}", place.steps);
}

#[test]
fn a_hundred_thousand_repeat_to_the_bit() {
    check(100_000, true);
}

/// Two buffers, the second not full.
#[test]
fn one_and_a_bit_million_repeat_to_the_bit() {
    check(1_000_003, true);
}

#[test]
#[ignore = "takes a while"]
fn ten_million_repeat_to_the_bit() {
    check(10_000_000, true);
}

/// The hash sees any change and any two that changed places, and not how the
/// belt is cut into buffers.
#[test]
fn the_hash_sees_every_bit() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let begin = start(5, 5000);
    let all = block(&begin, 0);
    let hash = |parts: &[&[Asteroid]]| {
        let mut belt = CardBelt::new(ctx, &begin);
        parts.iter().for_each(|p| belt.add(p));
        belt.hash()
    };
    let whole = hash(&[&all]);
    assert_eq!(hash(&[&all[..1], &all[1..3000], &all[3000..]]), whole);
    assert_ne!(hash(&[&all[..4999]]), whole);
    let mut g = Rng::new(3);
    for _ in 0..40 {
        let mut other = all.clone();
        let (k, w) = (g.next_u64() as usize % 5000, g.next_u64() as usize % 7);
        let bit = 1 << (g.next_u64() % 32);
        match w {
            6 => other[k].tag ^= bit,
            w => other[k].words[w] ^= bit,
        }
        assert_ne!(hash(&[&other]), whole, "asteroid {k}, word {w}");
        let mut other = all.clone();
        other.swap(k, (k + 1) % 5000);
        assert_ne!(hash(&[&other]), whole);
    }
}

/// The kernel's sum in f64, on the way that the bodies of a run take.
struct Twin {
    h: Heavies,
    all: Vec<Control>,
    before: f64,
}

impl Twin {
    fn turn(&mut self, now: &Moment<f64>, before: f64, turn: &Turn) {
        for a in &mut self.all {
            a.settle(before, now, &turn.slots);
            if turn.push != Push::NONE {
                a.push(&turn.push);
            }
        }
    }

    fn to(&mut self, tick: u64) {
        self.h.until(Some(tick));
        while self.h.tick < tick {
            let (sun, dt) = (self.h.sun(), self.h.dt());
            let (now, before) = moment::<f64>(sun, dt, &self.h.moons.list, self.before);
            let done = self.h.step_in_place();
            let (next, last) = moment::<f64>(sun, self.h.dt(), &done.there, dt);
            self.all
                .iter_mut()
                .for_each(|a| a.step(before, &now, &next));
            self.before = dt;
            if let Some(t) = done.turn {
                self.turn(&next, last, &t);
                self.before = self.h.dt();
            }
        }
    }

    fn change(&mut self, deed: &Deed) {
        let h = &self.h;
        let (now, before) = moment::<f64>(h.sun(), h.dt(), &h.moons.list, self.before);
        let mut new = self.h.clone();
        let turn = change(&mut new, deed).unwrap();
        self.turn(&now, before, &turn);
        self.h = new;
        self.before = self.h.dt();
    }
}

fn a_star(id: u32, gm: f64) -> Body {
    Body {
        id,
        look: Look::STAR,
        gm,
        radius: radius_of(Look::STAR, gm),
        r: Vec3::new(-2.0, -1.8, 0.8),
        v: Vec3::new(1.2, 0.5, -0.4),
    }
}

/// When something is done in a run in which all are bodies, hardly ever at the end of a
/// step, and the last tick.
const THEN: [u64; 7] = [20_013, 90_001, 200_064, 200_065, 300_300, 390_000, 500_000];

/// `at`: where a body is then.
fn whole_deed(k: usize, at: impl Fn(u32) -> Body, sun: f64) -> Deed {
    let weigh = |after: f64| Deed::Mass {
        id: SUN,
        before: sun,
        after,
        // What is left of the Sun is a small moon.
        radius: radius_of(Look::STAR, after).max(7e-7),
    };
    match k {
        0 => Deed::Add(a_star(100, 0.5)),
        1 => weigh(2.5),
        2 => Deed::Move {
            id: SUN,
            r: Vec3::new(0.05, -0.02, 0.01),
            v: Vec3::new(0.0, 0.1, 0.05),
        },
        3 => Deed::Remove { id: 100 },
        // The Earth is stopped and falls into the Sun.
        4 => {
            let b = at(World::Earth.id());
            let (id, r, v) = (b.id, b.r, b.v * 0.01);
            Deed::Move { id, r, v }
        }
        _ => weigh(GHOST),
    }
}

/// The card goes where f64 goes, through all that may become of the Sun and to when it is
/// gone. Then every asteroid flies straight on, for the giants are far.
#[test]
fn a_whole_run_on_the_card_is_near_f64() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let n = 3000;
    let begin = whole_on(5, n, HORIZONS_DAY);
    let parts = vec![block(&begin, 0)];
    let record = Record::new(begin.clone(), here()).unwrap();
    let mut run = open(ctx, &parts, record, None, 1, false);
    let h = heavies(&begin);
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let state = |a: &Asteroid| a.state(h.dt(), &now);
    let first = parts[0].iter().map(state);
    let mut twin = Twin {
        all: first.map(|(r, v)| Control::new(r, v)).collect(),
        before: h.dt(),
        h,
    };
    for (k, &tick) in THEN.iter().enumerate() {
        while !run.go(Goal::before(tick), None, 1000).unwrap().reached {}
        let from = &run.belt().heavies();
        let (there, _) = from.all_at(time(tick - from.tick)).unwrap();
        let deed = whole_deed(k, |id| *there.get(id).unwrap(), there.sun);
        run.act_at(tick, deed).unwrap();
        twin.to(tick);
        twin.change(&deed);
        let (h, t) = (run.belt().heavies(), &twin.h);
        assert_eq!(
            (h.tick, h.sun(), &h.moons.list),
            (t.tick, t.sun(), &t.moons.list)
        );
        let sun = h.sun();
        let (now, before) = moment::<f64>(sun, h.dt(), &h.moons.list, run.belt().belt().before);
        let (_, mine) = moment::<f64>(sun, h.dt(), &h.moons.list, twin.before);
        let mut off = vec![];
        for (a, c) in run.belt().read().iter().zip(&twin.all) {
            assert!(!a.lost());
            let (r, want) = (a.state(before, &now).0, c.state(mine, &now).0);
            off.push((r - want).norm() / want.norm().max(0.2));
        }
        off.sort_by(f64::total_cmp);
        let part = |p: f64| off[(p * (n - 1) as f64) as usize];
        println!("deed {k}: half {:.1e}, 95% {:.1e}", part(0.5), part(0.95));
        assert!(part(0.5) < 5e-4 && part(0.95) < 1e-2, "deed {k}");
        if k == 5 {
            break;
        }
    }
}

/// Live, from the file and after going back, a run with every kind of deed ends in the
/// same bits, whatever the frames are like.
#[test]
fn a_whole_run_repeats_to_the_bit() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let n = 100_000;
    let begin = whole_on(5, n, HORIZONS_DAY);
    let parts: Vec<_> = (0..blocks(&begin)).map(|k| block(&begin, k)).collect();
    let mut first: Option<((Place, u64), Vec<u8>)> = None;
    for (seed, keeps, draw) in [(1, 4, true), (2, 1, false), (3, 4, true)] {
        let record = Record::new(begin.clone(), here()).unwrap();
        let mut run = open(ctx, &parts, record, None, keeps, draw);
        let mut g = Rng::new(seed);
        let mut left = 0.0;
        let mut on = |run: &mut CardRun, from: usize| {
            for (k, &tick) in THEN.iter().enumerate().skip(from) {
                loop {
                    left += g.range(0.0, 0.6) * g.uniform();
                    let most = 1 + g.next_u64() as usize % 12;
                    let went = run.go(Goal::before(tick), Some(left), most).unwrap();
                    left = went.left.min(0.4);
                    if went.reached {
                        break;
                    }
                }
                if k < 6 {
                    let from = run.belt().heavies();
                    let (there, _) = from.all_at(time(tick - from.tick)).unwrap();
                    let deed = whole_deed(k, |id| *there.get(id).unwrap(), there.sun);
                    run.act_at(tick, deed).unwrap();
                }
            }
        };
        on(&mut run, 0);
        let end = (state(&run), run.encode().unwrap());
        assert_eq!(first.get_or_insert(end.clone()), &end, "frames of {seed}");
        // Back to before a deed, and again by hand.
        walk(&mut run, Goal::before(THEN[4]), 57);
        on(&mut run, 4);
        assert_eq!((state(&run), run.encode().unwrap()), end);
        // Undone, and done again.
        walk(&mut run, Goal::before(THEN[2] + 5000), 57);
        let (was, mark) = (state(&run), run.mark());
        let tick = run.belt().heavies().tick + 77;
        run.act_at(tick, Deed::Add(a_star(101, 1.0))).unwrap();
        run.go(Goal::before(tick + 40_000), None, 1000).unwrap();
        if !run.return_to(&mark) {
            continue;
        }
        while !run.seek(mark.goal(), 60).unwrap().reached {}
        assert_eq!(state(&run), was);
        walk(&mut run, Goal::ON, 1000);
        assert_eq!((state(&run), run.encode().unwrap()), end);
    }
    let (record, last) = Record::decode(&first.unwrap().1).unwrap();
    let mut again = open(ctx, &parts, record, Some(last), 0, false);
    while again.is_behind() {
        again.go(Goal::ON, None, 101).unwrap();
    }
    assert_eq!(again.ended_the_same(), Some(true));
}

/// A star that is thrown into the Sun leaves everything else on its way round: for four
/// years, which are four seconds of play, no asteroid is lost and none flies off, and the
/// outer planets stay about where they were. In an earlier version all of them were gone
/// from the picture.
#[test]
fn a_star_in_the_sun_leaves_the_rest_in_place() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let begin = whole_on(5, 20_000, HORIZONS_DAY);
    let parts = vec![block(&begin, 0)];
    let record = Record::new(begin.clone(), here()).unwrap();
    let mut run = open(ctx, &parts, record, None, 1, true);
    let outer = [World::Jupiter, World::Saturn, World::Uranus, World::Neptune];
    // How far from the Sun, and the energy of the way about it: below 0 it comes back.
    let about = |r: Vec3, v: Vec3, gm: f64| (r.norm(), v.norm().powi(2) / 2.0 - gm / r.norm());
    let all = |run: &CardRun| {
        let h = run.belt().heavies();
        let (now, before) = moment::<f64>(h.sun(), h.dt(), &h.moons.list, run.belt().belt().before);
        let read = run.belt().read();
        assert!(read.iter().all(|a| !a.lost()));
        let one = |a: &Asteroid| {
            let (r, v) = a.state(before, &now);
            about(r, v, h.sun())
        };
        let (there, _) = h.all_at(0.0).unwrap();
        let far = outer.map(|w| {
            let b = there.get(w.id()).unwrap();
            about(b.r, b.v, h.sun())
        });
        (h.sun(), read.iter().map(one).collect::<Vec<_>>(), far)
    };
    let year = cosmos_reference::whole::ticks(std::f64::consts::TAU / AU.powf(1.5));
    let first = all(&run);
    run.act_at(
        run.belt().heavies().tick + 1,
        Deed::Add(Body {
            r: Vec3::new(1.5 / AU, 0.3 / AU, 0.2 / AU),
            v: Vec3::ZERO,
            ..a_star(100, 0.5)
        }),
    )
    .unwrap();
    for years in 1..=5 {
        while !run
            .go(Goal::before(years * year), None, 200)
            .unwrap()
            .reached
        {}
        let (sun, now, far) = all(&run);
        assert!(
            (sun - 1.5).abs() < 1e-9,
            "the star is not in the Sun: {sun}"
        );
        let away = now.iter().filter(|a| a.1 >= 0.0).count();
        let mut there: Vec<_> = now.iter().map(|a| a.0 * AU).collect();
        there.sort_by(f64::total_cmp);
        let mut then: Vec<_> = first.1.iter().map(|a| a.0 * AU).collect();
        then.sort_by(f64::total_cmp);
        let mid = |x: &[f64]| x[x.len() / 2];
        println!(
            "year {years}: {away} fly off, half within {:.2} au ({:.2}), outer {:.1?}",
            mid(&there),
            mid(&then),
            far.map(|f| f.0 * AU)
        );
        assert!(away < now.len() / 200, "{away} fly off");
        assert!((0.5..1.5).contains(&(mid(&there) / mid(&then))));
        for (a, b) in far.iter().zip(&first.2) {
            assert!(a.1 < 0.0 && (0.5..1.5).contains(&(a.0 / b.0)));
        }
    }
}

/// Those that go to the card piece by piece are the same to the bit, wherever the last
/// piece ends.
#[test]
fn a_block_in_pieces_is_the_same_belt() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let begin = start(5, 1_000_000);
    let all = block(&begin, 0);
    assert!(all.len() > 2 << 17);
    for n in [1, 1 << 17, (1 << 17) + 1, all.len()] {
        let [mut whole, mut pieces] = [(); 2].map(|()| CardBelt::new(ctx, &begin));
        whole.add(&all[..n]);
        pieces.put(Block::new(&ctx.client, &all[..n]));
        assert_eq!(pieces.hash(), whole.hash(), "{n}");
    }
}
