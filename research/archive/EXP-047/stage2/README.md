# EXP-047 · Stage 2 (confirmation) archive

Confirmation run under F1 pin `ace3e5438604d39b75ff6350d4452910c9df043d`. The run was made at F2 `a250bf4f1b6d20cf9254e71cc673cd8bec156fc8` on 20 December 2026, 05:32–08:57 local time, on an RTX 5060 Ti. The display ran at 1920×1080, 360 Hz, AutoVsync, with the monitor powered off. Report: [docs/validation/seek-performance-stage2.md](../../../../docs/validation/seek-performance-stage2.md).

| Path | Contents |
|---|---|
| `run/` | The run directory `target/exp-047/stage2/a250bf4f1b6d-20261220-053219` as produced, with each `trials/` folder packed into `raw-trials.tar.xz` (trial JSON, nvidia-smi, process and per-process GPU memory samples). `run/SHA256SUMS.txt` is the run's own checksum list, written at the end of the run over every file. All 1,535 entries match after the tarballs are extracted, apart from `resume-control.log`, which received its final "Stage 2 done" line after the list was written. |
| `run/freeze-verify-confirm.*`, `run/build.*`, `run/verify/`, `run/qualify-4a.log` | First attempt (`scripts/qualify-4a.ps1 -Step confirm` under pwsh 7.7.1): freeze verify 14/14, release build, V6–V8 (`replay_modes`), core tests, V1–V3 (`seek-verify` on 3 archived Milestone 3 records and 3 confirmation records, twins, `--require-live`). All passed. The release-candidate runner then failed before any trial (deviation D-S2-1). `rc-runner.*` is that failure. |
| `run/rc/` | Release candidate A′+A+B+D+F: all 12 workloads × 3 scales × 5 trials (180 trials), EXP-044 accuracy (A0) and the analysis (`results.json`, `results.md`, `meta.json`, `qualify.log`, `loadgate.*`). |
| `run/control-archived/`, `run/control-confirmation/` | Incumbent control (`e10a02c`, built from `git archive` into `target/exp-047/incumbent`): the `seek` workload, 3 trials per scale, on the archived Milestone 3 records and on the confirmation records; `control-meta.json` records the incumbent viewer's SHA-256. |
| `run/decision.json`, `run/decision.md`, `run/steps.json`, `run/decide.*` | Output of `scripts/exp047_stage2_decide.py --run … --pin ace3e54…` (pinned). |
| `run/freeze-meta*.json`, `run/freeze-verify-resume*.*` | The freeze was re-verified before each resumption; `exp047` meta was identical to the first attempt each time. |
| `run/resume.log`, `run/resume-control.log`, `run/rc-runner-resume.*`, `run/control-*-runner.*`, `run/incumbent/` | Logs of the deviation orchestration below. |
| `orchestration/` | The two untracked scripts that completed `-Step confirm` (`resume-confirm.ps1`, `resume-control.ps1`) and their console outputs; `confirm.out` and `confirm-records.out` are the console outputs of the pinned `qualify-4a.ps1` steps. |
| `overlap/` | Post-hoc (exploratory) comparison of the confirmation records with the development and archived Milestone 3 records: `overlap.json` and the tool that produced it (`tool/`, a throwaway Cargo project depending on `cosmos-core` by path; `cargo run --release -- <a> <b> …`). |
| `f1-checks/` | Post-F1 checks made before F2: live tamper tests on a throwaway branch (`tamper/`), native self-test with `-Pin` (12/12), analyzer guard success path with the real pin (`guard-pass/`). The copied `cosmos-bench.exe` is not archived. |

## Deviation D-S2-1 (orchestration only)

The pinned `qualify-4a.ps1 -Step confirm` passed every pre-trial step and then failed in the release-candidate runner before any viewer trial ran, because of two defects at the pin:

1. It passes an absolute `-OutDir` (`Join-Path $Run 'rc'`), and `qualify.ps1` joins `-OutDir` onto the repository root, giving `C:\…\C:\…` paths.
2. It starts the `qualify.ps1` children with `(Get-Command powershell).Source`, which is always Windows PowerShell 5.1. Under a pwsh parent, the children inherit PowerShell 7's `PSModulePath`, and `Get-FileHash` is then not found in 5.1.

`orchestration/resume-confirm.ps1` ran the rest of `-Step confirm` with the same commands and arguments as `qualify-4a.ps1` at the pin. It used a relative `-OutDir` and a 5.1 parent. The pre-trial step results (V6–V8, core, V1–V3 = 0) were carried from the first attempt's log. The script completed the release-candidate runner (exit 0) and then stopped at the incumbent extraction: `tar` resolved to Git's `/usr/bin/tar` through the inherited PATH, and that tar reads `C:` as a remote host (exit 128). `orchestration/resume-control.ps1` resumed at that step with `C:\Windows\System32\tar.exe`. Its first run (`resume-control-1.out`) built the incumbent and then failed at the control runner, before any trial, because the qualify.ps1 path variable had been left out of the copied script. The second run (`resume-control.out`) completed the control runs, the decision and the checksums. No tracked or frozen file changed. Every trial, analysis and decision ran the pinned code.
