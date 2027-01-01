//! Makes our table of a material out of a published one that M-ANEOS wrote.
//!
//! [`Fine`] knows the material as exactly as its source does: single phases from the grid of
//! the source, mixtures from its lists of melting and boiling states, by the lever rule.
//! [`table`] puts that on the columns and rows of `shaders/cosmos-rock/src/law.rs`.

use crate::curve::{Curve, zero};
use crate::source::{Pair, Phase, Source};
use crate::table::{Kind, Matter};
use std::rc::Rc;

/// A state of a material, SI units.
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub u: f64,
    pub t: f64,
    pub p: f64,
    pub c: f64,
    pub s: f64,
    /// Share of vapour.
    pub v: f64,
}

/// One phase at one density: everything along its heat.
pub(crate) struct Profile {
    u: Vec<f64>,
    all: [Curve; 4],
}

impl Profile {
    pub fn new(points: &[State]) -> Self {
        let line = |f: fn(&State) -> f64| Curve::new(points.iter().map(|s| (s.u, f(s))));
        Self {
            u: points.iter().map(|s| s.u).collect(),
            all: [line(|s| s.t), line(|s| s.p), line(|s| s.c), line(|s| s.s)],
        }
    }

    fn at(&self, u: f64, v: f64) -> State {
        let u = u.clamp(self.u[0], self.u[self.u.len() - 1]);
        let [t, p, c, s] = [0, 1, 2, 3].map(|k| self.all[k].at(u));
        State { u, t, p, c, s, v }
    }
}

/// Two phases side by side, along the temperature (or for vapour over melt along the root of
/// the distance from the critical point, where they become one).
pub(crate) struct Line {
    /// The temperature that belongs to 0; `None`: the temperature itself.
    top: Option<f64>,
    from: f64,
    to: f64,
    p: Curve,
    /// Density (of vapour its logarithm), heat, entropy; the denser phase first.
    rho: [Curve; 2],
    u: [Curve; 2],
    s: [Curve; 2],
    thin: bool,
}

impl Line {
    pub fn new(pairs: &[Pair], top: Option<f64>, thin: bool) -> Self {
        let key = |t: f64| top.map_or(t, |c| -(1.0 - t / c).max(0.0).sqrt());
        let mut own: Vec<Pair> = pairs.to_vec();
        own.sort_by(|a, b| a.t.total_cmp(&b.t));
        let line = |f: &dyn Fn(&Pair) -> f64| Curve::new(own.iter().map(|x| (key(x.t), f(x))));
        // The pressure over melt or solid falls like exp(-1/T).
        let ln = |x: f64| x.max(1e-290).ln();
        Self {
            top,
            from: own[0].t,
            to: own[own.len() - 1].t,
            p: Curve::new(own.iter().map(|x| {
                if thin {
                    (-1.0 / x.t, ln(x.p))
                } else {
                    (x.t, x.p)
                }
            })),
            rho: [
                line(&|x| x.rho[0]),
                line(&|x| if thin { ln(x.rho[1]) } else { x.rho[1] }),
            ],
            u: [0, 1].map(|k| line(&|x: &Pair| x.u[k])),
            s: [0, 1].map(|k| line(&|x: &Pair| x.s[k])),
            thin,
        }
    }

    fn pair(&self, t: f64) -> Pair {
        let k = self.top.map_or(t, |c| -(1.0 - t / c).max(0.0).sqrt());
        Pair {
            t,
            p: if self.thin {
                self.p.at(-1.0 / t).exp()
            } else {
                self.p.at(t)
            },
            rho: [
                self.rho[0].at(k),
                if self.thin {
                    self.rho[1].at(k).exp()
                } else {
                    self.rho[1].at(k)
                },
            ],
            u: [0, 1].map(|i| self.u[i].at(k)),
            s: [0, 1].map(|i| self.s[i].at(k)),
        }
    }

