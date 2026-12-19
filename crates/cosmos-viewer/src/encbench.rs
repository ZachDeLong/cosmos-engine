//! EXP-040 Part E: the complete frame budget with a CPU f64 encounter
//! fallback beside the GPU ring (docs/validation/encounter-symmetric-d-protocol.md).
//!
//! The ring holds 1,000,000 tracers plus 4,096 slots for the S window's
//! simultaneous crossing. Each frame runs K physics steps and renders. The
//! S window's flagged workload (from the CPU prototype) cycles through the
//! steps. Modes: no encounter work; a synchronous fallback after every step
//! (compaction and count readback, gather and readback, CPU fallback on 16
//! threads, upload and scatter); and one batched fallback per frame. Records
//! written back are the gathered ones, so the cost is real but GPU physics
//! of flagged tracers is not meaningful.

use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::RingSim;
use cosmos_reference::encounter::hill;
use cosmos_reference::hybrid::{Rule, Scheme, Sub, Tracer, Workload, s_window_workload};
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Mode {
    None,
    PerStep,
    PerFrame,
}

const KS: [u64; 3] = [1, 8, 64];
const WARM: usize = 20;
const THREADS: usize = 16;

#[derive(Serialize, Default)]
pub struct Seg {
    pub mode: String,
    pub k: u64,
    pub scheme: String,
    pub frames: usize,
    pub frame_ms_p50: f64,
    pub frame_ms_p99: f64,
    pub frame_ms_max: f64,
    /// Host time per frame of each part (median, max): GPU steps plus
    /// compaction and count readback; gather and readback; CPU fallback;
    /// upload and scatter.
    pub step_sync_ms: (f64, f64),
    pub gather_ms: (f64, f64),
    pub cpu_ms: (f64, f64),
    pub writeback_ms: (f64, f64),
    pub render_gpu_ms_p50: Option<f64>,
    pub flagged_per_frame: (f64, usize),
    #[serde(skip)]
    s: [Vec<f64>; 6],
    #[serde(skip)]
    flagged: Vec<usize>,
}

