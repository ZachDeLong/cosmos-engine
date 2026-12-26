# Trial pictures for a flight through the solar system

22 December 2026 · Claude · `claude/flight-design`, from `claude/orbit-kernel` at 6b4a6c7 · exploratory (Tier 2), no accuracy claim · for [the design](../../docs/FLIGHT.md)

**Question.** Can one shader-like program, fed only with a temperature, a radius and a list of spots, draw a Sun worth flying to and other stars besides? And can a painted ring pass for the particle ring it was made from, even after a moon has torn it?

**Earlier work.** The page for the solar system leaves both open (`docs/SOLAR-SYSTEM.md` on `claude/solar-system`, sections 2 and 8). The ring patch already matches painted and drawn particles from far above, with a likeness of 0.95 in squares of six pixels ([note](ring-patch-any-card.md)).

**What I did.** Two programs without dependencies, on the processor, three threads. No graphics card, no downloads.

```sh
rustc -O -C target-cpu=native --edition 2024 research/notes/flight-sun.rs -o DIR/flight-sun
rustc -O -C target-cpu=native --edition 2024 research/notes/flight-saturn.rs -o DIR/flight-saturn
DIR/flight-sun check
DIR/flight-saturn match 10      # and 50
python research/notes/flight-pictures.py DIR docs/images
```

- [`flight-sun.rs`](flight-sun.rs): every pixel on its own. Brightness and colour come from a temperature at each point: Eddington's grey atmosphere for the edge, cells with a life of their own for grains, spots with threads, noise smeared along the field of the spots for the hydrogen picture. Loops follow the lines of that field. It counts how often it looks up noise. The clip is scene `edge` at `t` = 0 to 10 minutes, 300 pictures.
- [`flight-saturn.rs`](flight-saturn.rs): 10 or 50 million particles in Saturn's ring by NASA's radii and depths, a moon four times as heavy as Titan thrown through, 30 hours. Leapfrog, 85 steps a turn or more: right for a picture, not for a claim. Then the ring drawn from the particles, and from a map of their numbers, in the same views.
- [`flight-pictures.py`](flight-pictures.py) puts the sheets together. Needs numpy, Pillow and matplotlib.

**What I saw** ([output](flight-results.txt)).

- The light of the Sun's edge is within 0.04 of the published curve everywhere, from the temperature alone.
- Grains: middle one 1.2 Mm wide, light varies by 14%, likeness to the start 0.48 after 5 minutes and 0.27 after 8.
- Painted over particle ring: light within 1% and likeness 0.999 in squares of 3 pixels, down to 13 particles a pixel. At 3 a pixel the light is 6% too high, at 0.5 a third too high. The reason is the formula for a dense ring: applied to a grainy count it gives less light than applied to the mean. So particles must be spread out before that formula, not after it, if they are to be shown closer.
- Detail needs fixed sizes that cross-fade. In my first version the size followed the pixel smoothly, and the pattern broke into specks at another picture size. In a flight it would have swum. The fix costs twice the noise for the threads: 82 values a pixel of the disc instead of 55.
- What did not work besides: noise between values on a grid (square spots), grain edges of one width (dried mud), jets placed by the nearest point of the ray (specks instead of hair), and a cloud made of one noise (it looked like mountains).

**What it does not show.** Anything on a graphics card, one sample a pixel, the seam while the camera moves, or a ring with height. The strength of the hydrogen picture, the brightness of the loops, the belt, the moons' places and the ice are made up. The noise and cell counts are of this program, not of a tuned shader.

**Next.** Stop here until Zach has read the design. The surface functions can go into `shaders/cosmos-draw` almost as they are. Here places are f64 and noise is f32; in f32 a place on the Sun is good to about 0.1 km (my estimate), which is enough for grains.
