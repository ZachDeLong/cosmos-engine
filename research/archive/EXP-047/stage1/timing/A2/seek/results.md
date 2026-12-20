# Release qualification results

Revision `0c67af78f7009dba977cf04d690ac141d72b2d72` · 27 trial files · idle board power 6.0 W, idle GPU memory 2350 MiB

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
| 10000 | seek | 2.77 | 3.07 | 3.27 | 16.2 | 47.802 | 11 | 2538 | 26.8 | 0.56 | FAIL: only 3 of 5 trials |
| 10000 | seek-long | 2.77 | 3.25 | 13.02 | 16.2 | 433.916 | 15 | 2538 | 31.9 | 0.07 | FAIL: only 3 of 5 trials |
| 10000 | seek-cold | 2.77 | 3.26 | 13.05 | 16.4 | 433.911 | 15 | 2538 | 32.1 | 0.07 | FAIL: only 3 of 5 trials |
| 100000 | seek | 2.77 | 3.05 | 3.28 | 18.6 | 46.505 | 15 | 2606 | 33.4 | 0.72 | FAIL: only 3 of 5 trials |
| 100000 | seek-long | 2.77 | 3.09 | 3.29 | 17.0 | 344.984 | 29 | 2606 | 59.0 | 0.17 | FAIL: only 3 of 5 trials |
| 100000 | seek-cold | 2.77 | 3.09 | 3.28 | 17.2 | 344.983 | 29 | 2606 | 60.1 | 0.17 | FAIL: only 3 of 5 trials |
| 1000000 | seek | 2.77 | 11.05 | 11.24 | 163.1 | 24.003 | 63 | 2835 | 94.6 | 3.92 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-long | 2.77 | 11.06 | 11.21 | 155.6 | 45.952 | 93 | 2783 | 119.0 | 2.57 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
| 1000000 | seek-cold | 2.77 | 11.07 | 11.22 | 156.3 | 46.013 | 92 | 2783 | 118.4 | 2.56 | FAIL: trial 1: K2 median seek rate >= 60 periods/s; trial 2: K2 median seek rate >= 60 periods/s; trial 3: K2 median seek rate >= 60 periods/s; only 3 of 5 trials |
