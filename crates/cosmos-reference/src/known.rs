//! Every known asteroid, from the Minor Planet Center's orbits (ADR-057): our own
//! small file of them, and the start of a run that is made from it.
//!
//! The file holds all orbits as they are on one day, its own. A run that starts
//! on another day brings them there with the planets' pull ([`crate::carry`]), so
//! the same file and day always make the same asteroids, to the bit.
//!
//! # Byte format, version 1
//!
//! Little-endian; `f64` values are stored as their bit patterns.
//!
//! ```text
//! magic            8 bytes  "COSMOSAS"
//! format version   u32      1
//! day              f64      of all places, as a Julian date (TDB)
//! source           u32 length, UTF-8: whose orbits, and of which day
//! source's orbits  u64      how many there were to choose from
//! packed           u32      asteroids in the two streams
//! others           u32 count, then each: class u8, x, y, z, vx, vy, vz f64
//! named            u32 count, then each: number u32, x, y, z, vx, vy, vz f64
//! streams          2 × u32 length, then both
//! checksum         u64      FNV-1a hash of every byte before it
//! ```
//!
//! **Packed** asteroids are orbits as the kernel stores them, with fewer digits:
//! 1/size in 2⁻²⁰, the oval and the tilt in 2⁻¹⁶, the place on it in 2⁻¹⁸ turns.
//! They are sorted by the first, of which only the steps from one to the next are
//! kept; [`cosmos_core::packed`] writes them. **Others** do not fit that form: too
//! oval, too far out, or going round the other way. **Named** ones are followed
//! apart ([`crate::named`]).
//!
//! The checksum is tested before anything else is read. It guards against
//! accidents, not against forgery, so everything after it is checked too.

use crate::belt::{AU, Asteroid, KNOWN, Moment, Orbit, ellipse};
use crate::belt_run::heavies;
use crate::carry::{Carrier, along};
use crate::named;
use crate::planets::{pulling, start_on, unit_days, whole_on};
use cosmos_core::belt_run::Start;
use cosmos_core::hash::StableHasher;
use cosmos_core::packed::{Pack, Tree, Unpack};
use cosmos_core::{Vec3, detmath};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

/// The file's name. It lies beside the program.
pub const FILE: &str = "known-asteroids.bin";
/// An environment variable that names another file.
const ELSEWHERE: &str = "COSMOS_ASTEROID_FILE";

pub const MAGIC: [u8; 8] = *b"COSMOSAS";
pub const FORMAT_VERSION: u32 = 1;
/// The largest file that is read, and the most asteroids in one.
pub const MAX_BYTES: u64 = 64 << 20;
pub const MAX_ASTEROIDS: usize = 4_000_000;
const MAX_SOURCE: usize = 300;
const MAX_OTHERS: usize = 10_000;

const AL: f64 = (1u32 << 20) as f64;
const SHAPE_BITS: u32 = 16;
const SHAPE: f64 = (1u32 << SHAPE_BITS) as f64;
const PLACE_BITS: u32 = 18;
const PLACE: f64 = (1u32 << PLACE_BITS) as f64;
/// Digits of the oval and of the tilt that are guessed; the rest are plain.
const GUESSED: [u32; 2] = [8, 9];
const PLAIN: u32 = 9;
/// Parts of the belt that are guessed apart, from far out to near.
const ZONES: usize = 64;

/// Days in a step on the way to another day. See the note: half as many change
/// nothing one could see.
const STEP_DAYS: f64 = 16.0;
/// Years from the file's own day within which a run may start.
pub const YEARS: f64 = 20.0;

/// An asteroid of the file: 1/size, the oval, the tilt, and where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Small {
    al: u32,
    shape: [i32; 4],
    place: u32,
    class: u8,
}

/// Its size in 63 classes, half a magnitude each, from the largest. 0: not
/// known.
pub fn class_of(h: Option<f64>) -> u8 {
    h.map_or(0, |h| {
        (2.0 * h + 5.0).round_ties_even().clamp(1.0, 63.0) as u8
    })
}

/// The absolute magnitude in the middle of a class.
pub fn magnitude(class: u8) -> Option<f64> {
    (class > 0).then(|| (class as f64 - 5.0) / 2.0)
}

