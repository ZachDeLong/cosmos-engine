//! From bodies of a running solar system to pieces and back
//! (research/notes/handover.md). Only numbers here, no card and no picture.
//!
//! The run joins the two at their touch, and the joined body goes on as their common middle.
//! The pieces are at home around it: in units of [`crate::world`], with the plane in which
//! the two meet as x and y.

use crate::crash::Heap;
use crate::live::{Aim, STRONG};
use crate::outcome::{Outcome, Rest};
use crate::remnants::{best_turn, in_pieces, turned};
use crate::stuff::Stuff;
use crate::world::{HOUR, Recipe, SECONDS, World};
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Body, Deed, Look, Remnant};
use cosmos_gas::gas::Near;
use cosmos_reference::planets::{World as Planet, radius_of, unit_days};
use cosmos_reference::satellites;
use cosmos_reference::system::{Met, SHINES, System};
use cosmos_reference::whole::Late;
use glam::{DQuat, DVec3};

/// How far apart the two are when they become pieces, in distances at which they touch.
pub const APART: f64 = 2.7;
/// And no longer before the touch than so many units of time (two days).
const LONGEST: f64 = 215.0;
/// So long after the touch they are bodies again.
pub const AFTER: f64 = 24.0 * HOUR;
/// And small worlds with strength: the published counts are taken then too, and a second half
/// of a day takes as long on the card as the first.
pub const AFTER_STRONG: f64 = 12.0 * HOUR;
/// So many pieces there are, of both together.
pub const MANY: usize = 100_000;
/// And of small worlds with strength. Sound crosses them in less time, so they need several
/// times as many steps for the same hours.
pub const MANY_STRONG: usize = 60_000;
/// Fewer pieces are no world.
pub const LEAST: usize = 100;
/// The tables are not made for more, in Earths.
const HEAVIEST: f64 = 10.0;

/// The units of the pieces, in those of the run.
#[derive(Clone, Copy, Debug)]
pub struct Units {
    pub mass: f64,
    pub length: f64,
    pub speed: f64,
    pub time: f64,
}

impl Units {
    /// The Earth's mass and radius, and G = 1 in both.
    pub fn new() -> Self {
        let mass = Planet::Earth.gm();
        // From the unit of time of the pieces, so that both agree about gravity to the
        // last bit: a day has as many of them as it has seconds over `SECONDS`.
        let time = SECONDS / 86_400.0 / unit_days();
        let length = (mass * time * time).cbrt();
        Self {
            mass,
            length,
            speed: length / time,
            time,
        }
    }
}

/// Whether two with `gm` together, in units of the run, have strength.
pub fn is_strong(gm: f64) -> bool {
    gm / Planet::Earth.gm() < STRONG
}

/// Whether the rock and ice of these two hold shear. Small ones do, for it decides what is left
/// of them. So does our Moon at the Earth: there it changes next to nothing of that, but as a
/// liquid the Moon is drawn out to an egg before it touches (research/notes/collision-audit.md).
pub fn holds(two: &[Body; 2]) -> bool {
    let [big, small] = two;
    let ours = big.look == Planet::Earth.look() && small.look == Planet::Moon.look();
    ours || is_strong(big.gm + small.gm)
}

/// How many pieces two with `gm` together become.
pub fn pieces(gm: f64) -> usize {
    match is_strong(gm) {
        true => MANY_STRONG,
        false => MANY,
    }
}

/// How long after their touch they are bodies again, in units of [`Units::time`].
pub fn lasts(gm: f64) -> f64 {
    match is_strong(gm) {
        true => AFTER_STRONG,
        false => AFTER,
    }
}

impl Default for Units {
    fn default() -> Self {
        Self::new()
    }
}

