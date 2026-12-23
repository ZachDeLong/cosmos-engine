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

**What replays cost.** While a replay is slower than its recorded batches there are two rings: 24 bytes a particle more, 28 with solid moons, so 1.2 to 1.4 GB at 50 million. Every step is taken twice, once by the copy and once in the batch. The copy then starts again from there. When it is given back, one frame takes longer, about 25 ms for each GB ([loading](../../docs/LOADING.md#limits)).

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
- **Replays of old batches without solid moons.** A batch rounds otherwise than its steps one by one. Next to a moon that grows fast: when a batch of eight steps is over, 2 to 60 of 60,000 particles are up to 0.02 orbits from where the copy had them. All others are within 0.00001.
- **On a card that is too slow for it** the jumps are what they were.
- A replay whose recorded batches are longer than 16 steps still stands still and then jumps. That takes a run recorded at more than about 24 periods a second and played slowly.
- A replay of a large ring without room for the second copy.
- In old files a moon pulls as from a point. A particle that comes very close to it leaves at a great speed, on screen as in the run.
- With 50 million particles and eight moons, or 100 million and one, the frame in which a step ends takes longer than the 16.7 ms of 60 frames a second. Nothing jumps, but once a step a frame may come late.

## How to repeat it

`slow_motion N`, `slow_motion cost N...` and `slow_motion patch` ([source](../../crates/cosmos-gpu/examples/slow_motion.rs)). "Before" is the same program with the code of 67645e1. Pictures: [slow-motion.py](slow-motion.py). Tests: [slow_motion.rs](../../crates/cosmos-gpu/tests/slow_motion.rs) for the jump, the tint, the bits of a run however it is drawn, and replays; in the viewer's `way.rs`, `sim.rs` and `clip.rs` for when to draw which way, for the second copy and for clips. The sums of `solid_sums` over the state, the warnings and the tilts of long runs at 1 and 3 million are those of the old code.

## When the switch for the spray comes

This branch is slow motion without the switch with which the ring stops the spray (ADR-048), because a rare fault in that is not understood yet: now and then a replay at 50 million differs from its run in a few particles. The same work together with the switch, and tested with it, is claude/smooth at b2baf0b. Slow motion itself does not need the switch, but these lines of it have to come back with it. Without them a replay may be drawn on a copy that knows nothing of the density, or that takes more memory than was asked for.

**[`ring.rs`](../../crates/cosmos-gpu/src/ring.rs)**

- `state_of`, and with it `Placed` and `Ahead::of`: the density's bits as a third part. Otherwise a new density leaves an old picture and an old copy.
- `kind` and `Ahead::kind`: `self.density > 0.0`. The copy needs other buffers then.
- `twin`: `density: self.density`. `become_like`: `self.density = of.density`, before anything is copied, because it decides which buffers `changing` lists.
- `put`, which `restore` and `become_like` share: `contacts.restored()` with a density and `contacts.all_old(client)` without, at the end. It takes the client for that.
- `ahead_bytes`: half a byte a particle and 64 more for solid moons, and `contacts::memory(self.n, self.dt)` with a density.
- `fly_to`: `self.within(tau)` first, then `self.further_on(..)`, so that the spray flies on the copy too.

**[`solid.rs`](../../crates/cosmos-gpu/src/solid.rs)**: `if !away` around `add_light` in `wh_solid` and around the drawing in `show_solid`, with `tint` and no longer `mark`.

**[`main.rs`](../../crates/cosmos-viewer/src/main.rs)**: `self.fly()` before `self.place_particles()`, or the time for placing the particles counts the short steps of the spray.

**[`sim.rs`](../../crates/cosmos-viewer/src/sim.rs)**: `held` adds `spray_bytes()` to what the copy takes.

**Tests:** in [`slow_motion.rs`](../../crates/cosmos-gpu/tests/slow_motion.rs) solid moons with a density of 0.3 as a fourth way in `METHODS`, a call of `fly_to` before every picture, who is fresh among the words that are compared, and the memory of the copy with a density of 1. Two limits are wider there: particles that the spray hits jump by up to 0.05 orbits, because they go straight on until the short step in which it happens is over, and those that leave the zone take the tint then.
