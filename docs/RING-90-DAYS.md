# Cosmos · 90 days to a reproducible ring demo

Proposed sequence, 18 December 2026 · [Architecture review](validation/architecture-review-001.md) · [Long-term plan](PLAN.md) · [ADR-031](../decisions/ADR-031.json)

**The demo ends with a comparison.** Run a cold ring with and without a moon from the same tracer labels. Mark the three predicted resonances. Change the moon's mass, save the experiment and replay it on a different frame schedule. Inspect what changed, at which tick, and which measurements remain trustworthy. A second person must be able to reproduce it from the file and the same build.

The day ranges are planning estimates from kickoff, with two contributors and a Windows integrator. Passing the checks controls progression. The current build has live controls and screenshots. It does not yet provide this workflow. No solver change is required to begin.

## Days 1–30 · Save and replay a real experiment

| Order | Owner | Deliverable | Exit check |
|---|---|---|---|
| 1 | A · core | A versioned run record, reader, validator, tick planner and small golden files. Start with a human-readable format and explicit bit patterns for exact inputs. | Load → write → load preserves all fields. Reject malformed lengths, invalid masses, unsupported versions, duplicate order numbers, tick overflow and wrong fixture hashes before dispatch. |
| 1 | B · validation | A fixture table and independent expected timeline. Reuse the two existing GPU regressions as anchors. Add pause, zero-step, edit and reset cases. | The expected schedule comes from a hand-derived table. Show the first divergent tick for an intentionally shifted edit. No graphics dependency for this check. |
| 2 | Windows integrator | Connect the shared planner to `Clock` and a headless bench path. Record actual accepted edits and completed advances. Expose save/load with explicit paths and visible errors. | Save, quit, reload in a fresh process and compare at matched boundaries. Opening a bad file leaves the running experiment intact. |
| 3 | Windows integrator | Run the same file with scripted slow, fast and irregular presentation. Compare faithful playback and deliberately regrouped advances separately. | Exact tick, command, epoch and terminal-state metadata. Publish numerical differences, warning counts, first divergence and hardware. Keep a failing file as a regression. |

**First test card.** Use [the existing edit test](../crates/cosmos-gpu/tests/ring.rs) with 512 tracers, seed 12, the nominal 16-step kernel and an edit from nominal mass to 6e-5 at tick 150. Save at tick 400. The expected sequence is advance 150, apply one edit, advance 250. At the edit boundary tracer positions and velocities are unchanged. The CPU comparison must retain the existing maximum relative position error below 5e-6. Separately keep the seed-11 split test and its absolute bound below 1e-6. Neither limit certifies a new duration or population.

**Before scaling up**, commit a protocol for new accuracy claims. Include independent position and velocity checks, matched phase, the no-moon control, a held-out seed and a held-out edit schedule. Choose tolerances by observable before opening results. Exercise the 32-bit phase wrap through a targeted boundary fixture. Preserve the existing historical comparators.

## Days 31–60 · Make the comparison visible

| Work | Owner | Acceptance |
|---|---|---|
| Paired scenarios | A | A fixed-moon run and a no-moon control share tracer labels, epochs and sample membership. A replayed mass edit has an unedited twin. Identify any differing source state explicitly. Sequential playback is sufficient. |
| Timeline and overlays | B | Show tick, epoch, mass changes, pause and reset. Toggle resonance guides on the nominal ring. Suppress or relabel guides after edits invalidate the nominal prediction. Match plots at physics ticks, independent of camera motion. |
| Diagnostics | Windows integrator | Preserve the count of unresolved events. Label the closest approach since reset in length units. Test a flagged trajectory followed by changing and removing the moon while paused. No stale Hill conversion, infinity or claim of resolution. |
| Accuracy report | Validation owner | For every displayed numerical claim identify the observable, sample, duration, control, comparator and pass/fail/unknown. Flag unsupported trajectories. Treat edited epochs separately. No accuracy inference from a plausible image. |

**Design the screen around the experiment.** Keep the ring central. A small transport bar controls run, step and replay. Put the control and edited radial profiles on shared axes with the selected tick visible. Put seed, kernel, hardware, timing and model limits in an expandable inspection panel. Generate profiles from a validation snapshot or a measured reduction. Avoid streaming all tracer states to the CPU each frame.

