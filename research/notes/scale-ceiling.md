# How many tracers can one GPU step and draw?

21 December 2026 · Claude · engine at 163e315 (unchanged) · exploratory

**Question.** Is 50 million massless tracers realistic on an RTX 5060 Ti, and what stops us today? The answers set [the scale design](../../docs/SCALE-PUSH.md).

**Earlier work.** One rough viewer run at 8.38M (about 60 fps). One dispatch stops at 65,535 × 128 = 8,388,480 tracers. EXP-037 to EXP-047 measured frame times at 1M and below only.

**What I did.** A [test program](../../crates/cosmos-viewer/examples/scale_ceiling.rs) with no window splits the ring into chunks of 8M and measures three ways to step and draw it at 1920×1080:

- **Today's way.** `wh_polar`, then the viewer's own sprite pass.
- **Splat.** `wh_polar` unchanged. A compute pass then adds each tracer to a grid of image counters. All chunks share one pair of output buffers.
- **Compact.** A copy of `wh_polar` with the same arithmetic. It packs the warning counters from 32 bytes to 4, writes no drawable output, and adds the tracer to the image in the same pass.

**Results.** Median milliseconds for one step plus drawing. Splat and compact are timed as one frame. "Today" is the sum of the two passes timed separately.

| Tracers | Today | Splat | Compact | Compact, 4 steps | Compact, 16 steps |
|---:|---:|---:|---:|---:|---:|
| 1M | 1.7 | 0.85 | 0.41 | 0.48 | 0.93 |
| 10M | 13.8 | 6.7 | 2.2 | 2.5 | 9.6 |
| 25M | 33.1 | 15.0 | 5.9 | 6.8 | 22 |
| 50M | 71 | 28–29 | **9.4–12.8** | 10.5–13.7 | 35–46 |
| 100M | not run | 56–71 | **18.7** | 21 | 69 |

- **Memory traffic is the limit, not arithmetic.** With `wh_polar`, 0 steps and 4 steps cost the same at every size. Each frame moves about 160 bytes per tracer, mostly counters and drawable outputs. Compact moves about 72.
- **Compact gives the same physics.** After 400 steps in irregular batches, state and closest approach are bit for bit equal to `wh_polar` at 1M, 10M and 50M.
- **Compact draws the same picture.** At 50M the total light agrees to 16 units in 789 million, and 0.008% of it lands in a neighbouring pixel.
- **Memory per tracer** is 108 bytes today and 48 in compact: 2.4 GB at 50M and 4.8 GB at 100M.
- **Building the ring** on the CPU took 6 s at 50M and 13 s at 100M.
- **The camera hardly matters.** Close, home and far views were within about 20% of each other.

**Limits of this test.**

- No window, HUD, marking pass or recording. Times are wall time around a full GPU wait, not frame times.
- Three 50M runs disagreed by about 35% (9.4, 12.8 and 12.8 ms). Another session was using the machine. I did not find the cause.
- Each chunk uses its own seed. The product needs one stream, so that a run file describes one ring.
- The bitwise check has no moon move, mass edit or marked tracers.
- One GPU and one driver. This says nothing about accuracy beyond the qualified sizes.

**So:** 50M at 60 fps looks reachable with compact, and 100M at 30 fps or more. Splitting alone gets 50M to about 35 fps.

**What the build then showed.** The viewer at 50M averages 11.8–12.4 ms per frame at 1 period/s, inside the range measured here. It missed the 60 fps p95 limit in one of three trials at 5 periods/s ([results](../../docs/SCALE-PUSH.md#results-21-december-2026-rtx-5060-ti)). The one-stream ring and the check with moves, edits and marks, both missing above, are now done.

**Reproduce.** `cargo run --release -p cosmos-viewer --example scale_ceiling -- --tracers 50000000 --same --sprites`
