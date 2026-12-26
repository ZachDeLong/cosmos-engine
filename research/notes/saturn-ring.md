# Saturn's ring, painted from its ice

23 December 2026 · Claude · `claude/saturn-ring`, from `claude/real-belt` · exploratory (Tier 2), no accuracy claim · for [ADR-059](../../decisions/ADR-059.json) · sources and terms: [docs/SATURN-RING.md](../../docs/SATURN-RING.md)

**Question.** Can Saturn have its real ring, right from above, from below, against the light and from the side, close up as well as from afar, and in a form that a ring of particles can take over later?

**Earlier work.** [Section 3 of the flight's design](../../docs/FLIGHT.md): the painted ring must be a map. [The trial](flight.md): one formula for painted and particle ring, spread out before it is applied. The planets' maps ([ADR-056](../../decisions/ADR-056.json)).

## What was built

- **[`saturn_ring.rs`](../../crates/cosmos-viewer/examples/saturn_ring.rs),** the tool: twelve files of four spacecraft to 204 kB. **[`ring_map.rs`](../../crates/cosmos-viewer/src/ring_map.rs):** the map, its smaller sizes, and the formulas in f64.
- **[`ring_draw.rs`](../../crates/cosmos-viewer/src/ring_draw.rs)** and [`ring.rs`](../../shaders/cosmos-planet/src/ring.rs): the ring on the card, Saturn's shadow on it, its shadow and light on Saturn.
- **[`satellites.rs`](../../crates/cosmos-reference/src/satellites.rs):** Mimas, Enceladus, Tethys, Dione, Rhea and Titan, to look at and to fly to.
- **The flight:** ends over the side in the Sun. The wheel comes down on the ring as on a ground, to a few kilometres. The way through its plane has a line of text and, in the ice, a moment of mist.
- **For step 4:** `BeltMode::fill_ring` takes a map of up to 8,192 distances by 8,192 angles, `Ice::counted` makes one from particles.

![Low over the ring](../../docs/images/saturn-ring-low.jpg)

*Left: from 4,000 km, the Cassini Division. Right: 150 km over the Encke gap. The bright spot is where the Sun stands behind the camera.*

## What I saw

| Against f64, 960 x 540 | |
|---|---|
| Nine edges of rings and gaps in the map, against the archive's table | Encke and Keeler gaps within 1 km, the others within 8, and 17 for the B ring's oval edge |
| The Encke gap in a picture, 49 km a pixel | Each pixel within 0.08 of what it should hide |
| Opacity, four views | Half of all pixels within 0.012, 95% within 0.15, where fine ringlets share a pixel |
| Light, the side in the Sun | Half within 1% of the mean, 95% within 17% |
| Light, the dark side | Half within 3%, 95% within 44% |
| Saturn's shadow on the ring, 146 edges in four seasons | Within 0.2 pixels |
| The ring's shadow on Saturn, 130,000 places | Half within 0.001, 95% within 0.07 |
| Through the plane of the ring | Nothing left in it but 0.05% of what is hidden at 8°. The same from both sides |
| Flicker at 0.3° and 0.03° over the plane, moved by parts of a pixel | 0.6% at most |
| Shimmer from afar | 2.5% at 3 pixels, 0.9% at 6, 0.3% at 12 |
| Six flights from six places, 1,900 days apart | Through nothing. The ring takes 84 to 88% of the width |
| Moons against Horizons in 2026 and 2034 | Mimas within 1.2°, Enceladus 0.3°, the others 0.15° |

**From the bright side and one star to the dark side.** The formula gives the C ring 0.0167 of sunlight there, and Voyager 1 saw 0.0184. [All of it](../../docs/SATURN-RING.md#what-was-done-to-it).

**What it costs** at 1920 x 1080, ms, median / longest, Saturn alone and with its ring:

| | RTX 5060 Ti | Built-in, Ryzen 7 9700X |
|---|---:|---:|
| Where the flight ends | 0.20 / 0.27, 0.30 / 0.34 | 1.4 / 1.5, 4.1 / 4.8 |
| Past it to the night side | 0.31 / 1.64, 0.48 / 1.80 | 4.2 / 4.6, 9.3 / 13.4 |
| Low over the ring | 0.36 / 1.60, 0.58 / 0.65 | 4.9 / 5.5, 11.9 / 14.7 |

The window with all 1.46 million asteroids, 1600 x 960, on the built-in graphics: 80 frames a second on arrival, ten starts out of ten.

## The stall at the first frame

I timed each new thing by itself in a fresh process. **It was not the pictures' programs. It was the asteroids' kernel:** it is compiled for a number of bodies, and each thrown star is one more. Three kernels at once, and the window waited.

| Longest frame, ms, before and now | RTX, first start ever | RTX, later starts | Built-in, later starts |
|---|---:|---:|---:|
| First star | 373, **8** | 93, **7** | 299, **16** |
| Second | 225, **8** | 45, **7** | 139, **19** |
| Third | 185, **19** | 80, **8** | 169, **14** |
| Fourth | 680, **18** | 91, **9** | 314, **23** |
| First planet, close to the Sun | 72, **7** | 11, **11** | 56, **54** |
| Loading 200,000 asteroids | 270, 3,710 | 150, 940 | 280, 1,310 |

- **Now they are compiled while the belt loads,** one piece a frame, behind the bar. The first start of each new version takes some 3 s longer on the RTX for it, and later ones 0.8. The driver remembers by the program's file: a copy of it is a first start again.
- **The whole fixed flight on the RTX,** 1 million asteroids, with a star: the longest of 2,420 frames took 10.5 ms. [Before](planet-maps.md) it was up to 650.
- **Compiling on a second device,** as the rings do, did not help here: with the driver's part remembered, CubeCL's own part still takes 50 to 100 ms on the built-in graphics.
- **Left:** a planet's sharp map takes room on the card, 50 to 80 ms on the built-in graphics. The first planet's 72 ms on the RTX were not seen again, but that was one start.

## What went wrong on the way

- **Straight down there was a dent of one pixel:** a line of sight along the axis has no direction in the plane. A test with a hole in the map found it.
- **The ring's map was looked up eight times too often** and shimmered: without an angle the card took it for infinitely stretched.
- **The belt drowned the best view there is,** from the night side towards the Sun. It is dimmed while Saturn fills the picture.
- **As measured, the ring looked drab** beside Saturn. In today's low Sun the B ring throws back a tenth of the sunlight and Saturn half. The film and the stronger colour are ours, and the words say so.

## What it does not show

- Only Zach can say whether it is beautiful, and whether the way through the plane is a small event or nothing.
- The ring turns, but one cannot see it: it is the same all round.
- How it glows against the light is by eye. Cassini's pictures from Saturn's shadow could settle it.
- From low over the ring a real one is lumpy, some 30 to 60 m apart. Ours has grooves only.

**Check it.** `cargo test --release -p cosmos-viewer ring_`, `cargo test --release -p cosmos-viewer planets`, `cargo test --release -p cosmos-reference satellites`. Pictures: `COSMOS_PICTURES=DIR COSMOS_SHOTS="Saturn,166,15,5.2" cargo test --release -p cosmos-viewer pictures_of_the_planets -- --ignored`, and `pictures_low_over_the_ring`. Times: `frame_times_past_the_ring` and, each time in a new process, `what_comes_for_the_first_time`. The window: `cosmos-viewer --belt known --belt-at 1:fly=saturn`.
