# Stage 1 · Blind design

Reviewer: Claude Fable 5.2 (`claude-fable-5-2`) · 2026-12-18 · status: **informed (light)**, see [README](README.md#what-the-reviewer-saw) for the leak list.
Written before opening `docs/ARCHITECTURE.md`, `research/`, any ADR, experiment or source file.

Evidence tags used throughout: **[E]** established in the literature (source in [sources.md](sources.md)), **[D]** my own derivation or estimate, unmeasured, **[S]** speculation.

## 0. Assumed budget

The brief supplied no hardware or budget, so I fixed one: a single consumer discrete GPU (8–12 GB, 10–30 TFLOPS f32, shader language without native f64), an 8-core CPU, a 16.7 ms frame at 1080p and 2 GB of simulation memory. Units G = 1, planet mass 1, moon μ = 1e-5 on a circular orbit at a′ = 1 (period 2π), tracers on initially circular coplanar orbits, a ∈ [0.55, 0.85].

## 1. What the workload actually is

These numbers drive every design below. All are [D] unless tagged.

| Quantity | Value | Consequence |
|---|---|---|
| Hill radius (μ/3)^⅓ | 0.0149 | Ring edge at 0.85 is 10 Hill radii inside the moon. No close encounters at baseline. |
| Chaotic zone half-width ≈ 1.3 μ^(2/7) [E, Wisdom 1980] | 0.049 | Tracers with a < 0.95 are on regular (KAM) orbits. The baseline ring is near-integrable everywhere except exponentially thin separatrix layers. |
| μ at which the chaotic zone reaches a = 0.85 | ≈ 5e-4 | Any compressed representation must hand over to direct integration when a mass edit approaches this. |
| First-order resonances in range | 2:1 at 0.6300, 3:2 at 0.7631, 4:3 at 0.8255 | Only these can open visible lanes from e = 0. Higher-order resonances (5:3 at 0.711, 7:5 at 0.799, 7:4 at 0.689) scale as e^k with e ≲ 1e-3 and should be invisible. |
| Resonance half-width δa/a ~ μ^(2/3) × O(1) (textbook low-e scaling, not web-verified; finite at e → 0 per Malhotra & Zhang 2020 [E]) | ≈ 0.5–1 × 10⁻³ | ≈ 1 % of tracers are strongly resonant. 99 % respond linearly. |
| Resonant e scale (2μα\|f\|/3(j−1)²)^⅓ | 0.017 (2:1), 0.012 (4:3) | Lane particles reach e ~ 0.01–0.03. |
| Libration period | ≈ 400–1100 moon periods | Lanes take 10²–10³ periods to form. 8000 periods is only 7–20 libration cycles, so phase mixing inside lanes is mild. |
| Forced e away from resonance | 6e-5 (a = 0.58) to 1e-3 (a = 0.845) | The "moon signal" in position is 10⁻⁴–10⁻³. A 1 % RMS requirement means 10⁻⁶–10⁻⁵ absolute position accuracy. |
| Synodic harmonic content ~ α^m | m ≲ 16 at 0.55, m ≲ 48–85 at 0.85 | A kick-based integrator needs ≈ 64–128 kicks per moon period to avoid aliasing harmonics onto step-size resonances. |
| Release target, 0.1 periods/s at 1M | 10⁷ particle-steps/s | Two to three orders of magnitude below what a consumer GPU delivers for an O(1) per-particle update. |

Two conclusions follow before any architecture is chosen.

1. **Throughput is not the binding constraint. Precision at the horizon is.** A naive f32 Cartesian state random-walks in energy by about ε√n ≈ 6e-8 × √(8e5) ≈ 5e-5 over 8000 periods [E, Brouwer's law; D for the numbers]. That misses the A8 bound (median 1e-6) by ~50× and makes band-mean eccentricity errors of order 10⁻⁵, at the edge of A6. A8's "median at 8000 ≤ 2 × median at 1000" also rejects *any* roundoff-dominated random walk, since √8 = 2.83. The surplus throughput should be spent on arithmetic, not on more steps.
2. **The million tracers are not a million degrees of freedom.** They are samples of a 2D sheet (a₀, φ₀) embedded in 4D phase space, carried by a smooth, autonomous (in the rotating frame), near-integrable flow. The physical detail available is bounded by the bandwidth of the flow map over that sheet, not by N. This is the premise I challenge in architectures B and C.

## 2. Claim tiers

A design that stops integrating every particle must say what each rendered point is. I propose three labels, shown in the HUD next to the active-interaction label the vision already requires.

- **Simulated.** This particle's own state was advanced under the stated equations. Error bound comes from integrator convergence and roundoff tests.
- **Reconstructed.** This particle's state is interpolated from simulated neighbours in initial-condition space. The dynamics are not approximated. The error is interpolation error and is measured continuously against an audit set.
- **Modeled.** This particle's state comes from truncated equations (perturbation theory, averaging). The error includes neglected physics and is bounded only inside a declared validity domain.

**Runtime audit (applies to every architecture).** Keep a fixed random audit set (≈ 4096 tracers, stratified in a with oversampling at the three lanes) advanced by the f64 CPU reference at all times. Each frame, or each N frames, compare the fast tier against it and display measured percentiles. A region whose audit error exceeds its declared bound is demoted to a slower tier and flagged. The accuracy a fast mode trades away then becomes a measurement instead of a promise. Cost: 4096 × 100 steps per period on one core is negligible.

## 3. Architecture A · Per-particle symplectic map on a delta state

*Every particle, every step. The conventional paradigm, but with the state chosen so that single precision is sufficient.*

**Method.** Wisdom–Holman splitting (Kepler drift about the planet, kick from direct plus indirect moon terms), kick–drift–kick with a first-stage symplectic corrector applied only at output [E]. The state is not Cartesian. Per particle, 32 bytes:

- a₀ as an immutable f32, defining a reference mean motion n₀;
- δΛ (deviation of √a from √a₀), and the eccentricity vector (k, h), as f32. These are O(10⁻³–10⁻²) quantities, so f32 rounding acts on the perturbation, not on the orbit. Roundoff per step falls from 6e-8 to ≈ 6e-11 in orbit-relative terms;
- mean longitude as a u32 or u64 fixed-point turn fraction. The reference phase n₀·t accumulates exactly in integers. Only the small δn(δΛ)·h term is floating.

The Kepler drift in these variables is a shear, λ += g(δΛ)·h, which is exactly symplectic for any deterministic g, rounded or not. The kick converts to Cartesian, applies Δv, and updates the elements through exact differences (ΔE = v·Δv + ½Δv², ΔL = r × Δv, Δ(e-vector)), each of which is small and therefore well represented in f32. Optional Kahan or two-float accumulation on δΛ, k, h removes the remaining random walk. A fully integer "lattice map" variant [E for the idea: Earn & Tremaine 1992; Rein & Tamayo 2018 JANUS; S for this application] would make the map an exact bijection and give bitwise reversibility and cross-vendor reproducibility, at the price of finding a splitting in which both sub-steps are shears in the same coordinates.

**Prior art.** GLISSE [E, Zhang & Gladman] is the closest published design: GPU test particles, perturbers precomputed on the CPU, encounters flagged and deactivated instead of resolved. It uses double precision and states that planetary dynamics needs it. The literature check found no published f32 or double-single test-particle integrator for rings or the restricted problem on consumer GPUs, so a single-precision design that passes long-horizon bounds would be new, and unvalidated by anyone else.

**Cost.** O(N·S), S ≈ 64–128 kicks per moon period. About 200 flops and one low-eccentricity Kepler solve per particle-step. I expect 2–8 × 10⁹ particle-steps/s on the assumed GPU [D], i.e. 20–80 moon periods per wall second at N = 10⁶ with the whole frame given to simulation, about half that while rendering at 60 Hz. Memory 32 MB per million.

**Numerical limits.** Truncation error O(μ²h²) with correctors [E]. Step-size resonances if S is too small for the outer edge. Roundoff floor set by the delta magnitude, so it degrades as lanes pump e to 10⁻². Loses validity when a tracer passes within a few Hill radii of the moon (needs a switch to a regularised or direct sub-integrator [E, MERCURIUS/TRACE family]).

**Scaling.** Linear in N and in simulated time. No path to 10⁸ tracers or to 10⁴ periods per second. Extends naturally to encounters and to more perturbers (cost × number of perturbers).

**Smallest falsifying experiment (F-A), CPU only.** Implement the delta-state map in Rust with f32 arithmetic and FMA disabled, which emulates the GPU algorithm bit-for-bit up to transcendental functions. Run 4096 stratified tracers to 8000 periods against the f64 reference.
- Predicted: relative Jacobi drift median < 1e-7 and p99 < 1e-6 at every snapshot; A6 passes with ≥ 10× margin.
- At risk: the A8 growth ratio. Uncompensated delta-state should show ratio ≈ 2.8 (random walk) unless bounded truncation error dominates. Compensated accumulators should bring it below 2.
- Kill: median drift > 1e-6 at any snapshot with compensation enabled, or lane band-mean e error > 5 %. Response: fall back to two-float state for all quantities (≈ 4–8× cost, still far above the release target) and record that the delta formulation did not earn its complexity.

## 4. Architecture B · Semi-analytic propagation

*Every particle, no steps. State at time t is evaluated, not accumulated. Tier: modeled.*

**Method.** A first-order canonical (Lie–Deprit) transformation removes all non-resonant short-period terms [E]. What remains is integrable outside resonances.

- *Non-resonant 99 %.* Position = Kepler(mean elements(t)) + μ·S₁(α, ψ), where ψ = λ − λ′ is the synodic angle and S₁ is the first-order short-period displacement. For near-circular orbits S₁ depends on two variables only and fits in a 2D texture (≈ 512 × 1024 × 2 channels). Mean a is constant, the free eccentricity vector precesses at the secular rate O(μn), and mean longitude is linear in t. One texture fetch and a few dozen flops per particle per *frame*, independent of how much simulated time the frame spans.
- *Resonant 1 %.* Inside each declared lane band the single-resonance normal form is the Andoyer Hamiltonian, the "second fundamental model" [E, Henrard & Lemaitre 1983], one degree of freedom and integrable. Advance it either in closed form or numerically with steps of order T_lib/50 ≈ 10 moon periods. Relative to 100 kicks per period that is a ~1000× temporal compression for exactly the particles that matter.
- *Short horizons.* For the ten-period smooth-ring test use time-dependent first-order theory with small-divisor-safe terms, (e^{iωt} − 1)/ω, which stays finite through exact resonance and is uniformly valid while μ^(2/3)·n·t ≪ 1.
- *Mass edits.* Osculating state is continuous across an edit. New mean elements are osc − μ_new·S₁, in closed form. S₁ is linear in μ, so the texture is reused.

**Cost.** O(N) per frame, O(1) in simulated time. Time scale is unbounded and time can be scrubbed backwards. Memory 16–24 bytes per particle, or zero if particles are generated procedurally from a hash of their index.

**Numerical limits.** Neglected O(μ²) terms: bounded errors of order (μ/δ)² in a and e, where δ is fractional distance from the nearest first-order resonance (≈ 4e-7 at 1 % detuning, far inside A6), plus a *secular phase error* in mean longitude growing as (μ/δ)²·n·t, which I estimate at 10⁻³–10⁻² rad by 8000 periods [D]. So B should pass distribution-level tests and fail individual-state tests at long horizons unless second-order terms are added. It omits higher-order resonances and all chaotic transport by construction. It is invalid for μ ≳ 5e-4, near the moon, and at high e. The single-resonance model is weakest exactly at the lane separatrix, where the answer is most sensitive.

**Scaling.** Best possible in time. Does not extend to encounters or self-gravity without becoming a different method.

**Smallest falsifying experiment (F-B), CPU only.** Compare the first-order closed form with the f64 reference for 4096 stratified tracers.
- Ten periods. Predicted: RMS error over moon signal < 0.01 everywhere, < 0.001 outside the lane bands.
- 1000 and 8000 periods. Predicted: band-mean e within 5 % on lane flanks; **fails** by more than 5 % in lane cores near the separatrix; relative a error < 1e-4 for 99 % of tracers.
- Kill: normalised p99 error > 0.01 outside declared bands at ten periods, or declared bands exceeding 10 % of ring area. Response: keep B only as a coordinate change for architecture C (where its accuracy no longer matters, see below) and as a level-of-detail preview labelled *modeled*.

## 5. Architecture C · Lagrangian sheet with audited reconstruction

*Not every particle. Integrate K ≪ N nodes of the initial-condition sheet at reference quality and reconstruct the rest. Tier: reconstructed. This is my preferred design.*

**Idea.** The time-t flow map Φ_t(a₀, φ₀) is smooth on the 2D sheet of initial conditions. Carry a grid of node trajectories with full f64-quality dynamics, and evaluate any tracer by interpolating Φ_t at its own (a₀, φ₀). The same construction is used for cold dark matter sheets [E, Abel, Hahn & Kaehler 2012; Hahn & Angulo 2016; Sousbie & Colombi 2016], for Vlasov and Euler flows via characteristic maps [E, Nave and collaborators], and for uncertainty propagation in astrodynamics via Taylor flow maps with automatic domain splitting [E, Wittig et al. 2015]. I have not found it applied to planetary-ring tracers [S that it is new there]; the nearest relative is the streamline integrator of Hahn & Spitale 2013 [E].

**What makes it work here.**

1. *Interpolate in the right variables.* Raw Cartesian positions wind up under Keplerian shear and are hopeless. Deviations of orbital elements from the analytic no-moon solution are not: the shear is removed exactly, and what is left is the O(μ) response.
2. *Precondition with architecture B.* Subtracting B's first-order short-period terms S₁ before interpolating removes almost all φ₀ dependence, because to first order every tracer on the same initial circle shares the same mean elements. Crucially, **B's accuracy does not enter the error budget**. Any smooth invertible change of variables is legitimate; a poor one only costs more nodes. The only approximation in C is interpolation, and the audit set measures it.
3. *Resonances collapse to one dimension.* From e = 0, all tracers on one initial circle start within O(μ) of the origin of the resonant phase plane and follow nearly the same Andoyer trajectory. The lane structure is a function of a₀ and t, with a small φ₀-dependent correction that node tangent vectors (first-order jets [E, jet transport]) capture. Two-dimensional sampling is needed only in thin bands where the origin sits near a separatrix.
4. *Edits are free.* A mass or time-scale edit changes the Hamiltonian for the nodes. The map stays smooth in initial conditions, so reconstruction needs no special handling and replay is deterministic.
5. *Errors do not accumulate.* Each frame reconstructs from nodes afresh. Reconstruction error at time t is bounded by the interpolation error of Φ_t, not by an integral of past errors. It grows only as the sheet folds. This is why the known failure of truncated, non-symplectic Taylor maps in accelerator tracking (artificial diffusion under iteration [E]) does not apply: the interpolant is never iterated.

**Node budget [D].** Without preconditioning: K_φ ≈ 32–128 (set by α^m), K_a ≈ 2000–4000 adaptive (≈ 10⁻³ spacing in the bulk, ≈ 10⁻⁵ across lanes), K ≈ 1–2 × 10⁵. With preconditioning: K_φ ≈ 4–8 plus tangents, K ≈ 1–2 × 10⁴. Both are independent of N.

**Cost.** Node integration O(K·S): 10⁶–2×10⁷ node-steps per moon period, which a SIMD f64 CPU integrator sustains at ≈ 15–150 periods/s [D; E for the per-core rates of WHFast512-class code], or a GPU at thousands. Reconstruction O(N) per frame at ≈ 100 flops per particle in a vertex or compute shader. Memory ≈ 100 bytes per node, 2–20 MB total, plus nothing per particle if particles are procedural. N is then limited by rasterisation, not simulation: 10⁷–10⁸ points per frame is plausible on the assumed GPU [E, compute-shader point rendering], and beyond that the surface density can be shaded per pixel as σ₀/|det ∂x/∂x₀| with no particles at all. Caustics (zero Jacobian, i.e. streamline crossing) are detected for free and are exactly the "exceptional events" the vision asks to report.

**Numerical limits.** Node count must grow where the sheet stretches. In regular regions stretching is linear in t (phase mixing). In chaotic layers it is exponential and C fails; those initial-condition cells must be demoted to per-particle integration (architecture A) and flagged. Adaptive refinement inserts nodes by interpolation, which injects a one-time error at insertion that the tolerance must cover [E, standard in sheet codes]. Reconstructed states are not individually symplectic images; a reconstructed particle's Jacobi constant carries interpolation error, so A8 must be declared for nodes (expected CPU-grade, < 1e-8) and for reconstructed tracers (expected < 1e-6) separately. Stochastic or collisional physics destroys the sheet and with it the method.

**Scaling.** Flat in N. Linear in t through K(t). Extends to ring self-gravity through streamline–streamline forces [E, Hahn & Spitale 2013]. Does not extend to collisions or fragmentation.

**Smallest falsifying experiment (F-C), CPU only, no rendering.** Measure the bandwidth of the flow map directly.
- Setup: f64 reference integrator. (i) Rings: ≈ 24 values of a₀ (generic, lane centres, lane edges at ±2e-4, ±5e-4, ±1e-3, ±3e-3) × 256 values of φ₀. (ii) Spokes: 4 values of φ₀ × a₀ scans, 2048 points across the ring plus 1024-point zooms over each lane. Epochs 10, 100, 1000, 8000 periods, declared now.
- Observables: Fourier spectrum in φ₀ of element deviations (δa, k, h, δλ), before and after subtracting first-order S₁; leave-one-out interpolation error along a₀; and from those, the K needed for a reconstructed tracer to meet the A6 bounds (relative a error < 1e-4 for 99 %, band-mean e within 5 % or 2e-5).
- Predicted: raw harmonic content above 10⁻³ of the signal confined to m ≤ 48 at 0.85 and m ≤ 16 at 0.55; after preconditioning m ≤ 4 outside separatrix bands; K ≤ 2 × 10⁵ raw and ≤ 2 × 10⁴ preconditioned at 8000 periods; K(t) at most linear in t for μ = 1e-5.
- Uncertainty: my K estimates are order-of-magnitude. A factor of 5 either way would not change the conclusion.
- Stopping rule: stop at the first epoch where required K exceeds N/4 = 2.5 × 10⁵ after preconditioning, or where K grows by more than 8× between successive decade epochs over more than 2 % of ring area (exponential signature).
- Failure response: abandon reconstruction as the primary representation at N = 10⁶. Keep C only if a target of N ≥ 10⁸ is adopted, and promote architecture A to primary.

## 6. Architecture D · Eulerian transfer operator (considered, not recommended)

Evolve the distribution function on a phase-space grid, or as a Koopman/Ulam transfer matrix [E, set-oriented methods]. Cost is independent of N. But the reduced phase space is at least 3D (a, k, h, plus resonant phase), a grid fine enough to hold 10⁻⁵-wide lane structure has more cells than there are particles, and grid interpolation is diffusive, which directly violates an eccentricity bound of 2e-5. Learned surrogates (Hamiltonian or symplectic neural networks) share the cost profile and reach energy errors of roughly 10⁻³–10⁻⁵ in my recollection [D; the literature check confirmed the papers but no figure], three to five orders short of A8. Published neural propagators are accurate only over bounded intervals and plain networks do not conserve energy [E, Breen et al. 2020; Saz Ulibarrena et al. 2024]. Time-parallel schemes (parareal) are known to be poorly suited to long Hamiltonian integrations [E, Gander & Hairer 2014].

Revisit when: collisions or viscosity are active, so the true distribution is smooth and diffusive, and a moment or kinetic closure is the honest model; or when a surrogate is needed only for a preview explicitly labelled *modeled*.

## 7. Comparison

| | A · delta-state map | B · semi-analytic | C · sheet + audit | D · Eulerian |
|---|---|---|---|---|
| What is advanced | N particles | nothing (evaluated) | K nodes | grid cells |
| Sim cost per moon period | 10⁸ particle-steps | 0 | 10⁶–2×10⁷ node-steps | ≥ 10⁸ cell updates |
| Per-frame cost | — | O(N), ~50 flops | O(N), ~100 flops | O(pixels) |
| Max periods/s at N = 10⁶ | 20–80 | unbounded | 10²–10³ | low |
| N ceiling | ~10⁷ | raster-limited, ~10⁸ | raster-limited, ~10⁸; density mode unbounded | n/a |
| Memory | 32 B × N | 0–24 B × N | ~100 B × K | ≥ GB |
| Tier | simulated | modeled | reconstructed | modeled |
| Dominant error | roundoff floor, step resonances | O(μ²) secular phase, separatrix, no chaos | interpolation in folded regions | numerical diffusion |
| Fails when | encounters (needs switch) | μ ≳ 5e-4, near moon, high e | chaotic layers, collisions | fine structure |
| Extends to encounters | yes | no | by demotion to A | no |
| Extends to self-gravity | O(N²)/tree/FFT | no | streamlines | natural |

All four share one prerequisite: an f64 CPU reference integrator that passes the binary, eccentric-binary and force-snapshot controls, and that also serves as the audit and as C's node integrator.

## 8. Preferred design and predictions made before seeing the incumbent

**Preferred: C as the primary representation, with A as the fallback for demoted regions and B as C's preconditioner and as an instant, labelled preview.** A alone is the safe choice and already exceeds the release target; C is the only one that changes the scaling law.

Predictions about what the incumbent will show, recorded so they can be scored in Stage 2:

1. If the incumbent integrates each tracer in f32 Cartesian or polar coordinates on the GPU, it passes the ten-period smooth-ring test and A1–A5/A9, and fails A8 by 1–2 orders of magnitude and A6 marginally at 8000 periods. (Partly leaked to me; see README.)
2. Its throughput at N = 10⁶ exceeds the 0.1 periods/s target by ≥ 100×, so no performance work is on the critical path for the first challenge.
3. The fix it is considering for precision is either emulated f64 on the GPU or a CPU fallback. I predict a delta/element state in f32 with compensated accumulators reaches the same A8 margin at lower cost than full two-float arithmetic.
4. No incumbent experiment has measured the bandwidth of the flow map in initial-condition space with a pre-declared kill criterion. If reconstruction was tried, it was interpolated in variables that still contain the short-period terms and was judged on its own ad hoc error measure.
5. Lanes appear only at 2:1, 3:2 and 4:3, with widths ~10⁻³ a and formation times of 10²–10³ periods; nothing visible at second-order resonances.

Ordering of falsifiers by cost: F-C and F-B share one CPU run and an afternoon of analysis; F-A needs the delta-state map written first. None needs a GPU.
