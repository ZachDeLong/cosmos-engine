# EXP-050 results: guarded session limit (W-H)

Status: complete, 2026-12-20. Governed by [the protocol](phase-wrap-guard-protocol.md), registered at `5c70e0f`, with pre-run deviations D1–D10 in [the deviation log](phase-wrap-guard-deviations.md). Evidence is in `research/archive/EXP-050/run1/`.

## Decision

**Guard failure (G2 item 1): not adopted as is.** The limit message exists but cannot be seen in the viewer's default window.

- G2 item 1 requires that "a screenshot shows the HUD message". The registered screenshots at 10k and 1M (`g2/limit-10000.png`, `g2/limit-1000000.png`) show the run paused at step 100,003 with **no message in view**.
- The message is a row below "Numerics" and "Run", under the visible part of the HUD panel at 1600×960. A user would have to scroll to find it.
- Its unwrapped text also widens the panel to about 1,200 px, over the ring view.
- The architectural decision asked for "a clear, recoverable simulation-limit message". This is not clear.

**The automated check said "all pass".** `check.json` and `check.md` are archived as they were written. Their test of item 1 only checked that the screenshot file exists and is not empty, plus the log text, so it could not see this. Inspecting the images overrides it. This is recorded as a guard failure, not a harness failure, because the registered evidence was captured and shows the defect. Calling it a harness failure would have allowed a rerun without an addendum.

Every other criterion passes, on a first run with no harness failures: production exclusion, K1, K2, K2-refusal, G1, G2 items 2–6, B1–B4, P1 and P2.

**Registered consequence (§5).**
- The guard is not adopted as is. A corrected guard needs a dated addendum before any re-run.
- ADR-035 is **not** drafted as proposed.
- EXP-048 stays open and is **not** marked mitigated.
- Nothing is merged or pushed.

The run used 65.5 min of the 3.5 h GPU ceiling. There was one run and no reruns.

## K · Kernel identity: pass

| Check | Result |
|---|---|
| Production exclusion | The inverted feature probes find no `validation` in the release viewer or bench, and their control finds it in both validation builds. The binary scan finds none of the three markers in the release binaries and all three in the validation binaries. |
| K1, source | All 49 `#[cube]` items in `cosmos-gpu` are byte-identical to `c29f913`. The production `effective_last_tick()` is a constant. Host lines changed: `ring.rs` 57, `ring_session.rs` 36, `wh.rs` 6, `lab.rs` 5, `report.rs` 5. |
| K2, compiled | Under the same 11-dispatch schedule, both builds compile the same 7 kernels, and their WGSL is identical. The schedule's dispatch counts, phases and final checksum are equal. The capture is complete and nonempty. |
| K2-refusal | Six refused requests added 0 dispatches and 0 bytes to the compilation log (56,658 before and after), and left the state unchanged. |
| KN | Fires in K1 (`wh_polar` only) and in K2 |

**Note on KN in K2 (post hoc).** In KN, all 7 kernels' text differed from the comparator's, although only `wh_polar` had been changed.
- **Cause.** CubeCL suffixes each WGSL entry point with a hash of the kernel's Rust `TypeId`, which depends on the build. KN's tree was built without the viewer.
- **Consequence.** The registered KN condition would have fired from the suffix alone.
- **Post-hoc check.** `scripts/exp050_k2_posthoc.py` and `k/k2-posthoc.json` mask the suffix. KN then differs from the comparator only in `WhPolar`, by the changed constant. The candidate stays identical, suffixes included. So both the K2 result and KN's detection are genuine.

## G1 · Actual-boundary refusal at L = 2³² − 2: pass

- **Core.** 70 core tests pass, including 6 new ones at the real L with a counting backend:
  - the predicate is exact at L − 1, L, L + 1, 2³² and u64 overflow;
  - recording and unrecorded runs refuse with no backend call, nothing recorded, the tick unchanged and `halted()` still `None`, and stay usable (zero-step frames, edits, save and reopen);
  - records up to L open and play; records past L are refused before a backend is built;
  - a playback request is checked whole before any action runs;
  - `MAX_EVENTS` and the clock limit give different errors.
- **GPU.** 5 `limit_guards` tests pass on rings placed at real steps near L:
  - every mode in the suite refuses single requests, groups with a valid prefix, 2³² and u64 overflow, with the step, `checksum_live`, state and every counter unchanged;
  - two session backends in lockstep, standing for a comparison's primary and twin, refuse identically and then stay in lockstep;
  - the candidate-kernel ring, `GpuWh` and the lab refuse past L.
- **GN fires.** Asked for the same request to 2³² − 1, the comparator executes it (one dispatch, step 4294967295) and the candidate refuses it.

**Coverage gap: standalone D.**
- **The gap.** Skip-draw alone, without the shared window or fusion, has no explicit refusal test at L. `limit_guards` tests three modes: default, shared window (A′) and A′+D+F. K2-refusal covers default, shared, fused skip-draw and fused drawing. The revised `replay_modes` tests cover F and A′+D+F. Standalone D is run only up to exactly L, in the upload-model test, which passes.
- **Significance: low.** `try_advance_batches` checks the whole request before it looks at the mode, and only `run_batches`, which runs after the check, branches on the mode. The session checks never see the mode. No conclusion of G1 depends on D separately.

