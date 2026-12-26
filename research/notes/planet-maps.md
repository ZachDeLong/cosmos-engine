# Real maps on the planets

23 December 2026 · Claude · `claude/planet-maps`, from `claude/flight` · exploratory (Tier 2), no accuracy claim · for [ADR-056](../../decisions/ADR-056.json) · sources and terms: [docs/PLANET-MAPS.md](../../docs/PLANET-MAPS.md)

**Question.** Can one fly to every planet and see its real face, sharp when close and calm from afar, turned as on that day, in a download of at most 55 MB, with one honest line each?

**Earlier work.** Section 9 of `docs/SOLAR-SYSTEM.md` on `claude/solar-system`, and the cube of equal angles of the Sun ([ADR-055](../../decisions/ADR-055.json)).

## What was built

- **[`planet_maps.rs`](../../crates/cosmos-viewer/examples/planet_maps.rs),** the tool: reads the archives' TIFF, JPEG, FITS and raw files, refuses any other file by its checksum, and makes the maps.
- **[`planet_map.rs`](../../crates/cosmos-viewer/src/planet_map.rs):** the file, its checks, smaller sizes, and BC7, BC5 and BC4 in 150 lines of our own.
- **[`planet_draw.rs`](../../crates/cosmos-viewer/src/planet_draw.rs)** and `shaders/cosmos-planet`: loading on other threads, and the light.
- **[`turning.rs`](../../crates/cosmos-reference/src/turning.rs):** which way each body is turned, by the IAU's numbers.
- **`flying.rs`:** a link below a planet that fills the picture, with what is real, what is drawn, and Venus without its clouds.

![Nine planets](../../docs/images/planets.jpg)

*All nine with their sharp maps, drawn by the program on 22 December 2026 of its calendar. Built-in graphics.*

## What I saw

