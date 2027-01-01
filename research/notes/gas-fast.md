# The gas, three times the pieces without a stutter

24 December 2026 · Claude · `claude/gas-true`, from 351187f · exploratory (Tier 2), no accuracy claim

**Question.** Zach sees jumps in the frame times and wants the gas finer and smooth at the same time. The first show had 100,000 pieces and was on the edge while the stream crosses itself ([gas](gas.md), criterion 3). Where does the time go, and how much of it is waste? Follows [is the gas real?](gas-true.md), whose tests it must not make worse.

## What must hold

Written and committed before the judged runs. **Seen until then:** the cost of each kernel on a rented RTX 4090, with the show's star of 300,000 pieces at four moments. Nothing yet on the RTX 5060 Ti.

**1. Smooth.** The star at the hole with **300,000 pieces** at 2560 × 1440 on the RTX 5060 Ti, gas and picture together, from the throw to t = 3,000: **99 of 100 frames under 16.7 ms while the stream crosses itself** (t = 2,000 to 3,000), and over the whole run. A frame is counted from its beginning until the card is done with it, without a window, as in the first note. How fast the clock then runs is reported next to it: a show that is smooth because it hardly moves is not what is wanted, but it is no miss either.

**2. The same gas.** What is changed for speed changes no result:
- a star done in parts of rounds is where it is with whole rounds, to a thousandth of its radius for half of the pieces;
- all quick tests of `known`, `true` and `planet` pass; the slow ones once;
- the show's star with a lower bound for the widest piece: what is eaten, still bound and made as heat by t = 6,600 within 3% of that without it (100,000 pieces).

**3. A larger opening angle for the pull** (0.8 in place of 0.6, with quadrupoles) becomes the standard only if
- the two stars that fly apart keep their angular momentum to 0.5% with 100,000 pieces (criterion 8 of the note before), and
- the four Moon crashes with 100,000 pieces, turned by 0, 90, 180 and 270 degrees, give a mean disc and a mean loss within the spread of the four at 0.5 (discs 1.72, 1.83, 1.97 and 2.41 Moon masses, mean 1.98; gone 0.23).

**4. Wendland's spreading** becomes the standard for gas only if the planet's star rests with it by the same bounds as now, the tests of `known` and `true` pass, and Noh, tube, vortex and shear are none of them worse by more than a tenth.

*Changed at 17:15, before the runs that judge it.* First tries showed: with 100 neighbours the star with 36,000 pieces in its planet sinks into itself, and rests only with four times as many. With **58 neighbours, as many as the spline has,** Wendland's function costs the same, and Noh, tube, vortex and wave with 38,000 to 230,000 pieces are each a little better than with the spline. So that is what is judged. The star is set up anew: its pieces no longer lie in shells (which left gaps in the thin top: also with the spline the test fails with 30,000 pieces for that reason), and its entropy is 1.65 in place of 1.574, because the old one makes the Sun's outer layers 6 to 15% too dense. The bounds of its test stay. Rock keeps the spline.

