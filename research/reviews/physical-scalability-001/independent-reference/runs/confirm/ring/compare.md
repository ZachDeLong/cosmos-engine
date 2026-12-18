# Independent reference comparison (generated)

Primary reference: `radau-eps1e-9+tangent`. Tracers: 304 (3:2: 96, 4:3: 96, control: 64, 2:1: 48). Epochs (base moon periods): [500.0, 1000.37, 2000.0, 4000.61, 8000.0, 8000.29]. Matched output time t = step16 · Δt₁₆.

## Cost

| method | thread s | wall s | steps/inner orbit | evals/step | rejected | extra | thread-h extrapolated to 304 tracers × 8000.29 periods |
|---|---:|---:|---:|---:|---:|---:|---:|
| radau-eps1e-9+tangent | 803.507 | 51.509 | 40.034 | 22.325 | 0 | 0 | 0.223 |
| radau-eps1e-10 | 752.018 | 47.764 | 55.641 | 20.238 | 0 | 0 | 0.209 |
| gbs-tol1e-15 | 956.799 | 61.360 | 24.910 | 52.637 | 352 | 614149538 | 0.266 |
| wh16 | — | 0.748 | — | — | null | null | — |
| wh32 | — | 1.252 | — | — | null | null | — |
| wh64 | — | 2.384 | — | — | null | null | — |
| wh128 | — | 5.018 | — | — | null | null | — |

## t = 500.0 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.792485e-2 | 1.02e-13 | 2.43e-12 | 1.03e-11 | 2.47e-10 | 4.87e-9 |
| 3:2 | radau-eps1e-10 | 1.792485e-2 | 7.28e-15 | 2.62e-14 | 2.45e-13 | 1.45e-11 | 5.83e-11 |
| 3:2 | radau-eps1e-9+tangent | 1.792485e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.792486e-2 | 1.85e-9 | 2.32e-8 | 4.98e-8 | 1.23e-6 | 1.11e-4 |
| 3:2 | wh16 | 1.792538e-2 | 1.18e-7 | 1.51e-6 | 3.21e-6 | 7.84e-5 | 7.17e-3 |
| 3:2 | wh32 | 1.792498e-2 | 2.96e-8 | 3.72e-7 | 7.98e-7 | 1.96e-5 | 1.77e-3 |
| 3:2 | wh64 | 1.792488e-2 | 7.40e-9 | 9.27e-8 | 1.99e-7 | 4.90e-6 | 4.43e-4 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.33, p99 1.53, max 1.53 | classes {"regular":96} | a-sensitivity p50 9.0e-1, max 2.9e0 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref 4.88e-6 = fp (GPU−CPU WH) 4.35e-6 + truncation (CPU WH−ref) 5.30e-7; ref uncertainty 1.13e-12; WH16 rerun − baseline -1.0408340855860843e-17 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 4:3 | gbs-tol1e-15 | 2.660125e-3 | 1.05e-13 | 1.39e-12 | 1.96e-11 | 1.27e-10 | 1.52e-9 |
| 4:3 | radau-eps1e-10 | 2.660125e-3 | 6.05e-15 | 2.85e-14 | 4.35e-13 | 7.80e-12 | 2.93e-11 |
| 4:3 | radau-eps1e-9+tangent | 2.660125e-3 | — | — | — | — | — |
| 4:3 | wh128 | 2.660141e-3 | 2.86e-10 | 4.02e-8 | 3.66e-7 | 3.32e-7 | 3.96e-5 |
| 4:3 | wh16 | 2.661174e-3 | 1.83e-8 | 2.60e-6 | 2.32e-5 | 2.13e-5 | 2.50e-3 |
| 4:3 | wh32 | 2.660384e-3 | 4.57e-9 | 6.45e-7 | 5.85e-6 | 5.31e-6 | 6.31e-4 |
| 4:3 | wh64 | 2.660190e-3 | 1.14e-9 | 1.61e-7 | 1.46e-6 | 1.33e-6 | 1.58e-4 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.43, p99 1.59, max 1.59 | classes {"regular":96} | a-sensitivity p50 7.5e-1, max 1.9e0 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref 3.15e-6 = fp (GPU−CPU WH) 2.10e-6 + truncation (CPU WH−ref) 1.05e-6; ref uncertainty 3.49e-12; WH16 rerun − baseline -9.107298248878237e-18 | attribution: mixed floating-point and truncation | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 2.123945e-4 | 9.82e-14 | 1.07e-12 | 1.35e-12 | 4.22e-10 | 7.33e-9 |
| control | radau-eps1e-10 | 2.123945e-4 | 4.78e-15 | 2.04e-14 | 3.93e-14 | 2.61e-11 | 9.03e-11 |
| control | radau-eps1e-9+tangent | 2.123945e-4 | — | — | — | — | — |
| control | wh128 | 2.123942e-4 | 1.44e-9 | 1.19e-8 | 2.30e-8 | 4.99e-6 | 9.51e-5 |
| control | wh16 | 2.123750e-4 | 9.21e-8 | 7.74e-7 | 1.47e-6 | 3.20e-4 | 6.19e-3 |
| control | wh32 | 2.123896e-4 | 2.30e-8 | 1.91e-7 | 3.67e-7 | 7.99e-5 | 1.53e-3 |
| control | wh64 | 2.123933e-4 | 5.76e-9 | 4.77e-8 | 9.19e-8 | 2.00e-5 | 3.81e-4 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.03, max 2.03 | classes {"regular":64} | a-sensitivity p50 7.5e-1, max 2.0e0 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref -1.08e-7 = fp (GPU−CPU WH) -8.84e-8 + truncation (CPU WH−ref) -1.96e-8; ref uncertainty 3.26e-14; WH16 rerun − baseline 6.342582709040201e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 1.958406e-2 | 4.97e-14 | 3.52e-13 | 2.58e-11 | 2.47e-10 | 2.22e-9 |
| 2:1 | radau-eps1e-10 | 1.958406e-2 | 3.00e-15 | 9.70e-15 | 5.59e-13 | 9.51e-12 | 3.60e-11 |
| 2:1 | radau-eps1e-9+tangent | 1.958406e-2 | — | — | — | — | — |
| 2:1 | wh128 | 1.958406e-2 | 1.13e-9 | 9.98e-9 | 3.63e-7 | 1.84e-6 | 3.24e-5 |
| 2:1 | wh16 | 1.958373e-2 | 7.27e-8 | 6.52e-7 | 2.37e-5 | 1.18e-4 | 2.11e-3 |
| 2:1 | wh32 | 1.958398e-2 | 1.81e-8 | 1.60e-7 | 5.83e-6 | 2.95e-5 | 5.20e-4 |
| 2:1 | wh64 | 1.958404e-2 | 4.52e-9 | 3.99e-8 | 1.45e-6 | 7.37e-6 | 1.30e-4 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.59, p99 1.61, max 1.61 | classes {"regular":48} | a-sensitivity p50 4.1e-1, max 6.6e-1 | pointwise-sensitive 0 | | |

