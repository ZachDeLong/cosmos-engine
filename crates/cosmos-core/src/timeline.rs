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

use crate::replay::{Event, MassEdit, Replay};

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
}

impl Timeline {
    pub fn new(replay: &Replay) -> Self {
        let mut boundaries = vec![0u64];
        let mut markers = Vec::new();
        let mut tick = 0u64;
        for ev in replay.events() {
            match *ev {
                Event::Advance(n) => {
                    // Validated records cannot overflow.
                    tick += n;
                    boundaries.push(tick);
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
                }),
                Event::Move(m) => {
                    let mass = markers
                        .last()
                        .map_or(replay.header().moon_mass, |k: &Marker| k.after);
                    markers.push(Marker {
                        tick: m.tick,
                        epoch: markers.len() as u32 + 1,
                        before: mass,
                        after: mass,
                        moved_to: Some(m.radius()),
                        thrown: m.thrown_range(mass),
                    });
                }
            }
        }
        Self {
            boundaries,
            markers,
            final_tick: tick,
            initial_mass: replay.header().moon_mass,
        }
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
        self.markers.partition_point(|m| m.tick <= tick) as u32
    }

    /// Moon mass in force at boundary `tick` (edits at `tick` applied).
    pub fn mass_at(&self, tick: u64) -> f64 {
        match self.epoch_at(tick) {
            0 => self.initial_mass,
            e => self.markers[e as usize - 1].after,
        }
    }

    /// Whether the moon has been moved by boundary `tick`.
    pub fn moved_at(&self, tick: u64) -> bool {
        self.markers
            .iter()
            .any(|m| m.tick <= tick && m.moved_to.is_some())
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
