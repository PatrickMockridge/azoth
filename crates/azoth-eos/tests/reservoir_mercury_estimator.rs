//! The reservoir mercury estimator and its saturation-temperature inversion against the
//! NeqSim capture, plus the cross-check against `eos.mercury_phase_equilibrium`.
//!
//! Values are `validation/neqsim/captures/reservoir_mercury_estimator_probe.tsv`, recorded
//! from NeqSim at 588eeac.

#![allow(clippy::excessive_precision)] // the literals are the capture's digits, kept verbatim

use azoth_core::units::{kelvins, pascals};
use azoth_eos::mercury_phase_equilibrium::mercury_phase_equilibrium;
use azoth_eos::reservoir_mercury_estimator::reservoir_mercury_estimator;
use azoth_eos::reservoir_mercury_saturation_temperature::reservoir_mercury_saturation_temperature;

const NAMES: &[&str] = &[
    "nitrogen", "CO2", "methane", "ethane", "propane", "n-butane", "n-hexane",
];
const Z: &[f64] = &[0.005, 0.02, 0.78, 0.08, 0.04, 0.025, 0.05];

fn close(actual: f64, expected: f64, relative: f64) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs().max(f64::MIN_POSITIVE),
        "{actual} is not within {relative} of {expected}"
    );
}

#[test]
fn the_warm_reservoir_matches_the_capture() {
    let result = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(383.15),
        pascals(35.0e6),
        Z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.sulfide_limit, 5.4081001784264430e-06, 1.0e-10);
    close(result.liquid_limit, 1.0809889461828960e-05, 1.0e-10);
    close(result.limit, 5.4081001784264430e-06, 1.0e-10);
    assert_eq!(result.controlling_phase, "cinnabar");
    assert!(!result.has_measured);
    assert!(result.measured.is_none());
    assert!(result.sulfide_saturation_index.is_none());
    assert!(result.liquid_saturation_index.is_none());
    assert!(result.apparent_hgs_activity.is_none());
    close(
        result.sulfide_mercury_fugacity.value,
        0.00036839544173641540 * 1.0e5,
        1.0e-10,
    );
    close(
        result.liquid_mercury_fugacity.value,
        0.00073636099037111530 * 1.0e5,
        1.0e-10,
    );
    close(
        result.mercury_fugacity_coefficient,
        0.19462627729419066,
        1.0e-10,
    );
    close(
        result.sulfide_limit_log10_uncertainty,
        0.49802867140767965,
        1.0e-10,
    );
    close(
        result.h2s_fugacity.value,
        0.00032519923754823095 * 1.0e5,
        1.0e-10,
    );
    close(result.h2s_ppm, 1.8888190213467535, 1.0e-10);
    close(result.sulfide_limit_ug_sm3, 45879.424140835410, 1.0e-10);
    close(result.sulfide_limit_ppb, 5408.1001784264440, 1.0e-10);
}

#[test]
fn the_hot_reservoir_is_liquid_controlled() {
    let result = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(443.15),
        pascals(80.0e6),
        Z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.sulfide_limit, 0.00013456821033714422, 1.0e-10);
    close(result.liquid_limit, 7.9802310304303700e-05, 1.0e-10);
    close(result.limit, 7.9802310304303700e-05, 1.0e-10);
    assert_eq!(result.controlling_phase, "liquid_mercury");
    assert!(result.warnings.iter().any(|warning| {
        warning
            .message
            .contains("not stable relative to liquid mercury")
    }));
}

#[test]
fn the_hgs_activity_scales_the_sulfide_limit_exactly() {
    let pure = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(363.15),
        pascals(28.0e6),
        Z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(pure.sulfide_limit, 1.3352905007003476e-06, 1.0e-10);
    let trace = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(363.15),
        pascals(28.0e6),
        Z,
        None,
        None,
        Some(0.003),
        None,
        None,
    )
    .expect("the state converges");
    close(trace.sulfide_limit, 4.0058715021010410e-09, 1.0e-10);
    close(trace.sulfide_limit, 0.003 * pure.sulfide_limit, 1.0e-12);
}

#[test]
fn metacinnabar_holds_less_than_cinnabar() {
    let meta = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        Some("metacinnabar"),
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(meta.sulfide_limit, 2.0448283097394713e-05, 1.0e-10);
    assert_eq!(meta.controlling_phase, "liquid_mercury");
    let cinnabar = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    let ratio = meta.sulfide_limit / cinnabar.sulfide_limit;
    assert!(
        (1.3..3.5).contains(&ratio),
        "metacinnabar over cinnabar: {ratio}"
    );
}

