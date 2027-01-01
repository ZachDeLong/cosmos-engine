# Moons that hold together: strength of rock and ice

27 December 2026 · Claude · `claude/v0.5` · exploratory (Tier 2), no accuracy claim · **stages 1 to 3 are built and tested; 4 is in the game, behind `--break-worlds`**

**Question.** Our rock flows like a liquid. For worlds that is right. A moon is held by the friction in its rock too. What has to be added so that moons break as they should, and what does it cost?

## Before anything is built: is the ground firm?

Written and committed before these runs. They use the crash as it is, without strength. If the liquid moons are already wrong, strength built on them says nothing.

**A. A small moon alone, 10 hours, 100,000 pieces.** Four of them: rock of 2.1e22, 2.1e21 and 2.1e19 kg (the last is the 123.5 km body of Meier et al. 2026), and half ice, half rock of 2.31e21 kg (the Rhea of Teodoro et al. 2023). Each must hold:
- half radius steady to 0.5%;
- pieces at rest: their speed (root mean square) below 1% of the escape speed;
- pressure in the inner half within 10% of the solution. Friction is a share of the pressure, so noise in the pressure is noise in the strength.

**B. Liquid twins, head-on,** 2.1e22 kg each, all rock. Half of the mass is left at 4.25 km/s in Meier et al. 2026 (table 3, one million pieces of quartz). Our rock is denser, 3,270 against 2,650 kg/m³. The weight that holds it goes with the cube root of the density, so the speed goes with the sixth: 4.40 km/s. Bound: 10%, so 3.96 to 4.84.

**C. Liquid, one to ten,** 3.81e21 and 3.81e20 kg, head-on: 4.23 km/s there (table 2), 4.38 for us. Bound: 10%, so 3.94 to 4.82.

### What came out

27 December 2026, RTX 5060 Ti. `cargo run --release -p cosmos-crash --example small -- KG ICE PIECES HOURS` for A, `--example run -- OUT m=3.51e-3,3.51e-3 iron=0,0 angle=0 speed=2.819 hours=12` for B.

**B holds.** Largest body 12 hours after the touch: 0.621 of all mass at 4.00 km/s, 0.521 at 4.40, 0.424 at 4.80. Half is left at **4.49 km/s**, 2% above the 4.40 that were expected.

**C holds.** 0.549 at 3.99 km/s, 0.444 at 4.40, 0.339 at 4.80. Half is left at **4.18 km/s**, 5% below the 4.38 that were expected.

**A holds in part.** 10 hours alone:

| | Half radius (0.5%) | Speed over escape (1%) | Pressure, inner half: mean, scatter (10%) |
|---|---|---|---|
| Rock, 2.1e22 kg | **+0.59%, a miss** | 0.14% | +0.2%, 5.6% |
| Ice and rock, 2.31e21 kg | +0.42% | 0.19% | +1.0%, **10.5%, a miss** |
| Rock, 2.1e21 kg | **+1.00%, a miss** | 0.18% | +0.2%, 9.3% |
| Rock, 2.1e19 kg | −0.28% | **7.7%, a miss** | −0.9%, **19.8%, a miss** |

The pressure is right on average, but from piece to piece it scatters. The moons swell a little: the first has done 0.49 of its 0.59% within 2 hours, the ice moon 0.36 of 0.42. So they are not quite at rest when they are let go, rather than drifting for ever.

**The smallest does not come to rest at all.** Its pieces still move at 12 m/s after 10 hours, where 1.6 is allowed. Its middle is under only 0.02 GPa, about a 5,000th of what it takes to squeeze rock noticeably, so a tiny fault in the density is a large one in the pressure. Whether that is the cause was not looked into. It also took 19 minutes for the 10 hours, and 13 to calm.

**What follows for the design:** the liquid base is good enough to build on, B and C say so. But small moons have to come to rest for longer before a crash, and friction must take a pressure that is smoothed over neighbours if the scatter shows in point 3. Both belong to the first stage. **Point 8 below (two lobes) cannot be judged with a moon that boils by itself:** the smallest moon has to lie still first, by the bounds of A. If that cannot be had, moons below some size do not break in the game, and that size is measured and told.

**Time,** 100,000 pieces, the card alone, 12 hours after the touch: 110 to 142 s for B, 163 to 232 s for C.

## The design

**In short.** Add friction inside solid rock and ice. No glue. Friction decides how a body of more than about a kilometre breaks; glue (cohesion, cracks that open under tension) counts below that (Jutzi 2015). So moons will hold together, slide along faults and stay lumpy, but the runs will not show single cracks. A piece is 5 to 50 km wide in a moon; cracks stay drawn, as they are now.

### What a piece knows more than today

A tensor of shear stress S: how hard its surroundings try to change its shape (five numbers, and five for how fast they change; 64 bytes, 6.4 MB for 100,000 pieces).

