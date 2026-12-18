# Ring lanes: validation report

**Verdict: the lanes are physical first-order mean-motion resonances with the moon, at 2:1, 3:2 and 4:3.** Every pre-registered criterion on the lanes passes (A1–A5, A9). Two of the integrator-trust criteria fail at the 8,000-period horizon, A6 and A8. A post-hoc experiment (E1) shows that this f32 error changes the shape of the lanes by a few percent and does not change where they are or whether they exist. GPU f32 Wisdom–Holman is trustworthy at the ~1% level to about 2,000 moon periods. Beyond that it is reliable for lane positions and existence, with a growing few-percent error on amplitudes.

- Protocol, committed before any run: [ring-lanes-protocol.md](ring-lanes-protocol.md) (e3170ca)
- Generated results and figures: [ring-lanes/results.md](ring-lanes/results.md) (4c98524); data in `baselines/phase2b-lanes.json`
- Post-hoc E1: [ring-lanes/e1-results.md](ring-lanes/e1-results.md); data in `baselines/phase2b-lanes-e1.json`
- Hardware: RTX 5060 Ti (Vulkan, driver 621.47), Ryzen 7 9700X, Rust 1.100.1

## What was observed and what was predicted

The viewer showed thin dark lanes after about 7,575 moon periods. In the screenshot I read them at roughly 0.74, 0.77 and 0.82. Measured from simulation state, they are at 0.6305, 0.7635 and 0.8255. The "0.74" was a misreading of the 3:2 lane; the 2:1 lane sits close to the planet marker in that view.

| Resonance | Predicted a_res (a_m = 1) | Measured lane (3 seeds) | Depth | z | Eccentricity peak |
|---|---:|---|---:|---:|---:|
| 2:1 | 0.6300 | 0.6305, 0.6295, 0.6305 | −43.5% | −25.5 to −27.8 | 0.6305 (e = 0.012) |
| 3:2 | 0.7631 | 0.7635 (all three) | −43.2% | −27.1 to −32.0 | 0.7635 (e = 0.014) |
| 4:3 | 0.8255 | 0.8255 (all three) | −44.5% | −29.2 to −31.5 | 0.8255 (e = 0.011) |

Bins are 0.001 wide, so every lane lies within one bin of its prediction. Second- and third-order resonances (5:3, 7:5, 7:4) show no lane above 5σ, as P1 predicted. A faint, sub-threshold dip near 7:5 is visible in [fig2](ring-lanes/fig2-deficit-seeds.svg).

![deficit, three seeds](ring-lanes/fig2-deficit-seeds.svg)

## Acceptance criteria (pre-registered)

| Criterion | Result | Key measurement |
|---|---|---|
| A1 statistics | **pass** | Each lane has z < −25 in every seed. The three moon-off controls have max \|z\| of 0.02–0.04 |
| A2 location | **pass** | Offsets from the resonances are +0.0005, +0.0004 and +0.0000 |
| A3 scaling | **pass** | a_m = 0.95: lanes at 0.5985 / 0.7255 / 0.7845 / 0.8185 against predictions 0.5985 / 0.7250 / 0.7842 / 0.8187, including 5:4, which only enters the ring here. a_m = 1.08: 0.6805 / 0.8245 against 0.6804 / 0.8242. At the old a_m = 1 positions, z is between −0.3 and +3.0 |
| A4 timestep | **pass** | At 32 and 64 steps, the lanes are within 0.001 of their 16-step positions and depths agree within 0.1–2.1σ. χ²/dof between the 16- and 64-step profiles is 0.13 |
| A5 stroboscopic | **pass** | At 8,000.29 against 8,000 periods, depth changes are 0.4–0.6σ |
| A6 GPU f32 vs CPU f64 WH | **fail** | 3:2 band mean e is −10% at 4,000.61 and −6% at 8,000. Per-tracer \|Δa\|/a p99 reaches 4×10⁻⁴ (gate 10⁻⁴). The 4:3 and control bands pass |
| A7 RK4 reference | **pass** | Refining RK4 256 → 512 changes band means by under 1%. GPU and CPU WH agree with RK4-512 within 1% at 500, 1,000.37 and 2,000 periods |
| A8 Jacobi | **fail** | GPU median drift is 2.0×10⁻⁷ and p99 2.4×10⁻⁶ (within their limits), but the median grows ×4.2 from 1,000 to 8,000 periods (gate ×2), so the drift is secular. CPU f64 WH median is 5.5×10⁻⁹ (pass) |
| A9 eccentricity | **pass** | Mean e by initial radius peaks at offsets +0.0005, +0.0004 and +0.0000 |

