//! Two moons of the ring that break instead of becoming one ball (`--merge-moons` for the ball,
//! research/notes/ring-moons-break.md).
//!
//! The moons' own run is looked at a few steps ahead. When two will touch, `cosmos-crash`
//! computes the crash of the true moons on the card, a little in each picture, and it is kept
//! as moments. The picture is read out of those, so pause, going back and playing it again show
//! the same. The ring's run makes the two one, as always, and soon after that takes what is left
//! of them as one recorded change ([`Clock::breaks`]). A file has only that change.

use crate::render::Breaks;
use crate::render::broken_moons::{self, Mesh};
use crate::sim::{Clock, Due};
use crate::thrown::Own;
use cosmos_core::replay::Event;
use cosmos_core::run4::{End, MoonEvent};
use cosmos_core::session::Mode;
use cosmos_crash::course::{APART, Course, Maker, News};
use cosmos_crash::torn::{Meeting, Torn};
use cosmos_gas::card::Card;
use cosmos_gpu::GpuContext;
use cosmos_reference::moons::{Moon, Moons, disc_radius};
use glam::DVec3;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// So many steps ahead a hit is seen coming, and so many breaks are kept to go back to.
const AHEAD: u32 = 7;
const KEPT: usize = 3;
/// Pieces of ice, and in a large ring, where the card has less time.
const PIECES: usize = 30_000;
const FEWER: usize = 16_000;
const LARGE_RING: usize = 4_000_000;
/// Milliseconds of the card for them in each picture, and in a large ring.
const MS: f64 = 6.5;
const LESS_MS: f64 = 1.1;
/// Ring time that a film has ready beyond its picture.
const FILM_AHEAD: f64 = 0.06;
/// How long before the touch the pieces take over, as ways that two moons lie apart: 1 is when
/// they touch.
const BEGINS: f64 = 1.3;
/// Ring time after the touch at which the run ends.
const ENDS: f64 = 0.85;
/// Masses for which a moon is drawn as large as its mass says ([`disc_radius`]).
const FITS: std::ops::RangeInclusive<f64> = 1.5e-6..=8e-5;
/// So many times their speed of escape they must have, or they stay together and nothing
/// flies: then they become one as ever.
const HARD: f64 = 1.6;
/// The speed of time while they break, and the ring time before and after the touch between
/// which it falls and rises again.
const SLOW: f64 = 0.62;
const FALLS: [f64; 2] = [-0.16, -0.03];
const RISES: [f64; 2] = [0.25, 0.7];
/// Ring time after the touch in which what is loose is ground down and gone from the picture.
const FADES: [f64; 2] = [3.0, 15.0];

/// What will happen, as the ring's own run says.
#[derive(Clone, Copy, Debug)]
struct Hit {
    /// The step in which they touch ends here.
    tick: u64,
    /// The one that stays, by the ring's rule, and the other.
    ids: [u32; 2],
    /// Ring time since the start of the run at which the pieces begin and at which they touch.
    begins: f64,
    touch: f64,
    /// The pieces should have begun already: too late for one that is not known yet.
    late: bool,
    meeting: Meeting,
    /// When they touch: degrees off the middle, and km/s.
    how: [f64; 2],
}

impl Hit {
    /// The same one. Seen from an earlier step its numbers differ in their last bits.
    fn is(&self, other: &Self) -> bool {
        (self.tick, self.ids) == (other.tick, other.ids)
            && self.meeting.gm == other.meeting.gm
            && (self.touch - other.touch).abs() < 1e-7
    }
}

enum State {
    /// On a thread: the moons come to rest.
    Rests(std::thread::JoinHandle<(Torn, Maker, Course, Mesh)>),
    Runs(Box<Runs>),
    Done,
    Failed,
}

struct Runs {
    torn: Torn,
    /// Raw moments to the thread that makes the course, and what it has made.
    to: Sender<Option<Vec<glam::Vec4>>>,
    news: Receiver<News>,
    /// That there is no more to come.
    told: bool,
}

