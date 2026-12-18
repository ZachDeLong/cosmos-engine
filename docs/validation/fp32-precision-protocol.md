# FP32 drift: pre-registered precision experiment

Status: **pre-registered** (2026-12-18), committed before any experiment below
was run. Follows [ring-lanes.md](ring-lanes.md), where the GPU f32 polar
Wisdom–Holman kernel failed A6 (agreement with CPU f64 WH) and A8 (Jacobi
drift growth) at 8,000 moon periods. Those failures stay recorded as they
are; nothing here re-labels them.

## Question

Which parts of the f32 polar kernel produce the long-horizon error, and can
any modification remove enough of it to pass the **unchanged** A6 and A8
thresholds at an acceptable GPU cost?

A6 and A8 are used exactly as defined in
[ring-lanes-protocol.md](ring-lanes-protocol.md):

- **A6:** subset band mean e within 5% (or 2×10⁻⁵) of CPU f64 WH at every
  snapshot, and per-tracer |Δa|/a < 10⁻⁴ for 99% of the 256-tracer subset.
- **A8:** GPU median relative Jacobi drift < 10⁻⁶ and p99 < 10⁻⁵ at every
  snapshot; median at 8,000 ≤ 2× median at 1,000.37; CPU f64 WH median < 10⁻⁸.

The code that evaluates them is reused unchanged.

## Known before the experiment (pilot facts)

Two probes were run while designing this protocol. Both are reported in the
results.

1. The adapter (RTX 5060 Ti, Vulkan) exposes `SHADER_F64`, and CubeCL
   kernels with native f64 arithmetic compile and run on it.
2. GPU f32 `sin` and `cos` are hardware approximations. On [−π, π] the
   absolute error is up to 3.4×10⁻⁷, about 10× f32 rounding. The norm is
   biased: the mean of sin² + cos² − 1 is −1.5×10⁻⁷. The error grows with
   the argument: 2×10⁻⁵ near 150 rad and 3×10⁻⁴ near 1,500 rad. `atan` is
   within 1.6×10⁻⁷ relative.

## Fixture

- **Main configuration (G1):** ring fixture, seed 20261217, moon at a = 1,
  16 steps per inner orbit, 10⁶ tracers.
- **Snapshots:** the original six, in moon periods: 500, 1,000.37, 2,000,
  4,000.61, 8,000 and 8,000.29.
- **Screening set S:** 32,768 tracers. These are the 256 A6 subset tracers
  plus 32,512 drawn uniformly (RNG seed 7) from the remaining seed-20261217
  tracers.
- **Reference:** CPU f64 WH on S from the exact f64 initial conditions.
  WH tracers are independent, so the 256 A6 tracers get bit-identical
  references whether integrated alone or within S.

## Components

The kernel's arithmetic is split into six components. The first five are the
ones named in the request. Parameter rounding is added because the baseline
rounds per-tracer constants to f32 inconsistently.

| Id | Component | What it is in the baseline kernel |
|---|---|---|
| C | Orbital clock | u32 turn counter (turn₀ + k·rate). Angle formed from its top 24 bits (`>> 8`), i.e. truncated to 2π/2²⁴ ≈ 3.7×10⁻⁷ rad. |
| P | Phase accumulation | φ += Δz + corr in f32. φ is the longitude offset from uniform motion; it grows without bound for tracers whose mean motion differs from their circular rate. |
| V | Velocity update | u += a_r·Δt/v_c and w += a_t·Δt/v_c in f32. |
| D | Kepler drift | Residual Kepler solve: Newton iteration, hardware sin/cos/atan, and reconstruction of (δr, u, w) in f32. |
| K | Perturbation kick | Tracer angle θ = clock + φ, hardware cos/sin of θ, moon direct and indirect acceleration from the f32 ephemeris. |
| I | Parameters and initial state | r₀, v_c, h and Δt/v_c, and the initial u and w, rounded to f32. The clock rate is rounded from f64 h while the drift uses f32 h. |

## Part 1: attribution (lab kernel)

A lab kernel computes in f64 registers. Each component has a compile-time
switch:

- **f32 mode:** inputs are cast to f32 and the baseline's f32 code runs,
  with hardware transcendentals.
