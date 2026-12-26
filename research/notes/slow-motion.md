# Slow motion without jumps

22 December 2026 · Claude · branch claude/smooth-solid · exploratory

**Question.** In slow motion a step of the ring lasts many frames, and Zach saw the particles jump when it ended. How far do they jump, and what does it cost to draw every one where it really is?

**Answer.** In every case in the table below the jump is gone: at most 0.05 pixels in the starting view, where it was up to 380. [What is left](#what-is-left) are a few cases outside it. With one moon it costs at most 1.2 ms more in a frame at 50 million, and up to 5 ms more in the frame in which a step ends. What a run computes has not changed by one bit.

**Earlier work.** Until now a particle went round the planet at a fixed distance until the step was over. Only particles close to a solid moon, or that had splashed, were drawn on their path ([solid moons](solid-moons.md)).

## What changed

- **Every particle on its way.** Drawing works out the coming step and stops it at the moment shown: the half kick that opens the step, then the exact orbit about the planet, or about the moon where the step is taken so. This is where the step ends, too. [`between.rs`](../../crates/cosmos-gpu/src/between.rs) does it for rings without solid moons, and `shown` in [`solid.rs`](../../crates/cosmos-gpu/src/solid.rs) for the others. Neither writes the state.
- **Even pulls.** The method gives a moon's pull in two kicks, so its path has a corner at every step. On screen the same pull comes evenly. Place and speed agree with the method at both ends of the step.
- **The tint comes by and by.** All particles that a step brought close to a moon changed colour together when it ended, 2,700 at once with one moon. Now each does when it comes close, at most 64 in a frame.
- **When.** While a step lasts a thirtieth of a second or longer, which is up to 0.76 periods a second, and in a small ring with solid moons always. And only if it fits into a frame ([`way.rs`](../../crates/cosmos-viewer/src/way.rs)). The card's own clock says what placing the particles takes. If that and the rest of the picture need more than a frame at 60 a second, the quick way it is, at any size. The time is remembered, and taken again every 5 to 60 seconds without being shown, so a card that gets faster gets the exact way back. The exact way starts at once, the quick one only where a step ends.
- **Replays and clips.** A replay waits for a whole recorded batch, which may be several steps. It is now drawn on a second copy of the ring that goes ahead one step at a time, if there is memory for one and no other ring is loading. It is given back ten seconds after it was last needed.
- **A picture that has not changed** is not worked out again, so a paused ring costs nothing.

## Jumps

A million particles, 0.03 periods a second, 60 frames a second, 1920 × 1080: a step lasts 51 frames. Twelve steps while the moon goes through the ring, and two steps 105 steps later. Each number is the largest jump at the end of a step, in pixels, without those that splash in that step. Those were tested with 200,000 particles: they jump by at most 0.00001 orbits.

| | Orbits of the starting moon | | Starting view | | Ten times closer | | Above 1 pixel there | |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| | before | now | before | now | before | now | before | now |
| Untouched ring | 4.3e-4 | 1.1e-6 | 0.27 | 0.001 | 1.6 | 0.005 | 1.2% | 0 |
| **One thrown, solid** | 9.7e-4 | 4.3e-6 | 0.43 | 0.003 | 5.3 | 0.01 | 1.0% | 0 |
| Heavy, solid | 5.3e-3 | 5.9e-6 | 3.5 | 0.003 | 40 | 0.02 | 52% | 0 |
| Two, solid | 1.7e-3 | 4.4e-6 | 1.0 | 0.003 | 7.4 | 0.01 | 4.7% | 0 |
| One thrown, about the moon | 0.10 | 9.2e-6 | 91 | 0.004 | 602 | 0.05 | 13% | 0 |
| Heavy, about the moon | 0.19 | 1.4e-4 | 92 | 0.05 | 824 | 0.37 | 62% | 0 |
| Two, about the moons | 0.10 | 1.3e-5 | 86 | 0.004 | 588 | 0.05 | 36% | 0 |
| One thrown, old files | 0.53 | 7.5e-6 | 288 | 0.003 | 793 | 0.06 | 13% | 0 |
| Heavy, old files | 0.62 | 3.7e-5 | 383 | 0.01 | 1541 | 0.08 | 62% | 0 |
| Two, old files | 0.59 | 8.3e-6 | 292 | 0.004 | 1362 | 0.03 | 36% | 0 |

"About the moon" is the method for moved moons when they are not solid, and "old files" the one before it. With a solid moon the jumps were already small. Without one they were what Zach saw.

![Sixteen frames before a step ends in blue, sixteen after it in yellow, jumps in red](slow-motion.png)

**Ten million,** one thrown moon, ten times closer: 0.02 pixels with a solid moon and 0.5 without.

**With the ring stopping the spray** (off by default) particles that nothing hits jump by up to 0.1 pixels ten times closer at a million with one moon, 0.7 with a heavy one, and 8 at ten million; only one in a thousand is above 0.005. For those that are hit, see the end of this page.

## Cost

RTX 5060 Ti, 1920 × 1080, starting view, median of 30 frames in ms, from the first command to an idle card. Sprites and the rest of the picture come on top, as before.

| Particles | | Between steps: quick way | Now | With a step: quick way | Now |
|---:|---|---:|---:|---:|---:|
| 1 million | One solid moon | 0.6 | 0.6 | 1.4 | 1.4 |
| | One, not solid | 0.0 | 0.6 | 1.0 | 1.4 |
| 10 million | One solid moon | 4.0 | 4.0 | 3.6 | 3.6 |
| | One, not solid | 2.0 | 2.9 | 2.3 | 3.6 |
| 50 million | Untouched | 4.8 | 5.0 | 7.3 | 11.6 |
| | One solid moon | 5.8 | 7.0 | 8.5 | 9.6 |
| | One, not solid | 5.3 | 5.9 | 7.6 | 12.5 |
| | Eight solid moons | 6.6 | 11.3 | 11.3 | 18.9 |
| | Eight, not solid | 5.5 | 10.9 | 13.3 | 20.7 |
| 100 million | One solid moon | 10.2 | 13.0 | 16.1 | 18.9 |
| | One, not solid | 9.4 | 10.8 | 14.5 | 24.0 |

At 10 million the card was in use by others now and then: the least times are 1.7 and 1.8 ms between steps with a solid moon, and 1.9 and 2.1 with a step. With solid moons the step and the picture share a pass. Without, the picture is a pass of its own, because a change to the kernel that steps could change how the driver rounds.

**The viewer** in slow motion with a moon thrown into the ring, on a screen with 360 frames a second: 1 and 10 million keep up with it (2.8 ms, the longest frame 3.5). 50 million take 7.7 ms with a solid moon and 6.3 without (median), the longest frame 10.9 and 13.5. 100 million with eight moons take the quick way, because the exact one would need 21.9 ms instead of 9.4. That was on this fast card; a slow one was only played through in tests, with made-up times.

**What replays cost.** While a replay is slower than its recorded batches there are two rings: 24 bytes a particle more, 28 with solid moons, so 1.2 to 1.4 GB at 50 million, and 0.3 GB more where the ring stops the spray. Every step is taken twice, once by the copy and once in the batch. The copy then starts again from there. When it is given back, one frame takes longer, about 25 ms for each GB ([loading](../../docs/LOADING.md#limits)).

A replay of batches of eight steps, one moon, median ms as above. Without the copy a solid moon waits for the end of the batch, and other rings are drawn the quick way:

| Particles | | Between steps: without | With the copy | The copy takes a step | After a batch: without | With the copy |
|---:|---|---:|---:|---:|---:|---:|
| 1 million | Solid | 0.0 | 0.6 | 1.4 | 1.4 | 1.4 |
| | Not solid | 0.0 | 0.4 | 0.7 | 0.6 | 0.8 |
| 10 million | Solid | 0.0 | 1.9 | 3.3 | 4.1 | 4.6 |
| | Not solid | 1.5 | 1.7 | 2.9 | 4.8 | 4.4 |
| 50 million | Solid | 0.1 | 7.2 | 14.3 | 19.3 | 20.2 |
| | Not solid | 4.9 | 5.7 | 12.5 | 18.3 | 19.2 |

**The ring patch does not jump.** Its drawing already used the exact path. The gap at the end of a step is 0.001 particle radii with gravity and nothing without, for 60,000 particles that move up to 6 radii in a step. A pair that touches bounces when the step ends, in one frame, but from the place where it is. So there was nothing to mend.

## What is left

- A particle that a solid moon hits turns within one frame. That is the splash itself.
- **Where the ring stops the spray** (off by default), a particle goes straight on until the short step in which something hits it is over. Then it jumps by up to 0.05 orbits, 18 pixels in the starting view. There are 8 to 96 short steps in a step.
- **Replays of old batches without solid moons.** A batch rounds otherwise than its steps one by one. Next to a moon that grows fast: when a batch of eight steps is over, 2 to 60 of 60,000 particles are up to 0.02 orbits from where the copy had them. All others are within 0.00001.
- **On a card that is too slow for it** the jumps are what they were.
- A replay whose recorded batches are longer than 16 steps still stands still and then jumps. That takes a run recorded at more than about 24 periods a second and played slowly.
- A replay of a large ring without room for the second copy.
- In old files a moon pulls as from a point. A particle that comes very close to it leaves at a great speed, on screen as in the run.
- With 50 million particles and eight moons, or 100 million and one, the frame in which a step ends takes longer than the 16.7 ms of 60 frames a second. Nothing jumps, but once a step a frame may come late.

## How to repeat it

`slow_motion N`, `slow_motion cost N...` and `slow_motion patch` ([source](../../crates/cosmos-gpu/examples/slow_motion.rs)). "Before" is the same program with the code of 67645e1. Pictures: [slow-motion.py](slow-motion.py). Tests: [slow_motion.rs](../../crates/cosmos-gpu/tests/slow_motion.rs) for the jump, the tint, the bits of a run however it is drawn, and replays; in the viewer's `way.rs`, `sim.rs` and `clip.rs` for when to draw which way, for the second copy and for clips. The sums of `solid_sums` over the state, the warnings and the tilts of long runs at 1 and 3 million are those of the old code.

## Together with the switch for the spray

Slow motion was first merged without the switch with which the ring stops the spray (ADR-048), because runs with that did not always repeat. [That is mended](spray-repeats.md). The two meet in these places:

- **The copy that goes ahead** has the ring's density too. A new density makes the old picture and the old copy useless, and the copy asks for the room that the spray needs.
- **The spray flies on the copy** if there is one, and to where a frame shows it before the other particles are placed. Otherwise the time for placing them would count the short steps.
- **Whoever is in the square around the moon** is drawn from there and not a second time from the ring.

In the tests ([slow_motion.rs](../../crates/cosmos-gpu/tests/slow_motion.rs)) solid moons with a density of 0.3 are a fourth way to step a ring. Two limits are wider there: particles that the spray hits jump by up to 0.05 orbits, because they go straight on until the short step in which it happens is over, and those that leave the square take the tint then.

**How even is it?** Frames of the viewer while the moon is in the ring, 1920 × 1080, RTX 5060 Ti, one run each, in ms. A frame that takes much longer than the ones around it shows as a small jerk, if the screen could have shown another picture in that time. A screen with 60 pictures a second has 16.7 ms for each.

| Particles, density | Speed | Most frames | Those with a step | Above 16.7 ms, each second |
|---|---|---:|---:|---:|
| 25 million, 0.1 | Slow motion | 4.6 | 7.6 | 0 |
| | 1 period/s | 5.6 | 8.5 | 1 |
| 50 million, passes through | Slow motion | 7.6 | 10.2 | 0 |
| | 1 period/s | 7.7 | 10.2 | 0 |
| 50 million, 0.1 | Slow motion | 8.4 | 15.0 | 0.4 |
| | 1 period/s | 11.6 | 18.2 | 15 |
| 50 million, 0.5 | Slow motion | 8.5 | 15.5 | 0.4 |
| | 1 period/s | 12.1 | 16.3 | 8 |
| 50 million, 0.5, heaviest moon | Slow motion | 10.0 | 26.4 | 6 |

So with the switch on, 50 million particles are uneven at normal speed, and with the heaviest moon in slow motion too. These are numbers. Nobody has compared them side by side on a screen.

**Single long frames** of 25 to 55 ms came in the first half second after the start, also without the switch: every twentieth frame then compiles a kernel, until the background has them all. In 6 runs with a throw 4,000 frames after the start there was none after frame 161 ([output](spray-rounding-results.txt)). One frame of 345 ms, seen once with the switch on from the start, did not come again. I think it is the switch's kernels, which are compiled together in one frame if it is turned on before the background is done. Since then the window waits for the background before it takes them ([Kernels](../../docs/LOADING.md#kernels)); that was timed without a window only.
