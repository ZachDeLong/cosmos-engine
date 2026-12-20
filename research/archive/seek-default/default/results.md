# Release qualification results

Revision `07b60d0df30f905886e498fb5e299272a7538cf2` · 6 trial files · idle board power 17.3 W, idle GPU memory 2424 MiB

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
| 10000 | seek | 2.79 | 3.20 | 3.34 | 71.7 | 50.007 | 19 | 1549 | 33.2 | 0.66 | FAIL: only 1 of 5 trials |
| 10000 | stress300 | 2.79 | 3.15 | 3.25 | 3.5 | 299.998 | 22 | 1550 | 36.4 | 0.12 | FAIL: only 1 of 5 trials |
| 100000 | seek | 2.80 | 3.10 | 3.26 | 14.4 | 49.508 | 21 | 1618 | 41.9 | 0.84 | FAIL: only 1 of 5 trials |
| 100000 | stress300 | 2.80 | 3.12 | 3.27 | 4.2 | 299.998 | 25 | 1624 | 48.9 | 0.16 | FAIL: only 1 of 5 trials |
| 1000000 | seek | 2.81 | 3.12 | 15.89 | 27.5 | 45.007 | 51 | 1841 | 91.4 | 2.03 | FAIL: only 1 of 5 trials |
| 1000000 | stress300 | 1.83 | 5.24 | 5.57 | 6.6 | 299.997 | 96 | 1785 | 156.4 | 0.52 | FAIL: only 1 of 5 trials |
