# Cosmos research

[Browse the catalog](CATALOG.md) · [Scientific requirements](../docs/SCIENTIFIC_REQUIREMENTS.md) · [Architecture](../docs/ARCHITECTURE.md) · [Independent review](../docs/FRONTIER_REVIEW.md)

A claim should lead to a measurement, its limits and a way to challenge it. Start with [the late precision decision](CATALOG.md#adr-013), [the failed A6 comparison](CATALOG.md#exp-014) or [the no-replay experiment](CATALOG.md#exp-026). Each page links in both directions. Git history preserves the order of changes.

## Run from the repository root

```sh
cargo research list
cargo research show ADR-013
cargo research impact ASM-006
cargo research list --json
cargo research check
cargo research validate
cargo research validate gpu
```

- **impact** includes the selected record and every transitive dependent. A link means the evidence or assumption matters to a decision. It can be evidence against a proposal. Review the list before retiring an assumption.
- **check** runs without a GPU. It checks record shape, IDs, dates, graph, generated catalog, evidence hashes, registered baseline producer links where present, eight historical CPU gates and the original A1–A9 verdicts. An unregistered baseline JSON generates a warning. This checks the archive only.
- **validate** adds the tool tests, core and reference tests, then the release Phase 0A accuracy comparison. **validate gpu** expands the tests to the workspace with serial execution and a required GPU. Neither runs a viewer benchmark or long-horizon suite.
- **run** builds the current revision with the locked release dependencies. It executes a whole suite in a fresh ignored directory under `target/research-runs/` and records revision, dirty state, suite and completion in `run.json`. Save any important output before cleaning the build. Compare only runs with known inputs and code. A dirty run is exploratory unless its patch is preserved.
- **compare** checks a Phase 2B candidate's schema, epochs, run IDs, seeds, step settings, moon radii, initial radial counts and criterion names. It prints the verdict changes and returns failure if any gate is false. It uses reported verdicts. Independently review the actual formulas, thresholds, data and deviations. A passing comparison alone cannot authorize a change.

| Suite | Request | Cost and scope |
|---|---|---|
| CPU reference | `cargo research run EXP-002` | Includes EXP-003 and 004 |
| Shared drawing and forces | `cargo research run EXP-005` | Includes EXP-006, requires GPU |
| Integrator sweep | `cargo research run EXP-007` | CPU, ten moon periods |
| Cartesian and polar | `cargo research run EXP-010` | Includes EXP-009, requires GPU |
| Viewer | `cargo research run EXP-011` | Opens a benchmark window |
| Registered lanes | `cargo research run EXP-013` | Includes EXP-014 through 016, long GPU run |
| Post-hoc E1 | `cargo research run EXP-017` | Matched CPU and GPU distributions |

Pass the new run's `baselines/phase2b-lanes.json` path to `cargo research compare`. Using the original as its own candidate should exit 1 on A6 and A8. Use the isolated runner for repeats. Direct benchmark defaults can replace tracked baselines and figures.

## Choose a tier first

The tier depends on what the result will be used for. When unsure, start lower and move up if a claim appears.

| Tier | Use it for | What it needs |
|---|---|---|
| **1 · Fix** | Bugs, UI, tooling, docs, refactors, and speedups that leave results unchanged | A test and a commit. No EXP ID or protocol. If the bug affected a published number, correct that record. |
| **2 · Explore** | Prototypes, comparisons, diagnosis, tuning, and performance work | [A one-page note](templates/exploration.md) in `research/notes/`. No EXP ID, seal or independent reader. |
| **3 · Confirm** | A public accuracy claim, or a change to the default solver | [A preregistered protocol](templates/protocol.md) and the full process below. |

- **Tier 2 cannot support a Tier 3 use.** Label its results exploratory. To claim one publicly or change the default solver, confirm it on fixtures that were not used to find it.
- **A bug fix that changes the default solver's results is Tier 3.** A guard that refuses bad input is Tier 1.
- **Studies registered before ADR-036 finish under their own protocols.** No earlier verdict changes.

### Gates

A gate can block a result, so each one needs a reason. These rules apply to every new Tier 3 protocol.

1. **Say why the bound has that value,** in one line, tied to something a user would see or a claim we make. Without a reason, report the number and do not gate on it.
2. **Check the bound before registering.** What does it require when the true effect is zero? Can the reference and the current default meet it? If they cannot, fix the gate first.
3. **Set three outcomes: pass, close and fail.** Fix the close band in advance and report the effect size with its uncertainty. Close is never recorded as a pass. Zach decides what to do with it.
4. **Say how many cases may fail.** Requiring every fixture to pass is a choice that needs its own reason.
5. **Keep the reference separate from the candidate.** If the reference or a control fails its own check, the comparison is inconclusive. The candidate has not failed.

### Search and budget

- **Search before registering.** Look up each gate and fixture family in the catalog, `docs/validation/` and `research/notes/`. List what you found in the protocol, including known problems with the bound.
- **Three Tier 3 studies per question.** Then ship a limited version, drop it, or ask Zach for a stated number more. A renamed or narrowed study still counts. A question already past three needs Zach's decision before its next registration.
- **Agents checking agents is not independent review.** It catches slips, not shared blind spots. Before a public accuracy claim, compare against outside code such as REBOUND or ask someone who knows the field. If neither happened, say so beside the claim.

## Add a Tier 3 study

1. Reserve the next unused EXP number in a new file in [experiments](experiments/). Coordinate IDs with concurrent contributors. Use [the protocol form](templates/protocol.md) to write a uniquely named file ending in `-protocol.md` under `docs/validation/`. Declare controls, seeds, units, duration, acceptance criteria and stopping conditions. Set status to `planned` and include that path as evidence. Run the publication commands below and commit before collecting confirmatory data.
2. Record the protocol commit first, then the producer commit. Run a clean revision when possible. Keep the receipt, raw values and failed runs. For custom solvers use a new output location and give the exact reproduction command. The automatic runner only accepts the existing suite names.
3. Store accepted evidence under a new, stable path, such as `research/archive/EXP-030/`. Include the report and underlying data. Cite both, using the directory to cover the full tree. Explain missing artifacts. Record units, matched controls, environment, deviations, failures and uncertainty. Distinguish a new analysis of old data from a fresh test. Give a changed protocol or challenger a new ID.
4. Update the experiment status and link affected assumptions and decisions. Record what would overturn each decision. Use `cargo research impact ID` to find downstream reviews. Preserve the earlier result when a new method wins. Mark a replaced decision superseded and point to the successor in prose. Have the successor depend on its predecessor.
5. Review the changes, publish and commit the records, evidence, manifest and catalog together. Update the project handoff.

```sh
cargo research seal
cargo research index
cargo research check
git diff --stat
```

**seal** can only add files. It refuses changed, dropped or missing evidence. It normalizes CRLF to LF in UTF-8 text and hashes binary evidence as bytes. A checksum detects drift against the committed manifest. It cannot authenticate a rewritten history. Keep living source code out of the manifest and cite a full Git revision plus path instead. Directory references are restricted to `research/archive/`. Build and reproduction folders named target, __pycache__ or run-* are omitted. Avoid these names for evidence.

## Record format

Start from [EXP-013](experiments/EXP-013.json), [ADR-013](../decisions/ADR-013.json) or [ASM-006](assumptions/ASM-006.json). One UTF-8 JSON object per file. The filename stem must match the ID. Prefixes use three digits beginning at 001.

| Field | Meaning |
|---|---|
| id, title, date, status | Stable ID, short description, ISO date, lifecycle state |
| summary, rationale, alternatives | What happened or was chosen, why, and what else was considered |
| limits, revisit | Bounds on the claim and a concrete reason to test it again |
| depends_on | Array of relevant prior IDs, no cycles |
| evidence, commits | Arrays of repository-relative paths and full Git SHAs. Experiment evidence is required. Other records can inherit evidence through dependencies |
| design, reproduce | Experiment only. Design and instructions for obtaining the observation or closest available check |
| runner | Optional experiment suite name, one of run, gpu, integrators, gpu-wh, viewer, lanes or lanes-f64 |

| Kind | Allowed values |
|---|---|
| EXP | planned, in-progress, observed, mixed, passed, failed |
| Design | preregistered, post-hoc, engineering, exploratory, retrospective |
| ADR | accepted, provisional, deferred, rejected, superseded |
| ASM | open, supported, limited, refuted, retired |

For planned experiments put the prediction in summary and the known scope in limits. For a completed preregistration cite the frozen protocol and its commit. Reviewers verify ordering in Git. The tool checks presence and format. A passed exploratory test remains exploratory.

## Scope of the initial import

The backfill covers local history through `bc25c37`, the original [plan](archive/plan/PLAN.md), seven standalone research bundles and implementation regressions. IDs group questions, controls and sweeps. Distinct verdicts can share a run. Dates identify the study or documentary milestone at day resolution. Decision rationales and assumptions were reconstructed from the surviving evidence. ADR-023 records the research workflow adopted at import. The lane criteria and ongoing precision study have frozen protocols. The precision pilots preceded the latter. The earlier illustrative binary calculation has no retained executable.

The standalone studies preserve source, reports and numerical outputs. Text line endings and trailing whitespace were normalized. The precision probe now points to the checkout's crates with relative paths and a separate workspace. Its original reference revision is f1ec472. Older Python and PowerShell instructions apply only to offline studies. Run the warning script in scratch space because it writes beside itself. The Rust studies' `-Smoke` runs sample early checkpoints. They cannot reproduce the long-horizon conclusions by themselves.

The research CLI has its own [locked Rust workspace](tool/Cargo.toml). Check it separately with `cargo fmt --manifest-path research/tool/Cargo.toml --check` and `cargo clippy --locked --manifest-path research/tool/Cargo.toml --all-targets -- -D warnings`.
