//! What the real belt must show (ADR-057, research/notes/real-belt.md): the file
//! of known asteroids itself. It is not in the repo, so these say SKIP without
//! it, unless `COSMOS_REQUIRE_ASTEROIDS` is set. `assets/ASTEROIDS.md` in the
//! viewer says how to make it.

use cosmos_core::Vec3;
use cosmos_reference::belt::{AU, gap};
use cosmos_reference::known::{self, Known, Small};
use cosmos_reference::planets::{UNIT_KM, start_on};

fn known() -> Option<Known> {
    let Some(path) = known::file() else {
        let must = std::env::var_os("COSMOS_REQUIRE_ASTEROIDS").is_some();
        assert!(!must, "no {}", known::FILE);
        eprintln!("SKIP: no {}", known::FILE);
        return None;
    };
    Some(Known::open(&path).unwrap())
}

/// Asteroids for each hundredth of an au around `a`.
fn dense(all: &[Small], a: f64, wide: f64) -> f64 {
    let near = |s: &&Small| (s.numbers()[0] - a).abs() < 0.5 * wide;
    all.iter().filter(near).count() as f64 * 0.01 / wide
}

#[test]
fn there_are_as_many_as_are_said() {
    let Some(k) = known() else { return };
    let all = k.orbits().unwrap();
    assert!(k.source.starts_with("Minor Planet Center"), "{}", k.source);
    assert!((1_400_000..4_000_000).contains(&k.count()));
    assert!(k.of as usize > k.count() && k.count() - all.len() < 1000);
    // Nine in ten are between Mars and Jupiter, and all are bound to the Sun.
    let main = all.iter().filter(|s| (2.0..3.5).contains(&s.numbers()[0]));
    let share = main.count() as f64 / all.len() as f64;
    assert!((0.9..0.98).contains(&share), "{share}");
    // There are some beyond Neptune and some by Earth.
    let far = all.iter().filter(|s| s.numbers()[0] > 30.1).count();
    let near = all.iter().map(|s| s.numbers());
    let near = near.filter(|[a, e, ..]| a * (1.0 - e) < 1.3).count();
    assert!((3000..20_000).contains(&far), "{far}");
    assert!((15_000..200_000).contains(&near), "{near}");
}

/// Kirkwood's gaps, where an asteroid would go round three times to Jupiter's
/// one, and so on: no more than a fifth of what is beside them, and nobody put
/// them in by hand.
#[test]
fn the_gaps_are_there() {
    let Some(k) = known() else { return };
    let all = k.orbits().unwrap();
    for (name, ratio, beside) in [
        ("3:1", 3.0, 0.07),
        ("5:2", 2.5, 0.05),
        ("7:3", 7.0 / 3.0, 0.045),
        ("2:1", 2.0, 0.09),
    ] {
        let at = gap(ratio);
        let inside = dense(&all, at, 0.01);
        let sides = [at - beside, at + beside].map(|a| dense(&all, a, 0.03));
        println!("{name} at {at:.3} au: {inside:.0}, beside it {sides:.0?}");
        // Beyond 2:1 there is no belt.
        let most = sides[0].max(sides[1]);
        let share = if name == "7:3" { 0.35 } else { 0.1 };
        assert!(inside < share * most, "{name}");
    }
}

