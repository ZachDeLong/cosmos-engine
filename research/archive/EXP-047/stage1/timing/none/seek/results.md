# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 5.4 W, idle GPU memory 2385 MiB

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
| 10000 | seek | 2.77 | 3.06 | 3.28 | 43.0 | 45.312 | 13 | 2538 | 26.8 | 0.59 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-long | 2.77 | 3.26 | 39.46 | 44.5 | 318.921 | 23 | 2538 | 34.0 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-cold | 2.77 | 3.28 | 39.34 | 44.1 | 318.922 | 23 | 2538 | 34.1 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.23 | 4.98 | 22.3 | 45.505 | 16 | 2612 | 34.4 | 0.76 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.80 | 4.95 | 5.45 | 20.0 | 284.986 | 38 | 2612 | 60.0 | 0.21 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.80 | 4.92 | 5.47 | 19.7 | 284.982 | 38 | 2612 | 60.2 | 0.21 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 11.14 | 11.37 | 171.6 | 23.020 | 62 | 2837 | 91.7 | 3.97 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 11.11 | 11.26 | 166.8 | 44.768 | 92 | 2815 | 116.6 | 2.59 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 11.13 | 11.25 | 168.1 | 44.613 | 91 | 2846 | 115.6 | 2.56 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
