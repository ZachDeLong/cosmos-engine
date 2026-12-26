# The active Sun

24 December 2026 · Claude · `claude/sun-active`, with `claude/release-0.4` · Tier 1, no accuracy claim, no change to physics, kernels or formats · for [ADR-071](../../decisions/ADR-071.json), after [the living Sun in the joined game](sun-in-game.md)

## What was asked

Eruptions without a visible edge, a Sun that looks as if it were at work, and real pictures of the active Sun as the measure for both.

## The measure: real pictures

Pictures and films of NASA's Solar Dynamics Observatory at 304 Å were laid beside ours and are neither in the game nor in the repository. What they show, and what follows from it:

- Light of helium at some 50,000 degrees, which no eye sees. NASA gives it a scale from black over ember red and gold to white. Ours has the same.
- The disc has no dark edge. On that scale the ring from 0.93 to 0.98 of the radius is 0.98, 1.12 and 0.89 times as bright as the middle (15 December 2019, 10 February 2022, 8 August 2024). Ours: 0.98 to 0.99.
- An eruption is a tangle of threads with both feet in the ground. It has no border.

## No cut edge

The old eruption was gas in a box that every line of sight was marched through. Where the box or the march ended, the gas did. Now there is no box: an eruption is some 5,000 threads in 21 bundles, loops under them, and up to 5,000 pieces that fall. What was found on the way and mended:

- The wave on the ground was only worked out up to 90 Mm before its front, though its ragged front runs up to 57% further: a circle could cut it.
- Pieces that fell did not fade when an eruption had to make room for the next one, and those that landed in its last 1.6 minutes were cut off with it.
- A smooth pale arc ran ahead of the rope. It is gone.

Two tests look for such an edge, over 36 eruptions of all kinds and sizes. The first follows the numbers over the whole life: both feet stay over 3 Mm deep, light begins and ends at nothing, no piece is drawn that does not land, and a rope moves by 0.82 Mm at most from one picture to the next. The second draws 69 pictures from outside and from low over the ground and measures how many threads end on one line, straight or along a height. That share is 0.48 at most. If the same pictures are cut on purpose, it is over 0.6 in 33 of them; it is not proven that a cut in a single small picture would be found.

## What there is now

- Three kinds of eruption: about half tear off, three in ten fall back whole, one in five is a jet. The first one that somebody sees always tears off. The shares are made up.
- **Quiet**, **Usual**, **Very active**. Very active has the groups of spots of 8 August 2024 on one side and up to two eruptions at a time.
- From minute 11 on the threads of an eruption fray: they get shorter, wavier, and fall into shreds.
- Blades of gas at the edge, up to 6,000 places of 48.
- On the screen: the fusion is deep inside and this is its heat arriving at the surface; the colours are given, not seen; what is real and what is made up; that eruptions come more often than in truth in slow time.
- Words at the Sun lie on a dark plate: low over the ground the small print could not be read before.
- Only our own Sun has these colours. Thrown stars keep those of the hydrogen filter, and their line says so.

## Shimmer

`a_slow_camera_sees_no_shimmer` found real flicker: hard ridges in patterns hardly wider than a pixel. Ridges are now as round as a pixel can show. From 0.6 radii the ground alone went from 0.0115 to 0.0029 (limit 0.004). The fringe seen from afar fades before it is as thin as a pixel, and loops are softer where a pixel is over 1.5 Mm wide, which it is not at 1440p before the whole disc.

The grains had been made to live 9 minutes for more life. Measured is that half of the picture is another one after five, so it is 14 now: likeness 0.36 after five minutes, 0.08 after twenty.

## The way there

The far Sun gives the same light as the near one, but goes through the curve that all planets go through (`tone_fs`), the near one through the film of its own camera. As shown the blue is some 22 of 255 apart. With the film's curve on both sides all colours are within the unmoved limit of 25, and that is what the test compares until the whole game has one camera. From one picture to the next the colour changes by 3.0 of 255 at most on the whole way.

## Frame times

Goals as in [the note before](sun-in-game.md): 99% of frames under 16.7 ms at every place, none over 33 ms once one is there. RTX 5060 Ti, 2560x1440, monitor of 180 Hz, the window's own clock (`--frame-log`), by the game's own schedule (`--belt-at`), 25 December 2026, 02:15, commit `ae32b68e`. All programs together held 15% of the processor. Milliseconds:

| Place | Frames | Median | 99% | Worst | Over 16.7 | Over 33 |
|---|--:|--:|--:|--:|--:|--:|
| The first flight there | 1,180 | 5.6 | 9.9 | 10.7 | 0 | 0 |
| The whole Sun | 1,440 | 5.5 | 6.2 | 6.7 | 0 | 0 |
| An eruption | 3,899 | 5.6 | 6.4 | 7.1 | 0 | 0 |
| More active, while it is painted | 1,866 | 7.7 | 8.9 | 53.0 | 2 | 1 |
| An eruption, very active | 756 | 7.9 | 8.8 | 9.5 | 0 | 0 |
| Two eruptions at once, very active | 2,019 | 7.9 | 8.8 | 9.5 | 0 | 0 |
| Down to the loops | 979 | 8.3 | 9.8 | 10.0 | 0 | 0 |
| Low before the loops | 975 | 8.2 | 9.3 | 11.0 | 0 | 0 |
| An eruption from there | 2,399 | 9.2 | 10.3 | 11.0 | 0 | 0 |
| Back to the planets | 1,329 | 5.6 | 14.1 | 21.4 | 4 | 0 |
| There again | 1,451 | 7.4 | 8.5 | 10.0 | 0 | 0 |
| All | 18,293 | 7.4 | 10.0 | 53.0 | 6 | 1 |

The first goal is **met** everywhere. The second is **missed once in each run**: after another activity is chosen one frame is late, by 37, 64, 36 and 53 ms in four runs. It comes when the memory of the new Sun is made, some 0.7 s before that Sun is shown; why it takes so long is not proven. Two things found while looking for it are mended, and neither removed it: the pieces of the new Sun piled up on a slow card, and both Suns were drawn whole in one frame when they changed.

A run while other programs held 98% of the processor does not count. In it 99% were within 17.2 ms on the first flight and 40 ms in an eruption, and the longest frame took 320 ms.

## Open

- The dark rope before the disc is one dark band. Real filaments are braided from finer threads.
- One camera for the whole game; then the curve in the test of the way there goes.
- The painted surface lags behind an eruption above some four minutes a second, as before.
