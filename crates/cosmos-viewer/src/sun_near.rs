//! The Sun of a flight from close by: loops, clouds and eruptions of the grade
//! "Extreme" (`sun_extreme.rs`, ADR-062) where the card carries it. On the way there
//! today's Sun becomes that one, both drawn for the same camera and moment and one laid
//! over the other, so nothing jumps. Decoration, like all of the Sun.

use super::*;
use crate::render::flight_draw::{FlightPass, Piece, Pieces};
use crate::render::{FrameUniform, Onto, Renderer};
use crate::sun::extreme::{ASKED, Before, Eruption, Extreme, Finish, Moment, Rich, Shares, Veil};
use crate::sun::rhythm::{Event, Known, list};
use crate::sun::{AGE, Activity, Mix};
use glam::DVec3;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// Radius of the disc over the image's height from which the near Sun begins to be seen,
/// and from which there is nothing else.
const FROM: [f64; 2] = [0.07, 0.16];
/// How bright it is at first, and the disc from which it has its own light: that of the
/// place where the flight ends is 0.33.
const FAR_LIGHT: f64 = 1.8;
const OWN_LIGHT: f64 = 0.32;
/// How much of it can come or go in a second.
const TURNS: f64 = 1.8;
/// Milliseconds that the card may take for a picture of it, before it does with less. The
/// rest of 16.7 is for the other programs and for the first picture that is too much.
const NEAR_ENOUGH: f64 = 9.0;
/// If the least that there is still takes so many times that, today's Sun stays for now.
const TOO_MUCH: f64 = 1.6;
/// Seconds after which the near Sun is tried again, twice as many each time it is too much.
const RESTS: f64 = 10.0;
/// Pictures that are timed before anything is made of it.
const TIMED: usize = 40;
/// Seconds in which an eruption makes room for the next one.
const MAKES_ROOM: f64 = 0.5;
/// Seconds in which a more or less active Sun takes the place of the one before.
const CHANGES: f64 = 1.0;
/// Milliseconds between two pieces of its maps, which are painted beside the window.
const PIECES: u64 = 12;

/// Wait until the card has done what it was given, then leave it to the window for a moment.
/// Pieces that only followed each other after a fixed time piled up on a slow card, where one
/// takes up to 130 ms, and the window's next picture came after all of them. This asks again
/// and again instead of waiting in the card's driver, which would hold the window's work up too.
/// Whether all was done.
fn rest_from(device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
    const MOST: std::time::Duration = std::time::Duration::from_secs(2);
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let tell = done.clone();
    queue.on_submitted_work_done(move || tell.store(true, std::sync::atomic::Ordering::Release));
    let begun = std::time::Instant::now();
    while !done.load(std::sync::atomic::Ordering::Acquire) && begun.elapsed() < MOST {
        std::thread::sleep(std::time::Duration::from_millis(1));
        if device.poll(wgpu::PollType::Poll).is_err() {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(PIECES));
    done.load(std::sync::atomic::Ordering::Acquire)
}

/// Which Sun there is close by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Want {
    /// The one that the card carries.
    #[default]
    Measured,
    /// For tests and pictures.
    Extreme,
    Plain,
}

/// Why there is no near Sun, and so no eruption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Without {
    /// It is still being made.
    Coming,
    /// It took the card too long just now, and is tried again.
    Busy,
    /// This card does not carry it, or it could not be made.
    Never,
    /// It is only made for our Sun, and the run has another one.
    Other,
}

/// What draws it, made beside the window.
struct Drawer {
    extreme: Extreme,
    mix: Mix,
    clock: GpuTime,
}