fn d(v: Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

fn v(d: DVec3) -> Vec3 {
    Vec3::new(d.x, d.y, d.z)
}

/// Shares of iron and ice of the moons in [`SATELLITES`]. Iron is a choice within what
/// Galileo's flights leave open (0.1 to 0.2 for Io and Europa; Ganymede 0.1); of the others no
/// core of iron is known. The ice then follows from mass and size: `examples/moons.rs`
/// (research/notes/strength.md, stage 4).
const MOONS: [(f64, f64); 12] = [
    (0.0, 0.738),  // Mimas
    (0.0, 0.417),  // Enceladus
    (0.0, 0.929),  // Tethys
    (0.0, 0.490),  // Dione
    (0.0, 0.661),  // Rhea
    (0.0, 0.435),  // Titan
    (0.0, 0.803),  // Iapetus
    (0.15, 0.011), // Io
    (0.12, 0.065), // Europa
    (0.10, 0.449), // Ganymede
    (0.0, 0.446),  // Callisto
    (0.0, 0.241),  // Triton
];
/// Icy moons lighter than this (in Earths; Triton has 0.0036) are cold all through.
const COLD: f64 = 0.003;
const KELVIN: f64 = 100.0;

/// What a whole body is made of, if it can break: not a star, and nothing of gas, for which
/// there are no tables. What is left of one that broke knows better: [`crate::remnants`].
pub fn recipe(b: &Body) -> Option<Recipe> {
    usual(b.look, b.gm)
}

/// What something that looks like this and has the mass `gm` is made of.
pub fn usual(look: Look, gm: f64) -> Option<Recipe> {
    let mass = gm / Planet::Earth.gm();
    if let Some(k) = satellites::number_of(look) {
        let (iron, ice) = MOONS[k];
        let cool = (mass < COLD).then_some(KELVIN);
        let own = Recipe {
            cool,
            ..Recipe::new(mass, iron, ice)
        };
        return (gm < SHINES && mass <= HEAVIEST).then_some(own);
    }
    let (iron, ice) = match Planet::of(look)? {
        Planet::Mercury => (0.68, 0.0),
        Planet::Venus => (0.31, 0.0),
        Planet::Earth => (0.32, 0.0),
        Planet::Moon => (0.02, 0.0),
        Planet::Mars => (0.24, 0.0),
        _ => return None,
    };
    (gm < SHINES && mass <= HEAVIEST).then(|| Recipe::new(mass, iron, ice))
}

/// A planet, or the Sun, near two that hit each other: it pulls at what is on its side more
/// than at the rest. As a body of two that go round each other, in the units and axes of the
/// pieces.
#[derive(Clone, Copy, Debug)]
pub struct Beside {
    pub mass: f64,
    pub radius: f64,
    /// Where it is, seen from the middle of the two, and how fast, when the pieces begin.
    pub x: DVec3,
    pub v: DVec3,
    /// The mass of the two.
    pub pair: f64,
}

/// It counts if its own rule begins nearer than so many times the distance at which the two
/// touch. For our Moon at the Earth the Sun's begins at 185.
const NEAR: f64 = 100.0;

impl Beside {
    /// Where it is so many units of time after the pieces began.
    pub fn at(&self, time: f64) -> DVec3 {
        let root = (self.mass + self.pair).sqrt();
        let (x, w) = (self.x.to_array(), (self.v / root).to_array());
        let end = cosmos_reference::belt::about(x, w, time * root);
        end.map_or(self.x, |e| DVec3::from_array(e.s))
    }

    pub fn near(&self, time: f64) -> Near {
        Near {
            place: self.at(time).as_vec3(),
            mass: self.mass as f32,
            radius: self.radius as f32,
        }
    }

    /// How fast the middle of all pieces goes at the time `end` because this pulls at the far
    /// ones otherwise than at the middle. The pieces are taken as if each had flown straight
    /// from where the two touched, at the time `touch`, to where it is in `heap`.
    pub fn moves(&self, heap: &Heap, touch: f64, end: f64) -> DVec3 {
        const STEPS: usize = 48;
        let each = (heap.pieces.len() / 20_000).max(1);
        let some = (0..heap.pieces.len()).step_by(each);
        let some: Vec<_> = some.map(|i| (heap.pieces[i].x, heap.mass(i))).collect();
        let all: f64 = some.iter().map(|p| p.1).sum();
        let dt = (end - touch).max(0.0) / STEPS as f64;
        let steps = (0..STEPS).map(|k| {
            let share = (k as f64 + 0.5) / STEPS as f64;
            let p = self.at(touch + share * (end - touch));
            let own = p * (-1.0 / p.length().powi(3));
            let sum = some.iter().fold(DVec3::ZERO, |s, (x, m)| {
                let way = p - *x * share;
                let r = way.length().max(self.radius);
                s + (way / (r * r * r) + own) * *m
            });
            sum * (self.mass * dt / all)
        });
        steps.sum()
    }

    /// How far a body of this mass rules that is at `x` when the planet is at `at`.
    pub fn leaves(&self, mass: f64, x: DVec3, at: DVec3) -> f64 {
        x.distance(at) * (mass / (3.0 * self.mass)).cbrt()
    }
}

/// Two bodies that will hit each other, and how the pieces begin.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    /// The two as they were when they touched, the larger one first.
    pub bodies: [Body; 2],
    pub recipes: [Recipe; 2],
    /// How they turn, along the run's axes and in its time ([`Self::turning`]).
    pub turns: [DVec3; 2],
    /// From the run's axes to those of the pieces.
    pub turn: DQuat,
    /// The smaller one from the larger, and its speed, at the beginning.
    pub x: DVec3,
    pub v: DVec3,
    /// From there to the touch.
    pub before: f64,
    pub units: Units,
    /// What else pulls at them so near that it counts.
    pub beside: Option<Beside>,
}

