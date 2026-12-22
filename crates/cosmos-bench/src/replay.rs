//! Headless record and fresh-process replay checks for ring run files
//! (OPUS-REPLAY Run 2, RING-MILESTONES milestone 1 rows 2–3).
//!
//! ```text
//! cosmos-bench replay record --case edit12|split11|pause12 [--backend gpu|cpu] [--out-dir DIR]
//! cosmos-bench replay check  --case NAME [--backend gpu|cpu] [--dir DIR] [--report PATH]
//! cosmos-bench replay check  --file PATH [--case NAME] [--samples PATH] [--backend gpu|cpu]
//!                            [--control] [--report PATH]
//! cosmos-bench replay dump   --file PATH
//! cosmos-bench replay pair   (--file PATH | --case NAME) [--backend gpu|cpu] [--at T,...] [--report PATH]
//! ```
//!
//! `record` plays a scripted user through the same [`Session`] the viewer
//! uses (frames with step budgets, moon edits, pauses), writes the run file
//! `DIR/<case>.cosmosrp` and samples the tracer state at the script's
//! boundaries into `DIR/<case>.<backend>.samples.json` (validation readbacks
//! between batches; they never split a dispatch). Default `DIR` is
//! `target/replay-verify`, away from tracked evidence.
//!
//! `check` is meant to run in a fresh process. It reports exact and
//! numerical results separately and exits non-zero if any check fails:
//!
//! * **Exact.** The decoded events and final tick against the hand-written
//!   table for the case; the planner's actions under three presentation
//!   schedules (all at once, one step per frame, irregular budgets with
//!   pauses) against the recorded events; rejection of corrupted copies
//!   before any backend is built, with a running session left unchanged;
//!   tracer state unchanged across each recorded edit boundary.
//! * **Numerical.** Faithful replay against the recording process's samples
//!   at every sampled boundary (CPU: bit for bit; GPU: within 1e-6 absolute
//!   in position, the existing split bound used as a ceiling, with bitwise
//!   equality reported); replay under one-step frames against the boundary
//!   schedule; GPU against the CPU f64 control at the final tick (the
//!   existing 5e-6 relative bound for edit12, the same bound as a sanity
//!   ceiling for pause12, reported for split11); and for split11 the
//!   regrouped single-batch control (the existing 1e-6 absolute bound).
//!   None of these bounds certifies a new duration or population.

use crate::metadata;
use cosmos_core::replay::{
    Action, Event, Header, MAX_ENCODED_BYTES, MassEdit, Player, Receipt, Replay,
};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_gpu::GpuContext;
use cosmos_gpu::ring::PARKED_X;
use cosmos_gpu::ring_session::{GpuRing, GpuRingError};
use cosmos_reference::replay::{CpuRing, preflight};
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) const TRACERS: u64 = 512;
const MOON: f64 = 1e-5;
/// Existing GPU-vs-CPU bound after the seed-12 edit (tests/ring.rs).
const EDIT_REL_BOUND: f64 = 5e-6;
/// Existing seed-11 split bound, absolute position (tests/ring.rs).
const SPLIT_ABS_BOUND: f64 = 1e-6;
pub(crate) const DEFAULT_DIR: &str = "target/replay-verify";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Case {
    Edit12,
    Split11,
    Pause12,
}

const SPLIT: [u64; 9] = [1, 7, 13, 50, 3, 99, 1, 26, 200];

