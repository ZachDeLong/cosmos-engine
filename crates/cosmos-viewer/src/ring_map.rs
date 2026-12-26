//! Saturn's ring as a map (docs/FLIGHT.md section 3, ADR-059): how much ice there
//! is by distance and by angle, and how the ice looks by distance. Only numbers
//! here: `ring_draw.rs` has the card, `shaders/cosmos-planet/src/ring.rs` the
//! light, and `examples/saturn_ring.rs` made the file of today's ring from what
//! Voyager, Cassini and Hubble measured (docs/SATURN-RING.md).
//!
//! **The map is never a picture.** [`Ice`] is a grid of how thick the ice is, any
//! number of distances by any number of angles. Today's ring has one angle, as it
//! is the same all round; particles can fill 2,048 by 2,048 ([`Ice::counted`]).
//! Light, shadow and what shines through are worked out from it in each pixel, by
//! the same formula for both.
//!
//! **Thickness** is the normal optical depth: seen from straight above, a share
//! `exp(-tau)` of the light behind comes through.

use cosmos_core::hash::StableHasher;

/// From where to where a map reaches, in kilometres from Saturn's middle. It is
/// empty towards both ends, so that nothing is cut when it is looked at from afar.
pub const FROM: f64 = 60_000.0;
pub const TO: f64 = 158_304.0;
/// Where a map of particles ends: moons throw some of them that far, and at most some two
/// in a thousand farther. From [`FADES`] on there are fewer and fewer of them in it, so
/// that it has no edge of its own.
pub const THROWN_TO: f64 = 300_000.0;
const FADES: f64 = 240_000.0;
/// From where on particles in such a map are spread outwards, from where on all the way,
/// and how far to either side that is. In kilometres.
const SPREADS: (f64, f64, f64) = (142_000.0, 190_000.0, 2_000.0);
/// Where the ring's own ice ends, and what a particle beyond hides against one in the ring:
/// the shader draws it so thin (`EDGE`, and `SPRAY` times `SHINE`), and a map of particles has
/// to look as they do.
const ENDS: f64 = 137_170.0;
const SPRAY: f32 = 0.12;
/// There they are spread along the ring once more, by so many places out of 2,048 to either
/// side. More than outwards, as gaps go round.
const ROUNDS: usize = 8;

/// The mean of `of` over `long` kilometres around `km`, looked at every kilometre or so:
/// the F ring's bright middle is narrower than a place of a map, and one look would hit it
/// or miss it.
pub fn mean_over(km: f64, long: f64, of: &impl Fn(f64) -> f64) -> f64 {
    let n = long.ceil().max(1.0);
    let at = |k: f64| km + ((k + 0.5) / n - 0.5) * long;
    (0..n as usize).map(|k| of(at(k as f64))).sum::<f64>() / n
}
/// What was measured: from inside the C ring to beyond the F ring.
pub const MEASURED: (f64, f64) = (74_000.0, 140_800.0);

/// The angles from which Voyager looked, which the numbers of [`Today`] belong
/// to: sines of the heights of Sun and eye over the ring, and the angle between
/// them in degrees (the labels in VG_2810).
#[allow(dead_code)]
pub const LIT: (f64, f64, f64) = (0.140_037, 0.395_546, 47.0);
#[allow(dead_code)]
pub const DARK: (f64, f64, f64) = (0.067_495, 0.206_204, 46.6);

/// The measured ring, by distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Today {
    /// Thickness for each kilometre from [`MEASURED`]`.0`.
    pub ice: Vec<f32>,
    /// How much light the ice throws back at Voyager's angle: a wall that throws
    /// all of it back evenly has 1 in the formula of [`lit`]. Every [`FINE`] km.
    pub bright: Vec<f32>,
    /// What comes through a dense ring beyond [`dark`], from piece to piece and
    /// through gaps smaller than were measured. The same steps.
    pub more: Vec<f32>,
    /// Colour, as shares of `bright`, every [`COARSE`] km.
    pub colour: Vec<[f32; 3]>,
}

pub const FINE: usize = 4;
pub const COARSE: usize = 100;
const MAGIC: &[u8; 8] = b"COSRING1";
/// Kilometres that were measured.
const LONG: usize = (MEASURED.1 - MEASURED.0) as usize;
/// The largest number of each kind that a file can hold.
const MOST: [f32; 4] = [10.0, 4.0, 4.0, 2.0];

