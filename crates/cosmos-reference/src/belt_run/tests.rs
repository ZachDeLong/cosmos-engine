use super::*;
use crate::belt::moment;
use cosmos_core::Vec3;
use cosmos_core::belt_run::DAY;
use cosmos_core::hash::StableHasher;
use cosmos_core::rng::Rng;

/// The kernel's twin in f32, with few asteroids.
#[derive(Clone)]
struct Few {
    h: Heavies,
    all: Vec<Asteroid>,
    before: f64,
    /// How many more moments there is room for.
    room: usize,
    /// How often the bodies were changed, and room given back.
    changes: usize,
    given: usize,
}

impl Few {
    /// The bodies change from `now`, which ends a step of `before`.
    fn turn(&mut self, now: &Moment<f32>, before: f64, turn: &Turn) {
        for a in &mut self.all {
            a.settle(before as f32, now, &turn.slots);
            if turn.push != Push::NONE {
                a.push::<f32>(&turn.push);
            }
        }
    }
}

impl Stepper for Few {
    type Kept = (Heavies, Vec<Asteroid>, f64);

    fn heavies(&self) -> &Heavies {
        &self.h
    }

    fn until(&mut self, tick: Option<u64>) {
        self.h.until(tick);
    }

    fn advance(&mut self, steps: usize, _: Option<f64>) -> Vec<(u64, Ended)> {
        let mut out = vec![];
        for _ in 0..steps {
            let (sun, dt) = (self.h.sun(), self.h.dt());
            let (now, before) = moment::<f32>(sun, dt, &self.h.moons.list, self.before);
            let done = self.h.step_in_place();
            let (next, last) = moment::<f32>(sun, self.h.dt(), &done.there, dt);
            for a in &mut self.all {
                a.step(before as f32, &now, &next);
            }
            self.before = dt;
            if let Some(t) = done.turn {
                self.turn(&next, last, &t);
                // As it always was: the length of the next step, though nothing is owed.
                self.before = if self.h.whole.is_some() {
                    self.h.dt()
                } else {
                    dt
                };
            }
            out.extend(done.ended);
        }
        out
    }

    fn change(&mut self, deed: &Deed) {
        let h = &self.h;
        let (now, before) = moment::<f32>(h.sun(), h.dt(), &h.moons.list, self.before);
        let mut new = self.h.clone();
        let turn = change(&mut new, deed).unwrap();
        self.turn(&now, before, &turn);
        self.h = new;
        self.before = self.h.dt();
        self.changes += 1;
    }

    fn give_back(&mut self) {
        self.given += 1;
    }

    fn keep(&mut self, old: Option<Self::Kept>) -> Option<Self::Kept> {
        if old.is_none() {
            self.room = self.room.checked_sub(1)?;
        }
        Some((self.h.clone(), self.all.clone(), self.before))
    }

    fn go_to(&mut self, m: &Self::Kept) {
        (self.h, self.all, self.before) = m.clone();
    }

    fn hash(&self) -> u64 {
        let mut h = StableHasher::default();
        for a in &self.all {
            a.words.iter().for_each(|&w| h.u32(w));
            h.u32(a.tag);
        }
        h.finish()
    }
}

/// Until the last step that ends so many days after the start.
fn before(days: u64) -> Goal {
    Goal::before(days * DAY)
}

const FEW: usize = 40;

/// Says it has 100 million asteroids, so that moments 40 steps apart are kept.
fn new(keeps: usize, room: usize) -> Run<Few> {
    let start = start(3, 100_000_000);
    open(Record::new(start, here()).unwrap(), None, keeps, room)
}

fn here() -> Receipt {
    Receipt {
        revision: "a test".into(),
        ..Receipt::default()
    }
}

fn open(record: Record, last: Option<Last>, keeps: usize, room: usize) -> Run<Few> {
    let h = heavies(record.start());
    let few = Start {
        asteroids: FEW as u64,
        ..record.start().clone()
    };
    let belt = Few {
        before: h.dt(),
        h,
        all: block(&few, 0),
        room,
        changes: 0,
        given: 0,
    };
    let mut run = Run::new(belt, record, last, here(), keeps);
    run.begin().unwrap();
    run
}

