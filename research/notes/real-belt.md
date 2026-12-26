# Every known asteroid, where it is

23 December 2026 · Claude · `claude/real-belt`, from `claude/flight` · exploratory (Tier 2), no accuracy claim · for [ADR-057](../../decisions/ADR-057.json) and sections 4 and 6 of `docs/SOLAR-SYSTEM.md` on `claude/solar-system`

**Question.** Can the belt open with every known asteroid where it is today, and how far from the truth are they, at the start and later?

**Earlier work.** The belt was made up: gaps and clouds put in by hand, with some 7 times too many of Jupiter's companions ([orbit-kernel.md](orbit-kernel.md)). Planets stand by date since [the flight](flight-build.md).

## What was fetched

From the [Minor Planet Center](https://www.minorplanetcenter.net/iau/MPCORB.html), once, with a client name that says nothing about Zach:

| | |
|---|---|
| File | MPCORB.DAT.gz of 22 December 2026, 12:47 UTC, 95,732,633 bytes, 325 MB unpacked |
| Checksums | in [ASTEROIDS.md](../../crates/cosmos-viewer/assets/ASTEROIDS.md) |
| Terms | [Data files may be passed on if the source is named](https://www.minorplanetcenter.net/iau/WWWPolicy.html). The file's own header allows programs to ship it if that header, the credit and the way to a newer copy go along: [KNOWN-ASTEROIDS.txt](../../packaging/KNOWN-ASTEROIDS.txt) |
| Also | Positions of 34 asteroids from [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/), one request each, 10 s apart, and diameters from [JPL's database](https://ssd-api.jpl.nasa.gov/doc/sbdb_query.html) in three requests |

**Which are shown: 1,462,378 of 1,602,935.** The Minor Planet Center gives each orbit [a class from 0 to 9](https://www.minorplanetcenter.net/iau/info/UValue.html): how far it may be off along its orbit after ten years. An orbit is shown if

1. its class is 6 or better, so that its size is known to half a percent, and
2. by that class and the day it was last seen, it is at most 1° off today. That is three pixels where the belt opens.

| Left out | |
|---|---:|
| Class 7, 8, 9: seen for some days or weeks | 44,436 / 45,767 / 34,090 |
| No class: a few nights long ago, or how oval it is was guessed | 1,795 |
| Lost: could be more than 1° off | 14,469 |

## Brought to one day

The elements are of 9 June 2026. From there to 23 December each orbit goes with the pull of all eight planets, in steps of two days that are cut up to 64 times near a planet. Half the step moves half of them by 0.5 km, 99% by less than 2 km, and one of 29,248 by 410 km.

The file then has 1/size, the oval, the tilt and the place in whole numbers, sorted by size, with an arithmetic coder: **14.8 MB, 10.1 bytes each**. The rounding moves half of them by up to 5,400 km and 99% by up to 13,200. That is a five-hundredth of a pixel where the belt opens. One more digit for all would cost 0.9 MB.

A run that starts on a later day brings them there while it loads, in steps of 16 days. With six threads on a busy PC that took 1 second for the file's own day, 3 for a year later and 10 for five. Ceres, Vesta and Eros are then within 3,000 km of JPL's places in December 2031.

## How far off

24 drawn by lot, and ten well-known ones, against JPL Horizons. The lot took 8 from class 0, which has 79% of all, and 16 from the worse ones, so the whole belt is better than this. Kilometres:

| | Half are nearer | 9 of 10 | Farthest |
|---|---:|---:|---:|
| Brought to 23 December 2026 | 750 | 222,000 | 9,100,000 |
| As the file has them | 4,900 | 222,000 | 9,100,000 |
| After 1 year of a run | 7,900 | 1,150,000 | 16,800,000 |
| 5 years | 11,800 | 1,700,000 | 32,400,000 |
| 10 years | 23,000 | 1,200,000 | 51,900,000 |
| 30 years | 120,000 | 4,400,000 | 148,000,000 |

A pixel where the belt opens is 2.4 million km.

- **Well-known ones are right to some 100 km** when they are brought to the day; the rest of the first line is what the two institutes disagree about. Ceres 50, Vesta 70, Eros 40, Apophis 83, Pluto 2,848.
- **Badly known ones can be far off, and a class is no promise.** 2026 RL54, class 3, is 9 million km from where JPL has it, four pixels at the start. 2018 GT39, class 0, is 600,000 km off.
- **A run drifts by about 2,000 km a year.** Before I measured from the middle of the inner planets it was about 12,000: an asteroid's speed from the Sun holds the 0.1 m/s with which the Sun goes round because of Earth and Venus, and those pull at nothing in a run.
- **What passes Earth goes wrong.** Apophis is 4,000 km off after one year and 290 million after five: on 13 April 2029 it passes Earth, which turns its orbit, and in the program it does not. The screen says so at Apophis.

**So:** as long as nothing is thrown, nine in ten are where they should be to a pixel of the opening view for ten years. After a star has passed, their places are this program's.

## What it shows

![Sizes of the orbits](../../docs/images/real-belt-gaps.svg)

*From the file itself; [script](real-belt.py). Nobody put the gaps in.*

| | |
|---|---|
| Gaps at 3:1, 5:2, 7:3, 2:1 | 1, 4, 28 and 1% of the asteroids that the fuller side has |
| Jupiter's companions | 9,400 ahead of it, half within 62.2°, and 5,739 behind, 61.5°. That is 1.64 to 1; [Szabó and others 2007](https://arxiv.org/abs/astro-ph/0703026) found 1.6 ± 0.1 |
| Hildas | 6,600, and the cut edge of the made-up ones is gone |
| Beyond Neptune | 4,290, with two holes in their ring. They are probably ours: in front of the Milky Way they are hard to find |
| Closest to the Sun nearer than 1.3 au | 20,500 |

![The real belt](../../docs/images/real-belt.jpg)

*The opening view a year on; from above; from among them; out to Pluto; Ceres; ten years on, after a thrown star. Drawn on the built-in graphics.*

**The look.** As much light as the made-up belt would make one white ring, so it gets 0.6 of that. Large asteroids are brighter: by 0.45 of the difference in magnitudes, because in truth Ceres would outshine most by a million. Then some thousand stand out of the dust, and among them one sees a starry sky.

**Forty with a name** are drawn as balls of their true diameter and can be flown to: Ceres, Vesta, Pallas, Hygiea, Pluto and Eris are marked from afar, the others are in a list and show from 1.3 au. They step on the processor in f64, because the card's f32 is good to some 100 km. After 60 steps, ten years, the same asteroid is within 700 km on the card and on the processor.

## Checks

**On an RTX 5060 Ti** (driver 621.47), the program with the planets' maps merged in, `d7177a4`:

- **The same bits,** with all real asteroids and nine years of 208 steps: live, back to year 3 and to the start and on again, and replayed from the file. A star is thrown and Saturn is moved on the way. The named ones too. Longer runs may differ in some last places, as [every belt's](belt-replay.md).
- **The made-up belts keep their bits:** their tests and those of their files are the old ones, and pass.
- **Frame times** of the fixed flight, ms, 1600 x 960, 2,420 frames, on a PC that was also compiling. Median / 95% / longest:

| | Known, 1.46 million | 10 million made up | 50 million made up |
|---|---:|---:|---:|
| To Earth | 3.2 / 10.5 / 25 | 3.6 / 9.7 / 27 | 9.5 / 22 / 56 |
| To Jupiter | 1.5 / 3.4 / 13 | 3.4 / 10.6 / 47 | 8.8 / 19 / 58 |
| To the Sun and down to it | 2.9 / 5.3 / 15 | 3.2 / 4.9 / 9 | 9.3 / 16 / 34 |
| Among the asteroids | 3.7 / 7.7 / 18 | 3.2 / 4.4 / 7 | 9.2 / 16 / 31 |
| With a thrown star | 3.2 / 10.4 / 695 | 3.8 / 7.2 / 261 | 12.9 / 33 / 245 |
| All | 2.3 / 6.8 / 695 | 3.2 / 7.1 / 261 | 9.5 / 26 / 245 |

- The single frames over 200 ms are programs that the card meets for the first time, one more body in the kernel among them. The flight's note had 70 at most; I do not know how much of the rest is the busy PC.
- **Hostile files:** any bit changed or any end cut off is refused, and 20,000 forged ones with a checksum that fits do no harm. The reader of the orbit file takes 200,000 damaged lines the same way.
- **One window test failed there,** of the mass slider. It did not wait for a seek to arrive and fails without these changes too; it is repaired, and passes in the second turn.

**On the graphics of a Ryzen 7 9700X** the kernel's tests, the belt's and the 44 of the window and the planets pass. The window ran at 16 to 38 frames a second there, on a PC that was compiling.

## What it does not show

- One file, 34 objects compared, one day of start.
- Which asteroid is badly known is not on the screen.
- What a point is: only named ones say.
- Comets, and copies to fill up 10 million.
- Diameters beyond Neptune are from Wikipedia's articles and good to a tenth. All are drawn as plain balls, also Kleopatra and Arrokoth, which look like bones.
- Whether it looks right to Zach.

**Check it.** `cargo test --release -p cosmos-reference known`, `cargo test --release -p cosmos-reference --test known_belt`, `cargo test --release -p cosmos-gpu --test known_belt`, `cargo test --release -p cosmos-viewer belt_mode`. The window: `cosmos-viewer --belt known`. Pictures: `COSMOS_PICTURES=DIR cargo test --release -p cosmos-viewer pictures_of_the_real_belt -- --ignored`.
