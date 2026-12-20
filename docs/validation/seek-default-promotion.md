# ADR-033 · Seek default promotion checks

20 December 2026, branch `claude/m4a-seek`. These checks verify that the change behind [ADR-033](../../decisions/ADR-033.json) selects exactly the configuration EXP-047 qualified ([Stage 2](seek-performance-stage2.md)). They are verification, not a re-qualification: one trial per cell, exploratory. Evidence: `research/archive/seek-default/`.

## What changed

| Commit | Change |
|---|---|
| `8c9e745` | Runner defects behind D-S2-1 fixed in tracked code. `qualify.ps1` uses an absolute `-OutDir` as given. `qualify-4a.ps1` starts child runners in Windows PowerShell 5.1 by its System32 path and unpacks the incumbent with Windows' `tar.exe`. `Invoke-Native` gives a 5.1 child of pwsh the user and machine `PSModulePath`. Regression cases R1–R4 in `scripts/exp047-native-selftest.ps1` pass 16/16 under Windows PowerShell 5.1 and 15/15 under pwsh 7.7.1 (one hazard case applies only to 5.1). Under pwsh the self-test reproduces both unfixed failures for the record: a 5.1 child running `Get-FileHash` with pwsh's module path exits 9, and Git's tar exits 128 on a drive-letter path. |
| `07b60d0` | `SeekCandidates::QUALIFIED` (A′+A+B+D+F) is the viewer's default when `--seek-candidates` is absent. `--seek-candidates incumbent` (or `none`) selects the Milestone 3 path. The library's unset default stays the incumbent, so headless tools, `seek-verify` references and tests are unchanged. Unit tests: `QUALIFIED` equals the frozen `A2,A,B,D,F`, and the viewer's default and override resolve as stated. |

The frozen EXP-047 evidence (`research/archive/EXP-047/`, including `freeze.json`) is unchanged. `freeze verify` against the F1 pin now reports the frozen scripts and sources changed by these commits as altered, as intended after confirmation. To repeat a confirmatory check, check out F2 `a250bf4`.

## Checks at `07b60d0` (clean tree, release build)

**Bitwise.** `cosmos-bench seek-verify --cands A2,A,B,D,F --twins --require-live` ran on the 3 archived Milestone 3 records and the 3 confirmation records. 18/18 runs passed, with 5,040 captures, 0 mismatches, 6/6 V3 live-digest matches, 18/18 detection-power checks, 231 cancels and 1,713 rewinds. Every run's final digest, capture count, rewind count and cancel count is identical to Stage 2's `verify.json`.

**Default invocation.** `qualify.ps1` was started directly under pwsh 7.7.1 with an absolute `-OutDir`, no `-SeekCandidates`, the archived records, the load gate on and one trial per cell. Every trial recorded `seek_candidates = "A′+A+B+D+F"`, AutoVsync, 360 Hz, a clean tree and exit 0, and passed every check.

| Tracers | seek: p95 (H) · median seek rate | stress300: frame p95 · replay digest |
|---|---|---|
| 10,000 | 3.28 ms · 8,940/s | 3.15 ms · match |
| 100,000 | 3.17 ms · 2,966/s | 3.12 ms · match |
| 1,000,000 | 26.41 ms · 433/s | 5.24 ms · match |

Landing mismatches were 0, and O6 upload bytes equal the analytic model exactly in every trial. The figures are close to the Stage 2 results, which were the worst of five trials: 1M seek 26.5 ms p95 and at least 436/s; 1M stress300 5.16 ms p95. They are single trials, not a re-qualification.

**Incumbent override.** The same runner with `-SeekCandidates incumbent`, seek workload, 10k and 1M. Both trials recorded `seek_candidates = "incumbent"` and reproduce Milestone 3's failures, as the Stage 2 control did: 10k fails K1 (p95 43.1 ms), and 1M fails K2 (45.1 periods/s).

**Note.** The first attempt at the two viewer runs was refused by the runner's clean-tree guard, because documentation edits were made in the working tree while it ran (`default-refused.out`, `incumbent-refused.out`). Those edits were stashed, and the runs were repeated on the clean tree.
