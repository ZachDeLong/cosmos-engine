//! The laws of the gas against what they are derived from (research/notes/gas-true.md).
//! Two of them, and the last one, need a graphics card.

use cosmos_gas::card::Card;
use cosmos_gas::double::law::{softened, softened_wendland, spline, wendland};
use cosmos_gas::gas::{Fade, Gas, Law, Pieces, Quick};
use cosmos_gas::star::Star;
use cosmos_gas::throw::Throw;
use cosmos_gas::trial::{ETA, Tube, deep, deep_wendland, tube};
use glam::DVec3;
use std::f64::consts::PI;

/// A way to spread a piece, the pull that goes with it, and the depth of that pull.
type Shape = (fn(f64) -> (f64, f64), fn(f64) -> f64, fn(f64) -> f64);

/// Each piece holds all of its mass, its slope is the slope of its density, and its pull is
/// that of the mass within.
#[test]
fn a_piece_pulls_as_its_own_mass_does() {
    let both: [Shape; 2] = [
        (spline, softened, deep),
        (wendland, softened_wendland, deep_wendland),
    ];
    for (spread, pull, depth) in both {
        let steps = 200_000;
        let dq = 2.2 / f64::from(steps);
        let mut mass = 0.0;
        for k in 0..steps {
            let q = (f64::from(k) + 0.5) * dq;
            let (w, slope) = spread(q);
            let near = (spread(q + 1e-5).0 - spread(q - 1e-5).0) / 2e-5;
            assert!((slope - near).abs() < 1e-4, "slope at {q}");
            mass += 4.0 * PI * q * q * w * dq;
            let edge = q + 0.5 * dq;
            if k % 1000 == 999 {
                assert!((mass - pull(edge) * edge.powi(3)).abs() < 1e-7, "{edge}");
                let force = (depth(edge + 1e-5) - depth(edge - 1e-5)) / 2e-5;
                assert!((force - pull(edge) * edge).abs() < 1e-6, "{edge}");
            }
        }
        assert!((mass - 1.0).abs() < 1e-8);
    }
}

/// The exact tubes keep mass, impulse and energy over the shock.
#[test]
fn the_exact_tube_is_exact() {
    for (gamma, left, right) in [
        (5.0 / 3.0, [1.0, 0.0, 1.0], [0.125, 0.0, 0.1]),
        (1.4, [1.0, 0.0, 1000.0], [1.0, 0.0, 0.1]),
    ] {
        let tube = Tube::new(gamma, left, right);
        let s = tube.shock();
        let [r1, v1, p1] = tube.at(s * (1.0 - 1e-9));
        let [r0, v0, p0] = tube.at(s * (1.0 + 1e-9));
        let flow = |r: f64, v: f64, p: f64| {
            let e = p / (gamma - 1.0) + 0.5 * r * v * v;
            [r * (v - s), r * v * (v - s) + p, e * (v - s) + p * v]
        };
        for (a, b) in flow(r1, v1, p1).iter().zip(flow(r0, v0, p0)) {
            assert!((a - b).abs() < 1e-6 * a.abs().max(1.0), "{a} {b}");
        }
    }
}

/// With the quadrupoles of the boxes a star's pull on itself is right to a thousandth, and
/// what is left over in all is so little that the star hardly pushes itself away.
#[test]
fn a_star_does_not_push_itself() {
    let card = Card::new().expect("a graphics card");
    let pieces = Star::new().pieces(10_000, 1.0, 1.0, ETA.into());
    let law = Law {
        pull: 1.0,
        pressure: false,
        fine: true,
        ..Law::default()
    };
    for quick in [None, Some(Quick::default())] {
        pulls_itself(&card, &pieces, Law { quick, ..law });
    }
}

fn pulls_itself(card: &Card, pieces: &Pieces, law: Law) {
    let now = Gas::new(card, pieces, law).now(card);
    let ours = |i: usize| now.push[i].truncate().as_dvec3();
    let (mut off, mut all) = (0.0, 0.0);
    for i in (0..now.place.len()).step_by(20) {
        let p = now.place[i];
        let mut right = DVec3::ZERO;
        for q in &now.place {
            let d = (*q - p).truncate().as_dvec3();
            let one = |h: f64| softened(d.length() / h) / h.powi(3);
            right += d * 0.5 * (one(p.w.into()) + one(q.w.into())) * f64::from(pieces.mass);
        }
        off += (right - ours(i)).length_squared();
        all += right.length_squared();
    }
    assert!((off / all).sqrt() < 1e-3, "{}", (off / all).sqrt());
    let left: DVec3 = (0..now.place.len()).map(ours).sum();
    let pull: f64 = (0..now.place.len()).map(|i| ours(i).length()).sum();
    assert!(left.length() / pull < 6e-5, "{}", left.length() / pull);
}

