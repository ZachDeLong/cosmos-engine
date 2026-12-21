//! Independent tests for paired runs (MILESTONE-2-PLAN package A).
//!
//! Expected twin events, boundaries and first differing ticks are written
//! by hand from the plan's rules, not derived from `pair.rs`:
//! control = one tick-0 edit to 0 plus identical advances; unedited twin =
//! the same advances with every edit removed.

use cosmos_core::pair::{
    Pair, Twin, boundaries, first_input_difference, no_moon_control, same_boundaries, twin,
    unedited_twin,
};
use cosmos_core::replay::{Event, Header, MassEdit, MoonMove, Receipt, Recorder, Replay};
use cosmos_core::session::{RingBackend, Session};

const MOON: f64 = 1e-5;

fn edit(tick: u64, before: f64, after: f64) -> Event {
    Event::Edit(MassEdit {
        tick,
        before,
        after,
    })
}

fn receipt() -> Receipt {
    Receipt {
        revision: "m2-test".into(),
        backend: "cpu".into(),
        driver: "none".into(),
    }
}

/// Build a record by hand-writing its events.
fn record(seed: u64, events: &[Event]) -> Replay {
    Replay::new(Header::ring(seed, 32).unwrap(), events.to_vec(), receipt()).unwrap()
}

fn edit12() -> Replay {
    record(
        12,
        &[
            Event::Advance(150),
            edit(150, MOON, 6e-5),
            Event::Advance(250),
        ],
    )
}

fn split11() -> Replay {
    let steps = [1, 7, 13, 50, 3, 99, 1, 26, 200];
    record(11, &steps.map(Event::Advance))
}

fn pause12() -> Replay {
    record(
        12,
        &[
            edit(0, MOON, 0.0),
            edit(0, 0.0, MOON),
            Event::Advance(1),
            edit(1, MOON, 0.0),
        ],
    )
}

#[test]
fn edit12_twins_by_hand() {
    let p = edit12();
    let c = no_moon_control(&p).unwrap();
    let u = unedited_twin(&p).unwrap();
    assert_eq!(
        c.events(),
        &[edit(0, MOON, 0.0), Event::Advance(150), Event::Advance(250)]
    );
    assert_eq!(u.events(), &[Event::Advance(150), Event::Advance(250)]);
    for t in [&c, &u] {
        assert_eq!(t.header(), p.header(), "same fixture, hash, dt, kernel");
        assert_eq!(t.receipt(), p.receipt());
        assert_eq!(t.final_tick(), 400);
        assert_eq!(boundaries(t), vec![0, 150, 400]);
        assert!(same_boundaries(t, &p));
    }
    // The edited case first differs at its first edit tick.
    let d = first_input_difference(&p, &u).unwrap();
    assert_eq!(d.tick, 150);
    assert_eq!(
        d.edits_a,
        vec![MassEdit {
            tick: 150,
            before: MOON,
            after: 6e-5
        }]
    );
    assert!(d.edits_b.is_empty());
    assert_eq!((d.mass_a, d.mass_b), (6e-5, MOON));
    // The control differs from tick 0, before any step.
    let d = first_input_difference(&p, &c).unwrap();
    assert_eq!((d.tick, d.mass_a, d.mass_b), (0, MOON, 0.0));
    assert!(d.edits_a.is_empty());
}

#[test]
fn split11_unedited_twin_is_the_primary() {
    let p = split11();
    let u = unedited_twin(&p).unwrap();
    assert_eq!(u, p);
    assert_eq!(first_input_difference(&p, &u), None);
    assert_eq!(
        boundaries(&p),
        vec![0, 1, 8, 21, 71, 74, 173, 174, 200, 400]
    );
    let c = no_moon_control(&p).unwrap();
    assert_eq!(c.events().len(), 10);
    assert_eq!(c.events()[0], edit(0, MOON, 0.0));
    assert!(same_boundaries(&c, &p));
}

#[test]
fn pause12_restart_without_net_change_still_differs_at_tick_zero() {
    let p = pause12();
    let u = unedited_twin(&p).unwrap();
    assert_eq!(u.events(), &[Event::Advance(1)]);
    assert_eq!(u.final_tick(), 1);
    // Net mass after tick 0 is nominal in both, but the primary restarted
    // the moon's orbit twice: that is a differing input.
    let d = first_input_difference(&p, &u).unwrap();
    assert_eq!(d.tick, 0);
    assert_eq!(d.edits_a.len(), 2);
    assert!(d.restart_only());
    let c = no_moon_control(&p).unwrap();
    assert_eq!(c.events(), &[edit(0, MOON, 0.0), Event::Advance(1)]);
    let d = first_input_difference(&p, &c).unwrap();
    assert_eq!((d.tick, d.mass_a, d.mass_b), (0, MOON, 0.0));
    assert!(!d.restart_only());
}