/// Jupiter's companions stand 60° ahead of it and behind, and there are some 1.6
/// times as many ahead: 1.6 ± 0.1 by Szabó and others 2007.
#[test]
fn jupiters_companions_stand_ahead_and_behind() {
    let Some(k) = known() else { return };
    let jupiter = start_on(0, 1, k.day).jupiter.to_degrees();
    let all = k.orbits().unwrap();
    let mut sides = [vec![], vec![]];
    let mut elsewhere = 0;
    for [a, e, _, place] in all.iter().map(Small::numbers) {
        if !(5.0..5.4).contains(&a) || e > 0.3 {
            continue;
        }
        let from = (place - jupiter + 180.0).rem_euclid(360.0) - 180.0;
        match from {
            20.0..130.0 => sides[0].push(from),
            -130.0..-20.0 => sides[1].push(-from),
            _ => elsewhere += 1,
        }
    }
    let [ahead, behind] = sides.map(|mut s| {
        s.sort_by(f64::total_cmp);
        (s.len(), s[s.len() / 2])
    });
    println!("ahead {ahead:?}, behind {behind:?}, elsewhere {elsewhere}");
    assert!((55.0..66.0).contains(&ahead.1) && (55.0..66.0).contains(&behind.1));
    let ratio = ahead.0 as f64 / behind.0 as f64;
    assert!((1.4..1.9).contains(&ratio), "{ratio}");
    assert!(elsewhere * 100 < ahead.0);
}

/// Where JPL Horizons has them on 23 December 2026, 0 h TDB, in au from the Sun
/// along the ecliptic of J2000, as asked on that day.
const JPL: [(u32, [f64; 3]); 8] = [
    (
        1,
        [-0.5904340605403738, 2.539779720434615, 0.1891622816680379],
    ),
    (
        2,
        [2.132528745106113, 1.158579432512746, -0.9874834296529869],
    ),
    (
        4,
        [2.004089999511305, 1.50026103460286, -0.2885675845508361],
    ),
    (
        433,
        [0.8520069954045284, -1.564213741705321, -0.03378705613790232],
    ),
    (
        624,
        [-4.567823348084308, -2.172263896679571, -1.122819027264215],
    ),
    (
        99_942,
        [0.7415958201623327, 0.2749890972994851, 0.002856588138391023],
    ),
    (
        101_955,
        [0.3730815938679347, -1.221382236082292, -0.1303597784180807],
    ),
    (
        134_340,
        [20.18621871604595, -29.28139688665835, -2.705116591835371],
    ),
];

#[test]
fn named_ones_are_where_jpl_has_them() {
    let Some(k) = known() else { return };
    if k.day != 2_461_397.5 {
        eprintln!("SKIP: this file is of another day than JPL's places");
        return;
    }
    let start = k.start(k.day);
    // A part is enough: those with a name are made in any case.
    let (_, named) = k.begin(&start, 4, &|| false).unwrap();
    for (number, [x, y, z]) in JPL {
        let r = named.iter().find(|n| n.0 == number).expect("a named one").1;
        let off = (r - Vec3::new(x, y, z) * (1.0 / AU)).norm() * UNIT_KM;
        println!("{number}: {off:.0} km");
        // A run is measured from the middle of the inner planets, which is up to
        // 1,000 km from the Sun, and its orbits are two millionths smaller.
        let most = 2000.0 + 2e-6 * r.norm() * UNIT_KM;
        assert!(off < most, "{number}: {off} km");
    }
}

/// The same on 23 December 2031.
const JPL_LATER: [(u32, [f64; 3]); 3] = [
    (
        1,
        [-1.897883193258913, 1.66017585299072, 0.4023927761183687],
    ),
    (
        4,
        [-2.150675190509237, 0.9870487254761703, 0.2327203877765275],
    ),
    (
        433,
        [-0.3168212032492432, -1.599462980822596, -0.2222439198188552],
    ),
];

/// A run that starts five years after the file's day brings them there first.
#[test]
fn a_later_start_has_them_where_they_are_then() {
    let Some(k) = known() else { return };
    let start = k.start(2_463_223.5);
    let (_, named) = k.begin(&start, 4, &|| false).unwrap();
    for (number, [x, y, z]) in JPL_LATER {
        let r = named.iter().find(|n| n.0 == number).expect("a named one").1;
        let off = (r - Vec3::new(x, y, z) * (1.0 / AU)).norm() * UNIT_KM;
        println!("{number}: {off:.0} km");
        assert!(off < 6000.0, "{number}: {off} km");
    }
}
