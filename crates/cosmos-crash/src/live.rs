//! Two worlds as a player sees them: chosen, aimed at each other while time waits, and let
//! go. The clock then runs evenly, and the card does as many rounds for each picture as it
//! has time for. Films use [`Run::go`].

use crate::crash::{CLASSIC, Case, Heap, Way, Worlds, way};
use crate::handover::Beside;
use crate::outcome::{End, Outcome, Verdict, verdict};
use crate::scene::{Body, Eye, Moment, Scene, Style};
use crate::stuff::{Stuff, strength};
use crate::world::{HOUR, Piece, Recipe};
use cosmos_gas::card::Card;
use cosmos_gas::film::curve;
use cosmos_gas::gas::{Gas, Grip, Law, Quick, Solid, TICKS};
use cosmos_gas::pace::Pace;
use cosmos_gas::show::blend;
use glam::{DQuat, DVec3, UVec4, Vec4};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// Milliseconds of work for one picture, so that 60 a second are easily kept.
pub const BUDGET: f64 = 11.5;
/// On built-in graphics, where a picture alone takes some 40: a dozen pictures a second, with
/// as much time for the pieces as for the picture. With less the hit all but stands still.
pub const BUDGET_BUILT_IN: f64 = 75.0;
/// The same for so many pieces. Up to a million it is [`BUDGET`]. More of them get more time for
/// each picture, for 60 pictures a second with 3 million, 45 with 5 and 30 with 10.
pub fn budget(pieces: usize) -> f64 {
    curve(
        &[
            (1.0, BUDGET),
            (3.0, 15.3),
            (5.0, 20.5),
            (10.0, 31.0),
            (20.0, 60.0),
        ],
        pieces as f64 * 1e-6,
    )
}

/// Seconds that one picture goes on by, at most.
const LONGEST: f64 = 0.05;
/// Rounds between two sorts.
const EACH: u32 = 16;
/// How far the picture may be from where the pieces are.
const LATE: f64 = 0.03;

/// The pull of far pieces is coarser in a window than in the runs that are judged (0.5).
pub const THETA: f64 = 0.7;

/// How the pull of far pieces is summed up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    /// How coarse, piece by piece.
    pub theta: f64,
    /// Leaf by leaf instead, which is quicker (`research/notes/gas-leaf-pull.md`).
    pub quick: Option<Quick>,
}

impl From<f64> for Pull {
    fn from(theta: f64) -> Self {
        Self { theta, quick: None }
    }
}

/// How far apart two worlds begin, in distances at which they touch.
pub const APART: f64 = 2.7;
/// No faster than this, over the speed of a fall together.
pub const FASTEST: f64 = 6.0;

/// Units of time in a second if the clock runs at 1, so many units after the touch: slower
/// while most happens.
pub fn rate(since: f64) -> f64 {
    curve(
        &[
            (-20.0, 0.9),
            (-1.5, 0.6),
            (-0.3, 0.16),
            (0.0, 0.13),
            (3.0, 0.2),
            (10.0, 0.6),
            (25.0, 1.0),
            (1000.0, 1.0),
        ],
        since,
    )
}

/// How two worlds are sent at each other: from where they stand now, with this speed of the
/// smaller one as the larger sees it.
#[derive(Clone, Copy, Debug)]
pub struct Aim {
    /// The smaller one from the larger, and its speed.
    pub x: DVec3,
    pub v: DVec3,
    /// Of both together, and how far apart they are when they touch.
    pub all: f64,
    pub touch: f64,
    /// How they meet, if they do: the angle in degrees, the speed over that of a fall
    /// together, and after how long. Else after how long they are nearest.
    pub meets: Option<(f64, f64)>,
    pub before: f64,
    /// How near they come, in distances at which they touch.
    pub near: f64,
}

/// Where the smaller world stands, seen from the larger, while they are aimed.
const ASIDE: DVec3 = DVec3::new(0.94, -0.342, 0.0);

impl Aim {
    /// With an angle and a speed at the touch.
    pub fn at(angle: f64, speed: f64, worlds: &Worlds) -> Self {
        Self::apart(angle, speed, worlds, APART)
    }

    /// The same from so far away, in distances at which they touch.
    pub fn apart(angle: f64, speed: f64, worlds: &Worlds, apart: f64) -> Self {
        let case = Case {
            angle,
            speed,
            before: 200.0,
            apart,
            ..CLASSIC
        };
        let (all, touch) = (worlds.earth.mass + worlds.theia.mass, worlds.touch());
        let own = way(&case, all, touch);
        // Turned so that the smaller one stands where it always does.
        let turn = ASIDE.y.atan2(ASIDE.x) - own.x.y.atan2(own.x.x);
        let turn = glam::DQuat::from_rotation_z(turn);
        let mut aim = Self::from(turn * own.x, turn * own.v, worlds);
        // The numbers as they were asked for.
        aim.meets = Some((angle, speed));
        aim.before = own.before;
        aim
    }

