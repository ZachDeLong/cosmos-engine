# Phase 2A ring viewer benchmark

commit `5c3b8954358db60037a4be7c0d6ffaf8dec13889` · NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47) · surface 1920×1080 · AutoNoVsync · 1000000 tracers · HUD visible

| Scenario | Run | Speed target (periods/s) | Achieved | FPS | p50 ms | p95 ms | p99 ms | Max ms | Steps | GPU physics ms/step | GPU render ms | Limited frames |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| interactive | 1 | 1 | 1.00 | 961 | 0.97 | 1.41 | 2.32 | 4.64 | 784 | 0.3999 | 0.832 | 0 |
| interactive | 2 | 1 | 0.97 | 961 | 0.92 | 1.56 | 2.24 | 859.06 | 761 | 0.3960 | 0.834 | 0 |
| interactive | 3 | 1 | 1.00 | 996 | 0.91 | 1.59 | 2.26 | 3.73 | 785 | 0.3999 | 0.834 | 0 |
| stress | 1 | 100 | 100.00 | 700 | 1.40 | 2.39 | 2.64 | 5.13 | 78455 | 0.1339 | 0.838 | 0 |
| stress | 2 | 100 | 100.00 | 663 | 1.41 | 2.66 | 3.03 | 3.99 | 78457 | 0.1335 | 0.838 | 0 |
| stress | 3 | 100 | 99.99 | 682 | 1.44 | 2.55 | 3.00 | 4.16 | 78450 | 0.1363 | 0.838 | 0 |

After the benchmark: 0 Newton failures, 0 non-finite tracers, 0 tracers flagged for encounters.

- Frame time is host wall time between successive redraws (includes physics dispatch, rendering, HUD and present).
- Present mode AutoNoVsync, so frame time measures capacity rather than the display refresh.
- GPU physics and render times are sampled without blocking (CubeCL timestamp windows; wgpu pass timestamps).
- Diagnostics are reduced on the GPU and read back as 32 bytes once per second; that read is included in frame times.
- Camera orbits at 0.15 rad/s throughout.
