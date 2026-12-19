//! Spec-driven tests for the Vega PH and PS flashes.

use azoth_core::units::{joules_per_mole, joules_per_mole_kelvin, kelvins, pascals};
use azoth_eos::{model_gen, ph_flash_vega, ps_flash_vega};
use azoth_test_support as common;

#[test]
fn ph_flash_cases_match_the_capture() {
    let spec = model_gen::model("eos.ph_flash_vega").expect("model table");
    for case in spec.cases {
        let result = ph_flash_vega(
            pascals(common::input(case, "P")),
            joules_per_mole(common::input(case, "H")),
            common::input_str(case, "compressed_phase"),
            kelvins(common::input(case, "initial_temperature")),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("temperature", result.temperature.value),
            ("z_factor", result.z_factor),
            ("cp", result.cp.value),
            ("h", result.h.value),
            ("iterations", f64::from(result.iterations)),
            ("residual", result.residual),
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
        common::assert_consistent(&result, context);
    }
}

#[test]
fn ps_flash_cases_match_the_capture() {
    let spec = model_gen::model("eos.ps_flash_vega").expect("model table");
    for case in spec.cases {
        let result = ps_flash_vega(
            pascals(common::input(case, "P")),
            joules_per_mole_kelvin(common::input(case, "S")),
            common::input_str(case, "compressed_phase"),
            kelvins(common::input(case, "initial_temperature")),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("temperature", result.temperature.value),
            ("z_factor", result.z_factor),
            ("cp", result.cp.value),
            ("s", result.s.value),
            ("iterations", f64::from(result.iterations)),
            ("residual", result.residual),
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
        common::assert_consistent(&result, context);
    }
}
