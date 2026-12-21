# How the 16-step method behaves with the moon inside the ring

21 December 2026 · Claude · engine at fc30918 (unchanged ring code) · exploratory

**Question.** If a moon is dropped into the ring, how close can a tracer come before the current step size stops being useful? This sets the removal radius in [the moon-drag design](../../docs/MOON-DRAG.md).

**Earlier work.** EXP-033 onward shows the 16-step method failing in close encounters. ADR-014 flags at 3 Hill radii.

**What I did.** A standalone NumPy copy of the f64 method, against RK4 at 64 substeps per step. 3,000 tracers on circular orbits from 0.55 to 0.85, seed 1, circular moon. Six moon setups, for 3 and 20 starting-moon periods. Run `python moon-in-ring.py`; it took 8.5 minutes.

**What I saw.** Median |Δa| error, then median real |Δa|, after 20 periods, binned by the 16-step method's closest approach:

| Moon | 0–0.3 r_H | 0.3–1 | 1–2 | 2–3 | 3–5 |
|---|---|---|---|---|---|
| 0.7, 10⁻⁵ | 2.3e-1 / 1.1e-1 | 8.7e-3 / 7.4e-2 | 2.5e-3 / 2.6e-2 | 3.3e-5 / 6.0e-3 | 3.7e-7 / 5.5e-4 |
| 0.7, 10⁻⁶ | 7.9e-2 / 3.2e-2 | 5.0e-3 / 2.3e-2 | 9.5e-5 / 1.5e-2 | 5.2e-6 / 1.7e-3 | 1.1e-7 / 2.3e-4 |
| 0.7, 10⁻⁴ | 3.2e-1 / 1.7e-1 | 1.2e-1 / 1.1e-1 | 5.0e-2 / 7.2e-2 | 2.8e-5 / 6.0e-3 | 1.6e-6 / 9.2e-4 |

| Moon | Inside 3 r_H, 16-step | Reference | Tracers they disagree on |
|---|---:|---:|---:|
| 0.7, 10⁻⁵ | 15.2% | 15.3% | 0.10% |
| 0.7, 10⁻⁶ | 4.9% | 4.8% | 0.03% |
| 0.7, 10⁻⁴ | 35.2% | 35.4% | 0.33% |

With the moon at 0.45, 0.9 or 1.0, nothing came inside 3 r_H.

**What it does not show.** Other seeds, eccentric starts, longer runs, repeated drops, or a moon beyond 1.0. The reference's own convergence was not checked, so its results inside 0.3 r_H are not reliable. The medians hide tails: at mass 10⁻⁴ the 95th-percentile error for 2–3 r_H is 2.7e-2.

**On the GPU.** I repeated the removed-set comparison with the real f32 kernel and the f64 method when the mode was built. 10,000 tracers, seed 12, moon moved at step 40, then 785 steps (20 starting-moon periods). Run `COSMOS_REQUIRE_GPU=1 cargo test --release -p cosmos-gpu --test moon_move -- --test-threads=1 --nocapture`.

| Moon | Removed, GPU | Removed, f64 | Different | Kept tracers, position difference: median / max |
|---|---:|---:|---:|---|
| 0.7, 10⁻⁵ | 1,500 | 1,500 | 0 | 1.3e-6 / 7.3e-5 |
| 0.7, 10⁻⁴ | 3,585 | 3,585 | 0 | 6.2e-6 / 1.0e-3 |
| 0.7, 10⁻⁶ | 524 | 524 | 0 | 8.3e-7 / 2.7e-5 |
| 0.6, 10⁻⁵ | 1,132 | 1,131 | 1 | 1.1e-6 / 6.6e-4 |
| 0.85, 10⁻⁵ | 1,062 | 1,062 | 0 | 1.1e-6 / 3.9e-5 |

At 1M tracers, a run with two drops and a mass edit removed 205,263 tracers, and one tracer differed from f64 (`cosmos-bench replay check --file FILE --control`). Both sides use the same 16-step method, so this checks the f32 arithmetic and the removal rule. It does not check the physics.

**Next.** Stop here. The mode uses 3 r_H. Showing scattered tracers would need an encounter solver.
