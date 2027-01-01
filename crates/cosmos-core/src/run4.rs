//! Run-file formats 4 and 5: runs with several moons (ADR-040,
//! docs/SEVERAL-MOONS.md), and runs whose tracers take steps about the moons
//! (ADR-046, docs/NEAR-MOON.md).
//!
//! A run that never moves a moon and never has others stays in format 1. One
//! that moved its one moon before format 5 existed is in format 2 or 3.
//! [`crate::replay::Replay`] reads and writes those as it always did. It calls
//! this module for the others.
//!
//! The two have one layout. Format 5 is for tracer methods that format 4 does
//! not have, so a program that only knows 4 says at once which format it cannot
//! read. It also holds runs that have moved their one moon without a hand-over.
//!
//! ```text
//! magic            8 bytes  "COSMOSRP"
//! format version   u32      4 or 5
//! ring kind        u32      1 = the standard ring, 2 = Saturn's ring (ADR-063);
//!                           others are refused
//! ring parameters  u32 length, bytes: empty for kind 1. For kind 2 the checksum of the
//!                           measurement that its particles are laid out by, a u64
//! preset           u32 length, UTF-8: a name to show, never checked
//! generator ver.   u32 ┐    the ring kind
//! seed             u64 │
//! tracers          u64 │ as in formats 1 to 3
//! encounter factor f64 │
//! dt               f64 │
//! moon mass        f64 │
//! initial hash     u64 ┘
//! tracer method    u32      format 4: 1 = wh_polar until the hand-over, then
//!                               wh_moons
//!                           format 5: 3 = wh_polar until the first move or the
//!                               hand-over, then wh_near
//!                           4 = wh_polar until the hand-over, then wh_solid:
//!                               tracers splash off the moons by the rule in
//!                               cosmos_reference::splash (ADR-043)
//!                           2 stays unused. Previews wrote it in format 4 for
//!                               splashes, and those files are refused
//! moon method      u32      2 = cosmos_reference::moons: moons merge when the
//!                               discs that are drawn touch. 1, never
//!                               released, let them merge at a quarter of that
//! start            u8       0 = the ring's own moon, by the rules of formats
//!                               1 and 3 until the hand-over
//!                           1 = these moons: u32 count, then each moon
//! receipt          3 × (u32 length, UTF-8)
//! event count      u64
//! events           tag u8, then
//!                    1 advance   steps u64
//!                    2 mass      tick u64, id u32, before f64, after f64
//!                    3 move      tick u64, id u32, x, y, vx, vy f64. In
//!                                format 5 it may start farther out than 1, if
//!                                the orbit comes within 1.1 (ADR-053)
//!                    4 hand over tick u64, moon
//!                    5 add       tick u64, moon
//!                    6 remove    tick u64, id u32
//!                    7 ended     tick u64, id u32, how u8, into u32
//!                    8 density   tick u64, optical depth f64: only with
//!                                method 4. What splashes off a moon hits a
//!                                ring of this depth (ADR-048), or with 0, as
//!                                at the start, passes through it
//!                    9 left      tick u64, moon: what is left of a moon that
//!                                broke, which it is from now on
//!                   10 split     tick u64, moon: a new one, of the mass that
//!                                the breaks at this tick have set free
//! final tick       u64
//! moons hash       u64      of the moons at the final tick. 0 without a
//!                               hand-over: the exact orbit of one moon calls
//!                               the platform's sin and cos
//! checksum         u64      FNV-1a hash of every byte before it
//! ```
//!
//! The checksum is tested before anything else, so a damaged or shortened file
//! is always refused. It guards against accidents, not against forgery.
//!
//! A moon is id u32, mass f64, x, y, vx, vy f64, relative to the planet.
//!
//! **Hand over** is the point from which the moons pull on each other. It
//! stores where the first moon was, bit for bit, because the exact orbit used
//! until then calls the platform's `sin` and `cos`.
//!
//! Until then the moon's changes are [`Event::Edit`] and [`Event::Move`], as in
//! formats 1 to 3. Afterwards every change is a [`MoonEvent`]. Format 4 always
//! has a hand-over or starts with other moons. Format 5 has one of these or a
//! move, and otherwise the run belongs in format 1.
//!
//! **Ended** is a check, not a command. Playback works out for itself that two
//! moons merged, and refuses to go on if the file says otherwise.

use crate::hash::StableHasher;
use crate::replay::{
    CloseRule, Event, Header, Kernel, MAGIC, MAX_EVENTS, MAX_RECEIPT_FIELD, MassEdit, MoonMove,
    Reader, Receipt, Replay, ReplayError, check_reach, is_valid_mass,
};
use crate::saturn;
use crate::scenario::RingKind;
use crate::state::ForceModel;

pub const FORMAT_VERSION_MOONS: u32 = 4;
/// The format of runs with a [`TracerMethod`] that format 4 does not have.
pub const FORMAT_VERSION_METHOD: u32 = 5;
/// Solid moons in the previews of 22 December 2026, in format 4. Never released
/// and never used again.
pub const PREVIEW_METHOD: u32 = 2;
/// Most moons at one time.
pub const MAX_MOONS: usize = 8;
const MOON_METHOD: u32 = 2;
/// Smallest encoded event: an advance.
const MIN_EVENT_BYTES: u64 = 9;
/// An encoded moon.
pub(crate) const MOON_BYTES: u64 = 4 + 5 * 8;
const CHECK_BYTES: u64 = 8;
/// At least what this header has beyond that of formats 1 to 3: ring, preset,
/// methods, starting moons, the final hash and the checksum.
pub(crate) const MORE_HEADER_BYTES: u64 =
    8 + 4 + MAX_RECEIPT_FIELD as u64 + 8 + 5 + MAX_MOONS as u64 * MOON_BYTES + 8 + CHECK_BYTES;