    /// How much of it is the second phase.
    fn share(&self, x: &Pair, rho: f64) -> f64 {
        let [a, b] = x.rho.map(f64::recip);
        if b.is_finite() && b > a {
            (1.0 / rho - a) / (b - a)
        } else {
            0.0
        }
    }

    fn heat(&self, rho: f64, t: f64) -> f64 {
        let x = self.pair(t);
        let y = self.share(&x, rho);
        x.u[0] + (x.u[1] - x.u[0]) * y
    }

    /// The mixture at a density and a temperature. Both phases are in balance at all times,
    /// so its sound is slow: c^2 = T (dP/dT)^2 / (rho^2 c_v).
    pub fn mixture(&self, rho: f64, t: f64) -> State {
        let x = self.pair(t);
        let y = self.share(&x, rho).clamp(0.0, 1.0);
        let d = 1e-4 * t;
        // Not beyond where the mixture ends.
        let (a, b) = if t - d > self.from {
            (t - d, t)
        } else {
            (t, t + d)
        };
        let steep = (self.pair(b).p - self.pair(a).p) / (b - a);
        let hold = (self.heat(rho, b) - self.heat(rho, a)) / (b - a);
        State {
            u: x.u[0] + (x.u[1] - x.u[0]) * y,
            t,
            p: x.p,
            c: (t / hold.max(1.0)).sqrt() * steep / rho,
            s: x.s[0] + (x.s[1] - x.s[0]) * y,
            v: if self.thin { y } else { 0.0 },
        }
    }

    /// The temperature at which one phase has this density.
    pub fn when(&self, k: usize, rho: f64) -> f64 {
        zero(self.from, self.to, |t| self.pair(t).rho[k] - rho)
    }

    /// The mixture that has this heat.
    fn warm(&self, rho: f64, u: f64, from: f64, to: f64) -> State {
        self.mixture(rho, zero(from, to, |t| self.heat(rho, t) - u))
    }
}

/// How a stretch of a column is filled.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Fill {
    /// Between two temperatures of a mixture.
    Mix(Rc<Line>, f64, f64),
    /// Solid, melt and vapour at once: neither temperature nor pressure change.
    Triple(State, State),
    One(Profile),
}

/// What a column goes through between solid and melt when nothing presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Thinner than the melt: solid and vapour, all three, melt and vapour, one phase.
    Thin,
    /// Water only, for ice swims: between the ice and the water. Pressed ice, then as before.
    Pressed,
    /// Between the melt and the solid: solid and vapour, all three, solid and melt, melt.
    Slush,
    /// Denser: solid and vapour (if there is any), solid, solid and melt, melt.
    Solid,
}

/// A column: its heat at the bottom, the three marks and the top, what fills the stretches,
/// and where it begins to melt and has melted.
pub struct Column {
    pub rho: f64,
    pub side: Side,
    /// Whether what is hotter than all marks counts as vapour.
    pub(crate) gas: bool,
    /// How the coldest heat grows with the density.
    pub(crate) grows: f64,
    /// The heat up to which the rows of the first stretch go, if that is beyond its mark.
    pub(crate) frost: Option<(Rc<Line>, f64)>,
    pub marks: [f64; 5],
    pub(crate) fill: [Fill; 4],
    pub melts: [f64; 2],
}

/// A material as its source has it.
pub struct Fine {
    source: Source,
    /// Vapour over solid, vapour over melt, melting solid.
    frost: Rc<Line>,
    boil: Rc<Line>,
    melt: Rc<Line>,
    /// Where solid, melt and vapour live side by side.
    pub triple: Pair,
    pub triple_gas: f64,
    pub critical: Pair,
    /// Density of the cold solid.
    pub rho0: f64,
    /// Heat above the bottom or the last mark up to which a column goes.
    top: f64,
}

/// The coldest that the tables know, in kelvin.
const COLD: f64 = 1.0;