## t = 1000.37 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.619446e-2 | 1.92e-13 | 4.99e-12 | 9.35e-11 | 6.10e-10 | 1.18e-8 |
| 3:2 | radau-eps1e-10 | 1.619446e-2 | 1.03e-14 | 7.51e-14 | 9.32e-13 | 3.27e-11 | 1.33e-10 |
| 3:2 | radau-eps1e-9+tangent | 1.619446e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.619444e-2 | 1.85e-9 | 3.42e-8 | 1.51e-6 | 1.79e-6 | 1.19e-4 |
| 3:2 | wh16 | 1.619304e-2 | 1.19e-7 | 2.23e-6 | 9.79e-5 | 1.14e-4 | 7.72e-3 |
| 3:2 | wh32 | 1.619410e-2 | 2.97e-8 | 5.50e-7 | 2.42e-5 | 2.86e-5 | 1.91e-3 |
| 3:2 | wh64 | 1.619437e-2 | 7.42e-9 | 1.37e-7 | 6.04e-6 | 7.15e-6 | 4.76e-4 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.60, p99 2.11, max 2.11 | classes {"regular":96} | a-sensitivity p50 1.5e0, max 3.0e0 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref -1.10e-4 = fp (GPU−CPU WH) -1.09e-4 + truncation (CPU WH−ref) -1.42e-6; ref uncertainty 1.08e-11; WH16 rerun − baseline -3.469446951953614e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 4:3 | gbs-tol1e-15 | 5.280615e-3 | 3.06e-13 | 4.26e-12 | 6.73e-11 | 4.71e-10 | 5.33e-9 |
| 4:3 | radau-eps1e-10 | 5.280615e-3 | 1.40e-14 | 7.44e-14 | 1.21e-12 | 2.49e-11 | 1.49e-10 |
| 4:3 | radau-eps1e-9+tangent | 5.280615e-3 | — | — | — | — | — |
| 4:3 | wh128 | 5.280653e-3 | 1.24e-9 | 3.72e-8 | 4.76e-7 | 7.31e-7 | 1.03e-4 |
| 4:3 | wh16 | 5.283019e-3 | 7.91e-8 | 2.38e-6 | 3.05e-5 | 4.69e-5 | 6.48e-3 |
| 4:3 | wh32 | 5.281215e-3 | 1.98e-8 | 5.95e-7 | 7.61e-6 | 1.17e-5 | 1.64e-3 |
| 4:3 | wh64 | 5.280765e-3 | 4.95e-9 | 1.49e-7 | 1.90e-6 | 2.92e-6 | 4.10e-4 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.61, p99 1.72, max 1.72 | classes {"regular":96} | a-sensitivity p50 1.4e0, max 4.2e0 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref 1.28e-6 = fp (GPU−CPU WH) -1.12e-6 + truncation (CPU WH−ref) 2.40e-6; ref uncertainty 1.26e-11; WH16 rerun − baseline 3.469446951953614e-18 | attribution: integration-truncation | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 1.912978e-4 | 1.49e-13 | 6.00e-12 | 1.15e-11 | 1.65e-9 | 2.18e-8 |
| control | radau-eps1e-10 | 1.912978e-4 | 8.49e-15 | 3.81e-14 | 2.42e-13 | 7.01e-11 | 2.90e-10 |
| control | radau-eps1e-9+tangent | 1.912978e-4 | — | — | — | — | — |
| control | wh128 | 1.912968e-4 | 1.03e-9 | 1.53e-8 | 1.98e-8 | 9.99e-6 | 1.90e-4 |
| control | wh16 | 1.912299e-4 | 6.57e-8 | 9.77e-7 | 1.29e-6 | 6.40e-4 | 1.24e-2 |
| control | wh32 | 1.912811e-4 | 1.64e-8 | 2.45e-7 | 3.19e-7 | 1.60e-4 | 3.06e-3 |
| control | wh64 | 1.912937e-4 | 4.11e-9 | 6.13e-8 | 7.94e-8 | 4.00e-5 | 7.62e-4 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.03, max 2.03 | classes {"regular":64} | a-sensitivity p50 8.4e-1, max 2.7e0 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref -2.40e-7 = fp (GPU−CPU WH) -1.73e-7 + truncation (CPU WH−ref) -6.79e-8; ref uncertainty 1.88e-13; WH16 rerun − baseline -6.396792817664476e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 2.505506e-2 | 2.72e-13 | 2.28e-12 | 1.02e-11 | 1.98e-9 | 1.74e-8 |
| 2:1 | radau-eps1e-10 | 2.505506e-2 | 7.58e-15 | 3.23e-14 | 3.14e-13 | 6.03e-11 | 2.37e-10 |
| 2:1 | radau-eps1e-9+tangent | 2.505506e-2 | — | — | — | — | — |
| 2:1 | wh128 | 2.505507e-2 | 1.70e-9 | 1.01e-8 | 1.99e-8 | 7.88e-6 | 1.37e-4 |
| 2:1 | wh16 | 2.505528e-2 | 1.07e-7 | 6.57e-7 | 1.27e-6 | 5.04e-4 | 8.92e-3 |
| 2:1 | wh32 | 2.505512e-2 | 2.71e-8 | 1.62e-7 | 3.19e-7 | 1.26e-4 | 2.20e-3 |
| 2:1 | wh64 | 2.505508e-2 | 6.78e-9 | 4.03e-8 | 7.97e-8 | 3.15e-5 | 5.47e-4 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.38, p99 1.46, max 1.46 | classes {"regular":48} | a-sensitivity p50 1.3e0, max 2.2e0 | pointwise-sensitive 0 | | |

