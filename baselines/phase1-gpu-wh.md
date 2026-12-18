# Phase 1 GPU Wisdom–Holman tracers

commit `274ee3e84e0854740f83181c95601ed40e3476c1` · rustc 1.100.1 (20ddd0171 2026-11-25) · release · NVIDIA GeForce RTX 5060 Ti (Vulkan, driver NVIDIA 621.47)

Gates: position p99 < 0.001 r₀; moon effect RMS < 0.01. ✓/✗ mark the gates against RK4.

## Validation, 1024 tracers

| Seed | Method | Steps/inner orbit | p99 pos vs RK4 | p99 vel vs RK4 | Moon effect vs RK4 | p99 pos vs CPU WH | Moon effect vs CPU WH | No-moon p99 vs Kepler | Newton mean/max/fail | Non-finite | Encounter tracers | Replay |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---|
| 20261217 | cpu-wh-f64 | 8 | 6.91e-4 ✓ | 6.91e-4 | 2.77e-2 ✗ | – | – | 1.26e-12 | – | – | 0 | – |
| 20261217 | gpu-wh-cartesian-f32 | 8 | 1.54e-2 ✗ | 1.54e-2 | 6.79e-2 ✗ | 1.53e-2 | 6.26e-2 | 1.53e-2 | 1.98/2/0 | 0 | 0 | identical |
| 20261217 | gpu-wh-polar-f32 | 8 | 6.91e-4 ✓ | 6.91e-4 | 2.77e-2 ✗ | 7.19e-7 | 1.67e-4 | 6.35e-7 | 1.99/2/0 | 0 | 0 | identical |
| 20261217 | cpu-wh-f64 | 16 | 1.63e-4 ✓ | 1.63e-4 | 6.71e-3 ✓ | – | – | 1.79e-12 | – | – | 0 | – |
| 20261217 | gpu-wh-cartesian-f32 | 16 | 1.99e-2 ✗ | 1.99e-2 | 1.52e-1 ✗ | 1.99e-2 | 1.52e-1 | 1.97e-2 | 1.97/2/0 | 0 | 0 | identical |
| 20261217 | gpu-wh-polar-f32 | 16 | 1.63e-4 ✓ | 1.63e-4 | 6.71e-3 ✓ | 9.13e-7 | 1.73e-4 | 7.37e-7 | 1.98/2/0 | 0 | 0 | identical |
| 20261217 | cpu-wh-f64 | 32 | 4.14e-5 ✓ | 4.15e-5 | 1.71e-3 ✓ | – | – | 2.43e-12 | – | – | 0 | – |
| 20261217 | gpu-wh-cartesian-f32 | 32 | 3.32e-2 ✗ | 3.32e-2 | 2.16e-1 ✗ | 3.32e-2 | 2.16e-1 | 3.24e-2 | 1.96/2/0 | 0 | 0 | identical |
| 20261217 | gpu-wh-polar-f32 | 32 | 4.18e-5 ✓ | 4.19e-5 | 1.71e-3 ✓ | 1.31e-6 | 1.69e-4 | 9.54e-7 | 1.96/2/0 | 0 | 0 | identical |
| 20261217 | cpu-wh-f64 | 64 | 1.05e-5 ✓ | 1.05e-5 | 4.33e-4 ✓ | – | – | 3.22e-12 | – | – | 0 | – |
| 20261217 | gpu-wh-cartesian-f32 | 64 | 3.89e-2 ✗ | 3.89e-2 | 4.29e-1 ✗ | 3.89e-2 | 4.29e-1 | 3.76e-2 | 1.93/2/0 | 0 | 0 | identical |
| 20261217 | gpu-wh-polar-f32 | 64 | 1.12e-5 ✓ | 1.12e-5 | 4.44e-4 ✓ | 2.21e-6 | 1.71e-4 | 1.51e-6 | 1.93/2/0 | 0 | 0 | identical |
| 83001737 | cpu-wh-f64 | 8 | 6.23e-4 ✓ | 6.26e-4 | 2.85e-2 ✗ | – | – | 1.22e-12 | – | – | 0 | – |
| 83001737 | gpu-wh-cartesian-f32 | 8 | 1.58e-2 ✗ | 1.58e-2 | 8.47e-2 ✗ | 1.58e-2 | 7.91e-2 | 1.58e-2 | 1.98/2/0 | 0 | 0 | identical |
| 83001737 | gpu-wh-polar-f32 | 8 | 6.23e-4 ✓ | 6.26e-4 | 2.85e-2 ✗ | 7.48e-7 | 1.96e-4 | 6.33e-7 | 1.99/2/0 | 0 | 0 | identical |
| 83001737 | cpu-wh-f64 | 16 | 1.56e-4 ✓ | 1.56e-4 | 6.89e-3 ✓ | – | – | 1.55e-12 | – | – | 0 | – |
| 83001737 | gpu-wh-cartesian-f32 | 16 | 1.95e-2 ✗ | 1.95e-2 | 1.59e-1 ✗ | 1.95e-2 | 1.59e-1 | 1.96e-2 | 1.98/2/0 | 0 | 0 | identical |
| 83001737 | gpu-wh-polar-f32 | 16 | 1.56e-4 ✓ | 1.57e-4 | 6.89e-3 ✓ | 8.81e-7 | 1.92e-4 | 7.30e-7 | 1.98/2/0 | 0 | 0 | identical |
| 83001737 | cpu-wh-f64 | 32 | 3.98e-5 ✓ | 3.99e-5 | 1.76e-3 ✓ | – | – | 2.08e-12 | – | – | 0 | – |
| 83001737 | gpu-wh-cartesian-f32 | 32 | 3.24e-2 ✗ | 3.24e-2 | 2.66e-1 ✗ | 3.24e-2 | 2.66e-1 | 3.18e-2 | 1.96/2/0 | 0 | 0 | identical |
| 83001737 | gpu-wh-polar-f32 | 32 | 4.06e-5 ✓ | 4.08e-5 | 1.76e-3 ✓ | 1.33e-6 | 2.01e-4 | 9.54e-7 | 1.96/2/0 | 0 | 0 | identical |
| 83001737 | cpu-wh-f64 | 64 | 1.01e-5 ✓ | 1.01e-5 | 4.44e-4 ✓ | – | – | 3.19e-12 | – | – | 0 | – |
| 83001737 | gpu-wh-cartesian-f32 | 64 | 4.48e-2 ✗ | 4.48e-2 | 4.65e-1 ✗ | 4.48e-2 | 4.65e-1 | 4.32e-2 | 1.93/2/0 | 0 | 0 | identical |
| 83001737 | gpu-wh-polar-f32 | 64 | 1.02e-5 ✓ | 1.03e-5 | 4.61e-4 ✓ | 2.28e-6 | 1.97e-4 | 1.44e-6 | 1.93/2/0 | 0 | 0 | identical |

