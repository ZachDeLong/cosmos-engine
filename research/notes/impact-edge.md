# Where ground that is whole goes over into ground that has melted

Tier 2, 29 December 2026, `claude/impact-edge` from 0a21182f. After [how a world looks that breaks](broken-look.md). A review of the film of 0.5 says: a dark round outline beside the Moon at the touch; an abrupt, cut-out edge of the dug-out region ("the biggest remaining visual giveaway is the transition between intact geometry and destroyed geometry"); melt that lights too little; a glowing shell.

## What is known

- **Light of hot rock.** What one sees of hot rock and its vapour is near 2,300 K ([Sleep, Zahnle and Neuhoff 2001](https://pmc.ncbi.nlm.nih.gov/articles/PMC31109/)): 1.6 million W from each square metre, some 90 times as bright as a sunlit cloud (own sum, broken-look.md).
- **What that does to ground beside it.** 0.25 to 1 million J on a square metre set trees, grass and clothes on fire ([Collins, Melosh and Marcus 2005](https://articles.adsabs.harvard.edu/pdf/2005M%26PS...40..817C), table 1, read). That is less than a second under a sky full of it, a minute where it fills a hundredth of the sky. A cloud with 0.1 to 0.3 kg of drops over each square metre takes 0.25 to 0.8 million J to boil away (own sum, 2.5 million J a kilogram): seconds to minutes as well. So nothing beside the melt can still be a white cloud over green land. The same light heats bare rock until it gives off what it gets: T = 2,300 K x (share of the sky that glows)^(1/4), so 1,900 K at a half, 1,300 K at a tenth, dark below a thirtieth. **The glow of the ground must fade outwards by itself.**
- **How far that reaches.** Glowing debris `h` radii up is seen from the ground as far away as acos(1/(1+h)): 11 degrees for 0.02 radii, 25 for 0.1, 40 for 0.3.
- **Crust and cracks.** On a lava lake thin dark plates lie on melt, with bright cracks between them that join into open melt near the source; steam and smoke over it take its colour from below ([Kilauea at dusk](https://commons.wikimedia.org/wiki/File:October_10,_2021_%E2%80%94_K%C4%ABlauea,_Halema%CA%BBuma%CA%BBu_lava_lake_at_dusk_(96987).jpg), [Kupaianaha](https://commons.wikimedia.org/wiki/File:Lava_Lake_Kupaianaha.jpg), [glow on the plume](https://www.usgs.gov/media/images/early-morning-glow-overlook-vent-halemaumau-kilauea), the last read as text only). The border of melt is never one line.
- **Where it melts.** For hits as large as this the melt lies where the hit was and downrange of it, and its depth falls off outwards ([Citron and Stewart 2022](https://arxiv.org/abs/2201.09349), figure 5, text read).

## What it was, one by one

Kept moments of the run were drawn again with one layer at a time (`how_long_pictures_of_moons_take` with `COSMOS_KEEP`).

| Seen | Cause |
|---|---|
| the cut-out border | not the pieces: drawn alone, their border is soft. Over them lie the painted clouds of rock, and they follow the map in `fell.rs`. That map adds up all hot pieces over a place, five and more deep, before it is smoothed, so its slope is five times too steep and its border lies a third farther out than what is hot |
| dark outline beside the Moon | the Moon as one body is shaded like a wall: black at its edge. The globe before it is shaded as dust is, bright up to the edge |
| several thin arcs | in the Moon's outline hot debris before it was given the Moon's own depth; near its edge that changes fast from pixel to pixel, and the painted grain of the melt was drawn out into arcs |
| lines like those of a map with heights, round the Moon from 0.1 hours on | a pixel with pieces of both worlds has the mean of two places that are kept nine units apart; the noise was asked all along the way between them |
| brown stripes beside the Moon in the open sea | the same mixture moves the Earth's map |
| clean circle across melt and debris | the globe's air is still drawn where its ground has gone; and from 0.05 hours on the outer twentieth of the ground had one flat blue-grey colour, all at once: that is the glass shell |
| upright bars in the melt | the noise is made of boxes that all lie the same way. Where the ball touches their sides one sees them |
| Moon like a grey disc in a fire | light of the melt was counted as from one lamp in the middle of all that glows, and shown in proportion, while the glow itself is shown to the power of 0.6 (`molten::hot`): light thrown back came out five to ten times too dim beside it |

## What has to hold

Written and committed after the causes were found and measured on the pictures as they were, before anything was changed. `scripts/impact-edge.py` on kept moments, 100,000 pieces, 45 degrees, five radii away.

| # | What | Was | Bound |
|---|---|---|---|
| 1 | A dark line round the Moon at 0.03 and 0.05 hours, median over all directions | 49.9 and 26.3 of 255 | under 10 |
| 2 | From glowing to not glowing across the border, median, at 0.12 and 0.18 hours | 30 and 45 km | over 400 km |
| 3 | The Moon's outer part at 0.05 hours, red over blue | 1.07 | over 1.3 |
| 3b | Light of the melt on the Moon and on the ground as the map has it, against a sum over all cells in 64 bits | - | 5% |
| 4 | Bright line at the old edge of the Earth, on the side that was hit, at 0.12 and 0.18 hours | 70.9 and 33.1 | under 15 |
| 4b | Contrast along the rim of the ground, at 0.05 hours over 0.03 | 0.16 | over 0.7 |
| 5 | Slopes of the noise of the melt along the boxes' axes, over chance, where the ball touches their sides | measured by the test (1.29, see below) | under 1.15 |
| 6 | 2560 x 1440 on the RTX 5060 Ti, the same moments | 5.5 to 6.8 ms | at most 0.5 ms more in each |
| 7 | No picture stands out from its neighbours: direct hit as before, and the 45 degrees from the touch to 0.3 hours | holds | holds |
| 8 | Dione on Rhea | - | the same picture, to the last bit |
| 9 | The aftermath at 1.2 and 2 hours: brightness of the disc, share that glows | 104 and 58; 52 and 54% | within 15%; within 10 points |
| 10 | The game's own run at 60 pictures a second | 99 of 100 under 15.0 ms | under 16.7 ms |

## What was changed

- **The clouds of rock** follow a map in which five hot pieces over each other hide no more than one. In the first minutes one sees the debris itself; the clouds close over it from 0.03 to 0.2 hours, thick here and thin there, and get dark at the edge only from 0.15 hours on. Where the hit has taken the ground away none are drawn, nor on the limb.
- **Each pixel belongs to one world.** The Moon is shaded as its globe is (the law for dust), has earthlight at night, and is dark broken rock inside.
- **The air goes** where the sky over the ground glows or debris flies. The rim of the ground is its map, not one colour.
- **Light.** For each of 48 x 48 places on the Earth: how much of the sky glows and from where; for each on the Moon, until 0.1 hours: the sum over what glows on the Earth. That light is thrown back by ground, clouds and steam and shown to the same power as the glow. It heats the ground, which glows at 2,300 K x share^(1/4) and gives light on. It follows the run with eleven seconds of delay: without that the light came in the steps of the run, and the test of the direct hit found it.
- **What stands beside the melt:** clouds go and land chars after the doses above, but in minutes; cracks with melt in them. Islands of crust as plates were tried and thrown away, they looked cut out.
- **The noise of the melt** is turned from octave to octave.

**From the run:** where it is hot, how hot, what flies, and so the light. **Drawn:** the ragged edge below some 200 km, folds, cracks, steam and dust, how fast clouds close and go (slowed down), and the air. "What is real here?" says so, new for two worlds of rock that break.

## What came out

Kept moments of one run, 100,000 pieces, last shader (`scripts/impact-edge.py f7`).

| # | Was | Is | Bound | |
|---|---|---|---|---|
| 1 | 49.9 and 26.3 | 19.6 and 21.0 | under 10 | **missed.** What is left is the Moon's own night side, a crescent three pixels wide |
| 2 | 30 and 45 km | 1,648 and 1,322 km | over 400 | holds |
| 3 | 1.07 | 1.06 | over 1.3 | **missed.** In this view the melt is behind the Moon and lights the side one does not see. In the direct hit, seen from beside, its edge is orange |
| 3b | - | at most 3.8% on the Moon | 5% | holds for the Moon; **not checked for the ground**, whose light is an estimate with a kernel |
| 4 | 70.9 and 33.1 | 37.7 and 17.1 | under 15 | **missed.** The ring is gone in the pictures; the measure takes sparks for it, as far as one can see |
| 4b | 0.16 | 1.01 | over 0.7 | holds |
| 5 | 1.29 | 1.00 | under 1.15 | holds, by a changed measure (below) |
| 6 | 5.6 to 6.8 ms | 6.0 to 7.0 | at most 0.5 more in each | holds, table below |
| 7 | direct 1.12 at most, none odd | direct 0.99, graze 3.99, none odd | none odd | holds |
| 8 | - | not the same to the last bit | the same | **cannot be shown:** two runs of the old program differ as much from each other (0.10 h: 40,406 pixels by more than 3; old against new 34,627). Its own tests hold |
| 9 | 104 and 58; 52 and 54% | 101 and 52; 54 and 52% | within 15%; 10 points | holds |
| 10 | 24.0 ms for 99 of 100 (this evening), 15.0 (27 December) | 15.2 ms | under 16.7 | holds on the last build; two earlier ones had 16.7 and 21.8 while the PC was busy |

**Times**, 2560 x 1440, RTX 5060 Ti, before and after in turns, in ms (after: the build before the last one, which changed one factor; five radii was timed again with the last and is the same):

| View | Before | After |
|---|---|---|
| five radii, 0.02 to 2 hours | 5.6 5.7 5.9 5.9 5.8 6.0 6.6 6.6 6.8 5.9 | 6.0 6.2 6.2 6.2 6.1 6.3 7.0 7.0 6.8 6.0 |
| direct hit, 0.03 0.08 0.2 | 5.6 6.3 6.7 | 6.1 6.5 6.8 |
| night side, 0.05 0.12 0.3 | 5.5 5.7 6.0 | 5.7 5.7 6.1 |
| near, 1.9 radii | 13.7 14.0 15.0 | 14.1 14.5 15.4 |
| far, 18 radii | 2.8 2.9 3.0 | 3.1 2.9 3.3 |
| Dione on Rhea | 2.0 2.0 2.3 | 2.1 2.0 2.4 |

The graphics built into the Ryzen need 194, 250, 290 and 316 ms for 0.03, 0.12, 0.3 and 1.2 hours at that size before; 201, 270, 306 and 316 after. They were far too slow for this before as well.

**Found on the way, and mended:** the light on the ground jumped with the steps of the run (`nothing_jumps_in_a_direct_hit` failed on it); on the night side that light ended in a hard line; what glowing debris hides was worked out all the same, 2 ms in near views.

**A measure was changed after the bounds were written.** Row 5 was first meant as slopes along the boxes over chance; three forms of that did not tell the old noise from the new one (1.12 against 0.90 to 1.09). The test now asks how uneven the noise is from line to line along the boxes, over the same askew. The old noise has 1.29 by it, and the bound is the one that was written.

**Limits.** The light on the ground is a sum with a kernel, not the exact view of each cell; only the light on the Moon was checked against an exact sum. Hot ground behind a hill is not hidden. One run each, 100,000 pieces, one card.
