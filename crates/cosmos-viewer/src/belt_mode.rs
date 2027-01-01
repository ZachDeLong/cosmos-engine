//! A bare window onto the asteroid belt, to try the star in (ADR-051, ADR-052,
//! research/notes/orbit-kernel.md): `--belt`. A trial, reached from no menu.
//!
//! The simulation is a run of `cosmos_reference::belt_run` on the card. A star and
//! three worlds lie at the bottom (`lot`); dragging one out and letting go while the
//! pointer moves throws it. The planets can be taken the same way. A run can be gone back in
//! (`belt_bar`), saved and opened again. The planets stand where they do today and
//! can be flown to (`flying`, ADR-054). The belt is that of the known asteroids
//! (`real`, ADR-057) or made up, and the screen says which.

use crate::ahead::{Ahead, TO_PLAY, TO_SEE};
use crate::flick::Flick;
use crate::flight_suns::Suns;
use crate::flight_suns::near::before_the_disc;
use crate::frame_log::{self, At, What};
use crate::hole_way::{self, Door, News, Side, TO_HOLE, only};
use crate::hud::{ACCENT, BAD, DIM, WARN, count_text, grouped, loading_box};
use crate::render::flight::{self, Flight, HOME, MONTH, PACES, Thing, View, Who};
use crate::render::flight_draw::{self, FlightPass, Piece};
use crate::render::ring_draw::RingNow;
use crate::render::ring_map::Ice;
use crate::render::thrown::{Line, Mark};
use crate::render::{FrameUniform, Onto, Renderer, Theme};
use crate::sim::{may_differ, receipt, unused_path, write_file};
use crate::{Args, GRAB_POINTS, Gfx, Pressed, bench, flick_time, picture, pressed};
use cosmos_core::Vec3;
use cosmos_core::belt_run::{
    Body, Deed, FIRST_NEW, Last, Look, MAX_ASTEROIDS, MAX_ENCODED_BYTES, MOST_BODIES, Record, SUN,
    Start,
};
use cosmos_core::journey::{self, Journey};
use cosmos_core::replay::Receipt;
use cosmos_core::run4::End;
use cosmos_gpu::GpuContext;
use cosmos_gpu::asleep::Asleep;
use cosmos_gpu::belt::Block;
use cosmos_gpu::belt_run::{CardBelt, CardRun, TAKEN_EACH, check_room, keeps_on};
use cosmos_gpu::render::SharedAllocation;
use cosmos_reference::belt::{AU, YEAR, about, years};
use cosmos_reference::belt_run::{Goal, Stepper, TOO_CLOSE, block, blocks, body, rehearse};
use cosmos_reference::known::{self, Known};
use cosmos_reference::moons::{MAX_MOONS, Moon};
use cosmos_reference::planets::{World, radius_of, today, whole_on};
use cosmos_reference::system::System;
use cosmos_reference::whole;
use egui::RichText;
use flying::{Names, STAR, d, v};
use glam::DVec3;
pub(crate) use moons::is_world;
use real::Which;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use worlds::FASTEST_PACE;

mod at_sun;
pub mod broken;
mod coming;
mod flying;
mod hand;
mod lot;
mod moons;
mod news;
pub mod own;
pub mod real;
mod ride;
mod visit;
mod world_card;
mod worlds;

/// Made-up asteroids to choose from.
const COUNTS: [usize; 4] = [1_000_000, 5_000_000, 10_000_000, 50_000_000];
/// Threads that make them, and that bring the real ones to a day.
const HANDS: usize = 3;
const REAL_HANDS: usize = 6;
/// Milliseconds of steps in one frame, and on the way to another place in the
/// run. Faster than that, time runs slower than asked.
const STEPS: f64 = 10.0;
const SEEK: f64 = 25.0;
/// For so long a frame may work out itself where the bodies go.
const WAYS: Duration = Duration::from_millis(3);
/// Asteroid-steps in as many, before this card was measured: an RTX 5060 Ti
/// needs a tenth of the time.
const GUESS: f64 = 1.2e6;
/// Most steps of a system without asteroids in one frame.
const OWN_STEPS: usize = 1000;
/// Longest time to try a file before it is opened. It is checked as it plays too.
const REHEARSAL: Duration = Duration::from_secs(1);
/// Why a long run need not end in the same bits (ADR-052).
const ROUNDS: &str = "The graphics card does not always round the last digit alike, so in a long \
                      run some asteroids end up elsewhere.";
/// The run file's name unless the player gives another.
pub const FILE: &str = "belt-run.cosmosbelt";
/// The same for a journey, which has Saturn's ring in it too.
pub const JOURNEY: &str = "journey.cosmosjourney";
/// Speed a throw gets per length and second of the pointer, seen from [`HOME`],
/// and at most: 13 km/s is 1.
const THROW: f64 = 0.7;
const FASTEST: f64 = 3.0;
/// Two clicks within this many seconds and points are one double click.
const TWICE: (f64, f64) = (0.45, 8.0);
/// A body moves once the pointer has gone so many points with it. For as long as
/// it may become a double click, that takes as many as such a one may shake.
const PULLS: f64 = 3.0;
/// Two presses of Esc within so many seconds leave the belt.
const LEAVE: f64 = 4.0;
const LEAVES: &str = "Press Esc again, or click again, to go back to the ring. What you did here is \
                      not kept: Save it first, in the panel at the top left.";
/// The same where nothing would be lost.
const LEAVES_IT: &str = "Press Esc again to go back to the ring.";

/// Distance of a star from the one before it on the same way: 1.5 au.
const APART: f64 = 0.3;

/// About the bodies of a run in which all of them are there.
const WHAT_IS_REAL: [&str; 5] = [
    "The Sun, all eight planets and our Moon pull at each other and at whatever you throw. They \
     began where NASA's JPL has them on that day.",
    "Asteroids feel the Sun, the four giants and whatever is heavier than three Earths. They do \
     not feel Mercury, Venus, the Earth, Mars and the Moon.",
    "From afar a planet is a dot, larger than it really is. What hits what goes by true sizes.",
    "Worlds of rock and moons that hit each other break: up to 100,000 pieces, each with its own \
     weight, heat and pressure, worked out while you watch. After a day what still hangs \
     together goes on as worlds. Jupiter, Saturn, Uranus, Neptune, stars and whatever is heavier \
     than ten Earths do not break: they swallow what hits them, and the flash is only drawn.",
    "Left out: Einstein's part in gravity, which turns Mercury's orbit by a hundredth of a degree \
     in a century, tides, and that planets are not quite round. Saturn's moons and its ring go \
     along with it as a picture.",
];

/// The same line of [`WHAT_IS_REAL`] where they do not break.
const THEY_JOIN: &str = "What meets becomes one, with the mass and the motion of both. The blow \
                         itself is not worked out: the flash is only drawn, and no moon or world \
                         is torn apart.";
/// In the panel of a run from before worlds broke.
const OF_OLD: &str = "This run is from an older version. Worlds join in it when they hit. After \
                      Start again they break.";

const HONEST: &str = "A trial. The belt and the star are made up: real gaps and tilts, but some \
                      7 times too many of Jupiter's companions. No star will come this close.";

/// What number `id` of a run is called. Of what was thrown only its look says more.
pub fn name(id: u32) -> &'static str {
    let world = World::ALL.get(id as usize);
    world.map_or(STAR, |w| w.facts().name)
}

/// What `--belt`, `--belt-open` and `--belt-at` ask for.
#[derive(Clone, Debug)]
pub struct Plan {
    /// So many made-up asteroids. `None`: the real ones, if their file is there.
    pub asteroids: Option<usize>,
    /// What to take for [`real::installed`], for tests.
    pub known: Option<Result<Arc<Known>, String>>,
    /// The moment a new run begins at, as a Julian date. Now if there is none.
    pub date: Option<f64>,
    /// Days that clocks here are ahead of universal time, for tests.
    pub zone: Option<f64>,
    /// A saved run to replay.
    pub open: Option<PathBuf>,
    /// Worlds that hit each other break, instead of becoming one: not with
    /// `--no-break-worlds`.
    pub breaks: bool,
    /// It begins with a system of the player's own, and not with the planets.
    pub own: bool,
    /// (seconds since the belt is there, what)
    pub changes: Vec<(f64, Cue)>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            asteroids: None,
            known: None,
            date: None,
            zone: None,
            open: None,
            breaks: true,
            own: false,
            changes: vec![],
        }
    }
}

/// Something that is done by the clock, for tests and pictures.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    Throw,
    Again,
    Pause,
    Speed(f64),
    /// Go to a year of the run.
    Year(f64),
    Save(PathBuf),
    /// Fly to a body by its name; `back` and `home` as Esc and C do.
    Fly(String),
    Back,
    Home,
    /// Into Saturn's ring, as soon as the door is open.
    Enter,
    /// At the Sun: an eruption, down to the loops, and `extreme` or `plain`.
    Eruption,
    Loops,
    Sun(String),
    /// `moon`: ours hits the Earth. `dione`: it hits Rhea. For pictures of the whole game.
    Crash(String),
    /// From now on the camera turns so many degrees a second to the side and up, and goes so
    /// many steps of the wheel nearer. For films.
    Glide([f64; 3]),
}

impl Plan {
    pub const USAGE: &str = "--belt-at SECOND:throw, again, pause, back, home, enter, eruption, \
                             loops, sun=extreme|plain|quiet|usual|active, fly=NAME, crash=moon|dione, \
                             glide=SIDE,UP,NEARER a second, \
                             speed=YEARS, year=YEAR or save=FILE";

    pub fn set_at(&mut self, text: &str) -> Option<()> {
        let (at, what) = text.split_once(':')?;
        let number = |x: &str| x.parse::<f64>().ok().filter(|x| x.is_finite());
        let cue = match what.split_once('=') {
            None => match what {
                "throw" => Cue::Throw,
                "again" => Cue::Again,
                "pause" => Cue::Pause,
                "back" => Cue::Back,
                "home" => Cue::Home,
                "enter" => Cue::Enter,
                "eruption" => Cue::Eruption,
                "loops" => Cue::Loops,
                _ => return None,
            },
            Some(("speed", x)) => Cue::Speed(number(x)?),
            Some(("year", x)) => Cue::Year(number(x)?),
            Some(("save", x)) => Cue::Save(x.into()),
            Some(("fly", x)) => Cue::Fly(x.into()),
            Some(("sun", x @ ("extreme" | "plain" | "quiet" | "usual" | "active"))) => {
                Cue::Sun(x.into())
            }
            Some(("crash", x @ ("moon" | "dione"))) => Cue::Crash(x.into()),
            Some(("glide", x)) => {
                let all: Option<Vec<f64>> = x.split(',').map(number).collect();
                Cue::Glide(all?.try_into().ok()?)
            }
            Some(_) => return None,
        };
        self.changes.push((number(at)?, cue));
        Some(())
    }
}

/// A part of a belt: its asteroids, and those with a name.
type Part = Result<Made, String>;

