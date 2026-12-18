# Hybrid analytical and numerical representations

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Adaptive resolution](06-adaptive-resolution.md) · [Surrogates](10-learned-surrogates.md) · [Sources](sources.md)

**Bottom line.** The engine already uses the most important hybrid: Wisdom–Holman integrates the dominant Kepler motion analytically and the polar residual state (ADR-009) stores only deviations from a circular reference. The next gains come from (a) carrying more of the known solution analytically so that f32 stores smaller residuals, (b) using analytic resonance and secular theory as *independent checks and level-of-detail representations* rather than replacements, and (c) the heterogeneous multiscale pattern, in which small expensive simulations supply closures to a cheap global model. That last idea is the only route found to "collective physics at planetary scale" within a consumer budget, and it is almost unused in interactive simulation.

The precision study (EXP-032) is in progress under a frozen protocol. Nothing here proposes changing it; A1 is a candidate challenger *after* it concludes.

## A1 · Analytic skeleton plus Encke residual, with a per-tracer invariant monitor

**Foundation.** Encke's method writes r = r_ref(t) + δ, with r_ref an analytic orbit (here: a forced ellipse including the moon's secular forcing, or the circular orbit used today) evaluated in f64 or double-single, and integrates
δ̈ = μ(r_ref/|r_ref|³ − r/|r|³) + a_pert,
using Battin's f(q) form to avoid cancellation. Storing δ in f32 reduces absolute rounding by roughly |δ|/|r|. The forced eccentricity and precession come from secular theory (Laplace–Lagrange; Murray & Dermott); near a first-order (j+1):j resonance the second-fundamental-model Hamiltonian H ≈ −½β(Φ − Φ₀)² − ε cos φ gives libration centres and widths (Deck, Payne & Holman 2013 reduce first-order resonances to one degree of freedom). Analytic models are not trusted inside the moon's chaotic zone (half-width ~1.3 μ^{2/7} a; Wisdom 1980, not re-verified).

