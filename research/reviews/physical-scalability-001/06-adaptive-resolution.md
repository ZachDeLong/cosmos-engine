# Adaptive physical resolution with conservative transitions

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Time integration](07-time-integration.md) · [Sources](sources.md)

**Bottom line.** The literature has good tools for *conservative* changes of resolution, but none of them is free: every split, merge or remesh either conserves a finite set of moments and discards the rest, or adds noise that acts as heating or diffusion. The engine should standardise the *audit* now (what must be conserved, where discarded information is booked) and defer the *method*. The project's own adaptive-reconstruction study (ADR-016, ADR-018) is a field ↔ particle hybrid (R3 below) and should be evaluated under that contract.

The existing rule stands: a camera change never changes physics. Resolution changes are physical operators at tick boundaries, recorded in the replay log.

## R1 · Moment-constrained merge and split

**Foundation.** Replace a group of N particles {mᵢ, xᵢ, vᵢ} by k particles that reproduce the group's mass Σm, centre of mass Σm x, momentum Σm v, angular momentum Σm x×v, kinetic energy Σ½mv² and composition. One output particle cannot match both momentum and kinetic energy unless the inputs share a velocity: the internal dispersion is lost. Vranic et al. (2015) therefore merge N → 2 particles placed symmetrically about the mean momentum, with their separation in velocity fixed by the energy constraint. The general form is a minimum-norm correction of a trial placement subject to linear constraints (mass, centre of mass, momentum, angular momentum) and one quadratic constraint (energy), solved by a few Newton steps on the Lagrange multipliers. SPH splitting uses fixed daughter stencils: 13 daughters on a close-packed pattern (Kitsionas & Whitworth 2002), optimised stencils (Feldman & Bonet 2007), smoothing-length and position choices that minimise density error with a coalescing step (Vacondio et al. 2016), or placement on the Voronoi diagram, which roughly halves the density error (Chiaki & Yoshida 2015).

For self-gravitating particles a merge also deletes the group's internal pair potential. That energy must go somewhere explicit: into the softening (matching the group's self-energy) or into an internal-energy account. No surveyed code does this automatically; it is exactly what the [ledger (D1)](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic) is for.

**Cost.** O(N) per pass when grouped by cell or orbit label; the per-group projection is O(k³) with k ≤ 8.

**Failure modes.** Each cycle injects noise: density error in SPH, artificial eccentricity and inclination dispersion (heating) and enhanced diffusion in a ring. Merging discards higher velocity moments, including the epicyclic shear structure, unless the merge is done in orbital-element space. Naive coalescing often fails to conserve angular momentum (Havasi-Tóth 2018). In f32 planet-frame coordinates the group centre of mass loses about seven digits; do the operation in cell-local coordinates or on the CPU in f64.

**Implementations.** Particle-in-cell plasma codes with merging (OSIRIS is cited by Vranic et al.); SPH refinement in research versions of DualSPHysics (UNVERIFIED in the mainline release).

**Fit.** Good as a rare tick-boundary operator: compact candidate groups on the GPU, read back, project in f64 on the CPU, write back. Conservation becomes an exact audit.

**Smallest experiment (CPU f64, offline).** 10⁵ tracers with one moon. Every 100 moon periods merge 8 → 2 and split 2 → 8 within orbit-label cells, for 10⁴ periods. Pass per operation: mass, centre of mass, momentum and angular momentum to 1e-13 relative; energy to 1e-12 or exactly booked to a dispersion account. Pass physically: surface density and e, i distributions indistinguishable from a never-remeshed control (two-sample tests declared in advance), and RMS eccentricity growth due to remeshing below 1% of the reference. The test gives the *noise per cycle*, which sets how often resolution may change.

## R2 · Superparticles with statistical collisions

**Foundation.** One computational particle stands for n identical bodies. Collision rates between swarms follow a kinetic rate λᵢⱼ = nⱼσᵢⱼΔvᵢⱼ/V and are sampled by Monte Carlo. Variants: only the representative particle changes, keeping the count fixed (Zsom & Dullemond 2008); grouped events with a zoom factor over a large mass range (Ormel & Spaans 2008); stochastic pairwise collisions in grid cells at the physical rate with inelastic loss (Johansen, Youdin & Lithwick 2012). LIPAD (Levison, Duncan & Thommes 2012) carries tracers of given radius, density and total mass, interacts them with embryos by full N-body, applies statistical stirring, dynamical friction and collisional damping, and promotes a tracer to a full body when it grows.

**Invariants.** Mass and expected momentum and energy are conserved in expectation, not per event. Component masses are not individually conserved in the Zsom–Dullemond scheme (critique by Krijt et al. 2016, UNVERIFIED).

