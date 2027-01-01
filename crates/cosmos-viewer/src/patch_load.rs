//! A new ring patch is made on a thread of its own, while the one on screen
//! goes on (docs/RING-PATCH.md, section 7).
//!
//! The thread places the particles, tries which gravity suits the card
//! (`cosmos_gpu::patch_fit`) and hands the patch over. It tries on another
//! device of the same card, because the window waits for every kernel that its
//! own device compiles for the first time. The driver remembers them, and here
//! they then take a few milliseconds each. The new patch does its first step
//! hidden, one pass a frame, so that these come one at a time too.

use crate::hud::count_text;
use crate::loading;
use crate::patch_mode::{Choice, MOST_HILL};
use cosmos_gpu::GpuContext;
use cosmos_gpu::loading::{Progress, spawn};
use cosmos_gpu::patch::{Patch, scatter_sized};
use cosmos_gpu::patch_fit::{Fit, MOST_PAIRS, fit};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

/// A patch ready to run, and what it was made for.
pub struct Made {
    pub patch: Patch,
    pub choice: Choice,
    /// How gravity works in it, and how long a step took.
    pub fit: Fit,
}

/// How far the thread is with placing the particles and with trying gravity.
#[derive(Default)]
pub struct Stages {
    placed: Progress,
    tried: Progress,
}

impl Stages {
    fn share(&self) -> f32 {
        0.5 * (self.placed.share() + self.tried.share())
    }

    fn cancel(&self) {
        self.placed.cancel();
        self.tried.cancel();
    }
}

/// Make a patch as `choice` says. What suits the card is tried on `beside`,
/// which may be the same device.
pub fn make(
    ctx: &GpuContext,
    beside: &GpuContext,
    choice: &Choice,
    seed: u64,
    stages: &Stages,
) -> Result<Made, String> {
    let (n, setup) = (choice.particles, choice.setup());
    let needed = choice.bytes();
    let too_little = || (ctx.free_memory(needed)).is_some_and(|free| free < needed);
    // What was dropped before is held for reuse. Giving it back takes the
    // driver a moment, in which nothing else happens.
    if too_little() {
        let _ = ctx.client.memory_cleanup();
    }
    if too_little() {
        let many = count_text(n);
        return Err(format!(
            "This graphics card has too little free memory for {many} particles."
        ));
    }
    // Gravity may be turned on later, so the start does not depend on it.
    let sizes = choice.sizes();
    let start = scatter_sized(n, setup.size, choice.hill, sizes, seed, &stages.placed);
    let (pos, vel) = start.map_err(|e| e.to_string())?;
    let with = |ctx: &GpuContext, hill: f64| {
        let setup = cosmos_gpu::patch::Setup { hill, ..setup };
        Patch::with_sizes(&ctx.client, setup, sizes, &pos, &vel).map_err(|e| e.to_string())
    };
    let fit = with(beside, choice.hill).and_then(|mut trial| {
        let fit = fit(&beside.client, &mut trial, MOST_HILL, &stages.tried);
        fit.map_err(|e| e.to_string())
    });
    if ctx.cube_device != beside.cube_device {
        let _ = beside.client.memory_cleanup();
    }
    let fit = fit?;
    let mut patch = with(ctx, setup.hill)?;
    patch.use_mesh(&ctx.client, fit.mesh);
    patch.cut_pairs(fit.most_pieces);
    Ok(Made {
        patch,
        choice: *choice,
        fit,
    })
}

/// Find out how fast this card adds up all pairs, which it remembers. Beside a
/// large patch that runs already it would look too slow for it.
pub fn time_pairs(ctx: &GpuContext) {
    let few = Choice {
        particles: MOST_PAIRS,
        ..Default::default()
    };
    // If it does not work now, it is tried again when it is needed.
    let _ = make(ctx, ctx, &few, crate::SEED, &Stages::default());
}

/// A patch on its way.
struct Loading {
    choice: Choice,
    stages: Arc<Stages>,
    news: Receiver<Result<Made, String>>,
    since: Instant,
}

/// At most one patch is on its way. Whoever wants another one stops it.
#[derive(Default)]
pub struct Loader {
    now: Option<Loading>,
    /// The last thread started. The next one waits until it has ended, because
    /// it holds graphics memory till then.
    thread: Option<JoinHandle<()>>,
    /// The other thread in front of the device ([`GpuContext::beside`]). CubeCL never lets
    /// go of one, so one is enough.
    beside: Arc<OnceLock<Option<GpuContext>>>,
}

