//! Spec-driven tests for the `eos.asphaltene_multi_method_benchmark` model.

use azoth_core::spec::{FieldValue, RecordField, TestCase};
use azoth_core::units::{kelvins, kilograms_per_cubic_meter, pascals};
use azoth_eos::{asphaltene_multi_method_benchmark, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.asphaltene_multi_method_benchmark";

fn names(case: &TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn record_flag(row: &[RecordField], name: &str) -> Option<bool> {
    row.iter()
        .find(|field| field.name == name)
        .and_then(|field| match field.value {
            FieldValue::Flag(value) => Some(value),
            FieldValue::Name(_) | FieldValue::Number(_) => None,
        })
}

fn expected_records<'a>(case: &'a TestCase, name: &str) -> &'a [&'a [RecordField]] {
    case.expected_records
        .iter()
        .find(|(key, _)| *key == name)
        .map_or(&[][..], |(_, rows)| *rows)
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = asphaltene_multi_method_benchmark(
            &names(case),
            case.vector("z").expect("z"),
            common::input_str(case, "eos"),
            kelvins(common::input(case, "reservoir_temperature")),
            pascals(common::input(case, "reservoir_pressure")),
            pascals(common::input(case, "pressure")),
            case.input("in_situ_density").map(kilograms_per_cubic_meter),
            case.input("sara_saturates"),
            case.input("sara_aromatics"),
            case.input("sara_resins"),
            case.input("sara_asphaltenes"),
            case.input("measured_onset_pressure").map(pascals),
            case.input("measured_ri"),
            case.input("measured_ri_onset"),
            case.input("api_gravity"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("stable_count", Some(result.stable_count)),
            ("moderate_count", Some(result.moderate_count)),
            ("high_risk_count", Some(result.high_risk_count)),
            ("methods_with_onset", result.methods_with_onset),
            ("aad", result.aad),
            ("aard", result.aard),
            ("rmsd", result.rmsd),
            ("max_error", result.max_error),
            ("best_method_error", result.best_method_error),
            ("worst_method_error", result.worst_method_error),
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
            ("consensus", result.consensus.map(|value| value.as_str())),
            (
                "best_method",
                result.best_method.map(|value| value.as_str()),
            ),
            (
                "worst_method",
                result.worst_method.map(|value| value.as_str()),
            ),
        ] {
            assert_eq!(actual, case.expected_string(field), "{context}: {field}");
        }

        let declared = expected_records(case, "methods");
        if !declared.is_empty() {
            assert_eq!(
                result.methods.len(),
                declared.len(),
                "{context}: the arm count"
            );
            for (row, expected) in result.methods.iter().zip(declared) {
                assert_eq!(
                    common::record_name(expected, "method"),
                    Some(row.method.as_str()),
                    "{context}: the arm"
                );
                assert_eq!(
                    common::record_name(expected, "risk"),
                    Some(row.risk.as_str()),
                    "{context}: the risk"
                );
                if let Some(want) = common::record_number(expected, "onset_pressure") {
                    common::assert_close(
                        row.onset_pressure.expect("the case states an onset"),
                        want,
                        case.tolerance,
                        &format!("{context} (onset)"),
                    );
                }
                if let Some(want) = common::record_number(expected, "bubble_point_pressure") {
                    common::assert_close(
                        row.bubble_point_pressure
                            .expect("the case states a bubble point"),
                        want,
                        case.tolerance,
                        &format!("{context} (bubble point)"),
                    );
                }
                if let Some(want) = common::record_number(expected, "absolute_error") {
                    common::assert_close(
                        row.absolute_error.expect("the case states an error"),
                        want,
                        case.tolerance,
                        &format!("{context} (absolute error)"),
                    );
                }
                if let Some(want) = common::record_number(expected, "relative_error") {
                    common::assert_close(
                        row.relative_error
                            .expect("the case states a relative error"),
                        want,
                        case.tolerance,
                        &format!("{context} (relative error)"),
                    );
                }
            }
        }

        let declared = expected_records(case, "agreement");
        if !declared.is_empty() {
            assert_eq!(
                result.agreement.len(),
                declared.len(),
                "{context}: the matrix size"
            );
            for (row, expected) in result.agreement.iter().zip(declared) {
                assert_eq!(
                    common::record_name(expected, "method_a"),
                    Some(row.method_a.as_str()),
                    "{context}: the first arm"
                );
                assert_eq!(
                    common::record_name(expected, "method_b"),
                    Some(row.method_b.as_str()),
                    "{context}: the second arm"
                );
                assert_eq!(
                    record_flag(expected, "agrees"),
                    Some(row.agrees),
                    "{context}: the agreement"
                );
            }
        }

        let declared = expected_records(case, "literature_cases");
        if !declared.is_empty() {
            assert_eq!(
                result.literature_cases.len(),
                declared.len(),
                "{context}: the literature count"
            );
            for (row, expected) in result.literature_cases.iter().zip(declared) {
                for (field, actual) in [
                    ("label", Some(row.label.as_str())),
                    ("reference", Some(row.reference.as_str())),
                    ("oil_description", Some(row.oil_description.as_str())),
                    ("field_observation", Some(row.field_observation.as_str())),
                ] {
                    assert_eq!(
                        actual,
                        common::record_name(expected, field),
                        "{context}: {field}"
                    );
                }
                for (field, actual) in [
                    ("reservoir_pressure", row.reservoir_pressure),
                    ("reservoir_temperature", row.reservoir_temperature),
                    ("bubble_point", row.bubble_point),
                    ("measured_onset", row.measured_onset),
                    ("in_situ_density", row.in_situ_density),
                    ("sara_saturates", row.sara_saturates),
                    ("sara_aromatics", row.sara_aromatics),
                    ("sara_resins", row.sara_resins),
                    ("sara_asphaltenes", row.sara_asphaltenes),
                    ("api_gravity", row.api_gravity),
                ] {
                    if let Some(want) = common::record_number(expected, field) {
                        common::assert_close(
                            actual,
                            want,
                            case.tolerance,
                            &format!("{context} (literature {field})"),
                        );
                    }
                }
            }
        }

        assert_eq!(
            result.curves.len(),
            30,
            "{context}: the Flory-Huggins curve has 30 points"
        );
        common::assert_close(
            result.curves[0].pressure,
            common::input(case, "reservoir_pressure"),
            case.tolerance,
            &format!("{context}: the curve starts at the reservoir pressure"),
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    let fluid = vec!["methane".to_string(), "n-heptane".to_string()];
    let z = [0.5, 0.5];
    let errors = [
        asphaltene_multi_method_benchmark(
            &fluid,
            &[1.0],
            "srk",
            kelvins(373.15),
            pascals(3.5e7),
            pascals(3.0e7),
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
        asphaltene_multi_method_benchmark(
            &fluid,
            &z,
            "srk",
            kelvins(373.15),
            pascals(3.5e7),
            pascals(3.0e7),
            None,
            Some(0.45),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a partial SARA group"),
        asphaltene_multi_method_benchmark(
            &fluid,
            &z,
            "rk",
            kelvins(373.15),
            pascals(3.5e7),
            pascals(3.0e7),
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
        .expect_err("a cubic the benchmark does not run"),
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
