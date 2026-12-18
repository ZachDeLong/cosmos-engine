# EXP-033 · Close-encounter validation suite

Status: **pre-registered** (2026-12-18). Committed before the reference is
built or any encounter fixture is run.

This protocol fixes four things before any encounter solver exists:

- the encounter fixtures;
- the independent CPU f64 reference and the criteria it must meet to be
  trusted;
- the baseline measurements of the current Wisdom–Holman (WH) paths;
- the acceptance criteria any future encounter solver will be held to.

It does not choose a solver. Solver selection and implementation are left to
architectural review ([encounter-architectures.md](../encounter-architectures.md)
once written). Each future solver gets its own experiment ID that cites this
protocol.

## Question and prediction

Can we measure close-encounter outcomes accurately enough to judge a GPU
encounter solver, and how wrong is the current WH split through encounters?
The current split is a Kepler drift about the planet with moon kicks, and it
only flags encounters.

**Affected records:**

- **ADR-014:** detect close approaches before automating fallback.
- **ADR-007:** fixed-step WH for the smooth ring.
- **ASM-004:** a central Kepler drift dominates.
- **ASM-007:** a Jacobi invariant is available.
- **EXP-029:** encounter flags.

The plan's rule that unrestricted moon dragging stays disabled until a solver
passes Part S remains in force.

**Predictions:**

- **P1.** CPU f64 WH at the production step error (16 steps per inner orbit)
  exceeds the Part S bounds for every fixture whose closest approach is below
  1 Hill radius (r_H). It meets them for grazing fixtures with |b| ≥ 4 r_H.
- **P2.** WH outcome errors fall as Δt² while d_min ≳ v_rel·Δt, then
  plateau. Even 1,024 steps per inner orbit fails S1 or S2 for
  d_min ≤ 0.1 r_H.
- **P3.** The existing GPU flag catches every fixture that comes within
  3 r_H in the reference. It works by linear closest approach between step
  endpoints, against the 3 r_H radius. Its estimated d_min is too large by
  more than 10% when v_rel·Δt > d_min.
- **P4.** The reference passes R1–R5.

## Fixture and controls

### Units and model

- G = 1; planet mass 1; moon mass m = 10⁻⁵ (q = 10⁻⁵); moon semi-major
  axis 1.
- Hill radius r_H = (q/3)^(1/3) ≈ 0.01494. Hill velocity v_H = r_H·Ω ≈ 0.01494.
- The planet and moon are point masses on their mutual Kepler orbit:
  circular unless stated, starting at moon longitude 0.
- Tracers are massless and planar. No softening anywhere.
- Frame: barycentric inertial. Osculating elements are planet-centred, with
  μ = G·m_planet.

### Families

Fixture definitions live in code as `cosmos_reference::encounter::fixtures()`.
That module's tests check the generated IDs and counts against the tables
below.

**G · grazing shear encounters (14 fixtures).**

- Each tracer starts on a circular planet-centred orbit at a = 1 + b·r_H, with
  b ∈ {±1.8, ±2.0, ±2.2, ±2.5, ±3.0, ±4.0, ±6.0}.
- It starts at relative longitude π (opposition), so one conjunction occurs
  near T_syn/2.
- The run lasts one synodic period, T_syn = 2π / |n(a) − n_moon|.

**C · designed close encounters (20 fixtures).**

- At the design time t_c the tracer sits at the moon plus d·r̂, where r̂ is the
  moon's radial unit vector. Its velocity is the moon's velocity plus
  s·κ·v_esc(d)·θ̂, where v_esc(d) = √(2Gm/d), θ̂ is the prograde tangential
  unit vector, and s = ±1.
- Parameters: d ∈ {1.0, 0.5, 0.2, 0.1, 0.05} r_H, κ ∈ {1.2, 3.0}, s ∈ {+1, −1}.
- The fixture's initial state comes from integrating that state backward
  30 time units with the reference.
- The run lasts 60 time units, so t_c is at 30.
- Because κ > 1 relative to the moon, t_c is a periapse in the moon's
  two-body approximation.

**F · fast flybys (8 fixtures).**

- Built like C, but with an absolute relative speed v_rel ∈ {0.1, 0.3}, about
  7 and 20 v_H.
- d ∈ {0.2, 0.5, 1.0, 2.0} r_H; s = +1; ±10 time units.

