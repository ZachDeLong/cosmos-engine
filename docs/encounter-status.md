# Encounter handling: status after review

This note tracks progress on [encounter-architectures.md](encounter-architectures.md),
which is sealed evidence for ADR-026 and stays as written for review.

**Review answers (Zach, 2026-12-18):**

1. **Moon radius:** approved. It is configurable, with an absorbing surface
   for massless tracers and recorded collision events
   ([ADR-026](../decisions/ADR-026.json)). Point-mass fixtures are
   unchanged. Material collision physics is separate work.
2. **Fallback:** a CPU f64 fallback is acceptable for the first prototype.
   Synchronization overhead, worst-case latency and simultaneous-encounter
   scaling must be measured before a production choice.
3. **Reversibility:** prioritized for conservative encounters. Absorption
   and deliberate interventions are separate, irreversible events.
4. **Prototype order:** D and E first, then C if warranted.

**Results:**

- **[EXP-036](validation/encounter-reference-v3.md):** the reference now
  qualifies for:
  - close passes (C) and fast flybys (F);
  - the absorbing-surface families HS and HR;
  - G, S, X and the horseshoes, still.
  Designed absorbing passes (H) are information only.
- **[EXP-037](validation/encounter-options.md):** neither D nor E is
  eligible:
  - one asymmetric switching decision broke both schemes' reversibility;
  - E also missed accuracy on designed close passes.
  A CPU fallback beside the 1,000,000-tracer ring costs 0.2 ms per
  synchronized step when idle, and at most 13.4 ms through 3,165
  simultaneous encounters (D). Option C is warranted
  ([ADR-027](../decisions/ADR-027.json), provisional).
- **[EXP-039](validation/encounter-option-c.md):** option C (smooth
  changeover) is not eligible either:
  - it removed the switching mismatches;
  - its inner integrator's asymmetry (2.2×10⁻⁹) still breaks RV1;
  - it fails S3 on C;
  - it is less accurate than D between 0.5 and 5 r_H at the bulk step.
- **No prototype meets every gate.** The tradeoff is with review
  ([ADR-028](../decisions/ADR-028.json)). Options:
  1. adopt D and document its rare reversibility breaks;
  2. give D a time-symmetric fallback;
  3. repair E for a GPU-resident path.
- **Bulk limit.** End-to-end S1, S2 and S11 at the 16-step bulk cannot be
  met by any option that keeps the default kernel. That also needs a
  protocol decision.

Moon dragging stays disabled until a solver passes the applicable gates
end to end.
