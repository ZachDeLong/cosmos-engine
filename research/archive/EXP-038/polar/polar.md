# EXP-038 polar_init survival

EXP-038 producer `input-corrector`, CPU f64, 8 threads. HEAD `3a8dd244ccb8a03b16d55a64bc37f76222f2229c`; producer directory clean.

Variants: P0 = production `polar_init` of the physical state (t = 0). Pb = `polar_init` of the corrected mapping state x₀ = P⁻¹C(real₀) at t = −Δt/2 (relative to the corrected state). Pc = production r₀, v_c, h and clock rate from the physical orbit, clock origin turn(θ₀ − h/2), and the corrected state encoded in the residuals (relative to the original orbit). Reconstruction uses the f32 values in f64 arithmetic; "32-bit" uses the full clock, "kernel" the 24-bit `turn_angle` truncation. Δn_rep is the GPU's effective mean-motion error relative to the intended state's osculating n: per step ω = rate·2π/2³² + h_f32 (ia^{3/2} − 1), ia from the f32 residuals. Δn_corr is the correction itself: n(C(real₀))/n(real₀) − 1 at t = 0.

| Seed | Variant | Angle | p99 |Δr|/r₀ | max |Δr|/r₀ | p99 |Δv|/v_c | RMS δa/a | max δa/a | RMS Δn_rep | max Δn_rep | RMS Δn_corr |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 20261217 | P0 | 32-bit | 4.84e-8 | 5.41e-8 | 5.20e-8 | 7.57e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.73e-7 |
| 20261217 | P0 | kernel | 3.71e-7 | 3.76e-7 | 3.72e-7 | 7.57e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.73e-7 |
| 20261217 | Pb | 32-bit | 4.82e-8 | 5.41e-8 | 5.20e-8 | 7.55e-8 | 1.94e-7 | 1.62e-9 | 3.56e-9 | 1.73e-7 |
| 20261217 | Pb | kernel | 3.71e-7 | 3.77e-7 | 3.71e-7 | 7.55e-8 | 1.94e-7 | 1.62e-9 | 3.56e-9 | 1.73e-7 |
| 20261217 | Pc | 32-bit | 4.83e-8 | 5.41e-8 | 5.20e-8 | 7.57e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.73e-7 |
| 20261217 | Pc | kernel | 3.71e-7 | 3.76e-7 | 3.71e-7 | 7.57e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.73e-7 |
| 83001737 | P0 | 32-bit | 4.82e-8 | 5.40e-8 | 5.20e-8 | 7.62e-8 | 1.89e-7 | 1.61e-9 | 3.54e-9 | 1.74e-7 |
| 83001737 | P0 | kernel | 3.71e-7 | 3.77e-7 | 3.71e-7 | 7.62e-8 | 1.89e-7 | 1.61e-9 | 3.54e-9 | 1.74e-7 |
| 83001737 | Pb | 32-bit | 4.85e-8 | 5.40e-8 | 5.20e-8 | 7.63e-8 | 1.91e-7 | 1.62e-9 | 3.56e-9 | 1.74e-7 |
| 83001737 | Pb | kernel | 3.71e-7 | 3.77e-7 | 3.71e-7 | 7.63e-8 | 1.91e-7 | 1.62e-9 | 3.56e-9 | 1.74e-7 |
| 83001737 | Pc | 32-bit | 4.82e-8 | 5.40e-8 | 5.20e-8 | 7.62e-8 | 1.89e-7 | 1.61e-9 | 3.54e-9 | 1.74e-7 |
| 83001737 | Pc | kernel | 3.71e-7 | 3.76e-7 | 3.71e-7 | 7.62e-8 | 1.89e-7 | 1.61e-9 | 3.54e-9 | 1.74e-7 |
| 70707071 | P0 | 32-bit | 4.83e-8 | 5.40e-8 | 5.21e-8 | 7.64e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 70707071 | P0 | kernel | 3.71e-7 | 3.75e-7 | 3.71e-7 | 7.64e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 70707071 | Pb | 32-bit | 4.82e-8 | 5.38e-8 | 5.20e-8 | 7.66e-8 | 1.93e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 70707071 | Pb | kernel | 3.70e-7 | 3.76e-7 | 3.71e-7 | 7.66e-8 | 1.93e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 70707071 | Pc | 32-bit | 4.83e-8 | 5.40e-8 | 5.21e-8 | 7.64e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 70707071 | Pc | kernel | 3.70e-7 | 3.76e-7 | 3.71e-7 | 7.64e-8 | 1.90e-7 | 1.62e-9 | 3.57e-9 | 1.76e-7 |
| 11235813 | P0 | 32-bit | 4.79e-8 | 5.39e-8 | 5.19e-8 | 7.61e-8 | 1.88e-7 | 1.62e-9 | 3.57e-9 | 1.75e-7 |
| 11235813 | P0 | kernel | 3.71e-7 | 3.76e-7 | 3.72e-7 | 7.61e-8 | 1.88e-7 | 1.62e-9 | 3.57e-9 | 1.75e-7 |
| 11235813 | Pb | 32-bit | 4.85e-8 | 5.40e-8 | 5.19e-8 | 7.65e-8 | 1.92e-7 | 1.62e-9 | 3.56e-9 | 1.75e-7 |
| 11235813 | Pb | kernel | 3.71e-7 | 3.77e-7 | 3.71e-7 | 7.65e-8 | 1.92e-7 | 1.62e-9 | 3.56e-9 | 1.75e-7 |
| 11235813 | Pc | 32-bit | 4.79e-8 | 5.39e-8 | 5.19e-8 | 7.61e-8 | 1.88e-7 | 1.62e-9 | 3.57e-9 | 1.75e-7 |
| 11235813 | Pc | kernel | 3.71e-7 | 3.76e-7 | 3.72e-7 | 7.61e-8 | 1.88e-7 | 1.62e-9 | 3.57e-9 | 1.75e-7 |
