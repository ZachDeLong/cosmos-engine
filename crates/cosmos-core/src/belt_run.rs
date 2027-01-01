//! The record of a run of the asteroid belt, and its file (ADR-052).
//!
//! A run is its start and what the player did, each with the tick it was done
//! at. Everything else follows: how long a step is depends only on the bodies
//! that are there (`cosmos_reference::belt::Heavies`), and the numbers do not
//! depend on how steps are put together. So a record has no frames, no speeds
//! and no batches in it, unlike the ring's ([`crate::replay`]).
//!
//! # Two kinds of run
//!
//! In a run of version 1 the giants pull, at most eight bodies in all, and the inner
//! planets are pictures. In one of **version 2** (ADR-069, [`Start::whole`]) the Sun,
//! all planets and our Moon are bodies, each with a size and a look, and what the
//! player does may happen in the middle of a step, which then ends there. Versions of
//! this program from before it read the number 2 and say that they do not know it.
//! Runs of version 1 are read, replayed and written as they always were.
//!
//! # Byte format, version 1
//!
//! Little-endian; `f64` values are stored as their bit patterns.
//!
//! ```text
//! magic            8 bytes  "COSMOSBT"
//! format version   u32      1
//! start kind       u32      1 = the made-up belt, 2 = the known asteroids;
//!                           others are refused
//! seed             u64      ┐
//! asteroids        u64      │ what it is made from
//! jupiter          f64      ┘ (Jupiter's mean longitude, in radians)
//! catalogue        u64      only in kind 2, where seed and jupiter are 0: the
//!                           checksum of the file of known asteroids (ADR-057)
//! dated            u8       1 if the bodies stand as on a real day
//! date             f64      that day, as a Julian date (TDB); 0 if there is none
//! bodies           u32 count, then each body
//! start hash       u64      of all asteroids at tick 0
//! method           u32      1 = the steps of ADR-051
//! receipt          3 × (u32 length, UTF-8): revision, graphics card, driver
//! event count      u64
//! events           tag u8, tick u64, then
//!                    1 add      body
//!                    2 move     id u32, x, y, z, vx, vy, vz f64
//!                    3 mass     id u32, before f64, after f64
//!                    4 remove   id u32
//!                    5 ended    id u32, how u8, into u32
//! end              u64      the last tick
//! bodies hash      u64      of the bodies at the end
//! belt hash        u64      of all asteroids at the end, on the card it was
//!                           made on
//! checksum         u64      FNV-1a hash of every byte before it
//! ```
//!
//! A body is id u32, mass, x, y, z, vx, vy, vz f64, measured from the Sun. The
//! mass of the Sun is 1, the unit of length is 5.2044 au, and a circular orbit
//! there takes 2π units of time. A tick of the file is about a day: a 64th of the long
//! step. In here it is a 64th of that in both versions ([`DAY`]).
//!
//! # Version 2
//!
//! The same, but: the format version is 2; the method is 2; a tick of the file is
//! that in here, 23 minutes; a body is id u32, look u8, mass, radius, x, y, z, vx, vy,
//! vz; and event 3 has the new radius after the two masses. The body [`SUN`] is not in
//! the list of the start, where it has the mass 1. It can be moved and weighed like the
//! others. As it is what all is measured from, moving it moves all the others back.
//! `Ended` with how = 2 means that the Sun took the body in, with its mass.
//!
//! # Version 3
//!
//! Version 2 with a body in it that looks like a moon of Saturn, Jupiter or Neptune: look 10
//! and up. Programs that do not know those say that the file is from a newer one.
//!
//! # Version 4
//!
//! A system that the player builds (research/notes/own-system.md). As version 3, but: the
//! start kind is 3, and at the start there is a star of one Sun and nothing else, so seed,
//! asteroids, jupiter, date and the number of bodies are 0; and there is one more event:
//!
//! ```text
//!                    6 look     id u32, look u8, radius f64
//! ```
//!
//! No other start has that event, and every record that starts so has this version.
//!
//! So has every other run of version 2 or 3 in which worlds break if they hit each other
//! (research/notes/remnants.md), whether any has yet or not: the version alone says that they
//! do. In a run of an older version they join, also if somebody goes on with it. It begins as
//! those do, and has one more event, which such a system may have too:
//!
//! ```text
//!                    7 remnant  id u32, iron f64, ice f64, turns x, y, z f64,
//!                               stands x, y, z, w f64
//! ```
//!
//! The checksum is tested before anything else is read. It guards against
//! accidents, not against forgery, so everything after it is checked too.
//!
//! **Ended** is a check, not a command. A replay works out for itself that the
//! Sun swallowed Jupiter, and refuses to go on if the file says otherwise.

