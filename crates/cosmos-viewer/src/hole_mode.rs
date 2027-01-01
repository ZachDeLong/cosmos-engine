//! A black hole by itself, to look at from everywhere and to throw a star at:
//! `--black-hole`, a trial. `hole.rs` draws it, `hole_fall.rs` lets the star
//! fall.

use crate::frame_log::{self, At, What};
use crate::hole::eye::{Eye, Spin};
use crate::hole::fall::{Fall, SUNS, Thrown};
use crate::hole::light::{self, Fed, KNOWN, Matter};
use crate::hole::{self, Came, HOME, Hole, Seen};
use crate::hole_gas::{self, Does, GasStar, Then};
use crate::hole_way::{self, Side};
use crate::hud::{ACCENT, DIM};
use crate::{Args, Gfx, Pressed, bench, picture, pressed};
use cosmos_gas::card::Card;
use cosmos_gas::show::PIECES_IN_GAME;
use egui::{Color32, RichText};
use glam::{DQuat, DVec3};
use std::collections::VecDeque;
use std::time::Instant;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

/// The most distance from the hole's middle, in its mass.
const FARTHEST: f64 = 3_000.0;
/// At the top, until one falls: nobody has to know the key.
const THROW: &str = "Throw a star at it";
/// The most spin: a hole that eats from a thin disc gets no faster (Thorne 1974).
const FASTEST: f64 = 0.998;

/// The nearest that an eye can hover: just outside the horizon.
fn nearest(spin: Spin) -> f64 {
    1.01 * spin.horizon()
}

/// Time that passes in a second at first, in GM/c³. The innermost circle of the
/// disc takes 92.
const SPEED: f64 = 12.0;
/// The time the graphics card may take for a frame of it, in milliseconds: a card of
/// its own, and built-in graphics.
const ENOUGH: [f64; 2] = [9.5, 19.0];
/// While a star falls time goes so many times as fast.
const FASTER: f64 = 3.0;
/// Pieces of a star.
const PIECES: u32 = 400_000;
const FEWER: u32 = 12_000;
/// How long a star's fall is shown. Then the disc comes back.
const OVER: f64 = 1_300.0;

/// A copy of the program with this name opens the hole when it is asked for
/// nothing else.
const NAME: &str = "cosmos-black-hole";

/// What a click on the name says: what of the picture is measured, worked out,
/// made up and left out.
pub struct Honest {
    pub measured: &'static str,
    pub worked_out: &'static str,
    pub made_up: &'static str,
    pub left_out: &'static str,
}

const ACCURATE: Honest = Honest {
    measured: "The 9,096 brightest stars: where they are, how bright and of what colour. The mass \
               and the food of the holes with a name.",
    worked_out: "The way of the light around a hole with this spin, how long it takes, and how its \
                 colour and brightness change. How hot a thin disc is at each distance, from the \
                 hole's mass, spin and food. How fast its gas goes. How it looks to an eye. What \
                 your own motion does to the picture.",
    made_up: "The pattern in the disc, though it goes round at the true speeds. Where the disc ends: \
              at 90 GM/c² for the giant that is hardly fed and at 23.5 for the others at first, so \
              that the picture has an edge. A quasar's goes on for some \
              hundred to 2,000, where its own weight tears it up, that of Cygnus X-1 at most to the \
              star next to it, a million away. The Milky Way.",
    left_out: "Hot gas above the disc and inside its edge, jets and wind. Light that the disc throws \
               on itself: around a fast hole about a third of what its innermost part sends out.",
};
/// What stands between the light and the screen in the accurate look.
const CAMERA: &str = "The light is worked out first, then it goes through a camera of our choice. It \
                      takes 4.5 times the light that would just make the disc white, but for the \
                      brightest 2% of what is seen of it, so that its bright side goes to white. Where only a \
                      small patch glows, nothing is more than 30 times as bright as white. The contrast is that of slide film: twice the light \
                      is 2.8 times as bright, until each of the three colours fills up. A light of E \
                      lux glares as in an eye: at t degrees from it lies a veil of 10 E / t² candela \
                      per square metre, 11% of all light. B: the bare picture, without all of this.";
const BARE: &str = "None: twice the light is twice as bright, up to white. B: with a camera.";
const MOVIE: Honest = Honest {
    measured: "The 9,096 brightest stars.",
    worked_out: "The way of the light around a hole with this spin, how long it takes, and how its \
                 colour changes. How fast the gas goes.",
    made_up: "The disc's colours: 6,500 K at the most, cooler outwards than it should be. Its \
              pattern and its thickness. Bright and dark are brought closer together, stars are \
              far too bright, and there is the glare of a lens. The Milky Way.",
    left_out: "What the accurate look shows: how bright all of this really is.",
};
const STAR: Honest = Honest {
    measured: "The 9,096 brightest stars.",
    worked_out: "Every piece falls exactly as it would if only the hole pulled at it, and is seen \
                 where it was when its light left.",
    made_up: "The light of the pieces: far too bright.",
    left_out: "What the gas does to itself. It would crash, and a hot cloud would hide the hole \
               within days. How a new disc comes out of that is not settled.",
};

/// What to show for these arguments if the program's name says so.
pub fn unasked(arguments: &[String]) -> Option<Plan> {
    let own = std::env::current_exe().ok()?;
    let named = own.file_stem()?.to_str()?.starts_with(NAME);
    (named && arguments.is_empty()).then(Plan::default)
}

/// What `--black-hole` and its keys ask for.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Start with the flight.
    pub fly: bool,
    /// Draw for this moment of the flight only, in seconds.
    pub at: Option<f64>,
    /// Start this far away, so many degrees above the disc.
    pub far: Option<f64>,
    pub above: Option<f64>,
    /// A star falls at once.
    pub star: bool,
    /// The movie look, and the movie look without the shift of the light.
    pub movie: bool,
    pub film: bool,
    /// The hole's spin, and which of the known holes it is.
    pub spin: Option<f64>,
    pub known: Option<usize>,
    pub going: Going,
    /// More light, in stops.
    pub stops: f64,
    /// Say at once what is real.
    pub told: bool,
    /// The accurate look without a camera.
    pub bare: bool,
    pub looks: Option<u32>,
    /// For films: while a star is torn as gas the eye goes so many steps of the wheel nearer
    /// a second.
    pub nearer: f64,
}

impl Plan {
    pub const USAGE: &str = "--hole-set fly=1, at=SECOND of the flight, far=MASSES, \
                             above=DEGREES, spin=0 to 0.998, known=0 to 4, movie=1, film=1, going=0 to 2 \
                             (hover, around, fall), stops=EXPOSURE, told=1, bare=1, star=1, \
                             nearer=STEPS a second or looks=1 to 8";

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        let number = value.parse::<f64>().ok().filter(|x| x.is_finite())?;
        match key {
            "fly" => self.fly = number > 0.0,
            "star" => self.star = number > 0.0,
            "movie" => self.movie = number > 0.0,
            "film" => (self.movie, self.film) = (number > 0.0, number > 0.0),
            "spin" => self.spin = Some(number.clamp(0.0, FASTEST)),
            "known" => self.known = Some((number.max(0.0) as usize).min(KNOWN.len() - 1)),
            "going" => {
                self.going = match number as i32 {
                    0 => Going::Hovers,
                    1 => Going::Around,
                    _ => Going::Falls,
                }
            }
            "told" => self.told = number > 0.0,
            "bare" => self.bare = number > 0.0,
            "stops" => self.stops = number.clamp(-STOPS, STOPS),
            "at" => self.at = Some(number),
            "far" => self.far = Some(number.clamp(1.01, FARTHEST)),
            "above" => self.above = Some(number),
            "looks" => self.looks = Some((number as u32).clamp(1, 8)),
            "nearer" => self.nearer = number,
            _ => return None,
        }
        Some(())
    }
}

/// How the eye moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Going {
    /// It stays at its place, and near the hole space carries it around.
    #[default]
    Hovers,
    /// As fast around the axis as gas on a circle there.
    Around,
    /// Freely, also through the horizon.
    Falls,
}

/// The exposure goes so many stops up and down.
const STOPS: f64 = 12.0;

/// Where the camera is and where it looks. Angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Distance from the hole's middle.
    pub far: f64,
    /// Above the disc, and around its axis.
    pub above: f64,
    pub round: f64,
    /// The view turned up and to the right from the hole's middle, and rolled.
    pub up: f64,
    pub aside: f64,
    pub roll: f64,
    /// Field of view, up.
    pub wide: f64,
}

impl Pose {
    pub const START: Pose = Pose {
        far: 36.0,
        above: 7.0,
        round: HOME,
        up: 0.0,
        aside: 0.0,
        roll: -7.0,
        wide: 38.0,
    };
    /// For a disc that goes on far out: from above its cooler part.
    pub const FARTHER: Pose = Pose {
        far: 80.0,
        above: 9.0,
        wide: 40.0,
        ..Pose::START
    };

    fn numbers(&self) -> [f64; 7] {
        [
            // By the distance from the smallest horizon there is, or the last bit of
            // the way would be over at once.
            (self.far - 1.0).ln(),
            self.above,
            self.round,
            self.up,
            self.aside,
            self.roll,
            self.wide,
        ]
    }

    fn from(n: [f64; 7]) -> Self {
        Self {
            far: (n[0].exp() + 1.0).min(FARTHEST),
            above: n[1],
            round: n[2],
            up: n[3],
            aside: n[4],
            roll: n[5],
            wide: n[6],
        }
    }