**R · repeated encounters (34 fixtures).**

- **Horseshoes:** b ∈ {0.5, 1.0} r_H, starting at opposition.
- **Chaotic ensemble:** 32 tracers at b = 2.0 r_H, with initial relative
  longitude π + 0.01·k rad for k = 0…31.
- Duration: 2,000 moon periods.

**S · simultaneous crossing (4,096 tracers; reference on a fixed subsample of
256).**

- Tracers are uniform in a ∈ [1 − 4 r_H, 1 + 4 r_H], excluding
  |a − 1| < 0.3 r_H.
- Each one's relative longitude is chosen so that, under unperturbed shear,
  it reaches conjunction at t = 50.
- The run lasts 100 time units. RNG seed 33.
- The subsample is the tracers with index ≡ 0 (mod 16).

**X · crossing eccentric moon (256 tracers).**

- The moon orbit has e = 0.15, so its pericentre at 0.85 crosses the
  tracers.
- Tracers are circular planet-centred orbits, uniform in a ∈ [0.80, 0.95],
  at longitudes from RNG seed 34.
- Duration: 5 moon periods.
- No Jacobi constant exists here (ASM-007 does not apply).

**Controls.** Every family is also run with the moon massless (G·m = 0).
Outcome changes must then vanish to roundoff; this catches errors in fixture
construction and observables.

### Observables

| Id | Observable | Definition |
|---|---|---|
| O1 | Closest approach | Every local minimum of the tracer–moon distance below 3 r_H, as (t_min, d_min). Located to 10⁻¹² relative in time by bisection on (r − r_m)·(v − v_m) with the integrator itself. |
| O2 | Element change | Δa and Δe: planet-centred osculating elements at the window end minus those at the start. |
| O3 | Deflection (F) | Angle between the tracer's moon-relative velocity at the window start and at the window end. |
| O4 | Final state | Position and velocity at the window end. |
| O5 | Jacobi | Relative change in the circular-moon Jacobi constant across the window (G, C, F, R, S). |
| O6 | Repeated sequence (R) | Ordered list of O1 minima and Δa after each. |

## Part R · Reference qualification

The reference is an independent CPU f64 integrator of the full three-body
problem: planet, moon and massless tracer, with planet and moon integrated
numerically too. It shares only the force law, masses and fixture
definitions with the production code. It does not use the WH split, the
Kepler solver or `TwoBody`.

Two methods run each fixture:

1. **Primary:** adaptive Gragg–Bulirsch–Stoer with polynomial extrapolation,
   at tolerances 10⁻¹⁰, 10⁻¹² and 10⁻¹⁴.
2. **Second:** adaptive Dormand–Prince 5(4) at tolerance 10⁻¹³.

The non-chaotic fixtures are families G, C and F, the two R horseshoes, and
the S and X subsamples. The R chaotic ensemble is compared only as a
distribution.

| Id | Criterion | Bound |
|---|---|---|
| R1 | Self-convergence. Primary at 10⁻¹² against 10⁻¹⁴ on O1–O4 for every non-chaotic fixture. | ≤ 10⁻⁹ relative or 10⁻¹² absolute, whichever is larger (d_min, Δa, Δe, angle in rad); ≤ 10⁻⁹ in final position relative to r and velocity relative to v |
| R2 | Independent agreement. Second method against primary at 10⁻¹⁴, same observables and fixtures. | ≤ 10⁻⁸ relative or 10⁻¹¹ absolute, whichever is larger |
| R3 | Invariants at 10⁻¹⁴. Jacobi relative drift over each circular-moon window; integrated moon–planet separation against the analytic circular orbit. | Jacobi ≤ 10⁻¹¹; moon ≤ 10⁻¹⁰ |
| R4 | Analytic limits (sanity, wide bounds). F deflection against the two-body hyperbola, θ = 2·atan(Gm/(d·v²)). G at \|b\| = 6: Δe against the Hill result 2.24·q·(a/Δa)². | Within 10% (F); within 20% (G, \|b\| = 6) |
| R5 | Fixture construction. A forward run from a C or F initial state reproduces the designed state at t_c. | Within 10⁻⁹ relative |
| R6 | Controls. Massless-moon runs. | \|Δa\|, \|Δe\| ≤ 10⁻¹²; no O1 events from the moon |

