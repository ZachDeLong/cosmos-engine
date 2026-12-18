# Phase 2A ring viewer benchmark

commit `9b3eb9d0a240d4c0fb9b9340285cc112065d6734` (dirty) · NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47) · surface 1920×1080 · AutoNoVsync · 1000000 tracers · HUD visible

| Scenario | Run | Speed target (periods/s) | Achieved | FPS | p50 ms | p95 ms | p99 ms | Max ms | Steps | GPU physics ms/step | GPU render ms | Limited frames |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| interactive | 1 | 1 | 1.00 | 732 | 1.22 | 2.57 | 3.43 | 4.76 | 784 | 0.4168 | 1.113 | 0 |
| interactive | 2 | 1 | 1.00 | 785 | 1.18 | 2.32 | 3.11 | 4.24 | 785 | 0.4101 | 1.068 | 0 |
| interactive | 3 | 1 | 1.00 | 821 | 1.16 | 2.06 | 2.89 | 3.71 | 785 | 0.4070 | 1.041 | 0 |
| stress | 1 | 100 | 99.99 | 559 | 1.62 | 3.27 | 3.51 | 4.10 | 78453 | 0.1768 | 1.004 | 0 |
| stress | 2 | 100 | 100.01 | 550 | 1.66 | 3.33 | 3.58 | 4.35 | 78464 | 0.1789 | 1.049 | 0 |
| stress | 3 | 100 | 100.00 | 556 | 1.70 | 3.28 | 3.56 | 4.11 | 78453 | 0.1783 | 1.042 | 0 |

After the benchmark: 0 Newton failures, 0 non-finite tracers, 0 tracers flagged for encounters.

- Frame time is host wall time between successive redraws (includes physics dispatch, rendering, HUD and present).
- Present mode AutoNoVsync, so frame time measures capacity rather than the display refresh.
- GPU physics and render times are sampled without blocking (CubeCL timestamp windows; wgpu pass timestamps).
- Diagnostics are reduced on the GPU and read back as 32 bytes once per second; that read is included in frame times.
- Camera orbits at 0.15 rad/s throughout.