    /// With a speed where the smaller one stands.
    pub fn from(x: DVec3, v: DVec3, worlds: &Worlds) -> Self {
        let (all, touch) = (worlds.earth.mass + worlds.theia.mass, worlds.touch());
        let mut own = Self {
            x,
            v,
            all,
            touch,
            meets: None,
            before: 0.0,
            near: f64::MAX,
        };
        own.follow(|_, _| {});
        own
    }

    /// Goes along their way until they touch or are past each other, and says each place
    /// of the smaller one from the larger, with the time.
    pub fn follow(&mut self, mut say: impl FnMut(DVec3, f64)) {
        let (mut x, mut v) = (self.x, self.v);
        let pull = |x: DVec3| -x * (self.all / x.length().powi(3).max(1e-9));
        let h = 2e-3 * (self.touch.powi(3) / self.all).sqrt();
        let falls = (2.0 * self.all / self.touch).sqrt();
        let mut t = 0.0;
        (self.meets, self.near, self.before) = (None, f64::MAX, 0.0);
        for k in 0..30_000 {
            if k % 20 == 0 {
                say(x, t);
            }
            let (r, old) = (x.length(), x);
            if r < self.near * self.touch {
                (self.near, self.before) = (r / self.touch, t);
            }
            v += pull(x) * (0.5 * h);
            x += v * h;
            v += pull(x) * (0.5 * h);
            t += h;
            if x.length() <= self.touch {
                // Back to where they just touch.
                let f = ((r - self.touch) / (r - x.length()).max(1e-12)).clamp(0.0, 1.0);
                let x = old + (x - old) * f;
                say(x, t);
                let turn = x.cross(v).z;
                let sine = (turn / (x.length() * v.length())).clamp(-1.0, 1.0);
                self.meets = Some((sine.asin().to_degrees(), v.length() / falls));
                self.before = t;
                self.near = 1.0;
                return;
            }
            // Past each other, and far away again.
            if x.dot(v) > 0.0 && (r > 1.2 * self.x.length() || self.near < 0.9 * r / self.touch) {
                return;
            }
        }
    }

    /// No faster than [`FASTEST`] at the touch.
    pub fn held(self, worlds: &Worlds) -> Self {
        let falls = 2.0 * self.all / self.touch;
        let most = falls * (FASTEST * FASTEST - 1.0 + self.touch / self.x.length());
        let own = self.v.length_squared();
        if own <= most {
            return self;
        }
        Self::from(self.x, self.v * (most / own).sqrt(), worlds)
    }

    pub fn way(&self) -> Way {
        Way {
            x: self.x,
            v: self.v,
            before: self.before,
        }
    }
}

/// Counts now and then what is left, beside the pictures and without holding them up.
///
/// With ten million pieces a copy is half a gigabyte. So it is first made on the card, where that
/// takes a millisecond, and then goes over to us bit by bit with the pictures after that; what is
/// done with it here is all done by a thread. Before, every copy held up the pictures for 0.2 s.
struct Count {
    held: wgpu::Buffer,
    to: wgpu::Buffer,
    /// Bytes of it that are on their way to us, while it is not all.
    at: Option<u64>,
    /// 0: nothing is on its way. 1: a copy is. 2: it is there. 3: it cannot be had.
    how: Arc<AtomicU8>,
    done: Option<Receiver<Verdict>>,
    last: Instant,
    /// Of which start of the crash the copy is.
    start: u32,
}

/// Seconds between two counts.
const COUNTS: f64 = 1.5;
/// Bytes that go over to us with one picture.
const AT_ONCE: u64 = 16 << 20;

impl Count {
    fn new(card: &Card, count: u32) -> Self {
        use wgpu::BufferUsages as U;
        let buffer = |usage| {
            card.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("count"),
                size: 48 * u64::from(count),
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            held: buffer(U::COPY_SRC | U::COPY_DST),
            to: buffer(U::MAP_READ | U::COPY_DST),
            at: None,
            how: Arc::default(),
            done: None,
            last: Instant::now(),
            start: 0,
        }
    }

    /// Whether a new copy is to be made.
    fn wants(&self) -> bool {
        self.at.is_none()
            && self.how.load(Ordering::Acquire) == 0
            && self.done.is_none()
            && self.last.elapsed().as_secs_f64() > COUNTS
    }

    fn copy(&mut self, encoder: &mut wgpu::CommandEncoder, gas: &Gas, start: u32) {
        let size = 16 * u64::from(gas.count);
        for (k, b) in [&gas.place, &gas.guess, &gas.state].into_iter().enumerate() {
            encoder.copy_buffer_to_buffer(b, 0, &self.held, k as u64 * size, size);
        }
        self.at = Some(0);
        self.start = start;
    }

