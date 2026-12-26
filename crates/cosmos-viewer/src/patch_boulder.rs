//! The boulder in the ring patch, as the player has it (docs/BOULDER.md): put
//! into the ring, grabbed and flung, shown in slow motion at first, with the
//! view going along, thrown again or taken out. Its physics is in
//! `cosmos_gpu::patch::boulder`.
//!
//! While it is in the player's hand time stands still, and the boulder is only
//! drawn. It enters the ring when it is let go.
//!
//! Places and speeds are in particle radii and in radii a radian of the orbit,
//! as in the simulation. The view's lengths are [`UNIT`] times as large.

use super::*;
use crate::flick::Flick;
use crate::guides::project;
use crate::patch_draw::HEIGHT;
use cosmos_gpu::patch::boulder::{Boulder, Kept, Moves, PARTS_OF_STEP};
use cosmos_gpu::patch::scatter_start;
use cosmos_gpu::render::SharedAllocation;
use glam::{DVec2, DVec3, Mat4};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(super) const SIZES: Range = 5.0..=30.0;
/// How far a throw may go in and out. Along the orbit such a throw goes twice
/// as far, and at half this speed (research/notes/boulder.md).
pub(super) const LOOP: f64 = 300.0;
/// Radii a second on screen at normal speed, for a speed of 1.
const SHOWN: f64 = RATE * std::f64::consts::TAU / STEPS as f64;
/// The first seconds after a throw the boulder crosses at most about a quarter
/// of the view a second: this share of the view's distance, and at least so many
/// radii.
const SLOW: f64 = 0.3;
const LEAST: f64 = 40.0;
const SLOW_FOR: f64 = 3.0;
/// And then time takes so many seconds to run as fast as before.
const EASE: f64 = 1.0;
/// From low down nobody can tell the boulder's lane from the gaps between the
/// clumps. So between these moments, in seconds after a throw, the view rises to
/// this height, in radians, and moves back to so many of the boulder's radii.
const RISE: [f64; 2] = [1.0, 4.0];
const HIGH: f32 = 0.85;
const BACK: f32 = 18.0;
/// A hand slower than this share of the view's distance a second holds still.
const STILL: f64 = 0.1;
/// A pointer that moves by fewer pixels than this has only clicked.
const CLICK: f64 = 4.0;
/// So many of its radii away the view is at least, when the boulder is brought.
const CLOSE: f64 = 5.0;

const GOLD: Color32 = Color32::from_rgb(255, 214, 120);
const HELD: &str =
    "Let go while moving to throw it. Hold still, and it starts here as a small moon.";
const HELD_AGAIN: &str = "Let go while moving to throw it. Esc, and it goes on as before.";
const WAITING_FOR_HAND: &str = "Grab the boulder and fling it. Esc puts it away.";
const WAITING_AGAIN: &str = "Grab the boulder and fling it. Esc, and it goes on as before.";
const SLOWLY: &str = "The first hit is shown in slow motion.";

pub(super) enum Is {
    Away,
    InHand(Box<Held>),
    Loose(Loose),
}

/// The boulder outside the ring, while time stands still.
pub(super) struct Held {
    /// Its middle, seen from the middle of the patch that the view is in.
    at: DVec2,
    grip: Option<Grip>,
    /// The patch before it was taken in hand, and the boulder and the size chosen,
    /// if it was in the ring then.
    before: Kept,
    was: Option<(Loose, f64)>,
    /// What to throw again if this one is put back.
    again: Option<Again>,
}

/// The pointer has the boulder.
struct Grip {
    /// The boulder's path.
    flick: Flick,
    /// The point of the ball that goes with the pointer, from its middle. It stays
    /// at its height above the ring.
    point: DVec3,
    /// Where that point is on screen, from the pointer, in pixels.
    off: DVec2,
}

/// The left button is down on the boulder in the ring. It goes on until the
/// pointer moves.
struct Press {
    px: DVec2,
    /// The point of the ball under the pointer, from its middle.
    point: DVec3,
}

/// The boulder in the ring.
pub(super) struct Loose {
    /// Where it was when it was last seen, and the time then, in radians.
    seen: Boulder,
    at: f64,
    /// Seconds since it was let go, and how many radii it may cross in one of
    /// the first.
    since: f64,
    slow: f64,
    /// Share of the usual speed of time in the last frame.
    slowed: f64,
}

impl Loose {
    /// In no slow motion.
    fn calm(seen: Boulder, at: f64) -> Self {
        Self {
            seen,
            at,
            since: SLOW_FOR + EASE,
            slow: LEAST,
            slowed: 1.0,
        }
    }
}

