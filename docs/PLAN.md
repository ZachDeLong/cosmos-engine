# Cosmos Engine • Long-term engineering plan

Working name · 17 December 2026 · Design proposal for Zach and Opus

**Goal.** Build an original planetary physics engine in Rust that produces more measurable physical detail per second on consumer hardware. First prove that a moon perturbs a ring correctly at interactive speeds. Then earn the ability to simulate what happens when the ring itself has mass.

**First decision.** At equal orbital accuracy, how much simulated time can we advance per wall second with a million visible tracers on Zach’s RTX 5060 Ti? A fast but inaccurate run fails. A beautiful frame with frozen physics also fails. The million is a stretch target. No benchmark has run yet.

For the current Stage 2 priorities see the [architecture review](validation/architecture-review-001.md) and [90-day delivery plan](RING-90-DAYS.md). The numbered stages below preserve the original proposal.

## 1. First handoff to Opus

Keep the first implementation small enough to review as a single experiment. Use the existing ~/cosmos-engine directory and preserve docs/PLAN.md. At planning time it contains documentation only. Once setup is approved, install Rust through WinGet (Rustlang.Rustup), verify the stable x86_64-pc-windows-msvc host and compile a smoke test. Initialize local Git if absent. No publishing is needed.

1. Make a Cargo workspace with cosmos-core for typed state, units and scenario definitions, cosmos-reference for CPU f64 physics, and cosmos-bench for repeatable release runs. Commit Cargo.lock with the workspace. Add GPU and viewer crates when they have executable tests.
2. Implement Newtonian direct forces and a fixed-step kick–drift–kick leapfrog. Use normalized units with G = 1. Distinguish massive bodies and massless tracers by type. Explicitly record any softening length. Never soften the analytic binary test.
3. Ship the binary acceptance test below and a seeded Plummer force snapshot. Validate the snapshot with a second, independently ordered force sum and the net internal force. Save the initial conditions or their stable hash. No long-run equilibrium claim from a snapshot.
4. Run cargo fmt --check, cargo test --workspace, cargo clippy --workspace --all-targets -- -D warnings and a release benchmark. Document the exact commands. Keep a compact machine-readable baseline, including failures.
5. Hand back the commit, test output, error versus timestep table, hardware metadata and the next unanswered question. Update the vault project note and handoff. Stop the first review here. No viewer, abstraction over multiple GPU frameworks or game systems yet.

### Reproducible binary acceptance test

Set m1 = m2 = 0.5, positions (−0.5, 0, 0) and (+0.5, 0, 0), velocities (0, −0.5, 0) and (0, +0.5, 0). Separation is one, period 2π, total energy −1/8, angular momentum Lz = 1/4. Compare the relative position with (cos t, sin t, 0) at every step. Measure phase continuously, since endpoint angles can wrap and endpoint energy can hide excursions.

Run ten periods at 128, 256 and 512 steps per period. Require finite states, a stationary barycenter within 10⁻¹⁰ length units and successive maximum position errors falling by a factor of 3–5 at each refinement. Report peak relative energy and angular momentum errors. These are proposed CI thresholds for this case only. If they fail, diagnose before adjusting. An independent double-precision calculation of the relative orbit gave the following sanity checks at every step. These are illustrative values, not Rust or GPU results.

| Steps per period | Peak relative-vector error in separation units | Peak relative energy error |
|---:|---:|---:|
| 128 | 0.0506374 | 1.4463 × 10⁻⁶ |
| 256 | 0.0126692 | 9.0637 × 10⁻⁸ |
| 512 | 0.00316787 | 5.6687 × 10⁻⁹ |

Validate an eccentric orbit and an independently converged high-order solution before treating the reference as reliable near encounters.

## 2. Architecture decisions

| Concern | Initial choice | Evidence that would change it |
|---|---|---|
| Authored language | Rust for host, kernels and rendering shaders. Generated shader code is fine. | Handwritten WGSL requires an explicit scope decision by Zach. |
| GPU interface | wgpu owns the device and queue. Test CubeCL on that device for compute and a Rust-authored shader path such as Rust-GPU for drawing. | If the toolchains conflict, isolate the shader build, try Rust-GPU for both stages or report the smallest missing capability. |
| Precision | CPU f64 for massive bodies, frame roots and the reference. GPU f32 in local units for tracers. | Compare compensated pairs or smaller frames if the precision sweep fails. No dependency on native GPU doubles. |
| Time | Integer step index, fixed physics step per run, independent presentation clock. | Change the integration scheme only after equal-error comparisons. |
| Ownership | The CPU owns a small massive system. The GPU owns large tracer arrays. | Move massive work when the measured interaction count justifies dispatch and synchronization. |
| Data model | Stable IDs, contiguous arrays, immutable source state for each force pass, explicit epochs and units. | Profile layout and bandwidth before specializing. |
| Interactivity | Apply a timestamped edit at a step boundary, record it and reset the conservation baseline. | Add rollback only if replay tests or encounter handling need it. |

