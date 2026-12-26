//! One owner for the graphics card's memory while the belt and the ring at Saturn share
//! it (docs/FLIGHT.md section 3, ADR-063).
//!
//! Who gives way, in this order: the moments that the belt keeps to go back to; then
//! the belt itself, which sleeps in ordinary memory while one is at Saturn; and if that
//! is not enough, the ring has fewer particles. The door asks here and does what it is
//! told (`door.rs`), so nothing else has to know how much the other one takes.

use crate::hud::{COUNTS, count_text};
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt_run::TAKEN_EACH;
use cosmos_gpu::ring_session::compact_need;

/// What is on the card besides the ring that wants in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Books {
    /// Bytes that are free. `None`: the driver does not say.
    pub free: Option<u64>,
    /// The belt's asteroids, and how many moments of all of them it keeps.
    pub asteroids: u64,
    pub moments: usize,
    pub asleep: bool,
}

/// What has to give way.
#[derive(Clone, Debug, PartialEq)]
pub enum Way {
    Fits,
    /// The belt keeps so many moments from now on.
    Moments(usize),
    /// It keeps none, and sleeps in ordinary memory.
    Sleeps,
    /// All that is not enough. So many particles are the most on offer that would fit.
    Never(Option<usize>),
}

/// How a ring that still needs so many bytes gets its room.
pub fn for_bytes(need: u64, b: Books) -> Way {
    let Some(free) = b.free else {
        return Way::Fits;
    };
    if free >= need {
        return Way::Fits;
    }
    let belt = if b.asleep {
        0
    } else {
        b.asteroids * TAKEN_EACH
    };
    let short = need - free;
    if belt > 0 && belt * b.moments as u64 >= short {
        return Way::Moments(b.moments - short.div_ceil(belt) as usize);
    }
    let most = free + belt * (1 + b.moments as u64);
    if belt > 0 && most >= need {
        return Way::Sleeps;
    }
    let fits = |n: &usize| compact_need(*n as u64) <= most;
    Way::Never(COUNTS.into_iter().rev().find(fits))
}

/// What to say if a ring of `n` particles has no room.
pub fn too_little(n: usize, fewer: Option<usize>) -> String {
    let many = count_text(n);
    match fewer {
        Some(_) => format!("This graphics card has too little free memory for {many} particles."),
        None => format!(
            "This graphics card has too little free memory for the ring, even with {} particles. \
             Closing other programs may help.",
            count_text(COUNTS[0])
        ),
    }
}

/// Free bytes on the card, once what was given back has gone.
pub fn free(ctx: &GpuContext) -> Option<u64> {
    let _ = ctx.client.memory_cleanup();
    ctx.free_memory(u64::MAX)
}

/// Bytes of the card that this program holds.
#[cfg(test)]
pub fn reserved(ctx: &GpuContext) -> u64 {
    let all = ctx.client.memory_report(cubecl::MemoryScope::Device);
    all.usage().bytes_reserved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn for_ring(n: u64, b: Books) -> Way {
        for_bytes(compact_need(n), b)
    }

    /// The table of docs/FLIGHT.md: a card of 8 GB with 5.4 free before the belt is
    /// made, and one of 16 GB with 12.9. The belt has as many moments as it takes.
    #[test]
    fn the_table_of_the_design_holds() {
        let books = |free: f64, belt: u64| {
            let asteroids = belt * 1_000_000;
            let free = (free * 1e9) as u64 - asteroids * TAKEN_EACH;
            let moments = cosmos_gpu::belt_run::keeps_for(asteroids, Some(free));
            Books {
                free: Some(free - moments as u64 * asteroids * TAKEN_EACH),
                asteroids,
                moments,
                asleep: false,
            }
        };
        let ask = |ring: u64, b: Books| for_ring(ring * 1_000_000, b);
        // 8 GB. Two small ones fit, the belt has to sleep for two large ones, and a
        // hundred million do not fit at all.
        assert!(matches!(
            ask(10, books(5.4, 10)),
            Way::Fits | Way::Moments(_)
        ));
        assert_eq!(ask(50, books(5.4, 50)), Way::Sleeps);
        assert_eq!(ask(100, books(5.4, 50)), Way::Never(Some(50_000_000)));
        // 16 GB: with 4 moments to go back to, and with 2 or so.
        let large = books(12.9, 50);
        assert_eq!((ask(50, large), large.moments), (Way::Fits, 4));
        assert!(matches!(ask(100, large), Way::Moments(2..=3)));
        // Asleep, the belt has nothing more to give.
        let asleep = Books {
            asleep: true,
            ..books(5.4, 50)
        };
        assert!(matches!(ask(100, asleep), Way::Never(_)));
        // Where the driver says nothing, it is tried.
        let silent = Books {
            free: None,
            ..large
        };
        assert_eq!(ask(100, silent), Way::Fits);
        // Hardly any memory at all.
        let none = Books {
            free: Some(100 << 20),
            asteroids: 1000,
            moments: 24,
            asleep: false,
        };
        assert_eq!(ask(1, none), Way::Never(None));
        assert!(too_little(1_000_000, None).contains("even with 1 million"));
    }

    /// Whatever it says is enough.
    #[test]
    fn what_gives_way_makes_room() {
        for free in (0..60).map(|k| k * 100_000_000) {
            for (asteroids, moments) in [(1_462_378, 24), (10_000_000, 7), (50_000_000, 2)] {
                for n in COUNTS {
                    let b = Books {
                        free: Some(free),
                        asteroids,
                        moments,
                        asleep: false,
                    };
                    let one = asteroids * TAKEN_EACH;
                    let then = match for_ring(n as u64, b) {
                        Way::Fits => free,
                        Way::Moments(k) => {
                            assert!(k < moments);
                            // One moment more would have been too many.
                            assert!(free + (moments - k - 1) as u64 * one < compact_need(n as u64));
                            free + (moments - k) as u64 * one
                        }
                        Way::Sleeps => free + (moments + 1) as u64 * one,
                        Way::Never(fewer) => {
                            assert!(fewer.is_none_or(|f| f < n));
                            continue;
                        }
                    };
                    assert!(then >= compact_need(n as u64));
                }
            }
        }
    }
}
