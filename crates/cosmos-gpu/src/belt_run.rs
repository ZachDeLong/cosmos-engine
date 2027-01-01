//! A run of the belt on the card (ADR-052). `cosmos_reference::belt_run` says
//! what a run is and drives it; here are the belt it drives, and how much of the
//! card's memory may go to moments it can go back to.

use crate::GpuContext;
use crate::asleep::Asleep;
use crate::belt::{Belt, Block, PARTS, Saved, Sight, Stand, WORDS};
use cosmos_core::Vec3;
use cosmos_core::belt_run::{Deed, MAX_ASTEROIDS, Start};
use cosmos_reference::belt::{Asteroid, Heavies};
use cosmos_reference::belt_run::{Run, Stepper, change, heavies};
use cosmos_reference::moons::{Ended, MAX_MOONS, Moon};
use cosmos_reference::named::Named;

/// Bytes of an asteroid, and again in every moment that is kept.
pub const BYTES_EACH: u64 = WORDS as u64 * 4;
/// What they take up on the card: buffers are rounded up and packed in pages.
/// Measured, a fifth more (research/notes/belt-replay.md).
pub const TAKEN_EACH: u64 = 34;
/// Left free for the picture, for uploads and for other programs.
const SPARE: u64 = 1 << 30;
/// All kept moments together take no more than this, however large the card.
const MOST_KEPT: u64 = 7_000_000_000;
/// The same if the driver does not say how much is free.
const MOST_KEPT_UNKNOWN: u64 = 300 << 20;
/// More would not make going back faster than a player can tell.
const MOST_KEEPS: u64 = 24;

/// Kernels are made ahead for so many bodies that pull at asteroids: the giants and six
/// thrown ones.
const MOST_READY: usize = 10;

/// How many moments of `asteroids` may be kept beside the belt itself, with
/// `free` bytes left on the card. 0: going back makes the belt again.
pub fn keeps_for(asteroids: u64, free: Option<u64>) -> usize {
    let room = free.map_or(MOST_KEPT_UNKNOWN, |f| {
        f.saturating_sub(SPARE).min(MOST_KEPT)
    });
    (room / (asteroids.max(1) * TAKEN_EACH)).min(MOST_KEEPS) as usize
}

/// [`keeps_for`] on this card, beside a belt of `asteroids` that is still to be
/// made.
pub fn keeps_on(ctx: &GpuContext, asteroids: u64) -> usize {
    // Buffers of a belt that is gone may still be held for reuse.
    let _ = ctx.client.memory_cleanup();
    let belt = asteroids * TAKEN_EACH;
    let free = ctx.free_memory(belt + MOST_KEPT + SPARE);
    keeps_for(asteroids, free.map(|f| f.saturating_sub(belt)))
}

/// Refuse a belt of `asteroids` if the card has no room for it. `held`: bytes
/// that are given back before it is made.
pub fn check_room(ctx: &GpuContext, asteroids: u64, held: u64) -> Result<(), String> {
    let _ = ctx.client.memory_cleanup();
    let need = asteroids * TAKEN_EACH + SPARE;
    match ctx.free_memory(need) {
        Some(free) => fits(asteroids, free + held),
        None => Ok(()),
    }
}

/// [`check_room`] with `free` bytes.
fn fits(asteroids: u64, free: u64) -> Result<(), String> {
    let need = asteroids * TAKEN_EACH + SPARE;
    if free >= need {
        return Ok(());
    }
    let gb = |b: u64| b as f64 / 1e9;
    let most = (free.saturating_sub(SPARE) / TAKEN_EACH).min(MAX_ASTEROIDS) / 1_000_000;
    let advice = match most {
        0 | 1 => "Try 1 million.".into(),
        n => format!("Try {n} million or fewer."),
    };
    Err(format!(
        "not enough graphics memory for {:.1} million asteroids: they need {:.1} GB and about \
         {:.1} GB is free. {advice}",
        asteroids as f64 / 1e6,
        gb(need),
        gb(free),
    ))
}

