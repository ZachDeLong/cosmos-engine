//! Independent timeline tests for the replay record (OPUS-REPLAY Run 1, B).
//!
//! Every expected event below is written by hand from the shared acceptance
//! cases in docs/OPUS-REPLAY.md, not derived from the planner. An advance of
//! length N completes N steps; an edit at tick K happens after K completed
//! steps and before the next advance.
//!
//! Faithful playback carries unused frame budget forward as credit, so many
//! small frames add up to a whole recorded batch, which is then handed out in
//! one piece. Playback only starts after the regenerated fixture's initial
//! hash and timestep match the record.

/// Hand-written expected timeline entry.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ev {
    /// Advance by `steps`, ending at tick `end`.
    Adv { steps: u64, end: u64 },
    /// Mass edit applied at `tick` from `before` to `after`.
    Edit { tick: u64, before: f64, after: f64 },
}

const MOON: f64 = 1e-5;

/// Edit case: seed 12, advance 150, mass 6e-5, advance 250.
const EDIT_EXPECTED: [Ev; 3] = [
    Ev::Adv {
        steps: 150,
        end: 150,
    },
    Ev::Edit {
        tick: 150,
        before: MOON,
        after: 6e-5,
    },
    Ev::Adv {
        steps: 250,
        end: 400,
    },
];

/// Split case: seed 11 advances and their end ticks.
const SPLIT_STEPS: [u64; 9] = [1, 7, 13, 50, 3, 99, 1, 26, 200];
const SPLIT_ENDS: [u64; 9] = [1, 8, 21, 71, 74, 173, 174, 200, 400];

/// Pause case: mass 0, mass 0 (no-op), mass 1e-5 at tick 0; advance 1; mass 0.
const PAUSE_EXPECTED: [Ev; 4] = [
    Ev::Edit {
        tick: 0,
        before: MOON,
        after: 0.0,
    },
    Ev::Edit {
        tick: 0,
        before: 0.0,
        after: MOON,
    },
    Ev::Adv { steps: 1, end: 1 },
    Ev::Edit {
        tick: 1,
        before: MOON,
        after: 0.0,
    },
];

/// Off-by-one control: the same edit deliberately moved to tick 151. The
/// first boundary that differs from [`EDIT_EXPECTED`] is the first advance,
/// which ends at 151 instead of 150.
const EDIT_151_EXPECTED: [Ev; 3] = [
    Ev::Adv {
        steps: 151,
        end: 151,
    },
    Ev::Edit {
        tick: 151,
        before: MOON,
        after: 6e-5,
    },
    Ev::Adv {
        steps: 249,
        end: 400,
    },
];

use cosmos_core::ForceModel;
use cosmos_core::hash::state_hash;
use cosmos_core::replay::{
    Action, CloseRule, Event, Header, Kernel, MassEdit, MoonMove, Player, Receipt, Recorder,
    Replay, ReplayError, dispatches,
};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::ring_fixture;

/// Byte offsets of the version-1 layout, counted by hand from the format
/// documentation (empty receipt strings).
mod off {
    pub const VERSION: usize = 8;
    pub const TRACERS: usize = 24;
    /// magic 8 + version 4 + generator 4 + seed 8 + tracers 8 + units 1 +
    /// softening 1 + eps 8 + kernel 1 + encounter factor 8.
    pub const DT: usize = 51;
    pub const INITIAL_HASH: usize = 67;
    pub const RECEIPT: usize = 75;
    /// Event count with an empty receipt (three zero lengths).
    pub const EVENT_COUNT: usize = 87;
    pub const EVENTS: usize = 95;
    pub const ADVANCE_BYTES: usize = 8 + 1 + 8;
    pub const EDIT_BYTES: usize = 8 + 1 + 8 + 8 + 8;
}

fn header(seed: u64) -> Header {
    Header::ring(seed, 512).expect("standard ring header")
}

fn recorder(seed: u64) -> Recorder {
    Recorder::new(header(seed), Receipt::default()).expect("fresh recorder")
}

/// Convert recorded events to the hand-written form, tracking the tick.
fn timeline(events: &[Event]) -> Vec<Ev> {
    let mut tick = 0;
    events
        .iter()
        .map(|e| match *e {
            Event::Advance(n) => {
                tick += n;
                Ev::Adv {
                    steps: n,
                    end: tick,
                }
            }
            Event::Edit(m) => Ev::Edit {
                tick: m.tick,
                before: m.before,
                after: m.after,
            },
            Event::Move(_) | Event::Moons(_) => panic!("no moves in these cases"),
        })
        .collect()
}

/// Bit-exact comparison of hand-written and recorded timelines.
fn assert_timeline(events: &[Event], expected: &[Ev]) {
    let got = timeline(events);
    assert_eq!(got.len(), expected.len(), "{got:?} vs {expected:?}");
    for (g, e) in got.iter().zip(expected) {
        match (g, e) {
            (
                Ev::Edit {
                    tick: a,
                    before: b,
                    after: c,
                },
                Ev::Edit {
                    tick: x,
                    before: y,
                    after: z,
                },
            ) => {
                assert_eq!(a, x);
                assert_eq!(b.to_bits(), y.to_bits(), "before bits at tick {a}");
                assert_eq!(c.to_bits(), z.to_bits(), "after bits at tick {a}");
            }
            _ => assert_eq!(g, e),
        }
    }
}

fn edit(tick: u64, before: f64, after: f64) -> MassEdit {
    MassEdit {
        tick,
        before,
        after,
    }
}

/// Record the Edit case with the edit at `at`.
fn edit_case(at: u64) -> Replay {
    let mut r = recorder(12);
    r.advance(at).unwrap();
    assert_eq!(r.set_moon_mass(6e-5), Ok(true));
    r.advance(400 - at).unwrap();
    r.replay()
}

fn split_case() -> Replay {
    let mut r = recorder(11);
    for n in SPLIT_STEPS {
        r.advance(n).unwrap();
    }
    r.replay()
}

/// Run a player over a frame schedule; returns the actions of each frame.
fn play(replay: &Replay, budgets: &[u64]) -> Vec<Vec<Action>> {
    let mut p = player(replay);
    budgets.iter().map(|&b| p.frame(b)).collect()
}

/// A player for a record whose fixture verifies.
fn player(replay: &Replay) -> Player {
    Player::new(replay).expect("fixture verifies").0
}

/// Steps handed out by a list of actions.
fn spent(actions: &[Action]) -> u64 {
    actions
        .iter()
        .map(|a| match a {
            Action::Advance { steps, .. } => *steps,
            Action::Edit(_) | Action::Move(_) | Action::Moons(_) => 0,
        })
        .sum()
}

fn adv(start: u64, steps: u64) -> Action {
    Action::Advance { start, steps }
}

