//! Which gravity a ring patch gets on this card, found out by timing it
//! (docs/RING-PATCH-MESH.md).
//!
//! Up to [`MOST_PAIRS`] particles the pull is added up between all pairs, if
//! the card can do that in a frame, beside drawing it. More particles and slower
//! cards get the mesh. There the shape makes a difference of up to a third, and
//! which one is fastest depends on how the card's memory compares with its
//! arithmetic. So it tries the likely ones.

use crate::context::Client;
use crate::loading::{Progress, Stopped};
use crate::mesh::{PARTS, Shape, wavelength};
use crate::patch::Patch;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

/// The most particles whose pull is added up between all pairs.
pub const MOST_PAIRS: usize = 60_000;
/// How long the pull between all pairs may take, in ms. A frame at 60 a second
/// has 16.7, of which the viewer keeps at least 0.7 free, and a card that needs
/// 12.8 for the pull needs about 0.8 for the rest of a step and 2.2 for drawing.
/// It is a little more than that because an RTX 5060 Ti, which has to get all
/// pairs, takes 9.3 to 9.6 for them, but 13.1 has been seen.
pub const LONGEST: f64 = 13.2;
/// The same for pieces of many sizes, whose light takes some 3 ms more to draw. An
/// RTX 5060 Ti takes 11.5 for their pull, and with that time ran at a third of its
/// speed. On the mesh it is half a millisecond.
pub const LONGEST_MIXED: f64 = 8.0;
/// The longest that a small piece of it may take, in ms: a quarter of a frame.
const PIECE: f64 = 1e3 / 60.0 / 4.0;
/// Another shape has to be so much faster than the first one tried. Otherwise
/// the choice between equals would be another one every time.
const FASTER: f64 = 0.9;

/// What suits a card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Gravity on a mesh of this shape, or between all pairs.
    pub mesh: Option<Shape>,
    /// How long a whole step takes with it, in ms.
    pub step_ms: f64,
    /// Into how many pieces the pull between all pairs can be cut before that
    /// makes it much slower.
    pub most_pieces: u32,
}

/// Milliseconds until the card has done `job`: the best of `tries`. Whatever
/// else the card is doing can only make it slower.
fn time(client: &Client, tries: usize, mut job: impl FnMut()) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..tries {
        let _ = cubecl::future::block_on(client.sync());
        let t = Instant::now();
        job();
        let _ = cubecl::future::block_on(client.sync());
        best = best.min(t.elapsed().as_secs_f64() * 1e3);
    }
    best
}

/// Milliseconds per pair of the pull between all pairs on this card, as far as
/// it has shown yet. Another program that keeps the card busy can only make it
/// look slower, so what it once did counts from then on.
/// First for equal pieces, then for pieces of many sizes, which take longer.
static PER_PAIR: [Mutex<f64>; 2] = [const { Mutex::new(f64::MAX) }; 2];

/// Whether the pull between all pairs of `patch` takes no longer than a frame
/// has room for, and if so, into how many pieces it can be cut.
fn pairs(client: &Client, patch: &Patch) -> Option<u32> {
    let pairs = (patch.len() as f64).powi(2);
    // What it takes to start any work and wait for it.
    let word = client.empty(4);
    let nothing = || crate::compact::fill(client, &word, 0, 1, 0);
    nothing();
    let start = time(client, 4, nothing);
    let piece = |tries, of| {
        let ms = time(client, tries, || patch.try_pairs(client, of));
        // If starting it seems to be most of that, it was timed at a bad moment.
        (ms - start).max(0.5 * ms)
    };
    patch.try_pairs(client, u32::MAX);
    let mut best = PER_PAIR[usize::from(patch.sizes().is_some())]
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let longest = match patch.sizes() {
        Some(_) => LONGEST_MIXED,
        None => LONGEST,
    };
    let quick = |best: f64| best * pairs < longest;
    // Small pieces first. A long pass would hold up everything else on the card,
    // and very long ones make Windows reset the driver. They keep only a part of
    // a large card busy, so they tell no more than that a card is hopeless.
    if !quick(*best) && piece(4, 64) < PIECE && piece(4, 8) < PIECE {
        // Again and again if it was too long: something else may be on.
        for tries in [4, 12] {
            *best = best.min(piece(tries, 1) / pairs);
            if quick(*best) {
                break;
            }
        }
    }
    let whole = quick(*best).then_some(*best * pairs)?;
    // Every particle has to go through all others, however few there are in a
    // piece. So with too many pieces, most of a large card waits.
    let good = (2..=8).take_while(|&of| piece(3, of) * f64::from(of) < 1.35 * whole);
    Some(good.last().unwrap_or(1))
}

