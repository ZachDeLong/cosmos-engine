# EXP-040 Part D: post-hoc clarification

**Post hoc, not scored.** This note was added on 2026-12-18 at `c9b1970`. It changes no pre-registered result or threshold, and no sealed file:
- `docs/validation/encounter-symmetric-d.md`
- `results.md`
- `extras.json`
- `posthoc/posthoc.md`

The per-event numbers come from `extras.json` → `part_d` (83 events). Codex independently reproduced the fixture finding in §1. It is verified here by recomputing the fixture's initial state from a clean copy of HEAD.

## 1. The non-finite corrected event is unbound at initialisation

The report says one deep C pass "failed outright, because its sub-drifts reach the unbound encounter region". Its table says "a deep C pass whose corrector window reaches the encounter". Neither describes what happened.

**The event is fixture `C d=0.05 κ=3 s=+1`.** Its initial state comes from `fixtures_v3()`, at t = 0, with the tracer taken relative to the planet and GM_planet = 1.

| Quantity | Value |
|---|---:|
| r | 18.31193 |
| \|v\| | 0.499166 |
| Specific orbital energy | **+0.0699744** (positive) |
| Inverse semimajor axis 1/a | **−0.13994875** |
| Moon distance | 1274.96 r_H |

The orbit is hyperbolic about the planet from the first instant. The fixture is designed at a 0.05 r_H closest approach with 3 × the moon's escape speed, prograde. That puts its planet-frame speed above the local escape speed. Integrating back 30 time units then carries it out to r ≈ 18.

**What Part D recorded:**
- `t_trig = 0`: the flagged span containing the reference event starts at step 0.
- `handoff_rh = 1274.96`.
- It is the only one of the 83 events with `t_trig = 0`. Every other event hands off at 5.01–8.95 r_H.

**Why the corrected result is non-finite:**
- At k = 0, neither WH16 nor WH1024 takes a step, so their D1 and D2 are trivially 0.
- `corrected_wh` starts with the corrector C(+1). Its first drift calls `kepler_drift`, which returns `Unbound` for positive energy. The code maps that to NaN, so the corrected entry is non-finite (`null` in the JSON).

So this is a domain failure of the elliptic Kepler drift, at initialisation and 1275 r_H from the moon. It says nothing about the corrector's validity near the Hill sphere. The event belongs outside Part D's domain, not among the corrector's failures.

**The two corrector "1"s in the report are this same event.** Both compare ∞ against 0:
- "D2 > 1e-3: corrected 1" in the Part D table;
- "Events where corrected is worse than WH16: 1" in the post-hoc handoff split.

The report's bullets "one deep C pass failed outright" and "one event is worse than plain WH16" therefore describe one event, not two.

## 2. D1 and D2 on the 82 finite events

**D1** is the position error at the trigger divided by d_ref. Corrected WH16 is lower than WH16 on **all 82** finite events.
- Medians: 9.3e-5 for WH16 against 4.6e-7 corrected.
- Per-event improvement: 2.0× to 2,600×, median 189×.

**D2** is the d_min error of D_ref started from the bulk state, divided by d_ref.
- Medians: 2.6e-5 for WH16 against 2.1e-6 corrected (median per-event ratio 7.4×).
- Maxima: 4.1e-4 for WH16 against 1.2e-4 corrected. Both are within S1's 10⁻³.
- Corrected is lower on 77 events and **higher on five**:

| Event | Handoff (r_H) | D2 WH16 | D2 corrected | Corrected / WH16 | D1 WH16 → corrected |
|---|---:|---:|---:|---:|---|
| C d=0.1 κ=3 s=−1 | 5.23 | 2.12e-5 | 6.54e-5 | 3.08 | 2.96e-3 → 1.45e-3 |
| S 1472 | 5.01 | 9.96e-7 | 2.23e-6 | 2.24 | 9.27e-5 → 4.44e-7 |
| S 4016 | 5.18 | 1.32e-6 | 1.85e-6 | 1.40 | 8.44e-5 → 3.70e-7 |
| S 1552 | 5.21 | 9.80e-5 | 1.19e-4 | 1.21 | 4.80e-4 → 1.10e-5 |
| S 720 | 5.22 | 1.10e-4 | 1.12e-4 | 1.02 | 4.36e-4 → 1.02e-5 |

D1 improved on all five, by 2× to 210×, yet D2 got worse. D_ref's own error (`ref_start_err`) is at most 1.2e-10, far below these differences. This note does not establish why a smaller state error at the trigger can give a larger d_min error.

## 3. Full-window validity: a hypothesis, still untested

The concern remains that corrected WH loses accuracy when its operator window reaches near the moon. The window is the corrector's sub-drifts and kicks around the trigger state, where the perturbation expansion is not small. That concern is a **hypothesis**. Part D does not test it:
- The only event attributed to it (§1) is out of domain for an unrelated reason.
- Every other event hands off at 5 r_H or more.
- Part D never records how close the corrector's window comes to the moon.

The five D2 worsenings all hand off at 5.01–5.23 r_H. They are among the 26 events below 5.25 r_H, and none of the 56 events above it got worse. That cut was chosen after looking at the data, so this is hypothesis-generating only. Handoff distance is also confounded with approach geometry.

Testing the hypothesis needs a separate, pre-registered experiment. It would control the handoff distance, including below 5 r_H, and record the window's minimum moon distance. No such experiment has been started or assigned an ID. Separately, neither WH nor the corrector can drift a tracer that is unbound from the planet. That limit is unrelated to encounters.
