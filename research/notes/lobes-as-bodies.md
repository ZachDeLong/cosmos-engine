# Two lobes that stay two lobes: the shape of what is left after a hit

28 December 2026 · Claude · `claude/v0.5`, from b755e35e · exploratory (Tier 2), no accuracy claim · **design only: nothing is built, no moon was broken for it**

**Question.** After a slow hit two moons with friction can stay together as a body of two lobes ([strength.md](strength.md#two-lobes-point-8)). A day later the game makes a round body of it. How could the shape be kept, for which bodies does it matter, and is it worth it in 0.5?

**Answer. Not in 0.5.** It can be done well, with some 1 kB in the file for each such body and with the drawing that Arrokoth has already. But three other things have to be right first, and what shapes the game's own moons end up with has never been measured. So for 0.5: measure that, say in the game that the shape is not kept, and build it after that if the numbers ask for it.

## What is known

**Friction alone can hold two lobes, at any size.** Two equal balls that touch need no glue if their friction is over 17.1°, however large they are ([Meyer and Scheeres 2024](https://arxiv.org/abs/2402.07760)). Weight and friction grow together. What ends it is pressure, heat and time:

| | |
|---|---|
| **Our cold ice** | holds 8.3 MPa + 0.20 P. That falls under 17° at some 75 MPa: 300 km deep in Rhea. Reckoned, not run |
| **Our rock** | only beyond 9 GPa, so never in a moon |
| **Creep** | not in our runs. Over long times warm ice and rock do flow |

**What nature has:**

| Mean radius | Shape | |
|---|---|---|
| under 160 km | not round. Hyperion, 135 km: shortest over longest 0.57 | [Russell 2025](https://arxiv.org/abs/2504.07161) |
| 160 to 450 km | nearly round. Mimas (198 km) 0.92, Vesta (262 km) 0.78; Proteus (210 km) has [flat sides and up to 20 km of relief](https://en.wikipedia.org/wiki/Proteus_(moon)) | the same |
| over 450 km | round, all of them | the same |

An older rule says 200 km for ice and 300 for rock ([Lineweaver and Norman 2010](https://arxiv.org/abs/1004.1091)). The largest with two lobes that I found is Hektor: a ball of its volume has a radius of 92 km ([Descamps 2015](https://arxiv.org/abs/1410.7962)) or 128 km ([Marchis and others 2014](https://arxiv.org/abs/1402.7336)). Kleopatra has 61, Arrokoth far less ([Cannon and others 2026](https://arxiv.org/abs/2610.29805)).

**What a hit leaves,** v being the speed over the escape speed of the two:

- Two equal rocks of 50 km: under 1.6 v two lobes or a ball, above that flat, long or half balls ([Sugiura and others 2018](https://arxiv.org/abs/1804.11039)).
- Small moons near Saturn: two lobes only under 0.75 v, and tides pull those apart again. Moons as large as Iapetus, nearly head-on at 1.2 to 1.5 v: one flattened body ([Leleu and others 2018](https://arxiv.org/abs/1805.08682)).
- Two of 123.5 km at 100 m/s: two lobes, turning once in 5 hours after a hit at 45° ([Meier and others 2026](https://arxiv.org/abs/2603.19764), 3.3 and 3.4). That is where our test comes from.

## Does it come up in the game?

**Our test case does not.** There are no two rocks of 115 km. The smallest pair is Mimas and Enceladus: together a ball of 288 km, more than twice Hektor. Then come Tethys and Dione (689 km) and Dione and Rhea (854 km), where nature has only round ones.

**Thrown: hardly.** Between two of the six middle moons of Saturn the slowest way over from orbit to orbit ends at 1.6 (Dione and Rhea) to 4.5 times the escape speed.

**Put down: easily.** A moon let go on the dot of another one is set down three touching distances away, with the other one's speed. Reckoned as points beside the planet, 24 directions, 3 days:

| Put at | Touch | At |
|---|---|---|
| Tethys, Dione, Rhea, Iapetus | 22 to 24 of 24 | 0.75 to 0.87 v |
| Enceladus | 12 to 21 | 0.74 to 0.92 v |
| Mimas | 8 to 10; the others drift off | 0.77 to 0.99 v |

So one gesture leads into the range where lobes are possible. Whether they last at these sizes nobody has run, neither we nor any paper I found.

**Pieces of fast hits** need not be round either. What shape they have in our runs of stage 3 was not measured.

## What has to be right first

1. **Cold hits must not glow.** By the code every world that broke is hidden by clouds of rock at 2,300 K and gets a dark crust later. For Mimas put at Enceladus that is 5 days of glow, for Dione and Rhea 104. In truth such a hit brings 4 and 37 kJ per kg, enough to warm it by some 5 and 50 K. And a burnt world is drawn as a plain ball by another shader, so no shape would be seen at all. This is a fault today, shape or not. It belongs to stage 5.
2. **What is left has no turn.** Neither the run nor the file knows one. *(Mended on 29 December, as is 3: [remnants.md](remnants.md).)*
3. **What is left forgets what it is made of.** `recipe` goes by the look. The rocky rest of Rhea has all the ice of Rhea again when it is hit once more. The count knows the true shares and drops them.

## Designs

The first three are drawn as globes are, or could be. Errors are of a ball's radius of the same volume, the worst of three made-up shapes (like stage 2; two that just touch; Mimas on Enceladus with a neck half as wide).

| | A. Waves over three axes | B. Two or three eggs that run together | C. A small mesh |
|---|---|---|---|
| What is kept | how far the ground is from the middle, as 289 waves (degree 16) | middle and axes of each, and how wide they melt together | 642 corners and the triangles between them |
| In the file | 0.6 kB | under 0.1 kB | some 12 kB |
| How true | 0.3% on average, 99 of 100 within 0.9% | exact for clean lobes; wrong for flat, bitten and torn ones | not tried; the only one that can show ground that hangs over |
| Fitting it to pieces | plain sums, never fails | a search that can fail | must be closed and smoothed |
| Light and shadow | the shader of Arrokoth and Pallas: one lobe shades the other | the same shader, by way of A | a new way of drawing, with shadows, craters, planet light and ring light of its own |
| New hit | known inside and outside | the same | the same, slower |
| Work | middle | middle | large |

**A plain height map** is the same idea as A in cells. At 24 × 24 a side it needs 6.9 kB and is worse at the neck (99 of 100 within 2.4%). The program has waves already ([`harmonics.rs`](../../crates/cosmos-viewer/src/harmonics.rs), for Pallas and seven others), so A costs less there too.

**Keeping the pieces** would be exact: 0.6 MB or more for each body. No.

## If it is built: A

**Shape.** Seen from the place where the lobes meet, as the small worlds have it, or else from the middle of mass. In the three shapes tried both see all of the ground; where one lobe was half as wide as the other, a fourth try, seen from the middle of mass 0.4% too much was filled in at the neck. Three axes first, waves over them. A piece is 3.5% of the radius wide, so finer than degree 16 there is nothing to keep. Craters and roughness are made up on top, as on all small worlds, and the card says so.

**In the file.** One new deed, *shape*, right after the mass or the body it belongs to: waves, three axes, where the middle of mass is, how it is turned and how fast, shares of iron and ice, and for 16 × 16 cells on each of six sides which world the ground came from and whether it is ice or rock (2 bits each). About 1 kB.

- A file with one says version 4. Older programs, 0.5 too, then say it is from a newer one, as with version 3. All other files stay as they are to the last bit.
- At most 256 shapes in a file: 0.3 MB.
- A replay reads the shape and never works it out again, so it cannot differ from card to card. Undo takes it away with the other deeds.
- The hash of the bodies stays without it, for no orbit depends on it.

**Turning.** About its shortest axis, as fast as the pieces' spin asks for. How it stands is worked out from the time since the deed: whole turns first, then the angle, as [`turning.rs`](../../crates/cosmos-reference/src/turning.rs) does for planets. Nothing adds up, so it is the same after a replay, going back and at any speed of time. It moves nothing in the run.

**Radius and touching.** The radius is that of a ball of the same volume, taken from the shape. (Today a merged moon follows a rule for planets: two equal ones come out 6% too small.) The run goes on touching and pulling as balls and points. Mimas on Enceladus reaches 1.6 radii at its far end, so some grazes are missed and some are called too early. A hit that is called too early does no harm: the pieces decide, and may fly on.

**Hit again.** Too small to break it (under 0.2% of the mass): the shape stays. Otherwise the pieces have to begin with the real shape, or it would snap into a ball just when all look at it. The shape is filled with pieces by depth, ice outside, then rock, then iron, so each lobe gets a core of its own. It has to come to rest **with** friction; today it holds nothing while it rests, and lobes would flow. This is the uncertain part. Until it works, a shaped body that is hit is a ball again, and the game says so.

**Drawing.** The shader stays. New is that a body of the run can have a map of its own: today there is one for each look, so all parts of Rhea share it. Its heights, slopes and colours are made beside the picture in about a second, as for Pallas. Some 15 MB on the card for each; four at a time, the others wait. The colour comes from the world each cell came from, with made-up ground. The old map would lie wrong on it.

## What must hold

To be fixed with Zach's yes before anything is built.

| # | What | Bound | Why that |
|---|---|---|---|
| 1 | Ground of the shape against the outermost pieces | 1.5% of the radius on average, 99 of 100 within 4% | a piece is 3.5% wide |
| 2 | Its volume against the pieces'; its middle of mass at the body's place | 1%; 1% of the radius | 1% cannot be seen |
| 3 | Its spin against that of the pieces | 2% | the pieces keep it to 0.5% |
| 4 | How it stands after 10,000 turns, by one step and by many, forward and back | the last bit | |
| 5 | Files: without shapes the same bytes; with one saved, opened, replayed; an older program says "newer" | the last bit | |
| 6 | Pieces to globe: the edge moves; the mean brightness changes | 2% of the radius for 95 of 100 places; 10% | beyond that one sees a jump |
| 7 | A shaped moon fills the picture, 2560 × 1440, RTX 5060 Ti | 3 ms | limit of the small worlds; Arrokoth takes 2.6 |
| 8 | While its map is made | no frame over 16.7 ms because of it | |
| 9 | Filled with pieces and at rest: shortest over longest axis | within 0.03 of what it was | in stage 2, 0.66 had to be told from 0.7 |

## Costs

| | Effort | Risk |
|---|---|---|
| Measuring what the game's moons do (step 1) | small; reckoned from stage 2 a quarter to half an hour of the card for each run | none |
| Cold hits do not glow | small to middle | must not change the Moon at the Earth |
| Turn and shares of matter in the file | small | a new version of the format |
| Shape, file, drawing | middle | maps for single bodies touch what all planets are drawn with |
| Hit again with its shape | middle to large | small moons that rest with friction may not lie still |

A player waits as long as such a run takes before there is anything to keep. That speaks against hurry too.

## Known not to be right, even then

- **No creep.** Bodies over 450 km keep lobes here that nature would have flattened.
- **It turns evenly.** A real one tumbles at first, for some 10 to 200 years at this size and spin by the usual rule ([Pravec and others 2002](https://www.asu.cas.cz/~asteroid/pravecetal2002ast3.pdf), rule taken from a summary), perhaps far shorter.
- **Its planet does not turn it.** Close to Saturn a long body would be swung about, as [Hyperion](https://arxiv.org/abs/2410.19518) is.
- It pulls like a point, and a small hit does not change its spin.
- Waves cannot show overhanging ground or a hole. A sharp crease becomes a round one, some 10° wide.
- Ground, craters and the exact colours are made up.

## Steps

**For 0.5:**

1. **Measure.** Mimas at Enceladus, Tethys at Dione and Dione at Rhea, each at 0.82 v, head-on and at 45°, with friction, cold, 24 hours after the touch: shortest over longest axis as in point 8 of strength.md; [`tally.rs`](../../crates/cosmos-crash/src/tally.rs) works it out already. Also the largest two of stage 3's runs at 15, 45 and 75°. **If at least three of the six slow ones are under 0.8, steps 3 to 6 are worth building.** 0.8, because Vesta with 0.78 is seen to be no ball and Mimas with 0.92 passes for one.
2. **Cold hits do not glow** (with stage 5). And when what is left is under 0.8, the game says: "It is not round. Its real shape is not kept yet."

**After 0.5, if step 1 says so:**

3. Turn, and shares of iron and ice, in the file (version 4). Useful for every body that is left, round or not.
4. The shape: from the pieces, into the file, tests 1 to 5.
5. Maps for single bodies and the change from pieces to globe: 6 to 8, with a sheet beside Arrokoth and Hyperion.
6. Hit again with its shape: 9. Alone, and dropped if it does not come to rest.

**Stop** if fewer than three are under 0.8: then the ball is right enough, and the sentence stays.

## How the numbers here were made

By hand and with three small scripts on the processor that were not kept. Waves and cells: fitted to 12,000 directions, tried at 20,000 others. Put-down moons: planet and two points in one plane, circular orbit, no flattening of the planet. Papers were read as far as cited; Proteus, Hyperion's tumbling and Marchis and others only in summaries or in other papers. Nothing ran on the graphics card and nothing was compiled. What the code does was read, not seen.

**One line in strength.md is not so:** it says that a moon of two lobes stays in pieces for as long as one watches. In the game the pieces give way to the globe a day after the touch, within 0.8 seconds.
