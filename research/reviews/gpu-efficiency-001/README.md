# GPU efficiency review 001

**Status:** uncommitted, for architectural review · **Date:** 2026-12-18 · **Reviewer:** Claude Opus 5.5 (`claude-opus-5-5`) in Claude Code, at the request of the project owner.

**Disclosure.** This is an *informed* review in the sense of [FRONTIER_REVIEW.md](../../../docs/FRONTIER_REVIEW.md). Before proposing anything I read the incumbent code, the catalog and the measured results, so it is not a Stage 1 independent proposal.

**Constraints.**

- No GPU workload or benchmark was run. Another agent is collecting EXP-032 precision measurements.
- The only machine queries were one read-only `nvidia-smi` call and the compilation and run of the arithmetic in [model.rs](model.rs).
- No production code, registry, catalog or existing document was changed.
- Uncommitted EXP-032 files were read only to avoid duplicating them.

**Revision note.** Code references are to `d24b69f`. EXP-032's producer was committed as `9bea721` during this review. In that commit `wh_polar` is unchanged, and `RingSim` gains optional candidate kernels with extra per-tracer `aux`, `offs` and `trig` buffers. If a candidate is adopted, those buffers add per-dispatch traffic that the [R-4](roadmap.md#r-4) model should include.

## Objective

Maximise scientifically validated physical detail per unit of GPU computation, bandwidth and energy on the RTX 5060 Ti (16 GB), keeping the portable Rust/CubeCL/wgpu path.

## Files

| File | Content |
|---|---|
| [evidence.md](evidence.md) | Hardware ceilings, decomposition of the committed measurements, roofline, regimes |
| [findings.md](findings.md) | The eight investigation areas, each claim labelled measured or hypothesis |
| [scaling.md](scaling.md) | 10⁶ → 10⁷ → 10⁸: time, memory, hard limits in code |
| [roadmap.md](roadmap.md) | Prioritised changes with estimated gains, complexity, science risks and falsifiable benchmarks |
| [sources.md](sources.md) | Repository evidence, dependency sources, documentation, literature, what was not verified |
| [model.rs](model.rs) and [model-output.txt](model-output.txt) | The standalone arithmetic behind every derived number. `rustc -O --edition 2021 model.rs` |

## What the existing measurements already establish

These come from committed data, re-derived here.

1. **Batch integration is compute bound and has no meaningful overhead.** The lanes suite runs at 38.4 ps per tracer-step from *wall* time, against 37.8 ps from Phase 1 device timestamps. Cost is linear in steps across 16, 32 and 64 steps per inner orbit. Launch, upload, sync and snapshot costs are under about 2%.
2. **About 87% of a moon step is drift.** Controls skip the kick force and encounter test and run 13% faster than moon runs.
3. **Single-step dispatches are memory bound.** Each dispatch moves 160 B per tracer, and 72 B of that is diagnostics. A simple model (0.357 ms DRAM + 0.044 ms compute at 10⁶) reproduces the measured 0.40 ms.
4. **The interactive viewer is render bound.** 0.83 ms of render against about 0.016 ms of average physics per frame, at about 960 fps uncapped.

## Main hypotheses (to be tested, see [B-0](roadmap.md#b-0))

- The batch step uses roughly 55–66% of instruction-issue capacity and 35–42% of MUFU capacity. Instruction count, not memory, is the limiter, and the ceiling for the *current algorithm* is about 1.5–1.8×.
- The larger gains are in doing less work per validated answer:
  - **Fewer steps.** The measured dt² error is the O(ε dt²) splitting term, which correctors and modified kernels remove ([R-2](roadmap.md#r-2)).
  - **Fewer tracers per observable**, through stratified labels ([R-1](roadmap.md#r-1)).
  - **Fewer pixels and bytes per displayed or analysed tracer**, through a GPU polar histogram ([R-3](roadmap.md#r-3)).

## Prioritised roadmap (detail and benchmarks in [roadmap.md](roadmap.md))

| ID | Change | Estimated gain | Complexity | Science risk |
|---|---|---|---|---|
| B-0 | Profiler capture, clock and power logging | Prerequisite | S | None |
| R-1 | Randomised stratified initial labels | 3–30× lower bin variance (regular regions), 1–3× at lane centres | S–M | Medium |
| R-2 | Correctors plus modified kernel, then fewer steps | 1.5–2.7× per simulated period | M–L | Medium |
| R-3 | GPU polar histogram for display and observables | Render 0.83 → ~0.1–0.3 ms at 10⁶. Required for interactive 10⁸ | M | Low–medium |
| R-4 | Diagnostics in registers, no `out_vel`, fused reduction | Single-step dispatch 0.40 → 0.17–0.20 ms | S–M | Low |
| R-5 | Present at display rate, report J per period | 3–10× less energy interactively | S | None |
| R-6 | Drift instruction elimination, unchecked launch (after EXP-032) | 1.3–1.7× per step | M | Low–medium |
| R-7 | 2-D dispatch, no buffers over 2 GiB, chunked init | Makes 10⁷ and 10⁸ possible | S | None |
| R-8 | Portable transcendentals, NaN by bits, reassociation tests | Accuracy portability | M | Reduces risk |

## Defects and limits found in passing

These are not optimisations. They should be triaged independently.

- **10⁷ tracers cannot be dispatched today.** `CubeCount::Static(n/128, 1, 1)` exceeds wgpu's 65535-per-dimension limit above 8,388,480 tracers. The fix is host-only, because CubeCL's `ABSOLUTE_POS` already linearises 2-D grids.
- **At 10⁸, `diag` (3.2 GB) and each `summary()` call's transient record buffer (3.2 GB) exceed wgpu's 2 GiB storage-binding cap.**
- **The no-moon controls skip the kick arithmetic** (`gm > 0` branch). They do not control for rounding in that path. A zero-mass control that still evaluates the force would.
- **Portability.** WGSL guarantees `sin` and `cos` only to 2⁻¹¹ absolute error. It allows reassociation, which can cancel compensated sums, and a finite-math assumption, under which `x == x` NaN tests may fold. The validated f32 accuracy is currently a property of NVIDIA's hardware (ADR-022).
- **[S] float→int32 conversion is 1/64 rate on this GPU** (cc 12.0), the same as f64. Costs of EXP-032 candidates that convert every step should be measured.

## Suggested next decisions for the maintainers

1. Run [B-0](roadmap.md#b-0) once EXP-032 data collection finishes. It decides between the MUFU and issue hypotheses in a single capture.
2. Pre-register [R-2](roadmap.md#r-2) Stage 1 and [R-1](roadmap.md#r-1). Both can run on the CPU reference or as short GPU runs without touching the production kernel.
3. Take [R-7](roadmap.md#r-7) and [R-4](roadmap.md#r-4) as ordinary engineering, with bitwise-equality checks, before any 10⁷ experiment.
4. Assign EXP and ADR IDs for any adopted item, and run `cargo research impact` on EXP-013 (R-1), ADR-007 (R-2), ADR-011 (R-3) and ADR-022 (R-8).
