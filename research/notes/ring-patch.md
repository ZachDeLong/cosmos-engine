# A patch of ring with collisions: does a GPU-friendly contact rule give the published answer?

21 December 2026 · Claude · base 5612fac, engine unchanged · exploratory (Tier 2)

**Question.** The GPU wants to resolve all contacts of a step at once. Published ring codes resolve them one at a time in random order. Does the order-free rule still give the published velocity dispersion and viscosity, and in how many steps per orbit? The answer picks the contact rule in [the design](../../docs/RING-PATCH.md).

**Expected.** Committed before any run of the study. By then I had run the self-checks, and one short try at an unpublished setting (optical depth 0.7, restitution 0.3) to time the code. One self-check already counts against the order-free rule: in a crowded clump of perfectly elastic particles it created energy where particles had several contacts in one step.

The published case is Rein & Latter (2013), Figure 1: restitution 0.5, no self-gravity, 25 × 25 particle radii. I read the points from the figure's vector drawing. The limit is 10% on the dispersion c² and on the viscosity, because the paper's own simulation and kinetic theory differ by up to 8% and 14%.

| | Expectation |
|---|---|
| P1 | One at a time, 1,000 steps per orbit: within 10% at optical depths 0.3, 0.5, 1, 1.5 and 2 |
| P2 | All at once, 1,000 steps: within 10% up to depth 1, too hot at 1.5 and 2 |
| P3 | Sharing each impulse among a particle's contacts brings 1.5 and 2 back within 10% |
| P4 | 200 steps per orbit stays within 10% of 1,000. 100 does not |
| P5 | Springs with a contact of 1/400 orbit pass. 1/100 orbit fails at depth 1.5 |
| P6 | f32 matches f64 within the scatter. A patch 4.5 times wider matches within 5% |
| P7 | Restitution 0.6 settles at depth 0.3. Restitution 0.75 keeps heating |
| P8 | REBOUND on the same patch is within 5% of one at a time |
| P9 | With self-gravity, optical depth 0.3 and Hill ratio 0.81 (Michikoshi et al. 2015, model 28): inner wake angle 30 ± 5°, outer 13.5 ± 5°. Depth 0.1 shows no wakes. Particles at rest on each other sink in slowly unless pushed apart |
