//! Two moons of the ring break, without a window (research/notes/ring-moons-break.md).
//!
//! `cargo run --release -p cosmos-crash --example torn -- OUT PIECES MS ASIDE[,ASIDE..]`: MS of
//! the card for each picture; ASIDE: how far off the middle they meet, as an angle in degrees,
//! and with @KMS behind it how fast.
//! Keeps the moments in OUT/ASIDE.bin for `shards_look`.

use cosmos_crash::torn::{Meeting, Torn, ring_kms};
use cosmos_gas::card::Card;
use glam::DVec3;
use std::io::Write;
use std::time::Instant;

/// The two of the first opening as they touch, turned by `angle` degrees off the middle and
/// taken back to 1.3 touching distances. `how`: ANGLE or ANGLE@KMS.
pub fn meeting(how: &str) -> Meeting {
    let (angle, kms) = match how.split_once('@') {
        Some((a, v)) => (a, Some(v.parse::<f64>().expect("KMS"))),
        None => (how, None),
    };
    let angle: f64 = angle.parse().expect("ASIDE");
    let gm = [1e-5; 2];
    let wide = [0.022; 2];
    let mut v = [
        DVec3::new(0.022_298_5, 1.165_259_9, 0.0),
        DVec3::new(0.412_949_8, 1.103_793_8, 0.0),
    ];
    let at = DVec3::new(0.696_283, -0.255_727, 0.0);
    if let Some(kms) = kms {
        let by = v[1] - v[0];
        let more = by * 0.5 * (kms / ring_kms() / by.length() - 1.0);
        v = [v[0] - more, v[1] + more];
    }
    let by = v[1] - v[0];
    let way = glam::DQuat::from_rotation_z(angle.to_radians()) * -by.normalize();
    let x = way * 0.044 - by * (0.3 * 0.044 / by.length());
    Meeting {
        gm,
        wide,
        r: [at - x * 0.5, at + x * 0.5],
        v,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, many) = (&args[0], args[1].parse().expect("PIECES"));
    let ms: f64 = args[2].parse().expect("MS");
    let card = Card::new().expect("a card");
    for angle in args[3].split(',') {
        let began = Instant::now();
        let m = meeting(angle);
        let mut torn = Torn::new(&card, m, many, 16);
        println!(
            "{angle}: {} pieces ready after {:.2} s, units {:?}, {:.2} km/s, touch after {:.4}",
            torn.gas.count,
            began.elapsed().as_secs_f64(),
            torn.units,
            (m.v[1] - m.v[0]).length() * ring_kms(),
            m.before(),
        );
        torn.pace.budget = ms;
        let read = torn.reader();
        let mut file = std::fs::File::create(format!("{out}/{angle}.bin")).expect("OUT");
        let mut put = |s: &cosmos_crash::torn::Still| {
            let mut all: Vec<f32> = vec![s.time as f32, s.x.len() as f32];
            for i in 0..s.x.len() {
                let (x, v) = (s.x[i], s.v[i]);
                all.extend([x.x, x.y, x.z, v.x, v.y, v.z, s.heat[i]]);
            }
            file.write_all(bytemuck::cast_slice(&all)).expect("OUT");
        };
        put(&torn.start());
        let began = Instant::now();
        let (mut pictures, mut kept, mut said) = (0, 1, 0.0);
        while torn.done < 0.9 && began.elapsed().as_secs_f64() < 60.0 {
            let since = torn.done - m.before();
            let each = (0.12 * since.abs()).clamp(0.006, 0.03);
            torn.go(&card, 0.95, each);
            pictures += 1;
            while let Some(all) = torn.came() {
                put(&read(&all));
                kept += 1;
            }
            if torn.done > said {
                println!(
                    "  {:.3} after {:.2} s, {pictures} pictures, {:.2} ms, {} rounds",
                    torn.done,
                    began.elapsed().as_secs_f64(),
                    torn.pace.last.gas,
                    torn.pace.last.rounds
                );
                said += 0.05;
            }
        }
        println!("  {kept} moments");
    }
}
