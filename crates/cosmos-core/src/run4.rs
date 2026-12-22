//! Prototype of run-file format 4: runs with several moons (ADR-040,
//! docs/SEVERAL-MOONS.md, not adopted).
//!
//! [`crate::replay::Replay`] still refuses version 4, and no shipped code
//! writes it. A run that only ever has the ring's own moon stays in formats 1
//! and 3. [`read`] opens any version.
//!
//! ```text
//! magic            8 bytes  "COSMOSRP"
//! format version   u32      4
//! ring kind        u32      1 = the standard ring; others are refused
//! ring parameters  u32 length, bytes: empty for kind 1
//! preset           u32 length, UTF-8: a name to show, never checked
//! generator ver.   u32 ┐
//! seed             u64 │
//! tracers          u64 │ as in formats 1 to 3, for the standard ring
//! encounter factor f64 │
//! dt               f64 │
//! moon mass        f64 │
//! initial hash     u64 ┘
//! tracer method    u32      1 = wh_polar until the hand-over, then wh_moons
//! moon method      u32      1 = cosmos_reference::moons as first written
//! start            u8       0 = the ring's own moon, by the rules of formats
//!                               1 and 3 until the hand-over
//!                           1 = these moons: u32 count, then each moon
//! receipt          3 × (u32 length, UTF-8)
//! event count      u64
//! events           tag u8, then
//!                    1 advance   steps u64
//!                    2 mass      tick u64, id u32, before f64, after f64
//!                    3 move      tick u64, id u32, x, y, vx, vy f64
//!                    4 hand over tick u64, moon
//!                    5 add       tick u64, moon
//!                    6 remove    tick u64, id u32
//!                    7 ended     tick u64, id u32, how u8, into u32
//! final tick       u64
//! moons hash       u64      of the moons at the final tick
//! ```
//!
//! A moon is id u32, mass f64, x, y, vx, vy f64, relative to the planet.
//!
//! **Hand over** is the point from which the moons pull on each other. It
//! stores where the first moon was, bit for bit, because the exact orbit used
//! until then calls the platform's `sin` and `cos`.
//!
//! **Ended** is a check, not a command. Playback works out for itself that two
//! moons merged, and refuses to go on if the file says otherwise.

use crate::hash::StableHasher;
use crate::replay::{
    CloseRule, Header, Kernel, MAGIC, MAX_EVENTS, MoonMove, Reader, Receipt, Replay, ReplayError,
    is_valid_mass, validate_receipt,
};
use crate::scenario::Scenario;
use crate::state::ForceModel;

pub const FORMAT_VERSION_MOONS: u32 = 4;
/// Most moons at one time.
pub const MAX_MOONS: usize = 8;
const STANDARD_RING: u32 = 1;
const TRACER_METHOD: u32 = 1;
const MOON_METHOD: u32 = 1;
/// Smallest encoded event: an advance.
const MIN_EVENT_BYTES: u64 = 9;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Advance {
        steps: u64,
    },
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The standard ring, as formats 1 to 3 store it.
    pub header: Header,
    pub preset: String,
    pub start: Start,
    pub receipt: Receipt,
    pub events: Vec<Event>,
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