enum Made {
    /// A block of asteroids on the card, their [`real::sizes`], and where those with a name
    /// are.
    Block(Block, [f32; 2], Vec<(u32, Vec3, Vec3)>),
    /// A run with all of them.
    Run(Box<Whole>),
}

/// What the asteroids are for.
#[derive(Clone, Copy)]
enum Fill {
    /// A new run, and how it ends if it comes from a file.
    Run(Option<Last>),
    /// The belt of the run on screen, which goes on.
    Belt,
}

struct Whole {
    run: CardRun,
    /// See [`real::sizes`].
    sizes: [f32; 2],
    /// Whether it could begin.
    begun: Result<(), String>,
}

/// Makes the belt beside the window, block by block.
struct Maker {
    parts: Receiver<(u64, Part)>,
    /// Those that came before their turn: the asteroids are always in the same
    /// order.
    early: BTreeMap<u64, Part>,
    next: u64,
    blocks: u64,
    stop: Arc<AtomicBool>,
}

impl Maker {
    fn new(ctx: &GpuContext, start: &Start) -> Self {
        let (to, parts) = sync_channel(2);
        let stop = Arc::new(AtomicBool::new(false));
        let next = Arc::new(AtomicU64::new(0));
        let blocks = blocks(start);
        for _ in 0..HANDS {
            let (to, start, client) = (to.clone(), start.clone(), ctx.client.clone());
            let (stop, next) = (stop.clone(), next.clone());
            let thread = std::thread::Builder::new().name(crate::fatal::ASTEROIDS.into());
            // Without any of them it is told that they could not be made.
            let _ = thread.spawn(move || {
                crate::turns::after_the_picture();
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= blocks || stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let all = block(&start, k);
                    let sizes = real::sizes(&all);
                    let made = Made::Block(Block::new(&client, &all), sizes, vec![]);
                    if to.send((k, Ok(made))).is_err() {
                        return;
                    }
                }
            });
        }
        Self {
            parts,
            early: BTreeMap::new(),
            next: 0,
            blocks,
            stop,
        }
    }

    /// All of them in one part, from the file of known ones. They are so many that the
    /// window would stop while it hands them to the card. So the thread makes the run.
    fn known(ctx: &GpuContext, known: &Arc<Known>, record: Record, fill: Fill) -> Self {
        let (to, parts) = sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let (ctx, known, stops) = (ctx.clone(), known.clone(), stop.clone());
        crate::beside::spawn(move || {
            crate::turns::after_the_picture();
            let stops = || stops.load(Ordering::Relaxed);
            let part = known.begin(record.start(), REAL_HANDS, &stops);
            if stops() {
                return;
            }
            let part = part.map(|(all, named)| {
                let sizes = real::sizes(&all);
                let block = Block::new(&ctx.client, &all);
                let Fill::Run(last) = fill else {
                    return Made::Block(block, sizes, named);
                };
                crate::kernels::beside(|| {
                    let mut run = empty(&ctx, record, last);
                    run.allow(keeps_on(&ctx, all.len() as u64));
                    run.belt_mut().put(block);
                    run.belt_mut().follow(&named);
                    let begun = run.begin();
                    Made::Run(Box::new(Whole { run, sizes, begun }))
                })
            });
            // Nobody waits for it once the planets are left.
            let _ = to.send((0, part));
        });
        Self {
            parts,
            early: BTreeMap::new(),
            next: 0,
            blocks: 1,
            stop,
        }
    }

    /// The next block, if it is there. An error is told once.
    fn take(&mut self) -> Option<Part> {
        let came = self.parts.try_recv();
        let over = matches!(came, Err(TryRecvError::Disconnected));
        self.early.extend(came);
        if let Some(part) = self.early.remove(&self.next) {
            self.next += 1;
            return Some(part);
        }
        // Nobody is at it any more, and it is not here.
        let lost = over && self.next < self.blocks;
        lost.then(|| Err("the asteroids could not be made".into()))
    }
}

impl Drop for Maker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A body in the player's hand.
struct Held {
    /// `None`: the star that waits.
    id: Option<u32>,
    /// What it is, also if it waits.
    body: Body,
    at: Vec3,
    /// Where it was taken.
    start: Vec3,
    /// The plane in which it is pulled, by two axes: the planets', or if that is
    /// seen from the side the one that faces the camera.
    plane: [DVec3; 2],
    /// From the pointer to the body, in the plane.
    offset: [f64; 2],
    from: (f64, f64),
    /// Where the pointer was last, and how far it has gone with it, in points.
    last: (f64, f64),
    path: f64,
    /// Whether the body comes to the pointer.
    comes: bool,
    /// It is held on the dot of the Sun or a world, which moves so: let go, it falls in.
    onto: Option<Vec3>,
    /// The number of that.
    into: Option<u32>,
    /// When it was taken.
    since: f64,
    moved: bool,
    /// Which moon of another planet it is, if that is no body of the run yet.
    moon: Option<usize>,
    /// Which of the things at the bottom it is, if it is not among the planets yet.
    tray: Option<usize>,
    /// It is over those things: let go, it is put away.
    home: bool,
    /// A click took it, and the next press lets it go.
    sticky: bool,
    flick: Flick,
    /// It stays where it is and is pushed along an arrow: where that ends, and how much
    /// speed a unit of its length is.
    arrow: Option<(Vec3, f64)>,
}

/// What the panels were asked for and could not do at once: each may put in
/// another belt, and the one on the screen is still to be painted in this frame.
/// The next one begins with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Open,
    Choose(Which),
    Again,
    Go(Goal),
    Stop,
    /// Go on from here without what came after.
    Forget,
    /// The run into the file that the panel names.
    Save,
    /// Take back the last thing that was done, or do it `again`.
    Undo {
        again: bool,
    },
}

/// On the way to another place in the run.
#[derive(Clone, Copy)]
pub struct Seek {
    pub goal: Goal,
    from: u64,
    started: Instant,
    /// How far beyond the goal's step the picture is to stand, if it is known.
    left: Option<f64>,
    /// What waited there to be thrown.
    waits: Option<Vec3>,
}

pub struct BeltMode {
    pub run: CardRun,
    maker: Option<Maker>,
    /// The run came whole, and has begun, or could not.
    begun: Option<Result<(), String>>,
    /// The kernels for its bodies, made beside the pictures. Whoever comes from the ring brings
    /// them along.
    pub crew: Option<Ahead>,
    /// This frame does without the card's thread, and shows the asteroids as the one
    /// before did: see [`crate::kernels::stands`].
    stands: bool,
    /// It has for a while, and the screen says so.
    waits_for_card: bool,
    wait: crate::kernels::Wait,
    last_image: Option<(Arc<SharedAllocation>, u64)>,
    flight: Flight,
    /// What can be flown to, where it is in this frame.
    things: Vec<Thing>,
    names: Names,
    plane: flying::Plane,
    /// The bodies, while somebody is in Saturn's ring and the belt waits.
    sky: Option<visit::Sky>,
    /// Its asteroids, if they are in ordinary memory or on the way.
    asleep: Option<Asleep>,
    /// The player's moons in Saturn's ring, as they were left there: see `visit`.
    moons: Vec<(u32, DVec3, f64)>,
    /// What hits have left on them.
    marks: Vec<Mark>,
    line: Line,
    /// What there is to say about the way into the ring, and whether the player wants in.
    pub door: crate::door::Sign,
    pub knocks: Option<crate::door::Knock>,
    /// How many runs have begun in this window. Another one is another journey.
    pub journeys: u32,
    /// Saturn's ring from a file, for the door to take, and days that the calendar was
    /// ahead of the end of the belt's run there.
    pub brought: Option<journey::Place>,
    ahead: f64,
    /// When Esc was last pressed with nowhere to go back to.
    escaped: Option<f64>,
    /// What was tried last, and what came of it.
    tried: Option<world_card::Tried>,
    /// When and where the left button last went down, and on what.
    clicked: Option<(f64, (f64, f64), Option<Who>)>,
    pub paused: bool,
    /// Years a second. It gets less by itself where the camera comes to a planet, and
    /// never more unless somebody wants it.
    pub speed: f64,
    /// The same as it was last set by the game, not by the player.
    own_speed: f64,
    /// It is faster because something was thrown.
    roused: bool,
    /// Where it was slowed, until somebody wants another pace.
    slowed: Option<Who>,
    /// Whether it gets as fast as [`worlds::WAKES`] again where all planets are to be seen.
    wakes: bool,
    /// Time that is still to be stepped.
    left: f64,
    /// The same at the end of the record, while the run is back in time.
    over: f64,
    /// The share of `speed` that was reached lately, if the card is too slow.
    reached: f64,
    pub seek: Option<Seek>,
    pub asked: Option<Ask>,
    /// Tick under a drag on the bar.
    pub scrub: Option<u64>,
    /// The run is a file that is being replayed and has not been at its end.
    opened: bool,
    /// Where this program runs.
    here: Receipt,
    /// A star that waits to be thrown, and its mass in Suns.
    waits: Option<Vec3>,
    star: f64,
    /// What it is: a star, or a world as large as that one is.
    kind: Look,
    /// What was done, to be taken back, and what was taken back.
    pub done: hand::Done,
    /// What will become of the body in the hand.
    coming: coming::Coming,
    /// What of that was in the last picture.
    told: Option<coming::Answer>,
    ride: ride::Ride,
    /// Two worlds that break.
    pub broken: broken::Broken,
    own: own::Own,
    news: news::News,
    /// The card at what was clicked.
    card: Option<world_card::Card>,
    /// The next drag from that body is a push and leaves it where it is.
    pushes: Option<u32>,
    /// What each moon of a giant was in the last picture.
    moons_are: [Option<Who>; 12],
    /// What the thing that waits is a copy of.
    copied: Option<Body>,
    /// How often the planets were thrown into disorder.
    tries: u64,
    /// Time waits until the camera is there.
    arrives: bool,
    /// "Help me hit it".
    helps: bool,
    /// Where the button went down on nothing that can be taken.
    down: Option<(f64, f64)>,
    /// The Sun and the stars, and the seconds their surfaces have lived.
    suns: Suns,
    lived: f64,
    at_sun: at_sun::AtSun,
    /// How fast time runs for the picture's asteroids, in units a second, and
    /// how much the camera is among them, 0 to 1.
    rush: (f64, f64),
    held: Option<Held>,
    /// The things at the bottom while they are there, their pictures, and the pointer as
    /// the hand has it, in points.
    lot: Option<lot::Lot>,
    faces: lot::Faces,
    pointer: Option<egui::Pos2>,
    seen: hand::Seen,
    /// Years a second in the last frame.
    ran: f64,
    near: hand::NearHand,
    exposure: f32,
    /// The file of known asteroids, and what this one's classes give of light.
    known: Option<Arc<Known>>,
    sizes: [f32; 2],
    said: Option<String>,
    /// The player wants to the black hole, or back to the ring.
    pub to_hole: bool,
    to_ring: bool,
    path: String,
    /// What came of the last saving or opening, and whether it worked.
    file_status: Option<(bool, String)>,
    show_hud: bool,
    /// The panel starts open.
    panel: bool,
    /// The moment new runs begin at, as a Julian date in universal time.
    day: f64,
    /// Days that clocks here are ahead of that.
    zone: f64,
    changes: Vec<(f64, Cue)>,
    glide: [f64; 3],
    /// Seconds and frames since all asteroids are there.
    clock: f64,
    frames: u64,
}

