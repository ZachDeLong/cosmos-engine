# Cosmos | CPU precision probe for the GPU tracer port

Snapshot against Cosmos commit f1ec472. No GPU code or benchmark timings. The archived manifest now uses relative paths into the current checkout. Run the following from this directory with Rust 1.100.1.

    cargo run --offline --release
    cargo run --offline --release -- 83001737

run1.txt and run2.txt contain the recorded results. All errors are fractions. The accuracy routine and refined RK4 reference come from cosmos-reference. The CPU64 rows reproduce the CPU WH algorithm. For the other modes the harness reuses the initial conditions and output layout and overwrites every subsequent output. Only accuracy is evaluated. Metadata for encounters, iterations and hashes from the prefill is unused. The test does not validate the GPU or encounters.

## Findings at 16 nominal steps per inner orbit

The ten-moon-period benchmark uses 400 steps. Cartesian f32 passed the position criterion on two seeds but failed the moon effect criterion at 7.43% and 8.32%. The polar f32 variant passed both with moon effect errors of 0.671% and 0.693%. A smaller timestep made Cartesian accuracy worse in the sweep. Validate on the actual device before selecting a production path. Arithmetic contraction and trigonometric implementations may differ.

## Port notes

The planar variant assumes a circular **initial** tracer orbit around GM = 1, plus one circular moon of mass 0.00001 at radius 1. Store initial radius and angle plus four f32 quantities, radius deviation divided by initial radius, radial speed divided by circular speed, tangential speed divided by circular speed minus one, and longitude deviation from unperturbed motion. Zero initialization is correct only for this fixture. The CPU supplies f64 moon positions rounded to f32 per kick epoch.

The polar drift solves for the deviation of eccentric anomaly advance from the initial circular advance. It updates the radius and speed residuals algebraically, retaining the small terms. It uses the true-minus-eccentric anomaly correction at both ends to reconstruct longitude. Full Cartesian state is only required for kicks and output. Preserve the indirect term. The existing CPU implementation uses two atan2 evaluations and is unoptimized. Do not claim a GPU speed advantage before timing.

Validate 1,024 original labels first. Require p99 relative position below 0.001 and relative RMS error of moon-induced displacement below 0.01 against RK4. Compare to CPU WH separately to isolate representation error. Include a no-moon run, position and velocity tails, Newton failure counts, encounter flags and a few intermediate non-periodic times. Then measure 10k, 100k and 1M, separating device, transfer and wall time.
