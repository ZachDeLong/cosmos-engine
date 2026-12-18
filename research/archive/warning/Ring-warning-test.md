# Cosmos • Can 256 orbits warn us when reconstruction fails?

17 December 2026 · Exploratory CPU study for Phase 2

Keep Phase 0A unchanged. For the later ring demo, test a two-stage rule. Check 256 independently advanced tracers. If their 99th-percentile position error reaches 0.075% of initial radius, run a larger independent audit before deciding to refine or replay. A warning is a request for more evidence. The acceptance limit stays at 0.1%. The second-stage policy has not yet been tested.

## Results

A separate audit of 8,192 unseen trajectories first exceeded 0.1% p99 at orbit 19 for the lighter moon and orbit 10 for the heavier one. At the previous checkpoints it measured 0.0879% and 0.0986% respectively. Checks were once per orbit, so the exact crossing times are unknown.

Each entry gives the percentage of 1,000 probe subsets that had raised at least one warning by the first failing audit. The final columns count subsets that had already warned at an earlier checkpoint.

| Rule with 256 probes | Light, by 19 | Heavy, by 10 | Light, before 19 | Heavy, before 10 |
|---|---:|---:|---:|---:|
| Sample p99 ≥ 0.1% | 51.0% | 61.9% | 9.9% | 12.4% |
| Sample p99 ≥ 0.075% | 99.0% | 96.8% | 80.0% | 53.9% |
| Any single probe ≥ 0.1% | 99.1% | 98.0% | 80.5% | 80.8% |

The single-probe alarm had a median first warning at orbit 7 for the heavy moon. The 0.075% p99 rule warned at orbit 9 on median. This is why a warning should initially trigger an audit, rather than immediately abandoning the approximation. Increasing to 512 probes at 0.075% caught 100% and 99.6% by the first failing checkpoint. The extra work still needs timing.

## Interpretation and boundaries

- These are overlapping random samples of a fixed pool of 4,096 directly integrated test trajectories in two simulations. Each subset uses the same identities across time, sampled without replacement within the subset. They are disjoint from the 8,192 audit labels and the 8,256 interpolation nodes. The subsets are not independent universes. Both scenarios used the same initial label distribution and seeds.
- The 129 × 64 grid interpolates deviations from unperturbed circular motion using local cubic interpolation. Initial radii are 0.55–0.85 with uniform area density for test particles. Planet mass and separation are one. Moon mass ratios are 0.00001 and 0.0001. Tracers are massless, collisionless and initially circular. The experiment only measures position reconstruction. It cannot establish velocity, density, energy, close-encounter or GPU performance guarantees.
- Reference and grid use the same double-precision DOP853 implementation in a vectorized solve. Tightening tolerances on 256 audit labels changed normalized positions by less than 6 × 10⁻¹⁰. The audit estimates the distribution from a finite sample. Near-threshold crossing times can vary by seed.
- Next test different seeds, a live moon edit and flybys. Count missed localized failures, unnecessary audits, time spent in fallback and worst error between checks. Keep a fresh validation sample outside the decision process. Compare against direct GPU integration at matched quality.

## Reproduction

The accompanying archive includes this note, probes.py, two CSV tables, logs and compressed arrays. Run the following commands in the extracted directory with Python, NumPy and SciPy. Results were generated with Python 3.14, NumPy 2.4.3 and SciPy 1.18.1.

    python probes.py 0.00001
    python probes.py 0.0001

CSV values are fractions. Each NPZ contains normalized errors indexed by checkpoint then label, moon mass, initial angles and initial radii. The first 8,192 columns are the audit. The remaining 4,096 are the probe pool. The scripts are offline analysis only.
