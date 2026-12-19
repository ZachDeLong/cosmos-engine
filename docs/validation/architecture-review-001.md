# Cosmos architecture review 001 · A reproducible ring

18 December 2026 · Review of `e6f0413673aeb2459aac2ea1cf2b2d1fd4abdf01` · [Decision](../../decisions/ADR-031.json) · [Delivery plan](../RING-90-DAYS.md)

**Build the first complete experiment around the existing direct GPU solver.** A user should be able to save a ring, change the moon's mass, close the application, replay the run at another display rate, and compare it with a control at the same physics tick. Today the interactive viewer is a working demonstration. A reproducible release, blanket 8,000-period accuracy, and unrestricted encounter handling remain unqualified.

This is a synthesis of the committed [research catalog](../../research/CATALOG.md), sealed reports and source at the revision above. It covers EXP-001 through EXP-042, ASM-001 through ASM-012 and ADR-001 through ADR-030. No new solver or measurement is presented. Untracked review drafts and unseen EXP-042 cases are outside the review. Historical links to living files refer to the audited revision.

## What to keep, what to withhold

| Evidence | What it supports | Decision for the demo |
|---|---|---|
| EXP-001–004, ADR-002–004 | Seeded, hashed initial states and independent CPU double-precision checks. The Plummer case is a force snapshot. | Keep CPU reference physics independent from the GPU implementation. Preserve the Rust toolchain split. |
| EXP-005–006, ADR-005–006 | [Shared drawing](../../baselines/phase0b.md) passed the nonzero-offset pixel test. The all-pairs kernel was measured separately. | Retain vertex pulling on the shared allocation. A driver capture remains open. One million massless tracers carry no mutual gravity. |
| EXP-007–010, ASM-004–005 | At 16 steps per inner orbit, the [polar sweep](../../baselines/phase1-gpu-wh.md) reports 0.673% signal error for the million-tracer case on a 1,024 sample over ten moon periods. | Keep planar polar residuals, a wrapping phase clock and fixed-step Wisdom–Holman. Keep Cartesian float as a negative control. |
| EXP-011–012, ASM-010 | [Viewer](../../baselines/phase2a-viewer.md) reached roughly 100 periods/s at 1080p with no flagged encounters. One interactive run recorded a maximum of 859 ms. | Sufficient reason to prioritize playback. Repeat the longer release test and report stalls. |
| EXP-013–017, EXP-035, ASM-006–007 | [Attribution](ring-lanes.md) supports 2:1, 3:2 and 4:3 resonances. A7 covers an independent subset through 2,000 periods. A6 and A8 failed. [E1](ring-lanes/e1-results.md) is post-hoc. WH16 shares truncation error with the GPU. | Identify resonance locations. Label quantitative depth, phase and drift separately by horizon and population. Never show a general accuracy badge. |
| EXP-018–027, ASM-008–009, ADR-016–018, ADR-030 | [Sealed reconstruction](../../research/reviews/independent-001/periodic-orbit/RESULTS.md) missed all three decision criteria. GPU economics were modelled. | Integrate every tracer. Replaying a saved command sequence is independent of reconstructing selected tracers from history. |
| EXP-028–029, ADR-010–011 | [Regression tests](../../crates/cosmos-gpu/tests/ring.rs) bound split and edit errors on limited fixtures. Flags detect tested exceptions. | Extend the existing edit path. Flagged events remain unresolved. |
| EXP-030–032, EXP-038, EXP-041, ASM-011 | [Precision study](fp32-precision.md) identified drift errors. X-D+X-E cost 1.34×. [CPU correctors](../../research/archive/EXP-038/RESULTS.md) improved phase markedly. [GPU follow-up](../../research/experiments/EXP-041.json) missed G1 and G2 at 8,000.29 periods. | Keep `wh_polar` as default and X-D+X-E opt-in under ADR-024. Keep the corrected 12-step result experimental. |
| EXP-033–034, 036–037, 039–040, 042, ASM-012 | The [encounter track](../encounter-status.md) qualified reference cases and rejected every production candidate so far. | Keep moon dragging off. Maintain separate point-mass and absorbing fixtures. No silent fallback. |

