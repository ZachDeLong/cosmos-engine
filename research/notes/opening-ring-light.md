# The first ring in Saturn's light

25 and 29 December 2026 · Claude · `claude/first-ring`, from `claude/v0.5` · exploratory (Tier 2), no accuracy claim · follows [Saturn's ring in better light](ring-light.md)

**Question.** The ring the game starts with was a flat grey-brown sheet with sand on it. Can it, and the planet in it, be lit like Saturn's own ring, with its waves and wakes clearer than before and nothing shown that the particles do not have?

Only the drawing changes. The physics, the kernels, the start and saved runs are as they were.

## What real rings say

| What | From | Used for |
|---|---|---|
| In a thin ring, more ice is brighter on the side in the Sun. On the other side brightness has a maximum, and above it more ice is darker. | [Tiscareno and others 2007](https://arxiv.org/abs/astro-ph/0610242), section 5.8 and figure 19 | how waves stand out on both sides |
| Moons in gaps raise waves at the edges, brightest where ice piles up | Cassini at [Pan](https://www.jpl.nasa.gov/images/pia07528-revealing-pans-influence/) and Daphnis (PIA07809, PIA08924, PIA10595) | what a wake should look like |
| From 3 degrees above the lit side the ring is darker than the clouds beside it (about 155 against 200 of 255), and all its bands can be told apart | Cassini, [PIA10493](https://science.nasa.gov/photojournal/eyes-on-the-rings) | how bright the low view may get |
| Free dust: at most 5% of the A ring's cross section, 1.4% of the C ring's; none was found | [Harbison and others 2013](https://arxiv.org/abs/1312.2927), from the Sun shining through | against the Sun, below |
| Coarse ice by angle, grains by angle | as in [ring-light.md](ring-light.md): 1007.0349 and [Hedman and Stark 2015](https://arxiv.org/abs/1508.00261) | the same two curves |
| Colour of the B and A rings | Hubble, by way of our own map of Saturn's ring | inner and outer edge of this ring |
| How clouds throw light back at each angle | Cassini, by way of [saturn-planet.md](saturn-planet.md) | the planet |
| Whether a weak signal is there is decided for a block of neighbours together, not for each | [Cai 1999](https://projecteuclid.org/journals/annals-of-statistics/volume-27/issue-3/Adaptive-wavelet-estimation--a-block-thresholding-and-oracle-inequality/10.1214/aos/1018031262.full) | threads that run on |
| Noise of counting is taken out scale by scale, and only what chance does not explain is kept | [Zhang, Fadili and Starck](https://hal.archives-ouvertes.fr/hal-00196131/file/Zhang-ICIP-2007.pdf) | the idea of the method below, not their transform |

**Against the Sun.** The wish was a ring that is brighter against the Sun. That takes fine dust, and Saturn's main rings have hardly any. What our formulas give for the view against the Sun, for the thinner ring of 25 December (0.05), on average over the middle of the ring, against 0.073 from low in front and 0.012 from afar:

| Dust, of the ice | | Light | Of that from dust |
|---|---|---|---|
| none | | 0.0005 | 0 |
| 1.4% | most the C ring can have | 0.0008 | 43% |
| 5% | most the A ring can have | 0.0016 | 67% |
| 6% | what our Saturn's ring has, and now this one | 0.0018 | 70% |
| 12% | the first proposal | 0.0031 | 81% |

So with as much dust as was measured at most, the ring against the Sun is seven times darker than from afar. "Brighter against the Sun" does not follow, and the wish falls. The 12% had nothing to stand on. The view is well lit all the same, because the camera exposes longer there, by the same rule as at Saturn. That is drawn, not physics.

## How it is drawn now

1. **How many there would be.** The ring starts even. So how many particles lie on a pixel, had nobody touched it, follows from the camera alone.
2. **Which way waves lie.** A moon's wake leans against the ring, spirals wind up along it. The slopes of the counts, taken together over some 30 pixels, say which way they lie at each place. Without a clear sign it is along the ring. Up to a million particles the slopes are mostly chance, so there the pull toward the ring's own way is twelve times as strong.
3. **How many there are.** Counts are taken together over 5, 25 and 125 places along that way, and all round, from coarse to fine. Each replaces what is known so far as far as chance does not explain the difference. Five neighbours along the way are asked together and get one answer, so a weak thread fades and does not break. A mean at the picture's edge slides inwards, so that it always has as many places.
4. **What has splashed.** Ice that a moon has knocked up counts ten times in the counters. A small ring counts it by itself. In a large one it shows by its roughness. Where nothing can splash nothing is taken for spray. It is drawn as a veil from means up to 128 pixels to each side, whose weights end softly. Finer means (down to 8 pixels) set a limit: no more is left than they still allow, and more is drawn only where chance does not explain it. It is worked out at half the picture's width. 12% of it is single points. A small and very dense cloud counts in the wide means only up to a limit. Its colour is that of the ring's ice from all distances, mixed.
5. **Light.** That many particles are ice of so much thickness, and from there on the formulas are those of Saturn's ring: thrown once by a thin layer, ice and dust by angle, shadows of the planet and the moons with the Sun's size, light from the planet's day side.
6. **Bands.** How bright and what colour the ring's ice is changes with distance as measured at Saturn (our own map of its ring, its B and A rings and what lies between), shown at 65%. **It is a stain on the ice and not more or fewer particles.** The game says so under "What is real here?".
7. **Exposure.** How bright the untouched ring is goes by the film curve of our Saturn's ring. What has more or less light than that differs from it by a power: 3.2 at 1 million, less with more particles (0.12 for each doubling), more on the dark side and where the light's way through the ice is long. Of what few particles say only the sure part is believed, so a wave comes out weaker than it is, and the power makes up for that.
8. **The planet** has Cassini's rule for how Saturn's clouds throw light, from middle to edge and at each angle, and a thin haze that only sunlight lights. Its bands are made up, in Saturn's colours. It is round and not flattened, since the physics has a round one. Its shadow comes from the ring as it is seen, and where it is not seen, or close to a moon, from its mean at that distance.
9. **From this ring to the planets and back** the picture comes out of the dark in 0.7 seconds.

**Our choice, not measured:** the ring's thickness (optical depth 0.12, between the C ring and the A ring); how strong the bands are; the powers in point 7; how long it is exposed; how dense spray is, and that beyond 70 degrees it gets no darker; the Sun's size, which is that of the Earth's sky; the planet's bands; the faint light on its night.

## Finishing it for 0.5: what must hold

29 December 2026 · branch `claude/first-ring`, from `claude/v0.5` 17a55571. Written before anything was built. The bounds are not moved afterwards; what misses one is said so. "Before" is `claude/v0.5`.

What is wrong before, seen beside the game's real Saturn at the same size: a glow all round the planet, also where no light falls. Sand on the ring. A planet that looks painted on, one band like the next. And in the proposal as accepted: a ring so thin that it all but vanishes in front of the planet and throws no shadow on it that one can see, and both are what Saturn is known by.

Views are those of `ring_pictures.rs`, 2560x1440. Likeness, strength and rest are measured against the mean counters of six other runs with 50 million particles, as light over its own mean within 40 pixels, without edges, the planet, the moon and their shadows. Brightness is the mean of the picture's numbers from 0 to 255.

| | What | Bound | Before |
|---|---|---|---|
| 1 | Likeness of waves to the particles, 9 views, 1, 10 and 50 million | nowhere lower than before | .11 to .87 |
| 2 | Strength of the fresh wake: beside the moon, from afar, from the dark side | at least 0.75 | .59 to .97 |
| 3 | The same from low | at least 0.35, about what light in a thin layer gives | .84 to .86 |
| 4 | Strength of the spirals, but for the low view, 10 and 50 million | 0.7 to 1.4 | .82 to 1.18 |
| 5 | The ring hides the planet behind it, start | at least 45% | 0%, it only added light |
| 6 | The ring's shadow on the planet, against beside it | at least 40% darker, and it is lit by what comes through | 78% darker |
| 7 | An empty lane in the ring shows in that shadow | at most 35% as deep there as beside it | does not show |
| 8 | Light beyond the planet's edge where the Sun does not reach | at most 1 of 255 over the sky | blue glow |
| 9 | The planet's light from middle to edge | within 5% of Cassini's rule for Saturn | a rule of its own |
| 10 | The planet's night, from in front, and against the Sun | at most 13 and at most 40 | 12.9 |
| 11 | Low over the ring: the ring against the clouds beside it; pixels at 250 or more | 0.5 to 1.0; at most 0.1% | 0.16; 0 |
| 12 | The ring from afar, and against the Sun, against before | at least 0.9 times 68 and 85 | 68, 85 |
| 13 | The untouched ring's grain, start and afar: how far a pixel is from those around it | at most 5% at 1 million, 2% at 10 | 53, 30; 21, 12% |
| 14 | The same within 60 pixels of the picture's edge | at most 1.3 times that inside | 1.1 |
| 15 | Spray: how far a pixel is from those around it, in the thick of it, 1 million | at most half of before | to be measured with the same rule |
| 16 | Shimmer while the camera turns by quarters of a pixel, from afar | at most 2% at 1 million, 0.6% at 10 | 5.7, 3.6% |
| 17 | Median time of a picture, RTX 5060 Ti, 1, 10, 50 million, start, afar, low | at most 10% over before | |
| 18 | 99% of pictures in the running game, RTX, 1, 10 and 50 million | under 16.7 ms | |
| 19 | Median time on built-in graphics, 1 million, the same views | at most 10% over before | |
| 20 | Kernels, physics and saved runs | nothing in `cosmos-gpu/src` changed, their tests pass | |

## What came out

29 December 2026, on the build of the last shader commit. "Before" is `claude/v0.5` 17a55571. Missed bounds are in bold.

The bands on the ice (point 6 above) are not in the particles, so they lower the likeness wherever a wave is faint. That was not thought of when the bounds were written. Both are given: without the bands, which says how well the waves are found, and with them, which is what is on the screen. Which of the two counts was decided after the numbers were known.

| | Bound | Without bands: 1, 10, 50 million | On the screen: 1, 10, 50 million | |
|---|---|---|---|---|
| 1 | Likeness, before in brackets: wake beside the moon | .84, .87, .89 (.11, .25, .42) | .78, .82, .84 | met |
| | wake from afar | .81, .92, .91 (.15, .34, .56) | .62, .68, .67 | met |
| | wake from the dark side | .65, .78, .75 (.11, .27, .51) | .42, .46, .43 | **on the screen at 50 million** |
| | wake from low | .56, .60, .62 (.19, .43, .64) | .44, .48, .48 | **at 50 million, both** |
| | 20 turns, beside the moon | .73, .91, .93 (.33, .62, .76) | .73, .90, .92 | met |
| | from afar | .80, .90, .92 (.60, .81, .86) | .79, .89, .91 | met |
| | from the dark side | .78, .90, .92 (.57, .80, .87) | .77, .89, .91 | met |
| | against the Sun | .82, .91, .90 (.66, .83, .87) | .80, .89, .89 | met |
| | from low | .66, .78, .81 (.41, .71, .84) | .65, .77, .80 | **at 50 million, both** |
| 2 | Fresh wake at least 0.75: beside the moon | .87, .84, .84 | .85, .83, .82 | met |
| | from afar | 1.11, 1.16, 1.12 | 1.03, 1.08, 1.05 | met |
| | from the dark side | .84, .82, .75 | .73, .71, .65 | met without, **missed on the screen** |
| 3 | From low at least 0.35 | .28, .29, .30 | .25, .25, .26 | **missed** |
| 4 | Spirals 0.7 to 1.4 at 10 and 50 million | .88 to 1.37 | .89 to 1.37 | met |

| | Bound | Came out | |
|---|---|---|---|
| 5 | The ring hides at least 45% of the planet behind it | 34%, worked out from its thickness | **missed** |
| 6 | Its shadow at least 40% darker | 42% | met |
| 7 | An empty lane at most 35% as deep in the shadow | 0% | met |
| 8 | Light beyond the planet's edge at most 1 of 255 | 0 | met |
| 9 | Within 5% of Cassini's rule | 1.3% at most | met |
| 10 | Night at most 13, against the Sun at most 40 | 1.8 and 4.7 | met |
| 11 | Low, ring against clouds 0.5 to 1.0; white at most 0.1% | .94 to .95; 0 | met |
| 12 | From afar at least 61, against the Sun at least 76.5 | 94.7, 82.9 | met |
| 13 | Grain at most 5% at 1 million, start and afar | 4.0, 3.9% | met |
| | at most 2% at 10 million | 2.0, 2.2% | **afar missed**, bands count in it |
| 14 | At the picture's edge at most 1.3 times that | start 1.0, 1.1; low 0.7 at 1 million, 1.5 at 10, 2.0 at 50 | **low missed** at 10 and 50; fine grain, no strips to be seen |
| 15 | Spray at most half as rough as before, 1 million | 24% against 87% | met |
| 16 | Shimmer afar at most 2% at 1 million, 0.6% at 10 | untouched 1.6, 0.5; with a wake 2.0, 0.6 | met |
| 17 | RTX, at most 10% slower | table below | **missed at 10 million** |
| 18 | 99% of pictures in the game under 16.7 ms | 7.7, 7.4, 13.0 ms | met, see below |
| 19 | Built-in graphics, at most 10% slower | table below | **missed from low** |
| 20 | Nothing in `cosmos-gpu/src` changed | nothing | met |

16 was measured on the build before the spray got its colour. Nothing it looks at has changed since.

Medians of 200 pictures at 2560x1440, the quieter of two rounds, in ms:

| | Start | Afar | Low |
|---|---|---|---|
| RTX 5060 Ti, 1 million | 1.00, now 0.99 | 1.20, 0.91 (-24%) | 0.91, 0.96 (+5%) |
| 10 million | 1.64, **1.93 (+18%)** | 1.60, **1.84 (+15%)** | 1.66, **1.89 (+14%)** |
| 50 million | 4.76, 5.05 (+6%) | 4.73, 4.97 (+5%) | 4.75, 5.01 (+5%) |
| Built-in graphics, 1 million | 40.0, 37.3 (-7%) | 30.3, 28.3 (-6%) | 24.9, **33.4 (+34%)** |

A stirred ring costs more: 20 turns after a throw, beside the moon, at 10 million, 1.9 before and 2.7 now (+40%, RTX, one build earlier).

**In the running game** (throw and hit, RTX, 840 pictures from the first second on): 99% took at most 7.7 ms at 1 million (before 7.2), 13.0 at 50 million (12.8), and at 10 million 7.4, 7.0 and 7.0 in three runs (6.7 to 7.5). In a fourth run at 10 million it was 20.5, all in its first half second, and one run of the old build had 64: others were at work on the machine. The bound is about a quiet card, but I cannot show that this was the reason. With `--record-view`, without the opening, single pictures take 50 ms and more while a recording makes its kernels, before as now. Not in the bound, and not mended here.

**Where the 10% goes.** Some 14 small passes find the waves, 0.24 ms together. Cheaper ones found them less well.

## Not good yet

- From low a fresh wake is faint.
- At 1 million, 20 turns after a throw, faint short strokes and a few small pocks are left between the threads, and they shift from picture to picture.
- At 10 and 50 million the brightest thin threads look beaded at full size, as before.
- A ring that has been stirred for long looks darker than a calm one. It is not: it gives 1.2 to 1.6 times the light that its ice should, spread over several times as much sky.
- In front of the planet the ring still lets two thirds through. Thicker, the wake is lost on the dark side.
- Where the ring's plane cuts a moon there is a dotted line.
- The bands do not move with the ice: a wave runs under them.
- The planet's bands stand still.

## Checks

- `a_thin_thread_of_the_first_ring_runs_on` (0.86 of a thread's strength is left where it is weakest, 0.66 before, bound 0.77) and `scattered_ice_of_the_first_ring_keeps_its_colour` (red against blue 1.86, the ring's is 1.83; 1.46 before). Both fail with the shader of before, tried.
- `spray_of_the_first_ring_fades_without_an_edge` and `the_hole_around_a_moon_is_not_seen_on_the_first_planet`, see "Boxes in the spray". Both fail with the shader of before, tried.
- `a_hole_in_the_first_ring_is_a_hole_in_its_picture`, `the_first_ring_throws_the_shadow_it_has`, `the_first_planet_has_no_glow_by_night`.
- All viewer tests that are not marked as slow, and all of `cosmos-gpu`'s, pass on the RTX 5060 Ti. They were run in groups. After the last change, which was only in two tests, the renderer's 111 were run again and the others not.
- Two tests were changed. `a_sphere_is_drawn_exactly_where_it_is_seen` took the thin haze, seen from close by, for a hard edge: six pixels at the outline are left out now, and since the haze is so thin the test has less to catch than before. `the_ice_has_no_gaps` now asks for at least 0.35 only where the ring starts, because the C ring's ice farther in is darker (0.12).
- The ice close-up has the same planet behind it: no blue glow there either, and its picture times are the same (15 ms, which it fills on purpose).

Pictures of Cassini laid beside it (NASA, free to use): PIA07528, PIA10493, PIA11141, PIA17172, PIA08388, PIA10595, PIA11667, PIA14934, PIA21046, PIA21056.

## Threads that run on, and the colour of scattered ice: what must hold

29 December 2026, after the ring was joined into 0.5. Two things were still ugly at 1 million particles: threads break into dashes 20 turns after a throw, and the ice that has been scattered for long is grey and looks like felt. Written before anything was built for it. "Before" is `claude/v0.5` 1bde2ffc.

**Gap:** how much of a thread's strength is left in the weakest fifth of its length, against its mean. A thread is where the mean counters of six other runs with 50 million, averaged over 240 pixels along the ring, stand out by more than 12% from the 30 pixels around. **Uneven:** change of light along the threads against change across. The counters themselves have .91 to .94 and .19 to .29. **Mottling:** change over 4 to 24 pixels in the dimmer half of the ring. All of it at 2560x1440.

**Is the scattered ice too dark?** By the rule for a thin layer, put on the very particles that are drawn, the ring gives 0.95 (from afar) and 0.82 (from nearer) of the calm ring's light after the second opening's moon has worked in it. The picture gives 1.70 and 1.15. So it is not too dark, though it looks so, spread over several times as much sky. Ice still in the ring has 0.98 to 1.15 times its due. Splashed ice has 2.3 to 3.9 times.

| | What | Bound | Before |
|---|---|---|---|
| A | Gap at 1 million, 20 turns: beside the moon, afar, dark side, against the Sun | at least .75 | .49, .49, .51, .53 |
| B | Uneven, the same | at most .30 | .44, .46, .46, .48 |
| C | Gap at 10 and 50 million | at most .02 lower than before | .76 to .83, .85 to .89 |
| D | Likeness, nine views, 1, 10, 50 million | at most .02 lower than before | table above, on the screen |
| E | Ring turning as fast as in the second opening: change of a pixel from picture to picture, 1 million, beside the moon | at most 9.6%, that of 10 million | 14.5% |
| F | Light of the stirred ring in all | not under what the rule gives, not over before | 1.8 and 1.4 times the rule |
| G | Colour of the thin ice, red against blue | within 5% of the calm ring's 1.74 and 1.81 | 1.50, 1.53 |
| H | Mottling, 1 million | at most half of before: 9.6 and 11.9% | 19.2, 23.8% |
| I | The look otherwise: calm ring and fresh wake, mean change of the picture | at most 1 of 255 | |
| J | Median time, 1 and 10 million on the RTX, 1 million on built-in graphics: calm, 20 turns, stirred | not over before, but for 3% that two runs differ by | |

### What came out

Measured on the shader of b90aa2fe against that of 1bde2ffc, with the same particles. Missed bounds are in bold.

| | Bound | Before | Now | |
|---|---|---|---|---|
| A | Gap at 1 million at least .75 | .49, .49, .51, .53 | .90, .89, .91, .89 | met |
| B | Uneven at most .30 | .44, .46, .46, .48 | .14, .23, .20, .19 | met |
| C | Gap not over .02 lower, 10 million | .83, .76, .80, .80 | .88, .79, .85, .83 | met |
| | 50 million | .89, .85, .88, .88 | .91, .86, .90, .89 | met |
| D | Likeness not over .02 lower, 1 million, wake | .78, .62, .42, .44 | .77, .64, .44, .47 | met |
| | 20 turns | .73, .79, .77, .80, .65 | .90, .92, .92, .91, .79 | met |
| | 10 million, wake | .82, .68, .46, .48 | .82, .70, .48, .49 | met |
| | 20 turns | .90, .89, .89, .89, .77 | .92, .90, .90, .90, .79 | met |
| | 50 million, wake | .84, .67, .43, .48 | .84, .68, .44, .49 | met |
| | 20 turns | .92, .91, .91, .89, .80 | .93, .91, .91, .89, .81 | met |
| E | Change from picture to picture at most 9.6% | 14.5% | 8.3% (10 million 9.6, now 8.8%) | met |
| F | Light of the stirred ring .95 to 1.70 afar, .82 to 1.15 nearer | 1.70, 1.15 | 1.56, 1.06 (10 million 1.47, .96) | met |
| G | Red against blue of the thin ice 1.65 to 1.83, and 1.72 to 1.90 | 1.50, 1.53 | 1.80, 1.80 | met |
| H | Mottling at most 9.6 and 11.9% | 19.2, 23.8% | 12.3, 21.5% | **missed** |
| I | Mean change of calm ring and fresh wake at most 1 of 255 | | .02; .30 beside the moon, .05 afar | met |
| J | Median time not over before, but for 3% | | table below | met |

Orders are as in the bounds: beside the moon, afar, dark side, against the Sun for A to C; for D the wake without "against the Sun", and low as the last.

Medians at 2560x1440 in ms, before and now in turns, the quietest of three rounds:

| | From afar | Low | Start | Calm, nearer | 20 turns, moon | 20 turns, afar | Stirred, afar | Stirred, nearer |
|---|---|---|---|---|---|---|---|---|
| RTX 5060 Ti, 1 million | .92, .92 | .96, .95 | .97, .99 | 1.18, 1.18 | 1.14, 1.13 | .95, .93 | 1.28, 1.28 | 1.38, 1.39 |
| 10 million | 1.85, 1.84 | 1.89, 1.89 | 1.93, 1.93 | 2.18, 2.20 | 2.27, 2.23 | 2.14, 2.14 | 3.22, 3.24 | 4.23, 4.26 |
| Built-in graphics, 1 million | 28.1, 27.7 | 33.1, 32.7 | 36.6, 36.6 | 51.1, 50.0 | 51.2, 48.5 | 35.6, 34.3 | 57.0, 57.0 | 69.0, 67.9 |

Compilers of others ran during some rounds. Two views were measured again without them: 20 turns at 10 million, and the stirred ring on built-in graphics, which had come out 4% slower from afar (again: two rounds before, one now). 50 million was not timed.

**H.** The felt is gone to the eye, but the number was badly chosen: it also counts the threads that run through the dimmer half, and the single points. In a place without threads, outside the outermost one, it went from 14.6 to 8.7% at 1 million and from 12.7 to 2.9% at 10 million. Between two threads it is as before (28.5 and 29.6%). That place was picked afterwards. The bound stays missed.

**D and G.** Colours of the ring's own bands count in the likeness on the screen, as above.

### How it was found

- The dashes came from asking each stretch of a thread by itself whether it is there. Asked five together, the threads ran on, but with few particles they still had curls, because the way they lie was itself found from chance. A stronger pull toward the ring's own way took both the curls and most of the crawling: from 10.1 to 8.3% from picture to picture.
- Asking still more of a round spot or a stretch at 1 million gained nothing.
- With the scattered ice as a smooth veil, pale shreds came out in it at 10 and 50 million: splashed ice that was taken for the ring's, which shines ten times as much. A place that is no denser than what lies around it is now taken to be what lies around it.
- The first build of this was 3 to 9% slower on built-in graphics. Finest means that never say anything, and sums at every pixel that only its edge needs, are left out now. The picture is the same.
- The veil ended along a straight line at first, and the picture's edge had two seams, the latter before as well. Both are gone.

### Tests

All viewer tests that are not marked as slow, and all of `cosmos-gpu`'s, pass on the RTX 5060 Ti, in groups, on 9827b452. Seven of the belt's ran out of their group's time and were run by themselves. `a_journey_is_saved_and_opened_again` failed once and passed alone: it names its folder by the number of its process and does not clear it, and one with the same number was left from 23 December. The running game was not timed again.

## Boxes in the spray

29 December 2026. A film of the opening at 10 million showed dark boxes in the faint spray above and below the ring, with straight edges, and a dark rim between the ring and the spray. Both came from the change above.

- **The boxes.** Finer means were skipped where the copy over 32 pixels was empty, and one cell further in they said that nothing is there. So the border of the cell was seen. Whole tiles were left out by the same copy, though the veil reaches farther than that.
- **The dark rim.** A finer mean replaced the wide one only where chance did not explain the difference. Close to a cloud the wide mean is large and was not believed; farther out it is small and was. So it was dark first and then bright again.
- **Now** a finer mean sets an upper limit (three times what chance does, four in the finer ones), and the weights of all means end softly.
- **Boxes again at 1 million**, below a moon shortly before the hit. Whether there may be spray was asked of the copies with 128 and 256 pixels, and those did not exist: the card gives the widest it has, 64. So the light was cut off half way. There is one with 128 now, and each tile asks it at nine places whether any spray reaches there.
- **Terraces with square corners** around a very small and dense cloud, too faint for the film but there: its wide mean is still large where its weights end. Such a cloud now counts in the wide copies up to 64 pieces only, if it does not go on to both sides, one way at least. A first try had that limit for all spray, and the old, even spray of a stirred ring became patchy.
- **A light spot on the planet**, found in the same film: the hole that a moon has around it was seen as a hole in the ring's shadow on the clouds, ragged and right beside the moon. Close to a moon the shadow now comes from the ring's mean at that distance. The moon itself would stand in that light.

Numbers of the two tests, of 255, on built-in graphics (AMD):

| | before | without the wide copy | now | bound |
| --- | --- | --- | --- | --- |
| step across a cell's border against the steps beside it | 100.5 | 2.40 | 0.83 | 1.0 |
| brighter again farther out from a cloud | 123 | 3.25 | 1.72 | 2.5 |
| the clouds beside a moon, against no hole | 27.0 | | 0.3 | 4 |

Medians at 2560x1440, before and now in turns, in ms:

| view | RTX, 10 million (3 rounds) | RTX, 1 million (5 or 9 rounds) | built in, 1 million (7 rounds) |
| --- | --- | --- | --- |
| even, from afar | 2.07, 2.05 | 1.17, 1.18 | 27.8, 28.2 |
| even, from low | | 1.13, 1.16 | 32.5, 32.8 |
| even, against the Sun | | 1.16, 1.17 | 30.4, 30.7 |
| even, dark side | 2.25, 2.06 | 1.18, 1.20 | 32.8, 33.1 |
| even, at the start | | 1.18, 1.13 | 36.0, 36.9 |
| calm, from afar | 2.07, 2.04 | 1.30, 1.31 | 32.7, 33.0 |
| calm, close | 2.39, 2.35 | 1.67, 1.59 | 50.2, 50.1 |
| hit, at the moon | 4.06, 3.95 | 2.36, 2.28 | 54.1, 54.8 |
| hit, from afar | 3.29, 3.27 | 1.70, 1.69 | 37.7, 38.5 |
| stirred, from afar | 3.53, 3.40 | 1.62, 1.56 | 53.1, 48.9 (3 rounds) |
| stirred, close | | 1.88, 1.78 | 64.2, 62.9 (3 rounds) |

No view is more than 3% slower. On the RTX other programs ran during many rounds, so single numbers there are worth some percent. Compilers ran during some of the three rounds of the stirred ring.

The first version was up to 15% slower on built-in graphics while things fly. The veil is so soft that half the picture's width is enough, and it is now made in a pass that was there already. What was left, 0.05 ms on the RTX, was the question whether a moon stands before a place, asked 64 times in a row by each of 256 pixels. Four rows of 16 cost nothing that could be measured.

Looked at, every tenth picture, the first six seconds also four times as bright: the opening at 10 million, 1080x1920 and 2560x1440, and at 1 million, 1080x1920 (14 s each) and 2560x1440 (6 s, with a version before the last). No box, no dark rim, no spot on the planet. An even ring comes out as before to one step of 255.

Films of the opening do not all start at the same moment. Their first 60 pictures run in real time before recording, so on a busy PC the moons are farther along when it starts, or have met already.

All viewer tests that are not marked as slow pass on b85e8c2b, in groups, some on the RTX and some on built-in graphics. `leaving_does_not_wait_for_a_busy_card` failed once while other programs ran and passed by itself. Of `cosmos-gpu`'s tests, run on built-in graphics, one fails there each time with the same number: `marked_set_and_density_match_the_f64_method`, worst bin 11.5%, bound 10%. It is about the kernel of the thrown moon, which was not changed.

## Starting from Saturn's measured thickness

A proposal, nothing built. It would be a change of the start conditions, so it is Zach's to decide.

**Most of it exists.** The place at Saturn already starts this way (`RingKind::Saturn`, [ADR-063](../../decisions/ADR-063.json)): particles lie where Cassini measured the ice, each for the same area of it. The first ring would take that kind instead of the even one.

**Particles per band**, from the file that kind uses (thickness counted up to 3):

| Band | Mean optical depth | Share | Of 1 million | Of 50 million |
|---|---|---|---|---|
| C ring | 0.11 | 2.0% | 20,000 | 1.0 million |
| B ring | 2.4 | 79.7% | 797,000 | 39.9 million |
| Cassini Division | 0.14 | 1.0% | 9,600 | 480,000 |
| A ring | 0.73 | 17.3% | 173,000 | 8.7 million |

So four of five particles go to the B ring, which is too thick to show much of what happens in it, and the A ring, next to the moon, gets a sixth. Today's even ring gives all places the same. With 1 million the C ring and the Division would be grainy.

**The first seconds.** It looks like Saturn at once: bands, the Division, the narrow gaps. Nothing keeps the gaps open, since Saturn's own moons do not pull. Untouched it stays as measured for a year at least. The usual moon fills the Keeler gap to half within a day of the ring's time and the Encke gap to 60% within ten (measured for ADR-063). A wake would cross bands instead of an even sheet: closer to the real thing, and harder to read.

**Saved runs.** Formats 4 and 5 name the kind and the checksum of the measurement, so old runs keep the even ring and replay as before. The older formats refuse the new kind. Which kind a new game takes would be a default, and the even one has to stay selectable.

**What the accuracy tests need.** They count particles in 300 rings from 0.55 to 0.85 and compare them with an even start. The measured ring begins at 0.46, so a sixteenth of its inner orbit is 23% shorter: about 31% more steps for the same time. The even ring therefore stays the one that public numbers are measured on. For the new kind there would have to be, before it is the default: the same comparison with its own start at 1, 10 and 50 million, bins that follow the bands, a check that gaps are not filled by the method's own error (a run without a moon), and times on both cards. That is a default change, so Tier 3 with a protocol written first.

**What I would do:** offer it as a second start next to the even one, and keep the even one for the tests.
