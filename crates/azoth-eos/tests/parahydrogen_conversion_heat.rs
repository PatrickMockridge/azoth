//! Spec-driven tests for `eos.parahydrogen_conversion_heat`.

use azoth_core::units::kelvins;
use azoth_eos::parahydrogen_conversion_heat;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.parahydrogen_conversion_heat";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::ParahydrogenConversionHeatResult {
    parahydrogen_conversion_heat(
        common::input(case, "initial_para_fraction"),
        common::input(case, "final_para_fraction"),
        kelvins(common::input(case, "T")),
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
                    result.heat.value,
                    common::expected(case, "heat"),
                    case.tolerance,
                    context,
                );
                common::assert_consistent(&result, context);
                common::assert_warnings_agree_with_spec(
                    spec,
                    &result.warnings,
                    |quantity| match quantity {
                        "initial_para_fraction" => {
                            Some(common::input(case, "initial_para_fraction"))
                        }
                        "final_para_fraction" => Some(common::input(case, "final_para_fraction")),
                        "T" => Some(common::input(case, "T")),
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
