//! Spec-driven tests for `eos.amine_co2_partial_pressure`.

use azoth_core::AzothError;
use azoth_core::units::{kelvins, moles_per_cubic_meter};
use azoth_eos::amine_co2_partial_pressure;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.amine_co2_partial_pressure";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::AmineCo2PartialPressureResult {
    amine_co2_partial_pressure(
        case.string("amine_type")
            .expect("the case states amine_type"),
        kelvins(common::input(case, "T")),
        moles_per_cubic_meter(common::input(case, "molarity")),
        common::input(case, "co2_loading"),
    )
    .unwrap_or_else(|e| panic!("test `{}` should compute but failed: {e}", case.id))
}

#[test]
fn every_case_in_the_spec() {
    let spec = common::spec(spec_gen::specs(), CALC_ID);
    common::assert_skips_are_explained(spec);

    let mut executed = 0;
    for case in spec.all_tests() {
        if !case.is_active() {
            continue;
        }
        match case.kind {
            "worked_example" | "reference" => {
                let result = call(case);
                let context = &format!("{}::{}", spec.id, case.id);
                common::assert_close(
                    result.partial_pressure.value,
                    common::expected(case, "partial_pressure") * 1.0e5,
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "molarity" => Some(common::input(case, "molarity")),
                        "co2_loading" => Some(common::input(case, "co2_loading")),
                        _ => None,
                    },
                    context,
                );
            }
            "property" => match case.property {
                Some("unit_round_trip") => {}
                other => panic!("{}::{}: unhandled property {other:?}", spec.id, case.id),
            },
            other => panic!("{}::{}: unknown test kind {other:?}", spec.id, case.id),
        }
        executed += 1;
    }
    assert!(
        executed >= 2,
        "expected several active cases, ran {executed}"
    );
}

#[test]
fn an_unknown_amine_is_refused() {
    let error =
        amine_co2_partial_pressure("tea", kelvins(313.15), moles_per_cubic_meter(5000.0), 0.4)
            .expect_err("the class's AmineType has three values");
    assert!(
        matches!(error, AzothError::InvalidInput { .. }),
        "{error:?}"
    );
}

#[test]
fn the_class_refuses_a_negative_loading_and_a_nonpositive_temperature() {
    let loading =
        amine_co2_partial_pressure("mea", kelvins(313.15), moles_per_cubic_meter(5000.0), -0.1);
    assert!(
        matches!(loading, Err(AzothError::OutOfRange { .. })),
        "{loading:?}"
    );
    let temperature =
        amine_co2_partial_pressure("mea", kelvins(0.0), moles_per_cubic_meter(5000.0), 0.4);
    assert!(
        matches!(temperature, Err(AzothError::OutOfRange { .. })),
        "{temperature:?}"
    );
}

#[test]
fn a_nan_temperature_is_refused_rather_than_answered_with_nan() {
    let error =
        amine_co2_partial_pressure("mea", kelvins(f64::NAN), moles_per_cubic_meter(5000.0), 0.4)
            .expect_err("the class answers NaN, and this tree publishes no NaN");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
