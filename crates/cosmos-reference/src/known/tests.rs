use super::*;
use crate::belt::made_up;
use crate::planets::UNIT_KM;
use cosmos_core::belt_run::{Last, Record};
use cosmos_core::rng::Rng;

const DAY: f64 = 2_461_397.5;

/// A made-up belt in place of the real one, which is not in the repo, with some
/// that have a name and some that do not fit.
fn sample(n: usize) -> Vec<(Option<u32>, u8, Vec3, Vec3)> {
    let mut all: Vec<_> = made_up(3, n, start_on(0, 1, DAY).jupiter)
        .into_iter()
        .enumerate()
        .map(|(k, (r, v, _))| (Some(1_000_000 + k as u32), (k % 40) as u8, r, v))
        .collect();
    let odd = |a: f64, e: f64, tilt: f64| ellipse(1.0, a / AU, e, [tilt, 1.0, 2.0, 0.5]);
    for (number, class, (r, v)) in [
        (Some(1), 12, odd(2.77, 0.08, 0.18)),
        (Some(90_377), 8, odd(520.0, 0.85, 0.2)),
        (None, 30, odd(2.2, 0.97, 0.1)),
        (None, 0, odd(3.0, 0.3, 2.8)),
        (Some(4), 11, odd(2.36, 0.09, 0.12)),
    ] {
        all.push((number, class, r, v));
    }
    all
}

fn never() -> bool {
    false
}

#[test]
fn a_file_comes_back_as_it_was() {
    let all = sample(20_000);
    let k = Known::new(DAY, "Somebody, a day", 30_000, &all).unwrap();
    assert_eq!((k.count(), k.on_card()), (20_005, 20_002));
    assert_eq!((k.of, k.source.as_str()), (30_000, "Somebody, a day"));
    let again = Known::read(&k.write()).unwrap();
    assert_eq!(again.sum, k.sum);
    assert_eq!(again.write(), k.write());
    // Every asteroid is in it, to the last digit that is kept.
    let mut small: Vec<Small> = all[..20_000]
        .iter()
        .map(|&(_, c, r, v)| Small::new(r, v, c).unwrap())
        .collect();
    small.sort_unstable();
    assert_eq!(k.orbits().unwrap(), small);
    // And that is near where it was.
    let mut off: Vec<f64> = all[..20_000]
        .iter()
        .map(|&(_, c, r, v)| (Small::new(r, v, c).unwrap().state().0 - r).norm() * UNIT_KM)
        .collect();
    off.sort_by(f64::total_cmp);
    assert!(off[10_000] < 6000.0, "half: {} km", off[10_000]);
    assert!(off[19_999] < 30_000.0, "most: {} km", off[19_999]);
}

#[test]
fn a_run_starts_the_same_however_it_is_made() {
    let k = Known::new(DAY, "x", 1, &sample(5000)).unwrap();
    for day in [DAY, DAY + 40.3, DAY - 700.0] {
        let start = k.start(day);
        assert_eq!((start.date, start.asteroids), (Some(day), 5002));
        let (all, named) = k.begin(&start, 1, &never).unwrap();
        assert_eq!((all.len(), named.len()), (5002, 3));
        for hands in [2, 3, 7] {
            let (again, others) = k.begin(&start, hands, &never).unwrap();
            assert!(again == all && others == named, "{day}, {hands}");
        }
        let numbers: Vec<u32> = named.iter().map(|n| n.0).collect();
        assert_eq!(numbers, [1, 4, 90_377]);
        assert!(all.iter().all(|a| a.kind() == KNOWN && !a.lost()));
        // The two at the end are held as place and speed: too oval, and turned
        // over.
        let free: Vec<usize> = (0..5002).filter(|&k| !all[k].in_orbit()).collect();
        assert_eq!(free, [5000, 5001], "{day}");
        assert_eq!(all[5000].class(), 30);
    }
    // A clock that is wrong by a century does no harm.
    assert_eq!(k.start(DAY + 36_525.0).date, Some(DAY));
    assert!(k.begin(&k.start(DAY), 2, &|| true).is_err(), "stopped");
}

