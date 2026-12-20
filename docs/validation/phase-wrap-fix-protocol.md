# DRAFT · Wrap fix for the EXP-048 defect (protocol, not registered)

**Draft for review, 19 December 2026.** Zach approved drafting this protocol. Nothing in it is implemented or run, and none of it will be during EXP-047. The experiment ID is assigned at registration: EXP-049 is proposed, subject to coordination. The defect is in [phase-wrap-defect.md](phase-wrap-defect.md) (EXP-048, from EXP-047 Stage 0 W).

## Question and prediction

Can the frozen `wh_polar` path be changed so that a dispatch crossing or ending at a multiple of 2³² steps executes every claimed step, with correct diagnostics, while every dispatch that does not touch a multiple of 2³² stays bit-for-bit identical to the frozen kernel?

**Prediction.** Looping on the wrapping step count fixes the defect. Bitwise identity outside the boundary has to be measured; it is not assumed, because the generated loop changes.

## Fix options, to be chosen before registration

| ID | Change | Effect elsewhere |
|---|---|---|
| W-K | The shader loops `for j in 0..(k1 − k0)` in wrapping u32 arithmetic, with `k = k0 + j` and its closing-kick test on `j + 1 == steps`. The host split is unchanged. | The frozen kernel's text changes, so every ordinary dispatch must be shown bitwise identical (B1). |
| W-H | Host guard only: `RingSim::advance`, `cosmos_core::replay::dispatches` and `Session` refuse any advance that would reach a multiple of 2³², with an explicit error. | No kernel change. Runs longer than 2³² steps become impossible rather than silently wrong. |
| W-K+H | W-K, plus a host assertion that no dispatch exceeds 2³¹ steps. | As W-K. |

**Diagnostic continuity.** `enc_first` stores `k + 1` as u32. At m·2³² − 1 it collides with its sentinel `u32::MAX`, and it reads 0 at m·2³². The fix either:
- (a) keeps the u32 encoding, documents it as step mod 2³², and adds a separate "set" bit in the free diagnostic word 6; or
- (b) stores the high and low words of the step.

Either way the diagnostic layout (`DIAG_U = 8`) is preserved, and the report reads the first-encounter step without ambiguity.

## Fixture and references

- Release fixture (seed 20261217), 1,024 and 100,000 tracers, nominal moon and an edited moon (G·m 1e-3), as in EXP-047 W.
- **Independent reference:** CPU f64 `WhTracers` started from the GPU's Cartesian outputs, as in W1–W4. Agreement with the incumbent at the boundary is not evidence.
- Wrap offsets 2³² − 8, 2³² − 1 and 2·2³² − 8. Controls at 2³⁰ − 8 and 2³¹ − 8.

## Criteria, fixed before the run

| ID | Check | Bound |
|---|---|---|
| R1 | W1–W4 of EXP-047 at every wrap offset and schedule, including the two-step dispatch from 2³² − 1 | W1: every claimed step executed. W2: error at most 10 times the controls'. W3: diagnostics continuous. W4: core split matches the GPU. |
| R2 | First-encounter steps across the wrap, with an encounter forced near the boundary (diagnostic radius 0.5) | The reported first step equals the CPU reference's. Never confused with "none". |
| B1 | Bitwise identity, outside the boundary, with the frozen kernel: state, diagnostics, encounter minimum and outputs | Every ordinary dispatch in the EXP-047 V6 schedules, the six EXP-047 development records and the three archived Milestone 3 records. Zero differing bits. |
| B2 | EXP-044 accuracy rerun (`qualify accuracy`) | Reproduces `research/archive/EXP-044/accuracy.json` `gates` and `scales` exactly. |
| B3 | Replay digests | The Milestone 3 records, the EXP-047 development records and the T4 stress records replay to their live digests. |
| B4 | Seek candidates (A′, B, D, F) | Their EXP-047 V checks still pass against the fixed kernel. |

**Failure of B1–B4** means the fix changes ordinary physics bits. It is then a kernel change needing its own accuracy and release re-qualification, not a defect fix.

## Out of scope

- Any change to Δt, the integrator or thresholds.
- Re-running Milestone 3 or EXP-047 confirmatory trials.
- Records longer than 2³² steps (no workload produces them).

## Decision

**If R1, R2 and B1–B4 pass:** propose the fix for adoption in a decision that cites EXP-048 and this experiment, with ADR-009 cross-referenced.

**If any fails:** EXP-048 stays open, and W-H (an explicit refusal) is the fallback recommendation.

## Prior observations disclosed

The author ran EXP-047 Stage 0 W and wrote EXP-048. Nothing else about the fixed kernel has been measured.
