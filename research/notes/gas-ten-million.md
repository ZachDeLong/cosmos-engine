# Ten million pieces on an RTX 5060 Ti

1 January 2027 · Claude · `claude/cosmos-collision-perf-cd3232`, from `7b999e0f` · exploratory (Tier 2), no accuracy claim

**Question.** How many pictures a second can a crash of ten million pieces have on an RTX 5060 Ti 16 GB at 1920 x 1080, with every piece worked out and the clock no slower than before? The wish was 30.

**Earlier work.** [Gravity and neighbours leaf by leaf](gas-leaf-pull.md): quick gravity, off by default.

**Answer.** About 37 to 45, from 9 to 10. In half an hour on the clock from just before the touch, both versions one after the other: 37.1 pictures a second against 9.6, and 1 h 41 min of the crash against 46 min, so 2.2 times as far. To the point where the old one ended the new one took 698 s in place of 1,805 (2.6 times as fast). It is still slow motion: about 2.5 to 4 simulated seconds for each real one, 1 to 3% of what the clock of the game asks for. A crash of a day would take many hours.

## What changed

1. *The sums of the two bodies* come from a kernel. Before, 50 million points were drawn to add them up: 41.5 of the picture's 53 ms. For everyone, same picture.
2. *Late pulls*, only with `Quick::late`, off by default. Gravity of a leaf is taken to change evenly and is worked out anew only when that would be off by more than a share (1e-3). Between a third and a half of the pulls are then due. This changes the numbers, so it needs the checks below.
3. *The sort* takes eight turns in place of twelve and may go on with the next picture. Same order as before. In one piece it took 43 ms, longer than a whole picture at 30.
4. *The count of what is left* goes over in parts, to a thread. It had held up pictures.
5. *The least work for a picture* counted every pull as due. It now counts those that are, and with a longer picture a round may be spread over up to 24 of them (12 before; unchanged at a million and below). This one is a choice, not a gain: it moves time from the gas to the pictures.
6. *A drop* of spray is one triangle, not two. Hardly any gain (4.4 to 4.1 ms in the debris).

What each gave, ten million pieces from 1.5 on, 45 s each, one after the other:

| | Pictures a second | Low | Gas, picture, ms | Simulated s each s |
|---|---|---|---|---|
| Before | 9.9 | 5.9 | 48.1, 53.2 | 1.5 |
| 1: sums from a kernel | 16.5 | 7.4 | 48.9, 11.7 | 2.8 |
| 2, 3, 4: late pulls, the sort, the count | 22.2 | 15.2 | 36.8, 8.1 | 4.9 |
| 5, first half: only the pulls that are due | 32.7 | 22.6 | 22.6, 8.0 | 4.2 |
| 6: a drop is a triangle | 33.4 | 22.1 | 22.0, 7.9 | 4.2 |
| 5, second half: a round over up to 24 pictures | 39.9 | 25.6 | 17.2, 7.8 | 3.9 |

So the crash itself got 3.1 times as fast at most, and some of that was given up for more pictures.

## Measured

RTX 5060 Ti, driver 621.47, Windows 11, without a window, each picture as soon as the card has room. One run of 8 s each, after 3 s. A 720p video was playing for at least part of it. Settled worlds from a state at that time after the touch (1 is 13.4 minutes); "stress" is unsettled and touching. *Shipped* is the gravity of 0.5.0 (theta 0.7) on `7b999e0f`, *before* the same with quick gravity, *now* with late pulls. All numbers: [results](gas-ten-million-results.csv). Repeat with `ceiling`, as its first lines say.

