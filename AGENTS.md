# Cosmos Engine

Read the shared project handoff and check the working tree for concurrent changes. Keep the simulation and authored shaders in Rust. Historical research scripts are offline evidence.

- Start with [research/README.md](research/README.md) and [the catalog](research/CATALOG.md) when changing physics, rendering, precision, benchmark policy or architecture. For an explicitly independent review, use the staged disclosure in [docs/FRONTIER_REVIEW.md](docs/FRONTIER_REVIEW.md) first.
- Pick a tier before starting, using [the tier table](research/README.md#choose-a-tier-first). Fixes need a test. Exploration needs a one-page note. Only public accuracy claims and default-solver changes need a preregistered protocol.
- Use `cargo research run EXP-NNN` for benchmark repeats. Direct defaults can overwrite tracked results and figures. Keep new data separate. Preserve failures and record limitations. Commit Tier 3 protocols before running them. Label exploratory or post-hoc analyses.
- Add experiment records for Tier 3 studies, and assumption or architecture records when a decision changes. Include alternatives, evidence and a condition for revisiting each choice. Check downstream dependencies with `cargo research impact ID`. Keep the previous evidence when a decision changes.
- Run `cargo research seal` for new evidence, `cargo research index` for changed records and `cargo research check` before handoff. Use `cargo research validate` for reference work and `cargo research validate gpu` for GPU work on supported hardware. Record any checks that could not run.
- Preserve unrelated changes and coordinate record IDs with anyone sharing this checkout. Follow the shared vault protocol at milestones.
