# Rings that explode when a moon goes in

Design draft · 22 December 2026 · Claude · **for Zach to approve or change** · no engine code changed

**In short.** Make the moon solid: ring particles that meet its disc splash off it. The big ring's kernel already finds how close each particle comes to each moon within a step, so this is cheap, even at 50M. In a scratch trial, one throw knocked out 1% of the ring: 10,000 particles of 1M, so about 500,000 of 50M ([picture](images/solid-moon-trial.png)).

> **Section 2 is built** on the branch `claude/solid-moon`, for Zach to try. [What came out](../research/notes/solid-moons.md): it does what this draft says, with two corrections. The splash was too faint, so splashed particles are drawn ten times brighter. And drawing works out the coming step itself, so that slow motion shows each particle meet the moon. The rest of this draft is not built.

## 1. What would really happen

Speeds assume the middle of our ring is 100,000 km from Saturn, where orbits run at 19.5 km/s.

| The moon… | Hit speed (my trial) | What happens | "Explode"? |
|---|---|---|---|
| **drifts in the ring's plane** | 0.5 km/s for our very heavy moon, about 1 m/s for a real small one | Ice shatters above [about 10 m/s](https://arxiv.org/abs/1709.08768). Small moons only [open a gap and raise waves](https://www.jpl.nasa.gov/images/pia10529-making-waves/) | No, it ploughs |
| **is thrown in sideways** (today's throw) | 4 km/s | Each particle hits with 2 to 3 times the energy that turns ice to vapour. A lane is swept clean | Yes, along the lane |
| **drops through steeply** | 27 km/s | Over 100 times that energy, but only one hole, 0.15% of the ring | Yes, briefly |

- **Spray.** Every 1 km/s upwards lifts debris about 5,000 km. It falls back through the ring half an orbit later.
- **The hole** stretches by 9 times its width per orbit, because inner particles are faster. Cassini saw [round impact clouds become streaks](https://www.jpl.nasa.gov/news/nasa-probe-observes-meteors-colliding-with-saturns-rings/).
- **Break-up and clumping.** Tides pull a loose ice moon apart inside about 134,000 km. My loose ball of 1,500 particles came apart at 122,000 km and held at 159,000. The rings may be [ice stripped from a large moon this way](https://www.swri.org/press-release/collision-forms-saturn-rings). Further out, debris [clumps into a new moon](https://arxiv.org/abs/1709.08768).
- **Tilt and ripples.** Debris from a comet probably [tilted Saturn's inner rings in 1983](https://www.news.cornell.edu/stories/2011/04/researchers-trace-ripples-saturn-jupiter-rings), and the tilt wound up into ripples. Ours would not: our planet is perfectly round.
- **Only for show:** fire colours, a long glow, and a shock ring running through the ring. Gas thins out at once in space, and damage stays where the moon and debris go.

## 2. First version: a solid moon, 1M to 50M

**How.** In a copy of the several-moons kernel (`moons.rs`), a particle whose path meets a moon's drawn disc leaves from that point, scattered around the surface's normal, with 20 to 60% of its hit speed (my guess). The scatter comes from the particle's number and the step, so it repeats. One extra word per particle stores the tilt of its new orbit, so the splash rises out of the plane.

**Is one step short enough?** Yes, with a swept test, and `closest2` already is one. A thrown moon and a particle move about 2 disc radii against each other per step. Swept, the trial hit 2,088 of 200,000 particles, against 2,089 with steps 8 times shorter. Testing only the end of each step missed 16%.

**Cost (estimate).** Under 0.02 ms per step at 1M (now 0.37) and 0.1–0.2 ms at 50M (now 2.1), plus 200 MB at 50M. Basis: a whole extra moon costs 0.4 ms at 50M, and this reuses its distance.

**Catches**
- A throw crosses the ring in 0.3 s at normal speed, so it needs automatic slow motion, about 0.1 periods a second. A step then lasts 0.25 s, and today's drawing only moves particles around the planet in between. Splashed ones must also move outwards and up, or they jump.
- Moons are drawn at four times their natural size. The lane is four times too wide, and a steep hole has 16 times too much area.
- In a dense ring, sideways debris would hit another particle within a few particle radii (my estimate). Here it flies through. That is the biggest lie in this version.
- Throws are flat today. Steep ones need a height in the kernel's moon rows and the run file: second session.

## 3. Next: splashed ice that hits the ring, near the impact

*Design, 22 December 2026. Zach chose option 2, the second switch, on the same day.*

> **The f64 version is built,** on orbits and with the moon's gravity: [what came out](../research/notes/splash-contacts.md). The picture below holds. Its numbers were a little low: 61, 89 and 93% of the spray hit the ring at the three densities. About 20 short steps to one of the ring's are enough, not 22 to 73.
>
> **The kernel is built too:** [how it does and what it costs](../research/notes/splash-contacts-gpu.md), and [why the first version did not always repeat](../research/notes/spray-repeats.md), [how that was checked](../research/notes/spray-rounding.md) and [what went wrong in old rings](../research/notes/spray-old-rings.md). It differs from the plan below in one thing. The zone always has its full size, because a run must not depend on how fast a computer is. Where 5 ms are not enough, time slows down instead.

**In short.** In slow motion it fits in 5 ms a frame at 50M. At normal speed only a thin ring does. And it makes the explosion **smaller**. In a scratch trial most of the spray ran into the ring right in front of the moon. It piled up in a thin bright bow and two glowing rims along the lane.

![Today and with contacts](images/splash-contacts-trial.png)

*Scratch trial: ring flowing past the moon from the left, optical depth 0.7. White has touched the moon, orange was knocked on by others.*

| Ring's optical depth | Spray that hits the ring | Height of what moves: half are below, 90% are below | Knocked on, per splashed particle |
|---|---:|---:|---:|
| Today: no contacts | 0% | 0.36 and 1.11 moon radii | 0 |
| 0.1, thin | 53% | 0.21 and 0.79 | 0.1 |
| 0.5, as in parts of [Saturn's A ring](https://arxiv.org/pdf/1203.6230) (0.4 to 1.0) | 86% | 0.03 and 0.31 | 0.35 |
| 1.5, as in parts of its B ring (0.4 to over 2.5) | 89% | 0.01 and 0.20 | 0.45 |

**How.**

1. **Zone.** A square around each moon that is over the ring, and moves with it. The stepping kernel already looks at every particle, so it also notes who is inside. Everyone else goes on as today.
2. **Contacts by chance.** Sort the zone into cells, as the ring patch does. In each short step, pair the particles of a cell at random. A pair meets with the chance that its speed and the ring's density give. This is the usual method for thin gases ([DSMC](https://en.wikipedia.org/wiki/Direct_simulation_Monte_Carlo)). It needs no touching spheres, which at 50M would be over 300 times smaller than the moon and would jump over each other.
3. **What a contact does.** The two keep their common motion and fly apart in a random direction with 30% of their relative speed. The chance comes from their numbers and the step, so runs repeat.
4. **Short steps.** In one step of the ring a hit particle moves two moon radii. With cells of 1/20 moon radius, a thin ring (0.1) needs about 22 short steps for that, two cells each. A dense one needs about 73: with 22, only 78% of the spray hits instead of 86%, and it rises twice as high.

**Will it fit in 5 ms?** Estimates at 60 frames a second, from the ring patch's measured 0.10 ms a step for 100,000 particles, 0.14 for 300,000 and 0.8 for 1M.

| Speed, periods/s | Zone | Particles in it at 50M | Thin ring, ms a frame | Dense ring, ms a frame |
|---:|---|---:|---:|---:|
| 0.1, slow motion | 4 moon widths | 1.2M | 1.4 | 4.6 |
| 1 | 2 moon widths | 290,000 | 2 | 7, too much |
| 5 | 1 moon width | 73,000 | 6, too much | 21, too much |

In slow motion the short steps must be spread over the 15 frames of a ring step. Done in one frame they would take 21 to 71 ms. All this comes on top of today's 7 to 9 ms, for one moon at a time. So: the full zone in slow motion, a smaller one at normal speed, and none from about 3 periods/s up or with more than one moon. The first throw is in slow motion anyway.

**What is invented.**

- The contact rule: 30% kept, any direction. At 4 km/s real ice would break up and partly turn to vapour, which could blow more of it out of the plane than this does.
- The density. Our particles have no size, so optical depth would be a slider. The result depends on it more than on anything else.
- The ring's thickness. The trial used 1/25 of the moon's radius. The real rings are [about 10 m thick](https://arxiv.org/pdf/1805.08963), about 1/300,000 of our moon's radius. How *often* the spray hits hardly depends on it (86 or 90% with twice the thickness), but how *far* it gets does: the real bow would be too thin to see.
- One particle stands for all the ice in its place.

**What stays wrong.** Spray that comes down half an orbit later still passes through the ring. The moon is not slowed down.

**What could go wrong.** Particles must enter and leave the zone without a visible edge. The cells matter: cells twice as large also gave 78% instead of 86%. And a replay needs the zone in the same order every time, which the patch's sort gives.

**Tests, if it is built.** Momentum kept to rounding. No contact adds energy. The share that hits the ring within 5% of an f64 version, at three densities. The same words on replay. No change with the switch off. Frame times as in the table.

**For Zach to choose:**

1. **Leave it as it is** (my pick for the main switch). The biggest explosion, though the spray passes through the ring.
2. **Add contacts as a second switch,** "the ring stops the spray", with a density slider that starts thin at 0.1. Then half the spray hits and the explosion keeps most of its height, and the bow and the rims show up. Denser is more like Saturn, and duller.

I would build 2 only if the picture above looks like something to play with. The trial is [a script](../research/notes/splash-contacts.py): CPU, straight flow instead of orbits, no gravity, about a third of the 50M ring's particles per area, not reviewed. A second seed changed the shares by less than one point.

## 4. Honest and repeatable

- **Off by default**, never on in qualified runs. *(Zach has since played it: solid moons are on for whoever starts the program without options, and change nothing until a moon is moved or added.)* `wh_polar` and its compact copy stay untouched. *Test:* old runs and files end in the same bits.
- **In the run file.** Format 4 already stores a particle-method number, now 1. Solid moons become 2, which older builds refuse. *(As built: method 4 of format 5. Number 2 was only in previews.)*
- **On screen,** behind a click on the amber line: "Particles splash off the moon by a simple rule and pass through each other."
- **Tests.** Hits and total momentum given to the splash within 1% of an f64 CPU version. No hit adds energy, seen from the moon. Same bits on replay and after seeking back. p95 under 16.7 ms at 1M; 50M reported.
- The moon is not slowed: the swept ice is about 1/20,000 of its mass (assuming 1,000 kg/m²).

## 5. The ring patch

**Why its hits don't look like hits.** They are gentle: 0.6 mm/s for 1 m ice, 2.3 radii a second on screen. Two radii away, the ring slides past just as fast. Spheres are all alike, never turn, and nothing marks the 35,000 hits a second (without gravity). In the clip I could not pick out one bounce.

| Change | You would see | Added per step, 60,000 / 1M (estimate) | Breaks | Test |
|---|---|---|---|---|
| **Boulder to throw** | A furrow; in my trial 170 particles flew above 20 radii, before none passed 6.5 | < 0.05 / < 0.1 ms | Momentum, if not pushed back | One step against the CPU model |
| **Friction, spin** ([rule](https://arxiv.org/abs/cond-mat/0501223)) | Surfaces turn, once in 5 s | < 0.05 / 0.3–0.5 ms | Checks for smooth particles; hits a third softer; [wakes may straighten](https://arxiv.org/abs/1702.04617) | All at once against one at a time (within 2% in my trial); [spin energy](https://aasarchives.blob.core.windows.net/archives/BAAS/v36n4/dps2004/288.htm) (mine 13% high) |
| **Sizes 3 to 1** ([real: cm to m](https://arxiv.org/abs/1302.4097)) | Pebbles off rocks | 1–2 (gravity) / 0.4 ms | One-size checks, the 60,000 limit, shaders | REBOUND averages |
| **Sticking** ([under 0.1–0.5 mm/s, breaks at 0.4–0.7](https://pages.astro.umd.edu/~dcr/reprints/perrine_icarus219,515.pdf)) | Clumps hold, then snap | < 0.05 / < 0.1 ms | Wake checks | Their clump sizes |

## 6. Order

1. **Solid moon with today's flat throw, one session:** contact, tilt, slow motion, run file, tests. Also shrink the crash flash, which hides the touch from its first frame.
2. **Steep throws.** Spray that comes down half an orbit later could join the ring there by chance, without a zone.
3. **Boulder, then friction, in the patch.** They are the test bed for step 4.
4. **Contacts near the impact** (section 3, if Zach wants them), first without a window. Sizes wait for the mesh. Sticking comes last.

**Not to do:** contacts across all 50M (about 40 ms a step, 500 steps an orbit); moons made of particles with today's contact rule (my ball blew up at its settings); splitting a push between contacts (up to 81% too cold in our own test); more bounce (heats without limit at 0.75).

## 7. Unsure

- The splash rule is invented and sets how the explosion looks, so Zach should judge it early. Real hits make fragments and vapour, not one particle for one.
- My trials: CPU, one seed each, not reviewed. The splash trial left out the moon's gravity.
- The energy that vaporises ice (2.8 MJ/kg) is from memory. I read only news pages or abstracts for the impact clouds, ripples, stripping, spin and sizes, and parts of the other papers.
- Solid moons and friction change models, so each needs a decision record and a Tier 2 note.
