# Independent high-accuracy reference for long ring trajectories

[Review index](../README.md) · [Results](RESULTS.md) · [Protocol](PROTOCOL.md) · [Pilot](PILOT.md) · [Freeze record](FREEZE.md)

Status: confirmatory protocol executed on 18 December 2026; see [RESULTS.md](RESULTS.md). All gates passed except R5, whose per-tracer clause failed at 8,000 periods: CPU WH16's own truncation is about 25% of the A6 per-tracer allowance. The long-horizon GPU disagreement is attributed to f32 representation. Registered as [EXP-035](../../../CATALOG.md#exp-035) (mixed). WH16 stays the matched implementation comparator; this reference serves future absolute-accuracy evaluations, and WH32 or finer where a cheaper, independently validated reference is sufficient. Originally: prototype built and checked, pilot run, protocol frozen by hash. No production code was changed and no GPU work was run.

## Why

The long-horizon lane gates compare GPU f32 Wisdom–Holman (WH) with CPU f64 WH (A6), plus an RK4 reference out to 2,000 periods (A7). Both WH implementations share the same splitting, step, Kepler drift, planet-centred frame and indirect term, so a truncation error common to both cannot be seen by comparing them. EXP-032's provisional lab results show GPU all-f64 matching CPU WH, which says that comparison can only measure representation error.

This prototype provides a reference that shares none of the WH formulation. It has three jobs:
1. Test whether WH16 itself is accurate to 8,000 periods.
2. Split the GPU's disagreement with the truth into floating-point, truncation, physical-sensitivity and reference-uncertainty parts.
3. Flag trajectories where pointwise comparison stops being meaningful.

## Method selection

| Candidate | Accuracy | Independence from WH | Implementation risk | Cost here | Decision |
|---|---|---|---|---|---|
| **Gauss–Radau 15th order, IAS15 scheme** (Rein & Spiegel 2015; Everhart 1985) | Error below f64 round-off per step at ε_b ≈ 1e-9. The authors report machine-precision long-term behaviour following Brouwer's law. | Full: Cartesian, no splitting, no Kepler solver | Moderate: predictor–corrector and basis changes. Reduced here by computing coefficients at start-up and testing nodes, order and two-body behaviour. | ~40 steps per inner orbit, ~22 force evaluations per step | **Primary** |
| **Gragg–Bulirsch–Stoer extrapolation** (Hairer, Nørsett & Wanner; Deuflhard 1983) | High order, but round-off in the extrapolation limits it to about 1e-10 rad per 1,000 orbits here | Full, and also independent of Gauss–Radau | Low: midpoint rule plus Neville tableau | ~26 steps per inner orbit, ~51 evaluations per step | **Cross-check** for reference uncertainty |
| High-order embedded Runge–Kutta (e.g. Dormand–Prince 8(5,3)) | Good to about 1e-13 per step, with secular drift | Full | Higher: long coefficient tables, where transcription errors are a known risk | Similar to GBS | Not chosen. GBS covers the role with less code. |
| Symplectic implicit Gauss–Legendre RK with round-off control (Antoñana, Makazaga & Murua 2017) | Excellent long-term behaviour, near-optimal round-off propagation | Full | Higher: implicit fixed-point iterations, careful round-off handling | Fixed step, comparable | A strong alternative if the Radau drift turned out to matter. Deferred. |
| Taylor series with automatic differentiation | Arbitrary order and precision | Full | High: series recursions for r⁻³ | Low per step | Overkill for a 3-body restricted problem |
| Existing CPU RK4 (R1 in the lane protocol) | 4th order. Too costly to converge at 8,000 periods. | Full | Already exists | Very high | Kept as historical A7 evidence |
| Refined WH (32, 64, …) | Converges to the truth for this problem | **None:** same formulation | None | Cheap | Used only to measure WH's truncation order, not as a reference |
| Extended precision (double-double) | Separates round-off from truncation | — | Moderate | 10–20× | Not needed. Two f64 methods plus tolerance sweeps already bound the reference error well below the effects measured. |

**Independence achieved:**

