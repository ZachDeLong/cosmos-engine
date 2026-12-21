# ADR-035 (DRAFT, proposed): guarded session limit before 2³² − 1

**Not adopted.** This draft awaits architectural review. It is not in the decision register, which has no "proposed" status.

**Decision proposed.** Adopt W-H as the mitigation for EXP-048. No session runs past tick L = 2³² − 2. A request that would pass it is refused whole, before any recording, state change or GPU work, with an error that leaves the run usable. The viewer stops at L and shows a persistent notification.

**Mitigation, not resolution.** The shipped kernels are unchanged and keep both EXP-048 defects: the zero-step dispatch at multiples of 2³², and the first-encounter sentinel at 2³² − 1. They are never driven into them. EXP-048 would become *mitigated (guarded at L)*, never *fixed*.

**Evidence**
- EXP-050 run 1 (`f246f06`): every criterion passed except G2 item 1, the message's visibility. That failed verdict stands.
- EXP-050 addendum 1 (`e00141e`): the corrected notification passes. Production exclusion, K1, all of G2 and P2 were rerun; the remaining results carry over through a gate that held.

**Consequences**
- A session is limited to about 1.1 × 10⁸ moon periods: about 4.2 days at 300 periods/s. On the qualified hardware at 360 Hz, a recording reaches the separate `MAX_EVENTS` limit first.
- The record format, ordinary results and ADR-033's release claims are unchanged.

**Alternatives**
- EXP-049's corrected kernels: correct, but over the P1 cost ceiling (1.0202 at 10k fused).
- Epoch-specialized execution: feasible, and the preferred route to resolving EXP-048.

**Revisit** on any reopening condition in section 7 of the EXP-050 protocol, for example a need for sessions beyond L or a shipped rate that reaches L within 24 hours.
