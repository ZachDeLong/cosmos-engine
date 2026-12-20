# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 6.0 W, idle GPU memory 2340 MiB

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
| 10000 | seek | 2.77 | 3.08 | 11.59 | 18.7 | 45.312 | 13 | 2527 | 27.2 | 0.60 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.78 | 14.47 | 15.29 | 19.4 | 318.957 | 23 | 2527 | 34.4 | 0.11 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.78 | 14.53 | 15.48 | 18.7 | 316.194 | 23 | 2527 | 34.3 | 0.11 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.11 | 10.95 | 26.9 | 45.505 | 16 | 2605 | 34.9 | 0.76 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.78 | 11.66 | 12.27 | 27.1 | 299.985 | 38 | 2609 | 61.0 | 0.20 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.78 | 11.68 | 12.36 | 26.2 | 299.984 | 39 | 2609 | 61.6 | 0.20 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 29.24 | 29.70 | 171.8 | 24.972 | 62 | 2768 | 90.5 | 3.61 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 29.45 | 29.75 | 169.8 | 49.530 | 90 | 2767 | 112.7 | 2.26 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 29.42 | 29.77 | 168.7 | 49.628 | 91 | 2767 | 112.4 | 2.26 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
