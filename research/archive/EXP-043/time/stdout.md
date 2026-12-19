# EXP-043 · Stage 1 cost (generated)

Run on 4fba29bec8869b7515f34534a92fc6f2718e05ea (557 s). Workloads select **attempted** steps (rejected DG-R1 work included).

**T2 · too expensive: for both DG variants, K1 or K2 fails at every surviving R: not triggered**

| R | Candidate | attempted steps | K1 p95 (ms, ≤ 16.7) | K1 median / p99 | K2 (µs, ≤ 16,700) | busiest step (k, n) |
|---:|---|---:|---:|---|---:|---|
| 0.05 | D | 64038 | 3.34 | 3.01 / 3.90 | 155 | (315, 3158) |
| 0.05 | DG-R1 | 64770 | 71.71 | 66.79 / 72.51 | 38135 | (315, 3161) |
| 0.05 | DG-R2 | 64103 | 71.94 | 66.35 / 72.28 | 38049 | (315, 3158) |
| 0.2 | D | 60415 | 3.41 | 2.67 / 3.80 | 69 | (315, 3158) |
| 0.2 | DG-R1 | 61124 | 47.53 | 42.98 / 47.82 | 34277 | (315, 3161) |
| 0.2 | DG-R2 | 60480 | 46.28 | 42.28 / 46.63 | 34180 | (315, 3158) |
| 0.5 | D | 58747 | 3.01 | 2.85 / 3.34 | 54 | (315, 3158) |
| 0.5 | DG-R1 | 59453 | 12.09 | 11.30 / 13.00 | 37943 | (315, 3161) |
| 0.5 | DG-R2 | 58812 | 12.20 | 11.22 / 13.02 | 37978 | (315, 3158) |
| 1 | D | 55794 | 3.17 | 2.81 / 3.89 | 50 | (313, 3140) |
| 1 | DG-R1 | 56475 | 5.39 | 4.83 / 5.77 | 737 | (313, 3143) |
| 1 | DG-R2 | 55858 | 5.06 | 4.75 / 5.86 | 733 | (313, 3141) |

## P1 (single thread, median of 5 per step)

