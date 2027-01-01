use super::*;
use cosmos_reference::planets::place;

const SIZE: (u32, u32) = (1920, 1080);
const FRAME: f64 = 1.0 / 60.0;

/// The planets on their table orbits, and a star that comes by.
struct Sky {
    date: f64,
    /// Years a second that are asked for.
    speed: f64,
    star: bool,
}

const STAR: Who = Who::Run(100);

impl Sky {
    fn new() -> Self {
        Self {
            date: 2_461_396.5,
            speed: 1.0,
            star: true,
        }
    }

    fn things(&self) -> Vec<Thing> {
        let thing = |who, r, radius, gm, star| Thing {
            who,
            r,
            radius,
            gm,
            star,
            color: [1.0; 3],
            face: None,
            name: "",
        };
        let mut all = vec![thing(Who::Sun, DVec3::ZERO, sun_radius(), 1.0, true)];
        let world = |who, w: World| {
            let r = place(w, self.date);
            let km = w.facts().radius_km;
            thing(who, DVec3::new(r.x, r.y, r.z), km / UNIT_KM, w.gm(), false)
        };
        all.extend((0..).zip(World::GIANTS).map(|(k, w)| world(Who::Run(k), w)));
        all.extend(World::DRAWN.map(|w| world(Who::Drawn(w), w)));
        if self.star {
            let years = (self.date - 2_461_396.5) / 365.25;
            let r = DVec3::new(-1.6 + 0.6 * years, -0.9, 0.1);
            all.push(thing(STAR, r, 0.6 * sun_radius(), 0.5, true));
        }
        all
    }

    /// A frame, as the window makes it.
    fn frame(&mut self, f: &mut Flight, dt: f64) -> Vec<Thing> {
        self.date += dt * f.pace().min(self.speed) * 365.25;
        let all = self.things();
        f.update(dt, self.speed, &all);
        all
    }

    fn arrive(&mut self, f: &mut Flight) -> usize {
        let mut n = 0;
        while f.flies() {
            self.frame(f, FRAME);
            n += 1;
            assert!(n < 1000, "it never arrives");
        }
        n
    }
}

/// Follows a camera and finds jumps: in the way it looks, and in where it is. At
/// a year a second planets race by, so its way is measured from the body from
/// which it is least against the distance to that.
#[derive(Default)]
struct Watch {
    last: Option<([f64; 2], Vec<Seen>)>,
    /// Most degrees turned in a frame.
    turn: f64,
    /// Most of the height gone in a frame, and by how much that changed.
    way: f64,
    jerk: f64,
}

/// A body, the eye from there, and how that changed in the last frame.
#[derive(Clone, Copy)]
struct Seen {
    who: Who,
    from: DVec3,
    v: Option<DVec3>,
}

impl Watch {
    fn see(&mut self, f: &Flight, all: &[Thing], what: &str) {
        let (eye, back) = (f.eye(), f.back);
        let (mut way, mut jerk) = (f64::INFINITY, f64::INFINITY);
        let mut next = vec![];
        for t in all {
            let from = eye - t.r;
            assert!(
                from.length() > t.closest(from) * (1.0 - 1e-9),
                "{what}: in {:?}",
                t.who
            );
            let was = self
                .last
                .as_ref()
                .and_then(|l| l.1.iter().find(|s| s.who == t.who));
            let v = was.map(|w| from - w.from);
            if let (Some(v), Some(w)) = (v, was) {
                let high = from.length().min(w.from.length()) - t.radius;
                way = way.min(v.length() / high);
                jerk = jerk.min(w.v.map_or(0.0, |u| (v - u).length() / high));
            }
            next.push(Seen {
                who: t.who,
                from,
                v,
            });
        }
        if let Some((b0, _)) = &self.last {
            let turn = (toward(b0[0], b0[1]).dot(toward(back[0], back[1]))).min(1.0);
            self.turn = self.turn.max(turn.acos().to_degrees());
            self.way = self.way.max(way);
            self.jerk = self.jerk.max(jerk);
        }
        self.last = Some((back, next));
    }
}