impl Loader {
    /// Make a patch as `choice` says. Stops the one on its way.
    pub fn start(&mut self, ctx: &GpuContext, choice: Choice, seed: u64) {
        self.cancel();
        let stages = Arc::new(Stages::default());
        let (tell, news) = channel();
        self.now = Some(Loading {
            choice,
            stages: stages.clone(),
            news,
            since: Instant::now(),
        });
        let (ctx, beside) = (ctx.clone(), self.beside.clone());
        let last = self.thread.take();
        self.thread = Some(spawn(move || {
            crate::turns::after_the_picture();
            if let Some(last) = last {
                let _ = last.join();
            }
            if stages.placed.is_cancelled() {
                return;
            }
            let other = beside.get_or_init(|| ctx.beside());
            let other = other.as_ref().unwrap_or(&ctx);
            let made = make(&ctx, other, &choice, seed, &stages);
            // An error only says that nobody waits for it any more.
            let _ = tell.send(made);
        }));
    }

    pub fn cancel(&mut self) {
        if let Some(now) = self.now.take() {
            now.stages.cancel();
        }
    }

    /// What is on its way.
    pub fn choice(&self) -> Option<&Choice> {
        self.now.as_ref().map(|n| &n.choice)
    }

    /// The new patch, or why there is none, once that is settled.
    pub fn news(&mut self) -> Option<Result<Made, String>> {
        let news = match self.now.as_ref()?.news.try_recv() {
            Ok(news) => news,
            Err(TryRecvError::Empty) => return None,
            // It panicked.
            Err(TryRecvError::Disconnected) => Err("The new patch could not be made.".into()),
        };
        self.now = None;
        Some(news)
    }

    /// What to show, if anything. A quick one is not worth a flash of it.
    pub fn shown(&self) -> Option<loading::Shown> {
        let now = self.now.as_ref()?;
        (now.since.elapsed().as_secs_f64() > 0.25).then(|| loading::Shown {
            text: now.choice.coming(),
            share: 0.95 * now.stages.share(),
            note: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_gpu::patch::Bodies;
    use std::time::Duration;

    fn choice(particles: usize) -> Choice {
        Choice {
            particles,
            ..Default::default()
        }
    }

    /// Wait for the thread as the window does, a step of its patch at a time.
    fn wait(loader: &mut Loader, running: &mut Patch, ctx: &GpuContext) -> Result<Made, String> {
        loop {
            if let Some(news) = loader.news() {
                return news;
            }
            running.step(&ctx.client);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn bits(b: &Bodies) -> Vec<[u32; 4]> {
        let all = b.pos.iter().chain(&b.vel);
        all.map(|v| v.map(f32::to_bits)).collect()
    }

    /// The patch made beside another one is what the same choice gives at once,
    /// and the running one never notices.
    #[test]
    fn a_patch_is_made_beside_the_one_on_screen() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let c = &gpu.client;
        let now = |choice: &Choice, seed| {
            let made = make(gpu, gpu, choice, seed, &Stages::default());
            made.unwrap_or_else(|e| panic!("{e}"))
        };
        let mut running = now(&choice(4_000), 5).patch;
        let mut loader = Loader::default();
        loader.start(gpu, choice(20_000), 6);
        assert_eq!(loader.choice(), Some(&choice(20_000)));
        let mut new = wait(&mut loader, &mut running, gpu).unwrap_or_else(|e| panic!("{e}"));
        assert!(loader.choice().is_none() && loader.news().is_none());
        assert_eq!((new.patch.len(), new.patch.steps_done()), (20_000, 0));
        assert!(new.fit.step_ms > 0.0);
        let mut again = now(&choice(20_000), 6);
        again.patch.use_mesh(c, new.fit.mesh);
        for p in [&mut new.patch, &mut again.patch] {
            (0..5).for_each(|_| p.step(c));
        }
        assert!(bits(&new.patch.bodies(c)) == bits(&again.patch.bodies(c)));

        let mut alone = now(&choice(4_000), 5).patch;
        let shape = running.mesh().map(|m| m.shape());
        alone.use_mesh(c, shape);
        (0..running.steps_done()).for_each(|_| alone.step(c));
        assert!(bits(&running.bodies(c)) == bits(&alone.bodies(c)));
    }

    /// Whoever picks another number while a patch is on its way gets only the
    /// last, and stopping it leaves nothing behind.
    #[test]
    fn only_the_last_choice_counts() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let mut running = make(gpu, gpu, &choice(2_000), 1, &Stages::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .patch;
        let mut loader = Loader::default();
        for n in [1_000_000, 30_000, 500_000, 3_000] {
            loader.start(gpu, choice(n), 1);
            std::thread::sleep(Duration::from_millis(20));
        }
        let new = wait(&mut loader, &mut running, gpu).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(new.patch.len(), 3_000);
        loader.start(gpu, choice(2_000_000), 1);
        std::thread::sleep(Duration::from_millis(50));
        loader.cancel();
        assert!(loader.choice().is_none() && loader.news().is_none());
        let t = Instant::now();
        drop(loader);
        assert!(t.elapsed().as_secs_f64() < 5.0, "it did not stop");
    }
}
