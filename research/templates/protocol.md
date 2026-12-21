# EXP-NNN · Study title

For Tier 3 only: a public accuracy claim or a change to the default solver. Otherwise use [the exploration note](exploration.md). See [the tiers](../README.md#choose-a-tier-first).

## Question and prediction

State the falsifiable claim, expected direction and smallest effect that matters. Identify affected ADRs and assumptions. Name the claim or default this study could change, and its number among the Tier 3 studies on this question (budget: three).

## Earlier work

List what a search of the catalog, `docs/validation/` and `research/notes/` found for each gate and fixture family, including known problems with a bound. Write "nothing found" with the search terms if that is the answer.

## Fixture and controls

Specify equations, units, coordinate frame, initialization, seeds, particle classes, interventions, softening, output epochs, reference convergence and comparator settings. Reserve independent holdouts. State which inputs were used for tuning.

## Criteria fixed before the run

| ID | Observable and units | Population and calculation | Pass | Close | Cases allowed to fail | Why this bound |
|---|---|---|---|---|---|---|
| A1 | Replace | Replace | Replace | Replace | Replace | Replace |

Anything beyond the close band fails. A row with no reason moves to a separate "reported, not gated" list. For each gate, state what it requires when the true effect is zero, and whether the reference and current default meet it.

State the consequence of pass, close and fail. Zach decides close results. A failed reference or control makes the comparison inconclusive.

Define how to handle missing values, failed steps, outliers, repeated measurements and disagreement between criteria. Set the stopping rule and compute budget.

## Reproduction and reporting

List commands, clean revision, hardware, backend, toolchain, timing boundaries, warmup, run count, transfer accounting and a fresh output path. Commit this protocol. State which outside check applies, or that none was done. Record results, deviations, exploratory follow-ups and the decision in separate files.
