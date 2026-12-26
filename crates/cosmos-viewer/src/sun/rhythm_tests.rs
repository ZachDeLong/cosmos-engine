use super::*;

fn star(activity: Activity, seed: i32) -> Star {
    Star {
        seed,
        ..Star::sun_in(activity)
    }
}

/// The side that one sees.
fn is_seen(e: &Event) -> bool {
    e.at.dot(place(FACE, 0.0)) > 0.0
}

const DAY: f64 = 1440.0;

/// The same star and minute give the same flares, in whatever order and pieces one asks for
/// them.
#[test]
fn the_same_minute_is_the_same_sun() {
    let star = star(Activity::Very, 1);
    let whole = list(&star, 0.0, 3.0 * DAY);
    assert!(whole.len() > 100, "{}", whole.len());
    let mut pieces = vec![];
    let mut from = 3.0 * DAY;
    while from > 0.0 {
        let to = from;
        from = (from - 77.7).max(0.0);
        let mut one = list(&star, from, to);
        one.append(&mut pieces);
        pieces = one;
    }
    assert!(whole == pieces);
    let other = list(&super::super::Star { seed: 2, ..star }, 0.0, 3.0 * DAY);
    assert!(whole[0] != other[0]);
}

/// When the surface of the Sun starts over its flares go on: nothing comes a second time, one
/// that is under way goes on over the seam, forwards and back, and after years there are as
/// many as at first.
#[test]
fn the_list_does_not_come_again() {
    let star = star(Activity::Very, 1);
    let far = 40;
    let mut many = vec![];
    let mut classes = std::collections::HashSet::new();
    let mut all = 0;
    for k in 0..far {
        let from = f64::from(k) * AGE;
        let some = list(&star, from, from + AGE);
        many.push(some.iter().filter(|e| e.class > 1e-6 && e.flares).count() as f64);
        all += some.len();
        classes.extend(
            some.iter()
                .map(|e| (e.class.to_bits(), e.group, (e.start - from) as i64)),
        );
    }
    assert!(classes.len() == all, "{} of {all} are new", classes.len());
    let mean = |m: &[f64]| m.iter().sum::<f64>() / m.len() as f64;
    let (first, last) = (mean(&many[..20]), mean(&many[20..]));
    eprintln!("class C and more in 25 days: {first:.0} at first, {last:.0} a year later");
    assert!((last / first - 1.0).abs() < 0.12, "{first}, {last}");
    // Over the seams, in one piece and in many, from both sides.
    for seam in [-1.0, 0.0, 1.0, 2.0, 144.0].map(|k| k * AGE) {
        let whole = list(&star, seam - 500.0, seam + 500.0);
        let mut pieces = vec![];
        for k in (-10..10).rev() {
            let from = seam + f64::from(k) * 50.0;
            pieces.splice(0..0, list(&star, from, from + 50.0));
        }
        assert!(
            whole == pieces && whole.len() > 50,
            "at {seam}: {}",
            whole.len()
        );
        // The light of all that is under way.
        let mut known = Known::default();
        let mut light = |m: f64| -> f64 {
            let all = known.around(&star, m).iter();
            all.map(|e| e.power() * e.curve.at(m - e.start)).sum()
        };
        let there: Vec<f64> = (-600..600)
            .map(|k| light(seam + f64::from(k) / 60.0))
            .collect();
        let back: Vec<f64> = (-600..600)
            .rev()
            .map(|k| light(seam + f64::from(k) / 60.0))
            .collect();
        assert!(
            there.iter().eq(back.iter().rev()),
            "another way back at {seam}"
        );
        assert!(
            there.windows(2).all(|w| (w[1] - w[0]).abs() < 0.05),
            "a jump at {seam}"
        );
        assert!(
            there.iter().any(|l| *l > 0.05),
            "nothing is under way at {seam}"
        );
    }
}

