//! Kernels are compiled beside the window, and the picture goes on meanwhile.
//!
//! CubeCL compiles a kernel on the thread that everything for the graphics card goes
//! through: 40 to 90 ms each, and 200 to 500 ms the first time a program of this name
//! runs, because the driver keeps what it has compiled by the program's name. Whoever
//! asks that thread for something waits for all of it. So a [`Smith`] compiles them on a
//! thread of its own, and tells the window before each one ([`stands`]): until it is
//! done the window asks for nothing, shows the particles where they are, and still
//! turns the view and answers the player.

use cosmos_core::belt_run::Start;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::TracerMethod;
use cosmos_core::scenario::RingKind;
use cosmos_core::session::RingBackend;
use cosmos_gpu::belt_run::CardBelt;
use cosmos_gpu::compact::{CHUNK, TWO_WRITES_FROM, View};
use cosmos_gpu::context::GpuContext;
use cosmos_gpu::loading::{Progress, ring_in};
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_count::Grid;
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::belt::Asteroid;
use cosmos_reference::belt_run::Stepper;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Gate {
    Open,
    /// Somebody wants to compile, and waits for the window to know.
    Asked,
    /// The window asks nothing of the card's thread.
    Shut,
}

/// How many kernels are ordered and not done.
static ORDERED: AtomicUsize = AtomicUsize::new(0);
static GATE: (Mutex<Gate>, Condvar) = (Mutex::new(Gate::Open), Condvar::new());
/// A window that draws nothing, as while it is dragged, does not answer.
const ANSWERS: Duration = Duration::from_millis(200);
/// A kernel that takes longer than this is new to the driver.
const NEW: Duration = Duration::from_millis(130);

fn gate() -> MutexGuard<'static, Gate> {
    GATE.0.lock().unwrap_or_else(PoisonError::into_inner)
}

/// At the start of a frame: whether it has to do without the card's thread. If it is not
/// `ready` for that, whoever asks waits for the next frame.
pub fn stands(ready: bool) -> bool {
    let mut gate = gate();
    if *gate == Gate::Asked && ready {
        *gate = Gate::Shut;
        GATE.1.notify_all();
    }
    *gate == Gate::Shut
}

/// Whether the next frames may have to: then this one keeps what they need.
pub fn expected() -> bool {
    ORDERED.load(Relaxed) > 0
}

/// What the screen says while a run stands for kernels.
pub const WAITS: &str = "Getting ready…";
/// Whoever is quicker than this needs no words.
const QUICK: Duration = Duration::from_millis(500);
/// Between two kernels it may go on for a few frames.
const BETWEEN: Duration = Duration::from_millis(100);

/// Since when a run that would go on stands, and when it stood last.
#[derive(Default)]
pub struct Wait(Option<(Instant, Instant)>);

impl Wait {
    /// In every frame: whether the screen is to say so.
    pub fn says(&mut self, stands: bool, now: Instant) -> bool {
        if stands {
            self.0.get_or_insert((now, now)).1 = now;
        }
        self.0.take_if(|w| now - w.1 > BETWEEN);
        self.0.is_some_and(|w| now - w.0 >= QUICK)
    }
}

/// Do some other `work` that keeps the card's thread busy while the window stands.
pub fn beside<T>(work: impl FnOnce() -> T) -> T {
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            ORDERED.fetch_sub(1, Relaxed);
        }
    }
    ORDERED.fetch_add(1, Relaxed);
    let _done = Done;
    alone(work)
}

/// Do `work` while the window stands.
fn alone<T>(work: impl FnOnce() -> T) -> T {
    struct Opens;
    impl Drop for Opens {
        fn drop(&mut self) {
            *gate() = Gate::Open;
            GATE.1.notify_all();
        }
    }
    let free = GATE.1.wait_while(gate(), |g| *g != Gate::Open);
    let mut mine = free.unwrap_or_else(PoisonError::into_inner);
    *mine = Gate::Asked;
    let _opens = Opens;
    let told = GATE
        .1
        .wait_timeout_while(mine, ANSWERS, |g| *g == Gate::Asked);
    *told.unwrap_or_else(PoisonError::into_inner).0 = Gate::Shut;
    work()
}

