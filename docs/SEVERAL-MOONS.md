# Several moons in the sandbox

Design · 21 December 2026 · Claude · **Approved by Zach on 21 December 2026.** Tier 2 work ([ADR-040](../decisions/ADR-040.json), [note with all numbers](../research/notes/several-moons.md)).

**Goal.** Add moons to the ring, drag and throw each one, watch them disturb each other and the ring, then save and replay it exactly.

**No accuracy claim.** `wh_polar` and the default solver are untouched. A run with one moon runs today's code, bit for bit.

## Recommendation

Allow **up to eight moons that pull on each other and merge when they touch**. The prototype does this and passes the pass levels set before it ran. It should ship with presets for what the model gets right, and without a Cassini Division or shepherded ring until tracers can collide.

## 1. Do moons pull on each other?

**Yes, computed in f64 on the CPU.** Without it, moons drift 2% of their orbit out of place in 100 periods, and two moons sharing an orbit never swap, which is the best thing two moons do.

- **Method.** Störmer's rule with Bulirsch–Stoer extrapolation, one tracer step at a time (0.16 time units, 1/39 of a period). It shortens its own step in close passes.
- **Accuracy.** Within 3×10⁻¹⁰ of REBOUND after 100 periods, and as close after moons have passed 1.9 mutual Hill radii from each other. Using the tracers' own method for the moons fails in close passes.
- **Replay.** Close passes are chaotic, so the last bit matters. The mover uses only `+ − × ÷ √`, which should give the same bits on every machine. Only this one has been tested.
- **Cost.** 1 µs per step for two moons, 13 µs for eight: about 15% of one core at the top speed of 300 periods/s.

## 2. How many moons?

**Eight.** Milliseconds on the RTX 5060 Ti, best of 40 rounds at 1M and of 12 at 50M. Medians were up to 40% higher.

| Moons | 1M, one step | 50M, one step and drawing | 50M, per step in long batches |
|---:|---:|---:|---:|
| Today's kernel, 1 | 0.37 | 9.5 | 2.03 |
| 1 | 0.37 | 9.5 | 2.10 |
| 2 | 0.36 | 9.6 | 2.54 |
| 4 | 0.41 | 9.8 | 3.42 |
| 8 | 0.46 | 10.7 | 4.86 |

Each extra moon adds about **0.008 ns per tracer-step at 50M and 0.012 at 1M, a fifth to a quarter of a step**. I had predicted 5–12%. At one step per frame it barely shows, because moving data costs more. At 50M and 5 periods/s, about three steps per frame, eight moons would need roughly 20 to 25 ms, so simulated time would slow down.

The ring fills up before the GPU does: four moons at today's mass pass close to 56% of it in 20 periods. The first use of each moon count compiles a kernel, up to about 0.16 s, so the viewer does it in the first frames.

## 3. Moons that meet

