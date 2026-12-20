# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 6.2 W, idle GPU memory 2340 MiB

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
| 10000 | seek | 2.77 | 3.05 | 3.26 | 41.3 | 45.312 | 13 | 2527 | 27.1 | 0.60 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-long | 2.77 | 3.27 | 39.16 | 41.9 | 318.921 | 23 | 2527 | 34.2 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-cold | 2.77 | 3.26 | 39.10 | 42.4 | 318.922 | 23 | 2527 | 34.2 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.22 | 4.86 | 6.5 | 45.505 | 16 | 2601 | 35.1 | 0.77 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.80 | 4.91 | 5.33 | 6.7 | 284.984 | 38 | 2601 | 59.4 | 0.21 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.80 | 4.97 | 5.42 | 6.6 | 284.986 | 38 | 2599 | 60.5 | 0.21 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 11.16 | 11.34 | 12.3 | 24.789 | 68 | 2816 | 99.0 | 3.98 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 11.13 | 11.27 | 12.0 | 45.299 | 92 | 2825 | 117.5 | 2.58 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 11.16 | 11.30 | 12.5 | 45.164 | 92 | 2825 | 117.4 | 2.59 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
