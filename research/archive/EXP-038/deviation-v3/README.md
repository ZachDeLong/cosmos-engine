# EXP-038 deviation D1: V3 threshold failure, diagnosed as f64 roundoff

**What failed.** Verification V3 compares production KDK on the grid shifted by −Δt/2, synchronised by P = K(½)D(½), with DKD started from C₅(real₀). The protocol required agreement within 1e-12 r₀. The measured maximum was 1.03e-9 r₀ at 500 periods and 2.80e-9 r₀ at 1000.37 periods ([../verify/verify.md](../verify/verify.md)). V3 is a stop-rule check, so the main suites were held until the cause was found.

**Diagnosis** (after the freeze, before any main suite). The scratch program is [diag.rs](diag.rs), its manifest [Cargo.toml.txt](Cargo.toml.txt) and its output [output.txt](output.txt). It used 256 tracers of `ring_fixture(4096, 20261217)` at 16 spp for 500 moon periods, and measured the maximum |Δr|/r₀ between pairs of runs that are mathematically identical:

| Pair | max \|Δr\|/r₀ |
|---|---:|
| DKD against the same DKD with x₀ scaled by (1 + 1e-15). The label in output.txt says 1e-16, but the code uses 1e-15 | 1.20e-9 |
| DKD against DKD with the first half drift split into two quarter drifts | 1.14e-9 |
| Plain incumbent KDK against KDK with its drift split in two | 1.10e-9 |
| DKD against shifted KDK + P (the V3 comparison) | 9.78e-10 |

Any reformulation that is exact in real arithmetic changes the result by about 1e-9 r₀ after 500 periods. The worst tracers are inner, non-resonant ones, so the growth is shear amplification of f64 rounding along the orbit. The V3 difference is at that floor. The operator ordering, shifted grid and synchronisation are therefore equivalent to the DKD reference to f64 precision. The 1e-12 threshold was set without this floor in mind.

**Consequence.**

- V3 is recorded as **failed against its stated threshold**, with the cause attributed to f64 roundoff.
- The main suites then ran unchanged. No setting, threshold or prediction was altered.
- The floor is 1e-9 r₀ in position, about 1e-9 rad in phase, at 500 periods, growing roughly linearly. Any predicted quantity below about 1e-8 at 8000 periods is limited by it. That affects FULL64 against Radau (H11) and FULL16's phase.

**V2** (not a stop check) also missed its threshold: 3.64e-12 against 1e-15. Evaluating TwoBody with a shifted epoch, (kΔt − (epoch + Δt/2)), differs from ((k − ½)Δt − epoch) by one rounding of t ≈ 3×10⁴. That gives ~4e-12 in the moon's angle. The 1e-15 threshold ignored the magnitude of t. A GPU ephemeris in f32 is coarser than either.