#[test]
fn header_preserves_fixture_identity() {
    let h = header(12);
    let sc = ring_fixture(512, 12, true);
    assert_eq!(h.seed, 12);
    assert_eq!(h.tracers, 512);
    assert_eq!(h.force, ForceModel::NEWTON_NBODY);
    assert_eq!(h.kernel, Kernel::WhPolar);
    assert_eq!(h.dt.to_bits(), (sc.period / 16.0).to_bits());
    assert_eq!(h.moon_mass.to_bits(), 1e-5f64.to_bits());
    assert_eq!(h.initial_hash, state_hash(&sc.state));
    let regenerated = h.scenario().expect("fixture regenerates");
    assert_eq!(state_hash(&regenerated.state), h.initial_hash);
    assert_ne!(header(11).initial_hash, h.initial_hash);
}

#[test]
fn edit_case_has_one_edit_at_150_and_ends_at_400() {
    let r = edit_case(150);
    assert_timeline(r.events(), &EDIT_EXPECTED);
    assert_eq!(r.final_tick(), 400);
    assert_eq!(r.edits().collect::<Vec<_>>(), vec![edit(150, MOON, 6e-5)]);
    assert_eq!(r.advances().collect::<Vec<_>>(), vec![150, 250]);

    // A single frame asking for 400 steps keeps both recorded advances.
    let frames = play(&r, &[400]);
    assert_eq!(
        frames,
        vec![vec![
            adv(0, 150),
            Action::Edit(edit(150, MOON, 6e-5)),
            adv(150, 250)
        ]]
    );
}

#[test]
fn off_by_one_control_differs_at_the_first_boundary() {
    let good = edit_case(150);
    let moved = edit_case(151);
    assert_timeline(moved.events(), &EDIT_151_EXPECTED);
    assert_eq!(moved.final_tick(), 400);
    assert_ne!(good, moved);
    assert_ne!(good.encode(), moved.encode());

    // The first differing boundary is the end of the first advance.
    let a = timeline(good.events());
    let b = timeline(moved.events());
    let first = a.iter().zip(&b).position(|(x, y)| x != y);
    assert_eq!(first, Some(0));
    assert_eq!(
        a[0],
        Ev::Adv {
            steps: 150,
            end: 150
        }
    );
    assert_eq!(
        b[0],
        Ev::Adv {
            steps: 151,
            end: 151
        }
    );

    // Under playback the shifted edit is applied one step later.
    let p = play(&moved, &[400]);
    assert_eq!(
        p,
        vec![vec![
            adv(0, 151),
            Action::Edit(edit(151, MOON, 6e-5)),
            adv(151, 249)
        ]]
    );
}

#[test]
fn split_case_preserves_every_batch() {
    let r = split_case();
    let ends: Vec<_> = timeline(r.events())
        .into_iter()
        .map(|e| match e {
            Ev::Adv { end, .. } => end,
            Ev::Edit { .. } => panic!("no edits in the split case"),
        })
        .collect();
    assert_eq!(ends, SPLIT_ENDS);
    assert_eq!(r.final_tick(), 400);
    assert_eq!(r.max_batch(), 200);

    let batches = |starts_steps: &[(u64, u64)]| -> Vec<Action> {
        starts_steps.iter().map(|&(s, n)| adv(s, n)).collect()
    };
    // One generous frame.
    assert_eq!(
        play(&r, &[400]),
        vec![batches(&[
            (0, 1),
            (1, 7),
            (8, 13),
            (21, 50),
            (71, 3),
            (74, 99),
            (173, 1),
            (174, 26),
            (200, 200)
        ])]
    );
    // Exactly 200 per frame: the first eight batches fill the first frame.
    assert_eq!(
        play(&r, &[200, 200]),
        vec![
            batches(&[
                (0, 1),
                (1, 7),
                (8, 13),
                (21, 50),
                (71, 3),
                (74, 99),
                (173, 1),
                (174, 26)
            ]),
            batches(&[(200, 200)]),
        ]
    );
    // 120 per frame with carried credit. Frame 1: 1+7+13+50+3 = 74, 46
    // left (99 waits). Frame 2: 46+120 = 166 pays 99+1+26 = 126, 40 left.
    // Frame 3: 160 < 200 waits. Frame 4: 280 pays the 200 batch.
    assert_eq!(
        play(&r, &[120, 120, 120, 120, 200, 200]),
        vec![
            batches(&[(0, 1), (1, 7), (8, 13), (21, 50), (71, 3)]),
            batches(&[(74, 99), (173, 1), (174, 26)]),
            vec![],
            batches(&[(200, 200)]),
            vec![],
            vec![],
        ]
    );
}

#[test]
fn pause_case_records_paused_edits_without_phantom_steps() {
    let mut r = recorder(12);
    // Paused at tick zero: two successful edits and one no-op.
    assert_eq!(r.set_moon_mass(0.0), Ok(true));
    assert_eq!(r.set_moon_mass(0.0), Ok(false));
    assert_eq!(r.set_moon_mass(1e-5), Ok(true));
    assert_eq!(r.tick(), 0);
    // A zero-step frame records nothing.
    r.advance(0).unwrap();
    assert_eq!(r.tick(), 0);
    // Unpause, advance 1, then an edit at the terminal tick.
    r.advance(1).unwrap();
    assert_eq!(r.set_moon_mass(0.0), Ok(true));
    let saved = r.replay();
    assert_timeline(saved.events(), &PAUSE_EXPECTED);
    assert_eq!(saved.final_tick(), 1);
    assert_eq!(saved.edits().filter(|e| e.tick == 0).count(), 2);
    assert_eq!(saved.edits().filter(|e| e.tick == 1).count(), 1);

    // Playback: a zero budget applies the tick-0 edits but no step.
    let mut p = player(&saved);
    assert_eq!(
        p.frame(0),
        vec![
            Action::Edit(edit(0, MOON, 0.0)),
            Action::Edit(edit(0, 0.0, MOON))
        ]
    );
    assert_eq!(p.tick(), 0);
    assert!(!p.is_finished());
    assert_eq!(p.frame(0), vec![]);
    assert_eq!(
        p.frame(1),
        vec![adv(0, 1), Action::Edit(edit(1, MOON, 0.0))]
    );
    assert_eq!(p.tick(), 1);
    assert!(p.is_finished());
    assert_eq!(p.frame(100), vec![]);

    // Reset starts a new record and leaves the saved one unchanged.
    let bytes = saved.encode();
    let mut fresh = recorder(12);
    assert_eq!(fresh.tick(), 0);
    assert_eq!(fresh.moon_mass().to_bits(), MOON.to_bits());
    fresh.advance(5).unwrap();
    r.advance(3).unwrap();
    assert_eq!(saved.encode(), bytes);
    assert_eq!(saved.final_tick(), 1);
    assert_eq!(fresh.replay().events(), &[Event::Advance(5)]);
}