    /// The next part of a copy. Whether that was the last one.
    fn goes_over(&mut self, encoder: &mut wgpu::CommandEncoder) -> bool {
        let Some(at) = self.at else {
            return false;
        };
        let some = AT_ONCE.min(self.to.size() - at);
        encoder.copy_buffer_to_buffer(&self.held, at, &self.to, at, some);
        self.at = (at + some < self.to.size()).then_some(at + some);
        self.at.is_none()
    }

    /// After the last part is sent.
    fn sent(&mut self) {
        self.last = Instant::now();
        self.how.store(1, Ordering::Release);
        let how = self.how.clone();
        self.to.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            how.store(if r.is_ok() { 2 } else { 3 }, Ordering::Release);
        });
    }

    /// Gives a copy that is there to a thread, and what a thread has counted to us.
    fn look(&mut self, first: &Arc<(Heap, Worlds)>) -> Option<Verdict> {
        let how = self.how.load(Ordering::Acquire);
        if how == 3 {
            self.how.store(0, Ordering::Release);
        } else if how == 2 && self.done.is_none() {
            let (send, get) = channel();
            let (first, to, how) = (first.clone(), self.to.clone(), self.how.clone());
            std::thread::spawn(move || {
                let all: Vec<Vec4> = (to.slice(..).get_mapped_range())
                    .map(|r| bytemuck::pod_collect_to_vec(&r))
                    .unwrap_or_default();
                to.unmap();
                how.store(0, Ordering::Release);
                let mut heap = first.0.clone();
                let n = all.len() / 3;
                for i in 0..n {
                    let state: UVec4 = bytemuck::cast(all[2 * n + i]);
                    if let Some(p) = heap.pieces.get_mut(state.z as usize) {
                        *p = Piece::from_card(all[i], all[n + i]);
                    }
                }
                let _ = send.send(verdict(&heap, &first.1));
            });
            self.done = Some(get);
        }
        match self.done.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => None,
            got => {
                self.done = None;
                got.ok()
            }
        }
    }
}

/// What is going on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Time waits. The two come to rest behind the picture: so many units of time are done.
    Aim { rested: f64 },
    /// On their way, and after.
    Crash,
}

/// Units of time that two worlds take to come to rest, and at which part of that they are made
/// as warm as they should be.
const RESTS: f64 = 3.0;
const COOLED: f64 = 0.6;
/// Rock and ice hold shear if both together have less than so many Earths. Above that it no
/// longer changes how much is left (research/notes/strength.md). Our Moon at the Earth has it all
/// the same ([`crate::handover::holds`]).
pub const STRONG: f64 = 0.7;

/// So long after the touch our Moon holds at the Earth. By then it is broken, and the rest of the
/// day takes about twice as long with strength as without.
const HOLDS: f64 = HOUR;

/// Solid matter that holds nothing yet.
const LOOSE: Solid = Solid {
    grips: [Grip::NONE; 3],
    pull: glam::Vec3::ZERO,
    fixed: 0,
    from: [0; 3],
};

pub struct Run {
    /// How many pieces both are to have together.
    pub many: usize,
    pub stuff: Stuff,
    /// What is chosen, and the two that are there.
    pub recipes: [Recipe; 2],
    pub worlds: Worlds,
    making: Option<Receiver<Worlds>>,
    made: ([Recipe; 2], Stuff),
    pub phase: Phase,
    /// They go as soon as they are at rest.
    pub goes: bool,
    cooled: bool,
    pub aim: Aim,
    /// The heap that is on the card.
    pub first: Arc<(Heap, Worlds)>,
    pub gas: Gas,
    pull: Pull,
    pub scene: Scene,
    pub eye: Eye,
    /// Whether the eye goes by itself.
    pub led: bool,
    pub style: Style,
    /// The moment that is shown, and how far the pieces are, since they were let go.
    pub time: f64,
    pub done: f64,
    /// Units of time from there to the touch.
    pub before: f64,
    /// Where the clock of the pieces began: not at 0 if a run goes on.
    pub from: f64,
    /// Seconds since it began, as seen.
    pub seconds: f64,
    /// How fast the clock is to run, and does: 1 is [`rate`].
    pub fast: f64,
    pub really: f64,
    pub paused: bool,
    /// Nothing goes on beyond this moment.
    pub ends: f64,
    drawn: f64,
    /// How much the card does for each picture.
    pub pace: Pace,
    count: Count,
    starts: u32,
    /// What is left, from a second or two ago.
    pub verdict: Option<Verdict>,
    /// How far the eye steps back when the two part.
    back: f64,
    /// Whether rock and ice hold shear. Settled when it is made.
    strong: bool,
    /// A planet near by.
    pub beside: Option<Beside>,
    /// How the two turn once they are let go, if not around the z axis as they come to rest.
    spins: Option<[DVec3; 2]>,
    rests: f64,
}