/// What to go back to for another throw.
struct Again {
    before: Kept,
    at: DVec2,
    radius: f64,
    /// There is a boulder in it: the one thrown was taken from the ring.
    was_loose: bool,
}

pub(super) struct Player {
    pub is: Is,
    /// The size chosen, in particle radii.
    pub radius: f64,
    again: Option<Again>,
    press: Option<Press>,
    /// The view goes along.
    follows: bool,
    /// The view's height and distance at the throw, until the player changes one.
    from: Option<[f32; 2]>,
    /// Bring it, put it away, take it out of the ring, or throw it again, before
    /// the next frame.
    pub bring: bool,
    pub cancel: bool,
    pub take: bool,
    pub repeat: bool,
    /// A throw from the command line: size, speed and direction.
    pub script: Option<[f64; 3]>,
    /// The size of the last throw's loop, and when it was.
    spray: Option<(f64, f64)>,
    /// The boulder's place in the last picture is read back through it.
    look: Look,
}

/// So long a copy may take to come once the card is done.
const LATE: Duration = Duration::from_millis(5);

/// A buffer that the graphics card copies the boulder into with every frame.
struct Look {
    buffer: wgpu::Buffer,
    /// When the picture under way was, in radians.
    asked: Option<f64>,
    /// The copy is here, or never will be.
    here: Arc<AtomicBool>,
}

impl Look {
    const BYTES: u64 = 32;

    fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("boulder to read"),
                size: Self::BYTES,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            asked: None,
            here: Arc::default(),
        }
    }

    /// What was asked for in the last frame. The card is done with that.
    fn take(&mut self) -> Option<(f64, Boulder)> {
        let at = self.asked.take()?;
        // Another thread may be bringing it in this moment, and who gives the buffer back
        // meanwhile ends the program.
        let begun = Instant::now();
        while !self.here.load(Ordering::Acquire) && begun.elapsed() < LATE {
            std::hint::spin_loop();
        }
        let all = self.buffer.slice(..).get_mapped_range().ok().map(|all| {
            let words = all.as_chunks::<4>().0.iter();
            words.map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>()
        });
        self.buffer.unmap();
        Some((at, Boulder::read(&all?)))
    }
}

/// The speed of a throw by a hand that moves `hand` radii a second: as fast as
/// the hand, but at most [`LOOP`] in and out. A hand slower than `still` throws
/// nothing.
pub(super) fn throw(hand: DVec2, still: f64) -> [f64; 3] {
    if hand.length() < still {
        return [0.0; 3];
    }
    let v = hand / SHOWN;
    let far = v.x.hypot(2.0 * v.y);
    let v = v * (LOOP / far).min(1.0);
    [v.x, v.y, 0.0]
}

/// How much slower time runs so long after a throw, if at first the boulder may
/// cross `slow` radii a second and now goes `speed` radii.
fn slowed(since: f64, slow: f64, speed: f64) -> f64 {
    let least = (slow / speed.max(1e-9)).min(1.0);
    least.powf(((SLOW_FOR + EASE - since) / EASE).clamp(0.0, 1.0))
}

/// How the steps are divided when time runs `rate` times as fast as usual. None
/// is so long that the boulder goes too far in one of its moves. In slow motion,
/// shorter steps with fewer moves look smoother than long ones with many. But the
/// particles pull on each other in every step, however short. So steps are made
/// shorter only for a fast boulder, for at most one a frame, and if that `fits`.
fn divided(rate: f64, dt: f64, speed: f64, fits: impl Fn(Moves) -> bool) -> Moves {
    let mut moves = Moves::of(1, dt, speed);
    while moves.each > 1 && moves.shorter < PARTS_OF_STEP {
        let finer = Moves::of(2 * moves.shorter, dt, speed);
        if rate * f64::from(finer.shorter) > 1.0 + 1e-6 || !fits(finer) {
            break;
        }
        moves = finer;
    }
    moves
}

/// The line of sight through surface pixel `px`: from where, and the way.
fn sight(view_proj: Mat4, px: (f64, f64), size: (f32, f32)) -> (DVec3, DVec3) {
    let [a, b] = crate::camera::sight(view_proj, px, size);
    let unit = f64::from(UNIT);
    (a * unit, (b - a).normalize())
}

/// Of the images of `p` in a patch `size` wide, whose next one outward has slid
/// back by `shift`, the one nearest to `to`.
fn image_near(p: DVec2, to: DVec2, size: f64, shift: f64) -> DVec2 {
    let kx = ((to.x - p.x) / size).round();
    let y = p.y - kx * shift;
    DVec2::new(p.x + kx * size, y + ((to.y - y) / size).round() * size)
}