fn star(id: u32) -> Body {
    Body {
        id,
        look: Look::NONE,
        radius: 0.0,
        gm: 0.5,
        r: Vec3::new(-3.0, -2.1, 1.0),
        v: Vec3::new(1.1, 0.33, -0.33),
    }
}

/// The things a player does, in order.
fn deed(k: usize, run: &Run<Few>) -> Deed {
    let list = &run.belt().h.moons.list;
    let of = |id| list.iter().find(|m| m.id == id).copied();
    match k {
        0 => Deed::Add(star(100)),
        1 => Deed::Mass {
            id: 100,
            before: 0.5,
            after: 0.8,
            radius: 0.0,
        },
        2 => Deed::Move {
            id: 1,
            r: Vec3::new(1.4, 0.3, 0.1),
            v: Vec3::new(-0.1, 0.8, 0.0),
        },
        3 => Deed::Add(Body {
            v: Vec3::new(1.4, 1.0, -0.4),
            ..star(101)
        }),
        4 => Deed::Remove { id: 100 },
        // Jupiter stops, and falls into the Sun.
        _ => {
            let m = of(0).unwrap();
            let v = m.r * -0.1;
            Deed::Move { id: 0, r: m.r, v }
        }
    }
}

type State = (Place, u64, u64);

fn state(run: &Run<Few>) -> State {
    let now = run.now();
    (run.place(), now.bodies, now.belt)
}

/// Play with frames of any length at any speed, and do deed `k` when it is due.
fn play(run: &mut Run<Few>, deeds: std::ops::Range<usize>, seed: u64) {
    let mut g = Rng::new(seed);
    let mut left = 0.0;
    for k in deeds {
        // Not at a time, but at a tick, so that other frames do the same.
        let due = [320, 1100, 1700, 2600, 5200, 6400, 13_000][k];
        // The last step that ends then or before.
        loop {
            left += g.range(0.0, 0.5) * g.uniform();
            let goal = before(due);
            let went = run.go(goal, Some(left), 1 + g.next_u64() as usize % 9);
            let went = went.unwrap();
            left = went.left.min(0.4);
            if went.reached {
                break;
            }
        }
        if k < 6 {
            run.act(deed(k, run)).unwrap();
        }
    }
}

fn whole() -> Run<Few> {
    let mut run = new(6, 6);
    play(&mut run, 0..7, 1);
    run
}

/// Neither the length of a frame nor the speed is in the record, or in what
/// comes of it. A replay takes other batches still, and ends in the same bits.
#[test]
fn frames_and_speed_leave_no_trace() {
    let mut one = whole();
    let end = state(&one);
    let file = one.encode().unwrap();
    // The Sun has swallowed Jupiter.
    let events = one.record().events();
    assert!(events.len() == 7 && !events[6].deed.is_change());
    for seed in 2..6 {
        let mut other = new(3, 3);
        play(&mut other, 0..7, seed);
        assert_eq!(state(&other), end);
        assert_eq!(other.encode().unwrap(), file);
    }
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    for most in [1, 7, 1000] {
        let mut again = open(record.clone(), Some(last), 0, 0);
        assert_eq!(again.ended_the_same(), None);
        let mut deeds = vec![];
        while again.is_behind() {
            deeds.extend(again.go(Goal::ON, None, most).unwrap().deeds);
        }
        assert_eq!(state(&again), end, "{most} steps at a time");
        assert_eq!(again.ended_the_same(), Some(true));
        assert_eq!(again.encode().unwrap(), file);
        assert_eq!(deeds.len(), 7);
    }
}

fn walk(run: &mut Run<Few>, goal: Goal) {
    assert!(run.back_to(goal));
    while !run.seek(goal, 30).unwrap().reached {}
}

