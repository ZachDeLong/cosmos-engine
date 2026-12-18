# GPU gravitational solvers

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Rings](03-rings-collective.md) · [Sources](sources.md)

**Bottom line.** For this engine the hard part of self-gravity is not the solver's asymptotic cost but precision and conservation. Three facts decide the design:

1. **Self-gravity is below f32 resolution of the central force.** In Saturn's A ring the planet's acceleration is about 2.2 m s⁻² and the ring's vertical self-gravity 2πGΣ is about 1.7e-7 m s⁻², a ratio of 7e-8, below f32 epsilon (1.2e-7). Added into one f32 accumulator with the central force, self-gravity disappears. The central force must stay analytic (the Kepler drift) and self-gravity must be a separate perturbation kick, which the Wisdom–Holman split already provides.
2. **Pair separations need local or integer coordinates.** Planet-frame f32 cannot resolve ring-scale separations ([D3](01-decide-today.md#d3--choose-interacting-particle-coordinates-for-f32-anchored-fixed-point)). Iwasawa et al.'s ring code shifts to a local origin before converting to single precision for the interaction kernel.
3. **Momentum and torque errors are the scientifically dangerous ones.** Ring spreading is angular-momentum transport. A solver that breaks Newton's third law creates spurious net force and torque, which contaminates exactly the observable a self-gravitating ring study would report.

The global-versus-local split ([rings](03-rings-collective.md#scale)) decides the solver: a global ring at a realistic mass ratio cannot resolve wakes at any feasible N, so global runs need a cheap long-range solver (polar particle-mesh), and local shearing patches need short-range accuracy (direct sum, then particle–particle/particle–mesh).

**Error metric for all solvers.** Measure |δa| relative to f_b = Σⱼ G mⱼ/|xⱼ − x_b|² (the sum of pair magnitudes), not relative to |a_b|, which inflates near cancellation (Dehnen 2014). Report median, 99.9th percentile and maximum, plus net force Σ m a and net torque Σ r × m a and their secular drift. EXP-006's growth of maximum relative error from 1.9e-6 to 2.64e-5 over a 256× increase in N is close to √N, the signature of sequential f32 accumulation.

## G1 · Direct summation with split forces and compensated accumulation

**Foundation.** aᵢ = Σⱼ G mⱼ (xⱼ − xᵢ)/(|xⱼ − xᵢ|² + ε²)^{3/2}, separations from integer or local coordinates. Accumulate per tile in f32, then combine tiles with compensated (TwoSum or Kahan) summation, bounding rounding near O(tile·ε) + O(log N·ε) instead of O(√N·ε).

**Cost.** O(N²) time, O(N) memory. At EXP-006's 3.8e11 pairs/s, N = 10⁵ costs about 26 ms per force evaluation and N = 10⁶ about 2.6 s. Interactive use stops near 10⁵; offline local patches up to ~10⁶ are feasible.

**Evidence.** GENGA moved long-range forces to FP32 on consumer GPUs, ran about 3× faster with unchanged energy error and about 100× worse (still small) angular-momentum error (Brasser et al. 2023). Compensated summation is reported to cost ~4× the arithmetic, largely hidden by bandwidth limits.

**Failure modes.** Compilers can reassociate or contract floating-point operations and silently defeat compensated summation; whether CubeCL/Naga preserves the sequence (no fused multiply-add contraction) is UNVERIFIED and must be tested in the kernel, not assumed.

**Fit.** Already present (tiled kernel). Gather form, no atomics.

**Smallest experiment (first gravity experiment; CPU-cheap reference).** 16k ring particles, self-gravity only, computed in f32 three ways: planet-frame coordinates; integer or local separations; local separations plus hierarchical compensated sums. Compare to a CPU f64 direct sum (2.7e8 pairs). Report the metric above. This settles D3 and D4 for gravity before any tree exists.

## G2 · Kick-path integration (hybrid symplectic)

**Foundation.** H = H_Kepler + H_interaction. Any self-gravity solver supplies a perturbation kick inside the existing WH step. For close pairs, P³T-type schemes (Oshino, Funato & Makino 2011) split long-range (tree, shared step) from short-range (direct, individual steps) with a changeover function; implementations include PENTACLE, GPLUM and PeTar. GENGA and GENGA II run hybrid symplectic integrators on GPUs with up to thousands of massive bodies plus about a million test particles.

**Failure modes.** Non-smooth changeover breaks symplecticity ([time integration T1](07-time-integration.md#t1--reversible-encounter-switching-with-step-rejection-trace)).

**Smallest experiment.** Add a constant-in-time synthetic perturbation buffer to the existing WH lane kernel and confirm the short-run gates are unchanged; then substitute G1 self-gravity. This isolates plumbing from physics.

## G3 · Polar or log-polar particle-mesh for global thin rings

**Foundation.** Deposit mass on an (ln r, φ) grid. For a razor-thin disk the potential is a convolution in ln r and φ, solvable with zero-padded FFTs (radially doubled) (Li, Buoni & Li 2008; Sellwood's polar-grid codes). Softening breaks the exact convolution unless chosen with care; Baruteau & Masset (2008) used a smoothing length ∝ r, revisited by Müller, Kley & Meru (2012) and Rendon Restrepo & Barge (2023). An exact thin-disk kernel built from modified Bessel functions preserves Newton's third law and stays FFT-compatible (Rendon Restrepo et al. 2025). Restricting azimuthal harmonics m is trivial, which isolates density-wave physics. For a narrow ring, an FFT in φ only with direct radial sums costs O(N_r² N_φ log N_φ), small for N_r ≈ 100.

**Cost.** O(N) deposit and interpolation plus O(G log G) solve; a 256 × 4096 grid is about 10⁶ cells. Nearly independent of N, so 10⁷ particles are affordable.

**Failure modes.** No sub-cell structure: no wakes, clumps or collisions. Inner-edge and boundary treatment need care. Momentum conservation requires the same assignment and interpolation kernel. Thickness is approximated in 2D.

**Fit.** Deposit is a scatter: use i32 fixed-point atomics or sort-and-reduce ([D4](01-decide-today.md#d4--make-accumulation-order-independent-no-float-atomics-in-physics)). FFT: `gpu-fft` is a CubeCL radix-2/4 FFT with a wgpu backend and `wgsl-fft` a Stockham FFT on wgpu; maturity of both UNVERIFIED. A radix-2 Stockham FFT is small enough to write in CubeCL.

**Smallest experiment.** CPU f64 prototype first: 2¹⁸ particles in a 2D ring with an imposed m = 2 perturbation; compare radial and azimuthal force of each m-mode and the net torque to a same-softening direct sum (G1).

**Why this matters here.** It is the only solver that makes a global self-gravitating 10⁶–10⁷ particle ring interactive. It answers global questions (density waves, edge modes, self-gravity-modified resonance response, massive-disk instabilities) and is honest about not resolving wakes.

## G4 · GPU Barnes–Hut with a linear BVH

**Foundation.** Monopole plus quadrupole cell expansions; Bonsai's opening criterion d < l/θ + δ with δ the offset of centre of mass from geometric centre; force error ∝ θ²; worst-case error unbounded under the plain criterion (Salmon & Warren). Build: Morton keys, radix sort, fully parallel binary radix tree (Karras 2012). Bonsai: sort and build ~10% of time, traversal >90%, leaves of 16 particles, groups of 64 sharing an interaction list. Bonsai traverses in single precision but computes multipole moments in double, because single-precision moments carried errors up to ~1%.

**Cost.** O(N log N) time, O(N) memory.

**Failure modes.**
- One-sided group traversal breaks Newton's third law: spurious net force and torque. Even symmetric cell pairing leaves net momentum error and centre-of-mass migration when θ > 0.2 (Potashov & Yudin 2025).
- Geometric opening criteria give error tails ~1000× the median for about 1% of particles (Dehnen 2014).
- Thin disks: cubic cells straddling a thin layer hold flat distributions with large quadrupoles; tight node bounds help; an anisotropic opening criterion is an open question. Iwasawa et al. build in cylindrical coordinates rotating with the ring and use monopoles only.
- Shear deforms a cell by its own size in about 2/(3Ω) (~0.1 orbit), so refit-only trees degrade within a fraction of an orbit; plan to re-sort and rebuild every step or every few steps (cheap for nearly sorted keys). Iwasawa et al. reuse interaction lists for several steps while updating moments.

**Fit.** No recursion or dynamic parallelism in WGSL: explicit traversal stacks or stackless escape links, indirect dispatch, u32 atomics for parent linking (core WGSL), subgroups (wgpu SUBGROUP; CubeCL plane operations are registered when the adapter has it, checked in the pinned source). Moments in f64-emulated or cell-relative f32. No Rust GPU Barnes–Hut crate exists; `particular` is CPU Barnes–Hut plus brute force on wgpu.

**Smallest experiment.** N = 2¹⁸ ring with LBVH and quadrupoles; θ ∈ {0.3, 0.5, 0.7}; error percentiles against G1 compensated, net force and torque residuals, build vs traversal time, and error growth after k = 1…50 refit-only steps in shear.

**When.** For three-dimensional clumpy configurations: debris, fragments, impact aftermath. Not first for rings.

## G5 · Symmetric Cartesian FMM (dual-tree walk)

**Foundation.** Taylor-expand the Green's function about both source and sink cell centres; with expansion centres at centres of mass and mutual cell pairs, F_AB = −F_BA exactly, so linear momentum is conserved by construction (Dehnen 2000, 2002). Cartesian expansions win at low order; spherical harmonics at high accuracy. Dehnen (2014) replaced the geometric acceptance criterion with an estimate from multipole power, giving narrow error distributions (median ≈ ε, max ≈ 10ε) in double precision; f32 rounding is about the size of a 1e-7 target. GADGET-4 offers a manifestly momentum-conserving FMM, alone or with particle–mesh (Springel et al. 2021). Phantom parallelised the dual-tree walk with fixed and adaptive softening (Bernard et al. 2026, arXiv:2602.05804); secondary sources report machine-precision momentum conservation and that it became Phantom's default, not checked against the paper's text. Remaining spurious torques can be removed by realigning pair forces along the line of centres at negligible cost (Korobkin et al. 2021).

**Cost.** O(N) asymptotically (Dehnen measured ~N^0.87 at 1e-7 error); memory O(N + N_cells p³).

**Failure modes.** The mutual walk scatters to both cells: atomics or colouring on a GPU. Harder than Barnes–Hut. Individual timesteps break exact momentum conservation anyway.

**GPU state of the art.** PKDGRAV3 (FMM with adaptive steps, 2e12 particles on GPUs); JZ-FMM (GPU-native, differentiable, MIT, 2026); ExaFMM-t; GROMACS CUDA FMM.

**Fit (hypothesis, not published).** Build a symmetric interaction list so (A, B) implies (B, A) with identical expansion centres, and evaluate gather-side: antisymmetry up to rounding with no atomics. Fixed-point i32 atomics as deterministic fallback. 64-bit atomics would need native-only wgpu features.

**Smallest experiment.** CPU f64 Rust prototype at order 3 with N = 10⁵ against Barnes–Hut at matched median error: net momentum and torque drift over 10³ steps; 99.99th percentile error with Dehnen's criterion versus geometric. Port to the GPU only if a pre-registered conservation gate in the debris or impact work fails with G4.

## G6 · TreePM and P³M

Φ = Φ_long + Φ_short with Φ_short ∝ erfc(r/2r_s)/r (Springel 2005); optimal r_s about the mean particle spacing (Bagla & Ray). P³M uses direct short-range sums. PhotoNs-GPU found single precision ~2× faster with unbiased small noise. Cost O(N + G log G + N n_short). Short-range error dominates the total. A polar-grid PM plus local short-range sum is natural for rings but unpublished for planetary rings as far as the survey found. In a shearing patch, the long-range part is a shear-periodic FFT (Koyama & Ostriker 2009, used in Athena-family codes) and the short range shares the contact grid ([contacts](04-contacts.md)). Defer until G1 and G3 exist; then splice at r_s ≈ 2 cells and check force continuity.

## G7 · Basis-function expansion (self-consistent field)

Φ = Σ A_nlm Φ_nlm with A_nlm = Σᵢ mᵢ Φ̃_nlm(xᵢ), one global reduction; O(N·K). Map-plus-reduce, deterministic with ordered reductions, noise-filtering, but fixed geometry and no pairwise momentum conservation. A speculative rival to G3 for global m-mode studies.

## Ranked

1. **G1 precision experiment** (days, informs all others).
2. **G2** kick-path plumbing.
3. **G3** polar particle-mesh for global massive rings, CPU f64 prototype first.
4. **G1 tiled direct** for local patches up to ~10⁵–10⁶ (offline).
5. **G6** shear-periodic P³M when patches exceed direct-sum budgets.
6. **G4** LBVH Barnes–Hut for 3D debris and fragments.
7. **G5** only if a conservation gate fails with G4.
8. **G7** speculative.

## Decisions today (gravity-specific)

- A force-solver trait with pluggable backends and a mandatory oracle hook (f64 direct sum on subsets) reporting the metric above.
- Self-gravity is a separate f32 perturbation buffer consumed by the kick; never summed with the central force.
- Morton- or Hilbert-sorted particle order as the canonical storage layout for interacting populations; trees, particle–mesh deposits and contact grids all use it.
- Gather formulations and integer atomics; f32 atomics, f64 and 64-bit atomics only as optional accelerators.
- Forces on an active subset of sinks from all sources without a full rebuild, for later hierarchical timesteps ([T3](07-time-integration.md#t3--hierarchical-hamiltonian-splitting-when-particles-interact)).
- Global and local ring modes are separate scenarios with different solvers.

**Limited application in interactive planetary simulation:** Dehnen's error-estimate acceptance criterion inside a GPU tree (narrows error tails by more than two orders of magnitude, matching pre-registered gates); randomized root-cell placement each step (Barnes 2026, arXiv:2602.06295), which statistically restores translational and rotational invariance and turns systematic tree error into noise (static tests only so far); line-of-centres force realignment for angular momentum (Korobkin et al. 2021); the exact thin-disk Bessel kernel for polar FFT gravity; stochastic Barnes–Hut with level-of-detail control variates (graphics, SIGGRAPH 2025, untested for gravity); ray-tracing-core Barnes–Hut (OptiX; wgpu ray queries are native-only and CubeCL support is UNVERIFIED, likely absent).
