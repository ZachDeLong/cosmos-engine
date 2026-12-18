# Cosmos Engine | Starting new trajectories without replay

18 December 2026 • Standalone Rust CPU experiment

**Yes, for the smooth circular ring within the tested horizons.** The final method passed all 440 original checkpoints with no replay and 6.2% fewer trajectory-orbits than the previous budgeted replay controller. The improvement required earlier refinement, a conserved-speed correction and better interpolation. Dropping replay while retaining the previous activation schedule failed 129 checkpoints.

## Results on the same seven runs

| Controller / CSV prefix | Misses | Peak p99 position | Worst position | Peak RMS / signal | Total trajectory-orbits |
|---|---:|---:|---:|---:|---:|
| Previous replay / control | 0 | 0.09181% | 1.980% | 0.975% | 29,547,776 |
| No replay, old schedule / match | 129 | 0.42419% | 2.588% | 1.704% | 17,840,768 |
| Online refinement / widejac | 0 | 0.09082% | 1.635% | 0.563% | 34,587,136 |
| Online with 90k active cap / capwidejac | 0 | 0.09551% | 1.635% | 0.563% | 27,608,704 |
| Split grid / splitwidejac | 0 | 0.09515% | 1.635% | 0.566% | 24,265,024 |
| Split grid, wider readout / higher | 0 | 0.06451% | 1.605% | 0.569% | 24,265,024 |
| **Earlier trigger / ahead** | **0** | **0.02594%** | **0.545%** | **0.493%** | **27,718,784** |

The earlier trigger cut peak p99 error about 72% against the previous replay controller. Peak p99 velocity error was 0.02554% of initial circular speed. Peak integration work was 82,752 units per orbit versus the replay budget of 90,000. This work measure excludes the cost of synthesizing and displaying points. Replay work is zero, but the active set still grows and the wider readout can be expensive.

## What failed and why the trigger matters

On the two initial runs, simple four-point insertion with no speed correction failed 103 of 130 checkpoints. Adding the Jacobi correction alone still failed 53. Widening insertion to as many as eight parent states passed those two cases, but the unconstrained controller eventually activated 131,712 trajectories. Restricting extra angular resolution to the outer quarter by radial width cut the active set to 82,752.

The split grid originally triggered when any probe in a band reached roughly 0.017% error. The final policy starts one refinement level when that value reaches **0.0075%**. A new orbit inherits a smaller initial error when synthesis happens earlier. The switch was tuned after seeing the first 125-period extension. Results on the original seven runs are exploratory.

## Stress tests

- An additional moon mass ratio of 0.00005 over 40 orbits passed with 0.01561% peak p99 position error under the final policy.
- Extending the original light-moon run to 125 orbits showed where the basic method broke. A 4 × 4 readout first failed at orbit 103. Integrating the entire split grid from the start with that same readout first failed at 106. The grid readout itself was a limitation.
- With 8 × 8 readout at full resolution, the original trigger missed at orbits 123 and 125. The early trigger passed all 125 at 0.09123% peak p99, close to the fully integrated split-grid control at 0.08728%. A fresh seed tested after selecting the early trigger also passed all 125, peaking at 0.08351%. The worst individual error on that fresh seed was 2.60%, so local safeguards still matter.
- These extensions use a twice-finer reference. They overlap earlier scenarios and should not be summed into an independent sample count.

**Engineering decision.** Prototype the early-trigger version after the direct tracer baseline. Compare 4 × 4 and 8 × 8 readout at matched physical accuracy and rendering resolution. Measure GPU time for insertion, integration and readout separately. Retain a fallback for outliers and any change that invalidates the conserved quantity, especially user edits to the moon.

## What was tested

A band of massless tracers starts on circular, coplanar orbits from 0.55 to 0.85 times the moon’s orbital radius. Planet mass, moon distance and G are one. The moon is on a prescribed circular relative orbit. The planet-centered equations include indirect acceleration. Positions and velocities were integrated in Rust f64 with the same sixth-order symmetric scheme as the prior experiments, 384 steps per moon period. The main benchmark has three label seeds at each of two moon mass ratios (0.00001 for 100 periods and 0.0001 for 30), plus one 50-period case at 0.00003.

At each checkpoint, only the 512 control trajectories inform online refinement. A separate 8,192 random labels uniform in area measure accuracy. The simulator reads the control positions for that time, never their future states. Audit data never initialize nodes. The frozen-schedule comparison alone imports the old decisions to isolate the effect of replacing historical replay. Unlike the other variants, it cannot adjust its decisions to compensate for initialization error.

### Replay-free initialization

1. At each whole moon period, work in a local basis rotating with the unperturbed circular orbit of each original label. Subtract the expected circular position and velocity. This leaves four much smoother values to interpolate.
2. Insert new points halfway between parent labels. Use up to eight neighboring values along the new dimension, with periodic wrapping around the ring. Rotate the reconstructed state back to the integration frame.
3. Compute the Jacobi constant from the new label’s known initial circular state. At its reconstructed location, adjust the rotating-frame speed to match that constant, preserving velocity direction. This constraint applies to this circular restricted problem. It does not recover the true trajectory uniquely.
4. Integrate the new state independently from its insertion time onward. No historical force steps, source logs or validation trajectories are used to reconstruct it. Its own errors can propagate to later generations.
5. Start at 129 radii and 64 angles. Prepare the first radial refinement at orbit one. Refine at most one level per band at each checkpoint, to 1,025 radii. Only the outer four of 16 bands double to 128 angles in the split-grid variants. The maximum active count includes the 512 probes and interpolation margins.
6. Use 4 × 4 interpolation for ordinary readout. In the higher-order variants, use 8 × 8 once the finest level has all the neighbors needed. This can cost four times as many grid reads per reconstructed point. It does not change the integration history because the finest level cannot request further refinement.

### Limits on the conclusion

Peak p99 is the largest per-checkpoint 99th percentile across the runs. Position errors use each initial radius as the denominator. Velocity errors use each initial circular speed. The signal metric is RMS position error relative to RMS displacement from the no-moon circular solution. The original pass criteria were p99 position below 0.1% and signal error below 2%. Velocity and worst individual error are additional diagnostics. Passing the thresholds does not imply every trajectory improved.

This is a CPU numerical experiment. Work counts a trajectory advanced by one moon period, including the controller probes. Counts exclude initialization, interpolation, auditing, GPU transfers and rendering. No wall-time or GPU acceleration is inferred. Whole-orbit sampling can miss between-checkpoint errors. The tests do not cover self-gravity, collisions, eccentric moons, changing masses, live edits, arbitrary velocity distributions or visual density fidelity. Retain direct integration as a fallback.

### Reproduction

Extract the ZIP and run ./no-replay.ps1 in PowerShell with Rust installed. Use -Smoke for the first four checkpoints. The script makes a fresh run directory and compares the CSVs. The original toolchain was rustc 1.100.1 on Windows. Native code generation and floating-point differences can affect final digits.

The seven control CSVs are archived inputs from the previous replay experiment. Their levels column sets the frozen schedule for match runs. The other simulations use the included Rust source. Prefixes l and h denote lighter and heavier moons, m the intermediate case. The unsuffixed stress runs and extra case use audit trajectories integrated at 768 steps per moon period. The fine run also advances the grid at 768 steps. CSV errors are fractions. Multiply by 100 for percentages. The invalid column counts failed speed corrections.
