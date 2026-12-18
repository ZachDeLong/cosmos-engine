# Stage 2 · Architectural challenge

2026-12-18. Stage 1 frozen at SHA-256 `f0eb9c68319d9175a109926325042ea4f770b08b11023e2761b03ce248b689f0` before anything below was read.

**Examined:** `docs/ARCHITECTURE.md`, `docs/PLAN.md`, `docs/validation/ring-lanes.md`, `docs/validation/fp32-precision-protocol.md`, `research/README.md`, all of `research/CATALOG.md` (32 experiments, 23 decisions, 10 assumptions), the archived ring, adaptive and replay-free studies, `crates/cosmos-reference/src/wh.rs`, and the kernel structure of `crates/cosmos-gpu/src/wh.rs`. `cargo research impact` was run for ASM-005, ASM-008, ASM-009 and ADR-007.

**Not examined:** `research/archive/EXP-032/` (untracked, another agent's in-progress results) and the uncommitted bench and viewer changes. The predictions in §4 about EXP-032 are therefore blind to its outcome.

**New evidence produced:** one exploratory CPU probe, [probe/PROBE.md](probe/PROBE.md). No GPU work.

## 1. Stage 1 predictions scored

| # | Prediction | Verdict |
|---|---|---|
| 1 | A per-tracer f32 integrator passes the short gates and fails A8 by 1–2 orders of magnitude and A6 marginally | **Half right, wrong mechanism.** The incumbent passes A8's magnitude bounds (median 2.0e-7, p99 2.4e-6) and fails only the growth ratio (×4.2 against ×2). A6 fails at 3:2 only. I reasoned from a random walk, which predicts ×2.83. The measured ×4.2 and the t² growth of per-tracer Δa say bias, which EXP-031 had already traced to the hardware sin/cos norm. This prediction was also partly leaked. |
| 2 | Throughput exceeds the release target by ≥ 100× | **Right, and understated.** 0.035–0.038 ns per tracer-step is 2.7 × 10¹⁰ tracer-steps/s, 4–10× above my estimate, and 417 periods/s at 1M is about 4000× the 0.1 periods/s target. |
| 3 | The incumbent's precision plan is emulated f64 or a CPU fallback, and a delta/element state would beat it | **Wrong about the incumbent.** ADR-009 already is a delta state with an integer turn clock. The EXP-032 protocol already pre-registers my architecture A almost exactly as candidate X-E (Kepler-invariant state with exact increment kicks), plus compensated and mixed-f64 variants. Architecture A adds nothing they have not planned. |
| 4 | No pre-declared flow-map bandwidth experiment exists; any reconstruction used variables that still contain short-period terms and its own error measure | **Right on substance, unfair on rigour.** EXP-018–027 interpolate the displacement from a circular reference orbit and are labelled exploratory. Their controls (blind audit labels, repeat seeds, a dense control, a signal-relative metric) are better than I assumed. |
| 5 | Lanes at 2:1, 3:2, 4:3 only, width ~10⁻³, forming over 10²–10³ periods | **Right, but leaked.** Measured peak e of 0.011–0.014 matches the 0.012–0.017 scale I derived. |

Stage 1 numbers that turned out wrong, logged here and left uncorrected in the Stage 1 file:

- **Kicks per period.** I said 64–128 are needed. The incumbent uses 39 and passes A4 (16 against 64 steps, χ²/dof 0.13). My aliasing argument was too conservative for the declared gates.
- **Raw node budget for architecture C.** I claimed K ≤ 2 × 10⁵ at 8000 periods without preconditioning because "the shear is removed exactly" in element deviations. It is not: the forced part winds over initial labels. The incumbent's own data show the raw grid must grow linearly in time (129 radii last 19 periods, 1025 last about 100).
- **Architecture B's accuracy.** Predicted < 0.1 % of signal outside lanes at ten periods. The probe measured 1.9 %. The F-B kill criterion was written on normalised p99, which the probe did not compute, but a twentyfold miss on the RMS prediction settles it: B is demoted to a coordinate change, the failure response declared in Stage 1.
- **Resonant fraction.** I said about 1 % of tracers are strongly resonant. First-order theory is inadequate over at least 10 % of labels by 100 periods, because a circular start offsets each guiding centre at first order in the forced eccentricity.

## 2. Proposals matched to prior attempts

| Stage 1 proposal | Prior attempt | What is new, if anything |
|---|---|---|
| A · delta/element state, integer phase, compensated accumulators | ADR-009; EXP-032 candidates X-E, X-P, X-Pk, X-V, X-D | Nothing in the state design. Two additions survive: symplectic correctors (§3.3) and the observation that A8's ratio gate excludes any roundoff-dominated scheme (§4). |
| B · semi-analytic propagation | None in the catalog | New, and the probe shows it is not accurate enough alone. Useful only as a coordinate change. |
| C · sheet reconstruction | EXP-018–027, ADR-016–018, ASM-008, ASM-009 | The coordinates. See §3.1. |
| Runtime audit and claim tiers | EXP-020 probes, audit labels, the "visible accuracy overlay" in the archived brief | The incumbent has the idea at experiment level. The tier vocabulary (simulated, reconstructed, modeled) and a permanent f64 audit set in the product are not yet decisions. |
| D · Eulerian or learned | None | Nothing worth testing now. |

## 3. Assumptions that may have been overlooked

### 3.1 The reconstruction studies fought a coordinate artifact and a regime mix-up at once

EXP-018–027 interpolate d = z·exp(−ib) − r over initial labels (r, a), with b the circular reference angle. Two separate things go wrong in that field, and the catalog attributes both to "differential rotation creates smaller features".

- **Bulk.** The displacement holds a forced part whose phase follows the tracer's *current* synodic angle and a free epicycle whose phase follows its *initial* one. Over initial labels one of them always winds radially at a rate proportional to t. This is a property of the variable, not of the physics.
- **Lane bands.** Near a first-order resonance the guiding-centre shift is comparable to the distance from resonance, so the mean motion varies steeply with label and the response is not linear at all.

The probe separates them (R1 is a re-implementation of the EXP-018 method and reproduces its four published p99 values within 12 %):

| p99 position error, % | 10 | 25 | 50 | 100 periods |
|---|---|---|---|---|
| Incumbent field, bulk (90 % of labels) | 0.009 | 0.135 | 0.246 | 0.293 |
| Incumbent field, lane bands (10 %) | 0.013 | 0.436 | 3.15 | 31.6 |
| Model + residual on the same 129 × 64 grid, bulk | 0.0003 | 0.004 | 0.039 | 0.032 |
| Model + residual, lane bands | 0.0005 | 0.041 | 1.43 | 31.2 |

Consequences for the catalog:

- **EXP-019's failure at 25 periods is mostly a lane-band failure.** Lane bands were at 0.44 % and the bulk at 0.135 %, which also misses 0.1 % but only just. With forced and free motion separated the bulk is at 0.004 %.
- **EXP-021–027 spent their refinement budget on the wrong problem.** Up to 1025 × 128 nodes, replay queues and early-insertion heuristics were tuned to hold a field whose bulk does not need refinement in better variables and whose lane bands cannot be held by refinement in any linear variable. ADR-017's replay spike and ADR-018's insertion-error problem both follow from growing the grid over time.
- **A region split was never tested.** Direct integration in declared resonance bands and fixed-grid reconstruction elsewhere is the obvious hybrid, and it needs no adaptive controller.
- **ASM-008 stays open, but its question changes** from "can adaptive grids keep up" to "how wide must the directly integrated bands be, and does the bulk remainder stay flat to 8000 periods".

A post-hoc extension to 400 periods with bands widened to ±0.015 (31 % of labels) gives bulk p99 of 0.004 / 0.008 / 0.017 % at 100 / 200 / 400 periods against 0.17 / 0.24 / 0.34 % for the incumbent field. The remainder is not flat: it grows linearly in time, as an along-track drift equivalent to a relative semi-major-axis error near 3e-8. RMS over signal stays below 0.05 %.

Limits: one seed, μ = 1e-5, 400 periods at most, positions only, and I wrote both the method and the test.

### 3.2 Reconstruction was judged against a target looser than the science gate

EXP-018–027 use p99 position error < 0.1 % of radius and RMS < 2 % of signal. The smooth-ring requirement is RMS < 1 % of signal, and the moon signal itself is only 10⁻⁴–10⁻³ of radius over most of the ring, so a 0.1 % position error can exceed the whole signal there. The archived brief noticed this ("position accuracy alone can hide erased structure") and added the signal metric, but the pass rule kept 2 %. Any successor should use the requirement's 1 %.

### 3.3 No symplectic corrector anywhere

Neither the CPU reference nor the GPU kernel applies a corrector (no occurrence of the term in `crates/` or `docs/`). The moon-response error at nominal 16 is 0.67 % against a 1 % gate, and it falls 2.77 % → 0.67 % when the step halves, which is the O(μh²) truncation signature. A corrector applied only at output, with its inverse applied to the initial state, removes that term to leave O(μ²h²) [E, Wisdom, Holman & Touma 1996] at no cost per step.

Why it matters beyond margin: the CPU f64 WH reference uses the same step, so every GPU-against-CPU comparison (A6, E1) is blind to this error by construction. ADR-013 already lists "the common split can still share bias" as a limit. A corrector does not fix aliasing onto step-size resonances, so it buys accuracy at 16 steps, not permission to go to 8.

### 3.4 Independent evidence stops at 2000 periods

A7 compares against RK4 for 256 tracers through 2000 periods. Beyond that, trust rests on CPU f64 WH with the same splitting and step, and on timestep convergence at the level of 0.001-wide bins. The lane amplitudes that ADR-013 calls approximate have no independent check at the horizon where they are quoted. This is cheap to close on the CPU: the probe's plain RK4 advanced 12,480 tracers through 400 periods at 2400 steps per period in minutes on four idle-priority threads (not timed precisely), and 256 tracers to 8000 periods is 40 % of that tracer-period count. RK4 at that step drifts too much for 8000 periods (8e-6 normalised by 400), so a higher-order scheme is needed, and the archive already contains a sixth-order composition integrator.

### 3.5 A6 measures two different errors with one number

The report already says band-mean e over 96 coherently librating tracers "depends on libration phase". The consequence is that a small error in libration frequency and an error in libration amplitude are indistinguishable in A6, though only the second changes what the lanes look like. A phase-free companion observable (per-tracer libration amplitude, or maximum e over a libration window) would say which one a candidate fixes. This supplements A6. It does not replace or relax it.

### 3.6 The million tracers are a noisy sample when they need not be

Labels are drawn at random. With 0.001-wide bins and 10⁶ tracers a bin holds about 3,300, so Poisson noise is 1.7 % per bin, and it sets the z-scores, the E1 χ² floor and the visual grain. Stratified or low-discrepancy labels are still "uniform in area" and cut radial-profile noise by an order of magnitude or more at the same N [D; quiet starts are standard in particle-in-cell and cosmological codes, not web-verified here]. That is physical detail per particle for free. It changes A1's noise model, so it must be a new declared fixture with its own controls, never a silent replacement.

### 3.7 The cost cap in the precision study is not tied to any requirement

EXP-032 admits candidates only at ≤ 1.5× baseline GPU time. The baseline is about 4000× above the release throughput target. A kernel in native f64 (available on this adapter per EXP-030) or two-float arithmetic at 4–8× cost would still clear the target by two to three orders of magnitude. The protocol does provide an opt-in precision mode for a costly pass, so nothing is lost, but the default choice it encodes is "fast unless proven cheap to fix". The vision says a *faster* mode should declare what it trades away, which reads more naturally with the trusted kernel as default. That is a product decision for Zach, not a finding.

### 3.8 The supported moon-mass range is undeclared

The lane validation, the step-resonance argument and A4 are all at μ = 1e-5. The viewer allows live mass edits. Two boundaries follow from scaling laws [E for the exponent]: the chaotic zone 1.3 μ^(2/7) reaches the ring's outer edge near μ ≈ 5 × 10⁻⁴, and the alias amplitude quoted as ≈ 10⁻³ in the report is (0.85)²⁸ ≈ 10⁻² at the outer edge. Neither is a failure today. Both mean the HUD should say when an edit leaves the validated domain, which ADR-014 does for encounters only.

### 3.9 Phase 3 alternatives omit the ring-specific ones

ADR-006 and ADR-019 list direct sums, trees, meshes and multipoles for mutual gravity. For a thin ring there are two established cheaper representations that the catalog does not name: streamline ("wire") self-gravity [E, Hahn & Spitale 2013], which shares its data structure with reconstruction, and local shearing patches for collisions and wakes [standard in ring dynamics, not web-verified here]. They should be registered as alternatives before a tree is built.

## 4. Predictions about EXP-032, recorded before reading its results

1. **Removing the trig bias alone (X-D) will not pass A8's ratio.** If what remains after X-D is an unbiased random walk, the ratio lands near √(8000/1000.37) = 2.83, still above 2. Only a scheme whose roundoff enters multiplied by the kick size (X-E), or compensated accumulation, or wider arithmetic can pass. The protocol predicts X-E has the largest gain on J8 and G. I agree and add the number: **G ≥ 2.5 for every candidate that leaves an O(10⁻⁸)-per-step random error in the Kepler invariants.**
2. **A6's per-tracer clause will be the last thing to pass,** and may not pass even for all64 against CPU WH if software and hardware transcendentals differ, because lane tracers amplify any per-step difference through libration. The protocol's floor run tests this. If all64 fails the per-tracer clause, the clause is measuring sensitivity, and §3.5's phase-free observable becomes necessary to interpret it.
3. **X-E will help EB (band eccentricity) as much as X-D,** because a state that the drift leaves untouched cannot be shrunk by a biased rotation. The protocol credits EB to X-D alone.

If 1 or 3 is wrong, my account of the error budget is wrong and the ranking in Stage 3 item 7 should be discounted.

## 5. Alternatives that look prematurely narrowed

Nothing in the catalog was dismissed unfairly. Three conclusions are narrower than their wording:

- **"Radial-only refinement fails" (EXP-021)** holds for the circular-reference displacement field. In separated variables the bulk needed no refinement at all through 100 periods.
- **"Starting sparse saves no total work if the same final grid is eventually required everywhere" (archived adaptive report)** is correct for that field and is the reason to change the field.
- **ADR-008, "Cartesian f32 rejected"**, is sound. The general lesson it supports is stronger than recorded: every error that enters at the size of the orbit instead of the size of the perturbation is fatal at long horizons, and the hardware-trig finding in EXP-031 is the same lesson again inside the drift.

## 6. Where an order of magnitude is actually available

| Opportunity | Size | Basis |
|---|---|---|
| Displayed tracers independent of integrated trajectories in the bulk | 10–100× more particles at fixed integration cost | Probe: bulk held on an 8k-node grid through 400 periods, with a slow linear drift [exploratory] |
| Integrated trajectories at N = 10⁶ | 3–10× fewer, not 100× | Only lane bands need direct integration; they are 10–31 % of labels depending on the declared width [probe] |
| Radial-profile noise at fixed N | 10× or more | Stratified labels [D] |
| Smooth-ring response accuracy at fixed step | ~10× | Output correctors [E] |
| Full-ensemble trust at f64 grade | qualitative | Lane bands are few enough to integrate in f64 on the CPU or in native GPU doubles; the bulk is where f32 already passes [D] |
| Lane bands reconstructed in resonant coordinates, with 10²–10³× time compression there | large, unproven | Andoyer model [E for the model, S for the application] |

What is **not** available: any gain from a different per-particle integrator at the first-challenge scale. The incumbent kernel is within a small factor of memory bandwidth and thousands of times past the target. Architecture A was my safe choice in Stage 1 and it is simply what the project already built and is already fixing.
