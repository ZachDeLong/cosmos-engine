//! Region-split driver: nodes, probes, audit set, automatic region flags,
//! promotion without replay, mass edits, metrics and comparators.

use crate::grid::{Grid, PAD};
use crate::integ::{advance, kepler_drift, to_cart, to_polar, Bodies, Moon};
use crate::model::{a_e, rates, Forcing, TracerModel};
use crate::util::{par_map, stats, wrap, Rng};
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct Config {
    pub label: String,
    pub seed: u64,
    pub probe_seed: u64,
    pub r_lo: f64,
    pub r_hi: f64,
    pub mu0: f64,
    pub edits: Vec<(f64, f64)>,
    pub t_end: f64,
    pub nr: usize,
    pub na: usize,
    pub n_audit: usize,
    pub n_probe: usize,
    pub nu_star: f64,
    /// Threshold on the predicted second-order amplitude (relative).
    pub i2_star: f64,
    /// Half-width of second-order resonance bands at mu = 1e-5.
    pub c2: f64,
    pub c1: f64,
    pub tol: f64,
    pub wphi: f64,
    pub trig: f64,
    pub safety: f64,
    pub steps: usize,
    pub node_steps: usize,
    pub node_order4: bool,
    /// Integrator order for tracers (truth and promoted): 4 or 2.
    pub order4: bool,
    pub threads: usize,
    pub sigma_e: f64,
    pub dens: bool,
    pub strides: Vec<(usize, usize)>,
    pub online: bool,
    pub fixed_band: Option<f64>,
    pub demote_test: bool,
    /// Remainder as corrections to free elements (true) or additive in
    /// polar state (false, method v2a).
    pub rem_elem: bool,
    /// Spectral angular upsampling factor for node fields.
    pub ups: usize,
    /// 0: never pin to the Jacobi constant. 1: at promotion and at edits.
    /// 2: also every reconstructed state.
    pub pin: u8,
    pub prof: bool,
    /// Estimator: true uses the 2Δ skip-one residual itself (amplitude of
    /// un-interpolable structure); false divides it by the resolution ratio.
    pub est_raw: bool,
    /// Decide from stratified probes (v2d) instead of the node estimator.
    pub decide_probe: bool,
    /// Probes per radial cell when decide_probe is set.
    pub ppc: usize,
    /// 0 first-order table (v2e), 1 periodic orbits (B0), 2 with Floquet (B1).
    pub model: u8,
    /// Radial spacing of the periodic-orbit table.
    pub tda: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            label: "case".into(),
            seed: 101,
            probe_seed: 303,
            r_lo: 0.55,
            r_hi: 0.85,
            mu0: 1e-5,
            edits: Vec::new(),
            t_end: 100.0,
            nr: 513,
            na: 64,
            n_audit: 4096,
            n_probe: 1024,
            nu_star: 0.1,
            i2_star: 1e9,
            c2: 0.0025,
            c1: 0.0125,
            tol: 2.5e-4,
            wphi: 1.0,
            trig: 0.5,
            safety: 2.0,
            steps: 128,
            node_steps: 128,
            node_order4: true,
            order4: true,
            threads: 4,
            sigma_e: 0.0,
            dens: false,
            strides: Vec::new(),
            online: true,
            fixed_band: None,
            demote_test: false,
            rem_elem: true,
            ups: 8,
            pin: 1,
            prof: false,
            est_raw: true,
            decide_probe: true,
            ppc: 4,
            model: 2,
            tda: 1e-4,
        }
    }
}

const CHECKPOINTS: [f64; 19] = [
    5.0, 10.0, 15.37, 25.0, 40.61, 60.0, 100.0, 150.37, 250.0, 400.61, 600.0, 1000.0, 1500.37, 2000.0, 3000.61, 4500.0, 6000.0, 8000.0, 8000.29,
];

struct Set {
    lab: Vec<[f64; 2]>,
    ic: Vec<[f64; 4]>,
    truth: Bodies,
    model: Vec<TracerModel>,
    cj: Vec<f64>,
    status: Vec<u8>, // 0 bulk, 1 direct from the start (exact), 2 promoted
    slot: Vec<usize>,
    hyb: Bodies,
}

fn kepler_polar(a: f64, e: f64, pom: f64, m: f64) -> [f64; 4] {
    let mut ee = m + e * m.sin();
    for _ in 0..12 {
        ee -= (ee - e * ee.sin() - m) / (1.0 - e * ee.cos());
    }
    let (se, ce) = ee.sin_cos();
    let den = 1.0 - e * ce;
    let q = (1.0 - e * e).sqrt();
    let n = a.powf(-1.5);
    [a * den, pom + (q * se).atan2(ce - e), a * e * se * n / den, q * n / (den * den)]
}

fn nomoon(ic: [f64; 4], t: f64) -> [f64; 4] {
    let c = to_cart(ic);
    let (mut x, mut y, mut vx, mut vy) = (c[0], c[1], c[2], c[3]);
    kepler_drift(&mut x, &mut y, &mut vx, &mut vy, t);
    [x, y, vx, vy]
}

/// Potential part of the Jacobi integral and the angular momentum.
fn pot_l(c: [f64; 4], t: f64, moon: &Moon) -> (f64, f64) {
    let (s, co) = moon.lon(t).sin_cos();
    let r = c[0].hypot(c[1]);
    let d = (co - c[0]).hypot(s - c[1]);
    (-1.0 / r - moon.mu / d + moon.mu * (c[0] * co + c[1] * s), c[0] * c[3] - c[1] * c[2])
}
/// Jacobi integral E − n′L in the planet-centred frame.
fn jacobi(p: [f64; 4], t: f64, moon: &Moon) -> f64 {
    let c = to_cart(p);
    let (u, l) = pot_l(c, t, moon);
    0.5 * (c[2] * c[2] + c[3] * c[3]) + u - moon.np * l
}
/// Rescale the speed of a polar state so that its Jacobi integral is cj.
fn pin(p: [f64; 4], t: f64, moon: &Moon, cj: f64) -> [f64; 4] {
    let mut c = to_cart(p);
    let (u, l) = pot_l(c, t, moon);
    let v2 = c[2] * c[2] + c[3] * c[3];
    let disc = (moon.np * l).powi(2) - 2.0 * v2 * (u - cj);
    if !(disc >= 0.0) {
        return p;
    }
    let f = (moon.np * l + disc.sqrt()) / v2;
    if !((f - 1.0).abs() < 1e-2) {
        return p;
    }
    c[2] *= f;
    c[3] *= f;
    to_polar(c)
}

