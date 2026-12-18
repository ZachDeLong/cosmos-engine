# Independent architecture review

Use this process after a failed gate, a major new model or device capability, a material change in the workload, or a credible proposal to replace a core method. Choose reviewers for the question at hand. No model owns a permanent role.

## Stage 1 · Independent proposal

Give a fresh reviewer only the following prompt, [vision](VISION.md), [requirements](SCIENTIFIC_REQUIREMENTS.md) without linked reports, target hardware and the allowed time and memory budget. Withhold the current implementation, measured results, preferred method, prior model names and conclusions. Record which material the reviewer actually saw. A reviewer with earlier context should label the review informed.

> Design a Rust simulation for the supplied workload. State which physical simplifications your design requires. Propose at least two fundamentally different approaches, predict their main errors and costs, and identify the smallest experiment that would disprove your preferred one. Give the expected observable, uncertainty, stopping rule and failure response before asking for incumbent results.

Save the dated answer and predictions before revealing the system. Record the reviewer or model version, tools and resources in the study metadata. Keep sensitive chat history out of the archive.

## Stage 2 · Examine the incumbent

Open the [architecture](ARCHITECTURE.md), [catalog](../research/CATALOG.md), implementation and historical failures. Run `cargo research impact` for each disputed assumption. Match proposals to prior attempts and explain any new mechanism that could change a negative result. Separate incorrect reasoning from a workload change. Keep the original prediction and log any revisions.

## Stage 3 · Decide by measurement

1. Define the decision and failure costs. Freeze the [protocol](../research/templates/protocol.md) before collecting confirmatory evidence. Include the incumbent, a simple control and held-out cases. Budget both methods equally.
2. Measure reference error first, then the competing methods at matched physical accuracy. Include whole-run latency, memory, transfers, tail behavior and implementation risks. Distinguish device time from wall time.
3. Have a separate reviewer inspect the raw measurements, thresholds and code for shared bias. Report disconfirming evidence and any changes in scope.
4. Record adopt, optional mode, defer or reject with reasons. Update affected ADRs and assumptions, link the new experiment and preserve the previous benchmark. Revert the production choice if its published gates regress.

If the challenger has no testable advantage, preserve its argument and the condition that would make it worth testing. A model release alone changes no production default.