use crate::Vec3;
use crate::hash::StableHasher;
use crate::replay::{
    MAX_RECEIPT_FIELD, Reader, Receipt, ReplayError, is_valid_mass, validate_receipt,
};
use crate::run4::{End, MAX_MOONS, Out, checksum};
use std::fmt;

/// Leading bytes of every saved belt.
pub const MAGIC: [u8; 8] = *b"COSMOSBT";
pub const FORMAT_VERSION: u32 = 1;
/// Of runs in which everything is a body.
pub const WHOLE_VERSION: u32 = 2;
/// And of those in which a moon of another planet is one.
pub const MOONS_VERSION: u32 = 3;
/// And of systems that the player builds, [`Start::empty`], and of runs in which worlds break
/// ([`Record::breaks`]).
pub const OWN_VERSION: u32 = 4;
/// The belt that `cosmos_reference::belt::made_up` makes.
const MADE_UP: u32 = 1;
/// The belt that `cosmos_reference::known` makes from its file.
const KNOWN: u32 = 2;
/// No asteroids at all.
const EMPTY: u32 = 3;
const METHOD: u32 = 1;
const WHOLE_METHOD: u32 = 2;
/// Ticks in about a day: the finest step of the asteroids, and a tick in files of
/// version 1.
pub const DAY: u64 = 64;
/// The Sun, as something the player can take and weigh. Version 2 only.
pub const SUN: u32 = u32::MAX;
/// Most bodies beside the Sun in a run of version 2.
pub const MOST_BODIES: usize = 20;
/// Least mass of a body in a run of version 2, in Suns: 20 billion tonnes.
pub const LIGHTEST: f64 = 1e-14;
/// A Sun that is taken away leaves this mass behind, in Suns: about that of the dwarf
/// planet Ceres. All is measured from it still.
pub const GHOST: f64 = 1e-9;
/// Most asteroids of a run.
pub const MAX_ASTEROIDS: u64 = 1 << 27;
/// Most changes and ends in one run.
pub const MAX_EVENTS: usize = 1 << 16;
/// The last tick there may be: 190 million years.
pub const MAX_TICK: u64 = DAY << 36;
/// Bodies from the start have lower numbers. Those put in count up from here.
pub const FIRST_NEW: u32 = 100;
/// The heaviest body, in Suns.
pub const HEAVIEST: f64 = 100.0;
/// A body is put down no nearer to the Sun or to another. Two that circle each
/// other closer than this would take the processor ages, and two in one place
/// would be one a step later.
pub const NEAREST: f64 = 0.002;
/// And no farther out, and no faster.
pub const FARTHEST: f64 = 1e4;
pub const FASTEST: f64 = 100.0;

const BODY_BYTES: u64 = 4 + 1 + 8 * 8;
const MIN_EVENT_BYTES: u64 = 1 + 8 + 4;
const REMNANT_BYTES: u64 = 4 + 9 * 8;
const MAX_EVENT_BYTES: u64 = 1 + 8 + REMNANT_BYTES;
const CHECK_BYTES: usize = 8;
/// Largest valid file. Readers can refuse a longer one before reading it.
pub const MAX_ENCODED_BYTES: u64 = (8 + 4 + 4)
    + (8 + 8 + 8 + 8 + 1 + 8)
    + (4 + MOST_BODIES as u64 * BODY_BYTES)
    + (8 + 4)
    + 3 * (4 + MAX_RECEIPT_FIELD as u64)
    + (8 + MAX_EVENTS as u64 * MAX_EVENT_BYTES)
    + (8 + 8 + 8)
    + CHECK_BYTES as u64;

/// What a body looks like, and how large it is for its mass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Look(pub u8);

impl Look {
    pub const STAR: Self = Self(0);
    /// Mercury is 1, then Venus, Earth, our Moon, Mars, Jupiter to Neptune, which is 9.
    pub const LAST_PLANET: Self = Self(9);
    /// Then the moons of Saturn, Jupiter and Neptune in the order of
    /// `cosmos_reference::satellites`: Mimas is 10, Triton 21.
    pub const LAST: Self = Self(21);
    /// In a run of version 1, which does not say.
    pub const NONE: Self = Self(255);
}

/// A planet or star, measured from the Sun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Never used again in a run.
    pub id: u32,
    pub look: Look,
    pub gm: f64,
    /// 0 in a run of version 1.
    pub radius: f64,
    pub r: Vec3,
    pub v: Vec3,
}

