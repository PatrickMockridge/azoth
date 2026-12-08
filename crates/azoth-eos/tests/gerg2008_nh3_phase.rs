//! Spec-driven tests for the `eos.gerg2008_nh3_phase` model.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::{gerg2008_h2_phase, gerg2008_nh3_phase, gerg2008_phase, model_gen};
use azoth_test_support as common;

const MODEL_ID: &str = "eos.gerg2008_nh3_phase";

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
        let result = gerg2008_nh3_phase(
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

/// **An ammonia-free composition cannot see the extension.** The 22-component set adds
/// only terms weighted by the ammonia fraction, so the base model and the extension answer
/// bit-for-bit on pure methane and on an AGA8 gas; and the base model refuses ammonia
/// outright, because its set carries 21 components.
#[test]
fn the_extension_leaves_the_base_mixtures_bit_identical() {
    let states: [(Vec<&str>, Vec<f64>, f64, f64); 2] = [
        (vec!["methane"], vec![1.0], 300.0, 1.0e7),
        (
            vec!["methane", "nitrogen", "CO2", "ethane", "propane"],
            vec![0.85, 0.06, 0.03, 0.04, 0.02],
            400.0,
            5.0e6,
        ),
    ];
    for (names, z, t, p) in states {
        let components: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
        let base = gerg2008_phase(&components, kelvins(t), pascals(p), &z).expect("the base model");
        let nh3 =
            gerg2008_nh3_phase(&components, kelvins(t), pascals(p), &z).expect("the extension");
        assert_eq!(base.z_factor, nh3.z_factor, "{names:?} at {t} K");
        assert_eq!(base.u.value, nh3.u.value, "{names:?} at {t} K");
        assert_eq!(base.h.value, nh3.h.value, "{names:?} at {t} K");
        assert_eq!(base.s.value, nh3.s.value, "{names:?} at {t} K");
        assert_eq!(base.cv.value, nh3.cv.value, "{names:?} at {t} K");
        assert_eq!(base.cp.value, nh3.cp.value, "{names:?} at {t} K");
        assert_eq!(base.g.value, nh3.g.value, "{names:?} at {t} K");
    }
}

/// An unknown name, ammonia on a 21-component set, a short composition and a non-positive
/// state are refused.
#[test]
fn the_refusals() {
    use azoth_core::AzothError;

    let error = gerg2008_nh3_phase(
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

    for error in [
        gerg2008_phase(
            &["ammonia".to_string()],
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
        )
        .expect_err("ammonia is not in the base set"),
        gerg2008_h2_phase(
            &["ammonia".to_string()],
            kelvins(300.0),
            pascals(1.0e6),
            &[1.0],
        )
        .expect_err("ammonia is not in the hydrogen set"),
    ] {
        assert!(
            matches!(error, AzothError::InvalidInput { .. }),
            "{error:?}"
        );
    }

    let error = gerg2008_nh3_phase(
        &["methane".to_string(), "ammonia".to_string()],
        kelvins(300.0),
        pascals(1.0e6),
        &[0.9],
    )
    .expect_err("one fraction for two components");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );

    let error = gerg2008_nh3_phase(
        &["ammonia".to_string()],
        kelvins(0.0),
        pascals(1.0e6),
        &[1.0],
    )
    .expect_err("zero kelvin");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
