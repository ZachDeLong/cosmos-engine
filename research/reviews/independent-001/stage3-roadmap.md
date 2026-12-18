# Stage 3 · Ranked research roadmap

2026-12-18. Ranking weighs potential improvement, scientific credibility, implementation difficulty and experimental cost. Evidence tags: **[E]** established in the literature, **[P]** this review's exploratory probe, **[D]** my derivation, **[S]** speculation. Sources are in [sources.md](sources.md).

## Summary

The first challenge is not limited by throughput or by the integrator family. The incumbent kernel is about 4000× past the release target and the project is already testing the right precision fixes. The gains left are in **what is integrated** (most tracers need no trajectory of their own), **how the sample is drawn**, and **how trust is established past 2000 periods**. My Stage 1 preference survives in a narrower form: reconstruct the non-resonant bulk on a small fixed grid in separated variables, integrate declared resonance bands directly, and audit both continuously. Pure semi-analytic propagation does not survive.

## Ranking

| Rank | Item | Potential gain | Credibility | Difficulty | Experimental cost |
|---|---|---|---|---|---|
| 1 | Independent reference to 8000 periods | Removes the shared-method caveat on every late-epoch claim | High [E] | Low | CPU, minutes to an hour |
| 2 | Output symplectic corrector | ~10× lower smooth-ring response error at the same step | High [E], application [D] | Low–medium | CPU, existing integrator suite |
| 3 | Region-split reconstruction, pre-registered | 10–100× displayed tracers per integrated trajectory in the bulk; 4–10× fewer trajectories at 10⁶ | Medium [P] | Medium | CPU days, then one GPU prototype |
| 4 | Stratified-label fixture | ≥ 10× lower radial-profile noise at fixed N | High [D] | Low | One long run plus controls |
| 5 | Claim tiers and a permanent audit set in the product | Meets the vision's "tell the user what a faster mode trades away" with measurements | High | Low–medium | None |
| 6 | Phase-free lane observables and a resonance-theory check | Separates amplitude error from phase error in A6; independent physics check | High [E] | Medium | CPU |
| 7 | Trusted-default policy and precision by region | f64-grade trust where f32 fails, at a cost the target can absorb | Medium [D] | Low–medium | Short GPU runs, after EXP-032 |
| 8 | Declare the validated moon-mass domain | Prevents silent out-of-domain edits | High [E] | Low | Short GPU sweep |
| 9 | Resonant-coordinate reconstruction of lane bands | Removes the last per-particle integration; 10²–10³× time compression in lanes | Low [S] | High | CPU weeks |
| 10 | Register ring-specific Phase 3 alternatives | Avoids building a tree where streamlines or patches suffice | Medium [E] | None now | None now |
| 11 | Exactly symplectic integer map | Bitwise replay across vendors, no secular roundoff | Low [S] | High | CPU weeks |

Items 1, 2 and 6 share one CPU harness and should be done together. Item 3 is the only one that changes a scaling law. Item 9 has the largest upside and the least support.

## Items

### 1 · Independent reference to 8000 periods

- **Gap.** A7 covers 256 tracers to 2000 periods. Past that, trust rests on CPU f64 WH with the same split and step as the GPU (ADR-013 limits, EXP-017 limits).
- **Do.** Integrate the 256-tracer A6 subset, plus a few thousand stratified labels, to 8000.29 periods with a method that shares nothing with WH: the archived sixth-order composition scheme or RK4 at a step chosen by a refinement test. Compare band-mean e, lane depth and the item-6 observables with CPU f64 WH at the six registered snapshots.
- **Falsifier.** If the independent reference and CPU WH disagree on 3:2 band-mean e by more than the A7 bound (5 % or 2e-5) at 8000 periods, the CPU WH reference is itself not trusted there and A6 has been comparing two biased runs.
- **Cost.** The probe's RK4 advanced 12,480 tracers through 400 periods at 2400 steps per period on four idle threads in minutes (not timed precisely). 256 tracers to 8000 periods is 40 % of that tracer-period count. RK4 at that step is too coarse for 8000 periods, so budget a higher-order scheme and a refinement pair: an hour at most.
- **Records.** ASM-001, ADR-012, ADR-013, EXP-015.