#[derive(Default)]
pub struct Near {
    pub want: Want,
    drawer: Option<Drawer>,
    coming: Option<Receiver<Drawer>>,
    /// It could not be made.
    failed: bool,
    /// The card needed too long even for the least of it: seconds until it is tried again,
    /// and how often that was so.
    rests: Option<f64>,
    tried: i32,
    /// The run has another Sun than ours. What this draws is measured on ours, down to its
    /// colours, so that one is drawn as every star is.
    other: bool,
    share: f64,
    /// The last picture of it.
    seen: Option<Moment>,
    /// Milliseconds that the last pictures took.
    took: VecDeque<f64>,
    /// Minutes that the Sun's surface is ahead of the seconds of the other stars.
    pub ahead: f64,
    /// The minute that it was last, and how many pass in a second, eased.
    minute: f64,
    pace: f64,
    /// Those under way, the oldest first.
    eruptions: Vec<Eruption>,
    /// Another one, for as soon as there is room: where, along what, and size.
    next: Option<(DVec3, DVec3, f64)>,
    /// How many there were.
    count: i32,
    /// What the Sun does by itself, to tell of it.
    known: std::cell::RefCell<Known>,
    /// How active the Sun is that is drawn, and how it is wanted.
    pub activity: Activity,
    pub wish: Activity,
    /// The one that is wanted, painted beside the window.
    renewed: Option<Renewed>,
    renewing: Option<Receiver<Renewed>>,
    /// How much of the Sun before it is still seen.
    fades: f64,
}

/// A Sun that is as active as somebody wants it.
struct Renewed {
    activity: Activity,
    sun: Sun,
    rich: Rich,
}

/// How much there is of what a filter shows above the ground.
fn shares(activity: Activity) -> Shares {
    let (jets, clouds, corona) = match activity {
        Activity::Quiet => (0.9, 0.85, 0.72),
        Activity::Usual => (1.0, 1.0, 1.0),
        Activity::Very => (1.15, 1.15, 1.22),
    };
    Shares {
        jets,
        clouds,
        corona,
        ..Default::default()
    }
}

impl Near {
    /// How much of the picture is the near Sun, 0 to 1.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// Whether there can be an eruption: today's Sun has none.
    pub fn is_ready(&self) -> bool {
        self.drawer.is_some() && self.rests.is_none() && !self.other && self.want != Want::Plain
    }

    /// Why it is not ready, if it is not.
    pub fn without(&self) -> Option<Without> {
        if self.is_ready() {
            None
        } else if self.other {
            Some(Without::Other)
        } else if self.rests.is_some() {
            Some(Without::Busy)
        } else if self.coming.is_some() {
            Some(Without::Coming)
        } else {
            Some(Without::Never)
        }
    }

    /// Today's Sun for a while: the near one is too much for the card.
    pub fn rest(&mut self) {
        self.rests = Some(RESTS * 2f64.powi(self.tried.min(5)));
        self.tried += 1;
        self.took.clear();
    }

    /// Somebody arrives at the Sun: what the card was busy with may be over.
    pub fn try_again(&mut self) {
        self.rests = None;
        self.took.clear();
    }

    /// `dt` seconds of a rest have gone.
    fn wait(&mut self, dt: f64) {
        if let Some(left) = &mut self.rests {
            *left -= dt;
            if *left <= 0.0 {
                self.try_again();
            }
        }
    }

    #[cfg(test)]
    pub fn set_share(&mut self, share: f64) {
        self.share = share;
    }

    /// The one that began last.
    pub fn eruption(&self) -> Option<&Eruption> {
        self.eruptions.last()
    }

    /// How many of those that somebody asked for are under way or about to begin.
    #[cfg(test)]
    pub fn eruptions(&self) -> usize {
        self.eruptions.len() + self.next.is_some() as usize
    }

    /// Another Sun is on its way.
    pub fn is_changing(&self) -> bool {
        self.wish != self.activity
    }

    pub fn finish(&self) -> Option<Finish> {
        self.drawer.as_ref().map(|d| d.extreme.finish)
    }

    /// Have one begin over `at`, along `along` (unit vectors along the Sun's axes). If there
    /// are two already, the older one makes room for it first.
    pub fn erupt(&mut self, at: DVec3, along: DVec3, size: f64) {
        self.next = Some((at, along, size));
        self.count += 1;
    }

    /// `dt` real seconds later, when it is the minute `minutes` on the Sun.
    pub fn go_on(&mut self, dt: f64, minutes: f64) {
        // Not while it stands still, or loops would move then. And a jump is no speed.
        let passed = minutes - std::mem::replace(&mut self.minute, minutes);
        if passed > 0.0 && passed < 20.0 * dt {
            self.pace += (passed / dt - self.pace) * (1.0 - (-2.5 * dt).exp());
        }
        self.eruptions.retain(|e| e.seen(minutes));
        if self.next.is_some() && self.eruptions.len() == ASKED {
            self.eruptions[0].share -= dt / MAKES_ROOM;
        }
        self.eruptions.retain(|e| e.share > 0.0);
        if self.eruptions.len() < ASKED
            && let Some((at, along, size)) = self.next.take()
        {
            let new = Eruption::new(at, along, minutes, size);
            // The first one that somebody sees is one that tears off.
            let new = if self.count > 1 { new.any_kind() } else { new };
            self.eruptions.push(new);
        }
    }

