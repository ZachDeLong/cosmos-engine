# A black hole

25 December 2026 · Claude · as it is in version 0.4.

**In short.** The hole now spins, from 0 to 0.998, with a slider. Its light follows Einstein's equations and was measured against a separate program, GYOTO, two published tables and the paper behind Interstellar: [all 42 gates pass](validation/black-hole-spin-final.md). The first picture is the accurate one, seen through a camera that you can switch off (B). It opens on [a giant that is hardly fed](#the-first-picture); a quasar is one click away. The film's colours are one key away (M). On an RTX 5060 Ti the hardest view runs at 83 pictures a second in 1440p.

![Accurate on the left, the movie look on the right, at spin 0, 0.6 and 0.998](images/hole-spin.jpg)

**[You fall in, 10 seconds](media/hole-fall.mp4) · [A star is torn at spin 0.9, 10 seconds](media/hole-star-spin.mp4)** (both in the movie look)

## 1. What you see

### The first picture

![A giant black hole that is hardly fed: a white glow around the shadow, and a disc that gets darker and browner outwards](images/hole-first.jpg)

40 billion Suns, 1% of the light it could give at most, no spin. Seen from 80 GM/c² away, 9 degrees above the disc. It replaced the quasar on 25 December: that disc is so hot that all of it is white, and it looked like a sheet of paper.