/// Between any two bodies, with the planets under way: no jump, nothing flown
/// through, and there in a few seconds with the body in the middle of the image,
/// filling two thirds of its height.
#[test]
fn flights_go_everywhere_without_a_jump() {
    let mut sky = Sky::new();
    let names: Vec<Who> = sky.things().iter().map(|t| t.who).collect();
    let mut most = (0.0f64, 0.0f64, 0.0f64, 0);
    for &from in &names {
        for &to in names.iter().filter(|w| **w != from) {
            sky.date = 2_461_396.5;
            let mut f = Flight::new();
            f.update(0.0, 1.0, &sky.things());
            f.fly(from, &sky.things());
            sky.arrive(&mut f);
            f.fly(to, &sky.things());
            let what = format!("{from:?} to {to:?}");
            let mut watch = Watch::default();
            let mut n = 0;
            while f.flies() {
                let all = sky.frame(&mut f, FRAME);
                watch.see(&f, &all, &what);
                n += 1;
            }
            for _ in 0..60 {
                let all = sky.frame(&mut f, FRAME);
                watch.see(&f, &all, &what);
            }
            assert!(watch.turn < 5.0, "{what}: {}° in a frame", watch.turn);
            assert!(watch.way < 0.12, "{what}: {} in a frame", watch.way);
            assert!(watch.jerk < 0.03, "{what}: jerk {}", watch.jerk);
            most.0 = most.0.max(watch.turn);
            most.1 = most.1.max(watch.way);
            most.2 = most.2.max(watch.jerk);
            most.3 = most.3.max(n);
            let all = sky.things();
            let view = f.view(SIZE);
            let t = find(&all, to).unwrap();
            let [x, y, _] = view.place(t.r).unwrap();
            assert!(
                (x - 960.0).abs() < 0.01 && (y - 540.0).abs() < 0.01,
                "{what}"
            );
            let fills = 2.0 * view.pixels(t) / 1080.0;
            assert!((fills - FILLS).abs() < 0.04, "{what}: {fills}");
        }
    }
    println!("{most:?}");
    assert!(most.3 as f64 * FRAME < LONGEST + 0.1, "{} frames", most.3);
}

#[test]
fn saturn_is_four_seconds_away() {
    let mut sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    f.fly(Who::Run(1), &sky.things());
    let n = sky.arrive(&mut f) as f64 * FRAME;
    assert!((3.2..4.5).contains(&n), "{n} s");
    // Its night can be seen, and most of its day.
    let all = sky.things();
    let r = find(&all, Who::Run(1)).unwrap().r;
    let light = (f.eye() - r).normalize().dot(-r.normalize());
    assert!((0.3..0.85).contains(&light), "{light}");
}

/// Time runs hours a second at a planet and as asked for elsewhere, also at the
/// Sun, and changes smoothly in between.
#[test]
fn the_clock_slows_at_planets_only() {
    let mut sky = Sky::new();
    let hours = |f: &Flight, all: &[Thing]| calm(f.eye(), all) * 365.25 * 24.0;
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    assert!(calm(f.eye(), &sky.things()) > 5.0);
    for who in [0, 1, 2, 3]
        .map(Who::Run)
        .into_iter()
        .chain(World::DRAWN.map(Who::Drawn))
    {
        f.fly(who, &sky.things());
        let mut last = f.pace();
        while f.flies() {
            sky.frame(&mut f, FRAME);
            // A second to go from years to hours, and no step in it.
            assert!(
                (f.pace() / last).ln().abs() < 1.0,
                "{who:?}: {last} to {}",
                f.pace()
            );
            last = f.pace();
        }
        let last = hours(&f, &sky.things());
        assert!((0.1..2.0).contains(&last), "{who:?}: {last} hours a second");
    }
    f.fly(Who::Sun, &sky.things());
    sky.arrive(&mut f);
    assert!(
        calm(f.eye(), &sky.things()) > 1.0,
        "at the Sun one can wait"
    );
    for (years, text) in [
        (1.0 / 8766.0, "1 hour a second"),
        (2.5 / 8766.0, "2.5 hours a second"),
        (12.0 / 8766.0, "12 hours a second"),
        (5.0 / 365.25, "5 days a second"),
        (0.25, "3 months a second"),
        (1.0, "1 year a second"),
        (0.0001, "0.9 hours a second"),
        (PACES[0], "10 minutes a second"),
        (PACES[4], "1 week a second"),
        (MONTH, "1 month a second"),
        (200.0, "200 years a second"),
    ] {
        assert_eq!(pace_text(years), text);
    }
}

