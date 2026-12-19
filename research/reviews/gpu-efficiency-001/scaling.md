# Scaling to 10⁷ and 10⁸ tracers

All figures are [D]: arithmetic in [model.rs](model.rs) from measured per-step and per-dispatch costs. None of them has been run. The hardware is the 16 GB RTX 5060 Ti in this machine.

## Time

| N | Device ms per moon period | Max periods/s | 8000-period run | Single-step dispatch, 160 B / 56 B | Sprite render (linear) |
|---|---:|---:|---:|---:|---:|
| 10⁶ | 1.51 | 664 | 12 s | 0.36 / 0.12 ms | 0.83 ms [M] |
| 10⁷ | 15.1 | 66 | 2.0 min | 3.6 / 1.25 ms | ~8 ms |
| 10⁸ | 151 | 6.6 | 20 min | 36 / 12.5 ms | ~83 ms |

- **Science runs are affordable at 10⁸.** A full registered lanes suite (12 runs, 259 s at 10⁶) would take about 7 hours at 10⁸ on the current kernel. With half the steps ([R-2](roadmap.md#r-2)) and a 1.3× leaner kernel ([R-6](roadmap.md#r-6)), it would take about 2.7 hours. The CPU f64 reference subsets do not scale with N and stay small.
- **Interactive use at 10⁸ needs histogram display.** One moon period per second costs 15% of the GPU for physics, but sprites alone cost about 83 ms per frame. At 10⁷ both still fit in one 60 Hz frame, though sprites take half of it.
- **Statistics.** Poisson noise per 0.001 bin at the 3:2 lane falls from 1.66% at 10⁶ to 0.52% at 10⁷ and 0.17% at 10⁸. Stratified labels ([R-1](roadmap.md#r-1)) may reach the lower levels for distribution observables without the extra tracers.

## Memory

| Layout | B per tracer | 10⁶ | 10⁷ | 10⁸ | Largest buffer at 10⁸ |
|---|---:|---:|---:|---:|---|
| Current (state 16, params 16, clock 8, diag 32, emin 4, out_pos 16, out_vel 16) | 108 | 0.11 GB | 1.08 GB | 10.8 GB | `diag` 3.2 GB, **over the 2 GiB binding limit** |
| Lean (diagnostics in registers, 8 B drawable) | 48 | 0.05 | 0.48 | 4.8 | 1.6 GB, ok |
| Minimal (histogram display, no drawable) | 40 | 0.04 | 0.40 | 4.0 | 1.6 GB, ok |

Add a histogram of about 4096 × 2048 × 3 × u32 (about 100 MB) if used, plus the CubeCL pool slack, which was not measured.

## Hard limits found in code

| Limit | Where | First breaks at | Fix | Science risk |
|---|---|---|---|---|
| 65535 workgroups per dispatch dimension | `CubeCount::Static(n.div_ceil(128), 1, 1)` in `wh.rs` and `ring.rs`. wgpu-hal takes the minimum of Vulkan's x, y and z limits, and NVIDIA's y and z are 65535 | **8,388,480 tracers** (10⁷ fails) | Dispatch a 2-D grid. CubeCL's `ABSOLUTE_POS` already linearises over x, y and z, and the kernels guard `i < n`, so this is a host-only change | None. Results are bit-identical |
| 2 GiB storage binding | `diag` (32 B per tracer), `summary()` record buffer (32 B per tracer) | 67 M tracers | Remove per-tracer diag ([R-4](roadmap.md#r-4)) and fuse the record pass into the reduction. Alternatively split buffers | None if diagnostics semantics are preserved |
| Transient N × 32 B per `summary()` call | `ring.rs` | Memory spike of 3.2 GB at 10⁸ | Fuse into the reduction | None |
| u32 index arithmetic `i * 8` | kernels | 537 M tracers | Not needed below that | – |
| Host scenario generation | `ring_fixture`: Vec3 f64 position and velocity plus ID (about 52 B), plus `polar_init` vectors (about 40 B) | About 9–10 GB host peak at 10⁸ | Generate in chunks and upload in chunks with the same RNG stream, so the initial state stays bit-identical to the CPU path | Hash and bit equality must be checked against the unchunked path |
| Full-state readback for lanes analysis | `read_outputs`, 32 B per tracer per snapshot | 3.2 GB and about 0.25 s PCIe plus about 10 s single-thread CPU `elements()` per snapshot at 10⁸ | GPU histogram ([R-3](roadmap.md#r-3)). Read back only declared subsets | GPU bin assignment must match CPU bin rules |
| Sprite rendering | `ring_vs`/`ring_fs`, 6 vertices per tracer | About 8 ms at 10⁷ | Histogram display and LOD sprites | Display only |

## What stays constant

The per-tracer physics is independent of N: tracers are massless and do not interact (ASM-002). So the f32 accuracy at 10⁸ is the accuracy at 10⁶, and the scaling above is purely a resource question. **This stops being true the moment any collective physics (ADR-019) is introduced.** Direct summation at 32% of peak costs 2.6 s per force evaluation at 10⁶. Self-gravity at these N needs a particle-mesh, tree or FMM method, or a local shearing patch of about 10⁵ particles (26 ms per evaluation direct). That is a new architecture decision, not an optimisation of this one.
