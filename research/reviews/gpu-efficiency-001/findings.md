# Findings by investigation area

Labels as in [evidence.md](evidence.md): [M] measured, [S] documented, [D] derived, [H] hypothesis. Code references are to the committed `HEAD` (d24b69f). Uncommitted precision work in `wh_x.rs` and `lab.rs` belongs to EXP-032. It is cited only to avoid duplicating it.

## 1. Memory layout, register pressure, occupancy and caches

- **[D] Layout is already coalesced.** Tracer state, parameters and outputs are 16-byte AoS records read as `vec4`. That is ideal for one thread per tracer. Converting to SoA would gain nothing.
- **[M][D] The waste is in what is moved, not in how.** 72 of the 160 bytes per tracer per dispatch are per-tracer diagnostics (`diag` 8 × u32 and `emin`). The kernel reads and writes them back on every dispatch, even though failures and encounters are rare. Another 16 bytes are `out_vel`. The ring shader uses it only for the display sub-step rate, which is constant per tracer and could come from v_c/r₀, and for the colour mode that needs u. In single-step dispatches this is 45–55% of all traffic (§2.2 of evidence).
- **[D] Batch mode does not care.** At 2048 steps per dispatch, traffic is about 0.1% of the time.
- **[H] Register pressure.** About 15 live f32 or u32 state values, 7 diagnostic accumulators, the Newton loop and the encounter temporaries probably keep the kernel under about 64 registers and above 50% occupancy. That is enough to hide latency for a kernel with this much independent work per thread. It is unverified: CubeCL compiles WGSL through naga at run time, so no SASS was inspected. If the profiler shows more than 96 registers, moving the diagnostic accumulators out of the hot loop is the first remedy.
- **[H] Cache.** Moon ephemeris loads are uniform across a warp, so one cached line serves all threads. Their bounds checks (see 2) cost more than the loads.
- **Sorting.** Tracers are stored in RNG order. Sorting by r₀ does not change physics or per-tracer results bitwise, since tracers are independent. It would improve ROP-cache locality for sprites and atomic locality for histograms. It would not change Newton divergence, because the iteration count is uniform (mean 1.98, max 2).

## 2. Kernel fusion, persistent kernels and dispatch overhead

- **[M] Dispatch overhead is negligible in batch mode:** wall time matches device time within 2%. **Persistent kernels are not worth pursuing.** WebGPU and Metal give no inter-workgroup forward-progress guarantee, and the measured gain could be at most 2%.
- **[H] Checked launches.** `#[cube(launch)]` runs in CubeCL's checked mode. cubecl-wgpu 0.11.4 disables wgpu bounds checks and relies on CubeCL's own checks in checked mode, and also sets `force_loop_bounding`. Each indexed load in the step loop therefore carries a guard: four moon-ephemeris loads per step. `launch_unchecked` (unsafe, already justified by `arg()`) should produce bit-identical results with fewer instructions. The estimate is 3–10%.
- **Fusions worth doing:**
  - Fold the per-tracer diagnostics into warp-aggregated atomics on a small global record, executed only on the rare branch. That removes the per-tracer `diag` read and write. A compile-time "validation" variant keeps per-tracer first-encounter steps and `emin` for the tests that use them.
  - Fuse `diag_records` into the first reduction pass. Today `summary()` allocates an N × 32 B transient buffer on every call: 32 MB at 10⁶, and 3.2 GB at 10⁸, which exceeds the binding limit.
  - Fuse a polar histogram epilogue into the physics dispatch (5 below).
- **Ephemeris.** The CPU computes f64 two-body positions per step and uploads 16 B per step per dispatch. That is cheap and correct, so keep it. GLISSE uses the same split with double-buffered planet chunks.

## 3. GPU-resident simulation and rendering

- **[M] Simulation is already GPU resident**, with a zero-copy shared allocation for drawing (ADR-005 and ADR-011). That is the right architecture.
- **[M] Rendering is the dominant interactive cost** at 0.83 ms per frame, against about 0.016 ms average physics. **[D] It scales as N × sprite area:** about 8 ms at 10⁷ and 80 ms at 10⁸. At 10⁸ tracers a 1080p screen shows about 100 tracers per pixel. Individual sprites then carry no extra information and cost 100× more than the image.
- **Recommended architecture [H].** Have the physics dispatch accumulate a **polar (r, θ) histogram** in its epilogue, as u32 counts plus fixed-point moments such as Σe and Σv_r. Draw the planar ring as a textured annulus. The fragment shader applies the display sub-step as a per-radius rotation Ω(r)·τ, which is what `ring_vs` already does per tracer. Keep sprites for zoomed views through a level-of-detail subset.
  - The same histogram is the science observable: surface density, eccentricity by radius and lane depth. Snapshots then need neither a full readback (32 MB at 10⁶, 3.2 GB at 10⁸) nor CPU f64 binning.
  - Integer atomics are deterministic. Schütz, Kerbl and Wimmer render up to 2 × 10⁹ points at 60 fps with compute-shader atomics on commodity GPUs. This workload needs only additive counts, which is simpler.
  - The scientific condition is that GPU and CPU binning of the same state agree exactly. Today CPU binning computes `elements()` in f64 from f32 outputs. A GPU version must reproduce the bin assignment rule, so it needs a declared tolerance at bin edges or f64-identical arithmetic.