impl Run {
    /// Two worlds, aimed. `pull`: how coarse the pull of far pieces is.
    pub fn new(
        card: &Card,
        case: &Case,
        many: usize,
        stuff: Stuff,
        pull: impl Into<Pull>,
        out: wgpu::TextureFormat,
    ) -> Self {
        Self::made_of(card, case, many, stuff, pull.into(), out, false)
    }

    /// The same, `strong`: rock and ice that are solid hold shear.
    fn made_of(
        card: &Card,
        case: &Case,
        many: usize,
        stuff: Stuff,
        pull: Pull,
        out: wgpu::TextureFormat,
        strong: bool,
    ) -> Self {
        let worlds = Worlds::of(&case.worlds, many, stuff);
        // Every pair of worlds has nearly as many pieces.
        let room = (many + many / 100 + 256).next_multiple_of(256);
        let heap = worlds.aside();
        let law = Law {
            theta: pull.theta as f32,
            quick: pull.quick,
            solid: strong.then_some(LOOSE),
            ..heap.law()
        };
        let mut gas = Gas::with_tables(card, &heap.filled(room), law, Stuff::Tables.tables().0);
        // Large worlds come to rest as they do without strength.
        gas.holds(case.worlds[0].mass + case.worlds[1].mass < STRONG);
        let scene = Scene::new(card, out, room);
        let count = Count::new(card, gas.count);
        let mut own = Self {
            many,
            stuff,
            recipes: case.worlds,
            made: (case.worlds, stuff),
            making: None,
            phase: Phase::Aim { rested: 0.0 },
            goes: false,
            cooled: false,
            aim: Aim::at(case.angle, case.speed, &worlds),
            first: Arc::new((heap, worlds.clone())),
            worlds,
            gas,
            pull,
            scene,
            eye: Eye::default(),
            led: true,
            style: Style::fitting(card),
            time: 0.0,
            done: 0.0,
            before: 0.0,
            from: 0.0,
            seconds: 0.0,
            fast: 1.0,
            really: 1.0,
            paused: false,
            ends: f64::INFINITY,
            drawn: 0.0,
            pace: Pace::new(
                card,
                match card.is_built_in() {
                    true => BUDGET_BUILT_IN,
                    false => budget(many),
                },
            ),
            count,
            starts: 0,
            verdict: None,
            back: 1.0,
            strong,
            beside: None,
            spins: None,
            rests: RESTS,
        };
        own.lay(card, 0.0);
        own
    }

    /// Lengths of this pair over those of the classic one.
    pub fn size(&self) -> f64 {
        self.worlds.touch() / 1.54
    }

    /// Puts the pieces of `heap` on the card, with other laws.
    fn put(&mut self, card: &Card, heap: Heap, law: Law) {
        self.gas.mass = heap.one as f32;
        self.gas.set(&card.queue, law);
        self.pace.again(card);
        self.gas.fill(card, &heap.filled(self.gas.count as usize));
        self.first = Arc::new((heap, self.worlds.clone()));
        (self.done, self.from) = (0.0, 0.0);
        self.starts += 1;
        self.verdict = None;
    }

    /// While the two come to rest they hold no shear and nothing is near.
    fn law(&self, heap: &Heap) -> Law {
        Law {
            theta: self.pull.theta as f32,
            quick: self.pull.quick,
            solid: self.strong.then_some(LOOSE),
            ..heap.law()
        }
    }

    /// Whether only the smaller one has strength: our Moon at the Earth.
    fn one_holds(&self) -> bool {
        self.strong && self.recipes[0].mass + self.recipes[1].mass >= STRONG
    }

    /// The planet near by goes on to where it is at `time` after the start, and a Moon that is
    /// in pieces has no strength any more.
    fn go_round(&mut self, card: &Card, time: f64) {
        if self.phase == Phase::Crash && self.one_holds() && time > self.before + HOLDS {
            self.gas.holds(false);
        }
        if let Some(b) = self.beside.filter(|_| self.phase == Phase::Crash) {
            let law = Law {
                near: Some(b.near(time)),
                ..self.gas.law
            };
            self.gas.set(&card.queue, law);
        }
    }

    /// What hangs together in bodies of at least `least` pieces, of `heap` at `time`.
    pub fn outcome(beside: Option<Beside>, heap: &Heap, time: f64, least: usize) -> Outcome {
        let Some(b) = beside else {
            return Outcome::of(heap, least);
        };
        let at = b.at(time);
        Outcome::within(heap, least, |mass, x| b.leaves(mass, x, at))
    }

