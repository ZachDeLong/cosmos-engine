# EXP-044 and EXP-045 · Milestone 3 release qualification

Pre-registered 19 December 2026 · [Milestones](../RING-MILESTONES.md#milestone-3--qualify-the-largest-passing-configuration) · [Scientific requirements](../SCIENTIFIC_REQUIREMENTS.md) · [Milestone 2 results](../MILESTONE-2-RESULTS.md)

This protocol is committed before any confirmatory measurement. The commit that adds it is the **release candidate**: the trials run on that revision with a clean tracked tree, and nothing in the criteria below may change after results are seen. Any change after this commit is a deviation, recorded as such, and makes the affected measurement exploratory.

Experiment IDs are coordinated with the Mac session: EXP-043 stays reserved for the deferred ADR-029 follow-up; this protocol takes EXP-044 and EXP-045; the Mac session takes EXP-046 or later (acknowledged 19 December 2026).

## Question and prediction

What is the largest tracer count (10k, 100k or 1M) at which the frozen ring build is both accurate over the ten-period smooth case and delivers the proposed interactive floors at 1080p on the Windows RTX 5060 Ti, and which of its advertised workloads (recording and playback, comparison with one and both twins, edited runs, timeline seeking, high-speed stress) meet their own criteria at that size?

Prediction, stated before the run: accuracy passes at all three scales (EXP-010 passed at 1M with a different step rounding and the GPU harness, not the shipped path). Normal interactive workloads meet the floors at all three scales on this 360 Hz display. Seeking at 1M is limited by one dispatch per recorded batch and may miss K2. Nothing here predicts behaviour on other hardware or displays.

## Release candidate

| Field | Value |
|---|---|
| Source | the commit adding this file, built with `cargo build --release --locked` (Cargo.lock in the tree), Rust toolchain as recorded in `meta.json` |
| Device | NVIDIA GeForce RTX 5060 Ti, driver 621.47, Vulkan backend through wgpu 30.0.2, Windows 11 |
| Display | 2560×1440 monitor at 360 Hz; trials use a 1920×1080 (physical pixel) window, `AutoVsync` (the shipped present mode), HUD visible |
| Units and fixture | N-body units, G = 1, planet mass 1, moon mass 1e-5 at radius 1; `ring_fixture` generator version 1, seed 20261217; run format version 1 |
| Kernel | frozen `wh_polar`, f32 polar Wisdom–Holman, Δt = inner-orbit period / 16; encounter flag radius 3 R_Hill (diagnostic only) |
| Active interactions | camera orbit at 0.15 rad/s, diagnostics reduced once a second, recording for live workloads, GPU radial profiles four times a second when a comparison is open |

## EXP-044 · Smooth-ring accuracy at each advertised scale

`cosmos-bench qualify accuracy --out DIR` (in `scripts/qualify.ps1`).

- **Path under test.** The shipped GPU path: `RingSim` with the frozen kernel at the release Δt, not the Phase 1 GPU harness. Moon run from `ring_fixture(N, 20261217, true)`; control from the same fixture with the moon's mass set to 0 at tick 0 (the twin rule of package A).
- **Duration and outputs.** m = round(T_moon / Δt) steps per output, ten outputs (≈ ten moon periods), states read back at every output.
- **Batch schedules.** S1: one batch per output interval. S2: batches of 1, 2, 3, 5, 8 steps cycled and cut at each output (closer to viewer frames). Each schedule is judged separately.
- **Sample.** 1,024 fixed tracers, indices k·N/1024. Non-finite values and diagnostics over the whole population.
- **Reference.** RK4 at 128 steps per release step (2048 per inner orbit) for the moon run and the no-moon control, from the same sample (massless tracers move as in the full run); refinement check at twice that resolution. CPU f64 Wisdom–Holman at the release step is reported as the representation comparator.
- **Precondition, reported.** Planet-centred tracer initial states of the moon and no-moon fixtures agree (maximum difference reported).

| ID | Observable | Passing bound (historical gates, unchanged) |
|---|---|---|
| A1 | worst-output p99 of \|Δr\| / r₀ against RK4 | < 1e-3 |
| A2 | worst-output RMS error of the moon-driven displacement relative to the reference displacement | < 1e-2 |
| A3 | reference refinement, max \|Δr\| / r₀ between RK4 and twice its resolution | < 0.1 × 1e-3 |
| A4 | non-finite values in the sample, the read-back population and the GPU diagnostics | none |

A scale passes EXP-044 only if A3 holds and A1, A2 and A4 hold for both schedules. Reported without a gate: velocity tails, phase, resonance-band p99, Kepler-solve failures, encounter-flagged tracers, the no-moon control against exact Kepler orbits, and CPU WH comparisons. No pass is inherited from EXP-010 or any other scale, seed, kernel or edit. The historical long-horizon failures (A6 and A8 of the ring-lanes protocol, EXP-014/EXP-035) stand: no duration beyond ten moon periods is claimed, and edited epochs carry no accuracy claim.

## EXP-045 · Delivered performance at 1080p

`scripts/qualify.ps1` runs every trial in a fresh `cosmos-viewer --qualify WORKLOAD` process: 10 s warm-up, then a 30 s measured window, five trials per workload and scale, interleaved by round (round k runs every scale and workload once, in the order listed) so drift spreads across all of them. Recorded runs for playback, comparison and seeking come from a 60 s live edited session per scale made by the same build (`prep/record-N.cosmosrp`).

| Workload | Description | Criteria |
|---|---|---|
| live | live recorded run, nominal moon, 1 moon period per wall second | N |
| playback | faithful playback of the recorded session at 1 period/s | N |
| compare1 | playback with the no-moon control in lockstep | N |
| compare2 | playback with the control and the unedited twin in lockstep | N |
| edited | live recorded run with an edit every 6 s (masses 6e-5, 0, 3e-5, 1e-5 in turn) | N |
| seek | paused playback, seeks cycling to 100%, 0%, 50%, 25%, 100%, 75% of the record with 0.5 s between landings; every fourth seek is cancelled after its first frame if still running | K |
| stress100 | live recorded run at 100 periods/s (the historical stress speed) | T |
| stress300 | live recorded run at 300 periods/s (speed slider maximum) | T |

**Measured per trial.** Frame wall time p50, p95, p99 and maximum (nearest rank), stalls (frames over 100 ms), physics-limited frames, achieved moon periods per wall second (sum of executed steps × Δt / T_moon over the measured wall time), steps per second, GPU physics and render timestamps (sampled without blocking), synchronous GPU→CPU waits (count, total and per-frame time), surface-acquire wait (presentation pacing), readback and upload bytes, initialization (fixture build and upload; process start to first frame), GPU utilization, GPU memory, board power and energy (nvidia-smi at 100 ms), process working set, private bytes and CPU time (250 ms), save time and size, end-state digests, run errors and non-finite tracers.

**Energy boundary.** NVML board power of the whole RTX 5060 Ti (`power.draw.instant`), which includes the desktop compositor and anything else on the GPU; integrated over the measured window. An idle baseline (20 s, nothing of ours running) is reported and subtracted only in a separately labelled field. CPU and system power are not measured.

### Normal interactive floors (N): live, playback, compare1, compare2, edited

The proposed release floors are retained unchanged. Every one of the five trials must meet all three:

| ID | Criterion |
|---|---|
| N1 | p95 frame time ≤ 16.7 ms |
| N2 | achieved rate ≥ 0.1 moon periods per wall second |
| N3 | no run error, halt, lost lockstep or comparison error, and no non-finite tracer |

### Seeking (K)

A seek is an explicit, bounded user action that replays whole recorded batches from the fixture or forward; it is not continuous animation, so the 60 fps interactive floor does not apply. Its criteria follow standard response-time limits: about 0.1 s feels immediate, about 1 s keeps the user's flow, and about 10 s is the limit for keeping attention on a task with visible progress (Nielsen, *Usability Engineering*, 1993, ch. 5). Every trial must meet all six:

| ID | Criterion | Justification |
|---|---|---|
| K1 | p95 of frames that execute seek work ≤ 33.3 ms | the view, progress line and Cancel button stay at 30 fps or better while seeking |
| K2 | median replay rate of completed seeks spanning at least one moon period ≥ 60 moon periods per wall second | a 10-minute session recorded at the normal 1 period/s lands within the 10 s attention limit |
| K3 | a cancel issued while a seek runs executes no further steps (not applicable, and reported, if no seek in the window runs long enough to be cancelled) | Cancel must be immediate |
| K4 | every completed seek lands on the timeline's predicted boundary (last recorded boundary at or before the target) | faithful landing |
| K5 | no run error or non-finite tracer | integrity |
| K6 | completed seeks spanning less than one moon period (for example to tick 0, which rebuilds the fixture) land within 1 s | flow limit for a near-instant action |

### High-speed stress (T): stress100, stress300

Stress runs ask for 100 and 300 times the normal rate. The viewer caps physics at 1,024 steps per frame and slows simulated time rather than enlarging the step, so the questions are robustness and honest degradation, not the interactive floor. Every trial must meet T1–T3, and trial 1 also T4:

| ID | Criterion | Justification |
|---|---|---|
| T1 | maximum frame ≤ 250 ms | no frame long enough to read as a hang |
| T2 | achieved rate ≥ 10 moon periods per wall second | still 100 times the interactive floor |
| T3 | no run error or non-finite tracer | integrity under load |
| T4 | the saved stress record, replayed in a fresh process at 300 periods/s, ends at the live run's state digest | determinism with many large batches |

Whether stress trials also meet N1 is reported, not gated.

## Release decision

| Tier | A scale qualifies if |
|---|---|
| Full release | EXP-044 passes at that scale and every N, K and T workload passes all trials |
| Limited release (interactive) | EXP-044 passes and all five N workloads pass all trials; any seek or stress shortfall is published as a stated limit of that scale |

The release configuration is the largest scale in the highest tier reached. If no scale reaches the limited tier, only a labelled development preview is distributed and the first failing fixture is published. A failure is never rescued by re-running: every trial is kept, and a crashed or missing trial counts as a failure of its workload. The analyzer (`cosmos-bench qualify analyze`) applies exactly these rules.

## Missing values, outliers and stopping

No outlier removal. A trial whose viewer exits nonzero or writes no file fails its workload. A missing sampler file (nvidia-smi or process memory) leaves those report fields empty and does not change a verdict. The run stops only on a build failure; otherwise every trial runs. Total budget about two hours of GPU time.

## Prior observations disclosed

Before this commit the author saw: Milestone 2 development numbers (frame time at 1M with twins, seek timings, `m2-cost`), the exploratory harness smoke runs of 18–19 December 2026 in `target/m3-smoke/` (short 4–8 s trials, not kept as evidence; at 1M they showed seek frames near 37 ms, then 15 ms after correcting the seek budget's per-batch cost from 11 to 31 step-equivalents, a single ~150 ms frame when a backward seek rebuilds the fixture, and seek replay near 40 periods/s for one-step recorded batches), and an accuracy smoke on seed 83001737 at 10k only. The thresholds N1–N2 and the A gates are historical; K and T thresholds were written in the analyzer before the 1M smoke and are unchanged by it. The release seed's accuracy data was not opened before this commit.

## Reproduction and reporting

```powershell
cd $HOME\cosmos-engine
git checkout <this commit>
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify.ps1
```

The script refuses a modified tracked tree, writes a fresh `target\qualify\<revision>-<time>\` (never a tracked baseline), records the revision, settings, GPU, driver and UTC offset in `meta.json`, keeps every trial's JSON, logs, samples and saved records, writes `results.json`, `results.md` and `SHA256SUMS.txt`, and flags any non-default setting as exploratory. Results, deviations and the decision go to `docs/validation/release-qualification.md` and `research/archive/EXP-044/` and `EXP-045/`.