/// One kernel, or a few that belong together.
#[derive(Clone, Debug)]
pub enum Kernel {
    /// See `RingSim::prepare_solid`.
    Ring {
        large: bool,
        /// So large that it is drawn with two writes for each particle.
        two: bool,
        moons: usize,
        form: usize,
        dense: bool,
    },
    /// See `CardBelt::prepare`.
    Belt { start: Box<Start>, call: usize },
    /// One that cannot be compiled.
    #[cfg(test)]
    Broken,
}

impl Kernel {
    /// One for `sim`; the rest as in `RingSim::prepare_solid`.
    pub fn of(sim: &RingSim, moons: usize, form: usize, dense: bool) -> Self {
        Self::Ring {
            large: sim.is_compact(),
            two: sim.is_compact() && Two::pay(sim.n),
            moons,
            form,
            dense,
        }
    }
}

/// What the kernels are launched for: rings and a belt with next to nothing in them.
struct Bench {
    ctx: GpuContext,
    rings: [Option<GpuRing>; 2],
    belt: Option<CardBelt>,
    /// This is not the window's device: the driver only gets to know what takes long.
    aside: bool,
    /// They have done what a run does: a small one, a large one, one with `two`.
    did: [bool; 3],
}

impl Bench {
    fn new(ctx: GpuContext) -> Self {
        Self {
            ctx,
            rings: [None, None],
            belt: None,
            aside: false,
            did: [false; 3],
        }
    }

    fn aside(ctx: GpuContext) -> Self {
        Self {
            aside: true,
            ..Self::new(ctx)
        }
    }

    fn ring(&mut self, large: bool) -> Option<&mut GpuRing> {
        let slot = &mut self.rings[large as usize];
        if slot.is_none() {
            *slot = match large {
                true => {
                    let kind = RingKind::Standard;
                    let ring = ring_in(&self.ctx, kind, 0, 64, CHUNK, 1, &Progress::default());
                    ring.ok().map(|r| r.1)
                }
                false => Header::ring_scenario(0, 64).ok().and_then(|(h, sc)| {
                    GpuRing::plain(&self.ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None).ok()
                }),
            };
        }
        slot.as_mut()
    }

    /// `false` if there is no such kernel.
    fn compile(&mut self, kernel: &Kernel) -> bool {
        let more = match kernel {
            Kernel::Ring {
                large,
                two,
                moons,
                form,
                dense,
            } => {
                let _two = two.then(Two::draw);
                let client = self.ctx.client.clone();
                if self.ring(*large).is_none() {
                    return false;
                }
                let ring = self.rings[*large as usize].as_mut().expect("just made");
                let more = ring.sim.prepare_solid(&client, *moons, *form, *dense);
                if !more
                    && !dense
                    && !self.aside
                    && !std::mem::replace(&mut self.did[*large as usize + *two as usize], true)
                {
                    // What a run does besides, for a few particles.
                    let _ = ring.set_method(TracerMethod::Solid);
                    for steps in [0, 1, 2, 0, 1, 2] {
                        if steps == 0 && ring.sim.step > 0 {
                            // And once a moon has been thrown.
                            let (at, push) = ([0.95, 0.0], [0.0, 0.01]);
                            let thrown = MoonMove::thrown(ring.sim.step, at, push, 1e-5);
                            let _ = ring.move_moon(&thrown);
                        }
                        let see = view(0.3 * ring.sim.dt);
                        if *large {
                            ring.sim.want_image(see);
                        }
                        let _ = ring.advance(steps);
                        let _ = ring.sim.image(&client, see);
                        let _ = ring.sim.sprites(&client, see.tau);
                    }
                    if let Some(kept) = ring.sim.snapshot(&client) {
                        ring.sim.restore(&client, &kept);
                    }
                    // As who leaves Saturn's ring asks for it.
                    let (from, to) = (1.0, 2.0);
                    let (wide, round) = (64, 64);
                    let grid = Grid {
                        from,
                        to,
                        wide,
                        round,
                    };
                    let _ = ring.sim.count(&client, grid, 0.0);
                    let _ = ring.sim.summary(&client);
                    let _ = ring.sim.checksum_live(&client);
                }
                more
            }
            Kernel::Belt { start, call } => {
                let belt = self.belt.get_or_insert_with(|| {
                    // Only the number of bodies matters, and that comes with the call.
                    CardBelt::new(&self.ctx, start)
                });
                let pull = belt.belt().heavies.moons.list.len();
                let more = belt.prepare(pull, *call);
                if !more && !self.aside {
                    // The last: what a run does besides its steps, for one asteroid.
                    let (words, tag) = ([0; 6], 0);
                    belt.add(&[Asteroid { words, tag }]);
                    let _ = belt.advance(1, None);
                    if let Some(kept) = belt.keep(None) {
                        belt.go_to(&kept);
                    }
                    let _ = belt.hash();
                }
                more
            }
            #[cfg(test)]
            Kernel::Broken => panic!("for a test"),
        };
        let _ = cubecl::future::block_on(self.ctx.client.sync());
        more
    }
}

