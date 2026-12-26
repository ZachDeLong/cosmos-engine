# Spray in an old ring

23 December 2026 · Claude · exploration (Tier 2) · code: [`contacts.rs`](../../crates/cosmos-gpu/src/contacts.rs) · follows [the spray rounds in one way only](spray-rounding.md) · raw output: [spray-old-rings-results.txt](spray-old-rings-results.txt), and for everything under "What a fourth review found" [spray-old-rings-results-2.txt](spray-old-rings-results-2.txt)

**Question.** A third review found that with the switch on with which the ring stops the spray (ADR-048), ice was put in the wrong place in a ring that a moon has gone through for some time. All tests began with a new ring. What was wrong, and what else had they not seen?

**Answer.** The sine and cosine that I had written for the short steps took angles only from about -13 radians up. In an old ring some ice is many turns behind its clock. Below that limit it was turned by a wrong number of quarters. That is mended, and the tests know old rings now, up to 500 periods. **The first comparison with f64 here was wrong itself** and is corrected below: the card agrees.

## The fault

A particle's angle is kept as its lead over a clock that goes round as fast as the particle did at first. A moon that throws it onto a wide orbit makes it slower, so the lead shrinks for as long as the run lasts. Nothing brings it back. After 28 periods with a moon of 1e-4 the angles went from -183 to 72 radians, after 500 periods from -3,442 to 1,216.

My code took a quarter of a turn plus 8 as a whole number from 0 up. Below that it became 0. A test shows it: someone was drawn 2.2 orbits from where they are, and now everybody is within rounding.

The first version of this note had two more rows, from a comparison with f64. **They are wrong**, see the correction:

| Old ring, 1e-4 (wrong) | f64 | With the fault | Mended |
|---|---:|---:|---:|
| Spray that hits the ring | 35.9% | 39.2% | 35.1% |
| Splashed only | 4,134 | 2,983 | 4,076 |
| Knocked on, not named then | 5,357 | 4,374 | 4,164 |

Replays agreed all the same, because the fault was the same each time. It was only on this branch, from 20e0826 to ac7bb40, and in no release.

**How far it holds now:** to 1e-7 up to 10,000 radians and 1e-6 up to 100,000. There the angle itself has steps of 0.008 as a 32-bit number, in the rest of the ring too.

## Correction: the comparison with f64

The f64 side began with wrong velocities. The test read them from what the ring writes for its colours. There a particle has no vertical speed, and goes forward as on a flat orbit. In an old ring much of the ice is on steep orbits, so it knocked on over a quarter too many. That the shares looked alike, 35.9 and 35.1%, was luck: in five other rings they were 1.1 to 2.9 points apart.

A second fault was in the counting. Small differences grow, and after nine steps some particles are elsewhere on the card than in f64. The card's side was counted only where the f64 side had a particle near the moon, so whoever had come there on the card alone was left out. That put it about 0.3 points too low, also in new rings, and in a thin ring about 1.

Now the velocities come from the state and the tilts, and each side is counted by its own places. Twelve rings of 1 million, seeds 5 to 16, density 0.5, nine steps from step 1102 (`the_spray_hits_an_old_ring_as_in_f64` does the first eight):

| Mean, and from which to which | f64 | f64, untouched ice as in the ring's kernel | Card |
|---|---:|---:|---:|
| Spray that hits the ring | 35.0% (33.8–36.4) | 35.1% (34.0–36.0) | 35.0% (33.0–36.0) |
| Knocked on | 4,477 (4,280–4,839) | 4,462 (4,104–4,776) | 4,471 (4,157–4,780) |
| Hit the moon | 6,311 | 6,243 | 6,248 |

**The card agrees.** The shares differ by 0.0 ± 0.2 points and those knocked on by 0.1 ± 0.6%. A reviewer's version all in f64 gave 35.1 to 36.6% and 4,317 to 4,592 for seeds 5 to 10, which is the same.

**One difference is real:** in an old ring the moon hits 1.0 ± 0.1% fewer than in f64. The ring's own kernel leaves out what pulls a particle out of its orbit's plane ([ADR-043](../../decisions/ADR-043.json)). Ice that has flown high since an earlier hit is not drawn down onto the moon. If the f64 side leaves that out too, for what nothing has touched in this hit, the difference is gone (middle column).