    /// The two worlds side by side, to come to rest or at rest already.
    fn lay(&mut self, card: &Card, rested: f64) {
        let heap = self.worlds.aside();
        let law = self.worlds.calming(self.law(&heap));
        self.scene.begin(card, &heap, &self.worlds_recipes());
        self.put(card, heap, law);
        self.phase = Phase::Aim { rested };
        self.cooled = rested > 0.0;
        self.goes = false;
        (self.time, self.seconds, self.led) = (0.0, 0.0, true);
        self.back = 1.0;
        self.place_bodies(card);
    }

    fn worlds_recipes(&self) -> [Recipe; 2] {
        [self.worlds.earth.recipe, self.worlds.theia.recipe]
    }

    /// Where the two stand while they are aimed.
    pub fn stand(&self) -> [DVec3; 2] {
        self.worlds.start(&self.aim.way()).map(|s| s.0)
    }

    fn place_bodies(&self, card: &Card) {
        let start = self.worlds.start(&self.aim.way());
        let both = [&self.worlds.earth, &self.worlds.theia];
        let spin = |k: usize| {
            let axis = self.spins.map_or(DVec3::Z, |s| s[k].normalize_or(DVec3::Z));
            axis * both[k].spin()
        };
        let body = |k: usize| Body {
            x: start[k].0,
            radius: both[k].radius,
            v: start[k].1,
            spin: spin(k),
        };
        self.scene.bodies(card, &[body(0), body(1)]);
    }

    /// Other worlds. They are made beside the pictures.
    fn make(&mut self) {
        if self.recipes.iter().any(|r| r.ice > 0.0) {
            self.stuff = Stuff::Tables;
        }
        if self.making.is_some() || self.made == (self.recipes, self.stuff) {
            return;
        }
        self.made = (self.recipes, self.stuff);
        let (recipes, many, stuff) = (self.recipes, self.many, self.stuff);
        let (send, get) = channel();
        std::thread::spawn(move || {
            // The larger one first.
            let recipes = if recipes[0].mass >= recipes[1].mass {
                recipes
            } else {
                [recipes[1], recipes[0]]
            };
            let _ = send.send(Worlds::of(&recipes, many, stuff));
        });
        self.making = Some(get);
    }

    /// Whether worlds are being made or still come to rest.
    pub fn waits(&self) -> bool {
        self.making.is_some()
            || self.made != (self.recipes, self.stuff)
            || matches!(self.phase, Phase::Aim { rested } if rested < self.rests)
    }

    /// Back to aiming, with the same two worlds.
    pub fn again(&mut self, card: &Card) {
        if self.phase == Phase::Crash {
            self.lay(card, self.rests);
        }
    }

    /// A pair with an angle and a speed.
    pub fn to(&mut self, card: &Card, case: &Case) {
        self.recipes = case.worlds;
        self.again(card);
        self.make();
        self.aim = Aim::at(case.angle, case.speed, &self.worlds);
        self.place_bodies(card);
    }

    pub fn set_aim(&mut self, card: &Card, aim: Aim) {
        self.aim = aim;
        self.place_bodies(card);
    }

    /// Lets them go, as soon as they are at rest.
    pub fn let_go(&mut self) {
        if self.phase != Phase::Crash {
            self.goes = true;
            self.paused = false;
        }
    }

    /// The two have come to rest: they stay as they are now.
    fn at_rest(&mut self, card: &Card) {
        let mut heap = self.first.0.clone();
        self.worlds.cooled(&mut heap, &self.gas.now(card));
        self.worlds.rested(&heap);
    }

    /// On their way.
    fn start(&mut self, card: &Card) {
        let way = self.aim.way();
        let [(p, v), (q, w)] = self.worlds.start(&way);
        let [a, b] = &self.worlds.heaps;
        // They came to rest turning around the z axis.
        let turned = |k: usize, heap: &Heap| {
            let world = [&self.worlds.earth, &self.worlds.theia][k];
            match self.spins.map(|s| s[k]).filter(|s| *s != DVec3::ZERO) {
                None => heap.clone(),
                Some(s) => {
                    let axis = s.normalize();
                    let turn = axis * world.turn_of(world.spin()) * (heap.total() / world.mass);
                    heap.turned(DQuat::from_rotation_arc(DVec3::Z, axis), turn)
                }
            }
        };
        let heap = turned(0, a).moved(p, v).with(&turned(1, b).moved(q, w));
        if self.spins.is_some() {
            // Their ground lies otherwise now than where they came to rest.
            self.scene.turned(card, &heap);
        }
        let mut solid = self.strong.then(strength);
        self.gas.holds(true);
        if let Some(solid) = solid.as_mut().filter(|_| self.one_holds()) {
            // Only the smaller one. With a strong Earth its outline was drawn with lumps, though
            // its pieces lie as evenly; and as a liquid it all but keeps its shape too.
            solid.from = heap.first_of_theia();
        }
        let law = Law {
            solid,
            near: self.beside.map(|b| b.near(0.0)),
            ..self.law(&heap)
        };
        self.put(card, heap, law);
        self.place_bodies(card);
        self.phase = Phase::Crash;
        self.goes = false;
        self.before = way.before;
        (self.time, self.seconds) = (0.0, 0.0);
        self.really = self.fast;
    }

