# Prioritized optimization roadmap

Fundamental changes come first: changes to how many steps, tracers and pixels a validated result needs. Kernel micro-optimisation comes after. Every gain below is an **estimate with a range**, labelled [D] where it is arithmetic on measurements and [H] where it rests on source reading or literature. No item has been run. Each item has a benchmark that can falsify it, written so it can become a frozen protocol (`research/templates/protocol.md`) under a new EXP ID assigned by the maintainers. This review creates no records.

**Scoring.** Gain is for the named workload only. Complexity is S (≤ 1 day), M (days) or L (weeks). Science risk is what could make a faster result scientifically worse, and how the benchmark would catch it.

## Summary

| ID | Change | Workload | Estimated gain | Complexity | Science risk | Basis |
|---|---|---|---|---|---|---|
| [B-0](#b-0) | Measurement baseline: profiler capture, clocks, power | All | Enables the rest | S | None | – |
| [R-1](#r-1) | Randomised stratified initial labels | Distribution observables | 3–30× lower bin variance at equal N in regular regions, 1–3× in resonances | S–M | Medium: statistics must be re-derived | [D][H] |
| [R-2](#r-2) | Remove the O(ε dt²) error: correctors plus a modified kernel, then fewer steps | Batch science, stress viewer | 1.5–2.7× fewer device-seconds per period at equal gates | M–L | Medium: new method, new reference | [S][M][H] |
| [R-3](#r-3) | GPU polar histogram: display and observables | Interactive viewer, snapshots, 10⁸ | Render 0.83 → ~0.1–0.3 ms at 10⁶. Readback 3.2 GB → ~0.1 GB at 10⁸ | M | Low–medium: bin-rule equality | [M][D][H] |
| [R-4](#r-4) | Cut per-dispatch traffic: diagnostics in registers, no `out_vel`, fused reduction | Stress viewer, single steps | Traffic 2.2–2.9× lower. Single-step dispatch 0.40 → 0.17–0.20 ms (2.0–2.4×) | S–M | Low: diagnostic semantics | [M][D] |
| [R-5](#r-5) | Present at display rate, report joules per period | Interactive viewer | 3–10× less energy per simulated period | S | None | [M][H] |
| [R-6](#r-6) | Drift instruction elimination and unchecked launch | Batch science | 1.3–1.7× per step | M | Low–medium: bitwise changes in the step | [H] |
| [R-7](#r-7) | Scale enablers: 2-D dispatch, no 2 GiB buffers, chunked init | 10⁷–10⁸ | Makes 10⁷ and 10⁸ possible | S | None if bit-identical | [S][D] |
| [R-8](#r-8) | Portable arithmetic: polynomial transcendentals, NaN by bits, reassociation tests | Every non-NVIDIA target | Accuracy portability, speed about neutral | M | Reduces risk | [S] |

**Expected compound effect [D from the ranges above].**

- **Batch science per simulated period:** R-2 × R-6 ≈ 2–4.5× fewer device-seconds. With R-1, the statistical detail of a distribution observable at fixed device time could rise by roughly 6× at the low end and by up to two orders of magnitude in regular (non-resonant) regions. That is the main lever for scientifically validated detail per unit of compute.
- **Interactive frame at 10⁶:** R-3 + R-5. The GPU is mostly idle at display rate.
- **Stress at 100 periods/s:** R-4 + R-2 take physics from 0.75 to about 0.22–0.29 ms per frame.
- **10⁸:** R-7 is required and R-3 is required for interaction. On the current kernel, an 8000-period batch run takes about 20 minutes, and about 5–10 minutes after R-2 and R-6.

## Ordering rationale

R-1 and R-2 change the amount of work a validated answer needs. R-1 changes the tracers per observable and R-2 the steps per period. They can be evaluated on the CPU f64 reference first, without touching the GPU kernel or the running precision study.

R-3 changes the work per displayed or analysed frame, and it is the only route to interactive 10⁸.

R-4, R-5 and R-7 are cheap, low-risk engineering with measured or documented bases.

R-6 is classic kernel tuning. It should wait for B-0's profile and for EXP-032, which may itself replace the drift's transcendentals (X-D). Doing it first would optimise code that is about to change.

---

## B-0

**Measurement baseline before optimising.** No GPU work was run in this review, so the instruction-level claims are hypotheses.

- **Capture.** One Nsight Graphics GPU Trace of `wh_polar` at 10⁶ × 2048 steps, plus Shader Profiler SASS samples. Nsight Compute does not support Vulkan. Record registers per thread, achieved occupancy, issue-slot utilisation, top stall reasons, SASS counts of MUFU, F2I/I2F and branch instructions per step, and the SM clock.
- **Logging.** Add SM clock and board power (NVML, at the finest available interval) to every timed suite. Report ps per tracer-step and ps × GHz.
- **Predictions to check** (evidence.md §3). About 300 SASS instructions and 20–28 MUFU per moon step. Issue utilisation 50–70%, MUFU utilisation below 50%, no DRAM bound in batch mode.
- **Falsification.** If MUFU utilisation exceeds 70%, promote the transcendental-replacing parts of R-6 and EXP-032 X-D over everything else in R-6. If occupancy is below 25% with more than 128 registers, register reduction becomes the first R-6 item.

## R-1

**Randomised stratified labels for distribution observables.**

- **What.** A fixture variant whose initial radii are exact quantiles of the area-uniform law within strata matching the analysis bins. Within each stratum, angles form an equally spaced θ₀ grid with a random global offset and a random per-stratum rotation (Cranley–Patterson). Seeds change the offsets only. Expectations are unchanged, so the variant is unbiased for any integral over labels.
- **Why.** Every lane claim (A1–A5, A9 and E1 profiles) is a bin-averaged integral over labels. At 10⁶ the Poisson σ per bin is 1.7–1.8%, comparable to the 5% A6 tolerance and to the 6.1 pp E1 depth gap. For regular orbits the state at time t is a smooth periodic function of θ₀, so an equal-weight θ₀ grid converges much faster than random sampling. Near resonances (libration, chaos) the gain shrinks.
- **Gain [H].** 3–30× lower across-seed variance of binned surface density in non-resonant bins and 1–3× at lane centres, at equal N and equal GPU cost. Equivalent tracer multipliers are the same factors.
- **Complexity.** S for the fixture. M for re-deriving the significance statistics.
- **Science risk.**
  - Poisson-based z-scores become wrong and must come from seed ensembles.
  - θ₀ grids could alias with m-fold resonance patterns. Rotations mitigate this, and the benchmark tests it.
  - Early viewer frames would show lattice structure until shear mixes it, so this is for science runs.
  - Per-trajectory claims (A6 subset, A7) are unaffected and keep their own sampling.
  - Changing the fixture invalidates bitwise comparisons with archived runs. Keep the i.i.d. fixture as the control.
- **Benchmark.**
  - **Workload.** 2 × 20 seeds × {i.i.d., stratified} at N = 2.5 × 10⁵ and 10⁶. Moon at a = 1 with matched no-moon controls, 16 steps per inner orbit, snapshots at 500 and 2000 periods. GPU cost is about 40 × 3 s plus CPU binning.
  - **Metrics.** Per-bin across-seed variance ratio. SD of fitted lane centre and depth for 2:1, 3:2 and 4:3. Mean profile difference between methods (bias). A spectral check of the azimuthal density for spurious m-fold power.
  - **Prediction.** Median variance ratio ≥ 3 outside ±0.01 of lane centres. Lane-depth SD ratio ≥ 1.5. No significant bias at 3σ across 20 seeds.
  - **Falsified if** the median ratio is below 2 outside lanes, or bias or spurious azimuthal structure exceeds 3σ.
  - **Stop** after the declared seeds.

## R-2

**Remove the leading splitting error, then take fewer steps.**

- **What.** Implement in `cosmos-reference` (CPU f64) first:
  - WHC: WH plus a symplectic corrector applied at outputs only.
  - WHCKM: a modified kick B̂ = B + (dt²/24){B,{B,A}}, which here needs the moon's tidal tensor. Per-step cost is about WH.
  - WHCKL: two force evaluations, so about 1.13× WH per step given the measured 13% kick share.
  - SABA2/SABAC2, with SABA(10,6,4) as a high-accuracy reference point.

  Port only the winner to the GPU. Corrected coordinates are produced only for science snapshots. The viewer may draw mapping coordinates (display only) or apply the corrector per frame if its cost is small relative to the frame's steps.
- **Why.**
  - [M] The moon-effect error scales as dt² (2.77%, 0.671%, 0.171% at 8, 16 and 32 steps per inner orbit). This is the O(ε dt²) term.
  - [S] Correctors remove it without per-step cost (Rein, Tamayo & Brown 2019). Correctors alone do not fix secular frequencies, while modified kernels do (Rein, Brown & Tamayo 2019). Resonance positions and eccentricity amplitudes are exactly the long-horizon observables at stake.
  - [H] Fewer steps also mean fewer f32 roundings. A8's growth with step count could ease, which is a positive interaction with EXP-032.
- **Gain [H].** Passing the Phase 1 gates at 8 steps per inner orbit halves the steps per period. Passing at 6 gives 2.7×. Per-step cost is ×1.0 (WHCKM) or ×1.13 (WHCKL). That makes 1.5–2.7× net, applying to batch science and to the compute part of the stress viewer.
- **Complexity.** M for the CPU reference sweep and L for the GPU port plus revalidation (A1–A9 rerun).
- **Science risk.**
  - It is a new integrator, so ADR-007 must be revisited and the reference must not share the method. Keep RK4 and refined references.
  - Larger dt makes the encounter sampling between endpoints coarser. The closest-approach interpolation needs its own test (ADR-014).
  - Step-size resonances appear at large dt. The sweep below covers 4–16 steps.
  - Correctors define "output" in real, not mapping, coordinates. Mixing the two in comparisons is a classic error, so the protocol must name which one each observable uses.
- **Benchmark.**
  - **Stage 1, CPU only.** EXP-007 design (1024 tracers × 2 seeds, 10 moon periods against RK4 at 2048 steps refined against 2×) for {WH, WHC3, WHC5, WHCKM+C, WHCKL+C, SABA2, SABAC2} × {4, 6, 8, 12, 16} steps per inner orbit.
  - **Prediction.** At least one method passes both gates (p99 position < 0.001 r₀, moon RMS < 1%) at ≤ 8 with cost per moon period ≤ 0.6× WH at 16.
  - **Falsified if** no method passes at ≤ 10.
  - **Stage 2, CPU only, secular.** 512 tracers in 2:1, 3:2 and 4:3 bands through 2000 periods. Compare band mean e and lane centre against a refined reference (SABA(10,6,4) at 64 or RK4 subsets, as in A7).
  - **Prediction.** The selected method at reduced steps matches the reference within A7 tolerances where plain WH at 16 does.
  - **Stage 3, GPU.** Rerun the frozen A1–A9 criteria unchanged at the selected setting, plus a timing table.

## R-3

**GPU polar histogram as both display and observable.**

- **What.** The last step of each physics dispatch adds the tracer to a polar (r or a, θ) grid with u32 atomics. It adds counts, and optionally fixed-point Σe and Σv_r per bin. It uses warp aggregation where neighbouring lanes share a bin, after sorting tracers by r₀ once at initialisation. The display samples the grid on a planar annulus and rotates each radius by Ω(r)·τ for the sub-step, as `ring_vs` does today. Sprites remain for zoomed views on a level-of-detail subset. Snapshots read back the grid instead of all tracers.
- **Why.**
  - [M] Rendering is about 98% of interactive GPU time and scales with N × sprite area.
  - [D] At 10⁸ there are about 100 tracers per pixel at 1080p, sprite rendering would take about 83 ms and snapshot readbacks 3.2 GB.
  - [S] Compute-shader atomic rasterisation is established (Schütz, Kerbl & Wimmer 2021, 2022).
- **Gain [H].** At 10⁶, render goes from 0.83 ms to roughly 0.1–0.3 ms: atomics are about one u32 RMW per tracer per dispatch, plus a full-screen pass. At 10⁸, histogram updates cost about 10–30 ms per dispatch, against about 83 ms for sprites. That is enough for the physics-dominated 10⁸ interactive mode at about 5–10 Hz. Analysis readback falls from 3.2 GB to about 0.1 GB.
- **Complexity.** M.
- **Science risk.**
  - The GPU bin of a tracer must equal the CPU bin rule. Today that rule is f64 `elements()` on f32 outputs. Either compute it in identical f64 on the GPU's f32 outputs (slow but exact) or declare a tolerance band near edges and report how many tracers move.
  - Moments in fixed point need declared resolution.
  - Display changes from points to a density field. That is a presentation choice, and the HUD must label it.
- **Benchmark.**
  - **Exactness.** For 3 states (500, 2000 and 8000 periods, seed 20261217), GPU counts equal CPU counts in all 300 radial bins. A declared tolerance band covers at most 10⁻⁴ of tracers, and every disagreement is logged.
  - **Cost.** Timestamps of histogram plus display against sprites at N ∈ {10⁶, 4 × 10⁶, 1.6 × 10⁷, 6.4 × 10⁷} with matched camera paths.
  - **Prediction.** Histogram total < 0.3 ms at 10⁶ and below 20% of sprite cost at ≥ 1.6 × 10⁷.
  - **Falsified if** histogram cost exceeds sprites at 10⁶, or any bin differs without a declared tolerance.

## R-4

**Cut per-dispatch traffic.**

- **What.**
  1. Keep the diagnostic accumulators in registers and write a per-tracer record only on the rare branch (failure, non-finite, encounter). Use warp-aggregated atomics into a global summary. A compile-time `validation` variant retains today's per-tracer `diag` and `emin` for tests that need first-encounter steps.
  2. Drop `out_vel`. Take the display rate from v_c/r₀ and pack v_r into the drawable's spare lanes, which become 8–16 B.
  3. Fuse `diag_records` into the first reduction pass.
- **Why.**
  - [M][D] The model (0.357 ms of DRAM + 0.044 ms of step) matches the measured 0.40 ms single-step dispatch.
  - 72 of 160 B per tracer are diagnostics and 16 B are `out_vel`.
- **Gain [D].** Traffic per dispatch goes 160 → 88 B (1.8×), → 72 B (2.2×), or → 56 B with R-3 (2.9×). At 10⁶ the single-step dispatch goes 0.40 → 0.24, 0.20 or 0.17 ms. Stress-mode physics goes from about 0.75 to about 0.4 ms per frame.
- **Complexity.** S–M.
- **Science risk.**
  - Diagnostic semantics (counts, first flagged step, minimum distance) must be identical in the validation variant. Production keeps counts and the global minimum.
  - Integration state is untouched, so outputs must be bitwise identical.
- **Benchmark.**
  - **Correctness.** Bitwise-equal final state and identical summaries against `HEAD` over the EXP-028 and EXP-029 test sequences.
  - **Cost.** A single-step dispatch microbenchmark at 10⁶ and 4 × 10⁶, 1000 repeats, timestamps.
  - **Prediction.** ≤ 0.24 ms (L1) and ≤ 0.20 ms (L2) at 10⁶.
  - **Falsified if** the gain is below 1.4× at L2. That would mean the traffic model is wrong.
  - Repeat the EXP-011 viewer suite (five 30 s trials, as SCIENTIFIC_REQUIREMENTS asks).

## R-5

**Frame pacing and energy as a reported quantity.**

- **What.** Interactive mode presents with Fifo or Mailbox at display rate and redraws only on change. Benchmarks keep AutoNoVsync for capacity. Every viewer suite reports board power and joules per moon period, as SCIENTIFIC_REQUIREMENTS already anticipates.
- **Why [M].** 961–996 fps against a 60–144 Hz display. At 144 Hz, render occupies about 12% of the GPU instead of about 80%.
- **Gain [H].** 3–10× less energy per simulated period interactively. Throughput is unchanged.
- **Complexity.** S.
- **Science risk.** None. Physics ticks are independent of presentation (ADR-010).
- **Benchmark.**
  - **Workload.** Five 30 s trials × {AutoNoVsync, Fifo} at 1 and 100 periods/s. NVML power sampling, periods per second, and p95 frame time.
  - **Prediction.** Joules per period ratio ≥ 3 at 1 period/s, and p95 ≤ 16.7 ms under Fifo at 60 Hz.
  - **Falsified if** the ratio is below 2.

## R-6

**Drift instruction elimination** (after B-0 and EXP-032).

| Sub-item | Estimated share of step [H] | Bitwise change |
|---|---:|---|
| a. `launch_unchecked` (drop CubeCL checked-mode guards and loop bounding) | 3–10% | No |
| b. Newton warm start from the previous Δz (about 1 iteration instead of 1.98) | 8–12% | Yes, at about 1 ulp |
| c. Angle-addition drift trig with per-tracer (sin h, cos h) and small-Δz polynomials, overlapping EXP-032 X-D | 10–20% | Yes |
| d. One `atan` by difference identity, small-argument polynomial and guarded fallback | 5–10% | Yes |
| e. Encounter prefilter and squared `emin` | 3–6% of moon steps | No for counts if the prefilter is conservative |
| f. Shared reciprocal, hoisted constants | 2–4% | Yes, at about 1 ulp |
| g. CubeCL direct SPIR-V backend against WGSL→naga | Unknown, ± | Possibly |

- **Combined [H].** 1.3–1.7×, bounded above by perfect issue at about 1.5–1.8× (evidence.md §3) unless MUFU or latency is the true limiter.
- **Complexity.** M.
- **Science risk.**
  - b, c, d and f change results at rounding level. They must rerun Phase 1 gates and A6/A8 unchanged.
  - c and d use approximations whose domain must be guarded. Large e falls back to the general path, and fallback counts must be reported.
- **Benchmark.**
  - **Ablations.** One sub-item at a time at 10⁶ × 2048 steps × 3 repeats, recording ps per tracer-step with clock.
  - **Equality checks.** Bitwise equality where marked "No". Phase 1 gate tables where marked "Yes".
  - **Prediction.** Each item's measured saving is within its range.
  - **Falsified per item** if the saving is below half its lower bound. Drop it unless it improves accuracy.
  - **Stop** if B-0 shows the kernel is latency bound at < 50% issue, in which case occupancy is the target instead.

## R-7

**Scale enablers.**

- **What.**
  - Dispatch a 2-D grid (host only, since `ABSOLUTE_POS` linearises).
  - Remove per-tracer buffers above 2 GiB (R-4 removes `diag`) and fuse the `summary()` record pass.
  - Generate the scenario in chunks and upload in chunks from the same RNG stream.
  - Read back declared subsets only.
- **Why [S][D].** 10⁷ fails at the 65535-workgroup limit (8.39 M tracers). 10⁸ also exceeds the 2 GiB binding limit and needs about 10 GB of host RAM at initialisation.
- **Gain.** It makes 10⁷ and 10⁸ possible.
- **Complexity.** S.
- **Science risk.** None if the initial-state hash and final state are bit-identical to the unchunked path at 10⁶.
- **Benchmark.**
  - **Equality.** At 10⁶, the hash equals `HEAD`.
  - **Scale.** At 10⁷ and 6.4 × 10⁷, a 400-step run completes with zero failures. ps per tracer-step stays within 5% of 38.4 (clock-normalised), and peak GPU memory is within 10% of the table in [scaling.md](scaling.md).
  - **Falsified if** cost per tracer-step rises more than 10% with N. That would indicate cache or TLB effects not in the model.

## R-8

**Portable arithmetic.**

- **What.**
  - Implement the polar step's sin, cos and atan with explicit polynomials on reduced arguments. The integer clock already provides exact reduction for the kick angle (EXP-032 X-C). For portable bounds, avoid relying on fused `fma`.
  - Test NaN with bit patterns.
  - Add a per-backend test that any compensated sums (X-Pk, X-V) still compensate after compilation, using known-cancellation inputs.
  - Run the Phase 1 gates per backend (ADR-022).
- **Why [S].** WGSL guarantees sin and cos only to 2⁻¹¹ absolute error and `atan` to 4096 ULP. It allows reassociation, leaves `fma` unfused and adopts a finite-math assumption. The 3.4e-7 accuracy measured in EXP-031 is NVIDIA's, not the spec's.
- **Gain.** Correctness portability. Speed is expected neutral to positive, since it replaces about 8 MUFU per step with FMA-pipe work at higher accuracy.
- **Complexity.** M, and it shares implementation with EXP-032 candidates.
- **Science risk.** It reduces risk.
- **Benchmark.** Phase 1 gate tables on NVIDIA Vulkan and Apple Metal with identical seeds. Report cross-backend final-state differences and timings.
  - **Prediction.** Cross-backend p99 position difference < 10⁻⁶ r₀ at 10 periods with polynomial transcendentals.
  - **Falsified if** the difference is larger than the hardware-transcendental build on NVIDIA alone.

---

## Considered and not recommended now

| Idea | Why not | Revisit when |
|---|---|---|
| Persistent kernels | [M] Launch and sync overhead is under 2% in batch mode. WebGPU and Metal give no forward-progress guarantee | A workload with many tiny dependent dispatches appears |
| Native f64 in the hot loop | [S] 1/64 rate and absent on Metal | Only for lab and validation kernels |
| f16 or compressed integration state | Rounded at every dispatch boundary, which is one step in interactive mode | Never for state. Only for display |
| Per-tracer timesteps | [D] ≤ 30% saving and per-tracer ephemerides | R-2 is exhausted and the profile shows drift-dominated cost |
| SoA layout | Already coalesced vec4 AoS | Never for this kernel |
| Averaged or secular resonance models | Changes the physical model, so a separate reference design is needed | Long-horizon (≫ 10⁴ periods) studies |
| Tuning all-pairs gravity (32% of peak) | Mutual gravity is deferred, and direct summation is O(N²) anyway | ADR-019 is reopened. Then compare PM, tree and FMM at matched force error |
| Reconstruction (ADR-016 to ADR-018) as a speed path | It must now beat 38–44 ps per tracer-step on the GPU end to end, not the 49 ns of the CPU | A GPU prototype exists with readout and fallback timed |

## Interaction with ongoing work

- **EXP-032.** R-6c, R-6d and R-8 overlap X-C and X-D. The precision study should record ps per tracer-step for every candidate, together with the SM clock, so that accuracy and cost are chosen together. The float→int conversion rate (1/64 on cc 12.0) is relevant to X-P and X-C.
- **ADR records to revisit if adopted.** R-1 affects the lane-protocol statistics (ADR-012, and the z-scores in EXP-013), so `cargo research impact EXP-013` applies. R-2 affects ADR-007 and ASM-004. R-3 affects ADR-011. R-7 affects ASM-003 (allocator and limits). R-8 affects ADR-022.
