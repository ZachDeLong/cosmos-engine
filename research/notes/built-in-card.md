# Version 0.5 on built-in graphics

30 December 2026 · Claude · `claude/built-in-card`, on 5908d837 · exploratory (Tier 2)

**Question.** Does 0.5 hold on the AMD graphics built into a Ryzen 7 9700X: is it right, does it never die, and is it as fast as it can be? One test fails there. Is that a fault?

**Earlier work.** [Why the viewer died there](built-in-graphics-start.md); its mend is in 0.5. [Thrown moons](moon-throw.md), whose test fails. [The gas in the game](gas-fast.md), which left open why the card's clock says nonsense.

The driver is 25.10.36 of November 2025. The other card in this PC is an RTX 5060 Ti (621.47).

## 1. The test that fails is no fault

`marked_set_and_density_match_the_f64_method` compares thrown moons on the card with the same method in f64. The worst bin was off by **11.5%** on built-in graphics, 10% is allowed, and 8.5% came out on the RTX. Release 0.4 fails there with the same digits in every line, and the driver is older than that.

**The two cards round alike** (`card_rounding`), in units of the last place, mean and most:

| | Built-in | RTX |
|---|---:|---:|
| x y | 0.29, 0.50 | 0.29, 0.50 |
| x / y | 0.46, 1.90 | 0.47, 1.96 |
| square root | 0.33, 0.92 | 0.35, 0.94 |
| sine | 1.03, 3.49 | 2.37, 9.71 |
| cosine | 0.49, 2.33 | 1.58, 4.99 |
| x y − y rounded once (fused) | always | always |
| below 1.2e-38 | 0 | 0 |

**Chance is as large as the bound.** In f64 the same moon was thrown again, with each tracer's start moved by half a last place of f32 (`moon_scatter`). Worst bin, moon of 3 × 10⁻⁴:

| | Least | Middle | Most | A moon 10% too heavy |
|---|---:|---:|---:|---:|
| 10,000 tracers, 14 runs | 7.2% | 13.0% | 21.7% | 20.7% |
| 100,000 tracers, 11 runs | 2.4% | 3.0% | 4.3% | 23.0% |

With 10,000, f64 fails against itself in 12 of 14 runs, and a moon that is really wrong does not stand out. The test now takes 100,000 tracers. **The bounds are the same**, 1% and 10%. The [older note](moon-throw.md) is sealed and keeps its numbers from 10,000. Built-in graphics have 3.1% at worst and the RTX 3.0%.

What is left: with the heaviest moon f32 loses about 3% more tracers from the ring than f64 does (9,252 and 9,381 against 8,969; f64 moved by a hair 8,843 to 9,003). That is on both cards, and small beside what [the method itself](moon-throw.md) is off by.

## 2. Two faults of ours, both only seen there

**The times were those of another picture.** We wrote the card's time and asked for it in the same commands. AMD's driver then gives what was there before, from a picture earlier. Whatever goes by the times learned nonsense: how much gas is worked out for a picture, how fine the ice is drawn, and every table of times from this card. They are asked for in commands of their own now. `times_are_of_their_own_picture` and `times_are_of_their_own_frame` fail without that.

**Work of many seconds in one go.** Windows takes a card away that is busy for over two seconds while somebody else wants it. 32 rounds of 100,000 pieces did that. Only checks and films ask for so many, not the game. Built-in graphics now get what they can do in 0.4 s. `a_world_alone_stays_at_rest` lost the card before, after 4 s. Now it runs on, but it was stopped after 170 s and has never finished there.

**So is every older time from built-in graphics wrong?** Those of one view over and over are right, because the picture before was the same. Times that change from picture to picture were one or two pictures late.

## 3. Worlds that break

The Moon on the Earth, 2560 × 1440, played in a hidden window:

| | Before | After |
|---|---:|---:|
| Pieces | 100,000 | 30,000 |
| Drawn at | 2560 × 1440 | 1280 × 720, then 1024 × 576 |
| Cells of the box of dust | 160 | 96 |
| Drawing the pieces, before the touch | 89 to 102 ms | 22 ms |
| Drawing the pieces, after the touch | not seen in the game; [194 to 316 ms](impact-edge.md) in the drawing test | 37 to 44 ms |
| Time stands while the pieces come to rest | about 70 s, 2 pictures a second | 29 s, 8 to 9 pictures a second |
| Pictures a second as the Moon comes down | 9 to 11 | 8 to 9 |
| Speed of time as it comes down | 0.06 to 0.08 of what is meant | 0.21 to 0.49 |
| Speed of time after the touch | not reached in over three minutes | 0.68, falling to 0.30 after 11 minutes |

The rest of a picture among the planets takes 37 to 48 ms on top, and the work on the pieces 20 to 50 ms. So a whole picture takes 110 to 126 ms. In the drawing test 100,000 pieces at the smaller size and with 96 cells took 44 to 66 ms.