    /// The two of a blow, at rest and on their way: for a thread of its own, since it takes
    /// a second or two. `each`: rounds for the card in one piece while they come to rest.
    pub fn of_blow(
        card: &Card,
        blow: &crate::handover::Blow,
        many: usize,
        out: wgpu::TextureFormat,
        each: u32,
    ) -> Self {
        let strong = crate::handover::holds(&blow.bodies);
        Self::of_blow_as(card, blow, many, out, each, strong)
    }

    /// Everything that [`Self::of_blow`] has the driver compile, once and for nothing: later the
    /// driver knows it. The first time of a program that is most of the wait.
    pub fn ahead(card: &Card, out: wgpu::TextureFormat) {
        // With strength first: the Moon at the Earth has it.
        for strong in [true, false] {
            let mut own = Self::made_of(
                card,
                &CLASSIC,
                2_000,
                Stuff::Tables,
                THETA.into(),
                out,
                strong,
            );
            own.scene.ready(card, own.style.cells);
            own.settle(card, 1);
        }
    }

    /// The same, with strength or without whatever the two are.
    pub fn of_blow_as(
        card: &Card,
        blow: &crate::handover::Blow,
        many: usize,
        out: wgpu::TextureFormat,
        each: u32,
        strong: bool,
    ) -> Self {
        let case = Case {
            worlds: blow.recipes,
            ..CLASSIC
        };
        let mut own = Self::made_of(card, &case, many, Stuff::Tables, THETA.into(), out, strong);
        own.beside = blow.beside;
        own.spins = Some(blow.spins()).filter(|s| *s != [DVec3::ZERO; 2]);
        own.scene.ready(card, own.style.cells);
        own.aim = blow.aim(own.worlds.touch());
        while own.phase != Phase::Crash {
            own.goes = true;
            own.settle(card, each);
        }
        own.led = false;
        own
    }

    /// Two that have come to rest and wait: for checks. `rests`: other than usual.
    pub fn at_rest_now(
        card: &Card,
        worlds: [Recipe; 2],
        many: usize,
        out: wgpu::TextureFormat,
        rests: Option<f64>,
    ) -> Self {
        let case = Case { worlds, ..CLASSIC };
        let mut own = Self::new(card, &case, many, Stuff::Tables, THETA, out);
        own.rests = rests.unwrap_or(own.rests);
        while own.waits() {
            own.settle(card, 16);
        }
        own
    }

    /// Everything up to the start at once, for films and checks without a window.
    pub fn start_now(&mut self, card: &Card) {
        // Windows takes a card for dead that is at one thing for over two seconds.
        let each = (16_000_000 / self.gas.count.max(1)).clamp(2, 16);
        while self.phase != Phase::Crash {
            self.goes = true;
            self.settle(card, each);
        }
    }

    /// Off at once, as the two were made and before they came to rest, `apart` times the distance
    /// at which they touch: for measurements of how fast it all goes.
    pub fn start_unrested(&mut self, card: &Card, apart: f64) {
        let (angle, speed) = self.aim.meets.unwrap_or((45.0, 1.0));
        self.aim = Aim::apart(angle, speed, &self.worlds, apart);
        self.start(card);
    }

    /// `rounds` more for the two that come to rest, by themselves on the card.
    fn settle(&mut self, card: &Card, rounds: u32) {
        self.gas.go(card, rounds);
        let clock = card.read(&[&self.gas.clock]);
        let clock: &[u32] = bytemuck::cast_slice(&clock[0]);
        let now = self.gas.time(clock[0]);
        self.rests(card, now);
    }

    /// What comes next while the two come to rest, `now` by the clock of the pieces.
    fn rests(&mut self, card: &Card, now: f64) {
        let Phase::Aim { rested } = &mut self.phase else {
            return;
        };
        let (rests, cooled) = (self.rests, COOLED * self.rests);
        if *rested < rests {
            let base = if self.cooled { cooled } else { 0.0 };
            *rested = base + now;
            if !self.cooled && *rested >= cooled {
                self.cooled = true;
                let mut heap = self.first.0.clone();
                self.worlds.cooled(&mut heap, &self.gas.now(card));
                let law = self.gas.law;
                self.put(card, heap, law);
            } else if *rested >= rests {
                self.at_rest(card);
            }
        }
        let done = matches!(self.phase, Phase::Aim { rested } if rested >= rests);
        if done && self.goes && self.making.is_none() && self.made == (self.recipes, self.stuff) {
            self.start(card);
        }
    }

