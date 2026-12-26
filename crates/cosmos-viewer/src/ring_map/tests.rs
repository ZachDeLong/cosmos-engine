//! Today's ring against what is known of it, and the map against sums by hand.

use super::*;
use crate::render::ring_draw::FILE;

fn ring() -> Today {
    Today::decode(FILE).expect("a ring")
}

/// Where the thickness passes `level` last before `to` or first after `from`.
fn edge(at: impl Fn(f64) -> f64, from: f64, to: f64, level: f64) -> f64 {
    let step = 0.25f64.copysign(to - from);
    let (mut r, start) = (from, at(from) > level);
    while (at(r) > level) == start {
        r += step;
        assert!((r - from).abs() < (to - from).abs(), "no edge from {from}");
    }
    r
}

/// The edges and gaps of the ring in kilometres, by the table of the Ring-Moon
/// Systems Node (<https://pds-rings.seti.org/saturn/saturn_tables.html>, read on 23
/// December 2026), and how far off they may be: some of them are not round, and
/// some rise slowly.
const EDGES: [(&str, f64, f64, f64); 9] = [
    ("B ring, inner edge", 91_800.0, 91_975.0, 15.0),
    ("Cassini Division, inner edge", 117_300.0, 117_570.0, 80.0),
    ("Cassini Division, outer edge", 121_800.0, 122_050.0, 40.0),
    ("Encke gap, inner edge", 133_300.0, 133_423.0, 4.0),
    ("Encke gap, outer edge", 133_620.0, 133_745.0, 4.0),
    ("Keeler gap, inner edge", 136_470.0, 136_487.0, 6.0),
    ("Keeler gap, outer edge", 136_505.0, 136_522.0, 6.0),
    ("A ring, outer edge", 136_700.0, 136_770.0, 15.0),
    ("Maxwell gap, inner edge", 87_250.0, 87_343.0, 12.0),
];

#[test]
fn gaps_are_where_they_were_measured() {
    let ring = ring();
    for (name, from, is, most) in EDGES {
        let level = match name {
            "B ring, inner edge" => 0.33,
            "Cassini Division, outer edge" => 0.45,
            "Maxwell gap, inner edge" => 0.04,
            _ => 0.2,
        };
        let r = edge(|r| ring.ice_at(r), from, from + 700.0, level);
        println!("{name}: {r:.0} km, {is:.0} in the books");
        assert!((r - is).abs() < most, "{name}: {r}");
    }
    // Nothing in the gaps, and nothing outside.
    for r in [
        133_500.0, 133_700.0, 136_505.0, 117_700.0, 137_500.0, 139_000.0,
    ] {
        assert!(ring.ice_at(r) < 1e-3, "{r}");
    }
    assert!(ring.ice_at(105_000.0) > 3.0 && ring.ice_at(128_000.0) > 0.4);
    assert!((0.03..0.2).contains(&ring.ice_at(83_000.0)));
}

/// The map for the card has them too, as well as its places of 12 km can.
#[test]
fn the_map_has_the_same_gaps() {
    let map = Ice::today(&ring());
    let step = (TO - FROM) / map.wide as f64;
    let at = |r: f64| map.tau[((r - FROM) / step) as usize] as f64;
    for (name, from, is, most) in &EDGES[..5] {
        let level = if name.starts_with("Cassini Division, o") {
            0.45
        } else {
            0.25
        };
        let r = edge(at, *from, from + 700.0, level);
        assert!((r - is).abs() < most + 1.1 * step, "{name}: {r}");
    }
    assert!(map.tau[0] == 0.0 && *map.tau.last().unwrap() == 0.0);
}

#[test]
fn a_damaged_ring_is_refused() {
    let good = FILE.to_vec();
    assert_eq!(ring().encode(), good);
    for k in [0, 9, good.len() / 2, good.len() - 1] {
        let mut bad = good.clone();
        bad[k] ^= 4;
        assert!(Today::decode(&bad).is_err(), "{k}");
    }
    assert!(Today::decode(&good[..good.len() - 2]).is_err());
    assert!(Today::decode(&[]).is_err());
}

