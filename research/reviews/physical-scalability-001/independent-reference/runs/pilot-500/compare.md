# Independent reference comparison (generated)

Primary reference: `radau-eps1e-9+tangent`. Tracers: 8 (3:2: 2, 4:3: 2, control: 2, 2:1: 2). Epochs (base moon periods): [500.0]. Matched output time t = step16 · Δt₁₆.

## Cost

| method | thread s | wall s | steps/inner orbit | evals/step | rejected | extra | thread-h extrapolated to 304 tracers × 8000.29 periods |
|---|---:|---:|---:|---:|---:|---:|---:|
| radau-eps1e-9+tangent | 1.061 | 0.160 | 40.265 | 22.312 | 0 | 0 | 0.179 |
| radau-eps1e-10 | 0.910 | 0.133 | 55.980 | 20.182 | 0 | 0 | 0.154 |
| gbs-tol1e-15 | 1.072 | 0.178 | 26.480 | 51.326 | 0 | 1083010 | 0.181 |
| wh16 | — | 0.022 | — | — | null | null | — |
| wh32 | — | 0.026 | — | — | null | null | — |
| wh64 | — | 0.032 | — | — | null | null | — |

## t = 500.0 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.769614e-2 | 2.84e-13 | 6.78e-13 | 4.41e-12 | 4.81e-10 | 1.08e-9 |
| 3:2 | radau-eps1e-10 | 1.769614e-2 | 8.73e-15 | 1.24e-14 | 1.11e-13 | 1.81e-11 | 2.67e-11 |
| 3:2 | radau-eps1e-9+tangent | 1.769614e-2 | — | — | — | — | — |
| 3:2 | wh16 | 1.769605e-2 | 8.01e-8 | 1.06e-6 | 5.95e-7 | 5.03e-5 | 1.58e-4 |
| 3:2 | wh32 | 1.769612e-2 | 2.00e-8 | 2.64e-7 | 1.48e-7 | 1.26e-5 | 3.95e-5 |
| 3:2 | wh64 | 1.769613e-2 | 5.01e-9 | 6.58e-8 | 3.70e-8 | 3.14e-6 | 9.88e-6 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.33, p99 1.34, max 1.34 | classes {"regular":2} | a-sensitivity p50 1.5e0, max 2.5e0 | pointwise-sensitive 0 | | |
| 4:3 | gbs-tol1e-15 | 2.179490e-3 | 3.98e-14 | 4.36e-14 | 9.51e-13 | 3.05e-11 | 7.52e-11 |
| 4:3 | radau-eps1e-10 | 2.179490e-3 | 5.11e-15 | 1.08e-14 | 1.29e-13 | 7.06e-12 | 1.45e-11 |
| 4:3 | radau-eps1e-9+tangent | 2.179490e-3 | — | — | — | — | — |
| 4:3 | wh16 | 2.179118e-3 | 9.31e-9 | 2.29e-8 | 5.60e-7 | 3.20e-6 | 1.98e-5 |
| 4:3 | wh32 | 2.179397e-3 | 2.32e-9 | 5.70e-9 | 1.40e-7 | 8.34e-7 | 4.93e-6 |
| 4:3 | wh64 | 2.179467e-3 | 5.81e-10 | 1.43e-9 | 3.49e-8 | 2.08e-7 | 1.23e-6 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.34, p99 1.47, max 1.47 | classes {"regular":2} | a-sensitivity p50 6.7e-1, max 7.8e-1 | pointwise-sensitive 0 | | |
| control | gbs-tol1e-15 | 1.931500e-4 | 7.77e-14 | 2.52e-13 | 6.95e-14 | 1.35e-10 | 2.63e-10 |
| control | radau-eps1e-10 | 1.931500e-4 | 3.60e-15 | 8.88e-15 | 1.02e-15 | 2.71e-12 | 3.27e-12 |
| control | radau-eps1e-9+tangent | 1.931500e-4 | — | — | — | — | — |
| control | wh16 | 1.929992e-4 | 5.72e-8 | 2.77e-7 | 3.04e-7 | 1.38e-4 | 1.77e-3 |
| control | wh32 | 1.931118e-4 | 1.43e-8 | 6.91e-8 | 7.70e-8 | 3.45e-5 | 4.42e-4 |
| control | wh64 | 1.931404e-4 | 3.58e-9 | 1.73e-8 | 1.93e-8 | 8.62e-6 | 1.11e-4 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.00, max 2.00 | classes {"regular":2} | a-sensitivity p50 1.2e0, max 1.3e0 | pointwise-sensitive 0 | | |
| 2:1 | gbs-tol1e-15 | 1.878318e-2 | 5.45e-14 | 5.85e-14 | 2.11e-12 | 1.04e-10 | 2.47e-10 |
| 2:1 | radau-eps1e-10 | 1.878318e-2 | 0.00e0 | 7.05e-15 | 1.89e-13 | 9.02e-12 | 1.83e-11 |
| 2:1 | radau-eps1e-9+tangent | 1.878318e-2 | — | — | — | — | — |
| 2:1 | wh16 | 1.879995e-2 | 1.08e-7 | 2.53e-7 | 2.37e-5 | 8.78e-4 | 2.11e-3 |
| 2:1 | wh32 | 1.878734e-2 | 2.71e-8 | 6.22e-8 | 5.83e-6 | 2.21e-4 | 5.20e-4 |
| 2:1 | wh64 | 1.878422e-2 | 6.79e-9 | 1.55e-8 | 1.45e-6 | 5.53e-5 | 1.30e-4 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.58, p99 1.59, max 1.59 | classes {"regular":2} | a-sensitivity p50 4.6e-1, max 5.0e-1 | pointwise-sensitive 0 | | |