/// What is left of a world that broke, besides its mass, place and size: what it is made of
/// and how it turns (research/notes/remnants.md). No orbit depends on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Remnant {
    /// Shares of its mass; the rest is rock.
    pub iron: f64,
    pub ice: f64,
    /// Its axis times radians in a unit of time.
    pub turns: Vec3,
    /// How its map lies at the tick of the event: the turn, as a quaternion x, y, z, w, that
    /// takes x to its longitude 0, y to 90 degrees east and z to its north.
    pub stands: [f64; 4],
}

/// What a run starts from.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// All planets and our Moon are bodies, and `bodies` has them: version 2.
    pub whole: bool,
    pub seed: u64,
    pub asteroids: u64,
    /// Jupiter's mean longitude: its companions are put around it.
    pub jupiter: f64,
    /// The checksum of the file that the asteroids come from, if they are real.
    pub catalogue: Option<u64>,
    /// The day the bodies stand as they do, as a Julian date (TDB). `None`:
    /// they are made up too.
    pub date: Option<f64>,
    pub bodies: Vec<Body>,
    /// Of all asteroids. What is made again must have the same.
    pub hash: u64,
}

/// What happened to a body at a step boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// A star is put in, thrown or not.
    Add(Body),
    /// A body is taken, and put down or thrown somewhere else.
    Move {
        id: u32,
        r: Vec3,
        v: Vec3,
    },
    Mass {
        id: u32,
        before: f64,
        after: f64,
        /// How large it is then. 0 in a run of version 1.
        radius: f64,
    },
    Remove {
        id: u32,
    },
    /// It looks like another world from now on, and is so large. Only in a system of the
    /// player's own.
    Look {
        id: u32,
        look: Look,
        radius: f64,
    },
    /// It is what is left of a world that broke. Only in runs with sizes and looks.
    Remnant {
        id: u32,
        of: Remnant,
    },
    /// It ended by itself, in the step that ends here.
    Ended {
        id: u32,
        how: End,
    },
}

impl Deed {
    /// Whether the player did it.
    pub fn is_change(&self) -> bool {
        !matches!(self, Self::Ended { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub tick: u64,
    pub deed: Deed,
}

/// Hashes of where a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Last {
    pub bodies: u64,
    pub belt: u64,
}

/// Why a file or a change was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum BeltError {
    /// The file is a run of the ring.
    Ring,
    NotABelt,
    /// Made by a version of the program that knows more.
    Newer(&'static str, u32),
    /// A field that cannot be read.
    Read(ReplayError),
    Start(&'static str),
    Event {
        number: usize,
        why: &'static str,
    },
}

impl fmt::Display for BeltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ring => write!(
                f,
                "this is a saved ring, not an asteroid belt. Open it in the ring"
            ),
            Self::NotABelt => write!(f, "not a saved asteroid belt"),
            Self::Newer(what, code) => {
                write!(f, "this version does not know its {what} ({code})")
            }
            Self::Read(e) => e.fmt(f),
            Self::Start(why) => write!(f, "the start is not valid: {why}"),
            Self::Event { number, why } => write!(f, "event {number}: {why}"),
        }
    }
}

impl std::error::Error for BeltError {}

impl From<ReplayError> for BeltError {
    fn from(e: ReplayError) -> Self {
        Self::Read(e)
    }
}

/// Hash of the bodies, in order.
pub fn hash_bodies(bodies: impl IntoIterator<Item = Body>) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(b"cosmos-bodies-v1");
    for b in bodies {
        h.u32(b.id);
        h.f64(b.gm);
        h.vec3(b.r);
        h.vec3(b.v);
    }
    h.finish()
}

fn check_mass(gm: f64) -> Result<(), &'static str> {
    if is_valid_mass(gm) && gm <= HEAVIEST {
        return Ok(());
    }
    Err("a mass must be between 0 and 100 Suns")
}

/// Hash of all of a run of version 2, with the mass and size of the Sun.
pub fn hash_whole<'a>(sun: f64, radius: f64, bodies: impl IntoIterator<Item = &'a Body>) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(b"cosmos-bodies-v2");
    h.f64(sun);
    h.f64(radius);
    for b in bodies {
        h.u32(b.id);
        h.u32(b.look.0 as u32);
        h.f64(b.gm);
        h.f64(b.radius);
        h.vec3(b.r);
        h.vec3(b.v);
    }
    h.finish()
}

const NOTHING: &str = "it needs a mass";

