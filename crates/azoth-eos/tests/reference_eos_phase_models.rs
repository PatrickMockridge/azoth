//! Spec-driven tests for the Span-Wagner, Vega and BWR32 phase models.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::model_gen;
use azoth_eos::{methane_bwr32_phase, span_wagner_eos_phase, vega_eos_phase};
use azoth_test_support as common;

#[test]
fn span_wagner_cases_match_the_capture() {
    let spec = model_gen::model("eos.span_wagner_eos_phase").expect("model table");
    for case in spec.cases {
        let result = span_wagner_eos_phase(
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("molar_density", result.molar_density.value),
            ("molar_volume", result.molar_volume.value),
            ("pressure", result.pressure.value),
            ("enthalpy", result.enthalpy.value),
            ("entropy", result.entropy.value),
            ("internal_energy", result.internal_energy.value),
            ("gibbs_energy", result.gibbs_energy.value),
            ("cp", result.cp.value),
            ("cv", result.cv.value),
            ("sound_speed", result.sound_speed.value),
            ("jt", result.jt.value),
            ("dp_dt", result.dp_dt.value),
            ("fugacity_coefficient", result.fugacity_coefficient),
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
        if let Some(want) = case.expected_string("phase_type") {
            assert_eq!(result.phase_type, want, "{context} (phase_type)");
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn vega_cases_match_the_capture() {
    let spec = model_gen::model("eos.vega_eos_phase").expect("model table");
    for case in spec.cases {
        let result = vega_eos_phase(
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("molar_density", result.molar_density.value),
            ("molar_volume", result.molar_volume.value),
            ("pressure", result.pressure.value),
            ("enthalpy", result.enthalpy.value),
            ("entropy", result.entropy.value),
            ("internal_energy", result.internal_energy.value),
            ("gibbs_energy", result.gibbs_energy.value),
            ("cp", result.cp.value),
            ("cv", result.cv.value),
            ("sound_speed", result.sound_speed.value),
            ("jt", result.jt.value),
            ("kappa", result.kappa),
            ("fugacity_coefficient", result.fugacity_coefficient),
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
        if let Some(want) = case.expected_string("phase_type") {
            assert_eq!(result.phase_type, want, "{context} (phase_type)");
        }
        common::assert_consistent(&result, context);
    }
}

#[test]
fn bwr32_cases_match_the_capture() {
    let spec = model_gen::model("eos.methane_bwr32_phase").expect("model table");
    for case in spec.cases {
        let result = methane_bwr32_phase(
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            common::input_str(case, "root"),
        )
        .unwrap_or_else(|e| panic!("case `{}` failed: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("molar_density", result.molar_density.value),
            ("molar_volume", result.molar_volume.value),
            ("pressure", result.pressure.value),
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