/// Throw one in a small patch that nobody sees, and drop both. After that the
/// graphics card has all the programs that a throw needs. Making them can take a
/// quarter of a second, which would stop the picture when the first one is thrown.
pub(super) fn rehearse(ctx: &GpuContext) -> Result<(), String> {
    const FEW: usize = 1000;
    let client = &ctx.client;
    let choice = Choice {
        particles: FEW,
        ..Choice::default()
    };
    let setup = choice.setup();
    let (pos, vel) = scatter_start(FEW, setup.size, setup.hill, 1);
    let patch = Patch::new(client, setup, &pos, &vel);
    let mut patch = patch.map_err(|e| e.to_string())?;
    let boulder = Boulder {
        pos: [0.0; 3],
        vel: [100.0, 0.0, 0.0],
        radius: 10.0,
    };
    let kept = patch.keep(client);
    patch.put_boulder(client, &boulder, 0);
    patch.step(client);
    patch.shown(client, 0.5 * patch.dt());
    patch.go_back(client, &kept);
    Ok(())
}

impl Player {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            is: Is::Away,
            radius: 20.0,
            again: None,
            press: None,
            follows: false,
            from: None,
            bring: false,
            cancel: false,
            take: false,
            repeat: false,
            script: None,
            spray: None,
            look: Look::new(device),
        }
    }

    /// Time stands still while it is in the player's hand.
    pub fn holds_time(&self) -> bool {
        matches!(self.is, Is::InHand(_))
    }

    /// There is another patch now.
    pub fn forget(&mut self) {
        self.is = Is::Away;
        self.again = None;
        self.press = None;
        self.follows = false;
        self.from = None;
        self.spray = None;
    }

    /// Where it would be now if nothing had touched it since it was last seen.
    fn place(&self, time: f64) -> Option<Boulder> {
        match &self.is {
            Is::Loose(l) => Some(l.seen.after(time - l.at)),
            _ => None,
        }
    }

    /// There is a throw to go back to.
    fn can_repeat(&self) -> bool {
        match &self.is {
            Is::InHand(held) => held.again.is_some(),
            _ => self.again.is_some(),
        }
    }
}

impl PatchMode {
    fn slide_now(&self) -> f64 {
        (1.5 * self.time()).rem_euclid(1.0) * self.patch.setup().size
    }

    /// The middle of the view on the plane, in radii.
    fn looks_at(&self) -> DVec2 {
        self.camera.goal.target.as_dvec3().truncate() * f64::from(UNIT)
    }

    /// End a step under way and show the patch as it is then. Less than a step.
    fn land(&mut self, ctx: &GpuContext) {
        self.patch.finish_step(&ctx.client);
        self.part = 0.0;
    }

    /// What the player asked for since the last frame.
    pub(super) fn boulder_wishes(&mut self, ctx: &GpuContext) {
        if let Some((at, seen)) = self.boulder.look.take()
            && let Is::Loose(l) = &mut self.boulder.is
        {
            (l.at, l.seen) = (at, seen);
        }
        if std::mem::take(&mut self.boulder.bring) {
            self.bring_boulder(ctx);
        }
        if std::mem::take(&mut self.boulder.cancel) {
            self.put_boulder_away(ctx);
        }
        if std::mem::take(&mut self.boulder.take) {
            self.land(ctx);
            self.patch.take_boulder();
            if let Is::InHand(held) = std::mem::replace(&mut self.boulder.is, Is::Away) {
                self.boulder.again = held.again;
            }
            self.boulder.press = None;
            self.boulder.follows = false;
        }
        if std::mem::take(&mut self.boulder.repeat) {
            self.throw_again(ctx);
        }
        if let Some([radius, speed, heading]) = self.boulder.script.take() {
            self.boulder.radius = radius;
            self.bring_boulder(ctx);
            let (s, c) = heading.to_radians().sin_cos();
            self.let_go(ctx, [speed * c, speed * s, 0.0]);
        }
    }

    /// Time stops, and the boulder is in the middle of the view. If it was in
    /// the ring, it is taken from there.
    fn bring_boulder(&mut self, ctx: &GpuContext) {
        if self.boulder.holds_time() {
            return;
        }
        let at = self.look_at_ring();
        self.take_in_hand(ctx, at);
    }

