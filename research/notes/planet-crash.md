# Any two worlds collide

24 December 2026 · Claude · `claude/planet-crash`, from 351187f (gas-true) with d4a28ba (true-rock) · exploratory (Tier 2), no accuracy claim

**Question.** Can any two worlds, at any angle, speed and size, collide live as they really would? The [Moon crash](moon-crash.md) showed three set cases with Tillotson's rock. Now with the [rock, iron and ice that melt and boil](true-rock.md), and held against what others have published for the whole map of angles and speeds.

## What must hold

Written and committed before the runs that are judged. **Seen until then:** two worlds at rest for 1.5 units of time, to see that the new rock is built in without a slip. The four classic starts were running, none was looked at. Of the cases in 2 to 6 none had been run.

**1. The new rock in the pieces.** As points 1 to 4 of the Moon crash, unchanged: worlds alone at rest (energy 1% of their heat, half radius 0.5%, density 2%, at the core's edge 3%); two blocks at 2 × 4 and 2 × 8 km/s, now of iron, rock and ice against the exact solution `cosmos_rock::shock::Hit` (3%); the classic blow from four starts with 100,000 pieces against the same six published numbers. No knob is turned if the disc comes out worse.

The cases below have 100,000 pieces in all, 30% iron if nothing else is said, no turn before the blow, and are looked at 24 hours after the touch (2: 28 hours, the 10⁵ seconds of the paper). A body is what hangs together by its weight, as in the papers. Speeds are in units of the speed of a fall together from far away. In each run energy is kept to 2% of the blow and angular momentum to 0.5%.

**2. Together or not:** Genda, Kokubo and Ida 2012, equation 16, gives the speed at which grazing worlds stop staying together. A tenth below it they must hold each other, a tenth above it part. Their own cold and hot, coarse and fine runs differ by some hundredths; ours has another rock and their runs a fifth of our pieces, so a tenth is fair.

| Masses (Earths) | Angle | They part at | Ours at |
|---|---|---|---|
| 0.5 + 0.5 | 30° | 1.41 | 0.9 and 1.1 times that |
| 0.5 + 0.5 | 45° | 1.17 | 0.9 and 1.1 |
| 0.5 + 0.5 | 60° | 1.09 | 0.92 (not below a free fall) and 1.1 |
| 0.8 + 0.2 | 30° | 1.55 | 0.9 and 1.1 |

Pass: 8 of 8. Close: 7.

**3. How much is left:** Leinhardt and Stewart 2012, equations 5, 15, 23, 28 and 44, with their numbers for planets (c* = 1.9, µ = 0.36). q is the energy of the blow over that with which half of the mass gets away. The largest body must have the share of the mass that they say, to 0.10 of all mass (they find about 10% of scatter for steep blows). Close: 0.20. For q = 2.5: within a factor of 2, close 3.

| Masses | Angle | q | Largest, by the rule |
|---|---|---|---|
| 1 + 1 | 0° | 0.5, 1.0, 2.5 | 0.75, 0.50, 0.061 |
| 5 + 2.5, 33% iron | 0° | 0.5, 1.0, 1.5 | 0.75, 0.50, 0.25 |
| 1 + 0.25 | 30° | 0.7 | 0.65 |
| 0.107 + 0.107 (two of Mars) | 0° | 1.0 | 0.50 |

**4. Mantle stripped off:** in the three blows of super-Earths, the share of iron in the largest body after Marcus et al. 2009, equation 3: 0.33 + 0.25 q^1.65. In two blows of worlds that are half ice and half rock (1 + 0.5, head-on, q = 0.6 and 1.0) the share that is not ice after Marcus et al. 2010, equation 3: 0.5 + 0.25 q^1.2. For q the mass that is really left in our run is put in (q = 2 − 2 × share), so that a miss in 3 does not count twice. Pass: 0.10 off, close 0.15 (they say of their simple rules that these hold to 10 and 15%). Their ice lies on serpentine, ours on mantle rock.

**5. Hit and run:** Leinhardt and Stewart 2012, 4.2 and 5: past the critical angle and speed the larger world stays as it was, and a small one is badly hurt if it has at most a tenth of its mass. 1 + 0.5 at 50° and 1.5: two bodies, the larger within 10% of its mass. 1 + 0.1 at 60° and 1.5: the larger within 5%, the smaller one loses at least a tenth of its mass or is gone.

**6. A plain merger:** 1 + 0.1 head-on at 1.0 (their perfect merging): at least 95% of the mass in one body.

**7. Live** on the RTX 5060 Ti at 2560 × 1440, from before the touch to a day after: 99 of 100 frames under 16.7 ms with at least 100,000 pieces, for the classic blow, a merger, a hit and run and a world blown apart.

A miss is said as a miss. Bounds are not moved afterwards.

---

## What came out

| Point | Held? | Ours |
|---|---|---|
| 1. New rock | **mostly:** worlds at rest hold; behind the shocks all holds, their place misses; five of six in the classic blow | table below |
| 2. Together or not | **yes, 8 of 8** | all four below the line hold each other, all four above it part |
| 3. How much is left | **in part:** 1 of 8 holds, 6 are close, 1 misses | table below |
| 4. Mantle stripped off | **yes, 5 of 5** | table below |
| 5. Hit and run | **1 of 2** | 1 + 0.5: two bodies, the larger has 101% of its mass. 1 + 0.1: the larger has 100.5%, but the smaller one loses 9.4% of its mass and not a tenth: a miss by a hair |
| 6. A plain merger | **yes** | 99.9% in one body |
| 7. Live | **2 of 4** at the first try | classic blow and world blown apart hold, hit and run and merger miss; table below |

**In short.** The new rock makes the Moon's crash better, not worse: the disc is no longer too heavy. Whether two worlds stay together comes out as Genda and others found, at every angle that was tried. In blows straight on our worlds are tougher than the rule of Leinhardt and Stewart says: an eighth to a fifth of all mass more stays together, until at the highest energy nothing is left at all.

### 1. The new rock

Alone at rest: energy to 0.001% of the heat, half radius to 0.05%, density within 0.8%, at the very top −2.1%, at the core's edge −0.2% (the bounds: 1, 0.5, 2 and 3%; the outermost two sixteenths may be 5% off, as in the Moon crash). Two blocks against the exact solution, 1.3 million pieces:

| | Pressure | Density | Pressure | Heat | Speed of the shock | Its place |
|---|---|---|---|---|---|---|
| Iron, 2 × 4 km/s | 322 GPa | −0.4% | −1.1% | −0.0% | −0.0% | +2.7% |
| Iron, 2 × 8 km/s | 975 GPa | −0.3% | −0.7% | +0.1% | +0.5% | **+4.4%** |
| Rock, 2 × 4 km/s | 141 GPa | −0.3% | −1.2% | −0.2% | −0.4% | +1.6% |
| Rock, 2 × 8 km/s | 425 GPa | −0.4% | −1.0% | +0.1% | −0.7% | **+3.5%** |
| Ice, 2 × 4 km/s | 28 GPa | −0.5% | −1.4% | +0.4% | −0.6% | +2.6% |
| Ice, 2 × 8 km/s | 95 GPa | −1.1% | −2.7% | −0.1% | +1.6% | **+5.2%** |

The state behind the shock holds everywhere. The shock's **place misses** in the three faster ones, as it did with Tillotson: it begins too far ahead, by about one distance between two pieces, and then keeps that lead.

The blow that may have made the Moon, 100,000 pieces, 24 hours, from four starts:

| | Agreement is | New rock, mean of four | The four | Tillotson before |
|---|---|---|---|---|
| Mass of the disc, in Moons | 0.9 to 2.0 | **1.30** | 1.41, 1.29, 1.25, 1.23 | 2.16, a miss |
| Share of iron in it | below 10% | 5.9% | 5.9, 6.3, 6.2, 5.3 | 1.4% |
| From the smaller world | 60 to 92% | **59.4%, a miss by half a point** | 59.7, 59.9, 59.3, 58.9 | 62% |
| Gone for good, in Moons | 0.2 to 1.1 | 0.36 | 0.30, 0.38, 0.34, 0.41 | 0.19, a miss |
| Angular momentum of what stays | 1.05 to 1.25 | 1.17 | 1.19, 1.17, 1.18, 1.16 | 1.22 |
| Length of the day | 4 to 5.5 hours | 4.7 | 4.7, 4.7, 4.6, 4.7 | 5.4 |
| Energy, share of the blow | 2% | | +0.07, +0.09, +0.08, +0.00% | to 0.3% |
| Angular momentum kept | 0.5% | | +0.02, +0.03, +0.05, −0.01% | to 0.4% |

Five of six hold, before it was four. A fifth start, by the test `the_classic_crash`, has 1.24 Moons and 58.6% from the smaller world: that test fails at its last line for this miss, and its bound stays. The disc still shrinks at the end, by a fifth between hours 12 and 24. The two sets differ in more than the rock: the new worlds are built anew, with a warmer core, and friction and gravity are as before.

### 2. Together or not

| Masses | Angle | Below the line | Above it |
|---|---|---|---|
| 0.5 + 0.5 | 30° | one body with 98.9% | two bodies, 49% each |
| 0.5 + 0.5 | 45° | one with 99.8% | two, 50% each |
| 0.5 + 0.5 | 60° | one with 98.4% | two, 50% each |
| 0.8 + 0.2 | 30° | one with 95.1% | two, 83 and 9%; the smaller one lost half of its mantle |

Angular momentum is kept to 0.41%, energy to 0.08% of the blow.

### 3 and 4. How much is left, and of what

| Masses | Angle | q | Largest by the rule | Ours | Off | Iron or dry by the rule | Ours |
|---|---|---|---|---|---|---|---|
| 1 + 1 | 0° | 0.5 | 0.75 | 0.948 | +0.20, close | | |
| 1 + 1 | 0° | 1.0 | 0.50 | 0.677 | +0.18, close | | |
| 1 + 1 | 0° | 2.5 | 0.061 | 0.000 | **a miss** | | |
| 5 + 2.5 | 0° | 0.5 | 0.75 | 0.941 | +0.19, close | 0.337 iron | 0.351 |
| 5 + 2.5 | 0° | 1.0 | 0.50 | 0.693 | +0.19, close | 0.442 | 0.440 |
| 5 + 2.5 | 0° | 1.5 | 0.25 | 0.407 | +0.16, close | 0.662 | 0.604 |
| 1 + 0.25 | 30° | 0.7 | 0.65 | 0.720 | +0.07, holds | | |
| 0.107 + 0.107 | 0° | 1.0 | 0.50 | 0.628 | +0.13, close | | |
| 1 + 0.5, half ice | 0° | 0.6 | (0.70) | 0.802 | not judged | 0.582 not ice | 0.602 |
| 1 + 0.5, half ice | 0° | 1.0 | (0.50) | 0.605 | not judged | 0.689 | 0.705 |

The rule for iron and ice is taken at the mass that is really left, as said above. Energy is kept to 0.8% of the blow or better in all of them. In blows straight on there is no angular momentum to compare with, so its bound of 0.5% says nothing there; in the slanted ones it is kept to 0.41%, **but for 1 + 0.25 at 30°, which is 0.76% off: a miss.**

**Why so tough?** Not settled. Looked at afterwards, all with 1 + 1 straight on at q = 1.0, where the rule says 0.50:

| | Largest |
|---|---|
| as judged, 100,000 pieces | 0.677 |
| 30,000 pieces | 0.697 |
| 300,000 pieces (at hour 18; energy not summed) | 0.675 |
| Tillotson's rock | 0.691 |
| friction that fades where nothing is squeezed | 0.682 |

So it is neither the number of pieces nor the new rock nor this part of the friction. Published rules disagree about it themselves: by the older formula for planets of Marcus and others (2009) the three blows of super-Earths would leave 0.91, 0.81 and 0.72; ours, 0.94, 0.69 and 0.41, begin near that one and end nearer to the other. What was not checked: how the authors count what is left, and their own runs one by one in place of the rule drawn through them.

### 7. Live

RTX 5060 Ti, 2560 × 1440, a frame counted until the card is done with it. 99 of 100 frames are below:

| | Pieces | Waited, first try | Card alone | Late frames |
|---|---|---|---|---|
| Classic blow, a day | 100,000 | 16.2 ms, holds | 14.3 ms | 115 of 17,641 |
| Hit and run, a day | 100,000 | **17.8 ms, a miss** | 14.4 ms | 312 of 13,621 |
| Merger, to hour 13 | 100,000 | **23.5 ms, a miss** | 14.6 ms | 766 of 11,473 |
| Blown apart, to hour 13 | 100,000 | 15.3 ms, holds | 13.2 ms | 14 of 5,852 |
| Classic blow, to hour 9 | 200,000 | **35.5 ms, a miss** | 14.9 ms | 3,158 of 16,240 |

The card keeps its share everywhere; what is late is the way from the program to the card and back. Other programs were at work on the PC, and during the merger and the large one also a film was being cut by me, so these two say little about the program. **Not measured:** since then each frame plans 11.5 ms of work in place of 13, and a round of the gas ends within twelve pictures. The program that is handed in has both; whether hit and run and merger now hold is open, for the card was not free again. The first crash takes 5 minutes for its day, the hit and run 4. Worlds are there after 1 to 2 seconds and at rest after 4 to 6 (200,000 pieces: 12), while one aims. The picture itself takes 1 to 4 ms, up to 6 in the cloud of a world blown apart.

## What is real, made up, and missing

**Real:** pressure, heat, melting and boiling of rock, iron and ice by the tables; every piece attracts every other one; sizes, masses, speeds and times; what glows does so by its own heat, by one rule for all of it.

**Made up:** the grain of the ground, the dark crust with its brighter cracks, the wisps in dust and vapour. A loose piece is a lump hundreds of kilometres wide and is drawn as spray and dust. Heat is shown 2.8 times cooler than it is, or all would be white.

**Missing:** gas giants and air (the tables hold no hydrogen); strength of rock, which matters for bodies much smaller than the Moon; light that carries heat away, so all glows for too long (only loose drops are made to cool); water apart from ice. Below 2 km/s the tables for rock are worse than Tillotson's formula; the window says so when such a blow is aimed.
