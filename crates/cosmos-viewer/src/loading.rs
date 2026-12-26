//! Large rings are made on a thread of their own (docs/LOADING.md). The window
//! goes on with the ring it has, shows how far the new one is, and can stop it.
//!
//! Both may not fit into graphics memory. Then the old ring has to go before the
//! new one is made, and a small one stands in for it.

use crate::hud::{ACCENT, WARN, count_text};
use crate::opening::Opening;
use crate::presets::SATURN;
use crate::sim::{Clock, STEPS_PER_INNER_ORBIT};
use crate::spray::Spray;
use cosmos_core::blocks;
use cosmos_core::replay::{Header, Replay, check_tracers};
use cosmos_core::run4::TracerMethod;
use cosmos_core::scenario::{self, RingKind, Scenario};
use cosmos_core::session::{Session, SessionError};
use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::{Progress, spawn};
use cosmos_gpu::rehearsal::{Aside, Rehearsal, SprayRehearsal};
use cosmos_gpu::ring_session::{
    GpuRing, GpuRingError, LARGE_RING, SeekCandidates, default_candidates, fits_memory, memory_for,
    solid_memory,
};
use cosmos_gpu::wh_x::XCfg;
use egui::RichText;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

/// A new ring, the header of its record if it can have one, and the planet and
/// moon it starts with. The caller sees to it that there is room.
pub fn fixture(
    ctx: &GpuContext,
    kind: RingKind,
    n: usize,
    seed: u64,
    kernel: Option<XCfg>,
    unrecorded: Option<&'static str>,
    progress: &Progress,
) -> Result<(Option<Header>, Scenario, GpuRing), String> {
    let usual = kernel.is_none() && unrecorded.is_none();
    // Saturn's ring is drawn from counters whatever its size.
    let large = n > LARGE_RING || kind == RingKind::Saturn;
    if usual && large && check_tracers(n as u64).is_ok() {
        let made = cosmos_gpu::loading::ring_of(ctx, kind, seed, n as u64, progress);
        let (header, ring) = made.map_err(|e| e.to_string())?;
        return Ok((Some(header), blocks::frame(kind, n, seed), ring));
    }
    if kind != RingKind::Standard {
        return Err("Saturn's ring can only be a recorded run".into());
    }
    let (header, sc) = match Header::ring_scenario(seed, n as u64) {
        Ok((h, sc)) => (Some(h), sc),
        Err(_) => (None, scenario::ring_fixture(n, seed, true)),
    };
    let dt = sc.period / STEPS_PER_INNER_ORBIT;
    let factor = cosmos_core::replay::ENCOUNTER_HILL_FACTOR;
    // The encounter benchmark works on a plain ring's own buffers.
    let build = match unrecorded {
        Some(_) => GpuRing::plain,
        None => GpuRing::new,
    };
    let ring = build(ctx, &sc, dt, factor, kernel).map_err(|e| e.to_string())?;
    Ok((header, sc, ring))
}

/// Start playing `replay` from tick zero, once its ring is made and found to be
/// the recorded one. The caller sees to it that there is room.
pub fn play(
    ctx: &GpuContext,
    replay: Arc<Replay>,
    progress: &Progress,
) -> Result<Session<GpuRing>, String> {
    play_with(ctx, replay, default_candidates(), progress)
}

/// The same with a ring that keeps what `keeps` says, as a copy of its start.
pub fn play_with(
    ctx: &GpuContext,
    replay: Arc<Replay>,
    keeps: SeekCandidates,
    progress: &Progress,
) -> Result<Session<GpuRing>, String> {
    let h = *replay.header();
    let kind = h.kind().map_err(|e| e.to_string())?;
    if h.tracers <= LARGE_RING as u64 && kind == RingKind::Standard {
        let run = Session::play(replay, |r, sc| {
            cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
            GpuRing::for_record_with(ctx, r.header(), &sc, keeps)
        });
        return run.map_err(|e| e.to_string());
    }
    let run = Session::play_made(replay, |r| {
        let refuse = |why| SessionError::Backend(GpuRingError(why));
        let frame = blocks::frame(kind, h.tracers as usize, h.seed);
        cosmos_reference::replay::preflight(r, &frame).map_err(refuse)?;
        let made = cosmos_gpu::loading::ring_of(ctx, kind, h.seed, h.tracers, progress);
        let (made, ring) = made.map_err(|e| refuse(e.to_string()))?;
        Ok((made, ring.with_candidates(keeps)))
    });
    run.map_err(|e| e.to_string())
}

