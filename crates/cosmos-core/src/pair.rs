//! Paired runs: a recorded run, its no-moon control and its unedited twin
//! (MILESTONE-2-PLAN package A).
//!
//! Both twins are derived from the record, never from a new population:
//!
//! - The **no-moon control** is the same fixture with one edit, nominal mass
//!   to 0 at tick 0, followed by the primary's advances.
//! - The **unedited twin** is the primary with every edit removed.
//!
//! Each twin keeps the header (seed, tracer count, initial hash, timestep,
//! kernel), the receipt and every advance length, so its batch boundaries
//! and final tick equal the primary's and tracer `i` is the same tracer in
//! all three runs. [`Pair::lockstep`] gives one frame schedule that drives
//! all three to the same ticks under faithful playback.
//!
//! **Exact.** Twin events, boundaries, and where the runs' inputs first
//! differ ([`first_input_difference`]). **Numerical.** Tracer states after
//! the first differing input; compare them at shared boundaries.
//!
//! The receipt is copied unchanged: it says which build and device made the
//! primary, not where a twin was replayed.

use crate::replay::{Event, MassEdit, MoonMove, Replay, ReplayError};
use crate::run4::{MoonEvent, Start};
use std::sync::Arc;

/// Which twin of a primary run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twin {
    /// Moon mass 0 from tick 0, same advances.
    NoMoon,
    /// Same advances, no edits.
    Unedited,
}

impl Twin {
    pub fn name(self) -> &'static str {
        match self {
            Twin::NoMoon => "no-moon control",
            Twin::Unedited => "unedited twin",
        }
    }
}

/// The no-moon control of `primary`.
pub fn no_moon_control(primary: &Replay) -> Result<Replay, ReplayError> {
    let h = primary.header();
    let mut events = Vec::with_capacity(primary.events().len() + 1);
    events.push(Event::Edit(MassEdit {
        tick: 0,
        before: h.moon_mass,
        after: 0.0,
    }));
    events.extend(primary.advances().map(Event::Advance));
    Replay::new(*h, events, primary.receipt().clone())
}

/// The unedited twin of `primary`. Refused for a run that started with
/// several moons: their ends are part of a record, and only a simulation could
/// say what they would have been without the edits.
pub fn unedited_twin(primary: &Replay) -> Result<Replay, ReplayError> {
    if let Some(Start::Moons(_)) = primary.several().map(|s| &s.start) {
        return Err(ReplayError::HeaderMismatch("start with one moon"));
    }
    Replay::new(
        *primary.header(),
        primary.advances().map(Event::Advance).collect(),
        primary.receipt().clone(),
    )
}

/// Derive a twin.
pub fn twin(primary: &Replay, which: Twin) -> Result<Replay, ReplayError> {
    match which {
        Twin::NoMoon => no_moon_control(primary),
        Twin::Unedited => unedited_twin(primary),
    }
}

/// A primary run and both twins.
#[derive(Clone, Debug)]
pub struct Pair {
    pub primary: Arc<Replay>,
    pub control: Arc<Replay>,
    pub unedited: Arc<Replay>,
}

impl Pair {
    pub fn new(primary: Replay) -> Result<Self, ReplayError> {
        Ok(Self {
            control: Arc::new(no_moon_control(&primary)?),
            unedited: Arc::new(unedited_twin(&primary)?),
            primary: Arc::new(primary),
        })
    }

    pub fn twin(&self, which: Twin) -> &Arc<Replay> {
        match which {
            Twin::NoMoon => &self.control,
            Twin::Unedited => &self.unedited,
        }
    }

    /// Frame budgets that step all three runs in lockstep: 0 (edits at tick
    /// 0), then each recorded advance. One faithful-playback frame per entry
    /// runs exactly one batch, plus the edits at the boundary it reaches.
    pub fn lockstep(&self) -> Vec<u64> {
        std::iter::once(0).chain(self.primary.advances()).collect()
    }