fn make_set(n: usize, seed: u64, cfg: &Config, moon: &Moon, fc: &Forcing, strat: Option<(Grid, usize)>) -> Set {
    let mut rng = Rng(seed);
    let mut ic = Vec::with_capacity(n);
    let mut truth = Bodies::default();
    let n = match strat { Some((g, ppc)) => (g.nrt - 2 * PAD - 1) * ppc, None => n };
    for idx in 0..n {
        let u = rng.uniform();
        let v = rng.uniform();
        let a = match strat {
            Some((g, ppc)) => g.a0 + ((PAD + idx / ppc) as f64 + u) * g.dr,
            None => (u * (cfg.r_hi * cfg.r_hi - cfg.r_lo * cfg.r_lo) + cfg.r_lo * cfg.r_lo).sqrt(),
        };
        let phi = 2.0 * PI * v;
        let p = if cfg.sigma_e > 0.0 {
            let e = cfg.sigma_e * (-2.0 * (1.0 - rng.uniform()).ln()).sqrt();
            let pom = 2.0 * PI * rng.uniform();
            kepler_polar(a, e.min(0.5), pom, phi - pom)
        } else {
            [a, phi, 0.0, a.powf(-1.5)]
        };
        ic.push(p);
        truth.push_polar(p);
    }
    let model = par_map(n, cfg.threads, |i| TracerModel::fit(ic[i], 0.0, moon, fc));
    // Interpolation label: the cold-sheet point with the same free guiding
    // centre. For a cold tracer this is its initial position exactly.
    let lab = if cfg.sigma_e > 0.0 {
        par_map(n, cfg.threads, |i| {
            let m = model[i];
            let (aw, lw) = (m.abar, m.pom0 + m.m0);
            let mut l = [aw, lw];
            for _ in 0..4 {
                let c = TracerModel::fit([l[0], l[1], 0.0, l[0].powf(-1.5)], 0.0, moon, fc);
                if !c.ok {
                    break;
                }
                l[0] += aw - c.abar;
                l[1] += wrap(lw - (c.pom0 + c.m0));
            }
            l
        })
    } else {
        ic.iter().map(|p| [p[0], p[1]]).collect()
    };
    let cj = ic.iter().map(|p| jacobi(*p, 0.0, moon)).collect();
    Set { lab, ic, truth, model, cj, status: vec![0; n], slot: vec![usize::MAX; n], hyb: Bodies::default() }
}

/// Trigonometric interpolation of each ring of a node field to `ups` times
/// the angular resolution.
fn upsample(f: &[[f64; 4]], nrt: usize, na: usize, ups: usize, threads: usize) -> Vec<[f64; 4]> {
    if ups <= 1 {
        return f.to_vec();
    }
    let nu = na * ups;
    let tab: Vec<(f64, f64)> = (0..nu).map(|k| { let p = 2.0 * PI * k as f64 / nu as f64; (p.cos(), p.sin()) }).collect();
    let tab = &tab;
    let rings = par_map(nrt, threads, |i| {
        let ring = &f[i * na..(i + 1) * na];
        let h = na / 2;
        let mut ca = vec![[0.0f64; 4]; h + 1];
        let mut cb = vec![[0.0f64; 4]; h + 1];
        for m in 0..=h {
            for (j, v) in ring.iter().enumerate() {
                let (c, s) = tab[(m * j * ups) % nu];
                for k in 0..4 {
                    ca[m][k] += v[k] * c;
                    cb[m][k] += v[k] * s;
                }
            }
            let w = if m == 0 || m == h { 1.0 / na as f64 } else { 2.0 / na as f64 };
            for k in 0..4 {
                ca[m][k] *= w;
                cb[m][k] *= w;
            }
        }
        let mut out = vec![[0.0f64; 4]; nu];
        for (jj, o) in out.iter_mut().enumerate() {
            for m in 0..=h {
                let (c, s) = tab[(m * jj) % nu];
                for k in 0..4 {
                    o[k] += ca[m][k] * c + if m < h { cb[m][k] * s } else { 0.0 };
                }
            }
        }
        out
    });
    rings.into_iter().flatten().collect()
}

struct Ctx<'a> {
    cfg: &'a Config,
    fc: &'a Forcing,
    grid: Grid,
    grid_up: Grid,
}

