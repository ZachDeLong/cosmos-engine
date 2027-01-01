//! The "Ring patch" mode: a small square of ring seen up close, where
//! particles bounce off each other and clump under their own gravity
//! (docs/RING-PATCH.md, section 5). Exploratory: no accuracy claim.
//!
//! The big ring stands still meanwhile. The simulation is
//! `cosmos_gpu::patch`, the drawing `patch_draw`. Between two steps every
//! particle is drawn where its own orbit takes it, so slow motion is smooth
//! and nothing passes through anything the simulation does not let through.
//!
//! A new number of particles or density needs a new patch, which `patch_load`
//! makes beside the running one. `patch_pace` sees to it that long steps do not
//! hold up the picture.

use crate::camera::{Camera, Pose};
use crate::frame_log::{self, At, What};
use crate::gpu_time::GpuTime;
use crate::hud::{self, ACCENT, BAD, DIM, WARN, count_text};
use crate::patch_draw::{HEIGHT, PIXELS, PatchDraw, Scene, UNIT};
use crate::patch_load::{Loader, Made, Stages, make, time_pairs};
use crate::patch_pace::{Fineness, OnCard, Pace};
use crate::{Args, Gfx, Pressed, RECORD_FROM, SETTLE, bench, loading, pressed, record};
use cosmos_gpu::GpuContext;
use cosmos_gpu::mesh::{Shape, wavelength};
use cosmos_gpu::patch::{Gravity, Patch, Setup, Shown, side, step_ms};
use cosmos_gpu::patch_fit::MOST_PAIRS;
use cosmos_gpu::sizes::Sizes;
use egui::{Color32, RichText};
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[path = "patch_boulder.rs"]
mod boulder;

/// Steps per orbit, and per second of watching at speed 1: an orbit in 8.3 s.
const STEPS: u32 = 500;
const RATE: f64 = 60.0;
/// The parting speed of overlapping pairs per unit of overlap. Without it,
/// resting particles sink into each other (ring-patch-gravity.md).
const PUSH: f64 = 10.0;
/// Numbers of particles to choose from.
const COUNTS: [usize; 10] = [
    5_000, 15_000, 30_000, 45_000, 60_000, 100_000, 250_000, 500_000, 1_000_000, 2_000_000,
];

/// Largest over smallest radius to choose from, and what the list says.
const RATIOS: [(f64, &str); 3] = [
    (1.0, "all of one size"),
    (5.0, "from 1 to 5"),
    (10.0, "from 1 to 10"),
];

/// With steps longer than this, in ms, frames are held to 60 a second. Without
/// that, frames with a step and quick ones without take turns, and motion looks
/// uneven although every position is right. The monitor waits for the rest of a
/// sixtieth: a frame that is ready only just in time is shown one picture late now and
/// then.
const LONG_STEP: f64 = 3.0;
const FRAME: Duration = Duration::from_micros(15_500);

type Range = std::ops::RangeInclusive<f64>;
const DENSITY: Range = 0.1..=2.0;
const BOUNCE: Range = 0.1..=0.6;
const HILL: Range = 0.5..=MOST_HILL;
pub const MOST_HILL: f64 = 0.9;
const SPEED: Range = 0.005..=4.0;

const MARGIN: f32 = 14.0;
const HONEST: &str = "Exploratory: no accuracy claim. The patch repeats at its edges.";
/// What that means, and in the panel, for particles whose sizes differ this much.
fn about(ratio: f64) -> String {
    let (sizes, missing) = match ratio > 1.0 {
        true => (
            format!(
                "from 1 to {ratio} in size, with far more small ones than large ones, as measured \
                 in the real ring"
            ),
            "Smaller stones, which the real ring has too, are missing here.",
        ),
        false => (
            "all of one size".into(),
            "The real ring also has many smaller stones between them, which are missing here.",
        ),
    };
    format!(
        "What collides are hard balls, {sizes}, with no spin or friction, and nothing sticks or \
         breaks. They are drawn as lumps of ice of about the same size: no bump or hollow is more \
         than a quarter of the ball's radius off its surface. Nobody has seen a piece of the ring \
         up close, so the shapes are made up, and so is which piece is brighter than the next. \
         Their colour, and how bright they are from each side, are measured. {missing} Loose dust \
         is not drawn, because the ring has next to none: fine grains stick to the pieces. Too \
         far away to see single ones, the picture shows the light of all of them together. \
         Overlapping ones are pushed apart (push = 10), or they would sink into each other. The \
         planet is decoration."
    )
}
/// Which gravity is on.
const PAIRS: &str = "Gravity: every particle pulls on every other one.";
const MESH: &str = "Gravity: near particles pull one by one, far ones in groups.";
const NO_GRAVITY: &str = "Gravity is off. Particles only bounce off each other.";

/// What the player sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub particles: usize,
    /// Optical depth: all particles' cross-sections over the patch's area.
    pub density: f64,
    /// Radius of the largest particle over that of the smallest. 1 is equal ones.
    pub ratio: f64,
    pub bounce: f64,
    /// Hill radius of a touching pair over the sum of its radii. It grows with
    /// the distance from the planet.
    pub hill: f64,
    pub gravity: bool,
    pub speed: f64,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            particles: 60_000,
            density: 0.5,
            ratio: 1.0,
            bounce: 0.5,
            hill: 0.81,
            gravity: true,
            speed: 1.0,
        }
    }
}

impl Choice {
    pub fn setup(&self) -> Setup {
        Setup {
            size: self.size(),
            steps: STEPS,
            restitution: self.bounce,
            measure: false,
            hill: if self.gravity { self.hill } else { 0.0 },
            contacts: true,
            push: PUSH,
        }
    }

    /// Of the particles, or `None` if they are equal.
    pub fn sizes(&self) -> Option<Sizes> {
        (self.ratio > 1.0).then(|| Sizes::new(self.ratio))
    }

    /// How much larger the Hill ratio of equal particles would be in a ring as
    /// heavy as this one, to go by for clumps.
    pub fn heavier(&self) -> f64 {
        self.mass().cbrt()
    }

    /// How many times as heavy the ring is as one of equal pieces that covers as much.
    fn mass(&self) -> f64 {
        self.sizes().map_or(1.0, |s| s.mass())
    }

    /// Side of the patch in particle radii, root mean square.
    fn size(&self) -> f64 {
        side(self.particles, self.density)
    }

    /// Device bytes that have to be free for a patch like this, whichever
    /// gravity suits the card.
    pub fn bytes(&self) -> u64 {
        /// Left for whatever else needs some, about 150 MB of it for the shapes of the
        /// pieces.
        const SPARE: u64 = 300 << 20;
        let (n, size) = (self.particles, self.size());
        let shapes = Shape::candidates(size, n, MOST_HILL * self.heavier()).into_iter();
        let with = shapes
            .map(|s| Patch::bytes(n, size, self.sizes(), Some(s)))
            .max();
        // And two copies to go back to: before a boulder's last throw, and before
        // it was taken from the ring for another one.
        SPARE + 2 * 32 * n as u64 + with.expect("at least one shape")
    }

    /// About how far particles are from the ring's plane, root mean square, and
    /// how far apart clumps are, in radii. Both for drawing.
    fn heap(&self, gravity: Gravity) -> [f64; 2] {
        match gravity {
            // Small ones reach higher than large ones.
            Gravity::Off => [1.7 * (0.8 + 0.2 * self.ratio), 0.0],
            _ => {
                let hill = self.hill * self.heavier();
                let clumps = wavelength(self.size(), self.particles, hill);
                // Of many sizes the small ones fly far higher (EXP-061), but clumps are
                // made of all. Far away this looked most like all pieces drawn.
                [(0.045 * clumps).max(1.2), clumps]
            }
        }
    }

