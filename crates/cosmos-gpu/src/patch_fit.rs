//! Which gravity a ring patch gets on this card, found out by timing it
//! (docs/RING-PATCH-MESH.md).
//!
//! Up to [`MOST_PAIRS`] particles the pull is added up between all pairs, if
//! the card can do that in the time of a frame. More particles and slower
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
/// How long a step between all pairs may take, in ms: a frame at 60 a second.
const LONGEST: f64 = 1e3 / 60.0;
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

/// Milliseconds that the pull between all pairs of `n` particles takes on this
/// card, as far as it has shown yet. Another program that keeps the card busy
/// can only make it look slower, so what it once did counts from then on.
static PER_PAIR: Mutex<f64> = Mutex::new(f64::MAX);

/// Whether the pull between all pairs of `patch` takes no longer than a frame.
///
/// It tries pieces of it, because a long pass would hold up everything else on
/// the card, and very long ones make Windows reset the driver. A short one also
/// has better chances to run without a break if the card is busy otherwise.
fn pairs_are_quick(client: &Client, patch: &Patch) -> bool {
    let pairs = (patch.len() as f64).powi(2);
    let mut best = PER_PAIR.lock().unwrap_or_else(PoisonError::into_inner);
    let quick = |best: f64| best * pairs < LONGEST;
    if !quick(*best) {
        // As good as nothing: what it takes to start any work and wait for it.
        let least = patch.len() as u32;
        patch.try_pairs(client, least);
        let start = time(client, 4, || patch.try_pairs(client, least));
        // The first and smallest only tells hopeless cards apart.
        for (of, tries, hopeless) in [(64, 4, 4.0), (8, 8, 2.0), (8, 40, 0.0)] {
            let piece = time(client, tries, || patch.try_pairs(client, of));
            *best = best.min((piece - start).max(0.0) * f64::from(of) / pairs);
            if quick(*best) && of == 8 || *best * pairs > hopeless * LONGEST {
                break;
            }
        }
    }
    quick(*best)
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
    if patch.len() <= MOST_PAIRS && pairs_are_quick(client, patch) {
        patch.step(client);
        let step_ms = time(client, 2, || patch.step(client));
        return Ok(Fit {
            mesh: None,
            step_ms,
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
    let clumps = clumps(wavelength(size, n, patch.setup().hill));
    let shapes = Shape::candidates(size, n, hill);
    let new = |shape| Tried {
        shape,
        step_ms: f64::MAX,
        later_ms: f64::MAX,
    };
    let mut all: Vec<Tried> = shapes.into_iter().map(new).collect();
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
