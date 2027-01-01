//! Timeline of a run record (milestone 2, package B): the ticks a replay can
//! land on exactly, the edit markers with their epochs, and where a seek to
//! an arbitrary tick lands.
//!
//! A replay never splits a recorded batch, so the reachable states are the
//! recorded boundaries: tick 0 and the end of each `Advance`. A seek to tick
//! `K` replays from the fixture (or continues forward) in whole recorded
//! batches and stops at the last boundary `≤ K`; [`Timeline::landing`] says
//! which one and whether it is exact. Edits recorded at the landing tick are
//! applied, as linear playback applies them in the frame that reaches that
//! boundary.

use crate::replay::{CloseRule, Event, MassEdit, MoonMove, Replay};
use crate::run4::{End, MoonEvent, Start};

/// An edit or a moon move on the timeline. `epoch` counts edits applied so far including
/// this one (epoch 0 is the fixture moon before any edit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marker {
    pub tick: u64,
    pub epoch: u32,
    pub before: f64,
    pub after: f64,
    /// The moon was put down at this distance from the planet (`before` and
    /// `after` are then both the mass in effect).
    pub moved_to: Option<f64>,
    /// If it was thrown, its orbit's nearest and farthest distance.
    pub thrown: Option<[f64; 2]>,
    /// The change, in a run with several moons. `before` and `after` are then
    /// the mass of the moon it is about. The end of a moon is not an edit and
    /// keeps the epoch before it.
    pub moons: Option<MoonEvent>,
}

/// Apply `e` to the moons' masses, by number. Returns the mass of the moon it
/// is about before and after: 0 when it is not there.
fn change(masses: &mut Vec<(u32, f64)>, e: &MoonEvent) -> (f64, f64) {
    // In a valid record the moon is there.
    let at = |masses: &[(u32, f64)], id| masses.iter().position(|m| m.0 == id);
    match *e {
        MoonEvent::HandOver { first, .. } => {
            masses.push((first.id, first.mass));
            (first.mass, first.mass)
        }
        MoonEvent::Add { moon, .. } | MoonEvent::Split { moon, .. } => {
            masses.push((moon.id, moon.mass));
            (0.0, moon.mass)
        }
        MoonEvent::Mass { id, after, .. } => {
            let Some(k) = at(masses, id) else {
                return (0.0, after);
            };
            (std::mem::replace(&mut masses[k].1, after), after)
        }
        MoonEvent::Move { id, .. } => {
            let mass = at(masses, id).map_or(0.0, |k| masses[k].1);
            (mass, mass)
        }
        MoonEvent::Left { moon, .. } => {
            let Some(k) = at(masses, moon.id) else {
                return (0.0, moon.mass);
            };
            (std::mem::replace(&mut masses[k].1, moon.mass), moon.mass)
        }
        // Not about a moon.
        MoonEvent::Density { .. } => (0.0, 0.0),
        MoonEvent::Remove { id, .. } => (at(masses, id).map_or(0.0, |k| masses.remove(k).1), 0.0),
        MoonEvent::Ended { id, how, .. } => {
            let mass = at(masses, id).map_or(0.0, |k| masses.remove(k).1);
            if let End::Merged { into } = how
                && let Some(k) = at(masses, into)
            {
                masses[k].1 += mass;
            }
            (mass, 0.0)
        }
    }
}

/// Where a seek lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    /// The requested tick, clamped to the record's final tick.
    pub requested: u64,
    /// The last recorded boundary at or before `requested`.
    pub tick: u64,
}

impl Landing {
    pub fn exact(&self) -> bool {
        self.tick == self.requested
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    /// Recorded boundaries in increasing order, starting at 0 and ending at
    /// the final tick.
    pub boundaries: Vec<u64>,
    pub markers: Vec<Marker>,
    pub final_tick: u64,
    /// The fixture's moon mass (epoch 0).
    pub initial_mass: f64,
    /// Every moon's mass, by number, once there may be several.
    masses: Vec<(u32, f64)>,
    /// How many of the record's events are in it.
    seen: usize,
}

impl Timeline {
    pub fn new(replay: &Replay) -> Self {
        let mut new = Self {
            boundaries: vec![0],
            markers: Vec::new(),
            final_tick: 0,
            initial_mass: replay.header().moon_mass,
            masses: match replay.several().map(|s| &s.start) {
                Some(Start::Moons(list)) => list.iter().map(|m| (m.id, m.mass)).collect(),
                _ => Vec::new(),
            },
            seen: 0,
        };
        new.follow(replay.events());
        new
    }

    /// Take in what a live run has added to the `events` this was made from.
    pub fn follow(&mut self, events: &[Event]) {
        let markers = &mut self.markers;
        for ev in &events[self.seen..] {
            match *ev {
                Event::Advance(n) => {
                    // Validated records cannot overflow.
                    self.final_tick += n;
                    self.boundaries.push(self.final_tick);
                }
                Event::Edit(MassEdit {
                    tick: t,
                    before,
                    after,
                }) => markers.push(Marker {
                    tick: t,
                    epoch: markers.len() as u32 + 1,
                    before,
                    after,
                    moved_to: None,
                    thrown: None,
                    moons: None,
                }),
                Event::Move(m) => {
                    let mass = markers.last().map_or(self.initial_mass, |k| k.after);
                    markers.push(Marker {
                        tick: m.tick,
                        epoch: markers.len() as u32 + 1,
                        before: mass,
                        after: mass,
                        moved_to: Some(m.radius()),
                        thrown: m.thrown_range(mass),
                        moons: None,
                    });
                }
                Event::Moons(m @ MoonEvent::HandOver { .. }) => {
                    _ = change(&mut self.masses, &m);
                }
                // The slider for it is no moment to go back to.
                Event::Moons(MoonEvent::Density { .. }) => {}
                Event::Moons(m) => {
                    let (before, after) = change(&mut self.masses, &m);
                    let ended = matches!(m, MoonEvent::Ended { .. });
                    let mut marker = Marker {
                        tick: m.tick(),
                        epoch: markers.last().map_or(0, |k| k.epoch) + !ended as u32,
                        before,
                        after,
                        moved_to: None,
                        thrown: None,
                        moons: Some(m),
                    };
                    if let MoonEvent::Move { tick, pos, vel, .. } = m {
                        let close = CloseRule::Mark;
                        let m = MoonMove {
                            tick,
                            pos,
                            vel,
                            close,
                        };
                        marker.moved_to = Some(m.radius());
                        marker.thrown = m.thrown_range(after);
                    }
                    markers.push(marker);
                }
            }
        }
        self.seen = events.len();
    }

