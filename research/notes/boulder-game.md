# The boulder in the game: does it do what the trial did, and does it hold 60 frames a second?

22 December 2026 · Claude · branch `claude/boulder` · exploratory (Tier 2)

**Answer.** Yes to the first: from 10 radii up, a throw on the graphics card slows, digs and sprays within 4% of [the trial](boulder.md), with and without gravity. And to the second: in the window, the longest frame in the 15 seconds after a throw at 300 took 16.72 ms with 60,000 particles and 16.71 with 2 million. Time runs at full speed, but for the slow motion at the start and, with 2 million, two or three seconds at 0.9 to 0.96.

**Question.** The trial ran on the processor, in f64, with moves of 0.6 radii. The game uses f32, moves of up to 1.26 radii and a card that also has to draw. What is left of the trial's results, and what does a throw cost?

**What I did.** `crates/cosmos-gpu/src/boulder.rs` has the kernels, `crates/cosmos-viewer/src/patch_boulder.rs` the hand and the view. The limits below were set in the trial's note before any of it was written. Whole throws start from the trial's own patches and are measured with its own ruler (`--example boulder -- judge`). RTX 5060 Ti, driver 621.47. [All numbers](boulder-game-results.txt).

## What I saw

| Limit set before | Outcome |
|---|---|
| One move against the trial: the same particles hit, speeds within 10⁻⁴ | **Met.** 60 cases, the same 410 hits, speeds within 1.8 × 10⁻⁵ of the fastest one |
| Added later: a whole step of one to five moves against the trial, particle by particle | Places within 1.5 × 10⁻⁵ radii and speeds within 1.5 × 10⁻⁴ if not hit, with all pairs and on the mesh. If the pull of a step with three moves came one move later, places would be off by 9 × 10⁻⁴ |
| Momentum right to 10⁻⁵ of the throw after 1,000 moves | **Met.** At most 2.5 × 10⁻⁶, also with gravity and on the mesh |
| Lane, spray and slowing within 5% of the trial | **Met** from 10 radii up: spray within 4%, speed left within 2.5%, lanes within 2 radii. At 5 radii and speed 300 chance alone is larger than that |
| The same bits twice | **Met,** also in pieces, after going back, and on the mesh |
| Today's bits without a boulder | **Met.** Eight runs, 20,000 to 2 million particles, pairs and mesh, whole and in pieces: the same as `ab5b197` |
| At 300, p95 under 16.7 ms at 60,000 and at 2 million, time at 90% or more | **Met,** the second one just. p95 16.6 ms in the window, 14.8 and 16.1 of it work. Time at 1, and at 2 million 0.89 to 0.96 in the seconds with three moves a step. The slow motion does not count |

**A step,** ms, by how many moves it has. One is enough up to a speed of 100, two at 200, three at 300:

| | no boulder | 1 | 2 | 3 |
|---|---:|---:|---:|---:|
| 60,000, all pairs | 11.9 | 11.4 | 12.4 | 11.3 |
| 2 million, mesh | 9.2 | 9.0 | 9.3 | 10.8 |

**Frames,** ms, steps and picture as in the window (`frames_of_a_throw`), 20 radii large, other programs on 8 to 14 of 16 threads:

| | Median, p95 before | after the throw | Speed of time, slow motion aside |
|---|---:|---:|---:|
| 60,000 | 11.7, 14.6 | 11.7, 14.8 | 1 |
| 2 million | 13.6, 14.3 | 14.3, 16.1 | 1, two seconds at 0.95 |
| 30,000 on the graphics built into the processor | 15.5, 16.0 | 16.0, 16.9 | 0.6 to 0.8 |

**In the window,** 1920 × 1080, with nobody at the computer, the first 300 frames left out ([numbers](boulder-game-results-3.txt)):

| | Median, p95, p99, longest without a boulder | with a throw |
|---|---:|---:|
| 60,000 | 16.60, 16.60, 16.70, 16.82 | 16.60, 16.60, 16.61, 16.72 |
| 2 million | 16.60, 16.64, 16.82, 19.61 | 16.60, 16.60, 16.63, 16.71 |

