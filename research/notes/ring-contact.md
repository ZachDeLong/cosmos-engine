# Where the moons of the opening meet the ring

Exploration, 30 December 2026. Branch `claude/ring-contact`, from `claude/v0.5` at 216ec7cb. The measures are in [ring-contact.py](ring-contact.py); its pictures come from the ignored test `the_first_opening_at_its_moments`.

## What was wrong

Two moons go through the first ring and hit each other. The ring looked like a sheet of paper that cuts two balls, and a white flash hid the hit.

| Seen | What draws it |
|---|---|
| A straight waterline across each moon | The ring is laid over the moons afterwards. `open()` hid it behind a ball by one hard step where the plane meets the ball. |
| The same line, a second time (found only after the first new pictures) | The moon's own light had two steps exactly at the plane: the ring's shadow, which takes 60% of the sunlight, and the light the ring lends back, 1.0 on the sunny side and 0.3 on the other. |
| The sheet over the lower half | Right as geometry: the ring lies between the eye and that half. It was the bare, even ring right up to the moon. |
| Dots along the cut | Grains painted on the moon below 0.07 radii, and a dark band up to 0.3 radii (`moon_fs`). |
| A moon that goes smooth, at 2.6 s of the old film | Its finer map arrives. A new fine map began blurred over eight pixels and without the finest ground, whatever had been there, and took half a second to come out (`shows` in `planet_draw.rs`). My first answer, the merger, was wrong: the moons touch only at 2.70 s. |
| A moon with another face after the hit | At the merger its mass passes 1.5e-5, and `looks_like` gave it the face of another, larger moon. |
| Black streaks behind the moon | Two things. **A shadow** along the orbit: half an ellipse 4.5 radii long, for the Sun stands 12.5 degrees over the ring; the ring in it is all there (1.1 of its usual matter). **A lane**, the wedge that runs out to the ring's edge: the front moon came in from outside and hit all the ice on its way. It is truly empty, 0.00 to 0.02 of the usual matter, two radii wide, with 0.9 to 1.0 of it right beside (1M tracers, at 2.6 and 3.2 s). At first I took all of it for shadow, for I had only looked along the orbit. |
| A jump of the whole picture at the touch (hidden by the flash until now) | The opening's camera aims at the first moon, and when two become one that moon is at once in the middle of both, a radius away. |
| Moons that overlap before the flash | They do not. One stands behind the other. Drawn and touching radius are the same number (`disc_radius`), and flash and touch are the same moment. |

## What is known

