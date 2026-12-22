# Ring patch: mesh gravity

Design · 22 December 2026 · Claude · **Built, and in use above 60,000 particles and on slower cards ([ADR-047](../decisions/ADR-047.json)).** Part of [the ring patch](RING-PATCH.md). Evidence (Tier 2): [the trial on the GPU](../research/notes/ring-patch-mesh-gpu.md), [other shapes and a slower card](../research/notes/ring-patch-any-card.md), [note](../research/notes/ring-patch-mesh.md), [CPU version](../research/notes/ring-patch-mesh.rs), and [the formulas below in numpy](../research/notes/ring-patch-mesh.py) (`design`), which give the same pull. No accuracy claim.

**Recommended: a 3D mesh that leans with the patch and is open above and below, plus near pairs by hand.** The pull is within 0.55% of exact. A flat mesh was 24% off in wakes.

## 1. Settings

Units: particle radius 1, orbital rate 1, mass 1. L is the patch side, m the mesh nodes along it (a power of two), h = L/m, K the number of layers and H the distance between them, G = 12 × (Hill ratio)³. The critical wavelength is λ = 48π × (Hill ratio)³ × depth.

| | Value | Why |
|---|---|---|
| h | 2.4 to 15.5 radii, whichever is fastest (section 4) | A finer mesh costs more, a coarser one means more near pairs. The error grows slowly: 0.25% at 3.1 radii, 0.33 at 6.3 and 0.40 at 12.5 in the same wakes, and 0.44 at 15.5 in a thin, even patch |
| Split a, near cutoff R | a = 0.65/h, R = 2.2/a = 3.4h | Larger a: the error rises fast. R = 2.6/a: a third more pairs for almost nothing |
| Spline | Cubic, 4 points per axis | 3 points: 1.2 to 1.6% error, over the limit |
| Layer distance H | 0.8h | At H = h the pull towards the middle plane is too weak: 0.7% error in thin wakes instead of 0.35% |
| Layers K | At least 0.6 λ/H + 4, from 16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80 or 96. λ is that of the largest Hill ratio a player can set, so that nothing is made anew while a patch runs | Wakes get thicker with λ. At λ = 160, 16 layers gave a 7% error |

## 2. Formulas

**Lean.** s = shift/L − round(shift/L), with `shift` from `patch.rs`. Use y′ = y + s x, wrapped to the patch. In (x, y′) the patch is periodic at every moment, so particles go straight onto the mesh and no column is shifted or interpolated.

**Spread.** Mesh positions are gx = (x/L + ½)m, gy = (y′/L + ½)m, gz = clamp(z/H, ±(K/2 − 2)) + (K − 1)/2. With t the fraction of g, nodes floor(g) − 1 to floor(g) + 2 get weights w = [(1−t)³, 3t³−6t²+4, −3t³+3t²+3t+1, t³]/6 and slopes w′ = [−(1−t)², 3t²−4t, −3t²+2t+1, t²]/2. Add round(u wx wy wz) to 64 nodes with u32 atomics. Two layers next to each other share a word, 16 bits each, which halves the additions. A particle's lowest layer may be even or odd, so there are two sets of words. u is the largest power of two that leaves room for twice the densest packing, 0.306 H h² particles per node. Whole numbers add up the same in any order, so a replay stays exact.

**Solve.** Transform each layer in x and y. For mode (i, j), both signed, kx = 2π(i + s j)/L, ky = 2πj/L and k is their length:

Φ_c = B(i) B(j) / (L² k) × Σ_d T(|c−d|, k) ρ_d, with B(i) = [6 / (4 + 2 cos(2πi/m))]²

At k = 0 use Z(|c−d|)/L² in place of T/(L² k). From k = 9a up, Φ is 0. T and Z are made once on the CPU in f64, from their values at height z = qH: T = π [e^(kz) erfc(k/2a + az) + e^(−kz) erfc(k/2a − az)] and Z = −2π [z erf(az) + e^(−a²z²)/(a√π)]. **Then divide out the spline in z:** put q = 0 to 64 and back to 1 on a ring of 128 (twice that if K is over 64), Fourier transform, divide by [(4 + 2 cos θ)/6]² with θ = 2πj/128, transform back, keep q < K. T has 4,097 values of k from 0 to 9a, with straight lines between them.

