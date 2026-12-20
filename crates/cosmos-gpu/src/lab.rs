//! Precision lab (docs/validation/fp32-precision-protocol.md, Part 1).
//!
//! The polar Wisdom–Holman step of [`crate::wh::wh_polar`], computed in f64
//! registers, with each arithmetic component switchable at compile time
//! between the baseline f32 code and f64:
//!
//! * **C** clock — u32 turn counter with a 24-bit f32 angle, or the exact
//!   f64 uniform-motion angle θ₀ + k·h;
//! * **P** phase accumulation — φ += Δz + corr in f32 or f64;
//! * **V** velocity update — u, w += kick in f32 or f64;
//! * **D** Kepler drift — the residual solve and reconstruction, f32 with
//!   hardware transcendentals or f64 with [`crate::math64`];
//! * **K** perturbation kick — tracer angle, trig and moon acceleration;
//! * **I** parameters and initial state — r₀, v_c, h, Δt/v_c (and the
//!   initial u, w, set on the host) rounded to f32 or exact.
//!
//! In f32 mode a component casts its inputs to f32 and runs the baseline's
//! f32 expressions, so with every switch off the lab reproduces the baseline
//! (checked by a test). Outputs are f64 Cartesian: no readback rounding.
//! This kernel is for attribution, not production; its timing includes the
//! f64 carrier.

#![allow(clippy::eq_op, clippy::manual_clamp)]

use crate::context::{Client, GpuContext};
use crate::math64::{atan64, reduce_2pi, sincos64};
use crate::wh::{CUBE, GpuWhError, MAX_NEWTON, arg};
use cosmos_core::scenario::Scenario;
use cosmos_reference::wh::{TwoBody, WhTracers};
use cubecl::prelude::*;
use cubecl::server::Handle;

/// Component precisions; `true` means f64.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LabCfg {
    pub clock: bool,
    pub phase: bool,
    pub vel: bool,
    pub drift: bool,
    pub kick: bool,
    pub param: bool,
}

impl LabCfg {
    pub const ALL32: LabCfg = LabCfg {
        clock: false,
        phase: false,
        vel: false,
        drift: false,
        kick: false,
        param: false,
    };
    pub const ALL64: LabCfg = LabCfg {
        clock: true,
        phase: true,
        vel: true,
        drift: true,
        kick: true,
        param: true,
    };

    /// Components by protocol letter.
    pub const LETTERS: [char; 6] = ['C', 'P', 'V', 'D', 'K', 'I'];

    pub fn get(&self, c: char) -> bool {
        match c {
            'C' => self.clock,
            'P' => self.phase,
            'V' => self.vel,
            'D' => self.drift,
            'K' => self.kick,
            'I' => self.param,
            _ => panic!("component {c}"),
        }
    }

    /// Copy with the listed components set to `f64`.
    pub fn with(mut self, letters: &str, f64: bool) -> Self {
        for c in letters.chars() {
            match c {
                'C' => self.clock = f64,
                'P' => self.phase = f64,
                'V' => self.vel = f64,
                'D' => self.drift = f64,
                'K' => self.kick = f64,
                'I' => self.param = f64,
                _ => panic!("component {c}"),
            }
        }
        self
    }