### Precision policy

Freeze the existing comparator and historical gates. For a future successor, report three matched differences on the **same tracer IDs at the same epochs**. Compare GPU to the same CPU map for representation error, CPU map to independently converged Gauss–Radau for truncation, and GPU to Gauss–Radau for total error. Compute differences per tracer before summarizing. Percentiles cannot be subtracted to decompose error. EXP-038 found a WH16 p99 of 1.257e-5 on 304 tracers and 2.54e-5 on the 256-tracer subset of the same run.

Allow FULL16 as an additional CPU comparator after validation against that independent reference. Do not replace the historical reference or turn a failed CPU clause into a GPU pass. Separate tests of the CPU reference, GPU implementation and physical claim in future protocols. A mass edit ends the fixed-parameter epoch. Jacobi drift may be inapplicable even after resetting a baseline if the new orbit is eccentric. No blanket validation of edited populations follows from the circular run.

## Three gaps between the viewer and a saved experiment

1. **Playback can change the calculation.** [Clock::plan](../../crates/cosmos-viewer/src/sim.rs) groups whole steps by wall time. [RingSim::advance](../../crates/cosmos-gpu/src/ring.rs) permits split half-kick rounding. A seed and an edit tick alone do not specify the executed arithmetic. Store the actual nonzero advance lengths for faithful playback, along with the ordered commands. Separately stress different grouping with predeclared tolerances. A command-only export can be offered later if those tests justify it.
2. **An edit can change the meaning of an old warning.** The [polar kernel](../../crates/cosmos-gpu/src/wh.rs) accumulates minimum distance across dispatches. The [HUD](../../crates/cosmos-viewer/src/hud.rs) divides the retained minimum by a Hill radius computed with the current mass and unit separation. After a prior flag, switching the moon off can divide by zero. This is a source-level risk. Test it with a flagged run, a mass change and a zero-mass edit while paused. Display run-wide minima in simulation length units with a “since reset” label first. Show Hill units only when the contributing epoch and positive normalization are known.
3. **Throughput evidence is shorter than the release test.** [Viewer benchmark](../../crates/cosmos-viewer/src/bench.rs) takes three 20-second samples per scenario. [Release requirements](../SCIENTIFIC_REQUIREMENTS.md) call for five 30-second trials after warm-up. Keep the historical suite unchanged and add a separately named release procedure. The 0.83 ms figure covers drawing. It excludes the work needed to resolve encounters.

## Proposed boundaries for a saved run

Keep the existing crate graph. The first reusable unit is a headless run record and a tick planner, with no window, GPU handle or wall clock.

| Owner | Owns | Contract |
|---|---|---|
| `cosmos-core` | Versioned input description, commands, integer tick ranges, validation | Reuse [state_hash](../../crates/cosmos-core/src/hash.rs) for the generated initial state. Preserve its field order. Validate the run description separately. |
| `cosmos-gpu` | Resident state, ephemeris upload, edits, dispatch and compact summaries | Keep the current buffers and kernel. Report applied boundaries. No per-frame tracer readback or second simulation copy. |
| `cosmos-viewer` | Input, camera, wall-clock budget, file actions and warnings | Submit intentions. Display time interpolation never changes an authoritative tick or a recorded command. |
| `cosmos-reference` and `cosmos-bench` | Independent oracles and headless comparisons | Consume the same fixture and commands. Keep CPU and GPU implementations separate. Record machine and revision alongside results. |

### Minimum replay contract to implement