/// How a number is kept: as a root, so that small ones keep their digits.
fn keep(x: f32, most: f32) -> u16 {
    ((x / most).clamp(0.0, 1.0).sqrt() * 65_535.0).round() as u16
}

fn kept(q: u16, most: f32) -> f32 {
    let x = q as f32 / 65_535.0;
    x * x * most
}

fn sum(bytes: &[u8]) -> u64 {
    let mut h = StableHasher::default();
    h.bytes(bytes);
    h.finish()
}

#[allow(dead_code)]
impl Today {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let [a, b, c, d] = MOST;
        let all = (self.ice.iter().map(|x| keep(*x, a)))
            .chain(self.bright.iter().map(|x| keep(*x, b)))
            .chain(self.more.iter().map(|x| keep(*x, c)))
            .chain(self.colour.as_flattened().iter().map(|x| keep(*x, d)));
        out.extend(all.flat_map(u16::to_le_bytes));
        out.extend(sum(&out).to_le_bytes());
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (fine, coarse) = (LONG / FINE + 1, LONG / COARSE + 1);
        let whole = 8 + 2 * (LONG + 1 + 2 * fine + 3 * coarse) + 8;
        if bytes.len() != whole || &bytes[..8] != MAGIC {
            return Err("this is no ring".into());
        }
        let (body, end) = bytes.split_at(whole - 8);
        if sum(body).to_le_bytes() != end {
            return Err("the ring is damaged".into());
        }
        let mut words = body[8..].as_chunks::<2>().0.iter();
        let mut take = |n: usize, most: f32| -> Vec<f32> {
            let some = words.by_ref().take(n);
            some.map(|b| kept(u16::from_le_bytes(*b), most)).collect()
        };
        let [a, b, c, d] = MOST;
        Ok(Self {
            ice: take(LONG + 1, a),
            bright: take(fine, b),
            more: take(fine, c),
            colour: take(3 * coarse, d).as_chunks::<3>().0.to_vec(),
        })
    }

    /// `of` at `km` from the middle, which has a number every `step` km.
    fn at(of: &[f32], step: usize, km: f64) -> f64 {
        let x = (km - MEASURED.0) / step as f64;
        if x < 0.0 || x > (of.len() - 1) as f64 {
            return 0.0;
        }
        let k = (x as usize).min(of.len() - 2);
        let t = x - k as f64;
        of[k] as f64 * (1.0 - t) + of[k + 1] as f64 * t
    }

    pub fn ice_at(&self, km: f64) -> f64 {
        Self::at(&self.ice, 1, km)
    }

    pub fn bright_at(&self, km: f64) -> f64 {
        Self::at(&self.bright, FINE, km)
    }

    pub fn more_at(&self, km: f64) -> f64 {
        Self::at(&self.more, FINE, km)
    }

    /// Beyond what was measured, the colour at its end.
    pub fn colour_at(&self, km: f64) -> [f64; 3] {
        let last = (self.colour.len() - 1) as f64;
        let x = ((km - MEASURED.0) / COARSE as f64).clamp(0.0, last);
        let k = (x as usize).min(self.colour.len() - 2);
        let (a, b, t) = (self.colour[k], self.colour[k + 1], x - k as f64);
        std::array::from_fn(|i| a[i] as f64 * (1.0 - t) + b[i] as f64 * t)
    }
}

// ------------------------------------------------------------------- the light
//
// The shader does this for each pixel. Here it is in f64, for the tool that makes
// the ring and for the tests of the shader.

/// The share of light from behind that comes through ice of the thickness `tau`,
/// seen under an angle to the ring with the sine `mu`.
#[allow(dead_code)]
pub fn through(tau: f64, mu: f64) -> f64 {
    (-tau / mu.max(1e-9)).exp()
}

/// Light of the side that faces the Sun, as a share of a white wall that faces
/// it: thrown back once by many small pieces that shade each other
/// (Chandrasekhar 1960). `sun` and `eye`: sines of their heights over the ring.
#[allow(dead_code)]
pub fn lit(tau: f64, sun: f64, eye: f64) -> f64 {
    sun / (4.0 * (sun + eye)) * (1.0 - (-tau * (1.0 / sun + 1.0 / eye)).exp())
}

