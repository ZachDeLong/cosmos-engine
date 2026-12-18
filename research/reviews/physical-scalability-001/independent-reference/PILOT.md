# Pilot (exploratory)

Run on 18 December 2026, before the [protocol](PROTOCOL.md) was frozen. **Exploratory:** small, chosen for cost and plumbing, and seen before the thresholds were set. Nothing here is a confirmatory result. Raw outputs:

- [runs/pilot-500/](runs/pilot-500/): `compare.json`, `compare.md`, `setup-check.txt`
- [runs/pilot-verify-1000/](runs/pilot-verify-1000/)

Hardware: the Windows desktop (16 logical CPUs), release build, `--threads 16`. Repository HEAD at run time: recorded in each JSON's `metadata`.

## What was run

1. **Setup check.** The existing CPU f64 WH at 16 steps per inner orbit was rerun on the full A6 subset (256 tracers) to 500 periods. Band means were compared with the committed baseline.
2. **Two-body.** The Kepler problem at a = 0.7, e ∈ {0, 0.1, 0.5, 0.9}, 1,000.37 orbits. Methods: Radau ε_b 1e-9 and 1e-10, and GBS 1e-15. Also the fixed-step order test on x″ = −x.
3. **Ring.** 8 tracers (2 per band: 3:2, 4:3, control and 2:1, evenly spaced within each band) to the first protocol epoch, 500 periods. Methods: Radau 1e-9 with the tangent vector, Radau 1e-10, GBS 1e-15, and CPU WH at 16, 32 and 64.

## Observations

**The setup is identical to the original run.** Rerun WH16 band means equal the baseline `cpu_wh` to 5.8e-16 (3:2), 3.4e-15 (4:3) and 3.0e-14 (control) relative. The small residual comes from computing eccentricity with an algebraically equivalent formula. Fixture, subset selection, Δt₁₆ and epochs all match.

**Gauss–Radau behaves as the method should.**
- Fixed-step order: 14.8 (3→4 steps per period), then a round-off floor at about 3e-15.
- Two-body errors at 1,000.37 orbits: |Δλ| between 7e-12 and 4e-11 rad, |Δa|/a about 1e-14, energy about 1e-14.
- Phase error grows faster than Brouwer's law: about t^2.3 between 100 and 1,000 orbits, which points to a small systematic energy drift. This is a known limitation of this implementation (see the README). Extrapolated to 20,000 orbits it stays near 1e-7 rad or below.

**GBS is independent but about 1000× less accurate.** At 1,000.37 orbits, |Δλ| runs from 2e-10 (e = 0) to 1e-8 (e = 0.5) rad, and |Δa|/a from 2e-14 to 3e-12. Round-off in the extrapolation sets this floor even after the tableau was switched to step increments. That is adequate for a cross-check, far below the A6 tolerances.

**The reference is self-consistent at 500 periods (8 tracers).**

| Comparison | p99 \|Δa\|/a | p99 \|Δλ\| |
|---|---|---|
| Radau 1e-9 vs 1e-10 | ≤ 1.2e-14 | ≤ 2.7e-11 rad |
| Radau vs GBS | ≤ 6.8e-13 | ≤ 1.1e-9 rad |

**CPU WH error is pure second-order truncation at 500 periods.** In every band, the median |Δa|/a against the reference falls by 4.0 per halving of Δt:

| Band | WH16 | WH32 | WH64 |
|---|---|---|---|
| 3:2 | 8.01e-8 | 2.00e-8 | 5.01e-9 |
| 4:3 | 9.31e-9 | 2.32e-9 | 5.81e-10 |
| control | 5.72e-8 | 1.43e-8 | 3.58e-9 |
| 2:1 | 1.08e-7 | 2.71e-8 | 6.79e-9 |

|Δλ| behaves the same way. WH16's error is about six orders of magnitude above the reference uncertainty.

**No sensitivity at 500 periods.** MEGNO ⟨Y⟩ was 1.3–1.6 for resonant tracers and 2.00 for controls, all regular. amp_a was 0.5–2.5, far below the pointwise-sensitivity level of 167.

These 500-period numbers say nothing about 8,000 periods, where the original A6 and A8 failures occur.

## Cost

Thread time per tracer per moon period, measured on the 8-tracer pilot, extrapolated linearly to the full sample (304 tracers × 8,000.29 periods):

| Run | Steps per inner orbit | Force evaluations per step | Extrapolated thread-hours |
|---|---:|---:|---:|
| Radau 1e-9 + tangent | 40.3 | 22.3 | 0.18 |
| Radau 1e-10 | 56.0 | 20.2 | 0.15 |
| GBS 1e-15 | 26.5 | 51.3 | 0.18 |
| CPU WH 16–128 | — | — | < 0.01 (seconds) |
| Two-body verification, 20,000 orbits | — | — | ≈ 0.03 |

The total is about 0.55 thread-hours, or 2–5 minutes of wall time on 16 threads. That is small enough to run in full, so no reduced design is needed.

The full run is held back anyway, for two reasons:
- The repository requires the protocol to be committed first.
- It should not overlap the in-progress FP32 timing measurements on the same machine.

Linear extrapolation is reasonable because step counts scale with elapsed time for regular orbits. A chaotic tracer could take more steps, and the confirmatory run records actual counts.

## Choices fixed after the pilot

- GBS tolerance 1e-15 (1e-13 and 1e-14 had erratic step control and errors of about 1e-9 at 100 orbits). Minimum extrapolation row 5, step growth capped at ×2.
- Radau ε_b = 1e-9 as primary (the IAS15 default) and 1e-10 as refinement.
- CPU WH levels 16–128 for the truncation-order test.
- All thresholds in the protocol. Those for V1–V3 and R1 were set with the 100- and 1,000-orbit two-body results and the 500-period ring results in view, by extrapolating the observed growth. They are disclosed as informed by this pilot.
