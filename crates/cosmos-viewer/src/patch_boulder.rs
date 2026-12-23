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
use crate::camera::ring_plane;
use crate::flick::Flick;
use crate::guides::project;
use crate::patch_draw::HEIGHT;
use cosmos_gpu::patch::boulder::{Boulder, Kept, Moves, PARTS_OF_STEP};
use cosmos_gpu::patch::scatter_start;
use cosmos_gpu::render::SharedAllocation;
use glam::{DVec2, DVec3, Mat4};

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

const GOLD: Color32 = Color32::from_rgb(255, 214, 120);
const HELD: &str =
    "Let go while moving to throw it. Hold still, and it starts here as a small moon.";
const WAITING_FOR_HAND: &str = "Grab the boulder and fling it. Esc puts it away.";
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
    /// The pointer has it: its path, and where the boulder is from there.
    grip: Option<(Flick, DVec2)>,
    /// The patch before it was taken in hand.
    before: Kept,
    /// It was in the ring then.
    was_loose: bool,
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

/// What to go back to for another throw.
struct Again {
    before: Kept,
    at: DVec2,
    radius: f64,
}

pub(super) struct Player {
    pub is: Is,
    /// The size chosen, in particle radii.
    pub radius: f64,
    again: Option<Again>,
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
    /// Throws so far. Decides where particles in its way go.
    throws: u32,
    /// The size of the last throw's loop, and when it was.
    spray: Option<(f64, f64)>,
    /// The boulder's place in the last picture is read back through it.
    look: Look,
}