    /// Where a seek to `k` lands: the last boundary at or before `k` (with
    /// `k` clamped to the final tick).
    pub fn landing(&self, k: u64) -> Landing {
        let requested = k.min(self.final_tick);
        let i = self.boundaries.partition_point(|&b| b <= requested);
        Landing {
            requested,
            tick: self.boundaries[i - 1],
        }
    }

    /// Epoch of the state at boundary `tick` as linear playback leaves it
    /// (edits recorded at `tick` applied).
    pub fn epoch_at(&self, tick: u64) -> u32 {
        self.last_marker(tick).map_or(0, |m| m.epoch)
    }

    fn last_marker(&self, tick: u64) -> Option<&Marker> {
        let n = self.markers.partition_point(|m| m.tick <= tick);
        self.markers[..n].last()
    }

    /// Moon mass in force at boundary `tick` (edits at `tick` applied), in a
    /// run with one moon.
    pub fn mass_at(&self, tick: u64) -> f64 {
        self.last_marker(tick)
            .map_or(self.initial_mass, |m| m.after)
    }

    /// Whether a moon has been moved, or others added, by boundary `tick`.
    pub fn moved_at(&self, tick: u64) -> bool {
        self.markers
            .iter()
            .any(|m| m.tick <= tick && (m.moved_to.is_some() || m.moons.is_some()))
    }

    /// Previous and next edit ticks strictly around `tick`, for marker
    /// navigation.
    pub fn prev_edit(&self, tick: u64) -> Option<u64> {
        self.markers
            .iter()
            .rev()
            .map(|m| m.tick)
            .find(|&t| t < tick)
    }

    pub fn next_edit(&self, tick: u64) -> Option<u64> {
        self.markers.iter().map(|m| m.tick).find(|&t| t > tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::{Header, Receipt};

    fn record() -> Replay {
        let h = Header::ring(12, 512).unwrap();
        let m0 = h.moon_mass;
        let ev = vec![
            Event::Edit(MassEdit {
                tick: 0,
                before: m0,
                after: 0.0,
            }),
            Event::Advance(150),
            Event::Edit(MassEdit {
                tick: 150,
                before: 0.0,
                after: 6e-5,
            }),
            Event::Advance(1),
            Event::Advance(249),
            Event::Edit(MassEdit {
                tick: 400,
                before: 6e-5,
                after: m0,
            }),
        ];
        Replay::new(h, ev, Receipt::default()).unwrap()
    }

    #[test]
    fn boundaries_markers_and_epochs() {
        let r = record();
        let t = Timeline::new(&r);
        assert_eq!(t.boundaries, vec![0, 150, 151, 400]);
        assert_eq!(t.final_tick, 400);
        assert_eq!(
            t.markers
                .iter()
                .map(|m| (m.tick, m.epoch))
                .collect::<Vec<_>>(),
            vec![(0, 1), (150, 2), (400, 3)]
        );
        assert_eq!(t.epoch_at(0), 1);
        assert_eq!(t.mass_at(0), 0.0);
        assert_eq!(t.epoch_at(149), 1);
        assert_eq!(t.epoch_at(150), 2);
        assert_eq!(t.mass_at(151), 6e-5);
        assert_eq!(t.epoch_at(400), 3);
        assert_eq!(t.mass_at(400), r.header().moon_mass);
        assert_eq!(t.prev_edit(150), Some(0));
        assert_eq!(t.next_edit(150), Some(400));
        assert_eq!(t.next_edit(400), None);
    }

    #[test]
    fn following_a_run_gives_the_timeline_of_its_record() {
        let r = record();
        let start = Replay::new(*r.header(), vec![], Receipt::default()).unwrap();
        let mut t = Timeline::new(&start);
        for n in 0..=r.events().len() {
            t.follow(&r.events()[..n]);
        }
        assert_eq!(t, Timeline::new(&r));
    }

    #[test]
    fn landing_is_the_last_boundary_at_or_before() {
        let t = Timeline::new(&record());
        let l = |k| {
            let l = t.landing(k);
            (l.requested, l.tick, l.exact())
        };
        assert_eq!(l(0), (0, 0, true));
        assert_eq!(l(149), (149, 0, false));
        assert_eq!(l(150), (150, 150, true));
        assert_eq!(l(152), (152, 151, false));
        assert_eq!(l(400), (400, 400, true));
        assert_eq!(l(10_000), (400, 400, true));
    }

    #[test]
    fn empty_record_has_one_boundary() {
        let h = Header::ring(12, 512).unwrap();
        let r = Replay::new(h, vec![], Receipt::default()).unwrap();
        let t = Timeline::new(&r);
        assert_eq!(t.boundaries, vec![0]);
        assert_eq!(t.landing(5).tick, 0);
        assert_eq!(t.epoch_at(0), 0);
        assert_eq!(t.mass_at(0), h.moon_mass);
    }
}
