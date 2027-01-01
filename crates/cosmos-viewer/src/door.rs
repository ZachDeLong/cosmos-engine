//! The door at Saturn (docs/FLIGHT.md section 3 and step 4, ADR-063): the painted ring
//! turns into one of particles, at the same place, camera and date, and back.
//!
//! The ring loads while one flies there. Going in swaps the window over: the ring's own
//! run, panel and camera take the place of what the window had before, and the belt
//! waits (`belt_mode::visit`). The first picture inside is the last one outside, and in
//! half a second the particles take over from the paint. On the way out it is the other
//! way round.
//!
//! **One date.** The ring counts its own steps. A [`Visit`] says on which day it was at
//! which step, so the day in the ring follows, and the belt goes on from there.

use crate::belt_mode::{Ask, BeltMode};
use crate::camera::Camera;
use crate::hand::NEW;
use crate::hud::{self, ACCENT, DIM};
use crate::kernels::{Kernel, Smith};
use crate::loading::{Job, Loader, News};
use crate::presets::SATURN;
use crate::render::ring_draw::Grains;
use crate::render::ring_draw::{RingNow, left_to_paint, today};
use crate::render::ring_map::{self, FROM, Ice, THROWN_TO};
use crate::render::thrown::{self, Line};
use crate::render::{FrameUniform, Onto, Renderer, Theme};
use crate::room::{self, Way};
use crate::saturn::{Frame, RING_NEAR};
use crate::sim::{Clock, MoonChange, unused_path, write_file};
use crate::{Gfx, MOON_DISC, opening};
use cosmos_core::journey::{self, Journey};
use cosmos_core::replay::{MOVE_R_MAX, Replay};
use cosmos_core::saturn::{self, unit_days};
use cosmos_gpu::GpuContext;
use cosmos_gpu::asleep::{Asleep, has_room};
use cosmos_gpu::compact::{UNITS, disc_radius};
use cosmos_gpu::render::SharedAllocation;
use cosmos_gpu::ring_count::Grid;
use cosmos_gpu::ring_session::compact_need;
use cosmos_reference::belt_run::Goal;
use cosmos_reference::moons::Moon;
use egui::RichText;
use glam::DVec3;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

/// Seconds in which the particles take over from the paint.
pub const TURNS: f64 = 0.5;
/// From how far the door can be opened, in kilometres from Saturn's middle, and how far
/// out the wheel leads back out, in the ring's units: 1.4 million kilometres.
pub const NEAR_KM: f64 = 1_300_000.0;
pub const FAR: f32 = 8.7;
/// Particles of the ring at Saturn: on a card of its own, and on built-in graphics.
const MANY: usize = 10_000_000;
const SOME: usize = 1_000_000;

/// What the belt's window says about the way into the ring.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Sign {
    #[default]
    None,
    /// The ring is on its way: how far, from 0 to 1.
    Loading(f32),
    Open {
        /// The day on which it was left, if somebody has been there.
        left: Option<String>,
    },
    /// There is no ring, and why. So many particles would fit.
    Shut { why: String, fewer: Option<usize> },
    /// The belt is back in time.
    Behind,
}

/// What the player asks for at the door.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knock {
    Enter,
    Fewer(usize),
    ToTheEnd,
}

/// What a script does inside the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Throw a moon from beside the ring: how fast inward and forward, beside its circle's speed
    /// of 1, and of which mass, if not the usual one.
    Throw([f64; 2], Option<f64>),
    Clip,
    Leave,
}

impl Cue {
    pub const USAGE: &str = "SECOND:throw=INWARD,FORWARD[,MASS], clip or leave";

    pub fn parse(text: &str) -> Option<(f64, Self)> {
        let (at, what) = text.split_once(':')?;
        let cue = match what.split_once('=') {
            Some(("throw", rest)) => {
                let all: Option<Vec<f64>> = rest.split(',').map(|x| x.parse().ok()).collect();
                match all?[..] {
                    [inward, forward] => Self::Throw([inward, forward], None),
                    [inward, forward, mass] => Self::Throw([inward, forward], Some(mass)),
                    _ => return None,
                }
            }
            None if what == "clip" => Self::Clip,
            None if what == "leave" => Self::Leave,
            _ => return None,
        };
        let at = at.parse().ok().filter(|x: &f64| x.is_finite())?;
        Some((at, cue))
    }
}

/// From when to when somebody was in the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    /// The ring's step at the start, and the day then. Without a day there is none.
    pub from: u64,
    pub date: Option<f64>,
    /// Days since the belt began to wait: 0, or more if the ring was begun again.
    pub after: f64,
    /// The ring's step when they left.
    pub to: Option<u64>,
}