If any of R1–R6 fails, the reference is not trusted for the failing family.
No Part B or Part S claim may use that family until a revised reference
passes under a new record.

## Part B · Baselines of the current paths

These are measured against the qualified reference. They are reported only,
with no pass/fail, but they are the numbers any solver must beat.

- **CPU f64 WH** (`cosmos_reference::wh::WhTracers`): 16, 32, 64, 128, 256 and
  1,024 steps per inner ring orbit. 16 steps gives Δt ≈ 0.16018.
  - O1 is estimated as the minimum step-endpoint distance, refined by
    linear closest approach between endpoints. That is the flag's own
    estimator.
  - O2–O5 are measured at the window end.
- **GPU frozen `wh_polar`** at 16 steps for families G, C, F, S and X: final
  states, Jacobi, the flag and its minimum distance.
- **Detection:** for each method, every reference O1 event below 3 r_H must
  show up as a flagged tracer. Misses and false alarms are counted.

Reported per family and per distance class (d_min/r_H in ≥ 2, 1–2, 0.5–1,
0.2–0.5, < 0.2):

- median and max error of each observable;
- the convergence slope of CPU WH errors against Δt.

## Part S · Acceptance criteria for a future encounter solver

These are fixed now and applied unchanged to any solver experiment that
cites EXP-033. Each is computed against the qualified reference at the
solver's production setting, with the solver's own arithmetic, for example
GPU f32.

| Id | Criterion | Population | Bound |
|---|---|---|---|
| S1 | Closest approach | G, C, F events with d_min ≥ 0.05 r_H | \|d_min − d_ref\| / d_ref ≤ 10⁻³ |
| S2 | Deflection | G, C: Δa and Δe. F: angle. | \|Δa − Δa_ref\| ≤ 10⁻²·\|Δa_ref\| + 10⁻⁸; \|Δe − Δe_ref\| ≤ 10⁻²·\|Δe_ref\| + 10⁻⁷; \|θ − θ_ref\| ≤ 10⁻²·θ_ref + 10⁻⁶ rad |
| S3 | Jacobi through encounters | G, C, F, S (circular moon) | Median per-tracer \|ΔC/C\| ≤ 10⁻⁷; max ≤ 10⁻⁶ |
| S4 | Repeated encounters | R horseshoes: each turnaround in 2,000 periods. R chaotic ensemble. | Horseshoes: turnaround d_min and time within 1%. Ensemble: two-sample KS on final Δa, p ≥ 0.01, with mean \|Δa\| within 10% |
| S5 | Timestep convergence | G, C, F | Errors fall at the solver's declared order, fitted slope ≥ declared − 0.5 over ≥ 3 refinements, with no plateau above the S1/S2 bounds |
| S6 | Detection | All fixtures | Zero missed reference events below 3 r_H; each is triggered before the tracer is within 2 r_H. False alarms reported. |
| S7 | Non-encounter equivalence | Tracers whose reference distance stays > 3 r_H | Bitwise identical to the solver's non-encounter path (the default ring kernel), or a documented equivalence bound |
| S8 | Robustness | All fixtures plus all 4,096 S tracers | Zero non-finite states and zero solver failures |
| S9 | Cost | S at 4,096 simultaneous encounters, embedded in the 10⁶-tracer ring | Reported only: added device time per encounter step and worst frame time |

The X family is the moon-dragging regime. It is assessed only with S1, S2
(Δa and Δe), S6 and S8, because no Jacobi constant exists there.

## Handling rules

- A fixture whose reference fails R1–R6 is excluded from Parts B and S for
  that family, and the exclusion is reported.
- Chaotic trajectories (the R ensemble) are never compared one trajectory at
  a time.
- A non-finite value or a solver failure counts as a failure of every
  criterion for that fixture.
- Missing events are counted as misses.
- Thresholds are not changed after observing data. A changed bound needs a
  new ID.

## Reproduction and reporting

- **Code:** `cosmos_reference::encounter` (fixtures, both integrators,
  observables) and `cosmos-bench encounter --out-dir DIR` (Parts R and B).
  Built from a committed revision; the output goes to
  `research/archive/EXP-033/`, never to a tracked baseline.
- **Results:** recorded in a separate results file with the producer commit,
  hardware, toolchain and wall times. EXP-033 moves to its observed status
  for Parts R and B. Part S verdicts belong to later solver experiments.
