//! Systems that the player builds: version 4 (research/notes/own-system.md).

use super::*;

fn globe(id: u32, look: u8, gm: f64, x: f64) -> Body {
    Body {
        look: Look(look),
        radius: 1e-4,
        ..body(id, gm, x)
    }
}

fn looks(id: u32, look: u8) -> Deed {
    Deed::Look {
        id,
        look: Look(look),
        radius: 2e-4,
    }
}

/// One of everything: an Earth that is dressed as Mars and falls into Jupiter, a star that
/// is put away, and another in its place.
fn own_sample() -> Record {
    let mut rec = Record::new(Start::empty(), sample().receipt).unwrap();
    let (r, v) = (Vec3::new(0.4, 0.0, 0.0), Vec3::new(0.0, 0.5, 0.1));
    let weigh = |id, before, after| Deed::Mass {
        id,
        before,
        after,
        radius: 2e-4,
    };
    let how = End::Merged { into: 101 };
    for (tick, deed) in [
        (0, Deed::Add(globe(100, 3, 3e-6, 0.2))),
        (0, Deed::Add(globe(101, 6, 1e-3, 1.0))),
        (77, looks(100, 5)),
        (90, looks(101, 14)),
        (128, Deed::Ended { id: 100, how }),
        (128, weigh(SUN, 1.0, GHOST)),
        (300, Deed::Move { id: SUN, r, v }),
        (300, weigh(SUN, GHOST, 0.5)),
        (300, Deed::Remove { id: 101 }),
    ] {
        rec.push(tick, deed).unwrap();
    }
    rec.reach(9001);
    rec
}

/// It comes back as it was, and stays. Every such file has version 4, also an empty one:
/// programs from before say that they do not know it.
#[test]
fn a_system_of_ones_own_has_a_version_of_its_own() {
    let empty = Record::new(Start::empty(), Receipt::default()).unwrap();
    let full = own_sample();
    for r in [&empty, &full] {
        let bytes = r.encode(LAST);
        assert!(r.is_own() && r.is_whole());
        assert_eq!(bytes[8..16], [4, 0, 0, 0, 3, 0, 0, 0]);
        assert_eq!(Record::decode(&bytes), Ok((r.clone(), LAST)));
        for version in [1, 2, 3] {
            let mut b = bytes.clone();
            b[8] = version;
            seal(&mut b);
            assert!(Record::decode(&b).is_err(), "{version}");
        }
    }
    let bytes = full.encode(LAST);
    let sum = checksum(&bytes[..bytes.len() - CHECK_BYTES]);
    assert_eq!((bytes.len(), sum), (501, 0x5763_5b37_c284_6bd4));
    // Nor is another file one of these because it says so.
    for other in [sample(), whole_sample()] {
        for kind in [other.encode(LAST)[12], 3] {
            let mut b = other.encode(LAST);
            (b[8], b[12]) = (4, kind);
            seal(&mut b);
            // A run with all its bodies may say so: then worlds break in it.
            let whole = other.is_whole() && kind != 3;
            match Record::decode(&b) {
                Ok((r, _)) => assert!(whole && r.breaks() && !r.is_own()),
                Err(_) => assert!(!whole, "{kind}"),
            }
        }
    }
}

/// Nothing but the star is there at the start, and the look of a thing changes only here,
/// and only to that of a world.
#[test]
fn what_an_own_system_refuses() {
    let empty = Start::empty();
    for bad in [
        Start {
            seed: 1,
            ..empty.clone()
        },
        Start {
            jupiter: -0.0,
            ..empty.clone()
        },
        Start {
            date: Some(2_461_396.5),
            ..empty.clone()
        },
        Start {
            catalogue: Some(3),
            ..empty.clone()
        },
        Start {
            bodies: vec![globe(0, 6, 1e-3, 1.0)],
            ..empty.clone()
        },
        Start {
            whole: false,
            ..empty
        },
    ] {
        assert!(
            Record::new(bad.clone(), Receipt::default()).is_err(),
            "{bad:?}"
        );
    }

    let mut whole = whole_sample();
    let id = 101;
    whole
        .push(9001, Deed::Add(globe(id, 3, 3e-6, 0.2)))
        .unwrap();
    let e = whole.push(9001, looks(id, 5)).unwrap_err().to_string();
    assert!(e.contains("another look"), "{e}");

    let mut own = own_sample();
    let id = own.next_id();
    own.push(9001, Deed::Add(globe(id, 3, 3e-6, 0.2))).unwrap();
    let was = own.clone();
    let sized = |radius| Deed::Look {
        id,
        look: Look(5),
        radius,
    };
    for bad in [
        looks(id, 0),
        looks(id, Look::LAST.0 + 1),
        looks(id, Look::NONE.0),
        looks(SUN, 5),
        looks(id + 1, 5),
        sized(0.0),
        sized(f64::NAN),
        sized(1.0),
    ] {
        assert!(own.push(9001, bad).is_err(), "{bad:?}");
        assert_eq!(own, was);
    }
    own.push(9001, looks(id, 5)).unwrap();
}

#[test]
fn a_forged_own_system_does_no_harm() {
    forge(&own_sample().encode(LAST), 9);
}