/// How tracers are stepped once a moon has been moved or others have joined it.
/// Until then every run steps by `wh_polar`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TracerMethod {
    /// Every moon is a kick, however close (formats 2 to 4). Close to a moon
    /// this throws out tracers that really stay.
    #[default]
    Kicks,
    /// A step that would bring a tracer close to a moon follows an exact orbit
    /// about that moon (format 5, ADR-046).
    AboutMoons,
    /// Tracers splash off the moons' discs (format 5, ADR-043). They need no
    /// steps about the moons: a disc covers the place where those are taken.
    Solid,
}

impl TracerMethod {
    pub const ALL: [Self; 3] = [Self::Kicks, Self::AboutMoons, Self::Solid];

    /// Its number in a file. 2 is [`PREVIEW_METHOD`].
    pub fn number(self) -> u32 {
        match self {
            Self::Kicks => 1,
            Self::AboutMoons => 3,
            Self::Solid => 4,
        }
    }

    /// The format of a run with several moons and this method.
    pub fn format_version(self) -> u32 {
        match self {
            Self::Kicks => FORMAT_VERSION_MOONS,
            Self::AboutMoons | Self::Solid => FORMAT_VERSION_METHOD,
        }
    }
}

/// A moon relative to the planet, in the ring plane (G = 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoonState {
    /// Counts up from 0 in one run and is never reused.
    pub id: u32,
    pub mass: f64,
    pub pos: [f64; 2],
    pub vel: [f64; 2],
}

/// The moons at tick 0.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// The ring's own moon, number 0.
    Ring,
    /// These, numbered from 0. The ring's own moon is not there.
    Moons(Vec<MoonState>),
}

/// How a moon left the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Merged { into: u32 },
    HitPlanet,
    Escaped,
}

/// What happens to one of several moons at a step boundary, except for
/// [`MoonEvent::Ended`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoonEvent {
    Mass {
        tick: u64,
        id: u32,
        before: f64,
        after: f64,
    },
    Move {
        tick: u64,
        id: u32,
        pos: [f64; 2],
        vel: [f64; 2],
    },
    HandOver {
        tick: u64,
        first: MoonState,
    },
    Add {
        tick: u64,
        moon: MoonState,
    },
    Remove {
        tick: u64,
        id: u32,
    },
    /// During the advance before it, at the end of step `tick`.
    Ended {
        tick: u64,
        id: u32,
        how: End,
    },
    /// What splashes off a solid moon hits a ring of this optical depth from now
    /// on, or with 0 passes through it (ADR-048).
    Density {
        tick: u64,
        depth: f64,
    },
    /// Two moons hit each other so hard that they broke. The one that they were made
    /// into is from now on only what is left of it, there and as fast as this says.
    Left {
        tick: u64,
        moon: MoonState,
    },
    /// Another moon that is left of the same break. It is made of what the first is not.
    Split {
        tick: u64,
        moon: MoonState,
    },
}

/// How far from the planet what is left of a break may be.
const LEFT: std::ops::RangeInclusive<f64> = 0.31..=1.15;

/// The highest optical depth of a ring that stops the spray.
pub const MOST_DENSE: f64 = 1.5;

/// What a record with several moons holds beyond the header, receipt, method
/// and events.
#[derive(Clone, Debug, PartialEq)]
pub struct Several {
    pub preset: String,
    pub start: Start,
    /// [`hash_moons`] at the final tick.
    pub moons_hash: u64,
}

/// Hash of every moon's number, mass, position and velocity, in order.
pub fn hash_moons(moons: &[MoonState]) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(b"cosmos-moons-v1");
    for m in moons {
        h.u32(m.id);
        for x in [m.mass, m.pos[0], m.pos[1], m.vel[0], m.vel[1]] {
            h.f64(x);
        }
    }
    h.finish()
}

fn check_mass(seq: u64, mass: f64) -> Result<(), ReplayError> {
    let bits = mass.to_bits();
    if is_valid_mass(mass) {
        Ok(())
    } else {
        Err(ReplayError::InvalidMass { seq, bits })
    }
}

/// The rule for a dragged or thrown moon (ADR-038).
fn check_place(seq: u64, mass: f64, pos: [f64; 2], vel: [f64; 2]) -> Result<(), ReplayError> {
    check_mass(seq, mass)?;
    let close = CloseRule::Mark;
    let m = MoonMove {
        tick: 0,
        pos,
        vel,
        close,
    };
    m.check(seq, mass)
}

/// What a break leaves may be on any orbit: nobody has put it there.
fn check_left(seq: u64, m: &MoonState) -> Result<(), ReplayError> {
    check_mass(seq, m.mass)?;
    let near = LEFT.contains(&m.pos[0].hypot(m.pos[1]));
    let slow = m.vel[0].hypot(m.vel[1]) < 5.0;
    if m.mass > 0.0 && near && slow {
        return Ok(());
    }
    let why = "what is left of a moon cannot be there";
    Err(ReplayError::InvalidMove { seq, why })
}

impl MoonEvent {
    pub fn tick(&self) -> u64 {
        match *self {
            Self::Mass { tick, .. }
            | Self::Move { tick, .. }
            | Self::HandOver { tick, .. }
            | Self::Add { tick, .. }
            | Self::Remove { tick, .. }
            | Self::Density { tick, .. }
            | Self::Left { tick, .. }
            | Self::Split { tick, .. }
            | Self::Ended { tick, .. } => tick,
        }
    }
}

/// The moons of a record as its events go by: their numbers and masses, and
/// the rules every event must keep.
#[derive(Clone, Debug)]
pub(crate) struct Living {
    /// Number and mass, oldest first.
    pub alive: Vec<(u32, f64)>,
    /// The number the next moon gets.
    pub next: u32,
    /// The moons pull on each other: from tick 0, or since the hand-over.
    pub several: bool,
    pub tick: u64,
    /// The tick of the last end in the present advance, if one may follow.
    last_end: Option<u64>,
    /// The ring's optical depth for splashes.
    pub density: f64,
    /// Mass that breaks have set free at this tick.
    loose: f64,
}