| R | Candidate | Class | steps | median µs | max µs |
|---:|---|---|---:|---:|---:|
| 0.05 | D | 0.2–1 r_H | 6963 | 3.4 | 83 |
| 0.05 | D | 1–5 r_H | 41745 | 3.4 | 32 |
| 0.05 | D | < 0.2 r_H | 7631 | 3.5 | 155 |
| 0.05 | D | no event | 7699 | 3.4 | 100 |
| 0.05 | DG-R1 | 0.2–1 r_H | 6994 | 3.5 | 2875 |
| 0.05 | DG-R1 | 1–5 r_H | 42338 | 3.1 | 84 |
| 0.05 | DG-R1 | < 0.2 r_H | 7699 | 4.1 | 38135 |
| 0.05 | DG-R1 | no event | 7739 | 3.3 | 38113 |
| 0.05 | DG-R1 | rejected attempts | 732 | 3.0 | 37 |
| 0.05 | DG-R2 | 0.2–1 r_H | 6964 | 3.3 | 2890 |
| 0.05 | DG-R2 | 1–5 r_H | 41800 | 2.9 | 89 |
| 0.05 | DG-R2 | < 0.2 r_H | 7636 | 4.2 | 38014 |
| 0.05 | DG-R2 | no event | 7703 | 3.2 | 38049 |
| 0.2 | D | 0.2–1 r_H | 8071 | 3.5 | 68 |
| 0.2 | D | 1–5 r_H | 41745 | 3.4 | 50 |
| 0.2 | D | HD deep | 112 | 4.1 | 52 |
| 0.2 | D | no event | 10487 | 3.4 | 69 |
| 0.2 | DG-R1 | 0.2–1 r_H | 8102 | 4.1 | 472 |
| 0.2 | DG-R1 | 1–5 r_H | 42338 | 3.1 | 89 |
| 0.2 | DG-R1 | HD deep | 112 | 18243.7 | 34277 |
| 0.2 | DG-R1 | no event | 10572 | 3.3 | 17356 |
| 0.2 | DG-R1 | rejected attempts | 709 | 3.0 | 37 |
| 0.2 | DG-R2 | 0.2–1 r_H | 8072 | 4.0 | 474 |
| 0.2 | DG-R2 | 1–5 r_H | 41800 | 3.0 | 82 |
| 0.2 | DG-R2 | HD deep | 112 | 18322.1 | 34180 |
| 0.2 | DG-R2 | no event | 10496 | 3.2 | 17319 |
| 0.5 | D | 0.2–1 r_H | 4543 | 3.8 | 41 |
| 0.5 | D | 1–5 r_H | 42107 | 3.4 | 52 |
| 0.5 | D | HD deep | 148 | 4.2 | 47 |
| 0.5 | D | no event | 11949 | 3.4 | 54 |
| 0.5 | DG-R1 | 0.2–1 r_H | 4570 | 6.1 | 153 |
| 0.5 | DG-R1 | 1–5 r_H | 42700 | 3.1 | 131 |
| 0.5 | DG-R1 | HD deep | 148 | 45.2 | 37943 |
| 0.5 | DG-R1 | no event | 12035 | 3.3 | 1518 |
| 0.5 | DG-R1 | rejected attempts | 706 | 3.0 | 36 |
| 0.5 | DG-R2 | 0.2–1 r_H | 4544 | 6.4 | 127 |
| 0.5 | DG-R2 | 1–5 r_H | 42162 | 3.0 | 145 |
| 0.5 | DG-R2 | HD deep | 148 | 45.1 | 37978 |
| 0.5 | DG-R2 | no event | 11958 | 3.2 | 1517 |
| 1 | D | 1–5 r_H | 42743 | 3.4 | 33 |
| 1 | D | HD deep | 103 | 4.7 | 39 |
| 1 | D | no event | 12948 | 3.4 | 50 |
| 1 | DG-R1 | 1–5 r_H | 43338 | 3.1 | 127 |
| 1 | DG-R1 | HD deep | 104 | 9.4 | 737 |
| 1 | DG-R1 | no event | 13033 | 3.3 | 145 |
| 1 | DG-R1 | rejected attempts | 681 | 3.1 | 36 |
| 1 | DG-R2 | 1–5 r_H | 42798 | 3.0 | 90 |
| 1 | DG-R2 | HD deep | 103 | 9.3 | 733 |
| 1 | DG-R2 | no event | 12957 | 3.1 | 132 |

## P2