1. **It is a spring first.** S grows with the change of shape, times the shear modulus: 44 GPa for rock, 76 for iron, about 3.5 for ice. It turns along with the piece (Jaumann rate; Meier et al. 2026, eq. 13).
2. **Then it slips.** S can never be more than the friction holds (eq. 31 to 36; Collins et al. 2004). What slips turns into heat.
3. **Hot rock is weak.** The limit falls as tanh(1.2 (melting point / temperature − 1)). Melt has none: there it is the liquid of today. Our tables know where melting begins.
4. **No pressure, no hold.** Friction is a share of the pressure, so loose debris flies freely, and nothing is ever pulled together by S. That also spares us the known clumping of such codes under tension.

| | Holds at most, at pressure P | Never more than | From |
|---|---|---|---|
| Rock | 0.8 P, or 2 P / (1 + 2 P / 3.5 GPa) where that is less | 3.5 GPa | Meier et al. 2026; Emsenhuber et al. 2024; Denton et al. 2026 |
| Iron | the same with its own limit | 0.68 GPa | Emsenhuber et al. 2024 and the Caloris paper of 2026 (arXiv:2608.26957). The table of Denton et al. 2026 has 6.8, most likely a slip |
| Ice | 0.55 P up to about 24 MPa, then 8.3 MPa + 0.20 P | 0.147 GPa | measured at 77 to 115 K, Beeman et al. 1988; the limit from Hirata et al. 2020, table A1 |

**Cold ice is slippery.** At the pressure in the middle of Rhea (0.37 GPa) it holds about 80 MPa, rock 300. This answers what the note on colliding moons left open. It also means that ice may not simply get the numbers of rock. Which change of shape a moon keeps then depends on its rocky core.

### Where it goes in our code

- `push_cs` sums, in the loop over neighbours that it has already, how the speed changes from place to place, and the correction for uneven neighbours (eq. 20 to 24). Without that correction a turning moon loses 10% of its spin in three turns, with it under 0.1%. The force of S is added there too.
- `dense_cs` has pressure and temperature, so it cuts S down to what friction holds.
- `drift_cs` carries S forward between steps, as it does the speed.
- **With strength switched off the results stay the same to the last bit.** The gas and the crash of large worlds must not change by accident.

### When it is on

If both together have less than 0.7 Earths. *(Since 31 December also our Moon at the Earth, the Moon alone and until an hour after the touch: [collision-audit](collision-audit.md).)* Above that friction no longer changes how much is left (Meier et al. 2026, figure 3). So our Moon at the Earth stays as it is, and so do the films. **But** Denton et al. (September 2026) find that it can still decide whether a whole Moon or a disc is left of Theia, with at least 500,000 pieces; with 100,000 they do not see it either. One run of our Moon at the Earth with strength belongs to the trial, only to look at.

### What it costs

| | |
|---|---|
| More work for a step | 17% on average, 33% at most, in the code of Meier et al. Not measured in ours |
| More steps | about 20% for rock: a spring carries sound faster (7.6 against 6.3 km/s) |
| A frame | the same: each frame plans a fixed amount of work. The crash takes longer instead, by about half |

**Small moons are slow, with or without strength.** The step follows from the time that sound takes through a piece, but falling back takes an hour at any size. So half the size means twice the steps. See below what that means for the clock.

### Other ways, and why not

| | Why not |
|---|---|
| **Thick syrup** in place of a spring: no memory, half the work | It creeps. With as much thickness as our step allows, a body of 123 km would flow flat within some hours: about 1e-4 of its size a second. Two lobes would never last |
| **Glue and cracks** (Grady and Kipp) | Counts below about 1 km. Our smallest piece is larger. Comes back if we break asteroids |
| **Pores that are crushed** | Doubles or triples what loose small bodies withstand (Jutzi 2015). Real for Mimas and rubble; left for later |
| **Hard balls that touch** | Knows no melting and no steam |
| **One friction for all** | Ice at depth would be three to four times too strong |

## What must hold

To be fixed with Zach's yes, before anything is built. 100,000 pieces if nothing else is said. Speeds of others are raised by 3.6% for our denser rock, as in B.

| # | What | Bound | Close |
|---|---|---|---|
| 1 | Strength off: gas, shocks, a classic blow of 1 hour | the last bit | none |
| 2 | A shear wave in a box runs at the root of G / density | 2% | 5% |
| 3 | A solid moon turns three times: spin kept; its S when nothing deforms it stays 0 | 0.5%; below 1% of what friction holds | 1%; 3% |
| 4 | A bank of sand slumps (30°, as high as long): runs out 1.2 times its length (Lube et al. 2005, measured) | 15% | 25% |
| 5 | Twins of rock, 2.1e21 kg each, head-on: half is left at **3.27 km/s** | 10% | 20% |
| 6 | Twins, 2.1e22 kg each: half is left at 5.28 km/s | 10% | 20% |
| 7 | One to ten, 3.8e21 kg: half is left at 5.40 km/s | 10% | 20% |
| 8 | Twins of 123.5 km at 100 m/s: shortest over longest axis | liquid above 0.9, with friction below 0.7 | below 0.8 |
| 9 | Icy moons, 1.10 + 2.31e21 kg at 3 km/s, **liquid**, 15, 45 and 75°: mass of the two largest as Teodoro et al. 2023, figure 3 | 0.10 of all mass | 0.20 |
| 10 | The same with strength | no number is published: told, not judged | |
| 11 | Energy; spin | 2% of the blow; 0.5% | |
| 12 | In the game, 2560 × 1440 | 99 of 100 frames under 16.7 ms; a crash at most 1.6 times as long as without | 2 times |

