# How moons of ice look when they break

Tier 2, 28 December 2026 · Claude · `claude/v0.5` · a design; **steps 1 to 6 are built, see [What came out](#7-what-came-out)**. Stage 5 of [strength.md](strength.md), after [broken-look.md](broken-look.md), which is about rock.

**In short.** At the speeds of the game broken ice is white, thick and lit by the Sun alone. Nothing glows at 3 km/s and 45 degrees. All the orange in today's pictures is painted, by rules made for our Moon and the Earth. And most lengths in the lighting are fixed in Earth radii, so on a moon the shadows are nearly gone.

How each number was got: **read** (in the source itself, mostly only the parts that count here), **abstract** (abstract, summary or search result only), **run** (from our saved runs), **sum** (reckoned here).

## 1. What is wrong today

Rhea and Dione, 45 degrees, 3 km/s, 100,000 pieces, `target/handover/moons-45-3-100000-solid-*.png`. Shares are of the pixels that show something, without the menus. "Orange" is a pixel whose red is over 1.35 times its blue and over 70 of 255.

| Hours | Seen | Orange | Where in the code |
|---|---|---|---|
| 0.03 | The large moon is suddenly darker: the brightest tenth of the pixels goes from 181 to 130 of 255, less than half the light. The other is speckled like felt | 0.7% | not found; the wrong shadow lengths below are the first suspect |
| 0.15 | The torn moon glows orange | **9.2%** | `over_fs`: whatever of the smaller world is drawn apart gets 1,280 to 2,180 K, whatever its pieces say. Made for our Moon at 14.9 km/s |
| 0.40 | White clouds and orange ovals on the large moon | 4.7% | `suffers` (steam of boiling seas) and `strikes` (glowing craters), made for the Earth |
| 1.0 | Glowing cracks, thin black slits, hay | 2.5% | `fissures`; the strokes of `spray_vs` |
| 2 | Hay and brown fog; soft dark balls | 0.2% | fog of any material has the colour of rock dust, `(0.25, 0.215, 0.19)` in `haze_fs` |
| 4 | A small orange star | 0.8% | `molten::clouds` at 2,300 K around what is left of the second moon |

**Why it looks flat and cheap,** apart from the orange:

- **Lengths in Earth radii.** Rhea is 0.12 of one. `sunlit_once` lets a shadow begin 0.05 to 0.12 behind what casts it: 320 to 760 km, up to the whole radius of Rhea. `sunlit` is called 0.05 off the ground with a softness of 0.04. So debris hardly shades itself, or the moon.
- **Strokes** have a length of up to 0.03 Earth radii, 190 km, ten pieces long. For the Earth that is a trail, here it is hay. They also bend as around a body as dense as the Earth (`gm = wide³` in `falls`), four times too much for ice and rock.
- **Fog is lit as rock dust:** dark, brown, with black shadows. Ice sends nearly all light on.
- **Ice that has melted gets a dark blue-grey slag** (`slag`, from 290 K). Water that freezes in a vacuum is full of bubbles, and white.
- **Loose ice is too blue:** its colour has red over blue of 0.84. Fresh ice in space has 0.97.

**One more, found in the code and not seen in a picture:** `burnt.rs` counts how long clouds of *rock* glow from the energy of the fall. For Rhea and Dione that gives some 125 days as a glowing ball after the pieces are gone. It has to go too.

## 2. What is known

### How bright, and what colour

| What | Number | Source |
|---|---|---|
| Ground seen straight on, at 0.55 µm, without the peak at full moon | Enceladus 0.89, Tethys 0.74, Dione 0.65, Mimas 0.63, Rhea 0.60 | [Filacchione et al. 2022](https://arxiv.org/abs/2111.15541), read |
| Full-moon brightness (geometric albedo) | 1.38, 1.23, 1.00, 0.96, 0.95 | Verbiscer et al. 2007, quoted there |
| Dione's bright and dark side | 0.71 and 0.44; its ice cliffs show as a bright net in the dark | same |
| Freshest ice against old ground, at angles of 30 to 90 degrees between Sun and eye | Enceladus is 1.6 times as bright as Rhea, 1.5 to 1.6 times Dione | sum, from their tables |
| Colour, red (651 nm) over blue (453 nm) | Enceladus 0.97, Rhea 1.01, Dione 1.01. So white, not blue | sum, same tables |
| Young ray craters | Inktomi on Rhea is bright and the richest in ice there; its rays hardly differ in colour | [Schenk et al. 2011](https://www.astro.umd.edu/~dphamil/research/reprints/SchHamJoh11.pdf), read |
| Clean snow | 0.99 at 400 nm, 0.96 at 700. Blue shows only after metres of clear ice | [Warren 2019](https://pmc.ncbi.nlm.nih.gov/articles/PMC6501920), read |
| A little dirt | dust of 1 to 2 millionths by weight takes 1% off new snow and 5% off old | [Warren 1984](https://resolve.cambridge.org/core/journals/annals-of-glaciology/article/impurities-in-snow-effects-on-albedo-and-snowmelt-review/1FED9A7FFBF55FC4469E64039E7098A0), abstract |
| Dark rock | comet Tempel 1: 0.04. Single grains of DART's dust: 0.10 to 0.13 | [Feldman et al. 2007](https://arxiv.org/abs/astro-ph/0608487), abstract; [Kim et al. 2026](https://arxiv.org/abs/2611.18984), read |

**Mixing is not averaging** (sum: thick cloud, light thrown on many times, rock grains that keep 65% of what they catch). If rock is this share of all surface in the cloud, the cloud has this brightness:

| 0 | 0.1% | 1% | 2% | 5% | 10% | 50% |
|---|---|---|---|---|---|---|
| 0.97 | 0.87 | 0.64 | 0.54 | 0.39 | 0.27 | 0.09 |

One percent of rock makes fresh ice as grey as Rhea. The first column agrees with Warren's snow.

### What a hit does to ice

Two like blocks of ice at 100 K, our own tables, then let go (sum; `law.rs` in Python). Only the seam of a head-on hit gets this much.

| Speed, km/s | Pressure | In the shock | Let go: molten | Steam, at 1 bar / at 700 Pa |
|---|---|---|---|---|
| 1 | 0.8 GPa | 155 K | 0 | 0 |
| 2 | 2.3 GPa | 305 K | 0 | 0 |
| 2.5 | 3.6 GPa | 417 K | half | 0 |
| 3 | 5.1 GPa | 517 K | all | 0 / 0.7% |
| 4 | 8.6 GPa | 609 K | the rest | 1.5% / 15% |
| 5 | 12.6 GPa | 880 K | the rest | 19% / 27% |
| 6 | 17.2 GPa | 1,205 K | the rest | 35% / 37% |

Measured: ice of 100 K begins to melt at 1.6 ± 0.3 GPa and is all molten at 4.1 ± 0.3 ([Stewart and Ahrens 2005](https://resolver.caltech.edu/CaltechAUTHORS:20141022-103932604), abstract). Ours begins a little late. The main paper on whole craters in ice, [Kraus et al. 2011](https://doi.org/10.1016/j.icarus.2011.05.016), could not be read. Rock let go after 3 km/s has 470 K, after 6 km/s 1,175 K.

**In our own runs** (saved states of [strength.md](strength.md), stage 3, 3 km/s, 9 hours after the touch, with friction):

| Angle | Hottest ice | Hottest rock | Rock over 1,300 K | Loose, of all ice | Loose, of all rock | Of the loose ice, molten at least in part |
|---|---|---|---|---|---|---|
| 45° | 483 K | **1,164 K** | **none** | 20% | 0 | 42% |
| 35° | 494 K | 1,326 K | one piece | 40% | 0 | 48% |
| 25° | 607 K | 2,166 K | 1.6% | 53% | 0.5% | 56% |
| 15° | 558 K | 2,175 K | 6.7% | 67% | 6% | 60% |

As a liquid at 15 degrees the hottest rock has 966 K. So the heat of steep hits comes from friction between pieces, and how far to trust it is open. In no case has any rock boiled. The game's moons hold a little more ice than these.

### Does anything glow?

Ice does not. Matter outshines sunlit fresh ice from this heat on (sum, light as the eye weighs it):

| At | Sunlit fresh ice | As bright as it | 1% of it |
|---|---|---|---|
| Saturn | 370 cd/m² | 1,260 K | 1,015 K |
| Jupiter | 1,250 | 1,350 K | 1,070 K |
| Neptune | 37 | 1,125 K | 920 K |
| Earth | 33,900 | 1,650 K | 1,255 K |

- So at 45 degrees and 3 km/s: **nothing**, and no share of a percent either, for the warmest rock lies inside.
- At 15 degrees 456 loose pieces of rock are over 1,300 K, at 25 degrees 43; the run does not let them cool by their light. A drop of 1 cm cools from 2,000 to 1,000 K in a minute, one of 10 cm in ten; a pool has a crust after ten minutes (our own sums, in the vault's note on colliding moons). It is a matter of minutes, not hours.
- Flashes from ice are seen in the laboratory at 4.5 to 5 km/s ([Tandy et al. 2020](https://repository.londonmet.ac.uk/6112/1/MAPS2020Accepted.pdf), read in parts), from balls of aluminium of 3 mm. Our sum gives 880 K at the seam at 5 km/s: too dark beside sunlit ice.
- **Contrast:** comet Shoemaker-Levy 9 hit Jupiter at 60 km/s, in air. It glowed at thousands of kelvin and left dark brown dust with grains of 0.1 to 0.3 µm ([West 1995](https://www.cambridge.org/core/journals/international-astronomical-union-colloquium/article/particles-in-jupiters-atmosphere-from-the-impacts-of-comet-pshoemakerlevy-9/4CE7C68C19B08923CE631C766E4E30B1), abstract). None of that applies here.

### Water in a vacuum

- Water at 0 °C boils and freezes at once. Some 13% leaves as vapour, 87% stays as ice; from 100 °C it is some 22% (sum, down to 200 K). Of vapour that begins at 0 °C about 30% freezes out again as it thins and cools to 180 K (sum, if it keeps up).
- **Grain sizes.** Enceladus' plume: median radius 3.1 ± 0.5 µm ([Ingersoll and Ewald 2011](https://authors.library.caltech.edu/28691), abstract). A model of vapour that freezes in its vents: a fraction of a micron to a few ([Brilliantov et al. 2007](https://meetings.copernicus.org/www.cosis.net/abstracts/EPSC2007/00352/EPSC2007-J-00352.pdf), read). Ice dug out of Tempel 1: 1 ± 1 µm, clean ([Sunshine et al. 2007](https://ui.adsabs.harvard.edu/abs/2007Icar..190..284S/abstract), abstract). **For a cloud as large as a moon nothing was found.** It cools more slowly, so its grains should be larger.
- **Against the Sun.** Such grains throw light forward. The plume cannot be seen below some 130 degrees between Sun and eye (Porco et al. 2006, quoted in a search result) and is bright at 159 to 174 (pictures below).
- Vapour itself cannot be seen. It has no edge and no billows, for there is no air.

### How thick is the cloud?

The sizes of broken ice follow a power law: the number of pieces heavier than m goes as m to the −0.9 to −1.8 ([Lange and Ahrens 1981](https://authors.library.caltech.edu/54818), abstract). How much light a kilogram stops (sum):

| From, to | m²/kg | One of our pieces of ice (2.5e16 kg) hides all behind it until it is this wide |
|---|---|---|
| 0.1 mm to 10 km, the usual law for collisions | 0.0008 | 2,500 km radius |
| 1 µm to 10 km, the same law | 0.008 | 8,000 km |
| 1 µm to 10 km, a little steeper, as −0.9 | 0.35 | 53,000 km |
| only frozen fog of 3 µm | 540 | |

After 9 hours the loose pieces lie some 600 km apart (run). Even with the smallest number the cloud is 56 times thicker there than what lets a third of the light through. **So for as long as the pieces are shown, thrown out ice is a white body with a lit and a dark side. It is a veil only at its outermost edge.**

Seen in nature: the curtain of Deep Impact was still thick after 13 minutes ([mission page](https://deepimpact.astro.umd.edu/results/excavating.html), read) and threw a shadow on the comet ([Kolokolova et al. 2016](https://arxiv.org/abs/1604.01069), abstract). DART's cloud was a cone of 140 ± 4 degrees with 18 main filaments and single boulders, thick near the asteroid, with a shadow on it ([Dotto et al. 2024](https://pmc.ncbi.nlm.nih.gov/articles/PMC10954540/), read).

### Broken cold ground

- Blocks of 10 to 100 m lie around Enceladus' cracks, over 100,000 of them ([Martens et al. 2015](https://authors.library.caltech.edu/53171), abstract). At 9 radii from Rhea a pixel is over 2 km wide. **One does not see blocks. One sees bright broken slopes with hard shadows.**
- What falls back buries the old ground: if only 5% of the loose ice of the 45 degree run came down on Rhea, it would lie 2.7 km thick (sum). A few millimetres are enough to hide the old map.

## 3. The design

**One rule:** a pixel shows what its pieces are, how hot they are and how much light their matter stops. If nothing in the run is hot, nothing is orange.

What a piece has already: place, speed, room around it, density and heat; from the table temperature, share of melt and of vapour; its material; whether it is loose, and for how long.

| # | What | From | How |
|---|---|---|---|
| A | **No rock world on ice** | the material on top | `veil`, `suffers`, `strikes`, `fissures`, the halo, the false heat of the torn moon and `burnt.rs` are off if the larger world has ice on top |
| B | **True lengths** | the larger world's radius | every length of shadow, stroke and pattern in units of that radius. Without ice on top the factor stays 1, so the Earth keeps its picture. The edge of a shadow by the Sun's true width: 0.056 degrees at Saturn, not half a degree. A trail bends by the true mass |
| C | **Fog of ice and of rock** | mass, material, melt, vapour | each cell of the box adds up how much light its ice stops and how much its rock. The two mix by that share *before* the light is reckoned (table above), not as two colours |
| D | **Light that goes on through ice** | C | one part comes straight, thrown forward (g of about 0.7; to be fitted to the plume pictures); the rest wanders: through a depth τ comes 1 / (1 + 0.11 τ), so 47% at τ = 10 and 8% at 100, where rock dust would be black. Shaded sides of ice are then soft grey |
| E | **How much fog a piece gives** | melt, vapour, temperature | never molten: 0.001 m²/kg. What was molten: the share that leaves as vapour by its entropy, 30% of it frozen to grains of 3 µm; the rest is frozen spray of 1 mm |
| F | **Fragments, not drops** | mass of the piece | a loose piece that never melted is drawn as its eight largest fragments, by the power law: the largest about half a piece wide (10 km), the next 0.76, 0.64, 0.57 of it. Angular, lit on one side, no strokes. What was molten has none |
| G | **Ground** | melt, how far it moved | old map, until moved. Then fresh ice, 0.89, and its shape from the pieces themselves; nothing painted on it. What has melted is white as well, a little smoother. Rock of the core 0.13, as now |
| H | **Snow** | pieces that came down, by direction | the small map of `fell.rs` adds up how much ice fell on each place: covered = 1 − exp(−mass on a square metre / 3 kg). The globe that follows gets the same map, and no craters where it is covered |
| I | **Glow** | temperature of rock, at the surface only | the light of a hot body against the sunlight *at that place*, so it is seen from about 1,000 K in the dark and 1,260 K beside sunlit ice at Saturn. Loose hot rock cools within minutes |
| J | **Light of the neighbours** | what is lit | sunlit ice lights what faces it. Saturn gives at most 0.7% of sunlight at Rhea and 1.3% at Dione |

**What one would then see at 45 degrees:** two grey-white moons that touch without a flash. A bright white sheet leaves the seam, with a hard lit edge and a soft grey back, and its shadow runs over both moons. Where they are torn the ground is whiter than the old. The sheet opens into a curtain with streaks that point away from the hit, and small white fragments in it. Hours later two white moons are left with new faces. At 15 degrees the cloud is greyer, about 0.5, for 2% of its surface is rock, with dark threads and for some minutes some dull red.

**Left as it is:** the streaks inside the fog, which come from rays of noise. Real clouds have them, but where each one lies is made up.

### What it costs

Nothing here was measured. The card is in use, and there are no times for the single passes yet. The run in the game (`target/strength/s4-game-45,3,100000,solid.txt`) had half of its pictures under 13.2 ms and 99 of 100 under **21.2 ms, over the 16.7 that are allowed**. So the look has to become cheaper, not dearer.

| Change | Cost, guessed |
|---|---|
| A: the painted Earth is not reckoned | saves much of `over_fs` |
| F: 8 fragments in place of 40 drops with strokes; some 15,000 loose pieces | 600,000 squares become 120,000 |
| C: ice takes the place of the vapour in the box, which `haze_fs` never reads | none, no more memory |
| D | some sums for a cell and a step: under 0.1 ms |
| H, I | 48 × 48 numbers; a few sums |
| J | one more pass over a coarse copy of the box: 0.1 to 0.2 ms |

The box has 160 cells to a side, some 60 km each at 9 radii, or about 25 pixels at 2560 × 1440. Sheets are thinner. So loose cold ice stays a surface for longer than rock does, and only then becomes fog. How long is chosen by eye.

## 4. What has to hold

Fixed before anything is built. 45 degrees, 3 km/s, 100,000 pieces, if nothing else is said.

| # | What | Bound | Today | Why this number |
|---|---|---|---|---|
| 1 | Orange pixels, all seven pictures, without words | under 0.02% | 0.2 to 9.2% | the picture before the hit has 0.01% |
| 2 | At 15 degrees: each glowing place has rock of over 1,000 K at the surface within two pieces | all | | else it is painted |
| 3 | Fresh ice against Rhea's old ground, same light | 1.3 to 1.8 times | not measured | Enceladus against Rhea: 1.5 to 1.65 |
| 4 | Fresh ice against rock of the core, same light | 4 to 10 times | | 0.89 over 0.13 is 7; the core's rock is not known |
| 5 | Red over blue, linear, of ground and fog of ice | 0.95 to 1.03 | 0.84 loose ice, 1.32 fog | Enceladus 0.97, Rhea 1.01 |
| 6 | A thick cloud of ice, and with 1% and 10% rock | 0.94 to 0.99; 0.55 to 0.75; 0.2 to 0.35 | | the table of mixing; Warren's snow |
| 7 | Ground in the other moon's shadow, against the same in the Sun | under 5%; edge no wider than 3 pixels at 9 radii | | Sun and Saturn's light allow no more |
| 8 | A star behind fog with τ over 5 | not seen | | thick is thick |
| 9 | Thin fog (τ = 0.3) 20 degrees beside the Sun against 90 degrees | over 10 times | 2.2 | the plume is seen only against the Sun |
| 10 | Brightest tenth of the pixels, from just before the hit to 2 minutes after | falls by at most 10% | **58%** | nothing happens to most of the ground |
| 11 | Pure white (all three over 250) | under 0.5% | 0 | shape is lost there |
| 12 | The picture alone, 2560 × 1440, RTX 5060 Ti | 3.0 ms in 99 of 100 | not known | the budget |
| 13 | The whole frame | 99 of 100 under 16.7 ms | 21.2 | point 12 of strength.md; the gas has a part in it |
| 14 | Our Moon at the Earth, drawn from one saved state | no pixel changes | | those films are done |
| 15 | Two pictures in a row | as `nothing_jumps_in_a_direct_hit` | | |

Close, for 3 to 6 and 9: outside by up to a tenth of the bound. Points 3 to 6, 8 and 9 are best tested on balls and slabs with known contents.

**Pictures to lay beside ours.** For the eye, not for passing on.

| Ours | Beside | Look for |
|---|---|---|
| Fresh against old ground | Rhea's young crater: [PIA08148](https://science.nasa.gov/photojournal/revisiting-the-splat) (27 degrees), [PIA06648](https://science.nasa.gov/photojournal/great-white-splat) (70) | brighter, not bluer |
| Broken slopes | Dione's cliffs: [PIA06162](https://www.jpl.nasa.gov/images/pia06162-diones-surprise/), [PIA18327](https://www.jpl.nasa.gov/images/pia18327-chasms-on-dione/) | hard shadows, thin bright faces |
| The cloud in its first minutes | [Tempel 1 after 13 s](https://www.esa.int/ESA_Multimedia/Images/2005/07/Ejecta_plume_from_Tempel_1_13_seconds_after_impact); Dimorphos, the figures of [Dotto et al.](https://pmc.ncbi.nlm.nih.gov/articles/PMC10954540/) | thick, streaked, with a shadow; clumps |
| Against the Sun | Enceladus: [PIA12713](https://www.jpl.nasa.gov/images/pia12713-high-phase-plumes/) (159 degrees), [PIA12733](https://pds-rings.seti.org/press_releases/pages/PIA12xxx/PIA12733.html) (174) | how the fog lights up at the edge |
| What is left | Helene: [PIA12773](https://www.jpl.nasa.gov/images/pia12773-high-res-helene/) | smooth, buried ground |
| All of it | [the Durham film at 3 km/s](https://icc.dur.ac.uk/giant_impacts/icy_moons_3kms.mp4) (Kegerreis and Teodoro; a computed one) | sheets and folds. Its colours are chosen |

## 5. Known not to be right

- **Sizes of fragments and grains.** Nobody has measured them for moons. As the cloud is thick either way, the number decides its outer edge, not its middle.
- **Sheets.** A piece is 18 km in radius. Folds and threads finer than that are not in the run.
- **Gaps.** The run has empty space between loose pieces where really there would be small stuff.
- **Steam does not spread as it should.** A piece keeps its vapour; really that would leave it and run ahead of all else.
- **The core.** How dark its rock is nobody knows. Tempel 1 has 0.04, we take 0.13.
- **Heat of friction** in steep hits is ours alone, no paper checks it. If it is too high, so is the red at 15 to 25 degrees.
- **Porous ground.** The real surface is loose and would melt sooner. Ours is solid.
- **The table's vapour of water** is off by up to 0.06 ([true-rock.md](true-rock.md)), more than the steam there is at 3 km/s.
- **Titan, Triton, Europa, Ganymede and Callisto** have air, a sea or darker crusts. This note is about small, cold, airless moons. A hit above some 8 km/s, where rock boils, needs both looks at once: not designed.

## 6. In which order

Each step ends with the seven pictures and the bounds it touches.

1. **Measure** the passes, and save one state of the run at 0.15, 0.4, 1 and 4 hours, so that all later pictures show the same moment. *Bounds 12 to 14.*
2. **A:** the painted Earth off. The most for the least. *1, 14.*
3. **B:** true lengths; then find why the moon goes dark at the touch. This brings the shadows back. *7, 10, 14.*
4. **C, D, E:** white fog with the light going through it. *5, 6, 8, 9.* After this it should look like ice.
5. **F, G:** fragments in place of hay; fresh ground. *3, 4, 11.*
6. **I:** glow by temperature and place, tried at 15 degrees. *2.*
7. **H:** snow, and the globe afterwards. Until then what is left gets a plain white globe, not a burnt one.
8. **J,** if there is time left in the frame.

**Stop and think again** if after step 4 the cloud looks like cotton wool. Then the shape of the sheets is what is missing, and the way there is more pieces near the seam, not more paint.

**For Zach to decide:**
- How dark the core's rock is: 0.13 as now, or near black (0.05) like a comet. It decides how strongly steep hits stand out.
- Whether a cloud this thick may hide the two moons for a while, as it really would.
- Whether the moons that are left stay white for good. Really they would, for millions of years.

## 7. What came out

29 December 2026, RTX 5060 Ti, 2560 × 1440, 9 radii from Rhea, 100,000 pieces, 45 degrees and 3 km/s if nothing else is said. Steps 1 to 6 and the least of step 7 are built. J is not: there was no time left in the frame for it.

Milliseconds of the card for the picture alone, each drawn from one saved state of the run:

| Hours after the touch | -0.1 | 0.03 | 0.08 | 0.15 | 0.4 | 1 | 2 | 4 |
|---|---|---|---|---|---|---|---|---|
| Before | 3.9 | 4.8 | 4.7 | 5.4 | 6.7 | 9.1 | 5.5 | 3.4 |
| Now | 1.8 | 1.7 | 1.7 | 2.1 | 2.6 | 3.1 | 2.2 | 2.2 |
| 15 degrees, before | | | | 6.7 | 10.2 | 9.7 | | 4.1 |
| 15 degrees, now | | | | 2.6 | 3.7 | 3.7 | | 2.5 |

| # | Bound | Came out | |
|---|---|---|---|
| 1 | orange under 0.02% | 0.000 to 0.007%; at 15 degrees up to 0.018% | **holds** |
| 2 | each glowing place has hot rock within two pieces | only a piece of rock of over 1,000 K glows, and no further than it is drawn. At 15 degrees and 4 hours there is one such spot | **holds by how it is built**, not counted |
| 3 | fresh against old 1.3 to 1.8 | 1.4 to 1.7 across the border at 15 degrees, where the ground is level. Where it bends away from the Sun the two cannot be compared | **holds** |
| 4 | fresh against rock 4 to 10 | 6.7 | **holds** |
| 5 | red over blue 0.95 to 1.03 | ground 0.973, fog 0.973 | **holds** |
| 6 | thick cloud 0.94 to 0.99; 1% rock 0.55 to 0.75; 10% rock 0.2 to 0.35 | 0.969; **0.811; 0.360** | ice holds; **1% and 10% missed**, both close |
| 7 | shadow under 5%, edge 3 pixels | 0.4%, 2 pixels, for two balls | **holds** |
| 8 | no star behind thick fog | covers 1.0000 | **holds** |
| 9 | thin fog against the Sun over 10 times | 13 times at a depth of 0.24 | **holds** |
| 10 | brightest tenth falls by at most 10% | rises: 157 to 174 of 255 in the game, from just before to 2 minutes after | **holds** |
| 11 | pure white under 0.5% | 0 | **holds** |
| 12 | 3.0 ms in 99 of 100 | **3.1 at one hour, 3.7 at 15 degrees**, else under 3 | **missed** |
| 13 | 99 of 100 whole frames under 16.7 ms | 14.1, longest 15.1, from the first pieces to 1.6 hours after the hit | **holds**, later hours not measured |
| 14 | our Moon at the Earth: no pixel changes | cannot be told: the old program does not repeat itself. From one saved state two of its own pictures differ in 190 to 52,000 pixels, most likely because its drops are laid over each other in no fixed order. New against old differs in as many (280 to 51,000), and the mean by 0.001 of 255 | **not shown to the pixel**; no more than chance |
| 15 | nothing jumps | 6.3 of 255 at most, nothing stands out; the direct hit 1.0 | **holds**, after three faults were mended |

**6, the misses.** The law of mixing itself gives 0.63 for 1%. But a piece is ice or rock as a whole, so the rock lies in lumps and not as dust between the grains, and light finds ways around it. The tests take what is off by up to a tenth.

**12, the miss.** Of the 3.1 ms at one hour 1.4 are the fog, 0.7 the box. The fog then covers three quarters of the picture.

**15, what it found.** Three faults that a player would have seen at the touch, all in how the globes give way: for one picture the larger moon stood a second time beside itself; its globe was turned by one degree at once, as the joined body has another way; and the globes went on under the pieces for some minutes, at another place.

**After the crash** what is left of ice is a plain white globe. Whether anything glows, and for how long, follows from how fast the two fell together: 235 K and 26.1 K for each (km/s)². Under 1,000 K nothing does. Two moons at 3 km/s stay cold.

### What is not right yet

- From one hour on the eye at 9 radii is inside the cloud. It is a white, streaked bank of fog then, and one cannot tell how large it is.
- At 15 degrees and one hour a grey patch of ground with an edge like a row of coins hangs in the fog: pieces near the eye.
- At 9 minutes there are small dark cracks where the edge of Dione meets the broken ground.
- Single small stones on white fog are dark or bright dots.
- Against the Sun the cloud is grey and soft inside, without the fine streaks of the real plumes. J would help there.
- There is still a glow of one lone piece of rock at 15 degrees that looks like a lamp.
