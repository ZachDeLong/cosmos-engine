//! Runs of the known asteroids on the card (ADR-057): the same bits live,
//! replayed and after going back, also of those with a name, which take their
//! steps on the processor. With the real file if it is there, and always with one
//! made up for the test.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Last, Look, Record};
use cosmos_core::replay::Receipt;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt_run::{CardBelt, CardRun};
use cosmos_reference::belt::{AU, Asteroid, Moment, ellipse, made_up, years};
use cosmos_reference::belt_run::{Goal, Place, Stepper, heavies};
use cosmos_reference::known::{self, Known};
use cosmos_reference::planets::{UNIT_KM, radius_of, start_on};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// 23 December 2026.
const DAY: f64 = 2_461_397.5;

fn context() -> Option<(&'static GpuContext, MutexGuard<'static, ()>)> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());
    let turn = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    });
    Some((ctx.as_ref()?, turn))
}

/// Some named ones, by number: size in au, how oval, tilt, node, closest point
/// and place.
const NAMED: [(u32, f64, f64, [f64; 4]); 4] = [
    (1, 2.77, 0.08, [0.18, 1.4, 2.7, 0.3]),
    (4, 2.36, 0.09, [0.12, 1.8, 4.4, 5.8]),
    (433, 1.46, 0.22, [0.19, 5.3, 8.4, 2.0]),
    (90_377, 520.0, 0.85, [0.21, 2.5, 7.9, 7.8]),
];

fn sample(n: usize) -> Known {
    let around = start_on(0, 1, DAY).jupiter;
    let mut all: Vec<_> = made_up(8, n, around)
        .into_iter()
        .enumerate()
        .map(|(k, (r, v, _))| (None, (k % 50) as u8, r, v))
        .collect();
    for (number, a, e, angles) in NAMED {
        let (r, v) = ellipse(1.0, a / AU, e, angles);
        all.push((Some(number), 10, r, v));
    }
    Known::new(DAY, "a test", n as u64, &all).unwrap()
}

/// A run at the beginning of `record`.
fn open(ctx: &GpuContext, known: &Known, record: Record, last: Option<Last>) -> CardRun {
    let (all, named) = known.begin(record.start(), 3, &|| false).unwrap();
    let mut belt = CardBelt::new(ctx, record.start());
    belt.add(&all);
    belt.follow(&named);
    let mut run = CardRun::new(belt, record, last, Receipt::default(), 5);
    run.keep_every(20 * run.record().start().asteroids);
    run.begin().expect("the belt of the record");
    run
}

/// Where the run is, its asteroids, and the named ones to the last bit.
fn state(run: &CardRun) -> (Place, u64, Vec<(u32, [u64; 3])>) {
    let bodies = run.belt().heavies().moons.list.clone();
    let named = run.belt().named(0.0, &bodies);
    let bits = |v: Vec3| [v.x, v.y, v.z].map(f64::to_bits);
    let named = named.into_iter().map(|(n, r)| (n, bits(r))).collect();
    (run.place(), run.belt().hash(), named)
}

fn at(year: f64) -> u64 {
    (year / years(1)) as u64
}