impl Living {
    pub fn new(header: &Header, start: &Start) -> Result<Self, ReplayError> {
        let mut new = Self {
            alive: vec![(0, header.moon_mass)],
            next: 1,
            several: false,
            tick: 0,
            last_end: None,
            density: 0.0,
            loose: 0.0,
        };
        if let Start::Moons(list) = start {
            new.several = true;
            new.alive.clear();
            for (k, m) in list.iter().enumerate() {
                if m.id != k as u32 || k >= MAX_MOONS {
                    return Err(ReplayError::HeaderMismatch("list of moons"));
                }
                check_place(0, m.mass, m.pos, m.vel)?;
                check_reach(0, m.pos, TracerMethod::Kicks)?;
                new.alive.push((m.id, m.mass));
            }
            new.next = list.len() as u32;
        }
        Ok(new)
    }

    fn at(&self, seq: u64, id: u32) -> Result<usize, ReplayError> {
        let found = self.alive.iter().position(|m| m.0 == id);
        let why = "there is no such moon";
        found.ok_or(ReplayError::InvalidMove { seq, why })
    }

    fn change_mass(&mut self, seq: u64, k: usize, by: [f64; 2]) -> Result<(), ReplayError> {
        let [before, after] = by;
        check_mass(seq, before)?;
        check_mass(seq, after)?;
        if before.to_bits() != self.alive[k].1.to_bits() {
            return Err(ReplayError::InconsistentBefore {
                seq,
                expected: self.alive[k].1.to_bits(),
                found: before.to_bits(),
            });
        }
        if after.to_bits() == before.to_bits() {
            return Err(ReplayError::NoOpEdit { seq });
        }
        self.alive[k].1 = after;
        Ok(())
    }

    /// Check event number `seq` and apply it. On error the moons may be half
    /// changed: check on a clone.
    pub fn take(&mut self, seq: u64, e: &Event) -> Result<(), ReplayError> {
        let bad = |why| Err(ReplayError::InvalidMove { seq, why });
        let tick = match *e {
            Event::Advance(0) => return Err(ReplayError::ZeroAdvance { seq }),
            Event::Advance(steps) => {
                self.loose = 0.0;
                self.last_end = Some(self.tick.saturating_add(1));
                let end = self.tick.checked_add(steps);
                self.tick = end.ok_or(ReplayError::Overflow { seq })?;
                return Ok(());
            }
            Event::Moons(MoonEvent::Ended { tick: t, id, how }) => {
                if !self.several || self.last_end.is_none_or(|l| t < l) || t > self.tick {
                    return bad("a moon cannot end here");
                }
                self.last_end = Some(t);
                let (_, mass) = self.alive.remove(self.at(seq, id)?);
                if let End::Merged { into } = how {
                    let k = self.at(seq, into)?;
                    self.alive[k].1 += mass;
                }
                return Ok(());
            }
            Event::Edit(m) => m.tick,
            Event::Move(m) => m.tick,
            Event::Moons(m) => m.tick(),
        };
        if tick != self.tick {
            return Err(ReplayError::EditTickMismatch {
                seq,
                expected: self.tick,
                found: tick,
            });
        }
        self.last_end = None;
        match *e {
            Event::Advance(_) => {}
            Event::Edit(_) | Event::Move(_) if self.several => {
                return bad("it does not say which moon");
            }
            Event::Edit(m) => self.change_mass(seq, 0, [m.before, m.after])?,
            Event::Move(m) if m.close != CloseRule::Mark => {
                return bad("close tracers are marked in this format");
            }
            Event::Move(m) => m.check(seq, self.alive[0].1)?,
            Event::Moons(MoonEvent::HandOver { first, .. }) => {
                let own = self.alive.first().map(|m| (m.0, m.1.to_bits()));
                let same = own == Some((first.id, first.mass.to_bits()));
                let state = [first.pos, first.vel].concat();
                if self.several || !same || !state.iter().all(|x| x.is_finite()) {
                    return bad("the hand-over does not fit");
                }
                self.several = true;
            }
            Event::Moons(_) if !self.several => {
                return bad("the moons do not pull on each other yet");
            }
            Event::Moons(MoonEvent::Density { depth, .. }) => {
                // Written in one way only: no -0, and nothing that changes nothing.
                let fits = (0.0..=MOST_DENSE).contains(&depth) && depth.is_sign_positive();
                if !fits {
                    return bad("the ring cannot be that dense");
                }
                if depth.to_bits() == self.density.to_bits() {
                    return Err(ReplayError::NoOpEdit { seq });
                }
                self.density = depth;
            }
            Event::Moons(MoonEvent::Mass {
                id, before, after, ..
            }) => {
                let k = self.at(seq, id)?;
                self.change_mass(seq, k, [before, after])?;
            }
            Event::Moons(MoonEvent::Move { id, pos, vel, .. }) => {
                check_place(seq, self.alive[self.at(seq, id)?].1, pos, vel)?;
            }
            Event::Moons(MoonEvent::Add { moon, .. }) => {
                if self.alive.len() >= MAX_MOONS {
                    return bad("there are eight moons already");
                }
                if moon.id != self.next {
                    return bad("the new moon has the wrong number");
                }
                check_place(seq, moon.mass, moon.pos, moon.vel)?;
                // By no method may a moon be added farther out.
                check_reach(seq, moon.pos, TracerMethod::Kicks)?;
                self.next += 1;
                self.alive.push((moon.id, moon.mass));
            }
            Event::Moons(MoonEvent::Remove { id, .. }) => {
                self.alive.remove(self.at(seq, id)?);
            }
            Event::Moons(MoonEvent::Left { moon, .. }) => {
                check_left(seq, &moon)?;
                let k = self.at(seq, moon.id)?;
                let gone = self.alive[k].1 - moon.mass;
                if gone < 0.0 {
                    return bad("more is left than there was");
                }
                self.loose += gone;
                self.alive[k].1 = moon.mass;
            }
            Event::Moons(MoonEvent::Split { moon, .. }) => {
                if self.alive.len() >= MAX_MOONS {
                    return bad("there are eight moons already");
                }
                if moon.id != self.next {
                    return bad("the new moon has the wrong number");
                }
                check_left(seq, &moon)?;
                if moon.mass > self.loose {
                    return bad("more is left than there was");
                }
                self.loose -= moon.mass;
                self.next += 1;
                self.alive.push((moon.id, moon.mass));
            }
            Event::Moons(MoonEvent::Ended { .. }) => unreachable!("taken above"),
        }
        Ok(())
    }
}

