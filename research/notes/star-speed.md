# The torn star, faster again

30 December 2026 · Claude · `claude/star-speed`, from 5908d837 · exploratory (Tier 2), no accuracy claim. The gas is a trial behind `--gas-star`; the default solver is not touched.

**Question.** Since the stream is a rope ([star-stream](star-stream.md)), the hit plays in slow motion: t = 3,000 comes after some 490 s instead of 330. Which gas costs so much, and can it cost less without another look or other physics?

Times t are in GM/c³ of the hole, lengths in GM/c². A *bunch* is 64 pieces that lie beside each other, and what the card works on at once.

## Which gas it is

200,000 pieces, no pictures (`crates/cosmos-gas/examples/steps.rs`). *Bunches* = bunches that go through density and pressure for each GM/c³. With the longest step (2 GM/c³) for all it would be 1,560.

| t | By what each piece asks for alone | As it was | Rounds | Card |
|---|---:|---:|---:|---:|
| 2,000 | 1,560 | 11,400 | 16 | 30 ms |
| 2,100 | 1,580 | 15,900 | 16 | 70 ms |
| 2,250 | 1,710 | 24,400 | 30 | 150 ms |
| 2,450 | 1,740 | 17,500 | 16 | 108 ms |

1. **It is not the cold rope.** By sound, pressure and how fast it closes in, 185,000 to 198,000 of the 200,000 pieces may take the longest step there is, the rope too. Only a few hundred to a few thousand hot ones, 25 to 45 from the hole where the streams meet, need a 1/8 to 1/16 of it. What star-stream.md says ("its pieces are smaller and have to take shorter steps") is wrong.
2. **Short steps spread like a rumour.** A step is at most four times as long as those of the neighbours. A piece whose neighbour needs far shorter ones is woken early. But a step may only begin at a multiple of its length. So a woken piece has to take very short ones for a while, *though it needs none*. Its own neighbours saw only that it takes short steps, and were woken too, and theirs after them. In the thin ribbon this ran less far than in the dense rope.
3. **One lone piece holds up all.** A few pieces beside the stream reach very far (up to 10), and have ten to twenty times as many neighbours as others. All 64 of a bunch took the step of its fastest, so such a piece went along each time, and the card waited for that one bunch.

## The mend

`Law::own_steps`, only for the thrown star. A piece tells its neighbours the step that it *needs*, not the one it has to take for now. And it takes its own step, not that of its bunch. No limit of a step was loosened: sound, pressure, shocks, and four times the neighbours' at most, are as before. Nothing is left out: steps that nobody asked for are gone.

Tried from the same gas at t = 2,100, ms of the card for each GM/c³ at 2,100, 2,150, 2,250, 2,350 and 2,450: as it was 70, 75, 150, 108, 108; the first half of the mend 52, 42, 62, 68, 64; both 22, 27, 45, 39, 32.

Not taken, though faster too: no piece reaches farther than 2 (half the cost again, but from t = 2,400 on such pieces hold a fifth of the heat); 150,000 pieces; a faster clock.

## What must hold

Written and committed before the runs that are judged. **Seen until then:** the numbers above. No picture, no heat, no share of the mended gas.

