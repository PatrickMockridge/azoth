//! Spec-driven tests for the `eos.leachman_ph_flash` model.

use azoth_core::units::{joules_per_mole, pascals};
use azoth_eos::{leachman_ph_flash, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.leachman_ph_flash";

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let p = common::input(case, "P");
        let h = common::input(case, "H");
        let result = leachman_ph_flash(
            pascals(p),
            joules_per_mole(h),
            common::input_str(case, "hydrogen_type"),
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

    for error in [
        leachman_ph_flash(pascals(0.0), joules_per_mole(1.0), "normal", "vapour")
            .expect_err("zero pressure"),
        leachman_ph_flash(pascals(1.0e6), joules_per_mole(0.0), "normal", "vapour")
            .expect_err("zero enthalpy"),
        leachman_ph_flash(
            pascals(1.0e6),
            joules_per_mole(1.0),
            "unobtainium",
            "vapour",
        )
        .expect_err("unknown isomer"),
        leachman_ph_flash(
            pascals(1.0e6),
            joules_per_mole(1.0),
            "normal",
            "supercritical",
        )
        .expect_err("unknown root"),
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
