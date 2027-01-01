//! A run of the belt that can be saved, replayed and gone back in (ADR-052).
//!
//! [`Run`] steps a belt, on the card or here ([`Stepper`]), and keeps its
//! record ([`cosmos_core::belt_run`]) in step with it. It is the only way a
//! belt is stepped or changed, so the record holds what really happened.
//!
//! **Where a run is** is a [`Place`] in its record: a tick, and how many of the
//! record's events have happened. At the end of the record it is live, and what
//! it does is added. Before the end it does again what the record says. A file
//! that was opened is a run at the beginning of its record, and a player who
//! goes back is at some place in the middle. Only [`Run::act`], something new,
//! drops what came later.
//!
//! **Going back** starts from the nearest moment that was kept, and steps from
//! there. Which moments are kept changes how long that takes, and nothing else:
//! the numbers do not depend on how steps are put together.
//!
//! **In a run of version 2** ([`crate::whole`]) the player may do something in the
//! middle of a step ([`Run::act_at`]). The step ends there and the next one begins. No
//! moment is ever kept at such a place but one that has the deed behind it: a run that
//! goes back and does not do it again must not have the cut in its step either.
//!
//! Nothing here reads a clock but to say when enough planets have been stepped
//! for one frame. That too only moves the pauses between batches.

use crate::belt::{AU, Asteroid, Heavies, JUPITER, Moment, Push, SATURN, Turn, ellipse, made_up};
use crate::moons::{Ended, Fate, Moon};
use cosmos_core::belt_run::{
    Body, Deed, Event, Last, Look, MAX_TICK, NEAREST, Record, Start, hash_bodies, hash_whole,
};
use cosmos_core::replay::Receipt;
use cosmos_core::run4::End;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- the start

/// Jupiter's mean longitude at the start of the made-up belt.
pub const JUPITER_AT: f64 = 0.6;
/// Asteroids that are made together. Part of what a start means: asteroid `i`
/// is number `i % BLOCK` of block `i / BLOCK`.
pub const BLOCK: usize = 1_000_000;

/// The made-up planets.
pub fn planets() -> Vec<Moon> {
    let planet = |id, gm: f64, a: f64, e, angles| {
        let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
        Moon { id, gm, r, v }
    };
    let jupiter = [0.0228, 1.75, 0.257, JUPITER_AT];
    vec![
        planet(0, JUPITER, 5.2029, 0.0484, jupiter),
        planet(1, SATURN, 9.537, 0.054, [0.0434, 1.98, 1.616, 3.2]),
    ]
}

/// The made-up belt of `asteroids`. Its hash is still to be found.
pub fn start(seed: u64, asteroids: u64) -> Start {
    Start {
        whole: false,
        seed,
        asteroids,
        jupiter: JUPITER_AT,
        catalogue: None,
        date: None,
        bodies: planets().iter().map(body).collect(),
        hash: 0,
    }
}

/// How many blocks `start` has.
pub fn blocks(start: &Start) -> u64 {
    start.asteroids.div_ceil(BLOCK as u64)
}

/// The asteroids of block `k` of `start`.
pub fn block(start: &Start, k: u64) -> Vec<Asteroid> {
    let h = heavies(start);
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    let some = (start.asteroids - k * BLOCK as u64).min(BLOCK as u64) as usize;
    // Another seed is another belt: all its blocks are.
    let number = start.seed.wrapping_mul((1 << 32) + 1).wrapping_add(k);
    made_up(number, some, start.jupiter)
        .into_iter()
        .map(|(r, v, kind)| Asteroid::new(r, v, &now).of_kind(kind))
        .collect()
}

/// The bodies of `start`.
pub fn heavies(start: &Start) -> Heavies {
    match start.whole {
        true => Heavies::of_all(start.bodies.clone()),
        false => Heavies::new(start.bodies.iter().map(moon).collect()),
    }
}

/// Hash of all that has mass.
pub fn hash_of(h: &Heavies) -> u64 {
    match h.all() {
        Some(all) => hash_whole(all.sun, all.sun_radius, &all.list),
        None => hash_bodies(h.moons.list.iter().map(body)),
    }
}

pub fn moon(b: &Body) -> Moon {
    let Body { id, gm, r, v, .. } = *b;
    Moon { id, gm, r, v }
}

