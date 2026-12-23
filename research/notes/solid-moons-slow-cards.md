# How long do solid moons keep a slow graphics card busy?

23 December 2026 · Claude · `claude/release-fixes`, on aa36f8e · exploratory (Tier 2), no accuracy claim

**Question.** Windows resets a graphics driver that is busy with one submission for two seconds. Steps about the moons are capped at 256 a frame for that reason ([ADR-046](../../decisions/ADR-046.json)). Solid moons were not: they took up to 1,024 in one dispatch. Is that too long, and what does a limit cost?

**Earlier work.** ADR-046 gives 1.9 s for 1,024 steps about the moons on built-in graphics. [Solid moons](solid-moons.md) were timed on the RTX only.

## Answer

**Yes, it was too long.** On the graphics built into a Ryzen 7 9700X, 1,000 steps of 1 million particles take 1.1 s with one solid moon, 2.2 s with eight, and 3.8 s after eight of the heaviest have merged. A dispatch that long was never tried here, because a reset would have hit other programs. These are sums of shorter ones.

**Now no dispatch and no submission holds more than 100 million tracer-steps,** which that card does in 0.1 to 0.4 s. In a live run a frame takes at most 256 steps, and no more than fit in a tenth of a second by the card's own clock. A longer batch, as a file may hold it, comes in pieces.

**The pieces end with the same bits as the whole.** That takes a trick, because the kernel ends every dispatch with half a kick and begins the next with the other half, and two halves round otherwise than one whole. So the moons are twice as heavy in the row that ends a piece, and weigh nothing in the row that begins the next one. The kernel is as it was.

**It costs an RTX 5060 Ti next to nothing.**

## Times

Milliseconds by the card's own clock. `n` steps in one dispatch, the longest of three, 1 million particles. The computer was busy with other work.

| Moons | Built-in, 16 steps | 64 | 100 | RTX, 100 | RTX, 256 |
|---|---:|---:|---:|---:|---:|
| One of 1e-5, thrown | 30 | 86 | 131 | 3 | 9 |
| Three of 1e-5 | 37 | 91 | 123 | 4 | 8 |
| Eight of 1e-6 | 58 | 191 | 280 | 8 | 22 |
| Eight of 3e-4, which merge | 55 | 229 | 389 | 14 | 35 |

While another program used the built-in graphics too, the same calls took up to four times as long.

Seeks on the RTX, in pieces of 100 million tracer-steps and as before (1,000 million), median of six:

| Particles | Steps | One moon, now | Before | Eight of 1e-6, now | Before |
|---:|---:|---:|---:|---:|---:|
| 1M | 480 | 19.7 | 18.7 | 48.5 | 51.7 |
| 5M | 140 | 28.4 | 29.1 | 87.6 | 69.8 |
| 10M | 72 | 31.9 | 30.9 | 90.9 | 88.8 |
| 25M | 28 | 32.5 | 30.6 | 94.8 | 87.0 |
| 50M | 12 | 27.3 | 27.2 | 75.1 | 75.4 |

## Are the bits the same?

- **The kernels.** The WGSL of all 123 kernels that `ring_rounding -- kernels` uses is the same before and after, but for a hash of the build in each entry point's name (`CUBECL_DEBUG_LOG`, RTX). The 100 kernels it steps with end in the same checksums in both builds.
- **The pieces.** Batches of 61, 1, 40 and 3 steps, whole and in pieces of 25, 7 and 1, with 1, 2, 3 and 8 moons, compared by a checksum over every word that a step changes. RTX: 5,176 comparisons at 1 million and 2,788 at 3 million, over 20 s for each number of moons. Built-in graphics: 176. One in four is the whole again. None differed.
- **A test** does the same with drawing, mergers and rings in chunks: `a_long_batch_in_pieces_ends_like_the_whole`.

A run and its replay do not depend on this: both cut a batch at the same steps, which follow from the size of the ring alone.

## What it does not show

- **A slower card.** With one of a fifth of this speed, the heaviest merged moons would again take two seconds. The live run's own limit goes by the card's clock, but a replay's pieces do not.
- **The untouched ring** still takes up to 1,024 steps in one dispatch, as in v0.2.0. On the built-in graphics 98 took 0.12 s, so that is more than a second.
- **A window on the built-in graphics, undisturbed.** Another program had that card to itself most of the time. In the start with two moons and six more, at 300 periods a second, the longest steps of a frame took 268 ms with both programs running. Several starts ended in the first frames, at one step a frame, because the driver gave up ("device is poisoned"). The build before this change does that too (3 of 12 starts). I did not find out why, or whether it happens when nothing else uses that card.

**Reproduce.** `cargo run --release -p cosmos-gpu --example solid_pace -- time 1000000 16 64 100`, `batches 1000000 480` and `same 1000000 20`. For the built-in graphics set `VK_LOADER_DRIVERS_SELECT='*amd*'`.
