//! Whoever goes with a world that will hit something sees all of its way, also if that takes
//! years: time runs by what is left of it, fast at first and ever slower towards the end.
//! What the player asks for always wins over that.

use super::*;
use cosmos_core::belt_run::{Body, SUN};
use cosmos_reference::coming::End;
use cosmos_reference::planets::unit_days;
use cosmos_reference::whole::time;

/// Seconds in which what is left of the way gets shorter by a factor of e. The last ten radii
/// of a fall from rest then take 11 seconds, and the Earth's 64 days into the Sun half a
/// minute.
const SHORTER: f64 = 3.3;

/// Of which way something is known: whose, after how many deeds and with how many bodies.
type Of = (u32, usize, usize);

#[derive(Default)]
pub(super) struct Ride {
    way: coming::Coming,
    /// The way that was asked for, and the tick it begins at.
    of: Option<(Of, u64)>,
    /// What is hit, and years a second for now.
    pub now: Option<(u32, f64)>,
    /// With this one the player has asked for another pace.
    not: Option<Who>,
    /// So that one stays to the end, however near the Sun that is.
    pub stays: bool,
    /// Time waits until one is there.
    waits: bool,
    /// Who it last was, after how many deeds, and at what. When that is hit, it is calm, also
    /// if the next hit is known already.
    last: Option<(u32, usize, u32)>,
}

/// Years a second with so many days to go to a hit, of which the last part takes `soon` days.
///
/// From rest a body is `soon * ((r / R)^1.5 - 1)` days before it touches at R. So near the
/// end it comes nearer by the same share every second, and long before that the time left gets
/// shorter by the same share, and there is nothing in between where one becomes the other.
fn pace(left: f64, soon: f64) -> f64 {
    (left.max(0.0) + soon) / SHORTER / 365.25
}

impl BeltMode {
    /// Look where the world goes that one is at, and how fast time is to run for that.
    pub(super) fn go_along(&mut self) {
        let was = self.ride.now.is_some();
        let at = self.flight.at();
        self.ride.not = self.ride.not.filter(|who| *who == at);
        self.ride.last = self.ride.last.filter(|l| Who::Run(l.0) == at);
        (self.ride.now, self.ride.stays, self.ride.waits) = (None, false, false);
        let known = self.rides();
        if self.flight.flies() {
            // Or it is all over before one is there. Not if somebody asks for a pace meanwhile.
            self.ride.waits = known.is_some() && self.ride.not.is_none();
            self.arrives |= self.ride.waits;
        } else if let Some(by_the_way) = known {
            self.ride.stays = self.ride.not.is_some();
            // Not if somebody has said how fast it is to run.
            let own = self.speed == self.own_speed && !self.ride.stays;
            self.ride.now = own.then_some(by_the_way);
            if let (true, Some(((id, deeds, _), _))) = (own, self.ride.of) {
                self.ride.last = Some((id, deeds, by_the_way.0));
            }
        }
        if was && self.ride.now.is_none() && self.speed == self.own_speed {
            // It is over, and with it the hurry of whoever threw it.
            self.flight.calms();
            self.roused = false;
        }
        let set = self.ride.stays.then_some(self.speed);
        // The player's own is not to be slowed for that.
        let left = self.ride.now.map_or(f64::INFINITY, |x| x.1 * SHORTER);
        self.flight.ride(self.ride.now.map(|x| x.1).or(set), left);
    }

    fn rides(&mut self) -> Option<(u32, f64)> {
        let own = |e: &&cosmos_core::belt_run::Event| !matches!(e.deed, Deed::Ended { .. });
        let deeds = self.run.record().events().iter().filter(own).count();
        // By themselves they hit nothing. Back in time what the player did then is to come.
        let may = deeds > 0 && self.is_whole() && self.is_calm() && !self.run.is_behind();
        let (Who::Run(id), true) = (self.flight.at(), may && self.asleep.is_none()) else {
            return None;
        };
        let tick = self.run.place().tick;
        let all = hand::all_of(self.run.belt().heavies(), 0.0);
        let me = *all.get(id)?;
        // As it is shown: that may be a part of a day further on.
        let now = self.system();
        let hit = |what| what != SUN && now.get(what).is_none();
        if self.ride.last.is_some_and(|l| l.1 == deeds && hit(l.2)) {
            return None;
        }
        let of = (id, deeds, all.list.len());
        if self.ride.of.is_none_or(|(o, from)| o != of || tick < from) {
            self.ride.way.hush();
            self.ride.way.ask(all.clone(), id, None);
            self.ride.of = Some((of, tick));
        }
        let from = self.ride.of?.1;
        let End::Hits {
            what, days, speed, ..
        } = self.ride.way.answer_that_holds()?.end
        else {
            return None;
        };
        let other = all.get(what).map_or(all.sun_radius, |b: &Body| b.radius);
        let soon = (me.radius + other) / speed / 1.5 * unit_days();
        let gone = (time(tick - from) + self.tau()) * unit_days();
        Some((what, pace(days - gone, soon)))
    }

    /// The player wants another pace than that.
    pub(super) fn ends_ride(&mut self) {
        if self.ride.now.take().is_some() || std::mem::take(&mut self.ride.waits) {
            self.ride.not = Some(self.flight.at());
            self.arrives = false;
        }
        self.at_sun.dropped = None;
    }

    /// Whether time runs by the way that is left.
    pub fn is_riding(&self) -> bool {
        self.ride.now.is_some()
    }

    /// Years a second from which Slower and Faster go on.
    pub fn asked_pace(&self) -> f64 {
        let brake = match self.at_sun.dropped {
            Some(_) => self.falls_so_fast(),
            None => f64::INFINITY,
        };
        self.ride.now.map_or(self.speed.min(brake), |x| x.1)
    }
}
