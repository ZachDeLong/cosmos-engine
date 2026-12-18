# Decisions to make today

[Review index](README.md) · [Experiment ladder](11-experiment-ladder.md) · [Sources](sources.md)

These are architectural commitments that cost little now and a great deal later. None of them requires implementing a new physics method. Each one keeps a later phase from forcing a rewrite of state, time, saves or validation. Each section states the decision, the reason, the cheapest way to adopt it, and what would make it wrong.

The order is by redesign cost avoided, highest first.

## D1 · Make conservation a ledger, not a diagnostic

**Decision.** Every population and operator reports what it adds to or removes from a global budget through one append-only ledger keyed by tick. The budget has named accounts: mass by material, linear momentum, angular momentum, orbital energy, internal (thermal) energy, binding energy, radiated or dissipated energy, escaped material, and external work by user edits.

**Why now.** Today tracers carry no conserved quantity, so nothing is lost by not having a ledger. From Stage 3 on, every new process is a source or sink: inelastic contacts turn kinetic energy into heat, mergers turn orbital energy into binding and internal energy, a split/merge changes representation, an edit does external work, escaping material leaves the domain. The plan's acceptance tests for Stage 4 and 6 ("track all mass, spin, momentum, heat and escaping material", "energy budgets survive time acceleration") are statements about closing this ledger. If each module invents its own diagnostic, closure cannot be checked across module boundaries, and the persistent-world thermal model will have nothing to take impact heat from.

**Adopt by.** A `Ledger` type in cosmos-core (CPU, f64 or 128-bit fixed-point accumulators), a `LedgerEntry { tick, operator, account, amount, uncertainty }`, and a rule that GPU operators emit per-dispatch partial sums through the existing compact diagnostic records. ADR-010's moon-mass edit is the first entry: it records external work and starts a new invariant epoch, which is already the documented behaviour. Closure test: initial + Σ entries − final state, per account, below a declared tolerance.

**Would be wrong if** the ledger's own reductions cost more than ~1% of a step. Per-dispatch sums ride on the reduction already done for diagnostics, so this is unlikely.

## D2 · Separate the physical inventory from its representation

**Decision.** Define a *representation contract* that every population implements: which conserved quantities it carries, which observables it can produce, its validity domain (with a runtime check), and its error estimate. Current tracers are one representation (massless, no inventory). Later ones: massive N-body particles, granular particles with radius and spin, SPH particles with internal energy and material ID, continuum fields (1D or 2D ring surface density), analytic components (a Kepler orbit, a secular mode), and learned surrogates.

**Why now.** The hardest later problem (topics 5, 8 and 9) is moving material between representations without creating or destroying mass, momentum or energy. That is only checkable if the quantities live in a schema both sides share. The exploratory reconstruction work (ADR-016, ADR-018) already behaves like a second representation of the same ring, and it had to invent its own audit labels.

**Adopt by.** A trait in cosmos-core along the lines of `Representation { fn inventory(&self) -> Inventory; fn observables(&self, req) -> ...; fn validity(&self) -> ValidityReport; }`, where `Inventory` is a vector of the D1 accounts plus a composition vector. Transitions are explicit operators (`split`, `merge`, `promote`, `demote`) that emit ledger entries and are recorded as events in replay.

**Would be wrong if** the engine never runs two representations of the same material at once. The plan's Stages 4–6 and the reconstruction study both require it.

## D3 · Choose interacting-particle coordinates for f32: anchored fixed point

**Decision.** For any population whose members interact with each other (self-gravity, contacts, SPH), store positions as integer fixed point relative to a declared domain anchor, and compute pair separations by integer subtraction before converting to f32. Keep the polar residual (ADR-009) for massless orbital tracers. Do not store interacting positions as raw f32 in the planet frame.