impl From<&journey::Visit> for Visit {
    fn from(v: &journey::Visit) -> Self {
        Self {
            from: v.from,
            date: v.date,
            after: 0.0,
            to: Some(v.to),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    /// Among the planets.
    #[default]
    Outside,
    Inside,
    /// The paint takes over again. Was the ring paused before?
    Leaving {
        paused: bool,
    },
}

/// What the window had before somebody went in.
struct Front {
    clock: Clock,
    display: hud::Display,
    camera: Camera,
    opening: Option<&'static opening::Opening>,
}

#[derive(Default)]
pub struct Door {
    stage: Stage,
    /// Makes the ring beside the window.
    loader: Loader,
    /// The ring, while nobody is in it, and its panel.
    ring: Option<(Box<Clock>, hud::Display)>,
    /// How far [`Self::warm_up`] is: with how many moons, and which kernel.
    warm: (usize, usize),
    smith: Option<Smith>,
    /// It is in ordinary memory, or on its way there or back.
    asleep: Option<Asleep>,
    /// How many bytes the card has in all, in place of what it says: what other programs
    /// take is none of a test's business.
    #[cfg(test)]
    pub card: Option<u64>,
    front: Option<Box<Front>>,
    /// Which of the belt's runs this belongs to ([`BeltMode::journeys`]).
    of: u32,
    /// The ring is another one from now on: what undo has kept of its runs is of no use.
    pub forgets: bool,
    /// The ring as a file has it, until it is needed.
    saved: Option<Arc<Replay>>,
    /// Particles asked for, if not the usual number.
    count: Option<usize>,
    refused: Option<(String, Option<usize>)>,
    /// How much of the ring is drawn from its particles, 0 to 1.
    real: f64,
    /// The ring and its moons as they were left, and whether they are what is painted:
    /// before the first visit the ring is as it was measured.
    left: (RingNow, Vec<(u32, DVec3, f64)>),
    shows_left: bool,
    /// The map that is made from them on the way out.
    map: Option<Receiver<RingNow>>,
    /// The moon in the player's hand ([`crate::hand`]): its number, its place in the
    /// ring's units, and its mass.
    pub hand: Option<(u32, [f64; 2], f64)>,
    /// The line around the moon that is held or pointed at.
    pub outline: Line,
    /// Seconds since somebody came in, and in all visits together.
    since: f64,
    lived: f64,
    /// Days that the belt has waited.
    days: f64,
    /// How much the ring still has the fine structure that it was measured with: all of
    /// it until somebody throws a moon.
    as_measured: f64,
    visits: Vec<Visit>,
    /// What is real here is told.
    about: bool,
    /// How wide the line with the ways out was, in points.
    line: f32,
}

impl Door {
    /// Whose ring is made with what `loader` has got ready.
    pub fn beside(loader: &Loader) -> Self {
        Self {
            loader: loader.beside(),
            ..Self::default()
        }
    }

    /// So many particles from the next ring on.
    #[cfg(test)]
    pub fn ask_for(&mut self, particles: usize) {
        self.count = Some(particles);
    }

    #[cfg(test)]
    pub fn save_for_tests(&mut self, w: &mut Window, path: &Path) {
        self.save(w, path);
    }

    #[cfg(test)]
    pub fn visits_for_tests(&self) -> &[Visit] {
        &self.visits
    }

    #[cfg(test)]
    pub fn is_asleep_for_tests(&self) -> bool {
        self.asleep.is_some()
    }

    #[cfg(test)]
    pub fn ring_for_tests(&self) -> Option<&Clock> {
        Some(&self.ring.as_ref()?.0)
    }

    pub fn is_inside(&self) -> bool {
        self.stage != Stage::Outside
    }

    pub fn is_leaving(&self) -> bool {
        matches!(self.stage, Stage::Leaving { .. })
    }

    /// Whether the picture is between paint and particles.
    pub fn is_turning(&self) -> bool {
        self.is_leaving() || self.is_inside() && self.real < 1.0
    }

    /// The day on which a visit ended, if it has.
    fn end_of(v: &Visit, dt: f64) -> Option<f64> {
        let steps = v.to?.saturating_sub(v.from) as f64;
        Some(v.date? + steps * dt * unit_days())
    }

    /// Of the ring's steps, wherever that is.
    fn dt(&self) -> Option<f64> {
        match (&self.saved, &self.ring) {
            (Some(replay), _) => Some(replay.header().dt),
            (None, Some((clock, _))) => Some(clock.dt()),
            (None, None) => None,
        }
    }

    /// Days in the ring since the last visit began, `tau` after its present step.
    fn days(&self, clock: &Clock, tau: f64) -> f64 {
        let (from, after) = self.visits.last().map_or((0, 0.0), |v| (v.from, v.after));
        let steps = clock.run.tick() as f64 - from as f64;
        after + (steps * clock.dt() + tau).max(0.0) * unit_days()
    }

    fn usual(ctx: &GpuContext) -> usize {
        match ctx.adapter.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => MANY,
            _ => SOME,
        }
    }

    fn sign(&self, belt: &BeltMode) -> Sign {
        let near = belt.saturn_km().is_some_and(|km| km < NEAR_KM);
        if !belt.is_for_saturn() || !near || belt.flies() {
            return Sign::None;
        }
        if belt.is_behind() {
            return Sign::Behind;
        }
        if let Some((why, fewer)) = &self.refused {
            return Sign::Shut {
                why: why.clone(),
                fewer: *fewer,
            };
        }
        let cold = self.warm.0 < WARM;
        if self.ring.is_none() || self.asleep.is_some() || self.map.is_some() || cold {
            let share = self.loader.shown().map_or(0.0, |s| s.share);
            return Sign::Loading(share);
        }
        let left = self.visits.last().zip(self.dt());
        let left = left.and_then(|(v, dt)| Self::end_of(v, dt));
        Sign::Open {
            left: left.map(|day| belt.day_text(day)),
        }
    }
}

/// What the window has that the door reads and changes: that of [`Gfx`], or a test's.
pub struct Window<'a> {
    pub ctx: &'a GpuContext,
    pub belt: &'a mut BeltMode,
    pub clock: &'a mut Clock,
    pub display: &'a mut hud::Display,
    pub camera: &'a mut Camera,
    pub opening: &'a mut Option<&'static opening::Opening>,
    pub renderer: &'a mut Renderer,
    pub size: (u32, u32),
}

/// Where [`Door::warm_up`] is done.
const WARM: usize = 4;

