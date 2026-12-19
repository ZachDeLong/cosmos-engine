# Milestone 2 · Results

[Plan](MILESTONE-2-PLAN.md) · [Replay verification](REPLAY-VERIFY.md)

Results per work package as each lands. Development numbers come from the Windows machine (NVIDIA GeForce RTX 5060 Ti, Vulkan) and are not release floors or claims.

## D · Radial profile measurement (GPU side)

**Observable.** The f32 polar radius each tracer carries in the frozen `wh_polar` state, `r = r0 * (1.0 + dr)` in f32 with `r0` the f32 parameter, in the same operation order the kernel uses for its drawable radius. The ring is planar, so this is the cylindrical radius up to f32 rounding.

**Bin rule.** The binding contract in [M2-INTERFACES](M2-INTERFACES.md) and `cosmos_reference::profile` (Mac, e5e4f97): the ring-lanes protocol rule (`lanes::bin_of`: f64, half-open `[0.55, 0.85)`, 300 bins of 0.001) applied to `r as f64`. `lanes.rs` is unchanged. The GPU does no f64 arithmetic: it uploads the 301 f32 edges of `profile::bin_edges()` and classifies by exact f32 comparisons and a nine-step bisection. NaN and ±∞ go to `non_finite`; finite values below or above the range to `below` and `above`. Every tracer lands in exactly one of the 303 counters.

**Kernel.** `cosmos_gpu::profile::Profiler::histogram` (`crates/cosmos-gpu/src/profile.rs`): 256-thread workgroups count into shared u32 atomics, then add each nonzero slot to a global u32 counter. Integer atomics only. The readback is 303 u32 (1,212 bytes). Tracer state is read, never written, and stays on the GPU. Candidate (`--kernel`) runs are refused because they store a different state layout.

**Exit check** (`cargo test --release -p cosmos-gpu --test profile`, `COSMOS_REQUIRE_GPU=1`):

| Check | Result |
|---|---|
| GPU counter of every tracer equals the f64 rule on the read-back `dr` and `r0` (independent of the edge table) | 0 mismatches for 512, 100k and 1M tracers, seeds 12 and 11, at ticks 0, 150 and 400 (after a 1e-5 → 6e-5 edit at 150) |
| Histogram equals the Mac CPU twin `profile::histogram_polar` on the read-back state | equal in all 18 cases |
| bins + below + above + non_finite = N | holds in all cases |
| State unchanged by taking a histogram | bitwise |
| Hand-placed radii one ULP below, at and above both range ends and edges 1, 50, 149–151, 299, plus NaN, ±∞, −0.7, 0 | GPU counter equals the f64 rule for each |
| CPU: edge table against the f64 rule (Mac tests) | exhaustive over every f32 in `[0.5, 1)` |

**Not the same as the drawable positions.** `lanes::radial_counts` applied to the read-back drawable `(x, y)` bins `sqrt(x² + y²)` of f32 Cartesian positions, which round differently from the polar radius. Summed over bins the two differ by 0–14 tracers at 100k and 90–106 at 1M (the two radii differ only by f32 rounding, so these should be tracers within a few ulps of an edge; not checked per tracer). The comparator for the exit check is the polar radius above; the drawable-position figure is reported only.

**Cost per sample** (`cosmos-bench m2-cost`, 60 repetitions, output `target/milestone2/m2-cost.json`):

| Tracers | Device time, median (p95) | End-to-end with 1.2 KB readback, median (p95) |
|---|---|---|
| 100,000 | 0.008 ms (0.013) | 0.35 ms (4.3) |
| 1,000,000 | 0.084 ms (0.095) | 0.50 ms (5.2) |

The end-to-end time is dominated by the synchronous readback; the viewer should request a histogram only at chosen ticks, not every frame.

**Lockstep cost for package E** (same command; device time of the submitted advance work, median):

