# EXP-047 · Milestone 4A: timeline seeking performance and million-tracer release qualification

Pre-registered 19 December 2026 on branch `claude/m4a-seek`. The registration commit adds this file with `status: planned`. Nothing here was measured before that commit.

Zach approved the direction and candidate F for experimental implementation on 19 December 2026. He required eight amendments before sealing; they are folded in here and listed in the [amendment log](#amendment-log).

Strategy and code map: [Milestone 4A plan](../MILESTONE-4A-PLAN.md). Predecessors: [Milestone 3 protocol](release-qualification-protocol.md), [results](release-qualification.md), [ADR-032](../../decisions/ADR-032.json).

**ID coordination.** EXP-046 belongs to the Mac lane-depth study; its Windows evaluation is still pending, and this work does not touch it. This protocol takes EXP-047 and reserves ADR-033 for its outcome. No branch, record or vault note used either ID as of 19 December 2026, and both reservations are posted in the vault handoff log. The Codex branch `codex/research-infrastructure-v2` is not modified and not depended on (see [Freeze](#freeze-and-mechanical-enforcement)).

## Question and prediction

Can the frozen ring build reach the **full release tier at 10k, 100k and 1M** on the qualified Windows stack by changing only how recorded batches are scheduled, dispatched and restored during seeks? Recorded batch boundaries, the record format, the frozen `wh_polar` arithmetic, the live path and every accuracy threshold stay unchanged.

### Milestone 3 faults

| Fault | Symptom | Cause |
|---|---|---|
| 10k K1 | seek-frame p95 43–47 ms | about 1,250 dispatches per frame at about 36 µs fixed CPU cost each |
| 1M K2 | 40.5–44.0 periods/s against 60 | one dispatch per one-step batch; see the arithmetic below |
| 1M stalls | 130–180 ms per backward seek | the fixture is regenerated, hashed, set up for Wisdom–Holman (WH) and uploaded again |

The K2 arithmetic: a record holds about 39.2 steps per moon period, nearly all in one-step batches. 60 periods/s therefore needs about 2,350 batches/s, or at most about 0.42 ms per batch. Each dispatch moves about 160 B per tracer, about 160 MB at 1M, which is about 0.36 ms at the card's nominal 448 GB/s.

### Predictions, stated before any measurement

1. A fixes K1 at 10k but cannot fix K2 at 1M.
2. B removes the backward-seek stall at every scale.
3. D alone saves at most about 20% of per-dispatch traffic and does not fix K2 at 1M.
4. Only F clears K2 at 1M with margin, provided it is bitwise identical to per-batch replay.
5. F may fail bitwise identity because the driver can contract floating-point operations differently in another shader. If so, 1M stays limited, and that is recorded.
6. C is not needed for K1–K6 on 60 s records. It shortens warm backward seeks on 10-minute records.
7. The incumbent's 2³² wrap is defective (see [Stage 0 · W](#w--independent-verification-of-the-incumbent-2³²-wrap)). This rests only on reading the code and is unverified. Records needed to reach it are far longer than any milestone workload, so no release verdict depends on it.

### Affected records

- **ADR-032** (release configuration).
- **EXP-045:** its seek verdicts are re-measured.
- **ADR-031** (replay contract).
- **EXP-044:** accuracy is not re-measured. It transfers only through the bitwise gates and the A0 rerun.

## Fixed constraints

**Unchanged:**

- the recording format (run format version 1);
- every recorded batch boundary;
- the live and recording path;
- faithful normal-speed playback;
- the frozen `wh_polar` shader for live runs;
- Δt, fixture generator version 1 and seed 20261217;
- moon-edit semantics;
- every A, N, K and T threshold;
- the release rule;
- every Milestone 3 qualification boundary: one machine and display, the ten-period smooth case, edited epochs exploratory, the A6/A8 failures standing.

**Replay kernels.** Any new kernel used for replay is a separate Rust/CubeCL kernel. It is used only after it passes every V gate against the frozen shader dispatched once per batch. No tolerance is allowed: one differing bit in any compared buffer or field disqualifies it.

**Seeks.** A seek still lands on the last recorded boundary at or before the target, applies the edits due there, and ends every seek frame on a recorded boundary. A cancel executes no further steps and leaves a state equal to a direct seek to the same boundary.

**Incumbent defects.** If Stage 0 finds a defect in the incumbent, 4A does not change physics to fix it. The defect is isolated and reported in its own record, and any fix is a separate decision.

## Candidates, each evaluated alone before any combination

Every candidate is built on the Stage 0 instrumented build, with all other candidates off.

### A · Explicit per-frame dispatch budget

**Change:** the seek scheduler caps dispatches per frame, summed over the primary run and any twins. The cap is a frozen constant per scale band, calibrated in Stage 1 from the measured fixed cost per dispatch. It replaces the per-batch charge `SEEK_BATCH_COST_STEPS`.

**Scope:** scheduler only; `Player::seek_frame_weighted` gains a dispatch cap, and landings are unchanged.

**Target:** 10k K1.

### A′ · Lean host dispatch

**Change:** ephemeris windows go into reused, persistent device memory instead of a new buffer per dispatch. The memory is region-partitioned so that no region still read by a queued or executing dispatch is ever overwritten. Reuse happens only after the work that read the region is known complete. The scheme must be documented in code against wgpu and CubeCL ordering rules: `write_buffer` takes effect before the next submission's commands, so an in-place write must never overtake dispatches still unsubmitted in CubeCL's encoder.

**Scope:** host code only; kernel arguments are unchanged.

**Target:** per-dispatch CPU cost.

### B · GPU-resident tick-0 restoration

**Change:** at open, keep a device copy of every mutable ring buffer at tick 0: state, diagnostics, encounter minimum and drawable outputs. A backward seek restores them with a GPU copy and resets the CPU fields (step, two-body solution, edits, encounter radius). The upload counter carries over (O6). The CPU fixture is not regenerated. Applies to the primary run and each open twin.

**Scope:** `Clock::request_seek`, `Comparison::restart`, a `RingSim` restore API.

**Target:** 1M backward-seek stall.

### C · Verified device-local intermediate keyframes

**Change:** during replay and seeks, capture the same buffer set at recorded boundaries.

- Each capture stores a GPU-computed 64-bit checksum on the CPU. A restore copies back, recomputes the checksum and compares it before use. On a mismatch, the keyframe is discarded and the seek replays from the nearest valid earlier source.
- Keys are record hash, run identity, tick and kernel identity.
- The cache has a frozen byte cap, tick 0 pinned and a frozen eviction policy.
- Keyframes are captured only from faithful replay, never from a live run.

**Scope:** viewer seek path and a new cache module.

**Target:** warm backward seeks on long records.

### D · No drawable writes in intermediate seek dispatches

**Change:** only the last dispatch of a seek frame writes `out_pos` and `out_vel`, through a replay-only kernel variant whose state arithmetic must be bitwise equal to the frozen shader.

**Scope:** replay-only kernel variant.

**Target:** per-dispatch traffic.

### F · Fused replay of consecutive recorded batches (approved for experimental implementation)

**Change:** one dispatch executes a list of consecutive recorded batches with no edit between them. Requirements are in [F requirements](#f-requirements).

**Scope:** replay-only kernel, ephemeris window and boundary list.

**Target:** 1M K2 and 10k K1.

### Out of scope

Larger recorded batches (ADR-032 item 3). Regrouping changes the last bits and the stored records.

### F requirements

1. **Every boundary keeps the frozen per-batch operation sequence.** At each internal boundary, apply the closing half kick of the ending batch (`hk = 0.5·dt/v_c` by the frozen expression). Then recompute, as the frozen kernel's dispatch opening does, everything derived from the stored state at that tick: turn angle, `cos`, `sin`, radius, moon offset, `d²` and acceleration. Then apply the opening half kick of the next batch. The two half kicks are never merged.
2. **Diagnostics match at every boundary.** At every boundary the non-finite test runs exactly where the frozen kernel runs it, at each dispatch end. Newton iteration sum and maximum, failure count, encounter steps, first encounter tick, the non-finite flag and the encounter minimum accumulate across batches exactly as consecutive frozen dispatches accumulate them through memory. The state the frozen kernel would store at each boundary (including NaN fill after a failed drift) is the state the next batch starts from.
3. **Outputs are written once.** Drawable outputs are written once, after the last batch, from the same expressions.
4. **Dispatch limits.** A dispatch splits at every edit and at every point where `RingSim::advance` would split (the 2³² wrap and `MAX_DISPATCH_STEPS`). It never exceeds 1,024 steps in total (the EXP-046 TDR limit). A recorded batch longer than 1,024 steps is not fused; it goes through the incumbent path unchanged.
5. **Ephemeris windows.** Each fused dispatch's window holds one entry per tick, computed by the incumbent `polar_ephemeris`. With no edit inside the dispatch, the closing and opening kicks at a boundary use the same entry, exactly as consecutive frozen dispatches do.
6. **Internal boundaries are checked by truncation.** A fused dispatch does not expose its internal boundaries, so they are verified with truncated fused schedules: the same fused kernel over batches 1…j, for sampled j, compared bitwise with per-batch replay to that boundary (V6).

## Fixture, inputs and controls

**Stack.** This is the Milestone 3 stack:

- RTX 5060 Ti (16 GB), driver 621.47;
- Vulkan through wgpu 30.0.2;
- Windows 11, AMD Ryzen 7 9700X;
- a 2560×1440 display at 360 Hz, with a 1920×1080 window, AutoVsync and the HUD visible.

A driver change before Stage 2 is a deviation: the baseline comparison is invalid until the same-day incumbent control is re-run.

**Development inputs (Stages 0–1):**

- new 60 s edited recordings per scale, made by the Stage 0 build on the release seed;
- one 10-minute recording per scale at 1 period/s, with an edit every 6 s;
- synthetic headless records with irregular batches (1, 2, 3, 5, 8, 64 and 1,024 steps), edits at consecutive boundaries, a zero-mass moon and the 2³² wrap.

**Confirmation inputs (Stage 2):**

- The three archived Milestone 3 records. Their SHA-256 values are in `research/archive/EXP-045/SHA256SUMS.txt`:

  | Record | SHA-256 prefix |
  |---|---|
  | `record-10000` | `00d92b63…` |
  | `record-100000` | `0904ec88…` |
  | `record-1000000` | `25b05130…` |

- Three new 10-minute records, generated after the freeze as set out in [Freeze](#freeze-and-mechanical-enforcement).
- Development data never decides a Stage 2 verdict.

**Frozen Milestone 3 baseline.** The release-candidate code revision is `e10a02c9cfdf45ff24dded29597a363c13cc44b1`. Every Milestone 3 trial and the EXP-044 accuracy output ran on it. The later results commit `6552c802318ad8c79de94645813c3fb251803e3c` archived those outputs, and the acceptance commit `df5db4276bb010477c3f1e9e6afe6fcf6e357bb2` accepted ADR-032. Neither later commit changes `crates/`, `scripts/` or `Cargo.lock` relative to e10a02c. Baseline files:

- `research/archive/EXP-045/results.json`
- `research/archive/EXP-044/accuracy.json`, whose `metadata.git_commit` is e10a02c

**Same-day incumbent control.** e10a02c is exported with `git archive` into `target/exp-047/incumbent/src`. This is an export, not a second checkout. It is built there with `cargo build --release --locked` and its own target directory, and the binary hashes are recorded.

In the same session as Stage 2, its `cosmos-viewer` runs the seek workload for three trials per scale, by the Stage 2 runner's invocation (`--replay <record> --qualify seek --paused`, 10 s warm-up, 30 s window), on:

- the identical archived record files, with SHA-256 checked before every trial;
- the new 10-minute confirmation records, which the incumbent can replay because the format is unchanged.

The frozen 4A analyzer scores the control. The incumbent writes no aligned frame fields, so only the historical estimator is available for it, and that is stated in the report. The control is labelled as a control, not a re-qualification.

## Frame-time estimators

The incumbent viewer records, for frame *i*:

- `ms`: `real_dt`, the wall interval from the start of frame *i−1* to the start of frame *i*;
- `seeking`: whether frame *i* itself did seek work.

The recorded time therefore belongs to the **preceding** frame. The cost of a seek's last frame, and of a single-frame seek, lands on the next, non-seeking frame. A backward-seek rebuild runs at the start of its frame, so its cost appears one frame later.

Both estimators are computed for every trial:

- **H, historical:** Milestone 3's estimator, unchanged (`ms` of frames with `seeking` set).
- **G, aligned:** each frame's own work is attributed to it. Frame *i*'s interval runs from its start to the start of frame *i+1*, recorded at the start of *i+1* and written back to *i*. Frame *i*'s in-frame CPU time runs from the start of `redraw` to after present. The seek set is every frame in which seek work ran: the request with any rebuild, restore or keyframe operation, seek dispatches and the landing frame, including final seek frames and single-frame seeks.

K1 and O3 pass only if **both** H and G pass. Restoration and rebuild frames are reported separately under G. The Stage 0 build adds G without changing H, and Stage 0 reports H against G on the same trials.

## Stage 0 · Instrumentation and incumbent audit (exploratory; no candidate code)

### W · Independent verification of the incumbent 2³² wrap

**What reading the code found.** `RingSim::advance` splits at `room = 2³² − step mod 2³²`, so a dispatch can end exactly at a multiple of 2³². There, `k1 as u32` is 0. The shader loops `for k in k0..k1` with `k0 > 0`, so the loop count depends on the generated loop condition:

- a `<` test executes no steps, leaving one unmatched opening half kick, while the CPU clock advances;
- a `!=` test would wrap and execute correctly.

`enc_first` stores `k + 1` as u32. It collides with its own sentinel `u32::MAX` at tick 2³²−1 and reads 0 at tick 2³². `cosmos_core::replay::dispatches` mirrors the split.

**Method.** `cosmos-bench seek-stage0 wrap` runs 1,024 tracers on the release fixture.

1. Advance the GPU ring with its clock set so that a normal one-step dispatch ends at S₀ = 2³² − 8.
2. Read back the drawable position and velocity (planet-centred Cartesian) and the raw diagnostics.
3. Build the **independent reference:** `cosmos_reference::wh::WhTracers` in CPU f64, with its own Kepler drift and kick, the same two-body moon solution and its step set to S₀, started from those Cartesian states.
4. Advance both sides 16 steps under four schedules:
   - one 16-step batch, which the incumbent splits 8 | 8 at 2³²;
   - sixteen one-step batches, including the dispatch from 2³² − 1 to 2³²;
   - 4 | 4 | 8;
   - 8 | 8.
5. Compare at S₀ + 4, 2³² and 2³² + 8.

**Controls:**

- identical runs at S₀ = 2³¹ − 8 and 2³⁰ − 8, where nothing wraps;
- every run repeated with the moon edited to G·m = 1e-3 on both sides at S₀, so that one missing or extra half kick is far above f32 noise.

**Criteria.**

| ID | Check |
|---|---|
| W1 | Executed steps: on the GPU, each finite tracer's Newton-iteration sum rises by at least 1 per step the CPU clock claims. The control offsets set the expected counts. |
| W2 | Physical state: the maximum position and velocity differences from the reference at the wrap are no more than 10 times the same schedule's differences at the non-wrap controls. A missing drift (a phase error of about h ≈ 0.39 rad) or an unmatched half kick fails this. |
| W3 | Diagnostic continuity: failures, non-finite flags, encounter counts and encounter minimum match the controls' behaviour, and `enc_first` is unambiguous. |
| W4 | `dispatches()` in `cosmos_core` yields the same splits as `RingSim::advance`. |

**If any W check fails.**

- The defect is reported in its own record, with reachability: 2³² steps is about 1.1 × 10⁸ moon periods, over four months of wall time at 300 periods/s.
- The incumbent is not changed in 4A, and no release verdict depends on the defect.
- V6's wrap case then requires every candidate to issue the incumbent's exact `(k0, k1)` dispatch sequence across the wrap and to reproduce its result bitwise. The report states that this is agreement with a defective incumbent, not correctness.
- The [Milestone 4A plan](../MILESTONE-4A-PLAN.md) records the defect as a separate follow-up decision.

### Instrumentation

1. **Upload counter.** `Clock` keeps a monotonic `retired_upload_bytes`; each retired ring's counter is added when it is replaced. Device-to-device restore and keyframe bytes are a separate field. The analyzer refuses a negative or wrapped difference.
2. **Per-process GPU memory.** `qualify.ps1` samples the Windows counters `\GPU Process Memory(pid_<viewer>*)\Dedicated Usage` and `Shared Usage` every 250 ms. The viewer reports the exact bytes it allocates for snapshots and keyframes. nvidia-smi device memory stays as context.
3. **Frame attribution.** Each frame records the aligned fields (G), dispatches issued, batches replayed, host encode time and GPU timestamps for physics, and the seek operation it performed: replay, rebuild, tick-0 restore, keyframe capture, keyframe restore, verification or fallback. Each seek records its replay source (tick 0, a keyframe or the current tick) and whether it was cold or warm.
4. **Cost model** on development records at the Stage 0 build:
   - fixed and per-tracer cost per dispatch (host and GPU) at 10k, 100k and 1M;
   - the rebuild split into its parts;
   - achieved bandwidth.

Stage 0 results are exploratory. They are committed and reported to Zach before any candidate code is written, and they set no gate.

## Stage 1 · Development: candidates alone

Candidates run in the order A′, A, B, D, F, C, on development inputs only. Each gets:

1. the verification battery V (`cosmos-bench seek-verify`, GPU required), with zero mismatches allowed;
2. exploratory timing: the seek, seek-long and seek-cold workloads, three 30 s trials per scale, scored by H and G against the Stage 0 build.

### Verification battery

"Equal" means bit-for-bit equality after readback of:

- tracer state, diagnostics, encounter minimum and drawable outputs;
- the CPU fields: tick, moon G·m bits, two-body elements, edit list and encounter radius;
- the Milestone 3 `state_digest`.

Every V check covers the primary run and both twins, at 10k, 100k and 1M.

| ID | Check |
|---|---|
| V1 | Landing grid. The grid is every edit boundary, the batches either side of each edit, 64 evenly spaced boundaries (16 at 1M) and the final tick. Each landing by the candidate path equals the frozen once-per-batch replay. |
| V2 | Seeded random seek sequences: 200 at 10k and 100k, 50 at 1M. They mix forward and backward seeks, and a quarter are cancelled after a random frame count. Every landing and cancel point equals V1's reference. |
| V3 | The three Milestone 3 records and the development records, replayed end to end through the candidate path, end at their live digests. The archived digests are `0x91753e94f6551f97`, `0x31a4b21c9e07d9aa` and `0xd861b03b7b395550` at tick 2354. |
| V4 | (B, C) Restored tick 0 equals a freshly built fixture, and 100 restore cycles leave no drift. No restore runs a state-writing zero-step dispatch: `u + 0·a` turns −0.0 into +0.0 and propagates NaN. |
| V5 | (C) A keyframe restore equals replay to the same tick. Injected single-bit corruption is detected in every trial and falls back to a correct landing. Forced eviction leaves every landing equal. Invalidation (another record, a comparison opened or closed, a ring rebuild, device loss) purges entries, and the next seek is cold and equal. |
| V6 | (F, D) Synthetic schedules equal per-batch replay at every boundary. Schedules include the 1,024-step cap, edits at consecutive boundaries, a zero-mass moon, a tracer forced through a failed drift (NaN fill) and the 2³² wrap (as qualified by W). For F, internal boundaries are checked by truncated fused schedules at: every boundary of each synthetic schedule; 64 sampled boundaries per record at 10k and 100k (16 at 1M), drawn with seed 47; and every boundary adjacent to an edit, a 1,024-step split or the wrap. |
| V7 | T4 stress replays at 300 periods/s, run through the candidate path, still end at their live digests. |
| V8 | (A′) Ordering. Many dispatches per frame with distinct ephemeris contents and no intermediate sync, including frames at the 1,024-step budget, both twins and back-to-back seek frames, must equal per-dispatch allocation bitwise. A negative-control variant that writes in place without ordering is run to show whether the test can detect the hazard. If the control shows no mismatch, the test's detection power is undemonstrated, and A′ also needs the written ordering argument reviewed against wgpu and CubeCL behaviour before it can be selected. |

A candidate that fails any V check is rejected. The failure is recorded, and the candidate is not tuned against the failing case.

### Selection rules (fixed now)

A candidate that passes V is **selected** if, on development data, it meets all three rules below.

**1. It improves its target.**

| Candidate | Required improvement |
|---|---|
| A, A′ | 10k seek-frame p95 down by at least 25% under both H and G |
| B | 1M worst backward-seek frame (G) down by at least 50% |
| D | 1M replay rate up by at least 10% |
| F | 1M median cold replay rate up by at least 25% |
| C | 1M median warm backward-seek wall time on the 10-minute record down by at least 50%, within the cap |

**2. It does not regress.** No seek-family workload loses a K criterion at any scale where the Stage 0 build passed it. Worst-trial p95 of the 1M playback and compare2 smoke trials rises by less than 1 ms.

**3. It fits memory.**

| Candidate | Limit |
|---|---|
| B | 84 B per tracer per ring, about 252 MB at 1M with both twins |
| C | a 512 MiB cap across rings |
| any other | at most 1 MiB persistent |

**Combination and fallback.** The release-candidate set is all selected candidates. It must pass the full V battery and the non-regression rule as a combination.

If it fails, candidates are removed one at a time in this fixed order: **C, D, A, A′, B, F**. Candidates not selected are skipped. After each removal the remaining set is rebuilt and re-tested, and the first set that passes becomes the release candidate.

The order removes first what the objectives need least and adds most complexity. F goes last because only F addresses O2.

Every attempt is recorded. If no non-empty set passes, the release candidate is the Stage 0 build: the instrumentation only, with no candidate. Stage 2 then measures it, and the decision applies as written.

**Frozen constants:**

- dispatch caps per scale band;
- F's step cap;
- keyframe spacing: at least 10 record moon periods apart and, at 1M, at least 2 s of seek wall time apart;
- the cache cap;
- eviction: tick 0 pinned, then least recently restored.

## Freeze and mechanical enforcement

Steps, in this order:

1. **Freeze commit F1.** It contains:
   - the release-candidate code;
   - the evaluator (`crates/cosmos-bench/src/qualify_analyze.rs` and any module it calls);
   - the scoring configuration (`research/archive/EXP-047/config/scoring.json`: thresholds, estimators, workload list, trial counts);
   - the selection implementation and its Stage 1 inputs and verdicts (`research/archive/EXP-047/selection/`);
   - the Stage 2 runner (`scripts/qualify.ps1` and `scripts/qualify-4a.ps1`);
   - `research/archive/EXP-047/freeze.json`, listing every file above with its Git blob SHA, the incumbent full SHA e10a02c…, the frozen constants and the record of the V results.

   Zach records F1's full SHA outside the implementing session. That value is the **pin**.
2. **Confirmation records.** With the F1 build, `qualify-4a.ps1 -Step confirm-records -Pin <F1>` generates three 10-minute live edited records (10k, 100k, 1M) by the scripted edit schedule. It writes only the `.cosmosrp` files, their SHA-256 values and the run's provenance, and it runs no seek and no analyzer. The session does not open the frame data of these recording runs.
3. **Commit F2, the input receipt.** It adds `research/archive/EXP-047/inputs/` (the records and `receipt.json` with hashes, F1, the binary hashes and the time). Its diff from F1 must touch nothing else.
4. **Confirmatory trials.** `qualify-4a.ps1 -Step confirm -Pin <F1>` runs only if every check below passes:
   - the tree is clean, with no untracked unignored files;
   - F1 is an ancestor of HEAD;
   - `git diff --name-only F1 HEAD` is a subset of `research/archive/EXP-047/inputs/`;
   - every blob in `freeze.json` matches HEAD;
   - every input SHA-256 matches `receipt.json`;
   - binaries are built `--locked` from HEAD in the run, and their hashes are recorded.

   The run's `meta.json` carries the full SHAs of HEAD, the pin and the incumbent.
5. **Scoring.** The analyzer refuses to score a confirmatory directory unless its `meta.json` pin and blobs match `freeze.json`.

This mirrors the reviewer-pin and receipt design on `codex/research-infrastructure-v2`, but is implemented on this branch without it. If that branch merges first, a guard plan may wrap the same command. That would be recorded as a deviation and does not change any check above.

## Stage 2 · Confirmatory re-qualification

The release candidate runs, under the checks above:

1. **A0, accuracy regression.** `cosmos-bench qualify accuracy` must reproduce the `gates` and `scales` objects of `research/archive/EXP-044/accuracy.json` exactly. The `metadata` and `adapter` fields are excluded. The live kernel is unchanged, so any difference fails A0 and blocks every release claim until explained.
2. **All Milestone 3 EXP-045 workloads,** on the archived records, with Milestone 3's criteria, estimators (plus G where stated) and release rule:
   - live, playback, compare1, compare2, edited, seek, stress100 and stress300;
   - five 30 s trials each after a 10 s warm-up;
   - a fresh process per trial, interleaved by round.
3. **New seek workloads,** five trials per scale:

| Workload | Record | Script | Gated by |
|---|---|---|---|
| seek-long | 10-minute confirmation record | Milestone 3 seek cycle (100, 0, 50, 25, 100, 75%), every fourth seek cancelled | K1–K6, O criteria |
| seek-cold | 10-minute confirmation record | same cycle; keyframe cache cleared before each seek, tick 0 kept | K1–K6 on cold seeks |
| seek-compare2 | archived record | seek cycle with the control and unedited twin open | K1–K6, O criteria |
| seek-evict | 10-minute confirmation record | seeded random targets (seed 47); cache cap of two keyframes per ring | O5 only |

4. **The same-day incumbent control** (above).

**K2.** K2 keeps the Milestone 3 estimator: replayed span (from the actual source, tick 0 or a keyframe, to the landing) divided by wall time. Only completed seeks spanning at least one moon period count. A trial with no seek that qualifies fails K2.

**Controlled load.** Before each trial, GPU utilization must stay below 15% for 5 s (EXP-043 deviation 17). Waits are logged. A complete round may be paused, for example for EXP-046 on Windows; the pause is recorded and the load gate re-checked. No trial is re-run.

## Criteria fixed before the run

### Release rule (unchanged from Milestone 3)

| Tier | A scale qualifies if |
|---|---|
| Full release | A0 passes and every EXP-045 N, K and T workload passes all trials at that scale (K1 under both H and G) |
| Limited release | A0 passes and all five N workloads pass all trials; seek or stress shortfalls are published as limits |

### Milestone 4A objectives

Each objective must hold in Stage 2, in every trial at every scale.

| ID | Objective | Pass if |
|---|---|---|
| O1 | 10k fixed overhead | K1 (H and G) passes at 10k in seek, seek-long, seek-cold and seek-compare2 |
| O2 | 1M throughput | K2 passes at 1M in seek, seek-long, seek-cold and seek-compare2 |
| O3 | Stalls | no seek-set frame over 100 ms under H or G in any seek-family trial, and the worst backward-seek frame at 1M is at most 33.3 ms (G) |
| O4 | Exactness and cancellation | K3 and K4 in every trial; V1–V8 pass at the release candidate; T4 holds; every cancel point equals a direct seek (headless, at the release candidate) |
| O5 | Keyframes | if C shipped: no undetected verification failure, every injected corruption detected, no wrong landing under eviction or invalidation, allocated bytes within the cap; if C did not ship, report Stage 1 evidence and the reason |
| O6 | Upload counter | no wrapped or negative difference in any trial; seek upload bytes within 1% of the analytic sum of ephemeris, boundary and snapshot uploads |

### Reported separately, without a gate unless named above

For every seek-family trial, under H and G:

- seek-frame p50, p95, p99 and maximum;
- worst-frame latency and its attributed operation;
- stalls over 33.3 ms and over 100 ms;
- cold and warm seeks separately (count, wall time, replayed span, rate);
- keyframe captures, hits, misses, evictions, checks, failures, fallbacks and invalidations by cause;
- tick-0 restore time;
- allocated snapshot and keyframe bytes;
- per-process dedicated and shared GPU memory (peak and mean);
- upload and device-to-device copy bytes.

For every workload: per-trial values and medians against the frozen Milestone 3 baseline and against the same-day incumbent. These comparisons are descriptive only; five trials support no significance test.

## Decision

| Outcome | Decision |
|---|---|
| A0 fails, or any V check fails at the release candidate | No release change; ADR-032 stands and the failure is recorded. |
| Every historical gate passes at a scale, and every O1–O6 and every new seek workload passes | That scale is **fully qualified for Milestone 4A**. |
| Every historical gate passes at a scale, but an O criterion or a new seek workload fails there | The scale reaches **full release under the unchanged Milestone 3 rule**. Milestone 4A is **not fully qualified** at that scale, and ADR-033 publishes each failed objective with its measured value as a stated limit. O4 is the exception: O4 covers exactness, so an O4 failure blocks any release change at every scale. |
| Historical gates still fail at a scale | That scale keeps its tier under the Milestone 3 rule, with the measured limits. |

ADR-033 proposes the result and supersedes ADR-032's configuration. ADR-032's text is preserved. Zach accepts or rejects it; nothing here changes a release claim automatically.

## Missing values, outliers and stopping

- No outlier removal.
- A trial fails its workload if it exits nonzero, writes no file, or fails the load gate twice in a row.
- Missing memory samples leave those fields empty; O5 uses allocated bytes, not samples.
- The run stops only on a build failure, a V failure at the release candidate, a failed freeze check, or GPU loss (TDR). A TDR is a deviation; resume only with Zach's agreement.
- **Budget:**
  - Stage 0: about 1.5 h of GPU time, including W.
  - Stage 1: about 4 h.
  - Stage 2: about 4 h (120 Milestone 3 trials, 60 new seek-family trials, the incumbent control and 30 min of recording).
- Each timed stage runs under a GPU and CPU claim in the vault handoff log.

## Prior observations disclosed

Before registration the author read:

- Milestone 3's protocol and results;
- the archived records' metadata, live end digests and hashes;
- `research/archive/EXP-044/accuracy.json` (its keys and metadata, but not its gate values in this session);
- ADR-032;
- the code paths named above;
- `GUARDS.md` on the Codex branch, read-only.

No new measurement was taken. The figures in the question are arithmetic on archived values and nominal hardware data. The wrap prediction comes from reading code only. K, N, T and A thresholds are Milestone 3's. The O criteria, selection margins, removal order and freeze steps are new and fixed here.

## Amendment log

Zach's review, 19 December 2026, before sealing. Each item is folded into the text above.

1. Independent verification of the 2³² wrap against a CPU f64 reference, with step-count, state and diagnostic checks. A defect is reported separately (Stage 0 · W, V6).
2. Frame-time attribution: historical H kept; aligned G added, including final seek frames and restoration stalls (Frame-time estimators, K1, O3).
3. A0 path corrected to `research/archive/EXP-044/accuracy.json`; release-candidate code revision e10a02c distinguished from the results revision 6552c80 and the acceptance revision df5db42.
4. Freeze ordering: candidate, scorer and selection frozen first, then blind confirmation records, then the receipt, then trials. The incumbent control uses identical archived files.
5. Mechanical freeze enforcement with full revisions, a reviewer pin and blob checks, independent of the Codex branch.
6. Deterministic fallback removal order. Decision when historical gates pass but a 4A objective fails.
7. F requirements: per-boundary half kicks, diagnostics and failure state, truncated-schedule verification of internal boundaries, splits at edits, the 1,024-step limit.
8. A′ ordering safety, with design requirement and V8, including the negative control.

## Reproduction and reporting

```powershell
cd $HOME\cosmos-engine
# Stage 0 (exploratory)
cargo run --release --locked -p cosmos-bench -- seek-stage0 wrap --out target\exp-047\stage0\wrap
# Stage 2 (confirmatory, after F1 and F2)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify-4a.ps1 -Step confirm -Pin <F1 full SHA>
```

Outputs go to fresh `target\exp-047\<stage>\<revision>-<time>\` directories, never to tracked baselines. Results go to:

- `docs/validation/seek-performance.md`, with deviations and the decision;
- `research/archive/EXP-047/`;
- the EXP-047 record, sealed with `cargo research seal`.

Stage 0 and Stage 1 results are committed separately as exploratory.

## Amendment 2 · F with B (prospective, 19 December 2026)

Approved by Zach on 19 December 2026, after the Stage 1 report (c7cf32b). This amendment is committed before any of the measurements it describes. Everything above it stays in force unless this section says otherwise.

**Origin of the hypothesis.** This section is post hoc in origin. The hypothesis that B removes F's failure came from examining Stage 1 development data. Alone, F failed rule 2 by losing K1 under the aligned estimator G in the 1M seek workload. Its aligned seek-frame p95 was about 170 ms, and its worst aligned frames equalled the backward-seek rebuild frames that B removes. Its measurements are development measurements, labelled as such.

**What stays unchanged:**
- The Stage 1 selection and its results (`docs/validation/seek-performance-stage1.md`, `research/archive/EXP-047/stage1/`).
- F did not pass the registered standalone non-regression rule, and that record stands.
- C remains unselected and is not reconsidered.
- No candidate is added beyond A′, A, B, D and F, and no threshold, estimator, memory limit or V check changes.

### Configurations

All are built from the same revision and switched at run time.

| Name | Candidates | Role |
|---|---|---|
| CTRL | A′+A+B+D | The original combination under the fixed rules; the matched control |
| BF | B+F | Tests whether B removes F's K1 failure under G |
| EXT | A′+A+B+D+F | The extended combination |

**How the candidates combine,** as the shared budget code already resolves it:
- When F is on, the frame budget is F's calibrated step budget. A's dispatch cap is then inactive in EXT, and reports say so.
- With A′ and F, one fused dispatch shares its group's single ephemeris window.
- With D and F, only the frame's last fused dispatch draws.

### Measurements

These are the same as Stage 1, on the same development inputs:

1. **Verification.** The full applicable battery runs for each configuration:
   - `seek-verify --twins` on the six development records (V1–V3, plus V5 for C's absence, which is not applicable), with the detection-power check;
   - V6 and V8 in `cosmos-gpu` `replay_modes`.
   - Zero mismatches are allowed.
2. **Timing.** The seek, seek-long and seek-cold workloads, three 30 s trials per scale, plus the 1M playback and compare2 smoke (three trials each), via `scripts/exp047-stage1.ps1`. Both frame estimators are computed. The order is CTRL, BF, EXT.
3. **Baseline.** The incumbent baseline is the Stage 1 incumbent run (`stage1/timing/none`), unchanged.

### Decision rule (fixed now)

**BF.** BF is evaluated to establish whether B removes F's aligned K1 failure. It establishes this if:
- K1 passes under both H and G in every seek-family trial at every scale where the incumbent passed K1;
- in particular, the 1M seek workload passes K1 under G.

BF is evidence, not a release candidate.

**CTRL qualifies** as the original combination if both hold:
- it passes the full V battery;
- it meets rule 2 against the incumbent: no K criterion, K1 under G included, lost where the incumbent passed it, and 1M smoke p95 up by less than 1 ms.

Memory is within the per-candidate limits (B: 84 B per tracer per ring; the others: at most 1 MiB persistent). If CTRL does not qualify, the original fallback applies to it (remove in the order C, D, A, A′, B, F, skipping unselected candidates).

**EXT qualifies** only if all of the following hold:
1. It passes the full V battery.
2. It meets rule 2 against the incumbent (as above, K1 under G included).
3. It loses no K criterion that CTRL passes, at any scale and in any seek workload.
4. Its memory is within the unchanged limits.
5. It shows F's registered throughput improvement against the matched control: the pooled 1M cold replay rate across seek, seek-long and seek-cold rises at least 25% over CTRL's.

**What is frozen for Stage 2:**
- if EXT qualifies, EXT;
- otherwise CTRL, if it qualifies;
- otherwise the result of the original fallback.

No further candidate additions, threshold changes or re-runs.

### Freeze additions

The freeze commit F1 also pins:
- `scripts/exp047_stage1_select.py`, the selection script, and the Stage 1 and amendment selection outputs;
- the analyzer (`crates/cosmos-bench/src/qualify_analyze.rs`) and `scripts/exp047-stage1.ps1`;
- all of these, with their blob SHAs, in `freeze.json`.

`freeze.json` and the Stage 2 report separate the two kinds of input:
- **Reused Milestone 3 regression inputs:** the three archived Milestone 3 records. These were already used in Milestone 3, and at 1M the Stage 0 development record replays to the same end state as the archived record. They test regression against Milestone 3, not independent confirmation.
- **Independent confirmation inputs:** the three new 10-minute records, generated blind after F1. Seek-long, seek-cold and seek-evict run on them.

### A′ (Zach's review)

Zach reviewed and accepted the ordering argument for the pinned implementation. The argument is in `seek-performance-stage1.md`: CubeCL submits queued work before any buffer write, and A′ never writes into a buffer a queued dispatch reads.

**Deviation from the proposed design.** A′ was built with a fresh pool allocation for each group of batches. The protocol proposed a persistent, region-partitioned buffer reused after completion. The V8 caveat stays: the in-place negative control showed no mismatch, so the test's power to detect an ordering hazard is not demonstrated.

### EXP-048

EXP-048 (the 2³² wrap defect) stays separate. A protocol for a proper wrap fix may be drafted. Nothing is implemented during EXP-047.