/// What happens next in `all` within the time `within`, if it is a hit that can be shown in
/// `many` pieces: when, and how it begins. `made`: what each is made of.
pub fn foresee(
    all: &System,
    within: f64,
    many: usize,
    made: impl Fn(&Body) -> Option<Recipe>,
) -> Option<(f64, Blow)> {
    let mut then = all.clone();
    let met = then.go_on(within).met.into_iter().next()?;
    let blow = Blow::of(&met, many, made)?;
    let mut then = all.clone();
    then.go((met.at - blow.before * blow.units.time).max(0.0));
    Some((met.at, blow.from_there(&then)?))
}

/// Why what came of a hit is no longer true of the run ([`Blow::holds`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Void {
    /// The body into which the two were joined is not there any more.
    Gone,
    /// Its mass is another: something else has fallen into it, or somebody has changed it.
    OtherMass,
}

/// Masses that differ by less than this share are the same but for rounding. The lightest body
/// of a run is hundreds of times more of the heaviest two that break.
const SAME: f64 = 1e-12;

/// So long after another hit the pieces of the next one begin at the earliest: half a second.
const NEXT: f64 = 1e-7;

/// The hit number `k` of `all`, which is over in the run, to be shown once more: when its
/// pieces begin and when they touch, in time since the start of the run, and how.
/// `made`: what each was made of then.
pub fn once_more(
    all: &[Late],
    k: usize,
    many: usize,
    made: impl Fn(&Body) -> Option<Recipe>,
) -> Option<(f64, f64, Blow)> {
    let hit = &all[k];
    let blow = Blow::of(&hit.met, many, made)?;
    let own = blow.bodies.map(|b| b.id);
    // What fell into one of them just before has to be in it already.
    let last = (all[..k].iter())
        .filter(|l| l.met.kept.is_some_and(|b| own.contains(&b.id)))
        .map(|l| l.at + NEXT)
        .fold(hit.begun, f64::max);
    let from = (hit.at - blow.before * blow.units.time).max(last.min(hit.at));
    let mut there = (*hit.from).clone();
    there.go(from - hit.begun);
    Some((from, hit.at, blow.from_there(&there)?))
}

impl Blow {
    /// Whether what comes of it can still be told to the run: `now` has to be the two and
    /// nothing else.
    pub fn holds(&self, now: Option<&Body>) -> Result<(), Void> {
        let now = now.ok_or(Void::Gone)?;
        match (now.gm / self.gm() - 1.0).abs() < SAME {
            true if now.id == self.bodies[0].id => Ok(()),
            true => Err(Void::Gone),
            false => Err(Void::OtherMass),
        }
    }