## t = 2000.0 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.883045e-2 | 7.34e-13 | 1.51e-11 | 1.42e-10 | 2.51e-9 | 4.24e-8 |
| 3:2 | radau-eps1e-10 | 1.883045e-2 | 3.42e-14 | 1.30e-13 | 1.47e-12 | 1.23e-10 | 4.25e-10 |
| 3:2 | radau-eps1e-9+tangent | 1.883045e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.883054e-2 | 2.29e-9 | 9.86e-8 | 2.26e-6 | 4.82e-6 | 3.63e-4 |
| 3:2 | wh16 | 1.883620e-2 | 1.45e-7 | 6.32e-6 | 1.46e-4 | 3.08e-4 | 2.36e-2 |
| 3:2 | wh32 | 1.883189e-2 | 3.64e-8 | 1.58e-6 | 3.62e-5 | 7.71e-5 | 5.84e-3 |
| 3:2 | wh64 | 1.883081e-2 | 9.13e-9 | 3.94e-7 | 9.05e-6 | 1.93e-5 | 1.45e-3 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.69, p99 2.30, max 2.30 | classes {"regular":96} | a-sensitivity p50 2.9e0, max 6.7e0 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref 1.66e-4 = fp (GPU−CPU WH) 1.60e-4 + truncation (CPU WH−ref) 5.75e-6; ref uncertainty 2.17e-11; WH16 rerun − baseline -3.469446951953614e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 4:3 | gbs-tol1e-15 | 9.360395e-3 | 1.13e-12 | 2.15e-11 | 1.85e-10 | 1.88e-9 | 1.96e-8 |
| 4:3 | radau-eps1e-10 | 9.360395e-3 | 4.79e-14 | 2.57e-13 | 3.38e-12 | 7.49e-11 | 3.72e-10 |
| 4:3 | radau-eps1e-9+tangent | 9.360395e-3 | — | — | — | — | — |
| 4:3 | wh128 | 9.360438e-3 | 3.07e-9 | 6.75e-8 | 1.98e-6 | 2.04e-6 | 1.32e-4 |
| 4:3 | wh16 | 9.363061e-3 | 1.98e-7 | 4.26e-6 | 1.25e-4 | 1.30e-4 | 8.44e-3 |
| 4:3 | wh32 | 9.361077e-3 | 4.96e-8 | 1.08e-6 | 3.16e-5 | 3.25e-5 | 2.11e-3 |
| 4:3 | wh64 | 9.360566e-3 | 1.23e-8 | 2.70e-7 | 7.93e-6 | 8.13e-6 | 5.26e-4 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.74, p99 1.82, max 1.82 | classes {"regular":96} | a-sensitivity p50 3.2e0, max 1.4e1 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref -5.98e-6 = fp (GPU−CPU WH) -8.65e-6 + truncation (CPU WH−ref) 2.67e-6; ref uncertainty 4.46e-11; WH16 rerun − baseline 1.734723475976807e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 1.682361e-4 | 3.43e-13 | 3.75e-12 | 1.58e-11 | 4.97e-9 | 7.08e-8 |
| control | radau-eps1e-10 | 1.682361e-4 | 1.25e-14 | 6.48e-14 | 4.47e-13 | 2.24e-10 | 1.07e-9 |
| control | radau-eps1e-9+tangent | 1.682361e-4 | — | — | — | — | — |
| control | wh128 | 1.682346e-4 | 1.02e-9 | 4.05e-8 | 6.37e-8 | 2.00e-5 | 3.80e-4 |
| control | wh16 | 1.681299e-4 | 6.49e-8 | 2.35e-6 | 4.11e-6 | 1.28e-3 | 2.48e-2 |
| control | wh32 | 1.682106e-4 | 1.63e-8 | 6.33e-7 | 1.02e-6 | 3.20e-4 | 6.11e-3 |
| control | wh64 | 1.682298e-4 | 4.07e-9 | 1.61e-7 | 2.55e-7 | 7.99e-5 | 1.52e-3 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.02, max 2.02 | classes {"regular":64} | a-sensitivity p50 9.5e-1, max 1.4e1 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref -4.87e-7 = fp (GPU−CPU WH) -3.80e-7 + truncation (CPU WH−ref) -1.06e-7; ref uncertainty 4.38e-13; WH16 rerun − baseline -1.0787811616230769e-17 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 1.261623e-2 | 2.12e-13 | 2.52e-12 | 2.05e-10 | 3.22e-9 | 3.43e-8 |
| 2:1 | radau-eps1e-10 | 1.261623e-2 | 7.93e-15 | 3.77e-14 | 2.68e-12 | 1.03e-10 | 4.19e-10 |
| 2:1 | radau-eps1e-9+tangent | 1.261623e-2 | — | — | — | — | — |
| 2:1 | wh128 | 1.261621e-2 | 1.14e-9 | 1.14e-8 | 1.09e-6 | 7.98e-6 | 1.33e-4 |
| 2:1 | wh16 | 1.261532e-2 | 7.32e-8 | 7.39e-7 | 7.13e-5 | 5.10e-4 | 8.67e-3 |
| 2:1 | wh32 | 1.261600e-2 | 1.83e-8 | 1.83e-7 | 1.76e-5 | 1.28e-4 | 2.13e-3 |
| 2:1 | wh64 | 1.261617e-2 | 4.57e-9 | 4.55e-8 | 4.37e-6 | 3.19e-5 | 5.31e-4 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.59, p99 1.69, max 1.69 | classes {"regular":48} | a-sensitivity p50 1.8e0, max 2.7e0 | pointwise-sensitive 0 | | |