/// The same for the other side: what gets through between the pieces.
#[allow(dead_code)]
pub fn dark(tau: f64, sun: f64, eye: f64) -> f64 {
    let (a, b) = (1.0 / sun, 1.0 / eye);
    // The same for both heights as for nearly the same: a limit.
    let x = tau * (a - b);
    let grows = match x.abs() < 1e-6 {
        true => 1.0 - 0.5 * x,
        false => -(-x).exp_m1() / x,
    };
    0.25 * tau * b * (-tau * b).exp() * grows
}

/// How much brighter the ice is for an angle between Sun and eye (degrees) than
/// at Voyager's 47: `(180 - angle)^3.09`, which is how a piece like Callisto goes
/// dark (Dones, Cuzzi and Showalter 1993, from memory), and close to 0 the hiding
/// of shadows behind what throws them. How strong that is comes from Hubble's
/// pictures at 2.17 degrees: they show the A and B rings 3.2 times as bright.
#[allow(dead_code)]
pub fn phase(angle: f64) -> f64 {
    let a = angle.clamp(0.0, 180.0);
    ((180.0 - a) / (180.0 - LIT.2)).powf(3.09) * (1.0 + 0.55 * (-a / 4.0).exp())
}

/// What becomes of light from the side in the Sun: exposed like film, as Earth is.
/// The A and B rings get up to twice as bright in today's low Sun, and the C ring
/// is left as it is.
#[allow(dead_code)]
pub fn film(y: f64) -> f64 {
    y * FILM.0 * y / (y + FILM.1)
}

// --------------------------------------------------------------------- the map

/// How thick the ice is: `wide` distances from [`FROM`] to `to` by `round`
/// angles from the ring's own zero onwards the way it turns.
#[derive(Clone, Debug)]
pub struct Ice {
    pub wide: u32,
    pub round: u32,
    /// In kilometres: [`TO`], or for a map of particles [`THROWN_TO`].
    pub to: f64,
    /// The distances of one angle after those of the one before.
    pub tau: Vec<f32>,
}

/// Distances in the map of today's ring: 12 km each.
pub const WIDE: u32 = 8_192;
/// Sine of the height for which sizes are made smaller, see [`Ice::smaller`].
const USUAL: f32 = 0.3;

impl Ice {
    /// The middle of place `k` out of `wide` in a map to [`TO`], in kilometres.
    pub fn middle(k: usize, wide: u32) -> f64 {
        FROM + (k as f64 + 0.5) * (TO - FROM) / wide as f64
    }

    /// Kilometres that a place is long, outwards.
    pub fn step(&self) -> f64 {
        (self.to - FROM) / self.wide as f64
    }

    /// The middle of place `k` of this map, in kilometres.
    fn middle_of(&self, k: usize) -> f64 {
        FROM + (k as f64 + 0.5) * self.step()
    }