By the verdict rule, the lanes are physical resonances, because A1–A5 and A9 all pass. The GPU integrator is **not** trusted at 8,000 periods by the pre-registered standard, because A6 and A8 fail. The thresholds were not changed.

## Why A6 and A8 fail, and what it means (post-hoc)

The subset tables in [results.md](ring-lanes/results.md) show four things:

- GPU, CPU f64 WH and RK4 agree on every band within about 1% up to 2,000 periods.
- The 3:2 band mean e oscillates in time (1.79, 1.61, 1.90, 1.32 and 1.78 ×10⁻² at the snapshots). Its 96 tracers all start circular, so they librate coherently, and a band mean of them depends on libration phase.
- Only that band diverges between GPU and CPU after 2,000 periods. The 4:3 and control bands stay within about 1–2%.
- The per-tracer f32-against-f64 |Δa|/a grows about four-fold per doubling of time: 3×10⁻⁶, 6×10⁻⁶, 2.5×10⁻⁵, 8×10⁻⁵ and 3.7×10⁻⁴.

This fits f32 rounding slowly shifting the libration phase of individual resonant tracers. A6 is partly a phase-sensitive statistic, but its failure is still a real f32 effect.

**E1 tests the question at the level of distributions.** It used 200,000 identical tracers integrated to 8,000 periods by both GPU f32 polar WH and CPU f64 WH. It was not pre-registered; it was designed after seeing A6.

| t (periods) | χ²/dof between f32 and f64 lane profiles | Eccentricity profile, relative RMS difference | Lane positions (f32 / f64) |
|---:|---:|---:|---|
| 500 | 0.001 | 0.12% | identical |
| 2,000 | 0.010 | 0.42% | identical |
| 4,000.61 | 0.022 | 1.16% | identical |
| 8,000 | 0.045 | 3.51% | within one bin; 3:2 depth 46.5% against 40.4% |

These χ² values are conservative: the two runs share initial conditions, so their profile difference is much smaller than independent Poisson noise.

![E1](ring-lanes/fig10-e1-f32-vs-f64.svg)

**Interpretation.** f32 representation error is real, grows with time, and concentrates in resonant tracers. At 8,000 periods it is about 3.5% on the eccentricity profile and a few percentage points on lane depth. Lane existence and positions are unaffected. The secular Jacobi drift in A8 is consistent with this: the median grows about linearly, roughly 2.5×10⁻¹¹ per moon period after 2,000 periods.

## Rejected explanations

| Explanation | Evidence against it |
|---|---|
| Step-size resonance | At 16 steps, aliasing needs harmonics j ≥ 28, with amplitude ≲ (r/a_m)²⁸ ≈ 10⁻³. One alias radius (0.6287, j = 39) falls near the 2:1 lane. But the lanes are identical at 32 and 64 steps, where every alias moves (A4: χ²/dof 0.13, positions within 0.001), and the lanes move with the moon (A3). |
| Statistical fluctuation | z of −25 to −32 in every seed. The controls never exceed \|z\| = 0.04. |
| Rendering artifact | All observables come from simulation state, not images. A1 holds on state histograms. |
| Stroboscopic sampling | Lanes at 8,000.29 periods match 8,000 (A5). Several snapshot times are non-integer. |
| f32 representation | E1: identical lanes from CPU f64 WH on identical tracers. RK4 matches up to 2,000 periods (A7). |
| Integrator-specific dynamics | RK4 is a different method in a different frame, and it integrates the moon numerically rather than analytically. Its band eccentricities match WH within 1% up to 2,000 periods. |

