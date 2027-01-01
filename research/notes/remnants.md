# What is left remembers: matter and turn of a broken world

29 December 2026 · Claude · `claude/remnants`, from 3b65f327 · exploratory (Tier 2), no accuracy claim · behind `--break-worlds`

**Question.** When two worlds have broken, what is left becomes bodies of the run again. Two things are lost there: how much iron, rock and ice each has, and how it turns. The next hit takes a stripped, spinning lump for a whole world at rest. Can both be kept over any number of hits, in the file too, without anything changing for worlds that nobody has broken?

## How

**One new change in the record, *remnant*.** It comes right after the change that gives a body its new mass, or puts it in, at the same tick:

| | |
|---|---|
| Shares of iron and of ice | two numbers; the other part is rock |
| How it turns | the axis times radians in a unit of time, along the axes of the run |
| How its map lies at that tick | a turn of four numbers |

85 bytes for each body. No orbit depends on it, so the run and the hash of its bodies stay as they are.

**In the file** a run that has one says version 4, whatever it began from. That version is not released yet. Files of versions 1 to 3 have none and keep their bytes, as do systems of one's own in which nothing broke. A program from before says that the file is from a newer one.

**What it is made of.** Counted from the pieces (`outcome.rs` knew it and it was dropped). At the next hit the pieces are laid out from these shares and no longer from the look.

**Its radius.** The one that belongs to its look and mass, as today, times how much larger or smaller a world at rest of these shares is than one of the usual shares, both solved from the tables. So a world that has lost nothing has the radius of today.

**How it turns.** The angular momentum of all pieces that it holds, around their own middle, moons and disc too: their mass is counted into the body as well, and will come down. The rate follows from that and from how the matter lies in a world at rest. So the hot, wide body of the last hour turns a little slower than its globe: it would turn faster while it cools and shrinks. That is also what Timpe and others advise: keep the angular momentum, for the rate is not settled yet when one looks.

**Too fast.** No world is laid out that turns with more than 0.6 of the rate at which it would fly apart (`World::FASTEST`, there already). An even liquid ball has no round shape beyond 0.58. What is over that is taken off and told as gone, like dust.

**The next hit.** Each of the two comes to rest while it turns around its own z axis, as `cosmos-crash` can do already. Then it is turned as a whole to where its axis points, and its rate is mended to have exactly the angular momentum that is asked for.

**Worlds that nobody has broken turn too, as pieces.** The Earth's day holds more angular momentum than our Moon brings in a hit at 45 degrees, so without it the sum would be wrong from the first hit on. They turn as the picture shows them turning before it. What they are made of stays.

**The picture.** The pieces carry the map from where they lay at first. At the end the turn is looked for that takes the ground from there to where it is now, by least squares over the outermost pieces. The globe begins with that, and turns on from there. Where it stands is worked out from the time since then, whole turns first, so nothing adds up and it is the same after a replay, going back, and at any speed of time. The shader that paints ground on the pieces knew only turns around z; it gets turns around any axis.

**Undo, looks, copies.** Undo takes the change away with the others. A copy of a remnant is a remnant like it. A world of one's own that is given another look is a whole world of that kind from then on. Another mass keeps the shares and the rate.

**When two meet and no pieces are shown** (one is too small, or somebody jumps ahead): if the one that stays is a remnant, the matter is mixed by mass and it turns on as before.

## What must hold

Written and committed before anything was built or run. "The pair" is both together.

| # | What | Bound |
|---|---|---|
| 1 | Pieces to bodies: iron, rock and ice in all bodies and in what is gone, against the pieces | 1e-9 of the pair |
| 2 | A remnant hit again: iron, rock and ice of its pieces, against what the first hit left it | one piece of each |
| 3 | Radius of the globe against that of the world the next pieces are laid out from; and of a world with the usual shares against today's | 1.5%; 1e-12 |
| 4 | Bodies to pieces: turn of each of the two, against what is asked for; orbit and both turns together | 1% of its own; 0.1% of the sum |
| 5 | Pieces to bodies, at that moment: orbits, turns and what is gone, against all pieces | 0.1% of the sum |
| 6 | The same over the whole chain, bodies before to bodies after, without a planet beside them | 1% of the sum |
| 7 | How fast a remnant turns | at most 0.6 of the rate at which it flies apart; what was taken off is told |
| 8 | Rate of the globe against that of the pieces that hang together in it, when they become a globe | 10% |
| 9 | Where the ground is: globe to pieces at the beginning and until just before the touch; pieces to globe at the end, against the best turn | 1 degree; 1 degree |
| 10 | Pictures: the largest step from one to the next while the pieces give way (`the_look_holds`); no picture stands out at the touch (`nothing_jumps…`) | as before: 3 of 255; none |
| 11 | Files: without a remnant the same bytes in versions 1 to 4; with one saved, opened, replayed; cut or scrambled ones do no harm | the last bit |
| 12 | How a remnant stands after 10,000 turns, by one step and by many, forward and back | the last bit |
| 13 | Without `--break-worlds`: every body, name and face | the same bits |
| 14 | Points 1 to 8 of [handover.md](handover.md) and 13 to 17 of [strength.md](strength.md) | as there |