/// While it lives, rings of any size are drawn with two writes for each particle, as those
/// with ten million are. Only [`Smith::order`] has it, for such a ring: the pictures are the
/// same either way, and there is no smaller ring on the screen then.
struct Two;

impl Two {
    fn usual() -> usize {
        static USUAL: OnceLock<usize> = OnceLock::new();
        *USUAL.get_or_init(|| TWO_WRITES_FROM.load(Relaxed))
    }

    fn draw() -> Self {
        Self::usual();
        TWO_WRITES_FROM.store(0, Relaxed);
        Self
    }

    /// Whether a ring of `n` particles is drawn so.
    fn pay(n: usize) -> bool {
        n >= Self::usual()
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        TWO_WRITES_FROM.store(Self::usual(), Relaxed);
    }
}

/// A picture of next to nothing.
fn view(tau: f64) -> View {
    View {
        view_proj: [0.0; 16],
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (8, 8),
        radial: false,
        gain: 1.0,
    }
}

/// The second device, for every smith. CubeCL never lets go of one. To open it takes the
/// driver a while, in which nobody else gets anything from it.
pub fn other(ctx: &GpuContext) -> Option<GpuContext> {
    static OTHER: OnceLock<Option<GpuContext>> = OnceLock::new();
    OTHER.get_or_init(|| ctx.aside()).clone()
}

/// The name of a smith's thread. A panic there is one kernel less that is ready ahead of its
/// use, and the window goes on ([`crate::fatal::goes_on`]). Whatever needs that kernel then
/// compiles it itself, and has its own say if it cannot.
pub const THREAD: &str = "kernels";

/// Compiles one kernel after another. It ends when it is dropped.
pub struct Smith {
    ctx: GpuContext,
    orders: Option<Sender<(Kernel, bool)>>,
    done: Receiver<bool>,
    waits: bool,
    thread: Option<JoinHandle<()>>,
}

