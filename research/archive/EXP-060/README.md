# EXP-060 · Raw data

What the files of each run hold. The results are in [black-hole-spin-final.md](../../../docs/validation/black-hole-spin-final.md), the protocol in [black-hole-spin-protocol.md](../../../docs/validation/black-hole-spin-protocol.md). No gate was moved after a run. `black-hole-spin.md` is the report as it stood after run 3. It is kept as it was, and its verdict was premature.

## Runs

| Folder | Program from | Parts | What changed before it | What failed |
|---|---|---|---|---|
| `run1` | 44247c6 | all, RTX | | L1, L2: not a number. V1 twice: 24.9 and 35.2 ms |
| `run2` | between c1df1f0 and 8c4fd19, never committed | processor | Steps 1.5 times as long, the ring finder mended | B8. C4 close |
| `run3` | 8c4fd19 | all, RTX | Steps 1.3 times as long, the usual length within two horizons, four more rays instead of seven, the disc painted only when it changed | None of the 42. But a dark line was in the pictures |
| `run3-builtin` | the same | card, built-in graphics | | V1, which does not count there |
| `run3-seams` | the shader of 8c4fd19, the program of f97da0f | card, built-in graphics | The new check X1, on the old shader | X1: 48 steps |
| `run4`, `run4-builtin` | d6263d4 | processor; card, built-in graphics | Behind the fading edge the light goes on | V1, which does not count there. Not run on the RTX: run 5 took its place in the queue |
| `run5`, `run5-builtin` | d8188fc | processor; card, built-in graphics | The camera, after the light. The check X1 | X1: 27 steps. V1, which does not count there. Not run on the RTX, for the same reason |
| `run6`, `run6-builtin` | f97da0f | processor; card, built-in graphics | The extra rays of a pixel no longer fade by themselves | V1, which does not count there. It waited for the RTX when the app was restarted, and never ran there |
| `run7`, `run7-builtin` | 8b69db3 | all, RTX; card, built-in graphics | The camera with the contrast of slide film and the glare of an eye | None of the 42, and X1 passes with 2 steps. V1 on the built-in graphics, which does not count there |

The protocol asks for V1, the speed, only on the RTX 5060 Ti. Runs 1 and 4 to 7 were built from their commits. Run 3 was built four minutes before its commit, from the same files.

## Files

Lengths are in GM/c², times in GM/c³, angles in radians unless the name says otherwise. `.gz` is gzip.

| File | One line is |
|---|---|
| `rays.csv`, `card.csv`, `falls-rays.csv` | A ray against the reference: who traced it, the view, where the reference says it ends, whether it lies within a pixel of an edge, then what is off: `pixels` of a picture of 1440 lines, `shift` as a share, `r` as a share, `when`, `slant` |
| `views.csv` | An eye of `rays.csv`: spin, place, speed against one that hovers, half the height of the picture as a tangent |
| `circles.jsonl` | Circles of light, last stable circles and bending, known and found |
| `heat.jsonl` | Page and Thorne's heat by our formula and by their integral, and the efficiencies |
| `rings.jsonl`, `lines.csv` | Least and most shift of a ring, and line shapes, for the table of RELLINE |
| `film.jsonl` | Caustics, speeds and the black share of the sky for the paper about the film |
| `falls.jsonl` | A falling eye: from where to where, and how far off |
| `gyoto-rays.csv` | A pixel of GYOTO's three pictures, by the reference and by the shader in f32 |
| `still.csv` | Without spin: rays against those of the trial |
| `shadow.jsonl` | A picture of the shadow: wrong pixels, and how far the farthest is from Bardeen's outline |
| `colours.csv` | A pixel of the bare picture, before any camera, and what the reference says of its ray |
| `seams.jsonl` | Post hoc, from run 5 on: how much darker a pixel is than both its neighbours above and below, in steps of 255 of the bare picture |
| `pace.csv` | A view: the middle time and the ninth of ten, in ms, with everything that the window draws but its panel |
| `card.txt` | Which card it was |
| `verdicts.txt` | What `scripts/exp060_judge.py` said |

The processor's files (`rays.csv` to `views.csv`) are the same bytes in runs 3 to 7, so only runs 1 to 3 and 7 keep them.

`gyoto/` holds the three pictures of GYOTO 2.0.2 and the scenes it wrote with them. `gyoto-run.sh` made them.

## Not kept here

- The table `rel_table_v0.5a.fits` of RELLINE (52 MB), sha256 `0f9192ceecd6e2e0394d0709386ec741db7f53d4c3536620695e911ec8f70dcf`. Packed as it comes: `a41bc29ee8cd96ca94aae40e79c19d71f5c6270b43bb074e61bfc1ada2f12316`. Its page states no licence that I found, so it is cited only.
- GYOTO (GPL). It was unpacked and run, not linked, and none of its code is here.

The CIE's curves are in `crates/cosmos-viewer/assets/` (CC BY-SA 4.0).

## Machine

RTX 5060 Ti (Vulkan, driver 621.47) and the graphics built into a Ryzen 7 9700X, Windows 11, Rust 1.100.1, 23 December 2026. Other programs used the built-in graphics during most runs.