/// As a body of a run of version 1, which has no size.
pub fn body(m: &Moon) -> Body {
    let Moon { id, gm, r, v } = *m;
    Body {
        id,
        look: Look::NONE,
        gm,
        radius: 0.0,
        r,
        v,
    }
}

fn deed_of(e: &Ended) -> Deed {
    let how = match e.fate {
        Fate::Merged { into } => End::Merged { into },
        Fate::HitPlanet => End::HitPlanet,
        Fate::Escaped => End::Escaped,
    };
    Deed::Ended { id: e.id, how }
}

/// Do `deed` to the bodies of `h`, and say what becomes of the asteroids. Refused, and
/// nothing changed, if there is no such body or if two would be so close that they circle
/// each other in no time.
pub fn change(h: &mut Heavies, deed: &Deed) -> Result<Turn, &'static str> {
    if h.whole.is_some() {
        return h.change_whole(deed);
    }
    let was = h.moons.list.clone();
    change_giants(h, deed)?;
    let find = |m: &Moon| h.moons.list.iter().position(|x| x.id == m.id);
    Ok(Turn {
        slots: was.iter().map(find).collect(),
        push: Push::NONE,
    })
}

fn change_giants(h: &mut Heavies, deed: &Deed) -> Result<(), &'static str> {
    const GONE: &str = "there is no such body";
    let list = &mut h.moons.list;
    let at = |list: &[Moon], id| list.iter().position(|m| m.id == id).ok_or(GONE);
    let near = |list: &[Moon], new: &Moon| {
        let close = |m: &&Moon| m.id != new.id && (m.r - new.r).norm() < NEAREST;
        match list.iter().find(close) {
            Some(_) => Err("it would be too close to another body"),
            None => Ok(()),
        }
    };
    match *deed {
        Deed::Add(ref b) => {
            near(list, &moon(b))?;
            list.push(moon(b));
        }
        Deed::Move { id, r, v } => {
            let k = at(list, id)?;
            let new = Moon { r, v, ..list[k] };
            near(list, &new)?;
            list[k] = new;
        }
        Deed::Mass { id, after, .. } => {
            let k = at(list, id)?;
            // The heavier it is, the faster what is near goes round it.
            let new = Moon {
                gm: after,
                ..list[k]
            };
            near(list, &new)?;
            list[k] = new;
        }
        Deed::Remove { id } => {
            let k = at(list, id)?;
            list.remove(k);
        }
        Deed::Look { .. } => return Err("in this run nothing has a look"),
        Deed::Remnant { .. } => return Err("in this run nothing breaks"),
        // It has happened by itself.
        Deed::Ended { .. } => {}
    }
    Ok(())
}

// ---------------------------------------------------------------- what comes next

/// Where a run is in its record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub tick: u64,
    /// Steps since the start.
    pub steps: u64,
    /// How many of the record's events have happened.
    pub events: usize,
    /// The last step was cut short, for what the player did or does here.
    pub cut: bool,
}

impl Place {
    fn order(&self) -> (u64, usize) {
        (self.steps, self.events)
    }
}

/// How far to go: to the last step that ends at `tick` or before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Goal {
    pub tick: u64,
    /// Also do what the player did at `tick` itself. Otherwise this is the
    /// moment just before it.
    pub all: bool,
}

impl Goal {
    /// To the end of the record, or on and on if that is reached.
    pub const ON: Self = Self {
        tick: MAX_TICK,
        all: true,
    };

    /// Just before what happens at `tick`.
    pub fn before(tick: u64) -> Self {
        Self { tick, all: false }
    }

    fn allows(&self, e: &Event) -> bool {
        e.tick < self.tick || e.tick == self.tick && (self.all || !e.deed.is_change())
    }
}

/// The next steps.
struct Plan {
    steps: usize,
    /// The tick at which something is done that a step has to end at.
    until: Option<u64>,
    /// Whether the last of them does, if there are any.
    cut: Option<bool>,
    /// Time left after them, and how far into the next one that is.
    left: f64,
    tau: f64,
    /// An event comes next, and then there may be more to do.
    more: bool,
    /// The goal, or the end of the record, is reached.
    reached: bool,
    /// The bodies cannot be stepped any further.
    stuck: bool,
}