    /// Ticks reached after each lockstep frame.
    pub fn boundaries(&self) -> Vec<u64> {
        boundaries(&self.primary)
    }
}

/// Ticks at which `replay`'s batches end, starting with 0.
pub fn boundaries(replay: &Replay) -> Vec<u64> {
    let mut tick = 0u64;
    std::iter::once(0)
        .chain(replay.advances().map(|n| {
            // Validated records cannot overflow.
            tick += n;
            tick
        }))
        .collect()
}

/// The first tick at which two runs of the same fixture receive different
/// inputs: their edits or moon moves at that boundary differ (in count,
/// order or bits). Advances are compared separately ([`same_boundaries`]).
#[derive(Clone, Debug, PartialEq)]
pub struct InputDifference {
    pub tick: u64,
    /// Edits each run applies at that tick, in order.
    pub edits_a: Vec<MassEdit>,
    pub edits_b: Vec<MassEdit>,
    /// Moon moves each run applies at that tick, in order.
    pub moves_a: Vec<MoonMove>,
    pub moves_b: Vec<MoonMove>,
    /// Changes of several moons at that tick, in order (ADR-040).
    pub moons_a: Vec<MoonEvent>,
    pub moons_b: Vec<MoonEvent>,
    /// Moon mass in effect after the boundary in each run.
    pub mass_a: f64,
    pub mass_b: f64,
}

impl InputDifference {
    /// True if the masses after the boundary are equal: the runs differ
    /// only because the moon's orbit restarted at this tick.
    pub fn restart_only(&self) -> bool {
        self.mass_a.to_bits() == self.mass_b.to_bits()
            && self.moves_a.is_empty()
            && self.moves_b.is_empty()
            && self.moons_a.is_empty()
            && self.moons_b.is_empty()
    }
}

/// Edits and moves grouped by tick, in record order, with the mass after
/// each group.
fn edit_groups(r: &Replay) -> Vec<(u64, Vec<Event>, f64)> {
    let mut out: Vec<(u64, Vec<Event>, f64)> = Vec::new();
    let mut mass = r.header().moon_mass;
    for e in r.events() {
        let tick = match e {
            Event::Advance(_) => continue,
            Event::Edit(m) => {
                mass = m.after;
                m.tick
            }
            Event::Move(m) => m.tick,
            // An outcome, not an input.
            Event::Moons(MoonEvent::Ended { .. }) => continue,
            Event::Moons(m) => m.tick(),
        };
        match out.last_mut() {
            Some((t, v, m)) if *t == tick => {
                v.push(*e);
                *m = mass;
            }
            _ => out.push((tick, vec![*e], mass)),
        }
    }
    out
}

fn same_edit(a: &Event, b: &Event) -> bool {
    let bits = |v: [f64; 2]| v.map(f64::to_bits);
    match (a, b) {
        (Event::Edit(a), Event::Edit(b)) => {
            a.tick == b.tick && bits([a.before, a.after]) == bits([b.before, b.after])
        }
        (Event::Move(a), Event::Move(b)) => {
            a.tick == b.tick && bits(a.pos) == bits(b.pos) && bits(a.vel) == bits(b.vel)
        }
        (Event::Moons(a), Event::Moons(b)) => a == b,
        _ => false,
    }
}

fn split(v: Vec<Event>) -> (Vec<MassEdit>, Vec<MoonMove>, Vec<MoonEvent>) {
    let (mut edits, mut moves, mut moons) = (Vec::new(), Vec::new(), Vec::new());
    for e in v {
        match e {
            Event::Edit(m) => edits.push(m),
            Event::Move(m) => moves.push(m),
            Event::Moons(m) => moons.push(m),
            Event::Advance(_) => {}
        }
    }
    (edits, moves, moons)
}