**Runs:** our Moon into the Earth (45 degrees, speed of a fall, 100,000 pieces, a day). Dione into Rhea (45 degrees, 3 km/s, 60,000 pieces, half a day), beside Saturn and once without it. Then the largest that is left of Rhea is hit by what is left of Dione, or by another Dione if that is too small.

Beside Saturn point 6 is told and not judged: Saturn turns two moons that fly apart, by much, and that is real. Point 5 is judged there too.

**Told, not judged:** how well the ground keeps together under the best turn; how the first hits come out now that the worlds turn, against the numbers in the older notes; how long the new sums take on the window's thread.

## What came out

29 December 2026, RTX 5060 Ti. `cargo test --release -p cosmos-crash --test remnants -- --ignored --nocapture` says every number. The worst of all runs:

| # | Bound | Came out | |
|---|---|---|---|
| 1 | 1e-9 | 2e-12 | **holds** |
| 2 | one piece | 0.92 pieces; from the first hit to the next nothing is lost | **holds** |
| 3 | 1.5%; 1e-12 | moons 0.13%; **the Earth 1.9%**; usual shares: 0 | **a miss** for the Earth |
| 4 | 1%; 0.1% | 0.09%; 0.03% | **holds** |
| 5 | 0.1% | 4e-11 | **holds** |
| 6 | 1% | moons 0.33% and 0.10%; **the Earth 1.4 and 2.2%**, in a second run 1.7 and 0.8% | **a miss** for the Earth |
| 7 | 0.6 | 0.31 at most (0.36 with 20,000 pieces); nothing had to be taken off | **holds**, but the cap was never needed in a hit |
| 8 | 10% | 1.5 to 6.6%, **but 22% for Rhea after the first hit without Saturn** (24% with 20,000 pieces) | **a miss** in one of ten |
| 9 | 1 degree; 1 degree | 0.81; 0.02 | **holds**, the second by how it is built |
| 10 | 3 of 255; none | **the map on the pieces was wrong at first, see below**; then 1.98 of 255, and no picture stands out | **a miss, then mended** |
| 11 | the last bit | the same | **holds** |
| 12 | the last bit | the same | **holds** |
| 13 | the same bits | the faces are, in a test; runs and files by the tests from before, which all pass. Two whole runs, before and after, were not laid side by side | **holds**, as far as looked at |
| 14 | as there | handover.md 1 to 8 and the tests of strength.md pass | **holds** |

**3.** An Earth of the tables is 1.8% larger than the real one, at rest and whole. The globe keeps the real size. That was so before; nobody had held the two against each other.

**6.** It is lost while the pieces run, not where they begin or end (4 and 5 hold): 0.2% until the touch, 0.6% six hours after it, 1.7% after a day. The pull of far pieces is worked out in groups and is not quite the same both ways, as [moon-crash.md](moon-crash.md) found. Finer groups lose less and take longer. Two runs of the same hit differ by as much as the miss.

**8.** 2% of what counts as Rhea circles it, and has 20% of the turn. The globe gets all of it, as said above, and so turns in 31.6 hours where its pieces take 37.9. Beside Saturn the two are 4% apart.

**10, after the miss.** `the_look_holds` also asks how well the map on the pieces fits the globe before the touch: over 0.9. It was 0.95 before this work and 0.82 with it. The map was some 2% too small: the ground was marked anew after the worlds had come to rest, when the pieces lie closer. Now only the direction is taken anew, and the depth stays as laid out: 0.98.

