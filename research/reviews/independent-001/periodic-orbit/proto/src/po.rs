//! Nonlinear periodic orbits and their Floquet neighbourhoods, tabulated
//! over guiding radius and mean synodic phase.
//!
//! Frame rotating with the moon, polar state s = (r, ψ, ṙ, w) with
//! ψ = θ − θ_moon and w the inertial angular rate. The system is autonomous.
//! For guiding radius ā the symmetric periodic orbit with mean rate Ω_c(ā)
//! is found by Newton iteration on the half-period perpendicular crossing.
//! Its monodromy matrix gives the free radial frequency ν and a periodic
//! complex mode shape p(ψ̄) with deviation = Re[z p], z = e·exp(−iM).
//!
//! Stored per radius: the periodic orbit MINUS the first-order forced
//! response (the sharp conjunction kick stays analytic; the difference is
//! smooth), and the mode shape minus the Kepler epicycle.

use crate::grid::lagrange;
use crate::integ::Moon;
use crate::model::{circ_rates, forced, response, Forcing};
use std::f64::consts::PI;

/// Phase samples of the periodic-orbit correction.
pub const NPSI: usize = 512;
/// Phase samples of the Floquet mode correction.
pub const NQ: usize = 128;
/// RK4 steps between periodic-orbit samples.
const SUB: usize = 8;
const QSTRIDE: usize = NPSI / NQ;
/// Values per radius: correction (x, y, ẋ, ẏ) at NPSI phases, then
/// Re Q and Im Q (4 each) at NQ phases.
pub const ROW: usize = NPSI * 4 + NQ * 8;

pub struct PoTable {
    pub mu: f64,
    pub a_lo: f64,
    pub da: f64,
    pub na: usize,
    pub ok: Vec<bool>,
    pub nu: Vec<f64>,
    pub tab: Vec<f64>,
    pub gen_secs: f64,
    pub n_fail: usize,
}

#[inline]
fn deriv(s: &[f64; 4], mu: f64, np: f64) -> [f64; 4] {
    let (r, v, w) = (s[0], s[2], s[3]);
    let (sn, c) = s[1].sin_cos();
    let (dx, dy) = (1.0 - r * c, -r * sn);
    let d2 = dx * dx + dy * dy;
    let d3 = d2 * d2.sqrt();
    let (ax, ay) = (dx / d3 - 1.0, dy / d3);
    let fr = ax * c + ay * sn;
    let ft = -ax * sn + ay * c;
    [v, w - np, r * w * w - 1.0 / (r * r) + mu * fr, (mu * ft - 2.0 * v * w) / r]
}

