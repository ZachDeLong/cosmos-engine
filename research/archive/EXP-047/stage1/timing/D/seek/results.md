# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 6.0 W, idle GPU memory 2332 MiB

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
| 10000 | seek | 2.77 | 3.06 | 3.29 | 46.7 | 45.312 | 13 | 2520 | 26.9 | 0.59 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-long | 2.77 | 3.28 | 40.14 | 43.4 | 318.919 | 23 | 2520 | 34.0 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 10000 | seek-cold | 2.77 | 3.27 | 39.75 | 44.1 | 318.921 | 23 | 2520 | 34.0 | 0.11 | FAIL: trial 1: K1 seek-frame p95 <= 33.3 ms; trial 2: K1 seek-frame p95 <= 33.3 ms; trial 3: K1 seek-frame p95 <= 33.3 ms; only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.23 | 4.94 | 20.3 | 45.505 | 16 | 2594 | 34.1 | 0.75 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.80 | 4.99 | 5.48 | 20.3 | 284.986 | 37 | 2594 | 56.6 | 0.20 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.80 | 4.95 | 5.48 | 20.2 | 284.986 | 37 | 2594 | 57.1 | 0.20 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 9.13 | 9.33 | 162.6 | 24.595 | 60 | 2696 | 92.1 | 3.73 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 9.10 | 9.25 | 159.4 | 51.181 | 90 | 2753 | 119.3 | 2.32 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 9.20 | 9.33 | 160.1 | 51.205 | 90 | 2753 | 117.7 | 2.40 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
