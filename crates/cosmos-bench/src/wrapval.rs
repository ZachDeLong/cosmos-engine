//! EXP-049 validation-only harness (docs/validation/phase-wrap-fix-registration.md).
//! Built only with `--features validation`; never part of the comparator.
//!
//! ```text
//! cosmos-bench wrapval n2 --out FILE      # negative control N2 (missing closing kick)
//! cosmos-bench wrapval r2 --out FILE      # R2a-f, first-encounter diagnostic
//! cosmos-bench wrapval r3ref --record R --out FILE   # R3 item 6
//! ```
use crate::metadata;
use cosmos_core::Vec3;
use cosmos_core::replay::Replay;
use cosmos_core::scenario::{Scenario, ring_fixture};
use cosmos_core::session::Session;
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::ring_session::{GpuRing, GpuRingError, SeekCandidates, hill_radius};
use cosmos_gpu::wh::{
    DIAG_U, MAX_NEWTON, decode_first_encounter, encode_first_encounter, polar_ephemeris,
};
use cosmos_reference::wh::WhTracers;
use cubecl::prelude::*;
use cubecl::server::Handle;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

const SEED: u64 = 20261217;
const WRAP: u64 = 1 << 32;

fn sync(ctx: &GpuContext) {
    cubecl::future::block_on(ctx.client.sync()).expect("sync");
}

fn write_json<T: Serialize>(out: &Path, v: &T) {
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).expect("output directory");
    }
    std::fs::write(out, serde_json::to_string_pretty(v).unwrap()).expect("write");
    println!("wrote {}", out.display());
}

fn fixture(n: usize) -> (Scenario, f64) {
    let sc = ring_fixture(n, SEED, true);
    let dt = sc.period / 16.0;
    (sc, dt)
}

fn ring(ctx: &GpuContext, sc: &Scenario, dt: f64) -> RingSim {
    RingSim::new(ctx, sc, dt, 3.0 * hill_radius(1e-5, 1.0)).expect("ring")
}

/// Place a fresh ring so that its outputs sit at `s0` (EXP-047 W).
fn place(ctx: &GpuContext, sim: &mut RingSim, s0: u64) {
    sim.step = s0 - 1;
    sim.advance(&ctx.client, 1);
}

fn reference(sim: &RingSim, sc: &Scenario, dt: f64, ctx: &GpuContext) -> WhTracers {
    sync(ctx);
    let (p, v) = sim.read_outputs(&ctx.client);
    let mut cpu = WhTracers::new(&sc.state, &sc.force, dt).expect("reference");
    cpu.step = sim.step;
    cpu.perturber = Some(sim.two_body);
    for i in 0..sim.n {
        cpu.r[i] = Vec3::new(p[i][0] as f64, p[i][1] as f64, 0.0);
        cpu.v[i] = Vec3::new(v[i][0] as f64, v[i][1] as f64, 0.0);
    }
    cpu
}

fn error(ctx: &GpuContext, sim: &RingSim, cpu: &WhTracers) -> (f64, f64) {
    sync(ctx);
    let (p, v) = sim.read_outputs(&ctx.client);
    let (mut dp, mut dv) = (0.0f64, 0.0f64);
    for i in 0..sim.n {
        let (r, w) = (cpu.r[i], cpu.v[i]);
        dp = dp.max(((p[i][0] as f64 - r.x).powi(2) + (p[i][1] as f64 - r.y).powi(2)).sqrt());
        dv = dv.max(((v[i][0] as f64 - w.x).powi(2) + (v[i][1] as f64 - w.y).powi(2)).sqrt());
    }
    (dp, dv)
}

// ------------------------------------------------------------------ N2

#[cube]
#[allow(clippy::manual_clamp)]
fn closest2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let ex = bx - ax;
    let ey = by - ay;
    let l2 = ex * ex + ey * ey;
    let mut s = 0.0f32;
    if l2 > 0.0 {
        s = -(ax * ex + ay * ey) / l2;
        if s < 0.0 {
            s = 0.0;
        }
        if s > 1.0 {
            s = 1.0;
        }
    }
    let cx = ax + s * ex;
    let cy = ay + s * ey;
    cx * cx + cy * cy
}

