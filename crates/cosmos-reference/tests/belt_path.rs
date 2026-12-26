//! Do the planets of the belt take the same path to the last bit? They are
//! stepped on the processor in f64. The numbers here are the answer: every
//! process and every build must find them, debug and release alike.

use cosmos_core::Vec3;
use cosmos_core::belt_run::DAY;
use cosmos_core::hash::StableHasher;
use cosmos_reference::belt::{AU, Asteroid, Heavies, JUPITER, Moment, SATURN, ellipse, made_up};
use cosmos_reference::moons::Moon;

fn planets() -> Vec<Moon> {
    let planet = |id, gm: f64, a: f64, e, angles| {
        let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
        Moon { id, gm, r, v }
    };
    let jupiter = planet(0, JUPITER, 5.2029, 0.0484, [0.0228, 1.75, 0.257, 0.6]);
    let saturn = planet(1, SATURN, 9.537, 0.054, [0.0434, 1.98, 1.616, 3.2]);
    vec![jupiter, saturn]
}

fn take(h: &mut StableHasher, all: &Heavies) {
    // The numbers below are from when a tick was a day.
    assert!(all.tick.is_multiple_of(DAY));
    h.u64(all.tick / DAY);
    h.f64(all.dt());
    for m in &all.moons.list {
        h.u32(m.id);
        h.f64(m.gm);
        h.vec3(m.r);
        h.vec3(m.v);
    }
}

/// What a player may do, by step: a star thrown through the belt, a second one,
/// Jupiter stopped so that it falls into the Sun, a mass changed, one taken out.
fn act(all: &mut Heavies, step: usize) {
    let list = &mut all.moons.list;
    match step {
        40 => list.push(Moon {
            id: 100,
            gm: 0.5,
            r: Vec3::new(-3.0, -2.1, 1.0),
            v: Vec3::new(1.1, 0.33, -0.33),
        }),
        700 => list[2].gm = 0.7,
        900 => list.push(Moon {
            id: 101,
            gm: 0.2,
            r: Vec3::new(2.0, 0.5, 0.0),
            v: Vec3::new(-0.8, 0.1, 0.0),
        }),
        1500 => list.retain(|m| m.id != 100),
        2000 => list[0].v = list[0].r * -0.1,
        _ => {}
    }
}

/// The hash of the whole path, and how many steps were shorter than the long one.
fn path(mut all: Heavies, from: usize, to: usize, h: &mut StableHasher) -> (Heavies, usize) {
    let mut short = 0;
    for step in from..to {
        act(&mut all, step);
        short += (all.parts() > 1) as usize;
        for e in all.step() {
            h.u32(e.id);
        }
        take(h, &all);
    }
    (all, short)
}

#[test]
fn the_planets_repeat_to_the_bit() {
    let mut h = StableHasher::default();
    let first = Heavies::new(planets());
    take(&mut h, &first);
    let start = h.finish();
    let (end, short) = path(first.clone(), 0, 6000, &mut h);
    println!(
        "start {start:#x}, path {:#x}, {short} short steps",
        h.finish()
    );
    assert!(short > 500 && end.moons.list.len() < 3);
    assert_eq!(start, 0xefba_672f_b64b_ef0a);
    assert_eq!(h.finish(), 0x1690_52e3_6d8e_a20a);
}

#[test]
fn the_start_of_the_belt_repeats_to_the_bit() {
    let all = Heavies::new(planets());
    let now = Moment::<f64>::new(all.dt(), &all.moons.list);
    let mut h = StableHasher::default();
    for (r, v, kind) in made_up(3, 100_000, 0.6) {
        let a = Asteroid::new(r, v, &now).of_kind(kind);
        a.words.iter().for_each(|&w| h.u32(w));
        h.u32(a.tag);
    }
    println!("belt {:#x}", h.finish());
    assert_eq!(h.finish(), 0x4518_94dd_a965_c70d);
}
