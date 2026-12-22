# A real night sky

**Zach approved the download on 21 December 2026, knowing that the catalogue states no licence. The star table and its tests are built; the stars are not drawn yet.** The plan replaces the viewer's invented stars with the 9,096 stars of the Yale Bright Star Catalogue, turned so that the ring lies in Saturn's true ring plane. It changes the picture only, never the physics.

**Downloaded:** `catalog.gz` (573,921 bytes) from [Harvard's VizieR mirror](https://vizier.cfa.harvard.edu/ftp/cats/V/50/catalog.gz) and `ybsc5.gz` from [Harvard's telescope data centre](http://tdc-www.harvard.edu/catalogs/bsc5.html). They are identical, byte for byte. The hashes are in [STARS.md](../crates/cosmos-viewer/assets/STARS.md).

## 1. Which catalogue

**Chosen: Bright Star Catalogue, 5th revised edition (preliminary), Hoffleit and Warren 1991**, [CDS number V/50](https://vizier.cfa.harvard.edu/ftp/cats/V/50/ReadMe). It has 9,110 entries, of which 9,096 are stars: 8,404 of them at magnitude 6.5 or brighter, the faintest at 7.96. Each has a J2000 position and a V magnitude, and all but 310 have a B−V colour.

- **Licence: none is stated.** The ReadMe has no copyright notice or terms. [NASA's HEASARC](https://heasarc.gsfc.nasa.gov/W3Browse/star-catalog/bsc5p.html) offers its copy for scientific research and warns that Yale or the authors may still hold rights. [NASA's data portal](https://data.nasa.gov/dataset/bright-star-catalog) labels that same copy a US government work, which HEASARC's own note does not support.
- **Why use it anyway.** We publish only measured facts (position, brightness, colour) in our own format, without the notes or the original file. My reading is that US copyright does not cover such facts, and that the EU's 15-year database right would have run out. This is not legal advice.
- **Credit to show:** "Star data: Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991), via VizieR, CDS Strasbourg." STARS.md, beside the table, carries this and says that our MIT licence does not cover it. The app and its download should show the credit too.
- **Why Harvard's mirror:** the main CDS site is partly offline after a [security incident](https://cds.unistra.fr/). Two matching copies from separate Harvard servers, one dated 2012, make a changed file unlikely.

| Alternative | Licence at the source | Why not |
|---|---|---|
| [Hipparcos](https://www.cosmos.esa.int/web/hipparcos/catalogues), [Gaia](https://www.cosmos.esa.int/web/gaia-users/license) | CC BY-NC 3.0 IGO | Non-commercial, which conflicts with MIT |
| [HYG 4.2](https://www.astronexus.com/projects/hyg) | CC BY-SA 4.0 | Share-alike, and it contains Hipparcos |
| [d3-celestial](https://github.com/ofrohn/d3-celestial) stars | BSD-3-Clause | Made from a Hipparcos compilation, so BSD may not be theirs to give |
| [SKY2000 v5](https://vizier.cfa.harvard.edu/ftp/cats/V/145/ReadMe) (NASA Goddard) | None stated | 31 MB, and no clearer than the chosen one |
| [Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing) | CC0 | See below |

**Wikidata was the fallback, for its explicit licence.** It lists 8,970 entries with Bright Star numbers, 8,728 of them with a V magnitude. Its positions look like Gaia's, so the CC0 label may not settle the matter, and the data needs cleaning: Tycho's supernova is in there at magnitude −4.

## 2. Turning the sky

In the engine, z is the ring's normal and tracers orbit anticlockwise seen from +z, so **+z is Saturn's north pole**: right ascension 40.589°, declination 83.537° (J2000). The source is the IAU 2015 report ([doi:10.1007/s10569-017-9805-5](https://doi.org/10.1007/s10569-017-9805-5)), read from NASA's [pck00011.tpc](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc). The pole drifts 0.036° a century or less, which we can ignore.

The pole leaves one free choice, the turn about z. The viewer's sun stands 12.46° above the ring, and Saturn last had that in **late November 2022**. Using that date puts the real sun direction (in Leo) exactly where the viewer's sun already is, so lighting and stars agree. World = R × J2000 direction, with rows:

```
x  (-0.535464, -0.837650,  0.107802)
y  ( 0.840221, -0.541276, -0.032386)
z  ( 0.085479,  0.073236,  0.993645)
```

**The check: Delta Octantis (magnitude 4.3) must lie 0.45° from −z.** It is [known as Saturn's southern pole star](https://en.wikipedia.org/wiki/Delta_Octantis), and the catalogue puts it at 0.449°, nearer than any other star. The north has no bright pole star: the nearest is HR 965 (magnitude 5.6) at 1.86°, and Polaris is 5.7° away.

A mirrored sky would pass that check, so the test also needs (Betelgeuse × Rigel) · Sirius = +0.126; a mirrored sky gives −0.126. As a separate check of the pole and the sun, the same sums put Saturn's last equinox at 2025.34, two days from [NASA's 6 May 2025](https://science.nasa.gov/uncategorized/hubble-captures-the-start-of-a-new-spoke-season-at-saturn/).

Ignored: star motion since 2000 (under two pixels for the fastest star, HR 4550) and the view from Saturn instead of Earth (far below a pixel).

## 3. Light and colour

**Brightness.** True light is 10^(−0.4 V), a range of 1,500 to 1 from Sirius to magnitude 6.5. I would compress it: peak light = 0.9 × 10^(−0.28 V). At the default exposure of 1.3 and the current tone curve, the display values out of 255 are:

| Magnitude | −1.46 (Sirius) | 0 | 2 | 4 | 6 | 6.5 |
|---|---|---|---|---|---|---|
| True ratio | 244 | 204 | 112 | 47 | 15 | 10 |
| **Compressed** | **236** | **204** | **139** | **81** | **43** | **36** |

Today's invented stars run from 24 to 205, so the tone curve can stay as it is. Sirius stays just below clipping. The factor 0.28 is a first guess to tune by eye.

**Colour.** B−V gives a temperature ([Ballesteros 2012](https://arxiv.org/abs/1201.1809)), then a black-body colour in linear sRGB, scaled to equal luminance so that colour does not change brightness. For example, B−V 0 gives (0.87, 0.99, 1.44) and 1.5 gives (1.46, 0.92, 0.48). The 310 stars without B−V get the median of their spectral class. A few carbon stars go up to 5.74, beyond what the formula was made for, so B−V stops at 3.

**On screen:** "Star positions and colours are from a catalogue; faint stars are brightened." The haze band stays decoration, but would move to the Milky Way's true plane: its normal becomes (0.680, −0.637, 0.364).

## 4. What the repo holds, and the cost

- `crates/cosmos-viewer/assets/stars.bin`: 8 bytes a star (direction in 4, V in 2, B−V in 2), **72,768 bytes**, in J2000 so that the turn stays in code. Directions are within 0.0035°, a tenth of a pixel.
- `crates/cosmos-viewer/examples/star_table.rs`: reads the unzipped catalogue, checks its SHA-256 and writes the table. It adds `sha2` to the viewer for development only, a crate the workspace already used. The catalogue itself stays out of the repo.
- `crates/cosmos-viewer/src/stars.rs`: reads the table, turns the stars and gives each its light and colour, 291,072 bytes for the GPU, once at startup. The viewer does not use it yet.
- Tests, in the same file: the two checks in section 2, the turn against the pole and the viewer's sun, the star count, the table's hash and the colours above. `tests/stars.rs` runs them until `main.rs` has `mod stars;`.
- **Still to do:** two shaders and one pipeline. Each star is a small quad about 7 pixels wide, drawn right after the sky, and `sky_fs` loses its two invented star layers.

**Expected cost: under 0.02 ms at 1080p, an estimate.** About 500 stars are in view, covering some 24,000 pixels, about 1% of the frame. For scale, the whole scene with a million ring sprites takes 0.89 ms. Dropping the invented stars saves some work on every pixel. Measure before and after.

## 5. Constellation lines and names

**Lines are worth adding later, off by default.** They make the sky recognisable for very little data. Use d3-celestial's `constellations.lines.json` (27,136 bytes, [BSD-3-Clause](https://github.com/ofrohn/d3-celestial/blob/master/LICENSE)), which needs its copyright notice kept. Its author based it on the IAU's charts; the [IAU's web images and texts](https://www.iau.org/Iau/Iau/Copyright.aspx) are CC BY 4.0, so credit the IAU too. Avoid [Stellarium's Western set](https://github.com/Stellarium/stellarium-skycultures/blob/master/western/description.md): it is CC BY-SA.

**Names: only about 20 bright stars, typed in by hand.** Single names are facts and need no data file. Full name lists add clutter and another licence to check.
