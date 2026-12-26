# Saturn's ring in better light

24 December 2026 · Claude · `claude/ring-light`, from `claude/release-0.4` 587e038 · exploratory (Tier 2), no accuracy claim · follows [Saturn's ring, painted from its ice](saturn-ring.md)

**Question.** Can some million particles look like countless pieces of ice in sunlight, from every side, close by and from afar, with a moon going through them?

## How it was lit before

1. **Counters.** Each particle adds 16 units to up to four pixels, always the same whether it is near or far. Broken ice adds ten times as many, into a second plane of counters. Nothing is known of how far away a particle was.
2. **From count to light.** A pixel's count gives the thickness along the line of sight, and one formula (light thrown once by an even layer) the light. Painted and particle ring share it.
3. **Few particles.** Below about one particle for what a pixel hides, the count was averaged over 13 pixels along the ring, and then the grain of the single pixel was multiplied back on. That is the sand.
4. **By angle.** One curve for all ice: `(180° - angle)^3.09`, and a surge of 55% within some 4° of the Sun's opposite, set to Hubble's and Voyager's brightness.
5. **Against the Sun.** 2% of the ice was dust, with a made-up lobe (Henyey and Greenstein, g = 0.88). Fresh spray had no light of its own: a beige lump like all others.
6. **What flies** was drawn as counted, a pixel each, at a distance taken from the middle of a flat cloud 2.5 radii long. Close to a moon that is too far away, so the spray was too thin.
7. **Shadows.** Saturn's, with the Sun's true size. The player's moons threw none, neither on the ring nor through the spray.
8. **Light from elsewhere:** a constant hint in Saturn's shadow. Nothing from Saturn's day side.
9. **Exposure:** 1.75, up to 8 times that on the way round to the night side; on the bright side a curve like film (2.7 y / (y + 0.045)), which darkens what is dark.
10. **Tone map:** `1 - 1 / (1 + x/2)^2`, mostly on the luminance. No glare.

## Sources

| What | From | Used for |
|---|---|---|
| Coarse ice by angle | Power law with 3.09: Dones, Cuzzi and Showalter 1993, as quoted for the B ring by [a Hubble study of the opposition and tilt effects](https://arxiv.org/abs/1007.0349) | as before |
| Fine grains by angle, 0.5 to 170° | [Hedman and Stark 2015](https://arxiv.org/abs/1508.00261), table 7, three terms for the G ring: g = 0.995, 0.665, 0.035 with shares 0.643, 0.176, 0.181 | broken ice, dust in the ring, the F ring |
| Opposition surge | [Déau and others 2009](https://arxiv.org/abs/0902.0289): 1.25 in the B ring, half as high at 0.20° | only read: narrower than one sees at the game's field of view |

## How it is lit now

1. **A hole in the particles is a hole in the picture.** Beside the counters of the picture the card works out how many particles would lie on each pixel, had nobody touched the ring, from Cassini's map. Smaller copies of both, down to 64 pixels, say whether there are more or fewer than chance allows (from 3 to 4.5 standard deviations of a count). A coarse copy only counts where the finer one does not speak against it: it may see a lane that is beside the place. Where nothing is torn the painted ring is drawn, every ringlet, no grain. Where ice has gone it is the painted ring that gets less light and hides less. Only what has come from elsewhere is lit by itself. After some turns lanes are wound up to threads too narrow for these copies. So where they find nothing, nine places along the ring, 32 pixels long, are asked too, and both halves have to say the same: a thread goes on both ways, the edge of a lane across the ring does not. The number is taken from as few pixels around as hold about 6 particles, and from no more than some 8 pixels away.
2. **Splashed ice** counts for ten in the counters, and lies in one plane of them with ice that a moon has only passed. The two are told apart by how rough that plane is in 6 by 6 pixels: the spread of the counts over their mean is about 0.44 for single particles and ten times that for splashed ones. That gives a least and a most; between them the share is taken that leaves the ring as it was measured. The clean way is a flag or a third plane from the kernels in cosmos-gpu. That is left for after 0.4.
3. **Spray** is where its particles are: 60% of a particle's light on its own pixels, the rest softly around, the last quarter only where there are many. Nothing is added by that. It flies over the ring and is none of its ice. A splashed particle hides 12% of what one in the ring does (ten times 1.2%), or the spray would be a wall. Beside the ring all ice is as thin, also what a moon has only pulled out.
4. **What a moon hides** is asked for each particle as it is counted, as in the ring's own window. Before this the ring at Saturn counted what is behind a moon too, and the shader guessed.
5. **By angle:** coarse ice as before. Half of the splashed ice is fine grains, with the curve of Saturn's G ring, and half lumps no brighter than the ring's. In the thick of the spray the fine grains count for less.
6. **Shadows.** Saturn's and those of the player's moons, with the Sun's true size, on the ring and through the spray. On the ring that is geometry: half an ellipse, as wide as the moon and its radius over the sine of the Sun's height long. In the spray nothing tells how deep it is: three moon radii to either side are taken.
7. **The map that is left** when one goes out through the door is painted by the same rules: splashed ice is told from the rest in the map's own places and hides 12%, and beyond the A ring all ice does. Before that it was a thick white patch there, and thin spray inside. And ringlets finer than the map of particles are put back into it where it has as much ice as was measured.
8. **Saturn's day side** lights the ring: a white ball's phase, half as bright as white, coming in flat.

**Our choice, not measured:** that a hit leaves grains like the G ring's, and half of it; the colour of broken ice; how thin the spray is; how much of its light is grain and how much veil; how deep the spray is where a shadow goes through it; that 6% of the ring's ice is fine dust between the pieces; the exposure.

**Not real yet:** a moon that has gone by changes the ring's finest ringlets too. Where the particles do not show it, because they are too few to, the measured ringlets stay. And threads one pixel wide, eight turns after a moon, are fainter among the particles than on the map that is left when one goes out: the counters' smallest copy has pixels twice as wide.

## What looked like light and was a mistake

Found by laying the picture beside the bare counters (`COSMOS_BARE=1` in `belt_mode/ring_light.rs`).

- **A pale ellipse beside the moon.** The ice there is as even as around it. It was the edge of where particles are marked as passed by the moon: they were taken for splashed ones.
- **A soft wavy dark edge along the lane.** No shadow: up to a hundred pixels beside the lane the coarsest copy said that the ring was torn, and there the light that comes through between the pieces was left out.
- **Fog in the Cassini Division before the moon.** The spray that flies in front of it was counted as ice in the ring a second time.
- **A faint curved line through the Division** is right: the moon's lower edge, seen through the thin ice.

## Tests

`a_hole_in_the_particles_is_a_hole_in_the_picture`, `a_moon_throws_its_shadow_where_it_should` (against rays in f64) and `splashed_ice_is_told_from_the_rings_own` are new. The first version of the first was wrong twice. The picture knew nothing of the moon, and nine in ten of its holes were the moon's own disc. And squares that lack a third of their particles went for whole ones, so that a right picture was off. The door's test (`both_sides_of_the_door_look_the_same`) keeps its limits, and its picture knows of the moon now, as the game's does.

Three older tests asked for something that is no longer so:

- `a_thrown_particle_is_a_point` allowed no light at all beside a particle. Now 40% of it is spread softly around on purpose. It still has to be a point: nothing beside it may have a fifth of its light. A dash, which the test was made against, would have.
- `thrown_ice_has_no_edges_of_its_own` drew ice that hides 800 km² a pixel. Thrown ice hides 1.2% of that now, which is less than what the shader draws at all, so the test saw black, and steps from black to not black. It draws a hundred times as much, its limits are as before.
- `a_particle_outside_the_ring_is_a_soft_patch` asked for as much ice in the map as one particle of the ring has. Now that is 12% of it, as in the picture.

## Times

Medians of a frame at 2560 by 1440 on an RTX 5060 Ti, in milliseconds, two rounds, before and now, a lane in the ring:

| Particles | Whole ring | Low, a lane against the Sun | A moon in the hand |
|---|---|---|---|
| 1 million | 0.75, 0.80 | 2.03, 2.01 | 1.87, 1.82 |
| 10 million | 1.81, 1.88 | 3.42, 3.48 | 3.31, 3.28 |
| 50 million | 5.32, 5.32 | 8.36, 8.37 | 8.19, 8.22 |

While the camera turns by quarters of a pixel the picture changes by less than 0.8 of 255 in the mean, against itself a pixel farther on.