**Per-tracer monitor.** For a circular moon and axisymmetric planet each tracer conserves its Jacobi integral. ASM-007 already restricts the diagnostic to that model. Within that restriction, a per-tracer Jacobi drift is an O(1) runtime validity flag ([D9](01-decide-today.md#d9--every-solver-ships-an-error-estimate-and-a-validity-flag)), not only an end-of-run gate like A8. It must not be the sole evidence of accuracy (scientific requirements).

**Cost.** O(N) per step as today; memory unchanged if a tracer stores its label plus f32 δ.

**Failure modes.** First-order secular theory misreproduces frequencies near resonances (e.g. arXiv:2506.13745 for Jupiter–Saturn near 5:2); resonance-location estimates are reliable only near the analytic regime (Cassini Division analysis, arXiv:0911.2438); Encke needs rectification (rebasing r_ref) when |δ| grows; the Jacobi integral fails for an eccentric or migrating moon and after edits.

**Implementations.** celmech (Hadden & Tamayo 2022; Python; GPL-3.0) for disturbing-function expansions and resonance Hamiltonians, as an offline oracle only.

**Smallest experiment (after EXP-032 reports).** 10⁴ tracers from the original lane initial conditions, integrated with f32 Encke about a forced ellipse, f32 as today, and the CPU f64 reference. Pass: Encke meets the original A6 and A8 thresholds where today's path fails; analytic 2:1 libration width within 10% of the measured lane width. A new formulation needs its own declared reference design (scientific requirements), so register this as a separate experiment.

## A2 · Symplectic mappings as a level-of-detail representation

**Foundation.** Wisdom (1982) replaced the high-frequency part of an averaged Hamiltonian by a periodic delta-function kick, H_map = H_slow + 2π δ_{2π}(Ωt) H_fast, for the 3:1 resonance, about 1000× faster than integrating the averaged equations. The Keplerian map (Petrosky 1986; Chirikov & Vecheslavov) gives one kick per perihelion and reduces locally to the standard map. Tracers would carry action–angle variables (Λ, Γ, λ, ϖ) and take one kick per synodic period instead of tens to hundreds of WH steps.

**Cost.** O(N) per map period; the reduction in evaluations for this configuration is unmeasured (UNVERIFIED).

**Failure modes.** Resonance-specific, low-eccentricity, no close encounters; spurious chaos at large kick strength; invalid inside the chaotic zone; overlapping resonances need several kick terms.

**Fit.** A few transcendental functions per tracer per period; actions stored as offsets from reference actions.

**Smallest experiment.** A 2:1 map for 10⁴ tracers with celmech-derived coefficients. Pass: lane width and libration-amplitude distributions match direct WH within 5% (two-sample test) after 8000 periods with ≥10× fewer kernel evaluations. Speculative but high payoff for long secular runs in resonant zones, with direct WH as fallback outside them.

## A3 · Phase-space sheet (Lagrangian tessellation) for density and rendering

**Foundation.** A collisionless population occupies a continuous sheet in phase space that never tears. Tracers seeded on a lattice over orbit labels (a₀, λ₀) are vertices of a mesh; density is the sum over simplices of mass divided by projected area, which resolves caustics and streams with far fewer particles (Abel, Hahn & Kaehler 2012; GPU rendering by Kaehler, Hahn & Abel 2012; adaptive refinement by Hahn & Angulo 2016). For a planar ring the sheet is a 2D surface and rendering it is additive triangle rasterization.

**Cost.** O(N) vertices; connectivity implicit on the lattice (no memory); render O(N + fill).

**Failure modes.** In chaotic zones the sheet stretches exponentially and triangles lose meaning; detect with a per-simplex stretch metric and fall back to point or kernel density, or refine.

**Fit.** Excellent: a wgpu render pipeline pulling vertices from the existing tracer buffer with a lattice index buffer. It also gives the density estimator for the [representation-independent observables (D10)](01-decide-today.md#d10--observables-are-representation-independent-functions) and the reconstruction study's density error, which ADR-016 lists as missing.

**Smallest experiment.** Render a 256 × 1024 lattice (262k tracers) as a sheet and compare to 1M-tracer point density. Pass: radial profile L1 difference ≤ 2% in regular regions; stretch metric flags ≥ 90% of tracers flagged chaotic by a reference indicator; frame time no worse than today's point renderer. Cheap, interactive, and squarely in the engine's goal of physical detail per unit work.

## A4 · Reduced ring models: 1D viscous evolution and streamlines

**Foundation.** ∂Σ/∂t = (3/r)∂_r[√r ∂_r(νΣ√r)] minus the divergence of satellite torque density; Lindblad torques (Goldreich & Tremaine 1979) act only at Lindblad and corotation resonances; a gap opens when satellite torque exceeds viscous torque. Salmon et al. (2010) use a wake-based ν(Σ, τ). The streamline formalism (Borderies, Goldreich & Tremaine; reviewed by Longaretti) models narrow eccentric ringlets with O(N_streamlines) state.

**Cost.** O(N_r) per step with N_r ~ 10³: effectively free.

**Failure modes.** The viscosity prescription dominates the uncertainty; 1D loses wakes, edge modes and nonlinear waves. **Massless tracers feel no torque and have no viscosity, so A4 does not apply to today's ring.** It becomes the global coarse model once rings carry mass.

**Smallest experiment.** Reproduce the Salmon et al. spreading timescale within a factor of 2 with mass and angular-momentum ledger closure ≤ 1e-10.

## A5 · Heterogeneous multiscale coupling: local patches feeding a global model

**Foundation.** The heterogeneous multiscale method (E & Engquist 2003) and equation-free computation (Kevrekidis et al. 2003) couple a macroscopic model whose closure is unknown to short, small microscopic simulations that supply the missing data on demand. Scale separation lets each micro-simulation be much smaller than the macro domain. For rings: the macro model is A4 (Σ(r, t), possibly with azimuthal modes); the micro model is a shearing patch ([rings C1–C3](03-rings-collective.md)) run at the local (τ, r̃_h, Ω, ε) to measure the pressure tensor, viscosity and dispersion; results are cached in a table keyed by local state and reused. The same pattern covers [thermal evolution](08-thermal-inventories.md#h5--time-acceleration-splitting-implicit-and-exponential-integrators-multirate-coupling) (orbit averaged to secular rates) and [impacts](05-impacts-fragmentation.md) (offline hydro outcomes cached as a catalogue).

**Cost.** Macro cost plus (number of distinct local states) × (patch cost). With caching and smooth closures, the patch count is small. This is how a ring that needs 10¹⁵ particles to resolve globally can carry wake-calibrated physics at all.

**Failure modes.** Requires scale separation: fails where macro gradients vary on the patch scale (sharp edges, gaps, propellers), where non-local transport matters (ballistic transport), or where the closure has memory (overstable oscillations). The patch must reach statistical equilibrium within its run time; closures inherit patch-size artefacts (box-size convergence, [C2](03-rings-collective.md#c2--validation-ladder-for-collective-phenomena-foundational-as-a-protocol)). Uncertainty in the closure must propagate to the macro observable.

**Fit.** Patches are GPU batch jobs; the macro model and cache are CPU f64. The engine's [domains (D8)](01-decide-today.md#d8--domains-and-boundary-conditions-are-first-class) and [schedule (D6)](01-decide-today.md#d6--coupling-is-a-schedule-of-declared-operators) are the prerequisites.

**Smallest experiment.** Offline, after the patch ladder passes: measure ν(τ) from patches at 6–8 optical depths without self-gravity, fit a closure with uncertainty, and run A4 for a narrow ringlet spreading. Compare with a direct (smaller, non-gravitating) global particle ringlet at matched parameters. Pass: spreading rate within the propagated closure uncertainty. This is research-grade and the one experiment in this review that could produce a publishable method in its own right.

## A6 · Distribution-function (Vlasov) solvers

A grid Vlasov solver in action–angle form, ∂f/∂t + ω(J)·∂_θ f + ε{f, H₁} = 0, is the continuum version of the reconstruction study's residual field. Six-dimensional Vlasov (Yoshikawa, Yoshida & Umemura 2013) shows the costs: memory scales with the phase-space grid, and filamentation causes numerical diffusion and recurrence. A 2D-action × 2D-angle version is feasible but ranks below A3. Speculative.

## Ranked

1. **A3** phase-space sheet: cheap, interactive, immediately useful for rendering and as a density estimator.
2. **A1** forced-ellipse Encke and per-tracer Jacobi flag, as a precision challenger after EXP-032.
3. **A5** as the long-term strategy for collective physics at scale; first experiment after the patch ladder.
4. **A4** when rings carry mass.
5. **A2** speculative, in resonant zones only.
6. **A6** research only.

**Limited application in interactive planetary simulation:** phase-space sheet tessellation for rings (established in cosmology, essentially unused for rings); heterogeneous multiscale coupling of shearing patches to a global ring model; Wisdom-type maps as tracer level of detail; per-tracer Jacobi drift as a runtime fallback trigger; streamline models for narrow eccentric ringlets.