impl Fine {
    pub fn new(source: Source, top: f64) -> Self {
        let first = source.melt[0];
        let t = first.t;
        let critical = source.boil[0];
        let over: Vec<Pair> = source
            .boil
            .iter()
            .filter(|b| b.t >= t - 1e-3)
            .copied()
            .collect();
        let last = over[over.len() - 1];
        let triple = Pair {
            t,
            p: last.p,
            rho: first.rho,
            u: first.u,
            s: first.s,
        };
        // Below that the solid gives off vapour. Where the source stops, nothing is left of
        // it, and the solid is where the pressure is 0.
        let mut under = vec![Pair {
            rho: [first.rho[0], last.rho[1]],
            u: [first.u[0], last.u[1]],
            s: [first.s[0], last.s[1]],
            ..triple
        }];
        under.extend(source.boil.iter().filter(|b| b.t < t - 1.0).map(|b| {
            // Far below, the source has lost the vapour's heat; there is none of it.
            let mut b = *b;
            if b.rho[1] < 1e-40 {
                b.rho[1] = 0.0;
                b.u[1] = last.u[1];
                b.s[1] = last.s[1];
            }
            b
        }));
        let end = under[under.len() - 1];
        for (j, &t) in source.t.iter().enumerate().rev() {
            if t >= end.t - 1.0 {
                continue;
            }
            let at = |i: usize| source.index(j, i);
            let Some(i) = (1..source.rho.len() - 1)
                .rev()
                .find(|&i| source.p[at(i)] <= 0.0 && source.p[at(i + 1)] > 0.0)
            else {
                continue;
            };
            let f = source.p[at(i)] / (source.p[at(i)] - source.p[at(i + 1)]);
            let of = |x: &[f64]| x[at(i)] + (x[at(i + 1)] - x[at(i)]) * f;
            under.push(Pair {
                t,
                p: 0.0,
                rho: [source.rho[i] + (source.rho[i + 1] - source.rho[i]) * f, 0.0],
                u: [of(&source.u), last.u[1]],
                s: [of(&source.s), last.s[1]],
            });
        }
        let rho0 = under[under.len() - 1].rho[0];
        let mut fused = source.melt.clone();
        fused[0].p = last.p;
        Self {
            frost: Rc::new(Line::new(&under, None, true)),
            boil: Rc::new(Line::new(&over, Some(critical.t), true)),
            melt: Rc::new(Line::new(&fused, None, false)),
            triple,
            triple_gas: last.rho[1],
            critical,
            rho0,
            top,
            source,
        }
    }

    /// The temperature at which the last vapour, or the last drop, is gone.
    fn dry(&self, rho: f64) -> f64 {
        let k = usize::from(rho < self.critical.rho[0]);
        self.boil.when(k, rho)
    }

    /// One phase of the source along the temperature, between two of its rows of densities.
    fn one(&self, rho: f64, phase: Phase, from: f64, to: f64) -> Vec<State> {
        let s = &self.source;
        let i = s
            .rho
            .partition_point(|r| *r <= rho)
            .clamp(1, s.rho.len() - 1)
            - 1;
        let f = (rho - s.rho[i]) / (s.rho[i + 1] - s.rho[i]);
        // Thin gas: the pressure goes with the density, the entropy with its logarithm.
        let g = (rho / s.rho[i]).ln() / (s.rho[i + 1] / s.rho[i]).ln();
        // Cold heat bends most; what lies above it is nearly straight.
        let cold = self.cold(rho).u - (s.u[i] + (s.u[i + 1] - s.u[i]) * g);
        let mut all = vec![];
        for (j, &t) in s.t.iter().enumerate() {
            let (a, b) = (s.index(j, i), s.index(j, i + 1));
            if t <= from * 1.0005 || t >= to * 0.9995 {
                continue;
            }
            if s.phase[a] != phase || s.phase[b] != phase || s.p[a] < 0.0 || s.p[b] < 0.0 {
                continue;
            }
            let of = |x: &[f64], f: f64| x[a] + (x[b] - x[a]) * f;
            all.push(State {
                u: of(&s.u, g) + cold,
                t,
                p: of(&s.p, f),
                c: of(&s.c, g),
                s: of(&s.s, g),
                v: 0.0,
            });
        }
        all
    }

