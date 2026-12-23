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
use cosmos_gpu::patch::Shown;
use cosmos_gpu::patch::boulder::{Boulder, Kept, Moves, PARTS_OF_STEP};
use cosmos_gpu::render::SharedAllocation;
use glam::{DVec2, DVec3, Mat4};

pub(super) const SIZES: Range = 5.0..=30.0;
/// How far a throw may go in and out. Along the orbit such a throw goes twice
/// as far, and at half this speed (research/notes/boulder.md).
pub(super) const LOOP: f64 = 300.0;
/// Radii a second on screen at normal speed, for a speed of 1.
const SHOWN: f64 = RATE * std::f64::consts::TAU / STEPS as f64;
/// The first seconds after a throw the boulder crosses at most this many radii
/// a second, about a quarter of the usual view.
const SLOW: f64 = 60.0;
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
    InHand(Held),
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
    /// Seconds since it was let go.
    since: f64,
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
    /// The graphics card has all programs that a throw needs.
    rehearsed: bool,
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

/// How much slower time runs so long after a throw, for a boulder this fast and
/// the speed of time that the player chose.
fn slowed(since: f64, speed: f64, chosen: f64) -> f64 {
    let least = (SLOW / (speed * SHOWN * chosen).max(1e-9)).min(1.0);
    least.powf(((SLOW_FOR + EASE - since) / EASE).clamp(0.0, 1.0))
}

