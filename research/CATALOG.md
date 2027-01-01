# Cosmos research catalog

Generated from the JSON records with `cargo research index`. [Guide](README.md) · [Review protocol](../docs/FRONTIER_REVIEW.md) · [Validation](../docs/SCIENTIFIC_REQUIREMENTS.md)

### [Experiments](#experiments), 51 records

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
- [EXP-060](#exp-060) · **mixed** · The light around the spinning black hole against a separate reference, GYOTO, RELLINE's table and known numbers
- [EXP-061](#exp-061) · **mixed** · Heights and speeds by size in a ring patch of mixed sizes, against REBOUND

### [Architecture decisions](#architecture-decisions), 67 records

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
- [ADR-048](#adr-048) · **provisional** · A ring that stops the spray: splashed ice can hit the ring near a solid moon
- [ADR-050](#adr-050) · **accepted** · A boulder to throw into the ring patch
- [ADR-051](#adr-051) · **provisional** · An asteroid is stored as its orbit, and steps near a planet or star go about that body
- [ADR-052](#adr-052) · **provisional** · A belt's run is its start and what the player did, in a file kind of its own
- [ADR-053](#adr-053) · **accepted** · A moon may be pushed while it is farther out than 1.0
- [ADR-054](#adr-054) · **provisional** · A flight's place is a body and an offset in f64, and all pictures share one reversed depth buffer
- [ADR-055](#adr-055) · **provisional** · A star up close is a temperature for every place, painted ahead onto six pictures around it
- [ADR-056](#adr-056) · **provisional** · Planets wear real maps on a cube, small ones in the program and sharp ones in files beside it
- [ADR-057](#adr-057) · **provisional** · The belt opens with every known asteroid, from a file of our own that a run names by its checksum
- [ADR-059](#adr-059) · **provisional** · Saturn's ring is a map of its ice, and each pixel works out its light
- [ADR-060](#adr-060) · **provisional** · A black hole that spins: light by Kerr's separated equations in 1/r and a direction, an accurate look first, a movie look behind a switch
- [ADR-062](#adr-062) · **provisional** · A grade above the others for the Sun: gas that is stepped through, and a film drawn with the same shaders
- [ADR-063](#adr-063) · **provisional** · Saturn's ring opens in place: a second kind of start, a map both ways, one owner for memory and a journey file
- [ADR-064](#adr-064) · **provisional** · Saturn's clouds are Cassini's pictures put together, and its light is the one Cassini measured
- [ADR-067](#adr-067) · **provisional** · Controls of the sandbox: a hand that takes things from the bottom of the picture, calm time, and undo by replaying the record
- [ADR-068](#adr-068) · **provisional** · The Sun of a flight becomes the grade "Extreme" close by, in the same camera, and has its own time there
- [ADR-069](#adr-069) · **provisional** · Every planet, our Moon and the Sun are bodies of a run, on the processor in f64, and asteroids feel the heavy ones
- [ADR-070](#adr-070) · **provisional** · Moons have heights, throw shadows, and wear the maps of real ones, also those that a player throws
- [ADR-071](#adr-071) · **provisional** · The near Sun is drawn as helium's ultraviolet light, and an eruption is threads that never end in the air
- [ADR-072](#adr-072) · **provisional** · The Sun has a rhythm of its own: a list of flares with measured rates, sizes and light curves, from which all that flares and erupts follows
- [ADR-073](#adr-073) · **provisional** · Pieces of many sizes in the ring patch, as a second kind of run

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

### EXP-060

**The light around the spinning black hole against a separate reference, GYOTO, RELLINE's table and known numbers** · 2026-12-23 · mixed · [record](../research/experiments/EXP-060.json)

**Result** Outcome: all 42 registered gates pass on the last of seven runs (8b69db3, all parts, RTX 5060 Ti). Run 3 had passed them too, and yet its pictures showed a dark line, up to 48 of 255 steps, where the disc covers its own image. A post hoc check for that (X1) fails on run 3's shader and on run 5, and passes on runs 6 and 7. Runs 4 to 6 never ran on the RTX. Run 1 failed four: two were not numbers, because the ring finder of the measuring program took light through the gap inside the disc for light from outside, and two were speed (24.9 and 35.2 ms). Run 2, with steps 1.5 times as long, failed one and was close on another. No gate was moved. Status is mixed because of runs 1, 2 and 5 and of the fault that the gates did not see. On the card, 9,600 rays are off by 0.002 pixels of 1440 lines (half) and 0.02 (99%) from a separate f64 reference, none ends elsewhere. Bardeen's outline of the shadow is met to 0.001 pixels in 48 pictures. GYOTO agrees on 12,288 pixels, RELLINE's table on 24 rings to 3e-5, Thorne's efficiencies of 1974 to his last digit or two, and the caustics of James and others 2015 to theirs. The hardest of 49 views takes 12.0 ms at 2560 x 1440 on an RTX 5060 Ti.

**Why** The window is to say on screen that this is worked out and checked. That is a public accuracy claim.

**Alternatives** Leave it exploratory, as the trial's note did, and say less on screen.

**Limits** Kerr's equations and an ideal thin disc. It does not show what real holes look like. Two cards. The numbers from Thorne 1974 and from the paper about the film were seen in the pilot. The comparisons with outside programs were made by the author, and nobody who knows the field has reviewed them. The falling star is tested, but not a part of this. The camera of the accurate look comes after what is measured. A fault that no gate asks for may still be there: one was.

**Revisit** On any change to shaders/cosmos-hole or crates/cosmos-viewer/src/hole_eye.rs: repeat the whole final run.

**Design** preregistered. cargo run --release -p cosmos-viewer --example hole_proof -- FOLDER final, then research/archive/EXP-060/gyoto-run.sh for its three lines, then scripts/exp060_judge.py. See the protocol.

**Used by** [ADR-060](#adr-060)

**Evidence** [black-hole-spin-protocol.md](../docs/validation/black-hole-spin-protocol.md) · [black-hole-spin.md](../docs/validation/black-hole-spin.md) · [black-hole-spin-final.md](../docs/validation/black-hole-spin-final.md) · [](../research/archive/EXP-060/)

**Git** `44247c67a4` → `8c4fd199c1` → `8b69db390d`

### EXP-061

**Heights and speeds by size in a ring patch of mixed sizes, against REBOUND** · 2026-12-30 · mixed · [record](../research/experiments/EXP-061.json)

**Result** Ring patches with pieces from 1 to 5 and 1 to 10 times the smallest against REBOUND, height and speed for each of four kinds by size. Without gravity all 32 numbers agree within 2.1%. With gravity and sizes 1 to 5, ours is 2 to 5% lower, one of eight numbers beyond 5% as the protocol allows. One size gives the same bits as before. REBOUND's own check with half the step misses its bound of 2.5% in 2 of 8 numbers (2.6 and 3.0%), which makes the whole close and not a pass: the mode is offered, the default stays.

**Why** The new kind of run is to be offered in the program and may become its default.

**Alternatives** An exploratory note only. That would not carry a change of the default later.

**Limits** Hard balls without friction, spin or sticking. One bounciness. Small patches.

**Revisit** On any change to crates/cosmos-gpu/src/sizes.rs or to the contact rule.

**Design** preregistered. research/archive/EXP-061/run.sh, then python research/notes/ring-sizes.py judge research/archive/EXP-061

**Evidence** [ring-sizes-protocol.md](../docs/validation/ring-sizes-protocol.md) · [ring-sizes.md](../docs/validation/ring-sizes.md) · [ring-sizes-judged.txt](../research/notes/ring-sizes-judged.txt)

**Git** `daadde4b10`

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

**Used by** [ADR-005](#adr-005) · [ADR-055](#adr-055)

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

**Used by** [ADR-038](#adr-038) · [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-067](#adr-067)

**Evidence** [moon-in-ring.md](../research/notes/moon-in-ring.md) · [moon-in-ring.py](../research/notes/moon-in-ring.py)

### ADR-038

**Allow throwing the moon, and mark close tracers instead of removing them** · 2026-12-21 · accepted · [record](../decisions/ADR-038.json)

**Decision** In a recorded live run the moon can be dragged to a circular orbit or let go while moving, which throws it onto an eccentric one. Throws are forward only, with eccentricity up to 0.3, pericentre at least 0.45 and release radius 0.45 to 1.0; a harder flick is scaled back until it fits. From the first move on, a tracer that comes within 3 Hill radii of the moon stays in the ring and is tinted for the rest of the run. This replaces the removal rule of ADR-037, for dragging too. Marked tracers whose orbit fails or escapes are no longer drawn and are counted as lost. The screen says the run is exploratory, what share of the ring has passed close, and that those paths are not reliable. New run files with a move are format 3. Format 2 files keep the removal rule and replay as before. wh_polar, the default solver and runs without a move are unchanged. Zach approved the design (docs/MOON-THROW.md) on 21 December 2026; Claude wrote and built it.

**Why** In the Tier 2 note, removal deleted tracers that really stay: 87% of the removed ones for a circular drag and 98% for a throw. The ring's density was off by 59 to 87% in its worst radial bin with removal and by 2 to 10.5% without it. The orbit limits come from the same note: at normal mass the error outside 3 Hill radii stayed near 4% of the moon's real effect up to eccentricity 0.3, was 10% at 0.35, and was over 30 times the real effect for backward orbits.

**Alternatives** Keep removing close tracers, which was at least seven times worse in density in all six setups. Keep them without a tint, which hides which paths are unreliable. Refuse a flick outside the limits instead of scaling it back, which would make some throws do nothing. Wait for an encounter solver, which has no date.

**Limits** Correction, 22 December 2026: the reference behind these numbers had the same fault as the engine. research/notes/heavy-moon.md finds up to 8% of the ring falsely lost in 20 periods, more in longer runs, and density errors up to 40% in the worst radial bin. The 2 to 10.5% in the rationale comes from the faulty reference too. As first written: No accuracy claim. Close passes are not resolved: scattering is about a third too weak, and with a moon of 1e-4 or more the number of tracers leaving the ring is off by about 3 percentage points over 20 starting-moon periods. Keeping close tracers missed at least one pass level of the note in four of six setups. Only radial density was compared, for one throw per run, up to 100 starting-moon periods. The requirement that a solver passes stays for any unlabelled version. Builds from before this decision refuse format 3.

**Revisit** If people read the tinted paths as predictions, or once an encounter solver passes.

**Depends on** [ADR-014](#adr-014) · [ADR-029](#adr-029) · [ADR-031](#adr-031) · [ADR-036](#adr-036) · [ADR-037](#adr-037)

**Used by** [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-046](#adr-046) · [ADR-053](#adr-053) · [ADR-067](#adr-067) · [EXP-055](#exp-055)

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

**Used by** [ADR-041](#adr-041) · [ADR-043](#adr-043) · [ADR-044](#adr-044) · [ADR-046](#adr-046) · [ADR-051](#adr-051) · [ADR-052](#adr-052) · [ADR-053](#adr-053) · [EXP-055](#exp-055)

**Evidence** [several-moons.md](../research/notes/several-moons.md) · [several-moons.py](../research/notes/several-moons.py) · [several-moons-checks.md](../research/notes/several-moons-checks.md) · [several-moons-contact.md](../research/notes/several-moons-contact.md) · [one_moon.rs](../crates/cosmos-gpu/examples/one_moon.rs) · [several_moons.rs](../crates/cosmos-reference/examples/several_moons.rs) · [moon_cost.rs](../crates/cosmos-gpu/examples/moon_cost.rs)

### ADR-041

**Go back in a live run by replaying its own record** · 2026-12-22 · accepted · [record](../decisions/ADR-041.json)

**Decision** The timeline works in a live run too. To go back, the run stops recording, restores a copy of its start that the GPU keeps, and replays its own record to the chosen step, as a saved file does. Until the player plays on or changes a moon the whole record is kept, so going ahead again loses nothing. Then the recorder is cut to that step and records on. The run file has no trace of what was dropped, and its format is unchanged. A refused change drops nothing. Changed on 23 December 2026, for version 0.3.0: playing on no longer cuts the record. The run shows again what happened, by the same replay, and records on from its old end; only a change of a moon cuts it, or of whether moons are solid, before the first throw. If that comes in the middle of a recorded batch, seen slower than it was, the new record first gets the steps already shown, so nothing jumps back. Zach's lead session asked for it on 22 December 2026; Claude designed and wrote it.

**Why** Nothing new has to be proved: seeking in a saved run was already checked bit for bit (EXP-047, ADR-033, ADR-039, ADR-040), and going back uses the same code. Tests go back to several steps, forward again and on from there, at 20,001, 1 million and 2.5 million tracers with one moon and with two that merge, and get the same words and the same file as a run that never went back. For the change of 23 December: a newcomer pressed Space after going back and lost the throw they wanted to see again. A test compares every step of such a replay with the first time, bit for bit, at 4,096 and 1,000,005 tracers, with throws, a push, a merger, a new mass, and moons added and removed.

**Alternatives** Copies of the state every few seconds: instant, but 1.2 GB each at 50 million tracers, and each needs its own bookkeeping when the run goes on from before it. Building the ring again instead of keeping a copy of its start: no extra memory, but seconds of waiting and about 2.6 GB of ordinary memory for a moment, which can fail in the middle of a run. Playing on cuts the record, as at first: whoever wants to watch a throw again loses it. Marking dropped parts in the file: a new format for something nobody asked to keep.

**Limits** Going back replays from the start, so it takes as long as the run is old. Measured at 50 million tracers on one RTX 5060 Ti: about 670 steps a second, or 1.7 s for each minute played at the starting speed and 13.4 s for 9,000 steps; it shows progress and Esc stops it. The copy takes 1.14 GB there and 84 MB at 1 million; large rings always had to leave room for it before they start, so going back never asks for more. A change can be undone only by going to the step before it.

**Revisit** If players of large rings wait too long: a second copy, made just before the last change of a moon, would make throwing it again instant for another 1.2 GB. Also when tracers start to collide and the state is no longer a function of the record alone.

**Depends on** [ADR-033](#adr-033) · [ADR-039](#adr-039) · [ADR-040](#adr-040)

**Used by** [ADR-052](#adr-052) · [ADR-067](#adr-067)

**Evidence** [rewind-results.txt](../research/notes/rewind-results.txt)

### ADR-042

**A separate ring patch where particles collide and attract** · 2026-12-21 · accepted · [record](../decisions/ADR-042.json)

**Decision** The ring patch is a mode of its own: a small square of ring that orbits with the planet (a shearing sheet), with edges that wrap and slide. Particles are hard spheres of one size that keep a fixed share of their speed in a bounce. All contacts of a step are resolved at once, at 500 steps per orbit, and neighbours come from a flat grid sorted every step in a fixed order. Gravity is a direct sum over all pairs first, and a mesh with near pairs added by hand later. It has its own kernels in patch.rs. wh_polar, the big ring's kernels and the default solver are unchanged. Zach approved the design (docs/RING-PATCH.md) on 21 December 2026; Claude wrote and built it.

**Why** Every ring simulation opened for the design uses this frame, and motion between collisions has an exact formula, so long steps are safe. Without gravity the GPU is within 0.1% of the CPU model and 3.5% of the published dispersion and viscosity, repeats bit for bit, and steps 1 million particles in under 1 ms. With gravity, the same wakes form as in the CPU model (four seeds each, every measure inside its limit), their angles are within 5 degrees of the published ones, and 65,000 particles fit in 12 ms. Gravity is about 99% of that step, so sorting and contacts are not what limits the size. Files that are still changing are not sealed: the design (docs/RING-PATCH.md), the notes research/notes/ring-patch.md and ring-patch-gravity.md, the CPU model research/notes/ring-patch.rs, and crates/cosmos-gpu/src/patch.rs with its tests and example, all as of commit 81e4ed6bfa57916a84323055a3d63ca0441d11f5. The gravity results in the note were added right after it.

**Alternatives** Collisions in the big ring: its 50 million particles ignore each other and have no size or mass, so this would be a different and much slower simulation. Springs instead of hard spheres: needed 8,000 steps per orbit; 2,000 failed. One contact at a time, as published codes do: hard on a GPU, and agrees within about 1% at 500 steps. Splitting a push between a particle's contacts: dense patches came out up to 81% too cold. 200 steps per orbit: about 10% low in viscosity, fine for a fast mode. A tree for gravity: harder on a GPU, with little gain in a thin, evenly filled patch. The mesh first: more particles, but no simple sum on the GPU to check it against.

**Limits** No accuracy claim. The published wake spacing does not pass by the rule set for it, on the GPU or in the four CPU seeds. The pull misses its rounding limit for a few particles with a partner exactly half a patch away, where rounding picks one of two equal images. Without a push, resting particles in wakes can sink almost fully into each other. One card and driver, 20 orbits, one particle size, no friction or spin. The GPU copies the CPU model's formulas, so their agreement is not independent evidence.

**Revisit** If the wake tests fail at 500 steps, all-at-once contacts drift from one-at-a-time in dense clumps, or sorting takes more than half the frame. For gravity: when more than about 60,000 particles are wanted at 60 fps, move to the mesh.

**Depends on** [ADR-006](#adr-006) · [ADR-019](#adr-019) · [ADR-031](#adr-031) · [ADR-036](#adr-036)

**Used by** [ADR-047](#adr-047) · [ADR-050](#adr-050) · [ADR-073](#adr-073)

**Evidence** [ring-patch-gpu.md](../research/notes/ring-patch-gpu.md) · [ring-patch-gpu-results.txt](../research/notes/ring-patch-gpu-results.txt) · [ring-patch-gravity-results.txt](../research/notes/ring-patch-gravity-results.txt) · [ring-patch-gravity-wakes.txt](../research/notes/ring-patch-gravity-wakes.txt)

### ADR-043

**Solid moons: ring particles splash off a moon by a simple rule** · 2026-12-22 · provisional · [record](../decisions/ADR-043.json)

**Decision** A ring particle whose way through a step meets a moon's drawn disc leaves from that point with 20 to 60% of the speed it came with, scattered around the surface's normal. The chance comes from the particle's number and the step, so a run repeats. A copy of the several-moons kernel (crates/cosmos-gpu/src/solid.rs) does this in the big ring, 1 million to 50 million particles, with one more word per particle for the tilt of its new orbit, so that a splash rises out of the ring's plane. Drawing works out the coming step and stops it on the way, so that slow motion shows each particle meet the moon and leave it. Splashed particles are drawn ten times brighter. The run goes into slow motion by itself the first two times a thrown moon crosses the ring, also after going back to before that. It is method 4 of run-file format 5, one of the ways a run can step its particles once a moon has been thrown, next to steps about the moon (ADR-046), and can be chosen until then. Runs without it, wh_polar and the default solver are unchanged. Zach tried it on 22 December 2026 and wants it on by default: it is on for whoever starts the program without options, and a switch turns it off. Until a moon is moved or added it changes nothing, not even a bit. Programs started with options, benchmarks and tests begin without it. Files from the previews of 22 December 2026, method 2 in format 4, are refused by name. Since 23 December 2026 a frame takes no more of these steps than of those about the moons (ADR-046), and no dispatch or submission more than 100 million tracer-steps: a longer batch comes in pieces, which end with the bits of the whole.

**Why** Zach asked for rings that explode when a moon goes into them. In reality a moon thrown through a ring sweeps a lane clean, because the ice hits it at kilometres per second. The kernel already finds how near each particle comes to each moon within a step, so contact costs little. A step is short enough: with steps of a quarter the length as many particles are hit. On the GPU the hits and the momentum they give agree with an f64 version within 0.4%. At 1 million particles the frame time does not change. At 50 million one thrown solid moon adds about 0.5 ms, on packed orbits (1 ms before). The brightness is there because the splash was otherwise too faint to see.

**Alternatives** A bounce like a billiard ball: keeps too much speed and leaves in one direction. Removing what is hit: a lane without an explosion. Full 3D positions for every particle: twice the memory for the one percent that is hit. Contacts between particles across the big ring: about 40 ms a step at 50 million particles. The splash as decoration only: the particles would then go on through the moon.

**Limits** No accuracy claim. The splash rule is invented and decides what the explosion looks like. Every particle stays one particle; real ice breaks and turns to vapour. Splashed particles fly through the ring and each other, where in a dense ring they would soon hit something. Solid moons take no steps about the moon (ADR-046): what comes so near that it would need one has hit the disc first, and what a moon is set down on feels the pull of a ball and not of a point (research/notes/solid-and-near-moon.md). That holds where the disc is wider than the moon's Hill radius. It is so across the ring for every mass a player can set; for one moon thrown farther out no error was measured. Three or more of the heaviest moons merged outgrow their disc and spray far too much or too little, and the screen says so (research/notes/solid-moons-far.md). The moon is not slowed down, moons are drawn and touched at about four times their natural size, and throws stay in the ring's plane. A moon's pull out of the plane of a splashed particle's orbit is left out. The brightness is chosen by eye.

**Revisit** If the splash should look different: the four numbers of the rule in crates/cosmos-reference/src/splash.rs set the look. Also when debris is to hit the ring, throws leave the plane, or discs get smaller than the Hill radius: then solid moons need steps about the moon too. If a graphics card takes more than a second for 100 million tracer-steps. If ADR-046 is dropped, this goes back to a method of its own in format 4.

**Depends on** [ADR-039](#adr-039) · [ADR-040](#adr-040) · [ADR-046](#adr-046)

**Used by** [ADR-048](#adr-048)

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

**Used by** [ADR-050](#adr-050) · [ADR-073](#adr-073)

**Evidence** [ring-patch-mesh-results.txt](../research/notes/ring-patch-mesh-results.txt) · [ring-patch-mesh-gpu-results.txt](../research/notes/ring-patch-mesh-gpu-results.txt) · [ring-patch-any-card-results.txt](../research/notes/ring-patch-any-card-results.txt) · [ring-patch-any-card-results-2.txt](../research/notes/ring-patch-any-card-results-2.txt)

### ADR-048

**A ring that stops the spray: splashed ice can hit the ring near a solid moon** · 2026-12-22 · provisional · [record](../decisions/ADR-048.json)

**Decision** With a second switch next to solid moons (ADR-043), off by default, what has just splashed off a thrown moon can hit the ring on its way. A slider sets the ring's optical depth, 0.05 to 1.5, and starts thin at 0.1. In a square of four disc radii to each side of the moon, which moves with it, each step of the ring is cut into 8 to 96 short ones, so that the ring flows about a tenth of a disc radius past the moon in each. The particles there are sorted into cells of a twentieth of a disc radius, and pairs meet by chance, as in methods for thin gases. Two that meet keep their common motion and fly apart in any direction with 30% of the speed between them. The square works in crates/cosmos-gpu/src/contacts.rs, from the ring's state at a step alone, so that a run repeats whether its short steps are worked out a few in every frame or all at once in a seek. The kernels of the short steps are written in single operations that are kept as they are, because Nvidia's driver changed its mind how to round while the program ran, and a run came out differently now and then. A test reads their text for what compilers are known to rearrange. The short steps keep to the limit for one submission that solid moons have (ADR-043). Particles that nothing has touched keep the words that the ring's own kernel gives them, so the square has no edge to see. The density goes into the run file as event 8 of format 5, only with method 4 and once a moon has been thrown. A frame spends about 5 ms on this, going by the graphics card's own clock; if that is not enough, simulated time slows down and the panel says so. With a second moon over the ring the spray passes through, and from 3 moon periods a second up a live run turns it off, which its record keeps. A ring without room for it goes without, and the next one tries again. Runs without the switch, their kernels, wh_polar and the default solver are unchanged. The switch's own kernels are compiled only once it is on.

**Why** In the first version of solid moons the spray flies through the ring, which in a dense ring is far from what would happen, and Zach chose the switch on 22 December 2026 after seeing a trial (docs/COLLISIONS.md, section 3). Chance in cells needs no touching spheres, which at 50 million particles would be hundreds of times smaller than the moon and jump over each other in a step. An f64 version of the same rule on real orbits came first (research/notes/splash-contacts.md), and the kernel gives the same share of spray that hits within 1 point at three densities and with the heaviest moon. In an old ring, over twelve of them, it is the same within 0.2 points (research/notes/spray-old-rings.md); the moon is hit by 1% fewer particles there, because the ring's own kernel leaves out what pulls ice down onto it.

**Alternatives** Leave it: the biggest explosion, and still the default. Touching spheres as in the ring patch: too small at 50 million. Contacts across the whole ring: about 40 ms a step. A smaller square where the time does not suffice: the result would then depend on how fast a computer is, and a run would not repeat. Slower time changes nothing in the run. Counting spray from earlier hits too: it is all over the ring, and the whole square would light up.

**Limits** No accuracy claim. Not offered in Saturn's own ring behind the door: the square has room for an even ring, and one slider for the density would not be what Cassini measured. The rule is invented: real ice would shatter and partly turn to vapour. The ring's thickness, a 25th of the disc's radius, is far more than a real one's, and hides how thin the real bow in front of the moon would be. Spray that has left the square and comes down later passes through the ring. The moon is not slowed down. If there is a third more ice in the square than in an even ring, the ring does not stop the spray in that step. In a ring of 50 million frames are uneven at one moon period a second or more, and with the heaviest moon in slow motion too (research/notes/slow-motion.md). Slower graphics cards have not been tried; there time will run very slowly while a moon is in a large ring. That runs repeat was tested on one Nvidia card with one driver, and only for some minutes on built-in AMD graphics; nothing in WGSL promises it for others.

**Revisit** When Zach has tried it: the numbers of the rule are in crates/cosmos-reference/src/contacts.rs. If two moons at a time should do this, or spray that comes down later should join the ring.

**Depends on** [ADR-043](#adr-043)

**Evidence** [splash-contacts.md](../research/notes/splash-contacts.md) · [splash-contacts-gpu.md](../research/notes/splash-contacts-gpu.md) · [spray-repeats.md](../research/notes/spray-repeats.md) · [spray-rounding.md](../research/notes/spray-rounding.md) · [spray-rounding-results.txt](../research/notes/spray-rounding-results.txt) · [spray-old-rings.md](../research/notes/spray-old-rings.md) · [spray-old-rings-results.txt](../research/notes/spray-old-rings-results.txt) · [spray-old-rings-results-2.txt](../research/notes/spray-old-rings-results-2.txt) · [one-game.md](../research/notes/one-game.md)

### ADR-050

**A boulder to throw into the ring patch** · 2026-12-22 · accepted · [record](../decisions/ADR-050.json)

**Decision** The player can put one boulder into the ring patch, grab it and fling it. It is a smooth ball of the same ice, 5 to 30 particle radii large. It ploughs through the ring, is slowed by what it hits, and stays as a small moon. Zach approved this on 22 December 2026, after a trial on the processor and a design page (docs/BOULDER.md), with flat throws only at first. A step is divided into as many moves as it takes for the boulder to go at most 1.26 particle radii in each. In every move the particles' whole paths are tested against the boulder, and contacts are resolved. What a particle gains, the boulder loses, added up so that the same throw gives the same bits. The particles' pull on each other is still worked out once a step. Without a boulder the patch does what it did before, to the last bit. For the first three seconds after a throw time runs slowly, and the view goes along and rises. The picture keeps 60 frames a second. Where a throw is too much for the card, time runs slower and the screen says that the boulder is the reason.

**Why** In the trial, moves of 1.25 radii gave the boulder's slowing and the spray within 5% of much shorter ones, and moves of 2.5 slowed it 12 to 24% too fast. The contacts between particles set that limit, so testing only the boulder more often would not help. The pull between particles hardly changes within a step, and is what costs most. The boulder's own pull is added particle by particle, because its mass would overflow the mesh's 16-bit counters. From low down nobody can tell the lane from the gaps between clumps. From above it is plain for two or three seconds, and a view that rises invents nothing.

**Alternatives** All steps shorter: simpler, but the pull would be worked out three times as often, which 2 million particles cannot afford. Short moves only for particles near the boulder: needs a second grid and care at its edge, to win a tenth of the speed of time for about two seconds. A boulder made of many particles, or particles of different sizes: a different contact model, and the grid is made for one size. Throws from above: the kernels can do it, but they leave a hole and not a lane, and make a quarter as many particles fly. Letting the boulder vanish when it is slow: it would take away the gap that a large one clears. Colouring the lane: invented.

**Limits** No accuracy claim. One boulder at a time, thrown flat. It never breaks, turns, rubs or sticks. Particles in its place are moved elsewhere when it enters, and every copy of the patch has one. The trial had 60,000 particles, and REBOUND checked it without gravity only. Ice thrown above the mesh's layers feels the ring's pull at their end, which is off by up to 2% of all the pull there. A patch with a boulder cannot be saved and replayed.

**Revisit** If throws from above, several boulders or particles of different sizes are wanted, if time runs at less than 0.8 of the speed during a throw at 300 with 2 million particles on an RTX 5060 Ti, or if patches are to be saved and replayed: then the throws are part of the record.

**Depends on** [ADR-042](#adr-042) · [ADR-047](#adr-047)

**Used by** [ADR-073](#adr-073)

**Evidence** [boulder-results.txt](../research/notes/boulder-results.txt) · [boulder-game-results.txt](../research/notes/boulder-game-results.txt) · [boulder-game-results-2.txt](../research/notes/boulder-game-results-2.txt) · [boulder-game-results-3.txt](../research/notes/boulder-game-results-3.txt) · [boulder-game-results-4.txt](../research/notes/boulder-game-results-4.txt) · [boulder-game-results-5.txt](../research/notes/boulder-game-results-5.txt) · [boulder-game-results-6.txt](../research/notes/boulder-game-results-6.txt)

### ADR-051

**An asteroid is stored as its orbit, and steps near a planet or star go about that body** · 2026-12-22 · provisional · [record](../decisions/ADR-051.json)

**Decision** The solar system's asteroids get a kernel of their own. An asteroid that goes about the Sun is six 32-bit whole numbers: 1/size, the oval as two, the tilt as two, and where it is on its orbit. A step along the orbit is one addition to the last. The planets pull once a step of 65 days, and what a pull does to the orbit is worked out exactly, as a change. A step that brings an asteroid within a planet's or star's Hill radius goes about that body instead. Such an asteroid, and one that leaves the Sun, is stored as place and speed measured from the body it goes about, so nothing is dropped and what a star takes along stays with it. A seventh word says how the other six are to be read, and whether half a pull is still owed. The whole belt takes shorter steps, down to a day, while a star is near or a heavy planet is moved far in. The ring keeps its kernels and its bits.

**Why** The ring's kernel in f32 opens a false gap at 2:1 within a million years, because rounding shifts orbit sizes (research/notes/asteroid-belt.md on claude/asteroid-belt-56b016). Stored orbits cannot drift but by what the planets do. The ring's method also throws out asteroids that pass close to Jupiter and really stay. On the CPU both cures work together, in f32 and with tilted orbits (research/notes/orbit-kernel.md). It needs 28 bytes an asteroid, six less than a ring particle, and allows tilts, which the ring does not have.

**Alternatives** Places with double the digits: twice the memory or more, and slower. The ring's kernel with a correction for the drift: it cures one resonance at a time and needs to know how each card rounds. Changes of the orbit to first order, as in the trial for docs/SOLAR-SYSTEM.md: less to compute, but wrong for the large pulls near a planet, where the squares count. Dropping what leaves the Sun: it loses an eighth of the belt when a star passes, and with it the best part of the picture. Shorter steps only for asteroids near the star: the others feel it too, and the rings of the belt come out further off (measured in the note).

**Limits** No accuracy claim. Orbits more oval than 0.95, turned over by more than 120 degrees, or smaller than 0.65 au are stored as place and speed, and those can drift. Asteroids do not pull at anything and do not collide. The inner planets count as part of the Sun. At most eight bodies. Nothing is known about other cards than an RTX 5060 Ti.

**Revisit** If a million years on the card show a gap that f64 does not have, or if the kernel takes more than 0.12 ns an asteroid and step on an RTX 5060 Ti. When comets or asteroids that cross the Earth's orbit are wanted: they need shorter steps. When more than eight bodies are.

**Depends on** [ADR-040](#adr-040)

**Used by** [ADR-052](#adr-052) · [ADR-054](#adr-054) · [ADR-057](#adr-057) · [ADR-063](#adr-063) · [ADR-069](#adr-069)

**Evidence** [orbit-kernel-results.txt](../research/notes/orbit-kernel-results.txt) · [orbit-kernel-results-2.txt](../research/notes/orbit-kernel-results-2.txt) · [orbit-kernel-results-3.txt](../research/notes/orbit-kernel-results-3.txt) · [orbit-kernel-results-4.txt](../research/notes/orbit-kernel-results-4.txt) · [orbit-kernel-star.png](../docs/images/orbit-kernel-star.png)

### ADR-052

**A belt's run is its start and what the player did, in a file kind of its own** · 2026-12-22 · provisional · [record](../decisions/ADR-052.json)

**Decision** A run of the asteroid belt is recorded as its start (seed, count, Jupiter's place, the bodies in full, a date if there is one) and a list of what the player did, each with its tick: a body put in, moved or thrown, weighed, taken out. A body that ends by itself is in the list too, as a check. Steps are not recorded, because their length follows from the bodies and the numbers do not depend on how steps are put together. The file starts with COSMOSBT and has its own version, a checksum over all of it, limits on every count, and hashes of the start and of the end. The ring's program and this one refuse each other's files by name. Going back restores the nearest of a few moments kept on the graphics card and steps from there. Playing on after that shows again what came after; only something new drops it. A file that is opened is a run at the beginning of its record, so it can be gone back in and changed like any other.

**Why** The ring's record has to hold every batch of steps, because a ring's numbers depend on them. The belt's do not (ADR-051), so its record is shorter, any place between two steps can be reached, and it stays right when frames or speed change. The planets are stepped on the processor with + - * / and square roots only, and take the same path to the last bit in debug and release builds. The start used the platform's sine and logarithm, which differ in the last bit between libraries in about one value of six; it now uses the project's own, so a Windows update cannot make a saved run unplayable. A moment costs 28 bytes an asteroid, which leaves room for several beside 50 million on a 16 GB card.

**Alternatives** Another version of the ring's format: programs already released would say only that the version is unknown, and almost no field is the same. Recording batches or step lengths as the ring does: larger, and it adds something that can disagree with the bodies. Going back by replaying from the start, as the ring does (ADR-041): no extra memory, but at 50 million it takes seconds for every few decades once a star has passed. Dropping what came after as soon as the player plays on, as the ring does: a player who only wants to watch the throw again would lose the rest. Steps of any smallness when two bodies come close: exact, but such a pass can take hours, so a step is given up after 10,000 parts and the run ends there, at the same step in every replay.

**Limits** No accuracy claim. A long run does not always end in the same bits, not even on the same card with the same build. After some seconds of use the driver (NVIDIA 621.47, RTX 5060 Ti) runs a second version of the kernel for about a third of a second, or for good. It always gives the same other result: 0.9% of a million asteroids differ after four steps, nearly all by one in the last place, with any number of bodies. Runs of 60,000 steps from one start were the same for 38,500. Runs of some hundred steps have always been the same, up to 10 million asteroids. A record holds what the player did exactly, so a replay shows the same throw and the same arms, and in a long run some asteroids are elsewhere. The window compares the hash whenever the end of a file is reached and says so if it differs. Pinning every product and sum of the kernel, so that no compiler can fuse or reorder them, did not cure it (branch claude/belt-pins-trial): the same two results stay, so divisions and square roots are what is left, which Vulkan lets a driver round loosely. The checksum guards against accidents and not against forgery; forged files are refused by the other checks or stopped when the bodies do not do what the file says. Most 65,536 changes, eight bodies, 134 million asteroids, 190 million years. On a card with no room for a moment, going back makes the belt again, which takes seconds. The belt, the star and the planets' places are made up.

**Revisit** First: divisions and square roots worked out so that the driver's own only give a first guess, each corrected with one fused step to the nearest number. Then examples/belt_rounding.rs must count nothing, for each number of bodies, before exact replays are promised. When the real belt or a date comes in: that is another kind of start, with a version of its own. When asteroids pull or collide. When a kept moment could be made smaller, or players wait for going back at 50 million.

**Depends on** [ADR-040](#adr-040) · [ADR-041](#adr-041) · [ADR-051](#adr-051)

**Used by** [ADR-054](#adr-054) · [ADR-057](#adr-057) · [ADR-063](#adr-063) · [ADR-069](#adr-069)

**Evidence** [belt-replay-results.txt](../research/notes/belt-replay-results.txt) · [belt-replay-results-2.txt](../research/notes/belt-replay-results-2.txt)

### ADR-053

**A moon may be pushed while it is farther out than 1.0** · 2026-12-22 · accepted · [record](../decisions/ADR-053.json)

**Decision** A player can push a moon that is on its way, with an arrow that is added to the motion it has. Until now a run file took a move only from a place between 0.45 and 1.0. In format 5 a move may start farther out, if the new orbit comes within 1.1 of the planet. That number is a limit of the game: it keeps moons near the ring and claims nothing about how right a run is. The other limits of ADR-038 stay: an eccentricity of at most 0.3, no closer than 0.45, and forwards only. The farthest place is 2.04; a throw from 1.0 reaches 1.86. Moons that are added, and those a run starts with, still have to be within 1.0, and so does one that is dragged or thrown by hand. Formats 1 to 4 take no such move, neither when read nor when recorded. Zach asked for pushes beyond 1.0 on 22 December 2026.

**Why** A moon thrown forwards from 0.7 as hard as allowed spends about 60% of its time beyond 1.0, and just there a player wants to correct its path. The limit is 1.1 and not 1.0 because the ring's own moon starts at exactly 1.0. Pushed ahead from there, its orbit only just comes within 1.0, and with that limit every push that lifts its closest point would be refused, such as one towards the planet while it still moves out. Every new run in which a moon was moved is in format 5 already, because its tracers take steps about the moons or splash off them. Version 0.2.0 refuses such a file by its format number and says so. If older formats took the move, version 0.2.0 would open the file and stop at an error about a radius.

**Alternatives** Leave it: the player waits, on most strong throws for more than half of the time. Store the push and give it once the moon is back within 1.0: what is drawn would not be what happens. A new format number for it alone: not needed as long as no released version writes format 5. A limit of 1.0, as first built: tight for the ring's own moon. 1.07 would keep every moon within 2.0, from where on an unbound particle counts as lost; that can concern only the few that pass such a moon out there, so the rounder number was taken. No limit on the near point: with one push after another a moon could wander off for good.

**Limits** Exploratory like every throw. None of the cases of EXP-055 has a moon that was pushed beyond 1.0, so the program does not quote its levels for such a run and says that only one mass was tried. A push is recorded at the last step boundary. A moon that was at 1.0 when it was pushed can be up to 0.05 farther out there, so for this only a push from beyond 1.05 counts. The moon keeps its place on screen, but the ring's present step is worked out anew from that boundary, so the few particles that meet the moon in that very step can change place at once. While a moon's orbit stays outside 1.02, the line at the top of the screen says that it has left the tested range of orbits. A moon on a round orbit at exactly 0.45, the closest a drag can put it, can only be pushed straight forwards: any other way its path would dip below that. The screen says why. A moon from 1.1 to 2.04 added no error that could be measured, with steps about the moons and with solid moons (research/notes/pushed-moon.md). The card agrees with the processor over thirty rings; one of them alone was off by 0.54 points, which was chance (research/notes/pushed-moon-card.md). The distance within which a tracer is marked is still that of a moon at 1.0 at most. The ring ends at 0.85, so this changes nothing there.

**Revisit** Once a released version writes format 5: any wider rule then needs a new format number. Also if moons leave the ring's plane (ADR-049), or if players miss drags and throws beyond 1.0.

**Depends on** [ADR-038](#adr-038) · [ADR-040](#adr-040) · [ADR-046](#adr-046)

**Evidence** [pushed-moon.md](../research/notes/pushed-moon.md) · [pushed-moon-card.md](../research/notes/pushed-moon-card.md)

### ADR-054

**A flight's place is a body and an offset in f64, and all pictures share one reversed depth buffer** · 2026-12-22 · provisional · [record](../decisions/ADR-054.json)

**Decision** The camera of the solar system belongs to a body and moves with it. Its place is that body and an offset, in f64, and the graphics card is only told what is measured from the camera: bodies as places from the eye, asteroids by taking the eye from each before it is projected. A flight's speed follows the distance to what is near: a tenth of the way ahead is left after each second. A run can start on a real day; the giants are its bodies, where JPL's table has them, and Mercury to Mars and the Moon are drawn from the table and pull at nothing. Time slows by itself near a planet, to no faster than a moon at the camera's distance goes round in 12 seconds, and as soon as one sets out for it. None of this is in a run's record. Depth is 1 close by and 0 at infinity in every picture, as the ring patch had it, and a place draws into a pass that is opened for it instead of owning the window.

**Why** An f32 is good to 285 km at Neptune, so a camera there would shake. Taken from the eye first, the f32 projection was within 0.002 pixels of f64 for every body, what the card drew within 0.09, and an asteroid 7.8 million km away within 0.1. Reversed 32-bit depth keeps its digits from 100 m to infinity, so nothing has to be cut into ranges. The kernel takes eight bodies and the player needs some for stars, so only the four giants are in the run; the inner planets change the belt less than a step of 65 days can follow. The clock has to slow at the start of a flight and not only on arrival, or Mercury would go round the Sun a dozen times on the way and the view with it. The record already had no speeds in it (ADR-052), so the same run gives the same bits however one flies; a test flies through one and compares. Opening one pass for all places is what a ring at Saturn beside the belt will need.

**Alternatives** The camera's place in f32 with the world moved now and then: jumps, and two places at once. Doubles on the card: slow or missing on many. Two draws for near and far with a depth range each: more passes, and a seam. Stopping the clock at a planet: from Saturn, Jupiter visibly moves. Slowing it everywhere near the Sun too: one could not wait there for a star. All nine planets in the run: no room for stars. Stepping the inner planets on the processor as weightless bodies, so that a star moves them too: possible later at some 0.04 ms a year of run, but going back would need their state as well. Hiding asteroids behind a planet in the kernel, as the ring does: not needed, because no asteroid that could be told from others is ever between the camera and a disc.

**Limits** No accuracy claim. Mercury to Mars and the Moon stay on their table orbits whatever is thrown, and the Moon is a mean ellipse, off by up to 2 degrees. After 2050 the orbits keep the shape the table gives them then. The giants start on the table's ellipse, off by up to 10 arc minutes by JPL's own account. Colours are plain and by eye. An asteroid's own place is good to some 100 km, so one nearer than about 200,000 km would move in steps. The belt's years are 0.1% longer than real ones, so its bar counts dates by a unit of its own. Seen from inside, asteroids are dimmed by a rule made for looks.

**Revisit** When the real belt and the maps come in. When the ring at Saturn opens in place (step 4 of docs/FLIGHT.md), which adds a second place in one picture and one owner for graphics memory. When someone throws a star at Earth and wonders why it stays.

**Depends on** [ADR-051](#adr-051) · [ADR-052](#adr-052)

**Used by** [ADR-056](#adr-056) · [ADR-057](#adr-057) · [ADR-059](#adr-059) · [ADR-063](#adr-063) · [ADR-068](#adr-068) · [ADR-069](#adr-069)

**Evidence** [flight-build-results.txt](../research/notes/flight-build-results.txt)

### ADR-055

**A star up close is a temperature for every place, painted ahead onto six pictures around it** · 2026-12-23 · provisional · [record](../decisions/ADR-055.json)

**Decision** A star is drawn as a body in any scene from a temperature, a radius and a list of spots (crates/cosmos-viewer/src/sun.rs, shaders/cosmos-sun). Every pixel gets a temperature: darker towards the edge by Eddington's formula, with spots, grains and what a hydrogen filter shows. A table turns it into light and colour. Net, fibrils, bright ground and dark threads are painted onto a cube map in equal angles, a few tiles a frame, and a texel holds two moments, so that the picture slides from one to the next. Grains are a square that repeats, laid on the star in patches that are each turned another way. Both are read with slanted samples, which is what keeps them calm at one sample a pixel. Dark threads and clouds at the edge are the same thing: sheets that take away light before the star and glow beside it. Loops follow the lines of the spots' field. A Wolf-Rayet star has a shader of its own that steps through its wind. A slow card takes smaller pictures and works the surface out in fewer pixels, by the time it was measured to need. The shaders are a crate of their own, and the scene's other passes are left alone.

**Why** The trial (research/notes/flight.md) took some 26,000 operations a pixel. Painted ahead, a pixel of the filter's picture is one look into a map, and the work is spread over a minute of the star's time. The map also has smaller sizes, which formulas in a pixel do not: the trial needed nine samples a pixel, this needs one. Patches of grains meet without the seams or the stretching that the faces of a cube would give them. Two moments in a texel cost nothing to read and leave no seam in time. The numbers of the page are measured on the card by tests: edge, grains, spots. Measurements and pictures: research/notes/sun-up-close.md.

**Alternatives** Everything worked out in each pixel, as in the trial: 5 to 9 ms by the page's estimate, and it shimmers with one sample. A finished map loaded from a file: no life in it, and Zach wants formulas and no downloads. Three maps with one moment each, blended: a quarter less memory, but two slanted looks a pixel. Grains worked out in each pixel: they cannot be made smaller for the distance, so they flicker. Clouds that always turn their broad side to the camera, as in the trial: they would turn along when one flies past. Shaders added to cosmos-draw: its compiled file is changed on several branches at once.

**Limits** Decoration: nothing here is simulated, no simulation is read, and what a click on the name says has to stay true. The strength of the filter's picture, the brightness of loops and flares, how often flares come, and which spots there are are made up. Colour and contrast after the temperature are stronger than real. No camera below 35,000 km above the Sun: the map is too coarse there. A star's pictures take about 160 MB of graphics memory on a quick card and 40 MB on a slow one, and 34 MB of noise are shared by all stars.

**Revisit** If a frame of it takes more than 3 ms at 1080p on an RTX 5060 Ti, or if graphics memory runs short beside belt and ring. When a flight should go lower. When Zach finds that it does not look alive.

**Depends on** [ADR-002](#adr-002)

**Used by** [ADR-056](#adr-056) · [ADR-062](#adr-062) · [ADR-068](#adr-068) · [ADR-071](#adr-071)

### ADR-056

**Planets wear real maps on a cube, small ones in the program and sharp ones in files beside it** · 2026-12-23 · provisional · [record](../decisions/ADR-056.json)

**Decision** Each planet and our Moon is drawn from pictures of it, on a cube whose texels all cover the same angle, as the Sun's are (ADR-055). A texel's direction is the way that is up there, also on a flattened body. A map has up to four layers: colour, how steep the ground is to the east and north, clouds, and lights at night with water. On disk they are JPEG in one file for each body with a checksum over all of it; on the card BC7, BC5 and BC4 with smaller sizes, packed by our own code on other threads. The program carries one of 256 pixels a face for every body, 1.5 MB. Sharp ones, up to 2,048 a face and 35 MB together, are files in a folder beside it: a body asks for its own when its radius passes 7 pixels, at most 6 MB go to the card in a frame, and what was not near for a while gives its place back. The files are made from the archives' own by a tool in this repository (examples/planet_maps.rs) that refuses any other file, and are not kept in the repository: a list of their checksums is, and the packaging script takes only those. Which way a body is turned follows the IAU's numbers of 2015. Light is thrown back by a rule for each kind of ground, relief only changes how bright a slope is, and Earth's air is one scattering over its true height. One click away the program says what is measured, what is drawn, from when and in whose colours. Sources and terms: docs/PLANET-MAPS.md.

**Why** A cube has no seam at the date line and no pinched poles, needs a quarter fewer texels than a flat map as sharp at the equator, and its six faces unpack side by side. Slopes instead of heights: heights in 8 bits make steps, in 16 bits they neither filter everywhere nor pack well, and the shader needs only the slope. East and north as axes for the slopes have no edge between faces; at the poles themselves, where they turn, slopes are left out. JPEG on disk and BC on the card: BC7 of the same maps would be ten times the download, and unpacked pictures four times the memory. Packing on arrival costs about a second of other threads. The download was to stay under 55 MB with 18 taken, and maps in the repository would stay in its history for good. For the giants Hubble's OPAL maps are the only ones that come as measured light in single filters, so their colours can be worked out as an eye would see them, and they are from this year and last. Measurements and pictures: research/notes/planet-maps.md and planet-maps-results.txt.

**Alternatives** Flat maps in longitude and latitude, as they come: a seam and pinched poles to hide, and more memory. Ready-made textures from websites: easier, but their terms or their invented parts are unclear, and nobody could say what is measured. Maps inside the program or the repository: one file less, but 35 MB in every clone for good. WebP or AVIF instead of JPEG: a third smaller, but a new decoder that reads files from disk. Basis Universal: made for this, in C++. Tiles of a pyramid as in map services: sharper close by, and much more to load and to go wrong; needed once somebody wants to fly low. Heights with rays that march through them: mountains on the edge and long shadows, for later. Hubble's Jupiter of December 2025 instead of Cassini's of 2000: newer and measured, but far paler and less sharp; it lends its colours instead.

**Limits** No accuracy claim beyond where places are: marks on maps were drawn within 0.3 pixels of f64. Mars' colours are by eye, Venus' clouds are drawn, the sea's colour is by depth, gaps are filled from their surroundings. Clouds, snow, ice and storms do not change. Jupiter's and Neptune's clouds drift by the longitudes used here, so a spot is not where it would be today. Closer than about two radii a pixel of the screen is finer than the maps, and they get soft; we invent no detail. No shadows of mountains, of moons or of the ring. The brightness of each body is chosen for itself.

**Revisit** When Saturn's ring is painted, whose shadow falls on it. When someone wants to fly lower than a third of a radius, which needs tiles and real heights. When moons get maps: the same files will do. When a frame past a planet takes more than 2 ms at 1080p on an RTX 5060 Ti.

**Depends on** [ADR-054](#adr-054) · [ADR-055](#adr-055)

**Used by** [ADR-059](#adr-059) · [ADR-064](#adr-064) · [ADR-070](#adr-070)

### ADR-057

**The belt opens with every known asteroid, from a file of our own that a run names by its checksum** · 2026-12-23 · provisional · [record](../decisions/ADR-057.json)

**Decision** The belt starts with the real asteroids: the orbits of the Minor Planet Center that are good enough, 1,462,378 of 1,602,935. An orbit is shown if its uncertainty class is 6 or better and if, by that class and the day it was last seen, it is no more than 1 degree off along its orbit. They are brought from the day of their elements to one day, that of our file, with the pull of all eight planets, and packed into 10 bytes each. A run that starts on another day brings them there again as it loads, in steps of 16 days that are cut near a planet, with nothing but + - * /, square roots and our own sine, so that a file and a day give the same bits everywhere. The start is then measured from the middle of the Sun and the four inner planets, and orbits are made smaller by two millionths, because in the run only the giants pull. A run of real asteroids is a second kind of start in the same file format; it names the asteroid file by its checksum and is refused with another. Made-up belts stay, with their bits, for larger counts, and are never put together with real ones. Forty asteroids with a name are not on the graphics card but take the same steps in f64 on the processor, so that one can fly up to them.

**Why** Zach wants every known asteroid where it is. The gaps, the clouds at Jupiter's sides and the belt beyond Neptune are then there without anybody putting them in. Classes 7 to 9 are seen for days or weeks: their sizes are off by more than a percent, and they would fill the gaps with asteroids that are not there. Bringing them to the day of each start on the processor and not on the card keeps a saved run playable on another card, whose rounding differs. It takes about a second, and three when the start is a year later. Measured from the Sun alone, an asteroid's speed holds the 0.1 m/s with which the Sun goes about the middle of the inner planets; those do not pull in a run, so the error stays and grows: half of the 34 compared were 62,000 km off after five years, and 15,000 with the middle taken out. Rounding the file to 5,000 km is a five-hundredth of a pixel from where the belt opens. The card's f32 is good to some 100 km, too coarse to stand beside Ceres, which has a radius of 470.

**Alternatives** All 1.6 million orbits: more, but one in eleven is not where it would be shown. JPL's database of small bodies: no terms stated, and the same orbits for the most part. Copies of each beside it to fill up 10 or 50 million: planned in docs/SOLAR-SYSTEM.md, left out because a mix is hard to say honestly on the screen. Elements at their own days and Kepler's ellipse alone: Ceres would be more than 5,000 km off after half a year. Stepping to the start's day on the card: faster, but other bits on every card. The file inside the program or the repository: 15 MB in every build and in git's history for good. A finer file: one more digit for all five numbers costs 0.9 MB and shows nowhere. Reading named ones back from the card each frame: it waits for the card, and they would shake.

**Limits** No accuracy claim. Compared with JPL Horizons at 34 objects and 5 days only. Badly known asteroids are millions of kilometres off, and nothing on the screen tells which. Earth, Mars and Venus pull at nothing during a run, so whatever passes close to them goes on wrongly: Apophis after April 2029. A file is good for starts within 20 years of its day. How bright an asteroid is drawn follows its size only loosely, for looks. Diameters beyond Neptune are from Wikipedia's articles. Comets are not in it. A new asteroid file makes runs of the old one unplayable in that version.

**Revisit** When a release needs a newer file and old runs should still play: then ship both, or keep the old one for download. When Earth is to pull. When players ask what a point is: the file has no numbers but for those with a name. When Rubin's discoveries make the file much larger than 15 MB.

**Depends on** [ADR-051](#adr-051) · [ADR-052](#adr-052) · [ADR-054](#adr-054)

**Used by** [ADR-069](#adr-069)

**Evidence** [real-belt-results.txt](../research/notes/real-belt-results.txt) · [real-belt-gaps.svg](../docs/images/real-belt-gaps.svg)

### ADR-059

**Saturn's ring is a map of its ice, and each pixel works out its light** · 2026-12-23 · provisional · [record](../decisions/ADR-059.json)

**Decision** Saturn's ring is drawn from how thick its ice is, by distance and by angle, never from a picture of a ring. Today's ring has one angle and 8,192 distances of 12 km, and each kilometre by itself for close by; a map of 2,048 by 2,048 that particles have filled can take its place (`BeltMode::fill_ring`), and today's comes back the same way: what the ring is now is one value (`ring_draw::RingNow`) that the picture, the wheel, the mist, the names and the words all ask. How bright the ice is and its colour go by distance alone. Thickness is Cassini's, from a star behind the ring; brightness is Voyager 2's, from the side in the Sun; what gets through dense parts is Voyager 1's, from the other side; colour is Hubble's. Every number is from NASA's or MAST's own archive, 204 kB in the program, made by a tool in this repository (examples/saturn_ring.rs). Light follows the formula for many small pieces that shade each other, both sides by the same one. A pixel is a stretch of the ring's plane, which is cut to where there is ring and looked at in up to eight places. The ring is drawn after Saturn and after all that is seen through it, and works out by itself where Saturn stands before it. Saturn's shader reads the same map for the ring's shadow. The numbers of Saturn's six largest moons are a fit of ours to JPL's Horizons. A flight to Saturn ends over the side in the Sun.

**Why** Step 4 of docs/FLIGHT.md opens a door from this ring into one of particles and back, so both need one formula and one kind of map; a finished picture could not take a hole that somebody tore. A ring seen from above, from below, against the light and from its edge looks entirely different each time, and one map with a formula gives all of these: from the bright side and a star alone it gave the C ring's dark side as 0.0167, and Voyager 1 had measured 0.0184. An even spread of places in one over the distance is even for the eye, so nothing flickers near the ring's plane, and the shader needs no case for it. One slice through the ring from one star keeps edges of a kilometre; the mean of several would blur those that are not round. The Sun stands only 9 degrees over the ring now, and what a camera sees from the north is the dark side: so the end of the flight is chosen by the Sun and not by the ecliptic. Checks and pictures: docs/SATURN-RING.md and research/notes/saturn-ring.md.

**Alternatives** A ready texture of the ring with a transparency, as most programs have: one look for every light, and unclear terms. The colour mosaics of Cassini's camera team: beautiful, but stretched by hand, and only the side they were taken from. The mean of many occultations: less noise, soft edges. Thickness times brightness in one texture: then neither shadow nor the dark side can be right, and particles bring no brightness. A mesh with a texture: it breaks into steps near its plane and at the horizon, and needs the depth buffer cut in two beside Saturn. Drawing Saturn and ring in one shader: fewer passes, but the ring is wanted without Saturn's pixels, and by itself in step 4. True exposure on the side in the Sun: honest, and dull beside Saturn; the words say what was done.

**Limits** No accuracy claim. The ring is the same all round: no spokes, no oval B ring edge, no phases of waves, no knots in the F ring; no rings D, E and G. The side in the Sun is exposed like film, colours are stronger than Hubble's, and the night side is exposed up to eight times longer. How the ring glows against the light is by eye. A star behind it was seen from 67 degrees over the ring; from low angles clumps let through more than the formula says. Grooves finer than a kilometre are made up. Far away, where Saturn is three pixels in radius, the ring has 30% less light than it should. Mimas may be 1.1 degrees from its true place, and before 1950 or after 2100 nothing was compared.

**Revisit** When the ring of particles opens in place (step 4 of docs/FLIGHT.md): it fills this map, brings the angle of its first column, and needs smaller sizes made on the card if it is to change in every frame. When a frame with Saturn and its ring takes more than 4 ms at 1080p on an RTX 5060 Ti. When someone wants spokes or the ring from another year.

**Depends on** [ADR-054](#adr-054) · [ADR-056](#adr-056)

**Used by** [ADR-063](#adr-063) · [ADR-064](#adr-064) · [ADR-070](#adr-070)

**Evidence** [saturn-ring-results.txt](../research/notes/saturn-ring-results.txt)

### ADR-060

**A black hole that spins: light by Kerr's separated equations in 1/r and a direction, an accurate look first, a movie look behind a switch** · 2026-12-23 · provisional · [record](../decisions/ADR-060.json)

**Decision** For every pixel the shader follows light back from the eye by u'' and n'': u = 1/r, n a unit vector, by the clock that takes Kerr's radius and latitude apart (Carter 1968, Mino). Both equations are polynomials, so nothing happens at the poles, at the horizon or where a ray turns around. Frame dragging and the light's delay are two sums, from which the part that blows up at the horizon is taken out and added again as a formula of the radius. The same two equations with one more term move the pieces of a torn star. The eye is a frame of four vectors in Kerr and Schild's coordinates, worked out in f64: it may hover, go around or fall through the horizon, and aberration comes by itself. Stars are looked up by the pixel from a grid of the sky. The disc is that of Page and Thorne, its temperature from mass, spin and inflow, its colour from the CIE's curves. The accurate look is the default. Its light goes through a camera at the end, with a switch for the bare picture: 4.5 times the light that makes the disc white but for the brightest 2% of what is seen of it, the contrast of slide film (1.5), a shoulder for each of the three colours, and the glare of an eye by Stiles and Holladay's 10 E / t^2. The slider for the exposure is the only one. Since 25 December the accurate look opens on a giant of 40 billion Suns at 1% of its most light, without spin, whose disc is cut at 90 GM/c^2 and seen from 80; before it was a quasar, whose disc is white all over. Each look keeps its own edge of the disc, and the movie look opens as before. The movie look keeps the trial's colours. The screen always says which is on. A fall takes steps of at most a tenth of its radius and ends a little above the inner horizon, or at 0.1 GM/c^2 without spin, and the screen says so. While the eye falls the view turns up with the edge of the darkness, at most 30 degrees a second, until the player looks around. The map of the disc's pattern keeps 16-bit floats. The reference (crates/cosmos-reference/src/kerr.rs) uses other equations, other coordinates and another method.

**Why** Measured in EXP-060. A ray takes about 20 steps where the trial took 30, because longer steps turned out to be enough, and is right to some thousandths of a pixel in f32. A step costs more than the trial's: eight numbers and two sums instead of four and one. The usual ways do worse: the first-order equations need a sign for each root and lose digits where a ray turns, Boyer and Lindquist's coordinates fail at the poles and the horizon, and Hamilton's equations in Kerr and Schild's take more arithmetic a step.

**Alternatives** Elliptic functions for each ray: fewer operations, but f32 fails near the edge of the shadow, and steps are needed anyway for the falling star. Hamilton's equations in Kerr and Schild's coordinates on the card: the reference does that. A table of directions made ahead: three numbers instead of two once the hole spins, anew for every move of the eye. A painted accurate look with gentler contrast: then it would not be one. No camera, the light straight to the screen, as it was at first: true, but an even, pale blue sheet that does not look like light, because a screen cannot blind. A lens that spreads 3% and a curve that is straight up to half of white, taking 2.2 times the light: still a pale sheet. Contrast for each colour by itself, as real film has it: the discs get bluer than any hot body is. A meter for the very brightest point: a line as thin as a hair at the inner edge then makes the view of a falling eye dull. A map of the pattern with 8 bits, as it was: half the memory (44 instead of 89 MB), but its thinnest gas already hides half of what is behind it, so holes in the movie look's disc had hard edges. The giant's disc drawn to 200 GM/c^2: as good to look at, but only the most favourable viscosity would hold it together so far out (research/notes/disc-edge.md). More exposure, by a fifth to a half: more blinding, but the two sides differ by 2.6 and 2.0 times where the truth is 3.1.

**Limits** An ideal, flat, opaque disc with nothing above it, inside its edge or around it. No light that the disc throws on itself. No gas dynamics: streams of a torn star pass through each other. The disc's pattern, its outer edge and the Milky Way are made up; the giant's may end sooner than at 90 GM/c^2, by one estimate at about 20. The camera is a choice of ours: its exposure and shoulder have no source, and its glare is used closer to the light than it was measured. Two cards measured. Below the inner horizon the program stops. Without spin it stops at 0.1 GM/c^2 because light from below 0.07 needs more than the shader's 400 steps.

**Revisit** If a gate of EXP-060 fails on another card. When crashing gas is wanted (its own study). If light that the disc throws on itself is wanted: it adds most at spins near 0.998. If somebody who knows the field finds a mistake. If somebody measures how viscous such discs are: then the giant's edge can follow from it. If screens that are much brighter than white become usual: then the shoulder can start later.

**Depends on** [EXP-060](#exp-060)

**Evidence** [one-game.md](../research/notes/one-game.md) · [disc-edge.md](../research/notes/disc-edge.md)

### ADR-062

**A grade above the others for the Sun: gas that is stepped through, and a film drawn with the same shaders** · 2026-12-23 · provisional · [record](../decisions/ADR-062.json)

**Decision** The grade "Extreme" of the star (key X in --sun, off by default) has shaders of its own for everything except what is painted ahead: shaders/cosmos-sun/src/extreme.rs and camera.rs, crates/cosmos-viewer/src/sun_extreme.rs. Clouds, jets and an eruption are one volume that a line of sight steps through. It is long steps where nothing is, because six pictures around the star say how far the nearest cloud is, and an eruption knows its own shape. They hide each other and what is behind them, and are lit from below and by the loops, which are up to 24 lights that also shine on the ground. Loops are strips as before, 2.25 times as many, with gas that flows and drops that fall. A picture is drawn once or twice in a window and 14 times in a film, each time from another place in the pixel and another moment while the shutter is open. Exposure, light that spreads and the curve from light to colour are a pass of their own. The film mode (--sun-film) draws shots, which are functions of the second, in pieces of a second that can be gone on with, into ffmpeg.

**Why** The other grades are done, measured and liked. Shaders beside them leave their pictures the same to the last bit. A volume is what gives clouds a front and a back when one flies past, which sheets do not. Stepping is only affordable with the pictures of distances: most lines of sight pass nothing. Several samples as several pictures need no code of their own for each part, and give a film the blur of motion for nothing. A film in pieces fits into short turns on a shared card. Measurements and pictures: research/notes/sun-extreme.md.

**Alternatives** More sheets for each cloud: cheap, but seen from their end they are lines again. A volume of texels around each cloud: 100 MB and more for threads this fine, and nothing in it moves. Samples of earlier frames used again (temporal antialiasing): smears drops that fall and threads that turn, and the same time would no longer give the same picture. Finer noise, 192 to 320 texels a side instead of 128: looked the same and cost half as much again or more. The eruption as a simulation of particles: a real one has fields, which we do not have.

**Limits** Decoration, as ADR-055. An eruption is a shape that grows after a formula, not a solution of anything. Jets and threads are a few times thicker than real ones, because a pixel is. In a window gas has a quarter of the pixels and one or two samples, so it is softer than in a film. No Wolf-Rayet star. A star costs some 60 MB of graphics memory more.

**Revisit** If a frame takes more than 10 ms at 1440p on an RTX 5060 Ti. If the grade should become the usual one. When a simulated field exists that loops and eruptions could follow.

**Depends on** [ADR-055](#adr-055)

**Used by** [ADR-068](#adr-068) · [ADR-071](#adr-071) · [ADR-072](#adr-072)

### ADR-063

**Saturn's ring opens in place: a second kind of start, a map both ways, one owner for memory and a journey file** · 2026-12-23 · provisional · [record](../decisions/ADR-063.json)

**Decision** Near Saturn one click turns the painted ring into one of particles in half a second, at the same place, camera and date, and back. (1) Saturn's ring is a second kind of start (`RingKind::Saturn`, `cosmos_core::saturn`): particles lie where Cassini measured the ice, kilometre by kilometre from 74,000 to 139,000 km, each for the same area of ice. Its unit of length puts the A ring's edge at 0.85, where the standard ring ends, so distances, masses and throws feel the same. The standard ring keeps its bits and its kernels their text. Run formats 4 and 5 name the kind and a checksum of the measurement; older ones refuse it. (2) Paint and particles share one light formula. The picture takes the counters that the ring's own kernels fill and works out per pixel how much ice lies there. On the way out a new small kernel counts the particles into a map of up to 4,096 distances by 1,024 angles, to 300,000 km (fewer and fewer of them from 240,000 on, so that it has no edge), that goes to the card in parts. (3) Whoever goes in swaps the window over: the ring's run, panel and camera take the place of the old ones, and the belt waits, its planets worked out on the processor alone; it takes its own steps when they leave. There is one date. (4) One rule (`room.rs`) shares the card's memory: the belt's kept moments go first, then the belt sleeps in ordinary memory, and if that is not enough fewer particles are offered. (5) A journey (`cosmos_core::journey`) is one file with the belt's own file, the ring's own file, and when somebody was in the ring. The camera keeps its lean until the player first drags.

**Why** docs/FLIGHT.md chose the door in place for 0.4: most of the seamless feeling for less than half the work. Belt and ring do not act on each other, so each keeps its record in the format it had, and both replay to the bit whether or not somebody was in the ring; tests compare them. A picture that works per pixel from counters needs no change to the ring's kernels, and it is where a dense ring can hide what is behind it: the ring's own window adds light without end. The number of particles in a pixel is random, and the mean of an exponential is not the exponential of the mean, so the shader uses the number's own rule for that; plain smoothing leaked light over the ring's edges. The map ends far outside the ring because a throw sends particles there. Checks, numbers and what did not work: research/notes/saturn-door.md.

**Alternatives** The plain button: a cut to another planet at no date. Full seamlessness, with no button: three simulations on one card, after 0.4. Saturn's ring in place of the standard one everywhere: old runs would change and every number about the ring with them. Drawing the particles as before and fading between two pictures: their light adds up without end, so Saturn would shine through the B ring. A start kernel on the card: the start is made on the processor in blocks as before, and is quick enough. Counting into the map on the processor: 10 million particles would have to be read back. Keeping belt and ring on the card always: an 8 GB card cannot. One new format for belt, ring and visits together: old programs' files would need a second reader, and a fault in one part would take all of it. A map that also has heights: it could hold what a moon has thrown out of the plane, for many times the memory.

**Limits** No accuracy claim. Particles do not touch or pull each other, Saturn is round, and its own moons do not pull: so nothing keeps the gaps open. Untouched, the ring stays as measured for a year at least. The usual moon, which is some 150 times as heavy as Mimas, fills the Keeler gap to half within a day and the Encke gap to 60% within ten, even if it only waits outside. A map lies flat: what a moon has just thrown out of the plane vanishes with the particles. Until that has come down the particles give up to 8% more or less light than the paint that takes over. Where thrown ice is along a line of sight is an estimate, from the shape that the cloud has on the whole. The ring stands still while one is away. Going back in the belt to before the end of a visit and on from there undoes the whole ring, not only that visit. The F ring stays painted. A counting kernel was added besides what the plan allowed.

**Revisit** When belt and ring are to live at once (step 5 of docs/FLIGHT.md): the swap of the window goes then, the date, the frames, the map and the rule for memory stay. When the spray that vanishes on the way out bothers somebody. When Saturn's flat shape or its moons are to act on the ring: that needs a kernel of its own and a third kind of start. When a card's driver does not say how much memory is free.

**Depends on** [ADR-051](#adr-051) · [ADR-052](#adr-052) · [ADR-054](#adr-054) · [ADR-059](#adr-059)

**Used by** [ADR-067](#adr-067)

**Evidence** [saturn-door-results.txt](../research/notes/saturn-door-results.txt) · [saturn-door-spray.txt](../research/notes/saturn-door-spray.txt) · [one-game-2.md](../research/notes/one-game-2.md)

### ADR-064

**Saturn's clouds are Cassini's pictures put together, and its light is the one Cassini measured** · 2026-12-23 · provisional · [record](../decisions/ADR-064.json)

**Decision** Saturn itself is drawn from two layers: the colour of each latitude, by Hubble in 2026 and 2024, and how much brighter each place is than its latitude, in red and in blue, from 135 of Cassini's calibrated pictures of 2008, 2010 and 2017 at 71 to 76 km a pixel. A tool in this repository (examples/planet_maps.rs with natural/cassini.rs) lays each picture on the planet by NASA's SPICE files and a shift of a few pixels that was found from the clouds and stands in a list, takes out light, noise, a moon and shadows, and moves the clouds with the measured winds to one hour. Light follows Barkstrom's law with an exponent and a strength for each angle between Sun and eye, fitted to Cassini's pictures at 16 to 142 degrees. The shader draws clouds three times as strong as measured, their colour 1.3 times; belts and colours are stronger by a power of 1.35, in the map. Clouds finer than 160 km are made up along the measured winds and come in only close by; built-in graphics get one size of them instead of seven. The program and docs/PLANET-MAPS.md say so. A program named cosmos-NAME looks for maps-NAME beside it before maps.

**Why** Zach asked for a planet as good as its ring. Measured against Cassini, most of the flat look was the light: one Minnaert exponent for all angles left the sunlit edge at 64 degrees almost twice too bright. Then came our own map, which kept a tenth of Hubble's finest detail, and only then Hubble, sharp to 430 km. Cassini's set of 23 April 2008 has the whole planet in one turn and three colours from close to its plane, calibrated and free of terms. Clouds apart from the colour of their latitude, because both have the best source elsewhere, and because their strength can be chosen in the shader and named in one number. Real contrast is 0.6 to 1.6 percent, too little for a screen; Zach chose the look with three times that. Numbers, pictures and costs: research/notes/saturn-planet.md.

**Alternatives** Hubble's map with better processing: sharper than before, still 430 km. Hubble's four filters as they come: pink poles, because each was evened out with another exponent. Ready mosaics of Cassini's camera team: stretched by hand, colours not measured. Sharper sets of Cassini's narrow camera: 5 to 30 km a pixel, but only of parts, from other days. True contrast: honest, and a blank ball on a screen. Contrast by the picture's own range: no single number to tell. Nothing finer than the pictures: a blur below some 10,000 km. A table of winds read in a loop: a third more time on built-in graphics. Volumes of cloud with height: for a flight into them, much dearer.

**Limits** No accuracy claim. The planet is calmer and paler than ours. The clouds are those of 2008 and do not move; the storm in them is gone. A strip at 4 to 14 degrees north is from 2010, the north pole from 2017, the south pole from two days of 2008 and sharper on one side. Some gaps repeat what is elsewhere at the same latitude. Around the poles clouds have no colour of their own. Made-up clouds are many times stronger than what Cassini saw at that size. Ours is pinker than Cassini's pictures. Beyond 142 degrees the light is led on toward Pioneer 11's. The way the pictures lie was worked out in Python once; the scripts are kept beside the note, and are not a tool. The download grows by 1.9 MB, to about 55 MB, and was not packed again.

**Revisit** When Jupiter or another planet gets the same treatment, which its one rule for all angles needs too: then the law belongs into one place for all. When someone wants to fly into the clouds. When clouds are to move with the winds. When a frame with Saturn filling 2560 x 1440 costs more than 1 ms over what it did before on an RTX 5060 Ti; it is 0.6 to 0.9 now.

**Depends on** [ADR-056](#adr-056) · [ADR-059](#adr-059)

**Evidence** [saturn-planet-results.txt](../research/notes/saturn-planet-results.txt)

### ADR-067

**Controls of the sandbox: a hand that takes things from the bottom of the picture, calm time, and undo by replaying the record** · 2026-12-24 · provisional · [record](../decisions/ADR-067.json)

**Decision** Stages 1 and 2 of the controls that Zach tried as a mock-up, for the ring and Saturn's ring by its door. A proposal until Zach has played it. (1) Panels are closed at first; around the picture stand the name with what is real, time and undo, three moons to drag out, and the line of time. (2) One hand (`hand.rs`) takes a moon from the ring or from the bottom. Let go still it gets a round orbit, on the move it flies, over the bottom it is put away. One small module (`hand::limits`) knows where a moon may be let go and how it may fly. (3) Time is calm: the outer moon goes round in 16 seconds instead of 2, slower where the hand comes near a moon, and while something is held time glides to the end of the present step and waits there. This is for the clock of the window alone and never enters a record. (4) Undo keeps, for each deed, the record of the run up to that moment. To take it back the run returns to its start copy or a kept moment and replays that record, through the way that going back in time has had (ADR-041). The bits, the record and the saved file are those from before the deed. Redo keeps the later record in the same way. (5) A click on a moon opens a card beside it with its weight in words, its size, Go there, Push, Copy and Put away; an arrow at the moon is pulled to push it, on top of the aim that the right button had (ADR-053), and the new way is seen before it is let go. A size takes effect in the picture at once and enters the record once, when the slider is let go. (6) The old panels are called Numbers and keep their words. Outside them the note about accuracy stays, and what it opens says the same without the words of a laboratory. (7) Start again, another number of particles, another start and an opened file keep the run they take the place of as its record, and undo makes it anew from that.

**Why** Zach found the present controls bad and the mock-up easy. Every run already replays to the bit, so undo needs no new state on the card, no new kernel and no new format, and it cannot be nearly right. Moon changes happen only between steps; a step lasts a third of a second at the calm speed, so a moon that is let go in the middle of one would jump if time did not first go on to its end.

**Alternatives** Undo as a change of its own in the record (put the moon back): the ring would keep what the moon has done to it, and saved files would need a new kind of event. Keeping a copy of the ring for each deed: memory for every one of them. Undo that only goes back in time, as Ctrl + Z did: the deed is still there and happens again. Pausing at once when a moon is taken: it jumps by up to a step when it is let go. The limits of a throw in the way the hand moves, as before: stage by stage they would be in more places. For a size: an edit in the record for each frame of the slider, which fills files with sixty changes a second. For Start again: a question before it, which has to be answered each time, or keeping the old ring on the card, for which large rings have no room.

**Limits** No accuracy claim, and no change to physics, kernels or formats. Undo takes as long as going back in time does, and a long run at a high speed with many particles may need a moment. Of the runs that a new one took the place of the last four are kept, in the ring and in Saturn's ring each, and only until the window closes; bringing a long one back means playing all of it again. A moon cannot be given a name: saved files have no room for one. The deeds are forgotten when the window closes; the saved file has what happened, not what was undone. At most 25 deeds, or fewer if their records are long.

**Revisit** When Zach has played it. When wider throws come (branch claude/free-throws): then `hand::limits` changes and nothing else in the hand. When the same hand serves the planets, the ice up close and the Sun.

**Depends on** [ADR-037](#adr-037) · [ADR-038](#adr-038) · [ADR-041](#adr-041) · [ADR-063](#adr-063)

**Used by** [ADR-069](#adr-069)

**Evidence** [controls.md](../research/notes/controls.md) · [controls-2.md](../research/notes/controls-2.md)

### ADR-068

**The Sun of a flight becomes the grade "Extreme" close by, in the same camera, and has its own time there** · 2026-12-24 · provisional · [record](../decisions/ADR-068.json)

**Decision** Who flies to the Sun among the planets sees the grade "Extreme" (ADR-062) without asking for it. There is no second place and no second camera: from a disc of 0.07 to 0.16 of the image's height, today's Sun and that one are drawn for the same view and the same minute, and one is laid over the other (crates/cosmos-viewer/src/sun_near.rs). Both use the same painted maps and the same spots. Planets and stars behind the Sun are drawn before it, the asteroids are not. While the Sun is all of the picture the planets and asteroids wait, unless a thrown star is on its way, and the Sun has a time of its own, from real time to eight minutes a second. An eruption comes by the button, by a click at the edge, or by itself. A graphics card of its own begins with the finest maps and is judged by how long its pictures take; graphics built into a processor keep today's Sun. From the ring a button, To the planets, leads to where the flight begins, so no option on the command line is needed.

**Why** The same camera is what makes size and place fit without any work, and the way back is that of every other body. Laying one picture over the other also hides that their exposure differs a little. Measuring the card once at the start gave a coarse Sun on a fast card whenever something else was running, 4 to 78 ms for the same work, so that number is not asked any more on such cards. Years a second and an eruption of half an hour cannot be watched on one clock.

**Alternatives** The window of --sun opened over the planets, as the door at Saturn does: a second camera whose view, controls and way back would have to be matched with the flight's. Only the grade "Extreme" at every distance: its gas costs milliseconds for a dot, and the belt could not be seen beside it. One clock for all: the planets would stand still for whoever came to see a star fall, or an eruption would last a millionth of a second.

**Limits** Decoration, as ADR-055 and ADR-062. The asteroids fade out near the Sun. What stands before the Sun, such as a thrown star, brings back today's Sun until it is gone, because the near one leaves no depth behind. One eruption at a time. The surface's maps are painted for the present minute, and at more than some four minutes a second they lag behind the eruption.

**Revisit** If a frame at the Sun takes more than 16.7 ms on an RTX 5060 Ti at 2560 x 1440 in one of a hundred. When a star falls into the Sun in detail: then the near one needs depth.

**Depends on** [ADR-054](#adr-054) · [ADR-055](#adr-055) · [ADR-062](#adr-062)

**Used by** [ADR-071](#adr-071) · [ADR-072](#adr-072)

### ADR-069

**Every planet, our Moon and the Sun are bodies of a run, on the processor in f64, and asteroids feel the heavy ones** · 2026-12-24 · provisional · [record](../decisions/ADR-069.json)

**Decision** For release 0.4 (docs/VISION.md). (1) The Sun, the eight planets, the Moon and up to eleven thrown things pull at each other in `cosmos_reference::system`, in f64 on the processor, with Störmer's rule and Bulirsch–Stoer extrapolation to 1e-12. (2) They go in stretches of a 64th of the long step, about a day, counted from the last thing the player did, so that neither the asteroids' steps nor who looks when can change their way. Days that were worked out are kept and shared. (3) Asteroids keep ADR-051 and its steps. They feel the Sun and what weighs at least 1e-5 Suns, three Earths; at most 14 bodies, the heaviest. (4) The kernel has a Sun of mass 1 in its middle. For another mass, time and speeds are told to it in other units. When the Sun changes, is moved, takes something in, or was pushed otherwise in a step than its pull at the two ends says, all asteroids are measured anew (`belt_push`). (5) What touches at true size becomes one, with mass and momentum kept; what falls into the Sun pushes it. (6) The clock ticks 64 times finer, 23 minutes. What the player does happens at such a tick, also in the middle of a step, which then ends there. No moment is kept at such a cut without the deed behind it, so going back and undo have it neither. (7) Such a run has format version 2. Version 1 is read, replayed and written as before, and in it Mercury to Mars and the Moon stay pictures. (8) They start from JPL Horizons' vectors for 1 January 2027 and are brought to the day of the run by the run's own steps. (9) Work is counted, not timed: after 10,000 tried parts in a day of the bodies or 40,000 in a step of the asteroids a file is refused and a live run ends with a message. A body must not be so dense that something at its surface goes round in under six minutes.

**Why** Twenty bodies are nothing for a processor: two milliseconds a year of the run. On the card they would need f64, which many cards have not, and steps for the Moon and for Mercury would hold up a million asteroids. Without the pull of the small planets half the asteroids are a million kilometres off after a century, a sixth of a degree on their orbits (limit W7, missed as it was written; the note says why). That is as in every version before, nobody can see it, and no accuracy is claimed for it. A star that falls into the Sun pulls hardest in its last hours; without point 4 the belt was thrown off by it (measured: 3.6e-3 of its distance for Saturn, 4e-6 now).

**Alternatives** A symplectic map for the planets with the Moon apart: faster, but wrong as soon as something is thrown between them. All bodies felt by all asteroids: twice the work for nothing one could see. A fixed step of the asteroids' length for the planets: the Moon and Mercury are lost. Deeds only at the end of a step, as before: standing beside the Earth, that is up to 65 days away. The Sun fixed for ever: then it can neither be taken away nor be pushed. General relativity's part for Mercury: it needs forces that depend on speed, which Störmer's rule cannot have, and is 43 arc seconds a century.

**Limits** Exploratory, no public accuracy claim; limits, results and misses in the note. No relativity, tides or flattening. Only Saturn's ring door knows its moons, which are drawn. No world is torn apart and no blow is worked out.

**Revisit** When an asteroid's place after a century is to be right to better than a million kilometres: then count the small planets' mass and motion into the Sun's for the kernel first. When moons of other planets become bodies; when a blow is to be worked out (0.5); when more than 20 bodies are wanted; when a card without f64 has time to spare and a processor has not.

**Depends on** [ADR-051](#adr-051) · [ADR-052](#adr-052) · [ADR-054](#adr-054) · [ADR-057](#adr-057) · [ADR-067](#adr-067)

**Evidence** [whole-system.md](../research/notes/whole-system.md) · [whole-system-played.md](../research/notes/whole-system-played.md) · [whole-system-joined.md](../research/notes/whole-system-joined.md)

### ADR-070

**Moons have heights, throw shadows, and wear the maps of real ones, also those that a player throws** · 2026-12-24 · provisional · [record](../decisions/ADR-070.json)

**Decision** Bodies without air have a shader of their own (shaders/cosmos-planet/src/moon.rs). It follows each line of sight to the ground as a map of heights has it, so mountains move the outline, and follows the way to the Sun from there for shadows. Maps have a layer of heights in 16 bits beside colours and slopes. Heights are measured for our Moon (LOLA) and Enceladus (Schenk and McKinnon 2024). For Mimas, Tethys, Dione, Rhea, Iapetus, Europa, Ganymede, Callisto and Triton a tool in this repository (examples/natural/shading.rs) reads them from light and shade in the pictures, with the great basins of the literature put in by hand; Io is left almost flat. Where the pictures are smeared or show no shadows the tool puts made-up craters of up to 2.4 degrees into the maps (examples/natural/craters.rs). What is finer than a map is made up in the shader: craters whose number goes with the inverse square of their size, by one density for each world, and roughness. Titan has no ground here but its haze (titan.rs). Jupiter's four, Iapetus and Triton have places by mean elements fitted to JPL Horizons. A moon that a player throws wears the face of a real one of about its size, chosen by its number, keeps one side to the planet, is lit by the Sun, the planet and the ring alone, and has a glowing scar for a while after a merger. A moon in the hand or under the pointer has a thin line around what is dark of it. The run knows nothing of any of it. The program says which part is real one click away. Since 25 December 2026 a body may have three axes (cosmos-reference/src/small.rs): the shader draws the line of sight out along them, and pointer, camera and what hides behind what use the same. All forty named bodies have a face. Pluto, Vesta and Ceres wear maps. The other 37 get ground made in the program when one flies there (planet_draw/made.rs): size, brightness, colour and, where it is known, the shape decide what one sees, the rest is made up, quiet, and named so on the card. Triton has made-up low hills where Voyager saw little or nothing.

**Why** Zach asked on 24 December 2026 for moons with much more detail; the ones there were would not do. The moon in the hand was a grey ball with soft blotches, and it is what fills the picture. Real maps are the shortest way to ground that looks real, and they were free of terms at USGS and NASA. Heights and not only slopes, because the edge of a small moon and the shadows at its evening line are what one sees of its relief. Reading heights from the pictures, because no free map of measured ones could be taken for most of these moons: those of Mimas, Tethys, Dione and Rhea lie on a server that asks programs like ours to stay away. Pictures beside Cassini's own and numbers: research/notes/moons.md. The named small worlds were left as grey balls at first, and a player who went there took them for unfinished. Ground made in the program and not in files, because nothing of it is known: a file would cost megabytes and say no more. Maps may take 135 MB instead of 115 since then: Pluto, Vesta and Ceres are 18.7 MB, they are worlds that people know by their pictures, and Triton is the other place where our map was coarser than its source (research/notes/small-worlds.md).

**Alternatives** One made-up moon for all throws: no terms, no download, and no face that one knows. Bump maps alone, as the planets have: smooth outlines and no shadows. For worlds without a map: a plain ball, which looks like a fault; or a real map of another world, which would be a lie. For bodies of two lobes: a waist dented into an egg, which looks like a peanut; or the real shape models, for which terms were clear for Eros, Itokawa, Lutetia and nearly so for Bennu: planned for 0.5. True geometry from meshes: many triangles far off and still too few close by. Heights in 8 bits: steps in every long shadow. Colour of the archive's maps as it is: infrared and ultraviolet made visible, green and violet moons. Sharper maps: Dione and Enceladus are there at 100 to 154 m a pixel, at some 40 MB each.

**Limits** No accuracy claim. Relief read from light and shade is right in shape at best: where the way to the Sun is not clear in the mosaic it is smeared or runs in streaks, and it is made up to 1.25 times steeper in the shader by eye. Basins, densities of craters and bright steep walls are from memory or by eye. How far bright and dark differ on Europa, Ganymede and Callisto is raised by eye after Galileo's pictures. Which craters in the maps are made up cannot be told from the picture, only where they may be. Colours are natural by eye. How bright the ring is as a floor under a moon, the ice that lies up a moon's flanks in the ring, and how much light goes ahead at its edge against the Sun are by eye too. Jupiter's moons and Triton are blurred where they were only seen from afar, and Triton's north is made up. On 37 small worlds hardly a place is where it is in truth: only the largest craters of Mathilde, Eros, Ida and Gaspra, two seas and four blocks on Itokawa (which of them is Yoshinodai is our reading), a boulder and a crater on Bennu. Lobes of Eros, Ida, Itokawa, Toutatis, Donaldjohanson and Hektor are set by eye within the measured length. Arrokoth's red is drawn half way between what was measured and the published pictures. Eight worlds have the mean colour of their kind because none was found. How far bands of Uranus and Neptune stand out is raised to the power 1.8 and 2.6. Neptune has the spots and clouds of 1989, drawn from measured sizes, latitudes and darkness, on the bands of 2026; how bright its white clouds are is by eye. A thrown moon is many times larger beside its ring than the real one whose face it has. Enceladus has no jets, Io no plumes. Craters that were made up are the same everywhere on one world. A camera that comes closer than 1.2 percent of the radius over the highest ground is held there.

**Revisit** When measured shapes of Mimas, Tethys, Dione and Rhea (Weirich and others 2025, PDS Small Bodies Node) have been fetched by hand: then nothing needs to be read from shade there. When bodies with lobes, whose ground is up to 0.7 radii off their axes (Arrokoth, Itokawa, Eros, Kleopatra, Hektor), show gaps or steps on a card: none were seen on 25 December 2026. When Phobos, Deimos, the moons of Uranus or Charon get faces. When a map of a made-up world can be had from an open archive. When a moon that fills 2560 x 1440 costs clearly more than 3 ms on an RTX 5060 Ti (Pallas took 3.01 on 25 December 2026). When all maps together would take more than 135 MB of the download (131 MB on 25 December 2026; the limit was 115 MB before).

**Depends on** [ADR-056](#adr-056) · [ADR-059](#adr-059)

**Evidence** [moons-results.txt](../research/notes/moons-results.txt) · [moons-results-2.txt](../research/notes/moons-results-2.txt) · [small-worlds-results.txt](../research/notes/small-worlds-results.txt) · [small-worlds-results-2.txt](../research/notes/small-worlds-results-2.txt) · [small-worlds-results-3.txt](../research/notes/small-worlds-results-3.txt) · [small-worlds-results-4.txt](../research/notes/small-worlds-results-4.txt)

### ADR-071

**The near Sun is drawn as helium's ultraviolet light, and an eruption is threads that never end in the air** · 2026-12-24 · provisional · [record](../decisions/ADR-071.json)

**Decision** The grade "Extreme" of the Sun is modelled on pictures of NASA's Solar Dynamics Observatory at 304 angstrom, in the ember colours that NASA gives to that light. Everything that glows gives light of one hue (fire::ember), and how much of it reaches a pixel decides whether it is ember red, gold or white (fire::gild). An eruption is no volume any more: a rope of 21 bundles of threads, loops under it, and pieces whose ways the host works out with the star's true pull (crates/cosmos-viewer/src/sun_rope.rs, shaders/cosmos-sun/src/rope.rs). Both feet of every thread stay under the ground, a thread that tears runs out softly, and a piece is drawn only if it lands. There are three kinds: one that tears off, one that falls back and a jet. The edge of the disc is a fringe of blades of gas, up to 6,000 places of 48. The far Sun gives the same light, so that nothing changes on the way there. How active the Sun is can be chosen: Quiet, Usual, Very active, the last with the groups of spots of 8 August 2024. It stays when a world stands before it: what is nearer is drawn once over all samples, against the depth that the Sun has left and before the film (Extreme::picture_with, Before).

**Why** The eruption of ADR-062 was gas in a box that a ray was marched through, and where the box or the march ended one saw a straight edge, which was to go. What is made of threads with their feet in the ground has no border to be cut at. Real pictures at 304 angstrom show such threads, and the measured pictures of three days have no dark edge of the disc, as light through a hydrogen filter would have. One hue for all light means that clouds in front of others never turn olive.

**Alternatives** A larger box with soft borders: the gas thins towards a border that is still there, and costs more steps. A simulated eruption: none fits into a frame, and none would erupt where a player clicks. Films of the real Sun on the sphere: they show one side from one place, and nothing in them is seen from low down. Hydrogen red as before: the disc is flatter and darker at its edge, and the Sun should look as if it is at work. For worlds before the Sun: the older flat Sun, as until 25 December 2026, which showed just when a planet was thrown in; or the worlds in every sample, which draws them two or more times and writes their card buffers as often.

**Limits** Decoration, as ADR-062: no number of it is a result. No eye sees this light. Which spots there are is made up but for the one side of 8 August 2024. The glow around the Sun is far too bright. Eruptions come more often than in truth in slow time. The far Sun is still shown by another curve than the near one, which makes its blue some 22 of 255 brighter; that ends with one camera for the whole game. Stars other than the Sun keep the colours of the hydrogen filter. Another star before the Sun still brings the older Sun back, since the camera can be set for one of the two only.

**Revisit** When the game has one camera for everything. If a frame at the Sun takes more than 16.7 ms on an RTX 5060 Ti at 2560 x 1440 in one of a hundred. If something of an eruption is seen to end on a line.

**Depends on** [ADR-055](#adr-055) · [ADR-062](#adr-062) · [ADR-068](#adr-068)

**Used by** [ADR-072](#adr-072)

### ADR-072

**The Sun has a rhythm of its own: a list of flares with measured rates, sizes and light curves, from which all that flares and erupts follows** · 2026-12-25 · provisional · [record](../decisions/ADR-072.json)

**Decision** Which flares and eruptions there are, over which spots, how large and how long, is a function of the star, a seed and the minute (crates/cosmos-viewer/src/sun_rhythm.rs). Each group of spots has a rate of its own that wanders over hours, sizes follow the measured power law, and times to the peak and from there to half are drawn by class. The three levels are named after what they follow: 2009, an average day of 2023, and 5 to 11 August 2024. One light curve for a flare drives the ribbons on the ground, the loops between them, which stand where the ribbons passed and cool in the same order, the loops of the region around it, and what it does to its surroundings before and after. Eruptions come out of flares by the shares that were counted for class C, M and X, and there is a second kind without a flare: a long cloud beside the spots that lifts off. Bundles of loops no longer swing by a sine: each is as good as steady, is heated now and then, and cools for half an hour; the host works that out once a picture, for the loops as drawn and for the light they give. Twelve flares and eruptions are drawn at a time, four of them with a rope. The ground is a map of how bright each place is in light of 304 angstrom, with as much contrast at each size as pictures of SDO have (paint::ground_fs), a bright knot between the two signs of each group, and changes about as slow as measured. Its patterns swing to and fro and are back where they were after the 36,000 minutes after which the card counts anew. The camera takes in more light close to the ground, by its height. The button and a click at the edge start one as before. Who comes to the Sun for the first time finds the most active level, at a minute chosen so that a large flare of the list begins within half a minute.

**Why** A timer that started an eruption every half hour or two hours looked placed, and loops that all swung looked like a simmer: neither has calm or crowds. The real Sun has both (research/notes/sun-rhythm.md: SDO at 304 angstrom over days of three levels, and the lists of GOES flares). A pure function of the minute keeps going back in time, films, stills and saved places the same without anything being stored.

**Alternatives** A store of energy that fills and empties: waits before a flare do not tell its size in the lists, so it would add a rule that the Sun does not show. The old ground, slowed down: its contrast was at the wrong sizes, twice too much at 3 Mm and two thirds of it at 80, so it stayed an even simmer. Copying the look of SDO to the last: the crossed fringes and the flat white of its flares come from the telescope and not from the Sun. Real light curves played back: they have one length, one place and one Sun. Regions that grow and fade over days: later, it changes the spots and with them the loops. The old timer with rarer eruptions: still one curve for all.

**Limits** Decoration, as ADR-062 and ADR-071: no number of it is a result. Which group flares and when is made up. A lively seed can have a class X in a day and another none in a week. That one flare sets off another is left out. The light of the region rises less in our large flare than in the real one it was held against, and the numbers are in the note. Small things on quiet ground change more slowly in the first five minutes than in pictures of SDO, a part of which is noise of the camera. The Very active level follows the flares of class M and X: by the law of sizes it has some four times as many of class C as the lists, which miss many of them in bright light. Where the first arrival falls in time is chosen, and the game says so.

**Revisit** If a Sun at the Usual level is found dull by those who play: its rate is a number in one place. If regions are to grow and fade. If a frame at the Sun takes more than 16.7 ms on an RTX 5060 Ti at 2560 x 1440 in one of a hundred.

**Depends on** [ADR-062](#adr-062) · [ADR-068](#adr-068) · [ADR-071](#adr-071)

### ADR-073

**Pieces of many sizes in the ring patch, as a second kind of run** · 2026-12-30 · provisional · [record](../decisions/ADR-073.json)

**Decision** The ring patch can be made with pieces from 1 to 5 or 1 to 10 times the smallest, chosen in the panel or with --patch-set sizes=RATIO. As many have the radius a as a^-3, mass goes with a³, and the unit of length is the root mean square radius, so depth and the side of the patch mean what they meant. A piece's radius is worked out from its number and stored nowhere. Contacts are searched in one table with cells of six of the smallest radii, and each piece looks as far as itself and the largest can touch. One size stays the default and gives the same bits as before. Each piece is drawn at its own size, as one of 32 lumps: slabs, splinters, broken blocks, worn ones, ones that lost a piece, and heaps of smaller blocks, which large pieces are more often.

**Why** Zach asked for a much wider range of sizes, shapes and brightness in the ice close up (choice 287). The real ring has pieces of a few centimetres to about ten metres with a slope near 3, and in its B ring the smallest are some 30 centimetres (Miller and others 2023), so 1 to 10 is about its range. In a trial a whole step took 1.1 to 1.65 times as long, under the limit of 2 set before. EXP-061 found heights and speeds by size within 5% of REBOUND, but for one of eight numbers with gravity.

**Alternatives** Two grids, one for large and one for small: hardly faster from 1 to 5, faster from 1 to 10 in clumps, and twice the code. A buffer with a radius for each piece: one more to bind, copy and keep, for nothing that the number does not give. The largest radius as the unit: depth and patch would mean something else for each range. The same mass for the whole ring: ice would then be lighter than ice. Sizes in the picture only: what touches on the screen would not touch in the run. Many sizes as the default at once: the study is close and not a pass, so that is for Zach.

**Limits** Hard balls without friction, spin or sticking. No free dust and no grit below the smallest size; what looks like it is drawn on the surfaces. How the shapes of lumps are spread, and how much brightness differs between single pieces, has not been measured by anyone and is chosen. EXP-061 is close and not a pass: REBOUND itself changes by up to 3% with half its step.

**Revisit** If Zach wants many sizes as the default. If a range wider than 1 to 10 is wanted: then two grids. If spin, friction or sticking comes in. If someone measures how single ring pieces differ in brightness or shape.

**Depends on** [ADR-042](#adr-042) · [ADR-047](#adr-047) · [ADR-050](#adr-050)

**Evidence** [ring-sizes.md](../docs/validation/ring-sizes.md) · [ring-sizes.md](../research/notes/ring-sizes.md) · [ring-sizes-trial.txt](../research/notes/ring-sizes-trial.txt) · [ring-sizes-judged.txt](../research/notes/ring-sizes-judged.txt)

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