/// Back and forth in any way, with room for many moments or few: each place is
/// as it was the first time, nothing is lost, and going on from any place as
/// before ends the same.
#[test]
fn going_back_leaves_no_trace() {
    let mut plain = whole();
    let (end, file) = (state(&plain), plain.encode().unwrap());
    let mut g = Rng::new(8);
    for (keeps, room) in [(1, 1), (2, 2), (6, 6), (40, 40), (6, 3), (6, 1)] {
        let mut run = new(keeps, room);
        play(&mut run, 0..7, 7);
        assert!(run.kept() <= keeps.min(room));
        let mut seen: Vec<(Goal, State)> = vec![];
        for _ in 0..30 {
            let goal = match g.next_u64() % 6 {
                0 => Goal::ON,
                // Just before something that was done.
                1 => {
                    let k = g.next_u64() as usize % 6;
                    Goal::before(run.record().events()[k].tick)
                }
                _ => before(g.next_u64() % 13_500),
            };
            walk(&mut run, goal);
            let now = state(&run);
            let e = run.record().events().get(now.0.events);
            assert!(now.0.tick <= goal.tick && e.is_none_or(|e| e.tick >= now.0.tick));
            match seen.iter().find(|s| s.0 == goal) {
                Some(s) => assert_eq!(s.1, now, "{goal:?}"),
                None => seen.push((goal, now)),
            }
            assert_eq!(run.encode().unwrap(), file, "nothing is lost");
        }
        walk(&mut run, Goal::ON);
        assert_eq!((state(&run), run.is_behind()), (end, false));
        for k in 0..6 {
            // Back to just before deed `k`, and the rest again by hand.
            walk(&mut run, Goal::before(plain.record().events()[k].tick));
            assert_eq!(run.place().events, k);
            let d = deed(k, &run);
            run.act(d).unwrap();
            assert!(!run.is_behind() && run.record().events().len() == k + 1);
            play(&mut run, k + 1..7, 20 + k as u64);
            assert_eq!(state(&run), end, "again from {k}");
            assert_eq!(run.encode().unwrap(), file);
        }
    }
}

#[test]
fn only_something_new_drops_what_came_later() {
    let mut run = whole();
    let file = run.encode().unwrap();
    let tick = run.record().events()[2].tick;
    walk(&mut run, Goal::before(tick));
    let there = run.place();
    assert_eq!(run.next_id(), 101);
    // Refused: a body that is not there, a wrong number, on top of Jupiter.
    let jupiter = run.belt().h.moons.list[0].r;
    let near = Body {
        r: jupiter + Vec3::new(0.001, 0.0, 0.0),
        ..star(101)
    };
    for bad in [
        Deed::Remove { id: 5 },
        Deed::Add(star(102)),
        Deed::Add(near),
    ] {
        run.act(bad).unwrap_err();
        assert_eq!((run.place(), run.encode().unwrap()), (there, file.clone()));
    }
    // Playing on does it all again.
    run.go(Goal::ON, None, 200).unwrap();
    assert!(run.is_behind() && run.place().events > 2);
    assert_eq!(run.encode().unwrap(), file);
    walk(&mut run, Goal::before(tick));
    run.act(Deed::Add(star(101))).unwrap();
    assert_eq!(run.record().events().len(), 3);
    assert_eq!((run.record().end(), run.is_behind()), (tick, false));
    assert!(run.keeps.iter().all(|k| k.place.tick <= tick));

    // A record that ends with something done is not added to by going there.
    let (end, short) = (state(&run), run.encode().unwrap());
    for goal in [Goal::ON, before(300), Goal::ON, Goal::ON] {
        walk(&mut run, goal);
    }
    assert_eq!((state(&run), run.encode().unwrap()), (end, short));
    walk(&mut run, before(300));
    while !run.go(Goal::ON, Some(5.0), 1000).unwrap().reached {}
    assert_eq!(state(&run), end);

    // Or it is dropped without anything in its place.
    walk(&mut run, before(700));
    run.forget_later();
    assert!(!run.is_behind() && run.record().events().len() == 1);
    run.go(Goal::ON, None, 50).unwrap();
    let mut plain = new(6, 6);
    play(&mut plain, 0..1, 3);
    while plain.place().steps < run.place().steps {
        plain.go(Goal::ON, None, 1).unwrap();
    }
    assert_eq!(state(&plain), state(&run));
    assert_eq!(plain.encode().unwrap(), run.encode().unwrap());

    assert!(run.start_again());
    assert_eq!(
        (run.place(), run.record().events().len()),
        (Place::default(), 0)
    );
    play(&mut run, 0..7, 5);
    assert_eq!(run.encode().unwrap(), file);
}

