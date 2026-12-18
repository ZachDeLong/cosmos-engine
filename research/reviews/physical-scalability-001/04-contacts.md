# Collision detection and contact resolution at extreme particle counts

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Rings](03-rings-collective.md) · [Sources](sources.md)

**Bottom line.** The broad phase is a solved problem (sorted uniform grid or linear BVH); the open problems on this stack are **determinism**, **missed contacts outside the patch**, and **choosing a contact model whose free parameters (restitution, friction, roughness) are known to change the physics**. Start with time-stepped hard spheres and a velocity-dependent restitution law in a shearing patch, resolved deterministically without float atomics, with an exact dissipation ledger. Keep soft-sphere DEM for dense aggregates and the fragmentation phase.

## K1 · Broad phase: deterministic sorted grid, shear-aware

**Foundation.** Cell size ≥ 2 r_max; key = cell index (or hash); key–value radix sort of (key, id); cell ranges from adjacent-key comparison; search neighbouring cells (Green 2007/2010, NVIDIA "Particles"). In a shearing sheet, cells crossing the radial boundary look up neighbours with the y-offset (3/2)ΩL_x t mod L_y, or insert one-cell ghost strips. For broad size distributions (impact debris) use a linear BVH: Morton codes, parallel radix-tree build (Karras 2012), per-particle traversal.

**Cost.** Grid O(N) per step (about four radix passes on 32-bit keys), ~16 B per particle plus 8 B per cell; narrow phase O(N n̄). LBVH O(N) build, O(N log N) queries, ~2N nodes × 32 B.

**Failure modes.** Grid cost follows the largest particle; r_max/r_min ≫ 4 makes it expensive. Hashing an unbounded grid causes collisions. Dense clumps (wakes, aggregates) overload cells and cause divergence. Building cells with atomic counters (a common GPU variant) makes slot order nondeterministic.