    /// What to say while it is made.
    pub fn coming(&self) -> String {
        format!("Getting {} particles ready", count_text(self.particles))
    }

    /// Whether both need the same patch.
    fn same_patch(&self, other: &Self) -> bool {
        (self.particles, self.density, self.ratio) == (other.particles, other.density, other.ratio)
    }

    /// About how many milliseconds a step takes on an RTX 5060 Ti.
    fn step_ms(&self) -> f64 {
        let (n, size) = (self.particles, self.size());
        let mesh = Gravity::Mesh(Shape::fit(size, n, MOST_HILL * self.heavier()));
        let with = |gravity| step_ms(n, size, gravity);
        match self.gravity {
            false => with(Gravity::Off),
            true if n <= MOST_PAIRS => with(mesh).min(with(Gravity::Pairs)),
            true => with(mesh),
        }
    }

    /// Change one value, as `--patch-set` and `--patch-at` do.
    fn set(&mut self, key: &str, value: &str) -> Option<()> {
        let number = value.parse::<f64>().ok();
        let within = |r: Range| number.filter(|x| r.contains(x));
        match key {
            "particles" => {
                let n = value.parse().ok()?;
                let most = COUNTS[COUNTS.len() - 1];
                self.particles = (1_000..=most).contains(&n).then_some(n)?;
            }
            "density" => self.density = within(DENSITY)?,
            "sizes" => {
                self.ratio = number.filter(|x| *x == 1.0 || (1.5..=Sizes::MOST).contains(x))?;
            }
            "bounce" => self.bounce = within(BOUNCE)?,
            "hill" => self.hill = within(HILL)?,
            "speed" => self.speed = within(SPEED)?,
            "gravity" => self.gravity = matches!(value, "on" | "off").then_some(value == "on")?,
            _ => return None,
        }
        Some(())
    }
}

/// Distance from Saturn, in km, where particles of solid ice have this Hill
/// ratio: 0.82 at 100,000 km, and in proportion (docs/RING-PATCH.md).
fn saturn_km(hill: f64) -> f64 {
    1e5 * hill / 0.82
}

/// Saturn's radius in km, and the hours one orbit takes at a distance in km.
const SATURN_KM: f64 = 60_268.0;
fn orbit_hours(km: f64) -> f64 {
    std::f64::consts::TAU * (km.powi(3) / 3.793e7).sqrt() / 3600.0
}

/// `km` in words, to the nearest thousand.
fn km_text(km: f64) -> String {
    count_text((km / 1e3).round() as usize * 1000)
}

/// `--patch` and its companions.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub choice: Choice,
    /// Steps to run before the first frame.
    pub warm: u32,
    /// Changes while it runs: (second, key, value). Seconds count from the
    /// start of a recording, or from the opening.
    pub changes: Vec<(f64, String, String)>,
    /// Start from this [yaw, pitch, distance].
    pub view: Option<[f32; 3]>,
}

impl Plan {
    pub const USAGE: &str = "--patch-set KEY=VALUE or --patch-at SECOND:KEY=VALUE, with \
        particles, density, sizes (largest over smallest radius), bounce, hill, speed or gravity=on|off; --patch-set also takes \
        warm=STEPS and view=YAW,PITCH,DISTANCE, and --patch-at SECOND:close, \
        SECOND:throw=RADIUS,SPEED,DEGREES (0 is away from the planet, 90 along the orbit) and \
        SECOND:boulder=here|again|out";

    pub fn set(&mut self, text: &str) -> Option<()> {
        let (key, value) = text.split_once('=')?;
        match key {
            "warm" => self.warm = value.parse().ok()?,
            "view" => {
                let v: Option<Vec<f32>> = value.split(',').map(|x| x.parse().ok()).collect();
                self.view = Some(v?.try_into().ok()?);
            }
            _ => self.choice.set(key, value)?,
        }
        Some(())
    }

    pub fn set_at(&mut self, text: &str) -> Option<()> {
        let (second, rest) = text.split_once(':')?;
        let (key, value) = rest.split_once('=').unwrap_or((rest, ""));
        match key {
            _ if rest == "close" => {}
            "throw" => _ = throw_script(value)?,
            "boulder" => ["here", "again", "out"].contains(&value).then_some(())?,
            _ => Choice::default().set(key, value)?,
        }
        self.changes
            .push((second.parse().ok()?, key.into(), value.into()));
        Some(())
    }
}

/// A boulder's size, speed and direction in degrees, for `--patch-at`.
fn throw_script(value: &str) -> Option<[f64; 3]> {
    let v: Option<Vec<f64>> = value.split(',').map(|x| x.parse().ok()).collect();
    let [radius, speed, heading] = v?.try_into().ok()?;
    let fine = boulder::SIZES.contains(&radius) && (0.0..=boulder::LOOP).contains(&speed);
    fine.then_some([radius, speed, heading])
}

