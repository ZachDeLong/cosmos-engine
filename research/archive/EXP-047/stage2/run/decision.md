# EXP-047 Stage 2 decision

Run `C:\Users\zachd\cosmos-engine\target\exp-047\stage2\a250bf4f1b6d-20261220-053219`, pin `ace3e5438604d39b75ff6350d4452910c9df043d`, pass: pin ace3e5438604d39b75ff6350d4452910c9df043d.

- A0: pass (gates and scales identical)
- V1-V8 at the release candidate: pass ({'replay_modes_exit': 0, 'core_tests_exit': 0, 'seek_verify_exit': 0, 'runs': 18, 'runs_passing': 18, 'primary_v3_live_match': 6, 'primaries': 6, 'captures': 5040, 'cancels': 231, 'pass': True})

| Tracers | M3 limited | M3 full | O1 | O2 | O3 | O4 | O5 | O6 | New seek workloads | Decision |
|---|---|---|---|---|---|---|---|---|---|---|
| 10000 | pass | pass | pass | n/a | pass | pass | pass | pass | seek-long pass, seek-cold pass, seek-compare2 pass | Fully qualified for Milestone 4A. |
| 100000 | pass | pass | n/a | n/a | pass | pass | pass | pass | seek-long pass, seek-cold pass, seek-compare2 pass | Fully qualified for Milestone 4A. |
| 1000000 | pass | pass | n/a | pass | pass | pass | pass | pass | seek-long pass, seek-cold pass, seek-compare2 pass | Fully qualified for Milestone 4A. |
