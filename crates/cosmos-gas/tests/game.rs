//! The star that the game throws (research/notes/gas-in-game.md, stage 1, points 1 and 2), and
//! what is said about it. Those that need a graphics card take 20,000 pieces, or as many as
//! `COSMOS_GAS_PIECES` says; the game has 200,000.

use cosmos_gas::card::Card;
use cosmos_gas::double::law::kept;
use cosmos_gas::draw::{Eye, View};
use cosmos_gas::gas::{Gas, Law};
use cosmos_gas::mist::Spread;
use cosmos_gas::show::{counted, in_game, spread_in_game, thick_in_game};
use cosmos_gas::throw::Throw;
use glam::{DVec3, Vec4};

fn many() -> usize {
    let own = std::env::var("COSMOS_GAS_PIECES").ok();
    own.map_or(20_000, |n| n.parse().expect("a number"))
}

/// The laws of the show.
fn law(throw: &Throw) -> Law {
    Law {
        widest: 10.0,
        ..throw.law()
    }
}

/// Point 1: all of its mass, and the momentum and energy of its middle to 1e-4 as the orbit in
/// f64 has them. Point 2: until twice the distance at which it is torn, its middle stays on
/// that orbit to a twentieth of its radius.
#[test]
fn a_the_star_begins_and_falls_on_its_orbit() {
    let card = Card::new().expect("a graphics card");
    let throw = Throw::dwarf();
    let calm = throw.calm_beside(&card, many(), 5.0, |_| {});
    let gas = Gas::new(&card, &throw.placed(&calm), law(&throw));
    let middle = |now: &cosmos_gas::gas::Now| {
        assert_eq!((now.eaten, now.full), (0, 0));
        let n = now.place.len() as f64;
        let of = |all: &[Vec4]| {
            let sum: DVec3 = all.iter().map(|p| p.truncate().as_dvec3()).sum();
            sum / n
        };
        (of(&now.place), of(&now.speed))
    };
    let now = gas.now(&card);
    let ((x, v), (x0, v0)) = (middle(&now), throw.start());
    let mass = f64::from(gas.mass) * now.place.len() as f64;
    let ((e, l), (e0, l0)) = (kept(x, v, 1.0), kept(x0, v0, 1.0));
    let off = [
        mass / throw.mass() - 1.0,
        (v - v0).length() / v0.length(),
        (l - l0).length() / l0.length(),
        e / e0 - 1.0,
    ];
    println!(
        "{} pieces: mass off by {:.1e}, momentum {:.1e}, angular momentum {:.1e}, energy {:.1e}",
        gas.count, off[0], off[1], off[2], off[3]
    );
    // The mass of a piece is a number of 32 bits.
    assert!(off[0].abs() < 1e-7);
    assert!(off.iter().all(|o| o.abs() < 1e-4));

    let (mut time, mut worst) = (0.0, 0.0f64);
    loop {
        gas.until(&card, time + 5.0, 2);
        let now = gas.now(&card);
        time = now.time;
        let (x, _) = middle(&now);
        let (own, _) = throw.middle(time);
        let off = (x - own).length() / throw.radius();
        if own.length() < 2.0 * throw.tide() {
            println!("until {time:.0}: off by {worst:.4} of its radius at most");
            break;
        }
        worst = worst.max(off);
    }
    assert!(time > 50.0 && worst < 0.05, "{worst}");
}

/// The orbit in f64: nearest and farthest are what was asked, energy and angular momentum stay.
#[test]
fn the_middle_goes_on_its_oval() {
    let throw = Throw::dwarf();
    let (x, v) = throw.start();
    let (e, l) = kept(x, v, 1.0);
    let (mut near, mut far) = (f64::MAX, 0.0f64);
    for k in 0..320 {
        let (x, v) = throw.middle(10.0 * f64::from(k));
        let (e2, l2) = kept(x, v, 1.0);
        assert!((e2 / e - 1.0).abs() < 1e-6 && (l2 - l).length() / l.length() < 1e-6);
        far = far.max(x.length());
    }
    for k in 0..2_000 {
        near = near.min(throw.middle(0.25 * f64::from(k)).0.length());
    }
    assert!((near - throw.near).abs() < 1e-3, "{near}");
    assert!((far - throw.far).abs() < 0.05, "{far}");
    assert_eq!(throw.middle(777.7), throw.middle(777.7));
    let torn = throw.torn_at();
    assert!((throw.middle(torn).0.length() - throw.tide()).abs() < 0.3);
    println!("torn at {torn}, nearest {near:.4}, farthest {far:.3}");
}