/// Check everything that needs no simulation; returns the final tick.
pub(crate) fn validate(
    header: &Header,
    part: &Several,
    events: &[Event],
) -> Result<u64, ReplayError> {
    header.validate()?;
    let too_long = |what, found: usize, limit| ReplayError::TooLarge {
        what,
        found: found as u64,
        limit,
    };
    if events.len() as u64 > MAX_EVENTS {
        return Err(too_long("event count", events.len(), MAX_EVENTS));
    }
    let most = MAX_RECEIPT_FIELD as u64;
    if part.preset.len() as u64 > most {
        return Err(too_long("preset name length", part.preset.len(), most));
    }
    let mut moons = Living::new(header, &part.start)?;
    for (seq, e) in events.iter().enumerate() {
        moons.take(seq as u64, e)?;
    }
    if !moons.several {
        return Err(ReplayError::HeaderMismatch("format version"));
    }
    Ok(moons.tick)
}

/// Write a version 4 or 5 record.
pub(crate) fn encode(r: &Replay) -> Vec<u8> {
    let h = r.header();
    // A run with one moon has none of this.
    let none = Several {
        preset: String::new(),
        start: Start::Ring,
        moons_hash: 0,
    };
    let part = r.several().unwrap_or(&none);
    let mut out = Out(MAGIC.to_vec());
    out.u32(r.method().format_version());
    out.u32(h.generator_version);
    match h.kind() {
        Ok(RingKind::Saturn) => {
            out.u32(8);
            out.u64(saturn::check());
        }
        _ => out.u32(0),
    }
    out.string(&part.preset);
    out.u32(h.generator_version);
    out.u64(h.seed);
    out.u64(h.tracers);
    out.f64s(&[h.encounter_hill_factor, h.dt, h.moon_mass]);
    out.u64(h.initial_hash);
    out.u32(r.method().number());
    out.u32(MOON_METHOD);
    match &part.start {
        Start::Ring => out.0.push(0),
        Start::Moons(list) => {
            out.0.push(1);
            out.u32(list.len() as u32);
            list.iter().for_each(|m| out.moon(m));
        }
    }
    let by = r.receipt();
    for s in [&by.revision, &by.backend, &by.driver] {
        out.string(s);
    }
    out.u64(r.events().len() as u64);
    r.events().iter().for_each(|e| out.event(e));
    out.u64(r.final_tick());
    out.u64(part.moons_hash);
    out.u64(checksum(&out.0));
    out.0
}

pub(crate) fn checksum(bytes: &[u8]) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(bytes);
    h.finish()
}

/// Read a version 4 or 5 record from its first byte.
pub(crate) fn decode(bytes: &[u8]) -> Result<Replay, ReplayError> {
    let mut r = Reader { bytes, pos: 0 };
    if r.take(MAGIC.len())? != MAGIC {
        return Err(ReplayError::BadMagic);
    }
    let version = r.u32()?;
    if !(FORMAT_VERSION_MOONS..=FORMAT_VERSION_METHOD).contains(&version) {
        return Err(ReplayError::UnsupportedVersion(version));
    }
    let Some((bytes, sum)) = bytes.split_last_chunk::<{ CHECK_BYTES as usize }>() else {
        return Err(ReplayError::Damaged);
    };
    if bytes.len() < r.pos || u64::from_le_bytes(*sum) != checksum(bytes) {
        return Err(ReplayError::Damaged);
    }
    r.bytes = bytes;
    let kind = r.u32()?;
    let long = r.u32()?;
    let known = match RingKind::ALL.into_iter().find(|k| k.number() == kind) {
        Some(RingKind::Standard) => long == 0,
        Some(RingKind::Saturn) => long == 8 && r.u64()? == saturn::check(),
        None => false,
    };
    if !known {
        return Err(ReplayError::HeaderMismatch("ring"));
    }
    let preset = r.string()?;
    let header = Header {
        generator_version: r.u32()?,
        seed: r.u64()?,
        tracers: r.u64()?,
        force: ForceModel::NEWTON_NBODY,
        kernel: Kernel::WhPolar,
        encounter_hill_factor: r.f64()?,
        dt: r.f64()?,
        moon_mass: r.f64()?,
        initial_hash: r.u64()?,
    };
    if header.generator_version != kind {
        return Err(ReplayError::HeaderMismatch("ring"));
    }
    let number = r.u32()?;
    if (version, number) == (FORMAT_VERSION_MOONS, PREVIEW_METHOD) {
        return Err(ReplayError::Preview);
    }
    let method = TracerMethod::ALL
        .into_iter()
        .find(|m| (m.format_version(), m.number()) == (version, number))
        .ok_or(ReplayError::UnsupportedMethod(number))?;
    let number = r.u32()?;
    if number != MOON_METHOD {
        return Err(ReplayError::UnsupportedMoonMethod(number));
    }
    let start = match r.u8()? {
        0 => Start::Ring,
        1 => {
            let count = r.u32()? as usize;
            if count > MAX_MOONS {
                return Err(ReplayError::HeaderMismatch("list of moons"));
            }
            Start::Moons((0..count).map(|_| moon(&mut r)).collect::<Result<_, _>>()?)
        }
        code => {
            return Err(ReplayError::UnknownCode {
                field: "start",
                code,
            });
        }
    };
    let receipt = Receipt {
        revision: r.string()?,
        backend: r.string()?,
        driver: r.string()?,
    };
    let count = r.u64()?;
    let left = (bytes.len() - r.pos) as u64;
    if count > MAX_EVENTS || count * MIN_EVENT_BYTES > left {
        return Err(ReplayError::TooLarge {
            what: "event count",
            found: count,
            limit: MAX_EVENTS.min(left / MIN_EVENT_BYTES),
        });
    }
    let mut events = Vec::with_capacity(count as usize);
    let mut several = start != Start::Ring;
    for _ in 0..count {
        let e = event(&mut r, several)?;
        several |= matches!(e, Event::Moons(MoonEvent::HandOver { .. }));
        events.push(e);
    }
    let final_tick = r.u64()?;
    let moons_hash = r.u64()?;
    if r.pos != bytes.len() {
        return Err(ReplayError::TrailingBytes {
            offset: r.pos,
            extra: bytes.len() - r.pos,
        });
    }
    let part = Several {
        preset,
        start,
        moons_hash,
    };
    let replay = if several {
        Replay::with_moons(header, part, events, receipt)?
    } else {
        // One moon, moved without a hand-over. Nothing else has a place here.
        if version == FORMAT_VERSION_MOONS {
            return Err(ReplayError::HeaderMismatch("format version"));
        }
        if !part.preset.is_empty() || moons_hash != 0 {
            return Err(ReplayError::HeaderMismatch("list of moons"));
        }
        Replay::new(header, events, receipt)?
    };
    let replay = replay.with_method(method)?;
    if replay.final_tick() != final_tick {
        return Err(ReplayError::FinalTickMismatch {
            expected: replay.final_tick(),
            found: final_tick,
        });
    }
    Ok(replay)
}

