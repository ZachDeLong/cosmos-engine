# EXP-046 · When are resonance lane measurements quantitatively trustworthy?

Status: **pre-registered**. This protocol and the tooling it names (`45d992e`) were committed before any confirmatory run. Results, deviations and the decision go in a separate report. The pilot described below is exploratory; it informed the choices it is listed against and is never scored.

Related: [ring-lanes protocol](ring-lanes-protocol.md) and [report](ring-lanes.md) (EXP-013–017), [independent reference](independent-reference-protocol.md) (EXP-035), [input corrector](input-corrector-protocol.md) (EXP-038), [GPU corrector](gpu-corrector-protocol.md) (EXP-041), [milestone 2 results](../MILESTONE-2-RESULTS.md) (package F labels every deficit "exploratory").

## Question and prediction

The ring-lanes study showed the lanes are physical first-order resonances (2:1, 3:2, 4:3) and are not artefacts. It did not establish how precisely their properties can be measured. Milestone 2 therefore labels every lane number exploratory. This study asks when five lane properties, measured from simulation state, are quantitatively trustworthy to a stated tolerance:
- lane depth;
- lane width;
- lane centre;
- tracer eccentricity;
- radial density.

The conditions are the tracer population, bin width, epoch, moon mass, static or edited moon, integrator step and arithmetic. The study also separates physical resonance structure from integration artefacts.

**Smallest effects that matter (tolerances τ).** The study tests these tolerances; it does not estimate the smallest attainable error.

| Metric | Definition (below) | τ |
|---|---|---|
| `core` | Binning-free core deficit | 0.03 (absolute) |
| `min` | Deepest binned deficit | 0.03 (absolute) |
| `centre` | Lane centre | 5×10⁻⁴ (half the protocol bin) |
| `width` | Full width at half depth | 20% of the seed-mean width of that cell |
| `e_peak` | Peak mean eccentricity by initial radius | 5% of the seed-mean value |
| `e_peak_r` | Location of that peak | 5×10⁻⁴ |
| `e_core` | Mean eccentricity of the core tracers | 5% of the seed-mean value |
| `density` | Deficit D_i in each bin | 0.03 (absolute) |

The 5% eccentricity tolerance is the band-mean tolerance of ring-lanes A6/A7. The "seed mean" is the mean over the four held-out seeds of the CPU 16-step runs at 250,000 tracers.

**Predictions, scored as written:**

- **H1 · CPU systematics are small.** For `core`, `centre` and `e_core`, in every scenario at every epoch up to 2000.29, neither WH16 truncation (16 against 32 steps) nor WH16 against the independent Gauss–Radau reference shows an error above τ/2 (no outcome **Fail**). At most 10% of these cells are **Unresolved**.
  - Basis: EXP-035 found WH16 p99 |Δa|/a of 2.5×10⁻⁵ at 8000 periods. Ring-lanes A4 found lane positions within 0.001 across 16, 32 and 64 steps.
  - Falsified by any Fail, or by more than 10% Unresolved.
- **H2 · Depth is sampling-limited at CPU sizes.** At 250,000 tracers, `core` is not sampling-trusted (σ > τ/2) for at least one lane in every scenario. For every cell at epochs ≥ 1000.37, the population that σ ∝ N^(−1/2) says is needed for `core` lies between 2×10⁵ and 2×10⁶ per seed.
  - Pilot-informed: the pilot gave 3.3–5.6×10⁵ at 10⁵ tracers on the development seed.
- **H3 · The binned minimum depends on the bin.** For `min` at the protocol bin (0.001 against 0.0005), the binning comparison is Fail or Unresolved in at least half of the cells at epochs ≥ 1000.37. `core` is not affected, because it is binning-free.
  - Pilot-informed: lanes are 2–8 protocol bins wide.
- **H4 · Physical structure.**
  - F1 existence, F2 location and F5 mass ordering pass.
  - Artefact checks F3 and F3b find nothing. F4 lists the step-alias radii F3 covers.
