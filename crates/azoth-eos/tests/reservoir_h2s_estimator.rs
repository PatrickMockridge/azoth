//! The reservoir H2S estimator and its temperature inversion against the NeqSim capture.
//!
//! Values are `validation/neqsim/captures/reservoir_h2s_estimator_probe.tsv`, recorded
//! from NeqSim at 588eeac.

#![allow(clippy::excessive_precision)] // the literals are the capture's digits, kept verbatim

use azoth_core::units::{kelvins, pascals};
use azoth_eos::reservoir_h2s_equilibration_temperature::reservoir_h2s_equilibration_temperature;
use azoth_eos::reservoir_h2s_estimator::reservoir_h2s_estimator;

const NAMES: &[&str] = &[
    "nitrogen", "CO2", "methane", "ethane", "propane", "n-butane", "n-hexane",
];

fn feed(co2: f64) -> Vec<f64> {
    vec![0.005, co2, 0.80 - co2, 0.08, 0.04, 0.025, 0.05]
}

fn close(actual: f64, expected: f64, relative: f64) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs().max(f64::MIN_POSITIVE),
        "{actual} is not within {relative} of {expected}"
    );
}

#[test]
fn the_ncs_gas_at_100_c_matches_the_capture() {
    let result = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(373.15),
        pascals(32.0e6),
        &feed(0.01),
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.h2s_ppm, 0.96293413141729056, 1.0e-10);
    close(result.h2s_fugacity.value, 14.628887886769228, 1.0e-10);
    close(result.siderite_stability_margin, 2.101253731493232, 1.0e-10);
    close(result.pyrite_stability_margin, 1.6917976221841329, 1.0e-10);
    assert!(result.buffer_consistent);
    assert!(result.converged);
    close(result.fe_carbonate_activity, 0.38, 1.0e-15);
    close(result.water_activity, 1.0, 1.0e-15);
}

#[test]
fn the_ncs_gas_at_160_c_matches_the_capture() {
    let result = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(433.15),
        pascals(80.0e6),
        &feed(0.04),
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.h2s_ppm, 12.569182999495068, 1.0e-10);
    close(result.h2s_fugacity.value, 617.63698986439285, 1.0e-10);
    close(
        result.siderite_stability_margin,
        1.8229263150030157,
        1.0e-10,
    );
    close(result.pyrite_stability_margin, 1.2091090165184230, 1.0e-10);
    assert!(result.buffer_consistent);
}

#[test]
fn low_co2_flags_the_magnetite_field() {
    let result = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(423.15),
        pascals(60.0e6),
        &feed(1.0e-6),
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(
        result.siderite_stability_margin,
        -2.7154041539672850,
        1.0e-8,
    );
    close(result.pyrite_stability_margin, -1.5733749918711484, 1.0e-8);
    assert!(!result.buffer_consistent);
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.message.contains("siderite-magnetite"))
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.message.contains("pyrite-pyrrhotite"))
    );
}

#[test]
fn the_h2s_seed_does_not_change_the_answer() {
    let plain = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        None,
        None,
        None,
    )
    .expect("the state converges");
    let mut seeded_z = feed(0.03);
    for value in &mut seeded_z {
        *value /= 1.0 + 1.0e-5;
    }
    seeded_z.push(1.0e-5 / (1.0 + 1.0e-5));
    let mut seeded_names = NAMES.to_vec();
    seeded_names.push("H2S");
    let seeded = reservoir_h2s_estimator(
        &seeded_names,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &seeded_z,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(plain.h2s_ppm, 6.4807136768613525, 1.0e-10);
    close(seeded.h2s_ppm, plain.h2s_ppm, 1.0e-8);
}

#[test]
fn the_iron_activity_scales_the_buffer() {
    let pure = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(403.15),
        pascals(45.0e6),
        &feed(0.03),
        Some(1.0),
        None,
        None,
    )
    .expect("the state converges");
    let quarter = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(403.15),
        pascals(45.0e6),
        &feed(0.03),
        Some(0.25),
        None,
        None,
    )
    .expect("the state converges");
    close(quarter.h2s_ppm / pure.h2s_ppm, 2.0, 1.0e-4);
    let water = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(403.15),
        pascals(45.0e6),
        &feed(0.03),
        Some(1.0),
        Some(0.9),
        None,
    )
    .expect("the state converges");
    close(water.h2s_ppm / pure.h2s_ppm, 0.9_f64.powf(0.75), 1.0e-4);
}

#[test]
fn the_documentation_example_matches_the_capture() {
    let names = ["CO2", "methane", "ethane", "propane", "n-hexane"];
    let z = [0.03, 0.80, 0.08, 0.04, 0.05];
    let result = reservoir_h2s_estimator(
        &names,
        "srk",
        kelvins(413.15),
        pascals(55.0e6),
        &z,
        None,
        Some(0.97),
        None,
    )
    .expect("the state converges");
    close(result.h2s_ppm, 6.1376879871891020, 1.0e-10);
    close(result.h2s_fugacity.value, 186.08304595702590, 1.0e-10);
    assert!(result.buffer_consistent);
}

#[test]
fn the_equilibration_temperature_inverts_the_buffer() {
    let base = reservoir_h2s_estimator(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        None,
        None,
        None,
    )
    .expect("the state converges");
    let inverted = reservoir_h2s_equilibration_temperature(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        base.h2s_ppm,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the inversion runs");
    close(
        inverted.temperature.expect("the base inverts").value,
        413.15106811523435,
        1.0e-9,
    );
    let doubled = reservoir_h2s_equilibration_temperature(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        2.0 * base.h2s_ppm,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the inversion runs");
    close(
        doubled.temperature.expect("2x inverts").value,
        434.15204467773435,
        1.0e-9,
    );
    let custom = reservoir_h2s_equilibration_temperature(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        base.h2s_ppm,
        None,
        None,
        None,
        Some(350.0),
        Some(450.0),
    )
    .expect("the inversion runs");
    close(
        custom.temperature.expect("custom bounds invert").value,
        413.15002441406250,
        1.0e-9,
    );
    let outside = reservoir_h2s_equilibration_temperature(
        NAMES,
        "srk",
        kelvins(413.15),
        pascals(50.0e6),
        &feed(0.03),
        1.0e6,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the inversion runs");
    assert!(outside.temperature.is_none());
}

#[test]
fn the_refusals_are_the_class_s() {
    let no_co2 = ["methane", "ethane"];
    assert!(
        reservoir_h2s_estimator(
            &no_co2,
            "srk",
            kelvins(373.15),
            pascals(30.0e6),
            &[0.9, 0.1],
            None,
            None,
            None,
        )
        .is_err()
    );
    let no_methane = ["CO2", "ethane"];
    assert!(
        reservoir_h2s_estimator(
            &no_methane,
            "srk",
            kelvins(373.15),
            pascals(30.0e6),
            &[0.9, 0.1],
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_h2s_estimator(
            NAMES,
            "srk",
            kelvins(373.15),
            pascals(30.0e6),
            &feed(0.01),
            Some(0.0),
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_h2s_equilibration_temperature(
            NAMES,
            "srk",
            kelvins(413.15),
            pascals(50.0e6),
            &feed(0.03),
            0.0,
            None,
            None,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_h2s_equilibration_temperature(
            NAMES,
            "srk",
            kelvins(413.15),
            pascals(50.0e6),
            &feed(0.03),
            1.0,
            None,
            None,
            None,
            Some(450.0),
            Some(350.0),
        )
        .is_err()
    );
}