- **A close pass** is solved, not approximated. Moons can fling each other onto new orbits.
- **Moons merge when the discs you see touch.** The heavier one survives, and mass and momentum are kept. Real moons might break up instead. See [What you see is what touches](#what-you-see-is-what-touches).
- **A moon ends when its disc touches the planet's.**
- **Dropping or throwing one moon onto another** follows the same rule. Dropped on top, they merge at once.
- **A moon that hits the planet or escapes** is removed, with a line on screen.
- **Limits.** Placing and throwing keep today's limits (radius 0.45 to 1.0, eccentricity up to 0.3). A push with the arrow also works farther out, if the new path comes within 1.1, a limit of the game ([ADR-053](../decisions/ADR-053.json)). Moons can push each other past the limits. The run then continues with: **"A moon has left the tested range of orbits."**

### What you see is what touches

Changed on 21 December 2026, after Zach played with it. Collisions did not look like collisions, above all in slow motion.

**The old rule.** Moons merged at the size they would have if they were as dense as the planet: radius 0.0056 for the ring's own moon. That was the physical choice, and REBOUND's collision code merged both test pairs in the same step. But the viewer draws that moon at 0.022, or it could not be seen. So moons slid through each other for most of their width before anything happened. The planet had the same fault: drawn at 0.30, touched at 0.26.

**The new rule.** One function gives the drawn and the touching radius: 0.022 for the ring's own moon, others by the cube root of their mass, from 0.4 to 2.5 times that. The planet is 0.30.

**What it costs.**

- Two moons like the ring's own touch at 0.044, over three times their joint Hill radius (0.013 at an orbit of 0.7). They can no longer swing each other round closely. Such passes now end in mergers.
- The size jumps when moons merge. Two equal moons become one 1.26 times as wide, at their common centre. Below 6.4×10⁻⁷ and above 1.6×10⁻⁴ of the planet's mass the size does not change. It never shrinks. If the larger disc already touches a third moon, that one merges at the same moment.
- Massless moons have a disc too, so they also merge.

**The presets are unaffected.** None has a contact in 300 periods. The two moons sharing an orbit swap five times in that time and never come closer than 0.18 between their discs in 3,000 periods.

**Within a step.** The moment of contact is found inside the step, and several contacts are taken in the order they happen. For the particles a merger still counts from the end of the step. For drawing, the viewer computes the coming step early and shows it up to the present moment, so the touch, the first debris and the merger fall in the same frame. At the slowest speed one step takes 2.5 seconds. Replays are drawn between steps the same way.

### The impact is decoration

A thin fast jet, a curtain of dust and molten rock that opens as a cone from where the moon was hit, and single glowing pieces. There is no smoke in space: at the usual pace the dust thins out into single sunlit grains between 1.4 and 3.4 seconds after the hit, and they get fewer along their orbits. All of it is gone within 2.5 periods. The moon that ends is drawn sinking into the other for three more frames; in the run they are one at once. Its size follows the cube root of the energy, ½μv², and its heat the speed. Below some 6 km/s the ice does not glow and there is no flash, only white powder in the Sun; the moons of the opening meet at 4.8. A faster hit flashes, starts white and cools over orange to red. A moon keeps its face when it swallows another. A graze tears two arms off that fly on both ways.

Every piece is on a true orbit about the planet, or about the moon if it is too slow to leave it, and then it comes down again. Grains near the border between the two, where neither orbit is right alone, are left out. The dust is lit by the Sun, stands in its own shadow and throws one on the ring. The hit lights up the ring, the planet and the moons near by. How much is thrown out, how fast it cools and how bright it is are made up to look right.

It is worked out from the impact and the simulated time since, and from nothing else. So pausing, slow motion, a replay and seeking back show the same thing. The particles do not feel it. The code is in `crates/cosmos-viewer/src/impact.rs` and `shaders/cosmos-draw/src/impact.rs`.

## 4. Marking and the warning

A tracer is marked when it comes within 3 Hill radii of **any** moon, using each moon's own Hill radius at the far point of its present orbit, capped at 1.0. For one moon this is today's rule. Marking starts with the first move or added moon. One tint covers all moons:

**"Exploratory: 62% of the ring has passed close to a moon. Their exact paths are not reliable."**

Outside 3 Hill radii the error in orbit size was at most 0.5% of the moons' real effect, with one to eight moons. With marked tracers kept, no radial bin was off by more than 7%. The GPU marked exactly the tracers the f64 method did in five systems of 10,000. Since several moons soon tint most of the ring, the viewer has a switch for the tint, but not for the text.

Since version 0.3.0 one short line stands on screen and in clips, **"Exploratory: to look at, not to measure."** A click on it opens the text above and the reasons. A run from before marks were made still says there how many tracers were removed.

## 5. Run files: format 4

Since [ADR-046](../decisions/ADR-046.json) new runs with moved or several moons are written as **format 5**. It has the same layout and another number for the way particles are stepped near a moon ([how](NEAR-MOON.md)). Format 4 files play back as before.

A run that only ever has the ring's own moon is still written as format 1 or 3, and formats 1 to 3 are read by the code that reads them today. Format 4 adds:

- **Which ring.** A kind number and a parameter block. Only the standard ring exists now; other kinds are refused, so new rings need no new format.
- **A preset name**, for display only.
- **The starting moons**, or "the ring's own moon".
- **Events with moon numbers**: advance, mass, move, add, remove. Numbers are never reused.
- **A hand-over event** where moons start to pull on each other. It stores the first moon's exact position, since today's orbit code uses the platform's `sin`.
- **Moons that ended**, as a check. Playback works out each merger itself and stops if the file disagrees.
- **A method number and a hash of the final moons**, so a later change to the mover cannot silently alter old runs. Number 2 is the rule that moons merge when their drawn discs touch. Files with number 1, from before the first release, are refused.
- **A checksum of the whole file**, tested first ([details](REPLAY-VERIFY.md#limits)).

The reader and writer are in `crates/cosmos-core/src/run4.rs`.

## 6. Presets

| Preset | This model | Ship it? |
|---|---|---|
| Moon inside the ring (Pan-like) | Opens a gap about 4 Hill radii to each side. Never empties: about a quarter to two fifths of the tracers remain, plus a full band along the moon's own orbit | Yes, with a heavier moon than Pan |
| Two moons sharing an orbit (Janus and Epimetheus) | Swap orbits, as REBOUND says | Yes, the best one |
| Several moons in one ring; one moon thrown through another's gap | Wakes and streamers | Yes |
| Mimas and the Cassini Division | **Wrong.** At 150 times Mimas's mass the 2:1 resonance gives a dip to about 60% in a narrow band, because orbits there become eccentric. At its real mass, nothing in 1,000 periods | No |
| Shepherd moons (F ring) | **Wrong.** The narrow ring spread by 45% instead of narrowing | No |

**Real gaps with sharp edges, and rings held narrow, need tracers that collide**, and in places the ring's own gravity. Milestone 4 is that work. Real moons are also too light to see here: Pan is about 9×10⁻¹² of Saturn's mass and Mimas 7×10⁻⁸, against 10⁻⁵ for our moon. The model has no planetary oblateness either.

The four approved presets are in `crates/cosmos-viewer/src/presets.rs`. The view can turn with a moon, which shows two moons sharing an orbit approach, swap and part. Sunlight and sky turn along, or the planet would flicker.

## Done when

1. One-moon runs and format 1 to 3 files end in the same state as on `main`.
2. A 1M and a 50M run with adds, throws, a mass edit and a merger replay to the same state in a fresh process and after seeking back.
3. GPU marks differ from f64 for under 1% of tracers, and no radial bin by over 10%, on new seeds.
4. p95 frame time is under 16.7 ms at 1M with eight moons at 20 periods/s. I report what 50M reaches.
5. Zach plays with it and says it is fun.

**Checks 1 to 4 pass** ([results](../research/notes/several-moons-checks.md)). Check 5 was Zach's. At 50M, eight moons hold 60 fps at 1 period/s but not at 5.

Repeated after merging the ring patch, checks 1 to 3 gave the same results. In check 4, p95 at 1M was 4.7 ms. At 50M and 5 periods/s, four moons kept up this time, at a median of 20 ms; the first run had 33 ms and fell behind. Eight moons fell behind both times, at 3.2 and 3.3 periods/s.

Repeated with new seeds after moons began to merge at their drawn size, checks 1 to 3 pass and frame times are the same as before ([results](../research/notes/several-moons-contact.md)). Zach played with it and called it good, but wanted collisions that look like collisions.

## Decisions

Zach approved all three on 21 December 2026.

1. **Moons that pull on each other, up to eight, and merge on contact.**
2. **No Cassini Division or shepherd presets until tracers can collide.** The alternative was to show them labelled "this is what is missing without collisions".
3. **Moons merge when their drawn discs touch, with an impact to see.** Added after playing with it.