#[cube]
fn turn_angle(base: u32) -> f32 {
    let shifted = (base + 2147483648u32) >> 8u32;
    f32::cast_from(shifted) * (std::f32::consts::TAU / 16_777_216.0) - std::f32::consts::PI
}

/// N2: a copy of the fixed `wh_polar` (EXP-049) with the closing half kick
/// removed. Harness only: never compiled into `cosmos-gpu`.
#[cube(launch)]
#[allow(clippy::too_many_arguments)]
fn wh_polar_no_closing_kick(
    state: &mut [f32],
    params: &[f32],
    clock: &[u32],
    moon: &[f32],
    diag: &mut [u32],
    enc_min: &mut [f32],
    out_pos: &mut [f32],
    out_vel: &mut [f32],
    n: u32,
    k0: u32,
    k1: u32,
    mbase: u32,
    dt: f32,
    enc_r2: f32,
    nan: f32,
) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let b = (i * 4) as usize;
        let mut dr = state[b];
        let mut u = state[b + 1];
        let mut w = state[b + 2];
        let mut ph = state[b + 3];
        let r0 = params[b];
        let vc = params[b + 1];
        let h = params[b + 2];
        let cb = (i * 2) as usize;
        let turn0 = clock[cb];
        let rate = clock[cb + 1];
        let db = (i * 8) as usize;
        let mut it_sum = diag[db];
        let mut it_max = diag[db + 1];
        let mut fails = diag[db + 2];
        let mut enc_steps = diag[db + 3];
        let mut emin = enc_min[i as usize];
        let mut th = turn_angle(turn0 + k0 * rate) + ph;
        let mut c = f32::cos(th);
        let mut s = f32::sin(th);
        let mut rr = r0 * (1.0f32 + dr);
        let mb = ((k0 - mbase) * 4) as usize;
        let mut dx = moon[mb] - rr * c;
        let mut dy = moon[mb + 1] - rr * s;
        let mut d2 = dx * dx + dy * dy;
        let mut ax = 0.0f32;
        let mut ay = 0.0f32;
        if moon[mb + 2] > 0.0 {
            let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
            ax = dx * g - moon[mb] * moon[mb + 3];
            ay = dy * g - moon[mb + 1] * moon[mb + 3];
        }
        let steps = k1 - k0;
        let mut hk = 0.5f32 * dt / vc;
        if steps == 0 {
            hk = 0.0f32;
        }
        u += (ax * c + ay * s) * hk;
        w += (ay * c - ax * s) * hk;
        for j in 0..steps {
            let k = k0 + j;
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
                for _ in 0..16u32 {
                    if !conv {
                        let sn = f32::sin(h + dz);
                        let cs = f32::cos(h + dz);
                        let delta =
                            (dz - dm - ec * sn + es * (1.0f32 - cs)) / (1.0f32 - ec * cs + es * sn);
                        dz -= delta;
                        iters += 1;
                        if f32::abs(delta) <= 4.0f32 * 1.1920929e-7f32 * (1.0f32 + f32::abs(dz)) {
                            conv = true;
                        }
                    }
                }
            }
            ok = ok && conv;
            it_sum += iters;
            if iters > it_max {
                it_max = iters;
            }
            if ok {
                let sn = f32::sin(h + dz);
                let cs = f32::cos(h + dz);
                let ec2 = ec * cs - es * sn;
                let es2 = ec * sn + es * cs;
                let rp = (-ec2 - di) / ia;
                let up = es2 / ((1.0f32 + rp) * root);
                let wp = (dr + r1 * w - rp) / (1.0f32 + rp);
                let kk = 1.0f32 + f32::sqrt(1.0f32 - ec * ec - es * es);
                let corr = 2.0f32 * (f32::atan(es2 / (kk - ec2)) - f32::atan(es / (kk - ec)));
                dr = rp;
                u = up;
                w = wp;
                ph = ph + dz + corr;
            } else {
                fails += 1;
                dr = nan;
                u = dr;
                w = dr;
                ph = dr;
            }
            th = turn_angle(turn0 + (k + 1) * rate) + ph;
            c = f32::cos(th);
            s = f32::sin(th);
            rr = r0 * (1.0f32 + dr);
            let mb = ((k + 1 - mbase) * 4) as usize;
            let nx = moon[mb] - rr * c;
            let ny = moon[mb + 1] - rr * s;
            if enc_r2 > 0.0 {
                let c2 = closest2(dx, dy, nx, ny);
                if c2 < enc_r2 {
                    enc_steps += 1;
                }
                let q = f32::sqrt(c2);
                if q < emin {
                    emin = q;
                }
            }
            dx = nx;
            dy = ny;
            d2 = dx * dx + dy * dy;
            ax = 0.0f32;
            ay = 0.0f32;
            if moon[mb + 2] > 0.0 {
                let g = moon[mb + 2] / (d2 * f32::sqrt(d2));
                ax = dx * g - moon[mb] * moon[mb + 3];
                ay = dy * g - moon[mb + 1] * moon[mb + 3];
            }
            hk = dt / vc;
            if j + 1 == steps {
                // The injected defect: no closing half kick.
                hk = 0.0f32;
            }
            u += (ax * c + ay * s) * hk;
            w += (ay * c - ax * s) * hk;
        }
        state[b] = dr;
        state[b + 1] = u;
        state[b + 2] = w;
        state[b + 3] = ph;
        out_pos[b] = rr * c;
        out_pos[b + 1] = rr * s;
        out_pos[b + 2] = 0.0;
        out_pos[b + 3] = 1.0;
        out_vel[b] = vc * (u * c - (1.0f32 + w) * s);
        out_vel[b + 1] = vc * (u * s + (1.0f32 + w) * c);
        out_vel[b + 2] = 0.0;
        out_vel[b + 3] = 0.0;
        diag[db] = it_sum;
        diag[db + 1] = it_max;
        diag[db + 2] = fails;
        diag[db + 3] = enc_steps;
        enc_min[i as usize] = emin;
    }
}

