//! Spec-driven tests for the `eos.amine_buffered_ph` model.

use azoth_core::WarningCode;
use azoth_core::spec::TestCase;
use azoth_core::units::kelvins;
use azoth_eos::amine_buffered_ph;
use azoth_eos::model_gen;
use azoth_eos::results::AmineBufferedPhResult;
use azoth_test_support as common;

const MODEL_ID: &str = "eos.amine_buffered_ph";

fn compute(case: &TestCase) -> AmineBufferedPhResult {
    amine_buffered_ph(
        common::input(case, "measured_ph"),
        kelvins(common::input(case, "measurement_temperature")),
        kelvins(common::input(case, "operating_temperature")),
        case.string("amine"),
        case.input("glycol_mass_fraction"),
    )
    .unwrap_or_else(|error| panic!("case `{}` should compute but failed: {error}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = model_gen::model(MODEL_ID).expect("the model should be in its own table");
    assert!(!spec.cases.is_empty(), "the model should have cases");

    for case in spec.cases {
        let result = compute(case);
        let context = format!("{}::{}", spec.id, case.id);
        for (name, actual) in [
            ("pka_at_measurement", result.pka_at_measurement),
            ("pka_at_operating", result.pka_at_operating),
            ("ph_shift", result.ph_shift),
            ("operating_ph", result.operating_ph),
            (
                "neutral_ph_at_measurement",
                result.neutral_ph_at_measurement,
            ),
            ("neutral_ph_at_operating", result.neutral_ph_at_operating),
            ("margin_at_measurement", result.margin_at_measurement),
            ("margin_at_operating", result.margin_at_operating),
            ("margin_loss", result.margin_loss),
        ] {
            common::assert_close(
                actual,
                common::expected(case, name),
                case.tolerance,
                &format!("{context} ({name})"),
            );
        }
        assert_eq!(
            result.verdict.as_str(),
            case.expected_string("verdict").expect("verdict"),
            "{context} (verdict)",
        );
        common::assert_consistent(&result, &context);
    }
}

fn has_warning(result: &AmineBufferedPhResult, field: Option<&str>) -> bool {
    result.warnings.iter().any(|warning| {
        warning.code == WarningCode::OutOfValidRange && warning.field.as_deref() == field
    })
}

#[test]
fn the_default_amine_is_dea() {
    let default = amine_buffered_ph(8.7, kelvins(293.15), kelvins(423.15), None, Some(0.0))
        .expect("default state computes");
    let dea = amine_buffered_ph(
        8.7,
        kelvins(293.15),
        kelvins(423.15),
        Some("dea"),
        Some(0.0),
    )
    .expect("DEA state computes");
    assert_eq!(default, dea);
}

#[test]
fn warnings_follow_the_class_conditions_and_boundaries() {
    let boundary = amine_buffered_ph(
        8.7,
        kelvins(298.15),
        kelvins(423.15),
        Some("dea"),
        Some(0.05),
    )
    .expect("boundary state computes");
    assert!(!has_warning(&boundary, Some("operating_temperature")));
    assert!(!has_warning(&boundary, Some("glycol_mass_fraction")));
    assert!(
        has_warning(&boundary, None),
        "the ideal-solution note is always present"
    );

    let hot = amine_buffered_ph(
        8.7,
        kelvins(293.15),
        kelvins(443.15),
        Some("dea"),
        Some(0.45),
    )
    .expect("hot glycol state computes");
    assert!(has_warning(&hot, Some("operating_temperature")));
    assert!(has_warning(&hot, Some("glycol_mass_fraction")));
    assert!(has_warning(&hot, None));
}

#[test]
fn refuses_unknown_amines_and_out_of_range_inputs() {
    let good_t = kelvins(293.15);
    let good_op = kelvins(423.15);
    assert!(amine_buffered_ph(8.7, good_t, good_op, Some("tea"), None).is_err());
    assert!(amine_buffered_ph(-0.1, good_t, good_op, None, None).is_err());
    assert!(amine_buffered_ph(14.1, good_t, good_op, None, None).is_err());
    assert!(amine_buffered_ph(f64::NAN, good_t, good_op, None, None).is_err());
    assert!(amine_buffered_ph(8.7, kelvins(0.0), good_op, None, None).is_err());
    assert!(amine_buffered_ph(8.7, good_t, kelvins(0.0), None, None).is_err());
    assert!(amine_buffered_ph(8.7, good_t, good_op, None, Some(-0.1)).is_err());
    assert!(amine_buffered_ph(8.7, good_t, good_op, None, Some(1.1)).is_err());
    assert!(amine_buffered_ph(8.7, good_t, good_op, None, Some(f64::NAN)).is_err());
}