| Worked out | Chosen, by us |
|---|---|
| How light bends, and the thin line around the shadow: light that went around the back | Which hole. Its mass is that of the heaviest one [weighed by its stars](https://arxiv.org/abs/1907.10608), which is not known to have a disc. Food and spin |
| How hot the disc is: 8,800 K at its hottest, 2,600 K at its edge. So it gets darker and redder outwards | **That the disc ends at 90 GM/c².** [It may end sooner](../research/notes/disc-edge.md) |
| Why the left side is brighter: its gas comes towards you | The pattern in the gas, though it turns at the true speeds |
| | The exposure and the glare |

### The rest

**Spin** drags space around. The shadow's left side, where the hole turns towards you, gets flat and moves in. The disc comes closer: from 6 GM/c² at spin 0 to 1.24 at 0.998.

**True discs are not orange.** They are so hot that they are blue-white. The colour follows from two sliders, the hole's mass and what it eats. A heavier hole is cooler, a hungrier one hotter:

![Five holes](images/hole-known.jpg)

| | Suns | Hottest place | What is really there |
|---|---:|---:|---|
| A quasar | 1 billion | 54,000 K | Such a disc, most likely |
| [Cygnus X-1](https://arxiv.org/abs/2102.09091) | 21 | 6 million K | Such a disc, in its bright state |
| A giant, hardly fed | [40 billion](https://arxiv.org/abs/1907.10608) | 8,800 K | [About the least food](https://arxiv.org/abs/astro-ph/0308036) with which discs stay thin |
| [M87*](https://arxiv.org/abs/2105.01173) | 6.5 billion | 4,400 K | **No thin disc.** Thin, hot gas that hardly shines |
| [Sagittarius A*](https://arxiv.org/abs/2311.09478) | 4.3 million | 8,800 K | **No thin disc**, as M87* |

So an orange disc needs so little food that nobody expects a thin disc there. M87* and Sagittarius A* are shown as if they had one, and the screen says so.

**A very heavy hole that spins fast has a dark disc.** At 100 billion Suns and 1% of the most light, more spin makes the middle hotter, from 7,000 K at spin 0 to 19,700 K at 0.998. Farther out the disc gets cooler, at 20 GM/c² from 5,400 K to 4,100 K, because a faster hole makes the same light from less gas. Seen from outside, most of what is dark then glows in infrared. The screen says so, and the exposure slider shows more of it.

**No stars beside the disc.** It is a million million times brighter. The screen says it in one line, and E exposes for the stars instead.

**What is real here?** is a link on the screen:

| Measured | Worked out, and checked | Made up | Left out |
|---|---|---|---|
| The 9,096 stars. Mass and food of the named holes | The way of light and how long it takes. Its shift in colour and brightness. How hot the disc is at each distance. How fast its gas goes. Its colour for an eye. What your own motion does | The disc's pattern, though it turns at the true speeds. Where the disc ends: at 90 GM/c² for the giant, 23.5 for the others. The Milky Way. The camera | Gas above and inside the disc, jets. Light the disc throws on itself: near a fast hole about a third of what its innermost part sends out |

**Where a real disc ends:** a quasar's at some [200 to 2,000 GM/c²](https://arxiv.org/abs/astro-ph/0201001), where its own weight tears it up, that of Cygnus X-1 at most at its star, a million away. We cut it at 23.5 so that there is a picture. The giant's own weight would tear its disc up somewhere [between 30 and 200](../research/notes/disc-edge.md), depending on how sticky the gas is, which nobody knows. One estimate even says about 20. We cut that one at 90. A slider goes to 2,000.

**The camera.** The light is worked out first, as a number for each pixel. The proof measures that number and the bare picture, so it does not depend on the camera. Then comes our choice, named as such on the screen:

![The bare picture, and the same light through the camera](images/hole-camera.jpg)

| | What it does | Where it is from |
|---|---|---|
| **Exposure** | 4.5 times the light that would just make the disc white, but for the brightest 2% of what is seen of it. Nothing of it is more than 30 times as bright as white: of a cool disc only a small patch glows, and it would be those 2%. It is the only slider | Ours: so the quasar's side that comes towards us is nearly white, and still 2.9 times as bright as the other. In truth it is 3.1 times |
| **Contrast** | Twice the light is 2.8 times as bright on the screen, in the same colour | [Slide film](https://www.w3.org/TR/PNG-GammaAppendix.html), made for dark rooms, has this contrast of 1.5 |
| **Shoulder** | Each of the three colours fills up by itself, so what is very bright goes to white: 1 − e⁻ˣ | Ours, in the manner of film |
| **Glare** | A light of E lux lays a veil of 10 E / t² candela per square metre at t degrees from it: 11% of all light | [Stiles and Holladay](https://publications.tno.nl/publication/34607056/m8RrTJ/vosjj-1997-large.pdf), measured in young eyes from about 4 to 30 degrees. Closer by we go on with it, and a real eye spreads more |

**B** shows the bare picture instead: twice the light is twice as bright, up to white, and nothing of the disc is too bright. It is true and looks like a pale blue sheet, because a screen cannot blind anybody. Around Cygnus X-1 only a part near the hole is white, with the camera too: half of what we show of its disc is over 15 times fainter than its brightest place.

**The movie look** keeps the trial's colours: 6,500 K at the most, cooler outwards than true, bright and dark brought closer together. The ways of light are the same. At spin 0 it is the trial's picture.

## 2. You can move

| | |
|---|---|
| **Hover** | Anywhere outside the horizon, down to 1.01 of its radius. Close to a fast hole space carries you along |
| **Go around** | As fast as gas on a circle there. What is ahead gets brighter and moves together |
| **Fall in (G)** | Freely, through the horizon. Nothing happens there. Whoever looks straight in would soon see only black, so the view turns up with the edge of the darkness, until you look around yourself. A star that falls goes on falling beside you. Just above the inner horizon the program stops: what is below it, nobody knows. Without spin it stops at 0.1 GM/c² |

![Falling in the movie look: at 6, 2.5, 1.3 and 0.8 GM/c². The horizon is at 1.44](images/hole-fall.jpg)

## 3. A star falls (1, 2, 3)

Every piece goes its own way on Kerr's orbits. With spin the stream leaves its plane and wraps around the hole. Each piece is seen where its light comes from, twice: by the short way and around the other side.

**The hole that you see first does not spin,** so a star thrown there makes a flat stream. Give it a spin and throw again: the stream winds around. The screen says so.

**No gas dynamics.** Streams pass through each other. Real ones would crash, and the crash makes a hot cloud that [hides the hole within days](https://arxiv.org/abs/2512.12985). A clean disc was seen only [about a year later](https://arxiv.org/abs/2408.17296), and how it forms is not settled. Leaving that out is the usual shortcut close to the hole, and it holds only until the streams meet. The gas is far too bright, so a falling star has the movie look only.

## 4. What does not hold

**In the trial's text:**

- *"True cooling, true brightness"* under its third picture: the film's curve and a glare of 10% were still in it.
- *"I guess two to four times the cost"* for spin: a ray costs about the same, because a third fewer steps are enough.
- *"5.67% of what it eats"*: that sum stopped at 4,000 GM/c². It is 5.72%, and 5.69% get away from the hole.
- *"Would fill 24 degrees of the sky"* for our galaxy's hole in the Sun's place: 25.

**In the paper behind Interstellar,** [two numbers do not fit ours](validation/black-hole-spin.md#what-does-not-agree-and-was-not-gated): how often a star is seen beside the shadow, and how far the film's disc is shifted. Its caustics and speeds fit to the last digit.

**In my own report after the third run:** *"all 42 gates pass"* was true and came too early. Looking at the pictures showed a thin dark line where the disc's near edge covers its own lower image, up to 48 of 255 steps too dark. No gate had asked for it. [How it was found and mended](validation/black-hole-spin-final.md#a-fault-that-42-gates-did-not-see).

**In the disc, if the slider took it far out:** its outer edge was torn when seen from near the hole. A ray that met it in its very last step was lost. No gate had asked for that either, though the study's own data already showed it. [Mended, and all run again](../research/archive/EXP-060/run8/README.md).

**In the first version that fell in:** the blue shards at the end of a long fall were not light that a fast hole bends. One step of time was too long, the eye jumped over the inner horizon and was thrown out again faster than light. A fall now takes steps of at most a tenth of its radius. [What was found](../research/notes/one-game.md).

**In this page before:** 16 to 21 ms on built-in graphics. That was the pilot. [Measured again](../research/archive/EXP-060/run7-builtin-alone/README.md) it is 27 to 47.

**In my brief:** 32% of the food becomes light at spin 0.998 *without* what the hole swallows. With it, it is [30%](https://ui.adsabs.harvard.edu/abs/1974ApJ...191..507T).

## 5. Speed

| ms a picture, one look | RTX 5060 Ti, 2560 × 1440 | Ryzen 7 9700X, built in, 1024 × 576 |
|---|---:|---:|
| Accurate, usual and hardest view | 4.5 and 8.3 | 27 and 46 |
| Movie look | 5.6 and 12.0 | 35 and 47 |
| A star of 300,000 pieces, all, 1080p | 8 | |
| 1 million | 19 | |

The window takes more looks if there is time and fewer pixels if there is not. On built-in graphics it uses 0.3 to 0.4 of the pixels along each side, 38 to 49 pictures a second in a window of 1600 × 900, and is soft. A star falls there with 12,000 pieces at 15 to 30.

Accuracy and speed did fight once: steps half as long again were quicker, but three rays of an eye deep inside ended in the wrong place. [The numbers](validation/black-hole-spin-final.md#the-seven-runs).

## 6. How it joins the game

Since version 0.4 the hole is a place of its own. **To the black hole** leads there from the ring and from the planets, a button at the top or **Esc** leads back, and the place you came from waits as you left it. The hole itself pulls at nothing out there. `cosmos-viewer --black-hole` still opens it alone.

**Not built:**

| | |
|---|---|
| **Throwing by mouse** | A star is thrown with keys 1, 2 and 3. It is not saved and not replayed |
| **A light hole in the solar system** | Its shadow is 15 to 150 km wide, smaller than a pixel beyond 24,000 to 240,000 km, and it needs the belt's kernel |
| **Gas that crashes** | Its own study first |
| **Light that the disc throws on itself** | A table for each spin |

**Decided:** the first picture is the accurate one, the film's look is one key away (M), and it opens on the giant that is hardly fed (25 December). The heavy hole as a place of its own came first; a light one comes later.

## Unsure

Nobody who knows the field has looked at it. Two graphics cards have run it, and on one of them it was played with the mouse by a script. The disc's pattern says nothing about real discs, and close to a fast hole it changes so quickly that it may flicker.

How it was measured: [EXP-060](validation/black-hole-spin-final.md). Why it is built like this: [ADR-060](../decisions/ADR-060.json). How to run it: [the note](../research/notes/black-hole.md).
