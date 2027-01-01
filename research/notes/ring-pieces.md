# What a piece of Saturn's ring looks like close up

29 December 2026 · Claude · `claude/ring-pieces`, from `claude/v0.5` 17a55571 · exploratory (Tier 2), no accuracy claim · follows [the ring patch](../../docs/RING-PATCH.md) and [Saturn's ring in better light](ring-light.md)

**Question.** The ice close up shows equal hard spheres that collide. Can they be drawn as lumps of dirty ice and still show the truth of the run: what touches on the screen touches in the run?

The simulation is not changed. Sections 1 to 3 were written and committed before anything was built. The bounds in section 3 do not move; misses are named in section 4.

How each number was got: **read** (in the source), **abstract**, **figure** (measured from the lines of a figure), **sum** (reckoned here).

## 1. What is known

### Sizes

| What | Number | Source |
|---|---|---|
| Sizes of free pieces | about 1 cm to 10 m; as many of radius a as a^-q with q = 2.7 (inner A ring), 3.0 (outer A), 3.1 (C) | Zebker et al. 1985, quoted in [Miller et al. 2023](https://arxiv.org/abs/2311.17344), read |
| Smallest | 4 to 66 mm at sharp edges; 15 mm and 9 mm on the two sides of the Encke gap; C ring 4 mm | Becker et al. 2016, Eckert et al. 2021, quoted there; [Harbison et al. 2013](https://arxiv.org/abs/1312.2927), read |
| Free dust | none to speak of. Grains below about 1 cm stay stuck to larger pieces: their adhesion is stronger than the gentle bumps | [Bodrova et al. 2012](https://doi.org/10.1016/j.icarus.2011.11.011), abstract |
| Grains on the surface | from 1 µm to 1 to 10 cm, index about 3, so the largest grains on a piece are as large as the smallest free pieces | [Morishima et al. 2012](https://arxiv.org/abs/1209.3799), abstract |

With q = 3 every range of sizes covers as much of the sky as the next: 1 to 10 cm as much as 1 to 10 m. The run has one size. So **the real ring has far more small stuff between its boulders than the run**, and it is grit and stones, not haze.

### Shape

Nobody has seen one. What there is:

- The A and B rings throw light as very rough bodies do. In one model of surfaces their mean slope is 64° and 70°, where moons of ice have 20 to 40°; the authors read it as **lumpy pieces** ([Poulet et al. 2002](https://zenodo.org/records/1229850), read). A later review says "grape-cluster" for the same reason (Miller et al. 2023, read).
- "Rough, irregular surfaces resembling frost more than solid ice", piles of rubble that form and come apart ([Charnoz et al. 2009](https://arxiv.org/abs/0912.3017), read).
- Boulders on comet 67P are solid and roundish ([Cambianica et al. 2019](https://www.aanda.org/articles/aa/full_html/2019/10/aa34775-18/aa34775-18.html), abstract).
- Looked at, as stand-ins: [the comet's cliffs](https://commons.wikimedia.org/wiki/File:Comet_67P_on_5_September_2014_-_OSIRIS_(15156592796).jpg) (ESA, CC BY-SA) and [a heap of dirty snow](https://commons.wikimedia.org/wiki/File:Dirty_snow_and_ice_03.jpg) (CC BY-SA). Both have flat broken faces next to crumbs of every size, soft hollows filled with fine stuff, and black shadows with sharp edges. Nothing of either picture is used.

### Colour and brightness

Light sent back at a small angle to the Sun, Cassini VIMS ([Hedman et al. 2013](https://arxiv.org/abs/1210.4727), its figure 2, figure), and what the eye would see of it in sunlight taken as white (sum, CIE 1931 to linear sRGB, brightness 1):

| | 400 nm | 450 | 550 | 650 | Red, green, blue |
|---|---|---|---|---|---|
| B ring | 0.21 | 0.27 | 0.36 | 0.39 | 1.11, 0.99, 0.74 |
| A ring | 0.16 | 0.21 | 0.26 | 0.27 | 1.07, 1.00, 0.78 |

So a pale cream, the same in both. No piece is blue. The default place of the mode, 99,000 km out, is the B ring, and so are nearly all it can be set to.

- All light a piece sends back, over what it gets, at 0.7 µm: B ring 0.45 to 0.75, A ring 0.4 (Ciarniello et al. 2019, in Miller et al. 2023, figure). **Without the shadows of its own roughness**, at 0.55 µm: B ring 0.9 to 1, A ring 0.8 (Cuzzi et al. 2018, there, figure). The stuff is nearly as white as snow, and a piece is darker because of its hollows.
- What colours it is mixed into the ice, less than one part in a hundred. No reason was found for pieces of different colours side by side.

### Light

- **By the angle between Sun and eye,** the light of one piece goes as `(180° - angle)^3.09` ([Salo and French 2010](https://arxiv.org/abs/1007.0349), after Dones et al. 1993, read). Over that at 6°: 30° 0.63, 60° 0.32, 90° 0.13, 120° 0.037. A smooth chalk ball has 0.88, 0.61, 0.32, 0.11 (sum). So real pieces show much more shadow.
- **Straight opposite the Sun** the ring brightens by another 25% in the B ring and 39% in the A ring, with a half width of 0.2° ([Déau et al. 2009](https://arxiv.org/abs/0902.0289), read). That is a spot 0.4° wide.
- **The Sun** is 0.056° wide at Saturn: shadows are sharp.
- **The planet** at 1.64 of its radii fills 21% of the half sky that faces it, or 37% weighed by slant (sum). A half-lit one that sends back half its light gives a face turned to it some 5 to 10% of full sunlight (sum).
- **Neighbours.** Pieces this white, side by side, light each other's shade. In a gap where half the view is lit neighbours this is up to a quarter of sunlight (sum: 0.5 x 0.5), mostly much less, since they are in shade too.

## 2. How it is to be drawn

1. Some two dozen shapes, made when the mode opens: broken faces, lobes, small lumps that cling, pits. Each piece takes one, turned its own way. A shape is one height for every direction from the middle.
2. The first hit of each pixel is found on that surface, with its true depth. Outlines, contacts and shadows follow from it. Fine grain is a repeating block of relief at several scales.
3. A piece casts its own shadow on itself, and an uneven one on others.
4. Light: a rough, dull surface with the colour of the B ring. No gloss, no glow through the edges. In the shade: the planet, and the neighbours one by one.
5. A piece too small to show its relief is a sphere with the mean light of the lumps. The light of all together, far away, has the same constants.
6. Not drawn: free grit between the pieces. It is real, but the run has none, so any place for it would be made up. See [the proposal for mixed sizes](../../docs/RING-SIZES.md).

## 3. What must hold

| | Bound | Why this much |
|---|---|---|
| **S1** Surface against the sphere of the run | everywhere between 0.76 and 1.16 radii, for every shape | More looks like it floats or sinks in; less looks like a ball |
| **S2** Pieces further apart in the run than 0.32 radii | never touch on the screen | twice 0.16 |
| **S3** Pairs that touch in the run | gap along the line between them at most 0.48 radii, half of them at most 0.12 | twice 0.24; the second is 5 pixels for a piece 80 wide |
| **S4** Area on the screen, mean over pieces and sides | that of the sphere within 3% | or the ring would cover more or less than in the run |
| **S5** Outline | distance from its middle varies by 5% (root mean square) or more, mean over pieces; a sphere has 0 | the bead |
| **C1** Colour of sunlit ice before the tone curve | red over green 1.11 ± 0.05, blue over green 0.75 ± 0.05 | the table above |
| **C2** Difference between pieces | blue over red at most 3%, brightness 10% (root mean square) | nothing measured supports more |
| **L1** Light of one free piece by angle, over 6° | at 30°, 60°, 90° within 25% of the law, at 120° within a factor of 1.6 | the law itself fits measurements about as well |
| **L2** Opposite the Sun | 25% more, half of it gone at 0.2° | |
| **L3** Shade | faces to the planet 3 to 10% of full sunlight; no pixel of a piece is pure black | |
| **F1** The same pieces small (3 pixels) and large (100) | same mean light within 10%, at four angles | no ring around the eye where the look changes |
| **F2** The tests of the far field | hold as they are | |
| **M1** Shimmer: how much the error against a picture of 16 times as many samples changes from one frame to the next, camera creeping | at most 1.15 times that of today's spheres, at five places | sharp shadows make more edges than smooth balls have |
| **T1** Card time at 2560x1440, 60,000 pieces, RTX 5060 Ti, five places | at most 1.0 ms more than before | set by the task |
| **T2** The pace of 60 pictures a second | holds at the default, 1 and 2 million as before | same |
| **P1** The run | same bits | |

Fragments of a hit measure about 2 : 1.4 : 1. S1 allows 1.5 : 1 at most, so pieces are rounder than broken rock. That is the price for contacts that are true.

## 4. What came out

29 December 2026, RTX 5060 Ti. The tests are in `crates/cosmos-viewer/src/patch_draw/tests/pieces.rs` and `creeping.rs`; the pictures come from `scripts/ring-pieces-sheet.py`.

| | Measured | |
|---|---|---|
| **S1** | every texel of all 24 shapes between 0.76 and 1.16 radii | holds |
| **S2** | 400 pairs 0.33 radii apart, 125 pixels to a radius: none touch | holds |
| **S3** | 400 touching pairs: largest gap 0.45 radii, half at most 0.04 | holds |
| **S4** | area 1.000 of the sphere's, 2,304 pieces | holds |
| **S5** | outline uneven by 7.6% | holds |
| **C1** | red 1.10, blue 0.76 over green | holds |
| **C2** | blue over red 2.6%, brightness 6.7% | holds |
| **L1** | large pieces 0.66, 0.33, 0.13, 0.040 at 30, 60, 90, 120°; the law 0.63, 0.32, 0.13, 0.037 | holds |
| **L2** | 25% more than at 2°, 15% at 0.2° | holds |
| **L3** | faces to the planet 3.2 to 4.3% of full sunlight, darkest pixel 0.17% | holds, at the low end |
| **F1** | 3 pixels against 100: 5% apart at most. From 2 to 30 pixels, at 30° and 80°: 9% | holds |
| **F2** | the tests of the far field pass with their limits unchanged | holds |
| **M1** | 0.84 (default), 1.00 (from above) and 0.81 (far) times the smooth spheres; **1.72 low over the ring, 1.44 near** | **missed at two of five places** |
| **T1** | +0.80, +0.58, +0.97, +0.36, +0.06 ms | holds, with nothing to spare near |
| **T2** | 60 pictures a second at all three numbers. **With 2 million, time runs at 0.88 and 0.90 of its speed** at 2560x1440 while recording; before at 1.00, twice. 60,000 and 1 million stay at 1.00 | **missed at 2 million** |
| **P1** | no file of the simulation changed. The run was not compared bit by bit | by construction |

**M1.** Outlines and specks at the edge of day and night were the worst of it, and were made calmer: 2.06 and 1.93 at first. What is left is the relief itself, which a smooth ball does not have. In those two places the flicker is still under half of what the default view has. The test keeps it from getting worse. The cure would be to mix in the last picture, which this renderer does not do.

**T2.** With 2 million a step takes about 9 ms, and with the dearer picture and the recording it no longer fits into every frame. A window without recording was not timed.

**A test changed with the picture.** `spheres_touch_on_screen_when_they_touch` asked for discs within 2% and gaps within 1.5 pixels. Lumps cannot do that. It is now `pieces_touch_on_screen_when_they_touch`, with the limits of S2 and S3.

**Chosen by eye or reckoned, not measured:** the shapes, how rough the frost is, the light from neighbours (a third less than first reckoned, since the shade looked flat), and the strength of the sunlight in the picture.

**Still not right.** Low against the Sun the ice is dim, flat and olive: little light comes that way, and what does has met yellowish ice twice. Pieces of one size still look like a heap sorted by hand ([proposal](../../docs/RING-SIZES.md)). From very near, a few wide, smooth faces look like plaster.

**2 million, tried again on 29 December after joining:** in the simpler grade above 1.5 million pieces time ran at 0.91 of its speed, against 0.88 to 0.90 in the fine one, with no other work on the PC when it ended. That is not worth the shadows it costs, so the fine grade stays and the bound stays missed. 1 million: 1.00.