/// The bits themselves, on any platform and in any build: a saved run starts
/// with them.
#[test]
fn the_same_everywhere() {
    let k = Known::new(DAY, "x", 1, &sample(300)).unwrap();
    let hash = |start: &dyn Fn(f64) -> Start| {
        let mut h = StableHasher::default();
        for day in [DAY, DAY + 40.3, DAY - 700.0] {
            let (all, named) = k.begin(&start(day), 2, &never).unwrap();
            for a in all {
                a.words.iter().for_each(|&w| h.u32(w));
                h.u32(a.tag);
            }
            for (_, r, v) in named {
                h.vec3(r);
                h.vec3(v);
            }
        }
        h.finish()
    };
    assert_eq!(k.sum, 0x96e6_9639_217f_a65a);
    // Runs of version 1, and those in which all planets are bodies.
    assert_eq!(hash(&|day| k.start_of_giants(day)), 0x7b6a_e85d_a531_d672);
    assert_eq!(hash(&|day| k.start(day)), 0x44ca_88cf_e423_0c0a);
}

#[test]
fn another_file_cannot_play_a_run() {
    let a = Known::new(DAY, "x", 1, &sample(300)).unwrap();
    let b = Known::new(DAY, "y", 1, &sample(300)).unwrap();
    let start = a.start(DAY);
    assert!(a.check(&start).is_ok());
    let why = b.check(&start).unwrap_err();
    assert!(why.contains("another list of asteroids"), "{why}");
    // The run's file keeps the name.
    let record = Record::new(start, Default::default()).unwrap();
    let last = Last { bodies: 1, belt: 2 };
    let (record, _) = Record::decode(&record.encode(last)).unwrap();
    assert_eq!(record.start().catalogue, Some(a.sum));
    assert!(a.check(record.start()).is_ok() && b.check(record.start()).is_err());
    let late = Start {
        date: Some(DAY + 30_000.0),
        ..record.start().clone()
    };
    assert!(a.check(&late).unwrap_err().contains("too long"));
    // Made-up belts are not from here.
    assert!(a.check(&start_on(0, 303, DAY)).is_err());
}

#[test]
fn damaged_files_are_refused() {
    let k = Known::new(DAY, "x", 1, &sample(400)).unwrap();
    let good = k.write();
    let mut g = Rng::new(6);
    // Any bit, and any end.
    for _ in 0..3000 {
        let mut bad = good.clone();
        let at = (g.uniform() * bad.len() as f64) as usize;
        bad[at] ^= 1 << (g.uniform() * 8.0) as u32;
        assert!(Known::read(&bad).is_err(), "byte {at}");
        assert!(Known::read(&good[..at]).is_err(), "cut at {at}");
    }
    let mut long = good.clone();
    long.extend([0; 8]);
    assert!(Known::read(&long).is_err());
    assert!(Known::read(b"").is_err() && Known::read(&MAGIC).is_err());
}

/// Files with a checksum that fits and anything else wrong: refused, or their
/// numbers are all in their ranges. None takes long or much memory.
#[test]
fn forged_files_do_no_harm() {
    let k = Known::new(DAY, "x", 1, &sample(400)).unwrap();
    let good = k.write();
    let sign = |body: &[u8]| {
        let mut all = body.to_vec();
        all.extend(checksum(body).to_le_bytes());
        all
    };
    let body = &good[..good.len() - 8];
    assert!(Known::read(&sign(body)).is_ok());
    let mut g = Rng::new(7);
    let (mut taken, mut whole) = (0, 0);
    for k in 0..20_000 {
        let mut bad = body.to_vec();
        for _ in 0..1 + k % 3 {
            // Half of them in the head, where the counts are.
            let near = if k % 2 == 0 { 400.0 } else { bad.len() as f64 };
            let at = (12.0 + g.uniform() * (near - 12.0)) as usize;
            bad[at] = (g.uniform() * 256.0) as u8;
        }
        if k % 5 == 0 {
            bad.truncate((12.0 + g.uniform() * (bad.len() - 12) as f64) as usize);
        }
        let Ok(known) = Known::read(&sign(&bad)) else {
            continue;
        };
        taken += 1;
        let Ok(orbits) = known.orbits() else { continue };
        whole += 1;
        for o in orbits {
            let (r, v) = o.state();
            assert!(o.fits() && r.is_finite() && v.is_finite());
        }
    }
    assert!(taken > 1000 && whole > 100, "{taken} {whole}");
}