| R | Candidate | k | threads | ms | statistic |
|---:|---|---:|---:|---:|---|
| 0.05 | D | 1 | 1 | 0.023 | median of 30 |
| 0.05 | D | 1 | 16 | 0.186 | median of 30 |
| 0.05 | D | 16 | 1 | 0.103 | median of 30 |
| 0.05 | D | 16 | 16 | 0.210 | median of 30 |
| 0.05 | D | 256 | 1 | 1.666 | median of 30 |
| 0.05 | D | 256 | 16 | 0.418 | median of 30 |
| 0.05 | D | 4096 | 1 | 25.112 | median of 30 |
| 0.05 | D | 4096 | 16 | 3.339 | p95 of 200 (K1) |
| 0.05 | D | 16384 | 1 | 101.431 | median of 30 |
| 0.05 | D | 16384 | 16 | 12.679 | median of 30 |
| 0.05 | DG-R1 | 1 | 1 | 0.005 | median of 30 |
| 0.05 | DG-R1 | 1 | 16 | 0.138 | median of 30 |
| 0.05 | DG-R1 | 16 | 1 | 1.164 | median of 30 |
| 0.05 | DG-R1 | 16 | 16 | 1.239 | median of 30 |
| 0.05 | DG-R1 | 256 | 1 | 35.435 | median of 30 |
| 0.05 | DG-R1 | 256 | 16 | 20.689 | median of 30 |
| 0.05 | DG-R1 | 4096 | 1 | 338.591 | median of 30 |
| 0.05 | DG-R1 | 4096 | 16 | 71.711 | p95 of 200 (K1) |
| 0.05 | DG-R1 | 16384 | 1 | 1298.197 | median of 30 |
| 0.05 | DG-R1 | 16384 | 16 | 188.972 | median of 30 |
| 0.05 | DG-R2 | 1 | 1 | 0.005 | median of 30 |
| 0.05 | DG-R2 | 1 | 16 | 0.162 | median of 30 |
| 0.05 | DG-R2 | 16 | 1 | 1.154 | median of 30 |
| 0.05 | DG-R2 | 16 | 16 | 1.240 | median of 30 |
| 0.05 | DG-R2 | 256 | 1 | 35.528 | median of 30 |
| 0.05 | DG-R2 | 256 | 16 | 20.415 | median of 30 |
| 0.05 | DG-R2 | 4096 | 1 | 338.119 | median of 30 |
| 0.05 | DG-R2 | 4096 | 16 | 71.937 | p95 of 200 (K1) |
| 0.05 | DG-R2 | 16384 | 1 | 1299.865 | median of 30 |
| 0.05 | DG-R2 | 16384 | 16 | 184.357 | median of 30 |
| 0.2 | D | 1 | 1 | 0.014 | median of 30 |
| 0.2 | D | 1 | 16 | 0.184 | median of 30 |
| 0.2 | D | 16 | 1 | 0.079 | median of 30 |
| 0.2 | D | 16 | 16 | 0.197 | median of 30 |
| 0.2 | D | 256 | 1 | 1.389 | median of 30 |
| 0.2 | D | 256 | 16 | 0.333 | median of 30 |
| 0.2 | D | 4096 | 1 | 21.831 | median of 30 |
| 0.2 | D | 4096 | 16 | 3.408 | p95 of 200 (K1) |
| 0.2 | D | 16384 | 1 | 87.293 | median of 30 |
| 0.2 | D | 16384 | 16 | 11.989 | median of 30 |
| 0.2 | DG-R1 | 1 | 1 | 0.013 | median of 30 |
| 0.2 | DG-R1 | 1 | 16 | 0.186 | median of 30 |
| 0.2 | DG-R1 | 16 | 1 | 0.242 | median of 30 |
| 0.2 | DG-R1 | 16 | 16 | 0.338 | median of 30 |
| 0.2 | DG-R1 | 256 | 1 | 19.832 | median of 30 |
| 0.2 | DG-R1 | 256 | 16 | 15.618 | median of 30 |
| 0.2 | DG-R1 | 4096 | 1 | 179.389 | median of 30 |
| 0.2 | DG-R1 | 4096 | 16 | 47.533 | p95 of 200 (K1) |
| 0.2 | DG-R1 | 16384 | 1 | 683.627 | median of 30 |
| 0.2 | DG-R1 | 16384 | 16 | 103.293 | median of 30 |
| 0.2 | DG-R2 | 1 | 1 | 0.003 | median of 30 |
| 0.2 | DG-R2 | 1 | 16 | 0.181 | median of 30 |
| 0.2 | DG-R2 | 16 | 1 | 0.242 | median of 30 |
| 0.2 | DG-R2 | 16 | 16 | 0.335 | median of 30 |
| 0.2 | DG-R2 | 256 | 1 | 19.834 | median of 30 |
| 0.2 | DG-R2 | 256 | 16 | 15.708 | median of 30 |
| 0.2 | DG-R2 | 4096 | 1 | 179.653 | median of 30 |
| 0.2 | DG-R2 | 4096 | 16 | 46.278 | p95 of 200 (K1) |
| 0.2 | DG-R2 | 16384 | 1 | 684.497 | median of 30 |
| 0.2 | DG-R2 | 16384 | 16 | 102.727 | median of 30 |
| 0.5 | D | 1 | 1 | 0.010 | median of 30 |
| 0.5 | D | 1 | 16 | 0.178 | median of 30 |
| 0.5 | D | 16 | 1 | 0.067 | median of 30 |
| 0.5 | D | 16 | 16 | 0.188 | median of 30 |
| 0.5 | D | 256 | 1 | 1.261 | median of 30 |
| 0.5 | D | 256 | 16 | 0.313 | median of 30 |
| 0.5 | D | 4096 | 1 | 20.243 | median of 30 |
| 0.5 | D | 4096 | 16 | 3.013 | p95 of 200 (K1) |
| 0.5 | D | 16384 | 1 | 80.722 | median of 30 |
| 0.5 | D | 16384 | 16 | 10.006 | median of 30 |
| 0.5 | DG-R1 | 1 | 1 | 0.011 | median of 30 |
| 0.5 | DG-R1 | 1 | 16 | 0.185 | median of 30 |
| 0.5 | DG-R1 | 16 | 1 | 0.213 | median of 30 |
| 0.5 | DG-R1 | 16 | 16 | 0.312 | median of 30 |
| 0.5 | DG-R1 | 256 | 1 | 6.008 | median of 30 |
| 0.5 | DG-R1 | 256 | 16 | 1.805 | median of 30 |
| 0.5 | DG-R1 | 4096 | 1 | 82.147 | median of 30 |
| 0.5 | DG-R1 | 4096 | 16 | 12.093 | p95 of 200 (K1) |
| 0.5 | DG-R1 | 16384 | 1 | 322.693 | median of 30 |
| 0.5 | DG-R1 | 16384 | 16 | 38.947 | median of 30 |
| 0.5 | DG-R2 | 1 | 1 | 0.011 | median of 30 |
| 0.5 | DG-R2 | 1 | 16 | 0.192 | median of 30 |
| 0.5 | DG-R2 | 16 | 1 | 0.214 | median of 30 |
| 0.5 | DG-R2 | 16 | 16 | 0.314 | median of 30 |
| 0.5 | DG-R2 | 256 | 1 | 6.026 | median of 30 |
| 0.5 | DG-R2 | 256 | 16 | 1.977 | median of 30 |
| 0.5 | DG-R2 | 4096 | 1 | 81.253 | median of 30 |
| 0.5 | DG-R2 | 4096 | 16 | 12.204 | p95 of 200 (K1) |
| 0.5 | DG-R2 | 16384 | 1 | 320.505 | median of 30 |
| 0.5 | DG-R2 | 16384 | 16 | 38.475 | median of 30 |
| 1 | D | 1 | 1 | 0.016 | median of 30 |
| 1 | D | 1 | 16 | 0.179 | median of 30 |
| 1 | D | 16 | 1 | 0.052 | median of 30 |
| 1 | D | 16 | 16 | 0.182 | median of 30 |
| 1 | D | 256 | 1 | 1.481 | median of 30 |
| 1 | D | 256 | 16 | 0.354 | median of 30 |
| 1 | D | 4096 | 1 | 23.009 | median of 30 |
| 1 | D | 4096 | 16 | 3.175 | p95 of 200 (K1) |
| 1 | D | 16384 | 1 | 91.881 | median of 30 |
| 1 | D | 16384 | 16 | 11.261 | median of 30 |
| 1 | DG-R1 | 1 | 1 | 0.015 | median of 30 |
| 1 | DG-R1 | 1 | 16 | 0.177 | median of 30 |
| 1 | DG-R1 | 16 | 1 | 0.067 | median of 30 |
| 1 | DG-R1 | 16 | 16 | 0.189 | median of 30 |
| 1 | DG-R1 | 256 | 1 | 2.300 | median of 30 |
| 1 | DG-R1 | 256 | 16 | 0.488 | median of 30 |
| 1 | DG-R1 | 4096 | 1 | 38.773 | median of 30 |
| 1 | DG-R1 | 4096 | 16 | 5.394 | p95 of 200 (K1) |
| 1 | DG-R1 | 16384 | 1 | 155.357 | median of 30 |
| 1 | DG-R1 | 16384 | 16 | 17.796 | median of 30 |
| 1 | DG-R2 | 1 | 1 | 0.014 | median of 30 |
| 1 | DG-R2 | 1 | 16 | 0.184 | median of 30 |
| 1 | DG-R2 | 16 | 1 | 0.064 | median of 30 |
| 1 | DG-R2 | 16 | 16 | 0.184 | median of 30 |
| 1 | DG-R2 | 256 | 1 | 2.277 | median of 30 |
| 1 | DG-R2 | 256 | 16 | 0.512 | median of 30 |
| 1 | DG-R2 | 4096 | 1 | 38.434 | median of 30 |
| 1 | DG-R2 | 4096 | 16 | 5.057 | p95 of 200 (K1) |
| 1 | DG-R2 | 16384 | 1 | 154.040 | median of 30 |
| 1 | DG-R2 | 16384 | 16 | 17.547 | median of 30 |

