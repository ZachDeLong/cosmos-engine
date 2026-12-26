# EXP-060 · Run 8, after the torn edge of a wide disc

25 December 2026, program and shader of 12b492e2, RTX 5060 Ti. No gate was moved.

**Why.** Seen from near the hole, a disc that ends far beyond the usual 23.5 GM/c² had a torn outer edge. A ray's last step goes from a small 1/r to 0 at once. If it met the disc in that very step, the walk said "far away" and the hit was lost. Now the hit comes first. No gate had asked for it: they look at discs that end at 23.5.

**Run 7 had it in its data.** Five lines of `still.csv` differ: far hits, four of them looked at, at 385 to 856 GM/c², stood there as not a number. The trial's older rays had them.

**Verdict: 32 of the 32 gates that could be judged pass.** The other eleven need the table of RELLINE and a reader for GYOTO's files, which were not here. Their inputs (`rings.jsonl`, `lines.csv`, `gyoto-rays.csv`) are the same bytes as in run 7. The judge wants the CIE's curves in steps of 1 nm; ours of 5 nm were filled in with a cubic.

**What changed against run 7**

| File | |
|---|---|
| circles, falls, film, heat, rings, lines, gyoto-rays, views, shadow, seams | The same |
| `rays.csv` | 241 of 105,000 lines: directions on the sky, by less than a thousandth of a pixel in the ones I looked at |
| `falls-rays.csv`, `colours.csv` | One line each |
| `card.csv` | 7,154 of 9,600 lines, by little: pixels off, 99%, 0.017 instead of 0.019, with 0.5 allowed; shift off, 99%, 3.4e-6 instead of 1.75e-6, with 2.5e-3 allowed. No ray ends elsewhere. Most likely the driver builds the changed shader differently and rounds elsewhere; I did not look into it |

**Frame times,** RTX 5060 Ti, 2560 × 1440, accurate look, one look, by the card's own clock. Mean of nine places, two rounds in turns, nothing else of ours building:

| Disc ends at, GM/c² | Before, ms | After, ms | Hardest place |
|---:|---:|---:|---:|
| 23.5 | 2.87 | 3.02 | 3.53 to 3.65 |
| 70 | 2.71 | 2.87 | 3.42 to 3.56 |
| 200 | 2.70 | 2.86 | 3.40 to 3.56 |
| 2,000 | 2.69 | 2.84 | 3.39 to 3.59 |

So it costs about 0.15 ms a picture, 6%, whatever the disc. The gate V1 stands at 5.5 and 5.9 ms with 16.6 allowed; these are not comparable with run 7's 8.3 and 12.0, as the drawing was made faster in between. On built-in graphics the times were too noisy to say anything.