/// In candidate 11 the planets began to spin as soon as one zoomed out. Time gets
/// slower where the camera comes to a planet, and never faster by itself: not with the wheel,
/// not on a flight away, not among the planets again.
#[test]
fn time_never_gets_faster_by_itself() {
    let mut sky = Sky::new();
    sky.speed = MONTH;
    let mut f = Flight::new();
    // As the window does it: what the camera slows stays slow.
    let run = |sky: &mut Sky, f: &mut Flight, frames: usize| {
        for _ in 0..frames {
            let was = f.pace();
            sky.frame(f, FRAME);
            sky.speed = sky.speed.min(f.most());
            assert!(f.pace() <= was * (1.0 + 1e-9), "{was} to {}", f.pace());
        }
    };
    f.update(0.0, MONTH, &sky.things());
    f.update(1.0, MONTH, &sky.things());
    assert_eq!(f.pace(), MONTH);
    for k in 0..4 {
        f.fly(Who::Run(k), &sky.things());
        run(&mut sky, &mut f, 420);
        assert!(!f.flies() && f.pace() < 1.0 / 365.25, "{}", f.pace());
        for _ in 0..40 {
            f.zoom(-1.0, None, (0.0, 0.0), SIZE, &sky.things());
            run(&mut sky, &mut f, 3);
        }
        while f.back(&sky.things()) {
            run(&mut sky, &mut f, 420);
        }
    }

    // Who asks for more gets it, also beside a planet, and without a jump.
    f.fly(Who::Run(1), &sky.things());
    run(&mut sky, &mut f, 420);
    let was = f.pace();
    let more = next_pace(was, true).unwrap();
    f.allow(more, &sky.things());
    sky.speed = more;
    let mut last = was;
    for _ in 0..180 {
        sky.frame(&mut f, FRAME);
        assert!(f.pace() < 1.1 * last && f.most() > 0.99 * more);
        last = f.pace();
    }
    assert!((last / more - 1.0).abs() < 1e-6, "{last} of {more}");
    // The next planet is calm again.
    f.fly(Who::Run(0), &sky.things());
    sky.arrive(&mut f);
    assert!(f.most() < more && !f.is_roused());

    // A throw is a reason too, by and by, and as fast as it was right for that place before.
    let calm_here = f.most();
    let to = f.rouse(&sky.things());
    assert!(to > 2.0 * calm_here && f.is_roused());
    sky.speed = to;
    last = f.pace();
    for _ in 0..180 {
        sky.frame(&mut f, FRAME);
        assert!(f.pace() < 1.1 * last, "{last} to {}", f.pace());
        last = f.pace();
    }
    assert!(last > 0.9 * to, "{last} of {to}");
}

/// One button goes through paces with a name, from wherever it is, and ends.
#[test]
fn paces_have_names() {
    for (k, p) in PACES.into_iter().enumerate() {
        assert_eq!(next_pace(p, true), PACES.get(k + 1).copied());
        assert_eq!(next_pace(p, false), k.checked_sub(1).map(|k| PACES[k]));
    }
    assert_eq!(next_pace(2.7 / 365.25, true), Some(PACES[4]));
    assert_eq!(next_pace(2.7 / 365.25, false), Some(PACES[3]));
}