impl Smith {
    pub fn new(ctx: &GpuContext) -> Self {
        let (orders, asked) = channel::<(Kernel, bool)>();
        let (tell, done) = channel();
        let given = ctx.clone();
        let ctx = ctx.clone();
        let work = move || {
            let (mut own, mut aside) = (Bench::new(ctx.clone()), None);
            let mut new = false;
            for (kernel, soon) in asked {
                // The driver compiles what it does not know on another device first, so
                // that the window stands for a moment only. Whoever cannot begin
                // without the kernel would just wait twice.
                if new && !soon {
                    let aside = aside.get_or_insert_with(|| other(&ctx).map(Bench::aside));
                    if let Some(aside) = aside {
                        aside.compile(&kernel);
                    }
                }
                if let Kernel::Ring { large, .. } = kernel {
                    own.ring(large);
                }
                let began = Instant::now();
                let more = alone(|| own.compile(&kernel));
                new |= began.elapsed() > NEW;
                if tell.send(more).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name(THREAD.into());
        Self {
            ctx: given,
            orders: Some(orders),
            done,
            waits: false,
            thread: Some(thread.spawn(work).expect("a thread")),
        }
    }

    /// Compile `kernel` once the one before is done; `soon` if nothing goes on without.
    /// Does nothing while [`Self::is_busy`].
    pub fn order(&mut self, kernel: Kernel, soon: bool) {
        if !self.is_busy() {
            // The one before was too much for it.
            if self.thread.as_ref().is_none_or(|t| t.is_finished()) {
                *self = Self::new(&self.ctx);
            }
            let orders = self.orders.as_ref().expect("until it is dropped");
            self.waits = orders.send((kernel, soon)).is_ok();
            ORDERED.fetch_add(self.waits as usize, Relaxed);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.waits
    }

    /// Once for each kernel, when it is done: whether there was one of that number. `false`
    /// also if it failed.
    pub fn finished(&mut self) -> Option<bool> {
        let done = match self.done.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Disconnected) if self.waits => false,
            Err(_) => return None,
        };
        ORDERED.fetch_sub(std::mem::take(&mut self.waits) as usize, Relaxed);
        Some(done)
    }
}

impl Drop for Smith {
    fn drop(&mut self) {
        self.orders = None;
        ORDERED.fetch_sub(std::mem::take(&mut self.waits) as usize, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// There is one gate for all of them.
    static ONE: Mutex<()> = Mutex::new(());

    /// The ring stood for up to two seconds after an install, and nothing said why.
    #[test]
    fn a_long_wait_is_said() {
        let begun = Instant::now();
        let at = |ms| begun + Duration::from_millis(ms);
        let mut wait = Wait::default();
        assert!(!wait.says(false, at(0)));
        // A quick one goes by without a flash of words.
        assert!((10..400).all(|ms| !wait.says(true, at(ms))));
        assert!((400..1000).all(|ms| !wait.says(false, at(ms))));
        // One kernel after another is one wait.
        for ms in 1000..3000 {
            let stands = ms % 200 > 30;
            assert_eq!(wait.says(stands, at(ms)), ms >= 1531, "{ms}");
        }
        assert!(!wait.says(false, at(3200)));
        assert!(!wait.says(true, at(3300)));
    }

    /// The window learns of it before the work begins, and only then does without.
    #[test]
    fn the_window_stands_while_a_kernel_is_made() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        // The other tests with a card have windows that would stand too.
        let _turn = crate::test_gpu::turn();
        assert!(!stands(true));
        let (tell, go) = channel();
        let thread = std::thread::spawn(move || {
            alone(|| {
                tell.send(*gate()).unwrap();
                std::thread::sleep(Duration::from_millis(30));
            })
        });
        let began = Instant::now();
        while !stands(true) {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
        assert_eq!(go.recv().unwrap(), Gate::Shut);
        assert!(stands(true));
        thread.join().unwrap();
        assert!(!stands(true));
        // One that panics leaves nobody standing.
        let broken = std::thread::spawn(|| alone(|| panic!("as it should")));
        assert!(broken.join().is_err());
        assert!(!stands(true));
    }

    /// The ring stood still for good: nobody heard that the thread was gone.
    #[test]
    fn a_kernel_that_fails_does_not_stop_the_ring() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut smith = Smith::new(ctx);
        let fine = Kernel::Ring {
            large: false,
            two: false,
            moons: 1,
            form: 0,
            dense: false,
        };
        // Two in a row, and then one that can be made.
        for (kernel, more) in [
            (Kernel::Broken, false),
            (Kernel::Broken, false),
            (fine, true),
        ] {
            smith.order(kernel, true);
            assert!(smith.is_busy() && expected());
            let began = Instant::now();
            let made = loop {
                stands(true);
                if let Some(made) = smith.finished() {
                    break made;
                }
                assert!(began.elapsed() < Duration::from_secs(60), "nobody says so");
                std::thread::yield_now();
            };
            assert_eq!(made, more);
            assert!(!smith.is_busy() && !expected() && !stands(true));
            assert_eq!(smith.finished(), None, "it says so once");
            // Its thread ends a moment after it has said so.
            while !more && smith.thread.as_ref().is_some_and(|t| !t.is_finished()) {
                std::thread::yield_now();
            }
        }
        assert!(crate::fatal::goes_on(Some(THREAD)));
    }

    #[test]
    fn a_smith_makes_every_kernel_of_a_small_ring_once() {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut smith = Smith::new(ctx);
        let mut form = 0;
        loop {
            let ring = Kernel::Ring {
                large: false,
                two: false,
                moons: 1,
                form,
                dense: false,
            };
            smith.order(ring, true);
            assert!(smith.is_busy());
            let more = loop {
                stands(true);
                if let Some(more) = smith.finished() {
                    break more;
                }
                std::thread::yield_now();
            };
            if !more {
                break;
            }
            form += 1;
        }
        assert_eq!(form, 2);
    }
}