## t = 4000.61 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.319239e-2 | 1.72e-12 | 5.25e-11 | 1.08e-9 | 5.66e-9 | 1.49e-7 |
| 3:2 | radau-eps1e-10 | 1.319239e-2 | 8.43e-14 | 3.67e-13 | 8.80e-12 | 2.90e-10 | 1.06e-9 |
| 3:2 | radau-eps1e-9+tangent | 1.319239e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.319208e-2 | 3.07e-9 | 2.80e-7 | 4.58e-6 | 7.54e-6 | 6.91e-4 |
| 3:2 | wh16 | 1.317276e-2 | 1.96e-7 | 1.81e-5 | 3.00e-4 | 4.83e-4 | 4.44e-2 |
| 3:2 | wh32 | 1.318750e-2 | 4.91e-8 | 4.49e-6 | 7.36e-5 | 1.21e-4 | 1.11e-2 |
| 3:2 | wh64 | 1.319117e-2 | 1.23e-8 | 1.12e-6 | 1.83e-5 | 3.02e-5 | 2.76e-3 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.80, p99 2.33, max 2.33 | classes {"regular":96} | a-sensitivity p50 5.5e0, max 2.0e1 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref -1.33e-3 = fp (GPU−CPU WH) -1.31e-3 + truncation (CPU WH−ref) -1.96e-5; ref uncertainty 1.44e-10; WH16 rerun − baseline -8.673617379884035e-18 | attribution: floating-point | A6 formula GPU vs ref: false | | |
| 4:3 | gbs-tol1e-15 | 1.508623e-2 | 3.63e-12 | 9.59e-11 | 6.11e-10 | 7.61e-9 | 8.48e-8 |
| 4:3 | radau-eps1e-10 | 1.508623e-2 | 1.19e-13 | 7.93e-13 | 9.74e-12 | 3.12e-10 | 1.35e-9 |
| 4:3 | radau-eps1e-9+tangent | 1.508623e-2 | — | — | — | — | — |
| 4:3 | wh128 | 1.508625e-2 | 2.89e-9 | 1.39e-7 | 3.87e-6 | 6.47e-6 | 2.23e-4 |
| 4:3 | wh16 | 1.508731e-2 | 1.85e-7 | 9.01e-6 | 2.44e-4 | 4.13e-4 | 1.41e-2 |
| 4:3 | wh32 | 1.508651e-2 | 4.64e-8 | 2.23e-6 | 6.17e-5 | 1.03e-4 | 3.56e-3 |
| 4:3 | wh64 | 1.508630e-2 | 1.16e-8 | 5.55e-7 | 1.55e-5 | 2.58e-5 | 8.92e-4 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.82, p99 1.87, max 1.87 | classes {"regular":96} | a-sensitivity p50 6.6e0, max 1.6e1 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref -6.70e-6 = fp (GPU−CPU WH) -7.79e-6 + truncation (CPU WH−ref) 1.09e-6; ref uncertainty 1.02e-10; WH16 rerun − baseline -3.469446951953614e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 1.890924e-4 | 6.09e-13 | 3.24e-11 | 5.07e-11 | 1.47e-8 | 3.00e-7 |
| control | radau-eps1e-10 | 1.890924e-4 | 1.55e-14 | 9.37e-14 | 2.38e-12 | 5.91e-10 | 2.47e-9 |
| control | radau-eps1e-9+tangent | 1.890924e-4 | — | — | — | — | — |
| control | wh128 | 1.890923e-4 | 1.21e-9 | 1.21e-7 | 1.06e-7 | 4.00e-5 | 7.61e-4 |
| control | wh16 | 1.890898e-4 | 7.28e-8 | 7.69e-6 | 6.92e-6 | 2.56e-3 | 4.95e-2 |
| control | wh32 | 1.890920e-4 | 1.92e-8 | 1.93e-6 | 1.71e-6 | 6.40e-4 | 1.22e-2 |
| control | wh64 | 1.890923e-4 | 4.84e-9 | 4.83e-7 | 4.26e-7 | 1.60e-4 | 3.05e-3 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.02, max 2.02 | classes {"regular":64} | a-sensitivity p50 9.5e-1, max 1.8e1 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref -5.07e-7 = fp (GPU−CPU WH) -5.05e-7 + truncation (CPU WH−ref) -2.56e-9; ref uncertainty 1.30e-12; WH16 rerun − baseline 1.702197410802242e-17 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 2.372957e-2 | 1.24e-12 | 2.27e-11 | 5.30e-10 | 1.23e-8 | 1.85e-7 |
| 2:1 | radau-eps1e-10 | 2.372957e-2 | 5.47e-14 | 1.94e-13 | 5.38e-12 | 5.43e-10 | 1.91e-9 |
| 2:1 | radau-eps1e-9+tangent | 2.372957e-2 | — | — | — | — | — |
| 2:1 | wh128 | 2.372957e-2 | 4.00e-9 | 6.42e-8 | 1.93e-6 | 2.66e-5 | 3.95e-4 |
| 2:1 | wh16 | 2.372939e-2 | 2.56e-7 | 4.20e-6 | 1.26e-4 | 1.67e-3 | 2.58e-2 |
| 2:1 | wh32 | 2.372953e-2 | 6.41e-8 | 1.03e-6 | 3.10e-5 | 4.24e-4 | 6.35e-3 |
| 2:1 | wh64 | 2.372956e-2 | 1.60e-8 | 2.57e-7 | 7.72e-6 | 1.06e-4 | 1.58e-3 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.71, p99 1.79, max 1.79 | classes {"regular":48} | a-sensitivity p50 6.3e0, max 1.0e1 | pointwise-sensitive 0 | | |