    pub fn toward(&self, to: &Pose, a: f64) -> Pose {
        let (from, to) = (self.numbers(), to.numbers());
        Self::from(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * a))
    }

    pub fn seen(&self) -> Seen {
        let mut s = Seen::at(self.far, self.above, self.round);
        let turn = self.turn(s.right, s.up);
        (s.right, s.up) = (turn * s.right, turn * s.up);
        s.tan = (0.5 * self.wide.to_radians()).tan();
        // Close to it the disc is all around, and a camera would close down.
        let near = ((self.far - 6.0) / 30.0).clamp(0.0, 1.0);
        s.exposure = 0.5 + 0.35 * near;
        s.sky = 1.5;
        s
    }

    /// From looking straight at the hole to where it looks.
    fn turn(&self, right: DVec3, up: DVec3) -> DQuat {
        DQuat::from_axis_angle(up.cross(right), self.roll.to_radians())
            * DQuat::from_axis_angle(up, -self.aside.to_radians())
            * DQuat::from_axis_angle(right, self.up.to_radians())
    }

    /// The hole turns with the pointer.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        // Rolled as the view is.
        let (sn, cs) = self.roll.to_radians().sin_cos();
        let (dx, dy) = (dx * cs - dy * sn, dx * sn + dy * cs);
        self.round -= 0.22 * dx;
        self.above = (self.above + 0.22 * dy).clamp(-89.0, 89.0);
    }

    pub fn look(&mut self, dx: f64, dy: f64, lines: f64) {
        let way = self.wide / lines;
        self.aside -= way * dx;
        self.up = (self.up + way * dy).clamp(-120.0, 120.0);
    }

    pub fn zoom(&mut self, steps: f64) {
        let mut n = self.numbers();
        n[0] += 0.88f64.ln() * steps;
        *self = Self::from(n);
    }
}

/// Length of the flight, in seconds.
pub const FLIGHT: f64 = 20.0;

/// Where the flight is after so many seconds: from far away over the disc to
/// just above where light circles.
pub fn flight(second: f64) -> Pose {
    let key = |second: f64, n: [f64; 7]| {
        let [far, above, round, up, aside, roll, wide] = n;
        let pose = Pose {
            far,
            above,
            round,
            up,
            aside,
            roll,
            wide,
        };
        (second, pose.numbers())
    };
    let keys = [
        key(0.0, [700.0, 11.0, 178.0, 0.0, 0.0, -9.0, 38.0]),
        key(5.0, [64.0, 8.0, 192.0, 0.0, 0.0, -8.0, 38.0]),
        key(9.0, [32.0, 6.5, 207.0, 0.0, 0.0, -7.0, 40.0]),
        key(13.0, [15.5, 15.0, 238.0, 1.0, 0.0, -4.0, 48.0]),
        key(16.0, [8.0, 26.0, 270.0, 10.0, 0.0, 0.0, 58.0]),
        key(18.2, [4.6, 30.0, 297.0, 44.0, 0.0, 3.0, 69.0]),
        key(FLIGHT, [3.2, 32.0, 318.0, 74.0, 0.0, 6.0, 74.0]),
    ];
    let t = second.clamp(0.0, FLIGHT);
    let last = keys.len() - 1;
    let k = keys
        .iter()
        .rposition(|k| k.0 <= t)
        .unwrap_or(0)
        .min(last - 1);
    // A curve through the keys without a jump in speed, one number at a time.
    Pose::from(std::array::from_fn(|n| {
        let at = |i: usize| (keys[i].0, keys[i].1[n]);
        let slope = |i: usize| {
            if i == 0 || i == last {
                return 0.0;
            }
            let (a, b, c) = (at(i - 1), at(i), at(i + 1));
            let (d, e) = ((b.1 - a.1) / (b.0 - a.0), (c.1 - b.1) / (c.0 - b.0));
            // No overshoot (Fritsch and Carlson).
            if d * e <= 0.0 {
                0.0
            } else {
                2.0 * d * e / (d + e)
            }
        };
        let (a, b) = (at(k), at(k + 1));
        let long = b.0 - a.0;
        let u = (t - a.0) / long;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * a.1
            + (u3 - 2.0 * u2 + u) * long * slope(k)
            + (3.0 * u2 - 2.0 * u3) * b.1
            + (u3 - u2) * long * slope(k + 1)
    }))
}

/// Ways for a star to fall, by the keys 1, 2, 3: angular momentum over the least
/// that gets away on such a way, and what happens.
const FALLS: [(f64, &str); 3] = [
    (1.0075, "Just past it: torn into a spiral"),
    (1.3, "A wider way: drawn out into a bow"),
    (0.5, "Straight in: swallowed whole"),
];
/// For how long a star falls before it is shown: until just before it is torn on the
/// processor, about 150, and the rest at once on the card.
const BEFORE: f64 = 330.0;
const AT_ONCE: (u32, f64) = (9, 20.0);

/// A star that comes from the left of the eye. Its way is seen half from above,
/// wherever the eye is.
fn thrown(spin: Spin, eye: &Pose, which: usize) -> Thrown {
    let turn = DQuat::from_rotation_z((eye.round - 90.0).to_radians())
        * DQuat::from_rotation_x((55.0 - eye.above).to_radians());
    Thrown {
        before: BEFORE,
        ..Thrown::past(spin, 100.0, FALLS[which].0, turn)
    }
}

/// Lets an eye fall on while `dt` of the hole's time goes by, and says whether it has
/// come to the end. Deep down time is slowed, and never does the eye come nearer by
/// more than about a tenth from picture to picture, or it would be over at once.
fn sink(eye: &mut Eye, dt: f64) -> bool {
    let own = dt * (eye.at().0 / 10.0).clamp(0.02, 1.0);
    eye.sink(own.min(eye.a_tenth()))
}

/// Where a falling eye looks in its own directions (right, up and ahead) if the view
/// is turned like this.
fn ahead(view: &Pose) -> DVec3 {
    let v = view.turn(DVec3::X, DVec3::Y) * -DVec3::Z;
    DVec3::new(v.x, v.y, -v.z)
}

