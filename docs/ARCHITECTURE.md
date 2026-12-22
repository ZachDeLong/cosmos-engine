# Architecture at the ring milestone

[Plan](PLAN.md) · [Decision index](../research/CATALOG.md#architecture-decisions) · [Validation](SCIENTIFIC_REQUIREMENTS.md)

| Owner | Responsibility | Decision |
|---|---|---|
| cosmos-core | Typed massive and tracer states, explicit units and softening, seeded fixtures and hashes | [ADR-003](../research/CATALOG.md#adr-003) |
| cosmos-reference | CPU f64 analytic and numerical checks, direct forces, integrators, diagnostics and comparisons | [ADR-007](../research/CATALOG.md#adr-007) |
| cosmos-gpu | Shared wgpu device, CubeCL compute, resident polar tracer state, compact diagnostics and drawing access | [ADR-005](../research/CATALOG.md#adr-005), [ADR-009](../research/CATALOG.md#adr-009) |
| shaders/cosmos-draw, shaders/cosmos-patch | Rust-GPU draw shaders built separately to committed SPIR-V | [ADR-002](../research/CATALOG.md#adr-002) |
| cosmos-viewer | Presentation, camera, controls and scheduling at fixed physics ticks | [ADR-010](../research/CATALOG.md#adr-010) |
| cosmos-bench | Reproducible reference, device and long-horizon benchmark suites | [ADR-012](../research/CATALOG.md#adr-012) |
| research/tool | Standalone Cargo alias for records, evidence checks, validation and isolated repeats | [ADR-023](../research/CATALOG.md#adr-023) |

## One update

1. The CPU supplies the massive system and source ephemeris. A scheduled edit ends the old batch, preserves instantaneous positions and velocities and starts a new epoch.
2. The GPU advances the tracer array in the planet frame. The kick includes indirect acceleration. A wrapping turn counter carries the circular motion. Deviations use local f32 coordinates. Batching must preserve the clock and zero steps must apply no kick.
3. Draw shaders pull positions from the compute storage allocation with its actual byte offset. Presentation may interpolate. The camera never advances the physics.
4. During interaction read only compact diagnostics. Explicit tests read back samples or full state. A measured allocation path and a pixel match leave independent driver capture open.

## Boundaries under review

The [original long run](validation/ring-lanes.md) supports the locations of three resonances. A6 and A8 failed. [E1](validation/ring-lanes/e1-results.md) found one bin of disagreement at the late 3:2 center and a larger change in depth. The [precision study](validation/fp32-precision.md) traced the f32 error to the Kepler drift. Its candidate `X-D+X-E` (`wh_x`, opt-in) passed every GPU-side clause on two seeds at 1.34× device time, but the pre-registered rule keeps the frozen `wh_polar` as default ([ADR-024](../research/CATALOG.md#adr-024)). A candidate can be useful while a science gate remains failed.

[ADR-030](../decisions/ADR-030.json) closes adaptive reconstruction for the first milestone. Every tracer advances directly. This is a one-way planet and moon model. Mutual gravity requires synchronized coupling, and collisions require explicit conservation accounting.

[Review 001](validation/architecture-review-001.md) recommends a versioned run record and frame-independent replay as the next delivery. [ADR-031](../decisions/ADR-031.json) is provisional. Keep the current production solver and [encounter limits](encounter-status.md) in place while following the [delivery plan](RING-MILESTONES.md).