#[test]
fn terminal_edit_is_removed_from_the_twin() {
    let p = record(5, &[Event::Advance(9), edit(9, MOON, 3e-5)]);
    let u = unedited_twin(&p).unwrap();
    assert_eq!(u.events(), &[Event::Advance(9)]);
    assert_eq!(u.final_tick(), 9);
    assert_eq!(first_input_difference(&p, &u).unwrap().tick, 9);
}

#[test]
fn edit_to_zero_at_tick_zero_matches_its_own_control() {
    let p = record(3, &[edit(0, MOON, 0.0), Event::Advance(20)]);
    let c = no_moon_control(&p).unwrap();
    assert_eq!(c, p);
    assert_eq!(first_input_difference(&p, &c), None);
}

#[test]
fn twins_are_deterministic_and_survive_encoding() {
    for p in [edit12(), split11(), pause12()] {
        for which in [Twin::NoMoon, Twin::Unedited] {
            let a = twin(&p, which).unwrap();
            let b = twin(&p, which).unwrap();
            assert_eq!(a.encode(), b.encode(), "{}", which.name());
            assert_eq!(Replay::decode(&a.encode()).unwrap(), a);
        }
        // A recorded copy of the primary gives the same twins.
        let back = Replay::decode(&p.encode()).unwrap();
        assert_eq!(
            unedited_twin(&back).unwrap().encode(),
            unedited_twin(&p).unwrap().encode()
        );
    }
}

#[test]
fn twins_share_tracer_identity() {
    let p = edit12();
    let pair = Pair::new(p).unwrap();
    let s0 = pair.primary.scenario().unwrap();
    for which in [Twin::NoMoon, Twin::Unedited] {
        let s = pair.twin(which).scenario().unwrap();
        assert_eq!(s.state.tracers.pos.len(), 32);
        for (a, b) in s.state.tracers.pos.iter().zip(&s0.state.tracers.pos) {
            assert_eq!(
                [a.x, a.y, a.z].map(f64::to_bits),
                [b.x, b.y, b.z].map(f64::to_bits)
            );
        }
    }
}

/// Logs calls; tick and mass let the test compare runs at each frame.
#[derive(Default)]
struct Log {
    tick: u64,
    mass: f64,
    calls: Vec<Event>,
}

impl RingBackend for Log {
    type Error = String;
    fn advance(&mut self, steps: u64) -> Result<(), String> {
        self.tick += steps;
        self.calls.push(Event::Advance(steps));
        Ok(())
    }
    fn set_moon_mass(&mut self, mass: f64) -> Result<(), String> {
        self.calls.push(edit(self.tick, self.mass, mass));
        self.mass = mass;
        Ok(())
    }
    fn move_moon(&mut self, m: &MoonMove) -> Result<(), String> {
        self.calls.push(Event::Move(*m));
        Ok(())
    }
}

fn open(r: &std::sync::Arc<Replay>) -> Session<Log> {
    Session::play(r.clone(), |r, _| {
        Ok(Log {
            mass: r.header().moon_mass,
            ..Default::default()
        })
    })
    .unwrap()
}

#[test]
fn lockstep_reaches_the_same_ticks_one_batch_per_frame() {
    for p in [edit12(), split11(), pause12()] {
        let pair = Pair::new(p).unwrap();
        let mut runs = [&pair.primary, &pair.control, &pair.unedited].map(open);
        let schedule = pair.lockstep();
        assert_eq!(schedule[0], 0);
        let mut ticks = Vec::new();
        for &budget in &schedule {
            let mut reached = Vec::new();
            for s in runs.iter_mut() {
                let f = s.frame(budget).unwrap();
                assert!(f.batches <= 1);
                reached.push(s.tick());
            }
            assert!(reached.iter().all(|&t| t == reached[0]));
            ticks.push(reached[0]);
        }
        assert_eq!(ticks, pair.boundaries());
        for (s, r) in runs
            .iter()
            .zip([&pair.primary, &pair.control, &pair.unedited])
        {
            assert!(s.is_finished());
            assert_eq!(s.backend().calls, r.events());
        }
    }
}

#[test]
fn recorded_session_twins_match_hand_records() {
    // The same edit12 run, recorded through a live session.
    let header = Header::ring(12, 32).unwrap();
    let mut rec = Recorder::new(header, receipt()).unwrap();
    rec.advance(150).unwrap();
    rec.set_moon_mass(6e-5).unwrap();
    rec.advance(250).unwrap();
    let pair = Pair::new(rec.replay()).unwrap();
    assert_eq!(*pair.control, no_moon_control(&edit12()).unwrap());
    assert_eq!(*pair.unedited, unedited_twin(&edit12()).unwrap());
}
