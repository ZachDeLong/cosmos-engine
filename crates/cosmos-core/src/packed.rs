//! Numbers in few bits: an arithmetic coder that learns how often each bit is
//! set, and plain bits beside it for the digits nobody can guess.
//!
//! The coder is the well-known binary one of Matt Mahoney's lpaq, with two
//! speeds of learning. Reading is safe for any bytes: past the end it reads
//! zeros and says so ([`Unpack::ended_well`]), and it never loops or allocates
//! by what it reads.

/// How often a bit was set lately, as two shares of 65,536: one that learns
/// fast and one that learns well.
#[derive(Clone, Copy, Debug)]
pub struct Chance(u16, u16);

impl Default for Chance {
    fn default() -> Self {
        Self(1 << 15, 1 << 15)
    }
}

impl Chance {
    fn share(self) -> u64 {
        let both = (self.0 as u64 + self.1 as u64) / 2;
        both.clamp(64, 65_536 - 64)
    }

    fn learn(&mut self, bit: bool) {
        let to = |x: u16, by: u32| {
            if bit {
                x + ((65_535 - x) >> by)
            } else {
                x - (x >> by)
            }
        };
        (self.0, self.1) = (to(self.0, 4), to(self.1, 7));
    }
}

/// Chances for numbers of `BITS` bits, in as many contexts as wanted.
pub struct Tree {
    bits: u32,
    all: Vec<Chance>,
}

impl Tree {
    pub fn new(bits: u32, contexts: usize) -> Self {
        Self {
            bits,
            all: vec![Chance::default(); contexts << bits],
        }
    }
}

/// Where between two words the bit divides: below is 1.
fn divide(low: u32, high: u32, c: Chance) -> u32 {
    low + (((high - low) as u64 * c.share()) >> 16) as u32
}

pub struct Pack {
    low: u32,
    high: u32,
    guessed: Vec<u8>,
    plain: Vec<u8>,
    /// Bits of the last plain byte that are used.
    used: u32,
}

impl Default for Pack {
    fn default() -> Self {
        Self {
            low: 0,
            high: u32::MAX,
            guessed: vec![],
            plain: vec![],
            used: 8,
        }
    }
}

impl Pack {
    fn bit(&mut self, c: &mut Chance, bit: bool) {
        let at = divide(self.low, self.high, *c);
        if bit {
            self.high = at;
        } else {
            self.low = at + 1;
        }
        c.learn(bit);
        while (self.low ^ self.high) >> 24 == 0 {
            self.guessed.push((self.high >> 24) as u8);
            self.low <<= 8;
            self.high = self.high << 8 | 255;
        }
    }

    /// A number of as many bits as `t` has, in one of its contexts.
    pub fn number(&mut self, t: &mut Tree, context: usize, x: u32) {
        debug_assert!(x >> t.bits == 0);
        let mut at = 1;
        for k in (0..t.bits).rev() {
            let bit = x >> k & 1;
            self.bit(&mut t.all[(context << t.bits) + at], bit == 1);
            at = at << 1 | bit as usize;
        }
    }

    /// The low `n` bits of `x` as they are.
    pub fn plain(&mut self, x: u32, n: u32) {
        for k in 0..n {
            if self.used == 8 {
                self.plain.push(0);
                self.used = 0;
            }
            let last = self.plain.last_mut().expect("just made");
            *last |= ((x >> k & 1) as u8) << self.used;
            self.used += 1;
        }
    }

    /// Both streams: the guessed and the plain.
    pub fn finish(mut self) -> [Vec<u8>; 2] {
        self.guessed.extend_from_slice(&self.high.to_be_bytes());
        [self.guessed, self.plain]
    }
}

pub struct Unpack<'a> {
    low: u32,
    high: u32,
    word: u32,
    guessed: &'a [u8],
    at: usize,
    plain: &'a [u8],
    /// The next plain bit.
    next: usize,
}

impl<'a> Unpack<'a> {
    pub fn new([guessed, plain]: [&'a [u8]; 2]) -> Self {
        let mut new = Self {
            low: 0,
            high: u32::MAX,
            word: 0,
            guessed,
            at: 0,
            plain,
            next: 0,
        };
        (0..4).for_each(|_| new.more());
        new
    }

    fn more(&mut self) {
        let byte = self.guessed.get(self.at).copied().unwrap_or(0);
        self.word = self.word << 8 | byte as u32;
        self.at += 1;
    }

    fn bit(&mut self, c: &mut Chance) -> bool {
        let at = divide(self.low, self.high, *c);
        let bit = self.word <= at;
        if bit {
            self.high = at;
        } else {
            self.low = at + 1;
        }
        c.learn(bit);
        while (self.low ^ self.high) >> 24 == 0 {
            self.low <<= 8;
            self.high = self.high << 8 | 255;
            self.more();
        }
        bit
    }

    pub fn number(&mut self, t: &mut Tree, context: usize) -> u32 {
        let mut at = 1;
        for _ in 0..t.bits {
            let bit = self.bit(&mut t.all[(context << t.bits) + at]);
            at = at << 1 | bit as usize;
        }
        (at - (1 << t.bits)) as u32
    }

    pub fn plain(&mut self, n: u32) -> u32 {
        let mut x = 0;
        for k in 0..n {
            let byte = self.plain.get(self.next / 8).copied().unwrap_or(0);
            x |= (byte as u32 >> (self.next % 8) & 1) << k;
            self.next += 1;
        }
        x
    }

    /// Both streams were read to their ends and no further.
    pub fn ended_well(&self) -> bool {
        self.at == self.guessed.len() && self.next.div_ceil(8) == self.plain.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn numbers_come_back_and_take_few_bits() {
        let mut g = Rng::new(4);
        // Half as likely with each step up: two bits each on average.
        let low = |g: &mut Rng| (0..15).take_while(|_| g.uniform() < 0.5).count() as u32;
        let all: Vec<(u32, u32)> = (0..100_000)
            .map(|_| (low(&mut g), (g.uniform() * 8192.0) as u32))
            .collect();
        let (mut p, mut t) = (Pack::default(), Tree::new(4, 2));
        for (k, &(a, b)) in all.iter().enumerate() {
            p.number(&mut t, k % 2, a);
            p.plain(b, 13);
        }
        let [a, b] = p.finish();
        assert_eq!(b.len(), (13 * all.len()).div_ceil(8));
        let each = 8.0 * a.len() as f64 / all.len() as f64;
        assert!((1.95..2.1).contains(&each), "{each} bits");
        let (mut u, mut t) = (Unpack::new([&a, &b]), Tree::new(4, 2));
        for (k, &x) in all.iter().enumerate() {
            assert_eq!((u.number(&mut t, k % 2), u.plain(13)), x);
        }
        assert!(u.ended_well());
        // One more, and it has not.
        u.plain(8);
        assert!(!u.ended_well());
    }

    #[test]
    fn any_bytes_can_be_read() {
        let mut g = Rng::new(5);
        for n in [0usize, 1, 3, 4, 50] {
            let bytes: Vec<u8> = (0..n).map(|_| (g.uniform() * 256.0) as u8).collect();
            let (mut u, mut t) = (Unpack::new([&bytes, &bytes]), Tree::new(9, 1));
            for _ in 0..1000 {
                assert!(u.number(&mut t, 0) < 512 && u.plain(18) < 1 << 18);
            }
            assert!(!u.ended_well());
        }
    }
}
