# Ring patch: mesh gravity

Design · 22 December 2026 · Claude · **Proposed, nothing built on the GPU.** Last physics step of [the ring patch](RING-PATCH.md). Evidence (Tier 2): [note](../research/notes/ring-patch-mesh.md), [CPU version](../research/notes/ring-patch-mesh.rs), and [the formulas below in numpy](../research/notes/ring-patch-mesh.py) (`design`), which give the same pull. No accuracy claim.

**Recommended: a 3D mesh that leans with the patch and is open above and below, plus near pairs by hand.** The pull is within 0.5% of exact. A flat mesh was 24% off in wakes.

## 1. Settings

Units: particle radius 1, orbital rate 1, mass 1. L is the patch side, m the mesh nodes along it (a power of two), h = L/m, K the number of layers and H the distance between them, G = 12 × (Hill ratio)³. The critical wavelength is λ = 48π × (Hill ratio)³ × depth.

| | Value | Why |
|---|---|---|
| h | 2 to 3 radii. Choose the particle count to land there | Sets the near cutoff |
| Split a, near cutoff R | a = 0.65/h, R = 2.2/a = 3.4h (about 8.5 radii) | Larger a: the error rises fast. R = 2.6/a: a third more pairs for almost nothing |
| Spline | Cubic, 4 points per axis | 3 points: 1.2 to 1.6% error, over the limit |
| Layer distance H | 0.8h | At H = h the pull towards the middle plane is too weak: 0.7% error in thin wakes instead of 0.35% |
| Layers K | At least 0.6 λ/H + 4: **16 up to λ = 40 radii**, 28 at 80, 52 at 160, about 70 at 220 (density 2, Hill ratio 0.9) | Wakes get thicker with λ. At λ = 160, 16 layers gave a 7% error |

## 2. Formulas

**Lean.** s = shift/L − round(shift/L), with `shift` from `patch.rs`. Use y′ = y + s x, wrapped to the patch. In (x, y′) the patch is periodic at every moment, so particles go straight onto the mesh and no column is shifted or interpolated.

**Spread.** Mesh positions are gx = (x/L + ½)m, gy = (y′/L + ½)m, gz = clamp(z/H, ±(K/2 − 2)) + (K − 1)/2. With t the fraction of g, nodes floor(g) − 1 to floor(g) + 2 get weights w = [(1−t)³, 3t³−6t²+4, −3t³+3t²+3t+1, t³]/6 and slopes w′ = [−(1−t)², 3t²−4t, −3t²+2t+1, t²]/2. Add round(2²⁴ wx wy wz) to 64 nodes with u32 atomics: a node overflows only above 255 particles, and about 5 fit. Whole numbers add up the same in any order, so a replay stays exact.

**Solve.** Transform each layer in x and y. For mode (i, j), both signed, kx = 2π(i + s j)/L, ky = 2πj/L and k is their length:

Φ_c = B(i) B(j) / (L² k) × Σ_d T(|c−d|, k) ρ_d, with B(i) = [6 / (4 + 2 cos(2πi/m))]²

At k = 0 use Z(|c−d|)/L² in place of T/(L² k). From k = 9a up, Φ is 0. T and Z are made once on the CPU in f64, from their values at height z = qH: T = π [e^(kz) erfc(k/2a + az) + e^(−kz) erfc(k/2a − az)] and Z = −2π [z erf(az) + e^(−a²z²)/(a√π)]. **Then divide out the spline in z:** put q = 0 to 64 and back to 1 on a ring of 128 (twice that if K is over 64), Fourier transform, divide by [(4 + 2 cos θ)/6]² with θ = 2πj/128, transform back, keep q < K. T has 4,097 values of k from 0 to 9a, with straight lines between them.

**Mesh pull.** Transform back without scaling. a_y = (G/h) Σ wx w′y wz Φ, a_x = (G/h) Σ w′x wy wz Φ + s a_y, a_z = (G/H) Σ wx wy w′z Φ.

**Near pull.** For every pair closer than R, with d the separation from the other particle, add −G d S(r):

S = 1/max(r², 4)^1.5 − [1 − erfc(ar) − (2ar/√π) e^(−a²r²)] / r³