**Mesh pull.** Transform back without scaling. a_y = (G/h) Σ wx w′y wz Φ, a_x = (G/h) Σ w′x wy wz Φ + s a_y, a_z = (G/H) Σ wx wy w′z Φ.

**Near pull.** For every pair closer than R, with d the separation from the other particle, add −G d S(r):

S = 1/max(r², 4)^1.5 − [1 − erfc(ar) − (2ar/√π) e^(−a²r²)] / r³

The first term is the CPU model's rule, cap included. The second takes back what the mesh gave. The bracket over r³ is a³ times a smooth function of a²r²: a polynomial of degree 7 is good to 4 × 10⁻⁶ and needs no exponential (`given` in `mesh.rs`).

## 3. Passes and buffers

The transform is our own ([`mesh.rs`](../crates/cosmos-gpu/src/mesh.rs)): CubeCL 0.11.4 has none. A cube takes one line and works in shared memory, four points a thread, with angles from a table made in f64. Two real layers go into one complex layer, so 16 layers are eight complex ones, and one kernel does for both axes and both ways.

1. Half move, sort: `drift` to `reorder`.
2. Spread. Counters: u32, m × m × K. 17 MB at 1 million (m = 512, K = 16), 67 MB at 2 million (1,024).
3. Rows: read the counters, transform along y, write the complex mesh (as large again). Read all before writing any, or each read waits for the last. Then clear the counters.
4. Columns: transform along x.
5. Kernel across the layers. The waves (i, j) and (−i, −j) together give both layers of a pair apart, so a thread does the two at once. Table: 4,098 K floats, the same for every patch.
6. Columns and rows back.
7. Read the mesh pull, kick.
8. Near pairs, kick. Like `contacts`, but over as many columns of cells as R covers. A column is one run in memory, or two where it wraps.
9. Half move, sort again, contacts.

All passes over particles and the mesh run without CubeCL's bounds checks.

## 4. Speed

Milliseconds per step on the RTX 5060 Ti, depth 0.5, with wakes. Direct sum takes 10 ms at 60,000.

| 60,000 | 100,000 | 300,000 | 1 million | 2 million | 3 million |
|---:|---:|---:|---:|---:|---:|
| 0.28 | 0.41 | 1.22 | 4.03 | 8.65 | 12.4 |

On the graphics built into a Ryzen 7 9700X, evenly spread: 4.7 ms at 60,000 (direct sum: 284), 8.1 at 100,000, 20 at 250,000, 44 at 500,000 and 96 at 1 million.

**The shape is tried, not looked up** (`patch_fit.rs`). The two cards want different ones: that chip has little cache, so it is slow with large meshes, and at 500,000 particles 256 nodes a side beat the 512 of the RTX by a third. The costs of each part on both cards give at most two candidates. Both run a few steps on the new patch, with near pairs counted higher because clumps will come, and the second must win by 10%.

**In pieces.** A step can be cut into its passes, and long passes into pieces of the mesh or of the particles, so that a step longer than a frame is spread over several. The kernels take the place where they start. The state from before the step stays in place for the drawing, and the result has the same bits.

## 5. Tests

| | Limit | Result |
|---|---|---|
| Transform alone | There and back within 10⁻⁵. At most 6 ms at 16 × 1,024² | 2.2 × 10⁻⁷, 2.0 ms |
| Same pull as the CPU version | 0.1% overall, a third of the method's own error | 0.004 to 0.057%. **Over the limit, 0.27%, with nodes 15.5 radii apart** in a patch of depth 0.1: a counter with room for so large a node has a coarse unit |
| Two runs | Same bits | Same after 10,000 steps |
| Same wakes as direct sum, eight seeds each, patches 10 λ wide (in narrower ones direct sum is the less exact of the two) | c² within 5%, angles within 2.5° | c² −2.4 ± 2.1% at depth 0.5 and −1.9 ± 1.0% at 0.6, angles within 0.35° |
| A step at 1 million with wakes | 12 ms | 4.03 ms |
| A step in pieces | Same bits as a whole one | Same |
| All tests on the second card | Pass | Pass |

## 6. Still open

- **Not tried:** a moonlet, mixed particle sizes, wakes at depths other than 0.5 and 0.6, a third card.
- **To go faster:** near pairs and the two sorts are the largest parts above 1 million. A mesh of 768 nodes would sit between 512 and 1,024. Taking the pull where the contacts already need the sort would save one of the two, but changes the model, so the wake test would have to be repeated.
