# EXP-060 · The light around the spinning black hole: final results

**Verdict: all 42 registered gates pass on the seventh run, and so does the one that was added later.** Run 3 passed the 42 too and still had a fault that anybody could see. So the window may say *worked out, and checked*. It says so for Kerr's equations and an ideal thin disc, not for what a real hole looks like.

- Protocol, committed before the first run: [black-hole-spin-protocol.md](black-hole-spin-protocol.md) (44247c6). **No gate was moved after a run.** One check was added after run 3, X1. It is post hoc and labelled so.
- Raw data and verdicts of all seven runs: [research/archive/EXP-060](../../research/archive/EXP-060/README.md)
- The report as it stood after run 3: [black-hole-spin.md](black-hole-spin.md). It is kept as it was. Its verdict came too early.
- RTX 5060 Ti (driver 621.47) and the graphics built into a Ryzen 7 9700X, Rust 1.100.1, 23 December 2026

## A fault that 42 gates did not see

Run 3 passed every gate. Then I looked at the pictures: where the disc's near edge covers its own lower image there was a thin dark line, up to 48 of 255 steps too dark. In the accurate look a ray stopped at the edge that fades, so black showed through instead of the image behind it. No gate had asked what a pixel shows where one image covers another. The gates for colour, P1 and P2, sample single pixels and allow one in a hundred to be off.

So the check X1 was added: how much darker is a pixel than both four above it and four below it, in twelve pictures of the disc seen flat? Run 3's shader fails it with 48 steps. The first repair passed my own test and failed X1 with 27: each extra ray of a pixel still faded by itself. The second repair passes. **Numbers do not replace looking.**

## Against what

Run 7, all parts, from commit 8b69db3.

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
| **Speed**, hardest of 49 views, 2560 × 1440, one look, with the camera | 8.3 ms accurate, 12.0 ms movie | 16.6 |
| *Post hoc:* **no dark line**, 12 pictures | 2 of 255 steps | 3 |

## The seven runs

| Run | Shader of | Why it was needed | What failed |
|---|---|---|---|
| 1 | 44247c6 | The first after the protocol | **L1, L2:** not a number. The ring finder of the measuring program took light through the gap inside the disc for light from outside. **V1:** 24.9 and 35.2 ms |
| 2, processor | not committed | Steps 1.5 times as long, for speed. The finder mended | **B8:** three rays of an eye deep inside end elsewhere. **C4:** close, 6.3·10⁻⁵ |
| 3 | 8c4fd19 | Steps 1.3 times as long, the usual length within two horizons, four more rays at the shadow's edge instead of seven, the disc painted only when it changed | None of the 42. The dark line was in the pictures |
| 4, processor and built-in | d6263d4 | The first repair of the dark line | None that counts. X1 did not exist yet |
| 5, processor and built-in | d8188fc | The first camera, and X1 | **X1:** 27 steps |
| 6, processor and built-in | f97da0f | The second repair | None that counts |
| **7** | **8b69db3** | The camera as it is now. The protocol asks for the whole run after any change to the shader | None |

Runs 4 to 6 never got to the RTX: each was overtaken by the next change while it waited for the card, and the last wait ended when the app was restarted. So only runs 1, 3 and 7 are complete. The processor's part gave the same bytes in runs 3 to 7, because the way of light did not change after run 3.

**V1 does not count on built-in graphics.** The protocol asks for it on the RTX only.

## The camera has no part in this

The accurate look goes through a camera: exposure, contrast, a shoulder and glare ([what each does](../BLACK-HOLE.md#1-what-you-see)). It comes after the light. The gates measure what the card worked out for a ray (B, G, S, T), or the bare picture (P1, P2, X1). A test holds that the values on the card are the same bits with the camera on and off, and another that the glare falls as Stiles and Holladay's formula, to 8% between 2.6 and 8.7 degrees. Only the speed, V1, is measured with the camera on, as in the window.

After run 7 the camera's meter was changed: the brightest 2% of the disc in sight no longer count. That is a line of the program that runs on the processor and not a part of the shader, and the bare picture does not use it. With the changed program the card's part wrote the same bytes as in run 7, on the built-in graphics: rays, outlines, colours and seams.

The same place left and right of the hole at spin 0.6 is 3.1 times as bright on the side that comes towards us, in the bare picture. Through the camera it is 2.9 times.

## Deviations

- The ring finder was mended after run 1. That changes no gate and no picture.
- The protocol asked for 20 falls to between 0.2 and 0.95 of the way to the inner horizon. Two of the twenty eyes were thrown outwards and never fell.
- GYOTO's three pictures were made once, for run 1. The scenes are the same, and none of our code is in them. Every run compares its own rays with them.
- Other programs used the built-in graphics during most runs, so its times say little.
- One of the 2,119 pixels for the colours is off by 58 steps, as in the runs before. It lies in the last pixel of the disc's outer edge, which has been made to fade since run 1.
- In the movie look's hardest view one frame in ten took more than 14.8 ms.

## What does not agree, and was not gated

- **How often a star is seen beside the shadow.** The paper about the film argues for 3 pictures between the first and the second critical curve and 8 between the second and the third. The sky turns 1.6 and 5.9 times there, so I count 2 and 6. The paper calls its argument not fully rigorous. The widths of its caustics fit my numbers, not its count.
- **How much the film's disc is shifted.** The paper says factors of order 1.5 and 0.4, from a speed of 0.55 c. Gas on a true circle at the disc's inner edge of 9.26 GM/c² goes at 0.35 c. That gives 1.31 and 0.62.
- **An efficiency of 32% with the swallowed light counted** is not in Thorne: 32% is without it, 30% with it.

## Limits

Two cards. GYOTO, RELLINE and the paper are other people's work, but I made the comparisons. Nobody who knows the field has looked at this. Thorne's and the paper's numbers were known from the pilot. The reference and the shader come from the same author, though they share no equation, no coordinates and no method. X1 looks for one kind of fault. A fault that no gate asks for may still be there. The falling star is not part of this study: `hole_tests.rs` holds it.