/// The least that size times size times size over mass may be, in the units of a run: then
/// something at the surface goes round in six minutes. The Earth has 180 times as much, and
/// the lightest star that can be thrown nearly twice. Two things that are denser could circle
/// each other so fast that nobody can follow them.
const DENSEST: f64 = 1e-12;

/// The least radius of something of the mass `gm`.
pub fn least_radius(gm: f64) -> f64 {
    // A little more, for the rounding of what is checked with it.
    crate::detmath::cbrt(DENSEST * gm) * (1.0 + 1e-9)
}

/// Whether something of the mass `gm` can be of that size: up to 500 times the Sun's.
fn check_radius(radius: f64, gm: f64) -> Result<(), &'static str> {
    // A NaN is in no range.
    if radius > 0.0 && radius <= 0.5 && radius * radius * radius >= DENSEST * gm {
        return Ok(());
    }
    Err("the size is out of range")
}

/// `nearest`: to the Sun.
fn check_place(r: Vec3, v: Vec3, nearest: f64) -> Result<(), &'static str> {
    // A NaN is in no range.
    if !(nearest..=FARTHEST).contains(&r.norm()) {
        return Err("the place is too near the Sun or too far out");
    }
    if !(0.0..=FASTEST).contains(&v.norm()) {
        return Err("the speed is too high");
    }
    Ok(())
}

/// Most bodies of a run, and how near to the Sun one may be put: in version 2 it may
/// also be put into it.
fn limits(whole: bool) -> (usize, f64) {
    match whole {
        true => (MOST_BODIES, 1e-7),
        false => (MAX_MOONS, NEAREST),
    }
}

fn check_body(b: &Body, whole: bool) -> Result<(), &'static str> {
    check_mass(b.gm)?;
    check_place(b.r, b.v, limits(whole).1)?;
    match whole {
        true if b.look > Look::LAST => Err("nobody knows what it looks like"),
        true if b.gm < LIGHTEST => Err(NOTHING),
        true => check_radius(b.radius, b.gm),
        // Files have no room for these.
        false if b.look != Look::NONE || b.radius != 0.0 => Err("this run has no sizes"),
        false => Ok(()),
    }
}

fn check_remnant(of: &Remnant) -> Result<(), &'static str> {
    // A NaN is in no range.
    let share = |x: f64| (0.0..=1.0).contains(&x);
    if !(share(of.iron) && share(of.ice) && of.iron + of.ice <= 1.0 + 1e-9) {
        return Err("nothing can be made of that");
    }
    // No faster than something goes round the densest there may be.
    if !(0.0..=1.0 / DENSEST).contains(&of.turns.norm2()) {
        return Err("it turns too fast");
    }
    let all: f64 = of.stands.iter().map(|x| x * x).sum();
    if !(0.999_999..=1.000_001).contains(&all) {
        return Err("nothing can stand like that");
    }
    Ok(())
}

impl Start {
    /// A star of one Sun and nothing else, for a system that the player builds.
    pub fn empty() -> Self {
        Self {
            whole: true,
            seed: 0,
            asteroids: 0,
            jupiter: 0.0,
            catalogue: None,
            date: None,
            bodies: vec![],
            hash: 0,
        }
    }

    /// Whether it is [`Self::empty`]: no other start is without asteroids.
    pub fn is_own(&self) -> bool {
        self.whole && self.asteroids == 0
    }

    fn check(&self) -> Result<(), BeltError> {
        let bad = |why| Err(BeltError::Start(why));
        if self.is_own() {
            let hash = self.hash;
            return match *self
                == (Self {
                    hash,
                    ..Self::empty()
                }) {
                true if self.jupiter.to_bits() == 0 => Ok(()),
                _ => bad("an empty system has something in it"),
            };
        }
        if !(1..=MAX_ASTEROIDS).contains(&self.asteroids) {
            return bad("the number of asteroids is out of range");
        }
        if !(-100.0..=100.0).contains(&self.jupiter) {
            return bad("Jupiter's place is out of range");
        }
        if self.date.is_some_and(|d| !(-1e7..=1e7).contains(&d)) {
            return bad("the date is out of range");
        }
        // Real ones are somewhere on a day, and nothing about them is made up.
        let made_up = self.seed != 0 || self.jupiter.to_bits() != 0;
        if self.catalogue.is_some() && (self.date.is_none() || made_up) {
            return bad("its asteroids are neither real nor made up");
        }
        let (most, nearest) = limits(self.whole);
        if self.bodies.len() > most {
            return bad("there are too many bodies");
        }
        let mut next = 0;
        for (k, b) in self.bodies.iter().enumerate() {
            let near = |a: &Body| (a.r - b.r).norm() < nearest.max(a.radius + b.radius);
            if self.bodies[..k].iter().any(near) {
                return bad("two bodies are too close to each other");
            }
            if !(next..FIRST_NEW).contains(&b.id) {
                return bad("the bodies are not in order");
            }
            next = b.id + 1;
            check_body(b, self.whole).map_err(BeltError::Start)?;
        }
        Ok(())
    }
}

