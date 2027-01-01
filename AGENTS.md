# Cosmos Engine

These instructions apply to Claude and Codex. Read the shared project handoff and check the working tree for concurrent changes. Preserve unrelated work, coordinate shared record IDs and follow the vault protocol at milestones. Keep simulation and authored shaders in Rust. Historical research scripts are offline evidence.

## Scope and release cadence

- Aim for one main feature per release. Ship fixes separately when ready. Give Zach a playable build as soon as the feature works, with a short path to try it and any known limitations. Label previews clearly.
- Show Zach only consequential choices (up to five) at a time, with tradeoffs and a recommendation. Make routine taste decisions locally. Stop adding every minor choice to the 0.5 decision log. Preserve existing history and required scientific records.
- Freeze scope when cutting a release candidate. **For 0.5, candidate 4 is the planned final candidate.** Reopen only for a crash, data loss or corruption, broken core functionality, a serious correctness error, or a material regression against the last shipped version (0.4 for this cycle). Record the reproduction and impact. A newly noticed pre-existing flaw alone does not qualify.
- Put nonblocking fixes in the patch backlog (0.5.1) and improvements in the next feature backlog (0.6). Discovering an improvement does not expand the current task. Continue next-version work on a separate branch while the release stabilizes. Keep it out of the candidate.
- Keep Zach's final playtest and publishing decision. These scope and validation rules supersede older blanket freezes on feature development and exhaustive design logging in 0.5 briefs.

## Choose validation by risk

Use the highest applicable level for the affected behavior. Time targets guide fast feedback and never excuse a failed or missing check. For prose alone, proofread and verify changed references. For bug fixes, reproduce the failure and check the fix, adding a focused regression test where practical.

| Level | Typical change | Evidence before handoff | Target |
|---|---|---|---|
| T0 Cosmetic | Spacing, colors, textures, lighting with no change to logic or workload | Inspect a screenshot or before/after comparison in the affected scene | Under 1 min |
| T1 Feature | UI behavior, camera, gameplay, new worlds using existing models | Run focused functional checks and try the affected interaction or scenario | 1–5 min |
| T2 Engine | Rendering architecture, GPU optimization, scheduling, shared engine paths | Test affected invariants and representative performance against a baseline. Compare images for rendering and numerical outputs for kernels | 5–20 min |
| T3 Scientific | Changes to gravity, collisions, material laws, numerical precision, default solver or public accuracy claims | Validate affected physics against references, conservation and error bounds as applicable. Follow the research policy below | As needed |

- Classify by effect, including indirect effects. Escalate a visual change if it alters GPU cost or simulation pacing. Skip unrelated long impacts and unchanged physics suites for isolated presentation changes.
- Run the full applicable release regression once on the frozen candidate. For blocker fixes, rerun affected tests and smoke-test the rebuilt package. Reuse results only when the relevant code, inputs and environment are unchanged. Broaden testing when dependencies are uncertain or evidence is invalidated.
- Queue GPU work with the other agents. Reserve exclusive idle GPU time for timing runs and keep other work off that card during them. Record hardware, load, frame times and elapsed time. Investigate noisy failures against the baseline under comparable conditions. Keep existing thresholds and report failures. Repeat only for a stated reason.
- Report what passed, failed or remains unverified, including any reused evidence and why it applies. A preview may precede release validation.

## Research policy

The T0–T3 levels above set test scope. The [research tiers](research/README.md#choose-a-tier-first) separately govern evidence and publication. A scientific fix needs rigorous correctness checks even when it does not require a new study.

- Start with [research/README.md](research/README.md) and [the catalog](research/CATALOG.md) when changing physics, engine architecture (including rendering), precision or benchmark policy. For explicitly independent review, follow [staged disclosure](docs/FRONTIER_REVIEW.md) first.
- Routine product work needs no research paperwork. For research, choose Fix, Explore (one-page note) or Confirm (public accuracy claim or default-solver change). Commit Confirm protocols before running them. Label exploratory and post-hoc analyses. Correct affected published records.
- Use `cargo research run EXP-NNN` for benchmark repeats. Direct defaults can overwrite tracked results and figures. Keep new data separate, preserve failures and record limitations.
- Add experiment records for Confirm studies and update assumption or architecture records when those decisions change. Include alternatives, evidence and revisit conditions. Check dependencies with `cargo research impact ID` and preserve previous evidence.
- For research handoffs, run `cargo research seal` for new evidence where required, `cargo research index` for changed records and `cargo research check`. Use `cargo research validate` for reference work and `cargo research validate gpu` for GPU research on supported hardware. Record checks that could not run.
