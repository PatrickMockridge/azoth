//! Spec-driven tests for the two silica ids.
//!
//! Every expected value is a row of
//! `validation/neqsim/captures/flow_assurance_solids_probe.tsv`.

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::{model_gen, silica_dissolution_constant, silica_scale_saturation};
use azoth_test_support as common;

#[test]
fn the_saturation_index_reproduces_its_capture() {
    let spec = model_gen::model("eos.silica_scale_saturation").expect("the model is in its table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let got = silica_scale_saturation(
            common::input(case, "log10_silicic_acid_activity"),
            common::input(case, "log10_water_activity"),
            common::input(case, "log10_dissolution_constant"),
        )
        .expect("computes");
        let expected = common::expected(case, "saturation_index");
        if expected.is_finite() {
            common::assert_close(got.saturation_index, expected, case.tolerance, case.id);
        } else {
            // `assert_close` is a bound on finite numbers; an absent-silica answer is
            // exactly `-inf`, which it would refuse as non-finite.
            assert_eq!(got.saturation_index, expected, "{}", case.id);
        }
    }
}

#[test]
fn the_dissolution_constant_reproduces_its_capture() {
    let spec =
        model_gen::model("eos.silica_dissolution_constant").expect("the model is in its table");
    assert!(!spec.cases.is_empty());
    for case in spec.cases {
        let mineral = case.string("mineral").expect("the case names a mineral");
        let got = silica_dissolution_constant(mineral, kelvins(common::input(case, "temperature")))
            .expect("computes");
        common::assert_close(
            got.log10_dissolution_constant,
            common::expected(case, "log10_dissolution_constant"),
            case.tolerance,
            case.id,
        );
    }
}

#[test]
fn a_non_finite_activity_is_refused() {
    let err = silica_scale_saturation(f64::NAN, 0.0, -3.0).expect_err("NaN silica");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
    let err = silica_scale_saturation(f64::INFINITY, 0.0, -3.0).expect_err("infinite silica");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
    let err = silica_scale_saturation(-3.0, f64::NEG_INFINITY, -3.0).expect_err("infinite water");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
    let err = silica_scale_saturation(-3.0, 0.0, f64::INFINITY).expect_err("infinite log K");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}

#[test]
fn absent_silica_answers_negative_infinity() {
    let result = silica_scale_saturation(f64::NEG_INFINITY, 0.0, -3.0).expect("computes");
    assert_eq!(result.saturation_index, f64::NEG_INFINITY);
}

#[test]
fn the_dissolution_temperature_band_is_refused() {
    let err =
        silica_dissolution_constant("amorphous", kelvins(400.0)).expect_err("outside the band");
    assert!(matches!(err, AzothError::OutOfRange { .. }));
    let err = silica_dissolution_constant("silica-gel", kelvins(300.0)).expect_err("not a mineral");
    assert!(matches!(err, AzothError::InvalidInput { .. }));
}
