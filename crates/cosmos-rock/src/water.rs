//! Water and ice: AQUA (Haldemann et al. 2020) for each phase by itself, and where they
//! meet the equations of the IAPWS. AQUA is a table of pressures and temperatures and mixes
//! the two phases at the points next to a line between them, so those points are left out.

use crate::bake::{About, Column, Cut, Exact, Fill, Line, Profile, Side, State, Steps};
use crate::source::Pair;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use std::rc::Rc;

/// The triple and the critical point, and the gas constant over the molar mass.
pub const TRIPLE: f64 = 273.16;
pub const TRIPLE_P: f64 = 611.657;
pub const CRITICAL: f64 = 647.096;
const CRITICAL_P: f64 = 22.064e6;
const CRITICAL_RHO: f64 = 322.0;
const GAS: f64 = 461.523;

/// Water that boils, after Wagner and Pruss 1993 (J. Phys. Chem. Ref. Data 22, 783), the
/// IAPWS's supplementary release on saturation: pressure and its rise, densities, heats and
/// entropies of liquid and vapour. Heat and entropy are 0 for the liquid at the triple point.
pub fn boiling(t: f64) -> Pair {
    let o = (t / CRITICAL).min(1.0);
    let x = 1.0 - o;
    let a = [
        (-7.859_517_83, 1.0),
        (1.844_082_59, 1.5),
        (-11.786_649_7, 3.0),
        (22.680_741_1, 3.5),
        (-15.961_871_9, 4.0),
        (1.801_225_02, 7.5),
    ];
    let sum: f64 = a.iter().map(|(a, n)| a * x.powf(*n)).sum();
    let slope: f64 = a.iter().map(|(a, n)| a * n * x.powf(n - 1.0)).sum();
    let p = CRITICAL_P * (sum / o).exp();
    let steep = -p / t * (sum / o + slope);
    let liquid = CRITICAL_RHO
        * (1.0 + 1.992_740_64 * x.powf(1.0 / 3.0) + 1.099_653_42 * x.powf(2.0 / 3.0)
            - 0.510_839_303 * x.powf(5.0 / 3.0)
            - 1.754_934_79 * x.powf(16.0 / 3.0)
            - 45.517_035_2 * x.powf(43.0 / 3.0)
            - 6.746_944_50e5 * x.powf(110.0 / 3.0));
    let c = [
        (-2.031_502_40, 2.0),
        (-2.683_029_40, 4.0),
        (-5.386_264_92, 8.0),
        (-17.299_160_5, 18.0),
        (-44.758_658_1, 37.0),
        (-63.920_106_3, 71.0),
    ];
    let vapour = CRITICAL_RHO
        * c.iter()
            .map(|(c, n)| c * x.powf(n / 6.0))
            .sum::<f64>()
            .exp();
    let d = [
        -5.651_349_98e-8,
        2_690.666_31,
        127.287_297,
        -135.003_439,
        0.981_825_814,
    ];
    let alpha = 1000.0
        * (-1_135.905_627_715
            + d[0] * o.powi(-19)
            + d[1] * o
            + d[2] * o.powf(4.5)
            + d[3] * o.powi(5)
            + d[4] * o.powf(54.5));
    let phi = 1000.0 / CRITICAL
        * (2_319.524_6
            + 19.0 / 20.0 * d[0] * o.powi(-20)
            + d[1] * o.ln()
            + 9.0 / 7.0 * d[2] * o.powf(3.5)
            + 5.0 / 4.0 * d[3] * o.powi(4)
            + 109.0 / 107.0 * d[4] * o.powf(53.5));
    let rho = [liquid, vapour];
    Pair {
        t,
        p,
        rho,
        u: rho.map(|r| alpha + t / r * steep - p / r),
        s: rho.map(|r| phi + steep / r),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Is {
    Ice,
    Slush,
    Fluid,
    Mist,
}

#[derive(Clone, Copy, Debug)]
struct Point {
    rho: f64,
    p: f64,
    u: f64,
    s: f64,
    c: f64,
}

/// One phase along the pressure, at one temperature.
struct Branch {
    is: Is,
    points: Vec<Point>,
}

pub struct Water {
    /// For each temperature the phases, from thin to dense.
    t: Vec<f64>,
    rows: Vec<Vec<Branch>>,
    boil: Rc<Line>,
    frost: Rc<Line>,
    /// Ice, liquid and vapour side by side.
    ice: State,
    ice_rho: f64,
    liquid: Pair,
    /// Density of the coldest ice with nothing pressing.
    rest: f64,
    top: f64,
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what.to_owned())
}

/// A pair along a line of two rows of numbers, straight on beyond them.
fn along(x: f64, a: (f64, Point), b: (f64, Point)) -> Point {
    let f = (x - a.0) / (b.0 - a.0);
    let of = |g: fn(&Point) -> f64| g(&a.1) + (g(&b.1) - g(&a.1)) * f;
    Point {
        rho: of(|p| p.rho),
        p: of(|p| p.p),
        u: of(|p| p.u),
        s: of(|p| p.s),
        c: of(|p| p.c),
    }
}

impl Water {
    /// A folder with `pt.dat`, the unpacked table of pressures and temperatures.
    pub fn aqua(dir: &Path, top: f64) -> Result<Self> {
        let text = std::fs::read_to_string(dir.join("pt.dat"))?;
        let mut lines: Vec<[f64; 11]> = vec![];
        for l in text.lines().skip(19) {
            let own: Vec<f64> = l.split_whitespace().map_while(|w| w.parse().ok()).collect();
            if let Ok(own) = own.try_into() {
                lines.push(own);
            }
        }
        let many = lines.iter().take_while(|l| l[0] == lines[0][0]).count();
        if many < 100 || !lines.len().is_multiple_of(many) {
            return Err(bad("not AQUA's table of pressures and temperatures"));
        }
        let t: Vec<f64> = lines[..many].iter().map(|l| l[1]).collect();
        let point = |k: usize, j: usize| {
            let l = &lines[k * many + j];
            Point {
                rho: l[2],
                p: l[0],
                u: l[5],
                s: l[4],
                c: l[6],
            }
        };
        let id = |k: usize, j: usize| lines[k * many + j][10] as i32;
        let high = lines.len() / many;
        // Ice and liquid at the triple point, from AQUA's rows beside it.
        let hold = |want: i32, j: usize| {
            let own = |k: &usize| id(*k, j) == want && point(*k, j).p > 2000.0;
            (0..high).find(own).map(|k| (t[j], point(k, j)))
        };
        let after = t.partition_point(|t| *t < TRIPLE);
        let (Some(a), Some(b)) = (hold(-1, after - 2), hold(-1, after - 1)) else {
            return Err(bad("no ice below the triple point"));
        };
        let ice = along(TRIPLE, a, b);
        let (Some(a), Some(b)) = (hold(4, after), hold(4, after + 1)) else {
            return Err(bad("no water above the triple point"));
        };
        let zero = along(TRIPLE, a, b);
        let own = |t: f64| {
            let mut x = boiling(t);
            x.u = x.u.map(|u| u + zero.u);
            x.s = x.s.map(|s| s + zero.s);
            x
        };
        let liquid = own(TRIPLE);
        // Ice gives off vapour: Clausius and Clapeyron with the heat that this takes.
        let takes = liquid.u[1] + TRIPLE_P / liquid.rho[1] - ice.u;
        let frost = |t: f64, i: &Point| {
            let p = TRIPLE_P * (takes / GAS * (1.0 / TRIPLE - 1.0 / t)).exp();
            Pair {
                t,
                p,
                rho: [i.rho, p / (GAS * t)],
                // 3 R and a little for the vapour.
                u: [i.u, liquid.u[1] + 1400.0 * (t - TRIPLE)],
                s: [i.s, i.s + (takes + 460.0 * (t - TRIPLE)) / t],
            }
        };
        let mut cold = vec![frost(TRIPLE, &ice)];
        for (j, &t) in t.iter().enumerate().take(after) {
            let k = (0..high).find(|k| id(*k, j) == -1 && point(*k, j).p > 2000.0);
            cold.push(frost(t, &point(k.ok_or_else(|| bad("no ice"))?, j)));
        }
        // AQUA ends at 100 K. The heat capacity of ice falls about as the temperature.
        let (a, b) = (cold[1], cold[2]);
        let holds = (b.u[0] - a.u[0]) / (b.t - a.t);
        for t in [66.0, 33.0, 1.0] {
            let x = t / a.t;
            let mut c = a;
            c.t = t;
            c.p = 0.0;
            c.rho[1] = 0.0;
            c.u[0] = a.u[0] - 0.5 * holds * a.t * (1.0 - x * x);
            c.s[0] = a.s[0] - holds * (1.0 - x);
            cold.push(c);
        }
        let rest = a.rho[0];
        let boil: Vec<Pair> = (0..=160)
            .map(|k| {
                // Closer and closer to the critical point.
                let x = 1.0 - f64::from(k) / 160.0;
                own(CRITICAL - (CRITICAL - TRIPLE) * x * x)
            })
            .collect();
        let rows = (0..many)
            .map(|j| {
                let kind = |k: usize| match id(k, j) {
                    3 if t[j] < CRITICAL => 3,
                    n if n < 0 => n,
                    _ => 4,
                };
                let mut all: Vec<Branch> = vec![];
                let mut k = 0;
                while k < high {
                    let end = (k..high).find(|e| kind(*e) != kind(k)).unwrap_or(high);
                    let from = if k > 0 { k + 1 } else { k };
                    let to = if end < high { end - 1 } else { end };
                    // The point beside a line is a mixture. A phase of two or three points
                    // is none.
                    if to >= from + 2 {
                        let mut points: Vec<Point> = (from..to).map(|k| point(k, j)).collect();
                        // On to the line itself, which lies between two rows of pressures.
                        let edge = |k: usize| (point(k - 1, j).p * point(k, j).p).sqrt();
                        let on = |p: f64, a: Point, b: Point| along(p, (a.p, a), (b.p, b));
                        let n = points.len();
                        if end < high && kind(k) != 3 {
                            points.push(on(edge(end), points[n - 2], points[n - 1]));
                        }
                        if k > 0 {
                            points.insert(0, on(edge(k), points[0], points[1]));
                        }
                        let is = if kind(k) < 0 { Is::Ice } else { Is::Fluid };
                        all.push(Branch { is, points });
                    }
                    k = end;
                }
                // Where it boils or gives off vapour, by the equations.
                let line = if t[j] < TRIPLE {
                    Some(frost(t[j], &ice))
                } else if t[j] < CRITICAL {
                    Some(own(t[j]))
                } else {
                    None
                };
                if let Some(x) = line {
                    let state = |i: usize, c: f64| Point {
                        rho: x.rho[i],
                        p: x.p,
                        u: x.u[i],
                        s: x.s[i],
                        c,
                    };
                    let thin = kind(0) == 3 && all[0].points[0].rho < x.rho[1];
                    if thin {
                        let own = &mut all[0].points;
                        own.retain(|q| q.p < 0.97 * x.p);
                        let c = own.last().map_or(500.0, |q| q.c);
                        own.push(state(1, c));
                    } else {
                        // Even the thinnest row is above the vapour's pressure.
                        all.insert(
                            0,
                            Branch {
                                is: Is::Fluid,
                                points: vec![state(1, 400.0)],
                            },
                        );
                    }
                    let own = &mut all[1].points;
                    own.retain(|q| q.p > 1.03 * x.p);
                    if t[j] >= TRIPLE {
                        let c = own[0].c;
                        own.retain(|q| q.rho > x.rho[0]);
                        own.insert(0, state(0, c));
                    } else {
                        let mut first = own[0];
                        first.p = x.p;
                        first.rho *= 1.0 - 1e-9;
                        own.insert(0, first);
                    }
                }
                for b in &mut all {
                    let mut last = 0.0;
                    b.points.retain(|q| {
                        let up = q.rho > last;
                        if up {
                            last = q.rho;
                        }
                        up
                    });
                }
                all
            })
            .collect();
        Ok(Self {
            t,
            rows,
            boil: Rc::new(Line::new(&boil, Some(CRITICAL), true)),
            frost: Rc::new(Line::new(&cold, None, true)),
            ice: State {
                u: ice.u,
                t: TRIPLE,
                p: TRIPLE_P,
                c: ice.c,
                s: ice.s,
                v: 0.0,
            },
            ice_rho: ice.rho,
            liquid,
            rest,
            top,
        })
    }

    /// The state at a density and one of AQUA's temperatures.
    fn state(&self, rho: f64, j: usize) -> (Is, State) {
        let give = |p: &Point, is: Is, v: f64| {
            let s = State {
                u: p.u,
                t: self.t[j],
                p: p.p,
                c: p.c,
                s: p.s,
                v,
            };
            (is, s)
        };
        let row = &self.rows[j];
        for (n, b) in row.iter().enumerate() {
            let (first, last) = (b.points[0], b.points[b.points.len() - 1]);
            if rho < first.rho {
                if n == 0 {
                    // Thinner than AQUA's thinnest: an ideal gas.
                    let mut p = first;
                    p.p *= rho / first.rho;
                    p.s += GAS * (first.rho / rho).ln();
                    return give(&p, b.is, 0.0);
                }
                // Between two phases: by the lever rule, at the pressure of the line.
                let own = &row[n - 1];
                let a = own.points[own.points.len() - 1];
                let y = (1.0 / a.rho - 1.0 / rho) / (1.0 / a.rho - 1.0 / first.rho);
                let mut p = along(y, (0.0, a), (1.0, first));
                p.p = 0.5 * (a.p + first.p);
                let mist = n == 1 && self.t[j] < CRITICAL;
                let is = if mist {
                    Is::Mist
                } else if own.is == b.is {
                    b.is
                } else {
                    Is::Slush
                };
                return give(&p, is, if mist { 1.0 - y } else { 0.0 });
            }
            if rho <= last.rho {
                let k = b
                    .points
                    .partition_point(|p| p.rho <= rho)
                    .clamp(1, b.points.len() - 1);
                let (p, q) = (b.points[k - 1], b.points[k]);
                let mut own = along(rho, (p.rho, p), (q.rho, q));
                let g = (rho / p.rho).ln() / (q.rho / p.rho).ln();
                own.u = p.u + (q.u - p.u) * g;
                own.s = p.s + (q.s - p.s) * g;
                return give(&own, b.is, 0.0);
            }
        }
        let b = &row[row.len() - 1];
        give(&b.points[b.points.len() - 1], b.is, 0.0)
    }

    /// Everything along the temperature, from nearly 0 K.
    fn up(&self, rho: f64) -> Vec<(Is, State)> {
        let own: Vec<_> = (0..self.t.len()).map(|j| self.state(rho, j)).collect();
        let (is, a) = own[0];
        let holds = (own[1].1.u - a.u) / (own[1].1.t - a.t);
        let mut all: Vec<_> = [1.0, 33.0, 66.0]
            .into_iter()
            .map(|t| {
                let x = t / a.t;
                let s = State {
                    t,
                    u: a.u - 0.5 * holds * a.t * (1.0 - x * x),
                    s: a.s - holds * (1.0 - x),
                    ..a
                };
                (is, s)
            })
            .collect();
        all.extend(own);
        all
    }
}

/// Where the lines through `a`, `b` and through `c`, `d` meet between `b` and `c`.
fn meet(a: Option<&State>, b: &State, c: &State, d: Option<&State>) -> State {
    let slope = |x: &State, y: &State, f: fn(&State) -> f64| (f(y) - f(x)) / (y.t - x.t);
    let heat = |s: &State| s.u;
    let left = a.map_or(0.0, |a| slope(a, b, heat));
    let right = d.map_or(left, |d| slope(c, d, heat));
    let mut t = 0.5 * (b.t + c.t);
    if (right - left).abs() > 1e-6 {
        // b.u + left (t - b.t) = c.u + right (t - c.t)
        t = (c.u - right * c.t - b.u + left * b.t) / (left - right);
    }
    let t = t.clamp(b.t + 0.02 * (c.t - b.t), c.t - 0.02 * (c.t - b.t));
    let mean = |f: fn(&State) -> f64| {
        let l = f(b) + a.map_or(0.0, |a| slope(a, b, f)) * (t - b.t);
        let r = f(c) + d.map_or(0.0, |d| slope(c, d, f)) * (t - c.t);
        let own = 0.5 * (l + r);
        own.clamp(f(b).min(f(c)), f(b).max(f(c)))
    };
    State {
        u: mean(heat),
        t,
        p: mean(|s| s.p),
        c: b.c,
        s: mean(|s| s.s),
        v: 0.0,
    }
}

impl Exact for Water {
    fn column_as(&self, rho: f64, side: Side) -> Column {
        if side == Side::Pressed && rho >= self.liquid.rho[0] {
            // Where pressed ice ends, the denser side begins, so that nothing jumps there.
            let own = self.column_as(rho, Side::Solid);
            return Column { side, ..own };
        }
        let gas = rho < CRITICAL_RHO;
        let all = self.up(rho);
        let one = |own: Vec<State>| {
            let mut last = f64::NEG_INFINITY;
            let own: Vec<State> = own
                .into_iter()
                .filter(|s| {
                    let up = s.u > last;
                    if up {
                        last = s.u;
                    }
                    up
                })
                .collect();
            Fill::One(Profile::new(&own))
        };
        let end = all[all.len() - 1].1.u;
        let mut cold = all[0].1;
        if side == Side::Pressed && rho <= self.rest {
            // The same ice as on the thinner side of this column.
            cold.u = self.frost.mixture(rho, 1.0).u;
        }
        let grows = if rho > self.rest {
            // Not P/rho^2, for AQUA's heats and pressures of the ices do not quite agree.
            let [a, b] = [rho / 1.005, rho * 1.005].map(|r| self.up(r)[0].1.u);
            (b - a) / (rho * (1.005 - 1.0 / 1.005))
        } else {
            0.0
        };
        if side != Side::Solid {
            let melted = self.boil.mixture(rho, TRIPLE);
            let k = usize::from(gas);
            let t = self.boil.when(k, rho);
            let dry = self.boil.mixture(rho, t);
            let flat = |s: State| State {
                c: 0.0,
                p: TRIPLE_P,
                ..s
            };
            let mut hot = vec![dry];
            let above = all
                .iter()
                .filter(|(is, s)| *is == Is::Fluid && s.t > t * 1.003 && s.u > dry.u);
            hot.extend(above.map(|x| x.1));
            if hot.len() > 1 {
                hot[0].c = hot[1].c;
            }
            assert!(end > dry.u + self.top, "{rho}: ends at {end:.3e}");
            let own = |marks: [f64; 3], fill: [Fill; 3], melts: [f64; 2]| {
                let [first, second, third] = fill;
                Column {
                    rho,
                    side,
                    gas,
                    grows,
                    frost: (side == Side::Pressed).then(|| (Rc::clone(&self.frost), self.ice.u)),
                    marks: [marks[0], marks[1], marks[2], dry.u, dry.u + self.top],
                    fill: [first, second, third, one(hot)],
                    melts,
                }
            };
            if side == Side::Thin {
                // Ice and vapour; all three; water and vapour.
                let begins = self.frost.mixture(rho, TRIPLE);
                return own(
                    [self.frost.mixture(rho, 1.0).u, begins.u, melted.u],
                    [
                        Fill::Mix(Rc::clone(&self.frost), 1.0, TRIPLE),
                        Fill::Triple(flat(begins), flat(melted)),
                        Fill::Mix(Rc::clone(&self.boil), TRIPLE, t),
                    ],
                    [begins.u, melted.u],
                );
            }
            // Ice and vapour, if it is thin enough; pressed ice; ice with water, all three,
            // water with vapour.
            let l = &self.liquid;
            let y = (1.0 / self.ice_rho - 1.0 / rho) / (1.0 / self.ice_rho - 1.0 / l.rho[0]);
            let meets = State {
                u: self.ice.u + (l.u[0] - self.ice.u) * y,
                s: self.ice.s + (l.s[0] - self.ice.s) * y,
                ..self.ice
            };
            let (first, from) = if rho < self.rest {
                let t = self.frost.when(0, rho);
                (
                    Fill::Mix(Rc::clone(&self.frost), 1.0, t),
                    self.frost.mixture(rho, t),
                )
            } else {
                (Fill::Triple(cold, cold), cold)
            };
            let bottom = match &first {
                Fill::Mix(..) => self.frost.mixture(rho, 1.0).u,
                _ => cold.u,
            };
            let below = |want: Is| {
                all.iter()
                    .filter(move |(is, s)| {
                        *is == want && s.t > from.t * 1.001 && s.t < TRIPLE - 0.5
                    })
                    .map(|x| x.1)
                    .filter(|s| s.u > from.u && s.u < meets.u)
                    .collect::<Vec<_>>()
            };
            let (mut ice, mut slush) = (below(Is::Ice), below(Is::Slush));
            // Where the ice ends: halfway between the rows that say so.
            let last = ice.last().copied().unwrap_or(from);
            let next = slush.first().copied().unwrap_or(meets);
            let ends = State {
                u: 0.5 * (last.u + next.u),
                t: 0.5 * (last.t + next.t),
                p: last.p.max(next.p),
                s: 0.5 * (last.s + next.s),
                ..last
            };
            let c = ice.first().map_or(self.ice.c, |s| s.c);
            ice.insert(0, State { c, ..from });
            ice.push(ends);
            slush.insert(0, ends);
            slush.push(meets);
            slush.push(flat(melted));
            slush.extend((1..=200).map(|k| {
                let x = 1.0 - f64::from(k) / 200.0;
                self.boil.mixture(rho, t - (t - TRIPLE) * x * x)
            }));
            return own(
                [bottom, from.u, ends.u],
                [first, one(ice), one(slush)],
                [ends.u, melted.u],
            );
        }
        // Ice, whichever; ice and water; water.
        let fluid = all
            .iter()
            .rposition(|(is, _)| *is != Is::Fluid)
            .map_or(1, |k| k + 1);
        let mush = all[..fluid]
            .iter()
            .rposition(|(is, _)| *is == Is::Ice)
            .map_or(1, |k| k + 1);
        let of = |k: usize| all.get(k).map(|x| &x.1);
        let same = |a: usize, b: usize| all.get(a).zip(all.get(b)).is_some_and(|(a, b)| a.0 == b.0);
        let near = |k: usize| {
            // The end of one stretch and the beginning of the next.
            let before = (k >= 2 && same(k - 2, k - 1)).then(|| of(k - 2)).flatten();
            let after = same(k, k + 1).then(|| of(k + 1)).flatten();
            meet(before, &all[k - 1].1, &all[k].1, after)
        };
        let (begins, ends);
        if mush == fluid {
            // Narrower than AQUA's rows.
            begins = near(mush);
            let next = State {
                u: begins.u + 0.5 * (all[fluid].1.u - begins.u).max(1.0),
                ..begins
            };
            ends = next;
        } else {
            begins = near(mush);
            ends = near(fluid);
        }
        let part = |a: usize, b: usize| all[a..b].iter().map(|x| x.1);
        let solid = part(0, mush).filter(|s| s.u < begins.u).chain([begins]);
        let middle = std::iter::once(begins)
            .chain(part(mush, fluid).filter(|s| s.u > begins.u && s.u < ends.u))
            .chain([ends]);
        let hot = std::iter::once(State {
            c: all[fluid].1.c,
            ..ends
        })
        .chain(part(fluid, all.len()).filter(|s| s.u > ends.u));
        assert!(end > ends.u + self.top, "{rho}: ends at {end:.3e}");
        Column {
            rho,
            side,
            gas,
            grows,
            frost: None,
            marks: [cold.u, cold.u, begins.u, ends.u, ends.u + self.top],
            fill: [
                Fill::Triple(cold, cold),
                one(solid.collect()),
                one(middle.collect()),
                one(hot.collect()),
            ],
            melts: [begins.u, ends.u],
        }
    }

    fn columns(&self, cut: &Cut) -> Vec<(f64, Side)> {
        let l = self.liquid.rho[0];
        let [thin, middle, near, far] = cut.fine;
        let all = Steps(vec![cut.thin])
            .to(CRITICAL_RHO * 0.05, thin, thin)
            .to(CRITICAL_RHO, thin, middle)
            .to(self.ice_rho, middle, near)
            .to(self.rest, 200.0, 200.0)
            .to(l, near, near)
            .to(l * 1.8, near, near)
            .to(cut.dense, near, far);
        // Water is densest at 4 degrees, so the marks run fast next to its density at 0.
        let mut all = all;
        all.0.extend([8.0, 2.0, 0.4].map(|d| l - d));
        all.0.sort_by(f64::total_cmp);
        all.part(Side::Thin, 0.0, self.ice_rho)
            .chain(all.part(Side::Pressed, self.ice_rho, l))
            .chain(all.part(Side::Solid, l, f64::INFINITY))
            .collect()
    }

    fn about(&self) -> About {
        About {
            liquid: self.ice_rho,
            frost: self.ice_rho,
            solid: self.ice_rho,
            melts: self.ice.u,
            rest: self.rest,
            critical: CRITICAL_RHO,
            sound: self.ice.c,
        }
    }
}
