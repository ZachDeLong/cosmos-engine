# Cosmos · Reproducible ring milestones

Proposed sequence, 18 December 2026 · [Architecture review](validation/architecture-review-001.md) · [Long-term plan](PLAN.md) · [ADR-031](../decisions/ADR-031.json)

**The demo ends with a comparison.** Run a cold ring with and without a moon from the same tracer labels. Mark the three predicted resonances. Change the moon's mass, save the experiment and replay it on a different frame schedule. Inspect what changed, at which tick, and which measurements remain trustworthy. A second person must be able to reproduce it from the file and the same build.

Advance when the evidence is ready. Reorder or split the work when a new finding changes the priority. Track progress by the next passing demonstration. The current build has live controls and screenshots. It does not yet provide this workflow. No solver change is required to begin.

## Next: the sandbox (21 December 2026)

Zach's direction: **sandbox first.** The viewer is the product. `cosmos-bench` and the study records remain the research tool, in the same repo, on the same physics and run files. New physics is built when it makes the sandbox better.

1. **Throw the moon.** Built 21 December 2026: forward orbits only, exploratory ([design and results](MOON-THROW.md), [ADR-038](../decisions/ADR-038.json)).
2. **Scale push.** Far more massless tracers on one desktop GPU. Aim for 50 million; 100 million is a stretch. Built 21 December 2026: about 80 fps on average at 50 million and 40 at 100 million, with one 50-million trial just over the 60 fps p95 limit ([design and results](SCALE-PUSH.md), [ADR-039](../decisions/ADR-039.json), [ceiling test](../research/notes/scale-ceiling.md)).
   - Split the work into several dispatches. One dispatch stops at about 8.4 million, and 10 million refuses to start.
   - Draw tracers straight into the image on the GPU instead of one sprite each, with brightness that adjusts to the count.
   - Cut memory per tracer, now about 108 bytes.
   - Run files stop at 16,777,216 tracers, so the format limit must rise.
   - Starting point: 8.38 million ran at about 60 fps, with 1.2 ms per physics step, 6.7 ms drawing and slowest frames of 40 to 70 ms. This was one rough try on an RTX 5060 Ti with other work running. It is not a qualified result.
3. **Sandbox release.** A downloadable build, presets, clear limits on screen and the REBOUND comparison.
   - Made bigger on 21 December 2026, because one ring and one moon is too little to play with. **Several moons are in the first release** (Zach). Also planned, pending a design: different starting rings, real-world presets and better visuals.
   - Several moons change the physics code and the run files, so they need their own accuracy checks.
4. **Collisions and self-gravity** in a small patch, with its own model, reference and particle count.

The encounter solver stays parked until something needs it.

## Milestone 1 · Save and replay a real experiment

| Order | Owner | Deliverable | Exit check |
|---|---|---|---|
| 1 | A · core | A versioned run record, reader, validator, tick planner and small golden files. Start with a human-readable format and explicit bit patterns for exact inputs. | Load → write → load preserves all fields. Reject malformed lengths, invalid masses, unsupported versions, duplicate order numbers, tick overflow and wrong fixture hashes before dispatch. |
| 1 | B · validation | A fixture table and independent expected timeline. Reuse the two existing GPU regressions as anchors. Add pause, zero-step, edit and reset cases. | The expected schedule comes from a hand-derived table. Show the first divergent tick for an intentionally shifted edit. No graphics dependency for this check. |
| 2 | Windows integrator | Connect the shared planner to `Clock` and a headless bench path. Record actual accepted edits and completed advances. Expose save/load with explicit paths and visible errors. | Save, quit, reload in a fresh process and compare at matched boundaries. Opening a bad file leaves the running experiment intact. |
| 3 | Windows integrator | Run the same file with scripted slow, fast and irregular presentation. Compare faithful playback and deliberately regrouped advances separately. | Exact tick, command, epoch and terminal-state metadata. Publish numerical differences, warning counts, first divergence and hardware. Keep a failing file as a regression. |

