//! Kernels are compiled beside the window, and the picture goes on meanwhile.
//!
//! CubeCL compiles a kernel on the thread that everything for the graphics card goes
//! through: 40 to 90 ms each, and 200 to 500 ms the first time a program of this name
//! runs, because the driver keeps what it has compiled by the program's name. Whoever
//! asks that thread for something waits for all of it. So a [`Smith`] has another such
//! thread for the same device ([`GpuContext::beside`]). What it has compiled is there for
//! the window too, and until then the window goes on as before. [`Ready`] says what it
//! has, and what is wanted next. If a run cannot go on without, it stands for as long as
//! that takes: the window shows the particles where they are, and still turns the view
//! and answers the player.
//!
//! Other work that keeps the card's own thread busy tells the window before ([`beside`],
//! [`stands`]).

use cosmos_core::belt_run::Start;
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::{MAX_MOONS, TracerMethod};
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
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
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
    /// All that so many moons need which are not solid: `RingSim::prepare_others`.
    Others {
        large: bool,
        two: bool,
        moons: usize,
        about: bool,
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
        let large = sim.is_compact();
        let two = large && two_pay(sim.n);
        if !sim.is_solid() {
            return Self::Others {
                large,
                two,
                moons,
                about: sim.is_near(),
            };
        }
        Self::Ring {
            large,
            two,
            moons,
            form,
            dense,
        }
    }
}

/// Number `form` of the kernels for so many `moons`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub moons: usize,
    pub form: usize,
    /// Of which [`Ready`].
    of: u64,
}

/// The kernels for one number of moons.
#[derive(Clone, Copy, Debug, Default)]
struct Made {
    /// So many have been ordered, and so many of those are done.
    asked: usize,
    done: usize,
    /// There are no more to order.
    all: bool,
}

/// Which kernels of a ring are made.
#[derive(Clone, Copy, Debug)]
pub struct Ready {
    id: u64,
    made: [Made; MAX_MOONS + 1],
}

impl Default for Ready {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Relaxed),
            made: Default::default(),
        }
    }
}

impl Ready {
    /// Somebody else has made all of them for up to `most` moons.
    pub fn up_to(most: usize) -> Self {
        let mut new = Self::default();
        for made in &mut new.made[..=most] {
            made.all = true;
        }
        new
    }

    /// All that a run with so many moons needs.
    pub fn is(&self, moons: usize) -> bool {
        let m = self.made[moons];
        m.all && m.done == m.asked
    }

    /// The next one to order: for the first number of moons in `order` that has not got all
    /// of its kernels. How many there are is only known once one is asked for in vain, so
    /// several smiths may do that.
    pub fn next(&self, order: &[usize]) -> Option<Order> {
        let moons = *order.iter().find(|&&m| !self.made[m].all)?;
        Some(Order {
            moons,
            form: self.made[moons].asked,
            of: self.id,
        })
    }

    /// Somebody is at it, and the next one is another.
    pub fn ask(&mut self, order: Order) {
        self.made[order.moons].asked += 1;
    }

    /// Somebody has looked for it, and there was one or not.
    pub fn done(&mut self, order: Order, more: bool) {
        // Another ring may have come in the meantime.
        if order.of == self.id {
            let m = &mut self.made[order.moons];
            m.done += 1;
            m.all |= !more;
        }
    }
}

/// Every number of moons, in the order in which a run with `moons` may want their kernels:
/// its own come first, and then what its record says that will `come`. Then one moon more,
/// because the next throw needs that, one less, because two may meet, and so on.
pub fn order(moons: usize, come: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let far = |k: usize| [moons.checked_add(k), moons.checked_sub(k)];
    let near = (0..=MAX_MOONS).flat_map(far).flatten();
    let mut all = Vec::with_capacity(MAX_MOONS + 1);
    for m in [moons].into_iter().chain(come).chain(near) {
        if m <= MAX_MOONS && !all.contains(&m) {
            all.push(m);
        }
        if all.len() > MAX_MOONS {
            break;
        }
    }
    all
}