/// The bodies of a record as its events go by, and the rules an event must
/// keep. Whether steps ever end at its tick, and what is near then, shows only
/// in the run itself.
#[derive(Clone, Debug, PartialEq)]
struct Living {
    whole: bool,
    own: bool,
    /// Number and mass, in order, and the Sun's behind them in version 2.
    alive: Vec<(u32, f64)>,
    next: u32,
    tick: u64,
    /// The last event was a change, or there was none: no body can have ended
    /// at this tick any more.
    changed: bool,
}

impl Living {
    fn new(start: &Start) -> Self {
        let sun = start.whole.then_some((SUN, 1.0));
        Self {
            whole: start.whole,
            own: start.is_own(),
            alive: start
                .bodies
                .iter()
                .map(|b| (b.id, b.gm))
                .chain(sun)
                .collect(),
            next: FIRST_NEW,
            tick: 0,
            changed: true,
        }
    }

    fn at(&self, id: u32) -> Result<usize, &'static str> {
        let found = self.alive.iter().position(|m| m.0 == id);
        found.ok_or("there is no such body")
    }

    /// Check `e` and take it in. On error nothing is changed.
    fn take(&mut self, e: &Event) -> Result<(), &'static str> {
        if e.tick < self.tick || e.tick > MAX_TICK {
            return Err("it is not in order of time");
        }
        if !self.whole && !e.tick.is_multiple_of(DAY) {
            return Err("it is not between two steps");
        }
        let (most, nearest) = limits(self.whole);
        match e.deed {
            Deed::Add(b) => {
                if self.alive.len() >= most + self.whole as usize {
                    return Err(match self.whole {
                        true => "there are twenty bodies already",
                        false => "there are eight bodies already",
                    });
                }
                if b.id != self.next {
                    return Err("the new body has the wrong number");
                }
                check_body(&b, self.whole)?;
                self.alive.push((b.id, b.gm));
                self.next += 1;
            }
            Deed::Move { id, r, v } => {
                self.at(id)?;
                check_place(r, v, nearest)?;
            }
            Deed::Mass {
                id,
                before,
                after,
                radius,
            } => {
                let k = self.at(id)?;
                check_mass(after)?;
                match self.whole {
                    true if after < LIGHTEST => return Err(NOTHING),
                    true => check_radius(radius, after)?,
                    false if radius != 0.0 => return Err("this run has no sizes"),
                    false => {}
                }
                if before.to_bits() != self.alive[k].1.to_bits() {
                    return Err("the body had another mass");
                }
                // In version 2 its size alone may change.
                if !self.whole && after.to_bits() == before.to_bits() {
                    return Err("the mass does not change");
                }
                self.alive[k].1 = after;
            }
            Deed::Remove { id } => {
                if id == SUN {
                    return Err("the Sun cannot be put away");
                }
                let k = self.at(id)?;
                self.alive.remove(k);
            }
            Deed::Look { id, look, radius } => {
                if !self.own {
                    return Err("in this run nothing gets another look");
                }
                let k = self.at(id)?;
                if id == SUN || look == Look::STAR || look > Look::LAST {
                    return Err("it cannot look like that");
                }
                check_radius(radius, self.alive[k].1)?;
            }
            Deed::Remnant { id, of } => {
                if !self.whole {
                    return Err("in this run nothing breaks");
                }
                self.at(id)?;
                if id == SUN {
                    return Err("the Sun does not break");
                }
                check_remnant(&of)?;
            }
            Deed::Ended { id, how } => {
                if self.changed && e.tick == self.tick {
                    return Err("no body can end here");
                }
                let k = self.at(id)?;
                if id == SUN {
                    return Err("the Sun does not end");
                }
                let into = match how {
                    End::Merged { into } => Some(into),
                    End::HitPlanet => self.whole.then_some(SUN),
                    End::Escaped => None,
                };
                if let Some(into) = into {
                    let mass = self.alive[k].1;
                    let to = self.at(into)?;
                    if to == k {
                        return Err("a body cannot fall into itself");
                    }
                    self.alive[to].1 += mass;
                }
                self.alive.remove(k);
            }
        }
        self.tick = e.tick;
        self.changed = e.deed.is_change();
        Ok(())
    }
}