/// The same start ends the same, to the last bit: whichever thread of the card is first.
#[test]
fn twice_the_same() {
    let card = Card::new().expect("a graphics card");
    let pieces = Star::new().pieces(30_000, 1.0, 1.0, ETA.into());
    for quick in [None, Some(Quick::default())] {
        let law = Law {
            pull: 1.0,
            fine: true,
            quick,
            ..Law::default()
        };
        let ends = [0, 1].map(|_| {
            let gas = Gas::new(&card, &pieces, law);
            gas.go(&card, 64);
            let now = gas.now(&card);
            assert_eq!(now.full, 0);
            (now.place, now.speed, now.push)
        });
        assert!(ends[0] == ends[1], "{quick:?}");
    }
}

/// A shock 10,000 times as strong as the gas before it, with friction always on and with
/// the switch: density and speed behind it, and that the switch is off where nothing is.
#[test]
fn a_strong_shock_with_and_without_the_switch() {
    let card = Card::new().expect("a graphics card");
    let exact = Tube::new(1.4, [1.0, 0.0, 1000.0], [1.0, 0.0, 0.1]);
    let (pieces, side) = tube(&exact, 200, 8);
    for fade in [None, Some(Fade::PAPER)] {
        let law = Law {
            gamma: 1.4,
            longest: 5e-4,
            side,
            fade,
            ..Law::default()
        };
        let gas = Gas::new(&card, &pieces, law);
        gas.until(&card, 0.01, 16);
        let now = gas.now(&card);
        let (t, s) = (now.time, exact.shock());
        let mean = |a: f64, b: f64, what: &dyn Fn(usize) -> f32| {
            let all: Vec<f64> = now
                .alive()
                .filter(|i| (a * t..b * t).contains(&(f64::from(now.place[*i].x) - 1.0)))
                .map(|i| f64::from(what(i)))
                .collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        let [rho, v, _] = exact.at(0.999 * s);
        let (a, b) = (exact.v + 0.3 * (s - exact.v), s - 0.4 * (s - exact.v));
        let (d, u) = (
            mean(a, b, &|i| now.dense[i].x),
            mean(a, b, &|i| now.speed[i].x),
        );
        assert!((d / rho - 1.0).abs() < 0.05, "{d} for {rho}");
        assert!((u / v - 1.0).abs() < 0.02, "{u} for {v}");
        let calm = mean(1.3 * s, 1.6 * s, &|i| now.fade[i]);
        assert!(
            if fade.is_some() {
                calm < 0.1
            } else {
                calm == 1.0
            },
            "{calm}"
        );
    }
}

/// The gas's own weight counts until the first of it is back at the hole: past the farthest point
/// of its way, and not only until the star is at its nearest.
#[test]
fn the_weight_counts_until_the_gas_is_back() {
    let show = Throw::dwarf();
    // When it is nearest and farthest, and when the stream meets itself, from the runs.
    let last = show.weightless();
    assert!(last > 1_620.0 && last < 1_980.0, "{last}");
    let last = Throw::bonnerot().weightless();
    assert!(last > 2_220.0 && last < 3_330.0, "{last}");
    assert_eq!(Throw::parabola().weightless(), f64::INFINITY);
}

/// So the stream that comes back is a round rope and no flat band (research/notes/star-stream.md).
/// Without its weight half of it lies within 1.3 in the plane of its way, and that is four times
/// as wide as it is thick.
#[test]
fn the_stream_is_a_rope() {
    let Ok(card) = Card::new() else {
        eprintln!("no graphics card");
        return;
    };
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, 30_000);
    let mut gas = Gas::new(&card, &throw.placed(&calm), throw.law());
    let time = 1_800.0;
    // As the show does it.
    if throw.weightless() < time {
        gas.until(&card, throw.weightless(), 16);
        let pull = 0.0;
        gas.set(&card.queue, Law { pull, ..gas.law });
    }
    gas.until(&card, time, 16);
    let now = gas.now(&card);
    let part: Vec<_> = (now.alive())
        .map(|i| (now.place[i].truncate(), now.speed[i].truncate()))
        .filter(|(x, v)| (78.0..82.0).contains(&x.length()) && x.dot(*v) < 0.0)
        .collect();
    let count = part.len() as f32;
    assert!(count > 1_000.0, "{count}");
    let middle = part.iter().map(|p| p.0).sum::<glam::Vec3>() / count;
    let way = part.iter().map(|p| p.1).sum::<glam::Vec3>().normalize();
    let across = way.cross(glam::Vec3::Z).normalize();
    let half = |to: glam::Vec3| {
        let mut all: Vec<f32> = part.iter().map(|p| (p.0 - middle).dot(to).abs()).collect();
        all.sort_by(f32::total_cmp);
        all[all.len() / 2]
    };
    let (wide, high) = (half(across), half(glam::Vec3::Z));
    assert!(wide < 0.8 && wide < 3.0 * high, "{wide} wide, {high} high");
}
