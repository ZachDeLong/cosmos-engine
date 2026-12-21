# The ring against REBOUND

21 December 2026 · Claude · engine at 4fa2e39 · exploratory (Tier 2)

**Result.** Over ten moon periods the engine agrees with REBOUND to the accuracy it already states: 99% of tracers are off by less than 1.6e-4 of their orbit radius. Nearly all of the gap is the 16-step method's step size; f32 arithmetic is under a tenth of it. The accuracy statement on screen stands. The error passes the 1e-3 limit between 50 and 100 periods, so nothing here supports a longer claim.

**Question.** Does the engine's ring agree with an established N-body code that shares no code with it? If not, the accuracy statement on screen has to change.

**What I did.** Standard ring, moon at 1.0, no moves or edits. Seeds 20261217 (the viewer's, used by EXP-044), 44170311 and 90210533 (not used before in this repository). 10,000 tracers each: the 99th percentile then rests on 100 tracers per seed. Outputs every 39 steps to step 390 (EXP-044's range, called ten moon periods, 9.94 exactly), then to step 39,226 (1,000 periods). Both codes start from the same f64 state, with massless tracers. REBOUND 5.2.5 is the official package, in a venv outside the repository. EXP-044's reference was the project's own RK4.

```text
cargo run --release -p cosmos-gpu --example rebound_export -- target/rebound/SEED SEED 10000 39226
python research/notes/rebound-comparison.py run target/rebound/SEED ...
python research/notes/rebound-comparison.py report target/rebound/SEED ...
```

**Expected.** Committed in fbabe09, before any error number was printed. The scripts had been run once by then, on 1,024 tracers from seed 1, showing only counters and timings.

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

**What I saw.** R1 to R7 held. R8 was half wrong.

- **R1.** REBOUND agrees with itself to 1.5e-10 at ten periods and 2.0e-7 at 1,000, always under 0.1% of the engine's median error.
- **R2.** Against REBOUND, EXP-044's sample gives p99 1.332e-4 and moon effect 7.101e-3, the published numbers. The project's RK4 is within 4.5e-10 of REBOUND.
- **R3.** Worst of the first ten outputs, by seed: p99 1.56e-4, 1.52e-4 and 1.62e-4 (limit 1e-3); moon effect 7.07e-3, 6.99e-3 and 7.19e-3 (limit 1e-2). f64 gives the same to 1%.
- **R4.** Doubling the steps cuts the f64 median error 4.0 times.
- **R5.** f32 against f64 is 3.4e-7, 9% of the method's own error.
- **R6.** RMS error over the RMS change the moon causes: orbit size 0.75%, eccentricity 0.03%.
- **R7.** The f64 median grows with exponent 1.00, the f32 part with 1.83. The f32 part overtakes the method's error in the median between 200 and 500 periods; the p99 stays mostly step size.
- **R8.** Nothing came inside 10.0 Hill radii, and the largest error at ten periods is 3.9e-4. But tracers nearest the moon have a *smaller* median error than the inner ring (1.4e-6 against 5.6e-6). Only their tail is larger (p99 2.7e-4 against 1.2e-4).

Three seeds pooled, f32 path against REBOUND:

| Moon periods | Position, median / p99 / max | Moon's own effect, median / p99 | f32 part, median / p99 | Orbit size, median / p99 | Eccentricity, median / p99 |
|---:|---|---|---|---|---|
| 9.9 | 4.0e-6 / 1.6e-4 / 3.9e-4 | 1.9e-3 / 1.8e-2 | 3.4e-7 / 9.0e-7 | 9.5e-8 / 1.5e-6 | 6.1e-8 / 7.4e-7 |
| 50 | 2.1e-5 / 7.9e-4 / 1.9e-3 | 9.0e-3 / 9.6e-2 | 3.8e-6 / 1.4e-5 | 9.7e-8 / 1.6e-6 | 8.1e-8 / 1.1e-6 |
| 100 | 4.6e-5 / 1.6e-3 / 3.9e-3 | 1.8e-2 / 2.6e-1 | 1.6e-5 / 8.0e-5 | 1.0e-7 / 1.5e-6 | 1.0e-7 / 3.4e-6 |
| 1,000 | 1.6e-3 / 2.0e-2 / 2.2e-1 | 1.8e-1 / 1.8e0 | 1.6e-3 / 1.1e-2 | 2.2e-7 / 4.0e-6 | 4.3e-7 / 9.0e-5 |

**Against the engine.** Both found afterwards, by looking through the tables.

- The 1e-2 moon-effect limit holds for the ring as a whole, not for each part. Tracers that stay beyond 18 Hill radii, over half of them, are at 1.3e-2 at ten periods, where the moon's effect is smallest.
- At 1,000 periods f32 arithmetic costs accuracy near resonances: the median f32 part is 4.2e-3 to 4.8e-3 there and 1.5e-3 elsewhere. The worst tracer, near 4:3, is off by 0.22 of its radius; the worst in f64 is off by 0.04. The f32 moon-effect error is then 1.07e-2, over the limit.

**What it does not show.** One moon mass and orbit, circular coplanar starts, no edits or moves, 10,000 tracers per seed, one GPU (RTX 5060 Ti), nothing closer than 10 Hill radii. Nothing about close encounters, collisions or self-gravity. After the results I changed the report script once, to print the worst output so far that its heading had promised; no other number changed.

**Next.** Stop. A public claim ("matches REBOUND to X over ten moon periods") would need a Tier 3 protocol fixing, before any run: fresh seeds, the shipped 1M count with a stated sample, limits per ring region as well as overall, the REBOUND version and its convergence test, and every GPU the claim names. A longer range would need more steps per orbit or less f32 growth first.