/// Where `a` and `b` first receive different edits, or `None` if their
/// edits are identical. Both must share a header (otherwise the fixtures
/// differ from tick 0 and the comparison is meaningless).
pub fn first_input_difference(a: &Replay, b: &Replay) -> Option<InputDifference> {
    let (ga, gb) = (edit_groups(a), edit_groups(b));
    let (mut ma, mut mb) = (a.header().moon_mass, b.header().moon_mass);
    let (mut i, mut j) = (0, 0);
    loop {
        let ta = ga.get(i).map(|g| g.0);
        let tb = gb.get(j).map(|g| g.0);
        let tick = match (ta, tb) {
            (None, None) => return None,
            (Some(x), None) | (None, Some(x)) => x,
            (Some(x), Some(y)) => x.min(y),
        };
        let ea = if ta == Some(tick) {
            ga[i].1.clone()
        } else {
            Vec::new()
        };
        let eb = if tb == Some(tick) {
            gb[j].1.clone()
        } else {
            Vec::new()
        };
        if ta == Some(tick) {
            ma = ga[i].2;
            i += 1;
        }
        if tb == Some(tick) {
            mb = gb[j].2;
            j += 1;
        }
        let same = ea.len() == eb.len() && ea.iter().zip(&eb).all(|(x, y)| same_edit(x, y));
        if !same {
            let (edits_a, moves_a, moons_a) = split(ea);
            let (edits_b, moves_b, moons_b) = split(eb);
            return Some(InputDifference {
                tick,
                edits_a,
                edits_b,
                moves_a,
                moves_b,
                moons_a,
                moons_b,
                mass_a: ma,
                mass_b: mb,
            });
        }
    }
}

/// True if both runs have the same advance lengths (so the same batch
/// boundaries and final tick).
pub fn same_boundaries(a: &Replay, b: &Replay) -> bool {
    a.advances().eq(b.advances())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{Header, Receipt, Recorder};

    fn edit12() -> Replay {
        let mut r = Recorder::new(Header::ring(12, 16).unwrap(), Receipt::default()).unwrap();
        r.advance(150).unwrap();
        r.set_moon_mass(6e-5).unwrap();
        r.advance(250).unwrap();
        r.replay()
    }

    #[test]
    fn twins_of_edit12() {
        let p = Pair::new(edit12()).unwrap();
        assert_eq!(
            p.control.events(),
            &[
                Event::Edit(MassEdit {
                    tick: 0,
                    before: 1e-5,
                    after: 0.0
                }),
                Event::Advance(150),
                Event::Advance(250)
            ]
        );
        assert_eq!(
            p.unedited.events(),
            &[Event::Advance(150), Event::Advance(250)]
        );
        assert_eq!(p.lockstep(), vec![0, 150, 250]);
        assert_eq!(p.boundaries(), vec![0, 150, 400]);
        let d = first_input_difference(&p.primary, &p.unedited).unwrap();
        assert_eq!((d.tick, d.edits_a.len(), d.edits_b.len()), (150, 1, 0));
        assert!(!d.restart_only());
        assert_eq!(
            first_input_difference(&p.primary, &p.control).unwrap().tick,
            0
        );
        assert_eq!(first_input_difference(&p.primary, &p.primary), None);
    }

    #[test]
    fn twins_drop_moon_moves() {
        let mut r = Recorder::new(Header::ring(12, 16).unwrap(), Receipt::default()).unwrap();
        r.advance(150).unwrap();
        r.move_moon([0.7, 0.0]).unwrap();
        r.advance(250).unwrap();
        let p = Pair::new(r.replay()).unwrap();
        for t in [&p.control, &p.unedited] {
            assert_eq!(t.moves().count(), 0);
            assert!(same_boundaries(t, &p.primary));
        }
        let d = first_input_difference(&p.primary, &p.unedited).unwrap();
        assert_eq!((d.tick, d.moves_a.len(), d.moves_b.len()), (150, 1, 0));
        assert!(!d.restart_only(), "a move is more than a restart");
        assert_eq!(first_input_difference(&p.primary, &p.primary), None);
    }
}