    /// How thick the ice is `km` from Saturn's middle at the angle `turn` (radians):
    /// between the middles of its places as the card has it. Nothing beyond the map.
    pub fn at(&self, km: f64, turn: f64) -> f64 {
        let (w, r) = (self.wide as usize, self.round as usize);
        let x = (km - FROM) / (self.to - FROM) * w as f64 - 0.5;
        if !(-0.5..=w as f64 - 0.5).contains(&x) || !turn.is_finite() {
            return 0.0;
        }
        let x = x.clamp(0.0, w as f64 - 1.0);
        let y = (turn / std::f64::consts::TAU * r as f64 - 0.5).rem_euclid(r as f64);
        let (x0, y0) = (x as usize, y as usize % r);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1) % r);
        let (s, t) = (x - x0 as f64, y - y.floor());
        let row = |y: usize| {
            let of = |x: usize| self.tau[y * w + x] as f64;
            of(x0) * (1.0 - s) + of(x1) * s
        };
        row(y0) * (1.0 - t) + row(y1) * t
    }

    /// Today's ring: the mean of what comes through in each place.
    pub fn today(ring: &Today) -> Self {
        let step = (TO - FROM) / WIDE as f64;
        let one = |k: usize| {
            let from = FROM + k as f64 * step;
            let n = step.ceil() as usize;
            let km = |i: usize| from + (i as f64 + 0.5) * step / n as f64;
            let open = (0..n).map(|i| (-ring.ice_at(km(i)) as f32 / USUAL).exp());
            -USUAL * (open.sum::<f32>() / n as f32).max(1e-30).ln()
        };
        Self {
            wide: WIDE,
            round: 1,
            to: TO,
            tau: (0..WIDE as usize).map(one).collect(),
        }
    }

    /// From particles: how many lie in each place, and how much of the ring's
    /// plane each hides, in square kilometres. This is what the ring in which one
    /// can throw moons leaves behind (docs/FLIGHT.md, step 4).
    #[allow(dead_code)]
    pub fn counted(
        wide: u32,
        round: u32,
        to: f64,
        count: &[u32],
        hides_km2: f64,
    ) -> Result<Self, String> {
        let (w, r) = (wide as usize, round as usize);
        if !(16..=WIDE).contains(&wide) || !(1..=WIDE).contains(&round) || count.len() != w * r {
            return Err("a map of a size that is not foreseen".into());
        }
        let mut new = Self {
            wide,
            round,
            to,
            tau: vec![],
        };
        let each = new.each(hides_km2);
        let one = |(k, n): (usize, &u32)| *n as f32 * each[k % w];
        new.tau = count.iter().enumerate().map(one).collect();
        Ok(new)
    }

    /// How thick the ice of one particle is that lies in a place, for each distance.
    fn each(&self, hides_km2: f64) -> Vec<f32> {
        let along = self.step() * std::f64::consts::TAU / self.round as f64;
        let one = |k: usize| (hides_km2 / (self.middle_of(k) * along)) as f32;
        (0..self.wide as usize).map(one).collect()
    }

    /// From particles as [`Self::counted`], but as even as so few of them can be: they
    /// stand for ice that is spread out, and light goes by how thick it is there. Each
    /// place takes them from so far along the ring to both sides that there are some
    /// dozen, and in the ring never from farther out or in: everything there is drawn out
    /// along it, and its edges are sharp. `under`: ice that has no particles, by distance in km.
    pub fn evened(
        (wide, round): (u32, u32),
        count: &[u32],
        hides_km2: f64,
        under: impl Fn(f64) -> f64,
    ) -> Result<Self, String> {
        /// Places to either side along the ring, from near to far, out of 2,048.
        const SIDES: [usize; 3] = [1, 4, 12];
        /// The same outside of the ring, where there are still too few.
        const FAR: usize = 48;
        /// Particles that are enough.
        const ENOUGH: f32 = 30.0;
        /// The grain that is left is averaged as [`Self::smaller`] does it: with the
        /// exponential of so many times the thickness.
        const STEEP: f32 = 1.0 / USUAL;
        let mut ice = Self::counted(wide, round, THROWN_TO, count, hides_km2)?;
        let thin = |x: usize| if ice.middle_of(x) > ENDS { SPRAY } else { 1.0 };
        let thin: Vec<f32> = (0..wide as usize).map(thin).collect();
        let (w, r) = (wide as usize, round as usize);
        let sides = SIDES.map(|s| (s * r / 2048).max(1));
        // What one particle in a place gives it.
        let each = ice.each(hides_km2);
        let rest = |x: usize| mean_over(ice.middle_of(x), ice.step(), &under) as f32;
        let rest: Vec<f32> = (0..w).map(rest).collect();
        let stays = |x: usize| {
            let t = ((THROWN_TO - ice.middle_of(x)) / (THROWN_TO - FADES)).clamp(0.0, 1.0);
            (t * t * (3.0 - 2.0 * t)) as f32
        };
        let stays: Vec<f32> = (0..w).map(stays).collect();
        // Outside the ring there are no sharp edges, and so few particles that each would
        // be an arc by itself: there they are spread outwards too.
        let out = |x: usize| {
            let out = (ice.middle_of(x) - SPREADS.0) / (SPREADS.1 - SPREADS.0);
            out.clamp(0.0, 1.0)
        };
        let spread = |x: usize| (out(x) * SPREADS.2 / ice.step()) as usize;
        let spread: Vec<usize> = (0..w).map(spread).collect();
        let outside: Vec<f32> = (0..w).map(|x| out(x) as f32).collect();
        // The first place outside.
        let first = outside.iter().position(|o| *o > 0.0).unwrap_or(w);
        let mut line = vec![0.0f32; w];
        let mut upto = vec![0.0f64; w + 1];
        let long = sides.map(|s| (2 * s + 1) as f32);
        let row = |y: usize| &count[y % r * w..(y % r + 1) * w];
        // How many there are within so many places along the ring.
        let wider = (FAR * r / 2048).max(1);
        let sides = [sides[0], sides[1], sides[2], wider];
        let mut sums = sides.map(|side| {
            let mut sum = vec![0u32; w];
            for y in 0..=2 * side {
                let some = row(y + r * side - side);
                sum.iter_mut().zip(some).for_each(|(s, n)| *s += n);
            }
            sum
        });
        for y in 0..r {
            for x in 0..w {
                let [near, more, most] = [0, 1, 2].map(|k| sums[k][x] as f32);
                // The mean of the nearest places that have enough.
                let mean = |k: usize, n: f32| n / long[k];
                let enough = |n: f32| ((n / ENOUGH - 0.7) / 0.6).clamp(0.0, 1.0);
                let (a, b) = (enough(near), enough(more));
                let far = mean(2, most) + (mean(1, more) - mean(2, most)) * b;
                let n = far + (mean(0, near) - far) * a;
                let share = 1.0 / long[2] + (1.0 / long[1] - 1.0 / long[2]) * b;
                let share = share + (1.0 / long[0] - share) * a;
                let (n, share) = if x < first {
                    (n, share)
                } else {
                    let few = (1.0 - enough(most)) * outside[x];
                    let long = 1.0 / (2 * wider + 1) as f32;
                    let wide = sums[3][x] as f32 * long;
                    (n + (wide - n) * few, share + (long - share) * few)
                };
                // What the grain that is left takes from the light.
                let grain = (STEEP * each[x] * share).min(0.8);
                let even = 1.0 + 0.5 * grain + grain * grain / 3.0;
                line[x] = n * each[x] * even * stays[x] * thin[x];
                upto[x + 1] = upto[x] + line[x] as f64;
            }
            // Twice, or every particle would be a box with edges.
            for _ in 0..2 {
                for x in first..w {
                    let (from, to) = (x.saturating_sub(spread[x]), (x + spread[x] + 1).min(w));
                    line[x] = ((upto[to] - upto[from]) / (to - from) as f64) as f32;
                }
                for x in first..w {
                    upto[x + 1] = upto[x] + line[x] as f64;
                }
            }
            ice.tau[y * w..][..w].copy_from_slice(&line);
            for (sum, side) in sums.iter_mut().zip(sides) {
                let (old, new) = (row(y + r * side - side), row(y + side + 1));
                for x in 0..w {
                    sum[x] = sum[x] + new[x] - old[x];
                }
            }
        }
        for _ in 0..2 {
            ice.spread_along(first, |x| {
                (outside[x] * (ROUNDS * r) as f32 / 2048.0) as usize
            });
        }
        for row in ice.tau.chunks_mut(w) {
            row.iter_mut().zip(&rest).for_each(|(t, r)| *t += r);
        }
        Ok(ice)
    }

    /// Particles lie as if the ring had no ringlets finer than this map, which hide less than
    /// ice that is spread out. Where there is as much ice as was `measured` they are there
    /// still, and where it is something else they are gone.
    pub fn with_ringlets(&mut self, measured: impl Fn(f64) -> f64) {
        let step = self.step();
        for x in 0..self.wide as usize {
            let km = self.middle_of(x);
            if km > ENDS {
                break;
            }
            let was = mean_over(km, step, &measured) as f32;
            if was < 1e-4 {
                continue;
            }
            let open = mean_over(km, step, &|km| (-measured(km) / USUAL as f64).exp());
            let left = -USUAL * open.max(1e-30).ln() as f32 / was;
            for tau in self.tau.iter_mut().skip(x).step_by(self.wide as usize) {
                let off = ((*tau / was - 1.0).abs() - 0.3) / 0.7;
                *tau *= 1.0 + (left - 1.0) * (1.0 - off.clamp(0.0, 1.0));
            }
        }
    }

    /// The mean over so many places to either side along the ring, from the distance
    /// `first` on.
    fn spread_along(&mut self, first: usize, side: impl Fn(usize) -> usize) {
        let (w, r) = (self.wide as usize, self.round as usize);
        let old = self.tau.clone();
        let sides: Vec<usize> = (first..w).map(|x| side(x).min((r - 1) / 2)).collect();
        let at = |y: usize, x: usize| old[y % r * w + x] as f64;
        let all = |(k, side): (usize, &usize)| -> f64 {
            (0..=2 * side).map(|y| at(y + r - side, first + k)).sum()
        };
        let mut sums: Vec<f64> = sides.iter().enumerate().map(all).collect();
        for y in 0..r {
            for (k, (sum, side)) in sums.iter_mut().zip(&sides).enumerate() {
                let x = first + k;
                self.tau[y * w + x] = (*sum / (2 * side + 1) as f64).max(0.0) as f32;
                *sum += at(y + side + 1, x) - at(y + r - side, x);
            }
        }
    }

    /// The same with half as many distances and angles. Two halves of a place,
    /// one empty and one full, let half of the light through, and not as much as
    /// if the ice were spread out. So what comes through is averaged, as seen from
    /// some 17 degrees over the ring.
    pub fn smaller(&self) -> Option<Self> {
        if self.wide == 1 && self.round == 1 {
            return None;
        }
        let (wide, round) = ((self.wide / 2).max(1), (self.round / 2).max(1));
        let (w, by, down) = (
            self.wide as usize,
            (self.wide / wide) as usize,
            (self.round / round) as usize,
        );
        let mut tau = Vec::with_capacity((wide * round) as usize);
        for y in 0..round as usize {
            for x in 0..wide as usize {
                let mut open = 0.0;
                for j in 0..down {
                    for i in 0..by {
                        let t = self.tau[(y * down + j) * w + x * by + i];
                        open += (-t / USUAL).exp();
                    }
                }
                let open: f32 = open / (by * down) as f32;
                tau.push(-USUAL * open.max(1e-30).ln());
            }
        }
        Some(Self {
            wide,
            round,
            tau,
            to: self.to,
        })
    }
}

