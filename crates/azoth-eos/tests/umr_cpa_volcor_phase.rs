//! Spec-driven tests for the `eos.umr_cpa_volcor_phase` model.

use azoth_eos::{model_gen, umr_cpa_phase, umr_cpa_volcor_phase};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.umr_cpa_volcor_phase";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::UmrCpaVolcorPhaseResult {
    let names: Vec<String> = azoth_test_support::list_input(case, "components")
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    umr_cpa_volcor_phase(
        &names,
        azoth_core::units::kelvins(common::input(case, "T")),
        azoth_core::units::pascals(common::input(case, "P")),
        case.vector("z").expect("z"),
        case.string("compressed_phase").expect("compressed_phase"),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        let tolerance = case.tolerance;
        common::assert_close(
            result.z_factor,
            case.expected_value("z_factor").expect("z_factor"),
            tolerance,
            &format!("{context} (z_factor)"),
        );
        let ln_phi = case.expected_vector("ln_phi").expect("ln_phi");
        for (i, (&got, &want)) in result.ln_phi.iter().zip(ln_phi).enumerate() {
            common::assert_close(got, want, tolerance, &format!("{context} (ln_phi[{i}])"));
        }
        for (field, got) in [
            ("h_res", result.h_res.value),
            ("s_res", result.s_res.value),
            ("molar_volume", result.molar_volume.value),
            ("translation", result.translation.value),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(got, want, tolerance, &format!("{context} ({field})"));
            }
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_translation_changes_the_state_on_both_branches() {
    let names = vec!["methane".to_string(), "ethane".to_string()];
    let translated = umr_cpa_volcor_phase(
        &names,
        azoth_core::units::kelvins(300.0),
        azoth_core::units::pascals(5.0e6),
        &[0.7, 0.3],
        "vapour",
    )
    .expect("translated");
    let base = umr_cpa_phase(
        &names,
        azoth_core::units::kelvins(300.0),
        azoth_core::units::pascals(5.0e6),
        &[0.7, 0.3],
        "vapour",
    )
    .expect("base");
    assert!((translated.z_factor - base.z_factor).abs() > 1.0e-2);

    let associating = vec!["methane".to_string(), "water".to_string()];
    let translated = umr_cpa_volcor_phase(
        &associating,
        azoth_core::units::kelvins(350.0),
        azoth_core::units::pascals(3.0e6),
        &[0.999, 0.001],
        "vapour",
    )
    .expect("translated");
    let base = umr_cpa_phase(
        &associating,
        azoth_core::units::kelvins(350.0),
        azoth_core::units::pascals(3.0e6),
        &[0.999, 0.001],
        "vapour",
    )
    .expect("base");
    assert!((translated.z_factor - base.z_factor).abs() > 1.0e-3);
    assert!((translated.ln_phi[1] - base.ln_phi[1]).abs() > 1.0e-2);
}

#[test]
fn a_component_without_the_umr_cpa_alpha_is_refused() {
    let err = umr_cpa_volcor_phase(
        &["methane".to_string(), "n-pentane".to_string()],
        azoth_core::units::kelvins(298.15),
        azoth_core::units::pascals(70.0e5),
        &[0.5, 0.5],
        "vapour",
    )
    .expect_err("a component without the set should be refused");
    assert!(
        matches!(err, azoth_core::AzothError::PropertyUnavailable { .. }),
        "{err:?}"
    );
}
