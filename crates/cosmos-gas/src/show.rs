//! A star on its way as a player sees it: the clock runs evenly, and the card does as
//! many rounds for each picture as it has time for.

use crate::card::Card;
use crate::double::law::kept;
use crate::draw::{Draw, Eye, Style};
use crate::film::curve;
use crate::gas::{Gas, Law, Pieces, TICKS};
use crate::mist::Spread;
use crate::pace::Pace;
use crate::throw::{SECONDS, Shares, Throw};
use glam::Vec4;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// Milliseconds of work for one picture, so that 60 a second are easily kept.
pub const BUDGET: f64 = 13.5;
/// The same beside the panels of the game (research/notes/gas-in-game.md).
pub const BUDGET_IN_GAME: f64 = 11.5;
/// Pieces of the star in the game, by the rule of that note.
pub const PIECES_IN_GAME: usize = 200_000;
/// How far the picture may be from where the gas is.
const LATE: f64 = 2.0;

pub struct Show {
    pub throw: Throw,
    pub gas: Gas,
    pub draw: Draw,
    pub eye: Eye,
    pub style: Style,
    calm: Pieces,
    law: Law,
    /// `Throw::weightless`.
    weightless: f64,
    /// The moment that is shown, and how far the gas is.
    pub time: f64,
    pub done: f64,
    /// How many times faster than life the clock is to run, and does. The first one on top of
    /// `rate`, which depends on the moment.
    pub fast: f64,
    pub rate: fn(f64) -> f64,
    /// Sets `Style::thick` for the moment, if it changes.
    pub thick: Option<fn(f64) -> f64>,
    pub really: f64,
    pub paused: bool,
    /// Whether the pieces push on each other.
    pub pushes: bool,
    pub eaten: u32,
    pub pace: Pace,
    count: Option<Count>,
    /// What has become of the star, as last counted: not more than some seconds ago.
    pub shares: Option<Shares>,
}

/// How many times as fast as life the game shows a moment: faster while the torn star is on
/// its way out and back and little happens.
pub fn in_game(time: f64) -> f64 {
    curve(
        &[
            (0.0, 1.0),
            (450.0, 1.0),
            (700.0, 3.0),
            (1500.0, 3.0),
            (1800.0, 1.0),
            (1e9, 1.0),
        ],
        time,
    )
}

/// How thick the gas looks in the game at a moment (`Style::thick`). The stream lets the sky
/// through at its edges. Once it runs into itself it spreads far out, and would
/// soon be too thin to be seen. The true gas is thicker than any of this.
pub fn thick_in_game(time: f64) -> f64 {
    let keys = [
        (1_980.0, 300f64.ln()),
        (2_600.0, 3_000f64.ln()),
        (3_600.0, 10_000f64.ln()),
    ];
    curve(&keys, time).exp()
}

/// How much of the gas may be drawn as a volume at a moment (`Spread::there`): none before the
/// stream runs into itself. Until then it is finer than any cells.
pub fn spread_in_game(time: f64) -> f64 {
    curve(&[(SPREAD.0, 0.0), (SPREAD.1, 1.0)], time)
}

/// How far the tones of the gas have gone over to those of the late cloud (`Spread::toned`):
/// slower, because where the stream runs into itself it is white hot for long.
pub fn toned_in_game(time: f64) -> f64 {
    curve(&[(SPREAD.0, 0.0), (4_500.0, 1.0)], time)
}

/// Milliseconds that the gas and its picture get on top of [`BUDGET_IN_GAME`]: once the gas has
/// spread its picture takes longer, and the gas would all but stand still beside it. Not while
/// the stream begins to run into itself, when its steps take longer than expected; and less
/// later on, when they are long again.
pub fn more_in_game(time: f64) -> f64 {
    curve(&[(2_100.0, 0.0), (2_400.0, 2.0), (4_500.0, 1.2)], time)
}

/// From when to when the gas goes over into the volume.
const SPREAD: (f64, f64) = (2_000.0, 2_300.0);

/// Seconds between two counts of what has become of the star.
const COUNTS: f64 = 2.0;

/// Counts it beside the pictures. No picture waits for that.
struct Count {
    to: wgpu::Buffer,
    pieces: u32,
    under_way: Option<Receiver<Shares>>,
    last: Instant,
}

