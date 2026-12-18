# Phase 2A ring viewer benchmark

commit `9b3eb9d0a240d4c0fb9b9340285cc112065d6734` (dirty) · NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47) · surface 1920×1080 · AutoNoVsync · 1000000 tracers · HUD visible

| Scenario | Run | Speed target (periods/s) | Achieved | FPS | p50 ms | p95 ms | p99 ms | Max ms | Steps | GPU physics ms/step | GPU render ms | Limited frames |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| interactive | 1 | 1 | 1.00 | 841 | 1.13 | 1.99 | 2.84 | 6.19 | 784 | 0.4485 | 0.835 | 0 |
| interactive | 2 | 1 | 1.00 | 886 | 1.08 | 1.85 | 2.54 | 3.18 | 785 | 0.4493 | 0.835 | 0 |
| interactive | 3 | 1 | 1.00 | 893 | 1.06 | 1.81 | 2.55 | 3.34 | 784 | 0.4495 | 0.835 | 0 |
| stress | 1 | 100 | 100.00 | 568 | 1.62 | 3.12 | 3.34 | 3.99 | 78461 | 0.1504 | 0.838 | 0 |
| stress | 2 | 100 | 99.99 | 569 | 1.59 | 3.12 | 3.33 | 4.10 | 78450 | 0.1497 | 0.838 | 0 |
| stress | 3 | 100 | 100.00 | 566 | 1.60 | 3.13 | 3.36 | 3.90 | 78461 | 0.1503 | 0.844 | 0 |

After the benchmark: 0 Newton failures, 0 non-finite tracers, 0 tracers flagged for encounters.

- Frame time is host wall time between successive redraws (includes physics dispatch, rendering, HUD and present).
- Present mode AutoNoVsync, so frame time measures capacity rather than the display refresh.
- GPU physics and render times are sampled without blocking (CubeCL timestamp windows; wgpu pass timestamps).
- Diagnostics are reduced on the GPU and read back as 32 bytes once per second; that read is included in frame times.
- Camera orbits at 0.15 rad/s throughout.