/// What is said when the belt goes on from before the end of a visit.
pub const UNDONE: &str = "You went back to before you were done in Saturn's ring. What you did \
                          there has not happened, and the ring is as Cassini measured it.";

/// How far out a script lets a moon go, in the ring's units: as far as a throw may begin.
const BESIDE: f64 = MOVE_R_MAX;
/// Seconds for which the window says where one is.
const SAYS: f64 = 12.0;

/// Distances and angles of a map from `n` particles: finer than they are close is no use.
fn grid(n: usize) -> Grid {
    let (wide, round) = match n {
        5_000_000.. => (4096, 1024),
        2_000_000.. => (2048, 1024),
        _ => (2048, 512),
    };
    Grid {
        from: FROM / saturn::KM,
        to: THROWN_TO / saturn::KM,
        wide,
        round,
    }
}

/// The moons of `clock` for the belt's window: number, place and radius.
pub fn moons_of(clock: &Clock, tau: f64) -> Vec<(u32, DVec3, f64)> {
    let one = |m: &Moon| {
        let at = DVec3::new(m.r.x, m.r.y, m.r.z);
        (m.id, at, disc_radius(MOON_DISC, m.gm) as f64)
    };
    clock.sim().shown_moons(tau).iter().map(one).collect()
}

/// Whether a map that was asked for has come, or none was.
#[derive(Clone, Copy, PartialEq)]
enum Taken {
    Yes,
    No,
}

/// Count the particles of `clock` as they are shown, and make a map of them on another
/// thread.
pub fn map_of(ctx: &GpuContext, clock: &Clock) -> Option<Receiver<RingNow>> {
    let grid = grid(clock.n);
    let count = clock.sim().count(&ctx.client, grid, clock.tau())?;
    let hides = saturn::hides_km2(clock.n);
    let (tell, map) = channel();
    let thread = std::thread::Builder::new().name(crate::fatal::RING_MAP.into());
    let _ = thread.spawn(move || {
        crate::turns::after_the_picture();
        let size = (grid.wide, grid.round);
        let laid = |km| today().ice_at(km).min(saturn::THICKEST);
        let count = ring_map::one_each(size, &count, hides, laid);
        let mut ice = Ice::evened(size, &count, hides, left_to_paint);
        if let Ok(ice) = &mut ice {
            ice.with_ringlets(laid);
        }
        // Without a map the door closes on the old one.
        ice.map(|ice| tell.send(RingNow::filled(ice)))
    });
    Some(map)
}

impl Door {
    /// Before each frame of the belt: load the ring while somebody is on the way to it,
    /// put up what the door says, and open it if they ask for that. Says whether it has
    /// been opened: then the next frame is the ring's, with the same picture.
    pub fn tend(&mut self, w: &mut Window) -> bool {
        self.keep_to_the_journey(w);
        self.share_the_card(w);
        if let Some((job, news)) = self.loader.news() {
            match news {
                News::Done(Ok(clock)) => {
                    if let Job::Resume(_) = job {
                        self.saved = None;
                        // It is painted as it was left.
                        self.map = map_of(w.ctx, &clock);
                        self.left.1 = moons_of(&clock, 0.0);
                        self.shows_left = false;
                    }
                    self.ring = Some((clock, at_saturn(w.display)));
                }
                News::Done(Err(e)) => self.refused = Some((e, None)),
                News::StandIn(_) => {}
            }
            self.loader.dropped(true);
        }
        self.warm_up(w);
        if self.take_map(w.belt) == Taken::No && matches!(w.belt.knocks, Some(Knock::Enter)) {
            // The paint would be another ring than the one behind it.
            return false;
        }
        self.paint_for_the_day(w.belt);
        w.belt.door = self.sign(w.belt);
        if self.has_been_there() && w.belt.asked == Some(Ask::Save) {
            w.belt.asked = None;
            let path = w.belt.journey_path();
            self.save(w, &path);
        }
        match w.belt.knocks.take() {
            Some(Knock::Enter) if matches!(w.belt.door, Sign::Open { .. }) => {
                if w.belt.may_wait() {
                    return self.enter(w);
                }
                // In a moment, when the belt has caught up.
                w.belt.knocks = Some(Knock::Enter);
            }
            // Whoever is in a hurry goes in as soon as they are there.
            Some(Knock::Enter)
                if w.belt.is_for_saturn()
                    && matches!(w.belt.door, Sign::None | Sign::Loading(_)) =>
            {
                w.belt.knocks = Some(Knock::Enter);
            }
            Some(Knock::ToTheEnd) => w.belt.asked = Some(Ask::Go(Goal::ON)),
            Some(Knock::Fewer(n)) => (self.count, self.refused) = (Some(n), None),
            _ => {}
        }
        false
    }

    /// Each kernel takes the window's own device a while the first time, and there are a
    /// dozen. So they are made ready before the door opens, one a frame: those for a ring
    /// with nobody in it, those for the first throw, and then all that a picture needs.
    fn warm_up(&mut self, w: &Window) {
        let Some((clock, display)) = self.ring.as_ref().filter(|_| self.asleep.is_none()) else {
            return;
        };
        let (sim, client) = (clock.sim(), &w.ctx.client);
        let (moons, form) = self.warm;
        crate::frame_log::note_if(moons <= 3, crate::frame_log::What::Kernels);
        let more = match moons {
            // Saturn's ring has a moon of its own, and gets another with the first throw.
            0..=2 => {
                let smith = self.smith.get_or_insert_with(|| Smith::new(w.ctx));
                let Some(more) = smith.finished() else {
                    return smith.order(Kernel::of(sim, moons, form, false));
                };
                more
            }
            3 => {
                let frame = w.belt.saturn().and_then(Frame::of);
                if let Some(frame) = frame {
                    let mut camera = Camera::new();
                    camera.now = frame.pose(&w.belt.view(w.size)).0;
                    let tau = 0.5 * form as f64 * clock.dt();
                    let light = crate::light_view(&camera, display, w.size, tau, true);
                    let _ = sim.image(client, light);
                }
                form == 0
            }
            _ => return self.smith = None,
        };
        self.warm = if more {
            (moons, form + 1)
        } else {
            (moons + 1, 0)
        };
    }

