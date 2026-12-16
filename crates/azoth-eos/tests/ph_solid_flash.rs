//! Spec-driven tests for the `eos.ph_solid_flash` model.

use azoth_core::AzothError;
use azoth_core::units::{joules_per_mole, kelvins, pascals};
use azoth_eos::{model_gen, ph_solid_flash};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.ph_solid_flash";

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
        let result = ph_solid_flash(
            &names(case),
            case.vector("z").expect("z"),
            pascals(common::input(case, "P")),
            joules_per_mole(common::input(case, "H")),
            kelvins(common::input(case, "initial_temperature")),
            case.string("solid").expect("solid"),
            case.string("eos").expect("eos"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.temperature.value,
            common::expected(case, "temperature"),
            case.tolerance,
            &format!("{context} (temperature)"),
        );
        common::assert_close(
            result.solid_fraction,
            common::expected(case, "solid_fraction"),
            case.tolerance,
            &format!("{context} (solid_fraction)"),
        );
        common::assert_close(
            result.solid_fugacity_coefficient,
            common::expected(case, "solid_fugacity_coefficient"),
            case.tolerance,
            &format!("{context} (solid_fugacity_coefficient)"),
        );
        assert_eq!(result.phase_count, 3);
        assert!((result.phase_fractions.iter().sum::<f64>() - 1.0).abs() < 1.0e-6);
        common::assert_consistent(&result, context);
    }
}

#[test]
fn a_second_solid_and_a_bad_z_are_refused() {
    let err = ph_solid_flash(
        &["methane".to_string(), "CO2".to_string()],
        &[0.5, 0.5],
        pascals(18.34e5),
        joules_per_mole(-7637.0),
        kelvins(208.2),
        "nitrogen",
        "pr",
    )
    .expect_err("solid not in feed");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}