| Tracers | Steps per frame | One ring | Primary + control | Ratio |
|---|---|---|---|---|
| 100,000 | 1 / 8 / 16 | 0.020 / 0.035 / 0.060 ms | 0.063 / 0.101 / 0.153 ms | 3.2 / 2.9 / 2.5 |
| 1,000,000 | 1 / 8 / 16 | 0.40 / 0.40 / 0.65 ms | 0.85 / 0.86 / 1.30 ms | 2.1 / 2.1 / 2.0 |

At 1M tracers the control doubles device time per frame and stays near 1.3 ms at 16 steps per frame, so package E steps the control in lockstep in the same frame. Lag-and-catch-up is not needed at these sizes.

## B · Timeline and seek

**Core.** `cosmos_core::timeline::Timeline` lists a record's boundaries (tick 0 and the end of every recorded batch), its edit markers with epoch numbers (epoch *e* = *e* edits applied; edits recorded at a tick count from that tick, as linear playback applies them there) and the terminal tick. `Timeline::landing(K)` is the last boundary at or before K (K clamped to the final tick). `Session::seek_toward(target, max_steps)` hands out whole recorded batches toward the target, at most `max_steps` per call but at least one batch, with carried frame credit dropped; `seek_done` says when it has landed with the landing tick's edits applied. A seek behind the current tick replays from the fixture (`Session::play`); a seek ahead continues. No snapshots.

**Exit check.**

| Check | Result |
|---|---|
| Logging backend: seek to every K in 0–405 (split11-style batches, edits at ticks 0, 71 and 400) equals linear playback to K under all-at-once, one-step and irregular 0–120 budgets; seeks with 1, 7 and unlimited steps per call; forward seek from a partly played run with carried credit | identical backend calls, tick and mass for every K |
| Playback after a seek | same calls as linear playback from the landing tick |
| GPU, 512 tracers: raw tracer state bits and moon mass after seek to 0, 70, 71, 74, 173, 300, 400, 1000, against linear playback under three schedules, and after a backward seek replayed from the fixture | bitwise equal |
| Viewer, 100k tracers, 403 events to tick 2,697 (edits at 729, 1,710, 2,233): seek to end; end → 1,000 → end; 2,000 → 729 then play at speed 100 to the end; linear replay at speed 300 | every run ends with the live digest `0x3a4e3c38c8bb7993` |
| Viewer: seek to 1,000 from the start and from the end | both land at 997 (inside a batch, said in the HUD and log) with digest `0x5dd921f24d50df00` |
| Viewer, 1M tracers, 1,502 events to tick 16,588: seek to end, back to 8,000, to end | 0.86 s over 43 frames; 0.42 s over 21 frames (from the fixture); 0.43 s; final digest equals the live run's `0xc61216ebd949b5ba` |
| Error paths | a seek in a live run is refused in red; edits are refused during a seek and a replay; `--expect-tick` fails a run that ends at another tick |

**Viewer.** A TIMELINE bar during playback: Start, previous and next edit, Play or Pause, End, speed presets (0.1–100 moon periods per second), go to tick, and a track with recorded boundaries (when sparse enough to see), edit markers labelled E1, E2 …, the playhead and the terminal tick. Clicking or dragging the track seeks on release. Hovering a marker shows its tick and masses; hovering elsewhere says whether the tick is a boundary or where a seek would land. The status line shows tick, epoch, current moon mass, batch and edit counts, "edited epoch: exploratory" after an edit, and either the running seek (edits disabled) or where the last seek landed. Seek work is capped at 4×10⁸ tracer-steps per frame (400 steps at 1M tracers), never splitting a batch. Scripted runs take `--script-seek FRAME:TICK`, `--paused` and `--expect-tick T`.

## E · Comparison view

