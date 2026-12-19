//! EXP-043 Stage 3: the complete 1080p frame with a CPU f64 encounter
//! fallback, with an absorbing moon surface, real re-encoding and five
//! timed trials per configuration
//! (docs/validation/encounter-absorbing-protocol.md).
//!
//! Against EXP-040's harness (`encbench.rs`, unchanged):
//!
//! * the workload is HS-R at radius R, selected by **attempted** steps
//!   (DG-R1's rejected work included);
//! * the fallback's f64 results are **re-encoded** on the CPU with
//!   `cosmos_gpu::wh::polar_encode` (`polar_init`'s arithmetic) and written
//!   back; a rejected attempt writes back its WH trial; an absorbed tracer is
//!   written back as a **parked** record (its gathered record, unchanged;
//!   production has no removed state). Accepted, rejected and parked records
//!   are re-encoded and scattered in three groups, each timed on its own;
//! * synthetic, reported separately: the flagged set and its start states
//!   come from the CPU prototype and cycle through the steps; the count the
//!   GPU's own f32 trigger flagged on the same steps is recorded beside it;
//! * each configuration runs 20 untimed warm-up frames, then five trials of
//!   30 s; each trial's p95 is nearest-rank; K3 needs all five ≤ 16.7 ms.

use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_gpu::wh::polar_encode;
use cosmos_reference::absorbing;
use cosmos_reference::encounter::hill;
use cosmos_reference::hybrid::{Log, Rule, Scheme, Select, Sub, Tracer, Workload, window_workload};
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

const KS: [u64; 3] = [1, 8, 64];
const WARM: usize = 20;
const THREADS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Mode {
    None,
    PerFrame,
}

/// One timed trial of one configuration.
#[derive(Serialize, Default, Clone)]
pub struct Trial {
    pub mode: String,
    pub k: u64,
    pub scheme: String,
    pub trial: usize,
    pub frames: usize,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
    pub stalls_over_33ms: usize,
    /// Per-frame parts (median, max), ms.
    pub step_sync: (f64, f64),
    pub gather: (f64, f64),
    pub cpu: (f64, f64),
    pub reencode_accepted: (f64, f64),
    pub reencode_rejected: (f64, f64),
    pub park: (f64, f64),
    pub scatter_accepted: (f64, f64),
    pub scatter_rejected: (f64, f64),
    pub scatter_parked: (f64, f64),
    pub render_gpu_p50: Option<f64>,
    /// Records per frame (mean): attempted, accepted, rejected, parked; and
    /// the GPU f32 trigger's own flagged count (mean).
    pub per_frame: [f64; 5],
    #[serde(skip)]
    s: Vec<Vec<f64>>,
    #[serde(skip)]
    counts: Vec<[usize; 5]>,
}