impl Small {
    /// `None`: it does not fit.
    pub fn new(r: Vec3, v: Vec3, class: u8) -> Option<Self> {
        let of = |v: Vec3| [v.x, v.y, v.z];
        let (o, l) = Orbit::<f64>::new(of(r), of(v))?;
        let turns = l / TAU;
        let new = Self {
            al: (o.al * AL).round_ties_even() as u32,
            shape: [o.h, o.k, o.p, o.q].map(|x| (x * SHAPE).round_ties_even() as i32),
            place: ((turns - turns.floor()) * PLACE).round_ties_even() as u32
                & ((1 << PLACE_BITS) - 1),
            class,
        };
        new.fits().then_some(new)
    }

    /// Within what the kernel's form can hold, with a little to spare.
    fn fits(&self) -> bool {
        let [h, k, p, q] = self.shape.map(|x| x as f64 / SHAPE);
        let al = self.al as f64 / AL;
        (1.0 / 63.0..7.9).contains(&al) && h * h + k * k < 0.9 && p * p + q * q < 2.9
    }

    /// Size in au, how oval, tilt and mean longitude in degrees.
    pub fn numbers(&self) -> [f64; 4] {
        let [h, k, p, q] = self.shape.map(|x| x as f64 / SHAPE);
        let tilt = 2.0 * p.hypot(q).atan().to_degrees();
        let place = self.place as f64 / PLACE * 360.0;
        [AU * AL / self.al as f64, h.hypot(k), tilt, place]
    }

    /// Place and speed from the Sun.
    pub fn state(&self) -> (Vec3, Vec3) {
        let [h, k, p, q] = self.shape.map(|x| x as f64 / SHAPE);
        let tilt = 2.0 * detmath::atan2((p * p + q * q).sqrt(), 1.0);
        let angles = [
            tilt,
            detmath::atan2(p, q),
            detmath::atan2(h, k),
            self.place as f64 / PLACE * TAU,
        ];
        ellipse(1.0, AL / self.al as f64, (h * h + k * k).sqrt(), angles)
    }
}

/// What the guesses are made with, the same for writing and reading.
struct Guess {
    /// How many digits the next step in 1/size has, by how many the last had.
    long: Tree,
    class: Tree,
    shape: [Tree; 4],
}

impl Guess {
    fn new() -> Self {
        let shape = |k: usize| Tree::new(GUESSED[k / 2], ZONES);
        Self {
            long: Tree::new(5, 32),
            class: Tree::new(6, ZONES),
            shape: [shape(0), shape(1), shape(2), shape(3)],
        }
    }
}

/// Half of the range of the `k`th number of a shape.
fn half(k: usize) -> i32 {
    1 << (GUESSED[k / 2] + PLAIN - 1)
}

fn pack(all: &[Small]) -> [Vec<u8>; 2] {
    let (mut to, mut g) = (Pack::default(), Guess::new());
    let (mut last, mut was) = (0, 0);
    for (i, a) in all.iter().enumerate() {
        let zone = i * ZONES / all.len();
        let step = a.al - last;
        let long = 32 - step.leading_zeros();
        to.number(&mut g.long, was, long);
        to.plain(step, long.saturating_sub(1));
        (last, was) = (a.al, long as usize);
        to.number(&mut g.class, zone, a.class as u32);
        for (k, x) in a.shape.iter().enumerate() {
            let x = (x + half(k)) as u32;
            to.number(&mut g.shape[k], zone, x >> PLAIN);
            to.plain(x, PLAIN);
        }
        to.plain(a.place, PLACE_BITS);
    }
    to.finish()
}

const DAMAGED: &str = "the asteroid file is damaged";

fn unpack(streams: [&[u8]; 2], n: usize) -> Result<Vec<Small>, String> {
    let (mut from, mut g) = (Unpack::new(streams), Guess::new());
    let (mut last, mut was) = (0u32, 0);
    let mut all = Vec::with_capacity(n);
    for i in 0..n {
        let zone = i * ZONES / n;
        let long = from.number(&mut g.long, was);
        let step = match long {
            0 => 0,
            // More would be past the largest there is.
            1..=24 => 1 << (long - 1) | from.plain(long - 1),
            _ => return Err(DAMAGED.into()),
        };
        (last, was) = (last + step, long as usize);
        let class = from.number(&mut g.class, zone) as u8;
        let shape = std::array::from_fn(|k| {
            let high = from.number(&mut g.shape[k], zone);
            (high << PLAIN | from.plain(PLAIN)) as i32 - half(k)
        });
        let place = from.plain(PLACE_BITS);
        let new = Small {
            al: last,
            shape,
            place,
            class,
        };
        if !new.fits() {
            return Err(DAMAGED.into());
        }
        all.push(new);
    }
    if !from.ended_well() {
        return Err(DAMAGED.into());
    }
    Ok(all)
}