pub struct PatchMode {
    pub choice: Choice,
    /// What the running patch was started with.
    started: Choice,
    patch: Patch,
    pace: Pace,
    /// A new patch, whose first step is under way. It takes over then.
    next: Option<Made>,
    /// Calls of [`Patch::rehearse_gravity`] left for it.
    rehearsed: usize,
    boulder: boulder::Player,
    draw: PatchDraw,
    fineness: Fineness,
    camera: Camera,
    /// The middle image of the patch, for [`Scene::home`].
    home: [i64; 2],
    paused: bool,
    /// The part of a step that has passed since the last one, 0 to 1.
    part: f64,
    /// The share of the speed asked for that is reached.
    reached: f64,
    /// Start again, or stop getting a new patch, before the next frame.
    restart: bool,
    stop: bool,
    changes: Vec<(f64, String, String)>,
    clock: f64,
    show_hud: bool,
    /// No words in the picture either: a recording, of which they are said elsewhere.
    bare: bool,
    seed: u64,
    exposure: f32,
    error: Option<String>,
    /// Whether the list of numbers is open, and the free device bytes, found
    /// out when it opens.
    list_open: bool,
    room: Option<u64>,
    /// Time of every frame after the first [`SETTLE`], in ms.
    times: Vec<f64>,
    /// The graphics card's times for the parts of the last frame, and of all
    /// after the first [`SETTLE`].
    gpu: GpuTime,
    parts: Vec<Vec<(&'static str, f64)>>,
    /// Milliseconds until the last frame's steps were handed to the card, and
    /// the particles between two steps ([`SHOWING`]).
    to_start: [f64; 2],
    frames: u64,
    watch: Option<Watch>,
}

/// How smooth the window stays while a new patch is made, said on standard
/// error.
struct Watch {
    what: String,
    since: Instant,
    /// The window has said that it is on its way.
    said: bool,
    /// Seconds until the patch was there, and the frames since then.
    ready: Option<(f64, u32)>,
    /// The longest frame before and after that, in ms, and what was on.
    longest: [(f64, String); 2],
}

impl Watch {
    /// Frames with the new patch that it looks at.
    const AFTER: u32 = 60;
}

const HOME: Pose = Pose {
    target: glam::Vec3::ZERO,
    yaw: 0.52,
    pitch: 0.25,
    distance: 2.0,
};

/// What drawing takes before it was measured, in ms.
const DRAW_MS: f64 = 3.0;
/// Parts of a frame beside the drawing. The card waits in two of them: for the
/// panels, which are laid out meanwhile, and for the screen. With an ordinary
/// screen those take all that is left of a frame. Which of the two it is depends
/// on the driver.
pub const STEPS_TAKEN: &str = "steps";
pub const GETTING_READY: &str = "a new patch";
pub const WAITING: &str = "waiting for the processor";
pub const SCREEN: &str = "waiting for the screen";
/// The first part of the drawing.
pub const SHOWING: &str = "between steps";

/// Milliseconds of work that the parts of a frame were, for steps and for
/// drawing. Waiting is no work. Both count from before the work was handed over,
/// which took `to_start`.
pub fn work(parts: &[(&'static str, f64)], to_start: [f64; 2]) -> (Option<f64>, f64) {
    let of =
        |f: &dyn Fn(&str) -> bool| -> f64 { parts.iter().filter(|p| f(p.0)).map(|p| p.1).sum() };
    // If that took long, because the processor is busy with something else or the
    // driver waits there, the time says nothing.
    let steps = of(&|name| name == STEPS_TAKEN);
    let steps = Some(steps).filter(|ms| to_start[0] < 1.0 || 3.0 * to_start[0] < *ms);
    let late = if to_start[1] < 1.0 { 0.0 } else { to_start[1] };
    let showing = (of(&|name| name == SHOWING) - late).max(0.0);
    let others = [STEPS_TAKEN, GETTING_READY, WAITING, SCREEN, SHOWING];
    (steps, showing + of(&|name| !others.contains(&name)))
}

impl PatchMode {
    /// Fails if the card has too little free memory for the patch.
    pub fn new(
        ctx: &GpuContext,
        surface: wgpu::TextureFormat,
        plan: &Plan,
    ) -> Result<Self, String> {
        let seed = crate::SEED;
        if plan.choice.particles > MOST_PAIRS {
            time_pairs(ctx);
        }
        let Made { mut patch, fit, .. } = make(ctx, ctx, &plan.choice, seed, &Stages::default())?;
        boulder::rehearse(ctx)?;
        for k in 0..plan.warm {
            patch.step(&ctx.client);
            if k % 20 == 0 {
                cubecl::future::block_on(ctx.client.sync()).expect("sync");
            }
        }
        let mut camera = Camera::new();
        camera.goal = HOME;
        if let Some([yaw, pitch, distance]) = plan.view {
            camera.goal = Pose {
                yaw,
                pitch,
                distance,
                ..HOME
            };
        }
        camera.now = camera.goal;
        let pace = Pace::new(&OnCard(&mut patch, &ctx.client), fit.step_ms, DRAW_MS);
        Ok(Self {
            choice: plan.choice,
            started: plan.choice,
            patch,
            pace,
            next: None,
            rehearsed: 0,
            boulder: boulder::Player::new(&ctx.device),
            draw: PatchDraw::new(ctx, surface),
            fineness: Fineness::default(),
            camera,
            home: [0; 2],
            paused: false,
            part: 0.0,
            reached: 1.0,
            restart: false,
            stop: false,
            changes: plan.changes.clone(),
            clock: 0.0,
            show_hud: true,
            bare: false,
            seed,
            exposure: 1.0,
            error: None,
            list_open: false,
            room: None,
            times: Vec::new(),
            gpu: GpuTime::new(&ctx.device, &ctx.queue),
            parts: Vec::new(),
            to_start: [0.0; 2],
            frames: 0,
            watch: None,
        })
    }

    /// See to it that the patch asked for is the one on screen, on its way or
    /// getting ready.
    fn follow_choice(&mut self, ctx: &GpuContext, loader: &mut Loader) {
        if std::mem::take(&mut self.stop) && (loader.choice().is_some() || self.next.is_some()) {
            loader.cancel();
            self.stay();
        }
        let coming = loader.choice().or(self.next.as_ref().map(|m| &m.choice));
        let wanted = !coming.unwrap_or(&self.started).same_patch(&self.choice);
        if wanted || self.restart {
            self.next = None;
            loader.cancel();
            // Back to the one on screen needs no new one.
            if self.restart || !self.started.same_patch(&self.choice) {
                self.seed = self.seed.wrapping_add(1);
                self.watch = Some(Watch {
                    what: format!(
                        "{} particles at density {}",
                        count_text(self.choice.particles),
                        self.choice.density
                    ),
                    since: Instant::now(),
                    said: false,
                    ready: None,
                    longest: Default::default(),
                });
                loader.start(ctx, self.choice, self.seed);
            }
            (self.restart, self.error) = (false, None);
        }
        match loader.news() {
            Some(Ok(made)) => (self.next, self.rehearsed) = (Some(made), 0),
            Some(Err(e)) => {
                self.stay();
                self.error = Some(e);
            }
            None => {}
        }
    }

    /// Give up on a new patch.
    fn stay(&mut self) {
        self.next = None;
        self.watch = None;
        self.choice.particles = self.started.particles;
        self.choice.density = self.started.density;
        self.choice.ratio = self.started.ratio;
    }

    /// Do one more pass of the new patch's first step, hidden, and let it take
    /// over after the last. The window waits for every kernel that is new to
    /// it, so they come one a frame.
    fn get_next_ready(&mut self, ctx: &GpuContext) {
        let Some(made) = self.next.as_mut() else {
            return;
        };
        let (patch, client) = (&mut made.patch, &ctx.client);
        if patch.steps_done() == 0 {
            if patch.next_piece().is_none() {
                // None longer than a few ms, on any card.
                let costs = patch.costs();
                let slower = made.fit.step_ms / costs.iter().sum::<f64>();
                let pieces = costs.iter().map(|c| (c * slower / 3.0).ceil() as u32);
                patch.begin(client, &pieces.collect::<Vec<_>>());
            }
            patch.go_on(client);
            return;
        }
        if patch.setup().hill == 0.0 && patch.rehearse_gravity(client, self.rehearsed) {
            self.rehearsed += 1;
            return;
        }
        let Some(mut made) = self.next.take() else {
            return;
        };
        let steps = OnCard(&mut made.patch, client);
        self.pace = Pace::new(&steps, made.fit.step_ms, self.pace.draw_ms());
        self.patch = made.patch;
        self.started = made.choice;
        self.part = 0.0;
        self.boulder.forget();
        if let Some(w) = self.watch.as_mut() {
            w.ready = Some((w.since.elapsed().as_secs_f64(), 0));
        }
    }

    /// Count a frame that took this many ms.
    fn watch_frame(&mut self, ms: f64) {
        let Some(w) = self.watch.as_mut() else { return };
        let longest = &mut w.longest[usize::from(w.ready.is_some())];
        if ms > longest.0 {
            let on = match self.next.as_ref().map(|m| m.patch.next_piece()) {
                Some(Some((pass, ..))) => format!("its pass {pass}"),
                Some(None) => "its last touches".into(),
                None => format!("{:.2} s", w.since.elapsed().as_secs_f64()),
            };
            *longest = (ms, on);
        }
        if let Some((ready, frames)) = w.ready.as_mut() {
            *frames += 1;
            if *frames == Watch::AFTER {
                let [until, after] = &w.longest;
                eprintln!(
                    "{}: ready after {ready:.2} s; longest frame {:.1} ms until then (at {}), \
                     {:.1} ms after (at {})",
                    w.what, until.0, until.1, after.0, after.1
                );
                self.watch = None;
            }
        }
    }

    /// Time shown, in units of 1/(orbital rate).
    fn time(&self) -> f64 {
        (self.patch.now() + self.part * self.patch.stride()) * self.patch.dt()
    }

    /// Take the steps due after `real_dt` seconds, or this frame's share of
    /// them.
    fn advance(&mut self, ctx: &GpuContext, real_dt: f64) {
        let before = self.time();
        let c = self.choice;
        let hill = if c.gravity { c.hill } else { 0.0 };
        self.patch.change(hill, c.bounce, PUSH);
        if !self.paused && !self.boulder.holds_time() {
            // A hitch is not made up for, and says nothing about the card.
            let hitch = real_dt > 0.05;
            let real_dt = real_dt.min(0.1);
            let share = self.boulder_pace(real_dt);
            let stride = self.patch.stride();
            let mut steps = OnCard(&mut self.patch, &ctx.client);
            let asked = real_dt * RATE * c.speed * share / stride;
            let passed = self.pace.frame(&mut steps, &mut self.part, asked);
            // The next step may be of another length.
            self.part = (self.part * stride / self.patch.stride()).min(0.999);
            if asked > 0.0 && !hitch {
                self.reached += (passed / asked - self.reached) * real_dt;
            }
        }
        self.drift(before);
    }

    /// What the graphics card said about the last frame.
    fn learn(&mut self, parts: &[(&'static str, f64)]) {
        // Some cards have no clock.
        if parts.is_empty() {
            return;
        }
        let (steps, drawing) = work(parts, self.to_start);
        self.pace.took(steps, Some(drawing));
        let pixels = parts.iter().filter(|p| PIXELS.contains(&p.0));
        self.fineness.took(pixels.map(|p| p.1).sum());
    }

    /// Whether time passes slower than asked for.
    fn is_slowed(&self) -> bool {
        !self.paused && self.reached < 0.93
    }

    /// Whether so many particles would run at the speed asked for, at the
    /// density on screen, going by what steps and drawing take here now.
    fn keeps_up(&self, particles: usize) -> bool {
        /// Milliseconds more to draw a million more particles, on an RTX 5060
        /// Ti.
        const MORE: f64 = 1.5;
        let c = Choice {
            particles,
            density: self.started.density,
            ratio: self.started.ratio,
            ..self.choice
        };
        let more = MORE * 1e-6 * (particles as f64 - self.started.particles as f64);
        let slower = self.pace.slower();
        self.pace
            .keeps_up((c.step_ms() * c.speed + more.max(0.0)) * slower)
    }

    /// The most particles, but fewer than now, that would keep up.
    fn full_speed(&self) -> Option<usize> {
        let fewer = COUNTS.into_iter().filter(|n| *n < self.started.particles);
        fewer.rev().find(|n| self.keeps_up(*n))
    }

    /// Particles further out fall behind. The camera goes along with those it
    /// looks at, or with the boulder, and is put back into the middle patch when
    /// it leaves that. `before` is the time in the last frame.
    fn drift(&mut self, before: f64) {
        let along = self.follow_boulder(before);
        let passed = if along { 0.0 } else { self.time() - before };
        let size = self.patch.setup().size;
        let slid = 1.5 * self.time();
        let shift = slid.rem_euclid(1.0) * size;
        let unit = UNIT as f64;
        let mut goal = self.camera.goal.target.as_dvec3() * unit;
        let mut now = self.camera.now.target.as_dvec3() * unit;
        for p in [&mut goal, &mut now] {
            p.y -= 1.5 * p.x * passed;
        }
        let kx = (goal.x / size).round();
        let ky = ((goal.y + kx * shift) / size).round();
        for p in [&mut goal, &mut now] {
            p.x -= kx * size;
            p.y += kx * shift - ky * size;
        }
        self.home[0] += kx as i64;
        self.home[1] += ky as i64 + kx as i64 * slid.div_euclid(1.0) as i64;
        self.camera.goal.target = (goal / unit).as_vec3();
        self.camera.now.target = (now / unit).as_vec3();
    }

    /// A key was pressed while these were held, or `repeats` because it is held.
    fn press(&mut self, key: &Key, held: ModifiersState, repeats: bool) {
        match pressed(key, held, repeats) {
            Pressed::Key(key) => self.key(key),
            Pressed::Undo => self.boulder.repeat = true,
            Pressed::DoAgain | Pressed::Nothing => {}
        }
    }

    fn key(&mut self, key: &Key) {
        let speed = &mut self.choice.speed;
        match key {
            Key::Named(NamedKey::Space) => self.paused = !self.paused,
            Key::Named(NamedKey::Escape) if self.boulder.holds_time() => {
                self.boulder.cancel = true;
            }
            Key::Named(NamedKey::Escape) => self.stop = true,
            Key::Character(c) => match c.as_str() {
                "g" | "G" => self.choice.gravity = !self.choice.gravity,
                "r" | "R" => self.restart = true,
                "c" | "C" => {
                    self.camera.goal = HOME;
                    self.leave_boulder();
                }
                "h" | "H" => self.show_hud = !self.show_hud,
                "b" | "B" => self.boulder.bring = true,
                "[" => *speed = (*speed / 2.0).max(*SPEED.start()),
                "]" => *speed = (*speed * 2.0).min(*SPEED.end()),
                _ => {}
            },
            _ => {}
        }
    }

    /// What the mouse does in a window of this size, `now` in seconds. It is at
    /// `mouse`, in pixels, and the left or another button is down.
    fn pointer(
        &mut self,
        ctx: &GpuContext,
        event: &WindowEvent,
        (mouse, buttons): (&mut (f64, f64), &mut (bool, bool)),
        over_ui: bool,
        size: (f32, f32),
        now: f64,
    ) {
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed && !over_ui;
                match button {
                    MouseButton::Left if self.is_pressed() => self.open_hand(ctx, now),
                    MouseButton::Left if down && self.grab(*mouse, size, now) => {}
                    MouseButton::Left => buttons.0 = down,
                    MouseButton::Right | MouseButton::Middle => buttons.1 = down,
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = (position.x - mouse.0, position.y - mouse.1);
                *mouse = (position.x, position.y);
                if self.is_pressed() {
                    self.carry(ctx, *mouse, size, now);
                } else if buttons.0 {
                    self.keep_view();
                    self.camera.orbit(dx as f32, dy as f32);
                } else if buttons.1 {
                    self.leave_boulder();
                    self.camera.pan(dx as f32, dy as f32);
                }
            }
            WindowEvent::Focused(false) => {
                *buttons = (false, false);
                self.drop_grip();
            }
            WindowEvent::MouseWheel { delta, .. } if !over_ui => {
                self.keep_view();
                self.camera.zoom(match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                });
            }
            _ => {}
        }
    }

    /// What there is to draw.
    fn scene<'a>(&self, shown: &'a Shown, camera: &'a Camera) -> Scene<'a> {
        let drawn = Choice {
            hill: self.choice.hill,
            ..self.started
        };
        let heap = drawn.heap(self.patch.gravity());
        Scene {
            shown,
            particles: self.patch.len(),
            sizes: self.patch.sizes(),
            size: self.patch.setup().size,
            camera,
            home: self.home,
            distance: (saturn_km(self.choice.hill) / SATURN_KM) as f32,
            exposure: self.exposure,
            height: heap[0] as f32,
            clumps: heap[1] as f32,
            // Small ones fly higher than any do where all are of one size.
            top: (self.boulder_spray()).max(HEIGHT * drawn.mass() as f32),
            share: self.fineness.share() as f32,
        }
    }

    /// The panels. Returns whether to go back to the big ring, and whether to
    /// stop what is loading.
    fn ui(&mut self, ctx: &egui::Context, fps: f64, coming: Option<&loading::Shown>) -> [bool; 2] {
        if self.bare {
            return [false; 2];
        }
        let screen = ctx.content_rect();
        let gravity = match self.patch.gravity() {
            Gravity::Off => NO_GRAVITY,
            Gravity::Pairs => PAIRS,
            Gravity::Mesh(_) => MESH,
        };
        // Drawn even with the panels hidden.
        egui::Area::new(egui::Id::unique("patch honest"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -MARGIN])
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_black_alpha(215))
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(gravity).color(ACCENT));
                            hud::note(ui, HONEST, &[about(self.started.ratio)]);
                        });
                    });
            });
        let stop = coming.is_some_and(|c| loading::show(ctx, c, MARGIN));
        self.boulder_overlay(ctx);
        if !self.show_hud {
            let name = format!(
                "Ring patch: {} particles",
                count_text(self.started.particles)
            );
            self.show_hud = !self.bare && hud::closed(ctx, name, |_| ());
            return [false, stop];
        }
        let km = saturn_km(self.choice.hill);
        let mut back = false;
        egui::Window::new(RichText::new("RING PATCH").color(ACCENT).strong())
            .anchor(egui::Align2::LEFT_TOP, [MARGIN, MARGIN])
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(285.0);
                let n = count_text(self.started.particles);
                ui.label(format!("{fps:.0} fps  ·  {n} particles"));
                let orbits = self.time() / std::f64::consts::TAU;
                ui.label(format!("{orbits:.1} orbits since the start"));
                let slowed = self.is_slowed();
                let speed = self.choice.speed * if slowed { self.reached } else { 1.0 };
                let shown = speed * self.slow_motion();
                let here = STEPS as f64 / RATE / shown.max(1e-3);
                let hours = orbit_hours(km);
                let faster = two_digits(3600.0 * hours / here);
                let text = format!(
                    "One orbit takes {here:.0} s here. {} km from Saturn it takes {hours:.1} \
                     hours, so this runs about {} times faster.",
                    km_text(km),
                    count_text(faster),
                );
                ui.label(RichText::new(text).color(DIM).small());
                if slowed && self.boulder_slows() {
                    let text = format!(
                        "A boulder this fast needs several short steps in place of one, and that \
                         is too much for this graphics card. Until it is slower, time runs at \
                         {speed:.2} ×, so that the picture stays smooth."
                    );
                    ui.label(RichText::new(text).color(WARN).small());
                } else if slowed {
                    let text = format!(
                        "This is too much for this graphics card at the speed you chose. Time \
                         runs at {speed:.2} × instead, so that the picture stays smooth."
                    );
                    ui.label(RichText::new(text).color(WARN).small());
                    if let Some(n) = self.full_speed() {
                        let text = format!("Full speed with {} particles", count_text(n));
                        if ui.button(text).clicked() {
                            self.choice.particles = n;
                        }
                    }
                }
                if self.fineness.share() < 1.0 {
                    let text = "Drawn with fewer pixels than the window has, so that the \
                         picture stays smooth on this graphics card.";
                    ui.label(RichText::new(text).color(DIM).small());
                }
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e.as_str()).color(BAD));
                }
                back = ui.button("Back to the big ring").clicked();
            });
        let mut open = true;
        egui::Window::new(RichText::new("CONTROLS").color(ACCENT).strong())
            .anchor(egui::Align2::RIGHT_TOP, [-MARGIN, MARGIN])
            .resizable(false)
            .open(&mut open)
            .default_width(270.0)
            // As tall as the contents, up to the scroll area's limit.
            .default_height(2000.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height((screen.height() - 2.0 * MARGIN - 62.0).max(80.0))
                    .show(ui, |ui| self.controls(ui, km));
            });
        self.show_hud = open;
        [back, stop]
    }

    fn controls(&mut self, ui: &mut egui::Ui, km: f64) {
        let title = |text: &str| RichText::new(text).color(DIM);
        let note = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).color(DIM).small());
        };
        ui.horizontal(|ui| {
            let label = if self.paused { "Resume" } else { "Pause" };
            if ui.button(label).clicked() {
                self.paused = !self.paused;
            }
            if ui.button("Start again").clicked() {
                self.restart = true;
            }
            if ui.button("Reset view").clicked() {
                self.camera.goal = HOME;
                self.leave_boulder();
            }
        });
        ui.add_space(6.0);
        self.boulder_controls(ui);
        ui.add_space(6.0);
        let text = RichText::new("Gravity between particles").strong();
        ui.checkbox(&mut self.choice.gravity, text);
        note(
            ui,
            "Turn it off and on while it runs: clumps fall apart and form again.",
        );
        ui.add_space(6.0);
        ui.label(title("Speed"));
        ui.add(
            egui::Slider::new(&mut self.choice.speed, SPEED)
                .logarithmic(true)
                .max_decimals(3)
                .suffix(" ×"),
        );
        ui.add_space(6.0);
        ui.label(title("Distance from the planet (Hill ratio)"));
        ui.add(egui::Slider::new(&mut self.choice.hill, HILL).max_decimals(2));
        let far = format!(
            "The reach of two particles' gravity over their size. Solid ice has this value {} km \
             from Saturn. Further out, gravity wins more easily.",
            km_text(km)
        );
        note(ui, &far);
        ui.add_space(6.0);
        ui.label(title("Bounciness"));
        ui.add(egui::Slider::new(&mut self.choice.bounce, BOUNCE).max_decimals(2));
        note(ui, "The share of its speed that a head-on pair keeps.");
        ui.add_space(6.0);
        ui.separator();
        note(ui, "These three start a new patch:");
        ui.horizontal(|ui| {
            ui.label(title("Particles"));
            self.count_list(ui);
        });
        ui.horizontal(|ui| {
            ui.label(title("Sizes"));
            let name = |ratio: f64| {
                let known = RATIOS.iter().find(|r| r.0 == ratio);
                known.map_or(format!("from 1 to {ratio}"), |r| r.1.into())
            };
            egui::ComboBox::from_id_salt("patch sizes")
                .selected_text(name(self.choice.ratio))
                .show_ui(ui, |ui| {
                    for (ratio, text) in RATIOS {
                        ui.selectable_value(&mut self.choice.ratio, ratio, text);
                    }
                });
        });
        ui.label(title("Density (optical depth)"));
        let id = ui.scope_id().with("density");
        let held: Option<f64> = ui.data(|d| d.get_temp(id));
        let mut density = held.unwrap_or(self.choice.density);
        let r = ui.add(egui::Slider::new(&mut density, DENSITY).max_decimals(2));
        // Every value is a new patch, so it waits until the slider is let go.
        if r.dragged() {
            ui.data_mut(|d| d.insert_temp(id, density));
        } else {
            ui.data_mut(|d| d.remove::<f64>(id));
            self.choice.density = density;
        }
        ui.add_space(6.0);
        ui.add(
            egui::Slider::new(&mut self.exposure, 0.3..=4.0)
                .logarithmic(true)
                .max_decimals(2)
                .text("exposure"),
        );
        ui.add_space(4.0);
        note(
            ui,
            "Drag: turn · Right drag: move · Wheel: zoom\nSpace pause · G gravity · R start again · C view\nB boulder · Ctrl + Z throw it again · [ ] speed · H panels",
        );
        note(ui, &about(self.started.ratio));
    }

    /// Find out how much memory is free when the list of numbers opens, and
    /// forget it when it closes.
    fn find_room(&mut self, ctx: &GpuContext) {
        if self.list_open && self.room.is_none() {
            let most = Choice {
                particles: COUNTS[COUNTS.len() - 1],
                ..self.choice
            };
            // What patches before this one had is still held for reuse. Giving
            // it back takes a moment.
            let _ = ctx.client.memory_cleanup();
            // Without an answer, whether there is room shows when it is tried.
            let free = ctx.free_memory(2 * most.bytes());
            self.room = Some(free.unwrap_or(u64::MAX));
        }
        self.room = self.room.filter(|_| self.list_open);
    }

    /// The numbers of particles, and which of them are too many for this card.
    fn count_list(&mut self, ui: &mut egui::Ui) {
        let list = egui::ComboBox::from_id_salt("patch count")
            .selected_text(count_text(self.choice.particles))
            // High enough for all of them.
            .height(400.0)
            .show_ui(ui, |ui| {
                for particles in COUNTS {
                    let c = Choice {
                        particles,
                        ..self.choice
                    };
                    let fits = self.room.is_none_or(|room| c.bytes() < room);
                    let mut text = count_text(particles);
                    if !fits {
                        text.push_str("  (too little memory)");
                    } else if !self.keeps_up(particles) {
                        text.push_str("  (slower)");
                    }
                    let on = self.choice.particles == particles;
                    let button = egui::Button::selectable(on, text);
                    if ui.add_enabled(fits, button).clicked() {
                        self.choice.particles = particles;
                    }
                }
            });
        self.list_open = list.inner.is_some();
    }
}

