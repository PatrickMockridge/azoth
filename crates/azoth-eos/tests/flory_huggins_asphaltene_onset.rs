//! Spec-driven tests for the `eos.flory_huggins_asphaltene_onset` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{
    cubic_meters_per_mole, kelvins, kilograms_per_cubic_meter, kilograms_per_mole, pascals,
};
use azoth_eos::{flory_huggins_asphaltene_onset, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.flory_huggins_asphaltene_onset";

fn names(case: &TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn run(case: &TestCase) -> azoth_core::Result<azoth_eos::FloryHugginsAsphalteneOnsetResult> {
    flory_huggins_asphaltene_onset(
        &names(case),
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        case.vector("z").expect("z"),
        common::input_str(case, "eos"),
        cubic_meters_per_mole(common::input(case, "asphalt_molar_volume")),
        common::input(case, "asphaltene_solubility_parameter"),
        kilograms_per_mole(common::input(case, "asphaltene_molar_mass")),
        kilograms_per_cubic_meter(common::input(case, "asphaltene_density")),
        common::input(case, "asphaltene_mass_fraction"),
        common::input(case, "delta_rho_coefficient_a"),
        common::input(case, "delta_rho_coefficient_b"),
        kelvins(common::input(case, "reference_temperature")),
        common::input(case, "temperature_coefficient"),
        common::input_str(case, "solubility_parameter_method"),
        case.flag("live_oil_basis").expect("live_oil_basis"),
        common::input(case, "number_of_asphaltene_fractions"),
        common::input(case, "distribution_shape"),
        pascals(common::input(case, "start_pressure")),
        pascals(common::input(case, "min_pressure")),
        pascals(common::input(case, "pressure_step")),
        common::input(case, "onset_detection_threshold"),
        pascals(common::input(case, "pressure_tolerance")),
    )
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = run(case)
            .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            (
                "onset_pressure",
                result.onset_pressure.map(|value| value.value),
            ),
            (
                "lower_onset_pressure",
                result.lower_onset_pressure.map(|value| value.value),
            ),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual.expect("the case states an onset"),
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        assert_eq!(
            result.onset_found,
            result.onset_pressure.is_some(),
            "{context}: the flag and the onset disagree"
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_window_with_no_crossing_reports_no_onset() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    let case = spec
        .cases
        .iter()
        .find(|case| case.id == "a_stable_start_walking_down_finds_nothing")
        .expect("the no-crossing case");
    let result = run(case).expect("the scan should answer");
    assert!(!result.onset_found);
    assert!(result.onset_pressure.is_none());
    assert!(result.lower_onset_pressure.is_none());
}

#[test]
fn the_refusals() {
    let components = vec!["methane".to_string()];
    let error = |start: f64, min: f64, step: f64| {
        flory_huggins_asphaltene_onset(
            &components,
            kelvins(333.15),
            pascals(1.0e7),
            &[1.0],
            "srk",
            cubic_meters_per_mole(6.82e-4),
            21.0,
            kilograms_per_mole(0.75),
            kilograms_per_cubic_meter(1100.0),
            0.05,
            0.017347,
            2.904,
            kelvins(298.15),
            0.0,
            "density_correlation",
            true,
            1.0,
            2.5,
            pascals(start),
            pascals(min),
            pascals(step),
            0.001,
            pascals(100.0),
        )
    };
    let errors = [
        error(5.0e6, 1.0e7, 2.0e5).expect_err("start below the minimum"),
        error(1.0e7, 1.0e5, 0.0).expect_err("a zero step"),
        error(1.0e7, 1.0e5, -2.0e5).expect_err("a negative step"),
    ];
    for error in errors {
        assert!(
            matches!(
                error,
                azoth_core::AzothError::InvalidInput { .. }
                    | azoth_core::AzothError::OutOfRange { .. }
            ),
            "unexpected error {error:?}"
        );
    }
}
