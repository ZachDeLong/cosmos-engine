# Flying through the solar system, and the Sun up close

Design · 22 December 2026 · Claude · **Steps 1 to 4 of section 4 are approved for 0.4** (Zach, the same night). Step 1 is built on `claude/flight`: [how it went](../research/notes/flight-build.md), [ADR-054](../decisions/ADR-054.json). Step 3 is built on `claude/saturn-ring`: [how it went](../research/notes/saturn-ring.md), [ADR-059](../decisions/ADR-059.json). Step 4 is built on `claude/saturn-door`: [how it went](../research/notes/saturn-door.md), [ADR-063](../decisions/ADR-063.json). It continues `docs/SOLAR-SYSTEM.md` on `claude/solar-system`, called "the page" here.

**In short.** Version 0.4 gets the flight, the Sun, and **a door at Saturn that opens where you are**: same camera, same date, and the painted ring turns into the real one in half a second. Full seamlessness comes after it and throws nothing away. One thing cannot be had: between 100,000 km and 15 km from the ring neither of our simulations has anything to show, so there it is always painted.

![The Sun, its edge, a spot, two other stars, the eye's view, and a dot that grows](images/flight-stars.jpg)

*Drawn by [two programs of mine](../research/notes/flight.md), no photographs. Large: [Sun](images/flight-sun.jpg), [edge](images/flight-sun-edge.jpg), [spot](images/flight-sun-spot.jpg), [half a Sun](images/flight-star-half.jpg), [Wolf-Rayet](images/flight-star-wind.jpg). **[Ten seconds of the edge, moving](media/flight-sun.mp4).***

## 1. The Sun up close

**The true Sun, filling the screen, is almost blank** (picture 6): its grains are 1.3 pixels wide then. The living Sun people know is the view through a hydrogen filter, with [a net, dark threads, bright ground around spots, and clouds and jets at the edge](https://solarscience.msfc.nasa.gov/feature2.shtml). So we show that, and change to the plain surface as you get close. A switch says "as the eye sees it".

| | Real | In the trial |
|---|---|---|
| **Grains** | [500 to 2,000 km, 5 to 10 minutes, light varies by 15%](https://ar5iv.labs.arxiv.org/html/1005.5376) | True: 1,200 km, half changed after 5 minutes, 14% |
| **Spots** | [3,700 K, days to weeks](https://solarscience.msfc.nasa.gov/feature1.shtml) | Nearly true (4,100 K). Which ones there are is made up |
| **Darker edge** | [30% of the light of the middle](https://en.wikipedia.org/wiki/Limb_darkening) | 33%, from the temperature alone |
| **The net** | [30,000 km wide, 1 K warmer](https://ar5iv.labs.arxiv.org/html/1005.5376): 0.1% brighter to the eye | True size. Its strength through a filter is my guess |
| **Loops, glow** | [10,000 to 100,000 km, seen in X-rays and ultraviolet](https://ar5iv.labs.arxiv.org/html/1010.5927); the corona has [a millionth of the light](https://en.wikipedia.org/wiki/Solar_corona) | Shaped by the spots' field. Far too bright |

**On screen** is only the name. A click on it says: "Drawn, not simulated. Through a hydrogen filter, in warmer colours. Loops far too bright. Surface slowed to a minute a second."

**Other stars** need a temperature and a radius. Colour, darkening and the depth of spots follow from that. Every star is shown in the colour of one 0.55 times as hot, a bit stronger, because the true Sun is white.

- **Half a Sun:** [3,660 K, half the radius](https://www.pas.rochester.edu/~emamajek/EEM_dwarf_UBVIJHK_colors_Teff.txt), [grains of 300 km with under 3% contrast](https://arxiv.org/abs/1308.4874), [spots some 500 K cooler](https://ar5iv.labs.arxiv.org/html/2011.03761).
- **A Wolf-Rayet star is not a blue Sun.** [Its light comes from inside its own wind](https://ar5iv.labs.arxiv.org/html/astro-ph/0610356), one of them at 52,000 K and 7.7 Suns' radius. No edge, grains or spots: a small shader of its own.

**From a dot:** disc and glow are one formula. The glow keeps its size on screen and the picture darkens as the disc grows. Nothing has to be faded in.

**Cost, 1080p, full screen.** The trial takes some 26,000 operations a pixel. At the cards' rated speeds (from memory) that is 5 to 9 ms on an RTX 5060 Ti, 25 to 50 on a good laptop's built-in graphics, about 200 on the small chip in a Ryzen 7 9700X. So net and threads are painted onto six pictures around the star, 13 MB, a piece anew each frame. That leaves 1 to 3 ms, 7 to 15, and 10 to 20 on the small chip with fewer pixels, as in the ring patch. Good to a factor of two.

## 2. The flight

![Three moments](images/flight-moments.jpg)

*Belt, ice and the moons' places are made up. As far as I know, nobody could see the real belt from Saturn.*

| | Mouse | Touchpad |
|---|---|---|
| **Go to a body** | Double-click it or its name | Double tap |
| **Nearer, farther** | Wheel, towards the pointer | Two fingers. Pinch, if Windows passes it on |
| **Around it** | Drag the background, as now | The same |
| **Look around** | Right drag (now: move the view) | Two-finger press and drag |
| **Leave** | Esc: from ice to ring, Saturn, Sun. C: the start | The same |

Dragging a body still throws it.

- **Speed follows the distance to the nearest surface.** A flight divides it by ten each second and ends when the body fills two thirds of the height: 4 seconds to Saturn. A click of the wheel takes 12%, as now.
- **The camera belongs to the body it is at.** Otherwise Earth would be gone in a frame.
- **It may go** through the ring, not through bodies, down to 35,000 km above the Sun, a third of a radius above planets, 5 m above the ice.
- **The run goes on,** and gives the same bits however you fly. At a planet the clock slows to less than an hour a second, or day and night would flicker, and it stays so when you leave ([why](../research/notes/easy-travel.md)). At the Sun it does not, so you can wait there for your star.

## 3. Seamless Saturn

![What draws the picture at each distance](images/flight-ladder.png)

*For 10 million ring particles. With 50 million the ring stays good to about 50,000 km.*

**Nothing in the solar system has to stand still.** Here I disagree with the page. There is one date, and only its pace changes. At 3 hours a second a step of the belt lasts 9 minutes, and the kernel already draws any moment in between. Standing still would show: from Saturn, Jupiter and the asteroids move 0.3 pixels a second. The belt is drawn into a picture of the sky every three seconds, which costs next to nothing.

**The ring has to wait while you are away.** At a year a second it would turn 740 times a second, and 50 million particles need 36 seconds for one year ([ADR-041](../decisions/ADR-041.json)). So it stays as you left it, moons included, and says "as you left it on 4 May 2027". A wrecked ring stays wrecked. In truth its arms would wind tighter than a pixel in five months (my sum); ageing it in one jump can come later. If you speed the clock up beside it, past a day a second, the painted ring takes over, smeared round as in a long exposure.

**The paint is made from the particles.** When you leave, the ring counts them into a map, 2,048 distances by 2,048 angles, 8 MB. Both rings turn "particles for each km²" into light by one formula. I tried it on a ring torn by a thrown moon:

![Left painted, right particles](images/flight-seam.jpg)

| 10 million particles, seen from | 700,000 km | 400,000 | 200,000 | 100,000 | 50,000 |
|---|---:|---:|---:|---:|---:|
| Light, painted over real | 1.01 | 1.01 | 1.01 | 1.06 | 1.32 |
| Likeness in squares of 3 pixels | 0.999 | 1.000 | 0.999 | 0.990 | 0.899 |

Change over between 600,000 and 400,000 km. Below 100,000 the particles turn to dust, as each stands for 4,000 km² of ring, and the map takes over again, with fine grooves of our own.

**The ice:** 2 million pieces of a metre in radius cover 3.5 km, in clumps [30](https://ui.adsabs.harvard.edu/abs/2017AGUFM.P23B2721E) to [60 m](https://pubs.usgs.gov/publication/70029936) apart. It shows from 15 km, and loads in the four seconds before. The map gives its density, so where you tore a hole there is none. These are typical pieces, not those of the ring's particles.

**Graphics memory,** GB, with 0.8 for ice and maps (guess), and as much free as the belt's own tests assume:

| Belt + ring, millions | Needs | 8 GB card, 5.4 free | 16 GB card, 12.9 free |
|---|---:|---|---|
| 10 + 10 | 2.4 | Fits | Fits |
| 50 + 50 | 6.1 | The belt waits in ordinary memory, 1.4 GB | Fits, with 4 moments to go back to |
| 50 + 100 | 9.0 | No, not even the ring alone | Fits, with 2 |

**A saved run is then a journey:** one file with the date, the belt's run, and for each visit its place, dates and ring run, all in today's formats. Belt and ring do not act on each other, so both still replay to the bit. The exception: half a Sun within 1.6 million km of Saturn tears the ring (my sum). Then it is gone.

**What our ring lacks to be Saturn's:**

- **[Its parts](https://nssdc.gsfc.nasa.gov/planetary/factsheet/satringfact.html):** ours is even, and at the same outer edge starts at 88,500 km instead of 74,658. Start with the ring that is there, as with the belt.
- **[Its moons](https://nssdc.gsfc.nasa.gov/planetary/factsheet/saturniansatfact.html):** Mimas has 1/150 of our usual moon's mass.
- **Its flat shape,** which moves the edge that Mimas holds by 650 km, to within 30 km of the real one (my sum). That needs a kernel beside today's.
- **Opacity:** our light adds up without end. A dense ring hides what is behind it.
- **Ice farther out:** the patch goes to 110,000 km, with ice half as dense to the outer edge.

### Door or seamless

| | You see | Wrong with it | Size |
|---|---|---|---:|
| **Plain button** (the page) | A cut to another planet at no date | Feels like another program | 1 |
| **Door in place: my pick for 0.4** | You fly up, the ring comes alive, you fly off and see what you did to it | The panel changes, the belt sleeps, the ice is still a button | 6 |
| **Seamless** | No button, down to the ice | Three simulations on one card: the most ways to stutter | 14 |

The door in place gives most of the seamless feeling for less than half the work (sizes here without the flight and the Sun), and 0.4 already has real data, maps and a new kernel. If it runs late, the plain button goes in. Nothing is torn out later **if this is decided now:**

1. **One date.** Each simulation has a start date and its own ticks. The belt's file has that; the ring gets it from the journey.
2. **A place is a body and an offset, in f64.** The card only sees what is measured from the camera.
3. **One depth buffer, reversed,** as in the ring patch. The other two modes have the old kind.
4. **Modes become places** that draw into one picture. Now each owns the window.
5. **The painted ring is always a map** that particles can fill, never a fixed picture.
6. **Saturn's ring is a second kind of start** in today's run file, which has a field for that.
7. **One owner for graphics memory.** The belt keeps up to 7 GB of moments, and `Run::allow` cannot give them back. That should change on `claude/belt-replay`.

## 4. Steps

| | Adds | Touches | Size, guessed |
|---|---|---|---:|
| **1. Fly and return,** the smallest version | Section 2, true sizes with names, the plain button | new `flight.rs`; `camera.rs`, `render.rs`, `impact.rs`, `belt_mode.rs`, `main.rs`, `cosmos-gpu/belt.rs` | 4 |
| **2. The Sun,** needs only step 1 | Section 1, for thrown stars too | new `sun.rs` in `cosmos-draw` and in the viewer; `stars.rs` | 3 |
| **3. Painted Saturn** | The map, opacity | new `ring_map.rs`; `cosmos-draw`, `compact.rs`, `light.rs` | 2 |
| **4. Door in place: 0.4 ends here** | Saturn's ring and moons, loading on the way, the journey file | new `journey.rs`; `scenario.rs`, `replay.rs`, `run4.rs`, `loading.rs`, `sim.rs` | 4 |
| **5. Both alive** | No button, the belt in the sky, shared memory, the flat shape | `belt.rs`, `belt_run.rs`, `ring_session.rs`, `moons.rs`, a new kernel | 5 |
| **6. Down to the ice** | The patch at any spot, grooves | `patch.rs`, `patch_mode.rs`, `patch_draw.rs`, `patch_load.rs` | 3 |

## 5. Checks

**A program can test:** the same bits of belt and ring with and without a flight, and after coming back · both sides of each change-over, light within 2% and likeness above 0.99, on 20 torn rings · no jump between two frames, and places within 0.1 pixels of f64 at every body · the Sun's edge, grains and spots against the table · frame times of one fixed flight, p95 under 16.7 ms with 10 + 10 million on the RTX and 1 + 1 on built-in graphics.

**Only Zach can judge:** whether the Sun looks alive, the flight is fast but not wild, the slowing clock feels natural, one click away is honest enough, and whether they notice the ring change when nobody says where.

**Where I disagree with the brief:** a sharp picture of the true Sun would disappoint, it needs the filter. A flight without a visible switch can be had, but not one from the ring to *its own* pieces of ice.

## For Zach to decide

1. **Steps 1 to 4 for 0.4,** with the door in place, and 5 and 6 after it?
2. **Is the golden, filtered Sun the one to open on,** with the white one behind a switch?
3. **May a wrecked ring wait unchanged while years pass outside,** if the screen says so?

## Unsure

No shader has run on a card. My pictures take 9 samples a pixel and a card takes one, so expect them rougher. The seam was tried on one torn ring, in stills, not in motion. A ring thrown out of its plane needs heights in the map.
