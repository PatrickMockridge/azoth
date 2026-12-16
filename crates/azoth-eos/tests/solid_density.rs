//! Spec-driven tests for the `eos.solid_density` model.

use azoth_core::AzothError;
use azoth_core::units::{cubic_meters_per_mole, kilograms_per_cubic_meter};
use azoth_eos::{model_gen, solid_density};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.solid_density";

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
        let correction = case
            .vector("volume_correction")
            .expect("volume_correction")
            .iter()
            .map(|&value| cubic_meters_per_mole(value))
            .collect::<Vec<_>>();
        let result = solid_density(
            &names(case),
            case.vector("z").expect("z"),
            cubic_meters_per_mole(common::input(case, "molar_volume")),
            &correction,
            case.flag("use_volume_correction")
                .expect("use_volume_correction"),
            case.string("phase_kind").expect("phase_kind"),
            case.input("phase_density").map(kilograms_per_cubic_meter),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute: {e}", case.id));
        let context = &format!("{}::{}", spec.id, case.id);
        common::assert_close(
            result.density.value,
            common::expected(case, "density"),
            case.tolerance,
            &format!("{context} (density)"),
        );
        common::assert_consistent(&result, context);
    }
}

#[test]
fn the_early_return_branch_requires_its_phase_density() {
    let err = solid_density(
        &["argon".to_string()],
        &[1.0],
        cubic_meters_per_mole(2.39545690249036e-05),
        &[cubic_meters_per_mole(0.0)],
        true,
        "asphaltene",
        None,
    )
    .expect_err("asphaltene needs its phase density");
    assert!(matches!(err, AzothError::InvalidInput { .. }), "{err:?}");
}
