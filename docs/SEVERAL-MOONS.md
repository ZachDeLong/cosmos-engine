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
- **Touching moons merge.** The heavier one survives, and mass and momentum are kept. Real moons might break up instead. A moon is as dense as the planet, so today's mass has radius 0.0056. REBOUND's own collision code merged both test pairs in the same step as ours.
- **Dropping or throwing one moon onto another** follows the same rule. Dropped on top, they merge at once.
- **A moon that reaches the planet or escapes** is removed, with a line on screen.
- **Limits.** Placing and throwing keep today's limits (radius 0.45 to 1.0, eccentricity up to 0.3). Moons can push each other past them. The run then continues with: **"A moon has left the tested range of orbits."**

The viewer draws today's moon at 0.022, four times its real size, and others by the cube root of their mass within limits. Two moons still overlap on screen before they merge.

## 4. Marking and the warning

A tracer is marked when it comes within 3 Hill radii of **any** moon, using each moon's own Hill radius at the far point of its present orbit, capped at 1.0. For one moon this is today's rule. Marking starts with the first move or added moon. One tint covers all moons:

**"Exploratory: 62% of the ring has passed close to a moon. Their exact paths are not reliable."**

Outside 3 Hill radii the error in orbit size was at most 0.5% of the moons' real effect, with one to eight moons. With marked tracers kept, no radial bin was off by more than 7%. The GPU marked exactly the tracers the f64 method did in five systems of 10,000. Since several moons soon tint most of the ring, the viewer has a switch for the tint, but not for the text.

## 5. Run files: format 4

A run that only ever has the ring's own moon is still written as format 1 or 3, and formats 1 to 3 are read by the code that reads them today. Format 4 adds:

- **Which ring.** A kind number and a parameter block. Only the standard ring exists now; other kinds are refused, so new rings need no new format.
- **A preset name**, for display only.
- **The starting moons**, or "the ring's own moon".
- **Events with moon numbers**: advance, mass, move, add, remove. Numbers are never reused.
- **A hand-over event** where moons start to pull on each other. It stores the first moon's exact position, since today's orbit code uses the platform's `sin`.
- **Moons that ended**, as a check. Playback works out each merger itself and stops if the file disagrees.
- **A method number and a hash of the final moons**, so a later change to the mover cannot silently alter old runs.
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

**Checks 1 to 4 pass** ([results](../research/notes/several-moons-checks.md)). Check 5 is open. At 50M, eight moons hold 60 fps at 1 period/s but not at 5.

Repeated after merging the ring patch, checks 1 to 3 gave the same results. In check 4, p95 at 1M was 4.7 ms. At 50M and 5 periods/s, four moons kept up this time, at a median of 20 ms; the first run had 33 ms and fell behind. Eight moons fell behind both times, at 3.2 and 3.3 periods/s.

## Decisions

Zach approved both on 21 December 2026.

1. **Moons that pull on each other, up to eight, and merge on contact.**
2. **No Cassini Division or shepherd presets until tracers can collide.** The alternative was to show them labelled "this is what is missing without collisions".