pub(crate) struct Out(pub Vec<u8>);

impl Out {
    pub fn u32(&mut self, x: u32) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }

    pub fn u64(&mut self, x: u64) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }

    pub fn f64s(&mut self, v: &[f64]) {
        v.iter().for_each(|x| self.u64(x.to_bits()));
    }

    pub fn string(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }

    pub fn tag(&mut self, tag: u8, tick: u64) {
        self.0.push(tag);
        self.u64(tick);
    }

    fn moon(&mut self, m: &MoonState) {
        self.u32(m.id);
        self.f64s(&[m.mass, m.pos[0], m.pos[1], m.vel[0], m.vel[1]]);
    }

    fn mass(&mut self, tick: u64, id: u32, by: [f64; 2]) {
        self.tag(2, tick);
        self.u32(id);
        self.f64s(&by);
    }

    fn placed(&mut self, tick: u64, id: u32, pos: [f64; 2], vel: [f64; 2]) {
        self.tag(3, tick);
        self.u32(id);
        self.f64s(&pos);
        self.f64s(&vel);
    }

    fn event(&mut self, e: &Event) {
        match *e {
            Event::Advance(steps) => self.tag(1, steps),
            Event::Edit(m) => self.mass(m.tick, 0, [m.before, m.after]),
            Event::Move(m) => self.placed(m.tick, 0, m.pos, m.vel),
            Event::Moons(MoonEvent::Mass {
                tick,
                id,
                before,
                after,
            }) => self.mass(tick, id, [before, after]),
            Event::Moons(MoonEvent::Move { tick, id, pos, vel }) => {
                self.placed(tick, id, pos, vel);
            }
            Event::Moons(MoonEvent::HandOver { tick, first }) => {
                self.tag(4, tick);
                self.moon(&first);
            }
            Event::Moons(MoonEvent::Add { tick, moon }) => {
                self.tag(5, tick);
                self.moon(&moon);
            }
            Event::Moons(MoonEvent::Remove { tick, id }) => {
                self.tag(6, tick);
                self.u32(id);
            }
            Event::Moons(MoonEvent::Density { tick, depth }) => {
                self.tag(8, tick);
                self.f64s(&[depth]);
            }
            Event::Moons(MoonEvent::Left { tick, moon }) => {
                self.tag(9, tick);
                self.moon(&moon);
            }
            Event::Moons(MoonEvent::Split { tick, moon }) => {
                self.tag(10, tick);
                self.moon(&moon);
            }
            Event::Moons(MoonEvent::Ended { tick, id, how }) => {
                self.tag(7, tick);
                self.u32(id);
                let (code, into) = match how {
                    End::Merged { into } => (1, into),
                    End::HitPlanet => (2, 0),
                    End::Escaped => (3, 0),
                };
                self.0.push(code);
                self.u32(into);
            }
        }
    }
}

fn moon(r: &mut Reader) -> Result<MoonState, ReplayError> {
    Ok(MoonState {
        id: r.u32()?,
        mass: r.f64()?,
        pos: [r.f64()?, r.f64()?],
        vel: [r.f64()?, r.f64()?],
    })
}