struct One {
    id: u64,
    run: u64,
    hit: Hit,
    were: [Own; 2],
    state: State,
    course: Option<Course>,
    mesh: Option<Mesh>,
    /// The ring takes what is left at this step.
    due: Option<u64>,
    began: Instant,
}

impl One {
    fn compute(&mut self, card: &Card, film: bool) {
        if matches!(&self.state, State::Rests(t) if film || t.is_finished())
            && let State::Rests(t) = std::mem::replace(&mut self.state, State::Failed)
            && let Ok((torn, maker, course, mesh)) = t.join()
        {
            let (to, raw) = channel();
            let (tell, news) = channel();
            let (first, read) = (torn.start(), torn.reader());
            let work = move || makes(maker, first, read, &raw, &tell);
            if std::thread::Builder::new().spawn(work).is_ok() {
                (self.course, self.mesh) = (Some(course), Some(mesh));
                self.state = State::Runs(Box::new(Runs {
                    torn,
                    to,
                    news,
                    told: false,
                }));
            }
        }
        let (State::Runs(r), Some(course)) = (&mut self.state, &mut self.course) else {
            return;
        };
        let mut over = false;
        for n in r.news.try_iter() {
            over |= matches!(n, News::Rest(_));
            course.take(n);
        }
        let touch = self.hit.touch - self.hit.begins;
        let ends = touch + ENDS;
        if r.torn.done < ends {
            let since = (r.torn.done - touch).abs();
            let each = (0.12 * since).clamp(0.006, 0.03);
            r.torn.go(card, ends + 0.02, each);
        } else if !r.told {
            // The last of what it has read is still on its way.
            card.wait();
        }
        while let Some(raw) = r.torn.came() {
            let _ = r.to.send(Some(raw));
        }
        if r.torn.done >= ends && !std::mem::replace(&mut r.told, true) {
            let _ = r.to.send(None);
        }
        if over {
            let left = course.rest.iter().flat_map(|r| &r.moons);
            let left: Vec<_> = left.map(|m| format!("{:.3}", m.share)).collect();
            let [off, kms] = self.hit.how;
            eprintln!(
                "moons that break, {off:.1} degrees off the middle at {kms:.2} km/s: ready after {:.2} s, {} moments, left {left:?} of both",
                self.began.elapsed().as_secs_f64(),
                course.moments.len()
            );
            self.state = State::Done;
        }
    }
}

/// See the top of this file.
pub struct Breaking {
    on: bool,
    /// Pictures are made for a film, however long each takes.
    film: bool,
    card: Option<Card>,
    all: Vec<One>,
    /// For which step and moons was last looked ahead, and what came of it.
    seen: Option<(u64, u64, Vec<Moon>, Option<Hit>)>,
    next: u64,
}

fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn vec(v: cosmos_core::Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// The first hit of two moons that will break, as `moons` at step `tick` are going.
fn seen_coming(moons: &Moons, tick: u64) -> Option<Hit> {
    if moons.list.len() < 2 {
        return None;
    }
    let mut then = moons.clone();
    then.impacts.clear();
    let dt = moons.dt;
    for k in 0..u64::from(AHEAD) {
        then.step();
        let Some(i) = then.impacts.iter().find(|i| i.into.is_some()) else {
            continue;
        };
        let ids = [i.into?, i.id];
        let touch = (tick + k) as f64 * dt + i.at * dt;
        // As they are a little before.
        let wide = |m: &Moon| disc_radius(m.gm);
        let gap = |m: &Moons| {
            let (a, b) = (*m.get(ids[0])?, *m.get(ids[1])?);
            Some((a, b, vec(b.r - a.r), vec(b.v - a.v)))
        };
        let from_now = touch - tick as f64 * dt;
        let (a, b, x, fast) = gap(&moons.at((from_now - 1e-6).max(0.0)))?;
        let sine = x.cross(fast).length() / (x.length() * fast.length()).max(1e-12);
        let kms = fast.length() * cosmos_crash::torn::ring_kms();
        let how = [sine.min(1.0).asin().to_degrees(), kms];
        let lead = (BEGINS - 1.0) * (wide(&a) + wide(&b)) / fast.length().max(1e-9);
        let (a, b, ..) = gap(&moons.at((from_now - lead).max(0.0)))?;
        let meeting = Meeting {
            gm: [a.gm, b.gm],
            wide: [wide(&a), wide(&b)],
            r: [vec(a.r), vec(b.r)],
            v: [vec(a.v), vec(b.v)],
        };
        let fits = meeting.gm.iter().all(|m| FITS.contains(m));
        return (fits && meeting.hard() > HARD).then_some(Hit {
            tick: tick + k + 1,
            ids,
            begins: touch - lead,
            touch,
            // Let go so close that there is no time: the old way.
            late: lead > from_now,
            meeting,
            how,
        });
    }
    None
}

impl Breaking {
    /// Only on a card of its own. `n`: particles of the ring.
    pub fn new(ctx: &GpuContext, on: bool, film: bool, n: usize) -> Self {
        let own = ctx.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
        let on = on && own;
        let card = on.then(|| Card {
            instance: ctx.instance.clone(),
            adapter: ctx.adapter.clone(),
            device: ctx.device.clone(),
            queue: ctx.queue.clone(),
        });
        if let Some(card) = card.as_ref().map(again) {
            // The card takes seconds to get ready for its first crash, and moons of the usual
            // mass have to come to rest once: now, and not when they are about to meet.
            let work = move || drop(Torn::new(&card, usual(), share(n).0, 2));
            let _ = std::thread::Builder::new().spawn(work);
        }
        Self {
            on,
            film,
            card,
            all: vec![],
            seen: None,
            next: 1,
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// The card is busy with a crash: who waits for the card now waits long.
    pub fn computes(&self) -> bool {
        self.all.iter().any(|o| matches!(o.state, State::Runs(_)))
    }

    /// Once a picture, before the clock plans its steps: look ahead, compute, and tell the
    /// clock how fast time may go and what the ring takes. `axes`: gives a moon the face it has
    /// and says how that is turned.
    pub fn go(&mut self, clock: &mut Clock, axes: impl Fn(&mut Own) -> [DVec3; 3]) {
        clock.breaks = Due::default();
        if !self.on || clock.seek.is_some() {
            return;
        }
        let tick = clock.run.tick();
        let dt = clock.dt();
        let hit = clock.sim().moons().and_then(|moons| {
            let seen = self.seen.as_ref();
            if let Some(s) = seen.filter(|s| (s.0, s.1) == (clock.id, tick) && s.2 == moons.list) {
                return s.3;
            }
            let hit = seen_coming(moons, tick);
            self.seen = Some((clock.id, tick, moons.list.clone(), hit));
            hit
        });
        let hit = hit.filter(|h| agrees(clock, h));
        if let Some(hit) = hit.filter(|h| !h.late)
            && !self.all.iter().any(|o| o.run == clock.id && o.hit.is(&hit))
        {
            self.begin(clock, hit, axes);
        }
        let now = tick as f64 * dt + clock.tau();
        self.compute(clock.id, now);
        let Some(one) = self.of_now(clock, now, hit) else {
            return;
        };
        let since = now - one.hit.touch;
        let slow = ease(FALLS[0], FALLS[1], since) * (1.0 - ease(RISES[0], RISES[1], since));
        clock.breaks.slow = 1.0 - (1.0 - SLOW) * slow;
        if matches!(one.state, State::Failed) {
            return;
        }
        // Not beyond what is ready, and slower the closer it comes.
        let ready = one.course.as_ref().map_or(0.0, Course::ready);
        let until = one.hit.begins + (ready - 1e-4).max(0.0);
        clock.breaks.until = Some(now + (until - now).max(0.0) * 0.2);
        // And what the ring takes, at its own step.
        let first = ((one.hit.touch + APART) / dt).ceil() as u64;
        let Some(course) = &one.course else { return };
        let at = |k: u64| course.moons(k as f64 * dt - one.hit.begins);
        let clear = |k: &u64| {
            at(*k).is_none_or(|all| match &all[..] {
                [a, b] => {
                    let wide = |m: f64| disc_radius(m * one.hit.meeting.all());
                    (a.1 - b.1).truncate().length() > 1.05 * (wide(a.0) + wide(b.0))
                }
                _ => true,
            })
        };
        let due = (first..first + 6).find(clear).unwrap_or(first);
        let Some(all) = at(due) else { return };
        let left = all.iter().map(|(share, r, v)| {
            let mass = share * one.hit.meeting.all() * (1.0 - 1e-12);
            (mass, [r.x, r.y], [v.x, v.y])
        });
        // If they are not clear of each other even then, only the larger one is a moon.
        let left: Vec<_> = left.take(if clear(&due) { 2 } else { 1 }).collect();
        clock.breaks.take = (tick <= due).then_some((due, one.hit.ids[0], left));
        let id = one.id;
        if let Some(o) = self.all.iter_mut().find(|o| o.id == id) {
            o.due = Some(due);
        }
    }

    fn begin(&mut self, clock: &Clock, hit: Hit, axes: impl Fn(&mut Own) -> [DVec3; 3]) {
        if self.all.len() >= KEPT {
            self.all.remove(0);
        }
        let Some(card) = self.card.as_ref().map(again) else {
            return;
        };
        let m = hit.meeting;
        let mut were = [0, 1].map(|k| Own {
            id: hit.ids[k],
            at: m.r[k],
            radius: m.wide[k],
            face: m.wide[k],
        });
        // It breaks with the face that it had.
        let turned = were.each_mut().map(|o| broken_moons::turned(axes(o)));
        let (many, ms) = share(clock.n);
        let seed = u64::from(hit.ids[0]) << 8 ^ u64::from(hit.ids[1]) ^ hit.tick;
        let work = move || {
            let mut torn = Torn::new(&card, m, many, 2);
            torn.pace.budget = ms;
            let (maker, course) = Maker::new(m, torn.units, &torn.start(), turned, seed);
            let mesh = Mesh::new(&card.device, &course);
            (torn, maker, course, mesh)
        };
        let state = match std::thread::Builder::new().spawn(work) {
            Ok(t) => State::Rests(t),
            Err(_) => State::Failed,
        };
        self.all.push(One {
            id: self.next,
            run: clock.id,
            hit,
            were,
            state,
            course: None,
            mesh: None,
            due: None,
            began: Instant::now(),
        });
        self.next += 1;
    }

    /// A little of the crash that is to be ready next. A film that is not made in real time
    /// waits for what its next picture needs.
    fn compute(&mut self, run: u64, now: f64) {
        let Some(card) = &self.card else { return };
        for o in self.all.iter_mut().filter(|o| o.run == run) {
            let need = now - o.hit.begins + FILM_AHEAD;
            loop {
                o.compute(card, self.film);
                let ready = o.course.as_ref().map_or(0.0, Course::ready);
                if !self.film || !matches!(o.state, State::Runs(_)) || ready >= need {
                    break;
                }
            }
        }
    }

    /// The break that `now` lies in or after: one that is coming, or that the record of the
    /// run has.
    fn of_now(&self, clock: &Clock, now: f64, hit: Option<Hit>) -> Option<&One> {
        let own = self.all.iter().rev().filter(|o| o.run == clock.id);
        let mut own = own.filter(|o| {
            let coming = hit.is_some_and(|h| h.is(&o.hit));
            coming || clock.run.tick() >= o.hit.tick && happened(clock, o) && agrees(clock, &o.hit)
        });
        own.find(|o| now >= o.hit.begins + 1.5 * FALLS[0] || hit.is_some_and(|h| h.is(&o.hit)))
    }

    /// Leave out of `own`, the moons to be drawn `tau` past the present step, those that are
    /// drawn as shards, and say what to draw instead of them.
    pub fn shown(&self, clock: &Clock, tau: f64, own: &mut Vec<Own>) -> Option<Breaks<'_>> {
        if !self.on {
            return None;
        }
        let now = clock.run.tick() as f64 * clock.dt() + tau;
        let hit = self.seen.as_ref().filter(|s| s.0 == clock.id);
        let hit = hit.and_then(|s| s.3).filter(|h| agrees(clock, h));
        let one = self.of_now(clock, now, hit)?;
        let (course, mesh) = (one.course.as_ref()?, one.mesh.as_ref()?);
        if now < one.hit.begins || course.moments.is_empty() {
            return None;
        }
        let taken = (one.due).filter(|due| clock.run.tick() >= *due);
        let ids = taken.and_then(|due| left(clock, due, one.hit.ids[0]));
        let mut at = [broken_moons::Where::Flies; 2];
        match ids {
            Some(ids) => {
                for k in 0..2 {
                    let there = own.iter().position(|o| Some(o.id) == ids[k]);
                    at[k] = there.map_or(broken_moons::Where::Gone, |n| {
                        broken_moons::Where::Is(own.remove(n).at)
                    });
                }
            }
            None => own.retain(|o| !one.hit.ids.contains(&o.id)),
        }
        let since = now - one.hit.touch;
        Some(Breaks {
            id: one.id,
            course,
            mesh,
            time: now - one.hit.begins,
            left: at,
            were: one.were,
            fades: ease(FADES[0], FADES[1], since),
        })
    }

    /// Whether the hit that made `into` of `id` and it is drawn as a break, so that no flash
    /// belongs to it.
    pub fn draws(&self, clock: &Clock, id: u32, into: Option<u32>) -> bool {
        let is = |o: &One| o.run == clock.id && Some(o.hit.ids[0]) == into && o.hit.ids[1] == id;
        self.on
            && self
                .all
                .iter()
                .any(|o| is(o) && !matches!(o.state, State::Failed))
    }
}

/// The same card.
fn again(card: &Card) -> Card {
    Card {
        instance: card.instance.clone(),
        adapter: card.adapter.clone(),
        device: card.device.clone(),
        queue: card.queue.clone(),
    }
}

/// How many pieces beside a ring of `n` particles, and milliseconds in each picture.
fn share(n: usize) -> (usize, f64) {
    match n > LARGE_RING {
        true => (FEWER, LESS_MS),
        false => (PIECES, MS),
    }
}

/// Two moons of the usual mass that meet.
fn usual() -> Meeting {
    let (r, v) = (DVec3::new(0.7, 0.0, 0.0), DVec3::new(0.0, 1.19, 0.0));
    Meeting {
        gm: [1e-5; 2],
        wide: [disc_radius(1e-5); 2],
        r: [r, r + DVec3::X * 0.058],
        v: [v, v - DVec3::X * 0.4],
    }
}

/// The thread that turns raw moments into a course.
fn makes(
    mut maker: Maker,
    first: cosmos_crash::torn::Still,
    read: impl Fn(&[glam::Vec4]) -> cosmos_crash::torn::Still,
    raw: &Receiver<Option<Vec<glam::Vec4>>>,
    tell: &Sender<News>,
) {
    let mut last = None;
    let mut push = |s| {
        for n in maker.push(s) {
            if let News::Moment(m) = &n {
                last = Some(m.clone());
            }
            if tell.send(n).is_err() {
                return false;
            }
        }
        true
    };
    if !push(first) {
        return;
    }
    while let Ok(Some(all)) = raw.recv() {
        if !push(read(&all)) {
            return;
        }
    }
    if let Some(last) = last {
        let _ = tell.send(News::Rest(maker.end(&last)));
    }
}

/// A record that is played again has to have a break there, or it was made without: then its
/// moons became one ball.
fn agrees(clock: &Clock, hit: &Hit) -> bool {
    if clock.run.mode() == Mode::Recording {
        return true;
    }
    let near = hit.tick..hit.tick + 12;
    let mut end = 0;
    for e in clock.run.events().iter() {
        match e {
            Event::Advance(n) => end += n,
            Event::Moons(MoonEvent::Left { tick, moon })
                if near.contains(tick) && moon.id == hit.ids[0] =>
            {
                return true;
            }
            Event::Moons(MoonEvent::Remove { tick, id })
                if near.contains(tick) && *id == hit.ids[0] =>
            {
                return true;
            }
            _ => {}
        }
    }
    // It ends before that could be told.
    end < near.end
}

/// The run's record has this hit.
fn happened(clock: &Clock, o: &One) -> bool {
    let hit = |e: &Event| match e {
        Event::Moons(MoonEvent::Ended { tick, id, how }) => {
            let into = End::Merged { into: o.hit.ids[0] };
            (*tick, *id, *how) == (o.hit.tick, o.hit.ids[1], into)
        }
        _ => false,
    };
    clock.run.events().iter().rev().any(hit)
}

/// The numbers of the moons that the ring was told are left at step `due`, or `None` if it was
/// not told.
fn left(clock: &Clock, due: u64, kept: u32) -> Option<[Option<u32>; 2]> {
    let mut ids = [None; 2];
    let mut told = false;
    for e in clock.run.events().iter() {
        match e {
            Event::Moons(MoonEvent::Left { tick, moon }) if *tick == due => {
                (told, ids[0]) = (true, Some(moon.id));
            }
            Event::Moons(MoonEvent::Split { tick, moon }) if *tick == due => {
                ids[1] = Some(moon.id);
            }
            Event::Moons(MoonEvent::Remove { tick, id }) if (*tick, *id) == (due, kept) => {
                told = true;
            }
            _ => {}
        }
    }
    told.then_some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opening::OPENINGS;
    use crate::sim::MoonChange;
    use cosmos_core::Vec3;
    use cosmos_core::replay::MoonMove;

    const DT: f64 = 0.160_178_388_456_786_4;

    /// The starts in which two moons break, and how those touch: degrees off the middle and
    /// km/s, as research/notes/ring-moons-break.md has them.
    const TOUCH: [(usize, [f64; 2]); 2] = [(0, [14.2, 4.87]), (2, [40.5, 4.42])];

    fn as_said(how: [f64; 2], said: [f64; 2]) -> bool {
        (how[0] - said[0]).abs() < 0.2 && (how[1] - said[1]).abs() < 0.02
    }

    /// The moons of a start, by the game's own rule: it shortens a push that would make the
    /// orbit too long.
    fn opening(k: usize) -> Moons {
        let one = |id, gm, [x, y]: [f64; 2], push| {
            let m = MoonMove::thrown(0, [x, y], push, gm);
            let (r, v) = (Vec3::new(x, y, 0.0), Vec3::new(m.vel[0], m.vel[1], 0.0));
            Moon { id, gm, r, v }
        };
        let list = OPENINGS[k].changes.iter().map(|c| match *c {
            MoonChange::Throw { id, pos, push } => one(id, 1e-5, pos, push),
            MoonChange::Add { mass, pos, push } => one(1, mass, pos, push),
            _ => unreachable!("another start"),
        });
        Moons::new(1.0, DT, list.collect())
    }

    /// The hit of the opening is seen from its first step on, and is the same one from every
    /// step until it happens, or its crash would begin anew.
    #[test]
    fn a_hit_is_seen_coming_and_stays_the_same() {
        assert_eq!(OPENINGS.len(), 3);
        for (k, said) in TOUCH {
            let mut moons = opening(k);
            let first = seen_coming(&moons, 0).expect("a hit");
            assert_eq!((first.tick, first.ids), (5, [0, 1]));
            assert!((0.77..0.81).contains(&first.touch) && first.begins < first.touch);
            assert!(as_said(first.how, said), "{k}: {:?}", first.how);
            for tick in 1..5 {
                moons.step();
                let again = seen_coming(&moons, tick).expect("a hit");
                assert!(again.is(&first), "{tick}: {again:?} {first:?}");
            }
            moons.step();
            assert!(seen_coming(&moons, 5).is_none());
        }
    }

    /// Also when a step of the ring falls between where the pieces begin and the touch. Time
    /// went on without the pieces then, and no break was left.
    #[test]
    fn a_hit_is_not_lost_in_the_last_step() {
        let mut late = 0;
        for part in 0..20 {
            let all = opening(2).at(f64::from(part) * 0.05 * DT);
            let mut moons = Moons::new(1.0, DT, all.list);
            let first = seen_coming(&moons, 0).expect("a hit");
            for tick in 1..first.tick {
                moons.step();
                let again = seen_coming(&moons, tick).expect("still a hit");
                assert!(again.is(&first), "{part} {tick}: {again:?} {first:?}");
                late += u32::from(again.late);
            }
        }
        assert!(late > 0);
    }

    /// Moons that meet gently become one as ever, and so do those that are not drawn as large
    /// as their mass says.
    #[test]
    fn only_a_hard_hit_breaks() {
        let slow = |by: f64| {
            let a = Moon::circular(0, 1e-5, Vec3::new(0.7, 0.0, 0.0), 1.0);
            let r = a.r + Vec3::new(0.05, 0.0, 0.0);
            let b = Moon {
                id: 1,
                r,
                v: a.v - Vec3::new(by, 0.0, 0.0),
                ..a
            };
            Moons::new(1.0, DT, vec![a, b])
        };
        assert!(seen_coming(&slow(0.05), 0).is_none());
        assert!(
            seen_coming(&slow(0.30), 0).is_none_or(|h| h.late),
            "too close to begin"
        );
        let mut light = opening(0);
        light.list[1].gm = 1e-7;
        assert!(seen_coming(&light, 0).is_none());
    }

    /// Both starts, played with their breaks: what is left is taken as moons where it was
    /// drawn, time never goes back and never beyond what is ready, and the run plays again to
    /// the same words, after going back in it and from its file, with breaks and without.
    #[test]
    fn a_run_with_a_break_can_be_played_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let axes = |_: &mut Own| [DVec3::X, DVec3::Y, DVec3::Z];
        let drawn =
            |c: &Clock| -> Vec<Own> { c.sim().shown_moons(c.tau()).iter().map(Own::of).collect() };
        let drawn_mass = |c: &Clock| c.sim().shown_moons(c.tau()).iter().map(|m| m.gm).sum();
        let n = 4096;
        for k in [2, 0] {
            let mut c = Clock::new(gpu, n, crate::SEED, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, true));
            OPENINGS[k].begin(gpu, &mut c);
            let mut breaking = Breaking::new(gpu, true, true, n);
            if !breaking.is_on() {
                eprintln!("SKIP: no card of its own");
                return;
            }
            let now = |c: &Clock| c.run.tick() as f64 * c.dt() + c.tau();
            let (mut last, mut seen) = (0.0, 0);
            let mut jump = [None; 2];
            for _ in 0..60 * 25 {
                breaking.go(&mut c, axes);
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
                assert!(c.error.is_none(), "{:?}", c.error);
                assert!(now(&c) >= last - 1e-9, "{} after {last}", now(&c));
                last = now(&c);
                let mut own = drawn(&c);
                let Some(b) = breaking.shown(&c, c.tau(), &mut own) else {
                    assert!(seen == 0, "the break is gone again");
                    continue;
                };
                assert!(own.is_empty(), "a whole moon beside its own pieces");
                assert!(b.time <= b.course.ready(), "beyond what is ready");
                seen += 1;
                // In the first picture in which it is the ring's: where the ring has it,
                // against where it was drawn until then.
                for (k, left) in b.left.iter().enumerate() {
                    if let (broken_moons::Where::Is(at), Some(all)) = (left, b.course.moons(b.time))
                    {
                        jump[k].get_or_insert((*at - all[k].1).length());
                    }
                }
            }
            assert!(seen > 300, "{k}: {seen} pictures with pieces");
            let how = breaking.all[0].hit.how;
            let said = TOUCH
                .iter()
                .find(|t| t.0 == k)
                .expect("one of the starts")
                .1;
            assert!(as_said(how, said), "{k}: they touched at {how:?}");
            // Nearly head-on some hundredths of the mass are left in each of two lumps, about as much as
            // a moon must have to count as one.
            let moons = c.moon_count();
            assert!(moons == 2 || k == 0 && moons < 2, "{k}: {moons}");
            let mass: f64 = drawn_mass(&c);
            assert!(
                if k == 2 { mass > 0.6e-5 } else { mass < 0.4e-5 },
                "{k}: {mass}"
            );
            println!("{k}: the moons jump by {jump:.6?} when the ring takes them");
            // A pixel and a half where a moon is 55 pixels wide to each side.
            let far = 1.5 / 55.0 * disc_radius(1e-5);
            assert_eq!(jump.iter().flatten().count(), moons);
            assert!(jump.iter().flatten().all(|j| *j < far), "{jump:?}");
            let sum = |c: &Clock| {
                let ring = c.run.backend();
                (c.run.tick(), ring.sim.checksum_live(ring.client()))
            };
            let end = sum(&c);
            for to in [0, u64::MAX] {
                c.request_seek(gpu, to).unwrap();
                while c.seeking() {
                    c.step(0);
                }
            }
            assert_eq!(sum(&c), end, "{k}: after going back");
            let path =
                std::env::temp_dir().join(format!("cosmos-break-{}.cosmosrp", std::process::id()));
            c.save(&path).unwrap();
            for on in [true, false] {
                let mut again = Clock::open(gpu, &path).unwrap();
                let mut breaking = Breaking::new(gpu, on, true, n);
                let mut seen = 0;
                for _ in 0..60 * 60 {
                    breaking.go(&mut again, axes);
                    let budget = again.plan(1.0 / 60.0);
                    again.step(budget);
                    let mut own = drawn(&again);
                    seen += u32::from(breaking.shown(&again, again.tau(), &mut own).is_some());
                    if again.run.player().unwrap().is_finished() {
                        break;
                    }
                }
                assert_eq!(sum(&again), end, "{k}: from its file, breaks {on}");
                assert_eq!(seen > 100, on);
            }
            std::fs::remove_file(&path).unwrap();
        }
    }

    /// Where nothing hits hard the switch changes no word of the ring.
    #[test]
    fn without_a_hit_the_ring_is_the_same() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let axes = |_: &mut Own| [DVec3::X, DVec3::Y, DVec3::Z];
        let n = 4096;
        let end = [false, true].map(|on| {
            let mut c = Clock::new(gpu, n, crate::SEED, None, None, 0).unwrap();
            assert!(c.want_solid(gpu, true));
            OPENINGS[1].begin(gpu, &mut c);
            let mut breaking = Breaking::new(gpu, on, true, n);
            for _ in 0..2400 {
                breaking.go(&mut c, axes);
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
            }
            assert!(c.error.is_none() && breaking.all.is_empty());
            let ring = c.run.backend();
            (c.run.tick(), ring.sim.checksum_live(ring.client()))
        });
        assert!(end[0].0 > OPENINGS[1].run_up + 20, "{end:?}");
        assert_eq!(end[0], end[1]);
    }
}
