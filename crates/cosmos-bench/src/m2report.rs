//! `cosmos-bench replay report` (milestone 2, package F): replay a run file
//! on the GPU with its no-moon control (and optionally the unedited twin)
//! in lockstep, measure GPU radial profiles at chosen ticks, and write the
//! labelled JSON report the viewer's inspection panel exports.
//!
//! ```text
//! cosmos-bench replay report --file PATH [--at T,...] [--unedited] [--out PATH]
//! ```
//!
//! Without `--at` the profiles are taken at every edit tick and the final
//! tick. Each requested tick lands on the last recorded boundary at or
//! before it, as a seek does. Exit status 0 on success, 1 if the run or a
//! lockstep check failed, 2 for usage or I/O errors.

use crate::replay::{gpu, read_run_file, write_file};
use cosmos_core::pair::Pair;
use cosmos_core::replay::Replay;
use cosmos_core::session::Session;
use cosmos_core::timeline::Timeline;
use cosmos_gpu::GpuContext;
use cosmos_gpu::profile::Profiler;
use cosmos_gpu::report::{Report, profile_out, ring_numbers};
use cosmos_gpu::ring_session::{GpuRing, GpuRingError};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

fn usage() -> ExitCode {
    eprintln!(
        "usage: cosmos-bench replay report --file PATH [--at T,...] [--unedited] [--out PATH]"
    );
    ExitCode::from(2)
}

fn play(ctx: &GpuContext, replay: Arc<Replay>) -> Result<Session<GpuRing>, String> {
    Session::play(replay, |r, sc| {
        cosmos_reference::replay::preflight(r, &sc).map_err(GpuRingError)?;
        GpuRing::for_record(ctx, r.header(), &sc)
    })
    .map_err(|e| e.to_string())
}

pub fn run(args: &[String]) -> ExitCode {
    let mut file = None;
    let mut at: Option<Vec<u64>> = None;
    let mut unedited = false;
    let mut out = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--file" => file = it.next().map(PathBuf::from),
            "--out" => out = it.next().map(PathBuf::from),
            "--unedited" => unedited = true,
            "--at" => {
                let Some(v) = it.next() else { return usage() };
                match v.split(',').map(|t| t.trim().parse::<u64>()).collect() {
                    Ok(t) => at = Some(t),
                    Err(_) => return usage(),
                }
            }
            other => {
                eprintln!("unknown argument {other}");
                return usage();
            }
        }
    }
    let Some(file) = file else { return usage() };
    let bytes = match read_run_file(&file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let replay = match Replay::decode(&bytes) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            return ExitCode::from(2);
        }
    };
    let ctx = match gpu() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let out = out.unwrap_or_else(|| {
        let mut p = file.clone().into_os_string();
        p.push(".report.json");
        PathBuf::from(p)
    });
    match report(&ctx, replay, &file.display().to_string(), at, unedited) {
        Ok(r) => {
            let json = serde_json::to_string_pretty(&r).expect("report serialises");
            if let Err(e) = write_file(&out, json.as_bytes()) {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
            println!("wrote {}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("FAIL: {e}");
            ExitCode::FAILURE
        }
    }
}

fn report(
    ctx: &GpuContext,
    replay: Replay,
    source: &str,
    at: Option<Vec<u64>>,
    with_unedited: bool,
) -> Result<Report, String> {
    let tl = Timeline::new(&replay);
    let header = *replay.header();
    let pair = Pair::new(replay.clone()).map_err(|e| format!("cannot derive twins: {e}"))?;
    let mut runs = vec![
        play(ctx, Arc::clone(&pair.primary))?,
        play(ctx, Arc::clone(&pair.control))?,
    ];
    if with_unedited {
        runs.push(play(ctx, Arc::clone(&pair.unedited))?);
    }
    let mut ticks: Vec<u64> = match at {
        Some(t) => t.iter().map(|&k| tl.landing(k).tick).collect(),
        None => tl
            .markers
            .iter()
            .map(|m| m.tick)
            .chain([tl.final_tick])
            .collect(),
    };
    ticks.sort_unstable();
    ticks.dedup();
    let profiler = Profiler::new(&ctx.client);
    let mut profiles = Vec::new();
    for &t in &ticks {
        for s in runs.iter_mut() {
            while !s.seek_done(t) {
                s.seek_toward(t, u64::MAX).map_err(|e| e.to_string())?;
            }
        }
        let tick_set: Vec<u64> = runs.iter().map(|s| s.tick()).collect();
        if tick_set.iter().any(|&x| x != t) {
            return Err(format!("lockstep lost at tick {t}: {tick_set:?}"));
        }
        let h: Vec<_> = runs
            .iter()
            .map(|s| profiler.histogram(&ctx.client, &s.backend().sim))
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        for x in &h {
            if x.hist.total() != header.tracers {
                return Err(format!(
                    "profile at tick {t} counted {} of {} tracers",
                    x.hist.total(),
                    header.tracers
                ));
            }
        }
        let p = profile_out(
            &header,
            tl.epoch_at(t),
            t,
            &h[0].hist,
            &h[1].hist,
            h.get(2).map(|x| &x.hist),
        );
        println!(
            "[exploratory] tick {t}, epoch {}: deepest D {:+.3} at r {:.4} (z {:.2}), {} bin(s) with z < {}",
            p.epoch,
            p.deepest_deficit,
            p.deepest_r,
            p.deepest_z,
            p.bins_below_lane_z,
            cosmos_reference::lanes::LANE_Z
        );
        profiles.push(p);
    }
    let primary = &runs[0];
    let tick = primary.tick();
    let sim = &primary.backend().sim;
    let summary = sim.summary(&ctx.client);
    let numbers = ring_numbers(
        &header,
        tick,
        tl.epoch_at(tick),
        primary.moon_mass(),
        &summary,
        sim.edits.len(),
    );
    for n in &numbers {
        println!(
            "{}: {} {}  [{}]",
            n.name,
            n.value.show(),
            n.unit,
            n.label.status.word()
        );
    }
    Ok(Report::new(
        "cosmos-bench replay report",
        &replay,
        source,
        ctx.adapter_summary(),
        tick,
        numbers,
        profiles,
    ))
}
