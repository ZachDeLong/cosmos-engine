use super::*;
use crate::replay::{Header, Replay};
use crate::rng::Rng;

mod own;
mod remnants;

fn body(id: u32, gm: f64, x: f64) -> Body {
    Body {
        id,
        look: Look::NONE,
        gm,
        radius: 0.0,
        r: Vec3::new(x, 0.5, -0.1),
        v: Vec3::new(0.2, 0.9, 0.01),
    }
}

fn start() -> Start {
    Start {
        whole: false,
        seed: 7,
        asteroids: 100_000,
        jupiter: 0.6,
        catalogue: None,
        date: None,
        bodies: vec![body(0, 1e-3, 1.0), body(1, 3e-4, 1.8)],
        hash: 0x1234,
    }
}

const LAST: Last = Last { bodies: 5, belt: 6 };

fn mass(id: u32, before: f64, after: f64) -> Deed {
    let radius = 0.0;
    Deed::Mass {
        id,
        before,
        after,
        radius,
    }
}

/// One of everything.
fn sample() -> Record {
    let receipt = Receipt {
        revision: "abc".into(),
        backend: "a card".into(),
        driver: "ä driver".into(),
    };
    let mut rec = Record::new(start(), receipt).unwrap();
    let r = Vec3::new(-1.0, 0.2, 0.0);
    let v = Vec3::new(0.0, 0.5, 0.1);
    let how = End::HitPlanet;
    rec.push(0, Deed::Add(body(100, 0.5, -3.0))).unwrap();
    rec.push(640 * DAY, Deed::Move { id: 0, r, v }).unwrap();
    // The step that ends here came before the change.
    assert!(rec.push(640 * DAY, Deed::Ended { id: 1, how }).is_err());
    rec.push(650 * DAY, Deed::Ended { id: 1, how }).unwrap();
    let (before, after) = (0.5, 0.25);
    let id = 100;
    rec.push(650 * DAY, mass(id, before, after)).unwrap();
    rec.push(656 * DAY, Deed::Add(body(101, 0.1, 4.0))).unwrap();
    let how = End::Merged { into: 100 };
    rec.push(700 * DAY, Deed::Ended { id: 101, how }).unwrap();
    rec.push(700 * DAY, Deed::Remove { id: 0 }).unwrap();
    assert_eq!(rec.mass_of(100), Some(0.25 + 0.1));
    assert_eq!((rec.mass_of(101), rec.next_id()), (None, 102));
    rec.reach(9000 * DAY);
    rec
}

/// A run of the known asteroids names their file, and nothing else about it is
/// made up. Older programs refuse it by its kind.
#[test]
fn a_run_of_real_asteroids_names_their_file() {
    let real = Start {
        seed: 0,
        jupiter: 0.0,
        catalogue: Some(0xabcd),
        date: Some(2_461_397.5),
        ..start()
    };
    let r = Record::new(real.clone(), Receipt::default()).unwrap();
    let bytes = r.encode(LAST);
    assert_eq!(bytes[12], 2);
    assert_eq!(Record::decode(&bytes), Ok((r, LAST)));
    let undated = Start {
        date: None,
        ..real.clone()
    };
    let seeded = Start { seed: 7, ..real };
    for bad in [undated, seeded] {
        let e = Record::new(bad, Receipt::default()).unwrap_err();
        assert!(e.to_string().contains("neither real nor made up"), "{e}");
    }
}

#[test]
fn a_record_comes_back_as_it_was() {
    let mut r = sample();
    for date in [None, Some(2_461_396.5)] {
        r.start.date = date;
        let bytes = r.encode(LAST);
        assert_eq!(Record::decode(&bytes), Ok((r.clone(), LAST)));
        assert!((bytes.len() as u64) < MAX_ENCODED_BYTES);
    }
}

/// If this fails, files that players have saved can no longer be read. Make a
/// new format version instead.
#[test]
fn the_format_stays() {
    let bytes = sample().encode(LAST);
    let sum = checksum(&bytes[..bytes.len() - CHECK_BYTES]);
    assert_eq!((bytes.len(), sum), (532, 0xe2fa_d143_8d74_335b));
}