/// `several`: the moons pull on each other by now, so a change of mass or
/// place is a [`MoonEvent`].
fn event(r: &mut Reader, several: bool) -> Result<Event, ReplayError> {
    let code = r.u8()?;
    let tick = r.u64()?;
    let own = |id: u32| match id {
        0 => Ok(()),
        _ => Err(ReplayError::HeaderMismatch(
            "moon number before a hand-over",
        )),
    };
    Ok(match code {
        1 => Event::Advance(tick),
        2 => {
            let (id, before, after) = (r.u32()?, r.f64()?, r.f64()?);
            if several {
                Event::Moons(MoonEvent::Mass {
                    tick,
                    id,
                    before,
                    after,
                })
            } else {
                own(id)?;
                Event::Edit(MassEdit {
                    tick,
                    before,
                    after,
                })
            }
        }
        3 => {
            let id = r.u32()?;
            let (pos, vel) = ([r.f64()?, r.f64()?], [r.f64()?, r.f64()?]);
            if several {
                Event::Moons(MoonEvent::Move { tick, id, pos, vel })
            } else {
                own(id)?;
                Event::Move(MoonMove {
                    tick,
                    pos,
                    vel,
                    close: CloseRule::Mark,
                })
            }
        }
        4 => Event::Moons(MoonEvent::HandOver {
            tick,
            first: moon(r)?,
        }),
        5 => Event::Moons(MoonEvent::Add {
            tick,
            moon: moon(r)?,
        }),
        6 => Event::Moons(MoonEvent::Remove { tick, id: r.u32()? }),
        7 => {
            let id = r.u32()?;
            let how = match (r.u8()?, r.u32()?) {
                (1, into) => End::Merged { into },
                (2, 0) => End::HitPlanet,
                (3, 0) => End::Escaped,
                (code, _) => return Err(ReplayError::UnknownCode { field: "end", code }),
            };
            Event::Moons(MoonEvent::Ended { tick, id, how })
        }
        8 => Event::Moons(MoonEvent::Density {
            tick,
            depth: r.f64()?,
        }),
        9 => Event::Moons(MoonEvent::Left {
            tick,
            moon: moon(r)?,
        }),
        10 => Event::Moons(MoonEvent::Split {
            tick,
            moon: moon(r)?,
        }),
        code => {
            return Err(ReplayError::UnknownCode {
                field: "event",
                code,
            });
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::Recorder;

    fn put(id: u32, mass: f64, pos: [f64; 2]) -> MoonState {
        MoonState {
            id,
            mass,
            pos,
            vel: MoonMove::circular(0, pos, mass).vel,
        }
    }

    /// One of every event, and a merger.
    fn sample() -> (Several, Vec<Event>) {
        let how = End::Merged { into: 2 };
        let add = |tick, moon| MoonEvent::Add { tick, moon };
        let mut events = vec![
            Event::Advance(7),
            Event::Edit(MassEdit {
                tick: 7,
                before: Header::ring(5, 16).unwrap().moon_mass,
                after: 2e-5,
            }),
            Event::Moons(MoonEvent::HandOver {
                tick: 7,
                first: put(0, 2e-5, [0.0, 0.9]),
            }),
            Event::Moons(add(7, put(1, 1e-6, [0.7, 0.0]))),
            Event::Moons(add(7, put(2, 3e-5, [0.0, 0.7]))),
            Event::Advance(50),
        ];
        let later = [
            MoonEvent::Ended {
                tick: 31,
                id: 0,
                how,
            },
            MoonEvent::Mass {
                tick: 57,
                id: 2,
                before: 3e-5 + 2e-5,
                after: 3e-5,
            },
            MoonEvent::Move {
                tick: 57,
                id: 2,
                pos: [0.6, 0.0],
                vel: put(2, 3e-5, [0.6, 0.0]).vel,
            },
            MoonEvent::Remove { tick: 57, id: 1 },
            add(57, put(3, 0.0, [0.8, 0.0])),
        ];
        events.extend(later.map(Event::Moons));
        events.push(Event::Advance(1));
        let part = Several {
            preset: "Mond über Ring".into(),
            start: Start::Ring,
            moons_hash: 9,
        };
        (part, events)
    }

    fn build(part: Several, events: Vec<Event>) -> Result<Replay, ReplayError> {
        let header = Header::ring(5, 16).unwrap();
        Replay::with_moons(header, part, events, Receipt::default())
    }

    #[test]
    fn every_event_survives_the_round_trip() {
        let (part, events) = sample();
        let run = build(part.clone(), events).unwrap();
        let bytes = run.encode();
        assert_eq!(run.format_version(), 4);
        assert_eq!(Replay::decode(&bytes).unwrap(), run);
        for n in 0..bytes.len() {
            assert!(Replay::decode(&bytes[..n]).is_err(), "cut at {n}");
        }
        for (at, bit) in (0..bytes.len()).flat_map(|at| (0..8).map(move |b| (at, b))) {
            let mut bad = bytes.clone();
            bad[at] ^= 1 << bit;
            assert!(Replay::decode(&bad).is_err(), "byte {at} bit {bit}");
        }
        let mut bad = bytes.clone();
        bad.push(0);
        assert_eq!(Replay::decode(&bad), Err(ReplayError::Damaged));
        let start = Start::Moons(vec![put(0, 1e-5, [0.7, 0.0]), put(1, 1e-6, [0.0, 0.8])]);
        let part = Several { start, ..part };
        let run = build(part, vec![Event::Advance(3)]).unwrap();
        assert_eq!(Replay::decode(&run.encode()).unwrap(), run);
    }

    /// The method of the moons is under the checksum. A file with another one,
    /// the first rule for merging or one of a later version, is refused by
    /// number even if its checksum is right, in both formats.
    #[test]
    fn a_file_with_another_moon_method_is_refused() {
        let (part, events) = sample();
        let at = 8 + 4 + 4 + 4 + (4 + part.preset.len()) + 4 + 8 + 8 + 3 * 8 + 8 + 4;
        let old = build(part, events).unwrap();
        let new = old.clone().with_method(TracerMethod::AboutMoons).unwrap();
        for (file, method) in [(&old, 1), (&old, 3), (&new, 1), (&new, 3)] {
            let mut bytes = file.encode();
            assert_eq!(bytes[at..at + 4], MOON_METHOD.to_le_bytes());
            bytes[at] = method;
            assert_eq!(Replay::decode(&bytes), Err(ReplayError::Damaged));
            let end = bytes.len() - CHECK_BYTES as usize;
            let sum = checksum(&bytes[..end]);
            bytes[end..].copy_from_slice(&sum.to_le_bytes());
            let other = ReplayError::UnsupportedMoonMethod(method as u32);
            assert!(
                other
                    .to_string()
                    .contains(&format!("moons by method {method},"))
            );
            assert_eq!(Replay::decode(&bytes), Err(other));
        }
    }

    /// Every method has its own format, and a file with a method that its format
    /// does not have is refused by number, even if its checksum is right.
    #[test]
    fn the_method_decides_the_format() {
        let (part, events) = sample();
        let old = build(part.clone(), events).unwrap();
        let new = old.clone().with_method(TracerMethod::AboutMoons).unwrap();
        assert_ne!(old, new);
        assert_eq!((old.format_version(), new.format_version()), (4, 5));
        let (a, b) = (old.encode(), new.encode());
        assert_eq!(Replay::decode(&b).unwrap(), new);
        assert_eq!(Replay::decode(&a).unwrap(), old);
        let at = 8 + 4 + 4 + 4 + (4 + part.preset.len()) + 4 + 8 + 8 + 3 * 8 + 8;
        let differ: Vec<usize> = (0..a.len() - 8).filter(|&i| a[i] != b[i]).collect();
        assert_eq!(differ, [8, at], "the format and the method");
        // A solid one has the same bytes but for its number.
        let solid = old.clone().with_method(TracerMethod::Solid).unwrap();
        let c = solid.encode();
        assert_eq!(Replay::decode(&c).unwrap(), solid);
        let differ: Vec<usize> = (0..b.len() - 8).filter(|&i| b[i] != c[i]).collect();
        assert_eq!((differ, c[at]), (vec![at], 4));
        for (file, method) in [(&a, 2u8), (&a, 3), (&a, 4), (&b, 1), (&b, 2), (&b, 5)] {
            let mut bad = file.clone();
            bad[at] = method;
            let end = bad.len() - CHECK_BYTES as usize;
            let sum = checksum(&bad[..end]);
            bad[end..].copy_from_slice(&sum.to_le_bytes());
            let no = match (bad[8], method) {
                (4, 2) => ReplayError::Preview,
                _ => ReplayError::UnsupportedMethod(method as u32),
            };
            assert_eq!(Replay::decode(&bad), Err(no));
        }
    }

    /// The ring's density belongs to solid moons, comes after the hand-over, and is
    /// written in one way only.
    #[test]
    fn a_density_needs_solid_moons() {
        let (part, mut events) = sample();
        let density = |tick, depth| Event::Moons(MoonEvent::Density { tick, depth });
        let end: u64 = events
            .iter()
            .map(|e| if let Event::Advance(n) = e { *n } else { 0 })
            .sum();
        let before = events.clone();
        events.extend([density(end, 0.1), Event::Advance(4), density(end + 4, 0.0)]);
        let run = build(part.clone(), events.clone()).unwrap();
        let solid = run.clone().with_method(TracerMethod::Solid).unwrap();
        let bytes = solid.encode();
        assert_eq!(Replay::decode(&bytes).unwrap(), solid);
        for method in [TracerMethod::Kicks, TracerMethod::AboutMoons] {
            assert!(run.clone().with_method(method).is_err());
        }
        // The first event has no hand-over before it.
        assert!(build(part.clone(), vec![density(0, 0.1)]).is_err());
        for depth in [f64::NAN, f64::INFINITY, -0.1, -0.0, 0.0, 1.51] {
            let mut bad = before.clone();
            bad.push(density(end, depth));
            assert!(build(part.clone(), bad).is_err(), "{depth}");
        }
    }

    /// A run that moves its one moon needs no hand-over in format 5. Without a
    /// move it stays in format 1.
    #[test]
    fn one_moved_moon_in_format_5() {
        let header = Header::ring(5, 16).unwrap();
        let mut rec = Recorder::new(header, Receipt::default()).unwrap();
        rec.set_method(TracerMethod::AboutMoons);
        rec.advance(3).unwrap();
        rec.set_moon_mass(2e-5).unwrap();
        let before = rec.replay();
        assert_eq!(
            (before.format_version(), before.method()),
            (1, TracerMethod::Kicks)
        );
        let m = MoonMove::thrown(3, [0.7, 0.1], [0.1, 0.2], 2e-5);
        rec.place_moon(m.pos, m.vel).unwrap();
        rec.advance(9).unwrap();
        let mut run = rec.replay();
        assert_eq!(
            (run.format_version(), run.method()),
            (5, TracerMethod::AboutMoons)
        );
        let bytes = run.encode();
        assert_eq!(Replay::decode(&bytes).unwrap(), run);
        run.add_checksum();
        assert_eq!(run.encode(), bytes, "it has one already");
        for n in 0..bytes.len() {
            assert!(Replay::decode(&bytes[..n]).is_err(), "cut at {n}");
        }
        for (at, bit) in (0..bytes.len()).flat_map(|at| (0..8).map(move |b| (at, b))) {
            let mut bad = bytes.clone();
            bad[at] ^= 1 << bit;
            assert!(Replay::decode(&bad).is_err(), "byte {at} bit {bit}");
        }

        // The old method would have made it a format 3 file.
        rec.set_method(TracerMethod::Kicks);
        let old = rec.replay();
        assert_eq!((old.format_version(), old.events()), (3, run.events()));
        // A run that removes tracers, or has no moved moon, has no such steps.
        let about = TracerMethod::AboutMoons;
        assert!(before.with_method(about).is_err());
        let mut events = run.events().to_vec();
        events[2] = Event::Move(MoonMove {
            close: CloseRule::Remove,
            ..MoonMove::circular(3, m.pos, 2e-5)
        });
        let removes = Replay::new(header, events, Receipt::default()).unwrap();
        assert!(removes.with_method(about).is_err());
    }

    /// The recorder keeps the same rules, and a refusal changes nothing.
    #[test]
    fn the_recorder_makes_the_same_record() {
        let (part, events) = sample();
        let header = Header::ring(5, 16).unwrap();
        let mut rec = Recorder::new(header, Receipt::default()).unwrap();
        for e in &events {
            match *e {
                Event::Advance(n) => rec.advance(n).unwrap(),
                Event::Edit(m) => assert!(rec.set_moon_mass(m.after).unwrap()),
                Event::Move(m) => _ = rec.place_moon(m.pos, m.vel).unwrap(),
                Event::Moons(m) => rec.moon_event(m).unwrap(),
            }
        }
        let made = rec.replay();
        assert_eq!(made.events(), events);
        assert_eq!(made.format_version(), 4);
        assert_eq!(made.several().unwrap().start, part.start);
        let wrong = MoonEvent::Remove { tick: 58, id: 0 };
        assert!(rec.moon_event(wrong).is_err());
        assert!(rec.set_moon_mass(1e-6).is_err(), "which moon?");
        assert!(rec.place_moon([0.7, 0.0], [0.0, 1.2]).is_err());
        assert_eq!(rec.replay(), made);
    }

    /// A moon that is added, or that a run starts with, has to be within 1 in
    /// either format. Only a move may start farther out (ADR-053).
    /// What is left of a break may be on an orbit that no player could give a moon, comes
    /// back from the file to the bit, and is never more than there was.
    #[test]
    fn a_break_leaves_no_more_than_there_was() {
        let (part, events) = sample();
        let before = build(part.clone(), events.clone()).unwrap();
        let mut living = Living::new(before.header(), &part.start).unwrap();
        for (k, e) in (0..).zip(&events) {
            living.take(k, e).unwrap();
        }
        let (id, mass) = living.alive[0];
        let (tick, next) = (living.tick, living.next);
        // It comes as near as 0.39 on this orbit.
        let state = |id, mass| MoonState {
            id,
            mass,
            pos: [0.7, 0.1],
            vel: [0.2, 0.9],
        };
        let left = |share: f64| {
            let moon = state(id, mass * share);
            Event::Moons(MoonEvent::Left { tick, moon })
        };
        let split = |share: f64| {
            let moon = state(next, mass * share);
            Event::Moons(MoonEvent::Split { tick, moon })
        };
        let with = |more: &[Event]| build(part.clone(), [&events[..], more].concat());
        let fine = with(&[left(0.4), split(0.35), Event::Advance(3)]).unwrap();
        let again = Replay::decode(&fine.encode()).unwrap();
        assert_eq!(fine.events(), again.events());
        assert!(with(&[left(1.1)]).is_err());
        assert!(with(&[left(0.4), split(0.7)]).is_err());
        // Without a break there is nothing to make one of, nor a step later.
        assert!(with(&[split(0.1)]).is_err());
        assert!(with(&[left(0.4), Event::Advance(1), split(0.1)]).is_err());
    }

    #[test]
    fn a_new_moon_is_never_far_out() {
        for (r, fits) in [(1.0, true), (1.05, false), (1.3, false)] {
            let far = |id: u32| MoonState {
                id,
                mass: 1e-5,
                pos: [r, 0.0],
                vel: [0.0, 0.85 / f64::sqrt(r)],
            };
            let (mut part, mut events) = sample();
            events[3] = Event::Moons(MoonEvent::Add {
                tick: 7,
                moon: far(1),
            });
            assert_eq!(build(part.clone(), events).is_ok(), fits, "added at {r}");
            part.start = Start::Moons(vec![far(0), put(1, 1e-6, [0.7, 0.0])]);
            let run = build(part, vec![Event::Advance(5)]);
            assert_eq!(run.is_ok(), fits, "from the start at {r}");
        }
    }

    #[test]
    fn impossible_runs_are_refused() {
        let refuse = |change: &dyn Fn(&mut Several, &mut Vec<Event>)| {
            let (mut part, mut events) = sample();
            change(&mut part, &mut events);
            assert!(build(part, events.clone()).is_err(), "{events:?}");
        };
        // A one-moon run belongs in format 1 or 3.
        refuse(&|_, e| e.truncate(2));
        // Adding before the hand-over, and handing over twice.
        refuse(&|_, e| _ = e.remove(2));
        refuse(&|_, e| e.insert(3, e[2]));
        // A number used again, one left out, and a moon that is not there.
        refuse(&|_, e| e[4] = e[3]);
        refuse(&|_, e| _ = e.remove(3));
        refuse(&|_, e| e.push(Event::Moons(MoonEvent::Remove { tick: 58, id: 0 })));
        // An end outside the advance before it, or into a moon that is gone.
        for (tick, into) in [(7, 2), (58, 2), (31, 0), (31, 9)] {
            let how = End::Merged { into };
            refuse(&|_, e| e[6] = Event::Moons(MoonEvent::Ended { tick, id: 0, how }));
        }
        // The mass after a merger, and an edit that names no moon.
        refuse(&|_, e| _ = e.remove(6));
        refuse(&|_, e| {
            e.push(Event::Edit(MassEdit {
                tick: 58,
                before: 3e-5,
                after: 1e-5,
            }));
        });
        refuse(&|_, e| {
            let more = (4..12).map(|k| MoonEvent::Add {
                tick: 58,
                moon: put(k, 1e-7, [0.5, 0.0]),
            });
            e.extend(more.map(Event::Moons));
        });
        refuse(&|p, _| p.start = Start::Moons(vec![put(1, 1e-5, [0.7, 0.0])]));
        refuse(&|p, _| p.start = Start::Moons(Vec::new()));
        refuse(&|p, _| p.preset = "x".repeat(5000));
        refuse(&|_, e| e.push(Event::Advance(u64::MAX)));
        refuse(&|_, e| {
            e.push(Event::Advance(u64::MAX - 58));
            e.push(Event::Advance(1));
        });
    }
}
