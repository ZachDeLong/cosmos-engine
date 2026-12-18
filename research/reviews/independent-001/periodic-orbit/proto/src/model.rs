//! Forced/free model, version 2.
//!
//! state(t) = free Kepler ellipse (advanced with rates that include the
//! axisymmetric part of the moon's field) + linear forced response at the
//! guiding radius and the current synodic angle.

use crate::integ::Moon;
use std::f64::consts::PI;

pub const M_MAX: usize = 128;
const M_SAMP: usize = 1024;

/// Fourier coefficients of the perturbing acceleration around a circle of
/// radius a, per unit moon mass:
///   f_r = R0 + 2 Σ rho_m cos mψ,   f_θ = −2 Σ tau_m sin mψ.
pub struct Forcing {
    /// 0: first-order forced table (v2e). 1: periodic orbits (B0). 2: periodic
    /// orbits and Floquet mode (B1).
    pub mode: u8,
    /// One periodic-orbit table per moon mass in use.
    pub po: Vec<crate::po::PoTable>,
    a_lo: f64,
    da: f64,
    na: usize,
    rho: Vec<f64>,
    tau: Vec<f64>,
    r0: Vec<f64>,
    dr0: Vec<f64>,
}

fn circle_forces(a: f64, cs: &[(f64, f64)]) -> (Vec<f64>, Vec<f64>) {
    let mut fr = vec![0.0; M_SAMP];
    let mut ft = vec![0.0; M_SAMP];
    for j in 0..M_SAMP {
        let (c, s) = cs[j];
        let (dx, dy) = (1.0 - a * c, -a * s);
        let d3 = (dx * dx + dy * dy).powf(1.5);
        let (ax, ay) = (dx / d3 - 1.0, dy / d3);
        fr[j] = ax * c + ay * s;
        ft[j] = -ax * s + ay * c;
    }
    (fr, ft)
}

impl Forcing {
    pub fn new(a_lo: f64, a_hi: f64, da: f64, threads: usize) -> Self {
        let na = ((a_hi - a_lo) / da).ceil() as usize + 1;
        let cs: Vec<(f64, f64)> = (0..M_SAMP).map(|j| { let p = 2.0 * PI * j as f64 / M_SAMP as f64; (p.cos(), p.sin()) }).collect();
        let cs = &cs;
        let rows = crate::util::par_map(na, threads, |i| {
            let a = a_lo + i as f64 * da;
            let (fr, ft) = circle_forces(a, cs);
            let mean = |v: &[f64]| v.iter().sum::<f64>() / M_SAMP as f64;
            let r0 = mean(&fr);
            let eps = 1e-5 * a;
            let dr0 = (mean(&circle_forces(a + eps, cs).0) - mean(&circle_forces(a - eps, cs).0)) / (2.0 * eps);
            let mut rho = vec![0.0; M_MAX + 1];
            let mut tau = vec![0.0; M_MAX + 1];
            for m in 1..=M_MAX {
                let (mut sr, mut st) = (0.0, 0.0);
                for j in 0..M_SAMP {
                    let (c, s) = cs[(m * j) % M_SAMP];
                    sr += fr[j] * c;
                    st -= ft[j] * s;
                }
                rho[m] = sr / M_SAMP as f64;
                tau[m] = st / M_SAMP as f64;
            }
            (r0, dr0, rho, tau)
        });
        let mut f = Forcing { mode: 0, po: Vec::new(), a_lo, da, na, rho: Vec::new(), tau: Vec::new(), r0: Vec::new(), dr0: Vec::new() };
        for (r0, dr0, rho, tau) in rows {
            f.r0.push(r0);
            f.dr0.push(dr0);
            f.rho.extend(rho);
            f.tau.extend(tau);
        }
        f
    }

    pub fn table(&self, mu: f64) -> Option<&crate::po::PoTable> {
        self.po.iter().find(|t| t.mu == mu)
    }

    /// First-order response at a guiding radius with circular rates: the
    /// part of the forced displacement kept analytic in modes 1 and 2.
    pub fn lin_resp(&self, abar: f64, moon: &Moon) -> Option<Resp> {
        let (oc, kc) = circ_rates(abar, moon.mu, self);
        let r = response(abar, oc, kc, moon, self);
        r.ok.then_some(r)
    }

    /// Table correction to the first-order displacement (modes 1 and 2).
    fn corr(&self, abar: f64, psi: f64, zc: f64, zs: f64, moon: &Moon) -> Option<[f64; 4]> {
        self.table(moon.mu)?.corr(abar, psi, zc, zs, self.mode == 2)
    }