/// `x` to two digits: 3,871 is 3,900.
fn two_digits(x: f64) -> usize {
    let unit = 10f64.powf(x.max(10.0).log10().floor() - 1.0);
    ((x / unit).round() * unit).round() as usize
}

/// Sleep, and then spin for the last bit, which a sleep may overshoot.
pub fn hold_until(then: Instant) {
    let left = then.saturating_duration_since(Instant::now());
    if left > Duration::from_millis(2) {
        std::thread::sleep(left - Duration::from_millis(2));
    }
    while Instant::now() < then {
        std::hint::spin_loop();
    }
}

impl Gfx {
    pub fn open_patch(&mut self, made: PatchMode) {
        self.end_aim(false);
        self.to_hole.forget();
        self.last_frame = Instant::now();
        self.patch = Some(made);
        self.frame_times.clear();
        self.buttons = (false, false);
    }

    fn close_patch(&mut self) {
        self.patch_loader.cancel();
        self.patch = None;
        // CubeCL would keep its memory for reuse.
        let _ = self.ctx.client.memory_cleanup();
        self.frame_times.clear();
        self.buttons = (false, false);
        // The big ring goes on from where it stood.
        self.last_frame = Instant::now();
    }

    /// Input while the patch is open.
    pub fn patch_input(&mut self, event: &WindowEvent) {
        let egui = &self.egui_ctx;
        let over_ui = egui.egui_wants_pointer_input() || egui.is_pointer_over_egui();
        let typing = egui.egui_wants_keyboard_input();
        let size = (self.config.width as f32, self.config.height as f32);
        let now = crate::flick_time();
        let Some(p) = self.patch.as_mut() else { return };
        match event {
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !typing =>
            {
                p.press(&event.logical_key, self.held, event.repeat);
            }
            _ => {
                let pointer = (&mut self.mouse, &mut self.buttons);
                p.pointer(&self.ctx, event, pointer, over_ui, size, now);
            }
        }
    }