#[test]
fn framing_waits_then_consumes_each_batch_once() {
    let r = edit_case(150);
    let mut p = player(&r);
    // 100 + 49 = 149 cannot afford the 150 batch; a paused frame adds none.
    assert_eq!(p.frame(100), vec![]);
    assert_eq!(p.frame(49), vec![]);
    assert_eq!(p.frame(0), vec![]);
    assert_eq!(p.tick(), 0);
    assert_eq!(p.credit(), 149);
    // One more step of budget pays for the whole batch, then the edit.
    assert_eq!(
        p.frame(1),
        vec![adv(0, 150), Action::Edit(edit(150, MOON, 6e-5))]
    );
    assert_eq!(p.tick(), 150);
    assert_eq!(p.credit(), 0);
    assert_eq!(p.frame(249), vec![]);
    assert_eq!(p.frame(0), vec![]);
    assert_eq!(p.tick(), 150);
    assert_eq!(p.credit(), 249);
    assert_eq!(p.frame(1), vec![adv(150, 250)]);
    assert!(p.is_finished());
    assert_eq!(p.tick(), 400);
    assert_eq!(p.frame(1000), vec![]);
    assert_eq!(p.tick(), 400);
}

#[test]
fn one_step_frames_consume_whole_150_and_250_batches() {
    // Seed 12, tick-150 edit, presented as 400 frames of one step each.
    let r = edit_case(150);
    let mut p = player(&r);
    for frame in 1..=400u64 {
        let actions = p.frame(1);
        match frame {
            150 => assert_eq!(
                actions,
                vec![adv(0, 150), Action::Edit(edit(150, MOON, 6e-5))]
            ),
            400 => assert_eq!(actions, vec![adv(150, 250)]),
            _ => assert_eq!(actions, vec![], "frame {frame}"),
        }
        let tick = match frame {
            0..150 => 0,
            150..400 => 150,
            _ => 400,
        };
        assert_eq!(p.tick(), tick, "tick after frame {frame}");
        assert_eq!(p.credit(), frame - tick, "credit after frame {frame}");
        assert_eq!(p.is_finished(), frame == 400);
    }
    // Further frames add no phantom ticks.
    for _ in 0..10 {
        assert_eq!(p.frame(1), vec![]);
    }
    assert_eq!(p.tick(), 400);

    // The off-by-one control: the moved edit lands on frame 151.
    let moved = edit_case(151);
    let mut p = player(&moved);
    let mut seen = Vec::new();
    for frame in 1..=400u64 {
        let actions = p.frame(1);
        if !actions.is_empty() {
            seen.push((frame, actions));
        }
    }
    assert_eq!(
        seen,
        vec![
            (151, vec![adv(0, 151), Action::Edit(edit(151, MOON, 6e-5))]),
            (400, vec![adv(151, 249)]),
        ]
    );
}

#[test]
fn pause_frames_between_one_step_frames_change_nothing() {
    let r = edit_case(150);
    let mut p = player(&r);
    for _ in 0..149 {
        assert_eq!(p.frame(1), vec![]);
        assert_eq!(p.frame(0), vec![]);
    }
    // 149 steps of credit never pay for 150, however many pauses follow.
    for _ in 0..1000 {
        assert_eq!(p.frame(0), vec![]);
    }
    assert_eq!((p.tick(), p.credit()), (0, 149));
    assert_eq!(
        p.frame(1),
        vec![adv(0, 150), Action::Edit(edit(150, MOON, 6e-5))]
    );
    assert_eq!((p.tick(), p.credit()), (150, 0));
}

#[test]
fn small_irregular_budgets_hand_out_exact_batches() {
    // Split case with budgets cycling 0, 1, 2, 3 (6 steps per four frames).
    // Batch ends 1, 8, 21, 71, 74, 173, 174, 200, 400 are paid once the
    // cumulative budget reaches them. Cumulative budget after frame f is
    // 6 * (f / 4) + [0, 0, 1, 3][f % 4].
    let r = split_case();
    let cumulative = |f: u64| 6 * (f / 4) + [0, 0, 1, 3][(f % 4) as usize];
    let mut p = player(&r);
    let mut f = 0u64;
    let mut paid_at = Vec::new();
    while !p.is_finished() {
        let budget = f % 4;
        f += 1;
        let actions = p.frame(budget);
        for a in &actions {
            match *a {
                Action::Advance { start, steps } => paid_at.push((f, start, steps)),
                _ => panic!("no edits in the split case"),
            }
        }
        assert_eq!(cumulative(f), p.tick() + p.credit(), "frame {f}");
        assert!(f < 1000, "playback stalled");
    }
    // Each batch is paid on the first frame f with cumulative(f) >= its
    // end tick, worked by hand: end 1 at f 2 (cum 1); 8 at f 7 (cum 9);
    // 21 at f 15 (cum 21); 71 at f 48 (cum 72); 74 at f 51 (cum 75);
    // 173 and 174 at f 116 (cum 174); 200 at f 135 (cum 201);
    // 400 at f 268 (cum 402).
    assert_eq!(
        paid_at,
        vec![
            (2, 0, 1),
            (7, 1, 7),
            (15, 8, 13),
            (48, 21, 50),
            (51, 71, 3),
            (116, 74, 99),
            (116, 173, 1),
            (135, 174, 26),
            (268, 200, 200),
        ]
    );
}

#[test]
fn irregular_frames_never_drop_edits_or_split_batches() {
    let mut rec = recorder(12);
    for (n, m) in [(3, 2e-5), (0, 3e-5), (40, 0.0), (1, 1e-5), (17, 5e-5)] {
        rec.advance(n).unwrap();
        assert_eq!(rec.set_moon_mass(m), Ok(true));
    }
    rec.advance(90).unwrap();
    let r = rec.replay();
    let expected: Vec<Action> = vec![
        adv(0, 3),
        Action::Edit(edit(3, MOON, 2e-5)),
        Action::Edit(edit(3, 2e-5, 3e-5)),
        adv(3, 40),
        Action::Edit(edit(43, 3e-5, 0.0)),
        adv(43, 1),
        Action::Edit(edit(44, 0.0, 1e-5)),
        adv(44, 17),
        Action::Edit(edit(61, 1e-5, 5e-5)),
        adv(61, 90),
    ];
    // Deterministic pseudo-random budgets in 0..=120, including zeros.
    for seed in 1..=20u64 {
        let mut x = seed;
        let mut p = player(&r);
        let mut got = Vec::new();
        let mut frames = 0;
        let (mut granted, mut used) = (0u64, 0u64);
        while !p.is_finished() {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let budget = (x >> 33) % 121;
            let actions = p.frame(budget);
            granted += budget;
            used += spent(&actions);
            // Never spends budget it was not given; unused budget is kept.
            assert!(used <= granted, "overspent {used} > {granted}");
            assert_eq!(p.tick(), used);
            assert_eq!(p.credit(), granted - used);
            // ...and a batch it can afford is never left waiting.
            if let Some(n) = p.next_batch() {
                assert!(p.credit() < n, "batch of {n} left with credit");
            }
            got.extend(actions);
            frames += 1;
            assert!(frames < 10_000, "playback stalled");
        }
        assert_eq!(got, expected, "schedule seed {seed}");
        assert_eq!(used, 151);
    }
}