/// Without room for a moment the belt is made again.
#[test]
fn without_a_kept_moment_the_belt_is_made_again() {
    let mut plain = whole();
    let mut run = new(4, 0);
    play(&mut run, 0..7, 9);
    assert_eq!(run.kept(), 0);
    let goal = Goal::before(run.record().events()[1].tick);
    assert!(!run.back_to(goal));
    let file = run.encode().unwrap();
    let belt = open(run.record().clone(), None, 0, 0).belt;
    run.make_again(belt);
    run.begin().unwrap();
    walk(&mut run, goal);
    assert_eq!(run.place().events, 1);
    assert_eq!(run.encode().unwrap(), file, "it still knows the end");
    walk(&mut run, Goal::ON);
    assert_eq!(state(&run), state(&plain));
    assert_eq!(file, plain.encode().unwrap());
}

/// A file may hold 65,536 changes at one tick, and each goes over the whole belt.
/// They are counted like steps, so a frame does no more than its share, and it
/// makes no difference where they are broken off.
#[test]
fn many_changes_at_one_tick_are_spread_over_calls() {
    let mut live = new(2, 2);
    live.go(before(640), None, 100).unwrap();
    for k in 0..1000 {
        let m = live.belt().h.moons.list[1];
        let r = m.r * (1.0 + 1e-3 * (k % 2) as f64) + Vec3::new(1e-5, 0.0, 0.0);
        live.act(Deed::Move { id: 1, r, v: m.v }).unwrap();
    }
    live.go(before(1280), None, 100).unwrap();
    let (end, file) = (state(&live), live.encode().unwrap());
    let (record, last) = Record::decode(&file).unwrap();
    for most in [1, 7, 100] {
        let mut run = open(record.clone(), Some(last), 1, 1);
        let mut calls = 0;
        while run.is_behind() {
            let (steps, changes) = (run.place().steps, run.belt().changes);
            let went = run.go(Goal::ON, None, most).unwrap();
            let did = run.belt().changes - changes;
            assert!(did + (run.place().steps - steps) as usize <= most);
            assert_eq!(went.reached, !run.is_behind());
            calls += 1;
        }
        assert!(
            calls >= 1020 / most && state(&run) == end,
            "{most} at a time"
        );
        // In the middle of them there is nowhere to stop.
        walk(&mut run, before(641));
        assert_eq!(run.place().events, 1000);
        walk(&mut run, before(640));
        assert_eq!(run.place().events, 0);
    }
}

/// Room is given back while a run goes on, the start last, and going back works
/// with what is left.
#[test]
fn moments_can_be_given_back_while_it_runs() {
    let mut run = new(8, 99);
    play(&mut run, 0..7, 4);
    let (end, file) = (state(&run), run.encode().unwrap());
    assert!(run.kept() > 5 && run.belt().given == 0);
    for (most, kept) in [(5, 5), (2, 2), (1, 1), (0, 0)] {
        run.allow(most);
        assert_eq!((run.kept(), run.held()), (kept, kept));
        assert!(run.belt().given > 0);
        if kept > 0 {
            assert_eq!(run.keeps[0].place, Place::default());
            walk(&mut run, before(1700));
            walk(&mut run, Goal::ON);
            assert_eq!((state(&run), run.encode().unwrap()), (end, file.clone()));
            assert!(run.held() <= most);
        }
    }
    assert!(!run.back_to(before(1700)));
    // More again, later.
    let given = run.belt().given;
    run.allow(3);
    run.go(Goal::ON, None, 200).unwrap();
    assert!(run.kept() > 0 && run.belt().given == given);
}

/// Two bodies put into one place would be one a step later, and nobody would
/// know why.
#[test]
fn nothing_is_put_on_top_of_another_body() {
    let mut run = new(2, 2);
    run.act(Deed::Add(star(100))).unwrap();
    let e = run.act(Deed::Add(star(101))).unwrap_err();
    assert!(e.contains("too close"), "{e}");
    let Moon { r, v, .. } = run.belt().h.moons.list[0];
    run.act(Deed::Move { id: 1, r, v }).unwrap_err();
    assert_eq!(run.record().events().len(), 1);
}