/// Where a star waits: at the edge of the picture, in the plane.
fn edge() -> Vec3 {
    Vec3::new(-8.5, -5.0, 0.0) * (1.0 / AU)
}

/// The throw of the design page: it passes the Sun at about 3 au.
fn for_me(id: u32, gm: f64) -> Moon {
    let speed = std::f64::consts::TAU * AU / 11.862;
    Moon {
        id,
        gm,
        r: Vec3::new(-16.0, -11.0, 5.0) * (1.0 / AU),
        v: Vec3::new(3.06, 0.9, -0.9) * (1.0 / speed),
    }
}

/// Bodies closer to `r` than two stars that are thrown one after the other.
fn near_to(r: Vec3) -> impl Fn(&Body) -> bool {
    move |m| (m.r - r).norm() < APART
}

/// The speed that a pointer moving at `v` gives, seen from `distance`.
fn thrown(v: DVec3, distance: f64) -> Vec3 {
    let v = v * (THROW * HOME.distance / distance);
    flying::v(v * (FASTEST / v.length().max(FASTEST)))
}

/// Where the way through pixel `mouse` meets the plane through `r` with the axes
/// `plane`, along those. `middle`: where what all goes round is.
fn on_plane(
    view: &View,
    plane: [DVec3; 2],
    r: DVec3,
    mouse: (f64, f64),
    middle: DVec3,
) -> Option<[f64; 2]> {
    let (up, ray) = (plane[0].cross(plane[1]), view.ray(mouse));
    let far = up.dot(r - view.eye) / up.dot(ray);
    let p = view.eye + ray * far;
    // Not behind the camera, and not so far that a pixel is a planet's orbit.
    (far > 0.0 && (p - middle).length() < 40.0).then(|| plane.map(|a| a.dot(p)))
}

/// `m` as it was a `time` ago if only the Sun pulls: the picture is that much
/// later than the step at which a body is put down.
fn earlier(m: Moon, time: f64) -> Moon {
    if time <= 0.0 {
        return m;
    }
    let root = (1.0 + m.gm).sqrt();
    let (r, v) = (m.r, m.v * (1.0 / root));
    let to = about([r.x, r.y, r.z], [v.x, v.y, v.z], -time * root);
    let of = |[x, y, z]: [f64; 3]| Vec3::new(x, y, z);
    to.map_or(m, |e| Moon {
        r: of(e.s),
        v: of(e.w) * root,
        ..m
    })
}

/// A sentence for the player.
fn say(why: &str) -> String {
    let mut c = why.trim_end_matches('.').chars();
    let first = c.next().map(|x| x.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), c.as_str())
}

/// What a file has besides the belt's run: Saturn's ring, and days that the calendar is
/// ahead of the end of that.
pub type Besides = (Option<journey::Place>, f64);

/// Read and try a file: a belt's run, or a journey. Nothing is given up for one that is
/// refused.
fn read(path: &Path) -> Result<(Record, Last, Besides), String> {
    let shown = path.display();
    let file = std::fs::metadata(path).map_err(|e| format!("cannot open {shown}: {e}"))?;
    let len = file.len();
    // Only a journey may be as large as that, and its first bytes say that it is one.
    let mut first = [0; 8];
    let mut open = std::fs::File::open(path).map_err(|e| format!("cannot open {shown}: {e}"))?;
    let is_journey = open.read_exact(&mut first).is_ok() && journey::is_journey(&first);
    let most = match is_journey {
        true => journey::MAX_ENCODED_BYTES,
        false => MAX_ENCODED_BYTES,
    };
    if len > most {
        return Err(format!(
            "{shown} is {len} bytes, larger than any valid run file ({most})"
        ));
    }
    let mut bytes = std::fs::read(path).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let mut besides = (None, 0.0);
    if is_journey {
        let whole = Journey::decode(&bytes).map_err(|e| format!("{shown}: {e}"))?;
        (bytes, besides) = (whole.belt, (whole.saturn, whole.ahead));
    }
    let (record, last) = Record::decode(&bytes).map_err(|e| format!("{shown}: {e}"))?;
    rehearse(&record, last, REHEARSAL).map_err(|e| format!("{shown}: {e}"))?;
    Ok((record, last, besides))
}

fn made_up(ctx: &GpuContext, asteroids: usize, day: f64) -> Record {
    let n = (asteroids as u64).clamp(1, MAX_ASTEROIDS);
    Record::new(whole_on(0, n, day), receipt(ctx)).expect("a valid start")
}

/// A run at the beginning of `record`, with no asteroids yet.
fn empty(ctx: &GpuContext, record: Record, last: Option<Last>) -> CardRun {
    let belt = CardBelt::new(ctx, record.start());
    CardRun::new(belt, record, last, receipt(ctx), 0)
}

impl BeltMode {
    pub fn new(ctx: &GpuContext, plan: &Plan) -> Self {
        Self::with(ctx, plan, Suns::new(&ctx.device, &ctx.queue))
    }

    /// The same with what draws the stars, which may be made on another thread.
    fn with(ctx: &GpuContext, plan: &Plan, suns: Suns) -> Self {
        let day = plan.date.unwrap_or_else(today);
        let (known, missing) = match plan.known.clone().unwrap_or_else(real::installed) {
            Ok(known) => (Some(known), None),
            Err(why) => (None, Some(why)),
        };
        let which = match (plan.asteroids, &known) {
            (Some(n), _) => Which::MadeUp(n),
            (None, Some(_)) => Which::Known,
            (None, None) => Which::MadeUp(COUNTS[2]),
        };
        let own = own::Own::new(which);
        let which = if plan.own { Which::Own } else { which };
        let mut new = Self {
            run: empty(ctx, made_up(ctx, COUNTS[0], day), None),
            maker: None,
            begun: None,
            crew: None,
            stands: false,
            waits_for_card: false,
            wait: Default::default(),
            last_image: None,
            flight: Flight::new(),
            things: vec![],
            names: Names::default(),
            plane: Default::default(),
            sky: None,
            asleep: None,
            moons: vec![],
            marks: vec![],
            line: None,
            door: Default::default(),
            knocks: None,
            journeys: 0,
            brought: None,
            ahead: 0.0,
            escaped: None,
            tried: None,
            clicked: None,
            paused: false,
            speed: MONTH,
            own_speed: MONTH,
            roused: false,
            slowed: None,
            // Built with this set, it is the other program to compare.
            wakes: option_env!("COSMOS_WAKES").is_some(),
            left: 0.0,
            over: 0.0,
            reached: 1.0,
            seek: None,
            asked: None,
            scrub: None,
            opened: false,
            here: receipt(ctx),
            waits: None,
            star: 0.5,
            kind: Look::STAR,
            done: Default::default(),
            coming: Default::default(),
            ride: Default::default(),
            broken: broken::Broken::new(plan.breaks),
            own,
            told: None,
            news: Default::default(),
            card: None,
            pushes: None,
            moons_are: [None; 12],
            copied: None,
            tries: 1,
            arrives: false,
            helps: true,
            down: None,
            suns,
            lived: 100.0,
            at_sun: Default::default(),
            rush: (0.0, 0.0),
            held: None,
            lot: None,
            faces: Default::default(),
            pointer: None,
            seen: Default::default(),
            ran: 0.0,
            near: Default::default(),
            exposure: 1.0,
            known,
            sizes: [0.0; 2],
            said: None,
            to_hole: false,
            to_ring: false,
            path: FILE.into(),
            file_status: None,
            show_hud: true,
            panel: false,
            day,
            zone: plan.zone.unwrap_or_else(flying::zone_here),
            changes: plan.changes.clone(),
            glide: [0.0; 3],
            clock: 0.0,
            frames: 0,
        };
        if let Some(path) = &plan.open {
            new.path = path.display().to_string();
            new.open(ctx);
        }
        if new.maker.is_none()
            && let Err(e) = new.begin(ctx, new.fresh(ctx, which), None)
        {
            // So many do not fit. A million do, or nothing does.
            let _ = new.begin(ctx, made_up(ctx, COUNTS[0], day), None);
            new.said = Some(say(&e));
        }
        // Their file and panel are what comes first there.
        new.panel = new.is_own();
        if let Some(why) = missing.filter(|_| plan.asteroids.is_none() && !new.is_own()) {
            new.said = Some(format!(
                "{}. The asteroids are made up.",
                say(&why).trim_end_matches('.')
            ));
        }
        new
    }

    /// The start of a new run.
    fn fresh(&self, ctx: &GpuContext, which: Which) -> Record {
        let mut new = self.start_of(ctx, which);
        new.set_breaks(self.broken.on);
        new
    }

    fn start_of(&self, ctx: &GpuContext, which: Which) -> Record {
        match (which, &self.known) {
            (Which::Known, Some(k)) => {
                Record::new(k.start(self.day), receipt(ctx)).expect("a valid start")
            }
            (Which::Known, None) => made_up(ctx, COUNTS[0], self.day),
            (Which::MadeUp(n), _) => made_up(ctx, n, self.day),
            (Which::Own, _) => Record::new(Start::empty(), receipt(ctx)).expect("a valid start"),
        }
    }

    /// What this run started with.
    fn which(&self) -> Which {
        match self.run.record().start().catalogue {
            _ if self.is_own() => Which::Own,
            Some(_) => Which::Known,
            None => Which::MadeUp(self.asteroids()),
        }
    }

    /// Saturn's ring is what this map says from now on, or today's again: in the
    /// picture and for the wheel, the mist, the names and the words. For the ring in
    /// which one can throw moons (docs/FLIGHT.md, step 4), which leaves such a map.
    #[allow(dead_code)]
    fn fill_ring(&mut self, ice: Option<Ice>) {
        self.flight.ring = ice.map_or_else(RingNow::default, RingNow::filled);
    }