    /// The solid as cold as the source knows it, pressed together.
    fn cold(&self, rho: f64) -> State {
        let s = &self.source;
        let i = s
            .rho
            .partition_point(|r| *r <= rho)
            .clamp(1, s.rho.len() - 1)
            - 1;
        let f = (rho - s.rho[i]) / (s.rho[i + 1] - s.rho[i]);
        let of = |x: &[f64]| x[i] + (x[i + 1] - x[i]) * f;
        // du/drho = P/rho^2 at both ends.
        let wide = s.rho[i + 1] - s.rho[i];
        let [a, b] = [i, i + 1].map(|k| s.p[k].max(0.0) / (s.rho[k] * s.rho[k]) * wide);
        let g = 1.0 - f;
        let u = if s.p[i] > 0.0 {
            (s.u[i] * (1.0 + 2.0 * f) + a * f) * g * g
                + (s.u[i + 1] * (1.0 + 2.0 * g) - b * g) * f * f
        } else {
            of(&s.u)
        };
        State {
            u,
            t: s.t[0],
            p: of(&s.p).max(0.0),
            c: of(&s.c),
            s: of(&s.s),
            v: 0.0,
        }
    }

    /// One phase between two states at its ends that the lists give. They do not say how fast
    /// sound is, so that is carried on from within.
    fn between(&self, phase: Phase, rho: f64, a: State, b: Option<State>) -> Fill {
        let mut own = self.one(rho, phase, a.t, b.map_or(f64::INFINITY, |b| b.t));
        own.retain(|s| s.u > a.u && b.is_none_or(|b| s.u < b.u));
        let on = |x: State, p: Option<&State>, q: Option<&State>| {
            let c = match (p, q) {
                (Some(p), Some(q)) if q.u != p.u => {
                    let c = p.c + (q.c - p.c) * (x.u - p.u) / (q.u - p.u);
                    c.clamp(0.5 * p.c, 2.0 * p.c)
                }
                (Some(p), _) => p.c,
                _ => x.c,
            };
            State { c, ..x }
        };
        let first = on(a, own.first(), own.get(1));
        let end = b.map(|b| on(b, own.last(), own.iter().rev().nth(1)));
        let all: Vec<State> = std::iter::once(first).chain(own).chain(end).collect();
        Fill::One(Profile::new(&all))
    }

    pub fn column(&self, rho: f64) -> Column {
        let side = if rho < self.triple.rho[1] {
            Side::Thin
        } else if rho < self.triple.rho[0] {
            Side::Slush
        } else {
            Side::Solid
        };
        self.make(rho, side)
    }