    /// Both together, in units of the run.
    pub fn gm(&self) -> f64 {
        self.bodies[0].gm + self.bodies[1].gm
    }

    /// `None` if one of the two cannot break, or if the smaller one would have too few of
    /// `many` pieces to be a world. `made`: what each is made of.
    pub fn of(met: &Met, many: usize, made: impl Fn(&Body) -> Option<Recipe>) -> Option<Self> {
        let bodies = [met.kept?, met.lost];
        let [a, b] = bodies.each_ref().map(made);
        let recipes = [a?, b?];
        let all = recipes[0].mass + recipes[1].mass;
        if recipes[1].mass / all * (many as f64) < 2.0 * LEAST as f64 {
            return None;
        }
        let units = Units::new();
        let x = d(bodies[1].r - bodies[0].r) / units.length;
        let fast = d(bodies[1].v - bodies[0].v) / units.speed;
        // The way they turn round each other is up. Straight on, any will do.
        let up = x.cross(fast);
        let up = if up.length() > 1e-9 * x.length() * fast.length() {
            up.normalize()
        } else {
            x.any_orthonormal_vector()
        };
        let turn = DQuat::from_rotation_arc(up, DVec3::Z);
        let touch = x.length();
        let (mut x, mut v, mut before) = (turn * x, turn * fast, 0.0);
        // Backwards along the way of two points.
        let h = 2.5e-4 * (touch.powi(3) / all).sqrt();
        let pull = |x: DVec3| -x * (all / x.length().powi(3));
        while x.length() < APART * touch && before < LONGEST && x.dot(v) < 0.0 {
            v -= pull(x) * (0.5 * h);
            x -= v * h;
            v -= pull(x) * (0.5 * h);
            before += h;
        }
        Some(Self {
            bodies,
            recipes,
            turns: [DVec3::ZERO; 2],
            turn,
            x,
            v,
            before,
            units,
            beside: None,
        })
    }

    /// The same with the two as they really are in `then`, before they touch. How they are at
    /// the touch the run only knows in between two of its steps, and the way back from there
    /// ends up to a twentieth of the Earth's radius beside them.
    pub fn from_there(mut self, then: &System) -> Option<Self> {
        let [a, b] = self.bodies.map(|b| then.get(b.id).copied());
        let (a, b) = (a?, b?);
        let x = d(b.r - a.r) / self.units.length;
        let v = d(b.v - a.v) / self.units.speed;
        let up = x.cross(v).normalize_or(self.turn.inverse() * DVec3::Z);
        self.turn = DQuat::from_rotation_arc(up, DVec3::Z);
        (self.x, self.v) = (self.turn * x, self.turn * v);
        // How long it takes from there.
        let all = self.recipes[0].mass + self.recipes[1].mass;
        let touch = (self.bodies[0].radius + self.bodies[1].radius) / self.units.length;
        let pull = |x: DVec3| -x * (all / x.length().powi(3));
        let h = 2.5e-4 * (touch.powi(3) / all).sqrt();
        let (mut x, mut v, mut before) = (self.x, self.v, 0.0);
        while x.length() > touch && before < 2.0 * LONGEST {
            v += pull(x) * (0.5 * h);
            x += v * h;
            v += pull(x) * (0.5 * h);
            before += h;
        }
        self.before = before;
        self.beside = self.pulled_by(then, &a, &b);
        Some(self)
    }

    /// The same with the two turning so: axes times radians in a unit of time, as the run has
    /// them.
    pub fn turning(mut self, turns: [DVec3; 2]) -> Self {
        self.turns = turns;
        for (k, r) in self.recipes.iter_mut().enumerate() {
            *r = r.turning(in_pieces(turns[k], &self.units).length());
        }
        self
    }

