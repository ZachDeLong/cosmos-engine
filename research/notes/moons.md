# Moons with real faces

24 and 25 December 2026 · Claude · `claude/moons` · exploratory (Tier 2), no accuracy claim · for [ADR-070](../../decisions/ADR-070.json) · sources and terms: [docs/PLANET-MAPS.md](../../docs/PLANET-MAPS.md) · raw numbers: [moons-results.txt](moons-results.txt) and [the second evening](moons-results-2.txt)

**Question.** All moons but ours were plain balls, also the one that a player throws. Can they look like photographs from a spacecraft, from afar to low over the ground?

![Mimas: ours, and Cassini's picture](../../docs/images/moons-mimas.jpg)

*Left the program, right Cassini (PIA12570, 17° from the Sun; ours 21°). This side of the map was made from that same picture, so it shows that the way back works, not that the heights are right.*

![In the hand at the ring and at Saturn; in the ring against the Sun, before and now](../../docs/images/moons-light.jpg)

*Above: a small moon in the hand, at the ring and at Saturn. Below: a moon that stands in the ring, against the Sun, before (from the film) and now (another day, seen from below the ring, on the side that has the Sun).*

![Six moons before and now](../../docs/images/moons-maps.jpg)

*The maps of the first evening above, those of the night below. Same light, same program.*

## What was built

- **[`moon.rs`](../../shaders/cosmos-planet/src/moon.rs), a shader for ground without air.** It follows each line of sight to the heights, so mountains move the outline, and from there the way to the Sun, for shadows. Below the map it makes up craters and roughness. The night side has light from the planet and its ring alone; the ring's shadow falls on the moon.
- **The ring as a lamp.** Each slope sees a part of the ring under it. That part is bright on the side of the Sun and dim on the other, dark where the planet's shadow or the moon's own lies. Where a moon stands in the ring, grains of ice lie before its flanks. Light from nowhere, which made every dark side one even grey, is gone.
- **Maps of eleven moons** from NASA, USGS and DLR ([`moons.rs`](../../crates/cosmos-viewer/examples/natural/moons.rs)), and heights for our own.
- **Heights out of light and shade** ([`shading.rs`](../../crates/cosmos-viewer/examples/natural/shading.rs)), as nobody could give us measured ones. Craters vote on where the Sun stood, then slopes are put together to heights. Each place says for itself whether what it shows is relief at all: hills change along the light, spots of colour alike both ways, and smears across it.
- **Craters where the pictures show none** ([`craters.rs`](../../crates/cosmos-viewer/examples/natural/craters.rs)), on Mimas, Tethys, Dione, Rhea, Iapetus, Ganymede and Callisto: made up, no wider than 2.4° (8 km on Mimas, about 100 on Callisto), for a larger one would be seen in any picture.
- **The thrown moon wears one of these faces** by its size: Mimas, Tethys, Dione, Enceladus; Rhea, Europa, Iapetus; our Moon, Ganymede, Callisto, Io. It keeps one side to the planet, as real ones do, and turns its best-photographed one outwards. A hit leaves a hole that glows and fades. The run knows nothing of it.
- **Places** of Iapetus, Jupiter's four and Triton, and Titan's haze.

## What is real and what is not

| | |
|---|---|
| **Measured** | Bright and dark of all. Heights of our Moon, and those of Enceladus wider than some kilometres. Sizes, axes and places |
| **Read from pictures** | Heights of Mimas, Tethys, Dione, Rhea, Iapetus, Europa, Ganymede, Callisto and Triton: right in shape at best |
| **By eye or from memory** | How steep in all, depths of the great basins, natural colours, how bright steep walls are, craters for each area, how bright the ring shines, the brighter edge against the Sun |
| **Made up** | Craters and roughness finer than the maps; larger craters where the pictures are smeared or show no shadows; the grains before a moon's flanks; what a hit leaves; Titan's haze |
| **Not there** | Enceladus' jets, Io's plumes |

A thrown moon is many times larger beside its ring than the moon whose face it has.

## What went wrong on the way

1. **Glazed china.** Where the Sun had stood high, bright rims were read as walls and drawn as a web of lines. Now a stretch counts for as much relief as the Sun was low there. This is known for one side of Mimas only.
2. **Hair and black slits** on Tethys and Rhea: waves along the light do not show in a picture, and what looked like them was noise. They count far less now. Some hair is left where the archive's map is smeared.
3. **White walls were cut off flat.** The maps' mean was too near white. It was halved, and the light doubled.
4. **Schenk's map of Mimas is turned by 4°** against the DLR's, on which Herschel lies where the IAU has it.
5. **Blue Mimas.** Its tint began and ended where the pictures do, so it has one grey now. The real moon has a faint blue band on its leading side, which is lost.
6. **Half of Mimas is smeared,** and that half looked at the player. Thrown moons are now turned.
7. **Stamped craters, long walls and hair** on Tethys, Dione, Rhea and low on Mimas: the maps took everything for relief, also smears, and at an evening line that ends in streaks. Relief now counts by how much a place looks like relief, and less where the photograph's own light was very low.
8. **Flat Callisto and Ganymede.** Beside Galileo's pictures ours were pale. Bright and dark now differ about twice as much as in the archive's maps. That raised the maps' noise and the joins of their pictures too, so what is only some texels wide is left as it was. A sharp picture set into blurred ones stood out on Callisto as a square, so stretches with much and with little contrast are brought together.
9. **A tiny moon was a ring.** The dot that marks a body too small to see was drawn around the ball and not over it. Now it lies over it, and a thrown moon has none.
10. **Narrow hills missing from the outline** on slow cards, which take 14 steps along the edge: after a miss they look once more, finer, where the line came closest.
11. **A clean cut in the ring.** Ice laid on the flanks looked like peeling paint. Single grains as wide as the ring's own do better.

## What still differs from Cassini

- Our small craters are softer, and ground that was only seen from afar is blurred: parts of Iapetus, Ganymede, Callisto and most of Triton.
- Made-up craters have one density for a whole moon.
- On Ganymede two of the archive's pictures meet in a faint straight line near 60° east. One side of Callisto was seen from afar only and is plain.
- Built-in graphics draw a moon that fills the picture at some 30 to 40 pictures a second, and with fewer small craters.
- Low light still brings out streaks near some poles, and some walls low on the right of Mimas.
- A moon in the planet's shadow and off the ring is black. That is right, and hard to see, so one in the hand or under the pointer has a thin line around its dark part. It is a mark of the program and no light, and no clip has it.

**Not taken:** measured shapes of Mimas, Tethys, Dione and Rhea (Weirich and others, 2025) lie on a server that asks programs like the one that wrote this to stay away. A person can fetch them; then nothing need be read from shade there.

## Numbers

| | |
|---|---|
| Places against JPL Horizons, worst of 1950 to 2099 | Iapetus 0.9°, Ganymede 0.3°, Io, Europa, Callisto and Triton below 0.1° |
| Cassini's picture laid on the map of Mimas, 52 stretches | Half fit within 0.6°, a tenth misses by more than 1.5° |
| A moon 800 to 1,100 pixels wide at 2560 x 1440, RTX 5060 Ti | 0.5 to 0.8 ms |
| One that fills the picture, or low over its ground | 2.0 to 2.7 ms |
| In the ring as large as in the film (260 of 1,920 pixels) | 0.30 ms |
| The same three on the graphics that AMD builds into the processor, 1600 x 960 | 10 to 14 ms; 24 to 33 ms; 8 ms |
| Maps | 70 MB for these moons, 109 MB for all bodies |

Times are the card's own, for the picture with stars and nothing else, the middle of 400 (built-in: 100, while others used the processor). **Not checked:** anything that needs a window, so also how evenly frames come while one flies past.
