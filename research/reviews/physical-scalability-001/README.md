# Physical scalability review 001

Informed review, 18 December 2026. Uncommitted, for architectural review. No production code, registry record or existing document was changed. No GPU workload or benchmark was run.

## Scope and disclosure

**Question.** What are the strongest available methods for scaling Cosmos Engine's physics beyond the massless ring (self-gravity, collective ring physics, contacts, fragmentation and impacts, adaptive resolution, multiscale time, thermal evolution and inventories, hybrid analytic models, learned surrogates), and which architectural decisions should be made now to avoid expensive redesigns?

**Material seen.** [Vision](../../../docs/VISION.md), [scientific requirements](../../../docs/SCIENTIFIC_REQUIREMENTS.md), [architecture](../../../docs/ARCHITECTURE.md), [long-term plan](../../../docs/PLAN.md), [review protocol](../../../docs/FRONTIER_REVIEW.md), [research guide](../../README.md) and [catalog](../../CATALOG.md) (index, all decisions and assumptions, and the experiments that bear on scaling), the vault project note, `cosmos-core` state and units, the committed `cosmos-gpu` ring module, and the pinned `cubecl-wgpu 0.11.4` source for feature support. Because the reviewer saw the incumbent design and results, this is an **informed** review under [FRONTIER_REVIEW](../../../docs/FRONTIER_REVIEW.md), not a Stage 1 independent proposal.

**Method.** Five parallel literature surveys (gravity solvers; rings and contacts; impacts and SPH; adaptive resolution and time integration; thermal, analytic and learned models) using web search over arXiv, journals and code repositories, followed by synthesis and spot checks of the newest citations. Scale estimates were computed by hand. Citation status is in [sources](sources.md): several constants and page numbers are marked unverified and must be checked at the source before any protocol depends on them.

**Working tree at time of review.** `main` at `d24b69f` when the review started, with uncommitted precision work by another contributor (EXP-032). During the review that work landed as `9bea721` (EXP-032 producer) and further uncommitted changes appeared in `cosmos-bench`, `cosmos-viewer` and `research/archive/EXP-032/`. This review touched none of them and proposes nothing that changes EXP-032's frozen protocol. `cargo research check` passed after the review files were added (65 records, 175 evidence files).

## Findings in one page