    /// The place in the ring that the middle of the view shows. If that is much
    /// nearer or further away than what the view turns about, or if there is none,
    /// the view moves to where the ring is. It keeps away from the boulder that
    /// will be there.
    fn look_at_ring(&mut self) -> DVec2 {
        let unit = f64::from(UNIT);
        let close = (CLOSE * self.boulder_radius() / unit) as f32;
        let goal = &mut self.camera.goal;
        goal.distance = goal.distance.max(close);
        let eye = goal.eye().as_dvec3() * unit;
        let to = goal.target.as_dvec3() * unit - eye;
        let part = -eye.z / to.z;
        if (0.7..=3.0).contains(&part) {
            return (eye + to * part).truncate();
        }
        goal.target.z = 0.0;
        self.looks_at()
    }

    fn take_in_hand(&mut self, ctx: &GpuContext, at: DVec2) {
        self.land(ctx);
        let before = self.patch.keep(&ctx.client);
        self.patch.take_boulder();
        self.boulder.press = None;
        let was = match std::mem::replace(&mut self.boulder.is, Is::Away) {
            Is::Loose(l) => Some((l, self.boulder.radius)),
            _ => None,
        };
        self.boulder.is = Is::InHand(Box::new(Held {
            at,
            grip: None,
            before,
            was,
            again: self.boulder.again.take(),
        }));
    }

    fn throw_again(&mut self, ctx: &GpuContext) {
        let again = match &mut self.boulder.is {
            Is::InHand(held) => held.again.take(),
            _ => self.boulder.again.take(),
        };
        let Some(again) = again else { return };
        self.land(ctx);
        self.patch.go_back(&ctx.client, &again.before);
        let seen = self.patch.boulder(&ctx.client);
        let was = seen.filter(|_| again.was_loose);
        let was = was.map(|b| (Loose::calm(b, self.time()), b.radius));
        self.patch.take_boulder();
        self.boulder.press = None;
        self.boulder.radius = again.radius;
        self.boulder.is = Is::InHand(Box::new(Held {
            at: again.at,
            grip: None,
            before: again.before,
            was,
            again: None,
        }));
        let unit = f64::from(UNIT);
        let to = (again.at / unit).as_vec2().extend(0.0);
        (self.camera.goal.target, self.camera.now.target) = (to, to);
        if let Some([pitch, distance]) = self.boulder.from.take() {
            (self.camera.goal.pitch, self.camera.goal.distance) = (pitch, distance);
        }
        self.look_at_ring();
        self.boulder.follows = false;
    }

    /// Put it back where it was, or away.
    fn put_boulder_away(&mut self, ctx: &GpuContext) {
        if !self.boulder.holds_time() {
            return;
        }
        let Is::InHand(held) = std::mem::replace(&mut self.boulder.is, Is::Away) else {
            return;
        };
        self.boulder.again = held.again;
        if let Some((was, radius)) = held.was {
            self.patch.go_back(&ctx.client, &held.before);
            let seen = self.patch.boulder(&ctx.client);
            self.boulder.radius = radius;
            self.boulder.is = Is::Loose(Loose {
                seen: seen.expect("it was there"),
                at: self.time(),
                ..was
            });
        }
    }

    /// The boulder enters the ring with the speed `vel`.
    fn let_go(&mut self, ctx: &GpuContext, vel: [f64; 3]) {
        if !self.boulder.holds_time() {
            return;
        }
        let Is::InHand(held) = std::mem::replace(&mut self.boulder.is, Is::Away) else {
            return;
        };
        let b = Boulder {
            pos: [held.at.x, held.at.y, 0.0],
            vel,
            radius: self.boulder_radius(),
        };
        // The same throw from the same moment gives the same.
        let seed = self.patch.steps_done() as u32;
        self.patch.put_boulder(&ctx.client, &b, seed);
        self.boulder.again = Some(Again {
            before: held.before,
            at: held.at,
            radius: self.boulder.radius,
            was_loose: held.was.is_some(),
        });
        self.boulder.is = Is::Loose(Loose {
            seen: b,
            at: self.time(),
            since: 0.0,
            slow: (SLOW * f64::from(self.camera.goal.distance * UNIT)).max(LEAST),
            slowed: 1.0,
        });
        let goal = &self.camera.goal;
        self.boulder.follows = b.speed() > 0.0;
        self.boulder.from = (b.speed() > 0.0).then_some([goal.pitch, goal.distance]);
        self.boulder.spray = Some((b.reach(), self.time()));
        self.paused = false;
        self.part = 0.0;
        self.divide_steps(self.choice.speed);
    }

