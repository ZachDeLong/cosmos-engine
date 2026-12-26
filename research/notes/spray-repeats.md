# A ring that stops the spray: what a review found

23 December 2026 · Claude · exploration · code: [`contacts.rs`](../../crates/cosmos-gpu/src/contacts.rs) · follows [the kernel](splash-contacts-gpu.md)

**Answer.** The first version of the switch did not always repeat. That note says "a run plays back to the last bit", and the tests agreed, but now and then a run came out differently. There were two kinds of reasons: five faults in the bookkeeping, which a session that had not written the code found by reading it, and a graphics driver that changes how it rounds while the program runs. All are mended, each with a test that failed before.

## The bookkeeping

- **Drawing changed the run.** Which particles are fresh from the present hit was cleared in the wrong moment if a step was drawn and then changed, for example by moving a moon.
- **A merger dragged the spray along.** If two moons merged in the middle of a hit, the spray got a push that belonged to the new moon. The ring now does not stop the spray in a step in which a moon ends.
- **Fresh for ever.** After a moon was taken away, what it had thrown up still counted as fresh.
- **Room depended on the past.** Whether all the ice in the square had room depended on how large earlier squares had been, so a seek could decide otherwise than the run.
- **Memory.** The memory for this was not counted when a new ring asked for room, and stayed taken with the density at 0.

## The driver

At 50 million about one landing in 15 after a seek was different. What I found, in this order:

- **It starts small.** After two steps of the ring, 20 of 11,136 touched particles were off by the last bit of their velocity. From there it grew.
- **It comes in stretches.** I repeated the same eight steps for 40 seconds. In every one of 14 such runs a stretch of about 0.2 seconds came out differently, some seconds after the start, and always in the same other way. At 50 million it sometimes stayed that way for longer. The card's clock and temperature have nothing to do with it.
- **It is only in a branch.** I kept what every pass wrote and compared. The kernel that moves the particles got the same input to the last bit and gave another result only for those that hit the moon in that short step, 4 to 9% of them. The other 600,000 never differed.
- **The usual result is the one the program asks for.** I worked out 2,246 hits again on the processor. 2,192 were the same as the usual result to the last bit. In the 177 hits where the card gave two results, mine was the usual one 172 times, the other one once and neither four times. I had worked out the pull before the hit more exactly than the card does, which explains those few.

My explanation: Nvidia's driver has two versions of the kernel and changes between them while it runs. In one of them it works out some values a second time inside the branch and rounds them differently there. I cannot see into the driver, so this is an inference.

**What did not help:** my own sine and cosine, doing without divisions and roots in that branch, a fixed rounding order in that branch only, or an argument that changes with every launch.

**What did:** every step that leads to a particle's way, before the branch too, is now written so that the driver has no choice. Each product passes through a bitwise *or* with a zero that comes from a buffer, so it cannot be merged with a sum, and divisions are made from one instruction for the inverse root.

| The same eight steps over and over | Times | Different |
|---|---:|---:|
| 50 million, density 0.3 and 1 | 889 | 0 |
| 10 million, density 0.1 | 1,330 | 0 |
| 1 million, density 0.3 and 1.5 | 4,374 | 0 |

At the old rate about 60 of the 889 would have been different.

It costs about 4% more for each short step. A test repeats a hit for 20 seconds.

**Solid moons without this switch are not affected:** the same hit 1,422 times at 50 million and 18,722 times at 1 million, without one difference.

## What is left

Runs were compared on one Nvidia card with one driver. The way of writing it should hold elsewhere too, but that has not been tried. The rest of the engine was written to repeat without such care, and the tests of long runs have not caught it at this. If they ever do, look here first.
