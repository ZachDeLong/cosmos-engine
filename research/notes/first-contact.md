# The first minutes of the Moon's hit: shadow, light, curtain, blocks

Tier 2, 30 December 2026, `claude/first-contact` from 216ec7cb. After [the edge of the melt](impact-edge.md). A review of the second film gives the hit 8 of 10 and names what is left: a grey patch right of the Moon just before the glow (0:23.0), a glowing collar that is a clean circle, little orange light on the Moon, straight and evenly spread beams (0:25 to 0:27), no large fragments that stay in sight (0:29 to 0:31). The run itself is not touched, and moons of ice are not.

## What is known

**A shadow from space.** In the middle of the Moon's shadow the ground throws back some hundreds to thousands of times less light than the day before: 936 times at 443 nm and 3,500 at 388 nm under a nearly clear sky, 40 to 170 where cloud reached in from outside ([Herman et al. 2018](https://amt.copernicus.org/articles/11/4373/2018/), EPIC; passages read). On the ground sunlight falls 7,000 to 18,700 times below the Sun's before ([Bernhard and Petkov 2019](https://acp.copernicus.org/articles/19/4703/2019/)). What is left is light scattered in from the sides, much the same all over a shadow 100 km wide ([Emde and Mayer 2007](https://acp.copernicus.org/articles/7/2259/2007/)). It is less red than sunlight, not more; the red ring at the horizon is seen from inside. Our shadow is 3,400 km wide, so its middle is darker still. **Its edge:** the Sun is 0.533 degrees wide, so half light lies over 0.0093 of the way from the Moon's edge to the ground: 15 to 30 km here, one or two pixels at five radii.

**Clouds and ground** lie at most 15 km apart in height, less than a pixel: one shadow for both.

**What boils a cloud, and when.** 0.3 kg of drops over a square metre need 0.8 million J, half a second under a sky full of rock at 2,300 K (impact-edge.md). What decides when a cloud goes is when it *sees* the melt: debris `h` radii up stands over the horizon as far as acos(1/(1+h)): 17 degrees for 0.05, 25 for 0.1, 40 for 0.3. So a front runs outwards as fast as the debris rises, first at tens of km/s, then ever slower.

**How bright.** Rock at 2,300 K is some 90 times as bright as a sunlit cloud (broken-look.md). So a surface that has a hundredth of its sky full of it gets as much light from there as from the Sun.

**Jets.** At 45 degrees most of what leaves faster than the hit came lies within 90 degrees of the way ahead, the fastest closest to it; 6.8% of the Moon's mass, up to twice as fast as it came ([Wakita et al. 2021](https://arxiv.org/pdf/2102.02303), at 3 to 5 km/s; read). Mass ahead over mass behind: about 8 at 50 degrees ([sand, 2024](https://arxiv.org/pdf/2404.16677)).

**Curtains and rays.** DART's cone had 18 main filaments, some followed for 0.5 and some for 8.8 km ([Dotto et al. 2024](https://www.nature.com/articles/s41586-023-06998-2), LICIACube); 70% of the boulders flew in one bundle 50 degrees wide ([Farnham et al. 2025](https://arxiv.org/pdf/2506.16694)). Strands form because grains collide; their spacing is 0.05 to 0.065 of the way flown, the same at all times, and they drift aside at 0.01 to 0.1 of their speed ([Kadono et al. 2020](https://arxiv.org/pdf/1912.08994)). Rays start where the ground is uneven under the edge of what hits ([Sabuwala et al. 2018](https://link.aps.org/doi/10.1103/PhysRevLett.120.264501)). Mass faster than v goes as v^-1.05 to v^-1.65 (Housen and Holsapple 2011, from a table elsewhere).

**Falling back.** Debris that comes down heats the sky to 50 to 150 times the Sun's light for an hour and more ([Melosh et al. 1990](https://www.nature.com/articles/343251a0), abstract). On Jupiter it began 6 minutes after the hits and glowed at 500 to 2,000 K ([Nicholson](https://doi.org/10.1017/S0252921100115465)).

**Fragments.** A block thrown out at 2.3 km/s is at most some 900 m wide, from the secondary craters of Orientale ([Singer et al. 2020](https://arxiv.org/pdf/2008.10132)). No published run of our case names a lump of the Moon that lasts; Citron and Stewart 2022 and Genda 2017 have none. So large solid pieces are *not* known to survive.

## What it was, one by one

From the film, from kept moments and from the shaders.

| Seen | Cause |
|---|---|
| grey patch | one shadow, not two: it is never darker than 15% (`lit.max(0.15)`). On black sea and brown land that looks dark, on white cloud it is light grey with a hard edge. It also came only with the pieces, 0.3 hours before the touch, not with the Moon |
| dark line and a second outline on the Moon | the dark line is the Moon's night side; the bright band outside of it is earthlight, which was counted as if the ground in the Moon's own shadow shone too. Until the touch the globe's picture lay inside the egg up to 0.98 of a ball |
| clouds gone at once | one clock for all of them: 0.04 hours after the touch, by a soft kernel 25 degrees wide that knows no horizon |
| light of the melt too weak | the sum is right, what it is shown as is not. Sunlight is shown in proportion. Light of the melt was shown to the power of 0.6 with the glow itself as 1: a surface that gets as much light from the melt as from the Sun came out five to nine times darker than in the Sun. And the sum knew only melt on the ground: what flies beside the Moon lit nothing |
| a circle for a collar | see below |
| straight beams | painted: in the cloud's box the noise was drawn out along straight lines from the point of the hit, by one noise of one width |
| no fragments | the run has 285 pieces after 0.6 hours that never melted, 110 after 1.2, nearly all of the Moon, 1.7 to 4.8 radii out; each alone or with a few others (the largest groups 10 and 2). They were drawn as 40 sparks each |

**Lumps in the run.** Whatever is 1.10 radii out and touches a neighbour (1.5 lengths of a piece, 255 km): after 0.6 hours the largest free ones have 29, 24 and 18 pieces, but with a seventh of the density of rock, so they are thick spray; after 1.2 hours none has more than 3.

## What has to hold

Written and committed before any picture of the new version was looked at.

| # | What | Bound |
|---|---|---|
| 1 | Light in the shadow, 60 km and more inside its edge, over the same ground in the Sun, before the film's curve (worked out in a test); on white cloud in the picture | under 1%; under 30 of 255 where nothing glows |
| 1b | Its edge, from 10 to 90% of the light | the sum, plus at most two pixels |
| 1c | Steps across it | one, on cloud as on land |
| 2 | The Moon's shape before the touch: longest over shortest as drawn against its pieces in the run | within 3% |
| 3 | A dark line round the Moon at 0.03 and 0.05 hours (row 1 of impact-edge.md, missed there) | under 10 |
| 4 | Where half of the clouds are gone: farther out from picture to picture for at least 1 s of the film, and never farther than the debris can be seen | holds at each kept moment from 0.01 to 0.12 hours |
| 5 | Light of the melt on the Moon and on the ground from the map, over a sum over all glowing cells and clouds in 64 bits | within 10% |
| 5b | A grey surface with as much light from the melt as from the Sun: brightness shown over that in the Sun | 0.5 to 1 |
| 6 | The collar at 0.03 and 0.05 hours: its brightness times width by direction. How uneven (spread over mean), over that of the light of the pieces there; and how alike the two are | at least 0.7; at least 0.5 |
| 7 | Streaks at 0.2 to 0.4 hours: angle to the straight line from the hit, spread | at least 5 degrees |
| 7b | Length of the rays, the longest tenth over the shortest tenth | at least 2 |
| 8 | Flashes of what falls back | only where pieces of the run come down |
| 9 | Blocks at 0.6 to 1.2 hours | one for each piece that never melted, no other |
| 10 | 2560 x 1440 on the RTX 5060 Ti at five radii | at most 0.5 ms more in each moment |
| 11 | `it_runs_smoothly`, quiet card | 99 of 100 under 16.7 ms |
| 12 | `nothing_jumps_in_a_direct_hit`, `_grazing_hit`, `nothing_jumps_when_moons_of_ice_break`, `the_look_holds` | hold |
| 13 | What impact-edge.md met (rows 2, 3b, 4b, 5, 9) | still met |

## What was changed

- **The shadow** lets no light through and is as soft as the Sun is wide. It has the outline of the stretched Moon and is there before the pieces are, from 2.6 distances of the touch on.
- **The Moon** is as long as its pieces say. Its globe gives way to them 0.2 to 0.3 hours before the touch, while it is still nearly round, so no ball looks out behind the egg.
- **Clouds** go by the heat they have got: how much of their sky glows is added up over the run's own time, with a horizon. That makes the front.
- **Light of the melt** is shown on the scale of sunlight and held back like bright light on film, by a logarithm. It now comes also from what flies, not only from what lies on the ground. Water throws it back but does not glow; it stays as cool as steam.
- **Rays** start as fast and in the way that matter left the ground there, bend as that falls, and are of uneven length and width. A piece of 255 km becomes drops spread over all the room it has; their mean way is the piece's own, so its momentum stays.
- **Falling back:** flashes where pieces of the run reach the ground again, and drops glow when they come into the air.
- **Blocks:** each piece that never melted and flies by itself is one dark tumbling block with three splinters, lit by the melt.

**From the run:** where it is hot, what flies, how fast and which way, where it comes down, which pieces never melted, the Moon's shape. **Drawn:** strands and rays below 255 km, steam, cracks, the form and the size of a block. By what is known such a block is a swarm of pieces under a kilometre or a few.

## What came out

Kept moments of one run, 100,000 pieces, 45 degrees, last shader (`scripts/first-contact.py`, `scripts/impact-edge.py`, `melt.rs`). "Was" is 216ec7cb, measured in the same way.

| # | Was | Is | Bound | |
|---|---|---|---|---|
| 1 | 15% of the light | none; at most 26 of 255 in the picture, clouds too | 1%; 30 | holds |
| 1b | - | from 10 to 90% in 22, 35 and 55 km, the Sun's own 12, 24 and 45 | that and two pixels | holds |
| 1c | two outlines | one, by the law | one | holds |
| 2 | 1.286 against 1.361 (5.5%) | 1.330 against 1.361 (2.3%) | 3% | holds before the touch. Just after it (0.01 h) 1.47 against 1.58, 7% too round |
| 3 | 20.2 and 20.5 | 20.1 and 14.1 | under 10 | **missed.** In this view it is the Moon's own shadow on the ground beside it, and its night side |
| 4 | one clock | 17.5, 20.3, 23.8, 31.5, 41.4 and 51.7 degrees at 0.01 to 0.12 h; the debris can be seen to 25, 27, 34, 51, 72 and 92 | outwards, never farther than that | holds |
| 5 | - | 4% where the melt lies; 12.7% for the worst place beside a low curtain | 10% | **missed** beside the curtain |
| 5b | 0.11 to 0.2 | 0.77 for ground of 0.12, 0.67 for 0.18, 0.55 for 0.3; 0.30 for cloud of 0.9 | 0.5 to 1 for grey | holds for rock and ground, not for white cloud, which is held back more |
| 6 | 0.77 and 0.77; alike 0.62 and 0.59 | 0.72 and 0.30; alike 0.78 and 0.38 | 0.7; 0.5 | holds at 0.03 h, **missed at 0.05 h, and worse than it was.** By then steam all round is lit as brightly as film can show |
| 7 | 6.1 and 18.8 degrees | 6.4 and 9.2 | 5 | holds, but the old picture passed too: the measure does not see what the eye sees, and proves nothing |
| 7b | 3.1 and 8.8 | 3.8 and 3.5 | 2 | the same |
| 8 | anywhere hot | only in cells that pieces have reached | that | holds by how it is made; not measured in pictures |
| 9 | 40 sparks each | one block for each | one each | holds by how it is made; not counted in pictures |
| 10 | 3.9 to 7.2 ms | 3.9 to 7.5 | 0.5 more | **missed** at 0.02 h (+0.6) and 0.08 h (+0.7) |
| 11 | 15.2 ms for 99 of 100 | three runs, 63.0, 25.3 and 84.2 ms, all with compilers running beside them | under 16.7 | **open:** no quiet run was had, so it is neither met nor missed |
| 12 | hold | direct hit at most 1.11 of 255 from one picture to the next, graze 3.90, ice 6.13, none odd; `the_look_holds` | hold | holds |
| 13 | 1,544 and 1,307 km; 3.7%; 0.98; 1.00; brightness 99 and 111, 53 and 95% glow | 646 and 616 km; 3.7%; 0.98; 0.99; 96 and 111, 52 and 94% | rows 2, 3b, 4b, 5, 9 there | hold; the border of the melt is less than half as wide as it was |

**Times**, 2560 x 1440, RTX 5060 Ti, the two programs in turns, no compiler, the middle one of three rounds, in ms, five radii away:

| Hours | -0.1 | 0.01 | 0.02 | 0.03 | 0.05 | 0.08 | 0.12 | 0.18 | 0.3 | 0.45 | 0.6 | 0.9 | 1.2 | 2 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| before | 3.9 | 5.9 | 6.0 | 6.0 | 6.2 | 6.2 | 6.1 | 6.4 | 7.1 | 7.2 | 7.1 | 6.9 | 7.0 | 6.4 |
| after | 3.9 | 6.4 | 6.6 | 6.5 | 6.7 | 6.9 | 6.6 | 6.9 | 7.5 | 7.4 | 7.4 | 7.1 | 7.0 | 6.9 |

At 0.05, 0.12 and 0.3 hours from other places: near, 1.9 radii, 15.0 13.9 15.6 before and 16.6 15.1 14.7 after; far, 18 radii, 3.1 2.9 3.4 and 3.4 3.0 3.6; night side 4.4 3.9 3.9 and 4.9 4.3 4.4. A compiler ran during a part of these.

The table above and row 10 are from the last quiet round, before `claude/v0.5` with built-in graphics was merged and before the Moon was put behind the Earth's rim (93fba144). The one round after that had up to 7 compilers beside it and says nothing. The rows measured in pictures are from before the merge too. Of the three runs of row 11 the first two are from before the merge as well. The tests of row 12, `melt.rs` and the ones of ice were run again after it.

**Still to be measured:** row 11 and row 10 on the merged program, on a PC that builds nothing (`COSMOS_UNTIL=230` ends the story of `it_runs_smoothly` early enough for one turn on the card).

**Found on the way, and mended**

- The Moon stood before the Earth where it should be behind it. Seen from the side it comes down behind the rim, where the Earth has few pieces, and there it was drawn over the last 20 pixels, or half through them. Where the ball of the Earth, not yet hit, is nearer than the Moon, the Earth is seen now (`the_earth_hides_a_moon_behind_it`). All pictures of this work before that were taken with the Moon in front, so none showed it.
- Stars shone through the Moon's shadow, and the Moon's rim had a step where the Earth begins, 5 to 7 s before the touch: the shadow also took away how much the globe hides. No test saw it, only the film.
- Round dark holes in the glow about 20 minutes after the hit: small lumps of the run, whose glowing cloud ended at a smooth ball put before each piece. That ball is now as broken as the lump. Dark patches with cracks at the edge of the melt, and ragged ones on it hours later, are ground that never melted in the run, and stay.
- With one more loop before an early way out the compiled shader gave the ground no light at all, without any error. The nine readings are written out now. The tests of the light work on the CPU and cannot see such a thing.
- The new front did not fit the one of ice, and a hit of icy moons would have ended the program. `nothing_jumps_when_moons_of_ice_break` found it.

**Measures that were changed after the bounds were written.** Row 6 takes the light before the film's curve, red less blue, or steam counts as much as melt. Rows 6 and 7 and those of impact-edge.md now look for the Earth in each picture: it lies up to 27 pixels beside the middle, another way in each run of the program. The bounds are the ones that were written.

**Limits.** One run, one card, 100,000 pieces. Light of what flies is that of a round cloud over each cell. Thin glassy lines are left at the limb that was hit, 0.3 to 0.6 hours after; the ring of steam has straight stretches in its first seconds, for the map has 48 x 48 places. Blocks are drawn some 110 to 300 km wide, which nothing known supports; they show where solid rock is, not how large it is.

**To look at again** if the run gets more pieces (the strands and the blocks are made for 255 km), or if somebody publishes a run of this hit with the sizes of what stays solid.
