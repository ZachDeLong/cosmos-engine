# Ring lanes: validation protocol

Status: **pre-registered**. This file was committed before any of the experiments below were run. Results and interpretation go in [ring-lanes.md](ring-lanes.md). Changes to this protocol after the runs must be listed there as deviations.

## Observation to explain

The Phase 2A viewer ran the 1M-tracer ring fixture (seed 20261217, polar f32 Wisdom–Holman, 16 steps per inner orbit, moon m/M = 10⁻⁵ at a = 1). After about 7,575 moon periods, the density-mode render showed thin dark lanes in the outer ring at roughly r ≈ 0.74, 0.77 and 0.82. Those radii were read off a screenshot and are uncertain to about ±0.01.

## Candidate explanations

1. **Physical mean-motion resonances with the moon.** A massless tracer near a first-order interior resonance (moon:tracer period ratio j : j+1) has its eccentricity forced. Its radius then sweeps a(1 ± e), which empties a narrow lane in the radial surface density without removing mass in semi-major axis. Without dissipation, resonances excite and do not clear.
2. **Timestep (step-size) resonances.** Wisdom–Holman samples the perturbation at fixed steps. Harmonics of the synodic frequency j(n − n_m) alias when j(n − n_m)Δt ≈ 2πk.
3. **Statistical fluctuations** of a finite particle count.
4. **Rendering artifacts:** sprite overlap, tone mapping or pixel moiré.
5. **Stroboscopic artifacts:** sampling only at whole moon periods, when the moon is always at the same phase.
6. **f32 representation error** that accumulates over long horizons.

## Predictions

Moon at a_m with G(M + m) and tracer mean motion n = √(GM/a³). First-order interior resonances sit at a_res = a_m (j/(j+1))^{2/3} (M/(M+m))^{1/3}. The mass factor shifts them by −3.3×10⁻⁶, which is negligible.

| Resonance | Order | a_res / a_m | a_m = 0.95 | a_m = 1.00 | a_m = 1.08 |
|---|---:|---:|---:|---:|---:|
| 2:1 | 1 | 0.62996 | 0.5985 | 0.6300 | 0.6804 |
| 3:2 | 1 | 0.76314 | 0.7250 | 0.7631 | 0.8242 |
| 4:3 | 1 | 0.82548 | 0.7842 | 0.8255 | (0.8915, outside) |
| 5:4 | 1 | 0.86177 | 0.8187 | (0.8618, outside) | outside |
| 7:4 | 3 | 0.68833 | 0.6539 | 0.6883 | 0.7434 |
| 5:3 | 2 | 0.71138 | 0.6758 | 0.7114 | 0.7683 |
| 7:5 | 2 | 0.79892 | 0.7590 | 0.7989 | 0.8628 (outside) |

- **P1:** with the moon on, lanes in Σ(r) appear at first-order resonances inside the ring: 2:1, 3:2 and 4:3 for a_m = 1. Second- and third-order resonances scale as e^{order−1} and should be much weaker, because initial e ≈ 0.
- **P2:** with the moon off and identical initial conditions, no lanes appear. Circular Kepler orbits keep their radius.
- **P3:** lane radii scale with a_m.
- **P4:** physical lanes do not move or deepen systematically as Δt changes. Step-size artifacts would.
- **P5:** mean eccentricity, binned by initial radius, peaks at the same resonances. The semi-major-axis distribution shows much shallower features than Σ(r).
- **P6:** Jacobi constants are conserved: bounded and non-secular for the symplectic methods.
- **P7:** step-size aliasing. At 16 steps per inner orbit, (n − n_m)Δt ≤ 0.23 rad across the ring. Aliasing (j(n − n_m)Δt = 2πk) therefore needs harmonics j ≥ 27. Their perturbation amplitude scales roughly as (r/a_m)^j, at most 0.85²⁷ ≈ 0.012 relative to j = 1, and is much smaller inside. The runner prints the exact alias radii. Step-size features are predicted to be negligible at 16 steps and absent at 32 and 64.

## Experiments

All runs use the ring fixture: planet GM = 1, tracers on circular coplanar orbits between 0.55 and 0.85 at uniform surface density, and the moon on a circular orbit, with identical seeded tracers for moon-on and moon-off. The horizon is 8,000 base moon periods (T₀ = 2π√(1/(1 + 10⁻⁵))). Snapshots are taken at 500, 1,000.37, 2,000, 4,000.61, 8,000 and 8,000.29 base moon periods. Times are rounded to whole steps, and the fractional ones avoid stroboscopic sampling.

