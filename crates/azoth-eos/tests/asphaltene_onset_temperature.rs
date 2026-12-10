//! Spec-driven tests for the `eos.asphaltene_onset_temperature` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvin_intervals, kelvins, pascals};
use azoth_eos::{asphaltene_onset_temperature, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.asphaltene_onset_temperature";

fn names(case: &TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = asphaltene_onset_temperature(
            &names(case),
            case.vector("z").expect("z"),
            pascals(common::input(case, "pressure")),
            kelvins(common::input(case, "start_temperature")),
            common::input_str(case, "eos"),
            case.input("min_temperature").map(kelvins),
            case.input("max_temperature").map(kelvins),
            case.input("temperature_step").map(kelvin_intervals),
            case.input("temperature_tolerance").map(kelvin_intervals),
            case.flag("search_decreasing"),
            case.string("asphaltene_component"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        if let Some(want) = case.expected_value("onset_temperature") {
            common::assert_close(
                result
                    .onset_temperature
                    .expect("the case states a temperature"),
                want,
                case.tolerance,
                &format!("{context} (onset_temperature)"),
            );
        }
        assert_eq!(
            result.onset_found,
            result.onset_temperature.is_some(),
            "{context}: the flag and the temperature disagree"
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_scan_with_no_transition_reports_no_onset() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    let case = spec
        .cases
        .iter()
        .find(|case| case.id == "a_precipitated_start_walking_down_finds_nothing")
        .expect("the no-transition case");
    let result = asphaltene_onset_temperature(
        &names(case),
        case.vector("z").expect("z"),
        pascals(common::input(case, "pressure")),
        kelvins(common::input(case, "start_temperature")),
        common::input_str(case, "eos"),
        case.input("min_temperature").map(kelvins),
        case.input("max_temperature").map(kelvins),
        case.input("temperature_step").map(kelvin_intervals),
        case.input("temperature_tolerance").map(kelvin_intervals),
        case.flag("search_decreasing"),
        None,
    )
    .expect("the scan should answer");
    assert!(!result.onset_found);
    assert!(result.onset_temperature.is_none());
}

#[test]
fn the_refusals() {
    let fluid = vec!["methane".to_string(), "asphaltene".to_string()];
    let z = [0.98, 0.02];
    let errors = [
        asphaltene_onset_temperature(
            &fluid,
            &[1.0],
            pascals(6.0e6),
            kelvins(333.15),
            "srk",
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("composition of the wrong length"),
        asphaltene_onset_temperature(
            &["methane".to_string()],
            &[1.0],
            pascals(6.0e6),
            kelvins(333.15),
            "srk",
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("no asphaltene"),
        asphaltene_onset_temperature(
            &fluid,
            &[0.98, 0.0],
            pascals(6.0e6),
            kelvins(333.15),
            "srk",
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("no asphaltene inventory"),
        asphaltene_onset_temperature(
            &fluid,
            &z,
            pascals(6.0e6),
            kelvins(600.0),
            "srk",
            Some(kelvins(273.15)),
            Some(kelvins(543.15)),
            None,
            None,
            None,
            None,
        )
        .expect_err("start outside the range"),
        asphaltene_onset_temperature(
            &fluid,
            &z,
            pascals(6.0e6),
            kelvins(333.15),
            "rk",
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a cubic the model does not run"),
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