- **H5 · Exact identities.** F6 (control) and F7 (edit identity) pass.
- **H6 · Calibration.** For every metric, the bootstrap uncertainty is calibrated by the seed scatter (F8).
- **H7 · GPU f32 (Windows, see below).** For `core`, `centre` and `e_core` in every static scenario at epochs up to 2000.29, the paired GPU − CPU comparison (G) passes.
  - Basis: post-hoc E1 found f32 against f64 differences of 0.12–0.42% in the eccentricity profile at 2000 periods or earlier.

**Affected records.** Nothing is decided automatically. ASM and ADR records stay as they are, and no ADR is planned. If H1, H5 and H6 hold, together with G from Windows, a follow-up may propose relabelling chosen lane numbers in the milestone 2 inspection panel from "exploratory" to "measured within τ". That proposal would be bounded to the trusted cells (population, epoch range and binning-free metrics) and needs its own review. A6 and A8 stay failed as recorded.

## Fixture and controls

**Physics.** This is the ring-lanes model:
- G = 1, planet GM = 1, moon on a circular orbit at a = 1.
- Massless coplanar tracers at uniform surface density in [0.55, 0.85].
- Planar restricted three-body problem with no softening.
- Time is in base moon periods T₀ = 2π/√(1 + 10⁻⁵). An epoch P is step16 = round(P·T₀/Δt₁₆) at Δt₁₆ = (inner-edge period)/16. Refined steps use step16·2^k at Δt₁₆/2^k, which is the identical f64 time (tested).

**Fixture** (`cosmos_reference::lane_depth::fixture`):
- At the nominal mass q = 10⁻⁵, this is the engine's `ring_fixture` itself.
- Other masses use a circular moon written in the planet frame. Their tracer planet-centred states are bitwise those of the nominal fixture (tested), so every scenario and seed shares one matched population.
- The first n tracers of a seed's fixture are its n-tracer fixture, so nested populations are prefixes.

**Scenarios.**

| ID | Moon |
|---|---|
| S-2.5 | Static q = 2.5×10⁻⁶ |
| S-10 | Static q = 10⁻⁵ (nominal) |
| S-40 | Static q = 4×10⁻⁵ |
| E+ | Nominal, then mass edit to 4×10⁻⁵ at step16(1000.37) |
| E− | Nominal, then mass edit to 2.5×10⁻⁶ at step16(1000.37) |

Edits follow the engine's semantics: tracers are untouched, and the moon's orbit restarts from its state with the new mass (`WhTracers::set_perturber_gm`, as `CpuRing` applies a recorded edit; tested).

**Seeds.**
- Held-out (confirmatory): 4600000011, 4600000023, 4600000037 and 4600000041. None appears anywhere in the repository before this study (checked with grep at registration).
- Development: 20261217. It was used by the ring-lanes study and this pilot, and is never scored.

**Epochs.**
- 500, 1000.37, 1250.29, 2000 and 2000.29 base moon periods, plus 0 (the control radii).
- S-10 also runs to 4000.61, which is convergence-only because the reference stops at 2000.29.
- 2000 against 2000.29 is the stroboscopic pair.
- Edited scenarios are measured at the same absolute epochs: 1000.37 is the edit tick (state unchanged), and 1250.29, 2000 and 2000.29 are 250, 1000 and 1000 periods after it.
- Every compared measurement is at an identical simulation time on an identical tracer population.

**Runs** (CPU f64 Wisdom–Holman, `cosmos_reference::wh::WhTracers`, unchanged):

| Set | Seeds | Tracers | Steps per inner orbit | Purpose |
|---|---|---:|---|---|
| Main | 4 held-out | 250,000 | 16 | Values, nested sampling at 31,250 / 62,500 / 125,000 / 250,000, binning, stroboscopic, calibration |
| Ladder | 4600000011 | 250,000 | 32 | Truncation, all five scenarios |
| Ladder 64 | 4600000011 | 100,000 | 64 | S-10 only, second-order check (reported) |
| Control | 4 held-out | 50,000 | 16, massless moon | F6 |
| Reference | 4600000011 | Lane-window tracers of the first 100,000 (S-10) or 50,000 (others) | Gauss–Radau, ε_b = 10⁻⁹ | Independent reference |