    fn make(&self, rho: f64, side: Side) -> Column {
        let (frost, boil, melt) = (&self.frost, &self.boil, &self.melt);
        let t3 = self.triple.t;
        let gas = rho < self.critical.rho[0];
        let grows = if rho > self.rho0 {
            self.cold(rho).p / (rho * rho)
        } else {
            0.0
        };
        let edge = |s: State| State { c: 0.0, ..s };
        // The state at the end of the melting.
        let molten = |rho: f64| {
            let t = melt.when(1, rho);
            let x = melt.pair(t);
            State {
                u: x.u[1],
                t,
                p: x.p,
                s: x.s[1],
                ..State::default()
            }
        };
        let hot = |from: State| {
            let fill = self.between(Phase::Fluid, rho, from, None);
            let Fill::One(p) = &fill else { unreachable!() };
            let end = p.u[p.u.len() - 1];
            assert!(
                end > from.u + self.top,
                "{rho}: the source ends at {end:.3e} J/kg"
            );
            fill
        };
        if side != Side::Solid {
            // Solid and vapour; all three; melt and vapour, or solid and melt; one.
            let cold = frost.mixture(rho, COLD);
            let begins = frost.mixture(rho, t3);
            let (all, second, third, melted);
            if side == Side::Thin {
                all = boil.mixture(rho, t3);
                let t = self.dry(rho);
                third = boil.mixture(rho, t);
                second = Fill::Mix(Rc::clone(boil), t3, t);
                melted = all.u;
            } else {
                all = melt.mixture(rho, t3);
                third = molten(rho);
                second = Fill::Mix(Rc::clone(melt), t3, third.t);
                melted = third.u;
            }
            Column {
                rho,
                side,
                gas,
                grows,
                frost: None,
                marks: [cold.u, begins.u, all.u, third.u, third.u + self.top],
                fill: [
                    Fill::Mix(Rc::clone(frost), COLD, t3),
                    Fill::Triple(edge(begins), edge(State { p: begins.p, ..all })),
                    second,
                    hot(third),
                ],
                melts: [begins.u, melted],
            }
        } else {
            // Solid and vapour, if there is any; solid; solid and melt; melt.
            let (first, second);
            if rho < self.rho0 {
                let t = frost.when(0, rho);
                second = frost.mixture(rho, t);
                first = Fill::Mix(Rc::clone(frost), COLD, t);
            } else {
                let cold = self.cold(rho);
                second = cold;
                first = Fill::Triple(cold, cold);
            }
            let bottom = match &first {
                Fill::Mix(..) => frost.mixture(rho, COLD).u,
                _ => second.u,
            };
            let begins = melt.mixture(rho, melt.when(0, rho));
            let all = molten(rho);
            Column {
                rho,
                side,
                gas,
                grows,
                frost: Some((Rc::clone(frost), self.triple.u[0])),
                marks: [bottom, second.u, begins.u, all.u, all.u + self.top],
                fill: [
                    first,
                    self.between(Phase::Solid, rho, second, Some(begins)),
                    Fill::Mix(Rc::clone(melt), begins.t, all.t),
                    hot(all),
                ],
                melts: [begins.u, all.u],
            }
        }
    }
}

impl Column {
    /// The state in a stretch, at a share of the way up in it.
    pub fn state(&self, stretch: usize, way: f64) -> State {
        if let (0, Some((line, to))) = (stretch, &self.frost) {
            let thin = 0.9 * self.rho.min(line.pair(COLD).rho[0]);
            let s = if way <= 0.0 {
                line.mixture(thin, COLD)
            } else {
                line.warm(thin, to * way, COLD, line.to)
            };
            return State {
                c: s.c.max(1.0),
                ..s
            };
        }
        let (a, b) = (self.marks[stretch], self.marks[stretch + 1]);
        let u = a + (b - a) * way;
        let s = match &self.fill[stretch] {
            Fill::Mix(line, from, to) => {
                if way <= 0.0 {
                    line.mixture(self.rho, *from)
                } else if way >= 1.0 {
                    line.mixture(self.rho, *to)
                } else {
                    line.warm(self.rho, u, *from, *to)
                }
            }
            Fill::Triple(a, b) => State {
                u,
                s: a.s + (b.s - a.s) * way,
                v: a.v + (b.v - a.v) * way,
                ..*a
            },
            Fill::One(p) => p.at(u, f64::from(u8::from(stretch == 3 && self.gas))),
        };
        State {
            p: s.p.max(0.0),
            c: s.c.max(1.0),
            ..s
        }
    }