- **f64 mode:** the same algorithm runs in f64, with software sin/cos/atan
  (fdlibm polynomials) and an exact f64 uniform-motion angle instead of the
  u32 clock.

Outputs are f64 Cartesian, so the lab metrics carry no f32 readback floor.

**Runs (16):**

| Run | Configuration | Role |
|---|---|---|
| all32 | Every component f32 | Must reproduce the baseline kernel. Checked bitwise; any difference is reported and all32 is then used as the attribution baseline. |
| all64 | Every component f64 | Floor run. |
| inj-X (×6) | All f64 except X in f32 | Injection: X's contribution in isolation. |
| res-X (×6) | All f32 except X in f64 | Rescue: what fixing X alone recovers. |
| inj-CK, res-CK | C and K switched together | C and K jointly set the kick angle. |

**Metrics.** All computed on S against the CPU f64 reference.

| Metric | Definition |
|---|---|
| J8 | Median relative Jacobi drift at 8,000 |
| G | J8 divided by the median at 1,000.37 |
| EB | max over bands {3:2, 4:3, control} and snapshots of \|ē_GPU/ē_CPU − 1\|. Bands on S: \|r₀ − r_res\| ≤ 0.002 for 3:2 and 4:3; control > 0.01 from every listed resonance. |
| AP | p99 of per-tracer \|Δa\|/a at 8,000 |
| Δλ | p50 and p99 of per-tracer longitude difference at 8,000 (reported, not scored) |

- **Excess** of a run: M(run) − M(all64).
- **Share** of component X for metric M: excess(inj-X) / excess(all32).
- X is **dominant** for M if its share is ≥ 50% and **negligible** if < 10%.

**Predictions:**

| Component | J8 | EB | AP |
|---|---|---|---|
| C clock | negligible | negligible | negligible |
| P phase | < 50% | negligible | **dominant** |
| V velocity | 10–50% | negligible | < 50% |
| D drift | **dominant** | **dominant** | < 50% |
| K kick | negligible | negligible | < 50% |
| I parameters | negligible | negligible | 10–50% |

The predictions rest on these estimates:

- **C:** the clock error is bounded and enters only the kick position.
- **P:** |φ| reaches O(10–100) rad for resonant tracers, where the f32 ulp is
  about 10⁻⁵ rad.
- **V:** u and w are rounded at ulp(10⁻²) ≈ 10⁻⁹ per step.
- **D:** the biased hardware sin/cos norm shrinks e by about 7.5×10⁻⁸ per
  rotation, roughly 2% over 3.1×10⁵ steps.
- **K:** kicks are about 10⁻⁶ per step, so relative errors of 10⁻⁷ are
  negligible.
- **I:** f32 parameters set a fixed mean-motion offset of about 3×10⁻⁸.

Further predictions:

- **Additivity:** the six injection excesses for J8 sum to within a factor 2
  of the all32 excess.
- **Floor:** all64 agrees with CPU f64 WH to J8 ≤ 2× the CPU WH median, and
  AP ≤ 10⁻⁵.

## Part 2: candidate modifications

Each candidate changes one component and is applied to the baseline alone
first. All are f32 kernels unless marked otherwise. They are written as
compile-time options of one new kernel. The baseline `wh_polar` stays
untouched as the immutable comparison. The new kernel with every option off
must reproduce it bitwise; this is checked by a test.

| Id | Kind | Component | Change | Extra memory per tracer |
|---|---|---|---|---|
| X-I | algebraic | I | Consistent constants: the clock rate is derived from the f32 h the drift uses; Δt/v_c is precomputed in f64 | 0 B |
| X-C | algebraic | C, K | Integer-anchored kick angle: φ's whole clock units are folded into the turn count at evaluation time; octant reduction from the integer; polynomial sin/cos on [−π/4, π/4] | 0 B |
| X-P | algebraic | P | Phase folding: whole clock units of φ are moved into a per-tracer u32 turn offset every step, so the stored φ stays below one unit | 4 B |
| X-Pk | compensated | P | Kahan/TwoSum accumulation of φ | 4 B |
| X-V | compensated | V | TwoSum kick accumulation of u and w. The drift consumes the low parts once. | 8 B |
| X-D | algebraic | D | Drift trigonometry by angle addition: per-tracer (sin h, cos h) chosen as the f32 pair with smallest norm error, polynomial sin/cos of the small Δz, polynomial atan for small arguments, hardware fallback outside range | 8 B |
| X-E | algebraic | D, V | Kepler-invariant state (Δi, e cos E, e sin E, φ) instead of (δr, u, w, φ). The drift leaves Δi = r₀/a − 1 untouched (Kepler energy is exact under the drift); kicks update Δi and the e-vector by exact increment formulas. | 0 B |
| X-M | mixed f64 | chosen by Part 1 | Lab-kernel configurations with the dominant component(s) in f64 and the rest f32, timed as implemented | f64 state: +16 B |

