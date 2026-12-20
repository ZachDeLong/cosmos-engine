# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 17.2 W, idle GPU memory 1821 MiB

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
| 10000 | seek | 2.78 | 3.23 | 3.35 | 24.8 | 4.979 | 20 | 2037 | 38.1 | 7.63 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.78 | 3.24 | 3.36 | 34.8 | 8.642 | 20 | 2101 | 38.2 | 4.42 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.79 | 3.35 | 40.22 | 45.2 | 309.446 | 28 | 2101 | 44.5 | 0.14 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.78 | 3.24 | 3.46 | 8.7 | 9.411 | 21 | 2109 | 43.8 | 4.65 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.78 | 3.24 | 3.41 | 10.4 | 6.198 | 21 | 2493 | 43.9 | 7.08 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.94 | 5.96 | 6.65 | 10.6 | 279.147 | 45 | 2495 | 72.4 | 0.26 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.78 | 5.39 | 12.71 | 18.8 | 8.932 | 55 | 2776 | 92.5 | 10.34 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.79 | 12.76 | 12.97 | 15.4 | 26.652 | 77 | 2848 | 106.9 | 3.95 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.81 | 12.78 | 12.98 | 14.9 | 39.760 | 92 | 2848 | 116.1 | 2.90 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