/// The moments that are kept: never too many, the start always, and those
/// before a throw longer than others.
#[test]
fn moments_are_spread_over_the_run() {
    let mut run = new(8, 8);
    play(&mut run, 0..5, 4);
    while !run.go(before(90_000), None, 20).unwrap().reached {}
    let at: Vec<u64> = run.keeps.iter().map(|k| k.place.steps).collect();
    let now = run.place().steps;
    println!("{now} steps, kept at {at:?}");
    assert!(at.len() == 8 && at[0] == 0 && at.is_sorted());
    assert!(run.keeps.iter().any(|k| k.thrown));
    let gaps = at.windows(2).map(|w| w[1] - w[0]).chain([now - at[7]]);
    assert!(gaps.max().unwrap() < now / 2);
}

#[test]
fn a_forged_run_is_refused_or_stopped() {
    let mut run = whole();
    let file = run.encode().unwrap();
    let (record, last) = Record::decode(&file).unwrap();
    let forge = |change: &dyn Fn(usize, &mut Event)| {
        let mut new = Record::new(record.start().clone(), here()).unwrap();
        for (k, e) in record.events().iter().enumerate() {
            let mut e = *e;
            change(k, &mut e);
            new.push(e.tick, e.deed).unwrap();
        }
        new.reach(record.end());
        new
    };
    let long = Duration::from_secs(60);
    rehearse(&forge(&|_, _| {}), last, long).unwrap();
    type Forge<'a> = &'a dyn Fn(usize, &mut Event);
    let cases: [Forge; 4] = [
        // In the middle of a step.
        &|k, e| e.tick += (k == 0) as u64 * 5 * DAY,
        // Jupiter ends a day early, or never was thrown that hard.
        &|k, e| e.tick -= (k == 6) as u64 * DAY,
        &|k, e| {
            if let (5, Deed::Move { v, .. }) = (k, &mut e.deed) {
                *v = *v * 1.001;
            }
        },
        // Another star, so the bodies end elsewhere.
        &|k, e| {
            if let (3, Deed::Add(b)) = (k, &mut e.deed) {
                b.v.x *= 1.0 + 1e-15;
            }
        },
    ];
    for (k, change) in cases.iter().enumerate() {
        let bad = forge(change);
        rehearse(&bad, last, long).unwrap_err();
        // Without the rehearsal the replay finds it, and then stays put.
        let mut run = open(bad, Some(last), 2, 2);
        let mut e = None;
        while run.is_behind() && e.is_none() {
            e = run.go(Goal::ON, None, 100).err();
        }
        assert!(e.is_some() || k > 1);
        match e {
            None => assert_eq!(run.ended_the_same(), Some(false)),
            Some(e) => {
                assert!(e.contains("stopped") && run.halted().is_some());
                run.go(Goal::ON, None, 1).unwrap_err();
                run.act(Deed::Remove { id: 1 }).unwrap_err();
                assert!(!run.back_to(before(0)) && run.encode().is_err());
                assert!(run.start_again() && run.halted().is_none());
            }
        }
    }
    // Another belt from the same seed.
    let mut start = record.start().clone();
    start.hash ^= 1;
    let h = heavies(&start);
    let belt = Few {
        before: h.dt(),
        h,
        all: vec![],
        room: 1,
        changes: 0,
        given: 0,
    };
    let bad = Record::new(start, here()).unwrap();
    let e = Run::new(belt, bad, None, here(), 1).begin().unwrap_err();
    assert!(e.contains("another belt"), "{e}");
}

/// A file that promises an end which never comes is not waited for: the replay stops there,
/// wherever that is, and whatever the player wants of it.
#[test]
fn an_end_that_never_comes_is_not_waited_for() {
    let mut run = whole();
    let file = run.encode().unwrap();
    let (record, last) = Record::decode(&file).unwrap();
    let id = record.start().bodies.last().unwrap().id;
    let mut tried = 0;
    let moments = [0, 1, 5, 64, 320, 1700, 6400, record.end() - 1, record.end()];
    for (tick, how) in moments
        .into_iter()
        .flat_map(|t| [End::HitPlanet, End::Escaped].map(|how| (t, how)))
    {
        let mut bad = Record::new(record.start().clone(), here()).unwrap();
        for e in record.events().iter().take_while(|e| e.tick <= tick) {
            if bad.push(e.tick, e.deed).is_err() {
                break;
            }
        }
        if bad.push(tick, Deed::Ended { id, how }).is_err() {
            continue;
        }
        bad.reach(record.end());
        tried += 1;
        for wish in [Goal::ON, Goal::before(tick), Goal::before(record.end())] {
            let mut run = open(bad.clone(), Some(last), 2, 2);
            let mut calls = 0;
            loop {
                calls += 1;
                assert!(calls < 20_000, "{tick} {how:?} is waited for");
                match run.seek(wish, 100) {
                    Err(e) => break assert!(e.contains("stopped"), "{e}"),
                    // Before that moment nothing is wrong yet.
                    Ok(went) if went.reached => {
                        assert!(wish != Goal::ON, "{tick} {how:?} went by");
                        assert!(run.place().tick <= tick, "{tick} {how:?} went by");
                        break;
                    }
                    Ok(_) => {}
                }
            }
        }
    }
    assert_eq!(tried, 8, "files that can be opened, the others are refused");
}

