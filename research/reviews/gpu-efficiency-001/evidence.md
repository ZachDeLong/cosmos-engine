# Evidence, ceilings and cost model

Labels: **[M]** measured and committed in this repository, **[S]** vendor or standard documentation ([sources](sources.md)), **[D]** derived by arithmetic from [M] and [S] in [model.rs](model.rs) ([output](model-output.txt)), **[H]** hypothesis from reading source code. This review ran no GPU workload and no benchmark.

## 1. Hardware ceilings, RTX 5060 Ti 16 GB

| Quantity | Value | Label |
|---|---|---|
| SMs, CUDA cores | 36, 4608 (GB206-300) | [S] |
| Boost clock | 2.57 GHz reference. `nvidia-smi` reports a 3.09 GHz board maximum on this machine | [S], [M] |
| FP32 FMA | 128 per SM per clock, 23.7 TFLOPS at 2.57 GHz | [S] |
| MUFU (sin, cos, rcp, rsqrt, lg2, ex2) | 16 per SM per clock, 1.48e12/s | [S] |
| FP64 | 2 per SM per clock, 0.37 TFLOPS (1/64 of FP32) | [S] |
| float → int32 conversion | 2 per SM per clock on SM > 10.0 (1/64 of FP32) | [S] |
| DRAM | 448 GB/s, 128-bit GDDR7 at 28 Gb/s | [S] |
| L2 | 32 MB | [S] |
| ROPs | 48, 123.5 Gpx/s | [S] |
| VRAM | 16311 MiB | [M] `nvidia-smi` |
| Host link | Card is PCIe 5.0 x8. This host reports Gen 4 maximum, so about 16 GB/s theoretical | [S], [M] |
| wgpu/Vulkan dispatch limit | 65535 workgroups per dimension (wgpu-hal 30.0.2 takes the minimum over x, y, z) | [S] source |
| wgpu storage binding limit | 2³¹ − 1 bytes (`MAX_I32_BINDING_SIZE`) | [S] source |

The clock during the committed runs was not recorded. Every per-clock utilisation below therefore has a ±20% clock uncertainty.

## 2. What the committed measurements already say

### 2.1 The batch integrator is compute bound and launch overhead is negligible [M][D]

The lanes suite advanced 10⁶ tracers through 313,819 steps to 8000.29 moon periods. No-moon controls took 12.06 s wall at 16 steps per inner orbit, 23.89 s at 32 and 47.45 s at 64. That is **38.4, 38.1 and 37.8 ps per tracer-step**, linear in steps. The Phase 1 device timestamps gave 37.8 ps for 400 steps. Wall time includes six full readbacks and CPU binning (and, for moon runs, CPU Jacobi evaluation), yet for the controls it matches device time within 2%. Launch overhead, ephemeris uploads and synchronisation are not a meaningful cost in batch mode (2048 steps per dispatch).

Moon runs on seeds 2 and 3 took 13.9 s, 13.2% more than their controls. With a zero-mass moon the kernel skips the force evaluation and the encounter test (`moon[mb + 2] > 0.0`, `enc_r2 = 0`). About 13% of a moon step is the moon force plus the encounter test. **The remaining 87%, mostly the Kepler drift, is where batch compute goes.** Some of the 13% can be CPU-side Jacobi work, so this is an upper bound. The first moon run (14.67 s) also includes warm-up.

### 2.2 Single-step dispatches are memory bound [M][D]

Each `wh_polar` dispatch moves 160 bytes per tracer irrespective of the number of steps:

| | Read | Written |
|---|---|---|
| state (δr, u, w, φ) | 16 | 16 |
| params (r₀, v_c, h, 0) | 16 | |
| clock (turn₀, rate) | 8 | |
| diag (8 × u32) | 32 | 32 |
| emin | 4 | 4 |
| out_pos, out_vel | | 32 |
| **Total** | **76** | **84** |

At 448 GB/s, 160 MB takes 0.357 ms. Adding one moon step (44 ps × 10⁶) predicts **0.40 ms**. The viewer measured 0.396–0.400 ms per step in interactive runs, where nearly every dispatch had one step. The model is consistent with the measurement. **72 of the 160 bytes are diagnostics** that almost never change.