    /// How they turn as the pieces have it.
    pub fn spins(&self) -> [DVec3; 2] {
        self.turns.map(|t| self.turn * in_pieces(t, &self.units))
    }

    /// The one that pulls most unevenly at the two, `a` and `b`, if that counts.
    fn pulled_by(&self, then: &System, a: &Body, b: &Body) -> Option<Beside> {
        let part = b.gm / (a.gm + b.gm);
        let middle = (a.r + (b.r - a.r) * part, a.v + (b.v - a.v) * part);
        let sun = (then.sun, then.sun_radius, Vec3::ZERO, Vec3::ZERO);
        let others = then.list.iter().filter(|o| o.id != a.id && o.id != b.id);
        let others = others.map(|o| (o.gm, o.radius, o.r, o.v));
        let uneven = |o: &(f64, f64, Vec3, Vec3)| o.0 / (o.2 - middle.0).norm().powi(3);
        let most = others
            .chain([sun])
            .max_by(|p, q| uneven(p).total_cmp(&uneven(q)))?;
        let units = self.units;
        let own = Beside {
            mass: most.0 / units.mass,
            radius: most.1 / units.length,
            x: self.turn * d(most.2 - middle.0) / units.length,
            v: self.turn * d(most.3 - middle.1) / units.speed,
            pair: self.recipes[0].mass + self.recipes[1].mass,
        };
        let touch = (a.radius + b.radius) / units.length;
        (own.leaves(own.pair, DVec3::ZERO, own.x) < NEAR * touch).then_some(own)
    }

    /// The way of the two for [`crate::live::Run`].
    pub fn aim(&self, touch: f64) -> Aim {
        Aim {
            x: self.x,
            v: self.v,
            all: self.recipes[0].mass + self.recipes[1].mass,
            touch,
            meets: None,
            before: self.before,
            near: 1.0,
        }
    }

    /// A place of the pieces, from their middle, in the run's units and axes.
    pub fn out(&self, x: DVec3) -> Vec3 {
        v(self.turn.inverse() * x * self.units.length)
    }

    /// And the other way.
    pub fn inside(&self, r: DVec3) -> DVec3 {
        self.turn * r / self.units.length
    }

    fn mass(&self) -> f64 {
        self.bodies[0].gm + self.bodies[1].gm
    }
}

/// What the run is told when it is over.
#[derive(Clone, Debug)]
pub struct After {
    pub deeds: Vec<Deed>,
    /// What is in none of the bodies, in the run's unit of mass, and its momentum around
    /// the common middle.
    pub gone: f64,
    pub push: Vec3,
    /// How many worlds of `gone` hang together and only had no room in the run, and their mass.
    pub no_room: (usize, f64),
    /// The bodies as they then are, and what each is made of and how it turns.
    pub bodies: Vec<Body>,
    pub remnants: Vec<Remnant>,
}

/// One of the bodies that are left, as the pieces have it.
#[derive(Clone, Debug)]
pub struct Left {
    pub rest: Rest,
    /// The numbers of what is in it in [`Outcome::of`].
    pub of: Vec<u8>,
    /// The one of the two that it looks like.
    pub like: usize,
    /// Its mass and its radius in the run.
    pub gm: f64,
    pub radius: f64,
    /// How fast it turns as a world at rest, no faster than it can bear, and the angular
    /// momentum that is over that.
    pub spin: DVec3,
    pub over: DVec3,
    /// The turn from where its ground was at the beginning, and by how many degrees that is
    /// beside it in the mean, if there is enough of it to tell.
    pub ground: Option<(DQuat, f64)>,
}

/// All that is left, worked out beside the picture.
#[derive(Clone, Debug)]
pub struct Settled {
    /// The largest first.
    pub all: Vec<Left>,
}

