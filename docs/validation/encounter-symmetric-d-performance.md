# Symmetric D: performance and frame budget (EXP-040 Parts P and E)

This completes [EXP-040](encounter-symmetric-d.md). It does not change the
eligibility verdict: no DG variant is eligible, and the outcome goes to
review (ADR-029).

The cost results are a second, independent reason the symmetric fallback
is not viable as built. On deep passes it costs about 10⁴ times D, because
its subdivision is uniform.

- **Load control.** Both runs started on a clean machine: two consecutive
  10 s samples with no other process above 5% of CPU and the GPU below
  10% (`load-check.log`, `load-check-frame.log`). They followed EXP-041's
  GPU window and the end of the periodic-orbit study.
- **Part P:** `research/archive/EXP-040/perf/` (`perf-sym`, 181 s).
- **Part E:** `research/archive/EXP-040/frame/` (`cosmos-viewer --encounter-bench`, 1920×1080, AutoNoVsync).
- **Binary.** Built at `630a7e9`. The later commit `691199d` changed no
  crate code. The "dirty" flag comes from other sessions' untracked files.
- **Hardware:** Ryzen 7 9700X (16 threads); RTX 5060 Ti on Vulkan, driver 621.47.

## Part P

**Synchronization beside the 1,000,000-tracer ring (P3):**

| Operation | Median | p99 |
|---|---:|---:|
| One `wh_polar` step | 0.50 ms | 0.60 ms |
| Flag compaction and count readback (always on when a CPU fallback exists) | **0.14 ms** | 0.29 ms |
| Move 4,096 records (gather and readback, upload and scatter) | 0.30 ms | |
| Move 65,536 records | 3.3 ms | |

**CPU cost per flagged base step, single thread (P1, median and maximum, µs):**

| Pass | D | DG | DG-R1 |
|---|---|---|---|
| C, < 0.2 r_H | 2.1 (175) | **34,405 (43,254)** | 34,432 (43,164) |
| C, 0.2–1 r_H | 6.4 (77) | 10.5 (285) | 10.5 (284) |
| S, < 0.2 r_H | 3.4 (263) | 3.5 (36,750) | 3.6 (33,100) |
| S, ≥ 1 r_H | 3.4 (32) | 3.1 (74) | 3.1 (114) |

Most flagged steps are at 1–5 r_H, where every scheme costs about 3 µs.
At deep passes the symmetric subdivision must make every substep as small
as periapse needs, across the whole base step. That means N up to 16,384,
about 34 ms per tracer-step.

**One base step for k simultaneous encounters, 16 threads (P2;** copies of
the busiest S step, 3,165 tracers**):**

| k | D | DG |
|---:|---:|---:|
| 256 | 0.94 ms | 57 ms |
| 4,096 | **5.5 ms** | **278 ms** |
| 16,384 | 16 ms | 948 ms |

DG-R1 costs within a few percent of DG.

**End-to-end per base step through the S window (P4),** synchronous:

| Scheme | Median | p99 | Max |
|---|---:|---:|---:|
| D | 0.91 ms | 4.0 ms | 6.4 ms |
| DG | 0.61 ms | 58 ms | 308 ms |
| DG-R1 | 0.99 ms | 57 ms | 246 ms |

## Part E · the complete frame

Frame time is host wall time between redraws, covering:

- physics;
- synchronization;
- the CPU fallback;
- 1080p rendering of 1,004,096 tracers (0.83 ms of GPU time);
- the HUD;
- present.

| Steps per frame | Mode | Scheme | p50 | p99 | Max |
|---:|---|---|---:|---:|---:|
| 1 | none | — | 1.25 ms | 1.84 ms | 34 ms |
| 1 | per step | D | 2.05 ms | 4.99 ms | 34 ms |
| 1 | per frame | D | 2.06 ms | 5.02 ms | 8.3 ms |
| 1 | per frame | DG | 1.65 ms | 59 ms | 311 ms |
| 8 | none | — | 1.27 ms | 1.63 ms | 1.7 ms |
| 8 | per step | D | 8.8 ms | 40 ms | 43 ms |
| 8 | per frame | D | **2.5 ms** | **31 ms** | 32 ms |
| 8 | per frame | DG | 2.1 ms | 1,122 ms | 1,157 ms |
| 64 | none | — | 3.6 ms | 4.2 ms | 9.7 ms |
| 64 | per step | D | 65 ms | 161 ms | 163 ms |
| 64 | per frame | D | 5.5 ms | 73 ms | 73 ms |
| 64 | per frame | DG | 10.9 ms | 2,268 ms | 2,366 ms |

DG-R1 is within about 20% of DG in every configuration.

- **The cost of synchronizing every step.**
  - With nothing flagged, each synchronized step adds about 0.56 ms of
    dispatch, compaction and wait.
  - At 64 steps per frame, D's per-step mode spends 36 ms on that alone
    (median).
  - One batched synchronization per frame removes it.
  - The viewer's stress setting (100 periods/s) runs far more than 64 steps
    per frame, so a production fallback must batch or park flagged tracers.
- **D's worst frames.** At the S window's busiest steps, up to 24,000
  flagged tracer-steps fall in one 8-step frame. D's batched frame then
  reaches 31 ms at p99. It stays under 16.7 ms at the median, but not
  through a 4,096-tracer simultaneous crossing.
- **DG and DG-R1** are not interactive at any setting: p99 of 58 ms at one
  step per frame, and seconds at 8 or more.

## Predictions

- **Y7 did not hold as scored.** It used the median of class medians, the
  same metric as EXP-037's V6:
  - DG reaches 6.0 µs against D's 3.4 µs, 1.8× rather than ≥ 2×;
  - the tail is 10⁴×, and P2 at 4,096 simultaneous encounters is 50×.
- **Y10, half held.**
  - Per-step synchronization at 64 steps per frame exceeds 16.7 ms at the
    median (65 ms). This held.
  - D batched at 8 steps per frame reaches 31 ms at p99, against the
    predicted below 16.7 ms. This did not hold.

## Deviations

- **The runner stopped after Part P.** The pre-registered runner
  `controlled-load.ps1` ran Part P, then stopped: PowerShell 5.1, with
  `$ErrorActionPreference = 'Stop'`, turned the benchmark's stderr status
  line into a terminating error.
- **The frame benchmark used a second script.** That script is sealed, so
  the frame benchmark ran from `controlled-load-frame.ps1`, which applies
  the same load check. Part P's output is complete (`perf.log` is UTF-16
  because of PowerShell redirection).

## Consequence for the next experiment

Two failures share one cause.

- **S8 failures.** DG's S8 failures are point-mass near-collisions beyond
  the cap.
- **Cost.** Its deep-pass cost, up to 34 ms per tracer-step, has the same
  origin: substeps are uniform across the base step.

A Sundman-time symmetric subdivision (dt = \|ρ\|^{3/2} ds, equal steps in s)
would concentrate substeps at periapse. That should remove both while
keeping the symmetric map. It is the recommended next experiment
(ADR-029).

Any production fallback, symmetric or not, should batch or park flagged
tracers rather than synchronize every step.