    /// Nothing of the belt is in the picture.
    pub fn is_all_ring(&self) -> bool {
        self.stage == Stage::Inside && self.real >= 1.0
    }

    /// [`Self::warm_up`] is done.
    pub fn is_warm(&self) -> bool {
        self.warm.0 >= WARM
    }

    /// Free bytes of the card.
    fn free(&self, ctx: &GpuContext) -> Option<u64> {
        let free = room::free(ctx);
        #[cfg(test)]
        let free = match self.card {
            Some(all) => Some(all.saturating_sub(room::reserved(ctx))),
            None => free,
        };
        free
    }

    /// See to it that whoever is on the screen, or soon will be, has room on the card: the
    /// ring at Saturn and on the way there, and otherwise the belt. A piece a frame.
    fn share_the_card(&mut self, w: &mut Window) {
        if !w.belt.is_for_saturn() {
            return self.give_back(w);
        }
        let loads = self.loader.is_loading();
        if self.refused.is_some()
            || loads
            || self.ring.is_some() && self.asleep.is_none()
            // A file is seen to its end first, as fast as the player likes.
            || w.belt.is_behind()
        {
            return;
        }
        let n = match (&self.ring, &self.saved) {
            (Some((clock, _)), _) => clock.n,
            (_, Some(replay)) => replay.header().tracers as usize,
            _ => self.count.unwrap_or_else(|| Self::usual(w.ctx)),
        };
        // The belt is still on its way to ordinary memory.
        if w.belt.is_asleep() && w.belt.sleep_some() == Ok(true) {
            return;
        }
        // Of a ring that is there a part may be back already.
        let need = match &self.asleep {
            Some(asleep) => compact_need(0) + asleep.bytes(),
            None => compact_need(n as u64),
        };
        let way = room::for_bytes(need, w.belt.books(self.free(w.ctx)));
        match way {
            Way::Fits => {}
            Way::Moments(keep) => w.belt.give_moments(keep),
            // While one flies there the belt is still to be seen.
            Way::Sleeps if w.belt.flies() || !w.belt.may_wait() => return,
            Way::Sleeps => {
                if let Err(e) = w.belt.sleep_some() {
                    self.refused = Some((e, None));
                }
                return;
            }
            Way::Never(fewer) => {
                self.refused = Some((room::too_little(n, fewer), fewer));
                return;
            }
        }
        match (&mut self.ring, &mut self.asleep) {
            (Some((clock, _)), Some(asleep)) => {
                let ring = clock.run.waiting_backend_mut();
                if !ring.wake(w.ctx, asleep) {
                    self.asleep = None;
                }
            }
            _ => {
                let job = match &self.saved {
                    Some(replay) => Job::Resume(Arc::clone(replay)),
                    None => Job::Start(n, SATURN),
                };
                self.loader.start(w.ctx, w.clock, job, true);
            }
        }
    }

    /// Another run of the belt is another journey, with the ring that its file brought or
    /// with none. And whoever goes back in it to before the end of a visit, and on from
    /// there another way, has not made that visit.
    fn keep_to_the_journey(&mut self, w: &mut Window) {
        if self.of != w.belt.journeys {
            let count = self.count;
            let loader = self.loader.beside();
            *self = Self {
                of: w.belt.journeys,
                forgets: true,
                count,
                loader,
                #[cfg(test)]
                card: self.card,
                ..Self::default()
            };
        }
        if let Some(place) = w.belt.brought.take() {
            self.visits = place.visits.iter().map(Visit::from).collect();
            self.saved = Some(Arc::new(place.ring));
        }
        let Some(now) = w.belt.date_reached().filter(|_| w.belt.is_live()) else {
            return;
        };
        // The calendar is good to some minutes after a visit.
        let late = |v: &Visit| {
            let end = self.dt().and_then(|dt| Self::end_of(v, dt));
            end.or(v.date).is_some_and(|d| d > now + 0.02)
        };
        if self.visits.iter().any(late) {
            // What of it came before cannot be cut out of the ring's run, so it is as if
            // nobody had been there.
            (self.ring, self.asleep, self.saved) = (None, None, None);
            self.forgets = true;
            self.visits.clear();
            (self.left, self.map) = (Default::default(), None);
            w.belt.note(UNDONE);
        }
    }

    /// A belt that is back in time before the first visit has the ring that was there then.
    fn paint_for_the_day(&mut self, belt: &mut BeltMode) {
        let first = self.visits.first().and_then(|v| v.date);
        let before = belt.is_behind() && belt.date().zip(first).is_some_and(|(d, f)| d < f);
        let shows = self.has_been_there() && !before;
        if shows != self.shows_left {
            self.shows_left = shows;
            let (ring, moons) = match shows {
                true => self.left.clone(),
                false => Default::default(),
            };
            belt.set_ring(ring);
            belt.put_moons(moons);
            belt.put_line(None);
        }
    }

    fn has_been_there(&self) -> bool {
        !self.visits.is_empty()
    }