/// How far the view of a falling eye has to turn up from the hole's middle until it
/// sees the edge of the darkness, in degrees.
fn darkness(eye: &Eye, view: &Pose) -> f64 {
    let dark = |up: f64| {
        let d = ahead(&Pose {
            up,
            aside: 0.0,
            ..*view
        });
        matches!(hole::walk_double(eye, None, [0.0; 2], d, 1.0), Came::Hole)
    };
    let (mut low, mut high) = (0.0, 120.0);
    for _ in 0..10 {
        let middle = 0.5 * (low + high);
        if dark(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

/// The view of a falling eye that looks straight in would be all black in the end. As
/// the darkness fills it, it turns up slowly, back to the sky, and stays with the edge.
/// How far it is turned up after `dt` seconds more.
fn turned_up(eye: &Eye, view: &Pose, up: f64, dt: f64) -> f64 {
    /// Degrees a second.
    const FAST: f64 = 30.0;
    let dark = darkness(eye, view);
    let x = ((dark / (0.5 * view.wide) - 0.4) / 0.8).clamp(0.0, 1.0);
    let to = dark * x * x * (3.0 - 2.0 * x);
    up + (to - up).clamp(-FAST * dt, FAST * dt)
}

pub struct HoleMode {
    hole: Hole,
    fall: Option<Fall>,
    falling: Option<usize>,
    /// How long it has been falling, and whether it still has to come near.
    fell: f64,
    fresh: bool,
    pieces: u32,
    disc: hole::Disc,
    /// How much of the disc is there: none while a star falls.
    there: f64,
    goal: Pose,
    now: Pose,
    flight: Option<f64>,
    time: f64,
    speed: f64,
    paused: bool,
    /// The accurate look, or the movie look.
    accurate: bool,
    /// The shift of the light in the movie look: what is asked for, and how far it
    /// is there.
    shift: bool,
    shift_now: f64,
    show_disc: bool,
    pattern: bool,
    known: Option<usize>,
    /// Where the disc ends in the other look. The movie look's own disc is cold and
    /// black out there, and would hide the stars.
    other_edge: f64,
    going: Going,
    /// The eye that falls, what its clock is behind the disc's, and whether it has
    /// come to the end.
    faller: Option<(Eye, f64)>,
    ended: bool,
    /// The view of a fall turns up by itself, until the player turns it.
    follows: bool,
    /// What is shown as white (its logarithm), and stops on top of it. What the
    /// light meter says of the disc, and whether the picture is made for the stars.
    white: Option<f64>,
    /// The accurate look goes through a camera.
    camera: bool,
    stops: f64,
    metered: f64,
    /// Much of the disc is dark because it is so cool that it glows in infrared.
    infrared: bool,
    for_stars: bool,
    said: bool,
    show_hud: bool,
    /// Looks for each picture, and the share of the pixels along each side.
    looks: u32,
    share: usize,
    fixed: bool,
    enough: f64,
    /// More rays for a pixel at the edge of the shadow, and the length of all steps.
    care: (u32, f64),
    took: VecDeque<f64>,
    begun: Instant,
    /// Where one came from, and the player wants back there.
    from: Side,
    leaves: bool,
    /// Somebody clicked the way to throw a star: that is key 1.
    throws: bool,
    /// A star has been thrown, or the eye has let itself fall.
    threw: bool,
    /// Not with `--no-gas-star`: key 1 throws a star that is torn as gas.
    gas: Option<GasStar>,
    /// [`Plan::nearer`].
    nearer: f64,
}

/// Where the eye is at first, and after C.
fn home(known: Option<usize>, accurate: bool) -> Pose {
    match known {
        Some(k) if accurate && KNOWN[k].ends > light::EDGE => Pose::FARTHER,
        _ => Pose::START,
    }
}

const SHARES: [f64; 5] = [1.0, 0.75, 0.55, 0.4, 0.3];

impl HoleMode {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        window: wgpu::TextureFormat,
        plan: &Plan,
        built_in: bool,
    ) -> Self {
        let begun = Instant::now();
        let hole = Hole::new(device, queue, window, if built_in { 1024 } else { 4096 });
        eprintln!(
            "black hole in {:.0} ms",
            begun.elapsed().as_secs_f64() * 1e3
        );
        let usual = plan.movie || plan.star;
        let which = (plan.known).unwrap_or(if usual { 0 } else { light::FIRST });
        let known = &KNOWN[which];
        let mut disc = hole.disc;
        disc.spin.a = plan.spin.unwrap_or(known.spin);
        disc.matter = Matter {
            suns: known.suns,
            fed: known.fed,
        };
        let mut other_edge = known.ends;
        if !plan.movie {
            other_edge = std::mem::replace(&mut disc.outer, known.ends);
        }
        let mut pose = home(Some(which), !plan.movie);
        pose.far = plan.far.unwrap_or(pose.far);
        pose.above = plan.above.unwrap_or(pose.above);
        if let Some(at) = plan.at {
            pose = flight(at);
        }
        let mut own = Self {
            disc,
            hole,
            fall: None,
            falling: None,
            fell: 0.0,
            fresh: false,
            pieces: if built_in { FEWER } else { PIECES },
            there: 1.0,
            goal: pose,
            now: pose,
            flight: plan.fly.then_some(0.0),
            time: 400.0,
            speed: SPEED,
            paused: false,
            accurate: !plan.movie,
            shift: !plan.film,
            shift_now: !plan.film as u32 as f64,
            show_disc: true,
            pattern: true,
            known: Some(which),
            other_edge,
            going: Going::Hovers,
            faller: None,
            ended: false,
            follows: false,
            white: None,
            stops: plan.stops,
            metered: hole::NIGHT,
            infrared: false,
            for_stars: false,
            said: plan.told,
            camera: !plan.bare,
            show_hud: true,
            looks: plan.looks.unwrap_or(1),
            share: if built_in { 3 } else { 0 },
            fixed: plan.looks.is_some(),
            enough: ENOUGH[usize::from(built_in)],
            care: if built_in { (2, 2.0) } else { (4, hole::FINE) },
            took: VecDeque::new(),
            begun: Instant::now(),
            from: Side::default(),
            leaves: false,
            throws: false,
            threw: false,
            nearer: plan.nearer,
            gas: None,
        };
        // Its kernel takes the driver a while the first time: before there is a picture.
        let star = thrown(own.disc.spin, &own.goal, 0);
        own.fall = Some(Fall::new(device, queue, &own.hole, star, own.pieces));
        if plan.star {
            own.throw(device, queue, 0);
            own.there = 0.0;
        }
        own.go(plan.going);
        own
    }

    pub fn coming_from(self, from: Side) -> Self {
        Self { from, ..self }
    }

    /// From now on key 1 throws a star that is torn as gas. Not for built-in graphics: the
    /// gas's pacer cannot trust their clock.
    pub fn with_gas(mut self, card: Card, format: wgpu::TextureFormat, plan: &Plan) -> Self {
        self.gas = Some(GasStar::new(card, &self.hole, format, PIECES_IN_GAME));
        if plan.star {
            (self.falling, self.there) = (None, 1.0);
            self.throw_gas();
        }
        self
    }

    /// Whether key 1 is for the gas, and then it throws.
    fn throw_gas(&mut self) -> bool {
        // Its hole does not spin (research/notes/gas-in-game.md, Relativity).
        let Some(gas) = self.gas.as_mut().filter(|_| self.disc.spin.a == 0.0) else {
            return false;
        };
        // A star that comes from far away is swallowed whole nearer than 4 GM/c², and torn
        // where the tide is stronger than it.
        let throw = cosmos_gas::throw::Throw::dwarf();
        let there = cosmos_gas::throw::Throw {
            hole: self.disc.matter.suns,
            ..throw
        };
        let why = match (self.known, there.tide() < 4.0) {
            (Some(light::FIRST), _) => Some("The giant would swallow this star whole."),
            (_, true) => Some("The first one would swallow this star whole."),
            _ => None,
        };
        if !gas.throw(why) {
            return false;
        }
        self.threw = true;
        true
    }

    /// Whether what is here waits as it is, because a star is torn as gas somewhere else.
    fn waits(&self) -> bool {
        self.gas.as_ref().is_some_and(GasStar::is_on)
    }

    fn shows_gas(&self) -> bool {
        self.gas.as_ref().is_some_and(GasStar::is_shown)
    }

    /// A star falls. There is no disc then: it would tear through it.
    fn throw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, which: usize) {
        self.go(Going::Hovers);
        let star = thrown(self.disc.spin, &self.goal, which);
        match &mut self.fall {
            Some(f) => f.again(queue, star),
            None => {
                self.fall = Some(Fall::new(device, queue, &self.hole, star, self.pieces));
            }
        }
        self.threw = true;
        self.falling = Some(which);
        self.fresh = true;
        if !self.fixed {
            // It takes the card far longer than the disc.
            self.looks = 1;
            self.took.clear();
        }
        if self.goal == Pose::FARTHER {
            // Nobody chose to be so far away, and a star is small.
            self.goal = Pose::START;
        }
        self.goal.far = self.goal.far.clamp(46.0, 80.0);
        (self.goal.up, self.goal.aside, self.goal.wide) = (0.0, 0.0, 42.0);
        self.flight = None;
        self.fell = BEFORE;
    }

    /// From now on the eye moves like this.
    fn go(&mut self, how: Going) {
        self.going = how;
        // Whether the view was turned by itself.
        let turned = self.faller.take().is_some() && self.follows;
        self.ended = false;
        if turned && how != Going::Falls {
            self.goal.up = 0.0;
        }
        if how == Going::Falls {
            self.threw = true;
            self.flight = None;
            let spin = self.disc.spin;
            self.now.far = self.now.far.max(nearest(spin));
            self.goal = self.now;
            // Whoever looks past the hole wants to.
            self.follows = turned || self.now.up.hypot(self.now.aside) < 3.0;
            // The view turns on top of what the falling eye keeps.
            let still = Pose {
                up: 0.0,
                aside: 0.0,
                roll: 0.0,
                ..self.now
            };
            let far = spin.tortoise(self.now.far).0;
            // Its own time and its radius together are the time of light that
            // comes straight in.
            let zero = self.time - self.now.far + 2.0 * far;
            self.faller = Some((still.seen().body(spin), zero));
        }
    }

    /// The player turns the view.
    fn look(&mut self, dx: f64, dy: f64, lines: f64) {
        self.follows = false;
        self.goal.look(dx, dy, lines);
    }

    /// The hole's time goes on by `dt`, and the eye with it. How much time has gone by
    /// for the pieces of a star: for an eye that falls that is less deep down.
    fn move_on(&mut self, dt: f64) -> f64 {
        let (spin, before) = (self.disc.spin, self.time);
        match &mut self.faller {
            Some((eye, zero)) => {
                if !self.ended {
                    self.ended = sink(eye, dt);
                    let far = spin.tortoise(self.now.far).0;
                    self.time = eye.time + eye.at().0 + *zero - 2.0 * far;
                }
            }
            None => {
                self.time += dt;
                if self.going == Going::Around {
                    let by = (spin.turning(self.now.far) * dt).to_degrees();
                    self.goal.round += by;
                    self.now.round += by;
                }
            }
        }
        self.time - before
    }

    /// Which look there is now. How bright a torn star's gas is, is made up: it has the
    /// movie look only, whatever was chosen for before and after.
    fn is_accurate(&self) -> bool {
        self.accurate && self.falling.is_none()
    }

    /// Another look, where there is a choice.
    fn other_look(&mut self) {
        if self.falling.is_some() {
            return;
        }
        let at_home = self.goal == home(self.known, self.accurate);
        self.accurate ^= true;
        std::mem::swap(&mut self.disc.outer, &mut self.other_edge);
        if at_home {
            self.goal = home(self.known, self.accurate);
        }
    }

    /// What the eye sees now.
    fn seen(&self) -> Seen {
        let mut seen = self.now.seen();
        let spin = self.disc.spin;
        seen.shift = self.shift_now;
        (seen.more, seen.fine) = self.care;
        seen.camera = self.through();
        seen.time = self.time;
        seen.accurate = self.is_accurate();
        if self.going == Going::Around {
            let east = DVec3::Z.cross(seen.eye).normalize();
            seen.speed = east * spin.circling(self.now.far).clamp(0.0, 0.99);
        }
        if let Some((eye, zero)) = &self.faller {
            // The view's turn in the eye's own directions: right, up, and ahead,
            // which is -z here.
            let turn = self.now.turn(DVec3::X, DVec3::Y);
            let own = |v: DVec3| {
                let v = turn * v;
                DVec3::new(v.x, v.y, -v.z)
            };
            let r = eye.at().0;
            let down = eye.time + r + zero;
            let out = down - 2.0 * spin.tortoise(r).0;
            let eye = eye.turned(own(DVec3::X), own(DVec3::Y));
            seen.body = Some((eye, [out.max(-1e6), down]));
        }
        seen
    }

    /// The gas goes on by `dt` seconds of ours, and with it whatever came after it.
    fn step_gas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, dt: f64) {
        let Some(gas) = &mut self.gas else {
            return;
        };
        if self.disc.spin.a != 0.0 {
            // Another hole was chosen before the star was ready.
            gas.forget();
        }
        let was = gas.is_on();
        let does = gas.step(dt, &self.now);
        if self.nearer != 0.0 && gas.is_shown() {
            gas.zoom(self.nearer * dt);
        }
        if gas.is_on() && !was {
            // The way of the eye ends here, and any other star.
            (self.flight, self.goal) = (None, self.now);
            self.falling = None;
        }
        let Does::Back(then) = does else {
            return;
        };
        // How long pictures took before says nothing now.
        self.took.clear();
        match then {
            Then::Back | Then::Again => {}
            Then::Star(which) => self.throw(device, queue, which),
            Then::Fly => self.fly(),
        }
    }

    /// Whether a key is for the star of gas.
    fn key_for_gas(&mut self, key: &Key) -> bool {
        let waits = self.waits();
        let Some(gas) = &mut self.gas else {
            return false;
        };
        if waits {
            return gas.key(key);
        }
        match key {
            Key::Character(c) if c == "1" => self.throw_gas(),
            // Whoever does something else does not wait for the star.
            Key::Character(c) if matches!(c.as_str(), "0" | "2" | "3" | "f" | "F" | "g" | "G") => {
                gas.forget();
                false
            }
            _ => false,
        }
    }

    /// A picture of the gas, `dt` seconds after the last one, and what `then` adds. Its own
    /// pacer sends it and waits for the card.
    fn draw_gas(
        &mut self,
        out: &wgpu::TextureView,
        size: (u32, u32),
        dt: f64,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        let gas = self.gas.as_mut().expect("it is shown");
        gas.draw(&mut self.hole, out, size, dt, then);
    }

    fn fly(&mut self) {
        self.go(Going::Hovers);
        (self.flight, self.falling) = (Some(0.0), None);
    }

    fn step(&mut self, dt: f64) {
        if self.waits() {
            return;
        }
        self.goal.far = self.goal.far.max(nearest(self.disc.spin));
        if let Some(t) = &mut self.flight {
            *t += dt;
            let pose = flight(*t);
            (self.goal, self.now) = (pose, pose);
            if *t >= FLIGHT {
                self.flight = None;
            }
        }
        if let Some((eye, _)) = self.faller.as_ref().filter(|_| self.follows) {
            self.goal.up = turned_up(eye, &self.now, self.goal.up, dt);
        }
        // As the ring's camera: 14 times a second closer by a factor of e.
        self.now = self.now.toward(&self.goal, 1.0 - (-14.0 * dt).exp());
        let to = self.shift as u32 as f64;
        self.shift_now += (to - self.shift_now).clamp(-1.6 * dt, 1.6 * dt);
        let to = (self.show_disc && self.falling.is_none()) as u32 as f64;
        self.there += (to - self.there).clamp(-1.2 * dt, 1.2 * dt);
    }

    /// How much time goes by in `dt` seconds. A star is far slower than the disc.
    fn passes(&self, dt: f64) -> f64 {
        let faster = if self.falling.is_some() { FASTER } else { 1.0 };
        if self.paused || self.waits() {
            0.0
        } else {
            dt * self.speed * faster
        }
    }

    /// More looks for each picture on a fast card, fewer pixels on a slow one, by
    /// the time from frame to frame that the card was busy.
    fn pace(&mut self, busy: f64) {
        if self.gas.as_ref().is_some_and(GasStar::is_making) {
            // The star beside it takes a part of the card, for some seconds only.
            self.took.clear();
            return;
        }
        self.took.push_back(busy);
        if self.took.len() < 40 {
            return;
        }
        let mut all: Vec<f64> = self.took.iter().copied().collect();
        all.sort_by(f64::total_cmp);
        let usual = all[all.len() / 2];
        let one = usual / self.looks as f64;
        let (looks, share) = (self.looks, self.share);
        if self.fixed {
        } else if usual > self.enough {
            if self.looks > 1 {
                self.looks -= 1;
            } else if self.share + 1 < SHARES.len() {
                self.share += 1;
            }
        } else if usual < 0.45 * self.enough && self.share > 0 {
            self.share -= 1;
        } else if self.share == 0 && usual + one < 0.75 * self.enough && self.looks < 4 {
            self.looks += 1;
        }
        if (looks, share) != (self.looks, self.share) {
            self.took.clear();
        } else {
            self.took.pop_front();
        }
    }

    /// Draws a picture, over `dt` of the hole's time, in several submissions.
    /// The last one is left to the caller.
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        window: &wgpu::TextureView,
        size: (u32, u32),
        dt: f64,
        real: f64,
    ) -> wgpu::CommandEncoder {
        let share = SHARES[self.share];
        let small = (
            (size.0 as f64 * share) as u32 & !1,
            (size.1 as f64 * share) as u32 & !1,
        );
        let mut seen = self.seen();
        self.hole.disc = hole::Disc {
            // It gets thin bit by bit, by powers: at full strength it hides all.
            dense: self.disc.dense * (12.0 * (self.there - 1.0)).exp() * self.there,
            mist: self.disc.mist * self.there,
            stains: if self.pattern {
                self.disc.stains
            } else {
                (0.0, 0.0)
            },
            ..self.disc
        };
        let white = if seen.accurate {
            let wide = size.0 as f64 / size.1 as f64;
            let (white, infrared) = self.hole.disc.metered(&seen, wide);
            self.metered = white;
            // Not on and off as the view turns.
            self.infrared = infrared > if self.infrared { 0.15 } else { 0.2 };
            let goal = match self.for_stars {
                true => hole::NIGHT.ln(),
                false => self.metered.ln(),
            };
            // As an eye or a camera does it: soon, not at once.
            let from = self.white.unwrap_or(goal);
            let white = from + (goal - from) * (1.0 - (-5.0 * real).exp());
            self.white = Some(white);
            (white - self.stops * std::f64::consts::LN_2).exp()
        } else {
            1.0
        };
        if let Some(f) = self.fall.as_ref().filter(|_| self.fresh) {
            for _ in 0..AT_ONCE.0 {
                let mut enc = device.create_command_encoder(&Default::default());
                f.go(device, queue, &mut enc, &mut self.hole, &seen, AT_ONCE.1);
                queue.submit([enc.finish()]);
            }
            self.fresh = false;
        }
        if self.falling.is_some() {
            if self.fell > OVER {
                self.falling = None;
            }
            // The torn star spreads and gets faint. A camera would open up.
            let faint = ((self.fell - 540.0) / 160.0).clamp(0.0, 1.0);
            seen.exposure = 0.8 + 1.3 * faint;
        }
        let exposure = seen.exposure;
        for k in 0..self.looks {
            // The shutter is open for half of the time.
            let part = match (self.looks, k) {
                (1, _) => 1.0,
                (n, 0) => 0.5 + 0.5 / n as f64,
                (n, _) => 0.5 / n as f64,
            };
            let gone = self.move_on(dt * part);
            self.fell += gone;
            seen = self.seen();
            (seen.white, seen.exposure) = (white, exposure);
            let mut enc = device.create_command_encoder(&Default::default());
            let falls = self.falling.is_some();
            if let Some(f) = self.fall.as_ref().filter(|_| falls) {
                f.go(device, queue, &mut enc, &mut self.hole, &seen, gone);
            }
            let fallen = self.fall.as_ref().filter(|_| falls).map(|f| f.fallen());
            self.hole.look(
                device,
                queue,
                &mut enc,
                &seen,
                fallen.as_ref(),
                small,
                (k, self.looks),
            );
            queue.submit([enc.finish()]);
        }
        let mut enc = device.create_command_encoder(&Default::default());
        self.hole
            .develop(device, queue, &mut enc, window, size, 1.0);
        enc
    }

    /// The name of what is seen, which look it is, and on a click what is true.
    fn name(&mut self, ui: &mut egui::Ui) {
        ui.set_max_width(620.0);
        if let Some(gas) = self.gas.as_ref().filter(|g| g.is_shown()) {
            return gas.name(ui, &mut self.said);
        }
        let name = match (self.falling, self.known) {
            (Some(k), _) => FALLS[k].1,
            (None, Some(k)) => KNOWN[k].name,
            (None, None) => "A black hole",
        };
        ui.horizontal(|ui| {
            let label = RichText::new(name)
                .size(22.0)
                .color(Color32::from_gray(235));
            let label = egui::Label::new(label).sense(egui::Sense::click());
            let label = ui
                .add(label)
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let (look, colour) = match self.is_accurate() {
                true => ("ACCURATE LOOK", Color32::from_rgb(140, 214, 160)),
                false => ("MOVIE LOOK", Color32::from_rgb(232, 178, 96)),
            };
            ui.label(RichText::new(look).color(colour).strong());
            let what = ui.link("What is real here?");
            if label.clicked() || what.clicked() {
                self.said ^= true;
            }
        });
        // Players would take a black sky for a fault.
        let times = self.metered / hole::NIGHT;
        if self.is_accurate() && times > 1e3 {
            let text = match self.for_stars {
                true => {
                    "Exposed for the stars, without the glare that would hide them in any lens. \
                         E: for the disc."
                        .into()
                }
                false => format!(
                    "The disc outshines the stars {} times. E: expose for the stars.",
                    grouped(times)
                ),
            };
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
        }
        if self.is_accurate() && self.infrared && !self.for_stars {
            let text = "The dark part of the disc glows in infrared, which no eye sees. More \
                        exposure shows more of it.";
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
        }
        if let Some(text) = self.gas.as_ref().and_then(GasStar::word) {
            ui.label(RichText::new(text).color(Color32::from_gray(235)));
        }
        if self.gas.is_some() && self.falling == Some(0) && self.disc.spin.a > 0.0 {
            let text = "This hole spins, and the gas cannot do that yet: the pieces of this star \
                        do not feel each other.";
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
        }
        // What there is to do, until somebody has done it.
        if self.falling.is_none() && self.going == Going::Hovers && !self.threw {
            let text = match self.gas.is_some() && self.disc.spin.a == 0.0 {
                true => {
                    "1: a star is thrown at a hole and torn apart as gas. 2 and 3: other stars, as \
                     loose pieces. G: fall in. Drag and wheel: look around."
                }
                false => "1, 2 and 3 throw a star at it. G: fall in. Drag and wheel: look around.",
            };
            ui.label(RichText::new(text).color(Color32::from_gray(235)));
        }
        // The first hole has none, and its streams are the plain ones.
        if self.falling.is_some() && self.disc.spin.a == 0.0 {
            let text = "This hole does not spin, so the star's stream stays flat. Give it a spin \
                        and throw again: it winds around.";
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
        }
        if self.ended {
            let text = match self.disc.spin.a > 0.0 {
                true => {
                    "Just above the inner horizon. What is below it in a real hole, nobody knows."
                }
                false => "Just above the middle. What is there in a real hole, nobody knows.",
            };
            ui.label(RichText::new(format!("{text} C: back.")).color(Color32::from_gray(200)));
        }
    }

    /// Is there a camera between the light and the screen? Not for the stars: the
    /// glare of the disc in any lens is brighter than all of them.
    fn through(&self) -> bool {
        self.camera && !self.for_stars
    }

    /// What of the picture is measured, worked out, made up and left out.
    fn truth(&self, ui: &mut egui::Ui) {
        let gas = self.shows_gas();
        let honest = match (self.falling, self.accurate) {
            _ if gas => &hole_gas::HONEST,
            (Some(_), _) => &STAR,
            (None, true) => &ACCURATE,
            (None, false) => &MOVIE,
        };
        ui.set_max_width(400.0);
        let line = |ui: &mut egui::Ui, title: &str, text: &str| {
            ui.label(RichText::new(title).color(ACCENT).strong());
            ui.label(RichText::new(text).color(Color32::from_gray(200)));
            ui.add_space(3.0);
        };
        if let Some(k) = self.known.filter(|_| self.falling.is_none() && !gas) {
            let hole = &KNOWN[k];
            line(ui, "This hole", hole.measured);
            let title = match hole.thin {
                true => "Is there such a disc?",
                false => "There is no such disc",
            };
            line(ui, title, hole.really);
        }
        line(ui, "Measured", honest.measured);
        line(ui, "Worked out, and checked", honest.worked_out);
        line(ui, "Made up", honest.made_up);
        if self.is_accurate() && !gas {
            let camera = if self.through() { CAMERA } else { BARE };
            line(ui, "The camera", camera);
        }
        line(ui, "Left out", honest.left_out);
    }

    /// What is known about where the eye is.
    fn place(&self, ui: &mut egui::Ui) {
        let spin = self.disc.spin;
        let far = match &self.faller {
            Some((eye, _)) => eye.at().0,
            None => self.now.far,
        };
        let suns = match self.falling {
            Some(_) => SUNS,
            None => self.disc.matter.suns,
        };
        let km = far * suns * light::SUN / 1e3;
        let long = match km {
            x if x > 1e10 => format!("{:.0} times the Earth's distance from the Sun", x / 1.496e8),
            x if x > 1e6 => format!("{:.0} million km", x / 1e6),
            x => format!("{x:.0} km"),
        };
        ui.label(format!("{far:.2} GM/c² from its middle"));
        ui.label(RichText::new(long).color(DIM).small());
        let inside = far < spin.horizon();
        let clock = match self.going {
            Going::Falls if inside => "Inside the horizon. No way back.".into(),
            Going::Falls => "Falling freely".to_string(),
            how => {
                let own = Eye::new(
                    spin,
                    far,
                    self.now.seen().eye,
                    DVec3::X,
                    DVec3::Y,
                    DVec3::ZERO,
                );
                // What a clock here has run when one far away has run a second.
                let (energy, _) = own.energy();
                let slow = energy_to_clock(spin, far, how, energy);
                format!("Time runs at {:.0}% here", 100.0 * slow)
            }
        };
        ui.label(clock);
    }

    fn ui(&mut self, ui: &egui::Context, fps: f64) {
        /// Height of a screen, in points, with room for the open panel.
        const ROOMY: f32 = 760.0;
        if let Some(gas) = &self.gas {
            gas.over(ui);
        }
        egui::Area::new(egui::Id::unique("hole's name"))
            .anchor(egui::Align2::LEFT_BOTTOM, [12.0, -12.0])
            .show(ui, |ui| {
                // From close by the disc is white behind it.
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(170))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| self.name(ui));
            });
        let mut ways = vec![(self.from.back(), "Esc", true)];
        let comes = self.gas.as_ref().is_some_and(GasStar::is_asked);
        if self.falling.is_none() && self.going == Going::Hovers && !comes {
            ways.push((THROW, "Key 1. Keys 2 and 3 throw others.", false));
        }
        match hole_way::pills(ui, "from the hole", &ways, 1.0, None) {
            Some(0) => self.leaves = true,
            Some(_) => self.throws = true,
            None => {}
        }
        if self.said {
            egui::Area::new(egui::Id::unique("hole's truth"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, 14.0])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_black_alpha(238))
                        .inner_margin(12.0)
                        .show(ui, |ui| self.truth(ui));
                });
        }
        if !self.show_hud {
            return;
        }
        egui::Window::new(RichText::new("A BLACK HOLE").color(ACCENT).strong())
            .anchor(egui::Align2::LEFT_TOP, [14.0, 14.0])
            // On a small screen it would hide half of the hole, and its name.
            .default_open(ui.content_rect().height() >= ROOMY)
            .resizable(false)
            .show(ui, |ui| {
                if let Some(gas) = self.gas.as_mut().filter(|g| g.is_shown()) {
                    return gas.panel(ui, fps);
                }
                ui.set_max_width(282.0);
                ui.label(format!("{fps:.0} fps  ·  trial"));
                self.place(ui);
                ui.separator();
                self.controls(ui);
                ui.separator();
                let keys = "Drag: around it. Wheel: nearer. Right drag: look around. C: back. \
                            Space: stop. [ ]: slower, faster. 1, 2, 3: a star falls, 0: none. F: fly there. H: hide this. Esc: back.";
                ui.label(RichText::new(keys).color(DIM).small());
            });
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        if self.falling.is_some() {
            let minutes = FASTER * self.speed * 4.925_49e-6 * SUNS / 60.0;
            let text = format!("Hole: half a million Suns. {minutes:.1} minutes a second");
            ui.label(text);
        }
        ui.horizontal_wrapped(|ui| {
            for (k, hole) in KNOWN.iter().enumerate() {
                if ui
                    .selectable_label(self.known == Some(k), hole.name)
                    .clicked()
                {
                    let at_home = self.goal == home(self.known, self.accurate);
                    self.known = Some(k);
                    match self.accurate {
                        true => self.disc.outer = hole.ends,
                        false => self.other_edge = hole.ends,
                    }
                    if at_home {
                        self.goal = home(self.known, self.accurate);
                    }
                    self.disc.spin.a = hole.spin;
                    self.disc.matter = Matter {
                        suns: hole.suns,
                        fed: hole.fed,
                    };
                    (self.falling, self.stops) = (None, 0.0);
                    self.go(Going::Hovers);
                }
            }
        });
        let mut spin = self.disc.spin.a;
        let slider = egui::Slider::new(&mut spin, 0.0..=FASTEST).text("Spin  (1: the most)");
        if ui.add(slider).changed() {
            self.disc.spin.a = spin;
            (self.known, self.falling) = (None, None);
            if self.going == Going::Falls {
                self.go(Going::Falls);
            }
        }
        if self.is_accurate() {
            let m = &mut self.disc.matter;
            let mut share = m.eddington(self.disc.spin);
            let suns = egui::Slider::new(&mut m.suns, 3.0..=1e11).logarithmic(true);
            let suns = suns.custom_formatter(|x, _| match x {
                x if x < 1e5 => format!("{x:.0}"),
                x if x < 1e9 => format!("{:.2} million", x / 1e6),
                x => format!("{:.2} billion", x / 1e9),
            });
            let fed = egui::Slider::new(&mut share, 1e-7..=1.0).logarithmic(true);
            let fed = fed.custom_formatter(|x, _| match x {
                x if x < 1e-4 => format!("{:.1} millionths", x * 1e6),
                x => format!("{:.2}%", x * 100.0),
            });
            let heavier = ui.add(suns.text("Suns")).changed();
            let more = ui.add(fed.text("of the most light")).changed();
            if more || heavier {
                m.fed = Fed::Eddington(share);
                self.known = None;
            }
            let (at, _) = light::hottest(self.disc.spin);
            let hot = self.disc.matter.kelvin(self.disc.spin, at);
            ui.label(
                RichText::new(format!(
                    "Disc: from {:.2}, up to {hot:.0} K",
                    self.disc.inner()
                ))
                .color(DIM)
                .small(),
            );
            let stops = egui::Slider::new(&mut self.stops, -STOPS..=STOPS).text("Exposure, stops");
            ui.add(stops);
            ui.checkbox(&mut self.for_stars, "Expose for the stars  (E)");
            let camera = egui::Checkbox::new(&mut self.camera, "Through a camera  (B)");
            ui.add_enabled(!self.for_stars, camera);
        }
        ui.horizontal(|ui| {
            let ways = [
                (Going::Hovers, "Hover"),
                (Going::Around, "Go around"),
                (Going::Falls, "Fall in  (G)"),
            ];
            for (how, name) in ways {
                if ui.selectable_label(self.going == how, name).clicked() {
                    self.go(how);
                }
            }
        });
        let mut movie = !self.is_accurate();
        let look = egui::Checkbox::new(&mut movie, "Movie look  (M)");
        if ui.add_enabled(self.falling.is_none(), look).changed() {
            self.other_look();
        }
        if movie {
            ui.checkbox(&mut self.shift, "Shift of the light  (S)");
        }
        let edge = egui::Slider::new(&mut self.disc.outer, 8.0..=2000.0).logarithmic(true);
        ui.add(edge.max_decimals(1).text("Disc ends at, GM/c²"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.show_disc, "Disc  (D)");
            ui.checkbox(&mut self.pattern, "Its pattern  (P)");
        });
        if self.falling.is_none() {
            let long = self.speed * self.disc.matter.second();
            let long = match long {
                x if x < 0.1 => format!("{:.2} thousandths of a second", x * 1e3),
                x if x < 100.0 => format!("{x:.1} seconds"),
                x if x < 6e3 => format!("{:.0} minutes", x / 60.0),
                x if x < 3e5 => format!("{:.0} hours", x / 3600.0),
                x => format!("{:.0} days", x / 86_400.0),
            };
            ui.label(
                RichText::new(format!("A second on the screen: {long} there"))
                    .color(DIM)
                    .small(),
            );
        }
    }
}