    /// A frame of the patch, in place of `redraw`.
    pub fn redraw_patch(&mut self, el: &ActiveEventLoop, args: &Args) {
        // As for a large ring: a step is most of a frame, so the next frame
        // starts when the last one is done.
        if let Some(index) = self.in_flight.take() {
            let _ = self.ctx.device.poll(wgpu::PollType::Wait {
                submission_index: Some(index),
                timeout: None,
            });
        }
        frame_log::now(At::Held);
        // A slow screen holds the frames by itself.
        let fast = self.refresh_mhz.is_none_or(|m| m > 75_000);
        let p = self.patch.as_ref().expect("the patch is open");
        if fast && !args.patch_unpaced {
            if let Some(r) = &self.record {
                // At any other pace the video would skip a frame now and then.
                hold_until(self.last_frame + r.until_next());
            } else if p.pace.step_ms() > LONG_STEP {
                hold_until(self.last_frame + FRAME);
            }
        }
        frame_log::now(At::Loads);
        let now = Instant::now();
        let real_dt = (now - self.last_frame).as_secs_f64();
        let real_dt = self
            .record
            .as_ref()
            .map_or(real_dt, |r| r.since_last(real_dt));
        self.last_frame = now;
        self.frames += 1;
        let p = self.patch.as_mut().expect("the patch is open");
        p.frames += 1;
        // The first two frames get everything ready. They are no frame rate.
        if p.frames > 2 {
            self.frame_stats(real_dt);
        }
        let fps = self.stats.fps;

        if self.frames == RECORD_FROM
            && let Some(plan) = args.record.clone()
        {
            let size = (self.config.width, self.config.height);
            match record::Recorder::new(plan, size, self.config.format) {
                Ok(r) => self.record = Some(r),
                Err(e) => return self.record_failed(el, e),
            }
        } else if let Some(r) = self.record.as_mut() {
            r.tick(real_dt);
        }
        let p = self.patch.as_mut().expect("the patch is open");
        if args.record.is_none() || self.record.is_some() {
            p.clock += real_dt;
        }
        let path = self.record.as_ref().and_then(|r| r.view());
        if let Some(v) = self.record.as_ref().and_then(|r| r.speed()) {
            p.choice.speed = v;
        }
        if let Some([yaw, pitch, distance, ..]) = path {
            p.camera.goal = Pose {
                yaw,
                pitch,
                distance,
                ..p.camera.goal
            };
            p.camera.now = p.camera.goal;
        }
        p.bare = args.record.as_ref().is_some_and(|r| !r.hud);
        p.show_hud &= !p.bare;
        // Only a scripted run tells of them at its end. Else they would grow for hours.
        let counts = p.frames > SETTLE && args.record.is_some();
        if counts {
            p.times.push(real_dt * 1e3);
        }
        let mut back = false;
        while let Some(k) = p.changes.iter().position(|c| c.0 <= p.clock) {
            let (_, key, value) = p.changes.remove(k);
            match (key.as_str(), value.as_str()) {
                ("close", _) => back = true,
                ("throw", v) => p.boulder.script = throw_script(v),
                ("boulder", "again") => p.boulder.repeat = true,
                ("boulder", "out") => p.boulder.take = true,
                ("boulder", _) => p.boulder.bring = true,
                _ => p.choice.set(&key, &value).expect("checked when read"),
            }
        }
        p.camera.update(real_dt as f32);
        p.watch_frame(real_dt * 1e3);
        p.follow_choice(&self.ctx, &mut self.patch_loader);
        let parts = p.gpu.take();
        p.learn(&parts);
        if counts {
            p.parts.push(parts);
        }
        let mark = |p: &mut PatchMode, name| {
            let mut enc = self.ctx.device.create_command_encoder(&Default::default());
            p.gpu.mark(&mut enc, name);
            self.ctx.queue.submit([enc.finish()]);
        };
        let started = Instant::now();
        frame_log::now(At::Steps);
        mark(p, STEPS_TAKEN);
        p.boulder_wishes(&self.ctx);
        p.advance(&self.ctx, real_dt);
        // The step can run while the panels are laid out here.
        self.ctx.client.flush().expect("flush compute");
        mark(p, GETTING_READY);
        p.to_start[0] = started.elapsed().as_secs_f64() * 1e3;
        frame_log::now(At::Loads);
        frame_log::note_if(p.next.is_some(), What::Loading);
        if p.next.is_some() {
            p.get_next_ready(&self.ctx);
            self.ctx.client.flush().expect("flush compute");
        }
        mark(p, WAITING);

        frame_log::now(At::Screen);
        let Some(tex) = super::picture(&self.surface, &self.ctx, &self.config) else {
            return;
        };
        let view = tex.texture.create_view(&Default::default());
        let size = (self.config.width, self.config.height);

        frame_log::now(At::Hud);
        let raw = self.egui_state.take_egui_input(&self.window);
        // The last touches are part of it, if it took long enough to say so.
        let ready = |m: &Made| loading::Shown {
            text: m.choice.coming(),
            share: 0.98,
            note: None,
        };
        let slow = p.watch.as_ref().is_some_and(|w| w.said);
        let coming = self.patch_loader.shown();
        let coming = coming.or(p.next.as_ref().filter(|_| slow).map(ready));
        if let Some(w) = p.watch.as_mut() {
            w.said |= coming.is_some();
        }
        let mut out = self.egui_ctx.run_ui(raw, |ui| {
            let [leave, stop] = p.ui(ui.ctx(), fps, coming.as_ref());
            back |= leave;
            p.stop |= stop;
        });
        p.find_room(&self.ctx);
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
        let started = Instant::now();
        mark(p, SHOWING);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: out.pixels_per_point,
        };

