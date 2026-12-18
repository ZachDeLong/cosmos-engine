# Self-gravitating planetary rings and collective phenomena

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Gravity](02-gravity.md) · [Contacts](04-contacts.md) · [Sources](sources.md)

**Bottom line.** Collective ring physics (self-gravity wakes, viscous overstability, propellers, collisional velocity dispersion) is resolved in the literature in **local shearing patches**, not global rings, and the reason is arithmetic, not convenience. The engine should add a shearing-sheet domain with the same kernel shape as today's Wisdom–Holman step, pre-register a validation ladder against published quantitative targets, and label any global massive-ring run as a scaled analogue.

## Scale

The Toomre critical wavelength sets the scale of wakes:

λ_cr = 4π²GΣ/κ² (κ = Ω for a Keplerian ring), Q = σ_r Ω/(3.36 GΣ).

**Saturn's A ring** (Σ ≈ 400 kg m⁻², r ≈ 1.3e8 m, Ω ≈ 1.3e-4 s⁻¹): λ_cr ≈ 61 m. With 1 m particles at optical depth τ = 0.5, a patch 10 λ_cr on a side (the size used by Michikoshi et al. 2015) holds about 6e4 particles. The whole A ring (area 1.2e16 m²) would hold about 1.9e15. A global, wake-resolving A ring is out of reach by about nine orders of magnitude on any hardware, consistent with the largest published global ring run (Chariklo's rings, about 3e8 particles on a supercomputer; Michikoshi & Kokubo 2017).

**The engine's synthetic ring** (planet mass 1, ring 0.55–0.85, area 1.32): λ_cr ≈ 10 M_ring at r = 0.7. Requiring about ten particles per λ_cr per dimension gives the particle count needed to resolve wakes globally:

| Ring-to-planet mass | λ_cr | Particles for 10 per λ_cr |
|---:|---:|---:|
| 2.7e-8 (Saturn-like) | 2.8e-7 | 1.7e15 |
| 1e-6 | 1.0e-5 | 1.3e12 |
| 1e-4 | 1.0e-3 | 1.3e8 |
| 1e-3 | 1.0e-2 | 1.3e6 |
| 1e-2 | 1.0e-1 | 1.3e4 |

(Computed for this review; ten per wavelength is a resolution assumption, not a published criterion.)

So a 10⁶–10⁷ particle global ring can show self-gravitating structure only if the ring carries ≳1e-3 of the planet's mass, a massive debris disk like a proto-lunar disk, not Saturn's rings. Such a run can match the local dimensionless parameters (τ, r̃_h, restitution) while having λ_cr/r about 10⁴ times larger than a real ring. That is a legitimate analogue but must be labelled as one, per the vision's rule that a mode states which guarantees it gives up.

At N = 10⁶ and τ = 0.5 the particle radius is about 4.6e-4 in these units; with M_ring = 1e-3 the scaled Hill parameter r̃_h = (2m/3M_p)^{1/3} a/(2s) is about 0.66, inside the regime where wakes and gravitational sticking compete. This places a global massive analogue in a physically interesting but expensive regime.

## C1 · Shearing sheet with the SEI integrator (foundational)

**Foundation.** In a frame co-rotating at Ω at radius a (x radial, y azimuthal), Hill's equations are ẍ − 2Ωẏ − 3Ω²x = f_x, ÿ + 2Ωẋ = f_y, z̈ + Ω_z²z = f_z, with f from mutual gravity and contacts. Shear-periodic boundaries (Wisdom & Tremaine 1988): a particle leaving through x = ±L_x/2 re-enters shifted in y by ±(3/2)ΩL_x t (mod L_y) with ẏ changed by ±(3/2)ΩL_x; ghost images move at the same speed. The symplectic epicyclic integrator SEI (Rein & Tremaine 2011) splits motion into the exact force-free epicycle plus a kick: symplectic, time-reversible, second order, and exact without mutual forces, the shearing-sheet analogue of Wisdom–Holman.

**Cost.** O(N) drift with a few trigonometric evaluations per particle per step; memory as today.