    /// The state at a heat, and the share of melt in what is not vapour.
    pub fn at(&self, u: f64) -> (State, f64) {
        let m = self.marks;
        let u = u.clamp(m[0], m[4]);
        let k = (1..4).rev().find(|k| u >= m[*k]).unwrap_or(0);
        let wide = m[k + 1] - m[k];
        let way = if wide > 0.0 { (u - m[k]) / wide } else { 0.0 };
        let [a, b] = self.melts;
        let melt = ((u - a) / (b - a).max(1.0)).clamp(0.0, 1.0);
        (self.state(k, way), melt)
    }
}

/// What a table is made from.
pub trait Exact {
    fn column_as(&self, rho: f64, side: Side) -> Column;
    /// The densities of the table's columns.
    fn columns(&self, cut: &Cut) -> Vec<(f64, Side)>;
    fn about(&self) -> About;
}

/// Densities that matter, and the sound in the cold solid.
#[derive(Clone, Copy, Debug)]
pub struct About {
    /// Below `liquid` the third stretch is melt and vapour. Then the cold solid with nothing
    /// pressing, and the critical point.
    pub liquid: f64,
    pub rest: f64,
    /// Density and heat of the solid that melts with nothing pressing.
    pub solid: f64,
    pub melts: f64,
    /// Below it there is vapour beside the solid at all temperatures.
    pub frost: f64,
    pub critical: f64,
    pub sound: f64,
}

/// How a table is cut.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    /// The thinnest and the densest.
    pub thin: f64,
    pub dense: f64,
    /// Rows in the four stretches.
    pub rows: [usize; 4],
    /// Heat of the first octave above the last mark, and rows in an octave.
    pub first: f64,
    pub octave: usize,
    /// The same for the stretch below: how many octaves it has, and rows in each.
    pub bend: u32,
    /// Columns in a factor e of density: for thin matter, between thin and dense, around the
    /// density of the cold solid, and far above it.
    pub fine: [f64; 4],
}

impl Cut {
    pub fn aneos() -> Self {
        Self {
            thin: 1e-3,
            dense: 26_000.0,
            rows: [6, 9, 16, 20],
            first: 1e6,
            octave: 2,
            bend: 4,
            fine: [2.5, 8.0, 40.0, 17.0],
        }
    }

    pub fn aqua() -> Self {
        Self {
            thin: 1e-3,
            dense: 10_000.0,
            rows: [6, 9, 16, 27],
            first: 3.5e5,
            octave: 3,
            bend: 4,
            fine: [2.5, 8.0, 40.0, 17.0],
        }
    }

    /// Heat above the last mark up to which a column goes.
    pub fn top(&self) -> f64 {
        self.first * ((1u64 << (self.rows[3] / self.octave)) - 1) as f64
    }
}

/// Densities one after the other, `a` to `b` of them in a factor e, evenly changing.
pub(crate) struct Steps(pub Vec<f64>);

impl Steps {
    pub fn to(mut self, to: f64, a: f64, b: f64) -> Self {
        let from = self.0[self.0.len() - 1];
        let long = (to / from).ln();
        let many = (long * 0.5 * (a + b)).ceil().max(1.0);
        for k in 1..=many as usize {
            let x = k as f64 / many;
            let y = if (a - b).abs() < 1e-9 {
                x
            } else {
                // x = (a y + (b - a) y^2 / 2) / ((a + b) / 2)
                let c = -x * 0.5 * (a + b);
                (-a + (a * a - 2.0 * (b - a) * c).sqrt()) / (b - a)
            };
            self.0.push(if k as f64 == many {
                to
            } else {
                from * (long * y).exp()
            });
        }
        self
    }

    pub fn part(&self, side: Side, from: f64, to: f64) -> impl Iterator<Item = (f64, Side)> + '_ {
        let own = self.0.iter().filter(move |r| **r >= from && **r <= to);
        own.map(move |r| (*r, side))
    }
}

impl Exact for Fine {
    fn column_as(&self, rho: f64, side: Side) -> Column {
        if side == Side::Thin && rho >= self.triple.rho[1] {
            // Where one side ends, the next begins, so that nothing jumps there.
            let own = self.make(rho, Side::Slush);
            return Column { side, ..own };
        }
        self.make(rho, side)
    }

