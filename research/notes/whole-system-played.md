# The whole system, played as a stranger would (25 December 2026)

Follows [whole-system.md](whole-system.md), which is sealed. Decision: [ADR-069](../../decisions/ADR-069.json).

Exploratory, found by playing the finished program with a script that reads the screen, presses where it saw a world, and is as late as an eye and a hand are.

- **Nobody could catch a planet.** Out there a year passes every second. A press a quarter of a second late, 18 points around, took Jupiter, Saturn and Uranus 0 of 20 times each (`how_often_a_stranger_takes_what_they_mean`). Now a press also counts where a world was in the last half second, and where it will be in the next fifth: 20 of 20, also at 0.4 seconds.
- **The inner planets cannot be followed at all at that speed,** Mercury goes 450 points a second. So time slows where a moving hand comes within 120 points of a world, until that goes no faster than 30 points a second. A hand that rests for 2.5 seconds gives time back.
- **A press on the Sun took Mercury.** Within 7 points of the Sun's middle nothing is taken now that is farther away than the Sun.
- **What the hand is told lay over the words at the bottom** for a world low in the picture. It stands above the world there.
- **"The Moon hit Jupiter" stayed for good** and hid the hint. It goes after 14 seconds.
- **A click on "Throw this star at the Sun" did nothing.** It now says to drag it.
- Still so: Mercury seldom has room for its name in the first picture, Neptune is outside it, and a drag that begins on a world's disc throws the world and does not turn the view.

## Frame times again

With the new moons and what is above, `frame_times_of_throws`, 2560 x 1440, RTX 5060 Ti, 1.46 million asteroids and three thrown stars, 25 December 2026, 01:19: median 1.2 ms, 99% 11.3, longest 13.4 of 4,600 frames, none over 16.7. At 200 years a second alone: median 11.1, 99% 12.9.