#[test]
fn round_trip_preserves_events_and_batches() {
    let receipt = Receipt {
        revision: "74799dd".into(),
        backend: "test".into(),
        driver: "none".into(),
    };
    let mut rec = Recorder::new(header(12), receipt.clone()).unwrap();
    rec.advance(150).unwrap();
    rec.set_moon_mass(6e-5).unwrap();
    rec.advance(250).unwrap();
    rec.set_moon_mass(0.0).unwrap();
    let r = rec.replay();
    let back = Replay::decode(&r.encode()).expect("round trip");
    assert_eq!(back, r);
    assert_eq!(back.receipt(), &receipt);
    assert_eq!(back.header().initial_hash, r.header().initial_hash);
    assert_eq!(back.encode(), r.encode());
    assert_eq!(play(&back, &[400, 400]), play(&r, &[400, 400]));
    assert_eq!(
        play(&back, &[400]),
        vec![vec![
            adv(0, 150),
            Action::Edit(edit(150, MOON, 6e-5)),
            adv(150, 250),
            Action::Edit(edit(400, 6e-5, 0.0)),
        ]]
    );

    for r in [split_case(), edit_case(151)] {
        let back = Replay::decode(&r.encode()).unwrap();
        assert_eq!(back, r);
        assert_eq!(
            play(&back, &[64, 64, 64, 64, 200]),
            play(&r, &[64, 64, 64, 64, 200])
        );
    }
}

#[test]
fn layout_offsets_match_the_documented_format() {
    let r = edit_case(150);
    let b = r.encode();
    assert_eq!(&b[..8], b"COSMOSRP");
    assert_eq!(
        u32::from_le_bytes(b[off::VERSION..off::VERSION + 4].try_into().unwrap()),
        1
    );
    assert_eq!(
        u64::from_le_bytes(b[off::TRACERS..off::TRACERS + 8].try_into().unwrap()),
        512
    );
    assert_eq!(
        u64::from_le_bytes(
            b[off::INITIAL_HASH..off::INITIAL_HASH + 8]
                .try_into()
                .unwrap()
        ),
        r.header().initial_hash
    );
    assert_eq!(&b[off::RECEIPT..off::EVENT_COUNT], &[0u8; 12]);
    assert_eq!(
        u64::from_le_bytes(b[off::EVENT_COUNT..off::EVENTS].try_into().unwrap()),
        3
    );
    assert_eq!(
        b.len(),
        off::EVENTS + 2 * off::ADVANCE_BYTES + off::EDIT_BYTES + 8
    );
    assert_eq!(
        u64::from_le_bytes(b[b.len() - 8..].try_into().unwrap()),
        400
    );
}

/// The checksum of formats 1 and 3: where it is stored, what a record without
/// one looks like, and that damage cannot change the run.
#[test]
fn a_checksum_finds_damage_and_older_readers_still_accept_the_file() {
    let by = Receipt {
        revision: "0123456789ab (cosmos-viewer)".into(),
        backend: "a card".into(),
        driver: "a driver".into(),
    };
    let mut rec = Recorder::new(header(12), by.clone()).unwrap();
    for version in [1, 3] {
        rec.advance(150).unwrap();
        rec.set_moon_mass(6e-5 * f64::from(version)).unwrap();
        if version == 3 {
            rec.move_moon([0.7, 0.0]).unwrap();
        }
        let plain = rec.replay();
        let mut run = plain.clone();
        run.add_checksum();
        let bytes = run.encode();
        assert_eq!(bytes[off::VERSION], version);

        // All that differs is the revision text, 23 bytes longer.
        let (at, old) = (off::RECEIPT + 4 + by.revision.len(), plain.encode());
        let text = std::str::from_utf8(&bytes[at..at + 23]).unwrap();
        let digits = text.strip_prefix(" check:").unwrap();
        assert!(digits.bytes().all(|d| d.is_ascii_hexdigit()));
        assert_eq!(bytes[off::RECEIPT + 4..at], old[off::RECEIPT + 4..at]);
        assert_eq!(bytes[at + 23..], old[at..]);

        // It is not part of the receipt, and saving again keeps every byte.
        let back = Replay::decode(&bytes).unwrap();
        assert_eq!((&back, back.receipt()), (&run, &by));
        assert_eq!(back.encode(), bytes);
        assert_eq!(Replay::decode(&old).unwrap().encode(), old);

        // Damage to the mark itself hides the checksum, and then the run must
        // be the same. Everywhere else it is found.
        for (k, bit) in (0..bytes.len()).flat_map(|k| (0..8).map(move |b| (k, b))) {
            let mut bad = bytes.clone();
            bad[k] ^= 1 << bit;
            if let Ok(r) = Replay::decode(&bad) {
                assert!((at..at + 7).contains(&k), "byte {k} bit {bit}");
                assert_eq!((r.header(), r.events()), (run.header(), run.events()));
            }
        }
        // For example the mass of the last edit, which nothing else guards.
        let edit = bytes.len() - 8 - if version == 3 { 49 } else { 0 } - 8;
        for (file, ok) in [(&old, true), (&bytes, false)] {
            let mut bad = file.clone();
            let last = edit + bad.len() - bytes.len();
            bad[last] ^= 1;
            assert_eq!(Replay::decode(&bad).is_ok(), ok, "format {version}");
        }
        assert!(run.to_string().contains("(cosmos-viewer)"));
    }
}

fn put_u64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