    /// How often a picture is drawn, the share of its pixels that gas is worked out for, and
    /// the milliseconds that the card took for the last ones, in the middle.
    #[cfg(test)]
    pub fn how(&self) -> (u32, f32, f64) {
        let finish = self.drawer.as_ref().map(|d| d.extreme.finish);
        let mut took: Vec<f64> = self.took.iter().copied().collect();
        took.sort_by(f64::total_cmp);
        let middle = took.get(took.len() / 2).copied().unwrap_or(0.0);
        finish.map_or((0, 0.0, 0.0), |f| (f.samples, f.gas, middle))
    }

    /// Less or more of it, by the time that the last pictures took.
    fn keep_pace(&mut self) {
        let Some(d) = &mut self.drawer else { return };
        let parts = d.clock.take();
        if parts.is_empty() {
            return;
        }
        // Only the first sample of a picture is timed.
        let one: f64 = parts.iter().map(|p| p.1).sum();
        self.took.push_back(one * d.extreme.finish.samples as f64);
        if self.took.len() < TIMED {
            return;
        }
        let mut all: Vec<f64> = self.took.iter().copied().collect();
        all.sort_by(f64::total_cmp);
        let usual = all[all.len() / 2];
        if d.extreme.finish.pace(usual, NEAR_ENOUGH) {
            self.took.clear();
            return;
        }
        self.took.pop_front();
        if self.want == Want::Measured && is_too_much(&all) {
            self.rest();
        }
    }
}

/// Whether the card is too slow for the near Sun, by how long pictures of it took, the
/// shortest first. The card's clock goes on while another program has its turn, so the
/// quick ones tell what the Sun itself takes.
fn is_too_much(took: &[f64]) -> bool {
    took[took.len() / 10] > TOO_MUCH * NEAR_ENOUGH
}

/// What one sees going on on the Sun.
#[derive(Clone, Copy, Debug)]
pub enum GoesOn {
    Eruption(Eruption),
    Flare(Event),
}

/// Seconds after which a flare begins when somebody comes to the Sun for the first time.
const SOON: f64 = 20.0;

/// The minute at which somebody comes to the Sun who sees it from `eye`, a unit vector: some
/// seconds before a large flare of the Sun's own list, on the side that they see. The list
/// stays as it is. `pick` chooses one of several.
pub fn arrival(star: &Star, eye: DVec3, pick: usize) -> Option<f64> {
    let all = list(star, 0.0, AGE);
    let large = |e: &&Event| {
        // Neither in the middle, where one sees no height, nor behind the edge.
        let calm = |o: &Event| {
            o.group == e.group && o.class > 5e-6 && (e.start - 40.0..e.start).contains(&o.start)
        };
        e.flares
            && (2e-5..3e-4).contains(&e.class)
            && e.erupts == Some(sun::extreme::Kind::Leaves)
            && (0.2..0.85).contains(&e.at.dot(eye))
            && e.curve.rise < 16.0
            && !all.iter().any(calm)
    };
    let good: Vec<&Event> = all.iter().filter(large).collect();
    let one = good.get(pick.checked_rem(good.len())?)?;
    Some(one.start - SOON)
}

impl Suns {
    /// Somebody comes to the Sun for the first time, and sees it from `eye`.
    pub fn arrive(&mut self, eye: DVec3, lived: f64) {
        // Not the same flare every time the program starts, but in tests and for films.
        let same = cfg!(test) || std::env::var_os("COSMOS_SAME_SUN").is_some();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let pick = now.map_or(0, |t| t.as_secs() as usize);
        let star = Star::sun_in(self.near.activity);
        let at = arrival(
            &star,
            eye.normalize_or(DVec3::X),
            if same { 0 } else { pick },
        );
        if let Some(minutes) = at {
            self.near.ahead = minutes - lived;
        }
    }

