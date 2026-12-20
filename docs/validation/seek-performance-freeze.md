# EXP-047 · Freeze F1

20 December 2026, branch `claude/m4a-seek`. This document goes with commit F1 under the [protocol](seek-performance-protocol.md) ("Freeze and mechanical enforcement") and [Amendment 2](seek-performance-amendment-2.md) ("Freeze additions"). Zach approved freezing A′+A+B+D+F on 20 December 2026, after the [Amendment 2 results](seek-performance-amendment-2-results.md).

F1 is the commit that adds `research/archive/EXP-047/freeze.json`. Zach records its full SHA outside the implementing session; that value is the **pin**. This session generates no confirmation record, makes no F2 commit and starts no Stage 2 work until the pin is recorded.

## What is frozen

**Release candidate: EXT = A′+A+B+D+F**, run as `--seek-candidates A2,A,B,D,F`. It was chosen by Amendment 2's fixed rule (`research/archive/EXP-047/amendment-2/selection.json`).

**A has no effect in EXT.** With F on, `SeekCandidates::budget` sets each frame's work by F's calibrated step budget (14 ms per frame, at most 4,096 steps), and A's dispatch cap is not applied. A is therefore part of the frozen configuration but contributes nothing to its seek frames, and every seek result is attributable to A′, B, D and F. A's cap constants are frozen regardless. `freeze.json` lists the release candidate's budget at every scale for one and three rings.

**The prediction about the control failed.** Before Amendment 2's measurements, the Stage 0 report and the Milestone 4A plan predicted that only F could clear K2 (60 periods/s) at 1M. In development, the control A′+A+B+D reached a pooled 1M cold replay rate of 65 periods/s and passed K2 there. The margin is thin, and no selection decision depended on it. The record stands in the Amendment 2 results and in `freeze.json` (`prediction_record`).

`freeze.json` pins every tracked file under these paths by Git blob SHA (280 files; `freeze.json` itself and `inputs/` excluded):

| Paths | Why |
|---|---|
| `crates/`, `shaders/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo/`, `.gitattributes` | Release-candidate code and its build. The evaluator (`crates/cosmos-bench/src/qualify_analyze.rs`) and every module it calls, including `freeze.rs` |
| `scripts/` | Stage 2 runners (`qualify.ps1`, `qualify-4a.ps1`, `exp047-native.psm1`), the selection scripts (`exp047_stage1_select.py`, `exp047_amend2_select.py`), the Stage 2 decision script (`exp047_stage2_decide.py`) and the Stage 1 runner (`exp047-stage1.ps1`) |
| `research/archive/EXP-047/` | Scoring configuration (`config/scoring.json`), selection outputs and inputs (indexed in `selection/README.md`), all development evidence, and the validation at F1 (`freeze/`) |
| `docs/validation/seek-performance-*.md` | Protocol, Amendment 2, the Stage 0, Stage 1 and Amendment 2 reports, and this document |
| `research/archive/EXP-044/accuracy.json`, `research/archive/EXP-045/{results.json,SHA256SUMS.txt,inputs/}` | The frozen Milestone 3 baseline and the reused regression inputs |

`freeze.json` also records:
- the incumbent's full revisions (code e10a02c…, results 6552c80…, acceptance df5db42…);
- the registered constants as the binary compiles them: A's cap, F's step budget and 1,024-step dispatch cap, C's constants (not shipped), the incumbent budget and the O6 setup model;
- the inputs, split by role (below);
- the release candidate's verification record;
- the selection verdicts;
- the deviations.

**Scoring configuration.** `config/scoring.json` holds the thresholds, both estimators, the workload lists, trial counts, load gate and memory limits. It must equal what the analyzer and the decision script compile or read: `freeze write` refuses to build a manifest otherwise, `freeze verify` re-checks it, and the decision script asserts its own constants against it.

### Inputs

