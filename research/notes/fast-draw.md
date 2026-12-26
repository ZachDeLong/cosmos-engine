# The same picture in less time on the graphics card

24 December 2026 · Claude · `claude/fast-draw`, from `claude/controls` at 5b0e39d · exploratory (Tier 2), no accuracy claim

**Question.** Where does the graphics card's time go in the heavy moments, and what of it can go without a change to the picture or the physics?

## Goals, written before the judged runs

Times are of the card's own clock, RTX 5060 Ti. A goal that is missed is said with its number, and is not moved.

1. **Black hole,** 2560 x 1440, one look with everything that belongs to it (disc's texture, rays, camera): 99% of frames under 10 ms, in the accurate and the movie look, at every place of `hole_time`.
2. **Saturn's ring of 50 million, torn,** 2560 x 1440: 99% of frames under 16.7 ms, between steps and with one.
3. **No place slower than before:** by more than what two runs of the same build differ.
4. **Physics:** the state after a run is the same to the last bit. Pictures of the ring too.
5. **The accurate look of the hole** passes the gates of [EXP-060](../../docs/validation/black-hole-spin-protocol.md) with the limits it has, and its own tests unchanged.

## The black hole

Card time of a picture in ms, median / 99%, 120 frames a place, processor 12% and card 0% busy before (`hole_time`). Before is the build of 5b0e39d.

| Place, look | 1600x960 before | after | 2560x1440 before | after | 3840x2160 before | after |
|---|--:|--:|--:|--:|--:|--:|
| start, accurate | 1.55 / 3.60 | 1.77 / 2.01 | 3.14 / 5.40 | 2.84 / 2.99 | 6.62 / 8.71 | 5.23 / 5.42 |
| start, movie | 1.99 / 4.22 | 1.94 / 2.08 | 4.12 / 6.29 | 3.18 / 3.33 | 8.71 / 10.83 | 5.93 / 6.14 |
| edge of the disc, accurate | 2.13 / 4.50 | 2.18 / 2.32 | 4.86 / 6.92 | 3.54 / 3.75 | 9.89 / 12.02 | 6.30 / 6.53 |
| edge of the disc, movie | 2.39 / 4.47 | 2.24 / 2.46 | 5.43 / 7.52 | 3.69 / 4.39 | 9.44 / 11.53 | 6.62 / 8.32 |
| close, accurate | 1.83 / 3.88 | 2.04 / 2.29 | 2.92 / 4.97 | 3.07 / 3.80 | 5.73 / 7.75 | 5.05 / 5.46 |
| close, movie | 2.56 / 4.55 | 2.09 / 2.37 | 4.30 / 6.37 | 3.36 / 3.57 | 8.50 / 10.56 | 5.84 / 6.06 |
| a star falls in | 6.03 / 9.10 | 4.75 / 7.05 | 8.41 / 11.44 | 6.23 / 8.55 | 13.09 / 16.06 | 8.05 / 10.32 |

Medians in the accurate look rise by up to 0.4 ms at some places. Every third picture used to paint the whole texture of the disc (2 ms); now each paints a strip. What a player notices, the longest pictures, fell everywhere.

**What changed.** One ray for each 4 x 4 pixels where that is as good as a ray for each, and own rays at edges, the photon ring and folds of the sky. The texture is painted ahead in 3 to 12 strips and then swapped. Our own shaders run without the counter that wgpu adds to every loop, as each of them ends by its own count; reads stay checked. `COSMOS_BOUND_LOOPS=1` brings the counters back.

**Same picture?** 68 pictures in motion at 2560x1440, in steps of 255:

- Accurate look: at most 2 apart, but for 6 to 13 pixels of a picture on the rims of stars from far away (at most 117; the star is as large and in the same place).
- Movie look: mean at most 0.54, at most 1.1% of a picture more than 4 apart, at most 85 pixels more than 16 apart. The texture is up to 12 pictures older or newer, and turns as before. By eye I see no difference, seam or smear.
- [EXP-060](../../docs/validation/black-hole-spin-final.md), final run again: 32 of the 32 gates that could be judged pass. Rays, falls, heat and images give the same files as run 7 to the byte, and 2,128 of 2,129 colours are the same. The line shapes and the check against Gyoto were not judged again, as their reference files are not here, but their inputs are those same bytes. The judge wants the colour curves in steps of 1 nm; I filled in ours of 5 nm, and run 7 passes with them too. The hardest view went from 8.3 to 6.1 ms (accurate) and 12 to 6.4 (movie).

## The ice up close

**Mostly the sum over all pairs, and then a pause.** With 60,000 particles a frame costs the card 10 to 12 ms. Drawing is 1.9 to 3.2 of that at 2560x1440. The rest is the pull between all pairs, which [ADR-047](../../decisions/ADR-047.json) keeps for up to 60,000. The window then waits on purpose until 16.7 ms are over, so the median of 16.6 says nothing about the work.

- **Drawing:** 3.07 to 2.70 ms seen from low down, 0 to 0.02 elsewhere. A sphere behind another is now left out before its exact depth is worked out. Pictures: 6 of 27 million pixels are 1 step off.
- **The sum over all pairs:** five other ways of writing it, all thrown away. Asking once per 32 particles which image is nearest was 18% slower and changed bits on this card. The same without unrolling: 22 to 48% slower. Reading from memory instead of a shared tile: about 50% slower, and with both changes 53 to 69%. Unrolling alone: from 2% faster to 4% slower.
- **What would help is a decision:** gravity on the mesh takes 0.28 ms at 60,000 instead of 10, and is closer to the exact pull (0.55% off, against 1 to 3%). It changes the default solver, so it needs a preregistered study. I did not make one.

## The torn ring of 50 million

By the card's clock the goal was held before I began: at 2560x1440 a picture that steps and draws takes 9.4 to 12.3 ms (99%: at most 13.5), one between steps 7.1 to 9.4 (`ring_time`). I found nothing that brings it down.

- **Leaving out pieces that nobody sees** in the exact way of drawing cost up to 0.9 ms more than it saved. Removed. Letting the card itself decide how much to do failed: CubeCL keeps many things in one buffer, and wgpu does not allow that buffer to be read and written at once.
- **The slow pictures of 15 to 22 ms are the program's own timing.** Every eighth picture came 17 ms after the last, and the next one 1 to 3 ms later. The table is one run each in the window, ring torn, from present to present. Others used 20 to 29% of the processor and 2% of the card.

| Timing of the ring in `main.rs` | Median | 95% | 99% | Mean |
|---|--:|--:|--:|--:|
| as it was | 9.26 | 16.90 | 19.50 | 9.37 |
| drawing not timed | 9.12 | 10.06 | 19.52 | 9.31 |
| drawing and steps not timed | 9.23 | 10.18 | 11.99 | 9.32 |
| with 420ce53 of `claude/smooth-frames` | 9.09 | 10.27 | 19.50 | 9.28 |

The mean stays, so the card does the same work and only the presents bunch up. How the timing holds up the present I have not proven. CubeCL's helper thread waits for the card with a lock of wgpu that presenting needs, which would fit. `main.rs` is not in this branch, so nothing of this is mended here.

## The other places

In the window at 1600x960, one run each, before and after (median ms): ring 1.15 and 1.15, Solar System 0.88 and 0.88, at Earth 1.06 and 1.01, at Saturn 0.81 and 0.85, Saturn's ring after a throw 2.78 and 2.80, ice after the throw 2.73 and 2.59. Hole: 7.9 and 7.5 accurate, 8.8 and 7.0 movie (99%: 10.7 and 9.7, 11.5 and 8.3). Other programs used 20 to 58% of the processor, so most of these do not count as judged times. Two that rose, Saturn's ring before the throw (2.10 to 2.36) and from outside (0.93 to 1.02), had 58 and 36% of it taken after, 21 and 20% before.

The window of the hole spends what it gains: it takes up to four looks at a pixel until a picture lasts about 11 ms.

## Not shown

One card, one computer. Line shapes and Gyoto not judged again. Not counted: the moment of the throw into 50 million. On the built-in AMD graphics each place starts and draws one picture without an error (ring, ice, hole, Solar System, Saturn's ring, 1280x720); speed and motion there were not judged.

**Tests.** Clippy is clean and all but one test pass. The one that fails, `patch_mode::tests::closing_the_panels_leaves_a_way_back`, also fails in 5b0e39d: it looks for a button "Controls" that is now called "Numbers". The outer tests of the viewer ran on the built-in graphics, the rest on the RTX. `late_picture` and `cargo research validate gpu` were not run.
