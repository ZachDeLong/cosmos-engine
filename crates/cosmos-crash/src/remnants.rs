//! What is left of worlds that broke, as the record of a run knows it: what each is made of and
//! how it turns (research/notes/remnants.md). Only numbers here.

use crate::crash::Heap;
use crate::handover::{self, Units};
use crate::world::Recipe;
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Event, Look, Remnant, Start};
use cosmos_core::run4::End;
use cosmos_reference::planets::{World as Planet, unit_days};
use cosmos_reference::turning;
use cosmos_reference::whole;
use glam::{DMat3, DQuat, DVec3};
use std::collections::BTreeMap;

/// A remnant and the tick at which it stood as it says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub tick: u64,
    pub of: Remnant,
}

impl Known {
    /// How its map lies `tau` after `tick`. Worked out from there at once, so it is the same
    /// however time got there.
    fn stands(&self, tick: u64, tau: f64) -> DQuat {
        let since = (tick as f64 - self.tick as f64) * whole::time(1) + tau;
        let first = DQuat::from_array(self.of.stands).normalize();
        turned(dvec(self.of.turns), since) * first
    }

    /// The axes of its map then.
    pub fn axes(&self, tick: u64, tau: f64) -> [DVec3; 3] {
        let stands = self.stands(tick, tau);
        DVec3::AXES.map(|a| stands * a)
    }

    /// The same remnant as it stands at `tick`.
    pub fn at(&self, tick: u64) -> Remnant {
        Remnant {
            stands: self.stands(tick, 0.0).normalize().to_array(),
            ..self.of
        }
    }
}

/// The turn of something that turns by `turns` in a unit of time, after `time`.
pub fn turned(turns: DVec3, time: f64) -> DQuat {
    let fast = turns.length();
    if fast == 0.0 {
        return DQuat::IDENTITY;
    }
    // Whole turns first.
    let by = (fast * time).rem_euclid(std::f64::consts::TAU);
    DQuat::from_axis_angle(turns / fast, by)
}

