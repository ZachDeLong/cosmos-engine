//! Two moons of the ring that touch, as pieces (research/notes/ring-moons-break.md).
//!
//! The ring's moons are drawn and touch at about four times the radius that their mass has as
//! ice. The crash is that of the true moons: their mass, their size, their speed in km/s, ice
//! as in [`crate::stuff`]. It is shown `long` times as large and as slow, so speeds are the
//! same in both, and so is the speed over that of escape. The planet pulls at them as it does
//! at the true ones.

use crate::crash::{Heap, Worlds};
use crate::stuff::{Stuff, strength};
use crate::world::{KMS, Piece, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Grip, Law, Near, Solid, TICKS};
use cosmos_gas::pace::Pace;
use glam::{DVec3, UVec4, Vec3, Vec4};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// The ring's planet is like Saturn: its mean radius is 0.30 of the ring's unit of length.
pub const RING_KM: f64 = 58_232.0 / 0.30;
/// Its GM, in km^3/s^2, and mass in Earths.
const SATURN_GM: f64 = 3.793_1e7;
const SATURN: f64 = 95.16;
/// How much of such a moon is ice; the rest is rock in its middle. Tethys has 0.93.
const ICE: f64 = 0.9;
const KELVIN: f64 = 100.0;
/// Units of time that the two rest, and from when on they are as cold as they should be.
const RESTS: f64 = 3.0;
const COOLED: f64 = 0.6;
/// As [`crate::live::THETA`].
const THETA: f64 = 0.7;

/// km/s for a unit of the ring's speed.
pub fn ring_kms() -> f64 {
    (SATURN_GM / RING_KM).sqrt()
}

/// What such a moon is made of.
pub fn recipe(gm: f64) -> Recipe {
    Recipe {
        cool: Some(KELVIN),
        ..Recipe::new(gm * SATURN, 0.0, ICE)
    }
}

/// Two that will touch, in the ring's units, as they are when the pieces begin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    pub gm: [f64; 2],
    /// The radii they are drawn with.
    pub wide: [f64; 2],
    /// Seen from the planet.
    pub r: [DVec3; 2],
    pub v: [DVec3; 2],
}

impl Meeting {
    pub fn all(&self) -> f64 {
        self.gm[0] + self.gm[1]
    }

    fn mean(&self, of: [DVec3; 2]) -> DVec3 {
        (of[0] * self.gm[0] + of[1] * self.gm[1]) / self.all()
    }

    /// The middle of the two and how fast it goes.
    pub fn middle(&self) -> (DVec3, DVec3) {
        (self.mean(self.r), self.mean(self.v))
    }

    /// How fast they meet, over the speed of escape of two balls of ice as heavy that touch.
    pub fn hard(&self) -> f64 {
        // As dense as ice with a little rock under its own weight.
        const DENSE: f64 = 1010.0;
        let kg = self.gm.map(|m| m * SATURN * 5.972e24);
        let km = kg.map(|m| (m / (4.0 / 3.0 * std::f64::consts::PI * DENSE)).cbrt() * 1e-3);
        let escape = (2.0 * SATURN_GM * self.all() / (km[0] + km[1])).sqrt();
        (self.v[1] - self.v[0]).length() * ring_kms() / escape
    }

    /// From one of them to where the other touches it, if nothing pulls at them.
    pub fn towards(&self, k: usize) -> DVec3 {
        let (x, v) = (self.r[1 - k] - self.r[k], self.v[1 - k] - self.v[k]);
        (x + v * self.before()).normalize()
    }

    /// How long until they touch if nothing pulls at them: they are close.
    pub fn before(&self) -> f64 {
        let (x, v) = (self.r[1] - self.r[0], self.v[1] - self.v[0]);
        let touch = self.wide[0] + self.wide[1];
        let (a, b, c) = (
            v.length_squared(),
            x.dot(v),
            x.length_squared() - touch * touch,
        );
        let root = b * b - a * c;
        if root < 0.0 || a == 0.0 {
            return 0.0;
        }
        ((-b - root.sqrt()) / a).max(0.0)
    }
}

/// The units of the pieces in those of the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Units {
    pub long: f64,
    pub fast: f64,
    pub time: f64,
}

impl Units {
    pub fn new(long: f64) -> Self {
        let fast = KMS / ring_kms();
        Self {
            long,
            fast,
            time: long / fast,
        }
    }

    /// How many times larger than true the crash is shown. What pulls at a distance that is
    /// seen as so much larger pulls as if it were as much heavier.
    pub fn larger(&self) -> f64 {
        self.fast * self.fast * self.long * SATURN
    }
}

