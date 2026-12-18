# Periodic-orbit and Floquet reconstruction · design and exploratory log

Everything here is exploratory: tuning seeds 101 and 202 only, written before the second freeze. The registered questions, gate and decision rule are in [PROTOCOL.md](PROTOCOL.md). Raw output is in [runs/](runs/).

## Method as built (B1)

State of a tracer at time t:

state = free Kepler ellipse (a_f, e, ϖ, M)
 + first-order forced response at (ā, ψ̄), analytic, 128 harmonics (as v2e)
 + periodic-orbit correction C(ā, ψ̄), tabulated
 + e·cos M · Q_r(ā, ψ̄) + e·sin M · Q_i(ā, ψ̄), tabulated

- ā = a_f(1 − e²) is the guiding radius, ψ̄ = ϖ + M − θ_moon the mean synodic phase.
- **Periodic orbit.** For each ā on a table (spacing 10⁻⁴), in the frame rotating with the moon, the symmetric periodic orbit with mean rate Ω_c(ā) is found by Newton iteration on the half-period perpendicular crossing (RK4, 4,096 steps per synodic period). C is that orbit minus the first-order response, at 512 phases.
- **Floquet mode.** The tangent map is integrated with the exact variational equations. The monodromy trace gives the free radial frequency ν(ā). The complex eigenvector gives a periodic mode shape p(ψ̄); it is normalised so the mean of its radial part is −ā, and Q = p − (Kepler epicycle) is stored at 128 phases. The ellipse advances its anomaly at ν instead of the first-order κ.
- **Fit.** Exact inversion: secant on ā, Newton on the free eccentricity vector (the fixed-point iteration of v2e diverges where |Q|/ā approaches 1).
- Everything else is v2e unchanged: node grid over labels, element-space corrections, probes, hand-over with Jacobi pin, WH4 at 128 steps.

The model is exact at μ = 0, exact to all orders in μ at e = 0, and first order in e at all orders in μ. Verified: with the model's own initial states, the error against RK4 is flat below e = 10⁻⁵ and then grows as e² (20 periods, radial error 0.8 e² at 0.6 % from the 2:1, 0.007 e² far from resonance).

**Departure from the registered description:** the registration said the periodic orbit's displacement "replaces" the first-order forced response. As built the first-order response stays analytic and only the difference is tabulated (see F0d). The content of the model is the same; the cost is not (the harmonic sum remains in every evaluation).

## Log