    /// Full displacement in modes 1 and 2.
    fn disp(&self, abar: f64, psi: f64, zc: f64, zs: f64, moon: &Moon) -> Option<[f64; 4]> {
        let lin = forced(&self.lin_resp(abar, moon)?, psi);
        let c = self.corr(abar, psi, zc, zs, moon)?;
        Some([lin[0] + c[0], lin[1] + c[1], lin[2] + c[2], lin[3] + c[3]])
    }

    pub fn in_range(&self, a: f64) -> bool {
        a > self.a_lo + 2.0 * self.da && a < self.a_lo + (self.na as f64 - 3.0) * self.da
    }

    fn weights(&self, a: f64) -> (usize, [f64; 4]) {
        let u = (a - self.a_lo) / self.da;
        let i0 = (u.floor() as isize).clamp(1, self.na as isize - 3) as usize;
        (i0 - 1, crate::grid::lagrange(u - i0 as f64))
    }
}

/// Response at one guiding radius: rates and forced amplitudes.
pub struct Resp {
    pub om: f64,
    pub kap: f64,
    pub pomdot: f64,
    pub w: f64,
    pub m_use: usize,
    pub xh: [f64; M_MAX + 1],
    pub eta: [f64; M_MAX + 1],
    pub ok: bool,
}

/// Circular-orbit rates (Ω_c, κ_c) at radius a in the planet's field plus
/// the axisymmetric part of the moon's.
pub fn circ_rates(a: f64, mu: f64, fc: &Forcing) -> (f64, f64) {
    let (i, w) = fc.weights(a);
    let (mut r0, mut dr0) = (0.0, 0.0);
    for k in 0..4 {
        r0 += w[k] * fc.r0[i + k];
        dr0 += w[k] * fc.dr0[i + k];
    }
    let a3 = 1.0 / (a * a * a);
    ((a3 - mu * r0 / a).sqrt(), (a3 - mu * dr0 - 3.0 * mu * r0 / a).sqrt())
}

/// Rates for a free orbit with Kepler mean motion nf and guiding radius abar.
pub fn rates(abar: f64, nf: f64, moon: &Moon, fc: &Forcing) -> (f64, f64, f64) {
    let (oc, mut kc) = circ_rates(abar, moon.mu, fc);
    if fc.mode == 2 {
        kc = fc.table(moon.mu).map_or(f64::NAN, |t| t.nu_at(abar));
    }
    let pomdot = oc - kc;
    let om = nf + oc - abar.powf(-1.5);
    (om, om - pomdot, pomdot)
}

pub fn response(abar: f64, om: f64, kap: f64, moon: &Moon, fc: &Forcing) -> Resp {
    let mut r = Resp { om, kap, pomdot: om - kap, w: om - moon.np, m_use: 0, xh: [0.0; M_MAX + 1], eta: [0.0; M_MAX + 1], ok: true };
    if !fc.in_range(abar) || !om.is_finite() || !kap.is_finite() {
        r.ok = false;
        return r;
    }
    let (i, wt) = fc.weights(abar);
    let m_use = (((1e-13f64).ln() / abar.ln()).ceil() as usize).clamp(8, M_MAX);
    r.m_use = m_use;
    let mu = moon.mu;
    for m in 1..=m_use {
        let (mut rho, mut tau) = (0.0, 0.0);
        for k in 0..4 {
            rho += wt[k] * fc.rho[(i + k) * (M_MAX + 1) + m];
            tau += wt[k] * fc.tau[(i + k) * (M_MAX + 1) + m];
        }
        let wm = m as f64 * r.w;
        let den = kap * kap - wm * wm;
        if den.abs() < 1e-14 || wm.abs() < 1e-14 {
            r.ok = false;
            return r;
        }
        r.xh[m] = mu * (rho + 2.0 * om * tau / wm) / den;
        r.eta[m] = (2.0 * om * r.xh[m] - mu * tau / wm) / wm;
    }
    r
}

/// Forced displacement (x_f radial, y_f along-track) and their rates.
pub fn forced(r: &Resp, psi: f64) -> [f64; 4] {
    let (s1, c1) = psi.sin_cos();
    let (mut cm1, mut sm1, mut c, mut s) = (1.0, 0.0, c1, s1);
    let (mut xf, mut yf, mut xfd, mut yfd) = (0.0, 0.0, 0.0, 0.0);
    for m in 1..=r.m_use {
        let wm = m as f64 * r.w;
        xf += r.xh[m] * c;
        yf -= r.eta[m] * s;
        xfd -= r.xh[m] * wm * s;
        yfd -= r.eta[m] * wm * c;
        let (cn, sn) = (2.0 * c1 * c - cm1, 2.0 * c1 * s - sm1);
        cm1 = c;
        sm1 = s;
        c = cn;
        s = sn;
    }
    [2.0 * xf, 2.0 * yf, 2.0 * xfd, 2.0 * yfd]
}

