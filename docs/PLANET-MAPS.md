# Maps of the planets

23 December 2026 · Claude · for [ADR-056](../decisions/ADR-056.json), Saturn for [ADR-064](../decisions/ADR-064.json) · how they were built and what they cost: [all nine](../research/notes/planet-maps.md), [Saturn](../research/notes/saturn-planet.md) · moons since 24 December 2026 for [ADR-070](../decisions/ADR-070.json): [their note](../research/notes/moons.md)

The nine bodies one can fly to wear pictures that were taken of them. This page says where each is from, under which terms, and what was done to it. The program says the short form itself, one click away from each planet.

## Sources

Everything came from the archive that made it or keeps it, on 23 December 2026. Terms were read at the source before a file was used.

| Body | Source | Pictures from | Credit | Terms | Size |
|---|---|---|---|---|---:|
| **Mercury** | [MESSENGER, three filters, 665 m](https://astrogeology.usgs.gov/search/map/mercury_messenger_mdis_basemap_md3_color_global_mosaic_665m) | March 2011 to April 2015 | NASA, JHUAPL, Arizona State University, Carnegie Institution | The page: no access limits, "please cite authors". Public domain ([USGS](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits)) | 796.5 MB |
|  | [Heights from its pictures, 665 m](https://astrogeology.usgs.gov/search/map/mercury_messenger_global_dem_665m) | 2011 to 2015 | USGS; Becker and others 2016 | The same | 530.9 MB |
| **Venus** | [Magellan radar, coloured, 4.6 km](https://astrogeology.usgs.gov/search/map/venus_magellan_global_c3_mdir_synthetic_color_mosaic_4641m) | 1990 to 1992 | NASA, JPL, USGS | The page: "public domain", no use limits | 100.8 MB |
| **Earth** | [Blue Marble, December, 1.9 km](https://science.nasa.gov/earth/earth-observatory/blue-marble-next-generation/base-map/) | December 2004 | NASA Earth Observatory (R. Stöckli) | No copyright, credit asked ([NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/)). The page asks for "NASA Earth Observatory" | 23.9 MB |
|  | [Clouds: three VIIRS satellites, 18 pictures](https://nasa-gibs.github.io/gibs-api-docs/) | 22 September 2026, by the date line 23 | We acknowledge the use of imagery provided by services from NASA's Global Imagery Browse Services (GIBS), part of NASA's Earth Science Data and Information System (ESDIS) | "Full and open sharing", acknowledgement asked | 125.1 MB |
|  | [ETOPO 2022, 60 seconds of arc](https://www.ncei.noaa.gov/products/etopo-global-relief-model) | 2022 | NOAA National Centers for Environmental Information, [doi:10.25921/fd45-gt74](https://doi.org/10.25921/fd45-gt74) | [CC0](https://www.ncei.noaa.gov/access/metadata/landing-page/bin/iso?id=gov.noaa.ngdc.mgg.dem:etopo_2022), not for navigation | 466.0 MB |
|  | [Black Marble, 3 km, grey](https://science.nasa.gov/earth/earth-observatory/earth-at-night/maps/) | 2016 | NASA Earth Observatory (J. Stevens), Suomi NPP VIIRS data from M. Román | No copyright, credit asked ([NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/)) | 3.1 MB |
| **Moon** | [CGI Moon Kit, colour, 16,384 pixels](https://science.nasa.gov/svs/cgi-moon-kit) | 2009 on, made December 2025 | NASA's Scientific Visualization Studio (E. Wright); LROC WAC, Arizona State University | No copyright, credit asked ([NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/)) | 953.6 MB |
|  | [The same, heights by laser, 64 a degree](https://science.nasa.gov/svs/cgi-moon-kit) | as of spring 2019 | The same; LOLA | The same | 530.9 MB |
| **Mars** | [Viking, coloured, 925 m](https://astrogeology.usgs.gov/search/map/mars_viking_global_color_mosaic_925m) | 1976 to 1980 | NASA, JPL, USGS | The page: "public domain", no use limits | 797.9 MB |
|  | [MOLA heights, 32 a degree](https://pds-geosciences.wustl.edu/missions/mgs/megdr.html) | September 1997 to June 2001 | NASA PDS Geosciences Node; D. Smith and others 2003 | None stated on the page. No copyright, credit asked ([NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/)) | 132.7 MB |
| **Jupiter** | [Cassini, PIA07782, 0.1°](https://science.nasa.gov/photojournal/cassinis-best-maps-of-jupiter-cylindrical-map/) | 11 and 12 December 2000 | NASA/JPL/Space Science Institute | Any use, with credit ([JPL](https://www.jpl.nasa.gov/jpl-image-use-policy)) | 19.5 MB |
| **Saturn's clouds** | [Cassini ISS, 135 calibrated pictures](https://pds-rings.seti.org/cassini/iss/) | 23 April 2008; a strip 29 and 30 April 2010; north pole 28 March 2017; south pole 19 May and 27 August 2008 | NASA/JPL/Space Science Institute; NASA PDS Ring-Moon Systems Node | Data of NASA's missions: [CC0](https://science.data.nasa.gov/about/license) unless a file says otherwise, and none does | 520.1 MB |
| **The colours of Jupiter and Saturn; Uranus, Neptune** | [Hubble OPAL, 20 maps in single filters](https://archive.stsci.edu/hlsp/opal) | 11 December 2025; 14 September 2026 and 22 August 2024; 19 October and 31 August 2026 | NASA, ESA, A.A. Simon, M.H. Wong, as each file asks | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | 163.9 MB |

Together 5.2 GB. The full list with checksums is [at the end](#files).

**OPAL's page asks for this too:** "This work used data acquired from the NASA/ESA HST Space Telescope, associated with OPAL program (PI: Simon, GO13937), and archived by the Space Telescope Science Institute, which is operated by the Association of Universities for Research in Astronomy, Inc., under NASA contract NAS 5-26555. All maps are available at <http://dx.doi.org/10.17909/T9G593>." We changed them: colours worked out from single filters, gaps filled.

**Which way a body is turned** comes from the IAU's report of 2015, by [NASA's file of its numbers](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc).

**Saturn's ring** has [its own page](SATURN-RING.md).

**Left out,** because the terms were not clear or it is not from the archive: every site with ready-made textures. NASA's old cloud map of 2002 is no longer at NASA in a useful size.

## What was done to them

| Body | Measured | Ours |
|---|---|---|
| **Mercury** | Bright and dark, relief | Colour from two of the three filters, with the mean slope of Mercury's light put back (from memory: 4.3% at 430 nm, 7.4% at 750). The poles' colour is filled in |
| **Venus** | Size and tilt. Behind the switch: the ground by radar | The clouds. The radar map's colours are its makers' |
| **Earth** | Land, clouds, relief, lights, where there is water | The sea's colour by depth. Clouds are what is brighter than the ground should be; over ice there is no telling. A day begins and ends at the date line, so the next day's clouds take over west of it |
| **Moon** | Colour, relief | Nothing |
| **Mars** | Bright and dark, relief | All colours, by eye. The archive's map has dark ground as blue |
| **Jupiter** | Cassini's map | Each of red, green and blue made as strong as Hubble measured in 2025 for the whole planet. Then, because its light bands were still pale blue and Hubble finds them cream, 38% of what sets a place's colour apart from the mean was taken out, and 12% of the contrast, by eye. It is still stronger than Hubble's |
| **Saturn** | The clouds, down to some 160 km. The colour of each latitude, by Hubble. How its light falls off toward the edge and the night | **Clouds three times as strong as measured, belts and colours to the power 1.35. The real Saturn is paler and calmer.** Clouds finer than 160 km, only close by. A few gaps are filled from elsewhere at the same latitude, and close to the poles the clouds have no colour of their own |
| **Uranus, Neptune** | Light in four filters, as shares of sunlight | Colour as an eye would see it, worked out from the four. Filled in: Uranus south of 7° north, Neptune north of 22°. Contrast raised, as below. Neptune's spots and white clouds of 1989, as below |

**Light.** The Moon and Mercury throw light back as dust does ([McEwen 1991](https://doi.org/10.1016/0019-1035(91)90053-V), from memory), Jupiter, Uranus and Neptune by the rule that OPAL's maps were evened out with, Saturn [as Cassini measured it](../research/notes/saturn-planet.md#its-light). Relief is to scale and changes how bright a slope is. On Earth and Mars it throws no shadows and does not change the outline, and on Mercury neither. Each body is lit as a camera there would expose it, so the Moon looks as bright as Earth, and it is not.

**Earth is exposed for its clouds,** as on film: what is dark gets darker, so the sea is deeper than the eye would see it. Colours keep their tone.

**Earth's air** is drawn from what air scatters at sea level, once, and from what ozone takes away on long ways, which makes the dusk blue. Its height is to scale: a line two or three pixels wide when Earth fills the window. City lights are far too bright beside a day.

**Where a map begins** is read from each file that says it. The two of Mercury are not alike: its colours begin at 180° west and its heights at 0°. Marble, Moon Kit and MOLA say it on their pages or in a label. Cassini's Jupiter and Hubble's maps say it nowhere, so the longitudes of their clouds here are a guess. Saturn's clouds lie where they were on 23 April 2008. All have moved since anyway.

**Corrected on 23 December 2026:** before that, Mercury's relief lay on the wrong side of the planet and was twice too steep ([how that came](../research/notes/planet-maps.md#corrected-later)).

**Uranus and Neptune stand out more than they do.** Bands, cap and clouds are drawn to the power 1.8 and 2.6 of what Hubble measured against the mean, and close by there are faint streaks that are ours. The dots that Uranus' ring left along the equator are cut out.

**Neptune has its spots of 1989**, from numbers and not from a picture ([where from](../research/notes/small-worlds.md#neptune-as-voyager-saw-it)). They are raised like the bands, but only their darkness, not their tint. The Great Dark Spot was gone by 1994, and the card says so.

## Moons

Fetched on 24 December 2026, by the same rules. "USGS policy": the map's own page was not found, and the [general one](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits) holds, by which its data are in the public domain.

| Body | Source | Pictures from | Credit | Terms |
|---|---|---|---|---|
| **Mimas, Enceladus, Tethys, Dione, Rhea, Iapetus** | Colour maps of 2014, 200 to 250 m: [PIA18434 to PIA18439](https://science.nasa.gov/photojournal/) | 2004 to 2014 | NASA, JPL-Caltech, Space Science Institute, Lunar and Planetary Institute (P. Schenk) | [NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/): generally no copyright, credit asked |
| **Mimas** | Grey, 216 m, DLR, at [USGS](https://planetarymaps.usgs.gov/mosaic/Mimas/Cassini_DLR_Mimas.zip) | Cassini | NASA, JPL-Caltech, Space Science Institute, DLR | USGS policy |
| **Mimas** | [PIA12570](https://photojournal.jpl.nasa.gov/catalog/PIA12570), six pictures of the side with Herschel, 240 m | 13 February 2010 | NASA, JPL, Space Science Institute | NASA, as above |
| **Tethys, Dione, Rhea, Iapetus** | Grey, 154 to 783 m, USGS, to check where the colour maps begin | Cassini, Voyager | NASA, JPL, Space Science Institute, USGS | The pages: "public domain". Iapetus: USGS policy |
| **Enceladus** | Grey, 100 m, and heights, 200 m, USGS | Cassini | P. Schenk and W. McKinnon 2024 | The page: no access limits, "Please cite authors" |
| **Io** | Colour merged with grey, 1 km, USGS | 1979 to 2001 | NASA, JPL, University of Arizona, USGS | The page: "public domain" |
| **Europa** | Grey, 500 m, USGS | 1979 to 2000 | NASA, JPL, USGS (T. Becker) | The page: no limits on access or use |
| **Ganymede** | Grey, 1 km, and colour, 1.4 km, USGS | 1979 to 2000 | NASA, JPL, USGS | The page of the grey one: "public domain". Colour: USGS policy |
| **Callisto** | Grey, 1 km, USGS | 1979 to 2001 | NASA, JPL, USGS | USGS policy |
| **Triton** | Colour, 600 m, gaps filled, USGS | 25 August 1989 | NASA, JPL, USGS | USGS policy |

**Not taken:** measured shapes of Mimas, Tethys, Dione and Rhea lie at the PDS Small Bodies Node, whose server asks programs like the one that wrote this to stay away.

| Body | Measured | Ours |
|---|---|---|
| **Our Moon** | Heights, since today also for its outline and its shadows | Craters finer than its map |
| **Enceladus** | Bright and dark; heights wider than some kilometres | Finer heights, from light and shade. Colour toned down. No jets |
| **Mimas, Tethys, Dione, Rhea, Iapetus** | Bright and dark; the shape as three axes | **Heights, from light and shade in the pictures: right in shape, not measured.** Slopes are drawn up to 1.1 times as steep, by eye. Four tenths of the pictures' own light and shade stay in the colours, so ground under a high Sun is not bare. Great basins by numbers from the literature, from memory. **Where the pictures are smeared or have no shadows, craters up to 2.4° wide are made up** (8 km on Mimas, 32 on Rhea), as many as such ground has. Colours were infrared, green and ultraviolet: only what is redder or bluer is left, faintly. Mimas has one grey for all: its blue ended where its pictures do |
| **Europa, Ganymede, Callisto, Triton** | Bright and dark. Ganymede and Triton: where it is redder or bluer | Heights as above, slopes 1.25 times as steep, and craters made up likewise on Ganymede and Callisto (up to 110 km). What is brighter or darker than its surroundings is so by about twice as much as in the archive's maps, by eye after pictures by Galileo. Colours of Europa and Callisto by eye |
| **Io** | Bright, dark and colour | Colour toned down. Its ground is flat but for its shape |
| **Titan** | Its size | The haze and its blue layers, by eye after Cassini's pictures |
| **All** | | Craters and roughness finer than the map; steep walls are brighter |

**Triton:** Voyager saw a third of it sharply, a third coarsely, and the north not at all. Where there is nothing finer than some ten kilometres, low hills and spots are made up.

## Pluto, Vesta, Ceres, and the worlds without a map

Fetched on 25 December 2026.

| Body | Source | Pictures from | Credit | Terms |
|---|---|---|---|---|
| **Pluto** | [Grey and heights, 300 m, USGS](https://astrogeology.usgs.gov/search/map/pluto_new_horizons_lorri_mvic_global_mosaic_300m) | 14 July 2015 | NASA, JHUAPL, SwRI, LPI, USGS | USGS policy |
| **Pluto's colours** | [PIA11707](https://science.nasa.gov/photojournal/), for where it is red; [True Colors of Pluto](https://science.nasa.gov/resource/true-colors-of-pluto/), for how red | 14 July 2015 | NASA, JHUAPL, SwRI; the second: Alex Parker | [NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/): generally no copyright, credit asked |
| **Vesta** | [Grey, 74 pixels a degree](https://astrogeology.usgs.gov/search/map/vesta_dawn_fc_hamo_global_mosaic_60m), and [heights, 48](https://astrogeology.usgs.gov/search/map/vesta_dawn_fc_hamo_global_dtm_93m), DLR, at USGS | Dawn, 2011 and 2012 | NASA, JPL-Caltech, UCLA, MPS, DLR, IDA | The pages: no access limits, "please cite authors" |
| **Ceres** | [Grey, 20 pixels a degree](https://astrogeology.usgs.gov/search/map/ceres_dawn_fc_global_mosaic_400m), and [heights, 60](https://astrogeology.usgs.gov/search/map/ceres_dawn_fc2_hamo_global_dtm_137m), DLR, at USGS | Dawn, 2015 | The same | The same |
| **Shapes of Pallas, Juno, Hygiea, Psyche, Sylvia, Davida, Interamnia, Phaethon** | [DAMIT](https://astro.troja.mff.cuni.cz/projects/damit/) | Telescopes on Earth | J. Ďurech and others 2010, and the authors of each model | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Changed: laid over three axes and smoothed (`examples/small_shapes.rs`) |

| Body | Measured | Ours |
|---|---|---|
| **Pluto** | Bright and dark, heights where two pictures overlap, colours of six regions | The south beyond 38°, and hills where nothing was measured. The far side is blurred. Bumps on the smooth ice, which were noise, are levelled |
| **Vesta, Ceres** | Bright and dark, heights, three axes | The Sun's light and shade taken out of the pictures. One colour for each, as from Earth |
| **37 others** | Size, brightness, and of 29 the colour; of 28 also how long they are each way or their shape; the largest craters of Mathilde, Eros, Ida and Gaspra, two smooth seas and the four highest blocks on Itokawa, a boulder and a crater on Bennu | **The rest of the ground.** It is made in the program and is in no file. Lobes of some are set by eye, and Arrokoth's red is stronger than measured. Sources: [the note](../research/notes/small-worlds.md) |

**Where they are and how they are turned:** mean elements fitted to 5,004 places of [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/) from 1950 to 2099 (SAT441, JUP365, NEP098). Each shows its planet one side; its north is that of its orbit.

## The files

`maps/NAME.map` beside the program: six pictures on a cube as JPEG for each layer, and a checksum ([`planet_map.rs`](../crates/cosmos-viewer/src/planet_map.rs)). Small ones, 256 pixels a face, are in the program (`assets/planets-small.bin`, `assets/moons-small.bin`), and so are the eight shapes (`assets/small-shapes.bin`). They are not covered by this repository's MIT licence, but by the terms above.

| File | Holds | MB |
|---|---|---:|
| mercury.map | Colour and slopes, 2,048 pixels a face | 7.96 |
| venus.map | Radar, 1,024 | 1.86 |
| earth.map | Colour, slopes and clouds 2,048, lights and water 1,024 | 9.35 |
| moon.map | Colour and slopes, 2,048, heights 1,024 | 11.67 |
| mars.map | Colour and slopes, 2,048 | 5.03 |
| jupiter.map | Colour, 1,024 | 0.66 |
| saturn.map | Clouds, 2,048, colour, 512 | 1.99 |
| uranus.map | Colour, 1,024 | 0.16 |
| neptune.map | Colour, 1,024 | 0.23 |
| mimas.map | Colour and slopes 2,048, heights 1,024 | 7.89 |
| enceladus.map | Colour and heights 1,024, slopes 2,048 | 6.37 |
| tethys.map | Colour and slopes 2,048, heights 1,024 | 9.70 |
| dione.map | The same | 8.50 |
| rhea.map | The same | 10.55 |
| titan.map | One colour, for its dot | 0.01 |
| iapetus.map | The same | 7.86 |
| io.map | Colour 2,048, slopes 512, heights 128 | 1.66 |
| europa.map | Colour and slopes 2,048, heights 512 | 3.72 |
| ganymede.map | The same | 4.87 |
| callisto.map | The same | 6.64 |
| triton.map | Colour and slopes 2,048, heights 512 | 5.05 |
| pluto.map | Colour and slopes 2,048, heights 1,024 | 5.86 |
| vesta.map | The same | 6.33 |
| ceres.map | The same | 6.55 |
| **Together** | | **130.5** |

Their checksums are in [`maps.sha256`](../crates/cosmos-viewer/assets/maps.sha256), and the packaging script takes no others.

**To make them again,** put each file into a folder of its own under `RAW`, named as in the list below, and run

```sh
cargo run --release -p cosmos-viewer --example planet_maps -- RAW OUT
cargo run --release -p cosmos-viewer --example planet_maps -- RAW --small crates/cosmos-viewer/assets/planets-small.bin mercury venus earth moon mars jupiter saturn uranus neptune
cargo run --release -p cosmos-viewer --example planet_maps -- RAW --small crates/cosmos-viewer/assets/moons-small.bin mimas enceladus tethys dione rhea titan iapetus io europa ganymede callisto triton pluto ceres vesta
cargo run --release -p cosmos-viewer --example small_shapes -- RAW crates/cosmos-viewer/assets/small-shapes.bin
```

The tool refuses a file whose checksum is another. `--large` makes maps twice as sharp where the source is. Put these into the folder `maps`, or name their folder in `COSMOS_MAPS`.

## Files

| Folder | From | Bytes | SHA-256 |
|---|---|---:|---|
| mercury-color | https://planetarymaps.usgs.gov/mosaic/Mercury_MESSENGER_MDIS_Basemap_MD3Color_Mosaic_Global_665m.tif | 796,539,539 | `1f7af8fe53a02e46d9dca74b68b4eead8a451bf2578845a5a303a695bfd1c666` |
| mercury-height | https://planetarymaps.usgs.gov/mosaic/Mercury_Messenger_USGS_DEM_Global_665m_v2.tif | 530,934,581 | `defce776241dcaf44cb0f081ee508c17dbea28aa5a22880bf7a5e8c25f96cbea` |
| venus-color | https://planetarymaps.usgs.gov/mosaic/Venus_Magellan_C3-MDIR_Colorized_Global_Mosaic_4641m.tif | 100,762,261 | `6bfcd1ccaa79bad8b6d6943a86b6c77b65c7cf48a6ecbf900e429e334f584f43` |
| earth-land-dec | https://assets.science.nasa.gov/content/dam/science/esd/eo/images/bmng/bmng-base/december/world.200412.3x21600x10800.jpg | 23,931,114 | `b0ffc9d12205689aeaec66116bbae2c4c263fcd98a0cbadba8d5488567b53278` |
| earth-relief | https://www.ngdc.noaa.gov/mgg/global/relief/ETOPO2022/data/60s/60s_surface_elev_gtif/ETOPO_2022_v1_60s_N90W180_surface.tif | 465,969,062 | `9d27d4b8ea8e76977e2988bca667d7c8fa68b927355feffcddd6b4875a7fd08e` |
| earth-night-gray | https://assets.science.nasa.gov/content/dam/science/esd/eo/images/imagerecords/144000/144897/BlackMarble_2016_3km_gray.jpg | 3,064,569 | `3fbc8aae3529dc1ebfcf3aa9361bd3dfc11d19950a6af6d8ed2df61bd8b0134d` |
| moon-color-16k | https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/lroc_color_16bit_srgb_16k.tif | 953,573,340 | `b98fdc430a210018dbeb0da708af186b8e55bfe70d0275f1e901d92837999746` |
| moon-height-64 | https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/ldem_64_uint.tif | 530,934,146 | `0f40bce8b42864deddb6943a38474879e691d5b20647aa5e54c2612b23106499` |
| mars-color | https://planetarymaps.usgs.gov/mosaic/Mars_Viking_ClrMosaic_global_925m.tif | 797,888,177 | `5b3c6bea36cec0ec65b9ce5927db6b1c555c5fae60a227c774f9fcaecdf5bb33` |
| mars-height | https://pds-geosciences.wustl.edu/mgs/mgs-m-mola-5-megdr-l3-v1/mgsl_300x/meg032/megt90n000fb.img | 132,710,400 | `09ae1c0956afcdc869bd82c55993849f67c16ef0efe73f38cb1ea204c186ad8b` |
| jupiter-cassini | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia07/pia07782/PIA07782.tif | 19,456,427 | `f92ffc7a2fa0235c47ec8f1f168dd36bffeb6acc318292b237878a00a48cf7d9` |
| earth-clouds-NOAA20-2026-09-22/nw | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,572,890 | `f314abf28e09e8a00dc2ea4eaedf146150dea3a479af7d453756ef6608580ea7` |
| earth-clouds-NOAA20-2026-09-22/ne | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,055,820 | `1a15d5551e56c674088da6ae156888c49e457b801a7bc6378c920ca48401fa06` |
| earth-clouds-NOAA20-2026-09-22/sw | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,667,207 | `67fcdc7be7f37806f031db0b20842251179da5494b916fe0fe933d4a30ee5b6b` |
| earth-clouds-NOAA20-2026-09-22/se | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,620,879 | `abacbc1ac29c7c5b55abe007e1bba7a0ba616710f23b067ad218313ab189db8e` |
| earth-clouds-SNPP-2026-09-22/nw | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,454,078 | `1ef6f159acb4dcf45695905e61484c14c86dafae84469c6ff9a63e913c55f903` |
| earth-clouds-SNPP-2026-09-22/ne | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,991,768 | `f3bc2e35e7bde74b0f0a370774e3d6ec97256f0b9d37d4c415476367c5766b79` |
| earth-clouds-SNPP-2026-09-22/sw | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,549,338 | `302e551e24ae49a2c9544c304de6b17b21db8f692143dafbb58273b083a92bca` |
| earth-clouds-SNPP-2026-09-22/se | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,541,223 | `ba8958e390cf5947643f68b5f3495de5dfb5276509ee72836446da7314f3f31f` |
| earth-clouds-NOAA21-2026-09-22/nw | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,526,075 | `8f8cc30fa2620002cdea1d0053edccac8fc690b983cca1fe189196b6e02b25ce` |
| earth-clouds-NOAA21-2026-09-22/ne | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,071,394 | `09552d820e3702f9f3b8df19550c6607e42347deb53651011e87a16d60e4f7f0` |
| earth-clouds-NOAA21-2026-09-22/sw | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,631,254 | `06c5fbbadf935cbaf5fffe0f132c701815d804308e88bdf70b7b1def3e126db5` |
| earth-clouds-NOAA21-2026-09-22/se | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,678,249 | `7b7bf5bdb5b60401bc450d5a9696720a3c5b627950cc629348324dd118cae1aa` |
| earth-clouds-NOAA20-2026-09-23/ne | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,286,285 | `f5d1dae651e3dfa37731f59dbe2c4650a58c04c6f37eb6a5e3df1c648a390d5a` |
| earth-clouds-NOAA20-2026-09-23/se | GIBS WMS, `VIIRS_NOAA20_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,688,635 | `7f5d6c85d0a8a78898ef9d5a1e33ca99916485ef8885654616d327289c83f428` |
| earth-clouds-SNPP-2026-09-23/ne | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,161,679 | `7cdc17f6002384a3e14521258707b6fa2954975cc2ff4b5b4c6ec929bbd29fa1` |
| earth-clouds-SNPP-2026-09-23/se | GIBS WMS, `VIIRS_SNPP_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,659,661 | `50399b36ef67765effac4f2432ca07a834d30648f4f07ceaaf935ddc48a46014` |
| earth-clouds-NOAA21-2026-09-23/ne | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 7,237,302 | `1fbc6382cd8c8f912bc643083cdf932f2664a62b4fb7b7731dfffce041d4bda0` |
| earth-clouds-NOAA21-2026-09-23/se | GIBS WMS, `VIIRS_NOAA21_CorrectedReflectance_TrueColor`, a quarter of the Earth at 8192 × 4096 | 6,735,866 | `221122edb49b992e70fa04a103a3cb1bdfba6bff179d1fe426bf4cc204ba1055` |
| jupiter-hst-2025a-f395n | https://archive.stsci.edu/missions/hlsp/opal/cycle32/jupiter/hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f395n_v1_globalmap.fits | 25,925,760 | `7c524df5d3ebcadb202b2d8c63e59e0ae2ae555bf4eaf1c1c24d0d4d33b4687d` |
| jupiter-hst-2025a-f467m | https://archive.stsci.edu/missions/hlsp/opal/cycle32/jupiter/hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f467m_v1_globalmap.fits | 25,925,760 | `a64b462c8eb8aa5b034c2e63541ce63fc617cfc04cad1512e81fd9c000666fb7` |
| jupiter-hst-2025a-f502n | https://archive.stsci.edu/missions/hlsp/opal/cycle32/jupiter/hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f502n_v1_globalmap.fits | 25,925,760 | `ad018dd9c1e11dd040fad11e5e6c00e680841643b2ae2e3934fa387af75c2ef4` |
| jupiter-hst-2025a-f631n | https://archive.stsci.edu/missions/hlsp/opal/cycle32/jupiter/hlsp_opal_hst_wfc3-uvis_jupiter-2025a_f631n_v1_globalmap.fits | 25,925,760 | `376ebe3b3e25d1bf7a3968486c8952bd7e1a11e15504b74c4e9f6021e6f0a0bd` |
| saturn-hst-2026a-f395n | https://archive.stsci.edu/missions/hlsp/opal/cycle33/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2026a_f395n_v1_globalmap.fits | 6,485,760 | `63790f086f3d7ddbb9af2f4162554c55552a28f75788c18c4403e9e0bfd9f580` |
| saturn-hst-2026a-f467m | https://archive.stsci.edu/missions/hlsp/opal/cycle33/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2026a_f467m_v1_globalmap.fits | 6,485,760 | `9141e309620270569d5ea7aebef05e0983533780db57aff598a8310e091ae164` |
| saturn-hst-2026a-f502n | https://archive.stsci.edu/missions/hlsp/opal/cycle33/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2026a_f502n_v1_globalmap.fits | 6,485,760 | `fd89dbe5a6f0c7a6a0a7c69cb097828490d08f8f911310bfb20c37e1782913ae` |
| saturn-hst-2026a-f631n | https://archive.stsci.edu/missions/hlsp/opal/cycle33/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2026a_f631n_v1_globalmap.fits | 6,485,760 | `294350a13de4f013ddf16ba0811de2d9302a511ab98941fa91f82d6f0da6db70` |
| saturn-hst-2024a-f395n | https://archive.stsci.edu/missions/hlsp/opal/cycle31/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2024a_f395n_v1_globalmap.fits | 6,482,880 | `bd1f42fc89828ac0c79cee864f352e410b4f0a3b80249f434c72f57fbaabedf6` |
| saturn-hst-2024a-f467m | https://archive.stsci.edu/missions/hlsp/opal/cycle31/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2024a_f467m_v1_globalmap.fits | 6,482,880 | `2489aa3fac98741a703a864217caa20c813281a094c65318f40d529d3aed5210` |
| saturn-hst-2024a-f502n | https://archive.stsci.edu/missions/hlsp/opal/cycle31/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2024a_f502n_v1_globalmap.fits | 6,482,880 | `9ac6e010d71cc0120931b33dd8ab93bc236a25cac92cb66a8ce702ca4c8354b0` |
| saturn-hst-2024a-f631n | https://archive.stsci.edu/missions/hlsp/opal/cycle31/saturn/hlsp_opal_hst_wfc3-uvis_saturn-2024a_f631n_v1_globalmap.fits | 6,482,880 | `1b3d80e102621e64f666bafbac3bd11d3b07dfc925b6220e10308661891c9baa` |
| saturn-cassini | 135 pictures by Cassini, each with its checksum and where it was taken from, in [`saturn-pictures.txt`](../crates/cosmos-viewer/examples/natural/saturn-pictures.txt). `W1587629563_1_CALIB.IMG` is the file under `coiss_calib` in https://opus.pds-rings.seti.org/opus/api/files/co-iss-w1587629563.json, and belongs into a folder with the name of its observation | 520,120,320 | in the list |
| uranus-hst-2026a-f467m | https://archive.stsci.edu/missions/hlsp/opal/cycle34/uranus/hlsp_opal_hst_wfc3-uvis_uranus-2026a_f467m_v1_globalmap.fits | 1,045,440 | `bb7116fe19d16e9fd7d05a7a3268022d99a9bade4afc462f2181d217065ae381` |
| uranus-hst-2026a-f547m | https://archive.stsci.edu/missions/hlsp/opal/cycle34/uranus/hlsp_opal_hst_wfc3-uvis_uranus-2026a_f547m_v1_globalmap.fits | 1,045,440 | `93559b39bd23aa3cd83b3e44a598920fbc92ed45182097cdf6c5ba10889524e4` |
| uranus-hst-2026a-fq619n | https://archive.stsci.edu/missions/hlsp/opal/cycle34/uranus/hlsp_opal_hst_wfc3-uvis_uranus-2026a_fq619n_v1_globalmap.fits | 1,045,440 | `0d8d9b29d57b59da8df5653724b19cbf9c8e42a03c983c7b4ab253cb6c74a9f5` |
| uranus-hst-2026a-f657n | https://archive.stsci.edu/missions/hlsp/opal/cycle34/uranus/hlsp_opal_hst_wfc3-uvis_uranus-2026a_f657n_v1_globalmap.fits | 1,045,440 | `17ef070fe2844f3d798a4a415dd5c7ba8139f86d5343ee850bcc4c27259c244f` |
| neptune-hst-2026a-f467m | https://archive.stsci.edu/missions/hlsp/opal/cycle33/neptune/hlsp_opal_hst_wfc3-uvis_neptune-2026a_f467m_v1_globalmap.fits | 1,045,440 | `ab81fe3510c351691b632cc1979c0f16dd2aa8f692ad98b9e2a2ba31b29789a5` |
| neptune-hst-2026a-f547m | https://archive.stsci.edu/missions/hlsp/opal/cycle33/neptune/hlsp_opal_hst_wfc3-uvis_neptune-2026a_f547m_v1_globalmap.fits | 1,045,440 | `aa856b3833b0b3cdd1ba7e474c1c55eec6b28b57d65537141cd5e0be09a414a2` |
| neptune-hst-2026a-fq619n | https://archive.stsci.edu/missions/hlsp/opal/cycle33/neptune/hlsp_opal_hst_wfc3-uvis_neptune-2026a_fq619n_v1_globalmap.fits | 1,045,440 | `61336968753903bb6b89deb23cd42b049336f4c1244c68f9550e53d7cdf2a53c` |
| neptune-hst-2026a-f657n | https://archive.stsci.edu/missions/hlsp/opal/cycle33/neptune/hlsp_opal_hst_wfc3-uvis_neptune-2026a_f657n_v1_globalmap.fits | 1,045,440 | `a23dada9000bba139139bb141c033d7ced1d275dbc1930377759e214ef296418` |
| mimas-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18437/PIA18437.tif | 60,623,752 | `d83bbd210d4636709c1d125f50c2da4030f552fd518bade6ad71bbd80ac5dd64` |
| enceladus-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18435/PIA18435.tif | 382,146,464 | `ce5605473dc6005e6394bd2877626e5cd43400d7266453baf2b63c98ecf64208` |
| tethys-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18439/PIA18439.tif | 272,114,430 | `d3abc0734022c5cd8c26dedc902b8358a97b1e5bff4aa604d244d04112e80389` |
| dione-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18434/PIA18434.tif | 299,711,694 | `cc8d961e0eba4392a4dc51ad7705d96354a6019d72033fdefc86db77644ae341` |
| rhea-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18438/PIA18438.tif | 216,606,648 | `9df0ccc8163f521ecf53e3f94777722a1e6144732d5f6c33780c060a21f09f44` |
| iapetus-colour | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia18/pia18436/PIA18436.tif | 206,841,426 | `7cb905224d0800917ddbaab40ae672ff170cbed1001ef1d93f202c5b1a80c1ce` |
| enceladus-mosaic | https://asc-astropedia.s3.us-west-2.amazonaws.com/Enceladus/Cassini/Enceladus_Cassini_mosaic_global_100m_schenk2024.tif | 518,340,175 | `1738c5cf8e856c7ae262d858261af0fbb32503a68a524884d36194afb23afcc5` |
| enceladus-dem | https://asc-astropedia.s3.us-west-2.amazonaws.com/Enceladus/Cassini/Enceladus_Cassini_DEM_global_200m_schenk2024.tif | 129,613,723 | `7c08c46238cde6528c9143f0c667d42cd3bc6ac60c572595a7e6cad2d6775f91` |
| tethys-mosaic | https://planetarymaps.usgs.gov/mosaic/Tethys_Cassini_mosaic_global_293m.tif | 66,401,923 | `40723c3ebfaaa52a657827b37309bc84234811db1cf26a21d086e26aba2b3640` |
| dione-mosaic | https://planetarymaps.usgs.gov/mosaic/Dione_Cassini_Voyager_mosaic_global_154m.tif | 265,490,551 | `5c5d796c02e3c99fde5dd034e01dd1f25905699a4885843aed445ded955e08b5` |
| rhea-mosaic | https://planetarymaps.usgs.gov/mosaic/Rhea_Cassini_Voyager_mosaic_global_417m.tif | 66,401,915 | `ce537c3c93670a0d4ea5a64b99bffb76ff308727eb3eabeee0a38cf9f6f1abc7` |
| iapetus-mosaic | https://planetarymaps.usgs.gov/mosaic/Iapetus_Cassini_Voyager_mosaic_global_783m.tif | 16,612,487 | `eb8acdbed3af495102b6ec6d3efce1f03dc6bc39bb43323c23231ce590494d6e` |
| io-color | https://planetarymaps.usgs.gov/mosaic/Io_GalileoSSI-Voyager_Global_Mosaic_ClrMerge_1km.tif | 196,637,696 | `135f88cb645bfdb4e045b380971ab2ba14e230590c96c9c86cfe7310fda881ac` |
| europa-mosaic | https://planetarymaps.usgs.gov/mosaic/Europa_Voyager_GalileoSSI_global_mosaic_500m.tif | 192,777,263 | `a323f0c9ccb47d5af9902ea8297fe81f9a9708795645b80801f103c3f7c9a624` |
| ganymede-mosaic | https://planetarymaps.usgs.gov/mosaic/Ganymede_Voyager_GalileoSSI_global_mosaic_1km.tif | 136,844,537 | `c2c8d9506b8cf8f7a0a90d823d9052e91c8d9885cf7267fdce8de8216f4df888` |
| ganymede-color | https://planetarymaps.usgs.gov/mosaic/Ganymede_Voyager_GalileoSSI_Global_ClrMosaic_1435m.tif | 199,204,541 | `da47087e75bc530456d8206d5100ad3c687706353700b0cb44a8400957005a33` |
| callisto-mosaic | https://planetarymaps.usgs.gov/mosaic/Callisto_Voyager_GalileoSSI_global_mosaic_1km.tif | 114,640,717 | `e1f0bd2e0e05de605d067d6b5f5ededddaf31ca6c064562a1ca770f15a7dbaa3` |
| triton-color | https://planetarymaps.usgs.gov/mosaic/Triton_Voyager2_ClrMosaic_GlobalFill_600m.tif | 299,994,887 | `f20ed332e85df469725629b81d3a73ad026897fe561ec59d6245d249a09507db` |
| mimas-dlr | https://planetarymaps.usgs.gov/mosaic/Mimas/Cassini_DLR_Mimas.zip, in it `MI_170630_DLR_basemap_degrees.tif` | 16,612,354 | `d54ef02aa7b6eb95ba98903e80a60ea0bcadcdc941e68ff5401f0b0423e1ef8e` |
| mimas-herschel | https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia12/pia12570/PIA12570.tif | 4,004,230 | `c2ce1c6dc84c8f069fb6f06dcc43cbc4220f78921caeb7982a6c037b457f1904` |
| pluto-mosaic | https://planetarymaps.usgs.gov/mosaic/Pluto_NewHorizons_Global_Mosaic_300m_Jul2017_8bit.tif | 309,806,463 | `592b7fb0f88cafa0bedf9f33bb71e983952a250ee8577edf2abfe814b473356b` |
| pluto-dem | https://planetarymaps.usgs.gov/mosaic/Pluto_NewHorizons_Global_DEM_300m_Jul2017_16bit.tif | 619,512,743 | `259b3e962540285f9833b13b4ad28c6b38aadb68300a52d733990b4b8870a640` |
| pluto-color | https://images-assets.nasa.gov/image/PIA11707/PIA11707~orig.jpg | 1,428,736 | `e5a2717a8c8baaa580ab64b87ed5f30a9a1d91456538eb130b8ee6af6163a8e5` |
| vesta-mosaic | https://planetarymaps.usgs.gov/mosaic/Vesta_Dawn_FC_HAMO_Mosaic_Global_74ppd.tif | 356,659,263 | `e7a5dab2924ed590947230e70b11fd42e61e6582f94c01180ddb64b3a9f86ff4` |
| vesta-dem | https://planetarymaps.usgs.gov/mosaic/Vesta_Dawn_HAMO_DTM_DLR_Global_48ppd.tif | 597,266,585 | `a5d7b2a4101a31900b205ccfd12a4bdb84ad44bc5ac77de78dd89d6237bc5da8` |
| ceres-mosaic-20 | https://planetarymaps.usgs.gov/mosaic/Ceres_Dawn_FC_DLR_global_20ppd_Oct2015.tif | 27,280,830 | `920f65e7d0718c9f8d5e86783f35e0b466096251a8c1f2d01a7748a6d534c154` |
| ceres-dem | https://planetarymaps.usgs.gov/mosaic/Ceres_Dawn_FC_HAMO_DTM_DLR_Global_60ppd_Oct2016.tif | 466,647,217 | `81da73151b4353c03d7ca18fa85972d1cb9c8530b3c5496df9ade7cb75af1915` |