#[test]
fn decode_rejects_malformed_bytes() {
    let good = edit_case(150).encode();
    let decode = |b: &[u8]| Replay::decode(b);

    // Every truncation fails cleanly.
    for n in 0..good.len() {
        assert!(decode(&good[..n]).is_err(), "prefix {n} accepted");
    }
    assert!(matches!(
        decode(&good[..good.len() - 1]),
        Err(ReplayError::Truncated { .. })
    ));
    assert!(matches!(
        decode(&good[..off::EVENTS + 4]),
        Err(ReplayError::Truncated { .. })
    ));

    let mut b = good.clone();
    b[0] = b'X';
    assert_eq!(decode(&b), Err(ReplayError::BadMagic));

    let mut b = good.clone();
    b[off::VERSION..off::VERSION + 4].copy_from_slice(&6u32.to_le_bytes());
    assert_eq!(decode(&b), Err(ReplayError::UnsupportedVersion(6)));

    // Version 2 is only for records that move the moon.
    let mut b = good.clone();
    b[off::VERSION..off::VERSION + 4].copy_from_slice(&2u32.to_le_bytes());
    assert_eq!(
        decode(&b),
        Err(ReplayError::HeaderMismatch("format version"))
    );

    let mut b = good.clone();
    b.push(0);
    assert!(matches!(decode(&b), Err(ReplayError::TrailingBytes { .. })));

    // Unknown event tag on the first event.
    let mut b = good.clone();
    b[off::EVENTS + 8] = 9;
    assert!(matches!(decode(&b), Err(ReplayError::UnknownCode { .. })));

    // Duplicate and skipped sequence numbers on the second event.
    let second = off::EVENTS + off::ADVANCE_BYTES;
    let mut b = good.clone();
    put_u64(&mut b, second, 0);
    assert!(matches!(
        decode(&b),
        Err(ReplayError::SequenceDuplicate { .. })
    ));
    let mut b = good.clone();
    put_u64(&mut b, second, 5);
    assert_eq!(
        decode(&b),
        Err(ReplayError::SequenceGap {
            expected: 1,
            found: 5
        })
    );

    // Zero advance in the first event.
    let mut b = good.clone();
    put_u64(&mut b, off::EVENTS + 9, 0);
    assert_eq!(decode(&b), Err(ReplayError::ZeroAdvance { seq: 0 }));

    // Inconsistent final tick.
    let mut b = good.clone();
    let end = b.len() - 8;
    put_u64(&mut b, end, 401);
    assert!(matches!(
        decode(&b),
        Err(ReplayError::FinalTickMismatch { .. })
    ));

    // Non-finite and negative edit masses (after field of the edit).
    let after = second + 8 + 1 + 8 + 8;
    for bad in [f64::NAN, f64::INFINITY, -6e-5, -0.0] {
        let mut b = good.clone();
        put_u64(&mut b, after, bad.to_bits());
        assert!(
            matches!(decode(&b), Err(ReplayError::InvalidMass { seq: 1, .. })),
            "accepted mass {bad}"
        );
    }

    // Edit before-value that disagrees with the mass in effect.
    let mut b = good.clone();
    put_u64(&mut b, second + 8 + 1 + 8, 2e-5f64.to_bits());
    assert!(matches!(
        decode(&b),
        Err(ReplayError::InconsistentBefore { seq: 1, .. })
    ));

    // Edit tick that disagrees with completed steps.
    let mut b = good.clone();
    put_u64(&mut b, second + 8 + 1, 151);
    assert!(matches!(
        decode(&b),
        Err(ReplayError::EditTickMismatch { seq: 1, .. })
    ));

    // Huge declared sizes fail without allocating.
    let mut b = good.clone();
    put_u64(&mut b, off::EVENT_COUNT, u64::MAX);
    assert!(decode(&b).is_err());
    let mut b = good.clone();
    put_u64(&mut b, off::TRACERS, u64::MAX);
    assert!(matches!(decode(&b), Err(ReplayError::TooLarge { .. })));
    let mut b = good.clone();
    b[off::RECEIPT..off::RECEIPT + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(&b).is_err());
}

#[test]
fn wrong_initial_hash_fails_before_simulation() {
    let mut b = edit_case(150).encode();
    let h = u64::from_le_bytes(
        b[off::INITIAL_HASH..off::INITIAL_HASH + 8]
            .try_into()
            .unwrap(),
    );
    put_u64(&mut b, off::INITIAL_HASH, h ^ 1);
    let r = Replay::decode(&b).expect("hash is checked against the regenerated fixture");
    assert_eq!(
        r.scenario().err(),
        Some(ReplayError::HashMismatch {
            expected: h ^ 1,
            found: h
        })
    );
    // Playback cannot start from it either.
    assert_eq!(
        Player::new(&r).err(),
        Some(ReplayError::HashMismatch {
            expected: h ^ 1,
            found: h
        })
    );

    // Header fields that disagree with the regenerated fixture.
    let mut h = header(12);
    h.dt *= 2.0;
    assert!(h.scenario().is_err());
    let mut h = header(12);
    h.moon_mass = 2e-5;
    assert!(h.scenario().is_err());
    let mut h = header(12);
    h.seed = 13;
    assert!(matches!(
        h.scenario(),
        Err(ReplayError::HashMismatch { .. })
    ));
}

#[test]
fn playback_requires_the_recorded_timestep_bit_for_bit() {
    // Seed 12, tick-150 edit, with a finite positive but wrong dt: the next
    // representable value above the recorded one. Hash and mass still match.
    let good = edit_case(150);
    let dt = good.header().dt;
    let wrong = f64::from_bits(dt.to_bits() + 1);
    assert!(wrong.is_finite() && wrong > dt);

    let mut b = good.encode();
    put_u64(&mut b, off::DT, wrong.to_bits());
    let r = Replay::decode(&b).expect("dt is checked against the regenerated fixture");
    assert_eq!(r.header().dt.to_bits(), wrong.to_bits());
    assert_eq!(r.header().initial_hash, good.header().initial_hash);
    assert_eq!(
        Player::new(&r).err(),
        Some(ReplayError::HeaderMismatch("timestep"))
    );

    // Same through Replay::new, and for a doubled timestep.
    for dt in [wrong, dt * 2.0] {
        let mut h = header(12);
        h.dt = dt;
        let r = Replay::new(h, good.events().to_vec(), Receipt::default()).unwrap();
        assert_eq!(
            Player::new(&r).err(),
            Some(ReplayError::HeaderMismatch("timestep"))
        );
    }

    // The untouched record verifies and returns the regenerated fixture.
    let (mut p, sc) = Player::new(&good).expect("fixture verifies");
    assert_eq!(state_hash(&sc.state), good.header().initial_hash);
    assert_eq!((sc.period / 16.0).to_bits(), dt.to_bits());
    assert_eq!(p.tick(), 0);
    assert_eq!(p.credit(), 0);
    assert_eq!(spent(&p.frame(400)), 400);
}

#[test]
fn zero_tracers_are_rejected_everywhere() {
    assert_eq!(Header::ring(12, 0).err(), Some(ReplayError::ZeroTracers));

    let mut h = header(12);
    h.tracers = 0;
    assert_eq!(h.validate(), Err(ReplayError::ZeroTracers));
    assert_eq!(h.scenario().err(), Some(ReplayError::ZeroTracers));
    assert_eq!(
        Recorder::new(h, Receipt::default()).err(),
        Some(ReplayError::ZeroTracers)
    );
    assert_eq!(
        Replay::new(h, vec![Event::Advance(1)], Receipt::default()).err(),
        Some(ReplayError::ZeroTracers)
    );

    let mut b = edit_case(150).encode();
    put_u64(&mut b, off::TRACERS, 0);
    assert_eq!(Replay::decode(&b).err(), Some(ReplayError::ZeroTracers));

    // One tracer is the smallest accepted count.
    assert_eq!(Header::ring(12, 1).unwrap().tracers, 1);
}

#[test]
fn replay_new_rejects_invalid_event_lists() {
    let h = header(12);
    let new = |events: Vec<Event>| Replay::new(h, events, Receipt::default());
    assert!(new(vec![]).is_ok());
    assert_eq!(
        new(vec![Event::Advance(0)]),
        Err(ReplayError::ZeroAdvance { seq: 0 })
    );
    assert_eq!(
        new(vec![Event::Advance(u64::MAX), Event::Advance(1)]),
        Err(ReplayError::Overflow { seq: 1 })
    );
    assert!(new(vec![Event::Advance(u64::MAX)]).is_ok());
    assert!(matches!(
        new(vec![Event::Edit(edit(0, MOON, f64::NAN))]),
        Err(ReplayError::InvalidMass { seq: 0, .. })
    ));
    assert!(matches!(
        new(vec![Event::Edit(edit(0, MOON, MOON))]),
        Err(ReplayError::NoOpEdit { seq: 0 })
    ));
    assert!(matches!(
        new(vec![Event::Edit(edit(0, 2e-5, 3e-5))]),
        Err(ReplayError::InconsistentBefore { seq: 0, .. })
    ));
    assert!(matches!(
        new(vec![
            Event::Advance(150),
            Event::Edit(edit(151, MOON, 6e-5))
        ]),
        Err(ReplayError::EditTickMismatch { seq: 1, .. })
    ));
}

