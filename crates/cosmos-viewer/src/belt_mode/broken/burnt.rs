//! Which worlds are burnt: read from the run itself, so that a file, a replay, undo and the
//! way back in time all know it (research/notes/broken-look.md).

use super::*;
use crate::render::planet_draw::burnt::{Burnt, heat as glows_at, years};
use cosmos_core::belt_run::Record;
use cosmos_core::run4::End;
use std::collections::BTreeMap;

/// A world that was hit: which one, when, and how many joules came down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scar {
    pub id: u32,
    pub tick: u64,
    /// How hot it glows, in kelvin, and how long. 0: it does not.
    pub kelvin: f64,
    pub years: f64,
    pub wet: bool,
    /// It has ice on top: it is white from then on (research/notes/ice-look.md).
    pub icy: bool,
}

/// Joules of a mass of one Sun that falls onto another of one from far away to a distance of
/// one unit.
const JOULES: f64 = 1.327_124_400_18e20 * 1.988_41e30 / (UNIT_KM * 1e3);
/// What the pieces left is told at most so many ticks after the hit.
const LATEST: u64 = 2 * cosmos_core::belt_run::DAY;

/// How hot the rock of two gets that fall together: how much faster they were the run does not
/// say. `gm`: of both.
pub(super) fn heat_of(gm: f64, touch: f64) -> f64 {
    glows_at((2.0 * gm / touch).sqrt() * super::super::hand::km_s())
}

#[derive(Clone, Copy)]
struct Heat {
    tick: u64,
    joules: f64,
    kelvin: f64,
    wet: bool,
    icy: bool,
    /// Of the last hit: its joules, and the mass of the one that was lost in it.
    last: (f64, f64),
}

/// All worlds that were hit until `tick`. Two that fall together have at least this energy;
/// how much faster they were the run does not say.
///
/// Nor when they touched: an end is noted where its step ends, and with pieces that is where
/// what is left is told. That is always `after` ticks after the touch.
pub fn scars(record: &Record, tick: u64, after: impl Fn(f64) -> u64) -> Vec<Scar> {
    let mut all: BTreeMap<u32, Body> = (record.start().bodies.iter()).map(|b| (b.id, *b)).collect();
    let mut heat: BTreeMap<u32, Heat> = BTreeMap::new();
    let mut left = Remnants::new(record.start());
    // The world whose rest is told at this tick.
    let mut told: Option<(u64, u32)> = None;
    for e in record.events().iter().take_while(|e| e.tick <= tick) {
        match e.deed {
            Deed::Add(b) => {
                all.insert(b.id, b);
                if let Some((_, from)) = told.filter(|t| t.0 == e.tick)
                    && let Some(h) = heat.get_mut(&from)
                    && let Some(home) = all.get(&from)
                {
                    // What flies on keeps its part of the energy, as speed.
                    let (joules, lost) = h.last;
                    h.joules -= joules * (b.gm / lost).min(1.0);
                    let own = Heat {
                        joules: joules * b.gm / (home.gm + b.gm),
                        wet: h.wet && b.look == home.look,
                        ..*h
                    };
                    heat.insert(b.id, own);
                }
            }
            Deed::Mass {
                id,
                after: gm,
                radius,
                ..
            } => {
                let mut both = gm;
                if let Some(b) = all.get_mut(&id) {
                    both = b.gm;
                    (b.gm, b.radius) = (gm, radius);
                }
                let late = |h: &Heat| e.tick - h.tick <= LATEST;
                told = heat.get(&id).filter(|h| late(h)).map(|_| (e.tick, id));
                if told.is_some()
                    && let Some(h) = heat.get_mut(&id)
                {
                    h.tick = e.tick.saturating_sub(after(both));
                }
            }
            Deed::Remove { id } => {
                all.remove(&id);
                heat.remove(&id);
            }
            Deed::Ended { id, how } => {
                let lost = all.remove(&id);
                let before = heat.remove(&id).map_or(0.0, |h| h.joules);
                let End::Merged { into } = how else { continue };
                let (Some(lost), Some(kept)) = (lost, all.get_mut(&into)) else {
                    continue;
                };
                let touch = lost.radius + kept.radius;
                let joules = JOULES * lost.gm * kept.gm / touch;
                let small = lost.gm.min(kept.gm) / (lost.gm + kept.gm);
                let breaks = handover::recipe(&lost).is_some() && handover::recipe(kept).is_some();
                kept.gm += lost.gm;
                kept.radius = cosmos_reference::planets::radius_of(kept.look, kept.gm);
                if breaks && small * handover::pieces(kept.gm) as f64 >= 2.0 * LEAST as f64 {
                    let world = World::of(kept.look);
                    let kelvin = heat_of(kept.gm, touch);
                    // Whoever is white already stays so, also without its ice.
                    let icy = left.recipe(kept).is_some_and(|r| r.is_icy())
                        || heat.get(&into).is_some_and(|h| h.icy);
                    let wet = matches!(world, Some(World::Earth | World::Venus));
                    let own = heat.get(&into).map_or(0.0, |h| h.joules);
                    let now = Heat {
                        tick: e.tick,
                        joules: own + before + joules,
                        kelvin: heat.get(&into).map_or(kelvin, |h| h.kelvin.max(kelvin)),
                        wet,
                        icy,
                        last: (joules, lost.gm),
                    };
                    heat.insert(into, now);
                }
            }
            Deed::Look { id, look, radius } => {
                if let Some(b) = all.get_mut(&id) {
                    (b.look, b.radius) = (look, radius);
                }
            }
            Deed::Move { .. } | Deed::Remnant { .. } => {}
        }
        left.take(e);
    }
    let scar = |(id, h): (u32, Heat)| {
        let km = all.get(&id)?.radius * UNIT_KM;
        Some(Scar {
            id,
            tick: h.tick,
            kelvin: h.kelvin,
            years: match h.kelvin > 0.0 && !h.icy {
                true => years(h.joules, km, h.kelvin),
                false => 0.0,
            },
            wet: h.wet,
            icy: h.icy,
        })
    };
    heat.into_iter().filter_map(scar).collect()
}

impl BeltMode {
    pub(super) fn scars(&self, tick: u64) -> Vec<Scar> {
        scars(self.run.record(), tick, |gm| self.broken.ticks_after(gm))
    }

    /// `all` with what hits have made of them.
    pub(in crate::belt_mode) fn burn(&self, all: &mut [Thing]) {
        if !self.worlds_break() {
            return;
        }
        let now = self.run.place().tick;
        for scar in self.scars(now) {
            let days = (self.moment() - whole::time(scar.tick)).max(0.0)
                * cosmos_reference::planets::unit_days();
            let burnt = match (scar.icy, scar.kelvin > 0.0) {
                (true, _) => Burnt::buried(days),
                (_, true) => Burnt::after(days, scar.years, scar.kelvin, scar.wet),
                // Rock that never was hot enough to be seen is as it was.
                _ => continue,
            };
            for t in all.iter_mut().filter(|t| t.who == Who::Run(scar.id)) {
                if let Some(face) = &mut t.face {
                    face.burnt = Some(burnt);
                }
                // And as a dot.
                let glows = (burnt.hidden * (1.0 - burnt.crust)) as f32;
                for (c, hot) in t.color.iter_mut().zip([1.0, 0.45, 0.12]) {
                    *c += (hot - *c) * glows;
                }
            }
        }
    }
}