/// Esc goes up from the Moon to Earth and from there to the view one came from;
/// C goes to the start.
#[test]
fn the_way_back() {
    let mut sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    assert!(!f.back(&sky.things()), "there is nowhere to go");
    f.orbit(200.0, 30.0, &sky.things());
    f.zoom(3.0, None, (960.0, 540.0), SIZE, &sky.things());
    for _ in 0..300 {
        sky.frame(&mut f, FRAME);
    }
    let (eye, pose) = (f.eye(), f.goal);
    assert!((eye - HOME.eye()).length() > 0.5);
    f.fly(Who::Drawn(World::Earth), &sky.things());
    sky.arrive(&mut f);
    f.fly(Who::Drawn(World::Moon), &sky.things());
    sky.arrive(&mut f);
    assert!(f.back(&sky.things()));
    sky.arrive(&mut f);
    assert_eq!(f.at(), Who::Drawn(World::Earth));
    assert!(f.back(&sky.things()));
    sky.arrive(&mut f);
    assert!((f.eye() - eye).length() < 1e-9 && f.at() == Who::Sun);
    assert!((f.goal.distance - pose.distance).abs() < 1e-12);
    assert!(!f.back(&sky.things()), "at the top");
    f.home(&sky.things());
    sky.arrive(&mut f);
    assert!((f.eye() - HOME.eye()).length() < 1e-9);
}

/// What is under the pointer stays there, and with it one can go down to any
/// planet and out again without a jump.
#[test]
fn the_wheel_goes_to_what_is_under_the_pointer() {
    let mut sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    // Into the belt, beside everything.
    let px = (1400.0, 700.0);
    let (view, all) = (f.view(SIZE), sky.things());
    let under = view.eye + view.ray(px) * HOME.distance;
    for _ in 0..10 {
        f.zoom(1.0, None, px, SIZE, &all);
        for _ in 0..20 {
            sky.frame(&mut f, FRAME);
        }
    }
    let at = f.view(SIZE).place(under).unwrap();
    assert!((at[0] - px.0).hypot(at[1] - px.1) < 0.5, "{at:?}");
    assert!((f.now.distance / HOME.distance - 0.88f64.powi(10)).abs() < 1e-3);

    for who in [Who::Run(0), Who::Drawn(World::Earth), Who::Sun, STAR] {
        sky.date = 2_461_396.5;
        let mut f = Flight::new();
        let mut watch = Watch::default();
        f.update(0.0, 1.0, &sky.things());
        let mut frames = |f: &mut Flight, sky: &mut Sky, n: usize| {
            for _ in 0..n {
                let all = sky.frame(f, FRAME);
                watch.see(f, &all, &format!("{who:?}"));
            }
        };
        for _ in 0..140 {
            let all = sky.things();
            let r = find(&all, who).unwrap().r;
            let at = f
                .view(SIZE)
                .place(r)
                .map_or((960.0, 540.0), |p| (p[0], p[1]));
            f.zoom(1.0, Some(who), at, SIZE, &all);
            frames(&mut f, &mut sky, 4);
        }
        frames(&mut f, &mut sky, 60);
        let all = sky.things();
        let t = find(&all, who).unwrap();
        let near = (f.eye() - t.r).length() / t.closest(f.eye() - t.r);
        assert!(near < 1.01, "{who:?}: {near}");
        assert_eq!(f.at(), who);
        for _ in 0..200 {
            f.zoom(-1.0, None, (300.0, 200.0), SIZE, &sky.things());
            frames(&mut f, &mut sky, 4);
        }
        frames(&mut f, &mut sky, 60);
        assert_eq!(f.at(), Who::Sun);
        assert!(f.eye().length() > 30.0, "far out: {}", f.eye().length());
        assert!(watch.turn < 6.0, "{who:?}: {}° in a frame", watch.turn);
        assert!(watch.way < 0.2, "{who:?}: {} in a frame", watch.way);
    }
}

