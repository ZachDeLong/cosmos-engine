//! A trial of gas for Cosmos Engine (research/notes/gas.md): smoothed particles on
//! the graphics card, and a star that a black hole tears apart. Nothing of the game
//! uses it.

// The game's sun, below, brings unit tests that need the viewer. The tests of this crate
// are in tests/ and link the real library; as its own unit test it is empty.
#![cfg(not(test))]

pub mod card;
pub mod dive;
pub mod draw;
pub mod film;
pub mod gas;
pub mod lit;
pub mod mist;
pub mod near;
pub mod night;
pub mod pace;
pub mod planet;
pub mod plays;
pub mod show;
pub mod star;
pub mod throw;
pub mod trial;
pub mod window;

/// How long the card takes, for the star below.
#[path = "../../cosmos-viewer/src/gpu_time.rs"]
#[allow(dead_code)]
pub mod gpu_time;

/// A star seen up close, the game's own (docs/FLIGHT.md): only drawn, not simulated.
#[path = "../../cosmos-viewer/src/sun.rs"]
#[allow(dead_code)]
pub mod sun;

/// The laws of `shaders/cosmos-gas/src/law.rs` in f32, as the card has them.
#[path = "."]
pub mod single {
    pub type R = f32;
    pub type V = glam::Vec3;
    pub trait Float {}
    #[path = "../../../shaders/cosmos-gas/src/law.rs"]
    #[allow(clippy::excessive_precision, clippy::approx_constant)]
    pub mod law;
    #[path = "../../../shaders/cosmos-gas/src/rock.rs"]
    pub mod rock;
}

/// The same in f64.
#[path = "."]
pub mod double {
    pub type R = f64;
    pub type V = glam::DVec3;
    pub trait Float {}
    #[path = "../../../shaders/cosmos-gas/src/law.rs"]
    #[allow(clippy::duplicate_mod, clippy::approx_constant)]
    pub mod law;
    #[path = "../../../shaders/cosmos-gas/src/rock.rs"]
    #[allow(clippy::duplicate_mod)]
    pub mod rock;
}
