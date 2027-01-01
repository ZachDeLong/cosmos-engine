# Rock, iron and ice that know when they melt and boil

24 December 2026 · Claude · `claude/true-rock`, from 474b1ca · exploratory (Tier 2), no accuracy claim

**Question.** Tillotson's formula, which our crash uses, knows no temperature and no mix of melt and vapour. Can a small table do better, one we may ship and that a graphics card reads quickly?

## What must hold

Written and committed before anything was built or judged. Seen until then: the source tables themselves, their lists of melting and boiling states, and that the lever rule between those lists gives their mixtures back.

The rock is `ANEOS pyrolite` (the Earth's mantle), the iron `ANEOS Fe85Si15`, both by S. T. Stewart; water is `AQUA` (Haldemann et al. 2020). Pure iron goes along to be held against measurements. Range that counts: 0.001 to 20,000 kg/m³, from cold to 500 MJ/kg.

**1. Against the source table,** at its own grid points outside of tension. "Of the scale" is of the pressure plus 1 GPa, for a piece on the card never knows its pressure better than that.
- a. Pressure: 99 of 100 points within 1% of the scale, the worst within 5%.
- b. Thin matter (below 100 kg/m³): pressure itself, 99 of 100 within 5%.
- c. Temperature: 99 of 100 within 2%, the worst within 10%. Speed of sound: 99 of 100 within 5%, where the source gives more than 100 m/s.
- d. Share of vapour within 0.02, of melt within 0.05, in 99 of 100.

**2. No nonsense.** A million points at random, also colder than cold, thinner and denser than the table: pressure never below 0, temperature and sound above 0, all finite. No step: two points a millionth apart never differ in pressure by more than a sound wave explains, tenfold.

**3. Of a piece.** A piece that is pressed from its rest to three times the density and let go again to a thousandth of it, by the table's pressure alone, keeps the table's entropy to 1%, from cold, warm, molten and hot starts.

**4. Single precision** (the card) against double, over the same table: pressure within 0.1% of the pressure plus 0.01 GPa everywhere.

**5. Measured shocks.** The speed of the shock for a given speed of the matter: pure iron within 3%; rock against measured forsterite and olivine within 5% (it is not the same rock); water within 5%.

**6. Melting and boiling.** The table gives its source's points back to 1%: melting and boiling at 1 bar, critical temperature. Beside them stand the measured ones; where the source itself is off, that is said.

**7. Two blocks that hit** at 4 to 15 km/s: the exact solution conserves mass, momentum and energy across the shock to one part in a billion, and a separate, simple flow program in one dimension comes to the same pressure, density and heat within 1%.

**8. Worlds at rest.** Earth, Mars and Moon: radius within 3%, pressure in the middle within 10% (Moon 20%) of the published values. An icy moon (Ganymede) 4%. A world of five Earth masses against Zeng et al. 2016: 3%. Temperatures are shown, not judged: they hang on the temperature that we choose at the surface.

A miss is said as a miss. Bounds are not moved afterwards.

## What came out

We have four materials that may be shipped with the game, each on a table of 133 to 158 kB: **rock** (the Earth's mantle), **alloy** (iron with silicon, for cores), **iron**, and **water with ice**. They know pressure, speed of sound, temperature, and how much is melted and boiled. The code is `crates/cosmos-rock`; the law that a card runs is `shaders/cosmos-rock/src/law.rs`, one source for f64, f32 and the shader. Nothing in the game or the crash uses them yet.

**Why it is worth it:** in measured shocks with matter faster than 2 km/s, Tillotson's rock carries the shock 9 to 15% too fast on average. The new rock is within 2% on average, and within 3.1% of every one of the 41 points above 5 km/s. For iron the two are about equally good. (Tillotson's olivine starts at 3,500 kg/m³, the measured forsterite at 3,221, our rock at 3,349.)

| | Kept? | |
|---|---|---|
| 1a. Pressure against the source | rock, alloy, iron yes; **water no** | 99 of 100 within 0.3, 0.5 and 0.5%, worst 1.8%. Water 3.5% and 15.6% (1% and 5% allowed): cold pressed ices at 1,100 to 1,500 kg/m³ |
| 1b. Thin matter | **no** | 99 of 100 within 1,552% (rock), 30% (alloy), 50% (iron), 9% (water); 5% allowed. The bad points have pressures of thousandths of a pascal. *Looked at afterwards:* above 100 Pa it is 4.7, 5.0 and 5.5% |
| 1c. Temperature | alloy and iron in 99 of 100 (1.2 and 1.5%); **rock (8.3%) and water (99%) no; the worst point fails in all four** | Cold matter that is strongly pressed: the table says 1 K where the source says 388 K, for there the heat of warmth is a thousandth of the heat of pressing. *Afterwards:* above 500 K 0.9, 1.0 and 1.3%, worst 6.9% |
| 1c. Sound | rock 1.0, alloy 1.5, iron 1.9%: yes; **water 10.7%: no** | single points at the edges of a mixture are off by up to 170% |
| 1d. Vapour and melt | rock, alloy, iron yes; **water's vapour no** (0.057, 0.02 allowed) | vapour within 0.004, 0.008 and 0.011; next to the critical point up to 0.36 |
| 2. No nonsense, no step | yes, after repairs | a million points each. The first runs found steps between columns of different kinds; the table was changed, not the bound |
| 3. A piece keeps its entropy to 1% | **no**: 4 of 16 ways do | 1.0 to 1.4% from 1,200 K; 4 to 7% from cold; alloy at 8,000 K 3.2%; water 3 to 7%, see below |
| 4. f32 against f64 | yes | pressure within 0.007% on the processor and 0.006% on graphics hardware (four million points, none without sense; the AMD graphics built into the processor). The RTX was not free, so it was not run there |
| 5. Iron, 3% | **no**: 57 of 73 points | up to 5.9% too fast. All but 3 of the misses are below 2.5 km/s |
| 5. Rock, 5% | **no**: 71 of 91 points | below 2 km/s 11 to 18% too slow: real olivine stays in its light, stiff crystal for a while, the table's rock does not. Above 2.5 km/s one point misses (6.1%) |
| 5. Water, 5% | **no**: 30 of 31 points | the one is at 32 km/s and over 1,000 GPa (8.9%). Ice at 263 K is within 1.8% of the line of Stewart and Ahrens 2004 |
| 6. Melting, boiling, critical point | yes, within 0.3% | see below |
| 7. Two blocks | yes | jump conditions to 5e-16; the separate flow within 0.01% in pressure and density, 0.9% in heat |
| 8. Worlds | radii yes; **Mars's middle no** | see below |

The table's cut (how many rows and columns, and where) was chosen while looking at the comparison with the source. So 1 says how well the table holds its source, and is no independent proof. 5, 7 and 8 were not used to choose it. But they ran several times while faults were repaired, and one repair of water next to 0 °C was found wrong because its shocks got worse.

**Points at 1 bar.**

| | Melts, table | Measured | Boils, table | Its source | Measured | Critical point |
|---|---|---|---|---|---|---|
| Rock | 2,163 K | mantle rock *begins* to melt at 1,394 K (Hirschmann 2000) | 3,209 K | 3,207 K | not measured; models of forsterite 3,320 to 4,460 K (Stewart et al. 2020) | 6,556 K, 0.23 GPa |
| Alloy | 1,600 K | | 2,760 K | 2,760 K | | 7,279 K, 0.54 GPa |
| Iron | 1,809 K | 1,811 K | 3,138 K | 3,129 K | 3,133 K (JANAF) | 8,876 K, 0.66 GPa |
| Water | 273.16 K | the same | 372.8 K | 372.8 K | the same | 647.1 K |

**The rock melts at one temperature,** like a pure crystal. Real mantle rock melts bit by bit from about 1,400 K on. For the picture that means: lava is drawn too seldom between 1,400 and 2,163 K.

**Worlds.** Cores of alloy. The temperature on top of each layer is our choice.

| | Radius | Published | Pressure in the middle | Published |
|---|---|---|---|---|
| Earth (rock from 1,600 K, core from 4,000 K) | 6,485 km | 6,371 (+1.8%) | 352 GPa | 364 (−3%) |
| Mars, a quarter alloy | 3,367 km | 3,390 (−0.6%) | 48 GPa | 41.6 (**+16%**, Aitta 2018); 37 to 38 (Rivoldini et al. 2011, by a review) |
| Moon, 2% alloy | 1,719 km cold, 1,742 warm | 1,737 (−1.0, +0.3%) | 6.0 and 5.8 GPa | 6.1 (−2, −5%) |
| Ganymede, 45% ice, 45% rock, 10% alloy | 2,617 to 2,631 km | 2,631 (−0.5 to 0%) | 11.7 GPa | not looked up |
| 5 Earths, 32.5% core | 9,915 km | 9,859 (Zeng et al. 2016, +0.6%) | 1,833 GPa | |

Mars: its real core is light and wide, with much sulphur. Ours is too dense, so it is small and presses harder. The game needs a lighter alloy for a true Mars. The middle of the Earth comes to 5,480 K.

**What a hit does,** two equal blocks, exact for the table. "Let go" is after the pressure has fallen to 1 bar:

| Speed | Rock | Alloy | Ice at 263 K |
|---|---|---|---|
| 4 km/s | 53 GPa, 900 K; stays solid | 116 GPa, 1,670 K; solid | 8.5 GPa, 690 K; let go: water, 9% steam |
| 8 km/s | 141 GPa, 2,900 K; solid | 322 GPa, 6,840 K; melted | 28 GPa, 2,100 K; 64% steam |
| 12 km/s | 266 GPa, 5,610 K; let go: all melted, no vapour | 611 GPa; 8% vapour | all steam |
| 15 km/s | 382 GPa, 10,500 K; 12% vapour | 877 GPa; 17% vapour | all steam |
| 30 km/s | 1,258 GPa, 51,000 K; 64% vapour | 48% vapour | all steam |

`cosmos_rock::shock::Hit` gives the whole solution at any place and time, also for two different materials. That is the reference for the particle code.

**Faults that stay.**
- *Water is the weakest of the four.* Part of it is AQUA's own: where it goes from one source to the next, at 2,000 to 2,350 kg/m³, its entropy jumps by 100 to 690 J/kg/K against its own heat and pressure (checked with its table alone). Beyond 200 MJ/kg it is carried on by a straight line, for AQUA ends at 100,000 K.
- *Water within 11 K of freezing* rests 2% too thin and with far too slow a sound, for the table smears a pressure of some MPa into it. A quick repair was tried and did nothing; it needs another mark in the table.
- *Iron at rest* has 8,060 kg/m³ and not 7,873: the source knows only the crystal that iron has under pressure. For the comparison with shocks it started at the real density, with the same heat.
- *Cold and strongly pressed* matter (below about 500 K, above twice its density) has no good temperature. Its pressure is right.
- Rock has no strength, and no light cools it. The table does not change that.

## What may be used

"Ship" means: we may put a table worked out from it into the public repository and the game, with the notice in `crates/cosmos-rock/tables/LICENSES.md`. Licences were looked up at the sources on 24 December 2026.

| Material | Where | Licence | We may |
|---|---|---|---|
| **Mantle rock**, ANEOS pyrolite SLVTv0.2 | github ststewart/aneos-pyrolite-2022, Zenodo 6968539 | MIT | **ship**; the author marks it as in development |
| **Fe85Si15**, ANEOS SLVTv0.2G1 | ststewart/aneos-Fe85Si15-2020, Zenodo 3866550 | MIT | **ship** |
| **Iron**, ANEOS SLVTv0.2G1 | ststewart/aneos-iron-2020, Zenodo 3866507 | MIT | **ship** |
| **Water and ice**, AQUA | mnijh/AQUA | MIT | **ship** |
| Water that boils, equations of the IAPWS (SR1-86) | J. Phys. Chem. Ref. Data 22, 783 | "Unrestricted publication allowed in all countries" | **ship** |
| M-ANEOS, the program, with inputs for dunite, quartz, serpentine | isale-code/M-ANEOS, Zenodo 3525030 | MIT | **ship** tables made with it. Not run here, for it is a downloaded program |
| Forsterite, ANEOS SLVTv1.0G1, which most published crashes use | ststewart/aneos-forsterite-2019, Zenodo 3478631 | **none in the repository**; Zenodo says only "other, open" | **compare only**, until the author says more |
| Forsterite's entropy (Davies et al.) | Zenodo 3610687 | "other, open", no text seen | compare only |
| Water and fused silica, ANEOS | ststewart/aneos-water, aneos-fused-silica | GPL-3.0 | compare only: it would bind the game |
| WoMa with its tables (SESAME basalt 7530, iron 2140, water 7154; hydrogen and helium CMS19, CD21, HM80) | srbonilla/WoMa | GPL-3 for the package; nothing on the tables' own rights | compare only |
| The same tables as SWIFT fetches them | virgodb.cosma.dur.ac.uk | SWIFT is LGPL-3.0; nothing found on the tables | compare only |

No table with an unclear licence is in the repository. The downloads are under `target/data/eos/`.

**Question for Zach:** ask Sarah Stewart whether the forsterite table may be used under MIT like the later ones? Then our crash could run with the same rock as the published ones. The mantle rock that we have is the closer one to a planet, so nothing waits for it.

## How to put it in

**What it costs.** One question takes 57 ns on one thread of the processor, Tillotson's formula 13 ns (neighbours alike; 73 and 16 ns all mixed up). It reads about 20 vectors from the table. A piece asks once each time its step ends, after its 60 and more neighbours have been summed several times. On the graphics built into the processor a question took 1.9 ns against Tillotson's 0.3 (all mixed up 4.0 and 1.5): for 100,000 pieces 0.19 ms against 0.03. **Estimated, not measured** for the RTX 5060 Ti: 10 to 40 times faster than that, so 5 to 20 microseconds for 100,000 pieces that all ask at once. That would not be seen in a frame of 12 ms.

In this order, each step with its test:

1. **The worlds** (`crates/cosmos-crash/src/world.rs`). `Pressed::new` and `tillotson` go; `cosmos_rock::world` or `Matter::rest_at`, `pressure` and `heat_at` take their place. Rock and core get a temperature each (1,600 and 4,000 K for the Earth), so that the core can be molten. `RATIO` (how much heavier a piece of core is, 2.2) becomes 1.9 for the Earth and 2.0 to 2.1 for a small world with this alloy.
2. **The table on the card.** One read-only buffer with all materials one after the other, as `examples/card.rs` does it. `dense_cs` has the bindings 0, 1, 2, 5, 6, 7, 8, 10 and 13; it needs one more, and where each material begins goes into `By`.
3. **`dense_cs` in `gas.rs`:** `rock::push(&IRON or &OLIVINE, …)` becomes `law::push(&table, …)`. The tables are in SI units, the kernels in Earths. Density times `DENSE`, heat times `HEAT` in; pressure over `DENSE · HEAT`, sound over the root of `HEAT` out. `law::push` keeps the floor of a tenth of the cold sound, which the step length and the friction count on. Heat starts at about 0 for cold matter in both, so `speed.w` stays as it is. `push_cs` and `Mark` do not change. `rock.rs` can stay beside it as a second choice (`By::rock.x` = 2 for the tables), to run both and compare.
4. **More than two materials.** Today "iron" means a number below `By::rock.y`. Ice needs a third range, and its own weight for a piece.
5. **Tests before the crash:** two blocks at 2 × 4 and 2 × 8 km/s against `shock::Hit`; worlds at rest; then the classic crash again with the same four starts, against the same published numbers. Whether the disc gets lighter is open. I would not promise it.
6. **Colour.** `shaders/cosmos-crash` calls `rock::kelvin` in three places. `law::look(…).kelvin` replaces it; the rule for glow (`glow`) stays. New: `melt` and `vapour`. A piece with much vapour can be drawn as a wide glowing cloud instead of a lump, melt smooth and solid rough. Two limits: rock counts as solid up to 2,163 K (see above), so slag should be painted by temperature, not by `melt`; and nothing radiates, so all glows too long.

What to watch: in a mix of melt and vapour the true speed of sound is some metres to some hundred metres a second. The floor hides that, as it does today. If vapour is to behave well at the disc's edge, the floor has to be looked at.

## Other materials

- *Basalt, granite* (crusts, small asteroids): no open table found. SESAME basalt is compare only. Quartz, dunite and serpentine (wet rock) can be made with M-ANEOS, MIT. For crashes of worlds mantle rock is enough; a crust is a thin skin.
- *Lighter core with sulphur*, for Mars: no open table found. Mixing the volumes of alloy and a lighter partner would do for a game, marked as ours.
- *Hydrogen and helium* (gas giants): CMS19 and CD21 (Chabrier and Debras 2021) are the standard. No licence was found; the MESA code (LGPL-3.0) brings them. Ask the authors before a Jupiter is built on them, or begin with an ideal gas and a stiff core, which is ours.
- *Water* is ready for icy moons and sea worlds, with the faults above.

## Not checked

The law on the RTX itself, in values and in time (`examples/card.rs` does both in under a minute). Whether the particle code gets better with it: nothing was put in. Tension, strength, slow melting, chemistry. Mixtures of materials in one piece. The forsterite table was only looked at; the crash was not run with it. Alloy denser than 26,000 kg/m³ (the middle of a world of 10 Earths) lies beyond the table and is carried on by a rough rule.

## To do it again

`cargo run --release -p cosmos-rock --example NAME`: `bake -- FOLDER` makes the tables from the published ones, `judge -- FOLDER MATERIAL` compares them (1), `shocks` (5, 7), `tillotson`, `worlds` (8), `cost`, `card` (4). `cargo test --release -p cosmos-rock` holds what was reached, without the published tables. The shader: `cargo gpu build --shader-crate shaders/cosmos-rock --output-dir target/spv-check --spirv-metadata name-variables`, then copy `cosmos_rock.spv` to `crates/cosmos-rock/shaders`.

## Sources

Stewart et al. 2020 (arXiv:1910.04687), and the repositories above. Haldemann et al. 2020, A&A 643, A105 (AQUA). Wagner and Pruss 1993, J. Phys. Chem. Ref. Data 22, 783. Measured shocks: `crates/cosmos-rock/data/shocks.txt` names each. Stewart and Ahrens 2004, on ice. Zeng, Sasselov and Jacobsen 2016, ApJ 819, 127: R = (1.07 − 0.21 core share) M^(1/3.7). Aitta 2018, arXiv:1811.09198, on the pressures in the Moon, Mars and the Earth. Hirschmann 2000 on where the mantle begins to melt (read in a record of the paper, not in the paper). Iron: NIST JANAF. Von Neumann and Richtmyer 1950 for the flow program's friction.