impl Count {
    fn new(card: &Card, pieces: u32) -> Self {
        Self {
            to: card.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("shares"),
                size: 32 * u64::from(pieces) + 64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pieces,
            under_way: None,
            last: Instant::now(),
        }
    }

    /// Whether the last one is done, and it is time for the next.
    fn is_due(&self) -> bool {
        self.under_way.is_none() && self.last.elapsed().as_secs_f64() > COUNTS
    }

    fn begin(&mut self, card: &Card, gas: &Gas, einstein: f64) {
        let size = 16 * u64::from(self.pieces);
        let mut encoder = card.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&gas.place, 0, &self.to, 0, size);
        encoder.copy_buffer_to_buffer(&gas.guess, 0, &self.to, size, size);
        encoder.copy_buffer_to_buffer(&gas.clock, 0, &self.to, 2 * size, 64);
        card.queue.submit([encoder.finish()]);
        let (send, get) = channel();
        let (to, all) = (self.to.clone(), self.pieces as usize);
        let tick = f64::from(gas.law.longest) / f64::from(TICKS);
        self.to.map_async(wgpu::MapMode::Read, .., move |r| {
            if r.is_ok() {
                std::thread::spawn(move || {
                    let shares = to.get_mapped_range(..).ok().map(|data| {
                        let (pieces, clock) = data.split_at(32 * all);
                        let pieces: Vec<Vec4> = bytemuck::pod_collect_to_vec(pieces);
                        let clock: Vec<u32> = bytemuck::pod_collect_to_vec(clock);
                        let time = f64::from(clock[0]) * tick;
                        counted(pieces.split_at(all), time, einstein)
                    });
                    to.unmap();
                    if let Some(shares) = shares {
                        let _ = send.send(shares);
                    }
                });
            }
        });
        (self.under_way, self.last) = (Some(get), Instant::now());
    }

    fn hear(&mut self) -> Option<Shares> {
        let news = self.under_way.as_ref()?.try_recv();
        if news != Err(TryRecvError::Empty) {
            self.under_way = None;
        }
        news.ok()
    }
}

/// The shares of a star whose pieces have these places and speeds.
pub fn counted((place, speed): (&[Vec4], &[Vec4]), time: f64, einstein: f64) -> Shares {
    let all = place.len() as f64;
    let left = || place.iter().zip(speed).filter(|(x, _)| x.w > 0.0);
    let bound = left().filter(|(x, v)| {
        let (x, v) = (x.truncate().as_dvec3(), v.truncate().as_dvec3());
        kept(x, v, einstein).0 < 0.0
    });
    Shares {
        time,
        eaten: 1.0 - left().count() as f64 / all,
        bound: bound.count() as f64 / all,
    }
}

/// The card's own clock: before the rounds, after them, and after the picture.
pub struct Clock {
    set: Option<wgpu::QuerySet>,
    to: wgpu::Buffer,
    /// The gas's clock, then those three times.
    read: wgpu::Buffer,
    tick: f64,
}

pub const TIMES: u64 = 256;

impl Clock {
    pub fn new(card: &Card) -> Self {
        let features = card.device.features();
        let buffer = |size, usage| {
            card.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("times"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as U;
        Self {
            set: features
                .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
                .then(|| {
                    card.device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("times"),
                        ty: wgpu::QueryType::Timestamp,
                        count: 3,
                    })
                }),
            to: buffer(TIMES, U::QUERY_RESOLVE | U::COPY_SRC),
            read: buffer(2 * TIMES, U::MAP_READ | U::COPY_DST),
            tick: f64::from(card.queue.get_timestamp_period()) * 1e-6,
        }
    }

    pub fn write(&self, encoder: &mut wgpu::CommandEncoder, k: u32) {
        if let Some(set) = &self.set {
            encoder.write_timestamp(set, k);
        }
    }

