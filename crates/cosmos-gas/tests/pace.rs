//! Work that is shared out over many pictures is the same work. Needs a card.

use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, TICKS};
use cosmos_gas::pace::{Costs, PARTS, Pace, Seen, spared};
use cosmos_gas::throw::Throw;

/// A star falls to the hole: once round by round, once in small parts that end anywhere in
/// a round.
#[test]
fn a_round_may_be_done_in_parts() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, 8_000);
    let star = throw.placed(&calm);
    let gas = Gas::new(&card, &star, throw.law());
    let until = 20.0;
    gas.until(&card, until, 16);
    let one = gas.now(&card);

    let gas = Gas::new(&card, &star, throw.law());
    let ticks = (one.time / f64::from(throw.law().longest) * f64::from(TICKS)).round() as u32;
    let costs = [10, 125, 2, 10, 3];
    let (mut parts, mut within) = (0, 0);
    loop {
        let mut encoder = card.device.create_command_encoder(&Default::default());
        gas.work(
            &card.queue,
            &mut encoder,
            100 + parts % 700,
            costs,
            ticks,
            3,
        );
        card.queue.submit([encoder.finish()]);
        parts += 1;
        let read = card.read(&[&gas.clock, &gas.plan]);
        let clock: &[u32] = bytemuck::cast_slice(&read[0]);
        let plan: &[u32] = bytemuck::cast_slice(&read[1]);
        within += u32::from(plan[Gas::PLAN] != 0);
        if plan[Gas::PLAN] == 0 && clock[0] >= ticks {
            break;
        }
        assert!(parts < 20_000, "it does not get on: {clock:?} {plan:?}");
    }
    let two = gas.now(&card);
    println!(
        "{parts} parts, {within} ended within a round; {} and {}",
        one.time, two.time
    );
    assert!(within > parts / 4);
    assert_eq!(two.full, 0);
    // The rounds are not the same ones at the very end, so compare at the same moment.
    let late = (two.time - one.time) as f32;
    let mut off: Vec<f32> = (0..star.place.len())
        .map(|i| {
            let there = one.place[i].truncate() + one.speed[i].truncate() * late;
            there.distance(two.place[i].truncate()) / throw.radius() as f32
        })
        .collect();
    off.sort_by(f32::total_cmp);
    let (half, most) = (off[off.len() / 2], off[off.len() - 1]);
    println!("half of the pieces are within {half:.2e} radii, all within {most:.2e}");
    assert!(half < 1e-3 && most < 0.05);
}

/// A card on which everything costs something else than guessed, and some pictures are
/// held up: after 300 pictures what one takes is known to a tenth or half a millisecond.
#[test]
fn it_learns_what_the_card_needs() {
    let mut costs = Costs::new(4_700);
    let right: [f64; PARTS] =
        std::array::from_fn(|k| costs.guess[k] * [2.0, 0.6, 1.7, 0.5, 1.4, 2.5][k]);
    let mut state = 7u32;
    let mut some = |most: f64| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state >> 8) / f64::from(1 << 24) * most
    };
    let mut worst = 0.0f64;
    for picture in 0..400 {
        let did = [
            1.0,
            some(5.0).floor(),
            some(1.3).floor(),
            some(3e3),
            0.0,
            some(3e3),
        ];
        let took: f64 = did.iter().zip(&right).map(|(a, b)| a * b).sum();
        if picture > 300 {
            worst = worst.max((costs.of(&did) - took).abs() / (0.1 * took).max(0.5));
        }
        let held_up = if picture % 50 == 0 { 20.0 } else { 0.0 };
        costs.learn(&did, took * (0.95 + some(0.1)) + held_up);
    }
    println!("off by {worst:.2} of what is allowed");
    assert!(worst < 1.0);
    // Nothing was ever pulled: that stays as guessed.
    assert!((costs.now[4] / costs.guess[4] - 1.0).abs() < 1e-6);
}

