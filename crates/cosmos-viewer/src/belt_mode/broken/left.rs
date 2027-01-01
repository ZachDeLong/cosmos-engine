//! What is left of worlds that broke, in the picture: how they turn, and what a copy of one is
//! (research/notes/remnants.md).

use super::*;
use crate::render::planet_draw::smears;
use cosmos_core::belt_run::Remnant;
use cosmos_reference::planets::unit_days;

impl BeltMode {
    /// All remnants at the moment of the picture. None in a run in which worlds join.
    pub(in crate::belt_mode) fn remnants(&self) -> Remnants {
        let start = self.run.record().start();
        let events = match &self.sky {
            None => self.deeds_until_now(),
            Some(sky) => {
                let all = self.run.record().events();
                &all[..all.partition_point(|e| e.tick <= sky.tick().0)]
            }
        };
        let any = |e: &cosmos_core::belt_run::Event| matches!(e.deed, Deed::Remnant { .. });
        match self.worlds_break() && events.iter().any(any) {
            true => Remnants::after(start, events),
            false => Remnants::default(),
        }
    }

    /// The same as it was when `lost` fell into another, at the time `at` of the run.
    pub(super) fn remnants_before(&self, lost: u32, at: f64) -> Remnants {
        let events = self.deeds_until_now();
        let ended = |e: &cosmos_core::belt_run::Event| match e.deed {
            Deed::Ended { id, .. } => id == lost,
            _ => whole::time(e.tick) > at,
        };
        let many = events.iter().position(ended).unwrap_or(events.len());
        Remnants::after(self.run.record().start(), &events[..many])
    }

    /// What `b` keeps the same side to, if it is a moon of a giant.
    pub(in crate::belt_mode) fn host<'a>(&self, all: &'a System, b: &Body) -> Option<&'a Body> {
        let m = satellites::of(b.look)?;
        all.get(match self.is_own() {
            true => cosmos_reference::coming::about(all, b),
            false => m.of.id(),
        })
    }

    /// Each of `all` that is left of a world that broke turns as that does. `pace`: days in a
    /// second.
    pub(in crate::belt_mode) fn turn_remnants(&self, all: &mut [Thing], pace: f64) {
        let left = self.remnants();
        if left.is_empty() {
            return;
        }
        let (tick, tau) = self.drawn_at();
        for t in all {
            let Who::Run(id) = t.who else { continue };
            if let (Some(own), Some(face)) = (left.get(id), &mut t.face) {
                let turns = d(own.of.turns) / unit_days();
                face.axes = own.axes(tick, tau);
                face.spins = Some(turns.length());
                // It is smeared around its map's north only.
                face.turns = smears(turns.dot(face.axes[2]), pace);
            }
        }
    }

    /// What `b` is, if it is a copy of a remnant that is still as it was.
    pub(in crate::belt_mode) fn copied_remnant(&self, b: &Body) -> Option<Remnant> {
        let like = |c: &Body| (c.look, c.gm) == (b.look, b.gm);
        let first = self.copied.filter(like)?;
        self.system().get(first.id).filter(|c| like(c))?;
        let tick = self.run.place().tick + whole::ticks(self.tau());
        Some(self.remnants().get(first.id)?.at(tick))
    }
}
