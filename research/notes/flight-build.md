# Building the flight: step 1 of the solar system

23 December 2026 · Claude · `claude/flight`, from `claude/belt-replay` · exploratory (Tier 2), no accuracy claim · for [the design](../../docs/FLIGHT.md) and [ADR-054](../../decisions/ADR-054.json)

**Question.** Can one double-click a planet and be there in a few seconds, from 30 au down to its clouds, with nothing shaking or jumping, while the belt goes on and gives the same bits however one flies?

**Earlier work.** The design page, sections 2, 3 and 5. The ring patch already keeps depth the other way round.

## What was built

- **[`planets.rs`](../../crates/cosmos-reference/src/planets.rs):** JPL's table of 96 numbers, read on 22 December 2026 and compared with the page digit by digit, our Moon by JPL's mean elements, and the calendar. A new run starts today, with Jupiter to Neptune as its bodies. Mercury to Mars and the Moon are drawn from the table and pull at nothing.
- **[`flight.rs`](../../crates/cosmos-viewer/src/flight.rs):** the camera, all in f64. It knows no graphics card and is tested without one.
- **[`flight_draw.rs`](../../crates/cosmos-viewer/src/flight_draw.rs)** and `worlds.rs` in `shaders/cosmos-draw`: planets as spheres of their true size, or a dot. **[`flight_suns.rs`](../../crates/cosmos-viewer/src/flight_suns.rs):** the Sun and thrown stars, drawn by `sun.rs` of `claude/sun`.
- **`belt_mode`:** names, date, pace, the hand. **`belt.rs`** (kernel): asteroids are measured from the camera, are brighter the nearer they are, and dimmer the faster they rush by.
- **`camera.rs`, `render.rs`:** depth is 1 close by and 0 at infinity for the ring as well, and a place draws into a pass that is opened for it.

**The seven decisions of section 3.** Made: one date (1), a place is a body and an offset (2), one reversed depth buffer (3), and the first half of modes as places (4): belt and planets share a pass, the ring still opens its own window. Left: the painted ring as a map (5), Saturn's ring as a second kind of start (6), one owner for graphics memory (7).

## What I saw

| | |
|---|---|
| Flights between any two of 11 bodies, 110 in all, at a year a second | At most 2.7° turned in a frame, 2.6% of the way to what is near. The change from one frame to the next is under 0.1%. None goes through a body. The longest takes 6.5 s, Saturn from the start 5 |
| The card's sum in f32, done on the processor, against f64, along eleven flights | 0.0013 pixels |
| Drawn bodies, as dots, small and large discs | Within 0.09 pixels |
| An asteroid 7.8 million km away, 300 frames | 0.08 pixels off, 0.06 from one frame to the next |
| Light of 300,000 asteroids in squares of 40 pixels, five views | Within 3% of f64, 0.2% in all |
| The run with and without six flights, 12 years, a star in year 3 | The same record and the same bits |

**Frame times** of one fixed flight, ms, on an RTX 5060 Ti at 1600 x 960, 2,000 frames each: median / 95% / longest. All of a frame, the asteroids' steps and the stars' surfaces included.

| | 1 million | 10 million | 50 million |
|---|---:|---:|---:|
| At the start | 0.6 / 0.7 / 0.9 | 1.9 / 2.7 / 3.0 | 8.0 / 12.4 / 13.6 |
| To Saturn | 0.5 / 0.7 / 31 | 1.5 / 1.9 / 3.6 | 6.7 / 8.0 / 15.6 |
| To Earth | 1.6 / 2.9 / 4.8 | 2.7 / 4.0 / 6.6 | 8.0 / 9.3 / 10.4 |
| To the Sun and down to it | 1.8 / 2.5 / 3.3 | 2.9 / 3.8 / 6.6 | 8.2 / 9.2 / 13.9 |
| Among the asteroids | 1.8 / 2.1 / 2.6 | 2.8 / 3.8 / 4.1 | 8.1 / 13.3 / 13.7 |
| With a thrown star | 1.8 / 2.3 / 70 | 3.0 / 6.0 / 10.0 | 9.0 / **25.6** / 30.0 |
| Home, the star still there | 0.7 / 2.0 / 39 | 2.9 / 6.2 / 6.5 | 13.0 / **27.4** / 43.6 |
| All | 1.0 / 2.4 / 70 | 2.8 / 4.4 / 10.0 | 8.1 / 14.6 / 43.6 |

