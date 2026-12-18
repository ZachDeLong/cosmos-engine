//! Probe P1 for independent review 001. See ../PROBE.md.
//! Exploratory, CPU f64, no engine code.
//! Usage: probe [mu] [threads] [epochs, comma separated] [lane half-width]
//! Defaults reproduce the declared run: 1e-5 4 10,25,50,100 0.005

use std::f64::consts::PI;

const R_IN: f64 = 0.55;
const R_OUT: f64 = 0.85;
const NR: usize = 129;
const NA: usize = 64;
const STEPS: usize = 2400;
static EPOCHS: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();
fn epochs() -> &'static [usize] {
    EPOCHS.get().expect("epochs set in main")
}
const NHOLD: usize = 4096;
const M_SAMP: usize = 512;
const M_MAX: usize = 120;

fn accel(x: f64, y: f64, t: f64, np: f64, mu: f64) -> (f64, f64) {
    let (s, c) = (np * t).sin_cos();
    let r2 = x * x + y * y;
    let r3 = r2 * r2.sqrt();
    let (dx, dy) = (c - x, s - y);
    let d2 = dx * dx + dy * dy;
    let d3 = d2 * d2.sqrt();
    (-x / r3 + mu * (dx / d3 - c), -y / r3 + mu * (dy / d3 - s))
}