Cost per dispatch ≈ 0.357 ms + steps × 0.044 ms at 10⁶. The crossover is about 9 steps per dispatch. In the stress test (about 5.7 steps per frame) the model gives 0.107 ms per step against 0.134 measured. The unexplained ~25% includes timestamp windows and per-dispatch ephemeris buffers.

### 2.3 The interactive viewer is render bound [M]

In interactive runs, 784 steps spread over about 19,000 frames give 0.04 steps per frame. Physics averages roughly 0.016 ms per frame, while the scene and tone-map passes take **0.83 ms**. Rendering is about 98% of the interactive GPU time. The ring pass draws 10⁶ instanced six-vertex quads with no index buffer, so each vertex invocation repeats the storage reads and `sin_cos`. They use additive RGBA16F blending and a Gaussian falloff. [H] At 1080p the 16.6 MB HDR target fits in the 32 MB L2, so the pass is likely limited by fragment and ROP rate rather than DRAM. Sprite size and overlap set the cost.

AutoNoVsync ran 961–996 frames per second. At a 144 Hz display, about 85% of the rendered frames could never be shown. The benchmark deliberately measures capacity. An interactive session that runs the same way spends most of its energy on invisible frames.

### 2.4 The all-pairs force kernel [M][D]

3.79e11 pairs/s at N = 262144 (EXP-006) is about 7.6 TFLOPS at 20 flops per pair, 32% of FP32 peak, and uses 26% of MUFU throughput for rsqrt. Tuned direct-summation kernels usually reach a higher fraction. This only matters once mutual gravity returns (ADR-006 and ADR-019 are deferred). Direct summation costs 26 ms per force evaluation at N = 10⁵ and 2.6 s at 10⁶.

## 3. Roofline of the polar WH step

**[D]** At 38.4 ps per tracer-step, one tracer-step has an issue budget of 455 thread-instruction slots at 2.57 GHz (547 at 3.09 GHz) and 57 MUFU slots (68).

**[H]** A source-level count of `wh_polar` (committed `HEAD`) gives about 300 instructions and 24 MUFU operations per moon step.

- **Drift**, about 220 instructions and 18 MUFU: two Newton iterations on average, each with sin, cos and a division. Sin and cos are recomputed after convergence. There are five more divisions and two `sqrt`. Two `atan` calls have argument divisions.
- **Kick**, about 75 instructions and 6 MUFU: clock-to-angle with an int→float conversion, cos and sin, the moon load, the closest-approach test with `sqrt`, and the moon force with `sqrt` and a division.
- **Overhead**: CubeCL checked-mode bounds checks, because the kernels use `#[cube(launch)]`, and forced loop bounding. The predicated Newton loop runs 16 times with 14 iterations skipped.

That implies **55–66% issue utilisation and 35–42% MUFU utilisation**. The kernel is neither DRAM bound (16 B in and out per dispatch, across thousands of steps) nor obviously MUFU bound. It is most likely limited by instruction count and latency, at roughly two-thirds of peak issue. The 13% measured for the kick's skipped parts matches the roughly 40 of 300 instructions those branches contain. This supports a model where time is proportional to the instruction count, but it is not proof. Nsight Graphics GPU Trace or shader-profiler SASS counts are needed ([B-0](roadmap.md#b-0)).

**Consequences.** Ceilings for the current algorithm are about 1.5–1.8× (perfect issue) and 2.3–2.8× (MUFU-only bound). Removing instructions pays off directly. Removing steps pays off more, because it removes all 300 instructions at once.

## 4. Regimes

| Workload | Steps per dispatch | Limiter | Evidence |
|---|---|---|---|
| Lanes, E1, Phase 1 batch | 2048, 400 | Instruction issue in the drift | [M] linear wall time, [H] issue ≈ 60% |
| Viewer, stress | about 6 | DRAM per dispatch 60%, compute 40% | [M] 0.134 ms per step, [D] model |
| Viewer, interactive | about 0–1 | Sprite render | [M] 0.83 ms of about 0.85 ms GPU time |
| Snapshot analysis | – | PCIe readback and CPU f64 binning | [D] 32 MB per snapshot at 10⁶, 3.2 GB at 10⁸ |
| CPU f64 references | – | 49.2 ns per tracer-step on one core | [M] phase1-gpu-wh |
