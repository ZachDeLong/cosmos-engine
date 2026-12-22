//! Stable content hash of a state: FNV-1a 64 over little-endian bit patterns.
//!
//! Used to pin seeded initial conditions. Any change to the hashed fields or
//! their order is a breaking change to every recorded baseline.

use crate::state::State;
use crate::vec3::Vec3;

const FNV_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
pub(crate) const FNV_PRIME: u64 = 0x0000_0100_0000_01B3;

pub struct StableHasher(u64);

impl Default for StableHasher {
    fn default() -> Self {
        Self(FNV_OFFSET)
    }
}

impl StableHasher {
    pub fn bytes(&mut self, b: &[u8]) {
        for &x in b {
            self.0 ^= x as u64;
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.u64(v.to_bits());
    }

    pub fn vec3(&mut self, v: Vec3) {
        self.f64(v.x);
        self.f64(v.y);
        self.f64(v.z);
    }

    pub fn finish(&self) -> u64 {
        self.0
    }
}

/// The part of [`state_hash`] before the tracers, of which there are `tracers`.
pub(crate) fn head(s: &State, tracers: usize) -> StableHasher {
    let mut h = StableHasher::default();
    h.bytes(b"cosmos-state-v1");
    h.u64(s.step);
    h.u64(s.massive.len() as u64);
    for i in 0..s.massive.len() {
        h.u32(s.massive.id[i].0);
        h.f64(s.massive.mass[i]);
        h.vec3(s.massive.pos[i]);
        h.vec3(s.massive.vel[i]);
    }
    h.u64(tracers as u64);
    h
}

/// Hash of step, every massive body (id, mass, pos, vel) and every tracer
/// (id, pos, vel), in storage order.
pub fn state_hash(s: &State) -> u64 {
    let mut h = head(s, s.tracers.len());
    for i in 0..s.tracers.len() {
        h.u32(s.tracers.id[i].0);
        h.vec3(s.tracers.pos[i]);
        h.vec3(s.tracers.vel[i]);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_reference_vector() {
        // FNV-1a 64 of "a" is 0xaf63dc4c8601ec8c.
        let mut h = StableHasher::default();
        h.bytes(b"a");
        assert_eq!(h.finish(), 0xAF63_DC4C_8601_EC8C);
    }

    #[test]
    fn sign_of_zero_matters() {
        let mut a = StableHasher::default();
        a.f64(0.0);
        let mut b = StableHasher::default();
        b.f64(-0.0);
        assert_ne!(a.finish(), b.finish());
    }
}
