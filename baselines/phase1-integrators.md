# Phase 1 integrator comparison: leapfrog vs Wisdom–Holman

commit `c3ed28573ca9e22a01fdae7150f2ec1c940563a8` · rustc 1.100.1 (20ddd0171 2026-11-25) · release · CPU AMD Ryzen 7 9700X 8-Core Processor

1024 tracers (seed 20261217), 10 moon periods (T_moon = 6.283154, inner orbit 2.562854), outputs every moon period. 79 tracers in the 2:1 resonance band (0.62, 0.645). Encounter flag radius 0.0448 (3 Hill radii).

Gates fixed before the sweep: position p99 < 0.001 r₀; reference refinement < 0.1 of that; moon effect RMS < 0.01.

Reference: RK4 at 2048 steps/inner orbit (50210 steps). Refinement change vs ×2: 4.23e-10 r₀ (ok). RK4 no-moon vs exact Kepler: p99 4.15e-10 r₀. Reference RMS moon displacement after 10 periods: 3.673e-3. Reference encounters: 0.

## Accuracy

| Method | Steps/inner orbit | p99 pos err / r₀ | Max | Resonance p99 | p99 vel err / v_c | Max phase (rad) | Moon effect pos RMS | Moon effect vel RMS | No-moon p99 vs Kepler | Failed tracers | Encounters | Kepler iters mean/max/fail |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| leapfrog | 8 | 2.21e0 | 2.24e0 | 2.16e0 | 2.00e0 | 3.14e0 | 2.96e0 | 2.70e0 | 2.21e0 | 1024 | 0 | – |
| leapfrog | 16 | 2.06e0 | 2.06e0 | 2.04e0 | 2.00e0 | 3.14e0 | 1.35e0 | 1.42e0 | 2.06e0 | 1024 | 0 | – |
| leapfrog | 32 | 1.59e0 | 1.64e0 | 1.07e0 | 1.59e0 | 1.89e0 | 4.09e-1 | 4.82e-1 | 1.59e0 | 1024 | 0 | – |
| leapfrog | 64 | 4.66e-1 | 4.84e-1 | 2.86e-1 | 4.67e-1 | 4.88e-1 | 1.06e-1 | 1.28e-1 | 4.66e-1 | 1024 | 0 | – |
| leapfrog | 128 | 1.18e-1 | 1.23e-1 | 7.18e-2 | 1.18e-1 | 1.23e-1 | 2.66e-2 | 3.23e-2 | 1.18e-1 | 1024 | 0 | – |
| leapfrog | 256 | 2.95e-2 | 3.07e-2 | 1.79e-2 | 2.96e-2 | 3.07e-2 | 6.65e-3 ✓ | 8.07e-3 | 2.95e-2 | 1024 | 0 | – |
| leapfrog | 512 | 7.38e-3 | 7.67e-3 | 4.49e-3 | 7.41e-3 | 7.67e-3 | 1.66e-3 ✓ | 2.02e-3 | 7.37e-3 | 1024 | 0 | – |
| leapfrog | 1024 | 1.85e-3 | 1.92e-3 | 1.12e-3 | 1.85e-3 | 1.92e-3 | 4.16e-4 ✓ | 5.05e-4 | 1.85e-3 | 278 | 0 | – |
| leapfrog | 2048 | 4.62e-4 ✓ | 4.80e-4 | 2.81e-4 | 4.64e-4 | 4.80e-4 | 1.04e-4 ✓ | 1.26e-4 | 4.62e-4 | 0 | 0 | – |
| leapfrog | 4096 | 1.15e-4 ✓ | 1.20e-4 | 7.02e-5 | 1.16e-4 | 1.20e-4 | 2.60e-5 ✓ | 3.16e-5 | 1.15e-4 | 0 | 0 | – |
| wisdom-holman | 8 | 6.91e-4 ✓ | 9.87e-4 | 5.08e-4 | 6.91e-4 | 9.87e-4 | 2.77e-2 | 3.12e-2 | 1.26e-12 | 0 | 0 | 2.84/3/0 |
| wisdom-holman | 16 | 1.63e-4 ✓ | 2.39e-4 | 1.16e-4 | 1.63e-4 | 2.39e-4 | 6.71e-3 ✓ | 7.48e-3 | 1.79e-12 | 0 | 0 | 2.78/3/0 |
| wisdom-holman | 32 | 4.14e-5 ✓ | 6.08e-5 | 2.92e-5 | 4.15e-5 | 6.08e-5 | 1.71e-3 ✓ | 1.91e-3 | 2.43e-12 | 0 | 0 | 2.69/3/0 |
| wisdom-holman | 64 | 1.05e-5 ✓ | 1.54e-5 | 7.38e-6 | 1.05e-5 | 1.54e-5 | 4.33e-4 ✓ | 4.82e-4 | 3.22e-12 | 0 | 0 | 2.57/3/0 |
| wisdom-holman | 128 | 2.62e-6 ✓ | 3.84e-6 | 1.84e-6 | 2.62e-6 | 3.84e-6 | 1.08e-4 ✓ | 1.20e-4 | 8.78e-12 | 0 | 0 | 2.42/3/0 |
| wisdom-holman | 256 | 6.55e-7 ✓ | 9.59e-7 | 4.61e-7 | 6.56e-7 | 9.59e-7 | 2.71e-5 ✓ | 3.01e-5 | 2.12e-11 | 0 | 0 | 2.29/3/0 |
| wisdom-holman | 512 | 1.64e-7 ✓ | 2.40e-7 | 1.15e-7 | 1.64e-7 | 2.40e-7 | 6.76e-6 ✓ | 7.53e-6 | 7.10e-11 | 0 | 0 | 2.17/3/0 |
| wisdom-holman | 1024 | 4.10e-8 ✓ | 6.00e-8 | 2.89e-8 | 4.11e-8 | 6.00e-8 | 1.69e-6 ✓ | 1.88e-6 | 2.13e-10 | 0 | 0 | 2.06/3/0 |
| wisdom-holman | 2048 | 1.03e-8 ✓ | 1.50e-8 | 7.32e-9 | 1.03e-8 | 1.50e-8 | 4.28e-7 ✓ | 4.77e-7 | 6.00e-10 | 0 | 0 | 2.01/3/0 |
| wisdom-holman | 4096 | 2.59e-9 ✓ | 3.76e-9 | 1.91e-9 | 2.59e-9 | 3.76e-9 | 1.83e-7 ✓ | 2.27e-7 | 1.56e-9 | 0 | 0 | 2.00/3/0 |