    /// What there is to tell of: the eruption that was asked for last, or else the largest
    /// that the Sun makes by itself where `view` sees it.
    pub fn goes_on(&self, view: &View, minutes: f64) -> Option<GoesOn> {
        if let Some(e) = self.near.eruption() {
            return Some(GoesOn::Eruption(*e));
        }
        let star = &self.the_sun()?.sun.star;
        let radius = star.radius * UNIT;
        let up = view.eye.normalize();
        // An eruption stands up over the edge, a flare only a little.
        let is_seen = |e: &Event, behind: f64| {
            let [x, y, _] = view.place(e.at * radius).unwrap_or([-1.0; 3]);
            let inside = x > 0.0 && x < view.size[0] && y > 0.0 && y < view.size[1];
            inside && e.at.dot(up) > (edge(view, radius) + behind).cos()
        };
        let mut known = self.near.known.borrow_mut();
        let all = known.around(star, minutes);
        let ropes = all.iter().filter(|e| e.erupts.is_some() && is_seen(e, 0.2));
        let ropes = ropes.map(Eruption::listed);
        // From when it lets go, until it is thin.
        let ropes = ropes.filter(|e| (3.0..40.0).contains(&(minutes - e.began)));
        if let Some(e) = ropes.max_by(|a, b| a.size.total_cmp(&b.size)) {
            return Some(GoesOn::Eruption(e));
        }
        let flares = all
            .iter()
            .filter(|e| e.flares && e.class >= 5e-6 && is_seen(e, 0.0));
        let flares = flares.filter(|e| {
            let since = minutes - e.start;
            since > 0.0 && since < e.curve.rise + 3.0 * e.curve.half
        });
        (flares.max_by(|a, b| a.class.total_cmp(&b.class))).map(|e| GoesOn::Flare(*e))
    }

    /// The minute it is on the Sun, when the other stars have lived `lived` seconds.
    pub fn minutes(&self, lived: f64) -> f64 {
        lived + self.near.ahead
    }

    fn the_sun(&self) -> Option<&Lit> {
        self.all.iter().find(|s| s.who == Who::Sun)
    }

    /// Have what draws the near Sun made beside the window, which goes on, and take it
    /// when it is there. `format`: that of the window. `quietly` is called on the thread
    /// that makes it.
    pub fn get_ready(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        quietly: fn(),
    ) {
        self.renew(device, queue, quietly);
        match self.near.coming.as_ref().map(Receiver::try_recv) {
            Some(Ok(done)) => (self.near.drawer, self.near.coming) = (Some(done), None),
            // It could not be made. Today's Sun is still there.
            Some(Err(TryRecvError::Disconnected)) => {
                (self.near.failed, self.near.coming) = (true, None);
            }
            _ => {}
        }
        let carries = match self.near.want {
            Want::Measured => self.pipes.grade() == Grade::FINE,
            Want::Extreme => true,
            Want::Plain => false,
        };
        let there = self.near.drawer.is_some() || self.near.coming.is_some();
        if there || self.near.failed || self.near.other || !carries {
            return;
        }
        let ours = self.the_sun().filter(|s| s.mass == (0, 0));
        let Some(star) = ours.map(|s| s.sun.star.clone()) else {
            return;
        };
        let (to, coming) = channel();
        let (device, queue, pipes) = (device.clone(), queue.clone(), self.pipes.clone());
        crate::render::beside::spawn(move || {
            quietly();
            let card = (&device, &queue);
            let live = Finish::LIVE;
            let rest = || {
                rest_from(&device, &queue);
            };
            let star = (&star, &rest as &dyn Fn());
            let mut extreme = Extreme::new(card, &pipes, HDR_FORMAT, DEPTH, format, star, live);
            extreme.beside = true;
            // Nobody may be waiting any more.
            let _ = to.send(Drawer {
                extreme,
                mix: Mix::new(&device, &pipes, format),
                clock: GpuTime::new(&device, &queue),
            });
        });
        self.near.coming = Some(coming);
    }