impl Run {
    /// Check everything that needs no simulation; returns the final tick.
    pub fn validate(&self) -> Result<u64, ReplayError> {
        self.header.validate()?;
        validate_receipt(&self.receipt)?;
        if self.events.len() as u64 > MAX_EVENTS {
            return Err(ReplayError::TooLarge {
                what: "event count",
                found: self.events.len() as u64,
                limit: MAX_EVENTS,
            });
        }
        // Living moons and their masses.
        let mut alive = vec![(0u32, self.header.moon_mass)];
        let mut several = false;
        if let Start::Moons(list) = &self.start {
            several = true;
            alive.clear();
            for (k, m) in list.iter().enumerate() {
                if m.id != k as u32 || k >= MAX_MOONS {
                    return Err(ReplayError::HeaderMismatch("list of moons"));
                }
                check_place(0, m.mass, m.pos, m.vel)?;
                alive.push((m.id, m.mass));
            }
        }
        let mut next = alive.len() as u32;
        let mut tick = 0u64;
        // The tick of the last end in the present advance, if one may follow.
        let mut last_end = None;
        for (i, e) in self.events.iter().enumerate() {
            let seq = i as u64;
            let bad = |why| Err(ReplayError::InvalidMove { seq, why });
            let at = |id: u32, alive: &[(u32, f64)]| {
                let found = alive.iter().position(|m| m.0 == id);
                let why = "there is no such moon";
                found.ok_or(ReplayError::InvalidMove { seq, why })
            };
            match *e {
                Event::Advance { steps: 0 } => return Err(ReplayError::ZeroAdvance { seq }),
                Event::Advance { steps } => {
                    last_end = Some(tick.saturating_add(1));
                    tick = tick
                        .checked_add(steps)
                        .ok_or(ReplayError::Overflow { seq })?;
                    continue;
                }
                Event::Ended { tick: t, id, how } => {
                    if !several || last_end.is_none_or(|l| t < l) || t > tick {
                        return bad("a moon cannot end here");
                    }
                    last_end = Some(t);
                    let (_, mass) = alive.remove(at(id, &alive)?);
                    if let End::Merged { into } = how {
                        let k = at(into, &alive)?;
                        alive[k].1 += mass;
                    }
                    continue;
                }
                Event::Mass { tick: t, .. }
                | Event::Move { tick: t, .. }
                | Event::HandOver { tick: t, .. }
                | Event::Add { tick: t, .. }
                | Event::Remove { tick: t, .. }
                    if t != tick =>
                {
                    return Err(ReplayError::EditTickMismatch {
                        seq,
                        expected: tick,
                        found: t,
                    });
                }
                Event::Mass {
                    id, before, after, ..
                } => {
                    let k = at(id, &alive)?;
                    check_mass(seq, before)?;
                    check_mass(seq, after)?;
                    if before.to_bits() != alive[k].1.to_bits() {
                        return Err(ReplayError::InconsistentBefore {
                            seq,
                            expected: alive[k].1.to_bits(),
                            found: before.to_bits(),
                        });
                    }
                    if after.to_bits() == before.to_bits() {
                        return Err(ReplayError::NoOpEdit { seq });
                    }
                    alive[k].1 = after;
                }
                Event::Move { id, pos, vel, .. } => {
                    check_place(seq, alive[at(id, &alive)?].1, pos, vel)?;
                }
                Event::HandOver { first, .. } => {
                    // A start with several moons may have none left, or none at all.
                    let own = alive.first().map(|m| (m.0, m.1.to_bits()));
                    let same = own == Some((first.id, first.mass.to_bits()));
                    let state = [first.pos, first.vel].concat();
                    if several || !same || !state.iter().all(|x| x.is_finite()) {
                        return bad("the hand-over does not fit");
                    }
                    several = true;
                }
                Event::Add { moon, .. } => {
                    if !several || moon.id != next || alive.len() >= MAX_MOONS {
                        return bad("the moon cannot be added");
                    }
                    check_place(seq, moon.mass, moon.pos, moon.vel)?;
                    next += 1;
                    alive.push((moon.id, moon.mass));
                }
                Event::Remove { id, .. } => {
                    if !several {
                        return bad("the ring's own moon cannot be removed yet");
                    }
                    alive.remove(at(id, &alive)?);
                }
            }
            last_end = None;
        }
        if !several {
            return Err(ReplayError::HeaderMismatch("format version"));
        }
        Ok(tick)
    }

    /// Regenerate the ring and check it against the header.
    pub fn scenario(&self) -> Result<Scenario, ReplayError> {
        self.header.scenario()
    }

