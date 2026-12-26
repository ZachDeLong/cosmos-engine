# From world to world without chasing them

25 December 2026 · Claude · `claude/easy-travel`, from cacdc987 · Tier 2, no accuracy claim, no change to physics, kernels or formats · changes one decision of [ADR-054](../../decisions/ADR-054.json) (how the clock slows)

In candidate 11 it was hard to get from one planet to another: they spun too fast, and began to as soon as one zoomed out.

## What was wrong
Time slowed by itself at a planet, and got fast again by itself on the way out, just when one looks for the next place. Measured with the game's own camera code at 2560x1440 and the tables of planets and moons, without a window (`a_walk_from_saturn_to_pluto` in `belt_mode/flying.rs`). The hand in it presses where it saw the thing 0.25 s before and clicks again 0.18 s later.

| | Before | Now |
|---|---:|---:|
| Pace after 20 clicks of the wheel away from Saturn | 6.9 days a second | 21 minutes a second |
| Titan over the screen there, points a second | 1,411 | 2 |
| The hand meets Titan there | 0 of 60 | 60 of 60 |
| Mimas there | 0 of 54 | 53 of 60 |
| One turn of Jupiter, standing beside it | 4.4 s | 30 s |
| The Earth from the start, points a second | 396 | 39 |

The hand does not lead what it aims at, and names were not counted as places to hit, so a player did better than "before" says. The new slowing near the hand is not in these numbers either. What the test cannot show is how it feels.

## What was built
1. **Time never gets faster by itself.** Where the camera comes to a planet, the pace that is asked for goes down with it and stays there. Slower and Faster beside the date go through paces with a name, also beside a planet. A throw is a wish to see something: it brings back the pace that was right for that place before, by a factor of e in a quarter of a second at most, and the words say "for your throw". Not if the player has set the pace.
2. **A list of all worlds** at the right. The planet one is at has its moons below it, thrown things come after Neptune, then the famous small worlds; the others come out with a click. `,` and `.` go along it. It only travels and never takes a thing into the hand.
3. **Moving worlds are easier to hit.** The first of two clicks says which is meant. Moons of other planets, asteroids and names slow time near the hand as planets did, and are met up to half a second behind and a fifth before where they are. A moon in front of its planet is the moon.
4. **The way back has words** at the top: "Back to Saturn", "Back to all planets".

## Tried in the program
On the RTX 5060 Ti, in a window on the second monitor, clicked by `verify.py`'s hands, with all 1,462,378 asteroids and the 24 maps:

- Zach's walk (Saturn, Mimas, Titan, Jupiter, Io, Pallas, Pluto) takes 7 clicks, no Esc and no wheel, and 35.6 s of flights. Time never got faster on the way.
- 20 clicks of the wheel away from Saturn, then a double click on the names of Titan and Rhea: both led there.
- A hand that is late met moons in 95 of 96 tries, half of them with time as fast as it was there before (24 for each of Mimas, Titan, Io and Callisto).
- Frame times at 2560x1440, 99th of 100: 1.9 to 2.5 ms at the start, at Saturn and at Jupiter, 3.0 and 2.6 ms on the flights there. The list costs less than 0.1 ms. The first flight to Saturn has one picture of 48 ms, while some 380 MB are put on the card.

What only the pictures showed, mended since: the list could not grow after it was folded away or where a planet has more moons, its words were pale before Saturn's ring, and names stood behind the buttons at the top.

Found beside it, and left as it is: a flight to Saturn ends so that in a quarter of its seasons and sides the ring reaches up to 15 of 900 points out of the picture, above or below. A distance of 5.02 radii and not 4.9 would mend that.

## What others do
In the vault: "Getting around in space games". All five programs that were looked at let one choose a world by name, and most leave the pace as it was set.

## Left open
- Whether the list was folded away is kept as long as the program runs, not after it: the game has no file for settings.
- After a visit the planets stand still among the stars until somebody presses Faster. That is the price of point 1. So the pace says "still slow" there, and Faster is lit. If that is not enough: `BeltMode::wakes`, a switch that is off, brings it to a day a second by and by, and says so.

## When to look at this again
If players say the solar system looks dead after the first visit, or that throws come too slowly into motion.