    fn columns(&self, cut: &Cut) -> Vec<(f64, Side)> {
        let (l, s, r0) = (self.triple.rho[1], self.triple.rho[0], self.rho0);
        let gas = self.critical.rho[0];
        let [thin, middle, near, far] = cut.fine;
        let all = Steps(vec![cut.thin])
            .to(gas * 0.05, thin, thin)
            .to(gas, thin, middle)
            .to(l, middle, near)
            .to(s, near, near)
            .to(r0, near, near)
            .to(r0 * 1.8, near, near)
            .to(cut.dense, near, far);
        // What the solid has for heat falls fast where it gets cold.
        let mut all = all;
        all.0
            .extend([350.0, 120.0].map(|t| self.frost.pair(t).rho[0]));
        all.0.sort_by(f64::total_cmp);
        // The two ends of the melting count for both sides.
        all.part(Side::Thin, 0.0, l)
            .chain(all.part(Side::Slush, l, s))
            .chain(all.part(Side::Solid, s, f64::INFINITY))
            .collect()
    }

    fn about(&self) -> About {
        let c = self.column(self.rho0 * 1.0001);
        About {
            liquid: self.triple.rho[1],
            frost: self.triple.rho[1],
            solid: self.triple.rho[0],
            melts: self.triple.u[0],
            rest: self.rho0,
            critical: self.critical.rho[0],
            sound: c.state(1, 0.0).c,
        }
    }
}

/// The table of a material.
pub fn table(m: &impl Exact, cut: &Cut, kind: Kind) -> Matter {
    let own = m.columns(cut);
    let columns: Vec<Column> = own.iter().map(|(r, s)| m.column_as(*r, *s)).collect();
    let about = m.about();
    let top = cut.top();
    let per = cut.rows[2] / cut.bend as usize;
    let fall = f64::from((1u32 << cut.bend) - 1);
    let way = |stretch: usize, k: usize| -> f64 {
        let n = cut.rows[stretch];
        if k == n {
            return 1.0;
        }
        let octave = |k: usize, per: usize| {
            (1u64 << (k / per)) as f64 * (1.0 + (k % per) as f64 / per as f64) - 1.0
        };
        match stretch {
            3 => cut.first * octave(k, cut.octave) / top,
            2 => octave(k, per) / fall,
            _ => (k as f64 / n as f64).powi(4),
        }
    };
    let mut nodes = vec![];
    let mut entropy = vec![];
    for c in &columns {
        for (stretch, &many) in cut.rows.iter().enumerate() {
            for k in 0..=many {
                let s = c.state(stretch, way(stretch, k));
                let root = match stretch {
                    0 | 2 => c.side == Side::Thin,
                    _ => false,
                };
                let p = if root {
                    s.p.powf(0.125)
                } else {
                    s.p - c.grows * c.rho * c.rho
                };
                nodes.push([p as f32, s.c as f32, s.t as f32, s.v as f32]);
                entropy.push(s.s as f32);
            }
        }
    }
    let heads: Vec<[f32; 8]> = columns
        .iter()
        .map(|c| {
            let k = c.marks;
            let [a, b, d] = [k[1], k[2], k[3]].map(|x| x - k[0]);
            let [e, f] = c.melts.map(|x| x - k[0]);
            [c.rho, k[0], c.grows, a, b, d, e, f].map(|x| x as f32)
        })
        .collect();
    Matter::put_together(
        kind,
        &heads,
        cut.rows,
        [about.rest, about.sound, about.frost, top].map(|x| x as f32),
        [about.liquid, about.critical, about.solid, about.melts].map(|x| x as f32),
        [cut.first as f32, cut.octave as f32, fall as f32, per as f32],
        nodes,
        entropy,
    )
}