/// In a run only the Sun and the giants pull. What the four inner planets do is
/// nearly what their mass would in the Sun's place, if everything is measured
/// from the middle of the five: the Sun goes about that at 0.1 m/s, and an
/// asteroid's speed from the Sun is wrong by as much. Left in, that is a wrong
/// size of its orbit, and it is several times farther off after five years. So
/// take it out, and make the orbit smaller by what the heavier Sun would do to
/// the length of its year.
pub struct Middle {
    r: Vec3,
    v: Vec3,
    size: f64,
}

impl Middle {
    pub fn on(day: f64) -> Self {
        let (mut r, mut v, mut mass) = (Vec3::ZERO, Vec3::ZERO, 1.0);
        for (at, speed, gm) in &pulling(day)[..4] {
            r += *at * *gm;
            v += *speed * *gm;
            mass += gm;
        }
        let size = 1.0 / detmath::cbrt(mass);
        Self { r, v, size }
    }

    pub fn from(&self, (r, v): (Vec3, Vec3)) -> (Vec3, Vec3) {
        ((r - self.r) * self.size, (v - self.v) * self.size)
    }
}

/// The catalogue as a run uses it.
#[derive(Clone, Debug)]
pub struct Known {
    /// The day of all its places, as a Julian date.
    pub day: f64,
    /// Whose orbits, and of which day.
    pub source: String,
    /// How many orbits there were to choose from.
    pub of: u64,
    /// Of the whole file. A run names the catalogue by it.
    pub sum: u64,
    packed: usize,
    others: Vec<(u8, Vec3, Vec3)>,
    named: Vec<(u32, Vec3, Vec3)>,
    streams: [Vec<u8>; 2],
}

/// What a run starts with: the asteroids for the card in their order, and those
/// that are followed apart.
pub type Begun = (Vec<Asteroid>, Vec<(u32, Vec3, Vec3)>);

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(n).ok_or(DAMAGED)?;
        self.0 = b;
        Ok(a)
    }
    fn some<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().expect("as many"))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.some()?))
    }
    /// A count of things that are not there in greater number.
    fn count(&mut self, most: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        (n <= most).then_some(n).ok_or(DAMAGED.into())
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.some()?))
    }
    /// A place and a speed, neither in the Sun nor out of all bounds.
    fn state(&mut self) -> Result<(Vec3, Vec3), String> {
        let r = Vec3::new(self.f64()?, self.f64()?, self.f64()?);
        let v = Vec3::new(self.f64()?, self.f64()?, self.f64()?);
        let good = (1e-3..1e4).contains(&r.norm()) && (0.0..100.0).contains(&v.norm());
        good.then_some((r, v)).ok_or(DAMAGED.into())
    }
}

/// The file that belongs to this program: beside it, or where it was made while
/// the program is worked on, which is in `target` some way above.
pub fn file() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(ELSEWHERE) {
        return Some(path.into());
    }
    let program = std::env::current_exe().ok()?;
    let beside = program.with_file_name(FILE);
    let made = |d: &Path| d.join("target").join("data").join("mpc").join(FILE);
    let above = program.ancestors().skip(1).take(16).map(made);
    std::iter::once(beside).chain(above).find(|p| p.is_file())
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(bytes);
    h.finish()
}

impl Known {
    /// Of asteroids as they are on the day `day`, each with its number if it has
    /// one, its class, and place and speed from the Sun.
    pub fn new(
        day: f64,
        source: &str,
        of: u64,
        all: &[(Option<u32>, u8, Vec3, Vec3)],
    ) -> Result<Self, String> {
        let (mut small, mut others, mut named) = (vec![], vec![], vec![]);
        for &(number, class, r, v) in all {
            if let Some(n) = number.filter(|&n| named::find(n).is_some()) {
                named.push((n, r, v));
            } else if let Some(s) = Small::new(r, v, class) {
                small.push(s);
            } else {
                others.push((class, r, v));
            }
        }
        small.sort_unstable();
        named.sort_by_key(|n| n.0);
        let made = Self {
            day,
            source: source.into(),
            of,
            sum: 0,
            packed: small.len(),
            others,
            named,
            streams: pack(&small),
        };
        // As it will be read, and with the sum.
        Self::read(&made.write())
    }

