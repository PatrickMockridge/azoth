//! Spec-driven tests for the `eos.asphaltene_method_comparison` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{asphaltene_method_comparison, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.asphaltene_method_comparison";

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
        let result = asphaltene_method_comparison(
            &names(case),
            case.vector("z").expect("z"),
            common::input_str(case, "eos"),
            kelvins(common::input(case, "reservoir_temperature")),
            pascals(common::input(case, "reservoir_pressure")),
            case.input("sara_saturates"),
            case.input("sara_aromatics"),
            case.input("sara_resins"),
            case.input("sara_asphaltenes"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("bubble_point_pressure", result.bubble_point_pressure),
            ("in_situ_density", result.in_situ_density),
            ("api_gravity", result.api_gravity),
            ("de_boer_index", result.de_boer_index),
            ("cii", result.cii),
            ("resin_ratio", result.resin_ratio),
            ("onset_pressure", result.onset_pressure),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual.unwrap_or_else(|| panic!("{context}: the case states {field}")),
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        for (field, actual) in [
            ("de_boer_risk", result.de_boer_risk.map(|risk| risk.as_str())),
            ("sara_risk", Some(result.sara_risk.as_str())),
            ("onset_status", Some(result.onset_status.as_str())),
            ("verdict", Some(result.verdict.as_str())),
            ("confidence", Some(result.confidence.as_str())),
        ] {
            assert_eq!(
                actual,
                case.expected_string(field),
                "{context}: {field}"
            );
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    let fluid = vec![
        "methane".to_string(),
        "n-heptane".to_string(),
        "asphaltene".to_string(),
    ];
    let z = [0.30, 0.65, 0.05];
    let errors = [
        asphaltene_method_comparison(
            &fluid,
            &[1.0],
            "srk",
            kelvins(373.15),
            pascals(4.0e7),
            None,
            None,
            None,
            None,
        )
        .expect_err("composition of the wrong length"),
        asphaltene_method_comparison(
            &fluid,
            &z,
            "srk",
            kelvins(373.15),
            pascals(4.0e7),
            Some(0.5),
            None,
            None,
            None,
        )
        .expect_err("a partial SARA group"),
        asphaltene_method_comparison(
            &fluid,
            &z,
            "rk",
            kelvins(373.15),
            pascals(4.0e7),
            None,
            None,
            None,
            None,
        )
        .expect_err("a cubic the comparison does not run"),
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