16.6 ms is the pace of 60 frames a second that the game holds. Before, the first throw of a new build stopped the picture for 0.25 s, while the card's driver made the programs for it. They are now made when the ring patch opens. A play of 25 s, with B, two throws, T and Esc sent to the window as mouse and keyboard would, had no frame longer than 16.8 ms. [One more run](boulder-game-results-4.txt) with B, two throws and T had 16.61 at most with 60,000 particles, and one frame of 20.7 with 2 million. After the changes below, [the same run](boulder-game-results-5.txt) had 16.68 and 20.8. While other programs keep the processor busy, frames are late: with 60,000 particles p95 was between 16.6 and 79 ms in [18 runs on a busy night](boulder-game-results-6.txt), with the program from before the last merge as well as after it. In the quiet ones among them both had 16.8 at most.

**A fault from before the boulder:** while time stood still, the pacing took the last frame's steps for free, again and again. So with a boulder in hand, or after **Space**, it soon thought that a step costs nothing. By a test with stand-in cards, a slow card then had frames of 19 to 32 ms after a pause instead of 17. Now each frame's work counts once.

**The view from above costs more to draw,** with or without a boulder. At 2 million, with the view risen and near the edge of the patch, the card drew every particle of up to four copies, and a frame's picture took 6.4 ms instead of 5. Time then ran at 0.7 to 0.9 for as long as the view stayed. Now only the columns of cells that may be in view are drawn: 4.2 ms, and 4.2 instead of 5 in the usual view. 32 pictures are the same with and without this, pixel by pixel.

**Ice high above the ring** is outside of the mesh, whose layers end 23 radii up here and 17 with 2 million particles. The mesh gives it the pull of that height. That does no harm, because a flat ring pulls about as much from any height. 60,000 particles, a quarter of an orbit after a throw, in G m / radius²:

| Height, radii | Exact, mean | Mesh, mean | off, each particle | All pairs, mean | The planet |
|---:|---:|---:|---:|---:|---:|
| 20 to 40 | 0.97 | 0.99 | 0.08 | 0.89 | 4.6 |
| 40 to 80 | 0.98 | 1.00 | 0.16 | 0.82 | 9.0 |
| 80 to 160 | 0.99 | 0.98 | 0.17 | 0.69 | 17 |

So the mesh is off by 2% of all the pull there or less. All pairs are further off, because they cut the ring off around each particle. Whole throws into clumps over 1.1 orbits come out the same with both: 13,341 and 13,347 particles above 20 radii, and 55% of the loop left ([numbers](boulder-game-results-2.txt)).

## Where I was wrong

- **A further move costs 1.8 ms at 2 million,** not 1.6. And three moves cost as much as four at first, 13.1 ms: with the pull in the middle of the second one, the mesh needed one more sort. Now it pulls before that move. The pulls are still one step apart.
- **Momentum was off by 5 × 10⁻⁵ at first.** The boulder's half pull at the start of a move was answered at its end, when the orbit had already turned it. Now the two halves are added up apart, and the first is carried along the orbit.
- **The lane is not hidden, only seen from too low.** At 14° above the ring nobody finds it among the clumps. At 49° it is plain for two or three seconds. So the view rises after a throw.

- **Six faults in drawing and in the hand,** found by a session that did not write this. It found none in the physics. The worst showed without a boulder, too: with 2 million particles seen from far away, spheres near the horizon were black, because their numbers were taken for the boulder's. Grabbed anywhere but in its middle, the boulder ran ahead of the pointer, up to 3.6 times as far. A click on it in flight ended the throw. Each fault has a test now that fails with the old code.
- **Tests that said more than they checked.** The code was right in all of these places, but wrong code would have passed: a boulder whose way in a move lacks a part, one that comes back from **Esc** without its speed, particles scattered in another way when a throw is repeated, a pull at the wrong moment of a step, step lengths that are mixed up when they change, and a pace that takes one kind of step for another. Each was tried, and now fails a test. The new test of even time also shows what a slow card does when steps change: for a frame it may run at 0.6 of the speed asked for, until the work has caught up with the picture.

## What this does not show

- **Other cards.** The built-in graphics hit the same 410 particles in the same 60 cases, and pass the boulder's other tests. That is two cards in one computer.
- **Large patches against the trial.** That had 60,000 particles. At 2 million only the bits, the times and the pictures were looked at.
- **Long runs.** The gap that a large boulder clears in five orbits was seen in the trial only.

**Next.** Throws from above, or several boulders. Both would need Zach's word first.