| | |
|---|---|
| Marks on made-up maps, on every face and at both poles, on Moon, Mars, Jupiter and Saturn | Within 0.25 pixels of where f64 has them, with a radius of some 200 |
| Greenwich, Tycho, Olympus Mons, Hellas, 13 coasts and 6 cities | Where they belong. Mercury was not looked at, and [was wrong](#corrected-later) |
| Great Red Spot | Its red middle at 23.7° south. The oval's is at 22.4° by the books (from memory) |
| Which way Earth is turned, 200 days | Within 0.12° of the Naval Observatory's short formulas |
| Lit side, 9 bodies from 14 sides each | Faces the Sun |
| Every number of every pixel, 2,592 pictures from 1.001 to a million radii | Finite, none below zero |
| Damaged, cut, forged, missing or swapped files | Refused, and the small map stays |
| Light of a planet 9 pixels in radius while the camera moves by parts of a pixel | Varies by up to 2.4% (Mars). At 25 pixels by 0.5% |
| The download, packed | **53.0 MB**, of which 35.0 are maps beside the program |
| Graphics memory | Earth 87 MB, Mercury, Moon and Mars 63, Jupiter and Venus 8. At most 420 together |

**What a close flight past each body costs,** ms at 1920 x 1080: median / 95% / longest. Only the planet, from 30 radii down to a third of a radius above the ground and away.

| | RTX 5060 Ti | Its map comes in | Built-in, Ryzen 7 9700X |
|---|---:|---:|---:|
| Mercury | 0.7 / 1.5 / 4.7 | 0.7 s | 4.2 / 7 / 10 |
| Venus | 0.6 / 1.6 / 3.7 | 0.2 | 5.0 / 10 / 13 |
| Earth | 0.6 / 1.0 / 1.7 | 0.6 | 7.5 / 14 / 20 |
| Moon | 0.4 / 1.0 / 1.9 | 0.6 | 7.0 / 14 / 26 |
| Mars | 1.0 / 3.3 / 7.7 | 0.6 | 9.1 / 24 / 51 |
| Jupiter | 0.9 / 3.2 / 7.6 | 0.1 | 5.3 / 12 / 36 |
| Saturn | 0.6 / 2.0 / 5.6 | 0.1 | 7.6 / 50 / 89 |
| Uranus | 0.4 / 0.9 / 1.9 | 0.0 | 6.7 / 93 / 105 |
| Neptune | 0.4 / 0.7 / 2.6 | 0.0 | 8.0 / 101 / 109 |

- **The built-in column is too high.** Others used that card and all of the processor at the time, or plain Neptune would not take 100 ms now and then. An Earth that fills the screen takes about 14 ms there on its own, so 60 frames a second are just out of reach on this smallest of chips.
- **While a sharp map comes in,** most frames on the RTX take 0.6 to 1.4 ms. The longest was 24.
- **The whole flight on the RTX,** 1 million asteroids, 1600 x 960: median 1.4 ms, 95% 5.0. Single frames of up to 650 ms are programs that the card meets for the first time, as [before](flight-build.md).
- **Built-in graphics read the maps with fewer looks** and take 2 MB of them a frame instead of 6.

![Earth at dusk](../../docs/images/planet-earth.jpg)

*Clouds of 22 September 2026, lights of 2016. To the eye the sea is paler and the lights are far fainter.*

## What went wrong on the way

- **Each filter's own exponent for the edge** gave Saturn a green rim. All three colours take the mean now.
- **Uranus and Neptune came out turquoise,** because straight lines between four filters made the narrow bite that methane takes at 619 nm as wide as all of red. Beside it the light is now taken as if it was not there.
- **Lake Victoria shone like a sand bank:** it lies above the sea, so its depth was zero. Lakes are deep now.
- **A planet that turns fast was smeared** even at a speed the eye can follow. Below half a degree a frame there is no smear now.
- **Clouds had a cut along the date line,** where a day's picture begins and ends. The next day's take over there.
- **Earth was washed out, with a grey disc for the Sun's glint.** Lit as measured, air and sea leave little contrast. It is exposed like film now, and the glint has a bright middle and a long tail.
- **Jupiter's light bands were pale blue.** That was in Cassini's map. A part is taken out after Hubble's measured light.
- **My first check of Greenwich failed** against times of noon that I had from memory. It is against the Naval Observatory's formulas now, and agrees to 0.12°.

## Corrected later

A review found it the same day, on `claude/v04`.

- **Mercury's relief lay 180° away from its colours.** The tool took -180° as the left edge of every TIFF. The heights begin at 0°, and the file says so. The tool now reads it from each file, and refuses one that says nothing unless somebody has written down where the archive's page does.
- **It was also twice too steep, and Rachmaninoff's floor was missing.** The file counts in half metres. The tool took them for metres, and what lay beyond 6,000 of them for gaps, which it filled in. The deepest place is now 5,381 m below zero.
- **A test for it:** by the slopes of the map in the program, the rims of Rachmaninoff, Beethoven and Tolstoj are 4.8, 1.6 and 1.7 km above their middles, and the craters Kuiper, Debussy and Hokusai are bright. By the old map Rachmaninoff's rim lay 0.5 km below its middle.
- **Built-in graphics got up to 4 MB of a map in a frame, not 2.** A face of the largest size was never split, and without compressed textures it would have been 16. Now rows are sent, as many as fit. On the built-in AMD card 95% of the frames in which Mercury, the Moon and Mars come in take at most 7 to 8 ms, 7 to 10 before, and the maps are there as soon.
- **One planet's missing file was told of at every planet,** and the maps stayed on the card after one left the belt. Both are mended.
- **All nine maps were made again.** The other eight came out the same to the byte. The picture above has the new Mercury.
- **Saturn has another map and another light since,** on `claude/saturn-planet`: [its own note](saturn-planet.md).

## What it does not show

- Only Zach can say whether it is gorgeous.
- Mars' colours are by eye. No measurement stands behind them.
- Closer than about two radii the maps are softer than the screen, Jupiter most: its source has 3,600 pixels.
- No long shadows of mountains, and round outlines.
- **One lost graphics card, cause unknown.** The first start of the window on built-in graphics, at 04:46:42 with 200,000 asteroids, stood still a second into its flight to Earth. Windows logged a timeout of the AMD driver (event 141) at 04:47:12. Some 15 starts since, ten of them in a row with the final build, went well. The same event is in the log at 00:23 and 01:03, before any of this was drawn, and at 04:32, while my tests ran there and passed. Another session tested on that card too. No single upload is long, and no frame here took half a second. That does not clear the shader. The [release checklist](../../docs/RELEASE-CHECKLIST.md) asks for ten starts.
- **One test of the belt's window fails now and then,** `the_mass_slider_changes_nothing_by_itself`, also without this work.

**Check it.** `cargo test --release -p cosmos-reference turning`, `cargo test --release -p cosmos-viewer planet_`. Pictures: `COSMOS_PICTURES=DIR COSMOS_SHOTS="Earth,50,12,4.4" cargo test --release -p cosmos-viewer pictures_of_the_planets -- --ignored` (degrees east of noon, latitude, radii). Times: `cargo test --release -p cosmos-viewer frame_times_past_each_planet -- --ignored --nocapture`. The window: `cosmos-viewer --belt 1000000 --belt-at 1:fly=earth`, with the folder `maps` beside the program.