    /// Give back all the memory of the card, for whatever comes next.
    fn leave(self, ctx: &GpuContext, renderer: &mut Renderer) {
        renderer.end_flight(&ctx.device, &ctx.queue);
        drop(self);
        // What the last frame still uses goes when the card is done with it. If that takes
        // long, the window does not stand still for it: the next pictures let go of the rest.
        let soon = || wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_millis(50)),
        };
        let _ = ctx.device.poll(soon());
        let _ = ctx.client.memory_cleanup();
        let _ = ctx.device.poll(soon());
    }

    fn asteroids(&self) -> usize {
        self.run.record().start().asteroids as usize
    }

    /// Everything that has mass, at the last step.
    fn bodies_now(&self) -> Vec<Body> {
        let h = self.run.belt().heavies();
        match h.all() {
            Some(all) => all.list.clone(),
            None => h.moons.list.iter().map(body).collect(),
        }
    }

    /// Whether all planets and the Moon are bodies of this run.
    pub fn is_whole(&self) -> bool {
        self.run.record().is_whole()
    }

    /// Make the belt of `record`, in place of the present one. Refused, with
    /// that untouched, if the card has no room.
    fn begin(
        &mut self,
        ctx: &GpuContext,
        record: Record,
        last: Option<Last>,
    ) -> Result<(), String> {
        if record.start().catalogue.is_some() {
            let known = self.known.as_ref();
            let missing = || {
                format!(
                    "the asteroids of this run are in {}, and that is missing",
                    known::FILE
                )
            };
            known.ok_or_else(missing)?.check(record.start())?;
        }
        let n = record.start().asteroids;
        let held = self.run.belt().belt().len() as u64 * (1 + self.run.held() as u64);
        check_room(ctx, n, held * TAKEN_EACH)?;
        self.opened = last.is_some();
        self.comes_from_elsewhere(record.is_own(), last.is_some());
        self.opens(&record);
        self.begins();
        self.run = empty(ctx, record, last);
        self.done = Default::default();
        self.over = 0.0;
        self.run.allow(keeps_on(ctx, n));
        self.make(ctx, Fill::Run(last));
        self.rest();
        self.paused = false;
        self.waits_for_first();
        self.waits = self.star_of_old();
        Ok(())
    }

    fn make(&mut self, ctx: &GpuContext, fill: Fill) {
        self.begun = None;
        let start = self.run.record().start();
        let known = self.known.as_ref().filter(|_| start.catalogue.is_some());
        self.maker = Some(match known {
            Some(known) => Maker::known(ctx, known, self.run.record().clone(), fill),
            None => Maker::new(ctx, start),
        });
    }

    /// Nothing is held, sought or left over.
    fn rest(&mut self) {
        self.let_go(false);
        self.broken.begin_anew();
        (self.left, self.reached) = (0.0, 1.0);
        (self.seek, self.scrub, self.said) = (None, None, None);
    }

    /// All asteroids are there, and only the card is not ready yet.
    fn is_made(&self) -> bool {
        self.maker.as_ref().is_some_and(|m| m.next >= m.blocks)
    }

    /// Take over what has been made. Time starts when all of it is there.
    fn load(&mut self, ctx: &GpuContext) {
        let Some(m) = &mut self.maker else { return };
        let mut failed = None;
        // Asteroids are drawn as soon as they are here. If the kernels for that are not,
        // the window would compile them itself and stop.
        // Where there are none, nothing is compiled for them.
        let own = self.run.record().is_own();
        let start = self.run.record().start();
        // Tests load without frames, and nobody else would answer.
        #[cfg(test)]
        crate::kernels::stands(true);
        if !own {
            self.crew.take_if(|a| !a.is_for(start));
            self.crew.get_or_insert_with(|| Ahead::new(start)).tend(ctx);
        }
        let has = |n| own || self.crew.as_ref().is_some_and(|a| a.has(n));
        let (drawn, played) = (has(TO_SEE), has(TO_PLAY));
        match drawn.then(|| m.take()).flatten() {
            Some(Ok(Made::Run(whole))) => {
                self.sizes = whole.sizes;
                self.run = whole.run;
                self.begun = Some(whole.begun);
            }
            Some(Ok(Made::Block(block, sizes, named))) => {
                self.sizes = sizes;
                let belt = self.run.belt_mut();
                belt.put(block);
                belt.follow(&named);
            }
            Some(Err(e)) => failed = Some(e),
            None => {}
        }
        // What a few more stars will need is still being compiled then, beside the window. An
        // error is dealt with at once: nobody would remember it in the next frame.
        if failed.is_none() && (m.next < m.blocks || !played) {
            return;
        }
        self.maker = None;
        let since = crate::PROCESS_START.get().map(Instant::elapsed);
        let since = since.unwrap_or_default().as_secs_f64();
        eprintln!("the planets are ready {since:.2} s after the start");
        let which = match failed {
            Some(_) => Which::MadeUp(COUNTS[0]),
            None => self.which(),
        };
        let begun = self.begun.take();
        let begin = || begun.unwrap_or_else(|| self.run.begin());
        if let Err(e) = failed.map_or_else(begin, Err) {
            self.file_status = Some((false, e.clone()));
            self.choose(ctx, which);
            self.said = Some(say(&e));
        }
        // It may have been saved before anything happened.
        self.compare_the_end();
        self.goes_to_the_end(ctx);
    }

    fn choose(&mut self, ctx: &GpuContext, which: Which) {
        if let Err(e) = self.begin(ctx, self.fresh(ctx, which), None) {
            self.said = Some(say(&e));
        }
    }

    /// Fill a new belt where no moment of the old one was kept.
    fn make_again(&mut self, ctx: &GpuContext) {
        let belt = CardBelt::new(ctx, self.run.record().start());
        self.run.make_again(belt);
        self.make(ctx, Fill::Belt);
    }

    fn again(&mut self, ctx: &GpuContext) {
        if self.maker.is_some() {
            return;
        }
        self.rest();
        self.begins();
        self.done = Default::default();
        self.waits = self.star_of_old();
        (self.opened, self.paused, self.roused) = (false, false, false);
        let kept = self.run.start_again();
        // Nothing has happened in it yet: from now on it is as any other.
        self.run.set_breaks(self.broken.on);
        if !kept {
            self.make_again(ctx);
        }
        self.waits_for_first();
    }

    /// The run, and how far the picture is past its last step. That may be 65 days long,
    /// and beside a planet they take a day to go by.
    fn whole_file(&mut self) -> Result<Vec<u8>, String> {
        let (belt, ahead) = self.for_a_journey()?;
        if ahead <= 0.0 {
            return Ok(belt);
        }
        let saturn = None;
        let journey = Journey {
            belt,
            ahead,
            saturn,
        };
        journey.check().map_err(|e| e.to_string())?;
        Ok(journey.encode())
    }

    fn save(&mut self, path: &Path) {
        let path = unused_path(path);
        let record = self.run.record();
        let done = record.events().iter().filter(|e| e.deed.is_change());
        let done = match record.is_own() {
            true => own::by_hand(record.events()),
            false => done.count(),
        };
        let (year, events) = (years(record.end()), record.events().to_vec());
        let saved = self.whole_file().and_then(|b| write_file(&path, &b));
        let shown = path.display().to_string();
        self.file_status = Some(match saved {
            Ok(()) => {
                let changes = if done == 1 { "change" } else { "changes" };
                let mut text = format!("saved {done} {changes} to year {year:.1} in {shown}");
                if self.hit_is_open() {
                    text = format!("{text}. {}", broken::NOT_OVER);
                }
                self.path = shown;
                self.is_kept(events);
                (true, text)
            }
            Err(e) => (false, e),
        });
    }

    fn open(&mut self, ctx: &GpuContext) {
        let path = PathBuf::from(self.path.trim());
        let opened = read(&path).and_then(|(record, last, (saturn, ahead))| {
            let year = years(record.end());
            self.begin(ctx, record, Some(last))?;
            (self.brought, self.ahead) = (saturn, ahead);
            Ok(format!("opened {}, to year {year:.1}", path.display()))
        });
        self.file_status = Some(match opened {
            Ok(text) => (true, text),
            Err(e) => (false, e),
        });
    }

    /// Whether a click at `mouse` now is the second of two on the same place in the sky.
    fn is_twice(&self, mouse: (f64, f64), scale: f64) -> bool {
        self.clicked.is_some_and(|(t, at, _)| {
            let away = (at.0 - mouse.0).hypot(at.1 - mouse.1);
            flick_time() - t < TWICE.0 && away < TWICE.1 * scale
        })
    }

    /// The left button went down: if that is a double click on a body or its name,
    /// fly there. The first of the two says which is meant: by the second another may have
    /// come to that place.
    fn fly_there(&mut self, mouse: (f64, f64), size: (u32, u32), scale: f64) -> bool {
        let twice = self.is_twice(mouse, scale);
        let first = self.clicked.and_then(|c| c.2).filter(|_| twice);
        let there = |who: &Who| flight::find(&self.things, *who).is_some();
        let to = first.filter(there);
        let to = to.or_else(|| self.meant(mouse, size, scale));
        self.clicked = Some((flick_time(), mouse, to));
        let to = to.filter(|_| twice);
        if let Some(who) = to {
            (self.held, self.clicked) = (None, None);
            self.flight.fly(who, &self.things);
        }
        to.is_some()
    }

    /// Esc: back from a planet, and from the whole belt out of this window. That
    /// drops the run, so it takes a second press.
    fn leaves(&mut self) -> bool {
        if self.flight.flies() || self.flight.back(&self.things) {
            return false;
        }
        if self.is_at_sun() {
            self.leave_sun();
            return false;
        }
        self.leaves_for_good()
    }

    /// Out of the belt at the second time.
    fn leaves_for_good(&mut self) -> bool {
        let now = flick_time();
        let again = self.escaped.is_some_and(|t| now - t < LEAVE);
        self.escaped = Some(now);
        let text = if self.is_all_kept() {
            LEAVES_IT
        } else {
            LEAVES
        };
        self.said = Some(text.into());
        again
    }

    /// Whether nothing is lost with the run: nobody has done anything, or it is in a file.
    fn is_all_kept(&self) -> bool {
        let been = matches!(&self.door, crate::door::Sign::Open { left: Some(_) });
        !self.is_unsaved() && !been
    }

    pub fn toggle_pause(&mut self) {
        self.paused ^= true;
    }

    /// Go to another place in the run, and wait there.
    fn go(&mut self, ctx: &GpuContext, goal: Goal) {
        if self.maker.is_some() || self.run.halted().is_some() {
            return;
        }
        if !self.run.is_behind() {
            self.over = self.left;
        }
        self.rest();
        self.paused = true;
        if !self.run.back_to(goal) {
            self.make_again(ctx);
        }
        self.seek = Some(Seek {
            goal,
            from: self.run.place().tick,
            started: Instant::now(),
            left: None,
            waits: None,
        });
    }

    /// A star that waits at the edge, in runs of old, which have nothing at the bottom to
    /// drag in.
    fn star_of_old(&self) -> Option<Vec3> {
        (!self.is_whole()).then(edge)
    }

    /// Arrived, or stopped on the way.
    fn land(&mut self) {
        self.news.forget();
        let seek = self.seek.take();
        if let Some(seek) = &seek {
            self.go_the_rest(seek);
        }
        let flies = self.star_now().is_some();
        let waits = self
            .star_of_old()
            .filter(|_| self.run.is_behind() || !flies);
        self.waits = seek.and_then(|s| s.waits).or(waits);
        self.compare_the_end();
    }

    fn forget(&mut self) {
        self.run.forget_later();
        self.done = Default::default();
        self.over = 0.0;
        (self.opened, self.paused) = (false, false);
    }

    fn room(&self) -> bool {
        let most = if self.is_whole() {
            MOST_BODIES
        } else {
            MAX_MOONS
        };
        self.bodies_now().len() < most
    }

    /// The same for something of that look: a star that will be the middle of an own system
    /// takes nobody's place.
    fn room_for(&self, look: Look) -> bool {
        self.room() || self.is_new_middle(look)
    }

    /// The last star that was put in and is still there.
    fn star_now(&self) -> Option<Body> {
        let all = self.bodies_now().into_iter();
        let woken = self.woken();
        all.filter(|m| m.id >= FIRST_NEW && !woken.contains(&m.id))
            .max_by_key(|m| m.id)
    }

    /// Do something new. If it is refused nothing has changed, and the player
    /// reads why. Says whether it was done.
    fn act(&mut self, deed: Deed) -> bool {
        self.act_all(vec![deed], None)
    }

    /// The same for several at once, which are taken back at once too. `words`: what
    /// they are called then.
    fn act_all(&mut self, deeds: Vec<Deed>, words: Option<&str>) -> bool {
        let Some(first) = moons::main_of(&deeds).map(|k| deeds[k]) else {
            return false;
        };
        let mut why = None;
        // In the middle of a step, where the picture is, if the run can do that.
        let (now, tau) = (self.run.place().tick, self.tau());
        let on = if self.is_whole() {
            whole::ticks(tau)
        } else {
            0
        };
        let undo = self.is_whole().then(|| self.now_as_mark(&first, words));
        let mut done = vec![];
        for (k, &deed) in deeds.iter().enumerate() {
            match self.run.act_at(now + on, deed) {
                Ok(met) => done.extend(met),
                Err(e) => {
                    why = Some(say(&e));
                    if k == 0 {
                        self.said = why;
                        return false;
                    }
                    break;
                }
            }
        }
        self.left = (self.left - whole::time(on)).max(0.0);
        self.done.did(undo);
        (self.opened, self.said, self.over) = (false, why, 0.0);
        done.iter().for_each(|d| self.tell(d));
        // What the player does with it is no news.
        self.news.begin();
        match first {
            Deed::Add(_) => (self.waits, self.paused) = (None, false),
            Deed::Move { .. } => self.paused = false,
            _ => {}
        }
        // Beside a planet the slider of its card is no reason for a whirl.
        let far = self.flight.leads_back(&self.things).is_none();
        if match first {
            Deed::Add(_) | Deed::Move { .. } => true,
            Deed::Mass { .. } => far,
            _ => false,
        } {
            self.rouse();
        }
        true
    }

    /// `m` as a body of this run, with the look `look`.
    fn as_body(&self, m: &Moon, look: Look) -> Body {
        let copied = self.copied.filter(|c| (c.look, c.gm) == (look, m.gm));
        match self.is_whole() {
            true if copied.is_some() => Body {
                look,
                radius: copied.map_or(0.0, |c| c.radius),
                ..body(m)
            },
            true => Body {
                look,
                radius: radius_of(look, m.gm),
                ..body(m)
            },
            false => body(m),
        }
    }

    fn put_star(&mut self, star: Moon, look: Look) {
        self.put_body(self.as_body(&star, look));
    }

    fn put_body(&mut self, b: Body) {
        if self.asleep.is_some() {
            self.said = Some(visit::ASLEEP.into());
        } else if self.room_for(b.look) && self.is_calm() && self.act_all(self.puts(&b), None) {
            // Also if it is in the middle now, and nothing new.
            self.waits = None;
        }
    }

    /// The throw of the design page. A star that was thrown the same way within
    /// the same step is still where this one starts, so this one follows it.
    fn throw_for_me(&mut self) {
        let mut star = for_me(self.run.next_id(), self.star);
        while self.bodies_now().iter().any(near_to(star.r)) {
            star.r -= star.v * (APART / star.v.norm());
        }
        self.put_star(star, Look::STAR);
    }

    /// How far into the next step the picture is.
    fn tau(&self) -> f64 {
        self.left.min(self.run.belt().heavies().dt())
    }

    /// The bodies as they are drawn, with one that is held where it is held.
    fn system(&self) -> System {
        let mut all = match &self.sky {
            Some(sky) => return sky.shown(),
            None => hand::all_of(self.run.belt().heavies(), self.tau()),
        };
        if let Some(Held {
            id: Some(id), at, ..
        }) = &self.held
        {
            all.list
                .iter_mut()
                .filter(|m| m.id == *id)
                .for_each(|m| m.r = *at);
        }
        all
    }

    fn bodies(&self) -> Vec<Body> {
        self.system().list
    }

    /// How the counters are turned into a picture. The camera is at zero.
    fn frame(&self, view: &View) -> FrameUniform {
        let (each, _) = self.shine(view);
        FrameUniform {
            view_proj: view.card(view.eye),
            right: view.right.as_vec3(),
            up: view.up.as_vec3(),
            viewport: view.size.map(|x| x as f32),
            sprite_px: 1.0,
            tau: 0.0,
            intensity: 1.0,
            color_mode: 0.0,
            color_gain: 1.0,
            exposure: self.exposure,
            line: [0.0; 4],
            light: each as f32,
        }
    }

    /// Something that happened on the way, now or again.
    fn tell(&mut self, deed: &Deed) {
        match *deed {
            Deed::Add(_) => self.waits = None,
            Deed::Ended { id, how } => {
                self.ended(id, how);
            }
            _ => {}
        }
    }

    fn draw(&mut self) {
        let tau = self.tau();
        self.run.belt_mut().draw(tau);
    }

    /// The run cannot go on. It is drawn as it is.
    fn stop(&mut self, why: String) {
        self.said = Some(why);
        (self.paused, self.left, self.seek) = (true, 0.0, None);
        self.draw();
    }

    /// How many steps this card takes in `ms`.
    fn steps(&self, ms: f64) -> usize {
        let work = self.run.belt().belt().work_in(ms).unwrap_or(GUESS * ms);
        if self.is_own() {
            // The bodies alone: they stop by themselves when a frame has had enough of them.
            return OWN_STEPS;
        }
        (work / self.asteroids() as f64).max(1.0) as usize
    }

    fn seek_on(&mut self, goal: Goal) {
        match self.run.seek(goal, self.steps(SEEK)) {
            Ok(went) if went.reached => self.land(),
            Ok(_) => {}
            Err(e) => self.stop(say(&e)),
        }
    }

    /// If this is the end of a file, for the first time and however it was
    /// reached: stop, and say whether it is the end that was saved.
    fn compare_the_end(&mut self) {
        if !self.run.is_behind() {
            self.left = std::mem::take(&mut self.over);
        }
        if !self.opened || self.run.is_behind() {
            return;
        }
        (self.opened, self.paused, self.left) = (false, true, 0.0);
        // Whoever saved was in the ring, and the belt had some steps still to take.
        let ahead = std::mem::take(&mut self.ahead);
        if ahead > 0.0 {
            self.go_ahead_by(ahead);
        }
        let mut said = "The saved run ends here. Press Space to go on.".to_string();
        if self.run.ended_the_same() == Some(false) {
            let made = self.run.record().receipt();
            let why = may_differ(made, &self.here).unwrap_or_default();
            said = format!("The run did not end as it did when it was saved. {ROUNDS} {why}");
        }
        self.said = Some(said);
    }

    /// Step to the present moment, move the camera and draw into the counters.
    fn advance(&mut self, real_dt: f64, size: (u32, u32)) {
        if self.at_sun.covers {
            // Nothing of the belt is in the picture. It waits, but not for a star that is
            // on its way, or for a world that falls into the Sun.
            if (self.star_now().is_some() || self.at_sun.falls.is_some()) && !self.at_sun.paused {
                self.run.belt_mut().look(None);
                self.step(real_dt);
            }
            return self.move_camera(real_dt);
        }
        // At the Sun the view does not wait for where the bodies will be, and the
        // pass of the last step can draw.
        let early = self.flight.at() == Who::Sun && !self.flight.flies();
        if early {
            self.move_camera(real_dt);
            self.aim(size);
        } else {
            self.run.belt_mut().look(None);
        }
        self.step(real_dt);
        self.watch();
        self.tell_what_came();
        if early {
            self.things = self.everything();
        } else {
            self.move_camera(real_dt);
            self.aim(size);
            self.draw();
        }
    }

    /// Step to the present moment.
    fn step(&mut self, real_dt: f64) {
        if self.maker.is_some() {
            return self.draw();
        }
        if let Some(seek) = self.seek {
            self.broken.drop_it();
            return self.seek_on(seek.goal);
        }
        if self.asleep.is_some() {
            self.pass(real_dt);
            return self.draw();
        }
        if self.catch_up() {
            return self.draw();
        }
        self.arrives &= self.flight.flies();
        let waits = self.held.is_some() || self.paused || self.arrives;
        if waits || self.run.halted().is_some() {
            return self.draw();
        }
        self.bodies_again();
        let pace = self.pace();
        // So many days as go by in the next two seconds.
        let days = (2.0 * 365.25 * pace).max(3.0);
        self.run.belt().heavies().look_ahead(days);
        if !self.breaks(real_dt * pace / YEAR) {
            self.left += real_dt * pace / YEAR;
        } else if !self.time_of_pieces() {
            return self.draw();
        }
        let (before, behind) = (self.left, self.run.is_behind());
        let went = self.run.go(Goal::ON, Some(before), self.steps(STEPS));
        let went = match went {
            Ok(went) => went,
            Err(e) => return self.stop(say(&e)),
        };
        self.left = went.left;
        went.deeds.iter().for_each(|d| self.tell(d));
        if behind && went.reached {
            // What is left goes into the next frame, unless a file ends here.
            return self.compare_the_end();
        }
        if went.stuck {
            return self.stop(format!("{TOO_CLOSE}. Go back a little, or start again."));
        }
        if went.reached {
            return self.stop("This is as long as a run can be.".into());
        }
        // Bodies that circle each other closely are followed no faster than the processor can.
        let by = Instant::now() + WAYS;
        let (known, _) = self.run.belt().heavies().reach(self.tau(), by);
        let shown = self.tau().min(known);
        // More than one step behind: the rest is given up.
        let late = self.left - shown;
        self.left = shown;
        self.hear();
        let share = 1.0 - late / before.max(1e-12);
        self.reached += 0.05 * (share - self.reached);
    }

    fn ui(&mut self, ui: &egui::Context, fps: f64, view: &View) {
        let lot = self.lot.take();
        if self.is_at_sun() {
            self.ui_at_sun(ui, fps, view);
            return self.show_worlds(ui, view);
        }
        // Names and words keep clear of where they were in the last picture.
        self.lot = lot;
        self.show_circles(ui, view);
        self.show_names(ui, view);
        self.look_ahead();
        self.show_coming(ui, view);
        self.show_flashes(ui, view);
        self.show_card(ui, view);
        self.show_worlds(ui, view);
        let ready = self.maker.is_none();
        let line = (self.show_hud && ready).then(|| self.bar(ui));
        let bottom = ui.content_rect().bottom();
        let foot = crate::frame::Places::on(ui.content_rect()).foot;
        let mut up = line.map_or(14.0, |_| bottom - foot.top() + 8.0);
        self.lot = None;
        if let Some(r) = line.filter(|_| self.is_whole()) {
            self.show_lot(ui, r.top());
        }
        if line.is_some() {
            up += self.way_on(ui);
        }
        self.show_words(ui, view, up);
        // Beside a world the way back to the others comes first.
        let up = self.back_words();
        let back = (Side::Ring.back(), "Your ring is as you left it.", true);
        let mut ways = vec![back, (TO_HOLE, hole_way::HINT, false)];
        ways.push(self.own_way());
        if let Some(text) = &up {
            ways.insert(0, (text.as_str(), "Esc", true));
        }
        let clicked = hole_way::pills(ui, "ways", &ways, 1.0, None);
        let clicked = match (clicked, &up) {
            (Some(0), Some(_)) => {
                self.flight.back(&self.things);
                None
            }
            (Some(k), Some(_)) => Some(k - 1),
            (k, _) => k,
        };
        match clicked {
            Some(0) => {
                self.to_ring |= self.leaves_for_good() || self.is_all_kept();
            }
            Some(2) if ready => self.goes_own_way(),
            Some(2) => {}
            Some(_) => self.to_hole |= ready,
            None => {}
        }
        if let Some(text) = self.progress() {
            loading_box(ui, &text);
        }
        self.names.tries = None;
        if self.show_hud {
            let name = match self.is_own() {
                true => "YOUR OWN SYSTEM",
                false => "ASTEROID BELT",
            };
            let panel = egui::Window::new(RichText::new(name).color(ACCENT))
                .anchor(egui::Align2::LEFT_TOP, [14.0, 14.0])
                .default_open(self.panel || self.is_own())
                .resizable(false)
                .show(ui, |ui| match self.is_own() {
                    true => self.own_controls(ui, fps),
                    false => self.controls(ui, fps),
                });
            let under = panel.map_or(0.0, |p| p.response.rect.bottom());
            // Open, that one takes all the room there is.
            if self.is_whole() && !self.is_own() && under < ui.content_rect().top() + 80.0 {
                self.show_tries(ui, under + 8.0);
            }
        }
    }

    /// Things to try with one click, below the panel while that is closed.
    fn show_tries(&mut self, ctx: &egui::Context, top: f32) {
        let ready = self.is_calm() && self.asleep.is_none();
        // It would hide what falls and half of the hit. So there is another one for that time,
        // closed until somebody opens it.
        let breaks = self.broken.shows();
        let shown = egui::Window::new("Try this")
            .id(egui::Id::unique(("try this", breaks)))
            .fixed_pos([14.0, top])
            .default_open(!breaks)
            .resizable(false)
            .show(ctx, |ui| {
                let mut row = |ui: &mut egui::Ui, (which, text, hint)| {
                    let button = ui.add_enabled(ready, egui::Button::new(text));
                    if button.on_hover_text(hint).clicked() {
                        self.try_it(which);
                    }
                    if let Some(t) = self.tried.as_ref().filter(|t| t.which == which) {
                        let wait = "In ten years it says here what became of the planets.";
                        let says = t.says.as_deref().unwrap_or(wait);
                        let says = RichText::new(says).color(DIM).small();
                        ui.scope(|ui| {
                            ui.set_max_width(190.0);
                            ui.add(egui::Label::new(says).wrap());
                        });
                    }
                };
                let (first, more) = world_card::Try::ALL.split_at(world_card::Try::FIRST);
                first.iter().for_each(|t| row(ui, *t));
                egui::CollapsingHeader::new("More").show(ui, |ui| {
                    more.iter().for_each(|t| row(ui, *t));
                });
                ui.separator();
                let hint = self.own_way().1;
                let button = ui.add_enabled(ready, egui::Button::new("Build your own system"));
                if button.on_hover_text(hint).clicked() {
                    self.goes_own_way();
                }
            });
        self.names.tries = shown.map(|w| w.response.rect);
    }

    /// What the way to the black hole has to say, or `None`: `was` is over.
    pub fn say_of_hole(&mut self, was: &str, what: Option<&str>) {
        self.said.take_if(|said| said == was);
        self.said = what.map(String::from).or(self.said.take());
    }

    /// Nothing is in the hand any more, and what was is where it was.
    pub fn let_go_of_all(&mut self) {
        self.let_go(false);
    }

    fn do_what_was_asked(&mut self, ctx: &GpuContext) {
        // A run that sleeps knows how it ends, and can be saved.
        let save = self.asked == Some(Ask::Save);
        if self.asleep.is_some() && self.asked.is_some() && !save {
            self.said = Some(visit::ASLEEP.into());
            self.asked = None;
        }
        // On its way back it gets there first.
        match self.asked.take_if(|_| self.sky.is_none() || save) {
            None => {}
            Some(ask @ (Ask::Open | Ask::Again)) if !self.is_sure(ask) => {}
            Some(Ask::Open) => self.open(ctx),
            Some(Ask::Choose(which)) => self.choose(ctx, which),
            Some(Ask::Again) => self.again(ctx),
            Some(Ask::Go(goal)) => self.go(ctx, goal),
            Some(Ask::Stop) => self.land(),
            Some(Ask::Forget) => self.forget(),
            Some(Ask::Undo { again }) => self.undo(ctx, again),
            Some(Ask::Save) => self.save(&PathBuf::from(self.path.trim())),
        }
    }

    /// How far it is to where the run is going, if that takes a while.
    fn progress(&self) -> Option<String> {
        let seek = self.seek.as_ref()?;
        if self.maker.is_some() || seek.started.elapsed() < Duration::from_millis(500) {
            return None;
        }
        let end = self.run.record().end();
        let (to, now) = (seek.goal.tick.min(end), self.run.place().tick);
        let all = to.saturating_sub(seek.from).max(1);
        let done = now.saturating_sub(seek.from) as f64 / all as f64;
        let share = 100.0 * done.min(1.0);
        let year = years(to);
        Some(format!(
            "Going to year {year:.1}: {share:.0}%. Esc stops here."
        ))
    }

    fn controls(&mut self, ui: &mut egui::Ui, fps: f64) {
        ui.set_max_width(270.0);
        let which = self.which();
        let n = match (which, &self.known) {
            (Which::Known, Some(k)) => format!("{} real asteroids", grouped(k.count() as u64)),
            _ => format!("{} made-up asteroids", count_text(self.asteroids())),
        };
        ui.label(format!("{fps:.0} fps  ·  {n}"));
        ui.separator();
        self.star_controls(ui);
        ui.separator();
        self.pace_controls(ui);
        ui.separator();
        self.file_controls(ui, "Run file (record and replay)", "Open and replay");
        ui.separator();
        ui.label(RichText::new("Brightness").color(DIM));
        ui.add(egui::Slider::new(&mut self.exposure, 0.1..=10.0).logarithmic(true));
        ui.label(RichText::new("Asteroids").color(DIM));
        let mut choice = |ui: &mut egui::Ui, one: Which, text: String| {
            if ui.selectable_label(which == one, text).clicked() && which != one {
                self.asked = Some(Ask::Choose(one));
            }
        };
        let text = "Every asteroid whose orbit is well known";
        ui.add_enabled_ui(self.known.is_some(), |ui| {
            choice(ui, Which::Known, text.into())
        });
        ui.horizontal(|ui| {
            ui.label("Made up:");
            for n in COUNTS {
                choice(ui, Which::MadeUp(n), format!("{} M", n / 1_000_000));
            }
        });
        if self.is_whole() {
            ui.collapsing("What is real here?", |ui| {
                for (k, text) in WHAT_IS_REAL.into_iter().enumerate() {
                    let joins = k == 3 && !self.worlds_break();
                    let text = if joins { THEY_JOIN } else { text };
                    ui.label(RichText::new(text).small());
                }
            });
        }
        if let Some(credit) = self.credit() {
            ui.label(RichText::new(credit).color(DIM).small());
        }
        let text = "Blue: no longer bound to the Sun. Wheel: nearer. Drag: around. Right \
                    drag: look around. Every planet and the Moon can be taken and thrown too, \
                    wherever you are. Ctrl + Z takes that back. Time slows by itself at a planet, and only gets faster by itself beside a world that will hit something. Space: pause, R: again, C: the \
                    whole belt, H: hide this, Esc: back.";
        ui.label(RichText::new(text).color(DIM).small());
    }

    /// How fast time runs, and how to begin anew.
    fn pace_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Years a second").color(DIM));
        let mut speed = self.speed;
        let slider = egui::Slider::new(&mut speed, PACES[0]..=FASTEST_PACE).logarithmic(true);
        if ui.add(slider).changed() {
            self.ask_pace(speed);
        }
        if self.run.is_behind() && self.seek.is_none() {
            let hint = "Drops what came after, and plays on from here.";
            let button = ui.button("Go on without what came after");
            if button.on_hover_text(hint).clicked() {
                self.asked = Some(Ask::Forget);
            }
        }
        if self.reached < 0.95 {
            let text = format!(
                "Too much for this computer: time runs at {:.1} years a second.",
                self.speed * self.reached
            );
            ui.label(RichText::new(text).color(WARN).small());
        }
        let ready = self.maker.is_none();
        let button = egui::Button::new("Start again");
        if ui.add_enabled(ready, button).clicked() {
            self.asked = Some(Ask::Again);
        }
    }

    /// Where the run is kept. `head`: what is said over it, `open`: on the button.
    fn file_controls(&mut self, ui: &mut egui::Ui, head: &str, open: &str) {
        let ready = self.maker.is_none();
        ui.label(RichText::new(head).color(DIM));
        ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(250.0));
        ui.horizontal(|ui| {
            if ui.add_enabled(ready, egui::Button::new("Save")).clicked() {
                self.asked = Some(Ask::Save);
            }
            let mut button = ui.button(open);
            if !self.is_own() {
                button = button.on_hover_text(ROUNDS);
            }
            if button.clicked() {
                self.asked = Some(Ask::Open);
            }
        });
        if let Some((ok, text)) = &self.file_status {
            let color = if *ok { ACCENT } else { BAD };
            ui.label(RichText::new(text.as_str()).color(color).small());
        }
        if self.broken.on && self.is_whole() && !self.run.record().breaks() {
            ui.label(RichText::new(OF_OLD).color(WARN).small());
        }
    }

    fn throw_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let hint = "Takes the last throw back.";
            let again = ui.add_enabled(self.done.throws(), egui::Button::new("Throw again"));
            if again.on_hover_text(hint).clicked() {
                self.asked = Some(Ask::Undo { again: false });
            }
            let hint = "Changes a throw that points at something so that it hits. Sometimes a lot, if that moves.";
            ui.checkbox(&mut self.helps, "Help me hit it")
                .on_hover_text(hint);
        });
        self.last_hit_controls(ui);
    }

    fn star_controls(&mut self, ui: &mut egui::Ui) {
        if self.waits.is_some() {
            let what = moons::name_of(self.kind).unwrap_or("star");
            let text = format!("Take the {what} that waits, and let go of it on the move.");
            ui.label(text);
        }
        let ready = self.is_calm();
        if self.is_whole() {
            self.throw_controls(ui);
        }
        let flies = self.star_now().filter(|_| ready);
        ui.horizontal(|ui| {
            let can = ready && self.room();
            let button = egui::Button::new("Throw it for me");
            if ui.add_enabled(can, button).clicked() {
                self.throw_for_me();
            }
            let button = egui::Button::new("Another star");
            if !self.is_whole()
                && ui
                    .add_enabled(can && self.waits.is_none(), button)
                    .clicked()
            {
                self.waits = Some(edge());
            }
            let button = ui.add_enabled(flies.is_some(), egui::Button::new("Remove"));
            let button = button.on_hover_text("The last one that was thrown.");
            if let Some(m) = flies.filter(|_| button.clicked()) {
                self.act(Deed::Remove { id: m.id });
            }
        });
        ui.label(RichText::new("Mass of the star, in Suns").color(DIM));
        // Of the one that waits, or if none does, of the one that flies.
        let flies = flies.filter(|b| self.waits.is_none() && !is_world(b.look));
        let id = egui::Id::unique("belt star mass");
        let held = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if let Some(m) = flies.filter(|_| !held) {
            self.star = m.gm;
        }
        // Stars that merged can be heavier than the slider goes. By default it
        // would show such a one as 2 Suns.
        let slider = egui::Slider::new(&mut self.star, 0.05..=2.0)
            .logarithmic(true)
            .clamping(egui::SliderClamping::Edits);
        let slider = ui.add(slider);
        let held = slider.dragged();
        ui.data_mut(|d| d.insert_temp(id, held));
        let typed = slider.changed() && !held && (slider.has_focus() || slider.lost_focus());
        let done = slider.drag_stopped() || typed;
        if let Some(m) = flies.filter(|m| done && m.gm != self.star) {
            let (before, after) = (m.gm, self.star);
            let radius = match self.is_whole() {
                true => radius_of(m.look, after),
                false => 0.0,
            };
            self.act(Deed::Mass {
                id: m.id,
                before,
                after,
                radius,
            });
        }
    }

    /// The first half of a frame of `real_dt` seconds: what was made and what is
    /// due, a step in time, and the light of the asteroids for a picture of
    /// `size`.
    fn step_frame(&mut self, ctx: &GpuContext, real_dt: f64, size: (u32, u32)) {
        self.stands = crate::kernels::stands(self.last_image.is_some());
        frame_log::note_if(self.stands, What::Stands);
        let stands = self.stands && !self.paused;
        self.waits_for_card = self.wait.says(stands, Instant::now());
        if self.stands {
            self.lived += real_dt.min(0.1);
            self.live_at_sun(real_dt.min(0.1), size);
            self.move_camera(real_dt.min(0.1));
            return;
        }
        self.do_what_was_asked(ctx);
        self.load(ctx);
        if self.maker.is_none() {
            if let Some(crew) = &mut self.crew {
                crew.tend(ctx);
                let out = self.broken.card.as_ref().map(|c| c.1);
                if let Some(out) = out.filter(|_| self.broken.on) {
                    crew.tend_hits(ctx, out);
                }
            }
            self.frames += 1;
            self.clock += real_dt.min(0.1);
        }
        self.let_words_pass();
        if self.escaped.is_some_and(|t| flick_time() - t > LEAVE) {
            self.escaped = None;
            self.said
                .take_if(|said| [LEAVES, LEAVES_IT].contains(&said.as_str()));
        }
        while self.maker.is_none()
            && let Some(k) = self.changes.iter().position(|c| {
                let shut = !matches!(self.door, crate::door::Sign::Open { .. });
                c.0 <= self.clock && !(c.1 == Cue::Enter && shut)
            })
        {
            match self.changes.remove(k).1 {
                Cue::Throw => self.throw_for_me(),
                Cue::Again => self.again(ctx),
                Cue::Pause => self.paused = true,
                Cue::Speed(x) => self.speed = x,
                Cue::Year(x) => self.go(ctx, Goal::before((x / years(1)) as u64)),
                Cue::Save(path) => {
                    self.path = path.display().to_string();
                    self.asked = Some(Ask::Save);
                }
                Cue::Fly(name) => {
                    let same = |t: &&Thing| t.name.eq_ignore_ascii_case(&name);
                    if let Some(who) = self.things.iter().find(same).map(|t| t.who) {
                        self.flight.fly(who, &self.things);
                    }
                }
                Cue::Back => _ = self.flight.back(&self.things),
                Cue::Home => self.flight.home(&self.things),
                Cue::Enter => self.knocks = Some(crate::door::Knock::Enter),
                Cue::Eruption => self.want_eruption(),
                Cue::Loops => self.fly_to_loops(),
                Cue::Sun(which) => self.which_sun(&which),
                Cue::Glide(by) => self.glide = by,
                Cue::Crash(which) if which == "moon" => {
                    broken::shown::throw_the_moon(self, 45.0, 1.0);
                }
                Cue::Crash(_) => {
                    broken::shown::throw_dione(self, 45.0, 3.0);
                }
            }
        }
        self.broken.dt = real_dt.min(0.1);
        frame_log::tell(|| self.broken.tells());
        self.glide_on(real_dt.min(0.1), size);
        // A long wait, as after the first frame, is not made up for.
        self.lived += real_dt.min(0.1);
        self.live_at_sun(real_dt.min(0.1), size);
        self.slow_for_the_hand(real_dt.min(0.1), size);
        self.advance(real_dt.min(0.1), size);
    }

    /// The camera goes on as [`Cue::Glide`] says.
    fn glide_on(&mut self, dt: f64, size: (u32, u32)) {
        let [side, up, nearer] = self.glide.map(|x| x * dt);
        if self.flight.flies() || self.glide == [0.0; 3] {
            return;
        }
        // The hand turns 0.006 for each point it is drawn.
        let [dx, dy] = [side, up].map(|x| x.to_radians() / 0.006);
        self.flight.orbit(-dx, dy, &self.things);
        let middle = (0.5 * f64::from(size.0), 0.5 * f64::from(size.1));
        (self.flight).zoom(nearer, None, middle, size, &self.things);
    }

    /// Whether this frame has something to paint. Whoever comes here while something else is
    /// made for the card, as the ring patch, stands from the first frame on, and there is
    /// no picture before that one.
    fn has_a_picture(&self) -> bool {
        !self.stands || self.last_image.is_some() || self.suns.near.share() >= 1.0
    }

    pub fn view(&self, size: (u32, u32)) -> View {
        self.flight.view(size)
    }

    /// The second half: the panels, and all of it into `view`.
    fn paint(
        &mut self,
        with: &mut Brushes,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        raw: egui::RawInput,
        fps: f64,
    ) -> Painted {
        let (device, queue) = (&with.ctx.device, &with.ctx.queue);
        let eye = self.view(size);
        self.remember(&eye);
        let mut out = with.egui.run_ui(raw, |ui| {
            crate::frame::out_of_the_dark(ui.ctx());
            self.ui(ui.ctx(), fps, &eye)
        });
        let jobs = with
            .egui
            .tessellate(crate::bench::panels(out.shapes), out.pixels_per_point);
        frame_log::now(At::Encode);
        for (id, deltas) in out.textures_delta.set.drain() {
            frame_log::note(What::Letters);
            for delta in &deltas {
                with.painter.update_texture(device, queue, id, delta);
            }
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };
        if self.maker.is_none() {
            let quietly = crate::turns::after_the_picture;
            self.suns.get_ready(device, queue, with.format, quietly);
        }
        if self.broken.on && self.broken.card.is_none() {
            self.broken.draws_on(broken::card(with.ctx), with.format);
        }
        let (frame, mut scene) = (self.frame(&eye), self.scene());
        let broken = match self.broken.has_pieces() {
            true => self.paint_pieces(with.renderer, &frame, &eye, &mut scene, size),
            false => None,
        };
        let mut pieces = broken.unwrap_or_else(|| {
            flight_draw::pieces(&eye, &scene, &self.flight.ring, self.plane.mist, false)
        });
        let burnt = |t: &Thing| {
            t.face
                .is_some_and(|f| f.burnt.is_some_and(|b| b.crust < 1.0))
        };
        if let Some(glare) = self.broken.glare.take() {
            with.renderer.glare.get_or_insert(glare);
        }
        with.renderer.glows = self.broken.is_layer() || scene.iter().any(burnt);
        let near = self.suns.near.share();
        if near > 0.0 {
            pieces.without_dots(&eye, before_the_disc(&eye, &scene), near as f32);
        }
        if near > 0.0 {
            let (card, behind) = ((device, queue), (&frame, &pieces));
            let renderer = &mut *with.renderer;
            self.suns
                .paint_near(card, renderer, &eye, &scene, behind, view, self.lived);
        }
        let done = (out.platform_output, out.textures_delta);
        if near >= 1.0 {
            // There is nothing else in the picture.
            self.suns.lay_over(enc, view);
            return self.paint_panels(with, enc, view, (&jobs, &screen), done);
        }
        let last = self.last_image.take().filter(|_| self.stands);
        let (image, bytes) = last.unwrap_or_else(|| {
            let drawn = self.run.belt().belt().image();
            let (image, words) = drawn.expect("drawn in the first half of the frame");
            let image = SharedAllocation::of_handle(with.ctx, &image);
            (Arc::new(image), words as u64 * 4)
        });
        if crate::kernels::expected() {
            self.last_image = Some((Arc::clone(&image), bytes));
        }
        let light = image.binding(bytes);
        // A second there is a minute on a star.
        self.suns
            .prepare(device, queue, enc, &eye, &scene, self.lived);
        let onto = Onto {
            device,
            queue,
            encoder: enc,
            view,
            size,
        };
        let solid = |flight: &FlightPass, pass: &mut wgpu::RenderPass| {
            for piece in pieces.order.iter() {
                match piece {
                    Piece::Broken => self.broken.lay(pass),
                    _ => {
                        let one = std::slice::from_ref(piece);
                        self.suns.draw_some(one, flight, size, pass);
                    }
                }
            }
        };
        with.renderer
            .encode_flight(onto, &frame, light, &pieces, solid);
        self.suns.end(enc);
        if near > 0.0 {
            self.suns.lay_over(enc, view);
        }
        let painted = self.paint_panels(with, enc, view, (&jobs, &screen), done);
        Painted {
            image: Some(image),
            ..painted
        }
    }

    /// The panels, over the picture.
    fn paint_panels(
        &self,
        with: &mut Brushes,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        (jobs, screen): (&[egui::ClippedPrimitive], &egui_wgpu::ScreenDescriptor),
        (platform, mut textures): (egui::PlatformOutput, egui::TexturesDelta),
    ) -> Painted {
        let (device, queue) = (&with.ctx.device, &with.ctx.queue);
        with.painter
            .update_buffers(device, queue, enc, jobs, screen);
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
        with.painter
            .render(&mut pass.forget_lifetime(), jobs, screen);
        Painted {
            free: textures.free.drain().collect(),
            platform,
            image: None,
        }
    }
}

