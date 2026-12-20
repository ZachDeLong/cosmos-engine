# EXP-049 results: wrap fix

Status: complete, 2026-12-20. Governed by [the registration addendum](phase-wrap-fix-registration.md), with deviations D1–D4 in [the deviation log](phase-wrap-fix-deviations.md). Evidence is in `research/archive/EXP-049/`.

## Decision

**Performance regression only** (registration §3): the fix is correct but not cost-neutral.
- Every correctness criterion passes: R1a–d, R2, R3, B1–B4 and G1. All four negative controls fire.
- P2's matched viewer checks show no regression and escalated no cell.
- P1 fails in one cell. Fused 1,024-step replay at 10k has a median device-time ratio of **1.0202**, against a bound of ≤ 1.02. Every fused cell is 1.3–2.0% slower.

Under the registered consequence:
- ADR-034 does **not** propose adoption.
- ADR-033's seek timing would need re-qualification under a new protocol before W-K is adopted.
- W-H, an explicit host refusal before 2³² − 1, is proposed meanwhile as a separate host-only change with its own G1, B1, B3 and B4.
- EXP-048 stays open.

None of this is acted on without the final architectural review.

No threshold was relaxed and no result was re-run outside §3. The only rerun was the registered harness-failure rerun of G1, B1/B3 and P1, logged before it ran (D1–D3, commit 0f620af).

## Runs

| Run | Commit | Stages | GPU time | Archive |
|---|---|---|---|---|
| First registered run | 5bd2be6 | All | 67.7 min | `run1/` |
| Harness-failure rerun | 0f620af | G1, B1/B3, P1 (D1–D3) | 8 min | `run2-rerun/` |

The total is 75.7 GPU-min of the 4 h ceiling. The rerun's `check.json` and `check.md` are the combined result: the rerun's stages, with every other stage taken from the first run. `run1/check.json` and `run1/check.md` are the first run's v1 check (D4).

**Binaries.** The fixed build is from the run commit. The comparator is c29f913 with only `wrapcmp.rs` and the two-line `main.rs` registration added, and the patch check passed in both runs. The `validation` feature is enabled only in the separate bench build. The viewer's trees contain no `validation`, and the probe's own control passed (D1).

## R · The boundary