/// What a player reads when bodies have come so close that the processor cannot
/// follow them ([`Went::stuck`]), or when a file wants it to.
pub const TOO_CLOSE: &str = "Two bodies are so close to each other that they cannot be followed \
                             any further, so the run ends here";

const ASTRAY: &str = "The run does not go as its record says, so it has been stopped. The record \
                      was made by another version, or the file is not what it was";

/// Longest time to step the planets ahead for one batch.
const PATIENCE: Duration = Duration::from_millis(8);

/// What to do next from `at`: at most `most` steps, for at most `time`.
fn plan(
    h: &Heavies,
    at: Place,
    record: &Record,
    goal: Goal,
    time: Option<f64>,
    most: usize,
) -> Result<Plan, String> {
    let begun = Instant::now();
    let whole = record.is_whole();
    let rest = &record.events()[at.events..];
    let behind = !rest.is_empty() || at.tick < record.end();
    // A step must end at the next event, and at the end of the record. In a run of version
    // 2 something that happens by itself may do so in the middle of one, and one is cut
    // short for what the player does.
    let next = rest.iter().find(|e| !whole || e.deed.is_change());
    let post = behind.then(|| next.map_or(record.end(), |e| e.tick));
    let stop = post.map_or(goal.tick, |p| p.min(goal.tick));
    let mut h = h.clone();
    let until = next.filter(|e| whole && goal.allows(e)).map(|e| e.tick);
    h.until(until);
    let must = !whole || next.is_none() || until.is_some();
    let mut left = time.unwrap_or(0.0);
    let mut steps = 0;
    let (mut reached, mut stuck) = (false, false);
    let mut cut = None;
    let mut dt;
    loop {
        dt = h.dt();
        let after = h.tick + h.stride();
        if h.tick >= stop || after > stop {
            if h.tick != stop && post == Some(stop) && must {
                return Err(ASTRAY.into());
            }
            reached = true;
            break;
        }
        let late = steps > 0 && begun.elapsed() > PATIENCE;
        if steps >= most || time.is_some() && left < dt || late {
            break;
        }
        if whole {
            // Bodies close to each other take long to follow. Then the rest of the step is
            // for the next call.
            let (known, ends) = h.reach(dt, begun + PATIENCE);
            if known < dt && !ends {
                break;
            }
        }
        cut = Some(h.is_cut());
        h.step();
        if h.moons.stuck {
            if behind {
                return Err(TOO_CLOSE.into());
            }
            stuck = true;
            break;
        }
        left -= if time.is_some() { dt } else { 0.0 };
        steps += 1;
    }
    let more = reached && next.is_some_and(|e| e.tick == h.tick && goal.allows(e));
    Ok(Plan {
        steps,
        until,
        cut,
        left,
        tau: h.reach(left.min(dt), begun + PATIENCE).0,
        more,
        reached: reached && !more,
        stuck,
    })
}

// ---------------------------------------------------------------- a run

/// A belt that can be stepped and changed.
pub trait Stepper {
    /// A moment of it that it can go back to.
    type Kept;

    fn heavies(&self) -> &Heavies;
    /// A step ends at this tick at the latest: [`crate::whole::Whole::until`].
    fn until(&mut self, tick: Option<u64>);
    /// Take `steps` steps, and draw what is `tau` after the last if that is
    /// wanted. Returns the bodies that ended, each with the tick.
    fn advance(&mut self, steps: usize, tau: Option<f64>) -> Vec<(u64, Ended)>;
    /// Do what [`change`] has allowed.
    fn change(&mut self, deed: &Deed);
    /// Keep the present moment, in the room of `old` if there is one. `None` if
    /// there is no room.
    fn keep(&mut self, old: Option<Self::Kept>) -> Option<Self::Kept>;
    fn go_to(&mut self, moment: &Self::Kept);
    /// Moments were dropped for good: hand their room to whoever needs it.
    fn give_back(&mut self) {}
    /// Of all asteroids.
    fn hash(&self) -> u64;
}

/// The bodies alone, to try a record.
impl Stepper for Heavies {
    type Kept = Heavies;

    fn heavies(&self) -> &Heavies {
        self
    }