- **The first guess of what a round costs** was the RTX's. The truth is some 23 times as much, so the first pictures took 0.25 s and the time kept in reserve then all but stopped the pieces. `the_first_pictures_are_in_time` holds that.
- **The small picture is stretched** with a mean of four pixels. At full size it is the same to the last bit, and `a_small_layer_is_stretched` holds both.
- **An outline of the Moon** stood around it before the touch, thick with few pieces and as a row of dots with 100,000, so on the RTX too. The globe was taken to be as large as its outermost pieces lie. The shader now knows how large it is.
- While time stands for the pieces, it says "Getting the pieces ready".

- **Two moons of ice that broke out of sight ended the program**, on every card, by what the code says. Half of what they are drawn with was made for ice and half for rock. `ice_out_of_sight_does_not_end_the_program` fails without the mend.
- On the RTX nothing changed but the dots: 100,000 pieces, all pixels, 6.1 to 7.2 ms for a picture of the hit before and after.

At 1920 × 1080 the hit ran for four minutes at 9 pictures a second. Time went at 0.3 to 0.4 of what is meant for the first half hour and at 0.10 to 0.15 from the second hour on. The RTX itself falls to 0.5 after 50 minutes. A whole hit takes far longer on built-in graphics than on the RTX, half an hour or more by these numbers.

### The other new places

At 1920 × 1080, one minute each, in a hidden window. The program chose all sizes by itself. The card was never lost.

| | Picture, middle | 99 of 100 under | What is given up |
|---|---:|---:|---|
| Opening ring, a million | 30 ms | 91 ms | stops of up to 0.12 s |
| Ice up close, one size | 26 to 32 ms | 44 ms | 0.4 of the pixels a side; time at 0.23 of what is asked for |
| Ice up close, sizes 1 to 10 | 66 to 73 ms | 100 ms | 0.4 of the pixels a side; time at full speed |
| Black hole | 18 ms | 20 ms | fewer pixels, as many as fit in 19 ms |
| Star torn by it | 18 ms, 35 ms in the first 20 s | 66 ms | 12,000 dots and no gas, as in 0.4 |
| Own system, a star thrown in | 14 ms | 15 ms | nothing |

With many sizes 25 ms go into the Sun's map of shadows and 25 into the light.

## 4. All tests

On built-in graphics, up to four tests side by side, small maps. "Too slow" is stopped after 140 to 280 s, most of them beside three others, without a verdict. Ignored ones are ignored by default.

| | Passed | Failed | Too slow | Ignored |
|---|---:|---:|---:|---:|
| cosmos-core | 127 | 0 | 0 | 0 |
| cosmos-gpu | 179 | 0 | 0 | 10 |
| cosmos-gas | 28 | 0 | 6 | 3 |
| cosmos-crash | 30 | 0 | 13 | 4 |
| cosmos-viewer | 620 | 0 | 14 | 66 |

Three failed at first:

- The moon test of part 1.
- `leaving_the_belt_gives_the_maps_back` found 448 kB of 215 MB still in use. AMD's driver keeps that much from the first visit on and no more after four visits, so nothing leaks. The test allows 1 MB once and now looks that a second and a third visit add nothing. It passes on the RTX too.
- `the_revision_is_that_of_the_source` compares the program with the newest commit, and I had made one since the build.

Too slow in cosmos-crash: four of `known` (among them `a_world_alone_stays_at_rest`), four of `strength`, three of `moons`, one each of `handover` and `remnants`. In cosmos-gas: five of `planet`, and the star at rest in `known`. In cosmos-viewer: five of the flight to the Sun, two of clumps seen from far, two of shimmering pieces, two of what the ice sends back and where it touches, the far images of the patch, a star thrown at the hole, and what is told of a hit.

cosmos-core and cosmos-gpu ran before the mends of part 2, which do not touch them.

## What it does not show

- One computer. Its monitors hang on the RTX. No Intel graphics, no laptop.
- How a hit ends after many hours there: nobody watched to the end.
- A strip along the Earth's edge is smeared before the touch with 30,000 pieces. With 100,000 it is hardly seen.
- The Moon is half transparent where it stands before the Earth's edge just before the touch, on both cards and with 100,000 pieces too. Not looked into.
- Before and after in part 3 are one run each.
- With 30,000 pieces the smaller world has to have 0.67% of the mass of both to break, not 0.2%. Below that they merge as in 0.4.

**Look again** when AMD's driver changes, when the number of pieces does, or if somebody has a slower card than this.

## How it was made

`cargo run --release -p cosmos-gpu --example card_rounding`, and `--example moon_scatter -- 11 10`. The game with `COSMOS_HIDDEN=1 COSMOS_SECONDS=100 VK_LOADER_DRIVERS_SELECT='*amd*'` and `--window 2560x1440 --frame-log FILE --belt known --break-worlds --belt-at 6:fly=earth --belt-at 14:crash=moon`.