## t = 8000.0 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.778731e-2 | 5.57e-12 | 1.64e-10 | 2.35e-9 | 2.05e-8 | 8.88e-7 |
| 3:2 | radau-eps1e-10 | 1.778731e-2 | 2.43e-13 | 1.63e-12 | 1.96e-11 | 9.71e-10 | 5.58e-9 |
| 3:2 | radau-eps1e-9+tangent | 1.778731e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.778724e-2 | 6.14e-9 | 5.01e-7 | 7.90e-6 | 1.91e-5 | 1.62e-3 |
| 3:2 | wh16 | 1.778284e-2 | 3.93e-7 | 3.22e-5 | 5.00e-4 | 1.22e-3 | 1.06e-1 |
| 3:2 | wh32 | 1.778625e-2 | 9.84e-8 | 8.03e-6 | 1.26e-4 | 3.05e-4 | 2.60e-2 |
| 3:2 | wh64 | 1.778705e-2 | 2.46e-8 | 2.01e-6 | 3.16e-5 | 7.62e-5 | 6.48e-3 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.84, p99 2.21, max 2.21 | classes {"regular":96} | a-sensitivity p50 1.1e1, max 3.6e1 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref -1.02e-3 = fp (GPU−CPU WH) -1.02e-3 + truncation (CPU WH−ref) -4.47e-6; ref uncertainty 6.90e-11; WH16 rerun − baseline 1.3877787807814457e-17 | attribution: floating-point | A6 formula GPU vs ref: false | | |
| 4:3 | gbs-tol1e-15 | 1.142436e-2 | 1.86e-11 | 2.35e-10 | 2.58e-9 | 4.59e-8 | 3.37e-7 |
| 4:3 | radau-eps1e-10 | 1.142436e-2 | 3.35e-13 | 3.61e-12 | 5.95e-11 | 1.15e-9 | 9.79e-9 |
| 4:3 | radau-eps1e-9+tangent | 1.142436e-2 | — | — | — | — | — |
| 4:3 | wh128 | 1.142430e-2 | 5.73e-9 | 3.47e-7 | 7.34e-6 | 6.41e-6 | 5.23e-4 |
| 4:3 | wh16 | 1.142060e-2 | 3.80e-7 | 2.24e-5 | 4.61e-4 | 4.12e-4 | 3.34e-2 |
| 4:3 | wh32 | 1.142349e-2 | 9.18e-8 | 5.57e-6 | 1.17e-4 | 1.02e-4 | 8.36e-3 |
| 4:3 | wh64 | 1.142414e-2 | 2.29e-8 | 1.39e-6 | 2.93e-5 | 2.56e-5 | 2.09e-3 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.85, p99 1.89, max 1.89 | classes {"regular":96} | a-sensitivity p50 9.9e0, max 6.0e1 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref 1.19e-4 = fp (GPU−CPU WH) 1.22e-4 + truncation (CPU WH−ref) -3.76e-6; ref uncertainty 3.79e-10; WH16 rerun − baseline 1.734723475976807e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 2.039430e-4 | 9.63e-13 | 5.74e-11 | 2.10e-10 | 4.23e-8 | 1.15e-6 |
| control | radau-eps1e-10 | 2.039430e-4 | 2.83e-14 | 2.46e-12 | 2.83e-12 | 1.74e-9 | 8.35e-9 |
| control | radau-eps1e-9+tangent | 2.039430e-4 | — | — | — | — | — |
| control | wh128 | 2.039398e-4 | 1.49e-9 | 6.74e-8 | 2.31e-7 | 7.99e-5 | 1.52e-3 |
| control | wh16 | 2.037145e-4 | 9.52e-8 | 4.30e-6 | 1.46e-5 | 5.12e-3 | 9.90e-2 |
| control | wh32 | 2.038900e-4 | 2.39e-8 | 1.08e-6 | 3.68e-6 | 1.28e-3 | 2.44e-2 |
| control | wh64 | 2.039300e-4 | 5.98e-9 | 2.70e-7 | 9.22e-7 | 3.20e-4 | 6.09e-3 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.01, max 2.01 | classes {"regular":64} | a-sensitivity p50 1.2e0, max 1.3e1 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref 3.50e-6 = fp (GPU−CPU WH) 3.73e-6 + truncation (CPU WH−ref) -2.29e-7; ref uncertainty 2.47e-12; WH16 rerun − baseline -3.469446951953614e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 1.616575e-2 | 5.18e-12 | 1.09e-10 | 2.47e-9 | 3.59e-8 | 5.73e-7 |
| 2:1 | radau-eps1e-10 | 1.616575e-2 | 1.88e-13 | 6.70e-13 | 1.81e-11 | 1.49e-9 | 4.66e-9 |
| 2:1 | radau-eps1e-9+tangent | 1.616575e-2 | — | — | — | — | — |
| 2:1 | wh128 | 1.616586e-2 | 7.98e-9 | 1.34e-7 | 2.46e-6 | 3.89e-5 | 9.70e-4 |
| 2:1 | wh16 | 1.617280e-2 | 5.20e-7 | 8.84e-6 | 1.63e-4 | 2.48e-3 | 6.31e-2 |
| 2:1 | wh32 | 1.616752e-2 | 1.28e-7 | 2.16e-6 | 3.97e-5 | 6.21e-4 | 1.56e-2 |
| 2:1 | wh64 | 1.616619e-2 | 3.20e-8 | 5.38e-7 | 9.85e-6 | 1.55e-4 | 3.88e-3 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.75, p99 1.82, max 1.82 | classes {"regular":48} | a-sensitivity p50 1.3e1, max 2.7e1 | pointwise-sensitive 0 | | |

