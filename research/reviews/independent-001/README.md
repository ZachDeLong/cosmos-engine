# Independent review 001

Architectural review of Cosmos Engine following [docs/FRONTIER_REVIEW.md](../../../docs/FRONTIER_REVIEW.md). Written uncommitted for review; committed later at Zach's instruction (be28617). Nothing outside this directory was modified.

| | |
|---|---|
| Date | 2026-12-18 |
| Reviewer | Claude Fable 5.2 (`claude-fable-5-2`), Claude Code desktop session |
| Status | **Informed (light).** See below. |
| Tools | File read, web search through three Sonnet subagents (literature verification only, no repository access), Rust toolchain 1.100.1 on CPU. |
| Not used | GPU. No GPU workload was run because another agent was benchmarking. |
| Repository state | `main` at `d24b69f` with uncommitted GPU-crate changes by another agent. |

## Files

1. [stage1-blind-design.md](stage1-blind-design.md) — four architectures, costs, predictions, falsifiers. Frozen before Stage 2; hash below.
2. [stage2-challenge.md](stage2-challenge.md) — incumbent examined, predictions scored, overlooked assumptions.
3. [stage3-roadmap.md](stage3-roadmap.md) — ranked research roadmap.
4. [sources.md](sources.md) — literature with verification status.
5. [probe/PROBE.md](probe/PROBE.md) — one exploratory CPU probe: declaration, two runs, scoring. Source in `probe/src/main.rs`, raw output in `probe/run-*.txt`. Standalone crate, not a workspace member; `probe/target/` is ignored.

## Headline

- The incumbent already contains or has pre-registered the per-particle design I would have built (ADR-009, EXP-032 candidate X-E). No integrator change is recommended for the first challenge.
- The adaptive-reconstruction line (EXP-018 to EXP-027) failed for two separable reasons. A change of variables fixes one of them (the non-resonant bulk, 20–44× lower error on the same grid through 400 periods in the probe). Nothing linear fixes the other (resonance bands).
- Pure semi-analytic propagation, which I proposed in Stage 1, failed its own test.
- Top of the roadmap: an independent reference to 8000 periods, an output symplectic corrector, and a pre-registered region-split reconstruction experiment.

A sibling review, `research/reviews/gpu-efficiency-001/`, was written by another session on the same day. I did not read it. The project note says it also recommends stratified labels and correctors, so items 2 and 4 of this roadmap were reached twice independently.

## What the reviewer saw

Stage 1 was written after reading only `docs/FRONTIER_REVIEW.md`, `docs/VISION.md` and `docs/SCIENTIFIC_REQUIREMENTS.md` (without following its links).

The session harness also injected material I did not ask for, before Stage 1. It makes this review *informed* under the protocol:

- Three handoff-log lines stating that the incumbent runs 1M GPU-resident polar Wisdom–Holman tracers at about 960 fps (about 680 fps at 100 periods/s), that lanes were attributed to the 2:1, 3:2 and 4:3 resonances, that GPU f32 fails A6 and A8 with a few-percent amplitude error by 8000 periods, and that an FP32 precision experiment (EXP-032) and ADR-013 exist.
- A git status listing the file names `ring.rs`, `wh_x.rs`, `math64.rs` and `lab.rs` in the GPU crate.
- The project `AGENTS.md`, which names the research catalog and tooling but no results.

The requirements brief itself discloses that A8 has separate GPU and CPU bounds and that an "exploratory reconstruction" exists.

Effect on independence: Stage 1 prediction 1 (f32 fails A8/A6) and prediction 5 (which resonances) are not independent. Predictions 2–4 and all three architectures' cost and error estimates are.

## Stage 1 freeze

SHA-256 of `stage1-blind-design.md` at the moment Stage 2 began is recorded in [stage2-challenge.md](stage2-challenge.md). Later corrections are logged there and the Stage 1 file is left as written.

## Continuations

| Study | Outcome |
|---|---|
| [region-split/](region-split/README.md) | First-order forced/free reconstruction with direct integration in resonance bands. Works for a static cold ring; 30 % of tracers still integrated at moon mass 10⁻⁵. |
| [periodic-orbit/](periodic-orbit/README.md) | Nonlinear periodic-orbit tables with Floquet neighbourhoods. 12 % integrated at 10⁻⁵, but fails the pre-registered decision rule on accuracy at higher mass, cost against direct integration, and mass edits. Recommendation: close reconstruction for the first engine milestone. |
