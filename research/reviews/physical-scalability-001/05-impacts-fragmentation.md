# Planetary fragmentation, hydrodynamics and impact simulation

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Learned surrogates](10-learned-surrogates.md) · [Sources](sources.md)

**Bottom line.** Converged giant-impact hydrodynamics is offline work and will stay so on one consumer GPU. Kegerreis et al. (2022) ran Moon-forming impacts at 10⁴–10⁸ SPH particles: distinct satellites appeared only above about 10^6.5 particles, reliable formation needed about 10⁷, and satellite masses and orbits were still not fully converged at 10⁸. Bulk properties such as post-impact rotation period do not converge below about 10⁷ (Kegerreis et al. 2019). Interactive impacts must therefore come from cheaper layers: published scaling laws, catalogue interpolation of offline SPH outcomes, and conservative fragment generation, with their errors measured against public SPH datasets. The plan's ordering (Stage 4 before Stage 5, "offline small impact model first") is supported by the literature.

The foundational work is a **collision-resolver boundary with a mandatory ledger** and a **material/EOS trait**, not any hydro method.

## I1 · Collision-outcome scaling laws (cheapest layer, start here)

**Foundation.** Leinhardt & Stewart (2012) use the reduced specific impact energy Q_R = μv²/(2M_tot), with μ the reduced mass. In the disruption regime the largest remnant is M_lr/M_tot = 1 − ½ Q_R/Q′*_RD, with a power law in the super-catastrophic regime; Q*_RD in the gravity regime scales with the combined body's radius squared and density, with a calibration constant for strong versus fluid bodies. The paper also gives regime boundaries (merge, partial accretion, hit-and-run, erosion) and a fragment size distribution (Stewart & Leinhardt 2012). Genda, Kokubo & Ida (2012) fit a critical velocity for merging versus hit-and-run as a function of mass ratio Γ and impact angle through Θ = 1 − sin θ from over 1,000 SPH runs. Gabriel et al. (2020) improved the hit-and-run transition and include differentiated bodies. For craters and ejecta, Holsapple π-scaling gives crater size in gravity (π₂ = ga/U²) and strength (π₃ = Y/ρU²) regimes; Housen & Holsapple (2011) give ejecta speed–position relations with exponent μ between about 0.41 (porous) and 0.55 (non-porous). Constants should be taken from the papers; the survey did not re-verify all coefficient values.

**Cost.** O(1) per collision, microseconds on the CPU.

**Failure modes.** Disagreements of up to an order of magnitude in Q*_RD across simulation sets have been reported; most fits assume non-spinning, undifferentiated bodies; no thermal or vapour output; disruption energies may be underestimated by tens of percent at common SPH resolutions (Gabriel & Cambioni 2023 review). π-scaling's point-source assumption fails when the crater is only modestly larger than the impactor.

**Fit.** Pure Rust f64 functions.

**Smallest experiment (the best first experiment of Stage 4).** Implement Leinhardt–Stewart, Genda and Gabriel. Score them against the Timpe et al. (2020) public dataset (about 10⁴ SPH collisions of rotating, differentiated bodies, 12 input parameters, on Dryad). Report the residual distribution of largest-remnant mass fraction and regime-classification accuracy. Zero GPU time; the residual distribution becomes the published uncertainty of the fast layer. Before comparing, record the dataset's EOS and material model so the comparison respects "matching material assumptions" (Stage 5 gate).

## I2 · Conservative fragment generation in N-body

**Foundation.** A detected collision is replaced by remnants plus fragments whose mass, linear momentum, angular momentum (orbit plus spin) and composition sum exactly to the inputs; energy is not conserved in bulk and goes to an explicit dissipated or escaped account. Chambers (2013) added hit-and-run and equal-mass fragments above a minimum mass to Mercury. Childs & Steffen (2022) built a REBOUND fragmentation module on Leinhardt–Stewart with bulk-composition tracking (open source), extended to differentiated bodies (arXiv:2406.08588) and to TRACE (arXiv:2505.04399). SHARD (Crespi, Ali-Dib & Dobbs-Dixon 2026, arXiv:2606.17348) couples REBOUND to a six-dimensional catalogue of SPH outcomes, interpolates the two largest remnants and rebuilds debris by mass-weighted k-means on real SPH debris snapshots, conserving total and water mass; it reports that fragment resolution affects reaccretion, damping and volatile retention. Burger, Bazsó & Schäfer (2020) instead ran a dedicated GPU SPH simulation for every collision in an N-body run.

**Cost.** O(N_fragments) per collision; fragments feed the existing massive-body and tracer paths.

