# The near Sun behind a world

25 December 2026 · Claude · `claude/sun-behind`, from `claude/release-0.4` (680961ff) · Tier 1, no accuracy claim, no change to physics, kernels or formats · for [ADR-071](../../decisions/ADR-071.json), after [the active Sun](sun-active.md)

## What was wanted

As soon as any world more than 14 pixels in radius stood nearer than the Sun, the near Sun gave way to the older flat one. Since a player can throw a planet into the Sun and fly along, that was the moment at which everybody looks. The near Sun is to stay.

## How it is drawn

1. What is farther than the Sun goes into each sample first, as before, and the Sun over it.
2. What is nearer goes once over all samples together, against the depth the Sun has left. So the Sun's glow and corona lie behind a world's disc, and a world that sinks into the Sun is hidden by it where it is under the surface.
3. Then comes the spread of bright light and the film, one for all. So the Sun's light spreads a little over a world's edge, as in a camera.

The list of things to draw is sorted by distance and has the Sun in it, so it is parted there. Each thing is in one of the two parts. Saturn's ring comes after Saturn in it, so it stands before the Sun with it.

**Where a world comes round from behind.** Behind the Sun all of its glow lies over a world, and the camera, which is set for the Sun, takes some of the world's light. In front there is neither. Both now go little by little: by the square of 1 - z/sqrt(z² + b²), where z is how much nearer the world is and b how far aside it is seen, at least one radius of the Sun. In truth half of the glow lies before a world that is as far away as the Sun. It is all of it here, or there would be a jump.

**Light close to the Sun.** From three solar radii the Sun is a disc of 19 degrees in radius. It is still seen from beyond the line where day would end for a star far away, and the shader of the worlds knows that now, for ground with and without air: the light of a disc with the sine w of its radius is taken as (cos + w) / (1 + w), which is nothing exactly where its upper edge sets. From where Mercury is outwards nothing changes. This is geometry; between the ends the curve is by eye.

**A small world before the disc** had a dot of light, as every small world has. Before the Sun it is dark, so the dot goes, and the dark one that is drawn there fades from 1.6 to 3.6 pixels of radius, where the world itself is large enough to see.

**Names.** The name of a world stands on its right side. That of one just beside the Sun's edge and behind it so lay on the disc, as if the world were before it. It now fades there and comes on a side that is free. What is behind the disc had no name before either.

**Another star before the Sun** still brings the older Sun back. The camera can be set for one of the two only.

## A fall that stopped

At the Sun the planets wait for the visitor. They did so whenever the near Sun filled the picture, also for somebody who goes with the falling Earth: it stopped at 9 solar radii and never came down. It could not show before, as the near Sun never came with a world in front of it. The planets now wait only for who is at the Sun itself. The measurement below found it, and `one_falls_into_the_near_sun_beside_the_earth` keeps it.

## Measured

RTX 5060 Ti, 2560 x 1440, 25 December 2026, no window, a million asteroids. Each picture is timed from its beginning until the card has done all of it. The camera goes with the Earth from 24 solar radii into the Sun, which stands behind it (`frame_times_beside_a_falling_world`, ignored by default). One run each.

| Earth from the Sun, solar radii | older Sun, median / 99% / longest | near Sun, median / 99% / longest |
|---|---|---|
| 24 to 16 | 2.9 / 4.0 / 5.8 ms | 2.9 / 9.9 / 12.4 ms |
| 16 to 9 | 3.1 / 4.3 / 5.0 ms | 8.9 / 10.0 / 11.0 ms |
| 9 to 4 | 3.2 / 4.1 / 4.9 ms | 8.4 / 9.8 / 10.3 ms |
| 4 to 2 | 3.6 / 4.2 / 4.8 ms | 7.2 / 9.9 / 10.2 ms |
| 2 to the end | 3.9 / 4.3 / 4.4 ms | 9.0 / 10.4 / 10.5 ms |

- **From picture to picture** the light of Jupiter, seen beside the Sun, changes by at most 0.8 of 255 where it passes from behind the Sun to before it (in steps of 0.02 solar radii).
- **Around the Earth** before the disc the Sun is as bright as without it: 100.7 against 100.8 of 255. The Earth's night side there is 6.7 where the Sun was 109.7.
- **The usual flights** (Saturn, Earth, Jupiter, the Sun, a thrown star, 1600 x 960), twice each in turn with the release before this change: 99% in 8.3 and 8.4 ms, there 8.4 and 8.2 ms.
- The picture tests pass on built-in AMD graphics too. Players there have the older Sun, 49 to 53 ms a picture in the middle, 2560 x 1440. With the near Sun forced on, it goes down to the least that there is (drawn once, gas for a quarter of the pixels along each side) and the card still takes 121 ms at 8 radii and 310 ms at 1.5, the Earth filling two thirds of the height.

## Not shown, or not right

- The near Sun has no asteroids in its picture, before and behind it, as before this change. The camera is set for the Sun, and they are far too faint for that. With the older Sun they were seen.
- How bright the day side of a world is beside the Sun is by eye. A world at three solar radii would be lit some 5,000 times as strongly as the Earth.
- Loops and eruptions of the Sun's edge never stand before a world that is nearer than the Sun's middle. A world that meets the Sun is taken into it at the first touch, so none is seen half sunk.
- The clock that lets the near Sun do with less counts what is drawn before the Sun as long as a picture is drawn once, which is so on every slower card. Only the second drawing that a quick card adds is taken to be as long as the first, without what stands before the Sun.
- In the window (one run, the same card and size) a ride into the Sun beside the Earth had 99% of its pictures within 11.3 ms and the longest at 16.4 ms.