    pub fn encode(&self) -> Result<Vec<u8>, ReplayError> {
        let final_tick = self.validate()?;
        let h = &self.header;
        let mut out = Out(MAGIC.to_vec());
        out.u32(FORMAT_VERSION_MOONS);
        out.u32(STANDARD_RING);
        out.string("");
        out.string(&self.preset);
        out.u32(h.generator_version);
        out.u64(h.seed);
        out.u64(h.tracers);
        out.f64s(&[h.encounter_hill_factor, h.dt, h.moon_mass]);
        out.u64(h.initial_hash);
        out.u32(TRACER_METHOD);
        out.u32(MOON_METHOD);
        match &self.start {
            Start::Ring => out.0.push(0),
            Start::Moons(list) => {
                out.0.push(1);
                out.u32(list.len() as u32);
                list.iter().for_each(|m| out.moon(m));
            }
        }
        let r = &self.receipt;
        for s in [&r.revision, &r.backend, &r.driver] {
            out.string(s);
        }
        out.u64(self.events.len() as u64);
        for e in &self.events {
            match e {
                Event::Advance { steps } => {
                    out.0.push(1);
                    out.u64(*steps);
                }
                Event::Mass {
                    tick,
                    id,
                    before,
                    after,
                } => {
                    out.tag(2, *tick);
                    out.u32(*id);
                    out.f64s(&[*before, *after]);
                }
                Event::Move { tick, id, pos, vel } => {
                    out.tag(3, *tick);
                    out.u32(*id);
                    out.f64s(pos);
                    out.f64s(vel);
                }
                Event::HandOver { tick, first } => {
                    out.tag(4, *tick);
                    out.moon(first);
                }
                Event::Add { tick, moon } => {
                    out.tag(5, *tick);
                    out.moon(moon);
                }
                Event::Remove { tick, id } => {
                    out.tag(6, *tick);
                    out.u32(*id);
                }
                Event::Ended { tick, id, how } => {
                    out.tag(7, *tick);
                    out.u32(*id);
                    let (code, into) = match *how {
                        End::Merged { into } => (1, into),
                        End::HitPlanet => (2, 0),
                        End::Escaped => (3, 0),
                    };
                    out.0.push(code);
                    out.u32(into);
                }
            }
        }
        out.u64(final_tick);
        out.u64(self.moons_hash);
        Ok(out.0)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ReplayError> {
        let mut r = Reader { bytes, pos: 0 };
        if r.take(MAGIC.len())? != MAGIC {
            return Err(ReplayError::BadMagic);
        }
        let version = r.u32()?;
        if version != FORMAT_VERSION_MOONS {
            return Err(ReplayError::UnsupportedVersion(version));
        }
        let kind = r.u32()?;
        if kind != STANDARD_RING || !r.string()?.is_empty() {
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
        if (r.u32()?, r.u32()?) != (TRACER_METHOD, MOON_METHOD) {
            return Err(ReplayError::HeaderMismatch("method"));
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
        for _ in 0..count {
            events.push(event(&mut r)?);
        }
        let final_tick = r.u64()?;
        let moons_hash = r.u64()?;
        if r.pos != bytes.len() {
            return Err(ReplayError::TrailingBytes {
                offset: r.pos,
                extra: bytes.len() - r.pos,
            });
        }
        let run = Self {
            header,
            preset,
            start,
            receipt,
            events,
            moons_hash,
        };
        let expected = run.validate()?;
        if expected != final_tick {
            return Err(ReplayError::FinalTickMismatch {
                expected,
                found: final_tick,
            });
        }
        Ok(run)
    }
}

struct Out(Vec<u8>);

impl Out {
    fn u32(&mut self, x: u32) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }

    fn u64(&mut self, x: u64) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }

    fn f64s(&mut self, v: &[f64]) {
        v.iter().for_each(|x| self.u64(x.to_bits()));
    }

    fn string(&mut self, s: &str) {
        self.u32(s.len() as u32);
        self.0.extend_from_slice(s.as_bytes());
    }

    fn tag(&mut self, tag: u8, tick: u64) {
        self.0.push(tag);
        self.u64(tick);
    }

    fn moon(&mut self, m: &MoonState) {
        self.u32(m.id);
        self.f64s(&[m.mass, m.pos[0], m.pos[1], m.vel[0], m.vel[1]]);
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

fn event(r: &mut Reader) -> Result<Event, ReplayError> {
    let code = r.u8()?;
    let first = r.u64()?;
    let tick = first;
    Ok(match code {
        1 => Event::Advance { steps: first },
        2 => Event::Mass {
            tick,
            id: r.u32()?,
            before: r.f64()?,
            after: r.f64()?,
        },
        3 => Event::Move {
            tick,
            id: r.u32()?,
            pos: [r.f64()?, r.f64()?],
            vel: [r.f64()?, r.f64()?],
        },
        4 => Event::HandOver {
            tick,
            first: moon(r)?,
        },
        5 => Event::Add {
            tick,
            moon: moon(r)?,
        },
        6 => Event::Remove { tick, id: r.u32()? },
        7 => {
            let id = r.u32()?;
            let how = match (r.u8()?, r.u32()?) {
                (1, into) => End::Merged { into },
                (2, 0) => End::HitPlanet,
                (3, 0) => End::Escaped,
                (code, _) => return Err(ReplayError::UnknownCode { field: "end", code }),
            };
            Event::Ended { tick, id, how }
        }
        code => {
            return Err(ReplayError::UnknownCode {
                field: "event",
                code,
            });
        }
    })
}

/// A run file of any version.
#[derive(Clone, Debug, PartialEq)]
pub enum AnyRun {
    /// Formats 1 to 3, read by the code that always read them.
    OneMoon(Replay),
    Several(Run),
}

pub fn read(bytes: &[u8]) -> Result<AnyRun, ReplayError> {
    match Replay::decode(bytes) {
        Err(ReplayError::UnsupportedVersion(FORMAT_VERSION_MOONS)) => {
            Run::decode(bytes).map(AnyRun::Several)
        }
        other => other.map(AnyRun::OneMoon),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::Recorder;

    fn put(id: u32, mass: f64, pos: [f64; 2]) -> MoonState {
        let m = MoonMove::circular(0, pos, mass);
        MoonState {
            id,
            mass,
            pos,
            vel: m.vel,
        }
    }

    /// One of every event, twice over for the moons that merge.
    fn sample() -> Run {
        let header = Header::ring(5, 16).unwrap();
        let first = put(0, 2e-5, [0.0, 0.9]);
        let how = End::Merged { into: 2 };
        let vel = put(2, 3e-5, [0.6, 0.0]).vel;
        let events = vec![
            Event::Advance { steps: 7 },
            Event::Mass {
                tick: 7,
                id: 0,
                before: header.moon_mass,
                after: 2e-5,
            },
            Event::HandOver { tick: 7, first },
            Event::Add {
                tick: 7,
                moon: put(1, 1e-6, [0.7, 0.0]),
            },
            Event::Add {
                tick: 7,
                moon: put(2, 3e-5, [0.0, 0.7]),
            },
            Event::Advance { steps: 50 },
            Event::Ended {
                tick: 31,
                id: 0,
                how,
            },
            Event::Mass {
                tick: 57,
                id: 2,
                before: 3e-5 + 2e-5,
                after: 3e-5,
            },
            Event::Move {
                tick: 57,
                id: 2,
                pos: [0.6, 0.0],
                vel,
            },
            Event::Remove { tick: 57, id: 1 },
            Event::Add {
                tick: 57,
                moon: put(3, 0.0, [0.8, 0.0]),
            },
            Event::Advance { steps: 1 },
        ];
        Run {
            header,
            preset: "Mond über Ring".into(),
            start: Start::Ring,
            receipt: Receipt::default(),
            events,
            moons_hash: 9,
        }
    }

    #[test]
    fn every_event_survives_the_round_trip() {
        let run = sample();
        let bytes = run.encode().unwrap();
        assert_eq!(Run::decode(&bytes).unwrap(), run);
        assert_eq!(read(&bytes).unwrap(), AnyRun::Several(run.clone()));
        // The shipped reader refuses it.
        let refused = Err(ReplayError::UnsupportedVersion(4));
        assert_eq!(Replay::decode(&bytes), refused);
        for n in 0..bytes.len() {
            assert!(Run::decode(&bytes[..n]).is_err(), "cut at {n}");
        }
        let start = Start::Moons(vec![put(0, 1e-5, [0.7, 0.0]), put(1, 1e-6, [0.0, 0.8])]);
        let events = vec![Event::Advance { steps: 3 }];
        let run = Run {
            start,
            events,
            ..run
        };
        assert_eq!(Run::decode(&run.encode().unwrap()).unwrap(), run);
    }

    /// Formats 1 and 3 come back as the very record the old reader gives,
    /// and write the same bytes.
    #[test]
    fn older_files_are_read_by_the_old_reader() {
        let mut rec = Recorder::new(Header::ring(5, 16).unwrap(), Receipt::default()).unwrap();
        rec.advance(10).unwrap();
        for _ in 0..2 {
            let bytes = rec.replay().encode();
            let AnyRun::OneMoon(r) = read(&bytes).unwrap() else {
                panic!("not a one-moon run")
            };
            assert_eq!(r, rec.replay());
            assert_eq!(r.encode(), bytes);
            rec.move_moon([0.7, 0.0]).unwrap();
        }
    }

    #[test]
    fn impossible_runs_are_refused() {
        let refuse = |change: &dyn Fn(&mut Run)| {
            let mut run = sample();
            change(&mut run);
            assert!(run.encode().is_err(), "{:?}", run.events);
        };
        // A one-moon run belongs in format 1 or 3.
        refuse(&|r| r.events.truncate(2));
        // Adding before the hand-over, and handing over twice.
        refuse(&|r| _ = r.events.remove(2));
        refuse(&|r| r.events.insert(3, r.events[2]));
        // A number used again, one left out, and a moon that is not there.
        refuse(&|r| r.events[4] = r.events[3]);
        refuse(&|r| _ = r.events.remove(3));
        refuse(&|r| r.events.push(Event::Remove { tick: 58, id: 0 }));
        // An end outside the advance before it, or into a moon that is gone.
        for (tick, into) in [(7, 2), (58, 2), (31, 0), (31, 9)] {
            let how = End::Merged { into };
            refuse(&|r| r.events[6] = Event::Ended { tick, id: 0, how });
        }
        // The mass after a merger.
        refuse(&|r| _ = r.events.remove(6));
        refuse(&|r| {
            let more = (4..12).map(|k| Event::Add {
                tick: 58,
                moon: put(k, 1e-7, [0.5, 0.0]),
            });
            r.events.extend(more);
        });
        refuse(&|r| r.start = Start::Moons(vec![put(1, 1e-5, [0.7, 0.0])]));
        refuse(&|r| r.start = Start::Moons(Vec::new()));
        refuse(&|r| {
            let steps = u64::MAX;
            r.events.push(Event::Advance { steps });
        });
        refuse(&|r| {
            let steps = u64::MAX - 58;
            r.events.push(Event::Advance { steps });
            r.events.push(Event::Advance { steps: 1 });
        });
    }
}