    /// The size chosen, or the largest that fits into a small patch.
    fn boulder_radius(&self) -> f64 {
        self.boulder.radius.min(0.4 * self.patch.setup().size)
    }

    /// How fast time runs in this frame, of the speed chosen. Sees to it that
    /// steps are short enough.
    pub(super) fn boulder_pace(&mut self, real_dt: f64) -> f64 {
        let chosen = self.choice.speed;
        let time = self.time();
        let Some(now) = self.boulder.place(time) else {
            return 1.0;
        };
        let Is::Loose(l) = &mut self.boulder.is else {
            return 1.0;
        };
        l.since += real_dt;
        l.slowed = slowed(l.since, l.slow, now.speed() * SHOWN * chosen);
        let share = l.slowed;
        self.raise_view();
        self.divide_steps(chosen * share);
        share
    }

    /// How long a step takes on this card if the boulder moves so often in it.
    fn step_ms_with(&self, each: u32) -> f64 {
        let sum = |costs: Vec<f64>| costs.iter().sum::<f64>();
        let share = sum(self.patch.costs_with(each)) / sum(self.patch.costs());
        share * self.pace.step_ms()
    }

    /// Divide the next steps for a time that runs `rate` times as fast as usual.
    fn divide_steps(&mut self, rate: f64) {
        let Some(now) = self.boulder.place(self.time()) else {
            return;
        };
        let old = self.patch.moves();
        let fits = |m: Moves| {
            // Some reserve before it changes to that, or it would go to and fro.
            let reserve = if m.shorter > old.shorter { 1.2 } else { 1.0 };
            let ms = rate * f64::from(m.shorter) * self.step_ms_with(m.each);
            self.pace.keeps_up(reserve * ms)
        };
        let mut moves = divided(rate, self.patch.dt(), now.speed(), fits);
        // A shorter step from here on may end before the moment shown.
        if self.part * f64::from(moves.shorter) / f64::from(old.shorter) >= 1.0 {
            moves = Moves::of(old.shorter, self.patch.dt(), now.speed());
        }
        let stride = self.patch.stride();
        self.patch.divide(moves);
        self.part *= stride / self.patch.stride();
    }

    /// The view goes along with the boulder. Returns whether it does; if not, it
    /// goes along with the ring.
    pub(super) fn follow_boulder(&mut self, before: f64) -> bool {
        if !self.boulder.follows {
            return false;
        }
        let (Some(was), Some(now)) = (self.boulder.place(before), self.boulder.place(self.time()))
        else {
            return false;
        };
        let (size, shift) = (self.patch.setup().size, self.slide_now());
        let flat = |b: &Boulder| DVec2::new(b.pos[0], b.pos[1]);
        let to = image_near(flat(&now), self.looks_at(), size, shift);
        let unit = f64::from(UNIT);
        let step = ((flat(&now) - flat(&was)) / unit).as_vec2().extend(0.0);
        self.camera.now.target += step;
        self.camera.goal.target = (to / unit).as_vec2().extend(0.0);
        true
    }

    /// The view rises after a throw, unless it is high already.
    fn raise_view(&mut self) {
        let (Some([pitch, distance]), Is::Loose(l)) = (self.boulder.from, &self.boulder.is) else {
            return;
        };
        // Once it is there, the player has it.
        if l.since > RISE[1] + 0.1 {
            return;
        }
        let t = ((l.since - RISE[0]) / (RISE[1] - RISE[0])).clamp(0.0, 1.0) as f32;
        let part = t * t * (3.0 - 2.0 * t);
        let high = pitch.abs().max(HIGH).copysign(pitch);
        let back = distance.max(BACK * l.seen.radius as f32 / UNIT);
        let goal = &mut self.camera.goal;
        goal.pitch = pitch + (high - pitch) * part;
        goal.distance = distance * (back / distance).powf(part);
    }

    /// The player turned the view or changed its distance.
    pub(super) fn keep_view(&mut self) {
        self.boulder.from = None;
    }

    /// How far from the plane there may be ice to draw.
    pub(super) fn boulder_spray(&self) -> f32 {
        let highest = match self.boulder.spray {
            // It flies up to 0.9 of the throw's speed high at first, and falls
            // back into the ring twice an orbit.
            Some((speed, since)) => {
                let orbits = (self.time() - since) / std::f64::consts::TAU;
                0.9 * speed * (1.5 - 0.5 * orbits).clamp(0.0, 1.0)
            }
            None => 0.0,
        };
        HEIGHT.max(highest as f32)
    }

