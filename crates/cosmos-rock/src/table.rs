//! The tables, and what can be asked of them.

use crate::curve::zero;
use crate::double::law as wide;
use crate::single::law as narrow;
use std::io::{Error, ErrorKind, Result};
use std::sync::LazyLock;

pub use wide::Look;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The Earth's mantle: ANEOS pyrolite, version SLVTv0.2.
    Rock,
    /// A core of iron with silicon: ANEOS Fe85Si15, version SLVTv0.2G1.
    Alloy,
    /// ANEOS iron, version SLVTv0.2G1.
    Iron,
    /// AQUA.
    Water,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Rock, Self::Alloy, Self::Iron, Self::Water];

    pub fn name(self) -> &'static str {
        match self {
            Self::Rock => "rock",
            Self::Alloy => "alloy",
            Self::Iron => "iron",
            Self::Water => "water",
        }
    }
}

/// A material.
pub struct Matter {
    pub kind: Kind,
    /// As a graphics card gets it.
    pub table: Vec<[f32; 4]>,
    /// Entropy, for each row of each column.
    entropy: Vec<f32>,
}

const MAGIC: &[u8; 8] = b"cosmrock";

impl Matter {
    pub fn of(kind: Kind) -> &'static Self {
        match kind {
            Kind::Rock => &ROCK,
            Kind::Alloy => &ALLOY,
            Kind::Iron => &IRON,
            Kind::Water => &WATER,
        }
    }

    /// `heads`: density, coldest heat, how that grows with the density, and above it three
    /// marks, begins to melt, all melted.
    /// `about`: density and sound of the cold solid, below which density the first stretch
    /// holds the eighth root of the pressure, how far a column goes above its last mark.
    /// `meets`: density of the melt with nothing pressing, and at the critical point; density
    /// and heat of the solid that melts with nothing pressing. `steps`: first octave there,
    /// rows in an octave; for the stretch below it, 2^octaves - 1 and rows in an octave.
    #[allow(clippy::too_many_arguments)]
    pub fn put_together(
        kind: Kind,
        heads: &[[f32; 8]],
        rows: [usize; 4],
        about: [f32; 4],
        meets: [f32; 4],
        steps: [f32; 4],
        nodes: Vec<[f32; 4]>,
        entropy: Vec<f32>,
    ) -> Self {
        let fine = f64::from(wide::FINE as f32);
        let place = |rho: f32| {
            let (e, m) = crate::double::split(rho.into());
            ((e + m) * fine).floor()
        };
        let thinnest = heads[0][0];
        let densest = heads[heads.len() - 1][0];
        let base = place(thinnest);
        let many = (place(densest) - base) as usize + 1;
        // The last column at or below the lower edge of each bucket.
        let mut first = vec![0.0; many.div_ceil(4) * 4];
        for (b, f) in first.iter_mut().enumerate().take(many) {
            let x = (b as f64 + base) / fine;
            let edge = x.floor().exp2() * (1.0 + x - x.floor());
            let c = heads.partition_point(|h| f64::from(h[0]) <= edge);
            *f = c.saturating_sub(1).min(heads.len() - 2) as f32;
        }
        for b in 0..many {
            let next = if b + 1 < many {
                first[b + 1]
            } else {
                heads.len() as f32 - 2.0
            };
            assert!(next - first[b] <= 4.0, "too many columns in bucket {b}");
        }
        let start = wide::HEAD as usize + first.len() / 4;
        let high = rows.iter().sum::<usize>() + 4;
        assert_eq!(nodes.len(), heads.len() * high);
        let mut table = vec![
            [base as f32, many as f32, heads.len() as f32, meets[0]],
            [
                thinnest,
                densest,
                start as f32,
                (start + 2 * heads.len()) as f32,
            ],
            rows.map(|r| r as f32),
            about,
            steps,
            [meets[1], meets[2], meets[3], 0.0],
        ];
        table.extend(first.chunks(4).map(|q| [q[0], q[1], q[2], q[3]]));
        for h in heads {
            table.push([h[0], h[1], h[2], h[3]]);
            table.push([h[4], h[5], h[6], h[7]]);
        }
        table.extend(nodes);
        Self {
            kind,
            table,
            entropy,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut all = MAGIC.to_vec();
        all.extend((self.table.len() as u32).to_le_bytes());
        all.extend((self.entropy.len() as u32).to_le_bytes());
        let table = self.table.iter().flatten();
        all.extend(table.chain(&self.entropy).flat_map(|x| x.to_le_bytes()));
        all
    }

    pub fn from_bytes(kind: Kind, all: &[u8]) -> Result<Self> {
        let bad = || Error::new(ErrorKind::InvalidData, "not a table of cosmos-rock");
        let word = |at: usize| -> Option<[u8; 4]> { all.get(at..at + 4)?.try_into().ok() };
        let long = |at| word(at).map(|w| u32::from_le_bytes(w) as usize);
        let (Some(a), Some(b)) = (long(8), long(12)) else {
            return Err(bad());
        };
        if !all.starts_with(MAGIC) || all.len() != 16 + 16 * a + 4 * b {
            return Err(bad());
        }
        let own: Vec<f32> = all[16..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| f32::from_le_bytes(*w))
            .collect();
        Ok(Self {
            kind,
            table: own[..4 * a].as_chunks::<4>().0.to_vec(),
            entropy: own[4 * a..].to_vec(),
        })
    }

    /// Pressure, sound, temperature, melt and vapour at a density and a heat.
    pub fn look(&self, rho: f64, u: f64) -> Look {
        wide::look(&self.table, rho, u)
    }

    /// The same in f32, as on a graphics card.
    pub fn look_single(&self, rho: f32, u: f32) -> narrow::Look {
        narrow::look(&self.table, rho, u)
    }

    pub fn pressure(&self, rho: f64, u: f64) -> f64 {
        self.look(rho, u).pressure
    }

    pub fn entropy(&self, rho: f64, u: f64) -> f64 {
        let c = wide::cell(&self.table, rho, u);
        let start = self.table[1][3] as u32;
        let of = |i: u32| f64::from(self.entropy[(i - start) as usize]);
        let mix = |a: f64, b: f64, f: f64| a + (b - a) * f;
        mix(
            mix(of(c.left), of(c.right), c.across),
            mix(of(c.left + 1), of(c.right + 1), c.across),
            // The entropy of cold matter goes with T^3, the heat with T^4.
            c.up,
        )
    }

    /// Density of the cold solid with nothing pressing on it.
    pub fn rest(&self) -> f64 {
        self.table[3][0].into()
    }

    /// Density at the critical point.
    pub fn critical(&self) -> f64 {
        self.table[5][0].into()
    }

    /// Thinnest and densest column.
    pub fn range(&self) -> (f64, f64) {
        (self.table[1][0].into(), self.table[1][1].into())
    }

    /// The columns: density, coldest heat, how that grows with the density, and above it the
    /// three marks, begins to melt, all melted.
    pub fn columns(&self) -> impl Iterator<Item = [f64; 8]> + '_ {
        let start = self.table[1][2] as usize;
        (0..self.table[0][2] as usize).map(move |c| {
            let (a, b) = (self.table[start + 2 * c], self.table[start + 2 * c + 1]);
            [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]].map(f64::from)
        })
    }

    /// The heat that nothing can have less of at this density.
    pub fn coldest(&self, rho: f64) -> f64 {
        wide::cell(&self.table, rho, 0.0).cold
    }

    /// The most heat of the table there.
    pub fn hottest(&self, rho: f64) -> f64 {
        let c = wide::cell(&self.table, rho, 0.0);
        c.cold + c.hot + f64::from(self.table[3][3])
    }

    /// The heat that goes with a density and a temperature. Where the temperature stands
    /// still while it melts: the least.
    pub fn heat_at(&self, rho: f64, kelvin: f64) -> f64 {
        zero(self.coldest(rho), self.hottest(rho), |u| {
            self.look(rho, u).kelvin - kelvin
        })
    }

    /// The heat that goes with a density and an entropy.
    pub fn heat_with(&self, rho: f64, entropy: f64) -> f64 {
        zero(self.coldest(rho), self.hottest(rho), |u| {
            self.entropy(rho, u) - entropy
        })
    }
}

macro_rules! packed {
    ($name:ident, $kind:ident, $file:literal, $what:literal) => {
        #[doc = $what]
        pub static $name: LazyLock<Matter> = LazyLock::new(|| {
            Matter::from_bytes(Kind::$kind, include_bytes!(concat!("../tables/", $file)))
                .expect("a table of ours")
        });
    };
}

packed!(ROCK, Rock, "rock.bin", "The rock of a mantle.");
packed!(ALLOY, Alloy, "alloy.bin", "The iron of a core.");
packed!(IRON, Iron, "iron.bin", "Pure iron.");
packed!(WATER, Water, "water.bin", "Water and ice.");