/// A buffer that the graphics card copies the boulder into with every frame.
struct Look {
    buffer: wgpu::Buffer,
    /// When the picture under way was, in radians.
    asked: Option<f64>,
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
        }
    }

    /// What was asked for in the last frame. The card is done with that.
    fn take(&mut self) -> Option<(f64, Boulder)> {
        let at = self.asked.take()?;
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

/// How the steps are divided when time runs `rate` times as fast as usual: no
/// more than one step a frame, and none so long that the boulder goes too far
/// in one of its moves.
fn divided(rate: f64, dt: f64, speed: f64) -> Moves {
    let mut shorter = 1;
    while shorter < PARTS_OF_STEP && rate * f64::from(2 * shorter) <= 1.0 + 1e-6 {
        shorter *= 2;
    }
    Moves::of(shorter, dt, speed)
}

/// The line of sight through surface pixel `px`: from where, and the way.
fn sight(view_proj: Mat4, px: (f64, f64), size: (f32, f32)) -> (DVec3, DVec3) {
    let inv = view_proj.as_dmat4().inverse();
    let x = 2.0 * px.0 / f64::from(size.0) - 1.0;
    let y = 1.0 - 2.0 * px.1 / f64::from(size.1);
    let a = inv.project_point3(DVec3::new(x, y, 0.0));
    let b = inv.project_point3(DVec3::new(x, y, 1.0));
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
            follows: false,
            from: None,
            bring: false,
            cancel: false,
            take: false,
            repeat: false,
            script: None,
            throws: 0,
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
            self.boulder.is = Is::Away;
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
        let at = self.looks_at();
        self.take_in_hand(ctx, at);
    }

    fn take_in_hand(&mut self, ctx: &GpuContext, at: DVec2) {
        self.land(ctx);
        let was_loose = matches!(self.boulder.is, Is::Loose(_));
        // Two copies of a large patch may not fit.
        self.boulder.again = None;
        let before = self.patch.keep(&ctx.client);
        self.patch.take_boulder();
        self.boulder.is = Is::InHand(Box::new(Held {
            at,
            grip: None,
            before,
            was_loose,
        }));
    }

    fn throw_again(&mut self, ctx: &GpuContext) {
        let Some(again) = self.boulder.again.take() else {
            return;
        };
        self.land(ctx);
        self.patch.go_back(&ctx.client, &again.before);
        self.patch.take_boulder();
        self.boulder.radius = again.radius;
        self.boulder.is = Is::InHand(Box::new(Held {
            at: again.at,
            grip: None,
            before: again.before,
            was_loose: false,
        }));
        let unit = f64::from(UNIT);
        let to = (again.at / unit).as_vec2().extend(0.0);
        (self.camera.goal.target, self.camera.now.target) = (to, to);
        if let Some([pitch, distance]) = self.boulder.from.take() {
            (self.camera.goal.pitch, self.camera.goal.distance) = (pitch, distance);
        }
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
        if held.was_loose {
            self.patch.go_back(&ctx.client, &held.before);
            let seen = self.patch.boulder(&ctx.client);
            self.boulder.is = Is::Loose(Loose {
                seen: seen.expect("it was there"),
                at: self.time(),
                since: SLOW_FOR + EASE,
                slow: LEAST,
                slowed: 1.0,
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
        self.boulder.throws += 1;
        let seed = self.boulder.throws;
        self.patch.put_boulder(&ctx.client, &b, seed);
        self.boulder.again = Some(Again {
            before: held.before,
            at: held.at,
            radius: self.boulder.radius,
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

    /// Divide the next steps for a time that runs `rate` times as fast as usual.
    fn divide_steps(&mut self, rate: f64) {
        let Some(now) = self.boulder.place(self.time()) else {
            return;
        };
        let mut moves = divided(rate, self.patch.dt(), now.speed());
        // A shorter step from here on may end before the moment shown.
        let old = self.patch.moves();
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
            // If this fails, so does reading it.
            let all = self.boulder.look.buffer.slice(..);
            all.map_async(wgpu::MapMode::Read, |_| {});
        }
    }

    /// The left button went down at surface pixel `px` of a window of this size:
    /// grab the boulder if it is there. `now` is in seconds.
    pub(super) fn grab(
        &mut self,
        ctx: &GpuContext,
        px: (f64, f64),
        size: (f32, f32),
        now: f64,
    ) -> bool {
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let middle = match &self.boulder.is {
            Is::Away => return false,
            Is::InHand(held) => held.at.extend(0.0),
            Is::Loose(_) => {
                let Some(b) = self.boulder.place(self.time()) else {
                    return false;
                };
                DVec3::from(b.pos)
            }
        };
        let (from, dir) = sight(vp, px, size);
        let (wide, shift) = (self.patch.setup().size, self.slide_now());
        let r = self.boulder_radius();
        // Its copies near the view can be grabbed too. The nearest counts.
        let near = image_near(middle.truncate(), self.looks_at(), wide, shift);
        let mut found: Option<(f64, DVec2)> = None;
        for kx in -2..=2 {
            for ky in -2..=2 {
                let (kx, ky) = (f64::from(kx), f64::from(ky));
                let at = near + DVec2::new(kx * wide, ky * wide - kx * shift);
                let to = at.extend(middle.z) - from;
                let along = to.dot(dir);
                let miss = to.length_squared() - along * along;
                if along > 0.0 && miss < r * r && found.is_none_or(|f| along < f.0) {
                    found = Some((along, at));
                }
            }
        }
        let Some((_, at)) = found else { return false };
        if let Is::Loose(_) = self.boulder.is {
            self.take_in_hand(ctx, at);
        }
        let unit = f64::from(UNIT);
        let Is::InHand(held) = &mut self.boulder.is else {
            return false;
        };
        held.at = at;
        let hand = ring_plane(vp, px, size).map(|p| DVec2::from(p) * unit);
        let mut flick = Flick::default();
        flick.add(now, at.into());
        // From above the horizon it hangs on the pointer as it is.
        held.grip = Some((flick, hand.map_or(DVec2::ZERO, |h| at - h)));
        true
    }

    pub(super) fn has_grip(&self) -> bool {
        matches!(&self.boulder.is, Is::InHand(h) if h.grip.is_some())
    }

    /// The pointer moved while it has the boulder.
    pub(super) fn carry(&mut self, px: (f64, f64), size: (f32, f32), now: f64) {
        let (vp, ..) = self.camera.matrices(size.0 / size.1);
        let far = 20.0 * f64::from(self.camera.now.distance) * f64::from(UNIT);
        let middle = self.looks_at();
        let Is::InHand(held) = &mut self.boulder.is else {
            return;
        };
        let Some((flick, off)) = held.grip.as_mut() else {
            return;
        };
        let Some(p) = ring_plane(vp, px, size) else {
            return;
        };
        let at = DVec2::from(p) * f64::from(UNIT) + *off;
        // Towards the horizon a pixel is miles.
        if at.distance(middle) < far {
            held.at = at;
            flick.add(now, at.into());
        }
    }

    /// The throw that letting go now would be.
    fn throw_now(&self, now: f64) -> Option<[f64; 3]> {
        let Is::InHand(held) = &self.boulder.is else {
            return None;
        };
        let (flick, _) = held.grip.as_ref()?;
        let still = STILL * f64::from(self.camera.now.distance) * f64::from(UNIT);
        let hand = DVec2::from(flick.velocity(now));
        Some(throw(hand, still))
    }

    /// The left button went up.
    pub(super) fn open_hand(&mut self, ctx: &GpuContext, now: f64) {
        if let Some(vel) = self.throw_now(now) {
            self.let_go(ctx, vel);
        }
    }

    /// The window lost the pointer: nothing is thrown.
    pub(super) fn drop_grip(&mut self) {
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
                    say(if held.grip.is_some() {
                        HELD
                    } else {
                        WAITING_FOR_HAND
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
            let again = self.boulder.again.is_some();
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

    /// Time runs slower than asked for only because of the boulder: with one move
    /// in each step the card would keep up.
    pub(super) fn boulder_slows(&self) -> bool {
        let sum = |costs: Vec<f64>| costs.iter().sum::<f64>();
        let less = sum(self.patch.costs_with(1)) / sum(self.patch.costs());
        let calm = self.pace.keeps_up(less * self.pace.step_ms());
        matches!(self.boulder.is, Is::Loose(_)) && self.patch.moves().each > 1 && calm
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
