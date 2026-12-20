# EXP-049 deviation log

Status: logged before the rerun, 2026-12-20. This log covers the registered run of [the registration addendum](phase-wrap-fix-registration.md). Nothing here changes a threshold, a criterion, a cell or a stage.

## First run

Run `5bd2be6537f8-20261220-140058` at 5bd2be6. All stages ran and used 67.7 GPU-min. Its automated check reported G1, B3 and P1 as failures and the decision "Not adopted; W-H proposed". Inspection showed that all three are harness failures under §3: none of them is a test that can be believed. Section 3 gives a harness failure **no result** for its stage. The defect is fixed under a logged deviation and the whole stage is rerun once. A second harness failure in a stage stops the experiment for review. Every other stage's result from the first run stands unchanged: R1a–d, R2, R3, B1, B2, B4, P2 and the four negative controls.

The first run is archived as it ran, including its v1 `check.json` and `check.md`. Deviation D4 below explains why `check.json` was regenerated.

## D1 — G1 feature-isolation probe could not match (stage G1)

**What happened.** The run script checked that `cosmos-bench --features validation` enables `cosmos-gpu/validation` by searching the plain `cargo tree -p cosmos-bench -e features --features validation` for `cosmos-gpu feature "validation"`. A plain tree lists only the root's dependency edges, and the root's own features are not among them, so the search could never match. The step therefore recorded `feature_isolation = 1` whatever the build did.

**Evidence that this is the harness.**
- The viewer's tree has no `validation` anywhere (0 matches in `logs/tree-viewer.out`).
- The inverted tree `cargo tree -p cosmos-bench -e features --features validation -i cosmos-gpu` shows `cosmos-gpu feature "validation"`, enabled only by `cosmos-bench feature "validation" (command-line)`.
- `g1_gpu` and `g1_core` both passed.

**Fix.** The probe inverts on `cosmos-gpu` and has its own control:
- Isolation: the viewer's plain and inverted trees must contain no `validation`.
- Probe check: the inverted bench tree must show the feature with `--features validation` and must not show it without. If the probe fails its control, that is a harness failure (`feature_probe`), not a G1 failure.

**Rerun.** The whole G1 stage: the probe, isolation, `g1_gpu` and `g1_core`.

## D2 — B3 dev-long records judged against a file of another schema (stage B1/B3)

**What happened.** For the dev-long set, the run script passed `research/archive/EXP-047/stage1/dev-long/live-digests.json`. That file is keyed by scale, with nested `end_digests`. `wrapcmp records` looks digests up by file name, found none for the 15 dev-long runs, and recorded `live_match: null`. The check then counted those runs as B3 failures. No comparison was made.

**Evidence.** `research/archive/EXP-047/freeze/README.md` names `freeze/dev-live-digests.json` as the development records' digests by file name. It notes that its 10-minute values come from `stage1/dev-long/live-digests.json`. The two files agree on all three dev-long digests: `0xb26c641c2b6a94c2`, `0x97869a5311cee5ea` and `0xd80c9a4b02aaeaf8`.

**Fix.**
- The dev-long set uses `freeze/dev-live-digests.json`.
- `wrapcmp records` exits 3 when a run has no live digest in a given file, which the check counts as a harness failure.
- The check counts `live_match: null` as harness, not as a B3 failure.

**Rerun.** The whole B1/B3 records stage, all four sets in both builds. B1 from the first run passed, and its rerun is reported beside it.

## D3 — P1 device timing did not capture small dispatches (stage P1)

**What happened.** `wrapcmp time` timed each cell as one dispatch inside `client.profile`. At 10k it reported a fused 1,024-step dispatch at 1.0–1.5 µs, the same as a single step. The ratio that failed P1 (1.25 at 10k) is one or two 256 ns timestamp ticks.

**Evidence that the measurement, not the build, is wrong.** These checks were made on the fixed build alone and compare no builds.
- **Wall clock.** Between syncs, the same 10k fused dispatch takes 1.2–1.4 ms.
- **Windows of several dispatches (`wrapcmp time --calibrate`).** The 10k fused windows hold one dispatch fewer than they contain: 1.0 µs, 1.12 ms, 3.39 ms, 7.90 ms and 16.97 ms for 1, 2, 4, 8 and 16 dispatches, which is (R − 1) × 1.13 ms. The 100k fused windows miss a fixed ~2 ms: W(1) = 4.05 ms, against a slope of 6.18 ms.
- **1M.** The windows are linear from one dispatch, so a single dispatch is timed correctly there.

So a single profiled window misses a fixed part of its work on this backend, and the size of the miss depends on the dispatch.

**Fix.** Each sample is now the slope between profiled windows of R_LO = 2 and R_HI = 34 back-to-back dispatches of the cell: (W₃₄ − W₂) / 32. The slope cancels any fixed part a window misses. The registration did not fix these window sizes, so they were set from the single-build calibration before any build comparison.
- **R_LO = 2.** Windows are linear in R from R = 2 in every fused cell.
- **R_HI = 34.** It averages the one-step cells' noise over 32 dispatches.

A five-sample dry run of the method on the fixed build alone gave a coefficient of variation under 1.5% in every fused cell and at 1M one-step.

The cells, the 30 samples per cell, the ABAB interleaving of ten rounds and the 1.02 median-ratio threshold are unchanged. The check refuses P1 files that do not use the slope method, and any nonpositive slope is a harness failure.

**Limitation, recorded before the rerun.** At 10k and 100k a one-step dispatch's kernel runs for about 1–12 µs. A slope of back-to-back one-step dispatches there measures the dispatch cadence, about 27 µs, which includes host-side preparation and GPU idle time between dispatches. It does not measure the kernel alone. Those two cells therefore bound the whole per-dispatch cost, host included. The kernel's own cost is measured by the fused cells and by 1M one-step.

**Rerun.** The whole P1 stage.

## D4 — check script classification and an overwritten first-run file

**What happened.**
- The v1 check (`scripts/exp049_check.py` at 5bd2be6) did not treat a probe that cannot match, or a missing live digest, as a harness failure. It therefore reached the decision row "Not adopted; W-H" on G1 and B3.
- While the v2 check was being developed, it was run once against the first run's directory and overwrote its `check.json` before it crashed.

**Fix.**
- The v1 check was rerun from git (`git show 5bd2be6:scripts/exp049_check.py`) on the unchanged run directory. It regenerated `check.json` and reproduced `check.md` byte for byte. Both are archived as v1 output.
- The v2 check adds the harness classes of D1–D3. It takes `--base` so that a rerun's stages replace those of the base run wholesale while every other stage is read from the base run. It refuses to run on a rerun directory without `--base`.

## Rerun

`scripts/exp049-run.ps1 -Only G1,B1B3,P1 -Base <first run> -GpuMinutesUsed 67.7` at the commit that adds this log. It rebuilds the fixed, validation and comparator binaries. The comparator is still c29f913 plus `wrapcmp.rs` and the two-line `main.rs` registration, and the patch check is unchanged. The GPU ceiling counts the first run's 67.7 min.
