# The ring against REBOUND

21 December 2026 · Claude · engine at 4fa2e39 · exploratory (Tier 2)

**Status: expectations only.** Written and committed before any error number was printed. The scripts had been run once, on 1,024 tracers from seed 1, to time them; only counters and timings were shown.

**Question.** Does the engine's ring agree with an established N-body code that shares no code with it? If not, the accuracy statement on screen has to change.

**Setup.** Standard ring, moon at 1.0, no moves or edits. Seeds 20261217 (the viewer's, used by EXP-044), 44170311 and 90210533 (not used before in this repository). 10,000 tracers each: the 99th percentile then rests on 100 tracers per seed. Outputs every 39 steps to step 390 (EXP-044's range, called ten moon periods, 9.94 exactly), then to step 39,226 (1,000 periods).

**Expected.**

| | Check | Passes if | Why this bound |
|---|---|---|---|
| R1 | REBOUND's IAS15 against a tighter IAS15 (error control 1e-12, not 1e-9) and against WHFast at 512 and 1,024 steps per inner orbit | Largest difference at each output is under 1% of the engine's median error there | The reference must be invisible in every number reported |
| R2 | EXP-044's numbers, recomputed against REBOUND on its own 1,024 tracers at 10,000 (p99 1.332e-4, moon effect 7.101e-3) | Both within 1% | Otherwise the project's RK4 reference is wrong |
| R3 | EXP-044's gates at ten periods, on all tracers of each seed, f32 and f64 | p99 position under 1e-3, moon-effect RMS under 1e-2 | These are the limits the project already states |
| R4 | f64 error at 32 steps against 16 | Median falls 3.5 to 4.5 times | A second-order method; anything else means the gap to REBOUND is not step size |
| R5 | At ten periods, f32 against f64 | Median under half the f64 method's own error | Prediction: step size dominates here |
| R6 | Orbit size and eccentricity at ten periods | RMS error under 2% of the RMS change the moon causes | Prediction, a little looser than the position gate |
| R7 | Growth to 1,000 periods | f64 median error grows about linearly (exponent 0.8 to 1.2). Arithmetic error grows faster, and p99 position passes 1e-3 before 200 periods | Prediction |
| R8 | Tracers nearest the moon | None comes inside 3 Hill radii. The nearest have larger errors but stay under 1e-3 at ten periods | Prediction. The ring's edge is 10 Hill radii from the moon |

R1 failing makes the comparison inconclusive. R2 or R3 failing counts against the engine or its earlier evidence. R4 to R8 are predictions about the cause, not gates.
