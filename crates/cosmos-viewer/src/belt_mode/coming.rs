//! What will become of a body in the hand, worked out beside the window with the run's own
//! days ([`cosmos_reference::coming`]), drawn as a line and said in words.

use cosmos_core::Vec3;
use cosmos_reference::coming::{Coming as Way, End};
use cosmos_reference::hitting::help;
use cosmos_reference::system::System;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What is known so far.
#[derive(Clone, Debug)]
pub struct Answer {
    /// Of which question it is.
    pub of: u64,
    /// And of what throw that was.
    throw: Throw,
    /// The speed that it is helped to, if it is.
    helped: Option<Vec3>,
    pub id: u32,
    pub about: u32,
    pub line: Arc<Vec<Vec3>>,
    pub end: End,
}

/// The speed it gets, and what it is thrown at with what part of that.
type Throw = (Vec3, Option<(u32, Vec3)>);

/// Whether what comes of the throw `a` may be told of `b`. A hand that speeds up is soon
/// helped to hit what it could not hit before.
fn alike((v, at): Throw, (w, to): Throw) -> bool {
    let near = |v: Vec3, w: Vec3| (v - w).norm() <= ALIKE * w.norm();
    match (at, to) {
        (None, None) => near(v, w),
        (Some((at, v)), Some((to, w))) => at == to && near(v, w),
        _ => false,
    }
}

#[derive(Clone)]
struct Question {
    of: u64,
    all: System,
    id: u32,
    /// What it is thrown at, and the part of its speed that is from the hand: then it is
    /// helped to hit that.
    at: Option<(u32, Vec3)>,
}

impl Question {
    fn throw(&self) -> Throw {
        (self.all.get(self.id).map_or(Vec3::ZERO, |b| b.v), self.at)
    }
}

#[derive(Default)]
struct Desk {
    next: Option<Question>,
    answer: Option<Answer>,
    closed: bool,
}

/// One thread that always works on the newest question.
#[derive(Default)]
pub struct Coming {
    desk: Option<Arc<(Mutex<Desk>, Condvar)>>,
    asked: u64,
    /// Questions up to this one are not of interest any more.
    hushed: u64,
    last: Option<Question>,
}

/// Two throws are alike if they differ by no more than such a share of the second.
const ALIKE: f64 = 0.15;
/// A hand that moves asks something new in every frame. The way of each still gets at least
/// so long once it is known how the throw is helped, or none would ever be answered.
const LEAST: Duration = Duration::from_millis(6);
/// Between two parts of an answer.
const PART: Duration = Duration::from_millis(12);

impl Coming {
    /// Ask for the way of body `id` from here.
    pub fn ask(&mut self, all: System, id: u32, at: Option<(u32, Vec3)>) {
        let desk = self.desk.get_or_insert_with(|| {
            let desk = Arc::new((Mutex::new(Desk::default()), Condvar::new()));
            let there = desk.clone();
            let thread = std::thread::Builder::new().name(crate::fatal::WAY_TO_COME.into());
            // Without it there is no line, and everything else goes on.
            let _ = thread.spawn(move || work(&there));
            desk
        });
        // A hand that rests asks the same in every frame.
        let same = |q: &Question| (&q.all, q.id, q.at) == (&all, id, at);
        if self.last.as_ref().is_some_and(same) {
            return;
        }
        self.asked += 1;
        let of = self.asked;
        let question = Question { of, all, id, at };
        self.last = Some(question.clone());
        let mut on = desk.0.lock().expect("nobody panics at the desk");
        on.next = Some(question);
        desk.1.notify_one();
    }

    /// Nobody wants to know any more.
    pub fn hush(&mut self) {
        if let Some(desk) = &self.desk {
            let mut on = desk.0.lock().expect("nobody panics at the desk");
            (on.next, on.answer) = (None, None);
        }
        self.hushed = self.asked;
        self.last = None;
    }

