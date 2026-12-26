# The rhythm of the Sun

25 December 2026 · Claude · `claude/sun-rhythm`, from `claude/release-0.4` at cacdc987 · exploratory (Tier 2), no accuracy claim · research, design, and what was built from it · after [the active Sun](sun-active.md), [ADR-062](../../decisions/ADR-062.json), [ADR-071](../../decisions/ADR-071.json)

**Question.** How does the light of the real Sun go up and down over minutes, hours and days, and what must ours do so that it looks alive?

## What follows for us

1. **We have it the wrong way round.** On the real Sun small things change slowly and the whole region jumps. Ours, by its formula, lets every bundle of loops swing by a factor of 5 each half an hour to an hour, for ever, and hardly ever lets a whole region stand out. In a real active region 1.6% of the area doubles or halves within 20 minutes; of our bundles 65% do. (Area against bundles: not quite the same thing, but the gap is far larger than that.)
2. **Calm is most of the time.** The light of a real region stays within 10% of its middle value for 94% of an ordinary day and 71% of a very active one. Ours, by its formula with 52 to 104 bundles in a region, 78 to 92%: about as even, but because everything churns at once and cancels out, and with nothing that stands out over a day.
3. **A flare is steep up and slow down.** 304 Å: up in 4 to 12 minutes, half gone 4 to 20 minutes after the peak. By size the region gets 1.5 times (C2), 3.5 times (M7) and 3.8 times (X2) as bright as just before. Ours is up in 1.5 minutes and gone after 13.
4. **Nothing needs to be squeezed.** At our usual pace, a minute in a second, a real flare takes 10 seconds up and half a minute down, and its loops and rain one to three minutes. On an average day of 2023 there were 9 flares of class C or more: one in 3 minutes of play. From 5 to 11 August 2024 there were 9 to 14 a day, four in ten of them M or X: one in 2 minutes. So "Usual" can be 2023 and "Very active" that week, at the true rate.
5. **No store of energy that fills and empties.** How long a region was calm says nothing about how large the next flare is (rank correlation -0.06, some 2,000 pairs), and [others found the same](https://arxiv.org/abs/astro-ph/0207234). What the flares do show is a rate that wanders: hours with many, hours with none.
6. **The calm Sun works too, but softly.** After 20 minutes half of the quiet ground has changed by over 10% and a sixth by over 25%, and the likeness of its pattern is still 0.90. Some 420 small brightenings an hour, of 4 to 12 minutes, on 58% of the disc. That is a slow boil, no flicker.
7. **Before a flare the region as a whole hardly gets more restless** (in the last half hour before four flares 3.7 to 5.0% of its area changed by a quarter from one picture to the next, against 4.1% usually). What papers see building up is small, so we draw it along the line where the field turns over and not over the whole region.

![Light of a region and of the whole disc on three days](sun-rhythm/real-curves.png)

## The numbers to hit

Pictures of SDO/AIA every 4 minutes for 24 hours, 1024 pixels, turned back by the Sun's own rotation. A region is a square of 257 Mm. "Range" is the largest over the smallest light in a window; the middle one of all windows.

| 304 Å | Quiet, 24 Aug 2010 | Ordinary, 25 Oct 2010 | Very active, 14–15 Feb 2011 |
|---|--:|--:|--:|
| Region, range in 1, 6, 24 hours | 1.02, 1.04, 1.07 | 1.08, 1.22, 1.76 | 1.20, 3.9, 4.7 |
| Whole disc, the same | 1.00, 1.01, 1.03 | 1.01, 1.02, 1.06 | 1.02, 1.24, 1.28 |
| Region within 10% of its middle value | 100% of the time | 94% | 71% |
| Region over 30% brighter | 0 | 0.6% | 10% |
| Peaks of 6% or more in a day | 0 | 17 | 21 |
| Patches of 8 Mm, bright ones, range in 1, 6 hours | 1.17, 1.41 | 1.19, 1.51 | 1.28, 2.16 |

| Share of the area that changed by over 10, 25, 50%, and likeness of the pattern, after | 2 min | 4 min | 20 min | 60 min |
|---|---|---|---|---|
| Quiet ground, 304 Å | 21, 1.5, 0.0%; 0.97 | 32, 4, 0.3%; 0.96 | 51, 16, 2.4%; 0.90 | 60, 24, 5.4%; 0.84 |
| Very active region, 304 Å | 17, 2.7, 0.8%; 0.97 | 26, 5, 1.3%; 0.96 | 47, 16, 4.6%; 0.89 | 58, 25, 8.5%; 0.84 |
| Quiet ground, 171 Å | 1, 0, 0%; 0.99 | 2, 0.1, 0%; 0.99 | 16, 1, 0.1%; 0.95 | 34, 5, 0.4%; 0.90 |
| Very active region, 171 Å | 4, 1.4, 0.6%; 0.99 | 8, 2, 0.8%; 0.98 | 36, 10, 3.3%; 0.92 | 61, 29, 11.6%; 0.81 |

The first steps hold some noise of the camera. Within a minute, from pictures every 36 seconds: likeness 0.97 to 0.98, and at most 2% of the disc moves by over 5 of 255 on the scale that is shown; after 5 minutes 14%, likeness 0.91.

| All flares, 1998 to 2016, 34,874 of them | B | C | M | X |
|---|--:|--:|--:|--:|
| Start to peak, minutes, middle and 90% | 5, 13 | 6, 21 | 11, 33 | 16, 44 |
| Peak to half, the same | 5, 14 | 6, 19 | 8, 29 | 10, 31 |
| Ends in an eruption ([Woods and others](https://spacewx.com/wp-content/uploads/2020/08/0004-637X_739_2_59.pdf), [Mason and others](https://arxiv.org/abs/2209.11283)) | | 13–20% | 50–71% | 80–100% |
| Rain in the loops afterwards, and how long ([the same](https://arxiv.org/abs/2209.11283)) | | 26%, 15 min | 72%, 74 min | 95%, 171 min |

- **Sizes:** a power law of -2.05 above C2 and -2.12 above M1 ([Veronig and others: -2.11](https://arxiv.org/abs/astro-ph/0207234)).
- **In one region:** 3.5 hours from one flare of class C to the next as the middle value; a third within 2 hours, a sixth after more than 12. From day to day the count varies 1.9 times as much as by pure chance. A tenth of the regions make 59% of the flares.
- **Whole Sun, C or more a day:** 0.02 (2008), 3.6 to 5.5 (2011 to 2015), 8.8 (2023), 10.2 (2024). M or more: 0.003, 0.3 to 0.6, 1.0, 2.5. The satellites from 2017 on read some 1.4 times higher, as far as I know, so these two groups are not on one scale.

## What papers say about the course of a flare

- **Before:** small brightenings [2 to 50 minutes ahead](https://www.aanda.org/10.1051/0004-6361:20077771). The rope rises slowly first, [over 40 minutes for a filament, less for hot ones](https://arxiv.org/abs/2004.03790).
- **Ribbons** at the feet move apart, [mostly under 30 km/s if nothing leaves, and up to 63 if something does; mostly under 10 Mm apart in the first case, over 30 in four of ten in the second](https://arxiv.org/abs/1801.03370).
- **Order of cooling:** 304 first, about [2 minutes before the X-rays](https://arxiv.org/abs/1310.1438); then hot to cool, 171 [8 to 38 minutes after 131](https://arxiv.org/abs/1404.7824), and 100 minutes in long loops. Short loops cool first, because heat has less far to go.
- **The row of loops** grows fast, then by [about 1 km/s for hours](https://arxiv.org/abs/2007.13377).
- **Around it** the light of 171 Å falls for [some half an hour to hours in 22% of the flares](https://spacewx.com/wp-content/uploads/2020/08/0004-637X_739_2_59.pdf). In our data 18 and 22% of the region are 30% darker two hours after the two large flares, 11% in any two hours.
- **Neighbours:** [5% of the flares](https://arxiv.org/abs/2412.10143) set off another, some 30° away and within 1.5 hours.
- **Without a flare:** loops cool in [20 to 30 minutes, some stay over 2 hours](https://arxiv.org/abs/2509.13111); some [pulse with periods of hours, 9 in one case](https://arxiv.org/abs/1701.01309); rain comes back [every 4 to 15 hours at 70 km/s](https://arxiv.org/abs/1112.0656).
- **Jets at the edge in 304 Å:** [16 minutes, 26 Mm high, 109 km/s, at least 40 an hour on the whole Sun](https://arxiv.org/abs/1902.01380).
- **Days:** large regions [come within days and take weeks to a month to go](https://arxiv.org/abs/0909.5338). Lifetime in days is about [a tenth of the largest area in millionths](https://arxiv.org/abs/astro-ph/9706029), which is disputed.

## Design, in order of what the eye gains

1. **One list of flares** (`sun_rhythm.rs`, processor only, a pure function of seed, level and minute). Every region has a rate that wanders over hours; flares fall by chance at that rate, sizes by the power law. True rates: Quiet as 2009, Usual as 2023, Very active as 5 to 11 August 2024.
2. **The loops follow it.** The sine goes. A bundle is mostly steady, and now and then heated: up in minutes, cooling in 20 to 30, a few percent of them at a time. In a flare the short ones light up first, the row grows, and it cools in the same order.
3. **A flare out of its surroundings.** Small brightenings along the line where the field turns over, 5 to 40 minutes ahead; ribbons there; the loops above swell; then the curve of the table. The ground, the light on it and the loops use the same curve.
4. **Eruptions come out of the large ones** by the shares above and no longer by a clock. The button and the click at the edge place one as before, and it gets the same before and after.
5. **Afterwards** the region is darker around the new loops for an hour or more, rain falls in them, and other bundles are lit than before.
6. **The ground** is measured against the table and slowed or livened where it misses.
7. Later, each on its own: neighbours that go off too, regions that grow and fade over days.
8. **On the screen:** "Flares come as often as in 2023" (or 2009, or August 2024), "one minute in a second". "Which region flares and when is made up."
9. **Tests:** size law, shares of calm, waiting times, same minute same picture, back in time, no jump between two pictures. An example without a window lists every flare of some days: start, place, class, length, eruption or not. Stills and films draw from the same list.

1 to 4 are the smallest version that shows it. 5 and 6 are the next, and can be merged alone.

## What was built, and what it measures

The design above, 1 to 6, on this branch. How flares are spread over groups, how a flare runs and what is only drawn is in [ADR-072](../../decisions/ADR-072.json).

**The ground is new.** The old one had its largest contrast at 3 to 10 Mm and little above 40, and its pattern was only half like itself after 4 minutes; the real one is 96% alike. The new map (`ground_fs`) holds how bright a place is, in powers of e over a usual quiet place, made of clumps of 5 to 20 Mm that fray out along the field, threads between them, a few small bright points and a bright knot between the two signs of each group.

| Quiet ground, contrast of details of | 3 | 5 | 10 | 20 | 40 | 80 Mm |
|---|--:|--:|--:|--:|--:|--:|
| SDO, 25 Oct 2010 | .048 | .065 | .090 | .120 | .123 | .090 |
| Ours before | .104 | .115 | .117 | .108 | .087 | .058 |
| Ours now | .055 | .066 | .087 | .117 | .123 | .096 |

| Quiet ground, likeness to itself after | 1.2 | 5 | 20 | 59 min |
|---|--:|--:|--:|--:|
| 3 Mm: SDO, ours | .63, .92 | .38, .64 | .19, .31 | .10, .22 |
| 10 Mm | .91, .97 | .78, .85 | .63, .66 | .49, .59 |
| 40 Mm | .99, .99 | .98, .95 | .94, .90 | .90, .87 |

So small things still change a little too slowly in the first minutes. Part of what the real ones lose there is noise of the camera; the two are not separated, and no motion was added for it.

| Share of the disc brighter than its middle value by | 3 times | 6 times | 10 times |
|---|--:|--:|--:|
| Very active: SDO on 8 Aug 2024 | 9.8% | 3.0% | 0.8% |
| Ours | 11.0% | 3.4% | 1.2% |
| Usual: SDO, the 15th of each month of 2023, lowest, average, highest | 1.6, 5.1, 7.8% | 0.2, 1.1, 2.1% | 0.03, 0.25, 0.6% |
| Ours | 5.1% | 1.3% | 0.6% |
| Quiet: SDO, 24 Aug 2010 | 1.9% | 0.2% | 0.02% |
| Ours | 1.5% | 0.3% | 0.1% |

Measured on pictures of ours at 900 x 900, turned back from the colours of the screen into light. The colours stay warmer than NASA's on purpose.

**The noise does not run for ever.** A cut that moves on through a repeating noise comes back to itself, and with threads that follow a way of their own it grew finer and finer over the days (seen in our own pictures at minute 4,300 beside minute 1,000). The cut now swings to and fro by at most some 55 Mm (`sweep`), with swings that fit whole into the 36,000 minutes after which the card counts anew. So the ground keeps its size and does not jump after 25 days any more; a test holds that. The jets, the rays of the corona and the streams in the loops still take one small step then.

**What of the real flare we left out on purpose.** SDO's pictures of large flares show straight fringes that cross as an X, and a white patch. The fringes are light bent by the wire meshes that hold the telescope's filters: 24 to 33% of all light goes there, 30% at 304 Å, along arms at some 40 and 50 degrees to the picture's edges ([Hofmeister and others](https://arxiv.org/abs/2410.08967)). The white patch is in part the camera at its limit, and charge that spills into the pixels beside it ([DESAT](https://soho.nascom.nasa.gov/solarsoft/offline/ssw_backup/DESAT_doc.pdf.160527.215814)). Neither is on the Sun and neither is copied. For the same reason the 3.2 times of the region's light in the X2.2 flare is a number of a camera at its limit, probably too small, and ours was not tuned to it.

| Light of the region, over that before the flare, minutes after its start | -2 | 2 | 6 | 10 | 14 | 22 | 30 | 38 | 58 |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| X2.2 of 15 February 2011, SDO 304 Å | 1.00 | 1.12 | 2.53 | 3.23 | 3.18 | 2.61 | 2.01 | 1.60 | 1.32 |
| A flare of class X from our list | 1.01 | 0.87 | 1.24 | 1.68 | 1.72 | 1.35 | 1.25 | 1.16 | 1.02 |

**The flare is weaker than the real one, and stays so for now.** One of our versions rose to 3.7 times, but as one white area. With two ribbons, ground between them and loops over it, it rises to 1.7. The real region is larger and whiter before the flare as well. How much of the gap is the camera's limit we cannot say. Longer ribbons would add light without making them wider. In the first minutes it sinks to 0.87: most likely the dark rope that rises before the bright ground. That was not taken apart.

**Nothing of a flare is thinner than a pixel.** From afar its ribbons were, and flickered when the camera moved: today's Sun had 0.061 in the test with a limit of 0.060, and has 0.048 now. In the near Sun the test itself counted small bright loops as a flicker when they went over the hard side of one of its squares. The same loops do that in the state before, with 0.19 of light against 0.24 now, over 2.8 against 2.2 around them. The squares are soft now, the limits are the old ones. The state before gets 0.067 with this measure (0.082 with the old one) and ours 0.093, of 0.10 allowed, so ours has less room. That worst place is a cloud at the edge of the disc, 0.02 of light over 0.21. On average over the picture ours is calmer, 0.0013 against 0.0020. A thread one pixel wide that goes out in one picture gives 0.12 to 0.18 and fails, as it should.

**How bright the ground is follows the height of the camera** and no longer the size of a pixel. Before, a finer screen made it brighter.

| Card time in ms at 2560 x 1440, near Sun, RTX 5060 Ti, no window, 240 pictures | Before, middle | Now, middle | Now, 99% |
|---|--:|--:|--:|
| Whole disc | 6.8 | 7.0 | 7.7 |
| Region with a large flare and its eruption | 11.4 | 11.9 | 13.0 |
| Low beside it, 70 Mm high | 14.4 | 14.8 | 15.8 |
| At the edge, 250 Mm high | 8.1 | 8.6 | 8.9 |
| Over the ground, 16 Mm high | 4.4 | 4.9 | 5.1 |

"Before" is the release without this branch, with an eruption started by hand where ours has its flare. One run low over the ground without the loops had 16.9 ms at 99% and 17.8 at most; three repeats had 15.5 to 15.7 and 15.9 at most, so it stays a single one without a known cause. Today's Sun on the graphics built into the processor takes as long as before: 37 to 38 ms to draw the whole disc at that size, which was slow already.

**Loops swing by what was measured.** Every bundle used to swing for ever by 3 to 4.5% of its height, in 2 to 6 minutes: 8 Mm for one that is 186 Mm high, and that looked like a wobble. Now (`sun_swing.rs`):

- All the time 0.17 Mm on average, whatever the height, in 1.08 seconds for each Mm of length ([Anfinogentov and others 2015](https://arxiv.org/abs/1509.05519): 0.04 to 0.45 Mm, 70 to 610 seconds).
- Beside an eruption some bundles are pushed aside and are at rest again after a few swings: up to about 4 Mm at the X2.1, in the time that a wave of 1,330 km/s takes along the loop and back, down to 1/e in 1.53 of those ([Goddard and others 2016](https://arxiv.org/abs/1511.03558): most 1 to 5 Mm, loops of 77 to 596 Mm). Only eruptions do it, no flare alone: 57 of 58 real cases had an eruption beside them (Zimovets and Nakariakov 2015, as [the review of 2021](https://arxiv.org/abs/2109.11220) quotes it). Which bundles, how far away, and that a low one goes no further than a fifth of its height are made up.
- When so much time passes in a second that a swing would come more than half a time a second, it fades, and at once a second it is gone.
- The rope of an eruption kept getting other bends as it flew, so it waved: of 84 points on 12 ropes 12 went to a side and back more than once in 34 minutes. Now its bends only grow with it, and none does. The clouds bend in hours and not in minutes.

**The loops come and go.** Held against themselves some hours later, ours hardly changed. Threads now light up a few at a time within minutes, cool, and are lit again beside their old place, which they change only while dark. Lives of 1 to 2.5 hours for one in five and 5 to 60 hours for the others, and whole bundles that brighten and fade within hours, were tuned to the row of the real ones; how they are spread is made up.

| Loops, likeness to themselves after | 1 h | 2 h | 4 h | 8 h | 15 h |
|---|--:|--:|--:|--:|--:|
| Real, SDO 171 Å, ordinary / active day | .85 / .81 | .75 / .70 | .65 / .59 | .54 / .49 | .38 / .38 |
| Ours before | .89 | .88 | .88 | .87 | .77 |
| Ours now | .77 | .70 | .63 | .61 | .44 |

One view of one region, one seed, taken before the last change, which concerns only how threads look from far away. In a picture so small that a pixel is over 3 to 6 Mm wide, all threads shine alike and only the bundles come and go: single ones flickered there.

**The edge is less still.** Small jets rise and fall back within 9 to 23 minutes, 60 an hour over the whole star, 14 to 50 Mm high; there is a fringe of spicules along the edge from afar; and the clouds there rise and sink within hours. Their number, heights and lives are drawn, not worked out. Of what stands out 8 to 14 Mm over the edge, this much is half as bright again or less after 2, 5, 10 and 20 minutes: real 15, 31, 41, 47%; before 2, 11, 21, 29%; with the fringe 9, 28, 40, 48%. At 25 to 45 Mm it was 0, 2, 4, 21% and is 1, 5, 8, 24%, real 1, 4, 8, 11%.

The test of flicker gives 0.098 of 0.10 allowed, before 0.094: very little room is left.

## Not found, not done

- Rise and decay at 304 and 171 Å by class for many flares: ours are from 38 peaks of two days, every 4 minutes. A share of all flares with an order of cooling: only single cases.
- How long 171 Å loops live, as a distribution. One paper is quoted with 15 minutes as the middle value; not read by me.
- How loops swell or twist before a flare, in numbers. The long review of how regions come and go could not be opened.
- Three days are three days. The X-rays in the figure are an estimate from EVE and far too high at the large flare.
- The film to judge ours by became the X2.2 of 15 February 2011. One flare of ours was held against one real one.
- A whole day of the finished Sun, a picture every 4 minutes, whole disc, one seed (`day.py`), brightest region and disc against the three real days:

  | | real quiet | ours Quiet | real ordinary | ours Usual | real very active | ours Very active |
  |---|---|---|---|---|---|---|
  | Region, brightest over darkest in 1 / 6 / 24 h | 1.02 / 1.03 / 1.07 | 1.11 / 1.23 / 2.11 | 1.08 / 1.22 / 1.76 | 1.14 / 1.55 / 1.62 | 1.19 / 2.90 / 4.66 | 1.19 / 1.80 / 2.59 |
  | Region within 10% of its middle value | 100% | 84% | 94% | 87% | 71% | 72% |
  | Peaks of the region of 6% / 15% / 50% or more in the day | 0 / 0 / 0 | 24 / 4 / 1 | 17 / 2 / 1 | 22 / 8 / 1 | 21 / 10 / 5 | 33 / 17 / 3 |
  | Disc, brightest over darkest in 24 h | 1.03 | 1.05 | 1.06 | 1.15 | 1.28 | 1.15 |
  | Peaks of the disc of 2% or more in the day | 0 | 1 | 1 | 26 | 8 | 29 |

  The calm between the flares of a region is about right. Too much: small peaks of the region, 1.7 times as many of 15% or more at Very active and four times at Usual, and the light of the whole disc trembles, 1.2% from picture to picture at Usual where the real one has 0.3%. Too little: large flares at Very active. The day of ours that is called Quiet had one eruption that made its 2.11.
- In eight hours at Very active seen from near (`film8.py`) the ground around a region gets 25% darker within 1.3 minutes when the X2.1 begins, and 10% at one C1.7 that tears off; the camera giving way explains at most 8%. What the rest is was not looked for.

## Data

SDO pictures and EVE: courtesy of NASA/SDO and the AIA, EVE and HMI science teams, [not under copyright](https://sdo.gsfc.nasa.gov/data/rules.php). [Pictures](https://jsoc1.stanford.edu/data/aia/synoptic/), [EVE](https://lasp.colorado.edu/eve/data_access/eve_data/quicklook/L0CS/SpWx/), [finer pictures](https://api.helioviewer.org/), [flares to 2016](https://www.ngdc.noaa.gov/stp/space-weather/solar-data/solar-features/solar-flares/x-rays/goes/xrs/) and [from 2017](https://data.ngdc.noaa.gov/platforms/solar-space-observing-satellites/goes/goes16/l2/data/xrsf-l2-flsum_science/) from NOAA. None of it is in the repository. The scripts are in [sun-rhythm](sun-rhythm/).