    fn until(&mut self, tick: Option<u64>) {
        Heavies::until(self, tick);
    }

    fn advance(&mut self, steps: usize, _: Option<f64>) -> Vec<(u64, Ended)> {
        (0..steps)
            .flat_map(|_| self.step_in_place().ended)
            .collect()
    }

    fn change(&mut self, deed: &Deed) {
        change(self, deed).expect("an allowed change");
    }

    fn keep(&mut self, _: Option<Heavies>) -> Option<Heavies> {
        Some(self.clone())
    }

    fn go_to(&mut self, moment: &Heavies) {
        self.clone_from(moment);
    }

    fn hash(&self) -> u64 {
        0
    }
}

/// A run at some place in its record, without its asteroids: [`Run::mark`].
#[derive(Clone, Debug)]
pub struct Mark {
    pub record: Record,
    pub place: Place,
    last: Option<Last>,
}

impl Mark {
    pub fn goal(&self) -> Goal {
        Goal {
            tick: self.place.tick,
            all: true,
        }
    }
}

struct Keep<M> {
    place: Place,
    /// Taken just before the player did something: where they go back to.
    thrown: bool,
    moment: M,
}

/// What a call of [`Run::go`] came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Went {
    /// Time that was not enough for another step, or that there were not enough
    /// steps for.
    pub left: f64,
    pub reached: bool,
    /// The run is live, and it ends here: [`TOO_CLOSE`]. That follows from the
    /// run alone. It can still be saved, gone back in, and changed.
    pub stuck: bool,
    /// What happened on the way, in order.
    pub deeds: Vec<Deed>,
}

/// A moment is kept when going to here from the last one would take this many
/// asteroid-steps: a quarter of a second on an RTX 5060 Ti, or most of one if a
/// star has passed. A tenth of it is enough just before the player does
/// something.
const APART: u64 = 4_000_000_000;
/// In a system without asteroids a step counts as so many of them, for the bodies: a moment
/// is kept every 500 steps, which is at most 90 years.
const OWN_STEP: u64 = APART / 500;
/// How much longer such a moment is kept than others.
const THROWN_WEIGHT: u64 = 8;

pub struct Run<B: Stepper> {
    belt: B,
    record: Record,
    place: Place,
    /// Hashes of the end of the record, once they are known.
    last: Option<Last>,
    /// Where this program runs, for what is recorded from now on.
    here: Receipt,
    /// In order of place. The first is the start.
    keeps: Vec<Keep<B::Kept>>,
    /// Room of moments that are no longer wanted.
    spare: Vec<B::Kept>,
    most_keeps: usize,
    /// [`APART`], or closer in a test.
    apart: u64,
    /// Where the bodies could not be stepped any further, so as not to try the
    /// same again every frame.
    stuck: Option<Place>,
    halted: Option<String>,
}

impl<B: Stepper> Run<B> {
    /// A run at the beginning of `record`, whose asteroids are in `belt` or
    /// will be when [`Self::begin`] is called. `last`: how it ends, if it comes
    /// from a file.
    pub fn new(
        belt: B,
        record: Record,
        last: Option<Last>,
        here: Receipt,
        most_keeps: usize,
    ) -> Self {
        Self {
            belt,
            record,
            place: Place::default(),
            last,
            here,
            keeps: vec![],
            spare: vec![],
            most_keeps,
            apart: APART,
            stuck: None,
            halted: None,
        }
    }

    /// All asteroids are there. Refused if they are not those of the record.
    pub fn begin(&mut self) -> Result<(), String> {
        let hash = self.belt.hash();
        match self.record.start().hash {
            0 => self.record.set_start_hash(hash),
            h if h == hash => {}
            _ => {
                return Err(
                    "this version makes another belt from the same seed, so the run \
                            cannot be replayed"
                        .into(),
                );
            }
        }
        self.keep(false);
        Ok(())
    }

    pub fn belt(&self) -> &B {
        &self.belt
    }

