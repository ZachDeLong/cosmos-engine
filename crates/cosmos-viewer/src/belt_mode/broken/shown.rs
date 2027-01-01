//! Hits that are the same each time, for pictures of the whole game (scripts/look-sheet.py)
//! and for tests.

use super::*;

/// The Moon beside the Earth, about to hit it at 45 degrees, `fast` times as fast as from a
/// fall.
pub fn throw_the_moon(b: &mut BeltMode, angle: f64, fast: f64) {
    b.left = 0.0;
    let all = b.system();
    let earth = *all.get(World::Earth.id()).unwrap();
    let moon = *all.get(World::Moon.id()).unwrap();
    let gm = earth.gm + moon.gm;
    let touch = earth.radius + moon.radius;
    let speed = fast * (2.0 * gm / touch).sqrt();
    let (s, c) = angle.to_radians().sin_cos();
    // From the day side, a little from above.
    let e = (earth.r * -1.0) * (1.0 / earth.r.norm());
    let n = Vec3::new(-e.y, e.x, 0.0) * (1.0 / e.x.hypot(e.y));
    let (mut x, mut v) = (e * touch, (n * s - e * c) * speed);
    let h = 1e-3 * (touch.powi(3) / gm).sqrt();
    let pull = |x: Vec3| x * (-gm / x.norm().powi(3));
    while x.norm() < 8.0 * touch {
        v -= pull(x) * (0.5 * h);
        x -= v * h;
        v -= pull(x) * (0.5 * h);
    }
    let id = moon.id;
    assert!(
        b.act(Deed::Move {
            id,
            r: earth.r + x,
            v: earth.v + v
        }),
        "{:?}",
        b.said
    );
}

/// Rhea and Dione as bodies at Saturn, Dione on its way to Rhea: with this angle at the touch,
/// and as fast far away, in km/s.
pub fn throw_dione(b: &mut BeltMode, angle: f64, far: f64) -> [u32; 2] {
    use cosmos_reference::satellites::{SATELLITES, look};
    b.left = 0.0;
    let date = b.date_reached().expect("a day");
    let saturn = *b.system().get(World::Saturn.id()).unwrap();
    let next = b.run.next_id();
    let body = |name: &str, id: u32| {
        let k = SATELLITES.iter().position(|m| m.name == name).unwrap();
        let (r, v) = SATELLITES[k].state(date);
        Body {
            id,
            look: look(k),
            gm: SATELLITES[k].gm(),
            radius: SATELLITES[k].radius(),
            r: saturn.r + r,
            v: saturn.v + v,
        }
    };
    let (rhea, mut dione) = (body("Rhea", next), body("Dione", next + 1));
    let gm = rhea.gm + dione.gm;
    let touch = rhea.radius + dione.radius;
    let fast = ((far / super::hand::km_s()).powi(2) + 2.0 * gm / touch).sqrt();
    let (s, c) = angle.to_radians().sin_cos();
    // From the side of the Sun, a little from above.
    let e = rhea.r * (-1.0 / rhea.r.norm());
    let n = Vec3::new(-e.y, e.x, 0.0) * (1.0 / e.x.hypot(e.y));
    let (mut x, mut v) = (e * touch, (n * s - e * c) * fast);
    let h = 1e-3 * (touch.powi(3) / gm).sqrt();
    let pull = |x: Vec3| x * (-gm / x.norm().powi(3));
    while x.norm() < 6.0 * touch {
        v -= pull(x) * (0.5 * h);
        x -= v * h;
        v -= pull(x) * (0.5 * h);
    }
    (dione.r, dione.v) = (rhea.r + x, rhea.v + v);
    assert!(
        b.act_all(vec![Deed::Add(rhea), Deed::Add(dione)], None),
        "{:?}",
        b.said
    );
    [rhea.id, dione.id]
}
