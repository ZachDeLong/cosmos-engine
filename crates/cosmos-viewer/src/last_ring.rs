//! What the ring was drawn from in the last picture. While a kernel is made the window asks
//! nothing of the card's thread ([`crate::kernels::stands`]) and draws from that again.

use cosmos_gpu::render::SharedAllocation;
use std::rc::Rc;

type Shared = Vec<Rc<SharedAllocation>>;

pub struct LastRing {
    /// The run it is of ([`crate::sim::Clock::id`]).
    pub run: u64,
    /// Where the particles are and how they move, or a picture of them made of light.
    pub shared: Shared,
    pub tau: f64,
}

impl LastRing {
    /// The same for `run`, if it is of that one and as large as this picture needs: so many
    /// bytes for each of the two of particles, or for one of light. Another run may have come
    /// since, and the window may have another size.
    pub fn still(self, run: u64, particles: u64, light: u64) -> Option<(Shared, f64)> {
        let need = match self.shared.len() {
            2 => particles,
            _ => light,
        };
        let fits = self.run == run && self.shared.iter().all(|a| a.size() >= need);
        fits.then_some((self.shared, self.tau))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Clock;

    /// The window ended with "bytes <= self.size()" when a ring of five million came while
    /// a kernel was made: it drew it from the two buffers of the small one before.
    #[test]
    fn a_ring_is_drawn_from_its_own_buffers_only() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        let [small, large] = [1 << 12, 1 << 20].map(|n| {
            let clock = Clock::new(gpu, n, 7, None, None, 0);
            clock.expect("a ring")
        });
        let last = |of: &Clock| {
            let (pos, vel) = (&of.sim().out_pos, &of.sim().out_vel);
            LastRing {
                run: of.id,
                shared: [pos, vel]
                    .map(|h| Rc::new(SharedAllocation::of_handle(gpu, h)))
                    .into(),
                tau: 0.25,
            }
        };
        let bytes = |of: &Clock| of.n as u64 * 16;
        let (own, tau) = last(&small).still(small.id, bytes(&small), 0).unwrap();
        assert_eq!((own.len(), tau), (2, 0.25));
        own[0].binding(bytes(&small));
        // Too small, and also one that would do is another ring's.
        assert!(last(&small).still(small.id, bytes(&large), 0).is_none());
        assert!(last(&large).still(small.id, bytes(&small), 0).is_none());
        // Light for a larger window than it was.
        let mut light = last(&small);
        light.shared.truncate(1);
        let size = light.shared[0].size();
        assert!(light.still(small.id, 0, size + 1).is_none());
    }
}