    /// Have a Sun as active as it is wanted painted beside the window.
    fn renew(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, quietly: fn()) {
        let near = &mut self.near;
        if near.other {
            // Those levels are our Sun's. It has the same one when it comes back.
            near.wish = near.activity;
        }
        match near.renewing.as_ref().map(Receiver::try_recv) {
            // Another one may be wanted by now.
            Some(Ok(new)) => {
                near.renewing = None;
                near.renewed = Some(new).filter(|n| n.activity == near.wish);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                (near.wish, near.renewing) = (near.activity, None);
            }
            _ => {}
        }
        near.renewed.take_if(|n| n.activity != near.wish);
        if near.share <= 0.0 && near.renewed.is_some() {
            // From afar nobody sees it.
            self.take_renewed(device);
            return;
        }
        let Some(now) = self.near.seen else { return };
        let near = &mut self.near;
        if !near.is_changing() || near.renewed.is_some() || near.renewing.is_some() {
            return;
        }
        let (to, renewing) = channel();
        near.renewing = Some(renewing);
        let (activity, grade) = (near.wish, self.grades[0]);
        let (device, queue, pipes) = (device.clone(), queue.clone(), self.pipes.clone());
        crate::render::beside::spawn(move || {
            quietly();
            let card = (&device, &queue);
            let star = Star::sun_in(activity);
            let rest = || {
                rest_from(&device, &queue);
            };
            let rich = Rich::new(&device, &queue, &pipes, &star, &rest);
            let mut sun = Sun::new(&device, &queue, &pipes, star, grade);
            sun.alive = true;
            rest();
            Extreme::paint_with(card, &pipes, &mut sun, &now, &rest);
            // Nobody may be waiting any more.
            let _ = to.send(Renewed {
                activity,
                sun,
                rich,
            });
        });
    }

    fn take_renewed(&mut self, device: &wgpu::Device) {
        let ours = |s: &&mut Lit| s.who == Who::Sun && s.mass == (0, 0);
        let lit = self.all.iter_mut().find(ours);
        let near = &mut self.near;
        let (Some(new), Some(lit)) = (near.renewed.take(), lit) else {
            return;
        };
        lit.sun = new.sun;
        if let Some(d) = &mut near.drawer {
            d.extreme.put(device, new.rich);
        }
        near.activity = new.activity;
        near.took.clear();
    }

    /// How much of the next picture is the near Sun: by how large the disc is, so on the
    /// way back it is the other way round.
    pub fn turn(&mut self, dt: f64, view: &View, things: &[Thing]) {
        self.near.keep_pace();
        self.near.wait(dt);
        let Some(sun) = things.iter().find(|t| t.who == Who::Sun) else {
            return;
        };
        self.near.other = !is_ours(sun);
        let disc = view.pixels(sun) / view.size[1];
        // Our Sun may just have come back, and the other one still be painted.
        let ours = self.the_sun().is_some_and(|s| s.mass == (0, 0));
        let there = self.near.is_ready()
            && ours
            && disc > FROM[0]
            && share_of_image(view, sun) > 0.0
            && !a_star_before(view, sun, things);
        let x = ((disc - FROM[0]) / (FROM[1] - FROM[0])).clamp(0.0, 1.0);
        let to = if there { x * x * (3.0 - 2.0 * x) } else { 0.0 };
        let most = TURNS * dt;
        let was = self.near.share;
        self.near.share += (to - was).clamp(-most, most);
        if self.near.share <= 0.0 && was > 0.0 {
            self.near.took.clear();
        }
        self.near.fades = match self.near.share >= 1.0 {
            true => (self.near.fades - dt / CHANGES).max(0.0),
            false => 0.0,
        };
        let fades = self.near.fades > 0.0;
        if let Some(d) = &mut self.near.drawer {
            if self.near.share <= 0.0 {
                // Its pictures take 100 MB at 2560 x 1440.
                d.extreme.rest();
            }
            if (self.near.share <= 0.0 || self.near.share >= 1.0) && !fades {
                d.mix.rest();
            }
        }
    }

