//! Spec-driven tests for the `eos.seawater_ph_flash` model.

use azoth_core::AzothError;
use azoth_core::units::{joules_per_mole, pascals};
use azoth_eos::seawater_ph_flash::seawater_ph_flash;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.seawater_ph_flash";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::SeawaterPhFlashResult {
    seawater_ph_flash(
        pascals(common::input(case, "P")),
        joules_per_mole(common::input(case, "H")),
        case.input("salinity"),
    )
    .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = azoth_eos::model_gen::model(MODEL_ID).expect("the model");
    assert!(!spec.cases.is_empty(), "the model should have cases");
    for case in spec.cases {
        let result = call(case);
        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.temperature.value,
            common::expected(case, "temperature"),
            case.tolerance,
            &format!("{context} (temperature)"),
        );
        common::assert_consistent(&result, context);
    }
}

/// A target outside the 273.15-353 K envelope is refused, not extrapolated.
#[test]
fn a_target_outside_the_envelope_is_refused() {
    let error = seawater_ph_flash(pascals(1.0e6), joules_per_mole(-1.0), None)
        .expect_err("the enthalpy is below the 273.15 K endpoint");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
    assert_eq!(error.field(), Some("H"));

    let error = seawater_ph_flash(pascals(1.0e6), joules_per_mole(f64::NAN), None)
        .expect_err("a non-finite target is refused");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}
