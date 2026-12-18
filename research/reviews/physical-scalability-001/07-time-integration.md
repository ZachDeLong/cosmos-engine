# Multiscale temporal integration and asynchronous simulation

[Review index](README.md) · [Decisions today](01-decide-today.md) · [Adaptive resolution](06-adaptive-resolution.md) · [Sources](sources.md)

**Bottom line.** The most valuable near-term method is a *time-symmetric switch with step rejection* for close encounters (TRACE, 2024), run as a CPU f64 fallback for the small set of tracers the GPU already flags. Per-tracer power-of-two timestep rungs are much safer for massless tracers than in self-gravitating codes and are the next step once profiling shows that encounter neighbourhoods dominate cost. Hierarchical Hamiltonian splitting is the right scheme once particles interact. Asynchronous variational integrators and parallel-in-time methods are research-only.

ADR-015 (defer independent clocks) is consistent with this. The review only asks that the clock and data layout reserve room now ([D5](01-decide-today.md#d5--time-as-integer-ticks-with-room-for-power-of-two-rungs)).

## T1 · Reversible encounter switching with step rejection (TRACE)

**Foundation.** Split the Hamiltonian into a Kepler part, interaction kicks and close-encounter terms. Mercury (Chambers 1999) and SyMBA (Duncan, Levison & Lee 1998) move pairwise forces into a substepped integrator through smooth changeover functions K(r). MERCURIUS (Rein et al. 2019) showed that a step-wise Heaviside switch gives the same short-term accuracy, but non-smooth switching still costs long-term accuracy. Hernandez & Dehnen (2023) showed how to switch *reversibly*: evaluate the switching condition with a time-symmetric rule over the step, and if the trial step violates it, reject the step and redo it with the other integrator. TRACE (Lu, Hernandez & Rein 2024) applies this to planetary systems, including encounters with the central body; a few percent of steps are redone, long-term error growth drops by orders of magnitude, and it is reported up to 13× faster than MERCURIUS at equal accuracy. It is in REBOUND, with later collision and fragmentation support (arXiv:2505.04399).

**Cost.** Bulk cost unchanged; each encounter costs O(substeps) for the flagged pair; memory is a compact encounter list.

**Failure modes.** Redo steps make cost data-dependent (frame-time tails). The fallback must be f64; an f32 high-order integrator is inadequate. A non-symmetric switch silently loses reversibility.

**Fit.** Directly extends EXP-029's flags. Proposed step: the GPU takes the WH step and raises flags using a time-symmetric test of start and end states; flagged tracers are compacted, read back and redone on the CPU in f64 (IAS15-like adaptive integrator or a substepped Kepler-plus-kick in the moon frame); results are written back before the tick commits. A deterministic CPU fallback (fixed iteration order, no thread-order dependence) keeps replay bitwise. GENGA and GENGA II (Grimm & Stadel 2014; Grimm et al. 2022) are the GPU precedent: a hybrid symplectic integrator with hierarchical close-encounter levels, practical up to tens of thousands of fully interacting bodies.

**Smallest experiment (CPU f64, no GPU).** 10⁴ tracers on encounter trajectories with the moon, minimum distances down to 0.05 Hill radii. Compare WH only, a MERCURIUS-style switch, and a TRACE-style symmetric switch with redo, using REBOUND's IAS15 as the oracle. Pass for TRACE-style: median per-encounter |ΔC_J/C_J| ≤ 1e-10; forward–reverse integration returns within 1e-9 relative for ≥ 99% of tracers; redo fraction ≤ 5% of flagged steps; scattered Δa distribution consistent with the oracle by a test declared in advance. This is the cheapest route to ADR-014's revisit condition.

## T2 · Power-of-two rungs for massless tracers

**Foundation.** Tracer i uses dtᵢ = Δ/2^rᵢ (Makino 1991; Aarseth). Only active rungs advance at a sub-tick. In self-gravitating codes this is neither symplectic nor reversible when rungs change, and one-sided kicks violate Newton's third law. **For massless tracers the momentum objection does not apply**: they exert no force. Each tracer's map is symplectic for its own time-dependent Hamiltonian while its rung is fixed. Errors come only from rung changes and from the accuracy of the massive-body positions used at sub-tick kicks.

**Cost.** Work Σ_r N_r·2^r instead of N·2^R_max; one byte per tracer for the rung plus an index permutation.

**GPU form.** Each macro step, a stable counting sort by rung (prefix sums), then one dispatch per active rung over a contiguous range, launched indirectly so the CPU never reads counts. This removes divergence. Rung 0 is today's kernel unchanged. wgpu supports indirect dispatch; whether CubeCL 0.11 exposes it is UNVERIFIED.

**Failure modes.** Secular drift when tracers migrate between rungs often; density "edges" at rung boundaries; the kick needs moon positions at every sub-tick, so the ephemeris must be a function of time (dense output or a per-sub-tick table).

**Smallest experiment.** Circular restricted problem with tracers near the moon's Hill sphere, 3–4 rungs by distance to the moon, rungs fixed per epoch versus re-evaluated each macro step. Pass: per-tracer Jacobi constant has no secular trend over 10⁵ moon periods (slope consistent with zero at 2σ) and its error is within 2× the all-finest-step reference; work reduction ≥ 3× on a realistic ring.

## T3 · Hierarchical Hamiltonian splitting (when particles interact)

**Foundation.** Pelupessy, Jänes & Portegies Zwart (2012) split H = H_slow + H_fast recursively by timestep. Slow particles drift with the long step, fast ones with half steps, and slow–fast interactions are symmetric kicks. The result is second order, time-symmetric and *manifestly momentum conserving*, because every pair interaction is two-sided inside one operator. Later uses: Zhu (2017, FMM with this splitting), GADGET-4's optional hierarchical integrator (Springel et al. 2021), FROST (Rantala et al. 2021, fourth-order forward-symplectic variant on CUDA), with a collisionless assessment by Aguilar-Argüello et al. (2022).

**Cost.** More force evaluations than one-sided block steps. Each level needs a partition and forces on an active subset of sinks.

**Failure modes.** Not strictly symplectic with an adaptive, particle-dependent criterion; relies on a symmetrised timestep criterion; extra force passes.

**Fit and decision for today.** Not needed for tracers. Needed once ring particles gravitate or collide. **Choose a gravity data structure that can evaluate forces on a subset of sinks from all sources without a full rebuild** ([gravity](02-gravity.md)).

**Smallest experiment.** CPU f64, 10³ self-gravitating ring particles plus a moon, against global-step leapfrog. Pass: momentum to 1e-14 relative; bounded |ΔE/E| without trend over 10⁴ periods; ≥ 2× less work at equal energy error.

## T4 · Reversibility audits and bitwise replay

**Foundation.** Time symmetry and reversibility are distinct, and time-symmetric adaptive integrators can still drift (Hernandez & Bertschinger 2018). JANUS (Rein & Tamayo 2018) is bitwise reversible: positions and velocities are integers and floating point is used only to evaluate forces. Rein & Tamayo (2017) argue for exact reproducibility through stored initial state and code version, which is the project's replay philosophy.

**Adopt now (tests, not methods).** Forward N steps, reverse velocities, N steps back, measure phase-space distance; fit secular slopes of invariants rather than maxima; rerun with switching disabled to isolate switching error. These cost nothing and should accompany every switch or rung experiment.

**Speculative.** Fixed-point tracer state for bitwise reversibility and rewind. It aligns with [D3](01-decide-today.md#d3--choose-interacting-particle-coordinates-for-f32-anchored-fixed-point) and with the math64 work in progress, but has not been measured. Smallest test: 64-bit fixed-point positions and velocities with f32 Kepler drift on offsets; pass if forward–reverse over 10⁶ steps returns bit-identical state for every non-encounter tracer at ≤ 1.5× today's per-step cost.

## T5 · Asynchronous variational integrators and discrete events

**Foundation.** Lew, Marsden, Ortiz & West (2003): each element carries its own step, not necessarily commensurate; derived from a discrete Hamilton's principle, they conserve momenta and a discrete multisymplectic structure and keep energy bounded in practice; extended to contact (arXiv:1007.3240). Execution is a priority queue of next update times.

**Fit.** Poor on the GPU: heaps serialise; arbitrary step ratios lose the integer clock. Quantising update times into bins turns AVI into T2, so its main value is as theory justifying per-tracer rungs.

**Borrowable idea.** Time Warp optimistic simulation (Jefferson 1985): when a user edit arrives for tick T while the GPU has speculatively run ahead to T+k, roll back to a snapshot and replay. This needs cheap ring-buffered GPU snapshots. Worth keeping in mind for interactive latency; not needed while edits are applied at the next tick boundary.

## T6 · Parallel-in-time

Saha, Stadel & Tremaine (1997) parallelise over time intervals for near-Keplerian systems; Parareal iterates U_{n+1}^{k+1} = G(U_n^{k+1}) + F(U_n^k) − G(U_n^k). Parareal destroys symplecticity unless symmetrised (Dai et al. 2013). The GPU is already saturated by particle parallelism, so this has no interactive value. Possibly useful for offline fast-forward of very long secular evolution. Not recommended.

## Ranked

1. **T1** as the encounter fallback. Foundational for Stage 3 and for any moon-through-ring scenario.
2. **T4 tests** immediately, as standard practice for every switching experiment.
3. **T2** after a profile shows encounter neighbourhoods dominate; gate on the Jacobi secular test.
4. **T3** when particles interact.
5. **T5, T6** research-only.

## Cheap commitments now

These overlap [the main decision list](01-decide-today.md):

- Sub-divisible integer clock (D5).
- Massive-body state as a function of time, not just "current state": the kick must be able to query moon positions at any sub-tick. Rungs, the encounter fallback and rollback all need it.
- Reserve per-tracer fields in the buffer layout and save format: rung (u8), representation level, encounter state, represented mass or statistical weight (1 for today's tracers).
- A step-commit protocol: compute → audit (flags, conservation) → optional redo or fallback → commit at the tick boundary.
- Counter-based RNG keyed by (ID, tick) for any stochastic operator; stable, deterministic rung sorting.

**Limited application in interactive simulation:** TRACE-style reversible switching (not yet used in a GPU or interactive code that the survey found); JANUS-style bitwise reversibility as a user-facing rewind; Time Warp rollback for user edits.