    /// Draw the near Sun and what is behind it, into `to` if there is nothing else in the
    /// picture, and otherwise to be laid over it by [`Self::lay_over`]. The card gets that
    /// at once, before the frame's own encoder.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_near(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        renderer: &mut Renderer,
        view: &View,
        things: &[Thing],
        (frame, pieces): (&FrameUniform, &Pieces),
        to: &wgpu::TextureView,
        lived: f64,
    ) {
        let share = self.near.share;
        let sun = things.iter().find(|t| t.who == Who::Sun);
        let (Some(sun), Some(_), true) = (sun, self.the_sun(), share > 0.0) else {
            return;
        };
        if self.near.drawer.is_none() {
            return;
        }
        let pipes = self.pipes.clone();
        let size = (view.size[0] as u32, view.size[1] as u32);
        let now = Moment {
            view: seen_from(view),
            middle: (sun.r - view.eye) / UNIT,
            minutes: self.minutes(lived),
            eye: 0.0,
            light: None,
            outshine: lost(view, sun),
        };
        self.near.seen = Some(now);
        let light = exposure(view.pixels(sun) / view.size[1]);
        let eruptions = self.near.eruptions.clone();
        let others: Vec<Thing> = things
            .iter()
            .filter(|t| t.who != Who::Sun)
            .copied()
            .collect();
        self.forget(&others);
        // A Sun that takes the place of another is drawn over the last picture of that one,
        // which fades. That last picture is all that this frame shows: both in one frame took
        // as long as two, and the next one came late.
        let last = self.near.renewed.is_some() && share >= 1.0;
        let mut drawer = self.near.drawer.take().expect("there is one");
        let at = self.all.iter().position(|s| s.who == Who::Sun);
        let at = at.expect("there is a Sun");
        let mut lit = self.all.remove(at);
        lit.sun.set_share(1.0);
        drawer.extreme.pace = self.near.pace;
        drawer.extreme.shares = Shares {
            exposure: light,
            ..shares(self.near.activity)
        };
        let (farther, nearer) = pieces.around_the_sun();
        let mut veils: Vec<(u32, Veil)> = veils(view, sun, &others)
            .into_iter()
            .filter_map(|(r, veil)| Some((pieces.ball_at(view, r)?, veil)))
            .collect();
        veils.sort_by_key(|v| v.0);
        let (stops, veils): (Vec<u32>, Vec<Veil>) = veils.into_iter().unzip();
        let stages = Pieces::stages(nearer, &stops);
        // Both parts of the picture are drawn by the same.
        let both = std::cell::RefCell::new((&mut *self, renderer));
        let mut behind = |enc: &mut wgpu::CommandEncoder,
                          hdr: &wgpu::TextureView,
                          depth: &wgpu::TextureView,
                          _: &sun::View| {
            let (me, renderer) = &mut *both.borrow_mut();
            me.prepare_some(device, queue, enc, view, &others, lived);
            let onto = Onto {
                device,
                queue,
                encoder: enc,
                view: hdr,
                size,
            };
            renderer.encode_film(onto, depth, frame, pieces, |flight, pass| {
                me.draw_some(farther, flight, size, pass);
            });
        };
        let mut stand = |enc: &mut wgpu::CommandEncoder,
                         light: &wgpu::TextureView,
                         depth: &wgpu::TextureView,
                         stage: usize| {
            let some = &stages[stage];
            if some.is_empty() {
                return;
            }
            let (me, renderer) = &*both.borrow();
            renderer.encode_before(enc, light, depth, |flight, pass| {
                me.draw_some(some, flight, size, pass);
            });
        };
        let before = nearer.iter().any(|p| *p != Piece::Star(Who::Sun));
        let before = before.then_some(Before {
            draw: &mut stand,
            veils: &veils,
        });
        let to = match share < 1.0 || last {
            true => drawer.mix.picture(device, &pipes, size),
            false => to,
        };
        drawer.extreme.picture_with(
            (device, queue),
            &pipes,
            &mut lit.sun,
            &|_| now,
            &eruptions,
            &mut behind,
            before,
            Some(&mut drawer.clock),
            to,
        );
        self.all.insert(at, lit);
        self.near.drawer = Some(drawer);
        if last {
            self.take_renewed(device);
            self.near.fades = 1.0;
        }
    }

    /// These of the pieces of a picture.
    pub fn draw_some(
        &self,
        some: &[Piece],
        flight: &FlightPass,
        size: (u32, u32),
        pass: &mut wgpu::RenderPass,
    ) {
        for piece in some {
            match piece {
                Piece::Balls(some) => flight.draw_balls(pass, some),
                Piece::Star(who) => self.draw(*who, size, pass),
                Piece::Ring => flight.planets.draw_ring(pass),
                // By whoever has them.
                Piece::Broken => {}
            }
        }
    }

    /// The near Sun over the picture that `enc` has drawn into `to`, on the way there. And
    /// once there the Sun before a change, while it fades.
    pub fn lay_over(&self, enc: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        let (share, fades) = (self.near.share, self.near.fades);
        let over = if share < 1.0 {
            share
        } else {
            fades * fades * (3.0 - 2.0 * fades)
        };
        if let Some(d) = self.near.drawer.as_ref().filter(|_| over > 0.0) {
            d.mix.encode(enc, to, over);
        }
    }

    /// Where on the Sun, a unit vector, an eruption is seen best by `view`, and along what
    /// its feet stand: at the edge, with the most room over it in `room` (pixels: left,
    /// top, right, bottom), and over spots if there are some near. `None`: the edge is not
    /// in the picture.
    pub fn best_place(&self, view: &View, room: [f64; 4]) -> Option<(DVec3, DVec3)> {
        const WAYS: usize = 72;
        let star = &self.the_sun()?.sun.star;
        let radius = star.radius * UNIT;
        let up = view.eye.normalize();
        let edge = edge(view, radius);
        let inside = |[x, y, _]: [f64; 3]| x > room[0] && x < room[2] && y > room[1] && y < room[3];
        let groups = star.spots.last().map_or(0, |s| s.group + 1);
        let spots = |at: DVec3| {
            let over = (0..groups).map(|g| Eruption::over(star, g, 0.0, 1.0).at);
            over.max_by(|a, b| a.dot(at).total_cmp(&b.dot(at)))
                // Not one that is behind the edge.
                .filter(|a| a.dot(at) > 0.99 && a.dot(up) > (edge + 0.03).cos())
        };
        let (u, v) = up.any_orthonormal_pair();
        let place = |k: usize| {
            let (s, c) = (k as f64 / WAYS as f64 * std::f64::consts::TAU).sin_cos();
            let aside = u * c + v * s;
            let at = up * edge.cos() + aside * edge.sin();
            let base = view.place(at * radius).filter(|p| inside(*p))?;
            // How far up it stays in the picture, to half of the Sun's radius.
            let free = (1..=16).map(|k| at * radius * (1.0 + k as f64 / 32.0));
            let free = free.map_while(|p| view.place(p).filter(|p| inside(*p)));
            let long = free
                .last()
                .map_or(0.0, |p| (p[0] - base[0]).hypot(p[1] - base[1]));
            let long = long / view.size[1];
            let seen = spots(at);
            // Not always at the same place.
            let own = f64::from(crate::sun::shape::hash(self.near.count, k as i32 / 6, 307));
            let score = long.min(0.25) + if seen.is_some() { 0.05 } else { 0.0 } + 0.14 * own;
            (long > 0.08).then_some((score, seen.unwrap_or(at), aside))
        };
        let all = (0..WAYS).filter_map(place);
        let (_, at, aside) = all.max_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((at, aside.cross(up)))
    }

    /// The same where the player clicks, if that is at the edge.
    pub fn edge_at(&self, view: &View, px: (f64, f64)) -> Option<(DVec3, DVec3)> {
        let radius = self.the_sun()?.sun.star.radius * UNIT;
        let up = view.eye.normalize();
        let ray = view.ray(px).normalize();
        // Where the way through the pixel comes nearest to the middle.
        let along = -view.eye.dot(ray);
        let near = view.eye + ray * along;
        let far = near.length() / radius;
        // As wide as a hand needs, and from far away no more than the corona is.
        let slack = 26.0 * view.pixel() * along.max(0.0) / radius;
        let (inner, outer) = (1.0 - slack.min(0.06), 1.0 + slack.min(0.08));
        if along <= 0.0 || !(inner..outer).contains(&far) {
            return None;
        }
        let aside = (near - up * near.dot(up)).normalize();
        let edge = edge(view, radius);
        let at = up * edge.cos() + aside * edge.sin();
        Some((at, aside.cross(up)))
    }
}

