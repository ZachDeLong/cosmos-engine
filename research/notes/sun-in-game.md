# The living Sun in the joined game

24 December 2026 · Claude · `claude/sun-in-game`, from `claude/smooth-frames` with `claude/fast-draw` and `claude/sun-extreme` · Tier 1, no accuracy claim, no change to physics, kernels or formats · for [ADR-068](../../decisions/ADR-068.json)

## Goals, written down before the runs that are judged

On a quiet PC, RTX 5060 Ti, 2560x1440, on the window's own clock (`--frame-log`), from one present to the next:

1. At every place around the Sun and during an eruption, 99% of frames take under 16.7 ms and, once one is there, none takes over 33 ms.
2. The median is near 10 ms or less.
3. While the Sun opens the picture keeps moving.

"Quiet" as in [the note on smooth frames](smooth.md): others use under 10% of the card and 25% of the processor. What misses a goal is listed as missed, with its number; the goals stay.

## How a player gets there

Open the game, throw the first moon, press **To the planets** at the top, and double-click the Sun or its name. After six seconds one stands before it. **Esc** or **Back to the planets** leads back, two times **Esc** from the planets to the ring, which has waited. No option is needed.

At the Sun: **Eruption** (E) starts one where it can be seen, a click on the edge starts it there, and now and then one comes by itself. **Down to the loops** (L) goes low over the ground. The Sun has its own time, from real time to 8 minutes a second; the planets wait meanwhile.

## How it is made

One camera and one Sun. From a disc of 0.07 to 0.16 of the picture's height, today's golden Sun and the grade "Extreme" are drawn for the same view and minute, and one is laid over the other. Half way, middle and size agree within 1.5 pixels and 1.5%; the near one was darker (green 141 against 183 of 255), so it begins 1.8 times as bright and comes to its own light while one gets nearer. From one picture to the next the disc's colour changes by 2.8 of 255 at most.

Everything the near Sun needs is made on a thread of its own. A card of its own begins with the finest maps whatever the first measurement says, because that gave 4 to 78 ms for the same work when something else was running; the time of the pictures decides from then on, in five steps. Graphics built into a processor keep today's Sun, without eruptions.

## Real and made up

Real: size, how high loops and clouds reach, how fast gas rains down (70 km/s) and an eruption climbs (450 km/s), and that its pieces fall with the Sun's true pull. Made up: which spots there are, and how an eruption tears loose and glows. The glow around the Sun is shown far too bright. All of this is on the screen.

## Results

Judged: the run of 20:05 on 24 December, `f52d7ea`. Others had 3% of the card, but 31% of the processor when it began, a little over what counts as quiet. Two runs before it, at 18:57 and 19:21, had 99% of the processor taken by other builds; the last column has their numbers. Milliseconds:

| Place | Median | 99% | Worst | Over 33 ms | Busy: 99%, worst |
|---|--:|--:|--:|--:|--:|
| The flight there, first time | 5.4 | 21.5 | 57 | 13 | 13, 31 / 25, 108 |
| The whole Sun | 8.8 | 10.1 | 10.6 | 0 | 15, 24 / 34, 71 |
| An eruption | 6.4 | 9.9 | 25.7 | 0 | 16, 50 / 28, 61 |
| Low before the loops | 7.5 | 8.3 | 8.9 | 0 | 19, 40 / 15, 36 |
| An eruption from there | 8.4 | 9.8 | 13.5 | 0 | 22, 65 / 20, 39 |
| Back, and there again | 1.1, 1.5 | 1.8, 9.8 | 6.8, 10.4 | 0 | |
| All, once open | 5.4 | 10.0 | 57 | 13 | 20, 65 / 26, 108 |

1. Around the Sun and in an eruption: **met** at all twelve places, 99% within 15.3 ms at most and none over 26 ms. On a PC whose processor is taken by something else it is **missed**.
2. The median: **met**, 8.8 ms at most.
3. The picture moves while the Sun comes: **met, with a flaw**. For some five seconds of the first flight there, 13 pictures took 33 to 57 ms, in a different part each time. The near Sun is made on its thread about then, which is likely the cause but not shown. The second flight had none.

The button in the ring stopped the picture for 107 and 225 ms while the Sun's pipelines were made on the window's thread. They are made beside it now, and no such stop was seen in the two runs after. The way back to the ring stopped it for 490 and 230 ms on the busy PC, and not in the run after.

`/verify --places sun` plays the whole way from the opened game and back to the ring: no fault, and its pictures were looked at. It counts no times, as others used 28 to 46% of the processor.

The whole test suite found four things, all mended: a double click on the Sun could go to a planet whose name lay over it (likely; the test failed two times and did not say where it flew); a film's picture could be behind its time; and two older tests did not know that planets wait at the Sun and that it is made on a thread. `a_clip_does_not_change_the_run` failed once in the suite ("only a replayed run can seek") and passed when run again; not looked into.

## Open

- The asteroids fade out near the Sun, and a thrown star before the Sun brings back today's Sun until it is gone: the near one leaves no depth behind.
- Above some four minutes a second the painted surface lags behind the eruption.
- "How active the Sun is", and two eruptions at a time, are on `claude/sun-active`: they work on built-in graphics and are not timed.