    /// The newest that is known, also if it is of a question some frames ago.
    pub fn answer(&self) -> Option<Answer> {
        let desk = self.desk.as_ref()?;
        let on = desk.0.lock().expect("nobody panics at the desk");
        on.answer.clone().filter(|a| a.of > self.hushed)
    }

    /// The same, if it is still true of the last question: no throw is promised what only
    /// a slower one before it would have done.
    pub fn answer_that_holds(&self) -> Option<Answer> {
        let last = self.last.as_ref()?.throw();
        self.answer().filter(|a| alike(a.throw, last))
    }

    /// The speed for a throw with the speed `v` at `at`, after `told` was said: the one of
    /// which that is true, if the hand has not changed much since. From where it is let go
    /// now, `help` bends that the little that is still missing.
    pub fn as_told(
        told: Option<&Answer>,
        v: Vec3,
        at: Option<(u32, Vec3)>,
        help: impl Fn(Vec3) -> Option<Vec3>,
    ) -> Option<Vec3> {
        at?;
        let told = told.filter(|a| a.end != End::Open && alike(a.throw, (v, at)))?;
        Some(match told.helped {
            Some(w) => help(w).unwrap_or(w),
            None => told.throw.0,
        })
    }

    /// Whether that is all there is to say about the last question.
    #[cfg(test)]
    pub fn is_done(&self) -> bool {
        self.answer()
            .is_some_and(|a| a.of == self.asked && a.end != End::Open)
    }
}

impl Drop for Coming {
    fn drop(&mut self) {
        if let Some(desk) = &self.desk {
            desk.0.lock().expect("nobody panics at the desk").closed = true;
            desk.1.notify_one();
        }
    }
}