fn dvec(v: Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// All remnants of a run, event by event.
#[derive(Clone, Debug, Default)]
pub struct Remnants {
    /// Look and mass of all bodies.
    bodies: BTreeMap<u32, (Look, f64)>,
    all: BTreeMap<u32, Known>,
}

impl Remnants {
    pub fn new(start: &Start) -> Self {
        let bodies = start.bodies.iter().map(|b| (b.id, (b.look, b.gm)));
        Self {
            bodies: bodies.collect(),
            all: BTreeMap::new(),
        }
    }

    /// Those that there are after `events`.
    pub fn after(start: &Start, events: &[Event]) -> Self {
        let mut own = Self::new(start);
        events.iter().for_each(|e| own.take(e));
        own
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&Known> {
        self.all.get(&id)
    }

    pub fn take(&mut self, e: &Event) {
        match e.deed {
            Deed::Add(b) => {
                self.bodies.insert(b.id, (b.look, b.gm));
            }
            Deed::Mass { id, after, .. } => {
                if let Some(b) = self.bodies.get_mut(&id) {
                    b.1 = after;
                }
            }
            Deed::Remnant { id, of } => {
                self.all.insert(id, Known { tick: e.tick, of });
            }
            // A whole world of that kind from now on.
            Deed::Look { id, look, .. } => {
                self.all.remove(&id);
                if let Some(b) = self.bodies.get_mut(&id) {
                    b.0 = look;
                }
            }
            Deed::Remove { id } => {
                self.all.remove(&id);
                self.bodies.remove(&id);
            }
            Deed::Ended { id, how } => {
                let lost = self.bodies.remove(&id);
                let made = lost.and_then(|b| self.shares(id, b));
                self.all.remove(&id);
                let End::Merged { into } = how else { return };
                let (Some((_, more)), Some(kept)) = (lost, self.bodies.get_mut(&into)) else {
                    return;
                };
                let share = more / (kept.1 + more);
                kept.1 += more;
                // How they met the record does not say, so it turns on as it did.
                if let (Some(own), Some([iron, ice])) = (self.all.get_mut(&into), made) {
                    own.of.iron += (iron - own.of.iron) * share;
                    own.of.ice += (ice - own.of.ice) * share;
                }
            }
            Deed::Move { .. } => {}
        }
    }

    /// Shares of iron and ice of `id`, if it is of something that breaks.
    fn shares(&self, id: u32, (look, gm): (Look, f64)) -> Option<[f64; 2]> {
        if let Some(own) = self.all.get(&id) {
            return Some([own.of.iron, own.of.ice]);
        }
        let usual = handover::usual(look, gm)?;
        Some([usual.iron, usual.ice])
    }

    /// What `b` is made of, if it can break.
    pub fn recipe(&self, b: &Body) -> Option<Recipe> {
        let usual = handover::recipe(b)?;
        Some(match self.all.get(&b.id) {
            None => usual,
            Some(own) => Recipe {
                iron: own.of.iron,
                ice: own.of.ice,
                ..usual
            },
        })
    }

    /// How fast `b` turns, as an axis times radians in a unit of time: a remnant as it does, a
    /// planet and our Moon as on the day `date`, any other moon with the same side to `home`.
    pub fn turns(&self, b: &Body, home: Option<&Body>, date: f64) -> DVec3 {
        if let Some(own) = self.all.get(&b.id) {
            return dvec(own.of.turns);
        }
        match (Planet::of(b.look), home) {
            (Some(world), _) => {
                dvec(turning::axes(world, date)[2]) * (turning::spin(world) * unit_days())
            }
            (_, Some(home)) => {
                let (r, v) = (b.r - home.r, b.v - home.v);
                dvec(r.cross(v)) / r.norm2()
            }
            _ => DVec3::ZERO,
        }
    }
}

/// The turn that takes the ground of one world best from where it was in `first` to where it is
/// in `now`, by least squares over the pieces `own` that were outermost and are again, and by how
/// many degrees they are beside it in the mean. Both around the middle of what `own` holds.
/// `None`: too few of them are left to tell.
pub fn best_turn(first: &Heap, now: &Heap, own: &[usize]) -> Option<(DQuat, f64)> {
    const FEW: usize = 40;
    let theia = first.theia[*own.first()?];
    let was = first.middle(|i| first.theia[i] == theia).0;
    let middle = {
        let sum = own.iter().fold((DVec3::ZERO, 0.0), |s, &i| {
            (s.0 + now.pieces[i].x * now.mass(i), s.1 + now.mass(i))
        });
        sum.0 / sum.1
    };
    let far = |list: &[f64], part: usize| {
        let mut all = list.to_vec();
        all.sort_by(f64::total_cmp);
        all[(all.len() - 1) * part / 100]
    };
    let from: Vec<DVec3> = own.iter().map(|&i| first.pieces[i].x - was).collect();
    let to: Vec<DVec3> = own.iter().map(|&i| now.pieces[i].x - middle).collect();
    let edge = |all: &[DVec3]| far(&all.iter().map(|x| x.length()).collect::<Vec<_>>(), 90);
    let (a, b) = (edge(&from), edge(&to));
    let on_top = |x: &DVec3, edge: f64| x.length() > 0.85 * edge && x.length() < 1.3 * edge;
    let mut both: Vec<(DVec3, DVec3)> = (from.iter().zip(&to))
        .filter(|(x, y)| on_top(x, a) && on_top(y, b))
        .map(|(x, y)| (x.normalize(), y.normalize()))
        .collect();
    if both.len() < FEW {
        let all = from.iter().zip(&to);
        both = all
            .map(|(x, y)| (x.normalize_or_zero(), y.normalize_or_zero()))
            .collect();
    }
    if both.len() < FEW {
        return None;
    }
    let sum = both.iter().fold(DMat3::ZERO, |s, (x, y)| {
        s + DMat3::from_cols(*y * x.x, *y * x.y, *y * x.z)
    });
    // From four sides, for it may be turned right round. Each time a part of what is missing
    // (Müller and others 2016, "A robust method to extract the rotational part of deformations").
    let fits = |q: DQuat| {
        let m = DMat3::from_quat(q);
        m.x_axis.dot(sum.x_axis) + m.y_axis.dot(sum.y_axis) + m.z_axis.dot(sum.z_axis)
    };
    let sides = [
        DQuat::IDENTITY,
        DQuat::from_rotation_x(3.0),
        DQuat::from_rotation_y(3.0),
        DQuat::from_rotation_z(3.0),
    ];
    let best = sides.map(|mut q| {
        for _ in 0..500 {
            let m = DMat3::from_quat(q);
            let way = m.x_axis.cross(sum.x_axis)
                + m.y_axis.cross(sum.y_axis)
                + m.z_axis.cross(sum.z_axis);
            let by = way / (fits(q).abs() + 1e-9);
            if by.length() < 1e-13 {
                break;
            }
            let angle = by.length().min(1.0);
            q = (DQuat::from_axis_angle(by.normalize(), angle) * q).normalize();
        }
        q
    });
    let q = best
        .into_iter()
        .max_by(|p, q| fits(*p).total_cmp(&fits(*q)))?;
    let off = both.iter().map(|(x, y)| (q * *x).angle_between(*y));
    let off = off.sum::<f64>() / both.len() as f64;
    Some((q, off.to_degrees()))
}

/// Something that turns by `turns` in a unit of time of the run, in the time of the pieces.
pub fn in_pieces(turns: DVec3, units: &Units) -> DVec3 {
    turns * units.time
}