/// As many, as large and as often with an eruption as was measured
/// (research/notes/sun-rhythm.md).
#[test]
fn there_are_as_many_as_measured() {
    let mut many = vec![];
    for (activity, c, m) in [
        (Activity::Quiet, 0.06..0.10, 0.0..0.03),
        (Activity::Usual, 8.0..12.0, 0.6..1.3),
        // 32 of class M or more in seven days.
        (Activity::Very, 40.0..60.0, 3.6..5.6),
    ] {
        let seeds = if activity == Activity::Quiet { 400 } else { 40 };
        let mut all = vec![];
        for seed in 0..seeds {
            all.extend(
                list(&star(activity, seed), 0.0, AGE)
                    .into_iter()
                    .filter(is_seen),
            );
        }
        let days = f64::from(seeds) * AGE / DAY;
        let over = |least: f64| {
            let some = all.iter().filter(|e| e.flares && e.class >= least);
            some.count() as f64 / days
        };
        eprintln!(
            "{activity:?}: C {:.2}, M {:.2}, X {:.3} a day",
            over(1e-6),
            over(1e-5),
            over(1e-4)
        );
        assert!(c.contains(&over(1e-6)), "{activity:?}: {}", over(1e-6));
        assert!(m.contains(&over(1e-5)), "{activity:?}: {}", over(1e-5));
        many = all;
    }
    // How many of them throw gas off.
    for (from, to, share) in [
        // From C3 on: smaller ones are missing from the lists.
        (3e-6, 1e-5, 0.08..0.20),
        (1e-5, 1e-4, 0.50..0.71),
        (1e-4, 1.0, 0.8..1.0),
    ] {
        let some: Vec<_> = (many.iter())
            .filter(|e| e.flares && (from..to).contains(&e.class))
            .collect();
        let gone = some
            .iter()
            .filter(|e| e.erupts == Some(Kind::Leaves))
            .count();
        let of = gone as f64 / some.len() as f64;
        eprintln!(
            "{} to {}: {of:.2} of {} throw gas off",
            class_name(from),
            class_name(to),
            some.len()
        );
        assert!(share.contains(&of), "{of} of class {}", class_name(from));
    }
}

/// They come in crowds with calm between them: half of the waits for the next flare of class
/// C in the same group are shorter than some hours, and one in six is longer than half a day.
#[test]
fn there_is_calm_and_there_are_crowds() {
    let mut waits = vec![];
    for seed in 0..20 {
        let star = star(Activity::Very, seed);
        let all = list(&star, 0.0, AGE);
        let groups = star.spots.last().unwrap().group + 1;
        for g in 0..groups {
            let own = all
                .iter()
                .filter(|e| e.group == g && e.flares && e.class > 2e-6);
            let own: Vec<f64> = own.map(|e| e.start / 60.0).collect();
            // Regions that flare several times a day, as those that were counted.
            if (75..180).contains(&own.len()) {
                waits.extend(own.windows(2).map(|w| w[1] - w[0]));
            }
        }
    }
    waits.sort_by(f64::total_cmp);
    let share = |f: &dyn Fn(f64) -> bool| {
        waits.iter().filter(|w| f(**w)).count() as f64 / waits.len() as f64
    };
    let (middle, short, long) = (
        waits[waits.len() / 2],
        share(&|w| w < 2.0),
        share(&|w| w > 12.0),
    );
    eprintln!(
        "waits: middle {middle:.1} h, under 2 h {short:.2}, over 12 h {long:.2}, of {}",
        waits.len()
    );
    assert!((2.0..5.0).contains(&middle), "{middle}");
    assert!((0.22..0.48).contains(&short), "{short}");
    assert!((0.08..0.26).contains(&long), "{long}");
}

/// The light of a flare starts at nothing, goes up faster than down, is at half when it says
/// so, ends at nothing, and never jumps.
#[test]
fn the_light_of_a_flare_has_no_jump() {
    for e in list(&star(Activity::Very, 3), 0.0, DAY) {
        let c = e.curve;
        assert!(c.at(0.0) == 0.0 && c.at(c.lasts()) == 0.0);
        assert!((c.at(c.rise) - 1.0).abs() < 1e-9, "{c:?}");
        let half = c.at(c.rise + c.half);
        assert!((0.4..0.6).contains(&half), "{c:?}: {half}");
        let mut last = 0.0;
        for k in 0..(c.lasts() * 60.0) as i32 {
            let now = c.at(f64::from(k) / 60.0);
            assert!(
                (0.0..=1.0).contains(&now) && (now - last).abs() < 0.02,
                "{c:?} at {k}"
            );
            last = now;
        }
    }
}

/// There is never a third rope, and one that lifts off lies where the spots are.
#[test]
fn ropes_have_room() {
    for seed in 0..5 {
        let star = star(Activity::Very, seed);
        let all = list(&star, 0.0, AGE);
        let ropes: Vec<&Event> = all.iter().filter(|e| e.erupts.is_some()).collect();
        assert!(ropes.len() > 50, "{}", ropes.len());
        for w in ropes.windows(3) {
            assert!(w[2].start - w[0].start >= 75.0, "{w:?}");
        }
        for e in &all {
            let near = |s: &Spot| s.at.normalize().distance(e.at) * star.radius;
            let near = star.spots.iter().map(near).fold(f64::MAX, f64::min);
            assert!(
                near < if e.flares { 90.0 } else { 260.0 },
                "{near} Mm: {e:?}"
            );
            assert!((e.at.length() - 1.0).abs() < 1e-9 && e.along.dot(e.at).abs() < 1e-9);
        }
    }
}
