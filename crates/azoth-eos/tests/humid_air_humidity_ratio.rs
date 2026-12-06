//! Spec-driven tests for `eos.humid_air_humidity_ratio`.

use azoth_core::units::{kelvins, pascals};
use azoth_eos::humid_air_humidity_ratio;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.humid_air_humidity_ratio";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::HumidAirHumidityRatioResult {
    humid_air_humidity_ratio(
        kelvins(common::input(case, "T")),
        pascals(common::input(case, "P")),
        common::input(case, "relative_humidity"),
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
                if case.expected_value("humidity_ratio").is_some() {
                    common::assert_close(
                        result.humidity_ratio,
                        common::expected(case, "humidity_ratio"),
                        case.tolerance,
                        context,
                    );
                }
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "T" => Some(common::input(case, "T")),
                        "P" => Some(common::input(case, "P")),
                        "relative_humidity" => Some(common::input(case, "relative_humidity")),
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
