# EXP-060 · The light around the spinning black hole: results

**Verdict: all 42 gates pass on the third run.** The first two failed some, and both are kept. The window may say *worked out, and checked*. It says so for Kerr's equations and an ideal thin disc, not for what a real hole looks like.

- Protocol, committed before the first run: [black-hole-spin-protocol.md](black-hole-spin-protocol.md) (44247c6)
- Raw data, verdicts of each run and how GYOTO was run: [research/archive/EXP-060](../../research/archive/EXP-060/)
- RTX 5060 Ti (driver 621.47) and the graphics built into a Ryzen 7 9700X, Rust 1.100.1, 23 December 2026

## Against what

| | Found | Allowed |
|---|---:|---:|
| **Reference**, 9,600 rays of the card, 24 eyes | 0 end elsewhere | 0 |
| Places on disc and sky | 0.002 pixels (half), 0.02 (99%) | 0.05, 0.5 |
| Shift of the light, 99% | 0.0002% | 0.25% |
| **Bardeen's outline of the shadow**, 48 pictures of 1,200² | 48 wrong pixels of 69 million, none farther than 0.001 pixels from the line | 0.71 |
| **Circle of light**, both ways, six spins | 5·10⁻⁸ | 10⁻⁴ |
| **Last stable circle**, both ways | 5·10⁻¹² | 10⁻⁶ |
| **Bending** in the plane, six distances, both ways | 4·10⁻⁵ | 5·10⁻⁵ |
| **Page and Thorne's heat** against their integral | 10⁻¹⁰ | 0.1% |
| **Thorne 1974**, bound on the last circle, spin 0, 0.9978, 0.9982 | 5.72%, 31.8%, 32.4% | his 5.72, 31.8, 32.4 |
| What of it gets away from the hole | 5.69%, 30.2%, 30.8% | his 5.70, 30.2, 30.8 |
| **GYOTO**, 12,288 pixels, three spins | 0 meet something else. Shift off by 4·10⁻⁶ at 99% | 0.5%, 10⁻³ |
| **RELLINE's table**, 24 rings, least and most shift | 10⁻⁵ (half), 2.5·10⁻⁵ (most) | 0.1%, 0.5% |
| Six line shapes, largest gap of the running sums | 0.0002 to 0.006 | 0.01 |
| **The film's paper**: first caustic, 0.45° | 0.42° × 0.45° | ± 0.05 |
| Second caustic, 263° × 72° | 263.0° × 71.8° | ± 2, ± 1 |
| Speeds at 2.60 GM/c² | −0.5464, −0.8133 | −0.546, −0.813 |
| **Colours** of 2,119 pixels, summed up anew in Python | 0.5 of 255 steps (half), 1.0 (99%) | 1, 2 |
| **Falling eye**, to 0.44 of the horizon's radius, 2,400 rays | 0 end elsewhere. 0.07 pixels at 95% | 0, 0.5 |
| **Spin 0** against the trial's rays | 0.0004 pixels | 0.01 |
| **Speed**, hardest of 49 views, 2560 × 1440, one look | 9.0 ms accurate, 13.5 ms movie | 16.6 |

The third caustics, which nobody asked for: seen from 2.60 GM/c² the second goes 1.01 times around the sky and the third 6.3 times. The paper says "one full circuit" and "more than six".

## The three runs

| Run | What was new | Failed |
|---|---|---|
| 1, at 44247c6 | | **L1, L2:** not a number. My ring finder took light through the gap inside the disc for light from outside. **V1:** 24.9 and 35.2 ms |
| 2, processor only | Steps 1.5 times as long, the finder mended | **B8:** three rays of an eye deep inside end elsewhere. **C4:** close, 6.3·10⁻⁵ |
| 3, at 8c4fd19 | Steps 1.3 times as long, the usual length within two horizons, four more rays at the shadow's edge instead of seven, the disc painted only when it changed | none |

So accuracy and speed did fight. With the usual steps the card is off by 0.0008 pixels (half), with 1.3 by 0.0018, with 1.5 by 0.003 but wrong in places. The seven rays at the edge cost more time than the length of the steps.

**Deviations.** The finder's repair came after run 1. It changes no gate and no picture. The protocol asked for falls to between 0.2 and 0.95 of the way to the inner horizon: two of the twenty eyes were thrown outwards and never fell. On the built-in graphics all other gates of the card pass, but its times are worthless, since another program was using it: 27 to 49 ms for 1024 × 576. Alone it took 16 to 21 ms in the pilot. In the movie look's hardest view one frame in ten took more than 19.9 ms. One of the 2,119 pixels is off by 58 steps: it lies in the last pixel of the disc's outer edge, which has been made to fade since run 1.

## What does not agree, and was not gated

- **How often a star is seen beside the shadow.** The paper argues for 3 pictures between the first and the second critical curve and 8 between the second and the third. The sky turns 1.6 and 5.9 times there, so I count 2 and 6. The paper calls its argument not fully rigorous. The widths of its caustics fit my numbers, not its count.
- **How much the film's disc is shifted.** The paper says factors of order 1.5 and 0.4, from a speed of 0.55 c. Gas on a true circle at the disc's inner edge of 9.26 GM/c² goes at 0.35 c. That gives 1.31 and 0.62.
- **An efficiency of 32% with the swallowed light counted,** as my brief had it, is not in Thorne: 32% is without it, 30% with it.

## Limits

Two cards. GYOTO, RELLINE and the paper are other people's work, but I made the comparisons. Nobody who knows the field has looked at this. Thorne's and the paper's numbers were known from the pilot. The reference and the shader come from the same author, though they share no equation, no coordinates and no method. The falling star is not part of this study: `hole_tests.rs` holds its orbits against the reference (0.0002 GM/c² in the middle, 0.014 at most, as the card counts), its shift against four-vectors (15 digits), and each piece's place in the picture against a ray (0.003 pixels in the middle, 1.1 at 99%).