/// Whether a ring of `n` tracers fits into `free` device bytes, with solid moons
/// if `solid`, and if not why.
pub fn fits(n: u64, solid: bool, free: u64) -> Result<(), String> {
    let more = if solid { solid_memory(n) } else { 0 };
    fits_memory(n, free.saturating_sub(more)).map_err(|e| e.to_string())
}

/// What to start in place of the run on screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// With this many tracers, from this preset.
    Start(usize, usize),
    Open(PathBuf),
    RestartReplay,
    /// The ring of a journey, at the end of its record, to go on from there.
    Resume(Arc<Replay>),
    /// The same for a run that another one took the place of, by an undo or its opposite
    /// ([`crate::past`]).
    Return {
        replay: Arc<Replay>,
        again: bool,
    },
}

/// What the thread has to say. The window answers with [`Loader::dropped`] once
/// the run it showed until then is gone.
pub enum News {
    /// Both rings do not fit. This small one takes the place of the old one.
    StandIn(Box<Clock>),
    /// The run it was to start, or why there is none.
    Done(Result<Box<Clock>, String>),
}

/// The device bytes free for a ring of so many tracers, up to what it needs.
type Free = fn(&GpuContext, u64) -> Option<u64>;

/// What a job has at hand on its thread.
pub struct Desk {
    pub ctx: GpuContext,
    pub progress: Arc<Progress>,
    /// Tracers of the run on screen, its device bytes and its seed.
    shown: usize,
    held: u64,
    seed: u64,
    free: Free,
    rehearsal: Arc<OnceLock<Rehearsal>>,
    aside: Aside,
    news: Sender<News>,
    dropped: Receiver<()>,
}

const CANCELLED: &str = "cancelled";

impl Desk {
    /// See to it that there is room for `n` tracers, with solid moons if `solid`,
    /// and that the kernels of a large ring get compiled. If the ring on screen
    /// has to go for that, one of [`LARGE_RING`] tracers from `preset` stands in
    /// for it.
    pub fn prepare(&self, n: u64, solid: bool, preset: usize) -> Result<(), String> {
        self.make_room(n, solid, preset)?;
        if n > LARGE_RING as u64 {
            rehearse(&self.rehearsal, &self.ctx, &self.aside, self.shown);
        }
        Ok(())
    }

    fn make_room(&self, n: u64, solid: bool, preset: usize) -> Result<(), String> {
        let Some(free) = (self.free)(&self.ctx, n) else {
            return Ok(());
        };
        if fits(n, solid, free).is_ok() {
            return Ok(());
        }
        // The small one takes room too, and so frees none for a small old one.
        let without = (free + self.held).saturating_sub(STAND_IN);
        fits(n, solid, without)?;
        let small = Clock::new(&self.ctx, LARGE_RING, self.seed, None, None, preset)?;
        self.tell(News::StandIn(Box::new(small)))?;
        let free = (self.free)(&self.ctx, n).unwrap_or(u64::MAX);
        fits(n, solid, free)
    }

    /// Give the window its news and wait until it has dropped the run before.
    fn tell(&self, news: News) -> Result<(), String> {
        let gone = |_| CANCELLED.to_string();
        self.news.send(news).map_err(|_| gone(()))?;
        self.dropped.recv().map_err(|_| gone(()))
    }
}

/// Get the kernels of large rings compiled, unless the ring on screen has had
/// that done.
fn rehearse(once: &OnceLock<Rehearsal>, ctx: &GpuContext, aside: &Aside, shown: usize) {
    if shown <= LARGE_RING {
        once.get_or_init(|| Rehearsal::start(ctx, aside));
    }
}

/// What makes a run on the thread.
type Work = Box<dyn FnOnce(&Desk) -> Result<Clock, String> + Send>;

/// A run on its way.
struct Loading {
    job: Job,
    /// "50 million particles", or a file's name.
    what: String,
    progress: Arc<Progress>,
    news: Receiver<News>,
    dropped: Sender<()>,
    /// The old ring has gone.
    stands_in: bool,
    since: Instant,
}

impl Loading {
    fn note(&self) -> Option<&'static str> {
        self.stands_in.then_some(STANDS_IN)
    }
}

/// What the window shows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub text: String,
    /// From 0 to 1.
    pub share: f32,
    pub note: Option<&'static str>,
}

const STANDS_IN: &str = "The graphics memory cannot hold both rings, so the old one is gone. \
     1\u{a0}million particles stand in until the new ring is ready.";
/// Device bytes it may take, with its saved start.
const STAND_IN: u64 = 200_000_000;
/// What failing or stopping leaves then.
const LEFT: &str = "Continuing with 1 million.";

