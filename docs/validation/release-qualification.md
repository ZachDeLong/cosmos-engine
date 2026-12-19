# EXP-044 and EXP-045 · Milestone 3 release qualification results

19 December 2026 · [Protocol](release-qualification-protocol.md) (pre-registered in e10a02c, the release candidate) · Evidence: [EXP-044](../../research/archive/EXP-044/), [EXP-045](../../research/archive/EXP-045/)

Every confirmatory measurement ran on the release candidate e10a02c9cfdf45ff24dded29597a363c13cc44b1 with a clean tracked tree and the pre-registered settings (`meta.json`: `preregistered_settings: true`). That means 120 trials (3 scales × 8 workloads × 5) and the accuracy run, all in one pass, from 23:48 on 18 December to 01:18 on 19 December 2026. Nothing was re-run and no criterion changed. Verdicts come from `cosmos-bench qualify analyze` exactly as the protocol defines them.

## Scorecard

| Tracers | Accuracy, 10 moon periods (EXP-044) | Normal interactive N1–N3 (live, playback, 1 twin, 2 twins, edited) | Seeking K1–K6 | Stress T1–T4 (100 and 300 periods/s) | Limited release | Full release |
|---|---|---|---|---|---|---|
| 10,000 | pass | pass (25/25 trials) | **fail** K1 in 5/5 (seek-frame p95 43–47 ms) | pass (10/10) | **yes** | no |
| 100,000 | pass | pass (25/25) | pass (5/5) | pass (10/10) | yes | **yes** |
| 1,000,000 | pass | pass (25/25) | **fail** K2 in 5/5 (median seek rate 40.5–44.0 periods/s) | pass (10/10) | **yes** | no |

**Largest passing configurations.** Full release: **100,000 tracers**. Limited (interactive) release: **1,000,000 tracers**, with the seeking shortfall below published as a stated limit. Both apply only to this machine (RTX 5060 Ti, driver 621.47, Vulkan, 360 Hz display at 1920×1080) and to the ten-period smooth case. The historical long-horizon failures stand (A6/A8, EXP-014 and EXP-035). No duration beyond ten moon periods is claimed, and edited epochs carry no accuracy claim.

## EXP-044 · Accuracy of the shipped path

The shipped GPU path (`RingSim`, frozen `wh_polar`, Δt = inner period / 16, ten outputs of m = 39 steps) was compared with RK4 at 128× the release resolution on a fixed sample of 1,024 tracers, with the no-moon control.

| Tracers | Schedule | p99 \|Δr\|/r₀ (gate < 1e-3) | Moon-effect RMS (gate < 1e-2) | Reference refinement (gate < 1e-4) | Non-finite (whole population) | Kepler failures | Encounter-flagged | Verdict |
|---|---|---|---|---|---|---|---|---|
| 10,000 | S1 one batch per output | 1.332e-4 | 7.101e-3 | 4.22e-10 | 0 | 0 | 0 | pass |
| 10,000 | S2 batches 1,2,3,5,8 | 1.332e-4 | 7.101e-3 | 4.22e-10 | 0 | 0 | 0 | pass |
| 100,000 | S1 | 1.651e-4 | 7.379e-3 | 4.16e-10 | 0 | 0 | 0 | pass |
| 100,000 | S2 | 1.651e-4 | 7.379e-3 | 4.16e-10 | 0 | 0 | 0 | pass |
| 1,000,000 | S1 | 1.520e-4 | 7.022e-3 | 4.26e-10 | 0 | 0 | 0 | pass |
| 1,000,000 | S2 | 1.520e-4 | 7.022e-3 | 4.26e-10 | 0 | 0 | 0 | pass |

The moon-effect error uses 70–74% of its allowance at every scale. As in EXP-007/EXP-010 at 16 steps per inner orbit, the moon signal is the binding gate. Velocity tails, phase, resonance-band errors, the control against exact Kepler and the CPU f64 WH comparison are in `accuracy.json`.

## EXP-045 · Delivered performance

Each trial ran in a fresh process at 1920×1080 with `AutoVsync`, the HUD, diagnostics and (for live workloads) recording, after a 10 s warm-up. Frames are vsync-paced at 360 Hz (2.78 ms). "Worst" means the worst of the five trials.