#[test]
fn recorder_rejections_leave_state_unchanged() {
    let mut r = recorder(12);
    r.advance(10).unwrap();
    r.set_moon_mass(3e-5).unwrap();
    let before = r.replay();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e-5, -0.0] {
        assert!(r.set_moon_mass(bad).is_err(), "accepted {bad}");
    }
    r.advance(u64::MAX - 10).unwrap();
    let full = r.replay();
    assert!(matches!(r.advance(1), Err(ReplayError::Overflow { .. })));
    assert_eq!(r.tick(), u64::MAX);
    assert_eq!(r.moon_mass().to_bits(), 3e-5f64.to_bits());
    assert_eq!(r.replay(), full);
    assert_eq!(before.events().len() + 1, full.events().len());
    // A terminal-tick edit is still accepted at u64::MAX.
    assert_eq!(r.set_moon_mass(1e-5), Ok(true));
    assert_eq!(r.replay().final_tick(), u64::MAX);
}

#[test]
fn phase_clock_wrap_splits_dispatches_not_batches() {
    const WRAP: u64 = 1 << 32;
    const CAP: u64 = 2_147_483_647;
    let d = |s, n| dispatches(s, n).expect("fits in u64").collect::<Vec<_>>();
    assert_eq!(d(0, 0), vec![]);
    assert_eq!(d(0, 400), vec![(0, 400)]);
    assert_eq!(d(WRAP - 5, 10), vec![(WRAP - 5, 5), (WRAP, 5)]);
    assert_eq!(d(0, WRAP), vec![(0, CAP), (CAP, CAP), (2 * CAP, 2)]);
    assert_eq!(d(u64::MAX - 1, 1), vec![(u64::MAX - 1, 1)]);

    // Planner-only fixture straddling the wrap: one recorded batch stays one
    // planner action even though it needs two dispatches.
    let h = header(12);
    let r = Replay::new(
        h,
        vec![
            Event::Advance(WRAP - 3),
            Event::Edit(edit(WRAP - 3, MOON, 2e-5)),
            Event::Advance(10),
        ],
        Receipt::default(),
    )
    .unwrap();
    assert_eq!(r.final_tick(), WRAP + 7);
    let frames = play(&r, &[u64::MAX]);
    assert_eq!(
        frames,
        vec![vec![
            adv(0, WRAP - 3),
            Action::Edit(edit(WRAP - 3, MOON, 2e-5)),
            adv(WRAP - 3, 10)
        ]]
    );
    assert_eq!(d(WRAP - 3, 10), vec![(WRAP - 3, 3), (WRAP, 7)]);
    assert_eq!(d(0, WRAP - 3), vec![(0, CAP), (CAP, CAP - 1)]);
}

#[test]
fn dispatches_reject_u64_overflow_but_keep_32_bit_wrap() {
    const WRAP: u64 = 1 << 32;
    const CAP: u64 = 2_147_483_647;
    const MAX: u64 = u64::MAX;
    let d = |s, n| dispatches(s, n).expect("fits in u64").collect::<Vec<_>>();
    let overflow = |s: u64, n: u64| {
        assert_eq!(
            dispatches(s, n).err(),
            Some(ReplayError::DispatchOverflow { start: s, steps: n }),
            "start {s} steps {n}"
        );
    };

    // Ending exactly at u64::MAX is allowed; one step further is not.
    assert_eq!(d(MAX - 1, 1), vec![(MAX - 1, 1)]);
    assert_eq!(d(MAX, 0), vec![]);
    overflow(MAX, 1);
    overflow(MAX - 1, 2);
    overflow(1, MAX);
    overflow(MAX, MAX);
    overflow(MAX - WRAP, WRAP + 1);

    // The last 2^32 window, from its base to u64::MAX: no wrap inside, so
    // only the dispatch cap splits it, CAP + CAP + 1 = 2^32 - 1 steps.
    let base = MAX - WRAP + 1; // 2^64 - 2^32
    assert_eq!(base % WRAP, 0);
    assert_eq!(
        d(base, WRAP - 1),
        vec![(base, CAP), (base + CAP, CAP), (base + 2 * CAP, 1)]
    );
    overflow(base + 1, WRAP - 1);
    // Straddling that last wrap: 2 steps before it, then 2^32 - 2 = 2 CAP
    // after it, ending at u64::MAX - 1.
    assert_eq!(
        d(base - 2, WRAP),
        vec![(base - 2, 2), (base, CAP), (base + CAP, CAP)]
    );
    // Ordinary multiples of the 32-bit wrap still split.
    assert_eq!(d(3 * WRAP, 5), vec![(3 * WRAP, 5)]);
    assert_eq!(d(3 * WRAP - 1, 2), vec![(3 * WRAP - 1, 1), (3 * WRAP, 1)]);

    // A whole-range batch is accepted and split lazily; spot-check the head.
    let head: Vec<_> = dispatches(0, MAX).unwrap().take(4).collect();
    assert_eq!(head, vec![(0, CAP), (CAP, CAP), (2 * CAP, 2), (WRAP, CAP)]);
}

#[test]
fn retained_credit_saturates_without_phantom_ticks() {
    // A planner-only record using the whole u64 tick range.
    let r = Replay::new(
        header(12),
        vec![
            Event::Edit(edit(0, MOON, 2e-5)),
            Event::Advance(u64::MAX),
            Event::Edit(edit(u64::MAX, 2e-5, 0.0)),
        ],
        Receipt::default(),
    )
    .unwrap();
    let mut p = player(&r);
    assert_eq!(
        p.frame(u64::MAX - 1),
        vec![Action::Edit(edit(0, MOON, 2e-5))]
    );
    assert_eq!((p.tick(), p.credit()), (0, u64::MAX - 1));
    // Credit saturates instead of overflowing, and pays for the batch once.
    assert_eq!(
        p.frame(u64::MAX),
        vec![adv(0, u64::MAX), Action::Edit(edit(u64::MAX, 2e-5, 0.0))]
    );
    assert!(p.is_finished());
    assert_eq!(p.tick(), u64::MAX);
    assert_eq!(p.frame(u64::MAX), vec![]);
    assert_eq!(p.tick(), u64::MAX);

    // A record of edits only never advances, whatever the budget.
    let mut rec = recorder(12);
    rec.set_moon_mass(0.0).unwrap();
    rec.set_moon_mass(MOON).unwrap();
    let edits_only = rec.replay();
    assert_eq!(edits_only.final_tick(), 0);
    let frames = play(&edits_only, &[u64::MAX, u64::MAX, 7]);
    assert_eq!(
        frames,
        vec![
            vec![
                Action::Edit(edit(0, MOON, 0.0)),
                Action::Edit(edit(0, 0.0, MOON))
            ],
            vec![],
            vec![],
        ]
    );

    // Across every schedule above, handed-out steps total the final tick.
    for (r, budgets) in [
        (edit_case(150), vec![1u64; 400]),
        (split_case(), vec![3; 200]),
        (split_case(), vec![0, 199, 0, 1, 0, 200]),
    ] {
        let total: u64 = play(&r, &budgets).iter().map(|f| spent(f)).sum();
        assert_eq!(total, r.final_tick());
    }
}