/// What a frame of the belt is drawn with: the window's own, or a test's.
struct Brushes<'a> {
    ctx: &'a GpuContext,
    egui: &'a egui::Context,
    renderer: &'a mut Renderer,
    painter: &'a mut egui_wgpu::Renderer,
    /// What the picture is kept in.
    format: wgpu::TextureFormat,
}

struct Painted {
    platform: egui::PlatformOutput,
    /// To be freed when the frame is on its way.
    free: Vec<egui::TextureId>,
    /// To be kept until then.
    image: Option<Arc<SharedAllocation>>,
}

impl Gfx {
    pub fn open_belt(&mut self, made: BeltMode) {
        self.door = crate::door::Door::beside(&self.loader);
        self.door.forgets = true;
        self.belt = Some(made);
        crate::frame::another_place(&self.egui_ctx);
        self.renderer.bodies = false;
        self.frame_times.clear();
        self.buttons = (false, false);
        self.last_frame = Instant::now();
    }

    /// From the ring to the planets, if `asked` or on the way already: a frame of the ring
    /// at a time until the file of the asteroids has been read and what draws the Sun is made. The ring waits, and Esc
    /// leads back to it. It also stays while something else is made for the card, as the ice:
    /// the planets have no picture to show meanwhile, and the ring has. `breaks`: see
    /// [`Plan::breaks`].
    pub fn go_to_planets(&mut self, asked: bool, breaks: bool) {
        const COME: &str = "The planets are coming.";
        if asked {
            let (ice, hole) = (&mut self.ice, &mut self.to_hole);
            only(Door::Planets, ice, hole, &mut self.to_planets);
        }
        if asked && !self.to_planets.is_coming() {
            let (device, queue) = (self.ctx.device.clone(), self.ctx.queue.clone());
            let read = move || {
                let _ = real::installed();
                Suns::new(&device, &queue)
            };
            self.to_planets.ask(Side::Ring, read);
            self.display.front.say(COME, None);
        }
        if self.stands {
            if self.to_planets.is_coming() {
                self.display.front.say(COME, None);
            }
            return;
        }
        match self.to_planets.look(Side::Ring) {
            News::Nothing => {}
            News::There(suns) => {
                self.display.front.hush();
                let plan = Plan {
                    breaks,
                    ..Plan::default()
                };
                let mut made = BeltMode::with(&self.ctx, &plan, suns);
                made.crew = self.crew.take();
                self.open_belt(made);
            }
            News::Failed => self.display.front.say("The planets did not come.", None),
        }
    }