/// Two in one place would be one a step later: they count as one. With the numbers in
/// [`Outcome::of`] of what is in each.
fn joined(rests: Vec<(Rest, Vec<u8>)>, wide: impl Fn(f64) -> f64) -> Vec<(Rest, Vec<u8>)> {
    let mut rests = rests;
    let close = |a: &Rest, b: &Rest| a.x.distance(b.x) < 1.1 * (wide(a.mass) + wide(b.mass));
    loop {
        let n = rests.len();
        let pair = (0..n)
            .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
            .find(|&(i, j)| close(&rests[i].0, &rests[j].0));
        let Some((i, j)) = pair else { return rests };
        let (b, more) = rests.remove(j);
        let (a, own) = &mut rests[i];
        own.extend(more);
        let (all, f) = (a.mass + b.mass, b.mass / (a.mass + b.mass));
        // They go round each other too.
        a.turn += b.turn + (b.x - a.x).cross(b.v - a.v) * (a.mass * f);
        a.x += (b.x - a.x) * f;
        a.v += (b.v - a.v) * f;
        a.theia += (b.theia - a.theia) * f;
        a.iron += (b.iron - a.iron) * f;
        a.ice += (b.ice - a.ice) * f;
        a.pieces += b.pieces;
        a.mass = all;
    }
}

/// A world at rest of these shares, and how much larger it is than one of the usual ones that
/// looks like this.
fn at_rest(look: Look, gm: f64, iron: f64, ice: f64) -> (World, f64) {
    // The tables end there. How it is built changes little beyond.
    let some = gm.min(HEAVIEST * Planet::Earth.gm());
    let usual = usual(look, some).unwrap_or(Recipe::new(some / Planet::Earth.gm(), iron, ice));
    // Each takes a third of a second.
    std::thread::scope(|s| {
        let other = (usual.iron, usual.ice) != (iron, ice);
        let whole = other.then(|| s.spawn(|| World::new(&usual, Stuff::Tables).radius));
        let own = World::new(&Recipe { iron, ice, ..usual }, Stuff::Tables);
        let whole = whole.map_or(own.radius, |w| w.join().expect("a world"));
        let by = own.radius / whole;
        (own, by)
    })
}

impl Settled {
    /// `first`: the pieces as they began, `heap`: as `outcome` was counted from.
    pub fn of(blow: &Blow, first: &Heap, heap: &Heap, outcome: &Outcome) -> Self {
        // All that was there is there still, however many pieces it had.
        let share = blow.mass() / outcome.total;
        let wide = |mass: f64| radius_of(blow.bodies[0].look, mass * share) / blow.units.length;
        let big = (0u8..).zip(&outcome.rests);
        let big = big.filter(|(_, r)| r.pieces >= LEAST);
        let mut rests = joined(big.map(|(k, r)| (r.clone(), vec![k])).collect(), wide);
        rests.sort_by(|a, b| b.0.mass.total_cmp(&a.0.mass));
        let one = |(k, (rest, of)): (usize, (Rest, Vec<u8>))| {
            // The first goes on as the larger one of the two. Of the others, whatever is mostly
            // the smaller one looks as that did.
            let like = usize::from(k > 0 && rest.theia > 0.5);
            let look = blow.bodies[like].look;
            let gm = rest.mass * share;
            let (iron, ice) = (rest.iron.clamp(0.0, 1.0), rest.ice.clamp(0.0, 1.0));
            let (world, by) = at_rest(look, gm, iron, ice);
            // As the pieces have it: they are a little more or less than the masses say.
            let turn = rest.turn * (world.mass / rest.mass);
            let spin = world.spin_with(turn.length());
            let axis = turn.normalize_or_zero();
            let held = world.turn_of(spin).min(turn.length());
            let own: Vec<usize> = (0..heap.pieces.len())
                .filter(|&i| of.contains(&outcome.of[i]) && first.theia[i] == (like == 1))
                .collect();
            Left {
                like,
                gm,
                radius: radius_of(look, gm) * by,
                spin: axis * spin,
                over: (turn - axis * held) * (rest.mass / world.mass),
                ground: best_turn(first, heap, &own),
                rest,
                of,
            }
        };
        let one = &one;
        let all = std::thread::scope(|s| {
            let each = rests.into_iter().enumerate();
            let each: Vec<_> = each.map(|r| s.spawn(move || one(r))).collect();
            (each.into_iter().map(|t| t.join().expect("a body"))).collect()
        });
        Self { all }
    }
}

