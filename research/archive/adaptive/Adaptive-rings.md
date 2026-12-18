# Cosmos Engine | Adaptive ring reconstruction

17 December 2026 • Independent Rust experiment • Windows CPU

**Decision.** Keep two-dimensional refinement as a candidate for the ring demo. Preserve the direct GPU path. The next engineering test should cap how much work a refinement can demand in one frame.

## How long does each grid stay under the error target?

The first failure is the first whole moon orbit at which the 99th percentile of position error divided by initial radius reaches 0.1%. Each entry shows the initial run and then a repeat with new probes and validation locations.

| Policy | Lighter moon, 100 orbits | Heavier moon, 30 orbits |
|---|---:|---:|
| Original fixed 129 × 64 | 19 / 19 | 10 / 9 |
| Adaptive, up to 1,025 × 64 | 94 / 86 | 15 / 11 |
| Adaptive, up to 513 × 128 | 59 / 59 | 28 / 29 |
| Adaptive, up to 1,025 × 128 | Passed both | Passed both |
| Fixed 1,025 × 128 | Passed both | Passed both |

At similar maximum node counts, finer radial sampling lasted longer for the lighter moon. More angular samples helped the heavier moon. The successful configuration also allowed twice as many nodes, so the improvement cannot be credited entirely to direction. These are exploratory results. The second configuration was chosen after seeing the radial failures.

## Cost of the successful adaptive configuration

| Scenario | Peak p99 | Worst individual error | Final trajectories including probes | Work saved vs dense fixed | Largest single-orbit work multiplier |
|---|---:|---:|---:|---:|---:|
| Light | 0.0826% | 0.675% | 71,232 | 45.7% | 17.23× |
| Light repeat | 0.0763% | 0.635% | 69,184 | 47.3% | 8.52× |
| Heavy | 0.0630% | 0.646% | 64,128 | 51.1% | 8.74× |
| Heavy repeat | 0.0779% | 0.742% | 61,056 | 53.5% | 5.56× |

The dense control advances 131,200 trajectories. Work counts trajectory-orbits including full replay of new nodes and the 512 probes. It excludes offline validation, reconstruction, selection, transfers and rendering. The experiment precomputed candidate trajectories and simulated the decisions and work charges. These percentages are modeled integration savings relative to that specific dense control. No GPU timing or real-time speedup was measured.

At light orbit 49 the active set grew from 31,104 to 41,408. The 10,304 additions needed 48 earlier orbits each, adding 494,592 trajectory-orbits of replay. That makes 536,000 units in one interval against a steady 31,104 without refinement. Retaining every activated trajectory means cumulative integration work equals final count times elapsed orbits. Starting sparse alone saves no total integration work if the same final grid is eventually required everywhere.

## How the test works

- Normalized planet mass and planet–moon distance are one. Moon masses are 0.00001 and 0.0001. Massless, coplanar test particles begin on circular paths at radii 0.55–0.85. The moon follows a prescribed circular relative orbit. The planet-centered equations include indirect acceleration.
- Standalone Rust f64 integration uses a symmetric sixth-order composition of drift–kick–drift and 384 steps per moon period. Repeating 256 audit trajectories at 768 steps gave a peak normalized difference below 0.002% across both seeds and scenarios. This checks convergence on a subset. The main trajectory and audit solvers use the same numerical method.
- Store displacement from an unperturbed circular orbit in its rotating radial and tangential basis. Interpolate those components in initial radius and angle via a 4 × 4 cubic stencil with periodic angle. Each of 16 radial bands has 32 stratified probes. If any probe reaches 0.075% position error, refine its band and recheck up to the cap. This uses a local maximum rather than the earlier global p99 alarm. Probes inform decisions. The separate 8,192 area-uniform audit trajectories never do.
- Radial-only levels 0–3 use 129, 257, 513 and 1,025 radii and 64 angles. Two-dimensional refinement uses levels 0, 1, 4, 5, 6. Levels 4–6 use 257, 513 and 1,025 radii with 128 angles. Count shared rows and stencil margins once. Each step can only increase resolution.
- The successful policy also stayed below the proposed 2% RMS error relative to the moon-induced displacement at every checkpoint. Some bands exhausted their refinement allowance with warnings still active. The p99 result cannot guarantee local accuracy. The tests cover positions at whole periods. Density features, velocities, sub-orbit failures, band seams, edits, encounters and self-gravity remain unverified.

## Next test for Opus

Complete Phase 0B shared-buffer feasibility, then compare direct leapfrog and Kepler drift on a ten-moon-period fixture. Keep an equally accurate direct path for speed comparison. For adaptive mode, limit replay per frame, retain the last validated state when behind, and measure late frames, warnings and unresolved area. Include a new moon mass and an unscheduled edit before tuning further.

## Reproduce

Extract the companion ZIP. With Rust and PowerShell, run ./reproduce.ps1 -Smoke for one orbit or ./reproduce.ps1 for both full cases. The script creates a fresh run directory. The four CSV files record all nine policies. Fractional columns are unitless. Multiply by 100 for percentages. The final column encodes levels from the innermost band outward. The generator variants differ by a half angular step or a different seed. Runs used rustc 1.100.1. Last-digit differences across toolchains are possible.
