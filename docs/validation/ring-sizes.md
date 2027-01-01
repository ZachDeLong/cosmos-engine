# EXP-061 · Results: pieces of many sizes in the ring patch, against REBOUND

30 December 2026. Protocol, committed before the runs: [ring-sizes-protocol.md](ring-sizes-protocol.md) (daadde4b). Printed comparison: [ring-sizes-judged.txt](../../research/notes/ring-sizes-judged.txt). Data: `research/archive/EXP-061/`.

**Verdict: close.** Ours agrees with REBOUND within the bounds set for it. The check of REBOUND on itself (R1) misses its bound in 2 of 8 numbers. By the protocol the mode may be offered, the miss is named on the place's page, and Zach decides about the default. One size stays the default.

| ID | What | Bound | Found | |
|---|---|---|---|---|
| R1 | REBOUND at 1,000 steps an orbit against 500, sizes 1 to 10 | 2.5%, close 5%, 0 of 8 may miss | heights −2.6, −1.8, −1.0, −0.4%; speeds −3.0, −2.0, −2.0, −2.3% | **close**: 2 of 8 beyond 2.5% |
| K1 | One size, no gravity | 5% | height 0.0%, speed −0.1% | hit |
| A1 | Many sizes, no gravity, 32 numbers | 5%, 1 may miss | worst −2.1%; 29 of 32 within 1% | hit |
| A2 | Sizes 1 to 5 with gravity, 8 numbers | 5%, 1 may miss, none beyond 10% | heights −4.1, −3.3, −2.9, −2.2%; speeds −4.8, −4.4, −4.6, −5.1% | hit, barely: 1 of 8 beyond 5% |
| A3 | One size gives the same bits as before | same | same, six kinds of runs | hit |

Order within a cell: smallest pieces first.

**Not gated.** Sizes 1 to 10 with gravity, two seeds: heights −2.8 to −1.6%, speeds −3.8 to −2.6%. One size with gravity, two seeds: height −2.0% ± 2.4, speed −3.5% ± 3.1.

## What it means

- **Without gravity** the two programs agree as well as two runs of one of them. With sizes 1 to 10 and depth 0.5 ours is 1 to 2% lower, and REBOUND with half the step is 0.4 to 3% lower than with the step used here. So a part of that difference is REBOUND's step and not ours.
- **With gravity** ours is slower by 2 to 5% for every size alike. All eight numbers have the same sign, so it is not chance alone, although each is only two to four times its error. One size leans the same way, so it is likely not about sizes. That was a guess, and the runs at the end of this page say more.
- **The layer.** Small pieces fly about three to four times as high as the largest. With gravity and sizes 1 to 10, root mean square heights run from 14 for the smallest to 3.4 for the largest, and 2.2 with one size.

## Limits

Hard balls without friction, spin or sticking. One bounciness, one Hill ratio, patches of 6,000 to 13,400 pieces. R1 had one seed on the finer side. It was registered without gravity only; with gravity, see the end. REBOUND is the only outside check.

No run stopped early, none was repeated and none was left out.

## After the fact: REBOUND's step with gravity

Exploratory. Decided on after A2 had been read, and it changes no verdict. Five more REBOUND runs like g05r5: seeds 1 to 3 with 1,000 steps an orbit and not 500, seeds 1 and 2 with 2,000 (`research/archive/EXP-061/after/`).

| Smallest pieces to largest | Height | Speed |
|---|---|---|
| REBOUND at 1,000 steps against 500 | −7.1, −5.6, −5.3, −3.6% | −6.1, −5.0, −4.0, −3.3% |
| Ours at 500 against REBOUND at 1,000 | +3.2, +2.5, +2.5, +1.5% | +1.3, +0.6, −0.6, −1.8% |
| REBOUND at 2,000 against 1,000 | +0.5, −0.4, +0.5, 0.0% | +0.6, +0.8, +2.3, +2.4% |
| Ours at 500 against REBOUND at 2,000 | +2.7, +2.8, +2.0, +1.5% | +0.7, −0.2, −2.8, −4.1% |

Those against 1,000 have an error of 0.6 to 1.6%; two seeds are too few to say it for 2,000. So the lean seen in A2 is in REBOUND's step at least as much as in ours, and what is left is within about 4%. Whoever repeats this study should give the reference 1,000 steps or more.