/// The pieces at one moment.
#[derive(Clone, Debug, Default)]
pub struct Still {
    /// Ring time since the pieces began.
    pub time: f64,
    /// Around the middle of the two, in the ring's units.
    pub x: Vec<Vec3>,
    pub v: Vec<Vec3>,
    /// Heat over what it had at the start, in MJ/kg.
    pub heat: Vec<f32>,
}

/// A copy on its way from the card.
struct Copy {
    to: wgpu::Buffer,
    /// 0: none. 1: on its way. 2: there.
    how: Arc<AtomicU8>,
}

pub struct Torn {
    pub meeting: Meeting,
    pub units: Units,
    /// The pieces as they began, and how many came with the first moon in each material.
    pub first: Heap,
    pub gas: Gas,
    pub pace: Pace,
    /// How far they are, in ring time since they began.
    pub done: f64,
    begun: Vec<f32>,
    copies: Vec<Copy>,
    /// The moment for which the next copy is wanted.
    pub next: f64,
}

/// Moons that have come to rest, so that two alike need not do it again.
static RESTED: Mutex<Vec<([Recipe; 2], usize, Worlds)>> = Mutex::new(vec![]);

const LOOSE: Solid = Solid {
    grips: [Grip::NONE; 3],
    pull: Vec3::ZERO,
    fixed: 0,
    from: [0; 3],
};

fn rested(card: &Card, recipes: [Recipe; 2], many: usize, each: u32) -> Worlds {
    let mut kept = RESTED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(own) = kept.iter().find(|k| k.0 == recipes && k.1 == many) {
        return own.2.clone();
    }
    let mut worlds = Worlds::of(&recipes, many, Stuff::Tables);
    let mut heap = worlds.aside();
    let law = worlds.calming(law(&heap));
    let mut gas = Gas::with_tables(card, &heap.on_card(), law, Stuff::Tables.tables().0);
    for part in [COOLED, 1.0 - COOLED] {
        let mut now = 0.0;
        while now < part * RESTS {
            let mut encoder = card.device.create_command_encoder(&Default::default());
            gas.boxes(&mut encoder);
            gas.sort(&mut encoder);
            gas.rounds(&mut encoder.begin_compute_pass(&Default::default()), each);
            card.queue.submit([encoder.finish()]);
            let clock = card.read(&[&gas.clock]);
            now = gas.time(bytemuck::cast_slice::<u8, u32>(&clock[0])[0]);
        }
        worlds.cooled(&mut heap, &gas.now(card));
        gas.fill(card, &heap.on_card());
    }
    worlds.rested(&heap);
    if kept.len() > 3 {
        kept.remove(0);
    }
    kept.push((recipes, many, worlds.clone()));
    worlds
}

fn law(heap: &Heap) -> Law {
    Law {
        theta: THETA as f32,
        solid: Some(LOOSE),
        ..heap.law()
    }
}

impl Torn {
    /// Takes a second or two: for a thread. `each`: rounds for the card in one piece while
    /// they come to rest.
    pub fn new(card: &Card, meeting: Meeting, many: usize, each: u32) -> Self {
        // The larger one first, as everywhere there.
        let recipes = meeting.gm.map(recipe);
        let worlds = rested(card, recipes, many, each);
        let long = (meeting.wide[0] + meeting.wide[1]) / worlds.touch();
        let units = Units::new(long);
        let fast = units.fast;
        let (middle, drift) = meeting.middle();
        let place = |k: usize| (meeting.r[k] - middle) / long;
        let speed = |k: usize| (meeting.v[k] - drift) / fast;
        // They keep the same side to the planet: once round in an orbit of true length, which
        // is that much more of the crash's time than of the time it is shown in.
        let turns = |k: usize| meeting.r[k].cross(meeting.v[k]) / meeting.r[k].length_squared();
        let one = |k: usize| {
            let turn = turns(k) * (units.time / units.larger());
            let mut heap = worlds.heaps[k].clone();
            for p in &mut heap.pieces {
                p.v += turn.cross(p.x);
            }
            heap.moved(place(k), speed(k))
        };
        let first = one(0).with(&one(1));
        let law = Law {
            solid: Some(strength()),
            near: Some(near(&meeting, &units, 0.0)),
            ..law(&first)
        };
        let gas = Gas::with_tables(card, &first.on_card(), law, Stuff::Tables.tables().0);
        let size = 48 * u64::from(gas.count) + 64;
        let copies = (0..3)
            .map(|_| Copy {
                to: card.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("pieces to follow"),
                    size,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                how: Arc::default(),
            })
            .collect();
        Self {
            meeting,
            units,
            begun: first.pieces.iter().map(|p| p.u as f32).collect(),
            first,
            pace: Pace::new(card, 4.0),
            gas,
            done: 0.0,
            copies,
            next: 0.0,
        }
    }

    /// The pieces as they began.
    pub fn start(&self) -> Still {
        self.still(0.0, |i| self.first.pieces[i])
    }