### 2 · Output symplectic corrector

- **Gap.** 0.67 % moon-response error at nominal 16 against a 1 % gate, with h² scaling (2.77 % at 8). No corrector exists in the reference or the kernel. The CPU reference shares the error.
- **Do.** Add a corrector and its inverse to the CPU f64 WH path only: inverse-correct the initial state, correct at output. Rerun the EXP-007 sweep at nominal 8, 16 and 32.
- **Prediction.** Response error at nominal 16 falls below 0.1 %. Nominal 8 still fails or shows radius-dependent structure, because aliasing onto step resonances is untouched.
- **Falsifier.** Error at nominal 16 stays above 0.3 %. Then the 0.67 % is not the removable O(μh²) term and the step itself needs revisiting.
- **Why before GPU work.** If it works on the CPU, the GPU needs it only in the readback and diagnostics path, never in the stepping kernel.
- **Records.** ADR-007, ASM-004, EXP-007, EXP-010.

### 3 · Region-split reconstruction

- **Claim.** Outside declared resonance bands, a tracer's position is a closed-form first-order model (forced response at its current synodic angle plus a free epicycle fixed by its initial condition) plus a remainder that is smooth over initial labels and does not need a growing grid. Inside the bands, integrate directly.
- **Evidence so far [P].** On the EXP-018 grid (129 × 64), bulk p99 position error with the remainder interpolated was 0.0003 / 0.004 / 0.039 / 0.032 % at 10 / 25 / 50 / 100 periods against 0.009 / 0.135 / 0.246 / 0.293 % for the incumbent field, and bulk RMS over signal stayed at or below 0.52 %. Lane bands (±0.005, 10 % of labels) were not helped at all by 100 periods. A post-hoc extension with bands of ±0.015 (31 % of labels) gave bulk p99 of 0.004 / 0.008 / 0.017 % at 100 / 200 / 400 periods against 0.17 / 0.24 / 0.34 %. The remainder grows linearly in time as an along-track drift (relative semi-major-axis error near 3e-8); by extrapolation it reaches 0.1 % of radius near 2400 periods. Details in [probe/PROBE.md](probe/PROBE.md).
- **What must be pre-registered** (sketch against `research/templates/protocol.md`; IDs are for the owners to assign):

| | |
|---|---|
| Question | Does a fixed 129 × 64 remainder grid plus direct integration in bands of declared half-width w hold the requirement's gates for reconstructed bulk tracers through 8000 periods? |
| Fixture | Ring fixture, seed 20261217 and one unseen seed; μ = 1e-5 and 5e-5; one scheduled mass edit; no-moon control; f64 CPU throughout. |
| Comparators | (a) incumbent direct WH on every tracer; (b) EXP-026 early-trigger controller; (c) this method. Equal trajectory-step budgets reported for each. |
| Holdouts | 8,192 area-uniform audit labels never used for the grid or for choosing w. |
| Criteria | Bulk: RMS error over moon signal < 1 % at ten periods (the requirement, not the older 2 %); A6-style per-tracer \|Δa\|/a < 1e-4 for 99 % and control-band mean e within 5 % at the six registered snapshots; radial density profile χ²/dof against direct integration no worse than E1's f32-against-f64 values. Bands: identical to direct integration by construction. |
| Band width | w chosen from {0.005, 0.01, 0.015, 0.02} on the tuning seed only, then frozen. |
| Stopping rule | Stop and reject if bulk p99 position error grows more than 4× between successive doubling epochs after 400 periods (the probe saw 2×), or if the smallest passing w leaves less than half of the labels in the bulk. |
| Declare first | Which long-horizon observable governs the bulk. The probe's linear along-track drift would fail a 0.1 % position bound by about 2400 periods while leaving a, e and density profiles untouched. |
| Failure response | Mark ASM-008 refuted for N = 10⁶ and close ADR-016 and ADR-018 as rejected, keeping the evidence. Reopen only for a target of N ≥ 10⁷. |