## t = 8000.29 moon periods

| band | run | mean e | p50 \|Δa\|/a vs primary | p99 \|Δa\|/a | p99 \|Δe\| | p50 \|Δλ\| rad | p99 \|Δλ\| rad |
|---|---|---:|---:|---:|---:|---:|---:|
| 3:2 | gbs-tol1e-15 | 1.778746e-2 | 4.81e-12 | 1.71e-10 | 2.44e-9 | 2.05e-8 | 8.88e-7 |
| 3:2 | radau-eps1e-10 | 1.778746e-2 | 2.37e-13 | 1.68e-12 | 1.93e-11 | 9.68e-10 | 5.58e-9 |
| 3:2 | radau-eps1e-9+tangent | 1.778746e-2 | — | — | — | — | — |
| 3:2 | wh128 | 1.778740e-2 | 5.17e-9 | 4.81e-7 | 7.90e-6 | 1.91e-5 | 1.62e-3 |
| 3:2 | wh16 | 1.778290e-2 | 3.34e-7 | 3.10e-5 | 4.99e-4 | 1.22e-3 | 1.06e-1 |
| 3:2 | wh32 | 1.778638e-2 | 8.26e-8 | 7.72e-6 | 1.26e-4 | 3.05e-4 | 2.60e-2 |
| 3:2 | wh64 | 1.778719e-2 | 2.06e-8 | 1.93e-6 | 3.16e-5 | 7.61e-5 | 6.47e-3 |
| 3:2 | MEGNO ⟨Y⟩ (primary) | p50 1.84, p99 2.21, max 2.21 | classes {"regular":96} | a-sensitivity p50 9.5e0, max 3.0e1 | pointwise-sensitive 0 | | |
| 3:2 | decomposition | GPU−ref -1.04e-3 = fp (GPU−CPU WH) -1.03e-3 + truncation (CPU WH−ref) -4.56e-6; ref uncertainty 6.76e-11; WH16 rerun − baseline -6.938893903907228e-18 | attribution: floating-point | A6 formula GPU vs ref: false | | |
| 4:3 | gbs-tol1e-15 | 1.141168e-2 | 1.72e-11 | 3.05e-10 | 2.57e-9 | 4.58e-8 | 3.37e-7 |
| 4:3 | radau-eps1e-10 | 1.141168e-2 | 3.80e-13 | 3.83e-12 | 5.95e-11 | 1.15e-9 | 9.78e-9 |
| 4:3 | radau-eps1e-9+tangent | 1.141168e-2 | — | — | — | — | — |
| 4:3 | wh128 | 1.141163e-2 | 5.38e-9 | 3.97e-7 | 7.36e-6 | 6.38e-6 | 5.21e-4 |
| 4:3 | wh16 | 1.140775e-2 | 3.37e-7 | 2.54e-5 | 4.62e-4 | 4.11e-4 | 3.33e-2 |
| 4:3 | wh32 | 1.141077e-2 | 8.61e-8 | 6.35e-6 | 1.17e-4 | 1.02e-4 | 8.34e-3 |
| 4:3 | wh64 | 1.141146e-2 | 2.15e-8 | 1.59e-6 | 2.94e-5 | 2.55e-5 | 2.09e-3 |
| 4:3 | MEGNO ⟨Y⟩ (primary) | p50 1.85, p99 1.89, max 1.89 | classes {"regular":96} | a-sensitivity p50 8.6e0, max 2.9e1 | pointwise-sensitive 0 | | |
| 4:3 | decomposition | GPU−ref 1.19e-4 = fp (GPU−CPU WH) 1.23e-4 + truncation (CPU WH−ref) -3.94e-6; ref uncertainty 3.85e-10; WH16 rerun − baseline -3.469446951953614e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| control | gbs-tol1e-15 | 2.040054e-4 | 8.28e-13 | 6.94e-11 | 2.13e-10 | 4.23e-8 | 1.15e-6 |
| control | radau-eps1e-10 | 2.040054e-4 | 2.45e-14 | 9.95e-13 | 4.66e-12 | 1.74e-9 | 8.35e-9 |
| control | radau-eps1e-9+tangent | 2.040054e-4 | — | — | — | — | — |
| control | wh128 | 2.039983e-4 | 1.11e-9 | 1.16e-7 | 2.35e-7 | 7.99e-5 | 1.52e-3 |
| control | wh16 | 2.036107e-4 | 7.10e-8 | 7.23e-6 | 1.52e-5 | 5.12e-3 | 9.90e-2 |
| control | wh32 | 2.038961e-4 | 1.78e-8 | 1.86e-6 | 3.75e-6 | 1.28e-3 | 2.44e-2 |
| control | wh64 | 2.039772e-4 | 4.45e-9 | 4.66e-7 | 9.39e-7 | 3.20e-4 | 6.09e-3 |
| control | MEGNO ⟨Y⟩ (primary) | p50 2.00, p99 2.01, max 2.01 | classes {"regular":64} | a-sensitivity p50 1.2e0, max 2.0e1 | pointwise-sensitive 0 | | |
| control | decomposition | GPU−ref 4.69e-6 = fp (GPU−CPU WH) 5.09e-6 + truncation (CPU WH−ref) -3.95e-7; ref uncertainty 9.00e-12; WH16 rerun − baseline -2.303929616531697e-18 | attribution: floating-point | A6 formula GPU vs ref: true | | |
| 2:1 | gbs-tol1e-15 | 1.619272e-2 | 5.34e-12 | 1.04e-10 | 2.45e-9 | 3.59e-8 | 5.73e-7 |
| 2:1 | radau-eps1e-10 | 1.619272e-2 | 1.95e-13 | 5.98e-13 | 1.79e-11 | 1.50e-9 | 4.67e-9 |
| 2:1 | radau-eps1e-9+tangent | 1.619272e-2 | — | — | — | — | — |
| 2:1 | wh128 | 1.619283e-2 | 6.51e-9 | 8.87e-8 | 2.49e-6 | 3.89e-5 | 9.70e-4 |
| 2:1 | wh16 | 1.619974e-2 | 4.17e-7 | 5.73e-6 | 1.65e-4 | 2.49e-3 | 6.31e-2 |
| 2:1 | wh32 | 1.619448e-2 | 1.04e-7 | 1.42e-6 | 4.02e-5 | 6.22e-4 | 1.56e-2 |
| 2:1 | wh64 | 1.619316e-2 | 2.60e-8 | 3.55e-7 | 9.99e-6 | 1.55e-4 | 3.88e-3 |
| 2:1 | MEGNO ⟨Y⟩ (primary) | p50 1.75, p99 1.82, max 1.82 | classes {"regular":48} | a-sensitivity p50 1.4e1, max 2.1e1 | pointwise-sensitive 0 | | |

