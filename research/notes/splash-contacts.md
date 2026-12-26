# Splashed ice that hits the ring: the f64 version

22 December 2026 · Claude · exploration · code: [`contacts.rs`](../../crates/cosmos-reference/src/contacts.rs), [`splash_contacts.rs`](../../crates/cosmos-reference/examples/splash_contacts.rs) · all numbers: [splash-contacts-results.txt](splash-contacts-results.txt) · follows [section 3 of the draft](../../docs/COLLISIONS.md)

**Answer.** The picture of the first trial holds on real orbits and with the moon's gravity. In a thin ring most of the explosion stays, with a bright bow in front of the moon. In a dense one only the bow and two rims along the lane are left. Somewhat more of the spray hits the ring than the trial said: 61% instead of 53% in a thin ring (optical depth 0.1), 89 instead of 86% at 0.5, and 93 instead of 89% at 1.5. The trial counted too little ice right at the moon's edge.

**The rule is invented.** It says how a splash looks, not what ice does. At these speeds real ice shatters and partly turns to vapour.

![Around the moon, today and with contacts](../../docs/images/splash-contacts-orbits.png)

*In the middle of a throw. White has touched the moon, orange was knocked on by others. The ring flows in from the left. The lane bends because inner ice goes round faster.*

## What was new, step by step

Share of the splashed ice that has hit something since, after the ring has flowed past by five disc radii, in %:

| | 0.1 | 0.5 | 1.5 |
|---|---:|---:|---:|
| The first trial: straight flow, no gravity | 53 | 86 | 89 |
| Its rule in this code, with a disc 100 times smaller, which is nearly straight flow | 54 | 87 | 91 |
| The same at true size, on orbits | 51 | 86 | 91 |
| With the moon's gravity | 51 | 86 | 91 |
| **Corrected rule**, on orbits and with gravity | **61** | **89** | **93** |

- **Orbits** keep the shares. The spray stays about a third lower, with contacts and without, because a thrown moon gets slower against the ring on its way in.
- **Gravity** changes nothing at the usual mass.
- **The correction.** Cells at the moon's edge are partly inside the moon. Taken as free, the ring in them looks too thin, just where the spray starts. Now only the free part counts. The trial also paired each particle once per step; now it is four times, because one in a dense place meets several others.

## What it does to the explosion

A whole throw inwards from 0.95, until the moon is through the ring:

| Optical depth | Spray that hits | Height in disc radii, half and nine tenths are below | Particles on far orbits afterwards |
|---|---:|---:|---:|
| Today: none | 0% | 0.46 and 1.66 | 100% |
| 0.1 | 69% | 0.17 and 0.95 | 97% |
| 0.5 | 91% | 0.01 and 0.19 | 87% |
| 1.5 | 94% | 0.004 and 0.07 | 84% |

*Far* means that the orbit's size is outside 0.5 to 0.9. So the ring takes the height from the explosion. Nearly as many particles as today still end up on far orbits, only flatter ones. The heaviest moon gives nearly the same shares: 68, 91 and 95%.

Thinner than 0.1, the share falls quickly: 47% at 0.07, 36% at 0.05 and 24% at 0.03. A slider that is to stop *half* of the spray, as the draft promised for 0.1, would start between 0.07 and 0.08.

## What the kernel has to keep to

Share that hits, in %. Usual is cells of 0.05 disc radii, steps in which the ring flows past by 0.03, a layer of 0.04, 30% of the speed kept.

| | 0.1 | 0.5 | 1.5 |
|---|---:|---:|---:|
| Usual | 61 | 89 | 93 |
| Another seed | 61 | 89 | 93 |
| Steps half as long | 60 | 88 | 92 |
| Steps of 0.1 | 57 | 90 | 95 |
| Steps of 0.2 | 54 | 87 | 93 |
| Cells of 0.025 | 65 | 93 | 96 |
| Cells of 0.1 | 54 | 82 | 88 |
| Layer half as thick | 57 | 84 | 89 |
| Layer twice as thick | 57 | 92 | 95 |
| 10% of the speed kept | 68 | 94 | 96 |
| 60% of the speed kept | 49 | 81 | 86 |
| As many particles as 1 million has (usual 2,000 per square, here 370) | 57 | 88 | 92 |
| The same with steps of 0.1 | 54 | 88 | 92 |

- **The cells are part of the rule.** The spray leaves the layer again within about its thickness, so narrower cells always show a little more. They must be equally large at 1 and at 50 million, or the same throw would look different. That works: with less than one particle in a cell the average is still right.
- **20 short steps to one of the ring's are enough** for the share (steps of 0.1), at any density. The draft thought of 22 to 73. In dense rings fewer particles are then knocked on: 0.54 instead of 0.83 for each that splashed at 1.5, and 0.43 instead of 0.56 at 0.5. With steps of 0.05 it is 0.69 and 0.51.
- **Only what a splash has touched can meet others.** Two untouched particles never do, so without a splash not a bit changes, and there is nothing to see at the edge of the region.

## What it does not show

Whether real ice would do this: it would not. Spray that comes down later still passes through the ring. The moon is not slowed down. Meetings are looked for up to six disc radii from the moon; the kernel's zone will be smaller. The ring's thickness here is a 25th of the disc's radius, far more than a real one's.

**Reproduce.** `cargo run --release -p cosmos-reference --example splash_contacts -- limit`, then `settings 2000`, `fewer`, `throw 3000`: 2 to 10 minutes each. For the picture `-- picture 0.1 DIR/d0.1.bin` and so on, then `python research/notes/splash-contacts-picture.py DIR OUT.png 0 0.1 0.7`. The first trial is [splash-contacts.py](splash-contacts.py).