/// Whether another star stands before the Sun. That is drawn with today's: the camera is set
/// for one of them, and a small one is not to vanish.
fn a_star_before(view: &View, sun: &Thing, things: &[Thing]) -> bool {
    let far = (sun.r - view.eye).length();
    let before = |t: &Thing| {
        t.star && t.who != sun.who && (t.r - view.eye).length() < far && view.pixels(t) > 1.5
    };
    things.iter().any(before)
}

/// How much of the Sun's glow lies before a world that is nearer by `by` and that one sees
/// `aside` from the Sun's middle: all of it when both are as far away, and nothing when the
/// world is well in front. In truth it is half at first. It is all here, as for what
/// is behind the Sun, so that nothing jumps.
fn glow_before(by: f64, aside: f64) -> f64 {
    // The square, and a little less: a hundredth of the glow still showed the Sun's edge on
    // the night side of our Moon.
    let near = (1.0 - by / by.hypot(aside)).clamp(0.0, 1.0);
    ((near * near - 0.002) / 0.998).max(0.0)
}

/// The [`Veil`]s of the worlds before the Sun, and where those are.
fn veils(view: &View, sun: &Thing, others: &[Thing]) -> Vec<(DVec3, Veil)> {
    let to = sun.r - view.eye;
    let lost = lost(view, sun);
    let veil = |t: &Thing| {
        let d = t.r - view.eye;
        let by = to.length() - d.length();
        if t.star || by <= 0.0 {
            return None;
        }
        let aside = (to - d * (to.dot(d) / d.length_squared())).length();
        let glow = glow_before(by, aside.max(sun.radius));
        let [x, y, far] = view.place(t.r)?;
        // At the sides of a wide view a ball is no circle, and air lies around it.
        let wide = 1.6 * view.pixels(t) + 4.0;
        let from = |at: f64, most: f64| (at - wide).clamp(0.0, most).floor();
        let upto = |at: f64, most: f64| (at + wide).clamp(0.0, most).ceil();
        let [w, h] = view.size;
        let (x, y, right, low) = (from(x, w), from(y, h), upto(x, w), upto(y, h));
        let veil = Veil {
            rect: [x, y, right - x, low - y].map(|p| p as u32),
            depth: (crate::render::flight::NEAR / far * (1.0 - 1e-4)).min(1.0) as f32,
            glow,
            lost: lost * glow,
        };
        (glow > 0.0 && right > x && low > y).then_some((t.r, veil))
    };
    others.iter().filter_map(veil).collect()
}