impl Case {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "edit12" => Some(Case::Edit12),
            "split11" => Some(Case::Split11),
            "pause12" => Some(Case::Pause12),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Case::Edit12 => "edit12",
            Case::Split11 => "split11",
            Case::Pause12 => "pause12",
        }
    }

    pub(crate) fn seed(self) -> u64 {
        match self {
            Case::Edit12 | Case::Pause12 => 12,
            Case::Split11 => 11,
        }
    }

    /// Hand-written from the shared acceptance cases in docs/OPUS-REPLAY.md,
    /// not derived from the recorder.
    pub(crate) fn expected(self) -> (Vec<Event>, u64) {
        let edit = |tick, before, after| {
            Event::Edit(MassEdit {
                tick,
                before,
                after,
            })
        };
        match self {
            Case::Edit12 => (
                vec![
                    Event::Advance(150),
                    edit(150, MOON, 6e-5),
                    Event::Advance(250),
                ],
                400,
            ),
            Case::Split11 => (SPLIT.iter().map(|&n| Event::Advance(n)).collect(), 400),
            Case::Pause12 => (
                vec![
                    edit(0, MOON, 0.0),
                    edit(0, 0.0, MOON),
                    Event::Advance(1),
                    edit(1, MOON, 0.0),
                ],
                1,
            ),
        }
    }

    /// What a user does, as session calls.
    fn script(self) -> Vec<Step> {
        use Step::*;
        match self {
            Case::Edit12 => vec![
                Frame(150),
                Sample("t150 before edit"),
                Edit(6e-5, true),
                Sample("t150 after edit"),
                Frame(250),
                Sample("t400 final"),
            ],
            Case::Split11 => {
                let mut s: Vec<Step> = SPLIT.iter().map(|&n| Frame(n)).collect();
                s.push(Sample("t400 final"));
                s
            }
            // Paused at tick zero: mass 0, mass 0 again (no-op), back to the
            // fixture mass; a zero-step frame; unpause for one step; an edit
            // at the terminal tick.
            Case::Pause12 => vec![
                Sample("t0 initial"),
                Edit(0.0, true),
                Edit(0.0, false),
                Edit(MOON, true),
                Sample("t0 after edits"),
                Frame(0),
                Frame(1),
                Edit(0.0, true),
                Sample("t1 final"),
            ],
        }
    }
}

enum Step {
    Frame(u64),
    /// Mass and whether it must change anything.
    Edit(f64, bool),
    Sample(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Backend {
    Gpu,
    Cpu,
}

impl Backend {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Backend::Gpu => "gpu",
            Backend::Cpu => "cpu",
        }
    }
}

/// Planar tracer state at a step boundary, planet-centred.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Boundary {
    pub(crate) label: String,
    pub(crate) tick: u64,
    pub(crate) pos: Vec<[f64; 2]>,
    pub(crate) vel: Vec<[f64; 2]>,
}

#[derive(Serialize, Deserialize)]
struct Samples {
    case: String,
    backend: String,
    file_bytes: usize,
    adapter: String,
    metadata: metadata::Metadata,
    boundaries: Vec<Boundary>,
}

#[derive(Debug, Serialize)]
struct Check {
    name: String,
    kind: &'static str,
    pass: bool,
    detail: String,
}

#[derive(Serialize)]
struct Report {
    command: String,
    case: Option<String>,
    backend: String,
    file: String,
    adapter: String,
    pass: bool,
    checks: Vec<Check>,
    metadata: metadata::Metadata,
}

/// Read tracer state for validation.
pub(crate) trait Probe: RingBackend {
    fn probe(&self) -> (Vec<[f64; 2]>, Vec<[f64; 2]>);
}

impl Probe for GpuRing {
    fn probe(&self) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        let (p, v) = self.sim.read_outputs(self.client());
        (
            p.iter().map(|q| [q[0] as f64, q[1] as f64]).collect(),
            v.iter().map(|q| [q[0] as f64, q[1] as f64]).collect(),
        )
    }
}

impl Probe for CpuRing {
    fn probe(&self) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        // Removed and lost tracers read as they do from the GPU (ADR-037,
        // ADR-038).
        let shown = |q: &[cosmos_core::Vec3], parked: [f64; 2]| {
            q.iter()
                .enumerate()
                .map(|(i, q)| if self.gone(i) { parked } else { [q.x, q.y] })
                .collect()
        };
        (
            shown(&self.wh.r, [PARKED_X as f64, 0.0]),
            shown(&self.wh.v, [0.0, 1.0]),
        )
    }
}

pub(crate) fn sample<B: Probe>(s: &Session<B>, label: &str) -> Boundary {
    let (pos, vel) = s.backend().probe();
    Boundary {
        label: label.into(),
        tick: s.tick(),
        pos,
        vel,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Diff {
    pub(crate) max_abs_pos: f64,
    pub(crate) max_abs_vel: f64,
    pub(crate) max_rel_pos: f64,
    pub(crate) bitwise: bool,
    pub(crate) non_finite: bool,
    /// Tracers removed or lost after a moon move in only one of the two runs; they
    /// count against `bitwise` but not in the maxima.
    pub(crate) gone_in_one: usize,
}

impl std::fmt::Display for Diff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "max |dx| {:.3e}, max |dv| {:.3e}, max |dx|/r0 {:.3e}, bitwise {}",
            self.max_abs_pos, self.max_abs_vel, self.max_rel_pos, self.bitwise
        )?;
        if self.non_finite {
            write!(f, ", NON-FINITE values")?;
        }
        if self.gone_in_one > 0 {
            write!(f, ", {} tracers gone in one run only", self.gone_in_one)?;
        }
        Ok(())
    }
}

