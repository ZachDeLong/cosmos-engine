# Are the hits of 0.5 right? What the pieces say

31 December 2026 · Claude · 8c159bee and later, `claude/v05-physics` · Tier 2, exploratory and after the fact, no accuracy claim. RTX 5060 Ti.

**Questions.** Is mass and momentum kept, and is what is left reasonable? Is the drawn-out Moon at the Earth in the pieces or only in the picture? Do the ring's moons break as such moons should? Why does `claude/no-wait` miss its bound on pressure?

## For the picture: the drawn-out Moon is in the pieces

The Moon falls on the Earth at 45 degrees with the speed of a fall. `cargo run --release -p cosmos-crash --example audit -- shape 100000 45 1 0`. Lengths are half of how far its pieces reach along a way, all but the outermost hundredth, over the Moon's first radius. An undisturbed ball has 0.86.

| Hours after the touch | Longest / narrowest, as in the game | The same, rock holds shear |
|---|---|---|
| -0.30 | 0.91 / 0.82 = 1.10 | 0.87 / 0.86 = 1.02 |
| -0.09 | 1.06 / 0.76 = 1.39 | 0.89 / 0.85 = 1.04 |
| 0.00 | 1.15 / 0.71 = 1.62 | 0.90 / 0.84 = 1.07 |
| 0.04 to 0.05 | 1.13 / 0.75 = 1.51 | 0.88 / 0.74 = 1.19 |
| 0.10 | 1.50 / 0.78 = 1.93 | 1.53 / 0.49 = 3.1 |

- **It is not a fault of the picture.** From 0.05 hours on pieces leave it too: 1% are past 1.3 radii at 0.045 h, 5% at 0.085 h, 32% at 0.165 h.
- **It is not how few pieces there are.** 400,000 give 1.61 at the touch, in a run without the solar system around it, where 100,000 give 1.64.
- **It is right for a Moon of liquid.** An even liquid ellipsoid that keeps its volume, worked out by itself with the same fall from far away, has 1.24, 1.49 and 1.83 at -0.29, -0.10 and 0.00 h. It has no dense middle and falls from farther away, so it stretches more.
- **It is not right for our Moon.** That is solid. The game lets rock hold shear only if both together have less than 0.7 Earths, because above that it no longer changes how much is left ([strength](strength.md)). It does change the shape before the touch and in the first minutes.

An earlier note says 5% longer than wide 6 minutes before the touch ([broken-look](broken-look.md)). This measure gives 39% for the game's Moon there.

**What it would cost to let it hold.** 45 degrees, 100,000 pieces, card to itself: 39.6 s in place of 30.3 s for the first 6 hours, so 30% more for the same number of rounds. The largest world has 0.9977 of the mass in place of 0.9989. The day to its end, other angles and Mars were not tried, and nothing was looked at in the game. Zach decided for it the same day: next section.

**For Codex.** Nothing in the shaders makes the egg, and making the Moon rounder there would hide what the pieces do. The narrow dark or old-looking rim is still a question of the picture.

## The Moon is rock now

Zach, 31 December: strength for the Moon at the Earth, to be looked at through the whole hit and timed in the game before it stays. `the_moon_stays_round`, and pictures of hits at 0, 30, 45 and 60 degrees, eight each from 3 minutes before the touch to 15 after (`COSMOS_HIT=45,1.0,NAME`, test `a_hit_as_asked`; with `COSMOS_SOFT=1` as before).

- **It is round.** 1.06 to 1.08 times as long as wide at the touch, 1.61 before. At all four angles it goes in as a ball for the first three minutes and crumbles after that.
- **First try, both of them strong: not taken.** The Earth's outline got lumps of about a hundred kilometres. Its pieces lie as evenly as before (highest and lowest patch 0.966 and 0.973 of its radius), so it is in how the picture is made from them. The cause was not found. Only the Moon's pieces hold now (`Solid::from`), and the lumps are gone.
- **Second try, strong for the whole day: not taken.** A hit in the game had come to 18 hours after 840 s. Most of that was the fault in the pace below, so what strength all day would cost in the game is not known. By then the Moon is broken, so there is nothing to gain from it.
- **Now it holds until one hour after the touch** (`HOLDS`). By then the Moon is in pieces. Before the touch both come to rest as without strength, to the last bit.