A6 formulas against the independent reference at t = 500.0 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":2.981294399559969e-6,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.2622368060327395e-12,"per_tracer_da_rel_p99_pointwise_suitable_only":1.2622368060327395e-12,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.591155805402548e-14,"per_tracer_da_rel_p99_pointwise_suitable_only":2.591155805402548e-14,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.3151001432825905e-8,"per_tracer_da_rel_p99_pointwise_suitable_only":2.3151001432825905e-8,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.5090816312148076e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":1.5090816312148076e-6,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":3.7199141270873245e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":3.7199141270873245e-7,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":9.268185374019716e-8,"per_tracer_da_rel_p99_pointwise_suitable_only":9.268185374019716e-8,"per_tracer_pass":true}}

A6 formulas against the independent reference at t = 1000.37 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":6.482640618318346e-6,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":4.258545266799226e-12,"per_tracer_da_rel_p99_pointwise_suitable_only":4.258545266799226e-12,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":6.954373663326456e-14,"per_tracer_da_rel_p99_pointwise_suitable_only":6.954373663326456e-14,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":3.419417717552991e-8,"per_tracer_da_rel_p99_pointwise_suitable_only":3.419417717552991e-8,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.2246109447277772e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":2.2246109447277772e-6,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":5.497084469722824e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":5.497084469722824e-7,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.3690591010813433e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":1.3690591010813433e-7,"per_tracer_pass":true}}

