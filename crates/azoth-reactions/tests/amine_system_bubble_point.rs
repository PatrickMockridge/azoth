//! Spec-driven tests for `reactions.amine_system_bubble_point`.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_reactions::amine_system_bubble_point::{
    AmineSystemBubblePointResult, amine_system_bubble_point,
};
use azoth_reactions::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "reactions.amine_system_bubble_point";

fn call(case: &TestCase) -> AmineSystemBubblePointResult {
    let amine_type = case
        .string("amine_type")
        .expect("the case declares amine_type");
    amine_system_bubble_point(
        amine_type,
        case.input("temperature").map(kelvins),
        case.input("pressure").map(pascals),
        case.input("amine_mass_fraction"),
        case.input("co2_loading"),
        case.input("h2s_loading"),
        case.input("piperazine_mass_fraction"),
    )
    .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = format!("{}::{}", spec.id, case.id);
        let pressure = result
            .bubble_pressure
            .unwrap_or_else(|| panic!("{context}: bubble_pressure should be present"));
        common::assert_close(
            pressure.value,
            common::expected(case, "bubble_pressure"),
            case.tolerance,
            &format!("{context} bubble_pressure"),
        );
        let co2 = result.co2_partial_pressure_rigorous.unwrap_or_else(|| {
            panic!("{context}: co2_partial_pressure_rigorous should be present")
        });
        common::assert_close(
            co2.value,
            common::expected(case, "co2_partial_pressure_rigorous"),
            case.tolerance,
            &format!("{context} co2_partial_pressure_rigorous"),
        );
    }
}

#[test]
fn the_failed_loading_is_an_absent_answer() {
    let result = amine_system_bubble_point(
        "mdea",
        Some(kelvins(313.15)),
        Some(pascals(101325.0)),
        Some(0.5),
        Some(0.4),
        None,
        None,
    )
    .expect("the captured failure is an absent answer");
    assert!(result.bubble_pressure.is_none());
    assert!(result.co2_partial_pressure_rigorous.is_none());
}

#[test]
fn unsupported_configurations_are_refused() {
    let error = amine_system_bubble_point("mea", None, None, Some(0.3), Some(0.4), None, None)
        .expect_err("MEA is refused");
    assert!(error.to_string().contains("amine_type=mea"), "{error}");
    let error =
        amine_system_bubble_point("mdea", None, None, Some(0.5), Some(0.2), Some(0.1), None)
            .expect_err("H2S loading is refused");
    assert!(error.to_string().contains("h2s_loading"), "{error}");
    let error =
        amine_system_bubble_point("mdea", None, None, Some(0.5), Some(0.2), None, Some(0.05))
            .expect_err("piperazine is refused");
    assert!(
        error.to_string().contains("piperazine_mass_fraction"),
        "{error}"
    );
}
