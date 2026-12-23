# Cosmos research catalog

Generated from the JSON records with `cargo research index`. [Guide](README.md) · [Review protocol](../docs/FRONTIER_REVIEW.md) · [Validation](../docs/SCIENTIFIC_REQUIREMENTS.md)

### [Experiments](#experiments), 49 records

- [EXP-001](#exp-001) · **observed** · Binary sanity calculation before implementation
- [EXP-002](#exp-002) · **passed** · 0A · Circular and eccentric orbit convergence
- [EXP-003](#exp-003) · **passed** · 0A · Plummer force snapshot
- [EXP-004](#exp-004) · **mixed** · 0A · Short ring accuracy and throughput
- [EXP-005](#exp-005) · **passed** · 0B · Shared allocation, offset and rendering
- [EXP-006](#exp-006) · **observed** · 0B · Tiled all-pairs gravity sweep
- [EXP-007](#exp-007) · **mixed** · 1 · Equal-time leapfrog and Wisdom–Holman sweep
- [EXP-008](#exp-008) · **mixed** · 1 · CPU emulation of tracer state precision
- [EXP-009](#exp-009) · **failed** · 1 · Cartesian f32 on the GPU
- [EXP-010](#exp-010) · **passed** · 1 · Polar residual GPU sweep and scaling
- [EXP-011](#exp-011) · **observed** · 2A · Interactive and stress throughput
- [EXP-012](#exp-012) · **observed** · 2A · Visual discovery of narrow bands
- [EXP-013](#exp-013) · **passed** · 2B · Resonance attribution, A1–A5 and A9
- [EXP-014](#exp-014) · **failed** · 2B · A6 representation against CPU f64 WH
- [EXP-015](#exp-015) · **passed** · 2B · A7 short reference comparison
- [EXP-016](#exp-016) · **failed** · 2B · A8 Jacobi drift over time
- [EXP-017](#exp-017) · **mixed** · 2B · E1 matched f32 and f64 distributions
- [EXP-018](#exp-018) · **mixed** · Rotating residual interpolation and controls
- [EXP-019](#exp-019) · **failed** · Longer horizons, repeat seed and frequency grid
- [EXP-020](#exp-020) · **mixed** · Can sparse probes warn in time?
- [EXP-021](#exp-021) · **mixed** · Radial versus two-dimensional adaptive refinement
- [EXP-022](#exp-022) · **failed** · Reactive historical replay spikes
- [EXP-023](#exp-023) · **mixed** · Early and trend-based scheduling under caps
- [EXP-024](#exp-024) · **mixed** · Staged replay queue and head starts
- [EXP-025](#exp-025) · **failed** · Dropping replay on the old schedule
- [EXP-026](#exp-026) · **passed** · Early insertion without history on seven runs
- [EXP-027](#exp-027) · **mixed** · Longer runs, new labels and new moon mass
- [EXP-028](#exp-028) · **passed** · 2A · Dispatch splits, zero steps and moon edits
- [EXP-029](#exp-029) · **passed** · 1–2A · Encounter flags and exceptional trajectories
- [EXP-030](#exp-030) · **observed** · Precision pilot · Native double capability
- [EXP-031](#exp-031) · **observed** · Precision pilot · Hardware trigonometry
- [EXP-032](#exp-032) · **mixed** · Precision attribution and unchanged A6 and A8 retest
- [EXP-033](#exp-033) · **failed** · Close-encounter validation suite and CPU f64 reference
- [EXP-034](#exp-034) · **mixed** · Revised close-encounter reference and qualification
- [EXP-035](#exp-035) · **mixed** · Independent long-horizon ring reference and attribution
- [EXP-036](#exp-036) · **mixed** · Encounter reference revision 3: close passes, fast flybys and an absorbing moon surface
- [EXP-037](#exp-037) · **mixed** · Encounter options D and E: CPU f64 prototypes, reversibility and fallback cost
- [EXP-038](#exp-038) · **mixed** · Input-only symplectic correction of the ring WH integrator through 8000.29 periods
- [EXP-039](#exp-039) · **failed** · Encounter option C: smooth changeover, CPU f64 prototype
- [EXP-040](#exp-040) · **mixed** · Symmetric D: Gauss–Legendre fallback, switching reversibility, certificate observation, bulk accuracy and frame budget
- [EXP-041](#exp-041) · **mixed** · GPU X-D+X-E with the production-grid input corrector (G-B)
- [EXP-042](#exp-042) · **failed** · Sundman-time symmetric fallback for option D: regression, symmetry, cost and confirmation
- [EXP-043](#exp-043) · **failed** · Symmetric D under an absorbing moon surface: qualification, seams and end-to-end cost
- [EXP-044](#exp-044) · **passed** · Milestone 3 · Smooth-ring accuracy of the shipped GPU path at 10k, 100k and 1M
- [EXP-045](#exp-045) · **mixed** · Milestone 3 · Delivered 1080p performance of the release candidate on the RTX 5060 Ti
- [EXP-047](#exp-047) · **passed** · Milestone 4A · Timeline seeking performance and million-tracer release qualification
- [EXP-048](#exp-048) · **observed** · Incumbent defect: a GPU ring dispatch ending at a multiple of 2^32 steps executes no steps (mitigated by ADR-035, not fixed)
- [EXP-050](#exp-050) · **mixed** · Guarded session limit before 2^32-1 (W-H): an explicit, recoverable refusal that mitigates EXP-048 without changing the shipped kernels
- [EXP-055](#exp-055) · **passed** · Steps about the moons on rings and moons that were not used to find them

### [Architecture decisions](#architecture-decisions), 48 records

- [ADR-001](#adr-001) · **accepted** · Optimize physical accuracy per unit of work
- [ADR-002](#adr-002) · **accepted** · Author host, kernels and draw shaders in Rust
- [ADR-003](#adr-003) · **accepted** · Keep independent CPU f64 references
- [ADR-004](#adr-004) · **accepted** · Split ownership by interaction model
- [ADR-005](#adr-005) · **accepted** · Share one wgpu device with CubeCL
- [ADR-006](#adr-006) · **deferred** · Keep all-pairs as a reference for mutual forces
- [ADR-007](#adr-007) · **accepted** · Use fixed-step Wisdom–Holman for the smooth ring
- [ADR-008](#adr-008) · **rejected** · Cartesian f32 as the default ring state
- [ADR-009](#adr-009) · **provisional** · Represent ring tracers as polar residuals
- [ADR-010](#adr-010) · **accepted** · Keep physics ticks independent of presentation
- [ADR-011](#adr-011) · **accepted** · Draw persistent state and restrict readbacks
- [ADR-012](#adr-012) · **accepted** · Separate resonance evidence from solver trust
- [ADR-013](#adr-013) · **provisional** · Limit quantitative claims by observable and duration
- [ADR-014](#adr-014) · **deferred** · Detect close approaches before automating fallback
- [ADR-015](#adr-015) · **deferred** · Defer independent clocks and block stepping
- [ADR-016](#adr-016) · **superseded** · Evaluate adaptive reconstruction off the production path
- [ADR-017](#adr-017) · **superseded** · Bound historical replay as a reference policy
- [ADR-018](#adr-018) · **superseded** · Test early synthesis without replay
- [ADR-019](#adr-019) · **deferred** · Separate collisions and collective gravity
- [ADR-020](#adr-020) · **deferred** · Gate fragmentation, hydrodynamics and changing resolution
- [ADR-021](#adr-021) · **deferred** · Preserve a path to persistent worlds and a game
- [ADR-022](#adr-022) · **accepted** · Qualify each hardware path separately
- [ADR-023](#adr-023) · **accepted** · Preserve evidence and allow future architectural challenges
- [ADR-024](#adr-024) · **accepted** · Keep wh_polar as the default ring kernel; hold X-D+X-E as opt-in
- [ADR-025](#adr-025) · **superseded** · Defer encounter solver selection to architectural review
- [ADR-026](#adr-026) · **accepted** · Configurable physical moon radius with an absorbing surface for tracers
- [ADR-027](#adr-027) · **superseded** · Encounter handling: D and E prototypes not adopted; prototype option C next
- [ADR-028](#adr-028) · **deferred** · Encounter handling after D, E and C prototypes: tradeoff for review
- [ADR-029](#adr-029) · **deferred** · Symmetric D: reversible fallback works; near-collision robustness and seam scope go to review
- [ADR-030](#adr-030) · **accepted** · Close adaptive reconstruction for the first production milestone
- [ADR-031](#adr-031) · **provisional** · Prioritize reproducible ring playback before expanding the solver
- [ADR-032](#adr-032) · **superseded** · Release configuration: 100k tracers full, 1M tracers limited interactive, on the qualified Windows RTX stack
- [ADR-033](#adr-033) · **accepted** · Release configuration after Milestone 4A: A′+A+B+D+F seek path, full release at 10k, 100k and 1M tracers on the qualified Windows RTX stack
- [ADR-035](#adr-035) · **accepted** · Guarded session limit before 2^32-1 (W-H): mitigate EXP-048 by an explicit, recoverable refusal
- [ADR-036](#adr-036) · **accepted** · Match research process to what the result is used for
- [ADR-037](#adr-037) · **superseded** · Allow moon dragging as a labelled exploratory mode
- [ADR-038](#adr-038) · **accepted** · Allow throwing the moon, and mark close tracers instead of removing them
- [ADR-039](#adr-039) · **accepted** · Run rings above 1 million tracers with a compact kernel that draws light into the image
- [ADR-040](#adr-040) · **accepted** · Up to eight moons that pull on each other and merge on contact
- [ADR-041](#adr-041) · **accepted** · Go back in a live run by replaying its own record
- [ADR-042](#adr-042) · **accepted** · A separate ring patch where particles collide and attract
- [ADR-043](#adr-043) · **provisional** · Solid moons: ring particles splash off a moon by a simple rule
- [ADR-044](#adr-044) · **accepted** · Pack large rings' orbits and hand long work to the GPU in short submissions
- [ADR-045](#adr-045) · **accepted** · Make large rings on threads beside the running one
- [ADR-046](#adr-046) · **accepted** · Step about a moon when a tracer comes close to it
- [ADR-047](#adr-047) · **accepted** · Gravity on a mesh in the ring patch, chosen by how long a step takes
- [ADR-050](#adr-050) · **accepted** · A boulder to throw into the ring patch
- [ADR-053](#adr-053) · **accepted** · A moon may be pushed while it is farther out than 1.0

### [Assumptions](#assumptions), 12 records

- [ASM-001](#asm-001) · **supported** · The reference resolves the tested observables
- [ASM-002](#asm-002) · **limited** · Tracers have no backreaction
- [ASM-003](#asm-003) · **limited** · Device and allocator behavior transfers within the tested stack
- [ASM-004](#asm-004) · **limited** · A central Kepler drift dominates the smooth ring
- [ASM-005](#asm-005) · **limited** · A bounded residual frame retains the short lunar signal
- [ASM-006](#asm-006) · **refuted** · Short passes imply trusted amplitudes through 8000 periods
- [ASM-007](#asm-007) · **limited** · A Jacobi invariant is available
- [ASM-008](#asm-008) · **limited** · Smooth residual fields can save GPU time
- [ASM-009](#asm-009) · **limited** · Probe errors predict unresolved detail
- [ASM-010](#asm-010) · **open** · The interactive result generalizes to sustained play
- [ASM-011](#asm-011) · **refuted** · GPU f32 arithmetic behaves as written
- [ASM-012](#asm-012) · **limited** · A point-mass moon suffices for encounter validation

## Experiments

### EXP-001

**Binary sanity calculation before implementation** · 2026-12-17 · observed · [record](../research/experiments/EXP-001.json)

**Result** Ten periods at 128, 256 and 512 steps gave peak separation errors 0.0506374, 0.0126692 and 0.00316787. Energy error was just 1.45e-6 even on the coarsest mesh.

**Why** Phase can diverge while energy looks excellent.

**Alternatives** Monitor energy alone.

**Limits** Illustrative independent arithmetic. Original executable unavailable.

**Revisit** Check a new integrator against the analytic orbit.

**Design** retrospective. Repeat the circular experiment with EXP-002 and compare the relative-vector errors to section 1 of the archived plan.

**Depends on** [ASM-001](#asm-001)

**Used by** [ADR-001](#adr-001) · [EXP-002](#exp-002)

**Evidence** [PLAN.md](../research/archive/plan/PLAN.md)

**Git** `1754b4c291`

### EXP-002

**0A · Circular and eccentric orbit convergence** · 2026-12-17 · passed · [record](../research/experiments/EXP-002.json)

**Result** All eight binary gates passed. Circular refinement ratios were 3.9969 and 3.9993. At e = 0.5 the 2048-step peak error was about 0.004218.

**Why** Use exact motion, unwrapped phase, center of mass and conserved quantities to expose integration mistakes.

**Alternatives** Single resolution or energy-only checks.

**Limits** Isolated binaries exclude third-body encounters.

**Revisit** Require the same convergence after any force or timestep change.

**Design** engineering. Run the complete run suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-002`

**Depends on** [EXP-001](#exp-001)

**Used by** [ADR-003](#adr-003) · [EXP-004](#exp-004)

**Evidence** [phase0a.md](../baselines/phase0a.md) · [phase0a.json](../baselines/phase0a.json)

**Git** `1754b4c291` → `aff962a5bd`

### EXP-003

**0A · Plummer force snapshot** · 2026-12-17 · passed · [record](../research/experiments/EXP-003.json)

**Result** 1024 bodies, seed 20261217, softening 1/128, hash 7a82eae67f9c1abe. Maximum relative force disagreement 3.96e-15 and normalized net force 2.01e-17.

**Why** Reverse the accumulation order and independently gather forces to expose pairing mistakes.

**Alternatives** Check only total momentum.

**Limits** A force snapshot says nothing about equilibrium over time.

**Revisit** Repeat when changing seed generation, ordering or softening.

**Design** engineering. Run the complete run suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-003`

**Depends on** [ASM-001](#asm-001)

**Used by** [ADR-003](#adr-003) · [EXP-006](#exp-006)

**Evidence** [phase0a.md](../baselines/phase0a.md) · [phase0a.json](../baselines/phase0a.json)

**Git** `1754b4c291` → `aff962a5bd`

### EXP-004

**0A · Short ring accuracy and throughput** · 2026-12-17 · mixed · [record](../research/experiments/EXP-004.json)

**Result** For 1024 tracers over three inner periods, leapfrog at 512 steps reached p99 9.29e-4 against refined RK4. One million cost about 7.96 ns per tracer-step. The faster 128-step setting missed accuracy.

**Why** Check the short orbit and establish a single-thread cost before GPU work.

**Alternatives** Extrapolate from the force snapshot.

**Limits** Different duration from the ten-moon-period gate. No backreaction.

**Revisit** Repeat on the full duration and measure the moon signal.

**Design** engineering. Run the complete run suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-004`

**Depends on** [ASM-002](#asm-002) · [EXP-002](#exp-002)

**Used by** [ADR-003](#adr-003) · [EXP-007](#exp-007)

**Evidence** [phase0a.md](../baselines/phase0a.md) · [phase0a.json](../baselines/phase0a.json)

**Git** `1754b4c291` → `aff962a5bd`

### EXP-005

**0B · Shared allocation, offset and rendering** · 2026-12-17 · passed · [record](../research/experiments/EXP-005.json)

**Result** 1000 computed points rendered with zero wrong pixels out of 65536 at a 64-byte allocation offset. Handoff added no buffers. Steady-state accounting found zero host traffic. A clean shader rebuild was reported byte-identical.

**Why** Exercise allocation lifetime and binding alignment end to end on one Vulkan device.

**Alternatives** Direct vertex binding was unavailable. A staging copy or GPU repack would add traffic.

**Limits** No independent GPU capture. Windows RTX 5060 Ti only.

**Revisit** Retest after backend, allocator, shader or driver changes.

**Design** engineering. Run the complete gpu suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-005`

**Depends on** [ASM-003](#asm-003)

**Used by** [ADR-002](#adr-002) · [ADR-005](#adr-005) · [ADR-022](#adr-022) · [EXP-011](#exp-011)

**Evidence** [phase0b.md](../baselines/phase0b.md) · [phase0b.json](../baselines/phase0b.json)

**Git** `54c115da4c` → `2ff3bbf6e9`

### EXP-006

**0B · Tiled all-pairs gravity sweep** · 2026-12-17 · observed · [record](../research/experiments/EXP-006.json)

**Result** At N from 1024 to 262144 maximum relative error rose from about 1.9e-6 to 2.64e-5. At the largest size device time was about 181 ms and throughput 3.79e11 pairs/s.

**Why** Compare f32 forces to CPU f64 and separate device time from wall time.

**Alternatives** Compensated or per-tile partial accumulation remains unmeasured.

**Limits** One CPU thread with large-N extrapolations. A tracer step has a different cost model.

**Revisit** Retest error tails and cancellation before adding mutual gravity.

**Design** engineering. Run the complete gpu suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-006`

**Depends on** [EXP-003](#exp-003) · [ASM-003](#asm-003)

**Used by** [ADR-006](#adr-006)

**Evidence** [phase0b.md](../baselines/phase0b.md) · [phase0b.json](../baselines/phase0b.json)

**Git** `54c115da4c` → `2ff3bbf6e9`

### EXP-007

**1 · Equal-time leapfrog and Wisdom–Holman sweep** · 2026-12-18 · mixed · [record](../research/experiments/EXP-007.json)

**Result** Over ten moon periods with 1024 tracers, WH at nominal 8 passed position and failed moon response at 2.77%. At 16 it passed both at p99 0.000163 and 0.671%. Leapfrog needed 2048 for both. WH cost about 16 times less at matched gates.

**Why** Refined RK4 and matched outputs separate integration error from the small perturbation. The no-moon control reached roundoff.

**Alternatives** A position-only cutoff favored a misleading 32-fold comparison.

**Limits** Smooth planar fixture only. Close-pass detection does not resolve flybys.

**Revisit** Repeat with eccentric or crossing orbits before generalizing.

**Design** engineering. Run the complete integrators suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-007`

**Depends on** [EXP-004](#exp-004) · [ASM-004](#asm-004)

**Used by** [ADR-007](#adr-007) · [EXP-008](#exp-008) · [EXP-029](#exp-029) · [EXP-044](#exp-044)

**Evidence** [phase1-integrators.md](../baselines/phase1-integrators.md) · [phase1-integrators.json](../baselines/phase1-integrators.json)

**Git** `c3ed28573c` → `f1ec472716`

### EXP-008

**1 · CPU emulation of tracer state precision** · 2026-12-18 · mixed · [record](../research/experiments/EXP-008.json)

**Result** At nominal 16 steps Cartesian f32 passed position but missed the moon response at 7.43% and 8.32%. Polar residual f32 reached 0.671% and 0.693% on the same seeds.

**Why** Resolve a small perturbation on top of large nearly circular motion before writing a device kernel.

**Alternatives** Cartesian storage and smaller steps.

**Limits** CPU arithmetic only. Prefilled metadata cannot establish device convergence or encounters.

**Revisit** Confirm both forms on the real device.

**Design** exploratory. Run cargo run --release --locked --manifest-path research/archive/precision/Cargo.toml and repeat appending -- 83001737. Compare run1.txt and run2.txt.

**Depends on** [EXP-007](#exp-007) · [ASM-005](#asm-005)

**Used by** [ADR-008](#adr-008) · [EXP-009](#exp-009)

**Evidence** [README.md](../research/archive/precision/README.md) · [precision](../research/archive/precision) · [verification.md](../research/archive/import/verification.md)

**Git** `f1ec472716`

### EXP-009

**1 · Cartesian f32 on the GPU** · 2026-12-18 · failed · [record](../research/experiments/EXP-009.json)

**Result** At nominal 16 the two seeds gave about 1.99% and 1.95% position error and 15.2% and 15.9% moon error. Refinement worsened accuracy.

**Why** Test whether the CPU emulation predicts actual device behavior.

**Alternatives** Reduce timestep or store orbital residuals.

**Limits** The device discrepancy has no isolated cause here.

**Revisit** Reopen with precision or arithmetic changes and run both seeds.

**Design** engineering. Run the complete gpu-wh suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-009`

**Depends on** [EXP-008](#exp-008) · [ASM-003](#asm-003)

**Used by** [ADR-008](#adr-008) · [EXP-010](#exp-010)

**Evidence** [phase1-gpu-wh.md](../baselines/phase1-gpu-wh.md) · [phase1-gpu-wh.json](../baselines/phase1-gpu-wh.json)

**Git** `274ee3e84e` → `212b85c53c`

### EXP-010

**1 · Polar residual GPU sweep and scaling** · 2026-12-18 · passed · [record](../research/experiments/EXP-010.json)

**Result** At nominal 8 the signal error was 2.77% and 2.85%. At 16 it fell to 0.671% and 0.689%. At 1M a 1024 sample gave p99 0.000148 and 0.673% response error. Ten periods took 15.11 ms device and about 24 ms wall.

**Why** Check both RK4 physics error and CPU WH representation error, then scale passing settings.

**Alternatives** Cartesian f32 and excessive refinement.

**Limits** About 76 MB and 94 ms initial upload excluded. Small dispatch timings are noisy. Ten periods only.

**Revisit** Validate long-run distributions and actual presentation timing.

**Design** engineering. Run the complete gpu-wh suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-010`

**Depends on** [EXP-009](#exp-009) · [ASM-005](#asm-005)

**Used by** [ADR-009](#adr-009) · [EXP-011](#exp-011) · [EXP-028](#exp-028) · [EXP-029](#exp-029) · [EXP-044](#exp-044)

**Evidence** [phase1-gpu-wh.md](../baselines/phase1-gpu-wh.md) · [phase1-gpu-wh.json](../baselines/phase1-gpu-wh.json)

**Git** `274ee3e84e` → `212b85c53c`

### EXP-011

**2A · Interactive and stress throughput** · 2026-12-18 · observed · [record](../research/experiments/EXP-011.json)

**Result** 1080p, 1M, HUD, AutoNoVsync, three 20 s runs after warmup. Interactive 961–996 FPS and stress 663–700 FPS at 100 moon periods/s. A single 859.06 ms hitch survived a good p99.

**Why** Measure rendering, scheduling and simulation together.

**Alternatives** Device-only timing or FPS without simulated speed.

**Limits** Shorter than the planned five 30 s release trials. One machine and a large outlier.

**Revisit** Repeat full trials with latency traces, memory and board power.

**Design** engineering. Run the complete viewer suite from the repository root and compare the recorded rows at matched settings.

**Isolated run** `cargo research run EXP-011`

**Depends on** [EXP-010](#exp-010) · [EXP-005](#exp-005)

**Used by** [ADR-010](#adr-010) · [ADR-011](#adr-011) · [ADR-022](#adr-022) · [EXP-012](#exp-012) · [EXP-045](#exp-045)

**Evidence** [phase2a-viewer.md](../baselines/phase2a-viewer.md) · [phase2a-viewer.json](../baselines/phase2a-viewer.json) · [phase2a-viewer.png](../baselines/phase2a-viewer.png)

**Git** `5c3b895435` → `ae2074f7b0`

### EXP-012

**2A · Visual discovery of narrow bands** · 2026-12-18 · observed · [record](../research/experiments/EXP-012.json)

**Result** A viewer observation near 7575 periods suggested lanes around 0.74, 0.77 and 0.82. Those rough readings motivated a quantitative test.

**Why** Distinguish resonances from color mapping, finite sampling and numerical artifacts.

**Alternatives** Infer radii from the screenshot.

**Limits** Exploratory observation only. The archived viewer image illustrates the renderer. It is not a calibrated profile.

**Revisit** Predict centers before analyzing a fresh seed and a shifted moon.

**Design** exploratory. See the observation in the validation report. Use EXP-013 for the quantitative test. Exact camera state was not retained.

**Depends on** [EXP-011](#exp-011)

**Used by** [EXP-013](#exp-013)

**Evidence** [phase2a-viewer.md](../baselines/phase2a-viewer.md) · [phase2a-viewer.json](../baselines/phase2a-viewer.json) · [phase2a-viewer.png](../baselines/phase2a-viewer.png) · [ring-lanes.md](../docs/validation/ring-lanes.md)

**Git** `5c3b895435` → `ae2074f7b0` → `01ca0798cd`

### EXP-013

**2B · Resonance attribution, A1–A5 and A9** · 2026-12-18 · passed · [record](../research/experiments/EXP-013.json)

**Result** Twelve runs of one million tracers each through 8000 periods supported 2:1, 3:2 and 4:3. Radial deficits around 43–45% moved with moon radius and had eccentricity peaks. P5 was partial with smaller semimajor-axis deficits of 24–36%.

**Why** Use seeds, controls, timestep and moon-radius changes to test a physical explanation.

**Alternatives** Numerical alias, random holes, complete clearing or a claim for the extra 6:5 candidate.

**Limits** Applies to attribution only. The report documents the 7:5 and 7:4 arithmetic corrections and protocol deviations.

**Revisit** Repeat after any solver change with the same controls.

**Design** preregistered. Run the full registered suite and inspect the criterion in the generated JSON. This is a long GPU workload.

**Isolated run** `cargo research run EXP-013`

**Depends on** [EXP-012](#exp-012) · [ASM-002](#asm-002)

**Used by** [ADR-012](#adr-012) · [EXP-014](#exp-014) · [EXP-015](#exp-015) · [EXP-016](#exp-016) · [EXP-035](#exp-035)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### EXP-014

**2B · A6 representation against CPU f64 WH** · 2026-12-18 · failed · [record](../research/experiments/EXP-014.json)

**Result** At 3:2 mean eccentricity shifted roughly −10% near 4000 periods and −6% at 8000. Subset p99 relative semimajor-axis difference reached 0.000405 against 0.0001.

**Why** A stable lane center can conceal a changing distribution.

**Alternatives** Accept visually stable centers alone.

**Limits** This identifies disagreement without isolating timestep or representation error.

**Revisit** Vary arithmetic at fixed timestep before varying timestep again.

**Design** preregistered. Run the full registered suite and inspect the criterion in the generated JSON. This is a long GPU workload.

**Isolated run** `cargo research run EXP-014`

**Depends on** [EXP-013](#exp-013) · [ASM-006](#asm-006)

**Used by** [ADR-012](#adr-012) · [ADR-032](#adr-032) · [EXP-017](#exp-017) · [EXP-032](#exp-032) · [EXP-035](#exp-035) · [EXP-038](#exp-038) · [EXP-044](#exp-044)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### EXP-015

**2B · A7 short reference comparison** · 2026-12-18 · passed · [record](../research/experiments/EXP-015.json)

**Result** The independently integrated subset cleared the declared RK4 comparison through 2000 periods.

**Why** Compare sampled trajectories to a separate method.

**Alternatives** Rely only on a self-refinement comparison.

**Limits** No RK4 certification past 2000 periods or for all tracers.

**Revisit** Extend the reference window with independently converged samples.

**Design** preregistered. Run the full registered suite and inspect the criterion in the generated JSON. This is a long GPU workload.

**Isolated run** `cargo research run EXP-015`

**Depends on** [EXP-013](#exp-013) · [ASM-001](#asm-001)

**Used by** [ADR-012](#adr-012) · [EXP-017](#exp-017)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### EXP-016

**2B · A8 Jacobi drift over time** · 2026-12-18 · failed · [record](../research/experiments/EXP-016.json)

**Result** Median GPU drift grew from 4.79e-8 near 1000 periods to 2.02e-7 at 8000, about 4.2 times versus the allowed factor of two. Absolute limits alone passed. CPU median passed.

**Why** A duplicated rounding bias can grow with the number of steps.

**Alternatives** Waive the ratio or project every step onto the invariant.

**Limits** Applies to the fixed circular model only. Mechanism remains open.

**Revisit** Localize the drift, then retest A6 and A8 without projection.

**Design** preregistered. Run the full registered suite and inspect the criterion in the generated JSON. This is a long GPU workload.

**Isolated run** `cargo research run EXP-016`

**Depends on** [EXP-013](#exp-013) · [ASM-006](#asm-006) · [ASM-007](#asm-007)

**Used by** [ADR-012](#adr-012) · [EXP-017](#exp-017) · [EXP-031](#exp-031) · [EXP-032](#exp-032) · [EXP-035](#exp-035) · [EXP-038](#exp-038)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### EXP-017

**2B · E1 matched f32 and f64 distributions** · 2026-12-18 · mixed · [record](../research/experiments/EXP-017.json)

**Result** On 200k matched tracers, profile RMS difference grew from 0.42% at 2000 to 3.51% at 8000 periods. The late 3:2 centers were one bin apart, 0.7635 and 0.7625, with 46.5% versus 40.4% depths.

**Why** Separate implementation disagreement from the original subset comparison.

**Alternatives** Interpret the long GPU run as quantitatively converged.

**Limits** Post-hoc. The shared WH method can have shared bias. No universal 1% horizon.

**Revisit** Rerun with an alternative precision scheme and blind seeds.

**Design** post-hoc. Repeat the post-hoc matched subset and compare profiles at identical epochs.

**Isolated run** `cargo research run EXP-017`

**Depends on** [EXP-014](#exp-014) · [EXP-015](#exp-015) · [EXP-016](#exp-016)

**Used by** [ADR-013](#adr-013) · [EXP-032](#exp-032)

**Evidence** [e1-results.md](../docs/validation/ring-lanes/e1-results.md) · [phase2b-lanes-e1.json](../baselines/phase2b-lanes-e1.json) · [fig10-e1-f32-vs-f64.svg](../docs/validation/ring-lanes/fig10-e1-f32-vs-f64.svg) · [fig11-e1-eccentricity.svg](../docs/validation/ring-lanes/fig11-e1-eccentricity.svg)

**Git** `bb56d27ddc` → `01ca0798cd`

### EXP-018

**Rotating residual interpolation and controls** · 2026-12-17 · mixed · [record](../research/experiments/EXP-018.json)

**Result** At ten periods a 129 × 64 grid on 4096 unseen labels reduced p99 position error from 1.638% raw to 0.0121% residual. Ignoring the moon gave 1.942%. A fitted spline also improved error about 74-fold.

**Why** Subtract analytic circular motion and fit a smaller smoother field.

**Alternatives** Interpolate full positions or use Kepler motion alone.

**Limits** The 136-fold improvement is in error at fixed grid size. No timing or density gate.

**Revisit** Compare total GPU cost and validate velocities and density.

**Design** exploratory. Use the six Python commands and pinned historical versions in the archived README. Compare stdout to the saved text.

**Depends on** [ASM-008](#asm-008)

**Used by** [ADR-016](#adr-016) · [EXP-019](#exp-019)

**Evidence** [Cosmos-GPU-research.md](../research/archive/ring/Cosmos-GPU-research.md) · [ring](../research/archive/ring)

### EXP-019

**Longer horizons, repeat seed and frequency grid** · 2026-12-17 · failed · [record](../research/experiments/EXP-019.json)

**Result** At 25 periods local interpolation reached about 0.294%, the repeat 0.289%, and the frequency grid 0.175%, all above 0.1%. A heavier moon broke the original grid by ten periods.

**Why** Look for failure as differential rotation creates smaller features.

**Alternatives** Redistribute to 257 × 32 uniform in frequency.

**Limits** Spacing and aspect ratio changed together.

**Revisit** Adapt in both initial radius and angle.

**Design** exploratory. Use the six Python commands and pinned historical versions in the archived README. Compare stdout to the saved text.

**Depends on** [EXP-018](#exp-018)

**Used by** [ADR-016](#adr-016) · [EXP-020](#exp-020)

**Evidence** [Cosmos-GPU-research.md](../research/archive/ring/Cosmos-GPU-research.md) · [ring](../research/archive/ring)

### EXP-020

**Can sparse probes warn in time?** · 2026-12-17 · mixed · [record](../research/experiments/EXP-020.json)

**Result** With 256 probes, a 0.075% alarm caught about 99% and 96.8% by first failure. Waiting for 0.1% caught only 51% and 61.9%.

**Why** Reserve blind audit labels while subsampling controls, sweeping 64, 256 and 512 probes and three rules.

**Alternatives** Use any exceedance or a late p99 alarm.

**Limits** 1000 overlapping samples per condition from two physical runs. No independent reliability estimate.

**Revisit** Test rare outliers across new physical conditions and within orbits.

**Design** exploratory. Copy probes.py to a scratch directory before running python probes.py 0.00001 and python probes.py 0.0001 there. Compare arrays and CSV values.

**Depends on** [EXP-019](#exp-019) · [ASM-009](#asm-009)

**Used by** [ADR-016](#adr-016) · [EXP-021](#exp-021)

**Evidence** [Ring-warning-test.md](../research/archive/warning/Ring-warning-test.md) · [warning](../research/archive/warning)

### EXP-021

**Radial versus two-dimensional adaptive refinement** · 2026-12-17 · mixed · [record](../research/experiments/EXP-021.json)

**Result** Radial-only failed at light orbits 94 and 86 and heavy 15 and 11. Up to 1025 × 128 passed both repeats through 100 and 30. Modeled savings were roughly 46–53% versus dense integration.

**Why** 16 bands, 512 probes and 8192 independent audit labels expose anisotropic errors.

**Alternatives** Fixed resolution or 513 × 128, which also failed.

**Limits** Integer-orbit checkpoints and modeled integration work only.

**Revisit** Account for concentrated replay, memory and readout cost.

**Design** exploratory. Run ./research/archive/adaptive/reproduce.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-020](#exp-020) · [ASM-008](#asm-008)

**Used by** [ADR-016](#adr-016) · [EXP-022](#exp-022)

**Evidence** [Adaptive-rings.md](../research/archive/adaptive/Adaptive-rings.md) · [adaptive](../research/archive/adaptive) · [verification.md](../research/archive/import/verification.md)

### EXP-022

**Reactive historical replay spikes** · 2026-12-17 · failed · [record](../research/experiments/EXP-022.json)

**Result** At orbit 49 the controller needed 536000 trajectory-orbits from a starting active count of 31104, about 17.23 times normal work.

**Why** New trajectories integrated from their origin create a burst even with good average work.

**Alternatives** Assess cumulative savings alone.

**Limits** This is a modeled peak, never a measured GPU stall.

**Revisit** Try forecasting and bounded work queues.

**Design** exploratory. Run ./research/archive/adaptive/reproduce.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-021](#exp-021)

**Used by** [ADR-017](#adr-017) · [EXP-023](#exp-023)

**Evidence** [Adaptive-rings.md](../research/archive/adaptive/Adaptive-rings.md) · [adaptive](../research/archive/adaptive)

### EXP-023

**Early and trend-based scheduling under caps** · 2026-12-17 · mixed · [record](../research/experiments/EXP-023.json)

**Result** Across 390 checkpoints the 2× cap alone missed 251 and an early trend policy missed six. With 2.5× and 100000 ceilings both trend and threshold passed with 7.38% and 8.60% extra work.

**Why** Separate the value of prediction from simply dropping work.

**Alternatives** Reactive control and relaxed cap alone, which missed 40.

**Limits** Six correlated runs. The worst trend miss distance for any individual point was 1.98%.

**Revisit** Seek a tighter work budget at matched accuracy.

**Design** exploratory. Run ./research/archive/prediction/rerun.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-022](#exp-022) · [ASM-009](#asm-009)

**Used by** [ADR-017](#adr-017) · [EXP-024](#exp-024)

**Evidence** [Predictive-refinement.md](../research/archive/prediction/Predictive-refinement.md) · [prediction](../research/archive/prediction) · [verification.md](../research/archive/import/verification.md)

### EXP-024

**Staged replay queue and head starts** · 2026-12-17 · mixed · [record](../research/experiments/EXP-024.json)

**Result** Preparing the first level over 12 periods with headstart90k passed 440/440 at 2× and 90000 peak, 29547776 total and peak p99 0.09181%. Stage180 used more total work and stage150 missed 23.

**Why** Prioritize observed probe error and compare absolute and relative peak work.

**Alternatives** Reactive and trend policies plus staged queue variants.

**Limits** Trajectory-orbits exclude scheduling, interpolation and graphics.

**Revisit** Use this passing controller as the matched replay baseline.

**Design** exploratory. Run ./research/archive/queue/replay.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-023](#exp-023)

**Used by** [ADR-017](#adr-017) · [EXP-025](#exp-025)

**Evidence** [Replay-queue.md](../research/archive/queue/Replay-queue.md) · [queue](../research/archive/queue) · [verification.md](../research/archive/import/verification.md)

### EXP-025

**Dropping replay on the old schedule** · 2026-12-18 · failed · [record](../research/experiments/EXP-025.json)

**Result** Uncorrected insertion failed 103/130 and adding only a Jacobi speed correction failed 53. Keeping the old activation schedule missed 129/440.

**Why** Isolate whether interpolated initial states can replace history.

**Alternatives** Wider parent stencils or earlier birth.

**Limits** Correction assumes an unchanged rotating potential and cannot recover a wrong phase.

**Revisit** Vary insertion width, trigger, grid and readout separately.

**Design** exploratory. Run ./research/archive/birth/no-replay.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-024](#exp-024) · [ASM-007](#asm-007)

**Used by** [ADR-018](#adr-018) · [EXP-026](#exp-026)

**Evidence** [Replay-free-rings.md](../research/archive/birth/Replay-free-rings.md) · [birth](../research/archive/birth)

### EXP-026

**Early insertion without history on seven runs** · 2026-12-18 · passed · [record](../research/experiments/EXP-026.json)

**Result** With a 0.0075% trigger, wider parents, speed correction, extra angular resolution in the outer quarter and 8 × 8 readout, all 440 checkpoints passed. Peak p99 0.02594%, worst 0.545%, 27718784 total trajectory-orbits, 6.2% below replay and 82752 peak.

**Why** Control inherited state error before it grows. Compare split, capped, wider and earlier variants.

**Alternatives** Replay queue or wide insertion everywhere.

**Limits** Tuned after an extension. Exploratory CPU result. Readout, synthesis and GPU scheduling costs excluded.

**Revisit** Compare to direct WH with blinded seeds, equal observables and end-to-end costs.

**Design** exploratory. Run ./research/archive/birth/no-replay.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-025](#exp-025) · [ASM-008](#asm-008)

**Used by** [ADR-018](#adr-018) · [EXP-027](#exp-027)

**Evidence** [Replay-free-rings.md](../research/archive/birth/Replay-free-rings.md) · [birth](../research/archive/birth) · [verification.md](../research/archive/import/verification.md)

### EXP-027

**Longer runs, new labels and new moon mass** · 2026-12-18 · mixed · [record](../research/experiments/EXP-027.json)

**Result** 4 × 4 readout failed at 103 and even dense split integration failed at 106. Wider readout alone failed at 123. The early trigger passed both 125-period tests and a 40-period mass ratio 0.00005 run. Fresh-seed worst error reached 2.60%.

**Why** Use a finer reference and a dense control to separate readout from integration error.

**Alternatives** Always integrate the full grid or rely on p99 alone.

**Limits** Overlapping extensions. The first extension informed tuning. Large individual errors remain.

**Revisit** Add local safeguards and measure a fresh long-run distribution.

**Design** exploratory. Run ./research/archive/birth/no-replay.ps1 in PowerShell for full CSV comparisons. Add -Smoke for a short check.

**Depends on** [EXP-026](#exp-026) · [ASM-009](#asm-009)

**Used by** [ADR-018](#adr-018)

**Evidence** [Replay-free-rings.md](../research/archive/birth/Replay-free-rings.md) · [birth](../research/archive/birth)

### EXP-028

**2A · Dispatch splits, zero steps and moon edits** · 2026-12-18 · passed · [record](../research/experiments/EXP-028.json)

**Result** The regression tests bound split-dispatch position differences below 1e-6 and relative position error after a tick-150 moon mass edit below 5e-6 against CPU WH. A spurious zero-step half kick was fixed.

**Why** Compare identical ticks through uneven dispatches and an edited orbit against both edited and unchanged references.

**Alternatives** Assume matching frame counts imply matching physics.

**Limits** 512 labels and one edit sequence. The tests bound differences without recording exact maxima.

**Revisit** Rerun on changes to the ephemeris, scheduler, pause or dispatch boundaries.

**Design** engineering. Use cargo research validate gpu. Inspect crates/cosmos-gpu/tests/ring.rs and wh.rs and the reference comparison tests at the listed commits. The baseline supplies hardware context. See the import verification for the named test outcomes.

**Depends on** [EXP-010](#exp-010)

**Used by** [ADR-010](#adr-010) · [ADR-031](#adr-031)

**Evidence** [phase2a-viewer.md](../baselines/phase2a-viewer.md) · [verification.md](../research/archive/import/verification.md)

**Git** `c3ed28573c` → `274ee3e84e` → `5c3b895435`

### EXP-029

**1–2A · Encounter flags and exceptional trajectories** · 2026-12-18 · passed · [record](../research/experiments/EXP-029.json)

**Result** Reference tests cover flybys between endpoints. GPU tests flag a close tracer and an unbound case, including reduced diagnostics.

**Why** A quiet nominal run cannot show that exceptional states are detected.

**Alternatives** Check only endpoint distance or visually inspect the ring.

**Limits** No certification of fallback, missed events across all speeds or deflection accuracy.

**Revisit** Require converged flyby outcomes before enabling a crossing moon.

**Design** engineering. Use cargo research validate gpu. Inspect crates/cosmos-gpu/tests/ring.rs and wh.rs and the reference comparison tests at the listed commits. The baseline supplies hardware context. See the import verification for the named test outcomes.

**Depends on** [EXP-007](#exp-007) · [EXP-010](#exp-010)

**Used by** [ADR-014](#adr-014) · [ADR-031](#adr-031) · [EXP-033](#exp-033)

**Evidence** [phase2a-viewer.md](../baselines/phase2a-viewer.md) · [verification.md](../research/archive/import/verification.md)

**Git** `c3ed28573c` → `274ee3e84e` → `5c3b895435`

### EXP-030

**Precision pilot · Native double capability** · 2026-12-18 · observed · [record](../research/experiments/EXP-030.json)

**Result** The RTX 5060 Ti Vulkan adapter exposed SHADER_F64. A CubeCL double-precision arithmetic kernel compiled and executed.

**Why** Determine whether this GPU can isolate individual error sources with native doubles.

**Alternatives** CPU-only emulation or split f32 arithmetic.

**Limits** Protocol-reported pilot. No portable performance claim or archived raw dispatch here.

**Revisit** Repeat capability and correctness checks per target before relying on the diagnostic.

**Design** exploratory. See the two pilot observations in the precision protocol. Repeat the device capability and bounded and large-angle checks once the producer is archived.

**Depends on** [ASM-003](#asm-003)

**Used by** [EXP-032](#exp-032)

**Evidence** [fp32-precision-protocol.md](../docs/validation/fp32-precision-protocol.md)

**Git** `bc25c379ab`

### EXP-031

**Precision pilot · Hardware trigonometry** · 2026-12-18 · observed · [record](../research/experiments/EXP-031.json)

**Result** Reported sin and cos absolute errors reached 3.4e-7 on [−π, π]. Mean squared norm bias was −1.5e-7. Errors near 150 and 1500 radians rose to 2e-5 and 3e-4. Relative atan error was within 1.6e-7.

**Why** Measure a possible direction of bias in repeated rotations.

**Alternatives** Clock truncation, phase, parameter rounding, velocity, drift and kick arithmetic remain candidates.

**Limits** Pre-protocol observation only. No causal attribution or archived raw sweep here.

**Revisit** Compare injection and rescue against all32 and all64 controls.

**Design** exploratory. See the two pilot observations in the precision protocol. Repeat the device capability and bounded and large-angle checks once the producer is archived.

**Depends on** [ASM-003](#asm-003) · [EXP-016](#exp-016)

**Used by** [EXP-032](#exp-032)

**Evidence** [fp32-precision-protocol.md](../docs/validation/fp32-precision-protocol.md)

**Git** `bc25c379ab`

### EXP-032

**Precision attribution and unchanged A6 and A8 retest** · 2026-12-18 · mixed · [record](../research/experiments/EXP-032.json)

**Result** The Kepler drift is the whole long-horizon f32 error: injected alone in f32 it reproduces 86–120% of the excess, while clock, phase, velocity and parameters are each below 6%. Biased hardware sin/cos (mean s²+c²−1 = −1.5e-7) damps e, and rebuilding the energy from rounded residuals random-walks it. Single fixes X-I, X-C, X-P, X-Pk and X-V had no measurable effect; X-E alone passed A8; X-D alone improved band e only. X-D+X-E (screened post-hoc) passed A1–A9 on seed 20261217 at 1.34× GPU time. On unseen seed 90210417 it passed A1, A6 and every GPU clause of A8, but A8 failed through the CPU f64 WH reference's own median (1.04e-8 at 2000 periods). By the pre-registered rule the baseline stays the default.

**Why** Inject and rescue six components with a lab kernel on 32768 labels, screen f32 candidates singly and combined at full scale, time them, then rerun the original A1–A9 protocol with the strongest candidate and an unseen seed.

**Alternatives** Native f64 in the drift passes on S but costs 44×. The pre-registered five-option combination also passed A6 and A8 but cost 1.51× against a 1.5× cap. Enforcing Jacobi conservation was excluded by protocol.

**Limits** One GPU, driver and timestep (16 steps per inner orbit). X-D+X-E entered by a post-hoc screen; the unseen-seed rerun is its confirmatory test. Lab A8 is over S, not 10⁶. The unseen seed repeats A1, A6 and A8 but not A7. The trig bias and the compiler's algebraic folding are driver properties.

**Revisit** Decide in a new pre-registered record whether A8's CPU-reference clause should gate a GPU candidate and whether 1.34× is acceptable; repeat on another driver or GPU before relying on X-D+X-E elsewhere.

**Design** preregistered. From a clean checkout at or after 9b3eb9d, run the cosmos-bench precision probe, lab, screen, time and report steps and the lanes rerun listed in docs/validation/fp32-precision.md (Reproduction), each with a fresh --out-dir. The viewer bench takes --kernel X-D+X-E.

**Depends on** [EXP-014](#exp-014) · [EXP-016](#exp-016) · [EXP-017](#exp-017) · [EXP-030](#exp-030) · [EXP-031](#exp-031)

**Used by** [ADR-024](#adr-024) · [EXP-035](#exp-035) · [EXP-038](#exp-038) · [EXP-041](#exp-041)

**Evidence** [fp32-precision-protocol.md](../docs/validation/fp32-precision-protocol.md) · [fp32-precision.md](../docs/validation/fp32-precision.md) · [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [](../research/archive/EXP-032/)

**Git** `bc25c379ab` → `9bea721a9c` → `9b3eb9d0a2`

### EXP-033

**Close-encounter validation suite and CPU f64 reference** · 2026-12-18 · failed · [record](../research/experiments/EXP-033.json)

**Result** The independent CPU f64 three-body reference (Bulirsch–Stoer primary, DP5 second) ran on all fixtures but failed pre-registered qualification: R1 or R2 fails in every family, R3 in G/R/S, R4 for F, R6 for R, and 3 of 32 chaotic tracers underflowed at 1e-7–2e-6 r_H. Causes: an ill-posed deflection observable (planet curvature dominates), absolute floors too tight for symmetry-zero Δa, no sensitivity rule for deep or repeated passes, a too-tight long-window control floor, and genuine digit loss in barycentric r_t − r_m during deep passes. Part B baselines were measured but are unqualified. Predictions: P1 did not hold (far grazers fail S1 through the endpoint estimator), P2 held, P3 did not hold (one NaN failure missed; estimates only 0.2–4.6% high).

**Why** Fix the fixtures (grazing, designed close, fast, repeated, simultaneous, crossing eccentric moon), an independent three-body f64 reference with qualification criteria, the WH baselines and the acceptance criteria for any future encounter solver before any of them exist.

**Alternatives** Validate a solver against analytic formulas only (valid only for distant or fast encounters), against a refined copy of itself (not independent), or by inspecting trajectories.

**Limits** Part B numbers may not be used as validated baselines. Planar, point masses, q = 1e-5. Erratum (EXP-034): the runner scored S1 on fixtures without a reference event, so P1's 'did not hold' and the Part S information table are wrong in that respect; against EXP-034's qualified reference P1 holds. Part R is unaffected.

**Revisit** EXP-034 revises the reference (moon-relative tracer coordinates), the deflection observable and the qualification rules under a new pre-registration; EXP-033's thresholds and failures stay as recorded.

**Design** preregistered. From a clean checkout at fdc31da: cargo run --release -p cosmos-bench -- encounter --out-dir <fresh dir>. About 33 s on 16 threads plus the GPU baseline.

**Depends on** [EXP-029](#exp-029) · [ASM-004](#asm-004) · [ASM-007](#asm-007)

**Used by** [EXP-034](#exp-034)

**Evidence** [encounter-protocol.md](../docs/validation/encounter-protocol.md) · [encounter-reference.md](../docs/validation/encounter-reference.md) · [](../research/archive/EXP-033/)

**Git** `56f28dd43f` → `d494a8b6a1` → `fdc31dafd8`

### EXP-034

**Revised close-encounter reference and qualification** · 2026-12-18 · mixed · [record](../research/experiments/EXP-034.json)

**Result** Moon-relative tracer coordinates cut the worst non-collisional Jacobi drift 1.8e5× (G) and 5.5e6× (S). The revised reference qualifies (R0′–R6′) for G, S, X and the R horseshoes; it does not for C (DP5 scatters to 8.6e-9 on symmetry-zero Δa against the 1e-9 floor, KS p = 0.003; construction 1.9e-9 against 1e-9) or F (θ′ is converged but tides act before sampling, so it undershoots the hyperbola by 26–99%). 38 fixtures are collisional, including 30 of 32 R chaotic tracers. Q3 and Q5/P1 held; Q1, Q2, Q4, Q5/P2 and Q5/P3 did not. Baselines in the qualified families: WH split error ~1e-3–1e-4 beyond 2 r_H, tens of percent at 0.2–1 r_H, O(1) with failures below 0.2 r_H; GPU f32 tracks CPU f64 WH.

**Why** EXP-033's reference failed for diagnosed reasons: four flaws in the criteria and one real accuracy limit (barycentric digit loss). Each revision answers one diagnosed failure, and the reference bounds are tied to the solver bounds they serve.

**Alternatives** Loosen EXP-033's bounds (not allowed), use extended precision for the whole reference, or regularise (Levi-Civita) the moon term.

**Limits** The revisions were designed after seeing EXP-033's data. C and F remain unqualified. The R chaotic ensemble is mostly collisional, so S4's distribution test has no reference. Erratum: EXP-033's P1 scoring included fixtures without reference events.

**Revisit** A further revision under a new ID: a higher-order independent second method (Radau IIA or DOP853), moon-relative construction of the C/F initial states, a tidally negligible F deflection measure, and a decision on modelling a moon radius.

**Design** preregistered. From a clean checkout at or after d872519: cargo run --release -p cosmos-bench -- encounter --revision 2 --out-dir <fresh dir> (36 s on 16 threads plus GPU).

**Depends on** [EXP-033](#exp-033)

**Used by** [ADR-025](#adr-025) · [ADR-026](#adr-026) · [ASM-012](#asm-012) · [EXP-036](#exp-036)

**Evidence** [encounter-reference-v2-protocol.md](../docs/validation/encounter-reference-v2-protocol.md) · [encounter-reference-v2.md](../docs/validation/encounter-reference-v2.md) · [](../research/archive/EXP-034/)

**Git** `42ba6c44a9` → `6f6ec74730` → `d8725196c1`

### EXP-035

**Independent long-horizon ring reference and attribution** · 2026-12-18 · mixed · [record](../research/experiments/EXP-035.json)

**Result** An independent Gauss–Radau 15 reference, cross-checked by Gragg–Bulirsch–Stoer, passed two-body verification to 20,000 orbits (V1–V4), setup identity (S1) and self-consistency (R1a, R1b). WH truncation is cleanly second order (R2: 21 ratios, 3.91–4.04). R5 FAILED on its per-tracer clause: CPU f64 WH16 itself differs from the reference by p99 |Δa|/a 2.24e-5 at 8000 periods and 2.54e-5 at 8000.29, against a 2e-5 limit (one fifth of the A6 per-tracer bound). WH16 therefore spends about 25% of A6's per-tracer allowance on truncation that a GPU–CPU comparison cannot see. R5's band means passed (at most 0.149 of the allowance). Reported, not gated: the GPU 3:2 band means fail A6 against the reference at 4000.61 (−10.1%), 8000 and 8000.29 (−5.8%), attributed to floating-point representation. All 304 tracers are regular and none is pointwise-sensitive (max amp_a 60.5 against 167). Reference uncertainty is at least four orders of magnitude below the disagreement. Predictions 1, 2 and 4 held; 3 (R5) and 5 (sensitive tracers exist) failed. Use adopted on review: WH16 stays the matched implementation comparator; this reference is used for future absolute-accuracy evaluations; WH32 or finer (p99 6.4e-6 here) may serve where a cheaper, independently validated reference is sufficient.

**Why** The A6 and A8 comparisons pit GPU f32 WH against CPU f64 WH, which share the splitting, step, drift, frame and indirect term, so any error common to both is invisible. A reference sharing none of the WH formulation separates floating-point, truncation, physical sensitivity and reference uncertainty, using a fixed rule: U ≥ |D|/2 reference; |D|/10 < U < |D|/2 unresolved; otherwise |F| ≥ 2|T| floating-point, |T| ≥ 2|F| truncation, else mixed.

**Alternatives** WH at a much finer step (shares the formulation, so cannot test it), RK4 to 2000 periods as in A7 (too short and too costly beyond), extended-precision WH (still WH), or attributing the GPU failure from EXP-032's lab kernels alone (no absolute truth).

**Limits** One seed, one fixture (16 steps per inner orbit at r = 0.55) and 304 sampled tracers; the R5 margin depends on step, moon mass and radius. GPU comparisons are band means only, because GPU per-tracer states were not saved in the baseline. amp_a uses one tangent direction. Gauss–Radau error grows faster than Brouwer's law, immaterial here by about four orders. WH32 passing R5 was measured post-hoc, not gated. Deviations (RESULTS.md): (1) the evaluator was written after the freeze and applies the thresholds verbatim; (2) the R2 floor was ambiguous, the R1a reading was declared primary before the ratios were seen, and the R1b reading evaluates nothing; (3) the regular set equals all tracers; (4) R1 band means include 2:1; (5) cosmos-reference gained an unused encounter module after the freeze; (6) other sessions' untracked directories were present; (7) FREEZE.md wrongly says LF, five files were CRLF, preserved by .gitattributes (bb32d24). The protocol lives in the review directory; the docs/validation entry is a pointer added at registration, after the run. The pilot (runs/pilot-*) is exploratory. EXP-032 and its acceptance criteria are not changed by this record.

**Revisit** Rerun under a new ID if a per-tracer gate is to use WH32+ as its reference on other fixtures, seeds, moon masses or radii; if GPU per-tracer states become available; or before 8000 periods is extended. A decision on whether A6's per-tracer tolerance should budget for shared truncation belongs in a new pre-registered record.

**Design** preregistered. From a clean checkout at or after bb32d24, verify the hashes in FREEZE.md, then from research/reviews/physical-scalability-001/independent-reference/ (its own workspace) run cargo build --release --locked --offline and the three independent-reference commands in PROTOCOL.md (verify, setup-check, compare), replacing runs/confirm with a fresh directory so the sealed outputs are not overwritten. Evaluate with python -I evaluate.py copied into that directory, as in RESULTS.md. CPU only; about 3 minutes on 16 threads.

**Depends on** [EXP-013](#exp-013) · [EXP-014](#exp-014) · [EXP-016](#exp-016) · [EXP-032](#exp-032)

**Used by** [ADR-031](#adr-031) · [ADR-032](#adr-032) · [EXP-038](#exp-038) · [EXP-041](#exp-041)

**Evidence** [independent-reference-protocol.md](../docs/validation/independent-reference-protocol.md) · [PROTOCOL.md](../research/reviews/physical-scalability-001/independent-reference/PROTOCOL.md) · [FREEZE.md](../research/reviews/physical-scalability-001/independent-reference/FREEZE.md) · [PILOT.md](../research/reviews/physical-scalability-001/independent-reference/PILOT.md) · [RESULTS.md](../research/reviews/physical-scalability-001/independent-reference/RESULTS.md) · [environment.txt](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/environment.txt) · [verify.log](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/verify.log) · [verify.json](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/verify/verify.json) · [verify.md](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/verify/verify.md) · [setup-check.log](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/setup-check.log) · [setup-check.txt](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/setup-check.txt) · [ring.log](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/ring.log) · [compare.json](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/ring/compare.json) · [compare.md](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/ring/compare.md) · [evaluate.py](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/evaluate.py) · [evaluation.json](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/evaluation.json) · [evaluation.md](../research/reviews/physical-scalability-001/independent-reference/runs/confirm/evaluation.md) · [compare.json](../research/reviews/physical-scalability-001/independent-reference/runs/pilot-500/compare.json) · [compare.md](../research/reviews/physical-scalability-001/independent-reference/runs/pilot-500/compare.md) · [setup-check.txt](../research/reviews/physical-scalability-001/independent-reference/runs/pilot-500/setup-check.txt) · [verify.json](../research/reviews/physical-scalability-001/independent-reference/runs/pilot-verify-1000/verify.json) · [verify.md](../research/reviews/physical-scalability-001/independent-reference/runs/pilot-verify-1000/verify.md)

**Git** `7d8502bfd4` → `bb32d24cca` → `15c47ca8d0`

### EXP-036

**Encounter reference revision 3: close passes, fast flybys and an absorbing moon surface** · 2026-12-18 · mixed · [record](../research/experiments/EXP-036.json)

**Result** The revised reference qualifies C and F, which EXP-034 left open, and the absorbing-surface families HS (47 of 256 absorbed at R = 0.5 r_H) and HR (32 of 32 absorbed within 12.8 periods). G, S, X and the R horseshoes stay qualified, with BS outcomes bitwise identical to EXP-034 (560 of 560). C: Gauss–Legendre order 12 agrees with BS 1e-14 on Δa within 7.6e-11; DP5 still misses the 1e-9 floor on the same two fixtures, so EXP-034's C failure was the second method. F: θ″ matches the exact two-body window rotation within 4.25%. Designed H passes absorb or survive as designed, with hit times within 0.002% of two-body, but H fails R5″ on one absorbed fixture (3.7e-9 against 1e-9; the required R = 0 check passes the point mass at 0.025 r_H inside the surface). U2, U3 and U5 held; U1 (tighter numbers than observed) and U4 (H) did not. The existing endpoint flag misses 7 of 24 designed and 2 of 47 HS absorptions at 16 steps.

**Why** EXP-034 diagnosed each remaining failure: the second method at its accuracy limit (C, R2′), barycentric construction (C, R5′) and tidal evolution before the deflection sample (F, R4′). ADR-026 adds a physical moon radius, which needs a reference before any solver can be scored on absorption.

**Alternatives** DOP853 or Codex's Radau IIA as the second method; dropping the F analytic check (would weaken a criterion); extended-precision arithmetic.

**Limits** Designed after EXP-034's data. H is unqualified (R5″), so designed absorbing passes are information only. Runner fixes before (crash) and after (R7″ float parsing) the recorded run are listed as deviations; the reference data were unchanged by the latter. The radius values are representative, not fitted to a specific moon.

**Revisit** Check absorbed H fixtures at the surface crossing rather than through the point-mass interior, under a new ID, if designed absorbing passes are needed for solver gating.

**Design** preregistered. From a clean checkout at or after e65d2d5: cargo run --release -p cosmos-bench -- encounter --revision 3 --out-dir <fresh dir> (38 s on 16 threads plus GPU).

**Depends on** [EXP-034](#exp-034) · [ADR-026](#adr-026)

**Used by** [EXP-037](#exp-037)

**Evidence** [encounter-reference-v3-protocol.md](../docs/validation/encounter-reference-v3-protocol.md) · [encounter-reference-v3.md](../docs/validation/encounter-reference-v3.md) · [](../research/archive/EXP-036/)

**Git** `c9408f8254` → `590c8d0b9d` → `4d7fe6ba80` → `e65d2d55ef`

### EXP-037

**Encounter options D and E: CPU f64 prototypes, reversibility and fallback cost** · 2026-12-18 · mixed · [record](../research/experiments/EXP-037.json)

**Result** Neither prototype is eligible under the pre-registered rule, so option C is warranted. D failed only RV1: round-trip median 1.7e-13, max 2.6e-5. E failed RV1 the same way, and Layer B S1/S2 on C (10^-7–10^-5 in Δa against D_ref, plus one unbound-orbit fixture off by 0.035). The RV1 failure is one base step in 168,710 whose trigger decided differently backwards. With matched decisions (post hoc), E reverses to 2.4e-11 and D to 1.6e-8, D's limit being its non-symmetric BS. Both pass S3 Jacobi, S4 horseshoe turnarounds over 2,000 periods, S5 convergence (slopes 2.04 and 1.84), S6 detection (274/274), S7 bitwise bulk (903/903), S8 robustness over all 4,096 S and HS tracers, and S10 absorption (220/220 HS, 32/32 HR). End-to-end S1 on C and X, S2 on C and X, and S11 on HS fail identically for D, E and D_ref at 16 steps but pass at 1,024: they are limits of the 16-step bulk, not of encounter handling. Cost: about 5 µs median per flagged step and about 0.5 ms worst. One base step for 4,096 simultaneous encounters takes 11.8 ms (D) and 3.8 ms (E) on 16 threads. Beside a 1,000,000-tracer GPU ring, synchronization costs 0.20 ms per step even with nothing flagged, and 1.16 ms to move 4,096 records. D's worst end-to-end step through 3,165 simultaneous encounters is 13.4 ms. Predictions V4, V5, V7 and V8 held; V1 held partly; V2, V3, V6 and V9 did not.

**Why** Zach's review answers (moon radius accepted, CPU f64 fallback acceptable for the first prototype, reversibility prioritized, D and E first) fix the order. The pilot showed that S2's absolute floors and S11's timing bound are limited by the 16-step bulk for any option that keeps the default bulk kernel, so encounter handling is also scored against D_ref on the same bulk.

**Alternatives** Score only end to end (would fail both candidates for bulk reasons); refine the bulk (breaks S7); prototype C first; GPU prototypes first.

**Limits** CPU f64 prototypes: E's GPU-resident cost is not measured, and in the sync harness flagged records are moved but not re-encoded. Settings came from a pilot on disjoint fixtures. Two runner fixes were made after a first completed run, before its criteria were read (S6 on sensitive fixtures per EXP-034 V4; the information-only H table). The round-trip split and the E unbound-orbit diagnosis are post hoc.

**Revisit** Prototype option C (MERCURIUS-style smooth changeover, ideally with a time-symmetric inner integrator) under a new ID; revisit E if a substep-level split choice and a distance-based fallback for invalid trials are added.

**Design** preregistered. From a clean checkout at or after ec55628, on an idle GPU: cargo run --release -p cosmos-bench -- encounter-proto run --out-dir <fresh dir> (17 s); post hoc: encounter-proto posthoc --out-dir <dir>; pilot: encounter-proto pilot --out-dir <dir>.

**Depends on** [EXP-036](#exp-036) · [ADR-026](#adr-026) · [ADR-025](#adr-025)

**Used by** [ADR-027](#adr-027) · [ADR-028](#adr-028) · [EXP-039](#exp-039) · [EXP-040](#exp-040) · [EXP-042](#exp-042) · [EXP-043](#exp-043)

**Evidence** [encounter-options-protocol.md](../docs/validation/encounter-options-protocol.md) · [encounter-options.md](../docs/validation/encounter-options.md) · [](../research/archive/EXP-037/)

**Git** `51a812520b` → `b4ba0615ab` → `d81fc00ccb` → `ec55628ccd`

### EXP-038

**Input-only symplectic correction of the ring WH integrator through 8000.29 periods** · 2026-12-18 · mixed · [record](../research/experiments/EXP-038.json)

**Result** A one-time f64 C5 transform of the initial state, with the production KDK kernel unchanged, cut WH16's p99 phase error at 8000.29 periods by 156–385× and its p99 |Δa|/a by 17–63× against the EXP-035 Gauss–Radau reference. This held on four seeds, two of them unseen. At 0.75 of the incumbent's steps, WH12 with the same transform beat WH16 by 18–43× in phase and 10–38× in a, repaying its initialisation in 0.82 moon periods. The correction survives polar_init: representation error in mean motion is 1% of the correction. Passed H1–H8, H12, H14 and H16. Failed H9 (IN16-B better than predicted; FULL64's roundoff-level A8 ratio), H11 (FULL64 is not converged: corrected WH keeps a secular O(Δt²) error, so H10 was not scored and the S results are reference-limited), H13 (the f64 zero-moon floor of 1–2e-8; post-edit divergence at 2000 periods; naive-edit jumps 1.3–7.1e-6 r₀) and H15 (FULL12 excesses at r₀ ≥ 0.57, partly at physical resonances). The GPU-proposal decision rule was met. Deviations: D1 (V2 and V3 thresholds below the f64 floor), D2 (the out-of-ring 5:4 lane crashed the first run; rerun from 38f4905), D3 (operationalisations in a post-freeze evaluator), D4 (concurrent CPU load).

**Why** The corrector study (732da58, 46bbd3f) found post-hoc that the incumbent's error is dominated by the uncorrected start. Its 12-spp and input-only conclusions were exploratory. EXP-035 shows WH16 spends 25% of the A6 per-tracer allowance on its own truncation.

**Alternatives** Full output correction only; higher-order splittings (SABA_n, rejected at matched cost in the corrector study); finer steps (WH32); a corrected CPU reference without any GPU change; a modified-kernel WH (WHCKL) for the remaining O(Δt²) secular term, not tested.

**Limits** CPU f64 only; no GPU arithmetic. Planar circular moon without encounters. The edit reference shares the TwoBody ephemeris. FULL64 failed as a density reference (H11), so S density and A8 are reference-limited. Pointwise post-edit comparisons at 2000 periods may be sensitivity-limited (no MEGNO run). CPU timings ran under concurrent load.

**Revisit** Run the conditional GPU experiment (input corrector with X-D+X-E) under a new ID; test a modified-kernel WH for the remaining O(Δt²) term; repeat after any change to the integrator, fixture or ephemeris.

**Design** preregistered. See the commands in docs/validation/input-corrector-protocol.md; producer research/reviews/gpu-efficiency-001/input-corrector at 38f4905; evaluation: python research/archive/EXP-038/evaluate.py.

**Depends on** [EXP-014](#exp-014) · [EXP-016](#exp-016) · [EXP-032](#exp-032) · [EXP-035](#exp-035) · [ADR-007](#adr-007) · [ADR-009](#adr-009) · [ADR-013](#adr-013)

**Used by** [ADR-031](#adr-031) · [EXP-041](#exp-041)

**Evidence** [input-corrector-protocol.md](../docs/validation/input-corrector-protocol.md) · [EXP-038](../research/archive/EXP-038)

**Git** `e3cf17eb18` → `38f4905281`

### EXP-039

**Encounter option C: smooth changeover, CPU f64 prototype** · 2026-12-18 · failed · [record](../research/experiments/EXP-039.json)

**Result** Option C (MERCURIUS-style changeover, 0.5–5 r_H, BS 1e-14 inner drift) is not eligible under the pre-registered rule. It removed decision mismatches (RV2 0 of 168,710, against 1 for D and E), but fails RV1 at max 2.2e-9 (median 2.5e-13; BS asymmetry). It also fails S3 on C (max 8.3e-5) and F (median 1.1e-7), and Layer B accuracy against D_ref: S1 G 7/9, C 14/19, F 7/8, X 45/50; S2 C 0/6, F 3/6, X 237/248; S11 HS 7/47. Its kicks still carry the split moon force in 0.5–5 r_H at the 16-step bulk step. It passes S4, S5 (slope 2.42), S6, S7, S8 and S10. No prototype among D, E and C meets every gate (rule 4); the tradeoff goes to review (ADR-028). W3–W6 held; W1 and W2 did not.

**Why** D's and E's only shared failure was reversibility, broken when a discrete switching decision differed between the forward and backward passes. A single splitting everywhere turns such a mismatch into a change of solver for the same sub-flow, at tolerance-level cost.

**Alternatives** A time-symmetric inner integrator (Gauss–Legendre with symmetric step selection), a symmetric fallback for D, a repaired E, or accepting D's rare reversibility breaks.

**Limits** Part P ran under concurrent CPU load from two other sessions' studies (input-corrector EXP-038, po-recon), so C's timings are inflated (the shared harness was 2–5× slower than in EXP-037); the decision does not depend on them. The BS inner integrator is not time-symmetric; a symmetric one was not prototyped. Settings were chosen on the disjoint pilot fixtures.

**Revisit** If a time-symmetric inner integrator is prototyped, or if review accepts a different reversibility bound; rerun Part P on an idle machine if C's cost matters.

**Design** preregistered. From a clean checkout at or after d2dcf69, on an idle machine: cargo run --release -p cosmos-bench -- encounter-proto run-c --out-dir <fresh dir> (22 s); pilot: encounter-proto pilot-c.

**Depends on** [EXP-037](#exp-037) · [ADR-027](#adr-027)

**Used by** [ADR-028](#adr-028) · [EXP-040](#exp-040)

**Evidence** [encounter-option-c-protocol.md](../docs/validation/encounter-option-c-protocol.md) · [encounter-option-c.md](../docs/validation/encounter-option-c.md) · [](../research/archive/EXP-039/)

**Git** `84ae8b71d2` → `507d6fd9ac`

### EXP-040

**Symmetric D: Gauss–Legendre fallback, switching reversibility, certificate observation, bulk accuracy and frame budget** · 2026-12-18 · mixed · [record](../research/experiments/EXP-040.json)

**Result** No DG variant is eligible under EXP-037's unchanged gates, and the outcome falls outside the pre-registered rules. DG-R1 (symmetric rejection) and DG-R2 (band) pass Layer B, S3, S6, S7, S10 and RV1 (max 1.4e-11, no decision mismatch on 449 fixtures). They fail only S8 on the full point-mass S population, where all 39 failures are passes within 1e-3 r_H of the point-mass moon, beyond the 16,384-substep cap; with the absorbing surface (HS) there are none. The Gauss–Legendre fallback alone reverses to 5.9e-16 with identical subdivisions both ways; on matched decisions DG meets RV1 (1.4e-11), where D's BS does not (1.6e-8). DG with D's trial rule keeps the S 3888 mismatch. Post hoc, failed tracers excluded: 2 mismatches per 6,341 trigger crossings for DG and DG-R1, 0 for DG-R2; D 2 of 6,424. Fixed subdivision (DG-F) fails S8 and Layer B. Verus certificate, observation only: no unsafe skip on 383,147 scored steps, 48 near-grazes or Codex's witnesses (which the sampled trigger misses); it refines 1.16× as often as the trigger flags; at S 3888 it refines both ways. Before the trigger, WH16 loses at most 4.1e-4 of d_min (non-sensitive events), within S1; corrected WH16 cuts the state error about 200×. Parts P and E (clean machine): the symmetric fallback costs about 10⁴ times D on deep passes (34 ms against 2 µs per tracer-step), because uniform subdivision reaches N = 16,384; one step with 4,096 simultaneous encounters takes 278 ms against D's 5.5 ms on 16 threads. Synchronization beside the 1,000,000-tracer ring costs 0.14 ms per synchronized step when idle, and 0.30 ms to move 4,096 records. Complete 1080p frames with rendering (0.83 ms of GPU time): no encounter work 1.25 ms; D with one batched fallback per frame 2.1, 2.5 and 5.5 ms p50 (5, 31 and 73 ms p99) at 1, 8 and 64 steps per frame; per-step synchronization at 64 steps 65 ms p50; DG p99 58 ms at 1 step and seconds at 8 or more. Y7 and Y10's second clause did not hold.

**Why** EXP-037 found D's accuracy reference-level, but its reversibility broken by its BS fallback (1.6e-8) and by one seam mismatch (2.6e-5). A symmetric collocation fallback addresses the first; the switching rules and diagnostics address the second.

**Alternatives** Sundman-time Gauss–Legendre; a smooth changeover with a symmetric inner integrator (C-GL); accepting D's rare breaks (ADR-028 option 1); repairing E (option 3).

**Limits** CPU f64 prototypes. The accuracy run's first attempt crashed in Part D before writing output (unbound-orbit bulks non-finite), fixed in bd7cd7a and rerun. The physical-bridge certificate bound diverges far from the moon (73% refines). Seam statistics in the confirmatory table include failure-induced mismatches; the clean split is post hoc. The pre-registered timing script stopped after Part P (PowerShell turned a stderr status line into an error); the frame benchmark ran from a second script with the same load check. Retrospective clarification (2026-12-19, encounter-symmetric-d-rejected-work.md): DG-R1's cost harnesses (P1, P2 population, P4, Part E) selected work by flagged_steps, which omits fallbacks computed and then rejected; accuracy, gates, seams and every other scheme's costs are unaffected; no magnitude is estimated.

**Revisit** After review of ADR-029: a new ID for DG-R1 with Sundman-time symmetric subdivision (removes the cap and the uniform-substep cost), with batched or parked fallbacks.

**Design** preregistered. From a clean checkout at or after 36116f7: COSMOS_SKIP_PERF=1 cargo run --release -p cosmos-bench -- encounter-proto run-sym --out-dir <dir> (about 18 min on 16 threads); post hoc: encounter-proto posthoc-sym; Parts P and E on an idle machine: encounter-proto perf-sym, and cosmos-viewer --encounter-bench (research/archive/EXP-040/controlled-load.ps1 and controlled-load-frame.ps1).

**Depends on** [EXP-037](#exp-037) · [EXP-039](#exp-039) · [ADR-028](#adr-028)

**Used by** [ADR-029](#adr-029) · [ADR-031](#adr-031) · [EXP-042](#exp-042) · [EXP-043](#exp-043)

**Evidence** [encounter-symmetric-d-protocol.md](../docs/validation/encounter-symmetric-d-protocol.md) · [encounter-symmetric-d.md](../docs/validation/encounter-symmetric-d.md) · [encounter-symmetric-d-performance.md](../docs/validation/encounter-symmetric-d-performance.md) · [](../research/archive/EXP-040/) · [encounter-symmetric-d-rejected-work.md](../docs/validation/encounter-symmetric-d-rejected-work.md)

**Git** `1f1ef9b327` → `30a38e4f0c` → `377e09d686` → `3a8dd244cc` → `bd7cd7a525` → `36116f73e3`

### EXP-041

**GPU X-D+X-E with the production-grid input corrector (G-B)** · 2026-12-18 · mixed · [record](../research/experiments/EXP-041.json)

**Result** The G-B input corrector (one-time f64 CPU transform; kernel, grid and outputs unchanged) with X-D+X-E on 10⁶ GPU tracers, five seeds, against Gauss–Radau on identical tracers. It cuts p99 phase error 10–38× at 500 periods, but the f32 error grows to dominate by 4000–8000 periods, giving ratios of 0.61–0.86 at 8000.29. G1 (≤ 0.5) and G2 (median ≤ 0.2; measured 0.81–0.94) fail. Passed: G3 (A6 against CPU WH16 and FULL16, A8 GPU clauses, all seeds), G4 (CPU FULL16 subset Jacobi about 2e-12), G5 (per-step time ratio 1.0003), G7 (survives x_init: Δn_rep/Δn_corr 0.0046; zero-step 6e-7 r₀) and G8 (0.33 s transform, 0.36 s added at 10⁶). Experimental G6 passed (12 spp: 0.49–0.69 × XDE16 p99 at 0.75 device time; no alias-band excess on the GPU). By the pre-registered rule, G-B is recommended only for CPU references. Deviations: D1 (GPU lost; four seeds rerun after reboot), D2 (post-freeze evaluator), D3 (GPU state notes).

**Why** EXP-038 met its decision rule: 156–385× lower phase error in CPU f64. The GPU gain is expected to be capped by the f32 floor.

**Alternatives** Shifted-grid G-A (needs output synchronisation); CPU-only corrected references; a modified-kernel WH for the remaining O(Δt²) term.

**Limits** One GPU and driver. Planar circular moon without encounters. 12 spp is experimental. G7's zero-step bound and G8 were set after a seed-7 development run. Seed 20261217 ran before a GPU loss under possible contention; the other seeds ran after a reboot.

**Revisit** Revisit if the f32 per-step error is reduced further (G-B would then pay at long horizons), or for short-horizon or 12-spp modes under a new ID; architectural review before any integration.

**Design** preregistered. See docs/validation/gpu-corrector-protocol.md; producer research/reviews/gpu-efficiency-001/gpu-corrector at the protocol commit.

**Depends on** [EXP-032](#exp-032) · [EXP-035](#exp-035) · [EXP-038](#exp-038) · [ADR-009](#adr-009) · [ADR-013](#adr-013)

**Used by** [ADR-031](#adr-031)

**Evidence** [gpu-corrector-protocol.md](../docs/validation/gpu-corrector-protocol.md) · [EXP-041](../research/archive/EXP-041)

**Git** `3bec05b1a1`

### EXP-042

**Sundman-time symmetric fallback for option D: regression, symmetry, cost and confirmation** · 2026-12-18 · failed · [record](../research/experiments/EXP-042.json)

**Result** Terminated at Stage 1 by both pre-registered conditions; Stages 2–3 not run and the confirmation fixtures stay unseen. What worked: DS (Sundman-time GL8, σ = 0.4) recovered all 39 of EXP-040's point-mass S8 failures, every flagged step within 2.3e-9 r_H of an independent Kepler split (median 5.9e-12), with N ≤ 128 against DG-R2's > 16,384; fallback-only round trips median 0, max 4.8e-12, with no subdivision mismatch in 4,213 successful round trips and one failed round trip (the T1 step); deep-C median cost about 1/1,000 of DG-R2's on differing sample counts (93 against 449 steps), while the worst measured step improves about 9 times (4.8 ms against 43 ms); see encounter-sundman-clarification.md. T1: DS fails to converge on RV1 fixture C d=0.05 κ=3 s=+1 (hyperbolic about the planet), at a step flagged by an invalid WH trial 1,071 r_H from the moon, where the moon's passage time (~20) makes σ-steps span several time units; A3 is therefore infinite. Post hoc, without that fixture DS passes matched-decision RV1 (max 3.3e-12, no mismatches). T2: one step of 4,096 simultaneous encounters takes 24.6 ms on 16 threads (D 6.3, DG-R2 306): shallow flagged steps cost ~15 µs against D's 3.4 (counting plus two synchronization runs, ~10 sweeps per solve).

**Why** EXP-040 showed the symmetric GL fallback reversible but failing S8 on 39 point-mass near-collisions beyond its uniform-subdivision cap, at about 1e4 times D's deep-pass cost. Equal steps in Sundman time concentrate substeps at periapse, which should remove both while keeping the symmetric map.

**Alternatives** A logged BS step beyond the cap (irreversible; excluded by Zach); Levi-Civita/KS regularization (coordinate transform, not just time); a smooth changeover with a symmetric inner integrator; accepting D's rare reversibility breaks.

**Limits** CPU f64 prototype. The load check's first attempt ran nothing (GPU utilization from a desktop graphics client); Stage 1 was restarted with the GPU-utilization threshold disabled, CPU criterion kept. The diagnosis of T1 and T2 and the A3 recomputation without the failing fixture are post hoc. The generated A3 'worst matched' label shows the worst finite fixture, not the failed one.

**Revisit** At architectural review of ADR-029. No automatic follow-up.

**Design** preregistered. cosmos-bench encounter-proto ds-stage1 --out-dir <dir> on an idle machine (research/archive/EXP-042/controlled-load.ps1 -Stage ds-stage1 -Dir stage1 -GpuMax 101), about 2.5 min on 16 threads; post hoc: encounter-proto ds-posthoc; pilots: pilot-ds, pilot-ds-deep.

**Depends on** [EXP-037](#exp-037) · [EXP-040](#exp-040) · [ADR-029](#adr-029)

**Used by** [ADR-031](#adr-031) · [EXP-043](#exp-043)

**Evidence** [encounter-sundman-protocol.md](../docs/validation/encounter-sundman-protocol.md) · [encounter-sundman.md](../docs/validation/encounter-sundman.md) · [encounter-sundman-clarification.md](../docs/validation/encounter-sundman-clarification.md) · [](../research/archive/EXP-042/)

**Git** `8d684916a0` → `9a10d2afcd`

### EXP-043

**Symmetric D under an absorbing moon surface: qualification, seams and end-to-end cost** · 2026-12-19 · failed · [record](../research/experiments/EXP-043.json)

**Result** Ran 2026-12-19; no (candidate, R) pair qualified at any tested radius (decision rule 3), so Stage 2 did not run and the confirmation set stays blinded. Layer B (against D_ref) passes for D, DG-R1 and DG-R2 at every R; Layer A (against the reference) fails A1/A2, A4, A4t and A6 identically for all three, consistent with EXP-037's bulk and trigger floor at 16 steps per orbit (reported as bulk-limited, not waived). DG-R1 and DG-R2 pass RVa and RVm at every R; D fails RVa (max 2.63e-5). Seams: DG-R1 2 mismatches per R (about 4e-4 per crossing, clustered bootstrap), DG-R2 none observed (exact upper about 7e-4), no classification flips. Cost: DG passes K1 at 0.5 and 1 r_H but K2 only at 1 r_H; the 34-38 ms worst steps are moon-unbound hyperbolic close passes that the protocol classifies as non-encounter (drift refused; D 0.16 ms). Stage 3 at 1 r_H: K3 passes for all three (K = 8 p95 4.7-4.9 ms) but DG stalls past 33 ms about 125 times per 30 s trial (D 0-3). Predictions: P-a, P-b, P-c, P-g held (development only where stated); P-f held at R = 1 only; P-d, P-e, P-i failed; P-h and P-j failed in part. Results returned for architectural review; ADR-029 deferred, moon dragging disabled, production physics unchanged.

**Why** Codex's review of ADR-029: EXP-040's remaining S8 failures are point-mass passes below 1e-3 r_H that a physical moon absorbs, and EXP-040's cost was dominated by those passes. Absorption is a separate physical scenario under ADR-026, so it needs its own qualification rather than a waiver of the point-mass gate.

**Alternatives** Waive point-mass S8 when a radius is configured (rejected by review); a logged BS step beyond the cap (rejected: irreversible); DS (EXP-042, terminated by T1 and T2); a general unbound-capable router (later, per architecture-review-001).

**Limits** Development data only (confirmation unspent). CPU f64 prototypes of the fallback; massless tracers; one machine; Stage 3 at 1 r_H only, with a synthetic flagged workload and parked absorption. The protocol's non-encounter class includes moon-unbound close passes. Million-tracer counts are modelled scenarios. Load gate amended before timing (producer note 17).

**Revisit** After the run, at architectural review of ADR-029. No automatic follow-up.

**Design** preregistered. cosmos-bench encounter-proto abs-stage0|abs-stage1 --out-dir research/archive/EXP-043/<stage>; research/archive/EXP-043/controlled-load.ps1 for abs-time and for cosmos-viewer --encounter-bench --radius 1 --trials 5 --trial-secs 30.

**Depends on** [ADR-026](#adr-026) · [ADR-029](#adr-029) · [EXP-037](#exp-037) · [EXP-040](#exp-040) · [EXP-042](#exp-042)

**Evidence** [encounter-absorbing-protocol.md](../docs/validation/encounter-absorbing-protocol.md) · [encounter-absorbing.md](../docs/validation/encounter-absorbing.md) · [](../research/archive/EXP-043/)

**Git** `a1fee66b4c` → `78715f4fd9` → `9d380385cb` → `c0b8f7c9a8` → `86da42e1d5` → `4fba29bec8` → `a6e8808cc8` → `0b998eebc3`

### EXP-044

**Milestone 3 · Smooth-ring accuracy of the shipped GPU path at 10k, 100k and 1M** · 2026-12-19 · passed · [record](../research/experiments/EXP-044.json)

**Result** Pre-registered and run on the release candidate e10a02c. The shipped RingSim path passed the ten-period smooth-ring gate at 10k, 100k and 1M under both batch schedules: p99 |Δr|/r₀ 1.33e-4, 1.65e-4 and 1.52e-4 (gate 1e-3), moon-effect RMS 7.10e-3, 7.38e-3 and 7.02e-3 (gate 1e-2, 70–74% used), reference refinement about 4.2e-10 (gate 1e-4), no non-finite values, Kepler failures or encounter flags in the whole populations. The two schedules agreed to the reported digits.

**Why** Milestone 3 requires each advertised scale to pass the ten-period smooth case on the path users run before any performance claim. EXP-010 passed at 1M through the Phase 1 harness with a different step rounding, which cannot be inherited.

**Alternatives** Inherit EXP-010; measure only 1M; compare against CPU f64 WH only.

**Limits** Ten moon periods only. The A6/A8 long-horizon failures stand. Edited epochs carry no accuracy claim. One seed (the viewer's).

**Revisit** On any kernel, timestep, fixture or batching change, or before claiming a longer duration.

**Design** preregistered. cosmos-bench qualify accuracy --out DIR, run by scripts/qualify.ps1 on the release candidate.

**Depends on** [EXP-007](#exp-007) · [EXP-010](#exp-010) · [EXP-014](#exp-014) · [ASM-005](#asm-005)

**Used by** [ADR-032](#adr-032) · [ADR-033](#adr-033) · [EXP-045](#exp-045) · [EXP-047](#exp-047)

**Evidence** [release-qualification-protocol.md](../docs/validation/release-qualification-protocol.md) · [release-qualification.md](../docs/validation/release-qualification.md) · [](../research/archive/EXP-044/)

**Git** `e10a02c9cf` → `e10a02c9cf`

### EXP-045

**Milestone 3 · Delivered 1080p performance of the release candidate on the RTX 5060 Ti** · 2026-12-19 · mixed · [record](../research/experiments/EXP-045.json)

**Result** Pre-registered and run on the release candidate e10a02c: 120 trials of 30 s at 1920×1080, AutoVsync on a 360 Hz display, fresh process each, no re-runs. Normal interactive workloads (live, playback, one and both twins, edited) met p95 ≤ 16.7 ms and ≥ 0.1 periods/s in all 75 trials (worst p95 4.14 ms, 1M with both twins). Stress at 100 and 300 periods/s passed T1–T4 at every scale, with all saved stress records replaying to their live digests. Seeking passed at 100k but failed K1 at 10k (seek-frame p95 43–47 ms, per-dispatch CPU cost dominating) and K2 at 1M (median replay 40.5–44.0 periods/s against 60, one dispatch per one-step recorded batch). Release rule: full release 100k, limited interactive release 1M.

**Why** Milestone 3 releases only the largest configuration that passes both accuracy and delivered performance with every advertised workload measured separately.

**Alternatives** Reuse EXP-011's three 20 s AutoNoVsync runs; device-only timing; a single combined workload.

**Limits** One machine, one 360 Hz display; vsync paces frames. Board power includes everything on the GPU. Other hardware must be qualified separately. Device-wide GPU memory was disturbed by other applications at 1M, and the seek workload upload counter wrapped across ring rebuilds (instrumentation only, no verdict uses it).

**Revisit** On any change to the viewer, kernel, renderer, driver or target hardware.

**Design** preregistered. powershell -NoProfile -ExecutionPolicy Bypass -File scripts\qualify.ps1 on the release candidate with a clean tree.

**Depends on** [EXP-011](#exp-011) · [EXP-044](#exp-044) · [ADR-031](#adr-031)

**Used by** [ADR-032](#adr-032) · [ADR-033](#adr-033) · [EXP-047](#exp-047)

**Evidence** [release-qualification-protocol.md](../docs/validation/release-qualification-protocol.md) · [release-qualification.md](../docs/validation/release-qualification.md) · [](../research/archive/EXP-045/)

**Git** `e10a02c9cf` → `e10a02c9cf`

### EXP-047

**Milestone 4A · Timeline seeking performance and million-tracer release qualification** · 2026-12-19 · passed · [record](../research/experiments/EXP-047.json)

**Result** Pre-registered (amended after Zach's review). Stage 0 done (exploratory, docs/validation/seek-performance-stage0.md). Findings: the incumbent 2^32 wrap is defective (reported as EXP-048); the 1M one-step dispatch is a 405 µs memory pass, giving a headless ceiling of 54.6 periods/s; the 1M rebuild takes 198 ms; the historical frame estimator missed 8 of 13 backward-seek stalls per 1M trial. Candidate code not started. The question is whether the frozen ring build reaches full release at 10k, 100k and 1M by changing only how recorded batches are scheduled, dispatched and restored during seeks. Recorded boundaries, the record format, the frozen live kernel and every accuracy threshold stay unchanged. Stage 0: instrumentation and an independent CPU f64 verification (W1–W4) of the incumbent 2^32 wrap, which a code reading suggests is defective. Stage 0 also adds an aligned frame-time estimator G next to the historical H, which attributes each interval to the following frame. Stage 1: candidates A (dispatch cap), A′ (lean host dispatch, ordering-safe), B (GPU tick-0 restore), C (verified keyframes), D (no drawable writes) and F (fused replay, approved; every boundary's half kicks and diagnostics preserved) are each bitwise-verified alone (V1–V8, zero mismatches) and selected by fixed margins. Failing combinations shed candidates in the fixed order C, D, A, A′, B, F. Freeze: candidate, scorer and selection are committed and pinned first, then blind 10-minute confirmation records and their receipt; a mechanical check enforces this. Stage 2 re-runs every Milestone 3 workload and criterion on the archived records (K1 must pass under both H and G), adds seek-long, seek-cold, seek-compare2 and seek-evict, runs a same-day e10a02c control and requires an exact A0 accuracy reproduction. Objectives O1–O6. Predictions: A fixes 10k K1, B removes the 1M stall, and only F clears 1M K2, if it is bitwise identical. Stage 1 (exploratory, docs/validation/seek-performance-stage1.md): every candidate passes V1–V8 bitwise (18 runs each, 5,042 captures; C caught 452/452 injected corruptions); development timing selects A′, A, B and D. F is not selected: alone it loses K1 under the aligned estimator at 1M, because the rebuild stalls B removes dominate its few seek frames. C is not selected: its rule-1 metric is not evaluable. The fixed combination A′+A+B+D would leave 1M K2 near 59 periods/s; reported to Zach before any combination or freeze. Amendment 2 (docs/validation/seek-performance-amendment-2.md, prospective, post hoc in origin): B+F and A′+A+B+D+F against A′+A+B+D as matched control. Amendment 2 results (development, docs/validation/seek-performance-amendment-2-results.md): CTRL, BF and EXT pass the full V battery. B removes F's aligned K1 failure (1M seek G p95 26.3 ms against 170). CTRL qualifies and, unexpectedly, clears 1M K2 at 65 periods/s. EXT qualifies under the fixed rule: no K lost against the incumbent or CTRL, smoke under 1 ms, memory within limits, and the pooled 1M cold replay rate at 419 against CTRL's 65 (+544%). EXT is the configuration to freeze; the freeze awaits Zach. K1 margins about 4–6 ms. Freeze (F1): A′+A+B+D+F frozen with the evaluator, scoring configuration, selection and decision scripts and runners in research/archive/EXP-047/freeze.json (docs/validation/seek-performance-freeze.md); the archive's subpaths are cited individually so that F2 can add only inputs/. Confirmation records, F2 and Stage 2 wait for Zach's externally recorded pin. Stage 2 (confirmation, 20 Dec 2026, F1 pin ace3e54 reviewed and recorded externally by Codex; F2 a250bf4 added only inputs/): the release candidate A′+A+B+D+F is fully qualified for Milestone 4A at 10k, 100k and 1M. Every Milestone 3 gate, A0, V1–V8 (18/18 runs, 5,040 captures, 0 mismatches), O1–O6 and seek-long, seek-cold and seek-compare2 pass. The 1M seek-family worst p95 (H) is 26.5–28.9 ms, the slowest median seek rate is 149 periods/s (seek-compare2) and 422–436/s elsewhere, the worst 1M backward-seek frame (G) is 16.5 ms, and O6 upload bytes equal the analytic model exactly in all 180 trials. The incumbent control reproduces Milestone 3's 10k K1 and 1M K2 failures on both the archived and the confirmation records. ADR-033 acceptance and merging wait for Zach (docs/validation/seek-performance-stage2.md). ADR-033 accepted by Zach on 20 December 2026 after Codex's independent review: A′+A+B+D+F is the viewer's default seek path and 10k, 100k and 1M are full release; the incumbent stays available as --seek-candidates incumbent.

**Why** ADR-032 deferred items 1, 2, 4 and 5. Seek re-qualification is required before the release configuration can change.

**Alternatives** Larger recorded batches (ADR-032 item 3; excluded because regrouping changes bits and records); re-running Milestone 3 seek trials (rejected: no rescue by re-running); accepting the 1M limit.

**Limits** One machine and display (RTX 5060 Ti, driver 621.47, 360 Hz, 1080p); ten-period smooth case; edited epochs exploratory; A6/A8 failures stand. EXP-044 accuracy is not re-measured but transfers through the bitwise gates and an exact A0 reproduction. If the incumbent wrap is defective, it is reported separately and not fixed here; no workload reaches it. Timed stages coordinate with EXP-046's Windows evaluation. Independent of codex/research-infrastructure-v2. Stage 1 and Amendment 2 development timing ran without an effective GPU-idle gate: the Stage 1 runner's nvidia-smi call failed (exit 255) and its failure was masked, so the gate never sampled (found at F1; the Stage 2 gate checks every sample's exit code). The confirmation records may equal the development records in content at 100k and 1M (fixed seed and edit schedule, one-step batches); the receipt records it. Stage 2: execution was independent, but the workload content largely was not. The confirmation records share the fixture, seed and scripted edit schedule with the development records (all 100 edit values identical; 92–96 of 100 edits on the same tick), and the archived Milestone 3 records at 100k and 1M are exact prefixes of them, so no generalization beyond that content is claimed. Deviation D-S2-1: the pinned qualify-4a.ps1 confirm step failed before any trial (absolute -OutDir; pwsh PSModulePath inherited by 5.1 children), and untracked orchestration with the pinned arguments completed it (archived in stage2/orchestration/). Every trial ran in Windows PowerShell 5.1, with pwsh 7.7.1 at the top level for records generation and the first attempt.

**Revisit** After Stage 0 findings (reported to Zach before candidate code) and after Stage 2, at ADR-033.

**Design** preregistered. cosmos-bench seek-stage0 wrap (Stage 0); cosmos-bench seek-verify (Stage 1); scripts\qualify-4a.ps1 -Step confirm -Pin <F1> (Stage 2).

**Depends on** [ADR-031](#adr-031) · [ADR-032](#adr-032) · [EXP-044](#exp-044) · [EXP-045](#exp-045)

**Used by** [ADR-033](#adr-033) · [EXP-048](#exp-048)

**Evidence** [seek-performance-protocol.md](../docs/validation/seek-performance-protocol.md) · [seek-performance-amendment-2.md](../docs/validation/seek-performance-amendment-2.md) · [seek-performance-amendment-2-results.md](../docs/validation/seek-performance-amendment-2-results.md) · [seek-performance-stage0.md](../docs/validation/seek-performance-stage0.md) · [seek-performance-stage1.md](../docs/validation/seek-performance-stage1.md) · [seek-performance-freeze.md](../docs/validation/seek-performance-freeze.md) · [README.md](../research/archive/EXP-047/README.md) · [](../research/archive/EXP-047/stage0/) · [](../research/archive/EXP-047/stage1/) · [](../research/archive/EXP-047/amendment-2/) · [](../research/archive/EXP-047/config/) · [](../research/archive/EXP-047/selection/) · [](../research/archive/EXP-047/freeze/) · [freeze.json](../research/archive/EXP-047/freeze.json) · [seek-performance-stage2.md](../docs/validation/seek-performance-stage2.md) · [](../research/archive/EXP-047/inputs/) · [](../research/archive/EXP-047/stage2/)

**Git** `9fb02ea2e9` → `878e16405d` → `b1263f64c4` → `1d481af412` → `3047f3493b` → `4c504841a0` → `0c67af78f7` → `0a0fe397d1` → `6510ce5b42` → `668b2488ac` → `263889fdf6` → `ace3e54386` → `a250bf4f1b`

### EXP-048

**Incumbent defect: a GPU ring dispatch ending at a multiple of 2^32 steps executes no steps (mitigated by ADR-035, not fixed)** · 2026-12-19 · observed · [record](../research/experiments/EXP-048.json)

**Result** MITIGATED on 20 December 2026 by ADR-035, not fixed: every guarded path refuses a request that would pass tick 2^32-2, so neither the zero-step dispatch nor the sentinel collision can be reached. The kernels still contain both defects. The original finding follows unchanged. Found by EXP-047 Stage 0 W and reported separately. When an incumbent RingSim::advance dispatch ends exactly at a multiple of 2^32, the kernel receives k1 as u32 = 0 and loops k0..k1 zero times. It executes no drift and no closing kick, applies an unmatched opening half kick and writes drawables at the start tick, while the CPU clock advances by the full step count. Against an independent CPU f64 WhTracers reference started from the GPU's outputs, the controls at 2^31-8 and 2^30-8 agree to 6e-6 in position after 16 steps; at 2^32-8 the error is 2.3e-4 to 1.3e-3 with the nominal moon and 2.9e-2 to 1.3e-1 with G·m = 1e-3. Newton iteration counts confirm the missing steps. cosmos_core::replay::dispatches mirrors the split, so replay reproduces the defect. W1 and W2 fail, W3 is not exercised and W4 passes. The defect is reachable only after about 1.1e8 moon periods (about 4.2 days at the viewer's 300 periods/s); no record, experiment or release claim reaches it.

**Why** Zach required independent verification of the existing wrap before EXP-047 could rely on bitwise agreement with the incumbent at that boundary. Agreement with an incorrect incumbent is insufficient.

**Alternatives** Fix the shader to loop on the wrapping step count; refuse advances that cross a multiple of 2^32 (host guard); publish a duration limit. None was taken here. ADR-035 later adopted the host guard, with the limit at 2^32-2.

**Limits** 1,024 tracers on the release fixture and 16 steps around one wrap. Encounter diagnostics were not exercised (the enc_first sentinel collision comes from reading the code only). One GPU, driver and CubeCL version; the loop codegen could differ elsewhere. No fix has been adopted: EXP-049 validated corrected kernels but failed its cost ceiling, and ADR-035 guards the defect instead.

**Revisit** On any change to wh_polar, RingSim::advance or the guard, or on any reopening condition in ADR-035.

**Design** exploratory. At c29f913 or earlier: cargo run --release --locked -p cosmos-bench -- seek-stage0 wrap --out DIR. From ADR-035 on, the guard refuses this run at tick 2^32-8 + 16.

**Depends on** [ADR-009](#adr-009) · [ADR-031](#adr-031) · [EXP-047](#exp-047)

**Used by** [ADR-035](#adr-035) · [EXP-050](#exp-050)

**Evidence** [phase-wrap-defect.md](../docs/validation/phase-wrap-defect.md) · [wrap.json](../research/archive/EXP-047/stage0/wrap.json)

**Git** `878e16405d`

### EXP-050

**Guarded session limit before 2^32-1 (W-H): an explicit, recoverable refusal that mitigates EXP-048 without changing the shipped kernels** · 2026-12-20 · mixed · [record](../research/experiments/EXP-050.json)

**Result** Outcome: adopted through ADR-035 (accepted 20 December 2026) in its corrected form. Both verdicts below are kept: run 1 failed, corrective addendum 1 passed. Corrective addendum 1 (registered 3c6a957, run e00141e, 53 GPU-min): the corrected limit notification passes. A wrapped, non-scrolling foreground notice was seen complete and readable at 1600x960 and 1280x720, at 10k and 1M, in recorded and unrecorded runs; the pixel check rejected both hidden controls and run 1's failed screenshots, and all 14 images were opened and recorded by SHA-256. Production exclusion (rerun once after harness failure A1), K1, complete G2 and P2 pass; a supplementary test covers standalone D at the real limit; K2, G1, B1-B4 and P1 carry over from run 1 through a gate that held. At the time of that result ADR-035 was only a draft. Status stays mixed because run 1 failed. Run 1 result, 20 December 2026 (stands): guard failure on G2 item 1, not adopted as is. The limit message exists but is not visible in the viewer's default window: the registered screenshots at 10k and 1M show it scrolled out of view below the HUD, and its unwrapped text widens the panel. The automated check passed item 1 by testing only that the screenshots exist; inspecting them overrides it. Every other criterion passes in one run (65.5 GPU-min) with no harness failures or reruns. K1: all 49 cube items byte-identical to c29f913. K2: 7 of 7 compiled kernels identical under a matched schedule, and refusals add no dispatch or compilation. KN and GN fire. G1: refusal at the real L = 2^32-2 before any recorder, player, backend or GPU change, with the session usable afterwards. G2 items 2-6 at a reduced limit of 100,003: genuine recordings from tick 0 save, reopen in the release viewer and replay to their live digests in all five seek modes; seeks, cancels, twins, unrecorded runs and over-long records behave as specified. B1-B4 pass (60 runs, 14,826 frame checksums, 48 end states byte-equal). P1 ratios are 0.993-1.000, and P2 escalated no cell. Coverage gap: standalone D (skip-draw alone) has no explicit refusal test at L; low significance, because the check runs before the mode is used. Registered consequence: a corrected guard needs a dated addendum before any re-run; ADR-035 is not drafted; EXP-048 stays open and is not marked mitigated. Awaiting architectural review. Design (registered 5c70e0f): last supported tick L = 2^32-2; one predicate checked at the session (non-halting BeyondSupportedLimit), the ring and the research paths; the viewer clamps, pauses and shows a message; the shipped kernels and the record format are unchanged; MAX_EVENTS is distinguished from L.

**Why** EXP-049's correct wrap fix failed P1 and was not adopted. The architectural decision of 20 December 2026 chose W-H as the immediate successor and kept epoch-specialized execution as the preferred future candidate (feasibility assessment aa9bc9e). EXP-049's record and evidence live on the unmerged branch claude/exp-049-wrap-fix (results 1419131), so it is cited here rather than listed as a dependency of this branch's catalog.

**Alternatives** EXP-049 requalification (blocked by P1); epoch-specialized execution (preferred future resolution, with reopening conditions in the protocol section 7); a recording-format expansion (out of scope).

**Limits** Mitigation only: tick L = 2^32-2 is the last tick any session can reach. One GPU, driver and CubeCL version. The limit is reached through validation-only placement (G1) or a reduced effective limit (G2), not by running 2^32 steps. G2 was judged from process logs, reports and screenshots, not by hand. P2 never reaches the limit, so it does not measure the HUD with the message showing.

**Revisit** On any reopening condition in ADR-035 (protocol section 7); on any change to the step clock, RingSim::advance, the limit notification or the record format.

**Design** preregistered. pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/exp050-run.ps1, then scripts/exp050_check.py and an inspection of the g2/limit-*.png screenshots. Archive: scripts/exp050_archive.py. Addendum 1: scripts/exp050-addendum1-run.ps1, an inspection record of every capture, then scripts/exp050_addendum1.py check.

**Depends on** [EXP-048](#exp-048) · [ADR-033](#adr-033) · [ADR-009](#adr-009)

**Used by** [ADR-035](#adr-035)

**Evidence** [phase-wrap-guard-protocol.md](../docs/validation/phase-wrap-guard-protocol.md) · [phase-wrap-defect.md](../docs/validation/phase-wrap-defect.md) · [phase-wrap-guard-deviations.md](../docs/validation/phase-wrap-guard-deviations.md) · [phase-wrap-guard-results.md](../docs/validation/phase-wrap-guard-results.md) · [README.md](../research/archive/EXP-050/README.md) · [check.json](../research/archive/EXP-050/run1/check.json) · [limit-10000.png](../research/archive/EXP-050/run1/g2/limit-10000.png) · [limit-1000000.png](../research/archive/EXP-050/run1/g2/limit-1000000.png) · [SHA256SUMS.txt](../research/archive/EXP-050/run1/SHA256SUMS.txt) · [phase-wrap-guard-addendum-1.md](../docs/validation/phase-wrap-guard-addendum-1.md) · [phase-wrap-guard-addendum-1-deviations.md](../docs/validation/phase-wrap-guard-addendum-1-deviations.md) · [phase-wrap-guard-addendum-1-results.md](../docs/validation/phase-wrap-guard-addendum-1-results.md) · [phase-wrap-guard-adr-035-draft.md](../docs/validation/phase-wrap-guard-adr-035-draft.md) · [README-addendum1.md](../research/archive/EXP-050/README-addendum1.md) · [check.json](../research/archive/EXP-050/run2-addendum1/check.json) · [carry.json](../research/archive/EXP-050/run2-addendum1/carry.json) · [visible.json](../research/archive/EXP-050/run2-addendum1/g2/visible.json) · [visual-inspection.json](../research/archive/EXP-050/run2-addendum1/g2/visual-inspection.json) · [SHA256SUMS.txt](../research/archive/EXP-050/run2-addendum1/SHA256SUMS.txt)

**Git** `ee98802cc8` → `5c70e0f517` → `f246f06674` → `3c6a957402` → `e00141edb5` → `bb041227c4`

### EXP-055

**Steps about the moons on rings and moons that were not used to find them** · 2026-12-22 · passed · [record](../research/experiments/EXP-055.json)

**Result** Passed on every registered level. In all 38 judged cases, on the RTX 5060 Ti and on the built-in AMD graphics, the new steps are within 1 point of a much finer reference in what is lost (largest miss 0.12) and in what is lost or scattered far (0.49), and within 10% in every band (7.5%). The old method misses by up to 26 points and 53%, and fails 15 and 14 of the 15 heavy cases. The reference agrees with itself at half the step and with REBOUND 5.2.5 in five cases. Files of v0.2.0 and runs that move no moon are the same to the last bit, and so are 13 new runs live and replayed, up to 50 million. No submission took over 0.67 s. The two cases that were only reported, expected to miss, did not: a throw of 2e-4 over 1,000 periods loses 0.33 to 0.38% instead of 0.03%, and a giant of 6e-4 is off by up to 7.1% in its worst band. Times, not judged: no slower to speak of at 1 and 5 periods a second with 50 million; the top speed there falls by 22 to 29%. One deviation, written down before any comparison: REBOUND groups in which the time stood still were followed tracer by tracer; all finished.

**Why** A change to the default method for moved moons needs a preregistered study on fixtures that were not used to find it (ADR-036). The trial set the levels on 56 cases and nine systems of its own.

**Alternatives** Accept the trial as it is, which tested the method on the cases that shaped it. Judge single paths, which the method does not promise. Only REBOUND as the reference: it is the outside check here, in five cases.

**Limits** Up to 3e-4 of the planet's mass and 100 periods after the last change; 1,000 periods only for the usual moon and only for what is lost. One to seven moons, one shape of ring, one plane, massless tracers. Not judged: single paths, patterns around the ring, the tint, times.

**Revisit** On any change of the kernel, the step, the reach or the number of parts of a step.

**Design** preregistered. docs/validation/near-moon-protocol.md: cargo build --release -p cosmos-gpu --example exp055 -p cosmos-viewer, then bash scripts/exp055.sh fine outside card amd exact large long time top check.

**Depends on** [ADR-036](#adr-036) · [ADR-038](#adr-038) · [ADR-040](#adr-040) · [ADR-046](#adr-046)

**Evidence** [near-moon-protocol.md](../docs/validation/near-moon-protocol.md) · [near-moon-results.md](../docs/validation/near-moon-results.md) · [README.md](../research/archive/EXP-055/README.md) · [check.txt](../research/archive/EXP-055/check.txt) · [check.txt](../research/archive/EXP-055/amd/check.txt) · [exp055-rebound.py](../research/notes/exp055-rebound.py) · [near-moon.md](../research/notes/near-moon.md) · [near-moon.py](../research/notes/near-moon.py)

**Git** `bc0e64ce6f` → `18afa77d8a` → `8858b09d2f`

## Architecture decisions

### ADR-001

**Optimize physical accuracy per unit of work** · 2026-12-17 · accepted · [record](../decisions/ADR-001.json)

**Decision** Keep a headless scientific engine with explicit accuracy modes and observable error budgets.

**Why** A cheaper run matters only when it reproduces the intended effect.

**Alternatives** Choose by FPS or particle count alone.

**Limits** No matched external comparison or global accuracy grade exists.

**Revisit** Revisit objectives with a new workload and explicit tolerances.

**Depends on** [EXP-001](#exp-001)

**Used by** [ADR-021](#adr-021) · [ADR-023](#adr-023) · [ADR-031](#adr-031)

**Git** `1754b4c291`

### ADR-002

**Author host, kernels and draw shaders in Rust** · 2026-12-17 · accepted · [record](../decisions/ADR-002.json)

**Decision** Keep host and CubeCL on stable Rust. Build Rust-GPU shaders separately on pinned nightly and commit reproducible SPIR-V.

**Why** Isolation keeps normal builds stable while satisfying the language requirement.

**Alternatives** Handwritten WGSL would need a scope change. Generated shader code is allowed.

**Limits** Historical Python studies are offline artifacts only.

**Revisit** Repeat shader rebuilds and reassess on toolchain conflicts.

**Depends on** [EXP-005](#exp-005)

**Used by** [ADR-005](#adr-005)

**Git** `54c115da4c` → `2ff3bbf6e9`

### ADR-003

**Keep independent CPU f64 references** · 2026-12-17 · accepted · [record](../decisions/ADR-003.json)

**Decision** Separate typed massive bodies from massless tracers. Use dimensionless G = 1 fixtures, explicit softening, deterministic hashes and independent checks.

**Why** Analytic cases, paired versus gathered sums and refined RK4 catch distinct errors.

**Alternatives** Use one fast kernel as its own oracle.

**Limits** A reference has a finite validated domain.

**Revisit** Require a new reference when adding forces or regimes.

**Depends on** [EXP-002](#exp-002) · [EXP-003](#exp-003) · [EXP-004](#exp-004)

**Used by** [ADR-004](#adr-004)

**Git** `1754b4c291` → `aff962a5bd`

### ADR-004

**Split ownership by interaction model** · 2026-12-17 · accepted · [record](../decisions/ADR-004.json)

**Decision** Keep massive state and frame roots on CPU f64, dense one-way tracer batches on GPU in local units, and retain a headless CPU path.

**Why** Small source ephemerides can drive many independent trajectories without per-step tracer readbacks.

**Alternatives** Move all bodies to the GPU or exchange tracer arrays each step.

**Limits** GPU f64 support is unnecessary here. General translation and rebase tests remain open.

**Revisit** Profile coupling and dispatch when tracers exert forces.

**Depends on** [ADR-003](#adr-003) · [ASM-002](#asm-002)

**Used by** [ADR-007](#adr-007) · [ADR-031](#adr-031)

**Git** `1754b4c291`

### ADR-005

**Share one wgpu device with CubeCL** · 2026-12-17 · accepted · [record](../decisions/ADR-005.json)

**Decision** Bind the CubeCL storage allocation and byte offset directly for vertex pulling. Serialize tests sharing device counters and context.

**Why** The shared-buffer test worked despite the absence of vertex-buffer usage flags.

**Alternatives** A repack pass, separate devices or an unmeasured mandatory abstraction layer.

**Limits** The result establishes feasibility. No head-to-head proof of the fastest backend.

**Revisit** Require repeatable end-to-end wins and equivalent observability to replace this path.

**Depends on** [ADR-002](#adr-002) · [EXP-005](#exp-005)

**Used by** [ADR-011](#adr-011) · [ADR-031](#adr-031)

**Git** `54c115da4c` → `2ff3bbf6e9`

### ADR-006

**Keep all-pairs as a reference for mutual forces** · 2026-12-17 · deferred · [record](../decisions/ADR-006.json)

**Decision** Use direct summation for small patches and evaluate compensated accumulation before scaling.

**Why** Observed f32 force error grows with N, and direct work is quadratic.

**Alternatives** Tiled partial sums, a tree, mesh or multipoles after profiling.

**Limits** The tracer demo pays no mutual-force cost.

**Revisit** Compare clustered and uniform force tails, drift, build cost and memory.

**Depends on** [EXP-006](#exp-006)

**Used by** [ADR-019](#adr-019) · [ADR-042](#adr-042)

**Git** `54c115da4c` → `2ff3bbf6e9`

### ADR-007

**Use fixed-step Wisdom–Holman for the smooth ring** · 2026-12-18 · accepted · [record](../decisions/ADR-007.json)

**Decision** Apply perturbation kicks around Kepler drift in the translating planet frame, including indirect acceleration. Start at nominal 16 inner steps.

**Why** This was the cheapest tested setting clearing both short-run gates.

**Alternatives** Leapfrog remains a comparator. Eight steps failed the small moon signal.

**Limits** Benchmark output alignment rounds to 400 total steps. Viewer steps use the actual inner period divided by 16.

**Revisit** Retest each new orbital regime against a converged reference.

**Depends on** [EXP-007](#exp-007) · [ADR-004](#adr-004)

**Used by** [ADR-009](#adr-009) · [ADR-014](#adr-014) · [ADR-031](#adr-031) · [EXP-038](#exp-038)

**Git** `c3ed28573c` → `f1ec472716`

### ADR-008

**Cartesian f32 as the default ring state** · 2026-12-18 · rejected · [record](../decisions/ADR-008.json)

**Decision** Retain the Cartesian implementation as a negative control.

**Why** Both device seeds missed position and moon gates. Smaller steps increased error.

**Alternatives** Represent normalized deviations about the unperturbed orbit.

**Limits** This rules out the measured implementation on this workload only.

**Revisit** A materially different precision path can challenge it at matched cost.

**Depends on** [EXP-008](#exp-008) · [EXP-009](#exp-009)

**Used by** [ADR-009](#adr-009)

**Git** `274ee3e84e` → `212b85c53c`

### ADR-009

**Represent ring tracers as polar residuals** · 2026-12-18 · provisional · [record](../decisions/ADR-009.json)

**Decision** Use a wrapping u32 turn clock with quantized rate, bounded angles and f32 radial, angular and velocity deviations.

**Why** The short GPU sweep passed with repeatable output and modest transfer costs.

**Alternatives** Cartesian storage, split precision or a new local basis.

**Limits** The long-duration trust claim failed. No blanket endorsement of f32.

**Revisit** Require full horizon gates before raising the quantitative limit.

**Depends on** [ADR-007](#adr-007) · [ADR-008](#adr-008) · [EXP-010](#exp-010) · [ASM-005](#asm-005)

**Used by** [ADR-010](#adr-010) · [ADR-013](#adr-013) · [ADR-024](#adr-024) · [ADR-031](#adr-031) · [ADR-035](#adr-035) · [EXP-038](#exp-038) · [EXP-041](#exp-041) · [EXP-048](#exp-048) · [EXP-050](#exp-050)

**Git** `274ee3e84e` → `212b85c53c`

### ADR-010

**Keep physics ticks independent of presentation** · 2026-12-18 · accepted · [record](../decisions/ADR-010.json)

**Decision** Advance a fixed timestep. Slow simulated time under load and interpolate only display state. Apply mass edits at tick boundaries with continuous positions and velocities and a new ephemeris.

**Why** Avoid changing the physical experiment with frame rate. Preserve the zero-step edit regression test.

**Alternatives** Larger timesteps under load or unscheduled mid-step edits.

**Limits** General saved replay and arbitrary moon dragging remain open.

**Revisit** Replay edits at varied render rates and verify matched ticks before generalizing.

**Depends on** [ADR-009](#adr-009) · [EXP-011](#exp-011) · [EXP-028](#exp-028)

**Used by** [ADR-021](#adr-021) · [ADR-031](#adr-031)

**Git** `5c3b895435` → `ae2074f7b0`

### ADR-011

**Draw persistent state and restrict readbacks** · 2026-12-18 · accepted · [record](../decisions/ADR-011.json)

**Decision** Use persistent resident buffers with winit and egui. Read compact diagnostics during play and reserve full reads for explicit validation or saves.

**Why** The interactive run demonstrates the shared allocation path under load.

**Alternatives** Stream positions through the CPU on every frame.

**Limits** Diagnostic bandwidth inside each dispatch still costs time.

**Revisit** Profile stalls and per-step diagnostics before optimizing.

**Depends on** [ADR-005](#adr-005) · [EXP-011](#exp-011) · [ASM-010](#asm-010)

**Used by** [ADR-031](#adr-031)

**Git** `5c3b895435` → `ae2074f7b0`

### ADR-012

**Separate resonance evidence from solver trust** · 2026-12-18 · accepted · [record](../decisions/ADR-012.json)

**Decision** Keep the committed predictions, controls and A1–A9 verdicts. Evaluate A1–A5 and A9 for attribution, A6–A8 for trust.

**Why** The centers and eccentricity peaks survive controls despite amplitude disagreement.

**Alternatives** A screenshot or one combined pass label.

**Limits** The protocol is specific to the circular ring.

**Revisit** Pre-register a new protocol for a new physical question.

**Depends on** [EXP-013](#exp-013) · [EXP-014](#exp-014) · [EXP-015](#exp-015) · [EXP-016](#exp-016)

**Used by** [ADR-013](#adr-013) · [ADR-023](#adr-023) · [ADR-031](#adr-031)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### ADR-013

**Limit quantitative claims by observable and duration** · 2026-12-18 · provisional · [record](../decisions/ADR-013.json)

**Decision** Report the matched profile measurements by epoch. Treat late depths and eccentricity amplitudes as approximate until revalidated.

**Why** E1 found a widening discrepancy. The common split can still share bias.

**Alternatives** Apply an across-the-board 1% claim or relax A6 and A8.

**Limits** E1 is exploratory and samples 200k tracers.

**Revisit** Compare a precision challenger at fixed step, then rerun the original gates and new seeds.

**Depends on** [ADR-009](#adr-009) · [ADR-012](#adr-012) · [EXP-017](#exp-017) · [ASM-006](#asm-006)

**Used by** [ADR-024](#adr-024) · [ADR-031](#adr-031) · [EXP-038](#exp-038) · [EXP-041](#exp-041)

**Git** `bb56d27ddc` → `01ca0798cd`

### ADR-014

**Detect close approaches before automating fallback** · 2026-12-18 · deferred · [record](../decisions/ADR-014.json)

**Decision** Watch for crossings including between endpoints around the three-Hill-radius region. Keep moon dragging out of the supported regime.

**Why** A close pass can invalidate the perturbation split.

**Alternatives** Global refinement, hybrid encounter integration or reversible switching.

**Limits** A warning cannot certify the deflection.

**Revisit** Test grazing, fast, simultaneous and repeated encounters against converged trajectories.

**Depends on** [ADR-007](#adr-007) · [ASM-004](#asm-004) · [EXP-029](#exp-029)

**Used by** [ADR-015](#adr-015) · [ADR-025](#adr-025) · [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-039](#adr-039)

**Git** `1754b4c291`

### ADR-015

**Defer independent clocks and block stepping** · 2026-12-18 · deferred · [record](../decisions/ADR-015.json)

**Decision** Keep one fixed step per run until measured scale requires hierarchical stepping.

**Why** Switches can introduce secular error or break reversibility.

**Alternatives** Synchronized block methods or hybrid schemes with explicit switching tests.

**Limits** Encounter handling and independent clocks are separate questions.

**Revisit** Profile a bottleneck and test reversibility and secular drift across switches.

**Depends on** [ADR-014](#adr-014)

**Used by** [ADR-025](#adr-025)

**Git** `1754b4c291`

### ADR-016

**Evaluate adaptive reconstruction off the production path** · 2026-12-17 · superseded · [record](../decisions/ADR-016.json)

**Decision** Use a rotating residual field with independent audit labels, two-dimensional refinement and a direct fallback for experiments.

**Why** Raw interpolation, static grids and radial refinement failed on longer windows.

**Alternatives** Direct WH is the production control. Frequency spacing and sparse warnings alone are insufficient.

**Limits** Model savings omit GPU readout and density error. Superseded on 2026-12-18 by ADR-030, which closes adaptive reconstruction for the first production milestone after the off-path evaluation this record called for; status was provisional until then and the other fields are unchanged. No production rollout occurred. The matched device timing asked for under revisit was never made and is now one of ADR-030's reopening conditions.

**Revisit** Require matched device timing, density, phase, velocity and worst-case error.

**Depends on** [EXP-018](#exp-018) · [EXP-019](#exp-019) · [EXP-020](#exp-020) · [EXP-021](#exp-021) · [ASM-008](#asm-008)

**Used by** [ADR-017](#adr-017) · [ADR-030](#adr-030)

### ADR-017

**Bound historical replay as a reference policy** · 2026-12-17 · superseded · [record](../decisions/ADR-017.json)

**Decision** Keep headstart90k as the matched replay control. The next research candidate is ADR-018.

**Why** Reactive work spiked and a cap by itself lost accuracy. Early queued work bounded the tested peak.

**Alternatives** Trend-based and staged preparations traded peak for extra work or misses.

**Limits** Superseded as first prototype candidate only. No production rollout occurred.

**Revisit** Use if synthesis cannot satisfy local accuracy or invariant constraints.

**Depends on** [ADR-016](#adr-016) · [EXP-022](#exp-022) · [EXP-023](#exp-023) · [EXP-024](#exp-024)

**Used by** [ADR-018](#adr-018)

### ADR-018

**Test early synthesis without replay** · 2026-12-18 · superseded · [record](../decisions/ADR-018.json)

**Decision** Compare wider insertion and readout with early activation and an optional conserved-speed correction only for compatible circular epochs.

**Why** The old schedule failed. The tuned policy reduced modeled work and p99 at matched checkpoints.

**Alternatives** Budgeted replay and direct integration remain controls.

**Limits** Exclude projection from the direct integrator drift test. Fresh-seed outliers and edit invalidation remain. Superseded on 2026-12-18 by ADR-030, which closes adaptive reconstruction for the first production milestone; status was provisional until then and the other fields are unchanged. Hand-over without replay was tested further in independent review 001: it needs an exact invariant, an integrator that conserves it and an early trigger, and edit invalidation was confirmed on unseen schedules. The end-to-end GPU comparison asked for under revisit was never made and is now one of ADR-030's reopening conditions.

**Revisit** Require independent, end-to-end GPU comparisons and a fallback for unreliable labels.

**Depends on** [ADR-017](#adr-017) · [EXP-025](#exp-025) · [EXP-026](#exp-026) · [EXP-027](#exp-027) · [ASM-007](#asm-007)

**Used by** [ADR-030](#adr-030)

### ADR-019

**Separate collisions and collective gravity** · 2026-12-18 · deferred · [record](../decisions/ADR-019.json)

**Decision** Start from a local patch. Compare collisionless, contact-only, gravity-only and combined cases with direct small-system references.

**Why** A massless lane demonstrates resonant forcing only.

**Alternatives** Jump to a global massive ring.

**Limits** No self-gravity wakes or collisional damping have been validated.

**Revisit** Require pair, pile, missed-contact, dispersion and resolution tests before scaling.

**Depends on** [ADR-006](#adr-006) · [ASM-002](#asm-002)

**Used by** [ADR-020](#adr-020) · [ADR-042](#adr-042)

**Git** `1754b4c291`

### ADR-020

**Gate fragmentation, hydrodynamics and changing resolution** · 2026-12-18 · deferred · [record](../decisions/ADR-020.json)

**Decision** Track mass, spin, momentum, binding energy, heat and ejecta. Test isolated split/merge cycles before adaptive massive models.

**Why** Changing represented material can inject energy. A camera change must never change physics.

**Alternatives** Fixed resolution, analytic mergers or offline impact research first.

**Limits** Tracer reconstruction carries no material inventory.

**Revisit** Compare multiple resolutions and matching published material benchmarks before real-time claims.

**Depends on** [ADR-019](#adr-019)

**Git** `1754b4c291`

### ADR-021

**Preserve a path to persistent worlds and a game** · 2026-12-18 · deferred · [record](../decisions/ADR-021.json)

**Decision** Keep simulation headless and design for stable IDs, explicit epochs, timestamped commands and versioned snapshots. Revisit the game loop after the demo and performance review.

**Why** Scenario tooling and reproducible experiments are useful independently of game design.

**Alternatives** Colony, mining and orbital construction remain ideas.

**Limits** Full persistence, climate, economy, progression and multiplayer are outside the present build.

**Revisit** Require restart and intervention tests, then agree on the product direction.

**Depends on** [ADR-001](#adr-001) · [ADR-010](#adr-010)

**Used by** [ADR-031](#adr-031)

**Git** `1754b4c291`

### ADR-022

**Qualify each hardware path separately** · 2026-12-18 · accepted · [record](../decisions/ADR-022.json)

**Decision** Use the Windows RTX 5060 Ti as the first measured target, retain CPU validation and report backend-specific limitations.

**Why** Only one device and backend supplied the original GPU evidence.

**Alternatives** Assume portability based on a shared API.

**Limits** Mac Metal, another vendor and independent GPU capture remain open.

**Revisit** Re-run shared draw, force, accuracy and sustained interaction tests per target.

**Depends on** [EXP-005](#exp-005) · [EXP-011](#exp-011) · [ASM-003](#asm-003)

**Used by** [ADR-031](#adr-031)

**Git** `1754b4c291`

### ADR-023

**Preserve evidence and allow future architectural challenges** · 2026-12-18 · accepted · [record](../decisions/ADR-023.json)

**Decision** Version outcomes, assumptions, alternatives and revisit conditions beside code. Start an independent review from the objective before showing incumbents.

**Why** A failed proposal and its controls help a future reviewer avoid repeating work while leaving room for new methods.

**Alternatives** Rely on chat history or permanently assign architecture to one model.

**Limits** Backfilled reasons are retrospective. Git history supplies chronology and does not prove intent.

**Revisit** Reopen on failed gates, new capabilities, different workloads or credible counterexamples.

**Depends on** [ADR-001](#adr-001) · [ADR-012](#adr-012)

**Used by** [ADR-036](#adr-036)

### ADR-024

**Keep wh_polar as the default ring kernel; hold X-D+X-E as opt-in** · 2026-12-18 · accepted · [record](../decisions/ADR-024.json)

**Decision** Apply EXP-032's pre-registered rule as written: the strongest candidate failed A8 on the unseen seed through the CPU reference clause and costs 1.34×, above the 1.2× allowed for partial adoption, so the frozen wh_polar stays the default. X-D+X-E stays available through RingSim::new_x and cosmos-viewer --kernel.

**Why** Thresholds and the decision rule were fixed before the runs. The candidate passed every GPU-side clause on both seeds, but re-reading the rule after the fact to adopt it would defeat pre-registration.

**Alternatives** Adopt X-D+X-E now on the grounds that the failing clause measures the reference; adopt X-E alone (passes A8, fails A6, 1.11×); adopt the five-option combination (passes both at 1.51×).

**Limits** Quantitative late-horizon amplitudes from the default kernel remain limited by ADR-013. The opt-in kernel is validated on one platform and timestep.

**Revisit** A new pre-registered record that settles whether A8's CPU-reference clause should gate GPU candidates and what cost is acceptable, or a cheaper candidate that passes as written.

**Depends on** [ADR-009](#adr-009) · [ADR-013](#adr-013) · [EXP-032](#exp-032) · [ASM-011](#asm-011)

**Used by** [ADR-031](#adr-031) · [ADR-036](#adr-036)

**Git** `9b3eb9d0a2`

### ADR-025

**Defer encounter solver selection to architectural review** · 2026-12-18 · superseded · [record](../decisions/ADR-025.json)

**Decision** Eight options are documented with tradeoffs against the EXP-034 evidence: global refinement, rungs, hybrid changeover, reversible switching with step rejection, moon-centric drift, a GPU adaptive queue, regularization and a physical moon radius. None is selected; moon dragging stays disabled.

**Why** EXP-034 shows the WH split, not the arithmetic, fails below about 1 r_H; refinement fixes 0.2–2 r_H only; the existing flag catches every qualified event but not run failures; moon-relative coordinates remove the precision problem near the moon. The choice involves model (moon radius), latency and reversibility decisions that belong to review.

**Alternatives** Adopt the review's TRACE recommendation directly; adopt moon-centric drift for GPU fit; refine globally.

**Limits** Families C and F are not yet qualified, so deep designed passes and fast-flyby deflection cannot yet score a solver. Superseded by ADR-027 after review answered the four questions (ADR-026: moon radius; CPU f64 fallback acceptable at first; reversibility prioritized; D and E first) and EXP-037 scored the D and E prototypes.

**Revisit** After review answers the four questions in docs/encounter-architectures.md, or when CPU prototypes are scored against EXP-034's qualified families.

**Depends on** [ADR-014](#adr-014) · [ADR-015](#adr-015) · [EXP-034](#exp-034) · [ASM-012](#asm-012)

**Used by** [ADR-026](#adr-026) · [ADR-027](#adr-027) · [EXP-037](#exp-037)

**Git** `5bb2e64837`

### ADR-026

**Configurable physical moon radius with an absorbing surface for tracers** · 2026-12-18 · accepted · [record](../decisions/ADR-026.json)

**Decision** Approved by Zach on 2026-12-18 in answer to review question 1 of docs/encounter-architectures.md. New physical scenarios may declare a moon radius R. A massless tracer whose moon distance reaches R is absorbed: removed, with a collision event (tracer, time, moon-relative position and velocity) recorded. Crossings between timesteps must be detected, not only crossings at step endpoints. R = 0 keeps the point-mass model, and every existing point-mass fixture and baseline stays unchanged. Material collision physics (bouncing, sticking, fragmentation, mass transfer) is separate work. Absorption and deliberate interventions such as moon edits and drags are irreversible events, kept separate from the conservative integration, which should be time-reversible.

**Why** EXP-034 found long point-mass ensembles dominated by passes below 1e-3 r_H that any physical moon would absorb (ASM-012): 30 of 32 b = 2 r_H tracers within 2,000 periods. A radius removes that unphysical regime, makes the chaotic-ensemble test meaningful and makes regularization (option G) unnecessary for physical scenarios. Ring-edge moons have R of order 0.5–1 r_H, R/r_H ≈ (R_planet/a)(3ρ_planet/ρ_moon)^(1/3); compact distant moons are smaller.

**Alternatives** Point masses only, with regularization for deep passes; softening (non-physical, and it alters the conservative dynamics); immediate full collision physics (out of scope for massless tracers).

**Limits** Massless tracers only. Absorption is the whole contact model: no bounce, sticking or mass gain, and the moon's mass and orbit are unaffected. Reversibility is required only of the conservative dynamics between events.

**Revisit** When massive or finite-size ring particles are modelled, or when Codex's contacts review proposes material collision physics.

**Depends on** [ADR-025](#adr-025) · [ASM-012](#asm-012) · [EXP-034](#exp-034)

**Used by** [ADR-027](#adr-027) · [ADR-031](#adr-031) · [EXP-036](#exp-036) · [EXP-037](#exp-037) · [EXP-043](#exp-043)

**Evidence** [encounter-architectures.md](../docs/encounter-architectures.md) · [encounter-reference-v3-protocol.md](../docs/validation/encounter-reference-v3-protocol.md)

**Git** `c9408f8254`

### ADR-027

**Encounter handling: D and E prototypes not adopted; prototype option C next** · 2026-12-18 · superseded · [record](../decisions/ADR-027.json)

**Decision** EXP-037's pre-registered rule found neither CPU f64 prototype eligible, so option C (smooth changeover) is warranted and is the next prototype. D (reversible switching with BS re-integration) met every gate except reversibility, which a single asymmetric trigger decision broke (2.6e-5); its accuracy matches the reference once the bulk is refined. E (moon-centric drift) also failed encounter-isolated accuracy on designed close passes. A CPU f64 fallback beside the GPU ring is viable at one frame (13.4 ms worst through 3,165 simultaneous encounters), but costs at least 0.2 ms per synchronized step. Moon dragging stays disabled. ADR-025's deferral is superseded by this record; production selection still needs a GPU-resident stage.

**Why** Zach prioritized reversibility for conservative encounters (2026-12-18). Endpoint-based discrete switching, as in D and E, changes the splitting when the forward and backward decisions differ. A MERCURIUS-style changeover keeps one Hamiltonian splitting everywhere, so a decision mismatch only changes which solver integrates the same sub-flow, at tolerance-level cost. A time-symmetric inner integrator (Gauss–Legendre) would also remove D's BS asymmetry (1.6e-8 with matched decisions).

**Alternatives** Adopt D anyway, accepting rare 1e-5 reversibility breaks; repair E (substep-level split choice, distance-based handling of invalid trials) and re-test; give D a symmetric GL fallback; refine the bulk (breaks S7).

**Limits** Based on CPU f64 prototypes and a synchronous CPU-fallback harness; GPU-resident costs are modelled only. The 16-step bulk limits end-to-end S1, S2 and S11 for every option that keeps the default kernel. Superseded by ADR-028 after EXP-039 found option C not eligible either.

**Revisit** When the option C prototype is scored against EXP-036's qualified reference, or if a repaired E or a symmetric-fallback D passes EXP-037's gates under a new ID.

**Depends on** [ADR-025](#adr-025) · [ADR-026](#adr-026) · [EXP-037](#exp-037)

**Used by** [ADR-028](#adr-028) · [EXP-039](#exp-039)

**Evidence** [encounter-options.md](../docs/validation/encounter-options.md) · [](../research/archive/EXP-037/)

**Git** `ec55628ccd`

### ADR-028

**Encounter handling after D, E and C prototypes: tradeoff for review** · 2026-12-18 · deferred · [record](../decisions/ADR-028.json)

**Decision** Three CPU f64 prototypes were scored against EXP-036's qualified reference (EXP-037, EXP-039); none meets every pre-registered gate. D (TRACE-like rejection with BS) has reference-level encounter accuracy, correct absorption and a CPU fallback that fits a frame (13.4 ms worst through 3,165 simultaneous encounters). Its only failure is reversibility: one in 168,710 steps took a different switching decision backwards (2.6e-5), and its BS fallback is asymmetric at 1.6e-8. E (moon-centric drift) is exactly reversible when decisions match and suits the GPU best, but misses accuracy on close passes and failed badly on an unbound orbit. C (smooth changeover) never mismatches, but is less accurate in 0.5–5 r_H at the bulk step and fails S3. Options for review: (1) adopt D as the provisional CPU fallback and document its rare reversibility breaks, counted per run; (2) give D a time-symmetric fallback integrator and treat decision mismatches as logged events; (3) repair E (distance-based handling of invalid trials, substep-level split choice) and re-test it for a GPU-resident path. Moon dragging stays disabled. Supersedes ADR-027.

**Why** Reversibility was prioritized for conservative encounters, but every discrete-switching design breaks it rarely, and the smooth design costs accuracy at the production bulk step. Separately, end-to-end Part S S1, S2 and S11 cannot be met by any option that keeps the 16-step bulk (S7): D_ref fails them at 16 steps and passes at 1,024. That needs a protocol decision too.

**Alternatives** Refine the bulk (breaks S7 and costs about 64×); a regularized or IAS15-class GPU integrator (option F/G); loosen RV1 (needs a new ID and review).

**Limits** CPU f64 prototypes only; GPU-resident costs are modelled. C's Part P ran under concurrent CPU load. Zach chose option 2 on 2026-12-18; its outcome is ADR-029 (EXP-040).

**Revisit** When review chooses among the three options, or a symmetric-fallback D or repaired E passes EXP-037's gates under a new ID.

**Depends on** [ADR-027](#adr-027) · [EXP-037](#exp-037) · [EXP-039](#exp-039)

**Used by** [ADR-029](#adr-029) · [EXP-040](#exp-040)

**Evidence** [encounter-option-c.md](../docs/validation/encounter-option-c.md) · [encounter-options.md](../docs/validation/encounter-options.md)

**Git** `d2dcf69f3e`

### ADR-029

**Symmetric D: reversible fallback works; near-collision robustness and seam scope go to review** · 2026-12-18 · deferred · [record](../decisions/ADR-029.json)

**Decision** ADR-028 option 2 (EXP-040). Replacing D's BS fallback with Gauss–Legendre collocation and time-symmetric subdivision makes the fallback reversible to round-off, and symmetric rejection (DG-R1) or a 1e-3 band (DG-R2) removes the observed seam mismatch: both pass RV1 and every other EXP-037 gate except S8 on point-mass near-collisions (< 1e-3 r_H), which exceed the subdivision cap. With a configured moon radius there were no failures. No production adoption; moon dragging stays disabled. Cost rules it out as built: uniform symmetric subdivision costs about 10⁴ times D on deep passes (278 ms against 5.5 ms for 4,096 simultaneous encounters), and its 1080p frames reach seconds at p99 with 8 or more steps per frame, while D with one batched fallback per frame stays at 2.5 ms p50 and 31 ms p99. Questions for review: (1) whether S8 should include point-mass collisional passes when ADR-026's radius is configured; (2) whether to prototype Sundman-time symmetric subdivision (no cap) or a logged BS step beyond the cap as an irreversible event; (3) whether a residual seam-mismatch rate of order 1e-4 per trigger crossing is acceptable, since a discrete switch between two different maps cannot be exactly reversible. EXP-042 (question 2, Sundman-time option, approved by Zach) terminated at Stage 1: DS recovered all 39 point-mass failures (independently checked against a Kepler split), stayed symmetric (same N and end time both ways in every step) and cut deep-pass cost about 1,000-fold against DG-R2, but failed to converge on one flagged step far from the moon (invalid WH trial on an orbit unbound from the planet, where the moon's passage time is unbounded; T1) and cost 24.6 ms for 4,096 simultaneous encounters against D's 6.3 ms (T2). Both causes are outside the symmetric map itself.

**Why** Supersedes ADR-028's open options with measurements: the fallback asymmetry (D: 1.6e-8) is solved; the switching seam is reduced but not provably removed; the remaining gate failure is a robustness cap on unphysical point-mass passes.

**Alternatives** Accept D as is (ADR-028 option 1); repair E (option 3); a smooth changeover with a symmetric inner integrator.

**Limits** CPU f64 prototypes; post-hoc seam split. The frame budget used a synthetic write-back (records moved, not re-encoded).

**Revisit** At architectural review, with EXP-040 and EXP-042's results.

**Depends on** [ADR-028](#adr-028) · [EXP-040](#exp-040)

**Used by** [ADR-031](#adr-031) · [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-046](#adr-046) · [EXP-042](#exp-042) · [EXP-043](#exp-043)

**Evidence** [encounter-symmetric-d.md](../docs/validation/encounter-symmetric-d.md) · [encounter-symmetric-d-performance.md](../docs/validation/encounter-symmetric-d-performance.md) · [](../research/archive/EXP-040/) · [encounter-sundman.md](../docs/validation/encounter-sundman.md)

**Git** `36116f73e3`

### ADR-030

**Close adaptive reconstruction for the first production milestone** · 2026-12-18 · accepted · [record](../decisions/ADR-030.json)

**Decision** The first production milestone integrates every tracer directly. Adaptive reconstruction (ADR-016, ADR-018) is closed for that milestone and no reconstruction path is to be built into the engine. Periodic-orbit reconstruction with Floquet neighbourhoods is kept as a research candidate for three uses: high-speed time acceleration, sparse scientific outputs, and dissipative rings. MEASURED (CPU f64 prototypes, independent review 001, pre-registered, sealed unseen seeds): the first-order forced/free method keeps every reconstructed tracer within 2.5e-4 to 8000 periods for a static cold ring but still integrates 30% of tracers at moon mass 1e-5, 53% at 3e-5 and 99% at 3e-4. The periodic-orbit method integrates 12.3% at 1e-5 (30.4% for the first-order method on the same labels) with no reconstructed tracer over tolerance to 4,500 periods and one tracer in 200,000 in a different density bin, but it failed its own pre-registered decision rule on all three counts: at 3e-5 three reconstructed tracers exceed tolerance; a live mass edit puts 19 reconstructed tracers over tolerance within 130 periods and 46% of the ring on direct integration by 700; and a warm ring breaks down between eccentricity dispersions of 1e-4 and 3e-4. One reconstruction costs 1.75 microseconds on one CPU thread, 31 second-order integrator steps (first-order method: 1.28 microseconds, 23 steps). Tables are 98 MB per moon mass and take 1.39 s to rebuild on 16 threads. MODELLED, NOT MEASURED (the project's 0.037 ns per GPU tracer-step, the CPU cost ratios above, every reconstructed tracer rebuilt every frame at 60 fps, one million tracers, moon mass 1e-5): the periodic-orbit method costs 409 times direct integration at 0.1 periods per second, 8.4 times at 5, 0.60 at 100 and 0.29 at 417; the first-order method 239 times, 5.1 times, 0.57 and 0.39. No reconstruction code has run on a GPU.

**Why** Reconstruction pays per tracer per frame and stepping pays per tracer per step, so at the rates the first milestone runs at there is nothing to save: direct stepping of a million tracers is modelled at 0.0025 ms per frame at the release minimum. Fewer integrated trajectories (5 to 8 times fewer at 1e-5) did not become less work. The band law is physical: the nonlinear resonance core scales as moon mass to the two-thirds power, and the better model lowered only its coefficient, from 0.0125 to 0.005. Mass edits are a first-challenge requirement and neither method survives one. Two studies with frozen protocols and sealed cases reached the same conclusion, and the second was authorised as the final bounded attempt with closure as the stated consequence of failure.

**Alternatives** Keep ADR-016 and ADR-018 provisional and continue optimising reconstruction (rejected: no further optimisation cycle is authorised and the cost gap is a factor of ten). Adopt region-split or periodic-orbit reconstruction for static cold rings only (rejected: the first challenge includes live mass edits and the release time scale). Budgeted historical replay (ADR-017) remains a superseded reference policy. A second-order normal form or nodes over an eccentricity label could address warm and edited rings; neither was built.

**Limits** CPU f64 only. Planar circular restricted three-body problem, one moon, ring 0.55 to 0.85 of the moon's orbit. Accuracy is against the same fourth-order Wisdom-Holman integrator at checkpoints, not between them. Band constants were tuned on two seeds at moon mass 1e-5 and did not transfer to 3e-5 or 1e-4 through the two-thirds rule. Every GPU figure is a model with one measured input; it omits node refits, probe checks, upsampling of the correction field and table regeneration. The studies are recorded as review evidence under research/reviews/independent-001 with their own frozen protocols and hashes; they were not assigned experiment IDs. The author of the methods wrote the tests. Dissipative rings and sparse outputs were not tested at all.

**Revisit** Reopen only under a new experiment ID whose protocol is committed before any confirmatory run, and only when all three conditions are met on seeds not used for tuning. (1) Measured cost: a reconstruction timed on the target GPU, not modelled, with nodes, probes, correction-field refresh and table lookups included in a matched end-to-end device timing against direct Wisdom-Holman at equal accuracy. At one million tracers and 60 reconstructions per second it must cost at most 3.1 integrator-step equivalents per tracer (0.113 ns at 0.037 ns per step) to match direct integration at 5 periods per second, and at most 10.6 (0.39 ns) to reach one third of direct at 100 periods per second; the CPU prototype measured 31. Table regeneration must be under one second per moon mass or shown to be unnecessary. A use that reconstructs less often than every frame scales these limits by 60 divided by its reconstructions per second and must show how frames between reconstructions are produced. (2) Accuracy across unseen populations: no reconstructed tracer over 2.5e-4 and at most 2% handed over late, at moon masses 1e-5 and 3e-5, over the horizon the use claims (the periodic-orbit method held 4,500 periods at 1e-5), and for the eccentricity dispersion the use needs (the method holds per-tracer phase only below about 1e-4 and the 1%-of-signal gate up to 3e-3). (3) Edit survivability: an unseen live moon-mass edit schedule with no reconstructed tracer over tolerance and a directly integrated fraction that stays within its declared bound, or a use that excludes edits by construction. Candidate uses that may meet these without the interactive clause: time acceleration at or above about 100 periods per second, sparse scientific outputs where only sampled tracers or epochs are reconstructed, and dissipative rings, where damping drives particles onto the tabulated periodic orbits.

**Depends on** [ADR-016](#adr-016) · [ADR-018](#adr-018) · [ASM-008](#asm-008)

**Used by** [ADR-031](#adr-031)

**Evidence** [PROTOCOL.md](../research/reviews/independent-001/region-split/PROTOCOL.md) · [FREEZE.txt](../research/reviews/independent-001/region-split/FREEZE.txt) · [DESIGN.md](../research/reviews/independent-001/region-split/DESIGN.md) · [RESULTS.md](../research/reviews/independent-001/region-split/RESULTS.md) · [PROTOCOL.md](../research/reviews/independent-001/periodic-orbit/PROTOCOL.md) · [FREEZE.txt](../research/reviews/independent-001/periodic-orbit/FREEZE.txt) · [POSTRUN.txt](../research/reviews/independent-001/periodic-orbit/POSTRUN.txt) · [DESIGN.md](../research/reviews/independent-001/periodic-orbit/DESIGN.md) · [RESULTS.md](../research/reviews/independent-001/periodic-orbit/RESULTS.md) · [bench-mu1e-5.txt](../research/reviews/independent-001/periodic-orbit/runs/bench-mu1e-5.txt) · [cost-single-thread.txt](../research/reviews/independent-001/periodic-orbit/runs/cost-single-thread.txt) · [econ-60hz.txt](../research/reviews/independent-001/periodic-orbit/runs/econ-60hz.txt) · [econ-10hz.txt](../research/reviews/independent-001/periodic-orbit/runs/econ-10hz.txt)

**Git** `be2861735d` → `48540410af` → `3cb282f7b3` → `50db68e650` → `691199d206`

### ADR-031

**Prioritize reproducible ring playback before expanding the solver** · 2026-12-18 · provisional · [record](../decisions/ADR-031.json)

**Decision** Build a saved, replayable ring experiment around direct wh_polar at 16 steps per inner orbit. Preserve exact tick and command order and the original advance grouping. Test regrouped runs separately. Keep ADR-024 and ADR-030 in force, ADR-029 deferred and moon dragging disabled. This is a delivery recommendation, with no implementation or release approval.

**Why** The viewer already supports live mass changes. Dispatch boundaries can affect floating-point rounding, the current HUD can reinterpret earlier minima after edits, and the short viewer benchmark does not qualify the longer release workload. Restoring a run and checking independent physical observables gives future numerical methods a common test.

**Alternatives** Seed and commands alone may alter the batch schedule. A full GPU snapshot couples the file to a particular representation. Promoting the corrected 12-step kernel or a hybrid encounter solver first would rely on unqualified regimes.

**Limits** Static review through e6f0413 and existing evidence on the Windows target. No new accuracy, timing, Mac support or cross-device determinism claim. A6 and A8 remain historical failures. The run record is proposed, and edited scenarios need their own validation.

**Revisit** Review after a fresh-process replay and sustained release measurements. Reopen earlier if replay exceeds predeclared error, the demo regularly leaves the solver domain or a required observable fails. Require new evidence before any solver promotion.

**Depends on** [ADR-001](#adr-001) · [ADR-004](#adr-004) · [ADR-005](#adr-005) · [ADR-007](#adr-007) · [ADR-009](#adr-009) · [ADR-010](#adr-010) · [ADR-011](#adr-011) · [ADR-012](#adr-012) · [ADR-013](#adr-013) · [ADR-021](#adr-021) · [ADR-022](#adr-022) · [ADR-024](#adr-024) · [ADR-026](#adr-026) · [ADR-029](#adr-029) · [ADR-030](#adr-030) · [ASM-010](#asm-010) · [EXP-028](#exp-028) · [EXP-029](#exp-029) · [EXP-035](#exp-035) · [EXP-038](#exp-038) · [EXP-040](#exp-040) · [EXP-041](#exp-041) · [EXP-042](#exp-042)

**Used by** [ADR-032](#adr-032) · [ADR-033](#adr-033) · [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-040](#adr-040) · [ADR-042](#adr-042) · [ADR-046](#adr-046) · [EXP-045](#exp-045) · [EXP-047](#exp-047) · [EXP-048](#exp-048)

**Evidence** [architecture-review-001.md](../docs/validation/architecture-review-001.md)

**Git** `e6f0413673`

### ADR-032

**Release configuration: 100k tracers full, 1M tracers limited interactive, on the qualified Windows RTX stack** · 2026-12-19 · superseded · [record](../decisions/ADR-032.json)

**Decision** Apply the pre-registered milestone 3 rule to EXP-044 and EXP-045: release 100,000 massless tracers as the full configuration (accuracy, interactive, seeking and stress all qualified) and 1,000,000 tracers as a limited interactive configuration whose published limits are timeline seeking at about 42 moon periods per second on one-step recordings and a ~0.15 s pause per backward seek. 10,000 qualifies only as limited (seek frames about 45 ms). Claims cover the ten-period smooth case on the RTX 5060 Ti, driver 621.47, Vulkan, at 1080p. Accepted by Zach on 19 December 2026 as proposed, with every qualification boundary and limit below kept; milestone 3 is complete.

**Why** Milestone 3 releases the largest configuration satisfying both the accuracy and the performance gates for its stated use. All three scales passed accuracy and the retained interactive floors with large margins; seeking is an advertised workload with its own pre-justified criteria, which only 100k met.

**Alternatives** Release 1M as full by treating seeking as optional (rejected: weakens a pre-registered rule after results); release only 100k (discards a configuration whose interactive use qualified); re-run seek trials after a fix (rejected: no rescue by re-running).

**Limits** One machine and display; ten moon periods; edited epochs exploratory; A6/A8 long-horizon failures stand; other hardware needs separate qualification. Published limits of the 1M configuration: seek replay about 42 moon periods per wall second on one-step recordings (K2 fails) and a 130–180 ms frame per backward seek (fixture rebuild). 10k is limited only by seek frames of about 45 ms (K1 fails). Instrumentation: the seek-workload upload counter wraps across ring rebuilds and device-wide GPU memory is unreliable; neither affects a verdict.

**Revisit** Deferred engineering work, recorded at acceptance and not started: (1) a fixed per-batch overhead in the seek scheduler; (2) GPU-resident restoration of the starting state for backward seeks; (3) larger replay batches, subject to numerical validation because regrouping changes the last bits; (4) the upload-counter overflow in the qualification harness; (5) reliable per-process GPU memory instrumentation. Any of (1)–(3) changes seek behaviour and needs a new pre-registered protocol and a re-qualification of the seek workload before this decision changes. Also revisit on any kernel, viewer or driver change, or before any longer-duration or cross-hardware claim.

**Depends on** [ADR-031](#adr-031) · [EXP-044](#exp-044) · [EXP-045](#exp-045) · [EXP-014](#exp-014) · [EXP-035](#exp-035)

**Used by** [ADR-033](#adr-033) · [EXP-047](#exp-047)

**Evidence** [release-qualification.md](../docs/validation/release-qualification.md) · [release-qualification-protocol.md](../docs/validation/release-qualification-protocol.md)

**Git** `e10a02c9cf`

### ADR-033

**Release configuration after Milestone 4A: A′+A+B+D+F seek path, full release at 10k, 100k and 1M tracers on the qualified Windows RTX stack** · 2026-12-20 · accepted · [record](../decisions/ADR-033.json)

**Decision** Apply EXP-047's pre-registered decision table to its Stage 2 confirmation. The frozen release candidate A′+A+B+D+F (A′ shared ephemeris window, A dispatch cap, B GPU tick-0 restore, D no intermediate drawable writes, F fused replay) is fully qualified for Milestone 4A at 10,000, 100,000 and 1,000,000 massless tracers. Every Milestone 3 gate passes at every scale, as do the exact A0 accuracy reproduction, V1–V8 (18/18 runs, 5,040 captures, 0 mismatches), O1–O6 and the new seek workloads seek-long, seek-cold and seek-compare2. All three scales therefore become full-release configurations, superseding ADR-032's configuration (100k full, 1M limited interactive, 10k limited). ADR-032's text is preserved. A′+A+B+D+F becomes the viewer's default seek path, and `--seek-candidates incumbent` keeps the Milestone 3 path for regression testing. Claims cover the ten-period smooth case on the RTX 5060 Ti, driver 621.47, Vulkan, 1080p at 360 Hz. Proposed by the EXP-047 protocol (9fb02ea), independently reviewed by Codex, and accepted by Zach on 20 December 2026 with every measured result, limit and deviation below kept.

**Why** Milestone 3 left two published seek limits: 10k seek frames near 45 ms (K1) and 1M seek replay near 42 moon periods per second with a 130–180 ms frame per backward seek (K2). EXP-047 changed only how recorded batches are scheduled, dispatched and restored during seeks. Recorded boundaries, the record format, the frozen live kernel and every accuracy threshold are unchanged, and each candidate was bitwise-verified against the incumbent before any timing. Under the unchanged Milestone 3 release rule and the registered 4A decision table, measured on the archived Milestone 3 records and on blind confirmation records generated after the F1 freeze, the candidate passes everywhere. The same-day incumbent control reproduces both Milestone 3 failures on both record sets. Measured at confirmation (worst trial of five per cell): 1M seek-family seek-frame p95 (historical estimator H) 26.5–28.9 ms against a 33.3 ms limit; slowest median seek rate 149 periods/s (seek-compare2, two twins) and 422–436/s elsewhere, against 60/s; worst 1M backward-seek frame (aligned estimator G) 16.5 ms; 10k seek p95 3.2 ms; no seek-set frame over 100 ms; 0 landing mismatches and 0 steps after a cancel; O6 upload bytes equal the analytic model exactly in 180/180 trials; normal interactive p95 at most 3.26 ms; stress300 at 1M p95 5.16 ms. Incumbent control: 10k K1 fails in 3/3 on each set (p95 up to 44.4 ms), 1M K2 fails in 3/3 (about 45 periods/s).

**Alternatives** Keep ADR-032 (100k full, 1M limited) and ship 4A as an option (rejected: the registered table qualifies all three scales, and the incumbent stays reachable by flag). Ship A′+A+B+D without F (the Amendment 2 control; it passed in development at 65 periods/s at 1M, a 5/s margin, and it was not the frozen candidate). Include C, verified keyframes (rejected in Stage 1: its rule-1 metric was not evaluable; not shipped, O5 reports why). Larger recorded batches (ADR-032 item 3; excluded, because regrouping changes bits and records). Fix the incumbent 2^32 wrap first (kept separate as EXP-048; no workload reaches it).

**Limits** One machine and display: RTX 5060 Ti, driver 621.47, Ryzen 7 9700X, Windows 11, Vulkan, 1920×1080 AutoVsync at 360 Hz. Other hardware and refresh rates need separate qualification. Ten-period smooth case; edited epochs exploratory; A6/A8 long-horizon failures stand. EXP-044 accuracy is not re-measured but transfers through the bitwise gates and an exact A0 reproduction. Workload content: execution was independent, but the workload content largely was not. The confirmation records share the fixture, seed and scripted edit schedule with the development records (all 100 edit values identical, 92–96 of 100 on the same tick), and the archived Milestone 3 records at 100k and 1M are exact prefixes of the confirmation records. No generalization to other fixtures, seeds, edit schedules, tracer distributions or user-driven timelines is claimed. Margins: the 1M seek-family p95 is 4–7 ms below the 33.3 ms limit. A has no effect in the shipped configuration, because F's step budget governs; it ships switched on as frozen. The prediction that only F could clear 1M K2 failed: the A′+A+B+D control reached 65/s in development. The incumbent 2^32 wrap defect (EXP-048) is unfixed; no shipped workload reaches it. Deviations, all preserved: (1) the Stage 1 and Amendment 2 development timing ran without an effective GPU-idle gate (masked nvidia-smi exit 255; no development decision used the gate); the corrected gate ran for every confirmation trial. (2) D-S2-1: the pinned Stage 2 runner failed before any trial (absolute -OutDir; pwsh module path inherited by Windows PowerShell children). Untracked orchestration with the pinned arguments completed it, and two further stops outside any trial (Git's tar; a missing variable) were resumed. No frozen file changed. The defects are fixed in tracked code after confirmation (8c9e745), with regression tests. (3) Environment: pwsh 7.7.1 top level; every trial ran in Windows PowerShell 5.1.

**Revisit** On any kernel, seek-scheduler, viewer or driver change; before any cross-hardware, other-refresh-rate or longer-duration claim; before claiming seek performance for other fixtures, seeds or edit schedules (that needs a new registered protocol with content-independent records); when EXP-048 fixes the 2^32 wrap (re-run V1–V8 and the seek workloads); and if a future default change would remove the incumbent override used for regression testing.

**Depends on** [ADR-032](#adr-032) · [ADR-031](#adr-031) · [EXP-047](#exp-047) · [EXP-044](#exp-044) · [EXP-045](#exp-045)

**Used by** [ADR-035](#adr-035) · [ADR-041](#adr-041) · [EXP-050](#exp-050)

**Evidence** [seek-performance-stage2.md](../docs/validation/seek-performance-stage2.md) · [seek-performance-protocol.md](../docs/validation/seek-performance-protocol.md) · [seek-performance-freeze.md](../docs/validation/seek-performance-freeze.md) · [seek-default-promotion.md](../docs/validation/seek-default-promotion.md) · [](../research/archive/seek-default/)

**Git** `ace3e54386` → `a250bf4f1b` → `1093189379` → `8c9e7450b3` → `07b60d0df3`

### ADR-035

**Guarded session limit before 2^32-1 (W-H): mitigate EXP-048 by an explicit, recoverable refusal** · 2026-12-20 · accepted · [record](../decisions/ADR-035.json)

**Decision** No session runs past tick L = 2^32-2. A request that would pass it is refused whole, before any recording, state change or GPU work, with a non-halting error that leaves the run usable. The viewer stops at exactly L and shows a persistent, wrapped notification outside every panel, naming the actions that session has. The ring and the research paths check the same limit as defence in depth. This mitigates EXP-048 and does not resolve it: the shipped kernels are unchanged and keep both defects (a dispatch ending at a multiple of 2^32 executes no steps; the first-encounter word collides with its sentinel at 2^32-1), but no guarded path can reach them. Reviewed and approved by Codex on 20 December 2026, with both EXP-050 verdicts and every deviation kept: run 1 failed on the visibility of the limit message, and corrective addendum 1 passed.

**Why** The defect fails silently: steps go missing and a diagnostic becomes ambiguous. A refusal removes that risk without touching physics or cost. EXP-050 showed the shipped kernels byte-identical to c29f913 in source and compiled form, ordinary results unchanged (B1-B4), refusal before mutation at the real L, recovery end to end at a reduced limit, and P1 ratios of 0.993-1.000. No record, workload or release claim comes near the limit: about 1.1e8 moon periods, or 4.2 days at 300 periods/s.

**Alternatives** EXP-049's corrected kernels were correct but over the P1 cost ceiling (1.0202 at 10k fused) and were not adopted. Epoch-specialized execution (shipped kernels up to L, corrected kernels beyond it, chosen on the host) was judged feasible and is the preferred route to resolving EXP-048 if longer sessions are needed. Both are on the unmerged branch claude/exp-049-wrap-fix (results 1419131, feasibility assessment aa9bc9e). Leaving the defect documented but unguarded was rejected.

**Limits** Mitigation only. One GPU, driver and CubeCL version. The real L was reached by ring placement and a counting backend, and the viewer's behaviour was shown at a reduced limit through the same guard code; no run took 2^32 steps. The record-format limit MAX_EVENTS (2^24 events) is separate and unchanged, and on the qualified hardware at 360 Hz a recording reaches it first. Frame cost with the notification showing was not measured by P2. Known cosmetic issue, recorded as future UI polish in docs/RING-MILESTONES.md: at 1280x720 the notification covers part of a resonance label in the 3D scene.

**Revisit** When a feature, workload or record needs a session beyond L; when a shipped rate or mode can reach L within 24 h of wall time; when a real session hits the limit; when a ring-kernel change already requires seek requalification; or when a CubeCL or driver change makes a persistent pipeline cache or compile-time shader identity cheap to establish (EXP-050 protocol, section 7).

**Depends on** [EXP-048](#exp-048) · [EXP-050](#exp-050) · [ADR-009](#adr-009) · [ADR-033](#adr-033)

**Used by** [ADR-036](#adr-036) · [ADR-039](#adr-039)

**Evidence** [phase-wrap-guard-protocol.md](../docs/validation/phase-wrap-guard-protocol.md) · [phase-wrap-guard-deviations.md](../docs/validation/phase-wrap-guard-deviations.md) · [phase-wrap-guard-results.md](../docs/validation/phase-wrap-guard-results.md) · [phase-wrap-guard-addendum-1.md](../docs/validation/phase-wrap-guard-addendum-1.md) · [phase-wrap-guard-addendum-1-deviations.md](../docs/validation/phase-wrap-guard-addendum-1-deviations.md) · [phase-wrap-guard-addendum-1-results.md](../docs/validation/phase-wrap-guard-addendum-1-results.md) · [phase-wrap-guard-adr-035-draft.md](../docs/validation/phase-wrap-guard-adr-035-draft.md) · [check.json](../research/archive/EXP-050/run1/check.json) · [check.json](../research/archive/EXP-050/run2-addendum1/check.json) · [phase-wrap-defect.md](../docs/validation/phase-wrap-defect.md)

**Git** `5c70e0f517` → `f246f06674` → `452c78f494` → `3c6a957402` → `e00141edb5` → `fbd6c1a902`

### ADR-036

**Match research process to what the result is used for** · 2026-12-21 · accepted · [record](../decisions/ADR-036.json)

**Decision** Three tiers. Fixes need a test and a commit. Exploration needs a one-page note. Preregistration, sealing and independent reading are kept for public accuracy claims and default-solver changes. New gates need a stated reason, a close band fixed in advance and an allowed number of failing cases. A question gets three Tier 3 studies before Zach decides whether to continue. Zach agreed the direction on 21 December 2026; Claude wrote the rules.

**Why** Small fixes and solver studies were getting similar process. A UI notification went through a registered addendum. A correct fix was not adopted at a 1.0202 cost ratio against a 1.02 ceiling (ADR-035). A more accurate kernel stayed opt-in partly because the CPU reference failed its own clause, alongside its 1.34 times cost (ADR-024). Some bounds were inherited without a derivation.

**Alternatives** Keep one process for everything, which spends the most effort where the least is at stake. Drop preregistration, which would weaken the claims that matter most.

**Limits** Applies to studies registered after this record. Studies already registered finish under their own protocols, and no earlier verdict or default changes. The tool does not enforce tiers.

**Revisit** If a Tier 1 or Tier 2 result reaches a public claim or the default solver without confirmation, if close results are routinely treated as passes, or after ten Tier 3 studies.

**Depends on** [ADR-023](#adr-023) · [ADR-024](#adr-024) · [ADR-035](#adr-035)

**Used by** [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-042](#adr-042) · [ADR-046](#adr-046) · [EXP-055](#exp-055)

### ADR-037

**Allow moon dragging as a labelled exploratory mode** · 2026-12-21 · superseded · [record](../decisions/ADR-037.json)

**Decision** The moon can be dragged to a new circular orbit (radius 0.45 to 1.0) in a recorded live run. From the first move on, a tracer that comes within 3 Hill radii of the moon is removed for the rest of the run. The screen says the run is exploratory and how many tracers were removed. Moves are recorded and replay exactly. wh_polar, the default solver and runs without a move are unchanged. Zach approved the design (docs/MOON-DRAG.md) on 21 December 2026; Claude wrote and built it.

**Why** Dragging was to stay off until an encounter solver passed, and none has. In the Tier 2 note, the typical error outside 3 Hill radii was under 0.1% of the real change in orbit size over 20 starting-moon periods, while inside 1 Hill radius the answer was meaningless. Removing close tracers keeps the unresolved part off the screen instead of drawing it as if it were right.

**Alternatives** Wait for a solver, which has no date. Draw close tracers unresolved, which shows wrong motion as if it were real. Only flag them, which is easy to miss. Allow throwing or eccentric orbits, left for a later version.

**Limits** No accuracy claim. Real tracers would scatter, so the cleared lane is emptier than reality and is not a prediction of a gap. The requirement that a solver passes stays for any unlabelled version. The evidence covers circular moons, a few masses and radii, and 20 starting-moon periods. Run files with a move are format 2, which older builds refuse.

**Revisit** If people read the cleared lane as a prediction, or once an encounter solver passes.

**Depends on** [ADR-014](#adr-014) · [ADR-029](#adr-029) · [ADR-031](#adr-031) · [ADR-036](#adr-036)

**Used by** [ADR-038](#adr-038) · [ADR-039](#adr-039) · [ADR-040](#adr-040)

**Evidence** [moon-in-ring.md](../research/notes/moon-in-ring.md) · [moon-in-ring.py](../research/notes/moon-in-ring.py)

### ADR-038

**Allow throwing the moon, and mark close tracers instead of removing them** · 2026-12-21 · accepted · [record](../decisions/ADR-038.json)

**Decision** In a recorded live run the moon can be dragged to a circular orbit or let go while moving, which throws it onto an eccentric one. Throws are forward only, with eccentricity up to 0.3, pericentre at least 0.45 and release radius 0.45 to 1.0; a harder flick is scaled back until it fits. From the first move on, a tracer that comes within 3 Hill radii of the moon stays in the ring and is tinted for the rest of the run. This replaces the removal rule of ADR-037, for dragging too. Marked tracers whose orbit fails or escapes are no longer drawn and are counted as lost. The screen says the run is exploratory, what share of the ring has passed close, and that those paths are not reliable. New run files with a move are format 3. Format 2 files keep the removal rule and replay as before. wh_polar, the default solver and runs without a move are unchanged. Zach approved the design (docs/MOON-THROW.md) on 21 December 2026; Claude wrote and built it.

**Why** In the Tier 2 note, removal deleted tracers that really stay: 87% of the removed ones for a circular drag and 98% for a throw. The ring's density was off by 59 to 87% in its worst radial bin with removal and by 2 to 10.5% without it. The orbit limits come from the same note: at normal mass the error outside 3 Hill radii stayed near 4% of the moon's real effect up to eccentricity 0.3, was 10% at 0.35, and was over 30 times the real effect for backward orbits.

**Alternatives** Keep removing close tracers, which was at least seven times worse in density in all six setups. Keep them without a tint, which hides which paths are unreliable. Refuse a flick outside the limits instead of scaling it back, which would make some throws do nothing. Wait for an encounter solver, which has no date.

**Limits** Correction, 22 December 2026: the reference behind these numbers had the same fault as the engine. research/notes/heavy-moon.md finds up to 8% of the ring falsely lost in 20 periods, more in longer runs, and density errors up to 40% in the worst radial bin. The 2 to 10.5% in the rationale comes from the faulty reference too. As first written: No accuracy claim. Close passes are not resolved: scattering is about a third too weak, and with a moon of 1e-4 or more the number of tracers leaving the ring is off by about 3 percentage points over 20 starting-moon periods. Keeping close tracers missed at least one pass level of the note in four of six setups. Only radial density was compared, for one throw per run, up to 100 starting-moon periods. The requirement that a solver passes stays for any unlabelled version. Builds from before this decision refuse format 3.

**Revisit** If people read the tinted paths as predictions, or once an encounter solver passes.

**Depends on** [ADR-014](#adr-014) · [ADR-029](#adr-029) · [ADR-031](#adr-031) · [ADR-036](#adr-036) · [ADR-037](#adr-037)

**Used by** [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-046](#adr-046) · [ADR-053](#adr-053) · [EXP-055](#exp-055)

**Evidence** [moon-throw.md](../research/notes/moon-throw.md) · [moon-throw.py](../research/notes/moon-throw.py)

### ADR-039

**Run rings above 1 million tracers with a compact kernel that draws light into the image** · 2026-12-21 · accepted · [record](../decisions/ADR-039.json)

**Decision** Rings above 1,000,000 tracers are split into pieces of 8 million and stepped by a second kernel with the same arithmetic as wh_polar. It packs the warning counters into 4 bytes, uses 48 instead of 108 bytes per tracer, and adds each tracer to the image as light in the same pass instead of drawing a sprite. Run files may hold up to 134,217,728 tracers. Above 1 million the viewer limits physics work per frame, so simulated time slows down under load, and side-by-side comparison and sprite size are off. A ring that does not fit in GPU memory is refused with a smaller suggested count. At 1 million and below nothing changes, and wh_polar and the default solver are untouched. Zach approved the design (docs/SCALE-PUSH.md) on 21 December 2026; Claude wrote and built it.

**Why** The ceiling test found that moving data, not physics, sets the frame time: with wh_polar, 0 and 4 steps cost the same. The compact kernel moves less than half as much and took 9 to 13 ms at 50M where the old way took 71. At 10M it equals wh_polar bit for bit through a drag, a throw and a mass edit, including marks and losses. A 50M run with a throw replays to the same state in a fresh process and after seeking back. In the viewer 50M averages 11.8 to 14.4 ms per frame and 100M averages 23 to 25 ms at 1 period/s.

**Alternatives** Only split today's kernel and sprites into pieces, about 71 ms at 50M. Keep wh_polar and add a separate light pass, about 28 ms at 50M. Replace wh_polar at every size, which would reopen its accuracy qualification for no gain at 1M.

**Limits** No accuracy claim above 1 million tracers. The frame-time check failed at 50M: one of three trials at 5 periods/s had a p95 of 16.9 ms against 16.7, so 25M is the largest size that passed every trial. Trials of one size differed by up to 35% for an unknown reason. One GPU and driver. Total solver iterations and the first warned step are not kept per tracer. Seeking back at 50M takes about 13 seconds per 100 moon periods. Builds from before this decision refuse files above 16,777,216 tracers.

**Revisit** If the compact kernel ever differs from wh_polar by one bit, if another GPU maker's hardware behaves differently, or if a later change makes 50M pass every frame-time trial.

**Depends on** [ADR-014](#adr-014) · [ADR-035](#adr-035) · [ADR-036](#adr-036) · [ADR-037](#adr-037) · [ADR-038](#adr-038)

**Used by** [ADR-040](#adr-040) · [ADR-041](#adr-041) · [ADR-043](#adr-043) · [ADR-044](#adr-044) · [ADR-045](#adr-045)

**Evidence** [scale-ceiling.md](../research/notes/scale-ceiling.md) · [scale_ceiling.rs](../crates/cosmos-viewer/examples/scale_ceiling.rs)

### ADR-040

**Up to eight moons that pull on each other and merge on contact** · 2026-12-21 · accepted · [record](../decisions/ADR-040.json)

**Decision** A run can hold up to eight moons. They pull on each other, moved in f64 on the CPU by an adaptive Störmer rule with Bulirsch-Stoer extrapolation. Moons merge when the discs they are drawn as touch, keeping mass and momentum; a moon whose disc touches the planet's, or that escapes, is removed. A flash, a shock ring and debris mark the place; they are decoration and a function of the impact and the simulated time. A second GPU kernel, wh_moons, steps the tracers with the compact kernel's arithmetic and a loop over the moons. A tracer within 3 Hill radii of any moon is marked, as in ADR-038. Runs that ever have a second moon use run-file format 4; formats 1 to 3 and one-moon runs stay as they are. wh_polar and the default solver are unchanged. The Cassini Division and shepherd presets are left out until tracers can collide. Zach approved the design (docs/SEVERAL-MOONS.md) on 21 December 2026; Claude wrote and built it. Changed the same day, after Zach played with it and approved the change: until then moons merged at the radius they would have if as dense as the planet, a quarter of the drawn one.

**Why** Leaving out the pull between moons puts them 2% of their orbit out of place in 100 periods and gets shared orbits wrong. The mover stays within 3e-10 of REBOUND over 100 periods and handles close passes. Outside 3 Hill radii the tracers' error was at most 0.5% of the real effect with one to eight moons. With one moon the new kernel gives the shipped kernel's state bit for bit. Each extra moon adds about a fifth to a quarter of a physics step, and little to a 50M frame at one step per frame. Contact at the drawn size: at the physical size (0.0056 against a drawn 0.022) moons slid through each other before merging, which looked wrong, above all in slow motion. The price is that two moons touch at over three times their joint Hill radius, so close slingshots become mergers. None of the four presets has a contact in 300 periods.

**Alternatives** Moons that ignore each other: simpler, but visibly wrong. Move the moons with the tracers' own method: fails in close passes. Move them on the GPU in f32: close passes amplify rounding, so replays would depend on the driver. Bounce or break up moons on contact: needs physics and choices we cannot check. Two moons only: cheaper, and less to play with. Contact at the physical radius: the first rule, checked against REBOUND's mergers, but not what is seen. Draw moons at their physical size: too small to see or grab.

**Limits** No accuracy claim. Tracers were checked for 20 periods, one seed. Same moon bits on another machine are expected, not tested. One GPU. The mover was tuned after it missed its first check by 10%. A Cassini Division or shepherded ring comes out wrong, because tracers do not collide. The size at which moons merge is chosen for looks, so when and how often they collide says nothing about real moons.

**Revisit** If people read the marked paths as predictions, or if collisions between tracers are built, which would open the presets left out here.

**Depends on** [ADR-031](#adr-031) · [ADR-036](#adr-036) · [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-039](#adr-039)

**Used by** [ADR-041](#adr-041) · [ADR-043](#adr-043) · [ADR-044](#adr-044) · [ADR-046](#adr-046) · [ADR-053](#adr-053) · [EXP-055](#exp-055)

**Evidence** [several-moons.md](../research/notes/several-moons.md) · [several-moons.py](../research/notes/several-moons.py) · [several-moons-checks.md](../research/notes/several-moons-checks.md) · [several-moons-contact.md](../research/notes/several-moons-contact.md) · [one_moon.rs](../crates/cosmos-gpu/examples/one_moon.rs) · [several_moons.rs](../crates/cosmos-reference/examples/several_moons.rs) · [moon_cost.rs](../crates/cosmos-gpu/examples/moon_cost.rs)

### ADR-041

**Go back in a live run by replaying its own record** · 2026-12-22 · accepted · [record](../decisions/ADR-041.json)

**Decision** The timeline works in a live run too. To go back, the run stops recording, restores a copy of its start that the GPU keeps, and replays its own record to the chosen step, as a saved file does. Until the player plays on or changes a moon the whole record is kept, so going ahead again loses nothing. Then the recorder is cut to that step and records on. The run file has no trace of what was dropped, and its format is unchanged. A refused change drops nothing. Changed on 23 December 2026, for version 0.3.0: playing on no longer cuts the record. The run shows again what happened, by the same replay, and records on from its old end; only a change of a moon cuts it, or of whether moons are solid, before the first throw. If that comes in the middle of a recorded batch, seen slower than it was, the new record first gets the steps already shown, so nothing jumps back. Zach's lead session asked for it on 22 December 2026; Claude designed and wrote it.

**Why** Nothing new has to be proved: seeking in a saved run was already checked bit for bit (EXP-047, ADR-033, ADR-039, ADR-040), and going back uses the same code. Tests go back to several steps, forward again and on from there, at 20,001, 1 million and 2.5 million tracers with one moon and with two that merge, and get the same words and the same file as a run that never went back. For the change of 23 December: a newcomer pressed Space after going back and lost the throw they wanted to see again. A test compares every step of such a replay with the first time, bit for bit, at 4,096 and 1,000,005 tracers, with throws, a push, a merger, a new mass, and moons added and removed.

**Alternatives** Copies of the state every few seconds: instant, but 1.2 GB each at 50 million tracers, and each needs its own bookkeeping when the run goes on from before it. Building the ring again instead of keeping a copy of its start: no extra memory, but seconds of waiting and about 2.6 GB of ordinary memory for a moment, which can fail in the middle of a run. Playing on cuts the record, as at first: whoever wants to watch a throw again loses it. Marking dropped parts in the file: a new format for something nobody asked to keep.

**Limits** Going back replays from the start, so it takes as long as the run is old. Measured at 50 million tracers on one RTX 5060 Ti: about 670 steps a second, or 1.7 s for each minute played at the starting speed and 13.4 s for 9,000 steps; it shows progress and Esc stops it. The copy takes 1.14 GB there and 84 MB at 1 million; large rings always had to leave room for it before they start, so going back never asks for more. A change can be undone only by going to the step before it.

**Revisit** If players of large rings wait too long: a second copy, made just before the last change of a moon, would make throwing it again instant for another 1.2 GB. Also when tracers start to collide and the state is no longer a function of the record alone.

**Depends on** [ADR-033](#adr-033) · [ADR-039](#adr-039) · [ADR-040](#adr-040)

**Evidence** [rewind-results.txt](../research/notes/rewind-results.txt)

### ADR-042

**A separate ring patch where particles collide and attract** · 2026-12-21 · accepted · [record](../decisions/ADR-042.json)

**Decision** The ring patch is a mode of its own: a small square of ring that orbits with the planet (a shearing sheet), with edges that wrap and slide. Particles are hard spheres of one size that keep a fixed share of their speed in a bounce. All contacts of a step are resolved at once, at 500 steps per orbit, and neighbours come from a flat grid sorted every step in a fixed order. Gravity is a direct sum over all pairs first, and a mesh with near pairs added by hand later. It has its own kernels in patch.rs. wh_polar, the big ring's kernels and the default solver are unchanged. Zach approved the design (docs/RING-PATCH.md) on 21 December 2026; Claude wrote and built it.

**Why** Every ring simulation opened for the design uses this frame, and motion between collisions has an exact formula, so long steps are safe. Without gravity the GPU is within 0.1% of the CPU model and 3.5% of the published dispersion and viscosity, repeats bit for bit, and steps 1 million particles in under 1 ms. With gravity, the same wakes form as in the CPU model (four seeds each, every measure inside its limit), their angles are within 5 degrees of the published ones, and 65,000 particles fit in 12 ms. Gravity is about 99% of that step, so sorting and contacts are not what limits the size. Files that are still changing are not sealed: the design (docs/RING-PATCH.md), the notes research/notes/ring-patch.md and ring-patch-gravity.md, the CPU model research/notes/ring-patch.rs, and crates/cosmos-gpu/src/patch.rs with its tests and example, all as of commit 81e4ed6bfa57916a84323055a3d63ca0441d11f5. The gravity results in the note were added right after it.

**Alternatives** Collisions in the big ring: its 50 million particles ignore each other and have no size or mass, so this would be a different and much slower simulation. Springs instead of hard spheres: needed 8,000 steps per orbit; 2,000 failed. One contact at a time, as published codes do: hard on a GPU, and agrees within about 1% at 500 steps. Splitting a push between a particle's contacts: dense patches came out up to 81% too cold. 200 steps per orbit: about 10% low in viscosity, fine for a fast mode. A tree for gravity: harder on a GPU, with little gain in a thin, evenly filled patch. The mesh first: more particles, but no simple sum on the GPU to check it against.

**Limits** No accuracy claim. The published wake spacing does not pass by the rule set for it, on the GPU or in the four CPU seeds. The pull misses its rounding limit for a few particles with a partner exactly half a patch away, where rounding picks one of two equal images. Without a push, resting particles in wakes can sink almost fully into each other. One card and driver, 20 orbits, one particle size, no friction or spin. The GPU copies the CPU model's formulas, so their agreement is not independent evidence.

**Revisit** If the wake tests fail at 500 steps, all-at-once contacts drift from one-at-a-time in dense clumps, or sorting takes more than half the frame. For gravity: when more than about 60,000 particles are wanted at 60 fps, move to the mesh.

**Depends on** [ADR-006](#adr-006) · [ADR-019](#adr-019) · [ADR-031](#adr-031) · [ADR-036](#adr-036)

**Used by** [ADR-047](#adr-047) · [ADR-050](#adr-050)

**Evidence** [ring-patch-gpu.md](../research/notes/ring-patch-gpu.md) · [ring-patch-gpu-results.txt](../research/notes/ring-patch-gpu-results.txt) · [ring-patch-gravity-results.txt](../research/notes/ring-patch-gravity-results.txt) · [ring-patch-gravity-wakes.txt](../research/notes/ring-patch-gravity-wakes.txt)

### ADR-043

**Solid moons: ring particles splash off a moon by a simple rule** · 2026-12-22 · provisional · [record](../decisions/ADR-043.json)

**Decision** A ring particle whose way through a step meets a moon's drawn disc leaves from that point with 20 to 60% of the speed it came with, scattered around the surface's normal. The chance comes from the particle's number and the step, so a run repeats. A copy of the several-moons kernel (crates/cosmos-gpu/src/solid.rs) does this in the big ring, 1 million to 50 million particles, with one more word per particle for the tilt of its new orbit, so that a splash rises out of the ring's plane. Drawing works out the coming step and stops it on the way, so that slow motion shows each particle meet the moon and leave it. Splashed particles are drawn ten times brighter. The run goes into slow motion by itself the first two times a thrown moon crosses the ring, also after going back to before that. It is method 4 of run-file format 5, one of the ways a run can step its particles once a moon has been thrown, next to steps about the moon (ADR-046), and can be chosen until then. Runs without it, wh_polar and the default solver are unchanged. Zach tried it on 22 December 2026 and wants it on by default: it is on for whoever starts the program without options, and a switch turns it off. Until a moon is moved or added it changes nothing, not even a bit. Programs started with options, benchmarks and tests begin without it. Files from the previews of 22 December 2026, method 2 in format 4, are refused by name. Since 23 December 2026 a frame takes no more of these steps than of those about the moons (ADR-046), and no dispatch or submission more than 100 million tracer-steps: a longer batch comes in pieces, which end with the bits of the whole.

**Why** Zach asked for rings that explode when a moon goes into them. In reality a moon thrown through a ring sweeps a lane clean, because the ice hits it at kilometres per second. The kernel already finds how near each particle comes to each moon within a step, so contact costs little. A step is short enough: with steps of a quarter the length as many particles are hit. On the GPU the hits and the momentum they give agree with an f64 version within 0.4%. At 1 million particles the frame time does not change. At 50 million one thrown solid moon adds about 0.5 ms, on packed orbits (1 ms before). The brightness is there because the splash was otherwise too faint to see.

**Alternatives** A bounce like a billiard ball: keeps too much speed and leaves in one direction. Removing what is hit: a lane without an explosion. Full 3D positions for every particle: twice the memory for the one percent that is hit. Contacts between particles across the big ring: about 40 ms a step at 50 million particles. The splash as decoration only: the particles would then go on through the moon.

**Limits** No accuracy claim. The splash rule is invented and decides what the explosion looks like. Every particle stays one particle; real ice breaks and turns to vapour. Splashed particles fly through the ring and each other, where in a dense ring they would soon hit something. Solid moons take no steps about the moon (ADR-046): what comes so near that it would need one has hit the disc first, and what a moon is set down on feels the pull of a ball and not of a point (research/notes/solid-and-near-moon.md). That holds where the disc is wider than the moon's Hill radius. It is so across the ring for every mass a player can set; for one moon thrown farther out no error was measured. Three or more of the heaviest moons merged outgrow their disc and spray far too much or too little, and the screen says so (research/notes/solid-moons-far.md). The moon is not slowed down, moons are drawn and touched at about four times their natural size, and throws stay in the ring's plane. A moon's pull out of the plane of a splashed particle's orbit is left out. The brightness is chosen by eye.

**Revisit** If the splash should look different: the four numbers of the rule in crates/cosmos-reference/src/splash.rs set the look. Also when debris is to hit the ring, throws leave the plane, or discs get smaller than the Hill radius: then solid moons need steps about the moon too. If a graphics card takes more than a second for 100 million tracer-steps. If ADR-046 is dropped, this goes back to a method of its own in format 4.

**Depends on** [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-046](#adr-046)

**Evidence** [solid-moons.md](../research/notes/solid-moons.md) · [solid-moons-packed.md](../research/notes/solid-moons-packed.md) · [solid-moons-fault.md](../research/notes/solid-moons-fault.md) · [solid-moons-draw.md](../research/notes/solid-moons-draw.md) · [solid-moons-far.md](../research/notes/solid-moons-far.md) · [solid-and-near-moon.md](../research/notes/solid-and-near-moon.md) · [solid-moons-slow-cards.md](../research/notes/solid-moons-slow-cards.md)

### ADR-044

**Pack large rings' orbits and hand long work to the GPU in short submissions** · 2026-12-22 · accepted · [record](../decisions/ADR-044.json)

**Decision** Rings above 1,000,000 tracers keep each orbit's constants in 10 bytes instead of 24, or 34 instead of 48 bytes per tracer in all. The kernels rebuild the constants from an integer table and a measured correction, bit for bit; a ring that does not fit keeps the plain form. The compact kernel and the kernel of several moons run without CubeCL's bounds checks, leave the solver's loop with a break, and write warnings and closest approach only when they change. Work above about 1 billion tracer-steps is submitted in pieces, so that no submission comes near the two seconds after which Windows resets a graphics driver. Results, run files, wh_polar and the default solver are unchanged. Zach asked for the optimization on 22 December 2026, on the condition that results stay the same; Claude wrote and tested it.

**Why** At one step per frame a large ring's time goes to moving data: about 50 bytes per tracer and step. One step plus drawing at 50M went from 9.5 to 6.7 ms and 12 steps from 24.6 to 15.4 ms, with the same sums of pictures, states and warnings at 1M and 50M, and the same digest of a 50M run with a throw as before. A batch of 2,000 steps at 50M took about 2.4 s in one submission, and the test that did this reset the driver in three runs; with short submissions it passed three times in a row.

**Alternatives** Keep the bounds checks: about a quarter slower with many steps per frame. The old solver loop without checks, or unrolling it: faster, but other bits, because the driver then rounds some sums differently. Light counters packed into bytes: slower. State in 8 instead of 16 bytes: at best 1.5 times faster, but it changes results and needs the accuracy checks.

**Limits** One GPU and driver. Without bounds checks a mistake in a kernel would read or write past a buffer, so the sizes passed to them must stay right. That the long submission caused the resets fits all that was seen but was not proven separately. On much slower cards a single dispatch of a long batch could still take too long.

**Revisit** If a large ring ever differs from wh_polar by one bit, if the driver resets again, if another GPU maker's hardware behaves differently, or when tracers start to collide and need another order in memory.

**Depends on** [ADR-039](#adr-039) · [ADR-040](#adr-040)

**Used by** [ADR-045](#adr-045) · [ADR-046](#adr-046)

**Evidence** [large-ring-speed-results.txt](../research/notes/large-ring-speed-results.txt) · [speed.rs](../crates/cosmos-gpu/examples/speed.rs)

### ADR-045

**Make large rings on threads beside the running one** · 2026-12-22 · accepted · [record](../decisions/ADR-045.json)

**Decision** Rings above 1,000,000 tracers are made in blocks by several threads and sent to the GPU block by block, while the window goes on with the ring it has. The result is the same to the last bit, run-file hash included. The driver's memory budget decides whether both rings fit; if not, a ring of 1 million stands in for the old one until the new one is ready. The kernels of large rings are compiled on a second device first, so that the driver has them ready when the window needs them. Loading can be cancelled, and picking another size stops the one on its way. Rings up to 1 million, benchmarks and the comparison view load as before. The lead session asked for this on 22 December 2026 on Zach's behalf; Claude wrote and tested it.

**Why** The window stopped for about 9 seconds at 50 million and 18 at 100 million, which is the first thing a new player meets after picking a larger ring. The time went to one thread: making the tracers, hashing them, working out orbits, packing and copying. Now 50 million are there after 1.2 to 1.4 seconds and 100 million after 2.4 to 2.7, with no frame above 82 ms, although another program used half of the processor. Every word on the GPU and the hash are the same at 50 million, and so is the sum of pictures, states and warnings of the speed example. Kernels compiled on a second device took a fifth of the time on the first.

**Alternatives** Only move the old way to a thread: the window stays alive, but the wait and 2.6 GB of ordinary memory at 50 million remain. Make the ring on the GPU: its f32 arithmetic would give other bits than the f64 generator, and old run files would no longer play. A new hash that is easy to compute in parallel: needs a new file format, and old files would still need the old one. Find the free memory by taking it, as before: giving it back held the window up for up to 0.14 s. Always drop the old ring first, as before: the player would see 1 million particles in every load, although two rings of 100 million fit on this card. Compile all kernels on the window's own device during the load: 18 jerks of 20 to 90 ms.

**Limits** One GPU, driver and processor. Freeing a large ring still costs about 25 ms per GB in one frame. The driver counts memory of idle programs as free, so loading can push them out, which stalled one frame for 0.4 and 1.4 s in two runs. The first load after the program starts has one frame of about 40 ms, when the second device is made.

**Revisit** If a ring made this way ever differs from the plain way by one bit, if a driver does not keep kernels compiled on another device, if CubeCL can compile without holding up its device, or when tracers start to collide and need another order in memory.

**Depends on** [ADR-039](#adr-039) · [ADR-044](#adr-044)

**Used by** [ADR-047](#adr-047)

**Evidence** [loading-results.txt](../research/notes/loading-results.txt)

### ADR-046

**Step about a moon when a tracer comes close to it** · 2026-12-22 · accepted · [record](../decisions/ADR-046.json)

**Decision** From the first time a moon is moved, thrown or added, a new run takes each step that would bring a tracer within one Hill radius of a moon as an exact orbit about that moon, with the planet's tide and the other moons as the kick. All other steps keep the arithmetic of wh_polar. Such runs are written in format 5, which holds the number of the method (3); versions up to 0.2.0 refuse it by its format number. Untouched rings, runs that only change the moon's mass, wh_polar and every older file stay as they were to the last bit, and files of format 2 to 4 play back with the kernels they were made with. With these steps the viewer takes at most 256 in a frame up to 1 million tracers and 400 million tracer-steps or 16 steps above, at 50 million 12 as before, so that a run file never holds a batch that another computer's driver cannot take. On any card it takes no more than fit in a tenth of a second by the graphics card's own clock. Zach approved building it in on 22 December 2026, after reading docs/NEAR-MOON.md with its cost in fast runs; Claude wrote it. EXP-055 passed on every registered level on two graphics cards that day.

**Why** The old method gives a tracer close to a moon one huge kick and throws out up to 8% of the ring in 20 periods where almost nothing is really lost, 29% in 100 (research/notes/heavy-moon.md). In the trial the new one was within 1 point in what is lost and scattered, and within 10% in every band, in 56 cases with one moon and nine systems of several. At 50 million it costs nothing measurable for one step a frame, and 1.35 to 1.7 times as much for twelve. One layout for formats 4 and 5 keeps one reader. A new format number, and not only a new method number in format 4, because v0.2.0 answers that with 'version 5 is not supported' instead of a message about its header.

**Alternatives** Leave the fault and warn of it, which was the state before. More steps per orbit: 64 instead of 16 lose as much. Shorter steps near the moon: 7 to 14 times the work, and a third to half of the false losses stay. Give the moon a soft core of 0.6 Hill radii: nearly free and nothing lost, but throws scatter a third to a half too few. The earlier encounter solvers (EXP-037, 039, 040, 042, 043) aimed at single paths that can be run backwards, and none was adopted. Use it for untouched rings too: it would change every run and gain nothing, because no tracer comes near a moon at 1.0. Keep 1,024 steps in a frame at 1 million: integrated graphics would then be busy for about 1.9 s, and Windows resets a driver after 2.

**Limits** Right for the ring as a whole, not for single paths near a moon: the warning stays, and so does the tint, which is off until T is pressed (Zach, 22 December 2026). Judged on two graphics cards, for one to seven moons up to 3e-4 and up to 100 periods after the last change; for 1,000 periods only what the usual moon (1e-5) loses. Heavy thrown moons lose too many tracers in long runs: 0.3% instead of 0.03% in 1,000 periods at 2e-4. Moons heavier than 3e-4, which only mergers make, are not judged. At 50 million the top speed falls by 22 to 29%. Patterns around the ring are not checked. Solid moons are another method with a number of its own (4 is kept for it; 2 was used by builds that were never released).

**Revisit** If a kernel, the step or the reach of one Hill radius changes. If moons get discs smaller than their Hill radius, or tracers start to collide. If people read the tinted paths as predictions.

**Depends on** [ADR-029](#adr-029) · [ADR-031](#adr-031) · [ADR-036](#adr-036) · [ADR-038](#adr-038) · [ADR-040](#adr-040) · [ADR-044](#adr-044)

**Used by** [ADR-043](#adr-043) · [ADR-053](#adr-053) · [EXP-055](#exp-055)

**Evidence** [near-moon.md](../research/notes/near-moon.md) · [near-moon.py](../research/notes/near-moon.py) · [near-moon-protocol.md](../docs/validation/near-moon-protocol.md) · [near-moon-results.md](../docs/validation/near-moon-results.md)

**Git** `95b6e4605d` → `ff82cf9ff5`

### ADR-047

**Gravity on a mesh in the ring patch, chosen by how long a step takes** · 2026-12-22 · accepted · [record](../decisions/ADR-047.json)

**Decision** The ring patch offers 5,000 to 2 million particles, and all of them attract each other. Up to 60,000 the pull is added up between all pairs, as before and with the same bits, if this card can do that in the time of a frame. More particles, and slower cards, get a mesh for the pull of distant particles, with near pairs added one by one (docs/RING-PATCH-MESH.md). The program times this when it makes a patch and keeps the choice while the patch runs. The screen says in words which gravity is on, and still that there is no accuracy claim. The mesh always has enough layers for the strongest gravity that can be chosen, so nothing has to be made anew while the patch runs. If a step does not fit into a frame, it is spread over several: the picture keeps 60 frames a second, time runs slower, and the screen says so and offers a number of particles that runs at full speed. Cards that take very long for the pixels draw fewer of them. A new patch is made beside the running one. On 22 December 2026 Zach had seen clips of the trial and asked to get the particles 'locked down'. The lead session took that as a yes to the mesh as a finished part, and decided that slow cards use it below 60,000 particles too. Claude wrote and tested it.

**Why** All pairs stop at 60,000 particles at 60 fps on an RTX 5060 Ti, and take 284 ms a step on the graphics built into a Ryzen 7 9700X, where the mesh takes 5. The mesh is within 0.55% of the exact pull of an endless ring, and all pairs are 1 to 3% off, because they cut the ring off around each particle. The same wakes form with both (eight mesh and twelve direct seeds per setting). On the RTX, 2 million particles hold 60 fps at the default density. Which shape of mesh is fastest differs between the two cards by up to a third, so it is tried and not looked up.

**Alternatives** The mesh for every number: simpler, 30 times faster at 60,000 and closer to the exact pull. It would change every run made so far, and all pairs are the simple sum that the mesh was checked against. Choosing by the card's name: a list that is never complete. Letting the frame rate drop, or refusing large numbers in dense patches: the first is what players notice most, and the second takes away what a patient player may want to see. Steps with fewer particles far away or a longer time step: another model, which would have to be tested again. A lower resolution for every card that is slow for any reason: it does not help when the steps are what takes long.

**Limits** No accuracy claim. Two cards, one computer. Wakes were compared at optical depths of 0.5 and 0.6 only. In the most crowded setting time runs at 0.7 times the speed asked for with 1 million particles and 0.2 times with 2 million. On the built-in graphics the picture is drawn with 40% of the pixels a side, and time still runs slower with more than about 30,000 particles, or 15,000 while other programs keep the processor busy. If another program keeps the card busy when the first patch is made, a card that is quick enough can get the mesh. All pairs are used if the pull takes at most 13.2 ms: at 60 frames a second there is no room for more beside the drawing (corrected on 22 December 2026, before that it was a whole frame). An RTX 5060 Ti needs 9.5 ms when nothing else is on, so another program that slows it down by 40% while a patch is made gives it the mesh. Cards 1.36 to 1.39 times slower than that still get all pairs and are a little too slow for them. The choice between two shapes that are equally fast can differ from one start to the next, and so can the last bits of a run with a mesh.

**Revisit** If wakes on the mesh differ from all pairs by more than 5% in dispersion or 2.5 degrees at any depth, if a card picks a slow shape, if the patch gets a moonlet or particles of different sizes, or if patches are to be saved and replayed: then the choice has to be part of the record.

**Depends on** [ADR-042](#adr-042) · [ADR-045](#adr-045)

**Used by** [ADR-050](#adr-050)

**Evidence** [ring-patch-mesh-results.txt](../research/notes/ring-patch-mesh-results.txt) · [ring-patch-mesh-gpu-results.txt](../research/notes/ring-patch-mesh-gpu-results.txt) · [ring-patch-any-card-results.txt](../research/notes/ring-patch-any-card-results.txt) · [ring-patch-any-card-results-2.txt](../research/notes/ring-patch-any-card-results-2.txt)

### ADR-050

**A boulder to throw into the ring patch** · 2026-12-22 · accepted · [record](../decisions/ADR-050.json)

**Decision** The player can put one boulder into the ring patch, grab it and fling it. It is a smooth ball of the same ice, 5 to 30 particle radii large. It ploughs through the ring, is slowed by what it hits, and stays as a small moon. Zach approved this on 22 December 2026, after a trial on the processor and a design page (docs/BOULDER.md), with flat throws only at first. A step is divided into as many moves as it takes for the boulder to go at most 1.26 particle radii in each. In every move the particles' whole paths are tested against the boulder, and contacts are resolved. What a particle gains, the boulder loses, added up so that the same throw gives the same bits. The particles' pull on each other is still worked out once a step. Without a boulder the patch does what it did before, to the last bit. For the first three seconds after a throw time runs slowly, and the view goes along and rises. The picture keeps 60 frames a second. Where a throw is too much for the card, time runs slower and the screen says that the boulder is the reason.

**Why** In the trial, moves of 1.25 radii gave the boulder's slowing and the spray within 5% of much shorter ones, and moves of 2.5 slowed it 12 to 24% too fast. The contacts between particles set that limit, so testing only the boulder more often would not help. The pull between particles hardly changes within a step, and is what costs most. The boulder's own pull is added particle by particle, because its mass would overflow the mesh's 16-bit counters. From low down nobody can tell the lane from the gaps between clumps. From above it is plain for two or three seconds, and a view that rises invents nothing.

**Alternatives** All steps shorter: simpler, but the pull would be worked out three times as often, which 2 million particles cannot afford. Short moves only for particles near the boulder: needs a second grid and care at its edge, to win a tenth of the speed of time for about two seconds. A boulder made of many particles, or particles of different sizes: a different contact model, and the grid is made for one size. Throws from above: the kernels can do it, but they leave a hole and not a lane, and make a quarter as many particles fly. Letting the boulder vanish when it is slow: it would take away the gap that a large one clears. Colouring the lane: invented.

**Limits** No accuracy claim. One boulder at a time, thrown flat. It never breaks, turns, rubs or sticks. Particles in its place are moved elsewhere when it enters, and every copy of the patch has one. The trial had 60,000 particles, and REBOUND checked it without gravity only. Ice thrown above the mesh's layers feels the ring's pull at their end, which is off by up to 2% of all the pull there. A patch with a boulder cannot be saved and replayed.

**Revisit** If throws from above, several boulders or particles of different sizes are wanted, if time runs at less than 0.8 of the speed during a throw at 300 with 2 million particles on an RTX 5060 Ti, or if patches are to be saved and replayed: then the throws are part of the record.

**Depends on** [ADR-042](#adr-042) · [ADR-047](#adr-047)

**Evidence** [boulder-results.txt](../research/notes/boulder-results.txt) · [boulder-game-results.txt](../research/notes/boulder-game-results.txt) · [boulder-game-results-2.txt](../research/notes/boulder-game-results-2.txt) · [boulder-game-results-3.txt](../research/notes/boulder-game-results-3.txt) · [boulder-game-results-4.txt](../research/notes/boulder-game-results-4.txt) · [boulder-game-results-5.txt](../research/notes/boulder-game-results-5.txt) · [boulder-game-results-6.txt](../research/notes/boulder-game-results-6.txt)

### ADR-053

**A moon may be pushed while it is farther out than 1.0** · 2026-12-22 · accepted · [record](../decisions/ADR-053.json)

**Decision** A player can push a moon that is on its way, with an arrow that is added to the motion it has. Until now a run file took a move only from a place between 0.45 and 1.0. In format 5 a move may start farther out, if the new orbit comes within 1.1 of the planet. That number is a limit of the game: it keeps moons near the ring and claims nothing about how right a run is. The other limits of ADR-038 stay: an eccentricity of at most 0.3, no closer than 0.45, and forwards only. The farthest place is 2.04; a throw from 1.0 reaches 1.86. Moons that are added, and those a run starts with, still have to be within 1.0, and so does one that is dragged or thrown by hand. Formats 1 to 4 take no such move, neither when read nor when recorded. Zach asked for pushes beyond 1.0 on 22 December 2026.

**Why** A moon thrown forwards from 0.7 as hard as allowed spends about 60% of its time beyond 1.0, and just there a player wants to correct its path. The limit is 1.1 and not 1.0 because the ring's own moon starts at exactly 1.0. Pushed ahead from there, its orbit only just comes within 1.0, and with that limit every push that lifts its closest point would be refused, such as one towards the planet while it still moves out. Every new run in which a moon was moved is in format 5 already, because its tracers take steps about the moons or splash off them. Version 0.2.0 refuses such a file by its format number and says so. If older formats took the move, version 0.2.0 would open the file and stop at an error about a radius.

**Alternatives** Leave it: the player waits, on most strong throws for more than half of the time. Store the push and give it once the moon is back within 1.0: what is drawn would not be what happens. A new format number for it alone: not needed as long as no released version writes format 5. A limit of 1.0, as first built: tight for the ring's own moon. 1.07 would keep every moon within 2.0, from where on an unbound particle counts as lost; that can concern only the few that pass such a moon out there, so the rounder number was taken. No limit on the near point: with one push after another a moon could wander off for good.

**Limits** Exploratory like every throw. None of the cases of EXP-055 has a moon that was pushed beyond 1.0, so the program does not quote its levels for such a run and says that only one mass was tried. A push is recorded at the last step boundary. A moon that was at 1.0 when it was pushed can be up to 0.05 farther out there, so for this only a push from beyond 1.05 counts. The moon keeps its place on screen, but the ring's present step is worked out anew from that boundary, so the few particles that meet the moon in that very step can change place at once. While a moon's orbit stays outside 1.02, the line at the top of the screen says that it has left the tested range of orbits. A moon on a round orbit at exactly 0.45, the closest a drag can put it, can only be pushed straight forwards: any other way its path would dip below that. The screen says why. A moon from 1.1 to 2.04 added no error that could be measured, with steps about the moons and with solid moons (research/notes/pushed-moon.md). The card agrees with the processor over thirty rings; one of them alone was off by 0.54 points, which was chance (research/notes/pushed-moon-card.md). The distance within which a tracer is marked is still that of a moon at 1.0 at most. The ring ends at 0.85, so this changes nothing there.

**Revisit** Once a released version writes format 5: any wider rule then needs a new format number. Also if moons leave the ring's plane (ADR-049), or if players miss drags and throws beyond 1.0.

**Depends on** [ADR-038](#adr-038) · [ADR-040](#adr-040) · [ADR-046](#adr-046)

**Evidence** [pushed-moon.md](../research/notes/pushed-moon.md) · [pushed-moon-card.md](../research/notes/pushed-moon-card.md)

## Assumptions

### ASM-001

**The reference resolves the tested observables** · 2026-12-17 · supported · [record](../research/assumptions/ASM-001.json)

**Assumption** Double precision plus independent convergence checks suffices on the original smooth fixtures.

**Why** Analytic binaries, two force orders and step-doubled references expose different errors.

**Alternatives** A single double-precision run could share discretization bias.

**Limits** No inference for close approaches or arbitrarily long evolution.

**Revisit** Refine until the reference uncertainty is smaller than the claimed effect.

**Used by** [EXP-001](#exp-001) · [EXP-003](#exp-003) · [EXP-015](#exp-015)

**Evidence** [phase0a.md](../baselines/phase0a.md) · [phase0a.json](../baselines/phase0a.json)

**Git** `1754b4c291` → `aff962a5bd`

### ASM-002

**Tracers have no backreaction** · 2026-12-17 · limited · [record](../research/assumptions/ASM-002.json)

**Assumption** A prescribed small massive system is consistent with the current massless fixture.

**Why** Zero tracer mass removes mutual and reaction forces.

**Alternatives** Fully coupled massive bodies.

**Limits** Invalid for collective wakes, massive fragments or dissipative contact.

**Revisit** Any nonzero tracer mass or exchange requires a new interaction model.

**Used by** [ADR-004](#adr-004) · [ADR-019](#adr-019) · [EXP-004](#exp-004) · [EXP-013](#exp-013)

**Evidence** [PLAN.md](../research/archive/plan/PLAN.md)

**Git** `1754b4c291`

### ASM-003

**Device and allocator behavior transfers within the tested stack** · 2026-12-17 · limited · [record](../research/assumptions/ASM-003.json)

**Assumption** The Vulkan path shares allocations on the measured RTX 5060 Ti stack.

**Why** Pixel and allocation tests exercise a nonzero offset.

**Alternatives** Different allocator or backend behavior could require repacking.

**Limits** Metal, other vendors and hidden driver transfers remain unverified.

**Revisit** Change driver, backend, features, adapter or CubeCL version.

**Used by** [ADR-022](#adr-022) · [ASM-011](#asm-011) · [EXP-005](#exp-005) · [EXP-006](#exp-006) · [EXP-009](#exp-009) · [EXP-030](#exp-030) · [EXP-031](#exp-031)

**Evidence** [phase0b.md](../baselines/phase0b.md) · [phase0b.json](../baselines/phase0b.json)

**Git** `54c115da4c` → `2ff3bbf6e9`

### ASM-004

**A central Kepler drift dominates the smooth ring** · 2026-12-18 · limited · [record](../research/assumptions/ASM-004.json)

**Assumption** Perturbations remain small and sufficiently resolved in the nominal test.

**Why** A moon mass of 1e-5 outside the ring makes the split effective.

**Alternatives** Global refinement or hybrid integration.

**Limits** The Hill watch region flags danger without proving safety elsewhere.

**Revisit** Test crossing, eccentric, massive and multiple perturbers independently.

**Used by** [ADR-014](#adr-014) · [EXP-007](#exp-007) · [EXP-033](#exp-033)

**Evidence** [phase1-integrators.md](../baselines/phase1-integrators.md) · [phase1-integrators.json](../baselines/phase1-integrators.json)

**Git** `c3ed28573c` → `f1ec472716`

### ASM-005

**A bounded residual frame retains the short lunar signal** · 2026-12-18 · limited · [record](../research/assumptions/ASM-005.json)

**Assumption** Nearly circular planar labels and a finite phase clock retain useful precision for ten moon periods.

**Why** Both tested seeds pass both gates at nominal 16.

**Alternatives** Pair arithmetic, rebasing or another coordinate system.

**Limits** Large deviations, clock quantization, origin shifts and many periods can change the error budget.

**Revisit** Retest over long windows, translations and interventions.

**Used by** [ADR-009](#adr-009) · [EXP-008](#exp-008) · [EXP-010](#exp-010) · [EXP-044](#exp-044)

**Evidence** [phase1-gpu-wh.md](../baselines/phase1-gpu-wh.md) · [phase1-gpu-wh.json](../baselines/phase1-gpu-wh.json)

**Git** `274ee3e84e` → `212b85c53c`

### ASM-006

**Short passes imply trusted amplitudes through 8000 periods** · 2026-12-18 · refuted · [record](../research/assumptions/ASM-006.json)

**Assumption** The extrapolation fails the registered representation and secular drift tests.

**Why** The original A6 and A8 measurements contradict it.

**Alternatives** Establish a horizon for each observable by direct comparison.

**Limits** This refutes the inference for this implementation. Resonance attribution has separate tests.

**Revisit** A successor must rerun the original gates. Retain this negative result.

**Used by** [ADR-013](#adr-013) · [EXP-014](#exp-014) · [EXP-016](#exp-016)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### ASM-007

**A Jacobi invariant is available** · 2026-12-18 · limited · [record](../research/assumptions/ASM-007.json)

**Assumption** A circular restricted system with fixed masses and pattern speed admits the diagnostic.

**Why** The rotating potential is stationary for that model.

**Alternatives** For changing potentials track intervention work and compare independent trajectories.

**Limits** An edit, eccentric moon or additional forcing can invalidate the old invariant.

**Revisit** Re-derive diagnostic validity at every model or epoch change.

**Used by** [ADR-018](#adr-018) · [EXP-016](#exp-016) · [EXP-025](#exp-025) · [EXP-033](#exp-033)

**Evidence** [ring-lanes-protocol.md](../docs/validation/ring-lanes-protocol.md) · [ring-lanes.md](../docs/validation/ring-lanes.md) · [results.md](../docs/validation/ring-lanes/results.md) · [phase2b-lanes.json](../baselines/phase2b-lanes.json) · [fig1-surface-density.svg](../docs/validation/ring-lanes/fig1-surface-density.svg) · [fig2-deficit-seeds.svg](../docs/validation/ring-lanes/fig2-deficit-seeds.svg) · [fig3-timestep.svg](../docs/validation/ring-lanes/fig3-timestep.svg) · [fig4-moon-radius.svg](../docs/validation/ring-lanes/fig4-moon-radius.svg) · [fig5-eccentricity.svg](../docs/validation/ring-lanes/fig5-eccentricity.svg) · [fig6-a-vs-r.svg](../docs/validation/ring-lanes/fig6-a-vs-r.svg) · [fig7-depth-vs-time.svg](../docs/validation/ring-lanes/fig7-depth-vs-time.svg) · [fig8-subset-references.svg](../docs/validation/ring-lanes/fig8-subset-references.svg) · [fig9-jacobi.svg](../docs/validation/ring-lanes/fig9-jacobi.svg)

**Git** `e3170ca643` → `b2e65e1d5f` → `4c9852413a` → `01ca0798cd`

### ASM-008

**Smooth residual fields can save GPU time** · 2026-12-17 · limited · [record](../research/assumptions/ASM-008.json)

**Assumption** Some orbit-label regions may be reconstructed more cheaply than directly integrated at equal physical accuracy.

**Why** CPU holdouts and modeled work justify a comparison.

**Alternatives** Direct integration may win once interpolation and display traffic are counted.

**Limits** An orbit count cannot establish a hardware speedup. Status changed from open to limited on 2026-12-18; the text before this sentence and the summary, rationale and alternatives are as first recorded. Two pre-registered CPU f64 studies in independent review 001 bound the claim. Measured: for a static cold ring under one light moon, reconstruction replaces 70% of trajectories (first-order forced/free model) or 88% (periodic orbits with Floquet neighbourhoods) at moon mass 1e-5 within 2.5e-4 per tracer, falling to nothing by 3e-4 for the first-order model and to about half at 1e-4 for the periodic-orbit model; it does not survive a live mass edit, a warm ring above an eccentricity dispersion of about 1e-4, or hand-back from direct integration; one reconstruction costs 23 to 31 integrator steps on a CPU. Modelled, not measured: with the project's GPU step cost and those CPU ratios, per-frame reconstruction costs more than direct stepping below roughly 35 to 50 simulated periods per second and 0.57 to 0.60 of it at 100. No GPU timing of reconstruction exists, so the alternative recorded above (direct integration may win once interpolation is counted) is supported at interactive rates and untested at high time acceleration.

**Revisit** Time insertion, readout, fallback and drawing with density, velocity and tail checks. ADR-030 closes reconstruction for the first production milestone and lists the measured-cost, accuracy and edit conditions for reopening.

**Used by** [ADR-016](#adr-016) · [ADR-030](#adr-030) · [EXP-018](#exp-018) · [EXP-021](#exp-021) · [EXP-026](#exp-026)

**Evidence** [Cosmos-GPU-research.md](../research/archive/ring/Cosmos-GPU-research.md) · [ring](../research/archive/ring) · [RESULTS.md](../research/reviews/independent-001/region-split/RESULTS.md) · [RESULTS.md](../research/reviews/independent-001/periodic-orbit/RESULTS.md)

### ASM-009

**Probe errors predict unresolved detail** · 2026-12-17 · limited · [record](../research/assumptions/ASM-009.json)

**Assumption** Correlated samples often warn on the smooth circular fixtures.

**Why** Early thresholds found more failures than waiting for the acceptance boundary.

**Alternatives** Independent stratified audits or conservative direct fallback.

**Limits** Integer checkpoints can miss fast events and sparse tails.

**Revisit** Use fresh physical cases, localized failures and suborbit checkpoints.

**Used by** [EXP-020](#exp-020) · [EXP-023](#exp-023) · [EXP-027](#exp-027)

**Evidence** [Ring-warning-test.md](../research/archive/warning/Ring-warning-test.md) · [warning](../research/archive/warning)

### ASM-010

**The interactive result generalizes to sustained play** · 2026-12-18 · open · [record](../research/assumptions/ASM-010.json)

**Assumption** Short viewer trials suggest ample headroom on one machine.

**Why** Both interactive and accelerated trials were fast in aggregate.

**Alternatives** Thermal throttling, synchronization and rendering might dominate longer sessions.

**Limits** One extreme hitch and no full release duration or power accounting.

**Revisit** Measure tails, throughput and energy on each target configuration.

**Used by** [ADR-011](#adr-011) · [ADR-031](#adr-031)

**Evidence** [phase2a-viewer.md](../baselines/phase2a-viewer.md) · [phase2a-viewer.json](../baselines/phase2a-viewer.json) · [phase2a-viewer.png](../baselines/phase2a-viewer.png)

**Git** `5c3b895435` → `ae2074f7b0`

### ASM-011

**GPU f32 arithmetic behaves as written** · 2026-12-18 · refuted · [record](../research/assumptions/ASM-011.json)

**Assumption** On the RTX 5060 Ti Vulkan driver, f32 sin and cos are approximations with a biased norm (mean s²+c²−1 = −1.5e-7, error up to 3.4e-7 on [−π, π], growing with the argument), and the compiler folds (a + b) − a to b and s − (s − a) to a, which silently disables TwoSum.

**Why** Measured by the EXP-032 pilot probes and the candidate arithmetic test; the trig bias is the mechanism of the eccentricity deficit A6 caught.

**Alternatives** Use polynomial kernels with hi/lo constants for trig that must be unbiased; hide compensated sums inside FMAs with a launch-time one; verify on each new driver.

**Limits** One driver and backend. Other vendors may differ in either direction.

**Revisit** Re-run the precision probe and crates/cosmos-gpu/tests/wh_x.rs on any new GPU, driver or backend.

**Depends on** [ASM-003](#asm-003)

**Used by** [ADR-024](#adr-024)

**Evidence** [fp32-precision.md](../docs/validation/fp32-precision.md) · [](../research/archive/EXP-032/)

**Git** `9bea721a9c`

### ASM-012

**A point-mass moon suffices for encounter validation** · 2026-12-18 · limited · [record](../research/assumptions/ASM-012.json)

**Assumption** Without a moon radius, 30 of 32 tracers at b = 2 r_H pass within 1e-3 r_H over 2000 periods, as do some simultaneous-crossing tracers. Long repeated-encounter ensembles are dominated by passes any physical moon would absorb. EXP-036 confirms it with a radius: at R = 0.5 r_H all 32 b = 2 r_H tracers are absorbed within 12.8 periods, and 47 of 256 simultaneous-crossing tracers are absorbed.

**Why** Measured in EXP-034 (collisional class V2).

**Alternatives** Declare a moon radius and absorb or collide; regularize the moon term.

**Limits** Single-encounter fixtures above 1e-3 r_H are unaffected.

**Revisit** Decided by ADR-026 (configurable radius, absorbing surface). Revisit if solver validation must cover deep point-mass passes again, for example for regularization (option G).

**Depends on** [EXP-034](#exp-034)

**Used by** [ADR-025](#adr-025) · [ADR-026](#adr-026)

**Evidence** [encounter-reference-v2.md](../docs/validation/encounter-reference-v2.md) · [](../research/archive/EXP-034/) · [encounter-reference-v3.md](../docs/validation/encounter-reference-v3.md)

**Git** `5bb2e64837` → `e65d2d55ef`