| The pieces alone, 45 degrees, 100,000 | Without | With |
|---|---|---|
| Up to the touch | 2.4, 2.5 s | 3.3, 3.8 s |
| First hour after it | 4.5, 4.4 s | 6.5, 6.8 s |
| Whole day | 122.4, 127.6 s | 122.7, 131.3 s |
| Largest world | 0.9989 | 0.9976 |
| In no world | 0.0011 | 0.0024 |

In the game, 2560 x 1440, RTX 5060 Ti, nothing else of note on the card, in turn (`it_runs_smoothly`, `COSMOS_SOFT=1` for without):

| Whole hit | Without | With |
|---|---|---|
| Seconds | 410, 419 | 419, 414 |
| Card for the pieces, s | 123.1, 122.8 | 124.8, 123.8 |
| 99 of 100 pictures within, ms | 16.1, 15.9 | 15.8, 16.0 |
| Longest picture, ms | 37.2, 29.7 | 29.2, 29.4 |

The bound is 420 s. These runs leave next to no room, with or without strength. An earlier run without it took 365 s. Later the same day a hit with strength took 375 s with nobody at the PC, and 450 and 576 s with somebody there (9b4affee, one run idle). A browser took part of the card in the run of 576 s, and little in the one of 450 s. So the scatter between runs is larger than the room under the bound, and not explained.

**A fault in the pace, older than this.** Before it was mended a hit with strength took 571 and 673 s, one without 426 and 477. The pace keeps some time back for pictures that take longer than thought, and lets go of it with every picture that uses at least 0.7 of what it was given. That was held against all the time for the gas, with the 0.5 to 0.9 ms in it that any picture costs and that need no fuel. Once little time was left, no picture could reach 0.7, and what was kept back stayed at its most (4.6 ms) for minutes. The cost of a picture is higher with strength, so it was caught nearly every time. I had taken the slow runs for other programs on the card; with a log of what ran on it there were none. `the_spare_comes_back_down` fails with the old rule.

**Limits.** Whatever is left of the Moon after a graze is as soft as melt from the first hour on. The Earth is soft all the time. Other heavy pairs (Mars at the Earth, the Moon at Venus) are as before.

## Mass, momentum and what is left

`--example audit -- outcomes 30000`, 24 hours after the touch, two worlds alone. The rule is that of Leinhardt and Stewart 2012 (`rules.rs`). For a hit and run it does not say how large the largest is; that should be the larger world, which is given instead.

| Pair, angle, speed over that of a fall | Largest | Rule | Second | In no world | Rule's name for it |
|---|---|---|---|---|---|
| Earth, Moon 0, 1.0 | 1.000 | 0.999 | | 0.000 | merges |
| Earth, Moon 0, 3.0 | 0.998 | 0.995 | | 0.002 | grows |
| Earth, Moon 45, 1.0 | 0.999 | 1.000 | | 0.001 | grows |
| Earth, Moon 45, 2.0 | 0.992 | 0.998 | | 0.008 | grows |
| Earth, Moon 60, 1.5 | 0.990 | (0.988) | 0.006 | 0.004 | hit and run |
| Earth, Mars 0, 1.0 | 0.999 | 0.981 | | 0.001 | merges |
| Earth, Mars 0, 3.0 | 0.824 | 0.833 | | 0.176 | shrinks |
| Earth, Mars 45, 1.0 | 0.997 | 0.995 | | 0.003 | grazes and merges |
| Earth, Mars 45, 2.0 | 0.909 | (0.903) | 0.045 | 0.045 | hit and run |
| Earth, Mars 60, 1.5 | 0.908 | (0.903) | 0.088 | 0.004 | hit and run |
| Mars, Moon 0, 1.0 | 0.997 | 0.981 | | 0.003 | merges |
| Mars, Moon 0, 3.0 | 0.850 | 0.831 | | 0.150 | shrinks |
| Mars, Moon 45, 1.0 | 0.998 | 0.995 | | 0.002 | grazes and merges |
| Mars, Moon 45, 2.0 | 0.907 | (0.897) | 0.022 | 0.047 | hit and run |
| Mars, Moon 60, 1.5 | 0.905 | (0.897) | 0.089 | 0.006 | hit and run |