#[test]
fn the_fluid_h2s_basis_matches_the_capture() {
    let mut z: Vec<f64> = Z.iter().map(|value| value / (1.0 + 1.0e-6)).collect();
    z.push(1.0e-6 / (1.0 + 1.0e-6));
    let mut names = NAMES.to_vec();
    names.push("H2S");
    let result = reservoir_mercury_estimator(
        &names,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        &z,
        None,
        Some("fluid"),
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.sulfide_limit, 2.8145529345649120e-05, 1.0e-10);
    close(result.h2s_ppm, 0.99999900000100010, 1.0e-10);
    close(result.liquid_limit, 1.5963374983805423e-05, 1.0e-10);
    assert_eq!(result.controlling_phase, "liquid_mercury");
}

#[test]
fn a_measured_content_reports_its_indices() {
    let one_ug_sm3 = 1.1787637442495520e-10;
    let mercury = 10.0 * one_ug_sm3;
    let total = 1.0 + mercury;
    let mut z: Vec<f64> = Z.iter().map(|value| value / total).collect();
    z.push(mercury / total);
    let mut names = NAMES.to_vec();
    names.push("mercury");
    let result = reservoir_mercury_estimator(
        &names,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        &z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    assert!(result.has_measured);
    close(
        result.measured.expect("a measured content"),
        1.1787637428600680e-09,
        1.0e-8,
    );
    close(
        result.sulfide_saturation_index.expect("a sulfide index"),
        -3.9358233429382710,
        1.0e-8,
    );
    close(
        result.liquid_saturation_index.expect("a liquid index"),
        -4.1316974864511860,
        1.0e-8,
    );
    close(
        result.apparent_hgs_activity.expect("an apparent activity"),
        0.00011592488054851805,
        1.0e-8,
    );
}

#[test]
fn the_documentation_example_matches_the_capture() {
    let mut names = NAMES.to_vec();
    names.push("mercury");
    let z = [
        0.0049999999994106480,
        0.019999999997642590,
        0.77999999990806100,
        0.079999999990570360,
        0.039999999995285180,
        0.024999999997053237,
        0.049999999994106474,
        1.1787049823480440e-10,
    ];
    let result = reservoir_mercury_estimator(
        &names,
        "umr_pru_mc",
        kelvins(383.15),
        pascals(35.0e6),
        &z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    close(result.sulfide_limit, 4.4362203694926535e-06, 1.0e-10);
    close(result.liquid_limit, 6.8598210621215400e-06, 1.0e-10);
    close(result.h2s_ppm, 1.8909075097442110, 1.0e-10);
    close(
        result.sulfide_saturation_index.expect("a measured content"),
        -4.5756079923312740,
        1.0e-8,
    );
    close(result.sulfide_limit_ug_sm3, 37634.516595324436, 1.0e-10);
    close(result.liquid_limit_ug_sm3, 58195.046255759890, 1.0e-10);
    assert_eq!(result.controlling_phase, "cinnabar");
}

#[test]
fn the_cool_reservoir_is_inside_the_class_s_band() {
    // NeqSim's TPflash stops on an iterate deviation rather than a fugacity residual, and
    // at this two-phase state its split is about 1e-4 from the equilibrium the port's
    // flash converges to (methane's ln K residual is 4e-5; equinor/neqsim#5826). The
    // capture is therefore held to the class's own test bands here rather than to its
    // last digits.
    let result = reservoir_mercury_estimator(
        NAMES,
        "srk",
        kelvins(323.15),
        pascals(15.0e6),
        Z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    assert!(
        result.sulfide_limit_ug_sm3 > 100.0 && result.sulfide_limit_ug_sm3 < 1000.0,
        "50 C sulfide limit: {}",
        result.sulfide_limit_ug_sm3
    );
    assert_eq!(result.controlling_phase, "cinnabar");
    assert!(!result.has_measured);
    assert!(result.h2s_ppm > 0.01 && result.h2s_ppm < 1.0);
    assert!(
        result.sulfide_limit_log10_uncertainty > 0.3
            && result.sulfide_limit_log10_uncertainty < 0.8
    );

    let one_ug_sm3 = 1.1787637442495520e-10;
    let total = 1.0 + one_ug_sm3;
    let mut z: Vec<f64> = Z.iter().map(|value| value / total).collect();
    z.push(one_ug_sm3 / total);
    let mut names = NAMES.to_vec();
    names.push("mercury");
    let measured = reservoir_mercury_estimator(
        &names,
        "srk",
        kelvins(323.15),
        pascals(15.0e6),
        &z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    assert!(measured.has_measured);
    close(
        measured.measured.expect("a measured content"),
        1.1787637441106035e-10,
        1.0e-6,
    );
    let index = measured.sulfide_saturation_index.expect("a sulfide index");
    assert!((-3.0..-2.0).contains(&index), "saturation index: {index}");
    assert!(
        measured.liquid_saturation_index.expect("a liquid index") < index,
        "liquid index below the sulfide index"
    );
    close(
        measured
            .apparent_hgs_activity
            .expect("an apparent activity"),
        measured.measured.expect("a measured content") / measured.sulfide_limit,
        1.0e-12,
    );
}

#[test]
fn the_liquid_limit_agrees_with_the_phase_equilibrium() {
    // 1e6 ug/Sm3 in a UMR-PRU-MC fluid at 100 C and 300 bara; the dissolved phase's
    // mercury and the dilute liquid limit are two answers to the same state.
    let mercury = 1.0e6 / (0.20059 * 1.0e9 * 42.29255785);
    let total = 1.0 + mercury;
    let mut z: Vec<f64> = Z.iter().map(|value| value / total).collect();
    z.push(mercury / total);
    let mut names = NAMES.to_vec();
    names.push("mercury");
    let estimate = reservoir_mercury_estimator(
        &names,
        "umr_pru_mc",
        kelvins(373.15),
        pascals(30.0e6),
        &z,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the state converges");
    let equilibrium = mercury_phase_equilibrium(
        &names,
        "umr_pru_mc",
        kelvins(373.15),
        pascals(30.0e6),
        &z,
        None,
    )
    .expect("the equilibrium runs");
    let gas = equilibrium
        .phase_kinds
        .iter()
        .position(|kind| kind == "gas")
        .expect("a gas phase");
    let dissolved = equilibrium.phase_mercury_ug_sm3[gas];
    let limit = estimate.liquid_limit_ug_sm3;
    close(limit, dissolved, 0.15);
    assert!(equilibrium.free_mercury_moles > 0.0);
}

#[test]
fn the_saturation_temperature_inverts_the_sulfide_limit() {
    let limit = 1.0168341233413823e-05;
    let at_limit = reservoir_mercury_saturation_temperature(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        limit,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the inversion runs");
    close(
        at_limit.temperature.expect("the limit inverts").value,
        393.14679565429685,
        1.0e-9,
    );
    let colder = reservoir_mercury_saturation_temperature(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        limit / 100.0,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("the inversion runs");
    close(
        colder.temperature.expect("the lower content inverts").value,
        330.80365600585935,
        1.0e-9,
    );
    let custom = reservoir_mercury_saturation_temperature(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        limit,
        None,
        None,
        None,
        None,
        None,
        Some(350.0),
        Some(450.0),
    )
    .expect("the inversion runs");
    close(
        custom.temperature.expect("custom bounds invert").value,
        393.14880371093750,
        1.0e-9,
    );
    let outside = reservoir_mercury_saturation_temperature(
        NAMES,
        "srk",
        kelvins(393.15),
        pascals(40.0e6),
        Z,
        0.5,
        None,
        None,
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
        reservoir_mercury_estimator(
            &no_co2,
            "srk",
            kelvins(373.15),
            pascals(30.0e6),
            &[0.9, 0.1],
            None,
            None,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_mercury_estimator(
            NAMES,
            "srk",
            kelvins(393.15),
            pascals(40.0e6),
            Z,
            None,
            Some("fluid"),
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_mercury_estimator(
            NAMES,
            "srk",
            kelvins(393.15),
            pascals(40.0e6),
            Z,
            None,
            None,
            Some(0.0),
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_mercury_saturation_temperature(
            NAMES,
            "srk",
            kelvins(393.15),
            pascals(40.0e6),
            Z,
            0.0,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .is_err()
    );
    assert!(
        reservoir_mercury_saturation_temperature(
            NAMES,
            "srk",
            kelvins(393.15),
            pascals(40.0e6),
            Z,
            1.0e-9,
            None,
            None,
            None,
            None,
            None,
            Some(450.0),
            Some(350.0),
        )
        .is_err()
    );
}