        let ahead = p.part * p.patch.stride() * p.patch.dt();
        p.patch.show_boulder(p.boulder_in_hand());
        let shown = p.patch.shown(&self.ctx.client, ahead);
        self.ctx.client.flush().expect("flush compute");
        mark(p, SCREEN);
        p.to_start[1] = started.elapsed().as_secs_f64() * 1e3;
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        let scene = p.scene(&shown, &p.camera);
        p.draw.encode(
            &self.ctx,
            &mut self.renderer,
            &mut enc,
            &view,
            size,
            &scene,
            &mut p.gpu,
        );
        p.gpu.mark(&mut enc, "panels");
        self.egui_renderer.update_buffers(
            &self.ctx.device,
            &self.ctx.queue,
            &mut enc,
            &jobs,
            &screen,
        );
        {
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hud"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            self.egui_renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        let shot = args
            .screenshot
            .as_ref()
            .filter(|_| self.frames >= args.screenshot_after)
            .map(|path| {
                let picture = bench::encode_capture(&self.ctx.device, &mut enc, &tex.texture);
                (path, picture)
            });
        let recorded = self
            .record
            .as_mut()
            .is_some_and(|r| r.capture(&self.ctx.device, &mut enc, &tex.texture));
        let p = self.patch.as_mut().expect("the patch is open");
        p.look_at_boulder(&self.ctx, &mut enc, &shown);
        p.gpu.end(&mut enc);
        frame_log::now(At::Submit);
        self.in_flight = Some(self.ctx.queue.submit([enc.finish()]));
        self.in_flight = p.gpu.after_submit().or(self.in_flight.take());
        p.boulder_submitted();
        for id in out.textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        frame_log::now(At::Present);
        self.window.pre_present_notify();
        self.ctx.queue.present(tex);
        frame_log::shown();
        let _ = self.ctx.device.poll(wgpu::PollType::Poll);
        frame_log::now(At::Deeds);

        let mut done = args.frames.is_some_and(|n| self.frames >= n);
        if let Some(r) = self.record.as_mut() {
            if recorded {
                r.after_submit();
            }
            let ended = match r.collect() {
                Ok(()) if r.done() => r.finish(&self.ctx.device).map(Some),
                other => other.map(|()| None),
            };
            match ended {
                Ok(None) => {}
                Ok(Some(text)) => {
                    eprintln!("{text}");
                    done = true;
                }
                Err(e) => return self.record_failed(el, e),
            }
        }
        if let Some((path, picture)) = shot {
            bench::save_capture(&self.ctx.device, picture, path, self.config.format);
            eprintln!("saved {}", path.display());
            done = true;
        }
        if done {
            self.report_patch();
            el.exit();
            return;
        }
        if back {
            self.close_patch();
        }
    }