- All 15 end as the rule says.
- The middle of all pieces goes at 0.003 to 0.022% of the speed of the hit afterwards. It should stand still.
- 0.03 to 1.3% of the angular momentum is lost with 30,000 pieces. The most, 1.33%, is a head-on hit, which has next to none of its own.
- No lump of 100 pieces or more was ever counted as dust, so the limit of 12 lumps in `Outcome` took nothing away here.

What the run is told keeps mass to rounding and momentum to 1%, which `moons_break_beside_saturn` and `handover` hold. What flies off is taken out of the run with its momentum and pulls at nothing.

## The moons of the ring

`--example torn` with 30,000 pieces, then `torn_count`. Two moons of ice with a tenth of rock, 5.7e21 kg each.

| | Largest two, of both | Published |
|---|---|---|
| First opening: 14.2 degrees, 4.87 km/s, 5.7 times the speed of escape | 0.047, 0.047 | 0.028 by the rule for planets, 0.20 with its number for small bodies |
| Third opening: 40.6 degrees, 4.42 km/s | 0.351, 0.351 | 0.39 and 0.36 for smaller moons at 45 degrees (Hyodo and Charnoz 2017) |

Reasonable, and as [before](ring-moons-break.md). The nearly head-on hit leaves rubble and the slanted one two battered moons. The two largest go on ellipses of 0.11 and 0.25 round the planet, so the debris must be drawn out along the orbit and not stay a round cloud.

**Limits.** What stays together is told at 0.25 of the ring's time after the touch. In the first opening the two gather more until 0.88, 0.060 in place of 0.047, and the game does not see that. The sizes of the drawn blocks follow a published law and are not counted from pieces. Loose ice fades and never joins the ring.

## Why `claude/no-wait` misses its pressure

`--example bias` on that branch: a Moon by itself comes to rest as today, is let go for 6 hours, and the pressure in its inner half is held against the solution.

| Pieces of the Moon | Too high by, mean | With no iron |
|---|---|---|
| 1,200, as beside the Earth | 15.5% | 6.0% |
| 2,400 | 4.4% | 9.5% |
| 4,800 | 0.1% | 0.4% |
| 12,000 | 1.5% | 1.8% |
| 30,000 | 0.6% | 1.0% |

**The Moon beside the Earth has too few pieces, in both versions.** All pieces weigh about the same, so of 100,000 it gets 1,200. Whether its few pieces of iron matter the table cannot say. `no-wait` has a Moon that lies still and is steadily 9.1 to 9.3% off. Today's still swings between 7.6 and 19%, and the first moment happens to be a low one. So the miss does not come from the wait being shorter, and a longer rest would not mend it. More pieces for the lighter world would, and that is work on the kernels.

One laying-out each, so the numbers for few pieces are rough.

**Decision.** The bound stays and the miss stays a miss. The branch waits for the pass on performance after 0.5, unless Zach takes it as it is. It also has three conflicts with v0.5, and its last build was never timed.

## The test that failed on the RTX 5090

`time_goes_on_evenly_while_steps_change` in the ice patch. Not from 0.5's hits: 8723b484 fails too. It passes on the RTX 5060 Ti. `Pace::frame` cut what is left of a step to 0.999 also when it was, say, 0.9996, so up to a thousandth of a step of time was lost. Which steps a card is given decides whether that comes up. Mended, with a test that needs no card (`nothing_is_lost_just_before_a_step`). Not run again on a 5090.