**Precision test.** Translate an identical planet–moon system by a large common offset before converting to local coordinates. Compare relative trajectories across origins and through a rebase. Subtract in f64 first. Camera position must never alter physics. For a translating planet-centered frame include the indirect acceleration from the moons. Verify against an inertial reference.

**GPU feasibility test.** Pin compatible dependencies. Dispatch a Rust-authored kernel over a known position pattern, draw from the resulting allocation on the same device and verify the rendered result once. Confirm buffer usages, offsets, lifetime, queue ordering and absence of hidden copies with a capture or instrumented trace. GPU-only repacking is a separate measured fallback. Include shader build reproducibility on a fresh checkout. A shared device alone proves little.

**Data flow.** For a batch, precompute the small system’s source positions at all required force epochs in f64. Upload these in the selected local frame, then advance many tracers without a CPU round trip per step. Draw from the latest completed state. Read back small asynchronous diagnostic summaries during play. Full readback belongs in validation or explicit saves. Block batches at user edits. Once debris exerts forces back on the moons, replace this one-way data flow with synchronized coupling.

## 3. Experiments and release milestones

| Stage | Build | Advance when |
|---|---|---|
| 0A • Reference | First handoff above | Another checkout reproduces the convergence table and seeded snapshot. |
| 0B • GPU feasibility | Shared-buffer draw and a small tiled all-pairs force kernel | The draw observes the computed data, and force errors, traffic and timings are recorded against CPU f64. |
| 1 • Orbital solver | Fixed-step leapfrog and Kepler drift with perturbation kicks for a dominant planet | A timestep sweep identifies the fastest passing method in each tested regime. Close passes are detected and counted. |
| 2 • Interactive ring | Planet, one moon, 10k → 100k → 1M massless tracers, live edits, pause, zoom, time scaling and replay | A saved experiment reproduces the moon-driven disturbance, passes the accuracy tests and reports sustained throughput. Release the largest passing scale. |
| 3 • Encounters and massive rings | Separate experiments for close passes, collisions and collective gravity | Each added interaction passes its own small-system comparison. Publish an interacting-particle count separately. |
| 4 • Fragmentation | Finite bodies, mergers, breakup, ejecta and bound remnants | Across glancing and head-on impacts, track all mass, spin, momentum, heat and escaping material. Reproduce controlled cases at multiple resolutions. |
| 5 • Impact research | Offline small impact model, then GPU hydrodynamics if justified | Compare two or more resolutions against a published benchmark with matching material assumptions. Report remnant masses, ejecta and uncertainty before promising real-time impacts. |
| 6 • Persistent worlds | Versioned saves, material inventories, thermal evolution and surface visualization | Restart tests and energy budgets survive time acceleration. Add atmosphere or climate only with independent verification. |
| 7 • Sandbox release | Scenario tools, inspection, import/export, reproducible presets and performance limits | A new user can build, run, perturb, save and reproduce an experiment, with visible accuracy and cost. |

Stages 0–2 are the initial commitment proposed for implementation. Stage 3 has independent experiments. Stages 4–7 are directions subject to evidence. A usable sandbox can ship before impact research succeeds.

### The ring experiment

Start with a dimensionless test planet of mass 1 and a circular moon of mass 10⁻⁵ at separation 1. Initialize their barycentric motion consistently. Place tracers on near-circular coplanar paths with radii 0.55–0.85, using a fixed seed and uniform area density. The nominal interior 2:1 resonance lies near 0.63. Use a no-moon control with identical tracer initial conditions relative to the planet. This is a synthetic test, not a calibrated Saturn model.

- **Smooth case.** Run ten moon periods for short-term trajectory tests. Extend to 100 for radial density and eccentricity profiles. Use fixed initial IDs for a stratified reference sample, including the resonance neighborhood. Compare moon-on and moon-off runs. Do not require a gap to appear.
- **Encounter case.** In a separate scenario move the moon through the ring. Detect possible crossings over a step, including fast flybys between endpoints. Initially stop and flag unsupported encounters, then rerun with smaller steps. Validate closest approach and deflection against an independently converged reference before automating fallback.
- **Interactive case.** Change the moon’s mass at a scheduled tick, replay at different render rates and compare matched physics ticks. Under load let simulated time slow down. Never silently enlarge the timestep to preserve FPS.

### Decision rule for the integrator

A central Kepler drift can remove much of the error from the dominant two-body motion. Moon perturbations, eccentric periapses and close approaches still need resolution. Include the cost of solving Kepler’s equation, convergence failures and divergent GPU branches. Compare against leapfrog over the same physical duration. Start with 32, 64, 128, 256 and 512 steps per shortest unperturbed orbit, refining as needed. Keep the simpler solver if it wins at the required error.