/// One click of the wheel over a planet goes a part of the way there, however
/// fast time runs and the planet with it.
#[test]
fn one_click_of_the_wheel_is_one_click_at_any_speed() {
    let (planets, inner) = ([0, 1, 2, 3].map(Who::Run), World::DRAWN.map(Who::Drawn));
    for speed in [1.0, 10.0, 50.0, 200.0] {
        for who in planets.into_iter().chain(inner) {
            let mut sky = Sky::new();
            sky.speed = speed;
            let mut f = Flight::new();
            for _ in 0..60 {
                sky.frame(&mut f, FRAME);
            }
            let away = |f: &Flight, all: &[Thing]| f.eye() - find(all, who).unwrap().r;
            let all = sky.things();
            let before = away(&f, &all);
            let at = f.view(SIZE).place(find(&all, who).unwrap().r);
            let px = at.map_or((960.0, 540.0), |p| (p[0], p[1]));
            f.zoom(1.0, Some(who), px, SIZE, &all);
            let mut most = 0.0f64;
            for _ in 0..120 {
                let all = sky.frame(&mut f, FRAME);
                most = most.max(away(&f, &all).length() / before.length());
            }
            let end = away(&f, &sky.things()).length() / before.length();
            println!(
                "{speed} years a second, {who:?}: at most {most:.3} of the way, then {end:.3}"
            );
            assert!(
                most < 1.13 && (0.7..1.06).contains(&end),
                "{speed} years a second, {who:?}: {most} times as far, then {end}"
            );
        }
    }
}

/// Dragging turns about the body and never goes under its ground; right dragging
/// takes the picture along with the pointer.
#[test]
fn dragging_turns_and_looks_around() {
    let mut sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    let mars = Who::Drawn(World::Mars);
    f.fly(mars, &sky.things());
    sky.arrive(&mut f);
    let all = sky.things();
    for _ in 0..30 {
        f.zoom(1.0, Some(mars), (700.0, 400.0), SIZE, &all);
    }
    let mut watch = Watch::default();
    for k in 0..400 {
        let (dx, dy) = if k % 2 == 0 {
            (40.0, 9.0)
        } else {
            (31.0, -11.0)
        };
        f.orbit(dx, dy, &sky.things());
        let all = sky.frame(&mut f, FRAME);
        watch.see(&f, &all, "low over Mars");
    }
    // A point far away follows the pointer.
    for _ in 0..120 {
        f.update(FRAME, 1.0, &sky.things());
    }
    let view = f.view(SIZE);
    let star = view.eye + view.ray((960.0, 540.0)) * 1e3;
    for _ in 0..10 {
        f.look(12.0, -5.0, view.pixel());
    }
    for _ in 0..120 {
        f.update(FRAME, 1.0, &sky.things());
    }
    let at = f.view(SIZE).place(star).unwrap();
    assert!(
        (at[0] - 1080.0).abs() < 3.0 && (at[1] - 490.0).abs() < 3.0,
        "{at:?}"
    );
}

/// The star that one is at, or flies to or from, may fall into the Sun. A flight
/// from it goes on to where it was going.
#[test]
fn a_body_that_is_gone_leaves_the_camera_where_it_is() {
    for (stage, after) in [(0, 60), (1, 60), (2, 2), (2, 60), (2, 200)] {
        let mut sky = Sky::new();
        let mut f = Flight::new();
        f.update(0.0, 1.0, &sky.things());
        f.fly(STAR, &sky.things());
        if stage > 0 {
            sky.arrive(&mut f);
        }
        if stage == 2 {
            f.fly(Who::Run(1), &sky.things());
        }
        for _ in 0..after {
            sky.frame(&mut f, FRAME);
        }
        let mut watch = Watch::default();
        watch.see(&f, &sky.things(), "before");
        sky.star = false;
        for _ in 0..600 {
            let all = sky.frame(&mut f, FRAME);
            watch.see(&f, &all, "after");
        }
        let to = if stage == 2 { Who::Run(1) } else { Who::Sun };
        assert_eq!((f.at(), f.flies()), (to, false), "{stage}, {after}");
        assert!(watch.turn < 6.0 && watch.way < 0.2, "{stage}, {after}");
    }
}

