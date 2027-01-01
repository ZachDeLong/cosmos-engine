//! Gas that pushes on itself: a star torn apart by a black hole, then a planet too close to
//! its star. `cosmos-gas` starts by itself; P goes on to the next one.
//!
//! `--pieces N` (of the star), `--size WxH`, `--full` (the whole screen), `--case=planet` or
//! `--case=heavy` to begin with a planet. For checks: `--budget=MS` (of the card for each picture
//! of the star), `--bench OUT.csv` (2560 x 1440 without
//! a window, from the throw to the ring) and `--shot OUT.png --after SECONDS` (a picture of
//! the window, then the end).

fn main() {
    cosmos_gas::window::run::<cosmos_gas::plays::Both>();
}