A6 formulas against the independent reference at t = 2000.0 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":0.00002548178980827528,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.5065152380732307e-11,"per_tracer_da_rel_p99_pointwise_suitable_only":1.5065152380732307e-11,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.9158758453124148e-13,"per_tracer_da_rel_p99_pointwise_suitable_only":1.9158758453124148e-13,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":6.753162120156009e-8,"per_tracer_da_rel_p99_pointwise_suitable_only":6.753162120156009e-8,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":4.263459678567864e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":4.263459678567864e-6,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.0772015557204628e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":1.0772015557204628e-6,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.699682680680543e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":2.699682680680543e-7,"per_tracer_pass":true}}

A6 formulas against the independent reference at t = 4000.61 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":0.000082053074089122,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":5.2486907161294735e-11,"per_tracer_da_rel_p99_pointwise_suitable_only":5.2486907161294735e-11,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":7.039967796176744e-13,"per_tracer_da_rel_p99_pointwise_suitable_only":7.039967796176744e-13,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.3858521696992407e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":1.3858521696992407e-7,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":9.014601494562183e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":9.014601494562183e-6,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.22595813316198e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":2.22595813316198e-6,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":5.547605633068128e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":5.547605633068128e-7,"per_tracer_pass":true}}

A6 formulas against the independent reference at t = 8000.0 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":0.0003738474443767605,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.9553988000713333e-10,"per_tracer_da_rel_p99_pointwise_suitable_only":1.9553988000713333e-10,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":3.0825616994776632e-12,"per_tracer_da_rel_p99_pointwise_suitable_only":3.0825616994776632e-12,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":3.4721296035880775e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":3.4721296035880775e-7,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":0.0000224023164999751,"per_tracer_da_rel_p99_pointwise_suitable_only":0.0000224023164999751,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":5.568534186759497e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":5.568534186759497e-6,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.3896206155171906e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":1.3896206155171906e-6,"per_tracer_pass":true}}

A6 formulas against the independent reference at t = 8000.29 (reported only): {"baseline_gpu_vs_cpuwh_da_rel_p99":0.0004047263507106138,"gbs-tol1e-15":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.9566775003519327e-10,"per_tracer_da_rel_p99_pointwise_suitable_only":1.9566775003519327e-10,"per_tracer_pass":true},"radau-eps1e-10":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":2.5208418310622797e-12,"per_tracer_da_rel_p99_pointwise_suitable_only":2.5208418310622797e-12,"per_tracer_pass":true},"wh128":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":3.9665835243959095e-7,"per_tracer_da_rel_p99_pointwise_suitable_only":3.9665835243959095e-7,"per_tracer_pass":true},"wh16":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":0.000025436918914989065,"per_tracer_da_rel_p99_pointwise_suitable_only":0.000025436918914989065,"per_tracer_pass":true},"wh32":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":6.351931457501852e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":6.351931457501852e-6,"per_tracer_pass":true},"wh64":{"band_means_pass":true,"n_suitable":256,"per_tracer_da_rel_p99":1.5870288014236844e-6,"per_tracer_da_rel_p99_pointwise_suitable_only":1.5870288014236844e-6,"per_tracer_pass":true}}