| Step | What was tried | Result |
|---|---|---|
| F0a | Cheap winding test (`potest`): clusters of 33 tracers 10⁻⁵ apart at one angle; un-interpolable part W of the free-element remainder after a quadratic detrend, per model, at 1000 periods | First-order model: W = 2.7e-5 at 1.25 % from a first-order resonance, 2.7e-4 at 0.6 %, 9e-4 at 0.4 % (exponent ≈ −3, as before). **B0 (periodic orbit only): identical to first order within 1 %.** Predicted. B1: see F0e |
| F0b | First B1 tables, tangent map by finite differences | 918 of 4,001 radii rejected by the eigenvector check; fixed by a complex null-vector solve. B1 then only 1.2–5× better at the 2:1 and worse than first order at 100 periods |
| F0c | Diagnosis | The remainder in mean longitude had a fixed bump in radius, growing in time. Fourth differences of the table along radius showed noise of 2e-7 in ν and 2e-5 in Q from the finite differences. **Replaced by exact variational equations**; noise fell to 1e-10 and 1e-8 |
| F0d | First hybrid edge run | Sparse failures everywhere, all tracers that *start* within 0.25 rad of conjunction. Cause: 128 phase samples with cubic interpolation cannot hold the conjunction kick; a 1e-8 error in the fitted semi-major axis becomes 1e-4 of phase in 1000 periods. **Fix: first-order response kept analytic; only the smooth difference tabulated, at 512 phases** |
| F0e | Winding test after F0c | **B1: W = 3e-7 at 0.6 % (first order 2.7e-4), 1.5e-6 to 2.5e-6 at 0.4 %.** About 1000× lower. Warm clusters (e = 3e-3): 100–200× lower, except next to third-order resonances (11:8, 13:10), where W reaches 8e-5; at e = 10⁻² it reaches 2.5e-3 there |
| F0f | Fit convergence | With the first fixed-point fit, fits failed inside 0.4 %. Newton on the eccentricity vector reaches 0.3 %. A convergence test on an unwrapped angle silently failed a third of fits at late times; found by the unit-cost benchmark, fixed by wrapping |
| **F1** | Gate edge measurement, seed 101, 1000 periods, core 0.002, online off | **Positive control (first order): 0.0090, 0.0085, 0.0098** for 2:1, 3:2, 4:3, inside the required 0.008–0.016 once the measurement was repaired (below). **B1, 513 × 64: 0 (none), 0.0045, 0.0041. B1, 1,025 × 64: 0.0031, 0.0037, 0.0039.** Second-order edges with B1: 0.0001/0.0007/0.0014 on 513 radii, 0.0003/0.0003/0.0005 on 1,025. The remaining edge is set by the grid's ability to interpolate a steep smooth correction, not by winding |
| F1 repair | The first statistic gave 0.026 for the 4:3 with the first-order model | That was the 9:7 core at +0.0245 from the 4:3. First-order edges now ignore tracers within 0.004 of a second-order resonance, which have their own edge. Done before B1 was judged, as the protocol requires |
| **G2** | Full online run, seed 202, 1000 periods, 1,025 × 64, c₁ = 0.005, c₂ = 0.001 | **11.4 % direct, none promoted, no bulk tracer over tolerance, bulk max 5.9e-5, p99 4.1e-6** (v2e X12: 28.8 %, p99 2.3e-5). On 513 × 64 with c₁ = 0.006, c₂ = 0.002: 16.7 %, which would fail the 15 % bound. The gate allows either grid; 1,025 is adopted and its 66,624 nodes are carried into every cost |
| G3 | μ = 10⁻⁴, 400 periods, same constants scaled as μ^(2/3) | 45.0 % direct + 1.1 % promoted = 46.1 % against the informative 45 % bound (v2e ≥ 75 %). One bulk tracer over tolerance at 400 periods (2.7e-4); promoted class p99 1.3e-3 with 33 of 181 over. Weak |
| T-warm | Warm ring, σ_e = 10⁻³, 250 periods | Signal gate passes (0.12 % of signal at ten periods; v2e 3.9 %). Strict criterion fails: promotions begin at 10 periods, 48 % promoted and 69 % of cells direct by 250, 46 bulk tracer-checkpoints over tolerance. The frequencies' dependence on e² (order μe²) is not in a first-order Floquet model, and corrections from cold nodes do not carry it |
| T-edit | Edit 10⁻⁵ → 3 × 10⁻⁵ at 100.37, 300 periods | **Bulk survives: no tracer over tolerance** (v2e broke here). Promoted class p99 2.0e-5, none over. But 66 % of cells went direct at the edit: v2e's label-distortion guard (ν > 0.1) misfires, because after 100 periods adjacent nodes sit at different synodic phases |
| T-edit, guard off | Same with the guard disabled | 20 % direct at the edit, 34 % by 300 periods and still rising; bulk max 1.97e-4 (79 % of tolerance), promoted p99 1.1e-4, none over. After an edit the ring carries free eccentricity relative to its new forced state, so it erodes like a warm ring. Guard disabled in the frozen configuration; at t = 0 it changes nothing (10.6 % either way) |

## Negative and limiting results so far

- B0 alone is worthless: a nonlinear forced table without the free–forced coupling leaves the winding term unchanged.
- The band law does not change: the nonlinear core scales as μ^(2/3). Only the coefficient fell, from 0.0125 to 0.005.
- A coarser grid cannot use the narrower bands: on 513 radii the direct fraction is 16.7 %, most of the difference being stencil padding and grid-limited edges.
- Table accuracy requirements are set by the mean-motion sensitivity, about 10⁻¹⁰ relative, not by the state tolerance. Two of the three bugs above were table errors of 10⁻⁸ that looked harmless.
- Warm rings and post-edit rings still erode, more slowly.
- The first-order harmonic sum is still evaluated for every reconstruction. A table that replaced it would need about 2,000 phase samples per radius to reach the required accuracy.

## Unit costs (CPU, one thread, this prototype)

| Operation | B1 | v2e |
|---|---|---|
| Table generation | 1.92 ms per radius; 7.7 s for 4,001 radii on one thread, 1.57 s on 8, 1.39 s on 16 | 0.3 s (μ-independent, built once) |
| Table storage | 98.4 MB f64 per moon mass (49 MB as f32) | 4.9 MB |
| Fit (state → elements) | 20.4 µs | 2.9 µs |
| Model evaluation | 1.04 µs | 0.85 µs |
| Full reconstruction (interpolate corrections, rates, evaluate) | 1.75 µs | 1.28 µs |
| WH4 sub-step / WH2 step | 52–54 ns / 56 ns | same |

One B1 reconstruction costs 31 second-order steps (v2e: 23).

## Sealed cases

Seeds 888001–888011, defined in PROTOCOL.md, not used before the second freeze.