    /// The file.
    pub fn write(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let int = |out: &mut Vec<u8>, n: usize| out.extend((n as u32).to_le_bytes());
        out.extend(FORMAT_VERSION.to_le_bytes());
        out.extend(self.day.to_le_bytes());
        int(&mut out, self.source.len());
        out.extend(self.source.as_bytes());
        out.extend(self.of.to_le_bytes());
        int(&mut out, self.packed);
        let state = |out: &mut Vec<u8>, r: &Vec3, v: &Vec3| {
            let all = [r.x, r.y, r.z, v.x, v.y, v.z];
            all.iter().for_each(|x| out.extend(x.to_le_bytes()));
        };
        int(&mut out, self.others.len());
        for (class, r, v) in &self.others {
            out.push(*class);
            state(&mut out, r, v);
        }
        int(&mut out, self.named.len());
        for (n, r, v) in &self.named {
            int(&mut out, *n as usize);
            state(&mut out, r, v);
        }
        self.streams.iter().for_each(|s| int(&mut out, s.len()));
        self.streams.iter().for_each(|s| out.extend(s));
        out.extend(checksum(&out).to_le_bytes());
        out
    }

    /// Read the file at `path`. An error says what is wrong with it.
    pub fn open(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let failed = |e: std::io::Error| format!("cannot read {shown}: {e}");
        if std::fs::metadata(path).map_err(failed)?.len() > MAX_BYTES {
            return Err(format!("{shown} is too large"));
        }
        let bytes = std::fs::read(path).map_err(failed)?;
        Self::read(&bytes).map_err(|e| format!("{shown}: {e}"))
    }