/// A belt on the card, as a run steps it.
pub struct CardBelt {
    belt: Belt,
    ctx: GpuContext,
    see: Option<Sight>,
    /// Those with a name, which take the same steps on the processor.
    named: Named,
}

pub type CardRun = Run<CardBelt>;

/// So many bodies fewer than at the start are ready for too.
const FEWER: usize = 2;

/// The number of bodies that kernels are made for at the `k`th turn, if there may be up
/// to `fewer` than `bodies`.
fn how_many(bodies: usize, fewer: usize, k: usize) -> usize {
    match k {
        0 | 1 => bodies + k,
        k if k < 2 + fewer => bodies - (k - 1),
        k => bodies + k - fewer,
    }
}

/// For how many bodies kernels are made ahead, and up to how many fewer than at the start. More
/// are possible, but few will ever throw so many heavy things at once: then a frame waits for a
/// kernel.
fn ahead_for(whole: bool, bodies: usize) -> (usize, usize) {
    match whole {
        true => (MOST_READY, bodies.saturating_sub(1).min(FEWER)),
        false => (MAX_MOONS, 0),
    }
}

/// How many calls of [`CardBelt::prepare`] there are something to do for, in a run that begins
/// so.
pub fn kernels_for(start: &Start) -> usize {
    let bodies = heavies(start).moons.list.len();
    let (most, fewer) = ahead_for(start.whole, bodies);
    let made = |k: &usize| how_many(bodies, fewer, *k) <= most;
    PARTS * (0..).take_while(made).count()
}

#[test]
fn kernels_are_made_for_fewer_bodies_too() {
    let all = |fewer| [0, 1, 2, 3, 4, 5].map(|k| how_many(7, fewer, k));
    assert_eq!(all(2), [7, 8, 6, 5, 9, 10]);
    assert_eq!(all(0), [7, 8, 9, 10, 11, 12]);
}

impl CardBelt {
    /// The bodies of `start`, and no asteroids yet: [`Self::add`].
    pub fn new(ctx: &GpuContext, start: &Start) -> Self {
        Self {
            belt: Belt::new(&ctx.client, &[], heavies(start)),
            ctx: ctx.clone(),
            see: None,
            named: Named::default(),
        }
    }

    /// Follow these beside the others: number, place and speed at the start.
    pub fn follow(&mut self, named: &[(u32, Vec3, Vec3)]) {
        self.named = Named::new(named, &self.belt.heavies);
    }

    /// Those with a name, and where they are `tau` into the next step. `shown`:
    /// where the bodies are then.
    pub fn named(&self, tau: f64, shown: &[Moon]) -> Vec<(u32, Vec3)> {
        self.named.places(&self.belt.heavies, tau, shown)
    }

    /// Put more asteroids behind the others.
    pub fn add(&mut self, part: &[Asteroid]) {
        self.belt.add(&self.ctx.client, part);
    }

    /// See [`Belt::put`].
    pub fn put(&mut self, block: Block) {
        self.belt.put(block);
    }

    /// What to draw at the end of the next steps. Without this nothing is.
    pub fn look(&mut self, see: Option<Sight>) {
        self.see = see;
    }

    /// See [`Belt::stand`].
    pub fn stand(&mut self, stand: Option<Stand>) {
        self.belt.stand = stand;
    }

    /// Draw the present moment, `tau` into the next step.
    pub fn draw(&mut self, tau: f64) {
        if let Some(see) = self.see {
            self.belt.draw(&self.ctx.client, &Sight { tau, ..see });
        }
    }

    /// See [`Belt::prepare`]. One kernel at each call, and in the order in which they
    /// will be needed: those for `bodies` first, then for one more, for one or two fewer
    /// (a planet that falls into the Sun), and so on. `false`: there are none left.
    pub fn prepare(&self, bodies: usize, call: usize) -> bool {
        let (most, fewer) = ahead_for(self.belt.heavies.whole.is_some(), bodies);
        let nb = how_many(bodies, fewer, call / PARTS);
        let part = call % PARTS;
        if nb <= most {
            self.belt.prepare(&self.ctx.client, nb, part);
        }
        nb <= most
    }

