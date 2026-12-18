# Scientific requirements

This is the evaluation brief. The original experimental protocols govern historical verdicts. Proposed release targets below require separate measurements.

## Controls and accuracy

| Test | What to establish |
|---|---|
| Circular binary | G = 1, equal masses 0.5 at separation 1, no softening, 10 periods. Resolve relative-vector and unwrapped phase error against analytic motion at every tick. Track energy, angular momentum, momentum and center of mass. Require the eight original Phase 0A gates when reproducing that reference. A new algorithm needs a convergence law suited to its order. |
| Eccentric binary | Compare e = 0.5 to exact motion at several resolutions, including periapsis. |
| Force snapshot | Seed 20261217, 1024 Plummer bodies, softening 1/128. Check stable initial-state hash, independently ordered forces, relative tails, absolute residuals near cancellation and net internal force. |
| Smooth ring | Same labels, epochs and perturbation with a no-moon control. Over ten moon periods require position p99 divided by initial radius below 0.001 and RMS error relative to the moon signal below 0.01. Report velocity tails, solve failures, nonfinite values and encounters. Compare to an independently refined reference. |
| Long ring | Use bins and samples declared before observing the result. Test center, depth, eccentricity and individual state errors separately. Include controls, additional seeds, shifted moon radii, shifted output phase and timestep refinement. |
| Frame and edits | Preserve relative motion through large translations, frame changes and camera motion. Replay the same scheduled changes across render rates and batch sizes. Account for external work and restart diagnostics where the invariant changes. |
| Unsupported regimes | Flag unresolved or unbound cases. Before claiming resolved encounters, test closest approach and deflection on grazing, fast, repeated and simultaneous crossings. |

State the equations, units, softening, sample definition, time alignment, reference uncertainty and exclusions. A tracer can exchange energy with a moving moon. Evaluate the Jacobi invariant only when the circular restricted model applies. Never use a projection onto an invariant as the sole evidence of accuracy.

## Frozen long-run criteria

The [original lane protocol](validation/ring-lanes-protocol.md) defines all thresholds, seeds, epochs and deviations to report. For a blind design exercise provide this section before exposing implementation-specific materials.

- A1–A5 and A9 govern the physical attribution of a lane. Check significance, predicted location, scaling, timestep consistency, output phase and eccentricity.
- A6 checks representation on the original subset at every epoch. Band mean eccentricity must agree within 5% or 0.00002 absolute, whichever is larger. Relative semimajor-axis error must be below 0.0001 for 99% of the sample.
- A7 checks independent reference refinement and agreement through 2000 periods. The reference refinement bound is 1% and the agreement bound is 5% or 0.00002 absolute.
- A8 requires median GPU relative Jacobi drift below 1e-6 and p99 below 1e-5 at every snapshot. Median at 8000 periods must be at most twice the median at 1000.37. CPU median must be below 1e-8.

All A6–A8 must pass for trust at the stated horizon. A different mathematical formulation may need a separate reference design. Declare it before running and keep the original comparison where applicable. Exploratory reconstruction used its own error criteria and checkpoint sampling. It cannot inherit a production pass.

## Performance and release evidence

Use matched physical duration, scale, resolution, active interactions and passing accuracy. Separate compilation, initialization, uploads, steady completed device work, synchronization, wall time, rendering, diagnostics, peak memory and readbacks. Include hardware, driver, backend, build flags, toolchain, revision, input hash and seed.

For the proposed interactive release test warm up and collect five 30-second trials at 1080p. Report p50, p95, p99 and worst frame with achieved moon periods per wall second. Initial targets are p95 at most 16.7 ms and at least 0.1 periods per wall second. Report power measurement scope and joules per period when available. Keep shorter exploratory trials labeled. Cross-engine claims require comparable physical models and settings.