## G2 · End-to-end recovery at the reduced limit: item 1 fails, items 2–6 pass

Every run is a genuine recording from tick 0, in the validation viewer with `--validation-limit 100003`, at 10k and 1M.

| Item | Result |
|---|---|
| 1. Live run into the limit, at 300 and 100 periods/s | **Fail: the message is not visible in the default window.** Everything else in the item holds in all 4 runs: each stopped at exactly 100,003, `halted()` was `None`, thousands of later frames left the tick there, the edit scripted at the limit was recorded, the report exported with the limit status, and the record saved. |
| 2. Fresh-process reopen | Pass. Each of the 4 records replays to its live digest at 100,003 in the **release** viewer in all five seek modes, and in the validation viewer (24 of 24 processes). Headless `seek-verify` passes on all four. |
| 3. Seeks, rewind and cancel | Pass. Seeks to the end, to 50,000 (landing at 49,970 and 49,960, the last recorded boundaries before it) and to 0 landed correctly. Cancelled seeks stopped on recorded boundaries, and a later seek still reached the end. |
| 4. Comparison window | Pass. The control and unedited twins ended in lockstep at 100,003. |
| 5. Unrecorded run (`--kernel baseline`) | Pass. It stopped at the limit with its own message, not halted, and save was refused with the existing message (exit 1, as expected). |
| 6. Record longer than the limit | Pass. Both kinds were refused at open with the limit message, and the release viewer opened both. |

## B · Ordinary results unchanged: pass

| ID | Result |
|---|---|
| B1 | 60 of 60 record and mode runs: every per-frame checksum equal (14,826 frames). Exhaustive end-state byte equality in 48 runs (all modes at 10k and 100k; incumbent and A2+D+F at 1M). The other 12 runs (1M; A2, D and F) are verified by checksum only. |
| B2 | EXP-044 A0 gates and scales unchanged |
| B3 | 60 of 60 archived live digests. The 3 replayed P2 stress300 trials match their live digests (D4). |
| B4 | 18 of 18 seek-verify runs, 5,040 captures, 0 mismatches; the `replay_modes` tests (as revised in D10) and the core tests pass. |

**D10** was approved by the reviewer on 2026-12-20 as a justified, disclosed pre-run deviation, with no B4 rerun required. The log keeps both the original and the revised test descriptions.

## P · Cost: pass

| P1 cell | Candidate (ms) | `c29f913` (ms) | Ratio (≤ 1.02) |
|---|---|---|---|
| 10k one-step | 0.02720 | 0.02738 | 0.9934 |
| 10k fused 1,024 | 1.12228 | 1.12445 | 0.9981 |
| 100k one-step | 0.02777 | 0.02782 | 0.9981 |
| 100k fused 1,024 | 5.81717 | 5.81727 | 1.0000 |
| 1M one-step | 0.43351 | 0.43382 | 0.9993 |
| 1M fused 1,024 | 53.18882 | 53.18494 | 1.0001 |
| 1M fused 241 | 12.57696 | 12.57539 | 1.0001 |

P2 escalated no cell:

| P2 cell | Frame p95 (ms) | Rate |
|---|---|---|
| 10k seek | 2.978 vs 2.984 | 8,896 vs 8,511 seeks/s |
| 1M live | 2.981 vs 2.981 | 1.000 vs 0.999 periods/s |
| 1M stress300 | 3.766 vs 3.767 | 300.0 vs 300.0 periods/s |
| 1M seek-long | 26.49 vs 26.48 | 443.5 vs 442.4 seeks/s |
| 1M seek-compare2 | 3.050 vs 3.055 | 155.4 vs 155.0 seeks/s |

These runs never reach the limit, so P2 does not measure the HUD with the message showing.

## Limitations

- One GPU, driver and CubeCL version.
- The real L is reached by ring placement and by a counting backend, not by running 2³² steps. End-to-end behaviour is shown at the reduced limit, through the same guard code.
- G2 was judged from process logs, reports and screenshots; no one drove the viewer by hand.
- The development runs listed in the deviation log came before the registered run.

## For review

1. **Accept the classification:** guard failure on G2 item 1, not adopted as is, with EXP-048 unchanged.
2. **Whether to register an addendum for a corrected message.** This is a suggestion; nothing has been changed or run.
   - **Fix.** Show the message where it cannot be scrolled out of view, for example a wrapped banner at the top of the HUD or over the ring, with a bounded width so the panel does not grow.
   - **Check.** The evidence must show the message in view at the default window size and at 1280×720, by inspecting the screenshot. A file-existence test is not enough.
   - **Scope.** The viewer changes, and nothing in `cosmos-core` or `cosmos-gpu` does. A minimal rerun would cover production exclusion, K1, all of G2 and P2, because the HUD changes. That is about 1 h of GPU time. K2, G1, B and P1 could stand from this run if K1 and a diff show that no core or GPU source changed.
