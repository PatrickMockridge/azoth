//! Spec-driven tests for the `eos.gerg2008_ph_flash` model.

use azoth_core::units::{joules_per_mole, pascals};
use azoth_eos::{gerg2008_ph_flash, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.gerg2008_ph_flash";

fn names(case: &azoth_core::spec::TestCase) -> Vec<String> {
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
        let p = common::input(case, "P");
        let h = common::input(case, "H");
        let result = gerg2008_ph_flash(
            &names(case),
            pascals(p),
            joules_per_mole(h),
            case.vector("z").expect("z"),
            common::input_str(case, "gerg_model"),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("temperature", result.temperature.value),
            ("z_factor", result.z_factor),
            ("cp", result.cp.value),
            ("h", result.h.value),
        ] {
            if let Some(want) = case.expected_value(field) {
                common::assert_close(
                    actual,
                    want,
                    case.tolerance,
                    &format!("{context} ({field})"),
                );
            }
        }
        assert!(
            result.iterations >= 3,
            "{context}: only {} iterations",
            result.iterations
        );
        assert!(
            result.residual.abs() <= 1.0e-8,
            "{context}: relative closure {}",
            result.residual
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_refusals() {
    use azoth_core::AzothError;

    let methane = vec!["methane".to_string()];
    for error in [
        gerg2008_ph_flash(
            &methane,
            pascals(0.0),
            joules_per_mole(1.0),
            &[1.0],
            "standard",
            "vapour",
        )
        .expect_err("zero pressure"),
        gerg2008_ph_flash(
            &methane,
            pascals(1.0e6),
            joules_per_mole(0.0),
            &[1.0],
            "standard",
            "vapour",
        )
        .expect_err("zero enthalpy"),
        gerg2008_ph_flash(
            &methane,
            pascals(1.0e6),
            joules_per_mole(1.0),
            &[1.0],
            "unobtainium",
            "vapour",
        )
        .expect_err("unknown set"),
        gerg2008_ph_flash(
            &methane,
            pascals(1.0e6),
            joules_per_mole(1.0),
            &[1.0],
            "standard",
            "supercritical",
        )
        .expect_err("unknown root"),
        gerg2008_ph_flash(
            &["unobtainium".to_string()],
            pascals(1.0e6),
            joules_per_mole(1.0),
            &[1.0],
            "standard",
            "vapour",
        )
        .expect_err("unknown component"),
    ] {
        assert!(
            matches!(
                error,
                AzothError::InvalidInput { .. } | AzothError::OutOfRange { .. }
            ),
            "{error:?}"
        );
    }
}
