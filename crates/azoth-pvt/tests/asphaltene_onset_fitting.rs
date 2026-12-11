//! Spec-driven tests for the `pvt.asphaltene_onset_fitting` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kilograms_per_mole, pascals};
use azoth_pvt::{AsphalteneOnsetPoint, asphaltene_onset_fitting, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "pvt.asphaltene_onset_fitting";

fn names(case: &TestCase) -> Vec<String> {
    case.list("components")
        .expect("components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn points(case: &TestCase) -> Vec<AsphalteneOnsetPoint> {
    case.record("onset_points")
        .expect("onset_points")
        .iter()
        .map(|row| AsphalteneOnsetPoint {
            temperature: common::record_number(row, "temperature").expect("temperature"),
            pressure: common::record_number(row, "pressure").expect("pressure"),
            std_dev: common::record_number(row, "std_dev"),
        })
        .collect()
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = asphaltene_onset_fitting(
            &names(case),
            case.vector("z").expect("z"),
            common::input_str(case, "eos"),
            common::input_str(case, "parameter_type"),
            &points(case),
            case.input("base_methane_kij"),
            case.input("initial_methane_kij"),
            case.input("initial_asphaltene_molar_mass")
                .map(kilograms_per_mole),
            case.input("start_pressure").map(pascals),
            case.input("min_pressure").map(pascals),
            case.input("pressure_step").map(pascals),
            case.input("pressure_tolerance").map(pascals),
            case.string("asphaltene_component"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        assert!(result.solved, "{context}: the case's fit runs");
        assert!(result.converged, "{context}: the case's fit converges");
        assert_eq!(
            result.convergence_reason,
            case.expected_string("convergence_reason")
                .expect("the case states a reason"),
            "{context}: the optimizer's reason"
        );
        if let Some(want) = case.expected_value("fitted_methane_kij") {
            common::assert_close(
                result
                    .fitted_methane_kij
                    .expect("the case states a fitted parameter"),
                want,
                case.tolerance,
                &format!("{context} (fitted_methane_kij)"),
            );
        }
        if let Some(want) = case.expected_value("iterations") {
            common::assert_close(
                result.iterations.expect("the case states iterations"),
                want,
                case.tolerance,
                &format!("{context} (iterations)"),
            );
        }
        if let Some(want) = case.expected_value("chi_square") {
            common::assert_close(
                result.chi_square.expect("the case states a chi-square"),
                want,
                case.tolerance,
                &format!("{context} (chi_square)"),
            );
        }

        let expected = case
            .expected_records
            .iter()
            .find(|(name, _)| *name == "predictions")
            .map_or(&[][..], |(_, rows)| *rows);
        assert_eq!(
            result.predictions.len(),
            expected.len(),
            "{context}: the prediction row count"
        );
        for (row, declared) in result.predictions.iter().zip(expected) {
            for (field, actual) in [
                ("temperature", row.temperature),
                ("measured", row.measured),
                ("calculated", row.calculated),
                ("relative_error", row.relative_error),
            ] {
                if let Some(want) = common::record_number(declared, field) {
                    common::assert_close(
                        actual,
                        want,
                        case.tolerance,
                        &format!("{context} ({field})"),
                    );
                }
            }
        }
    }
}

#[test]
fn no_points_is_not_solved() {
    let result = asphaltene_onset_fitting(
        &[
            "methane".to_string(),
            "n-heptane".to_string(),
            "asphaltene".to_string(),
        ],
        &[0.30, 0.65, 0.05],
        "srk",
        "binary_interaction",
        &[],
        None,
        Some(-0.02),
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .expect("an empty fit answers");
    assert!(!result.solved);
    assert!(result.fitted_methane_kij.is_none());
    assert!(result.predictions.is_empty());
}

#[test]
fn the_refusals() {
    let fluid = vec!["methane".to_string(), "asphaltene".to_string()];
    let errors = [
        asphaltene_onset_fitting(
            &fluid,
            &[1.0],
            "srk",
            "binary_interaction",
            &[],
            None,
            Some(-0.02),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("composition of the wrong length"),
        asphaltene_onset_fitting(
            &fluid,
            &[0.98, 0.02],
            "srk",
            "association_parameters",
            &[],
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a mode the id does not carry"),
        asphaltene_onset_fitting(
            &fluid,
            &[0.98, 0.02],
            "srk",
            "binary_interaction",
            &[AsphalteneOnsetPoint {
                temperature: 0.0,
                pressure: 1.0e6,
                std_dev: None,
            }],
            None,
            Some(-0.02),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a non-positive measured temperature"),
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
