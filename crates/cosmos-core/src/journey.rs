//! A journey: a run of the belt and what was done in Saturn's ring on the way, in one
//! file (docs/FLIGHT.md section 3, ADR-063).
//!
//! Belt and ring do not act on each other. So each keeps its own record, whole and in
//! the format it always had ([`crate::belt_run`], [`crate::replay`]), and replays by
//! itself. What is added is only when and where somebody was in the ring.
//!
//! # Byte format, version 1
//!
//! Little-endian; `f64` values are stored as their bit patterns.
//!
//! ```text
//! magic            8 bytes  "COSMOSJN"
//! format version   u32      1
//! belt             u64 length, bytes: a file of [`crate::belt_run`]
//! ahead            f64      days that the calendar is ahead of the end of the belt's
//!                           run: somebody saved from inside the ring
//! place count      u32      0 or 1
//! place            u32      where: 6 = Saturn; others are refused
//!                  u32 visit count, then each visit
//!                  u64 length, bytes: a file of [`crate::replay`], in Saturn's ring
//! checksum         u64      FNV-1a hash of every byte before it
//! ```
//!
//! A visit is from u64 and to u64, the ring's steps when they came and left; dated u8;
//! and date f64, the day they came as a Julian date, 0 if the belt has none.
//!
//! The checksum is tested before anything else is read. It guards against accidents,
//! not against forgery: every length is compared with what is left of the file before
//! anything is made of it, and both runs are checked as if each were a file of its own.

use crate::belt_run::{self, BeltError};
use crate::replay::{self, Reader, Replay, ReplayError};
use crate::run4::{Out, checksum};
use crate::scenario::RingKind;
use std::fmt;

/// Leading bytes of every saved journey.
pub const MAGIC: [u8; 8] = *b"COSMOSJN";
pub const FORMAT_VERSION: u32 = 1;
const SATURN: u32 = 6;
/// Most visits of one ring.
pub const MAX_VISITS: usize = 4096;
const VISIT_BYTES: u64 = 8 + 8 + 1 + 8;
const CHECK_BYTES: usize = 8;
/// The calendar is never farther ahead of the belt than this, in days: a thousand years.
const MOST_AHEAD: f64 = 365_250.0;
/// No visit is later. The belt's run may last 190 million years, some 7e10 days.
const LAST_DAY: f64 = 1e11;
/// Largest valid file. Readers can refuse a longer one before reading it.
pub const MAX_ENCODED_BYTES: u64 = (8 + 4 + 8 + 8 + 4)
    + belt_run::MAX_ENCODED_BYTES
    + (4 + 4 + 8)
    + MAX_VISITS as u64 * VISIT_BYTES
    + replay::MAX_ENCODED_BYTES
    + CHECK_BYTES as u64;

/// From when to when somebody was in the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    /// The ring's steps.
    pub from: u64,
    pub to: u64,
    /// The day they came, as a Julian date. `None`: the belt has no days.
    pub date: Option<f64>,
}

/// What was done in Saturn's ring.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub visits: Vec<Visit>,
    pub ring: Replay,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Journey {
    /// The belt's own file.
    pub belt: Vec<u8>,
    pub ahead: f64,
    pub saturn: Option<Place>,
}

/// Why a file was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum JourneyError {
    /// It is none: a belt or a ring may be.
    NotAJourney,
    /// Made by a version of the program that knows more.
    Newer(&'static str, u32),
    /// A field that cannot be read.
    Read(ReplayError),
    Belt(BeltError),
    Ring(ReplayError),
    Visit(&'static str),
}

impl fmt::Display for JourneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAJourney => write!(f, "not a saved journey"),
            Self::Newer(what, code) => {
                write!(f, "this version does not know its {what} ({code})")
            }
            Self::Read(e) => e.fmt(f),
            Self::Belt(e) => write!(f, "its belt: {e}"),
            Self::Ring(e) => write!(f, "its ring: {e}"),
            Self::Visit(why) => write!(f, "its visits to the ring: {why}"),
        }
    }
}

impl std::error::Error for JourneyError {}

impl From<ReplayError> for JourneyError {
    fn from(e: ReplayError) -> Self {
        Self::Read(e)
    }
}

