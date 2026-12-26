//! Compiles the kernels of a large ring while another ring is on screen
//! (docs/LOADING.md).
//!
//! The first time on a computer, a kernel takes up to 0.15 s to compile, and
//! the window waits for whatever its device compiles. So each is compiled on
//! another device before. The driver remembers it, and on the window's own
//! device it then takes 5 to 30 ms.

use crate::between;
use crate::compact::{CHUNK, View};
use crate::context::GpuContext;
use crate::loading::{Progress, named, ring_in};
use crate::moons;
use crate::ring_count::Grid;
use crate::ring_session::GpuRing;
use crate::solid::{self, FORMS};
use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::TracerMethod;
use cosmos_core::scenario::RingKind;
use cosmos_core::session::RingBackend;
use cosmos_reference::moons::MAX_MOONS;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

/// The parts of [`play`] that every ring needs, the others being for several
/// moons: in a new run, and then in one from a file that was made before steps
/// about the moons.
const FIRST: usize = 9;
const SEVERAL: usize = 2 * (MAX_MOONS + 1);
const ALL: usize = FIRST + 2 * SEVERAL;
/// Behind those, the parts for solid moons, [`FORMS`] for each number of them.
const SOLID: usize = ALL + FORMS * (MAX_MOONS + 1);

/// The second device, for every rehearsal. CubeCL never lets go of one, so there is no
/// more than this.
#[derive(Clone, Default)]
pub struct Aside(Arc<OnceLock<Option<GpuContext>>>);

impl Aside {
    fn of(&self, ctx: &GpuContext) -> Option<GpuContext> {
        self.0.get_or_init(|| ctx.aside()).clone()
    }
}

