//! Spec-driven tests for `reactions.amine_system_flash`.

use azoth_core::spec::TestCase;
use azoth_core::units::{kelvins, pascals};
use azoth_reactions::amine_system_flash::{AmineSystemFlashResult, amine_system_flash};
use azoth_reactions::model_gen;
use azoth_test_support as common;

const MODEL_ID: &str = "reactions.amine_system_flash";

fn call(case: &TestCase) -> AmineSystemFlashResult {
    let amine_type = case
        .string("amine_type")
        .expect("the case declares amine_type");
    amine_system_flash(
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
        let component_count = 8;
        assert_eq!(result.phase_composition.len(), result.phase_count as usize);
        assert_eq!(result.phase_moles.len(), result.phase_count as usize);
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
            result.aqueous_ph,
            common::expected(case, "aqueous_ph"),
            case.tolerance,
            &format!("{context} aqueous_ph"),
        );
        common::assert_close(
            result.molar_enthalpy.value,
            common::expected(case, "molar_enthalpy"),
            case.tolerance,
            &format!("{context} molar_enthalpy"),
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
    }
}

#[test]
fn unsupported_configurations_are_refused() {
    let error = amine_system_flash("mea", None, None, Some(0.3), Some(0.4), None, None)
        .expect_err("MEA is refused");
    assert!(error.to_string().contains("amine_type=mea"), "{error}");
    let error = amine_system_flash("dea", None, None, Some(0.4), Some(0.35), None, None)
        .expect_err("DEA is refused");
    assert!(error.to_string().contains("amine_type=dea"), "{error}");
    let error = amine_system_flash("amdea", None, None, Some(0.45), Some(0.3), None, None)
        .expect_err("activated MDEA is refused");
    assert!(error.to_string().contains("amine_type=amdea"), "{error}");
    let error = amine_system_flash("mdea", None, None, Some(0.5), Some(0.4), Some(0.1), None)
        .expect_err("H2S loading is refused");
    assert!(error.to_string().contains("h2s_loading"), "{error}");
    let error = amine_system_flash("mdea", None, None, Some(0.5), Some(0.4), None, Some(0.05))
        .expect_err("piperazine is refused");
    assert!(
        error.to_string().contains("piperazine_mass_fraction"),
        "{error}"
    );
    assert!(
        amine_system_flash(
            "mdea",
            Some(kelvins(313.15)),
            Some(pascals(101325.0)),
            Some(0.5),
            Some(0.4),
            None,
            None
        )
        .is_ok()
    );
}
