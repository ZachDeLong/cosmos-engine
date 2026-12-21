# Scale push: 50 million tracers

Design · 21 December 2026 · Claude · **Waiting for Zach's approval.** Tier 1 work with one Tier 2 note (ADR-036). If approved, the decision becomes ADR-039.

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

## Not in this version

Several GPUs, tracers that interact, and accuracy qualification above 1M.

**Revisit** if the compact kernel ever differs from `wh_polar` by one bit, or if another GPU maker's hardware behaves differently.