/// A second flight in the middle of one goes on from there.
#[test]
fn one_can_think_again_on_the_way() {
    let mut sky = Sky::new();
    for after in [5, 40, 100, 170, 230] {
        let mut f = Flight::new();
        f.update(0.0, 1.0, &sky.things());
        f.fly(Who::Run(0), &sky.things());
        let mut watch = Watch::default();
        for _ in 0..after {
            let all = sky.frame(&mut f, FRAME);
            watch.see(&f, &all, "the first");
        }
        f.fly(Who::Run(1), &sky.things());
        while f.flies() {
            let all = sky.frame(&mut f, FRAME);
            watch.see(&f, &all, "the second");
        }
        assert!(
            watch.turn < 6.0 && watch.way < 0.15,
            "{after}: {}",
            watch.way
        );
        assert!(watch.jerk < 0.06, "{after}: jerk {}", watch.jerk);
        assert_eq!(f.at(), Who::Run(1));
    }
}

/// The card's sum in f32, measured from the camera and worked out here on the
/// processor, is where f64 has it: within a tenth of a pixel, at every body and
/// from close by and afar. What the card itself draws: `belt_mode/tests.rs`.
#[test]
fn the_card_puts_everything_where_f64_does() {
    let mut sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    let mut worst = 0.0f64;
    let targets: Vec<Who> = sky.things().iter().map(|t| t.who).collect();
    for who in targets {
        f.fly(who, &sky.things());
        while f.flies() {
            let all = sky.frame(&mut f, FRAME);
            let view = f.view(SIZE);
            let eye = view.eye.as_vec3();
            let card = view.card(eye.as_dvec3());
            // The bodies, and an asteroid not far off, in f32 as the card has it.
            let near = view.eye + (view.ahead + 0.3 * view.right) * 0.02;
            let near = near.as_vec3();
            let from = |r: DVec3| (r - eye.as_dvec3()).as_vec3();
            let all = all.iter().map(|t| (t.r, from(t.r)));
            for (r, p) in all.chain([(near.as_dvec3(), near - eye)]) {
                let Some(at) = view.place(r) else { continue };
                if at[0].abs() > 4e3 || at[1].abs() > 4e3 {
                    continue;
                }
                let c = card * p.extend(1.0);
                let x = (c.x as f64 / c.w as f64 + 1.0) * 960.0;
                let y = (1.0 - c.y as f64 / c.w as f64) * 540.0;
                worst = worst.max((x - at[0]).hypot(y - at[1]));
                assert!(c.z / c.w <= 1.0 && c.z > 0.0, "depth");
            }
        }
    }
    println!("{worst} pixels");
    assert!(worst < 0.1, "{worst} pixels");
}

#[test]
fn the_pointer_finds_bodies() {
    let sky = Sky::new();
    let mut f = Flight::new();
    f.update(0.0, 1.0, &sky.things());
    let all = sky.things();
    let view = f.view(SIZE);
    for who in [
        Who::Sun,
        Who::Run(0),
        Who::Run(1),
        Who::Drawn(World::Earth),
        STAR,
    ] {
        let at = view.place(find(&all, who).unwrap().r).unwrap();
        let got = f.pick((at[0] + 3.0, at[1] - 2.0), SIZE, 14.0, &all);
        assert_eq!(got, Some(who));
    }
    assert_eq!(f.pick((20.0, 20.0), SIZE, 14.0, &all), None);
}

