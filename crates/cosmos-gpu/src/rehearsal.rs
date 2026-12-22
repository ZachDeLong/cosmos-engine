//! Compiles the kernels of a large ring while another ring is on screen
//! (docs/LOADING.md).
//!
//! The first time, a kernel takes up to 0.15 s to compile. The window waits for
//! whatever its device compiles, so each kernel is compiled on another device
//! before. The driver remembers it, and on the window's own device it then
//! takes 5 to 30 ms.

use crate::compact::{CHUNK, View};
use crate::context::GpuContext;
use crate::loading::{Progress, ring_in};
use crate::moons;
use crate::ring_session::GpuRing;
use cosmos_core::replay::MoonMove;
use cosmos_core::session::RingBackend;
use cosmos_reference::moons::MAX_MOONS;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

/// Between two kernels the window gets this long to itself.
const PAUSE: Duration = Duration::from_millis(8);
/// The parts of [`play`] that every ring needs, the others being for several
/// moons.
const FIRST: usize = 9;
const ALL: usize = FIRST + 2 * (MAX_MOONS + 1);

/// It runs on a thread of its own. Dropping it ends it.
pub struct Rehearsal {
    first: Arc<OnceLock<()>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Rehearsal {
    /// For large rings on `ctx`, which must be used by the thread that calls
    /// this or by one that shares its stream ([`crate::loading::spawn`]).
    pub fn start(ctx: &GpuContext) -> Self {
        let first = Arc::<OnceLock<()>>::default();
        let stop = Arc::<AtomicBool>::default();
        let (ctx, tell, told) = (ctx.clone(), Arc::clone(&first), Arc::clone(&stop));
        let thread = crate::loading::spawn(move || {
            // Whoever waits must not wait for ever if this fails.
            let _tell = Tell(&tell);
            let mut rings: Vec<_> = [ctx.aside(), Some(ctx)]
                .into_iter()
                .flatten()
                .filter_map(|ctx| {
                    let made = ring_in(&ctx, 0, 64, CHUNK, 1, &Progress::default());
                    made.ok().map(|(_, ring)| (ctx, ring))
                })
                .collect();
            for part in 0..ALL {
                if part == FIRST {
                    tell.get_or_init(|| ());
                }
                for (ctx, ring) in &mut rings {
                    if told.load(Relaxed) {
                        return;
                    }
                    // A failure would show again in the ring itself.
                    let _ = play(ctx, ring, part);
                    let _ = cubecl::future::block_on(ctx.client.sync());
                }
                std::thread::sleep(PAUSE);
            }
        });
        Self {
            first,
            stop,
            thread: Some(thread),
        }
    }

    /// Wait until everything is compiled that a ring with one moon needs.
    pub fn wait_for_first(&self) {
        self.first.wait();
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

struct Tell<'a>(&'a OnceLock<()>);

impl Drop for Tell<'_> {
    fn drop(&mut self) {
        self.0.get_or_init(|| ());
    }
}

/// Let `ring` do one of the things that large rings do. Each needs about one
/// new kernel.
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
        }
        2 | 7 => {
            ring.sim.want_image(view(part as f64));
            ring.advance_batches(&[1], true).ok()?;
        }
        3 | 8 => ring.advance(1).ok()?,
        4 => drop(ring.sim.summary(&ctx.client)),
        5 => drop(ring.sim.snapshot(&ctx.client)?),
        6 => {
            let thrown = MoonMove::thrown(ring.sim.step, [0.95, 0.0], [0.0, 0.01], 1e-5);
            ring.move_moon(&thrown).ok()?;
        }
        _ => {
            let k = part - FIRST;
            let chunk = &ring.sim.compact.as_ref()?.chunks[0];
            moons::prepare(&ctx.client, chunk, k / 2, k % 2 == 1);
        }
    }
    Some(())
}