**Independent reference** (`research/reviews/lane-depth-001/reference`):
- It includes the EXP-035 Gauss–Radau modules unchanged (path includes with `#[rustfmt::skip]`; FREEZE.md hashes rechecked at the run).
- Static scenarios integrate the restricted problem with the analytic circular binary.
- Edits integrate planet, moon and tracer together as point masses and switch the moon's G·m at the edit time, with no Kepler solver and no planet-centred frame.
- Tracers are those with |r₀ − r_res| ≤ window(q_max) + 0.012 for a first-order resonance. The 0.012 margin is pilot-informed: tracers inside a lane window started up to 0.0095 outside it.
- Verification on 48 tracers per check:
  - V-R1: three-body without an edit equals the analytic binary to 10⁻⁷ in r and e.
  - V-R2: ε_b 10⁻⁹ against 10⁻¹⁰ agree to 10⁻⁷ in r, for S-40 and E+.
  - V-R3: after the edit, the integrated planet–moon separation follows the restarted Kepler orbit to 10⁻⁶.
- V-R1–V-R3 must pass before reference comparisons are scored. The evaluator reads `verify.json` from the reference directory; if it is missing or failed, every reference outcome is "not measured".
- The pilot verification on the development seed passed with margins of 10²–10⁵ (`research/reviews/lane-depth-001/pilot/verify.md`).

**Controls.**
- The control radius of each tracer is its initial radius. A massless moon leaves circular Kepler orbits at their radius.
- F6 tests this on separate massless-moon runs.
- No tuning used the held-out seeds.

## Observables

All observables come from the planet-centred state:
- r is the planar radius.
- e is the osculating eccentricity about the planet (μ = 1). It is stored as f32; its rounding is below 10⁻⁷ relative.
- Windows are centred on r_res(q) for the mass in effect at the epoch. The window half-width is w(q) = 0.006·max(1, (q/10⁻⁵)^(2/3)), which is 0.006 at q ≤ 10⁻⁵ and 0.0151 at 4×10⁻⁵. The scaling is pilot-informed: lanes and their shoulders were about twice as wide at 4×10⁻⁵.
- Bin widths b are 0.0005, 0.001 (protocol), 0.002 and 0.004 over [0.55, 0.85). The 0.001 bins equal `lanes::bin_of` exactly.

| Metric | Definition |
|---|---|
| `core` | N_on(\|r − c\| < 0.001) / N_off(\|r_off − c\| < 0.001) − 1. Binning-free. |
| `min` | The smallest per-bin deficit D_i = N_on,i/N_off,i − 1 among bins whose centres lie within w(q) of c. |
| `centre` | Parabolic vertex through the minimum bin and its neighbours. Undefined if the minimum is at the window edge or D_min ≥ 0. |
| `width` | Distance between the half-depth crossings (D = D_min/2) left and right of the minimum, by linear interpolation between bin centres. Undefined if either crossing is outside the window. |
| `e_peak`, `e_peak_r` | Largest mean e among initial-radius bins in the window, and its parabolic vertex. |
| `e_core` | Mean e of tracers with \|r₀ − c\| < 0.001. Binning-free. |
| `density` | D_i for every bin more than 0.002 inside the ring edges. |

Binned metrics are reported at all four widths. Binning-free metrics have no bin width.

**Uncertainty.** A Poisson bootstrap with 200 replicates (100 for the smaller nested populations):
- Replicate k weights fixture slot s by Poisson(1), drawn from a hash of (k, s).
- Every run of a population sees the same weights in the same replicate, so differences between runs are bootstrapped paired.
- σ is the replicate standard deviation.
- A metric undefined in more than 5% of replicates is not trusted.

## Criteria fixed before the run

**Comparisons** (paired, identical tracers and times; Δ = run A − run B; s = 4/3 for 16 − 32 steps, the Richardson factor for second order (EXP-035 R2), else 1):

| Outcome | Rule |
|---|---|
| **Pass** | U = s·(\|Δ\| + 2σ_Δ) ≤ τ/2, and the metric is defined in ≥ 95% of replicates |
| **Fail** (error shown) | s·(\|Δ\| − 3σ_Δ) > τ/2 |
| **Unresolved** | Otherwise |

For `density`:
- Pass needs the 99th percentile over bins of U_i ≤ τ/2.
- Fail needs some bin with s·(|ΔD_i| − 4σ_i) > τ/2. The 4σ per-bin threshold keeps the family-wise rate to a few percent over ≤ 600 bins.