**Why now.** EXP-009 already showed that Cartesian f32 in the planet frame fails at the 1e-3 relative gate on a smooth ring. Interacting particles are worse: contact physics needs separations accurate to a small fraction of a particle radius. With the [scale estimate](03-rings-collective.md#scale) a 10⁷-particle ring at optical depth 0.5 has particle radius ≈ 1.4e-4 of the planet–moon distance; f32 spacing near r = 0.85 is 6e-8, so a separation of one radius carries only about 2,400 representable steps and the overlap that drives a soft-sphere force (typically 1% of a radius) is about 24 steps, which is too coarse for a stable spring. A 32-bit fixed-point grid over a ±1 domain gives 4.7e-10 spacing (about 300,000 steps per radius), and a 2×32-bit format gives effectively unlimited range. Integer coordinates also give Morton or Hilbert keys for sorting, trees and grids for free, and make subtraction exact, so pair geometry is reproducible bit for bit.

**Adopt by.** A position type `(i32 or u64 as two u32) × scale` per domain, with conversion to local f32 at the point of use. Velocities can stay f32 relative to a local circular reference (Keplerian shear subtracted), which is what a shearing sheet does analytically. This is compatible with WGSL: only 32-bit integer arithmetic is needed; carry handling for the two-word form costs a few instructions.

**Would be wrong if** a matched precision study shows f32 offsets in small, frequently rebased cells reach the same error at lower cost. That is a reasonable challenger and EXP-032's arithmetic library (math64) may supply a third option. The decision that matters today is *not to bake planet-frame f32 positions into the interacting-particle schema or save format*.

## D4 · Make accumulation order-independent: no float atomics in physics

**Decision.** Physics kernels must not depend on the order of floating-point accumulation. Use either (a) sort by key, then segmented reduction in a fixed order, or (b) integer fixed-point atomics, which are associative and therefore deterministic. Float atomics are allowed only in visualization.

**Why now.** In the pinned stack (cubecl-wgpu 0.11.4, WGSL path) the registered atomic types are `i32` and `u32`; `f32` atomic add exists only when the adapter exposes `SHADER_FLOAT32_ATOMIC`, and there are no 64-bit atomics on this path (checked in `cubecl-wgpu-0.11.4/src/backend/wgsl.rs`, lines 86–124). So float scatter is non-portable anyway. More importantly, replay (ADR-010, ADR-021), the edit-replay test in the requirements, and any future rollback all assume bitwise-repeatable steps. A particle-mesh deposit, a contact impulse sum or a tree's centre-of-mass pass done with float atomics breaks that silently, and the symptom (run-to-run divergence of chaotic trajectories) looks like a physics bug.

**Adopt by.** Build one CubeCL primitive library first, before any new solver: radix sort of (key, index) pairs, exclusive scan, segmented reduction, stream compaction, and a fixed-point atomic accumulator with a documented range. Trees, uniform grids, PM deposit, contact lists, SPH neighbour lists and diagnostics all reduce to these. This library is the single highest-leverage piece of foundational GPU code (see [gravity](02-gravity.md) and [contacts](04-contacts.md)).

**Would be wrong if** a measured comparison shows the deterministic path costs more than a small factor and determinism is dropped as a requirement. The requirement comes from the vision ("reproduce a physical experiment"), so the burden is on the challenger.

## D5 · Time as integer ticks with room for power-of-two rungs

**Decision.** Keep the integer clock but define the base step as 2^R ticks (say R = 16), not one tick. A body or operator on rung k advances every 2^(R−k) ticks. Saves, edits and replay logs use ticks.

**Why now.** ADR-015 correctly defers independent clocks. But if the save format and edit log record "step index of a fixed dt", introducing block timesteps (needed for encounters, collisions and SPH, see [time integration](07-time-integration.md)) changes the meaning of every recorded timestamp. Reserving the sub-tick resolution now is free; retrofitting it means migrating every saved experiment.

**Adopt by.** `Tick(u64)`, `dt_tick: f64`, and a base-step constant. All existing behaviour is rung 0. The zero-step-dispatch rule (no half kick) carries over unchanged.

**Would be wrong if** the engine adopts a continuous-time event scheme (asynchronous variational integrators, event-driven collisions) as its primary clock. Those still need a quantized timestamp for replay, so ticks remain useful.

## D6 · Coupling is a schedule of declared operators

**Decision.** One step is an explicitly ordered composition of operators (drift, kick by central body, kick by moons, kick by self-gravity, contact resolution, dissipation and heat deposit, thermal update, representation transitions), each declaring what it reads and writes and which ledger accounts it touches. The composition (e.g. Strang splitting, KDK) is part of the scenario metadata and the replay record.

**Why now.** ASM-002 (no backreaction) and the one-way data flow are the assumption that every phase after the ring breaks. The plan already says "Once debris exerts forces back on the moons, replace this one-way data flow with synchronized coupling." Doing that ad hoc inside the WH kernel would bake one splitting into one kernel. With declared operators, the same engine runs collisionless, contact-only, gravity-only and combined cases (exactly the comparison ADR-019 requires) by changing the schedule, not the code.

**Adopt by.** A small `Schedule` type on the CPU that dispatches existing kernels. The current WH step is a three-operator schedule (half kick, Kepler drift, half kick). The operator list is recorded in benchmark metadata and snapshots.

**Would be wrong if** profiling shows kernel fusion across operators is essential. Fusion can still be expressed as a fused operator with the union of declarations.

## D7 · Backreaction needs the massive system on the device or a synchronous reduction

**Decision.** Plan for the moons' equations of motion to include forces summed over the ring, every kick, without a CPU round trip. Two acceptable designs: (a) a deterministic GPU reduction of ring-on-moon forces read back every kick (latency-bound, simple), or (b) the massive bodies integrated on the device in emulated double (double-f32 or the math64 arithmetic now in progress) with the CPU f64 reference as a check. Ruling out lagged coupling (moons kicked with last batch's ring force) is the actual decision: it breaks the symplectic splitting and momentum conservation.

