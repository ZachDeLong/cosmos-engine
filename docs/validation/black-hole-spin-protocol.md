# EXP-060 · Is the light around the spinning black hole right?

Tier 3, preregistered. First of at most three studies on this question. Written on 23 December 2026 after a pilot and before the final run.

## Question and prediction

The window `--black-hole` is to say on screen that the way of light, its colour and brightness and the disc's heat are **worked out and checked**. This study decides whether it may.

**Claim.** For spins from 0 to 0.998, the shader puts light where Einstein's equations put it to less than half a pixel of a picture 1440 lines high, shifts its frequency right to 0.25%, and shows the brightness and colour of a thin disc after Page and Thorne 1974 to two of 255 steps. An eye may hover, move or fall, also through the horizon.

I expect all gates to pass: the pilot passed them. The affected decision is ADR-060.

## Earlier work

Searched the catalog, `docs/validation/` and `research/notes/` for *black hole*, *geodesic*, *Kerr*, *light*, *lens*, *disc*. Found: [the trial's note](../../research/notes/black-hole.md) (no spin, exploratory). Its own numbers are in `ray.rs` and serve here as gate T1. Nothing on gates of this kind.

**The pilot** used the fixtures marked *pilot* in `examples/hole_proof`: spins 0, 0.3, 0.6, 0.9, 0.998, other tilts, places and seeds. It found and removed three faults: a kink in the sums for time and drag where a ray turns around, steps too long deep inside the horizon, and a judge that counted one factor too many in the line shapes. The gates below come from what can be seen, not from the pilot's results, which are far below most of them.

**Not blind:** Thorne's table and the paper about the film have few numbers. The pilot saw all of them. For H2, H3 and F1 to F5 the final run repeats the pilot with finer sampling and proves no more than that.

## Fixture and controls

**Candidate.** `shaders/cosmos-hole/src/kerr.rs`: Kerr's separated equations for 1/r and a direction, fourth-order steps, f32. Measured three ways: on the card (`probe_fs`, the same function as the picture), and the same file on the processor in f32 and f64.

**Reference.** `crates/cosmos-reference/src/kerr.rs`: Hamilton's equations in the Cartesian coordinates of Kerr and Schild, f64, Bulirsch and Stoer with a bound of 10⁻¹² a step. It shares no code and no form of the equations with the candidate. Energy, angular momentum, Carter's constant and the momentum's length are watched, not used.

**Outside witnesses.**

| | What it gives | Whose |
|---|---|---|
| [GYOTO 2.0.2](https://github.com/gyoto/Gyoto), from Ubuntu, unchanged | Shift and radius for each pixel of a disc after Page and Thorne | Vincent, Paumard and others, GPL |
| [`rel_table_v0.5a.fits`](https://www.sternwarte.uni-erlangen.de/~dauser/research/relxill/) | Least and most shift of rings, line shapes | [Dauser and others 2010](https://arxiv.org/abs/1007.4937) |
| [Thorne 1974](https://ui.adsabs.harvard.edu/abs/1974ApJ...191..507T), table 1 | Efficiency, with and without the light that falls in | |
| [James, von Tunzelmann, Franklin and Thorne 2015](https://arxiv.org/abs/1502.03808) | Caustics, speeds, the share of the sky that is black | the film's program |
| Bardeen's outline of the shadow, as in [Perlick and Tsupko 2022](https://arxiv.org/abs/2105.07101), equations 56 to 58 | Every pixel of the shadow | |
| [The CIE's curves](https://doi.org/10.25039/CIE.DS.xvudnb9b), 1 nm | Colour and brightness, summed up anew in Python | |

**Final fixtures** (`final` in `hole_proof`, never run before this commit): spins 0, 0.2, 0.5, 0.8, 0.95, 0.998. Tilts 12, 47, 73, 88 degrees. 60 eyes by chance for the processor and 24 for the card, from 1.05 horizons to 500 GM/c², half of them moving at up to 0.9 of the speed of light. 20 falls to between 0.2 and 0.95 of the way down to the inner horizon. GYOTO: spin 0, 0.75 and 0.998 from 100 GM/c² at 50, 75 and 85 degrees. Rings of the table: spins 0, 0.45, 0.804, 0.967 and twice 0.9982. Seeds 6060 to 6068.

Pixels are those of a picture 1440 lines high. How far a place is off is turned into pixels by how the place changes from one pixel to the next. *At an edge*: the ray or one half a pixel away ends in another kind of place. There no single ray says what a pixel shows, and position errors are not counted.

## Criteria fixed before the run

| ID | What | Pass | Close | Why this bound |
|---|---|---|---|---|
| R1 | Reference: change of its constants along a ray | 10⁻⁷ | 10⁻⁶ | A thousandth of what B5 allows |
| R2 | Reference: pixels moved by steps a hundred times looser | 0.001 | 0.01 | It must be sharper than what it judges |
| B1 | Candidate in f64 with short steps, pixels, 99% | 0.001 | 0.01 | The equations themselves are right, apart from step and rounding |
| B2 | Card: rays that end elsewhere, not at an edge | 0 | 2 | A wrong pixel in the open is seen |
| B3 | Card: pixels off, median | 0.05 | 0.1 | Too small to be seen even in motion |
| B4 | Card: pixels off, 99% | 0.5 | 1 | Half a pixel stays in its pixel |
| B5 | Card: shift off, 99% | 0.25% | 0.5% | At 3,000 K visible light grows as the 9th power of the shift: 2%, about what an eye can tell |
| B6 | Card: time off, 99%, GM/c³ | 0.1 | 0.5 | The gas at the inner edge goes 0.4 degrees in that time at spin 0 |
| B7 | A falling eye's place off, GM/c² | 0.001 | 0.01 | As B4, for something 1 GM/c² away |
| B8 | A falling eye: rays that end elsewhere, not at an edge | 0 | 2 | As B2 |
| B9 | A falling eye: pixels off, 95% | 0.5 | 1 | As B4, looser: deep inside folds are close together |
| S1 | Shadow on the card: farthest wrong pixel from Bardeen's outline, of 48 pictures | 0.71 | 1 | The farthest that a pixel's middle can be from a line through it |
| S2 | Shadow: radius of its area | 0.1% | 0.3% | Half a pixel of 500 |
| C1 | Circle of light, both ways, f32 | 10⁻⁴ | 10⁻³ | The card's own rounding, a few steps on |
| C2 | The same, f64 | 10⁻⁶ | 10⁻⁵ | |
| C3 | Last stable circle, both ways: formula against the metric | 10⁻⁶ | 10⁻⁵ | It is where the disc begins |
| C4 | Bending in the plane, f32: the angle, or ten times the share by which l would be off | 5·10⁻⁵ | 2·10⁻⁴ | A tenth of a pixel. Near the circle of light an angle says nothing |
| C5 | Bending, f64 with short steps | 10⁻⁶ | 10⁻⁵ | |
| H1 | The disc's heat: formula against the integral | 0.1% | 1% | 1% of brightness is about what an eye can tell |
| H2 | Efficiency without what is swallowed, against Thorne | 0.0006 | 0.002 | Rounding of his table |
| H3 | Efficiency with it | 0.002 | 0.005 | Two units of his last digit, his sums are of 1974 |
| T1 | Spin 0: pixels off from the trial's rays | 0.01 | 0.1 | It has to be the same picture |
| L1, L2 | Rings: least and most shift against the table, median and most | 0.1%, 0.5% | 0.5%, 2% | As B5 |
| L3 | Line shapes: largest gap between the two running sums, each of six | 0.01 | 0.03 | Dauser and others show differences between programs of a few percent |
| G1 | GYOTO: share of rays that meet something else | 0.5% | 1% | About the share of pixels at edges |
| G2, G3 | GYOTO: shift off, 99%, by the reference and by the shader in f32 | 0.1% | 0.5% | As B5 |
| F1 | First caustic from 6.03 GM/c² at spin 0.999: widths off from 0.45° | 0.05 | 0.1 | The paper's last digit |
| F2, F3 | Second caustic: off from 263° and from 72° | 2, 1 | 5, 3 | The same |
| F4 | Speeds at 2.60: off from −0.546 and −0.813 | 0.0006 | 0.002 | The same |
| F5 | An eye that stands still there sees more than half of the sky black | yes | within 2% | The paper: "somewhat more than half" |
| P1, P2 | Colours: steps of 255 off, median and 99% | 1, 2 | 2, 4 | One step is below what a screen shows |
| V1 | A frame at 2560 × 1440 on the RTX 5060 Ti in the hardest view, each look, ms | 16.6 | 20 | 60 a second |

**Cases allowed to fail:** none beyond what a gate itself allows, because each stands for something a player would see. With no true error every gate reads 0, apart from rounding, and the reference meets all that apply to it.

**Reported, not gated:** how often a star is seen between critical curves. The paper argues for 3 and 8 and calls the argument not fully rigorous. The pilot counts 1.6 and 5.9 turns of the sky there. Also the shifts of the film's disc: the paper says "of order" 1.5 and 0.4 from a speed of 0.55 c. The pilot has 1.31 and 0.62, because gas on a true circle at 9.26 GM/c² goes at 0.35 c.

**Consequences.** All pass: the texts may say *checked*. Close: Zach decides, and the text names it. Fail: the text does not claim it until it is mended and measured again. If R1 or R2 fails, everything that uses the reference is inconclusive. If a witness cannot be run, its gates are open, not passed.

**Afterwards.** Any later change to `shaders/cosmos-hole` or to `hole_eye.rs` repeats the whole final run with the same gates. All runs are kept. A ray that is not a number counts as one that ends elsewhere. Budget: 20 minutes of the RTX.

## Reproduction and reporting

```sh
cargo run --release -p cosmos-viewer --example hole_proof -- target/exp060 final
bash research/archive/EXP-060/gyoto-run.sh ...    # once for each line of its table
python scripts/exp060_judge.py target/exp060 --relline rel_table_v0.5a.fits --cie CIE_xyz_1931_2deg.csv
```

The card's parts run on the RTX 5060 Ti and once more, without V1, on the graphics built into the Ryzen 7 9700X. Results go to `docs/validation/black-hole-spin.md`, raw files to `research/archive/EXP-060/`. The table of RELLINE (52 MB) is cited by its checksum and not kept. No person who knows the field has reviewed this. GYOTO, RELLINE and the paper are outside code and outside numbers, but I compared them myself.