**First test card.** Use [the existing edit test](../crates/cosmos-gpu/tests/ring.rs) with 512 tracers, seed 12, the nominal 16-step kernel and an edit from nominal mass to 6e-5 at tick 150. Save at tick 400. The expected sequence is advance 150, apply one edit, advance 250. At the edit boundary tracer positions and velocities are unchanged. The CPU comparison must retain the existing maximum relative position error below 5e-6. Separately keep the seed-11 split test and its absolute bound below 1e-6. Neither limit certifies a new duration or population.

**Before scaling up**, commit a protocol for new accuracy claims. Include independent position and velocity checks, matched phase, the no-moon control, a held-out seed and a held-out edit schedule. Choose tolerances by observable before opening results. Exercise the 32-bit phase wrap through a targeted boundary fixture. Preserve the existing historical comparators.

## Milestone 2 · Make the comparison visible

| Work | Owner | Acceptance |
|---|---|---|
| Paired scenarios | A | A fixed-moon run and a no-moon control share tracer labels, epochs and sample membership. A replayed mass edit has an unedited twin. Identify any differing source state explicitly. Sequential playback is sufficient. |
| Timeline and overlays | B | Show tick, epoch, mass changes, pause and reset. Toggle resonance guides on the nominal ring. Suppress or relabel guides after edits invalidate the nominal prediction. Match plots at physics ticks, independent of camera motion. |
| Diagnostics | Windows integrator | Preserve the count of unresolved events. Label the closest approach since reset in length units. Test a flagged trajectory followed by changing and removing the moon while paused. No stale Hill conversion, infinity or claim of resolution. |
| Accuracy report | Validation owner | For every displayed numerical claim identify the observable, sample, duration, control, comparator and pass/fail/unknown. Flag unsupported trajectories. Treat edited epochs separately. No accuracy inference from a plausible image. |

**Design the screen around the experiment.** Keep the ring central. A small transport bar controls run, step and replay. Put the control and edited radial profiles on shared axes with the selected tick visible. Put seed, kernel, hardware, timing and model limits in an expandable inspection panel. Generate profiles from a validation snapshot or a measured reduction. Avoid streaming all tracer states to the CPU each frame.

**Comparison demonstration.** A reviewer opens a run, locates its intervention, replays it and identifies the control without reading the source. Record unresolved issues before adding presentation polish. If no scripted edit has validated quantitative accuracy, ship the comparison internally as exploratory and keep the release claim on the fixed-moon control.

## Milestone 3 · Qualify the largest passing configuration

**Result, 19 December 2026.** Pre-registered as EXP-044/EXP-045 ([protocol](validation/release-qualification-protocol.md)) and run on release candidate e10a02c ([results](validation/release-qualification.md), [ADR-032](../decisions/ADR-032.json), provisional). Accuracy and the retained interactive floors pass at 10k, 100k and 1M; stress passes everywhere; seeking passes only at 100k. Full release: 100,000 tracers. Limited interactive release: 1,000,000 tracers with published seek limits. **ADR-032 accepted on 19 December 2026; milestone 3 is complete.** Every qualification boundary and limit in the results stands: this machine and display only, the ten-period smooth case only, edited epochs exploratory, A6/A8 failures preserved.

**Deferred engineering work** (recorded at acceptance, not started; items 1–3 change seek behaviour and need a new protocol and seek re-qualification):

1. A fixed per-batch overhead in the seek scheduler (10k seek frames).
2. GPU-resident restoration of the starting state on backward seeks (1M fixture-rebuild frame).
3. Larger replay batches, subject to numerical validation (regrouping changes the last bits; 1M seek rate).
4. The upload-counter overflow across ring rebuilds in the qualification harness.
5. Reliable per-process GPU memory instrumentation.

**Milestone 4A result, 20 December 2026.** EXP-047 took up items 1, 2, 4 and 5 under a pre-registered protocol ([plan](MILESTONE-4A-PLAN.md), [results](validation/seek-performance-stage2.md)). Item 3 stayed excluded. The frozen seek path A′+A+B+D+F is fully qualified at 10k, 100k and 1M. **[ADR-033](../decisions/ADR-033.json) was accepted on 20 December 2026: all three scales are full-release configurations, superseding ADR-032's configuration**, and A′+A+B+D+F is the viewer's default seek path (`--seek-candidates incumbent` keeps the Milestone 3 path). The Milestone 3 boundaries still apply, and the confirmation's limits are recorded in ADR-033. The EXP-048 wrap defect stays open.