## Scaling at 16 steps per inner orbit (accuracy on 1024 evenly spaced tracers)

| Method | Tracers | p99 pos vs RK4 | Moon effect vs RK4 | p99 pos vs CPU WH | Newton fail | Non-finite | Device ms | Launch wall ms | Upload MB / ms | Device ns / tracer-step | Moon periods / wall s | CPU f64 WH 1-thread (est.) | Replay |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---|
| gpu-wh-polar-f32 | 10000 | 1.28e-4 ✓ | 6.85e-3 ✓ | 9.33e-7 | 0 | 0 | 0.02 | 2.82 | 0.8 / 1 | 0.004 | 3541.8 | 197 ms | identical |
| gpu-wh-polar-f32 | 100000 | 1.58e-4 ✓ | 7.09e-3 ✓ | 9.47e-7 | 0 | 0 | 1.38 | 5.94 | 7.6 / 8 | 0.034 | 1684.5 | 1970 ms | identical |
| gpu-wh-polar-f32 | 1000000 | 1.48e-4 ✓ | 6.73e-3 ✓ | 8.96e-7 | 0 | 0 | 15.11 | 24.00 | 76.0 / 94 | 0.038 | 416.6 | 19700 ms | identical |

- Validation: 1024 original fixture tracers, seeds [20261217, 83001737], 10 moon periods, outputs every moon period. RK4 reference at 2048 steps per inner orbit, refined against 2x.

- vs_rk4 is the physics gate. vs_cpu_wh compares the same algorithm in f32 GPU against f64 CPU (representation error only).

- Scaling uses the variants that pass both gates at 16 steps per inner orbit on the first seed. Accuracy at scale is measured on 1024 evenly spaced tracers; diagnostics (failures, non-finite, encounters) cover every tracer.

- Timed runs: one dispatch per output interval (10), no intermediate read-back, final state read once for the replay hash. Device time from timestamp queries; launch wall time includes submission, sync and the final read.

- CPU f64 WH estimate: 49.2 ns per tracer-step single-thread, measured at 1024 tracers.

- Moon positions are exact two-body f64 values rounded to f32 per kick epoch and uploaded once per run.

