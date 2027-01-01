//! Worlds at rest beside published values:
//! `cargo run --release -p cosmos-rock --example worlds`.

use cosmos_rock::world::{EARTH, Layer, World};
use cosmos_rock::{ALLOY, IRON, Matter, ROCK, WATER};

fn say(name: &str, mass: f64, layers: &[Layer], radius: f64, middle: Option<f64>) {
    let w = World::new(mass, layers, 1e5);
    let m = w.middle();
    print!(
        "{name}: radius {:.0} km ({:+.1}%), middle {:.1} GPa{}, {:.0} K, {:.0} kg/m3;",
        w.radius / 1e3,
        100.0 * (w.radius / radius - 1.0),
        m.p / 1e9,
        middle.map_or(String::new(), |x| format!(
            " ({:+.0}%)",
            100.0 * (m.p / x - 1.0)
        )),
        m.kelvin,
        m.rho
    );
    for k in 1..layers.len() {
        let e = w.edge(k);
        let above = w
            .places
            .iter()
            .rfind(|p| p.layer == k - 1)
            .map_or(e.rho, |p| p.rho);
        print!(
            " layer {k} from {:.0} km, {:.0} GPa, {:.0} K, {:.2} times as dense;",
            e.r / 1e3,
            e.p / 1e9,
            e.kelvin,
            e.rho / above
        );
    }
    println!();
}

fn main() {
    let layer =
        |matter: &'static Matter, share: f64, top: Option<f64>| Layer { matter, share, top };
    let (rock, alloy) = (&*ROCK, &*ALLOY);
    let earth = [
        layer(rock, 0.675, Some(1600.0)),
        layer(alloy, 0.325, Some(4000.0)),
    ];
    say("Earth, alloy", EARTH, &earth, 6.371e6, Some(363.9e9));
    say(
        "Earth, as hot below",
        EARTH,
        &[earth[0], layer(alloy, 0.325, None)],
        6.371e6,
        Some(363.9e9),
    );
    say(
        "Earth, pure iron",
        EARTH,
        &[earth[0], layer(&IRON, 0.325, Some(4000.0))],
        6.371e6,
        Some(363.9e9),
    );
    say(
        "Earth, cold",
        EARTH,
        &[layer(rock, 0.675, Some(300.0)), layer(alloy, 0.325, None)],
        6.371e6,
        Some(363.9e9),
    );
    say(
        "Mars",
        6.417e23,
        &[
            layer(rock, 0.75, Some(1600.0)),
            layer(alloy, 0.25, Some(2000.0)),
        ],
        3.3895e6,
        Some(41.6e9),
    );
    say(
        "Moon",
        7.346e22,
        &[
            layer(rock, 0.98, Some(300.0)),
            layer(alloy, 0.02, Some(1700.0)),
        ],
        1.7374e6,
        Some(6.11e9),
    );
    say(
        "Moon, warm",
        7.346e22,
        &[
            layer(rock, 0.98, Some(1300.0)),
            layer(alloy, 0.02, Some(1700.0)),
        ],
        1.7374e6,
        Some(6.11e9),
    );
    say(
        "Ganymede",
        1.4819e23,
        &[
            layer(&WATER, 0.45, Some(110.0)),
            layer(rock, 0.45, Some(600.0)),
            layer(alloy, 0.10, Some(1700.0)),
        ],
        2.6312e6,
        None,
    );
    say(
        "Ganymede, sea",
        1.4819e23,
        &[
            layer(&WATER, 0.45, Some(270.0)),
            layer(rock, 0.45, Some(600.0)),
            layer(alloy, 0.10, Some(1700.0)),
        ],
        2.6312e6,
        None,
    );
    let zeng = |m: f64, core: f64| (1.07 - 0.21 * core) * m.powf(1.0 / 3.7) * 6.371e6;
    for m in [1.0, 5.0, 10.0] {
        say(
            &format!("{m} Earths, a third iron"),
            m * EARTH,
            &[layer(rock, 0.675, Some(300.0)), layer(alloy, 0.325, None)],
            zeng(m, 0.325),
            None,
        );
        say(
            &format!("{m} Earths, pure iron core"),
            m * EARTH,
            &[layer(rock, 0.675, Some(300.0)), layer(&IRON, 0.325, None)],
            zeng(m, 0.325),
            None,
        );
    }
}