pub(crate) fn diff(a: &Boundary, b: &Boundary, r0: &[f64]) -> Diff {
    let mut d = Diff {
        bitwise: a.pos.len() == b.pos.len(),
        ..Default::default()
    };
    let norm = |x: [f64; 2], y: [f64; 2]| ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2)).sqrt();
    let same = |x: [f64; 2], y: [f64; 2]| {
        x[0].to_bits() == y[0].to_bits() && x[1].to_bits() == y[1].to_bits()
    };
    for i in 0..a.pos.len().min(b.pos.len()) {
        let (pa, pb, va, vb) = (a.pos[i], b.pos[i], a.vel[i], b.vel[i]);
        if !(pa
            .iter()
            .chain(&pb)
            .chain(&va)
            .chain(&vb)
            .all(|x| x.is_finite()))
        {
            d.non_finite = true;
        }
        d.bitwise &= same(pa, pb) && same(va, vb);
        let gone = [pa, pb].map(|p| p[0] == PARKED_X as f64);
        if gone[0] != gone[1] {
            d.gone_in_one += 1;
            continue;
        }
        let dp = norm(pa, pb);
        d.max_abs_pos = d.max_abs_pos.max(dp);
        d.max_abs_vel = d.max_abs_vel.max(norm(va, vb));
        d.max_rel_pos = d.max_rel_pos.max(dp / r0[i]);
    }
    d
}

/// Initial planet-centred radius of each tracer.
pub(crate) fn radii(sc: &Scenario) -> Vec<f64> {
    let p = sc.state.massive.pos[0];
    sc.state
        .tracers
        .pos
        .iter()
        .map(|x| (*x - p).norm())
        .collect()
}

struct Opts {
    case: Option<Case>,
    backend: Backend,
    dir: Option<PathBuf>,
    file: Option<PathBuf>,
    samples: Option<PathBuf>,
    report: Option<PathBuf>,
    control: bool,
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench replay record --case edit12|split11|pause12 [--backend gpu|cpu] [--out-dir DIR]\n\
         \x20      cosmos-bench replay check (--case NAME [--dir DIR] | --file PATH [--case NAME] [--samples PATH] [--control])\n\
         \x20                                [--backend gpu|cpu] [--report PATH]\n\
         \x20      cosmos-bench replay dump --file PATH\n\
         \x20      cosmos-bench replay pair (--file PATH | --case NAME) [--backend gpu|cpu] [--at T,...] [--report PATH]\n\
         \x20      cosmos-bench replay report --file PATH [--at T,...] [--unedited] [--out PATH]"
    );
    ExitCode::from(2)
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        case: None,
        backend: Backend::Gpu,
        dir: None,
        file: None,
        samples: None,
        report: None,
        control: false,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--case" => {
                let v = val()?;
                o.case = Some(Case::parse(&v).ok_or_else(|| format!("unknown case {v}"))?);
            }
            "--backend" => {
                o.backend = match val()?.as_str() {
                    "gpu" => Backend::Gpu,
                    "cpu" => Backend::Cpu,
                    v => return Err(format!("unknown backend {v}")),
                }
            }
            "--out-dir" | "--dir" => o.dir = Some(PathBuf::from(val()?)),
            "--file" => o.file = Some(PathBuf::from(val()?)),
            "--samples" => o.samples = Some(PathBuf::from(val()?)),
            "--report" => o.report = Some(PathBuf::from(val()?)),
            "--control" => o.control = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(o)
}

pub fn run(args: &[String]) -> ExitCode {
    let Some(cmd) = args.first() else {
        return usage();
    };
    if cmd == "pair" {
        return crate::pair::run(&args[1..]);
    }
    if cmd == "report" {
        return crate::m2report::run(&args[1..]);
    }
    let opts = match parse(&args[1..]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return usage();
        }
    };
    match cmd.as_str() {
        "record" => record(&opts),
        "check" => check(&opts),
        "dump" => dump(&opts),
        _ => usage(),
    }
}

