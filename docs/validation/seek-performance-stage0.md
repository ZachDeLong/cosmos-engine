# EXP-047 Stage 0 · Instrumentation and incumbent audit (exploratory)

19 December 2026, branch `claude/m4a-seek`.

| Item | Revision |
|---|---|
| Protocol | 9fb02ea |
| Producer (instrumentation, `seek-stage0`) | 878e164 |

Hardware: RTX 5060 Ti, driver 621.47, Vulkan. **Every number here is exploratory.** No gate uses them, and no candidate code exists yet. The protocol requires these findings to go to Zach before any candidate is implemented.

## 1 · Incumbent 2³² wrap (W): defect confirmed, reported separately as EXP-048

Full report: [phase-wrap-defect.md](phase-wrap-defect.md). Data: `research/archive/EXP-047/stage0/wrap.json`.

A dispatch that ends exactly at a multiple of 2³² executes no steps, while the clock claims them. The kernel receives `k1 as u32 = 0`, its loop runs zero times, and it still applies one unmatched opening half kick.

| Check | Result |
|---|---|
| W1 (steps executed) | fail |
| W2 (state vs CPU f64 reference) | fail: 40–20,000 times the control error at 2³⁰−8 and 2³¹−8 |
| W3 (diagnostic continuity) | not exercised: no encounters occurred |
| W4 (`dispatches()` mirrors `RingSim::advance`) | pass |

Reaching the defect takes about 1.1 × 10⁸ moon periods. No record or claim gets there, and physics is unchanged. Under the protocol's rule for a failed W, V6 will check candidates against the incumbent's exact wrap dispatch sequence, labelled as agreement with a defective incumbent.

**Erratum.** The protocol states the wall time to reach the wrap as "over four months at 300 periods/s". The correct figure is about 4.2 days. No criterion depends on it.

## 2 · Cost model of the incumbent seek path (headless)

Data: `research/archive/EXP-047/stage0/cost.json`.

**Method.** Host issue time and pipelined wall time come from runs of 256 one-step dispatches. Device time is per dispatch (CubeCL profile). One step is 1/39.226 of a moon period.

| Tracers | Host issue per dispatch | Pipelined wall per dispatch | Device per one-step dispatch | Achieved bandwidth | Headless one-step replay ceiling |
|---|---|---|---|---|---|
| 10k | 28.5 µs | 35.3 µs | (artifact, see below) | — | 721 periods/s |
| 100k | 25.3 µs | 29.5 µs | 11.0 µs | (16 MB, fits in L2) | 863 periods/s |
| 1M | 46.2 µs | 467 µs | 405 µs (p95 482) | 396 GB/s (nominal DRAM 448) | **54.6 periods/s** |

Device time against steps per dispatch at 1M:

| Steps per dispatch | Device time |
|---|---|
| 1 | 405 µs |
| 2 | 402 µs |
| 4 | 404 µs |
| 8 | 399 µs |
| 16 | 636 µs |
| 64 | 2.42 ms |
| 256 | 10.5 ms |

A dispatch costs the same up to about 8 steps: it is bound by the full-state memory pass. Beyond that it costs about 37 µs per step (0.037 ns per tracer-step). At 100k, time grows from 11 µs at one step to 825 µs at 256.

**Backward-seek rebuild parts** (median of 3):

| Tracers | Fixture | Hash | WH setup | Polar init | `RingSim::new` + sync (includes WH setup and polar init) | Total |
|---|---|---|---|---|---|---|
| 10k | 0.2 ms | 0.4 ms | 0.05 ms | 0.25 ms | 1.1 ms | 1.7 ms |
| 100k | 2.1 ms | 3.9 ms | 0.5 ms | 2.7 ms | 7.6 ms | 13.6 ms |
| 1M | 21.6 ms | 41.3 ms | 6.0 ms | 39.3 ms | 135 ms | **198 ms** |

**Interpretation against the predictions.**

- **1M K2 cannot pass with one dispatch per one-step batch.** Even headless, with no rendering, the incumbent tops out at 54.6 periods/s against the 60 required. The device floor is a 405 µs memory pass per dispatch.
  - D removes the 32 B of drawable writes per tracer (20% of 160 B). At best that brings the floor to about 325 µs, about 78 periods/s headless, before the viewer's own frame costs. Milestone 3 saw 42 in the viewer against 54.6 here.
  - A and A′ cannot move the device floor.
  - F amortizes the memory pass over up to eight steps at no extra device cost, and runs at about 37 µs per step beyond that. A fused 64-step dispatch takes 2.4 ms, about 680 periods/s. Predictions 1, 3 and 4 hold.
- **10k is host-bound:** about 28 µs of host issue per dispatch, against a device time too small to resolve here. A per-frame dispatch cap (A), lean host dispatch (A′) or F each address it.
- **The 1M backward-seek stall is mostly CPU work B avoids entirely:** fixture generation, hashing and polar initialization (about 100 ms), plus building the ring and uploading it. B replaces all of it with a device copy of about 84 MB per ring.

**Instrumentation limits found:**

- **10k device time is unresolved.** The profiled device time at 10k stays at 1.02 µs for 1 to 256 steps, which is impossible: 256 steps cannot take the same time as 1. The profiler is not resolving this small dispatch, and Stage 1 needs a different timing method at 10k, such as wall time over synced batches.
- **Bandwidth at 10k and 100k is not DRAM bandwidth.** The state fits in the 32 MB L2, so the computed figure is above DRAM bandwidth.

## 3 · Viewer seek trials: historical (H) against aligned (G) frame times

