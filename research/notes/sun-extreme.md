# The Sun in "Extreme", and three films of it

23 December 2026 · Claude · `claude/sun-extreme`, from `claude/sun` at ed42cdd · exploratory (Tier 2), no accuracy claim · for [ADR-062](../../decisions/ADR-062.json)

**Question.** Can a grade above today's make a clip of the Sun that people do not believe is formulas, in 10 ms at 1440p on an RTX 5060 Ti, without touching the grades there are?

**Earlier work.** [The Sun up close](sun-up-close.md), whose map, grains, spots and paths of loops and clouds this uses.

**What I did.** Shaders `extreme.rs` and `camera.rs` in `shaders/cosmos-sun`, host `sun_extreme.rs`, films `sun_film.rs`. Everything from formulas. How it works is in ADR-062.

```sh
cosmos-viewer --sun                     # X: Extreme, B: an eruption at the edge
cosmos-viewer --sun-film eruption --film-set folder=target/film    # also: ground, arrival. Needs ffmpeg, goes on where it stopped
cargo run --release -p cosmos-viewer --example sun_extreme_still -- ground 3 OUT.png 1920 1080 samples=8 time=150
cargo test --release -p cosmos-viewer sun
```

![Left today's finest grade, right Extreme](../../docs/images/sun-extreme.jpg)

## What is real, and what is not

| | Real | Here |
|---|---|---|
| **Drops that fall along loops** | [70 km/s on average, less than free fall, 310 km wide and 710 km long](https://arxiv.org/abs/1112.0656) | 70 km/s at most, started by 125 m/s². Wider, as a pixel is |
| **Eruption** | [250 to 3,000 km/s; a wound-up rope of field that tears loose, with a prominence in it](https://www.spaceweather.gov/phenomena/coronal-mass-ejections) | A rope that grows by a formula: 20 km/s for four minutes, then 450. How it is wound, torn and lit is made up |
| **Pieces under it** | Fall back with 274 m/s² | Every piece flies freely with that pull |
| **Clouds** | [Threads 210 km wide](https://iopscience.iop.org/article/10.3847/1538-4357/ad813c) | As high and long as before. Threads some five times too wide |
| **Bright points** | [Hours](https://www.aanda.org/articles/aa/full_html/2023/10/aa46312-23/aa46312-23.html) | Minutes |
| **Corona, loops** | [A millionth of the disc's light](https://en.wikipedia.org/wiki/Solar_corona), and mostly in ultraviolet | Far too bright, in the colour of the rest |
| **Spots** | [Days to weeks](https://solarscience.msfc.nasa.gov/feature1.shtml) | Grow and shrink by a tenth in 10 to 25 hours, with another outline after four |

A click on the name says it in short.

## What I saw

| RTX 5060 Ti, 2560 x 1440, one sample a pixel, ms a frame | Painting ahead | Gas | Surface, corona, loops | Camera | All |
|---|---:|---:|---:|---:|---:|
| The whole disc | 0.3 | 2.4 | 2.0 | 0.2 | **5.0** |
| An eruption, 11 minutes old | 0.3 | 4.5 | 1.2 | 0.2 | **6.4** |
| Low before loops | 0.3 | 2.1 | 6.4 | 0.2 | **9.0** |
| A cloud at the edge | 0.3 | 2.5 | 1.2 | 0.2 | **4.3** |
| Spots from 260,000 km | 0.3 | 1.3 | 4.1 | 0.2 | **6.0** |

A window takes a second sample a pixel where both fit into 11 ms, and less of the gas where one does not. In a real window, by a script:

| RTX 5060 Ti, ms a frame of the card's time, frames a second | 2560 x 1440 | 1920 x 1080, two samples |
|---|---:|---:|
| The whole disc | 5.6, 161 | 8.8, 108 |
| Low before loops and a cloud | 6.9, 133 | 9.0, 110 |
| An eruption | 5.6, 145 | 6.8, 148 |
| Straight down from 240,000 km | 6.5, 139, two samples | 3.5, 220 |
| Among clouds, 38,000 km up | 9.1, 104, two samples | 5.5, 165 |

The grade that `sun.rs` measures at the start came out as the coarse one on the RTX when the card was busy just then (noise in 15 to 78 ms instead of 4 to 6). Extreme now paints finely on every card of its own. Today's grades still have that fault.

| | Today's grades | Extreme, one sample a pixel |
|---|---|---|
| Edge as dark as Allen's curve, eye's view | Within 0.04 | Within 0.04 |
| A camera that moves by a quarter of a pixel: squares of 8 pixels change unevenly by | 0.15% or less on average, 3.1% at most | 0.23%, 8.2% |
| The same time gives the same picture, a number in every pixel | Yes | Yes, also in an eruption |

Six stills of today's grades from before and after are the same files to the last byte.

**What did not look good and was dropped or changed.**

- **Clouds told apart by the way along them,** kept in 16 bits: rows of dots. They now use the place itself.
- **Steps that begin at a random place.** After the first long step all lines of sight stood in a row again and wove a pattern. Now each looks at a random place within every step.
- **The far side of the rope as sharp as the near one:** the two are wound against each other and looked like cloth. Fine threads are only on the near side.
- **Finer noise** (192 to 320 texels a side): no difference to be seen, half as slow again.
- **Pieces that fly to all sides** like fireworks. Few and steep ones are left, and the arch is what one looks at.
- **A front ahead of the eruption** with rays in it looked like a jellyfish. A faint rim is left.
- **Loops only as soft veils:** prettier close by, but today's crisp threads were better. Now both. In 4K the veils had a cut at the top of the loop, where the streams from both feet met: they fade there now.
- **Loops inside a rising arch** looked like hair. The rope now pulls the high ones open, as real ones do, and low ones light up under it.
- **Samples of earlier frames** used again were not tried: the same time would no longer give the same picture.

**Films.** Rendered with the game's shader, not live: 3840 x 2160, 60 frames a second, 14 samples a pixel, shutter open for half a frame. A second of film takes 5 to 27 seconds. X takes [60 frames a second, 4:2:0, closed groups of pictures and 512 MB from everybody](https://docs.x.com/x-api/media/quickstart/best-practices), and shows 1080p only to subscribers and 720p to others. Its help pages could not be read by a program; other sites name 140 seconds. Each clip has 13 to 15.

**What it does not show.** How it feels to fly there: nobody has yet. Half a Sun has the grade too and passes the tests, but its look was not tuned. The window was tried by a script, without a hand on the mouse.

**Next.** Zach looks at the clips. If the grade stays: a key that films what one sees, from the window's own camera.
