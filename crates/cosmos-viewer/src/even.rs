//! Pictures at even times while the card has all it can do.
//!
//! With ten million particles and time at its fastest a frame keeps the card busy for some
//! 12 ms. The window then waits for it in two places by turns, once for the frame before
//! and once in handing over the picture, and the pictures came after 5 ms and 20 ms by
//! turns: 80 a second, and it still jerked. So one that would come too soon after the last
//! one waits a little. That costs no time: the card is busy meanwhile anyway.

use std::time::{Duration, Instant};

/// Milliseconds between pictures. More of them than this makes need no help.
const FROM: f64 = 6.0;
/// A picture comes no sooner after another than this share of the usual time between two.
const SOONEST: f64 = 0.85;

#[derive(Default)]
pub struct Even {
    /// How long the last four took, in milliseconds.
    last: [f64; 4],
    at: Option<Instant>,
}

impl Even {
    /// How many milliseconds after the last picture the next one may come. By turns long
    /// and short, two of them together take what two usually do. A single late one is in
    /// one of the two pairs only, and nobody waits because of it.
    fn soonest(&self) -> f64 {
        let [a, b, c, d] = self.last;
        let usual = 0.5 * (a + b).min(c + d);
        match usual > FROM {
            true => SOONEST * usual,
            false => 0.0,
        }
    }

    /// Just before a picture is handed over.
    pub fn wait(&self) {
        let Some(at) = self.at else { return };
        let until = at + Duration::from_secs_f64(self.soonest() * 1e-3);
        crate::patch_mode::hold_until(until);
    }

    /// Just after that.
    pub fn shown(&mut self) {
        let now = Instant::now();
        let took = self
            .at
            .replace(now)
            .map_or(0.0, |at| (now - at).as_secs_f64() * 1e3);
        self.add(took);
    }

    fn add(&mut self, ms: f64) {
        self.last.rotate_left(1);
        self.last[3] = ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pictures that would come after `all` milliseconds, one after another; `busy`: the
    /// card is behind, so what one waits the next is quicker.
    fn play(all: &[f64], busy: bool) -> Vec<f64> {
        let (mut even, mut waited) = (Even::default(), 0.0);
        all.iter()
            .map(|ms| {
                let ms = if busy { ms - waited } else { *ms };
                let took = ms.max(even.soonest());
                waited = took - ms;
                even.add(took);
                took
            })
            .collect()
    }

    #[test]
    fn by_turns_becomes_even() {
        let all: Vec<f64> = (0..40).map(|k| [5.0, 20.0][k % 2]).collect();
        let shown = play(&all, true);
        for ms in &shown[8..] {
            assert!((10.0..15.0).contains(ms), "{shown:?}");
        }
        assert!((shown.iter().sum::<f64>() - all.iter().sum::<f64>()).abs() < 10.0);
    }

    /// Nothing is held back by one late picture, nor for long when the card has less to do.
    #[test]
    fn one_late_picture_makes_no_other_late() {
        let mut all = vec![7.0; 20];
        all[8] = 90.0;
        for (k, (ms, own)) in play(&all, false).iter().zip(&all).enumerate() {
            assert_eq!(ms, own, "{k}");
        }
        let less: Vec<f64> = [vec![14.0; 8], vec![3.0; 12]].concat();
        let shown = play(&less, false);
        assert!(shown[17..].iter().all(|ms| *ms == 3.0), "{shown:?}");
    }
}