### Setup

- `scripts\qualify.ps1 -OutDir target\exp-047\stage0\viewer -Workloads seek -Trials 3 -SkipAccuracy` at 878e164, clean tree, flagged by the script as not pre-registered settings.
- Three new 60 s development recordings, made at the Stage 0 build and archived in `stage0/dev-inputs/`. They are not the archived Milestone 3 confirmation records.
- Three 30 s seek trials per scale after a 10 s warm-up, 1080p, AutoVsync, 360 Hz.
- Data: `research/archive/EXP-047/stage0/viewer/`, which holds `results.json` and the raw trials.

### Milestone 3 verdicts reproduce on the development records

| Scale | K1 | K2 | Detail |
|---|---|---|---|
| 10k | fails in 3/3 | — | H p95 43.6–44.2 ms |
| 100k | passes | passes | all of K1–K6 |
| 1M | — | fails in 3/3 | median 43.9–44.6 periods/s |

Every landing was exact, and every cancel ran no further steps.

### Seek-frame times under both estimators

Values are medians over trials. H is the historical estimator, G the aligned one.

| Scale | H p50 / p95 / p99 / max (ms) | G p50 / p95 / p99 / max (ms) | Seek frames > 33.3 ms (H, G) | > 100 ms (H, G) | Dispatches per seek frame (p50 / max) |
|---|---|---|---|---|---|
| 10k | 2.9 / 43.7 / 45.2 / 45.2 | 23.9 / 44.2 / 45.2 / 45.2 | 13, 32 | 0, 0 | 586 / 1,250 |
| 100k | 4.7 / 6.5 / 19.8 / 20.1 | 4.8 / 15.8 / 20.0 / 20.5 | 0, 0 | 0, 0 | 125 / 126 |
| 1M | 3.0 / 12.7 / 13.2 / 159 | 7.5 / 12.7 / 13.5 / 162 | 5, 13 | **5, 13** | 12 / 13 |

### What the misalignment hid

- **1M stalls.** H counted only 5 of the 13 backward-seek stalls per trial. The other 8 fell on the non-seek frame that follows a short backward seek, so H never saw them.
- **1M rebuild cost.** Under G, every backward-seek frame takes 155–179 ms. Of that, 117–137 ms is the rebuild itself, and the rest is that frame's replay and render.
- **100k p95.** H understates it about 2.4 times (6.5 against 15.8 ms). K1 still passes under G, with a 2× margin.
- **10k distribution.** H's p50 of 2.9 ms is the idle interval before each seek's first frame. Under G, 32 of 69 seek frames per trial exceed 33.3 ms, against 13 under H. The K1 verdict is unchanged.
- **K1 verdicts.** These do not change between H and G at any scale in these trials. The protocol's requirement that K1 pass under both is therefore the stricter test only at 100k, where the margin narrows from about 5× to 2×.
- **Interval against own work.** G intervals and the frames' own work times agree within 0.5 ms at every percentile. Seek-frame intervals are work, not presentation waits.

### Other measurements

| Scale | Short seeks, worst (K6) | Upload rate | Per-process dedicated GPU memory (max) | Shared GPU memory | Private bytes |
|---|---|---|---|---|---|
| 10k | 3.6–4.0 ms | 0.77 MB/s | 141 MiB | 54–62 MiB | 294–301 MiB |
| 100k | 15.9–16.6 ms | 6.9 MB/s | 213–215 MiB | 54–62 MiB | 435–439 MiB |
| 1M | 133–136 ms | 33 MB/s | 394–408 MiB | 54–62 MiB | 896–918 MiB |

- **Uploads.** The upload counter is now valid in every trial; Milestone 3 recorded wrapped values of about 6e14 B/s. The rates are dominated by full-state re-uploads on backward seeks.
- **GPU memory baseline.** At 1M, B's planned tick-0 snapshot is about 80 MiB per ring (84 B per tracer), roughly a 20% increase over the 394–408 MiB measured. The baseline for B and C is now measured.

## 4 · Instrumentation delivered (878e164)

- **Upload counter (O6).** `Clock` keeps monotonic upload and dispatch totals across backward-seek rebuilds and comparison close and restart. The harness flags a counter reset (`upload_wrapped`) instead of wrapping. The analyzer also marks a difference above 2⁵⁰ B as invalid, which catches Milestone 3's wrapped values.
- **Aligned frame fields.** Each frame record adds its own work time (start of `redraw` to after present), the dispatches it issued, and any rebuild with its duration. The analyzer reports H unchanged, G (the next record's interval), work time, the cost H leaves out, and rebuild frames under G.
- **Per-process GPU memory.** `typeperf` samples `\GPU Process Memory(pid_<viewer>_*)\{Dedicated, Shared} Usage` from about 2 s after the viewer starts. **Deviation:** one sample per second, not the protocol's 250 ms; typeperf cannot sample faster, and Get-Counter takes about 1 s per call. No gate uses these samples; O5 uses allocated bytes.
- **Seek records.** Each seek records its replay source tick, and cold is always true in the incumbent.
- **Not yet instrumented:** per-dispatch host encode time and GPU timestamps inside the viewer. The headless cost model covers these for Stage 0.

## Deviations

1. **Memory sampling rate:** 1 s, not 250 ms (above).
2. **Reachability erratum** in the protocol (section 1).
3. **Development recordings:** made by `qualify.ps1` prep on the Stage 0 build, three 60 s edited records. The 10-minute development records are not made yet; Stage 1 makes them before its first timing.