1. **Global collective ring physics is out of reach by about nine orders of magnitude; local patches and multiscale coupling are the route.** Resolving self-gravity wakes across Saturn's A ring needs ~10¹⁵ particles. In the engine's synthetic ring a 10⁶–10⁷ particle global run resolves wakes only if the ring carries ≳10⁻³ of the planet's mass, a massive-disk analogue that must be labelled as such. Published wake physics comes from shearing patches with ~6×10⁴ particles, which a direct-sum GPU kernel handles. [Rings](03-rings-collective.md#scale)
2. **Self-gravity lies below f32 resolution of the central force** (ratio ~7×10⁻⁸ for the A ring). It must stay a separate perturbation kick, which the Wisdom–Holman split already allows. Pair separations need anchored local or integer coordinates. [Gravity](02-gravity.md)
3. **Determinism needs a decision before the first scatter kernel.** On the pinned WGSL path only 32-bit integer atomics are portable; float atomics are optional and order-dependent. A small CubeCL library of radix sort, scan, segmented reduction and fixed-point accumulation underlies trees, particle-mesh, contacts and SPH alike. [D4](01-decide-today.md#d4--make-accumulation-order-independent-no-float-atomics-in-physics)
4. **Conservation must become a ledger before the first dissipative process.** Contacts, mergers, representation changes, edits, escaping mass and heat all post to it. Every later acceptance test in the plan (Stages 4 and 6) is a ledger-closure statement. [D1](01-decide-today.md#d1--make-conservation-a-ledger-not-a-diagnostic)
5. **The encounter gap has a recent, well-matched solution.** TRACE (2024) switches integrators with a time-symmetric rule and rejects and redoes violating steps, recovering reversibility for a few percent extra work. It maps directly onto the GPU's existing encounter flags with a CPU f64 fallback. [Time integration](07-time-integration.md#t1--reversible-encounter-switching-with-step-rejection-trace)
6. **Converged impact hydrodynamics is offline.** Moon-forming impacts do not converge below ~10⁷ SPH particles. Interactive impacts should come from scaling laws, catalogue interpolation and conservative fragment generation, with error measured against public SPH datasets. [Impacts](05-impacts-fragmentation.md)
7. **Thermal evolution is cheap; its accounting is not.** Parameterized interior models cost microseconds per body; the design work is the ledger and the fast/slow coupling under time acceleration. [Thermal](08-thermal-inventories.md)
8. **Learned surrogates belong only behind a propose-check-fallback contract,** with collision outcomes as the first justified use. Trajectory emulation of rings is not recommended. [Surrogates](10-learned-surrogates.md)

## Decisions to make today

Thirteen low-cost commitments, detailed with reasons and revisit conditions in [01-decide-today](01-decide-today.md):

| | Decision |
|---|---|
| D1 | Conservation ledger with named accounts, fed by every operator |
| D2 | Representation contract separating physical inventory from its representation |
| D3 | Anchored fixed-point coordinates for interacting particles |
| D4 | Order-independent accumulation; no float atomics in physics |
| D5 | Integer ticks with room for power-of-two rungs |
| D6 | Steps as declared operator schedules |
| D7 | Plan backreaction as on-device or synchronous, never lagged |
| D8 | Domains and boundary conditions as first-class (global frame, shearing sheet, body frame) |
| D9 | Every solver returns an error estimate and validity flag |
| D10 | Observables defined independently of representation |
| D11 | Physical units recorded with every scenario |
| D12 | Never-reused IDs with lineage |
| D13 | Step-commit protocol, time-queryable massive state, reserved per-particle fields |

## Foundational versus speculative

| Status | Methods |
|---|---|
| **Foundational now** (decisions and infrastructure) | D1–D13; CubeCL deterministic primitives; ledger; force-solver and collision-resolver traits with f64 oracles |
| **Foundational next** (cheap feasibility, mostly CPU) | f32 self-gravity precision with local coordinates and compensated sums; TRACE-style encounter fallback; shearing sheet with SEI; deterministic hard-sphere contacts; scaling laws scored against SPH data; phase-space sheet density and rendering |
| **First physics claims** | wakes in a patch against published pitch angles; polar particle-mesh for massive global rings; conservative fragment generation; tracer rungs; merge/split noise; stagnant-lid thermal model; collision residual surrogate |
| **Research programmes** | multiscale patch-to-ring closures; shear-periodic P³M; roughness and overstability campaigns; f32 planetary SPH offline; LBVH Barnes–Hut for debris; symmetric FMM if conservation fails; resonance maps; material point method |
| **Not recommended now** | real-time converged impact hydrodynamics; parallel-in-time integration; asynchronous variational integrators as a production clock; learned trajectory emulation for rings; native GPU f64 as production arithmetic |

## Promising methods with limited application in interactive planetary simulation

- **Heterogeneous multiscale coupling** of shearing-patch simulations to a global ring model ([A5](09-hybrid-analytic.md#a5--heterogeneous-multiscale-coupling-local-patches-feeding-a-global-model)). The only route found to collective physics at planetary scale on one GPU.
- **Phase-space sheet tessellation** for ring density and rendering ([A3](09-hybrid-analytic.md#a3--phase-space-sheet-lagrangian-tessellation-for-density-and-rendering)). Established in cosmology; cheap, interactive, and a density estimator for reconstruction studies.
- **TRACE-style reversible switching** with step rejection on a GPU-plus-CPU split ([T1](07-time-integration.md#t1--reversible-encounter-switching-with-step-rejection-trace)).
- **Polar FFT gravity with an exact thin-disk kernel** for global massive rings ([G3](02-gravity.md#g3--polar-or-log-polar-particle-mesh-for-global-thin-rings)).
- **Error-estimate tree acceptance** (Dehnen 2014) and **randomized root cells** (Barnes 2026) for tree error tails that match pre-registered gates ([gravity](02-gravity.md)).
- **Catalogue interpolation with k-means debris reconstruction** (SHARD 2026) as a conservative, real-time impact representation ([I2](05-impacts-fragmentation.md#i2--conservative-fragment-generation-in-n-body)).
- **Conformal, domain-gated, conservation-by-construction collision emulators** ([S2](10-learned-surrogates.md#s2--collision-outcome-emulators-on-top-of-scaling-laws)).
- **Deterministic GPU hard-sphere resolution** by contact-graph colouring ([K3](04-contacts.md#k3--deterministic-resolution-without-float-atomics)).
- **Moment-conserving two-particle merging** from plasma physics ([R1](06-adaptive-resolution.md#r1--moment-constrained-merge-and-split)).
- **Per-tracer Jacobi drift as a runtime fallback trigger** within its valid model ([A1](09-hybrid-analytic.md#a1--analytic-skeleton-plus-encke-residual-with-a-per-tracer-invariant-monitor)).
- **Material point method** for small strength-dominated bodies ([I7](05-impacts-fragmentation.md#i7--material-point-method-for-small-strength-dominated-bodies-promising-underused)).

## Contents

| File | Topic |
|---|---|
| [01-decide-today](01-decide-today.md) | Architectural decisions to make now |
| [02-gravity](02-gravity.md) | Direct sum, kick integration, polar particle-mesh, Barnes–Hut, FMM, TreePM, basis expansions |
| [03-rings-collective](03-rings-collective.md) | Scale analysis, shearing sheet, wake validation ladder, global modes |
| [04-contacts](04-contacts.md) | Broad phase, hard and soft spheres, determinism, missed contacts |
| [05-impacts-fragmentation](05-impacts-fragmentation.md) | Scaling laws, fragment generation, SPH, EOS, MFM, MPM |
| [06-adaptive-resolution](06-adaptive-resolution.md) | Merge and split, superparticles, particle–continuum hybrids, remeshing |
| [07-time-integration](07-time-integration.md) | Encounter switching, rungs, hierarchical splitting, reversibility, asynchronous and parallel-in-time |
| [08-thermal-inventories](08-thermal-inventories.md) | Ledger, interior thermal models, tides, impact heat, time acceleration |
| [09-hybrid-analytic](09-hybrid-analytic.md) | Encke residuals, resonance maps, phase-space sheets, reduced ring models, multiscale coupling |
| [10-learned-surrogates](10-learned-surrogates.md) | Acceptance contract, collision emulators, triage, learned dynamics |
| [11-experiment-ladder](11-experiment-ladder.md) | Ordered smallest experiments with pass criteria and stopping rules |
| [sources](sources.md) | Bibliography with verification status |
| [independent-reference/](independent-reference/README.md) | Follow-up: standalone Rust CPU reference (Gauss–Radau 15th order with a Gragg–Bulirsch–Stoer cross-check) for the 8,000-period lane validation; pilot run, confirmatory protocol frozen, not executed |

Every recommendation section gives the mathematical foundation, cost, failure modes, publications and implementations, fit with the Rust, wgpu, CubeCL and f32 stack, and the smallest feasibility experiment.

## Limits of this review

- No experiment was run. All costs for this hardware are estimates or extrapolations from EXP-006, EXP-010 and EXP-011.
- The literature surveys read abstracts, documentation and secondary summaries more often than full papers. Numerical targets intended for a protocol must be re-read at the source.
- Thresholds marked "proposed" are this review's choices, not published criteria.
- The review is informed by the incumbent; an independent Stage 1 proposal on the self-gravitating ring question would test whether the shearing-patch and multiscale conclusions survive without anchoring.

## Next steps for the architectural review

1. Decide which of D1–D13 to adopt; write each adopted one as an ADR with alternatives and a revisit condition, and run `cargo research impact` on the records listed in [01-decide-today](01-decide-today.md#relation-to-existing-records).
2. Reserve EXP IDs for Tier 0 and Tier 1 of the [ladder](11-experiment-ladder.md) in coordination with EXP-032's owner.
3. Leave EXP-032 and ADR-013 to their current process; revisit the Encke challenger only after EXP-032 reports.
