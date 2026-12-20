# Milestone 4A plan: seek performance and million-tracer release

**Registered 19 December 2026 (amended after review).** Protocol: [EXP-047](validation/seek-performance-protocol.md). Predecessor: [ADR-032](../decisions/ADR-032.json), with deferred items 1, 2, 4 and 5. Item 3 (larger recorded batches) is excluded by this milestone's constraints.

## What the code does now

- **Seek scheduling.** `Clock::step` calls `Session::seek_toward_weighted` for each frame's seek work. `Player::seek_frame_weighted` hands out whole recorded batches until a budget is spent. The budget is 400M tracer-steps per frame, and each batch also costs `SEEK_BATCH_COST_STEPS` = 31 step-equivalents. Landings depend only on the record.
- **Dispatches.** Each batch becomes `GpuRing::advance`, then `RingSim::advance`, then at least one `wh_polar` dispatch. Every dispatch:
  - computes the moon ephemeris on the CPU for its ticks;
  - allocates a new device buffer for that ephemeris (`create_from_slice`);
  - reads and writes the whole tracer state, diagnostics and encounter minimum, and writes the drawable outputs: about 160 B per tracer.

  A batch boundary inside a replay is the frozen kernel's closing half kick, followed by the next dispatch's opening half kick, recomputed from the stored f32 state.
- **Backward seek.** `Clock::request_seek` calls `Session::play`, which regenerates `ring_fixture(N)` on the CPU and checks its hash. It then runs `preflight` and `GpuRing::for_record`: WH setup, polar initialization, a full upload and a zero-step dispatch. The twins restart the same way. At 1M this takes 130–180 ms in one frame.
- **Upload counter.** `RingSim::upload_bytes` starts again from zero in each new ring. The harness takes the end value minus the start value, so the result wraps after a rebuild.

## Strategy

1. **Instrument first (Stage 0).** Fix the upload counter and add per-process GPU memory, seek-operation attribution and a cost model per dispatch. This is measurement, not a candidate.
2. **Least invasive first, each candidate alone (Stage 1):**
   - A′, lean host dispatch: a reused ephemeris buffer, no allocation per dispatch;
   - A, explicit dispatch cap per frame;
   - B, tick-0 snapshot and GPU restore;
   - D, no drawable writes in intermediate seek dispatches;
   - F, fused replay of consecutive batches;
   - C, verified keyframes.

   Every candidate must pass the bitwise V battery before any of its timings count.
3. **Combine by pre-registered selection rules, freeze, then re-qualify (Stage 2).** Stage 2 uses Milestone 3's records, workloads and criteria, plus seek-long, seek-cold, seek-compare2 and seek-evict.

## Expected outcome and the decision for Zach

| Fault | Fix expected to work | Why |
|---|---|---|
| 10k K1 (about 45 ms seek frames) | A, or F (one dispatch per frame) | A dispatch costs about 36 µs of fixed CPU time. Capping dispatch count, or fusing batches, bounds the frame. |
| 1M stall (130–180 ms) | B | Restoring a GPU copy of about 252 MB (primary and both twins) takes well under 1 ms of copy time, against fixture regeneration and upload. |
| 1M K2 (about 42 periods/s) | **F only** | 60 periods/s needs about 0.42 ms per one-step batch. A full state pass is about 0.36 ms at nominal bandwidth, so A, A′ and D cannot leave enough margin. F writes state once per frame and keeps every boundary's two half kicks. |
| Warm backward seeks on long records | C | Replay starts from the nearest verified keyframe instead of tick 0. |

**F approved for experimental implementation (Zach, 19 December 2026),** subject to the requirements in the protocol (per-boundary half kicks and diagnostics, truncated-schedule verification, splits at edits, 1,024-step limit).

**F's main risk** is that the driver contracts floating-point operations differently in a different shader. If so, V1 fails and F is rejected without tuning.

**Fallback if F fails:** release 1M as limited, publish the improved stall figure, and record an ADR-032 item-3 follow-up (larger batches with numerical validation) as a separate decision.

## Engineering notes for implementation

