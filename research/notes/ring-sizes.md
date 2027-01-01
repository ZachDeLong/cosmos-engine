# Pieces of many sizes in the ring close up

29 December 2026 · Claude · `claude/ring-sizes`, from `claude/v0.5` 0a21182f · follows [the proposal](../../docs/RING-SIZES.md) and [ring-pieces.md](ring-pieces.md) · the run is compared with REBOUND in [EXP-061](../../docs/validation/ring-sizes-protocol.md)

**Question.** Can the ring patch run with pieces from 1 to 5 or 1 to 10 times the smallest at the price of today's, and does the close-up then look like ice of every size and not like a tray of equal potatoes?

Sections 1 to 3 were written before any picture was looked at and before the run was compared with anything. They were committed after one first look at two pictures, unchanged. The bounds do not move.

## 1. What is known

[ring-pieces.md](ring-pieces.md) has the facts on shape, colour and light. New here:

| What | Number | Source |
|---|---|---|
| Smallest free pieces | a few mm in the C ring and the outer A ring, but as large as 30 cm in the B ring and the inner A ring | French and Nicholson 2000 and others, in [Miller et al. 2023](https://arxiv.org/abs/2311.17344), read |
| Largest | 2 to 20 m, index 2.7 to 3.2 | same |
| Free dust | next to none. The rings are as thick in ultraviolet as in near infrared, so grains of a micron are missing. They are seen in the spokes only | [Harbison et al. 2013](https://arxiv.org/abs/1312.2927), read |
| Where the fine stuff is | on the pieces: frost grains of tens of µm to 0.1 mm, grit up to about 1 cm | Miller et al. 2023; [Morishima et al. 2012](https://arxiv.org/abs/1209.3797), read |
| Small pieces against large ones | the smallest fill a layer several times thicker than the largest | [Salo and Karjalainen 2003](https://www.oulu.fi/astronomy/planetary_ring_simulations/RING_SIMU/salo2003_icarus164.pdf), read |
| Speeds | the ratio of speeds stays under about 5, whatever the masses | [Salo 1992](https://doi.org/10.1017/S0074180900090999), abstract |
| How much one piece differs from the next in brightness | **not measured.** Parts of the B ring send back 0.45 to 0.75 of the light they get | Ciarniello et al. 2019, in Miller et al. 2023, figure |

In the B ring, where this place is, 30 cm to a few metres is a range of about ten. **So 1 to 10 is close to what is really there**, and 1 to 5 is half of it. Haze between the pieces would be wrong. Fine grain belongs on them.

## 2. How it is done

- **Sizes.** As many of radius a as a^-3, from the smallest to `ratio` times that. The unit of length is the root mean square radius, so depth and the side of the patch mean what they meant. For 1 to 5: 0.55 to 2.73. For 1 to 10: 0.46 to 4.64. Mass goes with a³. The ring is then 1.36 and 1.80 times as heavy for the same depth, and clumps are that much further apart.
- **The radius is worked out from a piece's number** and stored nowhere. Any run of numbers has the same mix, which the picture far away relies on.
- **Contacts.** One table of cells, six of the smallest radii wide. Each piece looks as far as the largest one could touch it from. The push is shared by mass.
- **One size stays what the mode opens with,** and its kernels are the old ones.
- **Picture.** 32 lumps in six kinds: slabs, splinters, broken blocks, worn ones, blocks that lost a large piece, heaps of smaller blocks. Large pieces are more often heaps. Grains of frost have one size on all of them, so they are finer against a large one. Brightness differs by up to a quarter either way, which is the spread between parts of the B ring and a guess for single pieces.
- **No free dust.**

## 3. What must hold in the picture

In radii of the piece itself, or the mean of the two that meet. The letters follow ring-pieces.md.

| | Bound | Why this much |
|---|---|---|
| **S1** Surface | between 0.76 and 1.16, every lump | as before |
| **S2** Pairs more than 0.32 apart | never touch on the screen | as before |
| **S3** Pairs that touch in the run | gap at most 0.48, half of them at most 0.12 | as before |
| **S4** Area on the screen | that of the sphere within 3% | as before |
| **S5** Outline | uneven by 9% or more (7.6% before) | the shapes have to differ more |
| **S6** Narrow over wide | one piece in ten under 0.72 | flat and long ones that one can tell |
| **C1** Colour | as before | |
| **C2** Difference between pieces | brightness 8 to 15% root mean square, blue over red at most 3% | an even spread from 0.45 to 0.75 has 14%; for colour nothing supports more |
| **L1, L2, L3, F1** Light of a piece | as before | |
| **F2** The far field | the tests hold as they are, for one size and for 1 to 10 | |
| **M1** Shimmer | at most 1.15 times that of today's lumps at each of five places, for one size and for 1 to 10 | |
| **T1** Card time at 2560x1440, 60,000 pieces, RTX 5060 Ti | at most 1.0 ms more than today, five places, for one size and for 1 to 10 | |
| **T2** 60 pictures a second | at 60,000 with 1 to 10 | the task |
| **P1** The run with one size | same bits as before | the task |

## 4. The trial of the search

[ring-sizes-trial.txt](ring-sizes-trial.txt), `cargo run --release -p cosmos-gpu --example patch_sizes`. The rule from the proposal: stop if a step takes more than twice as long as today. One million pieces, depth 0.5, milliseconds on an RTX 5060 Ti, the search alone; today 0.127.

| | Even patch | Clumped |
|---|---|---|
| 1 to 5, one table with fine cells | 0.18 to 0.21 | 0.32 to 0.33 |
| 1 to 5, two tables | 0.19 | 0.30 |
| 1 to 10, one table | 0.30 | 0.50 |
| 1 to 10, two tables | 0.27 | 0.32 |
| 1 to 20, one table | 0.51 | 0.90 |

The rest of a step without gravity takes about 0.44 ms and does not change. So a whole step takes 1.1 to 1.35 times as long for 1 to 5 and 1.3 to 1.65 times for 1 to 10 (sum), and less than that with gravity. **The rule is met with one table.** Two would pay from 1 to 10 on, in clumps, and are left out. The clumped patch was held against an even one of equal pieces, which is unfair to it. All ways found the same contacts.