- The ring is 10 to 100 m thick ([review](https://ar5iv.arxiv.org/html/1701.04641)). These moons would be 4,420 km in radius if the planet were Saturn. A true ring would meet them in a line too thin to see.
- Daphnis, 8 km across, lifts the edge of its gap by almost 4 km, about its own radius, and those walls throw ragged shadows ([PIA11677](https://www.jpl.nasa.gov/images/pia11677-new-heights-for-edge-waves/)). The edges are grainy and soft with a wisp near the moon ([PIA21056](https://www.nasa.gov/image-article/realm-of-daphnis/)).
- Prometheus draws soft channels and streamers out of the F ring ([PIA11553](https://www.jpl.nasa.gov/images/pia11553-shadow-and-streamer-channels)).
- Pan and Atlas wear ridges of ring ice along their belts, on Pan about a tenth of its volume ([Buratti and others 2019](https://discovery-pp.ucl.ac.uk/10075919/1/2019_buratti_aat2349_CombinedPDF_v6.pdf), [Charnoz and others 2007](https://sci.esa.int/web/cassini-huygens/-/41937-charnoz-s-et-al-2007)).
- The edge of a shadow 4.5 radii long is 0.3 pixels wide with Saturn's Sun and 2.7 with the larger one the program uses. A sharp shadow is right on a flat ring. Only ice that stands up out of the plane can soften it.
- The moons meet at 0.35 of the ring's unit of speed, 4.8 km/s. By [our table](true-rock.md) ice at 4 km/s is 690 K in the shock, at 8 km/s 2,100 K. Glowing matter is as bright as ice in Saturn's sunlight only from some 1,250 K on. So there is no light to be seen at this hit, only white powder in the Sun. Laboratory flashes from ice at 4.5 to 5 km/s [are measured](https://repository.londonmet.ac.uk/6112/1/MAPS2020Accepted.pdf), but they are faint.

## What is simulated and what is drawn

Simulated, and not touched here: where the ring's particles are, the empty lane a moon sweeps, the pile beside it, what splashes. Where the shadow of the debris fell on the ring it was also drawn over a moon standing before it; the glow had hidden that. Drawn: shreds and holes within some radii of a moon that drift with the flow past it, how high that ice stands, the powder before the moon, the ice on its belt. They are painted because a tracer stands for far more ice than one piece, and the lane has no detail below that. The height is borrowed from Daphnis and is the largest liberty: it takes a much smaller moon's behaviour for a big one.

## Bounds, set before the new pictures

Same view, 1080x1920, 10M unless said. "Old" is the same moment with the old shader.

| What | Measure | Old | Bound |
|---|---|---|---|
| Waterline is no line | Share of the visible belt whose strongest step lies within 1.5 px of the cut; for moons with 50% or more before | 82% (1M, 3.2 s, moon 0) | at most 30% |
| And weaker | Contrast 2 to 8 px above and below, the same moons | 0.16 (same) | at most 0.10 |
| Soft streak | Median width of the shadow's edge, 10 to 90% | 3 to 6 px | 8 px or more, at most 0.5 radii |
| Ragged streak | Scatter of that edge about the true outline | 0.022 to 0.05 radii | 0.04 or more at 2.6 to 3.2 s |
| No white flash | Pixels over 235 in the first second after the touch (film) | 2.04% | at most 0.05% |
| No blow | Mean change of light at the touch, against the picture before (film, 30 a second) | 20 times | at most 3 times |
| Touch | Gap between the discs when the first debris shows | right by construction | within 2 px |
| Face | The moon that is left keeps its face | changes | the same |
| Time, RTX | 2560x1440, at 1M and 10M | | at most 0.5 ms more |
| Time, built-in | 2560x1440, 1M | | at most 5% more |
| Simulation | Positions after the same steps | | the same to the bit |

A step between pictures counts as a miss if it can be seen in the film, whatever the numbers say.

## What came out

The same view and moments ([raw numbers](ring-contact-results.txt)). The pictures were measured before the shader was split in two (below); on the RTX the split changes no pixel at four moments, 1M.

| What | Now | Bound | |
|---|---|---|---|
| Waterline is no line | 2 to 8% of the belt | 30% | held |
| And weaker | 0.03 to 0.09 up to 3.2 s; 0.15 at 5.0 s (before: 0.25) | 0.10 | held, but for 5.0 s: **missed** |
| Soft streak | 6 to 15 px; 6 and 7 px for the rear moon at 2.0, 2.6 and 2.8 s | 8 px | **missed** for three of twelve |
| Ragged streak | 0.054 to 0.108 radii at 2.6 to 3.2 s | 0.04 | held |
| No white flash | 0.000% | 0.05% | held |
| No blow | 1.2 times | 3 times | held |
| Touch | the same number for drawing and touching | 2 px | held by construction |
| Face | the same, by test | the same | held |
| RTX | 0.1 ms more at 1M and at 10M | 0.5 ms | held |
| Built-in | 33.1 to 35.3 ms, 6.6% more | 5% | **missed** |
| Simulation | the same to the bit at six moments, 1M | the same | held |

The blow at the touch was 3.6 times at first. What was left of it was the camera, not light, and the film showed that; it was mended after the bound had been missed once.

On built-in graphics it was 33% at first. Taking parts out one at a time showed that not what the moons do was dear, but that it stood in the shader at all: the same shader without that part took 34.0 ms, with it 43 to 44, even with every moon's share switched off. So the ring has two shaders now, and the large one draws only the tiles around a moon. The full look would still cost 21% there. Slow cards get a lean one that ends at 3 radii instead of 8. Their waterline is gone too, but the shadow farther out is as sharp as before, 3 to 4 px.

The 10M times on the RTX are from before the split; a repeat afterwards gave 0.1 to 0.3 ms more, but a compiler was running at its end, so it does not count.

## Together with moons that break

After the merge with [moons that break](ring-moons-break.md) the whole opening was looked at again, at ten moments from 1.6 to 13 s. No bounds were set for this part beforehand; it is judged by eye and by tests.

- **The waterline came back while the break ran.** The shards took their distance from their moon from where it stood as the break began, so the bare belt slid off it as it flew on. They take it from where the moon is now. And the ring was no longer stirred, for the pieces had no speed there and faded with the first crack: they have the speed of their shards now, and stir until 60% of the moon has come loose.
- **A shadow came at once.** The shards throw the front moon's shadow on the other one, whole moons did not. Whole moons do now, so it comes on slowly as they close in.
- **The night shone through** between the shards at 3 pixels of 16,604. They overlap by 1.2% until they break off. The silhouette is now the same to the pixel (3 off before).
- **The lane's edges** were as clean as a knife's. The lane itself is simulated and stays. Its edges are drawn ragged and thinning out, by noise that goes round with the ice, and only shifted along the orbit: a round gap keeps its edge, and what is torn across the ring gets drawn out as it shears. The bright round patch beside it is ice splashed off the rear moon, smeared by the blur that spreads few tracers; the same noise breaks it into shreds. Slow cards leave both out.

| | Before | Merged |
|---|---|---|
| Largest jump of light between two pictures, 2.3 to 7 s of the film | | 1.2 times the usual change |
| Pixels over 235, the same span | | 0.000% |
| RTX, 1M, at 2.0, 2.6 and 5.0 s | 1.06, 1.01, 1.82 ms | 1.22, 1.10, 1.78 ms |
| RTX, 10M | 2.60, 2.60, 3.18 ms | 2.77, 2.70, 3.22 ms |
| Built-in, 1M, at 2.6 s | 33.8 ms | 36.2 ms: 7% more, bound 5%, **missed** |

The times are of the ring and its moons without the break itself, which [has its own](ring-moons-break.md).

## Third round: no teeth, finer ice, and a view from the side

Seen at full size, the shadow and the lane had long, even, black teeth with hard tips, like torn paper. The bound on raggedness had asked for that, and it was met, so it rests now. Set before the new pictures of this round were seen:

| What | Measure | Bound |
|---|---|---|
| Soft shadow | Median width of its edge, 10 to 90%, 1080x1920 | 12 px or more |
| Softer with distance | The same for the far third of the edge against the near third | at least 1.4 times |
| Dark, not black | Light of the ring in the middle of the shadow, against the lit ring beside it (linear) | 3 to 15% |
| No teeth | Scatter of the half-light line about a smooth one, for the shadow and for the lane | at most 0.05 radii |
| No hard tips | Share of the lane's edge that goes from 80 to 20% within 2 px, up to 9 s | at most 5% |
| Open to the eye (new view) | Distance of the two discs on the screen at the touch, against the sum of their radii | at least 0.8, and the touching place hidden by neither moon |
| Time | as before: RTX at most 0.5 ms more than before all this, built-in at most 5% more | the same |
| Simulation | Positions after the same steps | the same to the bit |

The rest is by eye, at full size and in motion: strands of many sizes that thin out, and grains in the ice between the moons.

### What was changed

- **Nothing is shifted any more.** The teeth came from looking the ring up a little to one side, by one size of noise. Now one field of strands (`stir::strands`: five sizes, the large ones long and the small ones nearly round, turning with the ice) says how much ice is left where an edge leaves only a part. Where all or nothing is left it does nothing.
- **The shadow** gets wider by 0.075 of the way it has fallen; the Sun alone would make that 0.005. 4.5% of the sunlight stays in it. The planet's light by itself gives less; both numbers are by eye.
- **The lane** thins out over 0.0085 of the ring's unit (0.4 moon radii), and is filled in where it closes. That it is empty in its middle is still from the simulation.
- **Moons that break threw their shadow twice**, once as balls and once as shards, and it went from grey to black as the shards took over. The shards now only add what the balls leave lit. By test: 1425 before, 1425 after, on 45 places.
- **The moons' dark side** got 0.62 of the light that the ring seems to have. This ring is a tenth as thick as Saturn's and shown brighter for it, so that was too much: 0.07 now.
- **A recording began up to 1.5 s late** in the opening, because time ran on through the sixty frames before it. The moons wait for it now.

### The view

The old view looks along the line on which the moons meet. Eight were tried, all on film. Square to that line, from the side the Sun shines on, both moons are seen whole until they touch.

| View (start: yaw, pitch, distance) | At the touch | Seen |
|---|---|---|
| Old: -0.50, 0.12, 0.80 | 0.45 to 0.50 | one moon hides the other and the place where they touch |
| Low: -1.45, 0.22, 0.92 | 0.95 | open; the ring is narrow, lane and shadow lie in one line |
| **Chosen: -1.40, 0.36, 0.95** | 0.93 to 0.94 | open; lane, shadow and torn ice lie apart from each other |
| Higher and farther: -1.40, 0.42, 1.15 | 0.94 | the same, with moons a seventh smaller |

"At the touch" is the distance of the two discs on the screen against the sum of their radii, worked out from the moons' places in the run. The price: the moons are smaller in the picture than before, about 90 pixels across at the touch in an upright film, and there the planet comes in only as they touch. In a wide picture it is there from the start.

### What came out

The pictures were measured with the old view at seven moments, 10M, before the grains and the lean strands of slow cards were added. They were not measured again.

| What | Now | Bound | |
|---|---|---|---|
| Soft shadow | front moon 12 to 26 px; rear moon 8 to 13 px | 12 px | front held, rear **missed** at four of five moments |
| Softer with distance | front moon 0.6 to 2.6 times, rear 0.7 to 2.8 | 1.4 times | **missed** at four of twelve: at 1.6 s for both, at 2.0 and 2.8 s for the front one |
| Dark, not black | front moon 5.8 to 6.9% from 2.0 to 3.2 s, 11.8% at 1.6 s, 17% at 5.0 s; rear moon 11 to 27% | 3 to 15% | front held but for 5.0 s, rear **missed** at three of five (too light) |
| No teeth | shadow 0.03 to 0.10 radii, lane 0.01 to 0.17 | 0.05 | **missed** for most. To the eye there are none: the number also counts the bends of the edge itself |
| No hard tips | 0 to 1% of the lane's edge, 14% on one side at 5.0 s | 5% | held, but for that one |
| Waterline, from the first round | contrast 0.03 to 0.11, 0.12 at 5.0 s; a line on 2 to 8% | 0.10; 30% | contrast **missed** at 1.6 and 5.0 s |
| Open to the eye | 0.93 to 0.94, worked out | 0.8 | held |
| RTX, 1M | 0.05 to 0.24 ms more | 0.5 ms | held |
| RTX, 10M | 0.1 to 0.3 ms more | 0.5 ms | held |
| Built-in, 1M | 19% more in two pairs, on a busy machine | 5% | **missed**. Slow cards have had leaner strands since; that is not measured |
| Simulation | no step of it was changed; the moons' places are the same in every printed digit at seven moments | to the bit | the ring's own particles not compared again |

## Limits

- The height of the stirred ice, how dense the powder is and how fine the shreds are were set by eye. Nothing measured says what a ring would do around a moon of this size.
- How ragged the lane's edges are is by eye. That it is empty and as wide as the moon is from the simulation.
- With `--merge-moons`, and on slow cards, there is still one whole moon after the touch and a burst that goes out evenly.

What would change this: a ring simulation with pieces that hit each other close to the moon, or a picture of a large body inside a ring.