**Failure modes.** Local by construction: no curvature, radial Ω gradient or global modes launched at resonances. Boxes smaller than a few λ_cr suppress or distort wakes; periodicity can lock artificial pitch angles (fix: box-size convergence). Inflating Ω_z to mimic vertical self-gravity (e.g. 3.6Ω in Lehmann et al. 2018) is a modelling choice and must be recorded.

**Implementations.** REBOUND (C, GPL-3.0): SEI, shear-periodic ghost boxes, tree gravity and collision search. Use as an external oracle only (licence).

**Fit.** Excellent: same shape as the GPU WH kernel. Positions relative to the patch centre (km scale) give f32 resolution ~1e-4 m, fine for metre particles. Compute the shear offset from f64 time on the CPU and pass it in, so it does not accumulate f32 error.

**Smallest experiment.** 10⁴ non-interacting particles on epicycles for 10³ orbits: guiding-centre drift and epicycle amplitude preserved to f32 rounding with no secular Jacobi drift; boundary remapping conserves the box-integrated azimuthal momentum flux; identical initial conditions compared to REBOUND SEI.

## C2 · Validation ladder for collective phenomena (foundational as a protocol)

Published quantitative targets in order of cost. Particle counts assume the scale above.

| Phenomenon | Controls | Published target | Size and duration |
|---|---|---|---|
| Velocity dispersion without self-gravity | constant ε, or Bridges et al. ε(v) = min(1, (v_n/v_c)^−0.234), v_c = 0.0077 cm s⁻¹ | thermal equilibrium only below a critical ε(τ) (Goldreich & Tremaine 1978; numeric value UNVERIFIED); dense-gas kinetic theory σ(τ), ν(τ) (Latter & Ogilvie 2008) | 10³–10⁴, tens of orbits |
| Wake onset | τ, r̃_h, ε | wakes for Q ≲ 2; onset τ ≳ 0.08 r̃_h⁻³ (r̃_h ≲ 0.5) and τ ≳ 0.2 r̃_h^−3/2 (r̃_h ≳ 0.5); none for ε > 0.7 (Michikoshi et al. 2015) | L = 10 λ_cr; equilibrium after ~5 orbits; analyse 5–20 |
| Wake geometry | same | outer pitch ≈ 12–14°; inner ≈ 25° at r̃_h = 0.81, τ > 0.5; spacing ≈ λ_cr (Michikoshi et al. 2015); observed A ring ≈ 20–25° (Salo et al. 2004) | 2e3–7.5e5 particles |
| Viscosity | r̃_h, Σ | wake-dominated ν ∝ r̃_h⁵ G²Σ²/Ω³ (Daisaka, Tanaka & Ida 2001; prefactor UNVERIFIED) | measure translational, collisional, gravitational parts separately |
| Viscous overstability | τ ≳ 1, β = d ln ν/d ln τ | wavelengths 100–300 m; onset β ≳ 1; weak self-gravity promotes it, strong wakes suppress it (Mondino-Llermanos & Salo 2023) | radial 2–50 km by 10–30 m, 10⁴–10⁶ particles, 10³–10⁴ orbits |
| Propellers | moonlet Hill radius | S-shaped gaps separated by ~4 r_H (Lewis & Stewart, via secondary source); stochastic migration (Rein & Papaloizou 2010) | elongated patches 10⁵–10⁶ (Michikoshi & Kokubo 2011) |
| Density and bending waves, edges | satellite resonances | need a global or forced semi-global model | not a local patch |
| Ballistic transport | meteoroid ejecta | ~100 km wavelengths; continuum models (Latter, Ogilvie & Chupeau 2012–2014) | not particles |

**Key scientific risk.** Ballouz, Richardson & Morishima (2017) found that particle surface roughness decides the phenomenon: rough particles produced axisymmetric overstability, smooth ones self-gravity wakes. Friction and rolling resistance are first-order controls, not details ([contacts](04-contacts.md)).

