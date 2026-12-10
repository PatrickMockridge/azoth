//! Spec-driven tests for the `eos.eos_cg_eos_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{eos_cg_eos_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.eos_cg_eos_phase";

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
        let result = eos_cg_eos_phase(
            &names(case),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            case.vector("z").expect("z"),
            common::input_str(case, "compressed_phase"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("molar_density", result.molar_density.value),
            ("molar_volume", result.molar_volume.value),
            ("molar_mass", result.molar_mass.value),
            ("pressure", result.pressure.value),
            ("z_factor", result.z_factor),
            ("dp_dd", result.dp_dd.value),
            ("d2p_dd2", result.d2p_dd2),
            ("d2p_dtd", result.d2p_dtd.value),
            ("dp_dt", result.dp_dt.value),
            ("u", result.u.value),
            ("h", result.h.value),
            ("s", result.s.value),
            ("cv", result.cv.value),
            ("cp", result.cp.value),
            ("w", result.w.value),
            ("g", result.g.value),
            ("jt", result.jt.value),
            ("kappa", result.kappa),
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
fn the_refusals() {
    let methane = vec!["methane".to_string()];
    let errors = [
        eos_cg_eos_phase(&methane, kelvins(0.0), pascals(1.0e5), &[1.0], "vapour")
            .expect_err("zero temperature"),
        eos_cg_eos_phase(&methane, kelvins(300.0), pascals(0.0), &[1.0], "vapour")
            .expect_err("zero pressure"),
        eos_cg_eos_phase(
            &methane,
            kelvins(300.0),
            pascals(1.0e5),
            &[1.0],
            "supercritical",
        )
        .expect_err("unknown root"),
    ];
    for error in errors {
        assert!(
            matches!(
                error,
                azoth_core::AzothError::OutOfRange { .. }
                    | azoth_core::AzothError::InvalidInput { .. }
            ),
            "unexpected error {error:?}"
        );
    }
}
