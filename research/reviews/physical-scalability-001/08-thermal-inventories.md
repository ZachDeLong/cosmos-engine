# Long-term thermal evolution and material inventories

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Hybrid analytic](09-hybrid-analytic.md) · [Sources](sources.md)

**Bottom line.** Thermal evolution at the fidelity a persistent sandbox needs is cheap: parameterized 0D mantle and core models with a 1D conductive lid cost microseconds per body step on the CPU and are well validated in the planetary literature. The hard part is architectural: every process must post its energy and mass to a ledger so that impact heat, tidal heat, radiogenic heat and radiated heat close, and slow physics must couple to fast orbital dynamics through rates under time acceleration. None of this needs the GPU.

## H1 · Double-entry ledger with provenance

**Foundation.** Each conserved quantity Q (mass per species, energy, angular momentum) is held in accounts (bodies and reservoirs). Every process posts a debit and a credit, so Σ_accounts Q(t) = Q₀ + Σ(external sources − sinks), and the closure residual is a diagnostic. Composition merges are mass-weighted and exact: c = (m₁c₁ + m₂c₂)/(m₁ + m₂). Radioactive decay has an exact solution for any step, N(t + Δt) = N e^{−λΔt} with the daughter gaining N(1 − e^{−λΔt}), so it is safe under arbitrary time acceleration. Provenance: each parcel carries an origin-label vector, as in SPH origin tracking (Burger, Maindl & Schäfer 2018) and composition tracking through accretion and erosion (Carter et al. 2015; Dwyer, Nimmo & Chambers 2015).

**Cost.** O(N_parcels × K species) memory; O(K) per merge or fragment event.

**Failure modes.** Fragments below the resolution floor vanish unless booked to an explicit "unresolved debris" account. f32 reductions cannot close a ledger (10⁶ f32 summands give ~1e-4 relative error or worse). Merge rules bias chemistry; outcomes depend on the collision model (Carter et al.; Dwyer et al.).