impl Ctx<'_> {
    /// Error norm of a hybrid state against truth, in polar components.
    fn norm(&self, r0: f64, d: [f64; 4]) -> f64 {
        let n0 = r0.powf(-1.5);
        (d[0].abs() / r0).max(self.cfg.wphi * d[1].abs()).max(d[2].abs() / (r0 * n0)).max(self.cfg.wphi * d[3].abs() / n0)
    }
    /// Norm of a node-field value in the same position-equivalent units.
    fn fnorm(&self, a: f64, d: [f64; 4]) -> f64 {
        if self.cfg.rem_elem {
            (d[0].abs() / a).max(d[1].abs()).max(d[2].abs()).max(self.cfg.wphi * d[3].abs())
        } else {
            self.norm(a, d)
        }
    }
    fn cell_direct(&self, bad: &[u8], c: usize) -> bool {
        (bad[c - 1] | bad[c] | bad[c + 1] | bad[c + 2]) & 1 != 0 || bad[c] & 2 != 0
    }
    fn reconstruct(&self, m: &TracerModel, lab: [f64; 2], t: f64, moon: &Moon, fld: &[[f64; 4]]) -> [f64; 4] {
        let d = self.grid_up.interp(fld, lab, 1, 1);
        if !self.cfg.rem_elem {
            let p = m.eval(t, moon, self.fc);
            return [p[0] + d[0], p[1] + d[1], p[2] + d[2], p[3] + d[3]];
        }
        let tau = t - m.t0;
        let (pom, mm) = (m.pom0 + m.pomdot * tau, m.m0 + m.kap * tau);
        let (k, h) = (m.e * pom.cos() + d[1], m.e * pom.sin() + d[2]);
        let af = m.af + d[0];
        let e = k.hypot(h);
        let pom2 = if e > 0.0 { h.atan2(k) } else { 0.0 };
        let abar = af * (1.0 - e * e);
        let (om, kap, pomdot) = rates(abar, af.powf(-1.5), moon, self.fc);
        TracerModel { af, e, pom0: pom2, m0: pom + mm + d[3] - pom2, abar, t0: t, om, kap, pomdot, ok: true }.eval(t, moon, self.fc)
    }
    fn hybrid(&self, s: &Set, i: usize, t: f64, moon: &Moon, fld: &[[f64; 4]]) -> [f64; 4] {
        match s.status[i] {
            0 => {
                let p = self.reconstruct(&s.model[i], s.lab[i], t, moon, fld);
                if self.cfg.pin >= 2 { pin(p, t, moon, s.cj[i]) } else { p }
            }
            1 => s.truth.polar(i),
            _ => s.hyb.polar(s.slot[i]),
        }
    }
    /// Node field at time t and a per-node validity flag.
    fn node_field(&self, truth: &Bodies, model: &[TracerModel], t: f64, moon: &Moon) -> (Vec<[f64; 4]>, Vec<bool>) {
        let v = par_map(truth.len(), self.cfg.threads, |k| {
            let p = truth.polar(k);
            let mp = &model[k];
            if !mp.ok || !p.iter().all(|x| x.is_finite()) {
                return ([0.0; 4], false);
            }
            if !self.cfg.rem_elem {
                let m = mp.eval(t, moon, self.fc);
                return ([p[0] - m[0], wrap(p[1] - m[1]), p[2] - m[2], p[3] - m[3]], true);
            }
            let mf = TracerModel::fit(p, t, moon, self.fc);
            if !mf.ok {
                return ([0.0; 4], false);
            }
            let tau = t - mp.t0;
            let (pom, mm) = (mp.pom0 + mp.pomdot * tau, mp.m0 + mp.kap * tau);
            ([mf.af - mp.af, mf.e * mf.pom0.cos() - mp.e * pom.cos(), mf.e * mf.pom0.sin() - mp.e * pom.sin(), wrap(mf.pom0 + mf.m0 - pom - mm)], true)
        });
        v.into_iter().unzip()
    }
    /// A-priori flags from the node models: distortion of the label to
    /// guiding-centre map, failed fits, or a fixed band override.
    fn apriori(&self, node_model: &[TracerModel], bad: &mut [u8], mu: f64, ind: &mut [f64]) {
        let g = &self.grid;
        if let Some(w) = self.cfg.fixed_band {
            for i in 0..g.nrt {
                let a = g.a0 + i as f64 * g.dr;
                for j in 2..12 {
                    let ares = ((j as f64 - 1.0) / j as f64).powf(2.0 / 3.0);
                    if (a - ares).abs() <= w {
                        bad[i] |= 1;
                    }
                }
            }
            return;
        }
        // First-order flanks. ν is the distortion of the label to
        // guiding-centre map; ν times the guiding-centre excursion around
        // the ring predicts the amplitude of the second-order response that
        // the linear model lacks and the grid cannot interpolate.
        for i in 0..g.nrt {
            let a = g.a0 + i as f64 * g.dr;
            let (lo, hi) = (i.saturating_sub(1), (i + 1).min(g.nrt - 1));
            let (mut numax, mut amin, mut amax) = (0.0f64, f64::MAX, f64::MIN);
            for j in 0..g.na {
                let (m, ml, mh) = (&node_model[i * g.na + j], &node_model[lo * g.na + j], &node_model[hi * g.na + j]);
                if !m.ok || !ml.ok || !mh.ok {
                    numax = f64::INFINITY;
                    break;
                }
                numax = numax.max(((mh.abar - ml.abar) / ((hi - lo) as f64 * g.dr) - 1.0).abs());
                amin = amin.min(m.abar);
                amax = amax.max(m.abar);
            }
            let i2 = numax * 0.5 * (amax - amin) / a;
            ind[i] = i2;
            if !(numax <= self.cfg.nu_star) || !(i2 <= self.cfg.i2_star) {
                bad[i] |= 1;
            }
        }
        // Declared resonance bands (method v2e). Half-widths are relative
        // to the resonance radius and scale as mu^(2/3): the amplitude of
        // the unmodelled second-order response goes as mu^2 / delta^3.
        // First order j:(j-1) uses c1, second order p:(p-2) uses c2.
        let s = (mu / 1e-5).powf(2.0 / 3.0);
        for i in 0..g.nrt {
            let a = g.a0 + i as f64 * g.dr;
            for j in 2..40 {
                let ares = ((j as f64 - 1.0) / j as f64).powf(2.0 / 3.0);
                if (a / ares - 1.0).abs() <= self.cfg.c1 * s {
                    bad[i] |= 1;
                }
            }
            for p in (5..60).step_by(2) {
                let ares = ((p as f64 - 2.0) / p as f64).powf(2.0 / 3.0);
                if (a / ares - 1.0).abs() <= self.cfg.c2 * s {
                    bad[i] |= 1;
                }
            }
        }
    }
}

