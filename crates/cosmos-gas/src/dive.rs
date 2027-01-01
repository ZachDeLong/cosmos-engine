//! A planet on its way into its star: the gas with the laws of each moment, and its
//! picture. Films and tests run it with [`Run::go`], the window with [`Run::frame`].

use crate::card::Card;
use crate::gas::{Gas, Law, Pieces, TICKS};
use crate::lit::{Eye, Scene, Style};
use crate::pace::Pace;
use crate::planet::{Dive, ENTROPY};
use crate::show::blend;

/// Milliseconds of work for one picture, so that 60 a second are easily kept.
pub const BUDGET: f64 = 13.5;
/// Rounds between two sorts, without pictures.
const EACH: u32 = 16;
/// Units of time in a second if the clock runs at 1.
pub const RATE: f64 = 0.7;
/// How far the picture may be from where the gas is.
const LATE: f64 = 0.02;

pub struct Run {
    pub dive: Dive,
    pub gas: Gas,
    pub scene: Scene,
    pub eye: Eye,
    pub style: Style,
    pub first: Pieces,
    pub of_planet: u32,
    /// The moment that is shown, and how far the gas is.
    pub time: f64,
    pub done: f64,
    /// How fast the clock is to run, and does: 1 is [`RATE`].
    pub fast: f64,
    pub really: f64,
    pub paused: bool,
    pub pushes: bool,
    /// Minutes on the star's surface.
    pub minutes: f64,
    pub pace: Pace,
}

impl Run {
    pub fn new(
        card: &Card,
        dive: Dive,
        pieces: usize,
        out: wgpu::TextureFormat,
        fine: bool,
    ) -> Self {
        let planet = dive.calm_planet(card, pieces);
        let star = dive.calm_star(card, f64::from(planet.mass));
        let first = dive.together(&planet, &star);
        let of_planet = planet.place.len() as u32;
        let entropy = (f64::from(planet.speed[0].w), ENTROPY);
        let scene = Scene::new(card, out, &planet, star.place.len(), entropy, fine);
        let mut own = Self {
            gas: Gas::new(card, &first, dive.law()),
            dive,
            scene,
            eye: Eye::default(),
            style: Style::default(),
            first,
            of_planet,
            time: 0.0,
            done: 0.0,
            fast: 1.0,
            really: 1.0,
            paused: false,
            pushes: true,
            minutes: 0.0,
            pace: Pace::new(card, BUDGET),
        };
        own.again(card);
        own
    }

    /// The laws at a moment: first something slows the planet down, and once it is torn
    /// its own weight no longer counts.
    pub fn law_at(&self, time: f64) -> Law {
        Law {
            drag: if time < self.dive.dragged {
                self.dive.drag as f32
            } else {
                0.0
            },
            dragged: self.of_planet,
            heavy: self.of_planet,
            pull: if self.pushes && time < self.dive.weightless {
                1.0
            } else {
                0.0
            },
            pressure: self.pushes,
            ..self.dive.law()
        }
    }

    fn obey(&mut self, card: &Card, time: f64) {
        let law = self.law_at(time);
        if (law.drag, law.pull) != (self.gas.law.drag, self.gas.law.pull) {
            self.gas.set(&card.queue, law);
        }
    }

    pub fn again(&mut self, card: &Card) {
        self.pace.again(card);
        self.gas.set(&card.queue, self.law_at(0.0));
        self.gas.fill(card, &self.first);
        (self.time, self.done) = (0.0, 0.0);
    }

    /// On to a moment, however long it takes. The gas stops a little after it.
    pub fn go(&mut self, card: &Card, time: f64) -> u32 {
        let mut rounds = 0;
        for stop in [self.dive.dragged, self.dive.weightless, time] {
            let stop = stop.min(time);
            while self.done < stop {
                rounds += self.gas.until(card, self.done, EACH);
                let clock = card.read(&[&self.gas.clock]);
                let clock: &[u32] = bytemuck::cast_slice(&clock[0]);
                self.done = self.gas.time(clock[0]);
            }
            self.obey(card, self.done);
        }
        self.time = time;
        rounds
    }

    /// One picture, `dt` seconds after the last one. Comes back when it is sent. `then` may
    /// add to the picture, and gets the encoder before that. Not after [`Self::go`].
    pub fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        let mut encoder = self.pace.begin(card);
        let tick = f64::from(self.gas.law.longest) / f64::from(TICKS);
        self.done = f64::from(self.pace.ticks) * tick;
        let mut until = None;
        if !self.paused {
            let dt = dt.min(0.05);
            self.minutes += dt;
            let next = self.time + dt * self.fast * RATE;
            // The clock slows down gently when the card cannot follow.
            let soon = (self.pace.soon() + self.pace.gain) * tick;
            let behind = next - soon;
            let before = self.time;
            self.time = if behind > LATE {
                (next - 0.25 * (behind - LATE)).min(soon + 1.4 * LATE)
            } else {
                next
            }
            .max(before);
            let really = (self.time - before) / dt.max(1e-4) / RATE;
            blend(&mut self.really, really, 0.05);
            until = Some(next / tick);
            self.obey(card, self.done);
        }
        self.pace.gas(card, &mut encoder, &self.gas, until);
        self.scene.picture(
            card,
            &mut encoder,
            &self.gas,
            self.time,
            self.minutes,
            &self.eye,
            &self.style,
            out,
            size,
        );
        then(&mut encoder);
        self.pace.end(card, encoder, &self.gas);
    }
}