    /// The boulder that is only drawn, with its middle in the middle patch.
    pub(super) fn boulder_in_hand(&self) -> Option<Boulder> {
        let Is::InHand(held) = &self.boulder.is else {
            return None;
        };
        let (size, shift) = (self.patch.setup().size, self.slide_now());
        let at = image_near(held.at, DVec2::ZERO, size, shift);
        Some(Boulder {
            pos: [at.x, at.y, 0.0],
            vel: [0.0; 3],
            radius: self.boulder_radius(),
        })
    }

    /// Ask for the boulder's place in this picture.
    pub(super) fn look_at_boulder(
        &mut self,
        ctx: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        shown: &Shown,
    ) {
        let (Some(b), Is::Loose(_)) = (&shown.boulder, &self.boulder.is) else {
            return;
        };
        let from = SharedAllocation::of_handle(ctx, &b.ball);
        let to = &self.boulder.look.buffer;
        enc.copy_buffer_to_buffer(from.buffer(), from.offset(), to, 0, Look::BYTES);
        self.boulder.look.asked = Some(self.time());
    }

    /// After this frame was submitted.
    pub(super) fn boulder_submitted(&mut self) {
        if self.boulder.look.asked.is_some() {
            let look = &self.boulder.look;
            look.here.store(false, Ordering::Release);
            let here = Arc::clone(&look.here);
            // If this fails, so does reading it.
            let done = move |_| here.store(true, Ordering::Release);
            look.buffer.slice(..).map_async(wgpu::MapMode::Read, done);
        }
    }

    /// The boulder's copy in the ring whose middle is shown nearest to surface
    /// pixel `px`, of those that `take` accepts. It gets the middle of each, and
    /// the line of sight.
    fn copy_at<T>(
        &self,
        middle: DVec2,
        px: DVec2,
        size: (f32, f32),
        take: impl Fn(DVec3, DVec3, DVec3) -> Option<(f64, T)>,
    ) -> Option<(DVec2, T)> {
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let (from, dir) = sight(vp, px.into(), size);
        let (wide, shift) = (self.patch.setup().size, self.slide_now());
        let near = image_near(middle, self.looks_at(), wide, shift);
        let copies = (-2..=2).flat_map(|kx| (-2..=2).map(move |ky| (f64::from(kx), f64::from(ky))));
        let copies = copies.map(|(kx, ky)| near + DVec2::new(kx * wide, ky * wide - kx * shift));
        let good = copies.filter_map(|at| Some((at, take(at.extend(0.0), from, dir)?)));
        let first = good.min_by(|a, b| a.1.0.total_cmp(&b.1.0));
        first.map(|(at, (_, found))| (at, found))
    }

    /// The boulder under surface pixel `px`, if there is one: its middle, and the
    /// point of it that is seen there, from the middle.
    fn under(&self, px: DVec2, size: (f32, f32)) -> Option<(DVec2, DVec3)> {
        let (middle, r) = match &self.boulder.is {
            Is::Away => return None,
            Is::InHand(held) => (held.at.extend(0.0), self.boulder_radius()),
            Is::Loose(_) => {
                let b = self.boulder.place(self.time())?;
                (DVec3::from(b.pos), b.radius)
            }
        };
        // The nearest of its copies is in front of the others.
        self.copy_at(middle.truncate(), px, size, |at, from, dir| {
            let to = at + DVec3::Z * middle.z - from;
            let along = to.dot(dir);
            let miss = to.length_squared() - along * along;
            let away = along - (r * r - miss).max(0.0).sqrt();
            (along > 0.0 && miss < r * r).then(|| (away, dir * away - to))
        })
    }

    /// The surface pixel that shows a point, in radii.
    fn pixel_of(&self, p: DVec3, size: (f32, f32)) -> Option<DVec2> {
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let q = vp.as_dmat4() * (p / f64::from(UNIT)).extend(1.0);
        let at = DVec2::new(0.5 + 0.5 * q.x / q.w, 0.5 - 0.5 * q.y / q.w);
        (q.w > 0.0).then_some(at * DVec2::new(size.0.into(), size.1.into()))
    }

    /// The left button went down at surface pixel `px` of a window of this size.
    /// If the boulder is there, the pointer takes hold of it, `now` in seconds.
    /// One in the ring goes on until the pointer moves.
    pub(super) fn grab(&mut self, px: (f64, f64), size: (f32, f32), now: f64) -> bool {
        let px = DVec2::from(px);
        let Some((at, point)) = self.under(px, size) else {
            return false;
        };
        match &mut self.boulder.is {
            Is::InHand(held) => {
                held.at = at;
                self.take_hold(px, size, point, now);
            }
            _ => self.boulder.press = Some(Press { px, point }),
        }
        true
    }