#[derive(Default, Clone)]
struct Acc {
    pos: Vec<f64>,
    vel: Vec<f64>,
    da: Vec<f64>,
    de: Vec<f64>,
    dth: Vec<f64>,
    se: f64,
    ss: f64,
    sve: f64,
    svs: f64,
    over: usize,
}
impl Acc {
    fn push(&mut self, ctx: &Ctx, ic: [f64; 4], truth: [f64; 4], hyb: [f64; 4], t: f64) {
        let r0 = ic[0];
        let vc = r0.powf(-0.5);
        let (ct, ch, cn) = (to_cart(truth), to_cart(hyb), nomoon(ic, t));
        let e2 = (ct[0] - ch[0]).powi(2) + (ct[1] - ch[1]).powi(2);
        let s2 = (ct[0] - cn[0]).powi(2) + (ct[1] - cn[1]).powi(2);
        let ve2 = (ct[2] - ch[2]).powi(2) + (ct[3] - ch[3]).powi(2);
        let vs2 = (ct[2] - cn[2]).powi(2) + (ct[3] - cn[3]).powi(2);
        self.pos.push(e2.sqrt() / r0);
        self.vel.push(ve2.sqrt() / vc);
        self.se += e2;
        self.ss += s2;
        self.sve += ve2;
        self.svs += vs2;
        let ((at, et), (ah, eh)) = (a_e(truth), a_e(hyb));
        self.da.push(((ah - at) / at).abs());
        self.de.push((eh - et).abs());
        let d = [hyb[0] - truth[0], wrap(hyb[1] - truth[1]), hyb[2] - truth[2], hyb[3] - truth[3]];
        self.dth.push(d[1].abs());
        if !(ctx.norm(r0, d) <= ctx.cfg.tol) {
            self.over += 1;
        }
    }
    fn row(&mut self) -> String {
        let n = self.pos.len();
        let (p50, p99, pmax) = stats(&mut self.pos);
        let (_, v99, vmax) = stats(&mut self.vel);
        let (_, a99, amax) = stats(&mut self.da);
        let (_, e99, emax) = stats(&mut self.de);
        let (_, t99, tmax) = stats(&mut self.dth);
        let rs = if self.ss > 0.0 { (self.se / self.ss).sqrt() } else { 0.0 };
        let rv = if self.svs > 0.0 { (self.sve / self.svs).sqrt() } else { 0.0 };
        format!(
            "{n}\t{p50:.3e}\t{p99:.3e}\t{pmax:.3e}\t{rs:.3e}\t{v99:.3e}\t{vmax:.3e}\t{rv:.3e}\t{a99:.3e}\t{amax:.3e}\t{e99:.3e}\t{emax:.3e}\t{t99:.3e}\t{tmax:.3e}\t{}",
            self.over
        )
    }
}

pub const HEADER: &str = "label\tt\tsubset\tn\tpos_p50\tpos_p99\tpos_max\trms_over_signal\tvel_p99\tvel_max\tvrms_over_signal\tda_p99\tda_max\tde_p99\tde_max\tdth_p99\tdth_max\tn_over_tol";