/// A moon of another planet makes a file of version 3, which older programs refuse as too
/// new; without one the version stays 2.
#[test]
fn moons_of_other_planets_have_a_version_of_their_own() {
    let version = |r: &Record| r.encode(LAST)[8];
    let mut rec = whole_sample();
    assert_eq!(version(&rec), 2);
    let rhea = Body {
        look: Look(14),
        radius: 1e-6,
        ..body(101, 1e-9, 2.0)
    };
    rec.push(rec.end, Deed::Add(rhea)).unwrap();
    let bytes = rec.encode(LAST);
    assert_eq!(version(&rec), 3);
    assert_eq!(Record::decode(&bytes), Ok((rec.clone(), LAST)));
    let unknown = Body {
        id: 102,
        look: Look(Look::LAST.0 + 1),
        ..rhea
    };
    assert!(rec.push(rec.end, Deed::Add(unknown)).is_err());
    // No file has the version of another.
    for (mut b, version) in [(bytes, 2), (whole_sample().encode(LAST), 3)] {
        b[8] = version;
        seal(&mut b);
        assert!(Record::decode(&b).is_err());
    }
}

/// One of everything in a run where everything is a body.
fn whole_sample() -> Record {
    let globe = |id, look, gm, x| Body {
        look: Look(look),
        radius: 1e-4,
        ..body(id, gm, x)
    };
    let start = Start {
        whole: true,
        bodies: vec![globe(0, 6, 1e-3, 1.0), globe(6, 3, 3e-6, 0.2)],
        ..start()
    };
    let mut rec = Record::new(start, sample().receipt).unwrap();
    let (r, v) = (Vec3::new(1e-6, 0.0, 0.0), Vec3::new(0.0, 0.5, 0.1));
    let weigh = |id, before, after| Deed::Mass {
        id,
        before,
        after,
        radius: 2e-4,
    };
    let heavy = 1.0 + 3e-6;
    for (tick, deed) in [
        (0, Deed::Add(globe(100, 0, 0.5, -3.0))),
        // In the middle of a day, and into the Sun itself.
        (77, Deed::Move { id: 6, r, v }),
        (
            128,
            Deed::Ended {
                id: 6,
                how: End::HitPlanet,
            },
        ),
        (128, weigh(SUN, heavy, GHOST)),
        (129, Deed::Move { id: SUN, r, v }),
        (129, weigh(0, 1e-3, 1.0)),
        (
            192,
            Deed::Ended {
                id: 100,
                how: End::Merged { into: 0 },
            },
        ),
        (300, Deed::Remove { id: 0 }),
    ] {
        rec.push(tick, deed).unwrap();
    }
    assert_eq!(rec.mass_of(SUN), Some(GHOST));
    for (deed, why) in [
        (Deed::Remove { id: SUN }, "put away"),
        (weigh(SUN, 1.0, 2.0), "another mass"),
        (Deed::Add(globe(101, 22, 0.5, 1.0)), "looks like"),
        (Deed::Add(body(101, 0.5, 1.0)), "looks like"),
        (
            Deed::Add(Body {
                radius: f64::NAN,
                ..globe(101, 0, 0.5, 1.0)
            }),
            "size",
        ),
    ] {
        let e = rec.push(300, deed).unwrap_err().to_string();
        assert!(e.contains(why), "{e}");
    }
    rec.reach(9001);
    rec
}

/// The version alone says whether worlds break in a run: those of 0.4 have 1 to 3, so they join
/// there, and their bytes stay as they were.
#[test]
fn only_a_new_run_has_worlds_that_break() {
    for old in [sample(), whole_sample()] {
        let bytes = old.encode(LAST);
        assert!(bytes[8] < 4 && !old.breaks());
        let (back, last) = Record::decode(&bytes).unwrap();
        assert!(!back.breaks());
        assert_eq!(back.encode(last), bytes);
    }
    let mut new = whole_sample();
    new.set_breaks(true);
    let bytes = new.encode(LAST);
    assert_eq!(bytes[8], 4);
    let (back, last) = Record::decode(&bytes).unwrap();
    assert!(back.breaks());
    assert_eq!((back.events(), back.encode(last)), (new.events(), bytes));
    // Where only some bodies are in the run, nothing breaks.
    let mut some = sample();
    some.set_breaks(true);
    assert!(!some.breaks());
}

