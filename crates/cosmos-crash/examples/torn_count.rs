//! What is left of two moons that `torn` broke (research/notes/ring-moons-break.md): the largest
//! pieces that hold together by their own weight, their orbits round the planet, and how well
//! the run keeps what must be kept.
//! `cargo run --release -p cosmos-crash --example torn_count -- FILE.bin[ FILE.bin..]`

use cosmos_crash::course::{Maker, held};
use cosmos_crash::torn::{Still, ring_kms};
use glam::{DVec3, Vec3};

#[path = "torn.rs"]
#[allow(dead_code)]
mod torn;

/// As `torn` says it.
const LONG: f64 = 0.127_136_986_6;

fn main() {
    for path in std::env::args().skip(1) {
        let all: Vec<f32> = bytemuck::pod_collect_to_vec(&std::fs::read(&path).expect("FILE"));
        let name = std::path::Path::new(&path).file_stem().expect("a name");
        let m = torn::meeting(&name.to_string_lossy());
        let (r0, v0) = m.middle();
        let mut stills = vec![];
        let mut at = 0;
        while at < all.len() {
            let n = all[at + 1] as usize;
            let own = all[at + 2..at + 2 + 7 * n].as_chunks::<7>().0;
            stills.push(Still {
                time: f64::from(all[at]),
                x: own.iter().map(|p| Vec3::new(p[0], p[1], p[2])).collect(),
                v: own.iter().map(|p| Vec3::new(p[3], p[4], p[5])).collect(),
                heat: own.iter().map(|p| p[6]).collect(),
            });
            at += 2 + 7 * n;
        }
        let mine: Vec<bool> = (stills[0].x.iter())
            .map(|x| {
                let far = m.r.map(|r| x.as_dvec3().distance(r - r0));
                far[0] < far[1]
            })
            .collect();
        let kept = |s: &Still| {
            let n = s.x.len() as f64;
            let push = s.v.iter().map(|v| v.as_dvec3()).sum::<DVec3>() / n;
            let turn = |k: usize| s.x[k].as_dvec3().cross(s.v[k].as_dvec3());
            let turn = (0..s.x.len()).map(turn).sum::<DVec3>() / n;
            let motion =
                s.v.iter()
                    .map(|v| f64::from(v.length_squared()))
                    .sum::<f64>()
                    / n
                    * 0.5;
            let heat = s.heat.iter().map(|h| f64::from(*h)).sum::<f64>() / n;
            (push, turn, motion * ring_kms().powi(2), heat)
        };
        println!(
            "{path}: {} moments, touch at {:.3}",
            stills.len(),
            m.before()
        );
        // As the game counts them.
        let units = cosmos_crash::torn::Units::new(LONG);
        let turned = [glam::DQuat::IDENTITY; 2];
        let (mut maker, mut course) = Maker::new(m, units, &stills[0], turned, 1);
        for s in &stills {
            maker
                .push(s.clone())
                .into_iter()
                .for_each(|n| course.take(n));
        }
        let rest = maker.end(course.moments.last().expect("a moment"));
        let left: Vec<_> = rest
            .moons
            .iter()
            .map(|m| format!("{:.3}", m.share))
            .collect();
        println!("  the game: {left:?} of both");
        let first = kept(&stills[0]);
        for s in [
            &stills[0],
            &stills[stills.len() / 2],
            &stills[stills.len() - 1],
        ] {
            let k = kept(s);
            println!(
                "  t {:.3}: push {:.1e}, turn {:.3e} ({:.3e} at first), moving {:.2} and heat {:.2} MJ/kg",
                s.time,
                k.0.length(),
                k.1.z,
                first.1.z,
                k.2,
                k.3
            );
        }
        for s in [
            stills
                .iter()
                .find(|s| s.time > m.before() + cosmos_crash::course::APART),
            stills.last(),
        ] {
            let s = s.expect("a long run");
            println!("  -- at {:.3}", s.time);
            // The crash is shown larger, so that weights pull as much more.
            let long = cosmos_crash::torn::Units::new(LONG).larger();
            let n = s.x.len();
            let pull = m.all() / n as f64 * long;
            let hot = |a: f32| s.heat.iter().filter(|h| **h > a).count() as f64 / n as f64;
            println!(
                "  heated by more than 0.25, 0.5, 0.9, 2.5 MJ/kg: {:.2} {:.2} {:.2} {:.2}",
                hot(0.25),
                hot(0.5),
                hot(0.9),
                hot(2.5)
            );
            let end = cosmos_reference::belt::about(r0.to_array(), v0.to_array(), s.time);
            let (r1, v1) = end.map_or((r0, v0), |e| {
                (DVec3::from_array(e.s), DVec3::from_array(e.w))
            });
            let mut free = vec![true; n];
            for k in 0..4 {
                let own = held(s, &free, &mine, pull);
                if own.len() < 12 {
                    break;
                }
                own.iter().for_each(|&i| free[i as usize] = false);
                let mean = |of: &[Vec3]| {
                    own.iter()
                        .map(|&i| of[i as usize].as_dvec3())
                        .sum::<DVec3>()
                        / own.len() as f64
                };
                let (x, v) = (r1 + mean(&s.x), v1 + mean(&s.v));
                let (r, h) = (x.length(), x.cross(v));
                let a = 1.0 / (2.0 / r - v.length_squared());
                let e = (1.0 - h.length_squared() / a).max(0.0).sqrt();
                let first =
                    own.iter().filter(|&&i| mine[i as usize]).count() as f64 / own.len() as f64;
                println!(
                    "  {k}: {:.3} of both, {first:.2} from the first; at {:.3} {:.3}, a {a:.3} e {e:.3} q {:.3}",
                    own.len() as f64 / n as f64,
                    mean(&s.x).x,
                    mean(&s.x).y,
                    a * (1.0 - e)
                );
            }
        }
    }
}