The first term is the CPU model's rule, cap included. The second takes back what the mesh gave. In it, use r² of at least 0.25, and Abramowitz and Stegun 7.1.26 for erfc, which shares the exponential.

## 3. Passes and buffers

1. Half move with the sort on: `drift` to `reorder`.
2. Spread. Counters: u32, m × m × K, **67 MB at 1 million** (m = 1,024, K = 16). Denser patches are thicker but narrower, so about the same.
3. Counters to f32, then clear them. Mesh: f32, 67 MB, reused for Φ.
4. Real transform along y, complex along x. Spectrum: m × (m/2 + 1) × K, two parts, 67 MB: j from 0 to m/2 is enough. Twice that if it cannot run in place.
5. Kernel across the layers of each column. Tables: 4,098 K floats, 0.3 MB.
6. Complex back along x, real back along y.
7. Read the mesh pull, add near pairs, kick. Like `contacts`, but out to 5 columns of cells instead of 1, each as long as R allows. Launch it unchecked: bounds checks made direct sum 38% slower.
8. Half move, sort again, contacts. At 1 million, particles at the edges move 12 radii in half a step, too far to reuse the first sort.

**Transform.** CubeCL 0.11.4 has none. [`cubek-fft` 0.3.1](https://docs.rs/crate/cubek-fft/0.3.1), from the same authors, has all four calls. They type-check against our pins once `cubecl` gets the feature `stdlib`. I have not run them. Powers of two, any axis, one pass per axis up to 4,096 points (with 32 KB of shared memory). Its inverse real transform divides by m, so multiply by m. It keeps its bounds checks. If it is slow, write one kernel for 256 to 1,024 points.

## 4. Cost on the RTX 5060 Ti: an estimate, no mesh pass was measured

Milliseconds per step at depth 0.5 with wakes, likely (range). Direct sum takes 10 ms at 60,000, measured. Denser patches have more near pairs, 145 a particle at density 1 and 228 at 2 against 64: about 1.5 and 3 ms more at 1 million.

| | 100,000 (m = 256) | 300,000 (512) | 1 million (1,024) |
|---|---:|---:|---:|
| Collisions, two sorts, from [measured](../research/notes/ring-patch-gpu.md) passes | 0.1 | 0.2 | 1.4 (1.3–1.9) |
| Spread: 64 atomic adds a particle at 40 billion/s (16–120). **Weakest number** | 0.2 | 0.5 | 1.6 (0.5–4.0) |
| Transforms, kernel: 52 bytes a node at 300 GB/s (150–400) | 55 MB, 0.2 | 218 MB, 0.7 | 872 MB, 2.9 (2.2–5.8) |
| Near pairs at 80 billion/s (30–300), reading the mesh | 12M, 0.3 | 30M, 0.7 | 86M, 2.1 (1.0–4.9) |
| **Total** | **0.8 (0.4–1.6)** | **2.1 (1.2–4.6)** | **8 (5–17)** |

## 5. Must pass on the GPU

1. **Transform alone:** there and back within 10⁻⁵, and timed at 16 × 1,024² before anything else is built.
2. **Same pull as the CPU version**, even and with wakes, at three offsets of the edge, and at 1 million (`tile=8`): within 0.1% overall, a third of the method's own error. Rounding and the half spectrum give at most 0.005%. If it is far more, look at the transform's sines first.
3. **Two runs, same bits**, 20 orbits.
4. **Same wakes as direct sum** in patches 10 λ wide: c² within 5%, angles within 2.5°. Eight seeds each, because four understated the scatter on the CPU. Not in narrower patches: there direct sum is the less exact of the two.
5. **One step with wakes takes at most 12 ms** at 1 million. Otherwise report the largest size that passes.

## 6. When to give up

- **Transforms over 6 ms at 1 million**, even with our own kernel. First try m = 512: four times the near pairs, a quarter of the mesh.
- **Over 12 ms at 300,000 with wakes.** The gain over direct sum is then too small, and a tree is worth another look.
- **Near pairs over half the step.** First try 5-point splines with a = 0.8/h: a third fewer pairs, same error.
- **Revisit** for a moonlet or mixed particle sizes: neither was tried.
