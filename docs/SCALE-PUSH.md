# Scale push: 50 million tracers

Design · 21 December 2026 · Claude · **Approved by Zach 21 December 2026.** Tier 1 work with one Tier 2 note (ADR-036). Built and checked the same day ([ADR-039](../decisions/ADR-039.json)). **One frame-time check failed at 50M**; see [Results](#results-21-december-2026-rtx-5060-ti).

**Goal.** Open the sandbox with 50 million tracers at 60 fps on an RTX 5060 Ti, with dragging, throwing, saving and exact replay still working. 100 million is a stretch at 30 fps.

**No accuracy claim.** The arithmetic does not change. Accuracy stays qualified up to 1M only, and the screen says so.

## What the ceiling test found

One step plus drawing, median milliseconds ([note](../research/notes/scale-ceiling.md)). 60 fps allows 16.7.

| Tracers | Today's way | New way |
|---:|---:|---:|
| 10M | 13.8 (does not start in the viewer) | 2.2 |
| 50M | 71 | 9.4–12.8 |
| 100M | not run | 18.7 |

The slow part is moving data, not doing the physics. The new way moves less than half as much and gives bit-for-bit the same physics.

## Changes

1. **Chunks.** The ring is split into pieces of 8M, because one dispatch stops at 8.4M.
2. **A compact kernel.** `wh_polar` stays untouched. A second kernel does the same arithmetic, with warning counters packed into 4 bytes. Memory falls from 108 to 48 bytes per tracer, or 2.4 GB at 50M.
3. **Draw into the image.** Each tracer adds light to its nearest pixels in the same pass, instead of being drawn as a sprite. Brightness is divided by the tracer count, so 50M looks as bright as 1M but smoother. The planet and moon still hide what is behind them.
4. **Run files.** The limit rises from 16.8M to 134M tracers (2²⁷). The ring is built in pieces from one random stream, so existing files keep their meaning.

**When it is used.** Up to 1M, nothing changes: same kernel, same drawing, same qualified setup. Above 1M, the new way takes over.

## What large rings lose

- **Top speed.** At 50M, 60 fps holds up to roughly 5 moon periods per second. Beyond that the frame rate drops.
- **Seeking back is slower.** A saved point takes 1.2 GB at 50M, so I keep one at the start and add more only if there is room. Without one, replaying 100 moon periods takes about 8 to 11 seconds.
- **Side-by-side comparison** stays limited to 1M.
- **Some warning detail.** The total solver iterations and the first warned step are not kept per tracer. Failures, warnings and marks are.
- **Sprite size** has no effect above 1M.

## Done when

1. Every run at 1M or below ends in the same state as on `main`.
2. The compact kernel matches `wh_polar` bit for bit at 10M (two chunks), through a drag, a throw and a mass edit, including which tracers are marked and lost.
3. A 50M run with a throw replays to the same state in a fresh process, and after seeking back past the throw.
4. In the viewer at 50M and 1080p, with the HUD and recording on, p95 frame time is at most 16.7 ms at 1 and 5 periods per second, in each of three 30-second trials. If it fails I report the largest size that passes. 25M and 100M are reported too.
5. 50M uses less than 4 GB of GPU memory, with the starting point saved.
6. You look at 1M and 50M side by side and say the picture is right.

A GPU without enough memory gets a clear message and a smaller suggested count, not a crash.

## Results, 21 December 2026 (RTX 5060 Ti)

| Check | Result |
|---|---|
| 1. Old runs unchanged | Pass. A format 1 run, a format 2 run with moves, a 1M format 3 run with a throw, and the archived 1M EXP-045 run end in the same states as on `main`. |
| 2. Same physics as `wh_polar` | Pass. State, closest approach, marks and losses are bit for bit equal at 10M through a drag, a throw and a mass edit. 7.8M tracers were marked and 0.5M lost, so both paths were exercised. |
| 3. Exact replay at 50M | Pass. A run with a throw and a mass edit gives the same state live, in a fresh process, and after seeking back past the throw. |
| 4. Frame time at 50M | **Fail, narrowly.** All three trials pass at 1 period/s (p95 14.5–15.7 ms). At 5 periods/s two pass and one gives 16.9 ms against the 16.7 ms limit. **25M is the largest size that passes everything.** |
| 5. Memory at 50M | Pass. About 3.7 GB with the starting point saved. This is one reading of the whole GPU, less what was in use before. |
| 6. The picture | Pass. Zach compared 1M and 50M side by side on 21 December 2026 and said it looks right. |

Frame times in the viewer at 1920×1080, HUD and recording on, three 30-second trials each. Every value is a range over the three.

| Tracers | Periods/s | Mean, ms | p95, ms | p99, ms |
|---:|---:|---:|---:|---:|
| 25M | 1 | 5.2–7.0 | 7.4–9.8 | 8.0–11.2 |
| 25M | 5 | 6.0–7.9 | 7.8–10.7 | 9.0–11.5 |
| 50M | 1 | 11.8–12.4 | 14.5–15.7 | 15.6–16.8 |
| 50M | 5 | 12.4–14.4 | 14.5–**16.9** | 15.6–18.4 |
| 100M | 1 | 23.0–25.3 | 27.7–29.2 | 29.9–30.7 |
| 100M | 3.9–4.0 (asked for 5) | 38.3–39.1 | 42.6–43.7 | 43.8–46.2 |

At 100M and 1 period/s the stretch goal of 30 fps holds, in p95 too. Drawing dominates: at 50M a frame with no physics step takes about 11 ms, and one with a step about 13.5 ms.

**About these trials.** The session running them restarted after nine trials. The tenth was cut off without saving a result, so I ran it again and then the other eight. Trials of one size differ by up to 35% (25M), and I did not find the cause. Short 8-second runs beforehand were faster than these and are not used.

## As built

What differs from the design above:

- **Simulated time slows down, not the frame rate.** Above 1M each frame does at most 600 million tracer-steps, 12 steps at 50M. Beyond that the run falls behind the requested speed, as it already does at 1M under load.
- **The ring is built whole in ordinary memory** (about 2.6 GB at 50M), then uploaded in pieces. 50M takes about 8 seconds to load. Since 22 December several threads make it in blocks, in about a second, while the window goes on ([how](LOADING.md)).
- **Frames wait for the one before.** Without this, frames at 50M queued up and arrived in bursts (p95 about 41 ms).
- **Seeking back is slower than I estimated:** about 13 seconds per 100 moon periods at 50M, not 8 to 11.
- **Too large a ring** is refused before anything is allocated, with a count that would fit. The free memory it reports is Windows' budget for the program, which counts memory Windows could take back from other programs. The largest count allowed, 134 million, fits on this 16 GB card.
- **Radial velocity colours** work above 1M, stored as light plus light-weighted colour.

## Not in this version

Several GPUs, tracers that interact, and accuracy qualification above 1M.

**Revisit** if the compact kernel ever differs from `wh_polar` by one bit, or if another GPU maker's hardware behaves differently.