**Design.** `crates/cosmos-viewer/src/compare.rs`. Opening the comparison derives the twins with `cosmos_core::pair` (Mac, 29dd577): the no-moon control and, on request, the unedited twin. Each is a faithful playback on its own GPU ring, stepped in lockstep: every frame budget, seek call and fixture restart the primary receives, the twins receive in the same frame. They share the primary's advances, so the same budget hands out the same batches. Opening mid-run drops the primary's carried credit and brings the twins to its tick in whole batches. Every run's tick is checked after each frame; a mismatch stops the comparison with a red message and leaves the primary running. Profiles are GPU histograms (303 counters per run, no state readback) taken when a seek lands, while paused, and at most four times a second while playing.

**Display.** A COMPARISON window during playback: counts per bin for primary, control and unedited twin on shared axes, the deficit `D = primary/control − 1` per bin below (bins with z < −5 amber, edge bins excluded as in the protocol), hover read-outs per bin, the deepest bin and the count of z < −5 bins, out-of-range counts and a Poisson warning when a control bin holds fewer than 20 tracers. A caption labels observable, sample, tick and epoch, control, comparator and status (exploratory; pass or fail unknown). The timeline gains one row per twin on the same tick axis, saying what the twin receives.

**Checks.**

| Check | Result |
|---|---|
| 100k tracers, 403 events, comparison with both twins at speeds 300 and 20, and with seeks end → 1,000 → end | primary `0x3a4e3c38c8bb7993` (the live digest), control `0x3e4b4038e4f7672c`, unedited `0x3324684b315c0b1e` in every run; lockstep never lost |
| Control replayed in lockstep against the derived control record replayed alone (`--save-control`) | same digest `0x3e4b4038e4f7672c` |
| 1M tracers before the first edit | unedited twin digest equals the primary's (no input differs yet) |
| Profiles count every tracer | primary and control totals 100,000 and 1,000,000 |

**Frame time with the comparison open** (development numbers; `AutoVsync` at about 360 Hz caps the mean at 2.78 ms; last 240 frames of a 900-frame scripted replay):

| Tracers | Speed (periods/s) | Primary only | + control | + control and unedited |
|---|---|---|---|---|
| 1M | 10 | 2.78 / 3.11 / 3.28 ms | 2.78 / 3.14 / 3.27 | 2.78 / 3.16 / 3.84 |
| 1M | 100 | 2.78 / 3.06 / 3.30 | 2.79 / 3.78 / 4.43 | 3.24 / 7.35 / 7.89 |
| 100k | 300 | 2.78 / 3.12 / 3.27 | 2.77 / 3.09 / 3.24 | 2.78 / 3.11 / 3.25 |

Mean / p95 / p99. A seek with both twins at 1M took 1.14 s to tick 7,991 (0.40 s without twins). Lockstep stays the design.

## F · Measurement panel and report

**Shared model.** `cosmos_gpu::report` builds every reported number with a `Label` (observable, sample, duration in ticks, control, comparator, status). Status is `pass` or `fail` only where a criterion exists (none of these numbers has one), `unknown` otherwise, and `exploratory` for every diagnostic in an edited epoch and every deficit against the control. Numbers: tick, epoch, moon mass, unresolved events (encounter-flagged + failed-solve + non-finite tracers, an upper bound), each of those counts, closest approach since reset in length units, and in Hill radii only before any edit with a massive moon (the existing rule). Profiles carry all three runs' 303 counters, the deficit and z per bin, the deepest bin and the count of bins below z = −5. The report also lists run identity (seed, fixture hash, kernel, Δt, edits with epochs, recording receipt), this machine's adapter and eight model limits.

**Viewer.** An INSPECTION window lists seed, tracers, kernel, this machine, run file, fixture hash, the recording receipt and the edits, then every number with its unit and a coloured status; hovering a value shows its full label. The telemetry rows in the main HUD carry the same labels on hover (configuration rows say they are configuration). Development timings (frame time mean and p99, GPU ns per tracer-step) are labelled with no comparator. **Export report** writes `<run file>.report.json`; `--export-report PATH` does it at exit.

**Headless.** `cosmos-bench replay report --file PATH [--at T,...] [--unedited] [--out PATH]` replays the file with its twins in lockstep on the GPU, measures profiles at each edit tick and the final tick (or at the given ticks, landing as a seek does) and writes the same schema (`cosmos-m2-report/1`).

