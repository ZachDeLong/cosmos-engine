# How a world looks that breaks, and after

Tier 2, 26 December 2026. Step 3 of [the plan for 0.5](../../docs/PLAN-0.5.md), after [the handover](handover.md). Written before the code.

## What was wrong

Earth became a grey ball when its pieces took over, the sky and the other planets went away, and a day later it was blue again.

## What is known

- After an impact that covers a world in rock vapour, clouds of rock glow at about 2,300 K and 1.6 million W go out through each square metre ([Sleep, Zahnle and Neuhoff 2001](https://pmc.ncbi.nlm.nih.gov/articles/PMC31109/)). For the impact that made the Moon that lasted under 2,000 years there, and [Zahnle et al. 2007](https://sseh.uchicago.edu/doc/Zahnle2007.pdf) say about 1,000. Read in search results, not in the papers themselves.
- Ours, from that: energy over (surface times that flow). 4e31 J, the Moon-forming impact, gives about 1,500 years, which fits. Our Moon at Earth, falling in at 10 km/s: 3.7e30 J, about 145 years.
- At 2,300 K rock shines about 90 times as brightly as a sunlit cloud. Such a world is as bright by night as by day.
- Afterwards: steam for a world with water, some million years long (Zahnle et al. 2007), else a dark crust.

## How

1. The pieces are a layer in the game's own picture: its sky, its planets, its exposure.
2. Ground that has not moved shows the game's own globe. What has moved carries its place on the map with it.
3. While debris rains down, the glow of the rock clouds closes over the world, half an hour to three and a half hours after the hit. **When is chosen by eye; how hot and how long is worked out.**
4. The globe that follows is drawn by the same function, so nothing changes at the second handover. Whether a world is burnt is read from the run itself: files, replays and undo know it without a new format.

## What has to hold

| # | What | Bound |
|---|---|---|
| 1 | First picture with pieces against the last without | mean difference under 1 of 255 on the disc |
| 2 | The map on the pieces alone, without the globe's help, against the globe, by day, before the hit | correlation of brightness over 0.9 |
| 3 | Second handover, each picture against the one before | mean difference on the disc under 3 of 255 |
| 4 | Years of glow for the two cases above | within 10% of the numbers above |
| 5 | A burnt world after going back and forward, and from a file | the same |
| 6 | 2560 x 1440 on the RTX 5060 Ti | no picture over 100 ms, 99 of 100 under 16.7 ms |
| 7 | Without `--break-worlds` | all tests hold as before |

---

## What came out

26 December 2026, RTX 5060 Ti, `cosmos-viewer --belt known --break-worlds`. Our Moon at Earth.

| # | Bound | Came out | |
|---|---|---|---|
| 1 | under 1 of 255 | 0.000: before the touch one sees the globes themselves | **holds**, by how it is built |
| 2 | over 0.9 | **0.56, 0.73 and 0.76 at first, misses**; 0.95 after the changes below | **a miss, then mended** |
| 3 | under 3 of 255 | **4.3 at first, a miss**; 0.58 at most after the changes below. With the pieces ended 4.2 hours after the hit, not after a day | **a miss, then mended** |
| 4 | within 10% | 1,553 for 1,500 and 144 for 145 years | **holds** |
| 5 | the same | the same from a file; not burnt after going back to before the throw | **holds** |
| 6 | 100 ms; 16.7 ms | longest 52.5 ms; 99 of 100 under 14.8 ms, 16,795 frames | **holds** |
| 7 | all tests as before | see the commit | |

**2, after the misses.** How far away a pixel's ground is came from a sum of 16-bit numbers and from pieces that lie under the surface. Now the depth is counted from what the eye looks at, and ground lies where the ray meets the ball that it once was. The last 3% were the size of that ball, set after measuring how far the two maps were shifted against each other.

**3, after the miss.** Earth was blue again as soon as the pieces were gone. A run notes an end where its step ends, and with pieces that is a day after the touch, so the hit was always "just now". The time of the touch is now that of the handover less a day.

## What is not right yet

- Where the crust is ripped up, the map runs in small swirls, and the ground dug up is smooth grey. The pieces are 200 km wide.
- One hour after the hit there are round soft spots of light on the night side: single pieces.
- The glow does not light the debris around it or the Moon as much as it should.
- The heat is that of a fall from rest. A faster throw brings more, and the run does not say how fast it was.
- The years for a graze go by the mass that flies on. That is rough.
- Steam and crust after the glow have not been looked at in a picture yet, only in numbers.
- Tried with our Moon and Earth only.

## A jump at the touch, found in a film

27 December 2026. The picture was still up to the touch and then jumped by 0.015 radii of the Earth, 6 pixels of 2,240, in one frame. The run puts the Earth in the middle of the two there, and the camera went along. It now stays: 0.0001 radii at most from one picture to the next. `a_hit_can_be_taken_back` looks at it, and fails without the change. `a_film_for_a_phone` makes the pictures.

## The look, second try

27 December 2026. Zach on the first film: "ngl looks like ass". What it was, and what was done:

| What one saw | Why | Now |
|---|---|---|
| a grey hole, a grey Moon | heat was shown 2.8 times lower, a setting for the impact that made the Moon | by its own heat, with the rule of the clouds |
| black blobs | cold crust painted on hot melt, no light in shadows | next to no crust under hot vapour |
| blue Earth beside the hole for an hour | the glow began after half an hour | it begins at the hit; 0.03 to 1.5 hours |
| rings in the map | ground carried far still had its map | no map after 0.05 to 0.16 radii |
| soft balls | single pieces | spray sooner, and what has come down is part of the clouds |

How long debris takes: a way that skims the ground takes half an orbit, 0.7 hours, to the far side; higher ways take longer. This is our own sum. That debris goes round the whole Earth on such ways is published (Zahnle and others, read in search results only).

The bounds above, again: 1: 0.000. 2: 0.953. 3: 0.46 of 255 at most. 6: 99 of 100 pictures under 14.8 ms, longest 50.7 ms, 16,835 pictures. All **hold**.

**Still not right:** at 40 to 60 minutes some debris on the night side is still round. The colours are redder than true. In the middle of the loose Moon the dust is grey. The hot vapour does not cool.

## The look, third try: a volume

27 December 2026. Zach on the second film: "better but still not high enough quality", and "look into how universe sandbox approach. or think of a different one. needs to look very realistic".

**How others do it**

- *Universe Sandbox* keeps its worlds round and paints on them: a shock runs over the ground as heat, throws out fragments at its edge ([September 2021](https://universesandbox.com/blog/2021/09/codename-fire-ring-update-28/)). Since March 2025 hot things give light by their temperature, and only what is hot has glare around it ([update 35](https://universesandbox.com/blog/2025/03/space-in-a-new-light-update-35/)). Its trial with particles (2019) was held up by how many are needed ([devlog](https://universesandbox.com/blog/2019/12/sph-devlog-1/)). Read by a helper; how clouds are drawn is not said there.
- *The film of the Moon's origin* by Kegerreis and others ([paper on how it was made](https://astro.dur.ac.uk/~rjm/papers/sc22_sci_viz.pdf), read): up to 10^8 particles. What is denser than 2,500 kg/m3 is drawn as particles, what is thinner becomes a volume of cells by the particles' own kernel; colour, opacity and glow come from material, density and energy. Not live: Houdini and Redshift.

**What we took:** the second way, live. From Universe Sandbox: glare only around what is hot.

| What one saw | Why | Now |
|---|---|---|
| brown smoke with no depth | single soft discs, all at one depth | a box of 160^3 cells: each ray adds up glow and sunlight, with shadows inside the cloud (`haze.rs`) |
| one flat orange | light grew too little with heat | colours of a black body; brightness as exp(-24,000 K / T), to the power of 0.6 |
| fire that does not shine | no glare | what glows by its own heat spreads over the picture (`glare.rs`) |
| grey fog and balls instead of the Moon | cold rock turned to dust as soon as melt | it holds together longer, keeps its map, and what breaks off is ragged |
| marble | noise bent by noise | stirred along lines of equal height, as winds do, with billows on top |
| coarse shapes | 100,000 pieces: 1,200 for the Moon | the film has 1.5 million; the game still 100,000 |

The visible layer of the vapour is held near 2,300 K, where drops form: the published layer for the impact that made the Moon ([Lock and others 2018](https://arxiv.org/pdf/1802.10223), seen in search results).

**By eye, not worked out:** how thick the clouds are, how soon thin debris cools (sooner where there is little of it), the wisps inside a cell, glare (13% of the light), the pattern of the clouds.

**The bounds again:** 1: 0.000. 2: 0.952. 3: 0.55 of 255 at most. 6: longest picture **120.9 ms at first, a miss**: the box and the glare were made on the window's thread. Now they are made beside it: longest 29.4 ms, 99 of 100 under 15.0 ms, 21,437 pictures. The game's tests: 576 passed. The crash's: **two failed at first**: a card can lack writing to a picture of 16-bit numbers, so the light of the box goes through a buffer now; all pass since.

## The look, fourth try: what the pieces say

27 December 2026. Zach had the third film looked at by Codex, which said: the Moon stays too whole, the fire looks as in air, the Earth stays too round, it glows too evenly, and at the end it looks like a star. So the run itself was asked, before anything was changed: `cargo run --release -p cosmos-crash --example shape`, 100,000 pieces, our Moon (3,467 km) at 14.9 km/s and 60 degrees. The film goes from 0.3 hours before to 2.4 hours after the touch.

| Codex | The run | Whose fault |
|---|---|---|
| Moon too whole | after 12 minutes its axes are 1.74 : 1.60 : 0.54 of its first radius, after half an hour 42% of it hangs together, 45% of its rock is over 2,000 K; half a Moon flies on | the camera: it looked at the flat side |
| Earth too round | dents and bulges of 100 to 500 km, 2 to 8% of the radius; more is not to be had from a body with 1/81 of its mass | in part the picture: a painted ball lay over them |
| glows too evenly | most ground stays unmolten for hours; hot debris lies in a band from the hit onwards, and by 6 to 12 hours most on the far side | the picture: its glow went round by a formula |
| fire as in air | nothing in the run billows | the picture |
| like a star | clouds of rock at 2,300 K are published, their pattern is not | the picture |

**Now:** a map of 48 x 48 cells, made of the pieces for every picture (`fell.rs`), says how high the ground stands, where hot debris lies and how hot it is. The glowing clouds follow it, and so does the edge of the world. What the vapour's winds bring closes over the rest later than before: 0.05 to 3.8 hours, **by eye**, thinner and cooler, with dust and steam before it. Until 4 hours after the hit all that goes over into the even glow of the globe that follows. The streaks of the debris point away from the hit. The clouds are dark banks with hot gaps between them.

**Still by eye:** the banks' pattern, how dark they are, the dust before the glow, when the winds have closed over all.

**Limits of the numbers:** a piece is 230 km wide, so dents of that size are at the edge of what the run can tell; rock here has no strength, which matters for a body as small as the Moon; no crust, sea or air is in the run.

**The bounds again:** 1: 0.000. 2: 0.952. 3: 1.50 of 255 at most. 6: 99 of 100 pictures under 14.9 ms, longest 36.7 ms, 23,472 pictures. All **hold**. Crash 14 tests passed, game 576. A film showed the dust come all at once three minutes after the hit; it spreads from the hit now, and no picture of 1,321 stands out from its neighbours any more.

## The look, fifth try: what becomes of the Earth

27 December 2026. A review of the fourth film, passed on by Zach: Earth looks like two materials, modern on one side and glowing on the other; between them should be boiling seas, steam, burnt land, glowing cracks and fragments that come back. Also: an even collar around the Moon at first, a grey Moon while it is torn, an egg before the touch.

**What is known.** [Citron and Stewart 2022](https://arxiv.org/abs/2201.09349) (read) ran nearly this case: bodies of up to a Moon's mass at 1.1 to 2 times the speed of escape, at 0 to 60 degrees, for 24 hours. Even their largest melt the ground only in part at 60 degrees, where they hit and downrange of it. A vapour of rock goes all around the Earth and holds more than enough heat for one ocean (5e27 J); it glows at 2,300 K for 1 to 100 years. So a half molten Earth is right, and a blue other half is not.

**Our own sums.** At 2,300 K 1.6 million W reach a square metre: a millimetre of sea boils away in 2 seconds, 4 km of it in some 80 days. So there is steam at once and a sea below it for months. Halfway round takes a fragment 0.7 hours at the least.

| Remark | The run | Now |
|---|---|---|
| egg before the touch | true: 5% longer than wide 6 minutes before, by the Earth's pull | as it was |
| even collar | the run's worlds are smooth balls | thrown out in rays, **painted** |
| grey Moon | in part true: 41% of its rock is over 2,000 K, 59% is not | dark broken rock, and patches where one sees down to hot rock; how many follows how far it is drawn apart, where they are is **painted** |
| two materials | neither sea nor air nor anything smaller than a piece is in the run | the map of the pieces remembers for how many hours each place has had hot debris in its sky; by that come steam, dust, burnt land, cracks and glow, one after the other |
| nothing comes back | half a tenth of a Moon is aloft, in few pieces | small strikes, from near to far by the time they fly; where each one falls is **painted** |
| little debris at the end | the picture took it away near the ground | less of it is taken away |

**How much of the Moon hangs together depends on the number of pieces:** after an hour 22% with 100,000 and 10% with 400,000. After half an hour it is 42 and 43%.

**What the numbers do not say.** How fast steam and smoke spread, how dark burnt land is, how wide the cracks are and how many fragments come back were set by eye. The scale of the stages (0.075 hours of a sky full of hot debris) too. The Earth's map is not changed for good: what is burnt is drawn over it.

**The film** is joined from two runs of the same setting: in the first the steam came all at once three minutes after the hit (picture 350), because nothing was drawn over the Earth until something glowed. That is mended; the first 370 pictures are from a new run and go over into the old one within 20. Two runs on a card are not equal to the last bit, so pieces differ a little there. None of the 1,320 pictures stands out from its neighbours.

**The bounds again:** 1: 0.000. 2: 0.952. 3: 1.63 of 255 at most. 6: 99 of 100 pictures under 15.0 ms, longest 29.8 ms, 23,433 pictures. All **hold**. Crash 14 tests and the game's suite passed.

## The look, sixth try: debris, and the first minutes

27 December 2026. A second review by way of Zach (ring too clean, plume like a fire, cracks all of one size, little left around the Earth; wants fragments that fall back, vapour that leaves, an Earth that settles), and two pictures from Zach of faults at the touch: a pale sliver and a dark seam beside the Moon, flat sides, specks, a blotchy edge of its night side, a shadow with corners.

**What the run says** (`examples/shape.rs`, 400,000 pieces, one run):

| Hours after the touch | Came down since the last look, from over 1.15 radii | Mostly at, from the hit | Held and still up | Earth's ground from a ball, in the mean |
|---|---|---|---|---|
| 0.35 | 8 | 30 to 60 degrees | 1,062 pieces | 209 km |
| 0.5 | 153 | 90 to 120 | 784 | 133 km |
| 0.65 | 79 | 90 to 150 | 627 | 163 km |
| 0.8 | 60 | 90 to 180 | 529 | 127 km |
| 1.0 | 30 | 120 to 180 | 452 | 123 km |
| 1.4 | 9 | 120 to 180 | 368 | 98 km |
| 2.4 | 0 | | 369 | 74 km |
| 12 | 1 | | 306 | 25 km |

So most of what falls back does so within the first 1.5 hours, first at 90 degrees and last on the far side. The painted strikes of the fifth try follow 0.12 + 0.75 hours for each half turn, which was set before this was measured; it gives 0.5 hours at 90 degrees and 0.74 at 150, in line with the table. The Earth does settle in the run, from 209 km to 74 km within the film, and the picture has followed that since the fourth try; nothing is added to it.

**Faults at the touch, and why.** One pixel at the Moon's edge added up pieces of both worlds, and the mean of two places is a third one: a wrong spot of the map, and at a wrong depth. Now such a pixel belongs to one of the two. The rest was that the Moon is only some 26 pieces wide. While it holds together (until 0.1 hours) it is drawn as one body whose height is the smoothed height of its pieces, so its egg shape is still the run's. Shadows between two worlds that are whole are worked out from balls; the picture from the Sun is read with soft weights.

**From the run:** where debris flies. What is alone is drawn out along the way on which it falls, worked out for a point mass, so trails are curved as the orbits are. How long they are is **painted**: it stands for a spread in speed that the run does not tell. **Painted** altogether: vapour that leaves (vapour of rock at 2,300 K lies within some 50 km by its own weight, so what is seen higher up is meant as what was thrown there), cracks in three sizes, rays of the first burst.

**Three more faults came to light on the way.** The map of the Earth's ground took pieces of the Moon for ground when it was near, up to 15% of a radius too high, and their heat too; so the fourth and fifth film had it slightly wrong around the hit. The Moon's night side was red before the touch, from rock of the run's Earth that is warm from the start and lies open there; now nothing shines before the hit. And the globe of the game, still a ball, looked out from behind the egg.

## A direct hit

27 December 2026. Zach asked: "what about a direct hit". The same Moon at the same 14.9 km/s, at 0 degrees where the film before had 60. Nothing in the physics was changed.

**What the run says** (`shape.exe 100000 0 1.5`, 100,000 pieces, one run; the film has 1.5 million and was not measured):

| Hours after the touch | Moon's rock molten | Over 1.15 radii and held | Earth longer (+) or shorter (-) along the hit | Earth's ground from a ball, in the mean |
|---|---|---|---|---|
| 0.05 | 62% | 0 pieces | +43 km | 78 km |
| 0.2 | 93% | 1,120 | -290 km | 629 km |
| 0.35 | 97% | 699 | -563 km | 584 km |
| 0.8 | 100% | 1,880 | +135 km | 510 km |
| 1.2 | 100% | 343 | +711 km | 462 km |
| 2.4 | 100% | 968 | +371 km | 388 km |
| 6 | 100% | 394 | -196 km | 165 km |
| 12 | 100% | 391 | +48 km | 73 km |

The Moon does not come out again: 0.01 of a Moon flies free, the rest is held. It opens a hole, the hole closes, and a column of melt stands up where it was after some 0.7 to 1.2 hours, falls back, and the Earth goes on swinging for hours. **Not proven:** the run has no strength of rock and one number of pieces was tried, so how high the column goes may depend on both.

**What the picture had wrong head-on**, all because it was made on a graze: everything went white, since much more rock is hot at once; streaks pointed outward although most of it was falling back by then; ground that a wave lifts, still cold, was drawn as clouds and as grey balls; and rock of the run's Earth that is warm from the start shone through as red spots.

**Four full films were thrown away**, the first for two faults that the graze had never shown:

- *Ground lit up in patches as the wave went through, and went dark again.* `shape.exe 400000 0 1.5` at 0.2 hours, 60 to 90 degrees from the hit: the top tenth of the ground is at 3.52 g/cm3 and 1,796 K or more, against 3.27 and 1,650 before; at 0.35 hours it is 3.24 and 1,738. So the ground is pressed together, warms and lets go again. Real ground at the very top is under no such pressure. The picture now takes the heat a piece has once it is let go: its temperature over (density / 3.27)^1.3. The power was set to fit those two numbers with some room (1.1 fits them just).
- *A grey dome beside the hit, there from one picture to the next (picture 367).* The Moon counted as a body of its own until its middle was 0.6 radii deep, and then no more at once. And a place belonged to whichever world was nearer, so ground of the Earth took the colours of the Moon. Now a piece belongs to the world it came from, and the Moon stops being its own slowly, after 0.1 hours.

The second had a jump of the whole globe at 0.211 hours (picture 545): when the Moon stopped being its own, its rock counted for the middle of the Earth. What fell in no longer does. It also had white specks on the night side, which I first took for cloud and mended in the wrong place twice, so the third and fourth film had them too. A look at each layer by itself showed it: a piece that is a little loose is shaded as a ball that faces the eye, and in the night that side is in the Sun. Near the ground of the Earth it now faces up. With 400,000 pieces the fault hardly shows; what is seen of single pieces has to be looked at with as many as the film has. `nothing_jumps_in_a_direct_hit` now goes through the first 0.22 hours as slowly as the film: before the mend it found the jump (2.77 of 255 between two that change by 0.7), after it nothing. It needs 400,000 pieces: with 100,000 single steps of the run show as small ticks (1.1 against 0.65), at the same bound. In the game, with 100,000, those ticks are there.

**Now:** thick debris is less bright than its amount alone would give, streaks fade between 0.5 and 1.5 hours, and cold ground lifted by less than some 0.15 radii is no longer drawn as cloud or balls, and faces up. The last hides pieces that the run has. All of these were set by eye.

**The bounds, for the sixth try and the direct hit together** (one state of the code): 1: 0.000. 2: 0.952. 3: 1.74 of 255 at most. 6, on the graze of the game at 45 degrees with 100,000 pieces: 99 of 100 pictures under 15.0 ms, longest 29.5 ms, 24,246 pictures. All **hold**. Crash 14 tests and the game's suite (569, 48 of them left for a card alone) passed; of those 48 the look, the jumps and the speed were run. How fast a direct hit runs in the game was not measured.

The speed test missed its own time once on the way: the sixth try as first filmed took over 420 s for a day after the hit. Drawing that nobody saw was taken out (vapour that has long left, the Moon's height map after it is no body any more, ground under glowing cloud, trails after some 14 hours). It now takes 412 s, so little room is left.
