# Saturn itself, from Cassini's pictures

23 December 2026 · Claude · `claude/saturn-planet` · exploratory (Tier 2), no accuracy claim · for [ADR-064](../../decisions/ADR-064.json) · sources and terms: [docs/PLANET-MAPS.md](../../docs/PLANET-MAPS.md) · raw numbers: [saturn-planet-results.txt](saturn-planet-results.txt)

**Question.** Beside its ring Saturn looked like a flat disc. Is that the source, what we did to it, or the light? And can it look as good as the ring, from afar to low over the clouds?

Zach saw before and after, and chose the new one.

![Before and now](../../docs/images/saturn-planet.jpg)

## What was wrong

1. **Mostly the light.** One rule for all angles between Sun and camera was right with the Sun behind the camera. At 64° it left the sunlit edge almost twice as bright as Cassini saw it, and the ground before nightfall 1.6 times.
2. **Then our map.** 69 kB kept a tenth of the source's finest detail and a third of the next.
3. **Then the source.** Hubble's map is sharp to 430 km. A pixel of the 4K film is 57 km.
4. **A mistake of ours:** the poles were pink, because Hubble's four filters had been evened out with four different rules.

## What was built

- **[`cassini.rs`](../../crates/cosmos-viewer/examples/natural/cassini.rs)** lays 135 of Cassini's calibrated pictures on the planet, takes out light, noise, a moon and three shadows of moons, moves the clouds with the winds to one hour, and puts them together. [`saturn-pictures.txt`](../../crates/cosmos-viewer/examples/natural/saturn-pictures.txt) says which pictures and how each lies.
- **The map** has a second layer: how much brighter each place is than its latitude, in red and in blue. It is as sharp as the pictures, 71 to 76 km a pixel. The colour of each latitude is Hubble's.
- **[`saturn.rs`](../../shaders/cosmos-planet/src/saturn.rs)** has the light, the soft dusk, the haze at the edge, and clouds finer than the map.
- **A program `cosmos-NAME` takes the maps in `maps-NAME`** beside it before those in `maps`.

## Its light

Barkstrom's rule, `(m m0 / (m + m0))^B / m`, fitted to Cassini's pictures. `B` says how much the edge darkens. The second number is the brightness against that at 16°.

| Sun to camera | Red | Green | Blue |
|---:|---:|---:|---:|
| 16° | 1.61, 1 | 1.56, 1 | 1.38, 1 |
| 64° | 1.44, 0.83 | 1.39, 0.79 | 1.23, 0.80 |
| 100° | 1.35, 0.75 | 1.32, 0.76 | 1.20, 0.78 |
| 120° | 1.29, 0.76 | 1.23, 0.77 | 1.14, 0.83 |
| 134° | 1.21, 0.80 | 1.17, 0.83 | 1.07, 0.91 |
| 142° | 1.20, 0.86 | 1.12, 0.91 | 1.05, 1.00 |

Beyond 142° it goes on towards Pioneer 11's brightness. In the deep shadow of the B ring 1.1% of the light is left: 2.7% in the pictures, less what the sky beside the planet has.

