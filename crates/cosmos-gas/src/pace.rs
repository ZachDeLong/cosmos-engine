//! As much work for each picture as the card has time for. The next picture is made while
//! the card is still at work on this one, so that neither waits for the other; how long
//! the card took is known two pictures later.

use crate::card::Card;
use crate::gas::Gas;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Pictures that are under way at the same time.
const AHEAD: usize = 2;
/// Bytes for each of the things that are read back.
const PART: u64 = 256;

struct Slot {
    set: Option<wgpu::QuerySet>,
    times: wgpu::Buffer,
    read: wgpu::Buffer,
    /// Set as soon as the card is done and `read` can be read.
    ready: Arc<AtomicBool>,
    sent: Option<(wgpu::SubmissionIndex, Instant)>,
    /// Whether the gas had enough to do.
    full: bool,
    /// Milliseconds that the gas was to take.
    aimed: f64,
    /// Those of them that it was given fuel for: all but what a picture costs in any case.
    given: f64,
}

/// What the card needs for each part of the work, learned from what each picture did and how
/// long it took: least squares over some hundred pictures, held to a first guess where
/// they say nothing.
#[derive(Clone, Debug)]
pub struct Costs {
    /// Milliseconds: a picture that does anything, a round whoever ends a step, a sort, and a
    /// bunch in density, pull and push.
    pub guess: [f64; PARTS],
    pub now: [f64; PARTS],
    /// The sums of the least squares, in units of the guess.
    square: [[f64; PARTS]; PARTS],
    line: [f64; PARTS],
}

pub const PARTS: usize = 6;
/// What is left of a picture's say after the next one.
const FADES: f64 = 0.997;
/// How much the first guess counts, in milliseconds squared.
const HOLDS: f64 = 4.0;
/// The graphics built into a Ryzen 7 9700X need 23 times as long for a round as the RTX. With
/// the RTX's numbers as the first guess the first pictures took 0.25 s instead of 0.07, and
/// what was left as spare after them all but stopped the pieces.
const SLOWER: f64 = 23.0;
/// Units of fuel in a millisecond.
const FUEL: f64 = 1e5;

impl Costs {
    /// For so many bunches; the numbers are of an RTX 5060 Ti.
    pub fn new(bunches: u32) -> Self {
        Self::slower(bunches, 1.0)
    }

    /// For a card that takes so many times as long.
    pub fn slower(bunches: u32, times: f64) -> Self {
        let all = f64::from(bunches) * 1e-3;
        let guess = [0.3, 0.3 * all, 0.2 * all, 0.4e-3, 2.5e-3, 1.0e-3].map(|ms| ms * times);
        let mut square = [[0.0; PARTS]; PARTS];
        for (k, row) in square.iter_mut().enumerate() {
            row[k] = HOLDS;
        }
        Self {
            guess,
            now: guess,
            square,
            line: [HOLDS; PARTS],
        }
    }

    /// Milliseconds for this much of each part.
    pub fn of(&self, did: &[f64; PARTS]) -> f64 {
        did.iter().zip(&self.now).map(|(a, b)| a * b).sum()
    }

    /// A picture that did this much took so long.
    pub fn learn(&mut self, did: &[f64; PARTS], took: f64) {
        // Something else on the card is no lesson.
        let took = took.min(1.4 * self.of(did) + 0.5);
        let x: [f64; PARTS] = std::array::from_fn(|k| did[k] * self.guess[k]);
        for i in 0..PARTS {
            for k in 0..PARTS {
                self.square[i][k] = FADES * self.square[i][k] + x[i] * x[k];
            }
            self.square[i][i] += (1.0 - FADES) * HOLDS;
            self.line[i] = FADES * self.line[i] + x[i] * took + (1.0 - FADES) * HOLDS;
        }
        let share = solved(self.square, self.line);
        self.now = std::array::from_fn(|k| self.guess[k] * share[k].clamp(0.05, 20.0));
    }
}