    /// Where the pieces are now, and the moment.
    pub fn state(&self, card: &Card) -> (Heap, f64) {
        let mut heap = self.first.0.clone();
        heap.take(card, &self.gas);
        (heap, self.done)
    }

    /// Goes on from a state that was kept at `time` after the start of the same case.
    pub fn go_on(&mut self, card: &Card, state: &Heap, time: f64) {
        self.gas.fill(card, &state.filled(self.gas.count as usize));
        (self.time, self.done, self.from) = (time, time, time);
    }

    /// Whether the picture and the pieces have come to [`Self::ends`].
    pub fn is_over(&self) -> bool {
        self.time >= self.ends - 1e-9 && self.done >= self.ends - LATE
    }

    /// Milliseconds that the card needed for the pieces and for the picture, two pictures ago.
    pub fn works(&self) -> [f64; 2] {
        [self.pace.last.gas, self.pace.last.picture]
    }

    /// A line on how the work for a picture is chosen. For measurements.
    pub fn paces(&self) -> String {
        let p = &self.pace;
        let costs = p.costs.as_ref().map(|c| c.now);
        format!(
            "gas {:.2} aimed {:.2} spare {:.2} picture {:.2} rounds {} fuel {} bunches {:?} gain {:.0} costs {costs:.4?}",
            p.last.gas,
            p.last.aimed,
            p.spare,
            p.picture,
            p.last.rounds,
            p.last.fuel,
            p.last.bunches,
            p.gain
        )
    }

    /// Units of time since the two touched.
    pub fn touched(&self) -> f64 {
        self.time - self.before
    }

    /// On to a moment, however long it takes. The pieces stop a little after it.
    pub fn go(&mut self, card: &Card, time: f64) -> u32 {
        let mut rounds = 0;
        let mut last = 0.0;
        while self.done < time {
            // No work of more than a second for the card at once.
            let each = match self.gas.count {
                0..=220_000 => EACH,
                220_001..=5_000_000 => 4,
                _ => 2,
            };
            // As it is in the middle of what comes.
            self.go_round(card, self.done + 0.5 * last);
            let before = self.done;
            rounds += self.gas.until(card, self.done - self.from, each);
            let clock = card.read(&[&self.gas.clock]);
            let clock: &[u32] = bytemuck::cast_slice(&clock[0]);
            self.done = self.from + self.gas.time(clock[0]);
            last = self.done - before;
        }
        self.time = time;
        rounds
    }

    /// The moment for [`Scene::picture`] of a film, `since` the last one.
    pub fn moment(&self, since: f64) -> Moment {
        Moment {
            time: self.time - self.from,
            since,
            aside: None,
        }
    }

    /// Where the eye goes by itself.
    fn lead(&mut self, dt: f64) {
        let size = self.size();
        let own = Eye::default();
        if self.phase != Phase::Crash {
            // Both, and the way between them, from high enough to aim.
            let [a, b] = self.stand();
            let (r, s) = (self.worlds.earth.radius, self.worlds.theia.radius);
            let d = (b - a).normalize_or(DVec3::X);
            let (left, right) = (a - d * r, b + d * s);
            let wish = Eye {
                to: (left + right) * 0.5,
                far: 1.35 * (right - left).length().max(3.0 * r),
                round: -90.0,
                above: 52.0,
                ..own
            };
            self.eye = near(
                &self.eye,
                &wish,
                if self.seconds < 0.1 { 1.0 } else { 4.0 * dt },
            );
            return;
        }
        let since = self.touched();
        let cut = self.style.cut;
        let whole = [
            (-20.0, 9.0),
            (-3.0, 8.0),
            (0.0, 6.0),
            (1.5, 6.6),
            (7.0, 9.0),
            (20.0, 11.0),
            (45.0, 12.0),
            (1000.0, 12.0),
        ];
        let open = [
            (-20.0, 9.0),
            (0.0, 6.0),
            (7.0, 8.0),
            (45.0, 7.0),
            (1000.0, 7.0),
        ];
        let parted = self.verdict.as_ref().map_or(1.0, |v| match v.end {
            End::Merged => 1.0,
            End::FlewOn => 1.9,
            End::BlownApart => 1.7,
        });
        self.back += (parted - self.back) * (0.25 * dt).min(1.0);
        // The largest body, softly; not while the two still are two.
        let to = self
            .verdict
            .as_ref()
            .and_then(|v| v.outcome.rests.first())
            .filter(|_| since > 3.0)
            .map_or(DVec3::ZERO, |r| r.x);
        let to = if to.length() < 12.0 * size {
            to
        } else {
            DVec3::ZERO
        };
        let wish = Eye {
            to,
            far: size * self.back * curve(if cut { &open[..] } else { &whole }, since),
            round: if cut {
                -90.0
            } else {
                -78.0 + 0.3 * self.seconds
            },
            above: if cut { 78.0 } else { 30.0 },
            ..own
        };
        self.eye = near(&self.eye, &wish, 0.9 * dt);
    }