pub struct EncBench43 {
    radius_rh: f64,
    trial_s: f64,
    trials: usize,
    cfgs: Vec<(Mode, u64, &'static str)>,
    cur: usize,
    frame: usize,
    trial: usize,
    t_trial: Option<Instant>,
    workloads: Vec<(&'static str, Workload)>,
    n_ring: usize,
    step: u64,
    cur_trial: Trial,
    pending: Option<([f64; 9], [usize; 5])>,
    pub done: Vec<Trial>,
    pub finished: bool,
}

fn nearest(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
}

fn pm(v: &[f64]) -> (f64, f64) {
    (nearest(v, 0.5), v.iter().cloned().fold(0.0, f64::max))
}

impl EncBench43 {
    pub fn new(n_ring: usize, radius_rh: f64, trials: usize, trial_s: f64) -> Self {
        let rh = hill();
        let rf = 5.0 * rh;
        let sym = Sub::Sym {
            eta: 0.25,
            nmax: 1 << 14,
        };
        let dg = |rule| Scheme::Dg {
            stages: 4,
            sub: sym,
            rule,
        };
        let schemes: [(&'static str, Scheme); 3] = [
            ("D", Scheme::D { tol: 1e-11 }),
            ("DG-R1", dg(Rule::Consistent { prescreen: 0.01 })),
            ("DG-R2", dg(Rule::Band { u: 1e-3 })),
        ];
        eprintln!("building the HS-R({radius_rh} r_H) attempted workloads…");
        let hs = absorbing::hs_r(radius_rh);
        let workloads: Vec<(&'static str, Workload)> = schemes
            .iter()
            .map(|(n, s)| {
                (
                    *n,
                    window_workload(&hs, *s, rf, radius_rh * rh, Select::Attempted),
                )
            })
            .collect();
        let mut cfgs = Vec::new();
        for k in KS {
            cfgs.push((Mode::None, k, "-"));
            for (n, _) in &schemes {
                cfgs.push((Mode::PerFrame, k, *n));
            }
        }
        EncBench43 {
            radius_rh,
            trial_s,
            trials,
            cfgs,
            cur: 0,
            frame: 0,
            trial: 0,
            t_trial: None,
            workloads,
            n_ring,
            step: 0,
            cur_trial: Trial::default(),
            pending: None,
            done: Vec::new(),
            finished: false,
        }
    }

    fn workload(&self, name: &str) -> &Workload {
        &self
            .workloads
            .iter()
            .find(|w| w.0 == name)
            .expect("workload")
            .1
    }

    pub fn physics(&mut self, ctx: &GpuContext, sim: &mut RingSim) -> u64 {
        let (mode, k, scheme) = self.cfgs[self.cur];
        let client = &ctx.client;
        let rf = 5.0 * hill();
        let window = self.workloads[0].1.steps.len() as u64;
        let mut parts = [0.0f64; 9];
        let mut counts = [0usize; 5];
        match mode {
            Mode::None => sim.advance(client, k),
            Mode::PerFrame => {
                let t0 = Instant::now();
                sim.advance(client, k);
                let gpu_flagged = sim.flag_compact(client, rf, sim.n).len();
                let t1 = Instant::now();
                let w = self.workload(scheme);
                let mut items: Vec<(usize, usize, Tracer)> = Vec::new();
                for j in 0..k {
                    let ks = ((self.step + j) % window) as usize;
                    for (t, tr) in &w.steps[ks] {
                        items.push((ks, *t, *tr));
                    }
                }
                // One record per slot per frame: the last of its steps.
                let mut slots: Vec<u32> =
                    items.iter().map(|x| (self.n_ring + x.1) as u32).collect();
                slots.sort_unstable();
                slots.dedup();
                let (f, u) = sim.gather(client, &slots);
                let t2 = Instant::now();
                // CPU fallback with results: (slot, end state, alive,
                // rejected).
                let (hy, dt) = (&w.hy, w.dt);
                let chunk = items.len().div_ceil(THREADS).max(1);
                let res: Vec<(u32, Tracer, bool)> = std::thread::scope(|s| {
                    let hs: Vec<_> = items
                        .chunks(chunk)
                        .map(|c| {
                            let n_ring = self.n_ring;
                            s.spawn(move || {
                                c.iter()
                                    .map(|(ks, slot, tr)| {
                                        let mut t = *tr;
                                        let mut log = Log::default();
                                        hy.step(
                                            *ks as f64 * dt,
                                            (*ks + 1) as f64 * dt,
                                            dt,
                                            &mut t,
                                            &mut log,
                                        );
                                        ((n_ring + slot) as u32, t, log.fallback_rejected > 0)
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    hs.into_iter()
                        .flat_map(|h| h.join().expect("worker"))
                        .collect()
                });
                let t3 = Instant::now();
                // Re-encode by group; the last result per slot wins.
                let mut last: std::collections::BTreeMap<u32, (Tracer, bool)> =
                    std::collections::BTreeMap::new();
                for (s, t, rej) in res {
                    last.insert(s, (t, rej));
                }
                let pos_of = |s: u32| slots.binary_search(&s).expect("gathered slot");
                let gm = sim.two_body.gm_central;
                let sdt = sim.dt;
                let mut groups: [(Vec<u32>, Vec<f32>, Vec<u32>); 3] = Default::default();
                let mut tg = [0.0f64; 3];
                for (s, (t, rej)) in &last {
                    let g = if !t.alive {
                        2
                    } else if *rej {
                        1
                    } else {
                        0
                    };
                    let c0 = Instant::now();
                    let i = pos_of(*s);
                    let (rec_f, rec_u) = if g == 2 {
                        // Parked: the gathered record, unchanged.
                        (
                            f[16 * i..16 * i + 16].to_vec(),
                            u[2 * i..2 * i + 2].to_vec(),
                        )
                    } else {
                        match polar_encode(gm, sdt, t.r, t.v) {
                            Some((st, pa, cl)) => {
                                let mut rf = f[16 * i..16 * i + 16].to_vec();
                                rf[..4].copy_from_slice(&st);
                                rf[4..8].copy_from_slice(&pa);
                                (rf, cl.to_vec())
                            }
                            None => (
                                f[16 * i..16 * i + 16].to_vec(),
                                u[2 * i..2 * i + 2].to_vec(),
                            ),
                        }
                    };
                    groups[g].0.push(*s);
                    groups[g].1.extend_from_slice(&rec_f);
                    groups[g].2.extend_from_slice(&rec_u);
                    tg[g] += c0.elapsed().as_secs_f64() * 1e3;
                }
                let mut ts = [0.0f64; 3];
                for (g, (idx, rf, ru)) in groups.iter().enumerate() {
                    let c0 = Instant::now();
                    sim.scatter(client, idx, rf, ru);
                    ts[g] = c0.elapsed().as_secs_f64() * 1e3;
                }
                parts = [
                    (t1 - t0).as_secs_f64() * 1e3,
                    (t2 - t1).as_secs_f64() * 1e3,
                    (t3 - t2).as_secs_f64() * 1e3,
                    tg[0],
                    tg[1],
                    tg[2],
                    ts[0],
                    ts[1],
                    ts[2],
                ];
                counts = [
                    items.len(),
                    groups[0].0.len(),
                    groups[1].0.len(),
                    groups[2].0.len(),
                    gpu_flagged,
                ];
                self.step += k;
            }
        }
        self.pending = Some((parts, counts));
        k
    }

    pub fn record(&mut self, frame_s: f64, render_ms: Option<f64>) {
        let (mode, k, scheme) = self.cfgs[self.cur];
        let (parts, counts) = self.pending.take().unwrap_or(([0.0; 9], [0; 5]));
        self.frame += 1;
        if self.frame <= WARM {
            return;
        }
        let start = *self.t_trial.get_or_insert_with(Instant::now);
        let t = &mut self.cur_trial;
        if t.s.is_empty() {
            t.s = vec![Vec::new(); 11];
        }
        t.s[0].push(frame_s * 1e3);
        for j in 0..9 {
            t.s[j + 1].push(parts[j]);
        }
        if let Some(r) = render_ms {
            t.s[10].push(r);
        }
        t.counts.push(counts);
        if start.elapsed().as_secs_f64() < self.trial_s {
            return;
        }
        let mut tr = std::mem::take(&mut self.cur_trial);
        tr.mode = format!("{mode:?}");
        tr.k = k;
        tr.scheme = scheme.into();
        tr.trial = self.trial + 1;
        tr.frames = tr.s[0].len();
        tr.p50 = nearest(&tr.s[0], 0.5);
        tr.p95 = nearest(&tr.s[0], 0.95);
        tr.p99 = nearest(&tr.s[0], 0.99);
        tr.max = tr.s[0].iter().cloned().fold(0.0, f64::max);
        tr.stalls_over_33ms = tr.s[0].iter().filter(|&&x| x > 33.4).count();
        tr.step_sync = pm(&tr.s[1]);
        tr.gather = pm(&tr.s[2]);
        tr.cpu = pm(&tr.s[3]);
        tr.reencode_accepted = pm(&tr.s[4]);
        tr.reencode_rejected = pm(&tr.s[5]);
        tr.park = pm(&tr.s[6]);
        tr.scatter_accepted = pm(&tr.s[7]);
        tr.scatter_rejected = pm(&tr.s[8]);
        tr.scatter_parked = pm(&tr.s[9]);
        tr.render_gpu_p50 = (!tr.s[10].is_empty()).then(|| nearest(&tr.s[10], 0.5));
        let n = tr.counts.len().max(1) as f64;
        for j in 0..5 {
            tr.per_frame[j] = tr.counts.iter().map(|c| c[j]).sum::<usize>() as f64 / n;
        }
        eprintln!(
            "{:?} K={} {} trial {}: p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms",
            mode, k, scheme, tr.trial, tr.p50, tr.p95, tr.p99
        );
        self.done.push(tr);
        self.t_trial = None;
        self.trial += 1;
        if self.trial >= self.trials {
            self.trial = 0;
            self.cur += 1;
            self.frame = 0;
            self.step = 0;
            if self.cur >= self.cfgs.len() {
                self.finished = true;
            }
        }
    }

    pub fn write(&self, path: &Path, adapter: &str, surface: (u32, u32), present: &str) {
        let git = |a: &[&str]| {
            std::process::Command::new("git")
                .args(a)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        };
        #[derive(Serialize)]
        struct Out<'a> {
            schema: &'a str,
            git_commit: String,
            git_dirty: bool,
            adapter: &'a str,
            surface: (u32, u32),
            present_mode: &'a str,
            radius_rh: f64,
            ring_tracers: usize,
            encounter_slots: usize,
            threads: usize,
            trial_s: f64,
            trials: &'a [Trial],
            k3: Vec<(String, u64, bool, f64, f64)>,
            notes: Vec<&'a str>,
        }
        let mut k3 = Vec::new();
        for (mode, k, scheme) in &self.cfgs {
            if *mode != Mode::PerFrame || *k != 8 {
                continue;
            }
            let v: Vec<&Trial> = self
                .done
                .iter()
                .filter(|t| t.k == 8 && t.scheme == *scheme)
                .collect();
            let p95s: Vec<f64> = v.iter().map(|t| t.p95).collect();
            let pass = p95s.len() == self.trials && p95s.iter().all(|&x| x <= 16.7);
            k3.push((
                scheme.to_string(),
                8,
                pass,
                nearest(&p95s, 0.5),
                p95s.iter().cloned().fold(0.0, f64::max),
            ));
        }
        let out = Out {
            schema: "cosmos-viewer/exp-043-frame/v1",
            git_commit: git(&["rev-parse", "HEAD"]),
            git_dirty: !git(&["status", "--porcelain", "--", "crates"]).is_empty(),
            adapter,
            surface,
            present_mode: present,
            radius_rh: self.radius_rh,
            ring_tracers: self.n_ring,
            encounter_slots: 4096,
            threads: THREADS,
            trial_s: self.trial_s,
            trials: &self.done,
            k3: k3.clone(),
            notes: vec![
                "Frame time is host wall time between successive redraws: physics, synchronization, CPU fallback, re-encoding, writeback, rendering, HUD and present.",
                "Workload: HS-R at the radius, attempted steps (rejected DG-R1 work included).",
                "Real: GPU steps, compaction and count readback, gather and readback, CPU fallback on 16 threads, re-encoding (polar_encode), upload and scatter, render.",
                "Synthetic: the flagged set and start states come from the CPU prototype and cycle; absorbed tracers are written back as parked records (production has no removed state). per_frame[4] is the GPU f32 trigger's own flagged count.",
                "Accepted, rejected and parked records are scattered in three dispatches, each timed (conservative against one dispatch).",
            ],
        };
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).expect("mkdir");
        }
        std::fs::write(
            path,
            serde_json::to_string_pretty(&out).expect("json") + "\n",
        )
        .expect("write");
        let mut md = format!(
            "# EXP-043 Stage 3: frame budget at R = {} r_H (generated)\n\ncommit `{}`{} · {} · {}×{} · {} · {} ring tracers + 4,096 HS-R slots · {} fallback threads · {} trials of {} s after {WARM} warm-up frames\n\n**K3 (K = 8, all five trial p95 ≤ 16.7 ms):** {}\n\n| Mode | K | Scheme | Trial | Frames | p50 | p95 | p99 | max | stalls > 33 ms | GPU+sync (p50) | gather | CPU | re-encode acc / rej / park | scatter acc / rej / park | per frame: attempted, accepted, rejected, parked, GPU-flagged |\n|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|\n",
            self.radius_rh,
            out.git_commit,
            if out.git_dirty { " (dirty)" } else { "" },
            adapter,
            surface.0,
            surface.1,
            present,
            self.n_ring,
            THREADS,
            self.trials,
            self.trial_s,
            k3.iter()
                .map(|x| format!(
                    "{} {} (median p95 {:.2}, max {:.2})",
                    x.0,
                    if x.2 { "pass" } else { "FAIL" },
                    x.3,
                    x.4
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
        for t in &self.done {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {:.2} | {:.2} | {:.2} | {:.3} / {:.3} / {:.3} | {:.3} / {:.3} / {:.3} | {:.0}, {:.0}, {:.0}, {:.0}, {:.0} |",
                t.mode,
                t.k,
                t.scheme,
                t.trial,
                t.frames,
                t.p50,
                t.p95,
                t.p99,
                t.max,
                t.stalls_over_33ms,
                t.step_sync.0,
                t.gather.0,
                t.cpu.0,
                t.reencode_accepted.0,
                t.reencode_rejected.0,
                t.park.0,
                t.scatter_accepted.0,
                t.scatter_rejected.0,
                t.scatter_parked.0,
                t.per_frame[0],
                t.per_frame[1],
                t.per_frame[2],
                t.per_frame[3],
                t.per_frame[4]
            );
        }
        std::fs::write(path.with_extension("md"), md).expect("write");
    }
}