Why 10% in speed: that is how far the published works lie apart from each other at best. Why 0.7 in point 8: two balls that touch have 0.5, and anybody sees that 0.7 is not a ball.

## Order

1. **The matter:** why the smallest moon does not lie still; then S on the card, points 1 to 4. No moon is broken before they hold.
2. **Rock moons:** 5 to 8, with a picture of the two lobes.
3. **Ice:** 9 and 10.
4. **In the game,** behind `--break-worlds`: the moons of Saturn and Jupiter can break. Today only Mercury, Venus, the Earth, our Moon and Mars can. Then 12.
5. **The look of ice** (rest of step 3 of [the plan](../../docs/PLAN-0.5.md)).

**Stop** if 1 or 3 cannot be reached. If 5 misses by more than 20%, the reason is looked for before any ice.

**Not solved by this:** when the pieces become bodies again, the game makes a ball of each. A moon of two lobes would snap into a ball. Until there is something better it stays in pieces for as long as one watches. That needs a design of its own.

---

## Why the smallest moon does not lie still

27 December, evening. Zach said yes to beginning with this.

**What is suspected, written before the runs.** A place on the card has 24 bits. While two worlds come to rest they lie at x = ±40 Earth radii, so that neither feels the other. There a place can only change in steps of 24 m. In the Earth the pieces lie 200 km apart and that is nothing. In a moon of 115 km they lie 4 km apart, and 24 m of error in every place means an error in the density of up to some tenths of a percent, which is more pressure than the moon has in its middle. Worse, such a piece moves some metres in one step: less than the smallest change there is, so it does not move at all. If this is it, the same moon calmed close to 0 lies still. If the time was only too short, one calmed at 40 for twice as long does better. Tried with 20,000 pieces and 2 hours, everything else alike.

**It was this.** 20,000 pieces, 2 hours after letting go:

| Calmed at | For | Speed over escape | Pressure scatters by |
|---|---|---|---|
| 40 Earth radii, as before | 12 units of time | **7.3%** | 30% |
| 40 | 24 | **8.8%** | 35% |
| 1 | 12 | 0.37% | 12% |
| 0.18 | 12 | 0.26% | 13% |
| 0.18 | 24 | 0.19% | 13% |

Longer at the old place made it worse, so it was not a matter of time: the coarse places keep shaking the moon.

**Mended:** two worlds that touch at less than one Earth radius come to rest at ten times that distance. Larger ones stay where they were, so the Earth's crashes begin as before. The test `a_small_moon_lies_still` (12,000 pieces a moon, 35 s) gives 0.50% now; the same moon at the old place gave 2.7%, and 1% is allowed. With 6,000 pieces and 6 units of time the old way passed too, at 0.69%, so that would have been no test.

**A once more,** all four moons, 100,000 pieces, 10 hours, bounds as before:

| | Half radius (0.5%) | Speed over escape (1%) | Pressure: mean, scatter (10%) |
|---|---|---|---|
| Rock, 2.1e22 kg | +0.20% (was 0.59) | 0.12% | +0.2%, 5.6% |
| Ice and rock, 2.31e21 kg | +0.17% (0.42) | 0.13% | +1.0%, **10.4%, a miss** |
| Rock, 2.1e21 kg | +0.21% (1.00) | 0.11% | +0.2%, 9.4% |
| Rock, 2.1e19 kg | **+0.56%, a miss** (−0.28) | 0.07% (7.7) | −0.5%, **13.2%, a miss** (19.8) |

So the swelling had the same cause, and what the design said above, that small moons must come to rest for longer, was wrong. What is left is small. The scatter of the pressure is not motion: it stays the same however long the moon rests. Its cause was not looked into. Friction takes a pressure smoothed over neighbours if it shows in point 3.

**Open for the game:** there two worlds rest for 3 units of time, in these runs for 12. Whether 3 is enough for a small moon is looked at in stage 4.

---

## Stage 1: friction on the card

28 December. Zach said yes.

**One more test, written down before it was run.** The bank of sand (point 4) ran out 17% too far, and farther with finer pieces. So friction is measured by itself: a slab of sand of 30 degrees, 24 pieces thick, on ground of the same sand that stays, without ends to the sides. On a slope of 28.5 degrees it must stay (after ten times the time of a fall through its height slower than 1% of what it would have without friction). At 31.5 and 40 degrees it must slide, gaining speed by g (sin − tan 30° cos), to 10% at 40 degrees.

