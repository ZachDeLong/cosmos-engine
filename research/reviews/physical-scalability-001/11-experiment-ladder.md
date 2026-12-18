# Experiment ladder

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Sources](sources.md)

The smallest experiments from each topic, ordered by dependency and by how much they de-risk later phases. None has been run. None is registered: each needs an EXP number, a frozen protocol under `docs/validation/` and a commit before confirmatory data are collected (research README, "Add a study"). Proposed IDs below are placeholders (X-n), not catalogue IDs, to avoid colliding with concurrent work.

Thresholds marked "proposed" are this review's suggestions; thresholds marked "published" come from the cited literature. Every protocol should state its controls, seeds, units, duration and stopping rule.

## Tier 0 · Infrastructure that every later experiment uses

| ID | Question | Size and hardware | Pass (proposed unless noted) | Informs |
|---|---|---|---|---|
| X-0a | Do the CubeCL primitives (radix sort of key–index pairs, scan, segmented reduce, compaction, fixed-point integer accumulation) give bit-identical results across runs and dispatch sizes? | 10³–10⁷ elements, GPU smoke-scale | identical outputs over 10 reruns and 3 workgroup sizes; matches a CPU reference exactly | [D4](01-decide-today.md#d4--make-accumulation-order-independent-no-float-atomics-in-physics), gravity, contacts, SPH |
| X-0b | Does a conservation ledger close across save/load and time acceleration? | 10⁶ synthetic merge, fragment and decay events on 10³ bodies, CPU | mass residual exactly 0 (integer units); energy ≤ 1e-12 relative; reload bit-identical; one decay step of Δt equals 10³ steps of Δt/10³ to 1e-14 | [D1](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic), [H1](08-thermal-inventories.md#h1--double-entry-ledger-with-provenance) |
| X-0c | Does the compensated-sum sequence survive CubeCL and Naga compilation? | one kernel, adversarial inputs | compensated result matches f64 within the analytic bound; a deliberately contracted variant does not | [G1](02-gravity.md#g1--direct-summation-with-split-forces-and-compensated-accumulation) |

## Tier 1 · Foundational feasibility (cheap, mostly CPU)

| ID | Question | Size and hardware | Pass | Informs |
|---|---|---|---|---|
| X-1 | How much do coordinates and accumulation order matter for f32 self-gravity? | 16k ring particles; f32 GPU kernel against CPU f64 direct sum | report |δa|/f_b at median, p99.9, max; net force and torque. Proposed: local/integer separations with compensated sums reach p99.9 ≤ 1e-5 | [D3](01-decide-today.md#d3--choose-interacting-particle-coordinates-for-f32-anchored-fixed-point), [G1](02-gravity.md#g1--direct-summation-with-split-forces-and-compensated-accumulation) |
| X-2 | Does a time-symmetric encounter switch with step rejection resolve moon flybys reversibly? | 10⁴ tracers, encounters down to 0.05 Hill radii, CPU f64; REBOUND IAS15 as oracle | median per-encounter |ΔC_J/C_J| ≤ 1e-10; forward–reverse within 1e-9 for ≥ 99%; redo ≤ 5% of flagged steps; Δa distribution consistent with oracle | ADR-014, [T1](07-time-integration.md#t1--reversible-encounter-switching-with-step-rejection-trace) |
| X-3 | Is the shear-aware sorted-grid broad phase exact and deterministic? | 10⁶ particles in a shearing box | pair set equal to CPU brute force at several t; bit-identical over 10 reruns | [K1](04-contacts.md#k1--broad-phase-deterministic-sorted-grid-shear-aware) |
| X-4 | Does an SEI shearing-sheet domain reproduce epicycles and boundary fluxes? | 10⁴ non-interacting particles, 10³ orbits; REBOUND SEI comparison | epicycle amplitude and guiding centre preserved to f32 rounding; no secular Jacobi drift; boundary momentum flux conserved | [C1](03-rings-collective.md#c1--shearing-sheet-with-the-sei-integrator-foundational), [D8](01-decide-today.md#d8--domains-and-boundary-conditions-are-first-class) |
| X-5 | Do hard-sphere contacts reproduce restitution, dispersion and a closed ledger deterministically? | pair sweeps; 10⁵ dense patch at τ = 1 | ε(v) matches law to f32 tolerance; ledger closes to 1e-6 per pair and 1e-5 for the patch; dispersion and filling factor consistent with REBOUND and kinetic theory; identical hash on rerun | [K2](04-contacts.md#k2--contact-model-hard-spheres-first-soft-spheres-later), [K3](04-contacts.md#k3--deterministic-resolution-without-float-atomics) |
| X-6 | How wrong are published collision scaling laws against public SPH outcomes? | Timpe et al. dataset (~10⁴ collisions), CPU | report residual distribution and regime accuracy; no pass threshold, the residual becomes the fast layer's stated uncertainty | [I1](05-impacts-fragmentation.md#i1--collision-outcome-scaling-laws-cheapest-layer-start-here) |
| X-7 | Can a phase-space sheet replace dense points for ring density and rendering? | 262k-tracer lattice versus 1M points, render pipeline | radial L1 ≤ 2% in regular regions; stretch metric flags ≥ 90% of chaotic tracers; frame time no worse | [A3](09-hybrid-analytic.md#a3--phase-space-sheet-lagrangian-tessellation-for-density-and-rendering) |
| X-8 | Can self-gravity enter the WH kick without degrading today's gates? | existing lane fixture with a constant synthetic perturbation buffer | original short-run gates unchanged | [G2](02-gravity.md#g2--kick-path-integration-hybrid-symplectic), [D6](01-decide-today.md#d6--coupling-is-a-schedule-of-declared-operators) |

## Tier 2 · First physics claims (after Tier 1)

| ID | Question | Depends on | Pass |
|---|---|---|---|
| X-9 | Self-gravity wakes in a shearing patch | X-3, X-4, X-5, X-1 | published: inner pitch within ±5° of 25°, outer 10–16°, spacing within ±30% of λ_cr (Michikoshi et al. 2015); τ = 0.2 control shows none; box-size convergence by 10 λ_cr ([C2](03-rings-collective.md#c2--validation-ladder-for-collective-phenomena-foundational-as-a-protocol)) |
| X-10 | Global massive-ring self-gravity by polar particle-mesh | X-0a, X-1 | m-mode forces and net torque match direct sum at matched softening (CPU f64 prototype first) ([G3](02-gravity.md#g3--polar-or-log-polar-particle-mesh-for-global-thin-rings)) |
| X-11 | Conservative fragment generation | X-0b, X-6 | exact mass ledger, momentum and angular momentum to 1e-12 per event; distributions consistent with Childs & Steffen benchmark ([I2](05-impacts-fragmentation.md#i2--conservative-fragment-generation-in-n-body)) |
| X-12 | Forced-ellipse Encke as a precision challenger | EXP-032 concluded | original A6 and A8 thresholds on the original subset, declared as a new formulation with its own reference ([A1](09-hybrid-analytic.md#a1--analytic-skeleton-plus-encke-residual-with-a-per-tracer-invariant-monitor)) |
| X-13 | Power-of-two rungs for tracers near the moon | X-2, profile showing encounter neighbourhoods dominate | no secular Jacobi slope over 10⁵ periods; error within 2× all-finest reference; ≥ 3× work reduction ([T2](07-time-integration.md#t2--power-of-two-rungs-for-massless-tracers)) |
| X-14 | Merge/split noise per cycle | X-0b | per-operation conservation to 1e-13; physical distributions indistinguishable from never-remeshed control; RMS eccentricity growth < 1% ([R1](06-adaptive-resolution.md#r1--moment-constrained-merge-and-split)) |
| X-15 | Stagnant-lid thermal model against an oracle | X-0b | final mantle temperature within 20 K; heat flux within 5%; step-size insensitivity < 2 K from 1 to 100 Myr ([H2](08-thermal-inventories.md#h2--parameterized-stagnant-lid-thermal-evolution-with-radiogenic-heating)) |
| X-16 | Collision residual surrogate with conformal intervals | X-6 | 90% intervals reach 88–92% coverage; ≥ 95% of shifted queries routed to fallback; exact mass in accepted outputs ([S2](10-learned-surrogates.md#s2--collision-outcome-emulators-on-top-of-scaling-laws)) |

## Tier 3 · Research programmes (offline, longer)

- **Multiscale ring closure** ([A5](09-hybrid-analytic.md#a5--heterogeneous-multiscale-coupling-local-patches-feeding-a-global-model)): patch-measured ν(τ) driving a 1D ring, compared to a direct ringlet. After X-9.
- **Shear-periodic P³M** ([C3](03-rings-collective.md#c3--self-gravity-in-the-patch)) when patches outgrow direct sums.
- **Surface roughness switch** between wakes and overstability (Ballouz et al. 2017) with soft spheres and friction.
- **Overstability and propellers** as multi-thousand-orbit batch campaigns.
- **f32 planetary SPH**: Sod, Sedov, then two-layer planet equilibrium at 10⁵ and 10⁶, then one published impact at two resolutions ([I3](05-impacts-fragmentation.md#i3--f32-planetary-sph-validated-offline-stage-5-foundation)).
- **LBVH Barnes–Hut** for 3D debris; **symmetric FMM** only if a conservation gate fails ([G4](02-gravity.md#g4--gpu-barneshut-with-a-linear-bvh), [G5](02-gravity.md#g5--symmetric-cartesian-fmm-dual-tree-walk)).
- **Symplectic resonance maps** as tracer level of detail ([A2](09-hybrid-analytic.md#a2--symplectic-mappings-as-a-level-of-detail-representation)).
- **MLS-MPM** for small strength-dominated bodies ([I7](05-impacts-fragmentation.md#i7--material-point-method-for-small-strength-dominated-bodies-promising-underused)).

## Order of work

The shortest path that makes every later phase cheaper:

1. Write the [decisions](01-decide-today.md) up as ADR proposals for review (no code).
2. X-0a and X-0b: the primitive library and the ledger. Everything else uses them.
3. In parallel, CPU-only: X-2 (encounters), X-6 (scaling laws), X-0c.
4. X-1 and X-8: gravity precision and kick plumbing.
5. X-3, X-4, X-5: shearing patch with deterministic contacts.
6. X-9: first collective-physics claim.

X-7 (phase-space sheet) is independent and can run at any point; it is the cheapest visible improvement.

## Stopping and failure responses

- If X-0a cannot reach bitwise determinism at acceptable cost, record the cost, relax determinism to "statistically reproducible" only by an explicit ADR, and add ensemble-based validation to every protocol.
- If X-1 shows f32 local separations cannot reach the proposed tail, evaluate double-single arithmetic (the math64 work) before any tree.
- If X-2 needs more than 5% redo or fails reversibility, keep ADR-014's stop-and-flag policy for crossings.
- If X-9 fails the τ = 0.2 control or box convergence, do not proceed to global self-gravity claims; diagnose contacts and gravity separately (collisionless, contact-only, gravity-only cases per ADR-019).
- If X-6 residuals are larger than the variation users would act on, label in-session impact outcomes qualitative and prioritise X-16 and catalogue growth.
