# EXP-048 · Incumbent defect: a GPU dispatch ending at a multiple of 2³² steps

Exploratory finding of EXP-047 Stage 0 W, 19 December 2026. Reported separately from EXP-047, as its [protocol](seek-performance-protocol.md#w--independent-verification-of-the-incumbent-2³²-wrap) requires. **No code or physics has changed.** Any fix touches the frozen `wh_polar` shader and is a separate decision.

## Finding

When an incumbent `RingSim::advance` dispatch ends exactly at a multiple of 2³², it executes **no drift and no closing kick**. It applies one unmatched opening half kick, and it writes the drawable outputs at the dispatch's start tick. The CPU clock still advances by the full step count, and the next dispatch continues from the unchanged residual state at the advanced clock.

The tracers' phase-clock motion jumps ahead correctly, but the epicyclic residual, moon kicks and diagnostics for the skipped steps are lost.

`cosmos_core::replay::dispatches` reproduces the same split. Replay therefore reproduces the defect faithfully, so bitwise agreement with the incumbent says nothing about this case.

## Cause

- `RingSim::advance` splits a batch where the u32 phase clock wraps, at `room = 2³² − step mod 2³²`. The first part therefore ends exactly at k₁ = m·2³².
- The kernel receives `k1 as u32 = 0` and `k0 as u32 > 0`, and iterates `for k in k0..k1`. The generated loop runs zero times, which shows the CubeCL range compiles to a `<` test. Because `k1 != k0`, the opening half kick is still applied.
- Any dispatch whose last step crosses a multiple of 2³² has `k1 as u32 = 0`. Changing only the host split cannot avoid this, so a fix needs the shader to loop over the wrapping step count, `k1 − k0` in u32.

## Evidence

`cosmos-bench seek-stage0 wrap` at 878e164 (`research/archive/EXP-047/stage0/wrap.json`). Setup:

- 1,024 tracers on the release fixture (seed 20261217).
- The GPU clock is placed so that a normal one-step dispatch ends at S₀.
- The independent reference is CPU f64 `WhTracers`, with Cartesian universal-variable Kepler drift and kicks. It shares only the moon's two-body solution with the GPU, and it starts from the GPU's Cartesian outputs at S₀.
- The run uses 16 steps under four batch schedules, at S₀ = 2³²−8 and at the control offsets 2³¹−8 and 2³⁰−8.
- Every run is repeated with the nominal moon (G·m = 1e-5) and with the moon edited to G·m = 1e-3 on both sides.

Results after 16 steps:

| S₀ | Moon | Schedule | GPU dispatches | Newton iterations per tracer (min–max) | max \|Δr\| vs reference | max \|Δv\| |
|---|---|---|---|---|---|---|
| 2³⁰−8, 2³¹−8 (controls) | 1e-5 | any of the four | 1–16 | 25–32 | 5.6e-6 – 6.3e-6 | 1.1e-5 – 1.2e-5 |
| 2³²−8 | 1e-5 | one 16-step batch (split 8 \| 8) | 2 | 10–16 | 1.3e-3 | 1.6e-3 |
| 2³²−8 | 1e-5 | sixteen 1-step batches | 16 | 23–30 | 2.3e-4 | 2.5e-4 |
| 2³²−8 | 1e-5 | 4 \| 4 \| 8 | 3 | 18–24 | 9.2e-4 | 1.0e-3 |
| 2³⁰−8, 2³¹−8 (controls) | 1e-3 | any | 1–16 | 31–40 | 5.8e-6 – 6.3e-6 | 1.1e-5 – 1.2e-5 |
| 2³²−8 | 1e-3 | one 16-step batch | 2 | 15–16 | 1.3e-1 | 1.5e-1 |
| 2³²−8 | 1e-3 | sixteen 1-step batches | 16 | 29–36 | 2.9e-2 | 3.3e-2 |

Per-boundary detail for the sixteen one-step batches with G·m = 1e-3:

- The GPU agrees with the reference to 6e-7 – 2e-6 through tick 2³²−1.
- The dispatch from 2³²−1 to 2³² adds no Newton iterations (13–14 before and after).
- Error jumps to 0.21 in the drawable output at 2³², and 1.2e-2 in the state carried into the next step.
- In the 8 | 8 schedule, the first dispatch adds zero iterations for eight claimed steps.

### Verdicts under EXP-047 W

| Check | Verdict | Reason |
|---|---|---|
| W1 | **fail** | Steps are claimed but not executed. |
| W2 | **fail** | The wrap error is 40–20,000 times the controls. |
| W3 | **not exercised** | No encounter occurred in these 16 steps. By reading only: `enc_first` stores `k + 1` as u32, so a first encounter at tick m·2³² − 1 is indistinguishable from the sentinel `u32::MAX` ("none"), and one at m·2³² reads 0. |
| W4 | **pass** | `dispatches()` gives the same splits as `RingSim::advance`, including the defective one. |

## Reach

A record reaches the defect only after 2³² steps. At 39.2 steps per moon period, that is about 1.09 × 10⁸ moon periods.

| Context | Time to reach 2³² steps |
|---|---|
| Viewer at 300 periods/s (its fastest speed) | about 101 h, or 4.2 days of continuous running |
| Normal 1 period/s | about 3.5 years |
| Every record, experiment and release claim so far | not reached: the longest is EXP-035's 8,000 periods, about 3.1 × 10⁵ steps |

Every Milestone 3 and Milestone 4A verdict is unaffected.

**Erratum in the EXP-047 protocol.** Its sentence "over four months of wall time at 300 periods/s" is wrong: it is about 4.2 days. No criterion depends on it.

This is the targeted 32-bit phase-wrap boundary check that `docs/RING-MILESTONES.md` asked for. Until now the wrap had been exercised only on the replay planner (`docs/OPUS-REPLAY.md`), never through the GPU kernel.

## Consequences and what is not done

- **EXP-047 V6** keeps its wrap case in the form the protocol fixes for a failed W: every candidate must issue the incumbent's exact `(k0, k1)` dispatch sequence across the wrap and reproduce its result bitwise. That is agreement with a defective incumbent, and every report will say so.
- **No fix in Milestone 4A.** Options for a separate decision, none of which is taken here:
  1. Loop on the wrapping step count in the shader. This changes the frozen kernel only on the defective path, but it is still a frozen-shader change, so it needs bitwise re-verification everywhere else and a decision.
  2. Refuse, in session and replay, any advance that would cross a multiple of 2³². This is a host-only guard that turns silent corruption into an explicit error.
  3. Publish a duration limit of fewer than 2³² steps per run.
- **ADR-009** (polar residuals with a wrapping turn clock) should cite this finding when it is next reviewed.

**Revisit** before any run longer than about 10⁸ moon periods, at any change to `wh_polar` or `RingSim::advance`, or when Zach decides between the options above.
