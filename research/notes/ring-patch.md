# A patch of ring with collisions: does a GPU-friendly contact rule give the published answer?

21 December 2026 · Claude · base 5612fac, engine unchanged · exploratory (Tier 2)

**Answer.** Yes, at 500 to 1,000 steps per orbit. Dispersion is within 4.5% and viscosity within 3.7% of the published simulation. At 200 steps the viscosity is about 10% low. With self-gravity, wakes form and lean the right way, but their inner angle is lower than published, right at the edge of the range I set.

**Question.** The GPU wants to resolve all contacts of a step at once. Published ring codes resolve them one at a time in random order. Does the order-free rule still give the published velocity dispersion and viscosity, and in how many steps per orbit? The answer picks the contact rule in [the design](../../docs/RING-PATCH.md).

**Expected.** Committed before any run of the study. By then I had run the self-checks, and one short try at an unpublished setting (optical depth 0.7, restitution 0.3) to time the code. One self-check already counts against the order-free rule: in a crowded clump of perfectly elastic particles it created energy where particles had several contacts in one step.

The published case is Rein & Latter (2013), Figure 1: restitution 0.5, no self-gravity, 25 × 25 particle radii. I read the points from the figure's vector drawing. The limit is 10% on the dispersion c² and on the viscosity, because the paper's own simulation and kinetic theory differ by up to 8% and 14%.

| | Expectation |
|---|---|
| P1 | One at a time, 1,000 steps per orbit: within 10% at optical depths 0.3, 0.5, 1, 1.5 and 2 |
| P2 | All at once, 1,000 steps: within 10% up to depth 1, too hot at 1.5 and 2 |
| P3 | Sharing each impulse among a particle's contacts brings 1.5 and 2 back within 10% |
| P4 | 200 steps per orbit stays within 10% of 1,000. 100 does not |
| P5 | Springs with a contact of 1/400 orbit pass. 1/100 orbit fails at depth 1.5 |
| P6 | f32 matches f64 within the scatter. A patch 4.5 times wider matches within 5% |
| P7 | Restitution 0.6 settles at depth 0.3. Restitution 0.75 keeps heating |
| P8 | REBOUND on the same patch is within 5% of one at a time |
| P9 | With self-gravity, optical depth 0.3 and Hill ratio 0.81 (Michikoshi et al. 2015, model 28): inner wake angle 30 ± 5°, outer 13.5 ± 5°. Depth 0.1 shows no wakes. Particles at rest on each other sink in slowly unless pushed apart |

**What I ran.** [`ring-patch.rs`](ring-patch.rs): exact motion between steps, sliding edges, three contact rules, direct-sum gravity. Collision runs last 1,100 orbits with 60 to 398 particles, plus one of 1,996. Wake runs last 20 orbits with 5,519.

**Result, all at once, 1,000 steps per orbit** (two seeds; c² in units of (radius × orbital rate)²):

| Optical depth | c² published | c² here | Viscosity published | Viscosity here |
|---:|---:|---:|---:|---:|
| 0.3 | 3.65 | 3.61, 3.54 | 0.609 | 0.597, 0.590 |
| 0.5 | 2.71 | 2.81, 2.84 | 0.825 | 0.820, 0.827 |
| 1.0 | 1.72 | 1.73, 1.73 | 1.221 | 1.204, 1.206 |
| 1.5 | 1.31 | 1.35, 1.35 | 1.629 | 1.608, 1.607 |
| 2.0 | 1.20 | 1.22, 1.22 | 2.135 | 2.087, 2.087 |

Against kinetic theory, the viscosity is 11 to 14% low. The paper's own simulation is 9 to 13% low.

| | Outcome |
|---|---|
| P1 | **Held.** |
| P2 | **Half wrong.** All at once also passes at 1.5 and 2, within 0.3% of one at a time |
| P3 | **Wrong.** Sharing the impulse makes it worse: c² is 7% and 30% low at 1.5 and 2, and 70% and 81% low at 200 steps |
| P4 | **Held, barely.** At 200 steps viscosity is 8 to 9% under the 1,000-step value, at 100 it is 18 to 21% under. One at a time has nearly the same error, so the step length causes it, not the rule |
| P5 | **Half wrong.** The stiff spring passes, with 8,000 steps per orbit. The soft one (2,000 steps) fails at depth 0.5, not 1.5 |
| P6 | **Held.** f32 is as good as f64, and the wide patch matches within 1% |
| P7 | **Held.** At 0.75, c² passed 4 million and was still rising |
| P8 | **Held.** REBOUND 5.2.5 is within 2%, dispersion only. I did not measure its viscosity |
| P9 | **Mixed.** See below |

**Wakes** ([picture](ring-patch.png)). Depth 0.3 forms clear slanted wakes. Depth 0.1 shows only weak clumping. The outer angle is 15.3 to 15.9° (published 13.5 ± 2.6). The inner is 24.9 to 25.5° (published 30.2 ± 3.0), and my limit was 25. **This is not a clean pass:** the published way of fitting gave 58, 33 or 29° depending on how far out I fitted, so I switched to a simpler measure after seeing that. No regular spacing showed, and [Daisaka & Ida (1999)](https://arxiv.org/abs/astro-ph/9908057) saw none at this depth either. Particles did not clearly sink: pushing them apart changed little.

**One comparison added at the end.** In wakes a third of contacts share a particle, so I repeated them one at a time. I expected no difference beyond the seeds. At 200 steps all at once is 4.5% lower in c² and 3.8% lower in viscosity (three seeds each). At 500 the gap is 1% (one seed each). Angles agree in both.

**Changed after the expectations were committed.** Gravity between overlapping particles is now capped at its touching value. Without that, the first wake run blew up from overlapping starting positions. The collision results do not use it.

**What this does not show.** Nothing about GPU speed. No friction, spin or mixed sizes. The published figure was itself made with REBOUND, so P8 is not a second independent check. Wakes were only tried at one density, in the smallest useful patch. No moonlet was tried.

**So:** all at once, never share the impulse, 500 steps per orbit.

**Sources.** Opened and read: [Rein & Latter 2013](https://arxiv.org/abs/1210.3358), [Latter & Ogilvie 2008](https://arxiv.org/abs/0803.4123), [Michikoshi et al. 2015](https://arxiv.org/abs/1509.03933), [Daisaka & Ida 1999](https://arxiv.org/abs/astro-ph/9908057), [Rein & Liu 2012](https://arxiv.org/abs/1110.4876), [Ballouz et al. 2017](https://arxiv.org/abs/1702.04617), Salo et al. 2004 (Icarus 170, 70).

**Reproduce.** Raw output is in [`ring-patch-results.txt`](ring-patch-results.txt). Build commands are at the top of the source. Then `ring-patch study DIR` (about 8 minutes on six threads) and `ring-patch wakes DIR tau=0.3 hill=0.81 size=240.4 steps=500 settle=5 orbits=15 push=10 threads=6`, with `--cfg single`.
