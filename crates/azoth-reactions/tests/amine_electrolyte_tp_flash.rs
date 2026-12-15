//! Spec-driven tests for `reactions.amine_electrolyte_tp_flash`.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_reactions::amine_electrolyte_tp_flash::{
    AmineElectrolyteTpFlashResult, amine_electrolyte_tp_flash,
};
use azoth_reactions::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "reactions.amine_electrolyte_tp_flash";

fn call(case: &TestCase) -> AmineElectrolyteTpFlashResult {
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
    amine_electrolyte_tp_flash(
        chemistry,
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
        common::assert_close(
            f64::from(result.phase_count),
            common::expected(case, "phase_count"),
            1.0,
            &format!("{context} phase_count"),
        );
        let expected_types: Vec<&str> = if result.phase_count == 2 {
            vec!["gas", "aqueous"]
        } else {
            vec!["aqueous"]
        };
        assert_eq!(
            result
                .phase_type
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            expected_types,
            "{context} phase_type"
        );
        compare_vector(
            &result.phase_fractions,
            case.expected_vector("phase_fractions")
                .expect("phase_fractions"),
            case.tolerance,
            &format!("{context} phase_fractions"),
        );
        let component_count = case.list("components").expect("components").len();
        for row in &result.phase_composition {
            assert_eq!(row.len(), component_count, "{context}: composition columns");
            let sum: f64 = row.iter().sum();
            common::assert_close(sum, 1.0, 1.0e-10, &format!("{context} composition sum"));
        }
        for row in &result.phase_moles {
            assert_eq!(row.len(), component_count, "{context}: phase-moles columns");
        }
        common::assert_close(
            result.vapour_fraction,
            common::expected(case, "vapour_fraction"),
            case.tolerance,
            &format!("{context} vapour_fraction"),
        );
        common::assert_close(
            result.molar_enthalpy.value,
            common::expected(case, "molar_enthalpy"),
            case.tolerance,
            &format!("{context} molar_enthalpy"),
        );
        common::assert_close(
            result.aqueous_ph,
            common::expected(case, "aqueous_ph"),
            case.tolerance,
            &format!("{context} aqueous_ph"),
        );
        common::assert_close(
            result.co2_partial_pressure.value,
            common::expected(case, "co2_partial_pressure"),
            case.tolerance,
            &format!("{context} co2_partial_pressure"),
        );
        assert!(
            result.max_log_fugacity_residual <= 1.0e-8,
            "{context}: phase residual {}",
            result.max_log_fugacity_residual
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
        assert_eq!(result.phase_composition.len(), result.phase_count as usize);
        assert_eq!(
            result.phase_moles[0].len(),
            case.list("components").expect("components").len()
        );
    }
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
    for chemistry in [
        "mea_co2_water",
        "dea_co2_water",
        "mdea_co2_h2s_water",
        "mdea_piperazine_co2_water",
    ] {
        assert!(
            amine_electrolyte_tp_flash(
                chemistry,
                &components,
                &moles,
                kelvins(313.15),
                pascals(101325.0)
            )
            .is_err(),
            "{chemistry} should be refused"
        );
    }
}