/// Both formulas against the light of many thin layers, each of which throws back
/// a little and lets the rest through.
#[test]
fn the_formulas_are_what_thin_layers_do() {
    const N: usize = 40_000;
    for tau in [0.01, 0.1, 0.7, 3.0] {
        for (sun, eye) in [(0.14, 0.4), (0.4, 0.14), (0.3, 0.3), (0.02, 0.9)] {
            let layer = tau / N as f64;
            let (mut up, mut down) = (0.0, 0.0);
            for k in 0..N {
                let above = (k as f64 + 0.5) * layer;
                // A thin layer in full light gives a quarter of its thickness over
                // the sine of the eye's height.
                let gives = 0.25 * layer / eye * (-above / sun).exp();
                up += gives * (-above / eye).exp();
                down += gives * (-(tau - above) / eye).exp();
            }
            let close = |a: f64, b: f64| (a - b).abs() < 1e-3 * b + 1e-12;
            assert!(close(lit(tau, sun, eye), up), "{tau} {sun} {eye}");
            assert!(close(dark(tau, sun, eye), down), "{tau} {sun} {eye}");
        }
    }
    assert!((phase(LIT.2) - 1.0).abs() < 1e-4);
    assert!(phase(0.0) > 3.0 && phase(180.0) == 0.0);
}

/// Smaller sizes let as much light through on the whole.
#[test]
fn smaller_sizes_are_as_open() {
    let first = Ice::today(&ring());
    let open = |m: &Ice, mu: f64| {
        let all = m.tau.iter().map(|t| through(*t as f64, mu));
        all.sum::<f64>() / m.tau.len() as f64
    };
    let mut map = first.clone();
    while let Some(next) = map.smaller() {
        map = next;
        assert!((open(&map, 0.3) - open(&first, 0.3)).abs() < 1e-3);
        if map.wide >= 64 {
            // From other heights it is as good as that.
            for mu in [0.15, 0.6] {
                assert!((open(&map, mu) - open(&first, mu)).abs() < 0.02, "{mu}");
            }
        }
    }
    assert_eq!((map.wide, map.round), (1, 1));
}

/// Particles that are spread as today's ring is give today's ring, in a map of
/// distances and angles.
#[test]
fn particles_fill_the_map() {
    let ring = ring();
    let (wide, round) = (2_048u32, 64u32);
    let step = (TO - FROM) / wide as f64;
    let hides = 0.5;
    let count: Vec<u32> = (0..wide * round)
        .map(|k| {
            let r = Ice::middle((k % wide) as usize, wide);
            let area = std::f64::consts::TAU / round as f64 * r * step;
            (ring.ice_at(r) * area / hides).round() as u32
        })
        .collect();
    let map = Ice::counted(wide, round, TO, &count, hides).expect("a map");
    for (k, tau) in map.tau.iter().enumerate() {
        let is = ring.ice_at(Ice::middle(k % wide as usize, wide));
        assert!((*tau as f64 - is).abs() < 1e-4, "{k}: {tau} {is}");
    }
    let half = map.smaller().unwrap();
    assert_eq!((half.wide, half.round, half.tau.len()), (1_024, 32, 32_768));
    assert!(Ice::counted(wide, round, TO, &count[1..], hides).is_err());
    assert!(Ice::counted(100_000, 1, TO, &vec![0; 100_000], hides).is_err());
}

/// The filled map between its places: as filled at their middles, straight in between,
/// round and round, and nothing beyond its ends.
#[test]
fn a_place_on_a_map_is_read_as_it_was_filled() {
    let (wide, round) = (64u32, 16u32);
    let fill = |k: u32| (k % wide) as f32 + 100.0 * (k / wide) as f32;
    let ice = Ice {
        wide,
        round,
        to: crate::render::ring_map::TO,
        tau: (0..wide * round).map(fill).collect(),
    };
    let turn = |y: f64| (y + 0.5) / round as f64 * std::f64::consts::TAU;
    let km = |x: f64| FROM + (x + 0.5) * (TO - FROM) / wide as f64;
    for (x, y, is) in [
        (0.0, 0.0, 0.0),
        (63.0, 15.0, 1563.0),
        (10.5, 3.0, 310.5),
        (10.0, 3.25, 335.0),
        // Between the last angle and the first.
        (5.0, 15.5, 755.0),
        (5.0, -0.5, 755.0),
        (5.0, 19.0, 305.0),
        (-0.4, 2.0, 200.0),
    ] {
        let at = ice.at(km(x), turn(y));
        assert!((at - is).abs() < 1e-3, "{x}, {y}: {at} for {is}");
    }
    for (r, a) in [
        (FROM - 1.0, 0.0),
        (TO + 1.0, 0.0),
        (f64::NAN, 0.0),
        (9e4, f64::NAN),
    ] {
        assert_eq!(ice.at(r, a), 0.0);
    }
}