| Tracers | Workload | p50 median ms | p95 worst ms | p99 worst ms | max worst ms | Periods/s min | GPU util % | Board power W | J per moon period | Verdict |
|---|---|---|---|---|---|---|---|---|---|---|
| 10k | live | 2.80 | 3.13 | 3.25 | 6.2 | 1.000 | 21 | 43.5 | 43.4 | pass |
| 10k | playback | 2.80 | 3.15 | 3.26 | 5.5 | 1.000 | 21 | 43.7 | 43.6 | pass |
| 10k | compare1 | 2.80 | 3.16 | 3.32 | 5.8 | 0.999 | 21 | 45.1 | 44.9 | pass |
| 10k | compare2 | 2.80 | 3.15 | 3.26 | 3.9 | 0.999 | 21 | 45.5 | 45.4 | pass |
| 10k | edited | 2.80 | 3.13 | 3.30 | 6.5 | 1.000 | 21 | 43.7 | 43.5 | pass |
| 10k | seek | 2.80 | 3.16 | 3.50 | 61.8 | – | 22 | 44.7 | – | **fail K1** |
| 10k | stress100 | 2.78 | 3.22 | 3.50 | 8.6 | 99.998 | 22 | 44.6 | 0.44 | pass |
| 10k | stress300 | 2.79 | 3.20 | 3.36 | 4.8 | 300.000 | 23 | 45.5 | 0.15 | pass |
| 100k | live | 2.80 | 3.15 | 3.60 | 10.1 | 1.000 | 23 | 47.6 | 47.4 | pass |
| 100k | playback | 2.80 | 3.16 | 3.44 | 8.2 | 0.999 | 23 | 48.4 | 48.4 | pass |
| 100k | compare1 | 2.80 | 3.18 | 3.41 | 5.9 | 1.000 | 23 | 49.4 | 49.2 | pass |
| 100k | compare2 | 2.80 | 3.17 | 3.31 | 6.0 | 1.000 | 23 | 49.7 | 49.6 | pass |
| 100k | edited | 2.80 | 3.15 | 3.54 | 15.4 | 0.999 | 23 | 47.5 | 47.3 | pass |
| 100k | seek | 2.81 | 3.50 | 6.97 | 25.8 | – | 26 | 54.6 | – | pass |
| 100k | stress100 | 2.79 | 3.29 | 3.62 | 10.3 | 99.999 | 25 | 52.1 | 0.52 | pass |
| 100k | stress300 | 2.79 | 3.20 | 3.38 | 5.6 | 299.998 | 28 | 55.2 | 0.18 | pass |
| 1M | live | 2.81 | 3.17 | 3.45 | 4.1 | 1.000 | 49 | 89.5 | 89.1 | pass |
| 1M | playback | 2.81 | 3.15 | 3.30 | 6.0 | 0.999 | 50 | 90.5 | 90.4 | pass |
| 1M | compare1 | 2.81 | 3.16 | 3.36 | 8.7 | 0.999 | 52 | 90.9 | 90.7 | pass |
| 1M | compare2 | 2.80 | 4.14 | 5.03 | 8.9 | 0.999 | 54 | 91.9 | 91.4 | pass |
| 1M | edited | 2.78 | 3.21 | 3.60 | 10.0 | 0.999 | 49 | 88.1 | 87.7 | pass |
| 1M | seek | 2.80 | 13.67 | 14.92 | 179.8 | – | 69 | 98.3 | – | **fail K2** |
| 1M | stress100 | 2.80 | 3.19 | 3.38 | 4.6 | 99.999 | 63 | 112.2 | 1.12 | pass |
| 1M | stress300 | 2.35 | 6.12 | 6.48 | 15.7 | 300.000 | 96 | 157.6 | 0.52 | pass |

For the seek workload, the whole-window frame percentiles include idle frames between seeks. The seek criteria use the seek frames and seeks themselves (next table). Stress runs also met the 16.7 ms interactive p95 (reported, not gated). No stress trial was physics-limited.

**Seeking, per trial.**

| Tracers | Seek-frame p95 ms (K1 ≤ 33.3) | Median replay rate, periods/s (K2 ≥ 60) | Slowest short seek ms (K6 ≤ 1000) | Seeks / restarts / cancels in window | Landing mismatches (K4) | Steps after cancel (K3) |
|---|---|---|---|---|---|---|
| 10k | 44.5, 44.3, 43.4, 44.9, 47.3 | 670–720 | 4–5 | 56 / 28 / 5 | 0 | 0 |
| 100k | 7.0, 7.0, 7.0, 8.6, 8.1 | 493–593 | 16–20 | 54 / 27 / 8–9 | 0 | 0 |
| 1M | 14.2, 14.0, 14.4, 12.9, 12.8 | 41.8, 41.8, 40.5, 43.9, 44.0 | 132–148 | 25–26 / 12–13 / 4 | 0 | 0 |

**Why seeking fails where it does.** The recorded sessions were made live at 1 period/s on a 360 Hz display, so nearly every recorded batch is one step, and a faithful replay runs one dispatch per batch. At 1M each dispatch rewrites the whole tracer state, about 1.1 ms of wall time, so a seek replays about 42 periods/s at most. A ten-minute session would land in about 14 s rather than the 10 s K2 targets. Each backward seek also rebuilds the fixture: 130–180 ms in one frame, 12–13 frames over 100 ms per trial at 1M. At 10k the opposite happens. The seek budget charges batches in proportion to the tracer count (31 step-equivalents), but at small N a dispatch's fixed CPU cost dominates, so a seek frame packs about 1,250 dispatches and takes about 45 ms. Seeks themselves are fast (about 700 periods/s). In every trial at every scale, all landings were exact and every cancel stopped at once.