fn work((desk, bell): &(Mutex<Desk>, Condvar)) {
    crate::turns::after_the_picture();
    loop {
        let q = {
            let mut on = desk.lock().expect("nobody panics at the desk");
            loop {
                if on.closed {
                    return;
                }
                if let Some(q) = on.next.take() {
                    break q;
                }
                on = bell.wait(on).expect("nobody panics at the desk");
            }
        };
        let throw = q.throw();
        let mut all = q.all;
        let to = q.at.and_then(|(at, push)| help(&all, q.id, at, push));
        if let Some(b) = all.list.iter_mut().find(|b| b.id == q.id) {
            b.v = to.unwrap_or(b.v);
        }
        let mut way = Way::new(all, q.id);
        let (begun, mut said) = (Instant::now(), Instant::now());
        loop {
            for _ in 0..20 {
                way.go();
            }
            let newer = begun.elapsed() > LEAST && {
                let on = desk.lock().expect("nobody panics at the desk");
                on.next.is_some() || on.closed
            };
            if newer || way.done() || said.elapsed() > PART {
                said = Instant::now();
                let answer = Answer {
                    of: q.of,
                    throw,
                    helped: to,
                    id: q.id,
                    about: way.about,
                    line: Arc::new(way.line.clone()),
                    end: way.end,
                };
                let mut on = desk.lock().expect("nobody panics at the desk");
                // Broken off, it does not take the place of a whole one of nearly the same.
                let whole = |a: &Answer| {
                    let same = a.id == q.id && a.end != End::Open;
                    same && alike(a.throw, throw)
                };
                if way.done() || !on.answer.as_ref().is_some_and(whole) {
                    on.answer = Some(answer);
                }
            }
            if newer || way.done() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_core::belt_run::{Body, Look, SUN};
    use cosmos_reference::planets::{HORIZONS_DAY, World, radius_of, whole_on};
    use cosmos_reference::whole::SUN_RADIUS;

    /// A star beside Jupiter, thrown nearly at that: slowly it falls into the Sun, and
    /// faster it is helped to hit Jupiter.
    fn throw(fast: f64) -> (System, u32, Option<(u32, Vec3)>) {
        let list = whole_on(1, 1, HORIZONS_DAY).bodies;
        let mut all = System::new(1.0, SUN_RADIUS, list);
        let j = *all.get(World::Jupiter.id()).unwrap();
        let r = j.r + Vec3::new(0.5, -0.45, 0.0);
        let to = (j.r - r) * (1.0 / (j.r - r).norm());
        let v = (to + Vec3::new(-to.y, to.x, 0.0) * 0.06) * fast;
        let radius = radius_of(Look::STAR, 0.5);
        let look = Look::STAR;
        all.list.push(Body {
            id: 100,
            look,
            gm: 0.5,
            radius,
            r,
            v,
        });
        (all, 100, Some((j.id, v)))
    }

    fn told(c: &Coming) -> Option<u32> {
        match c.answer_that_holds()?.end {
            End::Hits { what, .. } => Some(what),
            _ => None,
        }
    }

    fn wait(c: &Coming) {
        let begun = Instant::now();
        while !c.is_done() {
            assert!(begun.elapsed().as_secs() < 20, "no answer");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// What was true of a slower throw is not said of a faster one that is helped to hit
    /// something else, and then what that will do is said.
    #[test]
    fn no_throw_is_promised_what_a_slower_one_would_do() {
        let mut c = Coming::default();
        let ask = |c: &mut Coming, fast| {
            let (all, id, at) = throw(fast);
            c.ask(all, id, at);
        };
        ask(&mut c, 0.8);
        wait(&c);
        assert_eq!(told(&c), Some(SUN));
        ask(&mut c, 2.3);
        // There is no answer to this yet, or already the right one.
        assert_ne!(told(&c), Some(SUN));
        wait(&c);
        assert_eq!(told(&c), Some(World::Jupiter.id()));
        // Nearly as fast the same is said until that is known.
        ask(&mut c, 2.4);
        assert_eq!(told(&c), Some(World::Jupiter.id()));
        // And at rest it is no throw.
        let (all, id, _) = throw(2.4);
        c.ask(all, id, None);
        assert_ne!(told(&c), Some(World::Jupiter.id()));
    }

    /// Near the speed at which it just can be helped, a little more or less of it decides
    /// between Jupiter and the Sun. The throw does what was said all the same, also from
    /// some frames further on.
    #[test]
    fn a_throw_does_what_was_told() {
        let (mut jupiter, mut sun) = (0, 0);
        for k in 0..24 {
            let fast = 1.9 + 0.03 * k as f64;
            let mut c = Coming::default();
            let (all, id, at) = throw(fast);
            c.ask(all, id, at);
            wait(&c);
            let answer = c.answer().unwrap();
            for more in [0.95, 1.05] {
                let (mut all, id, at) = throw(fast * more);
                let b = all.list.iter_mut().find(|b| b.id == id).unwrap();
                b.r += b.v * 5e-4;
                let v = b.v;
                let with = |v: Vec3| {
                    let mut all = all.clone();
                    all.list.iter_mut().find(|b| b.id == id).unwrap().v = v;
                    all
                };
                let (to, push) = at.unwrap();
                let bend = |v: Vec3| help(&with(v), id, to, push);
                let v = Coming::as_told(Some(&answer), v, at, bend).expect("it is alike");
                let mut way = Way::new(with(v), id);
                while !way.done() {
                    way.go();
                }
                let (End::Hits { what: is, .. }, End::Hits { what: said, .. }) =
                    (way.end, answer.end)
                else {
                    panic!("{fast}: {:?}, and told was {:?}", way.end, answer.end)
                };
                assert_eq!(is, said, "{fast} times {more}");
                jupiter += usize::from(said == to);
                sun += usize::from(said == SUN);
            }
        }
        assert!(jupiter > 5 && sun > 5, "{jupiter} and {sun}");
        // Another throw is not bound to it.
        let (all, id, at) = throw(1.9);
        let mut c = Coming::default();
        c.ask(all, id, at);
        wait(&c);
        let (_, _, at) = throw(3.0);
        let v = at.unwrap().1;
        assert_eq!(Coming::as_told(c.answer().as_ref(), v, at, |_| None), None);
    }
}
