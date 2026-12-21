//! `cosmos-bench replay pair`: a recorded run against its no-moon control
//! and its unedited twin (MILESTONE-2-PLAN package A, demo 1).
//!
//! ```text
//! cosmos-bench replay pair (--file PATH | --case edit12|split11|pause12)
//!                          [--backend gpu|cpu] [--at T,...] [--report PATH]
//! ```
//!
//! The twins come from `cosmos_core::pair`: same fixture, tracer labels,
//! initial hash and batch boundaries. All three runs replay faithfully in
//! lockstep, one recorded batch per frame. `--case` builds the case's record
//! from the hand-written table in `replay.rs` instead of reading a file.
//!
//! **Exact** (exit 1 if any fails): twins share the header and boundaries;
//! all three states are bitwise equal at tick 0 before any edit; tracer
//! states are still bitwise equal at the first tick whose inputs differ (an
//! edit never moves a tracer), and that tick equals the primary's first
//! edit tick for the unedited twin and 0 for the control; every radial
//! histogram counts every tracer; all runs end at the same tick.
//!
//! **Numerical, exploratory.** Position differences after the first
//! differing input, and radial deficits `primary / control − 1` at each
//! edit tick, the final tick and any `--at` tick. The profile observable is
//! the protocol's 300-bin radial count over [0.55, 0.85): f64 radius for the
//! CPU backend; for the GPU backend the kernel's f32 radius binned by the
//! CPU twin of the package D contract from a validation readback (the GPU
//! histogram kernel replaces it when it lands). No number here is a
//! validated accuracy or lane-depth claim.

use crate::metadata;
use crate::replay::{
    Backend, Boundary, Build, Case, DEFAULT_DIR, Probe, TRACERS, diff, gpu, radii, read_run_file,
    sample, write_file,
};
use cosmos_core::pair::{InputDifference, Pair, Twin, first_input_difference, same_boundaries};
use cosmos_core::replay::{Event, Header, Receipt, Replay};
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS, Scenario};
use cosmos_core::session::Session;
use cosmos_core::timeline::Timeline;
use cosmos_gpu::ring_session::{GpuRing, GpuRingError};
use cosmos_reference::lanes;
use cosmos_reference::profile::{self, RadialHistogram};
use cosmos_reference::replay::{CpuRing, preflight};
use cosmos_reference::wh::WhTracers;
use serde::Serialize;
use std::fmt::Display;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

/// Below this many control tracers per bin the Poisson z of
/// `lanes::deficit` is flagged as unreliable.
const MIN_POISSON_COUNT: u64 = 20;

/// A backend whose radial profile can be measured at a boundary.
trait Profile: Probe {
    /// Histogram and a description of how it was measured. `r0` holds the
    /// kernel's per-tracer f32 radius parameter (GPU only). The third value
    /// says whether a GPU histogram equals the CPU twin on the same state
    /// (`None` where there is no GPU kernel).
    fn radial(&self, r0: &[f32]) -> (RadialHistogram, &'static str, Option<bool>);
    /// Every bit of the stepped tracer state (CPU: f64 positions and
    /// velocities; GPU: the raw polar state, not the drawable outputs, which
    /// only a dispatch rewrites).
    fn raw_bits(&self) -> Vec<u64>;
}

impl Profile for CpuRing {
    fn radial(&self, _: &[f32]) -> (RadialHistogram, &'static str, Option<bool>) {
        let mut h = RadialHistogram::empty();
        for p in &self.wh.r {
            let r = (p.x * p.x + p.y * p.y).sqrt();
            if !r.is_finite() {
                h.non_finite += 1;
            } else if r < lanes::R_MIN {
                h.below += 1;
            } else {
                match lanes::bin_of(r) {
                    Some(b) => h.bins[b] += 1,
                    None => h.above += 1,
                }
            }
        }
        (h, "cpu f64 state, lanes::bin_of of sqrt(x² + y²)", None)
    }