- **Restore without the zero-step dispatch.** It writes state through `u + 0·a`, which turns −0.0 into +0.0 and spreads NaN. Snapshot the drawable outputs instead (84 B per tracer in total).
- **Twins.** Twins get their own snapshots and keyframes, keyed by run identity. Opening or closing a comparison invalidates the twins' entries.
- **Copies and checksums.** Write buffer copies and keyframe checksums as small CubeCL kernels in Rust (AGENTS: authored GPU code stays Rust).
- **F dispatch boundaries.** F dispatches split at edits, at the 2³² phase wrap and at 1,024 steps (the EXP-046 TDR cap).
- **Unchanged paths.** Live runs and normal-speed playback keep the frozen `wh_polar` shader. Only seek replay changes.

## Coordination

- **IDs.** EXP-047 is reserved for this work, and ADR-033 for its outcome. EXP-046 stays with the Mac lane-depth study.
- **EXP-046 on the Mac.** Its CPU confirmation suite (`run-confirm.sh`) has run for 15 hours and is now in its reference phase. Its Windows evaluation then needs this machine's CPU and the GPU snapshots in `target/exp-046-gpu`.
- **Machine claims.** Each 4A timing stage runs under a GPU and CPU claim in the handoff log. When EXP-046 evaluation is ready, it takes priority between rounds, and the pause is recorded.
- **Builds and verification.** Stage 1 code work and V-battery runs (GPU, but not timing) can overlap EXP-046 evaluation only if no timed trial is in progress.
- **Branches.** Production changes go on a `claude/m4a-seek` branch from `main`. EXP-043's local commits on `main` are unpushed and stay untouched.

## Status

**Stage 0 done on 19 December 2026; exploratory** ([report](validation/seek-performance-stage0.md)). Findings:

- The incumbent 2³² wrap is defective. It is reported separately as [EXP-048](validation/phase-wrap-defect.md) and left unfixed here.
- The 1M one-step dispatch is a memory pass of about 405 µs. Even headless, one dispatch per one-step batch tops out at 54.6 periods/s, so only F can pass K2.
- The 10k cost is host issue time, about 28 µs per dispatch.
- A 1M rebuild takes 198 ms, which B removes.
- The historical frame estimator missed 8 of the 13 backward-seek stalls in each 1M trial.

Candidate implementation waits for Zach's review of these findings.

**Freeze F1 prepared on 20 December 2026** ([freeze](validation/seek-performance-freeze.md)). Zach approved freezing A′+A+B+D+F. F1 pins the release candidate, evaluator, scoring configuration, selection and decision scripts and runners in `research/archive/EXP-047/freeze.json`; A has no effect in it (F's budget governs), and the prediction that only F could clear 1M K2 failed (the control reached 65 periods/s). Found at F1: the development timing's GPU-idle gate never sampled (masked nvidia-smi failure), and the confirmation records may equal the development records in content at 100k and 1M. Confirmation records, F2 and Stage 2 wait for the externally recorded pin.

**Stage 2 confirmed on 20 December 2026** ([results](validation/seek-performance-stage2.md)). Codex reviewed F1 and recorded the pin `ace3e54` externally; F2 `a250bf4` added only the blind confirmation records. Under the registered decision table, A′+A+B+D+F is **fully qualified for Milestone 4A at 10k, 100k and 1M**: every Milestone 3 gate, A0, V1–V8, O1–O6 and the new seek workloads pass, and the incumbent control reproduces Milestone 3's 10k K1 and 1M K2 failures. Execution was independent, but the workload content largely was not (same fixture, seed and scripted edits; the archived Milestone 3 records at 100k and 1M are prefixes of the confirmation records). Runner defects at the pin were worked around without changing frozen code (D-S2-1). ADR-033 and the merge wait for Zach.

**ADR-033 accepted on 20 December 2026** after Codex's independent review: all three scales are full-release configurations, and A′+A+B+D+F is the viewer's default seek path. `--seek-candidates incumbent` keeps the Milestone 3 path for regression testing ([promotion checks](validation/seek-default-promotion.md)). The runner defects behind D-S2-1 are fixed in tracked code with regression tests. **Milestone 4A is complete.** EXP-048 remains separate and is not started.