- **What it would buy.** If w = 0.015 passes, about 70 % of labels need no trajectory. At N = 10⁶ that is a 3× cut in integration, which the project does not need. At N = 10⁷–10⁸ it is the difference between possible and not, and the bulk becomes evaluable at any time without stepping, so time scrubbing in the bulk is free.
- **What it would not buy.** Anything in the lanes, which are the interesting part. That is item 9.
- **Records.** ASM-008, ASM-009, ADR-016, ADR-017, ADR-018, EXP-018 to EXP-027.

### 4 · Stratified-label fixture

- **Gap.** Random labels put 1.7 % Poisson noise in each 0.001-wide bin at 10⁶ tracers.
- **Do.** A second ring fixture with labels stratified in area (jittered or low-discrepancy, not a lattice, to avoid moiré in the renderer). Declare its noise model from moon-off controls before the moon-on run.
- **Prediction.** Moon-off radial-profile RMS fluctuation falls by at least 10× at 10⁶. Lane depth and position agree with the random-label fixture within its noise.
- **Falsifier.** Less than 3× reduction after 2000 periods, which would mean orbital mixing re-randomises the sample faster than expected.
- **Caution.** A1's z-scores assume Poisson counts. This is a new fixture with its own criteria, never a replacement for seed 20261217.
- **Records.** ADR-012, EXP-013, EXP-017.

### 5 · Claim tiers and a permanent audit set

- **Do.** Adopt three labels in the HUD beside the active-interaction label: *simulated*, *reconstructed*, *modeled*. Keep a fixed stratified audit set (a few thousand tracers, oversampled at the lanes) on the CPU f64 reference at all times and display measured error percentiles for whatever fast path is active. Demote a region when its audit error exceeds its declared bound.
- **Why now.** It is useful with today's kernel: it would have shown the 3:2 band drifting past 5 % live instead of in a post-hoc study. It is a prerequisite for shipping item 3.
- **Known limit.** EXP-020 and ASM-009 already show sparse probes miss rare outliers. The audit bounds a distribution. It never certifies an individual tracer, and the HUD should say so.
- **Records.** ADR-001, ADR-011, ADR-013, ASM-009.

### 6 · Phase-free lane observables and a theory check

- **Do.** For each lane tracer record libration amplitude and maximum e over a libration window, alongside A6's band mean. Compare measured libration period and peak e per lane with the one-degree-of-freedom resonance model [E, Henrard & Lemaitre 1983].
- **Use.** Tells EXP-032 whether a candidate fixes amplitude or only phase. Gives a physics check that shares no code with any integrator. Supplies the band half-width that item 3 must declare.
- **Falsifier.** Measured libration periods differ from the model by more than 20 % at all three lanes. Then the single-resonance picture this review relies on is inadequate and item 9 should be dropped.
- **Records.** EXP-014, EXP-017, ADR-013.

### 7 · Trusted-default policy and precision by region

- **Decision for Zach.** Whether the default kernel is the fastest one that is honest about its limits (today) or the cheapest one that passes A6 and A8, with the fast kernel as the labelled opt-in. The throughput headroom makes either affordable.
- **Candidate to add after EXP-032, if no ≤ 1.5× candidate passes A6.** Integrate declared lane bands in native f64 where the adapter supports it (EXP-030) or on the CPU, and leave the bulk on the f32 kernel. E1 ran 200k tracers to 8000 periods on 16 CPU threads in 5.5 minutes, which is about 24 periods/s for a 200k lane set.
- **Prediction.** A6 passes for seed 20261217 with bands of half-width 0.01. A8's ratio is unaffected, because its median is dominated by bulk tracers, so this is not a substitute for the drift fix.
- **Records.** ADR-009, ADR-013, ADR-022, EXP-032.

### 8 · Declare the validated moon-mass domain

- **Do.** Repeat A4 (16 against 64 steps) and the response gate at μ = 1e-4 and 5e-4. Record the largest μ at which nominal 16 still passes and at which the outer ring stays regular. Show an out-of-domain flag in the HUD for edits beyond it.
- **Prediction.** Nominal 16 fails the response gate or A4 in the outer quarter of the ring by μ = 5e-4, where the chaotic zone reaches a = 0.85 [E for the scaling, D for the number].
- **Records.** ADR-007, ADR-010, ADR-014, ASM-004.