/// A star is thrown in year 1, Saturn is moved in year 5, and the run goes to
/// year 9: short enough that the card rounds as it did (belt-replay.md).
fn check(ctx: &GpuContext, known: &Known) {
    let start = known.start(DAY + 40.3);
    let record = Record::new(start, Receipt::default()).unwrap();
    let mut live = open(ctx, known, record, None);
    let to = |run: &mut CardRun, year: f64, most: usize| {
        while !run.go(Goal::before(at(year)), None, most).unwrap().reached {}
    };
    to(&mut live, 1.0, 3);
    let star = Body {
        id: 100,
        look: Look::STAR,
        radius: radius_of(Look::STAR, 0.5),
        gm: 0.5,
        r: Vec3::new(-1.6, -1.4, 0.6),
        v: Vec3::new(1.2, 0.5, -0.4),
    };
    live.act(Deed::Add(star)).unwrap();
    let mut on_the_way = vec![];
    to(&mut live, 3.0, 5);
    on_the_way.push(state(&live));
    to(&mut live, 5.0, 40);
    let pulls = &live.belt().heavies().moons.list;
    let saturn = *pulls.iter().find(|m| m.id == 1).unwrap();
    let (r, v) = (saturn.r * 0.6, saturn.v);
    live.act(Deed::Move { id: 1, r, v }).unwrap();
    to(&mut live, 9.0, 11);
    let end = state(&live);
    assert_eq!(end.2.len(), known.count() - known.on_card());
    assert!(live.belt().read().iter().all(|a| !a.lost()));
    println!(
        "{} asteroids, {} steps, {:#018x}",
        known.count(),
        end.0.steps,
        end.1
    );

    // Back to year 3 and to the start, and to the end again.
    for year in [3.0, 0.0, 3.0] {
        let goal = Goal::before(at(year));
        assert!(live.back_to(goal));
        while !live.seek(goal, 7).unwrap().reached {}
        if year > 0.0 {
            assert_eq!(state(&live), on_the_way[0], "year {year}");
        }
        while !live.seek(Goal::ON, 1000).unwrap().reached {}
        assert_eq!(state(&live), end);
    }

    // And from its file.
    let bytes = live.encode().unwrap();
    drop(live);
    let (record, last) = Record::decode(&bytes).unwrap();
    assert_eq!(record.start().catalogue, Some(known.sum));
    let mut again = open(ctx, known, record, Some(last));
    while again.is_behind() {
        again.go(Goal::ON, None, 101).unwrap();
    }
    assert_eq!(state(&again), end, "replayed");
    assert_eq!(again.ended_the_same(), Some(true));
}

#[test]
fn a_run_of_known_asteroids_repeats_to_the_bit() {
    let Some((ctx, _turn)) = context() else {
        return;
    };
    check(ctx, &sample(60_000));
}

/// The same with every known one.
#[test]
fn the_real_belt_repeats_to_the_bit() {
    let Some((ctx, _turn)) = context() else {
        return;
    };
    let Some(path) = known::file() else {
        eprintln!("SKIP: no {}", known::FILE);
        return;
    };
    check(ctx, &Known::open(&path).unwrap());
}

/// Those with a name step on the processor and the others on the card, and both
/// are in one picture. So put the same ones into both, and throw a star.
#[test]
fn the_processor_and_the_card_agree() {
    let Some((ctx, _turn)) = context() else {
        return;
    };
    let start = start_on(0, 400, DAY);
    let h = heavies(&start);
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let all: Vec<_> = made_up(1, 400, start.jupiter);
    let card: Vec<_> = all
        .iter()
        .map(|&(r, v, _)| Asteroid::new(r, v, &now))
        .collect();
    let both: Vec<_> = (0..).zip(&all).map(|(k, &(r, v, _))| (k, r, v)).collect();
    let mut belt = CardBelt::new(ctx, &start);
    belt.add(&card);
    belt.follow(&both);
    let off = |belt: &CardBelt| {
        let h = belt.heavies();
        let now = Moment::<f64>::new(h.dt(), &h.moons.list);
        let named = belt.named(0.0, &h.moons.list);
        assert_eq!(named.len(), 400);
        let card = belt.read();
        let one =
            |(n, r): &(u32, Vec3)| (*r - card[*n as usize].state(0.0, &now).0).norm() * UNIT_KM;
        let mut off: Vec<f64> = named.iter().map(one).collect();
        off.sort_by(f64::total_cmp);
        (off[200], off[395])
    };
    assert!(off(&belt).1 < 100.0, "{:?}", off(&belt));
    belt.advance(60, None);
    let calm = off(&belt);
    belt.change(&Deed::Add(Body {
        id: 100,
        look: Look::NONE,
        radius: 0.0,
        gm: 0.5,
        r: Vec3::new(-1.6, -1.4, 0.6),
        v: Vec3::new(1.2, 0.5, -0.4),
    }));
    belt.advance(150, None);
    let passed = off(&belt);
    println!("km off, half and 99%: {calm:?} after 60 steps, {passed:?} after a star");
    assert!(calm.1 < 5000.0, "{calm:?}");
    assert!(passed.0 < 20_000.0, "{passed:?}");
}