| Pieces | When | Pictures a second: shipped, before, now | Low, now | Median, 95%, 99%, longest now, ms | Gas, picture now, ms (before) | Simulated s each s: before, now | Memory, GB |
|---|---|---|---|---|---|---|---|
| 10,000,000 | stress | 9.0, 9.4, **44.7** | 31.6 | 22.1, 26.9, 29.5, 32.1 | 15.3, 7.0 (46.3, 60.0) | 0.8, 3.1 | 9.4 |
| 10,000,000 | -0.5 | 9.5, 10.4, **39.5** | 33.9 | 25.5, 27.6, 28.9, 29.7 | 18.9, 6.3 (43.6, 52.2) | 0.8, 3.8 | 9.0 |
| 10,000,000 | 0.3 | 9.4, 10.0, **41.3** | 33.4 | 24.2, 27.8, 29.8, 30.1 | 17.7, 6.5 (46.0, 53.6) | 0.8, 3.6 | 9.0 |
| 10,000,000 | 1.5 | 8.9, 10.3, **40.1** | 33.1 | 25.1, 27.8, 29.0, 30.3 | 16.7, 8.3 (41.7, 55.3) | 0.8, 3.2 | 9.1 |
| 10,000,000 | 7 | 8.1, 9.7, **37.2** | 29.9 | 26.5, 31.5, 32.7, 33.8 | 13.4, 13.4 (42.2, 60.6) | 0.5, 1.7 | 9.1 |
| 5,000,000 | stress | 18.5, 19.4, **62.5** | 46.7 | 16.1, 18.6, 20.1, 22.2 | 12.4, 3.5 (24.2, 27.4) | 3.8, 9.1 | 5.0 |
| 5,000,000 | -0.5 | 19.3, 19.8, **60.9** | 49.4 | 16.4, 18.6, 19.5, 20.8 | 12.4, 4.0 (24.2, 26.3) | 3.9, 10.2 | 5.0 |
| 5,000,000 | 0.3 | 18.7, 19.3, **63.0** | 48.9 | 15.9, 17.9, 19.3, 21.8 | 11.8, 4.1 (24.8, 27.0) | 3.5, 9.2 | 5.0 |
| 5,000,000 | 1.5 | 17.7, 19.1, **59.7** | 48.1 | 16.7, 18.8, 19.8, 21.2 | 11.6, 5.2 (24.3, 28.0) | 3.4, 9.4 | 5.0 |
| 5,000,000 | 7 | 16.4, 18.9, **60.4** | 49.0 | 16.6, 18.6, 19.5, 20.8 | 9.0, 7.5 (22.8, 30.2) | 2.7, 6.0 | 5.0 |
| 3,000,000 | stress | 29.9, 31.4, **87.5** | 65.7 | 11.4, 13.4, 14.9, 15.4 | 8.0, 3.4 (14.4, 17.5) | 7.1, 14.2 | 3.9 |
| 3,000,000 | -0.5 | 31.2, 32.3, **84.5** | 62.9 | 11.7, 14.0, 15.0, 17.0 | 8.5, 3.2 (14.6, 16.5) | 7.7, 18.8 | 4.0 |
| 3,000,000 | 0.3 | 30.0, 31.7, **85.0** | 65.1 | 11.7, 13.8, 15.0, 15.8 | 8.5, 3.3 (14.6, 16.9) | 6.5, 15.9 | 3.9 |
| 3,000,000 | 1.5 | 28.4, 30.7, **83.5** | 65.9 | 11.9, 13.9, 14.9, 15.6 | 7.8, 4.2 (14.5, 18.1) | 6.2, 16.5 | 4.0 |
| 3,000,000 | 7 | 24.7, 30.4, **82.0** | 59.9 | 12.0, 14.2, 15.4, 18.1 | 6.7, 5.4 (13.9, 19.1) | 5.6, 12.5 | 4.3 |
| 1,000,000 | stress | 72.7, 88.4, **115.9** | 85.2 | 8.6, 10.5, 11.3, 12.6 | 6.1, 2.5 (4.2, 7.1) | 19.9, 55.4 | 3.1 |
| 1,000,000 | -0.5 | 82.3, 91.0, **113.7** | 77.4 | 8.7, 10.6, 11.4, 19.9 | 6.4, 2.4 (4.4, 6.6) | 23.8, 62.7 | 3.0 |
| 1,000,000 | 0.3 | 80.3, 85.5, **116.5** | 78.9 | 8.5, 10.5, 11.8, 13.8 | 6.1, 2.4 (4.5, 7.1) | 19.6, 63.3 | 3.3 |
| 1,000,000 | 1.5 | 70.5, 78.8, **110.9** | 86.8 | 9.0, 10.5, 11.2, 12.0 | 6.1, 2.9 (5.0, 7.7) | 20.8, 67.5 | 2.9 |
| 1,000,000 | 7 | 67.4, 79.6, **113.5** | 87.0 | 8.8, 10.5, 11.1, 11.9 | 5.8, 2.9 (5.0, 7.5) | 18.5, 57.8 | 2.9 |
| 100,000 | stress | 371.9, 344.1, **423.9** | 125.5 | 2.1, 4.3, 7.1, 11.0 | 0.4, 1.9 (0.5, 2.3) | 113.2, 113.2 | 2.6 |
| 100,000 | -0.5 | 386.9, 401.2, **524.8** | 160.7 | 1.7, 3.0, 5.5, 7.5 | 0.3, 1.6 (0.4, 2.0) | 108.2, 108.2 | 2.5 |
| 100,000 | 0.3 | 391.1, 395.8, **498.9** | 154.4 | 1.8, 3.3, 5.8, 8.9 | 0.3, 1.7 (0.4, 2.1) | 119.0, 119.0 | 2.5 |
| 100,000 | 1.5 | 338.1, 347.8, **435.4** | 151.3 | 2.0, 4.4, 5.9, 9.1 | 0.4, 1.9 (0.6, 2.3) | 153.4, 153.4 | 2.5 |
| 100,000 | 7 | 143.6, 183.4, **326.1** | 109.2 | 1.9, 6.2, 7.8, 12.7 | 1.5, 1.5 (3.5, 1.9) | 502.0, 506.2 | 2.5 |