- **Header.** Schema and fixture-generator versions, seed, count, initial-state hash, units, masses, orbit parameters, force model, timestep, kernel and options, and warning policy. Preserve exact floating-point bits for restart inputs. Include revision, backend and driver in the run receipt. Reject incompatible input instead of silently substituting defaults.
- **Body.** Starting from tick zero, write ordered successful mass changes with before/after values and nonzero advance lengths. A change at tick `k` occurs after completing `k` steps and before advancing again. Record the accepted value after UI coalescing. Equal-tick edits preserve application order. Include paused and terminal edits. A reset starts a fresh run. An invalid edit leaves the old state and log intact.
- **Replay.** Validate counts, ordering, bounds, terminal tick, initial hash and supported format before simulation. Use checked integer arithmetic. Replay from the fixture with the original grouping. A frame may consume several complete batches or wait for the next one. Never split a recorded batch in faithful mode. Respect the existing internal phase-clock wrap. A seek can replay from zero. This format does not promise fast resume or bitwise equality across hardware.
- **Evidence.** Compare the command stream, tick and epoch exactly. Compare physics at common completed boundaries using declared tolerances. Sample physical positions and velocities in validation mode, never interpolated pixels. A diagnostic read must not introduce extra dispatch splits. Record missing samples or invalid states as failures. Keep save files separate from sealed benchmark evidence.

## ADR-029 review outcome

**Keep solver selection deferred.** Do not waive S8, RV1 or end-to-end bulk limits. Absorption is a separate physical scenario under ADR-026. A successful absorbing run cannot count as a pass for a point-mass fixture. Preserve observer-only status for the exact-cubic certificate. Its bridge to physical trajectories remains unproved.

| Candidate | Useful evidence | Reason to withhold |
|---|---|---|
| D, E and C | [D/E](encounter-options.md) and [C](encounter-option-c.md) isolate accuracy, switching and cost. D is the cost control. | D fails reversibility. E and C missed eligibility. D at eight batched steps reached 31 ms p99 in the [frame test](encounter-symmetric-d-performance.md), which used synthetic writeback. |
| DG-R2 | [EXP-040](encounter-symmetric-d.md) passes RV1 on the registered fixtures. | 39 of 4,096 point-mass cases fail S8. Zero observed mismatches in the post-hoc band test leave the unseen rate uncertain. |
| DS | [EXP-042](encounter-sundman.md) recovered 39/39 known failures. The [clarification](encounter-sundman-clarification.md) reports 4,213 successful round trips with matching subdivision and one failure. | T1 and T2 fired. 24.6 ms for one CPU step at 4,096 simultaneous encounters exceeds 16.7 ms before drawing. Stages 2 and 3 were skipped. No unseen confirmation or DS frame result exists. |

**First separate the reasons for leaving WH.** The [corrected handoff failure](../../research/archive/EXP-040/posthoc/part-d-clarification.md) began unbound at tick zero near 1,275 Hill radii. The same fixture failed DS at step 18 near 1,071 Hill radii. Enlarging a close-approach radius cannot make an unbound orbit eligible for the elliptic drift.

A later design should record separate facts for invalid input or trial, unbound motion, potential close passage, and optional corrector validity. Multiple facts can apply together. An invalid trial leaves the path uncertified. A future router must either propagate from the last valid physical state with a validated method covering all applicable conditions, or report unresolved. Never feed mapping coordinates directly into a physical solver. Preserve the original state until a candidate step succeeds. This is a design constraint for future work, not a rollback feature in the current GPU kernel.

A general unbound-capable method and a deep-only DS candidate merit comparison only once the demo is reproducible. A new switch creates another reversibility boundary. Require both directions, real re-encoding and writeback, independent deflection and closest-approach checks, the original gates, and a new pre-registered cost test. No new experiment is authorized by this review.

## Where the architecture should grow

Keep stable tracer labels, units, tick-indexed events and force-model identity in the run format now. Before adding backreaction, specify which system owns conserved quantities and record transfers between bodies, escaping material and heat. Compare contact-only, gravity-only and combined patches with small independent references, as proposed in the [physical scalability review](../../research/reviews/physical-scalability-001/11-experiment-ladder.md). An interacting patch will need synchronized force epochs. Keep its count separate from the one-way tracer count. Defer fixed-point storage, a generic operator framework, persistent worlds and the game until a measured workload requires them.

Revisit this recommendation if faithful playback cannot meet its predeclared error budget, the supported scenario routinely leaves WH's domain, or long-run evidence disqualifies an observable the demo requires. In those cases narrow the advertised experiment and reopen the affected decision. A higher frame rate alone cannot clear any accuracy gate.