#[inline]
fn rk4_step(s: &mut [f64; 4], h: f64, mu: f64, np: f64) {
    let k1 = deriv(s, mu, np);
    let mut t = [0.0; 4];
    for i in 0..4 {
        t[i] = s[i] + 0.5 * h * k1[i];
    }
    let k2 = deriv(&t, mu, np);
    for i in 0..4 {
        t[i] = s[i] + 0.5 * h * k2[i];
    }
    let k3 = deriv(&t, mu, np);
    for i in 0..4 {
        t[i] = s[i] + h * k3[i];
    }
    let k4 = deriv(&t, mu, np);
    for i in 0..4 {
        s[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
    }
}

/// Jacobian of `deriv` with respect to the state.
#[inline]
fn jac(s: &[f64; 4], mu: f64) -> [[f64; 4]; 4] {
    let (r, v, w) = (s[0], s[2], s[3]);
    let (sn, c) = s[1].sin_cos();
    let (dx, dy) = (1.0 - r * c, -r * sn);
    let d2 = dx * dx + dy * dy;
    let d3 = d2 * d2.sqrt();
    let d5 = d3 * d2;
    let (ax, ay) = (dx / d3 - 1.0, dy / d3);
    let (fr, ft) = (ax * c + ay * sn, -ax * sn + ay * c);
    // G = ∂A/∂X = −I/d³ + 3 d dᵀ/d⁵.
    let (gxx, gxy, gyy) = (-1.0 / d3 + 3.0 * dx * dx / d5, 3.0 * dx * dy / d5, -1.0 / d3 + 3.0 * dy * dy / d5);
    // G r̂ and G θ̂ with r̂ = (c, s), θ̂ = (−s, c).
    let (grx, gry) = (gxx * c + gxy * sn, gxy * c + gyy * sn);
    let (gtx, gty) = (-gxx * sn + gxy * c, -gxy * sn + gyy * c);
    let fr_r = c * grx + sn * gry;
    let ft_r = -sn * grx + c * gry;
    let fr_p = r * (c * gtx + sn * gty) + ft;
    let ft_p = r * (-sn * gtx + c * gty) - fr;
    [
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
        [w * w + 2.0 / (r * r * r) + mu * fr_r, mu * fr_p, 0.0, 2.0 * r * w],
        [-(mu * ft - 2.0 * v * w) / (r * r) + mu * ft_r / r, mu * ft_p / r, -2.0 * w / r, -2.0 * v / r],
    ]
}

#[inline]
fn matmul(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut o = [[0.0; 4]; 4];
    for i in 0..4 {
        for k in 0..4 {
            let aik = a[i][k];
            for j in 0..4 {
                o[i][j] += aik * b[k][j];
            }
        }
    }
    o
}

/// RK4 step of the state and its tangent map together.
#[inline]
fn rk4_step_tan(s: &mut [f64; 4], ph: &mut [[f64; 4]; 4], h: f64, mu: f64, np: f64) {
    let add = |a: &[f64; 4], k: &[f64; 4], f: f64| -> [f64; 4] { [a[0] + f * k[0], a[1] + f * k[1], a[2] + f * k[2], a[3] + f * k[3]] };
    let addm = |a: &[[f64; 4]; 4], k: &[[f64; 4]; 4], f: f64| -> [[f64; 4]; 4] {
        let mut o = *a;
        for i in 0..4 {
            for j in 0..4 {
                o[i][j] += f * k[i][j];
            }
        }
        o
    };
    let k1 = deriv(s, mu, np);
    let m1 = matmul(&jac(s, mu), ph);
    let s2 = add(s, &k1, 0.5 * h);
    let k2 = deriv(&s2, mu, np);
    let m2 = matmul(&jac(&s2, mu), &addm(ph, &m1, 0.5 * h));
    let s3 = add(s, &k2, 0.5 * h);
    let k3 = deriv(&s3, mu, np);
    let m3 = matmul(&jac(&s3, mu), &addm(ph, &m2, 0.5 * h));
    let s4 = add(s, &k3, h);
    let k4 = deriv(&s4, mu, np);
    let m4 = matmul(&jac(&s4, mu), &addm(ph, &m3, h));
    for i in 0..4 {
        s[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        for j in 0..4 {
            ph[i][j] += h / 6.0 * (m1[i][j] + 2.0 * m2[i][j] + 2.0 * m3[i][j] + m4[i][j]);
        }
    }
}

/// Diagnostics of one node, for the self-test.
pub struct NodeInfo {
    pub nu: f64,
    pub kc: f64,
    pub d0_max: f64,
    pub d0_minus_linear: f64,
    pub q_max: f64,
    pub py_im_mean: f64,
    pub closure: f64,
}

pub fn build_node(a: f64, moon: &Moon, fc: &Forcing) -> Option<(f64, Vec<f64>, NodeInfo)> {
    build_node_why(a, moon, fc).ok()
}

/// Periodic orbit and Floquet mode at guiding radius a: ν, the table row
/// and diagnostics, or the reason no usable orbit was found.
pub fn build_node_why(a: f64, moon: &Moon, fc: &Forcing) -> Result<(f64, Vec<f64>, NodeInfo), &'static str> {
    let (mu, np) = (moon.mu, moon.np);
    let (oc, kc) = circ_rates(a, mu, fc);
    if !(oc.is_finite() && kc.is_finite()) {
        return Err("rates");
    }
    let wsyn = oc - np;
    if !(wsyn > 0.02) {
        return Err("wsyn");
    }
    let period = 2.0 * PI / wsyn;
    let resp = response(a, oc, kc, moon, fc);
    if !resp.ok {
        return Err("linear response");
    }
    let fo = forced(&resp, 0.0);
    if !(fo[0].abs() < 0.03 * a) {
        return Err("linear guess too large");
    }
    let (mut r0, mut w0) = (a + fo[0], oc + fo[3] / a);
    let nh = NPSI / 2 * SUB;
    let hh = 0.5 * period / nh as f64;
    let res = |r0: f64, w0: f64| {
        let mut s = [r0, 0.0, 0.0, w0];
        for _ in 0..nh {
            rk4_step(&mut s, hh, mu, np);
        }
        [s[1] - PI, s[2]]
    };
    let mut best = f64::INFINITY;
    for _ in 0..30 {
        let f = res(r0, w0);
        best = f[0].abs().max(f[1].abs());
        if best < 3e-12 {
            break;
        }
        let (er, ew) = (1e-7 * a, 1e-7 * oc);
        let (fr, fw) = (res(r0 + er, w0), res(r0, w0 + ew));
        let j = [[(fr[0] - f[0]) / er, (fw[0] - f[0]) / ew], [(fr[1] - f[1]) / er, (fw[1] - f[1]) / ew]];
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        if !(det.abs() > 1e-300) {
            return Err("newton");
        }
        let dr = -(j[1][1] * f[0] - j[0][1] * f[1]) / det;
        let dw = -(-j[1][0] * f[0] + j[0][0] * f[1]) / det;
        if !(dr.is_finite() && dw.is_finite()) || dr.abs() > 0.02 * a || dw.abs() > 0.05 * oc {
            return Err("newton");
        }
        r0 += dr;
        w0 += dw;
    }
    if !(best < 1e-11) {
        return Err("newton");
    }

    // Full period with the exact variational equations for the tangent map.
    let h = period / (NPSI * SUB) as f64;
    let mut s = [r0, 0.0, 0.0, w0];
    let mut ph = [[0.0f64; 4]; 4];
    for k in 0..4 {
        ph[k][k] = 1.0;
    }
    let mut base = vec![[0.0f64; 4]; NPSI + 1];
    let mut phi = vec![[[0.0f64; 4]; 4]; NQ + 1];
    for j in 0..=NPSI {
        if j > 0 {
            for _ in 0..SUB {
                rk4_step_tan(&mut s, &mut ph, h, mu, np);
            }
        }
        base[j] = s;
        if j % QSTRIDE == 0 {
            phi[j / QSTRIDE] = ph;
        }
    }
    let closure = (base[NPSI][0] - r0).abs().max((base[NPSI][1] - 2.0 * PI).abs()).max(base[NPSI][2].abs()).max((base[NPSI][3] - w0).abs());
    if !(closure < 1e-8) {
        return Err("closure");
    }

    // Floquet multiplier exp(∓iνT) from the trace; branch nearest κ_c T.
    let mono = phi[NQ];
    let tr = mono[0][0] + mono[1][1] + mono[2][2] + mono[3][3];
    let c = 0.5 * (tr - 2.0);
    if !(c.abs() < 1.0 - 1e-10) {
        return Err("multiplier not on unit circle");
    }
    let theta = c.acos();
    let phie = kc * period;
    let c1 = 2.0 * PI * ((phie - theta) / (2.0 * PI)).round() + theta;
    let c2 = 2.0 * PI * ((phie + theta) / (2.0 * PI)).round() - theta;
    let nut = if (c1 - phie).abs() <= (c2 - phie).abs() { c1 } else { c2 };
    let nu = nut / period;
    let (sl, cl) = nut.sin_cos();
    let mv = |m: &[[f64; 4]; 4], v: &[f64; 4]| -> [f64; 4] {
        let mut o = [0.0; 4];
        for r in 0..4 {
            for k in 0..4 {
                o[r] += m[r][k] * v[k];
            }
        }
        o
    };
    // Eigenvector for λ = exp(−iνT) = cl − i·sl: null vector of M − λ by
    // complex Gaussian elimination with full pivoting.
    type C = (f64, f64);
    let cmul = |a: C, b: C| -> C { (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0) };
    let cdiv = |a: C, b: C| -> C {
        let d = b.0 * b.0 + b.1 * b.1;
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    };
    let mut cm = [[(0.0f64, 0.0f64); 4]; 4];
    let mut mnorm = 0.0f64;
    for r in 0..4 {
        for k in 0..4 {
            cm[r][k] = (mono[r][k] - if r == k { cl } else { 0.0 }, if r == k { sl } else { 0.0 });
            mnorm = mnorm.max(mono[r][k].abs());
        }
    }
    let mut perm = [0usize, 1, 2, 3];
    for st in 0..3 {
        let (mut prow, mut pc, mut pv) = (st, st, 0.0f64);
        for r in st..4 {
            for k in st..4 {
                let v = cm[r][k].0.hypot(cm[r][k].1);
                if v > pv {
                    pv = v;
                    prow = r;
                    pc = k;
                }
            }
        }
        if !(pv > 0.0) {
            return Err("eigenvector");
        }
        cm.swap(st, prow);
        for row in cm.iter_mut() {
            row.swap(st, pc);
        }
        perm.swap(st, pc);
        for r in st + 1..4 {
            let f = cdiv(cm[r][st], cm[st][st]);
            for k in st..4 {
                let t = cmul(f, cm[st][k]);
                cm[r][k] = (cm[r][k].0 - t.0, cm[r][k].1 - t.1);
            }
        }
    }
    let mut y = [(0.0f64, 0.0f64); 4];
    y[3] = (1.0, 0.0);
    for st in (0..3).rev() {
        let mut acc = (0.0, 0.0);
        for k in st + 1..4 {
            let t = cmul(cm[st][k], y[k]);
            acc = (acc.0 + t.0, acc.1 + t.1);
        }
        y[st] = cdiv((-acc.0, -acc.1), cm[st][st]);
    }
    let (mut vr, mut vi) = ([0.0f64; 4], [0.0f64; 4]);
    for k in 0..4 {
        vr[perm[k]] = y[k].0;
        vi[perm[k]] = y[k].1;
    }
    let vn: f64 = (0..4).map(|q| vr[q] * vr[q] + vi[q] * vi[q]).sum();
    let (mr, mi) = (mv(&mono, &vr), mv(&mono, &vi));
    let mut resid = 0.0f64;
    for q in 0..4 {
        resid = resid.max((mr[q] - (cl * vr[q] + sl * vi[q])).abs()).max((mi[q] - (cl * vi[q] - sl * vr[q])).abs());
    }
    if !(resid < 1e-6 * mnorm * vn.sqrt()) {
        return Err("eigenvector");
    }

    // Mode shape p(ψ̄_j) = exp(+iν t_j) Φ_j v, in (x, y, ẋ, ẏ).
    let sc = [1.0, a, 1.0, a];
    let mut pr = vec![[0.0f64; 4]; NQ];
    let mut pi_ = vec![[0.0f64; 4]; NQ];
    let (mut mxr, mut mxi) = (0.0, 0.0);
    for j in 0..NQ {
        let (sn, co) = (nu * period * j as f64 / NQ as f64).sin_cos();
        let (a_, b_) = (mv(&phi[j], &vr), mv(&phi[j], &vi));
        for q in 0..4 {
            pr[j][q] = (co * a_[q] - sn * b_[q]) * sc[q];
            pi_[j][q] = (sn * a_[q] + co * b_[q]) * sc[q];
        }
        mxr += pr[j][0];
        mxi += pi_[j][0];
    }
    mxr /= NQ as f64;
    mxi /= NQ as f64;
    let m2 = mxr * mxr + mxi * mxi;
    if !(m2 > 0.0) {
        return Err("normalisation");
    }
    // Normalise so that the mean of p_x is −a (the Kepler epicycle gauge).
    let (fr, fi) = (-a * mxr / m2, a * mxi / m2);
    let p0r = [-a, 0.0, 0.0, 2.0 * a * nu];
    let p0i = [0.0, 2.0 * a, a * nu, 0.0];
    let mut row = vec![0.0f64; ROW];
    let (mut d0_max, mut q_max, mut dlin, mut pym) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for j in 0..NPSI {
        let psib = 2.0 * PI * j as f64 / NPSI as f64;
        let d0 = [base[j][0] - a, a * (base[j][1] - psib), base[j][2], a * (base[j][3] - oc)];
        let lin = forced(&resp, psib);
        for q in 0..4 {
            row[j * 4 + q] = d0[q] - lin[q];
            if q < 2 {
                d0_max = d0_max.max(d0[q].abs() / a);
                dlin = dlin.max((d0[q] - lin[q]).abs() / a);
            }
        }
    }
    for j in 0..NQ {
        for q in 0..4 {
            let (re, im) = (fr * pr[j][q] - fi * pi_[j][q], fr * pi_[j][q] + fi * pr[j][q]);
            row[NPSI * 4 + j * 8 + q] = re - p0r[q];
            row[NPSI * 4 + j * 8 + 4 + q] = im - p0i[q];
            if q == 1 {
                pym += im / NQ as f64;
            }
            if q < 2 {
                q_max = q_max.max((re - p0r[q]).abs() / a).max((im - p0i[q]).abs() / a);
            }
        }
    }
    if !(d0_max < 0.05) || !(q_max < 1e3) || !row.iter().all(|x| x.is_finite()) {
        return Err("amplitude limits");
    }
    Ok((nu, row, NodeInfo { nu, kc, d0_max, d0_minus_linear: dlin, q_max, py_im_mean: pym / a, closure }))
}

impl PoTable {
    pub fn build(mu: f64, a_lo: f64, a_hi: f64, da: f64, fc: &Forcing, threads: usize) -> Self {
        let t0 = std::time::Instant::now();
        let moon = Moon::new(mu);
        let na = ((a_hi - a_lo) / da).ceil() as usize + 1;
        let rows = crate::util::par_map(na, threads, |i| build_node(a_lo + i as f64 * da, &moon, fc).map(|(nu, row, _)| (nu, row)));
        let mut t = PoTable { mu, a_lo, da, na, ok: Vec::with_capacity(na), nu: Vec::with_capacity(na), tab: vec![0.0; na * ROW], gen_secs: 0.0, n_fail: 0 };
        for (i, r) in rows.into_iter().enumerate() {
            match r {
                Some((nu, row)) => {
                    t.ok.push(true);
                    t.nu.push(nu);
                    t.tab[i * ROW..(i + 1) * ROW].copy_from_slice(&row);
                }
                None => {
                    t.ok.push(false);
                    t.nu.push(f64::NAN);
                    t.n_fail += 1;
                }
            }
        }
        t.gen_secs = t0.elapsed().as_secs_f64();
        t
    }

    pub fn bytes(&self) -> usize {
        self.tab.len() * 8 + self.nu.len() * 8
    }

    /// Periodic-orbit correction column c at radius index i, phase index j.
    pub fn d0(&self, i: usize, j: usize, c: usize) -> f64 {
        self.tab[i * ROW + j * 4 + c]
    }
    /// Mode correction column c (0..4 real, 4..8 imaginary).
    pub fn q(&self, i: usize, j: usize, c: usize) -> f64 {
        self.tab[i * ROW + NPSI * 4 + j * 8 + c]
    }

    fn stencil(&self, abar: f64) -> Option<(usize, [f64; 4])> {
        let u = (abar - self.a_lo) / self.da;
        if !(u >= 1.0 && u < self.na as f64 - 2.0) {
            return None;
        }
        let i0 = u.floor() as usize;
        if !(self.ok[i0 - 1] && self.ok[i0] && self.ok[i0 + 1] && self.ok[i0 + 2]) {
            return None;
        }
        Some((i0 - 1, lagrange(u - i0 as f64)))
    }

    /// Free radial frequency ν(ā); NaN outside the usable table.
    pub fn nu_at(&self, abar: f64) -> f64 {
        match self.stencil(abar) {
            Some((i, w)) => (0..4).map(|k| w[k] * self.nu[i + k]).sum(),
            None => f64::NAN,
        }
    }

    /// Correction to the first-order forced displacement (x, y, ẋ, ẏ): the
    /// nonlinear part of the periodic orbit plus, if `full`, the Floquet
    /// mode correction for free eccentricity vector (zc, zs) = (e cos M,
    /// e sin M).
    pub fn corr(&self, abar: f64, psi: f64, zc: f64, zs: f64, full: bool) -> Option<[f64; 4]> {
        let (i, wr) = self.stencil(abar)?;
        let turn = psi.rem_euclid(2.0 * PI) / (2.0 * PI);
        let mut out = [0.0; 4];
        let v = turn * NPSI as f64;
        let j0 = v.floor();
        let wa = lagrange(v - j0);
        for (di, wri) in wr.iter().enumerate() {
            for (dj, waj) in wa.iter().enumerate() {
                let j = (j0 as isize + dj as isize - 1).rem_euclid(NPSI as isize) as usize;
                let w = wri * waj;
                let t = &self.tab[(i + di) * ROW + j * 4..(i + di) * ROW + j * 4 + 4];
                for c in 0..4 {
                    out[c] += w * t[c];
                }
            }
        }
        if full {
            let v = turn * NQ as f64;
            let j0 = v.floor();
            let wa = lagrange(v - j0);
            for (di, wri) in wr.iter().enumerate() {
                for (dj, waj) in wa.iter().enumerate() {
                    let j = (j0 as isize + dj as isize - 1).rem_euclid(NQ as isize) as usize;
                    let w = wri * waj;
                    let b = (i + di) * ROW + NPSI * 4 + j * 8;
                    let t = &self.tab[b..b + 8];
                    for c in 0..4 {
                        out[c] += w * (zc * t[c] + zs * t[4 + c]);
                    }
                }
            }
        }
        Some(out)
    }
}
