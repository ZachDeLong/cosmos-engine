//! Reads the published tables: those that M-ANEOS writes (SESAME 301, and the lists of its
//! melting and boiling states in `ANEOS.OUTPUT`), and AQUA. They are read only to make our
//! own tables and to hold them against; they are not in the repository.

use std::io::{Error, ErrorKind, Result};
use std::path::Path;

/// A state on a line where two phases live side by side: the denser one, then the thinner.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pair {
    pub t: f64,
    pub p: f64,
    pub rho: [f64; 2],
    pub u: [f64; 2],
    pub s: [f64; 2],
}

/// What a point of the grid is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Solid,
    /// Solid and melt.
    Mush,
    /// Melt, vapour, or what is neither.
    Fluid,
    /// Vapour with solid or melt.
    Mist,
}

/// A material on a grid of densities and temperatures, in SI units.
pub struct Source {
    pub rho: Vec<f64>,
    pub t: Vec<f64>,
    /// Row by row, a row for each temperature.
    pub p: Vec<f64>,
    pub u: Vec<f64>,
    pub s: Vec<f64>,
    pub c: Vec<f64>,
    pub phase: Vec<Phase>,
    /// Boiling melt, the hottest (critical) first; vapour below 0 solid beside it, too.
    pub boil: Vec<Pair>,
    /// Melting solid, from no pressure on.
    pub melt: Vec<Pair>,
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what.to_owned())
}

/// Numbers of 16 characters each, 5 in a line, after 6 lines.
fn sesame(path: &Path) -> Result<Vec<f64>> {
    let text = std::fs::read_to_string(path)?;
    let mut all = vec![];
    for line in text.lines().skip(6) {
        let mut rest = line;
        while !rest.trim().is_empty() {
            let (one, more) = rest.split_at(rest.len().min(16));
            all.push(one.trim().parse().map_err(|_| bad(one))?);
            rest = more;
        }
    }
    Ok(all)
}

/// The numbers of a line of `ANEOS.OUTPUT`, if it has nothing else.
fn numbers(line: &str) -> Option<Vec<f64>> {
    line.split_whitespace()
        .map(|w| {
            let w = w.replace('D', "E");
            // Fortran leaves the E out where the exponent has three digits.
            w.parse().ok().or_else(|| {
                let k = w.rfind(['+', '-']).filter(|k| *k > 0)?;
                format!("{}E{}", &w[..k], &w[k..]).parse().ok()
            })
        })
        .collect()
}

impl Source {
    /// A folder with `NEW-SESAME-STD.TXT`, `NEW-SESAME-EXT.TXT` and `ANEOS.OUTPUT`.
    pub fn aneos(dir: &Path) -> Result<Self> {
        let std = sesame(&dir.join("NEW-SESAME-STD.TXT"))?;
        let ext = sesame(&dir.join("NEW-SESAME-EXT.TXT"))?;
        let (nd, nt) = (std[0] as usize, std[1] as usize);
        let grid = 2 + nd + nt;
        if std.len() < grid + 3 * nd * nt || ext.len() < grid + 4 * nd * nt {
            return Err(bad("a table is too short"));
        }
        let part = |from: &[f64], k: usize, by: f64| -> Vec<f64> {
            from[grid + k * nd * nt..grid + (k + 1) * nd * nt]
                .iter()
                .map(|x| x * by)
                .collect()
        };
        let phase = part(&ext, 3, 1.0)
            .iter()
            .map(|k| match *k as i32 {
                2 => Phase::Mist,
                4 => Phase::Solid,
                5 => Phase::Mush,
                _ => Phase::Fluid,
            })
            .collect();
        let text = std::fs::read_to_string(dir.join("ANEOS.OUTPUT"))?;
        let lines: Vec<&str> = text.lines().collect();
        let list = |head: &str, many: usize| -> Vec<Vec<f64>> {
            lines
                .iter()
                .skip_while(|l| !l.contains(head))
                .skip(1)
                .map(|l| numbers(l).filter(|n| n.len() >= many))
                .skip_while(Option::is_none)
                .map_while(|n| n)
                .collect()
        };
        let boil = list("RHOLIQ", 11)
            .iter()
            .map(|n| Pair {
                t: n[0],
                p: n[4] * 1e9,
                rho: [n[1], n[2]],
                u: [n[5], n[6]],
                s: [n[7], n[8]],
            })
            .collect::<Vec<_>>();
        let melt = list("RSOLID", 11)
            .iter()
            .filter(|n| n[3] > -1e-6)
            .map(|n| Pair {
                t: n[0],
                p: n[3].max(0.0) * 1e9,
                rho: [n[2], n[1]],
                u: [n[6], n[5]],
                s: [n[8], n[7]],
            })
            .collect::<Vec<_>>();
        if boil.len() < 20 || melt.len() < 20 {
            return Err(bad("no lists of melting and boiling"));
        }
        Ok(Self {
            rho: std[2..2 + nd].iter().map(|x| x * 1e3).collect(),
            t: std[2 + nd..grid].to_vec(),
            p: part(&std, 0, 1e9),
            u: part(&std, 1, 1e6),
            s: part(&ext, 0, 1e6),
            c: part(&ext, 1, 1e-2),
            phase,
            boil,
            melt,
        })
    }

    #[inline]
    pub fn index(&self, row: usize, column: usize) -> usize {
        row * self.rho.len() + column
    }
}
