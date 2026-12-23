# A moon that is pushed out to 1.1 and beyond

23 December 2026 · Claude · exploratory · code: [`near_moon.rs`](../../crates/cosmos-reference/examples/near_moon.rs), [`solid_fault.rs`](../../crates/cosmos-gpu/examples/solid_fault.rs) · for [ADR-053](../../decisions/ADR-053.json)

**Answer.** It adds no error that I could measure, with steps about the moons and with solid moons. Alone it does not touch the ring at all.

**Question.** A player may push a moon that is farther out than 1.0, as long as its path then comes within 1.1. So it can go from 1.1 out to 2.04. A throw reaches 1.86 at most. Do the two ways of stepping the ring still hold for such a moon?

**Earlier work.** One thrown forwards from 1.0 never comes back to the ring ([solid moons far out](solid-moons-far.md)). EXP-055 has no moon that was pushed beyond 1.0.

**What I did.** The moon has 3×10⁻⁴ of the planet's mass, the most a player can set, and the largest eccentricity, 0.3. It goes alone, and beside a second one of that mass that ploughs through the ring from 0.45 to 0.84 and scatters particles outwards, where the pushed one meets them. All on the processor.

- *Steps about the moons:* 5 × 8,000 particles, against the reference of EXP-055, which shrinks its steps near a moon.
- *Solid moons:* 40,000 particles in f64, against steps 16 times shorter.

**What I saw.** In % of the ring, after 100 periods:

| Moons | Method | Lost | Reference | On far orbits | Reference |
|---|---|---:|---:|---:|---:|
| Pushed one alone | steps about it | 0 | 0 | 0 | 0 |
| Pushed one alone | solid | 0 | 0 | 0 | 0 |
| Through the ring alone | steps about it | 0.64 | 0.17 | 44.92 | 46.05 |
| Through the ring, and pushed | steps about them | 1.63 | 1.16 | 51.10 | 51.30 |
| Through the ring, and pushed | solid | 0.69 | 0.73 | 40.53 | 40.48 |

With steps about the moons 0.5% too many are lost, with the pushed moon and without it. The worst density bin is off by 6.6% with it and 5.6% without. Both are within the levels of EXP-055 (1 point and 10%). Chance alone moves the shares by 0.2 to 0.3 points.

**What it does not show.** One mass and one pair of moons. An unbound particle beyond 2.0 counts as lost at once, although a moon beside it might bring it back, and a moon can now be there. At most that is part of the 0.5% above. I did not count those particles.

**Next.** Stop. 1.1 is a limit of the game and not a claim.

**Reproduce.** `cargo run --release -p cosmos-reference --example near_moon -- target/near single-100-0,ref-12 pushed:3e-4,steep:3e-4,steep-and-pushed`, then `python research/notes/near-moon.py target/near ref-12 single-100-0 pushed:3e-4,steep:3e-4,steep-and-pushed`. `cargo run --release -p cosmos-gpu --example solid_fault -- pushed 40000`. About 9 and 3 minutes. The same moon is in the tests `near.rs`, `solid.rs` and `slow_motion.rs` of cosmos-gpu, on the card.