### 9 · Resonant-coordinate reconstruction of lane bands

- **Idea [S].** From a circular start, all tracers on one initial circle begin within O(μ) of the same point in the resonant phase plane and follow nearly the same trajectory. In those coordinates the lane is close to a function of initial radius and time alone, so a few thousand radial nodes with tangent vectors could carry it, and the node equations can be stepped on the libration timescale.
- **Why it is ranked low.** Nothing supports it yet. The probe shows only that linear variables fail there. The separatrix is exactly where both the model and interpolation are weakest, and it is where the visible lane edges are.
- **Smallest test.** After item 6: transform the f64 lane trajectories from item 1 into the resonant plane and measure the spread across initial longitude at fixed initial radius, at 500, 2000 and 8000 periods.
- **Kill.** Spread across longitude larger than 10 % of the libration amplitude over more than a fifth of a lane band at 2000 periods.
- **Records.** New. Would depend on ASM-008.

### 10 · Register ring-specific Phase 3 alternatives

Add streamline self-gravity [E, Hahn & Spitale 2013] and local shearing patches to the alternatives in ADR-006 and ADR-019 before any tree work starts. Streamlines reuse item 3's data structure. No experiment is proposed now.

### 11 · Exactly symplectic integer map

An integer lattice map is a bijection, so it has no secular roundoff and replays bit-for-bit on any vendor [idea E, Earn & Tremaine 1992 and JANUS, both unverified here; application S]. The obstacle is finding a split in which the Kepler drift and the kick are both shears in one coordinate system at an acceptable step. Worth a week only if cross-vendor replay (ADR-021, ADR-022) becomes a requirement.

## Not recommended

| Proposal | Reason | Revisit when |
|---|---|---|
| Semi-analytic propagation as the primary representation | First-order theory has a flat error floor of ~2 % of signal outside ±0.005 bands and 0.9 % outside ±0.015 bands, a position error that grows to 0.5 % by 400 periods, and fails outright in lane bands [P] | A second-order theory is derived and passes 1 % at ten periods on the probe's holdouts |
| A new per-particle integrator for the first challenge | The incumbent kernel is not the bottleneck by three orders of magnitude | An encounter, eccentric-moon or multi-perturber workload changes the cost model |
| Eulerian phase-space grids, transfer operators | Numerical diffusion against a 2e-5 eccentricity bound; more cells than particles [D] | Collisions or viscosity make the distribution genuinely diffusive |
| Learned propagators | No published result near A8's bounds; accuracy holds only over bounded intervals [E] | Wanted only as a labelled preview |
| Time-parallel integration | Poorly suited to long Hamiltonian runs [E] | Not expected |
| Further tuning of adaptive grids in the circular-reference field | It spends nodes on a coordinate artifact in the bulk and cannot hold the lanes [P] | Never in that field |

## Established, derived, speculative

- **Established.** Wisdom–Holman splitting and its step-size resonances; correctors reduce the error to O(μ²h²); roundoff random walks in unbiased symplectic maps; the chaotic-zone scaling μ^(2/7); the one-degree-of-freedom model of a first-order resonance; phase-space sheet and flow-map methods in cosmology and plasma physics; streamline models of ring self-gravity; GPU test-particle integration in double precision.
- **Measured here, exploratory.** The incumbent's reconstruction failure splits into a mild bulk problem and a severe lane-band problem. Separating forced and free motion fixes the bulk on an unchanged grid. First-order theory alone is good to 1–2 % of the moon signal in the bulk and no better. The interpolated remainder drifts linearly along-track.
- **Derived, unmeasured.** The size of the noise reduction from stratified labels. The A8 ratio floor of 2.8 for roundoff-dominated schemes. The moon mass at which the chaotic zone reaches the ring. Precision by region passing A6.
- **Speculative.** Resonant-coordinate reconstruction of lanes. Integer lattice maps for this problem. Any claim about performance on hardware, since this review ran nothing on a GPU.

## What this review did not do

No GPU run. No confirmatory experiment. One seed and one moon mass in the probe. EXP-032's results were not read. The literature check confirmed citations and abstracts, not full texts; items marked unverified in [sources.md](sources.md) are from memory.
