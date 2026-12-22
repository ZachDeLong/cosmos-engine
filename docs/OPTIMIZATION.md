# Making large rings faster

Result · 22 December 2026 · Claude · Tier 1: the results do not change, only the time.

A ring above 1 million tracers now takes 34 instead of 48 bytes per tracer and about 30% less GPU time per step, with **every bit of the result the same**. The changes are in [`compact.rs`](../crates/cosmos-gpu/src/compact.rs), [`moons.rs`](../crates/cosmos-gpu/src/moons.rs) and [`packing.rs`](../crates/cosmos-gpu/src/packing.rs).

## Times

Median milliseconds of whole calls without a window, at 1080p on an RTX 5060 Ti (driver 621.47). `+ draw` includes drawing the image in the same pass.

| Tracers | Work | Before | After |
|---:|---|---:|---:|
| 1M | 1 step + draw | 0.35–0.41 | 0.28–0.29 |
| 50M | 1 step + draw | 9.5 | 6.7–6.8 |
| 50M | draw only | 7.2–7.3 | 5.5–5.6 |
| 50M | 12 steps + draw | 24.6–24.7 | 15.3–15.4 |

Two runs of each build, in turn. At 100M an experimental build with the same changes went from 19.2 to 13.6 ms for one step and drawing.

In the viewer at 1920×1080, with the panels and recording on and a moon that nobody touches, three 30-second trials each. Values are ranges over the three; the screen allows 360 Hz.

| Tracers | Periods/s | Mean, ms | p95, ms | p99, ms | Mean before, ms |
|---:|---:|---:|---:|---:|---:|
| 50M | 1 | 6.6–7.1 | 7.4–8.0 | 7.6–8.4 | 11.8–12.4 |
| 50M | 5 | 7.4–7.5 | 7.7–8.0 | 8.0–8.6 | 12.4–14.4 |
| 100M | 1 | 12.6–13.1 | 14.1–14.7 | 14.4–16.6 | 23.0–25.3 |
| 100M | 5 | 14.0–14.1 | 14.5 | 16.7–16.8 | 38.3–39.1 (3.9–4.0 reached) |

So 100M now stays under the 16.7 ms of 60 fps in p95, at both speeds. The times before are those of [the scale push](SCALE-PUSH.md), measured on another day; other changes since then are in this comparison too. A build was running at the start of the first 50M trial. [All trials](../research/notes/large-ring-speed-results.txt).

To repeat the first table, build this in two versions of the code and compare the sums it prints:

```sh
cargo run --release -p cosmos-gpu --example speed -- 50000000 8
```

## What limits it

One step reads and writes about 50 bytes per tracer. At 50M that is 2.5 GB, which takes about 5.6 ms at the card's 448 GB/s. So at one step per frame the time goes to moving data, and arithmetic only matters when a frame holds several steps. Drawing in the same pass costs almost nothing.

## What helped

- **Packed orbits.** The five constants of an orbit took 24 bytes. Four of them follow from the radius, except for the last few bits. A table in integers gives a close value, and a 16-bit correction measured at the start makes it exact. A ring that does not fit this form keeps the plain one. About 20% at one step per frame.
- **Writing only what changed.** The warning counters and the closest approach rarely change. About 10%.
- **No bounds checks.** CubeCL's checks and loop limits took about a quarter of the time of a frame with many steps. The kernels stay inside their buffers by themselves.
- **Skipping zero light.** Pixels that would get nothing are left alone. This helps passes that only draw.

## What did not

- **Leaving the solver's loop as it was, without the checks.** Faster, but the driver then unrolled the loop and rounded some sums differently. Leaving the loop with `break` keeps the bits.
- **Unrolling the loop by hand,** fully or in part: other bits as well.
- **Light counters packed into bytes:** same bits, but slower.
- **8 instead of 16 bytes for a tracer's position and speed.** A format exists that is accurate enough, but with drawing it saves only about 10% at one step per frame and is slower at several. [Note](../research/notes/small-state.md).

## A driver reset on the way

A single batch of 2,000 steps at 50M took about 2.4 seconds in one submission. Windows resets a graphics driver after two, and it did, in three runs of the same test. Splitting only the dispatches did not help, because the batch stayed whole. Long work now goes to the GPU in pieces of about 25 ms. The test has since passed three times in a row, and an ordinary frame is not affected. The link between the time limit and the resets fits everything seen, but was not proven separately.

## Not tried yet

- Not storing the motion of tracers that a moon barely touches, and working out where they are when they are drawn.
- Other graphics cards. Everything here is one card and one driver.
