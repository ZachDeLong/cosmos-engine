# Cosmos Engine

Working name. A Rust planetary physics engine aimed at the most measurable physical detail per unit of compute. The long-term plan is in [docs/PLAN.md](docs/PLAN.md).

**Status: Phase 0A, CPU reference.** It has no GPU code, no viewer and no game systems yet.

## Layout

| Crate | Role |
|---|---|
| `cosmos-core` | Typed state (massive bodies and massless tracers are separate types), units (G = 1), explicit softening, seeded scenarios, stable state hash |
| `cosmos-reference` | CPU `f64` ground truth: direct forces in two independent summation orders, kick–drift–kick leapfrog, RK4 cross-check, analytic Kepler orbits, diagnostics, shared experiment routines |
| `cosmos-bench` | Release benchmark that writes a machine-readable baseline and checks a checkout against it |

Seeded initial conditions use only `+ − × ÷ √` (the Plummer radius uses a Newton cube root built from those operations). The seeded hash therefore depends only on IEEE-754 arithmetic, not on the platform's libm.

## Reproduce

The toolchain is pinned in `rust-toolchain.toml` (1.100.1, x86_64-pc-windows-msvc on the reference machine). Run from the repository root:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --release -p cosmos-bench -- run --out baselines/phase0a.json
cargo run --release -p cosmos-bench -- check baselines/phase0a.json
```

`run` measures accuracy and single-threaded CPU throughput. It prints a Markdown summary and writes JSON with hardware, toolchain and commit metadata. It exits non-zero if a gate fails, and failures are still written. `check` recomputes only the accuracy results. Hashes and integers must match exactly; floats must match within 1e-9 relative. That check is the Phase 0A advance criterion: another checkout reproduces the convergence table and the seeded snapshot.

## Fixtures

- **Circular binary** (plan §1): m₁ = m₂ = 0.5, separation 1, period 2π, unsoftened. It runs 10 periods and compares against (cos t, sin t) at every step, with phase unwrapped continuously.
- **Eccentric binary**: e = 0.5, compared against the analytic Kepler solution at every step.
- **Plummer snapshot**: N = 1024, seed 20261217, Plummer softening ε = 1/128, Hénon units. Forces are checked between the pairwise sum and an independently ordered gather, and the net internal force is checked. This is a snapshot only, with no equilibrium claim.
- **Ring fixture** (plan §3): a planet of mass 1, a moon of 10⁻⁵ at separation 1, and tracers between 0.55 and 0.85 at uniform surface density. A no-moon control is also available. Leapfrog is compared against RK4 at 4096 steps per inner-edge period.