| Role | Files | Used for |
|---|---|---|
| **Reused Milestone 3 regression inputs** | `research/archive/EXP-045/inputs/record-{10000,100000,1000000}.cosmosrp` (SHA-256 00d92b63…, 0904ec88…, 25b05130…; live end digests at tick 2354) | Every Milestone 3 workload, seek-compare2, V3 and the incumbent control. These records were already used in Milestone 3, and at 1M the Stage 0 development record replays to the same end state as the archived one. They test regression against Milestone 3, not independent confirmation. |
| **Independent confirmation inputs** | `research/archive/EXP-047/inputs/record-long-{10000,100000,1000000}.cosmosrp` and `receipt.json`, generated blind after F1 | seek-long, seek-cold, seek-evict, V3 and the incumbent control |
| Development only | `stage0/dev-inputs/`, `stage1/dev-long/` | Decide no Stage 2 verdict |

**Open issue for Zach: the confirmation records may not be independent in content.** The ring fixture seed and the scripted edit schedule are fixed. In the 10-minute development recordings, 0 (100k) and 1 (1M) frames advanced more than one step. A new recording at those scales can therefore produce the same batches, edits and end state as its development counterpart, differing only in its receipt. At 10k the 9 multi-step frames make a difference likely. The receipt records this mechanically for each record (`same_end_state_as_development_record`); the Stage 2 report must state it. The protocol does not provide for varying the recording, so nothing is changed here.

## Changes made at F1, after Amendment 2's measurements

All of these are instrumentation, scoring or runner changes; none changes a replay path, a kernel or a threshold. They were made after Amendment 2's development data and are disclosed as such. They are needed because the frozen evaluator must be able to score every registered criterion, and the runner must enforce the registered freeze checks.

1. **O6 analytic upload model.** `GpuRing::analytic_upload_bytes` accumulates `expected_upload_bytes` and `expected_setup_bytes`, which are derived from the replay rules rather than counted at the write sites. The viewer reports both counters over each trial window. A new GPU test (`analytic_upload_model_matches_counter`) shows that the model equals the write-site counter for setup and every call in all eight replay modes, across edits, a 0-step batch, a batch over the 1,024-step cap and the 2³² wrap. On its first run the test found that the model left out the 16-byte window of the zero-step dispatch at setup. The model was corrected, not the counter.
2. **Analyzer** (`qualify_analyze.rs`):
   - refuses (exit 3) to score a confirmatory run unless its `meta.json` pin, `freeze.json` blob, pinned blobs, incumbent and its own compiled constants match the pin's `freeze.json`;
   - records `freeze_check` in `results.json`;
   - adds K1 under G as a trial check wherever the trial carries the aligned fields (protocol: K1 passes only under both estimators). The incumbent control has no aligned fields, so it is scored under H only, as the protocol says;
   - fails a trial whose viewer exited nonzero (`<trial>.exit`);
   - reports the O6 counters and their relative difference.
3. **`seek-verify`:**
   - `--live-digests` supplies the live end digests by file name (the archived and receipted records have no trial file beside them);
   - `--require-live` fails a primary run with no live digest. Before, a missing live digest passed V3 silently.
4. **`qualify.ps1`.** The Milestone 3 defaults are unchanged. New options:
   - `-LoadGate`: GPU below 15% for 5 s before every trial; two failed attempts in a row fail the trial;
   - `-InputSums`: SHA-256 of every record before every trial that reads it;
   - `-FreezeMeta`: the freeze-check result merged into `meta.json`;
   - `-Viewer`, `-Bench`, `-NoBuild`, `-RecordName`: for the incumbent control;
   - `-Strict`: exit 1 on a failed build or analyzer step. A failed accuracy gate is a result, so its exit code is recorded and A0 is judged from `accuracy.json`, failing closed;
   - a per-trial exit file.

   The T4 fresh-process replay now passes the run's seek candidates (V7: through the candidate path). Native commands run through `exp047-native.psm1`.