**5. Gas that shines its heat away.** A first try, with 100,000 pieces. Bonnerot et al. 2016 ran their star also with the other extreme: all heat that shocks make leaves at once as light (their run RI5e.8). Ours loses it within one GM/c³ (a round at the nearest point takes 180), down to the pressure over density that the torn star has before its stream crosses itself. After 8 rounds of the star, by [their text](https://arxiv.org/abs/1501.04635) (3.1 and 3.4):
- a "thin and narrow ring" at the circle that has the star's angular momentum, or "slightly outside" of it: the middle one of all distances between 1.0 and 1.25 of that circle's, and half of the gas within 15% of it to both sides;
- at most 5% eaten (they: 3%, and "less than 5%" with more pieces);
- mean energy at the circle's, somewhat above it: off by 0 to +0.2 of it, coming from about +0.6.

*Before the judged run of 1.* First runs on the RTX 5060 Ti (not judged, 240 s each) gave 99 of 100 frames under 31 to 36 ms before the changes and under 20 ms after them, 21 ms in the crossing: not enough. A frame with four rounds took twice as long as one with none, for the same allowance, because the guess of what each part costs came from the other card. So the program now learns these costs itself from every picture (`Costs` in `pace.rs`), and keeps a spare for the one picture in 200 that takes longest. That is what the judged run judges.

## What came out

| Asked | Came out | |
|---|---|---|
| 1. 99 of 100 frames under 16.7 ms, 300,000 pieces | the last version was not measured: the card was not free. The one before it: under 21 ms in the crossing, 20.1 ms over 240 s | **open**; the one before it a **miss** |
| 2. In parts as in whole rounds, to 0.001 radii for half | 0.000005; for all 0.000027 | **pass** |
| 2. The quick tests | known 9, true 4, planet 7, and the new one | **pass** |
| 2. The slow tests | two of three; the heavy planet's energy is off by **5.5%** at t = 14 (5% asked), 1.5% at the end | **miss** |
| 2. A bound for the widest piece: eaten, bound, made | 0.3% at most (3% asked) | **pass** |
| 3. Opening 0.8: two stars; crashes | 0.55% (0.5% asked); the four not finished | **miss**, stays at 0.6 |
| 4. Wendland with 58 neighbours | rests, all quick tests, nothing worse | **pass**, standard for gas |
| 5. Gas that shines | three of four | eaten is a **miss** |

**The heavy planet.** Its energy error is no steady loss but a jolt at the first touch (t = 12 to 14), when little heat is there to compare it with, and it changes with the number of pieces. Run again after the miss to understand it, so no judged test, with the new star each time; largest error up to t = 18:

| Pieces | 30,000 | 36,000 | 45,000 |
|---|---|---|---|
| Wendland | +5.4% | +5.5% | −1.8% |
| Spline | +1.8% | +1.1% | **−6.0%** |

With the old star the spline gave 3.3 to 4.7%, which is why 5% was asked at all. So both functions miss at some number of pieces and hold at others, and the bound was met by luck before. Where the jolt comes from is not known; it is the next thing to look into for this case. The story is the same with both: 1% gone at t = 12.25 and 12.5, half at 25.5 and 25.25, 39% and 38% outside at the end.

**Before and after, not judged.** 300,000 pieces at 2560 × 1440 on the RTX 5060 Ti, 240 s from the throw each, from the beginning of a frame until the card is done. *After* is without the learned costs, and neither run got to t = 3,000:

| Time after the throw (GM/c³) | Before: median, 95 and 99 of 100 below | After |
|---|---|---|
| 0 to 450, the fall | 26.2, 37.0, 38.9 ms | 15.2, 17.5, 18.5 ms |
| 450 to 1,800, on the way out | 4.6, 14.8, 15.3 | 5, 14.8, 15.1 |
| 1,800 to 2,250, back again | 11.7, 21.6, 24.7 | 12.2, 18.4, 21.0 |
| 2,250 to 2,400, crossing | 10.1, 21.8, 23.8 | 13.1, 18.3, 21.3 |
| All: frames over 16.7 ms | 24% | 9% |

The clock then runs at 0.15 to 0.2 of what was asked for while the stream crosses itself, at 0.3 during the fall, and in full on the way out. So the crossing is slow motion, not a jump. The picture alone takes 1.7 to 2.9 ms of each frame.

With the learned costs there is only a run on the rented RTX 4090, shared with others and only for the fall (t = 0 to 150): the card's own time for gas and picture went over its 13.5 ms in 0.8% of 656 frames. That says the sharing out works, and nothing about Zach's card. To judge it there, some 7 minutes: `cosmos-gas --bench OUT.csv --pieces 300000 --until 3000 --after 480`.

## Where the time went

**The window did wait.** It sent the work for one picture, stood still until the card had done it, and only then began the next one. On Zach's card 2.9 ms pass that way in every frame (until the card begins, and until the program hears that it is done), whatever the frame holds. It also planned only 11.5 of 16.7 ms, because a round could not be stopped: with 300,000 pieces a round in which all end their step takes longer than a frame, and then the frame was late. The loop of the long runs waits after every 16 rounds in the same way, which is why the rented card, three times as fast on paper, was hardly faster.

**Now the card decides itself where to stop.** The program sends more than enough work for each picture together with an allowance. A small kernel between the others counts it down (`tell.rs`). When it is used up, all further steps of that picture come out empty, also in the middle of a round, which goes on with the next picture. How large the allowance may be follows from what the card needed two pictures before. The next picture is written while the card is still at work on this one. What a round, a sort and a bunch of 64 pieces in each kernel cost, the program learns from every picture by least squares, so it needs no numbers for a card it has never seen. A star of 8,000 pieces done in 275 such parts, 243 of which ended within a round, is where it is with whole rounds: half of its pieces to 5 millionths of its radius, all to 27 millionths.

**One lone piece held up all others.** At t = 2,250, just as the stream meets itself, a round took twice as long as before and after. One piece had drifted so far off that it reached 20 GM/c² and looked at 27,000 others; the group of the card that worked on it took as long as all others together. Two cures: a piece looks for neighbours only 4% farther than it reaches (it was 12%), and only the one in a hundred thousand for which that is too little looks again; and in the show nothing reaches farther than 10. That changes what is eaten, bound and made as heat by t = 6,600 by 0.3% at most.

| One round in which all pieces end their step, 300,000 pieces, RTX 5060 Ti | Before | Now |
|---|---|---|
| Falling star, t = 1,350, with the pull of its own weight | not measured | 10.6 ms |
| The stream meets itself, t = 2,250 | 8.0 ms | **4.3 ms** |
| Crossing, t = 2,700 | 5.6 ms | **4.8 ms** |

Of the 10.6 ms the kernels' own clocks name 4.5 for the push, 1.4 for the density and 1.0 for the sort; they do not add up to the whole on Windows, so only the whole is to be trusted. 100,000 and a million pieces were not measured on Zach's card.

**What did not help,** measured and taken out again: each piece going through its own list of leaves in place of the bunch's (dense +60%, push +30%), and larger tiles with a list for each piece (10 to 35% slower on Zach's card). A second look for the right reach is needed in one of 1,000 bunches, so foretelling the reach would gain nothing. Drift, tree and marks, done for all pieces in every round, are 0.04 ms of a round of 4: doing them less often gains nothing either.