**Smallest experiments.**
- **Wakes.** τ = 0.5, r̃_h = 0.82, Bridges ε, L = 10 λ_cr, ~6e4 particles, 20 orbits. Pass: inner pitch within ±5° of 25°, outer within 10–16°, azimuthal power peak within ±30% of λ_cr. Control at τ = 0.2 (below threshold) must show no wakes. Gravity by tiled direct sum (G1), which at 6e4 particles costs about 10 ms per evaluation at EXP-006 throughput.
- **Box size.** Repeat at L = 2, 4, 10, 20 λ_cr; pre-register convergence of pitch and spacing by 10 λ_cr.
- **Roughness.** Repeat the wake run with smooth versus rough contacts and check the qualitative Ballouz switch.

## C3 · Self-gravity in the patch

Published approaches: direct sum with a cutoff at the box size (Michikoshi et al. 2015 on GRAPE-DR); tree with shearing ghost boxes (REBOUND); radial Fourier gravity without particle-scale terms for overstability (Lehmann et al. 2018). Scaling step for this engine: shear-periodic P³M, with mass deposited at the last time the boundary was aligned and FFT-solved (Koyama & Ostriker 2009), plus a direct short-range term sharing the contact grid. Particle–mesh alone smooths away pair binding at r̃_h ~ 1 and understates clumping, so the split scale and kernel must be declared. f32 FFT rounding on a 1024² grid is ~1e-6 relative, acceptable but to be measured against f64. Smallest experiment: frozen 6e4-particle wake snapshot, P³M forces against f64 direct sum including ghost images; report median and 99th-percentile relative force error versus mesh spacing and cutoff (proposed tolerance ≤1e-3 median, ≤1e-2 p99, a project choice, not a published threshold).

## C4 · Kinetic theory and hydrodynamics as checks and future coarse representation

Dense-gas (Enskog-type) kinetic theory for inelastic spheres gives the pressure tensor P_ij(τ, ε), hence shear and bulk viscosity and an overstability criterion (Latter & Ogilvie 2008); ν = (P_xy/Σ)/(−(3/2)Ω). Non-isothermal hydrodynamics with N-body-calibrated transport reproduces N-body overstability for moderate-to-strong self-gravity, deviating most when self-gravity is weak (Lehmann et al. 2018). Grids cost O(M) per step, orders of magnitude below particles, but closures fail where granular structure dominates (wakes at r̃_h ~ 1, clumping).

**Use now.** Record the translational (Σ m vᵢvⱼ/A) and collisional (Σ Δpᵢ rⱼ/(AΔt)) pressure tensor in every patch run. It is a cheap independent check, and it is the calibration data a later [multiscale coupling](09-hybrid-analytic.md#a5--heterogeneous-multiscale-coupling-local-patches-feeding-a-global-model) needs.

## C5 · Global ring modes

Self-gravitating global modes (density waves at satellite resonances, edge modes, m-mode instabilities in massive disks) need a global domain with a long-range solver: polar particle-mesh ([G3](02-gravity.md#g3--polar-or-log-polar-particle-mesh-for-global-thin-rings)). For the engine's existing lane experiment the natural next question is how ring self-gravity modifies resonance response, for which G3 is enough and wakes are irrelevant. Global hybrid ring evolution with viscous spreading and moonlet formation at the Roche limit (Charnoz, Salmon & Crida 2010; Hyodo et al.) belongs to [hybrid methods](09-hybrid-analytic.md).

## Ranked

1. C1 shearing-sheet domain with SEI ([D8](01-decide-today.md#d8--domains-and-boundary-conditions-are-first-class)).
2. C2 protocol, pre-registered with Michikoshi et al. targets and the τ = 0.2 control.
3. Hard-sphere contacts and deterministic broad phase ([contacts](04-contacts.md)).
4. C3 direct-sum self-gravity in the patch, P³M as the scaling step.
5. C4 pressure-tensor diagnostics from the first run.
6. C5 global polar particle-mesh for massive-disk analogues and resonance response.
7. Overstability, propellers and multi-thousand-orbit campaigns as offline batch work.

**Limited application in interactive simulation:** shear-periodic P³M for particle ring patches (standard in gas shearing boxes, rarely used in ring N-body work); N-body-calibrated hydrodynamic closures as a coarse ring representation with local particle refinement; the analytic wake parameterization of Tiscareno et al. (2010) to render or estimate optical depth without resolving wakes; continuum ballistic-transport models for 100 km structure.