The 3σ and 4σ thresholds are pilot-informed: at 2σ, the maximum over bins flagged noise.

| Kind | Runs compared | Where |
|---|---|---|
| T (truncation) | WH16 − WH32 on the main population | Seed 4600000011, all scenarios and epochs |
| R (reference) | WH16 − Gauss–Radau on the reference population | Epochs ≤ 2000.29; density in the lane windows |
| B (binning) | m(b) − m(b/2), the same run | b = 0.001, 0.002, 0.004. At b = 0.0005, binning is unverifiable and the cell can only be "trusted-at-larger-n" |
| P (stroboscopic) | m(2000.29) − m(2000), the same run | Applies to every epoch of that scenario |
| G (GPU) | GPU f32 WH16 − CPU WH16 on the main population | Windows |

**Sampling (S).** At each nested N:
- σ_N is the worst σ over seeds, multiplied by √(χ²/dof) if F8's χ²/dof exceeds 1.5.
- S passes at N if σ_N ≤ τ/2. For `density`, the worst-seed median over bins of σ(D_i) must be ≤ τ/2.
- n_needed = 250,000 · (2σ₂₅₀ₖ/τ)² is reported.

**Trust rule (CPU verdict)** per scenario, epoch, lane, metric and bin width:

| Verdict | Condition |
|---|---|
| **trusted** | S passes at some CPU N; T and R are Pass; B (binned metrics) and P are Pass |
| **trusted-at-larger-n** | T and R are Pass, but S fails at 250k, or B or P is only Unresolved, or the bin is 0.0005 |
| **convergence-only** | As trusted, at 4000.61, where R is not available |
| **not-trusted** | Any Fail; T or R Unresolved or not measured; or undefined in > 5% of replicates |

**GPU verdict** (Windows data):
- **trusted-gpu** requires all of these:
  - CPU T and R Pass;
  - G Pass for every seed;
  - S at some GPU N;
  - B (binned metrics) and P Pass on the large GPU runs.
- **trusted-gpu-convergence-only** is the same, beyond 2000.29.
- Otherwise not-trusted, or not-measured without GPU data.
- This is the pre-registered inference rule: systematics are established on the CPU at 250k, f32 effects by G at 250k, and statistics on the large GPU runs.

**Checks** (pass or fail as written):

| ID | Check | Passes if |
|---|---|---|
| F1 existence | Static scenarios, each lane, epochs ≥ 1000.37 | `core`/σ < −5 in every seed |
| F2 location | Static scenarios, each lane, epochs ≥ 1000.37 | Seed-mean `centre` at b = 0.0005 is within 5×10⁻⁴ + 2σ_mean of r_res(q) |
| F3 no unexplained feature | Every scenario, seed and epoch: z = (entered − left)/√(entered + left) per protocol bin, outside w(q) of every tabulated resonance (all orders, `lanes::resonances`, for each mass the scenario uses) | \|z\| < 5 everywhere |
| F3b no timestep feature | The same bins, paired D(16) − D(32) | \|Δ/σ\| < 5 |
| F4 alias radii | Lists the 16-step alias radii (`lanes::step_alias_radii`, j ≤ 60) that fall in F3's bins | Passes with F3 |
| F5 mass ordering | Each lane, epochs ≥ 1000.37, protocol bin: seed-mean `e_core` and `width` strictly increase from S-2.5 to S-10 to S-40 | Each step exceeds 2σ |
| F6 control | Massless moon, every seed and epoch | ≤ 10⁻⁵ of tracer-epochs change their 0.0005 bin, and max \|r − r₀\| ≤ 10⁻⁹ |
| F7 edit identity | E+ and E− at epochs ≤ 1000.37 | Bitwise equal to S-10 |
| F8 calibration | Per metric: pooled χ²/dof of the four seeds' values about their mean, in units of the mean bootstrap variance (protocol bin and binning-free; epochs ≥ 500; CPU) | 0.67 ≤ χ²/dof ≤ 1.5 |
| V-R1–V-R3 | Reference verification (above) | As stated |
| V-C completeness | Reported, not gated | Main-run tracers outside the reference population that are inside a lane window |