- **The page asked for 95% under 16.7 ms with 10 million: it is 4.4.** The ring beside the belt comes on top of that later.
- **50 million keep 60 frames a second until a star is thrown.** Then the belt takes four times as many steps, as before the flight.
- **The star that grows from a dot** costs no frame over 6.6 ms at 10 million and 13.9 at 50.
- **Single frames of 30 to 70 ms** in the first run are programs that the card meets for the first time: one more body in the kernel, or a first look. Not in the second and third.
- **Built-in graphics miss the goal:** 1 million takes 15.9 ms, 95% under 24. Without the new Sun it was 9.8 and 16.2.

![What one sees](../../docs/images/flight-built.jpg)

*The start; the belt from its plane, on the way to Earth; the Sun; a thrown star; Neptune; the belt after that star. Drawn on the built-in graphics with 2 and 5 million asteroids.*

**What went wrong on the way,** each with a test now:

- At a year a second Mercury went round the Sun a dozen times during a flight to it, and the view spun along by 46° a frame. The clock now slows in the first third of a second of a flight, and not only near the planet. It does not speed up again before arrival, or the planet left behind would swing the camera about.
- Asteroids that rush by at a year a second flickered, each frame showing others. They are dimmed as in an exposure, half at 12 pixels a frame. Pause among them and they come out as stars.
- Stars cost half a frame on built-in graphics while they were dots. A large one is worked out for fewer pixels if the card is slow, by the time it takes. Their surface is not painted then, and the glow is only worked out around them. My first cut showed as a dark square.
- Esc once closed the belt and dropped the run. It takes two presses at the top now.

**A sharp edge that is no fault.** The cloud opposite Jupiter ends as if cut. Those are the made-up Hildas: their ovals go evenly up to 0.25 and stop, so they turn round at 4.96 au. The old window shows the same edge. The real catalogue will replace them.

## What a review found

A fresh pair of eyes found nine faults, each looked at again and mended on `claude/flight-fixes`, with a test that failed before. For the light beside the Sun that is a measurement on the card:

- **Near a star everything else went black,** also with one's back to it, and more so with more pixels. A camera's exposure now: by the share of the image that the star takes up, half the light at most. Where a flight to the Sun ends 61% of it is left, where it was 0.6% at 800 x 480 and 0.05% at 3200 x 1920.
- **A body ran away when it was dragged** while the camera belonged to it: the camera went along. It stands still now for as long as something is in the hand.
- **Under some 25 frames a second a slow card never had the filter's picture.** What is begun is finished now, and time on the surface waits for it.
- **A shaky double click moved a planet.** While a click may still become a double one, 8 points make a drag, and 3 after that.
- **One click of the wheel at many years a second** threw the camera far away. The speed left over takes it no farther than a click.
- **A flight was given up when the star it had left was gone.** It goes on.
- **The mass slider made a star for every tenth.** One is made, when the slider rests.
- **A card was measured once.** It is measured again, twice at most, when the Sun begins to be more than a dot, with up to three tries each time. The noise takes 6 to 7 ms on the RTX but 16 after a rest, and under 8 counts as quick. On the built-in graphics it takes 53 ms, which is a frame or two, and gets one try.
- **Words that did not stay true:** the day of the start stood there as that of the planets, the Sun's small print was there with one's back to it, and a new run had the date of Greenwich. Two in this note as well: a sum on the processor was called the card's, and the tests under *Which card* were more than the output showed.

Left as it is: at 200 years a second a camera that belongs to Jupiter goes round the Sun with it, 17 times a second.

## What it does not show

- Nobody but Zach can say whether it feels right.
- Thrown stars do not move Mercury to Mars or our Moon.
- A long run of the belt is not exact on this card yet (`claude/belt-replay`). 12 years with 200,000 asteroids were, with and without flights.
- Rules for light among the asteroids were made by eye.
- Colours are plain. Saturn has no ring before step 3.

**Which card.** The [first output](flight-build-results.txt) shows 63 of the 153 tests that the viewer had, on the RTX 5060 Ti, all passed: those of the window, the flight, the renderer and the stars. After the review the [whole suite ran there](flight-fixes-results.txt), 162 tests and 5 left out as measurements or pictures. 161 passed. The other compares the program's revision with git's, needs no card, and failed because the program was built just before its commit; built after it, it passes. A window that opens, a clip, and the kernel's own tests (`belt`, `belt_run`) passed there as well. `cargo research validate gpu` has not run since. The pictures are from the graphics built into a Ryzen 7 9700X.

**Check it.** `cargo test --release -p cosmos-reference planets`, `cargo test --release -p cosmos-viewer flight`, `cargo test --release -p cosmos-viewer belt_mode`. Frame times: `cargo test --release -p cosmos-viewer frame_times -- --ignored --nocapture`. Pictures: `COSMOS_PICTURES=DIR cargo test --release -p cosmos-viewer pictures_of_a_flight -- --ignored`. The window: `cosmos-viewer --belt 10000000`, and `--belt-at 3:fly=saturn` flies by itself.