/// A world that is no ball is clicked, landed on and hides others by its true outline: that
/// of the three axes it is drawn with.
#[test]
fn a_long_world_is_as_long_for_the_pointer_and_the_camera() {
    use super::super::planet_draw::Face;
    use super::super::planet_draw::airless::Around;
    use super::super::planet_map::Body;
    use cosmos_reference::small;
    let radius = 1e-6;
    let middle = DVec3::new(2.0, -1.0, 0.3);
    for name in ["Vesta", "Haumea", "Kleopatra"] {
        let world = small::find(name).unwrap();
        let axes = world.turned(2_461_399.5);
        let axes = axes.map(|a| DVec3::new(a.x, a.y, a.z));
        let body = Body::named(name).unwrap();
        let thing = |who, r, radius, face| Thing {
            who,
            r,
            radius,
            gm: 0.0,
            star: false,
            color: [1.0; 3],
            face,
            name: "",
        };
        let face = Face::moon(body, axes, 0.0, Around::default());
        let t = thing(Who::Rock(1), middle, radius, Some(face));
        let long = world.axes.map(|a| a / world.radius_km() * radius);
        for k in 0..3 {
            // As far out as its axis says, and a camera stays over that.
            assert!((t.ground(axes[k]) / long[k] - 1.0).abs() < 1e-9, "{name}");
            let least = t.closest(axes[k]) / long[k];
            assert!((1.01..1.45).contains(&least), "{name}: {least}");
            // Seen along one axis, its edge along another is where that one ends.
            let from = axes[(k + 1) % 3];
            let eye = middle + from * (50.0 * radius);
            for (much, hit) in [(0.97, true), (1.03, false)] {
                let to = middle + axes[k] * (long[k] * much);
                let (along, miss, _) = t.passes(eye, (to - eye).normalize());
                assert!(along > 0.0 && (miss < 1.0) == hit, "{name} {k}: {miss}");
                // What stands behind that place is hidden, or it is not.
                let behind = eye + (to - eye) * 2.0;
                let other = thing(Who::Rock(2), behind, radius * 0.01, None);
                let mut v = Flight::new().view(SIZE);
                v.eye = eye;
                assert_eq!(v.hidden(&other, &[t, other]), hit, "{name} {k}");
            }
        }
    }
}

/// The star in the middle is put away and another one is there: the overview is of that then,
/// from the same side, and the way back leads there. Whoever is elsewhere stays.
#[test]
fn the_overview_follows_what_is_in_the_middle() {
    let mut sky = Sky::new();
    let empty = |mut all: Vec<Thing>| {
        (all[0].gm, all[0].star) = (GHOST, false);
        all
    };
    let until_there = |f: &mut Flight, all: &[Thing]| {
        for _ in 0..600 {
            f.update(FRAME, 0.0, all);
        }
        assert!(!f.flies());
    };
    let seen = |f: &Flight, all: &[Thing]| f.eye() - find(all, STAR).unwrap().r;
    let mut f = Flight::new();
    f.update(FRAME, 0.0, &sky.things());
    f.goes_round(Who::Sun, &sky.things());
    assert!(!f.flies(), "nothing has changed");
    let from = f.eye();
    let all = empty(sky.things());
    f.goes_round(STAR, &all);
    until_there(&mut f, &all);
    assert_eq!((f.at(), f.leads_back(&all)), (STAR, None));
    assert!((seen(&f, &all) - from).length() < 1e-6);
    // It goes along with that, and away and back.
    sky.date += 30.0;
    let all = empty(sky.things());
    f.goes_round(STAR, &all);
    until_there(&mut f, &all);
    assert!((seen(&f, &all) - from).length() < 1e-6);
    f.fly(Who::Run(1), &all);
    until_there(&mut f, &all);
    assert_eq!(f.leads_back(&all), Some(None));
    f.back(&all);
    until_there(&mut f, &all);
    assert_eq!((f.at(), f.leads_back(&all)), (STAR, None));
    assert!((seen(&f, &all) - from).length() < 1e-6);
    // Another star in the middle, seen by one who is at a planet, and then from there.
    f.fly(Who::Run(1), &all);
    until_there(&mut f, &all);
    f.goes_round(Who::Sun, &sky.things());
    assert!(!f.flies() && f.at() == Who::Run(1));
    f.fly(Who::Sun, &sky.things());
    until_there(&mut f, &sky.things());
    // That one is put away with nobody else there: from its place back to where one sees all.
    let all = empty(sky.things());
    f.goes_round(Who::Sun, &all);
    until_there(&mut f, &all);
    assert!((f.eye() - from).length() < 1e-6 && f.leads_back(&all).is_none());
}