    /// The pointer has the boulder from now on, at this point of it.
    fn take_hold(&mut self, px: DVec2, size: (f32, f32), point: DVec3, now: f64) {
        // Seen from about its own height, a level plane is nearly a line. Then the
        // boulder's middle goes with the pointer.
        let up = f64::from(self.camera.eye().z * UNIT);
        let level = point.z * up.signum() > 0.6 * up.abs();
        let point = if level { DVec3::ZERO } else { point };
        let Is::InHand(held) = &self.boulder.is else {
            return;
        };
        let at = held.at;
        let shown = self.pixel_of(at.extend(0.0) + point, size).unwrap_or(px);
        let mut flick = Flick::default();
        flick.add(now, at.into());
        if let Is::InHand(held) = &mut self.boulder.is {
            let off = shown - px;
            held.grip = Some(Grip { flick, point, off });
        }
    }

    pub(super) fn has_grip(&self) -> bool {
        matches!(&self.boulder.is, Is::InHand(h) if h.grip.is_some())
    }

    /// The left button is down on the boulder.
    pub(super) fn is_pressed(&self) -> bool {
        self.has_grip() || self.boulder.press.is_some()
    }

    /// The pointer moved while the left button is down on the boulder.
    pub(super) fn carry(&mut self, ctx: &GpuContext, px: (f64, f64), size: (f32, f32), now: f64) {
        let px = DVec2::from(px);
        if let Some(press) = &self.boulder.press {
            if px.distance(press.px) < CLICK {
                return;
            }
            // Out of the ring with it, from where it is by now.
            let (point, time) = (press.point, self.time());
            let Some(b) = self.boulder.place(time) else {
                return;
            };
            let middle = DVec2::new(b.pos[0], b.pos[1]);
            let near = self.copy_at(middle, px, size, |at, _, _| {
                Some((self.pixel_of(at, size)?.distance(px), ()))
            });
            self.take_in_hand(ctx, near.map_or(middle, |n| n.0));
            self.take_hold(px, size, point, now);
        }
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let far = 20.0 * f64::from(self.camera.now.distance) * f64::from(UNIT);
        let middle = self.looks_at();
        let Is::InHand(held) = &mut self.boulder.is else {
            return;
        };
        let Some(grip) = held.grip.as_mut() else {
            return;
        };
        let (from, dir) = sight(vp, (px + grip.off).into(), size);
        let part = (grip.point.z - from.z) / dir.z;
        let at = (from + dir * part - grip.point).truncate();
        // Towards the horizon a pixel is miles.
        if part > 0.0 && at.distance(middle) < far {
            held.at = at;
            grip.flick.add(now, at.into());
        }
    }

    /// The throw that letting go now would be.
    fn throw_now(&self, now: f64) -> Option<[f64; 3]> {
        let Is::InHand(held) = &self.boulder.is else {
            return None;
        };
        let grip = held.grip.as_ref()?;
        let still = STILL * f64::from(self.camera.now.distance) * f64::from(UNIT);
        let hand = DVec2::from(grip.flick.velocity(now));
        Some(throw(hand, still))
    }

    /// The left button went up. A click on the boulder in the ring does nothing.
    pub(super) fn open_hand(&mut self, ctx: &GpuContext, now: f64) {
        self.boulder.press = None;
        if let Some(vel) = self.throw_now(now) {
            self.let_go(ctx, vel);
        }
    }

    /// The window lost the pointer: nothing is thrown.
    pub(super) fn drop_grip(&mut self) {
        self.boulder.press = None;
        if let Is::InHand(held) = &mut self.boulder.is {
            held.grip = None;
        }
    }

    /// The view was moved by hand.
    pub(super) fn leave_boulder(&mut self) {
        self.boulder.follows = false;
        self.keep_view();
    }