    /// Frame times of a scripted run.
    fn report_patch(&mut self) {
        let Some(p) = self.patch.as_mut() else { return };
        p.times.sort_by(f64::total_cmp);
        eprintln!(
            "ring patch: {} particles, gravity {:?}, a step takes {:.2} ms, {:.2} of the speed \
             asked for, {:.2} of the pixels a side, {} steps, {} images, {} spheres, {}x{}",
            p.patch.len(),
            p.patch.gravity(),
            p.pace.step_ms(),
            p.reached,
            p.fineness.share(),
            p.patch.steps_done(),
            p.draw.drawn.0,
            p.draw.drawn.1,
            self.config.width,
            self.config.height,
        );
        let q = |f: f64| p.times[(p.times.len() as f64 * f) as usize];
        if let Some(worst) = p.times.last() {
            eprintln!(
                "after the first {SETTLE} frames: mean {:.2} ms, median {:.2}, p95 {:.2}, p99 {:.2}, longest {worst:.2} over {} frames",
                p.times.iter().sum::<f64>() / p.times.len() as f64,
                q(0.5),
                q(0.95),
                q(0.99),
                p.times.len()
            );
        }
        let names: Vec<&str> = p.parts.last().into_iter().flatten().map(|t| t.0).collect();
        let median = |name: &str| {
            let each = p.parts.iter().map(|f| f.iter().find(|t| t.0 == name));
            let mut all: Vec<f64> = each.map(|t| t.map_or(0.0, |t| t.1)).collect();
            all.sort_by(f64::total_cmp);
            format!("{name} {:.2}", all[all.len() / 2])
        };
        let all: Vec<String> = names.into_iter().map(median).collect();
        eprintln!("on the graphics card, median ms: {}", all.join(", "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_read_and_checked() {
        let mut p = Plan::default();
        assert_eq!(p.set("particles=5000"), Some(()));
        assert_eq!(p.set("gravity=off"), Some(()));
        assert_eq!(p.set("view=0.1,0.2,0.3"), Some(()));
        assert_eq!(p.set_at("2.5:gravity=on"), Some(()));
        assert_eq!(p.set_at("4:close"), Some(()));
        assert!(!p.choice.gravity && p.choice.particles == 5000);
        for bad in ["density=3", "gravity=mesh", "colour=1", "particles=9", "x"] {
            assert_eq!(p.set(bad), None, "{bad}");
            assert_eq!(p.set_at(&format!("1:{bad}")), None, "{bad}");
        }
    }

    /// Gravity works for every number in the list, and it can be turned off.
    #[test]
    fn every_number_has_gravity() {
        for n in COUNTS {
            let mut p = Plan::default();
            assert_eq!(p.set(&format!("particles={n}")), Some(()));
            assert_eq!(p.choice.setup().hill, 0.81);
            assert_eq!(p.set("gravity=off"), Some(()));
            assert_eq!(p.choice.setup().hill, 0.0);
        }
        assert_eq!(*COUNTS.last().unwrap(), 2_000_000);
    }

    /// About 9 hours at 100,000 km from Saturn.
    #[test]
    fn an_orbit_at_saturn() {
        assert!((orbit_hours(1e5) - 8.96).abs() < 0.05);
        assert_eq!(two_digits(3871.0), 3900);
    }

    /// Frames as the window has them, without drawing. Returns how many until
    /// `done`.
    fn frames(
        p: &mut PatchMode,
        gpu: &GpuContext,
        loader: &mut Loader,
        mut done: impl FnMut(&PatchMode) -> bool,
    ) -> u32 {
        let start = Instant::now();
        for k in 0.. {
            if done(p) {
                return k;
            }
            assert!(start.elapsed().as_secs() < 60, "it never happened");
            p.follow_choice(gpu, loader);
            p.advance(gpu, 1.0 / 60.0);
            p.get_next_ready(gpu);
            cubecl::future::block_on(gpu.client.sync()).expect("sync");
        }
        unreachable!()
    }

    /// Another number of particles or density comes without a break: the old
    /// patch goes on until the new one is ready. Everything else changes in the
    /// running patch.
    #[test]
    fn a_new_patch_takes_over_and_the_rest_just_changes() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut plan = Plan::default();
        plan.choice.particles = 3_000;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut p = PatchMode::new(gpu, format, &plan).expect("a patch");
        let mut loader = Loader::default();
        let load = &mut loader;
        frames(&mut p, gpu, load, |p| p.patch.steps_done() == 5);

        p.choice.particles = 5_000;
        let mut last = p.time();
        frames(&mut p, gpu, load, |p| {
            let now = p.time();
            let new = p.patch.len() == 5_000;
            assert!(new || (p.patch.len() == 3_000 && now >= last), "a break");
            last = now;
            new
        });
        assert!(p.started.same_patch(&p.choice) && p.next.is_none());

        // Changes that need no new patch.
        let steps = p.patch.steps_done();
        (p.choice.hill, p.choice.bounce) = (0.6, 0.2);
        p.choice.gravity = false;
        frames(&mut p, gpu, load, |p| p.patch.gravity() == Gravity::Off);
        p.choice.gravity = true;
        frames(&mut p, gpu, load, |p| p.patch.gravity() != Gravity::Off);
        assert_eq!(
            (p.patch.setup().hill, p.patch.setup().restitution),
            (0.6, 0.2)
        );
        assert!(p.patch.steps_done() < steps + 10 && load.choice().is_none());

        // Changing one's mind stops it, by Escape or by going back.
        for stop in [true, false] {
            p.choice.density = 1.0;
            p.follow_choice(gpu, load);
            assert!(load.choice().is_some());
            match stop {
                true => p.stop = true,
                false => p.choice.density = 0.5,
            }
            p.follow_choice(gpu, load);
            assert!(load.choice().is_none() && p.next.is_none());
            assert_eq!((p.choice.density, p.patch.len()), (0.5, 5_000));
        }

        // Starting again gives another patch of the same kind.
        p.restart = true;
        let mut before = p.patch.steps_done();
        frames(&mut p, gpu, load, |p| {
            let now = p.patch.steps_done();
            let new = now < before;
            before = now;
            new
        });
        assert_eq!(p.patch.len(), 5_000);
    }

    /// Without room for it the mode does not open, and the program goes on.
    #[test]
    fn no_room_is_no_end() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        if gpu.free_memory(1).is_none() {
            return;
        }
        let mut plan = Plan::default();
        plan.choice.particles = 1_000_000_000;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let why = PatchMode::new(gpu, format, &plan).err().expect("no room");
        assert!(why.contains("too little free memory"), "{why}");
        plan.choice.particles = 3_000;
        assert!(PatchMode::new(gpu, format, &plan).is_ok());
    }

    /// What a dropped patch had counts as free when the list of numbers opens.
    /// That is found out once, and again the next time.
    #[test]
    fn the_list_knows_what_is_free() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut plan = Plan::default();
        plan.choice.particles = 3_000;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut p = PatchMode::new(gpu, format, &plan).expect("a patch");
        const HELD: u64 = 400 << 20;
        let held: Vec<_> = (0..4)
            .map(|_| gpu.client.create_from_slice(&vec![1; HELD as usize / 4]))
            .collect();
        cubecl::future::block_on(gpu.client.sync()).expect("sync");
        drop(held);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        // All of it: the list counts no further than it needs.
        let free = || gpu.free_memory(u64::MAX);
        let Some(before) = free() else {
            return;
        };
        p.find_room(gpu);
        assert_eq!(p.room, None);
        p.list_open = true;
        p.find_room(gpu);
        assert!(p.room.is_some(), "found out");
        // Other programs take and give some too.
        let after = free().expect("as before");
        assert!(after > before + HELD / 2, "{before} and then {after}");
        p.room = Some(5);
        p.find_room(gpu);
        assert_eq!(p.room, Some(5), "once is enough");
        p.list_open = false;
        p.find_room(gpu);
        assert_eq!(p.room, None);
    }