## K2: ten slowest attempted steps

- R = 0.05, D: HD-dev-R0.05 miss-2 κ=3 s=-1 t_c=3 step 18: 155 µs (CLOSE, accepted)
- R = 0.05, D: HD-dev-R0.05 near-1.5 κ=3 s=-1 t_c=3 step 18: 131 µs (CLOSE, accepted)
- R = 0.05, D: HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3 step 18: 126 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, D: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 step 18: 125 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, D: HD-dev-R0.05 miss-2 κ=3 s=-1 t_c=3.1 step 19: 125 µs (CLOSE, accepted)
- R = 0.05, D: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 step 19: 125 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, D: HD-dev-R0.05 miss-4 κ=3 s=+1 t_c=3.1 step 19: 124 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, D: HD-dev-R0.05 near-1.5 κ=3 s=+1 t_c=3 step 18: 115 µs (CLOSE, accepted)
- R = 0.05, D: HD-dev-R0.05 near-1.5 κ=3 s=-1 t_c=3.1 step 19: 115 µs (CLOSE, accepted)
- R = 0.05, D: HD-dev-R0.05 near-1.5 κ=3 s=+1 t_c=3.1 step 19: 115 µs (CLOSE, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 step 16: 38135 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 step 15: 38117 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 step 17: 38113 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 step 16: 38092 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 step 16: 38061 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 step 17: 38041 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 step 16: 38030 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 step 15: 38015 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 step 17: 38008 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R1: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 step 16: 37949 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 step 17: 38049 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 step 17: 38043 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.05 step 16: 38040 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 step 15: 38014 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.05 step 16: 38000 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3.1 step 16: 37971 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3 step 16: 37953 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 miss-2 κ=3 s=+1 t_c=3.1 step 16: 37912 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 step 15: 37870 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.05, DG-R2: HD-dev-R0.05 graze-in-2 κ=3 s=+1 t_c=3 step 16: 37843 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-2 κ=1.5 s=+1 t_c=3.05 step 18: 69 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HS-R0.2 1570 step 340: 68 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-2 κ=3 s=-1 t_c=3.05 step 18: 65 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-4 κ=3 s=-1 t_c=3.05 step 18: 64 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-2 κ=1.05 s=-1 t_c=3.05 step 18: 64 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-2 κ=1.05 s=+1 t_c=3.05 step 18: 63 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 miss-4 κ=1.05 s=+1 t_c=3.05 step 18: 62 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-4 κ=1.05 s=+1 t_c=3.05 step 18: 62 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-4 κ=3 s=+1 t_c=3.1 step 19: 60 µs (CLOSE|SURF, accepted)
- R = 0.2, D: HD-dev-R0.2 graze-in-4 κ=3 s=+1 t_c=3 step 18: 59 µs (CLOSE|SURF, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 13: 34277 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 12: 34192 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 11: 34158 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3 step 10: 34145 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 14: 34145 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 11: 34123 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 9: 34112 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3 step 5: 34110 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 12: 34108 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R1: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 10: 34104 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 13: 34180 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 10: 34179 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3 step 12: 34177 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 12: 34170 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.1 step 7: 34161 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3 step 10: 34153 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 14: 34153 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 10: 34146 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3 step 9: 34143 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.2, DG-R2: HD-dev-R0.2 deep κ=3 s=+1 t_c=3.05 step 12: 34128 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-4 κ=3 s=+1 t_c=3.05 step 18: 54 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-2 κ=3 s=+1 t_c=3.05 step 18: 54 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-4 κ=3 s=-1 t_c=3.05 step 18: 54 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-2 κ=1.5 s=-1 t_c=3.05 step 18: 54 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-4 κ=3 s=-1 t_c=3 step 18: 53 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 miss-4 κ=3 s=-1 t_c=3.05 step 18: 53 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-2 κ=3 s=-1 t_c=3.05 step 18: 53 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 miss-4 κ=3 s=-1 t_c=3 step 18: 53 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 miss-4 κ=1.5 s=+1 t_c=3.05 step 18: 52 µs (CLOSE|SURF, accepted)
- R = 0.5, D: HD-dev-R0.5 graze-in-2 κ=1.5 s=+1 t_c=3.05 step 18: 52 µs (CLOSE|SURF, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 17: 37943 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 15: 37937 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 16: 37929 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 17: 37898 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 16: 37864 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 17: 37839 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 16: 37838 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 15: 37568 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 14: 36144 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R1: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 15: 35162 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 17: 37978 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 16: 37943 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 16: 37911 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 15: 37900 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 16: 37866 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 17: 37858 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 17: 37853 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.05 step 15: 37542 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3 step 14: 35989 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 0.5, DG-R2: HD-dev-R0.5 deep κ=3 s=+1 t_c=3.1 step 15: 35180 µs (UNB_START|UNB_TRIAL|REFUSED, accepted)
- R = 1, D: HD-dev-R1 graze-in-2 κ=3 s=+1 t_c=3.1 step 19: 50 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-2 κ=3 s=-1 t_c=3 step 18: 49 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-4 κ=3 s=-1 t_c=3 step 18: 49 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 miss-4 κ=3 s=-1 t_c=3 step 18: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-2 κ=3 s=+1 t_c=3 step 18: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-4 κ=3 s=+1 t_c=3 step 18: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-4 κ=3 s=-1 t_c=3.1 step 19: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 miss-4 κ=3 s=-1 t_c=3.1 step 19: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-2 κ=3 s=-1 t_c=3.1 step 19: 48 µs (CLOSE|SURF, accepted)
- R = 1, D: HD-dev-R1 graze-in-4 κ=3 s=+1 t_c=3.1 step 19: 48 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=-1 t_c=3.05 step 18: 737 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=+1 t_c=3.05 step 18: 548 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=-1 t_c=3 step 18: 357 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=-1 t_c=3.1 step 19: 284 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=+1 t_c=3 step 18: 269 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=3 s=+1 t_c=3.1 step 19: 263 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=1.5 s=+1 t_c=3.05 step 18: 193 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 deep κ=1.5 s=-1 t_c=3.05 step 18: 193 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HS-R1 4034 step 321: 145 µs (CLOSE|SURF, accepted)
- R = 1, DG-R1: HD-dev-R1 graze-in-2 κ=3 s=-1 t_c=3.05 step 18: 128 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=-1 t_c=3.05 step 18: 733 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=+1 t_c=3.05 step 18: 549 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=-1 t_c=3 step 18: 358 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=-1 t_c=3.1 step 19: 285 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=+1 t_c=3 step 18: 270 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=3 s=+1 t_c=3.1 step 19: 263 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=1.5 s=-1 t_c=3.05 step 18: 194 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 deep κ=1.5 s=+1 t_c=3.05 step 18: 183 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 graze-in-2 κ=3 s=+1 t_c=3.05 step 18: 132 µs (CLOSE|SURF, accepted)
- R = 1, DG-R2: HD-dev-R1 miss-4 κ=3 s=-1 t_c=3.05 step 18: 128 µs (CLOSE|SURF, accepted)