pub fn run(cfg: &Config) -> String {
    let t_start = Instant::now();
    let th = cfg.threads;
    let mut fc = Forcing::new(0.38, 0.975, 2.5e-4, th);
    let mut tlog = String::new();
    if cfg.model != 0 {
        let mut mus = vec![cfg.mu0];
        for e in &cfg.edits {
            if !mus.contains(&e.1) {
                mus.push(e.1);
            }
        }
        for mu in mus {
            let t = crate::po::PoTable::build(mu, (cfg.r_lo - 0.05).max(0.40), (cfg.r_hi + 0.05).min(0.96), cfg.tda, &fc, th);
            let _ = writeln!(tlog, "# {}: PO table mu={:e}: {} radii x ({} phases x 4 + {} phases x 8) values, {} failed, {:.1} MB f64, built in {:.2} s on {} threads ({:.2} ms per radius, thread time)", cfg.label, mu, t.na, crate::po::NPSI, crate::po::NQ, t.n_fail, t.bytes() as f64 / 1e6, t.gen_secs, th, t.gen_secs * th as f64 / t.na as f64 * 1e3);
            fc.po.push(t);
        }
        fc.mode = cfg.model;
    }
    let grid = Grid::new(cfg.r_lo, cfg.r_hi, cfg.nr, cfg.na);
    let grid_up = Grid { na: cfg.na * cfg.ups.max(1), ..grid };
    let ctx = Ctx { cfg, fc: &fc, grid, grid_up };
    let mut moon = Moon::new(cfg.mu0);
    let tp = 2.0 * PI;
    let mut out = String::new();
    let mut log = tlog;

    // Nodes.
    let nn = grid.n();
    let mut node_truth = Bodies::default();
    for k in 0..nn {
        let l = grid.label(k);
        node_truth.push_polar([l[0], l[1], 0.0, l[0].powf(-1.5)]);
    }
    let mut node_model = par_map(nn, th, |k| {
        let l = grid.label(k);
        TracerModel::fit([l[0], l[1], 0.0, l[0].powf(-1.5)], 0.0, &moon, &fc)
    });
    let mut probes = make_set(cfg.n_probe, cfg.probe_seed, cfg, &moon, &fc, if cfg.decide_probe { Some((grid, cfg.ppc)) } else { None });
    let mut audit = make_set(cfg.n_audit, cfg.seed, cfg, &moon, &fc, None);

    let mut bad = vec![0u8; grid.nrt];
    let mut ind = vec![0.0f64; grid.nrt];
    ctx.apriori(&node_model, &mut bad, cfg.mu0, &mut ind);
    for s in [&mut probes, &mut audit] {
        for i in 0..s.lab.len() {
            if ctx.cell_direct(&bad, grid.cell(s.lab[i][0])) || !s.model[i].ok {
                s.status[i] = 1;
            }
        }
    }
    let in_ring = |bad: &[u8]| (PAD..grid.nrt - PAD - 1).filter(|&c| ctx.cell_direct(bad, c)).count() as f64 / (grid.nrt - 2 * PAD - 1) as f64;
    let _ = writeln!(log, "# {}: nodes {} ({}x{} + pad), probes {}, audit {}, a-priori direct cells {:.3}", cfg.label, nn, cfg.nr, cfg.na, probes.lab.len(), cfg.n_audit, in_ring(&bad));

    let mut safety = cfg.safety;
    let mut edits = cfg.edits.clone();
    edits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut next_edit = 0usize;
    let mut t_prev = 0.0f64;
    let (mut integ_secs, mut recon_secs, mut recon_count) = (0.0f64, 0.0f64, 0usize);
    let mut cps: Vec<f64> = CHECKPOINTS.iter().copied().filter(|&c| c < cfg.t_end - 1e-9).collect();
    cps.push(cfg.t_end);

    let advance_all = |node_truth: &mut Bodies, probes: &mut Set, audit: &mut Set, moon: &Moon, t0: f64, t1: f64| {
        advance(node_truth, moon, t0, t1, cfg.node_steps, cfg.node_order4, th);
        for s in [probes, audit] {
            advance(&mut s.truth, moon, t0, t1, cfg.steps, cfg.order4, th);
            advance(&mut s.hyb, moon, t0, t1, cfg.steps, cfg.order4, th);
        }
    };
    // State a bulk tracer is handed over with: reconstructed, then pinned.
    let handover = |ctx: &Ctx, s: &Set, i: usize, t: f64, moon: &Moon, fld: &[[f64; 4]]| -> [f64; 4] {
        let st = ctx.reconstruct(&s.model[i], s.lab[i], t, moon, fld);
        if cfg.pin >= 1 { pin(st, t, moon, s.cj[i]) } else { st }
    };
    let promote = |ctx: &Ctx, s: &mut Set, bad: &[u8], t: f64, moon: &Moon, fld: &[[f64; 4]]| -> usize {
        let mut k = 0;
        for i in 0..s.lab.len() {
            if s.status[i] == 0 && ctx.cell_direct(bad, ctx.grid.cell(s.lab[i][0])) {
                let st = handover(ctx, s, i, t, moon, fld);
                s.slot[i] = s.hyb.len();
                s.hyb.push_polar(st);
                s.status[i] = 2;
                k += 1;
            }
        }
        k
    };

    let mut last_fld: Vec<[f64; 4]> = Vec::new();
    let mut last_est: Vec<(f64, f64)> = Vec::new();
    for &cp in &cps {
        let t_c = cp * tp;
        // Mass edits inside this interval.
        while next_edit < edits.len() && edits[next_edit].0 <= cp {
            let (te_p, mu_new) = edits[next_edit];
            let te = te_p * tp;
            let ti = Instant::now();
            advance_all(&mut node_truth, &mut probes, &mut audit, &moon, t_prev, te);
            integ_secs += ti.elapsed().as_secs_f64();
            let (f0, _) = ctx.node_field(&node_truth, &node_model, te, &moon);
            let fld = upsample(&f0, grid.nrt, grid.na, cfg.ups, th);
            let new_moon = moon.edited(te, mu_new);
            let new_node_model = par_map(nn, th, |k| TracerModel::fit(node_truth.polar(k), te, &new_moon, &fc));
            let mut newbad = bad.clone();
            ctx.apriori(&new_node_model, &mut newbad, mu_new, &mut ind);
            let mut n_prom = 0;
            for s in [&mut probes, &mut audit] {
                // Promote first (old models and field), then refit the
                // survivors from their handed-over states.
                n_prom += promote(&ctx, s, &newbad, te, &moon, &fld);
                let refit = par_map(s.lab.len(), th, |i| {
                    if s.status[i] != 0 {
                        return (s.model[i], [0.0; 4], 0.0);
                    }
                    let st = handover(&ctx, s, i, te, &moon, &fld);
                    // Chain the Jacobi constant: only the O(Δμ) change is
                    // evaluated at the (imperfect) reconstructed state.
                    let cj = s.cj[i] + jacobi(st, te, &new_moon) - jacobi(st, te, &moon);
                    (TracerModel::fit(st, te, &new_moon, &fc), st, cj)
                });
                for (i, (m, st, cj)) in refit.into_iter().enumerate() {
                    if s.status[i] == 0 {
                        s.cj[i] = cj;
                        if m.ok {
                            s.model[i] = m;
                        } else {
                            s.slot[i] = s.hyb.len();
                            s.hyb.push_polar(st);
                            s.status[i] = 2;
                            n_prom += 1;
                        }
                    }
                }
            }
            bad = newbad;
            node_model = new_node_model;
            moon = new_moon;
            t_prev = te;
            next_edit += 1;
            let _ = writeln!(log, "# {}: edit at {te_p} to mu={mu_new:e}: promoted {n_prom}, direct cells {:.3}", cfg.label, in_ring(&bad));
        }
        let ti = Instant::now();
        advance_all(&mut node_truth, &mut probes, &mut audit, &moon, t_prev, t_c);
        integ_secs += ti.elapsed().as_secs_f64();
        t_prev = t_c;

        let (f0, fok) = ctx.node_field(&node_truth, &node_model, t_c, &moon);
        let fld = upsample(&f0, grid.nrt, grid.na, cfg.ups, th);
        let est: Vec<(f64, f64)> = grid.estimate(&f0, &|i, d| ctx.fnorm(grid.a0 + i as f64 * grid.dr, d)).into_iter().map(|(e, q)| if cfg.est_raw { (e * q, q) } else { (e, q) }).collect();
        let bound = |c: usize, safety: f64| -> f64 { safety * est[c - 1].0.max(est[c].0).max(est[c + 1].0).max(est[c + 2].0) };

        // Metrics, before any promotion at this checkpoint.
        let tr = Instant::now();
        let hyb: Vec<[f64; 4]> = par_map(audit.lab.len(), th, |i| ctx.hybrid(&audit, i, t_c, &moon, &fld));
        let nb = audit.status.iter().filter(|&&s| s == 0).count();
        recon_secs += tr.elapsed().as_secs_f64();
        recon_count += nb;
        let (mut all, mut bulk, mut prom, mut mdl) = (Acc::default(), Acc::default(), Acc::default(), Acc::default());
        let (mut covered, mut ncov) = (0usize, 0usize);
        let mut ratio: Vec<f64> = Vec::new();
        for i in 0..audit.lab.len() {
            let tpol = audit.truth.polar(i);
            all.push(&ctx, audit.ic[i], tpol, hyb[i], t_c);
            match audit.status[i] {
                0 => {
                    bulk.push(&ctx, audit.ic[i], tpol, hyb[i], t_c);
                    mdl.push(&ctx, audit.ic[i], tpol, audit.model[i].eval(t_c, &moon, &fc), t_c);
                    let d = [hyb[i][0] - tpol[0], wrap(hyb[i][1] - tpol[1]), hyb[i][2] - tpol[2], hyb[i][3] - tpol[3]];
                    ncov += 1;
                    let (e, b1) = (ctx.norm(audit.ic[i][0], d), bound(grid.cell(audit.lab[i][0]), 1.0));
                    ratio.push(e / b1.max(1e-300));
                    if e <= b1 * safety {
                        covered += 1;
                    }
                }
                2 => prom.push(&ctx, audit.ic[i], tpol, hyb[i], t_c),
                _ => {}
            }
        }
        let n = audit.lab.len() as f64;
        let f1 = audit.status.iter().filter(|&&s| s == 1).count() as f64 / n;
        let f2 = audit.status.iter().filter(|&&s| s == 2).count() as f64 / n;
        let _ = writeln!(out, "{}\t{cp}\tall\t{}", cfg.label, all.row());
        let _ = writeln!(out, "{}\t{cp}\tbulk\t{}", cfg.label, bulk.row());
        let _ = writeln!(out, "{}\t{cp}\tpromoted\t{}", cfg.label, prom.row());
        let _ = writeln!(out, "{}\t{cp}\tmodel_only_bulk\t{}", cfg.label, mdl.row());

        // Comparators: the EXP-018 circular-reference displacement field.
        if cfg.sigma_e == 0.0 {
            let d: Vec<[f64; 2]> = (0..nn)
                .map(|k| {
                    let l = grid.label(k);
                    let (sb, cb) = (l[1] + l[0].powf(-1.5) * t_c).sin_cos();
                    let (x, y) = (node_truth.x[k], node_truth.y[k]);
                    [x * cb + y * sb - l[0], -x * sb + y * cb]
                })
                .collect();
            for &(sr, sa) in &cfg.strides {
                let (mut ra, mut rb) = (Acc::default(), Acc::default());
                for i in 0..audit.lab.len() {
                    let l = audit.lab[i];
                    let v = grid.interp(&d, l, sr, sa);
                    let (sb, cb) = (l[1] + l[0].powf(-1.5) * t_c).sin_cos();
                    let tpol = audit.truth.polar(i);
                    let (x, y) = ((l[0] + v[0]) * cb - v[1] * sb, (l[0] + v[0]) * sb + v[1] * cb);
                    // Position-only method: reuse the truth velocity so only position columns are meaningful.
                    let tc = to_cart(tpol);
                    let rp = to_polar([x, y, tc[2], tc[3]]);
                    ra.push(&ctx, audit.ic[i], tpol, rp, t_c);
                    if audit.status[i] == 0 {
                        rb.push(&ctx, audit.ic[i], tpol, rp, t_c);
                    }
                }
                let (cr, ca) = ((cfg.nr - 1) / sr + 1, cfg.na / sa);
                let _ = writeln!(out, "{}\t{cp}\tR1_{cr}x{ca}_all\t{}", cfg.label, ra.row());
                let _ = writeln!(out, "{}\t{cp}\tR1_{cr}x{ca}_bulk\t{}", cfg.label, rb.row());
            }
        }

        if cfg.dens {
            density(&ctx, &audit, &hyb, cp, &mut log);
        }

        // Decisions: invalid nodes, estimator flags, probe checks, promotion.
        let mut n_viol = 0usize;
        let mut n_flag = 0usize;
        if cfg.online && cfg.decide_probe {
            // Method v2d: decisions come only from independent probes,
            // stratified per radial cell. A cell is flagged when any probe
            // in it or in an adjacent cell exceeds the trigger. A node whose
            // refit fails flags its stencil. The node estimator is reported
            // but not used.
            for i in PAD - 1..=grid.nrt - PAD {
                if bad[i] & 1 == 0 && (0..grid.na).any(|j| !fok[i * grid.na + j]) {
                    bad[i] |= 1;
                    n_flag += 1;
                }
            }
            let perr: Vec<(usize, f64)> = par_map(probes.lab.len(), th, |i| {
                if probes.status[i] != 0 {
                    return (0, 0.0);
                }
                let h = ctx.hybrid(&probes, i, t_c, &moon, &fld);
                let p = probes.truth.polar(i);
                (grid.cell(probes.lab[i][0]), ctx.norm(probes.ic[i][0], [h[0] - p[0], wrap(h[1] - p[1]), h[2] - p[2], h[3] - p[3]]))
            });
            let mut cmax = vec![0.0f64; grid.nrt];
            for (i, &(c, e)) in perr.iter().enumerate() {
                if probes.status[i] == 0 {
                    cmax[c] = cmax[c].max(if e.is_finite() { e } else { f64::INFINITY });
                }
            }
            for c in 1..grid.nrt - 1 {
                if bad[c] & 2 == 0 && cmax[c - 1].max(cmax[c]).max(cmax[c + 1]) > cfg.trig * cfg.tol {
                    bad[c] |= 2;
                    n_viol += 1;
                }
            }
        } else if cfg.online {
            for i in PAD - 1..=grid.nrt - PAD {
                let invalid = (0..grid.na).any(|j| !fok[i * grid.na + j]);
                if bad[i] & 1 == 0 && (invalid || safety * est[i].0 > cfg.trig * cfg.tol) {
                    bad[i] |= 1;
                    n_flag += 1;
                }
            }
            let perr: Vec<(usize, f64)> = par_map(probes.lab.len(), th, |i| {
                if probes.status[i] != 0 {
                    return (0, 0.0);
                }
                let h = ctx.hybrid(&probes, i, t_c, &moon, &fld);
                let p = probes.truth.polar(i);
                (grid.cell(probes.lab[i][0]), ctx.norm(probes.ic[i][0], [h[0] - p[0], wrap(h[1] - p[1]), h[2] - p[2], h[3] - p[3]]))
            });
            // Probes calibrate the estimator (v2c): the safety factor is
            // raised to cover the worst probe whose error is large enough
            // to matter. A probe flags cells only by its actual error.
            let mut need = safety;
            for (i, &(c, e)) in perr.iter().enumerate() {
                if probes.status[i] != 0 {
                    continue;
                }
                if e > 0.1 * cfg.tol && !(e <= bound(c, safety)) {
                    n_viol += 1;
                    need = need.max(1.5 * e / bound(c, 1.0).max(1e-300));
                }
                if !(e <= cfg.trig * cfg.tol) {
                    for k in c - 1..=c + 2 {
                        bad[k] |= 1;
                    }
                }
            }
            if need > safety && !cfg.est_raw {
                safety = need.min(64.0);
                for i in PAD - 1..=grid.nrt - PAD {
                    if bad[i] & 1 == 0 && safety * est[i].0 > cfg.trig * cfg.tol {
                        bad[i] |= 1;
                        n_flag += 1;
                    }
                }
            }
        }
        let p_prom = promote(&ctx, &mut probes, &bad, t_c, &moon, &fld);
        let a_prom = promote(&ctx, &mut audit, &bad, t_c, &moon, &fld);
        let (r50, r99, rmax) = stats(&mut ratio);
        let _ = writeln!(
            log,
            "# {}: t={cp}: direct0 {f1:.4} promoted {f2:.4} | bulk coverage {:.4} | actual/estimate p50 {r50:.2} p99 {r99:.2} max {rmax:.2} | est flags {n_flag}, probe violations {n_viol}, safety {safety:.2} | promoted now: probes {p_prom}, audit {a_prom} | direct cells {:.3}",
            cfg.label,
            if ncov > 0 { covered as f64 / ncov as f64 } else { 1.0 },
            in_ring(&bad)
        );
        last_fld = f0;
        last_est = est;
    }

    if cfg.prof {
        for i in 0..grid.nrt {
            let mut mx = [0.0f64; 4];
            for j in 0..grid.na {
                for k in 0..4 {
                    mx[k] = mx[k].max(last_fld[i * grid.na + j][k].abs());
                }
            }
            let _ = writeln!(log, "# PROF\t{:.5}\t{}\t{:.3e}\t{:.2}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}", grid.a0 + i as f64 * grid.dr, bad[i], last_est[i].0, last_est[i].1, mx[0], mx[1], mx[2], mx[3], ind[i]);
        }
        // Raw node field along radius at two fixed angles.
        for i in 0..grid.nrt {
            let (f0, f5) = (last_fld[i * grid.na], last_fld[i * grid.na + 5]);
            let _ = writeln!(log, "# NF\t{:.5}\t{:.6e}\t{:.6e}\t{:.6e}\t{:.6e}", grid.a0 + i as f64 * grid.dr, f0[3], f5[3], f0[0], f5[0]);
        }
        // Per-tracer errors of bulk audit tracers at the last checkpoint:
        // label, radial and along-track error, a and e error, model-only
        // along-track error, interpolated field value.
        let fld = upsample(&last_fld, grid.nrt, grid.na, cfg.ups, th);
        for i in 0..audit.lab.len() {
            if audit.status[i] != 0 {
                continue;
            }
            let tpol = audit.truth.polar(i);
            let h = ctx.hybrid(&audit, i, t_prev, &moon, &fld);
            let m = audit.model[i].eval(t_prev, &moon, &fc);
            let d = grid_up.interp(&fld, audit.lab[i], 1, 1);
            let ((at, et), (ah, eh)) = (a_e(tpol), a_e(h));
            let _ = writeln!(
                log,
                "# TR\t{:.6}\t{:.5}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.3e}\t{:.4}\t{:.4e}",
                audit.lab[i][0],
                audit.lab[i][1],
                (h[0] - tpol[0]) / tpol[0],
                wrap(h[1] - tpol[1]),
                (ah - at) / at,
                eh - et,
                wrap(m[1] - tpol[1]),
                d[0],
                d[3],
                ctx.norm(audit.ic[i][0], [h[0] - tpol[0], wrap(h[1] - tpol[1]), h[2] - tpol[2], h[3] - tpol[3]]),
                ctx.norm(audit.ic[i][0], [m[0] - tpol[0], wrap(m[1] - tpol[1]), m[2] - tpol[2], m[3] - tpol[3]]),
                wrap(tpol[1] - moon.lon(t_prev)),
                audit.model[i].e
            );
        }
    }
    if cfg.demote_test {
        demote(&ctx, &audit, &moon, t_prev, &mut log);
    }

    let steps_total = (nn + probes.lab.len() + audit.lab.len()) as f64 * cfg.t_end * cfg.steps as f64 * 3.0;
    let _ = writeln!(
        log,
        "# {}: wall {:.1}s | integration {:.1}s ({:.1} ns per tracer sub-step, {} threads) | reconstruction {:.2} us per tracer (CPU f64, thread-seconds)",
        cfg.label,
        t_start.elapsed().as_secs_f64(),
        integ_secs,
        integ_secs * th as f64 / steps_total * 1e9,
        th,
        if recon_count > 0 { recon_secs * th as f64 / recon_count as f64 * 1e6 } else { 0.0 }
    );
    format!("{log}{out}")
}