**Why now.** ADR-004 keeps the massive system on the CPU and precomputes an ephemeris per batch. That design is optimal for massless tracers and impossible for massive ones. The batch ephemeris also appears in the replay format. Knowing that it will change avoids building tooling that assumes it.

**Adopt by.** Recording ADR-004's revisit condition concretely: the first experiment with nonzero tracer mass switches to design (a) and measures the latency cost.

## D8 · Domains and boundary conditions are first-class

**Decision.** A simulation runs in one or more *domains*, each with a frame and boundary conditions: the global planet frame (today), a local shearing sheet with sliding periodic boundaries, and later a body-centred frame for an impact. A domain owns its anchor (D3), its operators (D6) and its accounting (D1).

**Why now.** The collective physics the plan wants (wakes, overstability, collisional dispersion; [rings](03-rings-collective.md)) is resolved in the literature only in local shearing patches; a global ring at realistic ring-to-planet mass ratio would need ~10¹⁵ particles. ADR-019 already says "start from a local patch". If the engine hard-codes the planet frame, the patch becomes a separate program and cannot share contact, gravity or ledger code. The longer-term payoff is multiscale coupling: local patches feeding closures (viscosity, pressure) to a global continuum or particle ring ([hybrid methods](09-hybrid-analytic.md)).

## D9 · Every solver ships an error estimate and a validity flag

**Decision.** In addition to a CPU f64 reference (ADR-003), each operator returns a cheap runtime error indicator (tree opening statistics, contact overlap percentiles, Newton iterations, energy jumps across a switch, SPH neighbour-count spread, surrogate predictive interval) and a validity flag tied to its declared domain. The viewer shows which guarantees are in force, as the vision requires ("A faster mode should tell the user which accuracy guarantees it trades away").

**Why now.** ADR-013 already limits claims by observable and duration. Making the indicator part of each operator's interface keeps that policy enforceable as the operator count grows. It is also the contract a learned surrogate must meet to be admissible ([surrogates](10-learned-surrogates.md)).

## D10 · Observables are representation-independent functions

**Decision.** Define the scientific observables (surface density and eccentricity profiles, velocity dispersion, optical depth, wake pitch angle and wavelength, mass budget, remnant mass, ejecta distribution, temperature profile) once, as functions of an `Inventory`-carrying state or of a representation's own estimator, with the binning and sample definitions in the protocol. The lane analysis in `cosmos-reference/src/lanes.rs` is the first instance.