5. **`qualify-4a.ps1`** (new) runs `verify`, `confirm-records` and `confirm`. **`exp047_stage2_decide.py`** (new) applies A0, V, the Milestone 3 release rule, O1–O6 and the decision table. **`cosmos-bench freeze`** (new) implements the manifest, the checks, the receipt and the analyzer guard.
6. **Research record.** `EXP-047.json` now cites the archive's subpaths individually instead of the whole directory. Otherwise, adding `inputs/` in F2 would leave unsealed evidence, and `cargo research check` would fail at F2. `inputs/` is cited and sealed in the results commit after Stage 2.

## Enforcement

`cosmos-bench freeze verify --pin <F1> --stage records|confirm` reports each check and exits 1 if any fails:

| Check | Records stage (before F2) | Confirm stage (after F2) |
|---|---|---|
| The pin is a full 40-hex SHA naming a commit | ✓ | ✓ |
| Tree clean, with no untracked unignored files | ✓ | ✓ |
| The pin is an ancestor of HEAD | ✓ | ✓ |
| The pin contains `freeze.json`, and HEAD's copy is identical | ✓ | ✓ |
| Diff from the pin | must be empty | ⊆ `research/archive/EXP-047/inputs/` |
| Every pinned blob equals HEAD's, and every file under the pinned roots is pinned | ✓ | ✓ |
| The running binary's compiled constants equal `freeze.json`'s | ✓ | ✓ |
| `scoring.json` equals the compiled scoring configuration | ✓ | ✓ |
| The reused Milestone 3 inputs match their SHA-256 | ✓ | ✓ |
| The receipt names the pin, and lists exactly the three records with matching SHA-256 values and live digests | | ✓ |

`qualify-4a.ps1` builds `--locked` from HEAD and then runs these checks with the binary it built. It stops on any failure.

During `confirm`:
- every trial re-checks its record's SHA-256;
- the run's `meta.json` carries HEAD, the pin, the incumbent, the `freeze.json` blob and the pinned blobs;
- the analyzer re-checks these against the pin before scoring;
- the decision script refuses any run whose analyzer output does not record a passing freeze check for this pin.