## Cost (single-thread CPU f64)

| Method | Steps/inner orbit | Steps | ns / tracer-step | ns / tracer / moon period | Replay identical |
|---|---:|---:|---:|---:|---|
| leapfrog | 8 | 200 | 6.6 | 132 | yes |
| leapfrog | 16 | 400 | 6.5 | 260 | yes |
| leapfrog | 32 | 790 | 6.4 | 508 | yes |
| leapfrog | 64 | 1570 | 6.4 | 1011 | yes |
| leapfrog | 128 | 3140 | 6.5 | 2028 | yes |
| leapfrog | 256 | 6280 | 6.5 | 4073 | yes |
| leapfrog | 512 | 12560 | 6.5 | 8130 | yes |
| leapfrog | 1024 | 25110 | 6.4 | 16116 | yes |
| leapfrog | 2048 | 50210 | 6.4 | 32219 | yes |
| leapfrog | 4096 | 100420 | 6.4 | 64434 | yes |
| wisdom-holman | 8 | 200 | 49.5 | 991 | yes |
| wisdom-holman | 16 | 400 | 49.8 | 1990 | yes |
| wisdom-holman | 32 | 790 | 50.0 | 3952 | yes |
| wisdom-holman | 64 | 1570 | 50.4 | 7918 | yes |
| wisdom-holman | 128 | 3140 | 48.8 | 15334 | yes |
| wisdom-holman | 256 | 6280 | 45.1 | 28304 | yes |
| wisdom-holman | 512 | 12560 | 42.0 | 52744 | yes |
| wisdom-holman | 1024 | 25110 | 39.7 | 99748 | yes |
| wisdom-holman | 2048 | 50210 | 38.4 | 192599 | yes |
| wisdom-holman | 4096 | 100420 | 38.2 | 383467 | yes |

## Runtime at matched accuracy

| Criterion | Method | Cheapest passing steps/inner orbit | ns / tracer / moon period | s / moon period for 1M tracers (1 thread, extrapolated) |
|---|---|---:|---:|---:|
| position p99 < 1e-3 r0 | leapfrog | 2048 | 32219 | 32.219 |
| position gate and moon effect < 1% | leapfrog | 2048 | 32219 | 32.219 |
| position p99 < 1e-3 r0 | wisdom-holman | 8 | 991 | 0.991 |
| position gate and moon effect < 1% | wisdom-holman | 16 | 1990 | 1.990 |

- Identical seeded initial conditions and output times (every moon period) for every run; errors are planet-centred.

- Leapfrog integrates planet, moon and tracers barycentrically. Wisdom-Holman drifts tracers on exact Kepler orbits about the planet and kicks them with the moon's direct and indirect terms; the planet-moon pair follows its exact two-body orbit.

- Moon effect = (moon run − no-moon run), compared with the same difference in the reference; this isolates how well the moon-driven disturbance is captured.

- Timings: single-threaded CPU f64, minimum of repeated unobserved replays (outputs recorded, no encounter checks); replays must reproduce the observed run's final state bit for bit.