**Checks.**

| Check | Result |
|---|---|
| Viewer export at tick 2,697 (100k, both twins) against `replay report` on the same file | the 8 shared numbers, their labels, the run block and the profile counters, deficits and label are identical; the viewer adds 3 timing numbers |
| Unit tests (`cosmos-gpu` lib `report`) | Hill radii shown only before edits with a massive moon; "none recorded" without a minimum; edited epochs exploratory; every number has non-empty label fields; lane-bin count |
| Headless report on the 100k file | profiles at the three edit ticks and the end; deepest deficit near r 0.825 (by the 4:3 resonance) from tick 1,710, z −21.8 to −26.6, labelled exploratory |

## Integration and verification (Windows, 19 December 2026)

Merged the Mac branch `codex/m2-mac` (A 29dd577, C 80ec8dd, D twin e5e4f97 and follow-ups 5d286e1, b2592f0) into `main`. As the Mac handoff asked, `replay pair` on the GPU now measures with `cosmos_gpu::profile` and checks each histogram against the CPU twin on a readback (exact; 3 of 3 runs equal at every measured tick of edit12 and of the 100k viewer file).

**Driver finding.** A hand-written exponent bit test on the computed radius was folded away on the RTX 5060 Ti (driver 621.47): a NaN radius landed in bin 0 although the emitted WGSL was correct and the NaN bits reached memory. cubecl's `is_nan`/`is_inf` lowering worked. The kernel tests the loaded `r0` and `dr` bits plus `is_nan`/`is_inf` of the product, and the GPU edge test places NaN and ±∞ in each input. Noted in [M2-INTERFACES](M2-INTERFACES.md) rule 3.

**Checks run.**

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` | pass |
| `cargo test --release --workspace`, `COSMOS_REQUIRE_GPU=1` | 170 passed, 0 failed |
| `scripts/replay-verify.ps1` (extended: reference profile/guides/pair tests, GPU profile and seek tests, report model, `replay_pair` fresh-process test, `replay pair edit12` on the GPU, seek legs, lockstep control against the control replayed alone, viewer against headless report) | 36 of 36 steps pass at a9e00d1 |
| `cargo research validate`, `validate gpu`, `check` | pass (run at 456a13e; nothing they cover changed afterwards) |

**Interactive viewer (1M tracers, 1,502 events; then the 100k file), by hand with mouse input.** Previous-edit seek backward from the end landed exactly at E2 (tick 10,040) after replaying from the fixture; a click on the track landed at 1,170 for 1,173 and said why; next-edit seek landed exactly at E1 (3,501) with the twins in lockstep; play at speed 10 with both twins held 360 fps (p99 3.4 ms); End seek showed the running seek and "edits disabled"; drag-scrub landed at 906 for 908. Resonance guides (package C, first seen on a GPU here) show on the nominal ring at epoch 0, are relabelled "nominal mass, prediction from tick 0" after the edit and are hidden while the moon is massless. A missing run file was refused in red with the replay untouched; opening another file kept the comparison open with both twins; the inspection panel's hover labels and Export report worked.

**Fixed after the interactive pass.** Seek work with twins counted only the primary, and each recorded batch has a fixed dispatch cost (≈ 0.4 ms at 1M, about 11 steps' worth): seeking 16,588 ticks with both twins at 1M ran at p95 40 ms per frame. The seek budget now divides by the rings stepped and charges 11 steps per batch (`Session::seek_toward_weighted`; landings do not depend on the weights, tested): the same seek runs at p95 21.8 ms, p99 24.6 ms over 2.75 s with identical digests. Overlapping panels are now nearly opaque; the edit arrow glyph and number formatting in the inspection panel were fixed.

**Known limits.** Guide labels are low-contrast over the bright ring. The comparison and inspection windows can cover the controls on a 1600×960 window; they collapse. A seek cannot be cancelled. Frame times are vsync-capped development numbers.