/// The spare after a picture that was given fuel for so many milliseconds. Of 200 pictures that
/// use up what they were given, one may take longer than was left as spare.
pub fn spared(spare: f64, own: &Seen, given: f64, budget: f64) -> f64 {
    // Not against all that the gas was to take: what a picture costs in any case needs no fuel,
    // and where little else was left no picture ever counted, so that the spare stayed at its most.
    if f64::from(own.fuel) <= 0.7 * FUEL * given {
        return spare;
    }
    let late = own.gas > own.aimed + spare;
    (spare + if late { 0.995 } else { -0.005 }).clamp(0.2, 0.4 * budget)
}

/// `a` x = `b`, for a matrix that is symmetric and positive.
fn solved(mut a: [[f64; PARTS]; PARTS], mut b: [f64; PARTS]) -> [f64; PARTS] {
    for k in 0..PARTS {
        let row = a[k];
        for i in k + 1..PARTS {
            let f = a[i][k] / row[k];
            for (to, from) in a[i].iter_mut().zip(&row) {
                *to -= f * from;
            }
            b[i] -= f * b[k];
        }
    }
    for k in (0..PARTS).rev() {
        let known: f64 = (k + 1..PARTS).map(|i| a[k][i] * b[i]).sum();
        b[k] = (b[k] - known) / a[k][k];
    }
    b
}

/// What a picture did, two pictures later.
#[derive(Clone, Copy, Debug, Default)]
pub struct Seen {
    /// Milliseconds of the card for the gas and for the picture.
    pub gas: f64,
    pub picture: f64,
    pub rounds: u32,
    pub fuel: u32,
    /// Bunches in the three kernels that take time: density, pull, push.
    pub bunches: [u32; 3],
    /// 256 for a whole sort: it may take several pictures.
    pub sorts: u32,
    /// Milliseconds that the gas was to take, if it had enough to do.
    pub aimed: f64,
}

impl Seen {
    /// Sorts.
    pub fn sorted(&self) -> f64 {
        f64::from(self.sorts) / 256.0
    }
}

pub struct Pace {
    slots: Vec<Slot>,
    next: usize,
    tick: f64,
    /// Milliseconds of the card's work for one picture that it keeps to.
    pub budget: f64,
    /// Milliseconds on top of it for now.
    pub more: f64,
    pub costs: Option<Costs>,
    /// How many times as long as the first guess the card is thought to take.
    slower: f64,
    /// By how much the gas takes longer than it was to in one of 200 pictures.
    pub spare: f64,
    /// Milliseconds to be expected for the picture.
    pub picture: f64,
    /// Rounds that are offered to the card for each picture.
    most: u32,
    /// How far the gas was when last heard of, in ticks; how many of it the hole has.
    pub ticks: u32,
    pub eaten: u32,
    /// Ticks for each picture: a running mean.
    pub gain: f64,
    pub last: Seen,
    counts: [u32; 6],
    /// Bunches that needed a new pull, and that were pushed, lately: with [`Quick::late`] not
    /// all that are pushed need one.
    ///
    /// [`Quick::late`]: crate::gas::Quick::late
    pulled: [f64; 2],
    /// Whether [`Self::end`] waits for the card. For measurements.
    pub waits: bool,
}