    /// Paint the ring by the map that was made of it, once that is there.
    fn take_map(&mut self, belt: &mut BeltMode) -> Taken {
        let Some(map) = &self.map else {
            return Taken::Yes;
        };
        match map.try_recv() {
            Ok(ring) => {
                self.left.0 = ring.clone();
                belt.set_ring(ring);
            }
            Err(TryRecvError::Empty) => return Taken::No,
            // The old paint stays.
            Err(TryRecvError::Disconnected) => {}
        }
        self.map = None;
        Taken::Yes
    }

    /// The belt, the ring and when somebody was in it, into one file.
    fn save(&mut self, w: &mut Window, path: &Path) {
        let path = unused_path(path);
        let done = self.whole(w).and_then(|journey| {
            write_file(&path, &journey.encode())?;
            let n = journey.saturn.map_or(0, |p| p.visits.len());
            let visits = if n == 1 { "visit" } else { "visits" };
            let shown = path.display();
            Ok(format!(
                "saved the belt and {n} {visits} to Saturn's ring in {shown}"
            ))
        });
        if self.is_inside() {
            if done.is_ok() {
                w.display.run_path = path.display().to_string();
            }
            w.display.file_status = Some(match &done {
                Ok(text) => (true, text.clone()),
                Err(e) => (false, e.clone()),
            });
        }
        w.belt.was_saved(&path, done);
    }

    fn whole(&self, w: &mut Window) -> Result<Journey, String> {
        let inside = self.is_inside();
        let ring = match (&self.saved, &self.ring) {
            (Some(replay), _) => (**replay).clone(),
            (None, Some((clock, _))) => clock.run.replay().map_err(|e| e.to_string())?,
            (None, None) if inside => w.clock.run.replay().map_err(|e| e.to_string())?,
            (None, None) => return Err("the ring is still on its way".into()),
        };
        let end = ring.final_tick();
        let one = |v: &Visit| journey::Visit {
            from: v.from,
            to: v.to.unwrap_or(end),
            date: v.date,
        };
        let mut own = self.visits.clone();
        keep_order(&mut own, end);
        let visits: Vec<_> = own.iter().map(one).collect();
        let (belt, mut ahead) = w.belt.for_a_journey()?;
        // A belt that is back in time was as far on as the last visit at least.
        if let (Some(v), Some(over)) = (visits.last(), w.belt.end_date())
            && let Some(date) = v.date
        {
            let stayed = (v.to - v.from) as f64 * ring.header().dt * unit_days();
            ahead = ahead.max(date + stayed - over);
        }
        let journey = Journey {
            belt,
            ahead,
            saturn: Some(journey::Place { visits, ring }),
        };
        journey.check().map_err(|e| e.to_string())?;
        Ok(journey)
    }

    /// Somebody flies away from Saturn: a belt that sleeps wakes up. If it has no room
    /// beside the ring, that goes to ordinary memory, or if nothing was done to it, for
    /// good: it would be the same again.
    fn give_back(&mut self, w: &mut Window) {
        // Perhaps there is more room the next time.
        self.refused = None;
        if !w.belt.is_asleep() {
            return;
        }
        self.loader.cancel();
        let fits = self.free(w.ctx).is_none_or(|free| free > w.belt.needs());
        if !fits && let Some((clock, _)) = &mut self.ring {
            if clock.sim().edits.is_empty() && !clock.looking_back() && self.asleep.is_none() {
                (self.ring, self.forgets) = (None, true);
                self.visits.clear();
                return;
            }
            let bytes = clock.held();
            if self.asleep.is_none() && !has_room(bytes) {
                w.belt.stay_asleep();
                return;
            }
            let asleep = self.asleep.get_or_insert_default();
            if clock.run.waiting_backend_mut().sleep(w.ctx, asleep) {
                return;
            }
        }
        w.belt.wake_some(w.ctx);
    }

    /// The painted ring turns into the one of particles.
    fn enter(&mut self, w: &mut Window) -> bool {
        let frame = w.belt.saturn().and_then(Frame::of);
        let (Some(frame), Some((mut clock, display))) = (frame, self.ring.take()) else {
            return false;
        };
        let clock_is_new = clock.sim().edits.is_empty();
        let (pose, roll) = frame.pose(&w.belt.view(w.size));
        let mut camera = Camera::new();
        (camera.now, camera.goal, camera.roll) = (pose, pose, roll);
        // Time goes on as fast as it went outside, and by and by at the ring's own pace.
        clock.paused = w.belt.paused;
        clock.speed = (w.belt.ring_pace() / std::f64::consts::TAU).clamp(0.01, 300.0);
        clock.ease_to_usual_speed();
        self.visits.push(Visit {
            from: clock.run.tick(),
            date: w.belt.date(),
            after: w.belt.waited(),
            to: None,
        });
        w.belt.wait();
        self.front = Some(Box::new(Front {
            clock: std::mem::replace(w.clock, *clock),
            display: std::mem::replace(w.display, display),
            camera: std::mem::replace(w.camera, camera),
            opening: w.opening.take(),
        }));
        self.as_measured = if clock_is_new { 1.0 } else { 0.0 };
        (self.stage, self.real, self.since) = (Stage::Inside, 0.0, 0.0);
        (self.map, self.hand) = (None, None);
        true
    }

    /// Begin to leave: the ring stands still, and once a map of it is there the paint
    /// takes over.
    pub fn leave(&mut self, w: &mut Window) {
        if self.stage != Stage::Inside {
            return;
        }
        // A run that is on its way to another moment stops where it is.
        w.clock.cancel_seek();
        let paused = std::mem::replace(&mut w.clock.paused, true);
        self.stage = Stage::Leaving { paused };
        self.hand = None;
        self.paint_as_it_is(w);
    }