**Stress determinism (T4).** All six saved stress records (10k, 100k and 1M at 100 and 300 periods/s) replayed in a fresh process at 300 periods/s to the live run's end-state digest.

**Synchronization, transfers, memory and initialization** (medians of five trials):

| Tracers | Workload | Blocking readbacks per s | Blocking ms per s | GPU physics ms per frame | GPU render ms | Process private MiB | CPU % of one core | Fixture build and upload ms | Start to first frame ms |
|---|---|---|---|---|---|---|---|---|---|
| 10k | live | 1.0 | 0.29 | 0.001 | 0.042 | 252 | 38 | 53 | 542 |
| 10k | compare2 | 12.9 | 2.11 | 0.078 | 0.041 | 259 | 42 | 4 | 514 |
| 100k | live | 1.0 | 0.29 | 0.021 | 0.112 | 321 | 39 | 65 | 580 |
| 100k | compare2 | 12.9 | 2.26 | 0.120 | 0.111 | 334 | 44 | 15 | 557 |
| 1M | live | 1.0 | 1.25 | 0.382 | 0.832 | 475 | 40 | 166 | 718 |
| 1M | compare1 | 8.9 | 7.17 | 0.820 | 0.832 | 562 | 45 | 116 | 806 |
| 1M | compare2 | 12.8 | 11.83 | 1.429 | 0.831 | 694 | 44 | 116 | 947 |
| 1M | seek | 1.1 | 7.49 | 6.066 | 0.831 | 787 | 34 | 117 | 648 |
| 1M | stress300 | 1.0 | 4.37 | 0.494 | 0.848 | 539 | 49 | 168 | 686 |

Blocking readbacks are the once-a-second diagnostics record (32 B) and, with a comparison open, 1,212 B profile histograms per run four times a second. No full-state readback happens during any workload. Uploads in live and playback workloads are the ephemeris windows: 1.3 KB/s at 1 period/s, 68.5 KB/s at 100 and 194 KB/s at 300. Fixture build times for replays exclude the regeneration done once at open. All other rows are in `results.json`.

**Energy.** Board power (NVML `power.draw.instant`, whole RTX 5060 Ti including the desktop compositor) averaged 21.0 W idle. Over a 30 s window the energy above idle was about 0.67 kJ at 10k, 0.80 kJ at 100k and 2.0 kJ at 1M for live runs, and 4.1 kJ for 1M at 300 periods/s. Per simulated moon period, a 1M live run at 1 period/s costs about 89 J of board energy (about 69 J above idle), while stress300 costs 0.52 J. Cost per period falls with speed because the vsync-paced frame floor dominates at low speed. CPU and system power were not measured.

## Deviations and limits

- **No protocol deviation.** All 120 trials and the accuracy run used the pre-registered settings on e10a02c, and every viewer process exited 0.
- **Upload counter in the seek workload.** A backward seek rebuilds the GPU ring and resets its upload counter, so the end-minus-start difference wrapped for seek trials at 10k and 100k (values about 6e14 B/s are invalid). This is an instrumentation fault in the harness, and no verdict uses it.
- **GPU memory.** nvidia-smi `memory.used` is device-wide. Other applications (browser, music, overlay) released memory during some 1M trials, so "memory over idle" turned negative there. Process private bytes are the reliable memory figure: 252–787 MiB.
- **Display pacing.** The 360 Hz panel caps frames at 2.78 ms, so p50 reflects vsync, not headroom. On a 60 Hz display each frame carries six times the steps; this run does not measure that case.
- **Desktop load.** Ordinary desktop applications kept running (as a user's would). The idle baseline was sampled with them open.
- **One machine, one seed for accuracy, ten periods.** Other hardware must be qualified separately.

## Decision

Under the protocol's rule, **release 100,000 tracers as the full configuration** (every advertised workload qualified) and **1,000,000 tracers as a limited interactive configuration**. At 1M, live runs, recording, playback, comparison with one or both twins, edited runs and stress all qualify. Timeline seeking works and lands exactly, but runs at about 42 moon periods per second on one-step recordings and pauses for about 0.15 s on a backward seek. Publish those figures as a limit. The 10k configuration qualifies only as limited (seek frames at about 45 ms).

## Follow-ups (not part of this qualification)

1. Charge a fixed per-dispatch cost in the seek budget as well as the per-tracer cost. This fixes the 10k seek frames; re-qualify the seek workload under a new protocol.
2. Keep the tick-0 GPU state to avoid rebuilding the fixture on a backward seek. This is not a snapshot of an evolved state, but it costs memory, so measure it first.
3. At 1M, seek speed is bounded by recorded batch count. Larger recorded batches (a recording-side policy) or fewer state round trips per dispatch would raise it; either changes stored records or the kernel and needs its own decision.
4. Fix the harness upload counter across ring rebuilds, and measure per-process GPU memory.
