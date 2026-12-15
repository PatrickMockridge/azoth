//! Spec-driven tests for `reactions.amine_electrolyte_bubble_pressure`.

use azoth_core::spec::TestCase;
use azoth_core::units::kelvins;
use azoth_reactions::amine_electrolyte_bubble_pressure::{
    AmineElectrolyteBubblePressureResult, amine_electrolyte_bubble_pressure,
};
use azoth_reactions::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "reactions.amine_electrolyte_bubble_pressure";

fn call(case: &TestCase) -> AmineElectrolyteBubblePressureResult {
    let chemistry = case
        .string("chemistry")
        .expect("the case declares chemistry");
    let components: Vec<String> = case
        .list("components")
        .expect("the case declares components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let moles = case.vector("moles").expect("the case declares moles");
    amine_electrolyte_bubble_pressure(
        chemistry,
        &components,
        moles,
        kelvins(common::input(case, "T")),
    )
    .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

fn compare_vector(result: &[f64], expected: &[f64], tolerance: f64, context: &str) {
    assert_eq!(result.len(), expected.len(), "{context}: length");
    for (index, want) in expected.iter().enumerate() {
        common::assert_close(
            result[index],
            *want,
            tolerance,
            &format!("{context}[{index}]"),
        );
    }
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.bubble_pressure.value,
            common::expected(case, "bubble_pressure"),
            case.tolerance,
            &format!("{context} bubble_pressure"),
        );
        compare_vector(
            &result.incipient_vapour_composition,
            case.expected_vector("incipient_vapour_composition")
                .expect("incipient_vapour_composition"),
            case.tolerance,
            &format!("{context} incipient_vapour_composition"),
        );
        compare_vector(
            &result.equilibrated_liquid_composition,
            case.expected_vector("equilibrated_liquid_composition")
                .expect("equilibrated_liquid_composition"),
            case.tolerance,
            &format!("{context} equilibrated_liquid_composition"),
        );
        assert!(
            result.saturation_residual.abs() <= 1.0e-9,
            "{context}: saturation residual {}",
            result.saturation_residual
        );
        assert!(
            result.max_reaction_log_residual <= 2.0e-6,
            "{context}: reaction residual {}",
            result.max_reaction_log_residual
        );
        assert!(
            result.max_element_residual <= 1.0e-8,
            "{context}: element residual {}",
            result.max_element_residual
        );
        assert!(
            result.max_charge_moles <= 1.0e-10,
            "{context}: charge {}",
            result.max_charge_moles
        );
    }
}

#[test]
fn a_second_liquid_state_is_refused() {
    let components: Vec<String> = [
        "CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect();
    let moles = [
        0.05253143794423183,
        0.8686714051394204,
        0.13132859486057957,
        1e-20,
        1e-20,
        1e-20,
        1e-20,
        1e-20,
    ];
    let error =
        amine_electrolyte_bubble_pressure("mdea_co2_water", &components, &moles, kelvins(353.15))
            .expect_err("the 353.15 K l0.4 liquid is unstable to a water-rich second liquid");
    let message = error.to_string();
    assert!(
        message.contains("tangent-plane trial is unstable"),
        "unexpected refusal: {message}"
    );
}

#[test]
fn a_foreign_chemistry_is_refused() {
    let components: Vec<String> = [
        "CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect();
    let moles = [0.01, 0.9, 0.1, 1e-20, 1e-20, 1e-20, 1e-20, 1e-20];
    assert!(
        amine_electrolyte_bubble_pressure(
            "mdea_co2_h2s_water",
            &components,
            &moles,
            kelvins(313.15)
        )
        .is_err()
    );
}