## 4. Mixed precision and alternative numerical representations

- **[S] Native f64 runs at 1/64 rate on this GPU and is absent on Metal.** It suits the EXP-032 lab kernel and validation, not production.
- **[S] float→int32 conversion is also 1/64 rate on cc 12.0** (2 per SM per clock). Precision candidates that convert f32 to integers every step should be costed, as should their GPU equivalents of `round`. X-P "fold" and X-C "octant reduction" in `wh_x.rs` may be affected. Integer adds, shifts and int→float conversions are full or half rate. The u32 turn clock costs only an `IMAD`, a shift and an I2F.
- **Fixed-point phase.** φ, the longitude offset, is the unbounded quantity named in the precision protocol. Moving whole turns of φ into an integer offset is X-P. Fixed-point integer arithmetic is exact and cheap if the conversion is not per step.
- **Float-float (TwoSum).** It is portable in principle and costs about 6–20 FMAs per compensated operation. **[S] WGSL lets implementations reassociate floating-point operations and leaves `fma` unfused** (§15.7.5, accuracy table). A conforming compiler may legally cancel TwoSum or Kahan corrections. Compensated candidates (X-Pk, X-V) need a per-backend test that the compensation survives compilation. Checking the result alone is not enough.
- **f16.** Use it only for display packing (positions relative to the ring, colour scalars). It must never hold integration state. With one step per dispatch, a compressed state is rounded every step.
- **Performance and precision help each other.** A8 fails because the Jacobi drift grows with step count (×4.2 from 1000 to 8000 periods). Every method that reaches the same physics error in fewer steps also performs fewer roundings ([R-2](roadmap.md#r-2)).

## 5. Analytical elimination of unnecessary computation

Ordered by expected effect:

1. **Fewer steps by removing the leading splitting error [S][H].** For H = A + εB, plain WH has errors O(ε dt²) + O(ε² dt²) (Rein, Tamayo & Brown 2019, eq. 16). Here ε ≈ 10⁻⁵, so the O(ε dt²) term is the whole problem: the measured moon-effect error scales as dt² (2.77%, 0.67%, 0.17%). Symplectic correctors remove it at output time only, so per-step cost is unchanged. Modified-kernel methods (WHCKM, about 1× WH cost, and WHCKL, about 2× kick cost) also remove the term that correctors leave in secular frequencies (Rein, Brown & Tamayo 2019, arXiv:1908.03468). In this problem the kick is about 13% of a step, so WHCKL costs about 1.13× per step. **If correctors plus a modified kernel pass the Phase 1 gates at 8 steps per inner orbit, batch cost halves, and probably more than halves where they pass at 6.** The archive has no test of this: EXP-007 compared only WH and leapfrog.
2. **Variance reduction in the initial labels [D][H].** Each science observable is an integral over initial labels (r₀, θ₀). The fixture draws them i.i.d. uniform in area. At 10⁶ tracers, a 0.001 bin at the 3:2 lane holds about 3600 tracers, a Poisson σ of 1.7% ([model](model-output.txt)). That is comparable to the effects being compared: E1 depth difference 6.1 pp, A6 tolerance 5%. Randomised stratified labels (exact counts per radial stratum, randomly shifted uniform θ₀ grids per stratum, a new shift per seed) keep the expectation unbiased. They remove initial-condition noise and much of the later noise in regular regions: θ₀ is periodic and smooth there, so equal-weight quadrature converges far faster than Monte Carlo. The protocols currently report z-scores of −25 to −32 against Poisson-type noise, so any statistic must be re-derived from seed ensembles. In effect this multiplies tracer count for the distribution observables. It does nothing for per-trajectory claims such as A6 subset errors.
3. **Instruction-level elimination in the drift [H]**, about 1.3–1.7× combined:
   - Warm-start Newton from the previous step's Δz, to get about 1 iteration instead of 1.98.
   - Reuse the converged sin and cos by angle addition with per-tracer (sin h, cos h) and short polynomials for the small Δz. That replaces about 6 MUFU and is more accurate than the hardware approximation. It overlaps EXP-032 X-D.
   - Replace the two `atan` calls by atan((a−b)/(1+ab)) with a small-argument polynomial and a guarded fallback.
   - Share 1/(1+r′) between u′ and w′.
   - Track squared `emin` and take one `sqrt` at the end.
   - Add a conservative prefilter so the closest-approach test runs only for tracers that can reach the watch radius this step.
4. **[D] Per-tracer timesteps save at most 30%** (dt ∝ P(r₀)). The outer/inner period ratio is 1.92, so power-of-two block steps give nothing. The moon ephemeris would also have to be evaluated per tracer. Defer, consistent with ADR-015.
5. **Controls.** The no-moon controls cost about 40% of the lanes suite's GPU time (107 of 259 wall-seconds; 12.1 s of 26 s per seed pair). **[M] They also skip the kick arithmetic entirely** because of the `gm > 0` branch. They therefore control for Kepler-drift artefacts but not for rounding in the kick path. A massless-moon control that still evaluates the force with G·m = 0 would cost the same and control the full path. This is a scientific observation rather than a speed-up.
6. **Not recommended now.** Averaged or secular resonance models give orders of magnitude fewer steps, but they change the physical model and need their own reference design (SCIENTIFIC_REQUIREMENTS, "A different mathematical formulation"). The adaptive reconstruction line (ADR-016 to ADR-018) now has a measured direct-integration cost to beat: 38–44 ps per tracer-step on the GPU, not the 49 ns per tracer-step of the CPU.

## 6. Hardware-specific capability with a portable core

- **Use it where it is optional and verifiable:**
  - Subgroup operations for reductions and warp-aggregated atomics. `wgpu::Features::SUBGROUP` is available on Vulkan, with a plain fallback.
  - `SHADER_F16` for display packing.
  - `TIMESTAMP_QUERY_INSIDE_PASSES` for profiling.
  - CubeCL's direct SPIR-V backend (`spirv` feature) as an A/B test against the WGSL→naga path. Generated code differs, and the faster one is unknown.
- **Profiling.** Nsight Compute does not profile Vulkan. Nsight Graphics (GPU Trace and Shader Profiler) gives per-instruction SASS samples and stall reasons on Vulkan compute, which is the missing evidence for §3 of evidence.md.
- **[S] Portability risks in the current f32 path.** The WGSL accuracy table guarantees `sin` and `cos` only to an absolute error of 2⁻¹¹ (4.9e-4) on [−π, π], and `atan` to 4096 ULP. NVIDIA measured 3.4e-7 (EXP-031). **The validated accuracy is a property of NVIDIA's MUFU, not of the portable code**, which is the point of ADR-022. Polynomials built from `+`, `−` and `×` are correctly rounded in WGSL, so they give portable error bounds. That argues for polynomial transcendentals in the polar step on accuracy grounds; on speed grounds it is roughly neutral to positive. WGSL also adopts a finite-math assumption: an implementation may treat NaN-producing operations as undefined. The kernels detect NaN as `x == x`. A bit-pattern test is robust where such folding happens. **[H]** Metal fast-math behaviour in wgpu 30 was not checked.

## 7. Theoretical ceilings and roofline

See [evidence.md §3](evidence.md#3-roofline-of-the-polar-wh-step). In summary:

- **Batch step:** 38.4 ps measured. The perfect-issue bound for the same instruction mix is about 21–25 ps [H]. The MUFU-only bound is about 13–16 ps.
- **Single-step dispatch:** 0.40 ms measured at 10⁶. The DRAM bound is 0.357 ms with today's 160 B and 0.125 ms with the 56 B minimum (state in and out plus constants).
- **Render:** 0.83 ms at 10⁶. The ROP fill ceiling is 123.5 Gpx/s, so a 6×6-pixel sprite per tracer costs about 0.3 ms even at the limit. Histogram display is bounded by atomics, with no fill-rate term.

## 8. Scaling from 10⁶ to 10⁸

See [scaling.md](scaling.md). In short, 10⁷ fails today on the 65535-workgroup dispatch limit, a host-only fix. 10⁸ also fails on the 2 GiB binding limit (`diag` 3.2 GB, the `summary()` transient 3.2 GB) and on sprite rendering. On the current kernel, 10⁸ fits in the 16 GB card (10.8 GB) once the bindings are split. A lean layout needs 4.0–4.8 GB. An 8000-period run at 10⁸ needs about 20 minutes of device time.