    pub fn belt(&self) -> &Belt {
        &self.belt
    }

    /// See [`Belt::sleep`] and [`Belt::wake`].
    pub fn sleep(&mut self, to: &mut Asleep) -> bool {
        self.belt.sleep(&self.ctx.client, to)
    }

    pub fn wake(&mut self, from: &mut Asleep) -> bool {
        self.belt.wake(&self.ctx.client, from)
    }

    /// See [`Belt::set_pace`].
    pub fn set_pace(&mut self, work: u64) {
        self.belt.set_pace(work);
    }

    pub fn read(&self) -> Vec<Asteroid> {
        self.belt.read(&self.ctx.client)
    }
}

impl Stepper for CardBelt {
    type Kept = (Saved, Named);

    fn heavies(&self) -> &Heavies {
        &self.belt.heavies
    }

    fn advance(&mut self, steps: usize, tau: Option<f64>) -> Vec<(u64, Ended)> {
        if steps > 0 && !self.named.is_empty() {
            self.named.advance(self.belt.heavies.clone(), steps);
        }
        let see = tau.and_then(|tau| self.see.map(|s| Sight { tau, ..s }));
        self.belt.advance(&self.ctx.client, steps, see.as_ref())
    }

    fn change(&mut self, deed: &Deed) {
        let mut h = self.belt.heavies.clone();
        let turn = change(&mut h, deed).expect("an allowed change");
        self.named.change(&self.belt.heavies, &h, &turn);
        self.belt.change(&self.ctx.client, h, &turn);
    }

    fn until(&mut self, tick: Option<u64>) {
        self.belt.heavies.until(tick);
    }

    fn keep(&mut self, old: Option<Self::Kept>) -> Option<Self::Kept> {
        if old.is_none() {
            // Others may have taken what was free at the start.
            let need = self.belt.len() as u64 * TAKEN_EACH + SPARE;
            if self.ctx.free_memory(need).is_some_and(|free| free < need) {
                return None;
            }
        }
        let old = old.map(|o| o.0);
        Some((self.belt.save(&self.ctx.client, old), self.named.clone()))
    }

    fn go_to(&mut self, (belt, named): &Self::Kept) {
        self.belt.restore(&self.ctx.client, belt);
        self.named.clone_from(named);
    }

    fn give_back(&mut self) {
        let _ = self.ctx.client.memory_cleanup();
    }

    fn hash(&self) -> u64 {
        self.belt.hash(&self.ctx.client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    #[test]
    fn small_cards_keep_fewer_moments_or_none() {
        let million = 1_000_000;
        // On 16 GB with the window open.
        assert_eq!(keeps_for(50 * million, Some(12 * GB)), 4);
        assert_eq!(keeps_for(10 * million, Some(12 * GB)), 20);
        assert_eq!(keeps_for(million, Some(12 * GB)), 24);
        // 50 million on 8 GB, 6 GB and 4 GB.
        assert_eq!(keeps_for(50 * million, Some(5 * GB)), 2);
        assert_eq!(keeps_for(50 * million, Some(3 * GB)), 1);
        assert_eq!(keeps_for(50 * million, Some(GB)), 0);
        assert_eq!(keeps_for(50 * million, None), 0);
        assert!(keeps_for(million, None) > 5);
        for n in [1, 1000, million, 134 * million] {
            for free in [0, GB, 3 * GB, 100 * GB] {
                let bytes = keeps_for(n, Some(free)) as u64 * n * TAKEN_EACH;
                assert!(bytes <= free.saturating_sub(SPARE).min(MOST_KEPT));
            }
        }
    }

    #[test]
    fn a_belt_that_does_not_fit_is_refused_with_advice() {
        assert_eq!(fits(50_000_000, 4 * GB), Ok(()));
        let e = fits(100_000_000, 3 * GB).unwrap_err();
        assert!(e.contains("100.0 million asteroids"), "{e}");
        assert!(e.ends_with("Try 63 million or fewer."), "{e}");
        assert!(fits(5_000_000, GB).unwrap_err().ends_with("Try 1 million."));
    }
}
