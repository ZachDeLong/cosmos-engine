# EXP-047 · Stage 2 (confirmation) results

20 December 2026, branch `claude/m4a-seek`. Protocol: [seek-performance-protocol.md](seek-performance-protocol.md), amended by [seek-performance-amendment-2.md](seek-performance-amendment-2.md). Freeze: [seek-performance-freeze.md](seek-performance-freeze.md). The F1 pin `ace3e5438604d39b75ff6350d4452910c9df043d` was reviewed, approved and recorded externally by Codex before F2. F2 `a250bf4f1b6d20cf9254e71cc673cd8bec156fc8` adds only `research/archive/EXP-047/inputs/` (`git diff --name-only ace3e54 a250bf4` lists the three records and `receipt.json`; `freeze verify --stage confirm` passed 14/14). Evidence: `research/archive/EXP-047/stage2/` ([README](../../research/archive/EXP-047/stage2/README.md)).

**Verdict under the registered decision table: the release candidate A′+A+B+D+F is fully qualified for Milestone 4A at 10k, 100k and 1M tracers.** Every historical Milestone 3 gate, A0, V1–V8, O1–O6 and every new seek workload passes at every scale. There were no tuning, threshold or candidate changes. EXP-048 was not touched. ADR-033 is not accepted and nothing is merged. Both wait for Zach.