/// It runs on a thread of its own. Dropping it ends it.
pub struct Rehearsal {
    /// Done with what a ring with one moon needs, and with one solid moon.
    first: Arc<[OnceLock<()>; 2]>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Rehearsal {
    pub fn start(ctx: &GpuContext, aside: &Aside) -> Self {
        let first = Arc::<[OnceLock<()>; 2]>::default();
        let stop = Arc::<AtomicBool>::default();
        let (tell, told) = (Arc::clone(&first), Arc::clone(&stop));
        let (ctx, aside) = (ctx.clone(), aside.clone());
        let thread = named().spawn(move || {
            // Whoever waits must not wait for ever if this fails.
            let _tell = Tell(&tell);
            let Some(ctx) = aside.of(&ctx) else { return };
            let kind = RingKind::Standard;
            let ring = ring_in(&ctx, kind, 0, 64, CHUNK, 1, &Progress::default());
            let Ok((_, mut ring)) = ring else { return };
            if ring.set_method(TracerMethod::AboutMoons).is_err() {
                return;
            }
            // One solid moon comes right after what every ring needs, and old files last.
            let one = ALL + FORMS..ALL + 2 * FORMS;
            let new = FIRST..FIRST + SEVERAL;
            let parts = (0..FIRST).chain(one.clone()).chain(new);
            let parts = parts.chain(ALL..SOLID).chain(FIRST + SEVERAL..ALL);
            for (done, part) in parts.enumerate() {
                if let Some(k) = [FIRST, FIRST + one.len()].iter().position(|&d| d == done) {
                    tell[k].get_or_init(|| ());
                }
                if told.load(Relaxed) || play(&ctx, &mut ring, part).is_none() {
                    return;
                }
                let _ = cubecl::future::block_on(ctx.client.sync());
            }
        });
        Self {
            first,
            stop,
            thread: Some(thread.expect("a thread")),
        }
    }

    /// Wait until everything is compiled that a ring with one moon needs, or
    /// with one `solid` moon.
    pub fn wait(&self, solid: bool) {
        self.first[solid as usize].wait();
    }

    pub fn is_over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Rehearsal {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The same for what a ring needs beside that to stop the spray (ADR-048), some 85
/// kernels for a large one. Only for a player who wants it.
pub struct SprayRehearsal {
    /// Done with what one moon needs, and with all of it.
    done: Arc<[OnceLock<()>; 2]>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SprayRehearsal {
    /// For a `large` ring, or for one in the plain form.
    pub fn start(ctx: &GpuContext, aside: &Aside, large: bool) -> Self {
        let done = Arc::<[OnceLock<()>; 2]>::default();
        let stop = Arc::<AtomicBool>::default();
        let (tell, told) = (Arc::clone(&done), Arc::clone(&stop));
        let (ctx, aside) = (ctx.clone(), aside.clone());
        let thread = named().spawn(move || {
            // If this fails the window compiles them itself.
            let _tell = Tell(&tell);
            let Some(ctx) = aside.of(&ctx) else { return };
            let ring = match large {
                true => {
                    let kind = RingKind::Standard;
                    ring_in(&ctx, kind, 0, 64, CHUNK, 1, &Progress::default()).ok()
                }
                false => Header::ring_scenario(0, 64).ok().and_then(|(h, sc)| {
                    let ring = GpuRing::plain(&ctx, &sc, h.dt, ENCOUNTER_HILL_FACTOR, None);
                    Some((h, ring.ok()?))
                }),
            };
            let Some((_, ring)) = ring else { return };
            for moons in (1..=MAX_MOONS).chain([0]) {
                for form in 0.. {
                    if told.load(Relaxed) {
                        return;
                    }
                    if !ring.sim.prepare_spray(&ctx.client, moons, large, form) {
                        break;
                    }
                    let _ = cubecl::future::block_on(ctx.client.sync());
                }
                if moons == 1 {
                    tell[0].get_or_init(|| ());
                }
            }
        });
        Self {
            done,
            stop,
            thread: Some(thread.expect("a thread")),
        }
    }

    /// For how many moons the driver knows the kernels: none, one or any number.
    pub fn moons(&self) -> usize {
        match [0, 1].map(|k| self.done[k].get().is_some()) {
            [false, _] => 0,
            [true, false] => 1,
            [true, true] => MAX_MOONS + 1,
        }
    }
}

impl Drop for SprayRehearsal {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Tell<'a>(&'a [OnceLock<()>; 2]);

impl Drop for Tell<'_> {
    fn drop(&mut self) {
        for told in self.0 {
            told.get_or_init(|| ());
        }
    }
}

/// Let `ring` do one of the things that large rings do. Each needs one new
/// kernel or a few small ones. `None` if it could not.
fn play(ctx: &GpuContext, ring: &mut GpuRing, part: usize) -> Option<()> {
    let view = |tau| View {
        view_proj: [0.0; 16],
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.26,
        moon_radius: 0.022,
        tau,
        size: (8, 8),
        radial: false,
        gain: 1.0,
    };
    match part {
        0 | 1 => {
            let (c, pass) = (ring.sim.compact.as_ref()?, ring.sim.pass());
            c.draw_with(&ctx.client, &pass, view(part as f64), part == 0);
            if part == 0 {
                between::prepare(&ctx.client, &c.chunks[0], 1, false, false, true);
            }
        }
        2 | 7 => {
            ring.sim.want_image(view(part as f64));
            ring.advance_batches(&[1], true).ok()?;
        }
        3 | 8 => ring.advance(1).ok()?,
        4 => {
            let _ = ring.sim.summary(&ctx.client);
            let grid = Grid {
                from: 0.0,
                to: 1.0,
                wide: 16,
                round: 1,
            };
            ring.sim.count(&ctx.client, grid, 0.0)?;
        }
        5 => drop(ring.sim.snapshot(&ctx.client)?),
        6 => {
            let thrown = MoonMove::thrown(ring.sim.step, [0.95, 0.0], [0.0, 0.01], 1e-5);
            ring.move_moon(&thrown).ok()?;
        }
        ALL.. => {
            let k = part - ALL;
            let chunk = &ring.sim.compact.as_ref()?.chunks[0];
            solid::prepare(&ctx.client, chunk, k / FORMS, true, k % FORMS, false);
        }
        _ => {
            let k = part - FIRST;
            let chunk = &ring.sim.compact.as_ref()?.chunks[0];
            let (k, near) = (k % SEVERAL, k < SEVERAL);
            moons::prepare(&ctx.client, chunk, k / 2, k % 2 == 1, near);
            if k % 2 == 0 {
                between::prepare(&ctx.client, chunk, k / 2, near, false, true);
            }
        }
    }
    Some(())
}