/// `now`: the body into which the run has joined the two, at the moment that `settled` is
/// of, `since` units of time after its pieces were counted. `slip`: how fast the middle of all
/// pieces goes by then, without what a planet beside it does ([`Beside::moves`]). It should
/// stand still, but the pull of a far group of pieces is not quite that which they feel, so
/// this is taken off again; places stay as they are seen.
/// `maps`: how the maps of the two lay when the pieces began, along the run's axes.
/// `next`: the number of the first
/// new body. `room`: how many of those there may be.
///
/// Refused if `now` is not the two alone any more: the pieces know nothing of a third, and
/// its mass would be lost.
#[allow(clippy::too_many_arguments)]
pub fn after(
    blow: &Blow,
    settled: &Settled,
    now: &Body,
    since: f64,
    slip: DVec3,
    maps: [DQuat; 2],
    next: u32,
    room: usize,
) -> Result<After, Void> {
    blow.holds(Some(now))?;
    let units = blow.units;
    let back = blow.turn.inverse();
    let mut bodies = vec![];
    let mut remnants = vec![];
    for (k, l) in settled.all.iter().take(room + 1).enumerate() {
        let own = l.rest.v - slip;
        bodies.push(Body {
            id: if k == 0 { now.id } else { next + k as u32 - 1 },
            look: match k {
                0 => now.look,
                _ => blow.bodies[l.like].look,
            },
            gm: l.gm,
            radius: l.radius,
            r: now.r + blow.out(l.rest.x + own * since),
            v: now.v + blow.out(own) * (1.0 / units.time),
        });
        let ground = l.ground.map_or(DQuat::IDENTITY, |g| g.0);
        let stands = back * turned(l.spin, since) * ground * blow.turn * maps[l.like];
        remnants.push(Remnant {
            iron: l.rest.iron.clamp(0.0, 1.0),
            ice: l.rest.ice.clamp(0.0, 1.0),
            turns: v(back * l.spin / units.time),
            stands: stands.normalize().to_array(),
        });
    }
    let mut deeds = vec![];
    if let Some(first) = bodies.first() {
        deeds.push(Deed::Mass {
            id: now.id,
            before: now.gm,
            after: first.gm,
            radius: first.radius,
        });
        deeds.push(Deed::Move {
            id: now.id,
            r: first.r,
            v: first.v,
        });
        for (k, (b, of)) in bodies.iter().zip(&remnants).enumerate() {
            deeds.extend((k > 0).then_some(Deed::Add(*b)));
            deeds.push(Deed::Remnant { id: b.id, of: *of });
        }
    } else {
        deeds.push(Deed::Remove { id: now.id });
    }
    let kept: f64 = bodies.iter().map(|b| b.gm).sum();
    let push = (bodies.iter()).fold(Vec3::ZERO, |sum, b| sum - (b.v - now.v) * b.gm);
    let out = settled.all.iter().skip(room + 1);
    Ok(After {
        deeds,
        gone: (blow.mass() - kept).max(0.0),
        push,
        no_room: (out.clone().count(), out.map(|l| l.gm).sum()),
        bodies,
        remnants,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world of the usual shares is as large as it is today; without its ice it is smaller,
    /// and without its rock too.
    #[test]
    fn only_other_shares_make_another_size() {
        std::thread::scope(|s| {
            for look in (1..22).map(Look) {
                s.spawn(move || {
                    let gm = 0.01 * Planet::Earth.gm();
                    let Some(own) = usual(look, gm) else {
                        return;
                    };
                    assert_eq!(at_rest(look, gm, own.iron, own.ice).1, 1.0);
                    let denser = at_rest(look, gm, 0.5 * (1.0 + own.iron), 0.0).1;
                    assert!((0.5..0.99).contains(&denser), "{look:?}: {denser}");
                });
            }
        });
    }
}
