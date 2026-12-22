# Several moons: what moves them, what each costs, and what the ring gets right

21 December 2026 · Claude · engine at af8b94f · exploratory (Tier 2)

**Question.** Can the sandbox have several moons without touching `wh_polar`, and what should they do to each other? The answers set [the design](../../docs/SEVERAL-MOONS.md).

**Earlier work.** [The drag note](moon-in-ring.md) and [the throw note](moon-throw.md) set the 3 Hill radius rule for one moon. [The REBOUND note](rebound-comparison.md) checked one moon against outside code. Nothing here has had two moons before.

## Expected (written before any number was computed)

Units: the starting moon's orbit is 1, the planet's mass is 1, r_H is a moon's own Hill radius, a period is the starting moon's.

| | Check | Prediction or pass level |
|---|---|---|
| E1 | Moon mover (new, f64, adaptive) against REBOUND's IAS15 | Position within 1e-9 after 100 periods when moons stay apart, within 1e-6 after a first close pass. **Pass level.** |
| E2 | Leaving out the pull between moons | Well-separated moons drift 1e-3 to 1e-2 out of place in 100 periods. Two moons sharing an orbit are wrong altogether: they never swap. |
| E3 | Moving the moons with the tracers' own method and step | Good to 1e-4 or so when apart, wrong in close passes |
| E4 | Tracers in f64, 16 steps, against the project's RK4: those that stay outside 3 r_H of every moon | p95 error in orbit size under 5% of the p95 real change, with 2, 4 and 8 moons. **Pass level.** Inside 1 r_H meaningless, as with one moon. |
| E5 | The project's RK4 against REBOUND, several moons | Under 1% of the f64 method's median error. **Otherwise E4 is inconclusive.** |
| E6 | GPU kernel, f32 | With one moon, the same state as the 50M kernel bit for bit. With several, marks differ from f64 for under 1% of tracers and no radial bin by over 10%. **Pass levels**, the ones ADR-038 used. |
| E7 | Cost of each extra moon | 5 to 12% of a physics step. At 50M with one step and drawing, under 5%, because memory traffic dominates. |
| E8 | A small moon inside the ring (Pan-like) | A gap opens, about 3 r_H to each side, with tracers left along the moon's own orbit and no sharp edge |
| E9 | An outer moon's 2:1 resonance (Mimas and the Cassini Division) | No gap. A dip at most, and nothing visible at Mimas's real mass |
| E10 | Two moons either side of a narrow ring (shepherds) | The ring gets wider, not narrower: real shepherding needs collisions |
| E11 | Two moons sharing an orbit (Janus and Epimetheus) | They swap orbits, as REBOUND says they do |

## What I did

CPU parts: [mover and f64 tracers](../../crates/cosmos-reference/src/moons.rs), [runs](../../crates/cosmos-reference/examples/several_moons.rs), [comparison with REBOUND 5.2.5](several-moons.py). GPU parts: [kernel](../../crates/cosmos-gpu/src/moons.rs), [tests](../../crates/cosmos-gpu/tests/moons.rs), [timings](../../crates/cosmos-gpu/examples/moon_cost.rs). Tracers: 40,000, seed 71, 20 periods, RK4 at 64 substeps per step, 1,000 of them also in REBOUND.

## What I saw

| | Result | |
|---|---|---|
| E1 | 2.5 to 2.7×10⁻¹⁰ at 100 periods for moons that stay apart, 2.5×10⁻¹⁰ at 30 periods after a pass at 1.9 mutual r_H. Mergers fall in the same step as in REBOUND (2181 and 4318). | **Pass** |
| E2 | Drift of 1.6 to 2.3×10⁻² in 100 periods, twice the top of my range. Shared orbits are wrong altogether. | Partly |
| E3 | 2×10⁻⁶ to 3×10⁻⁴ at 100 periods when apart. In the close-pass system it is 0.3 off after 30 periods and later fails. | As expected |
| E4 | p95 error outside 3 r_H was 0.02 to 0.5% of the p95 real change in seven systems. | **Pass** |
| E5 | RK4 is within about 0.01% of the f64 method's median error. | E4 counts |
| E6 | One moon: same state bit for bit, 50,003 tracers, through a throw and a mass edit. Several: no mark differed in five systems of 10,000, worst bin 4.0%. | **Pass** |
| E7 | Each extra moon costs 27% of a one-moon step at 1M and 19% at 50M in batches of 256. One step with drawing at 50M: +0.7% for a second moon, +13% for eight. | **Wrong** |
| E8 | After 1,000 periods the bins from 1 to 4 r_H hold 23 to 44% of their tracers, the moon's own orbit 110%. The edge rises over about 1 r_H. | Gap wider than I said |
| E9 | At 10⁻⁵, a dip to 55% (100 periods) and 63% (1,000) in two bins of 0.002. Orbit sizes barely change, so it is eccentricity, not a cleared gap. At 10⁻⁴ the dip is as deep and about 0.012 wide. Nothing at 6.6×10⁻⁸. | As expected |
| E10 | The middle 90% of radii grew from 0.0090 to 0.0130 in 1,000 periods at 10⁻⁶, and by 2% at 10⁻⁷. | As expected |
| E11 | They swap about every 60 periods. | As expected |

Marked tracers are no better than with one moon: inside 1 r_H the error is as large as the effect. Kept in the ring, they leave the worst radial bin 0.2 to 6.9% off. The f64 method loses fewer tracers from the ring than RK4 (7.6% against 8.6% with four moons).

**What went wrong on the way.** The first mover missed E1 for eight moons (1.1×10⁻⁹ against 10⁻⁹) and was twice as slow. I changed its first trial step and it passed, so E1 for that system was tuned on its own test. The first timings swung by a factor of six and were thrown out; the reported ones interleave all moon counts. With a runtime loop over moons, one moon cost 18 to 23% more than the shipped kernel; unrolling the loop removed that. Two moons on exactly the same point made the mover run for ever; now they merge.

**What it does not show.** Tracer accuracy past 20 periods, or patterns around the ring. Other GPUs. The same moon bits on another machine. Timings are from a shared desktop, one GPU and driver; the table in the design gives the best of 12 to 40 rounds. Presets used f64 tracers only and one seed (72).

**Next.** Zach decides on [the design](../../docs/SEVERAL-MOONS.md). No Tier 3 study: nothing here supports an accuracy claim.

**Reproduce.** `cargo run --release -p cosmos-reference --example several_moons -- moons|tracers|presets target/several-moons`, then `python research/notes/several-moons.py moons|merges|tracers target/several-moons`, `cargo test --release -p cosmos-gpu --test moons -- --nocapture`, and `cargo run --release -p cosmos-gpu --example moon_cost -- 1000000 50000000`.