**Physical against numerical.**
- A lane feature is physical structure if:
  - it moves with the resonance radius and grows with mass (F2, F5);
  - it is unchanged by the step (T);
  - it is reproduced by a method sharing none of the Wisdom–Holman formulation (R);
  - it is present in held-out seeds (F1).
- A feature is a numerical artefact if:
  - it appears away from every tabulated resonance (F3);
  - it changes with the step (F3b, T);
  - it differs between f32 and f64 (G);
  - it differs from the reference (R).
- Step aliases j(n − n_m)Δt = 2πk need j ≥ 27 at 16 steps (ring-lanes P7). One alias (0.6287, j = 39) lies inside the 2:1 window, where T decides.

**Missing values, failures and stopping.**
- A missing run or snapshot makes its comparisons "not measured", and the cell not trusted.
- A Kepler drift failure fails the run (`run.json` records it), and that run's cells are not trusted.
- Outliers are not removed. Repeated measurements are not averaged across epochs.
- Where criteria disagree, a cell is trusted only if every applicable criterion holds.
- **Stopping rule:** one confirmatory pass. The suites are resumable, so a crash or interruption is resumed with the same command and recorded as a deviation. No run is repeated to change an outcome, and no threshold changes after the run.
- **Compute budget:** about 2.5 h of CPU WH and 2.3 h of Gauss–Radau on an 8-thread Apple M2. Evaluation is under 30 min.

## GPU requirements (Windows, coordinated)

The Mac runs everything CPU-side. Windows owns every GPU measurement.
1. **Producer.** A Windows-owned file, for example `crates/cosmos-bench/src/lane_depth_gpu.rs`, writes `lane_depth::Snapshot` files:
   - `r` is the f64 of the f32 polar radius r0·(1 + dr), the milestone 2 D contract.
   - `e` comes from `lanes::elements` on the f64 conversion of the f32 Cartesian outputs.
   - Slots run 0..N, and epoch 0 is included.
   - It uses `lane_depth::fixture(n, seed, q)`, the default `wh_polar` kernel at 16 steps, edits applied at the same step boundary, and the same epochs (S-10 also to 4000.61).
2. **Runs.** `gpu-<main run name with n2000000>` for the four held-out seeds and five scenarios at N = 2,000,000. The paired G comparison uses each run's 250,000-tracer prefix.
3. **V-G1.** For one seed and scenario, a separate 250,000-tracer GPU run must equal that prefix bitwise. Tracers are independent, so the prefix stands in for the paired run.
4. **Disk.** About 32 MB per snapshot, about 4.4 GB in total.
5. **Evaluation.** Run `cosmos-bench lane-depth evaluate confirm --dir <CPU runs> --reference <reference runs> --gpu <GPU runs> --out …`. Either machine can run it once the snapshots are copied; the CPU runs are about 0.8 GB.
6. **Scope.** GPU timings are not part of this study. Do not change the kernel, and do not promote experimental solvers.

## Reproduction and reporting

From a clean checkout at the registration commit or later (tooling `45d992e` plus the registration commit's evaluator change; the reference workspace builds `--offline`):

```sh
cargo build --release --locked -p cosmos-bench
./target/release/cosmos-bench lane-depth suite confirm --out target/exp-046/confirm
(cd research/reviews/lane-depth-001/reference && cargo build --release --offline &&
 ./target/release/lane-depth-reference verify --seed 4600000011 --out ../../../../target/exp-046/confirm-ref &&
 ./target/release/lane-depth-reference suite --out ../../../../target/exp-046/confirm-ref)
./target/release/cosmos-bench lane-depth evaluate confirm --dir target/exp-046/confirm \
  --reference target/exp-046/confirm-ref --out target/exp-046/confirm-eval/report.json
```

The pilot is `lane-depth suite pilot` and `evaluate pilot` on the development seed; its report is in `research/reviews/lane-depth-001/pilot/`.

Reporting:
- Each run records revision, dirty state, threads, wall time and cost (`run.json`).
- Archive the evaluation report (JSON and Markdown), the run records and the verification under `research/archive/EXP-046/`. Raw snapshots (about 1 GB) stay outside Git, and the archive gives the command that regenerates them.
- Record results, deviations, exploratory follow-ups (`exploratory` in the report: edited moon against the static moon of its new mass, at the same time and at the same age) and the decision in separate files.
