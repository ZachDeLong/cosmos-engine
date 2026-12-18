//! Operator-sequence integrators for massless ring tracers in the planet
//! frame, in extended phase space (time is advanced by drifts only).
//!
//! H = A + εB with A = Kepler about the planet (plus ∂/∂t) and εB the moon's
//! direct and indirect potential, evaluated at the current time. Every
//! scheme here is a sequence of exact sub-flows:
//!
//! * `D(f)`: exact Kepler drift by f·dt (cosmos_reference::kepler::kepler_drift),
//!   time += f·dt.
//! * `K(f)`: kick v += a_pert(r, t)·f·dt with the moon at the current time.
//!
//! The kick expression is copied operation for operation from
//! `cosmos_reference::wh::WhTracers::eval_perturbation`, so the KDK replica
//! reproduces the incumbent integrator bit for bit (checked in `smoke`).

use cosmos_core::Vec3;
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::wh::TwoBody;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// Kepler drift by this fraction of dt.
    D(f64),
    /// Perturbation kick by this fraction of dt.
    K(f64),
}

/// Merge adjacent operators of the same kind and drop zero ones. This is the
/// sequence an optimised implementation would execute.
pub fn merged(seq: &[Op]) -> Vec<Op> {
    let mut out: Vec<Op> = Vec::new();
    for &op in seq {
        match (out.last_mut(), op) {
            (Some(Op::D(a)), Op::D(b)) => *a += b,
            (Some(Op::K(a)), Op::K(b)) => *a += b,
            _ => out.push(op),
        }
        // Drop an exactly cancelled operator, then retry merging.
        if let Some(Op::D(x) | Op::K(x)) = out.last()
            && x.abs() < 1e-14
        {
            out.pop();
            if out.len() >= 2 {
                let n = out.len();
                match (out[n - 2], out[n - 1]) {
                    (Op::D(a), Op::D(b)) => {
                        out.truncate(n - 2);
                        out.push(Op::D(a + b));
                    }
                    (Op::K(a), Op::K(b)) => {
                        out.truncate(n - 2);
                        out.push(Op::K(a + b));
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

pub fn inverse(seq: &[Op]) -> Vec<Op> {
    seq.iter()
        .rev()
        .map(|op| match *op {
            Op::D(f) => Op::D(-f),
            Op::K(f) => Op::K(-f),
        })
        .collect()
}

/// (drifts, kicks) in a sequence after merging.
pub fn op_counts(seq: &[Op]) -> (usize, usize) {
    let m = merged(seq);
    (
        m.iter().filter(|o| matches!(o, Op::D(_))).count(),
        m.iter().filter(|o| matches!(o, Op::K(_))).count(),
    )
}

// ------------------------------------------------------------------ schemes

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scheme {
    /// Kick–drift–kick, the incumbent (cosmos-reference WH and the GPU kernel).
    Kdk,
    /// Drift–kick–drift: the same map up to conjugation by a half step.
    Dkd,
    /// Laskar & Robutel SABA_n: kicks at Gauss–Legendre nodes, error
    /// O(ε dt^{2n} + ε² dt²).
    Saba(usize),
}

impl Scheme {
    pub fn step(self) -> Vec<Op> {
        match self {
            Scheme::Kdk => vec![Op::K(0.5), Op::D(1.0), Op::K(0.5)],
            Scheme::Dkd => vec![Op::D(0.5), Op::K(1.0), Op::D(0.5)],
            Scheme::Saba(n) => {
                let (x, w) = gauss_legendre(n);
                let mut seq = Vec::new();
                let mut last = 0.0;
                for i in 0..n {
                    seq.push(Op::D(x[i] - last));
                    seq.push(Op::K(w[i]));
                    last = x[i];
                }
                seq.push(Op::D(1.0 - last));
                seq
            }
        }
    }

    /// Steady-state (drifts, kicks) per step when consecutive steps merge.
    pub fn per_step(self) -> (usize, usize) {
        match self {
            Scheme::Kdk | Scheme::Dkd => (1, 1),
            Scheme::Saba(n) => (n, n),
        }
    }
}

/// Gauss–Legendre nodes on [0, 1] and weights summing to 1.
pub fn gauss_legendre(n: usize) -> (Vec<f64>, Vec<f64>) {
    let (x, w): (Vec<f64>, Vec<f64>) = match n {
        1 => (vec![0.0], vec![2.0]),
        2 => {
            let a = 1.0 / 3f64.sqrt();
            (vec![-a, a], vec![1.0, 1.0])
        }
        3 => {
            let a = (3.0f64 / 5.0).sqrt();
            (vec![-a, 0.0, a], vec![5.0 / 9.0, 8.0 / 9.0, 5.0 / 9.0])
        }
        4 => {
            let s = (6.0f64 / 5.0).sqrt();
            let a = ((3.0 - 2.0 * s) / 7.0).sqrt();
            let b = ((3.0 + 2.0 * s) / 7.0).sqrt();
            let wa = (18.0 + 30f64.sqrt()) / 36.0;
            let wb = (18.0 - 30f64.sqrt()) / 36.0;
            (vec![-b, -a, a, b], vec![wb, wa, wa, wb])
        }
        _ => panic!("SABA{n} not implemented"),
    };
    (
        x.iter().map(|v| 0.5 * (v + 1.0)).collect(),
        w.iter().map(|v| 0.5 * v).collect(),
    )
}

// --------------------------------------------------------------- correctors

// Wisdom, Holman & Touma (1996) corrector coefficients as used by REBOUND
// WHFast (src/integrator_whfast.c, GPL-3.0, Rein & Tamayo 2015); numbers only.
const CA: [f64; 9] = [
    0.0,
    0.41833001326703777398908601289259374469640768464934,
    0.83666002653407554797817202578518748939281536929867,
    1.2549900398011133219672580386777812340892230539480,
    1.6733200530681510959563440515703749787856307385973,
    2.0916500663351888699454300644629687234820384232467,
    2.5099800796022266439345160773555624681784461078960,
    2.9283100928692644179236020902481562128748537925454,
    3.3466401061363021919126881031407499575712614771947,
];
const B31: f64 = -0.024900596027799867499350357910273437184309981229127;
const B51: f64 = -0.0083001986759332891664501193034244790614366604097090;
const B52: f64 = 0.041500993379666445832250596517122395307183302048545;
const B71: f64 = 0.0024926811426922105779030593952776964450539008582219;
const B72: f64 = -0.018270923246702131478062356884535264841652263842597;
const B73: f64 = 0.053964399093127498721765893493510877532452806339655;
const B111: f64 = 0.00020361579647854651301632818774633716473696537436847;
const B112: f64 = -0.0023487215292295354188307328851055489876255097419754;
const B113: f64 = 0.012309078592019946317544564763237909911330686448336;
const B114: f64 = -0.038121613681288650508647613260247372125243616270670;
const B115: f64 = 0.072593394748842738674253180742744961827622366521517;

/// Z(a, b) = D(a) K(−b) D(−2a) K(b) D(a), fractions of dt.
fn z(a: f64, b: f64) -> [Op; 5] {
    [Op::D(a), Op::K(-b), Op::D(-2.0 * a), Op::K(b), Op::D(a)]
}

/// Corrector sequence for a DKD kernel. `inv = +1` maps real → mapping
/// coordinates (applied to the initial state), `inv = −1` maps mapping →
/// real (applied to a copy at output). Unmerged.
pub fn corrector(order: u32, inv: f64) -> Vec<Op> {
    let pairs: Vec<(usize, f64)> = match order {
        3 => vec![(1, B31)],
        5 => vec![(2, B51), (1, B52)],
        7 => vec![(3, B71), (2, B72), (1, B73)],
        11 => vec![(5, B111), (4, B112), (3, B113), (2, B114), (1, B115)],
        _ => panic!("corrector order {order}"),
    };
    let mut seq = Vec::new();
    if order == 3 {
        seq.extend(z(CA[1], -inv * B31));
        seq.extend(z(-CA[1], inv * B31));
        return seq;
    }
    // Outer to inner with negative a, then inner to outer with positive a.
    for &(k, b) in &pairs {
        seq.extend(z(-CA[k], -inv * b));
    }
    for &(k, b) in pairs.iter().rev() {
        seq.extend(z(CA[k], inv * b));
    }
    seq
}

// ---------------------------------------------------------------- ensemble

#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    /// Tracer-drifts and tracer-kicks actually executed (unmerged).
    pub drifts: u64,
    pub kicks: u64,
    pub newton: u64,
    pub failures: u64,
}

#[derive(Clone)]
pub struct Ens {
    pub gm_c: f64,
    pub moon: Option<TwoBody>,
    pub r: Vec<Vec3>,
    pub v: Vec<Vec3>,
    pub dt: f64,
    /// Integer step index and the grid offset (fractions of dt). Time is
    /// (k + base + off)·dt; with base = off = 0 this is exactly k·dt, as in
    /// WhTracers.
    pub k: i64,
    pub base: f64,
    pub off: f64,
    pub counts: Counts,
}

impl Ens {
    pub fn new(gm_c: f64, moon: Option<TwoBody>, r: Vec<Vec3>, v: Vec<Vec3>, dt: f64) -> Self {
        Self {
            gm_c,
            moon,
            r,
            v,
            dt,
            k: 0,
            base: 0.0,
            off: 0.0,
            counts: Counts::default(),
        }
    }

    pub fn time(&self) -> f64 {
        (self.k as f64 + self.base + self.off) * self.dt
    }

    pub fn apply(&mut self, op: Op) {
        match op {
            Op::D(f) => {
                let tau = f * self.dt;
                for i in 0..self.r.len() {
                    match kepler_drift(self.gm_c, self.r[i], self.v[i], tau) {
                        Ok((r, v, it)) => {
                            self.r[i] = r;
                            self.v[i] = v;
                            self.counts.newton += it as u64;
                        }
                        Err(_) => {
                            self.counts.failures += 1;
                            self.r[i] = Vec3::new(f64::NAN, f64::NAN, f64::NAN);
                            self.v[i] = self.r[i];
                        }
                    }
                }
                self.counts.drifts += self.r.len() as u64;
                self.off += f;
            }
            Op::K(f) => {
                if let Some(p) = self.moon {
                    let h = f * self.dt;
                    let rs = p.relative(self.time()).expect("moon orbit is bound");
                    let gm = p.gm_secondary;
                    let rs3 = rs.norm2() * rs.norm();
                    let indirect = rs * (gm / rs3);
                    for (v, &r) in self.v.iter_mut().zip(&self.r) {
                        let d = rs - r;
                        let d2 = d.norm2();
                        let a = d * (gm / (d2 * d2.sqrt())) - indirect;
                        *v += a * h;
                    }
                }
                self.counts.kicks += self.r.len() as u64;
            }
        }
    }

    /// Apply a sequence whose drifts sum to zero (a corrector); the time
    /// offset is restored exactly afterwards.
    pub fn apply_closed(&mut self, seq: &[Op]) {
        let off = self.off;
        for &op in seq {
            self.apply(op);
        }
        assert!((self.off - off).abs() < 1e-12, "sequence is not closed");
        self.off = off;
    }

    /// One step of `scheme`; snaps the clock to the next integer step.
    pub fn step(&mut self, seq: &[Op]) {
        for &op in seq {
            self.apply(op);
        }
        assert!((self.off - 1.0).abs() < 1e-12, "step does not advance by dt");
        self.k += 1;
        self.off = 0.0;
    }

    /// Instantaneous moon-mass edit at the current time: both bodies keep
    /// their positions and velocities (TwoBody::with_secondary_gm).
    pub fn edit_moon(&mut self, gm: f64) {
        let t = self.time();
        self.moon = Some(
            self.moon
                .expect("moon")
                .with_secondary_gm(t, gm)
                .expect("bound"),
        );
    }
}

// --------------------------------------------------------- restricted RK4

/// Classical RK4 on the planet-centred restricted problem
/// r'' = −μ r/|r|³ + a_pert(r, t), moon from the exact two-body solution.
/// Independent of the Kepler/kick split; used for the long-horizon
/// reference where the full-state reference integrator is too slow.
pub fn rk4_restricted(
    gm_c: f64,
    moon: Option<TwoBody>,
    r: &mut [Vec3],
    v: &mut [Vec3],
    t0: f64,
    dt: f64,
    steps: u64,
) {
    let acc = |x: Vec3, rs: Option<(Vec3, Vec3, f64)>| -> Vec3 {
        let r2 = x.norm2();
        let mut a = x * (-gm_c / (r2 * r2.sqrt()));
        if let Some((rs, ind, gm)) = rs {
            let d = rs - x;
            let d2 = d.norm2();
            a += d * (gm / (d2 * d2.sqrt())) - ind;
        }
        a
    };
    let moon_at = |t: f64| -> Option<(Vec3, Vec3, f64)> {
        moon.map(|p| {
            let rs = p.relative(t).expect("bound");
            let gm = p.gm_secondary;
            (rs, rs * (gm / (rs.norm2() * rs.norm())), gm)
        })
    };
    for s in 0..steps {
        let t = t0 + s as f64 * dt;
        let (m0, m1, m2) = (moon_at(t), moon_at(t + 0.5 * dt), moon_at(t + dt));
        for i in 0..r.len() {
            let (x, u) = (r[i], v[i]);
            let k1x = u;
            let k1v = acc(x, m0);
            let k2x = u + k1v * (0.5 * dt);
            let k2v = acc(x + k1x * (0.5 * dt), m1);
            let k3x = u + k2v * (0.5 * dt);
            let k3v = acc(x + k2x * (0.5 * dt), m1);
            let k4x = u + k3v * dt;
            let k4v = acc(x + k3x * dt, m2);
            r[i] = x + (k1x + k2x * 2.0 + k3x * 2.0 + k4x) * (dt / 6.0);
            v[i] = u + (k1v + k2v * 2.0 + k3v * 2.0 + k4v) * (dt / 6.0);
        }
    }
}
