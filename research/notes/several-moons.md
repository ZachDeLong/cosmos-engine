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