impl Pace {
    pub fn new(card: &Card, budget: f64) -> Self {
        use wgpu::BufferUsages as U;
        let buffer = |size, usage| {
            card.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pace"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let has = card
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
        let slots = (0..AHEAD)
            .map(|_| Slot {
                set: has.then(|| {
                    card.device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("pace"),
                        ty: wgpu::QueryType::Timestamp,
                        count: 3,
                    })
                }),
                times: buffer(PART, U::QUERY_RESOLVE | U::COPY_SRC),
                read: buffer(3 * PART, U::MAP_READ | U::COPY_DST),
                ready: Arc::default(),
                sent: None,
                full: false,
                aimed: 0.0,
                given: 0.0,
            })
            .collect();
        Self {
            slots,
            next: 0,
            tick: f64::from(card.queue.get_timestamp_period()) * 1e-6,
            budget,
            more: 0.0,
            costs: None,
            slower: if card.is_built_in() { SLOWER } else { 1.0 },
            spare: 1.5,
            picture: 3.0,
            most: 6,
            ticks: 0,
            eaten: 0,
            gain: 0.0,
            last: Seen::default(),
            counts: [0; 6],
            pulled: [0.0; 2],
            waits: false,
        }
    }

    /// The gas begins anew.
    pub fn again(&mut self, card: &Card) {
        for _ in 0..AHEAD {
            self.hear(card, self.next);
            self.next = (self.next + 1) % AHEAD;
        }
        (self.ticks, self.eaten, self.gain, self.counts) = (0, 0, 0.0, [0; 6]);
    }

    /// Reads what the card did for a picture; waits until it is done.
    fn hear(&mut self, card: &Card, k: usize) {
        let slot = &mut self.slots[k];
        let Some((sent, began)) = slot.sent.take() else {
            return;
        };
        if !slot.ready.load(Ordering::Acquire) {
            card.device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(sent),
                    timeout: None,
                })
                .expect("the card stopped");
            // The buffer is ours only once its call back came.
            while !slot.ready.load(Ordering::Acquire) {
                card.wait();
            }
        }
        let took = began.elapsed().as_secs_f64() * 1e3;
        let (times, clock, plan): (Vec<u64>, Vec<u32>, Vec<u32>) = {
            let all = slot.read.slice(..).get_mapped_range().expect("mapped");
            let part = PART as usize;
            (
                bytemuck::pod_collect_to_vec(&all[..24]),
                bytemuck::pod_collect_to_vec(&all[part..part + 64]),
                bytemuck::pod_collect_to_vec(&all[2 * part..3 * part]),
            )
        };
        slot.read.unmap();
        slot.ready.store(false, Ordering::Release);
        let ms = |k: usize| times[k + 1].saturating_sub(times[k]) as f64 * self.tick;
        let (gas, picture) = if slot.set.is_some() {
            (ms(0), ms(1))
        } else {
            let picture = self.picture.min(took);
            (took - picture, picture)
        };
        let counts: [u32; 6] = std::array::from_fn(|k| plan[Gas::PLAN + 5 + k]);
        let since = |k: usize| counts[k].wrapping_sub(self.counts[k]);
        let own = Seen {
            gas,
            picture,
            rounds: since(0),
            fuel: since(1),
            bunches: [since(2), since(3), since(4)],
            sorts: since(5),
            aimed: slot.aimed,
        };
        self.counts = counts;
        // What costs more than expected counts at once, what costs less only slowly.
        let learn = |own: &mut f64, new: f64| {
            *own += (new - *own) * if new > *own { 0.5 } else { 0.05 };
        };
        learn(&mut self.picture, picture);
        if own.fuel > 0
            && let Some(costs) = &mut self.costs
        {
            let [a, b, c] = own.bunches.map(f64::from);
            let did = [1.0, own.rounds.into(), own.sorted(), a, b, c];
            costs.learn(&did, gas);
        }
        for (sum, k) in self.pulled.iter_mut().zip([1, 2]) {
            *sum = 0.98 * *sum + f64::from(own.bunches[k]);
        }
        self.spare = spared(self.spare, &own, slot.given, self.budget);
        let enough = if own.rounds + 1 >= self.most && slot.full {
            self.most * 3 / 2
        } else {
            self.most.min(own.rounds + 6).max(self.most - 1)
        };
        self.most = enough.clamp(4, 40);
        let gone = clock[0].saturating_sub(self.ticks);
        self.gain += (f64::from(gone) - self.gain) * 0.1;
        (self.ticks, self.eaten) = (clock[0], clock[3]);
        self.last = own;
    }

    /// Milliseconds of the last picture for a round, for a sort (not known apart: 0) and for
    /// the picture alone.
    pub fn cost(&self) -> [f64; 3] {
        let round = self.last.gas / f64::from(self.last.rounds.max(1));
        [round, 0.0, self.last.picture]
    }

    /// Columns for the table of a check: [`Self::COLUMNS`].
    pub fn row(&self) -> String {
        let s = &self.last;
        let [a, b, c] = s.bunches;
        let (gas, fuel, sorts, aimed) = (s.gas, s.fuel, s.sorts, s.aimed);
        format!(
            ",{gas:.3},{fuel},{a},{b},{c},{sorts},{aimed:.3},{:.3}",
            self.spare
        )
    }

    pub const COLUMNS: &str = ",gas,fuel,dense,pull,push,sorts,aimed,spare";

    /// Where the gas will be when the next picture is made, in ticks.
    pub fn soon(&self) -> f64 {
        let under_way = self.slots.iter().filter(|s| s.sent.is_some()).count();
        f64::from(self.ticks) + self.gain * under_way as f64
    }

    /// Hears of the picture before the last one, and begins the next.
    pub fn begin(&mut self, card: &Card) -> wgpu::CommandEncoder {
        self.hear(card, self.next);
        let mut encoder = card.device.create_command_encoder(&Default::default());
        self.write(&mut encoder, 0);
        encoder
    }

    fn write(&self, encoder: &mut wgpu::CommandEncoder, k: u32) {
        if let Some(set) = &self.slots[self.next].set {
            encoder.write_timestamp(set, k);
        }
    }

    /// The gas, as far as there is time and up to a moment in ticks; then the picture is
    /// next.
    pub fn gas(
        &mut self,
        card: &Card,
        encoder: &mut wgpu::CommandEncoder,
        gas: &Gas,
        until: Option<f64>,
    ) {
        if let Some(until) = until {
            let all = gas.bunches();
            let slower = self.slower;
            let costs = (self.costs)
                .get_or_insert_with(|| Costs::slower(all, slower))
                .now;
            let room = (self.budget + self.more - self.picture - self.spare).max(0.1 * self.budget);
            // A round never takes more than this many pictures, however busy the card is with
            // other things: else the gas would all but stand still.
            // With a budget for 60 pictures a second it is 12. Slower ones may take more: with ten
            // million pieces 12 would be all the time there is.
            let spread = 12.0 * (self.budget / 11.5).clamp(1.0, 2.0);
            let [new, pushed] = self.pulled;
            let share = if gas.law.late() && pushed > 0.0 {
                (new / pushed).clamp(0.1, 1.0)
            } else {
                1.0
            };
            let pull = if gas.law.pull > 0.0 {
                share * costs[4]
            } else {
                0.0
            };
            let dearest = costs[1] + f64::from(all) * (costs[3] + pull + costs[5]);
            let aim = (room - costs[0]).max(dearest / spread);
            self.slots[self.next].aimed = aim + costs[0];
            self.slots[self.next].given = aim;
            let each = std::array::from_fn(|k| ((costs[k + 1] * FUEL) as u32).max(1));
            let fuel = (aim * FUEL).min(1e8) as u32;
            gas.work(&card.queue, encoder, fuel, each, until as u32, self.most);
        }
        self.slots[self.next].full = until.is_some();
        self.write(encoder, 1);
    }

    /// Sends the picture.
    pub fn end(&mut self, card: &Card, mut encoder: wgpu::CommandEncoder, gas: &Gas) {
        self.write(&mut encoder, 2);
        // In the commands that take the times AMD's driver reads those of the picture before.
        let picture = encoder.finish();
        let mut encoder = card.device.create_command_encoder(&Default::default());
        let slot = &mut self.slots[self.next];
        if let Some(set) = &slot.set {
            encoder.resolve_query_set(set, 0..3, &slot.times, 0);
        }
        encoder.copy_buffer_to_buffer(&slot.times, 0, &slot.read, 0, 24);
        encoder.copy_buffer_to_buffer(&gas.clock, 0, &slot.read, PART, 64);
        encoder.copy_buffer_to_buffer(&gas.plan, 0, &slot.read, 2 * PART, PART);
        let ready = slot.ready.clone();
        encoder.map_buffer_on_submit(&slot.read, wgpu::MapMode::Read, .., move |r| {
            // It is taken back if the program ends before the card is done.
            if r.is_ok() {
                ready.store(true, Ordering::Release);
            }
        });
        let began = Instant::now();
        slot.sent = Some((card.queue.submit([picture, encoder.finish()]), began));
        let own = self.next;
        self.next = (self.next + 1) % AHEAD;
        if self.waits {
            self.hear(card, own);
        }
    }
}