The verdict holds for the workload content defined below, which is narrower than "independent data" (see [Overlap](#overlap-with-development-and-milestone-3-content)).

## Decision

| Tracers | M3 limited | M3 full | O1 | O2 | O3 | O4 | O5 | O6 | seek-long / seek-cold / seek-compare2 | Decision |
|---|---|---|---|---|---|---|---|---|---|---|
| 10,000 | pass | pass | pass | n/a | pass | pass | pass | pass | pass / pass / pass | Fully qualified for Milestone 4A |
| 100,000 | pass | pass | n/a | n/a | pass | pass | pass | pass | pass / pass / pass | Fully qualified for Milestone 4A |
| 1,000,000 | pass | pass | n/a | pass | pass | pass | pass | pass | pass / pass / pass | Fully qualified for Milestone 4A |

Source: `run/decision.json` and `run/decision.md`, written by the pinned `scripts/exp047_stage2_decide.py`. It refuses to run unless `results.json` carries `freeze_check = "pass: pin ace3e54…"`, and all three analyses carry it. O1 applies at 10k and O2 at 1M by definition.

- **A0:** pass. The EXP-044 `gates` and `scales` objects are identical. Accuracy p99 Δr/r₀ is 1.3e-4 to 1.7e-4, with 0 non-finite tracers and 0 Kepler failures at every scale under both schedules.
- **V1–V8 at the release candidate:** pass. `replay_modes` (V6–V8) and the core tests exited 0. `seek-verify --twins --require-live` ran on the 3 archived Milestone 3 records and the 3 confirmation records: 18/18 runs passed, with 5,040 captures, 0 mismatches, 6/6 V3 live-digest matches, 18/18 detection-power checks, 231 cancels, 1,713 tick-0 rewinds and 0 rebuilds.
- **O3:** no seek-set frame over 100 ms in any seek-family trial. The worst backward-seek frame at 1M under G is 16.5 ms (limit 33.3 ms).
- **O4:** K3 and K4 hold in every trial, with 0 steps after a cancel and 0 landing mismatches across all 75 release-candidate seek-family trials. T4 and V also hold.
- **O5:** C did not ship (it was not selected in Stage 1). seek-evict: 5 trials per scale, 0 landing mismatches.
- **O6:** in all 180 trials the measured upload bytes equal the analytic model exactly (maximum relative error 0). No counter wrapped and no difference was invalid.

## Release candidate, seek family (5 trials per cell)

Worst per-trial seek-frame p95 under H, and the lowest per-trial median seek rate, in moon periods per second. K1 needs p95 ≤ 33.3 ms under both H and G; K2 needs at least 60 periods/s.

| Tracers | seek | seek-long | seek-cold | seek-compare2 | seek-evict |
|---|---|---|---|---|---|
| 10,000 | 3.2 ms · 8,217/s | 10.9 ms · 15,391/s | 10.7 ms · 15,590/s | 3.3 ms · 3,848/s | 10.9 ms · 12,945/s |
| 100,000 | 3.3 ms · 2,951/s | 27.6 ms · 4,146/s | 27.6 ms · 4,137/s | 16.3 ms · 1,234/s | 27.4 ms · 3,962/s |
| 1,000,000 | 26.5 ms · 436/s | 28.9 ms · 422/s | 28.9 ms · 422/s | 27.1 ms · 149/s | 28.8 ms · 425/s |

Normal workloads (live, playback, compare1, compare2, edited) and stress (stress100, stress300) pass at every scale. Median frame time is 2.78–2.80 ms (2.68 ms for stress300 at 1M), and the worst p95 is 3.26 ms (5.16 ms for 1M stress300). The full table is in `run/rc/results.md`.

## Incumbent control

Incumbent `e10a02c`, built from `git archive`. It ran the `seek` workload for 3 trials per scale, analyzed by the frozen 4A analyzer. This is a control, not a re-qualification, so "only 3 of 5 trials" appears for every cell by design.

| Tracers | Archived M3 records | Confirmation records | Release candidate (seek, 5 trials) |
|---|---|---|---|
| 10,000 | fails K1 in 3/3 (p95 up to 44.4 ms) | fails K1 in 3/3 (p95 up to 42.3 ms) | passes (3.2 ms) |
| 100,000 | K checks pass (p95 6.6 ms) | K checks pass (p95 5.4 ms) | passes |
| 1,000,000 | fails K2 in 3/3 (45.4/s) | fails K2 in 3/3 (44.9/s) | passes (436/s) |

The control reproduces Milestone 3's two seek failures on both record sets, so the workloads still exercise the weaknesses 4A set out to remove. On the same hardware and display mode, the release candidate removes both.

## Overlap with development and Milestone 3 content

**Execution was independent, but the workload content largely was not.** The comparison below is post hoc and exploratory. It compared event sequences, not end-state digests, using the tool in `stage2/overlap/`.

- The confirmation records were generated blind after F1, in a fresh recording session. Their receipt records `same_end_state_as_development_record = false` at all three scales, but equal or unequal end digests alone say nothing about whether the replay schedules are identical.
- **Against the development long records** (Stage 1 `dev-long`): the headers are identical (same fixture and seed 20261217). All 100 edit values are identical at every scale, because the edit schedule is scripted. The event sequences differ only in where single-step batches fell relative to frame timing. At 10k they diverge at event 0 (the development record had 9 multi-step batches, the confirmation record none); 92 of 100 edits land on the same tick, and the rest are ±1 tick away. At 100k the common prefix is 707 events (705 ticks), with 96 of 100 edits on the same tick and the rest at most 1 tick earlier. At 1M the common prefix is 4,014 events (4,000 ticks), with 95 of 100 edits on the same tick and the rest at most 1 tick later.
- **Against the archived Milestone 3 records** (`EXP-045/inputs`), used by seek, seek-compare2, V3 and the control: at 100k and 1M **the archived records are exact prefixes of the confirmation records**. The first 2,354 ticks and all 10 edits are identical. At 10k the common prefix is 705 ticks.

The confirmation therefore shows that a separate execution reproduces the result on a fresh, blind-generated recording of the **same fixture, seed and scripted edit schedule**. It does not show generalization to other fixtures, seeds, edit schedules, tracer distributions or user-driven timelines. The Milestone 3 workloads (seek, seek-compare2) and the control re-use Milestone 3 content by design: they test regression, not independent confirmation. The protocol has no provision for varying the recording, so nothing was changed to widen it. A content-independent check would need a new registered protocol.

## Run conditions

| Item | Detail |
|---|---|
| Hardware | RTX 5060 Ti (driver 621.47), Ryzen 7 9700X, Windows 11 Home 10.0.26300 |
| Display | Every trial (180 release candidate, 18 control) recorded AutoVsync, 1920×1080, 360 Hz. The monitor was powered off for the whole run. |
| Load gate | Five consecutive one-second nvidia-smi samples below 15% before each trial, with every exit code checked. All 198 trials passed on the first attempt, and no `.loadgate-failed` file exists. In 71 release-candidate trials and 4 control trials, a busy sample (15–21%) restarted the quiet window first. |
| Exit codes | 180/180 release-candidate and 18/18 control trials exited 0; `accuracy.exit` is 0 |
| Shell | Top level: pwsh 7.7.1, installed with winget for this run after Codex saw Windows PowerShell hang after a successful build. `qualify-4a.ps1 -Step confirm-records` and the first `-Step confirm` attempt ran under pwsh. The pinned runner starts its trial children in Windows PowerShell 5.1 regardless (`(Get-Command powershell).Source`), and every trial ran in 5.1 under a 5.1 parent (D-S2-1). |
| Timeline | Confirmation records 05:01–05:31 · first confirm attempt 05:32–05:43 · release-candidate trials 05:44–08:22 · incumbent build and control 08:22–08:57 |

## Deviations

1. **D-S2-1, runner orchestration (Stage 2).** The pinned `qualify-4a.ps1 -Step confirm` passed every pre-trial step (freeze verify, build, V6–V8, core tests, V1–V3) and then failed in the release-candidate runner before any trial. It passed an absolute `-OutDir`, which `qualify.ps1` joins onto the repository root. Separately, the 5.1 children it starts inherited pwsh's `PSModulePath`, so `Get-FileHash` was not found. Two untracked scripts, archived in `stage2/orchestration/`, ran the remaining commands with the pinned arguments, a relative `-OutDir` and a 5.1 parent. Two further stops happened in that orchestration, both outside any trial: Git's `tar` misread `C:`, and the copied script left out one variable. Both were fixed by resuming at the failed step. The freeze was re-verified before each resumption with an identical result. No frozen file changed. These defects belong to the pinned runner, and a follow-up should fix them in tracked code under a new commit.
2. **Development GPU-idle gate (Stage 1 and Amendment 2), preserved.** The development runner's gate never sampled: `nvidia-smi -c 5` with `--query-gpu` exits 255, and `$null -lt 15` passed. Recorded at F1 in [seek-performance-freeze.md](seek-performance-freeze.md). No development decision used the gate. **The corrected gate ran throughout confirmation**, with the result described under Run conditions.
3. **pwsh/5.1 environment.** As described under Run conditions. The PowerShell hang Codex observed did not recur under pwsh.

## Limits

- One machine, one GPU, one display mode (360 Hz). Frame-time results at other refresh rates or on other hardware are not covered.
- Workload content is the fixed fixture, seed and scripted edit schedule (see Overlap). The archived Milestone 3 records at 100k and 1M are prefixes of the confirmation records.
- The control uses 3 trials, as registered, and so is descriptive.
- The 1M seek-family p95 under H is 26.5–28.9 ms, which is 4–7 ms below the 33.3 ms limit.

## Not done (Zach's call)

Merging `claude/m4a-seek`, accepting ADR-033, and any EXP-048 work.