    /// Have the ring outside painted as the one inside is now.
    fn paint_as_it_is(&mut self, w: &mut Window) {
        // Nobody has done anything to it: it is as it was measured.
        match w.clock.sim().edits.is_empty() {
            true => {
                self.left.0 = RingNow::default();
                w.belt.set_ring(RingNow::default());
            }
            false => self.map = map_of(w.ctx, w.clock),
        }
    }

    /// The paint has taken over: back among the planets.
    fn come_out(&mut self, w: &mut Window, paused: bool) {
        let Some(front) = self.front.take() else {
            return;
        };
        let clock = std::mem::replace(w.clock, front.clock);
        let display = std::mem::replace(w.display, front.display);
        (*w.camera, *w.opening) = (front.camera, front.opening);
        if let Some(v) = self.visits.last_mut() {
            v.to = Some(clock.run.tick());
        }
        keep_order(&mut self.visits, clock.run.tick());
        self.left.1 = moons_of(&clock, clock.tau());
        w.belt.put_moons(self.left.1.clone());
        w.belt.put_line(None);
        self.shows_left = true;
        self.ring = Some((Box::new(clock), display));
        self.stage = Stage::Outside;
        w.belt.paused = paused;
        w.belt.wait_no_more();
    }

    /// The part of a frame in the ring that brings the way in or out a little further.
    /// Says whether the window is still in the ring.
    pub fn turn(&mut self, w: &mut Window, dt: f64) -> bool {
        let step = dt.min(0.05) / TURNS;
        self.since += dt;
        if self.is_inside() && w.belt.saturn().is_none() {
            // The Sun has swallowed Saturn, or it is gone in another way. There is nothing
            // left to be in, or to wait for.
            let paused = match self.stage {
                Stage::Leaving { paused } => paused,
                _ => w.clock.paused,
            };
            w.clock.cancel_seek();
            self.paint_as_it_is(w);
            (self.real, self.hand) = (0.0, None);
            self.come_out(w, paused);
            // The belt says how it went once it has got there, which can take a while.
            w.belt.note("Saturn is gone, and its ring with it.");
            return false;
        }
        if self.is_leaving() {
            // The map is of the moment when they left: nothing happens to the ring now.
            w.clock.paused = true;
            w.clock.pending_moons.clear();
            w.clock.pending_gm = None;
        }
        if self.take_map(w.belt) == Taken::No {
            return true;
        }
        match self.stage {
            Stage::Outside => return false,
            Stage::Inside => self.real = (self.real + step).min(1.0),
            // The map goes to the card in parts.
            Stage::Leaving { .. } if !w.renderer.has_ring(w.belt.ring()) => {}
            Stage::Leaving { paused } => {
                self.real = (self.real - step).max(0.0);
                if self.real == 0.0 {
                    self.come_out(w, paused);
                    return false;
                }
            }
        }
        true
    }

    /// Tell what waits outside where the ring and its camera have got to.
    pub fn lead(&mut self, w: &mut Window, dt: f64, tau: f64) {
        // By and by, so that nobody sees it go.
        let to = if w.clock.sim().edits.is_empty() {
            1.0
        } else {
            0.0
        };
        let far = to - self.as_measured;
        self.as_measured += far.clamp(-dt / 8.0, dt / 8.0);
        self.days = self.days(w.clock, tau);
        let days = self.days;
        let mut moons = moons_of(w.clock, tau);
        if let Some((id, [x, y], gm)) = self.hand {
            moons.retain(|m| m.0 != id);
            let radius = disc_radius(MOON_DISC, gm) as f64;
            let id = if id == NEW {
                w.clock.run.next_moon()
            } else {
                id
            };
            moons.push((id, DVec3::new(x, y, 0.0), radius));
        }
        w.belt.put_moons(moons);
        w.belt.put_line(self.outline);
        let marks = w.clock.sim().shown_impacts(tau);
        let marks = marks.map(|m| thrown::marks(&m, tau));
        w.belt.put_marks(marks.unwrap_or_default());
        let (camera, size) = (&*w.camera, w.size);
        w.belt
            .wait_on(days, w.clock.paused, |frame| frame.view(camera, size));
        w.belt.live(dt);
    }

    /// Another run of the ring has begun while one is in it: the day goes on, and what
    /// was before is no more.
    pub fn begin_again(&mut self, w: &Window) {
        self.visits = vec![Visit {
            from: w.clock.run.tick(),
            date: w.belt.date(),
            after: self.days,
            to: None,
        }];
        self.hand = None;
    }

    /// A place beside the ring from where a script throws a moon, where one can see it: once
    /// the ring is there and could take one.
    pub fn place_beside(&self, w: &Window) -> Option<[f64; 2]> {
        let could = self.stage == Stage::Inside
            && self.real == 1.0
            && w.clock.pending_moons.is_empty()
            && w.clock.can_add_moon();
        let frame = w.belt.saturn().and_then(Frame::of).filter(|_| could)?;
        let view = frame.view(w.camera, w.size);
        let size = [w.size.0 as f64, w.size.1 as f64];
        let one = |k: u32| {
            let (s, c) = (k as f64 / 48.0 * std::f64::consts::TAU).sin_cos();
            let at = [BESIDE * c, BESIDE * s];
            let r = frame.place(DVec3::new(at[0], at[1], 0.0));
            let [x, y, _] = view.place(r)?;
            let (x, y) = (x / size[0], y / size[1]);
            // Above the bottom row and not behind Saturn.
            let to = r - view.eye;
            let near = (frame.r - view.eye).dot(to) / to.length_squared();
            let miss = (view.eye + to * near.clamp(0.0, 1.0) - frame.r).length();
            let open = miss > 1.05 * saturn::DISC * crate::saturn::LONG;
            let seen = (0.05..0.95).contains(&x) && (0.12..0.8).contains(&y);
            (open && seen).then(|| (at, (x - 0.3).hypot(y - 0.7)))
        };
        let best = (0..48).filter_map(one).min_by(|a, b| a.1.total_cmp(&b.1));
        best.map(|b| b.0)
    }