/// Version 2 comes back as it was too, and stays. A program that knows only the first
/// reads its number and says so; that check is the one in `decode`.
#[test]
fn a_whole_run_has_a_version_of_its_own() {
    let r = whole_sample();
    let bytes = r.encode(LAST);
    assert_eq!(bytes[8..12], [2, 0, 0, 0]);
    assert_eq!(Record::decode(&bytes), Ok((r.clone(), LAST)));
    let sum = checksum(&bytes[..bytes.len() - CHECK_BYTES]);
    assert_eq!((bytes.len(), sum), (596, 0xace7_b993_c34f_6778));
    // The other's number on it: not one of them can be read as the other.
    for (mut b, version) in [(bytes, 1), (sample().encode(LAST), 2)] {
        b[8] = version;
        seal(&mut b);
        assert!(Record::decode(&b).is_err());
    }
    let mut full = r;
    for k in 101..121 {
        let one = Body {
            look: Look::STAR,
            radius: 1e-4,
            ..body(k, 1e-6, k as f64)
        };
        full.push(9001, Deed::Add(one)).unwrap();
    }
    let e = full
        .push(9001, Deed::Add(full.start.bodies[0]))
        .unwrap_err();
    assert!(e.to_string().contains("twenty"), "{e}");
}

/// Any one byte changed, and any part cut off or added, is refused.
#[test]
fn damage_is_refused() {
    let bytes = whole_sample().encode(LAST);
    for k in 0..bytes.len() {
        assert!(Record::decode(&bytes[..k]).is_err(), "{k} bytes");
        for bit in [1, 0x80] {
            let mut b = bytes.clone();
            b[k] ^= bit;
            assert!(Record::decode(&b).is_err(), "byte {k}");
        }
    }
    let mut b = bytes.clone();
    b.push(0);
    assert!(Record::decode(&b).is_err());
    let e = Record::decode(&bytes[..bytes.len() / 2]).unwrap_err();
    assert!(e.to_string().contains("damaged"), "{e}");
}

/// Give a changed file the checksum that fits.
fn seal(b: &mut [u8]) {
    let n = b.len() - CHECK_BYTES;
    let sum = checksum(&b[..n]);
    b[n..].copy_from_slice(&sum.to_le_bytes());
}

/// Whatever is in a file whose checksum fits: no crash, no huge allocation, and
/// what is taken is valid.
#[test]
fn a_forged_file_does_no_harm() {
    forge(&sample().encode(LAST), 7);
    forge(&whole_sample().encode(LAST), 8);
}

fn forge(good: &[u8], events: u64) {
    let mut g = Rng::new(9);
    let mut any = |n: usize| (g.next_u64() % n as u64) as usize;
    let (mut taken, mut refused) = (0, 0);
    for _ in 0..200_000 {
        let mut b = good.to_vec();
        for _ in 0..1 + any(3) {
            let k = 12 + any(b.len() - 12);
            b[k] = [0, 0xff, any(256) as u8, b[k] ^ 1][any(4)];
        }
        if any(8) == 0 {
            b.truncate(20 + any(b.len() - 20));
        }
        seal(&mut b);
        match Record::decode(&b) {
            Ok((r, last)) => {
                taken += 1;
                assert!(r.encode(last) == b, "it says all that it was");
                assert!(r.start.asteroids <= MAX_ASTEROIDS && r.end <= MAX_TICK);
                assert!(r.events.iter().all(|e| e.tick <= r.end));
            }
            Err(_) => refused += 1,
        }
    }
    println!("{taken} taken, {refused} refused");
    assert!(taken > 1000 && refused > 50_000);

    // Counts far beyond what is there.
    let seven = events.to_le_bytes();
    let count = (60..good.len()).find(|&k| good[k..].starts_with(&seven));
    let count = count.expect("the number of events");
    for n in [0, events - 1, events + 1, 1 << 20, u64::MAX] {
        let mut b = good.to_vec();
        b[count..count + 8].copy_from_slice(&n.to_le_bytes());
        seal(&mut b);
        assert!(Record::decode(&b).is_err(), "{n}");
    }
}

/// Two bodies almost in one place at the start: the steps of the planets would
/// be so small that following them takes for ever. Refused before any is taken.
#[test]
fn a_start_with_bodies_on_top_of_each_other_is_refused() {
    let record = |apart: f64| {
        let mut s = start();
        s.bodies[1].r = s.bodies[0].r + Vec3::new(0.0, apart, 0.0);
        Record::new(s, Receipt::default())
    };
    assert!(record(1.001 * NEAREST).is_ok());
    for apart in [0.0, 1e-300, 1e-9, 0.999 * NEAREST] {
        let e = record(apart).unwrap_err();
        assert!(e.to_string().contains("too close"), "{e}");
    }
    // The same in a file.
    let mut sound = sample();
    sound.start.bodies[1].r = sound.start.bodies[0].r;
    let e = Record::decode(&sound.encode(LAST)).unwrap_err();
    assert!(matches!(e, BeltError::Start(_)), "{e}");
}