/// Osculating Kepler elements (a, e, ϖ, M) of a polar state, GM = 1.
pub fn elements(p: [f64; 4]) -> Option<[f64; 4]> {
    let (r, th, vr, vt) = (p[0], p[1], p[2], p[0] * p[3]);
    let inv_a = 2.0 / r - (vr * vr + vt * vt);
    if !(inv_a > 0.0) || !inv_a.is_finite() {
        return None;
    }
    let a = 1.0 / inv_a;
    let (er, et) = (r * vt * vt - 1.0, -r * vr * vt);
    let e = er.hypot(et);
    if e < 1e-15 {
        return Some([a, 0.0, th, 0.0]);
    }
    if e >= 0.9 {
        return None;
    }
    let f = -(et.atan2(er));
    let ee = ((1.0 - e * e).sqrt() * f.sin()).atan2(e + f.cos());
    Some([a, e, th - f, ee - e * ee.sin()])
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TracerModel {
    pub af: f64,
    pub e: f64,
    pub pom0: f64,
    pub m0: f64,
    pub abar: f64,
    pub t0: f64,
    pub om: f64,
    pub kap: f64,
    pub pomdot: f64,
    pub ok: bool,
}

impl TracerModel {
    /// Find the free orbit such that eval(t0) reproduces the polar state p0.
    pub fn fit(p0: [f64; 4], t0: f64, moon: &Moon, fc: &Forcing) -> Self {
        if fc.mode != 0 {
            return Self::fit_po(p0, t0, moon, fc);
        }
        let thm = moon.lon(t0);
        let mut abar = p0[0];
        let mut nf = abar.powf(-1.5);
        let mut psi0 = p0[1] - thm;
        let mut prev: Option<(f64, f64)> = None;
        let mut out = TracerModel { abar, t0, ..Default::default() };
        for _ in 0..80 {
            if !fc.in_range(abar) {
                return out;
            }
            let (om, kap, pomdot) = rates(abar, nf, moon, fc);
            let resp = response(abar, om, kap, moon, fc);
            if !resp.ok {
                return out;
            }
            let fo = forced(&resp, psi0);
            let s = nf / kap;
            let pk = [p0[0] - fo[0], p0[1] - fo[1] / abar, (p0[2] - fo[2]) * s, (p0[3] - pomdot - fo[3] / abar) * s];
            let Some(el) = elements(pk) else { return out };
            let g = el[0] * (1.0 - el[1] * el[1]) - abar;
            out = TracerModel { af: el[0], e: el[1], pom0: el[2], m0: el[3], abar, t0, om, kap, pomdot, ok: false };
            if g.abs() < 1e-13 {
                out.ok = true;
                return out;
            }
            let next = match prev {
                Some((ap, gp)) if (g - gp).abs() > 1e-300 => abar - g * (abar - ap) / (g - gp),
                _ => abar + g,
            };
            if !next.is_finite() {
                return out;
            }
            prev = Some((abar, g));
            abar += (next - abar).clamp(-2e-3, 2e-3);
            nf = el[0].powf(-1.5);
            psi0 = el[2] + el[3] - thm;
        }
        out
    }

    /// Fit against the periodic-orbit tables: secant on ā with an inner
    /// fixed point on synodic phase, free eccentricity vector and free mean
    /// motion.
    fn fit_po(p0: [f64; 4], t0: f64, moon: &Moon, fc: &Forcing) -> Self {
        let thm = crate::util::wrap(moon.lon(t0));
        let mut abar = p0[0];
        let mut nf = abar.powf(-1.5);
        let mut psi = p0[1] - thm;
        let (mut zc, mut zs) = (0.0f64, 0.0f64);
        let mut prev: Option<(f64, f64)> = None;
        let mut out = TracerModel { abar, t0, ..Default::default() };
        for _ in 0..60 {
            let mut inner_ok = false;
            let mut el = [0.0f64; 4];
            let mut rt = (0.0, 0.0, 0.0);
            if !fc.in_range(abar) {
                return out;
            }
            // One evaluation: elements of the state minus the displacement
            // for a trial free eccentricity vector.
            let Some(resp) = fc.lin_resp(abar, moon) else { return out };
            let step = |zc: f64, zs: f64, psi: f64, nf: f64, lin: &[f64; 4]| -> Option<([f64; 4], (f64, f64, f64))> {
                let (om, kap, pomdot) = rates(abar, nf, moon, fc);
                if !(om.is_finite() && kap.is_finite() && kap > 0.0) {
                    return None;
                }
                let c = fc.corr(abar, psi, zc, zs, moon)?;
                let d = [lin[0] + c[0], lin[1] + c[1], lin[2] + c[2], lin[3] + c[3]];
                let s = nf / kap;
                let pk = [p0[0] - d[0], p0[1] - d[1] / abar, (p0[2] - d[2]) * s, (p0[3] - pomdot - d[3] / abar) * s];
                Some((elements(pk)?, (om, kap, pomdot)))
            };
            // Newton on (zc, zs); synodic phase and free mean motion follow.
            for _ in 0..40 {
                let lin = forced(&resp, psi);
                let Some((e0, r0)) = step(zc, zs, psi, nf, &lin) else { return out };
                let f0 = [e0[1] * e0[3].cos() - zc, e0[1] * e0[3].sin() - zs];
                let h = 1e-7;
                let (Some((ea, _)), Some((eb, _))) = (step(zc + h, zs, psi, nf, &lin), step(zc, zs + h, psi, nf, &lin)) else { return out };
                let fa = [ea[1] * ea[3].cos() - (zc + h), ea[1] * ea[3].sin() - zs];
                let fb = [eb[1] * eb[3].cos() - zc, eb[1] * eb[3].sin() - (zs + h)];
                let j = [[(fa[0] - f0[0]) / h, (fb[0] - f0[0]) / h], [(fa[1] - f0[1]) / h, (fb[1] - f0[1]) / h]];
                let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
                if !(det.abs() > 1e-12) {
                    return out;
                }
                let dzc = -(j[1][1] * f0[0] - j[0][1] * f0[1]) / det;
                let dzs = -(-j[1][0] * f0[0] + j[0][0] * f0[1]) / det;
                if !(dzc.is_finite() && dzs.is_finite()) {
                    return out;
                }
                let npsi = crate::util::wrap(e0[2] + e0[3] - thm);
                let nnf = e0[0].powf(-1.5);
                let delta = dzc.abs() + dzs.abs() + crate::util::wrap(npsi - psi).abs() + (nnf - nf).abs();
                zc += dzc.clamp(-0.05, 0.05);
                zs += dzs.clamp(-0.05, 0.05);
                psi = npsi;
                nf = nnf;
                el = e0;
                rt = r0;
                // Converged, or stalled at the noise floor of the numerical
                // Jacobian after the residual is already negligible.
                inner_ok = delta < 1e-11;
                if delta < 1e-13 {
                    break;
                }
            }
            let g = el[0] * (1.0 - el[1] * el[1]) - abar;
            out = TracerModel { af: el[0], e: el[1], pom0: el[2], m0: el[3], abar, t0, om: rt.0, kap: rt.1, pomdot: rt.2, ok: false };
            if !inner_ok {
                return out;
            }
            if g.abs() < 1e-13 {
                out.ok = true;
                return out;
            }
            let next = match prev {
                Some((ap, gp)) if (g - gp).abs() > 1e-300 => abar - g * (abar - ap) / (g - gp),
                _ => abar + g,
            };
            if !next.is_finite() {
                return out;
            }
            prev = Some((abar, g));
            abar += (next - abar).clamp(-2e-3, 2e-3);
        }
        out
    }

    /// Polar state (r, θ, ṙ, θ̇) at time t. `with_forced = false` gives the
    /// free part alone.
    pub fn eval(&self, t: f64, moon: &Moon, fc: &Forcing) -> [f64; 4] {
        let tau = t - self.t0;
        let pom = self.pom0 + self.pomdot * tau;
        let m = self.m0 + self.kap * tau;
        let e = self.e;
        let mut ee = m + e * m.sin();
        for _ in 0..8 {
            ee -= (ee - e * ee.sin() - m) / (1.0 - e * ee.cos());
        }
        let (se, ce) = ee.sin_cos();
        let den = 1.0 - e * ce;
        let q = (1.0 - e * e).sqrt();
        let f = (q * se).atan2(ce - e);
        let edot = self.kap / den;
        let fo = if fc.mode != 0 {
            match fc.disp(self.abar, pom + m - moon.lon(t), e * m.cos(), e * m.sin(), moon) {
                Some(d) => d,
                None => [f64::NAN; 4],
            }
        } else {
            let resp = response(self.abar, self.om, self.kap, moon, fc);
            forced(&resp, pom + m - moon.lon(t))
        };
        [
            self.af * den + fo[0],
            pom + f + fo[1] / self.abar,
            self.af * e * se * edot + fo[2],
            self.pomdot + q * edot / den + fo[3] / self.abar,
        ]
    }
}

/// Osculating (a, e) of a polar state; NaN if unbound.
pub fn a_e(p: [f64; 4]) -> (f64, f64) {
    match elements(p) {
        Some(el) => (el[0], el[1]),
        None => (f64::NAN, f64::NAN),
    }
}
