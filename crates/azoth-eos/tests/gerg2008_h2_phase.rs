//! Spec-driven tests for the `eos.gerg2008_h2_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{gerg2008_h2_phase, gerg2008_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.gerg2008_h2_phase";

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
        let result = gerg2008_h2_phase(
            &names(case),
            kelvins(common::input(case, "T")),
            pascals(common::input(case, "P")),
            case.vector("z").expect("z"),
        )
        .unwrap_or_else(|e| panic!("case `{}` should compute but failed: {e}", case.id));

        let context = &format!("{}::{}", spec.id, case.id);
        for (field, actual) in [
            ("z_factor", result.z_factor),
            ("u", result.u.value),
            ("h", result.h.value),
            ("s", result.s.value),
            ("cv", result.cv.value),
            ("cp", result.cp.value),
            ("g", result.g.value),
        ] {
            common::assert_close(
                actual,
                common::expected(case, field),
                case.tolerance,
                &format!("{context} ({field})"),
            );
        }
        common::assert_consistent(&result, context);
    }
}

/// **The extension is the pair tables, so pure hydrogen cannot see it.** The two models
/// answer identically on the pure fluid and differently on a hydrogen blend, which is the
/// signature of a parameter-set variant rather than a second equation.
#[test]
fn the_extension_moves_the_mixtures_and_not_pure_hydrogen() {
    let hydrogen = vec!["hydrogen".to_string()];
    let base = gerg2008_phase(&hydrogen, kelvins(300.0), pascals(1.0e7), &[1.0]).expect("pure H2");
    let h2 = gerg2008_h2_phase(&hydrogen, kelvins(300.0), pascals(1.0e7), &[1.0]).expect("pure H2");
    assert_eq!(base.z_factor, h2.z_factor, "pure H2 has no pair table");

    let blend = vec!["methane".to_string(), "hydrogen".to_string()];
    let base = gerg2008_phase(&blend, kelvins(300.0), pascals(5.0e6), &[0.9, 0.1]).expect("CH4/H2");
    let h2 =
        gerg2008_h2_phase(&blend, kelvins(300.0), pascals(5.0e6), &[0.9, 0.1]).expect("CH4/H2");
    assert!(
        (base.z_factor - h2.z_factor).abs() > 1.0e-5,
        "the improved CH4-H2 pair must move the mixture: {} against {}",
        base.z_factor,
        h2.z_factor
    );
}

/// An unknown name, a short composition and a non-positive state are refused.
#[test]
fn the_refusals() {
    use azoth_core::AzothError;

    let error = gerg2008_h2_phase(
        &["unobtainium".to_string()],
        kelvins(300.0),
        pascals(1.0e6),
        &[1.0],
    )
    .expect_err("not a GERG component");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = gerg2008_h2_phase(
        &["methane".to_string(), "hydrogen".to_string()],
        kelvins(300.0),
        pascals(1.0e6),
        &[0.9],
    )
    .expect_err("one fraction for two components");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = gerg2008_h2_phase(
        &["hydrogen".to_string()],
        kelvins(0.0),
        pascals(1.0e6),
        &[1.0],
    )
    .expect_err("zero kelvin");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