/// While the stream of a torn star begins to run into itself nearly all of its gas may take the
/// longest step there is (research/notes/star-speed.md). Here so many bunches end a step in a
/// unit of time as would if each took one a third as long. When woken pieces woke their neighbours
/// in turn it was five times as many.
#[test]
fn short_steps_do_not_spread() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, 40_000);
    let mut gas = Gas::new(&card, &throw.placed(&calm), throw.law());
    gas.until(&card, throw.weightless(), 16);
    gas.set(
        &card.queue,
        Law {
            pull: 0.0,
            ..gas.law
        },
    );
    let now = |until: f64| -> u32 {
        let ticks = (until / f64::from(gas.law.longest) * f64::from(TICKS)) as u32;
        loop {
            let mut encoder = card.device.create_command_encoder(&Default::default());
            gas.work(&card.queue, &mut encoder, 1 << 24, [1; 5], ticks, 16);
            card.queue.submit([encoder.finish()]);
            let read = card.read(&[&gas.clock, &gas.plan]);
            let clock: &[u32] = bytemuck::cast_slice(&read[0]);
            let plan: &[u32] = bytemuck::cast_slice(&read[1]);
            assert_eq!(clock[4..8], [0; 4]);
            if plan[Gas::PLAN] == 0 && clock[0] >= ticks {
                return plan[Gas::PLAN + 7];
            }
        }
    };
    let (from, long) = (2_100.0, 20.0);
    let first = now(from);
    let did = f64::from(now(from + long) - first) / long;
    let least = f64::from(gas.bunches()) / f64::from(gas.law.longest);
    println!("{did:.0} bunches end a step in a unit of time, {least:.0} at the least");
    assert!(did < 3.0 * least, "{did:.0} for {least:.0}");
}

/// What the card's clock says of a picture is about that picture. On AMD's graphics the
/// times that were asked for in the commands that take them came from a picture before, and
/// the pace went by those.
#[test]
fn times_are_of_their_own_picture() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, 20_000);
    let gas = Gas::new(&card, &throw.placed(&calm), throw.law());
    let mut pace = Pace::new(&card, 10.0);
    pace.waits = true;
    let mut all = vec![];
    for k in 0..24 {
        let much = [1, 1, 12, 1, 12, 12][k % 6];
        let mut encoder = pace.begin(&card);
        gas.boxes(&mut encoder);
        gas.sort(&mut encoder);
        gas.rounds(&mut encoder.begin_compute_pass(&Default::default()), much);
        pace.gas(&card, &mut encoder, &gas, None);
        pace.end(&card, encoder, &gas);
        all.push((much, pace.last.gas));
    }
    println!("{all:.2?}");
    // The first ones may be slow because everything is new.
    let of = |much: u32| (all[6..].iter()).filter(move |a| a.0 == much).map(|a| a.1);
    let (little, much) = (of(1).fold(0.0, f64::max), of(12).fold(f64::MAX, f64::min));
    assert!(
        much > 2.0 * little,
        "{little} ms for one round, {much} for twelve"
    );
}

/// A card that nothing is known of yet gets no more than it can do in the time there is. With
/// the numbers of an RTX the first pictures on built-in graphics took over 0.2 s.
#[test]
fn the_first_pictures_are_in_time() {
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, 30_000);
    let gas = Gas::new(&card, &throw.placed(&calm), throw.law());
    // So that all kernels are there.
    gas.until(&card, 0.01, 4);
    let budget = if card.is_built_in() { 75.0 } else { 11.5 };
    let mut pace = Pace::new(&card, budget);
    pace.waits = true;
    let mut all = vec![];
    for _ in 0..8 {
        let mut encoder = pace.begin(&card);
        pace.gas(&card, &mut encoder, &gas, Some(400.0));
        pace.end(&card, encoder, &gas);
        all.push(pace.last.gas);
    }
    println!("{all:.1?} ms of {budget}");
    let most = all.into_iter().fold(0.0, f64::max);
    assert!(most < 1.5 * budget, "{most} ms");
}

/// As it was in a hit of the Moon: 2.06 ms for the gas, 0.86 of them for any picture.
#[test]
fn the_spare_comes_back_down() {
    let own = Seen {
        gas: 2.0,
        aimed: 2.06,
        fuel: 119_988,
        ..Seen::default()
    };
    let (mut spare, budget) = (4.6, 11.5);
    for _ in 0..600 {
        spare = spared(spare, &own, 1.2, budget);
    }
    assert!((spare - 1.6).abs() < 1e-6, "{spare}");
    // One that is late counts for 200, and one that had nothing to do for none.
    let late = Seen { gas: 9.0, ..own };
    assert!((spared(1.6, &late, 1.2, budget) - 2.595).abs() < 1e-9);
    let idle = Seen {
        fuel: 50_000,
        ..own
    };
    assert_eq!(spared(1.6, &idle, 1.2, budget), 1.6);
}
