# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 6.2 W, idle GPU memory 2332 MiB

## Scorecard

| Tracers | Accuracy (EXP-044) | Normal interactive | Seek | Stress | Limited release | Full release |
|---|---|---|---|---|---|---|
| 10000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |
| 100000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |
| 1000000 | not run | FAIL | FAIL | FAIL | FAIL | FAIL |

Largest full-release configuration: none. Largest limited (interactive) release: none.

## Workloads (five 30 s trials each)

| Tracers | Workload | p50 (median) | p95 (worst) | p99 (worst) | max (worst) | periods/s (min) | GPU util | GPU mem MiB | power W | J/period | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 10000 | seek | 2.77 | 3.06 | 3.24 | 6.2 | 49.794 | 11 | 2516 | 26.0 | 0.52 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.77 | 3.08 | 3.61 | 9.9 | 479.977 | 13 | 2520 | 27.7 | 0.06 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.77 | 3.08 | 3.61 | 9.8 | 479.975 | 13 | 2520 | 27.6 | 0.06 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.23 | 4.76 | 30.5 | 48.006 | 14 | 2588 | 30.4 | 0.63 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.77 | 4.16 | 20.13 | 29.3 | 434.976 | 19 | 2586 | 44.7 | 0.10 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.77 | 4.33 | 20.09 | 33.7 | 434.979 | 20 | 2586 | 45.1 | 0.10 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 3.18 | 24.92 | 180.6 | 39.801 | 39 | 2813 | 75.9 | 1.90 | FAIL: only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 27.99 | 31.32 | 188.3 | 209.994 | 66 | 2817 | 110.8 | 0.49 | FAIL: only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 27.12 | 27.94 | 180.1 | 214.996 | 68 | 2810 | 114.5 | 0.50 | FAIL: only 3 of 5 trials |