**What is left, first hit and second:**

| | Mass | Radius (of its kind) | Iron | Ice | Turns once in |
|---|---|---|---|---|---|
| Earth, hit by our Moon | 99.9% of all | 6,387 km (6,382) | 31.7% (was 32) | | 17.4 h |
| and once more | 99.9% | 6,409 km (6,399) | 31.3% | | 12.9 h |
| Rhea, hit by Dione beside Saturn | 62% | 732 km (740) | | 63% (was 66) | 41 h |
| Dione | 27% | 504 km (526) | | 38% (was 49) | 13.6 h |
| Rhea, hit by what was left of Dione | 52% of those two | 635 km (671) | | 50% | 15.6 h |
| Dione | 24% | 438 km (491) | | 24% | 7.5 h |

So after two hits Dione is half as icy as it was, and 11% smaller than the run would have made it.

**Told, not judged.** *The ground* does not stay in one piece: under the best turn it lies 19 degrees from where it was in the mean on the Earth, 31 to 48 on the moons. The map of the globe is a place to begin, not the old land. *The first hits* come out nearly as before: Earth and Moon at 45 degrees are one body of 99.90% (99.86 then); Dione and Rhea 732 and 504 km with 11% gone (741, 526 and 12% then, and the radii were those of whole moons). When our Moon grazes and flies on (60 degrees, 1.5), it keeps 29% of itself and not 40: some 400 pieces, one run each, so this may be chance. *Time:* what is new takes 0.2 to 0.35 s beside the pictures and 0.02 ms on the window's thread. A day after the hit in the game: longest picture 35 ms, the handover 8.4 ms.

## What others found

| | What it says here | Read |
|---|---|---|
| [Timpe and others 2020](https://arxiv.org/abs/2001.09542) | 10,700 crashes of turning worlds with cores. Rates of what is left have not settled when the runs end; angular momentum has, so an orbit code should keep that. Share of iron: iron pieces over all pieces. Greatest rate of an even body: ω² = 0.449 πGρ | in part, by way of a summary of the full text |
| [Kokubo and Genda 2010](https://arxiv.org/abs/1003.4384) | Planets that grow by such hits turn about 30% slower than if all merged, and then nearly as fast as they can bear | abstract |
| [Ševeček and others 2019](https://arxiv.org/abs/1908.03248) | Asteroids that turn lose up to five times as much. What is left keeps about half of what a hit brings, less in hard ones. Their code turns pieces into balls keeping mass, volume, momentum and angular momentum, and does not join two if the result would turn too fast | sections 2 and 4 |
| [Ruiz-Bonilla and others 2020](https://arxiv.org/abs/2007.02965) | How Theia turned decides whether a moon is left: from −½ to +½ of the Earth-Moon system's angular momentum | summary of the text |
| [Carter and others 2020](https://arxiv.org/abs/1912.04936) | Most of their giant hits leave a body so hot and fast that it does not turn as one (a "synestia"). The usual hit that made our Moon does not | section 3 |
| [Reinhardt and others 2022](https://arxiv.org/abs/2204.04925) | Mass and iron of the largest that is left, head-on: a line, then a power law | abstract and parts |
| [Dou and others 2024](https://arxiv.org/abs/2403.03831) | Slanted hits strip much less rock from the iron than head-on ones | summary of the text |
| [Ferich and others 2024](https://arxiv.org/abs/2406.08588) | The same idea for an orbit code: every body keeps its share of core, and a merger mixes by mass. Only cores and mantles, and no turn | section 2 |

None of them gives numbers for what is left of moons of ice and rock, so ours have nothing to be held against.

## Known not to be right

- **It turns evenly.** One that is not round would tumble. All are balls here ([lobes-as-bodies.md](lobes-as-bodies.md)).
- **Hot ones do not turn as one.** After the hardest hits the outer part goes round slower. The globe is one ball.
- **Its planet does not brake it.** A real moon would show one side again after some time.
- **Small hits without pieces do not change how it turns.** The record does not say how they met.
- **A disc that is held is counted into the body,** as before, now with its angular momentum.
- **A tick is 23 minutes.** A remnant that is put in by hand begins at the tick before the picture and has turned on a little by then. One that comes out of a hit is told with its true time.
- **The look stays.** A core of rock that was Rhea still looks like Rhea under fresh ice.