    fn still(&self, time: f64, piece: impl Fn(usize) -> Piece) -> Still {
        // MJ/kg for a unit of heat.
        const HEAT: f64 = KMS * KMS;
        let mut own = Still {
            time,
            ..Still::default()
        };
        for i in 0..self.first.pieces.len() {
            let p = piece(i);
            own.x.push((p.x * self.units.long).as_vec3());
            own.v.push((p.v * self.units.fast).as_vec3());
            own.heat
                .push(((p.u - f64::from(self.begun[i])) * HEAT) as f32);
        }
        own
    }

    /// Goes on for one picture, for as long on the card as [`Pace::budget`] says and not
    /// beyond `until` (ring time since they began). `each`: ring time between two moments
    /// that are kept.
    pub fn go(&mut self, card: &Card, until: f64, each: f64) {
        let mut encoder = self.pace.begin(card);
        let tick = f64::from(self.gas.law.longest) / f64::from(TICKS) * self.units.time;
        self.done = f64::from(self.pace.ticks) * tick;
        let soon = self.pace.soon() * tick;
        let law = Law {
            near: Some(near(&self.meeting, &self.units, soon)),
            ..self.gas.law
        };
        self.gas.set(&card.queue, law);
        self.pace
            .gas(card, &mut encoder, &self.gas, Some(until.max(0.0) / tick));
        let free = (self.copies.iter()).position(|c| c.how.load(Ordering::Acquire) == 0);
        let copy = free.filter(|_| soon >= self.next);
        if let Some(k) = copy {
            self.next = soon + each;
            let size = 16 * u64::from(self.gas.count);
            let all = [&self.gas.place, &self.gas.guess, &self.gas.state];
            for (n, b) in (0..).zip(all) {
                encoder.copy_buffer_to_buffer(b, 0, &self.copies[k].to, n * size, size);
            }
            encoder.copy_buffer_to_buffer(&self.gas.clock, 0, &self.copies[k].to, 3 * size, 64);
        }
        self.pace.end(card, encoder, &self.gas);
        if let Some(k) = copy {
            let how = self.copies[k].how.clone();
            how.store(1, Ordering::Release);
            (self.copies[k].to.slice(..)).map_async(wgpu::MapMode::Read, move |r| {
                how.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release);
            });
        }
    }

    /// What the card has sent since the last call, as raw words for [`Self::read`].
    pub fn came(&mut self) -> Option<Vec<Vec4>> {
        let own = (self.copies.iter()).find(|c| c.how.load(Ordering::Acquire) == 2)?;
        let all = (own.to.slice(..).get_mapped_range())
            .map(|r| bytemuck::pod_collect_to_vec(&r))
            .ok();
        own.to.unmap();
        own.how.store(0, Ordering::Release);
        all
    }

    /// How to read them on another thread.
    pub fn reader(&self) -> impl Fn(&[Vec4]) -> Still + Send + 'static {
        let n = self.first.pieces.len();
        let tick = f64::from(self.gas.law.longest) / f64::from(TICKS) * self.units.time;
        let (units, begun) = (self.units, self.begun.clone());
        move |all| {
            const HEAT: f32 = (KMS * KMS) as f32;
            let clock: UVec4 = bytemuck::cast(all[3 * n]);
            let mut own = Still {
                time: f64::from(clock.x) * tick,
                x: vec![Vec3::ZERO; n],
                v: vec![Vec3::ZERO; n],
                heat: vec![0.0; n],
            };
            for i in 0..n {
                let state: UVec4 = bytemuck::cast(all[2 * n + i]);
                let k = state.z as usize;
                own.x[k] = all[i].truncate() * units.long as f32;
                own.v[k] = all[n + i].truncate() * units.fast as f32;
                own.heat[k] = (all[n + i].w - begun[k]) * HEAT;
            }
            own
        }
    }
}

/// The planet as the true moons have it, `time` after the pieces began: at its true distance,
/// and as far round as they get in the short time that the true crash takes. As near as it is
/// seen beside the larger moons, its tide would be [`Units::larger`] squared times too strong
/// against their own weight, and tear up what holds together.
fn near(m: &Meeting, u: &Units, time: f64) -> Near {
    let (r, v) = m.middle();
    let time = time / u.larger();
    let mu = (1.0 + m.all()).sqrt();
    let end = cosmos_reference::belt::about(r.to_array(), (v / mu).to_array(), time * mu);
    let at = end.map_or(r + v * time, |e| DVec3::from_array(e.s));
    // Lengths there are radii of the Earth.
    let long = u.long / u.larger();
    Near {
        place: (-at / long).as_vec3(),
        mass: SATURN as f32,
        radius: (0.30 / long) as f32,
    }
}
