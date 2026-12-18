# Cosmos Engine

Build an original Rust planetary sandbox that lets someone run, inspect, perturb and reproduce a physical experiment on consumer hardware. Optimize the amount of simulated time and meaningful physical detail delivered for a given cost at a stated accuracy.

## The first challenge

Can a desktop GPU show one million massless particles responding correctly to a moon while a user changes the view, time scale and moon mass? Use a synthetic planet of mass 1 with G = 1, a moon of mass 0.00001 at separation 1 and coplanar tracers uniform in area from 0.55 to 0.85. Test equally initialized controls without moon forcing. Label every count by which interactions are active.

Report short-term trajectory error, strength of the moon's effect, long-term distribution error, exceptional events and interactive cost separately. Identify the longest duration tested for each claim. A faster mode should tell the user which accuracy guarantees it trades away.

## Where this leads

Resolve close encounters before unrestricted orbital edits. Require separate evidence for self-gravity, contacts, fragmentation, impact modeling and persistent thermal worlds. Keep a future game possible through headless simulation, snapshots and recorded interventions. The game loop remains a separate product decision.

The [scientific requirements](SCIENTIFIC_REQUIREMENTS.md) define how to evaluate a proposal. For an independent architectural challenge, give the reviewer only this brief, the requirements and the first stage of the [review protocol](FRONTIER_REVIEW.md).
