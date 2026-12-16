//! Spec-driven tests for the `eos.solid_helmholtz_phase` model.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, pascals};
use azoth_eos::{model_gen, solid_helmholtz_phase};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.solid_helmholtz_phase";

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
        let result = solid_helmholtz_phase(
            &names(case),
            case.string("equation").expect("equation"),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        let tolerance = case.tolerance;
        for (field, got) in [
            ("molar_volume", result.molar_volume.value),
            ("density", result.density.value),
            ("z_factor", result.z_factor),
            ("helmholtz_energy", result.helmholtz_energy.value),
            ("internal_energy", result.internal_energy.value),
            ("entropy", result.entropy.value),
            ("enthalpy", result.enthalpy.value),
            ("gibbs_energy", result.gibbs_energy.value),
            ("cp", result.cp.value),
            ("cv", result.cv.value),
            ("ln_fugacity_coefficient", result.ln_fugacity_coefficient),
            ("fugacity_coefficient", result.fugacity_coefficient),
            ("chemical_potential", result.chemical_potential.value),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(got, want, tolerance, &format!("{context} ({field})"));
            }
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_second_component_and_an_unknown_equation_are_refused() {
    let err = solid_helmholtz_phase(
        &["argon".to_string(), "methane".to_string()],
        "argon",
        kelvins(70.0),
        pascals(1.0e6),
    )
    .expect_err("one component only");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");

    let err = solid_helmholtz_phase(
        &["argon".to_string()],
        "water",
        kelvins(70.0),
        pascals(1.0e6),
    )
    .expect_err("an unknown equation");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}

#[test]
fn the_phase_z_uses_neqsims_round_constant() {
    let result = solid_helmholtz_phase(
        &["argon".to_string()],
        "argon",
        kelvins(70.0),
        pascals(1.0e6),
    )
    .expect("the state computes");
    let want = 1.0e6 * 2.39545690249036e-05 / (8.314_462_1 * 70.0);
    assert!((result.z_factor - want).abs() < 1.0e-14);
}
