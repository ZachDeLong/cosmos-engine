# EXP-040 · Retrospective clarification: DG-R1's rejected fallback work was not costed

**Retrospective, post hoc, not scored.** Added on 2026-12-19, during EXP-043's producer work, after Codex's architectural review found the defect and it was confirmed in the source. It changes no pre-registered result, threshold or decision of EXP-040. It edits no sealed file. These all stay as sealed:

- `docs/validation/encounter-symmetric-d-protocol.md`;
- `docs/validation/encounter-symmetric-d.md`;
- `docs/validation/encounter-symmetric-d-performance.md`;
- `research/archive/EXP-040/`.

This note does **not estimate** how large the bias is. No measurement of it exists. EXP-043 measures DG-R1's cost with rejected work included, under its own protocol.

## The defect

DG-R1 uses symmetric rejection (`Rule::Consistent { prescreen: 0.01 }`). When the WH trial's estimate is inside 1.01 r_f, `step_dg()` computes the fallback with `fallback_seg()`. It accepts the result only if the fallback's own pair is inside r_f. In the code at EXP-040's revision:

- **A rejected attempt** increments `gl_rejected` only. `flagged_steps` is not incremented, and the WH trial is taken.
- **A failed attempt** (`fallback_seg()` returns `None`) sets `failed` and returns before `flagged_steps` is incremented.

Every EXP-040 cost harness decides which steps are encounter work by the change in `flagged_steps`. So for DG-R1, the work spent computing a fallback that was then rejected was:

- not timed as a flagged step;
- not in the simultaneous-encounter population, unless another scheme's selection put it there;
- not gathered, read back or written back in the end-to-end and frame harnesses.

For D, DG, DG-R2 and DG-F the rules (Trial, Band) never compute a fallback they then reject. Their selections by `flagged_steps` are complete, and their figures are not affected.

## Measurements affected

| EXP-040 measurement | Where reported | How the selection was made | Effect for DG-R1 |
|---|---|---|---|
| P1, single-thread cost per flagged step by closest-approach class | performance report, Part P table (DG-R1 column) | `run_proto_r` times a step only if `flagged_steps` rose | Rejected attempts were run but not timed; per-class medians and maxima omit them |
| P2, simultaneous scaling | performance report, "DG-R1 costs within a few percent of DG" | Copies of the busiest step of the **first** cost scheme's flagged set (`schedule`), re-run by each scheme | DG-R1 ran a set selected by another scheme. Tracers it alone would have attempted (estimate in [r_f, 1.01 r_f)) were not in the population. Its own rejections inside the population were timed |
| P4, end-to-end per base step through the S window | performance report, P4 table (DG-R1 row) | DG-R1's own `schedule` (flagged only) | Rejected attempts, and their gather, readback, upload and scatter, were left out |
| Part E, complete 1080p frame | performance report, "DG-R1 is within about 20% of DG in every configuration" | `s_window_workload` (flagged only) | As P4, per frame |

**Statements affected.** The comparisons "DG-R1 costs within a few percent of DG" (P2) and "DG-R1 is within about 20% of DG in every configuration" (Part E) rest on these selections. They are statements about DG-R1 with its rejected work left out, and they should be read as lower bounds on its work only in the sense that work was omitted. This note gives no size or direction for the timing difference.

## Measurements that remain valid

- **Accuracy, gates and eligibility** (Parts A and B, Layers A and B, S3–S11, RV1, RV2). A rejected attempt leaves the tracer on its WH trial, which is the scheme's actual dynamics. The state evolution scored there is unaffected.
- **Seams (B2) and decision statistics.** These use `flagged_steps` as the record of which decision a step took. For DG-R1 a rejected attempt is a WH decision, so this is the correct meaning.
- **A4 collocation counters.** `gl_solves`, `gl_sweeps` and `gl_substeps` are counted inside `fallback_seg()`, so they include rejected work. `gl_rejected` counted the rejected attempts. A4 itself reported DG and DG-F only.
- **Part C** (certificate observation), **Part D** (bulk accuracy), **P3** (synchronization, independent of the scheme).
- **D, DG, DG-R2 and DG-F cost figures**, for the reason above.
- **The decision.** No DG variant was eligible, and the cost conclusion that uniform symmetric subdivision is about 10⁴× D on deep passes rests on DG and DG-R2.

## Follow-up

**Counting from EXP-043 on.** The producer counts `fallback_attempted`, `fallback_accepted`, `fallback_rejected` and `fallback_failed` separately (commit 78715f4). It adds an attempted-step selector (`hybrid::Select::Attempted`) for P1, P2 and the frame benchmark. EXP-040's selectors are kept unchanged so its runs can be reproduced.

**EXP-043's comparison.** EXP-043's protocol (P-j) predicts that counting rejected work raises DG-R1's P2 cost by at least 5%. That prediction is EXP-043's own and was registered before any measurement. It is not an estimate made here.
