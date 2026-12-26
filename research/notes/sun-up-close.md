# The Sun up close, on a graphics card

23 December 2026 · Claude · `claude/sun`, from `claude/flight-design` at 2e11fc5 · exploratory (Tier 2), no accuracy claim · for [ADR-055](../../decisions/ADR-055.json) and step 2 of [the design](../../docs/FLIGHT.md)

**Question.** Can the trial's Sun be drawn live, with one sample a pixel, in 3 ms at 1080p on an RTX 5060 Ti, without shimmer, seams or jumps, and does it still look alive?

**Earlier work.** [The trial](flight.md), on the processor: nine samples a pixel and some 26,000 operations each. Its pictures are what this was measured against.

**What I did.** Shaders in `shaders/cosmos-sun`, host in `crates/cosmos-viewer/src/sun.rs`, a window to look around in: `cosmos-viewer --sun`. How it works is in ADR-055. Tests in `src/sun/tests.rs` measure the pictures. Stills and times:

```sh
cargo test --release -p cosmos-viewer sun -- --nocapture
cargo run --release -p cosmos-viewer --example sun_still -- full OUT.png 1920 1080 time=300
VK_LOADER_DRIVERS_SELECT='*amd*' ...     # the graphics built into the Ryzen, for one process
python research/notes/sun-pictures.py FOLDER docs/images/sun-beside.jpg
```

![Left the trial, right the card](../../docs/images/sun-beside.jpg)

[The flight from a dot to the surface, 26 seconds](../../docs/media/sun-flight.mp4), drawn on the built-in graphics with the fine grade, slower than live.

**What I saw** ([output](sun-up-close-results.txt)).

| 1080p, ms a frame, with painting ahead and the light that spreads | RTX 5060 Ti | Ryzen 7 9700X, built in, all pixels | The same, coarse: surface in 0.4 of the pixels along each side |
|---|---:|---:|---:|
| The whole disc | 1.9 | 27 | 16 |
| Fills the screen, 1.9 radii from the middle | **2.0** | 47 | 18 |
| At its edge, with loops | 1.7 | 23 | 17 |
| A spot from 74,000 km | 1.8 | 27 | 14 |
| Half a Sun | 1.8 | 30 | 15 |
| Wolf-Rayet | 0.7 | 27 | 10 |

The page guessed 1 to 3, and 10 to 20 for the small chip. On the RTX 1.2 of the 2.0 ms are painting ahead. The built-in graphics always get the slow grade: maps a quarter as large, fewer loops, half the sheets of a cloud. Which grade a card gets follows from how long it takes to paint the noise at the start (5 ms against 30 to 50), and the window gives the surface fewer pixels while a frame takes more than 11 ms.
| | The page | Measured in the picture, by a test |
|---|---|---|
| Darker edge | Allen's curve at 550 nm | Within 0.04 of it everywhere |
| Grains | 500 to 2,000 km, light varies by 15%, 5 to 10 minutes | 1,060 km, 14%, likeness 0.62 after 5 minutes and 0.14 after 20 |
| Spots, light over that around them | 13% at 4,100 K, 22% at 3,150 K on half a Sun | 15% and 26% |
| A camera that moves by a quarter of a pixel | No shimmer | Squares of 8 pixels change unevenly by 0.14% or less on average, 3.4% at most |
| One frame to the next | No jumps | The largest change is 1.1 times the usual one, over 4 minutes, flares left out |

- **The gold shines only after the temperatures.** The first pictures looked like leather: right darkening, no glow. The temperatures were left as they are. What comes after them was changed: light goes with the power 1.4 of what it should be, a place that is hotter or cooler differs more in colour (power 1.9), and the middle of the disc is shown 2.7 times as bright as in the trial, or 1.4 times when one is close. With "as the eye sees it" none of that applies.
- **Two faults that no still showed, but the tests did.** Fibrils that vanished at once every few minutes, because their pattern changed in between two painted moments. And a map one moment too old after a jump in time, from a sum that wrapped round.
- **What did not work besides.** Grains with sharp cracks (dried mud), and with corners (cut stones): grains are now round cushions, and lanes are widest where three meet. Fibrils sampled further apart than the noise is wide (rows of beads). Clouds in one brightness before the star and beside it. Sheets of a cloud seen from their edge (hard lines). Spot detail finer than a pixel (it flickered by 5%).
- **Flares** were not asked for. Two ribbons move apart on the ground while loop after loop lights up above, one flare every 80 minutes of the star's time, most of them small. The line about what is drawn names them.

**What it does not show.** Whether it looks alive when one flies oneself: only Zach can say. They have seen the stills. The window was tried on the built-in graphics only, by a script, without a hand on the mouse. Other cards than these two. A star beside belt and ring. The numbers for shimmer and jumps are of small pictures (384 and 192 pixels wide) with coarse maps, where a pixel covers more than on a screen.

**Next.** The flight calls it, see the top of `sun.rs`. Spots, loops and clouds never move or change places; on a real Sun a spot lasts days to weeks, which is hours here.