/// A checked record. It can grow, and be cut to go on from an earlier point.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    start: Start,
    receipt: Receipt,
    /// Worlds that hit each other break in this run. Else they join, as in all runs from
    /// before there was that.
    breaks: bool,
    events: Vec<Event>,
    end: u64,
    now: Living,
}

impl Record {
    pub fn new(start: Start, receipt: Receipt) -> Result<Self, BeltError> {
        start.check()?;
        validate_receipt(&receipt)?;
        let now = Living::new(&start);
        Ok(Self {
            start,
            receipt,
            // There is no older version with such a system in it.
            breaks: now.own,
            events: vec![],
            end: 0,
            now,
        })
    }

    /// Whether worlds that hit each other break in this run. A file of version 4 says yes and
    /// every older one no: what happened in those stays as it was.
    pub fn breaks(&self) -> bool {
        self.breaks
    }

    /// Have them break from now on, or not. Only where everything is a body, so nowhere else. A
    /// system that the player builds and a run in which something broke stay as they are.
    pub fn set_breaks(&mut self, breaks: bool) {
        let left = |e: &Event| matches!(e.deed, Deed::Remnant { .. });
        let must = self.is_own() || self.events.iter().any(left);
        self.breaks = (breaks || must) && self.start.whole;
    }

    pub fn start(&self) -> &Start {
        &self.start
    }

    /// Say what the asteroids of the start turned out to be.
    pub fn set_start_hash(&mut self, hash: u64) {
        self.start.hash = hash;
    }