## The larger opening angle: no

| Opening, with quadrupoles | Two stars that fly apart, 100,000: angular momentum off at the end | Crashes with 100,000 pieces: disc, gone, angular momentum off |
|---|---|---|
| 0.6 (stays) | **0.13%** | at 0.5: 1.72 to 2.41 Moons, 0.19 to 0.25, up to 0.06% |
| 0.7 | 0.80% | not tried |
| 0.8 | 0.55% | two of the four, then stopped: 1.76 and 1.76, 0.22 and 0.23, up to 0.37% |

The crash would bear it, the two stars do not (0.5% was asked), and a quarter less for the pull is not worth a leak. The numbers go up and down by some tenths of a percent on the way, so 0.7 is not proven to be worse than 0.8, only no better.

**The Moon crash with a million pieces** (opening 0.5, not turned) came out while this was made. After 24 hours: disc 2.44 Moons, 1.7% iron, 63% from the smaller world, 0.14 Moons gone, angular momentum kept to 0.02%. With 300,000: 1.82, 1.6%, 55%, 0.21. So more pieces do not settle the disc; with a million it is too heavy again and too little is gone. Both runs hold one large lump, of 1.85 Moons at 3 planet radii with a million, of 0.70 Moons far out with 300,000: whether such a lump forms and where it goes decides the numbers, and one run each says little.

## Wendland's function, and a star that rests better

With 100 neighbours, as its authors mean it, it does most for gas that slides past gas, but it is not to be had for nothing: a round costs a fifth more, and the star in its planet's way, only three or four pieces deep at the top, sinks into itself unless it gets four times the pieces. With 58 neighbours it costs what the spline costs and is a little better in every test, so that is the standard now. The full number stays there to be asked for (`eta` = 1.44).

| The same number of pieces, with the switch for friction | Spline, 58 | **Wendland, 58** | Wendland, 100 | Right |
|---|---|---|---|---|
| Noh, a million: density behind the shock | 52.4 | **53.3** | 50.8 | 64 |
| Noh, 100,000 | 35.6 | **37.1** | 32.2 | 64 |
| Tube, 400 along it: errors of density, speed, heat, pressure | 0.053, 0.074, 0.043, 0.026 | **0.053, 0.071, 0.041, 0.025** | 0.053, 0.069, 0.044, 0.026 | 0 |
| Vortex, 128 to a side: motion left | 55% | **56%** | 79% | 100% |
| Vortex, 256 to a side | 56% | **61%** | 84% | 100% |
| Wave between two gases, 256 to a side | 0.028 | **0.035** | 0.053 | 0.15 |
| Cold ring, 100,000: width after 10 rounds, from 0.080 | 0.207 | **0.206** | 0.209 | |
| Two stars that fly apart, 100,000: angular momentum | 0.13% | **0.19%** | 0.06% | 0 |
| Star at rest, 10,000, 100 of its times: middle; energy | not run with the finer pull | **−1.2%; 0.006%** | | 0 |