/// ADR-038: a record with a move is version 3; its layout, round trip and
/// the refusals a damaged or hand-made file must get.
#[test]
fn moon_moves_round_trip_and_bad_ones_are_refused() {
    let mut r = recorder(12);
    r.advance(150).unwrap();
    let m = r.move_moon([0.5, 0.5]).unwrap();
    r.advance(50).unwrap();
    r.set_moon_mass(6e-5).unwrap();
    r.move_moon([-0.6, 0.0]).unwrap();
    r.advance(200).unwrap();
    let r = r.replay();
    let good = r.encode();
    assert_eq!(good[off::VERSION], 3);
    let back = Replay::decode(&good).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.encode(), good);
    assert_eq!(back.moves().next(), Some(m));
    assert!(r.to_string().contains("move at tick 150"));

    // Hand-counted layout: seq 8, tag 1, tick 8, x, y, vx, vy.
    let at = off::EVENTS + off::ADVANCE_BYTES;
    assert_eq!(good[at + 8], 3);
    let f = |k: usize| {
        f64::from_bits(u64::from_le_bytes(
            good[at + 17 + 8 * k..at + 25 + 8 * k].try_into().unwrap(),
        ))
    };
    assert_eq!([f(0), f(1), f(2), f(3)], [0.5, 0.5, m.vel[0], m.vel[1]]);
    // Speed of a circular orbit, by hand: sqrt((1 + 1e-5) / r).
    let v = ((1.0 + 1e-5) / 0.5f64.hypot(0.5)).sqrt();
    assert!((f(2).hypot(f(3)) - v).abs() < 1e-14);
    assert!(f(2) < 0.0 && f(3) > 0.0, "counter-clockwise");

    // Version 1 has no moves.
    let mut b = good.clone();
    b[off::VERSION] = 1;
    assert!(matches!(
        Replay::decode(&b),
        Err(ReplayError::UnknownCode {
            field: "event",
            code: 3
        })
    ));
    let mut b = good.clone();
    put_u64(&mut b, at + 9, 151);
    assert!(matches!(
        Replay::decode(&b),
        Err(ReplayError::EditTickMismatch { seq: 1, .. })
    ));
    for (k, bad) in [
        (0, f64::NAN),
        (0, 0.0),
        (1, 1.5),
        (2, f64::INFINITY),
        (3, -m.vel[1]),
        (3, m.vel[1] * 1.5),
    ] {
        let mut b = good.clone();
        put_u64(&mut b, at + 17 + 8 * k, bad.to_bits());
        assert!(
            matches!(
                Replay::decode(&b),
                Err(ReplayError::InvalidMove { seq: 1, .. })
            ),
            "field {k} = {bad} accepted"
        );
    }
    // Every radius the viewer can clamp to survives rounding.
    for i in 0..1000 {
        let a = i as f64 * 0.01;
        for r in [0.45, 1.0] {
            let p = [r * a.cos(), r * a.sin()];
            recorder(12).move_moon(p).unwrap();
        }
    }
    // Version 2 has the same layout, circular orbits only, and its own rule
    // for close tracers. It survives a round trip as version 2.
    let mut b = good.clone();
    b[off::VERSION] = 2;
    let old = Replay::decode(&b).unwrap();
    assert!(old.moves().all(|m| m.close == CloseRule::Remove));
    assert_eq!((old.format_version(), old.encode()), (2, b.clone()));
    assert_ne!(old, r);
    put_u64(&mut b, at + 17 + 8 * 3, (m.vel[1] * 1.001).to_bits());
    assert!(matches!(
        Replay::decode(&b),
        Err(ReplayError::InvalidMove { seq: 1, .. })
    ));
    b[off::VERSION] = 3;
    let thrown = Replay::decode(&b).unwrap();
    assert!(thrown.moves().next().unwrap().thrown_range(MOON).is_some());
    // One record cannot use both rules, and a file says 2 or 3 only with a
    // move in it.
    let mut late = m;
    late.tick = r.final_tick();
    let mixed = [old.events(), &[Event::Move(late)]].concat();
    assert!(matches!(
        Replay::new(*r.header(), mixed, Receipt::default()),
        Err(ReplayError::InvalidMove { .. })
    ));
    for v in [2, 3] {
        let mut b = recorder(12).replay().encode();
        b[off::VERSION] = v;
        assert_eq!(
            Replay::decode(&b),
            Err(ReplayError::HeaderMismatch("format version"))
        );
    }
    assert!(
        Replay::new(
            *r.header(),
            vec![Event::Move(MoonMove::circular(1, [0.7, 0.0], MOON))],
            Receipt::default()
        )
        .is_err()
    );
}

/// Orbit about planet and moon through `pos` at `vel`: semi-major axis,
/// eccentricity and angular momentum, by the textbook formulas.
fn orbit(pos: [f64; 2], vel: [f64; 2], mass: f64) -> (f64, f64, f64) {
    let mu = 1.0 + mass;
    let energy = 0.5 * (vel[0] * vel[0] + vel[1] * vel[1]) - mu / pos[0].hypot(pos[1]);
    let l = pos[0] * vel[1] - pos[1] * vel[0];
    let e2: f64 = 1.0 + 2.0 * energy * l * l / (mu * mu);
    (-mu / (2.0 * energy), e2.max(0.0).sqrt(), l)
}

/// Design check 3 of ADR-038: the record refuses what a throw may not do.
#[test]
fn the_record_refuses_throws_it_does_not_allow() {
    let v = ((1.0 + MOON) / 0.7f64).sqrt();
    let mut r = recorder(12);
    r.advance(10).unwrap();
    let before = r.replay();
    for (what, pos, vel) in [
        ("backward", [0.7, 0.0], [0.0, -v]),
        ("radial", [0.7, 0.0], [0.5, 0.0]),
        ("escaping", [0.7, 0.0], [0.0, 1.5 * v]),
        ("eccentricity 0.31", [0.7, 0.0], [0.0, 1.31f64.sqrt() * v]),
        (
            "pericentre 0.44",
            [0.7, 0.0],
            [0.0, (2.0 * 0.44 / 1.14f64).sqrt() * v],
        ),
        ("at 1.01", [1.01, 0.0], [0.0, 1.0]),
        ("at 0.44", [0.44, 0.0], [0.0, 1.6]),
        ("infinite", [0.7, 0.0], [0.0, f64::INFINITY]),
        ("not a number", [0.7, 0.0], [f64::NAN, v]),
    ] {
        let e = r.place_moon(pos, vel);
        assert!(
            matches!(e, Err(ReplayError::InvalidMove { seq: 1, .. })),
            "{what}: {e:?}"
        );
        assert_eq!(r.replay(), before, "{what}");
    }
    for (pos, vel) in [
        ([0.7, 0.0], [0.0, 1.299f64.sqrt() * v]),
        ([0.7, 0.0], [0.0, (2.0 * 0.46 / 1.16f64).sqrt() * v]),
    ] {
        r.place_moon(pos, vel).unwrap();
    }
}