/// What has splashed off a moon counts for ten. It goes from the ring's own ice, of which it
/// leaves as much as there was, but for the share that it hides itself.
#[test]
fn splashed_ice_is_told_from_the_rings_own() {
    let size = (2048u32, 1024u32);
    let w = size.0 as usize;
    let step = (THROWN_TO - FROM) / size.0 as f64;
    let mut dice = 3u64;
    let mut poisson = move |mean: f64| {
        let (end, mut left, mut n) = ((-mean).exp(), 1.0, 0u32);
        loop {
            dice = dice
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            left *= (dice >> 11) as f64 / (1u64 << 53) as f64;
            if left <= end {
                return n;
            }
            n += 1;
        }
    };
    // Four particles in each place of the ring, with a gap, and splashed ones over a quarter
    // of all angles.
    let hides = 20_000.0;
    let ring =
        |km: f64| (100_000.0..120_000.0).contains(&km) || (125_000.0..135_000.0).contains(&km);
    let laid = |km: f64| {
        let along = km * std::f64::consts::TAU / size.1 as f64;
        if ring(km) {
            4.0 * hides / (step * along)
        } else {
            0.0
        }
    };
    let km = |x: usize| FROM + (x as f64 + 0.5) * step;
    let count: Vec<u32> = (0..w * size.1 as usize)
        .map(|k| {
            let own = if ring(km(k % w)) { poisson(4.0) } else { 0 };
            let hit = if k / w < 256 && km(k % w) < 135_000.0 {
                poisson(1.0)
            } else {
                0
            };
            own + 10 * hit
        })
        .collect();
    let one = one_each(size, &count, hides, laid);
    let mean = |from: f64, to: f64, rows: std::ops::Range<usize>| {
        let on = |k: &usize| rows.contains(&(k / w)) && (from..to).contains(&km(k % w));
        let some: Vec<u32> = (0..count.len()).filter(on).map(|k| one[k]).collect();
        some.iter().sum::<u32>() as f64 / some.len() as f64
    };
    let (still, under, gap) = (
        mean(101_000.0, 119_000.0, 300..1000),
        mean(101_000.0, 119_000.0, 10..240),
        mean(121_000.0, 124_000.0, 10..240),
    );
    println!("{still:.2} where nothing flies, {under:.2} under what flies, {gap:.3} in the gap");
    assert!((still - 4.0).abs() < 0.1, "{still}");
    assert!((under - 4.0).abs() < 0.6, "{under}");
    assert!((gap - SPRAY as f64).abs() < 0.08, "{gap}");
}

/// A particle far outside the ring is a soft patch in the map, with no edges to be seen, and
/// hides as much as the shader has a particle hide that flies there. In the ring it is only drawn out along it.
#[test]
fn a_particle_outside_the_ring_is_a_soft_patch() {
    let (wide, round) = (2048u32, 2048u32);
    let (w, r) = (wide as usize, round as usize);
    let step = (THROWN_TO - FROM) / wide as f64;
    let hides = 1_500.0;
    // Across the place where the angles begin.
    let one = |km: f64| {
        let mut count = vec![0u32; w * r];
        count[3 * w + ((km - FROM) / step) as usize] = 1;
        Ice::evened((wide, round), &count, hides, |_| 0.0).unwrap()
    };
    let area = |ice: &Ice| {
        let along = |x: usize| (FROM + (x as f64 + 0.5) * step) * std::f64::consts::TAU / r as f64;
        let all = ice.tau.iter().enumerate();
        all.map(|(k, t)| *t as f64 * along(k % w) * step)
            .sum::<f64>()
    };
    let far = one(210_000.0);
    let most = far.tau.iter().copied().fold(0.0, f32::max);
    let mut jump = 0.0f32;
    for y in 0..r {
        for x in 0..w - 1 {
            let t = far.tau[y * w + x];
            for next in [far.tau[y * w + x + 1], far.tau[(y + 1) % r * w + x]] {
                jump = jump.max((t - next).abs() / most);
            }
        }
    }
    assert!(jump < 0.15, "{jump}");
    let due = hides * SPRAY as f64;
    assert!((area(&far) / due - 1.0).abs() < 0.02, "{}", area(&far));
    let near = one(130_000.0);
    let columns = (0..w).filter(|x| (0..r).any(|y| near.tau[y * w + x] > 0.0));
    assert_eq!(columns.count(), 1);
}
