# EXP-037 pilot (exploratory, generated)

Pilot fixtures disjoint from EXP-033/036; reference BS 10⁻¹² (moon-relative); 16 steps per inner orbit. Populations as EXP-033 Part S: S1 on G, C and F events ≥ 0.05 r_H (first event for sensitive fixtures); S2 on non-sensitive G and C (Δa, Δe); S3 on non-sensitive survivors of every circular family; absorption (S10, S11 bounds) on non-sensitive H and HS. Round trip: non-sensitive point-mass fixtures. Flag radius in r_H.

| Config | S1 | S2 | S3 median | S3 max | Absorbed class | Timing | Failures | Work per flagged step | Flagged steps | Round trip median (max) | RV2 | GL sweeps/solve, non-conv, max N | Layer B vs D(BS 1e-13): S1, S2, S11 | Wall s |
|---|---|---|---:|---:|---|---|---:|---:|---:|---|---|---|---|---:|
| D BS 1e-11 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 87 | 2525 | 3.73e-13 (1.04e-8) | 0/30629 | 0.0, 0, 0 | 22/22, 6/6, 13/13 | 0.0 |
| D-GL8 sym η=0.25 ≤16384 band 0.001 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 20 | 2527 | 3.73e-13 (2.68e-12) | 0/30629 | 3.8, 13, 16384 | 22/22, 6/6, 13/13 | 0.1 |
| D-SGL8 σ=0.4 ≤4096 band 0.001 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 2 | 2527 | 4.41e-13 (2.22e-12) | 0/30629 | 7.7, 8, 64 | 22/22, 6/6, 13/13 | 0.0 |
| D-SGL8 σ=0.2 ≤4096 band 0.001 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 3 | 2527 | 3.97e-13 (5.25e-12) | 0/30629 | 7.5, 0, 128 | 22/22, 6/6, 13/13 | 0.0 |
| D-SGL8 σ=0.1 ≤4096 band 0.001 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 5 | 2527 | 3.18e-13 (4.20e-12) | 0/30629 | 7.5, 0, 256 | 22/22, 6/6, 13/13 | 0.0 |
| D-SGL8 σ=0.05 ≤4096 band 0.001 flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 11 | 2527 | 3.44e-13 (3.39e-12) | 0/30629 | 7.3, 0, 512 | 22/22, 6/6, 13/13 | 0.0 |
| D-SGL8 σ=0.1 ≤4096 trial flag 5 | 20/20 | 4/6 | 1.98e-8 | 3.03e-7 | 52/52 | 1/13 | 0 | 5 | 2525 | 3.18e-13 (4.20e-12) | 0/30629 | 7.5, 0, 256 | 22/22, 6/6, 13/13 | 0.0 |
