//! How the ring far away is drawn. The shaders and the host
//! (`crates/cosmos-viewer/src/patch_draw.rs`) both include this file, because
//! they have to agree.
//!
//! Far away a particle is smaller than a pixel, and there are far too many of
//! them. So from a certain distance on fewer are drawn, and each of them
//! larger, so that it keeps its size on screen. Which ones are left out depends
//! on their rank and distance alone, and the rank never changes: the rest are
//! the same ones in every frame, and they are where they are. So clumps, gaps,
//! colours and shadows go on as they were.

#[derive(Copy, Clone, Debug)]
pub struct Far {
    /// Up to this distance every particle is drawn, at its own size.
    pub from: f32,
    /// Between these distances the ring thins out towards the horizon.
    pub start: f32,
    pub end: f32,
    /// Height of the eye above the ring's plane, or a little more if it is very
    /// close to that.
    pub height: f32,
    /// Optical depth of the ring seen from above: the area of all particles
    /// over that of the patch.
    pub depth: f32,
}

/// Pieces up to this many times as large as those of radius 1 are drawn at their own
/// size as much further away. There are few larger ones, which start to thin out
/// then too: the further that goes, the more have to be sent to the card.
pub const LARGE: f32 = 1.6;

/// Optical depth along the line of sight that hides everything behind it, even
/// if it is gathered in clumps.
const OPAQUE: f32 = 15.0;

fn within(x: f32) -> f32 {
    x.max(0.0).min(1.0)
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = within((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

impl Far {
    /// The part to cover of what all particles would cover, before the ring
    /// thins out, and the part that may be covered where it does.
    fn cover(&self, away: f32) -> (f32, f32) {
        let x = (self.from / away).min(1.0);
        // At a low angle the line of sight crosses the ring many times over,
        // and less will do.
        let slope = (self.height / away).min(1.0);
        let enough = OPAQUE * slope / self.depth;
        // Evenly over the rows of the image, this falls from more than enough
        // to hide what is behind the ring to nothing.
        let row = |d: f32| 1.0 / d;
        let left = within((row(away) - row(self.end)) / (row(self.start) - row(self.end)));
        let hides = 1.5 * left * left / (1.0 - left).max(1.0e-6);
        (enough.max(x * x * x).min(1.0), hides * slope / self.depth)
    }

    /// The share of all particles that are drawn at the distance `away` from
    /// the eye. It falls with the distance.
    pub fn share(&self, away: f32) -> f32 {
        let x = (self.from / away).min(1.0);
        let (cover, most) = self.cover(away);
        x * x * cover.min(most)
    }

    /// How much of the ring has not thinned out at the distance `away`.
    pub fn left(&self, away: f32) -> f32 {
        let (cover, most) = self.cover(away);
        (most / cover).min(1.0)
    }

    /// The part of all particles that there is at the distance `away`, for a
    /// picture of all of them. It falls below 1 where the ring thins out.
    pub fn left_over(&self, away: f32) -> f32 {
        self.cover(away).1.min(1.0)
    }

    /// Particles ranked higher than this are not drawn where the share is
    /// `share`. More than the share, because the last of them are smaller.
    pub fn limit(share: f32) -> f32 {
        1.25 * share
    }

    /// The radius of the sphere drawn for a particle, or 0. `rank` is from 0 to
    /// 1, spread evenly over the particles of each image of the patch.
    pub fn radius(&self, away: f32, rank: f32) -> f32 {
        let limit = Self::limit(self.share(away));
        // The last fifth shrink until they are gone, so that none vanishes.
        let left = 1.0 - step(0.8, 1.0, rank / limit.max(1.0e-9));
        (away / self.from).max(1.0) * left
    }
}
