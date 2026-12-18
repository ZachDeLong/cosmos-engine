# Import verification · 2026-12-18

Local Windows checkout at 01ca079 with the research tools under development and concurrent untracked work. This records verification during import. No new production accuracy or timing baseline was adopted.

- `cargo research validate gpu` required the GPU, ran the tool tests and serial workspace tests, and reproduced Phase 0A accuracy with exact hashes and floats within 1e-9 relative. The test names below are extracted from that invocation.
- `cargo research run EXP-002` completed under target/research-runs and the archived SHA-256 checks still passed.
- The two CPU precision probe runs matched run1.txt and run2.txt. The four standalone Rust study scripts were exercised from scratch copies with -Smoke. The matched CSV counts were 4 adaptive, 6 predictive, 8 queue and 61 replay-free. These checks cover initial checkpoints only.
- The archived lane JSON used as a candidate failed comparison on A6 and A8 as expected. The long studies and the Python reconstruction studies were not rerun for this import.

## Captured test outcomes

```text
test tests::ids_dates_and_design ... ok
test tests::seal_is_additive ... ok
test tests::malformed_gates_fail ... ok
test tests::graph_and_impact ... ok
test tests::compare_fixtures_before_verdicts ... ok
test detmath::tests::exact_cubes ... ok
test detmath::tests::matches_libm_within_two_ulp ... ok
test hash::tests::fnv1a_reference_vector ... ok
test hash::tests::sign_of_zero_matters ... ok
test rng::tests::same_seed_same_stream ... ok
test rng::tests::stream_is_frozen ... ok
test rng::tests::uniform_in_range ... ok
test scenario::tests::plummer_com_frame ... ok
test scenario::tests::plummer_is_deterministic ... ok
test scenario::tests::ring_tracers_in_annulus_relative_to_planet ... ok
test vec3::tests::cross_is_right_handed ... ok
test vec3::tests::norm_of_3_4_0 ... ok
test draw_observes_compute_output_without_copies ... ok
test gpu_all_pairs_matches_cpu_reference ... ok
test dispatch_splits_preserve_the_clock ... ok
test moon_mass_edit_matches_cpu ... ok
test reduced_diagnostics_report_failures_and_encounters ... ok
test close_encounter_is_flagged ... ok
test representation_error_against_cpu_wh ... ok
test unbound_tracer_is_reported ... ok
test comparison::tests::closest_approach_catches_flyby_between_endpoints ... ok
test comparison::tests::steps_are_multiples_of_outputs ... ok
test diagnostics::tests::acceptance_binary_invariants ... ok
test forces::tests::inverse_square ... ok
test forces::tests::plummer_softening_value ... ok
test forces::tests::sampled_targets_match_pairwise ... ok
test forces::tests::tracer_matches_massive_formula ... ok
test integrate::tests::leapfrog_cache_matches_fresh_eval ... ok
test integrate::tests::leapfrog_is_time_reversible ... ok
test kepler::tests::drift_matches_analytic_orbit ... ok
test kepler::tests::drift_rejects_unbound ... ok
test kepler::tests::kepler_equation_residual ... ok
test kepler::tests::round_trip_initial_position ... ok
test kepler::tests::state_round_trips ... ok
test lanes::tests::circular_orbit_elements ... ok
test lanes::tests::lane_finder_finds_injected_dip ... ok
test lanes::tests::resonance_table_matches_protocol ... ok
test lanes::tests::uniform_ring_has_unit_density ... ok
test wh::tests::mass_edit_is_continuous ... ok
test wh::tests::no_moon_is_exact_kepler ... ok
test wh::tests::two_body_positions_reproduce_initial_state ... ok
test circular_binary_matches_independent_calculation ... ok
test circular_binary_plan_gates ... ok
test eccentric_binary_converges_second_order ... ok
test integrator_comparison::close_encounter_is_flagged ... ok
test integrator_comparison::wisdom_holman_beats_leapfrog_at_equal_steps ... ok
test integrator_comparison::wisdom_holman_converges_and_control_is_exact ... ok
test plummer_snapshot_is_reproducible_and_consistent ... ok
test ring_fixture_leapfrog_converges_to_rk4 ... ok
```