**The simulated time in this table is too rough with three million pieces and more**: in 8 s the old program gets through one to three rounds' worth of steps, and it came out at half of what the half hour gave. Take the half hour for that. In it the longest picture of the new one was 346 ms, once, and 184 ms, once; I don't know why.

The low is the mean of the slowest hundredth of the pictures. I did not see the stall of 1.69 s again, in the old program either, so I can't say what it was.

**The pictures are the same.** Ten million pieces, same state, before against now: 42.8, 47.8, 48.9 and 48.3 dB at -0.5, 0.3, 1.5 and 7. Nothing I can see ([sheet](gas-ten-million.jpg), before on the left).

## Is it still right?

Whole crashes of 24 hours, quick gravity both times, fresh pulls against late ones (1e-3).

| | Fresh pulls | Late pulls |
|---|---|---|
| Classic, 100,000, four orientations: disc in Moons (RTX 5060 Ti) | 1.18, 1.29, 1.23, 1.31 (mean 1.25) | 1.16, 1.31, 1.27, 1.33 (mean 1.27) |
| Classic, 300,000, six orientations: disc | 1.23, 1.32, 1.08, 1.10, 1.26, 1.04 (mean 1.17, spread 0.11) | 1.23, 1.25, 1.03, 1.11, 1.34, 1.06 (mean 1.17, spread 0.12) |
| the same: angular momentum off after 24 hours, mean | 0.054% | 0.054% |
| Classic, 1,000,000, four orientations: disc | 1.54, 1.64, 1.57, 1.06 (mean 1.45, spread 0.27) | 1.78, 1.43, 1.65, 1.02 (mean 1.47, spread 0.33) |
| the same: angular momentum off after 24 hours, mean | 0.049% | 0.055% |
| Graze, 100,000, four orientations: angular momentum off after 24 hours | 0.09, 0.12, 0.28, 0.10% (mean 0.15%) | 0.23, 0.27, 0.21, 0.20% (mean 0.23%) |

The orientations are 0, 90, 180 and 270 degrees, or every 60. Those with 300,000 and more, and the grazes, ran on a rented RTX 5090. Single pairs with a million differ by up to 0.24 Moons, to both sides. I ran the last three after the first had shown 0.24 more. Four pairs can't rule out a shift of a tenth.

With 100,000 pieces the energy was off by at most 0.093% against 0.140% of the blow; it was not worked out above that. Head-on (100,000): -1.51% against -1.54%. Pull against the sum over all pairs, a million pieces: rms 2.2e-4 against 2.7e-4 (0.5.0 at theta 0.7: 1.2 to 1.5e-3).

Angular momentum drifts more in grazes with late pulls, inside the bound of 0.5% that the tests hold.

**What did not work.** Tiles of 256 pieces for density and pressure: the same to the last bit, and slower.

**What it does not show.** One card. Single runs, so a few pictures a second mean nothing. Nothing of ten million was run to the end, so nothing is known of its disc. The share 1e-3 was chosen on the states of these tables. Strength and ice were not timed.

**Found on the way.** `woken` is not put in the new order by the sort. Older than this work, not mended here.

**Where the rest goes.** A round of ten million takes about 153 ms: gravity 64, pressure 53, density 24, 9 fixed, and the sort. At 40 pictures a second it is spread over about ten of them. Nothing found here would make the crash run at the speed of the clock on this card: that needs 30 to 250 times as much. More pictures a second are only a matter of giving the gas less.

**Tests.** On `a100d670` the crash tests gave 45 passed, 4 left out, 1 failed: `the_moon_stays_round`, two worlds that come to rest twice were not the same to the bit. The shape was right (1.080 and 1.610). It failed like that once in 0.5 too. Three programs of crash tests ran on the card at once. Not run again yet, not explained. The gas tests passed on `0f635a78`, before changes 5 and 6; since then only its tests of the pace ran (6 passed). The game's own tests were not run.

**Next.** A Tier 3 study before late pulls or quick gravity become the standard: fresh states, and a million pieces from more sides. Zach decides.
