# Mesh gravity for the ring patch: which method, how accurate, how fast?

21 and 22 December 2026 · Claude · base 83de775 · exploratory (Tier 2)

**Answer.** A 3D mesh that leans with the patch, plus near pairs by hand. Its pull is within 0.5% of the exact one for an endless ring. Direct sum is 1 to 3% off, because it cuts the ring off around each particle. **The same wakes form:** in patches 10 critical wavelengths wide, c² agrees with direct sum within 2.1% and every angle within 0.5°. In the narrower patches I had planned, one measure missed: at depth 0.6, c² is 5.7% lower than with direct sum (limit 5%). A finer mesh shows the same gap, so it comes from direct sum's cut, but I could not confirm which part of it. On the GPU I estimate 2 ms a step at 300,000 particles and 8 (5 to 17) at 1 million. [The design](../../docs/RING-PATCH-MESH.md) is ready to build from.

**Question.** Direct-sum gravity should stop near 45,000 particles at 60 fps (since measured: 65,000). Which mesh method can the GPU build next, and does it give the same forces and the same wakes as [the CPU model](ring-patch.rs)?

**Method.** Gravity splits into a sharp part, summed over pairs closer than a cutoff, and a smooth part, solved on a mesh with Fourier transforms (Gaussian split, width 1/a). The mesh is sheared with the patch, so it is periodic at every moment and nothing is shifted by interpolation. In z it is a stack of layers with nothing above or below. One layer is a flat mesh, evenly spaced layers are a full 3D mesh, and a few layers at Chebyshev heights lie between.

**Expected.** Committed before the mesh was compared with anything. By then I had run the self-checks (`mesh test`), which test the parts, and timed a few steps.

Error means the root mean square difference in pull over all particles, as a share of the root mean square pull. *Periodic* is the exact pull of the patch repeated without end. *Direct* is the CPU model's sum: each particle once, at its nearest image.

