# Throwing the moon: which orbits work, and what to do with close tracers

21 December 2026 · Claude · engine at 4fa2e39 (unchanged) · exploratory

**Question.** Does the 3 Hill radius rule from [the drag note](moon-in-ring.md) hold when the moon's orbit is eccentric? Is removing close tracers a fair picture? The answers set the rules in [the throw design](../../docs/MOON-THROW.md).

**Earlier work.** The drag note covers circular moons only. EXP-033/034 used an eccentric moon (0.15) for single passes. Neither compared the ring's density with and without removal.

**What I did.** The f64 16-step method in NumPy, against RK4 at 64 substeps per step ([script](moon-throw.py)). The second part has pass levels, written into the script before it ran, and new seeds: 40,000 tracers per setup for 20 starting-moon periods, 24,000 for 100.

**Part 1: which orbits work.** Tracers that stayed outside 3 r_H, 4,000 per setup, 20 periods. Orbit-size error against the moon's real effect, both at the 95th percentile:

| Moon (orbit size, eccentricity, mass) | Error | Real effect | Ratio |
|---|---:|---:|---:|
| 0.7, 0, 10⁻⁵ | 2.8e-6 | 1.0e-2 | 0.03% |
| 0.7, 0.2, 10⁻⁵ | 8.9e-5 | 5.8e-3 | 1.5% |
| 0.8, 0.3, 10⁻⁵ | 1.8e-4 | 4.1e-3 | 4% |
| 0.7, 0.35, 10⁻⁵ | 3.8e-4 | 3.8e-3 | 10% |
| 1.0, 0.5, 10⁻⁵ | 3.6e-4 | 1.9e-3 | 19% |
| 0.7, 0.2, 10⁻⁶ | 1.1e-4 | 9.4e-4 | 12% |
| 0.7, 0, 10⁻⁵, **backward** | 9.5e-4 | 2.8e-5 | 3,400% |

Faster passes are sampled by fewer steps, so the error grows with eccentricity. Backward orbits fail.

**Part 2: remove or keep close tracers.** "Worst bin" is the largest density error in any 0.02-wide radial bin.

| Moon | Close | Of those, really still in the ring | Worst bin, remove | Worst bin, keep | Left the ring, 16-step / real | Scatter, 16-step ÷ real |
|---|---:|---:|---:|---:|---:|---:|
| 0.7, 0, 10⁻⁵ | 15% | 87% | 70% | 5% | 1.4% / 2.0% | **0.65** |
| 0.7, 0.2, 10⁻⁵ | 62% | 98% | 72% | 5% | 1.7% / 1.3% | 0.69 |
| 0.643, 0.3, 10⁻⁵ | 65% | 98% | 80% | 6% | 1.4% / 1.0% | 0.70 |
| 0.7, 0.2, 10⁻⁶ | 41% | 100% | 59% | 2% | 0.2% / 0.2% | **0.64** |
| 0.8, 0.3, 10⁻⁴ | 71% | 87% | 87% | 8% | **6.5% / 9.0%** | **0.58** |
| 0.7, 0.1, 3×10⁻⁴ | 72% | 63% | 78% | **10.5%** | **30% / 27%** | 1.00 (mostly escapes) |

**Bold misses a pass level** (10% density, 1 percentage point leaving, scatter within a factor of 1.5). Keeping passed all three in only two of six setups. It was still 7 to 28 times closer in density than removal in every one. After 100 periods the worst bin was 6–7% for keeping, and 21% and 84% for removal.

**So:** the ring's overall shape is right to about 10%. Scattering is about a third too weak, and individual close paths are wrong. Removal is far worse, including for the circular drag already shipped.

**On the GPU** (added after the build, 10,000 tracers, 20 starting-moon periods, limits set in the design before the run). The f32 kernel marks the same tracers as the f64 16-step method: at most 1 in 10,000 differed in ten setups, five drags and five throws. The worst 0.02-wide radial bin differed by 0.5–2.7% at masses up to 10⁻⁵, 6.3–6.8% at 10⁻⁴ and 8.5% at 3×10⁻⁴. The limits were 1% and 10%. Lost tracers do not match one by one (at 3×10⁻⁴: 967 on the GPU, 895 in f64, 458 different), because close passes amplify rounding. This compares the two precisions, not either with the truth. Test: `marked_set_and_density_match_the_f64_method`.

**What it does not show.** Anything past 100 periods: in one 1,800-period run at 10⁻⁵, 12% of the ring was lost, and nobody has checked that number. Patterns around the ring, because only radial density was compared. Several throws in one run. The eccentricity limit was picked after seeing part 1; the 0.643/0.3 corner was then tested in part 2. The reference is converged except inside about 0.1 r_H (64 against 256 substeps).

**Next.** The mode is built ([ADR-038](../../decisions/ADR-038.json)). No Tier 3 study: nothing here supports an accuracy claim.