#[allow(unsafe_code)]
fn barg(h: &Handle, len: usize) -> BufferArg {
    // SAFETY: the ring allocated each buffer with at least `len` elements.
    unsafe { BufferArg::from_raw_parts(h.clone(), len) }
}

/// One faulty dispatch of `steps` from the ring's current step (no wrap:
/// N2 runs at offsets whose dispatches do not reach 2³²).
fn faulty_dispatch(ctx: &GpuContext, sim: &mut RingSim, steps: u64) {
    let k0 = sim.step;
    let k1 = k0 + steps;
    assert!(
        k0 % WRAP + steps < WRAP,
        "N2 dispatches stay inside one 2^32 period"
    );
    let eph = polar_ephemeris(&sim.two_body, k0, k1, sim.dt);
    let moon = ctx.client.create_from_slice(f32::as_bytes(&eph));
    let [st, pa, cl, dg, em, op, ov] = sim.handles_for_validation();
    let n = sim.n;
    let r2 = (sim.encounter_radius * sim.encounter_radius) as f32;
    wh_polar_no_closing_kick::launch(
        &ctx.client,
        CubeCount::Static((n as u32).div_ceil(128), 1, 1),
        CubeDim::new_1d(128),
        barg(&st, n * 4),
        barg(&pa, n * 4),
        barg(&cl, n * 2),
        barg(&moon, eph.len()),
        barg(&dg, n * DIAG_U),
        barg(&em, n),
        barg(&op, n * 4),
        barg(&ov, n * 4),
        n as u32,
        k0 as u32,
        k1 as u32,
        k0 as u32,
        sim.dt as f32,
        r2,
        f32::NAN,
    );
    sim.step = k1;
}