## Things to drag in (`claude/easy-tray`, on top)
A Moon, an Earth, a Jupiter and a star lie at the bottom, as the three moons do in the ring, and are used the same way: let go still they go round what holds things there, let go on the move they fly, a click takes one and the next click sets it down, and what is dragged down is put away. They are the bodies that the panel could add before (ADR-069), so nothing about runs or files is new: 20 bodies at most, each deed taken back with Undo. The star that waited at the edge is gone, and with it the row of kinds in the panel: one star to throw is enough. It is still there in belts of old, which have nothing at the bottom. "Throw it for me" stays in the panel. No black hole: it needs a new look in the file (0.5).

## Where a flight ends, and its long middle
A flight ends before what a world is known for, if that is known and lit: the heart of Pluto, Herschel on Mimas, both halves of Iapetus, and the best sides of 13 worlds in all, from the table the tray of the ring already used (`airless::known_for`). As before 42 to 69 degrees beside the Sun, so that craters have shadows. On 12 days, from afar and from the planet, all 122 landings with that side in the day show it; before, 60 of them did not. In the night it cannot be shown, and the flight comes as near to it as the light allows. The way bends round to there from the start. At first it did so at the end, and the view swung by 9.6 degrees a picture; now by under 4.

While both ends are dots, more than 1.8 powers of ten away, a flight goes up to five times as fast. Straight from Pallas to Pluto it takes 5.8 s and not 6.5, all of Zach's walk 32 s and not 38, and the longest ones no longer have to hurry at their ends to stay under 6.5 s. Eight times would save 1.6 s more, and passes things faster than the 12% of their distance a picture that flights were held to so far.

## With a world to its end (`claude/sun-behind`)
Who dropped the Earth on the Sun and flew to it stood beside it for over an hour: the fall takes two months, and the clock stays calm beside a world. So there is one exception to point 1. If the world one stands beside will hit something, and something was done in this run, time goes by what is left of the way (`belt_mode/ride.rs`). The way is worked out once, beside the window, by the same code that says "Hits the Sun in 2 months" while a body is in the hand, with the days that the run will take.

With T days left the pace is (T + c) / 3.3 days a second, where c is two thirds of the touching distance over the speed at the touch. A body that falls from rest is c ((r / R)^1.5 - 1) from the touch, so at the end it comes nearer by the same share every second, and long before that the time left does. It is one rule without a seam. It starts from the calm pace, by a factor of e in a quarter of a second at most, and goes back to that after the touch. If all would be over within 1.5 seconds, it goes down to the ride's pace at once: a Moon thrown at the Earth from three radii at 24 km a second is seen for 3.5 s, where before it was there at once.

| Beside | Whole ride | Last ten radii |
|---|---:|---:|
| the Earth, let go at rest, into the Sun | 30.5 s | 11.4 s |
| the Moon, let go at rest, onto the Earth | 22.7 s | 11.6 s |
| a star of a fifth of the Sun, thrown at Jupiter | 30.9 s | 11.4 s |

The words say why: "until it hits the Sun". Slower and Faster go on from the pace that it has, and what they set stays to the end, however near the Sun that is. If the player had set the pace before, there is no ride. After the touch it is calm, also for a star that is on its way to its next hit: the next ride begins when one comes back to it or does something.

Played in the window (RTX 5060 Ti, 2560 x 1440, all known asteroids and maps, 25 December 2026): the Earth, pushed until the words said "Hits the Sun in 59 days", took 30.1 s from the start of the ride to the touch. 99% of the pictures within 11.3 ms, the longest 16.4 ms, just after the touch.

That run needed a pause: after the push the overview went at 2.3 months a second, and the 59 days were over before one could click on the Earth. So two things were added. What is let go with "Hits the Sun" slows the clock in the overview as what is dropped on the Sun already did (it comes nearer by a factor of e in 2.5 s), until somebody presses Slower or Faster or takes it back. And time waits during the flight to a world that will hit something, whatever that is.

Not covered: a world that first leaves its planet and hits something later (the forecast stops where it leaves), one that hits after more than four rounds and 400 days, and moons and asteroids that the run does not follow. A fall from Neptune's distance would take some 45 s. No record of a run changes: how fast time runs is no part of it.