/// The speed at the far point `r` of an orbit that comes as close as `near`.
fn speed_at_far(r: f64, near: f64) -> f64 {
    (2.0 * (1.0 + MOON) * near / (r * (r + near))).sqrt()
}

/// A moon farther out than 1 can be moved (ADR-053), by any method newer than
/// kicks and with one moon or several. The file is then in format 5, which
/// older programs refuse by its number. In the formats they do read, such a move
/// is refused as ever.
#[test]
fn a_move_from_far_out_is_for_format_5() {
    let (pos, vel) = ([0.0, -1.3], [speed_at_far(1.3, 0.9), 0.0]);
    let bad = |e: Result<(), ReplayError>| matches!(e, Err(ReplayError::InvalidMove { .. }));
    let first = MoonState {
        id: 0,
        mass: MOON,
        pos: [0.1, 1.2],
        vel: [-0.8, 0.0],
    };
    let hand_over = MoonEvent::HandOver { tick: 10, first };
    let (tick, id) = (10, 0);
    let far = MoonEvent::Move { tick, id, pos, vel };
    for (method, several) in [
        (TracerMethod::AboutMoons, false),
        (TracerMethod::AboutMoons, true),
        (TracerMethod::Solid, true),
    ] {
        let mut r = recorder(12);
        r.advance(10).unwrap();
        if several {
            r.moon_event(hand_over).unwrap();
        }
        let before = r.replay();
        let place = |r: &mut Recorder| match several {
            true => r.moon_event(far),
            false => r.place_moon(pos, vel).map(|_| ()),
        };
        assert!(bad(place(&mut r)), "by kicks");
        assert_eq!(r.replay(), before);
        r.set_method(method);
        place(&mut r).unwrap();
        r.advance(20).unwrap();
        let run = r.replay();
        let bytes = run.encode();
        assert_eq!((run.format_version(), bytes[off::VERSION]), (5, 5));
        assert_eq!(Replay::decode(&bytes).unwrap(), run);
        // The same events as an older program would have written them.
        r.set_method(TracerMethod::Kicks);
        let old = r.replay();
        assert_eq!(old.format_version(), if several { 4 } else { 3 });
        assert!(bad(Replay::decode(&old.encode()).map(drop)));
        assert!(bad(run.with_method(TracerMethod::Kicks).map(drop)));
    }
}

/// From far out, a move has the limits of a throw, and its orbit has to come
/// within 1.1. None leaves the planet or falls onto it.
#[test]
fn a_move_from_far_out_has_limits() {
    let mut r = recorder(12);
    r.set_method(TracerMethod::AboutMoons);
    r.advance(10).unwrap();
    let before = r.replay();
    let round = speed_at_far(1.3, 1.3);
    for (what, v) in [
        ("round", round),
        ("never within 1.1", speed_at_far(1.3, 1.101)),
        ("eccentricity 0.31", speed_at_far(1.3, 1.3 * 0.69 / 1.31)),
        ("onto the planet", speed_at_far(1.3, 0.2)),
        ("falling", 0.0),
        ("escaping", 1.5 * round),
        ("backward", -speed_at_far(1.3, 0.9)),
    ] {
        let e = r.place_moon([1.3, 0.0], [0.0, v]);
        assert!(
            matches!(e, Err(ReplayError::InvalidMove { seq: 1, .. })),
            "{what}: {e:?}"
        );
        assert_eq!(r.replay(), before, "{what}");
    }
    // As far out as such an orbit reaches: from 1.1 with an eccentricity of 0.3.
    let most = 1.1 * 1.3 / 0.7;
    for (far, near) in [(1.3, 1.1), (1.3, 0.75), (most, 1.1), (1.0 + 1e-6, 0.9)] {
        r.place_moon([far, 0.0], [0.0, speed_at_far(far, near)])
            .unwrap();
    }
    let e = r.place_moon([most + 1e-3, 0.0], [0.0, speed_at_far(most + 1e-3, 1.1)]);
    assert!(e.is_err(), "an eccentricity over 0.3");
    // A round orbit fits as far out as that.
    for (far, fits) in [
        (1.0 + 1e-6, true),
        (1.1 * (1.0 + 5e-10), true),
        (1.1 * (1.0 + 2e-9), false),
        (1.1 + 1e-6, false),
    ] {
        let e = r.place_moon([far, 0.0], [0.0, speed_at_far(far, far)]);
        assert_eq!(e.is_ok(), fits, "round at {far}");
    }
}

/// Any flick from any allowed place gives a recordable orbit, a gentle one is
/// not scaled, and a hard one ends on a limit rather than short of it.
#[test]
fn every_flick_gives_an_orbit_that_fits() {
    let mut scaled = 0;
    for i in 0..60 {
        for r in [0.45, 0.5, 0.7, 0.95, 1.0] {
            for (k, speed) in [1e-3, 0.02, 0.3, 2.0, 1e6].into_iter().enumerate() {
                let (a, b) = (i as f64 * 0.7, i as f64 * 1.3 + k as f64);
                let pos = [r * a.cos(), r * a.sin()];
                let push = [speed * b.cos(), speed * b.sin()];
                let m = MoonMove::thrown(0, pos, push, MOON);
                recorder(12).place_moon(m.pos, m.vel).unwrap();
                let (a, e, l) = orbit(m.pos, m.vel, MOON);
                let near = a * (1.0 - e);
                assert!(l > 0.0 && e < 0.3 + 1e-6 && near > 0.45 - 1e-6);
                let (a2, e2) = m.shape(MOON).unwrap();
                assert!((a - a2).abs() < 1e-9 && (e - e2).abs() < 1e-6);
                let c = MoonMove::circular(0, pos, MOON).vel;
                let got = [m.vel[0] - c[0], m.vel[1] - c[1]];
                // Never turned, only shortened.
                let along = (got[0] * push[0] + got[1] * push[1]) / speed;
                assert!((got[0].hypot(got[1]) - along).abs() < 1e-9 && along <= speed * 1.001);
                if along < 0.999 * speed {
                    scaled += 1;
                    assert!(e > 0.3 - 1e-6 || near < 0.45 + 1e-6, "{pos:?} {push:?}");
                }
            }
        }
    }
    assert!(scaled > 500, "{scaled}");
    // Letting go while still is exactly a drag, and so is nonsense.
    let c = MoonMove::circular(3, [0.7, 0.1], MOON);
    for push in [[0.0; 2], [f64::NAN, 0.1], [0.1, f64::INFINITY]] {
        assert_eq!(MoonMove::thrown(3, [0.7, 0.1], push, MOON), c);
    }
    assert_eq!(c.thrown_range(MOON), None);
}
