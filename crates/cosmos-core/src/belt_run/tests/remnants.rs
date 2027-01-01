//! What is left of worlds that broke, in the file (research/notes/remnants.md).

use super::*;

fn left(iron: f64, ice: f64) -> Remnant {
    Remnant {
        iron,
        ice,
        turns: Vec3::new(3.0, -40.0, 5.5),
        stands: [0.5, -0.5, 0.5, 0.5],
    }
}

/// `r` with a world that broke at its end, as `cosmos_crash::handover::after` tells it.
fn broken(mut r: Record, id: u32) -> Record {
    let (tick, before) = (r.end, r.mass_of(id).unwrap());
    let next = r.next_id();
    let (at, v) = (Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.5, 0.0, 0.1));
    for deed in [
        Deed::Mass {
            id,
            before,
            after: 0.5 * before,
            radius: 1e-4,
        },
        Deed::Move { id, r: at, v },
        Deed::Remnant {
            id,
            of: left(0.7, 0.0),
        },
        Deed::Add(Body {
            look: Look(3),
            radius: 1e-4,
            ..body(next, 0.1 * before, 2.0)
        }),
        Deed::Remnant {
            id: next,
            of: left(0.0, 0.25),
        },
    ] {
        r.push(tick, deed).unwrap();
    }
    r.reach(tick + 1000);
    r
}

fn all() -> [Record; 2] {
    let mut whole = whole_sample();
    whole
        .push(
            9001,
            Deed::Add(Body {
                look: Look(3),
                radius: 1e-4,
                ..body(101, 3e-6, 1.0)
            }),
        )
        .unwrap();
    let mut own = Record::new(Start::empty(), sample().receipt).unwrap();
    own.push(
        5,
        Deed::Add(Body {
            look: Look(14),
            radius: 1e-4,
            ..body(100, 3e-6, 1.0)
        }),
    )
    .unwrap();
    [broken(whole, 101), broken(own, 100)]
}

/// Point 11: it comes back to the last bit, and the file says version 4, whatever the run
/// began from. Taken back to before the hit it is still a run in which worlds break.
#[test]
fn a_run_with_remnants_comes_back() {
    for r in all() {
        let bytes = r.encode(LAST);
        assert_eq!(bytes[8], 4);
        assert_eq!(Record::decode(&bytes), Ok((r.clone(), LAST)));
        assert!((bytes.len() as u64) < MAX_ENCODED_BYTES);
        for version in [1, 2, 3, 5] {
            let mut b = bytes.clone();
            b[8] = version;
            seal(&mut b);
            assert!(Record::decode(&b).is_err(), "{version}");
        }
        let is_left = |e: &Event| matches!(e.deed, Deed::Remnant { .. });
        let first = r.events.iter().position(is_left).unwrap();
        let cut = r.cut(r.events[first].tick, first);
        assert!(cut.breaks() && cut.encode(LAST)[8] == 4);
    }
    // If this fails, saved files can no longer be read.
    let bytes = all()[0].encode(LAST);
    let sum = checksum(&bytes[..bytes.len() - CHECK_BYTES]);
    assert_eq!((bytes.len(), sum), (1020, 0x693d_3fa2_7a36_e050));
}

#[test]
fn what_a_remnant_cannot_be() {
    let [mut whole, _] = all();
    let was = whole.clone();
    let tick = whole.end;
    let nan = f64::NAN;
    let good = left(0.3, 0.2);
    for (id, of, why) in [
        (SUN, good, "the Sun"),
        (77, good, "no such body"),
        (101, left(-0.1, 0.0), "made of"),
        (101, left(0.7, 0.4), "made of"),
        (101, left(nan, 0.0), "made of"),
        (
            101,
            Remnant {
                turns: Vec3::new(nan, 0.0, 0.0),
                ..good
            },
            "too fast",
        ),
        (
            101,
            Remnant {
                turns: Vec3::new(0.0, 2e6, 0.0),
                ..good
            },
            "too fast",
        ),
        (
            101,
            Remnant {
                stands: [0.0; 4],
                ..good
            },
            "stand",
        ),
    ] {
        let e = whole.push(tick, Deed::Remnant { id, of }).unwrap_err();
        assert!(e.to_string().contains(why), "{e}");
        assert_eq!(whole, was);
    }
    let mut old = sample();
    let e = old.push(old.end, Deed::Remnant { id: 101, of: good });
    assert!(e.is_err());
}

#[test]
fn a_forged_run_with_remnants_does_no_harm() {
    for r in all() {
        forge(&r.encode(LAST), r.events.len() as u64);
    }
}