**Corrected in stage 2.** These results had a mistake in the heat of friction between pieces. The new numbers are [below](#a-mistake-of-stage-1-found-here); those here stay as they were.

**Results.** α = 1 and β = 2 as in the liquid; 20,000 pieces in the moon, 36 layers in the bank. Tests: `crates/cosmos-crash/tests/strength.rs`; the moon also by `examples/solid.rs`.

| # | What | Wanted | Is | |
|---|---|---|---|---|
| 1 | Strength off: nothing changes | the last bit | see below | holds as far as it can be tested |
| 2 | Speed of a shear wave | 2% | 0.26% | holds |
| 3 | A solid moon turns three times: spin | 0.5% | 0.41% (0.15% along its axis; a liquid moon 0.14%) | holds |
| 3 | its shear, of what friction holds | 1% (close: 3%) | 2.3% | close |
| 4 | The bank of sand runs out 1.2 times its length | 15% (close: 25%) | 1.40, 17% too far | close, but not settled |
| new | Slope of 28.5°: stays | under 1% of a free slide | 1.7%, and it still creeps | missed |
| new | Slope of 40°: gains 0.2005 g | 10% | 0.206 g, 3% | holds |

**Point 1.** The card gives other last digits each time the same program runs, so results cannot show this. Compared instead was the compiled code of the 43 old kernels: 39 are the same. The four that push the pieces have the same calculations (985 of 985 instructions that are no jumps, in the common one), but one variable is set a few instructions later and the jumps are laid out differently (6 fewer instructions). No number should change by that; it is not proven bit by bit.

**What went wrong on the way, in this order.**

1. *The moon lost 2.3% of its spin in three turns.* Meier et al. correct the gradient of the speed for others lying unevenly around a piece, but not the force. With the correction in both, no pair turns itself (Bonet and Lok 1999): 0.41%.
2. *Steps for the faster sound of a solid halved nearly all steps and doubled the cost.* Left out. A still moon was then noisier (0.08% of escape speed in place of 0.03), but that was gone after the third change (0.02%).
3. *Sand slid where it should lie: at 28.5° as if it held 26 to 28.* Looked at layer by layer, the forces carry what they should, but the shear of single pieces points in slightly different ways, and 3 to 7% of the hold is lost. Shorter steps changed nothing. A smoothed pressure alone made it worse. The cause was Balsara's factor: it turns the friction between pieces down wherever matter shears, so noise is never damped. Meier et al. do not use it. With all of that friction the noise is gone, but at 40° it brakes the slide by 20%. So now it is whole, and only acts on what is left after the smooth flow is taken out (van Leer's limit, after Frontiere et al. 2017 and Rosswog 2020), together with the smoothed pressure.

**The slope test was changed after its first runs.** At first the slab was laid down on the slope at once. It then swings, and holds nothing while it bounces. Now it comes to rest flat and is tilted slowly. The bank too comes to rest first. The bounds are the old ones.

**The bank does not settle with finer pieces.** 18, 36 and 54 layers: 1.16, 1.40 and 1.66 times its length, so 17% is partly luck. The end was taken as the last place with half a layer of pieces, and the finer they are, the thinner the splash that counts. Where the sand is thicker than 3% of the height it ends at 1.16, 1.34 and 1.40, which seems to settle near 17% too far. That second measure was thought of after the runs. Others found: Lajeunesse et al. 2005, 1.0 (measured); Szewc 2017, 1.3 (the same method as here). A real channel also has walls that brake, ours has none.

**Friction is a few percent too weak near its limit**: 28.2 to 28.5° in place of 30° when it moves slowly. More friction between pieces (α = 2) would bring the slope under its bound (0.75%). Not taken: it would be chosen by the test, and the liquid uses 1.

**Cost.** 100,000 pieces: 32 s in place of 25 s for the same time, 28% more. 320 bytes more for each piece.

**Checks.** `i_the_window_can_pause_and_start_again` (cosmos-gas, `planet`) fails when it runs beside the other tests of its file, with the old kernels too: it counts on 60 pictures taking less time than they do on a busy card. Alone it passes. Not mended here.

**Not tested yet:** iron and ice, softening with heat, and two materials that touch. A crash with these kernels and no friction must give what the liquid gives, since the friction between pieces differs now: that comes first in stage 2.

---

## Stage 2: rock moons

28 December. Zach said yes. **Written and committed before the runs.**

**First: no friction, new kernels.** The kernels for solids treat the friction between pieces differently, and correct the force. With nothing held they must break moons as the liquid's kernels do. Twins of 2.1e22 kg, head-on, 4.00, 4.40 and 4.80 km/s, both kernels from the same start: the largest body within 0.03 of all mass each time, and half is left at a speed within 3%. If that fails, points 5 to 7 say nothing about friction until the reason is known.