/// A large number in words that can be read: 4 billion.
fn grouped(x: f64) -> String {
    let names = [
        (1e12, " million million"),
        (1e9, " billion"),
        (1e6, " million"),
        (1e3, ",000"),
    ];
    let (size, name) = names.into_iter().find(|n| x >= n.0).unwrap_or((1.0, ""));
    format!("{:.0}{name}", x / size)
}

/// How fast the eye's clock runs against one far away: the time that passes there
/// for each second here, the other way up. `energy` is that of an eye that hovers.
fn energy_to_clock(spin: Spin, r: f64, how: Going, energy: f64) -> f64 {
    match how {
        // Without angular momentum the energy is just that.
        Going::Hovers | Going::Falls => energy,
        Going::Around => {
            let v = spin.circling(r).clamp(0.0, 0.99);
            energy * (1.0 - v * v).sqrt()
        }
    }
}

/// The panels over a picture that is there.
fn lay_panels(
    renderer: &mut egui_wgpu::Renderer,
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    enc: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    jobs: &[egui::ClippedPrimitive],
    screen: &egui_wgpu::ScreenDescriptor,
) {
    renderer.update_buffers(device, queue, enc, jobs, screen);
    let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("hud"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    renderer.render(&mut pass.forget_lifetime(), jobs, screen);
}

impl Gfx {
    pub fn open_hole(&mut self, made: HoleMode) {
        self.hole = Some(made);
        self.window.set_title("Cosmos Engine · a black hole");
        self.frame_times.clear();
        self.buttons = (false, false);
        self.last_frame = Instant::now();
    }

    fn close_hole(&mut self) {
        self.hole = None;
        self.window.set_title("Cosmos Engine · ring");
        self.frame_times.clear();
        self.last_frame = Instant::now();
    }

    pub fn hole_input(&mut self, event: &WindowEvent) {
        let egui = &self.egui_ctx;
        let over_ui = egui.egui_wants_pointer_input() || egui.is_pointer_over_egui();
        let typing = egui.egui_wants_keyboard_input();
        let lines = self.config.height as f64;
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let Some(h) = self.hole.as_mut() else { return };
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed && !over_ui;
                match button {
                    MouseButton::Left => self.buttons.0 = down,
                    MouseButton::Right | MouseButton::Middle => self.buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - self.mouse.0, position.y - self.mouse.1);
                self.mouse = (position.x, position.y);
                if let Some(gas) = h.gas.as_mut().filter(|g| g.is_on()) {
                    if self.buttons.0 {
                        gas.drag(dx, dy);
                    } else if self.buttons.1 {
                        gas.look(dx, dy, lines);
                    }
                } else if self.buttons.0 && h.faller.is_some() {
                    // It falls where it falls. What can be turned is the view.
                    h.look(dx, dy, lines);
                } else if self.buttons.0 {
                    h.flight = None;
                    h.goal.drag(dx, dy);
                } else if self.buttons.1 {
                    h.flight = None;
                    h.look(dx, dy, lines);
                }
            }
            WindowEvent::Focused(false) => self.buttons = (false, false),
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                if let Some(gas) = h.gas.as_mut().filter(|g| g.is_on()) {
                    gas.zoom(steps);
                    return;
                }
                h.flight = None;
                if h.faller.is_none() {
                    h.goal.zoom(steps);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !typing =>
            {
                let key = match pressed(&event.logical_key, self.held, event.repeat) {
                    Pressed::Key(key) => key,
                    // To before the throw.
                    Pressed::Undo => {
                        if let Some(gas) = &mut h.gas {
                            gas.leave(Then::Back);
                        }
                        return;
                    }
                    _ => return,
                };
                if h.key_for_gas(key) {
                    return;
                }
                match key {
                    Key::Named(NamedKey::Space) => h.paused ^= true,
                    Key::Named(NamedKey::Escape) => self.close_hole(),
                    Key::Character(c) => match c.as_str() {
                        "0" => h.falling = None,
                        "1" => h.throw(device, queue, 0),
                        "2" => h.throw(device, queue, 1),
                        "3" => h.throw(device, queue, 2),
                        "s" | "S" => h.shift ^= true,
                        "m" | "M" => h.other_look(),
                        "p" | "P" => h.pattern ^= true,
                        "b" | "B" => h.camera ^= true,
                        "e" | "E" => (h.for_stars, h.stops) = (!h.for_stars, 0.0),
                        "g" | "G" => h.go(match h.going {
                            Going::Falls => Going::Hovers,
                            _ => Going::Falls,
                        }),
                        "d" | "D" => h.show_disc ^= true,
                        "f" | "F" => h.fly(),
                        "c" | "C" => {
                            h.go(Going::Hovers);
                            (h.goal, h.flight) = (home(h.known, h.accurate), None);
                        }
                        "+" | "=" => h.stops = (h.stops + 0.5).min(STOPS),
                        "-" => h.stops = (h.stops - 0.5).max(-STOPS),
                        "h" | "H" => h.show_hud ^= true,
                        "[" => h.speed = (h.speed / 2.0).max(SPEED / 64.0),
                        "]" => h.speed = (h.speed * 2.0).min(SPEED * 16.0),
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A frame of the hole, in place of `redraw`.
    pub fn redraw_hole(&mut self, el: &ActiveEventLoop, args: &Args) {
        // The next frame starts when the last one is done. Gas has its own way to wait.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        if let Some(r) = &self.record {
            crate::patch_mode::hold_until(self.last_frame + r.until_next());
        }
        frame_log::now(At::Steps);
        let now = Instant::now();
        let real_dt = (now - self.last_frame).as_secs_f64();
        // A film that is rendered has its own time.
        let film = self.record.as_ref();
        let real_dt = film.map_or(real_dt, |r| r.since_last(real_dt));
        self.last_frame = now;
        self.frames += 1;
        self.frame_stats(real_dt);
        if let Err(e) = self.begin_recording(args) {
            return self.record_failed(el, e);
        } else if let Some(r) = self.record.as_mut() {
            _ = r.tick(real_dt);
        }
        let fps = self.stats.fps;
        let size = (self.config.width, self.config.height);
        let h = self.hole.as_mut().expect("the hole is open");
        h.step_gas(&self.ctx.device, &self.ctx.queue, real_dt.min(0.1));
        h.step(real_dt.min(0.1));

        frame_log::now(At::Screen);
        let Some(tex) = picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let view = tex.texture.create_view(&Default::default());
        frame_log::now(At::Hud);
        let raw = self.egui_state.take_egui_input(&self.window);
        let mut out = self.egui_ctx.run_ui(raw, |ui| h.ui(ui.ctx(), fps));
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let jobs = self
            .egui_ctx
            .tessellate(crate::bench::panels(out.shapes), out.pixels_per_point);
        frame_log::now(At::Encode);
        for (id, deltas) in out.textures_delta.set.drain() {
            frame_log::note(What::Letters);
            for delta in &deltas {
                self.egui_renderer
                    .update_texture(&self.ctx.device, &self.ctx.queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };
        let (device, queue) = (&self.ctx.device, &self.ctx.queue);
        let mut shot = None;
        let mut recorded = false;
        let mut film = self.record.as_mut();
        let mut panels = |enc: &mut wgpu::CommandEncoder| {
            lay_panels(
                &mut self.egui_renderer,
                (device, queue),
                enc,
                &view,
                &jobs,
                &screen,
            );
            shot = args
                .screenshot
                .as_ref()
                .filter(|_| self.frames >= args.screenshot_after)
                .map(|path| (path, bench::encode_capture(device, enc, &tex.texture)));
            recorded = (film.as_mut()).is_some_and(|r| r.capture(device, enc, &tex.texture));
        };
        if h.shows_gas() {
            h.draw_gas(&view, size, real_dt, panels);
        } else {
            let begun = Instant::now();
            let dt = h.passes(real_dt.min(0.1));
            // While it waits, nothing of it changes.
            let real = if h.waits() { 0.0 } else { real_dt.min(0.1) };
            let mut enc = h.draw(device, queue, &view, size, dt, real);
            panels(&mut enc);
            frame_log::now(At::Submit);
            let index = queue.submit([enc.finish()]);
            frame_log::now(At::Card);
            // How long the card is busy with it: nothing else is waiting for it here.
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(index.clone()),
                timeout: None,
            });
            h.pace(begun.elapsed().as_secs_f64() * 1e3);
            self.in_flight = Some(index);
        }
        for id in out.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        queue.present(tex);
        frame_log::shown();
        frame_log::now(At::Deeds);
        if self.go_on_recording(el, recorded) {
            return;
        }
        let device = &self.ctx.device;
        if self.hole.as_ref().is_some_and(|h| h.leaves) {
            return self.close_hole();
        }
        let h = self.hole.as_mut().expect("the hole is open");
        if std::mem::take(&mut h.throws) && !h.key_for_gas(&Key::Character("1".into())) {
            h.throw(device, &self.ctx.queue, 0);
        }
        let mut done = args.frames.is_some_and(|n| self.frames >= n);
        if let Some((path, picture)) = shot {
            bench::save_capture(device, picture, path, self.config.format);
            eprintln!("saved {}, {fps:.0} fps", path.display());
            done = true;
        }
        if done {
            let mut took: Vec<f64> = h.took.iter().copied().collect();
            took.sort_by(f64::total_cmp);
            let usual = took.get(took.len() / 2).copied().unwrap_or(f64::NAN);
            let seconds = h.begun.elapsed().as_secs_f64();
            eprintln!(
                "black hole: {usual:.2} ms a frame, {} looks, share {}, {seconds:.0} s",
                h.looks, SHARES[h.share]
            );
            el.exit();
        }
    }
}

#[cfg(test)]
impl HoleMode {
    /// The mean brightness, 0 to 255, of what it shows after half a second.
    pub fn light_of_a_picture(&mut self, ctx: &cosmos_gpu::GpuContext) -> f64 {
        let (device, queue) = (&ctx.device, &ctx.queue);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 320,
                height: 180,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut last = None;
        for _ in 0..30 {
            self.step(1.0 / 60.0);
            let mut enc = self.draw(device, queue, &view, (320, 180), 0.1, 1.0 / 60.0);
            last = Some(bench::encode_capture(device, &mut enc, &texture));
            queue.submit([enc.finish()]);
        }
        let all = last.expect("a picture").buffer;
        all.map_async(wgpu::MapMode::Read, .., |r| r.expect("map"));
        let done = device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("poll");
        let data = all.get_mapped_range(..).expect("mapped");
        let colours = data.iter().enumerate().filter(|x| x.0 % 4 < 3);
        colours.map(|x| f64::from(*x.1)).sum::<f64>() / (320.0 * 180.0 * 3.0)
    }

    /// Is there a button with these words, and does a click on it lead away?
    pub fn leaves_by(&mut self, text: &str) -> bool {
        let ctx = egui::Context::default();
        let size = egui::vec2(1280.0, 720.0);
        let mut at = None;
        for k in 0..6 {
            let mut events = vec![];
            if let Some(pos) = at.filter(|_| k > 2) {
                events.push(egui::Event::PointerMoved(pos));
                if k > 3 {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: k == 4,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
            }
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(f64::from(k) / 60.0),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| self.ui(ui.ctx(), 60.0));
            out.textures_delta.clear();
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape
                    && t.galley.text() == text
                {
                    at = Some(t.visual_bounding_rect().center());
                }
            }
            assert!(k > 4 || !self.leaves, "before the click");
        }
        self.leaves
    }
}

#[cfg(test)]
#[path = "hole_gas_tests.rs"]
mod gas_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_is_thrown_with_the_mouse_too() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let plan = Plan::default();
        let mut h = HoleMode::new(&ctx.device, &ctx.queue, format, &plan, true);
        assert!(!h.leaves_by(THROW) && h.throws, "it is there");
        h.throws = false;
        h.throw(&ctx.device, &ctx.queue, 0);
        assert!(!h.leaves_by(THROW) && !h.throws, "one falls already");
    }

    #[test]
    fn a_plan_is_read_and_checked() {
        let mut p = Plan::default();
        for ok in ["fly=1", "at=4", "far=20", "above=-5", "star=1", "film=1"] {
            assert!(p.set(ok).is_some(), "{ok}");
        }
        assert_eq!(
            (p.fly, p.star, p.film, p.far),
            (true, true, true, Some(20.0))
        );
        assert!(p.set("far=1").is_some() && p.far == Some(1.01));
        assert!(p.set("spin=2").is_some() && p.spin == Some(FASTEST));
        assert!(p.movie, "the film's look is a movie look");
        for bad in ["far", "far=x", "x=1", "at=nan"] {
            assert!(p.set(bad).is_none(), "{bad}");
        }
    }

    /// The flight has no jumps, never goes back, and ends outside of where light
    /// circles.
    #[test]
    fn the_flight_is_smooth() {
        let dt = 1.0 / 60.0;
        let mut last: Option<([f64; 7], [f64; 7])> = None;
        for k in 0..=(FLIGHT / dt) as usize {
            let p = flight(k as f64 * dt).numbers();
            if let Some((q, before)) = last {
                let rate: [f64; 7] = std::array::from_fn(|i| (p[i] - q[i]) / dt);
                assert!(rate[0] <= 1e-9, "goes back at {k}");
                assert!(rate[0] > -1.5 && rate[2].abs() < 30.0, "{rate:?} at {k}");
                if k > 1 {
                    assert!((rate[0] - before[0]).abs() < 0.05, "{k}: {rate:?}");
                    for i in 1..7 {
                        assert!((rate[i] - before[i]).abs() < 1.6, "{i} {k}: {rate:?}");
                    }
                }
                last = Some((p, rate));
            } else {
                last = Some((p, [0.0; 7]));
            }
        }
        let end = flight(FLIGHT);
        assert!(end.far > 3.1 && end.far < 3.3);
    }

    /// However fast time goes, an eye that falls comes nearer with every step and
    /// stops at the end, above the middle.
    #[test]
    fn a_fall_never_jumps_over_the_middle() {
        for a in [0.0, 0.05, 0.6, FASTEST] {
            let spin = Spin { a };
            for (far, above) in [(1.01 * spin.horizon(), 7.0), (36.0, 7.0), (24.0, 60.0)] {
                for dt in [0.05, 0.8, 3.2, 20.0, 60.0] {
                    let pose = Pose {
                        far,
                        above,
                        ..Pose::START
                    };
                    let mut eye = pose.seen().body(spin);
                    let mut last = eye.at().0;
                    let mut steps = 0;
                    loop {
                        let ended = sink(&mut eye, dt);
                        let r = eye.at().0;
                        let what = format!("spin {a}, from {far}, {dt}: {last} to {r}");
                        assert!(r < last && r > 0.8 * last, "{what}");
                        assert!(r > 0.97 * spin.end() && spin.end() > spin.under(), "{what}");
                        if ended {
                            break;
                        }
                        last = r;
                        steps += 1;
                        assert!(steps < 100_000, "{what}");
                    }
                    // The same in one go, as the films do it.
                    let mut once = pose.seen().body(spin);
                    assert!(once.sink(1e6) && once.at().0 > 0.97 * spin.end());
                    let off = (once.energy().0 - eye.energy().0).abs();
                    // Let go just outside of a horizon where all is steep, it is worse.
                    assert!(
                        far < 2.0 || off < 1e-3,
                        "spin {a}, from {far}: energy off by {off}"
                    );
                }
            }
        }
    }

    /// Whoever falls and looks straight in never sees nothing but black, and the view
    /// never turns fast.
    #[test]
    fn the_view_of_a_fall_turns_back_to_the_sky() {
        for a in [0.0, 0.6, FASTEST] {
            let spin = Spin { a };
            for far in [24.0, 36.0] {
                let mut view = Pose { far, ..Pose::START };
                let still = Pose { roll: 0.0, ..view };
                let mut eye = still.seen().body(spin);
                let dt = 1.0 / 60.0;
                let mut most = 0.0f64;
                let mut ended = false;
                while !ended {
                    ended = sink(&mut eye, SPEED * dt);
                    let up = turned_up(&eye, &view, view.up, dt);
                    assert!((up - view.up).abs() < 0.51, "{up} after {}", view.up);
                    view.up = up;
                    // Which part of a picture of 16 to 9 is black?
                    let turn = view.turn(DVec3::X, DVec3::Y);
                    let tan = (0.5 * view.wide.to_radians()).tan();
                    let mut black = 0;
                    for k in 0..16 * 9 {
                        let x = ((k % 16) as f64 - 7.5) / 4.5 * tan;
                        let y = ((k / 16) as f64 - 4.0) / 4.5 * tan;
                        let v = turn * DVec3::new(x, y, -1.0);
                        let d = DVec3::new(v.x, v.y, -v.z);
                        let came = hole::walk_double(&eye, None, [0.0; 2], d, 1.0);
                        black += usize::from(matches!(came, Came::Hole));
                    }
                    most = most.max(black as f64 / 144.0);
                }
                println!(
                    "spin {a}, from {far}: at most {most:.2} black, up {:.0}",
                    view.up
                );
                assert!(most < 0.6, "spin {a}, from {far}: {most}");
            }
        }
    }

    /// The accurate look opens on the giant with its wide disc, the movie look as it always
    /// has, and each keeps its own edge of the disc.
    #[test]
    fn each_look_has_its_own_first_picture() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let open = |plan: &Plan| HoleMode::new(&ctx.device, &ctx.queue, format, plan, true);
        let mut h = open(&Plan::default());
        let is = |h: &HoleMode| (h.known, h.disc.outer, h.goal);
        let giant = (Some(light::FIRST), 90.0, Pose::FARTHER);
        assert_eq!(is(&h), giant);
        h.other_look();
        assert_eq!(is(&h), (Some(light::FIRST), light::EDGE, Pose::START));
        // An edge that the player chose stays with its look, and so does a place.
        (h.disc.outer, h.goal.far) = (12.0, 50.0);
        h.other_look();
        assert_eq!((h.disc.outer, h.goal.far), (90.0, 50.0));
        h.other_look();
        assert_eq!(h.disc.outer, 12.0);
        let movie = open(&Plan {
            movie: true,
            ..Plan::default()
        });
        assert_eq!(is(&movie), (Some(0), light::EDGE, Pose::START));
        // A star that is thrown from there is seen from as near as ever.
        let mut h = open(&Plan::default());
        h.throw(&ctx.device, &ctx.queue, 0);
        assert_eq!((h.goal.far, h.goal.above), (46.0, Pose::START.above));
        let quasar = open(&Plan {
            known: Some(0),
            ..Plan::default()
        });
        assert_eq!(is(&quasar), (Some(0), light::EDGE, Pose::START));
    }

    /// Zoom reaches both ends and stays there.
    #[test]
    fn zoom_stops_far_away() {
        let mut p = Pose::START;
        for _ in 0..200 {
            p.zoom(1.0);
        }
        assert!(p.far > 1.0 && p.far < 1.001);
        for _ in 0..400 {
            p.zoom(-1.0);
        }
        assert!((p.far - FARTHEST).abs() < 1e-6);
    }

    /// Pictures without a window: the flight, or a star that falls
    /// (`COSMOS_HOLE_STAR`), into the folder `COSMOS_HOLE_PICTURES`, one every
    /// `COSMOS_HOLE_EVERY` seconds, `COSMOS_HOLE_LINES` high, of
    /// `COSMOS_HOLE_LOOKS` looks. Or all of them into the video
    /// `COSMOS_HOLE_CLIP`, with ffmpeg.
    #[test]
    fn a_frame_without_a_window() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let folder = std::env::var_os("COSMOS_HOLE_PICTURES");
        let number = |key: &str, or: f64| {
            let text = std::env::var(key).ok();
            text.map_or(or, |t| t.parse().expect("a number"))
        };
        let every = number("COSMOS_HOLE_EVERY", FLIGHT);
        let (device, queue) = (&ctx.device, &ctx.queue);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let plan = Plan {
            looks: Some(number("COSMOS_HOLE_LOOKS", 1.0) as u32),
            ..Plan::default()
        };
        let mut h = HoleMode::new(device, queue, format, &plan, false);
        let star = std::env::var_os("COSMOS_HOLE_STAR").is_some();
        let lines = number("COSMOS_HOLE_LINES", 180.0) as u32;
        let size = (lines * 16 / 9, lines);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut clip = std::env::var_os("COSMOS_HOLE_CLIP").map(|file| {
            use std::process::{Command, Stdio};
            let (wide, rate) = (format!("{}x{}", size.0, size.1), 1.0 / every);
            let from = ["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &wide];
            let to = ["-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p"];
            let mut ffmpeg = Command::new("ffmpeg");
            ffmpeg.args(["-v", "error"]).args(from);
            ffmpeg.args(["-r", &format!("{rate:.3}"), "-i", "-"]);
            ffmpeg.args(to).args(["-movflags", "+faststart"]).arg(file);
            ffmpeg.stdin(Stdio::piped()).spawn().expect("ffmpeg")
        });
        if star {
            h.throw(device, queue, 0);
            h.there = 0.0;
        }
        let from = number("COSMOS_HOLE_FROM", 0.0);
        let mut k = 0;
        while k as f64 * every <= FLIGHT + 1e-9 {
            let second = from + k as f64 * every;
            k += 1;
            if !star {
                h.now = flight(second);
            }
            let dt = h.passes(every.min(0.1));
            let mut enc = h.draw(device, queue, &view, size, dt, every.min(0.1));
            let picture = bench::encode_capture(device, &mut enc, &texture);
            queue.submit([enc.finish()]);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            if let Some(clip) = &mut clip {
                let all = picture.buffer.slice(..);
                all.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
                device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("poll");
                let data = all.get_mapped_range().expect("mapped");
                let to = clip.stdin.as_mut().expect("a pipe");
                for row in data.chunks(picture.row as usize) {
                    std::io::Write::write_all(to, &row[..size.0 as usize * 4]).expect("write");
                }
            } else if let Some(folder) = &folder {
                let path = std::path::Path::new(folder).join(format!("hole-{k:04}.png"));
                bench::save_capture(device, picture, &path, format);
            }
        }
        if let Some(mut clip) = clip {
            drop(clip.stdin.take());
            assert!(clip.wait().expect("ffmpeg").success());
        }
    }

    /// Falling in does not end the fall of a star. The view turns up by itself, and
    /// back when the fall is over, but whoever turns it keeps it.
    /// White words on a white disc: nobody could read what is seen, nor find what is real.
    #[test]
    fn its_name_stands_on_dark() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut h = HoleMode::new(&ctx.device, &ctx.queue, format, &Plan::default(), true);
        let egui = egui::Context::default();
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        let mut shapes = vec![];
        // It fades in.
        for _ in 0..40 {
            let mut out = egui.run_ui(raw(), |ui| h.ui(ui.ctx(), 60.0));
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        let dark = shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Rect(r) if r.fill.a() >= 160 => Some(r.rect),
            _ => None,
        });
        let dark: Vec<_> = dark.collect();
        for words in ["ACCURATE LOOK", "What is real here?", "1, 2 and 3 throw"] {
            let at = shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with(words) => {
                    Some(t.visual_bounding_rect())
                }
                _ => None,
            });
            let at = at.unwrap_or_else(|| panic!("no {words}"));
            assert!(dark.iter().any(|r| r.contains_rect(at)), "{words}: {at:?}");
        }
    }

    #[test]
    fn a_star_goes_on_beside_an_eye_that_falls() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let (device, queue) = (&ctx.device, &ctx.queue);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let plan = Plan {
            star: true,
            looks: Some(1),
            far: Some(46.0),
            ..Plan::default()
        };
        let mut h = HoleMode::new(device, queue, format, &plan, true);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 320,
                height: 180,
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
        let frame = |h: &mut HoleMode| {
            let dt = 1.0 / 60.0;
            h.step(dt);
            let gone = h.passes(dt);
            let enc = h.draw(device, queue, &view, (320, 180), gone, dt);
            queue.submit([enc.finish()]);
        };
        for _ in 0..30 {
            frame(&mut h);
        }
        let (star, before) = (h.falling, h.fell);
        assert!(star.is_some());
        // The accurate look was chosen, and a falling star has none: the box says what is
        // seen, and the choice waits for the end.
        assert!(h.accurate && !h.is_accurate() && !h.seen().accurate);
        h.other_look();
        assert!(h.accurate && !h.is_accurate());
        h.falling = None;
        assert!(h.is_accurate());
        h.falling = star;
        h.go(Going::Falls);
        let mut last = h.time;
        while !h.ended {
            frame(&mut h);
            // Near the end by a hole that spins this clock goes back a little, by 0.06 in
            // all. A piece then waits.
            assert!(h.time > last - 0.02, "the star's time goes back");
            last = h.time;
        }
        assert_eq!(h.falling, star, "the star was wiped");
        assert!(h.fell > before + 50.0 && h.goal.up > 30.0);
        h.go(Going::Hovers);
        assert!(h.falling == star && h.goal.up == 0.0);
        // Now the player looks elsewhere.
        for _ in 0..60 {
            frame(&mut h);
        }
        h.go(Going::Falls);
        h.look(100.0, 0.0, 1000.0);
        let own = (h.goal.up, h.goal.aside);
        while !h.ended {
            frame(&mut h);
        }
        assert_eq!((h.goal.up, h.goal.aside), own);
    }

    /// What is under the pointer goes with it: the hole turns to the right when
    /// it is dragged to the right.
    #[test]
    fn a_drag_turns_the_hole_with_the_pointer() {
        let mut p = Pose {
            roll: 0.0,
            above: 0.0,
            ..Pose::START
        };
        let before = p.seen();
        // The place on the disc that is nearest to the eye.
        let near = before.eye.normalize() * 6.0;
        p.drag(20.0, 0.0);
        let after = p.seen();
        assert!(near.dot(after.right) > 0.1);
        p.drag(0.0, 20.0);
        assert!(p.above > 1.0, "dragged down, the eye goes up");
    }
}