**Not done.** No candidate uses the Jacobi constant. Jacobi is not enforced
or projected onto, and it is not used to choose a step. It stays an
independent diagnostic. X-E stores the Kepler energy, which the full system
does not conserve: kicks change it through the same force law.

**Predictions:**

- **Largest single gains:** X-D on EB; X-P (or X-Pk) on AP; X-E on J8 and G.
- **Little effect:** X-I and X-C (< 25% on every metric).
- **X-V:** < 20% gain, because the drift rebuilds u and w every step and
  discards the compensation.
- **Combination X-I + X-C + X-P + X-D + X-E:** passes A8. Whether it passes
  A6's per-tracer clause is not predicted, because resonant libration may
  amplify any per-step difference. The all64 lab run shows what is reachable.

## Part 3: cost

| Measure | Definition |
|---|---|
| GPU time | Device time per tracer-step from timestamp queries. 10⁶ tracers, 2,048-step dispatches, 10 timed dispatches after 2 warm-up, median of 3 repetitions. |
| Memory | Persistent bytes per tracer on the device |
| Viewer | The existing 1080p bench (interactive and stress scenarios), baseline and strongest candidate, same session |

## Part 4: selection, combination and the full rerun

1. **Screening.** Each candidate alone gets a full G1 seed-20261217 run to
   8,000.29, which gives A6, A8 and the Part 1 metrics on S. It also gets the
   GPU time measurement. The baseline kernel is screened the same way. This
   must reproduce the published A6 and A8 numbers to three significant
   digits; that is the reproducibility control.
2. **Helpful.** A candidate is helpful if it reduces at least one of J8
   excess (over CPU WH), EB or AP by ≥ 25%, worsens none by > 25%, and costs
   ≤ 1.25× baseline GPU time.
3. **Combination.** Combine all helpful candidates. Where two address the
   same component (X-P / X-Pk), keep the better of the two. Then run
   leave-one-out ablations of the combination.
4. **Strongest candidate.** Among all screened configurations at ≤ 1.5×
   baseline GPU time:
   - the cheapest one that passes both A6 and A8;
   - else the cheapest that passes A8;
   - else the one with the lowest G.

   Mixed-precision (X-M) configurations are eligible only under the same
   cost bound.
5. **Full rerun.** The complete ring-lane validation (G0–G3, CPU WH and RK4
   references, A1–A9) is rerun with the strongest candidate. One additional
   unseen seed, **90210417**, is added to G1/G0. A6 and A8 are evaluated for
   seed 20261217 exactly as before, and for the unseen seed with the same
   procedure on its own 256-tracer subset and CPU references. A1 must hold
   across all four seeds.

## Decision rule

- **Accuracy pass:** A6 and A8 pass for seed 20261217 and for the unseen
  seed, and A1–A5, A7 and A9 still pass.
- **Cost acceptable:** GPU time ≤ 1.5× baseline. The viewer stress scenario
  still reaches 100 periods/s with zero limited frames, and its p99 frame
  time is ≤ 1.5× baseline.

| Outcome | Action |
|---|---|
| Accuracy pass and cost acceptable | Adopt as the default ring kernel. |
| Accuracy pass but too costly | Keep the baseline default. The candidate becomes an opt-in precision mode. |
| Accuracy fails, but the candidate is no worse than baseline on every A6/A8 measurement, improves J8 excess or EB by ≥ 3×, and costs ≤ 1.2× | Adopt as default, with A6/A8 recorded as still failing. |
| Otherwise | Keep the baseline, document the findings, and proceed to encounter handling. |

Thresholds are not adjusted after the runs. Deviations from this protocol
are listed in the report.
