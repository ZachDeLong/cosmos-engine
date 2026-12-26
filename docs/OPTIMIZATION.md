# Making large rings faster

## How it gets to 50 million

In the big ring each particle feels the planet and the moons, but not the other particles, so a GPU can move them all independently.

- **An integrator made for orbits.** Wisdom–Holman follows each particle's orbit around the planet almost exactly and adds the moon as small kicks. That needs only 16 steps per orbit at the ring's inner edge. A particle that comes close to a moved moon follows its orbit around the *moon* for that step, and the planet gives the small kick.
- **Less data to move.** Tests showed that memory traffic, not arithmetic, set the frame time. Particles went from 108 to 34 bytes each.
- **Step and draw in one pass.** The kernel that moves a particle also adds its light to the image. One step plus drawing 50 million went from [71 ms](../research/notes/scale-ceiling.md) to [about 7](OPTIMIZATION.md) without a window.
- **The same physics, bit for bit.** At 10 million particles the fast kernel matches the original one exactly, through a drag, a throw and a mass change.

In the viewer, 100 million averages about 12.5 ms per frame at the usual speed. 60 fps allows 16.7. The frames in which a step ends take 21 ms, about one in four, because particles now glide from step to step and do not jump. [All results](OPTIMIZATION.md), and [the design](SCALE-PUSH.md).

## Open, for the next run

1. **The picture stops when moons are added faster than kernels can be made.** Each new number of moons needs a kernel of its own. The next one is made ahead, but not in slow motion, and not if the moon after it comes within a second or so. Measured on candidate 7 of 0.4 (25 December 2026, RTX 5060 Ti, cold start, other programs running): 0.46 s at the sixth moon drawn from the bottom in the slow opening, 0.20 to 0.26 s three times with one moon a second, and no frame over 18 ms with one every eight seconds. Ways: make the next kernels in slow motion too, or one kernel for any number of moons up to eight.
2. **Starting the ring over after a save stops the picture for 0.36 s.** Measured once, on candidate 8 (25 December 2026, window of 1920×1080, other programs running): 253 ms of one frame went into waiting to show it. Cause not looked for yet.
3. **Behind a moon near the edge of the image a few ring particles show through.** A look and not a time, and nothing a player sees. A moon is drawn with one depth, along the image and not square to the line of sight, so far from the image's middle the two differ. Counted against the place of every particle: 23 of 24,156 pixels, in 25 views of moons (1 million particles, six moons put in, 1920×1080, built-in graphics, 25 December 2026). The other light over a moon came from particles that really lie before it. Branch `claude/moon-edge` (61381af5) has a mend with a test: none left, two multiplications a corner. It also changes how planets are drawn among the asteroids. Before it is taken: compare pictures and times of all places.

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

**Version 0.4, measured again** on 25 December 2026 (candidate 8, 4575c617), one run each: a window of 1920×1080 on a monitor of 180 Hz, half a period a second as at the start, a moon that nobody touches, seconds 10 to 34. 50 million: 5.6 ms on average, or 179 fps, 99% under 12.2. 100 million: 9.7 ms, 103 fps, 99% under 23.0. The table above was taken at one and five periods a second, so the two do not compare.

## Drawing without a step

At normal speed most frames only draw: 50M at 1 period/s takes about 39 steps a second and shows over 140 frames. Since 22 December, later than v0.2.0, such a frame takes two writes per tracer instead of four, from 10 million tracers on ([`light.rs`](../crates/cosmos-gpu/src/light.rs)). The image is the same to the last bit.

| Tracers | Draw only, ms, before | After | Viewer at 1 period/s, mean ms, before | After | Frames per second, before | After |
|---:|---:|---:|---:|---:|---:|---:|
| 50M | 5.8–5.9 | 4.7–4.8 | 6.8–6.9 | 5.7–5.8 | 146–147 | 172–175 |
| 100M | 11.3 | 8.4 | 12.6–13.0 | 11.3–11.9 | 77–79 | 84–88 |

Draw only: medians of whole calls without a window, in alternating runs of both builds, three at 50M and one at 100M. The third new run at 50M is left out, because other work disturbed it: its fastest calls agree, its medians doubled. Viewer: three alternating 30-second trials each, 1080p. [All viewer trials](../research/notes/large-ring-draw-results.txt).

- **Why it was slow.** Without any writes to the image, drawing 50M took 3.4 ms instead of 5.7, and with one write per tracer the same. So four writes cost 2.3 ms.
- **What changed.** Two pixels next to each other share one 32-bit word, 16 bits each, and one addition does both.
- **What could go wrong.** 16 bits hold the light of 4,095 tracers. More would spill into the next pixel. A spill always takes light away, so the GPU compares the light added with the light in the image. If they differ, it draws that image and the next 60 with four writes. A test puts 200,000 tracers into a few pixels to force this.
- **What is left.** The check and the pass that waits for a spill cost about 0.7 ms at 50M. Below 10 million tracers that is more than the two writes save, so smaller rings are drawn as before.
- **Solid moons.** Rings with solid moons do the same, except in slow motion with more than four moons, where it is slower. Particles that splashed shine too brightly for 16 bits and keep four writes. [Note](../research/notes/solid-moons-draw.md).

## In version 0.3.0

23 December 2026, build 27880b6, the viewer at 1920×1080 with a moon that nobody touches, on the same card. Times in ms. At 0.5, the usual speed, three trials of 2,000 frames; at 1, two of 20 seconds; at 5, one.

| Tracers | Periods/s | Mean | Median | p95 |
|---:|---:|---:|---:|---:|
| 50M | 0.5 | 5.7–6.2 | 5.0–5.7 | 10.9–11.2 |
| 50M | 1 | 6.7–6.8 | 5.3–5.6 | 11.0–11.1 |
| 50M | 5 |  | 7.1 | 7.7 |
| 100M | 0.5 | 12.4–12.7 | 9.3–10.1 | 21.2–21.7 |
| 100M | 1 | 18.6–18.8 | 21.3–21.4 | 22.5–22.8 |
| 100M | 5 |  | 13.9 | 15.5 |

Up to one period a second this is slower than in the table above. There a step lasts so long that a jump at its end would be seen, so every particle is now drawn on its way through the step ([slow motion](../research/notes/slow-motion.md)). A frame in which a step ends then needs a pass to step and one to draw, 11 ms at 50M and 21 at 100M. At 100M and one period a second most frames are of that kind, and it runs at about 54 frames a second. Other work was going on during some trials; four times a frame took about a second.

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