/// The same counts without what has splashed off a moon. Such a particle counts for ten in them
/// (`SHINE` in cosmos-reference), which would be a white wall beside the moon, and hides a
/// share of one ([`SPRAY`]): so of some there is one, and all beyond the ring count in full,
/// as they are all taken for thrown there. How
/// many of a place have, tells how uneven the places along the ring are beside it: chance
/// alone has a spread of once the mean, and splashed ones of ten times. As in the shader
/// (`splashed`), what that leaves open goes to how thick the ring was `laid`.
pub fn one_each(
    (wide, round): (u32, u32),
    count: &[u32],
    hides_km2: f64,
    laid: impl Fn(f64) -> f64,
) -> Vec<u32> {
    const SHINE: f32 = 10.0;
    /// Places to either side along the ring.
    const SIDE: usize = 4;
    let (w, r) = (wide as usize, round as usize);
    if count.len() != w * r {
        return count.to_vec();
    }
    let step = (THROWN_TO - FROM) / wide as f64;
    let due = |x: usize| {
        let km = FROM + (x as f64 + 0.5) * step;
        let along = km * std::f64::consts::TAU / round as f64;
        (mean_over(km, step, &laid) * step * along / hides_km2) as f32
    };
    let due: Vec<f32> = (0..w).map(due).collect();
    let beyond = |x: usize| FROM + (x as f64 + 0.5) * step > ENDS;
    let mut one = count.to_vec();
    for y in 0..r {
        for x in 0..w {
            let n = count[y * w + x] as f32;
            if n < SHINE {
                continue;
            }
            let (mut sum, mut squares) = (0.0f32, 0.0f32);
            for k in 0..=2 * SIDE {
                let c = count[(y + r + k - SIDE) % r * w + x] as f32;
                sum += c;
                squares += c * c;
            }
            let mean = sum / (2 * SIDE + 1) as f32;
            let rough = squares / sum - mean - 1.0;
            // Nine times the share of them.
            let least = ((rough - 3.0) / 5.0).clamp(0.0, 1.0);
            let most = (0.7 * rough).clamp(0.0, 1.0);
            let part = ((mean - due[x]) / mean).max(least).min(most);
            let splashed = (part * n / SHINE).round();
            // Which of them are left is even over the map, and the same each time.
            let some = ((y * w + x) as u32).wrapping_mul(2_654_435_769) as f32 / 4.295e9;
            let stay = if beyond(x) {
                splashed
            } else {
                (splashed * SPRAY + some).floor()
            };
            one[y * w + x] = (n - splashed * SHINE + stay).max(0.0) as u32;
        }
    }
    one
}

#[cfg(test)]
#[path = "ring_map/tests.rs"]
mod tests;

/// How the side in the Sun is exposed: `FILM` in the shader.
const FILM: (f64, f64) = (1.9, 0.028);