### How to measure a win

1. **Accuracy before speed.** Proposed first smooth-ring gate at ten moon periods, over at least 1,024 fixed sample IDs at common output times, is p99 position error below 0.001 times each tracer’s initial radius. Report maximum error, phase error and every failed orbit. Demand reference refinement changes below one tenth of that tolerance. Report flagged cases separately, never silently discard them. Freeze thresholds before comparing methods.
2. **Physical observables.** For a closed massive system report peak and secular energy error, angular momentum error, momentum and center-of-mass residuals. Normalize near-zero quantities by a physical scale. For the circular restricted three-body fixture also test Jacobi drift in its rotating frame. A tracer can exchange orbital energy with a moving moon. For dissipative collisions account for lost kinetic energy and for user interventions record external work or impulses where defined.
3. **Throughput.** Use simulated moon periods per wall second at a fixed passing tolerance. At 1080p target p95 frame time ≤16.7 ms and initially aim for ≥0.1 moon periods per wall second. Report both even on failure. Record CPU submit, GPU solve, rendering, synchronization, peak memory and transfer bytes. Separate cold compilation, steady compute and interactive costs.
4. **Repeatability.** Log seed, input hash, solver version, timestep, units, force model, precision, hardware, driver, backend, toolchain, commit and build flags. Warm up, then measure five 30-second runs for interactive comparisons. Include median and tail latency. Use completed GPU work for timings. Keep validation overhead visible. For energy efficiency integrate supported board-power samples over the run and report joules per simulated period with measurement scope.
5. **External comparison.** Match hardware, scene, active interactions, elapsed simulation time, resolution and accuracy where possible. If an external engine hides an essential setting, describe only the observed experience. No claim of superiority from a tracer count or FPS alone.

## 4. Research decisions after the first demo

- **Close encounters.** Compare global refinement with a hybrid encounter solver using the same flybys. Test grazing, high-speed, repeated and simultaneous encounters. Measure reversibility and long-run drift across switches. Separate encounter switching from hierarchical timesteps. Defer independent clocks until profiling justifies them.
- **Self-gravity.** First implement direct mutual gravity for a small patch. Compare a GPU tree against it on uniform and clustered data, including build and traversal cost, force percentiles and momentum drift. Add mesh or multipole methods only if measured scale demands them. Compare collisionless, collisions-only, gravity-only and combined runs. A moon-driven pattern alone cannot demonstrate self-gravity wakes.
- **Collisions.** Test elastic and inelastic pairs analytically, then test dense contact piles and missed collisions. Track resolution dependence, velocity dispersion and optical depth. Establish a stable local patch before scaling to a global ring.
- **Adaptive representation.** Start with a reversible split and merge experiment on an isolated rotating body. Track mass, composition, center of mass, linear and angular momentum, internal energy and changes in binding energy. Repeated cycles must stay within a predeclared budget. Keep a fixed-resolution fallback if the transition injects energy. Camera zoom never triggers a physical model change.
- **Portability.** Windows with the RTX 5060 Ti is the first target. Retain a headless CPU path. Validate another vendor and a Mac separately before advertising portability. Keep platform-specific tuning behind measured kernels.

## 5. Parked idea • A future game

Revisit with Zach after the working ring demo and the first performance report. One possible loop starts with a moon colony, moves into asteroid mining and orbital construction, and grows toward a Dyson swarm or stellar engineering. Decide then whether players control a civilization, conduct open-ended experiments or both. Preserve the option through headless simulation, stable IDs, timestamped commands and snapshots. No economy, progression, multiplayer or colony implementation in the engine milestones.

## Technical reading

- [REBOUND test particles](https://rebound.hanno-rein.de/ipython_examples/Testparticles/) and [WHFast](https://rebound.hanno-rein.de/integrators/whfast/) cover tracer interactions and the assumptions behind the Kepler split.
- [TRACE](https://rebound.hanno-rein.de/integrators/trace/), [GENGA](https://arxiv.org/abs/1404.2324) and [Saha & Tremaine](https://arxiv.org/abs/astro-ph/9403057) address encounters and time integration.
- [Ballouz, Richardson & Morishima](https://arxiv.org/abs/1702.04617) discuss mutual gravity and contact physics in ring structure.
- [wgpu capabilities](https://docs.rs/wgpu/latest/wgpu/struct.FeaturesWGPU.html), [buffer usages](https://docs.rs/wgpu/latest/wgpu/struct.BufferUsages.html), [CubeCL device setup](https://docs.rs/cubecl-wgpu/latest/cubecl_wgpu/) and [Rust-GPU status](https://github.com/Rust-GPU/rust-gpu) inform the feasibility experiment.