#[derive(Serialize)]
struct N2Run {
    s0: u64,
    schedule: Vec<u64>,
    faulty: bool,
    max_dpos: f64,
    max_dvel: f64,
    /// Descriptive (R1c is not required to respond to N2).
    it_sum_delta_min: u64,
    it_sum_delta_max: u64,
    fails_delta_max: u64,
}

fn n2(out: &Path) -> ExitCode {
    let ctx = GpuContext::new().expect("GPU");
    let mut runs = Vec::new();
    // Heavy moon (G·m 1e-3), N = 1,024, at a control offset and one
    // before the boundary whose dispatches end below 2³² (the faulty copy
    // keeps u32 indices within one period).
    for s0 in [(1u64 << 30) - 8, WRAP - 24] {
        for schedule in [vec![16u64], vec![1; 16]] {
            for faulty in [false, true] {
                let (sc, dt) = fixture(1024);
                let mut sim = ring(&ctx, &sc, dt);
                place(&ctx, &mut sim, s0);
                sim.set_moon_gm(1e-3).expect("edit");
                sync(&ctx);
                let base = sim.read_diag(&ctx.client);
                let mut cpu = reference(&sim, &sc, dt, &ctx);
                for &b in &schedule {
                    if faulty {
                        faulty_dispatch(&ctx, &mut sim, b);
                    } else {
                        sim.advance(&ctx.client, b);
                    }
                    for _ in 0..b {
                        cpu.step();
                    }
                }
                let (dp, dv) = error(&ctx, &sim, &cpu);
                let d = sim.read_diag(&ctx.client);
                let (mut mn, mut mx, mut fx) = (u64::MAX, 0u64, 0u64);
                for i in 0..sim.n {
                    let it = d[i * DIAG_U].wrapping_sub(base[i * DIAG_U]) as u64;
                    mn = mn.min(it);
                    mx = mx.max(it);
                    fx = fx.max(d[i * DIAG_U + 2].wrapping_sub(base[i * DIAG_U + 2]) as u64);
                }
                println!(
                    "N2 s0={s0} {:?} faulty={faulty}: |dr| {dp:.3e} |dv| {dv:.3e}",
                    schedule.len()
                );
                runs.push(N2Run {
                    s0,
                    schedule: schedule.clone(),
                    faulty,
                    max_dpos: dp,
                    max_dvel: dv,
                    it_sum_delta_min: mn,
                    it_sum_delta_max: mx,
                    fails_delta_max: fx,
                });
            }
        }
    }
    #[derive(Serialize)]
    struct Out {
        note: &'static str,
        metadata: metadata::Metadata,
        adapter: String,
        runs: Vec<N2Run>,
    }
    write_json(
        out,
        &Out {
            note: "EXP-049 N2: a harness copy of the fixed wh_polar without the closing half kick, against \
                   the fixed kernel on the same schedule and the CPU f64 reference (G·m 1e-3).",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            runs,
        },
    );
    ExitCode::SUCCESS
}

// ------------------------------------------------------------------ R2

#[derive(Serialize)]
struct R2Case {
    id: String,
    pass: bool,
    detail: String,
}

/// Distinct (w4, w7) pairs and decoded first steps over all tracers.
fn firsts(sim: &RingSim, ctx: &GpuContext) -> (Vec<(u32, u32)>, Vec<Option<u64>>) {
    sync(ctx);
    let d = sim.read_diag(&ctx.client);
    let mut pairs: Vec<(u32, u32)> = d.chunks(DIAG_U).map(|c| (c[4], c[7])).collect();
    pairs.sort_unstable();
    pairs.dedup();
    let mut steps: Vec<Option<u64>> = sim.first_encounter_steps(&ctx.client);
    steps.sort_unstable();
    steps.dedup();
    (pairs, steps)
}

fn enc_counts(sim: &RingSim, ctx: &GpuContext) -> (u32, u32) {
    sync(ctx);
    let d = sim.read_diag(&ctx.client);
    let c: Vec<u32> = d.chunks(DIAG_U).map(|c| c[3]).collect();
    (*c.iter().min().unwrap(), *c.iter().max().unwrap())
}

