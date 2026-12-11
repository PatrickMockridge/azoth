//! Spec-driven tests for the `eos.asphaltene_stability` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, kilograms_per_cubic_meter, pascals};
use azoth_eos::{asphaltene_stability, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.asphaltene_stability";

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
        let result = asphaltene_stability(
            &names(case),
            case.vector("z").expect("z"),
            kelvins(common::input(case, "temperature")),
            pascals(common::input(case, "pressure")),
            common::input_str(case, "eos"),
            case.input("sara_saturates"),
            case.input("sara_aromatics"),
            case.input("sara_resins"),
            case.input("sara_asphaltenes"),
            case.input("reservoir_pressure").map(pascals),
            case.input("saturation_pressure").map(pascals),
            case.input("in_situ_density").map(kilograms_per_cubic_meter),
            case.input("envelope_min_temperature").map(kelvins),
            case.input("envelope_max_temperature").map(kelvins),
            case.input("envelope_points"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("cii", result.cii),
            ("resin_ratio", result.resin_ratio),
            ("de_boer_index", result.de_boer_index),
            ("onset_pressure", result.onset_pressure),
            ("lower_onset_pressure", result.lower_onset_pressure),
            ("onset_temperature", result.onset_temperature),
            ("bubble_point_pressure", result.bubble_point_pressure),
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
        assert_eq!(
            result.sara_risk.as_str(),
            case.expected_string("sara_risk")
                .expect("the case states the SARA risk"),
            "{context}: the SARA risk"
        );
        if let Some(want) = case.expected_string("de_boer_risk") {
            assert_eq!(
                result
                    .de_boer_risk
                    .expect("the case states a De Boer risk")
                    .as_str(),
                want,
                "{context}: the De Boer risk"
            );
        }

        let expected = case
            .expected_records
            .iter()
            .find(|(name, _)| *name == "envelope")
            .map_or(&[][..], |(_, rows)| *rows);
        if !expected.is_empty() {
            assert_eq!(
                result.envelope.len(),
                expected.len(),
                "{context}: the envelope row count"
            );
            for (row, declared) in result.envelope.iter().zip(expected) {
                common::assert_close(
                    row.temperature,
                    common::record_number(declared, "temperature")
                        .expect("the case states a temperature"),
                    case.tolerance,
                    &format!("{context} (envelope temperature)"),
                );
                if let Some(want) = common::record_number(declared, "upper_onset") {
                    common::assert_close(
                        row.upper_onset.expect("the case states an upper onset"),
                        want,
                        case.tolerance,
                        &format!("{context} (envelope upper onset)"),
                    );
                }
                if let Some(want) = common::record_number(declared, "bubble_point") {
                    common::assert_close(
                        row.bubble_point.expect("the case states a bubble point"),
                        want,
                        case.tolerance,
                        &format!("{context} (envelope bubble point)"),
                    );
                }
            }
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
        asphaltene_stability(
            &fluid,
            &[1.0],
            kelvins(450.0),
            pascals(5.0e7),
            "srk",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("composition of the wrong length"),
        asphaltene_stability(
            &fluid,
            &z,
            kelvins(450.0),
            pascals(5.0e7),
            "srk",
            Some(0.5),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a partial SARA group"),
        asphaltene_stability(
            &fluid,
            &z,
            kelvins(450.0),
            pascals(5.0e7),
            "srk",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            Some(kelvins(449.0)),
            Some(kelvins(451.0)),
            None,
        )
        .expect_err("a partial envelope group"),
        asphaltene_stability(
            &fluid,
            &z,
            kelvins(450.0),
            pascals(5.0e7),
            "rk",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a cubic the analyzer does not run"),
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