    /// To fill it before [`Self::begin`], and to draw it. Do not step it.
    pub fn belt_mut(&mut self) -> &mut B {
        &mut self.belt
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    pub fn place(&self) -> Place {
        self.place
    }

    pub fn halted(&self) -> Option<&str> {
        self.halted.as_deref()
    }

    /// Whether worlds break in this run from now on: see [`Record::breaks`].
    pub fn set_breaks(&mut self, breaks: bool) {
        self.record.set_breaks(breaks);
    }

    /// Whether the record goes on from here.
    pub fn is_behind(&self) -> bool {
        self.place.tick < self.record.end() || self.place.events < self.record.events().len()
    }

    /// How many moments are kept.
    pub fn kept(&self) -> usize {
        self.keeps.len()
    }

    /// How many the memory is taken up for, kept or to be used again.
    pub fn held(&self) -> usize {
        self.keeps.len() + self.spare.len()
    }

    /// Keep at most so many from now on. Those that are too many go at once, the
    /// least missed first and the start last, and their memory is given back. A
    /// run with none left makes its belt again to go back.
    pub fn allow(&mut self, most_keeps: usize) {
        self.most_keeps = most_keeps;
        let held = self.held();
        self.spare.truncate(most_keeps.saturating_sub(self.kept()));
        while self.kept() > most_keeps {
            // None comes in for it.
            let out = self.least_missed(usize::MAX).unwrap_or(0);
            self.keeps.remove(out);
        }
        if self.held() < held {
            self.belt.give_back();
        }
    }

    /// Keep moments when they are `work` asteroid-steps apart, for tests with few
    /// asteroids or few steps.
    pub fn keep_every(&mut self, work: u64) {
        self.apart = work;
    }

    /// Hashes of how it stands now.
    pub fn now(&self) -> Last {
        Last {
            bodies: hash_of(self.belt.heavies()),
            belt: self.belt.hash(),
        }
    }

    /// Whether the run has ended as its file says, at the end of a file that is
    /// being replayed. `None` anywhere else.
    pub fn ended_the_same(&self) -> Option<bool> {
        let last = self.last.filter(|_| !self.is_behind())?;
        Some(last == self.now())
    }

    /// The file of the whole record, whatever part of it is shown.
    pub fn encode(&mut self) -> Result<Vec<u8>, String> {
        if let Some(why) = &self.halted {
            return Err(why.clone());
        }
        if self.last.is_none() && !self.is_behind() {
            self.last = Some(self.now());
        }
        let last = self.last.ok_or("the end of this run is not known yet")?;
        Ok(self.record.encode(last))
    }

    /// Something is added to the record.
    fn went_on(&mut self) {
        self.last = None;
        if *self.record.receipt() != self.here {
            self.record.set_receipt(self.here.clone()).ok();
        }
    }

    /// Go on towards `goal`: at most `most` steps, for at most `time` if that is
    /// given. Something that the player did counts as a step, because it goes over
    /// all asteroids too. Draws where it ends.
    pub fn go(&mut self, goal: Goal, time: Option<f64>, most: usize) -> Result<Went, String> {
        if let Some(why) = &self.halted {
            return Err(why.clone());
        }
        let went = self.try_to_go(goal, time, most);
        if let Err(why) = &went {
            self.halted = Some(why.clone());
        }
        went
    }

    /// Go on towards `goal` within the record, in at most `most` steps. Unlike
    /// [`Self::go`] this never adds to it: the end is as far as it gets.
    pub fn seek(&mut self, goal: Goal, most: usize) -> Result<Went, String> {
        let most = if self.is_behind() { most } else { 0 };
        let mut went = self.go(goal, None, most)?;
        went.reached |= !self.is_behind();
        Ok(went)
    }

    fn try_to_go(&mut self, goal: Goal, time: Option<f64>, most: usize) -> Result<Went, String> {
        let mut went = Went {
            left: time.unwrap_or(0.0),
            ..Went::default()
        };
        let mut most = most;
        let replayed = self.is_behind();
        if !replayed && self.stuck == Some(self.place) {
            (most, went.stuck) = (0, true);
        }
        loop {
            let time = time.map(|_| went.left);
            let h = self.belt.heavies();
            if replayed && !self.is_behind() {
                // The record ends with something the player did. It is not
                // added to in the same breath.
                let tau = went.left.min(h.dt());
                self.belt.advance(0, Some(tau));
                went.reached = true;
                break;
            }
            let plan = plan(h, self.place, &self.record, goal, time, most)?;
            let behind = self.is_behind();
            self.belt.until(plan.until);
            let ended = self
                .belt
                .advance(plan.steps, (!plan.more).then_some(plan.tau));
            self.place.steps += plan.steps as u64;
            self.place.tick = self.belt.heavies().tick;
            self.place.cut = plan.cut.unwrap_or(self.place.cut);
            (went.left, went.reached) = (plan.left, plan.reached);
            if plan.stuck {
                (self.stuck, went.stuck) = (Some(self.place), true);
            }
            most -= plan.steps;
            for (tick, e) in ended {
                let deed = deed_of(&e);
                let said = self.record.events().get(self.place.events);
                if !behind {
                    self.record.push(tick, deed).map_err(|e| e.to_string())?;
                } else if said != Some(&Event { tick, deed }) {
                    return Err(ASTRAY.into());
                }
                self.place.events += 1;
                went.deeds.push(deed);
            }
            // Something that the record says has happened by now has not.
            let next = self.record.events().get(self.place.events);
            let missed = |e: &Event| match e.deed.is_change() {
                true => e.tick < self.place.tick,
                false => e.tick <= self.place.tick,
            };
            if next.is_some_and(missed) {
                return Err(ASTRAY.into());
            }
            if !behind && plan.steps > 0 {
                self.record.reach(self.place.tick);
                self.went_on();
            }
            if !plan.more {
                break;
            }
            if most == 0 {
                // The rest of what was done at this tick is for the next call.
                self.belt.advance(0, Some(plan.tau));
                break;
            }
            self.do_again(goal, &mut most, &mut went)?;
        }
        self.keep(false);
        Ok(went)
    }

    /// Do what the player did at this tick, at most `most` of it.
    fn do_again(&mut self, goal: Goal, most: &mut usize, went: &mut Went) -> Result<(), String> {
        while *most > 0
            && let Some(&e) = self.record.events().get(self.place.events)
            && e.tick == self.place.tick
        {
            if !goal.allows(&e) {
                break;
            }
            if !e.deed.is_change() {
                return Err(ASTRAY.into());
            }
            change(&mut self.belt.heavies().clone(), &e.deed)
                .map_err(|why| format!("The record cannot be followed: {why}"))?;
            self.belt.change(&e.deed);
            self.place.events += 1;
            *most -= 1;
            went.deeds.push(e.deed);
        }
        Ok(())
    }

    /// Do something new, here and now. What came later in the record is dropped.
    /// A refused deed changes nothing and drops nothing.
    pub fn act(&mut self, deed: Deed) -> Result<(), String> {
        self.act_at(self.place.tick, deed).map(|_| ())
    }

    /// Do something new at `tick`, which is now or in the middle of the next step. That
    /// step ends there. What met on the way to it is returned.
    pub fn act_at(&mut self, tick: u64, deed: Deed) -> Result<Vec<Deed>, String> {
        self.act_all_at(tick, &[deed])
    }

    /// The same for several that belong together: either all of them are done, or one is
    /// refused and nothing has changed.
    pub fn act_all_at(&mut self, tick: u64, deeds: &[Deed]) -> Result<Vec<Deed>, String> {
        if let Some(why) = &self.halted {
            return Err(why.clone());
        }
        let refuse = |e| match e {
            cosmos_core::belt_run::BeltError::Event { why, .. } => why.to_string(),
            e => e.to_string(),
        };
        let mut record = self.record.cut(self.place.tick, self.place.events);
        let mut h = self.belt.heavies().clone();
        let cuts = tick != self.place.tick;
        let (mut met, mut cut) = (vec![], self.place.cut);
        if cuts {
            let within = record.is_whole() && tick > self.place.tick;
            h.until(Some(tick));
            if within {
                cut = h.is_cut();
                met = h.step_in_place().ended;
            }
            if h.tick != tick {
                return Err("nothing can be done at that time".into());
            }
        }
        for (tick, e) in &met {
            record.push(*tick, deed_of(e)).map_err(refuse)?;
        }
        for deed in deeds {
            record.push(tick, *deed).map_err(refuse)?;
            change(&mut h, deed)?;
        }

        self.drop_later();
        self.keep(true);
        if cuts {
            self.belt.until(Some(tick));
            let again = self.belt.advance(1, None);
            debug_assert_eq!(again, met);
            self.place.steps += 1;
            (self.place.tick, self.place.cut) = (tick, cut);
        }
        deeds.iter().for_each(|deed| self.belt.change(deed));
        self.stuck = None;
        self.record = record;
        self.place.events += met.len() + deeds.len();
        self.went_on();
        Ok(met.iter().map(|(_, e)| deed_of(e)).collect())
    }

    /// The run as it is here, to come back to: see [`Self::return_to`].
    pub fn mark(&self) -> Mark {
        Mark {
            record: self.record.clone(),
            place: self.place,
            last: self.last,
        }
    }

    /// Take up the record of `mark` again, which this run had before it was changed or will
    /// have had after it: undo and redo. What both have in common stays. The run then
    /// stands somewhere before `mark`, and [`Self::seek`] with [`Mark::goal`] leads there.
    /// False if no moment is kept: then the belt has to be made again.
    pub fn return_to(&mut self, mark: &Mark) -> bool {
        let same = |(a, b): &(&Event, &Event)| a == b;
        let (now, then) = (self.record.events(), mark.record.events());
        let common = now.iter().zip(then).take_while(same).count();
        // Where the two part. A step up to there is the same in both only if it was not cut
        // for what one of them does next.
        let next = |all: &[Event]| all.get(common).map_or(u64::MAX, |e| e.tick);
        let ends = self.record.end().min(mark.record.end());
        let tick = next(now).min(next(then)).min(ends).min(mark.place.tick);
        let fits = |p: &Place| p.events <= common.min(mark.place.events) && p.tick <= tick;
        let does = |tick| {
            let mut at = then.iter().filter(|e| e.tick == tick);
            at.any(|e| e.deed.is_change())
        };
        let good = |p: &Place| fits(p) && (!p.cut || does(p.tick));
        let last = self.keeps.iter().rposition(|k| good(&k.place));
        let keep = last.map_or(0, |k| k + 1);
        let gone = self.keeps.drain(keep..);
        self.spare.extend(gone.map(|k| k.moment));
        (self.halted, self.stuck) = (None, None);
        self.record = mark.record.clone();
        self.last = mark.last;
        if good(&self.place) {
            return true;
        }
        let Some(k) = last else { return false };
        self.belt.go_to(&self.keeps[k].moment);
        self.place = self.keeps[k].place;
        true
    }

    /// Drop what came later, and go on from here without it.
    pub fn forget_later(&mut self) {
        if !self.is_behind() || self.halted.is_some() {
            return;
        }
        self.record = self.record.cut(self.place.tick, self.place.events);
        self.drop_later();
        self.went_on();
    }

    /// Moments from what is no longer going to happen.
    fn drop_later(&mut self) {
        while self
            .keeps
            .last()
            .is_some_and(|k| k.place.order() > self.place.order())
        {
            self.spare.extend(self.keeps.pop().map(|k| k.moment));
        }
    }

    /// The number a new body gets if it is added now.
    pub fn next_id(&self) -> u32 {
        let added = |e: &Event| matches!(e.deed, Deed::Add(_));
        let gone = &self.record.events()[self.place.events..];
        self.record.next_id() - gone.iter().filter(|e| added(e)).count() as u32
    }

    /// Step back to the nearest moment that is kept before `goal`, unless the
    /// run is nearer already. [`Self::go`] then leads to `goal`. False if no
    /// moment is kept: then the belt has to be made again.
    pub fn back_to(&mut self, goal: Goal) -> bool {
        if self.halted.is_some() {
            return false;
        }
        let events = self.record.events();
        let most = events.iter().take_while(|e| goal.allows(e)).count();
        let fits = |p: &Place| p.tick <= goal.tick && p.events <= most;
        let best = self.keeps.iter().rposition(|k| fits(&k.place));
        let there = best.map(|k| self.keeps[k].place);
        if fits(&self.place) && there.is_none_or(|p| p.order() <= self.place.order()) {
            return true;
        }
        self.note_the_end();
        let Some(k) = best else { return false };
        self.belt.go_to(&self.keeps[k].moment);
        self.place = self.keeps[k].place;
        true
    }

    /// Go to the beginning of the record with a belt that is still to be filled,
    /// where no moment was kept. [`Self::begin`] when its asteroids are there.
    pub fn make_again(&mut self, belt: B) {
        self.belt = belt;
        self.place = Place::default();
        self.keeps.clear();
        self.spare.clear();
    }

    /// Learn how the record ends before going away from there.
    pub fn note_the_end(&mut self) {
        if self.last.is_none() && !self.is_behind() && self.halted.is_none() {
            self.last = Some(self.now());
        }
    }

    /// Back to the start, and nothing has happened yet. False if the start is
    /// not kept: then the belt has to be made again.
    pub fn start_again(&mut self) -> bool {
        self.record = self.record.cut(0, 0);
        self.place = Place::default();
        (self.halted, self.stuck) = (None, None);
        self.went_on();
        let gone = self.keeps.drain(1usize.min(self.keeps.len())..);
        self.spare.extend(gone.map(|k| k.moment));
        let first = self.keeps.first();
        first.inspect(|k| self.belt.go_to(&k.moment)).is_some()
    }

    // -------------------------------------------------------- what is kept

    /// Keep this moment if it is far enough from the last one kept. `thrown`:
    /// the player is about to do something.
    fn keep(&mut self, thrown: bool) {
        if self.most_keeps == 0 {
            return;
        }
        let place = self.place;
        let mut k = self
            .keeps
            .partition_point(|k| k.place.order() <= place.order());
        if k > 0 {
            let each = match self.record.is_own() {
                true => OWN_STEP,
                false => self.record.start().asteroids,
            };
            let since = place.steps - self.keeps[k - 1].place.steps;
            // Evenly over the run when there are many.
            let even = place.steps / self.most_keeps as u64;
            let due = match thrown {
                true => since * each >= self.apart / 10,
                false => since * each >= self.apart && since >= even,
            };
            // Not right before one that is there already.
            let next = self.keeps.get(k);
            let crowded = next.is_some_and(|n| 2 * (n.place.steps - place.steps) < since);
            if !due || !thrown && crowded {
                return;
            }
        }
        let mut room = self.spare.pop();
        if self.keeps.len() >= self.most_keeps && room.is_none() {
            let Some(out) = self.least_missed(k) else {
                return;
            };
            room = Some(self.keeps.remove(out).moment);
            k -= (out < k) as usize;
        }
        match self.belt.keep(room) {
            Some(moment) => {
                let new = Keep {
                    place,
                    thrown,
                    moment,
                };
                self.keeps.insert(k, new);
            }
            None => {
                // No room for more than there are. If that is none, going back
                // means to make the belt again.
                self.most_keeps = self.keeps.len();
                if self.most_keeps > 1 {
                    self.keep(thrown);
                }
            }
        }
    }

    /// The kept moment whose going lengthens the way from one to the next least,
    /// if a new one is put in at `new`. Never the start.
    fn least_missed(&self, new: usize) -> Option<usize> {
        let steps = |k: usize| self.keeps.get(k).map(|k| k.place.steps);
        let gap = |k: usize| {
            let before = if k == new {
                self.place.steps
            } else {
                steps(k - 1)?
            };
            let after = match k + 1 {
                n if n == new => self.place.steps,
                n => steps(n).unwrap_or(self.place.steps.max(steps(k)?)),
            };
            let weight = if self.keeps[k].thrown {
                THROWN_WEIGHT
            } else {
                1
            };
            Some((after - before) * weight)
        };
        (1..self.keeps.len()).min_by_key(|&k| gap(k))
    }
}

/// Follow the bodies through a file without its asteroids, for at most `within`:
/// whether steps end where the player did something, and whether the bodies end
/// as it says. Cheap, and it refuses most forged files before anything is given
/// up for them. The replay checks the same again.
pub fn rehearse(record: &Record, last: Last, within: Duration) -> Result<(), String> {
    let begun = Instant::now();
    let h = heavies(record.start());
    let mut run = Run::new(h, record.clone(), Some(last), Receipt::default(), 0);
    while run.is_behind() {
        run.go(Goal::ON, None, 1000)?;
        if begun.elapsed() > within {
            return Ok(());
        }
    }
    match run.now().bodies == last.bodies {
        true => Ok(()),
        false => Err(ASTRAY.into()),
    }
}

#[cfg(test)]
mod tests;