**Session limit, 20 December 2026.** [ADR-035](../decisions/ADR-035.json) was accepted after EXP-050 ([run 1](validation/phase-wrap-guard-results.md), which failed on the limit message's visibility, and [corrective addendum 1](validation/phase-wrap-guard-addendum-1-results.md), which passed). No session runs past step 4,294,967,294 (2³² − 2), about 1.1 × 10⁸ moon periods or 4.2 days at 300 periods/s. The viewer stops there with a notification and the run stays usable. This **mitigates** the EXP-048 wrap defect; the kernels still contain it. A recording has a separate limit of 2²⁴ events, which it reaches first at 360 Hz (after about 13 hours at 300 periods/s).

**Future UI polish** (recorded, not started):

- At 1280×720 the limit notification covers part of the "4:3 resonance" label in the 3D scene. Labels could avoid the notification, as they already avoid the timeline.

The original plan below is kept unchanged.

1. **Freeze a candidate.** Record source revision, build flags, device, driver, backend, units, fixture version, seed, input hash, kernel, timestep, run format and active interactions. Use separate output directories. Publish checksums, failure logs and a reproduction command with the package.
2. **Check accuracy first.** Start with 10k, 100k and 1M massless tracers. Measure each advertised scale. Apply the [scientific requirements](SCIENTIFIC_REQUIREMENTS.md), including the ten-period smooth case and matched control. Keep resonance attribution separate from quantitative trust. Report the original A6/A8 failures. Withhold any claimed duration lacking all required passes. Do not inherit a pass from a different scale, seed, kernel or edit.
3. **Measure delivered performance.** On Windows RTX 5060 Ti, warm up and take five 30-second 1080p trials per advertised workload. Include the HUD, diagnostics and recording. Test the edited scenario separately from baseline. Proposed release floors are p95 ≤16.7 ms and ≥0.1 moon periods per wall second in each trial. Report p50, p95, p99, maximum, stalls, initialization, memory, transfers and achieved rate. Separate diagnostics, compute, rendering and synchronization. Report energy only with a stated measurement boundary. Keep the 100-period/s run as stress evidence.
4. **Reproduce from the handoff.** A second operator reopens a saved scenario in a fresh process on the qualified stack. Check the tick sequence and statistical bounds, verify that limits are visible and confirm the package never overwrites a baseline. Qualify other hardware separately.
5. **Decide.** Release the largest scale satisfying both the accuracy and performance gates for its stated use. If none passes, distribute only a labelled development preview and publish the first failing fixture. If a solver change becomes necessary, isolate it under a new protocol before repeating qualification.

## Start the next assignment

[Opus prompts and handoff](OPUS-REPLAY.md) contain the first DeLM run, integration review and Windows check. Milestone 1 passed on Windows on 18 December 2026 ([result](REPLAY-VERIFY.md#windows-result--18-december-2026)). The [milestone 2 plan](MILESTONE-2-PLAN.md) breaks the comparison work into packages. Start with the first two rows of milestone 1. A passing core library unlocks viewer integration. A fresh-process replay unlocks comparison work. Only measured release evidence unlocks a release claim.

## Decisions held outside this schedule

- Keep adaptive reconstruction closed under [ADR-030](../decisions/ADR-030.json). Keep game design and world persistence parked.
- Keep [ADR-029](../decisions/ADR-029.json) deferred. No automatic EXP-043, solver promotion or unlabelled moon dragging ([ADR-038](../decisions/ADR-038.json) allows a labelled mode). Preserve the untouched confirmation population.
- A stage 3 interacting-particle patch can begin planning after reproducible replay. It needs a separate model, reference and conservation accounting. The one-million figure always names the massless workload.