/// RK4 from a circular planet-centred orbit; positions at each epoch.
fn integrate(a0: f64, th0: f64, np: f64, mu: f64, steps: usize) -> Vec<(f64, f64)> {
    let period = 2.0 * PI / np;
    let h = period / steps as f64;
    let v = a0.powf(-0.5);
    let (s0, c0) = th0.sin_cos();
    let mut q = [a0 * c0, a0 * s0, -v * s0, v * c0];
    let mut out = Vec::with_capacity(epochs().len());
    let mut k = 0usize;
    for &e in epochs().iter() {
        let target = e * steps;
        while k < target {
            let t = k as f64 * h;
            let f = |q: &[f64; 4], t: f64| {
                let (ax, ay) = accel(q[0], q[1], t, np, mu);
                [q[2], q[3], ax, ay]
            };
            let k1 = f(&q, t);
            let mut w = [0.0; 4];
            for i in 0..4 {
                w[i] = q[i] + 0.5 * h * k1[i];
            }
            let k2 = f(&w, t + 0.5 * h);
            for i in 0..4 {
                w[i] = q[i] + 0.5 * h * k2[i];
            }
            let k3 = f(&w, t + 0.5 * h);
            for i in 0..4 {
                w[i] = q[i] + h * k3[i];
            }
            let k4 = f(&w, t + h);
            for i in 0..4 {
                q[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
            }
            k += 1;
        }
        out.push((q[0], q[1]));
    }
    out
}

struct Trig {
    c: Vec<f64>,
    s: Vec<f64>,
}
impl Trig {
    fn new() -> Self {
        let c = (0..M_SAMP).map(|j| (2.0 * PI * j as f64 / M_SAMP as f64).cos()).collect();
        let s = (0..M_SAMP).map(|j| (2.0 * PI * j as f64 / M_SAMP as f64).sin()).collect();
        Self { c, s }
    }
}

/// Mean radial perturbing acceleration on the circle of radius a.
fn r0_of(a: f64, mu: f64, tg: &Trig) -> f64 {
    let mut acc = 0.0;
    for j in 0..M_SAMP {
        let (c, s) = (tg.c[j], tg.s[j]);
        let (dx, dy) = (1.0 - a * c, -a * s);
        let d3 = (dx * dx + dy * dy).powf(1.5);
        let (ax, ay) = (mu * (dx / d3 - 1.0), mu * (dy / d3));
        acc += ax * c + ay * s;
    }
    acc / M_SAMP as f64
}

/// Fourier coefficients of the perturbing acceleration around the circle:
/// f_r = R0 + 2 Σ rho_m cos mψ,  f_θ = −2 Σ tau_m sin mψ.
fn coeffs(a: f64, mu: f64, tg: &Trig) -> (f64, Vec<f64>, Vec<f64>) {
    let mut fr = vec![0.0; M_SAMP];
    let mut ft = vec![0.0; M_SAMP];
    for j in 0..M_SAMP {
        let (c, s) = (tg.c[j], tg.s[j]);
        let (dx, dy) = (1.0 - a * c, -a * s);
        let d3 = (dx * dx + dy * dy).powf(1.5);
        let (ax, ay) = (mu * (dx / d3 - 1.0), mu * (dy / d3));
        fr[j] = ax * c + ay * s;
        ft[j] = -ax * s + ay * c;
    }
    let r0 = fr.iter().sum::<f64>() / M_SAMP as f64;
    let mut rho = vec![0.0; M_MAX + 1];
    let mut tau = vec![0.0; M_MAX + 1];
    for m in 1..=M_MAX {
        let (mut sr, mut st) = (0.0, 0.0);
        for j in 0..M_SAMP {
            let idx = (m * j) % M_SAMP;
            sr += fr[j] * tg.c[idx];
            st -= ft[j] * tg.s[idx];
        }
        rho[m] = sr / M_SAMP as f64;
        tau[m] = st / M_SAMP as f64;
    }
    (r0, rho, tau)
}

struct Model {
    abar: f64,
    om: f64,
    kap: f64,
    w: f64,
    xh: Vec<f64>,
    eta: Vec<f64>,
    a_c: f64,
    b_s: f64,
    y0: f64,
    th0: f64,
    np: f64,
    converged: bool,
}

struct Trial {
    om: f64,
    kap: f64,
    w: f64,
    xh: Vec<f64>,
    eta: Vec<f64>,
    x0: f64,
    xd0: f64,
    y0: f64,
    yd0: f64,
}

fn trial(abar: f64, psi0: f64, np: f64, mu: f64, tg: &Trig) -> Trial {
    let (r0, rho, tau) = coeffs(abar, mu, tg);
    let eps = 1e-5 * abar;
    let dr0 = (r0_of(abar + eps, mu, tg) - r0_of(abar - eps, mu, tg)) / (2.0 * eps);
    let om2 = abar.powi(-3) - r0 / abar;
    let om = om2.sqrt();
    let kap = (abar.powi(-3) - dr0 - 3.0 * r0 / abar).sqrt();
    let w = om - np;
    let mut xh = vec![0.0; M_MAX + 1];
    let mut eta = vec![0.0; M_MAX + 1];
    let (mut x0, mut xd0, mut y0, mut yd0) = (0.0, 0.0, 0.0, 0.0);
    for m in 1..=M_MAX {
        let wm = m as f64 * w;
        xh[m] = (rho[m] + 2.0 * om * tau[m] / wm) / (kap * kap - wm * wm);
        eta[m] = (2.0 * om * xh[m] - tau[m] / wm) / wm;
        let (s, c) = (m as f64 * psi0).sin_cos();
        x0 += 2.0 * xh[m] * c;
        xd0 -= 2.0 * xh[m] * wm * s;
        y0 -= 2.0 * eta[m] * s;
        yd0 -= 2.0 * eta[m] * wm * c;
    }
    Trial { om, kap, w, xh, eta, x0, xd0, y0, yd0 }
}

impl Model {
    fn new(a0: f64, th0: f64, np: f64, mu: f64, tg: &Trig) -> Self {
        let n0 = a0.powf(-1.5);
        let g = |abar: f64| {
            let t = trial(abar, th0, np, mu, tg);
            let a_c = a0 - abar - t.x0;
            (t.om + (t.yd0 - 2.0 * t.om * a_c) / abar - n0, t)
        };
        let mut abar = a0;
        let (mut gv, mut t) = g(abar);
        let (mut best, mut best_g) = (abar, gv.abs());
        let mut converged = false;
        for _ in 0..40 {
            let step = -gv / (0.5 * t.om / abar);
            let step = step.clamp(-2e-3, 2e-3);
            abar += step;
            let r = g(abar);
            gv = r.0;
            t = r.1;
            if gv.abs() < best_g {
                best_g = gv.abs();
                best = abar;
            }
            if step.abs() < 1e-13 {
                converged = true;
                break;
            }
        }
        if !converged {
            abar = best;
            t = g(abar).1;
        }
        let a_c = a0 - abar - t.x0;
        let b_s = -t.xd0 / t.kap;
        Model {
            abar,
            om: t.om,
            kap: t.kap,
            w: t.w,
            xh: t.xh,
            eta: t.eta,
            a_c,
            b_s,
            y0: t.y0,
            th0,
            np,
            converged,
        }
    }

    fn forced(&self, psi: f64) -> (f64, f64) {
        let (mut xf, mut yf) = (0.0, 0.0);
        for m in 1..=M_MAX {
            let (s, c) = (m as f64 * psi).sin_cos();
            xf += 2.0 * self.xh[m] * c;
            yf -= 2.0 * self.eta[m] * s;
        }
        (xf, yf)
    }

    /// (r, θ) at time t. `feedback` re-evaluates the forced terms at the
    /// model's own perturbed longitude.
    fn eval(&self, t: f64, feedback: bool) -> (f64, f64) {
        let (sk, ck) = (self.kap * t).sin_cos();
        let free_r = self.a_c * ck + self.b_s * sk;
        let free_y = -(2.0 * self.om / self.kap) * (self.a_c * sk - self.b_s * (ck - 1.0));
        let psi = self.th0 + self.w * t;
        let (mut xf, mut yf) = self.forced(psi);
        let mut th = self.th0 + self.om * t + (yf - self.y0 + free_y) / self.abar;
        if feedback {
            let psi2 = th - self.np * t;
            let f = self.forced(psi2);
            xf = f.0;
            yf = f.1;
            th = self.th0 + self.om * t + (yf - self.y0 + free_y) / self.abar;
        }
        (self.abar + xf + free_r, th)
    }
}

fn splitmix(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

fn lagrange(s: f64) -> [f64; 4] {
    [
        -s * (s - 1.0) * (s - 2.0) / 6.0,
        (s + 1.0) * (s - 1.0) * (s - 2.0) / 2.0,
        -(s + 1.0) * s * (s - 2.0) / 2.0,
        (s + 1.0) * s * (s - 1.0) / 6.0,
    ]
}

fn wrap(x: f64) -> f64 {
    let mut y = x % (2.0 * PI);
    if y > PI {
        y -= 2.0 * PI;
    }
    if y <= -PI {
        y += 2.0 * PI;
    }
    y
}

/// 4×4 interpolation of a two-component node field at label (r, th).
fn interp(field: &[(f64, f64)], r: f64, th: f64) -> (f64, f64) {
    let dr = (R_OUT - R_IN) / (NR - 1) as f64;
    let u = (r - R_IN) / dr;
    let i0 = (u.floor() as isize).clamp(0, NR as isize - 2);
    let wr = lagrange(u - i0 as f64);
    let v = th.rem_euclid(2.0 * PI) / (2.0 * PI) * NA as f64;
    let j0 = v.floor() as isize;
    let wa = lagrange(v - j0 as f64);
    let (mut a, mut b) = (0.0, 0.0);
    for (di, wri) in wr.iter().enumerate() {
        let i = (i0 + di as isize) as usize; // node index offset by the margin ring
        for (dj, waj) in wa.iter().enumerate() {
            let j = (j0 + dj as isize - 1).rem_euclid(NA as isize) as usize;
            let f = field[i * NA + j];
            a += wri * waj * f.0;
            b += wri * waj * f.1;
        }
    }
    (a, b)
}

#[derive(Default, Clone)]
struct Acc {
    errs: Vec<f64>,
    se: f64,
    ss: f64,
}
impl Acc {
    fn push(&mut self, err: f64, sig: f64, r0: f64) {
        self.errs.push(err / r0);
        self.se += err * err;
        self.ss += sig * sig;
    }
    fn report(&mut self) -> String {
        if self.errs.is_empty() {
            return "      n/a".into();
        }
        self.errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p99 = self.errs[((self.errs.len() as f64 * 0.99) as usize).min(self.errs.len() - 1)];
        let worst = *self.errs.last().unwrap();
        format!(
            "p99 {:9.5}%  worst {:9.5}%  rms/signal {:8.4}%",
            100.0 * p99,
            100.0 * worst,
            100.0 * (self.se / self.ss).sqrt()
        )
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mu: f64 = args.get(1).map(|s| s.parse().unwrap()).unwrap_or(1e-5);
    let threads: usize = args.get(2).map(|s| s.parse().unwrap()).unwrap_or(4);
    let ep: Vec<usize> = args
        .get(3)
        .map(|s| s.split(',').map(|x| x.parse().unwrap()).collect())
        .unwrap_or_else(|| vec![10, 25, 50, 100]);
    EPOCHS.set(ep).unwrap();
    let lane_half: f64 = args.get(4).map(|s| s.parse().unwrap()).unwrap_or(0.005);
    let np = (1.0 + mu).sqrt();
    let period = 2.0 * PI / np;
    let tg = Trig::new();

    // Labels: grid nodes (with one margin ring each side), then holdouts.
    let dr = (R_OUT - R_IN) / (NR - 1) as f64;
    let mut labels: Vec<(f64, f64)> = Vec::new();
    for i in 0..NR + 2 {
        for j in 0..NA {
            labels.push((R_IN + (i as f64 - 1.0) * dr, 2.0 * PI * j as f64 / NA as f64));
        }
    }
    let ngrid = labels.len();
    let mut seed = 31415926u64;
    for _ in 0..NHOLD {
        let u = splitmix(&mut seed);
        let v = splitmix(&mut seed);
        labels.push(((u * (R_OUT * R_OUT - R_IN * R_IN) + R_IN * R_IN).sqrt(), 2.0 * PI * v));
    }

    // Truth.
    let chunk = labels.len().div_ceil(threads);
    let mut truth: Vec<Vec<(f64, f64)>> = Vec::with_capacity(labels.len());
    std::thread::scope(|sc| {
        let hs: Vec<_> = labels
            .chunks(chunk)
            .map(|c| sc.spawn(move || c.iter().map(|&(a, th)| integrate(a, th, np, mu, STEPS)).collect::<Vec<_>>()))
            .collect();
        for h in hs {
            truth.extend(h.join().unwrap());
        }
    });

    // Convergence of the truth on 256 holdouts.
    let mut conv: f64 = 0.0;
    std::thread::scope(|sc| {
        let sub = &labels[ngrid..ngrid + 256];
        let hs: Vec<_> = sub
            .chunks(256usize.div_ceil(threads))
            .map(|c| sc.spawn(move || c.iter().map(|&(a, th)| integrate(a, th, np, mu, 2 * STEPS)).collect::<Vec<_>>()))
            .collect();
        let mut k = 0;
        for h in hs {
            for fine in h.join().unwrap() {
                let (a, _) = sub[k];
                for (e, f) in fine.iter().enumerate() {
                    let c = truth[ngrid + k][e];
                    conv = conv.max(((c.0 - f.0).powi(2) + (c.1 - f.1).powi(2)).sqrt() / a);
                }
                k += 1;
            }
        }
    });

    // Models for every label.
    let mut models: Vec<Model> = Vec::with_capacity(labels.len());
    std::thread::scope(|sc| {
        let tg = &tg;
        let hs: Vec<_> = labels
            .chunks(chunk)
            .map(|c| sc.spawn(move || c.iter().map(|&(a, th)| Model::new(a, th, np, mu, tg)).collect::<Vec<_>>()))
            .collect();
        for h in hs {
            models.extend(h.join().unwrap());
        }
    });
    let unconverged = models[ngrid..].iter().filter(|m| !m.converged).count();

    let res = [
        (0.5f64).powf(2.0 / 3.0),
        (2.0f64 / 3.0).powf(2.0 / 3.0),
        (0.75f64).powf(2.0 / 3.0),
    ];
    let in_lane = |a: f64| res.iter().any(|&r| (a - r).abs() <= lane_half);

    println!("probe P1  mu={mu:e}  steps/period={STEPS}  grid={NR}x{NA} (+margin, {ngrid} trajectories)  holdouts={NHOLD}");
    println!("truth convergence (256 holdouts, {STEPS} vs {} steps): max normalized difference {conv:.3e}", 2 * STEPS);
    println!("model root-find not converged on {unconverged} of {NHOLD} holdouts");
    let nlane = labels[ngrid..].iter().filter(|l| in_lane(l.0)).count();
    println!("holdouts in lane bands: {nlane}\n");

    for (e, &ep) in epochs().iter().enumerate() {
        let t = ep as f64 * period;
        // Node fields.
        let mut f_r1 = Vec::with_capacity(ngrid);
        let mut f_t2 = Vec::with_capacity(ngrid);
        for k in 0..ngrid {
            let (a, th) = labels[k];
            let (x, y) = truth[k][e];
            let b = th + a.powf(-1.5) * t;
            let (sb, cb) = b.sin_cos();
            f_r1.push((x * cb + y * sb - a, -x * sb + y * cb));
            let (rm, thm) = models[k].eval(t, false);
            f_t2.push(((x * x + y * y).sqrt() - rm, wrap(y.atan2(x) - thm)));
        }
        let names = ["R1 control ", "T1 model   ", "T1+ feedbk ", "T2 residual"];
        let mut all = vec![Acc::default(); 4];
        let mut bulk = vec![Acc::default(); 4];
        let mut lane = vec![Acc::default(); 4];
        for k in ngrid..labels.len() {
            let (a, th) = labels[k];
            let (x, y) = truth[k][e];
            let b = th + a.powf(-1.5) * t;
            let (sb, cb) = b.sin_cos();
            let sig = ((x - a * cb).powi(2) + (y - a * sb).powi(2)).sqrt();
            let mut errs = [0.0; 4];
            let d = interp(&f_r1, a, th);
            let (xr, yr) = ((a + d.0) * cb - d.1 * sb, (a + d.0) * sb + d.1 * cb);
            errs[0] = ((x - xr).powi(2) + (y - yr).powi(2)).sqrt();
            let (rm, thm) = models[k].eval(t, false);
            errs[1] = ((x - rm * thm.cos()).powi(2) + (y - rm * thm.sin()).powi(2)).sqrt();
            let (rf, thf) = models[k].eval(t, true);
            errs[2] = ((x - rf * thf.cos()).powi(2) + (y - rf * thf.sin()).powi(2)).sqrt();
            let c = interp(&f_t2, a, th);
            let (r2, th2) = (rm + c.0, thm + c.1);
            errs[3] = ((x - r2 * th2.cos()).powi(2) + (y - r2 * th2.sin()).powi(2)).sqrt();
            for i in 0..4 {
                all[i].push(errs[i], sig, a);
                if in_lane(a) {
                    lane[i].push(errs[i], sig, a);
                } else {
                    bulk[i].push(errs[i], sig, a);
                }
            }
        }
        println!("== {ep} moon periods");
        for i in 0..4 {
            println!("{} all   {}", names[i], all[i].report());
            println!("{} bulk  {}", names[i], bulk[i].report());
            println!("{} lanes {}", names[i], lane[i].report());
        }
        println!();
    }
}