| ID | Integrator | Tracers | Seeds | Steps / inner orbit | Moon a_m | Purpose |
|---|---|---:|---|---|---|---|
| G1 | GPU polar f32 WH | 1M | 20261217, 83001737, 1234567 | 16 | 1.00 | Main result, seed repeatability |
| G0 | same | 1M | same three | 16 | off | Control |
| G2 | same | 1M | 20261217 | 32, 64 (with their own controls) | 1.00 | Timestep convergence |
| G3 | same | 1M | 20261217 | 16 | 0.95, 1.08 | Resonance scaling |
| C1 | CPU f64 WH | 256-tracer subset | 20261217 | 16 | 1.00 | Representation error, to 8,000 periods |
| R1 | CPU f64 RK4, barycentric, all bodies integrated | same subset | 20261217 | 256 and 512 | 1.00 | Independent reference, to 2,000 periods |

The subset is selected by initial radius in a fixed order from the fixture: 96 tracers nearest the 3:2 resonance, 96 nearest 4:3, and 64 evenly spaced across the ring away from all tabulated resonances (more than 0.01 from every entry).

## Observables

- **Radial surface density:** a histogram of planet-centred r from the simulation state, over 0.55–0.85 in 300 bins of Δr = 0.001. Dividing by annular area gives Σ(r). The deficit is D(r) = N_on(r)/N_off(r) − 1, with Poisson σ_D = (N_on/N_off)√(1/N_on + 1/N_off) and z = D/σ_D.
- **Lane:** a contiguous run of bins with z < −5. Its position is the bin with the most negative z.
- **Osculating elements:** a and e about the planet (μ = GM), from f64 conversions of the state. Reported as mean e in 0.005 bins of initial radius, and as the a-distribution deficit with the same binning as Σ.
- **Jacobi constant:** C_J = 2Ω(x v_y − y v_x) − v² + 2(GM/|r − r_p| + Gm/|r − r_m|), in the barycentric inertial frame, with Ω the moon's mean motion. Planet and moon states come from the exact two-body orbit for the WH runs, and from the integrated bodies for RK4. Reported as relative drift |C_J(t) − C_J(0)|/|C_J(0)| per tracer: median, p99 and maximum.

## Acceptance criteria

| # | Criterion | Pass if |
|---|---|---|
| A1 | Statistics | Every claimed lane has z < −5 in all three G1 seeds. In every G0 control, no bin has \|z\| > 5. |
| A2 | Location | Each lane's position is within 0.003 of a tabulated resonance radius. A lane with no resonance within 0.003 is unexplained and fails A2. |
| A3 | Scaling | In G3, lanes appear at the a_m-scaled first-order radii within 0.003 for each of a_m = 0.95 and 1.08. Lanes at the a_m = 1 positions do not persist. |
| A4 | Timestep convergence | Across 16, 32 and 64 steps (G1 seed 1, G2), lane positions agree within 0.002 and lane depths within 3σ. χ²/dof of D(r) between 16 and 64 steps is below 2. |
| A5 | Stroboscopic | At 8,000.29 periods, lanes match 8,000 within 0.002 in position and 3σ in depth. |
| A6 | Representation, against CPU f64 WH (C1) | For subset band means at each snapshot, mean e agrees within 5% (relative) or 2×10⁻⁵ (absolute), whichever is larger. Per-tracer \|Δa\|/a < 10⁻⁴ for 99% of the subset. |
| A7 | Independent reference, RK4 (R1) | Refinement 256 → 512 changes band mean e by < 1%. GPU and CPU WH band mean e agree with RK4 512 within 5% or 2×10⁻⁵ at 500, 1,000.37 and 2,000 periods. |
| A8 | Jacobi | GPU f32: median relative drift < 10⁻⁶ and p99 < 10⁻⁵ at every snapshot, and median at 8,000 ≤ 2× median at 1,000.37. CPU f64 WH: median < 10⁻⁸. RK4: reported only, not gated; it is not symplectic. |
| A9 | Eccentricity signature | Mean e binned by initial radius peaks within 0.003 of each first-order resonance radius claimed as a lane. |

**Verdict rule.** A lane is called a physical resonance only if A1–A5 and A9 hold for it, and the integrator is trusted at this horizon only if A6–A8 hold. Rendering artifacts are rejected automatically if A1 holds, because the observables come from simulation state and not from images. Anything that fails is reported as a failure together with the failing measurement. Thresholds will not be adjusted after the runs.

## Known limitations, stated in advance

- The RK4 reference covers 2,000 periods and 256 tracers, not 8,000 periods and 1M. Agreement beyond 2,000 periods rests on CPU f64 WH and on convergence of the distributions across timesteps.
- Individual trajectories near resonance may diverge in phase over thousands of orbits. The gates therefore use distributions and band means, and phase errors are only reported.
- Tracers are massless and collisionless, so no clearing, self-gravity or viscosity is modelled. The lanes are kinematic.
- There is one moon on a fixed circular orbit, with mass edits off.
