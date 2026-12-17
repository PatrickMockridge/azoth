//! Spec-driven tests for the `eos.pure_component_heat_of_vaporization` model.

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::model_gen;
use azoth_eos::pure_component_heat_of_vaporization;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.pure_component_heat_of_vaporization";

fn names(case: &azoth_core::spec::TestCase) -> Vec<String> {
    case.list("components")
        .expect("the case declares components")
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model is in its own table");
    assert!(!spec.cases.is_empty());

    for case in spec.cases {
        let result =
            pure_component_heat_of_vaporization(&names(case), kelvins(common::input(case, "T")))
                .unwrap_or_else(|error| panic!("case `{}` should compute: {error}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        if let Some(want) = case.expected_value("hov") {
            common::assert_close(result.hov.value, want, case.tolerance, context);
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_second_component_and_bad_states_are_refused() {
    let error = pure_component_heat_of_vaporization(
        &["nC16".to_string(), "nC16".to_string()],
        kelvins(300.0),
    )
    .expect_err("one component only");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = pure_component_heat_of_vaporization(&["methane".to_string()], kelvins(300.0))
        .expect_err("above Tc");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
