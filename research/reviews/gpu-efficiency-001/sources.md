# Sources

Accessed 2026-12-18. Where a page could not be read verbatim, that is stated.

## Repository evidence (committed, `HEAD` d24b69f)

- `baselines/phase1-gpu-wh.md`: device timestamps, 10⁶ tracers × 400 steps in 15.11 ms. CPU f64 WH at 49.2 ns per tracer-step.
- `baselines/phase2a-viewer.md`: GPU physics ms per step and render ms, interactive and stress.
- `baselines/phase2b-lanes.json`: `wall_s` of the 12 lane runs (10⁶ tracers, 8000.29 periods).
- `baselines/phase0b.md`: all-pairs 3.79e11 pairs/s (EXP-006).
- `research/CATALOG.md`: EXP-007, 010, 011, 013–017, 028–032. ADR-005, 007, 009, 011, 015, 016–019, 022.
- `docs/validation/fp32-precision-protocol.md`: EXP-032 components and pilot facts.
- Code: `crates/cosmos-gpu/src/wh.rs`, `ring.rs` and `context.rs`, `crates/cosmos-viewer/src/sim.rs`, `render.rs` and `main.rs`, `shaders/cosmos-draw/src/lib.rs`, `crates/cosmos-bench/src/lanes.rs`, `crates/cosmos-core/src/scenario.rs`.
- Machine query (read-only): `nvidia-smi --query-gpu=…` reported RTX 5060 Ti, 16311 MiB, PCIe Gen 4 x8 maximum link on this host, 3090 MHz maximum SM clock, 180 W limit, driver 621.47.

## Locked dependency sources (local cargo registry)

- `wgpu-hal-30.0.2/src/vulkan/adapter.rs`: `max_compute_workgroups_per_dimension` is the minimum of Vulkan `maxComputeWorkGroupCount[0..3]`, and `max_storage_buffer_binding_size` is capped at `MAX_I32_BINDING_SIZE`.
- `wgpu-hal-30.0.2/src/auxil/mod.rs`: `MAX_I32_BINDING_SIZE = (1 << 31) - 1`.
- `cubecl-wgpu-0.11.4/src/compiler/wgsl/builtin.rs`: `absolute_pos()` linearises over x, y and z cube positions.
- `cubecl-wgpu-0.11.4/src/backend/base.rs`: WGSL modules are created with `create_shader_module_trusted`, wgpu bounds checks off, and `force_loop_bounding` in checked mode, where CubeCL supplies its own checks.
- `cubecl-wgpu-0.11.4/src/runtime.rs`: `max_cube_count` comes from the adapter's per-dimension limit.

## Hardware and standards

- NVIDIA, *CUDA C++ Best Practices Guide* 13.5, §12.1.1 "Throughput of Native Arithmetic Instructions", <https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/index.html#throughput-of-native-arithmetic-instructions>. Read in the browser with column spans resolved. For cc 12.0: 32-bit FP add/mul/FMA 128, 64-bit FP 2, approximate rcp/rsqrt/lg2/ex2/sin/cos 16, and footnote 11, "2 for float->32-bit integer type (SM > 10.0)".
- Wikipedia, "GeForce RTX 50 series" specification table, RTX 5060 Ti column, <https://en.wikipedia.org/wiki/GeForce_RTX_50_series>: GB206-300, 4608 cores, 36 SMs, 48 ROPs, boost 2.57 GHz, L2 32 MB, 448 GB/s, FP64 0.37 TFLOPS, PCIe 5.0 x8, 180 W. TechPowerUp refused automated access (HTTP 403). Other reviews disagree on ROPs (48 against 64) and on clock labels.
- W3C/GPU for the Web, *WebGPU Shading Language*, editor's draft, <https://gpuweb.github.io/gpuweb/wgsl/>:
  - §15.7.4.1 table: `sin`/`cos` "Absolute error at most 2⁻¹¹ when x is in [−π, π]", `atan` 4096 ULP, `fma` "Inherited from x * y + z", `x / y` 2.5 ULP, `inverseSqrt` 2 ULP.
  - §15.7.5: an implementation "may reassociate operations", and may fuse only if at least as accurate.
  - §15.7.2: no rounding mode specified, and the finite-math assumption.

## Literature and open-source

- H. Rein, D. Tamayo, G. Brown (2019), *High order symplectic integrators for planetary dynamics and their implementation in REBOUND*, MNRAS 489, 4632. arXiv:1907.11335. Eq. 15–21 and §2.3–2.6 were read verbatim. Benchmarks in §4–5 come from a summary only.
- H. Rein, G. Brown, D. Tamayo (2019), *On the accuracy of symplectic integrators for secularly evolving planetary systems*, arXiv:1908.03468 (abstract only): correctors do not improve secular frequencies, while modified kernels and SABAC do.
- J. Wisdom, M. Holman, J. Touma (1996), *Symplectic correctors*, Fields Inst. Commun. 10, 217 (cited via Rein et al. 2019).
- J. Laskar, P. Robutel (2001), *High order symplectic integrators for perturbed Hamiltonian systems*, CeMDA 80, 39 (SABA/SABAC, cited via Rein et al. 2019).
- K. Zhang, B. Gladman (2020), *GLISSE: a GPU-optimized planetary system integrator with application to orbital stability calculations*, arXiv:2011.03484. GPU WH for test particles in f64, with a CPU-precomputed, double-buffered planet log. Close encounters are flagged and the particle deactivated. Many steps per kernel call keep state in registers. Divergence comes from slow Newton convergence.
- S. Grimm, J. Stadel (2014), *The GENGA code*, ApJ 796, 23, arXiv:1404.2324 (GPU hybrid symplectic N-body with test particles).
- M. Schütz, B. Kerbl, M. Wimmer (2021), *Rendering Point Clouds with Compute Shaders and Vertex Order Optimization*, CGF 40(4).
- M. Schütz, B. Kerbl, M. Wimmer (2022), *Software Rasterization of 2 Billion Points in Real Time*, Proc. ACM CGIT 5(3), arXiv:2204.01287. Code: <https://github.com/m-schuetz/compute_rasterizer>.

## Not verified

- No SASS, register count, occupancy, clock during runs or power was observed. Those claims are labelled [H].
- Metal behaviour of wgpu 30 (fast-math, transcendental accuracy, `SHADER_F64` absence) was not checked in source or on hardware.
- The CUDA throughput table describes CUDA PTX instructions. Vulkan SPIR-V compiled by the NVIDIA driver uses the same hardware units, but the instruction selection for WGSL `sin`, division and `atan` is inferred, not observed.
