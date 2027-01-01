//! Two worlds collide, live: `cosmos-crash` starts by itself.
//!
//! `--pieces N`, `--size WxH`, `--full` (the whole screen), `--case 1` to `6` (an example),
//! `--angle`, `--speed` (times the speed of a fall together), `--old-rock` (Tillotson's
//! formula in place of the tables). For checks: `--theta 0.7` (how coarse the pull of far
//! pieces is), `--bench OUT.csv` (2560 x 1440 without a window), `--go` (let go at once) and
//! `--shot OUT.png --after SECONDS` (a picture of the window, then the end; `--still` in place
//! of `--shot`: without a window).

fn main() {
    cosmos_crash::window::run();
}