**Native command failures.** The earlier masked `cargo research check` failure came from shell pipelines in this session (Bash `cargo research check 2>&1 | tail -1`, without `pipefail`, reports `tail`'s status). Windows PowerShell 5.1 has two related hazards:
- a native command's nonzero exit never stops a script, even under `$ErrorActionPreference = 'Stop'`, so an unchecked failure passes silently;
- under Stop, a stderr line from a redirected native call throws even on exit 0.

Every native call in `qualify.ps1` and `qualify-4a.ps1` therefore goes through `Invoke-Native` (`scripts/exp047-native.psm1`). It runs the command with `Start-Process`, sends stdout and stderr to files, returns the command's own exit code and throws on a nonzero code unless the caller collects failures. `scripts/exp047-native-selftest.ps1` tests this and demonstrates both hazards. This session's own shell checks now use `pipefail` or unpiped exit codes.

The smoke runs found a third masked failure. The Stage 1 runner's controlled-load gate (`exp047-stage1.ps1`, `Wait-Idle`) called `nvidia-smi … -lms 1000 -c 5`. nvidia-smi rejects `-c` with `--query-gpu` (exit 255); the gate discarded stderr, received no samples, and `$null -lt 15` is true. **The gate therefore never sampled in the Stage 1 and Amendment 2 development timing**: each configuration started without the GPU-idle check the runner describes. This is a deviation for those development runs (no Stage 1 or Amendment 2 decision rule used the gate). The Stage 2 gate in `qualify.ps1` takes five real one-second samples, checks each nvidia-smi exit code, and was exercised in the smoke runs.

**Limits of the mechanism.**
- The checks run in code from the tree they check. A tree altered on purpose could ship a verifier that lies. The reviewer's independent checks are the externally recorded pin and `git diff --name-only <pin> HEAD`.
- A paused round (protocol "Controlled load") needs a manual deviation note; the runner has no resume.

## Validation at F1

Run on the F1 candidate tree (staged on 263889f), 20 December 2026. Outputs are in `research/archive/EXP-047/freeze/`.

| Check | Result |
|---|---|
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --release --locked -- -D warnings`; `cargo build --release --locked --workspace` | Clean |
| `COSMOS_REQUIRE_GPU=1 cargo test --release --locked --workspace` | 199 passed, 0 failed, 0 ignored (25 test binaries), including V6 and V8 (`replay_modes`), the O6 analytic-model test, `capped_grouped_seek_equals_weighted_seek` and the seven freeze tamper tests (`tests.txt`) |
| The components of `cargo research validate gpu`: research tool tests; `COSMOS_REQUIRE_GPU=1 cargo test --locked --workspace --tests -- --test-threads=1`; `cosmos-bench check baselines/phase0a.json` | 5/5 passed; 199/199 passed (debug profile); phase0a exact. `cargo research validate` (reference) passed. The full `validate` and `validate gpu` commands, which first audit the evidence including `freeze.json`, run on the staged tree after `freeze.json` is written; the F1 commit message records the outcome. |
| **V1–V3 for A′+A+B+D+F**: `seek-verify --twins --require-live` on the six development records | **Pass**: 18/18 runs; 5,042 captures; 0 mismatches; 6/6 primary live digests matched; 18/18 detection-power checks fired; 231 cancels; 1,728 backward seeks by tick-0 restore and 0 rebuilds. The final digests and capture counts are identical to Amendment 2's EXT run (`verify-EXT.json`). |
| Freeze tamper tests (throwaway Git repositories, never this checkout) | Each rejection is checked: a malformed, short, uppercase, unknown, tree-object or non-ancestor pin; a commit before F1; an uncommitted or committed change to the evaluator or the candidate; an added or untracked file; an unpinned change outside `inputs/`; an edited `freeze.json`; a relaxed `scoring.json`; a record altered after its receipt; an edited receipt hash; a receipt naming another pin; an extra, missing or unreceipted input; an altered Milestone 3 input; a receipt step with changes outside `inputs/`; and analyzer metas with altered blobs, pin, `freeze.json` blob or flag. **Mutation check:** with the blob, SHA-256 and receipt-pin checks disabled, three tests fail. |
| Native self-test (`scripts/exp047-native-selftest.ps1`) | 11/11 (`native-selftest.txt`): exit codes returned and thrown as stated; both PowerShell hazards demonstrated; `cargo research` failures propagate; `qualify-4a.ps1` rejects malformed, uppercase and unknown pins with a nonzero exit |
| Runner smoke on a development record (`runner-smoke.txt`) | Normal trial: exit 0, with K1 (G) in the checks and O6 equal (164,596 B counted and modelled). A wrong input SHA-256 is refused before any trial (exit 1). A confirmatory meta naming an unknown pin makes the analyzer refuse (exit 3), and the runner exits 1 with no `results.json`. |
| Decision script on the Amendment 2 EXT development trials (exploratory, in scratch) | Refuses without a passing freeze check (exit 2). With `--exploratory`, it fails each item only for the missing pieces (no A0, V, Milestone 3 workloads or 5th trials) and reports no per-trial failure; the 1M worst backward-seek frame under G is 18.4 ms. |

After F1 is committed, the pin is checked with `freeze verify --stage records`, the success path of the analyzer's freeze guard with a real pin, and the tamper cases against the real F1. Those results cannot be committed before F2 (F2 may touch only `inputs/`). They are reported to Zach and archived with the Stage 2 results.

## Next steps (not started)

1. Zach records the pin (F1's full SHA) outside this session.
2. `qualify-4a.ps1 -Step confirm-records -Pin <F1>` generates the three blind 10-minute records and `receipt.json`.
3. F2 commits `research/archive/EXP-047/inputs/` alone.
4. `qualify-4a.ps1 -Step confirm -Pin <F1>` runs Stage 2.

EXP-048 (the 2³² wrap defect) stays separate and unchanged.
