# The small worlds get faces

25 December 2026 · Claude · `claude/small-worlds` · exploratory (Tier 2), no accuracy claim · for [ADR-070](../../decisions/ADR-070.json) · sources and terms: [docs/PLANET-MAPS.md](../../docs/PLANET-MAPS.md) · raw numbers: [small-worlds-results.txt](small-worlds-results.txt) and [the second part](small-worlds-results-2.txt)

**Question.** Pluto, Ceres, Vesta, Pallas and 36 other named bodies were plain balls, Triton was sharp in one place and fog in the next, Uranus and Neptune were blue and nothing else. What can be shown that is true, and what has to be made up?

**On a graphics card** (RTX 5060 Ti, 2560 x 1440) a world that fills the picture costs 2.1 to 3.0 ms: Pallas 3.01, Bennu 2.92, Arrokoth 2.58, Pluto 2.1 to 2.3. The limit was 3, so Pallas is over it by a hair. Compilers and an encoder ran on the processor meanwhile. No gaps or steps were seen at the necks of Arrokoth, Itokawa, Eros, Kleopatra and Hektor. Not measured: built-in graphics.

**What is still weak beside the photographs:** Ida and Eros are too smooth and too round, without the sharp edges and big bites of the real ones. Uranus stays plain, as it is. Triton looks the same as before from afar and is sharper only from close by. What was done about Neptune, Itokawa, Lutetia, Vesta, Ceres and Pluto is in [the second round](#second-round-held-against-numbers).

## What is known of each

| | Known | Made up |
|---|---|---|
| **Pluto, Vesta, Ceres** | Pictures and heights from New Horizons and Dawn | Pluto's south, which was in the dark. Craters finer than the maps |
| **Pallas, Hygiea, Juno, Psyche, Sylvia, Davida, Interamnia, Phaethon** | Shape (DAMIT), brightness, colour | All of the ground. Pallas has as many wide craters as were counted (36), Hygiea its two |
| **13 that a spacecraft was at**, from Lutetia to Arrokoth | Three axes, volume, brightness, mostly colour; where the craters with a name are on Mathilde, Eros, Ida and Gaspra, Itokawa's two seas, Bennu's largest boulder and crater; Arrokoth's two bodies and its bright neck. Shape models of some exist, and none is in the program | All other ground, and the lobes of Eros, Ida, Itokawa, Toutatis and Donaldjohanson within the measured length |
| **Kleopatra** | Its two lobes and the volume of its neck | The ground |
| **Hektor, Patroclus, Chariklo, Haumea, Quaoar, Apophis** | Three axes, brightness, colour (Apophis: not) | All else |
| **Eris, Makemake, Sedna and six more** | Size, brightness, colour | All else, also which way they are tilted |

The card of each world says in a line what was seen and what was not.

## Where the numbers are from

First written down partly from memory, looked up on 25 December 2026. JPL's database of small bodies has whatever is not here. *Not found* stands on the card, too.

| | Size and shape | Brightness, colour, turning |
|---|---|---|
| **Arrokoth** | [Porter and others 2026](https://arxiv.org/abs/2605.30069): 34.5 x 19.8 x 13.8 km; Wenu 20.1 x 19.8 x 13.7, Weeyo 15.0 x 14.4 x 13.6. Only the larger is flat. Neck [some 7 km](https://arxiv.org/abs/2103.10780) | Albedo 0.21, neck 0.37 against 0.23. Red: [27.5 % per 100 nm](https://arxiv.org/abs/2002.06720), from which B−V 1.04 was worked out. 15.938 h, pole known |
| **Mathilde** | 66 x 48 x 46 km (Veverka and others 1999) | Albedo 0.047. *Colour not found* |
| **Hektor** | [Descamps 2015](https://arxiv.org/abs/1410.7962), as large as JPL has it; lobes 220 to 183 ([Marchis and others 2014](https://arxiv.org/abs/1402.7336)). By eye how they lie | 0.041, worked out from its size. 6.9205 h, pole from Marchis |
| **Patroclus** | 127 x 117 x 98 km, without its companion (Buie and others 2015). It was a quarter too large | JPL |
| **Kleopatra** | [Marchis and others 2021](https://arxiv.org/abs/2108.07207), table 4: lobes 118 x 94 x 66 and 126 x 79 x 61 km. The neck as thick as the volume asks for | JPL; pole from Marchis |
| **Chariklo** | 143.8 x 135.2 x 99.1 km, half axes ([Morgado and others 2021](https://arxiv.org/abs/2107.07904)). It was a fifth too large | 0.037; B−V 0.802 ([Hainaut and others 2012](https://arxiv.org/abs/1209.1896)) |
| **Donaldjohanson** | 8.8 x 4.4 x 3.1 km ([Marchi and others 2026](https://doi.org/10.1126/science.aec0503)). Lobes by eye. It is rock with craters, not a heap of boulders | 0.056: between the 0.044 and 0.068 that follow from its size. *Colour not found*. It tumbles in 252.6 and 455.2 h; here it turns |
| **Dinkinesh** | 0.80 x 0.80 x 0.70 km, volume as a ball of 719 m ([Levison and others 2024](https://arxiv.org/abs/2406.19337)) | [0.27](https://arxiv.org/abs/2309.13158), 3.7387 h backwards. *Colour not found* |
| **Didymos** | 1 to 0.96 to 0.73, 761 m ([Barnouin and others 2024](https://arxiv.org/abs/2405.19764)); a little wider here for its ridge | [0.15](https://arxiv.org/abs/2303.02248). *Colour not found* |
| **Bennu, Ryugu** | JPL. Bennu half way between JPL's ellipsoid and the largest width each way (Wikipedia) | JPL. *Ryugu's colour not found* |
| **Itokawa** | 535 x 294 x 209 m; [head and body](https://www.eso.org/public/archives/releases/sciencepapers/eso1405/eso1405a.pdf) from Lowry and others 2014, made thinner until they fit into that | 0.27; B−V 0.89 from a talk of 2001 (Mitaka), from its abstract |
| **Toutatis** | 4.75 x 2.4 x 1.95 km ([Huang and others 2013](https://arxiv.org/abs/1312.4329), radar). It was twice too large: JPL's diameter does not fit JPL's own axes | 0.19, worked out. *Colour not found*. It tumbles; here it turns |
| **Apophis** | Axes worked out from how it tumbles ([Pravec and others 2014](https://astro.troja.mff.cuni.cz/davok/papers/apophis_Icarus2014.pdf)): 1.54 to 1.06 to 1 | 0.35. *Colour not found* |
| **Hygiea** | 434 km (Vernazza and others 2020) instead of JPL's 407 | JPL |
| **Haumea, Quaoar, Makemake** | [1061 x 844 x 514](https://arxiv.org/abs/2605.28636), [621 x 547 x 512](https://arxiv.org/abs/2610.30494), [717 x 711 km](https://arxiv.org/abs/1304.1041), half axes | Quaoar [0.125](https://arxiv.org/abs/2607.06450), Makemake 0.81 |
| **Colours beyond Jupiter** | | Hainaut and others 2012. Gonggong 1.38 from Wikipedia: far redder than what stood here |
| **Eurybates** | JPL | *Colour not found* |

Where no colour was found a world has the mean of its kind in our own table: B−V 0.854 for stony ones, 0.685 for dark ones.

How high a spinning top's ridge stands is not from anybody's measurement of it. It follows from the widths and the volume: what the three axes hold too much is missing beside the ridge. How wide it is: Didymos and Dinkinesh from the papers, Bennu and Ryugu by eye.

## Beside photographs

Ours were laid beside pictures by NEAR, Galileo, New Horizons, OSIRIS-REx, Rosetta, DART, Lucy, Chang'e-2 and Hayabusa (`target/moons/small-worlds/all-beside-photographs.png`, not for passing on). No picture of Ryugu could be loaded; that one is from what the papers say.

| | Outline | What everybody knows it by |
|---|---|---|
| **Arrokoth** | Two bodies and a neck, right. The real ones are flatter in places and have edges where parts of them meet; ours are too smooth | Red, neck and the one large crater are there. The bright ring on the larger body is not |
| **Eros** | Long and bent, right. The real one is bent more | The saddle Himeros and the bowl Psyche are there. The ridge Hinks Dorsum is not |
| **Mathilde** | Right: more hole than body | Five craters nearly as wide as it is, at their places |
| **Ida** | Long with a waist, right. The real one has sharper edges and a hollow side (Vienna Regio), ours is rounder | Eight largest craters at their places. Townsend Dorsum and the moon Dactyl are missing |
| **Gaspra** | About right. The real one is cut by large flat faces, ours is a lump | Five craters at their places |
| **Itokawa** | Head and body, right. The real head sits tighter on the body | Both smooth seas and the four highest blocks at their places, boulders everywhere else |
| **Bennu** | Right after a first try that was too pointed | Dark, a blunt top full of boulders |
| **Ryugu** | A sharper top, round from above, as the papers have it | The crater on the ridge and the boulder near the south pole, at longitudes of ours |
| **Didymos** | Flat with a ridge, right | Its moon Dimorphos is missing |
| **Dinkinesh** | Right | The ridge. The trough across it and the double moon Selam are missing |
| **Lutetia** | Roughly. The real one is more angular | One very large crater and a fresh one near the north pole; their longitudes are ours |
| **Donaldjohanson** | Two lobes and a neck, right. The real larger lobe is more like a box | The sharp ridges on both sides of the neck are missing |
| **Toutatis** | Head and body, right. The real neck is cut in more sharply | The wide hollow at its large end |

**Arrokoth's red** is a choice. Measured, red to green to blue is 1.25 to 1 to 0.7, which looks beige. In the published picture closest to natural it is 2.45 to 1 to 0.5. We draw 1.75 to 1 to 0.6, half way, and the card says so.

## Second round: held against numbers

Neptune was just blue, Itokawa had too few boulders to look at, Vesta and Lutetia looked flat, Ceres and Pluto paler than their pictures. For each the question was what was measured, before anything was changed. Numbers: [second part](small-worlds-results-3.txt).

### Neptune as Voyager saw it

| | Measured | By eye |
|---|---|---|
| **Great Dark Spot** | Middle 20° south, 30° long ([PIA00045](https://www.jpl.nasa.gov/images/pia00045-neptune-changes-in-great-dark-spot/)); 13,000 x 6,600 km ([Wikipedia](https://en.wikipedia.org/wiki/Great_Dark_Spot)). 12 % darker in blue (Smith and others 1989, in [Wong and others 2022](https://ntrs.nasa.gov/citations/20220009409)). In green 0.68 of that, as the spot of 2018 between 547 and 467 nm (the same, table 3); nothing beyond 700 nm ([Irwin and others 2023](https://arxiv.org/abs/2308.12889)) | Red, between those two. Its pointed ends |
| **White clouds on its southern edge** | That they were there all the time (PIA00045) | How bright, and the threads to the east |
| **Dark Spot 2** | 53° south, 22° long, 3 % darker; in its middle clouds 8° long, up to 12 % brighter (Wong and others, figure 6) | Its width from north to south |
| **"Scooter"** | White clouds at 42° south ([NSSDC](https://nssdc.gsfc.nasa.gov/imgcat/html/object_page/vg2_1130449.html)) | Size and brightness |
| **Streaks in the north** | 50 to 200 km wide ([PIA00058](https://www.jpl.nasa.gov/images/pia00058-neptune-clouds-showing-vertical-relief/)), at 29° north | Which ones |

All are raised to the power 2.6 like the bands. Of the dark spots only the darkness is raised: with each colour by itself they came out grey. The rest of the planet is that of 2026, so spots of 1989 lie on bands of 2026. Hubble found the large spot gone in 1994; the card says so.

**Uranus was left as it is.** Its bright northern hood is in Hubble's maps, and so in ours: at the pole 1.54 times as bright as at the equator in red, 1.12 times in green, the same in blue, drawn to the power 1.8. No numbers were found for single clouds in light that eyes see, and Hubble's four maps show none.

### Itokawa: too few boulders, and too smooth between them

- **Counted** were 373 wider than 5 m and 6 wider than 20 m, falling with the power 3.1 ([Michikami and others 2008](https://doi.org/10.1186/BF03352757), from its abstract). We had some 290, and none wider than 20 m. Now the numbers are those that were counted, down to 2 m. Far more than that would be wrong.
- **Measured shape** (Gaskell and others 2008, [at NAIF](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/dsk/asteroids/itokawa/), used to measure and not in the program): a plane through 8 m of ground leans 7.5° against one through 40 m on average; ours leaned 5.0°, now 7.0°.
- **Smooth ground** is a fifth of it (Saito and others 2006). Ours had the size, not the place: MUSES-C reaches up to the equator near 50° east. It does now.
- **Its four highest blocks** stand where the shape has them. By its width the one at 1° south, 150° west is Yoshinodai, 50 x 22 m and 17 m high ([Abe and others 2006](https://meetings.copernicus.org/www.cosis.net/abstracts/COSPAR2006/03113/COSPAR2006-A-03113.pdf)). That is our reading; no place was found in print. With the body's own curve taken out it is 41 x 22 m half way up and 15.5 m high, which fits well.
- **A block is rock of its own.** Its height had been added to that of the ground, so its top repeated the hills and stones under it, and the largest looked like a thin wall. Now it has bare, flat faces, stands as large and lies as in the shape, and the shader puts hardly any small craters on Itokawa: fewer than a hundred were found on all of it ([Murdoch and others 2015](https://arxiv.org/abs/1503.01931)).

### Lutetia: the heights were wrong

Against OSIRIS' shape ([at NAIF](https://naif.jpl.nasa.gov/pub/naif/pds/data/ro_rl-e_m_a_c-spice-6-v1.0/rossp_1000/DATA/DSK/)) ours was as steep as it should be over 3 km and less than half as steep over 8 km. Wide hills were missing. They are there now, as steep as on the half that Rosetta saw. Where each hill is, is still ours.

### Vesta: the light, and the wrong side

- **Heights** are Dawn's. Making the map smaller takes less than 1 % of their slopes.
- **How its ground throws light back** fits as well: Dawn's k by Minnaert's rule is 0.65 with the Sun 30° aside ([Li and others 2013](https://arxiv.org/abs/1310.4165)), ours comes to about 0.70.
- NASA's picture (PIA15678) is put together from Dawn's best views and shows the side with the three craters called Snowman. Ours showed the other side with the Sun behind the camera.

Nothing was changed. From the same side and with a lower Sun it is in the sheet.

### Ceres and Pluto: ours are right

| Blue against green | From Earth (B−V) | Ours | NASA's picture |
|---|---|---|---|
| **Ceres** | 0.95 (0.713) | 0.96 | 0.71 (PIA21079) |
| **Pluto** | 0.82 (0.867) | 0.78 | 0.63 (PIA20291) |

The pictures are yellower and redder than the light that comes from there. Nothing was changed.

### What it costs

On an RTX 5060 Ti at 2560 x 1440 a world that fills the picture takes: Neptune 0.4 ms, Itokawa 2.4, Lutetia 2.6 to 2.7. All within 0.2 ms of what they took before.

The sheet `target/moons/small-worlds/changed-second-round.png` (not for passing on) has Itokawa's blocks as they were at first. **Not seen on a card yet:** the blocks as rock of their own (`b9415117`), measured and looked at on the processor ([numbers](small-worlds-results-4.txt)).

## Real shapes, for 0.5

| | Where | May it be passed on? |
|---|---|---|
| **Eros, Itokawa, Lutetia** | [NAIF's shape kernels](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/dsk/asteroids/) | [NAIF](https://naif.jpl.nasa.gov/naif/rules.html): yes, unchanged; changed ones must say who changed them. Look into each file for who made it |
| **Bennu** | [NASA's Scientific Visualization Studio](https://science.nasa.gov/svs/asteroid-bennu-3d-models), from 61 MB, with maps | The page says nothing of its own; NASA's general terms, as for our Moon. Credit: NASA, University of Arizona, CSA, York University, MDA |
| **Arrokoth** | Beside [Porter and others 2026](https://arxiv.org/abs/2605.30069) | CC BY-SA 4.0: yes, but what is made of it has to be under the same licence |
| **Hektor, Kleopatra, Apophis and most large ones** | [DAMIT](https://astro.troja.mff.cuni.cz/projects/damit/) | CC BY 4.0 with the paper of each |
| **Donaldjohanson, Dinkinesh** | Donaldjohanson: NAIF, among the kernels of the Lucy mission. Dinkinesh: not found | Rule for mission kernels still to be read |
| **Ida, Gaspra, Mathilde** | Stooke's models, PDS Small Bodies Node | Not settled, and the server asks programs to stay away: by hand |
| **Didymos** | DART's archive, same server | The same |
| **Ryugu** | JAXA | Not looked at: the server refused before |
| **Toutatis** | Radar model at JPL and PDS | Not found |

First for 0.5: Eros, Itokawa, Lutetia and Bennu. They are the best known, and their terms are clear or nearly so.

## How

- **A body may have three axes.** The shader draws the line of sight out along them, so an egg is a ball again and all the rest stays as it was. The pointer, the way there, how close one can come and what hides behind what use the same axes.
- **Vesta and Ceres:** what the Sun did in Dawn's mosaic was taken out by fitting brightness to the measured slopes.
- **Pluto's colours** come from NASA's picture in natural colours of 2018: six regions, fitted with the strong colours of PIA11707 and with how bright a place is. It hits the dark land and Sputnik within 3 %, the others within 10 %. The average of the map comes out 7 % redder than Pluto seen from Earth.
- **Ground made in the program** ([`made.rs`](../../crates/cosmos-viewer/src/planet_draw/made.rs)), about a second of work beside the picture, the same each time, nothing in the download. Craters come one after another, old ones wear away as loose slopes creep, small ones vanish under new ones, and between them the land rolls. Its slopes lie between those of Vesta and Ceres from 1.6 to 13 km. Heaps of rubble have boulders and few craters, icy worlds hardly anything.
- **Triton:** Voyager saw 34 % of it not at all, 29 % coarsely and 38 % sharply. The colours are now as fine as the pictures, one join is levelled, and where there was nothing to see there are low hills and spots.
- **Uranus and Neptune:** our maps had lost nothing. The planets are that plain. What Hubble measured is now drawn to the power 1.8 and 2.6, and the card says so. The finest streaks are ours.

## What went wrong on the way

- **Craters looked stamped on.** Each one scaled the ground under it, wide hills too, and left a step at its rim. The numbers showed it as well: on real ground the mean slope is 1.6 to 1.9 times the median one, on the first Hygiea 2.6 times.
- **Long bodies had streaks instead of craters.** The ground was laid out on the ball that the shader draws from, and was drawn out with it. It lies on the real shape now, as thick at the ends as on the flanks.
- **Boulders looked like warts, then like bricks.** Now each is a block of eight cut planes, half sunk in, and most are small.
- **Long bodies were laid out by the wrong directions.** The shader looks ground up by the real direction from the middle, and the ground was made by the direction in the ball that the axes are drawn out to. On a card every crater on Eros would have been squashed. It was not seen because the tool for previews had the same mistake. Both have the real one now.
- **A waist dented into an egg is not two bodies.** Lobes are ellipsoids now that run into each other, and how steep the ground is where they meet needs 16 bits instead of 8.
- **Heights and slopes were cut off** on long bodies and at boulders. A test found it. Each kind of body has its own range now.
- **Ceres looked dull** beside its photograph. Its contrast was right; it was exposed shorter than the other dark worlds.

## Not done

- **Charon** has a map at hand and no orbit in the program. For 0.5: once around in 6.387 days, some 19,600 km from Pluto.
- **Venus in ultraviolet.** Akatsuki's maps are CC BY 4.0, but the server that has them answered with a refusal, so nothing was taken. NASA's Mariner 10 and Pioneer Venus were not looked at. For 0.5.
- **Maps of Eros, Bennu, Itokawa and others** lie at the PDS Small Bodies Node, which asks programs like this one to stay away.
- Chariklo's and Haumea's rings, the moons of the small worlds.
- Bodies with lobes turn about the place where these meet, not about their centre of mass: on Arrokoth some 4 km beside it.