| ID | Result | Evidence |
|---|---|---|
| R1a | Pass: 79 bitwise moon-off comparisons; 0 differing bits in state, iteration sums, worst counts or failure counters; preconditions held (identical initial buffers, every tracer changing at every one of 16 single steps) | `run1/check.json` |
| R1b | Pass: 260 checks against the CPU f64 reference; worst error 0.117 of the bound (10× the controls') | |
| R1c | Pass: 668 counter checks; moon-off counters exact through R1a | |
| R1d | Pass: 1,462 dispatch-split checks | |
| N1 skipped step | Fires: R1a, and R1b on the heavy moon | |
| N2 missing closing kick | Fires: R1b detects all 4 cases by physical divergence. Iteration sums move by 30–39 and failure counters do not move; this R1c response is recorded, not required (`n2.json`) | |
| N3 incumbent at the boundary | Fires: R1a 28 of 28 and R1b 56 of 56 detect it; R1c 25 of 56, descriptive | |
| N4 extra step | Fires | |
| R2 | Pass, all cases: radius; first hits before, at and after both wraps in single, multi and fused dispatches; prior, repeated and absent encounters; seeded counter rollover; 10⁶-value encoding round trip. S = 2³² − 1 encodes as (0, 0) and decodes to 4294967295 | `run1/r2.json` |
| R3 items 1–5 | Pass: 15 seek-verify runs (5 modes × edit offsets −2, 0, +3 around 2³²) with landings, cancels, snapshot restores and twins; 0 mismatches | `run1/r3/` |
| R3 item 6 | Pass: edits across the boundary against the CPU reference. Worst position error 0.044 against bounds of 0.41–0.43 | `run1/r3ref.json` |

## B · Everywhere else

| ID | Result |
|---|---|
| B1 | Pass, in both runs. |
| B2 | Pass: EXP-044 A0 gates and scales unchanged. |
| B3 | Pass, in the rerun: all 60 record and mode runs replay to their live digests. The first run had no B3 result, because no dev-long comparison was made (D2). Even so, its digests were equal to the live ones. |
| B4 | Pass: 18 seek-verify runs with 5,040 captures and 0 mismatches; the `replay_modes` tests and core tests pass. |

**B1 verification forms.** This table states which checkpoints are verified by checksum and which by exhaustive byte comparison.

| Form | Where | Count |
|---|---|---|
| Per-frame `checksum_live` agreement, fixed against comparator | Every seek frame of every run: 4 record sets (m3, confirmation, dev, dev-long) × 3 scales × 5 modes (incumbent, A2, D, F, A2+D+F) | 60 runs, 14,826 frames |
| Exhaustive byte equality of the end state (state, positions, velocities, the 8 diagnostic words, encounter minimum) | All five modes at 10k and 100k; incumbent and A2+D+F at 1M (registered) | 48 of 60 end states |
| Checksum only at the end | 1M in modes A2, D and F | 12 end states |
| Exhaustive byte equality of raw dumps at offset controls, fixed against comparator | R1 controls at 2³⁰ and 2³¹, every batch | 786 dumps, 0 differing |

The two runs also agree with each other: 120 of 120 checksum streams and 96 of 96 end dumps are byte-identical across them, so no nondeterminism was observed.

## G · Guards

**G1: pass in the rerun.** The GPU guard tests and the core test passed:
- overflow refused before mutation, including a valid prefix followed by an overflowing batch, at the ring, session and backend level;
- the experimental kernels, `GpuWh` and the lab refuse requests that reach the unsupported boundary;
- the feature probe and the isolation check pass.

The first run had no G1 result (D1).

## P · Cost

**P1** (rerun, D3 slope method; 30 samples per build per cell, ABAB). Medians are per-dispatch device time in ms.

| Cell | Fixed | c29f913 | Ratio | ≤ 1.02 |
|---|---|---|---|---|
| 10k one-step | 0.02669 | 0.02640 | 1.0109 | pass |
| 10k fused 1,024 | 1.14284 | 1.12019 | **1.0202** | **fail** |
| 100k one-step | 0.02786 | 0.02822 | 0.9875 | pass |
| 100k fused 1,024 | 5.90301 | 5.81699 | 1.0148 | pass |
| 1M one-step | 0.42744 | 0.42407 | 1.0080 | pass |
| 1M fused 1,024 | 53.79332 | 53.11676 | 1.0127 | pass |
| 1M fused 241 (F's frame) | 12.70790 | 12.54762 | 1.0128 | pass |

At 10k and 100k, the one-step cells measure dispatch cadence including host work, not the kernel alone (D3).

**P2: pass, no cell escalated.** Medians of 3 matched viewer trials per build, fixed against c29f913:

| Cell | Frame p95 (ms) | Rate |
|---|---|---|
| 10k seek | 3.039 vs 3.039 | 9,173 vs 9,244 seeks/s |
| 1M live | 3.049 vs 3.046 | 1.000 vs 1.000 periods/s |
| 1M stress300 | 3.818 vs 3.765 | 299.98 vs 300.01 periods/s |
| 1M seek-long | 26.68 vs 26.58 | 441.4 vs 442.9 seeks/s |
| 1M seek-compare2 | 3.203 vs 3.210 | 154.7 vs 155.0 seeks/s |

**Exploratory, post hoc, not a criterion.** Bootstrap 95% intervals of the P1 median ratios (5,000 resamples, seed 49):

| Cell | 95% interval |
|---|---|
| 10k fused | 1.013–1.026 |
| 100k fused | 1.0144–1.0153 |
| 1M fused 1,024 | ≈ 1.0127 |
| 1M fused 241 | ≈ 1.0128 |

The 10k cell's exceedance is within its sampling noise. The cost itself is not noise: the fused replay kernel is 1.3–1.5% slower at 100k and 1M with tight intervals. That cost probably comes from the W-K loop's wrapping count or the `khi` carry in `wh_polar_replay`, but which of the two is not established. P2 shows it does not reach the viewer's frame times or rates. Under the registration, though, P1 decides, and it stands as measured.

## Disclosed deviations and limitations

- **D1–D4:** see the deviation log. These were harness defects in the G1 probe, the B3 input file and P1's single-window timing, plus the check script's classification. Each was fixed and its stage rerun once, under §3. No stage failed twice.
- **Harness.** It is `wrapcmp`/`wrapval`, new tools, rather than an extension of `seek-stage0 wrap`, which the addendum's estimate assumed. The G1 tests also ran during development, before the registered run.
- **R3 item 5's twins** come from `seek-verify --twins`, which drives each twin with the three-ring budget rather than true lockstep.
- **R3 anchor.** The anchor is the record's tick-705 edit, which turns the moon back on. The tick-470 edit was not used, because it sets the mass to 0.
- **P1 timing.** One-step cells at 10k and 100k measure cadence (D3). P1's window sizes were not fixed by the registration and were set from a single-build calibration before any comparison.
- **Scope.** One GPU (RTX 5060 Ti), one driver and CubeCL 0.11.4. The boundary is reached by clock placement, not by running 2³² steps.

## What review decides

1. Whether to accept this as **performance regression only**, with W-H proposed as the next separate change and EXP-048 staying open. This is the registered consequence.
2. Whether a new protocol should re-qualify ADR-033's seek timing with W-K. That protocol could first reduce the replay kernel's added work, and it would need its own registration.

Nothing is merged or pushed, ADR-034 is not drafted for adoption, and EXP-048 is not closed.
