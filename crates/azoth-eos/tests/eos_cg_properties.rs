//! Spec-driven tests for the `eos.eos_cg_properties` model.

use azoth_core::units::{kelvins, moles_per_cubic_meter};
use azoth_eos::{eos_cg_properties, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.eos_cg_properties";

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
        let result = eos_cg_properties(
            &names(case),
            kelvins(common::input(case, "T")),
            moles_per_cubic_meter(common::input(case, "molar_density")),
            case.vector("z").expect("z"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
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
        eos_cg_properties(&methane, kelvins(0.0), moles_per_cubic_meter(1.0), &[1.0])
            .expect_err("zero temperature"),
        eos_cg_properties(&methane, kelvins(300.0), moles_per_cubic_meter(0.0), &[1.0])
            .expect_err("zero density"),
        eos_cg_properties(&methane, kelvins(300.0), moles_per_cubic_meter(1.0), &[0.5])
            .expect_err("composition does not sum to one"),
        eos_cg_properties(
            &["unobtainium".to_string()],
            kelvins(300.0),
            moles_per_cubic_meter(1.0),
            &[1.0],
        )
        .expect_err("unknown component"),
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
