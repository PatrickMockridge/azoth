//! Spec-driven tests for `eos.humid_air_dew_point`.

use azoth_core::units::pascals;
use azoth_eos::humid_air_dew_point;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.humid_air_dew_point";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::HumidAirDewPointResult {
    humid_air_dew_point(
        common::input(case, "humidity_ratio"),
        pascals(common::input(case, "P")),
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
                if case.expected_value("dew_point").is_some() {
                    common::assert_close(
                        result.dew_point.value,
                        common::expected(case, "dew_point"),
                        case.tolerance,
                        context,
                    );
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "humidity_ratio" => Some(common::input(case, "humidity_ratio")),
                        "P" => Some(common::input(case, "P")),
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