    /// Sends the picture and waits for it. The gas's clock, milliseconds of the gas and of
    /// the picture if the card has a clock, and milliseconds since `began`.
    pub fn end(
        &self,
        card: &Card,
        encoder: wgpu::CommandEncoder,
        gas: &wgpu::Buffer,
        began: Instant,
    ) -> (Vec<u32>, Option<(f64, f64)>, f64) {
        // Not in the same commands: see `pace.rs`.
        let picture = encoder.finish();
        let mut encoder = card.device.create_command_encoder(&Default::default());
        if let Some(set) = &self.set {
            encoder.resolve_query_set(set, 0..3, &self.to, 0);
        }
        encoder.copy_buffer_to_buffer(gas, 0, &self.read, 0, 16);
        encoder.copy_buffer_to_buffer(&self.to, 0, &self.read, TIMES, 24);
        card.queue.submit([picture, encoder.finish()]);
        self.read
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        card.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the card stopped");
        let took = began.elapsed().as_secs_f64() * 1e3;
        let (clock, times): (Vec<u32>, Vec<u64>) = {
            let all = self.read.slice(..).get_mapped_range().expect("mapped");
            let t = TIMES as usize;
            (
                bytemuck::pod_collect_to_vec(&all[..16]),
                bytemuck::pod_collect_to_vec(&all[t..t + 24]),
            )
        };
        self.read.unmap();
        let ms = |k: usize| times[k + 1].saturating_sub(times[k]) as f64 * self.tick;
        (clock, self.set.is_some().then(|| (ms(0), ms(1))), took)
    }
}

pub fn blend(own: &mut f64, new: f64, share: f64) {
    *own += (new - *own) * share;
}

impl Show {
    pub fn new(card: &Card, pieces: usize, out: wgpu::TextureFormat) -> Self {
        let throw = Throw::dwarf();
        let calm = throw.calm(card, pieces);
        Self::of(card, throw, calm, Draw::new(card, out))
    }

    /// As the game has it. It is made on a thread of its own, about `ms` milliseconds of the
    /// card at once, and `between` those pictures of something else may come: it is told how
    /// much is done. `night`: the painted Milky Way of the game.
    pub fn in_game(
        card: &Card,
        pieces: usize,
        out: wgpu::TextureFormat,
        ms: f64,
        between: impl Fn(f64),
        night: wgpu::TextureView,
    ) -> Self {
        let calm = Throw::dwarf().calm_beside(card, pieces, ms, between);
        Self::in_game_of(card, calm, out, night)
    }

    /// The same with a star that has come to rest already.
    pub fn in_game_of(
        card: &Card,
        calm: Pieces,
        out: wgpu::TextureFormat,
        night: wgpu::TextureView,
    ) -> Self {
        let draw = Draw::under(card, out, Some(night)).with_volume(card);
        let mut own = Self::of(card, Throw::dwarf(), calm, draw);
        own.pace.budget = BUDGET_IN_GAME;
        own.style = Style {
            // The scales of the hole's movie look (`Hole::look` of the viewer).
            stars: 3.3,
            dots: 0.95,
            sky: 0.0825,
            // A white star.
            ember: 0.3,
            spread: Some(Spread::default()),
            ..own.style
        };
        own.rate = in_game;
        own.thick = Some(thick_in_game);
        own.count = Some(Count::new(card, own.gas.count));
        own
    }