    /// Where and how the run was made. Never checked.
    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }

    pub fn set_receipt(&mut self, receipt: Receipt) -> Result<(), BeltError> {
        validate_receipt(&receipt)?;
        self.receipt = receipt;
        Ok(())
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// The last tick.
    pub fn end(&self) -> u64 {
        self.end
    }

    /// The number the next new body gets.
    pub fn next_id(&self) -> u32 {
        self.now.next
    }

    /// Whether everything in it is a body.
    pub fn is_whole(&self) -> bool {
        self.start.whole
    }

    /// Whether it is a system that the player builds from nothing.
    pub fn is_own(&self) -> bool {
        self.start.is_own()
    }

    /// The mass of body `id` at the end.
    pub fn mass_of(&self, id: u32) -> Option<f64> {
        self.now.at(id).ok().map(|k| self.now.alive[k].1)
    }

    /// The run has reached `tick`, and nothing happened since the last event.
    pub fn reach(&mut self, tick: u64) {
        debug_assert!(self.end <= tick && tick <= MAX_TICK);
        self.end = self.end.max(tick);
    }

    /// Add `deed` at `tick`. On error nothing is changed.
    pub fn push(&mut self, tick: u64, deed: Deed) -> Result<(), BeltError> {
        let number = self.events.len() + 1;
        let refuse = |why| BeltError::Event { number, why };
        if number > MAX_EVENTS {
            return Err(refuse("a run cannot hold more changes"));
        }
        let e = Event { tick, deed };
        self.now.take(&e).map_err(refuse)?;
        self.breaks |= matches!(e.deed, Deed::Remnant { .. });
        self.events.push(e);
        self.end = self.end.max(tick);
        Ok(())
    }

    /// The record as it was at `tick`, after its first `events` events.
    pub fn cut(&self, tick: u64, events: usize) -> Self {
        let mut now = Living::new(&self.start);
        for e in &self.events[..events] {
            now.take(e).expect("a checked event");
        }
        assert!(now.tick <= tick && tick <= self.end);
        Self {
            start: self.start.clone(),
            receipt: self.receipt.clone(),
            breaks: self.breaks,
            events: self.events[..events].to_vec(),
            end: tick,
            now,
        }
    }

    /// The lowest that knows all that is in it.
    fn version(&self) -> u32 {
        // One of its bodies is or was a moon of another planet than the Earth.
        let moon = |b: &Body| b.look > Look::LAST_PLANET;
        let put_in = |e: &Event| matches!(&e.deed, Deed::Add(b) if moon(b));
        match self.start.whole {
            true if self.breaks => OWN_VERSION,
            true if self.start.bodies.iter().any(moon) || self.events.iter().any(put_in) => {
                MOONS_VERSION
            }
            true => WHOLE_VERSION,
            false => FORMAT_VERSION,
        }
    }

    pub fn encode(&self, last: Last) -> Vec<u8> {
        let s = &self.start;
        let mut out = Out(MAGIC.to_vec());
        out.u32(self.version());
        out.u32(match s.catalogue {
            _ if s.is_own() => EMPTY,
            Some(_) => KNOWN,
            None => MADE_UP,
        });
        out.u64(s.seed);
        out.u64(s.asteroids);
        out.f64s(&[s.jupiter]);
        s.catalogue.into_iter().for_each(|c| out.u64(c));
        out.0.push(s.date.is_some() as u8);
        out.f64s(&[s.date.unwrap_or(0.0)]);
        out.u32(s.bodies.len() as u32);
        s.bodies
            .iter()
            .for_each(|b| write_body(&mut out, b, s.whole));
        out.u64(s.hash);
        out.u32(if s.whole { WHOLE_METHOD } else { METHOD });
        let by = &self.receipt;
        for s in [&by.revision, &by.backend, &by.driver] {
            out.string(s);
        }
        out.u64(self.events.len() as u64);
        self.events
            .iter()
            .for_each(|e| write_event(&mut out, e, s.whole));
        out.u64(self.end / unit(s.whole));
        out.u64(last.bodies);
        out.u64(last.belt);
        let sum = checksum(&out.0);
        out.u64(sum);
        out.0
    }

    /// Read and check a file.
    pub fn decode(bytes: &[u8]) -> Result<(Self, Last), BeltError> {
        if bytes.starts_with(&crate::replay::MAGIC) {
            return Err(BeltError::Ring);
        }
        if !bytes.starts_with(&MAGIC) {
            return Err(BeltError::NotABelt);
        }
        let mut r = Reader {
            bytes,
            pos: MAGIC.len(),
        };
        let version = r.u32()?;
        let whole = match version {
            FORMAT_VERSION => false,
            WHOLE_VERSION | MOONS_VERSION | OWN_VERSION => true,
            _ => return Err(BeltError::Newer("format version", version)),
        };
        let damaged = BeltError::Read(ReplayError::Damaged);
        let Some((body, sum)) = bytes.split_last_chunk::<CHECK_BYTES>() else {
            return Err(damaged);
        };
        if body.len() < r.pos || u64::from_le_bytes(*sum) != checksum(body) {
            return Err(damaged);
        }
        r.bytes = body;
        let kind = r.u32()?;
        // A system of one's own has the last version, and so has any run with a remnant.
        let known = match version {
            OWN_VERSION => [MADE_UP, KNOWN, EMPTY].contains(&kind),
            _ => [MADE_UP, KNOWN].contains(&kind),
        };
        if !known {
            return Err(BeltError::Newer("kind of start", kind));
        }
        let (seed, asteroids, jupiter) = (r.u64()?, r.u64()?, r.f64()?);
        let catalogue = (kind == KNOWN).then(|| r.u64()).transpose()?;
        let date = match (r.u8()?, r.f64()?) {
            (0, d) if d.to_bits() == 0 => None,
            (1, d) => Some(d),
            _ => return Err(BeltError::Start("the date is out of range")),
        };
        let count = r.u32()?;
        if count as usize > limits(whole).0 {
            return Err(BeltError::Start("there are too many bodies"));
        }
        let bodies = (0..count)
            .map(|_| read_body(&mut r, whole))
            .collect::<Result<_, _>>()?;
        let start = Start {
            whole,
            seed,
            asteroids,
            jupiter,
            catalogue,
            date,
            bodies,
            hash: r.u64()?,
        };
        if start.is_own() != (kind == EMPTY) {
            return Err(damaged);
        }
        let method = r.u32()?;
        if method != if whole { WHOLE_METHOD } else { METHOD } {
            return Err(BeltError::Newer("way of stepping", method));
        }
        let receipt = Receipt {
            revision: r.string()?,
            backend: r.string()?,
            driver: r.string()?,
        };
        let mut new = Self::new(start, receipt)?;
        new.set_breaks(version == OWN_VERSION);
        let count = r.u64()?;
        let limit = ((body.len() - r.pos) as u64 / MIN_EVENT_BYTES).min(MAX_EVENTS as u64);
        if count > limit {
            return Err(BeltError::Read(ReplayError::TooLarge {
                what: "event count",
                found: count,
                limit,
            }));
        }
        for _ in 0..count {
            let e = read_event(&mut r, whole)?;
            new.push(e.tick, e.deed)?;
        }
        let end = r.u64()?.saturating_mul(unit(whole));
        if !(new.end..=MAX_TICK).contains(&end) {
            return Err(BeltError::Start("its last tick is out of range"));
        }
        new.end = end;
        if new.version() != version {
            return Err(damaged);
        }
        let last = Last {
            bodies: r.u64()?,
            belt: r.u64()?,
        };
        if r.pos != body.len() {
            return Err(BeltError::Read(ReplayError::TrailingBytes {
                offset: r.pos,
                extra: body.len() - r.pos,
            }));
        }
        Ok((new, last))
    }
}