const R_ALL: f64 = 10.0;
const R_NONE: f64 = 1e-9;

fn r2(out: &Path) -> ExitCode {
    let ctx = GpuContext::new().expect("GPU");
    let (sc, dt) = fixture(1024);
    let fresh = |s0: u64, radius: f64| {
        let mut sim = ring(&ctx, &sc, dt);
        place(&ctx, &mut sim, s0);
        // Placement ran one step with the nominal radius; start from unset
        // first-encounter words and zero counters for exact expectations.
        let mut d = sim.read_diag(&ctx.client);
        for c in d.chunks_mut(DIAG_U) {
            c[0] = 0;
            c[1] = 0;
            c[2] = 0;
            c[3] = 0;
            c[4] = u32::MAX;
            c[7] = 0;
        }
        sim.write_diag_for_validation(&ctx.client, &d);
        sim.encounter_radius = radius;
        sim
    };
    let mut cases = Vec::new();
    let mut check = |id: String, pass: bool, detail: String| {
        println!("{} {id}: {detail}", if pass { "PASS" } else { "FAIL" });
        cases.push(R2Case { id, pass, detail });
    };

    // The all-steps radius exceeds every tracer–moon distance (checked
    // over the R2 placements on the reference).
    let mut dmax = 0.0f64;
    for s0 in [WRAP - 3, WRAP - 1, 2 * WRAP - 3] {
        let sim = fresh(s0, R_ALL);
        let cpu = reference(&sim, &sc, dt, &ctx);
        let m = sim.moon_relative(sim.step as f64 * dt);
        for r in &cpu.r {
            dmax = dmax.max(((r.x - m.x).powi(2) + (r.y - m.y).powi(2)).sqrt());
        }
    }
    check(
        "R2-radius".into(),
        dmax < R_ALL,
        format!("largest tracer-moon distance {dmax:.3} < {R_ALL}"),
    );

    // R2a: first hit exactly at S, single-step, multi-step and fused.
    let targets = [
        WRAP - 2,
        WRAP - 1,
        WRAP,
        WRAP + 1,
        2 * WRAP - 2,
        2 * WRAP - 1,
        2 * WRAP,
        2 * WRAP + 1,
    ];
    let fused = cosmos_gpu::ring::ReplayMode {
        shared_window: true,
        fused: true,
        skip_draw: true,
    };
    for &s in &targets {
        let want = encode_first_encounter(s);
        for (how, batches) in [("single", vec![1u64]), ("multi", vec![4u64])] {
            let mut sim = fresh(s - 1, R_ALL);
            sim.advance_batches(&ctx.client, &batches, Default::default(), true);
            let (pairs, steps) = firsts(&sim, &ctx);
            check(
                format!("R2a {how} S={s}"),
                pairs == vec![want] && steps == vec![Some(s)],
                format!("words {pairs:?} (want {want:?}), decoded {steps:?}"),
            );
        }
        // The fused path runs only where a run does not reach 2³².
        if (s - 1) % WRAP + 1 < WRAP {
            let batches: &[u64] = if (s - 1) % WRAP + 2 < WRAP {
                &[1, 1]
            } else {
                &[1]
            };
            let mut sim = fresh(s - 1, R_ALL);
            sim.advance_batches(&ctx.client, batches, fused, true);
            let (pairs, steps) = firsts(&sim, &ctx);
            check(
                format!("R2a fused S={s}"),
                pairs == vec![want] && steps == vec![Some(s)],
                format!("words {pairs:?} (want {want:?}), decoded {steps:?}"),
            );
        }
    }

    // R2b/R2c: prior and repeated encounters through both wraps (the clock
    // moves from just after the first wrap to just before the second
    // without dispatching, as N1 does).
    for (id, radius, first) in [
        ("R2b/R2c all steps", R_ALL, Some(WRAP - 7)),
        ("R2d none", R_NONE, None),
    ] {
        let mut sim = fresh(WRAP - 8, radius);
        let mut ok = true;
        let mut log = Vec::new();
        let mut executed = 0u64;
        for leg in 0..2 {
            for _ in 0..16 {
                sim.advance(&ctx.client, 1);
                executed += 1;
                let (pairs, steps) = firsts(&sim, &ctx);
                let (lo, hi) = enc_counts(&sim, &ctx);
                let want_count = if radius == R_ALL { executed } else { 0 };
                let want_steps = vec![first];
                let good =
                    steps == want_steps && lo as u64 == want_count && hi as u64 == want_count;
                if !good {
                    log.push(format!(
                        "step {}: {pairs:?} {steps:?} counts {lo}..{hi}",
                        sim.step
                    ));
                }
                ok &= good;
            }
            if leg == 0 {
                sim.step = 2 * WRAP - 8;
            }
        }
        check(
            id.into(),
            ok,
            if log.is_empty() {
                format!("first {first:?} held and the count matched after each of {executed} steps")
            } else {
                log.join("; ")
            },
        );
    }

    // R2e: seeded counter rollover.
    {
        let seed = u32::MAX - 3;
        let mut plain = fresh(WRAP - 8, R_ALL);
        let mut seeded = fresh(WRAP - 8, R_ALL);
        let mut d = seeded.read_diag(&ctx.client);
        for c in d.chunks_mut(DIAG_U) {
            c[0] = seed;
            c[2] = seed;
            c[3] = seed;
        }
        seeded.write_diag_for_validation(&ctx.client, &d);
        for sim in [&mut plain, &mut seeded] {
            sim.advance(&ctx.client, 16);
        }
        sync(&ctx);
        let p = plain.read_diag(&ctx.client);
        let s = seeded.read_diag(&ctx.client);
        let mut ok = true;
        for (a, b) in p.chunks(DIAG_U).zip(s.chunks(DIAG_U)) {
            ok &= b[0] == seed.wrapping_add(a[0])
                && b[2] == seed.wrapping_add(a[2])
                && b[3] == seed.wrapping_add(a[3])
                && (b[4], b[7]) == (a[4], a[7])
                && b[1] == a[1];
        }
        check(
            "R2e counter rollover".into(),
            ok,
            format!(
                "seeded {seed}: iteration sum, failures and encounter steps wrap as u32 (example tracer 0: \
                 {} {} {} from {} {} {}); first-encounter words unchanged",
                s[0], s[2], s[3], p[0], p[2], p[3]
            ),
        );
    }

    // R2f: host round trip.
    {
        let mut ok = decode_first_encounter(u32::MAX, 0).is_none();
        let fixed = [
            1u64,
            2,
            WRAP - 2,
            WRAP - 1,
            WRAP,
            WRAP + 1,
            1 << 63,
            u64::MAX,
        ];
        let mut x = 49u64;
        let mut all: Vec<u64> = fixed.to_vec();
        for _ in 0..1_000_000 {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            all.push(z.max(1));
        }
        for s in &all {
            let (a, b) = encode_first_encounter(*s);
            ok &= decode_first_encounter(a, b) == Some(*s) && (a, b) != (u32::MAX, 0);
        }
        check(
            "R2f round trip".into(),
            ok,
            format!("{} values, unset decodes to none", all.len()),
        );
    }
    let pass = cases.iter().all(|c| c.pass);
    #[derive(Serialize)]
    struct Out {
        note: &'static str,
        metadata: metadata::Metadata,
        adapter: String,
        max_newton: u32,
        cases: Vec<R2Case>,
        pass: bool,
    }
    write_json(
        out,
        &Out {
            note: "EXP-049 R2 (registration addendum §2). N = 1,024, release fixture, nominal moon; \
                   radius 10 r0 makes every step an encounter, 1e-9 r0 none.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            max_newton: MAX_NEWTON,
            cases,
            pass,
        },
    );
    if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

// ------------------------------------------------------------- R3 ref

#[derive(Serialize)]
struct R3Ref {
    s0: u64,
    control: bool,
    ticks: u64,
    edits_mirrored: usize,
    max_dpos: f64,
    max_dvel: f64,
}

/// R3 item 6: a session replaying `record` from ring step `s0` (validation
/// rebase), linear frames, against the CPU f64 reference started from the
/// GPU outputs at `s0` with every replayed edit mirrored.
fn r3_one(ctx: &GpuContext, replay: &Arc<Replay>, s0: u64, ticks: u64, control: bool) -> R3Ref {
    let mut s = Session::play(Arc::clone(replay), |r, sc| {
        cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
        let mut g = GpuRing::for_record_with(ctx, r.header(), &sc, SeekCandidates::default())?;
        g.rebase_for_validation(s0)?;
        Ok(g)
    })
    .expect("play");
    let h = replay.header();
    let n = h.tracers as usize;
    let (sc, _) = fixture(n);
    let dt = h.dt;
    let mut cpu = reference(&s.backend().sim, &sc, dt, ctx);
    let mut seen = s.backend().sim.edits.len();
    let mut mirrored = 0;
    while s.tick() < ticks {
        s.frame(1).expect("frame");
        let sim = &s.backend().sim;
        if sim.edits.len() > seen {
            for e in &sim.edits[seen..] {
                while cpu.step < e.step {
                    cpu.step();
                }
                mirrored += 1;
            }
            cpu.perturber = Some(sim.two_body);
            seen = sim.edits.len();
        }
        while cpu.step < sim.step {
            cpu.step();
        }
    }
    let (dp, dv) = error(ctx, &s.backend().sim, &cpu);
    println!(
        "R3.6 s0={s0} control={control}: {ticks} ticks, {mirrored} edits, |dr| {dp:.3e} |dv| {dv:.3e}"
    );
    R3Ref {
        s0,
        control,
        ticks,
        edits_mirrored: mirrored,
        max_dpos: dp,
        max_dvel: dv,
    }
}

fn r3ref(record: &Path, out: &Path) -> ExitCode {
    let ctx = GpuContext::new().expect("GPU");
    let replay = Arc::new(Replay::decode(&std::fs::read(record).expect("record")).expect("decode"));
    let ticks = 1200;
    let mut runs = Vec::new();
    // The three R3 placements put the record's edit at tick 705 (moon on again) at 2³² − 2,
    // 2³² and 2³² + 3; controls one and two periods' worth earlier.
    for d in [-2i64, 0, 3] {
        let s0 = (WRAP as i64 + d - 705) as u64;
        runs.push(r3_one(&ctx, &replay, s0, ticks, false));
        for base in [1u64 << 30, 1u64 << 31] {
            runs.push(r3_one(
                &ctx,
                &replay,
                (base as i64 + d - 705) as u64,
                ticks,
                true,
            ));
        }
    }
    #[derive(Serialize)]
    struct Out {
        note: &'static str,
        metadata: metadata::Metadata,
        adapter: String,
        record: String,
        runs: Vec<R3Ref>,
    }
    write_json(
        out,
        &Out {
            note: "EXP-049 R3 item 6: rebased playback against the CPU f64 reference with edits mirrored.",
            metadata: metadata::collect(),
            adapter: ctx.adapter_summary(),
            record: record.display().to_string(),
            runs,
        },
    );
    ExitCode::SUCCESS
}

pub fn run(args: &[String]) -> ExitCode {
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    match (args.first().map(String::as_str), get("--out")) {
        (Some("n2"), Some(o)) => n2(&o),
        (Some("r2"), Some(o)) => r2(&o),
        (Some("r3ref"), Some(o)) => match get("--record") {
            Some(r) => r3ref(&r, &o),
            None => ExitCode::from(2),
        },
        _ => {
            eprintln!("usage: cosmos-bench wrapval n2|r2|r3ref [--record R] --out FILE");
            ExitCode::from(2)
        }
    }
}
