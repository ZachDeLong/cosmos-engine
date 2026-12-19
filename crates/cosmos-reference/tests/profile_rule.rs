//! The shared profile bin rule (`cosmos_core::profile`) is the ring-lanes
//! protocol rule (`lanes::bin_of`), which stays untouched because sealed
//! evidence depends on it. Exhaustive over every f32 in [0.25, 1).

use cosmos_core::profile;
use cosmos_reference::lanes;

#[test]
fn profile_constants_and_bin_rule_equal_lanes() {
    assert_eq!(profile::R_MIN, lanes::R_MIN);
    assert_eq!(profile::R_MAX, lanes::R_MAX);
    assert_eq!(profile::BINS, lanes::BINS);
    assert_eq!(profile::BIN, lanes::BIN);
    for bits in 0.25f32.to_bits()..1.0f32.to_bits() {
        let r = f32::from_bits(bits) as f64;
        assert_eq!(profile::bin_of(r), lanes::bin_of(r), "r = {r:e}");
    }
    for i in 0..profile::BINS {
        assert_eq!(profile::bin_center(i), lanes::bin_center(i));
    }
}