/// What the kernels are launched for: rings and a belt with next to nothing in them.
struct Bench {
    ctx: GpuContext,
    rings: [Option<GpuRing>; 2],
    belt: Option<CardBelt>,
    /// They have done what a run does with each method: a small one, a large one, one with
    /// `two`.
    did: [[bool; TracerMethod::ALL.len()]; 3],
}

impl Bench {
    fn new(ctx: GpuContext) -> Self {
        Self {
            ctx,
            rings: [None, None],
            belt: None,
            did: Default::default(),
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

    /// What a run does besides, once for a few particles.
    fn run(&mut self, large: bool, two: bool, method: TracerMethod) {
        let all = &mut self.did[large as usize + two as usize];
        let which = TracerMethod::ALL.iter().position(|m| *m == method);
        if std::mem::replace(&mut all[which.expect("one of them")], true) {
            return;
        }
        let client = self.ctx.client.clone();
        // Each begins with a moon that nobody has touched.
        self.rings[large as usize] = None;
        let Some(ring) = self.ring(large) else { return };
        ring.sim.stand_for(two);
        let _ = ring.set_method(method);
        for steps in [0, 1, 2, 0, 1, 2] {
            if steps == 0 && ring.sim.step > 0 {
                // And once a moon has been thrown.
                let (at, push) = ([0.95, 0.0], [0.0, 0.01]);
                let thrown = MoonMove::thrown(ring.sim.step, at, push, 1e-5);
                let _ = ring.move_moon(&thrown);
            }
            let see = view(0.3 * ring.sim.dt);
            if large {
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
        let grid = Grid {
            from: 1.0,
            to: 2.0,
            wide: 64,
            round: 64,
        };
        let _ = ring.sim.count(&client, grid, 0.0);
        let _ = ring.sim.summary(&client);
        let _ = ring.sim.checksum_live(&client);
        // And whoever adds a moon, or takes one away.
        if let Ok(one) = ring.first_moon() {
            let _ = ring.start_moons(&[one]);
            let _ = ring.advance(1);
            let _ = ring.sim.summary(&client);
        }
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
                let client = self.ctx.client.clone();
                if self.ring(*large).is_none() {
                    return false;
                }
                let ring = self.rings[*large as usize].as_mut().expect("just made");
                ring.sim.stand_for(*two);
                let more = ring.sim.prepare_solid(&client, *moons, *form, *dense);
                if !more && !dense {
                    self.run(*large, *two, TracerMethod::Solid);
                }
                more
            }
            Kernel::Others {
                large,
                two,
                moons,
                about,
            } => {
                let client = self.ctx.client.clone();
                let Some(ring) = self.ring(*large) else {
                    return false;
                };
                ring.sim.stand_for(*two);
                ring.sim.prepare_move(&client);
                ring.sim.prepare_others(&client, *moons, *about, true);
                let method = [TracerMethod::Kicks, TracerMethod::AboutMoons][*about as usize];
                self.run(*large, *two, method);
                false
            }
            Kernel::Belt { start, call } => {
                let belt = self.belt.get_or_insert_with(|| {
                    // Only the number of bodies matters, and that comes with the call.
                    CardBelt::new(&self.ctx, start)
                });
                let pull = belt.belt().heavies.moons.list.len();
                let more = belt.prepare(pull, *call);
                if !more {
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

/// Whether a large ring of `n` particles is drawn with two writes for each.
fn two_pay(n: usize) -> bool {
    n >= TWO_WRITES_FROM.load(Relaxed)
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

/// The most that work side by side.
pub const MOST: usize = 3;

/// How many smiths a ring gets. Some of the processor has to be left for the window, for
/// CubeCL's own thread and for Windows.
pub fn crew() -> usize {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    (threads / 4).clamp(1, MOST)
}

/// Another thread in front of the device, one for each `seat`. CubeCL never lets go of one.
fn other(ctx: &GpuContext, seat: usize) -> Option<GpuContext> {
    static OTHER: [OnceLock<Option<GpuContext>>; MOST] = [const { OnceLock::new() }; MOST];
    OTHER[seat].get_or_init(|| ctx.beside()).clone()
}

/// The name of a smith's thread. A panic there is one kernel less that is ready ahead of its
/// use, and the window goes on ([`crate::fatal::goes_on`]). Whatever needs that kernel then
/// compiles it itself, and has its own say if it cannot.
pub const THREAD: &str = "kernels";

/// Compiles one kernel after another. It ends when it is dropped.
pub struct Smith {
    ctx: GpuContext,
    seat: usize,
    orders: Option<Sender<Kernel>>,
    done: Receiver<bool>,
    waits: bool,
    thread: Option<JoinHandle<()>>,
}

impl Smith {
    pub fn new(ctx: &GpuContext) -> Self {
        Self::at(ctx, 0)
    }

    /// One of several, each at a `seat` of its own below [`MOST`]: two at the same one would
    /// wait for each other.
    pub fn at(ctx: &GpuContext, seat: usize) -> Self {
        let (orders, asked) = channel::<Kernel>();
        let (tell, done) = channel();
        let given = ctx.clone();
        let ctx = ctx.clone();
        let work = move || {
            // Without another thread the window's own has to do it, as it would later.
            let mut bench = Bench::new(other(&ctx, seat).unwrap_or(ctx));
            for kernel in asked {
                if tell.send(bench.compile(&kernel)).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name(THREAD.into());
        Self {
            ctx: given,
            seat,
            orders: Some(orders),
            done,
            waits: false,
            thread: Some(thread.spawn(work).expect("a thread")),
        }
    }

    /// Compile `kernel`. Does nothing while [`Self::is_busy`].
    pub fn order(&mut self, kernel: Kernel) {
        if !self.is_busy() {
            // The one before was too much for it.
            if self.thread.as_ref().is_none_or(|t| t.is_finished()) {
                *self = Self::at(&self.ctx, self.seat);
            }
            let orders = self.orders.as_ref().expect("until it is dropped");
            self.waits = orders.send(kernel).is_ok();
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
            smith.order(kernel);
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

    /// The sixth moon thrown in slow motion stopped the picture: none were made then, and
    /// at other times only for one moon more than there were.
    #[test]
    fn what_a_run_needs_soonest_comes_first() {
        let mut ready = Ready::default();
        let mut made = vec![];
        // Two moons, and each number of them has three kernels.
        while let Some(o) = ready.next(&order(2, [])) {
            ready.ask(o);
            ready.done(o, o.form < 3);
            // Too late: it was for another ring.
            ready.done(Order { of: u64::MAX, ..o }, false);
            made.push((o.moons, o.form));
        }
        let numbers: Vec<_> = made.chunks(4).map(|c| c[0].0).collect();
        assert_eq!(numbers, [2, 3, 1, 4, 0, 5, 6, 7, 8]);
        assert!((0..=MAX_MOONS).all(|m| ready.is(m)));
        // A third moon while the kernels for two are made.
        let mut ready = Ready::default();
        let next = |ready: &Ready, moons| {
            let o = ready.next(&order(moons, [])).unwrap();
            ((o.moons, o.form), o)
        };
        let first = next(&ready, 2);
        ready.ask(first.1);
        let second = next(&ready, 2);
        ready.ask(second.1);
        assert_eq!(
            [first.0, second.0, next(&ready, 3).0],
            [(2, 0), (2, 1), (3, 0)]
        );
        // The second is the last, and the first takes longer.
        ready.done(second.1, false);
        assert!(!ready.is(2) && next(&ready, 2).0 == (3, 0));
        ready.done(first.1, true);
        assert!(ready.is(2));
        // A record says what comes.
        assert_eq!(order(1, [2, 3, 2, 5]), [1, 2, 3, 5, 0, 4, 6, 7, 8]);
    }

    /// Once the smith is through, no moon that comes, goes or meets another one stops the
    /// picture, however slowly or fast time goes, and no way back does: nothing is compiled any more by the
    /// thread that the window needs.
    #[test]
    fn nothing_is_compiled_in_play_once_the_smith_is_through() {
        use crate::sim::{Clock, MoonChange};
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        // The largest is drawn with two writes for each particle.
        let discrete = ctx.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
        let sizes = [4096, (1 << 20) + 1, 10_000_000];
        let sizes = sizes.into_iter().take(2 + discrete as usize);
        for (n, solid) in sizes.flat_map(|n| [(n, true), (n, false)]) {
            let mut c = Clock::new(ctx, n, 7, None, None, 0).unwrap();
            assert!(c.want_solid(ctx, solid));
            c.sim().prepare_move(&ctx.client);
            let mut ready = Ready::default();
            let mut smiths: Vec<_> = (0..MOST).map(|k| (Smith::at(ctx, k), None)).collect();
            while (0..=MAX_MOONS).any(|m| !ready.is(m)) {
                for (smith, at) in &mut smiths {
                    if let Some(more) = smith.finished() {
                        ready.done(at.take().unwrap(), more);
                    }
                    if at.is_none()
                        && let Some(o) = ready.next(&order(1, []))
                    {
                        smith.order(Kernel::of(c.sim(), o.moons, o.form, false));
                        ready.ask(o);
                        *at = Some(o);
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!((0..=MAX_MOONS).all(|m| ready.is(m)));
            let known = ctx.kernels_made().len();
            let mut most = 0;
            for frame in -60i32..900 {
                // Nobody touches the moon at first. Then a new one comes every half second,
                // and later there is one less.
                if frame >= 0 && frame % 30 == 0 {
                    let turn = frame as f64 * 0.7;
                    let pos = [0.95 * turn.cos(), 0.95 * turn.sin()];
                    let push = [-0.28 * turn.cos(), -0.28 * turn.sin()];
                    let last = c.sim().shown_moons(0.0).last().map(|m| m.id);
                    c.pending_moons.push(match (frame / 30, last) {
                        (0, _) => MoonChange::Throw { id: 0, pos, push },
                        (k, Some(id)) if k > 18 => MoonChange::Remove { id },
                        _ => MoonChange::Add {
                            mass: 1e-5,
                            pos,
                            push,
                        },
                    });
                }
                c.slow.on = frame % 200 < 100;
                c.speed = [0.03, 0.5, 3.0, 40.0][frame.rem_euclid(200) as usize / 50];
                let budget = c.plan(1.0 / 60.0);
                // Not every picture is worked out with a step.
                if c.sim().is_compact() && frame % 3 != 0 {
                    c.sim().want_image(view(c.tau_after(budget)));
                }
                c.step(budget);
                let _ = c.sim().sprites(&ctx.client, c.tau());
                let _ = c.sim().image(&ctx.client, view(c.tau()));
                most = most.max(c.moon_count());
                // Nine are refused, and that is said here.
                c.error = None;
            }
            // Back to where there were half as many, and to the start.
            for part in [2, 100] {
                let to = c.run.tick() / part;
                c.request_seek(ctx, to).unwrap();
                while c.seeking() {
                    c.step(64);
                    assert!(c.error.is_none(), "{:?}", c.error);
                }
                let _ = c.sim().sprites(&ctx.client, c.tau());
                let _ = c.sim().image(&ctx.client, view(c.tau()));
            }
            let _ = cubecl::future::block_on(ctx.client.sync());
            assert_eq!(most, MAX_MOONS);
            let late = ctx.kernels_made().split_off(known);
            let late: Vec<_> = late.iter().filter(|m| m.server == 0).collect();
            assert!(late.is_empty(), "{n}, solid {solid}: {late:#?}");
        }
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
            smith.order(ring);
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
