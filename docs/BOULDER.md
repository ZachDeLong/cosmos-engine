# A boulder to throw into the ring patch

Design draft · 22 December 2026 · Claude · **for Zach to approve or change** · nothing of it is in the game. Numbers: [trial](../research/notes/boulder.md), on the processor, no accuracy claim.

**In short.** Press **B**, grab the boulder and fling it, as you do a moon. It ploughs through the ring, leaves a lane as wide as itself and throws ice high above and below. After one orbit, 8 seconds, it has stirred up everything around it. Then it slows down and stays, as a small moon that clears a gap of its own. It is a plough more than an explosion: the ring is only a few particles thick, so most of them are pushed aside.

![Six moments of a throw](images/boulder.jpg)

*From the trial, drawn by a script and not by the game. Boulder of 20 particle radii, thrown at 250, 60,000 particles.*

## What you do

1. **B**, or a button. Time stops, and a boulder sits in the ring where you look, sunk in halfway.
2. **Grab it and let go while moving.** It flies the way your hand went and as fast, up to 300: across the view in a second. A line shows its way. Let go while still, and it starts as a small moon right there. **Esc** takes it back.
3. **The first hit is slow.** For about 3 seconds the boulder crosses a quarter of the view a second. Then time speeds up to where you had it. The view goes along until you turn it.
4. Grab it again whenever you like. **Throw again** goes back to just before the throw. **Take it out** removes it. **R** starts a new patch without it.

**Size:** 5 to 30 particle radii, 20 at first. It is the same ice, so 20 radii weigh as much as 8,000 particles. One boulder at a time.

## What it does

| Boulder, radii | 10 | **20** | 30 |
|---|---:|---:|---:|
| Lane, radii wide: at first, after 2 and after 4 seconds | 26, 20, 8 | **47, 30, 15** | 64, 39, 20 |
| Most particles over 20 radii above or below at once, of 60,000 | 2,200 | **7,900** | 15,500 |
| Slowed to a third after about | 7 s | **20 s** | 50 s |

*Thrown at 300, no gravity. The 20 and 50 s are extrapolated from the first 9. At 100 the lanes are nearly as wide, and a seventh to a tenth as many particles fly. A denser ring has the same lane and more spray.*

- **It hits, and the ring hits back,** by the same rule as between two particles. What a particle gains, the boulder loses. Without gravity, [REBOUND](https://rebound.readthedocs.io) gives the same slowing and spray within 5%.
- **It pulls, and is pulled,** the same way with direct sum and with the mesh: added particle by particle, from its nearest copy.
- **With clumps the lane is hard to see,** because the gaps between them are as wide (picture 2; 4 is without gravity).
- **At the edge** it leaves and comes back in on the other side, like every particle. So every copy of the patch has its own boulder. At 60,000 particles you see them, 614 radii apart. At 2 million it is 3,545.
- **It stays.** After a small one (10) the clumps are back in half a minute. A large one (20) goes on shaping the ring: after five orbits it is half as full for 100 radii on both sides, and two streams of ice run up to the boulder (picture 6).

## What is invented

- **The boulder:** a smooth ball that never breaks, turns, rubs or sticks. Not breaking is right: with particles of 1 m radius the fastest throw is 6 cm a second, and ice shatters [above about 10 m a second](https://arxiv.org/html/1709.08768v2).
- **The bounce** keeps half the speed. By [the law most ring studies use](https://arxiv.org/html/2312.14082) it would be a quarter here. Then the lane is the same, and a third fewer particles fly above 50 radii.
- **The start.** The particles in the boulder's place are moved to free places elsewhere in the patch.
- **The copies** all hit at the same moment, so the whole patch begins to swing, here by up to 28 radii. The view swings along, so you would not see it.
- Your hand's push, the slow motion and the boulder's looks.

## What it costs

| Milliseconds, of 16.7 a frame | 60,000, direct sum | 2 million, mesh |
|---|---:|---:|
| A frame today (partly estimated at 2 million) | 13.1 | 14.2 |
| **First hit, slow** (estimate) | **13.2 at most** | **14.3 at most** |
| **Thrown at 300, normal speed** (estimate) | **13.5** | **17.5** |

- **Why a fast throw costs more:** the boulder may move only 1.25 radii at a time, or it slows down too fast. At 300 that takes three moves in each of today's steps, and each needs a new sort and new contacts. In slow motion one is enough.
- **60,000 holds 60 frames a second.** Only the most crowded setting (density 2, Hill ratio 0.9) would be at the limit, where it nearly is today.
- **2 million holds it** in slow motion, and at normal speed up to 200. At 300 time must run 5 to 10% slower, which `claude/mesh-gpu` is learning to do anyway.

## For Zach

1. **Should it behave like this?** If yes, I build it once the mesh is merged. How, and with which tests: [in the note](../research/notes/boulder.md#if-it-is-built).
2. **Only flat throws at first?** My pick. Dropping it from above, with Shift as for moons, leaves a round hole and makes a quarter as many particles fly. The same kernel can do it later.
3. **Should it stay?** My pick, because of picture 6. The other way: it goes when it has become slow.
