# Learned surrogate models with explicit uncertainty and fallback

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Impacts](05-impacts-fragmentation.md) · [Sources](sources.md)

**Bottom line.** Learned surrogates are defensible here only in one pattern: **the surrogate proposes, physics disposes**. Every query returns a prediction, a calibrated interval and an in-domain score; it is accepted only if the input is in the training domain, the interval fits the tolerance budget, and hard invariant checks pass; otherwise the engine falls back to a physics method and logs the miss. The best near-term use is collision outcomes, where the physics alternative (offline hydro) is impossible in session and a cheap analytic baseline (scaling laws) already exists. Trajectory-level emulation of ring dynamics is not recommended: the engine's integrator is already cheap, and learned dynamics conserve the learned energy, not the true one.

Define the contract now with zero ML deployed ([D9](01-decide-today.md#d9--every-solver-ships-an-error-estimate-and-a-validity-flag), [D13](01-decide-today.md#d13--a-step-commit-protocol-and-time-queryable-massive-state)); deploy models only after the experiments below.

## S1 · The acceptance contract

**Acceptance requires all of:**
1. **In domain:** convex-hull or density test against the training inputs, ensemble disagreement, or Mahalanobis distance in a learned feature space.
2. **Calibrated interval narrower than the tolerance.** Split conformal prediction: with calibration residuals r₁…r_n, the interval half-width is their ⌈(n + 1)(1 − α)⌉/n quantile, giving marginal coverage ≥ 1 − α *under exchangeability*. Coverage is marginal, not conditional, and it is lost when the simulation drifts into new regimes; weighted conformal prediction bounds the gap under distribution shift (Barber, Candès, Ramdas & Tibshirani 2023). Deep ensembles (Lakshminarayanan et al. 2017) raise uncertainty out of distribution; Bayesian networks can separate model uncertainty from intrinsic chaos (Cranmer et al. 2021).
3. **Hard invariant checks:** mass balance, momentum, non-negative dissipation, Jacobi drift where valid.

**On rejection:** fall back, log input, domain score, interval and reason; save the case for retraining. The resolver identity and version go into the event log and the save file.

**Design rule.** Build outputs to satisfy conservation by construction where possible: mass fractions through a softmax over (largest remnant, second remnant, debris); debris velocity chosen to close momentum exactly. Then the invariant check verifies rather than repairs.

**Precedent.** Saz Ulibarrena et al. (2024) replaced force evaluations inside Wisdom–Holman with a Hamiltonian neural network and reverted to the numerical solution when the prediction was judged inaccurate. Their honest negatives are instructive: faster only above ~70 asteroids; plain networks drifted in energy; Hamiltonian networks failed when inputs spanned ~7 orders of magnitude.

## S2 · Collision-outcome emulators on top of scaling laws

**Literature.** Cambioni et al. (2019): ~800 SPH giant impacts, classifier for regime plus regressor for accretion efficiency; Emsenhuber et al. (2020) embedded such models in N-body (collresolve); Timpe et al. (2020) released ~10⁴ SPH collisions of rotating, differentiated bodies and compared Gaussian processes, polynomial chaos, networks and gradient boosting; Winter et al. (2023) trained residual networks on ~10⁴ SPH runs with better out-of-distribution behaviour than plain feed-forward networks; Lammers et al. (2024) emulate N-body giant-impact phases (orbits, not impact physics).

**Defensible form.** Predict the *residual* over the published scaling law ([I1](05-impacts-fragmentation.md#i1--collision-outcome-scaling-laws-cheapest-layer-start-here)), not the raw outcome, so the fallback and the surrogate agree where data are thin. Domain-gate; conformal intervals; project onto exact conservation; log which resolver fired.

**Cost.** Microseconds per CPU inference; training data 10³–10⁴ SPH runs (available publicly).

**Failure modes.** Extrapolation outside the training hypercube (materials, spin, mass ratio); inherited SPH resolution bias (disruption energies at common resolutions may be underestimated by tens of percent); most published models report no uncertainty.

**Fit.** Small networks (< 10⁵ parameters) can be exported and evaluated in plain Rust f64 on the CPU; no framework needed. Ensembles are K weight sets.

**Smallest experiment.** Hold out 20% of the Timpe dataset (check its licence first). Compare scaling law; scaling law plus gradient-boosted residual; small network ensemble; all with split conformal intervals and a domain test. Pre-register: 90% intervals reach 88–92% empirical coverage on the in-distribution split; on a deliberately shifted split (a held-out mass-ratio band or higher velocities) the domain test routes ≥ 95% of queries to fallback; mass conserved exactly in every accepted output.

## S3 · Stability and triage classifiers

SPOCK (Tamayo et al. 2020) classifies the stability of compact multi-planet systems from short integrations, up to 10⁵× faster; Cranmer et al. (2021) predict instability times with uncertainty. In a persistent world these could triage user-built systems into "integrate in detail" versus "stable, evolve secularly". Their training domain is compact multi-planet systems, not moons and rings, so any use needs the S1 domain test and a direct-integration fallback. Later-stage, optional.

## S4 · Structure-preserving learned dynamics (speculative)

Hamiltonian networks learn H_θ and integrate q̇ = ∂H_θ/∂p, ṗ = −∂H_θ/∂q (Greydanus et al. 2019); symplectic-by-construction maps (SympNets; SRNN) and Lagrangian networks follow the same idea; graph-network simulators (Sanchez-Gonzalez et al. 2020) and neural operators (FNO, Li et al. 2021) emulate fields. Breen et al. (2020) emulated the planar three-body problem up to 10⁸× faster on a fixed domain and stress training on converged high-precision data; Lemos et al. (2023) recovered Newton's law with a graph network plus symbolic regression, useful as a diagnostic idea.

**Why not here.** Learned Hamiltonians conserve the learned energy; trajectory emulation is unfalsifiable beyond the Lyapunov time; wide dynamic range breaks training; neural operators interpolate within one equation family; none has coverage guarantees. The engine's polar WH step already costs ~0.035 ns per tracer-step on device. Smallest test if pursued: an offline Hamiltonian network for the restricted planet–moon–tracer problem must keep |ΔC_J| ≤ 1e-6 over 8000 periods and beat f64 WH in cost for ≥ 10⁴ tracers, or the line is closed and recorded as negative.

## S5 · Where a surrogate would pay

Surrogate only what is expensive and smooth:

| Candidate | Expensive physics replaced | Verdict |
|---|---|---|
| Collision outcomes | offline SPH (hours to days) | **Yes**, S2 |
| Ring closures for multiscale coupling | shearing-patch runs ([A5](09-hybrid-analytic.md#a5--heterogeneous-multiscale-coupling-local-patches-feeding-a-global-model)) | **Yes**, as a Gaussian-process table with uncertainty, built by active learning |
| Stagnant-lid thermal evolution | 0D/1D model (microseconds) | No: already cheap. Agarwal et al. (2020) surrogate 2D convection, which is the only expensive part |
| Parameter exploration of world presets | many VPLanet-style runs | Optional: Gaussian-process active learning (alabi, approxposterior) for authoring, not for the live simulation |
| Ring tracer trajectories | WH integration (very cheap) | No |

## Rust inference

burn (MIT/Apache-2.0) runs GPU backends on CubeCL over wgpu, the natural fit, but it pins its own CubeCL and wgpu versions; sharing the engine's device and buffers would require version lockstep (UNVERIFIED). candle targets CUDA, Metal and CPU; ort (ONNX Runtime) uses separate device contexts; tract is CPU ONNX. For the recommended uses (S2 and closure tables) CPU f64 inference is fast enough, which avoids the dependency question entirely.

## Ranked

1. **S1 contract** now, as an interface with logging and fallback (no ML).
2. **S2** collision residual emulator with conformal intervals and domain gating, after the scaling-law baseline is scored.
3. **Closure tables** with uncertainty for multiscale coupling, after the patch ladder.
4. **S3** optional, later.
5. **S4** research only.

**Licensing note.** REBOUND, REBOUNDx and celmech are GPL-3.0 and TidalPy carries a non-commercial clause: use as external oracles only, never port their code.

**Limited application in interactive planetary simulation:** conformal-wrapped, conservation-by-construction collision emulators in a live N-body loop (no published planetary surrogate found that combines domain gating, conformal intervals and exact conservation; UNVERIFIED as an absence); active-learning loops that queue offline hydro for out-of-domain collisions and grow the catalogue.