/// Each says what the other's file is, whatever else is in it.
#[test]
fn ring_and_belt_refuse_each_other_by_name() {
    let belt = sample().encode(LAST);
    let e = Replay::decode(&belt).unwrap_err();
    assert_eq!(e, ReplayError::Belt);
    assert!(e.to_string().contains("asteroid belt, not a ring"), "{e}");
    let header = Header::ring(1, 16).unwrap();
    let mut ring = Replay::new(header, vec![], Receipt::default()).unwrap();
    for _ in 0..2 {
        let e = Record::decode(&ring.encode()).unwrap_err();
        assert_eq!(e, BeltError::Ring);
        assert!(e.to_string().contains("ring, not an asteroid belt"), "{e}");
        ring.add_checksum();
    }
    for junk in [&b""[..], b"COSMOS", b"\x89PNG\r\n\x1a\n and more"] {
        assert_eq!(Record::decode(junk), Err(BeltError::NotABelt));
    }
    let mut newer = belt;
    newer[8] = 5;
    let e = Record::decode(&newer).unwrap_err();
    assert_eq!(e, BeltError::Newer("format version", 5));
}

#[test]
fn impossible_changes_are_refused_and_change_nothing() {
    let mut rec = sample();
    let was = rec.clone();
    let put = |r, v| Deed::Move { id: 100, r, v };
    let at = Vec3::new(1.0, 0.0, 0.0);
    let nan = Vec3::new(f64::NAN, 0.0, 0.0);
    let mass = |before, after| mass(100, before, after);
    let into = |into| Deed::Ended {
        id: 100,
        how: End::Merged { into },
    };
    for (tick, deed) in [
        (650 * DAY, Deed::Remove { id: 100 }),
        (9000 * DAY + 1, Deed::Remove { id: 100 }),
        (MAX_TICK + 1, Deed::Remove { id: 100 }),
        (9000 * DAY, Deed::Remove { id: 0 }),
        (9000 * DAY, Deed::Remove { id: 7 }),
        (9000 * DAY, Deed::Add(body(101, 0.5, 1.0))),
        (9000 * DAY, Deed::Add(body(103, 0.5, 1.0))),
        (9000 * DAY, Deed::Add(body(102, -1.0, 1.0))),
        (9000 * DAY, Deed::Add(body(102, 101.0, 1.0))),
        (9000 * DAY, Deed::Add(body(102, f64::NAN, 1.0))),
        (9000 * DAY, put(at * 1e-3, at)),
        (9000 * DAY, put(at * 1e5, at)),
        (9000 * DAY, put(nan, at)),
        (9000 * DAY, put(at, nan)),
        (9000 * DAY, put(at, at * 101.0)),
        (9000 * DAY, mass(0.5, 0.1)),
        (9000 * DAY, mass(0.35, 0.35)),
        (9000 * DAY, into(100)),
        (9000 * DAY, into(1)),
    ] {
        assert!(rec.push(tick, deed).is_err(), "{deed:?}");
        assert_eq!(rec, was, "{deed:?}");
    }
    for k in 102..109 {
        rec.push(9000 * DAY, Deed::Add(body(k, 0.0, k as f64)))
            .unwrap();
    }
    assert!(
        rec.push(9000 * DAY, Deed::Add(body(109, 0.5, 1.0)))
            .is_err()
    );
}

#[test]
fn a_cut_record_is_one_that_never_went_on() {
    let whole = sample();
    for (tick, events) in [(0, 0), (0, 1), (600, 1), (650, 3), (656, 5), (9000, 7)] {
        let tick = tick * DAY;
        let cut = whole.cut(tick, events);
        let mut plain = Record::new(whole.start.clone(), whole.receipt.clone()).unwrap();
        for e in &whole.events[..events] {
            plain.push(e.tick, e.deed).unwrap();
        }
        plain.reach(tick);
        assert_eq!(cut, plain);
        assert_eq!(cut.encode(LAST), plain.encode(LAST));
    }
    assert_eq!(whole.cut(9000 * DAY, 7), whole);
}
