# EXP-050 addendum 1 results: the visible limit notification

Status: complete, 2026-12-20. Governed by [addendum 1](phase-wrap-guard-addendum-1.md), registered at `3c6a957` before any code, with [its deviation log](phase-wrap-guard-addendum-1-deviations.md). Evidence is in `research/archive/EXP-050/run2-addendum1/`.

## Decision

**The corrected guard meets every criterion of EXP-050.** The limit notification is visible, complete and readable in every required case.

- **Run 1's failed verdict stands.** [The original results](phase-wrap-guard-results.md), run 1's evidence, the protocol and the original deviation log are unchanged. This is a separate result for a corrected viewer.
- **Nothing is adopted.** ADR-035 is a [draft proposal](phase-wrap-guard-adr-035-draft.md), outside the decision register. EXP-048's record is unchanged until review. Nothing is merged or pushed.

## What changed

Implementation `e00141e`:
- **Notice.** `cosmos-viewer` draws it in its own foreground layer at the bottom centre, outside every panel. It is wrapped at 620 points or less, shown even with the HUD hidden, and kept until the run is replaced.
- **Text.** It names only the actions that session has. The telemetry panel no longer shows the long message.
- **Nothing else in production code changed.** The diff from run 1 touches only `hud.rs`, `main.rs` and `sim.rs` in the viewer, one new test file, scripts and documents.

## Runs

| Run | Commit | Stages | GPU time |
|---|---|---|---|
| Addendum run | `e00141e` | Everything in §3 of the addendum | 53 min |
| Exclusion-stage rerun (A1) | `bb04122`, same binaries | Production exclusion | None |

With run 1's 65.5 min, 118.5 of the 210 min ceiling is used.

**Harness failure A1.** The new hide-flag scan looked for the whole flag text, which the compiler does not store for a flag that is only compared. Its control could therefore not fire, and the exclusion stage had no result. The deviation was logged and committed first. The scan was then fixed, and the whole stage was rerun once on the run's own binaries. The first output is kept in `exclusion-first/`.

## Rerun criteria: all pass

| Criterion | Result |
|---|---|
| Production exclusion | Feature probes, the three-marker scan and the hide-flag scan are clean for the release build, and every control fires. The release viewer rejects `--validation-hide-limit-notice` as unknown; the validation viewer accepts it. |
| K1 | All 49 kernel items are byte-identical to `c29f913`. KN fires in `wh_polar` only. |
| G2, complete | Items 1–6 pass at 10k and 1M. All 24 reopen processes and the headless `seek-verify` match the live digests, in all five seek modes. |
| V, visibility | V1, V2 and V3 pass (below) |
| B3, P2 replays | 3 of 3 stress300 trials match their live digests |
| P2 | No cell escalated (below) |
| Supplementary: standalone D | Passes. Skip-draw alone refuses a valid prefix that passes L, an end at 2³² and a u64 overflow, with nothing changed, and then runs to exactly L. This closes the gap disclosed in run 1, without a production change. |

### V · Visibility

| Images | V1, pixel check | V2, opened and read |
|---|---|---|
| 8 required: 1600×960 and 1280×720 × 10k and 1M × recorded and unrecorded | 8 accepted | 8 pass |
| 2 worst-case: inspection panel open, moon edited at the limit | 2 accepted | 2 pass |
| 2 from complete G2 (default window) | 2 accepted | 2 pass |
| 2 hidden controls | 2 rejected | No notice visible, as intended |
| Run 1's 2 failed screenshots | 2 rejected | Already judged in run 1 |

- **V2.** Every image was opened in full by the agent that made the change; no person has inspected them yet. `g2/visual-inspection.json` holds each SHA-256, what was seen, the notice's text as read and the verdict. The check withholds a verdict without it.
- **What the images show.** The title and the whole body are readable, inside the window and not covered by any panel. The text matches the session: *Save* is enabled in recorded runs and greyed out in unrecorded ones. The telemetry panel keeps its ordinary width.
- **V3.** Headless layout tests pass at both sizes, including with the HUD hidden and with the error line empty.
- **Observation.** At 1280×720 the notice covers part of the "4:3 resonance" label in the 3D scene. That is not a panel, so it does not affect the criterion.

### P2 · Viewer cost

Medians of 3 trials, corrected build against `c29f913`:

| Cell | Frame p95 (ms) | Rate |
|---|---|---|
| 10k seek | 3.151 vs 3.199 | 8,514 vs 8,645 seeks/s |
| 1M live | 3.146 vs 3.133 | 1.000 vs 0.999 periods/s |
| 1M stress300 | 4.804 vs 4.846 | 300.0 vs 300.0 periods/s |
| 1M seek-long | 27.60 vs 27.63 | 424.1 vs 424.8 seeks/s |
| 1M seek-compare2 | 3.273 vs 3.275 | 149.2 vs 148.5 seeks/s |

Both builds were somewhat slower than in run 1 (1M stress300: 4.8 ms against 3.8 ms). The shift is the same in the unchanged comparator binary, so it comes from the machine's state, not the change. P2 compares only within a run.

## Carried from run 1

The carry gate held before the GPU was claimed, so K2, K2-refusal, G1, GN, B1, B2, B3's record part, B4 and P1 are carried, all passing:
- no change under `crates/` outside the viewer's source and the new test file, nor to any Cargo, toolchain or measurement-script file;
- `cosmos-bench` does not depend on the viewer, and its release binary has run 1's SHA-256 (`39a92c29…`), as does the comparator viewer;
- the same Rust toolchain, GPU and driver.

These results were not measured again.

## Limitations and disclosures

- Run 1's limitations still apply: one GPU, driver and CubeCL version. The real L is reached by ring placement and a counting backend, and the viewer's behaviour is shown at a reduced limit through the same guard code.
- P2 never reaches the limit, so it does not time frames with the notice showing. The captures show about 360 fps with it.
- The notice at the *real* limit was not captured. The V3 layout test uses the real limit's ten-digit step number.
- Development runs came before the registered run: unit tests, clippy, four captures at a limit of 3,001, and a trial of the pixel check. None is evidence.

## For review

1. Accept this result for the corrected guard, with run 1's failure kept on record.
2. Decide on ADR-035 from the draft, and with it whether EXP-048 becomes *mitigated, guarded at L*. Merging and pushing need separate approval.
