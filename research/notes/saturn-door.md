# The door at Saturn

23 December 2026 · Claude · `claude/saturn-door`, from `claude/v04` (7eaa0f8) · exploratory (Tier 2), no accuracy claim · for [ADR-063](../../decisions/ADR-063.json) · all results: [the door](saturn-door-results.txt), [the mended spray](saturn-door-spray.txt)

**Question.** Can the painted ring turn into one of particles in place, so that nobody sees where, and back with what was done to it?

**Earlier work.** Section 3 and step 4 of [the design](../../docs/FLIGHT.md); the ring as [a map of its ice](saturn-ring.md); [the trial of one formula for both](flight.md).

## What was built

- **Saturn's own ring** ([`saturn.rs`](../../crates/cosmos-core/src/saturn.rs)): particles as dense as Cassini found the ice, for each kilometre. The standard ring keeps its bits.
- **The picture** ([`ring.rs`](../../shaders/cosmos-planet/src/ring.rs)): per pixel, from the counters that the ring's kernels fill already.
- **The way back** ([`ring_count.rs`](../../crates/cosmos-gpu/src/ring_count.rs), `Ice::evened`): particles to a map, evened out only along the ring.
- **The door** ([`door.rs`](../../crates/cosmos-viewer/src/door.rs), [`visit.rs`](../../crates/cosmos-viewer/src/belt_mode/visit.rs)), **the card's memory** ([`room.rs`](../../crates/cosmos-viewer/src/room.rs), [`asleep.rs`](../../crates/cosmos-gpu/src/asleep.rs)) and **the journey file** ([`journey.rs`](../../crates/cosmos-core/src/journey.rs)).

## What I saw

**Both sides,** RTX 5060 Ti, 10 million particles, light of the particles over that of the paint, and likeness in squares of 3 pixels:

| As it was measured, seen from | 700,000 km | 400,000 km | 285,000 km | 200,000 km | 100,000 km |
|---|---:|---:|---:|---:|---:|
| The side in the Sun, 14° up | 0.99, 0.997 | 1.00, 0.998 | 1.00, 0.996 | 1.00, 0.996 | 0.99, 0.967 |
| The same, 40° up | 0.98, 0.997 | 0.99, 0.999 | 1.00, 1.000 | 1.00, 0.993 | 0.99, 0.964 |
| The dark side, 14° up | 0.98, 0.983 | 0.99, 0.980 | 1.00, 0.964 | 1.00, 0.974 | 0.96, 0.863 |
| Against the light, 4° up | 1.04, 0.993 | 1.02, 0.996 | 1.01, 0.997 | 1.00, 0.980 | 0.95, 0.932 |

**20 rings torn by a throw,** each from four places, 400,000 and 600,000 km away, 14 and 40 degrees up: 56 of 80 keep within 2% of the light and above 0.99.

| Turns after the throw | Keep to both | Light off by up to | Likeness from |
|---:|---:|---:|---:|
| 0.3 | 14 of 16 | 2% | 0.98 |
| 1 | 5 of 16 | 8% | 0.94 |
| 3 | 8 of 16 | 7% | 0.94 |
| 10 | 13 of 16 | 5% | 0.94 |
| 30 | 16 of 16 | 1% | 1.00 |

All that fail have ice in the air. A map is flat, and what flies over the plane is not in it.

**What a moon has thrown out,** after 5, 60 and 600 days, 10 million particles. Two thirds of what is outside the ring lie within 0.02 to 0.08 of Saturn's radii of the plane, at least 92% of it is within 4.5 radii of Saturn, and at most 2 in 1,000 particles go beyond 5. The picture puts it there: into a flat cloud of that shape, since a pixel's counters do not say how far away its particles are.

| Even ice, from seven places | Before | Now | Allowed |
|---|---:|---:|---:|
| Largest step in light from one pixel to the next, outside Saturn's shadow | up to 100% | 3% | 6% |
| Light just outside the F ring over that just inside | 0.4 to 14 | 0.97 to 1.04 | 0.7 to 1.4 |
| Pixels lit beside 37 to 142 single particles | 180 to 1,120 | 0 | 0 |

**The camera** is the same to a millionth of its direction. Saturn's outline and the ring's edges move by less than 0.1 pixels when the door opens and closes, and the edge of the ring's light by 0.16 pixels at most, or 0.7 in a ring that has been torn and has no sharp edge.