| # | What | Asked | Before |
|---|---|---|---|
| 1 | In the game, RTX at 2560 × 1440, quiet: t = 3,000 after | 350 s | some 490 s |
| 2 | 99 of 100 pictures: fall, way out, hit. The hit begins | 16.6 ms each. 150 s | 14.8, 14.8, 16.3. 120 s |
| 3 | Points 1, 3, 4, 6, 7 and 12 of [star-stream](star-stream.md#what-must-hold), and of 5 all but the ring | as there | held |
| 4 | Its misses get no worse: 5, the ring with the most heat; 8; 10 | at least 32.5; 1.56 and 1.57; 4.4 (from 2,050) and 6.2 (from 2,400) | the same |
| 5 | Are the steps short enough? The same run with all steps half as long: heat made by t = 3,000; bound; swallowed | within 5%; 1 point; 1 point | – |
| 6 | Energy of all gas, from t = 2,000 to 3,000: how much it drifts, over the heat that was made | at most 3%, or no more than before | – |
| 7 | Rock, ice and planets compute what they did | the mend is switched off for them; their quick tests pass | |

Also to be timed: the two late changes of star-stream that never were (nothing before the hole's shadow, and its shader).

## What came out

RTX 5060 Ti, 2560 × 1440, 200,000 pieces, 30 December. The gas of these runs is new from the start, with the mend on all the way.

| # | What | Came out | |
|---|---|---|---|
| 1 | t = 3,000 by 350 s | **300 s** (the same evening without the mend: at 2,691 after 420 s, where the program stops) | **held** |
| 2 | 99 of 100 pictures 16.6 ms: fall, way out, hit | 14.4; 14.3; 16.1 | **held** |
| 2 | the hit begins by 150 s | 121 s | **held** |
| 3 | 1: half width at t = 2,050 and 2,400 over that with the weight always, at most 1.25 | 1.00; 1.09 (0.37; 0.35 wide, as before) | **held** |
| 3 | 3: lumps along the core | even within 1%, the most 1.03 times what is around it | **held** |
| 3 | 4: Bonnerot's star, 300,000 pieces: eaten 20 to 32%, bound 85 to 97% | 28.5%; 94.7% | **held** |
| 3 | 5: heat after over before 5; near the hole before the hit 0.1%; width 1.5 | 2,450; 0.019%; 1.35 | **held** |
| 3 | 6: flat share at most 0.42 | 0.37; 0.39 | **held** |
| 3 | 7: edge at least 0.40 | 0.47; 0.41 | **held** |
| 3 | 12: late cloud, A to D | detail 6.4 to 9.2% and 7.9 to 14.9%, 0.31 to 0.70; light and dark 22 to 172 times, no white; a\* 9.5 to 15, b\* 32 to 45; shadow at most 0.0009 | **held** |
| 4 | 5: ring with the most heat, at least 32.5 | 32.5 | **held** (star-stream's own bound of 35.7 is still missed) |
| 4 | 8: width at a tenth over that at half, at least 1.56 and 1.57 | 1.60; 1.53 | held; **miss** |
| 4 | 10: largest change over the middle one, at most 4.4 from 2,050 and 6.2 from 2,400 | 2.7; 2.8 (from 1,900: 1.5); all light 1.2% | **held** (star-stream's own bound of 2 is still missed at two of three) |
| 5 | All steps half as long: heat made, bound, swallowed by t = 3,000 | 1.0% less; 0.03 points; 0.006 points | **held** |
| 6 | Energy of all gas, drift over the heat made, 3% or no more than before | 16.5%, before 17.4% | **held** by the second half only: the 3% is far off, with and without the mend, and with half the steps too (16.6%). So it does not come from the steps |
| 7 | Rock, ice and planets as they were | quick tests of rock, ice, moons and planets: all pass (27 of 27) | **held** |

**All runs of the show, not only the good one.** Times count only when nothing else runs, and it took five to get that.

| Run | Beside it | t = 3,000 | 99 of 100: fall, way out, hit |
|---|---|---:|---|
| 1 | other work, load not logged | 309 s | 15.0; 14.8; 40.3 ms |
| 2 | up to 18 compilers for a while | 324 s | 40.4; 38.7; 38.3 |
| 3 | one build, some 40 s in the hit | 299 s | 14.5; 14.7; 17.1 |
| 4 | up to 11 compilers and another picture program nearly all the time | 357 s | 21.1; 15.8; 46.0 |
| **5, judged** | **nothing; processor at most 23%** | **300 s** | **14.4; 14.3; 16.1** |
| Before the mend | nothing | after 420 s | 14.8; 14.7; 16.0 |

One more was stopped because two programs had been let onto the card at once. So on a busy machine the pictures do stutter, with the mend as without; there is half a millisecond to spare in the hit, not more.

**The miss.** The soft edge of the rope at t = 2,400: 1.53 where 1.57 was asked, at 2,050 it is 1.60 instead of 1.56. It comes from one picture each, and the gas is another drawing of the same lot, so I would not read much into either.

**The two late drawing changes** of star-stream (nothing before the hole's shadow, and its shader) cost nothing: three times each on the same gas, at four moments and from two distances, the new one is 0.0 to 0.1 ms faster (7.1 to 11.3 ms in all).

**What is still wrong.**

- *The angular patch beside the hole* early in the hit (t = 2,200 to 2,350) is still there. Few pieces are hot then, and they are far smaller than the coarse cells of the volume they are laid into (at t = 2,250 more than four fifths of them under a third of a cell), while a few lone ones are wider than three. Tried on the same gas and taken out again: pieces at least 1.2 cells wide instead of 0.75, and lone wide ones made thinner. Neither could be told from the picture before. It would need finer cells near the hole, or to go over into the volume later there: no small change. The cause is thus a likely one, not a shown one.
- *A fine weave* in the brightest cloud at full size, before and after.
- *Energy.* All gas together loses 16% of the heat it makes between t = 2,000 and 3,000, by the count used here. Half the steps change nothing in it. Where it goes was not looked for.
- The pace is still uneven: slowest from t = 2,200 to 2,300, 33 s for 100 GM/c³, against 11 to 25 s later on.

**Would change this:** the ribbon or the rope with another law for the steps; a card on which rounds and not bunches cost the time.

**Tests.** A new one, `short_steps_do_not_spread`: 40,000 pieces, 1,383 bunches for each GM/c³ without the mend, where 936 are allowed; with it it passes. One of the older gas tests found no graphics card once, when six opened it at the same moment on a busy machine; alone they all pass. The slow tests (`--ignored`) did not run.