/// Ticks in one of the file.
fn unit(whole: bool) -> u64 {
    if whole { 1 } else { DAY }
}

fn write_vec(out: &mut Out, v: Vec3) {
    out.f64s(&[v.x, v.y, v.z]);
}

fn write_body(out: &mut Out, b: &Body, whole: bool) {
    out.u32(b.id);
    if whole {
        out.0.push(b.look.0);
    }
    out.f64s(&[b.gm]);
    if whole {
        out.f64s(&[b.radius]);
    }
    write_vec(out, b.r);
    write_vec(out, b.v);
}

fn write_event(out: &mut Out, e: &Event, whole: bool) {
    let tick = e.tick / unit(whole);
    match e.deed {
        Deed::Add(b) => {
            out.tag(1, tick);
            write_body(out, &b, whole);
        }
        Deed::Move { id, r, v } => {
            out.tag(2, tick);
            out.u32(id);
            write_vec(out, r);
            write_vec(out, v);
        }
        Deed::Mass {
            id,
            before,
            after,
            radius,
        } => {
            out.tag(3, tick);
            out.u32(id);
            out.f64s(&[before, after]);
            if whole {
                out.f64s(&[radius]);
            }
        }
        Deed::Remove { id } => {
            out.tag(4, tick);
            out.u32(id);
        }
        Deed::Look { id, look, radius } => {
            out.tag(6, tick);
            out.u32(id);
            out.0.push(look.0);
            out.f64s(&[radius]);
        }
        Deed::Remnant { id, of } => {
            out.tag(7, tick);
            out.u32(id);
            out.f64s(&[of.iron, of.ice]);
            write_vec(out, of.turns);
            out.f64s(&of.stands);
        }
        Deed::Ended { id, how } => {
            out.tag(5, tick);
            out.u32(id);
            let (code, into) = match how {
                End::Merged { into } => (1, into),
                End::HitPlanet => (2, 0),
                End::Escaped => (3, 0),
            };
            out.0.push(code);
            out.u32(into);
        }
    }
}

fn read_vec(r: &mut Reader) -> Result<Vec3, ReplayError> {
    Ok(Vec3::new(r.f64()?, r.f64()?, r.f64()?))
}

fn read_body(r: &mut Reader, whole: bool) -> Result<Body, ReplayError> {
    Ok(Body {
        id: r.u32()?,
        look: if whole { Look(r.u8()?) } else { Look::NONE },
        gm: r.f64()?,
        radius: if whole { r.f64()? } else { 0.0 },
        r: read_vec(r)?,
        v: read_vec(r)?,
    })
}

fn read_event(r: &mut Reader, whole: bool) -> Result<Event, ReplayError> {
    let unknown = |field, code| Err(ReplayError::UnknownCode { field, code });
    let (code, tick) = (r.u8()?, r.u64()?.saturating_mul(unit(whole)));
    let deed = match code {
        1 => Deed::Add(read_body(r, whole)?),
        2 => Deed::Move {
            id: r.u32()?,
            r: read_vec(r)?,
            v: read_vec(r)?,
        },
        3 => Deed::Mass {
            id: r.u32()?,
            before: r.f64()?,
            after: r.f64()?,
            radius: if whole { r.f64()? } else { 0.0 },
        },
        4 => Deed::Remove { id: r.u32()? },
        5 => {
            let id = r.u32()?;
            let how = match (r.u8()?, r.u32()?) {
                (1, into) => End::Merged { into },
                (2, 0) => End::HitPlanet,
                (3, 0) => End::Escaped,
                (code, _) => return unknown("end", code),
            };
            Deed::Ended { id, how }
        }
        6 => Deed::Look {
            id: r.u32()?,
            look: Look(r.u8()?),
            radius: r.f64()?,
        },
        7 => Deed::Remnant {
            id: r.u32()?,
            of: Remnant {
                iron: r.f64()?,
                ice: r.f64()?,
                turns: read_vec(r)?,
                stands: [r.f64()?, r.f64()?, r.f64()?, r.f64()?],
            },
        },
        code => return unknown("event", code),
    };
    Ok(Event { tick, deed })
}

#[cfg(test)]
mod tests;