/// How the steps are divided when time runs `rate` times as fast as usual: no
/// more than one step a frame, and none so long that the boulder goes too far
/// in it. `meshed`: with gravity on a mesh, an even number of moves saves a
/// sort.
fn divided(rate: f64, dt: f64, speed: f64, meshed: bool) -> Moves {
    let mut shorter = 1;
    while shorter < PARTS_OF_STEP && rate * f64::from(2 * shorter) <= 1.0 + 1e-6 {
        shorter *= 2;
    }
    let mut moves = Moves::of(shorter, dt, speed);
    if meshed && moves.each > 1 {
        moves.each += moves.each % 2;
    }
    moves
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

impl Player {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            is: Is::Away,
            radius: 20.0,
            again: None,
            follows: false,
            from: None,
            rehearsed: false,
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
        if !std::mem::replace(&mut self.boulder.rehearsed, true) {
            // Nothing moves now, so nobody sees the picture wait for this.
            let b = Boulder {
                pos: [0.0; 3],
                vel: [0.0; 3],
                radius: self.boulder_radius(),
            };
            self.patch.put_boulder(&ctx.client, &b, 0);
            self.patch.step(&ctx.client);
            self.patch.go_back(&ctx.client, &before);
        }
        self.patch.take_boulder();
        self.boulder.is = Is::InHand(Held {
            at,
            grip: None,
            before,
            was_loose,
        });
    }

    fn throw_again(&mut self, ctx: &GpuContext) {
        let Some(again) = self.boulder.again.take() else {
            return;
        };
        self.land(ctx);
        self.patch.go_back(&ctx.client, &again.before);
        self.patch.take_boulder();
        self.boulder.radius = again.radius;
        self.boulder.is = Is::InHand(Held {
            at: again.at,
            grip: None,
            before: again.before,
            was_loose: false,
        });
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
        l.slowed = slowed(l.since, now.speed(), chosen);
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
        let meshed = matches!(self.patch.gravity(), Gravity::Mesh(_));
        let mut moves = divided(rate, self.patch.dt(), now.speed(), meshed);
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
                        .show(ui, |ui| ui.label(RichText::new(text).color(GOLD)));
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
            .text("its radius");
        ui.add_enabled(free, slider);
        note(
            ui,
            "B puts it into the ring where you look. Grab it and fling it. Invented: it is a \
             smooth ball of the same ice that never breaks, turns or sticks, particles in its \
             place are moved elsewhere, and every copy of the patch gets one.",
        );
    }

    /// Why time runs slower than asked for, if it is the boulder.
    pub(super) fn boulder_slows(&self) -> bool {
        matches!(self.boulder.is, Is::Loose(_)) && self.patch.moves().each > 1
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
mod tests {
    use super::*;

    /// The boulder flies as the hand went, up to the limit, and not at all from
    /// a hand that holds still.
    #[test]
    fn a_throw_is_as_fast_as_the_hand() {
        let v = throw(DVec2::new(0.0, 75.4), 20.0);
        assert!(v[0] == 0.0 && (v[1] - 100.0).abs() < 0.1 && v[2] == 0.0);
        assert_eq!(throw(DVec2::new(10.0, -10.0), 20.0), [0.0; 3]);
        for a in 0..12 {
            let (s, c) = (0.5 * f64::from(a)).sin_cos();
            let v = throw(DVec2::new(c, s) * 5000.0, 20.0);
            let far = v[0].hypot(2.0 * v[1]);
            assert!((far - LOOP).abs() < 1e-9 && (v[0] * s - v[1] * c).abs() < 1e-9);
        }
    }

    /// Slow for three seconds, then faster without a jump.
    #[test]
    fn the_first_hit_is_slow() {
        let at = |t: f64| slowed(t, 300.0, 1.0);
        assert!((at(0.0) - SLOW / (300.0 * SHOWN)).abs() < 1e-12);
        assert_eq!((at(2.9), at(4.0), at(100.0)), (at(0.0), 1.0, 1.0));
        let all: Vec<f64> = (0..=60).map(|k| at(3.0 + f64::from(k) / 60.0)).collect();
        assert!(all.windows(2).all(|w| w[1] > w[0] && w[1] < 1.03 * w[0]));
        // A slow boulder, or time that is slow already, needs nothing.
        assert_eq!(slowed(0.0, 50.0, 1.0), 1.0);
        assert_eq!(slowed(0.0, 300.0, 0.1), 1.0);
        assert_eq!(slowed(0.0, 0.0, 1.0), 1.0);
    }

    /// At most one step a frame, and no move longer than allowed.
    #[test]
    fn steps_are_short_enough() {
        let dt = std::f64::consts::TAU / f64::from(STEPS);
        for rate in [0.005, 0.1, 0.27, 0.5, 0.9, 1.0, 2.0] {
            for speed in [0.0, 80.0, 100.0, 200.0, 300.0, 600.0] {
                for meshed in [false, true] {
                    let m = divided(rate, dt, speed, meshed);
                    let far = speed * dt / f64::from(m.shorter * m.each);
                    assert!(far < 1.27, "{far} at {rate}, {speed}");
                    assert!(rate.min(1.0) * f64::from(m.shorter) <= 1.0 + 1e-6);
                    assert!(!meshed || m.each == 1 || m.each % 2 == 0);
                }
            }
        }
        assert_eq!(
            divided(0.265, dt, 300.0, true),
            Moves {
                shorter: 2,
                each: 2
            }
        );
        assert_eq!(divided(1.0, dt, 100.0, false).each, 1);
    }

    /// The image nearest to a place, in a patch that slides.
    #[test]
    fn the_nearest_copy() {
        let p = DVec2::new(40.0, -45.0);
        assert_eq!(image_near(p, DVec2::ZERO, 100.0, 30.0), p);
        let out = image_near(p, DVec2::new(130.0, -70.0), 100.0, 30.0);
        assert_eq!(out, DVec2::new(140.0, -75.0));
        let up = image_near(p, DVec2::new(20.0, 190.0), 100.0, 30.0);
        assert_eq!(up, DVec2::new(40.0, 155.0));
    }

    /// A patch in the mode as the window has it, and its frames without one.
    struct Desk {
        p: PatchMode,
        gpu: &'static GpuContext,
    }

    impl Desk {
        const SIZE: (f32, f32) = (1600.0, 900.0);

        fn new(gpu: &'static GpuContext, particles: usize) -> Self {
            let mut plan = Plan::default();
            plan.choice.particles = particles;
            let format = wgpu::TextureFormat::Rgba8UnormSrgb;
            let mut p = PatchMode::new(gpu, format, &plan);
            // The view starts a little off the middle.
            p.camera.goal.target = glam::Vec3::new(0.3, -0.2, 0.0);
            p.camera.now = p.camera.goal;
            let mut desk = Self { p, gpu };
            desk.frames(5);
            desk
        }

        fn frame(&mut self) {
            let (p, gpu) = (&mut self.p, self.gpu);
            p.camera.update(1.0 / 60.0);
            p.boulder_wishes(gpu);
            p.advance(gpu, 1.0 / 60.0);
            let ahead = p.part * p.patch.stride() * p.patch.dt();
            p.patch.show_boulder(p.boulder_in_hand());
            let shown = p.patch.shown(&gpu.client, ahead);
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            p.look_at_boulder(gpu, &mut enc, &shown);
            gpu.queue.submit([enc.finish()]);
            p.boulder_submitted();
            let done = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            done.expect("poll");
        }

        fn frames(&mut self, n: usize) {
            (0..n).for_each(|_| self.frame());
        }

        /// The pixel that shows a place in the plane.
        fn pixel(&self, at: DVec2) -> (f64, f64) {
            let (vp, ..) = self.p.camera.matrices(Self::SIZE.0 / Self::SIZE.1);
            let p = (at / f64::from(UNIT)).as_vec2();
            let px = project(vp, p.x, p.y, Self::SIZE, 1.0).expect("in view");
            (f64::from(px.x), f64::from(px.y))
        }

        /// Grab the boulder at `from`, and let go of it at `to` after a tenth of
        /// a second.
        fn fling(&mut self, from: DVec2, to: DVec2, wait: f64) {
            let (gpu, size) = (self.gpu, Self::SIZE);
            assert!(self.p.grab(gpu, self.pixel(from), size, 1.0), "missed");
            for k in 1..=10 {
                let part = f64::from(k) / 10.0;
                let px = self.pixel(from.lerp(to, part));
                self.p.carry(px, size, 1.0 + 0.1 * part);
            }
            self.p.open_hand(gpu, 1.1 + wait);
        }

        fn loose(&self) -> &Loose {
            match &self.p.boulder.is {
                Is::Loose(l) => l,
                _ => panic!("not in the ring"),
            }
        }

        fn bits(&self) -> Vec<u32> {
            let all = self.p.patch.bodies(&self.gpu.client);
            let each = all.pos.iter().chain(&all.vel).flatten();
            each.map(|q| q.to_bits()).collect()
        }
    }

    /// From B to the throw: time stands still, the boulder flies as the hand
    /// went, slowly at first, and the view goes along. Then the same throw again
    /// gives the same.
    #[test]
    fn put_grabbed_flung_and_thrown_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut d = Desk::new(gpu, 6_000);
        let middle = d.p.looks_at();
        d.p.key(&Key::Character("b".into()));
        d.frame();
        assert!(d.p.boulder.holds_time());
        let (time, still) = (d.p.time(), d.bits());
        d.frames(5);
        assert!(d.p.time() == time && d.bits() == still, "time went on");
        let b = d.p.boulder_in_hand().expect("in hand");
        assert!(
            DVec2::new(b.pos[0], b.pos[1]).distance(middle) < 1.0,
            "{b:?}"
        );

        // Beside it there is nothing to grab.
        let beside = d.pixel(middle + DVec2::new(0.0, 60.0));
        assert!(!d.p.grab(gpu, beside, Desk::SIZE, 0.0));
        // 15 radii in a tenth of a second: 150 a second, a speed of 199.
        d.fling(middle, middle + DVec2::new(15.0, 0.0), 0.0);
        let l = d.loose();
        assert!((l.seen.vel[0] - 150.0 / SHOWN).abs() < 3.0, "{:?}", l.seen);
        assert!(l.seen.vel[1].abs() < 2.0 && !d.p.paused);

        // For a second it crosses 60 radii a second, and the view goes along.
        d.frames(60);
        let slow = (d.p.time() - time) * RATE / 60.0;
        let l = d.loose();
        assert!((l.slowed - SLOW / (l.seen.speed() * SHOWN)).abs() < 0.02);
        assert!(l.since > 0.95 && slow < 0.5, "{slow}");
        let now = d.p.boulder.place(d.p.time()).expect("loose");
        let real = d.p.patch.boulder(&gpu.client).expect("in the ring");
        let ahead = d.p.part * d.p.patch.stride() * d.p.patch.dt();
        let real = real.after(ahead);
        let off = |a: &Boulder, b: &Boulder| (a.pos[0] - b.pos[0]).hypot(a.pos[1] - b.pos[1]);
        assert!(off(&now, &real) < 0.05, "{now:?} is really {real:?}");
        let from = middle + DVec2::new(15.0, 0.0);
        let (size, shift) = (d.p.patch.setup().size, d.p.slide_now());
        let flat = DVec2::new(now.pos[0], now.pos[1]);
        let gone = image_near(flat, from + DVec2::X * 60.0, size, shift).x - from.x;
        assert!((40.0..65.0).contains(&gone), "{gone}");
        let at = d.p.looks_at();
        assert!(image_near(at, flat, size, shift).distance(flat) < 0.01);
        // Then time runs as before, and the view has risen.
        d.frames(200);
        assert_eq!(d.loose().slowed, 1.0);
        let goal = d.p.camera.goal;
        assert!((goal.pitch - HIGH).abs() < 1e-4 && (goal.distance - 3.6).abs() < 1e-3);

        let first = d.bits();
        d.p.boulder.repeat = true;
        d.frame();
        assert!(d.p.boulder.holds_time() && d.p.time() == time);
        assert!(d.bits() == still, "not as before the throw");
        let goal = d.p.camera.goal;
        assert_eq!((goal.pitch, goal.distance), (HOME.pitch, HOME.distance));
        let b = d.p.boulder_in_hand().expect("in hand");
        assert!(DVec2::new(b.pos[0], b.pos[1]).distance(from) < 0.5);
        d.fling(from, from + DVec2::new(15.0, 0.0), 0.0);
        d.frames(100);
        assert!(d.bits() != first && d.p.camera.goal.pitch > HOME.pitch + 0.05);
        // The player's own turn of the view stays.
        d.p.keep_view();
        d.p.camera.goal.pitch = 0.3;
        d.frames(200);
        assert_eq!(d.p.camera.goal.pitch, 0.3);

        // Out of the ring, and the ring goes on.
        d.p.boulder.take = true;
        d.frames(3);
        assert!(!d.p.patch.has_boulder() && matches!(d.p.boulder.is, Is::Away));
        assert!(d.p.patch.moves() == Moves::default());
    }

    /// A hand that has stopped puts it down. Taken up again and put away with
    /// Escape, it is where it was.
    #[test]
    fn put_down_and_taken_up_again() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut d = Desk::new(gpu, 6_000);
        d.p.boulder.radius = 12.0;
        d.p.boulder.bring = true;
        d.frame();
        // Esc before it was in the ring: it is gone.
        d.p.key(&Key::Named(NamedKey::Escape));
        d.frame();
        assert!(matches!(d.p.boulder.is, Is::Away) && !d.p.stop);
        d.p.boulder.bring = true;
        d.frame();
        let middle = d.p.looks_at();
        d.fling(middle, middle + DVec2::new(-8.0, 5.0), 0.2);
        assert_eq!(d.loose().seen.vel, [0.0; 3]);
        assert!(!d.p.boulder.follows);
        d.frames(30);
        // Without a boulder as fast as that, time runs as chosen.
        assert_eq!(d.loose().slowed, 1.0);

        let real = d.p.patch.boulder(&gpu.client).expect("in the ring");
        assert_eq!(real.radius, 12.0);
        let at = DVec2::new(real.pos[0], real.pos[1]);
        assert!(d.p.grab(gpu, d.pixel(at), Desk::SIZE, 5.0));
        assert!(d.p.boulder.holds_time() && !d.p.patch.has_boulder());
        let before = d.bits();
        d.p.carry(d.pixel(at + DVec2::new(20.0, 0.0)), Desk::SIZE, 5.1);
        d.p.boulder.cancel = true;
        d.frame();
        let back = d.p.patch.boulder(&gpu.client).expect("back in the ring");
        let off = (back.pos[0] - real.pos[0]).hypot(back.pos[1] - real.pos[1]);
        assert!(off < 1.0 && d.p.patch.has_boulder(), "{real:?}, {back:?}");
        assert!(before.len() == d.bits().len());

        // Another patch has none.
        let mut loader = Loader::default();
        d.p.restart = true;
        for _ in 0..2000 {
            d.p.follow_choice(gpu, &mut loader);
            d.p.get_next_ready(gpu);
            d.frame();
            if matches!(d.p.boulder.is, Is::Away) {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(d.p.boulder.is, Is::Away) && !d.p.patch.has_boulder());
        assert!(d.p.boulder.again.is_none());
    }

    /// How long the card takes for each frame of a throw: `cargo test -p
    /// cosmos-viewer --release frames_of_a_throw -- --ignored --nocapture`, with
    /// `COSMOS_THROW=PARTICLES,RADIUS,SPEED`. The picture is not drawn.
    #[test]
    #[ignore = "a measurement"]
    fn frames_of_a_throw() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let what = std::env::var("COSMOS_THROW").expect("COSMOS_THROW");
        let v: Vec<f64> = what
            .split(',')
            .map(|x| x.parse().expect("a number"))
            .collect();
        let mut d = Desk::new(gpu, v[0] as usize);
        let draw = if v[0] > 1e6 { 4.2 } else { 1.7 };
        for _ in 0..600 {
            d.p.patch.finish_step(&gpu.client);
            d.p.patch.step(&gpu.client);
            cubecl::future::block_on(gpu.client.sync()).expect("sync");
        }
        let mut times = Vec::new();
        for k in 0..900 {
            if k == 60 {
                d.p.boulder.script = Some([v[1], v[2], 165.0]);
            }
            let before = d.p.time();
            let t = Instant::now();
            d.frame();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            d.p.pace.took(Some(ms), Some(draw));
            let passed = (d.p.time() - before) / (d.p.patch.dt());
            times.push((ms, passed, d.p.patch.moves()));
        }
        for (k, c) in times.chunks(60).enumerate() {
            let mut ms: Vec<f64> = c.iter().map(|t| t.0).collect();
            ms.sort_by(f64::total_cmp);
            let passed = c.iter().map(|t| t.1).sum::<f64>() / c.len() as f64;
            println!(
                "second {k}: median {:.2} ms, longest {:.2}, time runs at {passed:.2}, {:?}",
                ms[30], ms[59], c[30].2
            );
        }
    }
}
