# The boulder in the game: does it do what the trial did, and does it hold 60 frames a second?

22 December 2026 · Claude · branch `claude/boulder` · exploratory (Tier 2)

**Answer.** Yes to the first: from 10 radii up, a throw on the graphics card slows, digs and sprays within 3% of [the trial](boulder.md), with and without gravity. ANSWER2

**Question.** The trial ran on the processor, in f64, with moves of 0.6 radii. The game uses f32, moves of up to 1.26 radii and a card that also has to draw. What is left of the trial's results, and what does a throw cost?

**What I did.** `crates/cosmos-gpu/src/boulder.rs` has the kernels, `crates/cosmos-viewer/src/patch_boulder.rs` the hand and the view. The limits below were set in the trial's note before any of it was written. Whole throws start from the trial's own patches and are measured with its own ruler (`--example boulder -- judge`). RTX 5060 Ti, driver 621.47. [All numbers](boulder-game-results.txt).

## What I saw

| Limit set before | Outcome |
|---|---|
| One move against the trial: the same particles hit, speeds within 10⁻⁴ | **Met.** 60 cases, the same 410 hits, speeds within 1.8 × 10⁻⁵ of the fastest one |
| Momentum right to 10⁻⁵ of the throw after 1,000 moves | **Met.** At most 2.5 × 10⁻⁶, also with gravity and on the mesh |
| Lane, spray and slowing within 5% of the trial | **Met** from 10 radii up: spray within 3%, speed left within 2.5%, lanes within 2 radii. At 5 radii and speed 300 chance alone is larger than that |
| The same bits twice | **Met,** also in pieces, after going back, and on the mesh |
| Today's bits without a boulder | **Met.** Eight runs, 20,000 to 2 million particles, pairs and mesh, whole and in pieces: the same as `ab5b197` |
| At 300, p95 under 16.7 ms at 60,000 and at 2 million, time at 90% or more | LIMIT6 |

**A step,** ms, thrown at 300 at normal speed:

| Moves | none | 1 | 2 | 3 |
|---|---:|---:|---:|---:|
| 60,000, all pairs | 11.1 | 11.5 | 12.2 | 11.8 |
| 2 million, mesh | 9.4 | 9.2 | 9.5 | STEP3 |

FRAMES

## Where I was wrong

- **A further move costs 1.8 ms at 2 million,** not 1.6. And three moves cost as much as four at first, 13.1 ms: with the pull in the middle of the second one, the mesh needed one more sort. Now it pulls before that move. The pulls are still one step apart.
- **Momentum was off by 5 × 10⁻⁵ at first.** The boulder's half pull at the start of a move was answered at its end, when the orbit had already turned it. Now the two halves are added up apart, and the first is carried along the orbit.
- **The lane is not hidden, only seen from too low.** At 14° above the ring nobody finds it among the clumps. At 49° it is plain for two or three seconds. So the view rises after a throw.

## What this does not show

- **Other cards.** Kernels and pacing are the same everywhere, but nobody has thrown a boulder on the graphics built into a processor.
- **Large patches against the trial.** That had 60,000 particles. At 2 million only the bits, the times and the pictures were looked at.
- **Long runs.** The gap that a large boulder clears in five orbits was seen in the trial only.

**Next.** Throws from above, or several boulders. Both would need Zach's word first.
