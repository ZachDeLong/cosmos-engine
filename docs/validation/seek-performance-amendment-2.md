# EXP-047 Amendment 2 · F with B

Amendment to [seek-performance-protocol.md](seek-performance-protocol.md), which stays byte-identical as sealed evidence. This file was first committed, with this exact text, appended to the protocol in 0a0fe39 (19 December 2026). `cargo research check` refuses changed evidence, so it was moved here verbatim before any measurement it describes. The Stage 1 report likewise stays unchanged. Its post-review notes (A′ accepted; the Stage 1 outcome kept as recorded) are in the A′ section below and in this introduction.

## Amendment (prospective, 19 December 2026)

Approved by Zach on 19 December 2026, after the Stage 1 report (c7cf32b). This amendment is committed before any of the measurements it describes. Everything above it stays in force unless this section says otherwise.

**Origin of the hypothesis.** This section is post hoc in origin. The hypothesis that B removes F's failure came from examining Stage 1 development data. Alone, F failed rule 2 by losing K1 under the aligned estimator G in the 1M seek workload. Its aligned seek-frame p95 was about 170 ms, and its worst aligned frames equalled the backward-seek rebuild frames that B removes. Its measurements are development measurements, labelled as such.

**What stays unchanged:**
- The Stage 1 selection and its results (`docs/validation/seek-performance-stage1.md`, `research/archive/EXP-047/stage1/`).
- F did not pass the registered standalone non-regression rule, and that record stands.
- C remains unselected and is not reconsidered.
- No candidate is added beyond A′, A, B, D and F, and no threshold, estimator, memory limit or V check changes.

### Configurations

All are built from the same revision and switched at run time.

| Name | Candidates | Role |
|---|---|---|
| CTRL | A′+A+B+D | The original combination under the fixed rules; the matched control |
| BF | B+F | Tests whether B removes F's K1 failure under G |
| EXT | A′+A+B+D+F | The extended combination |

**How the candidates combine,** as the shared budget code already resolves it:
- When F is on, the frame budget is F's calibrated step budget. A's dispatch cap is then inactive in EXT, and reports say so.
- With A′ and F, one fused dispatch shares its group's single ephemeris window.
- With D and F, only the frame's last fused dispatch draws.

### Measurements

These are the same as Stage 1, on the same development inputs:

1. **Verification.** The full applicable battery runs for each configuration:
   - `seek-verify --twins` on the six development records (V1–V3, plus V5 for C's absence, which is not applicable), with the detection-power check;
   - V6 and V8 in `cosmos-gpu` `replay_modes`.
   - Zero mismatches are allowed.
2. **Timing.** The seek, seek-long and seek-cold workloads, three 30 s trials per scale, plus the 1M playback and compare2 smoke (three trials each), via `scripts/exp047-stage1.ps1`. Both frame estimators are computed. The order is CTRL, BF, EXT.
3. **Baseline.** The incumbent baseline is the Stage 1 incumbent run (`stage1/timing/none`), unchanged.

### Decision rule (fixed now)

**BF.** BF is evaluated to establish whether B removes F's aligned K1 failure. It establishes this if:
- K1 passes under both H and G in every seek-family trial at every scale where the incumbent passed K1;
- in particular, the 1M seek workload passes K1 under G.

BF is evidence, not a release candidate.

**CTRL qualifies** as the original combination if both hold:
- it passes the full V battery;
- it meets rule 2 against the incumbent: no K criterion, K1 under G included, lost where the incumbent passed it, and 1M smoke p95 up by less than 1 ms.

Memory is within the per-candidate limits (B: 84 B per tracer per ring; the others: at most 1 MiB persistent). If CTRL does not qualify, the original fallback applies to it (remove in the order C, D, A, A′, B, F, skipping unselected candidates).

**EXT qualifies** only if all of the following hold:
1. It passes the full V battery.
2. It meets rule 2 against the incumbent (as above, K1 under G included).
3. It loses no K criterion that CTRL passes, at any scale and in any seek workload.
4. Its memory is within the unchanged limits.
5. It shows F's registered throughput improvement against the matched control: the pooled 1M cold replay rate across seek, seek-long and seek-cold rises at least 25% over CTRL's.

**What is frozen for Stage 2:**
- if EXT qualifies, EXT;
- otherwise CTRL, if it qualifies;
- otherwise the result of the original fallback.

No further candidate additions, threshold changes or re-runs.

### Freeze additions

The freeze commit F1 also pins:
- `scripts/exp047_stage1_select.py`, the selection script, and the Stage 1 and amendment selection outputs;
- the analyzer (`crates/cosmos-bench/src/qualify_analyze.rs`) and `scripts/exp047-stage1.ps1`;
- all of these, with their blob SHAs, in `freeze.json`.

`freeze.json` and the Stage 2 report separate the two kinds of input:
- **Reused Milestone 3 regression inputs:** the three archived Milestone 3 records. These were already used in Milestone 3, and at 1M the Stage 0 development record replays to the same end state as the archived record. They test regression against Milestone 3, not independent confirmation.
- **Independent confirmation inputs:** the three new 10-minute records, generated blind after F1. Seek-long, seek-cold and seek-evict run on them.

### A′ (Zach's review)

Zach reviewed and accepted the ordering argument for the pinned implementation. The argument is in `seek-performance-stage1.md`: CubeCL submits queued work before any buffer write, and A′ never writes into a buffer a queued dispatch reads.

**Deviation from the proposed design.** A′ was built with a fresh pool allocation for each group of batches. The protocol proposed a persistent, region-partitioned buffer reused after completion. The V8 caveat stays: the in-place negative control showed no mismatch, so the test's power to detect an ordering hazard is not demonstrated.

### EXP-048

EXP-048 (the 2³² wrap defect) stays separate. A protocol for a proper wrap fix may be drafted. Nothing is implemented during EXP-047.
