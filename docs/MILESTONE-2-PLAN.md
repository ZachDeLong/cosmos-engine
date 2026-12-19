# Milestone 2 · Implementation plan

Proposed 18 December 2026 · [Milestones](RING-MILESTONES.md#milestone-2--make-the-comparison-visible) · [Replay verification](REPLAY-VERIFY.md) · [ADR-031](../decisions/ADR-031.json)

Milestone 1 passed on both machines (Mac CPU, Windows RTX 5060 Ti GPU; see [the Windows result](REPLAY-VERIFY.md#windows-result--18-december-2026)). A run file now replays faithfully, bit for bit on the same device, at any frame schedule. This plan builds the comparison workflow on top of it: paired runs, a timeline, resonance guides and measured profiles. It changes no solver, kernel, timestep, default or bound, and it makes no new accuracy claim. Any quantitative claim it enables needs its own pre-registered protocol first.

## Design rules

- **Everything is a replay.** A comparison, a seek and a measurement are all derived from a run file plus deterministic rules. No new state is saved and the format stays at version 1 unless a step below says otherwise.
- **Twins come from the record.** The no-moon control is the same fixture with one edit to mass 0 at tick 0 and the same advances. The unedited twin is the same record with every edit removed. Both share tracer labels, the initial hash and every batch boundary with the primary run, so matched ticks are exact by construction. No `ring_fixture(.., false)` population is needed.
- **Measure on the GPU, read back little.** Profiles come from an integer histogram reduced on the GPU (300 bins, 1.2 KB readback) at chosen ticks, never a full-state readback per frame. Integer counts only, per the no-float-atomics rule.
- **Label before showing.** Every displayed number carries its observable, sample, duration, control, comparator and pass, fail or unknown. Edited epochs are exploratory unless a protocol says otherwise.

## Work packages

| # | Package | Where | Depends on | Exit check |
|---|---|---|---|---|
| A | Paired runs | `cosmos-core` (`pair.rs`), `cosmos-bench replay pair` | — | Twin derivation is hand-tested: control = one tick-0 edit to 0 plus identical advances; unedited twin = the same advances, batch boundaries kept, edits removed. States bitwise equal at tick 0. First differing tick reported for the edited case and equals the first edit tick. |
| B | Timeline and seek | `cosmos-core` planner helpers, viewer transport bar | A for the twin rows | Seek to tick K replays from the fixture at the full step budget and lands exactly on a recorded boundary (or stops at the last boundary ≤ K and says so). Digest after seek equals the digest of linear playback to K under three presentation schedules. Edit markers, epoch numbers and the terminal tick shown; no edits accepted while seeking. |
| C | Resonance guides | `cosmos-reference::lanes` (reuse), viewer overlay | — | Guide radii equal `resonance_radius` for the 2:1, 3:2 and 4:3 table bit for bit. State machine tested: shown on the nominal ring at epoch 0; relabelled "nominal mass, prediction from tick 0" after a mass change; hidden while the moon is massless; step-alias radii (`step_alias_radii`) drawn in a separate style and labelled as integrator artefacts. |
| D | Radial profile measurement | `cosmos-gpu` histogram kernel, `cosmos-reference` CPU twin | — | GPU bin counts equal `lanes::radial_counts` on the read-back state exactly, for 512, 100k and 1M tracers and two seeds, at tick 0 and after a recorded edit. Sum of counts plus out-of-range equals N. Cost per sample measured and reported, not claimed. |
| E | Comparison view | viewer | A, B, D | Primary and control profiles on shared axes at the selected tick, with the deficit (`lanes::deficit`) below. Both runs advanced by the same planner batches; the control steps in the same frame or the next. A reviewer can open a file, find its edit on the timeline, replay it and identify the control without reading source. |
| F | Measurement panel and report | viewer inspection panel, `cosmos-bench replay report` | D, E | Panel lists seed, kernel, hardware, timing, unresolved-event count, closest approach since reset (length units; Hill radii only under the existing rule) and model limits. `report` writes JSON with the label fields above for every displayed number. Edited epochs marked exploratory. |

A, C and D are independent and can start together. Mac sessions can own A, C and the CPU side of D (no Vulkan there). The Windows machine owns the D kernel, B, E and F integration and every GPU check.

## Order and demonstrations

1. **A + D first.** Demo: `cosmos-bench replay pair --file edit12.cosmosrp` prints the first differing tick and the radial deficit between primary and control at ticks 150 and 400, from GPU histograms that match the CPU counts exactly.
2. **C next.** Demo: the nominal ring shows the three guides; a mass edit relabels them; Massless hides them.
3. **B + E.** Demo: open a run, scrub to the edit, play forward with the control profile updating beside it.
4. **F last.** Demo: the inspection panel and JSON report label every number; nothing unlabelled appears on screen.

## Checks every package keeps

- `cargo fmt --check`, Clippy with `-D warnings`, workspace tests with `COSMOS_REQUIRE_GPU=1` on Windows.
- `scripts/replay-verify.ps1` still passes in full; extend it rather than adding a parallel script.
- `cargo research validate`, `validate gpu` and `check`. Seal nothing new unless a package produces evidence.
- Frame time with the comparison open is measured at 100k and 1M tracers and reported as a development number only. Release floors stay in milestone 3.

## Out of scope

Solver or default changes, moon dragging, ADR-029 follow-ups, new accuracy or performance claims, a run-file checksum (format version 2) and continuing a loaded run live. Each needs its own decision. A protocol for quantitative lane depth after an edit (held-out seed, held-out schedule, tolerances chosen before opening results) should be drafted alongside package F if the team wants the comparison to carry numbers beyond "exploratory".

## Open questions

- Should the control step in lock-step every frame (double the physics cost) or lag and catch up? Lock-step is simpler and exact; measure the cost at 1M before choosing.
- How far back should seek go before it is too slow? Replaying 10,000 ticks at 1M tracers is roughly 0.35 s of device time at the measured 0.035 ns per tracer-step, so no snapshots are needed for the current run lengths.
- Where an edit splits a batch the unedited twin keeps the split. Is a regrouped twin also wanted? It would differ in the last bits (split11 shows 3e-7) and should be labelled as regrouped.