    /// Draw Saturn with the ring of particles, `tau` after the present step.
    pub fn draw(
        &self,
        w: &mut Window,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        tau: f64,
        last: Option<Rc<SharedAllocation>>,
    ) -> Vec<Rc<SharedAllocation>> {
        let (ctx, size) = (w.ctx, w.size);
        let bytes = size.0 as u64 * size.1 as u64 * 8;
        // The window may have another size by now.
        let image = last.filter(|i| i.size() >= bytes).unwrap_or_else(|| {
            let light = crate::light_view(w.camera, w.display, size, tau, true);
            let image = w.clock.sim().image(&ctx.client, light);
            Rc::new(SharedAllocation::of_handle(
                ctx,
                &image.expect("a large ring"),
            ))
        });
        let d = &*w.display;
        let usual = hud::Display::default();
        let mark = Theme::Saturn.mark().to_array();
        let grains = Grains {
            real: self.real as f32,
            hides_km2: saturn::hides_km2(w.clock.n),
            units: UNITS,
            grain: self.real as f32,
            radial: d.color_mode == 1,
            size,
            mark: d.tint.then_some(mark),
            brightness: d.intensity / usual.intensity,
            as_measured: self.as_measured as f32,
        };
        let aspect = size.0 as f32 / size.1 as f32;
        let (view_proj, right, up) = w.camera.matrices_from(aspect, RING_NEAR);
        let frame = FrameUniform {
            view_proj,
            right,
            up,
            viewport: [size.0 as f32, size.1 as f32],
            sprite_px: 1.0,
            tau: 0.0,
            intensity: 1.0,
            color_mode: 0.0,
            color_gain: 1.0,
            exposure: d.exposure / usual.exposure,
            line: [0.45, 0.55, 0.75, 0.35 * self.real as f32],
            light: 0.0,
        };
        let onto = Onto {
            device: &ctx.device,
            queue: &ctx.queue,
            encoder: &mut *encoder,
            view,
            size,
        };
        let theme = std::mem::replace(&mut w.renderer.theme, Theme::Belt);
        w.renderer.turn = 0.0;
        let dust = w.belt.paint_saturn(
            ctx,
            w.renderer,
            onto,
            frame,
            (grains, image.binding(bytes)),
            d.show_orbit,
            1.0 - self.real,
        );
        w.belt.painted_saturn(Some(encoder));
        w.renderer.theme = theme;
        std::iter::once(image).chain(dust.map(Rc::new)).collect()
    }
}

impl Gfx {
    /// The door, and what it works on.
    fn door(&mut self) -> Option<(&mut Door, Window<'_>)> {
        let window = Window {
            ctx: &self.ctx,
            belt: self.belt.as_mut()?,
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut self.opening,
            renderer: &mut self.renderer,
            size: (self.config.width, self.config.height),
        };
        Some((&mut self.door, window))
    }

    /// [`Door::tend`], before each frame of the belt.
    pub fn tend_door(&mut self) -> bool {
        let Some((door, mut window)) = self.door() else {
            return false;
        };
        let entered = door.tend(&mut window);
        if std::mem::take(&mut self.door.forgets) {
            self.past[1] = Default::default();
        }
        if entered {
            self.new_in_the_window();
            if self.door.is_warm() {
                self.ready[1][0] = crate::kernels::Ready::up_to(2);
            }
        }
        entered
    }

    /// Begin to leave the ring, if one is in it.
    pub fn leave_ring(&mut self) {
        if self.door.is_inside() && !self.door.is_leaving() {
            // Esc stops only this first. Other ways out do not wait for it.
            self.stop_loading();
            self.end_aim_and_drag();
            let (door, mut window) = self.door().expect("the belt waits");
            door.leave(&mut window);
        }
    }

    /// [`Door::turn`].
    pub fn turn_ring(&mut self, dt: f64) -> bool {
        let Some((door, mut window)) = self.door() else {
            return false;
        };
        let stays = door.turn(&mut window, dt);
        if !stays {
            self.new_in_the_window();
        }
        stays
    }

    /// Another run is on the screen, as it was left.
    fn new_in_the_window(&mut self) {
        self.clips.forget();
        self.buttons = (false, false);
        (self.aim, self.drag, self.followed) = (None, None, None);
        self.orbit_edits = usize::MAX;
        (self.pending_physics, self.pending_place) = (None, None);
        self.pending_spray = None;
        (self.ready[1], self.others[1]) = Default::default();
        self.speed_window = (Instant::now(), self.clock.moon_periods_elapsed());
        self.last_frame = Instant::now();
        self.frame_times.clear();
    }