    fn close_belt(&mut self) {
        self.door = Default::default();
        if let Some(mut b) = self.belt.take() {
            self.crew = b.crew.take();
            b.leave(&self.ctx, &mut self.renderer);
        }
        crate::frame::another_place(&self.egui_ctx);
        self.renderer.bodies = true;
        self.frame_times.clear();
        self.last_frame = Instant::now();
    }

    pub fn belt_input(&mut self, event: &WindowEvent) {
        let egui = &self.egui_ctx;
        let over_ui = egui.egui_wants_pointer_input() || egui.is_pointer_over_egui();
        let typing = egui.egui_wants_keyboard_input();
        let size = (self.config.width, self.config.height);
        let scale = self.window.scale_factor();
        let Some(b) = self.belt.as_mut() else { return };
        let view = b.view(size);
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                // The first of two clicks opens a card, and that must not catch the second.
                let sky = !over_ui || b.is_twice(self.mouse, scale);
                let down = *state == ElementState::Pressed && sky;
                if *button == MouseButton::Left {
                    b.press_at_sun(down, self.mouse, size, scale);
                }
                let pressed = *state == ElementState::Pressed;
                match button {
                    MouseButton::Left
                        if match pressed {
                            true => b.presses_lot(egui, &view, self.mouse, scale),
                            false => b.keeps_new(),
                        } => {}
                    MouseButton::Left if b.held.is_some() => {
                        let click = b.held.as_ref().is_some_and(|h| !h.moved) && !down;
                        b.let_go(!down);
                        if click {
                            b.clicked(self.mouse, size, scale);
                        }
                    }
                    MouseButton::Left if down && b.fly_there(self.mouse, size, scale) => {
                        b.card = None;
                    }
                    MouseButton::Left if down => {
                        let ready = b.is_calm() && !b.flight.flies();
                        let reach = GRAB_POINTS * scale;
                        let took = ready && b.take(&view, self.mouse, reach, scale);
                        self.buttons.0 = !took;
                        b.down = (!took).then_some(self.mouse);
                        b.presses_the_middle(size, scale);
                    }
                    MouseButton::Left => {
                        self.buttons.0 = false;
                        let near = |a: (f64, f64)| {
                            (a.0 - self.mouse.0).hypot(a.1 - self.mouse.1) < 4.0 * scale
                        };
                        if b.down.take().is_some_and(near) {
                            b.clicked(self.mouse, size, scale);
                        }
                    }
                    MouseButton::Right | MouseButton::Middle => self.buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - self.mouse.0, position.y - self.mouse.1);
                self.mouse = (position.x, position.y);
                b.near.moved(self.mouse, scale, over_ui, b.lived);
                if b.held.is_some() {
                    b.pull(&view, self.mouse, scale);
                } else if self.buttons.0 {
                    b.pulls_the_middle(self.mouse, scale);
                    b.flight.orbit(dx / scale, dy / scale, &b.things);
                } else if self.buttons.1 {
                    b.flight.look(dx, dy, view.pixel());
                }
            }
            WindowEvent::Focused(false) => {
                self.buttons = (false, false);
                b.let_go(false);
            }
            // Two fingers on a touchpad come as small clicks, and so does a pinch.
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
                };
                let over = b.point_at(self.mouse, size, scale);
                b.flight.zoom(steps, over, self.mouse, size, &b.things);
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !typing =>
            {
                let key = match pressed(&event.logical_key, self.held, event.repeat) {
                    Pressed::Key(key) => key,
                    Pressed::Undo | Pressed::DoAgain if b.held.is_some() => return,
                    Pressed::Undo => return b.asked = Some(Ask::Undo { again: false }),
                    Pressed::DoAgain => return b.asked = Some(Ask::Undo { again: true }),
                    _ => return,
                };
                if b.key_at_sun(key) {
                    return;
                }
                match key {
                    Key::Named(NamedKey::Space) if b.held.is_some() || b.seek.is_some() => {}
                    Key::Named(NamedKey::Space) => b.toggle_pause(),
                    Key::Named(k @ (NamedKey::ArrowLeft | NamedKey::ArrowRight))
                        if b.held.is_none() =>
                    {
                        if let Some(goal) = b.jump(*k == NamedKey::ArrowRight) {
                            b.asked = Some(Ask::Go(goal));
                        }
                    }
                    Key::Named(k @ (NamedKey::ArrowUp | NamedKey::ArrowDown)) => {
                        b.change_pace(*k == NamedKey::ArrowUp);
                    }
                    Key::Named(NamedKey::Escape) if b.held.is_some() => b.let_go(false),
                    Key::Named(NamedKey::Escape) if b.seek.is_some() => b.land(),
                    Key::Named(NamedKey::Escape) if b.card.take().is_some() => {}
                    Key::Named(NamedKey::Escape) if b.pushes.take().is_some() => b.said = None,
                    Key::Named(NamedKey::Enter) => b.knocks = Some(crate::door::Knock::Enter),
                    // Holding the key down is one press.
                    Key::Named(NamedKey::Escape) if event.repeat || !b.leaves() => {}
                    Key::Named(NamedKey::Escape) => self.close_belt(),
                    Key::Character(c) => match c.as_str() {
                        // Held down it is no second press.
                        "r" | "R" if event.repeat && b.is_own() => {}
                        "r" | "R" => b.asked = Some(Ask::Again),
                        "h" | "H" => b.show_hud ^= true,
                        "c" | "C" => b.flight.home(&b.things),
                        "[" => b.change_pace(false),
                        "]" => b.change_pace(true),
                        "," => b.next_world(false),
                        "." => b.next_world(true),
                        _ => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A frame of the belt, in place of `redraw`.
    pub fn redraw_belt(&mut self, el: &ActiveEventLoop, args: &Args) {
        // The next frame starts when the last one is done.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        if let Some(r) = &self.record {
            crate::patch_mode::hold_until(self.last_frame + r.until_next());
        }
        frame_log::now(At::Loads);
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
        let ready = self.belt.as_ref().is_some_and(|b| b.last_image.is_some());
        if !crate::kernels::stands(ready) && self.tend_door() {
            return;
        }
        let b = self.belt.as_mut().expect("the belt is open");
        frame_log::now(match b.seek {
            Some(_) => At::Replay,
            None => At::Steps,
        });
        b.step_frame(&self.ctx, real_dt, size);
        if !b.has_a_picture() {
            // The window shows what it did, and looks again soon.
            std::thread::sleep(Duration::from_millis(4));
            return;
        }
        if !b.stands {
            self.ctx.client.flush().expect("flush compute");
        }
        frame_log::now(At::Screen);

        let Some(tex) = picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let view = tex.texture.create_view(&Default::default());
        frame_log::now(At::Hud);
        let raw = self.egui_state.take_egui_input(&self.window);
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        let theme = std::mem::replace(&mut self.renderer.theme, Theme::Belt);
        let mut with = Brushes {
            ctx: &self.ctx,
            egui: &self.egui_ctx,
            renderer: &mut self.renderer,
            painter: &mut self.egui_renderer,
            format: self.config.format,
        };
        let painted = b.paint(&mut with, &mut enc, &view, size, raw, fps);
        self.renderer.theme = theme;
        self.egui_state
            .handle_platform_output(&self.window, painted.platform);
        let shot = args
            .screenshot
            .as_ref()
            .filter(|_| b.maker.is_none() && b.frames >= args.screenshot_after)
            .map(|path| {
                let picture = bench::encode_capture(&self.ctx.device, &mut enc, &tex.texture);
                (path, picture)
            });
        let recorded = self
            .record
            .as_mut()
            .is_some_and(|r| r.capture(&self.ctx.device, &mut enc, &tex.texture));
        frame_log::now(At::Submit);
        self.in_flight = Some(self.ctx.queue.submit([enc.finish()]));
        self.renderer.after_submit();
        self.in_flight = b.suns.after_submit().or(self.in_flight.take());
        for id in &painted.free {
            self.egui_renderer.free_texture(id);
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
        frame_log::shown();
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);
        frame_log::now(At::Deeds);
        drop(painted.image);
        if self.go_on_recording(el, recorded) {
            return;
        }
        if self.belt.as_ref().is_some_and(|b| b.to_ring) {
            return self.close_belt();
        }
        let asked = self.belt.as_mut().map(|b| std::mem::take(&mut b.to_hole));
        self.go_to_hole(asked == Some(true), hole_way::Side::Planets);
        let mut done = args.frames.is_some_and(|n| self.frames >= n);
        if let Some((path, picture)) = shot {
            bench::save_capture(&self.ctx.device, picture, path, self.config.format);
            let b = self.belt.as_ref().expect("the belt is open");
            let year = years(b.run.place().tick);
            eprintln!("saved {}, year {year:.1}, {fps:.0} fps", path.display());
            done = true;
        }
        if done {
            el.exit();
        }
    }
}

#[cfg(test)]
mod tests;
