# EXP-061 · Do pieces of many sizes move as they should in the ring patch?

Tier 3, preregistered. First of at most three studies on this question. Written on 30 December 2026, after a pilot of the reference alone and before any run of ours was compared with it.

## Question and prediction

The ring patch gets a second kind of run, with pieces from 1 to 5 or 1 to 10 times the smallest. **One size stays the default.** This study decides whether the new kind may be offered in the program, and whether it may become what the mode opens with later.

**Claim.** How high pieces of each size fly and how fast they move about agrees with REBOUND within 5%, with and without their own gravity.

I expect the runs without gravity to pass. With gravity I am less sure: resting pieces overlap a little in ours and are pushed apart, and REBOUND handles that in its own way. The affected decision is ADR-073.

## Earlier work

Searched the catalog, `docs/validation/` and `research/notes/` for *ring*, *patch*, *REBOUND*, *sizes*, *dispersion*. Found: [ring-patch.md](../../research/notes/ring-patch.md), limit P8: one size, REBOUND within 5% of the CPU model, held at 2%. [ring-patch-gravity.md](../../research/notes/ring-patch-gravity.md): how deep pieces sink into each other with gravity, and why the push is 10. Nothing on mixed sizes.

**The pilot** ran REBOUND only, seeds 901 to 903 ([ring-sizes-pilot.txt](../../research/notes/ring-sizes-pilot.txt)). It set the length of the runs and the number of seeds. By chance, single runs differ by 0.5% without gravity and by up to 3% with it. No run of ours by size was looked at before this commit. Ours had been checked on single steps against plain sums (`crates/cosmos-gpu/tests/patch_sizes.rs`).

## Fixture and controls

Units: root mean square radius 1, orbital rate 1, mass a³. Numbers of radius a as a^-3 between the ends. Sizes come from the piece's number and are the same in both programs. Bounciness 0.5 at all speeds, no friction, no spin. Hill ratio 0.81 means G = 12 × 0.81³ for a piece of radius 1.

**Reference.** [REBOUND](https://github.com/hannorein/rebound) 5.2.5, unchanged: symplectic epicycle integrator, sheared edges, tree for contacts and gravity (opening angle² 0.25), hard spheres in random order. `research/notes/ring-sizes.py run`.

**Candidate.** `Patch::with_sizes` with the push at 10 and 500 steps an orbit, as the program has it. `crates/cosmos-gpu/examples/ring_sizes.rs run`. Starts are its own and not REBOUND's.

| Name | Ratio | Depth | Hill | Pieces | Settle, measure (orbits) | Seeds each |
|---|---|---|---|---|---|---|
| c05r5 | 5 | 0.5 | 0 | 6,000 | 15, 30 | 1 to 3 |
| c15r5 | 5 | 1.5 | 0 | 6,000 | 15, 30 | 1 to 3 |
| c05r10 | 10 | 0.5 | 0 | 6,000 | 15, 30 | 1 to 3 |
| c15r10 | 10 | 1.5 | 0 | 6,000 | 15, 30 | 1 to 3 |
| g05r5 | 5 | 0.5 | 0.81 | 7,500 | 10, 20 | 1 to 4 |
| g05r10 | 10 | 0.5 | 0.81 | 13,400 | 10, 20 | 1 to 2 |
| Control k05r1 | 1 | 0.5 | 0 | 6,000 | 15, 30 | 1 to 3 |
| Control kg05r1 | 1 | 0.5 | 0.81 | 7,500 | 10, 20 | 1 to 2 |
| Reference h05r10 | 10 | 0.5 | 0, 1,000 steps an orbit | 6,000 | 15, 30 | 1 |

With gravity the patch is four clump distances wide. Ours runs g05r5 also with seeds 5 to 8, because it is cheap; all eight count.

**What is measured,** 20 times an orbit: root mean square height, and root mean square of the three speeds about the mean motion of all, for four kinds of pieces: quarters of the range of sizes in the logarithm. Means over time, then over seeds.

## Criteria fixed before the run

| ID | What | Pass | Close | Cases that may fail | Why this bound |
|---|---|---|---|---|---|
| R1 | REBOUND at 1,000 steps against 500 (h05r10 and c05r10) | 2.5% | 5% | 0 of 8 | Half of what it judges |
| K1 | One size without gravity (k05r1), ours against REBOUND | 5% | 10% | 0 of 2 | Held in ring-patch.md |
| A1 | Without gravity: height and speed of each kind, 32 numbers | 5% | 10% | 1 of 32 beyond 5%, none beyond 10% | What one size was held to. A twentieth of the layer is less than an eighth of a large piece, which nobody can see |
| A2 | With gravity, g05r5, 8 numbers | 5% | 10% | 1 of 8 beyond 5%, none beyond 10% | The same |
| A3 | With one size, the same bits as before this work, six kinds of runs (`examples/patch_bits.rs`) | same | none | 0 | The default does not change |

**Reported, not gated:** g05r10, because two seeds are too few for 5%. kg05r1, which tells how much of a miss in A2 has nothing to do with sizes. How deep pieces overlap. Time for a step.

With no true difference, A1 reads up to about 1% and A2 up to about 2% by chance, so both can be met. REBOUND's chance alone is below that.

**Pass:** the mode may be offered with sizes up to the ratio that passed. **Close:** offered, and the miss is named on the place's own page; Zach decides about the default. **Fail:** not offered. If R1 or K1 fails, nothing is decided.

A run that stops early or gives something that is not a number is kept, named and counts as a miss. No run is repeated with another seed. Budget: these runs once.

## Reproduction and reporting

`research/archive/EXP-061/run.sh` has every command. REBOUND runs on the processor at low priority; ours on the RTX 5060 Ti. `python research/notes/ring-sizes.py judge research/archive/EXP-061` prints the comparison. Outside check: REBOUND is one. Nobody who knows the field has looked at this. Results go to `docs/validation/ring-sizes.md`.