    /// Some small pictures that nobody sees, so that the first one of a throw does not wait for
    /// the driver. Then the star is at the beginning again. Each takes the card for about `ms`
    /// milliseconds, and `between` them pictures of something else may come.
    pub fn warm(&mut self, card: &Card, format: wgpu::TextureFormat, ms: f64, between: impl Fn()) {
        let size = (64, 36);
        let texture = card.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("unseen"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let budget = std::mem::replace(&mut self.pace.budget, ms);
        for k in 0..12 {
            if k == 6 {
                // From here on as once the gas has spread, which is drawn in another way.
                self.time = SPREAD.1;
            }
            self.frame(card, 1.0 / 60.0, &view, size, |_| {});
            card.wait();
            between();
        }
        self.pace.budget = budget;
        self.again(card);
    }

    fn of(card: &Card, throw: Throw, calm: Pieces, draw: Draw) -> Self {
        let law = Self::law(&throw);
        Self {
            gas: Gas::new(card, &throw.placed(&calm), law),
            draw,
            throw,
            eye: Eye::default(),
            style: Style::default(),
            calm,
            law,
            weightless: throw.weightless(),
            time: 0.0,
            done: 0.0,
            fast: 1.0,
            rate: |_| 1.0,
            thick: None,
            really: 1.0,
            paused: false,
            pushes: true,
            eaten: 0,
            pace: Pace::new(card, BUDGET),
            count: None,
            shares: None,
        }
    }

    /// The throw's laws, but no piece reaches farther than half as far as there. A handful
    /// of lone ones are cut off by that. One of them beside the stream made every round
    /// twice as long: its neighbours are looked for by one group of the card, and all others
    /// wait for it.
    fn law(throw: &Throw) -> Law {
        Law {
            widest: 10.0,
            ..throw.law()
        }
    }

    /// GM/c^3 in a second.
    pub fn second(&self) -> f64 {
        1.0 / (SECONDS * self.throw.hole)
    }

    pub fn again(&mut self, card: &Card) {
        self.law = Law {
            pressure: self.pushes,
            pull: if self.pushes { 1.0 } else { 0.0 },
            ..Self::law(&self.throw)
        };
        self.gas.set(&card.queue, self.law);
        self.pace.again(card);
        self.gas.fill(card, &self.throw.placed(&self.calm));
        (self.time, self.done, self.eaten) = (0.0, 0.0, 0);
        if let Some(count) = &mut self.count {
            // One that is under way is of the star before.
            *count = Count::new(card, self.gas.count);
        }
        self.shares = None;
    }

    /// Goes on from what [`Gas::keep`] gave at this moment.
    pub fn go_on(&mut self, card: &Card, kept: &[u8], time: f64) -> Result<(), String> {
        self.again(card);
        self.gas.go_on(card, kept)?;
        if time > self.weightless {
            let law = Law {
                pull: 0.0,
                ..self.law
            };
            self.gas.set(&card.queue, law);
        }
        (self.time, self.done) = (time, time);
        Ok(())
    }

    /// Units of time in a tick of the gas's clock.
    fn tick(&self) -> f64 {
        f64::from(self.gas.law.longest) / f64::from(TICKS)
    }

    /// One picture, `dt` seconds after the last one. Comes back when it is sent. `then` may
    /// add to the picture, and gets the encoder before that.
    pub fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        let glare = self.style.glare;
        self.frame_as(card, dt, size, |draw, encoder, _| {
            draw.develop(card, encoder, glare, out);
            then(encoder);
        });
    }

    /// The same, but `develop` makes the picture out of the light.
    pub fn frame_as(
        &mut self,
        card: &Card,
        dt: f64,
        size: (u32, u32),
        develop: impl FnOnce(&Draw, &mut wgpu::CommandEncoder, &wgpu::TextureView),
    ) {
        let mut encoder = self.pace.begin(card);
        let tick = self.tick();
        (self.done, self.eaten) = (f64::from(self.pace.ticks) * tick, self.pace.eaten);
        let mut until = None;
        if !self.paused {
            let next =
                self.time + dt.min(0.05) * self.fast * (self.rate)(self.time) * self.second();
            // The clock slows down gently when the card cannot follow.
            let soon = (self.pace.soon() + self.pace.gain) * tick;
            let behind = next - soon;
            let before = self.time;
            self.time = if behind > LATE {
                (next - 0.25 * (behind - LATE)).min(soon + 2.0 * LATE)
            } else {
                next
            }
            .max(before);
            let really = (self.time - before) / dt.clamp(1e-4, 0.05) / self.second();
            blend(&mut self.really, really, 0.05);
            until = Some(next / tick);
            if self.done > self.weightless && self.gas.law.pull > 0.0 {
                let law = Law {
                    pull: 0.0,
                    ..self.law
                };
                self.gas.set(&card.queue, law);
            }
        }
        if let Some(thick) = self.thick {
            self.style.thick = thick(self.time);
        }
        if let Some(spread) = &mut self.style.spread {
            spread.there = spread_in_game(self.time);
            spread.toned = toned_in_game(self.time);
            self.pace.more = more_in_game(self.time);
        }
        self.pace.gas(card, &mut encoder, &self.gas, until);
        let light = self.draw.light(
            card,
            &mut encoder,
            &self.gas,
            self.throw.entropy(),
            self.throw.hole,
            self.throw.mass(),
            self.time,
            &self.eye,
            &self.style,
            size,
        );
        develop(&self.draw, &mut encoder, &light);
        let clock = (self.draw.volume.as_mut()).and_then(|v| v.clock.as_mut());
        if let Some(clock) = clock {
            clock.end(&mut encoder);
        }
        self.pace.end(card, encoder, &self.gas);
        if let Some(count) = &mut self.count {
            if let Some(shares) = count.hear() {
                self.shares = Some(shares);
            }
            if count.is_due() && !self.paused {
                count.begin(card, &self.gas, self.throw.einstein);
            }
        }
    }
}