/// Swallowed, bound and gone, by hand.
#[test]
fn shares_are_counted() {
    let (x, v) = Throw::dwarf().start();
    let at = |w: f32| x.as_vec3().extend(w);
    let place = [at(0.1), at(0.1), at(-1.0), at(0.1)];
    let fast = (v * 20.0).as_vec3().extend(0.0);
    let own = v.as_vec3().extend(0.0);
    let s = counted((&place, &[own, own, own, fast]), 7.0, 1.0);
    assert_eq!((s.time, s.eaten, s.bound, s.gone()), (7.0, 0.25, 0.5, 0.25));
}

/// At the speed of life while the star is torn and while the stream runs into itself, and
/// never slower than that. No jump.
#[test]
fn only_the_way_out_is_shown_faster() {
    let mut last = in_game(0.0);
    for t in 0..8_000 {
        let own = in_game(f64::from(t));
        assert!(
            (0.999..3.001).contains(&own) && (own - last).abs() < 0.02,
            "{t}"
        );
        assert!(
            (450..1800).contains(&t) || (own - 1.0).abs() < 1e-9,
            "{t}: {own}"
        );
        last = own;
    }
    assert!((in_game(1_000.0) - 3.0).abs() < 1e-9);
}

/// The gas looks thicker while it spreads, never thinner, and without a jump.
#[test]
fn the_gas_is_thicker_once_it_spreads() {
    let mut last = thick_in_game(0.0);
    assert!((last - 300.0).abs() < 1e-6 && (thick_in_game(1_980.0) - last).abs() < 1e-6);
    for t in 0..9_000 {
        let own = thick_in_game(f64::from(t));
        assert!(
            own >= last * (1.0 - 1e-9) && own < last * 1.01,
            "{t}: {own}"
        );
        last = own;
    }
    assert!((thick_in_game(3_600.0) - 1e4).abs() < 1e-6 && (last - 1e4).abs() < 1e-6);
}

/// An eye that is given exactly is taken as it is.
#[test]
fn an_exact_eye_is_the_eye() {
    let by_angles = Eye::default().view();
    let exact = Eye {
        far: 1.0,
        round: 5.0,
        exact: Some(by_angles),
        ..Eye::default()
    };
    let same = |a: View, b: View| {
        assert!(a.eye == b.eye && a.right == b.right && a.up == b.up);
        assert!(a.ahead == b.ahead && a.tan == b.tan);
    };
    same(exact.view(), by_angles);
    let v = by_angles;
    assert!(
        (v.eye.length() - 120.0).abs() < 1e-9 && (v.right.cross(v.up) + v.ahead).length() < 1e-9
    );
}

/// Until the stream runs into itself nothing of the thrown star's look changes, and from then
/// on nothing at once.
#[test]
fn spread_gas_takes_over_gently() {
    let mut last = 0.0;
    for t in 0..7_000 {
        let own = spread_in_game(f64::from(t));
        assert!(t > 2_000 || own == 0.0, "{t}: {own}");
        assert!((0.0..0.01).contains(&(own - last)), "{t}: {last}, {own}");
        last = own;
    }
    assert_eq!(last, 1.0);
    let mut s = Spread {
        there: 0.0,
        toned: 0.0,
        ..Default::default()
    };
    for far in [10.0, 30.0, 75.0, 120.0, 900.0] {
        assert_eq!(s.exposure(far), 1.0);
    }
    assert_eq!(s.between(3e4, s.cooler), 3e4);
    (s.there, s.toned) = (1.0, 1.0);
    assert_eq!(s.between(3e4, s.cooler), s.cooler);
    // Darker only close by.
    assert_eq!(s.exposure(120.0), 1.0);
    let mut last = s.exposure(5.0);
    assert!((last - s.near).abs() < 1e-12);
    for far in 6..200 {
        let own = s.exposure(f64::from(far));
        assert!(own >= last && own - last < 0.02, "{far}: {last}, {own}");
        last = own;
    }
}
