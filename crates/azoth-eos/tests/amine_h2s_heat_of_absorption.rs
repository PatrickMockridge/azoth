//! Spec-driven tests for `eos.amine_h2s_heat_of_absorption`.

use azoth_core::AzothError;
use azoth_core::units::kelvins;
use azoth_eos::amine_h2s_heat_of_absorption;
use azoth_eos::spec_gen;
use azoth_test_support as common;

const CALC_ID: &str = "eos.amine_h2s_heat_of_absorption";

fn call(case: &azoth_core::spec::TestCase) -> azoth_eos::AmineH2sHeatOfAbsorptionResult {
    amine_h2s_heat_of_absorption(kelvins(common::input(case, "T")))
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

#[test]
fn a_nonpositive_temperature_is_refused() {
    let error = amine_h2s_heat_of_absorption(kelvins(0.0)).expect_err("zero Kelvin is not a state");
    assert!(matches!(error, AzothError::OutOfRange { .. }), "{error:?}");
}