pub(crate) fn read_run_file(path: &Path) -> Result<Vec<u8>, String> {
    let len = std::fs::metadata(path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?
        .len();
    if len > MAX_ENCODED_BYTES {
        return Err(format!(
            "{} is {len} bytes, larger than any valid run file",
            path.display()
        ));
    }
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Write the whole file or nothing.
pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".partial");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

fn dump(o: &Opts) -> ExitCode {
    let Some(file) = &o.file else {
        return usage();
    };
    match read_run_file(file).and_then(|b| Replay::decode(&b).map_err(|e| e.to_string())) {
        Ok(r) => {
            print!("{r}");
            match r.scenario() {
                Ok(_) => println!("fixture     regenerated here, initial hash matches"),
                Err(e) => println!("fixture     DOES NOT VERIFY: {e}"),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            ExitCode::FAILURE
        }
    }
}

pub(crate) fn gpu() -> Result<GpuContext, String> {
    GpuContext::new().map_err(|e| format!("no Vulkan GPU: {e}"))
}

fn receipt(meta: &metadata::Metadata, backend: String, driver: String) -> Receipt {
    let dirty = if meta.git_dirty { "-dirty" } else { "" };
    Receipt {
        revision: format!("{}{dirty} (cosmos-bench replay record)", meta.git_commit),
        backend,
        driver,
    }
}

fn record(o: &Opts) -> ExitCode {
    let Some(case) = o.case else {
        return usage();
    };
    let dir = o.dir.clone().unwrap_or_else(|| PathBuf::from(DEFAULT_DIR));
    let meta = metadata::collect();
    let (header, sc) = Header::ring_scenario(case.seed(), TRACERS).expect("standard ring");
    let result = match o.backend {
        Backend::Gpu => gpu().and_then(|ctx| {
            let info = ctx.adapter.get_info();
            let rc = receipt(
                &meta,
                format!("{} ({:?})", info.name, info.backend),
                format!("{} {}", info.driver, info.driver_info),
            );
            let ring = GpuRing::for_record(&ctx, &header, &sc).map_err(|e| e.to_string())?;
            let s = Session::record(ring, header, rc).map_err(|e| e.to_string())?;
            play_script(s, case).map(|(b, s)| (b, s, ctx.adapter_summary()))
        }),
        Backend::Cpu => {
            let rc = receipt(&meta, "cpu f64 reference".into(), String::new());
            CpuRing::new(&sc, header.dt)
                .and_then(|ring| Session::record(ring, header, rc).map_err(|e| e.to_string()))
                .and_then(|s| play_script(s, case))
                .map(|(b, s)| (b, s, "cpu".to_string()))
        }
    };
    let (bytes, boundaries, adapter) = match result {
        Ok(r) => r,
        Err(e) => {
            eprintln!("record {}: {e}", case.name());
            return ExitCode::FAILURE;
        }
    };
    let file = dir.join(format!("{}.cosmosrp", case.name()));
    let samples_path = dir.join(format!("{}.{}.samples.json", case.name(), o.backend.name()));
    let samples = Samples {
        case: case.name().into(),
        backend: o.backend.name().into(),
        file_bytes: bytes.len(),
        adapter,
        metadata: meta,
        boundaries,
    };
    let json = serde_json::to_vec_pretty(&samples).expect("samples serialize");
    if let Err(e) = write_file(&file, &bytes).and_then(|_| write_file(&samples_path, &json)) {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    print!("{}", Replay::decode(&bytes).expect("own record decodes"));
    println!("wrote {} and {}", file.display(), samples_path.display());
    ExitCode::SUCCESS
}

fn play_script<B: Probe>(
    mut s: Session<B>,
    case: Case,
) -> Result<(Vec<u8>, Vec<Boundary>), String> {
    let mut out = Vec::new();
    for step in case.script() {
        match step {
            Step::Frame(n) => {
                s.frame(n).map_err(|e| e.to_string())?;
            }
            Step::Edit(m, changes) => {
                let changed = s.edit_moon_mass(m).map_err(|e| e.to_string())?;
                if changed != changes {
                    return Err(format!(
                        "edit to {m:e}: expected change {changes}, got {changed}"
                    ));
                }
            }
            Step::Sample(label) => out.push(sample(&s, label)),
        }
    }
    Ok((s.encode().map_err(|e| e.to_string())?, out))
}

struct Checks(Vec<Check>);

impl Checks {
    fn add(&mut self, name: &str, kind: &'static str, pass: bool, detail: impl Into<String>) {
        let detail = detail.into();
        println!(
            "{}  [{kind}] {name}: {detail}",
            if pass { "PASS" } else { "FAIL" }
        );
        self.0.push(Check {
            name: name.into(),
            kind,
            pass,
            detail,
        });
    }
}

fn check(o: &Opts) -> ExitCode {
    let (file, samples_path) = match (&o.file, o.case, &o.dir) {
        (Some(f), _, _) => (f.clone(), o.samples.clone()),
        (None, Some(c), dir) => {
            let dir = dir.clone().unwrap_or_else(|| PathBuf::from(DEFAULT_DIR));
            (
                dir.join(format!("{}.cosmosrp", c.name())),
                Some(o.samples.clone().unwrap_or_else(|| {
                    dir.join(format!("{}.{}.samples.json", c.name(), o.backend.name()))
                })),
            )
        }
        _ => return usage(),
    };
    let report_path = o.report.clone().unwrap_or_else(|| {
        let stem = o
            .case
            .map(|c| c.name().to_string())
            .or_else(|| file.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "run".into());
        o.dir
            .clone()
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DIR))
            .join(format!("{stem}.{}.check.json", o.backend.name()))
    });
    let samples = match &samples_path {
        None => None,
        Some(p) => match std::fs::read(p)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Samples>(&b).map_err(|e| e.to_string()))
        {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("cannot read recording samples {}: {e}", p.display());
                return ExitCode::from(2);
            }
        },
    };

    let mut checks = Checks(Vec::new());
    let mut adapter = "cpu".to_string();
    let bytes = match read_run_file(&file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    match o.backend {
        Backend::Cpu => run_checks(o, &bytes, samples.as_ref(), &mut checks, &|r, sc| {
            preflight(r, &sc)?;
            CpuRing::new(&sc, r.header().dt)
        }),
        Backend::Gpu => match gpu() {
            Ok(ctx) => {
                adapter = ctx.adapter_summary();
                run_checks(o, &bytes, samples.as_ref(), &mut checks, &|r, sc| {
                    preflight(r, &sc).map_err(GpuRingError)?;
                    GpuRing::for_record(&ctx, r.header(), &sc)
                });
            }
            Err(e) => checks.add("GPU available", "setup", false, e),
        },
    }

    let pass = checks.0.iter().all(|c| c.pass) && !checks.0.is_empty();
    let report = Report {
        command: std::env::args().collect::<Vec<_>>().join(" "),
        case: o.case.map(|c| c.name().into()),
        backend: o.backend.name().into(),
        file: file.display().to_string(),
        adapter,
        pass,
        checks: checks.0,
        metadata: metadata::collect(),
    };
    let json = serde_json::to_vec_pretty(&report).expect("report serializes");
    if let Err(e) = write_file(&report_path, &json) {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    println!(
        "{} · report {}",
        if pass { "ALL PASS" } else { "FAILED" },
        report_path.display()
    );
    if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

pub(crate) type Build<'a, B> =
    dyn Fn(&Replay, Scenario) -> Result<B, <B as RingBackend>::Error> + 'a;

fn run_checks<B: Probe>(
    o: &Opts,
    bytes: &[u8],
    samples: Option<&Samples>,
    checks: &mut Checks,
    build: &Build<'_, B>,
) where
    B::Error: Display,
{
    // Decode and verify before anything else.
    let replay = match Replay::decode(bytes) {
        Ok(r) => r,
        Err(e) => {
            checks.add("decode and validate", "exact", false, e.to_string());
            return;
        }
    };
    let sc = match replay.scenario() {
        Ok(sc) => sc,
        Err(e) => {
            checks.add("fixture regenerates", "exact", false, e.to_string());
            return;
        }
    };
    checks.add(
        "decode, validate, regenerate fixture",
        "exact",
        true,
        format!(
            "seed {}, {} tracers, {} events, final tick {}, hash {:#018x}",
            replay.header().seed,
            replay.header().tracers,
            replay.events().len(),
            replay.final_tick(),
            replay.header().initial_hash
        ),
    );
    if let Err(e) = preflight(&replay, &sc) {
        checks.add("moon edits preflight", "exact", false, e);
        return;
    }
    if replay.several().is_some() {
        let how = "has several moons: checked by `cargo test -p cosmos-gpu --test moons`";
        checks.add("a run these checks cover", "exact", false, how.to_string());
        return;
    }
    if let Some(case) = o.case {
        let (events, end) = case.expected();
        let same = replay.events() == events.as_slice()
            && replay.final_tick() == end
            && replay.header().seed == case.seed()
            && replay.header().tracers == TRACERS;
        let detail = if same {
            format!(
                "{} events match the hand-written table, final tick {end}",
                events.len()
            )
        } else {
            format!(
                "expected {events:?} to tick {end}, found {:?} to tick {}",
                replay.events(),
                replay.final_tick()
            )
        };
        checks.add("events and final tick", "exact", same, detail);
    }
    schedules(&replay, checks);
    rejection(&replay, bytes, &sc, checks, build);
    numerics(o, &replay, &sc, samples, checks, build);
}

/// Planner actions under different presentation schedules must reproduce
/// the recorded events exactly.
fn schedules(replay: &Replay, checks: &mut Checks) {
    let expect: Vec<Action> = {
        let mut tick = 0;
        replay
            .events()
            .iter()
            .map(|e| match *e {
                Event::Advance(n) => {
                    tick += n;
                    Action::Advance {
                        start: tick - n,
                        steps: n,
                    }
                }
                Event::Edit(m) => Action::Edit(m),
                Event::Move(m) => Action::Move(m),
                Event::Moons(m) => Action::Moons(m),
            })
            .collect()
    };
    let run = |budget: &mut dyn FnMut(usize) -> u64| -> Result<Vec<Action>, String> {
        let (mut p, _) = Player::new(replay).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let mut f = 0usize;
        while !p.is_finished() {
            out.extend(p.frame(budget(f)));
            f += 1;
            if f > 10_000_000 {
                return Err("playback stalled".into());
            }
        }
        Ok(out)
    };
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let mut lcg = move |_| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) % 121
    };
    // One step per frame is only practical for short records.
    let slow = replay.final_tick() <= 1_000_000;
    let mut results = vec![
        ("all at once", run(&mut |_| u64::MAX)),
        ("irregular 0..=120 with pauses", run(&mut lcg)),
    ];
    if slow {
        results.push(("one step per frame", run(&mut |_| 1)));
    }
    for (name, r) in results {
        let (pass, detail) = match r {
            Ok(a) if a == expect => (true, format!("{} actions, batches intact", a.len())),
            Ok(a) => (false, format!("actions differ: {a:?}")),
            Err(e) => (false, e),
        };
        checks.add(&format!("planner schedule: {name}"), "exact", pass, detail);
    }
}