/// At most one run is on its way. Whoever wants another one stops it.
#[derive(Default)]
pub struct Loader {
    now: Option<Loading>,
    /// The last thread started. The next one waits until it has ended, because
    /// it holds graphics memory till then.
    thread: Option<JoinHandle<()>>,
    /// Started with the first large ring.
    rehearsal: Arc<OnceLock<Rehearsal>>,
    /// Started with the first ring that is to stop the spray: a plain one, a large one.
    spray: [OnceLock<SprayRehearsal>; 2],
    opens: Option<Opens>,
    aside: Aside,
    watch: Option<Watch>,
}

/// How smooth the window stays, said on standard error.
struct Watch {
    what: String,
    since: Instant,
    /// Seconds until the run was there, and the frames since then.
    ready: Option<(f64, u32)>,
    /// The longest frame before and after that, in seconds.
    longest: [f64; 2],
}

impl Watch {
    /// Frames with the new run that it looks at.
    const AFTER: u32 = 120;

    fn of(what: &str) -> Self {
        Self {
            what: what.into(),
            since: Instant::now(),
            ready: None,
            longest: [0.0; 2],
        }
    }
}

/// Make a run of `n` particles. A small one is there in a moment, and the card's thread
/// has to do with it for most of that: the window does without it meanwhile. It must not
/// be asked for anything in `make`.
fn with_the_window<T>(n: u64, make: impl FnOnce() -> T) -> T {
    match n <= LARGE_RING as u64 {
        true => crate::kernels::beside(make),
        false => make(),
    }
}

/// A new live run, with `solid` moons if there is room for them: rather without
/// than not at all.
///
/// If the window opens on something, it is taken there too: that is hundreds of steps.
fn new_ring(
    (n, preset): (usize, usize),
    seed: u64,
    kernel: Option<XCfg>,
    solid: bool,
    opens: Option<Opens>,
) -> Work {
    Box::new(move |desk| {
        let solid = solid && desk.prepare(n as u64, true, preset).is_ok();
        if !solid {
            desk.prepare(n as u64, false, preset)?;
        }
        with_the_window(n as u64, || {
            let mut new = Clock::make(&desk.ctx, n, seed, kernel, None, preset, &desk.progress)?;
            new.want_solid(&desk.ctx, solid);
            if let Some((opening, spray)) = opens {
                new.begin_spray(&desk.ctx, &spray);
                new.opened = Some(new.speed);
                opening.begin(&desk.ctx, &mut new);
            }
            Ok(new)
        })
    })
}