**Fit.** Mass in integer units (u64 or i128 multiples of a quantum) for exact closure; energy in f64 with compensated summation; audited on the CPU; account IDs and the composition schema in the versioned save format. This is [D1](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic) and [D12](01-decide-today.md#d12--stable-identity-with-lineage).

**Smallest experiment.** 10⁶ randomized merge, fragment and decay events over 10³ bodies, save and load every 10⁴ events. Pass: mass residual exactly zero; energy closure within 1e-12 relative; reloaded state bit-identical; decay over one step of Δt equals 10³ steps of Δt/10³ within 1e-14.

## H2 · Parameterized stagnant-lid thermal evolution with radiogenic heating

**Foundation.** Mantle: ρ_m c_m V_m (1 + St) dT_m/dt = −q_m A_m + q_c A_c + V_m Q_rad(t) (+ tidal). Core: ρ_c c_c V_c dT_c/dt = −q_c A_c. Radiogenic heating Q_rad = ρ_m Σᵢ Cᵢ₀ Hᵢ exp(−t ln 2/τᵢ), with half-lives ²⁶Al 0.717 Myr, ⁴⁰K 1.25 Gyr, ²³⁵U 0.704 Gyr, ²³⁸U 4.47 Gyr, ²³²Th 14.0 Gyr. Boundary-layer flux q = kΔT/δ with δ = D(Ra_crit/Ra)^{1/3}, Ra = αρgΔT D³/(κη(T)) and Arrhenius viscosity. In the stagnant-lid regime the convecting temperature difference is a rheological scale ≈ a·RT_m²/E with a of order 2–3 (model dependent). The lid is a 1D conduction problem ρc ∂T/∂t = r⁻²∂_r(k r² ∂_r T) + Q. Applied to Mars by Morschhauser, Grott & Breuer (2011) and reviewed by Grott et al. (2013).

**Cost.** O(1) state for the 0D part; implicit tridiagonal lid solve O(N_r), N_r ~ 10²–10³: microseconds per body step.

**Failure modes.** Calibrated only for the stagnant-lid regime (no mobile-lid or episodic transitions); systematic uncertainty in the Nusselt–Rayleigh exponent and the rheological constant; no lateral heterogeneity from impacts; crust production and dehydration are themselves parameterized.

**Implementations.** VPLanet (Barnes et al. 2020; C; thermal interior, radiogenic and tidal modules) as an offline oracle. Rust stiff solvers exist (diffsol, BDF and SDIRK families), but a hand-written implicit Euler or TR-BDF2 suffices.

**Smallest experiment.** Reproduce one VPLanet or Morschhauser-style Mars run with identical parameters. Pass: mantle temperature at 4.5 Gyr within 20 K; surface heat flux within 5%; ledger closure (radiogenic heat in = ΔU + heat radiated) within 1e-9; changing the step from 1 Myr to 100 Myr moves the final temperature by less than 2 K (L-stability under time acceleration).

## H3 · Tidal heating with Maxwell or Andrade rheology

**Foundation.** For a synchronous, low-eccentricity body, Ė = −(21/2) Im[k₂(ω)] G M_p² R⁵ n e²/a⁶. For a homogeneous body k₂ = (3/2)/(1 + 19μ̃/(2ρgR)) with complex rigidity μ̃ = 1/J(ω); Maxwell J = 1/μ − i/(ηω); Andrade adds β(iω)^{−α}Γ(1 + α), α ≈ 0.2–0.3 (Efroimsky 2012). Viscosity η(T) closes a thermal–orbital feedback loop (Io-type equilibria or runaways). Orbital energy lost must equal heat deposited: a ledger entry.

**Cost.** O(1) per body homogeneous; O(N_layers) per frequency for layered propagator models.

**Failure modes.** e² truncation is poor above e ~ 0.1–0.2; constant-Q and constant-time-lag models are not physical rheologies (Efroimsky & Makarov); the feedback can be stiff.

**Implementations.** TidalPy (Python) as an oracle only; its licence carries a non-commercial clause.

**Smallest experiment.** k₂(ω) for Maxwell and Andrade at three frequencies against an oracle to 1e-6; 10⁴ coupled secular steps for an Io-like body with orbital energy loss equal to deposited heat within 1e-10.

## H4 · Impact heat deposition and magma-ocean cooling

**Foundation.** Deposit a fraction h of the impact kinetic energy ½μv² in an isobaric core of about the impactor's size, falling off as (r_ic/r)^m outside it; heated zones in Moon- to Mars-sized bodies spread and cool on accretion timescales (Monteux et al. 2007). Magma-ocean cooling with a radiative top boundary F = εσ(T_s⁴ − T_eq⁴); lifetimes range from a few thousand years without an atmosphere to about a million years with a steam atmosphere (Lebrun et al. 2013). The fraction h and exponent m vary with material and velocity; the survey did not verify specific values.

**Failure modes.** Spherical symmetry erases localized heating; isobaric-core fits are material- and velocity-specific; magma-ocean lifetime depends strongly on atmospheric physics, which the plan keeps out until independently verified, so the first model should be the no-atmosphere radiative limit and labelled so; the rheological transition near 40% melt is a discontinuity needing event detection.

**Fit.** CPU f64 radial grid plus optional surface "heat patches" drawn on the GPU for visualization only; the ledger stays authoritative on the CPU.

**Smallest experiment.** One impact into a radial grid plus surface patch. Pass: booked heat equals h × kinetic energy within 1e-12; patch relaxation matches analytic spherical conduction within 2% at three times; no-atmosphere solidification time within a factor of three of Lebrun et al.'s no-atmosphere case.

## H5 · Time acceleration: splitting, implicit and exponential integrators, multirate coupling

**Foundation.** Strang splitting between a fast symplectic orbital map and slow stiff physics. Slow physics (conduction, decay, cooling) uses L-stable implicit methods (BDF, ESDIRK). Exponential integrators for u′ = Lu + N(u): u_{n+1} = e^{hL}u_n + hφ₁(hL)N(u_n), φ₁(z) = (e^z − 1)/z, exact for linear conduction plus decay (stiff order reduction is possible; Hochbruck & Ostermann 2010). Under extreme acceleration the orbit is replaced by averaged secular rates (da/dt, de/dt, dϖ/dt), which is the heterogeneous multiscale method pattern ([hybrid](09-hybrid-analytic.md#a5--heterogeneous-multiscale-coupling-local-patches-feeding-a-global-model)).

**Failure modes.** Averaging fails at resonance crossings and captures, where fast and slow dynamics couple; splitting breaks bit-reproducibility unless the substep schedule is deterministic.

**Decision today.** A `SlowSubsystem` interface (`rates(state)`, `advance(dt)`, `ledger_postings()`) on the CPU in f64 and a `FastSubsystem` for orbits, coupled only through rates and ledger postings, with a deterministic schedule ([D6](01-decide-today.md#d6--coupling-is-a-schedule-of-declared-operators)).

**Smallest experiment.** A coupled Io-like tidal–thermal system run with a tight-step reference and with 10³× averaged or multirate acceleration. Pass: final temperature and eccentricity within 1%; ledger closure within 1e-8; save and restore at the midpoint bit-identical to an uninterrupted run. This is the plan's Stage 6 gate ("restart tests and energy budgets survive time acceleration") in miniature.

## Ranked

1. **H1** now, as part of [D1](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic). It costs nothing while tracers are massless and is the hardest thing to retrofit.
2. **H5 interface** now (design only).
3. **H2** as the first Stage 6 physics, against VPLanet or Morschhauser.
4. **H3** and **H4** when bodies with orbits and impacts persist.
5. A learned thermal surrogate is not justified: the 0D model already costs microseconds. Agarwal et al. (2020) emulated 2D convection, which is the expensive part; that is the only place a surrogate would pay ([surrogates](10-learned-surrogates.md)).

**Limited application in interactive simulation:** a double-entry ledger with provenance labels as a save-format primitive; exact exponential decay steps that make radiogenic heating independent of time acceleration.