/// The things that stand before the disc of the Sun and do not shine: the way through each
/// goes through the Sun, and it is nearer.
pub fn before_the_disc<'a>(view: &View, things: &'a [Thing]) -> impl Iterator<Item = &'a Thing> {
    let sun = things.iter().find(|t| t.who == Who::Sun);
    let to = sun.map_or(DVec3::ZERO, |s| s.r - view.eye);
    let edge = sun.map_or(-1.0, |s| to.dot(to) - s.radius * s.radius);
    let eye = view.eye;
    things.iter().filter(move |t| {
        let d = t.r - eye;
        let along = d.normalize_or_zero().dot(to);
        !t.star && along > 0.0 && along * along > edge && d.length_squared() < edge
    })
}

/// The small worlds that stand before the disc of the Sun: where, their radii in pixels, and
/// how dark they are. They turn their night side to us, so they are dark dots, as Venus is
/// when it passes. A larger one is drawn as it is.
pub fn transits(view: &View, things: &[Thing]) -> Vec<([f64; 2], f64, f64)> {
    let dark = |t: &Thing| {
        let own = matches!(t.who, Who::Run(_) | Who::Drawn(_)) && t.face.is_some();
        let (radius, scale) = (view.pixels(t), (view.size[1] / 1080.0).max(0.75));
        let x = ((radius / scale - 1.6) / 2.0).clamp(0.0, 1.0);
        let dark = 1.0 - x * x * (3.0 - 2.0 * x);
        let at = view.place(t.r).filter(|_| own && dark > 0.0)?;
        Some(([at[0], at[1]], radius, dark))
    };
    before_the_disc(view, things).filter_map(dark).collect()
}

/// Today's Sun is brighter than the near one. So that one begins as bright, and comes to
/// its own light while the player gets nearer.
fn exposure(disc: f64) -> f32 {
    let x = ((disc - FROM[1]) / (OWN_LIGHT - FROM[1])).clamp(0.0, 1.0);
    (FAR_LIGHT + (1.0 - FAR_LIGHT) * x * x * (3.0 - 2.0 * x)) as f32
}

/// Angle on the Sun from below the eye to a little before the edge that is seen.
fn edge(view: &View, radius: f64) -> f64 {
    (radius / view.eye.length()).min(1.0).acos() - 0.012
}

#[cfg(test)]
#[path = "sun_near_tests.rs"]
mod tests;
