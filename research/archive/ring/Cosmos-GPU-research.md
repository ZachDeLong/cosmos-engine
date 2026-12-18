# Cosmos Engine • How much of a ring needs its own orbit?

Research brief for the first GPU prototype · 17 December 2026

**Recommendation.** Keep the original Rust reference solver and direct GPU tracer path. Challenge them with a second way to represent a smooth ring. Integrate a sparse grid of orbits and reconstruct how the moon displaces the material between them. Use independent test orbits to detect when that approximation becomes unreliable. The product opportunity is letting the user see which parts of the experiment are resolved, where the model is failing, and what more accuracy costs.

**Result.** In one CPU experiment, a 129 × 64 grid reconstructed unseen positions after ten moon orbits with 0.0121% error at the 99th percentile. The same grid missed the proposed 0.1% target after 25 orbits. A heavier moon broke it sooner. This warrants a bounded GPU comparison. It does not establish novelty, a speedup, or accurate density reconstruction.

## 1. What has already been done

| Closest work | Consequence for Cosmos |
|---|---|
| [Solar](https://github.com/ChaseFranz/solar) describes a Rust + wgpu sandbox with a CPU f64 reference, GPU direct and tree gravity, SPH and diagnostic comparisons. [Galax](https://github.com/knekvasil/galax) implements a 2D GPU fast multipole pipeline. | Our initial stack has close public precedents. Use these as engineering comparators. Their performance claims were not reproduced. |
| [GLISSE](https://arxiv.org/pdf/2011.03484) advances the planets on CPU and sends chunks of their history to the GPU to advance test particles. [GENGA II](https://arxiv.org/abs/2201.10058) includes semi-active particles and real-time visualization. | Build a strong batched tracer baseline. Allow a user edit to terminate a batch. A million decorative particles would be a weak comparison. |
| [GENGA on consumer GPUs](https://arxiv.org/abs/2309.08217) uses lower precision for distant forces. Its experiments found similar energy errors but substantially larger angular momentum uncertainty. | Test precision by stage. Include orbital phase and angular momentum alongside throughput. Those results do not validate an all-f32 integrator. |
| [TES](https://arxiv.org/abs/2102.00465) integrates deviations from Kepler motion. [Hahn & Spitale](https://arxiv.org/abs/1306.1135) model ring self-gravity with smooth streamlines. [Hahn & Angulo](https://arxiv.org/abs/1501.01959) and [ColDICE](https://arxiv.org/abs/1509.07720) adaptively represent cold collisionless matter. | Both subtracting predictable motion and representing a continuum sparsely have precedents. Our test combines the ideas for interactive reconstruction. It does not implement these solvers. |
| [JZ-FMM paper](https://arxiv.org/abs/2609.09307) and [code](https://github.com/jstuecker/jzfmm) organize mutual gravity around GPU-friendly tree traversal and differentiable calculations. | Later, benchmark contiguous child groups, shared source loads and memory cost for massive debris. A tree has little to offer a ring with only two gravity sources. |
| [SHARD](https://arxiv.org/abs/2606.17348) interpolates precomputed hydrodynamic collision outcomes and compresses debris in velocity space. [2026 GENGA review](https://arxiv.org/abs/2604.09184) reports that artificially accelerating collisions can bias composition. | Later, distinguish a fast impact preview from a resolved fluid calculation. Test composition and debris distributions, reject out-of-domain lookup, and disclose the approximation. |

The literature and public repository search covers close analogues, including 2026 preprints. It cannot establish priority or describe unpublished systems. The narrow research question is whether sparse perturbations, independent error checks and selective direct replay can coexist within an interactive frame budget through live edits.

## 2. The experiment

Imagine initially labeling every point of a flat ring by its radius and angle. After ten moon orbits, neighbors in that initial map may have traveled vastly different distances. A naive interpolation between their current positions can cut straight through the planet. Most of that motion is known analytically.

1. Assign each initial label (r, a) a circular reference angle b = a + t r⁻³ᐟ², in units with GM = 1.
2. Compute the actual position z for grid orbits using direct numerical integration. Treat x + iy as a convenient two-dimensional vector.
3. Rotate into the reference basis and store the deviation d = z exp(−ib) − r.
4. At any new label interpolate d from a 4 × 4 neighborhood, wrap the angular index and reconstruct z ≈ (r + d) exp(ib). The reconstruction uses initial labels, without assuming that nearby points on screen share velocities.

This is spatial interpolation of a snapshot. The grid orbits are integrated directly throughout. Reconstructed points never become inputs to the next step. The method does not yet solve arbitrary velocity distributions, tracer collisions or mutual gravity.

### Test conditions

- Planet mass 1, circular moon at unit separation, mass ratio 0.00001 or 0.0001. Planet-centered equations include the indirect acceleration. Initially circular orbits with radii 0.55–0.85, zero inclination and zero velocity dispersion.
- NumPy and SciPy offline numerical analysis in double precision. DOP853 reference with relative tolerance 10⁻¹². The Rust workspace was untouched. Reference and grid orbits share a vectorized solve, with independent initial labels. Reintegrating 256 holdouts more tightly changed normalized positions by at most 2.21 × 10⁻⁸ across the main 100-period run. This checks tolerance sensitivity, not independent solver agreement.
- Hold out 4,096 random labels uniform in area. Measure position error divided by each initial radius. The threshold is p99 below 0.1% for this particular smooth test. No points were removed. A second metric divides the RMS position error by the RMS displacement caused by the moon. A method that ignores the moon entirely scores 100% on that metric.

### What passed and what failed

All percentages below use local cubic interpolation on the same 8,256 grid trajectories. The 10-period test is the plan’s initial position criterion. Longer tests deliberately stress it.

| Moon mass ratio | Moon periods | p99 error | Worst error | RMS error / moon signal | Position criterion |
|---:|---:|---:|---:|---:|---|
| 10⁻⁵ | 10 | 0.0121% | 0.0436% | 0.746% | Pass |
| 10⁻⁵ | 25 | 0.294% | 0.536% | 6.43% | Fail |
| 10⁻⁵ | 50 | 1.51% | 4.32% | 12.45% | Fail |
| 10⁻⁵ | 100 | 7.98% | 33.33% | 38.50% | Fail |
| 10⁻⁴ | 5 | 0.0392% | 0.179% | 0.498% | Pass on p99 only |
| 10⁻⁴ | 10 | 0.141% | 0.447% | 0.800% | Fail |

**Controls.** At ten periods with the lighter moon, direct position interpolation produced 1.638% p99 error and ignoring the moon produced 1.942%. Separating the deviation cut the interpolation error about 136-fold at the same grid size. The earlier spline trial gave a roughly 74-fold reduction. Both ratios measure errors. Neither is a speed ratio. A second seed with 8,192 new test labels again passed at ten periods (0.0108%) and failed at 25 (0.289%).

**Why the acceptance test needs another metric.** At ten periods, just 2,080 grid orbits also passed (0.0876% p99), yet the RMS error was 5.77% of the moon’s signal. At a quarter period, even ignoring the moon passed the absolute position test in the spline trial. Add a signal criterion and a spatial density comparison before claiming a convincing ring. Position accuracy alone can hide erased structure.

**Alternative grid.** A 257 × 32 grid uniform in orbital frequency and angle reached 0.0464% at ten periods and 0.175% at 25. It traded initial accuracy for a smaller late error, still missing the target. Both spacing and aspect ratio changed, so the effect of each remains open.

## 3. The experiment to fund next

**Question.** Can one million displayed samples stay trustworthy when a user changes the moon’s mass, while costing less than one million independently advanced tracers?

- **A. Direct baseline.** Batch source histories and run tuned independent GPU tracers. Also try a rendering-only analytic no-moon control to expose how much time drawing costs.
- **B. Fixed reconstruction.** Advance the grid and evaluate the 16-tap displacement interpolation only for displayed samples. Check timing at 1, 8, 32 and 128 physics steps per frame. Reconstruction may cost more than one direct step. Reuse coefficients per tile only if profiling supports it.
- **C. Selective replay.** Reserve independent sentinel trajectories to check each region, with extra sampling near resonances and potential encounters. Compare both positions and velocities. If errors grow, subdivide or switch the affected labels to direct integration. Recover new states by replaying the saved source history from trusted initial conditions or a validated checkpoint. Starting from a bad interpolation preserves its error. If replay falls behind, show the last validated state and slow simulated time.
- **Blind test.** Keep a second validation population hidden from refinement decisions. Count false negatives and missed flybys. Sparse checks provide empirical confidence only. Never show an unchecked region as guaranteed accurate. Include a scheduled mass change, a flyby, a cold ring with small velocity dispersion and a long undisturbed control. Use the cold planar case only until additional dimensions are modeled.
- **Proposed decision.** Freeze thresholds before the next run. Require p99 position error below 0.1%, RMS error below 2% of the moon signal when measurable, and compare density-bin differences and resonance amplitudes against sampling noise. Report worst cases and flagged coverage. Reject the accelerated mode if it loses features or fails to yield a material win, provisionally 2× sustained simulated time at matching accuracy and p95 frame time ≤16.7 ms at 1080p. Count checking, interpolation, replay, transfers and rendering. Measure cold-start cost separately.

The grid size is about 1/121 of a million. That ratio ignores validation, reconstruction, load imbalance and rendering. The experiment never advanced a million particles or timed a GPU. Report integrated trajectories and reconstructed samples separately.

## 4. Longer-term opportunities

1. **A visible accuracy overlay.** Let a user click a region, inspect the active representation and last measured discrepancy, then replay it at higher resolution. The scientific value is knowing which features survive a stricter rerun. Test if users can correctly identify an unsupported result.
2. **Work backwards from a desired structure.** Try a short-horizon inverse problem inspired by [JZ-FMM](https://arxiv.org/abs/2609.09307). Fit the mass and orbit of a hidden moon to a synthetic density profile. Start with a grid search, then compare gradients. Report multiple plausible solutions. Chaotic histories and density degeneracies make uniqueness unsafe to assume.
3. **Impact previews with calibration.** Compare a [SHARD-like](https://arxiv.org/abs/2606.17348) outcome model against held-out hydrodynamic cases and highlight where it fails. Preserve material histories. A plausible remnant mass cannot establish that the visible impact dynamics were resolved.

**Implementation order.** Finish Phase 0A. Keep the direct solver as the reference path throughout. Run the reconstruction comparison only once the GPU baseline is measurable. Avoid adding a tree, neural surrogate or fluid solver to the two-source experiment.
