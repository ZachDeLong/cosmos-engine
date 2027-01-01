# The stream of the torn star: why it looked like a ribbon

29 December 2026 · Claude · `claude/star-stream`, from 0a21182f · exploratory (Tier 2), no accuracy claim

**Question.** A review of the 0.5 film says that the star's stream "initially looks a little too smooth and ribbon-like" and asks for more density variation, turbulence and fragmentation. How smooth is such a stream really, before it meets itself? And why does ours look like a strip of blue glass?

Lengths are in GM/c² and times in GM/c³ of the hole of 10,000 Suns. *Own sum* = worked out for this note.

## What is known

| | |
|---|---|
| **Does it break into clumps?** | Yes, but late. [Coughlin and Nixon 2015](https://arxiv.org/abs/1506.08194) find the first ones about a month after the tearing of a star like the Sun: some 1,600 of the star's own times (own sum). In their run the grain of the pieces sets them off; with a small bump put in on purpose they come at the same time for 100,000 and a million pieces. With an exponent under 5/3 none come at all ([Coughlin et al. 2016](https://arxiv.org/abs/1510.08066)). **Our stream is back after 34 of the star's own times.** |
| **Bumps in the density** | Put in before the farthest point they even out. Put in after it they stay, and are only drawn out along the stream ([Nixon et al. 2026](https://arxiv.org/abs/2605.20327), figures 9 and 10). The same paper warns of knots that come only from how pieces are split. |
| **Its own weight** | Holds it together across its way: [Kochanek 1994](https://ui.adsabs.harvard.edu/abs/1994ApJ...422..508K), [Guillochon et al. 2014](https://arxiv.org/abs/1304.6397), [Coughlin 2023](https://arxiv.org/abs/2305.01677). The last one gives a limit: denser than about a tenth of the hole's mass spread over the ball out to there. Below it the stream fans out. |
| **Until when it counts** | [Kubli et al. 2025](https://arxiv.org/abs/2510.26663): until about the farthest point of its way. [Bonnerot et al. 2016](https://arxiv.org/abs/1501.04635), the run ours is held to, keep it until the gas that is bound most is back at the hole, and leave it out from there on. |
| **Turbulence before it meets itself** | None in any of these. With ten thousand million pieces (Kubli et al., figure 1) it is a thin smooth line, as wide after the hole as before. Fans, threads and clouds come after the hit. |
| **Across it** | A cylinder that its own weight holds, dense in the middle ([Andalman et al. 2025](https://arxiv.org/abs/2512.08928) fit just that), with thin wings. |
| **What a camera would see** | The stream has some 100 g/cm³ (own sum from our run) and is opaque many times over: a smooth rope with a sharp edge, a bit darker at its sides. No structure inside of it could be seen. |
| **Colour** | A star like the Sun: 3,000 K on the way out and 6,000 K later, held up by hydrogen that becomes whole again (Andalman et al.). Ours is a white dwarf and still far denser: some 10,000 to 50,000 K (own sum: 10⁷ K inside at first, falling with the density to the power of 2/3). To an eye that is **pale blue**, whatever it is exactly. |

**So the review is right about the ribbon, and wrong about the cure.** A stream like this has no clumps and no turbulence yet. But it is a round rope with a dense core and thin wings, and no flat band.

## Why ours was a flat band

Measured on the star of the game, 200,000 pieces, incoming stream 75 to 85 from the hole at t = 2,050 (program: `crates/cosmos-gas/examples/stream.rs`).

1. **The run.** The gas's own weight was left out from t = 412 on (7 of the star's own times), "far below the hole's tide". It is not: the gas is then at 0.2 to 0.4 of the hole's mass spread over that ball, two to four times over Coughlin's limit. Without its weight the stream spreads freely in the plane of its way:

   | | Weight until 412 (as it was) | Weight always |
   |---|---:|---:|
   | Half of the gas lies within, in the plane | 1.32 | **0.38** |
   | The same, above and below it | 0.36 | 0.21 |
   | Dense over thin gas in it (95 and 5 of 100) | 4.6 | 7.5 |
   | Density over the hole's, middle one | 0.05 | 0.41 |

   So it was a real ribbon, four times as wide as thick, and an even one. **This is the main cause, and it was our fault.** The case of Bonnerot was right by chance: there 7 of the star's own times are longer than a whole round.
2. **The colour.** Cold gas had a light that grows only as the density to the power of 0.3. Core and wings differ by 1.6 in it.
3. **The thickness.** While the stream meets itself all gas is shown up to 30 times thicker, for the sake of the thin cloud. The stream then hides all behind it from edge to edge, and what one sees is the mean of its light: one blue.
4. **The smoothing.** From t = 2,000 on cold pieces are drawn 3.2 times as wide as they are, against grain. That blurs a stream which is only a few pieces thick.

Not the cause: the number of pieces, and the curve of the film.

**What could be seen of it before.** [gas.md](gas.md) had a run that kept the weight. It told of the heat only (8% less), so nobody saw what it does to the stream.

## What must hold

Written and committed before the runs that are judged. **Seen until then:** the numbers above; the stream with its weight kept until 1,950 and always, until t = 3,600; the picture as it was. Of the new way to draw it: nothing.

| # | What | Asked | As it was |
|---|---|---|---|
| 1 | Its weight counts until the first gas is back. Half width at 75 to 80, t = 2,050 and 2,400, over that with the weight always | at most 1.25 | 3.6; 4.6 |
| 2 | The same with a million pieces, t = 2,050 | within 25% | – |
| 3 | No clumps that are not real: along the core no lump twice as dense as what is around it, 200,000 and a million | none | none |
| 4 | Bonnerot's star with the same rule, 300,000 pieces, bounds of [gas-true](gas-true.md): eaten; bound | 20 to 32%; 85 to 97% | 28.1; 93.6% |
| 5 | The points 4, 5 and 6 of [stage 1](gas-in-game.md#what-must-hold) for the show's star: heat after the hit over before; ring with the most; heat near the hole before the hit; width after over before | 5; 35.7 to 59.5; 0.1%; 1.5 | held |
| 6 | Cuts across the incoming stream, from 60 away, t = 2,050 and 2,400: how much of its half width is over nine tenths of its light (a bell curve: 0.39) | at most 0.42 | 0.51; 0.53 |
| 7 | How soft its edge is: from 80 to 20% of the light, over the half width (a bell curve: 0.48) | at least 0.40 | 0.27; 0.26 |
| 8 | Its width at a tenth of the light over that at half (a bell curve: 1.82) | at least 1.7 | 1.32; 1.38 |
| 9 | Time of a picture, 99 of 100, RTX at 2560 × 1440, quiet: fall, way out, hit. Hit begins; t = 3,000 | 16.6 ms each. 150 s; 350 s | 14.6, 12.2, 16.2. 114 s, 336 s |
| 10 | No jumps, 10 s from t = 1,900, 2,050 and 2,400: largest change from picture to picture over the middle one; all light | at most 2; 3% | – |
| 11 | The kernels of the gas are the same, operation for operation | same | |
| 12 | The late cloud, points A to D of [its bounds](gas-in-game.md#the-late-cloud-what-must-hold), at t = 4,500 and 6,500 | held | held |

6 to 8 can hold and the stream still look dull. So it is looked at in full size and moving, too.

**What may be made up.** No clumps and no turbulence before the hit.

## What came out

30 December 2026. RTX 5060 Ti, 200,000 pieces where nothing else is said.

**What was changed**

- *Simulated.* The gas's own weight counts until the gas that is bound most is back at the hole (`Throw::weightless`): t = 1,934 for the show's star, 3,240 for Bonnerot's, always on a parabola. It is worked out from the star's own way. It costs little: the pull of the pieces on each other is off again before the gas piles up.
- *Drawn from what the run holds.* The stream shines as its density squared, as thin hot gas does, and always in the same pale blue. It is shown thinner than the hot gas, so one sees into it. Its pieces are drawn as wide as they are and five times as long along their way, instead of 3.2 times as wide all around. The same for the warm gas that swings around the hole, which looked like confetti.
- *Painted.* Threads. A piece belongs to one by its turn around the hole, which stays with it until something hits it. So they go with the gas and lie along it. No clumps and no turbulence.
- *Late cloud.* The new gas is more lopsided at t = 4,500, and some of it lay right before the hole. Before the shadow everything nearer than 95% of the way is now cleared away (86% before).

| # | Asked | Came out | |
|---|---|---|---|
| 1 | half width over that with the weight always, at most 1.25 | 1.00 and 1.09 (0.37 and 0.35 wide; was 1.35 and 1.48) | **held** |
| 2 | a million pieces, within 25% | 0.35 against 0.37: 5%. That run had the weight on all the time, which until then is the same | **held** |
| 3 | no false lumps | core even within 2% (200,000) and 1% (a million) | **held** |
| 4 | Bonnerot: eaten 20 to 32%, bound 85 to 97% | 28.4%; 94.0% | **held** |
| 5 | heat after over before 5; near the hole before the hit 0.1%; width 1.5 | 2,490; 0.014%; 1.31 | **held** |
| 5 | ring with the most heat 35.7 to 59.5 | 32.5 | **miss** by a hair, as 300,000 pieces already had it |
| 6 | flat share at most 0.42 | 0.36; 0.42 | **held**, the second only just |
| 7 | edge at least 0.40 | 0.47; 0.43 | **held** |
| 8 | width at a tenth over that at half, at least 1.7 | 1.56; 1.57 | **miss** |
| 9 | 99 of 100 pictures 16.6 ms: fall, way out, hit | 14.8; 14.8; 16.3 | **held** |
| 9 | the hit begins by 150 s | 120 s | **held** |
| 9 | t = 3,000 by 350 s | some 490 s (at 2,759 after 420 s, where the program stops; the old version on the same evening 328 s) | **miss** |
| 10 | largest change at most twice the middle one, from 1,900; 2,050; 2,400 | 1.7; 4.4; 6.2 (old version 2.5 and 3.7 at the last two) | held; **miss**; **miss** |
| 10 | all light 3% | at most 0.4% | **held** |
| 11 | kernels of the gas the same | all 33, operation for operation. Of the 26 parts that draw, 3 differ | **held** |
| 12 | late cloud, A to D | detail 6.6 to 8.3% and 8.0 to 13.6%, 0.30 to 0.70; light and dark 20 to 175 times, no white; a\* 9.6 to 15, b\* 33 to 46; shadow at most 0.0008 | **held** |

**About the misses.**

- *8.* The bound was wrong and stays. I took a bell curve for the stream. The gas itself, added up along the way of sight, has 1.6: it ends more sharply than a bell curve. To hold the bound I would have to paint wings.
- *9.* (Mended since, and the reason given here is wrong: [star-speed](star-speed.md).) The rope is denser than the ribbon was, so its pieces are smaller and have to take shorter steps. From t = 1,950 to 2,500 there is up to twice as much to do. No picture is late, but the hit plays slower: that part takes three and a half minutes instead of one and a half. What would help: 150,000 pieces (own sum: about as fast as before), or longer steps for cold gas that only falls. The second changes the kernels and needs all checks again.
- *10.* The largest changes are 0.04 and 1.2 of 255, right after the gas is taken up again from the disk, when it runs fast for a moment. In a film of the whole show no picture stands out: over the middle change of the second around it the largest is 4.9, in the old film 4.5, both where the gas goes on in small steps; all light changes by at most 0.3%.
- *5.* The thin stream meets itself a bit farther in.

**What it does to the rest.** More is swallowed: 1.6% instead of 1.0% by t = 3,000, 5.1 instead of 4.5% by 4,500 and 17.6 instead of 14.1% by 6,500. Heat by 6,500: 9% less.

**Still ugly.** For a while after the hit has begun, the first hot gas inside of the loop looks boxy beside the hole: too few pieces for the cells it is laid into. And the show now stays there for long.

**Look again** if the pieces of the show become more or fewer, if a star from far away is built (its stream is back much later, and may then have clumps for real), or if light gets to cool the gas.