**Why now.** Every comparison in topics 5, 8 and 9 is "does representation B reproduce observable X of representation A within tolerance". If each representation computes X its own way, the comparison measures estimator differences.

## D11 · Physical units travel with every scenario

**Decision.** Keep dimensionless G = 1 internals, but every scenario carries a physical scale (length, mass, time) once it involves material properties. Material, EOS, strength and thermal parameters are stored in SI and converted at load.

**Why now.** `Units` has one variant today. Equations of state, collision restitution laws, heat capacities and radiogenic heating are dimensional; they cannot be added to a dimensionless engine without choosing scales. Doing it at the first material-bearing experiment is fine; the decision today is that saves record the scale.

## D12 · Stable identity with lineage

**Decision.** IDs are never reused. Split, merge, fragmentation and representation change create new IDs and record parent → child edges with the conserved quantities transferred. The lineage graph is part of the snapshot.

**Why now.** `BodyId(u32)` is unique across populations today, which is the right start. Material provenance (where did this fragment's iron come from), inventory audits and the game's future needs all depend on lineage that cannot be reconstructed afterwards. 32 bits are enough for one run of 10⁷ particles with fragmentation but not for long persistent worlds with repeated split/merge; reserve 64 bits in the save format.

## D13 · A step-commit protocol and time-queryable massive state

**Decision.** Each tick runs compute → audit (validity flags, ledger sums) → optional redo or fallback for flagged items → commit. Massive-body state is exposed as a function of time (dense output or a per-sub-tick table), not only as "the state now".

**Why now.** The reversible encounter switch with step rejection ([T1](07-time-integration.md#t1--reversible-encounter-switching-with-step-rejection-trace)), per-tracer rungs, split/merge, surrogate rejection ([L-pattern](10-learned-surrogates.md)) and rollback for late edits all need a point where a tick can be rejected before it becomes the recorded state. The batch ephemeris of ADR-004 already precomputes positions per step, so exposing it as a time-indexed query is a small change; doing it after replay tooling depends on per-batch upload is not.

**Adopt by.** Reserve per-tracer buffer and save-format fields now: rung (u8), representation level, encounter state, and represented mass or statistical weight (1.0 for today's tracers). All are zero-cost at rung 0.

## What not to decide today

- **Which gravity solver.** Build the sort/scan primitives (D4) and keep all-pairs as reference (ADR-006). The tree vs FMM vs PM choice depends on the regime ([gravity](02-gravity.md)) and should follow the D-ring experiments.
- **SPH vs other impact methods.** Stage 5 remains offline research first ([impacts](05-impacts-fragmentation.md)).
- **Learned surrogates in the production path.** Keep them behind the D9 contract and a physics fallback ([surrogates](10-learned-surrogates.md)).
- **Independent clocks.** D5 only reserves room for them; ADR-015 stays deferred.
- **Native GPU f64.** EXP-030 shows the adapter exposes it, but consumer throughput makes it a diagnostic tool, not a production arithmetic.

## Relation to existing records

| Proposal | Records it touches (for a later review; none edited here) |
|---|---|
| D1 ledger | ADR-010 (edit epochs), ADR-020, ADR-021, ASM-007 |
| D2 representations | ADR-016, ADR-018, ADR-020, ASM-008 |
| D3 anchored fixed point | ADR-008, ADR-009, ASM-005, EXP-032 |
| D4 deterministic accumulation | ADR-005, ADR-006, ADR-010, ADR-021 |
| D5 ticks with rungs | ADR-010, ADR-015 |
| D6 operator schedule | ADR-004, ADR-007, ADR-019, ASM-002 |
| D7 backreaction | ADR-004, ASM-002 |
| D8 domains | ADR-019 |
| D9 error and validity | ADR-012, ADR-013, ADR-014 |
| D10 observables | ADR-012, ADR-013 |
| D11 units | ADR-003, ADR-020 |
| D12 lineage | ADR-020, ADR-021 |
| D13 step commit | ADR-004, ADR-010, ADR-014, ADR-015 |

Run `cargo research impact` on each listed record before adopting any of these.