/// Find out what suits the card that `client` belongs to. `patch` is one to try
/// it on, and moves on by some steps. All kernels that it will need get
/// compiled on the way. The mesh has enough layers up to the Hill ratio `hill`.
pub fn fit(
    client: &Client,
    patch: &mut Patch,
    hill: f64,
    progress: &Progress,
) -> Result<Fit, Stopped> {
    patch.use_mesh(client, None);
    let pairs = (patch.len() <= MOST_PAIRS).then(|| pairs(client, patch));
    if let Some(most_pieces) = pairs.flatten() {
        patch.step(client);
        return Ok(Fit {
            mesh: None,
            step_ms: time(client, 4, || patch.step(client)),
            most_pieces,
        });
    }
    let tried = try_shapes(client, patch, hill, progress)?;
    let best = tried
        .into_iter()
        .reduce(|best, t| match t.later_ms < FASTER * best.later_ms {
            true => t,
            false => best,
        });
    let best = best.expect("at least one shape");
    Ok(Fit {
        mesh: Some(best.shape),
        step_ms: best.step_ms,
        most_pieces: u32::MAX,
    })
}

/// How long a step takes with a mesh of this shape, in ms: now, and once
/// particles have clumped.
#[derive(Clone, Copy, Debug)]
pub struct Tried {
    pub shape: Shape,
    pub step_ms: f64,
    pub later_ms: f64,
}

/// Try the shapes that may be fastest.
pub fn try_shapes(
    client: &Client,
    patch: &mut Patch,
    hill: f64,
    progress: &Progress,
) -> Result<Vec<Tried>, Stopped> {
    let (n, size) = (patch.len(), patch.setup().size);
    // A heavier ring clumps as one of equal pieces with a larger Hill ratio does.
    let heavier = patch.sizes().map_or(1.0, |s| s.mass().cbrt());
    let clumps = clumps(wavelength(size, n, heavier * patch.setup().hill));
    let shapes = Shape::candidates(size, n, heavier * hill);
    let new = |shape| Tried {
        shape,
        step_ms: f64::MAX,
        later_ms: f64::MAX,
    };
    let mut all: Vec<Tried> = shapes.into_iter().map(new).collect();
    progress.start(2 * all.len() as u64);
    // Twice, one after the other, because a card needs a moment to get to its
    // full speed.
    for _ in 0..2 {
        for t in &mut all {
            progress.go_on()?;
            patch.use_mesh(client, Some(t.shape));
            // The first step compiles what is new.
            patch.step(client);
            let step_ms = time(client, 3, || patch.step(client));
            let near = time(client, 3, || {
                patch.rehearse_gravity(client, PARTS.len() - 1);
            });
            t.step_ms = t.step_ms.min(step_ms);
            t.later_ms = t.later_ms.min(step_ms + near * clumps);
            progress.add(1);
        }
    }
    Ok(all)
}

/// How much longer near pairs take once particles have clumped, as a share of
/// what they take in an even patch: half at a critical wavelength of 40 radii
/// and nearly twice at 220, both measured.
fn clumps(wavelength: f64) -> f64 {
    0.5 * (wavelength / 40.0).powf(0.7)
}