    /// Read a file, all but the streams, which take a moment: [`Self::orbits`].
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(&MAGIC) {
            return Err("this is not an asteroid file".into());
        }
        if bytes.len() as u64 > MAX_BYTES {
            return Err("the asteroid file is too large".into());
        }
        let (body, sum) = bytes.split_last_chunk::<8>().ok_or(DAMAGED)?;
        let sum = u64::from_le_bytes(*sum);
        let mut b = Bytes(bytes);
        b.take(MAGIC.len())?;
        let version = b.u32()?;
        if version != FORMAT_VERSION {
            return Err(format!(
                "the asteroid file has the unknown version {version}"
            ));
        }
        if checksum(body) != sum {
            return Err(DAMAGED.into());
        }
        let mut b = Bytes(body.get(MAGIC.len() + 4..).ok_or(DAMAGED)?);
        let day = b.f64()?;
        // The years 1900 to 2200.
        if !(2_415_020.0..2_524_594.0).contains(&day) {
            return Err(DAMAGED.into());
        }
        let long = b.count(MAX_SOURCE)?;
        let source = String::from_utf8(b.take(long)?.to_vec()).map_err(|_| DAMAGED)?;
        if source.chars().any(char::is_control) {
            return Err(DAMAGED.into());
        }
        let of = u64::from_le_bytes(b.some()?);
        let packed = b.count(MAX_ASTEROIDS)?;
        let others = (0..b.count(MAX_OTHERS)?)
            .map(|_| {
                let [class] = b.some()?;
                let (r, v) = b.state()?;
                (class < 64).then_some((class, r, v)).ok_or(DAMAGED.into())
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut last = 0;
        let named = (0..b.count(named::FACTS.len())?)
            .map(|_| {
                let n = b.u32()?;
                let (r, v) = b.state()?;
                let good = n > last && named::find(n).is_some();
                last = n;
                good.then_some((n, r, v)).ok_or(DAMAGED.into())
            })
            .collect::<Result<Vec<_>, String>>()?;
        let long = [b.count(MAX_BYTES as usize)?, b.count(MAX_BYTES as usize)?];
        let streams = [b.take(long[0])?.to_vec(), b.take(long[1])?.to_vec()];
        // Every asteroid has plain digits, so there are no more than those say.
        let plain = packed * (4 * PLAIN + PLACE_BITS) as usize;
        if !b.0.is_empty() || packed + others.len() == 0 || 8 * streams[1].len() < plain {
            return Err(DAMAGED.into());
        }
        Ok(Self {
            day,
            source,
            of,
            sum,
            packed,
            others,
            named,
            streams,
        })
    }

    /// How many go onto the graphics card.
    pub fn on_card(&self) -> usize {
        self.packed + self.others.len()
    }

    /// How many there are, with those that have a name.
    pub fn count(&self) -> usize {
        self.on_card() + self.named.len()
    }

    /// The packed ones, sorted from far out to near.
    pub fn orbits(&self) -> Result<Vec<Small>, String> {
        unpack([&self.streams[0], &self.streams[1]], self.packed)
    }

    /// The day a run starts on that is to start on `day`: that, unless this file
    /// is too old for it or the computer's clock is wrong.
    pub fn day_near(&self, day: f64) -> f64 {
        let far = (day - self.day).abs() / 365.25;
        if far <= YEARS { day } else { self.day }
    }

    /// The start of a run on the day `day`. Its hash is still to be found.
    pub fn start(&self, day: f64) -> Start {
        Start {
            jupiter: 0.0,
            catalogue: Some(self.sum),
            ..whole_on(0, self.on_card() as u64, self.day_near(day))
        }
    }

    /// The same as it was before all planets were bodies: a run of version 1.
    pub fn start_of_giants(&self, day: f64) -> Start {
        Start {
            jupiter: 0.0,
            catalogue: Some(self.sum),
            ..start_on(0, self.on_card() as u64, self.day_near(day))
        }
    }

    /// Whether `start` was made from this file.
    pub fn check(&self, start: &Start) -> Result<(), String> {
        let day = start.date.unwrap_or(f64::NAN);
        if start.catalogue != Some(self.sum) || start.asteroids != self.on_card() as u64 {
            return Err(
                "this run was made with another list of asteroids, from another \
                        version of the program"
                    .into(),
            );
        }
        if self.day_near(day) != day {
            return Err("the run begins too long before or after its asteroids were seen".into());
        }
        Ok(())
    }

    /// The asteroids of `start`, by `hands` threads. `stop` is asked now and then.
    pub fn begin(
        &self,
        start: &Start,
        hands: usize,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<Begun, String> {
        self.check(start)?;
        let day = start.date.expect("checked");
        let to = Carrier::new(self.day, day, STEP_DAYS);
        // One that falls into the Sun on the way goes on without the planets.
        let time = (day - self.day) / unit_days();
        let middle = Middle::on(day);
        let there = |r: Vec3, v: Vec3| {
            let there = to.carry(r, v).or_else(|| along(r, v, time));
            middle.from(there.unwrap_or((r, v)))
        };
        let h = heavies(start);
        let now = Moment::<f64>::new(h.dt(), &h.moons.list);
        let one = |(r, v): (Vec3, Vec3), class: u8| {
            let (r, v) = there(r, v);
            Asteroid::new(r, v, &now).of_kind(KNOWN).of_class(class)
        };
        let small = self.orbits()?;
        const PIECE: usize = 1 << 14;
        let mut all = Vec::with_capacity(self.on_card());
        let part = small.len().div_ceil(hands.max(1)).max(1);
        let some = |part: &[Small]| -> Vec<Asteroid> {
            let mut out = Vec::with_capacity(part.len());
            for piece in part.chunks(PIECE) {
                if stop() {
                    break;
                }
                out.extend(piece.iter().map(|a| one(a.state(), a.class)));
            }
            out
        };
        let some = &some;
        std::thread::scope(|s| {
            let begin = |p| s.spawn(move || some(p));
            let threads: Vec<_> = small.chunks(part).map(begin).collect();
            for t in threads {
                all.extend(t.join().expect("a thread that makes asteroids"));
            }
        });
        if stop() {
            return Err("stopped".into());
        }
        all.extend(self.others.iter().map(|&(class, r, v)| one((r, v), class)));
        let named = self.named.iter().map(|&(n, r, v)| {
            let (r, v) = there(r, v);
            (n, r, v)
        });
        Ok((all, named.collect()))
    }
}

#[cfg(test)]
mod tests;