/// A flight ends on the side that the brightest star shines on, if there are many.
#[test]
fn one_lands_where_it_is_day() {
    let r = DVec3::new(1.0, 0.0, 0.0);
    let thing = |who, r, gm: f64, star| Thing {
        who,
        r,
        radius: 1e-3,
        gm,
        star,
        color: [1.0; 3],
        face: None,
        name: "",
    };
    let all = [
        thing(Who::Sun, DVec3::ZERO, 0.1, true),
        thing(STAR, DVec3::new(2.0, 0.3, 0.0), 2.0, true),
        thing(Who::Run(101), r, 1e-6, false),
    ];
    for many in [false, true] {
        let mut f = Flight::new();
        f.many_stars = many;
        f.update(FRAME, 0.0, &all);
        f.fly(Who::Run(101), &all);
        for _ in 0..600 {
            f.update(FRAME, 0.0, &all);
        }
        let way = (f.eye() - r).normalize();
        let day = if many { all[1].r - r } else { -r };
        assert!(way.dot(day.normalize()) > 0.3, "{many}: {way}");
        assert_eq!(way.dot(all[1].r - r) > 0.0, many);
    }
}

/// The camera steps out of a cloud, at most three times as far as it was, and not once
/// somebody has used the wheel. Nobody else is moved.
#[test]
fn the_camera_steps_out_of_a_cloud() {
    let (mut sky, mut f) = (Sky::new(), Flight::new());
    sky.speed = 0.0;
    let mars = Who::Drawn(World::Mars);
    sky.frame(&mut f, FRAME);
    f.fly(mars, &sky.things());
    let settle = |sky: &mut Sky, f: &mut Flight| {
        for _ in 0..60 * 60 {
            sky.frame(f, FRAME);
        }
        f.goal.distance
    };
    let from = settle(&mut sky, &mut f);
    f.is_hit();
    f.steps_back(mars, 0.5 * from);
    assert_eq!(settle(&mut sky, &mut f), from, "it is out of it");
    f.steps_back(STAR, 2.0 * from);
    assert_eq!(settle(&mut sky, &mut f), from, "that is somewhere else");
    f.steps_back(mars, 2.0 * from);
    assert_eq!(settle(&mut sky, &mut f), 2.0 * from);
    f.steps_back(mars, 9.0 * from);
    assert_eq!(settle(&mut sky, &mut f), 3.0 * from);
    f.zoom(2.0, None, (960.0, 540.0), SIZE, &sky.things());
    let chosen = settle(&mut sky, &mut f);
    assert!(chosen < 2.9 * from);
    f.steps_back(mars, 9.0 * from);
    assert_eq!(
        settle(&mut sky, &mut f),
        chosen,
        "somebody wants to be there"
    );
    // The next hit begins anew, from where the camera is then.
    f.is_hit();
    f.steps_back(mars, 9.0 * chosen);
    assert_eq!(settle(&mut sky, &mut f), 3.0 * chosen);
}

/// What is left of a world that broke is flown to if it is not in the middle any more, but not
/// if somebody has used the wheel.
#[test]
fn what_is_left_is_found_again() {
    for wheel in [false, true] {
        let (mut sky, mut f) = (Sky::new(), Flight::new());
        sky.speed = 0.0;
        let mars = Who::Drawn(World::Mars);
        sky.frame(&mut f, FRAME);
        f.fly(mars, &sky.things());
        let settle = |sky: &mut Sky, f: &mut Flight| {
            for _ in 0..60 * 60 {
                sky.frame(f, FRAME);
            }
        };
        settle(&mut sky, &mut f);
        f.is_hit();
        f.finds_again(&sky.things());
        assert!(!f.flies(), "it is there");
        // The world is somewhere else, and the camera has stayed.
        f.carried(mars, DVec3::new(0.0, 0.0, f.goal.distance));
        sky.frame(&mut f, FRAME);
        if wheel {
            f.zoom(-1.0, None, (0.0, 0.0), SIZE, &sky.things());
        }
        f.finds_again(&sky.things());
        assert_eq!(f.flies(), !wheel);
        settle(&mut sky, &mut f);
        assert_eq!(f.goal.target == DVec3::ZERO, !wheel);
    }
}