**How long the gaps last,** 4 million particles. Particles in a gap for 100 in as much of the ring beside it, and how wide the A ring's edge is:

| | Encke gap, day 0, 1, 10, 365 | Keeler gap | A ring's edge |
|---|---:|---:|---:|
| Nobody there | 0, 0, 0, 0 | 1, 1, 1, 1 | 85 km all the time |
| A moon as heavy as Mimas, waiting outside | 0, 0, 0, 0 | 1, 1, 1, 1 | 85 km all the time |
| The usual moon, waiting outside | 0, 7, 61, 84 | 1, 52, 93, 80 | 50 to 115 km |
| The usual moon, thrown in | 0, 16, 82, 85 | 1, 51, 108, 92 | 430 km after 10 days, 6,200 after a year |

So the ring holds by itself, since nothing disturbs its circles. Our usual moon is some 150 times as heavy as Mimas, and that does it. The window says so.

**The same as before:** all 15 kernels that a large ring compiles have the same text in all their 151 forms, but for a hash in the entry point's name, and there is one more, which counts. Runs that the version before saved replay with 0 of 200 places different. The belt has the same bits with a visit and without, and so has a ring that slept in ordinary memory.

**What it costs:** each frame waited for, 1600 by 960 pixels, a million asteroids besides.

| Milliseconds a frame | RTX 5060 Ti, 10 million particles | Built-in graphics, 1 million |
|---|---:|---:|
| Before the painted ring | 0.7 | 13 |
| The first frame inside | 1.7 | 24 |
| Inside, time runs | 1.8 | 41 |
| After a throw | 2.3 | 56 |
| The way out, in all | 110 | 1,710 |

The first run of a new program is slower: the ring took 9 s to come and not 1, and one frame of the flight 0.44 s.

## What went wrong

- **Smoothing in all directions** carried light over the ring's edges: 6% too much of it, and the Cassini Division far too bright. Now it goes along the ring alone.
- **One's own moon was not to be seen** in the ring. It was drawn in the units and directions of the solar system by a camera that had those of the ring. No test had looked. One does now, at the pixels.
- **Colours for ice in the gaps** made the ring shimmer from afar, and I tried three ways to weigh them before I went back to the measured ones for small sizes.
- **Going back to the middle of a visit** kept a ring from the future.
- **Time ran on** in a ring that was being left, after its map had been made.
- **Straight edges on the spray.** The ring was drawn within the square that its old map fills, and what a moon threw farther out was cut off there. I only saw it in a film of the window. A test now counts the pixels.
- **A quarter of a second's stop on entering.** Each kernel stops the window when it is used first. They are made ready before the door opens now, one a frame. The stop is spread over the end of the flight and not gone.
- **Strips behind Saturn and an edge in the cloud.** Zach saw both in the window, two years into a run with a moon in the ring. My views of torn rings stopped at 30 turns. They had shown one of these five faults, light off by up to 35%, and I had put that down to ice over the plane. Without the second fault it is 8%.
  - Where a line of sight met the plane outside the map, its ice got light, colour and shadow from where that line passes nearest to Saturn. That is one place for a whole column of the picture.
  - All ice beyond 139,500 km was taken for the F ring's dust, 14 times as bright against the light.
  - On a second visit the paint of the last way out shone through the particles.
  - Single particles were drawn out along the ring, into dashes.
  - The F ring's bright middle is narrower than a place of the map, and one look in each place hit it or missed it.
- **My first shape for the cloud,** by eye, was four times too thick. Saturn's shadow ended at the ring with it. Counting took a minute.
- **Words broke** over two lines in the button and the line inside, since each kept the width of what was said before.
- **One of my numbers was no gap:** what I took for the Maxwell gap is the ringlet in it. It is in the first results and not in the table.

## What it does not show

- **No ring of ice:** no collisions, no flat Saturn, no pull of its moons.
- **Spray over the plane** is laid flat on the way out, and what is beyond 300,000 km vanishes.
- **Where thrown ice is along a line of sight** is an estimate. It is best from above. Near the plane, Saturn's shadow on it is softer than it would be.
- **One graphics card of each kind,** and the card with 8 GB only as a rule in a test, not as a real one.
- **Where the eye notices it:** only a person can say.

**Next.** Look at it in the window. Then step 5 of the design, or first a second layer of the map for what flies.