/// Whether these are the first bytes of a journey.
pub fn is_journey(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

impl Place {
    fn check(&self) -> Result<(), JourneyError> {
        let bad = |why| Err(JourneyError::Visit(why));
        match self.ring.header().kind() {
            Ok(RingKind::Saturn) => {}
            Ok(_) => return bad("the run is not in Saturn's ring"),
            Err(e) => return Err(JourneyError::Ring(e)),
        }
        if self.visits.is_empty() || self.visits.len() > MAX_VISITS {
            return bad("there are none, or too many");
        }
        let (mut step, mut day) = (0, f64::NEG_INFINITY);
        for v in &self.visits {
            if v.from < step || v.to < v.from || v.to > self.ring.final_tick() {
                return bad("they are not in order");
            }
            step = v.to;
            let Some(date) = v.date else { continue };
            // A NaN is in no range.
            if !(-1e7..=LAST_DAY).contains(&date) || date < day {
                return bad("their days are not in order");
            }
            day = date;
        }
        Ok(())
    }
}

impl Journey {
    /// Refused is what [`Self::decode`] would refuse.
    pub fn check(&self) -> Result<(), JourneyError> {
        if !(0.0..=MOST_AHEAD).contains(&self.ahead) {
            return Err(JourneyError::Visit("the calendar is out of range"));
        }
        self.saturn.as_ref().map_or(Ok(()), Place::check)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Out(MAGIC.to_vec());
        out.u32(FORMAT_VERSION);
        out.u64(self.belt.len() as u64);
        out.0.extend_from_slice(&self.belt);
        out.f64s(&[self.ahead]);
        out.u32(self.saturn.is_some() as u32);
        if let Some(p) = &self.saturn {
            out.u32(SATURN);
            out.u32(p.visits.len() as u32);
            for v in &p.visits {
                out.u64(v.from);
                out.u64(v.to);
                out.0.push(v.date.is_some() as u8);
                out.f64s(&[v.date.unwrap_or(0.0)]);
            }
            let ring = p.ring.encode();
            out.u64(ring.len() as u64);
            out.0.extend_from_slice(&ring);
        }
        out.u64(checksum(&out.0));
        out.0
    }

    /// The belt's part is only cut out: [`crate::belt_run::Record::decode`] reads it.
    pub fn decode(bytes: &[u8]) -> Result<Self, JourneyError> {
        if !is_journey(bytes) {
            return Err(JourneyError::NotAJourney);
        }
        let mut r = Reader {
            bytes,
            pos: MAGIC.len(),
        };
        let version = r.u32()?;
        if version != FORMAT_VERSION {
            return Err(JourneyError::Newer("format", version));
        }
        let Some((body, sum)) = bytes.split_last_chunk::<CHECK_BYTES>() else {
            return Err(ReplayError::Damaged.into());
        };
        if body.len() < r.pos || u64::from_le_bytes(*sum) != checksum(body) {
            return Err(ReplayError::Damaged.into());
        }
        r.bytes = body;
        let belt = part(&mut r, belt_run::MAX_ENCODED_BYTES, "belt's length")?.to_vec();
        belt_run::Record::decode(&belt).map_err(JourneyError::Belt)?;
        let ahead = r.f64()?;
        let saturn = match r.u32()? {
            0 => None,
            1 => Some(place(&mut r)?),
            n => return Err(JourneyError::Newer("number of places", n)),
        };
        if r.pos != body.len() {
            return Err(ReplayError::TrailingBytes {
                offset: r.pos,
                extra: body.len() - r.pos,
            }
            .into());
        }
        let new = Self {
            belt,
            ahead,
            saturn,
        };
        new.check()?;
        Ok(new)
    }
}

/// A length and so many bytes, of which there may be `most`.
fn part<'a>(r: &mut Reader<'a>, most: u64, what: &'static str) -> Result<&'a [u8], JourneyError> {
    let found = r.u64()?;
    if found > most {
        let limit = most;
        return Err(ReplayError::TooLarge { what, found, limit }.into());
    }
    Ok(r.take(found as usize)?)
}

fn place(r: &mut Reader) -> Result<Place, JourneyError> {
    let body = r.u32()?;
    if body != SATURN {
        return Err(JourneyError::Newer("place", body));
    }
    let count = r.u32()? as usize;
    let left = (r.bytes.len() - r.pos) as u64;
    if count > MAX_VISITS || count as u64 * VISIT_BYTES > left {
        return Err(ReplayError::TooLarge {
            what: "number of visits",
            found: count as u64,
            limit: (left / VISIT_BYTES).min(MAX_VISITS as u64),
        }
        .into());
    }
    let mut visits = Vec::with_capacity(count);
    for _ in 0..count {
        let (from, to, dated, date) = (r.u64()?, r.u64()?, r.u8()?, r.f64()?);
        let date = match dated {
            0 if date.to_bits() == 0 => None,
            1 => Some(date),
            _ => return Err(JourneyError::Visit("a day cannot be read")),
        };
        visits.push(Visit { from, to, date });
    }
    let ring = part(r, replay::MAX_ENCODED_BYTES, "ring's length")?;
    let ring = Replay::decode(ring).map_err(JourneyError::Ring)?;
    Ok(Place { visits, ring })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vec3;
    use crate::belt_run::{Body, Last, Look, Record, Start};
    use crate::replay::{Header, Receipt, Recorder};

    fn belt() -> Vec<u8> {
        let start = Start {
            whole: false,
            seed: 0,
            asteroids: 1000,
            jupiter: 0.0,
            catalogue: None,
            date: Some(2_461_396.5),
            bodies: vec![Body {
                id: 0,
                look: Look::NONE,
                gm: 9.5e-4,
                radius: 0.0,
                r: Vec3::new(1.0, 0.0, 0.0),
                v: Vec3::new(0.0, 1.0, 0.0),
            }],
            hash: 7,
        };
        let mut record = Record::new(start, Receipt::default()).unwrap();
        record.reach(640);
        record.encode(Last { bodies: 1, belt: 2 })
    }

    fn ring(kind: RingKind) -> Replay {
        let (header, _) = Header::scenario_of(kind, 3, 16).unwrap();
        let mut rec =
            Recorder::with_moons(header, Receipt::default(), "Saturn's ring", vec![]).unwrap();
        for _ in 0..5 {
            rec.advance(20).unwrap();
        }
        rec.replay()
    }

    fn journey() -> Journey {
        let visit = |from, to, date| Visit {
            from,
            to,
            date: Some(date),
        };
        Journey {
            belt: belt(),
            ahead: 12.5,
            saturn: Some(Place {
                visits: vec![visit(0, 40, 2_461_400.0), visit(40, 100, 2_461_990.25)],
                ring: ring(RingKind::Saturn),
            }),
        }
    }

    /// A belt may run for 190 million years, and Saturn can be visited all the while.
    #[test]
    fn a_visit_after_a_million_years_is_saved() {
        let mut j = journey();
        j.saturn.as_mut().unwrap().visits[1].date = Some(365.25e6);
        assert_eq!(Journey::decode(&j.encode()).unwrap(), j);
    }

    #[test]
    fn a_journey_comes_back_as_it_was_saved() {
        let whole = journey();
        let alone = Journey {
            saturn: None,
            ahead: 0.0,
            ..whole.clone()
        };
        for j in [whole, alone] {
            let bytes = j.encode();
            assert!(bytes.len() as u64 <= MAX_ENCODED_BYTES && is_journey(&bytes));
            assert_eq!(Journey::decode(&bytes), Ok(j));
        }
    }

    /// No other reader takes it for one of its own, and it takes none of theirs.
    #[test]
    fn it_is_no_belt_and_no_ring() {
        let bytes = journey().encode();
        assert!(Record::decode(&bytes).is_err() && Replay::decode(&bytes).is_err());
        for other in [
            belt(),
            ring(RingKind::Saturn).encode(),
            vec![],
            b"COSM".to_vec(),
        ] {
            assert_eq!(Journey::decode(&other), Err(JourneyError::NotAJourney));
        }
    }

    /// Cut short anywhere or with any byte changed, it is refused.
    #[test]
    fn a_damaged_journey_is_refused() {
        let bytes = journey().encode();
        for end in 0..bytes.len() {
            assert!(Journey::decode(&bytes[..end]).is_err(), "{end}");
        }
        for k in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[k] ^= 0x10;
            assert!(Journey::decode(&bad).is_err(), "{k}");
        }
        let mut long = bytes;
        long.push(0);
        assert!(Journey::decode(&long).is_err());
    }

    /// Somebody who means harm gets the checksum right. Then lengths and numbers that
    /// promise more than the file has are refused before room is made for them, and
    /// none of its bytes makes the reader fail in another way than by refusing.
    #[test]
    fn a_forged_journey_is_refused_before_it_takes_any_room() {
        let bytes = journey().encode();
        let forge = |at: usize, new: &[u8]| {
            let mut bad = bytes.clone();
            bad[at..at + new.len()].copy_from_slice(new);
            let end = bad.len() - 8;
            let sum = checksum(&bad[..end]).to_le_bytes();
            bad[end..].copy_from_slice(&sum);
            Journey::decode(&bad)
        };
        let belt = belt().len();
        let (ahead, count) = (20 + belt, 20 + belt + 8);
        let (visits, first) = (count + 8, count + 12);
        let its_ring = first + 2 * VISIT_BYTES as usize;
        for huge in [u64::MAX, 1 << 40, bytes.len() as u64] {
            for at in [12, its_ring] {
                assert!(forge(at, &huge.to_le_bytes()).is_err(), "{huge} at {at}");
            }
        }
        for huge in [u32::MAX, MAX_VISITS as u32 + 1, 3, 0] {
            assert!(forge(visits, &huge.to_le_bytes()).is_err(), "{huge} visits");
        }
        for n in [2, u32::MAX] {
            assert!(forge(count, &n.to_le_bytes()).is_err(), "{n} places");
        }
        for bad in [f64::NAN, -1.0, f64::INFINITY] {
            assert!(forge(ahead, &bad.to_bits().to_le_bytes()).is_err(), "{bad}");
        }
        // Another body, steps that the ring does not have, and days that go back.
        assert!(forge(count + 4, &5u32.to_le_bytes()).is_err());
        assert!(forge(first, &41u64.to_le_bytes()).is_err());
        assert!(forge(first + 8, &101u64.to_le_bytes()).is_err());
        assert!(forge(first + 17, &1e9f64.to_bits().to_le_bytes()).is_err());
        // Any byte at all: refused or read, and nothing else.
        for at in 8..bytes.len() - 8 {
            for new in [0, 0x7F, 0xFF] {
                let _ = forge(at, &[new]);
            }
        }
        // The other ring is no Saturn's.
        let other = Journey {
            saturn: Some(Place {
                visits: vec![Visit {
                    from: 0,
                    to: 1,
                    date: None,
                }],
                ring: ring(RingKind::Standard),
            }),
            ..journey()
        };
        assert!(other.check().is_err());
        assert!(Journey::decode(&other.encode()).is_err());
    }
}