/// Radial density, lane depth and eccentricity-profile fidelity of the
/// hybrid ensemble against direct integration of the same tracers.
fn density(ctx: &Ctx, audit: &Set, hyb: &[[f64; 4]], cp: f64, log: &mut String) {
    let cfg = ctx.cfg;
    let (lo, bw) = (cfg.r_lo - 0.03, 0.001);
    let nb = ((cfg.r_hi - cfg.r_lo + 0.06) / bw).round() as usize;
    let bin = |r: f64| (((r - lo) / bw).floor() as isize).clamp(0, nb as isize - 1) as usize;
    let (mut ct, mut ch) = (vec![0.0f64; nb], vec![0.0f64; nb]);
    let (mut et, mut eh, mut en) = (vec![0.0f64; nb], vec![0.0f64; nb], vec![0.0f64; nb]);
    let mut moved = 0usize;
    for i in 0..audit.lab.len() {
        let tp = audit.truth.polar(i);
        let (bt, bh) = (bin(tp[0]), bin(hyb[i][0]));
        ct[bt] += 1.0;
        ch[bh] += 1.0;
        if bt != bh {
            moved += 1;
        }
        let b0 = bin(audit.ic[i][0]);
        let (e_t, e_h) = (a_e(tp).1, a_e(hyb[i]).1);
        if e_t.is_finite() && e_h.is_finite() {
            et[b0] += e_t;
            eh[b0] += e_h;
            en[b0] += 1.0;
        }
    }
    let (mut chi2, mut nz, mut zmax) = (0.0, 0usize, 0.0f64);
    let (mut ee, mut es) = (0.0, 0.0);
    for b in 0..nb {
        if ct[b] + ch[b] > 0.0 {
            chi2 += (ct[b] - ch[b]).powi(2) / (ct[b] + ch[b]);
            nz += 1;
            zmax = zmax.max((ct[b] - ch[b]).abs() / (ct[b] + ch[b]).sqrt());
        }
        if en[b] > 0.0 {
            ee += (et[b] - eh[b]).powi(2) / en[b];
            es += et[b].powi(2) / en[b];
        }
    }
    let _ = writeln!(
        log,
        "# {}: DENS t={cp}: tracers in a different 0.001 bin {moved} of {} | chi2/dof {:.4e} | max |dcount|/sqrt {:.3} | e-profile rel RMS diff {:.3e}",
        cfg.label,
        audit.lab.len(),
        chi2 / nz.max(1) as f64,
        zmax,
        (ee / es.max(1e-300)).sqrt()
    );
    for j in 2..9 {
        let ares = ((j as f64 - 1.0) / j as f64).powf(2.0 / 3.0);
        if ares < cfg.r_lo + 0.02 || ares > cfg.r_hi - 0.02 {
            continue;
        }
        let depth = |c: &[f64]| {
            let (mut mn, mut im) = (f64::MAX, 0usize);
            for b in bin(ares - 0.003)..=bin(ares + 0.003) {
                if c[b] < mn {
                    mn = c[b];
                    im = b;
                }
            }
            let mut refs: Vec<f64> = (bin(ares - 0.02)..=bin(ares + 0.02)).filter(|&b| (lo + (b as f64 + 0.5) * bw - ares).abs() >= 0.01).map(|b| c[b]).collect();
            let (med, _, _) = stats(&mut refs);
            (1.0 - mn / med.max(1.0), lo + (im as f64 + 0.5) * bw)
        };
        let ((dt, rt), (dh, rh)) = (depth(&ct), depth(&ch));
        let _ = writeln!(log, "# {}: LANE t={cp} {j}:{}: direct depth {:.4} at {:.4} | hybrid depth {:.4} at {:.4}", cfg.label, j - 1, dt, rt, dh, rh);
    }
}