    /// What of `cues` is due in this frame.
    pub fn play_inside(&mut self, cues: &[(f64, Cue)], dt: f64) {
        if !self.door.is_inside() || self.door.is_leaving() {
            return;
        }
        let from = self.door.lived;
        self.door.lived += dt.min(0.1);
        let due = from..self.door.lived;
        for (_, cue) in cues.iter().filter(|c| due.contains(&c.0)) {
            match *cue {
                Cue::Throw([inward, forward], mass) => {
                    let beside = self.door().and_then(|(door, w)| door.place_beside(&w));
                    let Some([x, y]) = beside else {
                        continue;
                    };
                    self.clock.pending_moons.push(MoonChange::Add {
                        mass: mass.unwrap_or(self.display.moon_ratio),
                        pos: [x, y],
                        push: [-inward * x - forward * y, -inward * y + forward * x],
                    });
                }
                Cue::Clip => self.save_clip(),
                Cue::Leave => self.stop(),
            }
        }
    }

    /// [`Door::lead`], for a picture of `size`.
    pub fn lead_the_belt(&mut self, dt: f64, size: (u32, u32), tau: f64) {
        if let Some((door, window)) = self.door() {
            door.lead(&mut Window { size, ..window }, dt, tau);
        }
    }

    /// Save all of it from inside the ring.
    pub fn save_journey(&mut self) {
        let path = PathBuf::from(self.display.run_path.trim());
        if let Some((door, mut window)) = self.door() {
            door.save(&mut window, &path.with_extension("cosmosjourney"));
        }
    }

    /// [`Door::begin_again`], if that is what happened.
    pub fn begin_visit_again(&mut self) {
        if self.door.is_inside()
            && let Some((door, window)) = self.door()
        {
            door.begin_again(&window);
        }
    }

    /// [`Door::draw`]. `last`: the ring in the last picture, if this one has to do with that.
    pub fn draw_saturn(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        tau: f64,
        last: Option<Rc<SharedAllocation>>,
    ) -> Vec<Rc<SharedAllocation>> {
        let mut window = Window {
            ctx: &self.ctx,
            belt: self.belt.as_mut().expect("the belt waits"),
            clock: &mut self.clock,
            display: &mut self.display,
            camera: &mut self.camera,
            opening: &mut self.opening,
            renderer: &mut self.renderer,
            size,
        };
        self.door.draw(&mut window, encoder, view, tau, last)
    }
}

pub const REAL: &str = "The particles lie where Cassini measured the ice in 2008, kilometre by \
                    kilometre, and go round as fast as the real ring. The day, the light and the \
                    moons with names are real too.";
pub const NOT_REAL: &str = "Not simulated: how the pieces of ice bump into each other, Saturn's \
                        flattened shape, and the pull of its own moons. So nothing keeps the \
                        gaps open: one of your moons fills the narrow ones within days. The \
                        thin F ring is painted. Your moons are drawn some three times too \
                        large, and only their faces are those of real ones.";

impl Door {
    /// What the window says about where one is, and on which `day`, above `floor`. True:
    /// the player wants out.
    pub fn say_where(
        &mut self,
        ctx: &egui::Context,
        clock: &Clock,
        day: Option<&str>,
        floor: f32,
    ) -> bool {
        let mut leaves = false;
        let up = ctx.content_rect().bottom() - floor + 8.0;
        // Each has its own size.
        let what = ("in Saturn's ring", self.about, self.since < SAYS);
        let area =
            egui::Area::new(egui::Id::unique(what)).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -up]);
        area.show(ctx, |ui| {
            match self.about {
                true => ui.set_max_width(560.0),
                false => ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend),
            }
            let shade = egui::Color32::from_black_alpha(225);
            let frame = egui::Frame::new().fill(shade).corner_radius(4.0);
            frame.inner_margin(egui::vec2(10.0, 5.0)).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if self.about {
                        ui.label(REAL);
                        ui.label(RichText::new(NOT_REAL).color(DIM));
                    } else if self.since < SAYS {
                        let many = hud::count_text(clock.n);
                        let text = format!("You are in Saturn's ring: {many} particles.");
                        ui.label(RichText::new(text).size(15.0));
                    }
                    ui.horizontal(|ui| {
                        // In the middle, by how wide it was the last time.
                        let beside = (0.5 * (ui.available_width() - self.line)).max(0.0);
                        ui.add_space(beside);
                        if let Some(day) = day {
                            ui.label(day);
                            ui.add_space(16.0);
                        }
                        let link = |ui: &mut egui::Ui, text: &str| {
                            let text = RichText::new(text).color(ACCENT);
                            let label = egui::Label::new(text).sense(egui::Sense::click());
                            let label = ui.add(label);
                            label
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                        };
                        leaves = link(ui, "Back out to the planets (Esc)");
                        ui.add_space(16.0);
                        let text = if self.about {
                            "Close"
                        } else {
                            "What is real here?"
                        };
                        self.about ^= link(ui, text);
                        self.line = ui.min_rect().width() - beside;
                    });
                });
            });
        });
        leaves
    }
}

/// The panel for the ring at Saturn: the player's own choices, but nothing that belongs
/// to the ring in the front window.
fn at_saturn(front: &hud::Display) -> hud::Display {
    hud::Display {
        adapter: front.adapter.clone(),
        show_hud: false,
        details: false,
        show_guides: false,
        solid: true,
        wants_solid: true,
        bare: front.bare,
        run_path: crate::belt_mode::JOURNEY.into(),
        ..Default::default()
    }
}

/// Somebody has gone back in the ring to before a visit, and on from there: visits end no
/// later than the ring's record, `end`, and begin no later than they end.
fn keep_order(visits: &mut [Visit], end: u64) {
    let mut most = end;
    for v in visits.iter_mut().rev() {
        v.to = v.to.map(|to| to.min(most));
        v.from = v.from.min(v.to.unwrap_or(most));
        most = v.from;
    }
}