    /// Lines and words over the picture.
    pub(super) fn boulder_overlay(&self, ctx: &egui::Context) {
        let rect = ctx.content_rect();
        let ppp = ctx.pixels_per_point();
        let size = (rect.width() * ppp, rect.height() * ppp);
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let unit = f64::from(UNIT);
        let on_screen = |p: DVec2| {
            let p = (p / unit).as_vec2();
            project(vp, p.x, p.y, size, ppp)
        };
        let say = |text: &str| {
            egui::Area::new(egui::Id::unique("patch boulder"))
                .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -MARGIN - 62.0])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_black_alpha(215))
                        .corner_radius(4)
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            let text = RichText::new(text).color(GOLD);
                            ui.add(egui::Label::new(text).extend());
                        });
                });
        };
        match &self.boulder.is {
            Is::Away => {}
            Is::Loose(l) => {
                if l.slowed < 0.9 && !self.paused {
                    say(SLOWLY);
                }
            }
            Is::InHand(held) => {
                let vel = self.throw_now(crate::flick_time()).unwrap_or([0.0; 3]);
                let b = Boulder {
                    pos: [held.at.x, held.at.y, 0.0],
                    vel,
                    radius: self.boulder_radius(),
                };
                if b.speed() == 0.0 {
                    say(match (held.grip.is_some(), held.was.is_some()) {
                        (true, false) => HELD,
                        (true, true) => HELD_AGAIN,
                        (false, false) => WAITING_FOR_HAND,
                        (false, true) => WAITING_AGAIN,
                    });
                    return;
                }
                say(&speed_text(b.speed(), self.choice.hill));
                let p = ctx.layer_painter(egui::LayerId::background());
                // An eighth of an orbit, a second at normal speed.
                let way: Vec<_> = (0..=60)
                    .map(|k| b.after(std::f64::consts::FRAC_PI_4 * f64::from(k) / 60.0))
                    .map(|b| DVec2::new(b.pos[0], b.pos[1]))
                    .filter(|p| p.distance(held.at) > b.radius)
                    .map_while(on_screen)
                    .collect();
                for (k, two) in way.windows(2).enumerate() {
                    if k % 2 == 0 {
                        p.line_segment([two[0], two[1]], egui::Stroke::new(3.0, GOLD));
                    }
                }
                if let [.., a, b] = way[..] {
                    let along = (b - a).normalized();
                    let across = along.rot90();
                    let tip = [b + along * 14.0, b + across * 7.0, b - across * 7.0];
                    let none = egui::Stroke::NONE;
                    p.add(egui::Shape::convex_polygon(tip.to_vec(), GOLD, none));
                }
            }
        }
    }

    /// Its part of the panel.
    pub(super) fn boulder_controls(&mut self, ui: &mut egui::Ui) {
        let note = |ui: &mut egui::Ui, text: &str| {
            ui.label(RichText::new(text).color(DIM).small());
        };
        let there = !matches!(self.boulder.is, Is::Away);
        ui.horizontal(|ui| {
            let text = if there { "Boulder here" } else { "Boulder" };
            if ui.button(text).clicked() {
                self.boulder.bring = true;
            }
            let again = self.boulder.can_repeat();
            let again = ui.add_enabled(again, egui::Button::new("Throw again"));
            if again.clicked() {
                self.boulder.repeat = true;
            }
            if ui
                .add_enabled(there, egui::Button::new("Take it out"))
                .clicked()
            {
                self.boulder.take = true;
            }
        });
        // One in the ring keeps its size.
        let free = !matches!(self.boulder.is, Is::Loose(_));
        let slider = egui::Slider::new(&mut self.boulder.radius, SIZES)
            .max_decimals(0)
            .text("× a particle's size");
        ui.add_enabled(free, slider);
        note(
            ui,
            "B puts it into the ring where you look. Grab it and fling it. Invented: it is a \
             smooth ball of the same ice that never breaks, turns or sticks, particles in its \
             place are moved elsewhere, and every copy of the patch gets one.",
        );
    }

    /// The share of the chosen speed at which time runs just after a throw.
    pub(super) fn slow_motion(&self) -> f64 {
        match &self.boulder.is {
            Is::Loose(l) => l.slowed,
            _ => 1.0,
        }
    }

    /// Time runs slower than asked for only because of the boulder: with steps of
    /// the usual length and one move in each, the card would keep up.
    pub(super) fn boulder_slows(&self) -> bool {
        let rate = self.choice.speed * self.slow_motion();
        let calm = self.pace.keeps_up(rate * self.step_ms_with(1));
        let divided = self.patch.moves() != Moves::default();
        matches!(self.boulder.is, Is::Loose(_)) && divided && calm
    }
}

/// A speed as the simulation has it, and what it would be near Saturn with
/// particles of 1 m radius.
fn speed_text(speed: f64, hill: f64) -> String {
    let rate = std::f64::consts::TAU / (3600.0 * orbit_hours(saturn_km(hill)));
    let cm = 100.0 * speed * rate;
    format!("Speed {speed:.0}: with particles 2 m wide, {cm:.1} cm a second")
}

#[cfg(test)]
#[path = "patch_boulder_tests.rs"]
mod tests;