**Points 5, 6 and 7** as in the table above: three speeds each (the expected one, and 9% to either side), 100,000 pieces, 12 hours after the touch, half by a straight line between the two nearest. If half is not between them, one more speed. For 5 the liquid too, at the expected speed, to see what friction does.

**Point 8.** Meier et al. do not say how they measured the shape; 0.9 and 0.7 are ours. Taken here: the largest lump, how far it reaches along its three axes, without the outermost 0.5% of its pieces at each end. Two balls that touch have 0.5. They touch at 100 m/s, which is less than the 156 of a fall together, so they begin at rest where that gives 100. Judged 10 hours after the touch, head-on.

**Point 11** (energy to 2% of the blow, spin to 0.5%): on all of these, and on one hit of twins at 45 degrees, where there is spin to lose. Spin is counted against that of a graze at the same speed.

**Finer pieces:** point 5 at one speed with 200,000 and 400,000. Told, not judged.

### A mistake of stage 1, found here

The first check held for the mass (largest body within 0.026 of the liquid's), but **energy did not stay**: 2.3 to 3.0% of the blow were missing after 6 hours, and later two of three runs blew up. Stage 1 had never looked at energy.

Two causes, both in what replaced Balsara's factor. The friction between two pieces was reckoned with how fast they close in *beyond the smooth flow*, and so was its heat; but the work it takes goes with how fast they *do* close in. And it could push pieces that already part. Now it acts only on pieces that close in, never with more than they do, and its heat is its work. Besides, the correction for uneven neighbours could grow without end for a few pieces flying alone in one plane; beyond 8 (it is 3.5 on a flat surface) there is none now. That was not tried without the other, so it is not known whether it was needed.

The test `a_moon_that_breaks_keeps_its_energy` (13 s) gives 0.08% with friction and 0.02% without; with the old kernels 3.6%. The kernels for liquids are the same as before, instruction by instruction.

**Stage 1 once more,** same bounds:

| # | What | Wanted | Was | Is | |
|---|---|---|---|---|---|
| 2 | Speed of a shear wave | 2% | 0.26% | 0.26% | holds |
| 3 | A solid moon turns three times: spin | 0.5% | 0.41% | 0.41% | holds |
| 3 | its shear, of what friction holds | 1% (close: 3%) | 2.3% | 2.35% | close |
| 4 | The bank of sand, 1.2 times its length | 15% | 1.40, 17% too far | **1.26, 5% too far** | holds |
| new | Slope of 28.5°: stays | under 1% of a free slide | 1.7% | 1.6% | missed |
| new | Slope of 40°: gains 0.2005 g | 10% | 0.206 g | 0.1985 g, 1% | holds |

The bank with 18, 36 and 54 layers: 1.07, 1.26 and 1.33 times its length (was 1.16, 1.40 and 1.66). Closer together than before and all inside the bound, but still not settled.

### No friction, new kernels

Largest body, of all mass, 12 hours after the touch. Bounds: 0.03, and 3% in speed.

| | 4.00 km/s | 4.40 | 4.80 | Half is left at |
|---|---|---|---|---|
| Liquid | 0.620 | 0.524 | 0.434 | 4.51 km/s |
| New kernels, nothing held | 0.608 | 0.506 | 0.409 | 4.43 km/s, 1.8% less |

**Holds,** but it leaves a little less each time, so the difference is not chance.

### Moons with friction

100,000 pieces, head-on, 12 hours after the touch.

| # | | Largest body, of all mass | Half is left at | Expected | |
|---|---|---|---|---|---|
| 5 | Twins, 2.1e21 kg | 0.567 at 2.94 km/s, 0.358 at 3.27, 0.070 at 3.59 | **3.05 km/s** | 3.27 | 7% below, holds |
| 6 | Twins, 2.1e22 kg | 0.648 at 4.80, 0.499 at 5.28, 0.340 at 5.76 | **5.28 km/s** | 5.28 | 0.1%, holds |
| 7 | One to ten, 3.8e21 kg | 0.680 at 4.90, 0.568 at 5.40, 0.395 at 5.91 | **5.60 km/s** | 5.40 | 4% above, holds |

What friction does: the twins of 2.1e21 kg at 3.27 km/s keep 0.358 with it and 0.030 as a liquid.

**Point 11 holds.** Energy is at most 0.11% of the blow off in all runs with friction. Spin at most 0.04% of a graze, in the hit at 45 degrees (1.08 km/s, both go on, half and half).

**Finer pieces,** point 5 at 3.27 km/s: 0.358 of all mass is left with 100,000 pieces, 0.316 with 200,000 and 0.319 with 400,000. So 100,000 leave some 0.04 too much there. By the slope of point 5 that is 0.06 km/s: half would be left at about 2.99, 9% below what is expected. Still inside, but only just, and reckoned, not run.

### Two lobes (point 8)

![A cut through both, 2 and 10 hours after they touched](strength-lobes.png)

Twins of 2.1e19 kg (radius 115 km) that touch at 100 m/s. Shortest over longest axis:

| | 2 h | 4 h | 6 h | 8 h | 10 h | Wanted | |
|---|---|---|---|---|---|---|---|
| With friction | 0.658 | 0.658 | 0.659 | 0.659 | **0.659** | under 0.7 | holds |
| Liquid | 0.30 | 0.51 | 0.41 | 0.74 | **0.46** | over 0.9 | missed |

**The liquid is no ball yet after 10 hours.** It swings between a cigar and a lens. Run longer afterwards, with 20,000 pieces: 0.93 after 30 hours, 0.96 after 35, 0.98 after 40. With friction the same moons stay at 0.65 for all 40 hours. So the liquid does become a ball and friction prevents it, but the bound was written for a time that was too short. Meier et al. show a round one; how many hours it took them, the text does not say.

Energy: the swinging liquid loses 2.2% of the blow in 10 hours and 2.9% in 40. That is over the 2% of point 11, which was meant for friction (0.08% there). The blow is tiny here, and it is the old kernel: not looked into. Spin with friction drifts slowly: 0.08% of a graze in 10 hours, and with 20,000 pieces 0.40% in 40.

### What this means

Rock moons break about as in the published runs, and slow ones stay lumpy. Weakest is the smaller pair, 7% low, about 9% with finer pieces.

**Checks.** cosmos-crash 21 passed, 1 ignored. cosmos-gas 21 passed, and `i_the_window_can_pause_and_start_again` failed as before. The viewer 568 of 569: `leaving_does_not_wait_for_a_busy_card` failed with "too little work to tell", as once before (`moons-results-2.txt`). Both pass alone (four times and once), so both hang on how busy the card is. Not mended here.

**Not tested:** iron, ice, hot rock (nothing here melts much) and two materials that touch. No moon has been broken in the game with this. The tiny pair took 20 minutes for 10 hours with 100,000 pieces, too slow for the game as it is.

---

## Stage 3: ice

28 December. Zach said yes. **Written and committed before the runs.**

**The published numbers.** Figure 3 of Teodoro et al. 2023 is made of lines, so its steps can be read from the PDF itself, not by eye. After 9 hours, at 3 km/s when still far away, the two largest have this share of all mass:

| Angle | 5° | 15° | 25° | 35° | 45° | 55° | 65° | 75° |
|---|---|---|---|---|---|---|---|---|
| The largest | 0.004 | 0.003 | 0.271 | 0.434 | 0.517 | 0.616 | 0.657 | 0.671 |
| The two largest | 0.007 | 0.005 | 0.297 | 0.505 | 0.717 | 0.880 | 0.959 | 0.989 |

With their other two ways of counting (what lies 20% closer or farther still hangs together) the two largest change by at most 0.015.

**Same as theirs:** masses, 60% and 40% rock, 100 K on top of ice and rock, a liquid, no Saturn, 9 hours after the touch, and what hangs together is counted by distance alone: 15 km with their 32 million pieces, 102 km with our 100,000. **Not the same:** the material (they have Tillotson's basalt and water, we our tables), the number of pieces, and that ours of ice are lighter than those of rock.

**Before anything breaks with friction:**

| What | Bound | Close |
|---|---|---|
| What friction holds in cold and warm iron, rock and ice is what the formulas say (the test `friction_holds_what_it_should`; it passed before this was written) | 2% | none |
| The Rhea of ice and rock turns three times with friction: spin; its shear, of what friction holds | 0.5%; 1% | 1%; 3% |
| Kernels for solids that hold nothing, 45°: the two largest against the liquid's | 0.03 | 0.05 |

**Point 9** as in the table above, at 15, 45 and 75 degrees: 0.10, close 0.20. At 15 degrees nearly nothing is left, and at 75 nearly all, so those two are easy. **25 and 35 degrees come on top,** same bound: there it changes most from one angle to the next.

**Point 10,** the same five with friction: told, not judged. **Point 11** (energy 2% of the blow, spin 0.5% of a graze) holds for all runs of both.

**Also told, not judged:** 25 degrees with 400,000 pieces; and 45 degrees with friction and moons as warm as the game makes them today (200 K on the ice, 1000 K on the rock), since ice of 200 K holds only about a third of what it does at 100 K.

### Before anything breaks

| What | Wanted | Is | |
|---|---|---|---|
| What friction holds in iron, rock and ice, cold and warm | 2% | 0.03% at most | holds |
| Rhea turns three times: spin | 0.5% | 0.07% | holds |
| its shear, of what friction holds | 1% (close: 3%) | 3.3% | **missed** |
| Kernels for solids that hold nothing, 45°: the two largest | within 0.03 of the liquid | 0.841 against 0.843 | holds |

Rock had 2.35% in the same test of shear. Ice holds less, so the same small error is a larger share of it; that is a guess, not measured. The spin does not suffer.

### Icy moons as a liquid (point 9)

100,000 pieces, 9 hours after the touch. Share of all mass in the two largest:

| | 15° | 25° (added) | 35° (added) | 45° | 75° |
|---|---|---|---|---|---|
| Teodoro et al. | 0.005 | 0.297 | 0.505 | 0.717 | 0.989 |
| Ours | 0.074 | 0.458 | 0.632 | 0.843 | 0.999 |
| Apart | 0.07, holds | **0.16, close** | **0.13, close** | **0.13, close** | 0.01, holds |

**So the bound of 0.10 is missed where it counts,** always to the same side: too much stays together. Finer pieces do not change that: with 400,000 it is 0.431 at 25 degrees and 0.842 at 45.

**Why: the material.** Looked for afterwards, so not a judged test. The same program was built once more with the material of the paper, Tillotson's basalt and water with the numbers of SWIFT (tillotson.h), nothing else changed ([what was changed](strength-ice-control.patch)):

| | 15° | 25° | 35° | 45° |
|---|---|---|---|---|
| Teodoro et al. | 0.005 | 0.297 | 0.505 | 0.717 |
| Ours with their material | 0.021 | 0.356 | 0.511 | 0.746 |

Now all four are within 0.06. The way we break moons is not at fault; ice and rock from our tables simply lose less than theirs. Their moons are larger too (770 and 563 km in our build, ours 749 and 542), since their water of 100 K is light. We keep our tables: they know ice, melt and steam, which Tillotson's formula does not. Teodoro et al. say the same of theirs, and in a few runs of two Rheas with better tables they too found the ice less scattered; how much the two largest keep there they do not give. So no published number checks our icy moons with our own material.

A first build of this control blew up before the touch: it lacked the cut that SWIFT has for thin water. Those numbers are thrown away.

### With friction (point 10, told)

| The two largest | 15° | 25° | 35° | 45° | 75° |
|---|---|---|---|---|---|
| Liquid | 0.074 | 0.458 | 0.632 | 0.843 | 0.999 |
| With friction | 0.558 | 0.718 | 0.789 | 0.895 | 0.999 |

![Both after 9 hours: ice blue, rock brown](strength-ice.png)

Head-on it matters most: as a liquid nearly nothing is left at 15 degrees, with friction more than half. The rock does it. As a liquid the cores are drawn out into a long thread that falls into many small moons; with friction most of it stays in two. Of all rock the two largest hold 9% as a liquid and 85% with friction at 15 degrees, 61 and 99% at 25. Of the ice it is 33 and 48% at 25 degrees.

As warm as the game makes such moons (200 K on the ice, 1000 K on the rock) 0.888 is left at 45 degrees, against 0.895 at 100 K: hardly a difference there.

**Point 11 holds:** energy at most 0.044% of the blow off, spin at most 0.09% of a graze. With 400,000 pieces energy was not reckoned.

**Not tested:** friction with finer pieces, iron inside moons that break, slow hits of icy moons, and any of it in the game.

**Checks.** cosmos-crash 22 passed, 1 ignored. cosmos-gas 21 passed; `i_the_window_can_pause_and_start_again` failed in the full run, as in stages 1 and 2 (alone: passes). The viewer 569 passed.

---

## Stage 4: in the game

28 December 2026. Written before anything of it was built or run.

**Found first.** The moons of Saturn, Jupiter and Neptune are pictures in the game: they go round on fitted ellipses, pull at nothing, cannot be taken and are not hit. So there is more to do than to switch strength on.

### How

1. **A moon becomes a body when it is needed** (only with `--break-worlds`): when a hand takes it and lets it go, or when something is thrown at it. It begins where it is drawn, as fast as it goes there. From then on the picture of it is gone, and undo brings that back. The other moons stay pictures. All twelve as bodies all the time would cost every run dearly: Mimas goes round in a day.
2. **In a file** they are looks 10 to 21. A run that has one says format 3, so that an older program says it is too old instead of calling the file broken. All other files stay as they are to the last bit.
3. **What they are made of** follows from their mass and size: as much ice on the rock as gives the real radius. Io, Europa and the large ones have iron as published. Those smaller than Triton are 100 K cold all through, as in stage 3; the others as warm as the game made them so far.
4. **Strength** as in the design: for pairs under 0.7 Earths. While the two come to rest it holds nothing.
5. **The planet pulls on the pieces.** Until now only the pull on their middle counted. That is right for our Moon at the Earth. It is wrong at Saturn: Rhea rules only 6,000 km around it, 8 of its radii, and beyond that everything goes round Saturn. So the difference between the planet's pull on a piece and on the middle is added to each piece, for the one body whose tide is strongest, from where the run has it in each picture. It is one line in the kernel that has the pull of the others, and nothing if there is no such planet.
6. **What hangs together** ends where the planet's rule begins, or a cloud around Saturn would be told as a part of Rhea.

### What must hold

| # | What | Bound | Close |
|---|---|---|---|
| 13 | Radius of the twelve moons as pieces see them, against the real one | 1.5% | 3% |
| 14 | A piece alone near a planet, against the way of two bodies, half a round | 1% of its distance from the middle | 3% |
| 15 | A liquid icy moon on a round way about Saturn, three rounds: inside 0.8 of Roche's distance (2.46 radii of the planet times the root of the densities) it is torn; at 1.3 of it 99% stay together | both | none |
| 16 | A moon that has rested only as long as in the game, 5 h alone: how much its radius within which half its mass lies changes | 1% | 2% |
| 17 | Bodies to pieces and back at Saturn, as points 1 to 3 and 8 of [handover.md](handover.md), with the larger moon's radius in place of the Earth's | as there | |
| 18 | A moon that becomes a body: jump at that moment; after a day beside the picture of it | 1 km; 1% of its orbit | 2% of its orbit |
| 19 | Files: without moons the same bytes as before; with them saved, opened, replayed | the last bit | none |

And point 12 from above: 99 of 100 pictures under 16.7 ms at 2560 × 1440, and the crash at most 1.6 times as long as without strength.

**Known not to be right:** a body of two lobes becomes a ball when the day is over (needs a design of its own). The planet's flattening does not pull. What falls into the planet passes through it, with the pull it would have inside of an even ball. Ice still has the look it has now (stage 5).

### What came out

28 and 29 December 2026, RTX 5060 Ti. Tests: `crates/cosmos-crash/tests/moons.rs`, `crates/cosmos-viewer/src/belt_mode/moons_tests.rs`, `satellites.rs` and `belt_run/tests/whole.rs` in cosmos-reference.

| # | Bound | Found | |
|---|---|---|---|
| 12 | 16.7 ms; 1.6 times | **first missed: 21.2 ms**, and 25 minutes for one crash. Now 14.4 ms, longest 23.0; 1.15 times as long as without strength | **holds, after changes** |
| 13 | 1.5% | at most 0.02%, by the way the shares of ice were found | **holds** |
| 14 | 1% | 0.019%. First 1.75%, because the planet stood where it was at the beginning of each step; now it is taken in the middle | **holds** |
| 15 | torn at 0.8; 99% at 1.3 | 48% hang together at 0.8; all at 1.3 | **holds** |
| 16 | 1% | Mimas +0.01, Rhea −0.01, Europa +0.09, Titan −0.30% | **holds** |
| 17 | as handover.md | mass 0.0008%, middle, place and turning 0.0000%, momentum 0.0001% | **holds** |
| 18 | 1 km; 1% | 0.00 km; after a day Mimas 0.98%, all others at most 0.29% | **holds** |
| 19 | the last bit | saved, opened and replayed the same in steps of 1, 7 and 1,000 | **holds** |

**Mimas is just within.** In a run planets are balls, so their moons go a little slower than really, and each is given the speed that keeps it on its way.

**The iron in Io, Europa and Ganymede is a choice,** not a published number as said above: 15, 12 and 10%. The published ranges are wide. The ice that follows is within them, or near.

**Drift.** All pieces together were 7.0 m/s off after 6 hours. By a sum over where the pieces went, Saturn's pull explains 7.5 of it, which is real. Before this was found, the game took all of it off. Now it takes off only the rest, 0.5.

**Throwing.** Moons are hours apart and go round meanwhile, so the help that was made for planets missed 12 of 30 throws. It looked once a day where they are. Now it looks finer, throws right at the moon and, if the hand was too slow, up to six times faster. 40 of 40 hit in the test without a window. With the hand of the test, 4 of 5 did.

### Point 12, what it took

Dione into Rhea, 45 degrees, 3 km/s, 2560 × 1440, no window, nothing else running if not said.

| | Pieces | Ends after | From the pieces to the bodies | 99 of 100 frames under | Longest |
|---|---:|---:|---:|---:|---:|
| First | 100,000 | 24 h | 1,487 s | **21.2 ms** | 23.9 |
| Ground drawn with less work, fewer pieces, half a day | 60,000 | 12 h | 821 s | 38.6, other programs were building | 113.8 |
| With the [look of ice](ice-look.md) | 60,000 | 12 h | 234 s | 19.3, a build beside it | 63.6 |
| **The same again, in quiet** | 60,000 | 12 h | **234 s** | **14.4 ms** | 23.0 |
| The same without strength | 60,000 | 12 h | 204 s | 36.8, not looked into | 74.1 |

**The picture was the cause, not the strength.** It took 14 to 16 ms of a frame, and the pieces got what was left, under 2 ms. Now it takes 2 to 3.

**Fewer pieces and half the time change little:** 741 and 526 km are left with 60,000 after 12 hours, 740 and 524 with 100,000 after 24. Both times 12% is gone. That is one case; steeper hits, where more falls back late, were not compared.

**Not measured:** two moons of rock, and other graphics cards.

### Known not to be right

What is left of a moon forgets how much ice and iron it has, and does not turn. The next hit takes it for a whole moon of its kind. *(Mended on 29 December: [remnants.md](remnants.md).)*