/// Corrupted copies are refused before a backend is built, and a running
/// session is left exactly as it was.
fn rejection<B: Probe>(
    replay: &Replay,
    good: &[u8],
    sc: &Scenario,
    checks: &mut Checks,
    build: &Build<'_, B>,
) where
    B::Error: Display,
{
    let mut live = match build(replay, sc.clone())
        .map_err(|e| e.to_string())
        .and_then(|b| {
            Session::record(b, *replay.header(), Receipt::default()).map_err(|e| e.to_string())
        }) {
        Ok(s) => s,
        Err(e) => {
            checks.add("bad files leave the running run intact", "exact", false, e);
            return;
        }
    };
    let setup = live
        .frame(10)
        .map_err(|e| e.to_string())
        .and_then(|_| live.edit_moon_mass(2e-5).map_err(|e| e.to_string()));
    if let Err(e) = setup {
        checks.add("bad files leave the running run intact", "exact", false, e);
        return;
    }
    let Ok(snapshot) = live.encode() else {
        checks.add(
            "bad files leave the running run intact",
            "exact",
            false,
            "not recording",
        );
        return;
    };
    let state = sample(&live, "live");

    // Byte offsets of the version-1 layout.
    let receipt_len: usize = {
        let mut off = 75;
        for _ in 0..3 {
            let n = u32::from_le_bytes(good[off..off + 4].try_into().unwrap()) as usize;
            off += 4 + n;
        }
        off - 75
    };
    let events_at = 75 + receipt_len + 8;
    let put = |b: &mut Vec<u8>, at: usize, v: u64| b[at..at + 8].copy_from_slice(&v.to_le_bytes());
    let mut bad: Vec<(&str, Vec<u8>)> = Vec::new();
    bad.push(("truncated by one byte", good[..good.len() - 1].to_vec()));
    let mut b = good.to_vec();
    b[0] = b'X';
    bad.push(("bad magic", b));
    let mut b = good.to_vec();
    b[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    bad.push(("unknown format version", b));
    let mut b = good.to_vec();
    let h = replay.header().initial_hash;
    put(&mut b, 67, h ^ 1);
    bad.push(("wrong initial hash", b));
    let mut b = good.to_vec();
    b.push(0);
    bad.push(("trailing byte", b));
    let mut b = good.to_vec();
    let end = b.len() - 8;
    put(&mut b, end, replay.final_tick() + 1);
    bad.push(("inconsistent final tick", b));
    match replay.events().first() {
        Some(Event::Advance(_)) => {
            let mut b = good.to_vec();
            put(&mut b, events_at + 9, 0);
            bad.push(("zero advance", b));
        }
        Some(Event::Edit(_)) => {
            let mut b = good.to_vec();
            put(&mut b, events_at + 25, (-1e-5f64).to_bits());
            bad.push(("negative mass", b));
        }
        Some(Event::Move(_)) => {
            let mut b = good.to_vec();
            put(&mut b, events_at + 17, f64::NAN.to_bits());
            bad.push(("non-finite moon position", b));
        }
        // Not reached: such a run was refused above.
        Some(Event::Moons(_)) | None => {}
    }
    let mut refused = Vec::new();
    let mut all = true;
    for (name, bytes) in &bad {
        let built = std::cell::Cell::new(false);
        let r: Result<Session<B>, _> = Session::open(bytes, |r, sc| {
            built.set(true);
            build(r, sc)
        });
        match r {
            Err(e) if !built.get() => refused.push(format!("{name}: {e}")),
            Err(e) => {
                all = false;
                refused.push(format!(
                    "{name}: refused only after building a backend: {e}"
                ));
            }
            Ok(_) => {
                all = false;
                refused.push(format!("{name}: ACCEPTED"));
            }
        }
    }
    let unchanged = live.encode().ok().as_deref() == Some(snapshot.as_slice())
        && live.tick() == 10
        && diff(&state, &sample(&live, "live"), &vec![1.0; state.pos.len()]).bitwise;
    let continues = live.frame(5).is_ok() && live.tick() == 15;
    checks.add(
        "corrupted copies refused before simulation",
        "exact",
        all,
        refused.join("; "),
    );
    checks.add(
        "bad files leave the running run intact",
        "exact",
        unchanged && continues,
        format!("record and tracer state unchanged: {unchanged}; keeps running: {continues}"),
    );
}

/// Replay `replay` stopping at each tick in `stops` (whole recorded batches
/// only, so each stop must be a batch boundary), sampling there.
fn replay_at<B: Probe>(
    replay: &Replay,
    build: &Build<'_, B>,
    stops: &[u64],
) -> Result<Vec<Boundary>, String>
where
    B::Error: Display,
{
    let bytes = replay.encode();
    let mut s: Session<B> = Session::open(&bytes, build).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for &t in stops {
        let budget = t
            .checked_sub(s.tick())
            .ok_or_else(|| format!("stop {t} behind tick {}", s.tick()))?;
        s.frame(budget).map_err(|e| e.to_string())?;
        if s.tick() != t {
            return Err(format!(
                "tick {t} is not a batch boundary (reached {})",
                s.tick()
            ));
        }
        out.push(sample(&s, &format!("replay t{t}")));
    }
    Ok(out)
}

fn numerics<B: Probe>(
    o: &Opts,
    replay: &Replay,
    sc: &Scenario,
    samples: Option<&Samples>,
    checks: &mut Checks,
    build: &Build<'_, B>,
) where
    B::Error: Display,
{
    let r0 = radii(sc);
    let end = replay.final_tick();
    let exact = o.backend == Backend::Cpu;
    let same_bound = if exact { 0.0 } else { SPLIT_ABS_BOUND };

    // 1. The recording process's own edit boundaries: tracers unchanged.
    if let Some(s) = samples {
        let ok_backend = s.backend == o.backend.name();
        checks.add(
            "recording samples match this backend",
            "setup",
            ok_backend,
            format!("samples from {} on {}", s.backend, s.adapter),
        );
        for w in s.boundaries.windows(2) {
            if w[0].tick == w[1].tick {
                let d = diff(&w[0], &w[1], &r0);
                checks.add(
                    &format!(
                        "tracers unchanged across '{}' -> '{}'",
                        w[0].label, w[1].label
                    ),
                    "exact",
                    d.bitwise,
                    d.to_string(),
                );
            }
        }
    }

    // 2. Faithful replay stopping at each sampled boundary, against the
    //    recording.
    let mut stops: Vec<u64> = samples
        .map(|s| s.boundaries.iter().map(|b| b.tick).collect())
        .unwrap_or_default();
    stops.push(end);
    stops.dedup();
    let at_stops = match replay_at(replay, build, &stops) {
        Ok(v) => v,
        Err(e) => {
            checks.add("faithful replay", "numerical", false, e);
            return;
        }
    };
    let final_replay = at_stops.last().expect("final stop").clone();
    if let Some(s) = samples {
        for b in &s.boundaries {
            let r = at_stops.iter().find(|x| x.tick == b.tick).expect("stop");
            let d = diff(b, r, &r0);
            let pass = !d.non_finite
                && if exact {
                    d.bitwise
                } else {
                    d.max_abs_pos <= same_bound
                };
            checks.add(
                &format!("replay vs recording at '{}'", b.label),
                "numerical",
                pass,
                format!(
                    "{d} (bound: {})",
                    if exact {
                        "bit for bit".to_string()
                    } else {
                        format!("|dx| <= {same_bound:e}")
                    }
                ),
            );
        }
    }

    // 3. A different presentation schedule: one step per frame.
    if end <= 1_000_000 {
        let one_step = (|| -> Result<Boundary, String> {
            let bytes = replay.encode();
            let mut s: Session<B> = Session::open(&bytes, build).map_err(|e| e.to_string())?;
            while !s.is_finished() {
                s.frame(1).map_err(|e| e.to_string())?;
            }
            Ok(sample(&s, "one step per frame"))
        })();
        match one_step {
            Ok(b) => {
                let d = diff(&final_replay, &b, &r0);
                let pass = !d.non_finite
                    && if exact {
                        d.bitwise
                    } else {
                        d.max_abs_pos <= same_bound
                    };
                checks.add(
                    "one-step frames vs boundary schedule, final tick",
                    "numerical",
                    pass,
                    d.to_string(),
                );
            }
            Err(e) => checks.add("one-step frames replay", "numerical", false, e),
        }
    }

    // 4. Controls.
    let control = o.case.is_some() || o.control;
    if o.backend == Backend::Gpu && control {
        let cpu = (|| -> Result<Boundary, String> {
            let bytes = replay.encode();
            let mut s: Session<CpuRing> = Session::open(&bytes, |r, sc| {
                preflight(r, &sc)?;
                CpuRing::new(&sc, r.header().dt)
            })
            .map_err(|e| e.to_string())?;
            s.frame(u64::MAX).map_err(|e| e.to_string())?;
            Ok(sample(&s, "cpu f64"))
        })();
        match cpu {
            Ok(c) => {
                let d = diff(&final_replay, &c, &r0);
                let gated = matches!(o.case, Some(Case::Edit12 | Case::Pause12));
                let pass = !d.non_finite && (!gated || d.max_rel_pos < EDIT_REL_BOUND);
                let bound = if gated {
                    format!("bound |dx|/r0 < {EDIT_REL_BOUND:e}")
                } else {
                    "reported only".into()
                };
                checks.add(
                    "GPU replay vs CPU f64 control, final tick",
                    "numerical",
                    pass,
                    format!("{d} ({bound})"),
                );
            }
            Err(e) => checks.add("CPU f64 control", "numerical", false, e),
        }
    }
    if o.case == Some(Case::Split11) {
        if o.backend == Backend::Gpu {
            let whole = (|| -> Result<Boundary, String> {
                let b = build(replay, sc.clone()).map_err(|e| e.to_string())?;
                let mut s = Session::record(b, *replay.header(), Receipt::default())
                    .map_err(|e| e.to_string())?;
                s.frame(end).map_err(|e| e.to_string())?;
                Ok(sample(&s, "one batch"))
            })();
            match whole {
                Ok(w) => {
                    let d = diff(&final_replay, &w, &r0);
                    checks.add(
                        "regrouped control: 9 recorded batches vs one batch of 400",
                        "numerical",
                        !d.non_finite && d.max_abs_pos < SPLIT_ABS_BOUND,
                        format!("{d} (bound |dx| < {SPLIT_ABS_BOUND:e})"),
                    );
                }
                Err(e) => checks.add("regrouped control", "numerical", false, e),
            }
        } else {
            checks.add(
                "regrouped control",
                "numerical",
                true,
                "not applicable: CPU f64 stepping does not depend on grouping",
            );
        }
    }
}