/// Another mass can make close bodies circle each other faster, so it is refused
/// where a move to the same place would be.
#[test]
fn a_mass_change_among_close_bodies_is_refused() {
    let mut run = new(2, 2);
    let light = |id, x| Body {
        id,
        look: Look::NONE,
        radius: 0.0,
        gm: 0.0,
        r: Vec3::new(3.0 + x, 0.0, 0.0),
        v: Vec3::new(0.0, 0.5, 0.0),
    };
    // They pass each other at a fifth of the distance that is allowed.
    let mut other = light(101, 1.2 * NEAREST);
    other.v.x = -1.0;
    other.r.y = 0.2 * NEAREST;
    run.act(Deed::Add(light(100, 0.0))).unwrap();
    run.act(Deed::Add(other)).unwrap();
    let mass = |after| Deed::Mass {
        id: 100,
        before: 0.0,
        after,
        radius: 0.0,
    };
    let mut h = run.belt().h.clone();
    change(&mut h, &mass(1.0)).unwrap();
    // The same bodies when they are nearest.
    let mut h = run.belt().h.clone();
    for m in &mut h.moons.list {
        m.r.x += m.v.x * NEAREST;
    }
    let was = h.moons.list.clone();
    let e = change(&mut h, &mass(100.0)).unwrap_err();
    assert!(e.contains("too close") && h.moons.list == was, "{e}");
    // And in a run: refused, with nothing changed.
    run.belt_mut().h = h;
    let events = run.record().events().len();
    let e = run.act(mass(100.0)).unwrap_err();
    assert!(e.contains("too close") && run.record().events().len() == events);
}