    /// One frame of `show` without a window: the texts in it and where they are.
    pub(super) fn texts(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut show: impl FnMut(&mut egui::Ui),
    ) -> Vec<(String, egui::Pos2)> {
        let size = egui::vec2(1600.0, 1000.0);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| show(ui));
        out.textures_delta.clear();
        let text = |c: &egui::epaint::ClippedShape| match &c.shape {
            egui::Shape::Text(t) => {
                let at = t.visual_bounding_rect().center();
                Some((t.galley.text().to_owned(), at))
            }
            _ => None,
        };
        out.shapes.iter().filter_map(text).collect()
    }

    /// With the panels closed there is still a name, what is not claimed, and the
    /// button that opens them. A recording has no words at all.
    #[test]
    fn closing_the_panels_leaves_a_way_back() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut plan = Plan::default();
        plan.choice.particles = 5_000;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut p = PatchMode::new(gpu, format, &plan).expect("a patch");
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let show = |p: &mut PatchMode, events: Vec<egui::Event>| {
            texts(&ctx, events, |ui| {
                p.ui(ui.ctx(), 60.0, None);
            })
        };
        p.key(&Key::Character("h".into()));
        show(&mut p, vec![]);
        let all = show(&mut p, vec![]);
        for part in ["Ring patch: 5,000 particles", HONEST, "Numbers"] {
            assert!(all.iter().any(|t| t.0 == part), "{part} in {all:?}");
        }
        assert_eq!(all.len(), 4);
        let click = |p: &mut PatchMode, name: &str| {
            let all = show(p, vec![]);
            let pos = all.iter().find(|t| t.0 == name).unwrap().1;
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            show(p, vec![egui::Event::PointerMoved(pos), button(true)]);
            show(p, vec![button(false)]);
            show(p, vec![]);
            show(p, vec![])
        };
        let means = |all: &[(String, egui::Pos2)]| all.iter().any(|t| t.0 == about(1.0));
        assert!(means(&click(&mut p, HONEST)) && !means(&click(&mut p, HONEST)));
        assert!(click(&mut p, "Numbers").len() > 20 && p.show_hud);
        (p.show_hud, p.bare) = (false, true);
        assert_eq!(show(&mut p, vec![]).len(), 0);
    }

    /// The panels say which gravity is on, that nothing is claimed, and what
    /// runs at full speed if this does not. The list says which numbers are
    /// slower or do not fit, and those cannot be picked.
    #[test]
    fn the_panels_say_what_goes_on() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut plan = Plan::default();
        plan.choice.particles = 30_000;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut p = PatchMode::new(gpu, format, &plan).expect("a patch");
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let says = |p: &mut PatchMode, what: &str| {
            let mut show = || {
                texts(&ctx, vec![], |ui| {
                    p.ui(ui.ctx(), 60.0, None);
                })
            };
            // The first frame finds out how large everything is.
            show();
            let all = show();
            assert!(all.iter().any(|t| t.0 == HONEST), "{all:?}");
            all.iter().any(|t| t.0.starts_with(what))
        };
        let size = p.started.size();
        p.patch.use_mesh(&gpu.client, None);
        assert!(says(&mut p, PAIRS) && !says(&mut p, MESH));
        let shape = Shape::fit(size, 30_000, MOST_HILL);
        p.patch.use_mesh(&gpu.client, Some(shape));
        assert!(says(&mut p, MESH) && !says(&mut p, PAIRS));
        assert!(!says(&mut p, "This is too much") && !says(&mut p, "Full speed"));

        // A card on which a step takes 14 ms.
        p.pace = Pace::new(&OnCard(&mut p.patch, &gpu.client), 14.0, 4.0);
        p.reached = 0.7;
        assert!(says(&mut p, "This is too much") && says(&mut p, "Full speed with 15,000"));
        p.patch.change(0.0, 0.5, PUSH);
        assert!(says(&mut p, NO_GRAVITY));

        // Room for a million particles, but not for two.
        let ctx = egui::Context::default();
        crate::hud::style(&ctx);
        let million = Choice {
            particles: 1_000_000,
            ..p.choice
        };
        p.room = Some(million.bytes() + 1);
        let click = |p: &mut PatchMode, name: &str| {
            let all = texts(&ctx, vec![], |ui| p.count_list(ui));
            let at = all.iter().rev().find(|(t, _)| t.starts_with(name));
            let pos = at.unwrap_or_else(|| panic!("{name} in {all:?}")).1;
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            for events in [
                vec![egui::Event::PointerMoved(pos)],
                vec![button(true)],
                vec![button(false)],
                vec![],
            ] {
                texts(&ctx, events, |ui| p.count_list(ui));
            }
            p.choice.particles
        };
        assert_eq!(click(&mut p, "30,000"), 30_000, "opens the list");
        assert!(p.list_open);
        assert_eq!(click(&mut p, "2 million  (too little memory)"), 30_000);
        assert_eq!(click(&mut p, "30,000"), 30_000, "opens it again");
        assert_eq!(click(&mut p, "250,000  (slower)"), 250_000);
    }
}
