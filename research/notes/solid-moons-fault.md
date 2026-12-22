# Solid moons: how much comes from the bad step near a moon?

22 December 2026 · Claude · exploration · code: [`solid_fault.rs`](../../crates/cosmos-gpu/examples/solid_fault.rs) · follows [the solid-moon note](solid-moons.md) and [the heavy moon study](heavy-moon.md)

**Answer.** Almost nothing. Of the spray, no part I could measure at the ring's usual mass, and about 0.4 of 17 points for the heaviest moon. Of 50 million particles, 0 were lost with one solid moon thrown and 64 with eight. A solid moon hides the fault: its disc is about twice as wide as the region where the step goes wrong, and what gets that near has splashed off before. The spray and the lanes come from the splash. The hundreds of thousands of lost particles in my earlier runs were with moons that are **not** solid, and false.

**Question.** The heavy moon study found that a step close to a moon can throw out tracers that really stay. How much of the spray, and of the lost particles, in runs with solid moons comes from that?

## Against shorter steps

If the fault did anything, steps 4 or 16 times shorter would give another result: outside the disc they follow the moon's pull well. In f64, 40,000 particles, share of the ring in %, after 20 periods:

| Moons | Steps | Touched a moon | Spray: far orbits among those | Not touched: far | Lost |
|---|---|---:|---:|---:|---:|
| One thrown, 10⁻⁵ | today's | 15.42 | 14.28 | 0 | 0 |
| | 16 times shorter | 15.43 | 14.26 | 0 | 0 |
| Eight | today's | 16.14 | 0 | 0 | 0 |
| | 16 times shorter | 16.13 | 0 | 0 | 0 |
| One parked, 10⁻⁵ | today's | 10.65 | 0 | 0 | 0 |
| | 16 times shorter | 10.68 | 0 | 0 | 0 |
| One thrown, 3×10⁻⁴ | today's | 29.85 | 17.03 | 0.26 | 0 |
| | 16 times shorter | 29.88 | 16.61 | 0.28 | 0 |
| One parked, 3×10⁻⁴ | today's | 39.94 | 2.10 | 0.73 | 0.008 |
| | 16 times shorter | 40.08 | 2.03 | 0.68 | 0 |

*Far* means that the orbit's size is outside 0.5 to 0.9. Lost means unbound, or the solver failed.

- **The heaviest moon** (3×10⁻⁴) is the only one with a trace of it: 3 of 40,000 particles lost that never touched the moon, and 0.4 points more spray than with short steps. The other differences are what chance gives, since the splash draws other numbers with other steps.
- **After 100 periods**, with steps 4 times shorter, the picture is the same: 28.9 and 28.8% spray for the throw, none lost. For the heaviest throw it is 20.8 and 19.5%.

**Why.** The disc is drawn and touched at about four times its natural size. That is 0.022 at 10⁻⁵, against a Hill radius of 0.010 at the same place. On the disc's surface one step's pull changes a speed by at most 0.3% of the ring's (1.3% at 3×10⁻⁴). A moon that is a point can do any amount.

## Without the moon's pull

The same discs, but the moons do not pull on the particles. After 20 periods, share of the ring in %:

| Moons | Touched, with pull | Without | Spray, with pull | Without |
|---|---:|---:|---:|---:|
| One thrown, 10⁻⁵ | 15.4 | 15.8 | 14.3 | 14.7 |
| Eight | 16.1 | 14.7 | 0 | 0 |
| One thrown, 3×10⁻⁴ | 29.9 | 33.8 | 17.0 | 26.2 |
| One parked, 3×10⁻⁴ | 39.9 | 31.6 | 2.1 | 0.3 |

So a throw at the usual mass sprays almost only by contact. The heaviest moon's pull matters: thrown it holds spray back, parked it adds some. That is the real pull and not the fault, since short steps give the same.

## On the graphics card

The kernels, lost particles after 100 periods:

| Particles | Moons | Solid | Not solid |
|---|---|---:|---:|
| 50M | One thrown, 10⁻⁵ | **0** | 201,200 (0.40%) |
| 50M | Eight | **64** (0.0001%) | 390,013 (0.78%) |
| 1M | One parked, 10⁻⁵ | **3** (0.0003%) | 10,586 (1.1%) |
| 1M | One thrown, 3×10⁻⁴ | **0** | 98,569 (9.9%) |
| 1M | One parked, 3×10⁻⁴ | **65** (0.0065%) | 195,979 (20%) |

**The few that are lost with solid moons do come from the fault.** All of them went within the first 20 periods, and 57 of the 64 never touched a disc. In f64, with 400,000 particles and a parked moon, 21 were lost, every one in the very first step. They started within 0.12 disc radii of the moon's centre: a moon that is set down in the ring covers some particles, and the first kick comes before they can splash. A moon thrown in from outside loses none. Taking particles out from under a new moon would end it.

The spray agrees with f64 within 0.2 points in every case.

## What this means for earlier notes

- [The first solid-moon note](solid-moons.md) says that far fewer particles are lost with solid moons. That is right, but the reason is now clear: the losses without them were false. It is sealed, so the correction stands here.
- If solid moons are touched at their natural size one day, the disc shrinks to half the Hill radius and the fault comes back. Then the fix in work for the other moons is needed here too.

## What it does not show

Whether the splash itself is right: that rule is invented. The reference is the same method with shorter steps, not the heavy moon study's own integrator. Short steps can stand in for it here because no particle comes nearer than the disc. One seed for the ring.

**Reproduce.** `cargo run --release -p cosmos-gpu --example solid_fault -- cpu 40000` (8 minutes on 4 threads), then `-- gpu 1000000` and `-- gpu 50000000 2`.
