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

## 3. Next: debris that hits the ring

1. **By chance, no neighbour search.** Each time a splashed particle crosses the ring plane, it hits with the chance the ring's density gives, and joins the ring there. Moon crashes and break-ups add 10,000 to 20,000 such particles in place of today's drawn sparks.
2. **Real contacts near the impact.** Copy the particles around it into the ring patch's sorted grid and take about 22 short steps per ring step. At up to 5 ms a frame that allows about **400,000 particles at 1 period/s** (a zone 2 moon widths across at 50M) and **1.5M at 0.1 periods/s** (4 widths). Basis: the patch's measured 0.14 ms a step at 300,000 and 0.8 at 1M. Open: the big ring is perfectly flat, so particles with a size would start inside each other and must first be spread in height. Fast debris still needs the swept test.

## 4. Honest and repeatable

- **Off by default**, never on in qualified runs. `wh_polar` and its compact copy stay untouched. *Test:* old runs and files end in the same bits.
- **In the run file.** Format 4 already stores a particle-method number, now 1. Solid moons become 2, which older builds refuse.
- **On screen:** "Exploratory: particles splash off the moon by a simple rule and pass through each other."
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
2. **Steep throws, and debris that hits the ring by chance.**
3. **Boulder, then friction, in the patch.** They are the test bed for step 4.
4. **Contacts near the impact,** first without a window. Sizes wait for the mesh. Sticking comes last.

**Not to do:** contacts across all 50M (about 40 ms a step, 500 steps an orbit); moons made of particles with today's contact rule (my ball blew up at its settings); splitting a push between contacts (up to 81% too cold in our own test); more bounce (heats without limit at 0.75).

## 7. Unsure

- The splash rule is invented and sets how the explosion looks, so Zach should judge it early. Real hits make fragments and vapour, not one particle for one.
- My trials: CPU, one seed each, not reviewed. The splash trial left out the moon's gravity.
- The energy that vaporises ice (2.8 MJ/kg) is from memory. I read only news pages or abstracts for the impact clouds, ripples, stripping, spin and sizes, and parts of the other papers.
- Solid moons and friction change models, so each needs a decision record and a Tier 2 note.