    pub fn label(&self) -> String {
        Self::LETTERS
            .iter()
            .map(|&c| format!("{c}{}", if self.get(c) { 64 } else { 32 }))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

const TURN24: f32 = std::f32::consts::TAU / 16_777_216.0;
const PI32: f32 = std::f32::consts::PI;

/// Baseline clock angle (copy of the private helper in `wh`).
#[cube]
fn turn_angle32(base: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    f32::cast_from(shifted) * TURN24 - PI32
}

#[cube]
fn r32(x: f64) -> f64 {
    f64::cast_from(f32::cast_from(x))
}

/// Clock angle at step k: baseline f32 (as f64), or exact and reduced.
#[cube]
fn clock_angle(turn0: u32, rate: u32, th0: f64, h: f64, k: u32, #[comptime] c64: bool) -> f64 {
    if c64 {
        reduce_2pi(th0 + f64::cast_from(k) * h)
    } else {
        f64::cast_from(turn_angle32(turn0 + k * rate))
    }
}

/// Kick acceleration projected on (radial, tangential) before the Δt/v_c
/// factor, with (cos θ, sin θ, r). Moon (x, y, G m, G m/|r|³). The factor
/// is applied in [`vel_add`], so the f32 update keeps the baseline's
/// expression shape `u += (a_x c + a_y s)·h_k` (and its FMA contraction).
#[cube]
#[allow(clippy::too_many_arguments)]
fn kick(
    thc: f64,
    ph: f64,
    r0: f64,
    dr: f64,
    mx: f64,
    my: f64,
    mgm: f64,
    mind: f64,
    #[comptime] k64: bool,
) -> (f64, f64, f64, f64, f64) {
    if k64 {
        let (s, c) = sincos64(thc + ph);
        let rr = r0 * (1.0f64 + dr);
        let dx = mx - rr * c;
        let dy = my - rr * s;
        let d2 = dx * dx + dy * dy;
        let mut ax = 0.0f64;
        let mut ay = 0.0f64;
        if mgm > 0.0 {
            let g = mgm / (d2 * f64::sqrt(d2));
            ax = dx * g - mx * mind;
            ay = dy * g - my * mind;
        }
        (ax * c + ay * s, ay * c - ax * s, c, s, rr)
    } else {
        let th = f32::cast_from(thc) + f32::cast_from(ph);
        let c32 = f32::cos(th);
        let s32 = f32::sin(th);
        let rr32 = f32::cast_from(r0) * (1.0f32 + f32::cast_from(dr));
        let mx32 = f32::cast_from(mx);
        let my32 = f32::cast_from(my);
        let dx = mx32 - rr32 * c32;
        let dy = my32 - rr32 * s32;
        let d2 = dx * dx + dy * dy;
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        if f32::cast_from(mgm) > 0.0 {
            let g = f32::cast_from(mgm) / (d2 * f32::sqrt(d2));
            let mi = f32::cast_from(mind);
            ax = dx * g - mx32 * mi;
            ay = dy * g - my32 * mi;
        }
        (
            f64::cast_from(ax * c32 + ay * s32),
            f64::cast_from(ay * c32 - ax * s32),
            f64::cast_from(c32),
            f64::cast_from(s32),
            f64::cast_from(rr32),
        )
    }
}

#[cube]
fn vel_add(x: f64, p: f64, hk: f64, #[comptime] v64: bool) -> f64 {
    if v64 {
        x + p * hk
    } else {
        f64::cast_from(f32::cast_from(x) + f32::cast_from(p) * f32::cast_from(hk))
    }
}

#[cube]
fn phase_add(ph: f64, dz: f64, corr: f64, #[comptime] p64: bool) -> f64 {
    if p64 {
        ph + dz + corr
    } else {
        f64::cast_from(f32::cast_from(ph) + f32::cast_from(dz) + f32::cast_from(corr))
    }
}

/// Residual Kepler drift in f32, the baseline's expressions verbatim.
/// Returns (δr', u', w', Δz, corr, iterations, ok).
#[cube]
fn drift32(dr: f32, u: f32, w: f32, h: f32) -> (f32, f32, f32, f32, f32, u32, bool) {
    let r1 = 1.0f32 + dr;
    let dv = 2.0f32 * w + w * w + u * u;
    let di = -2.0f32 * dr / r1 - dv;
    let ia = 1.0f32 + di;
    let mut ok = ia > 0.0;
    let root = f32::sqrt(ia);
    let ec = dr + r1 * dv;
    let es = r1 * u * root;
    let dm = h * (di * root + di / (root + 1.0f32));
    let mut dz = dm;
    let mut iters = 0u32;
    let mut conv = false;
    if ok {
        for _ in 0..MAX_NEWTON {
            if !conv {
                let sn = f32::sin(h + dz);
                let cs = f32::cos(h + dz);
                let delta = (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                dz -= delta;
                iters += 1;
                if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                    conv = true;
                }
            }
        }
    }
    ok = ok && conv;
    let mut rp = 0.0f32;
    let mut up = 0.0f32;
    let mut wp = 0.0f32;
    let mut corr = 0.0f32;
    if ok {
        let sn = f32::sin(h + dz);
        let cs = f32::cos(h + dz);
        let ec2 = ec * cs - es * sn;
        let es2 = ec * sn + es * cs;
        rp = (-ec2 - di) / ia;
        up = es2 / ((1.0f32 + rp) * root);
        wp = (dr + r1 * w - rp) / (1.0f32 + rp);
        let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
        corr = 2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
    }
    (rp, up, wp, dz, corr, iters, ok)
}

/// The same drift in f64 with software transcendentals.
#[cube]
fn drift64(dr: f64, u: f64, w: f64, h: f64) -> (f64, f64, f64, f64, f64, u32, bool) {
    let r1 = 1.0f64 + dr;
    let dv = 2.0f64 * w + w * w + u * u;
    let di = -2.0f64 * dr / r1 - dv;
    let ia = 1.0f64 + di;
    let mut ok = ia > 0.0;
    let root = f64::sqrt(ia);
    let ec = dr + r1 * dv;
    let es = r1 * u * root;
    let dm = h * (di * root + di / (root + 1.0f64));
    let mut dz = dm;
    let mut iters = 0u32;
    let mut conv = false;
    if ok {
        for _ in 0..MAX_NEWTON {
            if !conv {
                let (sn, cs) = sincos64(h + dz);
                let delta = (dz - dm - ec * sn + es * (1.0f64 - cs)) / (1.0f64 - ec * cs + es * sn);
                dz -= delta;
                iters += 1;
                if f64::abs(delta) <= 4.0f64 * 2.220446049250313e-16f64 * (1.0f64 + f64::abs(dz)) {
                    conv = true;
                }
            }
        }
    }
    ok = ok && conv;
    let mut rp = 0.0f64;
    let mut up = 0.0f64;
    let mut wp = 0.0f64;
    let mut corr = 0.0f64;
    if ok {
        let (sn, cs) = sincos64(h + dz);
        let ec2 = ec * cs - es * sn;
        let es2 = ec * sn + es * cs;
        rp = (-ec2 - di) / ia;
        up = es2 / ((1.0f64 + rp) * root);
        wp = (dr + r1 * w - rp) / (1.0f64 + rp);
        let kk = 1.0f64 + f64::sqrt(1.0f64 - ec * ec - es * es);
        corr = 2.0f64 * (atan64(es2 / (kk - ec2)) - atan64(es / (kk - ec)));
    }
    (rp, up, wp, dz, corr, iters, ok)
}

/// Lab step kernel. `state` (δr, u, w, φ) f64; `par` (r₀, v_c, h, Δt/v_c)
/// exact f64; `clock` (turn₀, rate) u32; `th0` initial angle f64; `moon`
/// (x, y, G m, G m/|r|³) f64 for epochs `mbase..`; `out` (x, y, v_x, v_y)
/// f64; `diag` (iteration sum, iteration max, failures, non-finite).
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
pub fn wh_polar_lab(
    state: &mut [f64],
    par: &[f64],
    clock: &[u32],
    th0: &[f64],
    moon: &[f64],
    out: &mut [f64],
    diag: &mut [u32],
    n: u32,
    k0: u32,
    k1: u32,
    mbase: u32,
    dt: f64,
    nan: f64,
    #[comptime] c64: bool,
    #[comptime] p64: bool,
    #[comptime] v64: bool,
    #[comptime] d64: bool,
    #[comptime] k64: bool,
    #[comptime] i64: bool,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let mut r0 = par[b];
        let mut vc = par[b + 1];
        let mut h = par[b + 2];
        let mut hk_full = par[b + 3];
        let mut hk_half = 0.5f64 * par[b + 3];
        if !i64 {
            r0 = r32(r0);
            vc = r32(vc);
            h = r32(h);
            // Baseline: Δt/v_c and ½Δt/v_c formed in f32 from f32 inputs.
            let dt32 = f32::cast_from(dt);
            let vc32 = f32::cast_from(vc);
            hk_full = f64::cast_from(dt32 / vc32);
            hk_half = f64::cast_from(0.5f32 * dt32 / vc32);
        }
        let hx = par[b + 2]; // exact h for the exact clock
        let cb = (i * 2) as usize;
        let turn0 = clock[cb];
        let rate = clock[cb + 1];
        let t0 = th0[i as usize];
        let db = (i * 4) as usize;
        let mut it_sum = diag[db];
        let mut it_max = diag[db + 1];
        let mut fails = diag[db + 2];

        let mut thc = clock_angle(turn0, rate, t0, hx, k0, c64);
        let mut mb = ((k0 - mbase) * 4) as usize;
        let mut hk = hk_half;
        if k1 == k0 {
            hk = 0.0f64;
        }
        let (du0, dw0, c0, s0, rr0) = kick(
            thc,
            ph,
            r0,
            dr,
            moon[mb],
            moon[mb + 1],
            moon[mb + 2],
            moon[mb + 3],
            k64,
        );
        let mut c = c0;
        let mut s = s0;
        let mut rr = rr0;
        u = vel_add(u, du0, hk, v64);
        w = vel_add(w, dw0, hk, v64);

        for k in k0..k1 {
            let (rp, up, wp, dz, corr, iters, ok) = if d64 {
                drift64(dr, u, w, h)
            } else {
                let (a, bb, cc, dd, ee, it, o) = drift32(
                    f32::cast_from(dr),
                    f32::cast_from(u),
                    f32::cast_from(w),
                    f32::cast_from(h),
                );
                (
                    f64::cast_from(a),
                    f64::cast_from(bb),
                    f64::cast_from(cc),
                    f64::cast_from(dd),
                    f64::cast_from(ee),
                    it,
                    o,
                )
            };
            it_sum += iters;
            if iters > it_max {
                it_max = iters;
            }
            if ok {
                dr = rp;
                u = up;
                w = wp;
                ph = phase_add(ph, dz, corr, p64);
            } else {
                fails += 1;
                dr = nan;
                u = nan;
                w = nan;
                ph = nan;
            }

            thc = clock_angle(turn0, rate, t0, hx, k + 1, c64);
            mb = ((k + 1 - mbase) * 4) as usize;
            hk = hk_full;
            if k + 1 == k1 {
                hk = hk_half;
            }
            let (du, dw, c1, s1, rr1) = kick(
                thc,
                ph,
                r0,
                dr,
                moon[mb],
                moon[mb + 1],
                moon[mb + 2],
                moon[mb + 3],
                k64,
            );
            c = c1;
            s = s1;
            rr = rr1;
            u = vel_add(u, du, hk, v64);
            w = vel_add(w, dw, hk, v64);
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        out[b] = rr * c;
        out[b + 1] = rr * s;
        out[b + 2] = vc * (u * c - (1.0f64 + w) * s);
        out[b + 3] = vc * (u * s + (1.0f64 + w) * c);
        diag[db] = it_sum;
        diag[db + 1] = it_max;
        diag[db + 2] = fails;
        if !(dr == dr && u == u && w == w && ph == ph) {
            diag[db + 3] = 1u32;
        }
    }
}

/// Persistent lab simulation over a set of tracers.
pub struct LabSim {
    pub n: usize,
    pub dt: f64,
    pub step: u64,
    pub cfg: LabCfg,
    pub two_body: TwoBody,
    state: Handle,
    par: Handle,
    clock: Handle,
    th0: Handle,
    out: Handle,
    diag: Handle,
}

/// Moon ephemeris window k0..=k1 in f64: (x, y, G m, G m/|r|³).
pub fn ephemeris64(p: &TwoBody, k0: u64, k1: u64, dt: f64) -> Vec<f64> {
    let gm = p.gm_secondary;
    let mut v = Vec::with_capacity(((k1 - k0) as usize + 1) * 4);
    for k in k0..=k1 {
        let r = p.relative(k as f64 * dt).expect("bound perturber");
        v.extend_from_slice(&[r.x, r.y, gm, gm / (r.norm2() * r.norm())]);
    }
    v
}

impl LabSim {
    /// Tracers of `sc` (planar, one moon) at step `dt`. The initial u, w are
    /// rounded to f32 unless the parameter component is f64.
    pub fn new(
        ctx: &GpuContext,
        sc: &Scenario,
        dt: f64,
        cfg: LabCfg,
        gm_override: Option<f64>,
    ) -> Result<Self, GpuWhError> {
        let client = &ctx.client;
        let wh = WhTracers::new(&sc.state, &sc.force, dt)
            .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        let mut two_body = wh
            .perturber
            .ok_or_else(|| GpuWhError::Setup("lab needs a moon".into()))?;
        if let Some(gm) = gm_override {
            two_body = two_body
                .with_secondary_gm(0.0, gm)
                .map_err(|e| GpuWhError::Setup(format!("{e:?}")))?;
        }
        let n = wh.r.len();
        let gm_c = wh.gm_central;
        let mut st = Vec::with_capacity(n * 4);
        let mut pa = Vec::with_capacity(n * 4);
        let mut cl = Vec::with_capacity(n * 2);
        let mut t0 = Vec::with_capacity(n);
        for i in 0..n {
            let (r, v) = (wh.r[i], wh.v[i]);
            if r.z.abs() > 1e-12 || v.z.abs() > 1e-12 {
                return Err(GpuWhError::NotPlanar { tracer: i });
            }
            let r0 = r.norm();
            let vc = (gm_c / r0).sqrt();
            let h = dt * vc / r0;
            let mut ur = r.dot(v) / (r0 * vc);
            let mut wt = (r.x * v.y - r.y * v.x) / (r0 * vc) - 1.0;
            if !cfg.param {
                ur = ur as f32 as f64;
                wt = wt as f32 as f64;
            }
            st.extend_from_slice(&[0.0, ur, wt, 0.0]);
            pa.extend_from_slice(&[r0, vc, h, dt / vc]);
            let th = r.y.atan2(r.x);
            cl.extend_from_slice(&[crate::wh::turn(th), crate::wh::turn(h)]);
            t0.push(th);
        }
        let sim = Self {
            n,
            dt,
            step: 0,
            cfg,
            two_body,
            state: client.create_from_slice(f64::as_bytes(&st)),
            par: client.create_from_slice(f64::as_bytes(&pa)),
            clock: client.create_from_slice(u32::as_bytes(&cl)),
            th0: client.create_from_slice(f64::as_bytes(&t0)),
            out: client.empty(n * 32),
            diag: client.create_from_slice(u32::as_bytes(&vec![0u32; n * 4])),
        };
        let mut sim = sim;
        sim.dispatch(client, 0);
        Ok(sim)
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.dt
    }

    pub fn advance(&mut self, client: &Client, steps: u64) {
        // EXP-049 A3: no wrap fix here; refuse before the sentinel step.
        assert!(
            self.step
                .checked_add(steps)
                .is_some_and(|k1| k1 < crate::wh::UNFIXED_FIRST_UNSUPPORTED_STEP),
            "lab ring: step {} + {steps} reaches the unsupported 2^32 boundary",
            self.step
        );
        self.dispatch(client, steps);
    }

    fn dispatch(&mut self, client: &Client, steps: u64) {
        let k0 = self.step;
        let k1 = k0 + steps;
        let eph = ephemeris64(&self.two_body, k0, k1, self.dt);
        let moon = client.create_from_slice(f64::as_bytes(&eph));
        let n = self.n as u32;
        let c = self.cfg;
        wh_polar_lab::launch(
            client,
            CubeCount::Static(n.div_ceil(CUBE), 1, 1),
            CubeDim::new_1d(CUBE),
            arg(&self.state, self.n * 4),
            arg(&self.par, self.n * 4),
            arg(&self.clock, self.n * 2),
            arg(&self.th0, self.n),
            arg(&moon, eph.len()),
            arg(&self.out, self.n * 4),
            arg(&self.diag, self.n * 4),
            n,
            k0 as u32,
            k1 as u32,
            k0 as u32,
            self.dt,
            f64::NAN,
            c.clock,
            c.phase,
            c.vel,
            c.drift,
            c.kick,
            c.param,
        );
        self.step = k1;
    }

    /// Planet-centred (x, y, v_x, v_y) per tracer, f64.
    pub fn read_outputs(&self, client: &Client) -> Vec<[f64; 4]> {
        let b = client.read_one(self.out.clone()).expect("GPU read");
        f64::from_bytes(&b)[..self.n * 4]
            .as_chunks::<4>()
            .0
            .to_vec()
    }

    /// Raw state (δr, u, w, φ) per tracer.
    pub fn read_state(&self, client: &Client) -> Vec<[f64; 4]> {
        let b = client.read_one(self.state.clone()).expect("GPU read");
        f64::from_bytes(&b)[..self.n * 4]
            .as_chunks::<4>()
            .0
            .to_vec()
    }

    /// (iteration sum, iteration max, failures, non-finite tracers).
    pub fn diagnostics(&self, client: &Client) -> (u64, u32, u64, u64) {
        let b = client.read_one(self.diag.clone()).expect("GPU read");
        let d = u32::from_bytes(&b);
        let mut out = (0u64, 0u32, 0u64, 0u64);
        for c in d[..self.n * 4].chunks(4) {
            out.0 += c[0] as u64;
            out.1 = out.1.max(c[1]);
            out.2 += c[2] as u64;
            out.3 += c[3] as u64;
        }
        out
    }
}
