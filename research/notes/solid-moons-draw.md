# Drawing solid rings with two writes per particle

22 December 2026 · Claude · exploration · code: [`solid.rs`](../../crates/cosmos-gpu/src/solid.rs), [`light.rs`](../../crates/cosmos-gpu/src/light.rs)

**Answer.** At 50 million particles a frame takes 0.5 to 0.6 ms less, and the picture is the same to the last bit. The exception is slow motion with more than four moons: there two writes are slower, so it keeps four.

**Question.** Rings without solid moons are drawn with two writes for each particle when a frame does not step ([docs/OPTIMIZATION.md](../../docs/OPTIMIZATION.md#drawing-without-a-step)). Can rings with solid moons do the same? Particles that have splashed shine ten times brighter, so they fill the 16 bits of a pixel ten times sooner.

## Times

Viewer, mean ms a frame, three trials of each build in turn ([all of them](solid-moons-draw-results.txt)):

| Moons | Periods/s | Before | After |
|---|---:|---:|---:|
| One thrown | 0.1 | 6.2 | 5.7–5.8 |
| One thrown | 1 | 7.5 | 6.9 |
| Eight | 0.1 | 8.3–8.4 | 8.4–8.5, still four writes |
| Eight | 1 | 8.0 | 7.4 |

Drawing alone without a window, median ms, two runs that agree within 0.1:

| Moons | At normal speed: four writes | Two | In slow motion: four | Two |
|---:|---:|---:|---:|---:|
| 2 | 5.7 | 4.7 | 5.6 | 4.7 |
| 4 | 5.7 | 4.8 | 5.7 | 5.3 |
| 6 | 5.8 | 4.8 | 5.9 | **6.7** |
| 8 | 5.8 | 4.9 | 6.3 | **8.4** |

In slow motion (up to 0.3 periods/s) every particle near a moon is drawn on its exact path. I do not know why that kernel gets slower with two writes and many moons. It is not the pass that waits for a spill, which costs 0.3 ms.

## What went wrong first

**Bright particles in shared words.** In the first version splashed particles were added to the 16-bit halves like the others, with ten times the light. That gave the right picture. But the slowest twentieth of frames with one moon got 0.4 ms slower, and one moon at 1 period/s gained nothing. My explanation is that a splash puts hundreds of them into the same few pixels, so that many frames had to be drawn twice. Now those that splashed go straight into the image with four writes, and only the others share words. The rule that finds a spill is therefore the old one: it compares the light added to the shared words with the light found in them, and both fit in 32 bits.

**Letting the graphics card size the waiting pass.** The library cannot do that with wgpu.

## Is the picture the same?

- 4,000 particles, a quarter of them splashed, all in at most four pixels: one pixel holds 155,000 light, more than twice what 16 bits hold. Same picture as with four writes for all, although the others alone never fill a word.
- 200,000 particles in the same few pixels: here the others spill too, the card notices, and draws that image and the next 60 with four writes. Same picture in all 72 images, with and without exact paths.
- Runs at 50 million with one and eight moons: every sum over state and pictures is the one from before.

## What it does not show

One graphics card and driver. At 5 periods/s nearly every frame steps, so nothing changes there.

**Reproduce.** `cargo test --release -p cosmos-gpu --test solid two_writes -- --nocapture`. The viewer with `--tracers 50000000 --solid --no-slow --speed 1 --frames 900` and a `--script-moon`.
