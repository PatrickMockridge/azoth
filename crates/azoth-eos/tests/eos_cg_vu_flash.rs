//! Spec-driven tests for the pure-component EOS-CG VU flash.

use azoth_core::units::{cubic_meters_per_mole, joules_per_mole, kelvins};
use azoth_eos::{eos_cg_vu_flash, model_gen};
use azoth_test_support as common;

#[test]
fn vu_flash_cases_match_the_capture() {
    let spec = model_gen::model("eos.eos_cg_vu_flash").expect("model table");
    for case in spec.cases {
        let result = eos_cg_vu_flash(
            common::input_str(case, "component"),
            cubic_meters_per_mole(common::input(case, "molar_volume")),
            joules_per_mole(common::input(case, "molar_internal_energy")),
            kelvins(common::input(case, "initial_temperature")),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("temperature", result.temperature.value),
            ("pressure", result.pressure.value),
            ("gas_fraction", result.gas_fraction),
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
        if let Some(want) = case.expected_string("branch") {
            assert_eq!(result.branch, want, "{context} (branch)");
        }
        if let Some(want) = case.expected_string("phase_type") {
            assert_eq!(result.phase_type, want, "{context} (phase_type)");
        }
        common::assert_consistent(&result, context);
    }
}