**Fit.** Radix sort with integer histograms is fully deterministic given a stable id tie-break. Existing WGSL sorts (wgpu_sort, wgpu-algorithms, wgpu-primitives) are algorithm references only, since the project authors shaders in Rust; port to CubeCL with a reduce-then-scan design. Decoupled look-back (OneSweep) needs forward-progress guarantees that WebGPU and Vulkan do not portably provide. This is the same primitive library as [D4](01-decide-today.md#d4--make-accumulation-order-independent-no-float-atomics-in-physics) and [gravity](02-gravity.md).

**Smallest experiment.** 10⁶ random particles in a shearing box. Pass: GPU contact-pair set exactly equals a CPU f64 brute-force or k-d tree set, across the shear boundary at several t; bit-identical across 10 reruns. Smoke timing only.

## K2 · Contact model: hard spheres first, soft spheres later

**Hard spheres (ring baseline).** Detect overlap at the end of the step or by a swept test, resolve instantaneously: v_n′ = −ε(v_n)v_n. With friction the tangential velocity also changes and couples to spin (for solid spheres Δv_t = −(1 − ε_t)(2/7)v_t). Energy dissipated per collision ΔE = ½μ(1 − ε²)v_n² (plus a tangential term), which makes an exact dissipation ledger possible. Restitution laws: Bridges, Hatzes & Lin (1984), and later laboratory fits.

**Soft spheres (SSDEM).** Linear spring–dashpot F_n = −k_n δ − c_n δ̇ or Hertzian F_n = (4/3)E*√R* δ^{3/2}; tangential history spring with a Coulomb cap |F_t| ≤ μ_s F_n; rolling and twisting resistance (Schwartz, Richardson & Michel 2012, pkdgrav). Contact time t_c = π/√(k_n/m* − (c_n/2m*)²); step Δt ≲ t_c/20–50 (rule of thumb); k_n chosen for peak overlap ≲ 1% of the radius. Ballouz et al. (2017) used a rough-particle contact model and found roughness selects overstability versus wakes.

**Cost.** Hard spheres O(N n̄) at the ring-natural step (~1/200 orbit). Soft spheres the same per step but with a step set by t_c, typically 10–1000× more steps for icy metre particles (estimate), plus 32–48 B of persistent tangential state per contact.

**Failure modes.**
- Inelastic collapse in event-driven hard spheres (collision rate diverges); the TC model (Luding & McNamara 1998) suppresses dissipation for very frequent contacts, or switch to soft spheres in dense clusters.
- Time-stepped hard spheres resolve multi-body contacts sequentially, so results depend on order; correctness and determinism are the same problem here.
- Constant ε below the critical value causes runaway cooling to a monolayer.
- Soft spheres: too soft gives artificial compressibility, too stiff collapses the step.
- Restitution and friction laws are themselves uncertain laboratory fits.

**Implementations (references and oracles, none reusable directly).** REBOUND hard-sphere resolution with user ε(v) and several detectors (documented to miss tunnelling contacts); pkdgrav SSDEM (availability UNVERIFIED); Chrono DEM-Engine (CUDA; 1.5e8 elements on two A100s); Blaze-DEM (CUDA, polyhedra); GRAINS (Chrono, non-smooth contact plus GPU tree, rubble piles). Rust: rapier/parry are CPU rigid-body engines, useful as narrow-phase geometry oracles, not as ring engines; wgrapier and nexus are experimental GPU efforts.

**Smallest experiments.** (a) Pair: head-on and oblique collisions over v_n from 1e-5 to 1e-1 m s⁻¹; measured ε matches the law to f32 tolerance; energy ledger closes to 1e-6 relative. (b) Pile: dense non-gravitating patch at τ = 1, ε = 0.5; velocity dispersion and filling factor against REBOUND hard spheres on identical initial conditions and against dense kinetic theory; repeat at ε = 0.9 for the expected heating or cooling relative to the critical ε. (c) Roughness: [rings C2](03-rings-collective.md#c2--validation-ladder-for-collective-phenomena-foundational-as-a-protocol).

## K3 · Deterministic resolution without float atomics

**Method.** Soft forces in gather form: each particle loops over neighbours and sums its own force, evaluating each pair twice with order fixed by the sort; no scatter. Hard-sphere impulses conflict when pairs share a particle. Options: (1) Jacobi, each particle sums impulses computed from start-of-step velocities, deterministic but over-resolves multi-contacts (detect and sub-iterate); (2) graph colouring of the contact graph, then colours in sequence, deterministic if the colouring is; (3) Gauss–Seidel waves over contacts sorted by (id_min, id_max). Dissipated energy and momentum changes accumulate per particle (compensated f32 or emulated f64) and reduce in a fixed tree order. Stochastic terms use a counter-based generator (Philox) keyed by (ID, step).

**Failure modes.** Jacobi leaves residual overlap in stacks; colouring degrades in dense clumps.

**Smallest experiment.** 10⁵-particle dense patch, 10³ steps, run twice. Pass: identical state hash; ΔE_kin + ΔE_pot + E_dissipated = 0 to 1e-5 relative; total linear momentum conserved to f32 rounding without gravity or shear boundary.

## K4 · Missed contacts

**Bound.** max|v_rel|Δt ≤ α·2r_min with α ≈ 0.1–0.2. In a local ring patch relative speeds are about c + 3Ωr with c ~ 2rΩ; at Δt = 2π/(200Ω) the displacement per step is ~0.06–0.1 r, so tunnelling is negligible there (estimate). It is real for impact debris, global frames and moonlet encounters: use a linear swept-sphere time of impact (smallest t in [0, Δt] with |Δx + Δv t| = r₁ + r₂) or conservative advancement.

**Rule.** Compute max|v_rel|Δt/r_min during the broad phase every step; flag or halt on violation; never clamp silently. This mirrors ADR-014's rule for gravitational encounters.

**Smallest experiment.** Fire a fast projectile through a lattice: detected contacts equal the swept-sphere analytic count for α up to 2, and the guard fires above the threshold.

## Ranked

1. K1 and K3 (deterministic sorted grid, gather forces, ordered reductions): foundational infrastructure shared with gravity and SPH.
2. K2 hard spheres with pluggable ε(v) and a closed ledger, in the shearing patch.
3. K4 guard from the first contact kernel.
4. K2 soft spheres with friction, rolling resistance and a persistent contact table, for aggregates, rubble piles and the roughness question.
5. Non-spherical clumps and non-smooth contact dynamics: speculative.

## Decisions today (contact-specific)

- Reserve per-particle radius, mass, spin vector, material ID and stable ID in the interacting-particle layout, even though hard spheres without friction ignore spin.
- A persistent pair table keyed by (id_min, id_max), remapped after each sort, empty for hard spheres but present.
- A boundary interface (open, periodic, shear-periodic with f64 time-dependent offset) shared by gravity and contacts, so ghost logic exists once.
- The collision model as a strategy that declares its own timestep constraint; the scheduler enforces Δt ≤ min(orbit/200, t_c/k, contact CFL).
- Every contact kernel emits its dissipation and momentum ledger entries and the collisional pressure tensor P_xy.

**Limited application in interactive simulation:** deterministic GPU hard-sphere resolution by contact-graph colouring or Jacobi with sub-iteration (ring codes are CPU-serial in contact order; no GPU ring code doing this was found); TC-model hard spheres as a cheap middle ground for dense regions.
