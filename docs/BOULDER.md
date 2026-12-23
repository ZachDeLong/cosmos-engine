# A boulder to throw into the ring patch

Design and what was built · 22 December 2026 · Claude · **approved by Zach on 22 December 2026** · [ADR-050](../decisions/ADR-050.json) · Numbers: [the trial](../research/notes/boulder.md) on the processor and [the game](../research/notes/boulder-game.md) on the graphics card. No accuracy claim.

**In short.** Press **B**, grab the boulder and fling it, as you do a moon. It ploughs through the ring, leaves a lane as wide as itself and throws ice high above and below. After one orbit, 8 seconds, it has stirred up everything around it. Then it slows down and stays, as a small moon that clears a gap of its own. It is a plough more than an explosion: the ring is only a few particles thick, so most of them are pushed aside.

![A throw in the game](images/boulder-game.jpg)

*From the game's window: 20 particle radii large, thrown at about 210, 60,000 particles that attract each other.*

## What you do

1. **B**, or a button. Time stops, and a boulder sits in the ring where you look, sunk in halfway.
2. **Grab it and let go while moving.** It flies the way your hand went and as fast, up to 300: across the view in a second. A line shows its way. Let go while still, and it starts as a small moon right there. **Esc** puts it away, or lets it go on as before if you took it from the ring.
3. **The first hit is slow.** For about 3 seconds the boulder crosses a quarter of the view a second. Then time speeds up to where you had it. The view goes along and rises, because from low down nobody can tell the lane from other gaps. Turn it or use the wheel, and it stays as you want it, but still goes along. Move it with the right button, or press **C**, and it leaves the boulder.
4. Grab it again whenever you like: drag it. A click does nothing. **Ctrl + Z**, or **Throw again**, goes back to just before the throw. **Take it out** removes it. **R** starts a new patch without it.

**Size:** 5 to 30 particle radii, 20 at first. It is the same ice, so 20 radii weigh as much as 8,000 particles. One boulder at a time.

## What it does

![Six moments of a throw in the trial](images/boulder.jpg)

*From the trial, drawn by a script and not by the game. Thrown at 250.*

| Boulder, radii | 10 | **20** | 30 |
|---|---:|---:|---:|
| Lane, radii wide: at first, after 2 and after 4 seconds | 27, 20, 8 | **46, 29, 15** | 65, 39, 20 |
| Particles that fly over 20 radii above or below, of 60,000 | 4,000 | **15,500** | 26,000 |
| Slowed to a third after about | 7 s | **20 s** | 50 s |

*Thrown at 300, no gravity, on the graphics card. The 20 and 50 s are extrapolated from the first 9. At 100 the lanes are nearly as wide, and a sixth as many particles fly. A denser ring has the same lane and more spray.*

- **It hits, and the ring hits back,** by the same rule as between two particles. What a particle gains, the boulder loses. Without gravity, [REBOUND](https://rebound.readthedocs.io) gives the same slowing and spray as the trial within 5%. The game is within 3% of the trial from 10 radii up. At 5 radii so few particles are hit that chance makes a larger difference: thrown at 300, 24% of the speed was left after 1.1 orbits instead of 20%.
- **It pulls, and is pulled,** the same way with direct sum and with the mesh: added particle by particle, from its nearest copy.
- **With clumps the lane is hard to see,** because the gaps between them are as wide (picture 2 of the trial; 4 is without gravity). From above it is plain for 2 or 3 seconds. Then the clumps close it.
- **At the edge** it leaves and comes back in on the other side, like every particle. So every copy of the patch has its own boulder. At 60,000 particles you see them, 614 radii apart. At 2 million it is 3,545.
- **It stays.** After a small one (10) the clumps are back in half a minute. A large one (20) goes on shaping the ring: after five orbits it is half as full for 100 radii on both sides, and two streams of ice run up to the boulder (picture 6 of the trial).

## What is invented

- **The boulder:** a smooth ball that never breaks, turns, rubs or sticks. Not breaking is right: with particles of 1 m radius the fastest throw is 6 cm a second, and ice shatters [above about 10 m a second](https://arxiv.org/html/1709.08768v2).
- **The bounce** keeps half the speed. By [the law most ring studies use](https://arxiv.org/html/2312.14082) it would be a quarter here. Then the lane is the same, and a third fewer particles fly above 50 radii.
- **The start.** The particles in the boulder's place are moved to free places elsewhere in the patch.
- **The copies** all hit at the same moment, so the whole patch begins to swing, here by up to 28 radii. The view swings along, so you would not see it.
- Your hand's push, the slow motion and the boulder's looks.

## What it costs

| Milliseconds | 60,000, direct sum | 2 million, mesh |
|---|---:|---:|
| A frame in the window, no boulder: median, p95, longest | 16.6, 16.6, 16.8 | 16.6, 16.6, 19.6 |
| The same in the 15 seconds after a throw at 300 | 16.6, 16.6, 16.7 | 16.6, 16.6, 20.8 (in another run 16.7) |
| Work in such a frame: median, p95 | 11.7, 14.8 | 14.3, 16.1 |
| Speed of time then, slow motion aside | 1 | 1, but 0.9 to 0.96 in the two or three seconds when the boulder is fastest |

*RTX 5060 Ti, 1920 × 1080. 16.6 ms are 60 frames a second, the pace that the game holds.*

- **Why a fast throw costs more:** the boulder may move only 1.26 radii at a time, or it slows down too fast. At 300 that takes three moves in each of today's steps, and each needs a new sort and new contacts. In slow motion one or two are enough.
- **The frame rate stays.** If a throw is too much, time runs slower, and the panel says that the boulder is the reason.

## Decided

- **Only flat throws at first.** Dropping it from above leaves a round hole and makes a quarter as many particles fly. The same kernel can do it later.
- **It stays.** The other way would be that it goes when it has become slow.