| Component | Shared with WH? |
|---|---|
| Initial conditions (fixture), subset rule, moon period, epoch rounding | Shared by design (same experiment) |
| Equations of motion | Independent: barycentric inertial, direct forces, analytic circular binary. WH uses planet-centred coordinates, Kepler drift and an indirect-term kick. |
| Planet and moon positions | Independent: `cos/sin(n t)` closed form. WH uses `TwoBody` with a universal Kepler solver. |
| Integrator | Independent: Gauss–Radau and GBS. |
| Planet-centred transform and orbital elements | Independent code: different eccentricity-vector formula. Checked equal to 1e-14 in a unit test. |
| Observable definitions (μ, bins, band means, A6 formulas) | Shared by design. They are the protocol's definitions. |
| CPU WH runs | The existing `cosmos_reference::wh::WhTracers`, unchanged: the thing under test. |

## Mathematical assumptions

- **Physical model.** This is the lane protocol's model: G = 1; planet GM = 1 and moon GM = 1e-5 as unsoftened point masses on an exact circular orbit of separation 1 about their barycentre, which is at rest at the origin; massless coplanar tracers. The circular binary follows exactly from the fixture's initial conditions (relative speed √(G(M+m)/a), barycentric split), so evaluating it analytically introduces no error. It is not an approximation of the WH ephemeris; it is the same physical orbit computed independently.
- **Equations.** r̈ = −GM (r − r_p)/|r − r_p|³ − Gm (r − r_m)/|r − r_m|³, with r_p(t) = −(m/(M+m))(cos nt, sin nt, 0), r_m(t) = (M/(M+m))(cos nt, sin nt, 0) and n = √(G(M+m)).
- **Tangent equations.** δr̈ = Σ_j GM_j (3 d_j d_jᵀ/|d_j|⁵ − I/|d_j|³) δr. Tested against finite differences.
- **Elements.** a = 1/(2/r − v²/μ) and e = |((v² − μ/r) r − (r·v) v)/μ|, with μ = GM_planet, about the planet. λ = ϖ + M through the eccentric anomaly.
- **Sensitivity.** amp_a = |δa|/a per unit initial tangent norm, with δa = a²[2(r·δr)/r³ + 2(v·δv)/μ]. A tracer is called pointwise-sensitive when amp_a ≥ 1e-5 / 2⁻²⁴ ≈ 167. At that level an f32-sized initial perturbation alone would move a by 10% of the A6 per-tracer bound.
- **Chaos indicator.** MEGNO (Cincotta & Simó 2000): Y(t) = (2/t)∫₀ᵗ s (δ·δ̇)/|δ|² ds and ⟨Y⟩ is its time average. ⟨Y⟩ → 2 for quasi-periodic motion with shear, below 2 for near-isochronous libration, and grows ∝ t for chaos. The classes ≤ 2.5 / ≤ 5 / > 5 are this study's choice. The integral uses the trapezoid rule at step endpoints, and the tangent vector is renormalised when |δ| > 1e8.
- **Epochs.** Outputs fall at exactly t = step₁₆ · Δt₁₆, the time the CPU and GPU WH runs sample. The integrators clamp their final step to land on it. CPU WH refinements use step₁₆ · 2^k at Δt₁₆/2^k, which is the identical f64 time; this is asserted in code.

## Numerical limitations

- **Radau drift.** Phase error grows about as t^2.3 in the two-body tests, faster than Brouwer's t^1.5. That suggests a small systematic energy drift; REBOUND's implementation adds compensated summation inside the predictor and b-updates, which this one omits. At 20,000 orbits the extrapolated phase error is about 1e-7 rad, still well below WH16's truncation error. V1 tests this directly.
- **GBS.** Accuracy is limited by round-off in the extrapolation, to about 1e-8 rad per 1,000 orbits at e = 0.5. Step control is the simple subdiagonal scheme. Tolerances of 1e-13 to 1e-14 gave erratic steps, so the cross-check uses 1e-15.
- **Step control.** The original IAS15 global criterion is used. Pham, Rein & Spiegel (2024) proposed a better one for eccentric and close-encounter orbits; these ring orbits have eccentricities of a few percent, and the e = 0.9 case is only reported.
- **f64.** The reference is not exact. Its uncertainty is estimated, not eliminated: by tolerance refinement (Radau 1e-9 against 1e-10) and by an independent algorithm (GBS). Both contribute to U in the attribution.
- **Tangent vector.** A single fixed generic direction, so MEGNO and amp_a describe the dominant growth at late times, not the worst case early on.
- **GPU data.** Only band means and the per-tracer p99 against CPU WH were saved in the committed baseline. GPU per-tracer comparison against the reference is therefore not possible without a new GPU run, which was out of scope.
- **Scope.** Massless, planar, one circular moon. No close encounters occur in this sample: the ring is far outside the moon's Hill sphere. The reference would need re-verification before use near encounters.