/// Negative-result test: can a directly integrated tracer be handed back to
/// the model? Refit each direct tracer from its exact current state and see
/// how fast the model alone departs from its trajectory.
fn demote(ctx: &Ctx, audit: &Set, moon: &Moon, t_now: f64, log: &mut String) {
    let cfg = ctx.cfg;
    let ids: Vec<usize> = (0..audit.lab.len()).filter(|&i| audit.status[i] != 0).collect();
    let models = par_map(ids.len(), cfg.threads, |k| TracerModel::fit(audit.truth.polar(ids[k]), t_now, moon, ctx.fc));
    let mut b = Bodies::default();
    for &i in &ids {
        b.push_polar(audit.truth.polar(i));
    }
    let nfail = models.iter().filter(|m| !m.ok).count();
    let mut t = t_now;
    for dt in [5.0, 10.0, 25.0, 50.0] {
        let t1 = t_now + dt * 2.0 * PI;
        advance(&mut b, moon, t, t1, cfg.steps, true, cfg.threads);
        t = t1;
        let mut acc = Acc::default();
        for (k, &i) in ids.iter().enumerate() {
            if models[k].ok {
                acc.push(ctx, audit.ic[i], b.polar(k), models[k].eval(t1, moon, ctx.fc), t1);
            }
        }
        let _ = writeln!(log, "# {}: DEMOTE +{dt}: fit failed {nfail} of {} | {}", cfg.label, ids.len(), acc.row());
    }
}
