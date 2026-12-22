# Mesh gravity for the ring patch: which method, how accurate, how fast?

21 December 2026 · Claude · base 83de775 · exploratory (Tier 2)

**Question.** Direct-sum gravity should stop near 45,000 particles at 60 fps. Which mesh method can the GPU build next, and does it give the same forces and the same wakes as [the CPU model](ring-patch.rs)?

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

Not written yet.