/// Two heavy stars that are put down at rest fall round each other without
/// touching, and would for ever. The run ends at the same step whatever the
/// frames, live and replayed, and a file that goes on from there is refused.
#[test]
fn a_pass_that_would_never_end_ends_the_run() {
    let heavy = |id, x, vy| Body {
        id,
        look: Look::NONE,
        radius: 0.0,
        gm: 100.0,
        r: Vec3::new(5.0 + x, 0.0, 0.0),
        v: Vec3::new(0.0, vy, 0.0),
    };
    let play = |frames: &dyn Fn(usize) -> (Option<f64>, usize)| {
        let mut run = new(4, 4);
        run.go(before(200), None, 10).unwrap();
        run.act(Deed::Add(heavy(100, 0.0, 0.0))).unwrap();
        run.go(before(210), None, 100).unwrap();
        let (at, v) = (run.belt().h.moons.list[2].r, run.belt().h.moons.list[2].v);
        let mut other = heavy(101, 0.0, 0.0);
        other.r = at + Vec3::new(1.01 * NEAREST, 0.0, 0.0);
        // Nearest at some 1e-4, twice the distance at which they touch.
        other.v = v + Vec3::new(0.0, 0.3 * (200.0 / NEAREST).sqrt(), 0.0);
        run.act(Deed::Add(other)).unwrap();
        let begun = Instant::now();
        for k in 0..100_000 {
            let (time, most) = frames(k);
            if run.go(Goal::ON, time, most).unwrap().stuck {
                return run;
            }
            assert!(begun.elapsed() < Duration::from_secs(60));
        }
        panic!("it went on and on");
    };
    let mut run = play(&|_| (None, 100));
    let end = state(&run);
    let file = run.encode().unwrap();
    println!("stuck at {:?}", end.0);
    let frames: [&dyn Fn(usize) -> (Option<f64>, usize); 2] =
        [&|_| (None, 1), &|k| (Some(0.01 * (k % 7) as f64), 3)];
    for frames in frames {
        let mut other = play(frames);
        assert_eq!(state(&other), end);
        assert_eq!(other.encode().unwrap(), file);
    }
    // It costs nothing to ask again, and the run is not lost.
    let begun = Instant::now();
    for _ in 0..1000 {
        assert!(run.go(Goal::ON, Some(1.0), 10).unwrap().stuck);
    }
    assert!(begun.elapsed() < Duration::from_secs(1));
    assert_eq!((state(&run), run.halted()), (end, None));
    walk(&mut run, before(100));
    walk(&mut run, Goal::ON);
    assert_eq!(state(&run), end);

    // Opened again it plays to there, and gets stuck in the same way.
    let (record, last) = Record::decode(&file).unwrap();
    rehearse(&record, last, Duration::from_secs(60)).unwrap();
    let mut again = open(record.clone(), Some(last), 1, 1);
    while again.is_behind() {
        assert!(!again.go(Goal::ON, None, 9).unwrap().stuck);
    }
    assert_eq!(again.ended_the_same(), Some(true));
    assert!(again.go(Goal::ON, None, 9).unwrap().stuck);

    // A file that says it went on is refused with the same words, and soon.
    let mut longer = record;
    longer.reach(MAX_TICK);
    let begun = Instant::now();
    let e = rehearse(&longer, last, Duration::from_secs(60)).unwrap_err();
    assert_eq!(e, TOO_CLOSE);
    let mut run = open(longer, Some(last), 1, 1);
    let e = loop {
        if let Err(e) = run.go(Goal::ON, None, 100) {
            break e;
        }
    };
    assert_eq!((e.as_str(), run.halted()), (TOO_CLOSE, Some(TOO_CLOSE)));
    assert!(begun.elapsed() < Duration::from_secs(20));

    // Taking one of them out lets the run go on.
    again.act(Deed::Remove { id: 101 }).unwrap();
    assert!(!again.go(Goal::ON, None, 9).unwrap().stuck);
}

/// Two stars that circle each other, as close as they may be put down, and one
/// that skims the Sun: slow for the processor, but not for ages.
#[test]
fn no_change_makes_a_step_take_ages() {
    let mut h = Heavies::new(planets());
    let a = Body {
        r: Vec3::new(3.0, 0.0, 0.0),
        v: Vec3::new(0.0, 0.5, 0.0),
        ..star(100)
    };
    change(&mut h, &Deed::Add(a)).unwrap();
    let mut b = Body { id: 101, ..a };
    b.r.x += 0.5 * NEAREST;
    assert!(change(&mut h, &Deed::Add(b)).is_err());
    b.r.x = a.r.x + 1.001 * NEAREST;
    b.v.y += (1.0 / NEAREST).sqrt();
    change(&mut h, &Deed::Add(b)).unwrap();
    let d = 1.001 * NEAREST;
    let v = Vec3::new(0.0, (1.0 / d).sqrt(), 0.0);
    let r = Vec3::new(d, 0.0, 0.0);
    change(&mut h, &Deed::Move { id: 1, r, v }).unwrap();
    let begun = Instant::now();
    let from = h.tick;
    while h.tick < from + 64 * DAY {
        h.step();
    }
    let took = begun.elapsed();
    println!("65 days take {took:?}");
    assert!(
        h.moons.list.len() == 4 && took < Duration::from_secs(2),
        "{took:?}"
    );
}

mod whole;

/// A run that the release candidate 0.4-b saved, with two stars, before all planets were
/// bodies: it opens, its bodies end as they did, and it is written as it was.
#[test]
fn a_run_of_an_earlier_program_ends_as_it_did() {
    let file = include_bytes!("../../tests/old-run.cosmosbelt");
    let (record, last) = Record::decode(file).unwrap();
    assert!(!record.is_whole());
    assert_eq!(
        record
            .events()
            .iter()
            .filter(|e| e.deed.is_change())
            .count(),
        2
    );
    let mut run = Run::new(
        heavies(record.start()),
        record.clone(),
        Some(last),
        here(),
        0,
    );
    while run.is_behind() {
        run.go(Goal::ON, None, 1000).unwrap();
    }
    assert_eq!(hash_of(run.belt().heavies()), last.bodies);
    assert_eq!(record.encode(last), file);
}