![Cassini's pictures and ours](../../docs/images/saturn-cassini.jpg)

*Above Cassini, below the program from the same place at the same hour. The storm, a moon and its shadow are where they were. Cassini's three filters were taken one after the other, hence the coloured edges. Ours is pinker: red over green is 1.10 to 1.29, there 1.02 to 1.14, though those filters are not quite the eye's.*

## Measured and made up

| | |
|---|---|
| **Measured** | The clouds of 23 April 2008 between the poles. What the ring's shadow hid then, 4 to 14° north, is of April 2010. The hexagon is of March 2017, the south pole of May and August 2008. The winds from 73° north to 69° south, from one hour to the next |
| **Stronger than measured** | Clouds 3 times: they differ by 0.6 to 1.6% from their latitude, near the equator by 0.2, too little for a screen. Belts and colours to the power 1.35; the ring has 1.7. **The real Saturn is paler and calmer** |
| **Copied** | A few gaps, from the same latitude elsewhere. Around the poles the clouds have no colour of their own |
| **Made up** | Clouds from 160 km down to 2.5, in seven sizes, drawn out along the measured winds. Only close by: they come in below some 50,000 km. Cassini's sharp camera saw 0.1 to 0.2% of contrast at 400 to 800 km and 0.05% at 100 to 200. Ours are far stronger |

## What I saw

| | |
|---|---|
| Light against the table, on the card | Within 3% at one angle, 5% between them |
| The storm of 2008 | Where it was, 9% brighter than its latitude |
| Clouds when their map arrives | They come over some 30 frames, by at most a twentieth in one |
| Dusk | 1.8% of the light is left where the Sun sets, 0.04% a little farther on |
| Shimmer from afar, at 9, 25 and 70 pixels | 0.7, 0.2 and 0.03% |
| Flicker close to the clouds with one look a pixel | 0.2 of 255 steps |
| Seams at the cube's edges and corners, contrast pushed 5 to 8 times | None |
| The other planets, 24 pictures, old and new program | The same, but for 8 pixels of Mercury by one step |

**What it costs,** 2560 x 1440, Saturn filling the picture, ms before and now:

| Height | RTX 5060 Ti | Built-in, Ryzen 7 9700X |
|---|---:|---:|
| 30,000 km | 2.0, 2.6 | 12.3, 16.8 |
| 9,000 km | 2.0, 2.7 | 12.8, 17.3 |
| 2,500 km | 2.0, 2.8 | 12.7, 17.3 |
| 500 km | 2.1, 2.9 | 12.7, 17.8 |

Medians of six runs on the RTX while another program used 60 to 70% of it, so both columns are too high. The download grows by 1.9 MB, to some 55; it was not packed again.

## What went wrong on the way

- **Built-in graphics took 32 to 50 ms at first.** A table of nine winds read in a loop, whole numbers multiplied too often, and the loop itself. The winds are written out now, and built-in graphics draw one size of made-up clouds.
- **A mark on Saturn seemed 0.6 pixels off on the RTX.** The mark was right. The shadow of the ring cut it in two, and the lit half pulled the middle. It lies south of the equator now, and the limit is tighter.
- **Clouds popped in** when their map arrived. They fade in.
- **Clouds were yellow and violet, the edge was violet.** Colour grows by 1.3 where brightness grows by 3, and the haze has less blue.
- **Streaks at 30,000 km looked like brushed metal.** Made-up clouds come in later.
- **A blue number in print is a misprint, I think:** 1.69 at 120° (Dones and others 1993, as Dyudina and others 2005 give it). Cassini's own pictures have 0.83 of the light at 16°.

## Where it is still weak

- **The south pole.** On one side its pictures are sharper than on the other, and at its middle there is little but made-up streaks.
- **Clouds do not move,** and the storm of 2008 is long gone.
- **Low over the clouds** it is soft and has no depth: no towers, no shadows.
- **Longitudes near the poles** come from other years, so nothing there fits the clouds beside it.
- **Not looked at:** the same means for the other planets. Jupiter's light has the same fault as Saturn's had, one rule for all angles, and Cassini has pictures for it too.

## To do it again

`planet_maps RAW OUT` makes the map, [with the files listed](../../docs/PLANET-MAPS.md#files). How the pictures lie was worked out once in Python, in [`saturn-planet/`](saturn-planet): `opus`, `files` (fetch), `geom` (NASA's SPICE files), `navall` and `reg` (edge and clouds), `wind2` (winds), `align2`, `pole3`, `table` (the list), `hifit` and `lawfit` (light), `stray`, `nac2` (fine contrast). They are kept as they ran, not as a tool: they need numpy, scipy, spiceypy and Pillow, and a folder named in `SATURN_WORK`.

**Merging.** `claude/clips-2` goes in cleanly. With `claude/saturn-door` the shader's `.spv` has to be built again from both, and `render.rs` was changed there and by the film tool that this branch took over (7da5d04). `CATALOG.md` and `evidence.sha256.json` come from `cargo research index` and `seal`. A release needs the new `saturn.map` in `target/data/maps-ready`: the packaging script refuses the old one. It lies in `target/opt/maps-saturn`, or `planet_maps` makes it again to the byte.

**Tests.** 287 pass, 17 are measurements that run when asked. On built-in graphics the whole suite at once takes 7 to 8 GB of memory, and `clumps_show_from_far_above` did not end in five minutes there; on the RTX it takes 27 s.

**Check it.** `cargo test --release -p cosmos-viewer planet_draw`, with `COSMOS_MAPS` naming the maps. Times: `frame_times_of_saturn -- --ignored --nocapture`. Pictures: `planet_film SHOT.json DIR --stills 0`. The window: `cosmos-saturn --belt known --belt-at 1:fly=saturn`, then Pause: at 3.6 hours a second the planet turns so fast that its clouds are smeared.