    fn raw_bits(&self) -> Vec<u64> {
        let wh = &self.wh;
        wh.r.iter()
            .zip(&wh.v)
            .flat_map(|(r, v)| [r.x, r.y, r.z, v.x, v.y, v.z].map(f64::to_bits))
            .collect()
    }
}

impl Profile for GpuRing {
    fn radial(&self, r0: &[f32]) -> (RadialHistogram, &'static str, Option<bool>) {
        let gpu = cosmos_gpu::profile::Profiler::new(self.client())
            .histogram(self.client(), &self.sim)
            .expect("wh_polar ring")
            .hist;
        // Validation: the CPU twin on a readback of the same state.
        let dr: Vec<f32> = self
            .sim
            .read_state(self.client())
            .iter()
            .map(|s| s[0])
            .collect();
        let twin = profile::histogram_polar(r0, &dr);
        let same = gpu == twin;
        (
            gpu,
            "GPU integer histogram of the f32 polar radius (cosmos_gpu::profile), checked against the CPU twin on a readback",
            Some(same),
        )
    }

    fn raw_bits(&self) -> Vec<u64> {
        self.sim
            .read_state(self.client())
            .iter()
            .flatten()
            .map(|x| x.to_bits() as u64)
            .collect()
    }
}

struct Opts {
    case: Option<Case>,
    file: Option<PathBuf>,
    backend: Backend,
    at: Vec<u64>,
    report: Option<PathBuf>,
}

/// Ticks of the moon's mass edits and moves, in order.
fn change_ticks(r: &Replay) -> Vec<u64> {
    Timeline::new(r).markers.iter().map(|m| m.tick).collect()
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench replay pair (--file PATH | --case edit12|split11|pause12)\n\
         \x20                               [--backend gpu|cpu] [--at T,...] [--report PATH]"
    );
    ExitCode::from(2)
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        case: None,
        file: None,
        backend: Backend::Gpu,
        at: Vec::new(),
        report: None,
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
            "--file" => o.file = Some(PathBuf::from(val()?)),
            "--backend" => {
                o.backend = match val()?.as_str() {
                    "gpu" => Backend::Gpu,
                    "cpu" => Backend::Cpu,
                    v => return Err(format!("unknown backend {v}")),
                }
            }
            "--at" => {
                for t in val()?.split(',').filter(|t| !t.is_empty()) {
                    o.at.push(t.parse().map_err(|_| format!("--at: bad tick {t}"))?);
                }
            }
            "--report" => o.report = Some(PathBuf::from(val()?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if o.case.is_some() == o.file.is_some() {
        return Err("give exactly one of --file and --case".into());
    }
    Ok(o)
}

/// Labels every reported number carries (MILESTONE-2-PLAN "Label before
/// showing").
#[derive(Serialize)]
struct Label {
    observable: String,
    sample: String,
    duration_ticks: u64,
    control: String,
    comparator: String,
    status: &'static str,
}

#[derive(Serialize)]
struct CheckOut {
    name: String,
    kind: &'static str,
    pass: bool,
    detail: String,
}

#[derive(Serialize)]
struct TwinOut {
    twin: &'static str,
    events: usize,
    /// First tick whose inputs differ from the primary (record-derived).
    first_input_difference: Option<u64>,
    mass_primary_after: Option<f64>,
    mass_twin_after: Option<f64>,
    restart_only: Option<bool>,
    /// First probed boundary where tracer states differ, if any.
    first_tracer_difference_at_or_before: Option<u64>,
    final_max_abs_pos: f64,
    final_max_rel_pos: f64,
    final_bitwise: bool,
    label: Label,
}

#[derive(Serialize)]
struct LaneOut {
    nearest: &'static str,
    r: f64,
    depth: f64,
    z_min: f64,
}

#[derive(Serialize)]
struct Series {
    run: &'static str,
    /// Contract order: 300 bins, below, above, non-finite.
    counters: Vec<u64>,
}

#[derive(Serialize)]
struct ProfileOut {
    tick: u64,
    /// Primary edits applied by this boundary.
    epoch: usize,
    measured_by: &'static str,
    series: Vec<Series>,
    deficit_vs_control: Vec<f64>,
    z_vs_control: Vec<f64>,
    lanes_vs_control: Vec<LaneOut>,
    unedited_deficit_vs_control: Vec<f64>,
    /// Fewest control tracers in a searched bin; below
    /// [`MIN_POISSON_COUNT`] the z-scores are not meaningful.
    min_control_count: u64,
    label: Label,
}

#[derive(Serialize)]
struct PairReport {
    source: String,
    backend: &'static str,
    adapter: String,
    seed: u64,
    tracers: u64,
    final_tick: u64,
    boundaries: usize,
    metadata: metadata::Metadata,
    twins: Vec<TwinOut>,
    profiles: Vec<ProfileOut>,
    checks: Vec<CheckOut>,
    pass: bool,
}

#[derive(Default)]
struct Checks(Vec<CheckOut>);

impl Checks {
    fn add(&mut self, name: &str, kind: &'static str, pass: bool, detail: impl Into<String>) {
        let detail = detail.into();
        println!(
            "{}  [{kind}] {name}: {detail}",
            if pass { "PASS" } else { "FAIL" }
        );
        self.0.push(CheckOut {
            name: name.into(),
            kind,
            pass,
            detail,
        });
    }

    fn pass(&self) -> bool {
        self.0.iter().all(|c| c.pass)
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return usage();
        }
    };
    let (primary, source) = match load(&o) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let pair = match Pair::new(primary) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{source}: cannot derive twins: {e}");
            return ExitCode::FAILURE;
        }
    };
    let bounds = pair.boundaries();
    let mut ticks: Vec<u64> = change_ticks(&pair.primary);
    ticks.push(pair.primary.final_tick());
    for &t in &o.at {
        if bounds.binary_search(&t).is_err() {
            let after = bounds.partition_point(|&b| b <= t);
            eprintln!(
                "--at {t} is not a recorded boundary; nearest are {} and {}",
                bounds[after - 1],
                bounds.get(after).map_or("none".to_string(), u64::to_string)
            );
            return ExitCode::from(2);
        }
        ticks.push(t);
    }
    ticks.sort_unstable();
    ticks.dedup();

    let mut checks = Checks::default();
    let meta = metadata::collect();
    let header = *pair.primary.header();
    println!(
        "pair  {source}: seed {}, {} tracers, {} events, final tick {}, {} boundaries",
        header.seed,
        header.tracers,
        pair.primary.events().len(),
        pair.primary.final_tick(),
        bounds.len()
    );
    for which in [Twin::NoMoon, Twin::Unedited] {
        let t = pair.twin(which);
        checks.add(
            &format!("{} shares the fixture and boundaries", which.name()),
            "exact",
            t.header() == pair.primary.header()
                && same_boundaries(t, &pair.primary)
                && t.final_tick() == pair.primary.final_tick(),
            format!(
                "{} events, {} advances, final tick {}",
                t.events().len(),
                t.advances().count(),
                t.final_tick()
            ),
        );
    }
    let result = match o.backend {
        Backend::Cpu => {
            let build = |r: &Replay, sc: Scenario| -> Result<CpuRing, String> {
                preflight(r, &sc)?;
                CpuRing::new(&sc, r.header().dt)
            };
            run_pair(&pair, &build, &[], &ticks, &mut checks).map(|o| (o, "cpu".to_string()))
        }
        Backend::Gpu => gpu().and_then(|ctx| {
            let sc = pair.primary.scenario().map_err(|e| e.to_string())?;
            let wh =
                WhTracers::new(&sc.state, &sc.force, header.dt).map_err(|e| format!("{e:?}"))?;
            let r0 = profile::polar_r0(&wh);
            let build = |r: &Replay, sc: Scenario| -> Result<GpuRing, GpuRingError> {
                preflight(r, &sc).map_err(GpuRingError)?;
                GpuRing::for_record(&ctx, r.header(), &sc)
            };
            run_pair(&pair, &build, &r0, &ticks, &mut checks).map(|o| (o, ctx.adapter_summary()))
        }),
    };
    let ((twins, profiles), adapter) = match result {
        Ok(r) => r,
        Err(e) => {
            checks.add("replay pair", "setup", false, e);
            (Default::default(), String::new())
        }
    };
    let pass = checks.pass();
    let report = PairReport {
        source: source.clone(),
        backend: o.backend.name(),
        adapter,
        seed: header.seed,
        tracers: header.tracers,
        final_tick: pair.primary.final_tick(),
        boundaries: bounds.len(),
        metadata: meta,
        twins,
        profiles,
        checks: checks.0,
        pass,
    };
    let path = o.report.clone().unwrap_or_else(|| {
        let stem = match (&o.file, o.case) {
            (Some(f), _) => f
                .file_stem()
                .map_or("run".into(), |s| s.to_string_lossy().into_owned()),
            (None, Some(c)) => c.name().into(),
            (None, None) => "run".into(),
        };
        PathBuf::from(DEFAULT_DIR).join(format!("{stem}.{}.pair.json", o.backend.name()))
    });
    let json = serde_json::to_vec_pretty(&report).expect("report serializes");
    if let Err(e) = write_file(&path, &json) {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    println!(
        "{} ({} report {})",
        if pass { "PASS" } else { "FAIL" },
        o.backend.name(),
        path.display()
    );
    if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn load(o: &Opts) -> Result<(Replay, String), String> {
    match (&o.file, o.case) {
        (Some(f), _) => {
            let bytes = read_run_file(f)?;
            let r = Replay::decode(&bytes).map_err(|e| format!("{}: {e}", f.display()))?;
            Ok((r, f.display().to_string()))
        }
        (None, Some(c)) => {
            let (events, _) = c.expected();
            let header = Header::ring(c.seed(), TRACERS).map_err(|e| e.to_string())?;
            let receipt = Receipt {
                revision: "hand-written case table (replay.rs)".into(),
                ..Default::default()
            };
            let r = Replay::new(header, events, receipt).map_err(|e| e.to_string())?;
            Ok((r, format!("case {}", c.name())))
        }
        (None, None) => Err("no input".into()),
    }
}

type Outcome = (Vec<TwinOut>, Vec<ProfileOut>);

fn run_pair<B: Profile>(
    pair: &Pair,
    build: &Build<'_, B>,
    r0: &[f32],
    profile_ticks: &[u64],
    checks: &mut Checks,
) -> Result<Outcome, String>
where
    B::Error: Display,
{
    let runs: [&Arc<Replay>; 3] = [&pair.primary, &pair.control, &pair.unedited];
    let twins = [Twin::NoMoon, Twin::Unedited];
    let mut sessions = Vec::with_capacity(3);
    for r in runs {
        sessions.push(Session::play(r.clone(), |r, sc| build(r, sc)).map_err(|e| e.to_string())?);
    }
    let sc = pair.primary.scenario().map_err(|e| e.to_string())?;
    let r0_f64 = radii(&sc);
    let n = pair.primary.header().tracers;

    // Tick 0, before any edit: three identical states.
    let s0: Vec<Boundary> = sessions.iter().map(|s| sample(s, "t0")).collect();
    let raw0: Vec<Vec<u64>> = sessions.iter().map(|s| s.backend().raw_bits()).collect();
    let masses_equal = sessions
        .iter()
        .all(|s| s.moon_mass().to_bits() == sessions[0].moon_mass().to_bits());
    checks.add(
        "tick 0 before edits: primary, control and unedited states equal",
        "exact",
        masses_equal && raw0[0] == raw0[1] && raw0[0] == raw0[2],
        format!("{n} tracers, moon mass {:e}", sessions[0].moon_mass()),
    );

    let diffs: Vec<Option<InputDifference>> = twins
        .iter()
        .map(|&t| first_input_difference(&pair.primary, pair.twin(t)))
        .collect();
    let first_edit = change_ticks(&pair.primary).first().copied();
    checks.add(
        "unedited twin: first differing tick equals the first edit tick",
        "exact",
        diffs[1].as_ref().map(|d| d.tick) == first_edit,
        match (&diffs[1], first_edit) {
            (Some(d), Some(e)) => format!(
                "first differing input at tick {}, first edit at tick {e}",
                d.tick
            ),
            (None, None) => "no edits; the twin is the primary".into(),
            (d, e) => format!(
                "differing input {:?}, first edit {e:?}",
                d.as_ref().map(|d| d.tick)
            ),
        },
    );
    // The control's definition, from its events (its first differing tick
    // need not be 0: a primary may itself start with an edit to 0).
    let control = pair.control.events();
    let massless_from_zero = matches!(
        control.first(),
        Some(Event::Edit(e)) if e.tick == 0 && e.after.to_bits() == 0.0f64.to_bits()
    ) && control[1..].iter().all(|e| matches!(e, Event::Advance(_)));
    checks.add(
        "no-moon control: one tick-0 edit to mass 0, then the primary's advances",
        "exact",
        massless_from_zero,
        format!(
            "first differing input at tick {}",
            diffs[0]
                .as_ref()
                .map_or("none (the primary is its own control)".into(), |d| d
                    .tick
                    .to_string())
        ),
    );

    // Lockstep: one recorded batch (plus the edits at its end) per frame.
    let mut tracer_diff: [Option<u64>; 2] = [None, None];
    let mut after_diff_probed = [false, false];
    let mut profiles = Vec::new();
    let mut last: Vec<Boundary> = s0;
    for budget in pair.lockstep() {
        for s in sessions.iter_mut() {
            s.frame(budget).map_err(|e| e.to_string())?;
        }
        let tick = sessions[0].tick();
        if budget == 0 {
            let m = sessions[1].moon_mass();
            checks.add(
                "no-moon control: moon massless after the tick-0 boundary",
                "exact",
                tick == 0 && m.to_bits() == 0.0f64.to_bits(),
                format!("tick {tick}, control moon mass {m:e}"),
            );
        }
        if sessions.iter().any(|s| s.tick() != tick) {
            return Err(format!(
                "lockstep broke at tick {tick}: {:?}",
                sessions.iter().map(Session::tick).collect::<Vec<_>>()
            ));
        }
        let at_input_diff: Vec<bool> = diffs
            .iter()
            .map(|d| d.as_ref().is_some_and(|d| d.tick == tick))
            .collect();
        let finished = sessions[0].is_finished();
        let want_profile = profile_ticks.binary_search(&tick).is_ok();
        // Probe only where it says something: the first differing tick, the
        // next boundary after it, profile ticks and the end.
        let probe_twin: Vec<bool> = (0..2)
            .map(|j| {
                at_input_diff[j]
                    || (diffs[j].as_ref().is_some_and(|d| d.tick < tick) && !after_diff_probed[j])
                    || want_profile
                    || finished
            })
            .collect();
        if probe_twin.iter().any(|&p| p) {
            let now: Vec<Boundary> = sessions
                .iter()
                .map(|s| sample(s, &format!("t{tick}")))
                .collect();
            let raw: Vec<Vec<u64>> = sessions.iter().map(|s| s.backend().raw_bits()).collect();
            for j in 0..2 {
                if !probe_twin[j] {
                    continue;
                }
                let twin = &now[j + 1];
                let equal = raw[0] == raw[j + 1];
                if !equal && tracer_diff[j].is_none() {
                    tracer_diff[j] = Some(tick);
                }
                if let Some(d) = diffs[j].as_ref().filter(|d| d.tick == tick) {
                    let mp = sessions[0].moon_mass();
                    let mt = sessions[j + 1].moon_mass();
                    checks.add(
                        &format!(
                            "{}: tracers unchanged at the first differing tick {tick}",
                            twins[j].name()
                        ),
                        "exact",
                        equal
                            && mp.to_bits() == d.mass_a.to_bits()
                            && mt.to_bits() == d.mass_b.to_bits(),
                        format!(
                            "moon mass primary {mp:e}, twin {mt:e}{}",
                            if d.restart_only() {
                                " (same mass; the primary's moon orbit restarted)"
                            } else {
                                ""
                            }
                        ),
                    );
                } else if diffs[j].as_ref().is_some_and(|d| d.tick < tick) && !after_diff_probed[j]
                {
                    after_diff_probed[j] = true;
                    println!(
                        "      [numerical] {} at tick {tick}, first boundary after the differing input: {}",
                        twins[j].name(),
                        diff(&now[0], twin, &r0_f64)
                    );
                }
            }
            if want_profile {
                profiles.push(measure(pair, &sessions, r0, tick, checks));
            }
            last = now;
        }
    }
    let end = pair.primary.final_tick();
    checks.add(
        "all runs end at the primary's final tick",
        "exact",
        sessions.iter().all(|s| s.tick() == end && s.is_finished()),
        format!("tick {end}"),
    );

    let mut out = Vec::new();
    for j in 0..2 {
        let d = diff(&last[0], &last[j + 1], &r0_f64);
        let inp = diffs[j].as_ref();
        let identical = inp.is_none();
        if identical {
            checks.add(
                &format!(
                    "{}: identical inputs give a bitwise identical final state",
                    twins[j].name()
                ),
                "exact",
                d.bitwise,
                format!("{d}"),
            );
        } else {
            println!(
                "      [numerical] {} at final tick {end}: {d}",
                twins[j].name()
            );
        }
        out.push(TwinOut {
            twin: twins[j].name(),
            events: pair.twin(twins[j]).events().len(),
            first_input_difference: inp.map(|d| d.tick),
            mass_primary_after: inp.map(|d| d.mass_a),
            mass_twin_after: inp.map(|d| d.mass_b),
            restart_only: inp.map(InputDifference::restart_only),
            first_tracer_difference_at_or_before: tracer_diff[j],
            final_max_abs_pos: d.max_abs_pos,
            final_max_rel_pos: d.max_rel_pos,
            final_bitwise: d.bitwise,
            label: Label {
                observable: "planet-centred tracer position, max |dx| and max |dx|/r0".into(),
                sample: format!(
                    "seed {}, all {n} tracers, matched labels",
                    pair.primary.header().seed
                ),
                duration_ticks: end,
                control: twins[j].name().into(),
                comparator: "primary − twin at the final tick".into(),
                status: if identical { "pass" } else { "exploratory" },
            },
        });
    }
    Ok((out, profiles))
}

fn measure<B: Profile>(
    pair: &Pair,
    sessions: &[Session<B>],
    r0: &[f32],
    tick: u64,
    checks: &mut Checks,
) -> ProfileOut {
    let n = pair.primary.header().tracers;
    let measured: Vec<(RadialHistogram, &'static str, Option<bool>)> =
        sessions.iter().map(|s| s.backend().radial(r0)).collect();
    let twin_checks: Vec<bool> = measured.iter().filter_map(|m| m.2).collect();
    if !twin_checks.is_empty() {
        checks.add(
            &format!("GPU histograms at tick {tick} equal the CPU twin"),
            "exact",
            twin_checks.iter().all(|&b| b),
            format!(
                "{} of {} runs equal, counter for counter",
                twin_checks.iter().filter(|&&b| b).count(),
                twin_checks.len()
            ),
        );
    }
    let hs: Vec<(RadialHistogram, &'static str)> =
        measured.into_iter().map(|(h, d, _)| (h, d)).collect();
    let all_counted = hs.iter().all(|(h, _)| h.total() == n);
    checks.add(
        &format!("profiles at tick {tick} count every tracer"),
        "exact",
        all_counted,
        format!(
            "out of range primary {}, control {}, unedited {}",
            hs[0].0.out_of_range(),
            hs[1].0.out_of_range(),
            hs[2].0.out_of_range()
        ),
    );
    let (d, z) = lanes::deficit(&hs[0].0.bins, &hs[1].0.bins);
    let (du, _) = lanes::deficit(&hs[2].0.bins, &hs[1].0.bins);
    let q = RING_MOON_MASS / RING_PLANET_MASS;
    let found = lanes::find_lanes(&d, &z, RING_MOON_A, q);
    let epoch = change_ticks(&pair.primary)
        .iter()
        .filter(|t| **t <= tick)
        .count();
    let (zmin, imin) = z
        .iter()
        .enumerate()
        .skip(lanes::EDGE_GUARD)
        .take(lanes::BINS - 2 * lanes::EDGE_GUARD)
        .map(|(i, &v)| (v, i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, 0));
    let min_count = hs[1].0.bins[lanes::EDGE_GUARD..lanes::BINS - lanes::EDGE_GUARD]
        .iter()
        .copied()
        .min()
        .unwrap_or(0);
    println!(
        "      [exploratory] tick {tick}, epoch {epoch}: deficit primary/control − 1, min z {zmin:.2} at r {:.4}, {} bin run(s) with z < {}{}{}",
        lanes::bin_center(imin),
        found.len(),
        lanes::LANE_Z,
        found
            .iter()
            .map(|l| format!(" [{} r {:.4} depth {:.3}]", l.nearest, l.r, l.depth))
            .collect::<String>(),
        if min_count < MIN_POISSON_COUNT {
            format!("; Poisson z unreliable, control bins hold as few as {min_count} tracers")
        } else {
            String::new()
        }
    );
    ProfileOut {
        tick,
        epoch,
        measured_by: hs[0].1,
        series: ["primary", "control", "unedited"]
            .iter()
            .zip(&hs)
            .map(|(run, (h, _))| Series {
                run,
                counters: h.counters(),
            })
            .collect(),
        deficit_vs_control: d,
        z_vs_control: z,
        lanes_vs_control: found
            .iter()
            .map(|l| LaneOut {
                nearest: l.nearest,
                r: l.r,
                depth: l.depth,
                z_min: l.z_min,
            })
            .collect(),
        unedited_deficit_vs_control: du,
        min_control_count: min_count,
        label: Label {
            observable: "radial counts, 300 bins of 0.001 over [0.55, 0.85)".into(),
            sample: format!(
                "seed {}, all {n} tracers, matched labels",
                pair.primary.header().seed
            ),
            duration_ticks: tick,
            control: "no-moon control (derived twin)".into(),
            comparator: "primary / control − 1 per bin, Poisson z (lanes::deficit)".into(),
            status: "exploratory",
        },
    }
}
