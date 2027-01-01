//! How much ice each moon of the giants needs to be as large as it is, for
//! `handover::recipe` (research/notes/strength.md, stage 4). `moons [name=iron ...]`.

use cosmos_crash::stuff::Stuff;
use cosmos_crash::world::{Recipe, World};
use cosmos_reference::planets::World as Planet;
use cosmos_reference::satellites::SATELLITES;

fn main() {
    let earth = Planet::Earth.gm();
    for m in SATELLITES {
        let own =
            std::env::args().find_map(|a| a.strip_prefix(&format!("{}=", m.name))?.parse().ok());
        let iron: f64 = own.unwrap_or(0.0);
        let mass = m.gm() / earth;
        // As those smaller than Triton are.
        let cool = (mass < 0.003).then_some(100.0);
        let radius = |ice: f64| {
            let recipe = Recipe {
                cool,
                ..Recipe::new(mass, iron, ice)
            };
            World::new(&recipe, Stuff::Tables).radius * 6371.0
        };
        let (mut low, mut high) = (0.0, 1.0 - iron);
        for _ in 0..14 {
            let mid = 0.5 * (low + high);
            if radius(mid) < m.radius_km {
                low = mid
            } else {
                high = mid
            }
        }
        let ice = 0.5 * (low + high);
        println!(
            "{:10} {mass:.3e} Earths, iron {iron:.2}, ice {ice:.3}: {:.0} km, really {:.0}; no ice {:.0}, all ice {:.0}",
            m.name,
            radius(ice),
            m.radius_km,
            radius(0.0),
            radius(1.0 - iron)
        );
    }
}
