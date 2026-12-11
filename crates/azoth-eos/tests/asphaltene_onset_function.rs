//! Spec-driven tests for the `eos.asphaltene_onset_function` model.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{asphaltene_onset_function, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.asphaltene_onset_function";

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
        let result = asphaltene_onset_function(
            &names(case),
            case.vector("z").expect("z"),
            kelvins(common::input(case, "temperature")),
            common::input_str(case, "eos"),
            common::input_str(case, "parameter_type"),
            case.input("base_methane_kij"),
            case.input("methane_kij"),
            case.input("asphaltene_molar_mass")
                .map(azoth_core::units::kilograms_per_mole),
            case.input("start_pressure").map(pascals),
            case.input("min_pressure").map(pascals),
            case.input("pressure_step").map(pascals),
            case.input("pressure_tolerance").map(pascals),
            case.string("asphaltene_component"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.onset_pressure,
            common::expected(case, "onset_pressure"),
            case.tolerance,
            &format!("{context} (onset_pressure)"),
        );
        assert_eq!(
            result.kind.as_str(),
            case.expected_string("kind")
                .expect("the case states a kind"),
            "{context}: the fallback kind"
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    let fluid = vec!["methane".to_string(), "asphaltene".to_string()];
    let z = [0.98, 0.02];
    let errors = [
        asphaltene_onset_function(
            &fluid,
            &[1.0],
            kelvins(363.15),
            "srk",
            "binary_interaction",
            None,
            Some(-0.05),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("composition of the wrong length"),
        asphaltene_onset_function(
            &fluid,
            &z,
            kelvins(363.15),
            "srk",
            "binary_interaction",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("binary mode without its parameter"),
        asphaltene_onset_function(
            &fluid,
            &z,
            kelvins(363.15),
            "srk",
            "molar_mass",
            None,
            Some(-0.05),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("molar-mass mode reading an interaction"),
        asphaltene_onset_function(
            &fluid,
            &z,
            kelvins(363.15),
            "srk",
            "association_parameters",
            None,
            Some(3000.0),
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .expect_err("a mode the id does not carry"),
        asphaltene_onset_function(
            &fluid,
            &z,
            kelvins(363.15),
            "rk",
            "binary_interaction",
            None,
            Some(-0.05),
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
