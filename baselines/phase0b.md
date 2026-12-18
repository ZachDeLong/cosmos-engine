# Cosmos Engine Phase 0B GPU feasibility

commit `54c115da4c97491faa301d37e42474926c3c32cc` · rustc 1.100.1 (20ddd0171 2026-11-25) · release · NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47) · CPU AMD Ryzen 7 9700X 8-Core Processor

## Shared-buffer draw: PASS

1000 points written by a CubeCL kernel, drawn by Rust-GPU shaders from the same allocation into a 256x256 RGBA8, 1 px points on an 8-px grid. Wrong pixels: 0. Allocation offset 64 (alignment 32), size 16000 bytes. Buffers created by the hand-over: 0. Steady-state host↔device bytes per frame: 0 / 0. Draw SPIR-V FNV-1a `2fc6d494bf980ea2`.

## All-pairs gravity, f32 GPU vs f64 CPU (Plummer, ε = 0.0078125)

| N | Targets checked | Max rel err | p99 | Median | GPU device ms | GPU wall ms | Pairs/s | GFLOP/s (20/pair) | CPU 1-thread ms | Speed-up |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1024 | 1024 | 1.90e-6 | 1.39e-6 | 3.91e-7 | 0.041 | 0.054 | 2.56e10 | 512 | 1.6 | 38× |
| 4096 | 2048 | 3.70e-6 | 2.28e-6 | 7.81e-7 | 0.164 | 0.186 | 1.02e11 | 2041 | 25.2 | 153× |
| 16384 | 2048 | 6.45e-6 | 4.63e-6 | 1.55e-6 | 1.285 | 1.151 | 2.09e11 | 4178 | 398.1 | 310× |
| 65536 | 2048 | 1.26e-5 | 8.46e-6 | 3.03e-6 | 12.384 | 12.784 | 3.47e11 | 6936 | 6657.1 (est.) | 538× |
| 262144 | 2048 | 2.64e-5 | 1.77e-5 | 6.02e-6 | 181.441 | 182.978 | 3.79e11 | 7575 | 106514.8 (est.) | 587× |

- GPU kernel: CubeCL 0.11.4 (Rust) compiled to WGSL by CubeCL, f32, one unit per target, shared-memory tiles.

- Draw shaders: Rust-GPU (spirv-builder 0.11.0) SPIR-V, loaded through naga.

- Errors are |a_gpu − a_cpu| / |a_cpu| against CPU f64 on evenly spaced targets.

- Device time from CubeCL timestamp queries; wall time includes submission and a final sync.