    /// One picture, `dt` seconds after the last one. Comes back when it is sent.
    /// `then` may add to the picture, and gets the encoder before it is sent.
    pub fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        self.frame_after(card, dt, out, size, |_| {}, then);
    }

    /// The same with something that goes to the card `first`, as the globes for
    /// [`crate::scene::Inside`].
    #[allow(clippy::too_many_arguments)]
    pub fn frame_after(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        first: impl FnOnce(&mut wgpu::CommandEncoder),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        // A longer wait is not made up for, but slow graphics have no shorter one.
        let dt = dt.min(LONGEST.max(1.4e-3 * self.pace.budget));
        // Worlds that are ready.
        if let Some(get) = &self.making {
            match get.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(worlds) => {
                    self.making = None;
                    let (angle, speed) = self.aim.meets.unwrap_or((45.0, 1.0));
                    let goes = self.goes;
                    self.worlds = worlds;
                    self.aim = Aim::at(angle, speed, &self.worlds);
                    let eye = self.eye;
                    self.lay(card, 0.0);
                    (self.eye, self.goes) = (eye, goes);
                }
                Err(TryRecvError::Disconnected) => self.making = None,
            }
        }
        if self.phase != Phase::Crash {
            self.make();
        }
        let crash = self.phase == Phase::Crash;
        let rate = rate(self.touched());
        let mut encoder = self.pace.begin(card);
        let tick = f64::from(self.gas.law.longest) / f64::from(TICKS);
        self.done = self.from + f64::from(self.pace.ticks) * tick;
        let before = self.time;
        let mut until = None;
        if !crash {
            let rests = matches!(self.phase, Phase::Aim { rested } if rested < self.rests);
            until = rests.then_some(4.0 * self.rests / tick);
        } else if !self.paused {
            let next = (self.time + dt * self.fast * rate).min(self.ends);
            // The clock slows down gently when the card cannot follow.
            let soon = self.from + (self.pace.soon() + self.pace.gain) * tick;
            let behind = next - soon;
            self.time = if behind > LATE {
                (next - 0.25 * (behind - LATE)).min(soon + 1.4 * LATE)
            } else {
                next
            }
            .max(before);
            let really = (self.time - before) / dt.max(1e-4) / rate;
            blend(&mut self.really, really, 0.05);
            until = Some((next - self.from).max(0.0) / tick);
        }
        // What is heard of the card is two pictures old.
        let middle = self.pace.soon() + 0.5 * self.pace.gain;
        self.go_round(card, self.from + middle * tick);
        if self.led {
            self.lead(dt);
        }
        if !self.paused {
            self.seconds += dt;
        }
        self.pace.gas(card, &mut encoder, &self.gas, until);
        let moment = if crash {
            self.moment(self.time - self.drawn)
        } else {
            let [a, b] = self.stand();
            let rest = DVec3::X * self.worlds.rest;
            Moment {
                time: 0.0,
                since: 0.0,
                aside: Some([a + rest, b - rest]),
            }
        };
        self.drawn = self.time;
        first(&mut encoder);
        self.scene.picture(
            card,
            &mut encoder,
            &self.gas,
            &moment,
            &self.eye,
            &self.style,
            out,
            size,
        );
        then(&mut encoder);
        if crash && self.count.wants() {
            self.count.copy(&mut encoder, &self.gas, self.starts);
        }
        let counts = self.count.goes_over(&mut encoder);
        self.pace.end(card, encoder, &self.gas);
        if counts {
            self.count.sent();
        }
        let start = self.count.start;
        if let Some(t) = self.count.look(&self.first)
            && start == self.starts
            && self.touched() > 0.5
        {
            self.verdict = Some(t);
        }
        if !crash {
            self.rests(card, self.done);
        }
    }
}

/// A part of the way from one eye to another.
fn near(from: &Eye, to: &Eye, part: f64) -> Eye {
    let f = part.clamp(0.0, 1.0);
    let mix = |a: f64, b: f64| a + (b - a) * f;
    // The short way round.
    let turn = (to.round - from.round + 180.0).rem_euclid(360.0) - 180.0;
    Eye {
        to: from.to + (to.to - from.to) * f,
        far: from.far * (to.far / from.far).powf(f),
        round: from.round + turn * f,
        above: mix(from.above, to.above),
        aside: (mix(from.aside.0, to.aside.0), mix(from.aside.1, to.aside.1)),
        open: mix(from.open, to.open),
        tilt: mix(from.tilt, to.tilt),
        exact: None,
    }
}