## Reproduce

Rust 1.100.1 (pinned by the repository's `rust-toolchain.toml`). No network is needed if the cargo registry already holds `serde_json` 1.0.157.

```
cd research/reviews/physical-scalability-001/independent-reference
cargo test --release --locked --offline
cargo build --release --locked --offline
# exploratory pilot (seconds)
./target/release/independent-reference setup-check --until 500 --threads 16
./target/release/independent-reference verify --orbits 1000 --refs radau:1e-9,radau:1e-10,gbs:1e-15 --threads 16 --out runs/pilot-verify-1000
./target/release/independent-reference compare --per-band 2 --until 500 --refs radau:1e-9,radau:1e-10,gbs:1e-15 --tangent --wh 16,32,64 --threads 16 --out runs/pilot-500
```

The confirmatory commands are in [PROTOCOL.md](PROTOCOL.md#commands). Each output JSON records the arguments, repository HEAD, the porcelain status of this directory, thread count and build profile. Results are deterministic for a given binary: tracers are integrated independently and per-tracer work does not depend on the thread count.

## Files

| Path | Content |
|---|---|
| `src/problem.rs` | Equations of motion, analytic circular binary, tangent tensor, test systems |
| `src/radau.rs` | Gauss–Radau 15th-order integrator |
| `src/gbs.rs` | Gragg–Bulirsch–Stoer integrator |
| `src/integrate.rs` | Exact-landing driver, compensated clock, MEGNO |
| `src/orbit.rs` | Elements, analytic Kepler solution |
| `src/lane.rs` | Sample, epochs, reference runs, CPU WH runs |
| `src/report.rs` | Statistics, A6 formulas, attribution rule, cost |
| `src/main.rs` | `verify`, `setup-check`, `compare` |
| `runs/pilot-*` | Exploratory outputs |
| `Cargo.lock` | Own lockfile (separate workspace) |

## Sources

- Rein, H. & Spiegel, D. S. 2015, "IAS15: A fast, adaptive, high-order integrator for gravitational dynamics, accurate to machine precision over a billion orbits", MNRAS 446, 1424. [arXiv:1409.4779](https://arxiv.org/abs/1409.4779)
- Everhart, E. 1985, "An efficient integrator that uses Gauss–Radau spacings", in *Dynamics of Comets: Their Origin and Evolution*, IAU Colloq. 83 (cited via Rein & Spiegel; not re-read).
- Pham, D., Rein, H. & Spiegel, D. S. 2024, "A new timestep criterion for N-body simulations", Open Journal of Astrophysics 7. [arXiv:2401.02849](https://arxiv.org/abs/2401.02849)
- Hairer, E., Nørsett, S. P. & Wanner, G. 1993, *Solving Ordinary Differential Equations I*, 2nd ed., Springer, §II.9 (GBS extrapolation; standard reference, not re-read for this study).
- Deuflhard, P. 1983, "Order and stepsize control in extrapolation methods", Numer. Math. 41, 399–422. [doi:10.1007/BF01418332](https://doi.org/10.1007/BF01418332)
- Antoñana, M., Makazaga, J. & Murua, A. 2017, "Reducing and monitoring round-off error propagation for symplectic implicit Runge–Kutta schemes", Numer. Algorithms 76, 861. [arXiv:1702.03354](https://arxiv.org/abs/1702.03354)
- Cincotta, P. M. & Simó, C. 2000, "Simple tools to study global dynamics in non-axisymmetric galactic potentials – I", A&AS 147, 205. [doi:10.1051/aas:2000108](https://doi.org/10.1051/aas:2000108). The MEGNO definition used here is as quoted in later papers.
- Kahan, W. 1965, "Further remarks on reducing truncation errors", Comm. ACM 8, 40 (compensated summation; standard).
- Brouwer, D. 1937, "On the accumulation of errors in numerical integration", AJ 46, 149 (round-off growth law; standard).
- Repository: [ring-lanes protocol](../../../../docs/validation/ring-lanes-protocol.md), [lane results](../../../../docs/validation/ring-lanes/results.md), [FP32 precision protocol](../../../../docs/validation/fp32-precision-protocol.md), `baselines/phase2b-lanes.json`.
