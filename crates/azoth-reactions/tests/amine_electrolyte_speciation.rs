//! Spec-driven tests for `reactions.amine_electrolyte_speciation`.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_reactions::amine_electrolyte_speciation::{
    AmineElectrolyteSpeciationResult, amine_electrolyte_speciation,
};
use azoth_reactions::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "reactions.amine_electrolyte_speciation";

fn call(case: &TestCase) -> AmineElectrolyteSpeciationResult {
    let components: Vec<String> = case
        .list("components")
        .expect("the case declares components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let moles = case.vector("moles").expect("the case declares moles");
    amine_electrolyte_speciation(
        &components,
        moles,
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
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
        compare_vector(
            &result.amounts,
            case.expected_vector("amounts").expect("amounts"),
            case.tolerance,
            &format!("{context} amounts"),
        );
        compare_vector(
            &result.mole_fractions,
            case.expected_vector("mole_fractions")
                .expect("mole_fractions"),
            case.tolerance,
            &format!("{context} mole_fractions"),
        );
        common::assert_close(
            result.ph,
            common::expected(case, "ph"),
            case.tolerance,
            &format!("{context} ph"),
        );
        assert!(result.net_charge_moles.abs() <= 1.0e-8, "{context}: charge");
        assert!(
            result.max_element_residual <= 1.0e-8,
            "{context}: element residual"
        );
        assert!(
            result.max_reaction_log_residual <= 2.0e-6,
            "{context}: reaction residual"
        );
        assert_eq!(result.activity_coefficients.len(), result.amounts.len());
        common::assert_consistent(&result, &context);
    }
}

#[test]
fn the_initial_unloaded_slate_reaches_the_captured_unloaded_aqueous_state() {
    let components: Vec<String> = [
        "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--", "CO2",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect();
    let initial = [
        0.86867140513942040,
        0.13132859486057957,
        1.0e-20,
        1.0e-20,
        1.0e-20,
        1.0e-20,
        1.0e-20,
        1.0e-10,
    ];
    let result =
        amine_electrolyte_speciation(&components, &initial, kelvins(313.15), pascals(101325.0))
            .expect("the unloaded slate converges");

    // From the capture's `flash_mdea_50wt_l0.0_313K_1bar.after_tpflash.phase.0`.
    common::assert_close(result.ph, 10.953449103546841, 1.0e-05, "pH");
    common::assert_close(result.amounts[0], 0.86866981460913320, 1.0e-10, "water");
    common::assert_close(result.amounts[1], 0.13132840245969982, 1.0e-10, "MDEA");
    assert!(result.max_reaction_log_residual <= 2.0e-6);
    assert!(result.net_charge_moles.abs() <= 1.0e-8);
    assert!(result.iterations >= 2);
}

#[test]
fn a_foreign_slate_is_refused() {
    let components: Vec<String> = [
        "CO2", "water", "MEA", "MEA+", "H3O+", "OH-", "HCO3-", "CO3--",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect();
    let error = amine_electrolyte_speciation(
        &components,
        &[1.0e-12; 8],
        kelvins(313.15),
        pascals(101325.0),
    )
    .expect_err("MEA is not the supported MDEA slate");
    assert!(
        error.to_string().contains("closed MDEA/CO2/water"),
        "{error}"
    );
}

#[test]
fn a_non_positive_amount_is_refused() {
    let components: Vec<String> = [
        "CO2", "water", "MDEA", "MDEA+", "H3O+", "OH-", "HCO3-", "CO3--",
    ]
    .iter()
    .map(|name| (*name).to_string())
    .collect();
    let mut moles = [1.0e-12; 8];
    moles[0] = 0.0;
    let error =
        amine_electrolyte_speciation(&components, &moles, kelvins(313.15), pascals(101325.0))
            .expect_err("zero CO2 is not a positive starting amount");
    assert!(error.to_string().contains("amount 0"), "{error}");
}
