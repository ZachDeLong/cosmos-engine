# One look for the whole game

Asked for by Zach on 24 December 2026: every place of the game keeps to one standard of look and light, and every release is held to it.

## What is so today
Read in the shaders on 24 December 2026.

- **One curve is shared** by the ring, the planets, the asteroids and the far Sun: `tone_fs` in `cosmos-draw`. The ice close up has a copy (`tone` in `cosmos-patch`), and so have the simpler grades of the near Sun (`screen_fs` in `cosmos-sun/src/spread.rs`).
- **The near Sun in its best grade** has its own camera (`cosmos-sun/src/camera.rs`): the same curve with a toe, bright colours that go to white, wide glare, darker corners, grain.
- **The black hole** has three curves of its own (`develop_fs` in `cosmos-hole/src/film.rs`): the film look, the accurate look through a camera, and the accurate look without one. Its glare is built from the same passes as the Sun's simpler grades, with its own share.

So the same light looks different from place to place. A star, a moon and a ring next to each other look cut out of different pictures.

## The standard
1. **One camera.** The same curve, the same way of bright colours to white, the same glare, the same handling of dark, in every place. Exposure may differ from place to place and moves softly on the way between them; it never jumps. A place that needs something else (the hole's accurate look) says so on the screen.
2. **Light has a source.** Every lit thing is lit by something in the scene, from its direction, in its colour. Things that shine light up what is next to them. The side away from light is dark, not grey; if it is not black, one can say what lights it.
3. **Things in one picture belong together:** same light, same sharpness, same exposure, contact and shadow where they touch. No blown-out shape in front of a detailed one.
4. **No hard cut anywhere:** no edge of a box, no slab, no knife line where bodies meet matter, no jump when a finer grade takes over.
5. **Detail at every distance:** close up there is more to see, from afar no pepper, no shimmer, no visible repeat.
6. **Real footage is the measure** for what exists in footage; measured numbers where there are some. What is made up is named under "What is real here?".
7. **Speed belongs to the look:** 99% of frames under 16.7 ms at 2560x1440 on the RTX 5060 Ti, no stop one can feel; a simpler grade for slower cards that keeps to 1 to 4.

## The gate before a release
One sheet of fixed views, all places side by side at one size, drawn by the program out of the package:

    python scripts/look-sheet.py path/to/cosmos-engine.exe sheet.png

No window opens. Under each view stand the time from picture to picture, the time the card works on one, and the commit. The views: ring from the start, throw and hit, ring against the Sun, moon in the hand, Earth, Jupiter, Saturn with its ring, a moon close up, belt, Sun whole, Sun low, eruption, black hole as it is and as in films, star falling in, ice close up. The moon in the hand needs a hand: it cannot be drawn this way yet and stays empty.

Beside it lies the sheet of the last release, from 0.4.0 on. Each view is judged against 1 to 7: good, weak or bad, with one line why. Nothing "bad" goes out. "Weak" goes out only if it is named to Zach. Zach sees the sheet before saying yes.