## Physical picture

The tracers are massless and collisionless. At a first-order resonance the moon pumps eccentricity, peaking at e ≈ 0.011–0.014 ([fig5](ring-lanes/fig5-eccentricity.svg)), so the radii of resonant tracers sweep a(1 ± e). Mass is not removed but redistributed. Each lane is flanked by over-dense shoulders of about +25–30% ([fig2](ring-lanes/fig2-deficit-seeds.svg)). The lanes deepen over the first few hundred periods and then fluctuate at about −40 to −50% ([fig7](ring-lanes/fig7-depth-vs-time.svg)).

**P5 was only partly right.** Deficits in semi-major axis are shallower than deficits in radius, but not much shallower: −24%, −36% and −27% against −43% to −45% ([fig6](ring-lanes/fig6-a-vs-r.svg)). Resonant libration exchanges semi-major axis as well as eccentricity, so the lanes are not purely radial spreading.

With the moon at a_m = 0.95, the outer ring also shows untabulated dips near 0.885 a_m. That is consistent with the 6:5 first-order resonance, which was not in the protocol table and is not part of any criterion.

![moon radius](ring-lanes/fig4-moon-radius.svg)

## Assumptions

- The tracers are massless and collisionless. They have no self-gravity, viscosity or collisions, so resonances excite but never clear. Real rings with dissipation would behave differently.
- The moon is on a fixed circular orbit at mass ratio 10⁻⁵, with no moon-mass edits. The planet is a point mass with no oblateness, so resonance locations do not shift through precession.
- Initial tracer orbits are exactly circular and coplanar at uniform surface density.
- Σ(r) uses planet-centred cylindrical radius. The moon-off control uses the same massless-moon code path.

## Limitations

- RK4 covers 2,000 periods on 256 tracers. Beyond that, agreement rests on CPU f64 WH (E1, 200k tracers) and on timestep convergence, not on an independent method.
- At 8,000 periods, GPU f32 amplitudes carry a few-percent error that grows with time. Quantitative work beyond about 2,000 periods should use the CPU f64 reference, or wait for an improved f32 representation.
- GPU Jacobi drift is secular. Extrapolating linearly, the median reaches 10⁻⁶ after roughly 40,000 periods, which was not tested.
- One fixture, one moon mass and one GPU.

## Deviations from the protocol

1. The protocol table hand-rounded two higher-order entries: 7:5 is 0.79906, not 0.79892, and 7:4 is 0.68858, not 0.68833. The code uses exact values. Both differences are under 0.0003, a tenth of the location tolerance, and neither resonance is claimed as a lane.
2. Moon-off controls run as a massless moon (G·m = 0) through the same RingSim path. Kicks vanish exactly.
3. E1 was added after seeing A6 and is labelled post-hoc throughout. It does not change any pre-registered verdict.

## Implications for the engine

- The viewer at 16 steps per inner orbit shows real resonance physics. The lanes are not artifacts.
- A follow-up should reduce the f32 secular drift, and with it the libration phase error: for example compensated residual updates, or an f64-emulated phase. It should then be re-gated with A6 and A8. That work is kept separate from this milestone, as are the encounter fallback and adaptive reconstruction.

## Reproduce

```sh
cargo run --release -p cosmos-bench -- lanes       # pre-registered runs, ~4.5 min on the RTX 5060 Ti
cargo run --release -p cosmos-bench -- lanes-f64   # post-hoc E1, ~5.5 min, 16 CPU threads
```

Both regenerate `docs/validation/ring-lanes/` and `baselines/phase2b-lanes*.json`.