In new rings the shares differ by 0.3 points at most, within what chance gives, for six pairs of mass and density with twelve rings each. The older notes with one ring for each say the same.

## What else the review found

- **Sums of three numbers** promised an order that they did not fix. Every partial sum is kept now.
- **The test that reads the kernels** did not look for that. It works out what each value is now, sees sums of sums, also by way of a variable, and has a test of its own. It pointed at about ten more lines, and at least two of them were really loose, one each in `load` and `settle`.
- **No control in the repository.** `LOOSE=1` makes `ring_rounding` build the same kernels without what fixes their rounding. They have to come out otherwise.
- **Going back to the very start of a run** did not give the memory back to the driver. It does.

## Old against new, in an old ring

1 million particles after 1,104 steps, 295,139 of them hit before, the moon in the middle of its next hit, density 0.3. The same nine steps over and over, each case in a fresh process.

| | Fresh processes | Driver's trials seen in | Rounds | Processes with a difference |
|---|---:|---:|---:|---:|
| Kept | 8 | 8 | 32,575 | **0** |
| Loose | 5 | 5 | 13,531 | **5** |

**A run of 90,000 steps** with five throws, against its replays at 200 places, twice played and twice sought: 0 of 800 differ, and 0 of 800 in a new process. The driver was seen to try other versions in two of its six parts. Loose, 648 of 800 differ, from step 17,555 on. This was with 08f7c6e; after that only a few more sums were kept.

A short step at 50 million takes 0.6 to 0.73 ms, no longer than before all this.

## What a fourth review found

- **Lines that some compilers may still turn round.** `(1 + x) y` can become `x y + y`, and a sum can be moved through a minus, a maximum or a vector into the next one. The test that reads the kernels sees both now, and pointed at 379 lines in five kernels. All are kept. The results are the same to the last bit as before, on the RTX and on the built-in AMD graphics, so what these two drivers usually run did none of this.
- **"Leaves the driver no choice" said too much,** here and in [the first note](spray-repeats.md). The test knows what compilers are known to do. WGSL promises nothing, and does not even say how an inverse root rounds.
- **Long submissions.** The short steps still went by the old limit of 1,000 million tracer-steps, which 0.3.0 had [lowered to 100](solid-moons-slow-cards.md) for solid moons. On the graphics built into a Ryzen 7 9700X a whole hit at 5 million takes 1.5 s, and most of that could be one submission; Windows resets a driver after 2 s. They keep to the new limit now, which is about 0.11 s there. On the RTX a hit takes as long as before.

**The new kernels against the driver's changes.** Four of the eight kept runs in the table above had "something else used the card: run it again to be sure" under them, which this note did not say. The kernels have another text now, so all of it ran again, each case in fresh processes:

| | Processes | Something else used the card in | Rounds | Processes with a difference |
|---|---:|---:|---:|---:|
| Kept, 60 s each | 17 | 17 | 77,262 | **0** |
| Loose, 20 s each | 4 | 4 | 7,206 | **4** |

**None was undisturbed.** Zach and other sessions were using the computer all the time, and even the runs that waited for a quiet moment have the same line under them, for 14 to 40% of their time. So that is still to be done. The loose ones came out otherwise in every process, first after 3.7 to 7.9 s, so what the kept ones have to stand comes while something else uses the card too. When the driver's trial was, as `ring_rounding` tells it from the timing, is not to be trusted then: for the loose ones it named a moment up to 12.9 s after the one in which the results changed.

The run of 90,000 steps was made anew too: 0 of 800 places differ, and 0 of 800 in a new process.

## What it does not show

- **Another card or driver.** All this was seen on one RTX 5060 Ti with driver 621.47. The built-in graphics (AMD's driver 25.10.36) were tried for 20 seconds each: kept and loose, plain and large, none of 293 rounds differed, and no trial was seen. The loose kernels end in other bits there than the kept ones, so that driver does use the freedom, but always in the same way. The tests of the spray that take little work pass there too. Elsewhere: `ring_rounding kernels 60 spray`, and once more with `LOOSE=1`.
- **The window.** Nothing here was looked at on screen, because Zach was using the computer.
- **Other ways in which an old ring is unlike a new one.** I went through the code for such assumptions and found none, but I had not seen this one either.
