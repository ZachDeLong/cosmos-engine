//! What the card needs for the planets before anybody needs it there. First the kernels that move the asteroids among the planets, made by several smiths: while
//! somebody is still at the ring, and then beside the pictures of the planets.
//!
//! They depend on how many bodies pull, and on nothing else. Without this whoever came to the
//! planets waited for all of them, one after the other: 3 seconds, and 11 at the first start of
//! a program (research/notes/for-players.md).
//!
//! Then what two worlds that break need. That is made again when they do, but the driver knows
//! it from then on.

use crate::kernels::{Kernel, Smith, crew};
use cosmos_core::belt_run::Start;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::PARTS;
use cosmos_gpu::belt_run::kernels_for;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// So many of them a belt needs to be drawn: those for the bodies that are there.
pub const TO_SEE: usize = PARTS;
/// And so many to be played with: also those for one body more.
pub const TO_PLAY: usize = 2 * PARTS;

pub struct Ahead {
    start: Start,
    /// Each at a seat of its own, and which kernel it is at.
    smiths: Vec<(Smith, usize)>,
    /// So many have been ordered.
    asked: usize,
    done: Vec<bool>,
    /// Set once the driver has seen what a hit needs. `None`: nobody has begun.
    hit: Option<Arc<AtomicBool>>,
}

impl Ahead {
    /// For runs that begin with the bodies of `start`.
    pub fn new(start: &Start) -> Self {
        // The last one is for all that a run does besides its steps.
        let all = kernels_for(start) + 1;
        Self {
            start: start.clone(),
            smiths: vec![],
            asked: 0,
            done: vec![false; all],
            hit: None,
        }
    }

    /// Whether a run that begins so needs the same ones.
    pub fn is_for(&self, start: &Start) -> bool {
        let of = |s: &Start| (s.whole, s.bodies.len());
        of(&self.start) == of(start)
    }

    /// Once a frame: hear what is done, and order what comes next.
    pub fn tend(&mut self, ctx: &GpuContext) {
        for (smith, at) in &mut self.smiths {
            // One that cannot be made is made by whoever needs it, who has a say then.
            if smith.finished().is_some() {
                self.done[*at] = true;
            }
        }
        for seat in 0..crew() {
            if self.asked == self.done.len() {
                return;
            }
            if seat == self.smiths.len() {
                self.smiths.push((Smith::at(ctx, seat), 0));
            }
            let (smith, at) = &mut self.smiths[seat];
            if !smith.is_busy() {
                let start = Box::new(self.start.clone());
                smith.order(Kernel::Belt {
                    start,
                    call: self.asked,
                });
                *at = self.asked;
                self.asked += 1;
            }
        }
    }

    /// Once a frame, where worlds break: when all the others are there, what a hit needs. `out`:
    /// how the window's pictures are written.
    pub fn tend_hits(&mut self, ctx: &GpuContext, out: wgpu::TextureFormat) {
        if self.hit.is_some() || !self.is_done() {
            return;
        }
        let (card, done) = (
            crate::belt_mode::broken::card(ctx),
            Arc::<AtomicBool>::default(),
        );
        self.hit = Some(done.clone());
        crate::beside::spawn(move || {
            crate::turns::after_the_picture();
            let begun = std::time::Instant::now();
            cosmos_crash::live::Run::ahead(&card, out);
            drop(crate::render::glare::Glare::new(&card.device));
            eprintln!(
                "what a hit needs took {:.2} s",
                begun.elapsed().as_secs_f64()
            );
            done.store(true, Relaxed);
        });
    }

    /// Whether [`Self::tend_hits`] is through.
    #[cfg(test)]
    pub fn knows_hits(&self) -> bool {
        self.hit.as_ref().is_some_and(|h| h.load(Relaxed))
    }

    /// Whether the first `n` are made.
    pub fn has(&self, n: usize) -> bool {
        self.done.iter().take(n).all(|d| *d)
    }

    /// Whether there is nothing left to make.
    pub fn is_done(&self) -> bool {
        self.has(usize::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmos_reference::planets::{HORIZONS_DAY, whole_on};
    use std::time::{Duration, Instant};

    const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;

    /// All of them get made, the ones that are needed first come first, and a second time they
    /// are there already.
    #[test]
    fn they_are_made_once() {
        let Some((ctx, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let start = whole_on(0, 1, HORIZONS_DAY);
        let mut took = vec![];
        for _ in 0..2 {
            let begun = Instant::now();
            let mut ahead = Ahead::new(&start);
            assert!(ahead.is_for(&start) && !ahead.is_for(&Start::empty()));
            assert!(!ahead.has(1) && !ahead.is_done());
            let mut had = [false; 2];
            while !ahead.is_done() {
                ahead.tend(ctx);
                let has = [TO_SEE, TO_PLAY].map(|n| ahead.has(n));
                assert!(!has[1] || has[0]);
                assert!(!had[0] || has[0], "what is there stays there");
                had = has;
                assert!(begun.elapsed() < Duration::from_secs(120));
                std::thread::sleep(Duration::from_millis(1));
                // Nothing of a hit before that.
                ahead.tend_hits(ctx, OUT);
                assert_eq!(ahead.hit.is_some(), ahead.is_done());
            }
            assert_eq!(had, [true; 2]);
            while !ahead.knows_hits() {
                assert!(begun.elapsed() < Duration::from_secs(120));
                std::thread::sleep(Duration::from_millis(1));
            }
            took.push(begun.elapsed().as_secs_f64());
        }
        println!("{took:.2?} s");
    }
}