**Failure modes.** The minimum fragment mass is a free parameter that changes outcomes; fragment spin and thermal state are often ignored; fragment counts can explode and need a merge or representative-particle policy ([adaptive resolution](06-adaptive-resolution.md)).

**Smallest experiment.** Reproduce one Childs & Steffen benchmark configuration. Pass: ledger closure exact for mass (integer units) and to 1e-12 for momentum and angular momentum per event; final planet mass and count distributions consistent with their figures.

## I3 · f32 planetary SPH, validated offline (Stage 5 foundation)

**Foundation.** Density ρᵢ = Σⱼ mⱼW(rᵢⱼ, hᵢ); grad-h momentum equation
dvᵢ/dt = −Σⱼ mⱼ[fᵢPᵢ/ρᵢ² ∇ᵢWᵢⱼ(hᵢ) + fⱼPⱼ/ρⱼ² ∇ᵢWᵢⱼ(hⱼ) + Πᵢⱼ∇ᵢW̄ᵢⱼ] − ∇Φ,
with a matching energy equation, Monaghan artificial viscosity with a Balsara switch, and self-gravity from the [gravity solver](02-gravity.md). Known problems: E0 error (nonzero force from uniform pressure), spurious surface tension at density discontinuities (core–mantle and surface–vacuum boundaries, suppressing mixing), tensile instability in solids, and excess viscous heating, which biases vapour fractions. Cheap, validated fixes: the geometric density average force of Gasoline2 (Wadsley et al. 2017) and the boundary treatment of Ruiz-Bonilla et al. (2022) in SWIFT. Initial conditions: WoMa (spinning layered planets) and SEAGen (particle placement).

**Cost.** O(N·N_ngb) per step with N_ngb ≈ 50–200; neighbour search by sorted cells O(N). Recomputing neighbours avoids storing lists (10⁷ × 64 neighbours × 4 B = 2.5 GB). The survey's rough estimate for the RTX 5060 Ti, assuming about 10⁷ particle updates per second for hydro plus gravity, is minutes at 10⁵, hours at 10⁶ and one to two days at 10⁷ (the memory ceiling). This is an UNVERIFIED estimate; it supports "offline" but must not be quoted as a measurement.