pub struct EncBench {
    cfgs: Vec<(Mode, u64, &'static str)>,
    cur: usize,
    frame: usize,
    workloads: Vec<(&'static str, Workload)>,
    n_ring: usize,
    step: u64,
    seg: Seg,
    pending: Option<([f64; 4], usize)>,
    pub done: Vec<Seg>,
    pub finished: bool,
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
}

impl EncBench {
    pub fn new(n_ring: usize) -> Self {
        let rf = 5.0 * hill();
        let sym = Sub::Sym {
            eta: 0.25,
            nmax: 1 << 14,
        };
        let schemes: [(&'static str, Scheme); 3] = [
            ("D", Scheme::D { tol: 1e-11 }),
            (
                "DG",
                Scheme::Dg {
                    stages: 4,
                    sub: sym,
                    rule: Rule::Trial,
                },
            ),
            (
                "DG-R1",
                Scheme::Dg {
                    stages: 4,
                    sub: sym,
                    rule: Rule::Consistent { prescreen: 0.01 },
                },
            ),
        ];
        eprintln!("building the S-window encounter workloads…");
        let workloads: Vec<(&'static str, Workload)> = schemes
            .iter()
            .map(|(n, s)| (*n, s_window_workload(*s, rf)))
            .collect();
        let mut cfgs = Vec::new();
        for k in KS {
            cfgs.push((Mode::None, k, "-"));
            for (n, _) in &schemes {
                cfgs.push((Mode::PerStep, k, *n));
                cfgs.push((Mode::PerFrame, k, *n));
            }
        }
        EncBench {
            cfgs,
            cur: 0,
            frame: 0,
            workloads,
            n_ring,
            step: 0,
            seg: Seg::default(),
            pending: None,
            done: Vec::new(),
            finished: false,
        }
    }

    fn measure_frames(k: u64) -> usize {
        (2 * 625usize).div_ceil(k as usize).max(120)
    }

    fn workload(&self, name: &str) -> &Workload {
        &self
            .workloads
            .iter()
            .find(|w| w.0 == name)
            .expect("workload")
            .1
    }

    /// This frame's physics, synchronization and CPU fallback. Returns the
    /// number of physics steps.
    pub fn physics(&mut self, ctx: &GpuContext, sim: &mut RingSim) -> u64 {
        let (mode, k, scheme) = self.cfgs[self.cur];
        let client = &ctx.client;
        let rf = 5.0 * hill();
        let window = self.workloads[0].1.steps.len() as u64;
        let mut parts = [0.0f64; 4];
        let mut flagged = 0usize;
        match mode {
            Mode::None => sim.advance(client, k),
            Mode::PerStep => {
                for _ in 0..k {
                    let ks = (self.step % window) as usize;
                    let t0 = Instant::now();
                    sim.advance(client, 1);
                    let _ = sim.flag_compact(client, rf, sim.n);
                    let t1 = Instant::now();
                    let w = self.workload(scheme);
                    let items = &w.steps[ks];
                    let slots: Vec<u32> = items
                        .iter()
                        .map(|(j, _)| (self.n_ring + j) as u32)
                        .collect();
                    let (f, u) = sim.gather(client, &slots);
                    let t2 = Instant::now();
                    if !items.is_empty() {
                        w.fallback(ks, items, THREADS);
                    }
                    let t3 = Instant::now();
                    sim.scatter(client, &slots, &f, &u);
                    let t4 = Instant::now();
                    parts[0] += (t1 - t0).as_secs_f64() * 1e3;
                    parts[1] += (t2 - t1).as_secs_f64() * 1e3;
                    parts[2] += (t3 - t2).as_secs_f64() * 1e3;
                    parts[3] += (t4 - t3).as_secs_f64() * 1e3;
                    flagged += items.len();
                    self.step += 1;
                }
            }
            Mode::PerFrame => {
                let t0 = Instant::now();
                sim.advance(client, k);
                let _ = sim.flag_compact(client, rf, sim.n);
                let t1 = Instant::now();
                let w = self.workload(scheme);
                let mut items: Vec<(usize, Tracer)> = Vec::new();
                let mut slots: Vec<u32> = Vec::new();
                for j in 0..k {
                    let ks = ((self.step + j) % window) as usize;
                    for (t, tr) in &w.steps[ks] {
                        items.push((ks, *tr));
                        slots.push((self.n_ring + t) as u32);
                    }
                }
                slots.sort_unstable();
                slots.dedup();
                let (f, u) = sim.gather(client, &slots);
                let t2 = Instant::now();
                if !items.is_empty() {
                    w.fallback_many(&items, THREADS);
                }
                let t3 = Instant::now();
                sim.scatter(client, &slots, &f, &u);
                let t4 = Instant::now();
                parts = [
                    (t1 - t0).as_secs_f64() * 1e3,
                    (t2 - t1).as_secs_f64() * 1e3,
                    (t3 - t2).as_secs_f64() * 1e3,
                    (t4 - t3).as_secs_f64() * 1e3,
                ];
                flagged = items.len();
                self.step += k;
            }
        }
        self.pending = Some((parts, flagged));
        k
    }

    /// Record the frame that just finished (host wall time between
    /// redraws, and the sampled GPU render time).
    pub fn record(&mut self, frame_s: f64, render_ms: Option<f64>) {
        let (mode, k, scheme) = self.cfgs[self.cur];
        let (parts, flagged) = self.pending.take().unwrap_or(([0.0; 4], 0));
        self.frame += 1;
        if self.frame <= WARM {
            return;
        }
        let s = &mut self.seg;
        s.s[0].push(frame_s * 1e3);
        for j in 0..4 {
            s.s[j + 1].push(parts[j]);
        }
        if let Some(r) = render_ms {
            s.s[5].push(r);
        }
        s.flagged.push(flagged);
        if self.frame >= WARM + Self::measure_frames(k) {
            let mut seg = std::mem::take(&mut self.seg);
            seg.mode = format!("{mode:?}");
            seg.k = k;
            seg.scheme = scheme.into();
            seg.frames = seg.s[0].len();
            seg.frame_ms_p50 = pct(&mut seg.s[0], 0.5);
            seg.frame_ms_p99 = pct(&mut seg.s[0], 0.99);
            seg.frame_ms_max = seg.s[0].iter().cloned().fold(0.0, f64::max);
            let pm = |v: &mut Vec<f64>| (pct(v, 0.5), v.iter().cloned().fold(0.0, f64::max));
            seg.step_sync_ms = pm(&mut seg.s[1]);
            seg.gather_ms = pm(&mut seg.s[2]);
            seg.cpu_ms = pm(&mut seg.s[3]);
            seg.writeback_ms = pm(&mut seg.s[4]);
            seg.render_gpu_ms_p50 = (!seg.s[5].is_empty()).then(|| pct(&mut seg.s[5], 0.5));
            seg.flagged_per_frame = (
                seg.flagged.iter().sum::<usize>() as f64 / seg.flagged.len().max(1) as f64,
                seg.flagged.iter().cloned().max().unwrap_or(0),
            );
            eprintln!(
                "{:?} K={} {}: p50 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
                mode, k, scheme, seg.frame_ms_p50, seg.frame_ms_p99, seg.frame_ms_max
            );
            self.done.push(seg);
            self.cur += 1;
            self.frame = 0;
            self.step = 0;
            if self.cur >= self.cfgs.len() {
                self.finished = true;
            }
        }
    }

    pub fn write(&self, path: &Path, adapter: &str, surface: (u32, u32), present: &str) {
        #[derive(Serialize)]
        struct Out<'a> {
            schema: &'a str,
            git_commit: String,
            git_dirty: bool,
            adapter: &'a str,
            surface: (u32, u32),
            present_mode: &'a str,
            ring_tracers: usize,
            encounter_slots: usize,
            threads: usize,
            segments: &'a [Seg],
            notes: Vec<&'a str>,
        }
        let git = |a: &[&str]| {
            std::process::Command::new("git")
                .args(a)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_default()
        };
        let out = Out {
            schema: "cosmos-viewer/exp-040-frame/v1",
            git_commit: git(&["rev-parse", "HEAD"]),
            git_dirty: !git(&["status", "--porcelain"]).is_empty(),
            adapter,
            surface,
            present_mode: present,
            ring_tracers: self.n_ring,
            encounter_slots: 4096,
            threads: THREADS,
            segments: &self.done,
            notes: vec![
                "Frame time is host wall time between successive redraws: physics, synchronization, CPU fallback, rendering, HUD and present.",
                "Present mode AutoNoVsync, so frame time measures capacity, not the display refresh.",
                "The S window's 625 base steps of flagged work cycle through the physics steps; records written back are the gathered ones.",
                "Mode None dispatches physics without waiting; the other modes wait for the GPU at every synchronization.",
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
            "# EXP-040 Part E: frame budget with a CPU encounter fallback (generated)\n\ncommit `{}`{} · {} · {}×{} · {} · {} ring tracers + 4,096 S slots · {} fallback threads\n\n| Mode | K steps/frame | Scheme | Frames | Frame p50 ms | p99 | max | GPU steps + sync ms (p50, max) | Gather ms | CPU fallback ms | Writeback ms | GPU render ms p50 | Flagged per frame (mean, max) |\n|---|---:|---|---:|---:|---:|---:|---|---|---|---|---:|---|\n",
            out.git_commit,
            if out.git_dirty { " (dirty)" } else { "" },
            adapter,
            surface.0,
            surface.1,
            present,
            self.n_ring,
            THREADS
        );
        for s in &self.done {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.2}, {:.2} | {:.2}, {:.2} | {:.2}, {:.2} | {:.2}, {:.2} | {} | {:.0}, {} |",
                s.mode,
                s.k,
                s.scheme,
                s.frames,
                s.frame_ms_p50,
                s.frame_ms_p99,
                s.frame_ms_max,
                s.step_sync_ms.0,
                s.step_sync_ms.1,
                s.gather_ms.0,
                s.gather_ms.1,
                s.cpu_ms.0,
                s.cpu_ms.1,
                s.writeback_ms.0,
                s.writeback_ms.1,
                s.render_gpu_ms_p50
                    .map(|x| format!("{x:.3}"))
                    .unwrap_or("—".into()),
                s.flagged_per_frame.0,
                s.flagged_per_frame.1
            );
        }
        std::fs::write(path.with_extension("md"), md).expect("write");
    }
}

/// The encounter benchmark: EXP-040 Part E, or EXP-043 Stage 3 when a
/// moon radius is given.
pub enum Enc {
    E40(EncBench),
    E43(crate::encbench43::EncBench43),
}

impl Enc {
    pub fn physics(&mut self, ctx: &GpuContext, sim: &mut RingSim) -> u64 {
        match self {
            Enc::E40(e) => e.physics(ctx, sim),
            Enc::E43(e) => e.physics(ctx, sim),
        }
    }

    pub fn record(&mut self, frame_s: f64, render_ms: Option<f64>) {
        match self {
            Enc::E40(e) => e.record(frame_s, render_ms),
            Enc::E43(e) => e.record(frame_s, render_ms),
        }
    }

    pub fn finished(&self) -> bool {
        match self {
            Enc::E40(e) => e.finished,
            Enc::E43(e) => e.finished,
        }
    }

    pub fn write(&self, path: &Path, adapter: &str, surface: (u32, u32), present: &str) {
        match self {
            Enc::E40(e) => e.write(path, adapter, surface, present),
            Enc::E43(e) => e.write(path, adapter, surface, present),
        }
    }
}