**Failure modes.** Poisson noise ∝ 1/√(particles per cell). Dynamical friction between swarms of very different total mass is wrong when n is large, because the superparticle gravitates with its total mass. Results depend on the promotion threshold. Stochastic methods need a counter-based random number generator keyed by (ID, tick) for bitwise replay.

**Fit.** Excellent on the GPU (per-cell, independent) once a deterministic counter-based RNG (Philox or Threefry, integer-only) exists in CubeCL.

**Smallest experiment.** A 1D radial CPU toy that reproduces the analytic constant- and additive-kernel Smoluchowski solutions within 5% in mass-weighted moments using ≤ 200 swarms, then a collisional ring spreading test against the 1D viscous solution of Salmon et al. (2010) within 10% over 10³ periods.

**When.** Only when ring particles collide or accrete and their number exceeds what direct contacts can handle. Not needed for Stage 3's first local patches.

## R3 · Particle ↔ continuum hybrids with flux bookkeeping

**Foundation.** A continuum evolves where it is valid; particles where it is not; the interface exchanges *fluxes* of conserved quantities. The standard planetary example is a 1D viscous ring,
∂Σ/∂t = (3/r) ∂/∂r [√r ∂/∂r (νΣ√r)],
whose mass crossing the Roche limit is converted to discrete moonlets that then evolve by N-body with ring torques (Charnoz, Salmon & Crida 2010; Salmon et al. 2010). SPH-to-N-body handoff after a disruption (Hyodo et al. 2017) is the same pattern in time instead of space. The project's adaptive reconstruction represents a ring region as a residual field over orbit labels and synthesizes tracers on demand; it is a member of this family whose "continuum" lives in label space.

**Cost.** The continuum costs O(grid) per step, with a step set by viscous or shear time instead of orbital phase. Savings scale with the inactive fraction.

**Failure modes.** The continuum needs a closure (ν, pressure, velocity dispersion), which is a model assumption. Wakes, density waves and propellers vanish unless resolved. Synthesizing particles needs an assumed distribution function (for example a Schwarzschild velocity ellipsoid); a wrong assumption creates transients at the interface. Without hysteresis, material ping-pongs across the interface.

**Fit.** 1D or 2D continuum on the CPU in f64 or as a small GPU grid; particles stay on the GPU. The conservation audit is the switching gate.

**Smallest experiment.** A ring with an inner field region and an outer tracer region; drive a moon density wave or a viscous front across the boundary. Pass: total mass and L_z conserved to 1e-12 in f64 bookkeeping; reflected amplitude at the interface below 2% of the wave; Σ(r,t) consistent with an all-particle run within sampling noise over 10³ periods. ADR-018's revisit condition (end-to-end GPU comparison with blinded seeds) is the speed half of the same test.

## R4 · Moment-conserving remeshing in orbit-label space

**Foundation.** Vortex methods periodically interpolate particles onto a lattice with kernels that conserve the first p moments; Monaghan's M′₄ conserves moments 0–2 (Cottet & Koumoutsakos 2000). Arbitrary Lagrangian–Eulerian codes transfer fields between meshes conservatively with bound preservation (Margolin & Shashkov 2003). For a ring, a Cartesian lattice destroys the Keplerian shear structure; the lattice should live in orbit-label coordinates (a, λ) or guiding-centre coordinates.

**Cost.** O(N·Kᵈ) with kernel support K = 4 for M′₄.

**Failure modes.** Each remesh adds numerical diffusion. High-order kernels are not positivity preserving and need limiters.

**Fit.** A fixed-stencil scatter; deterministic only with integer accumulation (D4).

**Smallest experiment.** Remesh a narrow ringlet in (a, λ) every M periods. Pass: mass and L_z conserved to rounding; effective spreading coefficient below 1% of the physical viscous coefficient over 10⁴ periods. The result is the minimum allowed remesh interval M.

## Where this leaves ADR-016 and ADR-018

The surveyed literature supports the shape of the reconstruction study (independent audit labels, direct fallback, hysteresis) and adds two requirements it does not yet state:

1. **A ledger at the interface.** Mass and angular momentum must be exactly transferred, not just approximately reproduced. The tracers are massless today, so this is free to adopt and binding later.
2. **A declared distribution-function assumption** for synthesized tracers, tested by the interface-reflection experiment in R3.

## Ranked

1. Adopt the conservation audit contract now ([D1, D2](01-decide-today.md)); it is the foundational part.
2. R3, because it formalises the existing reconstruction work and has the largest potential saving.
3. R1, when massive particles exist and a merge is needed.
4. R4 as a helper to R3.
5. R2 only when collisional or accreting populations outgrow direct contacts.

**Limited application in interactive planetary simulation:** Vranic two-particle moment-conserving merging (from plasma physics); remeshing in orbit-element space; LIPAD-style promotion of tracers to embryos at a ring's Roche edge (Charnoz et al. 2010) in an interactive setting.