**f32 risks.** Absolute positions (handled by anchored coordinates, [D3](01-decide-today.md#d3--choose-interacting-particle-coordinates-for-f32-anchored-fixed-point)), cancellation in hydrostatic pressure gradients (central pressure ~3.6e11 Pa for Earth), drift of internal energy over 10⁵ steps. Conservation reductions in f64 or compensated.

**GPU lesson.** SWIFT's GPU offload of SPH kernels ran 1.8× faster on a tightly coupled Grace-Hopper node but 0.52× on PCIe systems, because of per-step data packing (Nasar et al. 2025). Any GPU hydro here must stay resident end to end.

**Implementations to learn from, not adopt.** SWIFT (C, CPU, planetary EOS), miluphcuda (CUDA, solid bodies with damage, porosity and tabulated ANEOS; the only mature GPU solid-body impact code found), Shamrock (SYCL, Phantom-equivalent, tens of millions of particles per GPU), SPH-EXA (CUDA, astrophysical). salva (Rust) is incompressible SPH for games and does not apply. No Rust compressible or planetary SPH code was found.

**Smallest experiment.** (a) Sod shock and Sedov blast at 2–3 resolutions in f32 and f64, L1 error against the analytic solution. (b) A two-layer Tillotson Earth from WoMa/SEAGen settling in isolation for ~10 h of simulated time at 10⁵ and 10⁶ particles, with pre-registered thresholds on density-profile error, RMS particle speed as a fraction of escape speed, and energy and angular momentum drift. If f32 cannot hold a planet in equilibrium, nothing downstream matters. (c) Only then one published impact at two resolutions, reporting largest remnant, bound disk mass, angular momentum and escaping mass, with the resolution trend as the uncertainty.

## I4 · Equations of state and material models

**Foundation.** Tillotson: analytic, f32-friendly, but no temperature, entropy or phase information, and a known discontinuity in the mixed region. ANEOS and M-ANEOS: semi-analytic Helmholtz free energy with phase transitions, used tabulated (forsterite table of Stewart et al. 2019; iron update 2020); Kegerreis 2022 used ANEOS forsterite and Fe85Si15. SESAME is restricted. Strength and damage: Benz & Asphaug (1994, 1999) Grady–Kipp flaws with damage scaling deviatoric stress; porosity by P-α (Jutzi, Benz & Michel 2008) or ε-α (Wünnemann et al. 2006). Strength matters mainly below ~100 km.

**GPU tables in f32.** Bilinear in log ρ and log u; avoid interpolating across phase boundaries; offset internal energy away from zero; a 1000 × 1000 table of four fields is 16 MB.

**Decision today.** A `Material` trait with an f64 CPU reference backend and an f32 GPU table backend sharing the same table files, plus a stored f32-versus-f64 error report per table. Bodies carry a material reference, a composition vector and a thermal state (internal energy or entropy, not only temperature).

**Smallest experiment (CPU).** Tillotson granite and iron plus one ANEOS forsterite table; compare f32 and f64 along the principal Hugoniot and isentropes; report maximum relative error by region.

## I5 · Interface-aware SPH variants (speculative)

Density-independent SPH (Saitoh & Makino 2013; for non-ideal EOS, Hosono et al. 2016), the Reinhardt & Stadel (2017) free-surface and energy-entropy-conserving scheme, and REMIX SPH (Sandnes et al. 2025, J. Comput. Phys. 532, 113907) reduce interface and E0 errors at roughly 1.2–2× the cost. REMIX can produce density oscillations if its normalisation signal speed is tied to sound speed; DISPH needs care at zero or negative pressure. Adopt only if mixing or composition across interfaces becomes a scientific output; test with a two-material blob and planet settling against published figures.

## I6 · Meshless finite mass and moving mesh (speculative)

Hopkins (2015) meshless finite mass solves conservation laws with Riemann problems on effective faces from a kernel partition of unity. Deng et al. (2017, 2019) found that it resolves the core–mantle discontinuity and produces impactor–target mixing that SPH suppresses. Cost about 2–3× SPH; a 3×3 matrix inverse per particle in f32 is ill-conditioned at free surfaces; Riemann solvers with tabulated multi-phase EOS are delicate. No GPU planetary implementation was found. Revisit only with I5.

## I7 · Material point method for small, strength-dominated bodies (promising, underused)

**Foundation.** Particles carry state; a background grid solves momentum: particle-to-grid transfer (mᵢ = Σₚ wᵢₚmₚ), grid momentum update, grid-to-particle transfer and advection. O(N_p + N_grid) per step. It handles contact, large deformation and fracture without SPH's tensile instability. Yan, Michel et al. (2026, arXiv:2604.13136) applied MPM to hypervelocity asteroid impacts with a pressure-dependent yield criterion and a resolution-independent Grady–Kipp fragmentation model, validated against reference results; a related 2026 preprint applies MPM to low-velocity asteroid collisions (arXiv:2609.32468, not reviewed).

**Fit.** MLS-MPM is common in real-time GPU graphics, so the kernel pattern is well known. Particle-to-grid scatter needs integer fixed-point atomics or sort-and-reduce on this stack ([D4](01-decide-today.md#d4--make-accumulation-order-independent-no-float-atomics-in-physics)). Self-gravity must be added separately.

**When.** If rubble piles, small moons or cratering become a goal. Speculative now.

## I8 · Grid hydrocodes

iSALE (academic agreement) and CTH (access controlled) are the references for cratering with strength and porosity. Not suited to self-gravitating whole-planet impacts and not available as open source; useful as published benchmarks only.

## Learned collision surrogates

See [learned surrogates](10-learned-surrogates.md#s2--collision-outcome-emulators-on-top-of-scaling-laws). In short: predict residuals over I1, with calibrated intervals and a domain test, fall back to I1 outside the domain, and project onto exact conservation.

## Ranked

**Foundational now (CPU, no GPU workload):**

1. A `CollisionResolver` boundary with resolvers PerfectMerge, ScalingLaw, CatalogInterpolate, Surrogate (with uncertainty and domain) and OfflineHydro (cached). Every resolver returns remnants, fragments, debris and a dissipated-energy entry, and logs conservation residuals per event ([D1](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic)).
2. I1 scored against the Timpe dataset.
3. I2 with exact ledgers, benchmarked against Childs & Steffen.
4. A dataset hook: every offline hydro run writes a standard outcome record (inputs, remnants, debris, ledger, resolution, EOS version), so a catalogue and surrogate training set accumulate from the first run.

**Foundational for Stage 5, offline:** I3 (Sod, Sedov, planet equilibrium in f32), I4 with one ANEOS table, then one published impact at two resolutions.

**Speculative:** I5, I6, I7, strength and porosity.

**Do not plan for:** real-time converged giant-impact hydrodynamics on one consumer GPU.

**Limited application in interactive planetary simulation:** SHARD-style catalogue interpolation with k-means debris reconstruction as a real-time, conservative representation change; an active-learning loop (scaling law in session, offline SPH queued for out-of-domain collisions, catalogue grows); MLS-MPM for small-body impacts.
