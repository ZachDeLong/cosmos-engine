# Solid moons far out, and very heavy ones

22 December 2026 · Claude · exploration · code: [`solid_fault.rs`](../../crates/cosmos-gpu/examples/solid_fault.rs) · all numbers: [solid-moons-far-results.txt](solid-moons-far-results.txt) · follows [the fault note](solid-moons-fault.md)

**Answer.** Far out a moon's Hill radius is wider than its disc, so a particle can come close without splashing. For one moon, however it is thrown, that makes no difference I could measure. The largest error for one moon is 1.4 points of spray, with the heaviest one after 100 periods, and it comes from its way through the ring. Moons merged from several of the heaviest are another matter: from three on the spray is far off. The program now says so.

**Question.** [The fault note](solid-moons-fault.md) said that a solid moon's disc hides the bad step near a moon, because it is wider than the Hill radius. But the disc has one size, and the Hill radius grows with the distance from the planet: past 1.18 it is wider for the heaviest moon that a player can set (3×10⁻⁴), and past 1.47 for the usual one (10⁻⁵). A throw can go out to 1.86. Does that matter?

## One moon

Share of the ring that has touched the moon and sprays far (its orbit's size is outside 0.5 to 0.9), in %, today's steps and steps 16 times shorter. f64, 40,000 particles. *Close* are particles that came within the Hill radius in a step in which they did not touch the disc, after 100 periods. Many of them had just splashed off it.

| Moon | Goes out to | 20 periods | short steps | 100 periods | short steps | Close |
|---|---:|---:|---:|---:|---:|---:|
| 3×10⁻⁴ and 10⁻⁵, forwards from 1.0 | 1.86 | 0 | 0 | 0 | 0 | 0 |
| 3×10⁻⁴, forwards from 0.8 | 1.49 | 17.1 | 16.7 | 27.3 | 27.0 | 17 |
| 10⁻⁵, forwards from 0.8 | 1.49 | 9.0 | 8.9 | 18.1 | 18.1 | 0.3 |
| 3×10⁻⁴, forwards from 0.6 | 1.11 | 33.4 | 33.5 | 45.6 | 45.8 | 0.05 |
| 3×10⁻⁴, inwards from 0.95 | 1.3 | 17.0 | 16.6 | **20.8** | **19.4** | 17 |
| 10⁻⁵, inwards from 0.95 | 1.3 | 14.3 | 14.3 | 28.9 | 28.9 | 0 |
| 3×10⁻⁴, parked at 0.7 | 0.7 | 2.1 | 2.0 | 5.2 | 5.4 | 0.03 |

Forwards is with the hardest push there is. From 1.0 such a moon never comes back to the ring and touches nothing. At most 3 of 40,000 particles are lost with today's steps, none with short ones. Chance alone moves these numbers by 0.2 to 0.4 points.

**The one gap of 1.4 points does not come from far out.** With short steps only while the moon's Hill radius is wider than its disc, the heaviest throw sprays 20.9%, as today. With short steps only while it is not, 19.4%, as with short steps everywhere. So it arises while the moon ploughs through the ring. I have not looked for the reason. The splash rule is invented, and this is a fifteenth of its effect, for the heaviest moon only.

## Several of the heaviest, merged

A moon is drawn and touched with a radius of at most 0.055. When heavy moons merge, the mass adds up and the disc does not grow any more. Spray after 20 periods:

| Mass | Parked at 0.7 | short steps | Inwards from 0.95 | short steps |
|---|---:|---:|---:|---:|
| 3×10⁻⁴ | 2.1 | 2.0 | 17.0 | 16.6 |
| 6×10⁻⁴, two merged | 11.9 | 11.5 | 14.8 | 15.9 |
| 9×10⁻⁴, three | **21.6** | **17.0** | **15.2** | **22.8** |
| 1.2×10⁻³, four | **35.0** | **13.2** | **16.9** | **27.6** |
| 2.4×10⁻³, eight | **51.2** | **3.2** | **25.4** | **35.0** |

- **From three on it is wrong**, too much if the moon is parked and too little if it is thrown. For these masses the Hill radius is wider than the disc within the ring already. The line at the top of the screen, and that in a clip, then says that they spray far too much or too little. It needs three moons near the top of the slider that meet.
- **Two merged are right in the ring, but not far out.** One moon of 3×10⁻⁴ thrown inwards and one forwards from 1.0 merge between 20 and 50 periods, and what is left goes from 0.93 to 1.43. After 100 periods 21.7% spray far, with short steps 24.6%, and 0.17% are lost. Twice as many particles stay on the giant with short steps, 11 instead of 5% of the ring. The screen does not warn of this one.

## A pull like a ball's

The last lost particles are those that a moon is set down on: they feel the pull of a point although they are inside the disc. A ball of even density pulls less and less towards its middle. Tried here, not built. Lost of 40,000 after 100 periods, parked:

| Mass | Today | Like a ball |
|---|---:|---:|
| 10⁻⁵ | 0 | 0 |
| 3×10⁻⁴ | 3 | 0 |
| 6×10⁻⁴ | 3 | 0 |
| 9×10⁻⁴ | 4 | 0 |
| 1.2×10⁻³ | 5 | 0 |
| 2.4×10⁻³ | 19 | 3 |

The spray stays within 0.3 points. It does nothing for the giants' spray.

## What it does not show

The reference is the same method with shorter steps, so it says nothing about the splash rule itself. One seed for the ring. Three and four merged were tried for 20 periods with short steps, not for 100. A disc that keeps growing with the mass might cure the giants; it would also change when moons merge, and I have not tried it.

**Reproduce.** `cargo run --release -p cosmos-gpu --example solid_fault -- out 40000`, and the same with `in`, `where`, `giants` and `ball`, and `two 20000`: 2 to 20 minutes each on four threads.
