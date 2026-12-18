# Sources

Checked by web search on 2026-12-18 through three search subagents (Claude Sonnet). "Verified" means the citation and the stated claim were confirmed from an abstract, publisher or ADS page. Full texts were mostly not read. "Unverified" items are from the reviewer's memory and should be checked before being cited in an ADR.

## Integrators, precision, GPU test-particle codes

| Source | Status | Relevant claim |
|---|---|---|
| Wisdom & Holman 1991, AJ 102, 1528 | verified | Kepler-drift plus interaction-kick symplectic map. |
| Wisdom & Holman 1992, AJ 104, 2022 | verified | Step-size resonances between the step and mean-motion differences; artificial chaos where they overlap. |
| Rauch & Holman 1999, AJ 117, 1087, astro-ph/9803340 | verified | WH unstable for eccentric orbits unless the step resolves pericentre. |
| Wisdom, Holman & Touma 1996, Fields Inst. Comm. 10, 217 | verified (secondary for the scaling) | Correctors remove O(εhⁿ) terms; leading error then O(ε²h²). |
| Wisdom 2006, AJ 131, 2294 | **unverified** | Corrector coefficients for heliocentric maps. |
| Rein & Tamayo 2015, MNRAS 452, 376, arXiv:1506.01084 | verified | WHFast: unbiased roundoff, energy error a random walk (Brouwer's law). |
| Rein, Tamayo & Brown 2019, MNRAS 489, 4632, arXiv:1907.11335; companion arXiv:1908.03468 | verified | SABA, WHCKL, kernel methods; kernel methods best for secularly evolving systems. |
| Javaheri, Rein & Tamayo 2023, arXiv:2307.05683 | verified | WHFast512: Solar System for 5 Gyr in < 1.4 days, ≈ 5× over scalar. |
| Zhang & Gladman, GLISSE, arXiv:2011.03484 | verified (journal/year unverified) | GPU test particles in double precision; planets precomputed on CPU in chunks; encounters deactivated at 1–3 Hill radii; ≈ 100× over CPU. |
| Grimm & Stadel 2014, ApJ 796, 23; Grimm et al. 2022, ApJ 932, 124 | verified | GENGA and GENGA II, test-particle modes. |
| Hernandez & Holman 2021, MNRAS 502, 556, arXiv:2010.13907 | verified | EnckeHH: Encke formulation reaching Brouwer-law roundoff growth; not symplectic. |
| Brouwer 1937, AJ 46, 149 | **unverified** (invoked by Rein & Tamayo 2015) | Energy error ∝ √N, longitude error ∝ N^1.5 under random roundoff. |
| Lu, Hernandez & Rein 2024, MNRAS 533, 3708, arXiv:2405.03800 | verified | TRACE: time-reversible hybrid, WHFast plus BS/IAS15 for encounters. |
| Rein et al. 2019, MNRAS 485, 5490 (MERCURIUS) | **unverified** | Smooth changeover hybrid. |
| Earn & Tremaine 1992, Physica D 56, 1 | **unverified** | Lattice maps: Hamiltonian maps iterated without roundoff. |
| Rein & Tamayo 2018, MNRAS 473, 3351 (JANUS) | **unverified** | Bitwise-reversible integer leapfrog. |
| Barad, arXiv:2611.05365, "A wider state, not wider arithmetic, for single-precision time integration" | title verified, **content unread** | Possibly direct prior art for architecture A. Read before building A. |
| arXiv:2104.10269, "Tuning symplectic integrators is easy and worthwhile" | title verified | Compensated summation in symplectic integrators. |
| Search result | — | No published f32 or double-single test-particle integrator for rings or the CR3BP on consumer GPUs was found. Limited search. |

## Resonance theory, maps, semi-analytic and streamline models

| Source | Status | Relevant claim |
|---|---|---|
| Wisdom 1980, AJ 85, 1122 | verified (secondary) | Chaotic zone half-width ≈ 1.3 μ^(2/7). |
| Duncan, Quinn & Tremaine 1989, Icarus 82, 402 | citation verified, claims partly | Encounter map applied once per conjunction; coefficient ≈ 1.5. |
| Wisdom 1982, AJ 87, 577; 1983, Icarus 56, 51 | verified (1982) | Algebraic map ≈ 1000× faster than integration; early gap too narrow. |
| Henrard & Lemaitre 1983, Celest. Mech. 30, 197 | verified | Second fundamental model: one-degree-of-freedom Andoyer Hamiltonian. |
| Malhotra & Zhang 2020, MNRAS 496, 3152, arXiv:2006.09452 | verified | First-order resonance widths do not diverge as e → 0; "bridges" link adjacent resonances. |
| Petit, Laskar & Boué 2017, A&A 607, A35; Hadden & Lithwick 2018, AJ 156, 95 | verified | First-order overlap criteria extending Wisdom 1980. |
| Hadden & Tamayo 2022, celmech, arXiv:2205.10385; Hadden 2019, arXiv:1909.05264 | verified | Disturbing-function and Lie-series tooling with REBOUND interface; integrable MMR model. |
| Goldreich & Tremaine 1980, ApJ 241, 425 | citation verified | Disk–satellite interaction. The per-encounter kick e = 2.24 μ (a/Δa)² is **unverified**. |
| Goldreich & Tremaine 1982, ARA&A 20, 249; Borderies, Goldreich & Tremaine 1982–85 | **unverified** | Streamline formalism. |
| Hahn & Spitale 2013, ApJ 772, 122, arXiv:1306.1135; Hahn et al. 2025, arXiv:2505.06639 | verified | epi_int: symplectic streamline ("wire") integrator for self-gravitating rings; modes persist > 10⁵ orbits. |
| Showalter et al. 1986, Icarus 66, 297 | verified | Per-passage kick model of satellite wakes. |
| Touma, Tremaine & Kazandjian 2009, MNRAS 394, 1085 | verified | Softened Gauss N-ring secular code; no resonances. |
| Danielson, Neta & Early 1994 (DSST), DTIC ADA276836 | verified | Mean-element integration with long steps plus short-period recovery. |
| Deprit 1969, Celest. Mech. 1, 12 | **unverified** | Lie transforms. |
| Accelerator one-turn maps (PAC 1993; SLAC-PUB-6164; IPAC 2022 WEPOMS053) | verified | Non-symplectic truncated Taylor maps show artificial diffusion under iteration; symplectified maps are usable. |

## Flow maps, phase-space sheets, operators, learned models, rendering

| Source | Status | Relevant claim |
|---|---|---|
| Abel, Hahn & Kaehler 2012, MNRAS 427, 61, arXiv:1111.3944; Shandarin, Habib & Heitmann 2012, PRD 85, 083005 | verified | Particles as vertices of a phase-space sheet; density and caustics from the mesh. |
| Hahn & Angulo 2016, MNRAS 455, 1115, arXiv:1501.01959; Sousbie & Colombi 2016, JCP 321, 644 | verified | Adaptive sheet refinement. Refinement-cost growth under mixing is **unverified**. |
| Mercier, Yin & Nave, arXiv:1309.2731; Yin et al. 2021, JCP; Krah et al. 2024, CiCP 35, 905, arXiv:2311.09379 | verified | Characteristic mapping: flow-map semigroup, submap composition; 1D+1V Vlasov–Poisson only. |
| Armellin et al. 2010, CMDA 107, 451; Wittig et al. 2015, CMDA 122, 239 | verified | Taylor flow maps replace Monte Carlo; automatic domain splitting when truncation error exceeds a bound. Speedups **unverified**. |
| Pérez-Palau, Masdemont & Gómez 2015, CMDA | verified (vol/page unverified) | Jet transport. |
| Servadio, Arnas & Linares 2022, JGCD, arXiv:2110.12119 | verified | Koopman propagation near libration points; horizon limits **unverified**. |
| Dellnitz et al. 2005, IJBC 15, 699 | verified | Transfer-operator (almost-invariant set) analysis of the restricted problem. |
| Greydanus et al. 2019; Jin et al. 2020; Cai et al. 2021, arXiv:2111.15631; Breen et al. 2020, MNRAS 494, 2465; Saz Ulibarrena et al. 2024, arXiv:2310.20398 | verified | Learned propagators; accurate over bounded intervals; energy-error levels **unverified**. |
| Gander & Hairer 2014, JCAM 259, 2 | verified | Parareal for Hamiltonian systems analysed by backward error analysis. |
| Qu et al. 2019 (BiMocq²); Deng et al. 2023, arXiv:2312.14635 | verified | Long-range flow maps avoid repeated interpolation and so reduce dissipation. |
| Schütz, Kerbl & Wimmer 2021, CGF 40(4), 115, arXiv:2104.07526 | verified | ≈ 796 M points at 62–64 fps on an RTX 3090 with compute-shader rasterisation; best case, pre-stored points. |