| | Expectation | Limit |
|---|---|---|
| M1 | Full 3D mesh, 2.5-radius spacing, cutoff 10 radii: error against periodic under 1%, on an even patch and in wakes | Pass: 1% overall, and 5% for the worst 1% of particles. Close: twice that. Contacts and step length already cost 1 to 4% |
| M2 | A flat mesh fails M1, mostly in the vertical pull. Five to seven Chebyshev layers pass | Same |
| M3 | Direct differs from periodic by 1 to 3% on an even patch and 3 to 8% in wakes, more than the mesh error. The gap shrinks in a wider patch | None, reported |
| M4 | f32 and whole-number spreading change the error by less than 0.05% | 0.1% |
| M5 | Wakes agree: depth 0.5 with Hill ratio 0.81 (8 seeds), and 0.6 with 0.675 (4 seeds) | Pass: mean c² within 5% (the design's limit for the GPU), angles within 2.5° (half the published tolerance), peak excess within 10%. Close: twice that. If two standard errors of a difference exceed its limit, that item is inconclusive |

Wake runs: 160 radii wide, 500 steps per orbit, 5 orbits to settle, 15 measured, the same starting particles in both methods. Mesh settings for M5 are fixed from M1 before those runs.

**Added before any wake run had finished.** "Angles" in M5 are the lean at 0.5 and 1 critical wavelength and the fitted inner and outer angle, as measured in commit 087a514 on the Mac, with the fit reaching 1.5 wavelengths. "Peak excess" is the highest point of the pair map smoothed over one radius.

**Added on 22 December, after the wake runs of M5 and before the two tests below.** At depth 0.6 the mesh gave a c² 5.7% lower than direct sum, by 4.7 standard errors. My guess is that direct sum is the one that is off. It leaves out the ring beyond its square. An even sheet there pulls a particle back towards the middle plane by 8√2 G n/L³ times its height (n particles, patch side L). Two tests, four seeds each:

- Direct sum with that pull added gives the mesh's c² (3.56), not plain direct sum's (3.78).
- A mesh with a fifth of the error (6-point splines, 20 layers) gives the same c² as the mesh.

"Gives the same" means within two standard errors.

**Changed while they ran.** After three seeds the finer mesh gave 3.66, in the middle, so four seeds cannot settle it. Fixed before any further run: eight seeds each for direct sum, the mesh, the finer mesh, and a third test, the mesh with the outer sheet's pull taken away. Direct sum with that pull added stays at four. If the outer sheet is the cause, the mesh without it gives direct sum's c² and not the mesh's.

## Results

[Raw output](ring-patch-mesh-results.txt).

| | Outcome | |
|---|---|---|
| M1 | **Pass** | 0.53 to 0.56% even, 0.35 to 0.71% in wakes. The worst 1% of particles: at most 1.4% |
| M2 | **Half wrong** | The flat mesh fails: 13% even, 10 and 24% in wakes. But five Chebyshev layers fail too (2.1 and 5.2%), and seven in wakes (2.0%). Nine pass |
| M3 | **Half wrong** | 3.3% even, above my range, and 2.1% in wakes, below it. As expected it is larger than the mesh error, and falls to 1.1% in a patch twice as wide |
| M4 | **Pass** | The error is the same to three digits |
| M5 | **Mixed** | Depth 0.5: c² and the outer angle are inconclusive. Depth 0.6: c² is **close**, 5.7% low. Everything else passes |

### The pull

Error in % against the exact endless patch. Patches are 160 radii wide unless noted, h = 2.5.

| | Even | Wakes, 0.5 | Wakes, 0.6 | Wakes, 320 wide |
|---|---:|---:|---:|---:|
| **3D mesh, layers 0.8h apart: recommended** | 0.36 | 0.47 | 0.35 | 0.24 |
| 3D mesh, layers h apart: used in the wake runs | 0.58 | 0.39 | 0.73 | 0.41 |
| Nine Chebyshev layers, fitted to the patch | 0.28 | 0.56 | 0.22 | |
| Flat mesh, given an even sheet's vertical pull | 13.1 | 24.2 | 9.8 | |
| Direct sum | 3.30 | 2.14 | 2.15 | 1.06 |
| Direct sum plus the ring beyond its square | 0.52 | 1.38 | 1.30 | 0.75 |
| *Mesh of the wake runs against direct sum* | *3.19* | *2.10* | *1.95* | *1.07* |

- **Method.** The 3D mesh, evenly spaced. Nine Chebyshev layers are as exact, but each particle then writes to 144 nodes instead of 64, and their heights must fit the patch: at 16 radii instead of 12 the error triples.
- **Layer distance, found last.** Layers h apart pull a little too weakly towards the middle plane. At 0.8h the error halves in thin wakes, for the same work.
- **Split.** With a = 0.65/h, cutoffs of 1.8, 2.2 and 3.0/a give 0.96, 0.58 and 0.55% (even). 2.2/a is 8.5 radii, or 64 pairs a particle in wakes. Splines of 3 points fail (1.6%), 5 give 0.19%.
- **Direct sum's own rules make nearly all of the difference.** It cuts the ring off at a square around each particle. In an even patch what is missing is almost only a vertical pull: adding it takes the vertical error from 3.26 to 0.01%. In wakes the rest is the wakes outside the square, pulling sideways.
- **f32 holds at 1 million particles.** The 320-wide patch laid out 8 × 8 has the same pulls. The error is the same as in f64, and copies of one particle differ by 0.001%.
- **Thicker patches need more layers.** At depth 2 (critical wavelength 160 radii) 16 layers give a 6.9% error, and 52 give 0.3%.

### Wakes

Mesh minus direct sum, with the standard error from the spread between seeds:

| | Depth 0.5, planned | Depth 0.6, planned | Depth 0.5, wide | Depth 0.6, wide |
|---|---:|---:|---:|---:|
| Width in critical wavelengths | 4.0 | 5.8 | 10 | 10 |
| Seeds, direct and mesh | 8, 8 | 4, 4 | 8, 4 | 8, 4 |
| c² of direct sum, and between its seeds | 23.9 ± 3.1 | 3.78 ± 0.07 | 30.9 ± 1.1 | 4.57 ± 0.08 |
| c² | −3.1 ± 5.2% | **−5.7 ± 1.2%** | −2.1 ± 2.0% | −0.8 ± 1.4% |
| Viscosity | −0.1 ± 2.5% | −0.7 ± 0.5% | −1.1 ± 0.9% | −0.3 ± 0.5% |
| Lean at 0.5 | +0.23 ± 0.17° | −0.02 ± 0.07° | −0.18 ± 0.09° | −0.05 ± 0.03° |
| Lean at 1 | +0.19 ± 0.30° | +0.10 ± 0.07° | −0.19 ± 0.12° | −0.05 ± 0.05° |
| Inner angle | +0.09 ± 0.12° | +0.03 ± 0.13° | −0.08 ± 0.07° | +0.10 ± 0.14° |
| Outer angle | −2.1 ± 2.4° | +0.4 ± 0.3° | −0.3 ± 1.6° | +0.5 ± 0.3° |
| Peak excess | −0.4 ± 2.2% | −4.2 ± 1.3% | | |

**The wide runs were not in my plan.** Their direct sums are the CPU and GPU runs of [step 2](ring-patch-gravity.md), with the same settings, starting particles and measures. By the limits of M5 they pass on all they have, except that the outer angle at depth 0.5 is inconclusive.

**Why c² differs at depth 0.6: direct sum's square, but my guess about which part was not confirmed.** Eight seeds each. I raised the last row from four to eight after seeing two.

| | c² | Against direct sum | Against the mesh | |
|---|---:|---:|---:|---|
| Direct sum | 3.81 | | | |
| Mesh | 3.62 | −5.0 ± 1.4% | | |
| Finer mesh, 0.1% error | 3.67 | −3.6 ± 1.0% | +1.5 ± 1.5% | As expected: the mesh's error is not the cause |
| Mesh without the outer sheet's pull | 3.75 | −1.6 ± 1.0% | +3.5 ± 1.5% | As expected |
| Direct sum with that pull | 3.78 | −0.9 ± 1.1% | +4.3 ± 1.6% | **Not as expected:** it should have come down to the mesh |

So the vertical pull alone does not explain it. What is left is the sideways part, which I did not test on its own. In patches 10 wavelengths wide, where direct sum cuts off less, the gap is within the errors. My first four mesh seeds also lay close together by chance, so their error bar was too small.

### On the GPU

An estimate, no mesh pass was measured: **0.8 ms a step at 100,000 particles, 2.1 at 300,000 and 8 (5 to 17) at 1 million.** Direct sum takes 10 ms at 60,000. Bytes and passes are in [the design](../../docs/RING-PATCH-MESH.md). The weakest number is the speed of atomic adds.

CubeCL 0.11.4 has no Fourier transform. `cubek-fft` 0.3.1, by the same authors, has the calls we need, and they type-check against our pins with `cubecl`'s feature `stdlib` on. I have not run them, so a kernel of our own may still be needed.

## What this does not show

- **Anything on a GPU.**
- **Wakes with the recommended layers.** The runs used layers h apart. The recommendation lies between those and the finer mesh, which gave the same wakes.
- **c² to 5% at depth 0.5 in the planned runs.** Seeds differ by 7 to 13% there. My limit was too tight for eight of them.
- **Wakes in dense patches.** Only depths 0.5 and 0.6 were compared. The pull was tested up to depth 2.
- **An outside check.** All of this is my own code. The exact sum agrees with adding up 3,721 copies of the patch one by one within 0.014%, and is still closing in. A second version of the mesh, written in numpy from the design's text, gives the same errors to three digits.

## Sources

Opened and read. No code was copied, and REBOUND's source was not opened.

- [Rendon Restrepo & Gressel 2025](https://arxiv.org/abs/2510.10070): the closest to this. A frame in which the patch is periodic, a tilted wave number, and open boundaries in z through a kernel between layers.
- [Salo's slides](https://www.kwasan.kyoto-u.ac.jp/ndams/presentation/salo.pdf) on Salo 1995: ring particles with near pairs by hand and the rest on a 3D mesh in sheared coordinates.
- [Simon et al. 2016](https://arxiv.org/abs/1512.00009) and [PIERNIK](https://arxiv.org/abs/0812.2161): gas codes that shift the mesh to the nearest periodic moment before the transform.
- [Daisaka & Ida 1999](https://arxiv.org/abs/astro-ph/9908057) and [Michikoshi et al. 2015](https://arxiv.org/abs/1509.03933): direct sums over a square around each particle, like ours. [Rein & Liu 2012](https://arxiv.org/abs/1110.4876): direct sum or a tree.

## Reproduce

Build line at the top of [`ring-patch-mesh.rs`](ring-patch-mesh.rs). `mesh test` runs the self-checks. A wake run: `mesh wakes DIR/direct-0.6-1 tau=0.6 hill=0.675 seed=1 settle=5 orbits=15 > DIR/direct-0.6-1.txt`, and `DIR/mesh-0.6-1` with `mesh=64 acut=2.2 fixed=1` added. Depth 0.5 has `hill=0.81`. Then `python ring-patch-mesh.py 0.6 DIR direct mesh`. The other runs' settings are in the raw output. The pull, as recommended: `mesh force DIR/direct-0.6-1-state.txt mesh=64 acut=2.2 fixed=1 hz=2`.
