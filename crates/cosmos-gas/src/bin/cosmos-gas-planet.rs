//! A giant planet that comes too close to its star, as gas: `cosmos-gas-planet` starts by
//! itself.
//!
//! `--pieces N` (of the planet), `--size WxH`, `--full` (the whole screen). For checks:
//! `--bench OUT.csv` (2560 x 1440 without a window) and `--shot OUT.png --after SECONDS`
//! (a picture of the window, then the end).

fn main() {
    cosmos_gas::window::run::<cosmos_gas::plays::Planet>();
}