/// How a window opens, and what its ring does about the spray.
type Opens = (&'static Opening, Spray);

impl Loader {
    /// The next new run is to begin like this.
    pub fn opens(&mut self, how: Option<Opens>) {
        self.opens = how;
    }

    /// Start `job` in place of `shown`, the run on screen, which stays as it is
    /// for now. Stops the one on its way. A new run is one with `solid` moons if
    /// there is room for them; a file says so itself.
    pub fn start(&mut self, ctx: &GpuContext, shown: &Clock, job: Job, solid: bool) {
        let (seed, kernel) = (shown.seed, shown.kernel);
        let opens = self.opens.take();
        let work: Work = match &job {
            &Job::Start(n, preset) => new_ring((n, preset), seed, kernel, solid, opens),
            Job::Open(path) => {
                let path = path.clone();
                Box::new(move |desk| {
                    let room = |n, solid| desk.prepare(n, solid, 0);
                    Clock::open_with(&desk.ctx, &path, room, &desk.progress)
                })
            }
            Job::Resume(replay) | Job::Return { replay, .. } => {
                let replay = Arc::clone(replay);
                Box::new(move |desk| {
                    let solid = replay.method() == TracerMethod::Solid;
                    let kind = replay.header().kind().map_err(|e| e.to_string())?;
                    let preset = match kind {
                        RingKind::Standard => 0,
                        RingKind::Saturn => SATURN,
                    };
                    let n = replay.header().tracers;
                    desk.prepare(n, solid, preset)?;
                    with_the_window(n, || Clock::resume(&desk.ctx, replay, &desk.progress))
                })
            }
            Job::RestartReplay => {
                let Some(again) = shown.again() else { return };
                let (n, solid) = (shown.n as u64, shown.run.is_solid());
                Box::new(move |desk| {
                    desk.prepare(n, solid, 0)?;
                    again(&desk.ctx, &desk.progress)
                })
            }
        };
        self.start_work(ctx, shown, job, memory_for, work);
    }

    fn start_work(&mut self, ctx: &GpuContext, shown: &Clock, job: Job, free: Free, work: Work) {
        self.cancel();
        let what = match &job {
            Job::Start(n, _) => format!("{} particles", count_text(*n)),
            Job::Open(path) => path.display().to_string(),
            Job::RestartReplay => format!("{} particles", count_text(shown.n)),
            Job::Resume(r) | Job::Return { replay: r, .. } => {
                format!("{} particles", count_text(r.header().tracers as usize))
            }
        };
        let progress = Arc::new(Progress::default());
        let (news, from_thread) = channel();
        let (dropped, from_window) = channel();
        let desk = Desk {
            ctx: ctx.clone(),
            progress: progress.clone(),
            shown: shown.n,
            // Whoever is on the way to Saturn gives up no other ring for that.
            held: match &job {
                Job::Start(_, SATURN) | Job::Resume(_) if shown.kind() == RingKind::Standard => 0,
                _ => shown.held(),
            },
            seed: shown.seed,
            free,
            rehearsal: Arc::clone(&self.rehearsal),
            aside: self.aside.clone(),
            news,
            dropped: from_window,
        };
        self.watch = Some(Watch::of(&what));
        self.now = Some(Loading {
            job,
            what,
            progress,
            news: from_thread,
            dropped,
            stands_in: false,
            since: Instant::now(),
        });
        let mut small = shown.n <= LARGE_RING;
        self.next(move || {
            if !desk.progress.is_cancelled() {
                let done = work(&desk).map(Box::new);
                let large = done.as_ref().is_ok_and(|c| c.n > LARGE_RING);
                small &= !large && done.is_ok();
                if let Some(rehearsal) = desk.rehearsal.get().filter(|_| large) {
                    let solid = done.as_ref().is_ok_and(|c| c.run.is_solid());
                    rehearsal.wait(solid);
                }
                // An error only says that nobody waits for it any more.
                let _ = desk.tell(News::Done(done));
            }
            // What was dropped here or by the window is still held for reuse.
            // Giving it back stops the picture for some 50 ms. What small rings leave is
            // little, and the next one takes it.
            if !small || desk.progress.is_cancelled() {
                let _ = crate::kernels::beside(|| desk.ctx.client.memory_cleanup());
            }
        });
    }

    /// Do `work` once the thread before has ended.
    fn next(&mut self, work: impl FnOnce() + Send + 'static) {
        let before = self.thread.take();
        self.thread = Some(spawn(move || {
            crate::turns::after_the_picture();
            if let Some(before) = before {
                let _ = before.join();
            }
            work();
        }));
    }

    /// Stop what is on its way. The run on screen stays; if that one only stands
    /// in for another, this says so.
    pub fn cancel(&mut self) -> Option<String> {
        self.watch = None;
        let stopped = self.now.take()?;
        stopped.progress.cancel();
        stopped
            .stands_in
            .then(|| format!("Loading was cancelled. {LEFT}"))
    }

    /// The run on the screen only stands in for the one on its way.
    pub fn stands_in(&self) -> bool {
        self.now.as_ref().is_some_and(|l| l.stands_in)
    }

    pub fn is_loading(&self) -> bool {
        self.now.is_some()
    }

    /// Open the second device, and wait for it. That takes the driver a while, in which
    /// nobody else gets anything from it: better before there is a picture.
    pub fn open_another(&self, ctx: &GpuContext) {
        // It is the first thing that a rehearsal does, and one that is dropped stops then.
        drop(SprayRehearsal::start(ctx, &self.aside, false));
    }

    /// Another one, for whom the kernels need not be compiled again.
    pub fn beside(&self) -> Self {
        let mut new = Self::default();
        new.rehearsal = Arc::clone(&self.rehearsal);
        new.aside = self.aside.clone();
        new
    }

    /// The player looks at the list of sizes, and may pick a large one.
    pub fn get_ready(&self, ctx: &GpuContext, shown: &Clock) {
        rehearse(&self.rehearsal, ctx, &self.aside, shown.n);
    }

    /// A ring in the plain form or a `large` one is to stop the spray: get the kernels for
    /// that compiled. Returns for how many moons they are.
    pub fn rehearse_spray(&self, ctx: &GpuContext, large: bool) -> usize {
        let start = || SprayRehearsal::start(ctx, &self.aside, large);
        self.spray[large as usize].get_or_init(start).moons()
    }

    /// Whether the kernels of large rings are compiled here, so that the window
    /// need not do it ahead of their use.
    pub fn rehearses(&self) -> bool {
        self.rehearsal.get().is_some()
    }

    /// Count a frame that took this many seconds.
    pub fn frame(&mut self, seconds: f64) {
        let Some(w) = self.watch.as_mut() else { return };
        let longest = &mut w.longest[w.ready.is_some() as usize];
        *longest = longest.max(seconds);
        if let Some((ready, frames)) = w.ready.as_mut() {
            *frames += 1;
            if *frames == Watch::AFTER {
                let [before, after] = w.longest.map(|s| s * 1e3);
                eprintln!(
                    "{}: ready after {ready:.2} s; longest frame {before:.1} ms until then, \
                     {after:.1} ms after",
                    w.what
                );
                self.watch = None;
            }
        }
    }

    /// What the thread has for the window, if anything, and what it was asked
    /// for. Never waits.
    pub fn news(&mut self) -> Option<(Job, News)> {
        let now = self.now.as_mut()?;
        let news = match now.news.try_recv() {
            Ok(news) => news,
            Err(TryRecvError::Empty) => return None,
            // It panicked.
            Err(TryRecvError::Disconnected) => News::Done(Err("loading stopped".into())),
        };
        let news = match news {
            News::StandIn(small) => {
                now.stands_in = true;
                News::StandIn(small)
            }
            News::Done(Err(e)) if now.stands_in => News::Done(Err(format!("{e} {LEFT}"))),
            done => done,
        };
        match (&news, self.watch.as_mut()) {
            (News::Done(Err(_)), _) => self.watch = None,
            (News::Done(_), Some(w)) => w.ready = Some((w.since.elapsed().as_secs_f64(), 0)),
            _ => {}
        }
        Some((now.job.clone(), news))
    }

    /// The window has dealt with `news`, and the run it replaced is gone.
    pub fn dropped(&mut self, done: bool) {
        if let Some(now) = &self.now {
            let _ = now.dropped.send(());
        }
        if done {
            self.now = None;
        }
    }

    /// What to show, if anything. A quick one is not worth a flash of it.
    pub fn shown(&self) -> Option<Shown> {
        let now = self.now.as_ref()?;
        (now.since.elapsed().as_secs_f64() > 0.4).then(|| Shown {
            text: format!("Loading {}", now.what),
            share: now.progress.share(),
            note: now.note(),
        })
    }
}

/// Waits for the thread, because a program must not end while its driver works.
impl Drop for Loader {
    fn drop(&mut self) {
        self.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Say what is loading, with its top at `top`. Returns whether to stop it.
pub fn show(ctx: &egui::Context, loading: &Shown, top: f32) -> bool {
    let middle = ctx.content_rect().center().x;
    let shown = egui::Area::new(egui::Id::unique("loading"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2(middle, top))
        .show(ctx, |ui| {
            let frame = egui::Frame::window(ui.style()).stroke(egui::Stroke::new(1.0, ACCENT));
            let shown = frame.show(ui, |ui| {
                ui.set_max_width(420.0);
                let text = RichText::new(&loading.text).size(16.0).strong();
                ui.add(egui::Label::new(text).wrap());
                let stop = ui.horizontal(|ui| {
                    let bar = egui::ProgressBar::new(loading.share);
                    ui.add(bar.desired_width(250.0).show_percentage());
                    ui.button("Cancel (Esc)").clicked()
                });
                if let Some(note) = loading.note {
                    ui.add(egui::Label::new(RichText::new(note).color(WARN)).wrap());
                }
                stop.inner
            });
            shown.inner
        });
    shown.inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_digest;
    use cosmos_core::replay::{Receipt, Recorder};
    use cosmos_gpu::ring_session::{check_memory, memory_held};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::time::Duration;

    const LARGE: usize = LARGE_RING + 5;

    /// Wait for the thread's news as the window does, a step of its run in
    /// every frame.
    fn wait(loader: &mut Loader, clock: &mut Clock) -> (Job, News) {
        loop {
            if let Some(news) = loader.news() {
                return news;
            }
            clock.run.frame(1).unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn done(loader: &mut Loader, clock: &mut Clock) -> Result<Box<Clock>, String> {
        match wait(loader, clock).1 {
            News::Done(run) => run,
            News::StandIn(_) => panic!("there is room for both"),
        }
    }

    /// Device bytes in use, and with what is kept for reuse.
    fn memory(gpu: &GpuContext) -> [u64; 2] {
        let all = gpu.client.memory_report(cubecl::MemoryScope::Device);
        let all = all.usage();
        [all.bytes_in_use, all.bytes_reserved]
    }

    /// The ring made beside another one is the standard one, and that one never
    /// notices.
    #[test]
    fn a_large_ring_is_made_beside_the_one_on_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        loader.start(gpu, &clock, Job::Start(LARGE, 1), false);
        assert!(loader.is_loading());
        let new = done(&mut loader, &mut clock).unwrap();
        assert_eq!((new.n, new.preset, new.run.tick()), (LARGE, 1, 0));
        let header = *new.run.replay().unwrap().header();
        assert_eq!(header, Header::ring(7, LARGE as u64).unwrap());
        let ticks = clock.run.tick();
        let mut alone = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        for _ in 0..ticks {
            alone.run.frame(1).unwrap();
        }
        let digest = |c: &Clock| state_digest(&gpu.client, c.sim());
        assert_eq!(digest(&clock), digest(&alone), "after {ticks} steps");
        // The new one steps like one made at once.
        let mut clock = new;
        loader.dropped(true);
        assert!(!loader.is_loading());
        let mut at_once = Clock::new(gpu, LARGE, 7, None, None, 1).unwrap();
        for c in [&mut *clock, &mut at_once] {
            c.run.frame(8).unwrap();
        }
        assert_eq!(digest(&clock), digest(&at_once));
    }

    /// With the box ticked a new ring comes with solid moons, and its first throw
    /// splashes as in one made at once.
    #[test]
    fn a_ring_is_loaded_with_solid_moons() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        loader.start(gpu, &clock, Job::Start(LARGE, 0), true);
        let mut new = done(&mut loader, &mut clock).unwrap();
        loader.dropped(true);
        assert!(new.run.is_solid() && new.error.is_none());
        assert_eq!(new.held(), 66 * LARGE as u64);
        let mut at_once = Clock::new(gpu, LARGE, 7, None, None, 0).unwrap();
        assert!(at_once.want_solid(gpu, true));
        let ends = [&mut *new, &mut at_once].map(|c| {
            c.pending_moons.push(crate::sim::MoonChange::Throw {
                id: 0,
                pos: [0.95, 0.0],
                push: [-0.28, 0.0],
            });
            while c.run.tick() < 40 {
                let budget = c.plan(1.0 / 60.0);
                c.step(budget);
            }
            assert!(c.error.is_none(), "{:?}", c.error);
            let tilts = c.sim().read_tilts(&gpu.client).unwrap();
            let hit = tilts.iter().filter(|t| **t != 0).count();
            assert!(hit > 1000, "{hit} splashed");
            (state_digest(&gpu.client, c.sim()), hit)
        });
        assert_eq!(ends[0], ends[1]);
        // The same file again, beside this run.
        let path = std::env::temp_dir().join(format!("cosmos-solid-{}", std::process::id()));
        new.save(&path).unwrap();
        loader.start(gpu, &clock, Job::Open(path.clone()), false);
        let mut replay = done(&mut loader, &mut clock).unwrap();
        loader.dropped(true);
        std::fs::remove_file(&path).unwrap();
        assert!(replay.run.is_solid(), "the file says so");
        while !replay.run.player().unwrap().is_finished() {
            replay.run.frame(4).unwrap();
        }
        assert_eq!(state_digest(&gpu.client, replay.sim()), ends[0].0);
        // What solid moons take counts when there is little room.
        let (n, room) = (20_000_000, memory_held(20_000_000) + (640 << 20));
        assert!(fits(n, false, room).is_ok());
        let no = fits(n, true, room).unwrap_err();
        assert!(no.contains("not enough graphics memory"), "{no}");
        assert!(fits(n, true, room + solid_memory(n)).is_ok());
    }

    /// Stopping is at once for the window, gives all memory back, and leaves the
    /// ring on screen as it was.
    #[test]
    fn stopping_leaves_the_ring_on_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        if check_memory(gpu, 20_000_000).is_err() {
            return;
        }
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let before = memory(gpu);
        let mut loader = Loader::default();
        loader.start(gpu, &clock, Job::Start(20_000_000, 0), false);
        while loader.now.as_ref().unwrap().progress.share() < 0.2 {
            clock.run.frame(1).unwrap();
        }
        assert!(memory(gpu)[0] > before[0] + 500_000_000);
        assert_eq!(loader.cancel(), None, "nothing to say");
        assert!(!loader.is_loading() && loader.news().is_none());
        let t = Instant::now();
        loader.thread.take().unwrap().join().unwrap();
        println!("stopped after {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
        // The other run's next upload may have opened a page of 128 MiB.
        let after = memory(gpu);
        assert!(after[0] < before[0] + 1_000_000, "{before:?} {after:?}");
        assert!(after[1] < before[1] + 300_000_000, "{before:?} {after:?}");
        let tick = clock.run.tick();
        clock.run.frame(1).unwrap();
        assert_eq!((clock.n, clock.run.tick()), (4096, tick + 1));
    }

    /// Whoever picks another size while one is loading gets only the last.
    #[test]
    fn another_size_takes_the_place_of_the_one_on_its_way() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        for n in [12_000_000, LARGE + 1, 9_000_000, LARGE] {
            loader.start(gpu, &clock, Job::Start(n, 0), false);
            for _ in 0..n / 1_000_000 {
                clock.run.frame(1).unwrap();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        let (job, news) = wait(&mut loader, &mut clock);
        assert_eq!(job, Job::Start(LARGE, 0));
        let News::Done(Ok(new)) = news else {
            panic!("not loaded");
        };
        assert_eq!(new.n, LARGE);
        loader.dropped(true);
        assert!(loader.news().is_none() && !loader.is_loading());
    }

    /// An error or a panic on the thread reaches the window as a message.
    #[test]
    fn a_failure_leaves_the_ring_on_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        // More than fits, whatever the card.
        loader.start(gpu, &clock, Job::Start(1 << 40, 0), false);
        let e = done(&mut loader, &mut clock).err().unwrap();
        assert!(e.contains("not enough graphics memory"), "{e}");
        loader.dropped(true);
        let works: [(Work, &str); 2] = [
            (Box::new(|_| Err("no device".into())), "no device"),
            (Box::new(|_| panic!("for a test")), "loading stopped"),
        ];
        for (work, why) in works {
            loader.start_work(gpu, &clock, Job::Start(LARGE, 0), memory_for, work);
            assert_eq!(done(&mut loader, &mut clock).err().unwrap(), why);
            loader.dropped(true);
            assert!(!loader.is_loading());
        }
        let tick = clock.run.tick();
        clock.run.frame(1).unwrap();
        assert_eq!((clock.n, clock.run.tick()), (4096, tick + 1));
    }

    /// Too little for a ring of `n` tracers, but enough with a large one gone.
    fn tight(_: &GpuContext, n: u64) -> Option<u64> {
        let enough = (1..).map(|k| k << 20).find(|&b| fits_memory(n, b).is_ok());
        Some(enough? - (1 << 20))
    }

    /// A ring that fits only without solid moons is started without them.
    #[test]
    fn without_room_for_solid_moons_the_ring_still_starts() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        fn just(gpu: &GpuContext, n: u64) -> Option<u64> {
            Some(tight(gpu, n)? + (1 << 20))
        }
        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        for (free, solid) in [(just as Free, false), (memory_for, true)] {
            let work = new_ring((LARGE, 0), 7, None, true, None);
            loader.start_work(gpu, &clock, Job::Start(LARGE, 0), free, work);
            let new = done(&mut loader, &mut clock).unwrap();
            loader.dropped(true);
            assert_eq!((new.n, new.run.is_solid()), (LARGE, solid));
            assert!(new.error.is_none());
        }
    }

    /// If only one of two large rings fits, a small one stands in. It stays if
    /// the new one then fails or is stopped, and the window says so.
    #[test]
    fn the_old_ring_makes_room() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        // Large enough that dropping it frees more than the small one takes.
        const OLD: usize = 6_000_000;
        static ASKED: AtomicU32 = AtomicU32::new(0);
        fn tight_at_first(gpu: &GpuContext, n: u64) -> Option<u64> {
            match ASKED.fetch_add(1, Relaxed) {
                0 => tight(gpu, n),
                _ => memory_for(gpu, n),
            }
        }
        let start = |loader: &mut Loader, free: Free| {
            let mut clock = Clock::new(gpu, OLD, 7, None, None, 0).unwrap();
            let work = move |desk: &Desk| {
                desk.prepare(LARGE as u64, false, 1)?;
                Clock::make(&desk.ctx, LARGE, 7, None, None, 0, &desk.progress)
            };
            loader.start_work(gpu, &clock, Job::Start(LARGE, 0), free, Box::new(work));
            assert_eq!(loader.now.as_ref().unwrap().note(), None);
            let (_, News::StandIn(small)) = wait(loader, &mut clock) else {
                panic!("both rings fit");
            };
            assert_eq!((small.n, small.preset), (LARGE_RING, 1));
            drop(clock);
            loader.dropped(false);
            assert_eq!(loader.now.as_ref().unwrap().note(), Some(STANDS_IN));
            small
        };
        let mut loader = Loader::default();
        let mut small = start(&mut loader, tight_at_first);
        let new = done(&mut loader, &mut small).unwrap();
        assert_eq!((new.n, ASKED.load(Relaxed)), (LARGE, 2));
        loader.dropped(true);
        drop(new);

        let mut small = start(&mut loader, tight);
        let e = done(&mut loader, &mut small).err().unwrap();
        assert!(e.starts_with("not enough graphics memory"), "{e}");
        assert!(e.ends_with(" Continuing with 1 million."), "{e}");
        loader.dropped(true);

        start(&mut loader, tight);
        let said = loader.cancel().unwrap();
        assert_eq!(said, "Loading was cancelled. Continuing with 1 million.");
    }

    /// If the new ring would not fit beside the small one either, the old one is
    /// not given up for it.
    #[test]
    fn the_old_ring_stays_if_its_room_is_not_enough() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut clock = Clock::new(gpu, LARGE, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        let work = |desk: &Desk| {
            desk.prepare(LARGE as u64, false, 0)?;
            panic!("there was no room")
        };
        loader.start_work(gpu, &clock, Job::Start(LARGE, 0), tight, Box::new(work));
        let e = done(&mut loader, &mut clock).err().unwrap();
        assert!(e.starts_with("not enough graphics memory"), "{e}");
        assert!(!e.contains(LEFT), "{e}");
        loader.dropped(true);
        assert_eq!(clock.n, LARGE);
    }

    /// A start with moons of its own needs no more room than one without, for
    /// which it is counted, also while its saved start is taken anew.
    #[test]
    fn a_preset_with_several_moons_takes_no_more_room() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        const N: usize = 20_000_000;
        if check_memory(gpu, N as u64).is_err() {
            return;
        }
        let took = |preset: usize, solid: bool| {
            let _ = gpu.client.memory_cleanup();
            let before = memory(gpu)[1];
            let mut clock = Clock::new(gpu, N, 7, None, None, preset).unwrap();
            assert!(clock.want_solid(gpu, solid));
            let took = memory(gpu)[1] - before;
            drop(clock);
            took
        };
        let mut presets = crate::presets::PRESETS.iter();
        let several = presets.position(|p| p.moons().is_some()).unwrap();
        // The first of its kind in a process also makes smaller pools.
        took(0, false);
        let one = took(0, false);
        for (solid, more) in [(false, 0), (true, solid_memory(N as u64))] {
            let took = took(several, solid);
            println!("{took} bytes with several moons, {one} with one");
            assert!(
                took < one + more + 100_000_000,
                "{took} instead of {one}, solid: {solid}"
            );
        }
    }

    /// A large replay is opened in the same way, and its ring is checked against
    /// the file.
    #[test]
    fn a_large_replay_opens_beside_the_ring_on_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut run = Clock::new(gpu, LARGE, 7, None, None, 0).unwrap();
        run.run.throw_moon([0.7, 0.0], [0.0, 0.05]).unwrap();
        for steps in [3, 9, 1] {
            run.run.frame(steps).unwrap();
        }
        let digest = |c: &Clock| state_digest(&gpu.client, c.sim());
        let at_end = digest(&run);
        let path = |what| std::env::temp_dir().join(format!("{what}-{}", std::process::id()));
        let (good, bad) = (path("cosmos-large"), path("cosmos-other"));
        run.save(&good).unwrap();
        let mut header = *run.run.replay().unwrap().header();
        header.initial_hash ^= 1;
        let mut other = Recorder::new(header, Receipt::default()).unwrap();
        other.advance(1).unwrap();
        std::fs::write(&bad, other.replay().encode()).unwrap();

        let mut clock = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
        let mut loader = Loader::default();
        loader.start(gpu, &clock, Job::Open(bad.clone()), false);
        let e = done(&mut loader, &mut clock).err().unwrap();
        assert!(e.contains("hash"), "{e}");
        loader.dropped(true);
        loader.start(gpu, &clock, Job::Open(good.clone()), false);
        let mut replay = done(&mut loader, &mut clock).unwrap();
        loader.dropped(true);
        let to_the_end = |c: &mut Clock| {
            while !c.run.player().unwrap().is_finished() {
                c.run.frame(4).unwrap();
            }
            digest(c)
        };
        assert_eq!(to_the_end(&mut replay), at_end);
        // And once more from its start.
        loader.start(gpu, &replay, Job::RestartReplay, false);
        let mut again = done(&mut loader, &mut clock).unwrap();
        assert_eq!(again.source.as_ref(), Some(&good));
        assert_eq!(to_the_end(&mut again), at_end);
        loader.dropped(true);
        for file in [good, bad] {
            std::fs::remove_file(file).unwrap();
        }
    }
}