The star of the planet's dive was tested by a bound that it met by luck. Its pieces lay in shells, and at some numbers of pieces a gap between two shells fell on a place where the test asks for the density: with 30,000 it failed with the spline too. Its pieces are now strewn between the shells, and its entropy is chosen so that its density is near the Sun's where the planet meets it. It holds the old bounds with both cases of the program, its energy steady to 0.014%.

## Gas that shines its heat away: a first try

The same star at the hole, 100,000 pieces, after 8 rounds. It begins to shine only once it is torn: with the cooling on from the start it fell in on itself, which is no question to ask of it. (That was changed after the first try and before this run.)

| | Asked, after Bonnerot et al. | Ours, shining | The same without |
|---|---|---|---|
| Middle one of all distances, over that of the circle | 1.0 to 1.25 | **1.14, pass** | 3.86 |
| Gas within 15% of it | half | **more than half** (from 1.02 to 1.17), **pass** | no (from 2.5 to 9.6) |
| Eaten | at most 5% (theirs 3%) | **7.8%, miss** | 26% |
| Energy, off from that of the circle | 0 to +0.2 | **+0.08, pass** | +0.66 |
| Height of half of it, over its distance | "thin" | 0.005 | 0.25 |

So the heat decides what is left: a thick cloud if it stays, a thin ring if it goes, and our gas can do both. It loses too much into the hole, 2.6 times theirs, most of it between the fourth and the sixth round (2.2% by 3.75, 6.6% by 6). Theirs lost less with more pieces, so that is the first thing to try. The ring is thinner than our pieces can follow: half of them lie within 0.005 of their distance from its plane, which is one layer, so its height means nothing.

**The plan, if this goes into the show.** (1) Again with 500,000 pieces: does the loss fall below 5%? (2) A true rate in place of "at once": light leaves a thick gas slowly, by its depth, so the thin edge cools first. Every piece knows its density and reach, from which a depth can be had for nothing. (3) What it loses is what it should shine with in the picture; today the glow comes from the heat made. (4) Only then a switch in the program: *keeps its heat* or *loses it*. The cloud should stay the standard: by the paper's own estimate (section 4.3, equation 18) light gets out in time only in their shallowest passage, not in one as deep as ours.

## What is open

- **The judged frame times** on the RTX 5060 Ti, above. Its first frame once took 157 ms, which was not looked into.
- **The narrow passage at the hole.** Most rounds of the crossing are still spent on the few pieces nearest to the hole, whose steps are the shortest. A round there costs half of what it did, their number is the same. Fewer would need longer steps there or a coarser stream, and both change the result, so it was left.
- **Sorting** is a tenth to a quarter of a round's price and now comes only every 8 rounds, between two pictures. Sorting still less often was not tried.
- **The heavy planet's jolt** at the first touch, above.
- **The crash** stays too heavy with a million pieces. Its rock is the next suspect, not its number of pieces.
- **Finding out who is near first,** and doing the dear part only for those, may make the push faster on Zach's card, where only one pair in 20 is near. It is built and brought nothing clear on the crowded RTX 4090; not timed on Zach's.
- **Cards whose clock cannot be trusted.** On the processor's built-in graphics the measured times seem to belong to the picture before. The program then learns nonsense and falls back to a twelfth of a round for each picture: it runs, but slowly. No other card than the two here was tried. *Mended on 30 December: the times were asked for in the same commands that take them, and there AMD's driver gives those of the picture before ([note](built-in-card.md)). The torn star as gas is still switched off there.*
- **Thinner haze.** The gas thrown far out is still seen as single soft blobs in some pictures. Only more pieces help, or a way to split those that are far apart; neither was tried.

## Sources and how it was made

Read, no code of others: Dehnen and Aly 2012 ([1204.2471](https://arxiv.org/abs/1204.2471)), equations 18 and 19, for what a piece counts of itself with fewer neighbours; Bonnerot et al. 2016, sections 3.1, 3.2 and 3.4; Price et al. 2018. The cost of a round and why: `cargo run --release -p cosmos-gas --example cost -- KEPT look=1`; frame times: `cosmos-gas --bench OUT.csv --pieces 300000`; the gas that shines: `--example measure -- OUT bonnerot pieces=100000 until=19812 every=508 weightless=2264 shines=1`. `tests/pace.rs` holds the new part. Runs on a rented RTX 4090 (shared with others, so no times from it after 16:30) and frame times on Zach's RTX 5060 Ti.
