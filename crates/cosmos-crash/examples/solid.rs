//! A solid moon alone: how it keeps its spin, and how much shear it has. `solid OUT
//! [key=value ...]`: OUT is a folder for moons that have come to rest. kg=, ice=, cool= (kelvin
//! on top of ice and rock), day= (hours for a turn; 0: it does not turn), pieces=, hours=, every=, calm= (units of time), strong=0
//! (as a liquid), courant=. For `research/notes/strength.md`, point 3.

use cosmos_crash::crash::{Heap, Worlds};
use cosmos_crash::keep;
use cosmos_crash::stuff::{Stuff, strength};
use cosmos_crash::world::{HOUR, Piece, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::double::rock::EARTH;
use cosmos_gas::gas::Law;
use glam::DVec3;
use std::collections::HashMap;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().ok_or("where to?")?;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    let key = |k: &str, own: f64| keys.get(k).map_or(own, |v| v.parse().expect("a number"));
    let (kg, ice, day) = (key("kg", 2.1e21), key("ice", 0.0), key("day", 5.0));
    let (many, calm) = (key("pieces", 2e4), key("calm", 12.0));
    let moon = Recipe {
        day,
        cool: keys.contains_key("cool").then(|| key("cool", 0.0)),
        ..Recipe::new(kg / EARTH, 0.0, ice)
    };
    let card = Card::new()?;
    let mut worlds = Worlds::of(&[moon; 2], 2 * many as usize, Stuff::Tables);
    let cool = keys.get("cool").unwrap_or(&"own");
    let path = format!("{out}/moon-{kg:e}-{ice}-{cool}-{day}-{many}-{calm}.bin");
    if let Ok(h) = keep::load(&path) {
        worlds.heaps[0] = h;
    } else {
        worlds.calm(&card, calm);
        keep::save(&path, &worlds.heaps[0])?;
    }
    let heap = &worlds.heaps[0];
    let spin = |h: &Heap| {
        let (x, v) = h.middle(|_| true);
        let own = |(i, p): (usize, &Piece)| h.mass(i) * (p.x - x).cross(p.v - v);
        h.pieces.iter().enumerate().map(own).sum::<DVec3>()
    };
    let half = |h: &Heap| {
        let mut r: Vec<f64> = h.pieces.iter().map(|p| p.x.length()).collect();
        r.sort_by(f64::total_cmp);
        r[r.len() / 2]
    };
    let (first, was) = (spin(heap), half(heap));
    let strong = key("strong", 1.0) > 0.5;
    let gas = heap.gas_by(
        &card,
        Law {
            solid: strong.then(strength),
            courant: key("courant", 0.3) as f32,
            alpha: key("alpha", 1.0) as f32,
            ..heap.law()
        },
    );
    let (hours, every) = (key("hours", 15.0), key("every", 5.0));
    let t = Instant::now();
    let mut next = every;
    while next < hours + 1e-6 {
        let rounds = gas.until(&card, next * HOUR, 32);
        let mut own = heap.clone();
        own.take(&card, &gas);
        let mut sum = [0.0; 2];
        for t in gas.taut(&card) {
            let [a, b, c, d, e, holds] = t.map(f64::from);
            let two = 0.5 * (a * a + b * b + (a + b).powi(2)) + c * c + d * d + e * e;
            sum[0] += two;
            sum[1] += holds * holds;
        }
        // How fast the pieces go beside turning as one, and how much heat came in.
        let (l, x) = (spin(&own), own.middle(|_| true).0);
        let lever = |(i, p): (usize, &Piece)| own.mass(i) * (p.x - x).truncate().length_squared();
        let w = DVec3::Z * l.z / own.pieces.iter().enumerate().map(lever).sum::<f64>();
        let v = own.middle(|_| true).1;
        let fast = own
            .pieces
            .iter()
            .map(|p| (p.v - v - w.cross(p.x - x)).length_squared());
        let fast = (fast.sum::<f64>() / own.pieces.len() as f64).sqrt() / worlds.earth.escape();
        let warm = |h: &Heap| h.pieces.iter().map(|p| p.u).sum::<f64>();
        println!(
            "{next:5.1} h: spin off by {:.3}% in all, speed {:.3}% of escape, heat {:+.4}%, spin {:+.3}% , half radius {:+.3}%, shear {:.2}% of what holds; {rounds} rounds, {:.0} s, full {}",
            100.0 * (l - first).length() / first.length(),
            100.0 * fast,
            100.0 * (warm(&own) / warm(heap) - 1.0),
            100.0 * ((spin(&own)).dot(first) / first.length_squared() - 1.0),
            100.0 * (half(&own) / was - 1.0),
            100.0 * (sum[0] / sum[1]).sqrt(),
            t.elapsed().as_secs_f64(),
            gas.now(&card).full,
        );
        next += every;
    }
    Ok(())
}