**Midpoint demonstration.** A reviewer opens a run, locates its intervention, replays it and identifies the control without reading the source. Record unresolved issues before adding presentation polish. If no scripted edit has validated quantitative accuracy, ship the comparison internally as exploratory and keep the release claim on the fixed-moon control.

## Days 61–90 · Qualify the largest passing configuration

1. **Freeze a candidate.** Record source revision, build flags, device, driver, backend, units, fixture version, seed, input hash, kernel, timestep, run format and active interactions. Use separate output directories. Publish checksums, failure logs and a reproduction command with the package.
2. **Check accuracy first.** Start with 10k, 100k and 1M massless tracers. Measure each advertised scale. Apply the [scientific requirements](SCIENTIFIC_REQUIREMENTS.md), including the ten-period smooth case and matched control. Keep resonance attribution separate from quantitative trust. Report the original A6/A8 failures. Withhold any claimed duration lacking all required passes. Do not inherit a pass from a different scale, seed, kernel or edit.
3. **Measure delivered performance.** On Windows RTX 5060 Ti, warm up and take five 30-second 1080p trials per advertised workload. Include the HUD, diagnostics and recording. Test the edited scenario separately from baseline. Proposed release floors are p95 ≤16.7 ms and ≥0.1 moon periods per wall second in each trial. Report p50, p95, p99, maximum, stalls, initialization, memory, transfers and achieved rate. Separate diagnostics, compute, rendering and synchronization. Report energy only with a stated measurement boundary. Keep the 100-period/s run as stress evidence.
4. **Reproduce from the handoff.** A second operator reopens a saved scenario in a fresh process on the qualified stack. Check the tick sequence and statistical bounds, verify that limits are visible and confirm the package never overwrites a baseline. Qualify other hardware separately.
5. **Decide.** Release the largest scale satisfying both the accuracy and performance gates for its stated use. If none passes, distribute only a labelled development preview and publish the first failing fixture. If a solver change becomes necessary, isolate it under a new protocol before repeating qualification.

## First coordinated Opus assignment

Use DeLM on the Mac when available. Confirm the intended revision is present first. A checkout behind the Windows review must be brought to the same reviewed commit before assigning work. The first pair needs no GPU. The Windows integrator owns merged dependencies, the real viewer path and exclusive GPU timings. If the plugin is unavailable, the same work packages can run serially in the canonical checkout.

**Shared brief to give the two workers**

> Build only the first two rows of days 1–30. Read ADR-031 and the replay contract in docs/validation/architecture-review-001.md. Agree on command order, fixture identity and the golden schedule on the shared board before coding. Keep authored code in Rust. A owns the core module, public exports, serialization dependency changes and lockfile. B owns integration tests in a new core test file and independent expected event data. No other worker edits those files. Do not change kernels, solver defaults, historical baselines, sealed evidence, registry IDs or viewer code. Do not inspect unseen encounter fixtures. Submit a focused diff, tests, known limitations and the exact revision used. No push.
>
> A implements record validation and a pure planner. B derives expected events independently and tests invalid loads, no-op and same-tick edits, a paused edit, terminal edits, reset, overflow and a dropped frame. Include a negative test that catches an off-by-one intervention. Combine the changes and run the checks below. Stop before GPU integration.

**First merge checks** from the project root

```sh
cargo fmt --all --check
cargo test --locked -p cosmos-core
cargo clippy --locked -p cosmos-core --all-targets -- -D warnings
cargo research check
```

The integrator runs `cargo research validate` and, after viewer or device changes on qualified hardware, `cargo research validate gpu`. Neither command substitutes for the saved-run comparison or sustained frame benchmark. Reserve one timing window. Do not mix interactive development, compilation or another benchmark with controlled measurements.

## Decisions held outside this schedule

- Keep adaptive reconstruction closed under [ADR-030](../decisions/ADR-030.json). Keep game design and world persistence parked.
- Keep [ADR-029](../decisions/ADR-029.json) deferred. No automatic EXP-043, solver promotion or moon dragging. Preserve the untouched confirmation population.
- A stage 3 interacting-particle patch can begin planning after reproducible replay. It needs a separate model, reference and conservation accounting. The one-million figure always names the massless workload.
